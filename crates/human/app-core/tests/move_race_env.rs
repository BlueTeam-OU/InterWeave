// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The test build's Move race read from the ENVIRONMENT
//! (`INTERWEAVE_TEST_MOVE_RACE`), as design/2026-11-04-identities.md F33
//! and acceptance 18 set it for a graphical client. tests/cards.rs lays the
//! race through the facade's own faults, and a moment its laid race does
//! not take still falls through to the environment's reading: those tests
//! assume the variable unset, and assert it before they lay a race.
//!
//! This binary is its own process and holds ONE test, which sets the
//! variable before any roster exists: the race is handed out once per
//! process, so a second test here would find it taken.
//!
//! What this does NOT prove: the other five values (tests/cards.rs lays
//! them) or a graphical client's own runs (desktop-e2e's
//! `moving_races.rs`).
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use changes::{Device, human, started};
use interweave_human_app_core::test_hooks::{MOVE_RACE_VARIABLE, MoveMoment};
use interweave_human_store::{AcceptedCard, StoreOptions};
use interweave_profile_identity::ProfileIdentity;

/// `delete-chosen`, read from the environment: a picker's opening, not
/// its kind, takes nothing; the first confirmation deletes the chosen
/// contact and says so; a second confirmation finds the race taken.
/// Mutations (as run): the race not read from the environment -- the
/// confirmation races nothing; the race read afresh at every moment
/// rather than once -- the second confirmation deletes Cee.
#[tokio::test]
async fn the_move_race_is_read_from_the_environment_once() {
    set_env();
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

/// Set the variable. The workspace denies `unsafe_code`; this one block
/// is the exception, as `set_var` is `unsafe` in edition 2024.
#[allow(unsafe_code)]
fn set_env() {
    // SAFETY: this binary has one test, and nothing here has started a
    // thread of its own before this call: the harness thread running the
    // test is the only one that reads or writes the environment.
    unsafe {
        std::env::set_var(MOVE_RACE_VARIABLE, "delete-chosen");
    }
}
