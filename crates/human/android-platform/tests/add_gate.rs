// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The debug build's gate on the identity add (`add_hold`), through the
//! service's roster: a Create waits while the gate holds and says so,
//! and ends Created once it is off. Its own test binary: the gate is the
//! process's, and a held mode would hold the Creates of any other test
//! running beside it. What this does NOT prove: the broadcast and the
//! JNI entry that set the gate (the app's), or a phone.

#![allow(clippy::expect_used, clippy::panic)]
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use interweave_human_android_platform::add_hold::{Gate, HELD_LINE, Mode};
use interweave_human_android_platform::{ServiceHost, ServiceLaunch, ToView};
use interweave_human_app_core::{AddAct, AddTold};
use interweave_human_store::key_custody::FilesystemCustody;
use interweave_human_transport_client::AddOutcome;

mod common;

const PROFILE: &str = "human";
const WAIT: Duration = Duration::from_secs(40);

static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn said(line: &str) {
    SAID.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(line.to_owned());
}

fn times_said(line: &str) -> usize {
    SAID.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter(|l| *l == line)
        .count()
}

/// Mutations (run, each failing it): the roster's admin not wrapped in the
/// gate (`service.rs`, `HoldAdds::new`) -- the line is never said and the
/// wait times out; the gate's hold not waiting -- the Create ends while
/// held.
#[test]
fn a_create_waits_at_a_holding_gate_and_ends_created_once_it_is_off() {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("tempdir");
    let open = root.path().join("open");
    let dir: PathBuf = open.join("app");
    for (path, mode) in [(&open, 0o777), (&dir, 0o700)] {
        std::fs::create_dir(path).expect("mkdir");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("chmod");
    }
    common::provision_first_identity(&dir, PROFILE);
    let service = ServiceHost::new();
    service
        .start(ServiceLaunch {
            app_data_dir: dir,
            profile: PROFILE.to_owned(),
            identity: interweave_profile_identity::ProfileIdentity::generate(),
            store_cipher: Box::new(FilesystemCustody),
            unlock: None,
        })
        .expect("the service starts");
    let mut link = service.hub().attach(std::sync::Arc::new(|| {}));
    let mut told: Vec<AddTold> = Vec::new();
    let mut until = |what: &str, done: &dyn Fn(&[AddTold]) -> bool| {
        let deadline = Instant::now() + WAIT;
        loop {
            for message in link.take() {
                if let ToView::Add(t) = message {
                    told.push(t);
                }
            }
            if done(&told) {
                return;
            }
            assert!(Instant::now() < deadline, "{what}: {told:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    assert_eq!(service.hub().add(AddAct::Opened), Ok(()));
    until("Create offered", &|t| t.contains(&AddTold::Offered));

    Gate::global().set(Mode::Hold, said);
    assert_eq!(
        service.hub().add(AddAct::Create {
            name: "Work".to_owned(),
            surname: None,
            photo: None,
        }),
        Ok(())
    );
    let deadline = Instant::now() + WAIT;
    while times_said(HELD_LINE) == 0 {
        assert!(Instant::now() < deadline, "the add was never held");
        std::thread::sleep(Duration::from_millis(20));
    }
    // Held: no end comes while the gate holds.
    std::thread::sleep(Duration::from_millis(800));
    until("still held", &|t| {
        !t.iter().any(|t| matches!(t, AddTold::Ended { .. }))
    });
    assert_eq!(times_said(HELD_LINE), 1, "said once for the one add");

    Gate::global().set(Mode::Off, said);
    until("the Create ends Created", &|t| {
        t.iter().any(|t| {
            matches!(
                t,
                AddTold::Ended {
                    outcome: AddOutcome::Created { .. },
                    ..
                }
            )
        })
    });
    let _ = service.stop(Duration::from_secs(1));
}
