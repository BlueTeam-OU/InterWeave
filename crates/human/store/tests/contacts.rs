// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Contacts built from accepted cards (plan §29 step 2 and exit gate
//! (b); ADR-0059 decisions 3-4, ADR-0061 decision 4, ADR-0063 decision
//! 4): the store's writers keep the rules no constraint can.

#![allow(clippy::expect_used, clippy::panic)]

mod common;

use interweave_human_core::NameKeys;
use interweave_human_store::{
    AcceptUndone, AcceptedCard, ContactListing, ContactRestored, HumanStore, KeyStanding,
    MoveUndone, OwnCard, PhotoAccepted, RouteDeleted, RouteMoved, RouteRemoved, RouteRestored,
    StoreOptions, ValueSource, name_key,
};
use interweave_transport_api::{EndpointId, TransportIdentity};
use rusqlite::OptionalExtension;

const P: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
const Q: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";

fn peer(s: &str) -> TransportIdentity {
    TransportIdentity::parse(s).expect("a PeerId")
}

fn endpoint(s: &str) -> EndpointId {
    interweave_test_support::endpoint_keys::endpoint_id(s)
}

fn store() -> (tempfile::TempDir, HumanStore) {
    let dir = common::private_tempdir();
    let store = HumanStore::open(
        &dir.path().join("state").join("human.sqlite3"),
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    (dir, store)
}

fn card<'a>(
    peer: &'a TransportIdentity,
    endpoint: &'a EndpointId,
    name: &'a str,
    key: u8,
) -> AcceptedCard<'a> {
    AcceptedCard {
        peer,
        endpoint,
        name,
        surname: None,
        identity_key: [key; 32],
        photo: None,
    }
}

#[test]
fn a_valid_card_accepted_creates_the_contact_with_its_route_and_key() {
    let (_dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let accepted = store
        .accept_card(
            &AcceptedCard {
                surname: Some("Lovelace"),
                ..card(&p, &human, "Ada", 1)
            },
            10,
        )
        .expect("accepted");
    assert!(accepted.created);
    assert_eq!(
        accepted.name, "Ada Lovelace",
        "created: the card's full name"
    );
    let contact = store
        .contact(&accepted.contact_id)
        .expect("read")
        .expect("there");
    assert_eq!(
        contact.display_name, "Ada Lovelace",
        "the name, a space, the surname"
    );
    assert_eq!(contact.name_source, ValueSource::Card);
    assert_eq!(contact.name_at, Some(10));
    assert_eq!(contact.routes.len(), 1);
    assert_eq!(
        contact.routes[0].identity_key,
        Some([1; 32]),
        "the first card records the key"
    );
    assert_eq!(
        store
            .contact_for_route(&p, &human)
            .expect("read")
            .map(|c| c.contact_id),
        Some(accepted.contact_id)
    );
}

#[test]
fn a_second_card_from_the_same_route_updates_it_and_overwrites_no_local_edit() {
    let (_dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let first = store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("first");
    let second = store
        .accept_card(&card(&p, &human, "Ada L.", 1), 20)
        .expect("second");
    assert!(!second.created);
    assert_eq!(second.name, "Ada L.", "updated: the card's name now");
    assert_eq!(second.contact_id, first.contact_id);
    assert_eq!(second.key, KeyStanding::Same);
    assert_eq!(
        store
            .contact(&first.contact_id)
            .expect("read")
            .expect("there")
            .display_name,
        "Ada L."
    );

    // The person edits the name; a later card leaves it.
    assert!(
        store
            .set_contact_name(&first.contact_id, "Countess", 30)
            .expect("edited")
    );
    let third = store
        .accept_card(&card(&p, &human, "Ada again", 1), 40)
        .expect("third");
    assert!(third.name_kept);
    assert_eq!(third.name, "Countess", "kept: the person's name stands");
    let contact = store
        .contact(&first.contact_id)
        .expect("read")
        .expect("there");
    assert_eq!(
        contact.display_name, "Countess",
        "a local edit is never overwritten by a card"
    );
    assert_eq!(contact.name_source, ValueSource::Person);
    assert_eq!(
        contact.name_at,
        Some(30),
        "and the contact page can say when"
    );
    assert_eq!(
        store.contacts().expect("read").len(),
        1,
        "one contact still"
    );
}

#[test]
fn two_same_name_cards_from_two_peer_ids_are_two_contacts_and_each_names_the_other() {
    let (_dir, mut store) = store();
    let (p, q, human) = (peer(P), peer(Q), endpoint("human"));
    let from_p = store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("from P");
    let from_q = card(&q, &human, "Ada", 2);
    let standing = store.card_standing(&from_q).expect("standing");
    assert!(
        standing.updates.is_none(),
        "Q's route is held by no contact"
    );
    assert_eq!(
        standing.same_name.len(),
        1,
        "the same-name note names P's contact"
    );
    assert_eq!(standing.same_name[0].contact_id, from_p.contact_id, "P's");
    let second = store.accept_card(&from_q, 20).expect("from Q");
    assert!(second.created, "a second contact, never a merge");
    assert_eq!(store.contacts().expect("read").len(), 2);
}

/// Contact-cards design 5.4.1's key: each spelling the design names is
/// the same name as "Anna", and a different name is not.
#[test]
fn a_lookalike_spelling_is_the_same_name_and_another_name_is_not() {
    let anna = name_key("Anna Rossi");
    for (why, spelling) in [
        ("a Cyrillic A", "\u{410}nna Rossi"),
        ("a no-break space", "Anna\u{a0}Rossi"),
        ("fullwidth letters", "\u{ff21}nna Rossi"),
        (
            "a circled letter, one only NFKC unifies",
            "\u{24b6}nna Rossi",
        ),
        ("a mathematical bold letter", "\u{1d400}nna Rossi"),
        ("another case", "anna ROSSI"),
        ("runs of white space and its ends", " Anna \t  Rossi "),
    ] {
        assert_eq!(name_key(spelling), anna, "{why}");
    }
    assert_ne!(name_key("Anne Rossi"), anna, "the control: another name");
    assert_eq!(
        name_key("\u{ff8a}\u{ff85}"),
        name_key("\u{30cf}\u{30ca}"),
        "halfwidth katakana"
    );
}

#[test]
fn a_lookalike_name_on_another_peer_id_is_named_as_the_same_name() {
    let (_dir, mut store) = store();
    let (p, q, human) = (peer(P), peer(Q), endpoint("human"));
    store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("from P");
    let lookalike = store
        .card_standing(&card(&q, &human, "\u{410}da", 2))
        .expect("standing");
    assert_eq!(
        lookalike.same_name.len(),
        1,
        "a Cyrillic A is the same name"
    );
    assert_eq!(lookalike.same_name[0].display_name, "Ada", "as stored");
    let other = store
        .card_standing(&card(&q, &human, "Ida", 2))
        .expect("standing");
    assert!(other.same_name.is_empty(), "the control: another name");
}

/// Design s9 item 7's pairs are the store's test vectors (STATE.md,
/// schema v12): a card named one of a pair, on another `PeerId`, names
/// the contact named the other as the same name -- each pair through the
/// key that joins it, the case key ("Ian"/"ian"), the shape key alone
/// ("Alſie"/"Alfie"), the compatibility shape key alone ("J０hn"/"John"),
/// and the shape keys ("Βob"/"Bob" and the rest) -- in both directions,
/// and no key joins the controls. Mutations: each key's equality dropped
/// from `SAME_NAME`; `SAME_NAME` comparing the shape key with the case
/// key's column.
#[test]
fn the_design_s_pairs_are_the_same_name_by_the_key_that_joins_them() {
    for (a, b, same) in [
        ("\u{a4ee}da", "Ada", true),
        ("\u{13a0}ave", "Dave", true),
        ("\u{a4df}ax", "Max", true),
        ("\u{392}ob", "Bob", true),
        ("Al\u{17f}ie", "Alfie", true),
        ("Ian", "ian", true),
        ("J\u{ff10}hn", "John", true),
        ("Mia", "Max", false),
        ("Hanna Rossi", "Anna Rossi", false),
    ] {
        for (stored, carded) in [(a, b), (b, a)] {
            let (_dir, mut store) = store();
            let (p, q, human) = (peer(P), peer(Q), endpoint("human"));
            store
                .accept_card(&card(&p, &human, stored, 1), 10)
                .expect("from P");
            let standing = store
                .card_standing(&card(&q, &human, carded, 2))
                .expect("standing");
            let named: Vec<&str> = standing
                .same_name
                .iter()
                .map(|c| c.display_name.as_str())
                .collect();
            let expected: &[&str] = if same { &[stored] } else { &[] };
            assert_eq!(named, expected, "{carded:?} against {stored:?}");
        }
    }
}

#[test]
fn a_card_on_another_route_of_a_known_peer_id_makes_its_own_contact_and_names_the_one_sharing_its_node()
 {
    let (_dir, mut store) = store();
    let (p, human, work) = (peer(P), endpoint("human"), endpoint("work"));
    let first = store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("human");
    let at_work = card(&p, &work, "Ada at work", 3);
    let standing = store.card_standing(&at_work).expect("standing");
    assert!(standing.updates.is_none());
    assert_eq!(standing.shares_node.len(), 1);
    assert_eq!(standing.shares_node[0].contact_id, first.contact_id);
    assert!(
        standing.same_name.is_empty(),
        "a node-sharing contact is not a same-name one"
    );
    let second = store.accept_card(&at_work, 20).expect("work");
    assert!(second.created);
    assert_ne!(second.contact_id, first.contact_id);
    for contact in store.contacts().expect("read") {
        assert_eq!(
            contact.routes.len(),
            1,
            "a contact never holds two routes of one PeerId"
        );
    }
}

/// ADR-0067 decision 5: an `EndpointId` derives from its key, so no card
/// of a route carries a key other than the one it recorded, and there is
/// no key change to offer. A route recording another key is a damaged
/// row: its proposal and its Accept are refused, and the Accept writes
/// nothing -- the recorded key, the name and the photo stay, and no row
/// anywhere is added or changed.
#[test]
fn a_recorded_key_that_differs_from_its_routes_card_is_refused_and_nothing_is_written() {
    let (dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let first = store
        .accept_card(
            &AcceptedCard {
                photo: Some(b"photo one"),
                ..card(&p, &human, "Ada", 1)
            },
            10,
        )
        .expect("first");
    let path = dir.path().join("state").join("human.sqlite3");
    // The damage no writer makes: the route's key, planted by hand.
    rusqlite::Connection::open(&path)
        .expect("raw")
        .execute(
            "UPDATE contact_routes SET identity_key = ?1 WHERE contact_id = ?2",
            rusqlite::params![[7_u8; 32].as_slice(), first.contact_id],
        )
        .expect("planted");
    let dump = |path: &std::path::Path| -> Vec<String> {
        let conn = rusqlite::Connection::open(path).expect("raw");
        let mut rows = Vec::new();
        for table in ["contacts", "contact_routes"] {
            let mut stmt = conn
                .prepare(&format!("SELECT * FROM {table}"))
                .expect("select");
            let width = stmt.column_count();
            let mut found = stmt.query([]).expect("query");
            while let Some(row) = found.next().expect("row") {
                let values: Vec<String> = (0..width)
                    .map(|i| format!("{:?}", row.get_ref(i).expect("value")))
                    .collect();
                rows.push(format!("{table}: {}", values.join(" | ")));
            }
        }
        rows
    };
    let before = dump(&path);
    let contact_before = store
        .contact(&first.contact_id)
        .expect("read")
        .expect("there");

    let card_of_the_route = AcceptedCard {
        photo: Some(b"photo two"),
        ..card(&p, &human, "Ada L.", 1)
    };
    assert!(
        matches!(
            store.card_standing(&card_of_the_route),
            Err(interweave_human_store::StoreError::Corrupt(_))
        ),
        "no proposal is made from a damaged route"
    );
    let refused = store.accept_card(&card_of_the_route, 20);
    assert!(
        matches!(refused, Err(interweave_human_store::StoreError::Corrupt(_))),
        "the Accept is refused, never a replace: {refused:?}"
    );
    let contact_after = store
        .contact(&first.contact_id)
        .expect("read")
        .expect("there");
    assert_eq!(
        contact_after.routes[0].identity_key,
        Some([7; 32]),
        "the recorded key stays"
    );
    assert_eq!(contact_after, contact_before, "the name and the photo stay");
    assert_eq!(dump(&path), before, "and no row anywhere changed");
}

/// The control of the refusal above: the first card records the key on
/// a route that records none -- emptied by hand here, since no v14 writer
/// leaves a route without a key -- and
/// the same key again is the same identity. Undo writes back no key.
#[test]
fn the_first_card_on_an_unrecorded_route_records_its_key_and_its_undo_writes_back_none() {
    let (dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let first = store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("first");
    rusqlite::Connection::open(dir.path().join("state").join("human.sqlite3"))
        .expect("raw")
        .execute(
            "UPDATE contact_routes SET identity_key = NULL WHERE contact_id = ?1",
            [&first.contact_id],
        )
        .expect("unrecorded");
    let recorded = store
        .accept_card(&card(&p, &human, "Ada", 9), 20)
        .expect("recorded");
    assert!(!recorded.created);
    assert_eq!(recorded.key, KeyStanding::Unrecorded);
    let key = |store: &HumanStore| {
        store
            .contact(&first.contact_id)
            .expect("read")
            .expect("there")
            .routes[0]
            .identity_key
    };
    assert_eq!(key(&store), Some([9; 32]), "the first card records its key");
    assert_eq!(
        store
            .card_standing(&card(&p, &human, "Ada", 9))
            .expect("standing")
            .key,
        KeyStanding::Same,
        "and its card again is the same identity"
    );
    assert!(store.undo_accept(&recorded.undo).expect("undone"));
    assert_eq!(key(&store), None, "undo writes back the route's none");
}

#[test]
fn a_card_whose_key_a_contact_holds_on_another_peer_id_says_so_and_groups_nothing() {
    let (_dir, mut store) = store();
    let (p, q, human) = (peer(P), peer(Q), endpoint("human"));
    let first = store
        .accept_card(&card(&p, &human, "Ada", 5), 10)
        .expect("P");
    let standing = store
        .card_standing(&card(&q, &human, "Ada", 5))
        .expect("standing");
    assert_eq!(standing.key_matches.len(), 1);
    assert_eq!(standing.key_matches[0].contact_id, first.contact_id);
    assert_eq!(
        standing.key,
        KeyStanding::Unrecorded,
        "a new route, whose key nothing records"
    );
    let second = store
        .accept_card(&card(&q, &human, "Ada", 5), 20)
        .expect("Q");
    assert!(second.created, "the matching key groups nothing on its own");
}

#[test]
fn an_identitys_own_card_and_when_a_conversation_shared_it() {
    let (_dir, mut store) = store();
    let human = endpoint("human");
    let made = store.ensure_own_card(&human, 1).expect("made");
    assert_eq!(
        made.name,
        human.as_str(),
        "the identity's id until the person writes a name"
    );
    let edited = OwnCard {
        name: "Grace".to_owned(),
        surname: Some("Hopper".to_owned()),
        photo: Some(vec![0xFF, 0xD8]),
        ..made
    };
    store.set_own_card(&edited, 2).expect("edited");
    assert_eq!(store.own_card(&human).expect("read"), Some(edited.clone()));
    assert_eq!(
        store.ensure_own_card(&human, 3).expect("kept"),
        edited,
        "never replaced once made"
    );

    let p = peer(P);
    assert_eq!(store.card_shared_at(&p, &human).expect("read"), None);
    store.mark_card_shared(&p, &human, 50).expect("shared");
    store
        .mark_card_shared(&p, &human, 60)
        .expect("shared again");
    assert_eq!(store.card_shared_at(&p, &human).expect("read"), Some(60));
}

#[test]
fn an_accepted_photo_is_kept_as_bytes_and_a_photo_the_person_set_is_never_replaced() {
    let (_dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let with = |photo: &'static [u8]| AcceptedCard {
        photo: Some(photo),
        ..card(&p, &human, "Ada", 1)
    };
    let first = store.accept_card(&with(b"jpeg one"), 10).expect("first");
    let contact = store
        .contact(&first.contact_id)
        .expect("read")
        .expect("there");
    assert_eq!(contact.photo.as_deref(), Some(b"jpeg one".as_slice()));
    assert_eq!(contact.photo_source, Some(ValueSource::Card));
    store.accept_card(&with(b"jpeg two"), 20).expect("second");
    let contact = store
        .contact(&first.contact_id)
        .expect("read")
        .expect("there");
    assert_eq!(
        contact.photo.as_deref(),
        Some(b"jpeg two".as_slice()),
        "a card's photo follows the card"
    );
    assert!(
        store
            .set_contact_photo(&first.contact_id, Some(b"mine"), 30)
            .expect("set")
    );
    let third = store.accept_card(&with(b"jpeg three"), 40).expect("third");
    assert_eq!(third.photo, PhotoAccepted::Kept);
    let contact = store
        .contact(&first.contact_id)
        .expect("read")
        .expect("there");
    assert_eq!(
        contact.photo.as_deref(),
        Some(b"mine".as_slice()),
        "the person's photo stands"
    );
    assert_eq!(contact.photo_source, Some(ValueSource::Person));
}

#[test]
fn an_accept_with_no_photo_says_it_removed_a_cards_photo_and_only_that() {
    // Design 5.4.2: the confirmation row says the previous photo went too
    // only when Accept took away a photo the person did not choose.
    let (_dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let with = |photo: Option<&'static [u8]>| AcceptedCard {
        photo,
        ..card(&p, &human, "Ada", 1)
    };
    let first = store.accept_card(&with(None), 10).expect("created");
    assert_eq!(first.photo, PhotoAccepted::Written, "created");
    let none_over_none = store.accept_card(&with(None), 20).expect("none");
    assert_eq!(
        none_over_none.photo,
        PhotoAccepted::Written,
        "nothing was there to remove"
    );
    store.accept_card(&with(Some(b"jpeg")), 30).expect("photo");
    let removed = store.accept_card(&with(None), 40).expect("removed");
    assert_eq!(
        removed.photo,
        PhotoAccepted::Removed,
        "the card's photo went"
    );
    let contact = store
        .contact(&first.contact_id)
        .expect("read")
        .expect("there");
    assert_eq!(contact.photo, None);
    assert!(store.undo_accept(&removed.undo).expect("undone"));
    let contact = store
        .contact(&first.contact_id)
        .expect("read")
        .expect("there");
    assert_eq!(
        contact.photo.as_deref(),
        Some(b"jpeg".as_slice()),
        "Undo gives the photo back"
    );
    assert!(
        store
            .set_contact_photo(&first.contact_id, Some(b"mine"), 50)
            .expect("set")
    );
    let kept = store.accept_card(&with(None), 60).expect("kept");
    assert_eq!(kept.photo, PhotoAccepted::Kept, "the person's photo stays");
}

#[test]
fn a_deleted_contact_takes_its_routes_and_keys_and_a_later_card_starts_afresh() {
    let (_dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let first = store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("accepted");
    let other = store
        .accept_card(&card(&peer(Q), &human, "Grace", 2), 11)
        .expect("accepted");
    assert!(store.delete_contact(&first.contact_id).expect("deleted"));
    assert!(store.contact(&first.contact_id).expect("read").is_none());
    assert!(
        store.contact_for_route(&p, &human).expect("read").is_none(),
        "its route went with it"
    );
    assert!(
        store.contact(&other.contact_id).expect("read").is_some(),
        "and nothing else"
    );
    assert!(
        !store.delete_contact(&first.contact_id).expect("asked"),
        "a second delete finds nothing"
    );
    let again = store
        .accept_card(&card(&p, &human, "Ada", 3), 20)
        .expect("accepted again");
    assert!(again.created, "a new contact");
    assert_eq!(
        again.key,
        KeyStanding::Unrecorded,
        "no key survives the delete"
    );
}

#[test]
fn a_deleted_contact_leaves_both_files_before_the_call_returns() {
    const GONE: &str = "Zebulon-deleted-marker";
    const STAYS: &str = "Quentin-kept-marker";
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let holds = |p: &std::path::Path| {
        std::fs::read(p).is_ok_and(|bytes| bytes.windows(GONE.len()).any(|w| w == GONE.as_bytes()))
    };
    let wal = path.with_extension("sqlite3-wal");
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    let (p, human) = (peer(P), endpoint("human"));
    let gone = store
        .accept_card(&card(&p, &human, GONE, 1), 10)
        .expect("accepted");
    store
        .accept_card(&card(&peer(Q), &human, STAYS, 2), 11)
        .expect("accepted");
    drop(store);
    assert!(
        holds(&path),
        "the setup: the name reached the database file"
    );
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopens");
    assert!(store.delete_contact(&gone.contact_id).expect("deleted"));
    // Still open: the bound is the delete itself.
    assert!(
        !holds(&path) && !holds(&wal),
        "the deleted name left both files"
    );
    let control = [&path, &wal].iter().any(|f| {
        std::fs::read(f)
            .is_ok_and(|bytes| bytes.windows(STAYS.len()).any(|w| w == STAYS.as_bytes()))
    });
    assert!(control, "the control: the search sees a kept contact");
    drop(store);
}

/// When the photo came, as the contact page says it beside where from:
/// the card's Accept, then the person's removal, which a later card's
/// photo leaves alone.
#[test]
fn a_photo_records_when_it_was_set_and_a_later_card_keeps_the_persons_time() {
    let (_dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let first = store
        .accept_card(
            &AcceptedCard {
                photo: Some(b"jpeg"),
                ..card(&p, &human, "Ada", 1)
            },
            10,
        )
        .expect("accepted");
    let read = |store: &HumanStore| {
        store
            .contact(&first.contact_id)
            .expect("read")
            .expect("there")
    };
    let contact = read(&store);
    assert_eq!(contact.photo_source, Some(ValueSource::Card));
    assert_eq!(contact.photo_at, Some(10));

    assert!(
        store
            .set_contact_photo(&first.contact_id, None, 30)
            .expect("removed")
    );
    store
        .accept_card(
            &AcceptedCard {
                photo: Some(b"jpeg2"),
                ..card(&p, &human, "Ada", 1)
            },
            40,
        )
        .expect("a later card");
    let contact = read(&store);
    assert_eq!(contact.photo_source, Some(ValueSource::Person));
    assert_eq!(contact.photo_at, Some(30), "the person's removal, and when");
    assert_eq!(contact.photo, None);
}

/// Undo after an Accept that created the contact (contact-cards design
/// section 5.4.2): the contact and its route are gone, so the same card
/// is a first card again, and no other contact is touched.
#[test]
fn undo_of_an_accept_that_created_deletes_the_contact_and_its_route() {
    let (_dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let other = store
        .accept_card(&card(&peer(Q), &human, "Grace", 2), 5)
        .expect("accepted");
    let accepted = store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("accepted");
    assert_eq!(accepted.undo.contact_id(), accepted.contact_id);
    assert!(store.undo_accept(&accepted.undo).expect("undone"));
    assert!(store.contact(&accepted.contact_id).expect("read").is_none());
    assert!(store.contact_for_route(&p, &human).expect("read").is_none());
    assert_eq!(
        store
            .card_standing(&card(&p, &human, "Ada", 1))
            .expect("standing")
            .key,
        KeyStanding::Unrecorded,
        "no key stays behind"
    );
    assert!(
        store.contact(&other.contact_id).expect("read").is_some(),
        "the control: another contact stays"
    );
}

/// Undo after an Accept that updated a contact: the name, the photo, the
/// times and the route's key are what they were before the Accept; a
/// contact deleted since is not made again.
#[test]
fn undo_of_an_accept_that_updated_writes_back_the_values_and_the_key_it_had() {
    let (_dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let photo: &[u8] = b"photo one";
    let first = store
        .accept_card(
            &AcceptedCard {
                photo: Some(photo),
                ..card(&p, &human, "Ada", 1)
            },
            10,
        )
        .expect("first");
    let before = store
        .contact(&first.contact_id)
        .expect("read")
        .expect("there");
    let changed = store
        .accept_card(
            &AcceptedCard {
                photo: Some(b"photo two"),
                ..card(&p, &human, "Ada L.", 1)
            },
            20,
        )
        .expect("a second card, accepted");
    assert_eq!(changed.key, KeyStanding::Same);
    assert!(store.undo_accept(&changed.undo).expect("undone"));
    let after = store
        .contact(&first.contact_id)
        .expect("read")
        .expect("there");
    assert_eq!(after, before, "every value as it was, the key included");
    assert_eq!(after.routes[0].identity_key, Some([1; 32]));

    assert!(store.delete_contact(&first.contact_id).expect("deleted"));
    assert!(
        !store.undo_accept(&changed.undo).expect("asked"),
        "nothing to undo on"
    );
    assert!(
        store.contacts().expect("read").is_empty(),
        "nothing made again"
    );
}

/// An Accept that updated a contact and recorded its route's key is
/// undone only while the route is still under that contact: once a Move
/// took the route to another contact the Undo is withheld, since the key
/// the Accept recorded stays on a route the Undo cannot reach, and nothing
/// is written (the contact's name and photo included). Mutation: the
/// `reset == 0` check removed, so the name comes back and the answer is
/// `Undone` with the key still on the moved route.
#[test]
fn an_accepts_undo_is_withheld_once_a_move_took_its_route_to_another_contact() {
    let (p, q, r, human) = (peer(P), peer(Q), peer(R), endpoint("human"));
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(&path, &human, StoreOptions::default()).expect("opens");
    let ada = store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("accepted");
    drop(store);
    seed_route(&path, &ada.contact_id, &q, &[7; 32]);
    rusqlite::Connection::open(&path)
        .expect("raw")
        .execute(
            "UPDATE contact_routes SET identity_key = NULL WHERE peer_id = ?1",
            [P],
        )
        .expect("unrecorded");
    let mut store = HumanStore::open(&path, &human, StoreOptions::default()).expect("reopens");
    let renamed = store
        .accept_card(
            &AcceptedCard {
                photo: Some(b"ada's new photo"),
                ..card(&p, &human, "Ada L.", 9)
            },
            20,
        )
        .expect("accepted");
    assert!(!renamed.created);
    assert_eq!(
        renamed.key,
        KeyStanding::Unrecorded,
        "the Accept records it"
    );
    let bea = store
        .accept_card(&card(&r, &human, "Bea", 3), 30)
        .expect("accepted");
    assert!(bea.created);
    moved(
        store
            .move_route(&ada.contact_id, &p, &human, &bea.contact_id, Some(false))
            .expect("asked"),
    );
    let contacts = table_rows(&path, "contacts");
    let routes = route_rows(&path);

    assert_eq!(
        store.undo_accept_outcome(&renamed.undo).expect("asked"),
        AcceptUndone::Withheld
    );
    assert_eq!(
        table_rows(&path, "contacts"),
        contacts,
        "name and photo kept"
    );
    assert_eq!(route_rows(&path), routes, "route rows unchanged");
    assert!(!store.undo_accept(&renamed.undo).expect("asked"));
}

/// An Accept that updated a contact and found its route's key already
/// recorded wrote nothing to the route, so the Undo has no key to reset
/// and the contact's values alone are exact: it commits as `Undone` even
/// once a Move took the route to another contact, and the moved route
/// keeps its key under its new contact. Mutation: the `key.is_none()` gate
/// removed from the withhold, so the answer is `Withheld` and the name
/// stays.
#[test]
fn an_accepts_undo_of_a_recorded_key_commits_once_a_move_took_its_route() {
    let (p, q, r, human) = (peer(P), peer(Q), peer(R), endpoint("human"));
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(&path, &human, StoreOptions::default()).expect("opens");
    let ada = store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("accepted");
    drop(store);
    seed_route(&path, &ada.contact_id, &q, &[7; 32]);
    let mut store = HumanStore::open(&path, &human, StoreOptions::default()).expect("reopens");
    let before = store
        .contact(&ada.contact_id)
        .expect("read")
        .expect("there");
    let renamed = store
        .accept_card(
            &AcceptedCard {
                photo: Some(b"ada's new photo"),
                ..card(&p, &human, "Ada L.", 1)
            },
            20,
        )
        .expect("accepted");
    assert!(!renamed.created);
    assert_eq!(renamed.key, KeyStanding::Same, "the key was recorded");
    assert_ne!(
        store
            .contact(&ada.contact_id)
            .expect("read")
            .expect("there")
            .display_name,
        before.display_name,
        "the Accept changed the name"
    );
    let bea = store
        .accept_card(&card(&r, &human, "Bea", 3), 30)
        .expect("accepted");
    moved(
        store
            .move_route(&ada.contact_id, &p, &human, &bea.contact_id, Some(false))
            .expect("asked"),
    );
    let routes = route_rows(&path);

    assert_eq!(
        store.undo_accept_outcome(&renamed.undo).expect("asked"),
        AcceptUndone::Undone
    );
    let after = store
        .contact(&ada.contact_id)
        .expect("read")
        .expect("there");
    assert_eq!(after.display_name, before.display_name);
    assert_eq!(after.photo, before.photo);
    assert_eq!(route_rows(&path), routes, "route rows unchanged");
    let bea_now = store
        .contact(&bea.contact_id)
        .expect("read")
        .expect("there");
    assert!(
        bea_now
            .routes
            .iter()
            .any(|route| route.identity_key == Some([1; 32])),
        "the moved route keeps its key under its new contact"
    );
}

/// The share-again list's source: every conversation that recorded a
/// share of the card, most recently shared first, and none other.
#[test]
fn the_conversations_a_card_was_shared_in_come_most_recent_first() {
    let (_dir, mut store) = store();
    let human = endpoint("human");
    assert!(store.cards_shared().expect("read").is_empty());
    store
        .mark_card_shared(&peer(P), &human, 10)
        .expect("shared");
    store
        .mark_card_shared(&peer(Q), &human, 20)
        .expect("shared");
    assert_eq!(
        store.cards_shared().expect("read"),
        vec![(peer(Q), human.clone(), 20), (peer(P), human, 10)]
    );
}

/// A second route under `contact_id`, written past the store: a Move
/// makes one only from another contact's route, and these tests want
/// the row with a key of their choosing, so it is inserted as the
/// store's own writer inserts a route.
fn seed_route(path: &std::path::Path, contact_id: &str, peer: &TransportIdentity, key: &[u8]) {
    let conn = rusqlite::Connection::open(path).expect("open");
    conn.execute(
        "INSERT INTO contact_routes (contact_id, local_endpoint_id, peer_id, endpoint_id, identity_key)
         VALUES (?1, ?4, ?2, ?4, ?3)",
        rusqlite::params![
            contact_id,
            peer.as_str(),
            key,
            interweave_test_support::endpoint_keys::endpoint_id("human").as_str()
        ],
    )
    .expect("seeded");
}

/// Architect-cto's ruling M5: an Accept's Undo deletes only what that
/// Accept wrote. A contact it created that holds another route now (one
/// a Move put under it), or holds another route in place of its own, is
/// not deleted: the Undo is withheld and nothing is written. Mutation:
/// the Created arm deletes the contact unconditionally (the code before
/// the ruling), and the foreign route's row goes with it.
#[test]
fn an_accepts_undo_never_deletes_a_route_the_accept_did_not_write() {
    let (p, q, human) = (peer(P), peer(Q), endpoint("human"));
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(&path, &human, StoreOptions::default()).expect("opens");
    let ada = store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("accepted");
    assert!(ada.created);
    drop(store);
    seed_route(&path, &ada.contact_id, &q, &[7; 32]);
    let mut store = HumanStore::open(&path, &human, StoreOptions::default()).expect("reopens");

    // Beside the Accept's own route.
    let rows = route_rows(&path);
    assert_eq!(rows.len(), 2, "the setup: Ada holds P and Q");
    assert_eq!(
        store.undo_accept_outcome(&ada.undo).expect("asked"),
        AcceptUndone::Withheld
    );
    assert_eq!(route_rows(&path), rows, "nothing written");
    assert!(store.contact(&ada.contact_id).expect("read").is_some());

    // In place of the Accept's own route: Ada holds Q alone.
    assert_eq!(
        store
            .delete_route(&ada.contact_id, &p, &human)
            .expect("deleted"),
        RouteDeleted::Deleted
    );
    let rows = route_rows(&path);
    assert_eq!(
        store.undo_accept_outcome(&ada.undo).expect("asked"),
        AcceptUndone::Withheld
    );
    assert!(!store.undo_accept(&ada.undo).expect("asked"));
    assert_eq!(route_rows(&path), rows, "nothing written");
    assert!(store.contact(&ada.contact_id).expect("read").is_some());

    // The control: a contact holding the Accept's route alone is
    // deleted, and once gone it is answered Gone.
    let bea = store
        .accept_card(&card(&p, &human, "Bea", 2), 20)
        .expect("accepted");
    assert!(bea.created);
    assert_eq!(
        store.undo_accept_outcome(&bea.undo).expect("asked"),
        AcceptUndone::Undone
    );
    assert!(store.contact(&bea.contact_id).expect("read").is_none());
    assert_eq!(
        store.undo_accept_outcome(&bea.undo).expect("asked"),
        AcceptUndone::Gone
    );
    assert_eq!(route_rows(&path), rows, "Ada's route untouched");
}

#[test]
fn a_deleted_route_leaves_both_files_and_the_last_is_refused() {
    // The second route's key, findable in the files.
    const KEY: [u8; 32] = *b"route-key-deleted-marker-0123456";
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let wal = path.with_extension("sqlite3-wal");
    let holds = |p: &std::path::Path| {
        std::fs::read(p).is_ok_and(|bytes| bytes.windows(KEY.len()).any(|w| w == KEY))
    };
    let (p, q, human) = (peer(P), peer(Q), endpoint("human"));
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    let ada = store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("accepted");
    drop(store);
    seed_route(&path, &ada.contact_id, &q, &KEY);
    assert!(
        holds(&path) || holds(&wal),
        "the setup: the key reached the files"
    );

    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopens");
    assert_eq!(
        store
            .delete_route(&ada.contact_id, &q, &endpoint("other"))
            .expect("asked"),
        RouteDeleted::NoSuchRoute
    );
    assert_eq!(
        store
            .delete_route("no-such-contact", &q, &human)
            .expect("asked"),
        RouteDeleted::NoSuchRoute
    );
    assert_eq!(
        store
            .delete_route(&ada.contact_id, &q, &human)
            .expect("deleted"),
        RouteDeleted::Deleted
    );
    assert!(
        !holds(&path) && !holds(&wal),
        "the route's key left both files"
    );
    let contact = store
        .contact(&ada.contact_id)
        .expect("read")
        .expect("stays");
    assert_eq!(contact.routes.len(), 1, "the other route stays");
    assert_eq!(contact.routes[0].peer, p);

    // The last route is the contact's: refused, nothing written.
    assert_eq!(
        store
            .delete_route(&ada.contact_id, &p, &human)
            .expect("asked"),
        RouteDeleted::LastRoute
    );
    let contact = store
        .contact(&ada.contact_id)
        .expect("read")
        .expect("stays");
    assert_eq!(contact.routes.len(), 1);
    assert_eq!(contact.routes[0].identity_key, Some([1; 32]));
}

/// Every column of every route row of the store, in a stable order: what
/// a removal's Undo must give back whole.
fn route_rows(path: &std::path::Path) -> Vec<Vec<rusqlite::types::Value>> {
    let conn = rusqlite::Connection::open(path).expect("open");
    let mut stmt = conn
        .prepare("SELECT * FROM contact_routes ORDER BY contact_id, peer_id, endpoint_id")
        .expect("prepared");
    let width = stmt.column_count();
    stmt.query_map([], |row| {
        (0..width)
            .map(|i| row.get::<_, rusqlite::types::Value>(i))
            .collect::<rusqlite::Result<Vec<_>>>()
    })
    .expect("read")
    .collect::<rusqlite::Result<Vec<_>>>()
    .expect("rows")
}

/// Ada (accepted on P) given a second route on Q with `device_label`,
/// `verification_note`, `last_seen` and a key set, in a store reopened
/// after the seed.
fn ada_with_two_routes() -> (tempfile::TempDir, std::path::PathBuf, HumanStore, String) {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let human = endpoint("human");
    let mut store = HumanStore::open(&path, &human, StoreOptions::default()).expect("opens");
    let ada = store
        .accept_card(&card(&peer(P), &human, "Ada", 1), 10)
        .expect("accepted");
    drop(store);
    seed_route(&path, &ada.contact_id, &peer(Q), &[7; 32]);
    let conn = rusqlite::Connection::open(&path).expect("open");
    conn.execute(
        "UPDATE contact_routes SET device_label = 'laptop', verification_note = 'met',
                last_seen = 1234 WHERE peer_id = ?1",
        rusqlite::params![Q],
    )
    .expect("columns set");
    drop(conn);
    let store = HumanStore::open(&path, &human, StoreOptions::default()).expect("reopens");
    (dir, path, store, ada.contact_id)
}

/// Removes Ada's route on Q for its Undo.
fn remove_q(store: &mut HumanStore, ada: &str) -> interweave_human_store::RemovedRoute {
    match store
        .delete_route_for_undo(ada, &peer(Q), &endpoint("human"))
        .expect("asked")
    {
        RouteRemoved::Removed(removed) => removed,
        other => panic!("the route is removed, not {other:?}"),
    }
}

/// Identities design section 10: Remove from this contact's Undo puts
/// the route back with its key and every column it had. Mutation: the
/// restore inserts only the key columns.
#[test]
fn a_removed_route_is_written_back_with_its_key_and_every_column() {
    let (_dir, path, mut store, ada) = ada_with_two_routes();
    let before = route_rows(&path);
    let removed = remove_q(&mut store, &ada);
    assert_eq!(removed.contact_id(), ada);
    assert_eq!(route_rows(&path).len(), 1, "the route left");
    assert_eq!(
        store.restore_route(&removed).expect("asked"),
        RouteRestored::Restored
    );
    assert_eq!(route_rows(&path), before, "every column as it was");
    assert_eq!(
        store.restore_route(&removed).expect("asked"),
        RouteRestored::RouteTaken,
        "written once"
    );
    assert_eq!(route_rows(&path), before);
    assert_eq!(
        store
            .delete_route_for_undo(&ada, &peer(Q), &endpoint("other"))
            .expect("asked"),
        RouteRemoved::NoSuchRoute
    );
}

/// Section 10: the Undo is refused once the route is under another
/// contact (an Accept on it makes one), nothing written and the store
/// healthy. Mutation: the route check dropped, the UNIQUE error
/// surfacing as a `StoreError`.
#[test]
fn a_removed_routes_undo_is_refused_once_it_is_under_another_contact() {
    let (_dir, path, mut store, ada) = ada_with_two_routes();
    let removed = remove_q(&mut store, &ada);
    let bea = store
        .accept_card(&card(&peer(Q), &endpoint("human"), "Bea", 2), 20)
        .expect("accepted");
    assert!(bea.created);
    let rows = route_rows(&path);
    assert_eq!(
        store.restore_route(&removed).expect("a typed answer"),
        RouteRestored::RouteTaken
    );
    assert_eq!(route_rows(&path), rows, "nothing written");
    assert!(store.contacts().is_ok(), "the store stays healthy");
}

/// The Debug of a removed route and of a moved route whose source was
/// deleted says which contacts and nothing the rows hold: no key, name or
/// photo reaches a log line. Mutation: `.field("row", &self.row)` on
/// `RemovedRoute`'s Debug, or `.field("deleted_source", ..)` on
/// `MovedRoute`'s.
#[test]
fn the_debug_of_a_removed_or_moved_route_names_no_key_name_or_photo() {
    let (_dir, _path, mut store, ada) = ada_with_two_routes();
    let removed = remove_q(&mut store, &ada);
    let shown = format!("{removed:?}");
    assert!(shown.contains(&ada), "it says which contact: {shown}");
    let key_bytes = format!("{:?}", [7_u8; 4]);
    let key_bytes = key_bytes.trim_matches(|c| c == '[' || c == ']');
    assert!(
        !shown.contains(key_bytes),
        "the recorded key stays out: {shown}"
    );

    let name = "Zenobia Quillfeather";
    let photo: &[u8] = b"quillphoto";
    let zed = store
        .accept_card(
            &AcceptedCard {
                photo: Some(photo),
                ..card(&peer(R), &endpoint("human"), name, 3)
            },
            20,
        )
        .expect("accepted");
    assert!(zed.created);
    let m = moved(
        store
            .move_route(
                &zed.contact_id,
                &peer(R),
                &endpoint("human"),
                &ada,
                Some(true),
            )
            .expect("asked"),
    );
    assert!(m.source_deleted(), "the source row is held");
    let shown = format!("{m:?}");
    assert!(shown.contains(&zed.contact_id) && shown.contains(&ada));
    assert!(!shown.contains("Zenobia"), "the name stays out: {shown}");
    assert!(
        !shown.contains("Quillfeather"),
        "the name stays out: {shown}"
    );
    let photo_bytes = format!("{:?}", &photo[..4]);
    let photo_bytes = photo_bytes.trim_matches(|c| c == '[' || c == ']');
    assert!(
        !shown.contains(photo_bytes) && !shown.contains("quillphoto"),
        "the photo stays out: {shown}"
    );
}

/// Section 10: the Undo is refused once its contact is deleted. Mutation:
/// the contact check dropped (the foreign key's error, or an orphan row).
#[test]
fn a_removed_routes_undo_is_refused_once_its_contact_is_deleted() {
    let (_dir, path, mut store, ada) = ada_with_two_routes();
    let removed = remove_q(&mut store, &ada);
    assert!(store.delete_contact(&ada).expect("deleted"));
    assert_eq!(
        store.restore_route(&removed).expect("a typed answer"),
        RouteRestored::ContactGone
    );
    assert!(route_rows(&path).is_empty(), "nothing written");
    assert!(store.contacts().is_ok(), "the store stays healthy");
}

/// Section 10: the Undo is refused once its contact holds another route
/// of the `PeerId`, since a contact holds one route per `PeerId`. Mutation:
/// the `PeerId` check dropped, the `UNIQUE(contact_id, peer_id)` error
/// surfacing as a `StoreError`.
#[test]
fn a_removed_routes_undo_is_refused_once_its_contact_holds_a_route_of_that_peer() {
    let (_dir, path, mut store, ada) = ada_with_two_routes();
    let removed = remove_q(&mut store, &ada);
    drop(store);
    // Another route of Q, on another EndpointId, comes under Ada, as a
    // Move will put one there.
    let conn = rusqlite::Connection::open(&path).expect("open");
    conn.execute(
        "INSERT INTO contact_routes (contact_id, local_endpoint_id, peer_id, endpoint_id)
         VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![
            ada,
            endpoint("human").as_str(),
            Q,
            endpoint("other").as_str()
        ],
    )
    .expect("seeded");
    drop(conn);
    let mut store =
        HumanStore::open(&path, &endpoint("human"), StoreOptions::default()).expect("reopens");
    let rows = route_rows(&path);
    assert_eq!(
        store.restore_route(&removed).expect("a typed answer"),
        RouteRestored::PeerHeld
    );
    assert_eq!(route_rows(&path), rows, "nothing written");
    assert!(store.contacts().is_ok(), "the store stays healthy");
}

/// Contact-cards design section 6.3: Delete's Undo writes the contact
/// and its routes back with the same values, provenance and keys, once;
/// a contact of its id there already is refused, nothing written.
/// Mutations: a route row not written back; the existence check dropped.
#[test]
fn a_deleted_contact_is_written_back_as_it_was_by_its_undo() {
    let (_dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let ada = store
        .accept_card(
            &AcceptedCard {
                photo: Some(b"jpeg"),
                ..card(&p, &human, "Ada", 1)
            },
            10,
        )
        .expect("accepted");
    assert!(
        store
            .set_contact_name(&ada.contact_id, "Countess", 20)
            .expect("named")
    );
    let before = store
        .contact(&ada.contact_id)
        .expect("read")
        .expect("there");
    let deleted = store
        .delete_contact_for_undo(&ada.contact_id)
        .expect("deleted")
        .expect("there was one");
    assert!(store.contact(&ada.contact_id).expect("read").is_none());
    assert_eq!(
        store.restore_contact(&deleted).expect("restored"),
        ContactRestored::Restored
    );
    assert_eq!(
        store.contact(&ada.contact_id).expect("read"),
        Some(before.clone()),
        "name, provenance, photo, route and key as they were"
    );
    assert_eq!(
        store
            .card_standing(&card(&p, &human, "Ada", 1))
            .expect("standing")
            .key,
        KeyStanding::Same,
        "the route's key is back"
    );
    assert_eq!(
        store.restore_contact(&deleted).expect("asked"),
        ContactRestored::Exists
    );
    assert_eq!(store.contacts().expect("read").len(), 1, "written once");
}

/// Section 6.3: the Undo never puts one route under two contacts. A card
/// accepted on the deleted contact's route after the delete makes its own
/// contact, and the Undo is refused, nothing written. Mutation: the
/// route check dropped.
#[test]
fn a_deleted_contacts_undo_is_refused_once_its_route_is_under_another() {
    let (_dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let ada = store
        .accept_card(&card(&p, &human, "Ada", 1), 10)
        .expect("accepted");
    let deleted = store
        .delete_contact_for_undo(&ada.contact_id)
        .expect("deleted")
        .expect("there was one");
    let again = store
        .accept_card(&card(&p, &human, "Ada", 2), 20)
        .expect("accepted again");
    assert!(again.created);
    assert_eq!(
        store.restore_contact(&deleted).expect("asked"),
        ContactRestored::RouteTaken
    );
    let contacts = store.contacts().expect("read");
    assert_eq!(contacts.len(), 1, "nothing written");
    assert_eq!(contacts[0].contact_id, again.contact_id);
    assert!(
        store.contact(&ada.contact_id).expect("read").is_none(),
        "the deleted contact stays deleted"
    );
}

/// Section 6.3: Remove photo marks the removal the person's, and its Undo
/// writes the bytes back with the source and time they had -- but never
/// over a photo the person set since. Mutations: the Undo's guard on the
/// removal dropped; the removal not recording the source it replaced.
#[test]
fn a_removed_photo_is_written_back_by_its_undo_and_never_over_a_later_one() {
    let (_dir, mut store) = store();
    let (p, human) = (peer(P), endpoint("human"));
    let ada = store
        .accept_card(
            &AcceptedCard {
                photo: Some(b"card jpeg"),
                ..card(&p, &human, "Ada", 1)
            },
            10,
        )
        .expect("accepted");
    let before = store
        .contact(&ada.contact_id)
        .expect("read")
        .expect("there");
    let removed = store
        .remove_contact_photo(&ada.contact_id, 20)
        .expect("removed")
        .expect("it had one");
    let now = store
        .contact(&ada.contact_id)
        .expect("read")
        .expect("there");
    assert_eq!(now.photo, None);
    assert_eq!(now.photo_source, Some(ValueSource::Person), "the person's");
    assert!(
        store
            .remove_contact_photo(&ada.contact_id, 21)
            .expect("asked")
            .is_none(),
        "no photo, nothing removed"
    );
    assert!(store.restore_contact_photo(&removed).expect("restored"));
    assert_eq!(
        store.contact(&ada.contact_id).expect("read"),
        Some(before),
        "bytes, source and time as they were"
    );

    let removed = store
        .remove_contact_photo(&ada.contact_id, 30)
        .expect("removed")
        .expect("it had one");
    assert!(
        store
            .set_contact_photo(&ada.contact_id, Some(b"chosen"), 40)
            .expect("chosen")
    );
    assert!(
        !store.restore_contact_photo(&removed).expect("asked"),
        "a photo set since stays"
    );
    assert_eq!(
        store
            .contact(&ada.contact_id)
            .expect("read")
            .expect("there")
            .photo
            .as_deref(),
        Some(b"chosen".as_slice())
    );
}

/// A contact's removed photo leaves both store files as a deleted
/// contact does, before the removal returns; what its Undo writes back is
/// the caller's, in memory. Mutation: the release dropped.
#[test]
fn a_removed_photo_leaves_both_files_before_the_call_returns() {
    const GONE: &[u8] = b"Zebulon-photo-marker";
    const STAYS: &str = "Quentin-kept-marker";
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let wal = path.with_extension("sqlite3-wal");
    let holds = |p: &std::path::Path, what: &[u8]| {
        std::fs::read(p).is_ok_and(|bytes| bytes.windows(what.len()).any(|w| w == what))
    };
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("opens");
    let (p, human) = (peer(P), endpoint("human"));
    let ada = store
        .accept_card(
            &AcceptedCard {
                photo: Some(GONE),
                ..card(&p, &human, STAYS, 1)
            },
            10,
        )
        .expect("accepted");
    drop(store);
    assert!(holds(&path, GONE), "the setup: the photo reached the file");
    let mut store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopens");
    let removed = store
        .remove_contact_photo(&ada.contact_id, 20)
        .expect("removed");
    assert!(removed.is_some());
    assert!(
        !holds(&path, GONE) && !holds(&wal, GONE),
        "the removed photo left both files"
    );
    assert!(
        holds(&path, STAYS.as_bytes()) || holds(&wal, STAYS.as_bytes()),
        "the control: the search sees the contact's name"
    );
    drop(store);
}

/// Schemas v10 and v12: every writer of a contact's display name -- a
/// new contact, a card's update, an accept undone, the person's rename, a
/// deleted contact restored -- leaves the three name keys those of the
/// name it wrote, as the file holds them. Each name written has keys that
/// differ from one another ("J０hn", "Alſie", "Ian"), so a writer putting
/// one key in another's column fails. Mutations: the rename without
/// `name_key`; the rename writing the case key into `shape_key`.
#[test]
fn every_writer_of_a_name_keeps_its_name_keys() {
    let (dir, mut store) = store();
    let path = dir.path().join("state").join("human.sqlite3");
    let keys_agree = |what: &str| {
        let conn = rusqlite::Connection::open(&path).expect("a reader beside the store");
        let rows: Vec<(String, NameKeys)> = conn
            .prepare("SELECT display_name, name_key, shape_key, compat_shape_key FROM contacts")
            .expect("prepare")
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    NameKeys {
                        case: r.get(1)?,
                        shape: r.get(2)?,
                        compat_shape: r.get(3)?,
                    },
                ))
            })
            .expect("query")
            .collect::<Result<_, _>>()
            .expect("rows");
        assert!(!rows.is_empty(), "{what}: control, a contact");
        for (name, keys) in rows {
            assert_eq!(keys, NameKeys::of(&name), "{what}: {name:?}");
            assert_eq!(keys.case, name_key(&name), "{what}: {name:?}");
        }
    };
    let (p, human) = (peer(P), endpoint("human"));
    let first = store
        .accept_card(&card(&p, &human, "J\u{ff10}hn", 1), 10)
        .expect("a new contact");
    keys_agree("a new contact");
    let second = store
        .accept_card(&card(&p, &human, "Al\u{17f}ie", 1), 20)
        .expect("an update");
    keys_agree("a card's update");
    assert!(store.undo_accept(&second.undo).expect("undone"));
    keys_agree("an accept undone");
    assert!(
        store
            .set_contact_name(&first.contact_id, "Ian", 30)
            .expect("renamed")
    );
    keys_agree("the person's rename");
    let deleted = store
        .delete_contact_for_undo(&first.contact_id)
        .expect("deleted")
        .expect("it existed");
    assert_eq!(
        store.restore_contact(&deleted).expect("restored"),
        ContactRestored::Restored
    );
    keys_agree("a deleted contact restored");
}

/// The Contacts list's read (j68 P2-1): every contact once, in id order,
/// a page at a time, each with its routes and whether it has a photo but
/// never the photo's bytes, which are read one contact at a time.
/// Mutations: the cursor read as `>=` (a contact twice); `has_photo`
/// always false.
#[test]
fn the_contact_directory_is_paged_without_photos() {
    let (_dir, mut store) = store();
    let human = endpoint("human");
    let peers = [P, Q, "12D3KooWRBy97UB99e3J6hiPesre1MZeuNQvfan4gBziswrRJsNK"];
    let mut ids = Vec::new();
    for (n, p) in peers.iter().enumerate() {
        let p = peer(p);
        let photo: &[u8] = b"jpeg";
        let accepted = store
            .accept_card(
                &AcceptedCard {
                    photo: (n == 1).then_some(photo),
                    ..card(&p, &human, &format!("Contact {n}"), 1)
                },
                10,
            )
            .expect("a contact");
        ids.push(accepted.contact_id);
    }
    ids.sort();
    let mut seen: Vec<ContactListing> = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let page = store
            .contact_directory_page(after.as_deref(), 2)
            .expect("a page");
        assert!(page.items.len() <= 2);
        seen.extend(page.items);
        assert!(seen.len() <= 10, "the walk does not end");
        match page.next {
            Some(next) => after = Some(next),
            None => break,
        }
    }
    let seen_ids: Vec<&str> = seen.iter().map(|c| c.contact_id.as_str()).collect();
    assert_eq!(seen_ids, ids.iter().map(String::as_str).collect::<Vec<_>>());
    let with_photo: Vec<&str> = seen
        .iter()
        .filter(|c| c.has_photo)
        .map(|c| c.display_name.as_str())
        .collect();
    assert_eq!(with_photo, ["Contact 1"]);
    assert!(
        seen.iter().all(|c| c.routes.len() == 1),
        "each with its route"
    );
    let one = seen.iter().find(|c| c.has_photo).expect("one");
    assert_eq!(
        store
            .contact_photo(&one.contact_id)
            .expect("read")
            .as_deref(),
        Some(b"jpeg".as_slice())
    );
    let other = seen.iter().find(|c| !c.has_photo).expect("another");
    assert_eq!(store.contact_photo(&other.contact_id).expect("read"), None);
}

/// Schema v12 (STATE.md's v12 paragraph): a store at v11 gains the shape
/// keys' columns and indexes, and its first open derives every contact's
/// three keys under version 2 before a standing reads them, so a card
/// joined to a contact by a shape key alone is named as the same name at
/// once. Mutations: migration 12 not run (the open refuses on shape);
/// `NAME_KEY_VERSION` left at 1 (the columns stay empty).
#[test]
fn a_v11_store_gains_the_shape_keys_and_derives_them_at_its_first_open() {
    let (dir, mut store) = store();
    let path = dir.path().join("state").join("human.sqlite3");
    let (p, q, human) = (peer(P), peer(Q), endpoint("human"));
    store
        .accept_card(&card(&p, &human, "Al\u{17f}ie", 1), 10)
        .expect("a contact");
    drop(store);
    let conn = rusqlite::Connection::open(&path).expect("raw");
    conn.execute_batch(&format!("{}PRAGMA user_version = 11;", common::UNDO_V12))
        .expect("back to v11");
    drop(conn);

    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("migrates to v12");
    let standing = store
        .card_standing(&card(&q, &human, "Alfie", 2))
        .expect("standing");
    assert_eq!(
        standing.same_name.len(),
        1,
        "joined by the shape key, derived at the first open"
    );
    drop(store);
    let conn = rusqlite::Connection::open(&path).expect("reopen");
    let (name, case, shape, compat): (String, String, String, String) = conn
        .query_row(
            "SELECT display_name, name_key, shape_key, compat_shape_key FROM contacts",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .expect("the contact");
    let keys = NameKeys::of(&name);
    assert_eq!(
        (case, shape, compat),
        (keys.case, keys.shape, keys.compat_shape)
    );
    let (version, recorded): (i64, String) = conn
        .query_row(
            "SELECT (SELECT user_version FROM pragma_user_version), value
               FROM settings WHERE key = 'name_key_version'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("the versions");
    assert_eq!(
        (version, recorded.as_str()),
        (interweave_human_store::SCHEMA_VERSION, "2")
    );
}

/// A name's keys sit beside it and never stand in for it: every read of a
/// contact -- the contact, the directory page and a card's same-name
/// standing -- returns the name as written, for a name all three of
/// whose keys differ from it ("J\u{ff10}hn": "jOhn", "j\u{ff10}hn" and
/// "john"), as the file holds it after a reopen too. Mutation: the
/// directory reading `compat_shape_key` as its name.
#[test]
fn a_contacts_name_reads_back_as_written_not_as_its_keys() {
    const NAME: &str = "J\u{ff10}hn";
    let keys = NameKeys::of(NAME);
    assert!(
        [&keys.case, &keys.shape, &keys.compat_shape]
            .iter()
            .all(|k| k.as_str() != NAME),
        "control: no key is the name"
    );
    let (dir, mut store) = store();
    let (p, q, human) = (peer(P), peer(Q), endpoint("human"));
    store
        .accept_card(&card(&p, &human, NAME, 1), 10)
        .expect("a contact");
    drop(store);
    let path = dir.path().join("state").join("human.sqlite3");
    let store = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("reopens");
    let contacts = store.contacts().expect("read");
    assert_eq!(contacts[0].display_name, NAME, "the contact");
    let page = store.contact_directory_page(None, 10).expect("page");
    assert_eq!(page.items[0].display_name, NAME, "the directory");
    let standing = store
        .card_standing(&card(&q, &human, "John", 2))
        .expect("standing");
    assert_eq!(standing.same_name[0].display_name, NAME, "the standing");
}

/// An own card's creation time is its first write, which an edit leaves:
/// the held list orders identities by it. None without a card. Mutation:
/// the upsert setting `created_at` on conflict too -- the edit moves it.
#[test]
fn an_own_cards_creation_time_is_its_first_write() {
    let (_dir, mut store) = store();
    let second = endpoint("second");
    assert_eq!(store.own_card_created_at(&second).expect("read"), None);
    let made = store.ensure_own_card(&second, 7).expect("made");
    assert_eq!(store.own_card_created_at(&second).expect("read"), Some(7));
    let edited = OwnCard {
        name: "Grace".to_owned(),
        ..made
    };
    store.set_own_card(&edited, 9).expect("edited");
    assert_eq!(
        store.own_card_created_at(&second).expect("read"),
        Some(7),
        "an edit is no creation"
    );
}

const R: &str = "12D3KooWRBy97UB99e3J6hiPesre1MZeuNQvfan4gBziswrRJsNK";

/// Every column of every row of `table`, in a stable order.
fn table_rows(path: &std::path::Path, table: &str) -> Vec<Vec<rusqlite::types::Value>> {
    let conn = rusqlite::Connection::open(path).expect("open");
    let mut stmt = conn
        .prepare(&format!("SELECT * FROM {table} ORDER BY 1, 2, 3"))
        .expect("prepared");
    let width = stmt.column_count();
    stmt.query_map([], |row| {
        (0..width)
            .map(|i| row.get::<_, rusqlite::types::Value>(i))
            .collect::<rusqlite::Result<Vec<_>>>()
    })
    .expect("read")
    .collect::<rusqlite::Result<Vec<_>>>()
    .expect("rows")
}

/// The route row of `peer`: its contact, and every other column by name.
fn route_of(
    path: &std::path::Path,
    peer: &str,
) -> Option<(String, Vec<(String, rusqlite::types::Value)>)> {
    let conn = rusqlite::Connection::open(path).expect("open");
    let mut stmt = conn
        .prepare("SELECT * FROM contact_routes WHERE peer_id = ?1")
        .expect("prepared");
    let names: Vec<String> = stmt.column_names().map(str::to_owned).collect();
    stmt.query_row([peer], |row| {
        let mut contact = String::new();
        let mut rest = Vec::new();
        for (i, name) in names.iter().enumerate() {
            let value: rusqlite::types::Value = row.get(i)?;
            if name == "contact_id" {
                if let rusqlite::types::Value::Text(t) = &value {
                    contact.clone_from(t);
                }
            } else {
                rest.push((name.clone(), value));
            }
        }
        Ok((contact, rest))
    })
    .optional()
    .expect("read")
}

/// [`ada_with_two_routes`] and Bea, accepted on R with a photo: one route.
fn ada_and_bea() -> (
    tempfile::TempDir,
    std::path::PathBuf,
    HumanStore,
    String,
    String,
) {
    let (dir, path, mut store, ada) = ada_with_two_routes();
    let bea = store
        .accept_card(
            &AcceptedCard {
                photo: Some(b"bea's photo"),
                ..card(&peer(R), &endpoint("human"), "Bea", 3)
            },
            20,
        )
        .expect("accepted");
    assert!(bea.created);
    (dir, path, store, ada, bea.contact_id)
}

fn moved(answer: RouteMoved) -> interweave_human_store::MovedRoute {
    match answer {
        RouteMoved::Moved(moved) => moved,
        other => panic!("the route moves, not {other:?}"),
    }
}

/// ADR-0059 decision 4, STATE.md's `contact_routes` (A 2026-12-05,
/// architect-cto's ruling M4): a Move changes the route row's
/// `contact_id` and nothing else -- its key, label, note and last-seen
/// time go with it -- and its Undo puts the same row back. Mutation: the
/// Move deletes the row and inserts (peer, endpoint, key) under the
/// target.
#[test]
fn a_moved_route_keeps_every_column_but_its_contact() {
    let (_dir, path, mut store, ada, bea) = ada_and_bea();
    let before = route_rows(&path);
    let (contact, row) = route_of(&path, Q).expect("Q's route");
    assert_eq!(contact, ada);
    let m = moved(
        store
            .move_route(&ada, &peer(Q), &endpoint("human"), &bea, Some(false))
            .expect("asked"),
    );
    assert!(!m.source_deleted());
    assert_eq!((m.source(), m.target()), (ada.as_str(), bea.as_str()));
    let (contact, moved_row) = route_of(&path, Q).expect("Q's route");
    assert_eq!(contact, bea, "under the target");
    assert_eq!(moved_row, row, "every other column as it was");
    let ada_now = store.contact(&ada).expect("read").expect("stays");
    assert_eq!(ada_now.routes.len(), 1, "Ada keeps P");

    assert_eq!(store.undo_move(&m).expect("asked"), MoveUndone::Restored);
    assert_eq!(route_rows(&path), before, "the same row back");
    assert_eq!(
        store.undo_move(&m).expect("asked"),
        MoveUndone::RouteGone,
        "undone once"
    );
    assert_eq!(route_rows(&path), before);
}

/// Contact-cards design section 6.3: moving a contact's last route
/// deletes the contact, and the Undo writes it back with its values and
/// their sources, the route under it again. Mutation: the source deleted
/// before the route's UPDATE, so the cascade takes the route.
#[test]
fn moving_a_contacts_last_route_deletes_the_contact_and_the_undo_writes_it_back_with_its_values_and_sources()
 {
    let (_dir, path, mut store, ada, bea) = ada_and_bea();
    let contacts_before = table_rows(&path, "contacts");
    let routes_before = route_rows(&path);
    let m = moved(
        store
            .move_route(&bea, &peer(R), &endpoint("human"), &ada, Some(true))
            .expect("asked"),
    );
    assert!(m.source_deleted());
    assert!(store.contact(&bea).expect("read").is_none(), "Bea deleted");
    let (contact, _) = route_of(&path, R).expect("R's route survives");
    assert_eq!(contact, ada, "under Ada");
    assert_eq!(
        store
            .contact(&ada)
            .expect("read")
            .expect("there")
            .routes
            .len(),
        3
    );

    assert_eq!(store.undo_move(&m).expect("asked"), MoveUndone::Restored);
    assert_eq!(
        table_rows(&path, "contacts"),
        contacts_before,
        "Bea back with every value and source"
    );
    assert_eq!(route_rows(&path), routes_before);
    let bea_now = store.contact(&bea).expect("read").expect("back");
    assert_eq!(bea_now.photo_source, Some(ValueSource::Card));
    assert_eq!(bea_now.name_source, ValueSource::Card);
}

/// Contact-cards design section 6.3, identities design section 10 and
/// architect-cto's ruling M3: each refusal is a typed answer with
/// nothing written and the store healthy. Mutation, per row: that check
/// dropped (the target's `PeerId` check's absence surfaces the UNIQUE
/// error; `LastChanged`'s lets a two-route source move under `Some(true)`).
#[test]
fn a_move_is_refused_and_writes_nothing() {
    let (_dir, path, mut store, ada, bea) = ada_and_bea();
    let human = endpoint("human");
    // Cee holds Q on another EndpointId: Ada holds Q already.
    let cee = store
        .accept_card(&card(&peer(Q), &endpoint("other"), "Cee", 4), 30)
        .expect("accepted")
        .contact_id;
    // A contact of another identity of this store.
    let mut theirs = store.handle_speaking_as(endpoint("claude"));
    let dan = theirs
        .accept_card(&card(&peer(R), &endpoint("other"), "Dan", 5), 40)
        .expect("accepted")
        .contact_id;
    let contacts = table_rows(&path, "contacts");
    let routes = route_rows(&path);
    let (q, r, other) = (peer(Q), peer(R), endpoint("other"));
    let cases = [
        (
            "the target holds the PeerId",
            RouteMoved::PeerHeld,
            cee.as_str(),
            &q,
            &other,
            ada.as_str(),
            None,
        ),
        (
            "the route is not in the source",
            RouteMoved::NoSuchRoute,
            bea.as_str(),
            &q,
            &human,
            ada.as_str(),
            None,
        ),
        (
            "the same contact",
            RouteMoved::SameContact,
            ada.as_str(),
            &q,
            &human,
            ada.as_str(),
            None,
        ),
        (
            "another identity's target",
            RouteMoved::NoSuchTarget,
            ada.as_str(),
            &q,
            &human,
            dan.as_str(),
            None,
        ),
        (
            "no such target",
            RouteMoved::NoSuchTarget,
            ada.as_str(),
            &q,
            &human,
            "no-such-contact",
            None,
        ),
        (
            "another identity's source",
            RouteMoved::NoSuchRoute,
            dan.as_str(),
            &r,
            &other,
            ada.as_str(),
            None,
        ),
        (
            "said last, two routes",
            RouteMoved::LastChanged,
            ada.as_str(),
            &q,
            &human,
            bea.as_str(),
            Some(true),
        ),
        (
            "said not last, one route",
            RouteMoved::LastChanged,
            bea.as_str(),
            &r,
            &human,
            cee.as_str(),
            Some(false),
        ),
    ];
    for (why, answer, source, p, e, target, said) in cases {
        assert_eq!(
            store
                .move_route(source, p, e, target, said)
                .expect("a typed answer"),
            answer,
            "{why}"
        );
        assert_eq!(route_rows(&path), routes, "{why}: nothing written");
        assert_eq!(table_rows(&path, "contacts"), contacts, "{why}");
    }
    assert!(store.contacts().is_ok(), "the store stays healthy");
}

/// Contact-cards design section 6.3: a Move's Undo is a typed refusal,
/// nothing written, once the route left the target, the source holds a
/// route of that `PeerId`, the source was deleted since, or the route is
/// all the target holds. No answer leaves a contact holding two routes of
/// one `PeerId`. Mutation, per case: that check dropped.
#[test]
fn a_moves_undo_is_refused_once_what_it_needs_has_changed() {
    let human = endpoint("human");
    let refused = |store: &mut HumanStore,
                   path: &std::path::Path,
                   m: &interweave_human_store::MovedRoute,
                   answer: MoveUndone| {
        let contacts = table_rows(path, "contacts");
        let routes = route_rows(path);
        assert_eq!(store.undo_move(m).expect("a typed answer"), answer);
        assert_eq!(route_rows(path), routes, "{answer:?}: nothing written");
        assert_eq!(table_rows(path, "contacts"), contacts, "{answer:?}");
        assert!(store.contacts().is_ok(), "the store stays healthy");
    };

    // The route left the target: removed from it.
    let (_dir, path, mut store, ada, bea) = ada_and_bea();
    let m = moved(
        store
            .move_route(&ada, &peer(Q), &human, &bea, None)
            .expect("asked"),
    );
    assert_eq!(
        store.delete_route(&bea, &peer(Q), &human).expect("asked"),
        RouteDeleted::Deleted
    );
    refused(&mut store, &path, &m, MoveUndone::RouteGone);

    // The source holds a route of that PeerId: Cee's, moved under Ada.
    let (_dir, path, mut store, ada, bea) = ada_and_bea();
    let m = moved(
        store
            .move_route(&ada, &peer(Q), &human, &bea, None)
            .expect("asked"),
    );
    let cee = store
        .accept_card(&card(&peer(Q), &endpoint("other"), "Cee", 4), 30)
        .expect("accepted")
        .contact_id;
    moved(
        store
            .move_route(&cee, &peer(Q), &endpoint("other"), &ada, Some(true))
            .expect("asked"),
    );
    refused(&mut store, &path, &m, MoveUndone::PeerHeld);

    // The source deleted since.
    let (_dir, path, mut store, ada, bea) = ada_and_bea();
    let m = moved(
        store
            .move_route(&ada, &peer(Q), &human, &bea, None)
            .expect("asked"),
    );
    assert!(store.delete_contact(&ada).expect("deleted"));
    refused(&mut store, &path, &m, MoveUndone::SourceGone);

    // The route is all the target holds: Bea's own route moved on.
    let (_dir, path, mut store, ada, bea) = ada_and_bea();
    let m = moved(
        store
            .move_route(&ada, &peer(Q), &human, &bea, None)
            .expect("asked"),
    );
    moved(
        store
            .move_route(&bea, &peer(R), &human, &ada, Some(false))
            .expect("asked"),
    );
    refused(&mut store, &path, &m, MoveUndone::TargetLeftEmpty);
}
