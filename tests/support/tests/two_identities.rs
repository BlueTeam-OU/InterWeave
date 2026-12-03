// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `e2e::identities`'s own case: the shipped desktop holding two
//! identities, each reached by B on its own route, and the store read
//! back for which identity each message landed under.

#![cfg(all(unix, feature = "desktop-identities"))]
#![allow(clippy::expect_used, clippy::panic)]

use interweave_test_support::e2e::human;
use interweave_test_support::e2e::identities::{Person, TwoIdentities, envelope, until_landed};

/// B sends one message to A's first identity and one to the added one;
/// each lands under the identity it was sent to, and the two differ.
/// Mutations seen to fail it: the two deliveries' endpoints swapped (each
/// lands under the other), `landed` reading `source_endpoint_key` for the
/// local endpoint, and B trusted by the first identity rather than the
/// added one (the added one refuses B's send and `deliver` times out).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_identity_receives_on_its_own_route() {
    let world = TwoIdentities::start().await;
    assert_eq!(world.first, human(), "the first identity is human()");
    assert_ne!(world.first, world.added, "two identities");
    let mut desktop = world.desktop(&[]);
    world.until_leased(&mut desktop).await;
    let logs = || format!("desktop:\n{}\n{}", desktop.log(), world.logs());

    let mut b = Person::new(&world.b);
    b.until("B's session ready", &logs, Person::is_ready).await;
    let to_first = envelope(1, "to the first identity", &human());
    let to_added = envelope(2, "to the added identity", &human());
    b.deliver(&world.a_peer, world.first.clone(), &to_first, &logs)
        .await;
    b.deliver(&world.a_peer, world.added.clone(), &to_added, &logs)
        .await;

    let first_under = until_landed(&world.a, &to_first.app_message_id, &logs).await;
    let added_under = until_landed(&world.a, &to_added.app_message_id, &logs).await;
    assert_eq!(first_under, world.first, "message 1 under the first");
    assert_eq!(added_under, world.added, "message 2 under the added");
    assert_ne!(first_under, added_under, "under two identities");

    assert!(desktop.running(), "{}", desktop.log());
    assert!(desktop.terminate().success(), "{}", desktop.log());
}
