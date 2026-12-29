// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The endpoint list read at its moments, and the identity that cannot
//! come back (ADR-0061 decision 7, A 2026-11-24; identities §7, "An
//! identity that cannot come back leaves with nothing of it left"; cards
//! §5.2, "A default that is no identity"), and the identity the list
//! lacks whose key file is kept, un-held with its rows left and held
//! again when a list holds it (A 2026-12-24; identities §7, "Kept rows
//! are not a held identity"): over the device of
//! `changes/mod.rs`, its list scripted.
//!
//! What this does NOT prove: the daemon's list (the scripted port answers
//! as the contract says), a window, the desktop's facade thread.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use std::time::Duration;

use changes::{Device, Reply, Step, human, started, view};
use interweave_human_app_core::{AddAct, IdentityAct, IdentityTold, Roster};
use interweave_human_store::identity_key;
use interweave_human_store::{OwnCard, StoreOptions};
use interweave_human_ui_model::{IdentityKey, ProfileEndpoint, ProfileFacts};
use interweave_local_client_api::{EndpointAdminView, EndpointRemoveChange, EndpointRemoveRefusal};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportError};

type Held = Roster<changes::Data, changes::Admins>;

/// `endpoint`'s key file taken away, as another program's removal
/// leaves it.
fn keyless(device: &Device, endpoint: &EndpointId) {
    std::fs::remove_file(identity_key::key_path(&device.paths, endpoint)).expect("removed");
}

/// A card for `endpoint`, written past the roster: a row of it.
fn card(device: &Device, endpoint: &EndpointId) {
    device
        .open(StoreOptions::default())
        .set_own_card(
            &OwnCard {
                endpoint: endpoint.clone(),
                name: "Card".to_owned(),
                surname: None,
                photo: None,
                person_saved: true,
            },
            changes::WALL,
        )
        .expect("a card");
}

fn holds(roster: &Held, endpoint: &EndpointId) -> bool {
    roster.held().any(|e| e == endpoint)
}

fn left(told: &[IdentityTold]) -> Vec<EndpointId> {
    told.iter()
        .filter_map(|t| match t {
            IdentityTold::Left(e) => Some(e.clone()),
            _ => None,
        })
        .collect()
}

fn facts(told: &[IdentityTold]) -> Vec<ProfileFacts> {
    told.iter()
        .filter_map(|t| match t {
            IdentityTold::Profile(f) => Some(f.clone()),
            _ => None,
        })
        .collect()
}

/// At the start, a list that answered lacks an id whose key path holds
/// no key file: its rows are deleted -- a held identity's, which leaves
/// the held list and is told it left, and an id not held at all, which
/// is told nothing -- and an identity the list holds keeps its own.
#[tokio::test]
async fn rows_of_an_id_the_list_lacks_with_an_empty_key_path_are_deleted_and_it_is_unheld() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    let stranger = endpoint_id("stranger");
    keyless(&device, &a);
    card(&device, &stranger);
    device.script(|s| s.listed = vec![view(&human()), view(&b)]);
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    let told = roster.take_change_told();
    assert_eq!(left(&told), std::slice::from_ref(&a), "{told:?}");
    assert!(!holds(&roster, &a), "a is not held");
    assert!(holds(&roster, &b), "b is held");
    assert!(!device.rows_of(&a), "a's rows are gone");
    assert!(!device.rows_of(&stranger), "the stranger's rows are gone");
    assert!(device.rows_of(&b), "b's rows stay");
    let held = roster.held_if_changed().expect("told");
    assert!(held.iter().all(|h| h.key.as_str() != a.as_str()));
}

/// Nothing is deleted on a list that failed: every list errs, and the
/// identity whose key file is gone stays held with its rows. Mutation: a
/// failed list read as one with no endpoint -- its rows go.
#[tokio::test]
async fn nothing_is_deleted_on_a_list_that_failed() {
    let device = Device::new(1);
    let a = device.added(0);
    keyless(&device, &a);
    device.script(|s| {
        for _ in 0..16 {
            s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
        }
    });
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    roster.add(AddAct::ListOpened, 5);
    for now in 6..10 {
        roster.turn(now).await;
    }
    assert!(device.log.count(|s| *s == Step::Listed) > 0, "lists read");
    assert!(holds(&roster, &a), "still held");
    assert!(device.rows_of(&a), "its rows stay");
    let told = roster.take_change_told();
    assert!(
        left(&told).is_empty() && facts(&told).is_empty(),
        "{told:?}"
    );
}

/// An added identity whose key file is still there keeps its rows though
/// the list lacks it, and is not held (ADR-0061 decision 7, A
/// 2026-12-24): it leaves the held list, told `Left` as any identity
/// whose endpoint was taken out, and no session leases it while it is
/// not held -- so nothing of it is received, counted or sent (the node
/// refuses a message to it as unavailable). Mutations: the key file not
/// looked at by the deletion -- its rows go; the un-hold dropped -- it is
/// still held, and leased.
#[tokio::test]
async fn an_identity_whose_key_file_is_there_keeps_its_rows_and_is_not_held() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.listed = vec![view(&human())]);
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    assert!(device.log.count(|s| *s == Step::Listed) > 0, "a list read");
    assert!(device.key_file(&a), "its key file is kept");
    assert!(device.rows_of(&a), "its rows stay");
    assert!(!holds(&roster, &a), "it is not held");
    let told = roster.take_change_told();
    assert_eq!(left(&told), std::slice::from_ref(&a), "{told:?}");
    let held = roster.held_if_changed().expect("told");
    assert!(held.iter().all(|h| h.key.as_str() != a.as_str()));
    for now in 3..20 {
        roster.turn(now).await;
    }
    assert!(!device.leased(&a).await, "no session leases it");
}

/// A later list that answers holding the id again holds the identity
/// again with the rows it kept, and nothing is told of its return but
/// the held list and the profile's facts: no `Left`, no other identity
/// told. Its session drains again. Mutation: the return dropped -- it is
/// not held.
#[tokio::test]
async fn a_list_that_holds_the_id_again_holds_it_again_and_tells_nothing() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.listed = vec![view(&human())]);
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    assert!(!holds(&roster, &a), "un-held by the first list");
    let _ = roster.take_change_told();
    let _ = roster.held_if_changed();
    let _ = roster.take_held_more();

    device.script(|s| s.listed = vec![view(&human()), view(&a)]);
    roster.add(AddAct::ListOpened, 5);
    for now in 6..10 {
        roster.turn(now).await;
    }
    assert!(holds(&roster, &a), "held again");
    assert!(device.rows_of(&a), "with its rows");
    let more: Vec<EndpointId> = roster
        .take_held_more()
        .into_iter()
        .map(|(e, _)| e)
        .collect();
    assert_eq!(more, std::slice::from_ref(&a), "the root takes it");
    let told = roster.take_change_told();
    assert!(
        told.iter().all(|t| matches!(t, IdentityTold::Profile(_))),
        "nothing of a return: {told:?}"
    );
    let held = roster.held_if_changed().expect("told");
    assert!(held.iter().any(|h| h.key.as_str() == a.as_str()));
    device.deliver(&a, 2).await;
    for now in 10..40 {
        roster.turn(now).await;
        if device.unread_of(&a) > 0 {
            break;
        }
    }
    assert_eq!(device.unread_of(&a), 1, "its session drains again");
}

/// An identity held again takes its place in the held order (identities
/// §6.1): the first, then the others by their own card's creation time.
/// Two added identities, the first of them with the earlier card, the
/// earlier un-held by a list that lacks it and held again by one that names
/// it: it is listed before the later one, and the front does not
/// change. Mutation: `hold_added` pushing to the end (`self.held.push`)
/// -- the returning identity is listed last.
#[tokio::test]
async fn an_identity_held_again_takes_its_place_in_the_held_order() {
    let device = Device::new(2);
    let (early, late) = (device.added(0), device.added(1));
    device.script(|s| s.listed = vec![view(&human()), view(&late)]);
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    assert!(!holds(&roster, &early), "un-held by the first list");
    let _ = roster.take_held_more();
    let front = roster.front().clone();

    device.script(|s| s.listed = vec![view(&human()), view(&early), view(&late)]);
    roster.add(AddAct::ListOpened, 5);
    for now in 6..10 {
        roster.turn(now).await;
    }
    assert!(holds(&roster, &early), "held again");
    let order: Vec<EndpointId> = roster.held().cloned().collect();
    assert_eq!(order, [human(), early, late], "its own place");
    assert_eq!(roster.front(), &front, "the front does not change");
}

/// A list that failed un-holds nothing: an identity whose key file is
/// kept stays held while every list errs. Mutation: a failed list read as
/// one with no endpoint -- it is un-held.
#[tokio::test]
async fn a_list_that_failed_unholds_nothing() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| {
        for _ in 0..16 {
            s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
        }
    });
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    roster.add(AddAct::ListOpened, 5);
    for now in 6..10 {
        roster.turn(now).await;
    }
    assert!(device.log.count(|s| *s == Step::Listed) > 0, "lists read");
    assert!(holds(&roster, &a), "still held");
    assert!(left(&roster.take_change_told()).is_empty());
}

/// The first identity is never un-held, though the list lacks it and a
/// key file is at its key path: it is turned off and stays listed, so a
/// list without it is no reason to let it go. Mutation: the first not
/// spared -- it leaves.
#[tokio::test]
async fn the_first_identity_is_never_unheld() {
    let device = Device::new(1);
    let a = device.added(0);
    // A file at the first identity's key path, as the rule reads one.
    std::fs::write(identity_key::key_path(&device.paths, &human()), b"kept").expect("written");
    device.script(|s| s.listed = vec![view(&a)]);
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    assert!(device.log.count(|s| *s == Step::Listed) > 0, "a list read");
    assert!(holds(&roster, &human()), "the first stays held");
    assert!(left(&roster.take_change_told()).is_empty());
}

/// An identity held while the list was read is not un-held by that
/// list's answer, which may predate its add; the next list that lacks it
/// un-holds it. Mutation: the hold during the read not looked at -- the
/// gated list un-holds it.
#[tokio::test]
async fn an_identity_held_while_the_list_was_read_is_not_unheld_by_it() {
    let device = Device::new(0);
    let x = identity_key::create(&device.paths, &identity_key::FilesystemCustody)
        .expect("a key")
        .endpoint()
        .clone();
    card(&device, &x);
    let gate = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    device.script(|s| {
        s.listed = vec![view(&human())];
        s.lists.push_back(Reply::Now(Ok(vec![view(&human())])));
        s.lists
            .push_back(Reply::Gated(gate.clone(), Ok(vec![view(&human())])));
    });
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    let lists = device.log.count(|s| *s == Step::Listed);
    roster.add(AddAct::ListOpened, 5);
    roster.turn(5).await;
    assert!(
        device.log.count(|s| *s == Step::Listed) > lists,
        "the gated read started"
    );
    roster.hold_added(x.clone(), None).expect("held");
    gate.store(true, std::sync::atomic::Ordering::SeqCst);
    for now in 6..10 {
        roster.turn(now).await;
    }
    assert!(
        holds(&roster, &x),
        "the read that ran past its hold keeps it"
    );
    assert!(left(&roster.take_change_told()).is_empty());

    roster.add(AddAct::ListOpened, 10);
    for now in 11..15 {
        roster.turn(now).await;
    }
    assert!(
        !holds(&roster, &x),
        "a list read after its hold un-holds it"
    );
    assert!(device.rows_of(&x), "with its rows kept");
}

/// The rule never takes the first identity's rows, though the list lacks
/// it and no key file is at its path, nor a pending-add record. Mutation:
/// the first identity not spared -- its rows go.
#[tokio::test]
async fn the_rule_takes_no_pending_add_record_and_never_the_first_identity() {
    let device = Device::new(0);
    let pending = endpoint_id("pending");
    card(&device, &human());
    device
        .open(StoreOptions::default())
        .add_pending_add(&pending)
        .expect("a record");
    device.script(|s| {
        s.listed = Vec::new();
        // The add's own settle would discard the record: its remove
        // failing keeps it, so the rule alone is looked at.
        for _ in 0..8 {
            s.removes
                .push_back(Reply::Now(Err(TransportError::Internal)));
        }
    });
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    assert!(device.log.count(|s| *s == Step::Listed) > 0, "a list read");
    assert!(holds(&roster, &human()));
    assert!(device.rows_of(&human()), "the first's rows stay");
    assert_eq!(
        device
            .open(StoreOptions::default())
            .pending_adds()
            .expect("the record reads"),
        [pending]
    );
}

/// A Remove that ended not finished, and was applied later, makes its
/// identity leave at the next list that lacks it: the Remove dialog's
/// opening is such a moment. It was in front, so the default comes in
/// front, and the last-front row names it (STATE.md, A 2026-12-18).
/// Mutation: `unhold` without its write -- the row reads none.
#[tokio::test]
async fn a_remove_applied_late_makes_the_identity_leave_at_the_next_list() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    let mut default_b = view(&b);
    default_b.default = true;
    device.script(|s| {
        s.removes
            .push_back(Reply::Now(Ok(EndpointRemoveChange::Refused {
                reason: EndpointRemoveRefusal::Default,
                detail: "the default".to_owned(),
            })));
        s.listed = vec![view(&human()), view(&a), default_b.clone()];
    });
    let mut roster = device.roster(Some(b.clone())).cleaning();
    started(&mut roster).await;
    let _ = roster.set_front(&a);
    roster.change(IdentityAct::Remove(a.clone()), 10, 10).await;
    for now in 11..14 {
        roster.turn(now).await;
    }
    assert!(holds(&roster, &a), "the list still holds it");
    let _ = roster.take_change_told();

    // Applied late: the device's list lacks it now.
    device.script(|s| s.listed = vec![view(&human()), default_b]);
    let lists = device.log.count(|s| *s == Step::Listed);
    roster
        .change(IdentityAct::RemoveAsked(a.clone()), 20, 20)
        .await;
    assert!(
        device.log.count(|s| *s == Step::Listed) > lists,
        "the dialog's opening read the list"
    );
    for now in 21..24 {
        roster.turn(now).await;
    }
    let told = roster.take_change_told();
    assert_eq!(left(&told), std::slice::from_ref(&a), "{told:?}");
    assert!(!holds(&roster, &a));
    assert_eq!(roster.front(), &b, "the default in front");
    assert_eq!(
        device
            .open(StoreOptions::default())
            .last_front()
            .expect("the row reads"),
        Some(b),
        "the row names it, the Remove's delete having taken the one naming a"
    );
}

/// A list that names another default moves the roster's: the held list
/// tells that identity the default, and the profile's facts name it.
/// Mutation: the start's default kept -- the held list names the old.
#[tokio::test]
async fn a_list_that_names_another_default_moves_the_rosters() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    let mut default_b = view(&b);
    default_b.default = true;
    device.script(|s| s.listed = vec![view(&human()), view(&a), default_b]);
    let mut roster = device.roster(Some(a.clone())).cleaning();
    started(&mut roster).await;
    let held = roster.held_if_changed().expect("told");
    let default: Vec<&str> = held
        .iter()
        .filter(|h| h.is_default)
        .map(|h| h.key.as_str())
        .collect();
    assert_eq!(default, [b.as_str()]);
    let told = roster.take_change_told();
    assert_eq!(
        facts(&told).last(),
        Some(&ProfileFacts {
            endpoints: [human(), a, b.clone()]
                .iter()
                .map(|e| ProfileEndpoint {
                    key: IdentityKey::new(e.as_str()),
                    on: true,
                })
                .collect(),
            default: Some(IdentityKey::new(b.as_str())),
        }),
        "{told:?}"
    );
}

/// A roster not told to clean -- a bare `Roster::new`, which neither the
/// desktop's nor Android's is -- reads no list at any moment and deletes nothing. Mutation: cleaning on by default -- a
/// list is read.
#[tokio::test]
async fn a_roster_not_told_to_clean_reads_no_list_and_deletes_nothing() {
    let device = Device::new(1);
    let a = device.added(0);
    keyless(&device, &a);
    device.script(|s| s.listed = vec![view(&human())]);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    roster.add(AddAct::ListOpened, 5);
    roster
        .change(IdentityAct::RemoveAsked(a.clone()), 6, 6)
        .await;
    for now in 7..10 {
        roster.turn(now).await;
    }
    assert_eq!(device.log.count(|s| *s == Step::Listed), 0);
    assert!(holds(&roster, &a));
    assert!(device.rows_of(&a));
}

/// The list read holds no identity's turn: while it is never answered,
/// a message to the first identity is drained and committed unread. Run
/// on a thread of its own and waited for up to a deadline (`common::on_own_runtime`). Mutation:
/// the read polled until it ends inside the turn -- the turn never
/// returns.
#[test]
fn the_list_read_holds_no_identitys_turn() {
    common::on_own_runtime(
        Duration::from_secs(60),
        "the turns ran while the list was waited for",
        || async {
            let device = Device::new(0);
            device.script(|s| s.lists.push_back(Reply::Holds));
            let mut roster = device.roster(None).cleaning();
            started(&mut roster).await;
            device.deliver(&human(), 1).await;
            for now in 3..40 {
                roster.turn(now).await;
                if device.unread_of(&human()) > 0 {
                    break;
                }
            }
            assert_eq!(device.unread_of(&human()), 1, "the first drained it");
        },
    );
}

/// `common::on_own_runtime` returns its value only once the worker's
/// thread has ended: a thread-local the body set, whose drop is slow, has
/// dropped by then. Mutation: the worker not joined -- the drop is not yet
/// seen.
#[test]
fn the_worker_has_ended_when_its_value_is_returned() {
    use std::cell::RefCell;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct Slow(Arc<AtomicBool>);
    impl Drop for Slow {
        fn drop(&mut self) {
            std::thread::sleep(Duration::from_millis(200));
            self.0.store(true, Ordering::SeqCst);
        }
    }
    thread_local! {
        static HELD: RefCell<Option<Slow>> = const { RefCell::new(None) };
    }
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&dropped);
    let value = common::on_own_runtime(
        Duration::from_secs(10),
        "the body ends",
        move || async move {
            HELD.with(|held| *held.borrow_mut() = Some(Slow(flag)));
            7
        },
    );
    assert_eq!(value, 7);
    assert!(
        dropped.load(Ordering::SeqCst),
        "the worker's thread had ended"
    );
}

/// A body that panics fails the test with its own words, not the wait's.
/// Mutation: a worker that sent nothing read as the deadline passing.
#[test]
#[should_panic(expected = "the body's own words")]
fn a_body_that_panics_fails_the_test_with_its_own_words() {
    common::on_own_runtime(Duration::from_secs(10), "the wait's words", || async {
        panic!("the body's own words")
    });
}

/// How many advertise assertions of `endpoint` the node was asked.
fn asserted(device: &Device, endpoint: &EndpointId) -> usize {
    device
        .log
        .with(|s| s.asserted.iter().filter(|e| *e == endpoint).count())
}

/// Whether `endpoint`'s session stands refused for an `EndpointUnknown`
/// answer.
fn refused_unknown(roster: &Held, endpoint: &EndpointId) -> bool {
    roster
        .side(endpoint)
        .expect("held")
        .client()
        .refused_endpoint_unknown()
}

fn session(roster: &Held, endpoint: &EndpointId) -> interweave_human_client_api::SessionState {
    roster
        .side(endpoint)
        .expect("held")
        .client()
        .session_state()
        .clone()
}

/// The roster at start over a node that answers `a`'s assertion
/// `EndpointUnknown`, every list naming `a` enabled, run until the start's
/// list has answered and `a` stands refused for that answer -- with time
/// passing, which no timer turns into another assertion or list read.
async fn left_unknown(device: &Device, a: &EndpointId) -> (Held, u64) {
    device.script(|s| {
        s.unknown.insert(a.clone());
        s.listed = vec![view(&human()), view(a)];
    });
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    let mut now = 3;
    roster.turn(now).await;
    assert!(refused_unknown(&roster, a), "{:?}", session(&roster, a));
    let (lists, asked) = (
        device.log.count(|s| *s == Step::Listed),
        asserted(device, a),
    );
    assert!(lists > 0 && asked > 0, "the start listed and asserted");
    for _ in 0..10 {
        now += 60_000;
        roster.turn(now).await;
    }
    assert_eq!(asserted(device, a), asked, "nothing asserts on a timer");
    assert_eq!(
        device.log.count(|s| *s == Step::Listed),
        lists,
        "the EndpointUnknown answer starts no list read"
    );
    assert!(refused_unknown(&roster, a));
    (roster, now)
}

/// An identity left without a lease by an assertion answered
/// `EndpointUnknown` -- its endpoint removed and added again with the same
/// key file by another client, no list read between -- is acquired again
/// once a list that answered names its id enabled: asserted, then leased,
/// and its row told ready (ADR-0061 decision 5, A 2026-12-26). The node
/// is the scripted fake, its `unknown` set emptied as the endpoint comes
/// back; the list is opening the list of identities, a list moment.
/// Mutation: the re-acquisition removed from `Roster::listed` -- the
/// identity stays refused and nothing asserts again.
#[tokio::test]
async fn a_list_naming_the_id_enabled_acquires_an_identity_endpoint_unknown_left_again() {
    let device = Device::new(1);
    let a = device.added(0);
    let (mut roster, mut now) = left_unknown(&device, &a).await;
    let asked = asserted(&device, &a);
    let opens = device.log.count(|s| *s == Step::Open(a.clone()));
    device.script(|s| s.unknown.clear());
    now += 1;
    roster.add(AddAct::ListOpened, now);
    for _ in 0..4 {
        now += 1;
        roster.turn(now).await;
    }
    assert!(
        matches!(
            session(&roster, &a),
            interweave_human_client_api::SessionState::Ready { .. }
        ),
        "{:?}",
        session(&roster, &a)
    );
    assert_eq!(asserted(&device, &a), asked + 1, "asserted once again");
    assert_eq!(
        device.log.count(|s| *s == Step::Open(a.clone())),
        opens + 1,
        "then leased"
    );
    let held = roster.held_if_changed().expect("told");
    let row = held
        .iter()
        .find(|h| h.key.as_str() == a.as_str())
        .expect("a told");
    assert_eq!(row.state, interweave_human_ui_model::IdentityState::Ready);
}

/// An acquisition answered `EndpointUnknown` again leaves the identity as
/// it was until the next list: one assertion for each list that answered
/// naming the id enabled, none between them however long they are apart,
/// and that answer starts no list read (ADR-0061 decision 5, A
/// 2026-12-26). Mutations: the re-acquisition run at every turn, or the
/// refusal re-opened on a timer -- more assertions between the lists;
/// the refusal made a list moment -- more lists read.
#[tokio::test]
async fn a_second_endpoint_unknown_asserts_nothing_more_until_another_list() {
    let device = Device::new(1);
    let a = device.added(0);
    let (mut roster, mut now) = left_unknown(&device, &a).await;
    let asked = asserted(&device, &a);
    for n in 1..=2 {
        let lists = device.log.count(|s| *s == Step::Listed);
        now += 1;
        roster.add(AddAct::ListOpened, now);
        now += 1;
        roster.turn(now).await;
        for _ in 0..10 {
            now += 60_000;
            roster.turn(now).await;
        }
        assert_eq!(
            device.log.count(|s| *s == Step::Listed),
            lists + 1,
            "list {n}: one read, the one the opening asked"
        );
        assert_eq!(asserted(&device, &a), asked + n, "list {n}: one assertion");
        assert!(refused_unknown(&roster, &a), "list {n}: refused again");
    }
}

/// What decision 5 (A 2026-12-26) leaves as it was: a list that names the
/// id disabled acquires nothing and tells the identity off; a list that
/// failed acquires nothing; a list that lacks the id acquires nothing,
/// the identity whose key file is kept being un-held as before. The
/// CONTROL, a list naming it enabled, asserts
/// (`a_second_endpoint_unknown_asserts_nothing_more_until_another_list`).
/// Mutation: the re-acquisition taken on any listed id, `enabled` not
/// read -- the disabled list asserts. The lacking list's case is the
/// un-hold's: the same list closes the identity's session, so no
/// mutation of the re-acquisition alone shows there.
#[tokio::test]
async fn a_list_naming_it_disabled_failing_or_lacking_it_acquires_nothing() {
    let device = Device::new(1);
    let a = device.added(0);
    let (mut roster, mut now) = left_unknown(&device, &a).await;
    let asked = asserted(&device, &a);
    let mut off = view(&a);
    off.enabled = false;
    let lists: [Reply<Result<Vec<EndpointAdminView>, TransportError>>; 3] = [
        Reply::Now(Ok(vec![view(&human()), off])),
        Reply::Now(Err(TransportError::Internal)),
        Reply::Now(Ok(vec![view(&human())])),
    ];
    for (n, list) in lists.into_iter().enumerate() {
        device.script(|s| s.lists.push_back(list));
        roster.take_change_told();
        now += 1;
        roster.add(AddAct::ListOpened, now);
        for _ in 0..4 {
            now += 1;
            roster.turn(now).await;
        }
        assert_eq!(asserted(&device, &a), asked, "list {n}: nothing asserted");
        let told = roster.take_change_told();
        if n == 0 {
            let facts = facts(&told);
            let told_a = facts
                .last()
                .and_then(|f| f.endpoints.iter().find(|e| e.key.as_str() == a.as_str()))
                .expect("facts naming a");
            assert!(!told_a.on, "told off");
            assert!(refused_unknown(&roster, &a), "still refused");
        } else if n == 2 {
            assert_eq!(left(&told), std::slice::from_ref(&a), "un-held: {told:?}");
        }
    }
    assert!(device.key_file(&a), "its key file kept");
}

/// The old identity of a replaces record is not acquired again by a list
/// naming it enabled: it is shown from its rows until the record ends
/// (ADR-0061 decision 5, A 2026-12-26, which leaves decision 7's record
/// as it was). The record's new identity is unlisted and its settle's add
/// is not known, so the record stays throughout. Mutation: the record's
/// old identity not excluded -- it is asserted again.
#[tokio::test]
async fn a_list_reacquires_no_old_identity_a_replaces_record_names() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    device
        .open(StoreOptions::default())
        .write_replaces(&a, &b)
        .expect("a record");
    device.script(|s| {
        for _ in 0..16 {
            s.adds.push_back(Reply::Now(Err(TransportError::Internal)));
        }
    });
    let (mut roster, mut now) = left_unknown(&device, &a).await;
    let asked = asserted(&device, &a);
    now += 1;
    roster.add(AddAct::ListOpened, now);
    for _ in 0..4 {
        now += 1;
        roster.turn(now).await;
    }
    assert!(
        device.log.count(|s| *s == Step::Listed) > 1,
        "a second list read"
    );
    assert_eq!(asserted(&device, &a), asked, "the old one not asserted");
    assert!(roster.held().any(|e| e == &a), "the old one held");
}

/// A list read while the client cannot read a pending-add record or a
/// replaces record acquires nothing: either record may name the id, so no
/// identity is asserted or leased again (ADR-0061 decision 7, A
/// 2026-12-26; human-client-ui §13). Each record is made unreadable in the
/// store's file, past the store, by a row whose id is no derived
/// `EndpointId` (read as `StoreError::Corrupt`); the CONTROL, the same row
/// removed and the list opened again, asserts and leases the identity
/// (`a_list_naming_the_id_enabled_acquires_an_identity_endpoint_unknown_left_again`).
/// Mutations: the `let Ok(pending)` early return of `Roster::listed`
/// replaced by `unwrap_or_default()` -- the first case asserts; likewise
/// the `let Ok(records)` one -- the second case asserts.
#[tokio::test]
async fn a_list_read_while_a_record_cannot_be_read_acquires_nothing_until_one_with_both_read() {
    let cases = [
        (
            "pending_adds",
            "INSERT INTO pending_adds (endpoint_id) VALUES ('not-derived')",
            "DELETE FROM pending_adds",
        ),
        (
            "replaces",
            "INSERT INTO replaces (old_endpoint_id, new_endpoint_id) VALUES ('not-derived', 'nor-this')",
            "DELETE FROM replaces",
        ),
    ];
    for (table, plant, remove) in cases {
        let device = Device::new(1);
        let a = device.added(0);
        let (mut roster, mut now) = left_unknown(&device, &a).await;
        let asked = asserted(&device, &a);
        let opens = device.log.count(|s| *s == Step::Open(a.clone()));
        device.script(|s| s.unknown.clear());
        device.sql().execute(plant, []).expect("planted");
        let lists = device.log.count(|s| *s == Step::Listed);
        now += 1;
        roster.add(AddAct::ListOpened, now);
        for _ in 0..4 {
            now += 1;
            roster.turn(now).await;
        }
        assert!(
            device.log.count(|s| *s == Step::Listed) > lists,
            "{table}: a list was read"
        );
        assert_eq!(asserted(&device, &a), asked, "{table}: nothing asserted");
        assert_eq!(
            device.log.count(|s| *s == Step::Open(a.clone())),
            opens,
            "{table}: nothing leased"
        );
        assert!(refused_unknown(&roster, &a), "{table}: still refused");

        // CONTROL: the record readable, the same list acquires.
        device.sql().execute(remove, []).expect("removed");
        now += 1;
        roster.add(AddAct::ListOpened, now);
        for _ in 0..4 {
            now += 1;
            roster.turn(now).await;
        }
        assert_eq!(
            asserted(&device, &a),
            asked + 1,
            "{table}: control asserted once"
        );
        assert_eq!(
            device.log.count(|s| *s == Step::Open(a.clone())),
            opens + 1,
            "{table}: control leased"
        );
        assert!(
            matches!(
                session(&roster, &a),
                interweave_human_client_api::SessionState::Ready { .. }
            ),
            "{table}: {:?}",
            session(&roster, &a)
        );
    }
}

struct NoOpener;

impl interweave_human_app_core::Opener for NoOpener {
    fn open(&mut self, _destination: &str) {}
    fn ask_network_access(&mut self) {}
    fn authenticate(&mut self) {}
}

/// A surface that hands over the person's identity acts, one batch a
/// take, and draws nothing.
#[derive(Default)]
struct Asks {
    intents: std::collections::VecDeque<Vec<interweave_human_ui_model::IdentityIntent>>,
}

impl interweave_human_app_core::Surface for Asks {
    fn render(&mut self, _model: &interweave_human_ui_model::UiModel) {}
    fn take_events(
        &mut self,
        _model: &interweave_human_ui_model::UiModel,
    ) -> Vec<interweave_human_ui_model::ViewEvent> {
        Vec::new()
    }
    fn take_identity_intents(&mut self) -> Vec<interweave_human_ui_model::IdentityIntent> {
        self.intents.pop_front().unwrap_or_default()
    }
}

type Side = interweave_human_app_core::ModelSide<Asks, NoOpener>;

/// The held list, where it changed, then what was told, to `side`, as
/// the root tells them.
fn tell_side(side: &mut Side, roster: &mut Held) {
    if let Some(held) = roster.held_if_changed() {
        side.held_changed(&held).expect("the held list");
    }
    for t in roster.take_change_told() {
        side.change_told(t);
    }
}

/// A model side that can add, holding what `roster` holds, told what it
/// has told so far, as the desktop's root makes it.
fn side_of(roster: &mut Held) -> Side {
    let mut side = Side::new(Asks::default(), NoOpener);
    let held = roster.held_if_changed().expect("the held list");
    let endpoints: Vec<EndpointId> = held
        .iter()
        .map(|h| EndpointId::parse_derived(h.key.as_str()).expect("an endpoint"))
        .collect();
    assert!(side.hold(&endpoints, &human()));
    side.can_add(true);
    side.can_change(true);
    side.held_changed(&held).expect("the held list");
    for t in roster.take_change_told() {
        side.change_told(t);
    }
    side
}

/// The person opens Your identities on `side` at `now`, and what the
/// opening asks `roster` is carried to it, as the root carries a model
/// side's add acts to the facade side; then four turns, each told back.
async fn open_your_identities(side: &mut Side, roster: &mut Held, mut now: u64) -> u64 {
    use interweave_human_ui_model::IdentityIntent;
    side.surface_mut()
        .intents
        .push_back(vec![IdentityIntent::OpenIdentities]);
    side.take_identity_acts(now, |_| {});
    let acts = side.take_add_acts();
    assert_eq!(acts, [AddAct::ListOpened], "the opening's settle moment");
    for act in acts {
        roster.add(act, now);
    }
    for _ in 0..4 {
        now += 1;
        roster.turn(now).await;
        tell_side(side, roster);
    }
    now
}

/// The shown state of `endpoint`'s row on `side`.
fn row_state(side: &Side, endpoint: &EndpointId) -> interweave_human_ui_model::IdentityState {
    side.model()
        .identities()
        .held()
        .iter()
        .find(|h| h.key.as_str() == endpoint.as_str())
        .expect("a row")
        .state
}

/// Identities §7, "Its endpoint gone, before a list says so", and
/// acceptance 13's held-again run, from the person's act: an identity
/// waiting on an `EndpointUnknown` answer reads `IdentityUnavailable`;
/// the person, its endpoint configured again, opens Your identities; the
/// opening reads one list, which names the id enabled, and the identity
/// is asserted, then leased, and its row reads ready (ADR-0061 decision
/// 5, A 2026-12-26). The list is the one the opening asked for, not one
/// the test hands in: the model side's opening goes to the roster as the
/// root carries it. Mutations: the roster's `ListOpened` reading no list
/// -- nothing is listed, asserted or leased; the model side not sending
/// `ListOpened` for an opening -- the opening's act is missing.
#[tokio::test]
async fn opening_your_identities_reads_a_list_and_takes_the_waiting_identity_up_again() {
    let device = Device::new(1);
    let a = device.added(0);
    let (mut roster, now) = left_unknown(&device, &a).await;
    let mut side = side_of(&mut roster);
    assert_eq!(
        row_state(&side, &a),
        interweave_human_ui_model::IdentityState::Unavailable,
        "waiting reads unavailable"
    );
    let (lists, asked) = (
        device.log.count(|s| *s == Step::Listed),
        asserted(&device, &a),
    );
    let opens = device.log.count(|s| *s == Step::Open(a.clone()));
    device.script(|s| s.unknown.clear());
    open_your_identities(&mut side, &mut roster, now + 1).await;
    // The opening's list, then the one the session ready again asks for
    // (a list moment of its own, which this rule does not add).
    assert_eq!(
        device.log.count(|s| *s == Step::Listed),
        lists + 2,
        "the opening's list, then the ready session's"
    );
    assert_eq!(asserted(&device, &a), asked + 1, "asserted again");
    assert_eq!(
        device.log.count(|s| *s == Step::Open(a.clone())),
        opens + 1,
        "then leased"
    );
    assert_eq!(
        row_state(&side, &a),
        interweave_human_ui_model::IdentityState::Ready,
        "its row reads ready"
    );
}

/// Identities §7, the same wait, where the list the opening of Your
/// identities reads names the id disabled: the identity reads Off as an
/// identity turned off does -- Turn on offered on it, which a list naming
/// it on does not offer -- and nothing asserts it (ADR-0061 decision 5, A
/// 2026-12-26; cards §5.7.6). Mutations: the list's facts not told -- no
/// Turn on; `enabled` not read by the re-acquisition -- it is asserted.
#[tokio::test]
async fn a_list_the_opening_reads_naming_it_disabled_makes_the_waiting_identity_read_off() {
    use interweave_human_ui_model::IdentityKey;
    let device = Device::new(1);
    let a = device.added(0);
    let (mut roster, now) = left_unknown(&device, &a).await;
    let mut side = side_of(&mut roster);
    let key = IdentityKey::new(a.as_str());
    assert!(
        !side.model().identities().can_turn_on(&key),
        "named on: no Turn on"
    );
    let asked = asserted(&device, &a);
    let mut off = view(&a);
    off.enabled = false;
    device.script(|s| {
        s.unknown.clear();
        s.listed = vec![view(&human()), off];
    });
    open_your_identities(&mut side, &mut roster, now + 1).await;
    assert!(side.model().identities().can_turn_on(&key), "it reads Off");
    assert_eq!(asserted(&device, &a), asked, "nothing asserted");
    assert!(refused_unknown(&roster, &a), "still waiting");
}
