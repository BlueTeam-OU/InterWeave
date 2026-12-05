// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! An identity's joined channels, as the roster carries them out
//! (`architecture/clients/human/STATE.md`, "An identity's joined
//! channels"; design/2026-12-03-channel-join-leave.md): a Join checked
//! before the session is asked and its stored join committed in the turn
//! that reads the answer, over the device of `changes/mod.rs`, whose
//! sessions log every join, leave and broadcast and can refuse a join or
//! hold its answer, and a real store on disk.
//!
//! What this does NOT prove: a real daemon's subscription table (the
//! device refuses where told), a window, the model's texts (ui-model's).
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`,
//! or generated into a temporary directory).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use changes::{Admins, Data, Device, human, started};
use interweave_human_app_core::test_hooks::{Fault, StoreFaults};
use interweave_human_app_core::{Command, IdentityAct, Roster, Routed, Update};
use interweave_human_store::{CHANNEL_JOIN_CAP, StoreOptions};
use interweave_human_transport_client::JOIN_WAIT_MS;
use interweave_human_ui_model::JoinOutcome;
use interweave_transport_api::{ChannelId, EndpointId};

type Held = Roster<Data, Admins>;

fn ch(name: &str) -> ChannelId {
    ChannelId::parse(name).expect("valid")
}

/// The Joins `identity` was told ended in `routed`, in order.
fn ended(routed: &Routed, identity: &EndpointId) -> Vec<(ChannelId, JoinOutcome)> {
    routed
        .iter()
        .filter(|(e, _)| e == identity)
        .flat_map(|(_, updates)| updates)
        .filter_map(|u| match u {
            Update::JoinEnded { channel, outcome } => Some((channel.clone(), *outcome)),
            _ => None,
        })
        .collect()
}

/// Carry out a Join of `channel` as `identity` at `now`: what it told.
async fn join(roster: &mut Held, identity: &EndpointId, channel: &ChannelId, now: u64) -> Routed {
    roster
        .execute(identity, Command::JoinChannel(channel.clone()), now)
        .await
        .expect("held")
}

/// Turns from `from`, one a millisecond apart, until `identity` is told a
/// Join ended, at most 20: what each told, together.
async fn until_ended(roster: &mut Held, identity: &EndpointId, from: u64) -> Routed {
    let mut all = Routed::new();
    for now in from..from + 20 {
        let routed = roster.turn(now).await;
        let done = !ended(&routed, identity).is_empty();
        all.extend(routed);
        if done {
            break;
        }
    }
    all
}

fn joined_count(device: &Device, identity: &EndpointId, channel: &ChannelId) -> usize {
    device
        .joins_of(identity)
        .iter()
        .filter(|c| *c == channel)
        .count()
}

fn leaves_of(device: &Device, identity: &EndpointId) -> Vec<ChannelId> {
    device.log.with(|s| {
        s.leaves
            .iter()
            .filter(|(e, _)| e == identity)
            .map(|(_, c)| c.clone())
            .collect()
    })
}

/// `n` stored joins of `identity`, written past the roster, `c0` first.
fn rows(device: &Device, identity: &EndpointId, n: usize) {
    let mut store = device
        .open(StoreOptions::default())
        .handle_speaking_as(identity.clone());
    for i in 0..n {
        store
            .add_channel_join(&ch(&format!("c{i}")), 1)
            .expect("a row");
    }
}

/// STATE.md: "the identity's session joins first and the row is
/// committed on its answer". Asked, nothing is told and no row written;
/// the turn that reads the answer commits the row and tells `Joined`.
/// The facade is told the commit: the session the first identity's Turn
/// on opens joins the channel. Mutation: no `join_committed` -- the new
/// session does not join it.
#[tokio::test(flavor = "multi_thread")]
async fn a_join_commits_its_row_in_the_turn_that_reads_the_answer() {
    let device = Device::new(1);
    let a = device.added(0);
    let mut roster = device.roster(Some(a.clone()));
    started(&mut roster).await;
    let news = ch("news");
    let asked = join(&mut roster, &human(), &news, 10).await;
    assert!(ended(&asked, &human()).is_empty(), "asked, not answered");
    assert!(
        device.joined(&human()).is_empty(),
        "no row before the answer"
    );
    let routed = roster.turn(11).await;
    assert_eq!(
        ended(&routed, &human()),
        [(news.clone(), JoinOutcome::Joined { at: changes::WALL })]
    );
    assert_eq!(
        device.joined(&human()),
        vec![news.clone()],
        "in the same turn"
    );
    assert_eq!(joined_count(&device, &human(), &news), 1);

    // A new session: the Turn off and on of the first identity.
    let mut now = 20;
    for on in [false, true] {
        roster
            .change(
                IdentityAct::SetEnabled {
                    identity: human(),
                    on,
                },
                now,
                now,
            )
            .await;
        for _ in 0..40 {
            now += 1_000;
            roster.turn(now).await;
        }
    }
    assert!(device.leased(&human()).await, "the premise: leased again");
    assert_eq!(
        joined_count(&device, &human(), &news),
        2,
        "the new session joined the committed row"
    );
}

/// Design acceptance 7: a Join the session refuses is told `Refused` --
/// never `Failed`, whose text says to try again -- writes no row, and is
/// never asked again by the client. Mutation: a refusal told `Failed`.
#[tokio::test]
async fn a_join_the_session_refuses_writes_no_row_and_is_not_asked_again() {
    let device = Device::new(0);
    let full = ch("full");
    device.script(|s| {
        s.refuse_joins.insert(full.clone());
    });
    let mut roster = device.roster(None);
    started(&mut roster).await;
    join(&mut roster, &human(), &full, 10).await;
    let routed = until_ended(&mut roster, &human(), 11).await;
    assert_eq!(
        ended(&routed, &human()),
        [(full.clone(), JoinOutcome::Refused)]
    );
    for now in 40..140 {
        roster.turn(now).await;
    }
    assert_eq!(joined_count(&device, &human(), &full), 1, "asked once");
    assert!(device.joined(&human()).is_empty(), "no row");
}

/// STATE.md: a Join whose answer is lost while the session lives is
/// refused, and the client ends that join; what was taken for it stays as
/// unread content does. The post taken before the bound is committed
/// unread and handed to the model; at the bound the Join is `Failed`, no
/// row is written and a leave is asked. Mutation: a lost answer told
/// `Refused`.
#[tokio::test]
async fn a_join_whose_answer_is_lost_writes_no_row_is_left_and_what_it_took_stays_unread() {
    let device = Device::new(0);
    let lost = ch("lost");
    device.script(|s| {
        s.held_joins
            .insert(lost.clone(), Arc::new(AtomicBool::new(false)));
    });
    let mut roster = device.roster(None);
    started(&mut roster).await;
    join(&mut roster, &human(), &lost, 10).await;
    let routed = roster.turn(11).await;
    assert!(ended(&routed, &human()).is_empty(), "no answer yet");
    device.publish(&lost, 1).await;
    let mut received = 0;
    for now in 12..20 {
        let routed = roster.turn(now).await;
        received += routed
            .iter()
            .flat_map(|(_, u)| u)
            .filter(|u| matches!(u, Update::Received(_)))
            .count();
    }
    assert_eq!(received, 1, "handed to the model");
    assert_eq!(device.unread_in(&human(), &lost), 1);
    let routed = until_ended(&mut roster, &human(), 10 + JOIN_WAIT_MS).await;
    assert_eq!(
        ended(&routed, &human()),
        [(lost.clone(), JoinOutcome::Failed)]
    );
    for now in 0..3 {
        roster.turn(11 + JOIN_WAIT_MS + now).await;
    }
    assert_eq!(leaves_of(&device, &human()), vec![lost.clone()], "left");
    assert!(device.joined(&human()).is_empty(), "no row");
    assert_eq!(device.unread_in(&human(), &lost), 1, "what it took stays");
}

/// STATE.md: where the session joins and the row's commit then fails, the
/// client ends that join and the Join is refused -- `Failed`, as a lost
/// answer is. Mutation: a failed commit not ending the join -- no leave.
#[tokio::test]
async fn a_join_whose_row_does_not_commit_is_left_and_told_failed() {
    let device = Device::new(0);
    let mut roster = device.roster(None);
    let faults = Arc::new(StoreFaults::default());
    roster
        .side_mut(&human())
        .expect("held")
        .lay_store_faults(Arc::clone(&faults));
    started(&mut roster).await;
    faults.set_join_commit(Fault::Fail);
    let news = ch("news");
    join(&mut roster, &human(), &news, 10).await;
    let routed = until_ended(&mut roster, &human(), 11).await;
    assert_eq!(
        ended(&routed, &human()),
        [(news.clone(), JoinOutcome::Failed)]
    );
    for now in 40..43 {
        roster.turn(now).await;
    }
    assert_eq!(leaves_of(&device, &human()), vec![news.clone()]);
    assert!(device.joined(&human()).is_empty());
}

/// Design acceptance 8b: a post the session took while the Join waited
/// for its answer is committed unread, and stays so when the row's commit
/// then fails, the client ending the join. Mutation: the failed commit
/// not ending the join -- no leave. (Whether the post is committed while
/// the Join waits is the facade's, pinned by its own tests.)
#[tokio::test]
async fn a_join_whose_row_does_not_commit_after_a_post_was_taken_keeps_the_post_unread() {
    let device = Device::new(0);
    let news = ch("news");
    let gate = Arc::new(AtomicBool::new(false));
    device.script(|s| {
        s.held_joins.insert(news.clone(), Arc::clone(&gate));
    });
    let mut roster = device.roster(None);
    let faults = Arc::new(StoreFaults::default());
    roster
        .side_mut(&human())
        .expect("held")
        .lay_store_faults(Arc::clone(&faults));
    started(&mut roster).await;
    join(&mut roster, &human(), &news, 10).await;
    roster.turn(11).await;
    device.publish(&news, 1).await;
    for now in 12..16 {
        roster.turn(now).await;
    }
    assert_eq!(device.unread_in(&human(), &news), 1, "taken meanwhile");
    faults.set_join_commit(Fault::Fail);
    gate.store(true, Ordering::SeqCst);
    let routed = until_ended(&mut roster, &human(), 16).await;
    assert_eq!(
        ended(&routed, &human()),
        [(news.clone(), JoinOutcome::Failed)]
    );
    for now in 40..43 {
        roster.turn(now).await;
    }
    assert_eq!(leaves_of(&device, &human()), vec![news.clone()]);
    assert_eq!(device.unread_in(&human(), &news), 1, "still unread");
    assert!(device.joined(&human()).is_empty());
}

/// STATE.md: "a 65th Join is refused before the session is asked". At 64
/// stored joins the Join is `Limit` in its own execute and the session
/// never sees it. Mutation: the count not checked -- the session is asked
/// (the store's own bound then answers it).
#[tokio::test]
async fn the_65th_join_is_refused_before_the_session_is_asked() {
    let device = Device::new(0);
    rows(&device, &human(), CHANNEL_JOIN_CAP);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let late = ch("late");
    let told = join(&mut roster, &human(), &late, 10).await;
    assert_eq!(ended(&told, &human()), [(late.clone(), JoinOutcome::Limit)]);
    for now in 11..15 {
        roster.turn(now).await;
    }
    assert_eq!(joined_count(&device, &human(), &late), 0, "never asked");
    assert_eq!(device.joined(&human()).len(), CHANNEL_JOIN_CAP);
}

/// STATE.md: a Join that names a channel the identity already holds a
/// row for is answered as joined, writes nothing and is no 65th.
/// Mutation: the count checked before the held rows -- `Limit`.
#[tokio::test]
async fn a_join_of_a_held_channel_at_64_rows_is_answered_joined() {
    let device = Device::new(0);
    rows(&device, &human(), CHANNEL_JOIN_CAP);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let held = ch("c5");
    let told = join(&mut roster, &human(), &held, 10).await;
    assert_eq!(
        ended(&told, &human()),
        [(held.clone(), JoinOutcome::AlreadyJoined)]
    );
    assert_eq!(joined_count(&device, &human(), &held), 1, "the open's");
}

/// STATE.md: a Join of the first identity that names a channel of the
/// configuration is answered as joined and writes no row, whatever its
/// count of rows, the answer saying it is the configuration's. Mutation:
/// the count checked first -- `Limit`.
#[tokio::test]
async fn a_join_of_the_configurations_channel_writes_no_row_whatever_the_count() {
    let device = Device::new(0);
    rows(&device, &human(), CHANNEL_JOIN_CAP);
    let room = ch("room");
    let mut roster = device.roster_desiring(None, vec![room.clone()]);
    started(&mut roster).await;
    let told = join(&mut roster, &human(), &room, 10).await;
    assert_eq!(
        ended(&told, &human()),
        [(room.clone(), JoinOutcome::Settings)]
    );
    assert!(!device.joined(&human()).contains(&room), "no row");
}

/// Design acceptance 4: the configuration's channel joined under an added
/// identity is that identity's stored join -- the configuration is the
/// first identity's alone. Mutation: every side given the configuration's
/// channels -- `Settings`, no row.
#[tokio::test]
async fn the_same_channel_joined_under_an_added_identity_is_that_identitys_row() {
    let device = Device::new(1);
    let a = device.added(0);
    let room = ch("room");
    let mut roster = device.roster_desiring(None, vec![room.clone()]);
    started(&mut roster).await;
    join(&mut roster, &a, &room, 10).await;
    let routed = until_ended(&mut roster, &a, 11).await;
    assert!(matches!(
        ended(&routed, &a).as_slice(),
        [(c, JoinOutcome::Joined { .. })] if *c == room
    ));
    assert_eq!(device.joined(&a), vec![room.clone()]);
    assert!(device.joined(&human()).is_empty());
}

/// Design acceptance 11b: a Join of a stored join the session refused at
/// its open asks nothing and is `NotJoinedNow`. Mutation: such a row
/// answered `AlreadyJoined`.
#[tokio::test]
async fn a_join_of_a_row_refused_at_the_open_asks_nothing_and_says_not_joined_now() {
    let device = Device::new(0);
    let full = ch("full");
    device
        .open(StoreOptions::default())
        .add_channel_join(&full, 1)
        .expect("a row");
    device.script(|s| {
        s.refuse_joins.insert(full.clone());
    });
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let told = join(&mut roster, &human(), &full, 10).await;
    assert_eq!(
        ended(&told, &human()),
        [(full.clone(), JoinOutcome::NotJoinedNow)]
    );
    for now in 11..14 {
        roster.turn(now).await;
    }
    assert_eq!(joined_count(&device, &human(), &full), 1, "the open's");
}

/// STATE.md: a Join while the identity holds no session is refused before
/// the session is asked; one of a channel already held is answered as
/// joined without one. Mutation: the session's absence checked first --
/// the held channel answered `NoSession`.
#[tokio::test]
async fn a_join_with_no_session_is_refused_and_an_already_held_one_is_answered_without_one() {
    let device = Device::new(0);
    let held = ch("held");
    device
        .open(StoreOptions::default())
        .add_channel_join(&held, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    // No turn: nothing is open.
    let x = ch("x");
    let told = join(&mut roster, &human(), &x, 0).await;
    assert_eq!(ended(&told, &human()), [(x, JoinOutcome::NoSession)]);
    let told = join(&mut roster, &human(), &held, 0).await;
    assert_eq!(ended(&told, &human()), [(held, JoinOutcome::AlreadyJoined)]);
    assert!(device.joins_of(&human()).is_empty(), "nothing asked");
}
