// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The roster tells an identity's Your identities row why its own key
//! cannot be used (design/2026-10-24-identity-key.md section 4.2), and the
//! row follows the key's state in the same act as the identity's page as
//! the state changes in the running process: Try again that opens the key
//! (section 6), and a Remove stopped after its key step (identities
//! section 7, #802). Over the fake network for the sessions, a real store
//! on disk and a real `endpoint-keys/` under a private directory
//! (`changes/mod.rs`).
//!
//! What this does NOT prove: the row drawn (ui-slint's
//! `tests/identities.rs`), the desktop's facade thread or a window, the
//! platform's Keystore (a custody whose retire is refused stands for it).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;

use changes::{Device, RetireRefused, started};
use interweave_human_app_core::{
    Command, IdentityAct, IdentityTold, KeyProblem, KeySource, Roster, Update,
};
use interweave_human_store::StoreOptions;
use interweave_human_store::identity_key::FilesystemCustody;
use interweave_human_ui_model::{HeldIdentity, OwnKey, RemoveEnding};
use interweave_transport_api::EndpointId;

fn give_key_source(
    roster: &mut Roster<changes::Data, changes::Admins>,
    device: &Device,
    identity: &EndpointId,
) {
    roster
        .side_mut(identity)
        .expect("held")
        .set_key_source(KeySource::new(
            device.paths.clone(),
            identity.clone(),
            Box::new(FilesystemCustody),
        ));
}

fn key_dir(device: &Device, identity: &EndpointId) -> PathBuf {
    interweave_human_store::identity_key::key_path(&device.paths, identity)
        .parent()
        .expect("the key directory")
        .to_path_buf()
}

fn chmod(dir: &PathBuf, mode: u32) {
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).expect("chmod");
}

/// `identity`'s row's key problem in `held`.
fn row_key(held: &[HeldIdentity], identity: &EndpointId) -> Option<KeyProblem> {
    held.iter()
        .find(|h| h.key.as_str() == identity.as_str())
        .expect("its row")
        .key_problem
        .clone()
}

/// The keys `identity`'s own view was told as in `updates`, by
/// `IdentityShown` or `KeyRetried`.
fn told_keys(updates: Vec<(EndpointId, Vec<Update>)>, identity: &EndpointId) -> Vec<OwnKey> {
    updates
        .into_iter()
        .filter(|(e, _)| e == identity)
        .flat_map(|(_, updates)| updates)
        .filter_map(|u| match u {
            Update::IdentityShown(view) | Update::KeyRetried(view) => Some(view.key),
            _ => None,
        })
        .collect()
}

/// A key folder others may enter reads "key folder not safe" on the
/// identity's row, and the first identity's row, whose key is not this
/// one, reads none; once the folder is mended, Try again opens the key,
/// and the row reads no problem in the act that tells the page so.
/// Mutation: `row_key_problem` answering `None` -- the row reads no
/// problem at the start.
#[tokio::test]
async fn the_row_follows_try_again_in_its_act() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(None);
    let dir = key_dir(&device, &a);
    chmod(&dir, 0o777);
    give_key_source(&mut roster, &device, &a);
    started(&mut roster).await;
    let held = roster.held_if_changed().expect("told at the start");
    assert!(
        matches!(row_key(&held, &a), Some(KeyProblem::DirUnsafe { .. })),
        "the premise: {held:?}"
    );
    assert_eq!(row_key(&held, &changes::human()), None);

    chmod(&dir, 0o700);
    let updates = roster
        .execute(&a, Command::RetryKey, 10)
        .await
        .expect("held");
    let told = told_keys(updates, &a);
    assert!(
        matches!(told[..], [OwnKey::Ready { .. }]),
        "the page is told the key opened: {told:?}"
    );
    let held = roster.held_if_changed().expect("told in the same act");
    assert_eq!(row_key(&held, &a), None);
}

/// A Remove stopped after its key step -- the platform key not retired --
/// leaves the identity with no key (#802). Its page is told so at the next
/// turn, and its row with it: not in the Remove's own act, which tells
/// the page nothing, so the row never says the key is gone while the page
/// still shows it. Mutation: `key_removed` keeping no `key_row_before` --
/// the row reads `Missing` straight after the Remove.
#[tokio::test]
async fn the_row_follows_a_stopped_remove_in_the_turn_that_tells_the_page() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster_with(
        device.open(StoreOptions::default()),
        None,
        Arc::new(RetireRefused),
    );
    give_key_source(&mut roster, &device, &a);
    started(&mut roster).await;
    let held = roster.held_if_changed().expect("told at the start");
    assert_eq!(row_key(&held, &a), None, "the premise: its key is held");

    roster.change(IdentityAct::Remove(a.clone()), 10, 10).await;
    assert_eq!(
        roster.take_change_told(),
        [IdentityTold::RemoveEnded {
            identity: a.clone(),
            ending: RemoveEnding::Unfinished,
        }]
    );
    if let Some(held) = roster.held_if_changed() {
        assert_eq!(row_key(&held, &a), None, "not before the page");
    }

    let told = told_keys(roster.turn(11).await, &a);
    assert_eq!(told, [OwnKey::Unusable(KeyProblem::Missing)]);
    let held = roster.held_if_changed().expect("told in the same turn");
    assert_eq!(row_key(&held, &a), Some(KeyProblem::Missing));
}

/// A roster whose identity `a` (returned) had a Remove stopped after its
/// key step, its page not yet told so.
async fn stopped_remove() -> (Device, Roster<changes::Data, changes::Admins>, EndpointId) {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster_with(
        device.open(StoreOptions::default()),
        None,
        Arc::new(RetireRefused),
    );
    give_key_source(&mut roster, &device, &a);
    started(&mut roster).await;
    roster.held_if_changed().expect("told at the start");
    roster.change(IdentityAct::Remove(a.clone()), 10, 10).await;
    roster.take_change_told();
    if let Some(held) = roster.held_if_changed() {
        assert_eq!(row_key(&held, &a), None, "the premise: the page is untold");
    }
    (device, roster, a)
}

/// Try again after a stopped Remove, before the turn that would tell the
/// page: the act tells the page the key is missing, and the row reads it
/// in that act, not a turn after. Mutation: `own_view_told` leaving
/// `key_row_before` -- the row reads no problem after the act.
#[tokio::test]
async fn the_row_follows_try_again_after_a_stopped_remove_in_its_act() {
    let (_device, mut roster, a) = stopped_remove().await;
    let updates = roster
        .execute(&a, Command::RetryKey, 11)
        .await
        .expect("held");
    assert_eq!(
        told_keys(updates, &a),
        [OwnKey::Unusable(KeyProblem::Missing)]
    );
    let held = roster.held_if_changed().expect("told in the same act");
    assert_eq!(row_key(&held, &a), Some(KeyProblem::Missing));
}

/// A Save after a stopped Remove tells the page its own view, the key
/// missing, and the row reads it in the Save's act. Mutation:
/// `set_own_card` not calling `own_view_told` -- the row reads no problem
/// after the Save.
#[tokio::test]
async fn the_row_follows_a_save_after_a_stopped_remove_in_its_act() {
    let (_device, mut roster, a) = stopped_remove().await;
    let save = Command::SetOwnCard {
        name: "Anna".to_owned(),
        surname: None,
        photo: interweave_human_ui_model::PhotoEdit::Keep,
    };
    let updates = roster.execute(&a, save, 11).await.expect("held");
    assert_eq!(
        told_keys(updates, &a),
        [OwnKey::Unusable(KeyProblem::Missing)]
    );
    let held = roster.held_if_changed().expect("told in the same act");
    assert_eq!(row_key(&held, &a), Some(KeyProblem::Missing));
}

/// Try again that opens the key while the own view cannot be read: the
/// act fails and tells the page nothing, so the row keeps reading the
/// problem the page shows; the next turn that reads the view tells the
/// page the key opened, and the row with it. Mutations: `retry_key` not
/// calling `hold_row_key` -- the row reads no problem after the failed
/// act; not owing the view -- the turn tells the page nothing.
#[tokio::test]
async fn a_try_again_whose_view_cannot_be_read_moves_the_row_with_the_next_turn() {
    use interweave_human_app_core::test_hooks::{Fault, StoreFaults};
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(None);
    let dir = key_dir(&device, &a);
    chmod(&dir, 0o777);
    give_key_source(&mut roster, &device, &a);
    started(&mut roster).await;
    let held = roster.held_if_changed().expect("told at the start");
    assert!(
        matches!(row_key(&held, &a), Some(KeyProblem::DirUnsafe { .. })),
        "the premise: {held:?}"
    );

    let faults = Arc::new(StoreFaults::default());
    roster
        .side_mut(&a)
        .expect("held")
        .lay_store_faults(faults.clone());
    faults.set_own_view(Fault::Fail);
    chmod(&dir, 0o700);
    let updates = roster
        .execute(&a, Command::RetryKey, 10)
        .await
        .expect("held");
    assert_eq!(told_keys(updates, &a), [], "the page is told nothing");
    if let Some(held) = roster.held_if_changed() {
        assert!(
            matches!(row_key(&held, &a), Some(KeyProblem::DirUnsafe { .. })),
            "not before the page: {held:?}"
        );
    }

    faults.set_own_view(Fault::Pass);
    let told = told_keys(roster.turn(11).await, &a);
    assert!(
        matches!(told[..], [OwnKey::Ready { .. }]),
        "the next turn tells the page the key opened: {told:?}"
    );
    let held = roster.held_if_changed().expect("told in the same turn");
    assert_eq!(row_key(&held, &a), None);
}

/// A start listing after a stopped Remove (Android lists again on every
/// view) tells the page its own view, the key missing, and the row reads
/// it with the listing. Mutations: `FacadeSide::start` not calling
/// `own_view_told` -- the row reads no problem after the start; the
/// roster's start not reading the rows again -- no rows are told.
#[tokio::test]
async fn the_row_follows_a_start_after_a_stopped_remove() {
    let (_device, mut roster, a) = stopped_remove().await;
    let start = roster
        .start()
        .into_iter()
        .find(|(identity, _)| *identity == a)
        .expect("its start")
        .1
        .expect("listed");
    assert_eq!(
        start.identity.map(|view| view.key),
        Some(OwnKey::Unusable(KeyProblem::Missing))
    );
    let held = roster.held_if_changed().expect("told with the start");
    assert_eq!(row_key(&held, &a), Some(KeyProblem::Missing));
}

/// A Save whose card the store wrote while the own view cannot be read:
/// the Save is done, not failed, since a failed command must have changed
/// nothing, and the page is told the new name at the next turn that reads
/// the view. Mutations: the read failure answered as the Save's failure
/// -- a `Failed` comes back; the view not owed -- the turn tells nothing.
#[tokio::test]
async fn a_save_written_whose_view_cannot_be_read_is_done_and_told_next_turn() {
    use interweave_human_app_core::test_hooks::{Fault, StoreFaults};
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(None);
    give_key_source(&mut roster, &device, &a);
    started(&mut roster).await;

    let faults = Arc::new(StoreFaults::default());
    roster
        .side_mut(&a)
        .expect("held")
        .lay_store_faults(faults.clone());
    faults.set_own_view(Fault::Fail);
    let save = Command::SetOwnCard {
        name: "Bettina".to_owned(),
        surname: None,
        photo: interweave_human_ui_model::PhotoEdit::Keep,
    };
    let updates: Vec<Update> = roster
        .execute(&a, save, 10)
        .await
        .expect("held")
        .into_iter()
        .filter(|(e, _)| e == &a)
        .flat_map(|(_, updates)| updates)
        .collect();
    assert!(
        !updates.iter().any(|u| matches!(u, Update::Failed { .. })),
        "the card is written, the Save not failed: {updates:?}"
    );
    assert!(
        !updates
            .iter()
            .any(|u| matches!(u, Update::IdentityShown(_))),
        "no view could be read: {updates:?}"
    );

    faults.set_own_view(Fault::Pass);
    let names: Vec<String> = roster
        .turn(11)
        .await
        .into_iter()
        .filter(|(e, _)| e == &a)
        .flat_map(|(_, updates)| updates)
        .filter_map(|u| match u {
            Update::IdentityShown(view) => Some(view.name),
            _ => None,
        })
        .collect();
    assert_eq!(names, ["Bettina"], "the next turn tells the saved name");
}
