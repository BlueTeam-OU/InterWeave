// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The acceptance-9 hook (`design/2026-11-19-stage22-migration-notice.md`
//! section 9, item 9): `HumanStore::refuse_writes` makes the open store
//! refuse every write as a read-only medium does, and degrades it through
//! the real health probe. The hook exists in test and debug builds only
//! (feature `test-hooks`, held off shipped graphs by
//! `tools/checks/check_shipped_test_hooks.sh`).
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use interweave_human_core::retention::StorageHealth;
use interweave_human_store::{
    AppMessageId, HumanStore, NewOutbound, OutboundDestination, StoreError, StoreOptions,
};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{DirectDestination, MessageId, TransportIdentity};

fn me() -> interweave_transport_api::EndpointId {
    endpoint_id("me")
}

fn outbound(n: u32) -> NewOutbound {
    NewOutbound {
        app_message_id: AppMessageId::parse(format!("{n:032x}")).expect("an id"),
        transport_message_id: MessageId::parse_hex(&format!("{:032x}", u128::from(n) + (1 << 100)))
            .expect("an id"),
        destination: OutboundDestination::Direct(DirectDestination::to_default(
            TransportIdentity::parse(endpoint_id("node-p").as_str()).expect("a PeerId"),
        )),
        media_type: None,
        payload: vec![1, 2, 3],
        created_at: 1,
    }
}

fn is_read_only(e: &StoreError) -> bool {
    matches!(
        e,
        StoreError::Sql(rusqlite::Error::SqliteFailure(f, _))
            if f.code == rusqlite::ErrorCode::ReadOnly
    )
}

fn open(path: &std::path::Path) -> HumanStore {
    HumanStore::open(path, &me(), StoreOptions::default()).expect("opens")
}

#[test]
fn refusing_writes_degrades_the_store_and_the_failure_is_the_real_one() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = open(&path);
    assert_eq!(store.health(), StorageHealth::Healthy);

    assert_eq!(
        store.refuse_writes().expect("the hook runs"),
        StorageHealth::Degraded
    );
    assert_eq!(store.health(), StorageHealth::Degraded);

    // A write that does not look at health first reaches SQLite, which
    // refuses it as a read-only database: the real failure, not the
    // store's own `Degraded`.
    let refused = store
        .forget_discarded_at_v14()
        .expect_err("a read-only connection refuses a delete");
    assert!(is_read_only(&refused), "{refused:?}");

    // The recheck still finds the medium refusing.
    let refused = store
        .recheck_health()
        .expect_err("the probe is a write and is refused");
    assert!(is_read_only(&refused), "{refused:?}");
    assert_eq!(store.health(), StorageHealth::Degraded);
}

#[test]
fn a_write_after_the_hook_is_not_applied_and_reads_still_answer() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = open(&path);
    store.set_last_front(&me()).expect("written before");
    store.commit_pending_outbound(&outbound(1)).expect("one");

    store.refuse_writes().expect("the hook runs");

    store
        .commit_pending_outbound(&outbound(2))
        .expect_err("a send is refused");
    store
        .set_last_front(&endpoint_id("other"))
        .expect_err("a setting is refused");

    assert_eq!(store.pending_outbound().expect("reads work").len(), 1);
    assert_eq!(store.last_front().expect("reads work"), Some(me()));
}

#[test]
fn every_handle_of_the_open_is_refused() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut first = open(&path);
    let mut second = first.handle_speaking_as(endpoint_id("other"));

    first.refuse_writes().expect("the hook runs");

    assert_eq!(second.health(), StorageHealth::Degraded);
    let refused = second
        .forget_discarded_at_v14()
        .expect_err("the other handle shares the connection");
    assert!(is_read_only(&refused), "{refused:?}");
}

#[test]
fn the_next_open_is_writable_and_healthy() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = open(&path);
    store.refuse_writes().expect("the hook runs");
    drop(store);

    let mut store = open(&path);
    assert_eq!(store.health(), StorageHealth::Healthy);
    store
        .commit_pending_outbound(&outbound(1))
        .expect("a fresh connection writes");
    assert_eq!(store.pending_outbound().expect("reads").len(), 1);
}
