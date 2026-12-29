// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Storage mechanics: schema shape, migration, bounds, and degradation.
//!
//! The retention TRANSITIONS are proved in `tests/human-retention` at the
//! repository root, against a real file that is closed and reopened.
//! What this suite proves is the layer beneath them — that the database
//! this build opens is the one it thinks it opened, and that a medium
//! failure is reported as degradation rather than swallowed.

#![allow(clippy::expect_used, clippy::panic)]

mod common;

use common::{UNDO_V10, UNDO_V12};

/// What v9 added (plan §29 step 2), undone on a file this build made: the
/// older-version tests below fake an earlier schema that way, so each
/// undoes the later migrations, this one included.
const UNDO_V9: &str = "DROP TABLE own_cards;
     ALTER TABLE contacts DROP COLUMN name_source;
     ALTER TABLE contacts DROP COLUMN name_at;
     ALTER TABLE contacts DROP COLUMN photo_source;
     ALTER TABLE contacts DROP COLUMN photo_at;
     ALTER TABLE contacts DROP COLUMN photo;
     ALTER TABLE contacts ADD COLUMN avatar_ref TEXT;
     ALTER TABLE contact_routes DROP COLUMN identity_key;
     ALTER TABLE conversation_index DROP COLUMN card_shared_at;
     ";

use std::os::unix::fs::PermissionsExt;

use interweave_human_core::retention::{StorageHealth, TerminalCause};
use interweave_human_store::{
    AppMessageId, HumanStore, InboundOrigin, NewInbound, NewOutbound, OutboundDestination,
    PageLimits, PageLimitsError, READ_PAIR_CAP, SCHEMA_VERSION, StoreError, StoreOptions, name_key,
};
use interweave_transport_api::{
    ChannelId, DirectDestination, MediaType, MessageId, TransportIdentity,
};

const PEER: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
const PEER_B: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";
const ID_A: &str = "0123456789abcdef0123456789abcdef";
const ID_B: &str = "fedcba9876543210fedcba9876543210";

fn peer() -> TransportIdentity {
    TransportIdentity::parse(PEER).expect("the fixture peer id is canonical")
}

fn other_peer() -> TransportIdentity {
    TransportIdentity::parse(PEER_B).expect("the second fixture peer id is canonical")
}

fn inbound_from(who: TransportIdentity, id: &str, payload: Vec<u8>) -> NewInbound {
    NewInbound {
        origin: InboundOrigin {
            peer: who,
            endpoint: None,
            channel: None,
        },
        ..inbound(id, payload)
    }
}

fn inbound_via(endpoint: &str, id: &str, payload: Vec<u8>) -> NewInbound {
    NewInbound {
        origin: InboundOrigin {
            peer: peer(),
            endpoint: Some(interweave_test_support::endpoint_keys::endpoint_id(
                endpoint,
            )),
            channel: None,
        },
        ..inbound(id, payload)
    }
}

fn inbound_on(channel: &str, id: &str, payload: Vec<u8>) -> NewInbound {
    NewInbound {
        origin: InboundOrigin {
            peer: peer(),
            endpoint: None,
            channel: Some(ChannelId::parse(channel).expect("test channel is canonical")),
        },
        ..inbound(id, payload)
    }
}

/// A transport id distinct per test row and never equal to its
/// application id (the two identities stay apart): `id` reversed.
fn transport_id(id: &str) -> MessageId {
    MessageId::parse_hex(&id.chars().rev().collect::<String>()).expect("32 hex characters")
}

fn outbound(id: &str, payload: Vec<u8>) -> NewOutbound {
    NewOutbound {
        app_message_id: AppMessageId::parse(id).expect("test id is canonical"),
        transport_message_id: transport_id(id),
        destination: OutboundDestination::Direct(DirectDestination::to_default(peer())),
        media_type: Some(
            MediaType::parse("application/vnd.interweave-human-chat+json;v=2")
                .expect("a valid test media type"),
        ),
        payload,
        created_at: 1_000,
    }
}

fn inbound(id: &str, payload: Vec<u8>) -> NewInbound {
    NewInbound {
        app_message_id: AppMessageId::parse(id).expect("test id is canonical"),
        origin: InboundOrigin {
            peer: peer(),
            endpoint: None,
            channel: None,
        },
        media_type: None,
        payload,
        received_at: 2_000,
        kind: interweave_human_store::InboundKind::Text,
    }
}

/// Read and leave unkept [`READ_PAIR_CAP`] other messages, so every read
/// pair recorded before is evicted: the state after enough other reads,
/// in which a copy of an older message is admitted again.
fn evict_read_pairs(store: &mut HumanStore) {
    for n in 0..READ_PAIR_CAP {
        let id = format!("{:032x}", 0xe000_0000_0000_u128 + n as u128);
        let row = store
            .commit_unread_inbound(&inbound(&id, b"filler".to_vec()))
            .expect("a filler commit");
        store.mark_read(row, 1_500).expect("a filler read");
    }
}

fn memory() -> HumanStore {
    HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("in-memory store opens")
}

#[test]
fn a_timestamp_the_store_cannot_represent_is_refused_not_saturated() {
    // Every public timestamp crossed into SQL as
    // `i64::try_from(v).unwrap_or(i64::MAX)`, so `i64::MAX`, `i64::MAX + 1`
    // and `u64::MAX` all stored the same value -- distinct accepted inputs
    // collapsing into one, which is a public invariant broken quietly
    // rather than a limit enforced. No clock reaches it, so a caller who
    // does is a bug or a hostile input and is better told. Review finding.
    let mut store = memory();
    let mut new = inbound("00000000000000000000000000000001", vec![1]);
    new.received_at = u64::MAX;
    match store.commit_unread_inbound(&new) {
        Err(StoreError::TimestampOutOfRange { field, got }) => {
            assert_eq!(field, "received_at");
            assert_eq!(got, u64::MAX);
        }
        other => panic!("an unrepresentable timestamp must be refused: {other:?}"),
    }
    assert!(
        store.unread_inbound().expect("read").is_empty(),
        "and nothing is stored under a saturated value"
    );

    // The largest value that IS representable still works, so the refusal
    // is a ceiling and not an off-by-one.
    let mut edge = inbound("00000000000000000000000000000002", vec![2]);
    edge.received_at = u64::try_from(i64::MAX).expect("i64::MAX fits in u64");
    store
        .commit_unread_inbound(&edge)
        .expect("the largest representable timestamp is accepted");
    assert_eq!(store.unread_inbound().expect("read").len(), 1);
}

#[test]
fn a_zero_record_ceiling_is_refused_rather_than_ending_the_enumeration() {
    // It did not page, it TERMINATED. The query fetches `max_records + 1`
    // to tell a full page from a finished one, so a zero ceiling fetched
    // one row; the first row of a page is emitted unconditionally, so it
    // went out; no second row was ever seen, so the page reported no
    // continuation. A backup walker reads that as "this table is done"
    // and moves on -- emitting the first unread record and silently
    // skipping every record after it. Durable-data omission with no
    // error anywhere, which is why the constructor refuses it rather
    // than the use sites clamping. Review finding.
    assert_eq!(
        PageLimits::new(0, 1024 * 1024),
        Err(PageLimitsError::ZeroRecords),
        "a zero record ceiling cannot page"
    );
    assert_eq!(
        PageLimits::new(256, 0),
        Err(PageLimitsError::ZeroBytes),
        "nor can a zero byte ceiling"
    );
    assert!(PageLimits::new(1, 1).is_ok(), "one of each is a page");

    // And the smallest legal ceiling really does walk every record
    // rather than stopping after the first -- which is the behaviour the
    // refused value only looked like.
    let mut store = memory();
    for i in 0..5u8 {
        store
            .commit_unread_inbound(&inbound(&format!("{i:032x}"), vec![i]))
            .expect("record");
    }
    let one = PageLimits::new(1, 1024 * 1024).expect("a paging budget");
    let mut seen = 0usize;
    let mut cursor = None;
    for _ in 0..32 {
        let page = store.unread_inbound_page(cursor, one).expect("page");
        seen += page.items.len();
        match page.next {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    assert_eq!(seen, 5, "every record is reached one page at a time");
}

#[test]
fn a_fresh_store_has_exactly_the_allowed_tables() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    drop(store);

    let conn = rusqlite::Connection::open(&path).expect("reopen for inspection");
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'")
        .expect("prepare");
    let mut names: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows");
    names.sort();

    assert_eq!(
        names,
        vec![
            "channel_joins".to_owned(),
            "contact_routes".to_owned(),
            "contacts".to_owned(),
            "conversation_index".to_owned(),
            "kept_inbound".to_owned(),
            "own_cards".to_owned(),
            "pending_adds".to_owned(),
            "pending_outbound".to_owned(),
            "read_pairs".to_owned(),
            "replaces".to_owned(),
            "settings".to_owned(),
            "share_again".to_owned(),
            "unread_inbound".to_owned(),
        ],
        "the three retention tables and the content-free metadata (settings, contacts, \
         their routes, the conversation index, the read pairs, each identity's own card, \
         the pending-add record, the replaces record, the share-again list, each identity's \
         joined channels), nothing more"
    );
}

#[test]
fn a_conversation_index_with_a_column_beyond_its_shape_is_refused() {
    // The v5 index is admitted as content-free metadata (RETENTION.md §5),
    // which holds only while it carries exactly its columns: one more --
    // a preview of the last message -- makes it the history ADR-0044
    // forbids, inside a permitted name. Beside the `messages` refusal.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("first open"),
    );

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch("ALTER TABLE conversation_index ADD COLUMN last_message TEXT")
        .expect("add the history-shaped column");
    drop(conn);

    let err = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect_err("an index carrying message text must not open");
    assert!(
        matches!(&err, StoreError::Migration(d) if d.contains("conversation_index")),
        "unexpected error: {err}"
    );
}

/// A fresh store's database, reopened raw with foreign keys enforced as
/// the store enforces them.
fn raw_store() -> (tempfile::TempDir, std::path::PathBuf, rusqlite::Connection) {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("first open"),
    );
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.pragma_update(None, "foreign_keys", true)
        .expect("foreign keys on");
    (dir, path, conn)
}

#[test]
fn deleting_a_contact_deletes_its_routes() {
    let (_dir, _path, conn) = raw_store();
    conn.execute_batch(
        "INSERT INTO contacts (contact_id, local_endpoint_id, display_name, created_at, updated_at)
             VALUES ('c1', 'l', 'one', 0, 0), ('c2', 'l', 'two', 0, 0);
         INSERT INTO contact_routes (contact_id, local_endpoint_id, peer_id, endpoint_id)
             VALUES ('c1', 'l', 'p', 'human'), ('c1', 'l', 'q', 'human'), ('c2', 'l', 'p', 'h2');
         DELETE FROM contacts WHERE contact_id = 'c1';",
    )
    .expect("writes");
    let routes: Vec<String> = conn
        .prepare("SELECT contact_id FROM contact_routes")
        .expect("prepare")
        .query_map([], |r| r.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows");
    assert_eq!(routes, ["c2"], "c1's routes went with it; c2's stayed");
}

#[test]
fn a_contact_or_conversation_without_an_id_is_refused() {
    // SQLite lets a non-INTEGER primary key hold NULLs unless NOT NULL
    // is declared; each NULL would be a row no key can reach.
    let (_dir, _path, conn) = raw_store();
    for insert in [
        "INSERT INTO contacts (contact_id, local_endpoint_id, display_name, created_at, updated_at)
             VALUES (NULL, 'l', 'x', 0, 0)",
        "INSERT INTO conversation_index (conversation_id, local_endpoint_id, peer_id) VALUES (NULL, 'l', 'p')",
    ] {
        assert!(conn.execute(insert, []).is_err(), "refused: {insert}");
    }
    // The control: the same rows with an id are accepted.
    conn.execute_batch(
        "INSERT INTO contacts (contact_id, local_endpoint_id, display_name, created_at, updated_at)
             VALUES ('c', 'l', 'x', 0, 0);
         INSERT INTO conversation_index (conversation_id, local_endpoint_id, peer_id) VALUES ('v', 'l', 'p');",
    )
    .expect("with ids");
}

#[test]
fn a_route_table_rebuilt_with_other_foreign_key_actions_is_refused() {
    // Same columns, same unique key, the foreign key kept -- only its
    // actions changed: without the cascade a deleted contact leaves its
    // routes; with ON UPDATE SET NULL a contact's routes can be detached.
    for references in [
        "REFERENCES contacts(contact_id, local_endpoint_id)",
        "REFERENCES contacts(contact_id, local_endpoint_id) ON DELETE CASCADE ON UPDATE SET NULL",
    ] {
        let (_dir, path, conn) = raw_store();
        conn.execute_batch(&format!(
            "PRAGMA foreign_keys = OFF;
             DROP TABLE contact_routes;
             CREATE TABLE contact_routes (
                 contact_id         TEXT NOT NULL,
                 local_endpoint_id  TEXT NOT NULL,
                 peer_id            TEXT NOT NULL,
                 endpoint_id        TEXT NOT NULL,
                 device_label       TEXT,
                 verification_note  TEXT,
                 last_seen          INTEGER,
                 identity_key       BLOB,
                 UNIQUE(local_endpoint_id, peer_id, endpoint_id),
                 UNIQUE(contact_id, peer_id),
                 FOREIGN KEY (contact_id, local_endpoint_id) {references}
             );
             CREATE INDEX contact_routes_by_route ON contact_routes (peer_id, endpoint_id);
             CREATE INDEX contact_routes_by_key ON contact_routes (identity_key);"
        ))
        .expect("rebuild with other actions");
        drop(conn);
        let err = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect_err("a route table with other foreign-key actions must not open");
        assert!(
            matches!(&err, StoreError::Migration(d) if d.contains("contact_routes") && d.contains("foreign keys")),
            "{references}: unexpected error: {err}"
        );
    }
}

#[test]
fn a_pending_row_keeps_the_transport_id_it_was_committed_with() {
    // Every retry -- after a restart too -- sends under this id, so the
    // receiver's dedup sees one message (schema v6, HUMAN-CHAT.md).
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    {
        let mut store = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("open");
        store
            .commit_pending_outbound(&outbound(ID_A, b"hello".to_vec()))
            .expect("pending");
    }
    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopen");
    let pending = store.pending_outbound().expect("read");
    assert_eq!(pending.len(), 1);
    assert_eq!(
        pending[0].transport_message_id,
        transport_id(ID_A),
        "the id survives a restart byte for byte"
    );
}

#[test]
fn one_pending_row_is_read_by_its_id_and_is_gone_once_terminal() {
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("open");
    let a = store
        .commit_pending_outbound(&outbound(ID_A, b"one".to_vec()))
        .expect("a");
    let b = store
        .commit_pending_outbound(&outbound(ID_B, b"two".to_vec()))
        .expect("b");
    let row = store.pending_outbound_row(b).expect("read").expect("held");
    assert_eq!(row.row_id, b);
    assert_eq!(row.payload, b"two".to_vec(), "that row, not the first");
    assert_eq!(row.transport_message_id, transport_id(ID_B));
    store
        .transport_terminal(a, TerminalCause::Accepted)
        .expect("terminal");
    assert_eq!(store.pending_outbound_row(a).expect("read"), None);
}

#[test]
fn a_second_row_under_a_used_transport_id_is_refused_and_does_not_degrade() {
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("open");
    store
        .commit_pending_outbound(&outbound(ID_A, b"one".to_vec()))
        .expect("first");
    let reused = NewOutbound {
        app_message_id: AppMessageId::parse(ID_B).expect("canonical"),
        ..outbound(ID_A, b"two".to_vec())
    };
    assert!(
        store.commit_pending_outbound(&reused).is_err(),
        "two rows cannot share a transport id"
    );
    // The control: the same row under its own id commits, and the store
    // stayed healthy -- a constraint is not a medium failure.
    store
        .commit_pending_outbound(&outbound(ID_B, b"two".to_vec()))
        .expect("its own id commits");
}

#[test]
fn a_message_committed_twice_is_refused_as_a_duplicate_and_nothing_else_is() {
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("open");
    store
        .commit_unread_inbound(&inbound(ID_A, b"once".to_vec()))
        .expect("first");
    let twice = store
        .commit_unread_inbound(&inbound(ID_A, b"once".to_vec()))
        .expect_err("the same identity again");
    assert!(twice.is_duplicate(), "{twice}");
    // Not every refusal is a duplicate: a degraded store's is not, and
    // neither is a CHECK violation, a constraint of another kind.
    assert!(!StoreError::Degraded.is_duplicate());
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("open"),
    );
    let conn = rusqlite::Connection::open(&path).expect("raw");
    let check = StoreError::from(
        conn.execute(
            "INSERT INTO pending_outbound
                 (app_message_id, transport_message_id, destination_peer, payload, created_at)
             VALUES (?1, x'00', 'p', x'00', 0)",
            [ID_A],
        )
        .expect_err("a one-byte id fails the CHECK"),
    );
    assert!(!check.is_duplicate(), "{check}");
}

#[test]
fn a_v5_database_gains_transport_ids_keeping_its_rows_and_its_id_high_water() {
    // A v5 pending_outbound has no transport id. Migrating rebuilds the
    // table, so the AUTOINCREMENT high-water mark must be carried: a
    // deleted row's id is never handed to a new row (migration_1's
    // hazard, now through a rebuild).
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let deleted = {
        let mut store = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("open");
        store
            .commit_pending_outbound(&outbound(ID_A, b"kept".to_vec()))
            .expect("first");
        let second = store
            .commit_pending_outbound(&outbound(ID_B, b"terminal".to_vec()))
            .expect("second");
        store
            .transport_terminal(second, TerminalCause::Accepted)
            .expect("terminal, deleted");
        second
    };
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(&format!(
        "{UNDO_V10}{UNDO_V9}CREATE TABLE pending_outbound_v5 (
             row_id                INTEGER PRIMARY KEY AUTOINCREMENT,
             app_message_id        TEXT    NOT NULL UNIQUE,
             destination_peer      TEXT    NOT NULL,
             destination_endpoint  TEXT,
             channel_id            TEXT,
             media_type            TEXT,
             payload               BLOB    NOT NULL,
             created_at            INTEGER NOT NULL,
             last_attempt_at       INTEGER,
             attempts              INTEGER NOT NULL DEFAULT 0
         );
         INSERT INTO pending_outbound_v5
             SELECT row_id, app_message_id, destination_peer, destination_endpoint,
                    channel_id, media_type, payload, created_at, last_attempt_at, attempts
               FROM pending_outbound;
         CREATE TEMP TABLE seq AS SELECT seq FROM sqlite_sequence WHERE name = 'pending_outbound';
         DROP TABLE pending_outbound;
         ALTER TABLE pending_outbound_v5 RENAME TO pending_outbound;
         UPDATE sqlite_sequence SET seq = (SELECT seq FROM temp.seq)
          WHERE name = 'pending_outbound';
         DROP TABLE read_pairs; DROP INDEX unread_inbound_by_received; DROP INDEX kept_inbound_by_received;
         PRAGMA user_version = 5;",
    ))
    .expect("back to v5, its high-water mark intact");
    drop(conn);

    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("a v5 database migrates rather than being refused");
    // The v5 row reached v14, which discards every pending row and counts
    // it (STATE.md §Migrations (e)); the high-water mark outlives both
    // rebuilds.
    assert!(store.pending_outbound().expect("read").is_empty());
    assert_eq!(
        store
            .discarded_at_v14()
            .expect("read")
            .map(|d| d.pending_never_attempted + d.pending_may_have_reached),
        Some(1),
        "the v5 row survived to v14"
    );
    let fresh = store
        .commit_pending_outbound(&outbound(
            "11111111111111111111111111111111",
            b"after".to_vec(),
        ))
        .expect("a new row");
    assert!(
        fresh > deleted,
        "a row deleted before the migration never has its id reused: {fresh:?} after {deleted:?}"
    );
}

#[test]
fn a_transport_id_of_any_length_but_sixteen_is_refused_by_the_column() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("open"),
    );
    let conn = rusqlite::Connection::open(&path).expect("raw");
    let insert = |id: &[u8], app: &str| {
        conn.execute(
            "INSERT INTO pending_outbound
                 (local_endpoint_id, app_message_id, transport_message_id, destination_peer,
                  payload, created_at)
             VALUES ('l', ?1, ?2, 'p', x'00', 0)",
            rusqlite::params![app, id],
        )
    };
    assert!(insert(&[0; 15], ID_A).is_err(), "15 bytes");
    assert!(insert(&[0; 17], ID_A).is_err(), "17 bytes");
    insert(&[0; 16], ID_A).expect("the control: 16 bytes");
}

#[test]
fn a_v4_database_gains_the_three_tables_and_keeps_its_rows() {
    // A v4 database is this build's schema without v5's three tables;
    // opening it migrates in one transaction, adding them and keeping
    // what the retention tables held.
    let dir = common::private_tempdir();
    let state = dir.path().join("state");
    let path = state.join("human.sqlite3");
    {
        let mut store = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("first open");
        store
            .commit_unread_inbound(&inbound(ID_A, b"before v5".to_vec()))
            .expect("a v4-era row");
    }
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(&format!(
        "{UNDO_V10}DROP TABLE own_cards; DROP TABLE contact_routes; DROP TABLE contacts; DROP TABLE conversation_index;
         DROP TABLE read_pairs; DROP INDEX unread_inbound_by_received; DROP INDEX kept_inbound_by_received;
         PRAGMA user_version = 4;"
    ))
    .expect("back to v4");
    drop(conn);

    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("a v4 database migrates rather than being refused");
    let unread = store.unread_inbound().expect("read");
    assert_eq!(unread.len(), 1, "the v4 row survived");
    assert_eq!(unread[0].payload, b"before v5".to_vec());
    drop(store);
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("version");
    assert_eq!(version, SCHEMA_VERSION, "migrated to this build's version");
    for table in ["contacts", "contact_routes", "conversation_index"] {
        let present: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |r| r.get(0),
            )
            .expect("query");
        assert_eq!(present, 1, "{table} was created");
    }
}

#[test]
fn opening_a_database_with_a_history_table_is_refused() {
    // The failure this guards against is a plausible-sounding addition,
    // so it is caught at open rather than left to review.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("first open"),
    );

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch("CREATE TABLE messages (row_id INTEGER PRIMARY KEY, body BLOB)")
        .expect("create the forbidden table");
    drop(conn);

    let err = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect_err("a store containing a general archive must not open");
    assert!(
        matches!(&err, StoreError::Migration(d) if d.contains("messages")),
        "unexpected error: {err}"
    );
}

#[test]
fn a_newer_schema_is_refused_rather_than_downgraded() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("first open"),
    );

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.pragma_update(None, "user_version", 99_i64)
        .expect("bump the version");
    drop(conn);

    let err = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect_err("running old migrations over a newer schema destroys data");
    assert!(
        matches!(&err, StoreError::Migration(d) if d.contains("refusing to downgrade")),
        "unexpected error: {err}"
    );
}

#[test]
fn reopening_is_idempotent() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    for _ in 0..3 {
        drop(
            HumanStore::open(
                &path,
                &interweave_test_support::endpoint_keys::endpoint_id("human"),
                StoreOptions::default(),
            )
            .expect("reopen"),
        );
    }
}

#[test]
fn app_message_id_takes_only_the_humanchatv2_grammar() {
    assert!(AppMessageId::parse(ID_A).is_ok());
    for bad in [
        "",
        "0123456789ABCDEF0123456789ABCDEF",  // upper case
        "0123456789abcdef0123456789abcde",   // 31
        "0123456789abcdef0123456789abcdef0", // 33
        "0123456789abcdef0123456789abcdeg",  // non-hex
    ] {
        assert!(
            AppMessageId::parse(bad).is_err(),
            "{bad:?} must be refused before it reaches a UNIQUE column"
        );
    }
}

#[test]
fn a_payload_transport_could_not_carry_is_not_a_pending_row() {
    // The store holds the exact wire bytes so a retry resends them
    // unchanged; anything over the transport ceiling never was a message.
    let mut store = memory();
    let max = interweave_transport_api::MAX_PAYLOAD_BYTES;
    assert!(
        store
            .commit_pending_outbound(&outbound(ID_A, vec![0; max]))
            .is_ok()
    );
    let err = store
        .commit_pending_outbound(&outbound(ID_B, vec![0; max + 1]))
        .expect_err("over the ceiling");
    assert!(
        matches!(err, StoreError::PayloadTooLarge { got, max: m } if got == max + 1 && m == max),
        "unexpected error: {err}"
    );
}

/// A store exactly at its quota, whose open writes nothing, opens healthy:
/// only one over it is degraded (#498 review F4). Mutation: degraded at
/// the quota too.
#[test]
fn a_store_exactly_at_its_quota_opens_healthy() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );
    let conn = rusqlite::Connection::open(&path).expect("raw");
    conn.execute_batch("VACUUM;").expect("compacted");
    let size: u32 = conn
        .pragma_query_value(None, "page_count", |row| row.get(0))
        .expect("page_count");
    drop(conn);
    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions {
            max_pages: Some(size),
        },
    )
    .expect("opens at its quota");
    assert_eq!(store.health(), StorageHealth::Healthy);
}

/// A zero quota is refused before the open writes anything: a store that
/// needs its conversation index backfilled is left as it was, its index
/// empty and its version unset (#498 review F5). Mutation: the refusal
/// only after the open's writes, where the ignored ceiling still refuses.
#[test]
fn a_zero_quota_is_refused_before_the_open_writes_anything() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    store
        .commit_unread_inbound(&inbound_via("e0", ID_A, vec![1]))
        .expect("committed");
    drop(store);
    let conn = rusqlite::Connection::open(&path).expect("a second connection");
    conn.execute_batch(
        "DELETE FROM conversation_index;
         DELETE FROM settings WHERE key = 'conversation_index_version';",
    )
    .expect("back before the index");
    drop(conn);

    let zero = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions { max_pages: Some(0) },
    );
    assert!(
        matches!(zero, Err(StoreError::QuotaNotApplied { requested: 0, .. })),
        "{zero:?}"
    );
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    let indexed: i64 = conn
        .query_row("SELECT COUNT(*) FROM conversation_index", [], |r| r.get(0))
        .expect("count");
    let version: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'conversation_index_version'",
            [],
            |r| r.get(0),
        )
        .ok();
    assert_eq!((indexed, version), (0, None), "nothing written");
}

/// The open's own writes run above the quota (STATE.md, Store health,
/// #492's review F3): a store an earlier build wrote, vacuumed to its
/// quota, still needs the conversation index backfilled, and that write
/// once failed the open. It now opens, degraded since it is over the quota
/// once the writes are done, its rows readable and its conversations
/// indexed. Mutation: the quota applied before the open's writes.
#[test]
fn an_open_that_must_write_runs_above_its_quota_and_opens_degraded() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    for n in 0..60_u32 {
        store
            .commit_unread_inbound(&inbound_via(
                &format!("e{n}"),
                &format!("{n:032x}"),
                vec![1],
            ))
            .expect("committed");
    }
    drop(store);
    // As an earlier build left it: rows and no index, compacted to its size.
    let conn = rusqlite::Connection::open(&path).expect("a second connection");
    conn.execute_batch(
        "DELETE FROM conversation_index;
         DELETE FROM settings WHERE key = 'conversation_index_version';
         VACUUM;",
    )
    .expect("back before the index");
    let size: u32 = conn
        .pragma_query_value(None, "page_count", |row| row.get(0))
        .expect("page_count");
    drop(conn);

    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions {
            max_pages: Some(size),
        },
    )
    .expect("an open that must write is not refused by the quota");
    assert_eq!(
        store.health(),
        StorageHealth::Degraded,
        "over it once written"
    );
    assert_eq!(store.unread_inbound().expect("readable").len(), 60);
    assert_eq!(store.remote_endpoints(&peer()).expect("indexed"), 60);
}

/// Review R5 on fa3eab8: `max_page_count` ATTEMPTS the change and
/// answers with the ceiling it set, so a successful pragma was taken as
/// the quota while SQLite enforced another. A ceiling it IGNORES -- zero,
/// which would leave no quota -- is refused at open. A ceiling below the
/// database's size is raised to that size -- looser than asked -- and
/// refusing it would leave no way back under it (#117's blind review F6):
/// that store opens degraded, its content readable, and stays degraded
/// until its content fits the quota asked for (its re-review, F2). THE
/// CONTROL is a ceiling above the database's size, which opens healthy.
#[test]
fn a_quota_sqlite_would_not_enforce_is_refused_and_a_tighter_one_opens_degraded() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");

    let zero = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions { max_pages: Some(0) },
    );
    assert!(
        matches!(zero, Err(StoreError::QuotaNotApplied { requested: 0, .. })),
        "a zero quota is refused, not silently no quota: {zero:?}"
    );

    let pages = |path: &std::path::Path| {
        rusqlite::Connection::open(path)
            .expect("reopen")
            .pragma_query_value(None, "page_count", |row| row.get::<_, u32>(0))
            .expect("page_count")
    };
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );
    let empty = pages(&path);
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    let big = vec![0_u8; interweave_transport_api::MAX_PAYLOAD_BYTES];
    for n in 1..=2 {
        store
            .commit_unread_inbound(&inbound(&format!("{n:032x}"), big.clone()))
            .expect("committed");
    }
    drop(store);
    let quota = empty + 2;
    assert!(
        pages(&path) > quota,
        "the database is above the quota about to be asked for"
    );

    let mut tight = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions {
            max_pages: Some(quota),
        },
    )
    .expect("a ceiling below the database's size still opens");
    assert_eq!(
        tight.health(),
        StorageHealth::Degraded,
        "and says nothing new fits"
    );
    let unread = tight.unread_inbound().expect("readable");
    assert_eq!(unread.len(), 2, "its unread content can still be read");

    // ONE ROW RELEASED: its pages are free, so under the looser ceiling
    // the probe fits -- and an earlier version then reported Healthy
    // (#117's blind re-review, F2). The other row keeps the content above
    // the quota asked for, so the store stays degraded.
    tight.mark_read(unread[0].row_id, 1).expect("released");
    assert_eq!(
        tight
            .recheck_health()
            .expect("the probe fits in the freed pages"),
        StorageHealth::Degraded,
        "a successful probe is not health while the quota asked for is not in force"
    );
    // BOTH RELEASED: the file is compacted and the quota asked for is the
    // one in force.
    tight.mark_read(unread[1].row_id, 2).expect("released");
    assert_eq!(
        tight.recheck_health().expect("probed"),
        StorageHealth::Healthy
    );
    drop(tight);
    let ceiling = rusqlite::Connection::open(&path)
        .expect("reopen")
        .pragma_query_value(None, "page_count", |row| row.get::<_, u32>(0))
        .expect("page_count");
    assert!(
        ceiling <= quota,
        "compacted under the quota: {ceiling} pages"
    );

    let size = pages(&path);
    let fits = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions {
            max_pages: Some(size + 64),
        },
    )
    .expect("a ceiling above the database's size is applied");
    assert_eq!(fits.health(), StorageHealth::Healthy);
}

#[test]
fn a_full_medium_degrades_the_store_and_refuses_new_unread() {
    // A real SQLITE_FULL from a real page quota, not an injected fake:
    // the degradation path must be the one production takes.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions {
            max_pages: Some(96),
        },
    )
    .expect("opens");
    assert_eq!(store.health(), StorageHealth::Healthy);

    let big = vec![0_u8; interweave_transport_api::MAX_PAYLOAD_BYTES];
    let mut committed = 0_u32;
    let mut hit_full = false;
    for i in 0..8_u32 {
        let id = format!("{i:032x}");
        if store
            .commit_unread_inbound(&inbound(&id, big.clone()))
            .is_err()
        {
            hit_full = true;
            break;
        }
        committed += 1;
    }
    assert!(hit_full, "the page ceiling must be reached by 8 × 48 KiB");
    // Without this the test passes when the ceiling is so low that NOTHING
    // fits, which exercises a store that was never usable rather than one
    // that filled up.
    assert!(
        committed > 0,
        "the ceiling must admit at least one message first"
    );
    assert_eq!(
        store.health(),
        StorageHealth::Degraded,
        "a full medium must degrade the store"
    );

    // And the degraded store must REFUSE, not try and fail: the caller
    // has to release the human endpoint rather than keep accepting.
    let err = store
        .commit_unread_inbound(&inbound(ID_A, vec![1, 2, 3]))
        .expect_err("a degraded store cannot accept new unread content");
    assert!(matches!(err, StoreError::Degraded), "unexpected: {err}");

    assert!(
        store
            .health()
            .degraded_response()
            .is_some_and(|r| r.release_human_endpoint && r.suspend_broadcast_joins),
        "the required reaction is to stop presenting as a durable receiver"
    );
}

#[test]
fn a_duplicate_app_message_id_does_not_degrade_the_store() {
    // A constraint violation is an application bug; the medium is fine.
    // Degrading here would take the client offline over a duplicate id.
    let mut store = memory();
    store
        .commit_unread_inbound(&inbound(ID_A, vec![1]))
        .expect("first commit");
    assert!(
        store
            .commit_unread_inbound(&inbound(ID_A, vec![1]))
            .is_err()
    );
    assert_eq!(
        store.health(),
        StorageHealth::Healthy,
        "a duplicate id says nothing about the storage medium"
    );
    store
        .commit_unread_inbound(&inbound(ID_B, vec![2]))
        .expect("the store still works");
}

#[test]
fn backup_eligible_content_excludes_pending_outbound() {
    // Excluded so a restored or second device cannot become an implicit
    // delayed-send or replay source (RETENTION.md §6).
    let mut store = memory();
    store
        .commit_pending_outbound(&outbound(ID_A, b"outbound".to_vec()))
        .expect("pending");
    store
        .commit_unread_inbound(&inbound(ID_B, b"inbound".to_vec()))
        .expect("unread");

    let backup = store.backup_eligible_content().expect("backup set");
    assert_eq!(backup.len(), 1);
    assert_eq!(backup[0].payload, b"inbound".to_vec());
}

#[test]
fn recheck_health_clears_degradation_when_the_medium_recovers() {
    // THIS TEST USED TO DEGRADE NOTHING. It opened a fresh in-memory
    // store, which is Healthy already, and asserted it was Healthy —
    // proving that a healthy store stays healthy, while its name claims
    // it proves recovery. Deleting the assignment in `recheck_health`
    // outright would have passed it.
    //
    // So the store is really filled, really degraded, and really drained
    // before the probe is asked anything.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions {
            max_pages: Some(96),
        },
    )
    .expect("opens");

    let big = vec![0_u8; interweave_transport_api::MAX_PAYLOAD_BYTES];
    let mut rows = Vec::new();
    for i in 0..8_u32 {
        let id = format!("{i:032x}");
        match store.commit_unread_inbound(&inbound(&id, big.clone())) {
            Ok(row) => rows.push(row),
            Err(_) => break,
        }
    }
    assert_eq!(
        store.health(),
        StorageHealth::Degraded,
        "the medium must actually be full before recovery means anything"
    );
    assert!(!rows.is_empty(), "at least one message fit");

    // A FAILED INSERT LEAVES NO ROW. The statement that hit the quota
    // must not have half-written one: the table holds exactly what was
    // acknowledged, or a caller told "not stored" would find it stored.
    assert_eq!(
        store.unread_inbound().expect("read").len(),
        rows.len(),
        "the refused commit must have left nothing behind"
    );

    // The receiver reads its backlog, which is what frees the pages.
    // `mark_read` is deliberately not gated on degradation — a store that
    // could not be drained could never recover.
    for row in rows {
        store
            .mark_read(row, 1_000)
            .expect("reading is still possible");
    }

    assert_eq!(
        store.recheck_health().expect("probe"),
        StorageHealth::Healthy,
        "a drained medium must clear the degradation"
    );

    // And the store is usable again, not merely relabelled.
    store
        .commit_unread_inbound(&inbound(ID_A, b"after recovery".to_vec()))
        .expect("a recovered store accepts content again");
}

#[test]
fn a_terminal_outbound_row_is_gone_and_a_second_terminal_event_is_harmless() {
    let mut store = memory();
    let row = store
        .commit_pending_outbound(&outbound(ID_A, b"hello".to_vec()))
        .expect("pending");
    assert_eq!(store.pending_outbound().expect("read").len(), 1);

    store
        .transport_terminal(row, TerminalCause::Accepted)
        .expect("terminal");
    assert!(store.pending_outbound().expect("read").is_empty());

    // A retry that reaches terminal twice must not error: the required
    // end state already holds.
    store
        .transport_terminal(row, TerminalCause::Cancelled)
        .expect("idempotent");
}

#[test]
fn a_stale_row_id_cannot_delete_a_later_message() {
    // SQLite reuses a rowid after the highest row is deleted. Since
    // `transport_terminal` is deliberately idempotent — a retry reaching
    // terminal twice must not error — a late duplicate event for a
    // finished message would otherwise delete whatever message inherited
    // its id. That is silent loss of something the user just composed.
    let mut store = memory();
    let first = store
        .commit_pending_outbound(&outbound(ID_A, b"finished".to_vec()))
        .expect("first");
    store
        .transport_terminal(first, TerminalCause::Accepted)
        .expect("terminal");

    let second = store
        .commit_pending_outbound(&outbound(ID_B, b"just composed".to_vec()))
        .expect("second");
    assert_ne!(
        first.get(),
        second.get(),
        "a row id must never be handed out twice"
    );

    // The late duplicate event for the FIRST message.
    store
        .transport_terminal(first, TerminalCause::Accepted)
        .expect("idempotent");

    let pending = store.pending_outbound().expect("read");
    assert_eq!(pending.len(), 1, "the new message must still be pending");
    assert_eq!(pending[0].payload, b"just composed".to_vec());
}

#[test]
fn a_stale_row_id_cannot_read_a_later_message() {
    // Same hazard on the inbound side, where the consequence is worse: a
    // reused id would hand the caller someone else's message body and
    // delete the durable copy of a message the user never saw.
    let mut store = memory();
    let first = store
        .commit_unread_inbound(&inbound(ID_A, b"already read".to_vec()))
        .expect("first");
    store.mark_read(first, 1_000).expect("read");

    let second = store
        .commit_unread_inbound(&inbound(ID_B, b"never seen".to_vec()))
        .expect("second");
    assert_ne!(first.get(), second.get());

    assert!(
        store.mark_read(first, 2_000).is_err(),
        "a stale row id must not read the message that inherited it"
    );
    assert_eq!(
        store.unread_inbound().expect("read").len(),
        1,
        "the unread message must survive"
    );
}

#[test]
fn keeping_an_already_kept_message_is_not_an_error() {
    // The state machine says keeping a kept message is fine, and a UI can
    // produce a second Keep from one double-click. A store stricter than
    // the contract it implements would surface that as a storage failure.
    let mut store = memory();
    let row = store
        .commit_unread_inbound(&inbound(ID_A, b"body".to_vec()))
        .expect("commit");
    let held = store.mark_read(row, 1_000).expect("read");

    let first = store.keep(&held, 2_000).expect("keep");

    // Something else lands in between. Without this the second keep would
    // pass while returning the wrong id, because last_insert_rowid() is
    // not updated by an upsert that takes the UPDATE path.
    let other = store
        .commit_unread_inbound(&inbound(ID_B, b"other".to_vec()))
        .expect("other");
    let other_held = store.mark_read(other, 2_500).expect("read other");
    let other_kept = store.keep(&other_held, 2_600).expect("keep other");

    let second = store.keep(&held, 3_000).expect("keep again");
    assert_eq!(first, second, "the same message, not a second copy");
    assert_ne!(second, other_kept, "and not some other message's row");

    let kept = store.kept_inbound().expect("read");
    assert_eq!(kept.len(), 2);
    let mine = kept
        .iter()
        .find(|r| r.app_message_id.as_str() == ID_A)
        .expect("still there");
    assert_eq!(mine.kept_at, Some(3_000));
    assert_eq!(store.health(), StorageHealth::Healthy);
}

#[test]
fn two_peers_may_use_the_same_application_id() {
    // `app_message_id` is HumanChatV2's APPLICATION identity, chosen by
    // the sender. Globally unique inbound rows made one peer's choice
    // collide with another's, so the second arrival could not be stored
    // at all — two unrelated people picking the same 128 bits is a
    // birthday problem, but one peer echoing an id it saw is not.
    let mut store = memory();
    let a = store
        .commit_unread_inbound(&inbound_from(peer(), ID_A, b"from a".to_vec()))
        .expect("first peer");
    let b = store
        .commit_unread_inbound(&inbound_from(other_peer(), ID_A, b"from b".to_vec()))
        .expect("a different peer may reuse the id");
    assert_ne!(a, b, "they are different messages");

    let unread = store.unread_inbound().expect("read");
    assert_eq!(unread.len(), 2, "both are held");
}

#[test]
fn one_peer_reusing_its_own_id_for_new_content_is_a_conflict() {
    // The keep upsert conflicts on remote-controlled data. Refreshing
    // the older row's timestamps and leaving its body in place would
    // report success for a message that never reached durable kept
    // state — the newer content simply disappears.
    let mut store = memory();

    let first = store
        .commit_unread_inbound(&inbound(ID_A, b"original".to_vec()))
        .expect("commit");
    let held = store.mark_read(first, 1_000).expect("read");
    store.keep(&held, 2_000).expect("keep");
    // The read recorded a read pair, which refuses a later copy outright
    // (STATE.md `read_pairs`); once enough other reads evict it, a copy
    // is admitted again, and the keep check below is what stands.
    evict_read_pairs(&mut store);

    // A second message from the same peer, reusing the id, with a
    // different body. Committing it unread is fine — the first row left
    // that table when it was kept — and the collision surfaces where the
    // two would actually alias.
    let second = store
        .commit_unread_inbound(&inbound(ID_A, b"replacement".to_vec()))
        .expect("a new arrival is admitted");
    let second_held = store.mark_read(second, 3_000).expect("read");

    match store.keep(&second_held, 4_000) {
        Err(StoreError::IdentityConflict {
            app_message_id,
            source_peer,
        }) => {
            assert_eq!(app_message_id, ID_A);
            assert_eq!(source_peer, PEER);
        }
        other => panic!("expected an identity conflict, got {other:?}"),
    }

    // And the original body is intact — not silently replaced, and not
    // silently left while the caller was told the keep succeeded.
    let kept = store.kept_inbound().expect("read");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].payload, b"original".to_vec());
    assert_eq!(store.health(), StorageHealth::Healthy);
}

#[test]
fn debug_output_never_carries_a_message_body() {
    // RETENTION.md section 8: logs, analytics, and crash reports must not
    // become shadow message archives. A derived Debug puts the body into
    // whatever printed it — a panic message, a tracing span — where the
    // retention state machine has no reach, so a message deleted at read
    // would still be sitting in a log.
    const SECRET: &[u8] = b"the-quick-brown-fox-jumped";

    let mut store = memory();
    let out = outbound(ID_A, SECRET.to_vec());
    let inb = inbound(ID_B, SECRET.to_vec());

    let out_row = store.commit_pending_outbound(&out).expect("pending");
    let in_row = store.commit_unread_inbound(&inb).expect("unread");
    let pending = store.pending_outbound().expect("read");
    let unread = store.unread_inbound().expect("read");
    let held = store.mark_read(in_row, 1_000).expect("read");

    let printed = [
        format!("{out:?}"),
        format!("{inb:?}"),
        format!("{pending:?}"),
        format!("{unread:?}"),
        format!("{held:?}"),
    ];
    let secret = String::from_utf8_lossy(SECRET).into_owned();
    for text in &printed {
        assert!(
            !text.contains(&secret),
            "a message body reached Debug output: {text}"
        );
        assert!(
            text.contains("redacted"),
            "the redaction must be visible, not silent: {text}"
        );
    }
    // What a debugger actually wants still survives.
    assert!(printed[2].contains(ID_A));
    assert!(printed[4].contains(ID_B));
    assert_eq!(out_row.get(), pending[0].row_id.get());
}

#[test]
fn the_files_holding_message_content_are_owner_only() {
    // The store's documentation promised owner-only and checked nothing.
    // SQLite creates the database — and later the WAL and SHM — with the
    // process umask, which is 0644 on a default system: message content
    // readable by every local account.
    use std::os::unix::fs::PermissionsExt as _;

    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");

    // Force the WAL and SHM into existence.
    store
        .commit_unread_inbound(&inbound(ID_A, b"body".to_vec()))
        .expect("commit");

    for suffix in ["", "-wal", "-shm"] {
        let mut companion = path.as_os_str().to_owned();
        companion.push(suffix);
        let companion = std::path::PathBuf::from(companion);
        if !companion.exists() {
            continue;
        }
        let mode = std::fs::metadata(&companion)
            .expect("stat")
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o077,
            0,
            "{} is mode {:04o}",
            companion.display(),
            mode & 0o777
        );
    }

    let mode = std::fs::metadata(path.parent().expect("parent"))
        .expect("stat")
        .permissions()
        .mode();
    assert_eq!(mode & 0o077, 0, "the state directory is mode {mode:04o}");
}

#[test]
fn an_already_open_state_directory_is_refused_rather_than_tightened() {
    // Created owner-only says nothing about one that was already there —
    // restored, copied, or made by an older build. Refused rather than
    // narrowed, for the reason the identity key is: content that has been
    // broadly readable should be treated as exposed, and quietly fixing
    // the mode would hide that it ever was.
    use std::os::unix::fs::PermissionsExt as _;

    let dir = common::private_tempdir();
    let state = dir.path().join("state");
    std::fs::create_dir_all(&state).expect("mkdir");
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    match HumanStore::open(
        &state.join("human.sqlite3"),
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    ) {
        Err(StoreError::DirectoryNotPrivate { path, detail }) => {
            assert_eq!(path, state);
            assert!(detail.contains("0755"), "the mode is named: {detail}");
        }
        other => panic!("expected a directory refusal, got {other:?}"),
    }
    let mode = std::fs::metadata(&state)
        .expect("stat")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o755, "refused, not tightened");
}

/// A directory under `/tmp` (sticky and root's, so the ancestor rule
/// passes up to it) that others can write and that is not sticky -- the
/// ancestor the rule exists to refuse.
#[cfg(target_os = "linux")]
fn shared_ancestor() -> (tempfile::TempDir, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = common::private_tempdir_in("/tmp");
    let shared = dir.path().join("shared");
    std::fs::create_dir(&shared).expect("mkdir");
    std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o777))
        .expect("writable by others on purpose");
    (dir, shared)
}

#[cfg(target_os = "linux")]
#[test]
fn a_private_state_directory_under_an_ancestor_others_can_write_is_refused_naming_it() {
    // ADR-0028 A 2026-10-08: a sound 0700 directory under an ancestor
    // another account can write is one that account can rename away and
    // replace, so the mode alone promised nothing.
    use std::os::unix::fs::PermissionsExt as _;
    let (_dir, shared) = shared_ancestor();
    let state = shared.join("state");
    std::fs::create_dir(&state).expect("mkdir");
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700)).expect("chmod");

    match HumanStore::open(
        &state.join("human.sqlite3"),
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    ) {
        Err(StoreError::DirectoryNotPrivate { path, detail }) => {
            assert_eq!(path, shared, "the failing ancestor is named: {detail}");
            assert!(detail.contains("0777"), "its mode is named: {detail}");
        }
        other => panic!("expected the ancestor refused, got {other:?}"),
    }
    assert!(
        !state.join("human.sqlite3").exists(),
        "no database was created under the refused ancestor"
    );
}

#[cfg(unix)]
#[test]
fn a_path_naming_no_file_is_refused_before_any_directory_is_made() {
    // `state/new/..` names no file; its parent `state/new` must not be
    // created on the way to that refusal.
    let dir = common::private_tempdir();
    let new = dir.path().join("new");
    match HumanStore::open(
        &new.join(".."),
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    ) {
        Err(StoreError::NotAFile { .. }) => {}
        other => panic!("expected the path refused as naming no file, got {other:?}"),
    }
    assert!(
        !new.exists(),
        "nothing was created for a path naming no file"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_path_through_a_missing_directory_and_back_opens_as_before() {
    // `x/new/../state` under an ancestor of ours that is sound but not
    // owner-only: `x/new/..` is `x`, which this process does not make and
    // must not judge as its private directory.
    use std::os::unix::fs::PermissionsExt as _;
    let dir = common::private_tempdir_in("/tmp");
    let x = dir.path().join("x");
    std::fs::create_dir(&x).expect("mkdir");
    std::fs::set_permissions(&x, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    let path = x.join("new").join("..").join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );
    let state = x.join("state");
    assert!(
        state.join("human.sqlite3").is_file(),
        "the store is at x/state"
    );
    let mode = std::fs::metadata(&state)
        .expect("stat")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700, "made owner-only");

    // And back down into a directory that IS there, sound but not
    // owner-only: `x/other/../wide` is `x/wide`, an ancestor, not ours to
    // judge as private.
    let wide = x.join("wide");
    std::fs::create_dir(&wide).expect("mkdir");
    std::fs::set_permissions(&wide, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let path = x
        .join("other")
        .join("..")
        .join("wide")
        .join("b")
        .join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );
    assert!(
        wide.join("b").join("human.sqlite3").is_file(),
        "the store is at x/wide/b"
    );
    assert!(
        !x.join("other").exists(),
        "nothing made for a name the path backs out of"
    );
}

#[cfg(unix)]
#[test]
fn a_state_directory_that_is_not_a_directory_is_refused_by_name() {
    // A file, or a dangling link, where the state directory belongs is
    // refused naming it and what it is -- a permanent problem a person
    // fixes, not an I/O failure worth retrying.
    let dir = common::private_tempdir();
    let file = dir.path().join("file");
    std::fs::write(&file, b"").expect("a file");
    let dangling = dir.path().join("dangling");
    std::os::unix::fs::symlink(dir.path().join("nowhere"), &dangling).expect("link");

    for state in [&file, &dangling] {
        match HumanStore::open(
            &state.join("human.sqlite3"),
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        ) {
            Err(StoreError::DirectoryNotPrivate { path, .. }) => assert_eq!(&path, state),
            other => panic!(
                "{}: expected a named refusal, got {other:?}",
                state.display()
            ),
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_refused_state_directory_creates_nothing() {
    // Judged before anything is created: a missing state directory under
    // an ancestor that breaks the rule is not made, so the refusal leaves
    // the tree as it found it.
    let (_dir, shared) = shared_ancestor();
    let state = shared.join("state").join("human");

    match HumanStore::open(
        &state.join("human.sqlite3"),
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    ) {
        Err(StoreError::DirectoryNotPrivate { path, .. }) => assert_eq!(path, shared),
        other => panic!("expected the ancestor refused, got {other:?}"),
    }
    assert!(
        !shared.join("state").exists(),
        "nothing was created beneath the refused ancestor"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_link_above_the_state_directory_is_judged_by_where_it_sits() {
    // A link on the configured path is followed only when it sits where
    // no other account can repoint it; the store then lives under the
    // link's target, which is what was judged. The state directory
    // ITSELF as a link is refused outright (the first case).
    use std::os::unix::fs::PermissionsExt as _;
    let dir = common::private_tempdir_in("/tmp");
    let real = dir.path().join("real");
    std::fs::create_dir_all(real.join("state")).expect("mkdir");
    for d in [&real, &real.join("state")] {
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)).expect("chmod");
    }
    let open = |state: &std::path::Path| {
        HumanStore::open(
            &state.join("human.sqlite3"),
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
    };

    let sound = dir.path().join("sound");
    std::fs::create_dir(&sound).expect("mkdir");
    std::fs::set_permissions(&sound, std::fs::Permissions::from_mode(0o755))
        .expect("sound: no group or other write, whatever the umask");
    std::os::unix::fs::symlink(real.join("state"), sound.join("state")).expect("link");
    assert!(
        matches!(open(&sound.join("state")), Err(StoreError::DirectoryNotPrivate { ref detail, .. }) if detail.contains("symbolic link")),
        "the state directory itself as a link is refused"
    );

    std::os::unix::fs::symlink(&real, sound.join("profile")).expect("link");
    drop(
        open(&sound.join("profile").join("state"))
            .expect("a link only root or this uid can change is followed"),
    );
    assert!(
        real.join("state").join("human.sqlite3").is_file(),
        "the store is under the target"
    );

    let (_shared_dir, shared) = shared_ancestor();
    std::os::unix::fs::symlink(&real, shared.join("profile")).expect("link");
    match open(&shared.join("profile").join("state")) {
        Err(StoreError::DirectoryNotPrivate { path, .. }) => assert_eq!(path, shared),
        other => panic!("a link in a directory others can write is refused, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn a_companion_that_is_a_link_is_refused_not_followed() {
    // A companion left as a link to an owner-only file elsewhere is
    // judged as what is at the path, never as its target, and the target
    // is not touched. Without the store's judgement SQLite refuses a
    // linked `-wal` or `-shm` as `CannotOpen`, which reads as a failure
    // worth retrying, and opens over a linked `-journal`; the refusal must
    // say what is wrong.
    use std::os::unix::fs::PermissionsExt as _;
    for suffix in ["-wal", "-shm", "-journal"] {
        let dir = common::private_tempdir();
        let path = dir.path().join("state").join("human.sqlite3");
        drop(
            HumanStore::open(
                &path,
                &interweave_test_support::endpoint_keys::endpoint_id("human"),
                StoreOptions::default(),
            )
            .expect("a fresh store"),
        );

        let elsewhere = dir.path().join("elsewhere");
        std::fs::write(&elsewhere, b"").expect("target");
        std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o600))
            .expect("owner-only, so only the link itself is wrong");
        let mut companion = path.as_os_str().to_owned();
        companion.push(suffix);
        let companion = std::path::PathBuf::from(companion);
        let _ = std::fs::remove_file(&companion);
        std::os::unix::fs::symlink(&elsewhere, &companion).expect("link");

        match HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        ) {
            Err(StoreError::NotAFile { what }) => {
                assert!(what.contains("not a regular file"), "{suffix}: {what}");
            }
            other => panic!("{suffix}: expected the link refused, got {other:?}"),
        }
        assert_eq!(
            std::fs::read(&elsewhere).expect("target"),
            b"",
            "{suffix}: the link's target is untouched"
        );
    }
}

#[test]
fn a_too_open_write_ahead_log_is_refused_and_left_as_it_was() {
    // The same rule for a companion: a WAL that was broadly readable
    // (restored, copied, an older build's umask) is refused, and the
    // refusal must not touch it. An open that READ the database before
    // checking ran WAL recovery, and the refused connection -- the last
    // one -- checkpointed and deleted the WAL as it closed: refused once,
    // the evidence gone, and the next open healthy (#214's re-review).
    use std::os::unix::fs::PermissionsExt as _;

    const CHILD: &str = "INTERWEAVE_TOO_OPEN_WAL_DB";
    if let Some(path) = std::env::var_os(CHILD) {
        // The child: commit, then end the process with no close, so the
        // WAL keeps its frames and no connection to it survives.
        let mut store = HumanStore::open(
            std::path::Path::new(&path),
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens");
        store
            .commit_unread_inbound(&inbound(ID_A, b"body".to_vec()))
            .expect("commit");
        std::process::exit(0);
    }

    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let status = std::process::Command::new(std::env::current_exe().expect("this test binary"))
        .args([
            "--exact",
            "a_too_open_write_ahead_log_is_refused_and_left_as_it_was",
        ])
        .env(CHILD, &path)
        .status()
        .expect("the child runs");
    assert!(status.success(), "the child failed: {status}");
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    let wal = std::path::PathBuf::from(wal);
    assert!(wal.exists(), "the setup: the dead process left its WAL");
    std::fs::set_permissions(&wal, std::fs::Permissions::from_mode(0o644)).expect("chmod");

    for attempt in 1..=2 {
        match HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        ) {
            Err(StoreError::PermissionsTooOpen { mode, .. }) => assert_eq!(mode, 0o644),
            other => panic!("open {attempt}: expected a permissions refusal, got {other:?}"),
        }
        let mode = std::fs::metadata(&wal)
            .unwrap_or_else(|e| panic!("open {attempt} removed the refused WAL: {e}"))
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o777,
            0o644,
            "open {attempt} changed the refused WAL"
        );
    }
}

#[test]
fn a_new_column_inside_a_permitted_table_is_a_retention_violation() {
    // The name allowlist catches the clumsy version and misses the one
    // that fits inside a permitted name:
    //
    //     ALTER TABLE unread_inbound ADD COLUMN archive_payload BLOB;
    //
    // is a second durable content surface, in the table whose whole
    // contract is that its body disappears when the message is read.
    // Under ADR-0044 an unknown column is not forward compatibility --
    // it is somewhere a body can be kept.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch("ALTER TABLE unread_inbound ADD COLUMN archive_payload BLOB")
        .expect("the DDL itself is legal SQLite");
    drop(conn);

    let refused = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(refused, Err(StoreError::Migration(_))),
        "an added column must be refused, got {refused:?}"
    );

    // Dropping it restores the shape, so the refusal was about the
    // column and not about the database having been reopened.
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch("ALTER TABLE unread_inbound DROP COLUMN archive_payload")
        .expect("drop");
    drop(conn);
    HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens once it is gone");
}

#[test]
fn the_unique_key_and_the_autoincrement_are_part_of_the_verified_shape() {
    // Both are invisible to a `SELECT type, name FROM sqlite_master`
    // check and both are load-bearing. The peer- AND endpoint-scoped
    // UNIQUE is what stops one peer colliding with another's message id
    // (migration 2) and one peer's two endpoints colliding with each
    // other (migration 3);
    // AUTOINCREMENT is what stops a deleted row's id being handed to
    // the next insert, which in a store that deletes constantly means
    // handing a caller someone else's body.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );

    // Rebuild `unread_inbound` with every column identical, the UNIQUE
    // widened back to the id alone, and AUTOINCREMENT dropped. A
    // column-only check would pass this.
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(
        "
        PRAGMA writable_schema = OFF;
        ALTER TABLE unread_inbound RENAME TO unread_inbound_old;
        CREATE TABLE unread_inbound (
            row_id          INTEGER PRIMARY KEY,
            app_message_id  TEXT    NOT NULL UNIQUE,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL
        );
        DROP TABLE unread_inbound_old;
        ",
    )
    .expect("the rebuild is legal SQLite");
    drop(conn);

    let refused = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(refused, Err(StoreError::Migration(_))),
        "a widened unique key with no autoincrement must be refused, got {refused:?}"
    );
}

#[test]
fn an_unexpected_content_table_is_refused_even_with_an_innocent_name() {
    // The forbidden-name list can only catch what it names, while the
    // module claims REQUIRED_TABLES is every table the store may hold. A table
    // called `chat_archive` passed while being exactly the archive
    // ADR-0044 forbids.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );

    for ddl in [
        "CREATE TABLE chat_archive (row_id INTEGER PRIMARY KEY, payload BLOB)",
        "CREATE VIEW everything AS SELECT * FROM kept_inbound",
        "CREATE TRIGGER copy_it AFTER INSERT ON kept_inbound BEGIN SELECT 1; END",
    ] {
        let conn = rusqlite::Connection::open(&path).expect("reopen");
        conn.execute_batch(ddl).expect("create");
        drop(conn);

        let refused = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        );
        assert!(
            matches!(refused, Err(StoreError::Migration(_))),
            "{ddl} must be refused, got {refused:?}"
        );

        let conn = rusqlite::Connection::open(&path).expect("reopen");
        let (kind, name) = ddl
            .strip_prefix("CREATE ")
            .and_then(|r| r.split_once(' '))
            .map(|(k, rest)| (k, rest.split_whitespace().next().unwrap_or("")))
            .expect("parsed");
        conn.execute_batch(&format!("DROP {kind} {name}"))
            .expect("drop");
    }

    // And with them gone it opens again, so the refusal was about the
    // extra object and not about the store having been touched.
    HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens once they are gone");
}

#[test]
fn bulk_reads_are_paged_with_record_and_byte_ceilings() {
    // The unpaged accessors materialize every matching payload, which
    // turns a bounded per-message design into an unbounded one-call
    // allocation. They stay, for the small case, but they refuse a
    // second page rather than growing quietly.
    let mut store = memory();
    for i in 0..12_u32 {
        let id = format!("{i:032x}");
        store
            .commit_unread_inbound(&NewInbound {
                received_at: 2_000 + u64::from(i),
                ..inbound(&id, vec![b'x'; 1024])
            })
            .expect("commit");
    }

    // A record ceiling.
    let limits = PageLimits::new(5, 1024 * 1024).expect("a paging budget");
    let mut seen = Vec::new();
    let mut cursor = None;
    loop {
        let page = store.unread_inbound_page(cursor, limits).expect("page");
        assert!(page.items.len() <= 5, "a page must respect max_records");
        assert!(!page.items.is_empty(), "a page with a cursor holds rows");
        seen.extend(
            page.items
                .iter()
                .map(|r| r.app_message_id.as_str().to_owned()),
        );
        match page.next {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    assert_eq!(seen.len(), 12, "every row is visited exactly once");
    let mut unique = seen.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 12, "and none is visited twice");

    // A byte ceiling, small enough that it binds before the record one.
    let tight = PageLimits::new(100, 2048).expect("a paging budget");
    let page = store.unread_inbound_page(None, tight).expect("page");
    assert!(
        page.items.len() <= 3,
        "the byte budget must bind: got {} rows",
        page.items.len()
    );
    assert!(page.next.is_some(), "and there is more to come");

    // A single payload over the whole budget still makes progress: the
    // first row of a page is always emitted, or the walk stalls forever.
    let stingy = PageLimits::new(100, 1).expect("a paging budget");
    let page = store.unread_inbound_page(None, stingy).expect("page");
    assert_eq!(page.items.len(), 1, "always at least one row");

    // And the convenience accessor says so rather than allocating.
    let refused = store.unread_inbound();
    assert!(
        refused.is_ok(),
        "twelve small rows are still the small case"
    );
}

#[test]
fn a_backup_walk_covers_both_tables_exactly_once() {
    // Unread and kept have independent row-id spaces, so a cursor that
    // did not name its table would let a resumed backup duplicate or skip
    // — and reporting the walk finished when unread runs out silently
    // loses the kept half.
    let mut store = memory();
    let mut expected = Vec::new();

    for i in 0..6_u32 {
        let id = format!("{i:032x}");
        expected.push(id.clone());
        let row = store
            .commit_unread_inbound(&NewInbound {
                received_at: 2_000 + u64::from(i),
                ..inbound(&id, b"body".to_vec())
            })
            .expect("commit");
        // Half of them get read and kept, so both tables are populated.
        if i % 2 == 0 {
            let held = store.mark_read(row, 3_000 + u64::from(i)).expect("read");
            store.keep(&held, 4_000 + u64::from(i)).expect("keep");
        }
    }

    let limits = PageLimits::new(2, 1024 * 1024).expect("a paging budget");
    let mut seen = Vec::new();
    let mut cursor = None;
    for _ in 0..64 {
        let page = store.backup_eligible_page(cursor, limits).expect("page");
        seen.extend(
            page.items
                .iter()
                .map(|r| r.app_message_id.as_str().to_owned()),
        );
        match page.next {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }

    seen.sort();
    expected.sort();
    assert_eq!(seen, expected, "every eligible message, exactly once");
}

#[test]
fn a_negative_stored_timestamp_is_corruption_and_not_a_zero() {
    // `unwrap_or(0)` looked like a harmless normalization. It is not:
    // SQL keeps ordering by the RAW value, so a negative `created_at`
    // sorts first and the cursor built from it carries zero -- and the
    // next page asks for rows after zero, walking straight past every
    // other malformed row. One corrupt value silently truncated the
    // result set, and the caller was handed a short list with no error.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    store
        .commit_pending_outbound(&outbound(ID_A, b"body".to_vec()))
        .expect("queued");
    store
        .commit_pending_outbound(&outbound(ID_B, b"body".to_vec()))
        .expect("queued");
    drop(store);

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute(
        "UPDATE pending_outbound SET created_at = -1 WHERE app_message_id = ?1",
        [ID_A],
    )
    .expect("corrupt one row");
    drop(conn);

    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopens");
    match store.pending_outbound() {
        Err(StoreError::Corrupt(what)) => {
            assert!(what.contains("created_at"), "must name the field: {what}");
        }
        other => panic!("expected Corrupt, got {other:?}"),
    }

    // And a negative counter, on the same footing.
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute(
        "UPDATE pending_outbound SET created_at = 1000, attempts = -3 WHERE app_message_id = ?1",
        [ID_A],
    )
    .expect("corrupt the counter");
    drop(conn);
    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopens");
    match store.pending_outbound() {
        Err(StoreError::Corrupt(what)) => assert!(what.contains("attempts"), "{what}"),
        other => panic!("expected Corrupt, got {other:?}"),
    }

    // Repaired, it reads normally -- so the refusals were about the
    // values and not about the database having been reopened.
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch("UPDATE pending_outbound SET attempts = 0")
        .expect("repair");
    drop(conn);
    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopens");
    assert_eq!(store.pending_outbound().expect("reads").len(), 2);
}

#[test]
fn two_endpoints_on_one_peer_may_use_the_same_application_id() {
    // `ENDPOINTS.md`: "Including `source_endpoint` prevents a message ID
    // collision between two endpoints on the same authenticated peer from
    // suppressing an independent delivery."
    //
    // The store was one scope level short of that. `migration_2` stopped
    // two PEERS colliding; a peer's own `human` and `automation` endpoints
    // still aliased, so the second message never reached durable state
    // while the caller was told it had — the same harm, one level down.
    let mut store = memory();

    let human = store
        .commit_unread_inbound(&inbound_via("human", ID_A, b"from human".to_vec()))
        .expect("the first endpoint commits");
    let automation = store
        .commit_unread_inbound(&inbound_via(
            "automation",
            ID_A,
            b"from automation".to_vec(),
        ))
        .expect("a different endpoint on the same peer may reuse the id");
    assert_ne!(human, automation, "they are independent deliveries");

    let unread = store.unread_inbound().expect("read");
    assert_eq!(unread.len(), 2, "both are held");
    let mut bodies: Vec<&[u8]> = unread.iter().map(|r| r.payload.as_slice()).collect();
    bodies.sort_unstable();
    assert_eq!(
        bodies,
        vec![b"from automation".as_slice(), b"from human".as_slice()],
        "neither body was replaced by the other"
    );
}

#[test]
fn one_endpoint_reusing_its_own_id_for_new_content_is_still_a_conflict() {
    // Widening a uniqueness key is exactly how a dedup guard gets removed
    // by accident. Scoping to the endpoint must not turn a single
    // endpoint's id reuse into two rows: within one endpoint the conflict
    // that `one_peer_reusing_its_own_id_for_new_content_is_a_conflict`
    // proves for the NULL-endpoint case must still fire.
    let mut store = memory();

    let first = store
        .commit_unread_inbound(&inbound_via("human", ID_A, b"original".to_vec()))
        .expect("commit");
    let held = store.mark_read(first, 1_000).expect("read");
    store.keep(&held, 2_000).expect("keep");
    // The read recorded a read pair, which refuses a later copy outright
    // (STATE.md `read_pairs`); once enough other reads evict it, a copy
    // is admitted again, and the keep check below is what stands.
    evict_read_pairs(&mut store);

    let second = store
        .commit_unread_inbound(&inbound_via("human", ID_A, b"replacement".to_vec()))
        .expect("a new arrival is admitted");
    let second_held = store.mark_read(second, 3_000).expect("read");

    assert!(
        matches!(
            store.keep(&second_held, 4_000),
            Err(StoreError::IdentityConflict { .. })
        ),
        "the same endpoint reusing its id for new content still conflicts"
    );

    let kept = store.kept_inbound().expect("read");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].payload, b"original".to_vec());
}

#[test]
fn an_absent_source_endpoint_still_dedups() {
    // THE TRAP IN THE OBVIOUS FIX. `source_endpoint` is nullable, and
    // SQLite treats NULLs in a UNIQUE key as DISTINCT — so spelling the
    // key `UNIQUE(source_peer, source_endpoint, app_message_id)` silently
    // removes dedup for every row that has no asserted endpoint, which is
    // every row the rest of this suite creates.
    //
    // `source_endpoint_key` collapses NULL to the empty string, which is
    // not a legal EndpointId and so cannot alias a real one. Break that
    // and this fails while the fix above still passes.
    let mut store = memory();

    let first = store
        .commit_unread_inbound(&inbound(ID_A, b"original".to_vec()))
        .expect("commit");
    let held = store.mark_read(first, 1_000).expect("read");
    store.keep(&held, 2_000).expect("keep");
    // The read recorded a read pair, which refuses a later copy outright
    // (STATE.md `read_pairs`); once enough other reads evict it, a copy
    // is admitted again, and the keep check below is what stands.
    evict_read_pairs(&mut store);

    let second = store
        .commit_unread_inbound(&inbound(ID_A, b"replacement".to_vec()))
        .expect("admitted");
    let second_held = store.mark_read(second, 3_000).expect("read");

    assert!(
        matches!(
            store.keep(&second_held, 4_000),
            Err(StoreError::IdentityConflict { .. })
        ),
        "a NULL endpoint must not read as a distinct key on every insert"
    );
    assert_eq!(store.kept_inbound().expect("read").len(), 1);
}

#[test]
fn the_same_publisher_and_id_on_two_channels_are_two_records_and_both_can_be_kept() {
    // A broadcast carries no source endpoint, so before `migration_4`
    // its scope was the publisher and the application id alone: one
    // envelope on two channels was one row, and the second delivery was
    // refused as a duplicate. The transport keeps the two apart by
    // publisher, channel and message id; so does the store now.
    let mut store = memory();
    let on_a = store
        .commit_unread_inbound(&inbound_on("channel-a", ID_A, b"on a".to_vec()))
        .expect("the first channel's delivery");
    let on_b = store
        .commit_unread_inbound(&inbound_on("channel-b", ID_A, b"on b".to_vec()))
        .expect("the second channel's delivery is a record of its own");
    assert_ne!(on_a, on_b);
    let unread = store.unread_inbound().expect("read");
    assert_eq!(unread.len(), 2, "both channels' records are held");
    // THE CONTROL: the same envelope on the same channel again is the
    // duplicate it always was.
    assert!(
        store
            .commit_unread_inbound(&inbound_on("channel-a", ID_A, b"on a".to_vec()))
            .is_err(),
        "a duplicate within one channel is still refused"
    );
    // A direct delivery -- no channel -- is a scope of its own beside
    // them, not the empty channel colliding with either.
    store
        .commit_unread_inbound(&inbound(ID_A, b"direct".to_vec()))
        .expect("a direct delivery with the same id is a third record");
    assert_eq!(store.unread_inbound().expect("read").len(), 3);

    // Keeping both keeps each with its own channel.
    let held_a = store.mark_read(on_a, 3_000).expect("read a");
    let held_b = store.mark_read(on_b, 3_000).expect("read b");
    let kept_a = store.keep(&held_a, 4_000).expect("keep a");
    let kept_b = store.keep(&held_b, 4_000).expect("keep b");
    assert_ne!(kept_a, kept_b);
    let kept = store.kept_inbound().expect("read kept");
    let channels: Vec<Option<String>> = kept
        .iter()
        .map(|m| m.origin.channel.as_ref().map(|c| c.as_str().to_owned()))
        .collect();
    assert_eq!(
        channels,
        vec![Some("channel-a".to_owned()), Some("channel-b".to_owned())],
        "each kept record carries the channel it arrived on"
    );
    assert_eq!(kept[0].payload, b"on a".to_vec());
    assert_eq!(kept[1].payload, b"on b".to_vec());
}

/// A v3 database, written by hand exactly as that build left it, with
/// the given rows in `unread_inbound`.
fn v3_database(path: &std::path::Path, unread_rows: &[(i64, &str)]) {
    let conn = rusqlite::Connection::open(path).expect("create");
    conn.execute_batch(
        "
        CREATE TABLE pending_outbound (
            row_id                INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id        TEXT    NOT NULL UNIQUE,
            destination_peer      TEXT    NOT NULL,
            destination_endpoint  TEXT,
            channel_id            TEXT,
            media_type            TEXT,
            payload               BLOB    NOT NULL,
            created_at            INTEGER NOT NULL,
            last_attempt_at       INTEGER,
            attempts              INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE unread_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
            UNIQUE(source_peer, source_endpoint_key, app_message_id)
        );
        CREATE TABLE kept_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            read_at         INTEGER NOT NULL,
            kept_at         INTEGER NOT NULL,
            source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
            UNIQUE(source_peer, source_endpoint_key, app_message_id)
        );
        CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
        PRAGMA user_version = 3;
        ",
    )
    .expect("the v3 schema is legal SQLite");
    for (row_id, id) in unread_rows {
        conn.execute(
            "INSERT INTO unread_inbound
                (row_id, app_message_id, source_peer, source_endpoint, channel_id, payload, received_at)
             VALUES (?1, ?2, ?3, 'human', 'channel-a', ?4, 2000)",
            rusqlite::params![row_id, id, PEER, b"v3 row".to_vec()],
        )
        .expect("seed a v3 row");
    }
    drop(conn);
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .expect("tighten the fixture database");
}

#[test]
fn a_v3_database_migrates_to_the_channel_scoped_key_without_losing_rows() {
    let dir = common::private_tempdir();
    let state = dir.path().join("state");
    std::fs::create_dir_all(&state).expect("state dir");
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700))
        .expect("tighten the fixture state directory");
    let path = state.join("human.sqlite3");
    v3_database(&path, &[(1, ID_A)]);

    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("a v3 database migrates rather than being refused");
    let unread = store.unread_inbound().expect("read");
    assert_eq!(unread.len(), 1, "the v3 row survived the rebuild");
    assert_eq!(unread[0].payload, b"v3 row".to_vec());
    assert_eq!(
        unread[0]
            .origin
            .channel
            .as_ref()
            .map(interweave_transport_api::ChannelId::as_str),
        Some("channel-a")
    );
    // And the widened key is actually in force afterwards: the same
    // publisher, endpoint and id on another channel is a second record.
    store
        .commit_unread_inbound(&NewInbound {
            origin: InboundOrigin {
                peer: peer(),
                endpoint: Some(interweave_test_support::endpoint_keys::endpoint_id("human")),
                channel: Some(ChannelId::parse("channel-b").expect("canonical")),
            },
            ..inbound(ID_A, b"on b".to_vec())
        })
        .expect("the migrated table is scoped by channel");
    assert_eq!(store.unread_inbound().expect("read").len(), 2);
}

#[test]
fn a_rebuild_keeps_the_row_id_high_water_mark() {
    // A rebuild that copies the rows and their ids but not the table's
    // `sqlite_sequence` entry hands the id of a message deleted before
    // the migration to a message stored after it -- which AUTOINCREMENT
    // exists here to prevent. Rows 1..3 allocated, 2 and 3 deleted
    // before the boundary: the next id after it must be 4.
    let dir = common::private_tempdir();
    let state = dir.path().join("state");
    std::fs::create_dir_all(&state).expect("state dir");
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700))
        .expect("tighten the fixture state directory");
    let path = state.join("human.sqlite3");
    v3_database(
        &path,
        &[
            (1, ID_A),
            (2, ID_B),
            (3, "00000000000000000000000000000003"),
        ],
    );
    {
        let conn = rusqlite::Connection::open(&path).expect("reopen");
        conn.execute("DELETE FROM unread_inbound WHERE row_id IN (2, 3)", [])
            .expect("delete the newest rows");
        let seq: i64 = conn
            .query_row(
                "SELECT seq FROM sqlite_sequence WHERE name = 'unread_inbound'",
                [],
                |r| r.get(0),
            )
            .expect("the high-water mark exists");
        assert_eq!(seq, 3, "the fixture allocated three ids");
    }

    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("migrates");
    let next = store
        .commit_unread_inbound(&inbound_on(
            "channel-b",
            "00000000000000000000000000000004",
            b"after".to_vec(),
        ))
        .expect("commits");
    assert_eq!(
        next.get(),
        4,
        "an id allocated before the migration is never allocated again after it"
    );

    // An emptied table keeps its mark too: nothing survives the copy, and
    // the next id is still past everything ever allocated.
    let dir = common::private_tempdir();
    let state = dir.path().join("state");
    std::fs::create_dir_all(&state).expect("state dir");
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700))
        .expect("tighten the fixture state directory");
    let path = state.join("human.sqlite3");
    v3_database(&path, &[(1, ID_A), (2, ID_B)]);
    {
        let conn = rusqlite::Connection::open(&path).expect("reopen");
        conn.execute("DELETE FROM unread_inbound", [])
            .expect("empty the table");
    }
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("migrates");
    let next = store
        .commit_unread_inbound(&inbound(ID_A, b"after".to_vec()))
        .expect("commits");
    assert_eq!(next.get(), 3, "an emptied table's mark is carried as well");
}

#[test]
fn a_v1_database_keeps_the_row_id_high_water_mark_through_every_rebuild() {
    // The v2 fixture below starts past migration_2, so only this one
    // runs all three rebuilds. Rows 1..3 allocated, 2 and 3 deleted, and
    // the next id after the upgrade is 4 -- deleting the carry from any
    // of the three migrations makes it 2.
    let dir = common::private_tempdir();
    let state = dir.path().join("state");
    std::fs::create_dir_all(&state).expect("state dir");
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700))
        .expect("tighten the fixture state directory");
    let path = state.join("human.sqlite3");
    let conn = rusqlite::Connection::open(&path).expect("create");
    conn.execute_batch(
        "
        CREATE TABLE pending_outbound (
            row_id                INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id        TEXT    NOT NULL UNIQUE,
            destination_peer      TEXT    NOT NULL,
            destination_endpoint  TEXT,
            channel_id            TEXT,
            media_type            TEXT,
            payload               BLOB    NOT NULL,
            created_at            INTEGER NOT NULL,
            last_attempt_at       INTEGER,
            attempts              INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE unread_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL UNIQUE,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL
        );
        CREATE TABLE kept_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL UNIQUE,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            read_at         INTEGER NOT NULL,
            kept_at         INTEGER NOT NULL
        );
        CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
        PRAGMA user_version = 1;
        ",
    )
    .expect("the v1 schema is legal SQLite");
    conn.execute(
        "INSERT INTO unread_inbound (app_message_id, source_peer, payload, received_at)
            VALUES ('00000000000000000000000000000001', ?1, x'00', 1),
                   ('00000000000000000000000000000002', ?1, x'00', 1),
                   ('00000000000000000000000000000003', ?1, x'00', 1)",
        [PEER],
    )
    .expect("seed three v1 rows");
    conn.execute("DELETE FROM unread_inbound WHERE row_id IN (2, 3)", [])
        .expect("delete the newest two");
    drop(conn);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
        .expect("tighten the fixture database");

    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("migrates");
    assert_eq!(store.unread_inbound().expect("read").len(), 1);
    let next = store
        .commit_unread_inbound(&inbound(ID_A, b"after".to_vec()))
        .expect("commits");
    assert_eq!(next.get(), 4, "the mark survived migrations 2, 3 and 4");
}

#[test]
fn a_v2_database_migrates_to_the_endpoint_scoped_key_without_losing_rows() {
    // The rebuild in `migration_3` drops and recreates both inbound
    // tables. A migration that widened the key but lost the content would
    // pass every assertion above, because they all start from an empty
    // store.
    let dir = common::private_tempdir();
    let state = dir.path().join("state");
    std::fs::create_dir_all(&state).expect("state dir");
    // The store refuses a state directory anyone else can read, so the
    // fixture has to be as tight as the one `open` would have created.
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700))
        .expect("tighten the fixture state directory");
    let path = state.join("human.sqlite3");

    // A v2 database, written by hand exactly as that build left it.
    let conn = rusqlite::Connection::open(&path).expect("create");
    conn.execute_batch(
        "
        CREATE TABLE pending_outbound (
            row_id                INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id        TEXT    NOT NULL UNIQUE,
            destination_peer      TEXT    NOT NULL,
            destination_endpoint  TEXT,
            channel_id            TEXT,
            media_type            TEXT,
            payload               BLOB    NOT NULL,
            created_at            INTEGER NOT NULL,
            last_attempt_at       INTEGER,
            attempts              INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE unread_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            UNIQUE(source_peer, app_message_id)
        );
        CREATE TABLE kept_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            read_at         INTEGER NOT NULL,
            kept_at         INTEGER NOT NULL,
            UNIQUE(source_peer, app_message_id)
        );
        CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
        PRAGMA user_version = 2;
        ",
    )
    .expect("the v2 schema is legal SQLite");
    // With no endpoint: a direct row's `{peer, label}` names no keyed
    // route in a v2 store, which has no contacts, so schema v14 would
    // discard it (STATE.md §Migrations (c)), and this test is about the
    // rebuilds keeping a row.
    conn.execute(
        "INSERT INTO unread_inbound
            (app_message_id, source_peer, source_endpoint, payload, received_at)
         VALUES (?1, ?2, NULL, ?3, 2000)",
        rusqlite::params![ID_A, PEER, b"carried across".to_vec()],
    )
    .expect("seed a v2 row");
    // Two more ids allocated and deleted, so the high-water mark (3) is
    // above the surviving row (1) through BOTH rebuilds that follow.
    conn.execute_batch(
        "INSERT INTO unread_inbound (app_message_id, source_peer, payload, received_at)
             VALUES ('00000000000000000000000000000002', 'x', x'00', 1),
                    ('00000000000000000000000000000003', 'x', x'00', 1);
         DELETE FROM unread_inbound WHERE row_id IN (2, 3);",
    )
    .expect("allocate and delete");
    drop(conn);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
        .expect("tighten the fixture database");

    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("a v2 database migrates rather than being refused");

    let unread = store.unread_inbound().expect("read");
    assert_eq!(unread.len(), 1, "the v2 row survived the rebuild");
    assert_eq!(unread[0].payload, b"carried across".to_vec());

    // And the widened key is actually in force afterwards.
    let next = store
        .commit_unread_inbound(&inbound_via("automation", ID_A, b"new endpoint".to_vec()))
        .expect("the migrated table is scoped by endpoint");
    assert_eq!(store.unread_inbound().expect("read").len(), 2);
    assert_eq!(
        next.get(),
        4,
        "the high-water mark survived migration_2, migration_3 and migration_4"
    );
}

#[test]
fn a_generated_key_with_the_right_name_and_a_different_expression_is_refused() {
    // THE NAME IS NOT THE CONTRACT, THE EXPRESSION IS. `table_info` does
    // not report a generated column at all and `index_xinfo` reports only
    // its name, so a `source_endpoint_key` redefined as the constant ''
    // presents an identical column list AND an identical unique key —
    // while collapsing every endpoint back into one, which is precisely
    // the suppression migration_3 exists to stop.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(
        "
        ALTER TABLE unread_inbound RENAME TO unread_inbound_old;
        CREATE TABLE unread_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            local_endpoint_id TEXT   NOT NULL,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            kind            TEXT    NOT NULL DEFAULT 'other',
            source_endpoint_key TEXT GENERATED ALWAYS AS ('') VIRTUAL,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(local_endpoint_id, source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        DROP TABLE unread_inbound_old;
        ",
    )
    .expect("the rebuild is legal SQLite");
    drop(conn);

    let refused = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(&refused, Err(StoreError::Migration(m)) if m.contains("disagrees with")),
        "a generated column with a different expression must be refused BY THE EXPRESSION \
         CHECK, not by an earlier one, got {refused:?}"
    );
}

#[test]
fn a_stored_generated_column_is_not_the_virtual_one_this_build_wrote() {
    // STORED rather than VIRTUAL is a different schema: it occupies a
    // real value per row, which is a content surface ADR-0044 did not
    // budget for. `table_xinfo` reports 3 for it and 2 for VIRTUAL, which
    // the hidden-column check compares.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(
        "
        ALTER TABLE kept_inbound RENAME TO kept_inbound_old;
        CREATE TABLE kept_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            local_endpoint_id TEXT   NOT NULL,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            read_at         INTEGER NOT NULL,
            kept_at         INTEGER NOT NULL,
            kind            TEXT    NOT NULL DEFAULT 'other',
            source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) STORED,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(local_endpoint_id, source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        DROP TABLE kept_inbound_old;
        ",
    )
    .expect("the rebuild is legal SQLite");
    drop(conn);

    let refused = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(&refused, Err(StoreError::Migration(m)) if m.contains("has generated columns")),
        "a STORED generated column is not what this build wrote, and it is the hidden-column \
         check that says so: {refused:?}"
    );
}

#[test]
fn an_extra_generated_column_is_a_retention_violation_table_info_cannot_see() {
    // A generated column is INVISIBLE to `PRAGMA table_info`, so the
    // column check that refuses `ADD COLUMN archive_payload BLOB` cannot
    // see this one at all — and a virtual column reading `payload` is a
    // second durable view of the body in the table whose whole contract
    // is that the body disappears when the message is read.
    //
    // `table_xinfo` is what makes it visible, which is why the hidden set
    // is enumerated rather than assumed empty.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(
        "ALTER TABLE unread_inbound
             ADD COLUMN archive_payload BLOB GENERATED ALWAYS AS (payload) VIRTUAL",
    )
    .expect("SQLite permits adding a virtual generated column");
    drop(conn);

    let refused = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(&refused, Err(StoreError::Migration(m)) if m.contains("has generated columns")),
        "a second view of the body must be refused however it is spelled, by the hidden-column \
         check: {refused:?}"
    );
}

#[test]
fn a_decoy_comment_carrying_the_expected_declaration_does_not_excuse_a_constant() {
    // SQLite PRESERVES COMMENTS in `sqlite_master.sql`, so a column
    // generated from a constant can carry the expected declaration
    // verbatim inside `/* ... */`. The name matches, the hidden set
    // matches, the unique key matches (the fixture writes the current
    // four-column key, or an earlier check would refuse it for the
    // wrong reason), and any substring test over the
    // stored SQL finds the text it was looking for -- inside the comment
    // -- while endpoints collapse back into one.
    //
    // This is why the expression is EVALUATED rather than read.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(
        "
        ALTER TABLE unread_inbound RENAME TO unread_inbound_old;
        CREATE TABLE unread_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            local_endpoint_id TEXT   NOT NULL,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            kind            TEXT    NOT NULL DEFAULT 'other',
            source_endpoint_key TEXT GENERATED ALWAYS AS ('') VIRTUAL
                /* source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL */,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(local_endpoint_id, source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        DROP TABLE unread_inbound_old;
        ",
    )
    .expect("the rebuild is legal SQLite");

    // The decoy really is in the stored SQL: this test is only meaningful
    // if a substring check WOULD have been fooled by it.
    let stored: String = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'unread_inbound'",
            [],
            |r| r.get(0),
        )
        .expect("read the stored ddl");
    assert!(
        stored.contains("GENERATED ALWAYS AS (IFNULL(source_endpoint, ''))"),
        "the decoy must be present, or this test proves nothing"
    );
    drop(conn);

    let refused = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(&refused, Err(StoreError::Migration(m)) if m.contains("disagrees with")),
        "a constant expression must be refused however it is decorated, by the expression \
         check: {refused:?}"
    );
}

#[test]
fn a_channel_key_expression_that_collapses_channels_is_refused() {
    // The channel key is verified by the same evaluator, against ITS
    // grammar: a case fold, a truncation at 64 and a filter of `:` are
    // each the identity on every endpoint probe and a collapse on
    // channels, so a probe set written for endpoints would accept all
    // three. The endpoint key is left intact so the refusal is the
    // channel key's.
    for tampered in [
        "''",
        "IFNULL(lower(channel_id), '')",
        "IFNULL(substr(channel_id, 1, 64), '')",
        "IFNULL(replace(channel_id, ':', ''), '')",
        "IFNULL(replace(channel_id, '/', ''), '')",
    ] {
        let dir = common::private_tempdir();
        let path = dir.path().join("state").join("human.sqlite3");
        drop(
            HumanStore::open(
                &path,
                &interweave_test_support::endpoint_keys::endpoint_id("human"),
                StoreOptions::default(),
            )
            .expect("opens"),
        );
        let conn = rusqlite::Connection::open(&path).expect("reopen");
        conn.execute_batch(&format!(
            "
            ALTER TABLE unread_inbound RENAME TO unread_inbound_old;
            CREATE TABLE unread_inbound (
                row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
                local_endpoint_id TEXT   NOT NULL,
                app_message_id  TEXT    NOT NULL,
                source_peer     TEXT    NOT NULL,
                source_endpoint TEXT,
                channel_id      TEXT,
                media_type      TEXT,
                payload         BLOB    NOT NULL,
                received_at     INTEGER NOT NULL,
                kind            TEXT    NOT NULL DEFAULT 'other',
                source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
                channel_key         TEXT GENERATED ALWAYS AS ({tampered}) VIRTUAL,
                UNIQUE(local_endpoint_id, source_peer, source_endpoint_key, channel_key, app_message_id)
            );
            DROP TABLE unread_inbound_old;
            "
        ))
        .expect("the rebuild is legal SQLite");
        drop(conn);
        let refused = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        );
        assert!(
            matches!(&refused, Err(StoreError::Migration(m))
                if m.contains("disagrees with") && m.contains("`channel_key`")),
            "channel_key AS ({tampered}) must be refused by the expression check, naming the \
             channel key: {refused:?}"
        );
    }
}

#[test]
fn a_truncating_generated_key_is_refused_even_though_it_matches_short_probes() {
    // THE SAMPLE HAS TO REACH THE GRAMMAR'S EDGE. An earlier version of
    // this guard probed one 14-character endpoint and NULL, so
    // `IFNULL(substr(source_endpoint, 1, 14), '')` reproduced both values
    // exactly and passed — while every id longer than 14 characters was
    // truncated into a collision with anything sharing its prefix, which
    // is the suppression migration_3 exists to stop.
    //
    // The probe set now reaches 52 characters, the one length a derived
    // EndpointId has (ADR-0067), and 64, the longest the earlier grammar
    // allowed, so no truncation can hide inside it.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(
        "
        ALTER TABLE unread_inbound RENAME TO unread_inbound_old;
        CREATE TABLE unread_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            local_endpoint_id TEXT   NOT NULL,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            kind            TEXT    NOT NULL DEFAULT 'other',
            source_endpoint_key TEXT
                GENERATED ALWAYS AS (IFNULL(substr(source_endpoint, 1, 14), '')) VIRTUAL,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(local_endpoint_id, source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        DROP TABLE unread_inbound_old;
        ",
    )
    .expect("the rebuild is legal SQLite");
    drop(conn);

    let refused = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(&refused, Err(StoreError::Migration(m)) if m.contains("disagrees with")),
        "a truncating expression must be refused by the expression check, got {refused:?}"
    );
}

/// A key truncating at fifty-one characters is refused by the expression
/// check. This does NOT show the derived-id probes are needed: the
/// sixty-four-character legacy probes (`aaa..a` / `aaa..b`) also collapse
/// under `substr(.., 1, 51)`, so it passes with or without them. The
/// derived probes' own shape is pinned at compile time beside
/// `ENDPOINT_PROBES` in `schema.rs`.
#[test]
fn a_key_truncating_one_short_of_a_derived_endpoint_id_is_refused() {
    // The edge that matters now: a derived EndpointId is fifty-two
    // characters, so `substr(.., 1, 51)` is the longest truncation that
    // still collapses two ids differing only in their last character.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(
        "
        ALTER TABLE unread_inbound RENAME TO unread_inbound_old;
        CREATE TABLE unread_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            local_endpoint_id TEXT   NOT NULL,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            kind            TEXT    NOT NULL DEFAULT 'other',
            source_endpoint_key TEXT
                GENERATED ALWAYS AS (IFNULL(substr(source_endpoint, 1, 51), '')) VIRTUAL,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(local_endpoint_id, source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        DROP TABLE unread_inbound_old;
        ",
    )
    .expect("the rebuild is legal SQLite");
    drop(conn);

    let refused = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(&refused, Err(StoreError::Migration(m)) if m.contains("disagrees with")),
        "a key truncating a derived id by one character must be refused: {refused:?}"
    );
}

#[test]
fn a_generated_key_that_drops_a_legal_character_class_is_refused() {
    // EndpointId admits `.`, `-`, `_` and digits. An expression that
    // filters one of them agrees with every alphabetic probe and then
    // collides `a.b` with `ab` — so the probe set carries one id per
    // legal character class rather than a handful of plausible names.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(
        "
        ALTER TABLE kept_inbound RENAME TO kept_inbound_old;
        CREATE TABLE kept_inbound (
            row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
            local_endpoint_id TEXT   NOT NULL,
            app_message_id  TEXT    NOT NULL,
            source_peer     TEXT    NOT NULL,
            source_endpoint TEXT,
            channel_id      TEXT,
            media_type      TEXT,
            payload         BLOB    NOT NULL,
            received_at     INTEGER NOT NULL,
            read_at         INTEGER NOT NULL,
            kept_at         INTEGER NOT NULL,
            kind            TEXT    NOT NULL DEFAULT 'other',
            source_endpoint_key TEXT
                GENERATED ALWAYS AS (IFNULL(replace(source_endpoint, '.', ''), '')) VIRTUAL,
            channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL,
            UNIQUE(local_endpoint_id, source_peer, source_endpoint_key, channel_key, app_message_id)
        );
        DROP TABLE kept_inbound_old;
        ",
    )
    .expect("the rebuild is legal SQLite");
    drop(conn);

    let refused = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(&refused, Err(StoreError::Migration(m)) if m.contains("disagrees with")),
        "an expression that drops a legal character must be refused by the expression check: \
         {refused:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_bare_relative_path_still_checks_its_directory() {
    // `Path::new("messages.db").parent()` is `Some("")`, and filtering
    // the empty string out skipped every parent check — in a shared
    // working directory, the case that most needed them. The check now
    // resolves an empty parent to ".", so a bare name is judged exactly
    // as an explicit path into the same directory would be.
    use std::os::unix::fs::PermissionsExt as _;

    let dir = common::private_tempdir();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755))
        .expect("world-traversable on purpose");

    let explicit = HumanStore::open(
        &dir.path().join("messages.db"),
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(explicit, Err(StoreError::DirectoryNotPrivate { .. })),
        "an explicit path into a world-traversable directory is refused: {explicit:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_symlinked_database_path_is_refused_not_followed() {
    // `metadata` follows links, so the mode check answered about the
    // TARGET. Another local account able to pre-create the path could
    // redirect this process into opening a database elsewhere, using
    // its own authority.
    use std::os::unix::fs::PermissionsExt as _;

    let dir = common::private_tempdir();
    // Owner-only, so the parent check passes and the symlink check is
    // what this test actually reaches.
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700))
        .expect("private parent");
    let elsewhere = dir.path().join("elsewhere.db");
    std::fs::write(&elsewhere, b"").expect("target exists");

    let link = dir.path().join("messages.db");
    std::os::unix::fs::symlink(&elsewhere, &link).expect("link created");

    let opened = HumanStore::open(
        &link,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(opened, Err(StoreError::NotAFile { .. })),
        "a symlinked database path is refused: {opened:?}"
    );
}

#[test]
fn a_nonsense_read_timestamp_is_refused_before_the_unread_row_is_destroyed() {
    // THE ONE PLACE REFUSING COULD LOSE DATA. `mark_read` deletes the
    // durable unread row and hands back a `ReadEphemeral` carrying the
    // caller's `at_ms`. With no check here, `keep` then refused on
    // `read_at` -- and `ReadEphemeral`'s fields are crate-private, so the
    // caller could neither repair the value nor get the row back. The
    // message became permanently unkeepable, which is the retention
    // contract violated by a fix meant to tighten it.
    let mut store = memory();
    let new = inbound("00000000000000000000000000000003", vec![3]);
    store.commit_unread_inbound(&new).expect("committed");
    let row = store.unread_inbound().expect("read")[0].row_id;

    match store.mark_read(row, u64::MAX) {
        Err(StoreError::TimestampOutOfRange { field, got }) => {
            assert_eq!(field, "read_at");
            assert_eq!(got, u64::MAX);
        }
        other => panic!("an unrepresentable read time must be refused: {other:?}"),
    }

    // THE POINT: the row survived the refusal, so the caller can retry
    // with a sane clock and the message is still keepable.
    assert_eq!(
        store.unread_inbound().expect("read").len(),
        1,
        "the durable unread copy must survive a refused read"
    );
    let held = store
        .mark_read(row, 1_000)
        .expect("a sane read time is accepted");
    store
        .keep(&held, 2_000)
        .expect("and the message is keepable");
}

#[test]
fn the_three_remaining_reachable_timestamp_sites_refuse_rather_than_saturating() {
    // The refusal was tested at ONE of its sites, so reverting the others
    // left the whole suite green. A review found that.
    //
    // EIGHT CALL SITES, FIVE OF THEM REACHABLE from outside the crate, and
    // THIS TEST COVERS THREE -- `created_at`, `record_attempt`'s `at_ms`,
    // and `keep`'s `at_ms`. The other two reachable sites are pinned by the
    // two tests NAMED below rather than located, because an earlier version
    // said "directly above" and only one of them is:
    // `a_timestamp_the_store_cannot_represent_is_refused_not_saturated`
    // for `commit_unread_inbound`'s `received_at`, near the TOP of this
    // file, and
    // `a_nonsense_read_timestamp_is_refused_before_the_unread_row_is_destroyed`
    // for `mark_read`'s `read_at`, which is the one directly above.
    //
    // The remaining three take a value the store itself produced: `keep`'s
    // `held.received_at` and `held.read_at` come from a `ReadEphemeral`
    // whose fields are crate-private, and both were already refused on the
    // way in -- by `commit_unread_inbound` and by `mark_read` -- so they
    // are fail-closed guards on inputs that can no longer arrive, not
    // untested paths. `cursor_bounds` is the same: a `Cursor` is only ever
    // handed back by a previous page.
    //
    // AND THE NAME NOW SAYS THREE, because a test name is read on its own.
    // It was `every_reachable_timestamp_site_…`, which claimed five; the
    // comment conceding that the name overclaims "unless the two siblings
    // are read with it" was asking a reader to carry a footnote into a
    // `cargo test` listing, where only the name appears. Review finding on
    // PR #86.
    //
    // THE EARLIER ACCOUNTING SAID "three of the six", which is wrong twice:
    // `sql_timestamp` has eight call sites, not six, and five are reachable,
    // not three. It reached its number by omitting the two the sibling tests
    // cover and counting `cursor_bounds` inside the total. Counted rather
    // than remembered. Review finding on PR #86.
    let mut store = memory();

    // 1. `created_at`, through the outbound commit.
    let mut out = outbound("0000000000000000000000000000000a", vec![1]);
    out.created_at = u64::MAX;
    match store.commit_pending_outbound(&out) {
        Err(StoreError::TimestampOutOfRange { field, got }) => {
            assert_eq!(field, "created_at");
            assert_eq!(got, u64::MAX);
        }
        other => panic!("an unrepresentable created_at must be refused: {other:?}"),
    }
    assert!(
        store.pending_outbound().expect("read").is_empty(),
        "and nothing is stored under a saturated value"
    );

    // 2. `at_ms`, through the attempt counter.
    let sane = outbound("0000000000000000000000000000000b", vec![2]);
    let row = store.commit_pending_outbound(&sane).expect("committed");
    match store.record_attempt(row, u64::MAX) {
        Err(StoreError::TimestampOutOfRange { field, got }) => {
            assert_eq!(field, "at_ms");
            assert_eq!(got, u64::MAX);
        }
        other => panic!("an unrepresentable attempt time must be refused: {other:?}"),
    }

    // 3. `at_ms`, through `keep`.
    let held_src = inbound("0000000000000000000000000000000c", vec![3]);
    store.commit_unread_inbound(&held_src).expect("committed");
    let unread = store.unread_inbound().expect("read");
    let held = store
        .mark_read(unread[0].row_id, 1_000)
        .expect("read at a sane time");
    match store.keep(&held, u64::MAX) {
        Err(StoreError::TimestampOutOfRange { field, got }) => {
            assert_eq!(field, "at_ms");
            assert_eq!(got, u64::MAX);
        }
        other => panic!("an unrepresentable keep time must be refused: {other:?}"),
    }
    assert!(
        store.kept_inbound().expect("read").is_empty(),
        "and nothing is kept under a saturated value"
    );
}

#[test]
fn a_fabricated_row_id_names_no_row_and_is_refused() {
    // RowId's constructor is public (it lives in human-core); what holds
    // is that an id the store did not mint names nothing here.
    let mut store = HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("open");
    let real = store
        .commit_unread_inbound(&inbound(ID_A, b"x".to_vec()))
        .expect("a row");
    let made_up = interweave_human_core::RowId::from_stored(real.get() + 1_000);
    assert!(matches!(
        store.mark_read(made_up, 1),
        Err(StoreError::NoSuchRow)
    ));
    assert!(
        store.mark_read(real, 1).is_ok(),
        "the control: the real row"
    );
}

#[test]
fn unkeep_leaves_a_row_it_cannot_decode_in_place() {
    // `unkeep` hands the content back for a re-Keep in the session, so it
    // parses the row; it does so BEFORE the delete, as `mark_read` does,
    // so a row this build cannot decode is reported and kept, never
    // destroyed on the way to the error.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    let row = store
        .commit_unread_inbound(&inbound(ID_A, b"body".to_vec()))
        .expect("committed");
    let held = store.mark_read(row, 1_000).expect("read");
    let kept = store.keep(&held, 2_000).expect("kept");
    drop(store);

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute("UPDATE kept_inbound SET source_peer = 'not-a-peer'", [])
        .expect("corrupt the row");
    drop(conn);

    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopens");
    match store.unkeep(kept, 3_000) {
        Err(StoreError::Corrupt(_)) => {}
        other => panic!("expected Corrupt, got {other:?}"),
    }
    drop(store);

    let conn = rusqlite::Connection::open(&path).expect("reopen");
    let left: i64 = conn
        .query_row("SELECT COUNT(*) FROM kept_inbound", [], |r| r.get(0))
        .expect("count");
    assert_eq!(left, 1, "the undecodable row is still there");
}

#[test]
fn a_file_that_is_not_a_database_needs_recovery_and_is_left_as_it_is() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    // A healthy store first, so the directory and file modes are the
    // store's own; then its content is replaced with something else.
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );
    std::fs::write(&path, b"this is not a database").expect("overwrite");
    let error = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect_err("refused");
    assert!(error.needs_recovery(), "{error:?}");
    assert_eq!(
        std::fs::read(&path).expect("still there"),
        b"this is not a database",
        "refusing never rewrites the file"
    );
    // The control: an error that may pass with time does not.
    assert!(!StoreError::Io(std::io::Error::other("busy")).needs_recovery());
}

#[test]
fn a_v6_database_gains_the_read_pairs_keeping_its_rows() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    {
        let mut store = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens");
        store
            .commit_unread_inbound(&inbound(ID_A, b"before v7".to_vec()))
            .expect("a v6-era row");
    }
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(&format!("{UNDO_V10}{UNDO_V9}DROP TABLE read_pairs; DROP INDEX unread_inbound_by_received; DROP INDEX kept_inbound_by_received; PRAGMA user_version = 6;"))
        .expect("back to v6");
    drop(conn);

    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("a v6 database migrates rather than being refused");
    let unread = store.unread_inbound().expect("read");
    assert_eq!(unread.len(), 1, "the v6 row survived");
    store
        .mark_read(unread[0].row_id, 1_000)
        .expect("read, writing a pair");
    drop(store);
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("version");
    assert_eq!(version, SCHEMA_VERSION);
    let pairs: i64 = conn
        .query_row("SELECT COUNT(*) FROM read_pairs", [], |r| r.get(0))
        .expect("pairs");
    assert_eq!(pairs, 1);
}

/// The names of `table`'s non-unique indexes the store did not leave to
/// SQLite, as `sqlite_master` lists them.
fn store_indexes(conn: &rusqlite::Connection, table: &str) -> Vec<String> {
    let mut stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = ?1 \
             AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .expect("index list");
    stmt.query_map([table], |r| r.get(0))
        .expect("indexes")
        .map(|n| n.expect("index name"))
        .collect()
}

#[test]
fn a_v7_database_gains_the_walk_indexes_keeping_its_rows() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    {
        let mut store = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens");
        for (id, body) in [(ID_A, b"first before v8"), (ID_B, b"later before v8")] {
            store
                .commit_unread_inbound(&inbound(id, body.to_vec()))
                .expect("a v7-era row");
        }
    }
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(&format!(
        "{UNDO_V10}{UNDO_V9}DROP INDEX unread_inbound_by_received; DROP INDEX kept_inbound_by_received;
         PRAGMA user_version = 7;",
    ))
    .expect("back to v7");
    assert!(
        store_indexes(&conn, "unread_inbound").is_empty(),
        "a v7 file has no walk index"
    );
    drop(conn);

    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("a v7 database migrates rather than being refused");
    let bodies: Vec<Vec<u8>> = store
        .unread_inbound()
        .expect("read")
        .into_iter()
        .map(|m| m.payload)
        .collect();
    assert_eq!(
        bodies,
        [b"first before v8".to_vec(), b"later before v8".to_vec()],
        "both v7 rows, in the walk's order"
    );
    drop(store);
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("version");
    assert_eq!(version, SCHEMA_VERSION);
    // v8's walk index, since v10 the start window's two beside it, and
    // since v13 a reply target's.
    assert_eq!(
        store_indexes(&conn, "unread_inbound"),
        [
            "unread_inbound_by_channel",
            "unread_inbound_by_conversation",
            "unread_inbound_by_kind",
            "unread_inbound_by_message",
            "unread_inbound_by_received"
        ]
    );
    assert_eq!(
        store_indexes(&conn, "kept_inbound"),
        [
            "kept_inbound_by_channel",
            "kept_inbound_by_conversation",
            "kept_inbound_by_kind",
            "kept_inbound_by_message",
            "kept_inbound_by_received"
        ]
    );
}

#[test]
fn the_walk_indexes_are_part_of_the_verified_shape() {
    // An index is a second copy of the columns it covers. Before v8 the
    // guard admitted any index whose name contained a store table's, so
    // `unread_inbound_bodies` over the payload opened; now every index
    // is declared on its table's shape, by name, column, direction and
    // collation, and anything else -- missing, extra, partial, descending,
    // another collation, over an expression, or UNIQUE -- refuses the open.
    for (case, ddl, table) in [
        (
            "missing",
            "DROP INDEX kept_inbound_by_received",
            "kept_inbound",
        ),
        (
            "an extra one over the bodies",
            "CREATE INDEX unread_inbound_bodies ON unread_inbound (payload)",
            "unread_inbound",
        ),
        (
            "other columns under the name",
            "DROP INDEX unread_inbound_by_received;
             CREATE INDEX unread_inbound_by_received ON unread_inbound (received_at, payload)",
            "unread_inbound",
        ),
        (
            "partial under the name",
            "DROP INDEX unread_inbound_by_received;
             CREATE INDEX unread_inbound_by_received ON unread_inbound (received_at, row_id)
              WHERE received_at > 0",
            "unread_inbound",
        ),
        (
            "descending under the name",
            "DROP INDEX unread_inbound_by_received;
             CREATE INDEX unread_inbound_by_received ON unread_inbound (received_at DESC, row_id)",
            "unread_inbound",
        ),
        (
            "another collation under the name",
            "DROP INDEX kept_inbound_by_received;
             CREATE INDEX kept_inbound_by_received
                 ON kept_inbound (received_at COLLATE NOCASE, row_id)",
            "kept_inbound",
        ),
        (
            "an expression under the name",
            "DROP INDEX kept_inbound_by_received;
             CREATE INDEX kept_inbound_by_received ON kept_inbound (received_at + 0, row_id)",
            "kept_inbound",
        ),
        (
            "a declared name on another table",
            "CREATE INDEX unread_inbound_by_received_too ON settings (value);
             DROP INDEX unread_inbound_by_received;
             CREATE INDEX unread_inbound_by_received ON contacts (display_name)",
            "",
        ),
        (
            "unique",
            "CREATE UNIQUE INDEX settings_by_value ON settings (key, value)",
            "",
        ),
    ] {
        let dir = common::private_tempdir();
        let path = dir.path().join("state").join("human.sqlite3");
        drop(
            HumanStore::open(
                &path,
                &interweave_test_support::endpoint_keys::endpoint_id("human"),
                StoreOptions::default(),
            )
            .expect("opens"),
        );
        let conn = rusqlite::Connection::open(&path).expect("reopen");
        conn.execute_batch(ddl).expect(case);
        drop(conn);

        let refused = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        );
        assert!(
            matches!(&refused, Err(StoreError::Migration(d)) if d.contains(table)),
            "{case}: must refuse the open naming `{table}`, got {refused:?}"
        );
    }
}

#[test]
fn a_unique_key_compared_under_another_collation_is_refused() {
    // A UNIQUE key is read with its column's collation as well as its
    // name: rebuilt `COLLATE NOCASE`, `settings.key` keeps its name, its
    // type and its key while refusing rows the build's key admits, and
    // neither the column check nor a key read by name sees it.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(
        "ALTER TABLE settings RENAME TO settings_old;
         CREATE TABLE settings (key TEXT COLLATE NOCASE PRIMARY KEY, value TEXT NOT NULL);
         INSERT INTO settings SELECT key, value FROM settings_old;
         DROP TABLE settings_old;",
    )
    .expect("the rebuild is legal SQLite");
    drop(conn);

    let refused = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    );
    assert!(
        matches!(&refused, Err(StoreError::Migration(d)) if d.contains("settings") && d.contains("NOCASE")),
        "a NOCASE key must refuse the open by its unique key, got {refused:?}"
    );
}

#[test]
fn a_unique_key_over_an_expression_is_not_the_generated_column_this_build_wrote() {
    // migration_3 keys `unread_inbound` on the generated column
    // `source_endpoint_key` because a unique index over the expression
    // itself reads, through `index_xinfo`, as a column with no name: one
    // over `IFNULL(source_endpoint, '')` and one over a constant that
    // collapses every endpoint read alike. Both are refused by the
    // unique-key check, the generated columns left as this build wrote
    // them so no other check stands in for it.
    // The constant is written `('' || '')`: a bare `''` in an index's
    // column list is read as a column name.
    for expression in ["IFNULL(source_endpoint, '')", "('' || '')"] {
        let dir = common::private_tempdir();
        let path = dir.path().join("state").join("human.sqlite3");
        drop(
            HumanStore::open(
                &path,
                &interweave_test_support::endpoint_keys::endpoint_id("human"),
                StoreOptions::default(),
            )
            .expect("opens"),
        );
        let conn = rusqlite::Connection::open(&path).expect("reopen");
        conn.execute_batch(&format!(
            "
            ALTER TABLE unread_inbound RENAME TO unread_inbound_old;
            CREATE TABLE unread_inbound (
                row_id          INTEGER PRIMARY KEY AUTOINCREMENT,
                local_endpoint_id TEXT   NOT NULL,
                app_message_id  TEXT    NOT NULL,
                source_peer     TEXT    NOT NULL,
                source_endpoint TEXT,
                channel_id      TEXT,
                media_type      TEXT,
                payload         BLOB    NOT NULL,
                received_at     INTEGER NOT NULL,
                kind            TEXT    NOT NULL DEFAULT 'other',
                source_endpoint_key TEXT GENERATED ALWAYS AS (IFNULL(source_endpoint, '')) VIRTUAL,
                channel_key         TEXT GENERATED ALWAYS AS (IFNULL(channel_id, '')) VIRTUAL
            );
            DROP TABLE unread_inbound_old;
            CREATE UNIQUE INDEX unread_inbound_key
                ON unread_inbound (local_endpoint_id, source_peer, {expression}, channel_key, app_message_id);
            CREATE INDEX unread_inbound_by_received ON unread_inbound (received_at, row_id);
            "
        ))
        .expect("the rebuild is legal SQLite");
        drop(conn);

        let refused = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        );
        assert!(
            matches!(&refused, Err(StoreError::Migration(m))
                if m.contains("unread_inbound") && m.contains("has unique keys") && m.contains("<expression>")),
            "a unique key over {expression} must be refused by the unique-key check, got {refused:?}"
        );
    }
}

#[test]
fn an_index_naming_binary_in_lower_case_is_the_index_this_build_wrote() {
    // SQLite matches collation names without case and reports them as
    // written, so `COLLATE binary` is the default collation by another
    // spelling and the walk index declared with it is the one v8 writes.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    conn.execute_batch(
        "DROP INDEX unread_inbound_by_received;
         CREATE INDEX unread_inbound_by_received
             ON unread_inbound (received_at COLLATE binary, row_id)",
    )
    .expect("recreate");
    drop(conn);
    HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("the same index opens");
}

#[test]
fn a_migration_blocked_by_another_writer_is_not_a_file_needing_recovery() {
    // Another local process holding a write transaction blocks the
    // migration's DDL; the file is healthy and the next try works. Read
    // as "needs recovery", a person could move a good file away.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );
    let conn = rusqlite::Connection::open(&path).expect("raw");
    conn.execute_batch(&format!("{UNDO_V10}{UNDO_V9}DROP TABLE read_pairs; DROP INDEX unread_inbound_by_received; DROP INDEX kept_inbound_by_received; PRAGMA user_version = 6;"))
        .expect("back to v6");
    conn.execute_batch("BEGIN IMMEDIATE;")
        .expect("a writer holds the file");

    let error = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect_err("blocked");
    assert!(!error.needs_recovery(), "{error:?}");

    conn.execute_batch("COMMIT;").expect("the writer finishes");
    drop(conn);
    HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("the next try migrates");
}

/// A read-only file is a permission to fix, not a file to recover: told
/// to recover it, a person could move a healthy file away. In WAL -- the
/// mode the store leaves every file in -- the refusal comes at the
/// migration's first write; in DELETE mode, at the store's WAL pragma.
/// Both are tested.
#[test]
fn a_migration_of_a_file_this_user_cannot_write_is_not_a_file_needing_recovery() {
    use std::os::unix::fs::PermissionsExt;
    for journal in ["WAL", "DELETE"] {
        let dir = common::private_tempdir();
        let path = dir.path().join("state").join("human.sqlite3");
        drop(
            HumanStore::open(
                &path,
                &interweave_test_support::endpoint_keys::endpoint_id("human"),
                StoreOptions::default(),
            )
            .expect("opens"),
        );
        let conn = rusqlite::Connection::open(&path).expect("raw");
        conn.execute_batch(&format!(
            "{UNDO_V10}{UNDO_V9}DROP TABLE read_pairs; DROP INDEX unread_inbound_by_received; DROP INDEX kept_inbound_by_received; PRAGMA user_version = 6; PRAGMA journal_mode = {journal};"
        ))
        .expect("back to v6");
        drop(conn);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o400)).expect("read-only");

        let error = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect_err("cannot migrate");
        assert!(!error.needs_recovery(), "{journal}: {error:?}");

        // SQLite made the WAL's companion files with the database's own
        // mode on the read-only open: all of them are what a person makes
        // writable again.
        for entry in std::fs::read_dir(path.parent().expect("dir")).expect("list") {
            let file = entry.expect("entry").path();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600))
                .expect("writable");
        }
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("migrates once writable");
    }
}

#[test]
fn a_file_from_a_newer_build_is_refused_without_a_single_byte_written() {
    // Opening runs journal_mode=WAL, which rewrites a rollback-mode
    // file's header; a file from a newer build is refused by its header
    // before any connection, so it is left exactly as it was.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );
    let conn = rusqlite::Connection::open(&path).expect("raw");
    conn.execute_batch("PRAGMA journal_mode = DELETE; PRAGMA user_version = 99;")
        .expect("a newer build's file, in rollback mode");
    drop(conn);
    let before = std::fs::read(&path).expect("bytes");

    let error = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect_err("refused");
    assert!(error.needs_recovery(), "{error:?}");
    assert_eq!(
        std::fs::read(&path).expect("bytes"),
        before,
        "not a byte changed"
    );
    let names: Vec<String> = std::fs::read_dir(path.parent().expect("dir"))
        .expect("list")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["human.sqlite3"], "no companions made");
}

fn columns_of(conn: &rusqlite::Connection, table: &str) -> Vec<String> {
    conn.prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))
        .expect("table info")
        .query_map([], |r| r.get(0))
        .expect("columns")
        .collect::<Result<_, _>>()
        .expect("rows")
}

#[test]
fn a_v8_database_gains_the_card_columns_keeping_its_rows() {
    // Plan §29 step 2's v9: contacts' provenance, the route's identity
    // key, the conversation's card_shared_at and each identity's own
    // card (architect-cto's DECISION 01a161b2 Q1). A contact and a route
    // from before keep every value, and their new columns are NULL: a
    // typed value is the person's, and a typed route has no key. Schema
    // v14 then discards the typed route, its conversation and its contact,
    // c1, since no key names its pair (STATE.md §Migrations (c)): what v9
    // carried is read from the discard counts, and v9's columns from c2, a
    // contact that held no route and so lost none.
    let (_dir, path, conn) = raw_store();
    conn.execute_batch(&format!(
        "{UNDO_V10}{UNDO_V9}PRAGMA user_version = 8;
         INSERT INTO contacts (contact_id, display_name, created_at, updated_at)
             VALUES ('c1', 'Ada', 1, 2), ('c2', 'Bea', 1, 2);
         INSERT INTO contact_routes (contact_id, peer_id, endpoint_id, last_seen)
             VALUES ('c1', 'p', 'human', 3);
         INSERT INTO conversation_index (conversation_id, peer_id, endpoint_id, title)
             VALUES ('v1', 'p', 'human', 'Ada');"
    ))
    .expect("back to v8, with a contact");
    assert!(!columns_of(&conn, "contacts").contains(&"name_source".to_owned()));
    drop(conn);

    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("migrates to v9");
    let discarded = store.discarded_at_v14().expect("read").expect("counted");
    assert_eq!(
        (discarded.contacts, discarded.conversations),
        (1, 1),
        "c1, its route and its conversation, carried by the v9 rebuild, reached v14"
    );
    drop(store);
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("version");
    assert_eq!(version, SCHEMA_VERSION, "through v9 to this build's");
    for (table, column) in [
        ("contacts", "name_source"),
        ("contacts", "name_at"),
        ("contacts", "photo_source"),
        ("contacts", "photo_at"),
        ("contacts", "photo"),
        ("contact_routes", "identity_key"),
        ("conversation_index", "card_shared_at"),
    ] {
        assert!(
            columns_of(&conn, table).contains(&column.to_owned()),
            "{table}.{column}"
        );
    }
    assert!(
        !columns_of(&conn, "contacts").contains(&"avatar_ref".to_owned()),
        "avatar_ref is retired: a photo is bytes, never a reference"
    );
    let contact: (String, i64, i64, Option<String>, Option<i64>) = conn
        .query_row(
            "SELECT display_name, created_at, updated_at, name_source, photo_at FROM contacts",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .expect("the contact");
    assert_eq!(contact, ("Bea".to_owned(), 1, 2, None, None));
    assert_eq!(
        conn.query_row("SELECT COUNT(*) FROM contact_routes", [], |r| r
            .get::<_, i64>(0))
            .expect("count"),
        0
    );
    assert_eq!(
        columns_of(&conn, "own_cards"),
        [
            "endpoint_id",
            "name",
            "surname",
            "photo",
            "created_at",
            "updated_at",
            "person_saved"
        ]
    );
}

#[test]
fn a_contact_holds_at_most_one_route_per_peer_id() {
    // ADR-0061 decision 4: two endpoints of one PeerId are two contacts,
    // never two routes of one.
    let (_dir, _path, conn) = raw_store();
    conn.execute_batch(
        "INSERT INTO contacts (contact_id, local_endpoint_id, display_name, created_at, updated_at)
             VALUES ('c1', 'l', 'one', 0, 0), ('c2', 'l', 'two', 0, 0);
         INSERT INTO contact_routes (contact_id, local_endpoint_id, peer_id, endpoint_id)
             VALUES ('c1', 'l', 'p', 'human');",
    )
    .expect("a contact and its route");
    let second = conn.execute(
        "INSERT INTO contact_routes (contact_id, local_endpoint_id, peer_id, endpoint_id)
         VALUES ('c1', 'l', 'p', 'agent')",
        [],
    );
    assert!(
        matches!(&second, Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation),
        "a second route of one PeerId under one contact: {second:?}"
    );
    // The control: the same PeerId under another contact is legal.
    conn.execute(
        "INSERT INTO contact_routes (contact_id, local_endpoint_id, peer_id, endpoint_id)
         VALUES ('c2', 'l', 'p', 'agent')",
        [],
    )
    .expect("another contact may hold it");
}

#[test]
fn the_card_columns_and_keys_are_part_of_the_verified_shape() {
    // Each v9 addition is held by name: a file missing one, or carrying
    // more, does not open.
    for (what, sql) in [
        (
            "a contact without name_source",
            "ALTER TABLE contacts DROP COLUMN name_source;",
        ),
        (
            "a route without identity_key",
            "DROP INDEX contact_routes_by_key;
             ALTER TABLE contact_routes DROP COLUMN identity_key;",
        ),
        (
            "a conversation without card_shared_at",
            "ALTER TABLE conversation_index DROP COLUMN card_shared_at;",
        ),
        (
            "an own card with a column more",
            "ALTER TABLE own_cards ADD COLUMN phone TEXT;",
        ),
        ("no own cards", "DROP TABLE own_cards;"),
        (
            "a contact without its photo",
            "ALTER TABLE contacts DROP COLUMN photo;",
        ),
        (
            "a contact with avatar_ref back",
            "ALTER TABLE contacts ADD COLUMN avatar_ref TEXT;",
        ),
        (
            "routes without the one-per-PeerId key",
            "PRAGMA foreign_keys = OFF;
             CREATE TABLE r (
                 contact_id         TEXT NOT NULL,
                 local_endpoint_id  TEXT NOT NULL,
                 peer_id            TEXT NOT NULL,
                 endpoint_id        TEXT NOT NULL,
                 device_label       TEXT,
                 verification_note  TEXT,
                 last_seen          INTEGER,
                 identity_key       BLOB,
                 UNIQUE(local_endpoint_id, peer_id, endpoint_id),
                 FOREIGN KEY (contact_id, local_endpoint_id)
                     REFERENCES contacts (contact_id, local_endpoint_id) ON DELETE CASCADE
             );
             DROP TABLE contact_routes;
             ALTER TABLE r RENAME TO contact_routes;
             CREATE INDEX contact_routes_by_route ON contact_routes (peer_id, endpoint_id);
             CREATE INDEX contact_routes_by_key ON contact_routes (identity_key);",
        ),
    ] {
        let (_dir, path, conn) = raw_store();
        conn.execute_batch(sql).expect("the edit is legal SQLite");
        drop(conn);
        let refused = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        );
        assert!(
            matches!(&refused, Err(StoreError::Migration(_))),
            "{what}: must refuse the open, got {refused:?}"
        );
    }
}

/// Schema v10 (STATE.md's v10 paragraph): a v9 file gains the two derived
/// columns and the seven indexes, keeping every row. Its contacts' keys
/// are computed at that first open, not left empty, and the version row
/// written; an inbound row starts as `other` until the client classifies
/// it. Mutation: the open without `refresh_name_keys`.
#[test]
fn a_v9_database_gains_the_start_window_columns_and_indexes_keeping_its_rows() {
    let (_dir, path, conn) = raw_store();
    conn.execute_batch(&format!(
        "{UNDO_V10}PRAGMA user_version = 9;
         INSERT INTO contacts (contact_id, display_name, created_at, updated_at)
             VALUES ('c1', '\u{ff21}da Lovelace', 1, 2);
         INSERT INTO unread_inbound
             (app_message_id, source_peer, source_endpoint, payload, received_at)
             VALUES ('{ID_A}', 'p', NULL, x'01', 3);"
    ))
    // No endpoint: a `{peer, label}` no keyed route names would be
    // discarded by v14 (STATE.md §Migrations (c)).
    .expect("back to v9, with a contact and an unread row");
    assert!(!columns_of(&conn, "contacts").contains(&"name_key".to_owned()));
    drop(conn);

    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("migrates to v10"),
    );
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("version");
    assert_eq!(version, SCHEMA_VERSION);
    let (name, key): (String, String) = conn
        .query_row("SELECT display_name, name_key FROM contacts", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .expect("the contact");
    assert_eq!(key, name_key(&name), "computed at the first open");
    assert_eq!(key, "ada lovelace");
    let recorded: String = conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'name_key_version'",
            [],
            |r| r.get(0),
        )
        .expect("the version row");
    assert_eq!(recorded, "2", "this build's keys, v12's included");
    let (payload, kind): (Vec<u8>, String) = conn
        .query_row("SELECT payload, kind FROM unread_inbound", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .expect("the unread row");
    assert_eq!((payload, kind.as_str()), (vec![1], "other"));
    assert_eq!(
        store_indexes(&conn, "contacts"),
        [
            "contacts_by_compat_shape_key",
            "contacts_by_name_key",
            "contacts_by_shape_key"
        ]
    );
    assert_eq!(
        store_indexes(&conn, "contact_routes"),
        ["contact_routes_by_key", "contact_routes_by_route"]
    );
}

/// Keys made by another version of the name keys are recomputed at
/// open, all three, before anything reads them, and current ones are left
/// alone. Mutations: the version row compared and never written; the
/// refresh leaving `compat_shape_key`.
#[test]
fn name_keys_of_another_version_are_recomputed_at_open() {
    let (_dir, path, conn) = raw_store();
    conn.execute_batch(
        "INSERT INTO contacts (contact_id, local_endpoint_id, display_name, name_key, shape_key,
                               compat_shape_key, created_at, updated_at)
             VALUES ('c1', 'l', 'J\u{ff10}hn', 'stale', 'stale', 'stale', 1, 2);
         UPDATE settings SET value = '0' WHERE key = 'name_key_version';",
    )
    .expect("keys another version made");
    drop(conn);
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    let keys: (String, String, String) = conn
        .query_row(
            "SELECT name_key, shape_key, compat_shape_key FROM contacts",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .expect("the keys");
    assert_eq!(
        keys,
        (
            "jOhn".to_owned(),
            "j\u{ff10}hn".to_owned(),
            "john".to_owned()
        ),
        "recomputed"
    );

    // The control: at this build's version, a key is not touched again.
    conn.execute("UPDATE contacts SET name_key = 'left alone'", [])
        .expect("mark it");
    drop(conn);
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("opens"),
    );
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    let key: String = conn
        .query_row("SELECT name_key FROM contacts", [], |r| r.get(0))
        .expect("the key");
    assert_eq!(key, "left alone", "one recompute per version, not per open");
}

/// Each v10 addition, and since v12 and v13 theirs, is held by the shape
/// check: a file missing one, or with it changed, does not open.
#[test]
fn the_start_window_columns_and_indexes_are_part_of_the_verified_shape() {
    for (what, sql) in [
        (
            "contacts without name_key",
            "DROP INDEX contacts_by_name_key; ALTER TABLE contacts DROP COLUMN name_key;",
        ),
        (
            "unread rows without kind",
            "DROP INDEX unread_inbound_by_kind; DROP INDEX unread_inbound_by_message;
             ALTER TABLE unread_inbound DROP COLUMN kind;",
        ),
        (
            "kept rows without kind",
            "DROP INDEX kept_inbound_by_kind; DROP INDEX kept_inbound_by_message;
             ALTER TABLE kept_inbound DROP COLUMN kind;",
        ),
        (
            "no unread message index",
            "DROP INDEX unread_inbound_by_message;",
        ),
        (
            "no kept message index",
            "DROP INDEX kept_inbound_by_message;",
        ),
        (
            "the message index without kind, so a probe reads the row",
            "DROP INDEX kept_inbound_by_message;
             CREATE INDEX kept_inbound_by_message
                 ON kept_inbound (app_message_id, channel_id, source_peer, source_endpoint);",
        ),
        ("no unread kind index", "DROP INDEX unread_inbound_by_kind;"),
        ("no kept kind index", "DROP INDEX kept_inbound_by_kind;"),
        ("no name-key index", "DROP INDEX contacts_by_name_key;"),
        (
            "contacts without shape_key",
            "DROP INDEX contacts_by_shape_key; ALTER TABLE contacts DROP COLUMN shape_key;",
        ),
        (
            "contacts without compat_shape_key",
            "DROP INDEX contacts_by_compat_shape_key;
             ALTER TABLE contacts DROP COLUMN compat_shape_key;",
        ),
        ("no shape-key index", "DROP INDEX contacts_by_shape_key;"),
        (
            "no compatibility shape-key index",
            "DROP INDEX contacts_by_compat_shape_key;",
        ),
        (
            "the shape-key index over the case key",
            "DROP INDEX contacts_by_shape_key;
             CREATE INDEX contacts_by_shape_key ON contacts (name_key);",
        ),
        ("no route index", "DROP INDEX contact_routes_by_route;"),
        ("no identity-key index", "DROP INDEX contact_routes_by_key;"),
        (
            "no unread conversation index",
            "DROP INDEX unread_inbound_by_conversation;",
        ),
        (
            "no kept channel index",
            "DROP INDEX kept_inbound_by_channel;",
        ),
        (
            "an index over other columns under the name",
            "DROP INDEX unread_inbound_by_channel;
             CREATE INDEX unread_inbound_by_channel ON unread_inbound (channel_key, row_id);",
        ),
        (
            "the kept kind index as v10 had it, at v11",
            "DROP INDEX kept_inbound_by_kind;
             CREATE INDEX kept_inbound_by_kind ON kept_inbound (kind);",
        ),
    ] {
        let (_dir, path, conn) = raw_store();
        conn.execute_batch(sql).expect("the edit is legal SQLite");
        drop(conn);
        let refused = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        );
        assert!(
            matches!(&refused, Err(StoreError::Migration(_))),
            "{what}: must refuse the open, got {refused:?}"
        );
    }
}

/// The store's engine is `SQLCipher`, compiled with the release (ADR-0060,
/// SPIKE-011): a build that fell back to plain SQLite -- the `bundled`
/// feature, or a system library -- would accept a key pragma silently and
/// encrypt nothing, so the engine is asked for its cipher by name.
#[test]
fn the_engine_is_sqlcipher_with_its_crypto_built_in() {
    let conn = rusqlite::Connection::open_in_memory().expect("open");
    let version: String = conn
        .query_row("PRAGMA cipher_version", [], |r| r.get(0))
        .expect("SQLCipher answers cipher_version; plain SQLite returns no row");
    assert!(version.starts_with("4."), "{version}");
    // The provider is reported for a keyed database only. A test-only key.
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "00".repeat(32)))
        .expect("keyed");
    let provider: String = conn
        .query_row("PRAGMA cipher_provider", [], |r| r.get(0))
        .expect("a provider");
    assert_eq!(provider, "openssl");
}

/// Two connections of one process on one store -- on Android, a facade
/// left running past its stop and the next start's -- are serialised by
/// the store: a write that meets another connection's write transaction
/// waits for it and lands, never failing busy (`human-client-android.md`,
/// a facade past its stop, rule 3). Mutation: the open setting a busy
/// timeout of zero.
#[test]
fn a_second_connection_waits_for_a_write_rather_than_failing() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut first = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    let mut second = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens twice");
    second
        .commit_unread_inbound(&inbound(ID_B, b"other".to_vec()))
        .expect("control: the second connection writes");

    let holder = rusqlite::Connection::open(&path).expect("a third connection");
    holder
        .execute_batch("BEGIN IMMEDIATE;")
        .expect("a writer holds the file");
    let released = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        holder
            .execute_batch("COMMIT;")
            .expect("the writer finishes");
    });
    first
        .commit_unread_inbound(&inbound(ID_A, b"hello".to_vec()))
        .expect("waits for the writer, then lands");
    released.join().expect("the writer's thread");
    assert_eq!(second.unread_inbound().expect("read").len(), 2);
}

/// Schema v11 (STATE.md, #492's review F2): a store at v10 has its kept
/// kind index rebuilt over the conversation's columns, its rows kept, so
/// the Chats list's conversations read no kept row. Mutation: migration 11
/// not run.
#[test]
fn a_v10_store_gains_the_wide_kept_kind_index_and_keeps_its_rows() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    let row = store
        .commit_unread_inbound(&inbound(ID_A, b"kept across v11".to_vec()))
        .expect("committed");
    let read = store.mark_read(row, 1).expect("read");
    store.keep(&read, 2).expect("kept");
    drop(store);
    let conn = rusqlite::Connection::open(&path).expect("raw");
    conn.execute_batch(&format!(
        "{UNDO_V12}DROP INDEX kept_inbound_by_kind;
         CREATE INDEX kept_inbound_by_kind ON kept_inbound (kind);
         PRAGMA user_version = 10;"
    ))
    .expect("back to v10");
    drop(conn);

    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("migrates to v11");
    assert_eq!(
        store.kept_inbound().expect("kept").len(),
        1,
        "the row stays"
    );
    drop(store);
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    let columns: Vec<String> = conn
        .prepare("SELECT name FROM pragma_index_info('kept_inbound_by_kind') ORDER BY seqno")
        .expect("index info")
        .query_map([], |r| r.get(0))
        .expect("rows")
        .collect::<Result<_, _>>()
        .expect("columns");
    // As v11 widened it, led by the identity since v14.
    assert_eq!(
        columns,
        [
            "local_endpoint_id",
            "kind",
            "source_peer",
            "source_endpoint",
            "channel_id"
        ]
    );
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("version");
    assert_eq!(version, SCHEMA_VERSION);
}
