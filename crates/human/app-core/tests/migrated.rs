// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The migration notice through the facade, over a real store migrated
//! from schema v13 (design/2026-11-19-stage22-migration-notice.md; STATE.md
//! §Migrations): the start carries the counts the store's row holds, OK's
//! [`Command::ForgetMigrated`] deletes the row and nothing else does, and
//! a delete the store refuses leaves the row for the next open while the
//! session goes storage degraded.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod changes;
mod common;
#[path = "../../store/tests/common/mod.rs"]
mod store_common;

use interweave_human_app_core::{Command, FacadeSide, Failure, Update};
use interweave_human_client_api::{ClientEvent, SessionState};
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{ClientConfig, TransportClient};
use interweave_human_ui_model::MigratedCounts;
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::EndpointId;

/// The identity the start speaks as, and the one every open of the store
/// here names: a store opened as another reads empty.
fn me() -> EndpointId {
    endpoint_id("human")
}

fn node() -> FakeConfig {
    FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![FakeEndpoint::open(me(), false)],
        default_endpoint: Some(me()),
        queue_bound: 16,
    }
}

fn facade(node: &FakeNode, store: HumanStore) -> FacadeSide<FakeNode, FakeNode> {
    let client = TransportClient::new(
        node.clone(),
        node.clone(),
        store,
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![me()],
            channels: vec![],
            max_payload_bytes: 49_152,
        },
        Box::new(|| 1),
        0,
    )
    .expect("facade");
    FacadeSide::new(client, || 1)
}

fn open(path: &std::path::Path) -> HumanStore {
    HumanStore::open(path, &me(), StoreOptions::default()).expect("opens")
}

/// A store this build made, put back to v13; with `discards`, holding
/// three pending rows the v14 migration discards and counts -- two never
/// attempted, one attempted twice, so the two counts differ -- and a
/// stranger's unread message,
/// whose conversation no accepted card names. Not yet opened by this
/// build, so the next open migrates it.
fn v13_store(discards: bool) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = store_common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(open(&path));
    back_to_v13(&path, discards);
    (dir, path)
}

/// The store this build made at `path`, put back to v13, with
/// [`v13_store`]'s rows when `discards`.
fn back_to_v13(path: &std::path::Path, discards: bool) {
    let conn = rusqlite::Connection::open(path).expect("a second connection");
    conn.execute_batch(store_common::UNDO_V14)
        .expect("back to v13");
    if discards {
        let peer = endpoint_id("node-p").as_str().to_owned();
        conn.execute(
            "INSERT INTO pending_outbound
                 (app_message_id, transport_message_id, destination_peer,
                  destination_endpoint, channel_id, payload, created_at, attempts)
             VALUES (?1, randomblob(16), ?2, 'stranger', NULL, x'01', 1, 0)",
            rusqlite::params![format!("{:032x}", 1), peer],
        )
        .expect("a pending row never attempted");
        conn.execute(
            "INSERT INTO pending_outbound
                 (app_message_id, transport_message_id, destination_peer,
                  destination_endpoint, channel_id, payload, created_at, attempts)
             VALUES (?1, randomblob(16), ?2, 'stranger', NULL, x'01', 4, 0)",
            rusqlite::params![format!("{:032x}", 4), peer],
        )
        .expect("a second pending row never attempted");
        conn.execute(
            "INSERT INTO pending_outbound
                 (app_message_id, transport_message_id, destination_peer,
                  destination_endpoint, channel_id, payload, created_at, attempts)
             VALUES (?1, randomblob(16), ?2, 'stranger', NULL, x'01', 2, 2)",
            rusqlite::params![format!("{:032x}", 2), peer],
        )
        .expect("a pending row attempted");
        conn.execute(
            "INSERT INTO unread_inbound
                 (app_message_id, source_peer, source_endpoint, channel_id, payload,
                  received_at, kind)
             VALUES (?1, ?2, 'stranger', NULL, x'7b7d', 3, 'text')",
            rusqlite::params![format!("{:032x}", 3), peer],
        )
        .expect("an unread row");
    }
}

/// What the rows of [`v13_store`] come to, as the dialog's lines read them.
const DISCARDED: MigratedCounts = MigratedCounts {
    not_sent: 2,
    may_have_reached: 1,
    cards: 0,
    unread: 1,
    kept: 0,
    conversations: 1,
    contacts: 0,
    combined: 0,
};

fn done(updates: &[Update], command: &Command) -> bool {
    updates
        .iter()
        .any(|u| matches!(u, Update::Done(c) if c == command))
}

fn failed(updates: &[Update], command: &Command) -> Option<Failure> {
    updates.iter().find_map(|u| match u {
        Update::Failed { command: c, why } if c == command => Some(*why),
        _ => None,
    })
}

/// The start carries the row's counts, each under its own line's name --
/// the attempted pending row as may have reached, never as not sent --
/// and the open that shows them deletes nothing; OK's command deletes the
/// row, so the next open reads none. Mutations: `migrated_counts`
/// swapping the two pending counts fails the first assertion;
/// `ForgetMigrated` deleting nothing fails the last.
#[tokio::test]
async fn the_start_carries_the_counts_and_ok_deletes_the_row() {
    let (_dir, path) = v13_store(true);
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut side = facade(&a, open(&path));
    let start = side.start().expect("started");
    assert_eq!(start.migrated, Some(DISCARDED));
    assert!(
        open(&path).discarded_at_v14().expect("read").is_some(),
        "the open that shows the counts deletes nothing"
    );

    let updates = side.execute(Command::ForgetMigrated, 2).await;
    assert!(done(&updates, &Command::ForgetMigrated), "{updates:?}");
    Box::pin(side.close()).await;
    drop(side);
    assert_eq!(open(&path).discarded_at_v14().expect("read"), None);
}

/// With no OK the row outlives the session, and the next start carries
/// the same counts (acceptance 7). Mutation: the start deleting the row
/// it read fails it.
#[tokio::test]
async fn without_ok_the_row_outlives_the_session() {
    let (_dir, path) = v13_store(true);
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut side = facade(&a, open(&path));
    assert_eq!(side.start().expect("started").migrated, Some(DISCARDED));
    let _ = side.turn(2).await;
    Box::pin(side.close()).await;
    drop(side);

    let mut again = facade(&a, open(&path));
    assert_eq!(again.start().expect("started").migrated, Some(DISCARDED));
    Box::pin(again.close()).await;
}

/// The store made to refuse writes under an open session (acceptance 9's
/// hook): OK's delete is refused, the next turn finds the store degraded
/// and the session says storage degraded, a later start of the same side
/// carries no counts -- the person pressed OK -- and the row is still
/// there for the next open. The hook degrades the store's health itself,
/// as a failing medium's first refused write does, so the degraded
/// session here is the hook's path through the client's tick, not proof
/// that the refused delete alone would raise it. Mutation:
/// `ForgetMigrated` not noting the acknowledgement fails the start's
/// assertion.
#[tokio::test]
async fn an_acknowledgement_the_store_refuses_leaves_the_row_and_degrades_the_session() {
    let (_dir, path) = v13_store(true);
    let (a, _b) = FakeNetwork::pair(node(), node());
    let store = open(&path);
    let mut hook = store.handle_speaking_as(me());
    let mut side = facade(&a, store);
    assert_eq!(side.start().expect("started").migrated, Some(DISCARDED));
    let _ = side.turn(2).await;

    hook.refuse_writes().expect("the hook runs");
    let updates = side.execute(Command::ForgetMigrated, 3).await;
    assert_eq!(
        failed(&updates, &Command::ForgetMigrated),
        Some(Failure::StorageUnavailable),
        "{updates:?}"
    );
    let updates = side.turn(4).await;
    assert!(
        updates.iter().any(|u| matches!(
            u,
            Update::Client(ClientEvent::Session(SessionState::StorageDegraded))
        )),
        "the session goes storage degraded: {updates:?}"
    );
    assert_eq!(
        side.start().expect("started").migrated,
        None,
        "acknowledged: no notice again in this session"
    );
    Box::pin(side.close()).await;
    drop(side);
    drop(hook);

    assert_eq!(
        open(&path).discarded_at_v14().expect("read"),
        Some(interweave_human_store::DiscardedAtV14 {
            conversations: 1,
            unread: 1,
            kept: 0,
            pending_never_attempted: 2,
            pending_may_have_reached: 1,
            contacts: 0,
            contacts_combined: 0,
            card_proposals: 0,
        }),
        "the row stays for the next open"
    );
}

fn second() -> EndpointId {
    endpoint_id("second")
}

fn third() -> EndpointId {
    endpoint_id("third")
}

/// A roster over `store` holding [`me`] and [`second`], able to hold
/// [`third`] later, every identity on the one fake node.
fn roster(
    store: HumanStore,
    keys: &std::path::Path,
) -> interweave_human_app_core::Roster<FakeNode, FakeNode> {
    use interweave_human_app_core::{AddFactory, Roster, RosterConfig};
    let (a, _b) = FakeNetwork::pair(
        FakeConfig {
            endpoints: vec![
                FakeEndpoint::open(me(), false),
                FakeEndpoint::open(second(), false),
                FakeEndpoint::open(third(), false),
            ],
            ..node()
        },
        node(),
    );
    let paths = interweave_profile_config::paths::ProfilePaths::resolve_embedded(
        "default",
        interweave_profile_config::TrustBoundary::new(keys).expect("a boundary"),
    )
    .expect("paths");
    let bindings = a.clone();
    Roster::new(
        RosterConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![me(), second()],
            channels: Vec::new(),
            max_payload_bytes: 49_152,
            others: vec![second()],
            default: None,
            aliases: std::collections::BTreeMap::new(),
        },
        store,
        |_| (a.clone(), a.clone()),
        || 1,
        0,
    )
    .expect("a roster")
    .adding(AddFactory {
        bindings: Box::new(move |_| (bindings.clone(), bindings.clone())),
        admin: std::sync::Arc::new(a.clone()),
        paths,
        cipher: std::sync::Arc::new(interweave_human_store::identity_key::FilesystemCustody),
    })
}

/// Every held identity's start carries the row's counts: the control
/// before an OK.
async fn every_start_carries_the_counts(
    roster: &mut interweave_human_app_core::Roster<FakeNode, FakeNode>,
) {
    let _ = roster.turn(2).await;
    let starts = roster.start();
    assert_eq!(starts.len(), 2);
    for (identity, start) in starts {
        assert_eq!(
            start.expect("started").migrated,
            Some(DISCARDED),
            "control: {identity:?} reads the row"
        );
    }
}

/// OK is the person's for the session, not for the identity in front
/// (design section 5): with two identities held and the store refusing
/// the delete, OK through the first leaves the row, and still the second
/// identity's later start carries no counts, though its side never
/// carried the command out. Mutation: the roster's `execute` not telling
/// its held sides fails it.
#[tokio::test]
async fn ok_through_one_identity_leaves_no_counts_in_any_other_start() {
    let (_dir, path) = v13_store(true);
    let keys = store_common::private_tempdir();
    let store = open(&path);
    let mut hook = store.handle_speaking_as(me());
    let mut roster = roster(store, keys.path());
    every_start_carries_the_counts(&mut roster).await;

    hook.refuse_writes().expect("the hook runs");
    let routed = roster
        .execute(&me(), Command::ForgetMigrated, 3)
        .await
        .expect("held");
    assert_eq!(
        failed(&routed[0].1, &Command::ForgetMigrated),
        Some(Failure::StorageUnavailable),
        "the delete is refused: {routed:?}"
    );
    let _ = roster.turn(4).await;
    let starts = roster.start();
    assert_eq!(starts.len(), 2);
    for (identity, start) in starts {
        assert_eq!(
            start.expect("started").migrated,
            None,
            "{identity:?}: acknowledged in this session"
        );
    }
    Box::pin(roster.close()).await;
    drop(roster);
    drop(hook);
    assert!(
        open(&path).discarded_at_v14().expect("read").is_some(),
        "the refused delete leaves the row for the next open"
    );
}

/// An identity held after the OK starts with no counts either, though
/// the row is there for it to read. A store that refuses writes refuses
/// a new identity's start (its first start makes its own card), so here the delete is
/// let through and the row written back past the store, as a delete
/// refused would have left it. Mutation: `hold_added` not telling the
/// side it builds fails it.
#[tokio::test]
async fn an_identity_held_after_ok_starts_with_no_counts() {
    let (_dir, path) = v13_store(true);
    drop(open(&path));
    let row: String = rusqlite::Connection::open(&path)
        .expect("a second connection")
        .query_row(
            "SELECT value FROM settings WHERE key = 'v14_discarded'",
            [],
            |r| r.get(0),
        )
        .expect("the row the migration wrote");
    let keys = store_common::private_tempdir();
    let mut roster = roster(open(&path), keys.path());
    every_start_carries_the_counts(&mut roster).await;

    let routed = roster
        .execute(&me(), Command::ForgetMigrated, 3)
        .await
        .expect("held");
    assert!(done(&routed[0].1, &Command::ForgetMigrated), "{routed:?}");
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute(
            "INSERT INTO settings (key, value) VALUES ('v14_discarded', ?1)",
            [&row],
        )
        .expect("the row, back");
    assert!(
        open(&path).discarded_at_v14().expect("read").is_some(),
        "control: the row is there to read"
    );

    roster.hold_added(third(), None).expect("held");
    let more = roster.take_held_more();
    assert_eq!(more.len(), 1);
    assert_eq!(
        more[0].1.as_ref().expect("started").migrated,
        None,
        "held after the OK"
    );
    Box::pin(roster.close()).await;
}

/// A partly removed identity can be in front, and OK is the person's
/// whatever is in front (design section 5): with two added identities
/// held over a migrated store, the one in front Removed so its rows are
/// deleted and its Remove ends not finished, OK executed as the identity
/// in front is answered `Done` and deletes the row -- the client's, so
/// the delete writes nothing for that identity -- and every other held
/// side is told acknowledged: the row written back past the store, as a
/// refused delete would have left it, no other start carries the counts.
/// Mutations: the closed check before the acknowledgement and refusing
/// (the order before this test) fails the `Done` assertion; the closed
/// branch answering `Done` without the delete fails the row's assertion;
/// the acknowledgement moved after the closed branch fails the starts'.
#[tokio::test]
async fn ok_through_a_partly_removed_identity_in_front_deletes_the_row_and_acknowledges_every_side()
{
    use interweave_human_app_core::{IdentityAct, IdentityTold, SwitchOutcome};
    use interweave_human_ui_model::RemoveEnding;
    use interweave_local_client_api::{EndpointRemoveChange, EndpointRemoveRefusal};

    let device = changes::Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    back_to_v13(&device.store_path, true);
    // The remove refused, so the Remove ends not finished with the rows
    // deleted and `a` stays held.
    device.script(|s| {
        s.removes
            .push_back(changes::Reply::Now(Ok(EndpointRemoveChange::Refused {
                reason: EndpointRemoveRefusal::Default,
                detail: "the default".to_owned(),
            })));
    });
    let mut roster = device.roster(Some(b.clone()));
    changes::started(&mut roster).await;
    let row: String = device
        .sql()
        .query_row(
            "SELECT value FROM settings WHERE key = 'v14_discarded'",
            [],
            |r| r.get(0),
        )
        .expect("the row the migration wrote");
    let starts = roster.start();
    assert_eq!(starts.len(), 3);
    for (identity, start) in starts {
        assert_eq!(
            start.expect("started").migrated,
            Some(DISCARDED),
            "control: {identity:?} reads the row"
        );
    }

    roster.change(IdentityAct::Remove(a.clone()), 10, 10).await;
    assert_eq!(
        roster.take_change_told(),
        [IdentityTold::RemoveEnded {
            identity: a.clone(),
            ending: RemoveEnding::UnfinishedRows,
        }]
    );
    assert!(!device.rows_of(&a), "the premise: its rows are gone");
    assert!(matches!(
        roster.set_front(&a),
        SwitchOutcome::Switched { remembered: Ok(()) }
    ));

    // What the caller holds: the identity in front, as the model side
    // names it.
    let front = roster.front().clone();
    assert_eq!(front, a, "the premise: the partly removed one is in front");
    let routed = roster
        .execute(&front, Command::ForgetMigrated, 20)
        .await
        .expect("held");
    assert_eq!(
        routed,
        vec![(a.clone(), vec![Update::Done(Command::ForgetMigrated)])],
        "OK through the identity in front is carried out"
    );
    assert_eq!(
        device
            .open(interweave_human_store::StoreOptions::default())
            .discarded_at_v14()
            .expect("read"),
        None,
        "the row is deleted"
    );
    assert!(!device.rows_of(&a), "nothing written under its id");

    device
        .sql()
        .execute(
            "INSERT INTO settings (key, value) VALUES ('v14_discarded', ?1)",
            [&row],
        )
        .expect("the row, back");
    assert!(
        device
            .open(interweave_human_store::StoreOptions::default())
            .discarded_at_v14()
            .expect("read")
            .is_some(),
        "control: the row is there to read"
    );
    let _ = roster.turn(21).await;
    let others: Vec<_> = roster
        .start()
        .into_iter()
        .filter(|(identity, _)| identity != &a)
        .collect();
    assert_eq!(others.len(), 2, "the first and b: {others:?}");
    for (identity, start) in others {
        assert_eq!(
            start.expect("started").migrated,
            None,
            "{identity:?}: acknowledged through the identity in front"
        );
    }
    Box::pin(roster.close()).await;
}

/// A store whose migration discarded nothing holds no row, and its start
/// carries no counts (acceptance 1).
#[tokio::test]
async fn a_store_whose_migration_discarded_nothing_carries_no_counts() {
    let (_dir, path) = v13_store(false);
    let (a, _b) = FakeNetwork::pair(node(), node());
    let store = open(&path);
    assert_eq!(store.discarded_at_v14().expect("read"), None, "control");
    let mut side = facade(&a, store);
    assert_eq!(side.start().expect("started").migrated, None);
    Box::pin(side.close()).await;
}

/// A row the store cannot read fails no start: no notice at this open,
/// and the row stays, untouched, for the next; the start carries the
/// read's class, `Corrupt`, for the root's log, and a start that read the
/// row carries none. Mutations: the start propagating the read's error
/// fails it; the class dropped fails the `migrated_unread` assertion.
#[tokio::test]
async fn a_row_that_cannot_be_read_shows_no_notice_and_stays() {
    {
        let (_dir, path) = v13_store(true);
        let (a, _b) = FakeNetwork::pair(node(), node());
        let mut side = facade(&a, open(&path));
        let start = side.start().expect("started");
        assert_eq!(start.migrated, Some(DISCARDED), "control: read");
        assert_eq!(start.migrated_unread, None, "a read that worked");
        Box::pin(side.close()).await;
    }
    let (_dir, path) = v13_store(true);
    drop(open(&path));
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute(
            "UPDATE settings SET value = 'not counts' WHERE key = 'v14_discarded'",
            [],
        )
        .expect("the row, made unreadable");
    let store = open(&path);
    assert!(store.discarded_at_v14().is_err(), "control: unreadable");
    let (a, _b) = FakeNetwork::pair(node(), node());
    let mut side = facade(&a, store);
    let start = side.start().expect("started");
    assert_eq!(start.migrated, None);
    assert_eq!(start.migrated_unread, Some(Failure::Corrupt), "its class");
    Box::pin(side.close()).await;
    drop(side);
    let value: String = rusqlite::Connection::open(&path)
        .expect("read back")
        .query_row(
            "SELECT value FROM settings WHERE key = 'v14_discarded'",
            [],
            |r| r.get(0),
        )
        .expect("the row stays");
    assert_eq!(value, "not counts");
}
