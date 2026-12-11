// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What a phone's case-made identity sends, measured at a counterparty
//! (plan section 30, exit gate (b): "every message and card it sends
//! carries that identity's `source_endpoint` and no other, measured at the
//! counterparty"; "a new conversation speaks as the identity in front").
//!
//! The counterparty is a host `transport-daemon` ([`Host`]): it dials the
//! phone over the LAN, trusts the phone's `PeerId` through admin, and
//! keeps what the phone sends with the `source_endpoint` the phone's lease
//! put on it. The phone's identities are the person's own profile: no case
//! provisions a configuration, clears the app or changes a system setting.
//!
//! Each case Creates one identity, puts it in front, and then makes the
//! host a peer of the phone (`add_host_on_phone`): the host's trust, its
//! contact and its conversation are the case identity's, and the FIRST
//! identity gets none of them. The host's Peers row is not an
//! identity's: Peers are profile-level, one row per address
//! (`counterparty::HostAdd`), so for the case's length the first
//! identity's Peers page shows it too. At the end the case removes the
//! host's conversation, contact and Peers row -- the row's removal done
//! when it has left the page (`Screens::remove_peer_row`) -- BEFORE it
//! removes the identity itself, and reads
//! the first identity's trust list, contacts and Chats rows before and
//! after: the case fails if they differ. A case that fails on the way
//! removes what it made and had not yet removed -- each recorded by its
//! handle the moment it was made, and nothing it did not record; the
//! contact only as the case identity's sole one (`CaseContact::sole`,
//! `a_contact_is_the_cases_only_when_the_identity_held_none_before`),
//! since Contacts' handles are positions in name order -- names, not
//! touching it, a row a step made before its handle was recorded, and
//! prints each outcome before its own panic goes on (`Case::finish`,
//! `counterparty::Made`).
//!
//! What the case reads of the first identity, and from where:
//!
//! - its trust list: the profile's `trust-overlay.json` (the first
//!   identity is the configured one, whose set is the profile's list
//!   unless the endpoint overlay holds an own `inbound` / `outbound`
//!   set for it), read by `run-as`, whole; and the Trust page's rows
//!   (`remove:<handle>` controls) counted;
//! - its contacts: Contacts' rows (`contact:<handle>` controls) counted;
//! - its Chats rows (`conversation:<handle>` controls) counted.
//!
//! A count cannot see a row swapped for another: the trace names handles,
//! not a peer or a name (ui-slint `trace.rs`), and the store is under the
//! Keystore.
//!
//! The host's address is entered by a paste (`add_host_on_phone`): the
//! address holds capitals the keys cannot type (apps/human-android/README.md,
//! Known limit), so it is put on the clipboard (`OwnersClip`, which puts
//! the owner's clip back when the case ends or fails where the test code
//! could read and keep it, and otherwise prints that the clipboard was
//! overwritten) and sent to the field as Ctrl+V.
//!
//! The `EndpointId` the host reads: the id `create_identity` returns is the
//! runtime's audit record's `endpoint=` (`admin.endpoints.add`), the
//! derived name of the minted key, which is also its file name
//! (`endpoint_key.rs`: `key_file_name`, the key's header checked against
//! `EndpointId::from_ed25519_public`). The id a peer is shown is the
//! sender session's lease endpoint (`LocalDataSession::source_endpoint`,
//! `local-client-api/src/lib.rs`): the app leasing the identity in front.
//! That the app leases the case's id when it is in front is the
//! `front=` line plus the app's own lease; it is confirmed by the
//! case's assertion on a phone, and by nothing else here.
//!
//! Every case is `#[ignore]`d: a phone with the debug APK and the
//! androidTest APK (`INTERWEAVE_ANDROID_INSTRUMENTATION`),
//! `ANDROID_SERIAL`, `INTERWEAVE_ANDROID_WIFI_ADDRESS`, a host on the
//! phone's LAN, and one phone so `--test-threads 1`.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use interweave_android_e2e_cases::keys;
use interweave_android_e2e_tests::adb::{AdbDevice, PACKAGE};
use interweave_android_e2e_tests::counterparty::{
    Host, HostAdd, Made, Making, OwnersClip, accept_hosts_card, add_host_on_phone, caught,
    host_address, keeps_app_running, phone_sdk, to_chats,
};
use interweave_android_e2e_tests::platform;
use interweave_android_e2e_tests::screen::the_one_new;
use interweave_android_e2e_tests::screen::{CaseContact, Screens, Step};
use interweave_android_e2e_tests::{Device as _, wifi};
use interweave_transport_api::{EndpointId, TransportIdentity};

/// How long a screen's answer may take over the phone's own runtime.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long a Create or a Remove may take (the daemon's own wait is 30 s).
const LONG: Duration = Duration::from_secs(90);

const OVERLAY: &str = "interweave/state/profiles/human-android/endpoint-overlay.json";
const TRUST_OVERLAY: &str = "interweave/state/profiles/human-android/trust-overlay.json";
const KEY_DIR: &str = "interweave/state/profiles/human-android/endpoint-keys";
const CONFIG: &str = "interweave/config/profiles/human-android/config.yaml";

/// The most stops a TAB cycle of a list page is read over.
const CYCLE: usize = 100;

// --- the cases ---------------------------------------------------------

/// Gate (b), a card: with a case-created identity in front, its card
/// shared to the host from its conversation arrives with that identity's
/// `EndpointId` as `source_endpoint`, and with no other -- the first
/// identity's in particular -- on every arrival of the case.
///
/// What this does NOT prove: that the card's content is the identity's
/// (the host reads the source, not the card); an Accept; and a share from
/// the first identity, which this family does not make: each case asserts
/// that no arrival is the first identity's (`assert_only_the_case_identity`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a phone with the debug APK, an identity, ANDROID_SERIAL, INTERWEAVE_ANDROID_INSTRUMENTATION and INTERWEAVE_ANDROID_WIFI_ADDRESS naming it, a host on its LAN; Creates an identity and Removes it; adds the host by a paste, which overwrites the phone's clipboard: the owner's clip is put back where the test code could read and keep it and is otherwise lost, which the case prints"]
async fn a_card_shared_from_the_case_identity_reaches_the_host_as_that_identity_alone() {
    let mut case = Case::begin().await;
    let ran = caught(async {
        case.make_identity("cardsrc");
        case.talk_to_the_host().await;
        let from = case.host.arrivals().len();

        passed(&case.s.share_card(PATIENCE), &case.s);
        let phone = case.phone.clone();
        let arrived = case
            .host
            .until("the shared card", from, LONG, |a| a.source_peer == phone)
            .await;
        case.assert_only_the_case_identity(&arrived);
        case.end();
    })
    .await;
    case.finish(ran).await;
}

/// Gate (b), a new conversation: with a case-created identity in front, a
/// conversation started to the host and a message sent in it arrives with
/// that identity's `EndpointId` as `source_endpoint`, and with no other.
///
/// What this does NOT prove: a conversation started by `PeerId` (the flow
/// is not built, contact-cards 5.7.4): it is started from the host's
/// contact, whose route opens the identity in front's conversation.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a phone with the debug APK, an identity, ANDROID_SERIAL, INTERWEAVE_ANDROID_INSTRUMENTATION and INTERWEAVE_ANDROID_WIFI_ADDRESS naming it, a host on its LAN; Creates an identity and Removes it; adds the host by a paste, which overwrites the phone's clipboard: the owner's clip is put back where the test code could read and keep it and is otherwise lost, which the case prints"]
async fn a_new_conversation_started_in_front_of_the_case_identity_speaks_as_it_at_the_host() {
    let mut case = Case::begin().await;
    let ran = caught(async {
        case.make_identity("newconv");
        case.talk_to_the_host().await;
        let from = case.host.arrivals().len();

        let words = format!("hello-{}", unique_name("c3"));
        passed(&case.s.send_message(&words, PATIENCE), &case.s);
        let arrived = case
            .host
            .until("the message", from, LONG, |a| {
                String::from_utf8_lossy(&a.bytes).contains(&words)
            })
            .await;
        case.assert_only_the_case_identity(&arrived);
        case.end();
    })
    .await;
    case.finish(ran).await;
}

// --- one case's world --------------------------------------------------

/// An endpoint's own `inbound` and `outbound` trusted sets, each `None`
/// for none.
type OwnSets = (Option<Vec<String>>, Option<Vec<String>>);

/// What the first identity holds, as the case can read it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FirstReads {
    /// `trust-overlay.json`, whole ("" with no file).
    trust_overlay: String,
    /// The endpoint overlay's own `inbound` and `outbound` sets for the
    /// first identity: `None` for no own set.
    own_sets: OwnSets,
    /// The Trust page's rows.
    trusted_rows: usize,
    /// Contacts' rows.
    contacts: usize,
    /// Chats' rows.
    chats: usize,
}

/// The phone, the host and what the case made.
struct Case {
    s: Screens,
    host: Host,
    /// The phone's clipboard holding the host's address; the owner's clip,
    /// where it was kept, is put back when the case is dropped, a failing
    /// case's included.
    clip: OwnersClip,
    phone: TransportIdentity,
    before: Disk,
    base: usize,
    first: String,
    first_before: FirstReads,
    /// The identity the case Created, once its Create answered `added`;
    /// `None` again once the case Removed it.
    id: Option<String>,
    /// The host's conversation, contact and Peers row, each recorded as
    /// it is made and struck as the case removes it: what a failing
    /// case's clean-up ([`Case::finish`]) still removes.
    made: Made,
    /// The case identity's Chats and Contacts handles before the host's
    /// add: every later step acts on the rows the case made, found by
    /// difference from these and pressed by handle, not on a row that
    /// happens to come first (`screen.rs`,
    /// `a_control_is_pressed_by_its_own_handle_past_other_rows`).
    chats_before: BTreeSet<String>,
    contacts_before: BTreeSet<String>,
}

impl Case {
    /// The phone launched and the first identity read: nothing made yet.
    async fn begin() -> Self {
        let before = disk();
        assert_consistent(&before, "before the case");
        let base = 1 + before.added.len();
        let first = first_identity();
        // The identity case answers the PeerId with no runtime and
        // provisions nothing (adb.rs, `AdbDevice::connect`).
        let phone = AdbDevice::connect().peer();
        let host = Host::start().await;
        host.trust(&phone).await;
        let address = host_address(host.port(), wifi::phone_address(), &host.peer());
        // At API 30 the clipboard row restarts the app, so it comes
        // before the launch; from API 31 it comes with the app in front,
        // where the owner's clip can be read and kept.
        let early = (!keeps_app_running(phone_sdk())).then(|| OwnersClip::set(&address));

        let mut s = screens();
        passed(&s.launch(PATIENCE), &s);
        passed(&s.front_is(0, PATIENCE), &s);
        let clip = early.unwrap_or_else(|| OwnersClip::set(&address));
        let first_before = first_reads(&mut s);
        Self {
            s,
            host,
            clip,
            phone,
            before,
            base,
            first,
            first_before,
            id: None,
            made: Made::default(),
            chats_before: BTreeSet::new(),
            contacts_before: BTreeSet::new(),
        }
    }

    /// One identity Created, recorded, and put in front.
    fn make_identity(&mut self, stem: &str) {
        passed(&self.s.open_identities_page(PATIENCE), &self.s);
        create_identity(&mut self.s, stem, &held_ids(), &mut self.id);
        passed(&self.s.back_to_conversations(PATIENCE), &self.s);
        passed(&self.s.switch_to(self.base, PATIENCE), &self.s);
    }

    /// The case identity's id.
    fn id(&self) -> &str {
        self.id.as_deref().expect("the case's identity was made")
    }

    /// With the case identity in front: the host made its peer, the host
    /// dialling the phone, and a conversation with it opened.
    async fn talk_to_the_host(&mut self) {
        assert_eq!(
            self.s.identity_in_front(),
            Some(self.base),
            "the host is added only in front of the case's identity"
        );
        // What the identity held before the host: the rows later steps
        // must tell from the host's by difference.
        self.chats_before = held(&mut self.s, "conversation:");
        passed(&self.s.open_contacts(PATIENCE), &self.s);
        // From a list the app answered (`read_contacts`,
        // `a_contacts_read_is_one_the_app_answered`); empty is no contact
        // held once the identity has started (`read_contacts`' doc); a
        // just-Created identity holds none either way.
        self.contacts_before = contacts_read(&mut self.s);
        passed(&self.s.back_to_conversations(PATIENCE), &self.s);
        passed(&self.s.open_peers(PATIENCE), &self.s);
        let peers_before = held(&mut self.s, "row-menu:");
        // Marked before it is made, so a failure before its handle is
        // recorded is named by the clean-up, not passed over. The host's
        // trust is the case identity's, taken by its Remove.
        self.made.making(Making::Peer);
        add_host_on_phone(&mut self.s, &self.clip, HostAdd::New);
        // The host's Peers row, recorded by difference now that it is
        // made. Left on Peers, whose Back `accept_hosts_card` takes to
        // Chats.
        passed(&self.s.back_to_conversations(PATIENCE), &self.s);
        passed(&self.s.open_peers(PATIENCE), &self.s);
        let peers = held(&mut self.s, "row-menu:");
        let peer = the_one_new("the host's Peers row", &peers_before, &peers)
            .unwrap_or_else(|e| panic!("{e}"));
        self.made.set_peer(peer);
        self.host.dial_the_phone(&self.phone).await;
        // Contacts are what a conversation starts from: the host's own
        // card, sent to the case identity's endpoint and accepted while
        // that identity is in front, makes the host its contact.
        let id =
            EndpointId::parse_derived(self.id().to_owned()).expect("the Create's id is derived");
        self.made.making(Making::Chat(self.base));
        self.made.making(Making::Contact(self.base));
        self.host.send_card(&self.phone, &id, "host").await;
        // By handle, from the difference: the card's conversation is the
        // one this case opens and accepts in, and `accept_hosts_card`
        // fails on none new or several (`the_one_new`,
        // `the_one_new_handle_is_found_by_difference_and_only_when_one`).
        let chat = accept_hosts_card(&mut self.s, &self.chats_before, PATIENCE)
            .unwrap_or_else(|e| panic!("the host's card: {e}\nthe trace: {:#?}", self.s.trace()));
        self.made.under(self.base).chat = Some(chat.clone());
        passed(&self.s.back_to_conversations(PATIENCE), &self.s);
        passed(&self.s.open_contacts(PATIENCE), &self.s);
        // The case identity is new and held no contact, so the host's is
        // its sole one: the only Contacts row a positional handle can be
        // proved to name (`CaseContact::sole`,
        // `a_contact_is_the_cases_only_when_the_identity_held_none_before`).
        let contacts = contacts_read(&mut self.s);
        let contact = CaseContact::sole("the host's contact", &self.contacts_before, &contacts)
            .unwrap_or_else(|e| {
                self.made.contact_untold(self.base, &e);
                panic!("{e}")
            });
        self.made.under(self.base).contact = Some(contact.clone());
        passed(&self.s.back_to_conversations(PATIENCE), &self.s);
        passed(
            &self.s.start_conversation_with_contact(&contact, PATIENCE),
            &self.s,
        );
        // The host's direct conversation is the card's: a second new row
        // would be a conversation the case did not account for, which its
        // cleanup would leave behind.
        passed(&self.s.back_to_conversations(PATIENCE), &self.s);
        let chats = held(&mut self.s, "conversation:");
        let only = the_one_new(
            "Chats after the contact's start",
            &self.chats_before,
            &chats,
        )
        .unwrap_or_else(|e| panic!("{e} (the card's conversation was {chat})"));
        assert_eq!(
            only, chat,
            "the start made a conversation other than the card's"
        );
        // Back in it by handle, for the steps that act in the open one.
        passed(
            &self.s.press_control(
                &format!("conversation:{chat}"),
                &["page=conversation"],
                PATIENCE,
            ),
            &self.s,
        );
    }

    /// Every arrival of the case is the case identity's, from the phone,
    /// and at least one arrived.
    fn assert_only_the_case_identity(
        &self,
        arrived: &[interweave_android_e2e_tests::counterparty::Arrival],
    ) {
        let id =
            EndpointId::parse_derived(self.id().to_owned()).expect("the Create's id is derived");
        let first = EndpointId::parse_derived(self.first.clone()).expect("the first's id");
        assert!(!arrived.is_empty(), "nothing arrived");
        for a in self.host.arrivals() {
            assert_eq!(a.source_peer, self.phone, "an arrival from another peer");
            assert_eq!(
                a.source_endpoint, id,
                "an arrival whose source endpoint is not the case identity's: {a:?}"
            );
            assert_ne!(a.source_endpoint, first, "the first identity sent: {a:?}");
        }
    }

    /// The host's conversation, contact and peer removed under the case
    /// identity, each by the handle recorded when it was made, then the
    /// identity, and the phone and the first identity read as they were
    /// found.
    fn end(&mut self) {
        // The conversation hidden, the contact deleted and seen gone from
        // Contacts, the Peers row removed: in that order, as recorded.
        for owed in self.made.owed() {
            self.made
                .remove(&mut self.s, &owed, PATIENCE)
                .unwrap_or_else(|e| {
                    panic!("removing {owed:?}: {e}\nthe trace: {:#?}", self.s.trace())
                });
        }

        // Then the identity.
        passed(&self.s.open_identities_page(PATIENCE), &self.s);
        let id = self.id().to_owned();
        remove_from_list(&mut self.s, self.base, &id);
        self.id = None;
        assert_eq!(disk(), self.before, "the phone is as it was found");
        first_in_front(&mut self.s);
        assert_eq!(
            first_reads(&mut self.s),
            self.first_before,
            "the first identity's trust list, contacts or Chats rows changed"
        );
    }

    /// The case's outcome taken: a passing case stops the host; a failing
    /// one first removes what it made and did not remove -- the host's
    /// rows ([`Made::clean_up`]), then the case identity -- each outcome
    /// printed, and then fails with its own panic.
    async fn finish(mut self, ran: std::thread::Result<()>) {
        let Err(panic) = ran else {
            self.host.stop().await;
            return;
        };
        println!("the case failed: removing what it made and did not remove");
        self.made.clean_up(&mut self.s, PATIENCE);
        if let Some(id) = self.id.take() {
            let base = self.base;
            let s = &mut self.s;
            // The Remove's steps assert: a failure here is caught,
            // printed, and does not hide the case's own.
            let removed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                to_chats(s, PATIENCE).unwrap_or_else(|e| panic!("{e}"));
                passed(&s.open_identities_page(PATIENCE), s);
                remove_from_list(s, base, &id);
            }));
            match removed {
                Ok(()) => println!("clean-up after the failure: the case identity {id} removed"),
                Err(_) => println!(
                    "clean-up after the failure: the case identity {id} NOT removed (its panic is above)"
                ),
            }
        } else {
            println!("clean-up after the failure: no case identity is held");
        }
        std::panic::resume_unwind(panic);
    }
}

/// The first identity's reads, with it in front on Chats; Chats again at
/// the end.
fn first_reads(s: &mut Screens) -> FirstReads {
    first_in_front(s);
    let overlay = run_as_cat(OVERLAY);
    let first = first_identity();
    let own_sets = own_sets(&overlay, &first).unwrap_or_else(|e| panic!("{e}"));
    let trust_overlay = run_as_cat(TRUST_OVERLAY);
    passed(&s.open_trust(PATIENCE), s);
    let trusted_rows = held(s, "remove:").len();
    passed(&s.back_to_conversations(PATIENCE), s);
    passed(&s.open_contacts(PATIENCE), s);
    let contacts = contacts_read(s).len();
    passed(&s.back_to_conversations(PATIENCE), s);
    let chats = held(s, "conversation:").len();
    FirstReads {
        trust_overlay,
        own_sets,
        trusted_rows,
        contacts,
        chats,
    }
}

/// The handles of the `prefix` controls on the page in front.
fn held(s: &mut Screens, prefix: &str) -> BTreeSet<String> {
    s.held_handles(prefix, CYCLE)
        .unwrap_or_else(|e| panic!("reading {prefix}: {e}\nthe trace: {:#?}", s.trace()))
}

/// On Contacts, its rows' handles from a list the app has read
/// (`Screens::read_contacts`, `a_contacts_read_is_one_the_app_answered`).
fn contacts_read(s: &mut Screens) -> BTreeSet<String> {
    s.read_contacts(CYCLE)
        .unwrap_or_else(|e| panic!("reading Contacts: {e}\nthe trace: {:#?}", s.trace()))
}

// --- steps shared by the cases (copied from identity_change.rs) ---------

/// A Create from Your identities, the way `identity_add.rs` steps it: the
/// form opened, a unique name typed, Create pressed and waited for, the
/// new id read off the runtime's audit record (the one in no set of
/// `known`) and answered `added`, and recorded in `record` before focus is
/// waited for on a row, so a failing case knows it holds it.
fn create_identity(
    s: &mut Screens,
    stem: &str,
    known: &BTreeSet<String>,
    record: &mut Option<String>,
) {
    refresh(s);
    let offers = count(s, "identity add: create offered");
    let made = count(s, "identity add: created, card saved");
    passed(&s.open_add_identity(PATIENCE), s);
    wait_count(s, "identity add: create offered", offers + 1, PATIENCE);
    passed(&s.type_into("add-name", &unique_name(stem)), s);
    passed(&s.press_control("add-create", &[], PATIENCE), s);
    wait_count(s, "identity add: created, card saved", made + 1, LONG);
    let (id, outcome) = s
        .app_log()
        .iter()
        .filter_map(|l| audit_record(l, "admin.endpoints.add"))
        .find(|(id, _)| !known.contains(id))
        .expect("the add's audit record of a new id");
    assert_eq!(outcome, "added", "the add's outcome: {:?}", s.app_log());
    *record = Some(id);
    until("focus on a row after the Create", LONG, || {
        refresh(s);
        s.focus().starts_with("identities-row:")
    });
}

/// From Your identities, the identity at held place `row` opened.
fn open_row(s: &mut Screens, row: usize) {
    passed(
        &s.press_control(&format!("identities-row:{row}"), &[], PATIENCE),
        s,
    );
}

/// The identity `id` at held place `row` Removed from Your identities:
/// its page opened, then [`remove_on_page`], which says where it ends.
fn remove_from_list(s: &mut Screens, row: usize, id: &str) {
    open_row(s, row);
    remove_on_page(s, id);
}

/// On an identity's page: `own-options`, `own-remove`, the dialog (first
/// focus Cancel, asserted), Tab to Remove and Enter; waits for focus where
/// the Remove lands -- a row of Your identities, or Chats' heading when
/// one identity is left (F11) -- and the runtime's audit of the remove for
/// `id` answered `removed`.
fn remove_on_page(s: &mut Screens, id: &str) {
    passed(&s.press_control("own-options", &[], PATIENCE), s);
    passed(
        &s.press_control("own-remove", &["focus=id-remove-cancel"], PATIENCE),
        s,
    );
    assert_eq!(
        s.focus(),
        "id-remove-cancel",
        "the dialog's first focus is Cancel"
    );
    // Where the Remove lands depends on what is left (F11): with two or
    // more held, Your identities on a row; with one, Chats.
    let left = held_ids().len() - 1;
    passed(&s.press_control("id-remove-confirm", &[], LONG), s);
    until("focus where the Remove lands", LONG, || {
        refresh(s);
        if left > 1 {
            s.focus().starts_with("identities-row:")
        } else {
            s.focus() == "conversations-heading"
        }
    });
    let outcome = until_some("the remove's audit record", LONG, || {
        refresh(s);
        s.app_log()
            .iter()
            .find_map(|l| audit_record(l, "admin.endpoints.remove").filter(|(e, _)| e == id))
    });
    assert_eq!(
        outcome.1,
        "removed",
        "the remove's outcome: {:?}",
        s.app_log()
    );
}

/// The first identity: the one the configuration names.
fn first_identity() -> String {
    configured_ids(&run_as_cat(CONFIG))
        .into_iter()
        .next()
        .expect("the configuration names the first identity")
}

/// Every identity held: the configured and the added.
fn held_ids() -> BTreeSet<String> {
    let mut all = configured_ids(&run_as_cat(CONFIG));
    all.extend(disk().added);
    all
}

/// The first identity put in front, by the switch when another is.
fn first_in_front(s: &mut Screens) {
    if s.identity_in_front() != Some(0) {
        passed(&s.switch_to(0, PATIENCE), s);
    }
}

// --- the phone's side (copied from identity_change.rs) -------------------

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

fn disk_of(overlay: &str, listing: &str, config: &str) -> Result<Disk, String> {
    Ok(Disk {
        added: added_ids(overlay)?,
        files: &key_file_ids(listing) - &configured_ids(config),
    })
}

fn assert_consistent(d: &Disk, when: &str) {
    assert_eq!(
        d.added, d.files,
        "{when}: the overlay's added identities and the key files disagree"
    );
}

fn run_as_cat(path: &str) -> String {
    run_as(&["cat", path])
}

fn run_as_ls(path: &str) -> String {
    run_as(&["ls", path])
}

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

fn missing_or_text(ok: bool, text: &str, err: &str, path: &str) -> Result<String, String> {
    if ok {
        return Ok(text.to_owned());
    }
    if err.contains(&format!("{path}: No such file")) {
        return Ok(String::new());
    }
    Err(format!("failed: {err}{text}"))
}

fn screens() -> Screens {
    Screens::new(&std::env::var("ANDROID_SERIAL").expect("ANDROID_SERIAL names the phone"))
}

fn refresh(s: &mut Screens) {
    let at = s.mark();
    let _ = s.lines_after(at, &[], Duration::ZERO);
}

fn count(s: &Screens, needle: &str) -> usize {
    s.app_log().iter().filter(|l| l.contains(needle)).count()
}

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

fn until(what: &str, patience: Duration, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + patience;
    while !done() {
        assert!(Instant::now() < deadline, "{what}: not within {patience:?}");
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn until_some<T>(what: &str, patience: Duration, mut found: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + patience;
    loop {
        if let Some(t) = found() {
            return t;
        }
        assert!(Instant::now() < deadline, "{what}: not within {patience:?}");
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

fn unique_name(stem: &str) -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("{stem}{}", secs % 1_000_000)
}

// --- the parts that run on the host ------------------------------------

/// The `endpoint` and `outcome` of an audit record of `method` in one
/// logcat line (`<target>: <message> <field>=<value>...`).
fn audit_record(line: &str, method: &str) -> Option<(String, String)> {
    let rest = line.split_once("interweave::audit: ")?.1;
    let rest = rest.strip_prefix(method)?;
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

fn key_file_ids(listing: &str) -> BTreeSet<String> {
    listing
        .lines()
        .filter_map(|l| l.trim().strip_suffix(".key"))
        .map(str::to_owned)
        .collect()
}

/// The endpoint overlay's own `inbound` and `outbound` sets for `id`
/// (`endpoint_overlay.rs`: `{<endpoint-id>: [<peer-id>, ...]}` each):
/// `None` for an id with no own set in that member, which an authored
/// endpoint such as the first identity has until a write gives it one.
///
/// # Errors
/// The text is not JSON, or a member is not a map of lists of strings.
fn own_sets(overlay: &str, id: &str) -> Result<OwnSets, String> {
    if overlay.trim().is_empty() {
        return Ok((None, None));
    }
    let value: serde_json::Value =
        serde_json::from_str(overlay).map_err(|e| format!("the overlay is not JSON: {e}"))?;
    let member = |name: &str| -> Result<Option<Vec<String>>, String> {
        let Some(map) = value.get(name) else {
            return Ok(None);
        };
        let map = map
            .as_object()
            .ok_or_else(|| format!("the overlay's `{name}` is {map}"))?;
        map.get(id)
            .map(|set| {
                set.as_array()
                    .ok_or_else(|| format!("`{name}` of {id} is {set}"))?
                    .iter()
                    .map(|p| {
                        p.as_str()
                            .map(str::to_owned)
                            .ok_or_else(|| format!("`{name}` of {id} holds {p}"))
                    })
                    .collect()
            })
            .transpose()
    };
    Ok((member("inbound")?, member("outbound")?))
}

/// An audit record is read by its method and its endpoint, and a line
/// naming another method is none. Mutation: `audit_record` matching a
/// prefix of the method -- the second assert fails.
#[test]
fn an_audit_record_is_read_by_its_method_and_its_endpoint() {
    let line = "I interweave::audit: admin.endpoints.add endpoint=abc outcome=added";
    assert_eq!(
        audit_record(line, "admin.endpoints.add"),
        Some(("abc".to_owned(), "added".to_owned()))
    );
    assert_eq!(audit_record(line, "admin.endpoints"), None);
}

/// The first identity's own sets are read by id from the overlay, and an
/// id with none, or no file, reads as none. Mutation: reading another id's
/// set -- the first assert fails.
#[test]
fn the_first_identitys_own_sets_are_read_by_id_and_absent_is_none() {
    let overlay =
        r#"{"enabled":{},"inbound":{"A":["p1","p2"],"B":[]},"outbound":{"A":["p1"],"B":[]}}"#;
    assert_eq!(
        own_sets(overlay, "A"),
        Ok((
            Some(vec!["p1".to_owned(), "p2".to_owned()]),
            Some(vec!["p1".to_owned()])
        ))
    );
    assert_eq!(own_sets(overlay, "C"), Ok((None, None)));
    assert_eq!(own_sets("", "A"), Ok((None, None)));
    assert!(own_sets(r#"{"inbound":{"A":"p"}}"#, "A").is_err());
}

/// The overlay's added identities, the configuration's and the key
/// directory's are read by id. Mutation: `configured_ids` ignoring
/// `- key:` lines -- the config assert fails.
#[test]
fn the_overlays_added_ids_the_configured_ids_and_the_key_files_are_read_by_id() {
    assert_eq!(
        added_ids(r#"{"added":[{"key":"x.key"}]}"#),
        Ok(BTreeSet::from(["x".to_owned()]))
    );
    assert_eq!(
        configured_ids("endpoints:\n  - key: f.key\n    alias: human\n"),
        BTreeSet::from(["f".to_owned()])
    );
    assert_eq!(
        key_file_ids("f.key\nx.key\nother\n"),
        BTreeSet::from(["f".to_owned(), "x".to_owned()])
    );
}
