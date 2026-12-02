// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A replacement's two records (schema v16; STATE.md's replacement
//! paragraph, ADR-0067 decision 5, ADR-0061 decision 7): the replaces
//! record, one row naming an old identity and the new one that replaces
//! it, and the share-again list, the old identity's remote routes stored
//! under the new identity, at most `SHARE_AGAIN_CAP` rows.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use interweave_human_store::{HumanStore, SCHEMA_VERSION, StoreError, StoreOptions};
use interweave_test_support::endpoint_keys::endpoint_id;

fn open(path: &std::path::Path) -> HumanStore {
    HumanStore::open(path, &endpoint_id("human"), StoreOptions::default()).expect("opens")
}

fn path_in(dir: &tempfile::TempDir) -> std::path::PathBuf {
    dir.path().join("state").join("human.sqlite3")
}

fn version(path: &std::path::Path) -> i64 {
    rusqlite::Connection::open(path)
        .expect("a connection")
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("the version")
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

fn count(path: &std::path::Path, table: &str) -> i64 {
    rusqlite::Connection::open(path)
        .expect("a connection")
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .expect("a count")
}

// ----- schema v16 -----

/// The version this build writes.
#[test]
fn this_build_writes_v16() {
    assert_eq!(SCHEMA_VERSION, 16);
}

/// A store at v15 opens at v16 with both tables, empty, and keeps the
/// rows it held. Mutation: `run_migrations` without `migration_16` -- the
/// open is refused, "table `replaces` is missing".
#[test]
fn a_v15_store_gains_the_replacement_tables_empty_and_keeps_its_rows() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    store
        .add_pending_add(&endpoint_id("pending"))
        .expect("a row v15 holds");
    drop(store);
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute_batch(common::UNDO_V16)
        .expect("back to v15");
    assert_eq!(version(&path), 15);

    let store = open(&path);
    assert_eq!(version(&path), 16);
    assert_eq!(count(&path, "replaces"), 0, "no row written");
    assert_eq!(count(&path, "share_again"), 0, "no row written");
    assert_eq!(
        store.pending_adds().expect("read"),
        [endpoint_id("pending")],
        "the row v15 held is kept"
    );
}

/// A store already at v16 is opened as it is: the same schema text and
/// the same rows. Mutation: `migrate` running `migration_16` at v16 --
/// the open fails, the tables already existing.
#[test]
fn a_v16_store_opens_unchanged() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    drop(open(&path));
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute(
            "INSERT INTO replaces (old_endpoint_id, new_endpoint_id) VALUES (?1, ?2)",
            [endpoint_id("old").as_str(), endpoint_id("new").as_str()],
        )
        .expect("a row");
    let before = schema_text(&path);
    drop(open(&path));
    assert_eq!(version(&path), 16);
    assert_eq!(schema_text(&path), before, "the schema unchanged");
    assert_eq!(count(&path, "replaces"), 1, "the row kept");
}

/// A column beyond each table's own -- a title, a message, an alias -- is
/// refused at the next open: both records are content-free by shape.
/// Mutation: no `TableShape` for either table -- the open succeeds.
#[test]
fn the_replacement_tables_hold_their_columns_and_nothing_else() {
    for (table, added) in [
        ("replaces", "ALTER TABLE replaces ADD COLUMN alias TEXT;"),
        (
            "share_again",
            "ALTER TABLE share_again ADD COLUMN title TEXT;",
        ),
    ] {
        let dir = common::private_tempdir();
        let path = path_in(&dir);
        drop(open(&path));
        rusqlite::Connection::open(&path)
            .expect("a second connection")
            .execute_batch(added)
            .expect("a column added by hand");
        match HumanStore::open(&path, &endpoint_id("human"), StoreOptions::default()) {
            Err(StoreError::Migration(why)) => assert!(why.contains(table), "{why}"),
            other => panic!("a column beyond {table}'s is refused: {other:?}"),
        }
    }
}
