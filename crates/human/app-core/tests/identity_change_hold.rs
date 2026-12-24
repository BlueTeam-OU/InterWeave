// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The identity changes' answer hold (`INTERWEAVE_TEST_IDENTITY_CHANGE_HOLD_FILE`,
//! `Roster::hold_identity_changes_while`; design/2026-10-21-contact-cards.md
//! section 5.2 "While a change runs"): a Make default or Turn off answered
//! while the file exists is not told, and is told once, in order, at the
//! first turn after the file is removed or the limit passed.
//!
//! What this does NOT prove: the variable's reading from the environment
//! (the Peers hold's `tests/peers_answer_hold_env.rs` shows the shape; this
//! binary sets no variable, so a test here never races one), or a window
//! reading `IdentityUndoWaiting` (desktop-e2e's).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use std::path::{Path, PathBuf};

use changes::{Device, human, started};
use interweave_human_app_core::test_hooks::IDENTITY_CHANGE_HOLD_LIMIT;
use interweave_human_app_core::{IdentityAct, IdentityTold, Roster};
use interweave_human_ui_model::DefaultEnding;
use interweave_transport_api::EndpointId;

type Held = Roster<changes::Data, changes::Admins>;

fn hold_file(name: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a directory");
    let file = dir.path().join(name);
    std::fs::write(&file, b"").expect("a hold file");
    (dir, file)
}

async fn turn_off(roster: &mut Held, identity: &EndpointId, now: u64) {
    roster
        .change(
            IdentityAct::SetEnabled {
                identity: identity.clone(),
                on: false,
            },
            now,
            now,
        )
        .await;
}

/// The endings told, in their order, nothing else.
fn endings(told: Vec<IdentityTold>) -> Vec<IdentityTold> {
    told.into_iter()
        .filter(|t| {
            matches!(
                t,
                IdentityTold::EnabledEnded { .. } | IdentityTold::DefaultEnded { .. }
            )
        })
        .collect()
}

fn turned_off(identity: &EndpointId) -> IdentityTold {
    IdentityTold::EnabledEnded {
        identity: identity.clone(),
        on: false,
        ending: DefaultEnding::Done,
    }
}

fn made_default(to: &EndpointId) -> IdentityTold {
    IdentityTold::DefaultEnded {
        to: to.clone(),
        ending: DefaultEnding::Done,
    }
}

/// A roster of two identities, started, holding under `file`.
async fn held_roster(device: &Device, file: &Path, default: bool) -> (Held, EndpointId) {
    let a = device.added(0);
    let mut roster = device.roster(default.then(|| a.clone()));
    started(&mut roster).await;
    let _ = roster.take_change_told();
    roster.hold_identity_changes_while(Some(file.to_owned()));
    (roster, a)
}

/// A Turn off answered while the file exists tells its facts (the roster
/// applied it) and not its ending, at the change and at every turn; the
/// file removed, the next turn tells the ending once, and the one after
/// nothing. Mutations (as run): the park never made (the ending told at
/// the change); the release never made (never told after the file goes).
#[tokio::test]
async fn a_turn_off_ending_is_parked_while_the_file_is_there_and_told_once_after() {
    let device = Device::new(1);
    let (_dir, file) = hold_file("hold");
    let (mut roster, _a) = held_roster(&device, &file, true).await;

    turn_off(&mut roster, &human(), 10).await;
    let told = roster.take_change_told();
    assert!(
        told.iter().any(|t| matches!(t, IdentityTold::Profile(_))),
        "the facts are told: {told:?}"
    );
    assert_eq!(endings(told.clone()), [], "{told:?}");
    for now in [11, 5_000] {
        roster.turn(now).await;
        assert_eq!(endings(roster.take_change_told()), [], "held at {now}");
    }

    std::fs::remove_file(&file).expect("the hold lifted");
    roster.turn(5_001).await;
    assert_eq!(endings(roster.take_change_told()), [turned_off(&human())]);
    roster.turn(5_002).await;
    assert_eq!(endings(roster.take_change_told()), []);
}

/// A Make default and a Turn off after it, both answered while the file
/// exists, are told in the order their endings came. Mutation (as run):
/// the parked endings released newest first.
#[tokio::test]
async fn parked_endings_are_told_in_the_order_they_came() {
    let device = Device::new(1);
    let (_dir, file) = hold_file("hold");
    let (mut roster, a) = held_roster(&device, &file, false).await;

    roster
        .change(IdentityAct::MakeDefault(a.clone()), 10, 10)
        .await;
    turn_off(&mut roster, &human(), 11).await;
    assert_eq!(endings(roster.take_change_told()), []);

    std::fs::remove_file(&file).expect("the hold lifted");
    roster.turn(12).await;
    assert_eq!(
        endings(roster.take_change_told()),
        [made_default(&a), turned_off(&human())]
    );
}

/// Past `IDENTITY_CHANGE_HOLD_LIMIT` from the ending, the file still there,
/// the next turn tells it; one millisecond before, it does not. Mutation
/// (as run): the limit ignored (never told).
#[tokio::test]
async fn a_parked_ending_is_told_past_the_limit_with_the_file_still_there() {
    let device = Device::new(1);
    let (_dir, file) = hold_file("hold");
    let (mut roster, _a) = held_roster(&device, &file, true).await;

    turn_off(&mut roster, &human(), 10).await;
    let _ = roster.take_change_told();
    let limit = u64::try_from(IDENTITY_CHANGE_HOLD_LIMIT.as_millis()).expect("fits");
    roster.turn(10 + limit - 1).await;
    assert_eq!(endings(roster.take_change_told()), []);
    roster.turn(10 + limit).await;
    assert_eq!(endings(roster.take_change_told()), [turned_off(&human())]);
}

/// Nothing is held where no file is named (the default of a roster built
/// with no variable) or the setter lifts it, though a file is there.
/// Mutation (as run): a named file's absence, or a lifted hold, counted as
/// held.
#[tokio::test]
async fn with_no_hold_named_an_ending_is_told_at_once() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(Some(a.clone()));
    started(&mut roster).await;
    let _ = roster.take_change_told();
    turn_off(&mut roster, &human(), 10).await;
    assert_eq!(endings(roster.take_change_told()), [turned_off(&human())]);

    let (_dir, file) = hold_file("hold");
    roster.hold_identity_changes_while(Some(file));
    roster.hold_identity_changes_while(None);
    roster
        .change(IdentityAct::MakeDefault(human()), 11, 11)
        .await;
    assert_eq!(endings(roster.take_change_told()).len(), 1);
}

/// A file named and absent holds nothing. Mutation (as run): `exists`
/// dropped from the held check.
#[tokio::test]
async fn a_named_file_that_is_not_there_holds_nothing() {
    let device = Device::new(1);
    let (dir, file) = hold_file("hold");
    std::fs::remove_file(&file).expect("no file");
    let (mut roster, _a) = held_roster(&device, &file, true).await;
    turn_off(&mut roster, &human(), 10).await;
    assert_eq!(endings(roster.take_change_told()), [turned_off(&human())]);
    drop(dir);
}
