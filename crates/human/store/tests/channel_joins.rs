// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! An identity's joined channels (schema v18; STATE.md's paragraph on an
//! identity's joined channels): one row per channel an identity joined,
//! the `ChannelId` and the join's local time and nothing of a post, at
//! most `CHANNEL_JOIN_CAP` rows under one identity with none evicted,
//! every call the handle's identity's.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use interweave_human_store::{
    AppMessageId, CHANNEL_JOIN_CAP, ChannelJoin, HumanStore, InboundKind, InboundOrigin,
    JoinWritten, NewInbound, NewOutbound, OutboundDestination, SCHEMA_VERSION, StoreError,
    StoreOptions,
};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, MessageId, TransportIdentity};

const PEER: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";

fn path_in(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("state").join("human.sqlite3")
}

fn open(path: &std::path::Path) -> HumanStore {
    HumanStore::open(path, &endpoint_id("human"), StoreOptions::default()).expect("opens")
}

fn memory() -> HumanStore {
    HumanStore::open_in_memory(&endpoint_id("human"), StoreOptions::default()).expect("opens")
}

fn version(path: &std::path::Path) -> i64 {
    rusqlite::Connection::open(path)
        .expect("a connection")
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("the version")
}

fn count(path: &std::path::Path, table: &str) -> i64 {
    rusqlite::Connection::open(path)
        .expect("a connection")
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .expect("a count")
}

/// The schema's text, every object, in a fixed order.
fn schema_text(path: &std::path::Path) -> Vec<(String, Option<String>)> {
    let conn = rusqlite::Connection::open(path).expect("a connection");
    let mut stmt = conn
        .prepare("SELECT name, sql FROM sqlite_master ORDER BY type, name")
        .expect("prepare");
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows")
}

fn channel(name: &str) -> ChannelId {
    ChannelId::parse(name).expect("canonical channel")
}

fn join(name: &str, at: u64) -> ChannelJoin {
    ChannelJoin {
        channel: channel(name),
        joined_at: at,
    }
}

fn channel_post(n: u32, name: &str) -> NewOutbound {
    NewOutbound {
        app_message_id: AppMessageId::parse(format!("{n:032x}")).expect("canonical id"),
        transport_message_id: MessageId::parse_hex(&format!("{:032x}", u128::from(n) << 64))
            .expect("a transport id"),
        destination: OutboundDestination::Broadcast(channel(name)),
        media_type: None,
        payload: b"a post".to_vec(),
        created_at: 1_000 + u64::from(n),
    }
}

fn channel_inbound(n: u32, name: &str) -> NewInbound {
    NewInbound {
        app_message_id: AppMessageId::parse(format!("{n:032x}")).expect("canonical id"),
        origin: InboundOrigin {
            peer: TransportIdentity::parse(PEER).expect("canonical peer"),
            endpoint: None,
            channel: Some(channel(name)),
        },
        media_type: None,
        payload: b"a post".to_vec(),
        received_at: 2_000 + u64::from(n),
        kind: InboundKind::Text,
    }
}

// ----- schema v18 -----

/// The version this build writes.
#[test]
fn this_build_writes_v18() {
    assert_eq!(SCHEMA_VERSION, 18);
}

/// A store at v17 holding a channel conversation (a pending post, an
/// unread post) opens at v18 with the join table empty -- no row written
/// for a channel the store already holds -- and every row it held kept.
/// Mutations: `run_migrations` without `migration_18` -- the open is
/// refused, "table `channel_joins` is missing"; the migration writing a
/// row per stored channel -- the table is not empty.
#[test]
fn a_v17_store_opens_at_v18_with_an_empty_join_table_and_every_row_kept() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    store
        .commit_pending_outbound(&channel_post(1, "team"))
        .expect("a pending post v17 holds");
    store
        .commit_unread_inbound(&channel_inbound(2, "team"))
        .expect("an unread post v17 holds");
    drop(store);
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute_batch(common::UNDO_V18)
        .expect("back to v17");
    assert_eq!(version(&path), 17);

    let store = open(&path);
    assert_eq!(version(&path), 18);
    assert_eq!(count(&path, "channel_joins"), 0, "no row written");
    assert_eq!(store.channel_joins().expect("read"), Vec::new());
    assert_eq!(store.pending_outbound().expect("read").len(), 1, "kept");
    assert_eq!(store.unread_inbound().expect("read").len(), 1, "kept");
}

/// A store already at v18 is opened as it is: the same schema text and
/// the same join rows. Mutation: `migrate` running `migration_18` at v18
/// -- the open fails, the table already existing.
#[test]
fn a_store_at_v18_is_opened_as_it_is() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    store
        .add_channel_join(&channel("team"), 7)
        .expect("a join row");
    drop(store);
    let before = schema_text(&path);
    let store = open(&path);
    assert_eq!(version(&path), 18);
    assert_eq!(schema_text(&path), before, "the schema unchanged");
    assert_eq!(store.channel_joins().expect("read"), [join("team", 7)]);
}

/// The join table in another shape -- a column missing, or the pair no
/// longer its primary key -- is refused at the next open. Mutation: no
/// `TableShape` for `channel_joins` -- both opens succeed.
#[test]
fn a_join_table_of_another_shape_is_refused_at_open() {
    for (what, table) in [
        (
            "no joined_at",
            "CREATE TABLE channel_joins (
                 local_endpoint_id TEXT NOT NULL,
                 channel_id TEXT NOT NULL,
                 PRIMARY KEY (local_endpoint_id, channel_id));",
        ),
        (
            "no primary key",
            "CREATE TABLE channel_joins (
                 local_endpoint_id TEXT NOT NULL,
                 channel_id TEXT NOT NULL,
                 joined_at INTEGER NOT NULL);",
        ),
        (
            "a post's body beside the row",
            "CREATE TABLE channel_joins (
                 local_endpoint_id TEXT NOT NULL,
                 channel_id TEXT NOT NULL,
                 joined_at INTEGER NOT NULL,
                 last_post BLOB,
                 PRIMARY KEY (local_endpoint_id, channel_id));",
        ),
    ] {
        let dir = common::private_tempdir();
        let path = path_in(&dir);
        drop(open(&path));
        rusqlite::Connection::open(&path)
            .expect("a second connection")
            .execute_batch(&format!("DROP TABLE channel_joins; {table}"))
            .expect("rebuilt by hand");
        match HumanStore::open(&path, &endpoint_id("human"), StoreOptions::default()) {
            Err(StoreError::Migration(why)) => {
                assert!(why.contains("channel_joins"), "{what}: {why}");
            }
            other => panic!("{what}: a join table of another shape is refused: {other:?}"),
        }
    }
}

// ----- the rows -----

/// A row written under one identity is read under it alone: a handle of
/// another identity -- a new one among them -- reads none of it, and its
/// own write is its own. Mutation: the read's `local_endpoint_id`
/// condition dropped -- the second handle reads the first one's row.
#[test]
fn a_join_row_is_its_identitys_and_another_handle_reads_none_of_it() {
    let mut first = memory();
    let mut second = first.handle_speaking_as(endpoint_id("second"));
    assert_eq!(
        first
            .add_channel_join(&channel("team"), 10)
            .expect("written"),
        JoinWritten::Added
    );
    assert_eq!(second.channel_joins().expect("read"), Vec::new());
    assert_eq!(
        second
            .add_channel_join(&channel("team"), 20)
            .expect("written"),
        JoinWritten::Added,
        "the same channel is another identity's own row"
    );
    assert_eq!(first.channel_joins().expect("read"), [join("team", 10)]);
    assert_eq!(second.channel_joins().expect("read"), [join("team", 20)]);
}

/// The rows are read by their time, then by the channel.
/// Mutation: `ORDER BY channel_id` alone -- `b` is read before `c`.
#[test]
fn the_join_rows_are_read_by_their_time_then_their_channel() {
    let mut store = memory();
    for (name, at) in [("c", 1), ("b", 2), ("a", 2)] {
        store.add_channel_join(&channel(name), at).expect("written");
    }
    assert_eq!(
        store.channel_joins().expect("read"),
        [join("c", 1), join("a", 2), join("b", 2)]
    );
}

/// A second Join of a channel held keeps one row and its first time, and
/// at the bound it is answered held, not full. Mutation: the bound
/// counting every row of the identity, its own included -- the 64th
/// channel's second Join is answered `Full`.
#[test]
fn joining_a_channel_twice_keeps_one_row_and_is_no_65th() {
    let mut store = memory();
    assert_eq!(
        store
            .add_channel_join(&channel("team"), 1)
            .expect("written"),
        JoinWritten::Added
    );
    assert_eq!(
        store.add_channel_join(&channel("team"), 2).expect("again"),
        JoinWritten::Held
    );
    assert_eq!(store.channel_joins().expect("read"), [join("team", 1)]);
    for n in 1..CHANNEL_JOIN_CAP {
        store
            .add_channel_join(&channel(&format!("c{n:02}")), 10)
            .expect("written");
    }
    assert_eq!(store.channel_joins().expect("read").len(), CHANNEL_JOIN_CAP);
    assert_eq!(
        store.add_channel_join(&channel("team"), 3).expect("again"),
        JoinWritten::Held,
        "a row held is no 65th"
    );
    assert_eq!(store.channel_joins().expect("read").len(), CHANNEL_JOIN_CAP);
}

/// The 65th channel is refused and no row is evicted; another identity
/// at the bound does not bound this one. Mutations: the bound `>` in
/// place of `>=` -- a 65th row is written; the count over every
/// identity's rows -- the second identity's first Join is answered full.
#[test]
fn the_65th_join_row_is_refused_and_no_row_is_evicted() {
    let mut store = memory();
    let mut second = store.handle_speaking_as(endpoint_id("second"));
    for n in 0..CHANNEL_JOIN_CAP {
        assert_eq!(
            store
                .add_channel_join(&channel(&format!("c{n:02}")), 10)
                .expect("written"),
            JoinWritten::Added
        );
    }
    let before = store.channel_joins().expect("read");
    assert_eq!(
        store
            .add_channel_join(&channel("one-more"), 11)
            .expect("answered"),
        JoinWritten::Full
    );
    assert_eq!(
        store.channel_joins().expect("read"),
        before,
        "nothing written, no row evicted"
    );
    assert_eq!(
        second
            .add_channel_join(&channel("one-more"), 12)
            .expect("written"),
        JoinWritten::Added,
        "another identity at the bound does not bound this one"
    );
}

/// A time past `i64::MAX` is refused before anything is written.
#[test]
fn a_join_time_the_column_cannot_hold_is_refused() {
    let mut store = memory();
    assert!(matches!(
        store.add_channel_join(&channel("team"), u64::MAX),
        Err(StoreError::TimestampOutOfRange { .. })
    ));
    assert_eq!(store.channel_joins().expect("read"), Vec::new());
}

/// A row whose channel this build would not write is answered corrupt,
/// not skipped. Mutation: the parse's error dropped (`filter_map`) -- the
/// read answers an empty list.
#[test]
fn a_join_row_that_is_no_channel_is_corrupt() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    drop(open(&path));
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute(
            "INSERT INTO channel_joins (local_endpoint_id, channel_id, joined_at)
             VALUES (?1, ' not a channel', 1)",
            [endpoint_id("human").as_str()],
        )
        .expect("a row by hand");
    assert!(matches!(
        open(&path).channel_joins(),
        Err(StoreError::Corrupt(_))
    ));
}
