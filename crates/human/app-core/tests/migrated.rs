// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The migration notice through the facade, over a real store migrated
//! from schema v13 (design/2026-11-19-stage22-migration-notice.md; STATE.md
//! §Migrations): the start carries the counts the store's row holds, OK's
//! [`Command::ForgetMigrated`] deletes the row and nothing else does, and
//! a delete the store refuses leaves the row for the next open while the
//! session goes storage degraded.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

#[path = "../../store/tests/common/mod.rs"]
mod store_common;

use interweave_human_app_core::{Command, FacadeSide, Failure, Update};
use interweave_human_client_api::{ClientEvent, SessionState};
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{ClientConfig, TransportClient};
use interweave_human_ui_model::MigratedCounts;
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::EndpointId;

/// The identity the start speaks as, and the one every open of the store
/// here names: a store opened as another reads empty.
fn me() -> EndpointId {
    endpoint_id("human")
}

fn node() -> FakeConfig {
    FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![FakeEndpoint::open(me(), false)],
        default_endpoint: Some(me()),
        queue_bound: 16,
    }
}

fn facade(node: &FakeNode, store: HumanStore) -> FacadeSide<FakeNode, FakeNode> {
    let client = TransportClient::new(
        node.clone(),
        node.clone(),
        store,
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![me()],
            channels: vec![],
            max_payload_bytes: 49_152,
        },
        Box::new(|| 1),
        0,
    )
    .expect("facade");
    FacadeSide::new(client, || 1)
}

fn open(path: &std::path::Path) -> HumanStore {
    HumanStore::open(path, &me(), StoreOptions::default()).expect("opens")
}

/// A store this build made, put back to v13; with `discards`, holding
/// three pending rows the v14 migration discards and counts -- two never
/// attempted, one attempted twice, so the two counts differ -- and a
/// stranger's unread message,
/// whose conversation no accepted card names. Not yet opened by this
/// build, so the next open migrates it.
fn v13_store(discards: bool) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = store_common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(open(&path));
    let conn = rusqlite::Connection::open(&path).expect("a second connection");
    conn.execute_batch(store_common::UNDO_V14)
        .expect("back to v13");
    if discards {
        let peer = endpoint_id("node-p").as_str().to_owned();
        conn.execute(
            "INSERT INTO pending_outbound
                 (app_message_id, transport_message_id, destination_peer,
                  destination_endpoint, channel_id, payload, created_at, attempts)
             VALUES (?1, randomblob(16), ?2, 'stranger', NULL, x'01', 1, 0)",
            rusqlite::params![format!("{:032x}", 1), peer],
        )
        .expect("a pending row never attempted");
        conn.execute(
            "INSERT INTO pending_outbound
                 (app_message_id, transport_message_id, destination_peer,
                  destination_endpoint, channel_id, payload, created_at, attempts)
             VALUES (?1, randomblob(16), ?2, 'stranger', NULL, x'01', 4, 0)",
            rusqlite::params![format!("{:032x}", 4), peer],
        )
        .expect("a second pending row never attempted");
        conn.execute(
            "INSERT INTO pending_outbound
                 (app_message_id, transport_message_id, destination_peer,
                  destination_endpoint, channel_id, payload, created_at, attempts)
             VALUES (?1, randomblob(16), ?2, 'stranger', NULL, x'01', 2, 2)",
            rusqlite::params![format!("{:032x}", 2), peer],
        )
        .expect("a pending row attempted");
        conn.execute(
            "INSERT INTO unread_inbound
                 (app_message_id, source_peer, source_endpoint, channel_id, payload,
                  received_at, kind)
             VALUES (?1, ?2, 'stranger', NULL, x'7b7d', 3, 'text')",
            rusqlite::params![format!("{:032x}", 3), peer],
        )
        .expect("an unread row");
    }
    (dir, path)
}

/// What the rows of [`v13_store`] come to, as the dialog's lines read them.
const DISCARDED: MigratedCounts = MigratedCounts {
    not_sent: 2,
    may_have_reached: 1,
    cards: 0,
    unread: 1,
    kept: 0,
    conversations: 1,
    contacts: 0,
    combined: 0,
};

fn done(updates: &[Update], command: &Command) -> bool {
    updates
        .iter()
        .any(|u| matches!(u, Update::Done(c) if c == command))
}

fn failed(updates: &[Update], command: &Command) -> Option<Failure> {
    updates.iter().find_map(|u| match u {
        Update::Failed { command: c, why } if c == command => Some(*why),
        _ => None,
    })
}

/// The start carries the row's counts, each under its own line's name --
/// the attempted pending row as may have reached, never as not sent --
/// and the open that shows them deletes nothing; OK's command deletes the
/// row, so the next open reads none. Mutations: `migrated_counts`
/// swapping the two pending counts fails the first assertion;
/// `ForgetMigrated` deleting nothing fails the last.
#[tokio::test]
async fn the_start_carries_the_counts_and_ok_deletes_the_row() {
    let (_dir, path) = v13_store(true);
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut side = facade(&a, open(&path));
    let start = side.start().expect("started");
    assert_eq!(start.migrated, Some(DISCARDED));
    assert!(
        open(&path).discarded_at_v14().expect("read").is_some(),
        "the open that shows the counts deletes nothing"
    );

    let updates = side.execute(Command::ForgetMigrated, 2).await;
    assert!(done(&updates, &Command::ForgetMigrated), "{updates:?}");
    Box::pin(side.close()).await;
    drop(side);
    assert_eq!(open(&path).discarded_at_v14().expect("read"), None);
}

/// With no OK the row outlives the session, and the next start carries
/// the same counts (acceptance 7). Mutation: the start deleting the row
/// it read fails it.
#[tokio::test]
async fn without_ok_the_row_outlives_the_session() {
    let (_dir, path) = v13_store(true);
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut side = facade(&a, open(&path));
    assert_eq!(side.start().expect("started").migrated, Some(DISCARDED));
    let _ = side.turn(2).await;
    Box::pin(side.close()).await;
    drop(side);

    let mut again = facade(&a, open(&path));
    assert_eq!(again.start().expect("started").migrated, Some(DISCARDED));
    Box::pin(again.close()).await;
}

/// The store made to refuse writes under an open session (acceptance 9's
/// hook): OK's delete is refused, the next turn finds the store degraded
/// and the session says storage degraded, a later start of the same side
/// carries no counts -- the person pressed OK -- and the row is still
/// there for the next open. The hook degrades the store's health itself,
/// as a failing medium's first refused write does, so the degraded
/// session here is the hook's path through the client's tick, not proof
/// that the refused delete alone would raise it. Mutation:
/// `ForgetMigrated` not noting the acknowledgement fails the start's
/// assertion.
#[tokio::test]
async fn an_acknowledgement_the_store_refuses_leaves_the_row_and_degrades_the_session() {
    let (_dir, path) = v13_store(true);
    let (a, _b) = FakeNetwork::pair(node(), node());
    let store = open(&path);
    let mut hook = store.handle_speaking_as(me());
    let mut side = facade(&a, store);
    assert_eq!(side.start().expect("started").migrated, Some(DISCARDED));
    let _ = side.turn(2).await;

    hook.refuse_writes().expect("the hook runs");
    let updates = side.execute(Command::ForgetMigrated, 3).await;
    assert_eq!(
        failed(&updates, &Command::ForgetMigrated),
        Some(Failure::StorageUnavailable),
        "{updates:?}"
    );
    let updates = side.turn(4).await;
    assert!(
        updates.iter().any(|u| matches!(
            u,
            Update::Client(ClientEvent::Session(SessionState::StorageDegraded))
        )),
        "the session goes storage degraded: {updates:?}"
    );
    assert_eq!(
        side.start().expect("started").migrated,
        None,
        "acknowledged: no notice again in this session"
    );
    Box::pin(side.close()).await;
    drop(side);
    drop(hook);

    assert_eq!(
        open(&path).discarded_at_v14().expect("read"),
        Some(interweave_human_store::DiscardedAtV14 {
            conversations: 1,
            unread: 1,
            kept: 0,
            pending_never_attempted: 2,
            pending_may_have_reached: 1,
            contacts: 0,
            contacts_combined: 0,
            card_proposals: 0,
        }),
        "the row stays for the next open"
    );
}

/// A store whose migration discarded nothing holds no row, and its start
/// carries no counts (acceptance 1).
#[tokio::test]
async fn a_store_whose_migration_discarded_nothing_carries_no_counts() {
    let (_dir, path) = v13_store(false);
    let (a, _b) = FakeNetwork::pair(node(), node());
    let store = open(&path);
    assert_eq!(store.discarded_at_v14().expect("read"), None, "control");
    let mut side = facade(&a, store);
    assert_eq!(side.start().expect("started").migrated, None);
    Box::pin(side.close()).await;
}

/// A row the store cannot read fails no start: no notice at this open,
/// and the row stays, untouched, for the next. Mutation: the start
/// propagating the read's error fails it.
#[tokio::test]
async fn a_row_that_cannot_be_read_shows_no_notice_and_stays() {
    let (_dir, path) = v13_store(true);
    drop(open(&path));
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute(
            "UPDATE settings SET value = 'not counts' WHERE key = 'v14_discarded'",
            [],
        )
        .expect("the row, made unreadable");
    let store = open(&path);
    assert!(store.discarded_at_v14().is_err(), "control: unreadable");
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut side = facade(&a, store);
    assert_eq!(side.start().expect("started").migrated, None);
    Box::pin(side.close()).await;
    drop(side);
    let value: String = rusqlite::Connection::open(&path)
        .expect("read back")
        .query_row(
            "SELECT value FROM settings WHERE key = 'v14_discarded'",
            [],
            |r| r.get(0),
        )
        .expect("the row stays");
    assert_eq!(value, "not counts");
}
