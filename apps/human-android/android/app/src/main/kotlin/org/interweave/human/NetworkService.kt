// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
package org.interweave.human

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Uri
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Binder
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import java.io.ByteArrayOutputStream
import java.net.InetAddress
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * The network service: it owns the embedded runtime, the store and the
 * session's endpoint lease (human-client-android.md, "Service ownership
 * and local session"). An Activity destroyed or rotated keeps them; the
 * Service's end releases them.
 *
 * The Activity binds it while it is shown. In foreground-only mode that
 * binding is all that keeps it, so the runtime stops when the app leaves
 * the screen. When the profile's effective availability is Stay
 * reachable, the Service also starts itself as a remoteMessaging
 * foreground service with its notification (ADR-0041), and outlives the
 * Activity until the person turns it off or the platform stops it.
 */
class NetworkService : Service() {
    private val binder = Local()
    private val main = Handler(Looper.getMainLooper())
    @Volatile private var alive = false
    @Volatile private var relaying = false
    // UNANSWERED until the start answers: no answer, refusal or mode, is
    // ever this value (review of #255: -1 was also NO_IDENTITY).
    @Volatile private var mode = UNANSWERED
    // A start command reached this Service: only Stay reachable sends one,
    // so a posture answer then is step 5's broken promise.
    @Volatile private var startCommanded = false
    // Show my phrase holds the runtime stopped while the words are shown
    // (design/2026-10-19-android-identity.md section 2): nothing here
    // starts it again until the window says the words are gone.
    @Volatile private var held = false
    // The debug build's adb STOP holds the runtime stopped until its
    // START (platformStop). Its own flag, apart from `held`: Show my
    // phrase's offline() and online() act on `held`, and the hook acts
    // on this flag, so neither undoes the other's hold. A start runs
    // while neither is set.
    @Volatile private var hookStopped = false
    private val networkOffPosted = AtomicBoolean(false)
    // Raised by the debug build's restart hook before its stop: the stop
    // wakes the end-waiter of the start before it as asked to stop, and
    // that waiter must leave the hook's start running. Each start carries
    // the count from when it was asked for (startClient); the hook writes
    // it under the binder's lock.
    @Volatile private var starts = 0
    // The debug build's hook, unregistered at the end; nothing in release.
    private var unhook: () -> Unit = {}
    // The network callback's own thread: its reports, and the
    // unregistration's, reach the runtime in the order they were made.
    private val networkThread = HandlerThread("interweave-network")
    private val networks = Networks()
    private val defaultNetwork = DefaultNetwork()

    /** What the bound Activity calls on the Service. */
    inner class Local : Binder() {
        /**
         * The person came back to the window, perhaps from the permission
         * prompt or the settings page: if the posture runs and network
         * access is now held, start again as the app does.
         */
        @Synchronized
        fun recheck() {
            // Claimed once: a grant arrives as a permission result and a
            // resume together, and two restarts would let the first
            // start's end-waiter stop the second runtime. `mode` leaves
            // NETWORK_DENIED here, before the restart is queued, and the
            // start writes its own answer.
            if (!held && !hookStopped && mode == Native.NETWORK_DENIED && networkGranted()) {
                mode = UNANSWERED
                Log.i(TAG, "network access granted: restarting with the runtime")
                // The person's grant: a lock then prompts (unlock note
                // section 11, L1).
                Native.restartAsked()
                lifecycle.execute { Native.stop() }
                startClient()
            }
        }

        /**
         * Show my phrase: stop the runtime and keep it stopped until
         * [online]; [done] hears, off the main thread, whether it stopped.
         * The Stay-reachable notification goes with it: nothing is
         * reachable while the words show.
         */
        @Synchronized
        fun offline(done: (Boolean) -> Unit) {
            held = true
            lifecycle.execute {
                val stopped = Native.stop()
                main.post { leaveForeground() }
                done(stopped)
            }
        }

        /**
         * The store's screens asked: start the client again, as a launch
         * does -- after Try again, or a discard that recreates the store.
         * Not while Show my phrase, or the debug build's STOP, holds the
         * service stopped.
         */
        @Synchronized
        fun restart() {
            if (held || hookStopped) return
            mode = UNANSWERED
            startClient()
        }

        /**
         * The last start was refused until the person authenticates: a
         * return that finds the key opens now starts it again (unlock note
         * section 11, L2: the bind runs silently).
         */
        fun locked(): Boolean = mode == Native.REFUSED_USER_NOT_AUTHENTICATED

        /**
         * The last start was refused with the profile in use: a recreation
         * that keeps the binding starts it again, as a return does by
         * binding anew (identity note section 6, A return or a
         * recreation). While a start runs `mode` is UNANSWERED, so this is
         * false then and a recreation does not start a second (BLOCKED on
         * a device run: ui-slint's views.rs, the `IdStartBusy` after the
         * bound block).
         */
        fun busy(): Boolean = mode == Native.REFUSED_LOCK_HELD

        /**
         * The words are gone: start again, as a launch does -- unless the
         * debug build's STOP still holds the service stopped, which its
         * START ends.
         */
        @Synchronized
        fun online() {
            if (!held) return
            held = false
            if (hookStopped) return
            mode = UNANSWERED
            startClient()
        }
    }

    override fun onCreate() {
        super.onCreate()
        alive = true
        channels()
        watchNetworks()
        startClient()
        unhook = DebugHooks.register(this, { platformRestart() }, { platformStop() }, { platformStart() })
    }

    /**
     * The start a platform restart under Stay reachable runs, in this
     * process: no person asked for it, so a lock then prompts only as a
     * window in front decides (unlock note section 11, L3 and L4). The
     * debug build's adb hook runs it (DebugHooks, section 8: a refusal the
     * phone cannot produce on demand); the process's own state, a
     * declined prompt included, is kept, which a killed process would
     * lose. Not while Show my phrase, or the debug STOP, holds the
     * service stopped.
     */
    private fun platformRestart() {
        synchronized(binder) {
            if (held || hookStopped) {
                Log.i(TAG, "restart hook: held stopped, not restarting")
                return
            }
            Log.i(TAG, "restart hook: restarting as the platform would")
            starts += 1
            mode = UNANSWERED
            lifecycle.execute { Native.stop() }
            startClient()
        }
    }

    /**
     * The debug build's adb STOP: stop the runtime and keep it stopped
     * until [platformStart], the Activity staying in front and bound,
     * as Show my phrase's offline() holds it -- the service's stopped
     * period, which [platformRestart]'s stop and start back to back
     * cannot hold. The count is raised, as the restart hook raises it,
     * so the end-waiter the stop wakes leaves the hook's start alone.
     * Its hold is its own ([hookStopped]): while the words hold the
     * service offline it is already stopped, so the hook records its
     * own hold, and the words' end then starts nothing.
     */
    private fun platformStop() {
        synchronized(binder) {
            if (hookStopped) {
                Log.i(TAG, "stop hook: stopped already")
                return
            }
            hookStopped = true
            starts += 1
            if (held) {
                Log.i(TAG, "stop hook: the words hold it offline, recorded")
                return
            }
            Log.i(TAG, "stop hook: stopping, and staying stopped")
            lifecycle.execute {
                // Said once the runtime is down: what a device case waits
                // for before it judges the form over a stopped service.
                Log.i(TAG, "stop hook: stopped, answered ${Native.stop()}")
                main.post { leaveForeground() }
            }
        }
    }

    /**
     * The debug build's adb START: the start [platformStop] held back,
     * unless Show my phrase holds the service offline, whose end starts it.
     */
    private fun platformStart() {
        synchronized(binder) {
            if (!hookStopped) {
                Log.i(TAG, "start hook: not stopped by the hook, nothing to start")
                return
            }
            hookStopped = false
            if (held) {
                Log.i(TAG, "start hook: the words hold it offline, not starting")
                return
            }
            Log.i(TAG, "start hook: starting again")
            starts += 1
            mode = UNANSWERED
            startClient()
        }
    }

    /**
     * Report the platform's networks to the runtime (plan section 20 step
     * 5): registered before the start, so the runtime hears them at its
     * start, and a restarted runtime too, though the callback reports
     * each network only once (android-platform's `network`).
     */
    private fun watchNetworks() {
        networkThread.start()
        val handler = Handler(networkThread.looper)
        // Every network the platform reports to this app, with INTERNET or
        // without: an address of this host outside the view counts as on
        // no local network (ADR-0052 rule 10, A 2026-10-27), so a LAN the
        // request dropped would be hidden. What the INTERNET removal
        // admits, measured on the Pixel 9a (2026-10-27): not a Wi-Fi with
        // no uplink -- one carries INTERNET, unvalidated, and was heard
        // before -- but a network the platform marks LOCAL_NETWORK, which
        // has no INTERNET: this phone's own hotspot, reported to an app
        // only from target SDK 37 (ENABLE_MATCH_NON_THREAD_LOCAL_NETWORKS);
        // below it that address is rule 10's recorded limit. A VPN
        // included: the default request leaves it out. Restricted and
        // untrusted networks stay out, as the platform keeps them from an
        // app; and the platform adds FOREGROUND to an app's listen, so a
        // background network is not reported to it.
        val request = NetworkRequest.Builder()
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
            .build()
        handler.post { Native.networkWatching() }
        val connectivity = getSystemService(ConnectivityManager::class.java)
        connectivity.registerNetworkCallback(request, networks, handler)
        // Which network is the default: its resolvers and Private DNS are
        // the ones the runtime takes (CONNECTIVITY.md section 14).
        connectivity.registerDefaultNetworkCallback(defaultNetwork, handler)
    }

    /** The callback, unregistered; its last report, then the thread, end. */
    private fun unwatchNetworks() {
        val connectivity = getSystemService(ConnectivityManager::class.java)
        connectivity.unregisterNetworkCallback(networks)
        connectivity.unregisterNetworkCallback(defaultNetwork)
        Handler(networkThread.looper).post {
            Native.networkUnwatched()
            networkThread.quitSafely()
        }
    }

    /**
     * Each network's addresses and transports as it reports them, and its
     * loss. What the transports mean is android-platform's to decide.
     */
    private class Networks : ConnectivityManager.NetworkCallback() {
        // The platform calls this after onAvailable, before the first
        // onLinkPropertiesChanged, and again whenever the capabilities
        // change.
        override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) {
            Native.networkTransports(
                network.networkHandle,
                capabilities.hasTransport(NetworkCapabilities.TRANSPORT_VPN),
                capabilities.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR),
                // Named from API 35; no older phone has one.
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM &&
                    capabilities.hasTransport(NetworkCapabilities.TRANSPORT_SATELLITE),
            )
        }

        // The platform calls this right after the first
        // onCapabilitiesChanged, and on every change of the network's
        // addresses: the whole set each time.
        override fun onLinkPropertiesChanged(network: Network, link: LinkProperties) {
            Native.networkLink(
                network.networkHandle,
                wire(link.linkAddresses.map { it.address }),
                wire(link.dnsServers),
                // The platform names a host in strict mode; opportunistic
                // mode has none.
                if (link.isPrivateDnsActive) link.privateDnsServerName else null,
            )
        }

        /** Each address its length, then its bytes (`addresses_from_wire`). */
        private fun wire(addresses: List<InetAddress>): ByteArray {
            val wire = ByteArrayOutputStream()
            for (address in addresses) {
                val bytes = address.address
                wire.write(bytes.size)
                wire.write(bytes)
            }
            return wire.toByteArray()
        }

        override fun onLost(network: Network) {
            Native.networkLost(network.networkHandle)
        }
    }

    /** Which network is the default, and its going. */
    private class DefaultNetwork : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            Native.networkDefault(network.networkHandle)
        }

        override fun onLost(network: Network) {
            Native.networkDefault(0)
        }
    }

    /** Start the client on the lifecycle executor, and act on its answer. */
    private fun startClient() {
        // The count of hook restarts when this start is asked for, not
        // when it answers: a start still queued or running when the hook
        // fires would otherwise take the hook's count, and its end-waiter,
        // woken by the hook's stop, would stop the hook's runtime (#582
        // review F1).
        val start = starts
        lifecycle.execute {
            // A start that throws counts as a refusal: it must still end
            // the foreground state below, not leave it to nobody.
            // Without network access (API 37+ makes INTERNET a runtime
            // permission) the store still opens: the network-denied
            // posture, and the same for a runtime the platform refused its
            // sockets (human-client-android.md, "Runtime permissions and
            // the network-denied state", steps 3 and 6).
            var answer =
                if (networkGranted()) call("start") { Native.start(dataDir.absolutePath) }
                else Native.REFUSED_NETWORK_DENIED
            if (answer == Native.REFUSED_NETWORK_DENIED) {
                answer = call("startWithoutNetwork") { Native.startWithoutNetwork(dataDir.absolutePath) }
            }
            mode = answer
            Log.i(TAG, "start answered $answer")
            if (answer == Native.NETWORK_DENIED && startCommanded) networkOff()
            if (answer == Native.STAY_REACHABLE) {
                // Started, so that it outlives the Activity's binding.
                startForegroundService(Intent(this, NetworkService::class.java))
            } else {
                // Not Stay reachable, or nothing runs: no foreground service
                // and no "Stay reachable is on" -- a sticky restart posts it
                // before the answer is known (review F1). A bound Activity
                // keeps the Service; nothing else does.
                main.post { leaveForeground() }
            }
            if (answer >= 0) {
                Thread({ awaitEnd(start) }, "interweave-end").start()
                if (!relaying) {
                    // Once per Service: a restart keeps the one loop.
                    relaying = true
                    Thread({ relayNotices() }, "interweave-notices").start()
                }
            }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // A start command comes only for Stay reachable; the notification
        // goes up within the platform's limit for a started foreground
        // service, whatever the runtime is doing.
        startForeground(
            ONGOING_ID,
            ongoing(),
            ServiceInfo.FOREGROUND_SERVICE_TYPE_REMOTE_MESSAGING,
        )
        // The start may have answered already, before this command reached
        // the main thread: its withdrawal then ran first and found nothing
        // to withdraw, so withdraw here (review of #255, F1's ordering).
        // The platform requires startForeground once a foreground start was
        // asked, so it goes up first either way.
        startCommanded = true
        val answer = mode
        if (answer == Native.NETWORK_DENIED) networkOff()
        if (answer != UNANSWERED && answer != Native.STAY_REACHABLE) {
            leaveForeground()
            return START_NOT_STICKY
        }
        return START_STICKY
    }

    override fun onBind(intent: Intent?): IBinder = binder

    override fun onDestroy() {
        alive = false
        unhook()
        unwatchNetworks()
        // Off the main thread, and after any start still running: stop
        // waits for the grace, and a start after it finds the lock free.
        lifecycle.execute { Log.i(TAG, "stop answered ${Native.stop()}") }
        super.onDestroy()
    }

    /** [body]'s answer, a throw counting as a refusal that is logged. */
    private inline fun call(what: String, body: () -> Int): Int =
        try {
            body()
        } catch (e: RuntimeException) {
            Log.e(TAG, "$what threw", e)
            START_THREW
        }

    /** Whether the platform gives this app network access. */
    private fun networkGranted(): Boolean =
        checkSelfPermission(Manifest.permission.INTERNET) == PackageManager.PERMISSION_GRANTED

    /**
     * Step 5: Stay reachable restarted without network access. Post ONE
     * notification -- network access is off, open the app -- and end the
     * started state; no retry loop, no silent end.
     */
    private fun networkOff() {
        if (!networkOffPosted.compareAndSet(false, true)) return
        Log.i(TAG, "Stay reachable restarted without network access: one notice, then end")
        getSystemService(NotificationManager::class.java).notify(
            NETWORK_OFF_ID,
            Notification.Builder(this, REACHABLE_CHANNEL)
                .setSmallIcon(R.drawable.ic_stat_interweave)
                .setContentTitle(Native.text(Text.NETWORK_OFF_TITLE, 0))
                .setContentText(Native.text(Text.NETWORK_OFF_BODY, 0))
                .setContentIntent(opening())
                .setAutoCancel(true)
                .build(),
        )
        main.post { leaveForeground() }
    }

    /** Withdraw the Stay-reachable notification and the started state. */
    private fun leaveForeground() {
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    /**
     * The runtime was asked to stop (its admin port, or a stop): end.
     * [start] is the count of hook restarts when this runtime started.
     */
    private fun awaitEnd(start: Int) {
        val ended = Native.waitEnded()
        // A stop for Show my phrase is offline()'s, and its restart
        // online()'s; a stop for the restart hook is followed by the
        // hook's start: this waiter neither stops nor restarts either.
        if (!alive || held || hookStopped || start != starts) return
        when (ended) {
            Native.ENDED_ASKED, Native.ENDED_RUNTIME -> {
                // Asked to stop, or the runtime ended on its own (not a
                // request, but the same answer): stop it, release what it
                // held, and end the started state; a bound Activity then
                // shows the service as not running.
                Log.i(TAG, if (ended == Native.ENDED_ASKED) "asked to stop" else "the runtime ended on its own")
                lifecycle.execute { Native.stop() }
                main.post { leaveForeground() }
            }
            Native.ENDED_AVAILABILITY -> {
                // The person's Stay-reachable choice moved the mode:
                // restart in it rather than wait for the next start
                // (ADR-0041 A 2026-10-10).
                // Under the binder's lock, as the hook restarts: a hook
                // between this stop and this start would put the hook's
                // start between them, and this one would carry its count.
                synchronized(binder) {
                    if (held || hookStopped || start != starts) return
                    Log.i(TAG, "the availability changed: restarting")
                    lifecycle.execute { Native.stop() }
                    startClient()
                }
            }
        }
    }

    /**
     * Post what the notices ask (identities section 9): the plan the
     * runtime decided (android-platform's `NoticePlan`), which this
     * renders. The words of it are the runtime's.
     */
    private fun relayNotices() {
        val manager = getSystemService(NotificationManager::class.java)
        // A relay's start, its take of a change, every post and the end's
        // cancel are made under [noticeLock], and a take is refused to a
        // relay that is no longer the current one (`waitNotices`), so a
        // relay that took a change is still the current one through the
        // post that follows: a newer relay's start waits for the lock, and
        // the change is either this relay's, posted whole with its alert,
        // or the newer relay's. The blocking wait is made outside the
        // lock and takes nothing ([Native.awaitNotices]), so a newer
        // relay's start does not wait on an older relay's wait.
        val relay = synchronized(noticeLock) {
            val relay = Native.beginNotices()
            // [noticesPosted] is what this process asked the system to
            // show: notify() enqueues asynchronously, so the shade can
            // still lack an older relay's last post when this one reads
            // it. The shade is read for a previous process's leftovers
            // (notifications and their summary a dead process left),
            // and the first plan cancels whichever of the two it no
            // longer holds. The read is after the start, so no post of a
            // superseded relay is made after it: the lock orders them.
            val shown: Set<String> = manager.activeNotifications
                .filter { it.id == MESSAGES_ID }
                .mapNotNull { it.tag }
                .toSet()
            // The first answer is the plan as it is now, not the next
            // change: in a new process nothing changes until an arrival,
            // and what a dead one left would stay while its identity is
            // read in a focused window.
            post(manager, NoticePlan.parse(Native.noticesNow()), noticesPosted + shown)
            relay
        }
        while (alive) {
            Native.awaitNotices(relay, NOTICE_WAIT_MS)
            val current = synchronized(noticeLock) {
                // The take is refused to a superseded relay, so the
                // change stays for the current one.
                val plan = Native.waitNotices(relay, 0)
                if (plan != null) {
                    post(manager, NoticePlan.parse(plan), noticesPosted)
                    true
                } else {
                    Native.noticesCurrent(relay)
                }
            }
            if (!current) break
        }
        // A superseded relay withdraws nothing: the tags are the newer one's.
        synchronized(noticeLock) {
            if (Native.noticesCurrent(relay)) {
                for (tag in noticesPosted) {
                    manager.cancel(tag, MESSAGES_ID)
                    if (tag != SUMMARY_TAG) noticesCancelled.add(tag)
                }
                noticesPosted.clear()
                noticesDrawn.clear()
            }
        }
    }

    /**
     * Post [plan], withdraw what [before] holds and it no longer does, and
     * record what is posted in [noticesPosted]; each post [spaced].
     * Called with [noticeLock] held.
     *
     * The rule (identities section 9: another identity's notification
     * "stays until that identity is in front of a focused window or
     * leaves the list, or until the person dismisses the notification";
     * news for an identity raises or updates that identity's
     * notification), read once per call from what the system shows
     * ([NotificationManager.getActiveNotifications]): an identity's
     * notification the system shows drawing what the plan draws is not
     * posted again, each post counting towards the system's rate for the
     * package; one shown drawing anything else (an update the system
     * shed) is posted; one the system does not show is posted unless it
     * was posted as this plan draws it ([noticesDrawn]) and the person
     * then dismissed it, which is theirs to keep: only news for that
     * identity, a plan that draws it otherwise, brings it back. A
     * skipped post alerts nothing by itself (GROUP_ALERT_SUMMARY).
     * Run on the A40 (2026-12-05) by identity_change.rs:
     * an_arrival_while_the_service_is_recreated_alerts_once and
     * a_post_that_does_not_alert_stays_silent_across_a_service_stop_and_start
     * (a shown notification is skipped, and no alert);
     * opening_a_notification_from_the_shade_opens_the_identity_or_the_switcher
     * (a tap on the summary cancels no child: the other identity's stays
     * shown while the front identity's is read in the window); and
     * a_dismissed_childs_identity_stays_dismissed_until_its_own_news
     * (a dismissed child stays away from another identity's news and
     * comes back with its own).
     *
     * A notification this process cancelled and has not posted since
     * ([noticesCancelled]) is posted even when the system still lists
     * it: a cancel is carried out after it is asked, so the system can
     * list a notification whose withdrawal is on its way. A skip because
     * the system shows the plan's drawing records that drawing, so a
     * leftover of a dead process that the person then dismisses counts
     * as dismissed. No test reaches either: the first is a window of the
     * notification service's own queue, milliseconds, below what a case
     * driven over adb can place a step in; the second needs an arrival
     * counted between a new process's start and the relay's first post
     * (the counts start empty, so without one that post withdraws the
     * leftover), which no case can time. Both rest on the reasoning
     * here and on the plan's section 30 note "2026-12-05 (ii), step 3
     * on Android: the device cases ran on one phone, the A40".
     *
     * The summary is posted with every plan that has one: it carries
     * the alert. A first post the system shed without showing is not
     * told apart from one the person dismissed, and is posted again only
     * with its identity's next change.
     */
    private fun post(manager: NotificationManager, plan: NoticePlan, before: Set<String>) {
        val now = HashSet<String>()
        val shown = HashMap<String, String>()
        for (n in manager.activeNotifications) {
            val tag = n.tag
            if (n.id != MESSAGES_ID || tag == null || tag == SUMMARY_TAG) continue
            val extras = n.notification.extras
            shown[tag] = drawing(
                n.notification.visibility == Notification.VISIBILITY_SECRET,
                extras.getCharSequence(Notification.EXTRA_TITLE)?.toString() ?: "",
                extras.getCharSequence(Notification.EXTRA_SUB_TEXT)?.toString(),
            )
        }
        // Every identity notification is hidden on a locked screen
        // outright (NoticePlan.secret) and the group's summary, public,
        // is the one entry there, also with one identity held.
        for (item in plan.items) {
            val tag = if (item.identity.isEmpty()) SOLO_TAG else item.identity
            now.add(tag)
            val drawn = drawing(item.secret, item.title, item.subtext)
            val showing = shown[tag]
            val skip = if (showing != null) {
                showing == drawn && tag !in noticesCancelled
            } else {
                noticesDrawn[tag] == drawn
            }
            if (skip) {
                noticesDrawn[tag] = drawn
                continue
            }
            spaced { manager.notify(tag, MESSAGES_ID, identityNotice(item, plan.alert)) }
            noticesCancelled.remove(tag)
            noticesDrawn[tag] = drawn
        }
        plan.summary?.let { summary ->
            now.add(SUMMARY_TAG)
            spaced { manager.notify(SUMMARY_TAG, MESSAGES_ID, summaryNotice(plan, summary)) }
        }
        for (tag in before - now) {
            manager.cancel(tag, MESSAGES_ID)
            if (tag != SUMMARY_TAG) noticesCancelled.add(tag)
        }
        noticesPosted.clear()
        noticesPosted.addAll(now)
        noticesDrawn.keys.retainAll(now)
    }

    /**
     * [enqueue] made no sooner than [NOTICE_ENQUEUE_SPACING_MS] after
     * the last one, across plans and relays. The system sheds an update
     * of a package that enqueues faster than five a second ("Shedding"
     * in its log), and a shed update leaves a count behind. A wait after
     * each plan's posts, its count times the spacing, was not enough:
     * a plan's posts went out back to back, and the Pixel 9a shed the
     * summary at a rate it read as 5.2 (2026-12-10). Spaced one by one,
     * the relay's posts -- each identity's notice and the summary, the
     * ones [post] makes -- keep the spacing between any two of them,
     * whatever window the system reads its rate over.
     *
     * Two enqueues of this package are not spaced: [networkOff]'s one
     * notice and [startForeground]'s ongoing one. Both are made on the
     * main or lifecycle thread, which must not sleep, as the service
     * starts; they count toward the same rate, and nothing measured
     * whether they can bring a relay post past it.
     *
     * The wait is made under [noticeLock], which a newer relay's start
     * then waits on for as long as the spacing asks before each of a
     * plan's posts. The wait for a change stays outside the lock. The
     * runtime's plan is the notices as they
     * are at the take, so a wait loses nothing: changes meanwhile are
     * one take. What a phone shows of the spacing is that no update is
     * shed (android-e2e identity_change.rs,
     * several_identities_posting_at_once_shed_no_update); that case does
     * not measure the spacing itself.
     */
    private inline fun spaced(enqueue: () -> Unit) {
        val wait = lastEnqueueAt + NOTICE_ENQUEUE_SPACING_MS - SystemClock.elapsedRealtime()
        if (wait > 0) Thread.sleep(wait)
        enqueue()
        lastEnqueueAt = SystemClock.elapsedRealtime()
    }

    /** What a notification draws, as [post] compares it. */
    private fun drawing(secret: Boolean, title: String, subtext: String?): String =
        "$secret\u001f$title\u001f${subtext ?: ""}"

    /**
     * One identity's notification: the count as its title and, with
     * several identities held, its name as sub-text. Every one is a child
     * of the one group and hidden on a locked screen outright
     * (NoticePlan.secret), for one identity held and for several.
     *
     * Relied on, from the Notification documentation, and proved only by
     * the Pixel device check (identities acceptance 16 and 17), under each
     * of Android's lock-screen settings: VISIBILITY_SECRET "does not
     * reveal any part of this notification on a secure lockscreen", so no
     * child is shown there, whatever Android's "sensitive content" switch
     * says (a VISIBILITY_PRIVATE one would show its count and name when
     * that switch is on); and the group's summary, a separate
     * VISIBILITY_PUBLIC notification, is then the one lock-screen entry.
     * Nothing host-side can show what a lock screen draws.
     */
    private fun identityNotice(item: NoticeItem, alert: Boolean): Notification {
        val builder = Notification.Builder(this, MESSAGES_CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_interweave)
            .setOnlyAlertOnce(!alert)
            .setContentTitle(item.title)
            .setContentIntent(noticing(item.identity.ifEmpty { null }, null))
            .setAutoCancel(true)
            .setGroup(MESSAGES_GROUP)
            .setGroupAlertBehavior(Notification.GROUP_ALERT_SUMMARY)
            .setVisibility(
                if (item.secret) Notification.VISIBILITY_SECRET else Notification.VISIBILITY_PRIVATE,
            )
        item.subtext?.let { builder.setSubText(it) }
        return builder.build()
    }

    /**
     * The group's summary, the lock screen's one entry: public,
     * its content the runtime's public form itself (the app's name,
     * which the platform adds, and one text -- no count, no name), so one
     * identity and several look the same there (acceptance 17) and the
     * summary names nothing after the unlock either. It is posted while
     * any identity has news and cancelled by the relay with the last
     * child. It is not auto-cancelled: a tap on it, the collapsed group,
     * opens the switcher and cancels no child, which stay until section
     * 9's own rules clear them (identity_change.rs,
     * opening_a_notification_from_the_shade_opens_the_identity_or_the_switcher).
     */
    private fun summaryNotice(plan: NoticePlan, summary: NoticeSummary): Notification =
        Notification.Builder(this, MESSAGES_CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_interweave)
            .setOnlyAlertOnce(!plan.alert)
            .setContentTitle(plan.public)
            .setContentIntent(noticing(null, summary.withNews))
            .setGroup(MESSAGES_GROUP)
            .setGroupSummary(true)
            // A plan that does not alert asks for no sound from the
            // summary: the children are GROUP_ALERT_SUMMARY, which the
            // platform documents as silencing them under a summary; the
            // summary alerts for itself unless its own behaviour is
            // GROUP_ALERT_CHILDREN, so a plan with no alert asks that.
            // setOnlyAlertOnce by the platform's documentation silences an
            // update of a notification already showing, not the summary
            // a relay posts first after a restart or a swipe-dismiss,
            // which is a new post. Both are platform documentation, to be
            // checked on a device (identities acceptance 16 and 17), not
            // by a host test. (No API 31 setSilent: the framework builder
            // has none, the androidx one does.)
            .setGroupAlertBehavior(
                if (plan.alert) Notification.GROUP_ALERT_SUMMARY else Notification.GROUP_ALERT_CHILDREN,
            )
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .build()

    /**
     * An intent that opens the app at a notification: [identity]'s, or
     * the one of no identity (the summary) with the identities that had
     * [news]. PendingIntents match on everything but extras, so each
     * carries its own data and request code, and the latest extras
     * replace the earlier ones of the same notification.
     */
    private fun noticing(identity: String?, news: List<String>?): PendingIntent {
        val intent = Intent(this, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
            .setData(Uri.fromParts("interweave-notice", identity ?: SUMMARY_TAG, null))
            .putExtra(NOTICE_OPENED, true)
            .putExtra(NOTICE_IDENTITY, identity)
            .putExtra(NOTICE_NEWS, news?.joinToString(NEWS_SEPARATOR) ?: "")
        return PendingIntent.getActivity(
            this,
            (identity ?: SUMMARY_TAG).hashCode(),
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    }

    private fun channels() {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(
                REACHABLE_CHANNEL,
                Native.text(Text.REACHABLE_CHANNEL, 0),
                NotificationManager.IMPORTANCE_LOW,
            ),
        )
        manager.createNotificationChannel(
            NotificationChannel(
                MESSAGES_CHANNEL,
                Native.text(Text.MESSAGES_CHANNEL, 0),
                NotificationManager.IMPORTANCE_DEFAULT,
            ).apply {
                // The channel's setting caps each notification's own: the
                // public summary needs it public. Each identity's
                // notification is VISIBILITY_SECRET itself, so this
                // shows nothing but the summary's public form.
                lockscreenVisibility = Notification.VISIBILITY_PUBLIC
            },
        )
        // An app cannot change a channel's lock-screen setting once the
        // channel exists, and the channel before this one was made
        // private: kept, it would cap the summary to the system's
        // redaction on every install that already has it. So the
        // channel has a new id, and the old one is deleted; a sound or
        // importance the person set on the old channel does not carry.
        manager.deleteNotificationChannel(OLD_MESSAGES_CHANNEL)
    }

    private fun opening(): PendingIntent =
        PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE,
        )

    private fun ongoing(): Notification =
        Notification.Builder(this, REACHABLE_CHANNEL)
            .setSmallIcon(R.drawable.ic_stat_interweave)
            .setContentTitle(Native.text(Text.REACHABLE_TITLE, 0))
            .setContentText(Native.text(Text.REACHABLE_BODY, 0))
            .setContentIntent(opening())
            .setOngoing(true)
            .build()

    companion object {
        private const val TAG = "interweave"
        private const val REACHABLE_CHANNEL = "reachable"
        private const val MESSAGES_CHANNEL = "messages.locked-public"
        private const val OLD_MESSAGES_CHANNEL = "messages"
        private const val ONGOING_ID = 1
        private const val MESSAGES_ID = 2
        private const val NETWORK_OFF_ID = 3
        private const val NOTICE_WAIT_MS = 1000L

        /**
         * Held by a notice relay around its take of a change and the post
         * that follows, around its end's cancel, and by a new relay around
         * its start, its read of the shade and its first post.
         * Process-wide: two Service instances overlap while one is made
         * again, and each runs a relay.
         */
        private val noticeLock = Any()

        /**
         * The tags this process has asked the system to show, the one
         * record of it across relays; read and written under [noticeLock].
         */
        private val noticesPosted = HashSet<String>()

        /**
         * What each posted identity notification draws (its visibility,
         * title and sub-text), so an unchanged one is not posted again;
         * kept with [noticesPosted], under [noticeLock].
         */
        private val noticesDrawn = HashMap<String, String>()

        /**
         * The identity notifications this process cancelled and has not
         * posted since: the system may still list one whose cancel is on
         * its way, which [post] then does not take as shown. One entry
         * per identity's tag this process withdrew and has not posted
         * again (the summary's is not compared as shown, so not kept); under
         * [noticeLock].
         */
        private val noticesCancelled = HashSet<String>()

        /**
         * When [spaced] last enqueued, elapsed-realtime; under [noticeLock].
         * [networkOff] and [startForeground] do not set it.
         */
        private var lastEnqueueAt = 0L

        /**
         * The least time between two enqueues ([spaced]): four a second,
         * under the system's rate of five for a package's notifications,
         * past which it sheds updates.
         */
        private const val NOTICE_ENQUEUE_SPACING_MS = 250L

        /** The group every identity's notification and their summary share. */
        private const val MESSAGES_GROUP = "org.interweave.human.MESSAGES"

        /** The tag of the notification that names no identity. */
        private const val SOLO_TAG = "messages"

        /** The tag of the group's summary, and the data of its intent. */
        private const val SUMMARY_TAG = "summary"

        /** Set on the intent of a notification's open, whichever it was. */
        const val NOTICE_OPENED = "org.interweave.human.NOTICE_OPENED"

        /** The identity a notification was of; absent for the summary. */
        const val NOTICE_IDENTITY = "org.interweave.human.NOTICE_IDENTITY"

        /** The identities with news when it was posted, joined by [NEWS_SEPARATOR]. */
        const val NOTICE_NEWS = "org.interweave.human.NOTICE_NEWS"

        /** Unit separator: no key or name holds one (the runtime strips them). */
        const val NEWS_SEPARATOR = "\u001f"

        /** `mode` before the start answers; never an answer. */
        private const val UNANSWERED = Int.MIN_VALUE

        /** A start that threw, read as a refusal. */
        private const val START_THREW = Int.MIN_VALUE + 1

        /** Start and stop, in order, one at a time, for the process. */
        private val lifecycle: ExecutorService = Executors.newSingleThreadExecutor()
    }
}
