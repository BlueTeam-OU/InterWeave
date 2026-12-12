// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The debug build's Leave race, Move race and send hold
//! (`DebugHooks.armLeaveRace`, `armMoveRace`, `holdSends`, apps/human-android's
//! jni.rs): what app-core's test build reads on the desktop from
//! `INTERWEAVE_TEST_LEAVE_RACE`, `INTERWEAVE_TEST_MOVE_RACE` and
//! `INTERWEAVE_TEST_SEND_HOLD_FILE`, armed here from adb, since nothing
//! sets an environment variable for an app process forked from zygote
//! (design/2026-12-03-channel-join-leave.md acceptance 9d;
//! design/2026-11-04-identities.md acceptance 18).
//!
//! The hold file is [`HOLD_FILE`] under the app's data directory, named
//! to app-core at every service start before any facade side is built
//! ([`name_hold_file`]); [`hold_sends`] makes and removes it. A Move
//! race's line, which the desktop says on its standard error, is said
//! here through the log [`arm_move`] was given ([`say`]): an app's
//! standard error goes nowhere.
//!
//! DEBUG BUILDS ONLY: this module is compiled under `dev-stand-ins`, so
//! the release library carries neither the hooks nor their lines
//! (`verifyReleaseNative` looks for [`RACE_PREFIX`] and [`SEND_PREFIX`]).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use interweave_human_app_core::test_hooks::{self, LeaveRace, MoveRace};

/// What every line of the two races starts with.
pub const RACE_PREFIX: &str = "race hook: ";

/// What every line of the send hold starts with.
pub const SEND_PREFIX: &str = "send hook: ";

/// The hold file's name under the app's data directory.
pub const HOLD_FILE: &str = "debug-send-hold";

/// The hold file the last service start named, if one has.
static NAMED: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Where a Move race's line is said.
static SAY: Mutex<Option<fn(&str)>> = Mutex::new(None);

/// Name `app_data_dir`'s [`HOLD_FILE`] as the hold file of every facade
/// side built from now on in the process (app-core's
/// `test_hooks::name_send_hold_file`). Called at the service's start,
/// before its roster is built. A file left from an earlier run holds
/// that start's sides as well: the hold lasts until [`hold_sends`]
/// lifts it, across restarts.
pub fn name_hold_file(app_data_dir: &Path) {
    let file = app_data_dir.join(HOLD_FILE);
    test_hooks::name_send_hold_file(Some(file.clone()));
    *NAMED.lock().unwrap_or_else(PoisonError::into_inner) = Some(file);
}

/// The hold file a service start named; `None` before any start.
#[must_use]
pub fn hold_file() -> Option<PathBuf> {
    NAMED.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Make the hold file (`hold`) or remove it, and the line that says what
/// came of it. While it exists, no pending post of any identity is
/// attempted, neither a first attempt nor a retry; an attempt already on
/// the wire still lands.
#[must_use]
pub fn hold_sends(hold: bool) -> String {
    let Some(file) = hold_file() else {
        return format!("{SEND_PREFIX}no service has started to name the hold file; nothing done");
    };
    if hold {
        match std::fs::File::create(&file) {
            Ok(_) => format!("{SEND_PREFIX}pending posts are held"),
            Err(e) => format!(
                "{SEND_PREFIX}the hold file could not be made ({:?}); nothing held",
                e.kind()
            ),
        }
    } else {
        match std::fs::remove_file(&file) {
            Ok(()) => format!("{SEND_PREFIX}the hold is lifted; pending posts are attempted"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                format!("{SEND_PREFIX}no hold to lift")
            }
            Err(e) => format!(
                "{SEND_PREFIX}the hold file could not be removed ({:?}); the hold stays",
                e.kind()
            ),
        }
    }
}

/// Arm the race `value` names (`post`, `attempt` or `post-held`) for the
/// next Leave dialog whose counts are read, once, in place of one armed
/// before; the line that says what was armed. Any other value arms
/// nothing and says so.
#[must_use]
pub fn arm_leave(value: &str) -> String {
    match LeaveRace::parse(value) {
        Some(race) => {
            test_hooks::arm_leave_race(race);
            format!("{RACE_PREFIX}the next Leave dialog's counts race {value}")
        }
        None => format!(
            "{RACE_PREFIX}no Leave race is named {value:?} (post, attempt, post-held); nothing armed"
        ),
    }
}

/// Arm the race `value` names -- one of [`MoveRace`]'s six values -- for
/// the next moment of its kind of a Move dialog, once, in place of one
/// armed before; the line that says what was armed. What the race does
/// when it acts is said to `say`. Any other value arms nothing and says
/// so.
#[must_use]
pub fn arm_move(value: &str, say: fn(&str)) -> String {
    match MoveRace::parse(value) {
        Some(race) => {
            *SAY.lock().unwrap_or_else(PoisonError::into_inner) = Some(say);
            test_hooks::arm_move_race(race);
            let at = if race.at_picker() {
                "its picker opens"
            } else {
                "its confirmation shows"
            };
            format!("{RACE_PREFIX}the next Move dialog races {value} as {at}")
        }
        None => format!(
            "{RACE_PREFIX}no Move race is named {value:?} (delete-only-target, route-to-listed, \
             delete-chosen, remove-route, remove-other-route, move-other-route-in); nothing armed"
        ),
    }
}

/// Say what a Move race did (app-core's `FacadeSide::race_move` line),
/// prefixed, where [`arm_move`] was told to; nowhere when nothing was
/// armed here.
pub fn say(line: &str) {
    let say = *SAY.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(say) = say {
        say(&format!("{RACE_PREFIX}{line}"));
    }
}
