// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The test build's Leave race and send hold read from the ENVIRONMENT
//! (`INTERWEAVE_TEST_LEAVE_RACE`, `INTERWEAVE_TEST_SEND_HOLD_FILE`), as
//! design/2026-12-03-channel-join-leave.md acceptance 9d's runs set them
//! for a graphical client: tests/channels.rs lays both through the
//! facade's own setters and never reaches the environment's reading.
//!
//! This binary is its own process and holds ONE test, which sets both
//! variables before any roster exists: the race is handed out once per
//! process, so a second test here would find it taken.
//!
//! What this does NOT prove: the other two race values (channels.rs lays
//! them) or a graphical client's own runs.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use changes::{Admins, Data, Device, human, started};
use interweave_human_app_core::test_hooks::{LEAVE_RACE_VARIABLE, SEND_HOLD_FILE_VARIABLE};
use interweave_human_app_core::{Command, IdentityAct, IdentityTold, Roster};
use interweave_human_store::StoreOptions;
use interweave_human_ui_model::{ConversationKey, LeaveCounts, LeaveEnding, LeaveTold};
use interweave_transport_api::ChannelId;

type Held = Roster<Data, Admins>;

/// Both hooks, read from the environment: while the hold file exists no
/// post is attempted; the first Leave dialog's count races a post (the
/// Leave told the counts ends `MorePending`, nothing deleted); the Try
/// again's count races none; once the file is removed the posts are
/// attempted. Mutations (as run): the hold not read from the environment
/// -- a post is broadcast while the file exists; the race not read from
/// the environment -- the first count races nothing; the race read afresh
/// at every count rather than once -- a third post at the Try again.
#[tokio::test]
async fn the_race_and_the_hold_are_read_from_the_environment() {
    let dir = tempfile::tempdir().expect("a directory");
    let hold = dir.path().join("send-hold");
    std::fs::write(&hold, b"").expect("the hold");
    set_env(&hold);

    let device = Device::new(0);
    let news = ChannelId::parse("news").expect("valid");
    device
        .open(StoreOptions::default())
        .add_channel_join(&news, 1)
        .expect("a row");
    let mut roster = device.roster(None);
    started(&mut roster).await;
    roster
        .execute(
            &human(),
            Command::Send {
                key: ConversationKey::Channel(news.clone()),
                draft: "pending".to_owned(),
            },
            3,
        )
        .await
        .expect("held");

    // (a) Held: over many turns nothing is attempted.
    for now in 4..40 {
        roster.turn(now).await;
    }
    assert_eq!(broadcasts(&device, &news), 0, "none attempted while held");
    assert_eq!(pending(&device), 1);

    // (b) The first count races one post.
    let counts = count(&mut roster, &news).await;
    assert_eq!((counts.pending, counts.may_have_reached), (1, 0));
    assert_eq!(pending(&device), 2, "one more committed after the count");
    roster
        .change(
            IdentityAct::LeaveChannel {
                identity: human(),
                channel: news.clone(),
                told: LeaveTold {
                    pending: counts.pending,
                    may_have_reached: counts.may_have_reached,
                },
            },
            0,
            0,
        )
        .await;
    assert!(
        roster.take_change_told().iter().any(|t| matches!(
            t,
            IdentityTold::LeaveEnded {
                ending: LeaveEnding::MorePending,
                ..
            }
        )),
        "the Leave told the old counts is refused"
    );
    assert_eq!(pending(&device), 2, "nothing deleted");
    assert_eq!(device.joined(&human()), vec![news.clone()], "the row stays");

    // (c) The Try again's count races nothing.
    let again = count(&mut roster, &news).await;
    assert_eq!(again.pending, 2);
    assert_eq!(pending(&device), 2, "no third post");

    // Still held through the turns that follow.
    for now in 40..60 {
        roster.turn(now).await;
    }
    assert_eq!(broadcasts(&device, &news), 0, "still none attempted");

    // (d) Lifted: the posts are attempted.
    std::fs::remove_file(&hold).expect("the hold lifted");
    for now in 60..120 {
        roster.turn(now).await;
        if broadcasts(&device, &news) >= 2 {
            break;
        }
    }
    assert_eq!(broadcasts(&device, &news), 2, "both attempted once lifted");
}

/// Set both variables. The workspace denies `unsafe_code`; this one block
/// is the exception, as `set_var` is `unsafe` in edition 2024.
#[allow(unsafe_code)]
fn set_env(hold: &std::path::Path) {
    // SAFETY: this binary has exactly one test, and nothing here has
    // started a thread of its own or read the environment before this
    // call; the harness thread running the test is the only one using it.
    unsafe {
        std::env::set_var(LEAVE_RACE_VARIABLE, "post");
        std::env::set_var(SEND_HOLD_FILE_VARIABLE, hold);
    }
}

async fn count(roster: &mut Held, channel: &ChannelId) -> LeaveCounts {
    roster
        .change(
            IdentityAct::LeaveAsked {
                identity: human(),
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
        .expect("read")
}

fn pending(device: &Device) -> usize {
    device
        .open(StoreOptions::default())
        .handle_speaking_as(human())
        .pending_outbound()
        .expect("pending rows")
        .len()
}

fn broadcasts(device: &Device, channel: &ChannelId) -> usize {
    device
        .log
        .with(|s| s.broadcasts.iter().filter(|(_, c)| c == channel).count())
}
