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
    name: Name,
    surname: Option<&'static str>,
    photo: Option<&'static [u8]>,
    created_at: i64,
    updated_at: i64,
    saved: bool,
}

/// A v18 row's name.
#[derive(Clone, Copy)]
enum Name {
    /// The row's own `EndpointId`, as a v14 or later build made it.
    Own,
    /// A name that is no derived `EndpointId`: a pre-v14 route label, or
    /// one a person typed.
    Text(&'static str),
    /// Another identity's derived `EndpointId`.
    IdOf(&'static str),
}

/// The first identity, as [`open`] hands it to the store.
const FIRST: &str = "human";

/// A store at v18 opens at v19 with each own card marked by the rule
/// (STATE.md's Schema v19 paragraph): 0 where it has no surname, no
/// photo and no write since its first, and the name the client gave it
/// -- its own id on any row, or, on the first identity's row alone, a
/// name that is no derived id: the route label a client before v14 gave
/// it, which v14 rekeyed under the first identity's id; 1 otherwise, an
/// added identity's card written once with a typed name, and a name that
/// is another identity's id, included. Each row in its own store, since
/// the first identity has one row. Mutations (as run): `run_migrations`
/// without `migration_19` -- the open is refused, the column missing;
/// the first `UPDATE`'s
/// surname, photo and times conditions dropped in turn -- each fails on
/// the case it alone decides ("the label with a surname", "the label
/// with a photo", "written since its first write"); the first-identity
/// clause dropped (`OR ?1 IS NULL` in its place) -- fails on "the first
/// identity's card from before v14"; that clause asked of every row in
/// place of the first identity's (`OR ?1 IS NOT NULL`) -- fails on
/// "an added identity's card written once with a name"; the
/// `parse_derived` step dropped -- fails on "the first identity's card
/// named by another identity's id".
#[test]
fn a_v18_store_marks_each_card_by_the_rule() {
    let rows = [
        V18Row {
            what: "the label, never written since",
            endpoint: "unsaved",
            name: Name::Own,
            surname: None,
            photo: None,
            created_at: 5,
            updated_at: 5,
            saved: false,
        },
        V18Row {
            what: "the label with a photo",
            endpoint: "photo",
            name: Name::Own,
            surname: None,
            photo: Some(&[0xFF, 0xD8]),
            created_at: 5,
            updated_at: 5,
            saved: true,
        },
        V18Row {
            what: "the label with a surname",
            endpoint: "surname",
            name: Name::Own,
            surname: Some("Lovelace"),
            photo: None,
            created_at: 5,
            updated_at: 5,
            saved: true,
        },
        V18Row {
            what: "written since its first write",
            endpoint: "rewritten",
            name: Name::Own,
            surname: None,
            photo: None,
            created_at: 5,
            updated_at: 6,
            saved: true,
        },
        V18Row {
            what: "an added identity's card written once with a name",
            endpoint: "named",
            name: Name::Text("Ada"),
            surname: None,
            photo: None,
            created_at: 5,
            updated_at: 5,
            saved: true,
        },
        V18Row {
            what: "another identity's id as the name",
            endpoint: "foreign",
            name: Name::IdOf("other"),
            surname: None,
            photo: None,
            created_at: 5,
            updated_at: 5,
            saved: true,
        },
        V18Row {
            what: "the first identity's card from before v14",
            endpoint: FIRST,
            name: Name::Text("human"),
            surname: None,
            photo: None,
            created_at: 5,
            updated_at: 5,
            saved: false,
        },
        V18Row {
            what: "the first identity's card from before v14, written since",
            endpoint: FIRST,
            name: Name::Text("human"),
            surname: None,
            photo: None,
            created_at: 5,
            updated_at: 6,
            saved: true,
        },
        V18Row {
            what: "the first identity's card from before v14, with a surname",
            endpoint: FIRST,
            name: Name::Text("human"),
            surname: Some("Lovelace"),
            photo: None,
            created_at: 5,
            updated_at: 5,
            saved: true,
        },
        V18Row {
            what: "the first identity's card named by another identity's id",
            endpoint: FIRST,
            name: Name::IdOf("other"),
            surname: None,
            photo: None,
            created_at: 5,
            updated_at: 5,
            saved: true,
        },
    ];
    for row in &rows {
        let dir = common::private_tempdir();
        let path = path_in(&dir);
        drop(open(&path));
        let conn = rusqlite::Connection::open(&path).expect("a second connection");
        conn.execute_batch(common::UNDO_V19).expect("back to v18");
        // No open makes the first identity's card: none is
        // there to collide with a row written here.
        let id = endpoint_id(row.endpoint);
        conn.execute(
            "INSERT INTO own_cards (endpoint_id, name, surname, photo, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                id.as_str(),
                match row.name {
                    Name::Own => id.as_str().to_owned(),
                    Name::Text(name) => name.to_owned(),
                    Name::IdOf(other) => endpoint_id(other).as_str().to_owned(),
                },
                row.surname,
                row.photo,
                row.created_at,
                row.updated_at
            ],
        )
        .expect("a v18 row");
        drop(conn);
        assert_eq!(version(&path), 18, "{}", row.what);

        let store = open(&path);
        assert_eq!(version(&path), SCHEMA_VERSION, "{}", row.what);
        let card = store.own_card(&id).expect("read").expect("kept");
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
