// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The pending-add record (schema v15; STATE.md's pending-add paragraph,
//! ADR-0061 decision 7, A 2026-11-26): one row per local `EndpointId` the
//! add form asked for, the id and nothing else, at most
//! `PENDING_ADD_CAP` rows with none evicted, one record for every handle
//! of an open.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use interweave_human_store::at_rest;
use interweave_human_store::key_custody::FilesystemCustody;
use interweave_human_store::{
    HumanStore, PENDING_ADD_CAP, SCHEMA_VERSION, STORE_FILE, StorageHealth, StoreError,
    StoreOptions,
};
use interweave_profile_config::paths::ProfilePaths;
use interweave_profile_config::{HumanClientLock, TrustBoundary, profile_format};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::EndpointId;

fn open(path: &std::path::Path) -> HumanStore {
    HumanStore::open(path, &endpoint_id("human"), StoreOptions::default()).expect("opens")
}

fn version(path: &std::path::Path) -> i64 {
    rusqlite::Connection::open(path)
        .expect("a connection")
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("the version")
}

/// The version this build writes.
#[test]
fn this_build_writes_v15() {
    assert_eq!(SCHEMA_VERSION, 15);
}

/// A store at v14 opens at v15 with the table, empty, and keeps the rows
/// it held. Mutation: `run_migrations` without `migration_15` -- the open
/// is refused, "table `pending_adds` is missing".
#[test]
fn a_v14_store_gains_the_pending_add_table_and_keeps_its_rows() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = open(&path);
    store
        .set_last_front(&endpoint_id("second"))
        .expect("a row v14 holds");
    drop(store);
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute_batch(common::UNDO_V15)
        .expect("back to v14");
    assert_eq!(version(&path), 14);

    let store = open(&path);
    assert_eq!(version(&path), 15);
    assert_eq!(store.pending_adds().expect("read"), Vec::new());
    assert_eq!(
        store.last_front().expect("read"),
        Some(endpoint_id("second")),
        "the row v14 held is kept"
    );
}

/// A row with a column beyond the id -- an alias, a name, a time -- is
/// refused at the next open: the record holds the id and nothing else.
/// Mutation: no `TableShape` for `pending_adds` -- the open succeeds.
#[test]
fn the_pending_add_table_holds_the_id_and_nothing_else() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(open(&path));
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute_batch("ALTER TABLE pending_adds ADD COLUMN alias TEXT;")
        .expect("a column added by hand");
    match HumanStore::open(&path, &endpoint_id("human"), StoreOptions::default()) {
        Err(StoreError::Migration(why)) => assert!(why.contains("pending_adds"), "{why}"),
        other => panic!("a second column is refused: {other:?}"),
    }
}

/// Written, listed in the order written, kept across a reopen, and
/// forgotten: the delete answers whether there was a row, and a second
/// delete is no error. Mutation: `forget_pending_add` deleting nothing --
/// the row is still listed.
#[test]
fn a_pending_add_is_written_listed_kept_across_a_reopen_and_forgotten() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = open(&path);
    assert_eq!(store.pending_adds().expect("read"), Vec::new());
    store.add_pending_add(&endpoint_id("b")).expect("written");
    store.add_pending_add(&endpoint_id("a")).expect("written");
    assert_eq!(
        store.pending_adds().expect("read"),
        [endpoint_id("b"), endpoint_id("a")],
        "in the order written"
    );
    drop(store);

    let mut store = open(&path);
    assert_eq!(
        store.pending_adds().expect("read"),
        [endpoint_id("b"), endpoint_id("a")],
        "kept across a restart"
    );
    assert!(
        store
            .forget_pending_add(&endpoint_id("b"))
            .expect("deleted")
    );
    assert!(
        !store.forget_pending_add(&endpoint_id("b")).expect("again"),
        "no row the second time"
    );
    assert_eq!(store.pending_adds().expect("read"), [endpoint_id("a")]);
    drop(store);
    assert_eq!(
        open(&path).pending_adds().expect("read"),
        [endpoint_id("a")]
    );
}

/// A write retried with the same id keeps one row. Mutation: a plain
/// `INSERT` -- the second write fails on the primary key.
#[test]
fn writing_the_same_pending_add_twice_keeps_one_row() {
    let mut store =
        HumanStore::open_in_memory(&endpoint_id("human"), StoreOptions::default()).expect("opens");
    store.add_pending_add(&endpoint_id("a")).expect("written");
    store.add_pending_add(&endpoint_id("a")).expect("again");
    assert_eq!(store.pending_adds().expect("read"), [endpoint_id("a")]);
}

/// With `PENDING_ADD_CAP` rows a new id is refused, nothing is evicted,
/// the store stays healthy, and a row already held is accepted again.
/// Mutations: `>` for `>=` in the bound -- the 65th is written; the
/// oldest deleted before the insert -- the first row is gone.
#[test]
fn the_65th_pending_add_is_refused_and_no_row_is_evicted() {
    assert_eq!(PENDING_ADD_CAP, 64);
    let mut store =
        HumanStore::open_in_memory(&endpoint_id("human"), StoreOptions::default()).expect("opens");
    let ids: Vec<_> = (0..PENDING_ADD_CAP)
        .map(|n| endpoint_id(&format!("pending-{n}")))
        .collect();
    for id in &ids {
        store.add_pending_add(id).expect("under the bound");
    }

    let refused = store.add_pending_add(&endpoint_id("one-too-many"));
    assert!(
        matches!(refused, Err(StoreError::PendingAddBound)),
        "{refused:?}"
    );
    let err = refused.expect_err("refused");
    assert!(!err.needs_recovery(), "the bound is not recovery");
    assert_eq!(store.health(), StorageHealth::Healthy, "nor degradation");
    assert_eq!(store.pending_adds().expect("read"), ids, "no row evicted");

    store
        .add_pending_add(&ids[0])
        .expect("a row already held is accepted at the bound");
    store
        .add_pending_add(&ids[PENDING_ADD_CAP - 1])
        .expect("and the newest too");
    assert_eq!(
        store.pending_adds().expect("read"),
        ids,
        "still one row each"
    );

    assert!(store.forget_pending_add(&ids[10]).expect("one settled"));
    store
        .add_pending_add(&endpoint_id("one-too-many"))
        .expect("room again after a delete");
}

/// The record is the client's: a row written through one identity's
/// handle is what every other handle reads and deletes. Mutation: the
/// rows scoped by the handle's identity -- the second handle reads none.
#[test]
fn a_pending_add_is_one_for_every_handle() {
    let mut first =
        HumanStore::open_in_memory(&endpoint_id("human"), StoreOptions::default()).expect("opens");
    let mut second = first.handle_speaking_as(endpoint_id("second"));
    second
        .add_pending_add(&endpoint_id("new"))
        .expect("written by the second");
    assert_eq!(first.pending_adds().expect("read"), [endpoint_id("new")]);
    assert!(
        first
            .forget_pending_add(&endpoint_id("new"))
            .expect("deleted by the first")
    );
    assert_eq!(second.pending_adds().expect("read"), Vec::new());
}

/// A row that is not a derived `EndpointId` -- which this build does not
/// write -- is answered `Corrupt`. Mutation: a row that does not parse
/// skipped -- the read answers `Ok`.
#[test]
fn a_pending_add_row_that_is_no_endpoint_is_corrupt() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let store = open(&path);
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute(
            "INSERT INTO pending_adds (endpoint_id) VALUES ('human')",
            [],
        )
        .expect("a label, as no build of the store writes it");
    assert!(
        matches!(store.pending_adds(), Err(StoreError::Corrupt(_))),
        "{:?}",
        store.pending_adds()
    );
}

// ----- the read-only read (`at_rest::pending_adds_read_only`) -----
//
// The command line's `identities list` reads the record while the
// desktop holds the store (plan §30's note of 2026-11-28): no client
// lock, no migration, no row written, no marker raised.

/// A profile under a private directory, its human directory made
/// owner-only as the clients make it.
fn profile() -> (tempfile::TempDir, ProfilePaths) {
    let dir = common::private_tempdir();
    let boundary = TrustBoundary::new(dir.path()).expect("a boundary");
    let paths = ProfilePaths::resolve_embedded("default", boundary).expect("paths");
    std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700)
        .create(paths.human_dir())
        .expect("the human directory");
    (dir, paths)
}

/// The profile's encrypted store, opened as a client opens it.
fn open_profile(paths: &ProfilePaths) -> HumanStore {
    HumanStore::open_profile(
        paths,
        &FilesystemCustody,
        &endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens")
}

fn read_only(paths: &ProfilePaths) -> Result<Vec<EndpointId>, StoreError> {
    at_rest::pending_adds_read_only(paths, &FilesystemCustody)
}

fn db_path(paths: &ProfilePaths) -> std::path::PathBuf {
    paths.human_dir().join(STORE_FILE)
}

/// A client holds the store -- its instance lock and an open store --
/// and another connection holds a write transaction: the read is
/// answered, with what is committed and nothing of what is not, and the
/// write then commits and the client writes again, so neither side was
/// refused or failed. Mutations: the read through `HumanStore::open_profile`
/// -- it waits out the busy timeout on the held write (10 s, measured);
/// the read taking the client's lock -- refused, the lock being held.
#[test]
fn the_record_is_read_while_a_client_holds_the_store_and_writes_and_neither_is_refused() {
    let (_dir, paths) = profile();
    let _lock = HumanClientLock::acquire(&paths, std::time::Duration::ZERO).expect("the lock");
    let mut store = open_profile(&paths);
    store
        .add_pending_add(&endpoint_id("committed"))
        .expect("written");
    let writer = at_rest::open_writable_for_tests(&paths, &FilesystemCustody).expect("a writer");
    writer
        .execute_batch(&format!(
            "BEGIN IMMEDIATE; INSERT INTO pending_adds (endpoint_id) VALUES ('{}');",
            endpoint_id("uncommitted").as_str()
        ))
        .expect("a write transaction held");

    let asked = std::time::Instant::now();
    assert_eq!(
        read_only(&paths).expect("read while the write is held"),
        [endpoint_id("committed")],
        "what is committed, and nothing of the held write"
    );
    assert!(
        asked.elapsed() < std::time::Duration::from_secs(2),
        "answered without waiting on the write: {:?}",
        asked.elapsed()
    );

    writer.execute_batch("COMMIT").expect("the write commits");
    store
        .add_pending_add(&endpoint_id("after"))
        .expect("the client writes again");
    assert_eq!(store.health(), StorageHealth::Healthy);
    assert_eq!(
        read_only(&paths).expect("read"),
        [
            endpoint_id("committed"),
            endpoint_id("uncommitted"),
            endpoint_id("after")
        ]
    );
}

/// A store from before the record's table (v14) holds no record: the
/// read answers none, and opens nothing that would migrate it. A profile
/// with no store at all reads none and is left with nothing created.
/// Mutations: the rows selected with no check of the table -- `no such
/// table: pending_adds`; no check for the directory or for no store --
/// an error where there is none.
#[test]
fn a_store_with_no_pending_adds_table_reads_no_record() {
    let (_dir, paths) = profile();
    assert_eq!(read_only(&paths).expect("no store"), Vec::new());
    assert_eq!(
        std::fs::read_dir(paths.human_dir())
            .expect("the directory")
            .count(),
        0,
        "the read made no file"
    );
    std::fs::remove_dir(paths.human_dir()).expect("no human directory");
    assert_eq!(read_only(&paths).expect("no directory"), Vec::new());
    assert!(!paths.human_dir().exists(), "the read made no directory");

    std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700)
        .create(paths.human_dir())
        .expect("the human directory");
    drop(open_profile(&paths));
    at_rest::open_writable_for_tests(&paths, &FilesystemCustody)
        .expect("a writer")
        .execute_batch(common::UNDO_V15)
        .expect("back to v14");
    assert_eq!(read_only(&paths).expect("a v14 store"), Vec::new());
    let version: i64 = at_rest::open_read_only(&paths, &FilesystemCustody)
        .expect("a reader")
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("the version");
    assert_eq!(version, 14, "left at v14");
}

/// The database's bytes and modification time.
fn database_now(db: &std::path::Path) -> (Vec<u8>, std::time::SystemTime) {
    (
        std::fs::read(db).expect("the database"),
        std::fs::metadata(db)
            .expect("stat")
            .modified()
            .expect("a time"),
    )
}

/// What the read may leave beside the database: SQLite's read-only
/// connection makes the `-wal` and `-shm` a WAL store reads through when
/// they are absent, and leaves them at its close. Each is owner-only --
/// SQLite gives a companion the database's mode -- since the store's open
/// refuses a wider one (`store.rs`, the companions' checks), and a client
/// then starts on them unrefused and healthy.
fn left_for_the_next_open(paths: &ProfilePaths) {
    use std::os::unix::fs::PermissionsExt as _;
    for suffix in ["-wal", "-shm"] {
        let companion = paths.human_dir().join(format!("{STORE_FILE}{suffix}"));
        if let Ok(meta) = std::fs::symlink_metadata(&companion) {
            assert_eq!(
                meta.permissions().mode() & 0o777,
                0o600,
                "{} owner-only",
                companion.display()
            );
        }
    }
    let store = open_profile(paths);
    assert_eq!(store.health(), StorageHealth::Healthy, "the next open");
}

/// The read changes no byte of the database and raises no
/// profile-format marker, on a store closed cleanly and on one whose
/// last session ended before a checkpoint -- its record in the
/// write-ahead log alone, as a killed client leaves it, read through the
/// log, whose bytes stay as they were; and a client then opens what the
/// read left, unrefused (`left_for_the_next_open`). Measured here: on the
/// cleanly closed store the read makes an empty `-wal` and a 32 KiB
/// `-shm`, both mode 0600, and leaves them. Mutations: the connection
/// opened read-write -- its close, the last, checkpoints the log into
/// the database; the read through `HumanStore::open_profile` -- it raises
/// the marker.
#[test]
fn the_read_changes_no_byte_of_the_database_and_raises_no_marker() {
    let (_dir, paths) = profile();
    let db = db_path(&paths);
    let wal = paths.human_dir().join(format!("{STORE_FILE}-wal"));
    let shm = paths.human_dir().join(format!("{STORE_FILE}-shm"));
    let marker = profile_format::path_for(&paths);

    open_profile(&paths)
        .add_pending_add(&endpoint_id("closed"))
        .expect("written");
    assert!(!wal.exists() && !shm.exists(), "a clean close");
    std::fs::remove_file(&marker).expect("the marker, raised by the open");
    let before = database_now(&db);
    // A write inside the time's granularity would leave it unchanged.
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(read_only(&paths).expect("read"), [endpoint_id("closed")]);
    assert_eq!(
        database_now(&db),
        before,
        "the closed store: no byte, same time"
    );
    assert!(!marker.exists(), "no marker raised");
    left_for_the_next_open(&paths);

    let mut store = open_profile(&paths);
    store
        .forget_pending_add(&endpoint_id("closed"))
        .expect("forgotten");
    store
        .add_pending_add(&endpoint_id("in-the-log"))
        .expect("written");
    // The files as a kill would leave them: copied while the store is
    // open, put back once its close has checkpointed and removed the log.
    let held_db = std::fs::read(&db).expect("the database");
    let held_wal = std::fs::read(&wal).expect("the log");
    assert!(!held_wal.is_empty(), "the record is in the log");
    drop(store);
    assert!(!wal.exists(), "the close removed the log");
    std::fs::write(&db, &held_db).expect("the database put back");
    std::fs::write(&wal, &held_wal).expect("the log put back");
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&wal, std::fs::Permissions::from_mode(0o600))
            .expect("owner-only, as SQLite made it");
    }
    let _ = std::fs::remove_file(&shm);
    std::fs::remove_file(&marker).expect("the marker, raised by the open");
    let before = database_now(&db);
    std::thread::sleep(std::time::Duration::from_millis(50));

    assert_eq!(
        read_only(&paths).expect("read"),
        [endpoint_id("in-the-log")],
        "read through the log"
    );

    assert_eq!(
        database_now(&db),
        before,
        "the killed store: no byte, same time"
    );
    assert_eq!(
        std::fs::read(&wal).expect("the log"),
        held_wal,
        "the log unchanged"
    );
    assert!(!marker.exists(), "no marker raised");
    left_for_the_next_open(&paths);
}

/// A store that is there and does not open is an error, never an empty
/// record: its key file moved away, and a header newer than this build.
/// Mutation: an error read as no record -- the read answers `Ok([])`.
#[test]
fn a_store_that_does_not_open_is_an_error_and_never_an_empty_record() {
    let (_dir, paths) = profile();
    open_profile(&paths)
        .add_pending_add(&endpoint_id("named"))
        .expect("written");
    let key = interweave_human_store::store_key::key_path(&paths);
    let moved = key.with_extension("moved");
    std::fs::rename(&key, &moved).expect("the key moved away");
    match read_only(&paths) {
        Err(StoreError::AtRest(at_rest::AtRestRecovery::KeyMissing)) => {}
        other => panic!("no key is an error: {other:?}"),
    }
    std::fs::rename(&moved, &key).expect("the key back");
    assert_eq!(read_only(&paths).expect("read"), [endpoint_id("named")]);

    at_rest::open_writable_for_tests(&paths, &FilesystemCustody)
        .expect("a writer")
        .execute_batch(&format!("PRAGMA user_version = {};", SCHEMA_VERSION + 1))
        .expect("a newer header");
    match read_only(&paths) {
        Err(StoreError::Migration(why)) => assert!(why.contains("newer"), "{why}"),
        other => panic!("a newer store is an error: {other:?}"),
    }
}

/// A client's open checkpoints and truncates the log while a read such
/// as the command line's holds a read transaction on it: the checkpoint
/// waits the read out and the open is healthy, not degraded (`store.rs`,
/// `truncate_wal`). The read is held 200 ms through
/// `at_rest::open_read_only`, on a store whose record is in the log
/// alone, as a killed client leaves it. Mutation: `BUSY_TIMEOUT` zero --
/// the checkpoint answers busy and the open is `Degraded`.
#[test]
fn an_open_waits_out_a_read_held_on_the_log_and_is_healthy() {
    const HELD: std::time::Duration = std::time::Duration::from_millis(200);
    let (_dir, paths) = profile();
    let db = db_path(&paths);
    let wal = paths.human_dir().join(format!("{STORE_FILE}-wal"));
    let mut store = open_profile(&paths);
    store
        .add_pending_add(&endpoint_id("in-the-log"))
        .expect("written");
    // The files as a kill would leave them, as in
    // `the_read_changes_no_byte_of_the_database_and_raises_no_marker`.
    let held_db = std::fs::read(&db).expect("the database");
    let held_wal = std::fs::read(&wal).expect("the log");
    assert!(!held_wal.is_empty(), "the premise: frames in the log");
    drop(store);
    std::fs::write(&db, &held_db).expect("the database put back");
    std::fs::write(&wal, &held_wal).expect("the log put back");
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&wal, std::fs::Permissions::from_mode(0o600))
            .expect("owner-only, as SQLite made it");
    }
    let _ = std::fs::remove_file(paths.human_dir().join(format!("{STORE_FILE}-shm")));

    let reader = at_rest::open_read_only(&paths, &FilesystemCustody).expect("a reader");
    reader.execute_batch("BEGIN").expect("a read transaction");
    let rows: i64 = reader
        .query_row("SELECT count(*) FROM pending_adds", [], |r| r.get(0))
        .expect("read through the log");
    assert_eq!(rows, 1, "the premise: the read holds the log's frame");

    let started = std::time::Instant::now();
    let (health, took) = std::thread::scope(|scope| {
        let opening = scope.spawn(|| {
            let health = open_profile(&paths).health();
            (health, started.elapsed())
        });
        std::thread::sleep(HELD);
        reader.execute_batch("COMMIT").expect("the read ends");
        opening.join().expect("the open's thread")
    });
    assert_eq!(
        health,
        StorageHealth::Healthy,
        "the open waited the read out"
    );
    assert!(
        took >= HELD,
        "the premise: the open's checkpoint met the held read ({took:?})"
    );
}

/// A plaintext store -- one no keyed open has rewritten yet -- holds no
/// pending-add row, so it reads no record rather than an error naming a
/// key it never had; and the read creates no key file and changes no
/// byte of it. Mutation: no `Plaintext` arm at the survey --
/// `Err(AtRest(KeyMissing))`.
#[test]
fn a_plaintext_store_reads_no_record_and_is_left_as_it_was() {
    let (_dir, paths) = profile();
    let db = db_path(&paths);
    drop(open(&db));
    let key = interweave_human_store::store_key::key_path(&paths);
    assert!(!key.exists(), "the premise: a plaintext store has no key");
    assert_eq!(
        at_rest::inspect(&paths, &FilesystemCustody)
            .expect("a report")
            .files,
        at_rest::StoreFiles::Plaintext,
        "the premise"
    );
    let before = database_now(&db);
    let companions = std::fs::read_dir(paths.human_dir())
        .expect("the directory")
        .count();
    std::thread::sleep(std::time::Duration::from_millis(50));

    assert_eq!(read_only(&paths).expect("a plaintext store"), Vec::new());

    assert!(!key.exists(), "the read made no key file");
    assert_eq!(database_now(&db), before, "no byte, same time");
    assert_eq!(
        std::fs::read_dir(paths.human_dir())
            .expect("the directory")
            .count(),
        companions,
        "the read made no file beside it"
    );
}

/// A plaintext store whose header says a newer build wrote it is an
/// error naming the newer version, never no record: this build cannot
/// say what a newer one wrote. The read judges the header alone, so it
/// creates no key file and changes no byte of the database. Mutation:
/// no `refuse_newer_plaintext` before the survey -- `Ok([])`.
#[test]
fn a_plaintext_store_from_a_newer_build_is_an_error_and_left_as_it_was() {
    let (_dir, paths) = profile();
    let db = db_path(&paths);
    drop(open(&db));
    {
        let conn = rusqlite::Connection::open(&db).expect("a plaintext writer");
        conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .expect("a newer version");
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .expect("the version checkpointed into the header");
    }
    assert_eq!(
        at_rest::inspect(&paths, &FilesystemCustody)
            .expect("a report")
            .files,
        at_rest::StoreFiles::Plaintext,
        "the premise"
    );
    let key = interweave_human_store::store_key::key_path(&paths);
    let before = database_now(&db);
    std::thread::sleep(std::time::Duration::from_millis(50));

    match read_only(&paths) {
        Err(StoreError::Migration(why)) => assert!(why.contains("newer"), "{why}"),
        other => panic!("a newer plaintext is an error: {other:?}"),
    }

    assert_eq!(database_now(&db), before, "no byte, same time");
    assert!(!key.exists(), "the read made no key file");
}

/// A rewrite a crash stopped before its rename leaves the complete
/// encrypted copy alone, under its own name: that copy holds no
/// pending-add row, and the read answers no record rather than the
/// engine's refusal of a database that is not there. Mutation: no
/// `RenameUnfinished` arm at the survey -- an error, the database file
/// missing.
#[test]
fn a_store_whose_rewrite_stopped_before_the_rename_reads_no_record() {
    let (_dir, paths) = profile();
    drop(open_profile(&paths));
    std::fs::rename(db_path(&paths), paths.human_dir().join(at_rest::ENCRYPTED))
        .expect("the store back under the copy's name");
    assert_eq!(
        at_rest::inspect(&paths, &FilesystemCustody)
            .expect("a report")
            .files,
        at_rest::StoreFiles::RenameUnfinished,
        "the premise"
    );

    assert_eq!(read_only(&paths).expect("an unfinished rename"), Vec::new());
}

/// A rewrite a crash stopped during its export leaves the plaintext and
/// a partial `.encrypting` beside it: neither holds a pending-add row,
/// and the read answers no record rather than an error naming a key the
/// plaintext never had. Mutation: no `ExportUnfinished` arm at the
/// survey -- `Err(AtRest(KeyMissing))`.
#[test]
fn a_store_whose_rewrite_stopped_during_the_export_reads_no_record() {
    let (_dir, paths) = profile();
    drop(open(&db_path(&paths)));
    std::os::unix::fs::OpenOptionsExt::mode(
        std::fs::OpenOptions::new().write(true).create_new(true),
        0o600,
    )
    .open(paths.human_dir().join(at_rest::ENCRYPTING))
    .expect("an export a crash stopped");
    assert_eq!(
        at_rest::inspect(&paths, &FilesystemCustody)
            .expect("a report")
            .files,
        at_rest::StoreFiles::ExportUnfinished,
        "the premise"
    );

    assert_eq!(read_only(&paths).expect("an unfinished export"), Vec::new());
}

/// A rewrite a crash stopped during its scrub leaves the complete
/// encrypted copy beside the plaintext: the copy is of the empty table
/// and the plaintext holds no row, so the read answers no record rather
/// than the engine's refusal of a plaintext opened under a key. The
/// copy is a real keyed store renamed, and a plaintext put back beside
/// it. Mutation: no `ScrubUnfinished` arm at the survey -- an error.
#[test]
fn a_store_whose_rewrite_stopped_during_the_scrub_reads_no_record() {
    let (_dir, paths) = profile();
    drop(open_profile(&paths));
    std::fs::rename(db_path(&paths), paths.human_dir().join(at_rest::ENCRYPTED))
        .expect("the store under the copy's name");
    drop(open(&db_path(&paths)));
    assert_eq!(
        at_rest::inspect(&paths, &FilesystemCustody)
            .expect("a report")
            .files,
        at_rest::StoreFiles::ScrubUnfinished,
        "the premise"
    );

    assert_eq!(read_only(&paths).expect("an unfinished scrub"), Vec::new());
}
