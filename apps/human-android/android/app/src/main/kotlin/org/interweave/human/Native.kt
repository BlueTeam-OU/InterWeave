// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
package org.interweave.human

/**
 * The native library's entry points (`apps/human-android/src/jni.rs`).
 * Every call that BLOCKS is made off the main thread; the Service runs
 * start and stop on one executor, so they never overlap.
 */
internal object Native {
    init {
        System.loadLibrary("interweave_human_android")
    }

    /** The profile's effective availability: the runtime is bound to the app. */
    const val FOREGROUND_ONLY = 0

    /** The profile's effective availability: the person chose Stay reachable. */
    const val STAY_REACHABLE = 1

    /**
     * Start the runtime, the store and the facade under [appDataDir], the
     * app's data directory. BLOCKS. Answers the effective availability,
     * [FOREGROUND_ONLY] or [STAY_REACHABLE], or a negative refusal: the
     * reason is in the log, and the window shows the service as not
     * running.
     */
    @JvmStatic external fun start(appDataDir: String): Int

    /**
     * start's refusal when the platform refuses the runtime its sockets
     * (`EmbeddedRefused::NetworkDenied`): a race with the grant or another
     * restriction, answered with the network-denied posture as a withheld
     * permission is (human-client-android.md, "Runtime permissions and
     * the network-denied state", step 6).
     */
    const val REFUSED_NETWORK_DENIED = -12

    /**
     * start's refusal while the key needs the person: the native side
     * answers it with the locked view and, while a window shows, the
     * prompt or the focused notice (unlock note section 11).
     */
    const val REFUSED_USER_NOT_AUTHENTICATED = -10

    /**
     * start's refusal with the profile in use (the runtime's `LockHeld`):
     * a return or a recreation retries it (identity note section 6), and
     * the window shows `IdStartBusy` with Try again.
     */
    const val REFUSED_LOCK_HELD = -14

    /** startWithoutNetwork's answer: the posture runs. */
    const val NETWORK_DENIED = 2

    /**
     * Start the network-denied posture under [appDataDir]: the store and
     * the view hub, no runtime and no endpoint lease. BLOCKS. Answers
     * [NETWORK_DENIED], or a negative refusal (in the log).
     */
    @JvmStatic external fun startWithoutNetwork(appDataDir: String): Int

    /**
     * Wait at most [timeoutMs] for the person to ask, from the window, for
     * the network access the platform withholds; true when they did.
     * BLOCKS.
     */
    @JvmStatic external fun waitNetworkAsk(timeoutMs: Long): Boolean

    /** waitEnded: nothing runs. */
    const val ENDED_NOT_RUNNING = 0

    /** waitEnded: an admin port or a stop asked the runtime to stop. */
    const val ENDED_ASKED = 1

    /** waitEnded: the runtime stopped on its own; no one asked. */
    const val ENDED_RUNTIME = 2

    /** waitEnded: the effective availability changed; restart in it. */
    const val ENDED_AVAILABILITY = 3

    /**
     * Wait until the client ends or must restart. BLOCKS. One of the
     * ENDED_ values above.
     */
    @JvmStatic external fun waitEnded(): Int

    /** Stop the runtime, its store and its facade. BLOCKS for the grace. */
    @JvmStatic external fun stop(): Boolean

    /**
     * Wait at most [timeoutMs] until the messages no window has read have
     * changed for [relay], taking nothing: true when a change is pending
     * and [relay] is the current loop. BLOCKS. The take is [waitNotices],
     * made under the lock that decides which loop is current.
     */
    @JvmStatic external fun awaitNotices(relay: Long, timeoutMs: Long): Boolean

    /**
     * Take the change to the messages no window has read: what to post
     * for them (`NoticePlan.parse` reads it; the empty string withdraws
     * every notice), or null when none is pending or [relay] is not the
     * current loop at the take (the change then stays for the current
     * one). With a [timeoutMs] above zero it BLOCKS.
     */
    @JvmStatic external fun waitNotices(relay: Long, timeoutMs: Long): String?

    /**
     * The notice loop starts: the number [awaitNotices], [waitNotices]
     * and [noticesCurrent] carry. A take an older loop makes after this
     * is refused.
     */
    @JvmStatic external fun beginNotices(): Long

    /**
     * What to post for the notices as they are now, changed or not (the
     * loop's first answer; the empty string withdraws every notice, and it
     * does not alert: android-platform's
     * `the_plan_now_is_answered_unchanged_and_never_alerts`).
     */
    @JvmStatic external fun noticesNow(): String

    /** Whether [relay] is still the loop [beginNotices] last started. */
    @JvmStatic external fun noticesCurrent(relay: Long): Boolean

    /**
     * A notification was opened (identities section 9): [identity] is its
     * identity, empty for the summary or the lock screen's entry, whose
     * [news] are the identities that had news when it was posted, joined
     * by [NetworkService.NEWS_SEPARATOR]. The window applies it when its
     * model is ready; the latest is kept
     * (`only_the_latest_open_is_kept_until_it_is_taken`). Does not wait.
     */
    @JvmStatic external fun noticeOpened(identity: String, news: String)

    /**
     * The Service's network callback was registered: no network is known
     * yet, which is offline until one is reported (plan section 20 step
     * 5). Never waits, nor do the four below
     * (`a_network_report_never_waits_on_a_start`, android-platform's
     * `tests/service.rs`).
     */
    @JvmStatic external fun networkWatching()

    /**
     * The network [network] (its `Network.getNetworkHandle`), the whole of
     * it: its [addresses] and its [dnsServers], each address its length
     * (4 or 16) then its `InetAddress.getAddress` bytes, and its Private
     * DNS host when Private DNS is strict on it, else null.
     */
    @JvmStatic external fun networkLink(
        network: Long,
        addresses: ByteArray,
        dnsServers: ByteArray,
        privateDns: String?,
    )

    /**
     * The transports the network [network]'s capabilities name, at every
     * change of them: whether it is a local network is decided from these
     * in android-platform (ADR-0052 rule 10), where a host test holds it.
     */
    @JvmStatic external fun networkTransports(
        network: Long,
        vpn: Boolean,
        cellular: Boolean,
        satellite: Boolean,
    )

    /** The default network is [network]; 0 when there is none. */
    @JvmStatic external fun networkDefault(network: Long)

    /** The network [network] is gone. */
    @JvmStatic external fun networkLost(network: Long)

    /** The callback was unregistered: the platform's view is unknown. */
    @JvmStatic external fun networkUnwatched()

    /**
     * The platform's touch values for a row's swipe (the message swipe
     * spec, sections 4, 6 and 7): the touch slop and the left and right
     * system gesture insets in dp, a right-to-left layout, the system's
     * animations off, the recommended time a snackbar with a control
     * stays up, in ms, and whether the person set 24-hour time, which every
     * time the app shows follows. Never waits.
     */
    @JvmStatic external fun touch(
        slop: Float,
        edgeLeft: Float,
        edgeRight: Float,
        rtl: Boolean,
        reducedMotion: Boolean,
        recommendedMs: Long,
        hour24: Boolean,
        longPressMs: Long,
    )

    /**
     * Wait at most [timeoutMs] for a swipe to arm; true when one did, and
     * the Activity plays the haptic tick. BLOCKS.
     */
    @JvmStatic external fun waitHaptic(timeoutMs: Long): Boolean

    /** A person-facing text by its key ([Text]), with [count] filled in. */
    @JvmStatic external fun text(key: Int, count: Int): String

    /**
     * Whether the profile's identity opens and its start can run
     * ([IDENTITY_READY]), whether the person must authenticate first
     * ([IDENTITY_AUTHENTICATION_NEEDED]), or where the identity screens
     * start: no record, or one the phone lost. Makes the Keystore cipher
     * the screens use. Call before binding the service. [ready]: this
     * process found it ready before, so only a lock is asked, and a client
     * already running is asked nothing. When the person must authenticate,
     * the native side asks the prompt ([Ask.UNLOCK]) or focuses the locked
     * notice itself; a prompt it asked for a refused start in this showing,
     * not yet answered, answers the check too. While an identity flow
     * lives -- in the window, or kept from the window a recreation ended
     * -- the record is not read and the flow answers: [IDENTITY_FLOW]
     * (4) before its screen shows a service start, [IDENTITY_FLOW_STARTED]
     * (5) while it does.
     */
    @JvmStatic external fun identityState(appDataDir: String, ready: Boolean): Int

    const val IDENTITY_READY = 0

    /**
     * The key needs the person and their last authentication is too old,
     * or the record opens but the start's reseal to a configured
     * user-presence will need the person -- asked whether or not their
     * last authentication is still in its window: bind nothing; the grant
     * of the prompt the native side asks binds or restarts the service.
     */
    const val IDENTITY_AUTHENTICATION_NEEDED = 3

    /**
     * An identity flow shows -- in the window, or kept from the window a
     * recreation ended, for this one -- and its screen shows no service
     * start: set `FLAG_SECURE`, and bind or start nothing, as for the
     * identity screens of a first run. The record is not read: the flow
     * decides it.
     */
    const val IDENTITY_FLOW = 4

    /**
     * An identity flow shows -- in the window, or kept from the window a
     * recreation ended, for this one -- and asked its service start (a
     * held C4 or R4, R2 or R3 held after `IdRestoreOther`'s Continue, or
     * `IdStartBusy` on C4, R4, R3 or R2 after K1): set
     * `FLAG_SECURE`, then decide a start as for [IDENTITY_READY], a busy
     * or locked one retried and one running left alone (identity note
     * section 6, A return to a screen showing `IdStartBusy`). A flow whose
     * screen shows no start answers [IDENTITY_FLOW].
     */
    const val IDENTITY_FLOW_STARTED = 5

    /**
     * The identity screens' next ask of the Activity ([Ask]) in its low
     * [Ask.BITS], its argument above them, or 0. BLOCKS.
     */
    @JvmStatic external fun waitIdentityAsk(timeoutMs: Long): Long

    /**
     * The platform's Back, for the window: a screen with a way back takes
     * it, else [waitLeave] answers true and the Activity finishes.
     */
    @JvmStatic external fun back()

    /** FLAG_SECURE is on for Show my address: it may draw its addresses. */
    @JvmStatic external fun showSecured()

    /** Whether the phone has a camera at all: Scan a code is offered only then. */
    @JvmStatic external fun cameraAvailable(present: Boolean)

    /** One camera frame's luma plane, row by row with `rowStride` bytes a row. */
    @JvmStatic external fun cameraFrame(width: Int, height: Int, rowStride: Int, luma: java.nio.ByteBuffer)

    /** The camera permission refused at Scan a code; `forGood` when it will not be asked again. */
    @JvmStatic external fun cameraDenied(forGood: Boolean)

    /** The camera stopped under the scan (failed to open, or taken away). */
    @JvmStatic external fun cameraClosed()

    /** Back from the app's system settings, opened by Open settings. */
    @JvmStatic external fun settingsReturned()

    /**
     * The PeerId an identity screen's Copy asked to put on the clipboard
     * under [mark] ([Ask.CLIP_COPY]), taken once; empty when a later copy
     * replaced it. Never waits.
     */
    @JvmStatic external fun peerIdClip(mark: Long): String

    /**
     * The removal of the copy marked [mark] ([Ask.CLIP_REMOVE]) found the
     * window unfocused, the device locked, or no clip description from
     * the platform: it waits again. Never waits.
     */
    @JvmStatic external fun peerIdRemovalDeferred(mark: Long)

    /** `KeyguardManager.isDeviceLocked`, read again. Never waits. */
    @JvmStatic external fun deviceLocked(locked: Boolean)

    /**
     * The photo picker's answer to [Ask.PICK_PHOTO]'s request: empty when
     * what was chosen could not be opened, null when nothing was chosen.
     */
    @JvmStatic external fun photoPicked(request: Long, bytes: ByteArray?)

    /**
     * The photo chosen for `request`, opened: its descriptor, detached and
     * owned by the native side from here, read there within `leftMs`, what
     * the open left of the pick's deadline. BLOCKS until read or given up.
     */
    @JvmStatic external fun photoRead(request: Long, fd: Int, leftMs: Long)

    /** True when Back found no way back: finish. BLOCKS. */
    @JvmStatic external fun waitLeave(timeoutMs: Long): Boolean

    /** Whether the service stopped for Show my phrase ([Ask.OFFLINE]). */
    @JvmStatic external fun offline(stopped: Boolean)

    /**
     * The credential prompt's answer, for the identity screens; [unlock]
     * when it was the Unlock prompt, whose cancel is a decline.
     */
    @JvmStatic external fun prompted(granted: Boolean, unlock: Boolean)

    /** An Activity's window started (true) or stopped (false) showing. */
    @JvmStatic external fun shown(shown: Boolean)

    /**
     * The Activity's onDestroy, before super.onDestroy(): whether it is
     * [finishing] -- isFinishing and not changing configurations. An
     * identity flow its window showed ends at a finish, and is kept for
     * the next window otherwise (onboard.rs, window_ended).
     */
    @JvmStatic external fun windowEnding(finishing: Boolean)

    /** The Activity was created anew -- a launch -- not recreated in this process. */
    @JvmStatic external fun launched()

    /** The showing onStart began starts the service again, right after this call (onStart decides it). */
    @JvmStatic external fun showingStarts()

    /** The person's network grant restarts the service: a lock then prompts. */
    @JvmStatic external fun restartAsked()
}

/** What the identity screens ask of the Activity, as `onboard.rs` numbers it. */
internal object Ask {
    const val SECURE_OFF = 2
    const val PROMPT = 3
    const val BIND = 4
    const val FINISH = 5
    const val OFFLINE = 6
    const val ONLINE = 7
    const val UNLOCK = 8
    // The store's screens: start the network service again -- Try again
    // on the recovery screen, and after a confirmed discard, which
    // recreates the store (ADR-0060 decision 6).
    const val RESTART = 9
    // Show my address opened: FLAG_SECURE on, then Native.showSecured.
    const val SHOW_SECURE = 10
    // Scan a code: the camera on (CAMERA asked first if not held), off.
    const val CAMERA_START = 11
    const val CAMERA_STOP = 12
    // Open settings on the camera's denied-for-good line.
    const val OPEN_SETTINGS = 13
    // The own card's Add a photo or Change photo: the photo picker, for
    // the request the ask's argument names.
    const val PICK_PHOTO = 14
    // The editor that asked for a photo closed: its open is cancelled.
    const val PHOTO_CANCEL = 15
    // K1 raised over a running window: FLAG_SECURE on before R2 can draw
    // a word, off by SECURE_OFF as at a launch.
    const val SECURE_ON = 16
    // Copy PeerId on an identity screen: Native.peerIdClip(arg) on the
    // clipboard, the mark arg in the clip's label (identity note 5, 6).
    const val CLIP_COPY = 17
    // IdAlreadyCreated after that copy: the clip cleared if its
    // description's label still carries the mark arg, its content never
    // read (identity note 6).
    const val CLIP_REMOVE = 18

    // The bits of a waited ask that name it: src/ask_word.rs's ASK_BITS,
    // which its test holds to this line.
    const val BITS = 8
}

/** The keys of the texts the platform shows, as `jni.rs` maps them. */
internal object Text {
    const val REACHABLE_CHANNEL = 0
    const val REACHABLE_TITLE = 1
    const val REACHABLE_BODY = 2
    const val MESSAGES_CHANNEL = 3
    const val NETWORK_OFF_TITLE = 5
    const val NETWORK_OFF_BODY = 6
    const val PHRASE_PROMPT_TITLE = 7
    const val UNLOCK_PROMPT_TITLE = 8
}
