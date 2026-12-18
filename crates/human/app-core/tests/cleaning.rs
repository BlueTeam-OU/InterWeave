// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The endpoint list read at its moments, and the identity that cannot
//! come back (ADR-0061 decision 7, A 2026-11-24; identities §7, "An
//! identity that cannot come back leaves with nothing of it left"; cards
//! §5.2, "A default that is no identity"): over the device of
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
use interweave_local_client_api::{EndpointRemoveChange, EndpointRemoveRefusal};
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

/// An identity whose key file is still there keeps its rows and stays
/// held, though the list lacks it: it can be configured again. Mutation:
/// the key file not looked at -- its rows go.
#[tokio::test]
async fn an_identity_whose_key_file_is_there_keeps_its_rows() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.listed = vec![view(&human())]);
    let mut roster = device.roster(None).cleaning();
    started(&mut roster).await;
    assert!(device.log.count(|s| *s == Step::Listed) > 0, "a list read");
    assert!(holds(&roster, &a));
    assert!(device.rows_of(&a));
    assert!(left(&roster.take_change_told()).is_empty());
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
/// on a thread of its own and waited for with `recv_timeout`. Mutation:
/// the read polled until it ends inside the turn -- the turn never
/// returns.
#[test]
fn the_list_read_holds_no_identitys_turn() {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async {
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
        });
        let _ = done.send(());
    });
    finished
        .recv_timeout(Duration::from_secs(60))
        .expect("the turns ran while the list was waited for");
}
