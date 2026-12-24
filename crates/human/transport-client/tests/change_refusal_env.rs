// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The identity-change refusal hook (`INTERWEAVE_TEST_REFUSE_IDENTITY_CHANGES_FILE`,
//! `src/change_refusal.rs`) against a fake daemon: while the file exists a
//! Make default, a Turn off and a Turn on (and so the Undo of each, which
//! is the opposite call) end `DefaultEnd::Refused` and reach the daemon not
//! at all; the file removed, the same calls are done.
//!
//! This binary is its own process and holds ONE test: the variable is read
//! when each change starts and set once here, before any thread starts.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Duration;

use interweave_human_transport_client::{
    DefaultChange, DefaultEnd, EnabledChange, EndpointsRead, REFUSE_IDENTITY_CHANGES_FILE_VARIABLE,
};
use interweave_local_client_api::EndpointAdminView;
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::EndpointId;

fn node(a: &EndpointId, b: &EndpointId) -> FakeNode {
    let config = || FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![
            FakeEndpoint::open(a.clone(), false),
            FakeEndpoint::open(b.clone(), false),
        ],
        default_endpoint: Some(a.clone()),
        queue_bound: 16,
    };
    FakeNetwork::pair(config(), config()).0
}

async fn list(node: &Arc<FakeNode>) -> Vec<EndpointAdminView> {
    let mut read = EndpointsRead::new(node, 0);
    for _ in 0..200 {
        if let Some(answer) = read.poll(0) {
            return answer.expect("the list answered");
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("the list never answered");
}

macro_rules! ended {
    ($change:expr) => {{
        let mut change = $change;
        let mut end = None;
        for _ in 0..200 {
            end = change.poll(0);
            if end.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        end.expect("the change ended")
    }};
}

/// Set the variable. The workspace denies `unsafe_code`; this one block is
/// the exception, as `set_var` is `unsafe` in edition 2024.
#[allow(unsafe_code)]
fn set_env(value: &std::ffi::OsStr) {
    // SAFETY: called once, first in the only test of this binary, before
    // any thread it starts and on a current-thread runtime.
    unsafe {
        std::env::set_var(REFUSE_IDENTITY_CHANGES_FILE_VARIABLE, value);
    }
}

#[tokio::test(flavor = "current_thread")]
async fn changes_are_refused_while_the_file_exists_and_reach_the_daemon_never() {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join("refuse");
    set_env(file.as_os_str());
    let (a, b) = (endpoint_id("a"), endpoint_id("b"));
    let node = Arc::new(node(&a, &b));
    let before = list(&node).await;
    assert!(
        before.iter().any(|v| v.endpoint == a && v.default),
        "{before:?}"
    );

    // File absent: the hook is off and a change is done.
    assert_eq!(
        ended!(DefaultChange::new(Arc::clone(&node), b.clone(), 0)),
        DefaultEnd::Set
    );
    assert!(
        list(&node)
            .await
            .iter()
            .any(|v| v.endpoint == b && v.default)
    );

    // File there: each kind is refused and the daemon's list is as it was.
    std::fs::write(&file, b"").expect("laid");
    let standing = list(&node).await;
    assert_eq!(
        ended!(DefaultChange::new(Arc::clone(&node), a.clone(), 0)),
        DefaultEnd::Refused,
        "an Undo of a Make default"
    );
    assert_eq!(
        ended!(EnabledChange::new(Arc::clone(&node), a.clone(), false, 0)),
        DefaultEnd::Refused,
        "Turn off"
    );
    assert_eq!(
        ended!(EnabledChange::new(Arc::clone(&node), a.clone(), true, 0)),
        DefaultEnd::Refused,
        "Turn on"
    );
    assert_eq!(list(&node).await, standing, "nothing reached the daemon");

    // File removed: the same call is done.
    std::fs::remove_file(&file).expect("removed");
    assert_eq!(
        ended!(EnabledChange::new(Arc::clone(&node), a.clone(), false, 0)),
        DefaultEnd::Set
    );
    assert!(
        list(&node)
            .await
            .iter()
            .any(|v| v.endpoint == a && !v.enabled)
    );
}
