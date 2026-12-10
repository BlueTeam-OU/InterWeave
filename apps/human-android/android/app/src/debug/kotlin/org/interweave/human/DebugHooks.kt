// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
package org.interweave.human

import android.Manifest
import android.annotation.SuppressLint
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log

/**
 * The debug build's test hooks, fired from adb (unlock note section 8: a
 * refusal the phone cannot produce on demand is stood in for by a hook,
 * named in the run's record). The release build's DebugHooks registers
 * nothing; this source set is the debug variant's alone.
 *
 * [RESTART] runs the start a platform restart under Stay reachable runs,
 * in the running process:
 *
 *     adb shell am broadcast -a org.interweave.human.debug.RESTART -p org.interweave.human
 *
 * [REFUSE_STORE] makes the next start refuse the store as one that needs
 * recovery, once, with its files left as they are (A16's discard): fire
 * it, then a start -- [RESTART], or a launch -- and the recovery screen
 * shows; its discard is a real one.
 *
 *     adb shell am broadcast -a org.interweave.human.debug.REFUSE_STORE -p org.interweave.human
 *
 * [REFUSE_STORE_KEY] is the same for a store whose key the Keystore
 * invalidated: the next start shows K, whose discard is a real one.
 *
 *     adb shell am broadcast -a org.interweave.human.debug.REFUSE_STORE_KEY -p org.interweave.human
 *
 * [REFUSE_IDENTITY] makes the next start answer that the identity needs
 * recovery, as for a key the platform invalidated, once, with the record
 * left as it is: K1 rises over the window, and a restore with the right
 * phrase is a real one.
 *
 *     adb shell am broadcast -a org.interweave.human.debug.REFUSE_IDENTITY -p org.interweave.human
 *
 * [STOP] stops the network service and keeps it stopped, the Activity
 * staying in front and bound, until [START] starts it again as a launch
 * does (RESTART's stop and start run back to back, which no period of
 * the service stopped can be held across): the form open while the
 * service stops, a Try again while it is stopped and a Create in flight
 * at a stop (identities section 6.2 and acceptance 11f). Its hold is its
 * own, apart from Show my phrase's: [STOP] while the words hold the
 * service offline records it, [START] while they do starts nothing,
 * and the end of the words starts nothing while [STOP] still holds it.
 *
 *     adb shell am broadcast -a org.interweave.human.debug.STOP -p org.interweave.human
 *     adb shell am broadcast -a org.interweave.human.debug.START -p org.interweave.human
 *
 * [HOLD_ADDS] makes each identity add (`admin.endpoints.add`) wait before
 * it is sent, until [RELEASE_ADDS], and says "identity add: held by the
 * debug hook" in the app's log when one waits: a Create in flight by
 * construction, for a kill or a [STOP] to land in (acceptance 10 and 11f).
 * [REFUSE_ADDS] answers each add as a refusal that created nothing (the
 * form's failed line, with no daemon that refuses), also until
 * [RELEASE_ADDS].
 *
 *     adb shell am broadcast -a org.interweave.human.debug.HOLD_ADDS -p org.interweave.human
 *     adb shell am broadcast -a org.interweave.human.debug.REFUSE_ADDS -p org.interweave.human
 *     adb shell am broadcast -a org.interweave.human.debug.RELEASE_ADDS -p org.interweave.human
 *
 * [REFUSE_WRITES] makes the open store refuse every write from then on,
 * as a failing medium does (acceptance item 9 of the migration notice):
 * the session degrades on its next tick and the storage notice rises by
 * the real path. It lasts until the Service stops; the next start's store
 * is writable.
 *
 *     adb shell am broadcast -a org.interweave.human.debug.REFUSE_WRITES -p org.interweave.human
 *
 * [ARRIVE] counts a message's arrival for the identity whose key its
 * [IDENTITY] extra names, as a received message is counted (the hub's
 * `arrival_hook`): read if a focused window shows that identity, its
 * notice otherwise. Nothing crosses a network and no row is stored, so
 * the notice relay and the system's posting are what it exercises on a
 * profile that trusts no peer (identities acceptance 16 and 17). The log
 * says which: "an arrival counted"; "read in the window, nothing counted"
 * (a focused window shows that identity); "no identity held by that key,
 * nothing counted" (a well-formed key the hub does not hold); or that the
 * text is no derived key at all.
 *
 *     adb shell am broadcast -a org.interweave.human.debug.ARRIVE -p org.interweave.human --es identity <key>
 *
 * [SEED_CONTACTS] writes contacts into the next start's store as it
 * opens, once, so Remove from this contact and Move have a contact
 * holding several routes on a phone no peer sends a card to (identities
 * section 10, acceptance 18 and 19): each contact's name, `=`, its routes'
 * PeerIds separated by `,`, contacts separated by `;`, every route under
 * the identity the store opens as. [FORGET_CONTACTS] deletes the contacts
 * named, `;` between them, at the next start's open; a name ending in `*`
 * stands for every name it begins (`0000ada*`). Fire [RESTART] after
 * either; the app's log then says "contacts hook: N contacts seeded" or
 * "contacts hook: N contacts forgotten":
 *
 *     adb shell am broadcast -a org.interweave.human.debug.SEED_CONTACTS -p org.interweave.human --es contacts 'Ada=<peer>,<peer>;Cee=<peer>'
 *     adb shell am broadcast -a org.interweave.human.debug.FORGET_CONTACTS -p org.interweave.human --es contacts 'Ada;Cee'
 *
 * The Service registers the receiver while it runs, asking the sender for
 * DUMP, which adb's shell holds.
 *
 * Two hooks are armed from the launch instead, since a first run's C4 and
 * R4 are held before any Service runs (add-a-peer section 8 item 12):
 * [HOLD_READS_MS] holds the next start's address and trust reads, each
 * answering that many ms after it was asked, and [HOLD_START_MS] holds the
 * next service start that long before it runs, once each:
 *
 *     adb shell am start -n org.interweave.human/.MainActivity --ei holdReadsMs 2000
 *     adb shell am start -n org.interweave.human/.MainActivity --ei holdStartMs 12000
 *
 * [SEAL_ALREADY_PROVISIONED], from the launch too, answers C4's next seal
 * `AlreadyProvisioned` without sealing, once, so `IdAlreadyCreated`
 * shows (identity note section 10 item 18, the Pixel 9a clipboard
 * check). On a profile with no identity (a fresh install, or the
 * app's storage cleared), launch with it, go through creation to C4,
 * press Copy PeerId, then Continue: the notice shows, and pasting in
 * another app by a long press and Paste -- not the keyboard's own
 * clipboard history -- must no longer give the PeerId, with no notice
 * from the platform that InterWeave read the clipboard. Copy something
 * else in another app between Copy and Continue, and that must stay.
 * Nothing was sealed and no identity is on record, so what the notice's
 * own Continue does next is not part of the check. A launch arms it, not
 * a return to a running Activity, so stop the app first:
 *
 *     adb shell am force-stop org.interweave.human
 *     adb shell am start -n org.interweave.human/.MainActivity --ez sealAlreadyProvisioned true
 *
 * [BUSY_STARTS], from the launch too, refuses each of the next that many
 * service starts with the profile in use (the runtime's `LockHeld`), so
 * `IdStartBusy` shows (identity note section 9, acceptance 12 and 15).
 * Alone, the start after C4's, R4's or `IdRestoreOther`'s Continue is
 * refused before the bound; with [HOLD_START_MS] past the 10 s bound,
 * after it, on Chats:
 *
 *     adb shell am start -n org.interweave.human/.MainActivity --ei busyStarts 2
 *     adb shell am start -n org.interweave.human/.MainActivity --ei busyStarts 1 --ei holdStartMs 12000
 */
internal object DebugHooks {
    const val RESTART = "org.interweave.human.debug.RESTART"
    const val REFUSE_STORE = "org.interweave.human.debug.REFUSE_STORE"
    const val REFUSE_STORE_KEY = "org.interweave.human.debug.REFUSE_STORE_KEY"
    const val REFUSE_IDENTITY = "org.interweave.human.debug.REFUSE_IDENTITY"
    const val STOP = "org.interweave.human.debug.STOP"
    const val START = "org.interweave.human.debug.START"
    const val HOLD_ADDS = "org.interweave.human.debug.HOLD_ADDS"
    const val REFUSE_ADDS = "org.interweave.human.debug.REFUSE_ADDS"
    const val RELEASE_ADDS = "org.interweave.human.debug.RELEASE_ADDS"
    const val REFUSE_WRITES = "org.interweave.human.debug.REFUSE_WRITES"
    const val ARRIVE = "org.interweave.human.debug.ARRIVE"
    const val SEED_CONTACTS = "org.interweave.human.debug.SEED_CONTACTS"
    const val FORGET_CONTACTS = "org.interweave.human.debug.FORGET_CONTACTS"
    const val IDENTITY = "identity"
    const val CONTACTS = "contacts"
    const val HOLD_READS_MS = "holdReadsMs"
    const val HOLD_START_MS = "holdStartMs"
    const val SEAL_ALREADY_PROVISIONED = "sealAlreadyProvisioned"
    const val BUSY_STARTS = "busyStarts"
    private const val TAG = "interweave"

    /** The native side of [REFUSE_STORE]: the debug library's alone. */
    @JvmStatic private external fun refuseNextStoreOpen()

    /** The native side of [REFUSE_STORE_KEY]: the debug library's alone. */
    @JvmStatic private external fun invalidateNextStoreKey()

    /** The native side of [REFUSE_IDENTITY]: the debug library's alone. */
    @JvmStatic private external fun refuseNextIdentity()

    /** The native side of [HOLD_ADDS], [REFUSE_ADDS] and [RELEASE_ADDS]: the debug library's alone. */
    @JvmStatic private external fun holdIdentityAdds(mode: Int)

    /** The native side of [REFUSE_WRITES]: the debug library's alone. */
    @JvmStatic private external fun refuseWrites()

    /** The native side of [ARRIVE]: the debug library's alone. */
    @JvmStatic private external fun arrive(identity: String)

    /** The native side of [SEED_CONTACTS]: the debug library's alone. */
    @JvmStatic private external fun seedContacts(contacts: String)

    /** The native side of [FORGET_CONTACTS]: the debug library's alone. */
    @JvmStatic private external fun forgetContacts(contacts: String)

    /** The native side of [HOLD_READS_MS]: the debug library's alone. */
    @JvmStatic private external fun holdNextStartReads(ms: Int)

    /** The native side of [HOLD_START_MS]: the debug library's alone. */
    @JvmStatic private external fun holdNextStart(ms: Int)

    /** The native side of [SEAL_ALREADY_PROVISIONED]: the debug library's alone. */
    @JvmStatic private external fun answerNextSealAlreadyProvisioned()

    /** The native side of [BUSY_STARTS]: the debug library's alone. */
    @JvmStatic private external fun refuseNextStartsBusy(starts: Int)

    /** Arm the launch's hooks from [intent]'s extras, before anything starts. */
    fun fromLaunch(intent: Intent?) {
        val reads = intent?.getIntExtra(HOLD_READS_MS, 0) ?: 0
        val start = intent?.getIntExtra(HOLD_START_MS, 0) ?: 0
        if (reads > 0) holdNextStartReads(reads)
        if (start > 0) holdNextStart(start)
        if (intent?.getBooleanExtra(SEAL_ALREADY_PROVISIONED, false) == true) answerNextSealAlreadyProvisioned()
        val busy = intent?.getIntExtra(BUSY_STARTS, 0) ?: 0
        if (busy > 0) refuseNextStartsBusy(busy)
    }

    /** Hear the hooks on the main thread while [service] runs; the unregistration. */
    // Below API 33 registerReceiver takes no exported flag: a receiver
    // registered at run time is exported there, and DUMP guards it.
    @SuppressLint("UnspecifiedRegisterReceiverFlag")
    fun register(service: Service, restart: () -> Unit, stop: () -> Unit, start: () -> Unit): () -> Unit {
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                when (intent.action) {
                    RESTART -> restart()
                    STOP -> stop()
                    START -> start()
                    HOLD_ADDS -> holdIdentityAdds(1)
                    REFUSE_ADDS -> holdIdentityAdds(2)
                    RELEASE_ADDS -> holdIdentityAdds(0)
                    REFUSE_STORE -> refuseNextStoreOpen()
                    REFUSE_STORE_KEY -> invalidateNextStoreKey()
                    REFUSE_IDENTITY -> refuseNextIdentity()
                    REFUSE_WRITES -> refuseWrites()
                    ARRIVE -> arrive(intent.getStringExtra(IDENTITY) ?: "")
                    SEED_CONTACTS -> seedContacts(intent.getStringExtra(CONTACTS) ?: "")
                    FORGET_CONTACTS -> forgetContacts(intent.getStringExtra(CONTACTS) ?: "")
                }
            }
        }
        val filter = IntentFilter(RESTART).apply {
            addAction(REFUSE_STORE)
            addAction(REFUSE_STORE_KEY)
            addAction(REFUSE_IDENTITY)
            addAction(STOP)
            addAction(START)
            addAction(HOLD_ADDS)
            addAction(REFUSE_ADDS)
            addAction(RELEASE_ADDS)
            addAction(REFUSE_WRITES)
            addAction(ARRIVE)
            addAction(SEED_CONTACTS)
            addAction(FORGET_CONTACTS)
        }
        val main = Handler(Looper.getMainLooper())
        // Exported, since adb's shell is another uid; DUMP is a
        // signature-level permission, which the shell holds.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            service.registerReceiver(receiver, filter, Manifest.permission.DUMP, main, Context.RECEIVER_EXPORTED)
        } else {
            service.registerReceiver(receiver, filter, Manifest.permission.DUMP, main)
        }
        Log.i(TAG, "debug hooks: listening for $RESTART, $STOP, $START, $HOLD_ADDS, $REFUSE_ADDS, $RELEASE_ADDS, $REFUSE_STORE, $REFUSE_STORE_KEY, $REFUSE_IDENTITY, $REFUSE_WRITES, $ARRIVE, $SEED_CONTACTS and $FORGET_CONTACTS")
        return { service.unregisterReceiver(receiver) }
    }
}
