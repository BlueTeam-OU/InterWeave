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

use interweave_human_store::at_rest;
use interweave_human_store::key_custody::FilesystemCustody;
use interweave_human_store::{
    HumanStore, Replacement, SCHEMA_VERSION, StorageHealth, StoreError, StoreOptions,
};
use interweave_profile_config::paths::ProfilePaths;
use interweave_profile_config::{HumanClientLock, TrustBoundary};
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

// ----- the replaces record -----

fn memory() -> HumanStore {
    HumanStore::open_in_memory(&endpoint_id("human"), StoreOptions::default()).expect("opens")
}

fn replacement(old: &str, new: &str, carried: bool) -> Replacement {
    Replacement {
        old: endpoint_id(old),
        new: endpoint_id(new),
        carried,
    }
}

/// Written uncarried, read in the order written, kept across a reopen,
/// and the same for every handle of one open. Mutation: the rows scoped
/// by the handle's identity -- the second handle reads none.
#[test]
fn a_replacement_is_written_uncarried_and_read_by_every_handle() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    assert_eq!(store.replaces().expect("read"), Vec::new());
    store
        .write_replaces(&endpoint_id("b-old"), &endpoint_id("b-new"))
        .expect("written");
    let mut second = store.handle_speaking_as(endpoint_id("second"));
    second
        .write_replaces(&endpoint_id("a-old"), &endpoint_id("a-new"))
        .expect("written by another handle");
    let both = vec![
        replacement("b-old", "b-new", false),
        replacement("a-old", "a-new", false),
    ];
    assert_eq!(
        store.replaces().expect("read"),
        both,
        "in the order written"
    );
    assert_eq!(second.replaces().expect("read"), both, "one record");
    drop((store, second));
    assert_eq!(open(&path).replaces().expect("read"), both, "kept");
}

/// The same pair again is accepted and leaves one row. Mutation: a plain
/// `INSERT` with no look first -- the second write fails on the key.
#[test]
fn the_same_replacement_again_changes_nothing() {
    let mut store = memory();
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("written");
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("again");
    assert_eq!(
        store.replaces().expect("read"),
        [replacement("old", "new", false)]
    );
}

/// A different new id for an old one already named is refused by its own
/// error, the row as it was, the store healthy. Mutations: `INSERT OR
/// REPLACE` -- the row names the second new id; the conflict answered
/// `Ok` -- no error.
#[test]
fn a_second_new_for_one_old_is_refused_and_changes_nothing() {
    let mut store = memory();
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("written");
    let refused = store.write_replaces(&endpoint_id("old"), &endpoint_id("other"));
    assert!(
        matches!(refused, Err(StoreError::ReplacesConflict)),
        "{refused:?}"
    );
    assert!(!refused.expect_err("refused").needs_recovery());
    assert_eq!(store.health(), StorageHealth::Healthy);
    assert_eq!(
        store.replaces().expect("read"),
        [replacement("old", "new", false)]
    );
}

/// One new identity replaces one old one: a second old id with the same
/// new is refused (the UNIQUE new id), nothing changed. Mutation: the
/// look by the old id alone -- the insert fails on the UNIQUE key as a
/// constraint error, not the record's own.
#[test]
fn one_new_for_two_olds_is_refused() {
    let mut store = memory();
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("written");
    let refused = store.write_replaces(&endpoint_id("another-old"), &endpoint_id("new"));
    assert!(
        matches!(refused, Err(StoreError::ReplacesConflict)),
        "{refused:?}"
    );
    assert_eq!(
        store.replaces().expect("read"),
        [replacement("old", "new", false)]
    );
}

/// Never an identity replacing itself, refused by the record's own error;
/// the table's CHECK refuses it too, and a `carried` other than 0 or 1.
/// Mutation: no equality test before the transaction -- the CHECK's
/// constraint error, not the record's.
#[test]
fn an_identity_never_replaces_itself() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    let refused = store.write_replaces(&endpoint_id("same"), &endpoint_id("same"));
    assert!(
        matches!(refused, Err(StoreError::ReplacesConflict)),
        "{refused:?}"
    );
    assert_eq!(store.replaces().expect("read"), Vec::new());
    let conn = rusqlite::Connection::open(&path).expect("a second connection");
    let same = endpoint_id("same");
    assert!(
        conn.execute(
            "INSERT INTO replaces (old_endpoint_id, new_endpoint_id) VALUES (?1, ?1)",
            [same.as_str()],
        )
        .is_err(),
        "the CHECK refuses one id in both places"
    );
    assert!(
        conn.execute(
            "INSERT INTO replaces (old_endpoint_id, new_endpoint_id, carried) VALUES (?1, ?2, 2)",
            [endpoint_id("x").as_str(), endpoint_id("y").as_str()],
        )
        .is_err(),
        "the CHECK refuses a carried of 2"
    );
}

/// The constraints give chains: an old id that is another row's new id,
/// and a new id that is another row's old id, are each written (the first
/// identity, never removed, keeps its row while its replacement is
/// replaced in turn). Mutation: the look by `old = ?2 OR new = ?1` as well
/// -- the chain is refused.
#[test]
fn a_chain_of_replacements_is_accepted_both_ways() {
    let mut store = memory();
    store
        .write_replaces(&endpoint_id("a"), &endpoint_id("b"))
        .expect("a by b");
    store
        .write_replaces(&endpoint_id("b"), &endpoint_id("c"))
        .expect("b, a new id, by c");
    store
        .write_replaces(&endpoint_id("z"), &endpoint_id("a"))
        .expect("z by a, an old id");
    assert_eq!(
        store.replaces().expect("read"),
        [
            replacement("a", "b", false),
            replacement("b", "c", false),
            replacement("z", "a", false),
        ]
    );
}

// ----- the read-only read (`at_rest::replaces_read_only`) -----

fn profile() -> (tempfile::TempDir, ProfilePaths) {
    let dir = common::private_tempdir();
    let boundary = TrustBoundary::new(dir.path()).expect("a boundary");
    let paths = ProfilePaths::resolve_embedded("default", boundary).expect("paths");
    std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700)
        .create(paths.human_dir())
        .expect("the human directory");
    (dir, paths)
}

fn open_profile(paths: &ProfilePaths) -> HumanStore {
    HumanStore::open_profile(
        paths,
        &FilesystemCustody,
        &endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens")
}

/// A client holds the store and another connection a write transaction:
/// the read answers what is committed and waits for nothing. Mutation:
/// the read through `HumanStore::open_profile` -- it waits out the busy
/// timeout.
#[test]
fn the_replaces_record_is_read_while_a_client_holds_the_store() {
    let (_dir, paths) = profile();
    let _lock = HumanClientLock::acquire(&paths, std::time::Duration::ZERO).expect("the lock");
    let mut store = open_profile(&paths);
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("written");
    let writer = at_rest::open_writable_for_tests(&paths, &FilesystemCustody).expect("a writer");
    writer
        .execute_batch(&format!(
            "BEGIN IMMEDIATE; INSERT INTO replaces (old_endpoint_id, new_endpoint_id) \
             VALUES ('{}', '{}');",
            endpoint_id("held-old").as_str(),
            endpoint_id("held-new").as_str()
        ))
        .expect("a write transaction held");
    let asked = std::time::Instant::now();
    assert_eq!(
        at_rest::replaces_read_only(&paths, &FilesystemCustody).expect("read"),
        [replacement("old", "new", false)],
        "what is committed"
    );
    assert!(asked.elapsed() < std::time::Duration::from_secs(2));
    writer.execute_batch("COMMIT").expect("the write commits");
    assert_eq!(store.health(), StorageHealth::Healthy);
}

/// No store, and a store from before the table, read no record, and the
/// v15 store is left at v15. Mutation: the table not looked for -- `no
/// such table: replaces`.
#[test]
fn a_v15_store_and_no_store_read_no_replaces_record() {
    let (_dir, paths) = profile();
    assert_eq!(
        at_rest::replaces_read_only(&paths, &FilesystemCustody).expect("no store"),
        Vec::new()
    );
    drop(open_profile(&paths));
    at_rest::open_writable_for_tests(&paths, &FilesystemCustody)
        .expect("a writer")
        .execute_batch(common::UNDO_V16)
        .expect("back to v15");
    assert_eq!(
        at_rest::replaces_read_only(&paths, &FilesystemCustody).expect("a v15 store"),
        Vec::new()
    );
    let version: i64 = at_rest::open_read_only(&paths, &FilesystemCustody)
        .expect("a reader")
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("the version");
    assert_eq!(version, 15, "left at v15");
}

/// A store that is there and does not open is an error, never an empty
/// record. Mutation: an error read as no record -- `Ok([])`.
#[test]
fn a_store_that_does_not_open_is_an_error_and_never_an_empty_replaces_record() {
    let (_dir, paths) = profile();
    open_profile(&paths)
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("written");
    let key = interweave_human_store::store_key::key_path(&paths);
    std::fs::rename(&key, key.with_extension("moved")).expect("the key moved away");
    match at_rest::replaces_read_only(&paths, &FilesystemCustody) {
        Err(StoreError::AtRest(at_rest::AtRestRecovery::KeyMissing)) => {}
        other => panic!("no key is an error: {other:?}"),
    }
}
