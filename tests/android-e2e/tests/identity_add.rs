// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Add an identity on a phone (plan section 30 step 3; design/2026-11-04-
//! identities.md sections 6.1, 6.2 and 14, items 1, 2, 7, 10 and 20), for
//! what only the OS proves: the Keystore alias a Create seals, a key file
//! and an overlay entry that survive a process death, a switch driven by
//! keys. The app's own screens are stepped as a person with a keyboard
//! steps them (`src/screen.rs`, the debug build's trace), and the rest is
//! read off the phone beside each step: the app's private files by
//! `run-as`, the Keystore's aliases by the instrumentation's `key-info`,
//! the runtime's audit record of an add and the app's `identity add:`
//! lines in logcat.
//!
//! What the trace cannot say, and so no case here reads: whose name a
//! screen shows, or what text the form's line carries. The trace names
//! kinds (pages, focus keys) and, for the identity in front, its place
//! in the held list (`front=<n>`), never a name. The debug build's hooks
//! (`DebugHooks.kt`) hold the add (`HOLD_ADDS`), answer it refused
//! (`REFUSE_ADDS`), and stop and start the network service with the
//! Activity in front (`STOP`, `START`): what a Create in flight at a
//! kill or a stop needs, by construction and not by timing.
//!
//! Every case is `#[ignore]`d: it needs the debug APK, the androidTest
//! APK (`INTERWEAVE_ANDROID_INSTRUMENTATION`, for the Keystore's
//! aliases), `ANDROID_SERIAL`, and a phone whose app holds an identity
//! (and, on API 33+, whose notifications prompt was answered). Each
//! Create case adds an identity and leaves it held: Remove it afterwards
//! from Your identities (`identity_change.rs`'s cases drive the same
//! Remove), and run them one phone at a time, `--test-threads 1`. Reading the Keystore starts
//! the instrumentation, which restarts the app's process: each case
//! reads it last.
//!
//! The pure parts (reading the audit line, the overlay, the key
//! directory, the order of a form's Tab stops) run on the host in this
//! file's other tests.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use interweave_android_e2e_cases::keys;
use interweave_android_e2e_tests::Device as _;
use interweave_android_e2e_tests::adb::{self, AdbDevice, PACKAGE};
use interweave_android_e2e_tests::counterparty::{
    Host, HostAdd, Made, Making, Owed, OwnersClip, accept_hosts_card, add_host_on_phone, caught,
    host_address, keeps_app_running, phone_sdk,
};
use interweave_android_e2e_tests::platform;
use interweave_android_e2e_tests::screen::{
    CaseContact, Screens, Step, holds_no_contact, the_one_new,
};
use interweave_android_e2e_tests::wifi::phone_address;
use interweave_transport_api::EndpointId;

/// How long a screen's answer may take over the phone's own runtime.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long a Create may take: the add's wait is 30 s (identities 6.2),
/// and Done follows it by the card's write.
const CREATE: Duration = Duration::from_secs(90);

/// How long the files must agree, unchanged, before a settle at the
/// start is taken as finished.
const STABLE: Duration = Duration::from_secs(8);

/// The embedded profile's name, as the app's paths and aliases carry it.
const PROFILE: &str = "human-android";

/// The endpoint overlay, under the app's data directory as `run-as`
/// opens it: the entries added through the administrative path
/// (`interweave_profile_config::ENDPOINT_OVERLAY_FILE`, in the state
/// directory beside `AVAILABILITY_OVERLAY`).
const OVERLAY: &str = "interweave/state/profiles/human-android/endpoint-overlay.json";

/// The directory of every held identity's key file
/// (`ENDPOINT_KEYS_DIR`, `<EndpointId>.key`): the added ones' and,
/// since the profile's second form (ADR-0067), the first identity's,
/// which the profile's configuration names and the overlay does not.
const KEY_DIR: &str = "interweave/state/profiles/human-android/endpoint-keys";

/// The profile's configuration, which names the first identity's key
/// (`- key: <EndpointId>.key`, `provision_identity`).
const CONFIG: &str = "interweave/config/profiles/human-android/config.yaml";

/// `E2eCase`'s reading of the app's Keystore aliases (`E2eCase.kt`).
const KEY_INFO: &str = "key-info";

/// The line the debug build's hold of the identity add says when an add
/// waits (android-platform's `add_hold::HELD_LINE`, the text the release
/// library is checked not to carry), and the one its refusal says.
const HELD_LINE: &str = "identity add: held by the debug hook";
const REFUSED_LINE: &str = "identity add: refused by the debug hook";

/// The app's line for a form that asks the first identity's seed
/// (`AddTold::WaitsSeed`'s class).
const SEED_WAIT: &str = "identity add: create waits for the first identity's seed";

/// How long a thing that must not happen is watched for.
const QUIET: Duration = Duration::from_secs(3);

// --- the cases ---------------------------------------------------------

/// Acceptance 7's Android half, and what a restart keeps (identities
/// 6.2, step 4): from Chats, Your identities (or the card editor's
/// overflow while one identity is held), Add, a name typed, Create
/// waited for until the app says it is offered (the first identity's seed
/// was answered), Create pressed. It proves, on the phone:
///
/// - the runtime's audit record names the new `EndpointId` and answers
///   its `admin.endpoints.add` `added`; the overlay lists that id and no
///   other new one; its key file is in `endpoint-keys/`;
/// - the app says the card was saved and the identity is held from now on;
///   Your identities shows with focus on a row, the new identity's (F6),
///   by its index among the held identities;
/// - after a force-stop and a launch (a process death), the overlay and
///   the key directory are as they were, the start says nothing of an
///   identity's key being unusable, Your identities lists every held
///   identity once with no Try again, and the Keystore holds the added
///   identity's alias `interweave.idk1.<profile>.<id>`, its key readable.
///
/// The identity in front is the one it was (the trace's `front=` lines
/// say the first identity at the attach and nothing after), the added
/// identity being held and not fronted.
///
/// What this does NOT prove: that the added endpoint's
/// advertise is off and its trusted set empty (observed from the daemon's
/// `admin.endpoints.list`, which a phone has no client for); that the
/// lease of the added identity is held (a row without Try again is the
/// evidence read, which is the app's own judgement of it); the form's
/// look; or a Create with a photo.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL and INTERWEAVE_ANDROID_INSTRUMENTATION naming it; adds an identity"]
fn a_create_on_the_phone_holds_the_identity_across_a_process_death() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let held_before = 1 + before.added.len();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let opened = s.open_add_identity(PATIENCE);
    passed(&opened, &s);
    // The seed answered in this run: Create offered, the app says so on
    // every form it opens.
    app_line(&mut s, "identity add: create offered", 0, PATIENCE);
    let name = unique_name("phone");
    passed(&s.type_into("add-name", &name), &s);
    passed(&s.press_control("add-create", &[], PATIENCE), &s);
    app_line(&mut s, "identity add: created, card saved", 0, CREATE);
    app_line(
        &mut s,
        "identity add: an identity is held from now on",
        0,
        CREATE,
    );

    // The runtime's own record of the add: the id, and `added`.
    let (id, outcome) = audit(&mut s, "admin.endpoints.add", 0).expect("the add's audit record");
    assert_eq!(outcome, "added", "the add's outcome: {:?}", s.app_log());

    // Done: Your identities, the new row focused (F6): the added
    // identity is the last held, so its row's index is the count held
    // before it.
    until("focus on the new identity's row", || {
        let at = s.mark();
        let _ = s.lines_after(at, &[], Duration::ZERO);
        s.focus().starts_with("identities-row:")
    });
    assert_eq!(
        s.focus(),
        format!("identities-row:{held_before}"),
        "the new row is the one focused, after the {held_before} held"
    );

    assert_eq!(
        fronts(s.trace()),
        [0],
        "the new identity was held, not fronted: {:#?}",
        s.trace()
    );

    let after = disk();
    assert_eq!(
        after.added,
        with(&before.added, &id),
        "the overlay lists the new id and no other new one"
    );
    assert_eq!(
        after.files,
        with(&before.files, &id),
        "the key directory holds the new key and no other new one"
    );

    // A process death: the next launch reads what the Create left.
    passed(&s.launch(PATIENCE), &s);
    let restarted = disk();
    assert_eq!(restarted, after, "a restart changed what the Create left");
    for refusal in [
        "the identity's key is not usable",
        "another identity's key is not usable",
        "the identities held were not taken",
    ] {
        assert!(
            !s.app_log().iter().any(|l| l.contains(refusal)),
            "the start after the death said {refusal:?}: {:#?}",
            s.app_log()
        );
    }
    passed(&s.open_identities_page(PATIENCE), &s);
    let list = s.tab_cycle(40);
    passed(&list, &s);
    let cycle = cycle_of(&list);
    let rows: Vec<&str> = cycle
        .iter()
        .copied()
        .filter(|k| k.starts_with("identities-row:"))
        .collect();
    let want: Vec<String> = (0..=held_before)
        .map(|i| format!("identities-row:{i}"))
        .collect();
    assert_eq!(rows, want, "Your identities lists each identity once");
    assert!(
        !cycle.iter().any(|k| k.starts_with("identities-try-again:")),
        "a held identity whose start failed shows Try again: {cycle:?}"
    );

    // Last: reading the Keystore restarts the app.
    let configured = configured();
    let aliases = keystore_aliases();
    let mine = alias_of(&id);
    let entry = aliases
        .iter()
        .find(|(a, _)| *a == mine)
        .unwrap_or_else(|| panic!("the Keystore holds no {mine:?}: {aliases:?}"));
    assert!(
        !entry.1,
        "the Keystore refused to hand over {mine:?}'s key: {aliases:?}"
    );
    assert_eq!(
        endpoint_aliases(&aliases, &configured),
        restarted.added,
        "the Keystore's identity keys are the overlay's added identities"
    );
}

/// Acceptance 2's Android half, as far as the trace reaches (identities
/// 5, N1 to N10): with the first identity and an added one held, the
/// switch on Chats opened and the added identity's row chosen -- focus
/// back on the switch (F3) -- and then Peers, Trust, Your identities and
/// a conversation each opened and left in front of it, then the switch
/// back to the first identity and the same screens again, the app
/// saying nothing of a failed command on the way. It proves the switch
/// is taken over the Activity's own pump on a phone and that every
/// acting screen opens in front of either identity.
///
/// Which identity is in front is read from the debug build's `front=<n>`
/// trace line (the place of the identity in front in the held list, said
/// at the attach and at every change of it): each switch is done only
/// when the line names the row chosen, the line is the one the screens
/// are opened under, and the lines the whole case said are exactly the
/// attach's, the two switches that put a conversation under each
/// identity, the switch to the added identity and the switch back -- no
/// screen moved the front.
///
/// The conversation each identity's loop opens is the host's
/// (`counterparty.rs`): before the loop one is put under the added
/// identity and then under the first, each by that identity's own host
/// contact (the peer is the profile's, added once under the added
/// identity and answered `unchanged` under the first, its trust given
/// under each), and the conversations, contacts and trust rows are
/// removed after the checks, in front of the identity each belongs to,
/// each by the handle found by difference from what the identity held
/// before, pressed by that handle (`screen.rs`,
/// `a_control_is_pressed_by_its_own_handle_past_other_rows`) and not as a list's first row, which under the first identity
/// is the owner's -- and then the Peers row. The contact is the one
/// exception to "by difference": Contacts' handles are positions in name
/// order, so the case acts on a contact only where it is the identity's
/// sole one (`CaseContact::sole`,
/// `a_contact_is_the_cases_only_when_the_identity_held_none_before`,
/// and again just before each press,
/// `a_contact_is_pressed_only_while_it_is_the_identitys_sole_one`). It therefore refuses to run under an
/// identity that already holds a contact: right after it reads an
/// identity, before it makes anything under it, it fails naming the
/// contacts held (`holds_no_contact`, pinned by
/// `a_contact_is_the_cases_only_when_the_identity_held_none_before`),
/// and its clean-up removes what it made under the identity read before.
/// The first identity is read at the launch and the added one first in
/// the loop, each before anything is made under either, so an identity
/// holding a contact stops the case with nothing made. Where it runs, the FIRST identity holds a host
/// contact, a conversation and the host's trust until the case removes
/// them after its checks (or its clean-up does, on a failure, and says
/// what it could not), and its Chats rows, contacts and trust rows are
/// read before and after, which is why the case needs the owner's
/// word. The host is added by a paste
/// (`add_host_on_phone`), the phone's clipboard held by `OwnersClip` meanwhile.
///
/// What this does NOT prove, and the acceptance asks: that each screen
/// NAMES the identity in front, in words, and shows nothing of the other
/// one's. The trace carries no name (`trace.rs`: "never a person-facing
/// text ... or a name"), so the host knows which identity the app acts
/// as and not what a screen draws for it; and that the row the switcher
/// calls `identity-row:<n>` is the held list's n-th identity -- the
/// `front=` line is the app's own reading of its list, read here against
/// the switcher's row.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "NEEDS THE OWNER'S WORD: it adds a host peer (the profile's) and, under each identity, the host's contact, conversation and trust, and removes them after its checks or, on a failure, in its clean-up, which prints what it could not remove; it refuses to run under an identity that already holds a contact (Contacts' handles are positions, so it could not tell the host's contact from the owner's), failing before it makes anything under that identity; a phone with the debug APK, an identity and an added one (run a_create_on_the_phone_holds_the_identity_across_a_process_death first), ANDROID_SERIAL, INTERWEAVE_ANDROID_INSTRUMENTATION and INTERWEAVE_ANDROID_WIFI_ADDRESS naming it, a host on its LAN; adds the host by a paste, which overwrites the phone's clipboard: the owner's clip is put back where the test code could read and keep it and is otherwise lost, which the case prints"]
async fn the_switch_to_the_added_identity_and_back_is_taken_on_every_acting_screen() {
    let held = disk();
    assert!(
        !held.added.is_empty(),
        "no added identity: run a_create_on_the_phone_holds_the_identity_across_a_process_death first"
    );
    // The identity case answers the PeerId with no runtime and
    // provisions nothing (`AdbDevice::connect`).
    let phone = AdbDevice::connect().peer();
    let host = Host::start().await;
    host.trust(&phone).await;
    let address = host_address(host.port(), phone_address(), &host.peer());
    // At API 30 the clipboard row restarts the app, so it comes before
    // the launch; from API 31 with the app in front (`OwnersClip`).
    let early = (!keeps_app_running(phone_sdk())).then(|| OwnersClip::set(&address));
    let mut s = screens();
    passed(&s.launch(PATIENCE), &s);
    // The attach's line: the first identity is in front at a launch.
    passed(&s.front_is(0, PATIENCE), &s);
    let clip = early.unwrap_or_else(|| OwnersClip::set(&address));
    // The conversation each identity's loop below opens is the host's:
    // one under the added identity (row 1), then one under the first
    // (row 0), which is left in front. The host is a peer of each until
    // the removals after the checks (or the clean-up's, on a failure).
    // What the host's steps made under each identity, found by
    // difference from what the identity held before: every later step
    // acts on these handles, each pressed by its own key. The first identity (row 0) is the
    // owner's own: its first conversation and contact are theirs, so no
    // step here opens, accepts in, hides or deletes "the first row".
    // Every handle is recorded in `made` the moment the case has it, and
    // struck as the case removes it: what a failing case still removes
    // (`Made::clean_up`, after the body below).
    let mut made = Made::default();
    // What each identity held before the host's steps, by row.
    let mut befores: Vec<(usize, Reads)> = Vec::new();
    // The ids by row: the configured identity is row 0, the added one
    // row 1 (one added identity is assumed, as `switch_to(1)` does).
    let first_id = EndpointId::parse_derived(
        configured_ids(&run_as_cat(CONFIG))
            .into_iter()
            .next()
            .expect("the configuration names the first identity"),
    )
    .expect("the first identity's id is derived");
    let added_id =
        EndpointId::parse_derived(held.added.iter().next().expect("an added identity").clone())
            .expect("the added identity's id is derived");
    // The first identity, in front at the launch, is read before the
    // loop: a first identity holding a contact stops the case here, with
    // nothing made under either identity (the loop reads row 1 before
    // making anything under it, and row 0 again after the switch back).
    let (at_launch, _) = reads_and_trust(&mut s);
    println!("READS row 0 at the launch: {at_launch:?}");
    holds_no_contact("the host's contact", &at_launch.contacts)
        .unwrap_or_else(|e| panic!("row 0, before anything is made: {e}"));
    let ran = caught(async {
        for row in [1, 0] {
            passed(&s.switch_to(row, PATIENCE), &s);
            let (before, trust_before) = reads_and_trust(&mut s);
            // The run record carries both reads (the owner's word's condition).
            println!("READS row {row} before: {before:?}");
            befores.push((row, before.clone()));
            // Nothing is made under an identity that holds a contact:
            // Contacts' handles are positions in name order, so the case
            // could not later tell the host's contact from the owner's,
            // and it makes nothing it cannot remove. The clean-up below
            // removes what the rows read before this one made.
            holds_no_contact("the host's contact", &before.contacts)
                .unwrap_or_else(|e| panic!("row {row}: {e}"));
            passed(&s.open_peers(PATIENCE), &s);
            // Peers are profile-level, one per address: the host's add
            // is new under row 1 and makes the one Peers row; under row
            // 0 the profile holds it already and the add answers
            // `unchanged`, the trust step still drawn (trust is per
            // identity).
            let peers_before = handles(&mut s, "row-menu:");
            let expect = if row == 1 {
                HostAdd::New
            } else {
                HostAdd::AlreadyHeld
            };
            // Marked before they are made, so a failure before a
            // handle is recorded is named by the clean-up, not passed
            // over: the Peers row is marked under row 1, where the add
            // is held to `New`; under row 0 it is held to `AlreadyHeld`
            // (`an_add_is_held_to_the_result_it_expects`).
            if row == 1 {
                made.making(Making::Peer);
            }
            made.making(Making::Trust(row));
            add_host_on_phone(&mut s, &clip, expect);
            passed(&s.back_to_conversations(PATIENCE), &s);
            if row == 1 {
                passed(&s.open_peers(PATIENCE), &s);
                let peer = the_one_new(
                    "the host's Peers row",
                    &peers_before,
                    &handles(&mut s, "row-menu:"),
                )
                .unwrap_or_else(|e| panic!("{e}"));
                made.set_peer(peer);
                passed(&s.back_to_conversations(PATIENCE), &s);
            }
            // The host's trust row under this identity, by difference on
            // Trust while the same identity is still in front: within one
            // launch a handle stands for one peer and is not given again,
            // so the one new handle is the host's. Left on Trust, whose
            // Back `accept_hosts_card` takes to Chats.
            passed(&s.open_trust(PATIENCE), &s);
            let trust = the_one_new(
                "the host's trust row",
                &trust_before,
                &handles(&mut s, "remove:"),
            )
            .unwrap_or_else(|e| panic!("row {row}: {e}"));
            made.under(row).trust = Some(trust);
            host.dial_the_phone(&phone).await;
            // The host becomes this identity's contact by its own card,
            // sent to this identity's endpoint and accepted in front of it.
            let id = if row == 0 {
                first_id.clone()
            } else {
                added_id.clone()
            };
            made.making(Making::Chat(row));
            made.making(Making::Contact(row));
            host.send_card(&phone, &id, "host").await;
            // By handle: the card's conversation is the one Chats row this
            // identity did not hold before.
            let chat = accept_hosts_card(&mut s, &before.chats, PATIENCE).unwrap_or_else(|e| {
                panic!("the host's card under row {row}: {e}\n{:#?}", s.trace())
            });
            made.under(row).chat = Some(chat.clone());
            passed(&s.back_to_conversations(PATIENCE), &s);
            passed(&s.open_contacts(PATIENCE), &s);
            // The host's contact as the identity's sole one: the identity
            // held none (checked above), and `sole` refuses none or
            // several after
            // (`a_contact_is_the_cases_only_when_the_identity_held_none_before`);
            // a refusal leaves the contact untouched, and the clean-up
            // says it may be left, with the refusal.
            let contacts = contacts_read(&mut s);
            let contact = CaseContact::sole("the host's contact", &before.contacts, &contacts)
                .unwrap_or_else(|e| {
                    made.contact_untold(row, &e);
                    panic!("row {row}: {e}")
                });
            made.under(row).contact = Some(contact.clone());
            passed(&s.back_to_conversations(PATIENCE), &s);
            passed(&s.start_conversation_with_contact(&contact, PATIENCE), &s);
            passed(&s.back_to_conversations(PATIENCE), &s);
            // The host's direct conversation is the card's: a second new row
            // would be one the cleanup below does not know.
            let chats = handles(&mut s, "conversation:");
            let only = the_one_new("Chats after the contact's start", &before.chats, &chats)
                .unwrap_or_else(|e| panic!("row {row}: {e} (the card's was {chat})"));
            assert_eq!(only, chat, "row {row}: the start made another conversation");
        }
        assert_eq!(
            s.identity_in_front(),
            Some(0),
            "the loop starts with the first identity in front, a conversation under each"
        );
        for (row, who) in [(1, "the added identity"), (0, "the first identity")] {
            passed(&s.switch_to(row, PATIENCE), &s);
            assert_eq!(
                s.identity_in_front(),
                Some(row),
                "{who}: the front after the switch"
            );
            passed(&s.open_peers(PATIENCE), &s);
            passed(&s.back_to_conversations(PATIENCE), &s);
            passed(&s.open_trust(PATIENCE), &s);
            passed(&s.back_to_conversations(PATIENCE), &s);
            passed(&s.open_identities_page(PATIENCE), &s);
            passed(&s.back_to_conversations(PATIENCE), &s);
            // The conversation screen, opened as the HOST's conversation of
            // this row by its handle: Chats' first row may be the owner's.
            let chat = made
                .get(row)
                .and_then(|u| u.chat.clone())
                .expect("a conversation was made under every row");
            passed(
                &s.press_control(
                    &format!("conversation:{chat}"),
                    &["page=conversation"],
                    PATIENCE,
                ),
                &s,
            );
            passed(&s.back_to_conversations(PATIENCE), &s);
            assert_eq!(
                s.identity_in_front(),
                Some(row),
                "{who}: an acting screen moved the front: {:#?}",
                s.trace()
            );
        }
        assert_eq!(
            fronts(s.trace()),
            [0, 1, 0, 1, 0],
            "the attach, the two switches that put a conversation under each identity, the switch and the switch back, and no other change of the front: {:#?}",
            s.trace()
        );
        for problem in ["a command failed", "a command found no running"] {
            assert!(
                !s.app_log().iter().any(|l| l.contains(problem)),
                "the app said {problem:?}: {:#?}",
                s.app_log()
            );
        }

        // The host's conversation, contact and trust removed under each
        // identity, each by the handle the case recorded (not a first
        // row: `a_control_is_pressed_by_its_own_handle_past_other_rows`), and the identity's rows read as they were found; then the
        // Peers row, once.
        for (row, before) in &befores {
            let owed: Vec<Owed> = made
                .owed()
                .into_iter()
                .filter(|o| owed_under(o) == Some(*row))
                .collect();
            for o in owed {
                made.remove(&mut s, &o, PATIENCE)
                    .unwrap_or_else(|e| panic!("removing {o:?}: {e}\n{:#?}", s.trace()));
            }
            let after = reads(&mut s);
            assert_eq!(after.chats, before.chats, "row {row}: Chats rows");
            assert_eq!(after.contacts, before.contacts, "row {row}: Contacts rows");
            assert_eq!(after.trusted, before.trusted, "row {row}: Trust rows");
        }
        for o in made.owed() {
            made.remove(&mut s, &o, PATIENCE)
                .unwrap_or_else(|e| panic!("removing {o:?}: {e}\n{:#?}", s.trace()));
        }
        // The first identity, in front, reads as it did before the case:
        // Chats rows, contacts and trust.
        let first = befores
            .iter()
            .find(|(row, _)| *row == 0)
            .map(|(_, b)| b.clone())
            .expect("row 0 was read");
        assert_eq!(
            s.identity_in_front(),
            Some(0),
            "the cleanup ends on the first identity"
        );
        let after = reads(&mut s);
        println!("READS row 0 after: {after:?}");
        assert_eq!(
            after, first,
            "the first identity's Chats rows, contacts or trust changed"
        );
    })
    .await;
    if let Err(panic) = ran {
        println!("the case failed: removing what it made and did not remove");
        made.clean_up(&mut s, PATIENCE);
        std::panic::resume_unwind(panic);
    }
    host.stop().await;
}

/// The identity a removal is under, `None` for the profile's Peers row.
const fn owed_under(owed: &Owed) -> Option<usize> {
    match owed {
        Owed::Chat { row, .. } | Owed::Contact { row, .. } | Owed::Trust { row, .. } => Some(*row),
        Owed::Peer { .. } => None,
    }
}

/// What an identity held on Chats, Contacts and the Trust page.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Reads {
    chats: BTreeSet<String>,
    contacts: BTreeSet<String>,
    trusted: usize,
}

/// From Chats, the identity in front's rows read, Chats again at the end.
fn reads(s: &mut Screens) -> Reads {
    reads_and_trust(s).0
}

/// [`reads`], and the handles of the Trust page's rows it read, for a
/// difference taken while the same identity stays in front.
fn reads_and_trust(s: &mut Screens) -> (Reads, BTreeSet<String>) {
    let chats = handles(s, "conversation:");
    passed(&s.open_contacts(PATIENCE), s);
    let contacts = contacts_read(s);
    passed(&s.back_to_conversations(PATIENCE), s);
    passed(&s.open_trust(PATIENCE), s);
    let trust = handles(s, "remove:");
    passed(&s.back_to_conversations(PATIENCE), s);
    (
        Reads {
            chats,
            contacts,
            trusted: trust.len(),
        },
        trust,
    )
}

/// On Contacts, its rows' handles from a list the app answered
/// (`Screens::read_contacts`, `a_contacts_read_is_one_the_app_answered`):
/// no Try again and no unread list. An empty set is no contact held once
/// the identity has started, which `read_contacts`' doc says it cannot
/// itself tell; the case's contact steps rest on that.
fn contacts_read(s: &mut Screens) -> BTreeSet<String> {
    s.read_contacts(100)
        .unwrap_or_else(|e| panic!("reading Contacts: {e}\nthe trace: {:#?}", s.trace()))
}

/// The handles of the `prefix` controls on the page in front.
fn handles(s: &mut Screens, prefix: &str) -> BTreeSet<String> {
    s.held_handles(prefix, 100)
        .unwrap_or_else(|e| panic!("reading {prefix}: {e}\nthe trace: {:#?}", s.trace()))
}

/// Acceptance 10's Android half (the kill landing in an add, identities
/// 6.2 steps 1 and 2, plan section 30's note of 2026-11-27 on the
/// pending-add record): the debug build's `HOLD_ADDS` hook arms the
/// hold of `admin.endpoints.add`, Create is pressed, the app says the
/// add is held (`identity add: held by the debug hook`), and only then
/// is the process force-stopped -- the kill lands in a Create in flight
/// by construction, with the key and its record written and the add not
/// sent. The phone then holds the key file and no overlay entry for it,
/// which the case reads at the death before it goes on. After the next
/// start has settled (the overlay, the key directory and the Keystore's
/// identity aliases agree and stay so for 8 s) the phone holds no
/// identity more than before -- the add was never sent, so none can have
/// been made -- and none less, and no key file or Keystore alias is
/// left that no overlay entry names.
///
/// What this does NOT prove: a kill that lands after the add is sent
/// (the hold is before the send; the other side of that line is a kill
/// timed by luck, which no case here makes); that the pending-add
/// record itself is gone (it is in the encrypted store; "the record is
/// gone" is the settle's work seen only by its effect: the key is
/// removed); the daemon's list (`admin.endpoints.list`); nor (n)'s,
/// (o)'s and (s)'s variants.
#[test]
#[ignore = "a phone with the debug APK, an identity, ANDROID_SERIAL and INTERWEAVE_ANDROID_INSTRUMENTATION naming it; the hold is the debug build's HOLD_ADDS hook; adds no identity"]
fn a_process_killed_while_create_runs_is_settled_at_the_next_start() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    passed(&s.open_add_identity(PATIENCE), &s);
    app_line(&mut s, "identity add: create offered", 0, PATIENCE);
    passed(&s.type_into("add-name", &unique_name("killed")), &s);
    hold_adds(&mut s, "HOLD_ADDS", "Hold");
    passed(&s.press_control("add-create", &[], PATIENCE), &s);
    app_line(&mut s, HELD_LINE, 0, PATIENCE);

    // The Create is in flight: its key is made and the add is not sent.
    platform::shell(&["am", "force-stop", PACKAGE]);
    let dead = disk();
    let made: Vec<_> = dead.files.difference(&before.files).collect();
    assert_eq!(
        made.len(),
        1,
        "the held Create had made its key before the add: {dead:?} from {before:?}"
    );
    assert_eq!(
        dead.added, before.added,
        "the held add was sent: the overlay changed"
    );

    passed(&s.launch(PATIENCE), &s);
    // The settle runs at the start: wait until the files agree and stay so.
    let mut agreed_since: Option<Instant> = None;
    let deadline = Instant::now() + PATIENCE + STABLE * 2;
    let settled = loop {
        let now = disk();
        if now.added == now.files {
            let since = *agreed_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= STABLE {
                break now;
            }
        } else {
            agreed_since = None;
        }
        assert!(
            Instant::now() < deadline,
            "not settled: overlay {:?}, key files {:?}, app: {:#?}",
            now.added,
            now.files,
            s.app_log()
        );
        std::thread::sleep(Duration::from_secs(1));
    };
    assert_eq!(
        settled.added, before.added,
        "an identity was added or lost across the kill: {:?} from {:?}",
        settled.added, before.added
    );
    eprintln!(
        "settled: remove audited: {:?}",
        audit(&mut s, "admin.endpoints.remove", 0)
    );

    // Last: reading the Keystore restarts the app.
    let configured = configured();
    let aliases = keystore_aliases();
    assert_eq!(
        endpoint_aliases(&aliases, &configured),
        settled.added,
        "a Keystore key is left that no identity holds, or one is missing"
    );
}

/// Acceptance 11f, first run (identities 6.2, "When the network service
/// stops or starts under the form"): the add form open with a name typed
/// and no Create chosen, the debug build's `STOP` stops the service
/// (the Activity staying in front). The form stays -- no page change --
/// and a stop is a seed not answered: the line and Try again take
/// Create's place. Try again pressed while stopped reaches no daemon:
/// the app says nothing of the add, focus stays on it and the form is
/// as it was. `START` then asks the seed once: one "create waits for the
/// first identity's seed", one "create offered", Create back in its
/// place and Try again gone. Create pressed lands one identity whose
/// alias is the one the typed name makes -- the name survived the stop
/// and the start.
///
/// What this does NOT prove: what the form draws (the trace names no
/// text), only the controls TAB reaches; the typed name is read at the
/// end, from the alias the overlay holds for the identity the Create
/// made; the keyboard's own state. It adds an identity.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the STOP and START hooks; adds an identity"]
fn a_form_open_while_the_service_stops_keeps_its_name_and_asks_the_seed_once_at_the_start() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    passed(&s.open_add_identity(PATIENCE), &s);
    app_line(&mut s, "identity add: create offered", 0, PATIENCE);
    let name = unique_name("stopped");
    passed(&s.type_into("add-name", &name), &s);

    let at_stop = s.mark();
    stop_service(&mut s);
    let stopped = s.tab_cycle(30);
    passed(&stopped, &s);
    let cycle = cycle_of(&stopped);
    assert!(
        cycle.contains(&"add-name") && cycle.contains(&"add-try-again"),
        "a stopped service leaves the form with Try again: {cycle:?}"
    );
    assert!(
        !cycle.contains(&"add-create"),
        "Create is not offered over a seed not answered: {cycle:?}"
    );
    assert_no_page_change(&s, at_stop, "the stop");

    // Try again while stopped: no daemon is reached, and nothing changes.
    refresh(&mut s);
    let said = count(&s, "identity add:");
    passed(&s.press_control("add-try-again", &[], PATIENCE), &s);
    std::thread::sleep(QUIET);
    refresh(&mut s);
    assert_eq!(
        count(&s, "identity add:"),
        said,
        "Try again over a stopped service said something of the add: {:#?}",
        s.app_log()
    );
    let again = s.tab_cycle(30);
    passed(&again, &s);
    let cycle = cycle_of(&again);
    assert_eq!(
        cycle.first(),
        Some(&"add-try-again"),
        "focus stays on Try again (F27): {cycle:?}"
    );
    assert!(!cycle.contains(&"add-create"), "{cycle:?}");

    // The start asks the seed once.
    let asks = count(&s, SEED_WAIT);
    let offers = count(&s, "identity add: create offered");
    start_service(&mut s);
    wait_count(&mut s, "identity add: create offered", offers + 1, PATIENCE);
    std::thread::sleep(QUIET);
    refresh(&mut s);
    assert_eq!(
        count(&s, SEED_WAIT),
        asks + 1,
        "the start asked the seed once: {:#?}",
        s.app_log()
    );
    assert_eq!(
        count(&s, "identity add: create offered"),
        offers + 1,
        "and it was answered once"
    );
    let started = s.tab_cycle(30);
    passed(&started, &s);
    let cycle = cycle_of(&started);
    assert!(
        cycle.contains(&"add-create") && !cycle.contains(&"add-try-again"),
        "Create is back in its place: {cycle:?}"
    );
    assert_no_page_change(&s, at_stop, "the stop and the start");

    // Create lands one identity, of the name that was typed before the stop.
    passed(&s.press_control("add-create", &[], PATIENCE), &s);
    wait_count(&mut s, "identity add: created, card saved", 1, CREATE);
    let (id, outcome) = audit(&mut s, "admin.endpoints.add", 0).expect("the add's audit record");
    assert_eq!(outcome, "added", "{:?}", s.app_log());
    let after = disk();
    assert_eq!(after.added, with(&before.added, &id), "one identity more");
    assert_eq!(after.files, with(&before.files, &id), "and one key");
    assert_eq!(
        added_alias(&run_as_cat(OVERLAY), &id).as_deref(),
        Some(name.as_str()),
        "the identity's alias is the typed name's"
    );
}

/// Acceptance 11f, second run: a Create in flight at the stop. The
/// `HOLD_ADDS` hook holds the add, Create is pressed and the app says
/// the add is held -- the key made, the add not sent, which the phone's
/// files show -- and `STOP` stops the service. The Create ends as an
/// add that ended unknown: the line above Create shows (its focus stop)
/// and Create stays offered, no Try again and no seed asked. After
/// `RELEASE_ADDS` and `START` the form is as it was, asks no seed, and a
/// second Create lands the identity of the same key -- one identity
/// more, one key more, the id the held Create's key made.
///
/// What this does NOT prove: that the line above Create is the unknown
/// line and not another (the trace names no text; the failed and the
/// unknown lines share a focus stop); the card's name (not read here).
/// It adds an identity.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the HOLD_ADDS, RELEASE_ADDS, STOP and START hooks; adds an identity"]
fn a_create_in_flight_at_a_stop_ends_unknown_and_the_second_create_lands_the_one_identity() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    passed(&s.open_add_identity(PATIENCE), &s);
    app_line(&mut s, "identity add: create offered", 0, PATIENCE);
    passed(&s.type_into("add-name", &unique_name("inflight")), &s);
    hold_adds(&mut s, "HOLD_ADDS", "Hold");
    passed(&s.press_control("add-create", &[], PATIENCE), &s);
    app_line(&mut s, HELD_LINE, 0, PATIENCE);

    let held = disk();
    let made: Vec<String> = held.files.difference(&before.files).cloned().collect();
    assert_eq!(made.len(), 1, "the Create made its key: {held:?}");
    assert_eq!(held.added, before.added, "and its add is not sent");

    let at_stop = s.mark();
    stop_service(&mut s);
    let seeds = count(&s, SEED_WAIT);
    let stopped = s.tab_cycle(30);
    passed(&stopped, &s);
    let cycle = cycle_of(&stopped);
    assert!(
        cycle.contains(&"add-line-above") && cycle.contains(&"add-create"),
        "the Create ended unknown, with its line, Create still offered: {cycle:?}"
    );
    assert!(
        !cycle.contains(&"add-try-again"),
        "a form holding a key asks no seed: {cycle:?}"
    );
    assert_no_page_change(&s, at_stop, "the stop");

    hold_adds(&mut s, "RELEASE_ADDS", "Off");
    start_service(&mut s);
    std::thread::sleep(QUIET);
    refresh(&mut s);
    assert_eq!(
        count(&s, SEED_WAIT),
        seeds,
        "the start asked a seed of a form that holds a key: {:#?}",
        s.app_log()
    );
    let started = s.tab_cycle(30);
    passed(&started, &s);
    let cycle = cycle_of(&started);
    assert!(
        cycle.contains(&"add-line-above") && cycle.contains(&"add-create"),
        "the line stays across the start: {cycle:?}"
    );
    assert_eq!(disk(), held, "the stop and the start changed the files");

    passed(&s.press_control("add-create", &[], PATIENCE), &s);
    wait_count(&mut s, "identity add: created, card saved", 1, CREATE);
    let (id, outcome) = audit(&mut s, "admin.endpoints.add", 0).expect("the add's audit record");
    assert_eq!(outcome, "added", "{:?}", s.app_log());
    assert_eq!(id, made[0], "the identity of the key the held Create made");
    let after = disk();
    assert_eq!(after.added, with(&before.added, &id), "one identity more");
    assert_eq!(after.files, with(&before.files, &id), "and no second key");
}

/// Acceptance 11f, third run: the failed line stays across a stop and a
/// start. The `REFUSE_ADDS` hook answers each add as a refusal that
/// created nothing, so Create ends "refused, with nothing created" with
/// no daemon that refuses; the form shows its line above Create. The
/// line, and Create offered, stay across `STOP` and `START`, neither asks
/// a seed, and after `RELEASE_ADDS` a Create lands one identity.
///
/// What this does NOT prove: that the line is the failed one and not the
/// unknown one after the stop (the trace names no text; the app's own
/// line, "refused, nothing created", is read only at the Create).
/// It adds an identity.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the REFUSE_ADDS, RELEASE_ADDS, STOP and START hooks; adds an identity"]
fn the_failed_line_stays_across_a_stop_and_a_start() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    passed(&s.open_add_identity(PATIENCE), &s);
    app_line(&mut s, "identity add: create offered", 0, PATIENCE);
    passed(&s.type_into("add-name", &unique_name("refused")), &s);
    hold_adds(&mut s, "REFUSE_ADDS", "Refuse");
    passed(&s.press_control("add-create", &[], PATIENCE), &s);
    app_line(&mut s, REFUSED_LINE, 0, PATIENCE);
    app_line(
        &mut s,
        "identity add: refused, nothing created",
        0,
        PATIENCE,
    );
    assert_eq!(disk().added, before.added, "a refused add made nothing");

    let at_stop = s.mark();
    let seeds = count(&s, SEED_WAIT);
    for (what, act) in [("the stop", true), ("the start", false)] {
        if act {
            stop_service(&mut s);
        } else {
            start_service(&mut s);
        }
        let cycle = s.tab_cycle(30);
        passed(&cycle, &s);
        let cycle = cycle_of(&cycle);
        assert!(
            cycle.contains(&"add-line-above") && cycle.contains(&"add-create"),
            "the line stays across {what}: {cycle:?}"
        );
        assert!(!cycle.contains(&"add-try-again"), "{what}: {cycle:?}");
    }
    assert_no_page_change(&s, at_stop, "the stop and the start");
    refresh(&mut s);
    assert_eq!(
        count(&s, SEED_WAIT),
        seeds,
        "a seed asked of a form that holds a key"
    );

    hold_adds(&mut s, "RELEASE_ADDS", "Off");
    passed(&s.press_control("add-create", &[], PATIENCE), &s);
    wait_count(&mut s, "identity add: created, card saved", 1, CREATE);
    let (id, outcome) = audit(&mut s, "admin.endpoints.add", 0).expect("the add's audit record");
    assert_eq!(outcome, "added", "{:?}", s.app_log());
    assert_eq!(disk().added, with(&before.added, &id), "one identity more");
}

/// Acceptance 20's Android half, for the add form only (identities 11):
/// the list's Add an identity (or the card editor's overflow and its Add
/// another identity) reached by TAB and ENTER, the form's Tab stops in
/// the reading order -- Name, Family name, `IdentityNewNote`, Create,
/// then the back arrow, the title and the photo buttons the cycle comes
/// round to -- and Back, with nothing typed, closing the form with focus
/// on the control that opened it (F: Back from a form opened from the
/// list is on Add).
///
/// What this does NOT prove: the order read from the back arrow forward
/// (adb has no Shift+Tab before API 31, so the stops before Name are read
/// as the cycle's wrap); the other screens' orders of section 11; a
/// switch access or a physical keyboard's own repeat; Escape (Android's
/// Back is what is sent); and, when the form is opened from the card
/// editor, that focus lands on the overflow button -- the design says "the
/// opener", the card editor's overflow item is gone with the menu, and
/// what the view draws there is read here as `own-options`, which no
/// existing case confirms.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it"]
fn the_add_form_is_reached_and_left_by_keys_in_reading_order() {
    let mut s = screens();
    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let form = s.open_add_identity(PATIENCE);
    passed(&form, &s);
    let opener = form
        .get("opener")
        .and_then(|v| v.as_str())
        .expect("the opener")
        .to_owned();
    app_line(&mut s, "identity add: create offered", 0, PATIENCE);

    let cycle = s.tab_cycle(30);
    passed(&cycle, &s);
    if let Err(why) = form_order(&cycle_of(&cycle)) {
        panic!("{why}; the whole cycle: {:?}", cycle.get("cycle"));
    }

    // Back from the Name field with nothing typed: no discard dialog, the
    // form closed, focus on the opener.
    passed(&s.reach("add-name"), &s);
    passed(
        &s.identity_back(&[&format!("focus={opener}")], PATIENCE),
        &s,
    );
}

// --- the phone's side --------------------------------------------------

/// What the app's private files say of the added identities: the
/// overlay's entries and the key directory's files, by `EndpointId`,
/// the key files of the identities the configuration names left out.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Disk {
    added: BTreeSet<String>,
    files: BTreeSet<String>,
}

fn disk() -> Disk {
    disk_of(
        &run_as_cat(OVERLAY),
        &run_as_ls(KEY_DIR),
        &run_as_cat(CONFIG),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

/// [`Disk`] from the overlay's text, the key directory's listing and
/// the configuration's text.
fn disk_of(overlay: &str, listing: &str, config: &str) -> Result<Disk, String> {
    Ok(Disk {
        added: added_ids(overlay)?,
        files: &key_file_ids(listing) - &configured_ids(config),
    })
}

/// The identities the profile's configuration names: the first one's.
fn configured() -> BTreeSet<String> {
    configured_ids(&run_as_cat(CONFIG))
}

/// A phone in a state no case may start from: a key file no entry names
/// (or the reverse) would be taken for the case's own doing.
fn assert_consistent(d: &Disk, when: &str) {
    assert_eq!(
        d.added, d.files,
        "{when}: the overlay's added identities and the key files disagree"
    );
}

/// `path` under the app's data directory, `""` when there is no such
/// file, which a profile with no added identity has not made.
fn run_as_cat(path: &str) -> String {
    run_as(&["cat", path])
}

fn run_as_ls(path: &str) -> String {
    run_as(&["ls", path])
}

/// `run-as` the app, `args` ending in the path read. Over `adb shell`
/// with no terminal (`-T`, the shell protocol): the command's own exit
/// status and its stderr apart, where `exec-out` gives neither (the
/// Pixel 9a, 2026-12-03: status 0 and `cat`'s complaint on stdout).
fn run_as(args: &[&str]) -> String {
    let out = platform::adb()
        .args(["shell", "-T", "run-as", PACKAGE])
        .args(args)
        .output()
        .expect("adb");
    let path = args.last().expect("run-as reads a path");
    missing_or_text(
        out.status.success(),
        &String::from_utf8_lossy(&out.stdout),
        &String::from_utf8_lossy(&out.stderr),
        path,
    )
    .unwrap_or_else(|e| panic!("run-as {args:?}: {e}"))
}

/// What a `run-as` read of `path` answered: its output when it
/// succeeded, `""` when it failed saying `path` itself does not exist,
/// and what it said for any other failure -- `run-as` refusing the
/// package, or its own data directory missing, is never taken for an
/// empty file.
fn missing_or_text(ok: bool, text: &str, err: &str, path: &str) -> Result<String, String> {
    if ok {
        return Ok(text.to_owned());
    }
    if err.contains(&format!("{path}: No such file")) {
        return Ok(String::new());
    }
    Err(format!("failed: {err}{text}"))
}

/// The Keystore's `interweave.` aliases as the instrumentation lists
/// them, each with whether the Keystore refused to hand the key over.
fn keystore_aliases() -> Vec<(String, bool)> {
    let instrumentation = std::env::var(adb::INSTRUMENTATION_ENV)
        .unwrap_or_else(|_| panic!("{} names the androidTest APK", adb::INSTRUMENTATION_ENV));
    let argv = adb::instrument_argv(
        &instrumentation,
        KEY_INFO,
        &serde_json::Value::Object(serde_json::Map::new()),
    );
    let out = platform::adb().args(&argv).output().expect("adb");
    let read = adb::parse(&String::from_utf8_lossy(&out.stdout));
    assert_eq!(
        read.get(keys::RESULT).and_then(serde_json::Value::as_str),
        Some(keys::PASS),
        "key-info: {read:?}"
    );
    let listed = read
        .get("keys")
        .and_then(serde_json::Value::as_str)
        .and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(t).ok())
        .unwrap_or_else(|| panic!("key-info listed no keys array: {read:?}"));
    listed
        .iter()
        .filter_map(|k| {
            Some((
                k.get("alias")?.as_str()?.to_owned(),
                k.get("refused").is_some(),
            ))
        })
        .collect()
}

/// The Keystore alias of an added identity's key
/// (`interweave.idk1.<profile>.<EndpointId>`, `identity_key.rs`).
fn alias_of(id: &str) -> String {
    format!("interweave.idk1.{PROFILE}.{id}")
}

/// The ids among `aliases` that are added identities' keys: an
/// identity's key, less those of the identities in `configured`.
fn endpoint_aliases(aliases: &[(String, bool)], configured: &BTreeSet<String>) -> BTreeSet<String> {
    let prefix = format!("interweave.idk1.{PROFILE}.");
    aliases
        .iter()
        .filter_map(|(a, _)| a.strip_prefix(&prefix).map(str::to_owned))
        .filter(|id| !configured.contains(id))
        .collect()
}

// --- reading the app's lines -------------------------------------------

fn screens() -> Screens {
    Screens::new(&std::env::var("ANDROID_SERIAL").expect("ANDROID_SERIAL names the phone"))
}

/// Wait for an app line (not the trace) containing `needle` among those
/// from index `from` on.
fn app_line(s: &mut Screens, needle: &str, from: usize, patience: Duration) {
    let deadline = Instant::now() + patience;
    loop {
        assert!(
            Instant::now() < deadline,
            "{needle:?} not said within {patience:?}: {:#?}\nthe trace: {:#?}",
            s.app_log(),
            s.trace()
        );
        let at = s.mark();
        let _ = s.lines_after(at, &[], Duration::ZERO);
        if s.app_log().iter().skip(from).any(|l| l.contains(needle)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// The first audit record of `method` among the app's lines from `from`
/// on, its endpoint and outcome.
fn audit(s: &mut Screens, method: &str, from: usize) -> Option<(String, String)> {
    let at = s.mark();
    let _ = s.lines_after(at, &[], Duration::ZERO);
    s.app_log()
        .iter()
        .skip(from)
        .find_map(|l| audit_record(l, method))
}

/// The app's lines read again, since the launch.
fn refresh(s: &mut Screens) {
    let at = s.mark();
    let _ = s.lines_after(at, &[], Duration::ZERO);
}

/// How many of the app's lines, as last read, contain `needle`.
fn count(s: &Screens, needle: &str) -> usize {
    s.app_log().iter().filter(|l| l.contains(needle)).count()
}

/// Wait until at least `at_least` of the app's lines contain `needle`.
fn wait_count(s: &mut Screens, needle: &str, at_least: usize, patience: Duration) {
    let deadline = Instant::now() + patience;
    loop {
        refresh(s);
        if count(s, needle) >= at_least {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{needle:?} said {} times, not {at_least}, within {patience:?}: {:#?}\nthe trace: {:#?}",
            count(s, needle),
            s.app_log(),
            s.trace()
        );
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// The network service stopped by the debug build's `STOP`, the Activity
/// staying in front; returns once the app says it is down.
fn stop_service(s: &mut Screens) {
    let said = count(s, "stop hook: stopped");
    passed(&s.fire_hook("STOP"), s);
    wait_count(s, "stop hook: stopped", said + 1, PATIENCE);
}

/// The service started again by `START`; returns once a start answered.
fn start_service(s: &mut Screens) {
    let answered = count(s, "start answered");
    passed(&s.fire_hook("START"), s);
    wait_count(s, "start answered", answered + 1, PATIENCE);
}

/// The add's gate set by the hook `hook`; returns once the app says it
/// took the mode `mode` (android-platform's `add_hold::Mode`).
fn hold_adds(s: &mut Screens, hook: &str, mode: &str) {
    let line = format!("add hook: identity adds meet {mode}");
    let said = count(s, &line);
    passed(&s.fire_hook(hook), s);
    wait_count(s, &line, said + 1, PATIENCE);
}

/// No page line since `from`: the form was not left or covered.
fn assert_no_page_change(s: &Screens, from: usize, when: &str) {
    let changed: Vec<_> = s.trace()[from..]
        .iter()
        .filter(|l| l.starts_with("ui-trace page="))
        .collect();
    assert!(
        changed.is_empty(),
        "the page changed across {when}: {changed:?}"
    );
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "{what}: not within {PATIENCE:?}");
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn passed(step: &Step, s: &Screens) {
    assert_eq!(
        step.get(keys::RESULT).and_then(|v| v.as_str()),
        Some(keys::PASS),
        "{step:?}\nthe trace: {:#?}\nthe app's other lines: {:#?}",
        s.trace(),
        s.app_log()
    );
}

/// The identities in front the trace said, in order, a repeat of one
/// not counted: the attach's and then each change.
fn fronts(trace: &[String]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for n in trace
        .iter()
        .filter_map(|l| l.strip_prefix("ui-trace front="))
        .filter_map(|n| n.parse().ok())
    {
        if out.last() != Some(&n) {
            out.push(n);
        }
    }
    out
}

/// The alias of the added entry `id` in the overlay, if it has one.
fn added_alias(overlay: &str, id: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(overlay).ok()?;
    value
        .get("added")?
        .as_array()?
        .iter()
        .find(|e| e.get("key").and_then(|k| k.as_str()) == Some(&format!("{id}.key")))?
        .get("alias")?
        .as_str()
        .map(str::to_owned)
}

/// The visited focus keys of a `tab_cycle` step, in order.
fn cycle_of(step: &Step) -> Vec<&str> {
    step.get("cycle")
        .and_then(|v| v.as_str())
        .map(|c| c.split(' ').collect())
        .unwrap_or_default()
}

/// A name no earlier run of a case used: `stem` and the clock's seconds,
/// lowercase letters and digits alone, since `input text` types no
/// capital.
fn unique_name(stem: &str) -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("{stem}{}", secs % 1_000_000)
}

fn with(set: &BTreeSet<String>, id: &str) -> BTreeSet<String> {
    let mut out = set.clone();
    out.insert(id.to_owned());
    out
}

// --- the parts that run on the host ------------------------------------

/// The `endpoint` and `outcome` of an audit record of `method` in one
/// logcat line, as the app's log writes it
/// (`platform_log.rs`: `<target>: <message> <field>=<value>...`; the
/// runtime's `audit` in `endpoint_set.rs` names the target
/// `interweave::audit`, the message the method).
fn audit_record(line: &str, method: &str) -> Option<(String, String)> {
    let rest = line.split_once("interweave::audit: ")?.1;
    let rest = rest.strip_prefix(method)?;
    // The method must end there: `admin.endpoints.add` is not a prefix
    // match for a longer method's record.
    if !(rest.is_empty() || rest.starts_with(' ')) {
        return None;
    }
    let field = |name: &str| {
        rest.split(' ')
            .find_map(|w| w.strip_prefix(name))
            .map(str::to_owned)
    };
    Some((field("endpoint=")?, field("outcome=")?))
}

/// The `EndpointId`s of the overlay's `added` entries, by their `key`
/// file names; a file with no `added` has none.
///
/// # Errors
/// The text is not JSON, or an entry names no `<id>.key`.
fn added_ids(overlay: &str) -> Result<BTreeSet<String>, String> {
    if overlay.trim().is_empty() {
        return Ok(BTreeSet::new());
    }
    let value: serde_json::Value =
        serde_json::from_str(overlay).map_err(|e| format!("the overlay is not JSON: {e}"))?;
    let Some(added) = value.get("added") else {
        return Ok(BTreeSet::new());
    };
    added
        .as_array()
        .ok_or_else(|| "the overlay's `added` is not a list".to_owned())?
        .iter()
        .map(|e| {
            e.get("key")
                .and_then(|k| k.as_str())
                .and_then(|k| k.strip_suffix(".key"))
                .map(str::to_owned)
                .ok_or_else(|| format!("an added entry names no <id>.key: {e}"))
        })
        .collect()
}

/// The ids of the key files a profile configuration's `key:` lines
/// name (`- key: <EndpointId>.key`).
fn configured_ids(config: &str) -> BTreeSet<String> {
    config
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            l.strip_prefix("- ").unwrap_or(l).strip_prefix("key:")
        })
        .filter_map(|v| v.trim().trim_matches(['"', '\'']).strip_suffix(".key"))
        .map(str::to_owned)
        .collect()
}

/// The ids of the `<id>.key` files a directory listing names.
fn key_file_ids(listing: &str) -> BTreeSet<String> {
    listing
        .lines()
        .filter_map(|l| l.trim().strip_suffix(".key"))
        .map(str::to_owned)
        .collect()
}

/// Whether the focus keys one trip of Tab visited, from the Name field,
/// are the add form's in the reading order of identities 11: Name,
/// Family name, `IdentityNewNote`, the line above Create when one shows
/// (a stop wherever the form shows it, so not asked for), Create, and
/// then, as the wrap comes round to them and each only where drawn, the
/// back arrow, the title, the photo buttons. Stops that are not the
/// form's (the window's, a pane's) are not asked about.
///
/// # Errors
/// What was out of order or missing.
fn form_order(cycle: &[&str]) -> Result<(), String> {
    const HEAD: [&str; 4] = ["add-name", "add-surname", "add-note", "add-create"];
    const TAIL: [&str; 4] = [
        "close-cards",
        "cards-title",
        "add-choose-photo",
        "add-remove-photo",
    ];
    let form: Vec<&str> = cycle
        .iter()
        .copied()
        .filter(|k| *k != "add-line-above")
        .filter(|k| HEAD.contains(k) || TAIL.contains(k))
        .collect();
    if form.len() < HEAD.len() || form[..HEAD.len()] != HEAD {
        return Err(format!(
            "the form's stops from Name are {form:?}, not {HEAD:?} first"
        ));
    }
    let mut at = 0;
    for stop in &form[HEAD.len()..] {
        match TAIL[at..].iter().position(|t| t == stop) {
            Some(p) => at += p + 1,
            None => {
                return Err(format!(
                    "after Create the wrap reaches {:?}, out of the order {TAIL:?}",
                    &form[HEAD.len()..]
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn an_audit_record_gives_the_endpoint_and_outcome_of_its_method_only() {
    let add = "interweave::audit: admin.endpoints.add endpoint=abc234 outcome=added refused=";
    assert_eq!(
        audit_record(add, "admin.endpoints.add"),
        Some(("abc234".into(), "added".into()))
    );
    assert_eq!(audit_record(add, "admin.endpoints.remove"), None);
    assert_eq!(
        audit_record(
            "interweave::audit: admin.endpoints.add_more endpoint=x outcome=added",
            "admin.endpoints.add"
        ),
        None,
        "a longer method is another record"
    );
    assert_eq!(
        audit_record("identity add: created", "admin.endpoints.add"),
        None
    );
    // A refused add names its reason and still an id: the outcome says.
    assert_eq!(
        audit_record(
            "interweave::audit: admin.endpoints.add endpoint=abc outcome=refused refused=exists",
            "admin.endpoints.add"
        ),
        Some(("abc".into(), "refused".into()))
    );
}

#[test]
fn the_overlays_added_entries_and_the_key_directory_are_read_by_id() {
    let overlay = r#"{"enabled":{"x":true},"added":[
        {"key":"abc234.key","alias":"a","enabled":true,"advertise":false},
        {"key":"def567.key","enabled":true,"advertise":false}]}"#;
    assert_eq!(
        added_ids(overlay).unwrap(),
        ["abc234", "def567"].map(String::from).into()
    );
    assert_eq!(added_ids("").unwrap(), BTreeSet::new(), "no overlay file");
    assert_eq!(added_ids(r#"{"enabled":{}}"#).unwrap(), BTreeSet::new());
    assert!(added_ids(r#"{"added":[{"key":"abc234"}]}"#).is_err());
    assert!(added_ids("not json").is_err());
    assert_eq!(
        key_file_ids("abc234.key\ndef567.key\nnotes.txt\n"),
        ["abc234", "def567"].map(String::from).into()
    );
}

/// The Pixel 9a's profile after its first identity was made by hand
/// (2026-12-03): the configuration names the key file, the key
/// directory holds it, and the overlay names no added identity -- a
/// consistent phone, which the case must start from.
#[test]
fn the_first_identitys_key_file_is_the_configurations_not_an_added_one() {
    let config = "runtime:\n  android:\n    endpoint: 12D3KooWfirst\n\
                  endpoints:\n    - key: 12D3KooWfirst.key\n      alias: human\n";
    assert_eq!(
        configured_ids(config),
        ["12D3KooWfirst"].map(String::from).into()
    );
    assert_eq!(configured_ids("endpoints: []\n"), BTreeSet::new());
    assert_eq!(
        configured_ids("    - key: \"q.key\"\n"),
        ["q"].map(String::from).into()
    );
    let d = disk_of("", "12D3KooWfirst.key\n", config).unwrap();
    assert_consistent(&d, "the phone as made by hand");
    let more = disk_of(
        r#"{"added":[{"key":"12D3KooWadded.key"}]}"#,
        "12D3KooWfirst.key\n12D3KooWadded.key\n",
        config,
    )
    .unwrap();
    assert_consistent(&more, "with one added");
    assert_eq!(more.added, ["12D3KooWadded"].map(String::from).into());
}

/// What the shell protocol hands back for each read on the phone: a
/// missing path is `cat`'s or `ls`'s complaint naming that path, with a
/// failed status; a refusal by `run-as`, or a missing path other than
/// the one asked for, fails with what it said.
#[test]
fn a_read_is_missing_only_when_its_own_path_is_not_there() {
    let overlay = "interweave/state/profiles/human-android/endpoint-overlay.json";
    let keys = "interweave/state/profiles/human-android/endpoint-keys";
    let missing = format!("cat: {overlay}: No such file or directory\n");
    assert_eq!(
        missing_or_text(false, "", &missing, overlay),
        Ok(String::new())
    );
    let no_dir = format!("ls: {keys}: No such file or directory\n");
    assert_eq!(missing_or_text(false, "", &no_dir, keys), Ok(String::new()));
    assert_eq!(
        missing_or_text(true, "{}", "", overlay),
        Ok("{}".to_owned())
    );
    let refused = "run-as: package not debuggable: org.interweave.human\n";
    let e = missing_or_text(false, "", refused, overlay).unwrap_err();
    assert!(e.contains("not debuggable"), "{e}");
    let data_dir = "run-as: couldn't stat /data/user/0/org.interweave.human: \
                    No such file or directory\n";
    assert!(missing_or_text(false, "", data_dir, overlay).is_err());
    assert!(
        missing_or_text(false, "", &missing, keys).is_err(),
        "another path's complaint"
    );
    assert_eq!(
        added_ids(&missing_or_text(false, "", &missing, overlay).unwrap()).unwrap(),
        BTreeSet::new()
    );
}

#[test]
fn only_the_added_identities_keys_are_the_endpoint_aliases() {
    let aliases = [
        ("interweave.iwk1.human-android.background-compatible", false),
        ("interweave.store.human-android", false),
        ("interweave.idk1.human-android.abc234", false),
        ("interweave.idk1.other.def567", false),
    ]
    .map(|(a, r)| (a.to_owned(), r));
    assert_eq!(
        endpoint_aliases(&aliases, &BTreeSet::new()),
        ["abc234"].map(String::from).into()
    );
    let first = ["abc234".to_owned()].into();
    assert_eq!(
        endpoint_aliases(&aliases, &first),
        BTreeSet::new(),
        "the first identity's key is not an added one"
    );
    assert_eq!(alias_of("abc234"), "interweave.idk1.human-android.abc234");
}

#[test]
fn the_forms_tab_stops_are_judged_in_the_reading_order() {
    let ok = [
        "add-name",
        "add-surname",
        "add-note",
        "add-create",
        "close-cards",
        "cards-title",
        "add-choose-photo",
    ];
    assert_eq!(form_order(&ok), Ok(()));
    // The line above Create, a window stop and no photo button.
    assert_eq!(
        form_order(&[
            "add-name",
            "add-surname",
            "add-note",
            "add-line-above",
            "add-create",
            "identity-switch",
            "close-cards",
            "cards-title",
        ]),
        Ok(())
    );
    // Create before the note, a missing Create, a wrap out of order.
    assert!(form_order(&["add-name", "add-surname", "add-create", "add-note"]).is_err());
    assert!(form_order(&["add-name", "add-surname", "add-note"]).is_err());
    assert!(
        form_order(&[
            "add-name",
            "add-surname",
            "add-note",
            "add-create",
            "cards-title",
            "close-cards"
        ])
        .is_err()
    );
    // Not started at Name.
    assert!(form_order(&["add-surname", "add-name", "add-note", "add-create"]).is_err());
}

#[test]
fn the_fronts_are_the_traces_changes_of_the_front_in_order() {
    let trace = |lines: &[&str]| lines.iter().map(|l| (*l).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        fronts(&trace(&[
            "ui-trace front=0",
            "ui-trace focus=a",
            "ui-trace front=0",
            "ui-trace front=1",
            "ui-trace front=x",
            "ui-trace front=0",
        ])),
        [0, 1, 0],
        "a repeat is one, a line that is no number is none"
    );
    assert_eq!(fronts(&trace(&["ui-trace page=a"])), Vec::<usize>::new());
}

#[test]
fn an_added_entrys_alias_is_read_by_its_id() {
    let overlay = r#"{"added":[
        {"key":"abc234.key","alias":"first","enabled":true},
        {"key":"def567.key","enabled":true}]}"#;
    assert_eq!(added_alias(overlay, "abc234").as_deref(), Some("first"));
    assert_eq!(added_alias(overlay, "def567"), None, "no alias");
    assert_eq!(added_alias(overlay, "zzz999"), None, "no such entry");
    assert_eq!(added_alias("", "abc234"), None, "no overlay");
}
