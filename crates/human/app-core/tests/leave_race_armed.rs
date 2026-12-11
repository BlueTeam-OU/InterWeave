// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The test build's Leave race and send hold ARMED by the process itself
//! (`test_hooks::arm_leave_race`, `test_hooks::name_send_hold_file`), as
//! the debug APK arms them from adb, where no environment variable reaches
//! an app process: each takes the place of what the environment names.
//! `tests/leave_race_env.rs` proves the environment's reading alone.
//!
//! This binary is its own process and holds ONE test: the race and the
//! file are the process's, so a second test here would share them.
//!
//! What this does NOT prove: the other two race values (channels.rs lays
//! them), or the APK's adb hooks themselves (a device run).
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod changes;
mod common;

use changes::{Admins, Data, Device, human, started};
use interweave_human_app_core::test_hooks::{
    LEAVE_RACE_VARIABLE, LeaveRace, SEND_HOLD_FILE_VARIABLE, arm_leave_race, name_send_hold_file,
};
use interweave_human_app_core::{Command, IdentityAct, IdentityTold, Roster};
use interweave_human_store::StoreOptions;
use interweave_human_ui_model::{ConversationKey, LeaveCounts, LeaveEnding, LeaveTold};
use interweave_transport_api::ChannelId;

type Held = Roster<Data, Admins>;

/// Both hooks armed over an environment that names others -- `attempt`,
/// and a hold file that does not exist: the named file holds every
/// attempt while it exists; the first Leave dialog's count races the
/// armed `post` (the Leave told the counts ends `MorePending`), not the
/// environment's `attempt`; the Try again's count races none; once the
/// file is removed the posts are attempted. Mutations (as run): the named
/// file not consulted -- a post is broadcast while it exists; the armed
/// race not laid in the slot -- the environment's `attempt` races and no
/// second post is committed; the armed race not taken once -- a third
/// post at the Try again.
#[tokio::test]
async fn an_armed_race_and_a_named_hold_take_the_environments_place() {
    let dir = tempfile::tempdir().expect("a directory");
    let hold = dir.path().join("send-hold");
    set_env(&dir.path().join("no-such-file"));
    std::fs::write(&hold, b"").expect("the hold");
    name_send_hold_file(Some(hold.clone()));
    arm_leave_race(LeaveRace::Post);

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

    // (a) Held by the named file: over many turns nothing is attempted.
    for now in 4..40 {
        roster.turn(now).await;
    }
    assert_eq!(broadcasts(&device, &news), 0, "none attempted while held");
    assert_eq!(pending(&device), 1);

    // (b) The first count races the armed post.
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

    // (c) The Try again's count races nothing.
    let again = count(&mut roster, &news).await;
    assert_eq!(again.pending, 2);
    assert_eq!(pending(&device), 2, "no third post");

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

/// Set both variables to what the armed hooks must take the place of.
/// The workspace denies `unsafe_code`; this one block is the exception,
/// as `set_var` is `unsafe` in edition 2024.
#[allow(unsafe_code)]
fn set_env(missing: &std::path::Path) {
    // SAFETY: this binary has one test, and nothing here has started a
    // thread of its own before this call: the harness thread running the
    // test is the only one that reads or writes the environment.
    unsafe {
        std::env::set_var(LEAVE_RACE_VARIABLE, "attempt");
        std::env::set_var(SEND_HOLD_FILE_VARIABLE, missing);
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
