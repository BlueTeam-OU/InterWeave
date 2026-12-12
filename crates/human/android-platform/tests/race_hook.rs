// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The debug build's races and send hold armed from adb
//! (`src/race_hook.rs`): the hold file a service start names under the
//! app's data directory, made and removed by the hook, and the lines the
//! hooks say. That a named file holds a facade side's attempts, and that
//! an armed race acts once, is app-core's (`tests/leave_race_armed.rs`,
//! `tests/move_race_armed.rs`); that a Move moment reaches the facade and
//! its line is said is this crate's unit tests'.
//!
//! This binary is its own process: the file named and the races armed are
//! the process's.
//!
//! What this does NOT prove: the APK's broadcasts and JNI entries (a
//! device run), or a hold through a start with the network (the same call
//! precedes both starts; only the start without it is run here).

#![allow(clippy::expect_used, clippy::panic)]
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::sync::Arc;
use std::time::Duration;

use interweave_human_android_platform::ServiceHost;
use interweave_human_android_platform::race_hook::{
    HOLD_FILE, arm_leave, arm_move, hold_file, hold_sends,
};
use interweave_human_store::key_custody::{FilesystemCustody, KeyCipher};

mod common;

const PROFILE: &str = "human";

/// Before any start the hook names no file and does nothing; a start
/// without network names `<app data dir>/debug-send-hold`; the hold
/// makes it, again is no error, the release removes it, and a second
/// release says there was none to lift. Mutations: the start not naming
/// the file -- the first `hold_file` after it is `None`; the hold not
/// making the file -- it does not exist; the release not removing it --
/// it still exists.
#[test]
fn a_start_names_the_hold_file_which_the_hook_makes_and_removes() {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("tempdir");
    let open = root.path().join("open");
    let dir = open.join("app");
    for (path, mode) in [(&open, 0o777), (&dir, 0o700)] {
        std::fs::create_dir(path).expect("mkdir");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("chmod");
    }
    assert_eq!(hold_file(), None, "no start yet");
    assert_eq!(
        hold_sends(true),
        "send hook: no service has started to name the hold file; nothing done"
    );

    common::provision_first_identity(&dir, PROFILE);
    let service = ServiceHost::new();
    let cipher: Arc<dyn KeyCipher + Send + Sync> = Arc::new(FilesystemCustody);
    service
        .start_without_network(&dir, PROFILE, cipher)
        .expect("started");
    let file = dir.join(HOLD_FILE);
    assert_eq!(hold_file(), Some(file.clone()), "named at the start");
    assert!(!file.exists(), "named, not made");

    assert_eq!(hold_sends(true), "send hook: pending posts are held");
    assert!(file.exists(), "made");
    assert_eq!(hold_sends(true), "send hook: pending posts are held");
    assert_eq!(
        hold_sends(false),
        "send hook: the hold is lifted; pending posts are attempted"
    );
    assert!(!file.exists(), "removed");
    assert_eq!(hold_sends(false), "send hook: no hold to lift");
    let _ = service.stop(Duration::from_secs(1));
}

/// Each race's values arm and say so, naming when a Move race acts; any
/// other value arms nothing and says that. Mutation: every Leave value
/// refused -- the first loop fails.
#[test]
fn the_race_hooks_say_what_they_armed_or_that_they_armed_nothing() {
    fn quiet(_: &str) {}
    for race in ["post", "attempt", "post-held"] {
        assert_eq!(
            arm_leave(race),
            format!("race hook: the next Leave dialog's counts race {race}")
        );
    }
    for bad in ["", "Post", "posts", "delete-chosen"] {
        assert!(
            arm_leave(bad).ends_with("; nothing armed"),
            "{bad:?}: {}",
            arm_leave(bad)
        );
    }
    assert_eq!(
        arm_move("route-to-listed", quiet),
        "race hook: the next Move dialog races route-to-listed as its picker opens"
    );
    assert_eq!(
        arm_move("delete-chosen", quiet),
        "race hook: the next Move dialog races delete-chosen as its confirmation shows"
    );
    for bad in ["", "post", "remove-routes"] {
        assert!(arm_move(bad, quiet).ends_with("; nothing armed"), "{bad:?}");
    }
}
