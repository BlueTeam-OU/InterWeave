// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A replacement's two records (schema v16, the replaces record's second
//! mark v17; STATE.md's replacement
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
    Carried, HumanStore, Replacement, SCHEMA_VERSION, SHARE_AGAIN_CAP, StorageHealth, StoreError,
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

// ----- schemas v16 and v17 -----

/// A store at v15 opens at this build's version with both tables, empty, and keeps the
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
    assert_eq!(version(&path), SCHEMA_VERSION);
    assert_eq!(count(&path, "replaces"), 0, "no row written");
    assert_eq!(count(&path, "share_again"), 0, "no row written");
    assert_eq!(
        store.pending_adds().expect("read"),
        [endpoint_id("pending")],
        "the row v15 held is kept"
    );
}

/// A store already at this build's version is opened as it is: the same
/// schema text and the same replaces rows. Mutation: `migrate` running
/// `migration_17` at that version -- the open fails, the column already
/// existing.
#[test]
fn a_store_at_this_builds_version_opens_unchanged() {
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
    assert_eq!(version(&path), SCHEMA_VERSION);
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

/// A store at v16 opens at this build's version with every row it held, each with the
/// second mark unset, and its first mark as it was. Mutations:
/// `run_migrations` without `migration_17` -- the open is refused, "column
/// `turned_off`" missing; the column's `DEFAULT 1` -- the rows read marked.
#[test]
fn a_v16_store_gains_the_second_mark_unset_and_keeps_its_records() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    drop(open(&path));
    let conn = rusqlite::Connection::open(&path).expect("a second connection");
    conn.execute_batch(common::UNDO_V17).expect("back to v16");
    conn.execute(
        "INSERT INTO replaces (old_endpoint_id, new_endpoint_id, carried) VALUES (?1, ?2, 1)",
        [endpoint_id("old").as_str(), endpoint_id("new").as_str()],
    )
    .expect("a carried row v16 holds");
    conn.execute(
        "INSERT INTO replaces (old_endpoint_id, new_endpoint_id) VALUES (?1, ?2)",
        [endpoint_id("b-old").as_str(), endpoint_id("b-new").as_str()],
    )
    .expect("an uncarried row v16 holds");
    drop(conn);
    assert_eq!(version(&path), 16);

    let store = open(&path);
    assert_eq!(version(&path), SCHEMA_VERSION);
    assert_eq!(
        store.replaces().expect("read"),
        [
            replacement("old", "new", true),
            replacement("b-old", "b-new", false)
        ],
        "both rows kept, the second mark unset on each"
    );
}

/// The second mark holds 0 or 1 and nothing else: a 2 written by hand is
/// refused by the table. Mutation: the column's `CHECK` dropped -- the
/// write is accepted.
#[test]
fn the_second_mark_holds_zero_or_one_and_nothing_else() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    drop(open(&path));
    let refused = rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute(
            "INSERT INTO replaces (old_endpoint_id, new_endpoint_id, turned_off) \
             VALUES (?1, ?2, 2)",
            [endpoint_id("old").as_str(), endpoint_id("new").as_str()],
        );
    assert!(refused.is_err(), "a mark of 2 is refused: {refused:?}");
}

/// A v16 file read read-only, before any open migrated it, reads each row
/// with the second mark unset, as migration 17 would write it, and is left
/// at v16. Mutation: the read selecting `turned_off` unconditionally --
/// `no such column: turned_off`.
#[test]
fn a_v16_store_read_only_reads_the_second_mark_unset() {
    let (_dir, paths) = profile();
    let mut store = open_profile(&paths);
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("written");
    drop(store);
    at_rest::open_writable_for_tests(&paths, &FilesystemCustody)
        .expect("a writer")
        .execute_batch(common::UNDO_V17)
        .expect("back to v16");
    assert_eq!(
        at_rest::replaces_read_only(&paths, &FilesystemCustody).expect("a v16 store"),
        [replacement("old", "new", false)]
    );
    let version: i64 = at_rest::open_read_only(&paths, &FilesystemCustody)
        .expect("a reader")
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("the version");
    assert_eq!(version, 16, "left at v16");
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
        turned_off: false,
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

// ----- the second mark -----

fn marked(store: &HumanStore, old: &str) -> bool {
    store
        .replaces()
        .expect("read")
        .iter()
        .find(|r| r.old == endpoint_id(old))
        .expect("the record")
        .turned_off
}

/// Written unset; set by `mark_turned_off` on its row alone, the ids and
/// the first mark as they were; marking again is accepted and changes
/// nothing; the same pair written again leaves it set. Mutations: the
/// `INSERT` writing 1 -- set before the call; the `UPDATE` by no row --
/// still unset; `write_replaces` of the same pair resetting it -- unset
/// after the write.
#[test]
fn the_second_mark_is_set_by_its_call_alone() {
    let mut store = memory();
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("written");
    store
        .write_replaces(&endpoint_id("b-old"), &endpoint_id("b-new"))
        .expect("written");
    assert!(!marked(&store, "old"), "written unset");

    store.mark_turned_off(&endpoint_id("old")).expect("marked");
    let mut want = replacement("old", "new", false);
    want.turned_off = true;
    assert_eq!(
        store.replaces().expect("read"),
        [want.clone(), replacement("b-old", "b-new", false)],
        "that row alone, nothing else of it changed"
    );
    store
        .mark_turned_off(&endpoint_id("old"))
        .expect("marked again");
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("the same pair again");
    assert_eq!(
        store.replaces().expect("read"),
        [want, replacement("b-old", "b-new", false)],
        "still set, still one row"
    );
    assert_eq!(store.health(), StorageHealth::Healthy);
}

/// A mark for an old identity no row names -- an unknown id, and the new
/// id of a row -- is refused by its own error and writes no row: the mark
/// is never an upsert. Mutation: `INSERT OR REPLACE` in place of the
/// `UPDATE` -- a row is written.
#[test]
fn marking_a_record_no_row_names_writes_nothing() {
    let mut store = replaced();
    for asked in ["nobody", "new"] {
        assert!(
            matches!(
                store.mark_turned_off(&endpoint_id(asked)),
                Err(StoreError::NoReplacement)
            ),
            "{asked}: refused"
        );
    }
    assert_eq!(
        store.replaces().expect("read"),
        [replacement("old", "new", false)],
        "no row written, the row there unmarked"
    );
    assert_eq!(store.health(), StorageHealth::Healthy, "not degraded");
}

/// A carry sets the first mark and leaves the second as it was, set or
/// unset. Mutation: the carry's `UPDATE` also setting `turned_off` -- the
/// unset row reads marked.
#[test]
fn a_carry_leaves_the_second_mark_as_it_was() {
    let mut store = replaced();
    store
        .write_replaces(&endpoint_id("b-old"), &endpoint_id("b-new"))
        .expect("written");
    store
        .mark_turned_off(&endpoint_id("b-old"))
        .expect("marked");
    carry_list(&mut store, "old", "new", &[route(PEER_A, "a")]).expect("carried");
    carry_list(&mut store, "b-old", "b-new", &[route(PEER_B, "b")]).expect("carried");
    assert!(carried(&store), "the first mark set");
    assert!(!marked(&store, "old"), "an unset second mark stays unset");
    assert!(marked(&store, "b-old"), "a set second mark stays set");
}

/// A store that refuses writes refuses the mark and leaves the row
/// unmarked. Mutation: the error swallowed as `Ok` -- the call answers
/// success with the row unmarked.
#[test]
fn a_store_refusing_writes_refuses_the_mark() {
    let mut store = replaced();
    store.refuse_writes().expect("the hook runs");
    assert!(
        store.mark_turned_off(&endpoint_id("old")).is_err(),
        "refused"
    );
    assert!(!marked(&store, "old"), "the row unmarked");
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

/// `list` as routes the client holds a card queued on, at times that put
/// them in that order, the first the latest: what makes a carry of an
/// old identity with no share of its own write exactly `list`.
fn pending_in_order(list: &[Route]) -> Vec<Pending> {
    let n = u64::try_from(list.len()).expect("small");
    (0_u64..)
        .zip(list)
        .map(|(i, (peer, endpoint))| (peer.clone(), endpoint.clone(), 1_000 + 10 * (n - i)))
        .collect()
}

/// Carry `old` to `new` with `list` as its only candidates, `told` 0.
fn carry_list(
    store: &mut HumanStore,
    old: &str,
    new: &str,
    list: &[Route],
) -> Result<Carried, StoreError> {
    store.carry(
        &endpoint_id(old),
        &endpoint_id(new),
        &pending_in_order(list),
        0,
    )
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
    assert_eq!(
        carry_list(&mut store, "old", "new", &list).expect("written"),
        Carried::Written { listed: 3, left: 0 }
    );
    assert_eq!(store.share_again(&endpoint_id("new")).expect("read"), list);
    assert!(carried(&store), "carried by the write");
    assert_eq!(
        store.share_again(&endpoint_id("old")).expect("read"),
        Vec::new(),
        "under the new identity, not the old"
    );
}

/// No row naming the two ids together: refused, nothing written -- no
/// list and no contact under either id -- for an unknown new id, for a
/// record naming the new id with another old one, and for the record's
/// two ids the wrong way round. Mutation: the record looked for by the
/// new id alone -- the second case is written.
#[test]
fn a_carry_needs_the_record_naming_both_ids() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut store, pending, _) = fixture(&path);
    contacts_fixture(&path, "old");
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("the record");
    for (old, new) in [("old", "unknown"), ("unknown", "new"), ("new", "old")] {
        let refused = store.carry(&endpoint_id(old), &endpoint_id(new), &pending, 0);
        assert!(
            matches!(refused, Err(StoreError::NoReplacement)),
            "{old} -> {new}: {refused:?}"
        );
        for id in [old, new] {
            assert_eq!(
                store.share_again(&endpoint_id(id)).expect("read"),
                Vec::new()
            );
        }
        assert_eq!(rows_under(&path, "contacts", "new"), 0, "no contact copied");
        assert_eq!(rows_under(&path, "contacts", "unknown"), 0);
    }
    assert!(!carried(&store));
}

/// The list is written once: again after it was written, again after the
/// person closed it (the record carried, no row held), and where rows are
/// held under an uncarried record. Each refusal writes nothing, contacts
/// included. Mutations: the carried test dropped -- the list is written
/// again after Done; the held-rows test dropped -- the planted case is
/// refused by the key instead, as a constraint error.
#[test]
fn a_list_is_written_once() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    contacts_fixture(&path, "old");
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("the record");
    carry_list(&mut store, "old", "new", &routes(2)).expect("written");
    let copied = rows_under(&path, "contacts", "new");
    assert_eq!(copied, 3, "the three contacts copied once");
    let again = carry_list(&mut store, "old", "new", &[route(PEER_B, "x")]);
    assert!(
        matches!(again, Err(StoreError::ShareAgainWritten)),
        "{again:?}"
    );
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        routes(2)
    );
    assert_eq!(
        rows_under(&path, "contacts", "new"),
        copied,
        "not copied twice"
    );

    assert_eq!(
        store.clear_share_again(&endpoint_id("new")).expect("Done"),
        2
    );
    let after_done = carry_list(&mut store, "old", "new", &routes(1));
    assert!(
        matches!(after_done, Err(StoreError::ShareAgainWritten)),
        "{after_done:?}"
    );
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        Vec::new()
    );
    assert_eq!(
        rows_under(&path, "contacts", "new"),
        copied,
        "not copied twice"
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
    let held = carry_list(&mut store, "old-2", "new-2", &[route(PEER_A, "other")]);
    assert!(
        matches!(held, Err(StoreError::ShareAgainWritten)),
        "{held:?}"
    );
    assert_eq!(
        store.share_again(&endpoint_id("new-2")).expect("read"),
        [route(PEER_B, "held")]
    );
}

/// Done takes every row of the identity's list and no other identity's.
/// Mutation: the delete without its identity -- the other list goes too.
#[test]
fn clearing_the_list_takes_every_row_of_that_identity_alone() {
    let mut store = replaced();
    store
        .write_replaces(&endpoint_id("old-2"), &endpoint_id("new-2"))
        .expect("a second record");
    carry_list(&mut store, "old", "new", &routes(3)).expect("written");
    carry_list(&mut store, "old-2", "new-2", &routes(2)).expect("written");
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
    carry_list(&mut store, "old", "new", &routes(3)).expect("written");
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
    carry_list(&mut store, "old", "new", &routes(2)).expect("written");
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

/// The candidates at the bound are what the carry writes: the old
/// identity's shares and the pending routes, each once, in the
/// candidates' order. Mutation: the carry's list read by another order
/// -- the list read back differs.
#[test]
fn the_candidates_at_the_bound_are_what_the_carry_writes() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut store, pending, expected) = fixture(&path);
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("the record");
    assert_eq!(
        store
            .share_again_candidates(&endpoint_id("old"), &pending, SHARE_AGAIN_CAP)
            .expect("the candidates"),
        expected
    );
    assert_eq!(
        store
            .carry(&endpoint_id("old"), &endpoint_id("new"), &pending, 0)
            .expect("carried"),
        Carried::Written {
            listed: u64::try_from(expected.len()).expect("small"),
            left: 0
        }
    );
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        expected
    );
}

// ----- the carry: the list, the copy of contacts and the mark -----

/// TEST-ONLY bytes standing in for a photo and a route's identity key.
const ADA_PHOTO: &[u8] = b"\x89PNG TEST-ONLY photo of Ada";
const GRACE_PHOTO: &[u8] = b"\x89PNG TEST-ONLY photo of Grace";

/// How many rows of `table` are under `identity`.
fn rows_under(path: &std::path::Path, table: &str, identity: &str) -> i64 {
    rusqlite::Connection::open(path)
        .expect("a connection")
        .query_row(
            &format!("SELECT COUNT(*) FROM {table} WHERE local_endpoint_id = ?1"),
            [endpoint_id(identity).as_str()],
            |r| r.get(0),
        )
        .expect("a count")
}

/// Three contacts of `identity`, every column set where the column can
/// be: Ada with a photo, notes and two routes of different peers, Grace
/// with a photo and one route, Linus with no photo and one route. Ids
/// are `<identity>-ada` and so on. Its routes are `ada-phone` (A),
/// `ada-laptop` (B), `grace` (A) and `linus` (B).
fn contacts_fixture(path: &std::path::Path, identity: &str) {
    let conn = rusqlite::Connection::open(path).expect("a second connection");
    let local = endpoint_id(identity);
    for (id, name, notes, photo, source, at) in [
        (
            "ada",
            "Ada Lovelace",
            Some("met at the engine"),
            Some(ADA_PHOTO),
            "card",
            1_100_i64,
        ),
        (
            "grace",
            "Grace Hopper",
            Some("COBOL"),
            Some(GRACE_PHOTO),
            "person",
            1_200,
        ),
        ("linus", "Linus Old", None, None, "card", 1_300),
    ] {
        conn.execute(
            "INSERT INTO contacts
                 (contact_id, local_endpoint_id, display_name, notes, created_at, updated_at,
                  name_source, name_at, photo_source, photo_at, photo, name_key, shape_key,
                  compat_shape_key)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            rusqlite::params![
                format!("{identity}-{id}"),
                local.as_str(),
                name,
                notes,
                at,
                at + 50,
                source,
                at + 1,
                photo.map(|_| source),
                photo.map(|_| at + 2),
                photo,
                format!("case:{name}"),
                format!("shape:{name}"),
                format!("compat:{name}"),
            ],
        )
        .expect("a contact");
    }
    for (contact, peer_text, endpoint, key, label, note, seen) in [
        (
            "ada",
            PEER_A,
            "ada-phone",
            Some([1_u8; 32]),
            Some("phone"),
            Some("met in person"),
            Some(5_000_i64),
        ),
        (
            "ada",
            PEER_B,
            "ada-laptop",
            Some([2_u8; 32]),
            Some("laptop"),
            None,
            Some(6_000),
        ),
        (
            "grace",
            PEER_A,
            "grace",
            Some([3_u8; 32]),
            None,
            Some("checked by call"),
            None,
        ),
        ("linus", PEER_B, "linus", None, None, None, Some(7_000)),
    ] {
        conn.execute(
            "INSERT INTO contact_routes
                 (contact_id, local_endpoint_id, peer_id, endpoint_id, identity_key,
                  device_label, verification_note, last_seen)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                format!("{identity}-{contact}"),
                local.as_str(),
                peer_text,
                endpoint_id(endpoint).as_str(),
                key.map(|k| k.to_vec()),
                label,
                note,
                seen
            ],
        )
        .expect("a route");
    }
}

/// One row as read: every column named, the ids left out where `skip`
/// names them.
type Row = Vec<(String, rusqlite::types::Value)>;

/// The rows `sql` reads with `params`, every column, `skip` left out.
fn read_rows(path: &std::path::Path, sql: &str, params: &[&str], skip: &[&str]) -> Vec<Row> {
    let conn = rusqlite::Connection::open(path).expect("a second connection");
    let mut stmt = conn.prepare(sql).expect("prepare");
    let columns: Vec<String> = stmt.column_names().map(str::to_owned).collect();
    stmt.query_map(rusqlite::params_from_iter(params), |r| {
        columns
            .iter()
            .enumerate()
            .filter(|(_, c)| !skip.contains(&c.as_str()))
            .map(|(i, c)| Ok((c.clone(), r.get::<_, rusqlite::types::Value>(i)?)))
            .collect::<rusqlite::Result<Row>>()
    })
    .expect("query")
    .collect::<Result<_, _>>()
    .expect("rows")
}

/// Every row of `identity` in the tables a carry reads or writes, all
/// columns, in a fixed order.
fn snapshot(path: &std::path::Path, identity: &str) -> Vec<Vec<Row>> {
    let id = endpoint_id(identity);
    [
        "SELECT * FROM contacts WHERE local_endpoint_id = ?1 ORDER BY contact_id",
        "SELECT * FROM contact_routes WHERE local_endpoint_id = ?1
          ORDER BY contact_id, peer_id, endpoint_id",
        "SELECT * FROM conversation_index WHERE local_endpoint_id = ?1 ORDER BY conversation_id",
        "SELECT * FROM share_again WHERE local_endpoint_id = ?1 ORDER BY position",
    ]
    .iter()
    .map(|sql| read_rows(path, sql, &[id.as_str()], &[]))
    .collect()
}

/// The contact under `identity` that holds the route `(peer, endpoint)`.
fn holder(
    path: &std::path::Path,
    identity: &str,
    peer_text: &str,
    endpoint: &str,
) -> Option<String> {
    use rusqlite::OptionalExtension as _;
    rusqlite::Connection::open(path)
        .expect("a connection")
        .query_row(
            "SELECT contact_id FROM contact_routes
              WHERE local_endpoint_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3",
            [
                endpoint_id(identity).as_str(),
                peer_text,
                endpoint_id(endpoint).as_str(),
            ],
            |r| r.get(0),
        )
        .optional()
        .expect("a lookup")
}

/// A store at the moment of a replacement: the old identity's shares and
/// pending routes (`fixture`), its three contacts, a bystander identity's
/// contacts, and the record `old` -> `new`.
fn carry_fixture(path: &std::path::Path) -> (HumanStore, Vec<Pending>, Vec<Route>) {
    let (mut store, pending, expected) = fixture(path);
    contacts_fixture(path, "old");
    contacts_fixture(path, "bystander");
    store
        .write_replaces(&endpoint_id("old"), &endpoint_id("new"))
        .expect("the record");
    (store, pending, expected)
}

/// One carry writes the list, the copy of contacts and the mark. No
/// conversation-index row is written under the new identity. Mutation:
/// the copy left out -- no contact under the new identity.
#[test]
fn a_carry_writes_the_list_the_contacts_and_the_mark_in_one_go() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut store, pending, expected) = carry_fixture(&path);
    assert!(!carried(&store));
    assert_eq!(
        store
            .carry(&endpoint_id("old"), &endpoint_id("new"), &pending, 0)
            .expect("carried"),
        Carried::Written {
            listed: u64::try_from(expected.len()).expect("small"),
            left: 0
        }
    );
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        expected
    );
    assert_eq!(rows_under(&path, "contacts", "new"), 3);
    assert_eq!(rows_under(&path, "contact_routes", "new"), 4);
    assert!(carried(&store));
    assert_eq!(
        rows_under(&path, "conversation_index", "new"),
        4,
        "no conversation copied: one bare index row per copied route alone \
         (every_copied_route_is_indexed_under_the_new_identity)"
    );
    let new = store.handle_speaking_as(endpoint_id("new"));
    let mut names: Vec<String> = new
        .contacts()
        .expect("the new identity's contacts")
        .iter()
        .map(|c| c.display_name.clone())
        .collect();
    names.sort();
    assert_eq!(names, ["Ada Lovelace", "Grace Hopper", "Linus Old"]);
}

/// Each copy takes a fresh id and carries every other column of its
/// contact and of each route as stored, photos and notes included. The
/// columns are named, so a column added later fails here until the copy
/// decides about it. Mutations: a column left out of the copy's INSERT
/// -- its value differs; the old id reused -- the primary key refuses
/// the carry.
#[test]
fn copied_contacts_take_new_ids_and_every_column_but_the_ids() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut store, pending, _) = carry_fixture(&path);
    store
        .carry(&endpoint_id("old"), &endpoint_id("new"), &pending, 0)
        .expect("carried");

    let columns = |table: &str| -> Vec<String> {
        let conn = rusqlite::Connection::open(&path).expect("a connection");
        let mut stmt = conn
            .prepare(&format!(
                "SELECT name FROM pragma_table_info('{table}') ORDER BY name"
            ))
            .expect("prepare");
        stmt.query_map([], |r| r.get(0))
            .expect("query")
            .collect::<Result<_, _>>()
            .expect("names")
    };
    assert_eq!(
        columns("contacts"),
        [
            "compat_shape_key",
            "contact_id",
            "created_at",
            "display_name",
            "local_endpoint_id",
            "name_at",
            "name_key",
            "name_source",
            "notes",
            "photo",
            "photo_at",
            "photo_source",
            "shape_key",
            "updated_at",
        ],
        "a new column of contacts: decide whether the carry copies it"
    );
    assert_eq!(
        columns("contact_routes"),
        [
            "contact_id",
            "device_label",
            "endpoint_id",
            "identity_key",
            "last_seen",
            "local_endpoint_id",
            "peer_id",
            "verification_note",
        ],
        "a new column of contact_routes: decide whether the carry copies it"
    );

    let ids = ["contact_id", "local_endpoint_id"];
    let old_id = endpoint_id("old");
    let new_id = endpoint_id("new");
    for (contact, peer_text, endpoint) in [
        ("ada", PEER_A, "ada-phone"),
        ("grace", PEER_A, "grace"),
        ("linus", PEER_B, "linus"),
    ] {
        let original = format!("old-{contact}");
        let copy = holder(&path, "new", peer_text, endpoint).expect("copied");
        assert_ne!(copy, original, "a fresh id");
        let contact_sql = "SELECT * FROM contacts WHERE contact_id = ?1 AND local_endpoint_id = ?2";
        let routes_sql = "SELECT * FROM contact_routes
                           WHERE contact_id = ?1 AND local_endpoint_id = ?2
                           ORDER BY peer_id, endpoint_id";
        let before = read_rows(
            &path,
            contact_sql,
            &[original.as_str(), old_id.as_str()],
            &ids,
        );
        assert_eq!(before.len(), 1);
        assert_eq!(
            read_rows(&path, contact_sql, &[copy.as_str(), new_id.as_str()], &ids),
            before,
            "{contact}: every column but the ids"
        );
        assert_eq!(
            read_rows(&path, routes_sql, &[copy.as_str(), new_id.as_str()], &ids),
            read_rows(
                &path,
                routes_sql,
                &[original.as_str(), old_id.as_str()],
                &ids
            ),
            "{contact}: every route, every column but the ids"
        );
    }
    assert_eq!(
        holder(&path, "new", PEER_B, "ada-laptop"),
        holder(&path, "new", PEER_A, "ada-phone"),
        "Ada's two routes under one copy"
    );
    let new = store.handle_speaking_as(new_id);
    let ada = holder(&path, "new", PEER_A, "ada-phone").expect("copied");
    assert_eq!(
        new.contact_photo(&ada).expect("read"),
        Some(ADA_PHOTO.to_vec())
    );
}

/// The old identity's rows and a bystander's are as they were: the
/// carry writes under the new identity alone. Mutation: the copy made
/// as an UPDATE of the old rows -- the old rows move.
#[test]
fn a_carry_leaves_the_old_identitys_rows_as_they_were() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut store, pending, _) = carry_fixture(&path);
    let old = snapshot(&path, "old");
    let bystander = snapshot(&path, "bystander");
    assert!(!old[0].is_empty() && !old[2].is_empty(), "rows to keep");
    store
        .carry(&endpoint_id("old"), &endpoint_id("new"), &pending, 0)
        .expect("carried");
    assert_eq!(snapshot(&path, "old"), old);
    assert_eq!(snapshot(&path, "bystander"), bystander);
}

/// A route the new identity already holds is not copied and its own row
/// is kept as it was; a contact with no route left to copy is not
/// created; one with a route left is created with that route alone.
/// Mutation: the skip dropped -- the table's key refuses the carry.
#[test]
fn a_route_the_new_identity_holds_is_not_copied_and_its_row_is_kept() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut store, pending, _) = carry_fixture(&path);
    let new_id = endpoint_id("new");
    {
        let conn = rusqlite::Connection::open(&path).expect("a second connection");
        for (contact, name, peer_text, endpoint) in [
            (
                "own-linus",
                "Linus (the new identity's own)",
                PEER_B,
                "linus",
            ),
            (
                "own-ada",
                "Ada (the new identity's own)",
                PEER_A,
                "ada-phone",
            ),
        ] {
            conn.execute(
                "INSERT INTO contacts
                     (contact_id, local_endpoint_id, display_name, notes, created_at, updated_at)
                 VALUES (?1, ?2, ?3, 'its own', 9, 9)",
                rusqlite::params![contact, new_id.as_str(), name],
            )
            .expect("the new identity's own contact");
            conn.execute(
                "INSERT INTO contact_routes
                     (contact_id, local_endpoint_id, peer_id, endpoint_id, device_label)
                 VALUES (?1, ?2, ?3, ?4, 'its own')",
                rusqlite::params![
                    contact,
                    new_id.as_str(),
                    peer_text,
                    endpoint_id(endpoint).as_str()
                ],
            )
            .expect("its route");
        }
    }
    let own = snapshot(&path, "new");

    store
        .carry(&endpoint_id("old"), &new_id, &pending, 0)
        .expect("carried");

    assert_eq!(
        holder(&path, "new", PEER_B, "linus").as_deref(),
        Some("own-linus"),
        "the held route stays the new identity's own"
    );
    assert_eq!(
        holder(&path, "new", PEER_A, "ada-phone").as_deref(),
        Some("own-ada")
    );
    let ada = holder(&path, "new", PEER_B, "ada-laptop").expect("Ada copied by her other route");
    assert!(!ada.starts_with("own-") && ada != "old-ada");
    assert_eq!(
        read_rows(
            &path,
            "SELECT endpoint_id FROM contact_routes WHERE contact_id = ?1",
            &[ada.as_str()],
            &[]
        )
        .len(),
        1,
        "the copy holds the route not held, alone"
    );
    let after = snapshot(&path, "new");
    for row in &own[0] {
        assert!(
            after[0].contains(row),
            "own contact kept as it was: {row:?}"
        );
    }
    for row in &own[1] {
        assert!(after[1].contains(row), "own route kept as it was: {row:?}");
    }
    let linus_copies = read_rows(
        &path,
        "SELECT contact_id FROM contacts WHERE local_endpoint_id = ?1 AND display_name = 'Linus Old'",
        &[new_id.as_str()],
        &[],
    );
    assert!(linus_copies.is_empty(), "no route left, no copy");
    assert_eq!(
        rows_under(&path, "contacts", "new"),
        4,
        "two own, Ada and Grace copied"
    );
}

/// `n` pending routes on one peer, the first the latest, none of them a
/// route `fixture` shares.
fn many_pending(n: usize) -> Vec<Pending> {
    let list: Vec<Route> = (0..n).map(|i| route(PEER_A, &format!("p{i}"))).collect();
    pending_in_order(&list)
}

/// More match than the list holds and than the confirmation told:
/// nothing is written -- no list, no contact, the record uncarried --
/// and the answer is the new count; the store healthy. Exactly the
/// bound is no growth. Mutations: the Grew check removed -- the first
/// 4,096 and the contacts are written; `matching > told` alone -- the
/// bound itself with `told` 0 is refused.
#[test]
fn a_carry_that_grew_past_the_bound_and_the_count_told_writes_nothing() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut store, _, _) = carry_fixture(&path);
    let mut pending = many_pending(SHARE_AGAIN_CAP + 1);
    let matching = store
        .share_again_matches(&endpoint_id("old"), &pending)
        .expect("the count");
    assert!(matching > u64::try_from(SHARE_AGAIN_CAP).expect("fits"));
    for told in [
        0,
        u64::try_from(SHARE_AGAIN_CAP).expect("fits"),
        matching - 1,
    ] {
        assert_eq!(
            store
                .carry(&endpoint_id("old"), &endpoint_id("new"), &pending, told)
                .expect("an answer"),
            Carried::Grew { matching },
            "told {told}"
        );
        assert_eq!(
            store.share_again(&endpoint_id("new")).expect("read"),
            Vec::new()
        );
        assert_eq!(rows_under(&path, "contacts", "new"), 0);
        assert_eq!(rows_under(&path, "contact_routes", "new"), 0);
        assert!(!carried(&store));
        assert_eq!(store.health(), StorageHealth::Healthy);
    }

    // Exactly the bound, told nothing: written whole.
    let shared = usize::try_from(
        store
            .share_again_matches(&endpoint_id("old"), &[])
            .expect("the old identity's own shares"),
    )
    .expect("small");
    pending.truncate(SHARE_AGAIN_CAP - shared);
    assert_eq!(
        store
            .carry(&endpoint_id("old"), &endpoint_id("new"), &pending, 0)
            .expect("written"),
        Carried::Written {
            listed: u64::try_from(SHARE_AGAIN_CAP).expect("fits"),
            left: 0
        }
    );
}

/// More match than the bound but no more than the confirmation told: the
/// first 4,096 candidates are written, with the contacts and the mark,
/// and the answer says how many were left out. Mutation: the list read
/// without its limit -- the insert refuses 4,097 rows.
#[test]
fn a_carry_past_the_bound_within_the_count_told_writes_the_first_4096() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (store, _, _) = carry_fixture(&path);
    let pending = many_pending(SHARE_AGAIN_CAP + 1);
    let old = endpoint_id("old");
    let matching = store
        .share_again_matches(&old, &pending)
        .expect("the count");
    let first = store
        .share_again_candidates(&old, &pending, SHARE_AGAIN_CAP)
        .expect("the first 4,096");
    for told in [matching, matching + 10] {
        let dir = common::private_tempdir();
        let path = path_in(&dir);
        let (mut store, _, _) = carry_fixture(&path);
        assert_eq!(
            store
                .carry(&old, &endpoint_id("new"), &pending, told)
                .expect("written"),
            Carried::Written {
                listed: u64::try_from(SHARE_AGAIN_CAP).expect("fits"),
                left: matching - u64::try_from(SHARE_AGAIN_CAP).expect("fits")
            },
            "told {told}"
        );
        assert_eq!(store.share_again(&endpoint_id("new")).expect("read"), first);
        assert_eq!(rows_under(&path, "contacts", "new"), 3);
        assert!(carried(&store));
    }
}

/// Fewer match than the confirmation told (a share closed since): the
/// carry writes them all.
#[test]
fn a_carry_with_fewer_matches_than_told_writes_them_all() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut store, pending, expected) = carry_fixture(&path);
    let listed = u64::try_from(expected.len()).expect("small");
    assert_eq!(
        store
            .carry(
                &endpoint_id("old"),
                &endpoint_id("new"),
                &pending,
                listed + 5
            )
            .expect("written"),
        Carried::Written { listed, left: 0 }
    );
    assert_eq!(
        store.share_again(&endpoint_id("new")).expect("read"),
        expected
    );
    assert_eq!(rows_under(&path, "contacts", "new"), 3);
    assert!(carried(&store));
}

/// A refusal inside the transaction -- at a contact's insert, between the
/// list and the mark, or at the mark itself, the last statement -- leaves
/// no list, no contact and the record uncarried, the store healthy; the
/// carry made again once the refusal is gone writes whole. Mutations:
/// the mark set in a transaction of its own before the carry's -- the
/// record is carried after the first refusal; set after the commit -- the
/// list and the contacts stay after the second.
#[test]
fn a_carry_refused_inside_its_transaction_writes_nothing() {
    for (table, event) in [
        ("contacts", "INSERT"),
        ("contact_routes", "INSERT"),
        ("replaces", "UPDATE"),
    ] {
        let dir = common::private_tempdir();
        let path = path_in(&dir);
        let (mut store, pending, expected) = carry_fixture(&path);
        let conn = rusqlite::Connection::open(&path).expect("a second connection");
        conn.execute_batch(&format!(
            "CREATE TRIGGER planted_refusal BEFORE {event} ON {table}
             BEGIN SELECT RAISE(ABORT, 'planted'); END;"
        ))
        .expect("planted");
        let refused = store.carry(&endpoint_id("old"), &endpoint_id("new"), &pending, 0);
        assert!(refused.is_err(), "{table}: {refused:?}");
        assert_eq!(
            store.share_again(&endpoint_id("new")).expect("read"),
            Vec::new(),
            "{table}: no list"
        );
        assert_eq!(
            rows_under(&path, "contacts", "new"),
            0,
            "{table}: no contact"
        );
        assert_eq!(rows_under(&path, "contact_routes", "new"), 0, "{table}");
        assert!(!carried(&store), "{table}: uncarried");
        assert_eq!(store.health(), StorageHealth::Healthy, "{table}");

        conn.execute_batch("DROP TRIGGER planted_refusal")
            .expect("the refusal gone");
        store
            .carry(&endpoint_id("old"), &endpoint_id("new"), &pending, 0)
            .expect("written whole");
        assert_eq!(
            store.share_again(&endpoint_id("new")).expect("read"),
            expected
        );
        assert_eq!(rows_under(&path, "contacts", "new"), 3, "{table}");
        assert!(carried(&store));
    }
}

/// Every route the copy writes under the new identity has its pair in the
/// new identity's conversation index, bare, as a route `accept_card`
/// creates has: without it a later delete of the copied route would
/// forget the endpoint the per-peer bound counts (STATE.md v14, #492's
/// review F6).
#[test]
fn every_copied_route_is_indexed_under_the_new_identity() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let (mut store, pending, _) = carry_fixture(&path);
    let new_id = endpoint_id("new");

    store
        .carry(&endpoint_id("old"), &new_id, &pending, 0)
        .expect("carried");

    let conn = rusqlite::Connection::open(&path).expect("a second connection");
    let routes: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT peer_id, endpoint_id FROM contact_routes
                  WHERE local_endpoint_id = ?1 ORDER BY peer_id, endpoint_id",
            )
            .expect("prepare");
        stmt.query_map([new_id.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
            .expect("routes")
            .collect::<Result<_, _>>()
            .expect("read")
    };
    assert!(
        routes.len() >= 3,
        "the fixture's routes were copied: {routes:?}"
    );
    for (peer_text, endpoint) in &routes {
        let row: (Option<i64>, Option<String>, Option<i64>, Option<String>) = conn
            .query_row(
                "SELECT card_shared_at, title, last_activity, channel_id
                   FROM conversation_index
                  WHERE local_endpoint_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3",
                [new_id.as_str(), peer_text.as_str(), endpoint.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap_or_else(|e| panic!("{peer_text}/{endpoint} is not indexed: {e}"));
        assert_eq!(row, (None, None, None, None), "a bare row");
    }
}

/// The copy at the per-peer endpoint bound (architect-cto's ruling of
/// 2026-12-02, (a) with three conditions). The new identity already holds
/// 59 endpoints of peer A by routes the old one lacks, and one more, X,
/// by an index row alone; the old identity holds seven endpoints of A
/// that the new one holds no route of, X among them. Taken by endpoint
/// (the copy's stated order), the first four fit (59 + X + 4 = 64); the
/// fifth would be a 65th and is skipped; X is copied all the same, being
/// counted already; the last is skipped. A skipped route takes no index
/// row, and a contact left with no route is not created.
#[test]
fn the_copy_skips_past_the_per_peer_bound_in_its_order() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    let old = endpoint_id("old");
    let new = endpoint_id("new");
    store.write_replaces(&old, &new).expect("the record");

    let mut olds: Vec<EndpointId> = (0..7).map(|i| endpoint_id(&format!("old-{i}"))).collect();
    olds.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    let x = olds[5].clone();
    {
        let conn = rusqlite::Connection::open(&path).expect("a second connection");
        let contact = |id: &str, local: &EndpointId| {
            conn.execute(
                "INSERT INTO contacts
                     (contact_id, local_endpoint_id, display_name, created_at, updated_at)
                 VALUES (?1, ?2, ?1, 1, 1)",
                rusqlite::params![id, local.as_str()],
            )
            .expect("a contact");
        };
        let route = |id: &str, local: &EndpointId, endpoint: &EndpointId| {
            conn.execute(
                "INSERT INTO contact_routes (contact_id, local_endpoint_id, peer_id, endpoint_id)
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![id, local.as_str(), PEER_A, endpoint.as_str()],
            )
            .expect("a route");
        };
        // A contact holds at most one route of a peer (UNIQUE(contact_id,
        // peer_id)), so each endpoint is its own contact: the old
        // identity's `old-0` .. `old-6` in the copy's order, written in
        // the reverse of it so the store's own row order is not the
        // copy's.
        for (i, endpoint) in olds.iter().enumerate().rev() {
            let id = format!("old-{i}");
            contact(&id, &old);
            route(&id, &old, endpoint);
        }
        // The new identity: 59 endpoints of A by its own routes, and X by
        // an index row alone.
        for i in 0..59 {
            let id = format!("own-{i}");
            contact(&id, &new);
            route(&id, &new, &endpoint_id(&id));
        }
        conn.execute(
            "INSERT INTO conversation_index (conversation_id, local_endpoint_id, peer_id, endpoint_id)
             VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                interweave_human_store::direct_conversation_id(&peer(PEER_A), &x),
                new.as_str(),
                PEER_A,
                x.as_str()
            ],
        )
        .expect("X indexed under the new identity");
    }

    assert_eq!(
        store.carry(&old, &new, &[], 0).expect("carried"),
        Carried::Written { listed: 0, left: 0 }
    );

    let conn = rusqlite::Connection::open(&path).expect("a second connection");
    let copied = |endpoint: &EndpointId| -> bool {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM contact_routes
                            WHERE local_endpoint_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3)",
            rusqlite::params![new.as_str(), PEER_A, endpoint.as_str()],
            |r| r.get(0),
        )
        .expect("a probe")
    };
    let indexed = |endpoint: &EndpointId| -> bool {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM conversation_index
                            WHERE local_endpoint_id = ?1 AND peer_id = ?2 AND endpoint_id = ?3)",
            rusqlite::params![new.as_str(), PEER_A, endpoint.as_str()],
            |r| r.get(0),
        )
        .expect("a probe")
    };
    let kept: Vec<bool> = olds.iter().map(copied).collect();
    assert_eq!(
        kept,
        [true, true, true, true, false, true, false],
        "the first four by endpoint, then X, which is counted already"
    );
    assert!(
        !indexed(&olds[4]) && !indexed(&olds[6]),
        "a skipped route takes no index row"
    );
    let endpoints: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM (
                 SELECT endpoint_id FROM conversation_index
                  WHERE local_endpoint_id = ?1 AND peer_id = ?2
                 UNION
                 SELECT endpoint_id FROM contact_routes
                  WHERE local_endpoint_id = ?1 AND peer_id = ?2)",
            rusqlite::params![new.as_str(), PEER_A],
            |r| r.get(0),
        )
        .expect("a count");
    assert_eq!(
        endpoints, 64,
        "the new identity ends at the bound, not past it"
    );
    let names: Vec<String> = {
        let mut stmt = conn
            .prepare(
                "SELECT display_name FROM contacts
                  WHERE local_endpoint_id = ?1 AND display_name LIKE 'old-%'
                  ORDER BY display_name",
            )
            .expect("prepare");
        stmt.query_map([new.as_str()], |r| r.get(0))
            .expect("names")
            .collect::<Result<_, _>>()
            .expect("read")
    };
    assert_eq!(
        names,
        ["old-0", "old-1", "old-2", "old-3", "old-5"],
        "a contact whose one route was skipped is not created"
    );
}
