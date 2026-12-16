// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The own card's saved mark (schema v19, `own_cards.person_saved`;
//! contact-cards design 5.3 and 5.7.6, "No name yet"; architect-cto's
//! ruling, REPLY 01a27f24): unset on the card the store makes, set by a
//! write of a name the person typed, never cleared while the row lives,
//! and on a store from before, unset only where the row reads as the
//! store made it.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use interweave_human_store::{HumanStore, OwnCard, SCHEMA_VERSION, StoreError, StoreOptions};
use interweave_test_support::endpoint_keys::endpoint_id;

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

#[test]
fn this_build_writes_v19() {
    assert_eq!(SCHEMA_VERSION, 19);
}

/// The card the store makes is unsaved, and a card it has -- saved or
/// not -- is returned as it is, its mark with it. Mutations (as run):
/// `ensure_own_card` making its card with `person_saved: true` -- fails on
/// "made unsaved"; its early return dropped, so it rewrites the card it
/// found with the label, unsaved -- fails on "a saved card left alone".
#[test]
fn ensure_makes_an_unsaved_card_and_leaves_a_saved_one_alone() {
    let mut store = memory();
    let human = endpoint_id("human");
    let made = store.ensure_own_card(&human, 1).expect("made");
    assert!(!made.person_saved, "made unsaved");
    assert_eq!(store.own_card(&human).expect("read"), Some(made.clone()));
    assert_eq!(
        store.ensure_own_card(&human, 2).expect("again"),
        made,
        "an unsaved card left alone"
    );
    let saved = OwnCard {
        name: "Grace".to_owned(),
        person_saved: true,
        ..made
    };
    store.set_own_card(&saved, 3).expect("saved");
    assert_eq!(
        store.ensure_own_card(&human, 4).expect("kept"),
        saved,
        "a saved card left alone"
    );
}

/// A write that carries the person's name sets the mark, the label kept
/// as the name included; a later write that does not carry it leaves it
/// set, so once set it is never cleared while the row lives. An insert
/// takes the mark it is given, set or not. Mutations (as run): the
/// upsert's `person_saved = MAX(person_saved, excluded.person_saved)`
/// replaced by `person_saved = excluded.person_saved` -- fails on "kept
/// by a write that does not carry it"; the upsert leaving the mark out --
/// fails on "the label saved as the name"; the insert writing a constant
/// 0 (`?6 * 0`) -- fails on "the label saved as the name", the upsert
/// then carrying 0 too.
#[test]
fn a_saved_mark_is_never_cleared_by_a_later_write() {
    let mut store = memory();
    let human = endpoint_id("human");
    let made = store.ensure_own_card(&human, 1).expect("made");
    let label_saved = OwnCard {
        person_saved: true,
        ..made.clone()
    };
    store
        .set_own_card(&label_saved, 2)
        .expect("the label saved");
    let read = store.own_card(&human).expect("read").expect("a card");
    assert_eq!(read.name, human.as_str(), "the name is still the label");
    assert!(read.person_saved, "the label saved as the name");

    store
        .set_own_card(
            &OwnCard {
                name: "Grace".to_owned(),
                ..made
            },
            3,
        )
        .expect("a write that does not carry it");
    let read = store.own_card(&human).expect("read").expect("a card");
    assert_eq!(read.name, "Grace", "the write landed");
    assert!(read.person_saved, "kept by a write that does not carry it");

    let other = endpoint_id("other");
    store
        .set_own_card(
            &OwnCard {
                endpoint: other.clone(),
                name: "Ada".to_owned(),
                surname: None,
                photo: None,
                person_saved: true,
            },
            4,
        )
        .expect("an insert");
    assert!(
        store
            .own_card(&other)
            .expect("read")
            .expect("a card")
            .person_saved,
        "an insert takes its mark"
    );
}

/// The column holds 0 or 1 and nothing else. Mutation (as run): the
/// column's `CHECK` dropped -- the write of 2 lands.
#[test]
fn the_mark_holds_zero_or_one_and_nothing_else() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    let mut store = open(&path);
    store
        .ensure_own_card(&endpoint_id("human"), 1)
        .expect("made");
    drop(store);
    let refused = rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute("UPDATE own_cards SET person_saved = 2", []);
    assert!(refused.is_err(), "2 is refused: {refused:?}");
}

/// A v18 row in each case of the v19 rule, written as a v18 build wrote
/// it.
struct V18Row {
    what: &'static str,
    endpoint: &'static str,
    name: Option<&'static str>,
    surname: Option<&'static str>,
    photo: Option<&'static [u8]>,
    created_at: i64,
    updated_at: i64,
    saved: bool,
}

/// A store at v18 opens at v19 with each own card marked by the rule:
/// unsaved where the name is the identity's id with no surname, no photo
/// and no write since its first, saved otherwise. Mutations (as run):
/// `run_migrations` without `migration_19` -- the open is refused, the
/// column missing; the `UPDATE` setting 0 -- fails on "the label with a
/// photo"; each of its four conditions dropped in turn -- fails on the
/// case that condition alone decides ("another name", "the label with a
/// surname", "the label with a photo", "written since its first write").
#[test]
fn a_v18_store_marks_each_card_by_the_rule() {
    let rows = [
        V18Row {
            what: "the label, never written since",
            endpoint: "unsaved",
            name: None,
            surname: None,
            photo: None,
            created_at: 5,
            updated_at: 5,
            saved: false,
        },
        V18Row {
            what: "the label with a photo",
            endpoint: "photo",
            name: None,
            surname: None,
            photo: Some(&[0xFF, 0xD8]),
            created_at: 5,
            updated_at: 5,
            saved: true,
        },
        V18Row {
            what: "the label with a surname",
            endpoint: "surname",
            name: None,
            surname: Some("Lovelace"),
            photo: None,
            created_at: 5,
            updated_at: 5,
            saved: true,
        },
        V18Row {
            what: "another name",
            endpoint: "named",
            name: Some("Ada"),
            surname: None,
            photo: None,
            created_at: 5,
            updated_at: 5,
            saved: true,
        },
        V18Row {
            what: "written since its first write",
            endpoint: "rewritten",
            name: None,
            surname: None,
            photo: None,
            created_at: 5,
            updated_at: 6,
            saved: true,
        },
    ];
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    drop(open(&path));
    let conn = rusqlite::Connection::open(&path).expect("a second connection");
    conn.execute_batch(common::UNDO_V19).expect("back to v18");
    for row in &rows {
        let id = endpoint_id(row.endpoint);
        conn.execute(
            "INSERT INTO own_cards (endpoint_id, name, surname, photo, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                id.as_str(),
                row.name.unwrap_or(id.as_str()),
                row.surname,
                row.photo,
                row.created_at,
                row.updated_at
            ],
        )
        .expect("a v18 row");
    }
    drop(conn);
    assert_eq!(version(&path), 18);

    let store = open(&path);
    assert_eq!(version(&path), SCHEMA_VERSION);
    for row in &rows {
        let card = store
            .own_card(&endpoint_id(row.endpoint))
            .expect("read")
            .expect("kept");
        assert_eq!(card.person_saved, row.saved, "{}", row.what);
    }
}

/// An own-card table without the mark, at v19, is refused at the next
/// open. Mutation (as run): `person_saved` left out of `own_cards`'
/// `TableShape` -- that open succeeds (and every open of a table with
/// the column is refused).
#[test]
fn an_own_card_table_without_the_mark_is_refused_at_open() {
    let dir = common::private_tempdir();
    let path = path_in(&dir);
    drop(open(&path));
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute_batch("ALTER TABLE own_cards DROP COLUMN person_saved;")
        .expect("dropped by hand");
    match HumanStore::open(&path, &endpoint_id("human"), StoreOptions::default()) {
        Err(StoreError::Migration(why)) => assert!(why.contains("own_cards"), "{why}"),
        other => panic!("a table without the mark is refused: {other:?}"),
    }
}
