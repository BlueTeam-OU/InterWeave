// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `contracts/LOCAL-CLIENT.md` §7's conformance items, as checks over the
//! neutral binding traits: a platform binding passes by running every one
//! of them against a sender and a receiver it composed. The in-process
//! binding runs them in `tests/in_process.rs` (Stage 12); the IPC adapter
//! runs the same functions at Stage 13.
//!
//! Each check names the item it proves. Item 7 (data-plane callbacks cannot
//! invoke administration) is structural in the traits -- a
//! [`DataSessionPort`] has no method yielding authority -- and its runtime
//! half (the admin port's own capabilities, the notice a revocation owes
//! the holder, the overlay's rules) is checked here too, generic over
//! [`AdminBinding`] (plan §16 (2)), so every binding runs it.
//!
//! Test-only code: panics are the reports.
#![allow(clippy::expect_used, clippy::panic, clippy::missing_panics_doc)]

use std::time::Duration;

use interweave_local_client_api::{
    AddressChange, AddressRefusal, AddressSource, AddressesChange, AdminBinding, AdminCapability,
    AdminPort, BootstrapAddress, DataCapability, DataSessionBinding, DataSessionPort, LineChange,
    LocalSessionEvent, MAX_ADDRESSES_PER_ADD, MAX_OWN_ADDRESSES, OwnAddressKind, SessionEvent,
    SessionRequest, TrustAdminView, TrustChange, TrustRefusal, TrustSource, TrustedPeer,
};
use interweave_transport_api::{
    BroadcastMessageV1, ChannelId, DirectDestination, EndpointId, MediaType, MessageId, Payload,
    TransportError, TransportIdentity,
};

/// How long a check waits for something that should arrive.
pub const PATIENCE: Duration = Duration::from_secs(20);

/// A request for `endpoint` with both data capabilities.
#[must_use]
pub fn full(endpoint: Option<&EndpointId>) -> SessionRequest {
    SessionRequest::new(
        "conformance",
        endpoint.cloned(),
        [DataCapability::Commands, DataCapability::Events],
    )
    .expect("in bounds")
}

/// A text payload.
#[must_use]
pub fn text(body: &str) -> Payload {
    Payload::at_ceiling(
        Some(MediaType::parse("text/plain").expect("valid media type")),
        body.as_bytes().to_vec(),
    )
    .expect("within the ceiling")
}

/// One `events` call, with the runtime's state and the path notices set
/// aside. The state is owed at open and on every change, and a path
/// notice at every route's begin (A 2026-10-09), so any read may carry
/// either; the helpers below are about what was sent and admitted, and
/// items 10 and 12 (`the_runtimes_state_is_owed_once_at_open`,
/// `a_route_begin_is_owed_the_peers_path`) read them on their own.
async fn take_all<S: DataSessionPort>(session: &S) -> Vec<SessionEvent> {
    session
        .events(usize::MAX)
        .await
        .expect("events answer")
        .into_iter()
        .filter(|e| {
            !matches!(
                e,
                SessionEvent::Local(
                    LocalSessionEvent::ServerState { .. }
                        | LocalSessionEvent::PeerPathChanged { .. }
                )
            )
        })
        .collect()
}

/// Everything `session` receives within `patience` once something arrives,
/// polling rather than sleeping once so slow is not read as absent.
pub async fn receive<S: DataSessionPort>(session: &S, patience: Duration) -> Vec<SessionEvent> {
    let deadline = tokio::time::Instant::now() + patience;
    loop {
        let got = take_all(session).await;
        if !got.is_empty() || tokio::time::Instant::now() >= deadline {
            return got;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// How long an absence is watched for. A binding may deliver an event
/// after the call that admitted it returns -- over IPC it is pushed and
/// read asynchronously (architect-cto, relay seq 9766, G3) -- so "nothing
/// arrived" is only said after this long.
pub const SETTLE: Duration = Duration::from_millis(500);

/// Everything `session` receives over `window`, polled throughout: an
/// absence check reads `is_empty()` of this, never of one `events` call.
pub async fn arriving_within<S: DataSessionPort>(
    session: &S,
    window: Duration,
) -> Vec<SessionEvent> {
    let deadline = tokio::time::Instant::now() + window;
    let mut got = Vec::new();
    loop {
        got.extend(take_all(session).await);
        if tokio::time::Instant::now() >= deadline {
            return got;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// At least `count` events for `session`, polled for up to `patience`;
/// fewer when the patience ran out, for the caller's assertion to name.
pub async fn receive_at_least<S: DataSessionPort>(
    session: &S,
    count: usize,
    patience: Duration,
) -> Vec<SessionEvent> {
    let deadline = tokio::time::Instant::now() + patience;
    let mut got = Vec::new();
    loop {
        got.extend(take_all(session).await);
        if got.len() >= count || tokio::time::Instant::now() >= deadline {
            return got;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Whether `event` is the runtime's state.
fn is_state(event: &SessionEvent) -> bool {
    matches!(
        event,
        SessionEvent::Local(LocalSessionEvent::ServerState { .. })
    )
}

/// `LOCAL-CLIENT.md` §2 (A 2026-10-06): a session's creation context
/// carries the profile's `PeerId`, the identity a data-plane client
/// reports as its own. `local` is the profile `binding` serves; `other`,
/// the far node's, is the control that the answer is not just any peer.
pub async fn a_session_reports_its_profile_peer<B: DataSessionBinding>(
    binding: &B,
    local: &TransportIdentity,
    other: &TransportIdentity,
) {
    assert_ne!(local, other, "the control needs two peers");
    let session = binding.open(full(None)).await.expect("opens");
    assert_eq!(session.session().local_peer(), local);
}

/// Item 10, the state's half: a session is owed exactly one `ServerState`
/// at open, and no second while nothing changed -- the runtime's state is
/// a notice owed on change, not a stream (`LOCAL-CLIENT.md`, A
/// 2026-10-03). The coalescing of several changes into one pending is
/// each binding's own test, since only the binding can drive a change.
pub async fn the_runtimes_state_is_owed_once_at_open<B: DataSessionBinding>(receiver: &B) {
    let session = receiver.open(full(None)).await.expect("opens");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut states = 0;
    while states == 0 {
        assert!(tokio::time::Instant::now() < deadline, "no state at open");
        states += session
            .events(usize::MAX)
            .await
            .expect("events answer")
            .iter()
            .filter(|e| is_state(e))
            .count();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(states, 1, "one at open, never two pending");
    let mut later = Vec::new();
    let settle = tokio::time::Instant::now() + SETTLE;
    while tokio::time::Instant::now() < settle {
        later.extend(session.events(usize::MAX).await.expect("events answer"));
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        !later.iter().any(is_state),
        "no second state without a change: {later:?}"
    );
}

/// Item 9's end, first half: a session leased on `endpoint`, live --
/// `events(0)` takes nothing and answers an empty list, the control for
/// the second half -- with what was owed at open drained, so nothing
/// waits when it ends. The runner ends the session's runtime its own way
/// and calls [`an_ended_session_answers_events_with_its_end`].
pub async fn a_session_to_end<B: DataSessionBinding>(
    binding: &B,
    endpoint: &EndpointId,
) -> B::Session {
    let session = binding.open(full(Some(endpoint))).await.expect("leases");
    assert_eq!(
        session.events(0).await.map(|taken| taken.len()),
        Ok(0),
        "live: max 0 takes nothing"
    );
    tokio::time::timeout(PATIENCE, session.ready())
        .await
        .expect("the open-time state ends the wait")
        .expect("ready");
    session.events(usize::MAX).await.expect("drained");
    session
}

/// The second half (`DataSessionPort::events`): once the session has
/// ended, `ready()` resolves and `events(0)` answers the end -- an error,
/// never the empty list a live session gives -- and so does every other
/// `max`, since nothing waits. A caller asks `events(0)` whether its
/// session ended without taking anything. With events waiting at the
/// end, see [`an_ended_session_delivers_what_waited_then_its_end`].
pub async fn an_ended_session_answers_events_with_its_end<S: DataSessionPort>(session: &S) {
    let _ = tokio::time::timeout(PATIENCE, session.ready())
        .await
        .expect("ready resolves on the end");
    let zero = session.events(0).await.map(|taken| taken.len());
    assert!(zero.is_err(), "ended: max 0 answers the end: {zero:?}");
    assert_eq!(
        session.events(usize::MAX).await.map(|taken| taken.len()),
        zero,
        "every max answers the same end"
    );
}

/// Item 9's end with something waiting: a session leased on `endpoint`,
/// with what was owed at open drained, and then a direct message from
/// `sender` on `source` waiting for it -- `ready()` resolved, nothing
/// taken, `events(0)` still the live empty list (the control: a waiting
/// event is not an end). The sender's session is returned beside it, to
/// be kept open until the runner has ended the receiver's runtime.
pub async fn a_session_to_end_with_a_message_waiting<B: DataSessionBinding>(
    sender: &B,
    receiver: &B,
    receiver_peer: &TransportIdentity,
    source: &EndpointId,
    endpoint: &EndpointId,
) -> (B::Session, B::Session) {
    let from = sender.open(full(Some(source))).await.expect("leases");
    let to = a_session_to_end(receiver, endpoint).await;
    from.send_direct(
        DirectDestination {
            peer: receiver_peer.clone(),
            endpoint: Some(endpoint.clone()),
        },
        MessageId::from_bytes([10; 16]),
        text("waiting"),
    )
    .await
    .expect("accepted");
    tokio::time::timeout(PATIENCE, to.ready())
        .await
        .expect("the message ends the wait")
        .expect("ready");
    assert_eq!(
        to.events(0).await.map(|taken| taken.len()),
        Ok(0),
        "live with an event waiting: max 0 takes nothing"
    );
    (to, from)
}

/// Item 9's end, with events still waiting (`DataSessionPort::events`,
/// architect-cto's ruling 01a11be2): once the session has ended,
/// `events(0)` answers the end at once, whatever remains buffered; a
/// positive `max` first delivers what waited, then answers the same end.
/// For a binding that keeps events past its end -- IPC, where they wait
/// at the client.
pub async fn an_ended_session_delivers_what_waited_then_its_end<S: DataSessionPort>(session: &S) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let zero = loop {
        let zero = session.events(0).await.map(|taken| taken.len());
        if zero.is_err() {
            break zero;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the session never ended"
        );
        tokio::time::sleep(SETTLE / 10).await;
    };
    let waited = session
        .events(usize::MAX)
        .await
        .expect("what waited is delivered before the end");
    assert!(!waited.is_empty(), "something waited at the end");
    assert_eq!(
        session.events(usize::MAX).await.map(|taken| taken.len()),
        zero,
        "then the same end max 0 answered"
    );
}

/// Item 9: `ready()` resolves when at least one event is queued and takes
/// nothing -- `events` after it takes what was there -- and waits while
/// nothing is. The wait is checked beside its positive control on the
/// same session: the direct message that ends it.
pub async fn ready_resolves_on_what_waits_and_takes_nothing<B: DataSessionBinding>(
    sender: &B,
    receiver: &B,
    receiver_peer: &TransportIdentity,
    source: &EndpointId,
    endpoint: &EndpointId,
) {
    let from = sender.open(full(Some(source))).await.expect("leases");
    let to = receiver.open(full(Some(endpoint))).await.expect("leases");
    // The state owed at open is what waits first.
    tokio::time::timeout(PATIENCE, to.ready())
        .await
        .expect("the open-time state ends the wait")
        .expect("ready");
    let opened = to.events(usize::MAX).await.expect("events answer");
    assert!(
        opened.iter().any(is_state),
        "the state was there: {opened:?}"
    );
    assert!(
        tokio::time::timeout(SETTLE, to.ready()).await.is_err(),
        "nothing owed: ready waits"
    );
    {
        let waiting = to.ready();
        tokio::pin!(waiting);
        from.send_direct(
            DirectDestination {
                peer: receiver_peer.clone(),
                endpoint: Some(endpoint.clone()),
            },
            MessageId::from_bytes([9; 16]),
            text("wake"),
        )
        .await
        .expect("accepted");
        tokio::time::timeout(PATIENCE, &mut waiting)
            .await
            .expect("the message ends the wait")
            .expect("ready");
    }
    // Taken nothing: the message is still there, for `ready` again and
    // then for `events`, once.
    tokio::time::timeout(PATIENCE, to.ready())
        .await
        .expect("still owed")
        .expect("ready");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut got = Vec::new();
    while got.is_empty() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the message never came"
        );
        got.extend(take_all(&to).await);
    }
    assert!(
        matches!(got.as_slice(), [SessionEvent::Direct(m)] if m.message_id == MessageId::from_bytes([9; 16])),
        "{got:?}"
    );
    from.close().await.expect("closes");
    to.close().await.expect("closes");
    let mute = receiver
        .open(
            SessionRequest::new("conformance", None, [DataCapability::Commands])
                .expect("in bounds"),
        )
        .await
        .expect("opens");
    assert_eq!(
        mute.ready().await,
        Err(TransportError::CapabilityDenied),
        "no events, nothing to wait for"
    );
    mute.close().await.expect("closes");
}

/// Item 1: the source endpoint a receiver sees is the sender's LEASE, and
/// the send names only a destination -- the trait has no parameter
/// through which a caller could name a source.
pub async fn the_source_endpoint_is_the_senders_lease<B: DataSessionBinding>(
    sender: &B,
    receiver: &B,
    sender_peer: &TransportIdentity,
    receiver_peer: &TransportIdentity,
    source: &EndpointId,
    endpoint: &EndpointId,
) {
    // Two DIFFERENT endpoints, or a receive path that filled the source
    // from the destination would pass (#139 review F6).
    assert_ne!(source, endpoint, "the check needs distinct endpoints");
    let from = sender
        .open(full(Some(source)))
        .await
        .expect("the sender leases");
    let to = receiver
        .open(full(Some(endpoint)))
        .await
        .expect("the receiver leases");
    // A session on the receiving side that claimed no endpoint: it holds
    // `commands` and `events`, and no direct message is ever routed to it
    // (LOCAL-IPC.md, A 2026-09-30).
    let unleased = receiver
        .open(full(None))
        .await
        .expect("opens without a lease");
    let accepted = from
        .send_direct(
            DirectDestination {
                peer: receiver_peer.clone(),
                endpoint: Some(endpoint.clone()),
            },
            MessageId::from_bytes([1; 16]),
            text("hello"),
        )
        .await
        .expect("accepted");
    assert_eq!(
        &accepted, endpoint,
        "AcceptedV2 names the endpoint that took it"
    );
    let got = receive(&to, PATIENCE).await;
    let [SessionEvent::Direct(message)] = got.as_slice() else {
        panic!("one direct message: {got:?}");
    };
    assert_eq!(&message.source_peer, sender_peer, "Noise proved the peer");
    assert_eq!(
        &message.source_endpoint, source,
        "the source endpoint is the sender's lease"
    );
    assert_eq!(from.session().source_endpoint(), Some(source));
    assert_eq!(&message.destination_endpoint, endpoint);
    let strays = arriving_within(&unleased, SETTLE).await;
    assert!(
        !strays.iter().any(|e| matches!(e, SessionEvent::Direct(_))),
        "a session with no lease is sent no direct message: {strays:?}"
    );
    from.close().await.expect("closes");
    to.close().await.expect("closes");
    unleased.close().await.expect("closes");
}

/// Item 10's route begin (A 2026-10-09; item 12 is its relayed case,
/// proved between daemons by `tests/desktop-e2e`): a session whose route to a peer
/// BEGINS -- the sender at its send's acceptance, the receiver at its
/// take -- is owed one `PeerPathChanged` with no `previous`, `current` the
/// path the binding has to the peer (`path`), reason `route_established`;
/// a second exchange begins nothing and is owed nothing; and a session
/// that exchanged nothing is owed nothing (the control).
pub async fn a_route_begin_is_owed_the_peers_path<B: DataSessionBinding>(
    sender: &B,
    receiver: &B,
    sender_peer: &TransportIdentity,
    receiver_peer: &TransportIdentity,
    source: &EndpointId,
    endpoint: &EndpointId,
    path: interweave_transport_api::PeerPath,
) {
    let from = sender.open(full(Some(source))).await.expect("leases");
    let to = receiver.open(full(Some(endpoint))).await.expect("leases");
    let bystander = receiver.open(full(None)).await.expect("opens");
    let send = |n: u8| {
        from.send_direct(
            DirectDestination {
                peer: receiver_peer.clone(),
                endpoint: Some(endpoint.clone()),
            },
            MessageId::from_bytes([n; 16]),
            text("a route"),
        )
    };
    let paths = |events: Vec<SessionEvent>| -> Vec<(TransportIdentity, Option<_>, _, String)> {
        events
            .into_iter()
            .filter_map(|e| match e {
                SessionEvent::Local(LocalSessionEvent::PeerPathChanged {
                    peer,
                    previous,
                    current,
                    reason_class,
                    ..
                }) => Some((peer, previous, current, reason_class)),
                _ => None,
            })
            .collect()
    };
    let begun = |peer: &TransportIdentity| {
        vec![(
            peer.clone(),
            None,
            path,
            interweave_local_client_api::ROUTE_ESTABLISHED.to_owned(),
        )]
    };

    // Raw reads throughout: `take_all` sets path notices aside, so a
    // check built on it would pass whatever was owed.
    let raw_within = async |session: &B::Session, window: Duration| {
        let deadline = tokio::time::Instant::now() + window;
        let mut got = Vec::new();
        while tokio::time::Instant::now() < deadline {
            got.extend(session.events(usize::MAX).await.expect("events"));
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        got
    };
    // The receiver's notice comes in the call that takes the message,
    // after it: read until the message, then a settle for anything owed
    // late.
    let raw_until_direct = async |session: &B::Session| {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        let mut got = Vec::new();
        while !got.iter().any(|e| matches!(e, SessionEvent::Direct(_))) {
            assert!(
                tokio::time::Instant::now() < deadline,
                "the message never arrived"
            );
            got.extend(session.events(usize::MAX).await.expect("events"));
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        got.extend(raw_within(session, SETTLE).await);
        got
    };

    send(1).await.expect("accepted");
    assert_eq!(
        paths(raw_until_direct(&to).await),
        begun(sender_peer),
        "the receiver's route began at the take"
    );
    assert_eq!(
        paths(raw_within(&from, SETTLE).await),
        begun(receiver_peer),
        "the sender's route began at the acceptance"
    );

    send(2).await.expect("accepted");
    assert!(
        paths(raw_until_direct(&to).await).is_empty()
            && paths(raw_within(&from, SETTLE).await).is_empty(),
        "a route that already holds begins nothing"
    );
    assert!(
        paths(raw_within(&bystander, SETTLE).await).is_empty(),
        "no exchange, no route, nothing owed"
    );
    from.close().await.expect("closes");
    to.close().await.expect("closes");
    bystander.close().await.expect("closes");
}

/// Items 2 and 5: one live owner per endpoint, and closing a session
/// releases its lease at once -- the next claim succeeds, with a fresh
/// epoch.
pub async fn a_lease_is_exclusive_and_released_on_close<B: DataSessionBinding>(
    binding: &B,
    endpoint: &EndpointId,
) {
    let first = binding.open(full(Some(endpoint))).await.expect("leases");
    let first_epoch = first
        .session()
        .endpoint_lease()
        .expect("direct-capable")
        .epoch
        .clone();
    assert!(
        matches!(
            binding.open(full(Some(endpoint))).await,
            Err(TransportError::EndpointInUse)
        ),
        "a second owner is refused"
    );
    first.close().await.expect("closes");
    let second = binding
        .open(full(Some(endpoint)))
        .await
        .expect("the lease was released on close");
    assert_ne!(
        second.session().endpoint_lease().expect("leased").epoch,
        first_epoch,
        "every grant has a fresh epoch"
    );
    second.close().await.expect("closes");
}

/// A session's close hands over what was admitted (`LOCAL-CLIENT.md`,
/// A 2026-11-28): a message the receiving endpoint answered `AcceptedV2`
/// for and the receiver never took is in what its `close` returns; after
/// the close the endpoint answers the sender the coarse `no_route` of an
/// unleased endpoint (`RemoteEndpointUnavailable`), and a later lease of
/// the same endpoint reads neither -- while a message sent to it then, the
/// control, is read. As the gap was found, the close dropped the queue,
/// and the accepted message reached no one.
pub async fn a_close_hands_over_what_was_admitted_and_after_it_no_route<B: DataSessionBinding>(
    sender: &B,
    receiver: &B,
    receiver_peer: &TransportIdentity,
    endpoint: &EndpointId,
) {
    let from = sender.open(full(Some(endpoint))).await.expect("leases");
    let to = receiver.open(full(Some(endpoint))).await.expect("leases");
    let destination = DirectDestination {
        peer: receiver_peer.clone(),
        endpoint: Some(endpoint.clone()),
    };
    let direct_ids = |events: &[SessionEvent]| -> Vec<MessageId> {
        events
            .iter()
            .filter_map(|event| match event {
                SessionEvent::Direct(message) => Some(message.message_id),
                _ => None,
            })
            .collect()
    };
    let before = MessageId::from_bytes([0x41; 16]);
    from.send_direct(destination.clone(), before, text("before the close"))
        .await
        .expect("accepted: the receiver's queue took it");
    let remainder = to.close().await.expect("closes");
    assert_eq!(
        direct_ids(&remainder),
        [before],
        "what was admitted and never taken is handed to the closer"
    );
    let after = MessageId::from_bytes([0x42; 16]);
    assert_eq!(
        from.send_direct(destination.clone(), after, text("after the close"))
            .await,
        Err(TransportError::RemoteEndpointUnavailable),
        "after the close the endpoint is unleased: no_route"
    );
    let later = receiver
        .open(full(Some(endpoint)))
        .await
        .expect("the close released the lease");
    let control = MessageId::from_bytes([0x43; 16]);
    from.send_direct(destination, control, text("to the later lease"))
        .await
        .expect("the later lease's queue takes it");
    let mut got = receive(&later, PATIENCE).await;
    got.extend(arriving_within(&later, SETTLE).await);
    assert_eq!(
        direct_ids(&got),
        [control],
        "the later lease reads what was sent to it, and neither the remainder nor the refused one"
    );
    from.close().await.expect("closes");
    later.close().await.expect("closes");
}

/// Item 5 when a session ends without `close`: dropping it is its
/// teardown for an in-process binding, and the lease comes back without
/// an administrator (#139 review F3).
pub async fn a_dropped_session_releases_its_lease<B: DataSessionBinding>(
    binding: &B,
    endpoint: &EndpointId,
) {
    let held = binding.open(full(Some(endpoint))).await.expect("leases");
    drop(held);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        match binding.open(full(Some(endpoint))).await {
            Ok(next) => {
                next.close().await.expect("closes");
                return;
            }
            Err(TransportError::EndpointInUse) => {
                assert!(
                    tokio::time::Instant::now() < deadline,
                    "a dropped session kept its lease"
                );
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            Err(e) => panic!("unexpected refusal: {e:?}"),
        }
    }
}

/// The socket's share of a pushed binding's pipeline, in frames: the
/// kernel's send buffer is bounded in bytes, not events, so its worth is
/// the buffer over the frame size. Measured 2026-09-30 on a Linux host
/// with `net.core.wmem_default` 212992: an `AF_UNIX` socket pair holds 278
/// writes of 60-120 bytes and 167 of 300-600 (the server writes one frame
/// per write). A host with a send buffer several times larger may need a
/// larger allowance, and says so by failing this item at the cap -- loud,
/// never a false pass. An allowance, not a contract figure (`LOCAL-IPC.md`
/// §Push events and overload, A 2026-09-30).
pub const SOCKET_FRAME_ALLOWANCE: usize = 1024;

/// Items 3 and 6: acceptance follows admission, and what the receiver
/// has not drained is bounded -- past it the sender is told `Overloaded`,
/// and every message accepted before that is delivered, in order, with
/// nothing waiting in a hidden mailbox.
///
/// How many are accepted before the first `Overloaded` is the binding's
/// pipeline: the session queue in process; over IPC the queue,
/// the server's event lane, the socket and the client's buffer, since the
/// server pumps the queue onward (`LOCAL-IPC.md` §Push events and
/// overload, A 2026-09-30). So the check fills until refused, capped at
/// four times the bound plus [`SOCKET_FRAME_ALLOWANCE`] -- a cap reached is
/// a failure, not a pass -- and holds the receiver to exactly what was
/// accepted. Over IPC a fill runs to a few hundred sends, each a real
/// round trip: that is what this item costs, and why the fixture's bound
/// is the smallest it allows.
pub async fn the_queue_is_bounded_and_acceptance_follows_admission<B: DataSessionBinding>(
    sender: &B,
    receiver: &B,
    receiver_peer: &TransportIdentity,
    endpoint: &EndpointId,
) {
    let from = sender.open(full(Some(endpoint))).await.expect("leases");
    let to = receiver.open(full(Some(endpoint))).await.expect("leases");
    let bound = to.session().event_queue();
    let cap = bound * 4 + SOCKET_FRAME_ALLOWANCE;
    let destination = DirectDestination {
        peer: receiver_peer.clone(),
        endpoint: Some(endpoint.clone()),
    };
    let mut accepted = Vec::new();
    loop {
        assert!(
            accepted.len() < cap,
            "{cap} accepted with nothing drained: acceptance is not bounded"
        );
        let n = u16::try_from(accepted.len()).expect("under the cap");
        let mut id = [0_u8; 16];
        id[..2].copy_from_slice(&n.to_be_bytes());
        match from
            .send_direct(destination.clone(), MessageId::from_bytes(id), text("fill"))
            .await
        {
            Ok(_) => accepted.push(MessageId::from_bytes(id)),
            Err(TransportError::Overloaded) => break,
            Err(other) => panic!("accepted or Overloaded, got {other:?}"),
        }
    }
    assert!(
        accepted.len() >= bound,
        "the queue took at least its bound before refusing: {} of {bound}",
        accepted.len()
    );
    let mut got = receive_at_least(&to, accepted.len(), PATIENCE).await;
    got.extend(arriving_within(&to, SETTLE).await);
    let delivered: Vec<MessageId> = got
        .iter()
        .map(|event| match event {
            SessionEvent::Direct(message) => message.message_id,
            other => panic!("a direct message: {other:?}"),
        })
        .collect();
    assert_eq!(
        delivered, accepted,
        "exactly the accepted ones are delivered, in order"
    );
    from.close().await.expect("closes");
    to.close().await.expect("closes");
}

/// A bounded take: `events(max)` takes at most `max`, in the port's
/// order -- the direct messages before the broadcasts -- and what it
/// leaves stays queued for the next call, in order, so a caller that asks
/// for what it has room for loses nothing (relay seq 9709). The queue of
/// three spans two groups, so the take is bounded ACROSS them.
pub async fn a_bounded_take_leaves_the_rest_queued_in_order<B: DataSessionBinding>(
    sender: &B,
    receiver: &B,
    receiver_peer: &TransportIdentity,
    endpoint: &EndpointId,
    channel: &ChannelId,
) {
    let from = sender.open(full(Some(endpoint))).await.expect("leases");
    from.join(channel.clone()).await.expect("joins");
    // A second joined session on the receiving node shows when a
    // broadcast has reached it, without taking from the session under
    // test.
    let witness = receiver.open(full(None)).await.expect("opens");
    witness.join(channel.clone()).await.expect("joins");
    let publish = |id: u8| {
        from.broadcast(
            channel.clone(),
            BroadcastMessageV1 {
                message_id: MessageId::from_bytes([id; 16]),
                sent_at_ms: 1_786_600_000_000,
                payload: text("to the channel"),
            },
        )
    };
    // The mesh forms on its own schedule: publish until one arrives.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut id = 0x80_u8;
    while receive(&witness, Duration::from_millis(500))
        .await
        .is_empty()
    {
        assert!(tokio::time::Instant::now() < deadline, "no mesh formed");
        id += 1;
        publish(id).await.expect("accepted locally");
    }

    let to = receiver.open(full(Some(endpoint))).await.expect("leases");
    to.join(channel.clone()).await.expect("joins");
    let destination = DirectDestination {
        peer: receiver_peer.clone(),
        endpoint: Some(endpoint.clone()),
    };
    let direct = [
        MessageId::from_bytes([1; 16]),
        MessageId::from_bytes([2; 16]),
    ];
    for message in &direct {
        // Accepted means admitted to the receiver's queue.
        from.send_direct(destination.clone(), *message, text("queued"))
            .await
            .expect("accepted");
    }
    let marked = MessageId::from_bytes([0x7f; 16]);
    publish(0x7f).await.expect("accepted locally");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let seen = receive(&witness, Duration::from_millis(500)).await;
        if seen.iter().any(|event| {
            matches!(event, SessionEvent::Broadcast(message) if message.message_id == marked)
        }) {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the marked broadcast never arrived"
        );
    }

    // The runtime's state, owed at open and on any change, and the
    // path notice a route's begin owes (A 2026-10-09) are notices the
    // take may hold too: taken and counted under `max` like any event,
    // then set aside, since this item is about the messages.
    let id_of = |event: &SessionEvent| match event {
        SessionEvent::Direct(message) => Some(message.message_id),
        SessionEvent::Broadcast(message) => Some(message.message_id),
        SessionEvent::Local(
            LocalSessionEvent::ServerState { .. } | LocalSessionEvent::PeerPathChanged { .. },
        ) => None,
        other @ SessionEvent::Local(_) => panic!("a message: {other:?}"),
    };
    assert!(
        to.events(0).await.expect("answers").is_empty(),
        "max 0 takes nothing"
    );
    // One taken: a binding that delivers asynchronously may have nothing
    // yet, so the take is repeated until it yields -- and it may never
    // yield more than one.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let first: Vec<MessageId> = loop {
        let got = to.events(1).await.expect("answers");
        assert!(got.len() <= 1, "events(1) took {}", got.len());
        let got: Vec<MessageId> = got.iter().filter_map(id_of).collect();
        if !got.is_empty() {
            break got;
        }
        assert!(tokio::time::Instant::now() < deadline, "nothing arrived");
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert_eq!(first, direct[..1], "one taken: the oldest direct message");
    // The rest, until the marked broadcast is among it.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut rest: Vec<MessageId> = Vec::new();
    while !rest.contains(&marked) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the rest never came: {rest:?}"
        );
        rest.extend(
            to.events(usize::MAX)
                .await
                .expect("answers")
                .iter()
                .filter_map(id_of),
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        rest.first(),
        Some(&direct[1]),
        "the other direct message was left queued, ahead of the broadcasts: {rest:?}"
    );
    assert!(
        rest.contains(&marked),
        "the broadcast was left queued: {rest:?}"
    );
    from.close().await.expect("closes");
    witness.close().await.expect("closes");
    to.close().await.expect("closes");
}

/// Item 4: the local refusals are the contract's exact errors.
pub async fn local_refusals_map_exactly<B: DataSessionBinding>(
    binding: &B,
    peer: &TransportIdentity,
    unknown: &EndpointId,
) {
    assert!(
        matches!(
            binding.open(full(Some(unknown))).await,
            Err(TransportError::EndpointUnknown)
        ),
        "an unconfigured endpoint"
    );
    let unleased = binding
        .open(full(None))
        .await
        .expect("opens without a lease");
    assert_eq!(
        unleased
            .send_direct(
                DirectDestination {
                    peer: peer.clone(),
                    endpoint: None,
                },
                MessageId::from_bytes([2; 16]),
                text("x"),
            )
            .await,
        Err(TransportError::EndpointNotRegistered),
        "a session with no lease cannot send as nobody"
    );
    unleased.close().await.expect("closes");
    let mute = binding
        .open(SessionRequest::new("conformance", None, []).expect("in bounds"))
        .await
        .expect("opens");
    assert_eq!(
        mute.join(ChannelId::parse("general").expect("valid")).await,
        Err(TransportError::CapabilityDenied),
        "no commands, no join"
    );
    assert_eq!(
        mute.events(usize::MAX).await,
        Err(TransportError::CapabilityDenied),
        "no events, no events"
    );
    mute.close().await.expect("closes");
}

/// Item 8: no binding adds durable delivery. A message sent while no
/// session holds the endpoint is refused, not kept, and a later owner
/// receives nothing from before its lease.
pub async fn nothing_is_kept_for_an_unleased_endpoint<B: DataSessionBinding>(
    sender: &B,
    receiver: &B,
    receiver_peer: &TransportIdentity,
    endpoint: &EndpointId,
) {
    let from = sender.open(full(Some(endpoint))).await.expect("leases");
    let destination = DirectDestination {
        peer: receiver_peer.clone(),
        endpoint: Some(endpoint.clone()),
    };
    assert!(
        from.send_direct(
            destination.clone(),
            MessageId::from_bytes([3; 16]),
            text("nobody")
        )
        .await
        .is_err(),
        "no owner: refused, not held"
    );
    let later = receiver.open(full(Some(endpoint))).await.expect("leases");
    assert!(
        receive(&later, Duration::from_millis(500)).await.is_empty(),
        "nothing replayed to the next owner"
    );
    from.close().await.expect("closes");
    later.close().await.expect("closes");
}

/// The broadcast half of the session contract: delivery goes to the
/// sessions that JOINED, and a session's close leaves its joins.
pub async fn broadcast_reaches_joined_sessions_only<B: DataSessionBinding>(
    publisher: &B,
    receiver: &B,
    publisher_peer: &TransportIdentity,
    channel: &ChannelId,
) {
    let from = publisher.open(full(None)).await.expect("opens");
    from.join(channel.clone()).await.expect("joins");
    let joined = receiver.open(full(None)).await.expect("opens");
    joined.join(channel.clone()).await.expect("joins");
    let bystander = receiver.open(full(None)).await.expect("opens");

    // The mesh forms on its own schedule: publish until one arrives.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut got = Vec::new();
    let mut id = 0_u8;
    while got.is_empty() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "no broadcast arrived"
        );
        id = id.wrapping_add(1);
        from.broadcast(
            channel.clone(),
            BroadcastMessageV1 {
                message_id: MessageId::from_bytes([id; 16]),
                sent_at_ms: 1_786_600_000_000,
                payload: text("to the channel"),
            },
        )
        .await
        .expect("accepted locally");
        got = receive(&joined, Duration::from_millis(500)).await;
    }
    let SessionEvent::Broadcast(message) = &got[0] else {
        panic!("a broadcast: {got:?}");
    };
    assert_eq!(
        &message.source_peer, publisher_peer,
        "the signature proved it"
    );
    assert_eq!(&message.channel, channel);
    assert!(
        arriving_within(&bystander, SETTLE).await.is_empty(),
        "a session that did not join receives nothing"
    );
    from.close().await.expect("closes");
    joined.close().await.expect("closes");
    bystander.close().await.expect("closes");
}

/// A broadcast whose id is `n`, distinct for every `n`: dedup must not
/// swallow a publish the check counts on.
fn numbered(n: u32) -> BroadcastMessageV1 {
    let mut id = [0_u8; 16];
    id[12..].copy_from_slice(&n.to_be_bytes());
    BroadcastMessageV1 {
        message_id: MessageId::from_bytes(id),
        sent_at_ms: 1_786_600_000_000,
        payload: text("counted"),
    }
}

/// Whether a binding can show [`session_losses_rise_and_never_fall`]'s
/// overflow phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overflow {
    /// The session queue fills when its session does not drain.
    Shown,
    /// Whether the session queue fills is timing the case cannot hold, so
    /// the phase is asserted neither way: over IPC.
    NotAsserted,
}

/// Read `session`'s losses until `reached` holds or the patience runs
/// out, each read no lower than the one before: a count never falls.
/// Each read drains the session first: over IPC a response queued
/// behind undrained events waits for them (`interweave-ipc-client`), and
/// a drain lowers no count.
async fn losses_until<S: DataSessionPort>(
    session: &S,
    floor: interweave_local_client_api::SessionLosses,
    reached: impl Fn(&interweave_local_client_api::SessionLosses) -> bool,
    what: &str,
) -> interweave_local_client_api::SessionLosses {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut last = floor;
    loop {
        take_all(session).await;
        let now = session.losses().await.expect("losses are read");
        assert!(
            now.queue_overflow >= last.queue_overflow
                && now.ingress_refused >= last.ingress_refused,
            "a count fell: {last:?} then {now:?}"
        );
        last = now;
        if reached(&now) {
            return now;
        }
        assert!(tokio::time::Instant::now() < deadline, "{what}: {now:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// `session.losses` (IPC 2.11) answers alike at every binding: a session
/// that does not drain counts the copies its queue dropped, a flood past
/// the publisher's ingress rate counts as refused for the session that
/// held the channel, neither count ever falls -- a leave and a rejoin
/// included -- and a session that joined nothing counts nothing (the
/// control). Without `commands` the read is refused.
///
/// `queue_bound` is the receiver's broadcast queue bound. The overflow
/// phase publishes `queue_bound + 3` within the ingress burst (32 at the
/// runtime's per-peer default), so it overflows without being refused,
/// and reads only once they have had time to arrive, since a read
/// drains; the flood then publishes 64 at once, past what the bucket
/// holds.
///
/// `overflow` says whether the binding can show the overflow phase at
/// all. Over IPC it cannot -- whether the session queue fills there is
/// timing the case cannot hold, for the reason `LOCAL-CLIENT.md` section
/// 7 item 15 gives -- so the phase is asserted neither way there. That
/// binding forwards the runtime's count (`tests/ipc-v2`'s wire test holds
/// it to its schema), and the overflow itself is shown by the other three.
/// Each phase asserts a rise, never an exact number: the mesh may lose a
/// copy before admission, uncounted. What a republish does to each count
/// is the runtime's `a_republished_*` tests in `broadcast_inbound`.
pub async fn session_losses_rise_and_never_fall<B: DataSessionBinding>(
    publisher: &B,
    receiver: &B,
    channel: &ChannelId,
    queue_bound: usize,
    overflow: Overflow,
) {
    let from = publisher.open(full(None)).await.expect("opens");
    from.join(channel.clone()).await.expect("joins");
    let joined = receiver.open(full(None)).await.expect("opens");
    joined.join(channel.clone()).await.expect("joins");
    let bystander = receiver.open(full(None)).await.expect("opens");
    let events_only = receiver
        .open(
            SessionRequest::new("conformance", None, [DataCapability::Events]).expect("in bounds"),
        )
        .await
        .expect("opens");
    assert_eq!(
        events_only.losses().await,
        Err(TransportError::CapabilityDenied),
        "the read is a command"
    );

    // The mesh forms on its own schedule: publish until one arrives,
    // then take everything so the queue starts empty.
    let mut n = 0_u32;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        assert!(
            tokio::time::Instant::now() < deadline,
            "no broadcast arrived"
        );
        n += 1;
        from.broadcast(channel.clone(), numbered(n))
            .await
            .expect("accepted locally");
        if !receive(&joined, Duration::from_millis(500))
            .await
            .is_empty()
        {
            break;
        }
    }
    while !receive(&joined, SETTLE).await.is_empty() {}
    let start = joined.losses().await.expect("losses are read");

    // Undrained past the bound: the oldest go, and are counted. No read
    // until they have had time to arrive, since a read drains.
    let past_the_bound = u32::try_from(queue_bound + 3).expect("a small bound");
    for _ in 0..past_the_bound {
        n += 1;
        from.broadcast(channel.clone(), numbered(n))
            .await
            .expect("accepted locally");
    }
    tokio::time::sleep(4 * SETTLE).await;
    let overflowed = match overflow {
        Overflow::Shown => {
            losses_until(
                &joined,
                start,
                |now| now.queue_overflow > start.queue_overflow,
                "an undrained queue past its bound counts no overflow",
            )
            .await
        }
        Overflow::NotAsserted => {
            losses_until(&joined, start, |_| true, "the losses are read").await
        }
    };

    // A flood past the ingress burst: refused at the gate, counted for
    // the session that holds the channel.
    for _ in 0..64 {
        n += 1;
        from.broadcast(channel.clone(), numbered(n))
            .await
            .expect("accepted locally");
    }
    let refused = losses_until(
        &joined,
        overflowed,
        |now| now.ingress_refused > overflowed.ingress_refused,
        "a flood past the ingress rate counts no refusal",
    )
    .await;

    // Leaving and joining again keeps the counts: they are the session's.
    joined.leave(channel.clone()).await.expect("leaves");
    let left = joined.losses().await.expect("losses are read");
    assert!(
        left.queue_overflow >= refused.queue_overflow
            && left.ingress_refused >= refused.ingress_refused,
        "a leave lowered a count: {refused:?} then {left:?}"
    );
    joined.join(channel.clone()).await.expect("joins again");
    let rejoined = joined.losses().await.expect("losses are read");
    assert!(
        rejoined.queue_overflow >= left.queue_overflow
            && rejoined.ingress_refused >= left.ingress_refused,
        "a rejoin lowered a count: {left:?} then {rejoined:?}"
    );

    assert_eq!(
        bystander.losses().await.expect("losses are read"),
        interweave_local_client_api::SessionLosses::default(),
        "a session that joined nothing lost nothing"
    );
    from.close().await.expect("closes");
    joined.close().await.expect("closes");
    bystander.close().await.expect("closes");
    events_only.close().await.expect("closes");
}

/// An admin port opened with exactly `capabilities`.
async fn port<B: AdminBinding>(binding: &B, capabilities: &[AdminCapability]) -> B::Admin {
    binding
        .admin(capabilities.iter().copied().collect())
        .await
        .expect("a port")
}

/// Whether `events` carries the revocation of `epoch` on `endpoint`.
fn revoked(
    events: &[SessionEvent],
    endpoint: &EndpointId,
    epoch: &interweave_local_client_api::Generation,
) -> bool {
    events.contains(&SessionEvent::Local(
        LocalSessionEvent::EndpointLeaseChanged {
            endpoint: endpoint.clone(),
            revoked_epoch: epoch.clone(),
        },
    ))
}

/// Item 7's runtime half: the admin port is its own authority object --
/// built from the binding, holding no lease, refused without
/// `admin.endpoints` -- and a revocation it makes reaches the holder as
/// `EndpointLeaseChanged` naming the epoch that ended, after which the
/// holder cannot send on it.
pub async fn administration_is_a_separate_authority<B: DataSessionBinding + AdminBinding>(
    binding: &B,
    endpoint: &EndpointId,
    remote: &TransportIdentity,
) {
    let holder = binding.open(full(Some(endpoint))).await.expect("leases");
    let epoch = holder
        .session()
        .endpoint_lease()
        .expect("leased")
        .epoch
        .clone();

    let powerless = port(binding, &[AdminCapability::Shutdown]).await;
    assert_eq!(
        powerless.revoke_endpoint(endpoint.clone()).await,
        Err(TransportError::CapabilityDenied),
        "no admin.endpoints, no revocation"
    );
    let admin = port(binding, &[AdminCapability::Endpoints]).await;
    assert!(
        admin.port().endpoint_lease().is_none(),
        "an admin port holds no lease"
    );
    assert_ne!(
        admin.port().port_id(),
        holder.session().session_id(),
        "its own identity, not a session's"
    );
    admin
        .revoke_endpoint(endpoint.clone())
        .await
        .expect("revoked");

    let got = receive(&holder, Duration::from_secs(2)).await;
    assert!(
        revoked(&got, endpoint, &epoch),
        "the holder is told which epoch ended: {got:?}"
    );
    assert!(
        holder
            .send_direct(
                DirectDestination {
                    peer: remote.clone(),
                    endpoint: None,
                },
                MessageId::from_bytes([9; 16]),
                text("after revocation"),
            )
            .await
            .is_err(),
        "a revoked lease sends nothing"
    );
    holder.close().await.expect("closes");
}

/// `admin.peers.list` (`CONNECTIVITY.md` §19, A 2026-10-06): a port
/// without `admin.status` is refused; with it, the connected `remote` has
/// a row that reads connected with the `connected` outcome, no row is the
/// local peer, and no peer has two rows. Waited for, since a binding's
/// pair may still be connecting when the case starts.
pub async fn peer_rows_answer_under_admin_status<B: AdminBinding>(
    binding: &B,
    local: &TransportIdentity,
    remote: &TransportIdentity,
) {
    use interweave_local_client_api::PeerOutcome;
    let powerless = port(binding, &[AdminCapability::Endpoints]).await;
    assert_eq!(
        powerless.peers().await,
        Err(TransportError::CapabilityDenied)
    );
    let admin = port(binding, &[AdminCapability::Status]).await;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(20);
    let rows = loop {
        let rows = admin.peers().await.expect("the rows");
        if rows.iter().any(|r| &r.peer == remote && r.connected) {
            break rows;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "remote never read connected: {rows:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    };
    let row = rows
        .iter()
        .find(|r| &r.peer == remote)
        .expect("remote's row");
    assert_eq!(row.last_outcome, Some(PeerOutcome::Connected), "{row:?}");
    assert!(!rows.iter().any(|r| &r.peer == local), "{rows:?}");
    let mut peers: Vec<&TransportIdentity> = rows.iter().map(|r| &r.peer).collect();
    peers.sort();
    peers.dedup();
    assert_eq!(peers.len(), rows.len(), "one row per peer: {rows:?}");
}

/// The first half of item 11's restart check (ADR-0028 A 2026-10-07):
/// `remote`, configured and persisted, is listed -- the control that the
/// second half's absence is the revocation's -- and is revoked. The
/// runner restarts the runtime over the same state and calls
/// [`the_revocation_outlived_the_restart`].
pub async fn a_revocation_is_made_before_a_restart<B: AdminBinding>(
    binding: &B,
    remote: &TransportIdentity,
) {
    let admin = port(binding, &[AdminCapability::Trust]).await;
    let view = admin.trust().await.expect("the policy");
    assert!(
        view.allowed.contains(&TrustedPeer {
            peer: remote.clone(),
            persisted: true,
            source: TrustSource::Configured,
        }),
        "listed before the revocation: {view:?}"
    );
    assert_eq!(
        admin.set_trust(remote.clone(), false).await,
        Ok(TrustChange::Set),
        "revoked"
    );
}

/// The second half: after the runtime restarted, `remote` is still
/// revoked, and every row the policy lists persists.
pub async fn the_revocation_outlived_the_restart<B: AdminBinding>(
    binding: &B,
    remote: &TransportIdentity,
) {
    let admin = port(binding, &[AdminCapability::Trust]).await;
    let view = admin.trust().await.expect("the policy");
    assert!(
        !view.peers().any(|p| p == remote),
        "revoked across the restart: {view:?}"
    );
    assert!(
        view.allowed.iter().all(|row| row.persisted),
        "every row persists: {view:?}"
    );
}

/// `admin.trust` (ADR-0032, LOCAL-IPC.md; LOCAL-CLIENT.md §7 item 11): a
/// port without the capability is refused both methods; the policy reads
/// back the local peer, never among the allowed, and the connected
/// `remote` among them; allowing the local peer is refused; allowing a
/// listed peer and revoking an unlisted one succeed and change nothing
/// read back; revoking `remote` reaches EVERY open session holding
/// `events` (two here) as `PeerDisconnected` with the `policy` reason, and
/// the policy no longer lists it.
pub async fn trust_administration_revokes_as_policy<B: DataSessionBinding + AdminBinding>(
    binding: &B,
    local: &TransportIdentity,
    remote: &TransportIdentity,
) {
    let powerless = port(binding, &[AdminCapability::Endpoints]).await;
    assert_eq!(
        powerless.trust().await,
        Err(TransportError::CapabilityDenied)
    );
    assert_eq!(
        powerless.set_trust(remote.clone(), false).await,
        Err(TransportError::CapabilityDenied),
        "no admin.trust, no revocation"
    );
    let admin = port(binding, &[AdminCapability::Trust]).await;
    let view = admin.trust().await.expect("the policy");
    assert_eq!(view.local_peer.as_ref(), Some(local));
    assert!(view.peers().any(|p| p == remote), "{view:?}");
    // Every production binding persists, and `remote` is the configured
    // peer (ADR-0028 A 2026-10-07).
    assert!(
        view.allowed.contains(&TrustedPeer {
            peer: remote.clone(),
            persisted: true,
            source: TrustSource::Configured,
        }),
        "{view:?}"
    );
    assert!(
        !view.peers().any(|p| p == local),
        "the local peer is never among the allowed: {view:?}"
    );
    assert_eq!(
        admin.set_trust(local.clone(), true).await,
        Err(TransportError::InvalidArgument),
        "the local peer is not a remote to trust"
    );
    assert_eq!(
        admin.set_trust(remote.clone(), true).await,
        Ok(TrustChange::Set),
        "a listed peer is a no-op"
    );
    let before = sorted(admin.trust().await.expect("the policy"));
    assert_eq!(before, sorted(view.clone()), "allowing a listed peer");
    let unlisted = TransportIdentity::parse(UNLISTED_PEER).expect("a peer id");
    assert!(
        unlisted != *local && unlisted != *remote && !view.peers().any(|p| p == &unlisted),
        "the unlisted peer is listed by nobody: {view:?}"
    );
    assert_eq!(
        admin.set_trust(unlisted, false).await,
        Ok(TrustChange::Set),
        "revoking an unlisted peer is a no-op"
    );
    assert_eq!(
        sorted(admin.trust().await.expect("the policy")),
        before,
        "revoking an unlisted peer"
    );

    // Allowing an unlisted peer lists it as administered, persisted
    // (ADR-0028 A 2026-10-07), and revoking it takes it off again.
    let unlisted = TransportIdentity::parse(UNLISTED_PEER).expect("a peer id");
    assert_eq!(
        admin.set_trust(unlisted.clone(), true).await,
        Ok(TrustChange::Set),
        "an unlisted peer is allowed"
    );
    let view = admin.trust().await.expect("the policy");
    assert!(
        view.allowed.contains(&TrustedPeer {
            peer: unlisted.clone(),
            persisted: true,
            source: TrustSource::Administered,
        }),
        "{view:?}"
    );
    assert_eq!(
        admin.set_trust(unlisted, false).await,
        Ok(TrustChange::Set),
        "and revoked"
    );
    assert_eq!(
        sorted(admin.trust().await.expect("the policy")),
        before,
        "allowed and revoked again"
    );

    // Two sessions holding `events`: the revocation reaches EVERY open
    // session, not the first or the newest.
    let watchers = [
        binding.open(full(None)).await.expect("opens"),
        binding.open(full(None)).await.expect("opens"),
    ];
    assert_eq!(
        admin.set_trust(remote.clone(), false).await,
        Ok(TrustChange::Set),
        "revoked"
    );
    let told = SessionEvent::Local(LocalSessionEvent::PeerDisconnected {
        peer: remote.clone(),
        reason_class: "policy".into(),
    });
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut heard = [false; 2];
    while heard.contains(&false) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "no policy disconnect within {PATIENCE:?}, heard by {heard:?}"
        );
        for (watcher, heard) in watchers.iter().zip(heard.iter_mut()) {
            *heard |= take_all(watcher).await.contains(&told);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let view = admin.trust().await.expect("the policy");
    assert!(!view.peers().any(|p| p == remote), "{view:?}");
    for watcher in watchers {
        watcher.close().await.expect("closes");
    }
}

/// The endpoint dimension of `admin.trust` (LOCAL-IPC.md; ADR-0067
/// decision 6), at A's `endpoint` beside its `other`: before a seed each
/// direction is `inherited`, the operator's list; the seed makes it
/// `own`, holding `remote` with every row administered and persisted,
/// and a second seed is `present`; an endpoint write takes `remote` out
/// of BOTH members and changes neither the operator's list nor `other`'s
/// set, and closes nothing, since those still hold the peer; the
/// endpoint's route is refused both ways -- A's send from it
/// `UnauthorizedPeer`, B's direct to it `RemoteEndpointUnavailable` (the
/// wire's `no_route`) -- while B's direct to `other` is delivered (the
/// control); allowing `remote` again restores the route. An id no entry
/// holds is `EndpointUnknown`. The fake answers what every real binding
/// answers here, which is what keeps it honest.
pub async fn endpoint_trust_is_the_endpoints_own<B: DataSessionBinding + AdminBinding>(
    a: &B,
    b: &B,
    remote: &TransportIdentity,
    local: &TransportIdentity,
    endpoint: &EndpointId,
    other: &EndpointId,
) {
    use interweave_local_client_api::{EndpointSetKind, TrustDirection, TrustSeed};
    assert_ne!(endpoint, other, "the check needs distinct endpoints");
    let admin = port(a, &[AdminCapability::Trust]).await;
    let operators = sorted(admin.trust().await.expect("the operator's list"));
    let holds = |view: &interweave_local_client_api::EndpointTrustView| {
        view.allowed.iter().any(|row| &row.peer == remote)
    };
    for direction in TrustDirection::ALL {
        let view = admin
            .endpoint_trust(endpoint.clone(), direction)
            .await
            .expect("read");
        assert_eq!(view.set, EndpointSetKind::Inherited, "{direction:?}");
        assert!(holds(&view), "inherited: {view:?}");
    }
    assert_eq!(
        admin.seed_endpoint_trust(endpoint.clone()).await,
        Ok(TrustSeed::Seeded)
    );
    assert_eq!(
        admin.seed_endpoint_trust(endpoint.clone()).await,
        Ok(TrustSeed::Present),
        "a second seed writes nothing"
    );
    for direction in TrustDirection::ALL {
        let view = admin
            .endpoint_trust(endpoint.clone(), direction)
            .await
            .expect("read");
        assert_eq!(view.set, EndpointSetKind::Own, "{direction:?}");
        assert!(
            view.allowed.contains(&TrustedPeer {
                peer: remote.clone(),
                persisted: true,
                source: TrustSource::Administered,
            }),
            "seeded: {view:?}"
        );
    }
    let at_endpoint = a.open(full(Some(endpoint))).await.expect("leases");
    let at_other = a.open(full(Some(other))).await.expect("leases");
    let from_b = b.open(full(Some(other))).await.expect("leases");
    // What the opens owed is set aside: only what follows counts.
    let _ = (take_all(&at_endpoint).await, take_all(&at_other).await);
    assert_eq!(
        admin
            .set_endpoint_trust(endpoint.clone(), remote.clone(), false)
            .await,
        Ok(TrustChange::Set),
        "revoked for the endpoint"
    );
    for direction in TrustDirection::ALL {
        let view = admin
            .endpoint_trust(endpoint.clone(), direction)
            .await
            .expect("read");
        assert_eq!(view.set, EndpointSetKind::Own);
        assert!(!holds(&view), "both members: {direction:?} {view:?}");
        let view = admin
            .endpoint_trust(other.clone(), direction)
            .await
            .expect("read");
        assert!(holds(&view), "the other endpoint keeps it: {view:?}");
    }
    assert_eq!(
        sorted(admin.trust().await.expect("the operator's list")),
        operators,
        "the operator's list is not the endpoint's"
    );
    assert_eq!(
        send_to(&at_endpoint, remote, other, 1).await,
        Err(TransportError::UnauthorizedPeer),
        "the endpoint's outbound set lacks the peer"
    );
    assert_eq!(
        send_to(&at_other, remote, other, 5).await.as_ref(),
        Ok(other),
        "the control: the other endpoint's outbound set still holds the peer"
    );
    // Drained before send 4: the remote's queue bound is small in process.
    let _ = take_all(&from_b).await;
    assert_eq!(
        send_to(&from_b, local, endpoint, 2).await,
        Err(TransportError::RemoteEndpointUnavailable),
        "the endpoint's inbound set lacks the sender"
    );
    assert_eq!(
        send_to(&from_b, local, other, 3).await.as_ref(),
        Ok(other),
        "the other endpoint still receives the peer"
    );
    let told = arriving_within(&at_endpoint, SETTLE).await;
    assert!(
        !told.iter().any(|e| matches!(
            e,
            SessionEvent::Local(LocalSessionEvent::PeerDisconnected { .. })
        )),
        "another set holds the peer, so nothing closes: {told:?}"
    );
    assert_eq!(
        admin
            .set_endpoint_trust(endpoint.clone(), remote.clone(), true)
            .await,
        Ok(TrustChange::Set),
        "allowed again"
    );
    assert_eq!(
        send_to(&at_endpoint, remote, other, 4).await.as_ref(),
        Ok(other),
        "the route again"
    );
    // The directory lists what the querier may send to: an advertised,
    // leased endpoint whose own inbound set lacks the querier is left out.
    // (`other` is the runners' advertised endpoint; `endpoint` is not.)
    // Asked once, after the revoke: a requester caches an answer, so a
    // before-and-after pair would read the first from its cache.
    let querier = b
        .open(
            SessionRequest::new("conformance", None, [DataCapability::EndpointsQuery])
                .expect("in bounds"),
        )
        .await
        .expect("opens");
    let listed = || async {
        querier
            .query_endpoints(local.clone())
            .await
            .expect("a trusted peer answers")
            .endpoints
    };
    assert_eq!(
        admin
            .set_endpoint_trust(other.clone(), remote.clone(), false)
            .await,
        Ok(TrustChange::Set),
        "the querier leaves the other endpoint's sets"
    );
    assert!(
        !listed().await.contains(other),
        "the endpoint's inbound set lacks the querier"
    );
    assert_eq!(
        admin
            .set_endpoint_trust(other.clone(), remote.clone(), true)
            .await,
        Ok(TrustChange::Set)
    );
    querier.close().await.expect("closes");
    let ghost = EndpointId::from_ed25519_public(&[7; 32]);
    assert_eq!(
        admin
            .endpoint_trust(ghost.clone(), TrustDirection::Inbound)
            .await
            .map(|_| ()),
        Err(TransportError::EndpointUnknown)
    );
    assert_eq!(
        admin.seed_endpoint_trust(ghost).await,
        Err(TransportError::EndpointUnknown)
    );
    for session in [at_endpoint, at_other] {
        session.close().await.expect("closes");
    }
    from_b.close().await.expect("closes");
}

/// The endpoint form's two sides on the local peer, at one binding: an
/// allow of it is refused `InvalidArgument` and writes nothing -- the
/// endpoint still inherits and the operator's list is as it was -- while
/// a revoke of it is answered `Set` as any revoke is, the first write
/// making the endpoint's set its own with no row for the local peer in
/// either member (the operator form's two sides, LOCAL-IPC.md).
pub async fn endpoint_trust_on_the_local_peer_refuses_an_allow_not_a_revoke<
    B: DataSessionBinding + AdminBinding,
>(
    a: &B,
    local: &TransportIdentity,
    endpoint: &EndpointId,
) {
    use interweave_local_client_api::{EndpointSetKind, TrustDirection};
    let admin = port(a, &[AdminCapability::Trust]).await;
    let operators = sorted(admin.trust().await.expect("the operator's list"));
    for direction in TrustDirection::ALL {
        let view = admin
            .endpoint_trust(endpoint.clone(), direction)
            .await
            .expect("read");
        assert_eq!(view.set, EndpointSetKind::Inherited, "{direction:?}");
    }
    assert_eq!(
        admin
            .set_endpoint_trust(endpoint.clone(), local.clone(), true)
            .await,
        Err(TransportError::InvalidArgument),
        "an allow of the local peer is refused"
    );
    for direction in TrustDirection::ALL {
        let view = admin
            .endpoint_trust(endpoint.clone(), direction)
            .await
            .expect("read");
        assert_eq!(
            view.set,
            EndpointSetKind::Inherited,
            "the refused allow wrote nothing: {direction:?}"
        );
    }
    assert_eq!(
        sorted(admin.trust().await.expect("the operator's list")),
        operators,
        "the refused allow changed the operator's list"
    );
    assert_eq!(
        admin
            .set_endpoint_trust(endpoint.clone(), local.clone(), false)
            .await,
        Ok(TrustChange::Set),
        "a revoke of the local peer is answered as any revoke"
    );
    for direction in TrustDirection::ALL {
        let view = admin
            .endpoint_trust(endpoint.clone(), direction)
            .await
            .expect("read");
        assert_eq!(view.set, EndpointSetKind::Own, "{direction:?}");
        assert!(
            !view.allowed.iter().any(|row| &row.peer == local),
            "no row for the local peer: {view:?}"
        );
    }
}

/// One direct message from `session` to `peer`'s `endpoint`, its answer.
async fn send_to<S: DataSessionPort>(
    session: &S,
    peer: &TransportIdentity,
    endpoint: &EndpointId,
    n: u8,
) -> Result<EndpointId, TransportError> {
    session
        .send_direct(
            DirectDestination {
                peer: peer.clone(),
                endpoint: Some(endpoint.clone()),
            },
            MessageId::from_bytes([n; 16]),
            text("trust"),
        )
        .await
}

/// A well-formed peer id no runner lists: the subject of "revoking an
/// unlisted peer changes nothing". The check asserts it is neither side
/// of the pair before relying on it.
const UNLISTED_PEER: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";

/// A second peer no profile here lists, beside [`UNLISTED_PEER`].
const ANOTHER_UNLISTED_PEER: &str = "QmYyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";

/// Admin writes across ports (LOCAL-IPC.md §Cancellation mapping and
/// request concurrency; architect-cto's decision of 2026-10-23): ports A
/// then B opened -- over IPC, two connections -- a write on B, then the
/// same key's write on A, is refused `superseded` and changes nothing, for
/// a trust set by peer and for the address writes by address, the
/// all-or-none add naming the line; the controls are A's write to another
/// key and B's own later write, both applied. And the stated limit,
/// pinned so a change is noticed: a READ on B orders nothing, so A's write
/// to the key B read applies after it.
///
/// What no binding here shows: a write still queued after its connection
/// closed (the composition's `write_order` tests) and the audit line (the
/// composition's `superseded` tests). (Major 2's connections below 2.10
/// were answered `Internal`; major 3 has none.)
pub async fn a_later_ports_write_supersedes_an_older_ports<B: AdminBinding>(binding: &B) {
    let a = port(binding, &[AdminCapability::Trust, AdminCapability::Peers]).await;
    let b = port(binding, &[AdminCapability::Trust, AdminCapability::Peers]).await;
    let peer = TransportIdentity::parse(UNLISTED_PEER).expect("a peer id");
    let other = TransportIdentity::parse(ANOTHER_UNLISTED_PEER).expect("a peer id");
    let lists = |view: TrustAdminView, peer: &TransportIdentity| view.peers().any(|p| p == peer);

    // The limit: B reads, and A's set after the read applies.
    assert!(!lists(b.trust().await.expect("the policy"), &peer));
    assert_eq!(a.set_trust(peer.clone(), true).await, Ok(TrustChange::Set));
    assert!(
        lists(b.trust().await.expect("the policy"), &peer),
        "A's set took effect"
    );

    assert_eq!(b.set_trust(peer.clone(), false).await, Ok(TrustChange::Set));
    assert_eq!(
        a.set_trust(peer.clone(), true).await,
        Ok(TrustChange::Refused(TrustRefusal::Superseded)),
        "B's revocation stands"
    );
    assert!(!lists(b.trust().await.expect("the policy"), &peer));
    assert_eq!(
        a.set_trust(other.clone(), false).await,
        Ok(TrustChange::Set),
        "another peer"
    );
    assert_eq!(
        b.set_trust(peer.clone(), false).await,
        Ok(TrustChange::Set),
        "B again"
    );

    let at = |n: u8| format!("/ip4/10.255.254.{n}/tcp/4001/p2p/{}", other.as_str());
    let refused = |change: Result<AddressChange, TransportError>| match change {
        Ok(AddressChange::Refused { reason, .. }) => reason,
        other => panic!("a refusal is an answer: {other:?}"),
    };
    assert_eq!(
        b.add_bootstrap_address(at(1)).await,
        Ok(AddressChange::Added)
    );
    assert_eq!(
        refused(a.remove_bootstrap_address(at(1)).await),
        AddressRefusal::Superseded
    );
    match a.add_bootstrap_addresses(vec![at(2), at(1)]).await {
        Ok(AddressesChange::Refused { reason, line, .. }) => {
            assert_eq!((reason, line), (AddressRefusal::Superseded, Some(1)));
        }
        other => panic!("a refusal is an answer: {other:?}"),
    }
    let held =
        |rows: Vec<BootstrapAddress>, address: &str| rows.iter().any(|r| r.address == address);
    let rows = b.bootstrap_addresses().await.expect("the list");
    assert!(held(rows.clone(), &at(1)), "B's add stands");
    assert!(!held(rows, &at(2)), "all or none: nothing of A's list");
    assert_eq!(
        a.add_bootstrap_address(at(2)).await,
        Ok(AddressChange::Added),
        "another address"
    );
    assert_eq!(
        b.remove_bootstrap_address(at(1)).await,
        Ok(AddressChange::Removed)
    );
    assert_eq!(
        b.remove_bootstrap_address(at(2)).await,
        Ok(AddressChange::Removed)
    );
}

/// The lines outside `peers-address-params`' length bound, which no entry
/// of the grammar is: the empty one, and one a character past 1024 that
/// reads as an address up to its last component. Over IPC the schema
/// would make either a params error; every binding answers it as the
/// method does.
fn outside_the_bound(peer: &TransportIdentity) -> [String; 2] {
    let address = format!("/ip4/10.0.0.1/tcp/4001/p2p/{}", peer.as_str());
    let long = format!("{address}{}", "a".repeat(1025 - address.chars().count()));
    assert_eq!(long.chars().count(), 1025);
    [String::new(), long]
}

/// Bootstrap-address administration (ADR-0062, LOCAL-IPC.md minor 2.7;
/// LOCAL-CLIENT.md §7 item 13), the same at every binding: without
/// `admin.peers` the add, the removal and the list are each
/// `CapabilityDenied`, whatever the address; a string that is no address, a well-formed address
/// outside the grammar, one naming this node's own `PeerId`, one with a
/// loopback component, and one outside the
/// schema's length bound (empty, or of 1025 characters) are each refused
/// BY NAME, an answer and never an
/// error, with nothing written; a new address is `added`, listed as
/// `added` after every `authored` entry, and a second add of it is
/// `unchanged`; the add grants no trust; its removal is `removed` and the
/// next list is the first again; a removal of an address the overlay
/// does not hold -- one outside the length bound among them -- is
/// `unchanged`, and of `authored` -- the entry this
/// binding's profile authors -- `refused: authored`.
///
/// What no binding here can show: a port that predates the capability
/// answers `ProtocolUnsupported` (the trait's default; every IPC 3.0
/// daemon has the methods), and the special-use
/// classes past loopback (the composition's and the daemon's own tests).
pub async fn bootstrap_addresses_answer_alike_at_every_binding<B: AdminBinding>(
    binding: &B,
    authored: &str,
) {
    let unlisted = TransportIdentity::parse(UNLISTED_PEER).expect("a peer id");
    let fresh = format!("/ip4/10.255.255.1/tcp/4001/p2p/{}", unlisted.as_str());

    let powerless = port(binding, &[AdminCapability::Status]).await;
    assert_eq!(
        powerless.add_bootstrap_address(fresh.clone()).await,
        Err(TransportError::CapabilityDenied)
    );
    assert_eq!(
        powerless.remove_bootstrap_address(fresh.clone()).await,
        Err(TransportError::CapabilityDenied)
    );
    assert_eq!(
        powerless.bootstrap_addresses().await,
        Err(TransportError::CapabilityDenied)
    );
    // Whatever the address: one a binding could answer without the
    // daemon is refused for the capability first, as the server judges it.
    for line in outside_the_bound(&unlisted) {
        assert_eq!(
            powerless.add_bootstrap_address(line.clone()).await,
            Err(TransportError::CapabilityDenied)
        );
        assert_eq!(
            powerless.remove_bootstrap_address(line).await,
            Err(TransportError::CapabilityDenied)
        );
    }

    let admin = port(binding, &[AdminCapability::Peers, AdminCapability::Trust]).await;
    let first = admin.bootstrap_addresses().await.expect("the list");
    assert_eq!(
        first.first(),
        Some(&BootstrapAddress {
            address: authored.to_owned(),
            source: AddressSource::Authored,
            dialled: true,
        }),
        "the authored entry is listed first: {first:?}"
    );
    let trust = sorted(admin.trust().await.expect("the policy"));

    let refusal = |change: Result<AddressChange, TransportError>| match change {
        Ok(AddressChange::Refused { reason, .. }) => Some(reason),
        other => panic!("a refusal is an answer: {other:?}"),
    };
    assert_eq!(
        refusal(
            admin
                .add_bootstrap_address("not an address".to_owned())
                .await
        ),
        Some(AddressRefusal::Grammar)
    );
    // Well-formed as a multiaddress, outside the grammar: the peer half
    // is no identity.
    assert_eq!(
        refusal(
            admin
                .add_bootstrap_address("/ip4/10.0.0.1/tcp/4001/p2p/not-an-identity".to_owned())
                .await
        ),
        Some(AddressRefusal::Grammar)
    );
    let own = admin.own_addresses().await.expect("the show side").peer;
    assert_eq!(
        refusal(
            admin
                .add_bootstrap_address(format!("/ip4/10.0.0.1/tcp/4001/p2p/{}", own.as_str()))
                .await
        ),
        Some(AddressRefusal::OwnPeer)
    );
    assert_eq!(
        refusal(
            admin
                .add_bootstrap_address(format!("/ip4/127.0.0.1/tcp/4001/p2p/{}", unlisted.as_str()))
                .await
        ),
        Some(AddressRefusal::SpecialUse)
    );
    for line in outside_the_bound(&unlisted) {
        assert_eq!(
            refusal(admin.add_bootstrap_address(line.clone()).await),
            Some(AddressRefusal::Grammar),
            "{} characters",
            line.chars().count()
        );
        assert_eq!(
            admin.remove_bootstrap_address(line).await,
            Ok(AddressChange::Unchanged)
        );
    }
    assert_eq!(
        admin.bootstrap_addresses().await.expect("the list"),
        first,
        "a refusal writes nothing"
    );

    assert_eq!(
        admin.add_bootstrap_address(fresh.clone()).await,
        Ok(AddressChange::Added)
    );
    let listed = admin.bootstrap_addresses().await.expect("the list");
    let mut expected = first.clone();
    expected.push(BootstrapAddress {
        address: fresh.clone(),
        source: AddressSource::Added,
        dialled: true,
    });
    assert_eq!(listed, expected, "added after every authored entry");
    assert_eq!(
        admin.add_bootstrap_address(fresh.clone()).await,
        Ok(AddressChange::Unchanged)
    );
    assert_eq!(
        sorted(admin.trust().await.expect("the policy")),
        trust,
        "an address grants no trust"
    );

    assert_eq!(
        admin.remove_bootstrap_address(fresh.clone()).await,
        Ok(AddressChange::Removed)
    );
    assert_eq!(admin.bootstrap_addresses().await.expect("the list"), first);
    assert_eq!(
        admin.remove_bootstrap_address(fresh).await,
        Ok(AddressChange::Unchanged)
    );
    assert_eq!(
        refusal(admin.remove_bootstrap_address(authored.to_owned()).await),
        Some(AddressRefusal::Authored)
    );
    assert_eq!(admin.bootstrap_addresses().await.expect("the list"), first);
}

/// The all-or-none add (ADR-0062 decision 4, LOCAL-IPC.md minor 2.9),
/// the same at every binding: without `admin.peers` it is
/// `CapabilityDenied` whatever the list holds; a list of no line or of 17 is `InvalidArgument`; a
/// list with one line outside the grammar, or one in a special-use class,
/// is refused BY NAME naming that line -- an answer, never an error --
/// with nothing written, not even its good lines; a line outside the
/// schema's length bound is outside the grammar, so the line named is the
/// FIRST outside the grammar, before any special-use line; a line naming
/// this node's own `PeerId` is refused `own_peer`, after every line's
/// grammar and before any special-use line, alone in its list too; a list of good lines is
/// taken whole, one row per line in the order given, a line already
/// present (`authored` among them) or repeated being `unchanged`; the
/// single add then sees the list's lines; the add grants no trust.
///
/// What no binding here can show: a port that predates the method
/// answers `ProtocolUnsupported` (the trait's default; every IPC 3.0
/// daemon has the method), the bound and an
/// `enabled: false` provider (the composition's own tests).
pub async fn a_list_is_added_all_or_none_at_every_binding<B: AdminBinding>(
    binding: &B,
    authored: &str,
) {
    let unlisted = TransportIdentity::parse(UNLISTED_PEER).expect("a peer id");
    let fresh = |n: u8| format!("/ip4/10.255.255.{n}/tcp/4001/p2p/{}", unlisted.as_str());
    let loopback = format!("/ip4/127.0.0.1/tcp/4001/p2p/{}", unlisted.as_str());

    let powerless = port(binding, &[AdminCapability::Status]).await;
    // Whatever the list, a count or a line the binding could judge
    // without the daemon included: the capability is judged first.
    let [_, long] = outside_the_bound(&unlisted);
    for list in [
        vec![fresh(1)],
        Vec::new(),
        vec![fresh(1); MAX_ADDRESSES_PER_ADD + 1],
        vec![long],
    ] {
        assert_eq!(
            powerless.add_bootstrap_addresses(list.clone()).await,
            Err(TransportError::CapabilityDenied),
            "{} lines",
            list.len()
        );
    }
    let admin = port(binding, &[AdminCapability::Peers, AdminCapability::Trust]).await;
    let first = admin.bootstrap_addresses().await.expect("the list");
    let trust = sorted(admin.trust().await.expect("the policy"));
    for bad in [Vec::new(), vec![fresh(1); MAX_ADDRESSES_PER_ADD + 1]] {
        assert_eq!(
            admin.add_bootstrap_addresses(bad.clone()).await,
            Err(TransportError::InvalidArgument),
            "{} lines",
            bad.len()
        );
    }

    let refusal = |change: Result<AddressesChange, TransportError>| match change {
        Ok(AddressesChange::Refused { reason, line, .. }) => (reason, line),
        other => panic!("a refusal is an answer: {other:?}"),
    };
    assert_eq!(
        refusal(
            admin
                .add_bootstrap_addresses(vec![fresh(1), "not an address".to_owned()])
                .await
        ),
        (AddressRefusal::Grammar, Some(1))
    );
    assert_eq!(
        refusal(
            admin
                .add_bootstrap_addresses(vec![fresh(1), fresh(2), loopback.clone()])
                .await
        ),
        (AddressRefusal::SpecialUse, Some(2))
    );
    let own = admin.own_addresses().await.expect("the show side").peer;
    let own = format!("/ip4/10.0.0.1/tcp/4001/p2p/{}", own.as_str());
    for (list, refused) in [
        (vec![own.clone()], (AddressRefusal::OwnPeer, Some(0))),
        (
            vec![fresh(1), own.clone()],
            (AddressRefusal::OwnPeer, Some(1)),
        ),
        // Every line's grammar first, then this node's own, then the
        // special-use floor.
        (
            vec![own.clone(), "not an address".to_owned()],
            (AddressRefusal::Grammar, Some(1)),
        ),
        (
            vec![loopback.clone(), own.clone()],
            (AddressRefusal::OwnPeer, Some(1)),
        ),
    ] {
        assert_eq!(
            refusal(admin.add_bootstrap_addresses(list.clone()).await),
            refused,
            "{list:?}"
        );
    }
    for line in outside_the_bound(&unlisted) {
        let n = line.chars().count();
        for (list, named) in [
            (vec![fresh(1), line.clone()], 1),
            // The grammar of every line before any special-use floor: the
            // control that the bound is answered where the grammar is.
            (vec![loopback.clone(), line.clone()], 1),
            // The first line outside the grammar, not the bound's.
            (vec!["not an address".to_owned(), line.clone()], 0),
            (vec![line.clone(), "not an address".to_owned()], 0),
        ] {
            assert_eq!(
                refusal(admin.add_bootstrap_addresses(list).await),
                (AddressRefusal::Grammar, Some(named)),
                "{n} characters"
            );
        }
    }
    assert_eq!(
        admin.bootstrap_addresses().await.expect("the list"),
        first,
        "a refused list writes none of its lines"
    );

    assert_eq!(
        admin
            .add_bootstrap_addresses(vec![authored.to_owned(), fresh(1), fresh(1), fresh(2)])
            .await,
        Ok(AddressesChange::Added(vec![
            LineChange::Unchanged,
            LineChange::Added,
            LineChange::Unchanged,
            LineChange::Added,
        ]))
    );
    let mut expected = first.clone();
    for n in [1, 2] {
        expected.push(BootstrapAddress {
            address: fresh(n),
            source: AddressSource::Added,
            dialled: true,
        });
    }
    assert_eq!(
        admin.bootstrap_addresses().await.expect("the list"),
        expected,
        "taken whole, in the order given"
    );
    assert_eq!(
        admin.add_bootstrap_address(fresh(2)).await,
        Ok(AddressChange::Unchanged),
        "the single add sees the list's lines"
    );
    assert_eq!(
        sorted(admin.trust().await.expect("the policy")),
        trust,
        "an address grants no trust"
    );
    for n in [1, 2] {
        assert_eq!(
            admin.remove_bootstrap_address(fresh(n)).await,
            Ok(AddressChange::Removed)
        );
    }
    assert_eq!(admin.bootstrap_addresses().await.expect("the list"), first);
}

/// The show side (ADR-0062 decision 4, LOCAL-IPC.md minor 2.8;
/// LOCAL-CLIENT.md §7 item 14's cross-check), the same at every binding: without `admin.peers` it is `CapabilityDenied`; with
/// it, `shower`'s own `PeerId` and at most 64 rows, each ending in that
/// `PeerId` -- and what it shows is what an add takes: its first row, added
/// on `adder`, is `added`, and removed again. Item 14's control, a
/// loopback-only node answering no listen row, is the composition's
/// `a_loopback_only_node_shows_no_listen_row`, as item 14 places it: each
/// runner's subject here is one node of a pair connected over a private
/// interface, and the fake answers a fixed private listener.
pub async fn own_addresses_are_what_an_add_takes<B: AdminBinding>(
    shower: &B,
    shower_peer: &TransportIdentity,
    adder: &B,
) {
    assert_eq!(
        port(shower, &[AdminCapability::Status])
            .await
            .own_addresses()
            .await,
        Err(TransportError::CapabilityDenied)
    );
    let own = port(shower, &[AdminCapability::Peers])
        .await
        .own_addresses()
        .await
        .expect("the list");
    assert_eq!(&own.peer, shower_peer);
    assert!(own.addresses.len() <= MAX_OWN_ADDRESSES);
    assert!(!own.truncated, "{own:?}");
    let suffix = format!("/p2p/{}", shower_peer.as_str());
    for row in &own.addresses {
        assert!(row.address.ends_with(&suffix), "{row:?}");
    }
    let first = own
        .addresses
        .first()
        .expect("a node on a LAN shows a listener");
    assert_eq!(
        first.kind,
        OwnAddressKind::Listen,
        "nothing confirmed: {own:?}"
    );
    let adding = port(adder, &[AdminCapability::Peers]).await;
    assert_eq!(
        adding.add_bootstrap_address(first.address.clone()).await,
        Ok(AddressChange::Added),
        "a shown line is one an add takes"
    );
    assert_eq!(
        adding.remove_bootstrap_address(first.address.clone()).await,
        Ok(AddressChange::Removed)
    );
}

/// A trust view with its allowlist sorted, so two reads compare as sets:
/// "changes nothing" is about the policy, not the order a binding lists it.
fn sorted(mut view: TrustAdminView) -> TrustAdminView {
    view.allowed.sort();
    view
}

/// Disabling an endpoint revokes its live lease at once -- the holder
/// told, the epoch returned -- and NEVER rebinds it: while disabled a
/// claim is `EndpointDisabled`, and enabling it again leaves it unleased
/// until a client claims it (`LOCAL-IPC.md`: "never auto-rebinds").
pub async fn disabling_revokes_and_never_rebinds<B: DataSessionBinding + AdminBinding>(
    binding: &B,
    endpoint: &EndpointId,
) {
    let holder = binding.open(full(Some(endpoint))).await.expect("leases");
    let epoch = holder
        .session()
        .endpoint_lease()
        .expect("leased")
        .epoch
        .clone();
    let admin = port(binding, &[AdminCapability::Endpoints]).await;

    assert_eq!(
        admin.set_endpoint_enabled(endpoint.clone(), false).await,
        Ok(Some(epoch.clone())),
        "disabling returns the epoch it revoked"
    );
    let got = receive(&holder, Duration::from_secs(2)).await;
    assert!(
        revoked(&got, endpoint, &epoch),
        "the holder is told: {got:?}"
    );
    assert!(
        matches!(
            binding.open(full(Some(endpoint))).await,
            Err(TransportError::EndpointDisabled)
        ),
        "a disabled endpoint is claimed by nobody"
    );
    let row = |views: Vec<interweave_local_client_api::EndpointAdminView>| {
        views
            .into_iter()
            .find(|v| &v.endpoint == endpoint)
            .expect("the endpoint is listed")
    };
    let disabled = row(admin.leases().await.expect("listed"));
    assert!(
        !disabled.enabled && disabled.lease.is_none(),
        "{disabled:?}"
    );

    assert_eq!(
        admin.set_endpoint_enabled(endpoint.clone(), true).await,
        Ok(None),
        "enabling revokes nothing"
    );
    let enabled = row(admin.leases().await.expect("listed"));
    assert!(
        enabled.enabled && enabled.lease.is_none(),
        "enabled again and still unleased -- nothing rebound it: {enabled:?}"
    );
    assert!(
        arriving_within(&holder, SETTLE).await.is_empty(),
        "enabling owes the old holder nothing: its lease stays ended"
    );
    let next = binding
        .open(full(Some(endpoint)))
        .await
        .expect("a client's own claim succeeds");
    assert_ne!(
        next.session().endpoint_lease().expect("leased").epoch,
        epoch,
        "with a fresh epoch"
    );
    next.close().await.expect("closes");
    holder.close().await.expect("closes");
}

/// The administrative view: every configured endpoint is listed with its
/// state and live lease; `admin.status` is its own read-only authority
/// and counts the leases; a default must name an endpoint that can
/// receive, and may be cleared. `default` is the profile's configured
/// default, `other` a second enabled endpoint; both end as they began.
pub async fn the_admin_view_and_the_default_overlay<B: DataSessionBinding + AdminBinding>(
    binding: &B,
    local_peer: &TransportIdentity,
    default: &EndpointId,
    other: &EndpointId,
) {
    let endpoints_only = port(binding, &[AdminCapability::Endpoints]).await;
    assert_eq!(
        endpoints_only.status().await.map(|_| ()),
        Err(TransportError::CapabilityDenied),
        "status needs admin.status"
    );
    let reader = port(binding, &[AdminCapability::Status]).await;
    assert_eq!(
        reader.leases().await.map(|_| ()),
        Err(TransportError::CapabilityDenied),
        "admin.status reads status and nothing else"
    );
    // ...and changes nothing: each mutation is refused, and the view read
    // through a port that may read it shows none of them landed.
    let listed = endpoints_only.leases().await.expect("listed");
    assert_eq!(
        reader.set_endpoint_enabled(other.clone(), false).await,
        Err(TransportError::CapabilityDenied)
    );
    assert_eq!(
        reader.set_default_endpoint(Some(other.clone())).await,
        Err(TransportError::CapabilityDenied)
    );
    assert_eq!(
        reader.set_default_endpoint(None).await,
        Err(TransportError::CapabilityDenied)
    );
    assert_eq!(
        reader.revoke_endpoint(default.clone()).await,
        Err(TransportError::CapabilityDenied)
    );
    assert_eq!(
        reader.shutdown(Duration::from_secs(1)).await,
        Err(TransportError::CapabilityDenied)
    );
    assert_eq!(
        endpoints_only.leases().await.expect("listed"),
        listed,
        "a refused mutation changed nothing"
    );
    let before = reader.status().await.expect("status");
    assert_eq!(&before.peer, local_peer);

    let holder = binding.open(full(Some(other))).await.expect("leases");
    let after = reader.status().await.expect("status");
    assert_eq!(after.active_leases, before.active_leases + 1);

    let views = endpoints_only.leases().await.expect("listed");
    let ids: Vec<&EndpointId> = views.iter().map(|v| &v.endpoint).collect();
    assert!(ids.contains(&default) && ids.contains(&other), "{views:?}");
    assert!(ids.windows(2).all(|w| w[0] < w[1]), "in id order: {ids:?}");
    let row = views.iter().find(|v| &v.endpoint == other).expect("listed");
    let lease = row.lease.as_ref().expect("the holder's lease is listed");
    // The holder is matched by its grant's epoch, which is on both sides
    // of every binding; `session_id` is binding-local and absent over IPC
    // (`LOCAL-CLIENT.md`, A 2026-09-30).
    assert_eq!(
        (&lease.epoch, lease.client_kind.as_str()),
        (
            &holder.session().endpoint_lease().expect("leased").epoch,
            "conformance"
        )
    );
    assert!(
        views
            .iter()
            .find(|v| &v.endpoint == default)
            .expect("listed")
            .default,
        "the configured default is marked"
    );

    // A derived id no profile configures: over IPC a label would be a
    // params error, `InvalidArgument`, never the binding's answer.
    let unknown = EndpointId::from_ed25519_public(&[0x11; 32]);
    assert_eq!(
        endpoints_only.set_default_endpoint(Some(unknown)).await,
        Err(TransportError::EndpointUnknown)
    );
    endpoints_only
        .set_endpoint_enabled(other.clone(), false)
        .await
        .expect("known");
    assert_eq!(
        endpoints_only
            .set_default_endpoint(Some(other.clone()))
            .await,
        Err(TransportError::EndpointDisabled),
        "a default must be able to receive"
    );
    endpoints_only
        .set_endpoint_enabled(other.clone(), true)
        .await
        .expect("known");
    let default_of = |views: Vec<interweave_local_client_api::EndpointAdminView>| {
        views
            .into_iter()
            .filter(|v| v.default)
            .map(|v| v.endpoint)
            .collect::<Vec<_>>()
    };
    endpoints_only
        .set_default_endpoint(Some(other.clone()))
        .await
        .expect("an enabled endpoint");
    assert_eq!(
        default_of(endpoints_only.leases().await.expect("listed")),
        vec![other.clone()]
    );
    endpoints_only
        .set_default_endpoint(None)
        .await
        .expect("cleared");
    assert!(default_of(endpoints_only.leases().await.expect("listed")).is_empty());
    endpoints_only
        .set_default_endpoint(Some(default.clone()))
        .await
        .expect("restored");

    // Disabling the default clears it (the owner, 2026-09-28): a default
    // must be able to receive. Enabling it again restores nothing.
    endpoints_only
        .set_endpoint_enabled(default.clone(), false)
        .await
        .expect("known");
    assert!(default_of(endpoints_only.leases().await.expect("listed")).is_empty());
    endpoints_only
        .set_endpoint_enabled(default.clone(), true)
        .await
        .expect("known");
    assert!(
        default_of(endpoints_only.leases().await.expect("listed")).is_empty(),
        "enabling restores nothing"
    );
    endpoints_only
        .set_default_endpoint(Some(default.clone()))
        .await
        .expect("restored");
    holder.close().await.expect("closes");
}

/// `endpoints.query` is a capability with a method: without it the query
/// is refused locally; with it, a peer's advertised, leased endpoint is
/// listed with a freshness that has not run out.
pub async fn a_directory_query_needs_its_capability<B: DataSessionBinding>(
    querier: &B,
    responder: &B,
    responder_peer: &TransportIdentity,
    advertised: &EndpointId,
) {
    let listed = responder
        .open(full(Some(advertised)))
        .await
        .expect("leases the advertised endpoint");
    let without = querier.open(full(None)).await.expect("opens");
    assert!(matches!(
        without.query_endpoints(responder_peer.clone()).await,
        Err(TransportError::CapabilityDenied)
    ));
    let with = querier
        .open(
            SessionRequest::new("conformance", None, [DataCapability::EndpointsQuery])
                .expect("in bounds"),
        )
        .await
        .expect("opens");
    let directory = with
        .query_endpoints(responder_peer.clone())
        .await
        .expect("a trusted peer answers");
    assert!(
        directory.endpoints.contains(advertised),
        "{:?}",
        directory.endpoints
    );
    assert!(directory.ttl_ms > 0, "fresh from this answer");
    with.close().await.expect("closes");
    without.close().await.expect("closes");
    listed.close().await.expect("closes");
}

/// How many closes item 16 makes, each followed by an open. Against the
/// server before A 2026-12-02, which ended the stream and then freed the
/// place, the open after an `Ok` close was refused about once in 300
/// rounds on the host that measured it (refused at rounds 1 to 248 in 8
/// of 11 runs of 200 or 1000), so 3000 leaves a run under that order
/// little chance to pass; a round is about 3 ms over IPC.
pub const CLOSES: usize = 3000;

/// What bounds the admin ports of the binding under item 16.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminLimit {
    /// The binding counts no admin port: in process, embedded, the fake.
    Unbounded,
    /// One admin connection at a time (`ipc.max_admin_clients` 1, over IPC).
    One,
}

/// Item 16 (`LOCAL-CLIENT.md` §7, A 2026-12-02): an admin port's `close()`
/// answers `Ok` only once the binding has released what the port counted
/// against, so an open made after each of [`CLOSES`] closes that answered
/// `Ok` is admitted every time. Under [`AdminLimit::One`] the control
/// comes first -- a second open while one port is held is refused
/// `Overloaded` -- so the loop does not pass for want of a limit. Over
/// IPC the case rests on the server freeing the place before it ends the
/// stream (`LOCAL-IPC.md` §Multiple clients); with that order reversed it
/// fails. A binding that counts nothing answers the close at once.
pub async fn an_admin_close_frees_its_place<B: AdminBinding>(binding: &B, limit: AdminLimit) {
    let capabilities = || [AdminCapability::Status].into_iter().collect();
    if limit == AdminLimit::One {
        let held = port(binding, &[AdminCapability::Status]).await;
        assert_eq!(
            binding.admin(capabilities()).await.err(),
            Some(TransportError::Overloaded),
            "the control: a second admin port at a limit of one is refused"
        );
        held.close().await.expect("the control's port closes");
    }
    let mut open = port(binding, &[AdminCapability::Status]).await;
    for round in 0..CLOSES {
        open.close()
            .await
            .unwrap_or_else(|code| panic!("close {round} answered {code:?}"));
        open = binding.admin(capabilities()).await.unwrap_or_else(|code| {
            panic!("the open after close {round}, which answered Ok, was refused {code:?}")
        });
    }
    open.close().await.expect("the last port closes");
}

/// A session's close leaves its connection's place free as it leaves its
/// lease free (`LOCAL-IPC.md` §Multiple clients, A 2026-12-02): at a
/// binding that admits one connection in all, an open made after each of
/// [`CLOSES`] session closes that answered `Ok` is admitted every time,
/// after the control that a second open while one session is held is
/// refused `Overloaded`. The data socket's half of item 16's server
/// order; only a binding with a connection limit has anything to show,
/// so only the IPC runner runs it.
pub async fn a_session_close_frees_its_place<B: DataSessionBinding>(binding: &B) {
    let held = binding.open(full(None)).await.expect("a session");
    assert_eq!(
        binding.open(full(None)).await.err(),
        Some(TransportError::Overloaded),
        "the control: a second connection at a limit of one is refused"
    );
    held.close().await.expect("the control's session closes");
    let mut open = binding.open(full(None)).await.expect("a session");
    for round in 0..CLOSES {
        if let Err(failed) = open.close().await {
            panic!("close {round} answered {:?}", failed.code);
        }
        open = binding.open(full(None)).await.unwrap_or_else(|code| {
            panic!("the open after session close {round}, which answered Ok, was refused {code:?}")
        });
    }
    open.close().await.expect("the last session closes");
}
