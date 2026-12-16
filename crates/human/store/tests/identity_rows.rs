// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! One identity's rows deleted together (ADR-0061 decision 7, A
//! 2026-11-28; `human-client-ui.md` §13: after Remove "no table of the
//! store holds a row under its `EndpointId`", "nor does the `settings` row
//! of the identity last in front name it", checked by query), and the ids
//! that hold rows, which the clean-up rule reads.
//!
//! Two identities of one open share every route and channel here, so a
//! delete that reached past `local_endpoint_id` would show. Every key is
//! TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use interweave_human_store::{
    AppMessageId, Carried, HumanStore, InboundKind, InboundOrigin, JoinWritten, NewInbound,
    NewOutbound, OutboundDestination, OwnCard, Replacement, StoreError, StoreOptions,
};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{
    ChannelId, DirectDestination, EndpointId, MessageId, TransportIdentity,
};

const PEER: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
const CHANNEL: &str = "team";
/// TEST-ONLY markers: long and unique, so no other byte run matches.
const REMOVED: &[u8] = b"IDENTITY-ROWS-REMOVED-CONTENT-7b3d9f1a5c2e4b6d8f0a1c3e5b7d";
const OTHERS: &[u8] = b"IDENTITY-ROWS-OTHER-IDENTITY-CONTENT-2e4c6a8b0d1f3a5c7e9b";

fn removed() -> EndpointId {
    endpoint_id("human")
}

fn other() -> EndpointId {
    endpoint_id("second")
}

fn peer() -> TransportIdentity {
    TransportIdentity::parse(PEER).expect("canonical peer")
}

/// The remote endpoint both identities talk to.
fn remote() -> EndpointId {
    endpoint_id("remote")
}

fn hex_id(n: u32) -> String {
    format!("{n:032x}")
}

fn inbound(n: u32, channel: bool, payload: &[u8]) -> NewInbound {
    NewInbound {
        app_message_id: AppMessageId::parse(hex_id(n)).expect("canonical id"),
        origin: InboundOrigin {
            peer: peer(),
            endpoint: (!channel).then(remote),
            channel: channel.then(|| ChannelId::parse(CHANNEL).expect("canonical channel")),
        },
        media_type: None,
        payload: payload.to_vec(),
        received_at: 2_000 + u64::from(n),
        kind: InboundKind::Text,
    }
}

fn outbound(n: u32, channel: bool, payload: &[u8]) -> NewOutbound {
    NewOutbound {
        app_message_id: AppMessageId::parse(hex_id(n)).expect("canonical id"),
        transport_message_id: MessageId::parse_hex(&format!("{:032x}", u128::from(n) << 64))
            .expect("a transport id"),
        destination: if channel {
            OutboundDestination::Broadcast(ChannelId::parse(CHANNEL).expect("canonical channel"))
        } else {
            OutboundDestination::Direct(DirectDestination::to_endpoint(peer(), remote()))
        },
        media_type: None,
        payload: payload.to_vec(),
        created_at: 1_000,
    }
}

fn path_in(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().join("state").join("human.sqlite3")
}

fn open(path: &Path) -> HumanStore {
    HumanStore::open(path, &removed(), StoreOptions::default()).expect("opens")
}

/// Every kind of row an identity holds, written through `store` (a handle
/// speaking as that identity), `base` keeping the ids of two identities
/// apart; contacts and their routes by SQL, as a card's acceptance would
/// leave them, since an accepted card needs a signed vector.
fn seed(path: &Path, store: &mut HumanStore, identity: &EndpointId, base: u32, payload: &[u8]) {
    store
        .commit_pending_outbound(&outbound(base + 1, false, payload))
        .expect("a pending direct row");
    store
        .commit_pending_outbound(&outbound(base + 2, true, payload))
        .expect("a pending channel row");
    store
        .commit_unread_inbound(&inbound(base + 3, false, payload))
        .expect("an unread direct row");
    store
        .commit_unread_inbound(&inbound(base + 4, true, payload))
        .expect("an unread channel row");
    let kept = store
        .commit_unread_inbound(&inbound(base + 5, false, payload))
        .expect("to keep");
    let held = store.mark_read(kept, 3_000).expect("read");
    store.keep(&held, 3_001).expect("kept");
    let read = store
        .commit_unread_inbound(&inbound(base + 6, true, payload))
        .expect("to read");
    store.mark_read(read, 3_002).expect("read, a pair written");
    store
        .set_own_card(
            &OwnCard {
                endpoint: identity.clone(),
                name: format!("Name {base}"),
                surname: None,
                photo: None,
                person_saved: true,
            },
            3_003,
        )
        .expect("its own card");
    let conn = rusqlite::Connection::open(path).expect("a second connection");
    let contact = format!("contact-{base}");
    conn.execute(
        "INSERT INTO contacts (contact_id, local_endpoint_id, display_name, created_at, updated_at)
         VALUES (?1, ?2, 'A contact', 1, 1)",
        rusqlite::params![contact, identity.as_str()],
    )
    .expect("a contact");
    conn.execute(
        "INSERT INTO contact_routes (contact_id, local_endpoint_id, peer_id, endpoint_id)
         VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![contact, identity.as_str(), PEER, remote().as_str()],
    )
    .expect("its route");
    // The identity joined the channel both identities share (schema v18).
    assert_eq!(
        store
            .add_channel_join(
                &ChannelId::parse(CHANNEL).expect("canonical channel"),
                3_004
            )
            .expect("its join row"),
        JoinWritten::Added
    );
    // The identity replaced a predecessor and holds its share-again list.
    store
        .write_replaces(&predecessor(base), identity)
        .expect("its replaces record");
    assert_eq!(
        store
            .carry(&predecessor(base), identity, &[(peer(), remote(), 1)], 0)
            .expect("its share-again list"),
        Carried::Written { listed: 1, left: 0 }
    );
}

/// The identity the seeded identity `base` replaced.
fn predecessor(base: u32) -> EndpointId {
    endpoint_id(&format!("predecessor-{base}"))
}

/// Two identities on one store, each holding every kind of row on the
/// same route and the same channel, the removed one last in front.
fn two_identities(path: &Path) -> (HumanStore, HumanStore) {
    let mut first = open(path);
    let mut second = first.handle_speaking_as(other());
    seed(path, &mut first, &removed(), 0, REMOVED);
    seed(path, &mut second, &other(), 100, OTHERS);
    first.set_last_front(&removed()).expect("in front");
    (first, second)
}

/// Every table with a `local_endpoint_id` column, found by the column.
fn identity_tables(conn: &rusqlite::Connection) -> Vec<String> {
    let mut stmt = conn
        .prepare(
            "SELECT m.name FROM sqlite_master m
              WHERE m.type = 'table'
                AND EXISTS (SELECT 1 FROM pragma_table_info(m.name) p
                             WHERE p.name = 'local_endpoint_id')
              ORDER BY m.name",
        )
        .expect("prepare");
    stmt.query_map([], |r| r.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("names")
}

/// Each table's rows under `identity`, by the column; the own card by its
/// key, and whether the last-front row names it.
fn rows_of(path: &Path, identity: &EndpointId) -> Vec<(String, i64)> {
    let conn = rusqlite::Connection::open(path).expect("a second connection");
    let mut counts: Vec<(String, i64)> = identity_tables(&conn)
        .into_iter()
        .map(|table| {
            let n = conn
                .query_row(
                    &format!("SELECT COUNT(*) FROM {table} WHERE local_endpoint_id = ?1"),
                    [identity.as_str()],
                    |r| r.get(0),
                )
                .expect("count");
            (table, n)
        })
        .collect();
    for (name, sql) in [
        (
            "own_cards",
            "SELECT COUNT(*) FROM own_cards WHERE endpoint_id = ?1",
        ),
        (
            "settings last_front",
            "SELECT COUNT(*) FROM settings WHERE key = 'last_front' AND value = ?1",
        ),
    ] {
        let n = conn
            .query_row(sql, [identity.as_str()], |r| r.get(0))
            .expect("count");
        counts.push((name.to_owned(), n));
    }
    counts
}

/// Every cell of every table that equals `id`'s text, outside
/// `pending_adds`, as `table.column` once per cell: what a scan by
/// value finds whatever a column is called.
fn cells_naming(path: &Path, id: &EndpointId) -> Vec<String> {
    let conn = rusqlite::Connection::open(path).expect("a second connection");
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name <> 'pending_adds'")
        .expect("prepare")
        .query_map([], |r| r.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("names");
    let mut found = Vec::new();
    for table in tables {
        let columns: Vec<String> = conn
            .prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))
            .expect("prepare")
            .query_map([], |r| r.get(0))
            .expect("query")
            .collect::<Result<_, _>>()
            .expect("columns");
        for column in columns {
            let n: i64 = conn
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM \"{table}\" WHERE CAST(\"{column}\" AS TEXT) = ?1"
                    ),
                    [id.as_str()],
                    |r| r.get(0),
                )
                .expect("count");
            for _ in 0..n {
                found.push(format!("{table}.{column}"));
            }
        }
    }
    found
}

/// Mutation: `read_pairs` left out of the delete -- its row of the
/// removed identity stays. A table added later with a
/// `local_endpoint_id` column fails the premise until this test seeds it
/// and the delete names it.
#[test]
fn removing_an_identitys_rows_leaves_no_row_under_its_id_in_any_table() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut first, _second) = two_identities(&path);
    for (table, n) in rows_of(&path, &removed()) {
        assert!(
            n > 0,
            "the premise: {table} holds a row of the removed identity -- a new table with \
             the column is seeded here and named in the delete"
        );
    }
    first.remove_identity_rows(&removed()).expect("the rows go");
    for (table, n) in rows_of(&path, &removed()) {
        assert_eq!(n, 0, "{table} holds no row of the removed identity");
    }
    assert_eq!(
        cells_naming(&path, &removed()),
        Vec::<String>::new(),
        "no cell of any table names the removed identity"
    );
    assert_eq!(first.last_front().expect("read"), None);
}

/// Mutation: every identity's rows deleted (the identity's column dropped
/// from a delete's condition) -- the other identity's rows of the same
/// route and channel go too.
#[test]
fn another_identitys_rows_of_the_same_route_and_channel_stay() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut first, second) = two_identities(&path);
    let before = rows_of(&path, &other());
    let pending = second.pending_outbound().expect("read");
    let unread = second.unread_inbound().expect("read");
    let kept = second.kept_inbound().expect("read");
    first.remove_identity_rows(&removed()).expect("the rows go");
    let after = rows_of(&path, &other());
    let keep_last_front = |rows: Vec<(String, i64)>| {
        rows.into_iter()
            .filter(|(t, _)| t != "settings last_front")
            .collect::<Vec<_>>()
    };
    assert_eq!(
        keep_last_front(after),
        keep_last_front(before),
        "every table holds the other identity's rows as before"
    );
    assert_eq!(second.pending_outbound().expect("read"), pending);
    assert_eq!(second.unread_inbound().expect("read"), unread);
    assert_eq!(second.kept_inbound().expect("read"), kept);
    assert!(
        second.own_card(&other()).expect("read").is_some(),
        "its own card stays"
    );
}

/// Acceptance 13a (a): a deletion refused at its last statement (a
/// trigger planted on the last-front row's delete) deletes nothing.
/// Mutations: each statement its own transaction; and the last-front
/// row's delete made after the commit -- in both the rows before it are
/// gone.
#[test]
fn a_refusal_at_the_last_statement_keeps_every_row_and_the_last_front_row() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut first, _second) = two_identities(&path);
    let before = rows_of(&path, &removed());
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute_batch(
            "CREATE TRIGGER planted_refusal BEFORE DELETE ON settings
               WHEN old.key = 'last_front'
             BEGIN SELECT RAISE(ABORT, 'planted'); END;",
        )
        .expect("planted");
    let refused = first.remove_identity_rows(&removed());
    assert!(refused.is_err(), "the refusal is said: {refused:?}");
    assert_eq!(
        rows_of(&path, &removed()),
        before,
        "every row kept, the last-front row with them"
    );
    assert_eq!(first.last_front().expect("read"), Some(removed()));
}

/// Mutation: the last-front row deleted whatever it names -- the other
/// identity's row goes.
#[test]
fn the_last_front_row_goes_when_it_names_the_identity_and_stays_when_it_names_another() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut first, _second) = two_identities(&path);
    first.set_last_front(&other()).expect("the other in front");
    first.remove_identity_rows(&removed()).expect("the rows go");
    assert_eq!(
        first.last_front().expect("read"),
        Some(other()),
        "a row naming another identity stays"
    );
    first.set_last_front(&removed()).expect("in front again");
    first
        .remove_identity_rows(&removed())
        .expect("again, nothing else left");
    assert_eq!(
        first.last_front().expect("read"),
        None,
        "a row naming it goes"
    );
}

/// Mutation: the record's row of the id deleted with the rest.
#[test]
fn a_pending_add_record_is_never_taken() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut first, _second) = two_identities(&path);
    let unknown = endpoint_id("pending");
    first.add_pending_add(&removed()).expect("a record");
    first.add_pending_add(&unknown).expect("a record");
    first.remove_identity_rows(&removed()).expect("the rows go");
    first
        .remove_identity_rows(&unknown)
        .expect("an id with no rows");
    assert_eq!(
        first.pending_adds().expect("read"),
        vec![removed(), unknown],
        "every record stays"
    );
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

/// Read as `tests/released_content.rs` reads: a byte search of both files
/// for a TEST-ONLY marker, with the other identity's marker the control.
/// Mutation: no truncate after the commit -- the database file still
/// holds the removed content's page.
#[test]
fn deleted_content_is_in_neither_file_when_the_delete_returns() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (first, second) = two_identities(&path);
    drop((first, second));
    assert!(
        in_files(&path, REMOVED).0,
        "the premise: the removed identity's content reached the database file"
    );
    let mut store = open(&path);
    store.remove_identity_rows(&removed()).expect("the rows go");
    assert_eq!(
        in_files(&path, REMOVED),
        (false, false),
        "the removed content is in neither file while the store is open"
    );
    assert!(
        in_files(&path, OTHERS).0,
        "the control: the search sees the other identity's content"
    );
}

/// The transaction waits for the write lock once, at most the store's
/// five-second busy timeout, and then fails with nothing deleted.
/// About five seconds of real time. Mutation: the delete tried again
/// after the refusal -- it takes twice as long.
#[test]
fn a_delete_that_meets_a_held_write_lock_waits_once_and_keeps_every_row() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut first, _second) = two_identities(&path);
    let before = rows_of(&path, &removed());
    let holder = rusqlite::Connection::open(&path).expect("a second connection");
    holder
        .execute_batch("BEGIN IMMEDIATE; INSERT INTO settings (key, value) VALUES ('held', '1');")
        .expect("a write transaction held");
    let started = Instant::now();
    let refused = first.remove_identity_rows(&removed());
    let waited = started.elapsed();
    holder.execute_batch("ROLLBACK").expect("released");
    drop(holder);
    assert!(
        matches!(
            &refused,
            Err(StoreError::Sql(rusqlite::Error::SqliteFailure(e, _)))
                if e.code == rusqlite::ErrorCode::DatabaseBusy
        ),
        "busy is the answer: {refused:?}"
    );
    assert!(
        waited >= Duration::from_millis(4_500),
        "it waited for the lock: {waited:?}"
    );
    assert!(
        waited < Duration::from_millis(9_000),
        "and waited once: {waited:?}"
    );
    assert_eq!(rows_of(&path, &removed()), before, "every row kept");
}

/// Mutations: the union kept with its duplicates (`UNION ALL`) -- an id
/// is named once per row; and the pending-add record read with the rows
/// -- an id only it names is listed; the replaces record read with the
/// rows -- each seeded predecessor is listed; `channel_joins` left out of
/// the tables read -- an identity holding only a join row is not named.
#[test]
fn the_ids_with_rows_are_each_named_once_and_a_record_names_none() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut first, _second) = two_identities(&path);
    first
        .add_pending_add(&endpoint_id("pending"))
        .expect("a record");
    let joined_only = endpoint_id("joined-only");
    first
        .handle_speaking_as(joined_only.clone())
        .add_channel_join(&ChannelId::parse("elsewhere").expect("a channel"), 5)
        .expect("its one row");
    let mut all = vec![removed(), other(), joined_only.clone()];
    all.sort();
    assert_eq!(first.identities_with_rows().expect("read"), all);
    first.remove_identity_rows(&removed()).expect("the rows go");
    first
        .remove_identity_rows(&joined_only)
        .expect("its join row goes");
    assert_eq!(first.identities_with_rows().expect("read"), vec![other()]);
    first.remove_identity_rows(&other()).expect("the rows go");
    assert_eq!(
        first.identities_with_rows().expect("read"),
        Vec::<EndpointId>::new()
    );
}

fn replacement(old: EndpointId, new: EndpointId, carried: bool) -> Replacement {
    Replacement {
        old,
        new,
        carried,
        turned_off: false,
    }
}

/// Removing an identity takes the replaces row naming it as the NEW id
/// (`predecessor-0` by `removed`) and the row naming it as the OLD id
/// (`removed` by `successor`), and no other identity's row. Mutations:
/// the delete by `old_endpoint_id` alone -- the first row stays; by
/// `new_endpoint_id` alone -- the second stays; no delete -- both.
#[test]
fn removing_either_identity_takes_its_replaces_record() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut first, _second) = two_identities(&path);
    first
        .write_replaces(&removed(), &endpoint_id("successor"))
        .expect("the removed identity replaced in turn");
    assert_eq!(
        first.replaces().expect("read"),
        [
            replacement(predecessor(0), removed(), true),
            replacement(predecessor(100), other(), true),
            replacement(removed(), endpoint_id("successor"), false),
        ],
        "the premise"
    );
    first.remove_identity_rows(&removed()).expect("the rows go");
    assert_eq!(
        first.replaces().expect("read"),
        [replacement(predecessor(100), other(), true)],
        "a removed identity is named by no row; another's stays"
    );
    assert_eq!(
        first.share_again(&removed()).expect("read"),
        Vec::new(),
        "its list went with it"
    );
    assert_eq!(
        first.share_again(&other()).expect("read"),
        [(peer(), remote())],
        "another identity's list stays"
    );
}

/// Discarding a replacement by its new identity takes the record naming
/// it and every row of the new identity, and answers the old id; the
/// other identity's rows and record stay. A second discard finds no
/// record. Mutation: the replaces delete dropped from the shared delete
/// -- the record stays.
#[test]
fn discarding_a_replacement_takes_its_record_and_the_new_rows_alone() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut first, _second) = two_identities(&path);
    let kept = rows_of(&path, &removed());
    assert_eq!(
        first.discard_replacement(&other()).expect("discarded"),
        Some(predecessor(100)),
        "the old id the record named"
    );
    for (table, n) in rows_of(&path, &other()) {
        assert_eq!(n, 0, "{table} holds no row of the discarded identity");
    }
    assert_eq!(
        cells_naming(&path, &other()),
        Vec::<String>::new(),
        "no cell names it"
    );
    assert_eq!(rows_of(&path, &removed()), kept, "the other's rows stay");
    assert_eq!(
        first.replaces().expect("read"),
        [replacement(predecessor(0), removed(), true)]
    );
    assert_eq!(
        first.discard_replacement(&other()).expect("again"),
        None,
        "no record the second time"
    );
}

/// The discard is ONE transaction: refused at its last statement (a
/// trigger on the last-front row's delete), it keeps the record and every
/// row. Mutation: the rows' delete committed before the last-front row's
/// -- the record and rows are gone.
#[test]
fn a_discard_refused_at_its_last_statement_keeps_the_record_and_the_rows() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut first, _second) = two_identities(&path);
    first
        .set_last_front(&other())
        .expect("the new one in front");
    let before = rows_of(&path, &other());
    let records = first.replaces().expect("read");
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute_batch(
            "CREATE TRIGGER planted_refusal BEFORE DELETE ON settings
               WHEN old.key = 'last_front'
             BEGIN SELECT RAISE(ABORT, 'planted'); END;",
        )
        .expect("planted");
    let refused = first.discard_replacement(&other());
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(rows_of(&path, &other()), before, "every row kept");
    assert_eq!(first.replaces().expect("read"), records, "the record kept");
}

/// Remove's confirmation counts every pending message of the identity and
/// those holding an attempt, past one page of `pending_outbound` (which
/// refuses that many), and no other identity's. Mutation: the count read
/// as `pending_outbound()` and counted -- it refuses `TooManyRows`.
#[test]
fn pending_counts_are_the_identitys_own_and_unbounded_by_a_page() {
    use interweave_human_store::PendingCounts;
    let dir = tempfile::tempdir().expect("tempdir");
    let path = path_in(&dir);
    let mut store = open(&path);
    let mut second = store.handle_speaking_as(other());
    assert_eq!(
        store.pending_counts().expect("read"),
        PendingCounts::default()
    );
    let mut rows = Vec::new();
    for n in 1..=300 {
        rows.push(
            store
                .commit_pending_outbound(&outbound(n, n % 2 == 0, b"pending"))
                .expect("pending"),
        );
    }
    for row in rows.iter().take(7) {
        store.record_attempt(*row, 5_000).expect("attempted");
    }
    second
        .commit_pending_outbound(&outbound(1_000, false, b"pending"))
        .expect("pending");
    let attempted = second
        .commit_pending_outbound(&outbound(1_001, true, b"pending"))
        .expect("pending");
    second.record_attempt(attempted, 5_000).expect("attempted");
    assert!(
        matches!(
            store.pending_outbound(),
            Err(StoreError::TooManyRows { .. })
        ),
        "more than one page"
    );
    assert_eq!(
        store.pending_counts().expect("read"),
        PendingCounts {
            pending: 300,
            attempted: 7
        }
    );
    assert_eq!(
        second.pending_counts().expect("read"),
        PendingCounts {
            pending: 2,
            attempted: 1
        }
    );
}
