// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Plan §30's Stage 22 gate (b), clauses 5 and 6, in the shipped desktop
//! client holding two user identities against live daemons: the app's
//! first identity, A (`human`), and one added to its daemon as the add
//! form adds one, B ([`ALIAS`]). The window is driven as a screen reader
//! drives it, over AT-SPI, and what is typed is typed on the test
//! display's keyboard; the other daemon's person is scripted through the
//! human client's own facade ([`crate::world::Peer`]).
//!
//! The Remove case needs the test build's send hold
//! (`INTERWEAVE_TEST_SEND_HOLD_FILE`, app-core's `test_hooks.rs`): while
//! its file exists no pending message is attempted, so B's message is
//! still pending when B is removed. It runs the hooked client
//! ([`hooked_binary`]) and is ignored in the suite's run, which starts the
//! shipped binary.
//!
//! What this does NOT prove: a message of a removed identity that never
//! goes out for longer than [`ABSENCE`] (the case watches that long and
//! no longer), a Remove whose pending message was attempted before it
//! (told as may have reached, `RETENTION.md` §2), Android, a screen
//! reader's own reading.

use std::time::Duration;

use interweave_human_transport_client::Origin;
use interweave_human_ui_model::{UiText, fill, isolated, short_peer};

use crate::a11y::{Bus, Element, Window};
use crate::channels::{ALIAS, switch_to};
use crate::common::human;
use crate::display;
use crate::harness::{self as app, App, until_seeded};
use crate::identities_two::{
    chat_row, contact_under, count_under, plain, say, until_store, up, world_with_b,
};
use crate::moving_races::hooked_binary;
use crate::removing::{button, named, open_overflow, open_row, press, text, window_up};
use crate::world::{Peer, World, app_conn, envelope};

/// The test build's hold on every attempt of a pending message (app-core's
/// `SEND_HOLD_FILE_VARIABLE`).
const SEND_HOLD: &str = "INTERWEAVE_TEST_SEND_HOLD_FILE";

/// How long the peer is watched, after the hold is released, for a
/// message of the removed identity: the bound on what the Remove case
/// proves. A message left to be attempted is attempted at the facade's
/// next turn once the hold is gone, well inside it.
const ABSENCE: Duration = Duration::from_secs(10);

/// `world`'s app side started on `binary`'s client with `vars` in its
/// environment, both identities leased, the first seeded, the display's
/// focus given to it.
async fn up_on<'b>(
    binary: &std::path::Path,
    world: &World,
    bus: &'b Bus,
    b: &interweave_transport_api::EndpointId,
    vars: &[(&str, &str)],
) -> (App, Window<'b>) {
    let client = app::start_binary_env(binary, &world.a, &[], vars);
    let log = || format!("{}\n{}", client.log(), world.logs());
    let window = window_up(bus, &world.a, b, &client, &log).await;
    until_seeded(&world.a.binding(), &human(), &client).await;
    (client, window)
}

/// How many of the app's pending messages under `identity` hold an
/// attempt (`attempts > 0`).
fn attempted_under(world: &World, identity: &interweave_transport_api::EndpointId) -> i64 {
    app_conn(&world.a)
        .query_row(
            "SELECT COUNT(*) FROM pending_outbound \
             WHERE local_endpoint_id = ?1 AND attempts > 0",
            [identity.as_str()],
            |r| r.get(0),
        )
        .expect("a count")
}

/// Stage 22 gate (b) 5, "a pending message of a removed identity is
/// never sent", against a live counterparty. The peer writes to B, so B
/// holds a conversation with it, and B trusts the peer. With the send
/// hold's file in place, a message typed in B's conversation, B in
/// front, is committed pending under B and not attempted. Switched back
/// to A, B is removed from its page, the dialog's Remove confirmed, and
/// the window says B removed. The hold is then released: the peer, its
/// facade turning, receives nothing from B's endpoint within
/// [`ABSENCE`] -- the case proves absence for that long, nothing longer
/// -- and the store holds no pending message under B.
///
/// Mutation: B's pending rows left by Remove's delete
/// (`delete_identity_rows` skipping `pending_outbound`) -- the last
/// assertion fails. The absence wait is no single mechanism's test: the
/// rows' delete, the session's close, the endpoint's remove and the side
/// dropped at the end each stop the send, so no one production change
/// lets it out (the Remove arm told `Done` with no step taken never
/// shows `ConfirmIdentityRemoved`, which needs the held list to drop B).
/// Its control is the case with the Remove's steps cut out of it: the
/// released message then reaches the peer inside [`ABSENCE`], so the
/// wait is long enough to see this message sent.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_pending_message_of_a_removed_identity_never_reaches_a_live_peer_within_the_wait() {
    let binary = hooked_binary();
    let _focus = display::exclusive().await;
    let (world, b) = world_with_b(true).await;
    let hold = world.a.root.path().join("send-hold");
    std::fs::write(&hold, b"").expect("the hold's file");
    let bus = Bus::connect().await;
    let (mut client, window) = up_on(
        &binary,
        &world,
        &bus,
        &b,
        &[(SEND_HOLD, hold.to_str().expect("a UTF-8 path"))],
    )
    .await;
    let pid = client.child.id();
    let log = || format!("{}\n{}", client.log(), world.logs());

    let mut peer = Peer::new(&world.b);
    peer.deliver(
        &world.a_peer,
        Some(b.clone()),
        &envelope(0x51, "hello"),
        || world.logs(),
    )
    .await;
    until_store(
        "the peer's message committed under B",
        || count_under(&world.a, "unread_inbound", &b) == 1,
        &log,
    )
    .await;

    switch_to(&window, true, &log).await;
    press(
        &window,
        "B's conversation",
        chat_row(short_peer(world.b_peer.as_str())),
        &log,
    )
    .await;
    say(&window, pid, "held for the peer", ALIAS, &log).await;
    until_store(
        "B's message pending under B",
        || count_under(&world.a, "pending_outbound", &b) == 1,
        &log,
    )
    .await;
    assert_eq!(
        attempted_under(&world, &b),
        0,
        "the premise: the hold keeps it unattempted\n{}",
        log()
    );

    switch_to(&window, false, &log).await;
    open_row(&window, ALIAS, &log).await;
    open_overflow(&window, UiText::RemoveIdentity, &log).await;
    press(
        &window,
        "Remove this identity",
        named(text(UiText::RemoveIdentity)),
        &log,
    )
    .await;
    press(
        &window,
        "the dialog's Remove",
        button(text(UiText::IdentityRemoveConfirm)),
        &log,
    )
    .await;
    let removed = fill(
        text(UiText::ConfirmIdentityRemoved),
        &[("identity", &isolated(ALIAS))],
    );
    window
        .until(
            "ConfirmIdentityRemoved",
            |e: &Element| e.name == removed,
            &log,
        )
        .await;

    std::fs::remove_file(&hold).expect("the hold released");
    let from_b = |p: &Peer| {
        p.received.iter().any(|r| {
            r.origin
                == Origin::Direct {
                    peer: world.a_peer.clone(),
                    endpoint: b.clone(),
                }
        })
    };
    let until = tokio::time::Instant::now() + ABSENCE;
    while tokio::time::Instant::now() < until {
        peer.step().await;
        assert!(
            !from_b(&peer),
            "the removed identity's message reached the peer\n{}\n{}",
            peer.state(),
            log()
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        count_under(&world.a, "pending_outbound", &b),
        0,
        "no pending message under B\n{}",
        log()
    );
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}

/// Whether `name` reads `key`'s text with any value in its one
/// placeholder: every fixed piece of the template, in order.
fn reads(name: &str, key: UiText) -> bool {
    let mut rest = name;
    for piece in text(key).split(['{', '}']).step_by(2) {
        match rest.find(piece) {
            Some(at) => rest = &rest[at + piece.len()..],
            None => return false,
        }
    }
    true
}

/// Stage 22 gate (b) 6a, "a message of identity B to a route B's peer
/// does not serve is told route-unavailable": B, trusting the peer, holds
/// a contact on a route of the peer's `PeerId` whose endpoint the peer's
/// daemon does not serve. In front of B, the contact's conversation is
/// opened from Contacts and a message typed and sent in it, the Send
/// button naming B. The peer's daemon answers the attempt `no_route`,
/// and the message's row in B's conversation reads
/// `WaitingSendingRoute` -- still sending, the peer reached but unable to
/// accept it -- and not the may-have-reached form, which `no_route` is
/// not.
///
/// Mutation: `RemoteEndpointUnavailable` classified as the no-path
/// problem (transport-client's `problem.rs`) -- the row reads
/// `WaitingSendingNoPath` and the wait runs out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bs_message_to_a_route_the_peer_does_not_serve_is_told_route_unavailable() {
    let _focus = display::exclusive().await;
    let (world, b) = world_with_b(true).await;
    let unserved = interweave_test_support::endpoint_keys::endpoint_id("unserved");
    contact_under(&world.a, &b, "Cy", &world.b_peer, &unserved);
    let bus = Bus::connect().await;
    let (mut client, window) = up(&world, &bus, &b).await;
    let pid = client.child.id();
    let log = || format!("{}\n{}", client.log(), world.logs());

    switch_to(&window, true, &log).await;
    press(
        &window,
        "App options",
        button(text(UiText::AppOptions)),
        &log,
    )
    .await;
    press(
        &window,
        "Contacts",
        |e: &Element| e.name == text(UiText::ContactsTitle) && !e.actions.is_empty(),
        &log,
    )
    .await;
    press(
        &window,
        "Cy's row",
        |e: &Element| e.role == "button" && plain(&e.name) == "Cy",
        &log,
    )
    .await;
    press(
        &window,
        "the route's Open conversation",
        button(text(UiText::OpenConversation)),
        &log,
    )
    .await;
    let words = "to a route not served";
    say(&window, pid, words, ALIAS, &log).await;
    let row = window
        .until(
            "B's row told route-unavailable",
            |e: &Element| {
                e.role == "list item"
                    && e.name.contains(words)
                    && reads(&e.name, UiText::WaitingSendingRoute)
            },
            &log,
        )
        .await;
    assert!(
        !reads(&row.name, UiText::WaitingMaybeRoute),
        "no_route is no may-have-reached: {:?}",
        row.name
    );
    assert_eq!(
        count_under(&world.a, "pending_outbound", &b),
        1,
        "still pending under B"
    );
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}
