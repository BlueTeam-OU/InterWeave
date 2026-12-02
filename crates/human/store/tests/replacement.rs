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
    HumanStore, Replacement, SCHEMA_VERSION, SHARE_AGAIN_CAP, StorageHealth, StoreError,
    StoreOptions,
};
use interweave_profile_config::paths::ProfilePaths;
use interweave_profile_config::{HumanClientLock, TrustBoundary};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportIdentity};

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

// ----- the share-again list -----

const PEER_A: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
const PEER_B: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";

fn peer(text: &str) -> TransportIdentity {
    TransportIdentity::parse(text).expect("canonical peer")
}

/// A route: the peer and a remote endpoint named `name`.
fn route(peer_text: &str, name: &str) -> (TransportIdentity, EndpointId) {
    (peer(peer_text), endpoint_id(name))
}

/// `n` routes on one peer, `r0` first.
fn routes(n: usize) -> Vec<(TransportIdentity, EndpointId)> {
    (0..n).map(|i| route(PEER_A, &format!("r{i}"))).collect()
}

/// A store whose record says `new` replaces `old`.
fn replaced() -> HumanStore {
    let mut store = memory();
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("the record");
    store
}

fn carried(store: &HumanStore) -> bool {
    store
        .replaces()
        .expect("read")
        .iter()
        .find(|r| r.new == endpoint_id("new"))
        .expect("the record")
        .carried
}

/// Written in the order given and read back in it, and the record is
/// carried by the same write. Mutations: `ORDER BY position DESC` -- the
/// order reversed; the `UPDATE ... carried = 1` left out -- uncarried.
#[test]
fn a_written_list_is_read_in_order_and_the_record_is_carried() {
    let mut store = replaced();
    let list = vec![route(PEER_B, "z"), route(PEER_A, "a"), route(PEER_A, "m")];
    assert!(!carried(&store), "uncarried before the list");
    store
        .write_share_again(&endpoint_id("new"), &list)
        .expect("written");
    assert_eq!(store.share_again(&endpoint_id("new")).expect("read"), list);
    assert!(carried(&store), "carried by the write");
    assert_eq!(
        store.share_again(&endpoint_id("old")).expect("read"),
        Vec::new(),
        "under the new identity, not the old"
    );
}

/// More rows than the bound are refused by their own error, nothing
/// written and the record uncarried, the store neither degraded nor in
/// recovery; the bound itself is written by the next, ordinary write.
/// Mutations: the cap check removed -- the 4,097 rows are written; the
/// check made after the rows are inserted and committed -- the refusal
/// leaves rows and the record carried.
#[test]
fn a_list_over_the_bound_is_refused_and_nothing_is_written() {
    assert_eq!(SHARE_AGAIN_CAP, 4_096);
    let mut store = replaced();
    let list = routes(SHARE_AGAIN_CAP + 1);
    let refused = store.write_share_again(&endpoint_id("new"), &list);
    assert!(
        matches!(refused, Err(StoreError::ShareAgainBound)),
        "{refused:?}"
    );
    assert!(
        !refused.expect_err("refused").needs_recovery(),
        "the bound is not recovery"
    );
    assert_eq!(store.health(), StorageHealth::Healthy, "nor degradation");
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        Vec::new(),
        "nothing written"
    );
    assert!(!carried(&store), "the record left uncarried");

    store
        .write_share_again(&endpoint_id("new"), &list[..SHARE_AGAIN_CAP])
        .expect("the bound itself is written");
    assert_eq!(store.health(), StorageHealth::Healthy);
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        list[..SHARE_AGAIN_CAP]
    );
    assert!(carried(&store));
}

/// No record naming the identity as a new one: refused, nothing written;
/// a record naming it as the OLD one does not count. Mutation: the
/// record not looked for -- the rows are written.
#[test]
fn a_list_with_no_record_naming_its_identity_is_refused() {
    let mut store = replaced();
    for id in [endpoint_id("unknown"), endpoint_id("old")] {
        let refused = store.write_share_again(&id, &routes(2));
        assert!(
            matches!(refused, Err(StoreError::NoReplacement)),
            "{refused:?}"
        );
        assert_eq!(store.share_again(&id).expect("read"), Vec::new());
    }
    assert!(!carried(&store));
}

/// The list is written once: again after it was written, again after the
/// person closed it (the record carried, no row held), and where rows are
/// held under an uncarried record. Each refusal writes nothing.
/// Mutations: the carried test dropped -- the list is written again after
/// Done; the held-rows test dropped -- the planted case is refused by the
/// key instead, as a constraint error.
#[test]
fn a_list_is_written_once() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("the record");
    store
        .write_share_again(&endpoint_id("new"), &routes(2))
        .expect("written");
    let again = store.write_share_again(&endpoint_id("new"), &[route(PEER_B, "x")]);
    assert!(
        matches!(again, Err(StoreError::ShareAgainWritten)),
        "{again:?}"
    );
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        routes(2)
    );

    assert_eq!(
        store.clear_share_again(&endpoint_id("new")).expect("Done"),
        2
    );
    let after_done = store.write_share_again(&endpoint_id("new"), &routes(1));
    assert!(
        matches!(after_done, Err(StoreError::ShareAgainWritten)),
        "{after_done:?}"
    );
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        Vec::new()
    );

    store
        .write_replaces(&endpoint_id("old-2"), &endpoint_id("new-2"))
        .expect("a second record");
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute(
            "INSERT INTO share_again (local_endpoint_id, position, peer_id, endpoint_id)
             VALUES (?1, 0, ?2, ?3)",
            [
                endpoint_id("new-2").as_str(),
                PEER_B,
                endpoint_id("held").as_str(),
            ],
        )
        .expect("a row no build writes under an uncarried record");
    let held = store.write_share_again(&endpoint_id("new-2"), &[route(PEER_A, "other")]);
    assert!(
        matches!(held, Err(StoreError::ShareAgainWritten)),
        "{held:?}"
    );
    assert_eq!(
        store.share_again(&endpoint_id("new-2")).expect("read"),
        [route(PEER_B, "held")]
    );
}

/// A route given twice is refused by the table's key: the rows before it
/// are not kept, the record stays uncarried and the store healthy.
/// Mutation: the transaction committed row by row -- the first rows stay.
#[test]
fn a_route_given_twice_is_refused_and_nothing_is_written() {
    let mut store = replaced();
    let list = vec![route(PEER_A, "a"), route(PEER_A, "b"), route(PEER_A, "a")];
    let refused = store.write_share_again(&endpoint_id("new"), &list);
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(store.health(), StorageHealth::Healthy);
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        Vec::new()
    );
    assert!(!carried(&store));
}

/// Done takes every row of the identity's list and no other identity's.
/// Mutation: the delete without its identity -- the other list goes too.
#[test]
fn clearing_the_list_takes_every_row_of_that_identity_alone() {
    let mut store = replaced();
    store
        .write_replaces(&endpoint_id("old-2"), &endpoint_id("new-2"))
        .expect("a second record");
    store
        .write_share_again(&endpoint_id("new"), &routes(3))
        .expect("written");
    store
        .write_share_again(&endpoint_id("new-2"), &routes(2))
        .expect("written");
    assert_eq!(
        store.clear_share_again(&endpoint_id("new")).expect("Done"),
        3
    );
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        Vec::new()
    );
    assert_eq!(
        store.share_again(&endpoint_id("new-2")).expect("read"),
        routes(2)
    );
}

/// The positions of a list, by SQL.
fn positions(path: &std::path::Path, identity: &EndpointId) -> Vec<(i64, String)> {
    let conn = rusqlite::Connection::open(path).expect("a second connection");
    let mut stmt = conn
        .prepare(
            "SELECT position, endpoint_id FROM share_again
              WHERE local_endpoint_id = ?1 ORDER BY position",
        )
        .expect("prepare");
    stmt.query_map([identity.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows")
}

/// The new identity's card shared on a listed route takes that row and
/// only it: the other rows keep their places. Another identity sharing
/// its own card on the same route takes nothing of the list. Mutations:
/// no delete in `mark_card_shared` -- the row stays; the delete without
/// the identity -- the other identity's share takes it; without the
/// endpoint -- every row of the peer goes.
#[test]
fn sharing_the_card_on_a_listed_route_takes_that_row_alone() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("the record");
    store
        .write_share_again(&endpoint_id("new"), &routes(3))
        .expect("written");
    let (peer_a, r1) = route(PEER_A, "r1");

    store
        .mark_card_shared(&peer_a, &r1, 5_000)
        .expect("the first identity's own card");
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        routes(3),
        "another identity's share takes nothing"
    );

    let mut new = store.handle_speaking_as(endpoint_id("new"));
    new.mark_card_shared(&peer_a, &r1, 5_001)
        .expect("the new card shared");
    assert_eq!(
        positions(&path, &endpoint_id("new")),
        [
            (0, endpoint_id("r0").as_str().to_owned()),
            (2, endpoint_id("r2").as_str().to_owned()),
        ],
        "the shared route's row alone gone, the others in their places"
    );
    assert_eq!(new.card_shared_at(&peer_a, &r1).expect("read"), Some(5_001));
}

/// The mark and the row's delete are one transaction: a delete refused (a
/// planted trigger) leaves the index as it was. Mutation: the delete made
/// after the mark's commit -- the mark is kept.
#[test]
fn a_mark_refused_at_the_share_again_delete_keeps_the_index_as_it_was() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("the record");
    store
        .write_share_again(&endpoint_id("new"), &routes(2))
        .expect("written");
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute_batch(
            "CREATE TRIGGER planted_refusal BEFORE DELETE ON share_again
             BEGIN SELECT RAISE(ABORT, 'planted'); END;",
        )
        .expect("planted");
    let mut new = store.handle_speaking_as(endpoint_id("new"));
    let (peer_a, r0) = route(PEER_A, "r0");
    let refused = new.mark_card_shared(&peer_a, &r0, 5_000);
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(new.card_shared_at(&peer_a, &r0).expect("read"), None);
    assert_eq!(
        new.share_again(&endpoint_id("new")).expect("read"),
        routes(2)
    );
}

// ----- the count and the candidates -----

/// A conversation-index row written by SQL, as no share writes it: a
/// channel row, or a direct row with no share recorded.
fn index_row(
    path: &std::path::Path,
    identity: &str,
    conversation: &str,
    endpoint: Option<&str>,
    channel: Option<&str>,
    shared_at: Option<i64>,
) {
    rusqlite::Connection::open(path)
        .expect("a second connection")
        .execute(
            "INSERT INTO conversation_index
                 (conversation_id, local_endpoint_id, peer_id, endpoint_id, channel_id,
                  card_shared_at, last_activity)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 9999)",
            rusqlite::params![
                conversation,
                endpoint_id(identity).as_str(),
                PEER_A,
                endpoint.map(|e| endpoint_id(e).as_str().to_owned()),
                channel,
                shared_at
            ],
        )
        .expect("an index row");
}

/// A remote route.
type Route = (TransportIdentity, EndpointId);
/// A route the client holds a card queued on, and its time.
type Pending = (TransportIdentity, EndpointId, u64);

/// The old identity's shares and the client's pending routes, mixed with
/// every row the predicate must leave out: a channel row with a share
/// time (with and without an endpoint), a direct row with no share
/// recorded, another identity's share, a route both shared and pending
/// (its later time wins whichever it is), and a route pending twice.
/// Answers the store, the pending routes and the candidates in the order
/// the predicate must give.
fn fixture(path: &std::path::Path) -> (HumanStore, Vec<Pending>, Vec<Route>) {
    let store = open(path);
    let mut old = store.handle_speaking_as(endpoint_id("old"));
    for (p, e, at) in [
        (PEER_A, "r1", 100),
        (PEER_A, "r3", 100),
        (PEER_B, "r4", 100),
        (PEER_A, "r2", 300),
        (PEER_B, "r1", 200),
    ] {
        let (peer, endpoint) = route(p, e);
        old.mark_card_shared(&peer, &endpoint, at)
            .expect("a share recorded");
    }
    let mut other = store.handle_speaking_as(endpoint_id("other"));
    let (peer_a, r7) = route(PEER_A, "r7");
    other
        .mark_card_shared(&peer_a, &r7, 700)
        .expect("another identity's share");
    index_row(path, "old", "channel:team", None, Some("team"), Some(500));
    index_row(
        path,
        "old",
        "channel:team:r8",
        Some("r8"),
        Some("team"),
        Some(600),
    );
    index_row(path, "old", "direct:r9", Some("r9"), None, None);

    let pending = vec![
        (peer(PEER_A), endpoint_id("r2"), 50),
        (peer(PEER_B), endpoint_id("r1"), 900),
        (peer(PEER_B), endpoint_id("r5"), 250),
        (peer(PEER_B), endpoint_id("r5"), 260),
    ];

    // The three at 100, by peer and then endpoint as their texts sort.
    let mut tied = vec![
        route(PEER_A, "r1"),
        route(PEER_A, "r3"),
        route(PEER_B, "r4"),
    ];
    tied.sort_by(|a, b| (a.0.as_str(), a.1.as_str()).cmp(&(b.0.as_str(), b.1.as_str())));
    let mut expected = vec![
        route(PEER_B, "r1"),
        route(PEER_A, "r2"),
        route(PEER_B, "r5"),
    ];
    expected.extend(tied);
    (store, pending, expected)
}

/// The count is the length of the candidates with no bound, on the mixed
/// fixture, and each route is counted once. Mutations: `UNION ALL` kept
/// without the GROUP BY -- the duplicates counted twice; the
/// `channel_id IS NULL` or `card_shared_at IS NOT NULL` or identity
/// condition dropped -- a row left out is counted.
#[test]
fn the_count_is_the_length_of_the_unbounded_candidates() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (store, pending, expected) = fixture(&path);
    let old = endpoint_id("old");
    let all = store
        .share_again_candidates(&old, &pending, usize::MAX)
        .expect("the candidates");
    assert_eq!(all.len(), expected.len(), "{all:?}");
    assert_eq!(
        store
            .share_again_matches(&old, &pending)
            .expect("the count"),
        u64::try_from(all.len()).expect("small"),
        "the count and the list agree"
    );
    assert_eq!(
        store.share_again_matches(&old, &[]).expect("no pending"),
        5,
        "the five shared routes alone"
    );
    assert_eq!(
        store
            .share_again_matches(&endpoint_id("nobody"), &[])
            .expect("an identity with nothing"),
        0
    );
}

/// The latest time of a route first, then by peer and endpoint; a limit
/// takes the first rows. Mutations: `MAX(at)` as `MIN(at)` -- the shared
/// and pending route `(B, r1)` falls back; the tie order dropped -- the
/// three at one time in the order SQLite meets them.
#[test]
fn candidates_are_ordered_by_the_latest_share_then_by_route() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (store, pending, expected) = fixture(&path);
    let old = endpoint_id("old");
    assert_eq!(
        store
            .share_again_candidates(&old, &pending, usize::MAX)
            .expect("the candidates"),
        expected
    );
    assert_eq!(
        store
            .share_again_candidates(&old, &pending, 2)
            .expect("two"),
        expected[..2]
    );
    assert_eq!(
        store
            .share_again_candidates(&old, &pending, 0)
            .expect("none"),
        Vec::new()
    );
}

/// The candidates at the bound are what the list takes: written for the
/// new identity, they are the list read back.
#[test]
fn the_candidates_at_the_bound_are_written_as_the_list() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut store, pending, expected) = fixture(&path);
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("the record");
    let list = store
        .share_again_candidates(&endpoint_id("old"), &pending, SHARE_AGAIN_CAP)
        .expect("the candidates");
    store
        .write_share_again(&endpoint_id("new"), &list)
        .expect("written");
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        expected
    );
}
