// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The address changes' answer hold read from the ENVIRONMENT
//! (`INTERWEAVE_TEST_PEERS_ANSWER_HOLD_FILE`), as design/2026-10-22-add-a-peer.md
//! section 8's runs set it for a graphical client: `tests/silent_settings.rs`
//! lays the hold through `FacadeSide::hold_peers_answers_while` and never
//! reaches the environment's reading.
//!
//! This binary is its own process and holds ONE test: the variable is
//! read when a facade side is built, and a second test here would race
//! this one's `set_var`.
//!
//! What this does NOT prove: the hold's other behaviours (`silent_settings.rs`
//! lays them) or a graphical client's own runs.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use interweave_human_app_core::test_hooks::PEERS_ANSWER_HOLD_FILE_VARIABLE;
use interweave_human_app_core::{Command, FacadeSide, Update};
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{ClientConfig, TransportClient};
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::EndpointId;

const WALL: u64 = 1_786_600_000_000;
const ASKED: u64 = 1_000;

fn wall() -> u64 {
    WALL
}

fn human() -> EndpointId {
    endpoint_id("human")
}

/// A side over an answering fake daemon, built NOW: the facade reads the
/// variable as it is built.
fn side() -> FacadeSide<FakeNode, FakeNode> {
    let config = || FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![FakeEndpoint::open(human(), false)],
        default_endpoint: Some(human()),
        queue_bound: 16,
    };
    let node = FakeNetwork::pair(config(), config()).0;
    let client = TransportClient::new(
        node.clone(),
        node,
        HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store"),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: Vec::new(),
            max_payload_bytes: 49_152,
        },
        Box::new(wall),
        0,
    )
    .expect("an empty store");
    let mut side = FacadeSide::new(client, wall);
    let _ = side.start().expect("a start");
    side
}

/// Whether `updates` tell the add's `Done`.
fn done(updates: &[Update], add: &Command) -> bool {
    updates.contains(&Update::Done(add.clone()))
}

/// With the variable naming a file that exists, an add's answer and `Done`
/// are not told by its execute or a turn; the file removed, the next turn
/// tells them. With the variable empty, a side built then holds nothing
/// though a file is there. Mutations (as run): the facade's field set to
/// `None` instead of the variable's file; the variable's name misspelled in
/// the read -- either tells the add at once.
#[tokio::test]
async fn the_answer_hold_is_read_from_the_environment() {
    let dir = tempfile::tempdir().expect("a directory");
    let hold = dir.path().join("peers-answer-hold");
    std::fs::write(&hold, b"").expect("the hold");
    set_env(hold.as_os_str());

    let add = Command::AddAddresses(vec!["/ip4/192.168.1.20/tcp/4001".to_owned()]);
    let mut first = side();
    let executed = first.execute(add.clone(), ASKED).await;
    assert!(!done(&executed, &add), "held at execute: {executed:?}");
    for at in [ASKED + 1, ASKED + 500] {
        let turned = first.turn(at).await;
        assert!(!done(&turned, &add), "held at {at}: {turned:?}");
    }
    std::fs::remove_file(&hold).expect("the hold lifted");
    let turned = first.turn(ASKED + 501).await;
    assert!(done(&turned, &add), "released: {turned:?}");

    // An empty value names no file: nothing is held, though a file is
    // there at the path the first value named.
    std::fs::write(&hold, b"").expect("the hold again");
    set_env(std::ffi::OsStr::new(""));
    let mut open = side();
    let executed = open.execute(add.clone(), ASKED).await;
    assert!(done(&executed, &add), "told at once: {executed:?}");
}

/// Set the variable. The workspace denies `unsafe_code`; this one block is
/// the exception, as `set_var` is `unsafe` in edition 2024.
#[allow(unsafe_code)]
fn set_env(value: &std::ffi::OsStr) {
    // SAFETY: no other thread of this process reads or writes the
    // environment while this runs. This binary has one test, on a
    // current-thread runtime. The second call comes after a facade side
    // has run, and the threads such a side can start (transport-client's
    // `admin-slot-release` and `close-deadline`, on a connection that
    // ends without a completed close or at a final close) read no
    // environment.
    unsafe {
        std::env::set_var(PEERS_ANSWER_HOLD_FILE_VARIABLE, value);
    }
}
