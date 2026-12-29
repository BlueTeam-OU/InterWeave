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

use std::path::{Path, PathBuf};

use interweave_human_store::{
    AppMessageId, CHANNEL_JOIN_CAP, ChannelJoin, ChannelPending, ConversationKept, HumanStore,
    InboundKind, InboundOrigin, JoinWritten, LeaveCounts, LeaveTold, Left, NewInbound, NewOutbound,
    OutboundDestination, RowId, SCHEMA_VERSION, StoreConversation, StoreError, StoreOptions,
};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, DirectDestination, MessageId, TransportIdentity};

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

fn peer() -> TransportIdentity {
    TransportIdentity::parse(PEER).expect("canonical peer")
}

fn outbound(n: u32, destination: OutboundDestination, payload: &[u8]) -> NewOutbound {
    NewOutbound {
        app_message_id: AppMessageId::parse(format!("{n:032x}")).expect("canonical id"),
        transport_message_id: MessageId::parse_hex(&format!("{:032x}", u128::from(n) << 64))
            .expect("a transport id"),
        destination,
        media_type: None,
        payload: payload.to_vec(),
        created_at: 1_000 + u64::from(n),
    }
}

fn channel_post(n: u32, name: &str) -> NewOutbound {
    outbound(n, OutboundDestination::Broadcast(channel(name)), b"a post")
}

fn direct_post(n: u32) -> NewOutbound {
    outbound(
        n,
        OutboundDestination::Direct(DirectDestination::to_endpoint(
            peer(),
            endpoint_id("remote"),
        )),
        b"a direct post",
    )
}

fn inbound(n: u32, channel_name: Option<&str>, kind: InboundKind) -> NewInbound {
    NewInbound {
        app_message_id: AppMessageId::parse(format!("{n:032x}")).expect("canonical id"),
        origin: InboundOrigin {
            peer: peer(),
            endpoint: channel_name.is_none().then(|| endpoint_id("remote")),
            channel: channel_name.map(channel),
        },
        media_type: None,
        payload: b"a post".to_vec(),
        received_at: 2_000 + u64::from(n),
        kind,
    }
}

fn channel_inbound(n: u32, name: &str) -> NewInbound {
    inbound(n, Some(name), InboundKind::Text)
}

// ----- schema v18 -----

/// A store at v17 holding a channel conversation (a pending post, an
/// unread post) opens at this build's version with the join table empty
/// -- no row written for a channel the store already holds -- and every
/// row it held kept. Mutations: `run_migrations` without `migration_18`
/// -- the open is refused, "table `channel_joins` is missing"; the
/// migration writing a row per stored channel -- the table is not empty.
#[test]
fn a_v17_store_opens_at_the_current_version_with_an_empty_join_table_and_every_row_kept() {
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
    assert_eq!(version(&path), SCHEMA_VERSION);
    assert_eq!(count(&path, "channel_joins"), 0, "no row written");
    assert_eq!(store.channel_joins().expect("read"), Vec::new());
    assert_eq!(store.pending_outbound().expect("read").len(), 1, "kept");
    assert_eq!(store.unread_inbound().expect("read").len(), 1, "kept");
}

/// A store already at this build's version is opened as it is: the same
/// schema text and the same join rows. Mutation (as run): `migrate`
/// running `migration_19` at v19 (no early return at the current
/// version, `migration_19` asked at `current <= 19`) -- the open fails,
/// the column already existing.
#[test]
fn a_store_at_the_current_version_is_opened_as_it_is() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    store
        .add_channel_join(&channel("team"), 7)
        .expect("a join row");
    drop(store);
    let before = schema_text(&path);
    let store = open(&path);
    assert_eq!(version(&path), SCHEMA_VERSION);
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

// ----- Leave -----

/// An unread row of `inbound`, read and kept: a kept row.
fn keep(store: &mut HumanStore, inbound: &NewInbound) {
    let row = store.commit_unread_inbound(inbound).expect("unread");
    let held = store.mark_read(row, 3_000).expect("read");
    store.keep(&held, 3_001).expect("kept");
}

/// What a Leave's confirmation told: `pending` posts, `may_have_reached`
/// of them as posts that may have reached the channel.
fn told(pending: u64, may_have_reached: u64) -> LeaveTold {
    LeaveTold {
        pending,
        may_have_reached,
    }
}

fn pending_rows(store: &HumanStore) -> Vec<RowId> {
    store
        .pending_outbound()
        .expect("read")
        .into_iter()
        .map(|p| p.row_id)
        .collect()
}

/// The Leave takes the row and the identity's pending posts to the
/// channel, and nothing else: another channel's row and posts and a direct
/// post stay. Mutation: the pending posts' delete dropped -- they stay.
#[test]
fn leave_deletes_the_row_and_the_pending_posts_to_the_channel_together() {
    let mut store = memory();
    store.add_channel_join(&channel("team"), 1).expect("joined");
    store
        .add_channel_join(&channel("other"), 2)
        .expect("joined");
    let a = store
        .commit_pending_outbound(&channel_post(1, "team"))
        .expect("pending");
    let b = store
        .commit_pending_outbound(&channel_post(2, "team"))
        .expect("pending");
    let c = store
        .commit_pending_outbound(&channel_post(3, "other"))
        .expect("pending");
    let d = store
        .commit_pending_outbound(&direct_post(4))
        .expect("pending");
    assert_eq!(
        store
            .leave_channel(&channel("team"), told(2, 0))
            .expect("left"),
        Left::Done {
            cancelled: vec![a, b]
        }
    );
    assert_eq!(store.channel_joins().expect("read"), [join("other", 2)]);
    assert_eq!(pending_rows(&store), [c, d], "the others' posts stay");
}

/// The Leave is ONE transaction: refused at its last statement (a trigger
/// planted on the row's delete), it keeps the row and every pending post.
/// Mutation: the pending posts' delete committed in a transaction of its
/// own before the row's -- the posts are gone.
#[test]
fn a_leave_refused_at_its_last_statement_keeps_the_row_and_every_pending_post() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    store.add_channel_join(&channel("team"), 1).expect("joined");
    let posts = [
        store
            .commit_pending_outbound(&channel_post(1, "team"))
            .expect("pending"),
        store
            .commit_pending_outbound(&channel_post(2, "team"))
            .expect("pending"),
    ];
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute_batch(
            "CREATE TRIGGER planted_refusal BEFORE DELETE ON channel_joins
             BEGIN SELECT RAISE(ABORT, 'planted'); END;",
        )
        .expect("planted");
    let refused = store.leave_channel(&channel("team"), told(2, 0));
    assert!(refused.is_err(), "the refusal is said: {refused:?}");
    assert_eq!(store.channel_joins().expect("read"), [join("team", 1)]);
    assert_eq!(pending_rows(&store), posts, "every pending post kept");
}

/// What the identity holds unread and kept of the channel stays after its
/// Leave, and still counts. Mutation: the Leave deleting the channel's
/// unread rows with its pending ones -- the unread rows are gone.
#[test]
fn leave_keeps_the_unread_and_kept_rows_of_the_channel() {
    let mut store = memory();
    store.add_channel_join(&channel("team"), 1).expect("joined");
    store
        .commit_unread_inbound(&channel_inbound(1, "team"))
        .expect("unread");
    keep(&mut store, &channel_inbound(2, "team"));
    let unread = store.unread_inbound().expect("read");
    let kept = store.kept_inbound().expect("read");
    assert_eq!(
        store
            .leave_channel(&channel("team"), told(0, 0))
            .expect("left"),
        Left::Done { cancelled: vec![] }
    );
    assert_eq!(store.unread_inbound().expect("read"), unread);
    assert_eq!(store.kept_inbound().expect("read"), kept);
    assert_eq!(
        store.leave_counts(&channel("team")).expect("counts"),
        LeaveCounts {
            unread: 1,
            kept: 1,
            pending: 0
        }
    );
}

/// A Leave under one identity deletes its row and posts alone: the other
/// identity's row and pending posts of the same channel stay. Mutation:
/// the identity dropped from the pending delete's condition -- the other's
/// posts go.
#[test]
fn leave_under_one_identity_keeps_the_other_identitys_row_and_pending_posts() {
    let mut first = memory();
    let mut second = first.handle_speaking_as(endpoint_id("second"));
    for store in [&mut first, &mut second] {
        store.add_channel_join(&channel("team"), 1).expect("joined");
    }
    first
        .commit_pending_outbound(&channel_post(1, "team"))
        .expect("pending");
    let theirs = second
        .commit_pending_outbound(&channel_post(2, "team"))
        .expect("pending");
    assert!(matches!(
        first
            .leave_channel(&channel("team"), told(1, 0))
            .expect("left"),
        Left::Done { .. }
    ));
    assert_eq!(first.channel_joins().expect("read"), Vec::new());
    assert_eq!(second.channel_joins().expect("read"), [join("team", 1)]);
    assert_eq!(pending_rows(&second), [theirs]);
}

/// Without a row of the channel the Leave deletes nothing, not even a
/// pending post to it. Mutation: the row's check dropped -- the post is
/// cancelled.
#[test]
fn leave_of_a_channel_with_no_row_deletes_nothing() {
    let mut store = memory();
    let post = store
        .commit_pending_outbound(&channel_post(1, "team"))
        .expect("pending");
    assert_eq!(
        store
            .leave_channel(&channel("team"), told(5, 0))
            .expect("answered"),
        Left::NotJoined
    );
    assert_eq!(pending_rows(&store), [post]);
}

/// More pending posts than the person was told of: nothing is deleted and
/// the answer says how many stand; as many as told, or fewer, is no
/// refusal. Mutations: the comparison dropped -- the Leave told of 2 of 3
/// is done; `>=` for `>` -- the Leave told of all 3 is refused.
#[test]
fn leave_with_more_pending_than_told_deletes_nothing_and_says_how_many() {
    let mut store = memory();
    store.add_channel_join(&channel("team"), 1).expect("joined");
    let posts: Vec<RowId> = (1..=3)
        .map(|n| {
            store
                .commit_pending_outbound(&channel_post(n, "team"))
                .expect("pending")
        })
        .collect();
    assert_eq!(
        store
            .leave_channel(&channel("team"), told(2, 0))
            .expect("answered"),
        Left::MorePending {
            pending: 3,
            attempted: 0
        }
    );
    assert_eq!(store.channel_joins().expect("read"), [join("team", 1)]);
    assert_eq!(pending_rows(&store), posts, "nothing deleted");
    assert_eq!(
        store
            .leave_channel(&channel("team"), told(3, 0))
            .expect("left"),
        Left::Done {
            cancelled: posts.clone()
        },
        "as many as told"
    );

    store.add_channel_join(&channel("team"), 2).expect("again");
    let one = store
        .commit_pending_outbound(&channel_post(4, "team"))
        .expect("pending");
    assert_eq!(
        store
            .leave_channel(&channel("team"), told(9, 0))
            .expect("left"),
        Left::Done {
            cancelled: vec![one]
        },
        "fewer than told is no refusal"
    );
}

/// A post gains its first attempt between the count and the Leave, the
/// total unchanged: the person was told it was unsent, so the Leave is
/// refused, deletes nothing and says both recounts. Mutations: the
/// attempted check dropped -- the Leave is done; `>=` for `>` -- the Leave
/// told of both attempts is refused.
#[test]
fn a_leave_refused_for_an_attempt_gained_since_the_count_deletes_nothing() {
    let mut store = memory();
    store.add_channel_join(&channel("team"), 1).expect("joined");
    let posts: Vec<RowId> = (1..=3)
        .map(|n| {
            store
                .commit_pending_outbound(&channel_post(n, "team"))
                .expect("pending")
        })
        .collect();
    store.record_attempt(posts[0], 4_000).expect("attempted");
    // Told: 3 posts, 1 of them may have reached. Then a second gains its
    // first attempt.
    store.record_attempt(posts[1], 4_001).expect("attempted");
    assert_eq!(
        store
            .leave_channel(&channel("team"), told(3, 1))
            .expect("answered"),
        Left::MorePending {
            pending: 3,
            attempted: 2
        }
    );
    assert_eq!(store.channel_joins().expect("read"), [join("team", 1)]);
    assert_eq!(pending_rows(&store), posts, "nothing deleted");
    assert_eq!(
        store
            .leave_channel(&channel("team"), told(3, 2))
            .expect("left"),
        Left::Done { cancelled: posts },
        "as many attempted as told"
    );
}

/// Told 2 posts, both as ones that may have reached: one stands with its
/// attempt and one without, the total no higher. That a post may have
/// arrived was said as what may be, so the Leave is done. Mutation: the
/// attempted check counting the posts without an attempt -- refused.
#[test]
fn fewer_attempted_than_told_with_more_unattempted_leaves() {
    let mut store = memory();
    store.add_channel_join(&channel("team"), 1).expect("joined");
    let attempted = store
        .commit_pending_outbound(&channel_post(1, "team"))
        .expect("pending");
    store.record_attempt(attempted, 4_000).expect("attempted");
    let unattempted = store
        .commit_pending_outbound(&channel_post(2, "team"))
        .expect("pending");
    assert_eq!(
        store
            .leave_channel(&channel("team"), told(2, 2))
            .expect("left"),
        Left::Done {
            cancelled: vec![attempted, unattempted]
        }
    );
    assert_eq!(store.channel_joins().expect("read"), Vec::new());
    assert_eq!(pending_rows(&store), Vec::<RowId>::new());
}

/// Fewer posts in all and fewer holding an attempt than told: the Leave
/// is done. Mutation: the attempted comparison flipped to `<` -- refused.
#[test]
fn fewer_in_both_counts_leaves() {
    let mut store = memory();
    store.add_channel_join(&channel("team"), 1).expect("joined");
    let post = store
        .commit_pending_outbound(&channel_post(1, "team"))
        .expect("pending");
    store.record_attempt(post, 4_000).expect("attempted");
    assert_eq!(
        store
            .leave_channel(&channel("team"), told(4, 3))
            .expect("left"),
        Left::Done {
            cancelled: vec![post]
        }
    );
}

/// The total higher than told refuses also where the told attempted
/// count covers every told post: the person was told of fewer posts.
/// Mutation: the total's check dropped -- the Leave is done.
#[test]
fn a_higher_total_refuses_whatever_the_told_attempted_count() {
    let mut store = memory();
    store.add_channel_join(&channel("team"), 1).expect("joined");
    let posts: Vec<RowId> = (1..=2)
        .map(|n| {
            store
                .commit_pending_outbound(&channel_post(n, "team"))
                .expect("pending")
        })
        .collect();
    assert_eq!(
        store
            .leave_channel(&channel("team"), told(1, 1))
            .expect("answered"),
        Left::MorePending {
            pending: 2,
            attempted: 0
        }
    );
    assert_eq!(store.channel_joins().expect("read"), [join("team", 1)]);
    assert_eq!(pending_rows(&store), posts, "nothing deleted");
}

fn wal(path: &Path) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push("-wal");
    PathBuf::from(p)
}

/// Whether `needle` is in the database file and in its WAL.
fn in_files(path: &Path, needle: &[u8]) -> (bool, bool) {
    let holds = |p: &Path| {
        std::fs::read(p).is_ok_and(|bytes| bytes.windows(needle.len()).any(|w| w == needle))
    };
    (holds(path), holds(&wal(path)))
}

/// TEST-ONLY markers: long and unique, so no other byte run matches.
const CANCELLED: &[u8] = b"CHANNEL-LEAVE-CANCELLED-CONTENT-5d1f3b7a9c0e2a4c6e8b0d2f";
const STAYS: &[u8] = b"CHANNEL-LEAVE-STAYING-CONTENT-8a0c2e4b6d8f1a3c5e7b9d1f";

/// Read as `tests/released_content.rs` reads: a byte search of both files
/// for a TEST-ONLY marker, another channel's post the control. Mutation:
/// no truncate after the commit -- the database file still holds the
/// cancelled post's page.
#[test]
fn a_leaves_cancelled_posts_are_in_neither_file_when_it_returns() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    store.add_channel_join(&channel("team"), 1).expect("joined");
    store
        .commit_pending_outbound(&outbound(
            1,
            OutboundDestination::Broadcast(channel("team")),
            CANCELLED,
        ))
        .expect("pending");
    store
        .commit_pending_outbound(&outbound(
            2,
            OutboundDestination::Broadcast(channel("other")),
            STAYS,
        ))
        .expect("pending");
    drop(store);
    assert!(
        in_files(&path, CANCELLED).0,
        "the premise: the post reached the database file"
    );
    let mut store = open(&path);
    assert!(matches!(
        store
            .leave_channel(&channel("team"), told(1, 0))
            .expect("left"),
        Left::Done { .. }
    ));
    assert_eq!(
        in_files(&path, CANCELLED),
        (false, false),
        "the cancelled post is in neither file while the store is open"
    );
    assert!(
        in_files(&path, STAYS).0,
        "the control: the search sees the other channel's post"
    );
}

/// The counts are of the channel and the identity alone, the inbound two
/// of the kinds this build shows. Mutations: the kind condition dropped --
/// the hidden row is counted; the channel condition dropped from the
/// pending count -- the other channel's post is counted; the identity's
/// -- the second identity's rows are counted.
#[test]
fn the_leave_counts_are_the_channels_and_the_identitys() {
    let mut store = memory();
    let mut second = store.handle_speaking_as(endpoint_id("second"));
    for n in 1..=2 {
        store
            .commit_unread_inbound(&channel_inbound(n, "team"))
            .expect("unread");
    }
    store
        .commit_unread_inbound(&inbound(3, Some("team"), InboundKind::Other))
        .expect("a hidden unread row");
    keep(&mut store, &channel_inbound(4, "team"));
    store
        .commit_pending_outbound(&channel_post(5, "team"))
        .expect("pending");
    // Another channel's, a direct conversation's, another identity's.
    store
        .commit_unread_inbound(&channel_inbound(6, "other"))
        .expect("unread");
    keep(&mut store, &inbound(7, None, InboundKind::Text));
    store
        .commit_pending_outbound(&channel_post(8, "other"))
        .expect("pending");
    store
        .commit_pending_outbound(&direct_post(9))
        .expect("pending");
    second
        .commit_unread_inbound(&channel_inbound(10, "team"))
        .expect("unread");
    keep(&mut second, &channel_inbound(11, "team"));
    second
        .commit_pending_outbound(&channel_post(12, "team"))
        .expect("pending");

    assert_eq!(
        store.leave_counts(&channel("team")).expect("counts"),
        LeaveCounts {
            unread: 2,
            kept: 1,
            pending: 1
        }
    );
    assert_eq!(
        store.leave_counts(&channel("none")).expect("counts"),
        LeaveCounts::default()
    );
}

/// Each conversation holding a kept row this build shows is named with its
/// count, a direct one and a channel; an unread-only conversation, a
/// hidden kept row and another identity's kept row are not. Mutations:
/// `kept_counts` reading the unread table -- the unread-only conversation
/// is named; the identity's condition dropped -- the second identity's
/// channel is named.
#[test]
fn the_kept_counts_name_each_conversation_holding_a_kept_row() {
    let mut store = memory();
    let mut second = store.handle_speaking_as(endpoint_id("second"));
    keep(&mut store, &channel_inbound(1, "team"));
    keep(&mut store, &channel_inbound(2, "team"));
    keep(&mut store, &inbound(3, None, InboundKind::Text));
    keep(&mut store, &inbound(4, Some("hidden"), InboundKind::Other));
    store
        .commit_unread_inbound(&channel_inbound(5, "unread-only"))
        .expect("unread");
    keep(&mut second, &channel_inbound(6, "theirs"));

    let mut counts = store.kept_counts().expect("counts");
    counts.sort_by(|a, b| a.conversation.cmp(&b.conversation));
    let mut expected = vec![
        ConversationKept {
            conversation: StoreConversation::Channel(channel("team")),
            kept: 2,
        },
        ConversationKept {
            conversation: StoreConversation::Direct {
                peer: peer(),
                endpoint: endpoint_id("remote"),
            },
            kept: 1,
        },
    ];
    expected.sort_by(|a, b| a.conversation.cmp(&b.conversation));
    assert_eq!(counts, expected);
}

/// A channel's pending rows are read for the handle's identity and the
/// channel alone, each with whether an attempt was made, and the identity's
/// pending rows elsewhere -- more than one page of `pending_outbound` --
/// neither refuse nor enter the read. Mutations: the channel condition
/// dropped -- the direct and other channel's rows are read; the identity's
/// -- the second identity's row is read; `attempts > 0` read as a constant
/// -- the attempted row reads as not attempted.
#[test]
fn the_channels_pending_rows_are_its_own_and_unbounded_by_the_identitys_others() {
    let mut store = memory();
    let mut second = store.handle_speaking_as(endpoint_id("second"));
    for n in 1..=257 {
        store
            .commit_pending_outbound(&direct_post(n))
            .expect("pending");
    }
    assert!(
        matches!(
            store.pending_outbound(),
            Err(StoreError::TooManyRows { .. })
        ),
        "the identity's pending rows are more than one page"
    );
    let a = store
        .commit_pending_outbound(&channel_post(300, "team"))
        .expect("pending");
    let b = store
        .commit_pending_outbound(&channel_post(301, "team"))
        .expect("pending");
    store.record_attempt(b, 5_000).expect("attempted");
    store
        .commit_pending_outbound(&channel_post(302, "other"))
        .expect("pending");
    second
        .commit_pending_outbound(&channel_post(303, "team"))
        .expect("pending");

    assert_eq!(
        store.channel_pending(&channel("team")).expect("read"),
        [
            ChannelPending {
                row_id: a,
                attempted: false
            },
            ChannelPending {
                row_id: b,
                attempted: true
            },
        ]
    );
    assert_eq!(
        store.channel_pending(&channel("none")).expect("read"),
        Vec::new()
    );
}
