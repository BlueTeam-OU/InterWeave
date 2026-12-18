// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The roster removes an identity (`design/2026-11-04-identities.md` §7;
//! ADR-0061 decision 7, A 2026-11-23, A 2026-11-24 and A 2026-11-28;
//! ADR-0063 decision 2): over the fake network for the sessions, an admin
//! binding whose remove and list are scripted beside the fake's own, a
//! real store on disk and a real `endpoint-keys/` under a private
//! directory (`changes/mod.rs`).
//!
//! What this does NOT prove: the daemon's remove (the scripted port
//! answers as the contract says; `crates/transport/composition` proves
//! the daemon's), the platform's Keystore (a custody whose retire is
//! refused stands for it), a window, the desktop's facade thread.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use std::sync::Arc;
use std::time::Duration;

use changes::{Device, Reply, RetireRefused, Step, human, started, view};
use interweave_human_app_core::{
    AddAct, CHANGE_QUEUE_WAIT_MS, ClosedIdentities, Command, Failure, IdentityAct, IdentityTold,
    KeyProblem, KeySource, Roster, Update,
};
use interweave_human_store::StoreOptions;
use interweave_human_store::identity_key::FilesystemCustody;
use interweave_human_transport_client::ADD_WAIT_MS;
use interweave_human_ui_model::{ConversationKey, IdentityState, OwnKey, PhotoEdit, RemoveEnding};
use interweave_local_client_api::{EndpointRemoveChange, EndpointRemoveRefusal};
use interweave_transport_api::{EndpointId, TransportError};

fn ended(identity: &EndpointId, ending: RemoveEnding) -> IdentityTold {
    IdentityTold::RemoveEnded {
        identity: identity.clone(),
        ending,
    }
}

fn refused_default() -> Reply<Result<EndpointRemoveChange, TransportError>> {
    Reply::Now(Ok(EndpointRemoveChange::Refused {
        reason: EndpointRemoveRefusal::Default,
        detail: "the default".to_owned(),
    }))
}

/// Remove `identity`, pressed at `now` and taken up at once.
async fn remove(
    roster: &mut Roster<changes::Data, changes::Admins>,
    identity: &EndpointId,
    now: u64,
) {
    roster
        .change(IdentityAct::Remove(identity.clone()), now, now)
        .await;
}

fn state_of(
    roster: &mut Roster<changes::Data, changes::Admins>,
    identity: &EndpointId,
) -> Option<IdentityState> {
    roster.held_if_changed().and_then(|held| {
        held.iter()
            .find(|h| h.key.as_str() == identity.as_str())
            .map(|h| h.state)
    })
}

/// Every guard refuses with nothing touched, and ends `Refused`: the
/// first identity, the default, an identity not held, a Remove already
/// running and a store that cannot write. The key file is at its path,
/// the identity's rows are there, its session is leased and no remove
/// is sent. Mutations: each guard dropped in turn -- the first's Remove
/// runs (its key path holds nothing, so it reaches the remove); the
/// default's key is taken; the second Remove's key is taken while the
/// first runs; the degraded store's identity's key is taken.
#[tokio::test]
async fn remove_is_refused_on_the_first_the_default_and_a_degraded_store_with_nothing_touched() {
    let device = Device::new(3);
    let (a, b, c) = (device.added(0), device.added(1), device.added(2));
    device.script(|s| s.removes.push_back(Reply::Holds));
    let mut roster = device.roster(Some(b.clone()));
    started(&mut roster).await;

    remove(&mut roster, &human(), 10).await;
    remove(&mut roster, &b, 11).await;
    let stranger = interweave_test_support::endpoint_keys::endpoint_id("stranger");
    remove(&mut roster, &stranger, 12).await;
    assert_eq!(
        roster.take_change_told(),
        [
            ended(&human(), RemoveEnding::Refused),
            ended(&b, RemoveEnding::Refused),
            ended(&stranger, RemoveEnding::Refused),
        ]
    );
    // One running, held unanswered: the next is refused.
    remove(&mut roster, &a, 13).await;
    assert!(roster.take_change_told().is_empty(), "a's remove waits");
    remove(&mut roster, &c, 14).await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&c, RemoveEnding::Refused)]
    );
    for e in [&b, &c] {
        assert!(device.key_file(e), "{e:?}'s key is at its path");
        assert!(device.rows_of(e), "{e:?}'s rows are there");
        assert!(device.leased(e).await, "{e:?} is leased");
    }
    assert!(device.leased(&human()).await, "the first is leased");
    assert_eq!(
        device.log.count(|s| matches!(s, Step::Removed { .. })),
        1,
        "a's alone: {:?}",
        device.log.steps()
    );

    // A store that cannot write.
    let device = Device::new(1);
    let a = device.added(0);
    let tight = device.open(StoreOptions { max_pages: Some(1) });
    let mut roster = device.roster_with(
        tight,
        None,
        Arc::new(interweave_human_store::identity_key::FilesystemCustody),
    );
    started(&mut roster).await;
    remove(&mut roster, &a, 10).await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::Refused)]
    );
    assert!(device.key_file(&a), "the key is at its path");
    assert!(device.rows_of(&a), "the rows are there");
    assert_eq!(device.log.count(|s| matches!(s, Step::Removed { .. })), 0);
}

/// Remove's order at the session: its rows are deleted, then its
/// session is closed -- the store holding no row of it as it closes --
/// and the remove is sent after the close, the endpoint no longer
/// leased when it arrives; done, the key file is gone. Mutation: the
/// session closed before the rows' delete -- the close finds the rows.
#[tokio::test]
async fn the_session_closes_after_the_rows_are_gone_and_the_remove_is_sent_after_it() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    assert!(device.rows_of(&a), "the premise: a's card is a row");
    remove(&mut roster, &a, 10).await;
    assert_eq!(roster.take_change_told(), [ended(&a, RemoveEnding::Done)]);
    let order: Vec<Step> = device
        .log
        .steps()
        .into_iter()
        .filter(|s| matches!(s, Step::Close { .. } | Step::Removed { .. }))
        .collect();
    assert_eq!(
        order,
        [
            Step::Close {
                endpoint: a.clone(),
                rows_there: false
            },
            Step::Removed {
                endpoint: a.clone(),
                leased: false
            },
        ]
    );
    assert!(!device.key_file(&a), "the key file is gone");
    assert!(!device.rows_of(&a), "no row of it");
}

/// A delete the store refuses -- a refusal planted at its own card's
/// delete -- ends `Unfinished`: every row kept, the session untouched
/// and still leased, and a message sent to it afterwards is committed
/// unread under it; its row is never told partly removed. The key path
/// was taken first, as the order says. Mutation: the session closed
/// before the delete -- it is not leased.
#[tokio::test]
async fn a_failed_delete_leaves_the_session_leased_and_the_identity_receiving() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    device
        .sql()
        .execute_batch(
            "CREATE TRIGGER planted_refusal BEFORE DELETE ON own_cards \
             BEGIN SELECT RAISE(ABORT, 'planted'); END;",
        )
        .expect("planted");
    remove(&mut roster, &a, 10).await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::Unfinished)]
    );
    // Taken out before the store is opened again past the roster, whose
    // open checks the schema.
    device
        .sql()
        .execute_batch("DROP TRIGGER planted_refusal;")
        .expect("dropped");
    assert!(!device.key_file(&a), "the key path was taken first");
    assert!(device.rows_of(&a), "every row kept");
    assert!(device.leased(&a).await, "the session is untouched");
    assert_eq!(device.log.count(|s| matches!(s, Step::Close { .. })), 0);
    assert_eq!(device.log.count(|s| matches!(s, Step::Removed { .. })), 0);

    device.deliver(&a, 1).await;
    for now in 11..20 {
        roster.turn(now).await;
        if device.unread_of(&a) > 0 {
            break;
        }
    }
    assert_eq!(device.unread_of(&a), 1, "it receives with no break");
    assert_ne!(
        state_of(&mut roster, &a),
        Some(IdentityState::PartlyRemoved)
    );
}

/// What the session still held when it closed is committed nowhere and
/// told to no view: a message queued at the node for the identity when
/// Remove is pressed leaves no row under its id, and no turn after it
/// hands anything of it over. Mutation: the side closed by its ordinary
/// close, which commits what it is handed -- the message is a row.
#[tokio::test]
async fn what_the_close_hands_back_is_committed_nowhere_and_told_to_no_view() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.removes.push_back(refused_default()));
    let mut roster = device.roster(None);
    started(&mut roster).await;
    device.deliver(&a, 1).await;
    remove(&mut roster, &a, 10).await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::UnfinishedRows)]
    );
    assert!(!device.rows_of(&a), "no row under its id");
    for now in 11..20 {
        for (identity, updates) in roster.turn(now).await {
            assert!(
                identity != a
                    || updates
                        .iter()
                        .all(|u| !matches!(u, Update::Received(_) | Update::ReceivedCard(_))),
                "{updates:?}"
            );
        }
    }
    assert!(!device.rows_of(&a), "still none");
}

/// A partly removed identity: its Remove ended not finished, its rows
/// deleted.
async fn partly_removed() -> (Device, Roster<changes::Data, changes::Admins>, EndpointId) {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.removes.push_back(refused_default()));
    let mut roster = device.roster(None);
    started(&mut roster).await;
    remove(&mut roster, &a, 10).await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::UnfinishedRows)]
    );
    assert!(!device.rows_of(&a), "the premise: its rows are gone");
    (device, roster, a)
}

/// A partly removed identity is brought in front when the switcher
/// asks, and no last-front row names it: its rows are deleted, and the
/// store admits no write for it before its Remove ends; the row the start
/// wrote for the default stands. Mutation: `set_front` writing the row
/// without the `closed` check -- the row names the partly removed
/// identity.
#[tokio::test]
async fn a_partly_removed_identity_is_brought_in_front_and_no_row_names_it() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    device.script(|s| s.removes.push_back(refused_default()));
    let mut roster = device.roster(Some(b.clone()));
    started(&mut roster).await;
    assert_eq!(roster.front(), &b);
    remove(&mut roster, &a, 10).await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::UnfinishedRows)]
    );
    assert!(!device.rows_of(&a), "the premise: its rows are gone");
    assert!(matches!(
        roster.set_front(&a),
        interweave_human_app_core::SwitchOutcome::Switched { remembered: Ok(()) }
    ));
    assert_eq!(roster.front(), &a, "in front");
    assert_eq!(
        device
            .open(StoreOptions::default())
            .last_front()
            .expect("the row reads"),
        Some(b),
        "no row names it: the start's stands"
    );
    assert!(!device.rows_of(&a), "still no row under its id");
}

/// The refusal a command for a partly removed identity is answered.
fn refused_as(identity: &EndpointId, command: Command) -> Vec<(EndpointId, Vec<Update>)> {
    vec![(
        identity.clone(),
        vec![Update::Failed {
            command,
            why: Failure::StorageUnavailable,
        }],
    )]
}

/// A Save of a partly removed identity's card is refused before its
/// facade side, and writes no card row under its id. Mutation: the
/// command handed to the side -- the card is written.
#[tokio::test]
async fn from_the_deletion_no_save_writes_under_the_id() {
    let (device, mut roster, a) = partly_removed().await;
    let save = Command::SetOwnCard {
        name: "Anna".to_owned(),
        surname: None,
        photo: PhotoEdit::Keep,
    };
    let answered = roster.execute(&a, save.clone(), 20).await;
    assert_eq!(answered, Some(refused_as(&a, save)));
    assert!(!device.rows_of(&a), "no row under its id");
}

/// A send as a partly removed identity is refused before its facade
/// side, and commits no pending row under its id. Mutation: the command
/// handed to the side -- its pending row is committed.
#[tokio::test]
async fn from_the_deletion_no_send_writes_under_the_id() {
    let (device, mut roster, a) = partly_removed().await;
    let send = Command::Send {
        key: ConversationKey::Direct {
            peer: device.peer.peer().clone(),
            endpoint: Some(human()),
        },
        draft: "hi".to_owned(),
    };
    let answered = roster.execute(&a, send.clone(), 20).await;
    assert_eq!(answered, Some(refused_as(&a, send)));
    assert!(!device.rows_of(&a), "no row under its id");
}

/// A contact change routed as a partly removed identity is refused
/// before its facade side, which answers it otherwise. Mutation: the
/// command handed to the side -- it answers it as its own.
#[tokio::test]
async fn from_the_deletion_no_contact_change_writes_under_the_id() {
    let (device, mut roster, a) = partly_removed().await;
    let rename = Command::RenameContact {
        contact_id: "contact".to_owned(),
        name: "Bea".to_owned(),
    };
    let answered = roster.execute(&a, rename.clone(), 20).await;
    assert_eq!(answered, Some(refused_as(&a, rename)));
    assert!(!device.rows_of(&a), "no row under its id");
}

/// A partly removed identity is never leased again in this run: not at
/// the daemon's restart and the reconnection after it, not at a Try
/// again, not over many turns; the fake never leases it, and no open
/// names it after the Remove. Its row reads partly removed, and no turn
/// routes anything of it -- not even its closed session's own event.
/// Mutation: its side turned as any other's -- that event is routed.
#[tokio::test]
async fn a_partly_removed_identity_is_never_leased_again_in_this_run() {
    let (device, mut roster, a) = partly_removed().await;
    let opens = device.log.count(|s| *s == Step::Open(a.clone()));
    assert_eq!(
        state_of(&mut roster, &a),
        Some(IdentityState::PartlyRemoved)
    );
    let mut now = 20;
    for _ in 0..5 {
        let routed = roster.turn(now).await;
        assert!(
            routed.iter().all(|(e, u)| e != &a || u.is_empty()),
            "nothing of it routed: {routed:?}"
        );
        now += 1_000;
    }
    device.node.restart();
    for _ in 0..40 {
        roster.turn(now).await;
        now += 1_000;
    }
    let again = roster.execute(&a, Command::Reopen, now).await;
    assert_eq!(again, Some(refused_as(&a, Command::Reopen)));
    for _ in 0..40 {
        roster.turn(now).await;
        assert!(!device.leased(&a).await, "never leased at {now}");
        now += 1_000;
    }
    assert!(device.leased(&human()).await, "the first came back");
    assert_eq!(
        device.log.count(|s| *s == Step::Open(a.clone())),
        opens,
        "no open names it"
    );
}

/// A Remove stopped at the platform key ends `Unfinished`: the key file
/// is gone, the rows are there, the session untouched, and a message
/// sent to it afterwards is committed unread under it.
#[tokio::test]
async fn a_remove_stopped_at_the_platform_key_leaves_the_identity_receiving() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster_with(
        device.open(StoreOptions::default()),
        None,
        Arc::new(RetireRefused),
    );
    started(&mut roster).await;
    remove(&mut roster, &a, 10).await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::Unfinished)]
    );
    assert!(!device.key_file(&a), "the key path was taken");
    assert!(device.rows_of(&a), "the rows are there");
    assert!(device.leased(&a).await, "the session is untouched");
    device.deliver(&a, 1).await;
    for now in 11..20 {
        roster.turn(now).await;
        if device.unread_of(&a) > 0 {
            break;
        }
    }
    assert_eq!(device.unread_of(&a), 1, "it receives");
}

/// A Remove whose key file is unlinked and whose key directory cannot
/// then be synced ends `Unfinished`, which says the key was removed --
/// never `Refused`, whose text says nothing was changed (ADR-0063
/// decision 2, A 2026-11-23): the key file gone, the rows there, the
/// session untouched and no remove sent. A `0300` directory allows the
/// unlink and refuses the open the sync needs; root opens it anyway, so
/// the test is skipped as root (effective uid 0), saying so.
#[tokio::test]
async fn a_key_directory_that_cannot_be_synced_ends_unfinished() {
    use std::os::unix::fs::PermissionsExt as _;
    if interweave_test_support::net::effective_uid() == Some(0) {
        eprintln!("skipped: as root a 0300 directory opens, so the sync cannot be made to fail");
        return;
    }
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let file = interweave_human_store::identity_key::key_path(&device.paths, &a);
    let dir = file.parent().expect("the key directory").to_path_buf();
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(&dir, mode(0o300)).expect("chmod");
    let opens = std::fs::File::open(&dir).is_ok();
    remove(&mut roster, &a, 10).await;
    std::fs::set_permissions(&dir, mode(0o700)).expect("chmod back");
    assert!(
        !opens,
        "the premise: this process cannot open the directory"
    );
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::Unfinished)]
    );
    assert!(!device.key_file(&a), "the key file is gone");
    assert!(device.rows_of(&a), "the rows are there");
    assert!(device.leased(&a).await, "the session is untouched");
    assert_eq!(
        device.log.count(|s| matches!(s, Step::Removed { .. })),
        0,
        "no remove sent"
    );
}

/// `identity`'s key opened from its file, as a root gives it.
fn give_key_source(
    roster: &mut Roster<changes::Data, changes::Admins>,
    device: &Device,
    identity: &EndpointId,
) {
    roster
        .side_mut(identity)
        .expect("held")
        .set_key_source(KeySource::new(
            device.paths.clone(),
            identity.clone(),
            Box::new(FilesystemCustody),
        ));
}

/// The identity's own key, as a start of its view reads it.
fn own_key(roster: &mut Roster<changes::Data, changes::Admins>, identity: &EndpointId) -> OwnKey {
    roster
        .side_mut(identity)
        .expect("held")
        .start()
        .expect("a start")
        .identity
        .expect("its view")
        .key
}

/// A Share of `identity`'s card on a route of the peer's: its updates.
async fn share(
    roster: &mut Roster<changes::Data, changes::Admins>,
    device: &Device,
    identity: &EndpointId,
    now: u64,
) -> Vec<Update> {
    let key = ConversationKey::Direct {
        peer: device.peer.peer().clone(),
        endpoint: Some(human()),
    };
    roster
        .execute(identity, Command::ShareCard(key), now)
        .await
        .expect("held")
        .into_iter()
        .filter(|(e, _)| e == identity)
        .flat_map(|(_, updates)| updates)
        .collect()
}

/// After the stop: the identity holds no key -- its view reads it missing,
/// the next turn tells the model so, and a Share is refused with no card
/// queued.
async fn holds_no_key(
    roster: &mut Roster<changes::Data, changes::Admins>,
    device: &Device,
    identity: &EndpointId,
    stop: &str,
) {
    let missing = OwnKey::Unusable(KeyProblem::Missing);
    let told: Vec<OwnKey> = roster
        .turn(11)
        .await
        .into_iter()
        .filter(|(e, _)| e == identity)
        .flat_map(|(_, updates)| updates)
        .filter_map(|u| match u {
            Update::IdentityShown(view) => Some(view.key),
            _ => None,
        })
        .collect();
    assert_eq!(
        told,
        std::slice::from_ref(&missing),
        "{stop}: the view is told once"
    );
    assert_eq!(
        own_key(roster, identity),
        missing,
        "{stop}: as a start reads it"
    );
    assert!(
        !device.key_file(identity),
        "{stop}: no key made in its place"
    );
    let shared = share(roster, device, identity, 12).await;
    assert!(
        shared.iter().any(|u| matches!(
            u,
            Update::Failed {
                command: Command::ShareCard(_),
                why: Failure::NoIdentityKey
            }
        )),
        "{stop}: {shared:?}"
    );
    assert!(
        !shared
            .iter()
            .any(|u| matches!(u, Update::CardQueued { .. } | Update::Sent { .. })),
        "{stop}: nothing sent: {shared:?}"
    );
    assert!(
        roster
            .turn(13)
            .await
            .iter()
            .all(|(e, updates)| e != identity
                || !updates
                    .iter()
                    .any(|u| matches!(u, Update::IdentityShown(_)))),
        "{stop}: told once, not at every turn"
    );
}

/// A Remove that stops after its key step took the key file -- its
/// directory not synced, its platform key not retired, its rows' delete
/// refused -- leaves the identity holding no key: one whose key is
/// missing, as a start without the file reads it, told so at its next
/// turn, and signing no card (identities §7, "Its key path"; ADR-0063
/// decision 2, ADR-0067 decision 5). The unsynced directory is skipped
/// as root, which opens a `0300` directory anyway. Mutation: the
/// roster's `key_removed` calls dropped -- each stop's view is still
/// `Ready` and the Share queues a card.
#[tokio::test]
async fn a_remove_stopped_after_its_key_step_holds_no_key() {
    use std::os::unix::fs::PermissionsExt as _;
    let ready = |key: &OwnKey| matches!(key, OwnKey::Ready { .. });

    // The platform key not retired.
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster_with(
        device.open(StoreOptions::default()),
        None,
        Arc::new(RetireRefused),
    );
    started(&mut roster).await;
    give_key_source(&mut roster, &device, &a);
    assert!(
        ready(&own_key(&mut roster, &a)),
        "the premise: its key is held"
    );
    remove(&mut roster, &a, 10).await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::Unfinished)]
    );
    holds_no_key(&mut roster, &device, &a, "the platform key").await;

    // The rows' delete refused.
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    give_key_source(&mut roster, &device, &a);
    assert!(
        ready(&own_key(&mut roster, &a)),
        "the premise: its key is held"
    );
    device
        .sql()
        .execute_batch(
            "CREATE TRIGGER planted_refusal BEFORE DELETE ON own_cards \
             BEGIN SELECT RAISE(ABORT, 'planted'); END;",
        )
        .expect("planted");
    remove(&mut roster, &a, 10).await;
    device
        .sql()
        .execute_batch("DROP TRIGGER planted_refusal;")
        .expect("dropped");
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::Unfinished)]
    );
    holds_no_key(&mut roster, &device, &a, "the rows' delete").await;

    // The key directory not synced.
    if interweave_test_support::net::effective_uid() == Some(0) {
        eprintln!("skipped: as root a 0300 directory opens, so the sync cannot be made to fail");
        return;
    }
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    give_key_source(&mut roster, &device, &a);
    assert!(
        ready(&own_key(&mut roster, &a)),
        "the premise: its key is held"
    );
    let file = interweave_human_store::identity_key::key_path(&device.paths, &a);
    let dir = file.parent().expect("the key directory").to_path_buf();
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(&dir, mode(0o300)).expect("chmod");
    remove(&mut roster, &a, 10).await;
    std::fs::set_permissions(&dir, mode(0o700)).expect("chmod back");
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::Unfinished)]
    );
    holds_no_key(&mut roster, &device, &a, "the unsynced directory").await;
}

/// A Remove whose key step is refused outright -- a key directory whose
/// mode lets others in fails its check, the file still at its path --
/// changes nothing, and the key stays held. Mutation: the roster's
/// `key_removed` called on that stop too -- the key is opened again in
/// the unsafe directory and refused.
#[tokio::test]
async fn a_remove_whose_key_step_is_refused_keeps_the_key_held() {
    use std::os::unix::fs::PermissionsExt as _;
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    give_key_source(&mut roster, &device, &a);
    let held = own_key(&mut roster, &a);
    assert!(
        matches!(held, OwnKey::Ready { .. }),
        "the premise: {held:?}"
    );
    let file = interweave_human_store::identity_key::key_path(&device.paths, &a);
    let dir = file.parent().expect("the key directory").to_path_buf();
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(&dir, mode(0o777)).expect("chmod");
    remove(&mut roster, &a, 10).await;
    std::fs::set_permissions(&dir, mode(0o700)).expect("chmod back");
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::Refused)]
    );
    assert!(device.key_file(&a), "the premise: the file is at its path");
    assert_eq!(own_key(&mut roster, &a), held, "the key stays held");
    for (e, updates) in roster.turn(11).await {
        assert!(
            e != a
                || !updates
                    .iter()
                    .any(|u| matches!(u, Update::IdentityShown(_))),
            "nothing to tell: {updates:?}"
        );
    }
}

/// A Remove asked again on a partly removed identity that stops before
/// the send ends `UnfinishedRows`, not `Unfinished` ("the identity is
/// still here"): its rows were deleted by the first. A `0300` key
/// directory refuses the open the sync needs; root opens it anyway, so
/// the test is skipped as root. Mutation: the `closed` check dropped
/// from the stop's ending -- it ends `Unfinished`.
#[tokio::test]
async fn a_remove_again_stopped_before_the_send_stays_partly_removed() {
    use std::os::unix::fs::PermissionsExt as _;
    if interweave_test_support::net::effective_uid() == Some(0) {
        eprintln!("skipped: as root a 0300 directory opens, so the sync cannot be made to fail");
        return;
    }
    let (device, mut roster, a) = partly_removed().await;
    let sent = device.log.count(|s| matches!(s, Step::Removed { .. }));
    let file = interweave_human_store::identity_key::key_path(&device.paths, &a);
    let dir = file.parent().expect("the key directory").to_path_buf();
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(&dir, mode(0o300)).expect("chmod");
    let opens = std::fs::File::open(&dir).is_ok();
    remove(&mut roster, &a, 20).await;
    std::fs::set_permissions(&dir, mode(0o700)).expect("chmod back");
    assert!(
        !opens,
        "the premise: this process cannot open the directory"
    );
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::UnfinishedRows)]
    );
    assert_eq!(
        device.log.count(|s| matches!(s, Step::Removed { .. })),
        sent,
        "no remove sent"
    );
}

/// The same when the key step is refused outright: a key directory whose
/// mode lets others in fails its check, which on an identity with rows
/// is a Remove refused with nothing changed, but on a partly removed one
/// is still partly removed (identities §7: each Remove again ends as the
/// first did until the device removes the endpoint). Mutation: the key
/// path's stop ending `Refused` whatever `closed` holds.
#[tokio::test]
async fn a_remove_again_whose_key_step_is_refused_stays_partly_removed() {
    use std::os::unix::fs::PermissionsExt as _;
    let (device, mut roster, a) = partly_removed().await;
    let sent = device.log.count(|s| matches!(s, Step::Removed { .. }));
    let file = interweave_human_store::identity_key::key_path(&device.paths, &a);
    let dir = file.parent().expect("the key directory").to_path_buf();
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(&dir, mode(0o777)).expect("chmod");
    remove(&mut roster, &a, 20).await;
    std::fs::set_permissions(&dir, mode(0o700)).expect("chmod back");
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::UnfinishedRows)]
    );
    assert_eq!(
        device.log.count(|s| matches!(s, Step::Removed { .. })),
        sent,
        "no remove sent"
    );
}

/// And when the rows' delete is refused: a row written under the id
/// inside the window (here the last-front row) is Remove again's to take
/// (ADR-0061 A 2026-11-28), and a delete refused there leaves the
/// identity partly removed, never "still here". Mutation: the failed
/// delete ending `Unfinished` whatever `closed` holds.
#[tokio::test]
async fn a_remove_again_whose_delete_is_refused_stays_partly_removed() {
    let (device, mut roster, a) = partly_removed().await;
    let sent = device.log.count(|s| matches!(s, Step::Removed { .. }));
    device
        .open(StoreOptions::default())
        .set_last_front(&a)
        .expect("a row under the id, written in the window");
    device
        .sql()
        .execute_batch(
            "CREATE TRIGGER planted_refusal BEFORE DELETE ON settings \
             BEGIN SELECT RAISE(ABORT, 'planted'); END;",
        )
        .expect("planted");
    remove(&mut roster, &a, 20).await;
    device
        .sql()
        .execute_batch("DROP TRIGGER planted_refusal;")
        .expect("dropped");
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::UnfinishedRows)]
    );
    assert_eq!(
        device
            .open(StoreOptions::default())
            .last_front()
            .expect("read"),
        Some(a.clone()),
        "the premise: the delete was refused, the row kept"
    );
    assert_eq!(
        device.log.count(|s| matches!(s, Step::Removed { .. })),
        sent,
        "no remove sent"
    );
}

/// The 5 s bound on the facade's queue: a Remove taken up 5,000 ms after
/// its press takes nothing -- the key at its path, the rows there, the
/// session leased, no remove sent -- and ends `Refused`; one taken up
/// 4,999 ms after runs. Mutation: `>=` made `>` -- the first runs.
#[tokio::test]
async fn a_deletion_that_waited_past_its_bound_is_dropped() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let late = 10 + CHANGE_QUEUE_WAIT_MS;
    roster
        .change(IdentityAct::Remove(a.clone()), 10, late)
        .await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::Refused)]
    );
    assert!(device.key_file(&a), "the key is at its path");
    assert!(device.rows_of(&a), "the rows are there");
    assert!(device.leased(&a).await, "the session is leased");
    assert_eq!(device.log.count(|s| matches!(s, Step::Removed { .. })), 0);

    roster
        .change(
            IdentityAct::Remove(a.clone()),
            late - (CHANGE_QUEUE_WAIT_MS - 1),
            late,
        )
        .await;
    assert_eq!(roster.take_change_told(), [ended(&a, RemoveEnding::Done)]);
    assert!(!device.key_file(&a));
}

/// While a Remove's remove is waited for, its identity's row is told as
/// it was before the press; partly removed only once the Remove ends not
/// finished -- the remove dropped at the add's wait and the list read
/// back still holding the id. Mutation: the state told from the
/// deletion -- partly removed while it runs.
#[tokio::test]
async fn while_a_remove_runs_its_row_is_told_as_before_and_partly_removed_only_at_its_end() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| {
        s.removes.push_back(Reply::Holds);
        s.listed = vec![view(&human()), view(&a)];
    });
    let mut roster = device.roster(None);
    started(&mut roster).await;
    assert_eq!(state_of(&mut roster, &a), Some(IdentityState::Ready));
    remove(&mut roster, &a, 10).await;
    assert!(roster.take_change_told().is_empty(), "it runs");
    roster.turn(11).await;
    let held = roster.held_if_changed();
    assert!(
        held.as_ref().is_none_or(|held| held
            .iter()
            .any(|h| h.key.as_str() == a.as_str() && h.state == IdentityState::Ready)),
        "told as before: {held:?}"
    );
    roster.turn(10 + ADD_WAIT_MS).await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::UnfinishedRows)]
    );
    assert_eq!(
        state_of(&mut roster, &a),
        Some(IdentityState::PartlyRemoved)
    );
}

/// A Remove done un-holds the identity: it leaves the held list, the
/// open order and what the view is told, its alias with it; the one in
/// front, it brings the default in front, and the last-front row is
/// written naming it, the delete having taken the one that named the
/// identity removed (STATE.md, A 2026-12-18, which reversed Q-N6's "no
/// row"). Mutations: the front left as it was -- the front names no held
/// identity; `unhold` without its write -- the row reads none.
#[tokio::test]
async fn a_remove_done_unholds_it_and_brings_the_default_in_front_when_it_was_in_front() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    let mut roster = device.roster(Some(b.clone()));
    started(&mut roster).await;
    assert!(matches!(
        roster.set_front(&a),
        interweave_human_app_core::SwitchOutcome::Switched { remembered: Ok(()) }
    ));
    let _ = roster.held_if_changed();
    remove(&mut roster, &a, 10).await;
    assert_eq!(roster.take_change_told(), [ended(&a, RemoveEnding::Done)]);
    assert!(!roster.held().any(|e| e == &a), "not held");
    assert!(!roster.open_order().contains(&a));
    assert_eq!(roster.front(), &b, "the default in front");
    let told = roster.held_if_changed().expect("told again");
    assert!(told.iter().all(|h| h.key.as_str() != a.as_str()));
    assert!(told.iter().all(|h| h.alias != "added-0"), "its alias went");
    assert_eq!(
        device
            .open(StoreOptions::default())
            .last_front()
            .expect("the row reads"),
        Some(b.clone()),
        "the row names the default that came in front"
    );
    // Its turns are over: nothing of it is routed.
    for now in 11..15 {
        assert!(roster.turn(now).await.iter().all(|(e, _)| e != &a));
    }
}

/// Three held, the identity in front removed: the default that came in
/// front at the Remove's end is in front at the next start, though Make
/// default moved the default to the third between (STATE.md, A
/// 2026-12-18: a change of the default between two starts moves
/// nothing). Mutation: `unhold` without its write -- the delete took the
/// row, and the next start resolves the new default.
#[tokio::test]
async fn a_remove_of_the_front_writes_what_came_in_front_and_make_default_moves_nothing_at_the_next_start()
 {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    let mut roster = device.roster(Some(b.clone()));
    started(&mut roster).await;
    let _ = roster.set_front(&a);
    remove(&mut roster, &a, 10).await;
    assert_eq!(roster.take_change_told(), [ended(&a, RemoveEnding::Done)]);
    assert_eq!(roster.front(), &b, "the premise: the default came in front");
    roster
        .change(IdentityAct::MakeDefault(human()), 11, 11)
        .await;
    for now in 12..15 {
        roster.turn(now).await;
    }
    assert!(
        roster.take_change_told().iter().any(|t| matches!(
            t,
            IdentityTold::DefaultEnded {
                ending: interweave_human_ui_model::DefaultEnding::Done,
                ..
            }
        )),
        "the premise: the default moved"
    );
    drop(roster);

    let after = Device::reopen(device.root.clone(), vec![b.clone()]);
    let restarted = after.roster(Some(human()));
    assert_eq!(restarted.front(), &b, "in front as when the client closed");
}

/// A Remove that takes the identity in front away brings in front a
/// default that is partly removed -- a list named it the default after
/// its Remove ended not finished -- and no row names it: its rows were
/// deleted, as `set_front`'s own check says
/// (`a_partly_removed_identity_is_brought_in_front_and_no_row_names_it`).
/// Mutation: `remember_front` without its `closed` check -- the row names
/// the partly removed identity.
#[tokio::test]
async fn a_partly_removed_default_brought_in_front_by_a_remove_has_no_row_naming_it() {
    let device = Device::new(2);
    let (a, b) = (device.added(0), device.added(1));
    let as_default = |e: &EndpointId| {
        let mut v = view(e);
        v.default = true;
        v
    };
    device.script(|s| {
        s.removes.push_back(refused_default());
        s.listed = vec![view(&human()), view(&a), as_default(&b)];
    });
    let mut roster = device.roster(Some(b.clone())).cleaning();
    started(&mut roster).await;
    assert_eq!(roster.front(), &b);
    remove(&mut roster, &a, 10).await;
    for now in 11..14 {
        roster.turn(now).await;
    }
    assert!(
        roster
            .take_change_told()
            .contains(&ended(&a, RemoveEnding::UnfinishedRows)),
        "the premise: partly removed"
    );

    // Another client made it the default; the list says so.
    device.script(|s| s.listed = vec![view(&human()), as_default(&a), view(&b)]);
    roster.add(AddAct::ListOpened, 20);
    for now in 21..24 {
        roster.turn(now).await;
    }
    let _ = roster.take_change_told();
    device.script(|s| s.listed = vec![view(&human()), as_default(&a)]);
    remove(&mut roster, &b, 30).await;
    for now in 31..34 {
        roster.turn(now).await;
    }
    assert!(
        roster
            .take_change_told()
            .contains(&ended(&b, RemoveEnding::Done)),
        "the premise: the front removed"
    );
    assert_eq!(roster.front(), &a, "the partly removed default in front");
    assert_eq!(
        device
            .open(StoreOptions::default())
            .last_front()
            .expect("the row reads"),
        None,
        "no row names it"
    );
}

/// A Remove again of a partly removed identity completes: its key path
/// holds nothing, its rows are gone, its session is not closed a second
/// time, and the remove answered `removed` un-holds it.
#[tokio::test]
async fn a_remove_again_on_a_partly_removed_identity_completes() {
    let (device, mut roster, a) = partly_removed().await;
    remove(&mut roster, &a, 30).await;
    assert_eq!(roster.take_change_told(), [ended(&a, RemoveEnding::Done)]);
    assert!(!roster.held().any(|e| e == &a));
    assert_eq!(
        device
            .log
            .count(|s| matches!(s, Step::Close { endpoint, .. } if endpoint == &a)),
        1,
        "closed once"
    );
    assert_eq!(
        device
            .log
            .count(|s| matches!(s, Step::Removed { endpoint, .. } if endpoint == &a)),
        2
    );
}

/// The set a roster leaves for the next one built in the same process
/// (Android builds one at each start of its service; ADR-0061 decision
/// 7, A 2026-11-28): a Remove not finished puts the identity in it, a
/// roster built after over it holds the identity partly removed and
/// never leases it, and that roster's Remove again, ending done, takes it
/// out, so the set never names an identity no roster holds. Mutations:
/// the second roster not started from the set -- the identity is leased
/// again; `unhold` leaving the set as it was -- the set still names the
/// identity removed.
#[tokio::test]
async fn a_carried_set_names_a_partly_removed_identity_until_its_remove_completes() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.removes.push_back(refused_default()));
    let closed = ClosedIdentities::new();
    let mut roster = device.roster_carrying(None, closed.clone());
    started(&mut roster).await;
    remove(&mut roster, &a, 10).await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::UnfinishedRows)]
    );
    assert_eq!(closed.names(), std::slice::from_ref(&a), "the set names it");
    drop(roster);

    let mut again = device.roster_carrying(None, closed.clone());
    assert!(!again.open_order().contains(&a), "never turned");
    started(&mut again).await;
    for now in 3..6 {
        again.turn(now).await;
        assert!(!device.leased(&a).await, "never leased at {now}");
    }
    assert_eq!(state_of(&mut again, &a), Some(IdentityState::PartlyRemoved));

    remove(&mut again, &a, 20).await;
    assert_eq!(again.take_change_told(), [ended(&a, RemoveEnding::Done)]);
    assert!(!again.held().any(|e| e == &a), "the premise: it left");
    assert!(closed.names().is_empty(), "the set names it no more");
}

/// The clean-up rule's taking of a partly removed identity -- a list that
/// answered lacks its id, and its key path holds nothing since its Remove
/// took the key -- takes it out of the set a later roster would start
/// from. Mutation: `unhold` leaving the set as it was -- the set still
/// names it.
#[tokio::test]
async fn the_clean_up_rules_taking_leaves_no_partly_removed_identity_in_the_carried_set() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| {
        s.removes.push_back(refused_default());
        s.listed = vec![view(&human()), view(&a)];
    });
    let closed = ClosedIdentities::new();
    let mut roster = device.roster_carrying(None, closed.clone()).cleaning();
    started(&mut roster).await;
    remove(&mut roster, &a, 10).await;
    for now in 11..14 {
        roster.turn(now).await;
    }
    assert!(
        roster
            .take_change_told()
            .contains(&ended(&a, RemoveEnding::UnfinishedRows)),
        "the premise: partly removed"
    );
    assert_eq!(closed.names(), std::slice::from_ref(&a), "the set names it");

    device.script(|s| s.listed = vec![view(&human())]);
    roster.add(AddAct::ListOpened, 20);
    for now in 21..24 {
        roster.turn(now).await;
    }
    assert!(
        roster
            .take_change_told()
            .contains(&IdentityTold::Left(a.clone())),
        "the premise: the rule took it"
    );
    assert!(closed.names().is_empty(), "the set names it no more");
}

/// A start over a set naming a partly removed identity that the profile's
/// default names -- another client made it the default after its Remove
/// ended not finished -- and a last-front row naming no identity held:
/// the default is put in front, and the start writes no row naming it,
/// as `remember_front` says of a partly removed identity. Mutation: the
/// roster given the set only after the start's write -- the row names
/// the partly removed identity.
#[tokio::test]
async fn a_start_carrying_a_partly_removed_default_writes_no_row_naming_it() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.removes.push_back(refused_default()));
    let closed = ClosedIdentities::new();
    let mut roster = device.roster_carrying(None, closed.clone());
    started(&mut roster).await;
    remove(&mut roster, &a, 10).await;
    assert_eq!(
        roster.take_change_told(),
        [ended(&a, RemoveEnding::UnfinishedRows)],
        "the premise: partly removed"
    );
    drop(roster);
    let stranger = interweave_test_support::endpoint_keys::endpoint_id("stranger");
    device
        .open(StoreOptions::default())
        .set_last_front(&stranger)
        .expect("a row naming no identity held");

    let restarted = device.roster_carrying(Some(a.clone()), closed.clone());
    assert_eq!(restarted.front(), &a, "the default in front");
    assert_eq!(
        device
            .open(StoreOptions::default())
            .last_front()
            .expect("the row reads"),
        Some(stranger),
        "no row names it: the start wrote none"
    );
}

/// The remove's call holds no other identity's turn: while it is never
/// answered, a message to the first identity is drained and committed
/// unread, and the Remove has not ended. Run on a thread of its own and
/// waited for with `recv_timeout`, so a Remove that blocks fails here
/// instead of hanging the suite. Mutation: the remove polled until it
/// ends inside the act -- the act never returns.
#[test]
fn the_calls_of_a_remove_hold_no_other_identitys_turn() {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async {
            let device = Device::new(1);
            let a = device.added(0);
            device.script(|s| s.removes.push_back(Reply::Holds));
            let mut roster = device.roster(None);
            started(&mut roster).await;
            remove(&mut roster, &a, 10).await;
            device.deliver(&human(), 1).await;
            for now in 11..40 {
                roster.turn(now).await;
                if device.unread_of(&human()) > 0 {
                    break;
                }
            }
            assert_eq!(device.unread_of(&human()), 1, "the first drained it");
            assert!(roster.take_change_told().is_empty(), "the remove waits");
        });
        let _ = done.send(());
    });
    finished
        .recv_timeout(Duration::from_secs(60))
        .expect("the turns ran while the remove was waited for");
}

/// The dialog's count is the identity's own: a send of the added
/// identity that timed out may have reached, and the first identity's
/// count is none; a partly removed identity's is none. Mutation: the
/// first identity's count told for every identity.
#[tokio::test]
async fn the_count_the_dialog_asks_is_that_identitys_alone() {
    let device = Device::new(1);
    let a = device.added(0);
    device.script(|s| s.removes.push_back(refused_default()));
    let mut roster = device.roster(None);
    started(&mut roster).await;
    device.node.inject_send(TransportError::Timeout);
    let send = Command::Send {
        key: ConversationKey::Direct {
            peer: device.peer.peer().clone(),
            endpoint: Some(human()),
        },
        draft: "hi".to_owned(),
    };
    roster.execute(&a, send, 5).await.expect("held");
    for now in 6..10 {
        roster.turn(now).await;
    }
    for identity in [&a, &human()] {
        roster
            .change(IdentityAct::RemoveAsked(identity.clone()), 10, 10)
            .await;
    }
    assert_eq!(
        roster.take_change_told(),
        [
            IdentityTold::RemoveCount {
                identity: a.clone(),
                count: 1
            },
            IdentityTold::RemoveCount {
                identity: human(),
                count: 0
            },
        ]
    );
    remove(&mut roster, &a, 11).await;
    let _ = roster.take_change_told();
    roster
        .change(IdentityAct::RemoveAsked(a.clone()), 12, 12)
        .await;
    assert_eq!(
        roster.take_change_told(),
        [IdentityTold::RemoveCount {
            identity: a,
            count: 0
        }]
    );
}

/// Design acceptance 12, STATE.md: Remove of an identity deletes its
/// stored joins in the rows' transaction, through the roster; another
/// identity's join of the same channel stays, and no later open joins it
/// for the identity removed. Mutation (in the store, as run there): the
/// join table left out of the tables a Remove deletes from -- the row
/// stays.
#[tokio::test]
async fn remove_leaves_no_join_row_of_the_identity() {
    let news = interweave_transport_api::ChannelId::parse("news").expect("valid");
    let device = Device::new(1);
    let a = device.added(0);
    let store = device.open(StoreOptions::default());
    store
        .handle_speaking_as(a.clone())
        .add_channel_join(&news, 1)
        .expect("a row");
    store
        .handle_speaking_as(human())
        .add_channel_join(&news, 1)
        .expect("a row");
    drop(store);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    remove(&mut roster, &a, 10).await;
    assert_eq!(roster.take_change_told(), [ended(&a, RemoveEnding::Done)]);
    assert!(device.joined(&a).is_empty(), "no join row of it");
    assert_eq!(device.joined(&human()), vec![news], "the other's stays");
    assert!(!device.rows_of(&a), "no row of it at all");
}
