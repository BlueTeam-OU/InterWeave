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
use interweave_human_app_core::test_hooks::{Fault, LeaveRace, StoreFaults};
use interweave_human_app_core::{
    CHANGE_QUEUE_WAIT_MS, Command, IdentityAct, IdentityTold, Roster, Routed, Update,
};
use interweave_human_client_api::ClientEvent;
use interweave_human_store::{CHANNEL_JOIN_CAP, RowId, StoreOptions};
use interweave_human_transport_client::JOIN_WAIT_MS;
use interweave_human_ui_model::{
    CancelledPost, ConversationKey, JoinOutcome, LeaveCounts, LeaveEnding, LeaveTold,
};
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

// --- Leave ---------------------------------------------------------------

/// What a Leave's dialog told: `pending` posts, `may_have_reached` of them
/// as posts that may have reached the channel.
fn told(pending: u64, may_have_reached: u64) -> LeaveTold {
    LeaveTold {
        pending,
        may_have_reached,
    }
}

/// Leave `channel` as `identity`, pressed at `asked` and taken up at
/// `now`, the `told` counts confirmed: how it ended.
async fn leave(
    roster: &mut Held,
    identity: &EndpointId,
    channel: &ChannelId,
    told: LeaveTold,
    asked: u64,
    now: u64,
) -> LeaveEnding {
    roster
        .change(
            IdentityAct::LeaveChannel {
                identity: identity.clone(),
                channel: channel.clone(),
                told,
            },
            asked,
            now,
        )
        .await;
    let told = roster.take_change_told();
    let mut ends = told.into_iter().filter_map(|t| match t {
        IdentityTold::LeaveEnded {
            identity: e,
            channel: c,
            ending,
        } if e == *identity && c == *channel => Some(ending),
        _ => None,
    });
    let ending = ends.next().expect("told once");
    assert!(ends.next().is_none(), "once");
    ending
}

/// The counts of `channel`'s Leave dialog as `identity`.
async fn counted(
    roster: &mut Held,
    identity: &EndpointId,
    channel: &ChannelId,
) -> Option<LeaveCounts> {
    roster
        .change(
            IdentityAct::LeaveAsked {
                identity: identity.clone(),
                channel: channel.clone(),
            },
            0,
            0,
        )
        .await;
    roster
        .take_change_told()
        .into_iter()
        .find_map(|t| match t {
            IdentityTold::LeaveCount { counts, .. } => Some(counts),
            _ => None,
        })
        .expect("told")
}

/// A post to `channel` as `identity`, committed pending: its row.
async fn post(roster: &mut Held, identity: &EndpointId, channel: &ChannelId, now: u64) -> RowId {
    let routed = roster
        .execute(
            identity,
            Command::Send {
                key: ConversationKey::Channel(channel.clone()),
                draft: "pending".to_owned(),
            },
            now,
        )
        .await
        .expect("held");
    routed
        .iter()
        .flat_map(|(_, u)| u)
        .find_map(|u| match u {
            Update::Sent { row, .. } => Some(*row),
            _ => None,
        })
        .expect("committed")
}

fn pending_of(device: &Device, identity: &EndpointId) -> usize {
    device
        .open(StoreOptions::default())
        .handle_speaking_as(identity.clone())
        .pending_outbound()
        .expect("pending rows")
        .len()
}

fn broadcasts_to(device: &Device, channel: &ChannelId) -> usize {
    device
        .log
        .with(|s| s.broadcasts.iter().filter(|(_, c)| c == channel).count())
}

/// STATE.md: Leave "deletes the row and then ends the session's join".
/// Done, the stored join is gone and the session is asked to leave.
/// Mutation: no session leave -- none asked.
#[tokio::test]
async fn leave_deletes_the_row_then_asks_the_session_to_leave() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    started(&mut roster).await;
    assert_eq!(
        leave(&mut roster, &human(), &news, told(0, 0), 10, 10).await,
        LeaveEnding::Done {
            cancelled: Vec::new()
        }
    );
    assert!(device.joined(&human()).is_empty(), "the row is gone");
    for now in 11..14 {
        roster.turn(now).await;
    }
    assert_eq!(leaves_of(&device, &human()), vec![news.clone()]);
}

/// STATE.md: the pending posts are cancelled by the Leave, in the row's
/// transaction, with no undo; the facade cancels its own copy of each
/// before its next tick, so no later tick attempts one, its cancel saying
/// which may have reached the channel, and that report reaches no view --
/// the model lets go of the rows the Leave names. Mutation (as run): no
/// `client.cancel` -- the post attempted before is told as not reached,
/// and the facade still holds it (the Remove dialog counts it).
#[tokio::test]
async fn leave_cancels_the_pending_posts_in_the_facade_too() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    // A post attempted before this process: its outcome is not known here,
    // so it may have reached the channel (agreed amendment A1b).
    let first = {
        let mut before = device.roster(None);
        post(&mut before, &human(), &news, 0).await
    };
    device
        .open(StoreOptions::default())
        .record_attempt(first, 1)
        .expect("an attempt");
    let mut roster = device.roster(None);
    // Before any turn: no session, so neither is attempted now.
    let second = post(&mut roster, &human(), &news, 0).await;
    assert_eq!(pending_of(&device, &human()), 2);
    let counts = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!((counts.pending, counts.may_have_reached), (2, 1));
    assert_eq!(
        leave(&mut roster, &human(), &news, counts.told(), 0, 0).await,
        LeaveEnding::Done {
            cancelled: vec![
                CancelledPost {
                    row: first,
                    may_have_reached: true
                },
                CancelledPost {
                    row: second,
                    may_have_reached: false
                },
            ]
        }
    );
    assert_eq!(
        pending_of(&device, &human()),
        0,
        "deleted in its transaction"
    );
    // The facade holds neither: the Remove dialog counts no post of them
    // that may have reached.
    roster.change(IdentityAct::RemoveAsked(human()), 0, 0).await;
    assert!(
        roster
            .take_change_told()
            .contains(&IdentityTold::RemoveCount {
                identity: human(),
                count: 0
            }),
        "the facade settled its copies"
    );
    let mut reported = 0;
    for now in 1..30 {
        let routed = roster.turn(now).await;
        reported += routed
            .iter()
            .flat_map(|(_, u)| u)
            .filter(|u| {
                matches!(u, Update::Client(ClientEvent::Outbound(o)) if o.row == first || o.row == second)
            })
            .count();
    }
    assert_eq!(broadcasts_to(&device, &news), 0, "never attempted");
    assert_eq!(reported, 0, "the Leave told them, no row's status did");
    // Joined again, a new post goes out: nothing of the cancelled posts
    // is held ahead of it in the channel's order.
    join(&mut roster, &human(), &news, 30).await;
    let routed = until_ended(&mut roster, &human(), 31).await;
    assert!(matches!(
        ended(&routed, &human()).as_slice(),
        [(_, JoinOutcome::Joined { .. })]
    ));
    post(&mut roster, &human(), &news, 60).await;
    for now in 61..80 {
        roster.turn(now).await;
    }
    assert_eq!(broadcasts_to(&device, &news), 1, "the new post alone");
}

/// Design §7.3: with no session the delete is the whole act, and no later
/// open joins the channel. Mutation: no session leave -- the facade still
/// holds the row, and the open joins it.
#[tokio::test]
async fn leave_with_no_session_is_the_delete_alone() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    assert_eq!(
        leave(&mut roster, &human(), &news, told(0, 0), 0, 0).await,
        LeaveEnding::Done {
            cancelled: Vec::new()
        }
    );
    started(&mut roster).await;
    assert!(device.leased(&human()).await, "the premise: open");
    assert!(device.joins_of(&human()).is_empty(), "news not joined");
    assert!(device.joined(&human()).is_empty());
}

/// Design §7.2, acceptance 9b: a Leave taken up at or past its bound from
/// the press deletes nothing and ends `Failed`; its Try again, a new
/// press, leaves. Mutation: the bound not checked -- done at once.
#[tokio::test]
async fn a_leave_taken_up_past_its_bound_deletes_nothing_and_ends_failed() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let late = 10 + CHANGE_QUEUE_WAIT_MS;
    assert_eq!(
        leave(&mut roster, &human(), &news, told(0, 0), 10, late).await,
        LeaveEnding::Failed
    );
    assert_eq!(device.joined(&human()), vec![news.clone()], "kept");
    assert!(matches!(
        leave(&mut roster, &human(), &news, told(0, 0), late, late + 1).await,
        LeaveEnding::Done { .. }
    ));
    assert!(device.joined(&human()).is_empty());
}

/// A Leave the store refuses changes nothing: the row and the pending
/// post stay, no leave is asked, `Failed`. Mutation: the refusal ignored
/// -- done.
#[tokio::test]
async fn a_leave_the_store_refuses_changes_nothing() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    let faults = Arc::new(StoreFaults::default());
    roster
        .side_mut(&human())
        .expect("held")
        .lay_store_faults(Arc::clone(&faults));
    post(&mut roster, &human(), &news, 0).await;
    faults.set_leave_delete(Fault::Fail);
    assert_eq!(
        leave(&mut roster, &human(), &news, told(1, 0), 0, 0).await,
        LeaveEnding::Failed
    );
    started(&mut roster).await;
    assert_eq!(device.joined(&human()), vec![news.clone()]);
    assert!(leaves_of(&device, &human()).is_empty());
    assert_eq!(joined_count(&device, &human(), &news), 1, "still joined");
}

/// STATE.md: Leave is offered for a channel the configuration does not
/// name; the configuration decides where a stored join names it too. Its
/// counts are not told and its Leave deletes nothing. Mutation: the
/// configuration not checked -- counted and done.
#[tokio::test]
async fn a_leave_of_the_configurations_channel_is_refused_also_with_a_row() {
    let device = Device::new(0);
    let room = ch("room");
    device
        .open(StoreOptions::default())
        .add_channel_join(&room, 1)
        .expect("a row");
    let mut roster = device.roster_desiring(None, vec![room.clone()]);
    started(&mut roster).await;
    assert_eq!(counted(&mut roster, &human(), &room).await, None);
    assert_eq!(
        leave(&mut roster, &human(), &room, told(0, 0), 10, 10).await,
        LeaveEnding::Failed
    );
    assert_eq!(device.joined(&human()), vec![room.clone()], "kept");
}

/// STATE.md, A 2026-12-05: the dialog's counts are the channel's and the
/// identity's -- an unread post, a pending one -- and where they cannot
/// be counted none is told, so no dialog opens and nothing changes.
/// Mutation: the counts' fault ignored -- counted.
#[tokio::test]
async fn counts_that_cannot_be_read_refuse_the_leave() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    let faults = Arc::new(StoreFaults::default());
    roster
        .side_mut(&human())
        .expect("held")
        .lay_store_faults(Arc::clone(&faults));
    // Before the session opens: the post waits, never attempted.
    post(&mut roster, &human(), &news, 0).await;
    let counts = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!((counts.pending, counts.may_have_reached), (1, 0));
    started(&mut roster).await;
    device.publish(&news, 1).await;
    for now in 3..8 {
        roster.turn(now).await;
    }
    let counts = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!((counts.unread, counts.kept, counts.pending), (1, 0, 0));
    faults.set_leave_counts(Fault::Fail);
    assert_eq!(counted(&mut roster, &human(), &news).await, None);
}

/// The dialog's counts read the channel's own pending rows: beside more
/// of the identity's pending rows elsewhere than one page of
/// `pending_outbound` holds, they are read, the channel's attempted post
/// counted as one that may have reached it. Mutations (as run): the
/// counts read through `pending_outbound` again -- none is told; the
/// stored attempt not read -- none may have reached.
#[tokio::test]
async fn the_leave_counts_are_read_beside_more_than_a_page_of_other_pending_rows() {
    let device = Device::new(0);
    let news = ch("news");
    let other = ch("other");
    {
        let mut store = device.open(StoreOptions::default());
        store.add_channel_join(&news, 1).expect("a row");
        store.add_channel_join(&other, 1).expect("a row");
    }
    let attempted = {
        let mut before = device.roster(None);
        // Before any turn: no session, so none is attempted.
        for now in 0..257 {
            post(&mut before, &human(), &other, now).await;
        }
        let attempted = post(&mut before, &human(), &news, 300).await;
        post(&mut before, &human(), &news, 301).await;
        attempted
    };
    assert!(
        matches!(
            device.open(StoreOptions::default()).pending_outbound(),
            Err(interweave_human_store::StoreError::TooManyRows { .. })
        ),
        "more than one page of pending rows"
    );
    // Attempted before this process: it may have reached the channel.
    device
        .open(StoreOptions::default())
        .record_attempt(attempted, 302)
        .expect("an attempt");
    let mut roster = device.roster(None);
    let counts = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!((counts.pending, counts.may_have_reached), (2, 1));
}

/// STATE.md, A 2026-12-05: a Leave that would cancel more posts than the
/// person was told is refused with nothing changed. Mutation: the told
/// count not carried -- done, the post cancelled.
#[tokio::test]
async fn a_leave_with_more_pending_than_told_deletes_nothing() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    post(&mut roster, &human(), &news, 0).await;
    assert_eq!(
        leave(&mut roster, &human(), &news, told(0, 0), 0, 0).await,
        LeaveEnding::MorePending
    );
    assert_eq!(pending_of(&device, &human()), 1);
    assert_eq!(device.joined(&human()), vec![news.clone()]);
}

/// STATE.md, A 2026-12-07: a post that gains its first attempt after the
/// counts were told, the total unchanged, was told as not sent: the Leave
/// is refused with nothing changed, the row and the post still stored.
/// The attempt is recorded through the store's handle, since with no
/// session the facade attempts nothing. Mutations: the facade passing
/// the told total as the store's second count -- done, the post
/// cancelled; passing `0` as it -- the control, told the recount, is
/// refused.
#[tokio::test]
async fn a_leave_after_an_attempt_gained_since_the_count_deletes_nothing() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    let row = post(&mut roster, &human(), &news, 0).await;
    let counts = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!((counts.pending, counts.may_have_reached), (1, 0));
    device
        .open(StoreOptions::default())
        .record_attempt(row, 1)
        .expect("an attempt");
    assert_eq!(
        leave(&mut roster, &human(), &news, counts.told(), 0, 0).await,
        LeaveEnding::MorePending
    );
    assert_eq!(pending_of(&device, &human()), 1, "the post stays");
    assert_eq!(device.joined(&human()), vec![news.clone()], "the row stays");
    // Control: the recount told, the Leave is done.
    assert!(matches!(
        leave(&mut roster, &human(), &news, told(1, 1), 0, 0).await,
        LeaveEnding::Done { .. }
    ));
    assert_eq!(pending_of(&device, &human()), 0);
}

/// STATE.md, A 2026-12-07 (ii): for a Leave's counts a post that holds
/// an attempt may have reached the channel, whatever its last attempt
/// said. A post whose one attempt was refused as never having left
/// (`Overloaded`) is still being sent, the facade reporting nothing of it
/// that may have reached; the dialog counts it as may have reached, as
/// the store's recount does, and the Leave is done. Mutation: the counts
/// reading the facade's last report (the code before (ii)) -- the dialog
/// tells `(1, 0)`, which the store's recount of one attempted post would
/// refuse on every Try again.
#[tokio::test]
async fn a_channel_whose_post_never_left_is_left_its_post_told_as_may_have_reached() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    device.log.with(|s| {
        s.refuse_broadcasts.insert(news.clone());
    });
    let mut roster = device.roster(None);
    started(&mut roster).await;
    let row = post(&mut roster, &human(), &news, 3).await;
    let mut attempted = false;
    for now in 4..40 {
        roster.turn(now).await;
        if broadcasts_to(&device, &news) > 0 {
            attempted = true;
            break;
        }
    }
    assert!(attempted, "the post was attempted and refused");
    let stored = device
        .open(StoreOptions::default())
        .handle_speaking_as(human())
        .channel_pending(&news)
        .expect("pending");
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].row_id, row);
    assert!(stored[0].attempted, "the row holds the attempt");
    let counts = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!(
        (counts.pending, counts.may_have_reached),
        (1, 1),
        "told as may have reached"
    );
    assert!(matches!(
        leave(&mut roster, &human(), &news, counts.told(), 0, 0).await,
        LeaveEnding::Done { .. }
    ));
    assert_eq!(pending_of(&device, &human()), 0, "left, the post cancelled");
    assert!(device.joined(&human()).is_empty(), "the row is gone");
}

// --- The Leave race ----------------------------------------------------------
// TEST/DEBUG BUILDS ONLY (tools/checks/check_shipped_test_hooks.sh)

/// A side of `roster`'s first identity with `race` laid for its next
/// Leave dialog: the faults that carry it.
fn racing(roster: &mut Held, race: LeaveRace) -> Arc<StoreFaults> {
    let faults = Arc::new(StoreFaults::default());
    faults.set_leave_race(race);
    roster
        .side_mut(&human())
        .expect("held")
        .lay_store_faults(Arc::clone(&faults));
    faults
}

/// The posts to `channel` a turn told as sent.
fn sent_to(routed: &Routed, channel: &ChannelId) -> Vec<RowId> {
    routed
        .iter()
        .flat_map(|(_, u)| u)
        .filter_map(|u| match u {
            Update::Sent {
                key: ConversationKey::Channel(c),
                row,
                ..
            } if c == channel => Some(*row),
            _ => None,
        })
        .collect()
}

/// Acceptance 9d's first run, by the test build's `post` race: the dialog
/// told 1 pending post, one more is committed once the counts are read,
/// and the Leave told the old counts ends `MorePending` with nothing
/// deleted. The race acts once: the Try again's dialog counts both and
/// commits none. The next turn tells the raced post as a Send's, and the
/// Leave told both cancels it in the facade as any other. Mutations (as
/// run): the race's post not committed -- the Leave is done; the race
/// not taken (acting at every count) -- a third post at the Try again.
#[tokio::test]
async fn a_post_raced_after_the_count_refuses_the_leave_it_was_not_told_of() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    racing(&mut roster, LeaveRace::Post);
    // No session: nothing is attempted.
    post(&mut roster, &human(), &news, 0).await;
    let counts = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!(
        (counts.pending, counts.may_have_reached),
        (1, 0),
        "from before"
    );
    assert_eq!(pending_of(&device, &human()), 2, "one more committed");
    assert_eq!(
        leave(&mut roster, &human(), &news, counts.told(), 0, 0).await,
        LeaveEnding::MorePending
    );
    assert_eq!(pending_of(&device, &human()), 2, "nothing deleted");
    assert_eq!(device.joined(&human()), vec![news.clone()], "the row stays");
    // The turn opens the session: held, so neither post is attempted.
    let hold = device.root.join("send-hold");
    std::fs::write(&hold, b"").expect("the hold");
    roster
        .side_mut(&human())
        .expect("held")
        .hold_attempts_while(Some(hold));
    let raced = sent_to(&roster.turn(1).await, &news);
    assert_eq!(raced.len(), 1, "told as a Send's");
    let again = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!((again.pending, again.may_have_reached), (2, 0));
    assert_eq!(pending_of(&device, &human()), 2, "once");
    let LeaveEnding::Done { cancelled } =
        leave(&mut roster, &human(), &news, again.told(), 2, 2).await
    else {
        panic!("left");
    };
    assert!(cancelled.iter().any(|c| c.row == raced[0]), "cancelled");
    assert_eq!(pending_of(&device, &human()), 0);
}

/// Acceptance 9d's third run, by the test build's `attempt` race: the
/// dialog told 1 post with no attempt, it gains one once the counts are
/// read, and the Leave told the old counts ends `MorePending` with
/// nothing deleted; the recount tells it as one that may have reached
/// the channel. Mutation (as run): no attempt recorded -- the Leave is
/// done.
#[tokio::test]
async fn an_attempt_raced_after_the_count_refuses_the_leave_it_was_not_told_of() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    racing(&mut roster, LeaveRace::Attempt);
    post(&mut roster, &human(), &news, 0).await;
    let counts = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!(
        (counts.pending, counts.may_have_reached),
        (1, 0),
        "from before"
    );
    assert_eq!(
        leave(&mut roster, &human(), &news, counts.told(), 0, 0).await,
        LeaveEnding::MorePending
    );
    assert_eq!(pending_of(&device, &human()), 1, "nothing deleted");
    assert_eq!(device.joined(&human()), vec![news.clone()], "the row stays");
    let again = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!((again.pending, again.may_have_reached), (1, 1));
}

/// The test build's hold: while its file exists, a ready session's turns
/// attempt no pending post, over many turns; once it is removed, the next
/// turns attempt it. Mutation (as run): the hold not consulted where the
/// attempts are made -- the post is broadcast while held.
#[tokio::test]
async fn while_the_hold_file_exists_no_post_is_attempted() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let hold = device.root.join("send-hold");
    std::fs::write(&hold, b"").expect("the hold");
    let mut roster = device.roster(None);
    roster
        .side_mut(&human())
        .expect("held")
        .hold_attempts_while(Some(hold.clone()));
    started(&mut roster).await;
    post(&mut roster, &human(), &news, 3).await;
    for now in 4..40 {
        roster.turn(now).await;
    }
    assert_eq!(
        broadcasts_to(&device, &news),
        0,
        "none attempted while held"
    );
    assert_eq!(pending_of(&device, &human()), 1);
    std::fs::remove_file(&hold).expect("the hold lifted");
    for now in 40..80 {
        roster.turn(now).await;
        if broadcasts_to(&device, &news) > 0 {
            break;
        }
    }
    assert_eq!(broadcasts_to(&device, &news), 1, "attempted once lifted");
}

/// Acceptance 9d's fourth run, by the test build's `post-held` race: the
/// counted post is sent while the dialog is open, and only once the hold
/// begins is the raced post committed, never attempted while the hold
/// lasts; the Leave told the old counts goes ahead and cancels it.
/// Mutation (as run): the race posting at the count, the hold not waited
/// for -- the raced post is broadcast behind the counted one.
#[tokio::test]
async fn a_held_race_posts_once_the_hold_begins_and_never_attempts_it() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let hold = device.root.join("send-hold");
    let mut roster = device.roster(None);
    racing(&mut roster, LeaveRace::PostHeld);
    roster
        .side_mut(&human())
        .expect("held")
        .hold_attempts_while(Some(hold.clone()));
    post(&mut roster, &human(), &news, 0).await;
    let counts = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!((counts.pending, counts.may_have_reached), (1, 0));
    started(&mut roster).await;
    for now in 3..40 {
        roster.turn(now).await;
        if pending_of(&device, &human()) == 0 {
            break;
        }
    }
    assert_eq!(broadcasts_to(&device, &news), 1, "the counted post sent");
    assert_eq!(pending_of(&device, &human()), 0, "and no post raced yet");
    std::fs::write(&hold, b"").expect("the hold");
    let raced = sent_to(&roster.turn(40).await, &news);
    assert_eq!(raced.len(), 1, "raced once the hold began");
    for now in 41..80 {
        roster.turn(now).await;
    }
    assert_eq!(
        broadcasts_to(&device, &news),
        1,
        "the raced post never attempted"
    );
    assert_eq!(pending_of(&device, &human()), 1);
    let LeaveEnding::Done { cancelled } =
        leave(&mut roster, &human(), &news, counts.told(), 80, 80).await
    else {
        panic!("left");
    };
    assert_eq!(
        cancelled.iter().map(|c| c.row).collect::<Vec<_>>(),
        raced,
        "the raced post cancelled"
    );
    assert_eq!(pending_of(&device, &human()), 0);
}

/// The `post-held` race with no hold file named has nothing to wait for
/// and so never fires: over many turns no post is committed, and the
/// Leave told the counts is done. Mutation (as run): the race committing
/// without a hold -- the first turn tells the raced post as sent, and the
/// loop's "no post raced" fails.
#[tokio::test]
async fn a_held_race_with_no_hold_file_named_posts_nothing() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    racing(&mut roster, LeaveRace::PostHeld);
    post(&mut roster, &human(), &news, 0).await;
    let counts = counted(&mut roster, &human(), &news).await.expect("read");
    assert_eq!((counts.pending, counts.may_have_reached), (1, 0));
    for now in 1..40 {
        let routed = roster.turn(now).await;
        assert!(sent_to(&routed, &news).is_empty(), "no post raced");
    }
    // The counted post was sent by the turns and no other was committed.
    assert_eq!(pending_of(&device, &human()), 0, "no post committed");
    assert_eq!(broadcasts_to(&device, &news), 1, "only the counted post");
    assert!(matches!(
        leave(&mut roster, &human(), &news, counts.told(), 40, 40).await,
        LeaveEnding::Done { .. }
    ));
}

/// STATE.md: after a Leave no later post is stored for that identity --
/// one still reaching its session, queued before the leave was answered,
/// is dropped uncommitted -- while another identity that joined the
/// channel takes it. Mutation: the Leave leaving the facade's row in
/// place -- the post is committed under the identity that left.
#[tokio::test]
async fn after_a_leave_a_later_post_is_stored_nowhere_for_it_and_the_other_identity_takes_it() {
    let device = Device::new(1);
    let b = device.added(0);
    let news = ch("news");
    let store = device.open(StoreOptions::default());
    store
        .handle_speaking_as(human())
        .add_channel_join(&news, 1)
        .expect("a row");
    store
        .handle_speaking_as(b.clone())
        .add_channel_join(&news, 1)
        .expect("a row");
    drop(store);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    assert!(matches!(
        leave(&mut roster, &b, &news, told(0, 0), 10, 10).await,
        LeaveEnding::Done { .. }
    ));
    // Before any tick polls the leave: the node still holds b's join.
    device.publish(&news, 1).await;
    for now in 11..20 {
        roster.turn(now).await;
    }
    assert_eq!(device.unread_in(&human(), &news), 1, "the other takes it");
    assert_eq!(device.unread_in(&b, &news), 0, "stored nowhere for b");
    assert_eq!(
        roster.side(&b).expect("held").client().dropped_not_joined(),
        1,
        "it reached b's session and was dropped"
    );
}

/// human-client-ui.md §13: two identities that joined one channel each
/// commit a post once, under each, and read it apart. Mutation: an
/// identity's rows not given its client -- the second commits nothing.
#[tokio::test]
async fn two_identities_that_joined_one_channel_commit_a_post_once_each_and_read_it_apart() {
    let device = Device::new(1);
    let b = device.added(0);
    let news = ch("news");
    let store = device.open(StoreOptions::default());
    store
        .handle_speaking_as(human())
        .add_channel_join(&news, 1)
        .expect("a row");
    store
        .handle_speaking_as(b.clone())
        .add_channel_join(&news, 1)
        .expect("a row");
    drop(store);
    let mut roster = device.roster(None);
    started(&mut roster).await;
    device.publish(&news, 1).await;
    let mut row = None;
    for now in 3..10 {
        for (identity, updates) in roster.turn(now).await {
            for update in updates {
                if let Update::Received(received) = update
                    && identity == human()
                {
                    row = Some(received.row);
                }
            }
        }
    }
    assert_eq!(device.unread_in(&human(), &news), 1);
    assert_eq!(device.unread_in(&b, &news), 1);
    roster
        .execute(&human(), Command::MarkRead(row.expect("handed over")), 20)
        .await;
    assert_eq!(device.unread_in(&human(), &news), 0, "read under one");
    assert_eq!(device.unread_in(&b, &news), 1, "the other unchanged");
}

// --- what the model is told ---------------------------------------------

/// STATE.md: after a Leave the conversation stays listed while it holds an
/// unread or kept row and no longer; a start's summary carries each
/// conversation's kept rows, so the model can tell. A channel holding one
/// kept post and nothing unread is summarised with its kept count.
/// Mutation: the kept count not read -- 0.
#[tokio::test]
async fn the_start_counts_each_conversations_kept_rows() {
    let device = Device::new(0);
    let news = ch("news");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    started(&mut roster).await;
    device.publish(&news, 1).await;
    let mut row = None;
    for now in 3..10 {
        for (_, updates) in roster.turn(now).await {
            for update in updates {
                if let Update::Received(received) = update {
                    row = Some(received.row);
                }
            }
        }
    }
    let mut store = device.open(StoreOptions::default());
    let held = store
        .mark_read(row.expect("handed over"), 20)
        .expect("read");
    store.keep(&held, 21).expect("kept");
    drop(store);
    let start = roster
        .start()
        .into_iter()
        .find(|(e, _)| *e == human())
        .map(|(_, s)| s.expect("started"))
        .expect("held");
    let summary = start
        .summaries
        .iter()
        .find(|s| s.conversation == ConversationKey::Channel(news.clone()))
        .expect("summarised");
    assert_eq!((summary.unread, summary.kept), (0, 1));
}

/// A surface that shows nothing and hands over nothing.
struct Blank;

impl interweave_human_app_core::Surface for Blank {
    fn render(&mut self, _model: &interweave_human_ui_model::UiModel) {}
    fn take_events(
        &mut self,
        _model: &interweave_human_ui_model::UiModel,
    ) -> Vec<interweave_human_ui_model::ViewEvent> {
        Vec::new()
    }
}

impl interweave_human_app_core::Opener for Blank {
    fn open(&mut self, _destination: &str) {}
    fn ask_network_access(&mut self) {}
    fn authenticate(&mut self) {}
}

/// STATE.md: a joined channel is listed for its identity from its row
/// before any post, and a channel of the configuration for the first
/// identity alone. Each identity's start carries its stored joins with
/// their time and the configuration's channels its client was built with,
/// none for an added identity; a model told it lists both. Mutations: the
/// configuration given to every side -- the added identity's start names
/// `room`; the start not telling the model -- `x` is not listed.
#[tokio::test]
async fn the_start_lists_the_rows_and_the_configurations_channels_before_any_post() {
    use interweave_human_ui_model::ChannelStanding;
    let device = Device::new(1);
    let a = device.added(0);
    let (room, x, y) = (ch("room"), ch("x"), ch("y"));
    let store = device.open(StoreOptions::default());
    store
        .handle_speaking_as(human())
        .add_channel_join(&x, 7)
        .expect("a row");
    store
        .handle_speaking_as(a.clone())
        .add_channel_join(&y, 8)
        .expect("a row");
    drop(store);
    let mut roster = device.roster_desiring(None, vec![room.clone()]);
    let starts = roster.start();
    let start_of = |identity: &EndpointId| {
        starts
            .iter()
            .find(|(e, _)| e == identity)
            .map(|(_, s)| s.as_ref().expect("started").clone())
            .expect("held")
    };
    let first = start_of(&human());
    assert_eq!(first.channels.joined, vec![(x.clone(), 7)]);
    assert_eq!(first.channels.configured, vec![room.clone()]);
    let added = start_of(&a);
    assert_eq!(added.channels.joined, vec![(y, 8)]);
    assert!(added.channels.configured.is_empty(), "the first's alone");

    let mut side = interweave_human_app_core::ModelSide::new(Blank, Blank);
    side.apply(Update::Started(Box::new(first)));
    assert_eq!(
        side.model().channel_standing(&x),
        Some(ChannelStanding::Joined)
    );
    assert_eq!(
        side.model().channel_standing(&room),
        Some(ChannelStanding::Settings)
    );
    let listed: Vec<ConversationKey> = side
        .model()
        .conversations()
        .into_iter()
        .map(|c| c.key)
        .collect();
    assert!(listed.contains(&ConversationKey::Channel(x)), "{listed:?}");
    assert!(
        listed.contains(&ConversationKey::Channel(room)),
        "{listed:?}"
    );
}

/// The stored joins the session does not hold, told for each open (D3 of
/// the plan): refused at an open, the turn that reads it tells it, and a
/// start made then carries it; the next open, which the session joins,
/// tells it held again. Mutation: the turns not comparing the refused
/// rows -- nothing is told.
#[tokio::test(flavor = "multi_thread")]
async fn a_row_refused_at_an_open_is_told_by_the_turn_and_untold_at_the_next_open() {
    let device = Device::new(1);
    let a = device.added(0);
    let full = ch("full");
    device
        .open(StoreOptions::default())
        .add_channel_join(&full, 1)
        .expect("a row");
    device.script(|s| {
        s.refuse_joins.insert(full.clone());
    });
    let refused_told = |routed: &Routed| -> Vec<Vec<ChannelId>> {
        routed
            .iter()
            .filter(|(e, _)| *e == human())
            .flat_map(|(_, u)| u)
            .filter_map(|u| match u {
                Update::ChannelsRefused(r) => Some(r.clone()),
                _ => None,
            })
            .collect()
    };
    let mut roster = device.roster(Some(a.clone()));
    let mut told = Vec::new();
    for now in 0..3 {
        told.extend(refused_told(&roster.turn(now).await));
    }
    assert_eq!(told, vec![vec![full.clone()]], "told once");
    let start = roster
        .start()
        .into_iter()
        .find(|(e, _)| *e == human())
        .map(|(_, s)| s.expect("started"))
        .expect("held");
    assert_eq!(start.channels.refused, vec![full.clone()]);

    // The next open joins it: the Turn off and on of the first identity.
    device.script(|s| {
        s.refuse_joins.clear();
    });
    let mut told = Vec::new();
    let mut now = 10;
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
            told.extend(refused_told(&roster.turn(now).await));
        }
    }
    assert_eq!(told.last(), Some(&Vec::new()), "held again: {told:?}");
}
