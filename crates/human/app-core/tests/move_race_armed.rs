// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The test build's Move race ARMED by the process itself
//! (`test_hooks::arm_move_race`), as the debug APK arms it from adb, where
//! no environment variable reaches an app process: it takes the place of
//! what `INTERWEAVE_TEST_MOVE_RACE` names. `tests/move_race_env.rs` proves
//! the environment's reading alone.
//!
//! This binary is its own process and holds ONE test: the race is the
//! process's, handed out once, so a second test here would find it taken.
//!
//! What this does NOT prove: the other five values (tests/cards.rs lays
//! them) or the APK's adb hook itself (a device run).
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use changes::{Device, human, started};
use interweave_human_app_core::test_hooks::{
    MOVE_RACE_VARIABLE, MoveMoment, MoveRace, arm_move_race,
};
use interweave_human_store::{AcceptedCard, StoreOptions};
use interweave_profile_identity::ProfileIdentity;

/// `delete-chosen`, armed over an environment naming `remove-route`: a
/// picker's opening, not its kind, takes nothing; the first confirmation
/// deletes the chosen contact and says so, not the environment's race;
/// a second confirmation finds the race taken. Mutations (as run): the
/// armed race not laid in the slot -- the environment's `remove-route`
/// races at the confirmation; the armed race not taken once -- the
/// second confirmation deletes Cee.
#[tokio::test]
async fn an_armed_move_race_takes_the_environments_place_once() {
    set_env();
    arm_move_race(MoveRace::DeleteChosen);
    let device = Device::new(0);
    let peers: Vec<_> = (0..3)
        .map(|_| {
            ProfileIdentity::generate()
                .transport_identity()
                .expect("peer id")
        })
        .collect();
    let ids: Vec<String> = {
        let mut store = device.open(StoreOptions::default());
        ["Ada", "Bea", "Cee"]
            .iter()
            .zip(&peers)
            .map(|(name, peer)| {
                store
                    .accept_card(
                        &AcceptedCard {
                            peer,
                            endpoint: &human(),
                            name,
                            surname: None,
                            identity_key: [9; 32],
                            photo: None,
                        },
                        1,
                    )
                    .expect("accepted")
                    .contact_id
            })
            .collect()
    };
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let picker = MoveMoment::PickerOpened {
        source: ids[0].clone(),
        peer: peers[0].clone(),
        endpoint: human(),
        listed: vec![ids[1].clone(), ids[2].clone()],
    };
    assert!(
        roster.race_move(&human(), &picker).is_none(),
        "not its kind"
    );
    let shown = |chosen: &str| MoveMoment::ConfirmationShown {
        source: ids[0].clone(),
        peer: peers[0].clone(),
        endpoint: human(),
        chosen: chosen.to_owned(),
        last: true,
    };
    let (_, line) = roster.race_move(&human(), &shown(&ids[1])).expect("raced");
    assert_eq!(line, "move race delete-chosen: deleted the chosen contact");
    assert_eq!(contacts(&device), 2, "Bea deleted");
    assert!(
        roster.race_move(&human(), &shown(&ids[2])).is_none(),
        "once in the process"
    );
    assert_eq!(contacts(&device), 2, "Cee kept");
}

fn contacts(device: &Device) -> i64 {
    device
        .sql()
        .query_row("SELECT COUNT(*) FROM contacts", [], |r| r.get(0))
        .expect("counted")
}

/// Set the variable to the race the armed one must take the place of.
/// The workspace denies `unsafe_code`; this one block
/// is the exception, as `set_var` is `unsafe` in edition 2024.
#[allow(unsafe_code)]
fn set_env() {
    // SAFETY: this binary has one test, and nothing here has started a
    // thread of its own before this call: the harness thread running the
    // test is the only one that reads or writes the environment.
    unsafe {
        std::env::set_var(MOVE_RACE_VARIABLE, "remove-route");
    }
}
