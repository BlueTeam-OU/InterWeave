// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! One desktop client holding two user identities, against the shipped
//! daemons (plan §30's close census of 2026-12-02; `human-client-ui.md`
//! §13; ADR-0061, ADR-0067): the app's profile holds its first identity,
//! A (`human`), and one added to its daemon as the add form adds one, B
//! ([`ALIAS`]). The other daemon's person is scripted through the human
//! client's own facade, leasing that daemon's `human` endpoint, and sees
//! what each of the app's identities sent as the transport hands it over.
//!
//! The window is driven as a screen reader drives it, over AT-SPI, and a
//! message is typed on the test display's keyboard. What each identity
//! holds is read where it shows -- the Chats list and Contacts in front of
//! that identity -- and in the app's store by its `local_endpoint_id`.
//!
//! B's own trusted set is written empty at the add (ADR-0067 decision 6)
//! while A's is seeded from the operator's list, which holds the other
//! daemon's peer. Where a case needs B to trust that peer, the person
//! trusts it in front of B with the command line's `trust allow
//! --endpoint`, before the window starts.
//!
//! What this does NOT prove: the trust act typed into the window's own
//! field (`identities_remove_live.rs` types one in front of B; `trust.rs`
//! and the view's tests), Android, a screen reader's own reading.

use std::time::Duration;

use interweave_human_store::{AcceptedCard, HumanStore};
use interweave_human_ui_model::{UiText, fill, placeholder_en, short_peer};
use interweave_transport_api::{EndpointId, TransportIdentity};

use crate::a11y::{Bus, Element, Window};
use crate::channels::{ALIAS, add_identity, cli_ok, store_as, switch_to};
use crate::common::{Home, PATIENCE, human};
use crate::display;
use crate::harness::{self as app, App, until_seeded};
use crate::removing::{press, window_up};
use crate::world::{World, app_conn, two_daemons, wall_ms};

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

/// `s` without the first-strong isolates a view puts around a name.
pub(crate) fn plain(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect()
}

/// Two daemons, B added to the app's, and, when `b_trusts`, the other
/// daemon's peer trusted in front of B by the command line.
pub(crate) async fn world_with_b(b_trusts: bool) -> (World, EndpointId) {
    let world = two_daemons().await;
    let b = add_identity(&world.a).await;
    if b_trusts {
        let peer = world.b_peer.as_str().to_owned();
        tokio::task::block_in_place(|| {
            cli_ok(
                &world.a,
                &["trust", "allow", "--endpoint", b.as_str(), &peer],
            )
        });
    }
    (world, b)
}

/// The window started over `world`'s app side, both identities leased,
/// the first seeded, the display's focus given to it.
pub(crate) async fn up<'b>(world: &World, bus: &'b Bus, b: &EndpointId) -> (App, Window<'b>) {
    let client = app::start(&world.a);
    let log = || format!("{}\n{}", client.log(), world.logs());
    let window = window_up(bus, &world.a, b, &client, &log).await;
    until_seeded(&world.a.binding(), &human(), &client).await;
    (client, window)
}

/// A contact named `name` under `identity`, accepted on `peer`'s `route`
/// in the app's store while the window is stopped, as Accept writes one.
pub(crate) fn contact_under(
    home: &Home,
    identity: &EndpointId,
    name: &str,
    peer: &TransportIdentity,
    route: &EndpointId,
) {
    let mut store: HumanStore = store_as(home, identity);
    store
        .accept_card(
            &AcceptedCard {
                peer,
                endpoint: route,
                name,
                surname: None,
                identity_key: [3; 32],
                photo: None,
            },
            wall_ms(),
        )
        .expect("accepted");
}

/// How many rows of `table` the app's store holds under `identity`.
pub(crate) fn count_under(home: &Home, table: &str, identity: &EndpointId) -> i64 {
    app_conn(home)
        .query_row(
            &format!("SELECT COUNT(*) FROM {table} WHERE local_endpoint_id = ?1"),
            [identity.as_str()],
            |r| r.get(0),
        )
        .expect("a count")
}

/// Wait until `held` is true of the app's store.
pub(crate) async fn until_store(what: &str, held: impl Fn() -> bool, log: &dyn Fn() -> String) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !held() {
        assert!(tokio::time::Instant::now() < deadline, "{what}\n{}", log());
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// A direct conversation's row in the Chats list, titled `title`.
pub(crate) fn chat_row(title: String) -> impl Fn(&Element) -> bool {
    move |e: &Element| {
        e.role == "list item"
            && plain(&e.name) == title
            && e.description.contains(text(UiText::DirectConversation))
    }
}

/// The tree holds nothing `absent` accepts, read once `present` shows:
/// the list drawn, the other one's row is not in it.
async fn shown_without(
    window: &Window<'_>,
    what: &str,
    present: impl Fn(&Element) -> bool,
    absent: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    window.until(what, &present, log).await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(absent),
        "{what}: and nothing of the other\n{}\n{}",
        crate::a11y::describe(&tree),
        log()
    );
}

/// A contact's row on Contacts, by its name.
pub(crate) fn contact_row(name: &'static str) -> impl Fn(&Element) -> bool {
    move |e: &Element| e.role == "button" && plain(&e.name) == name
}

/// Contacts opened from App options, `present`'s row shown and
/// `absent`'s not, then closed by its back arrow.
pub(crate) async fn contacts_show(
    window: &Window<'_>,
    present: &'static str,
    absent: &'static str,
    log: &dyn Fn() -> String,
) {
    press(
        window,
        "App options",
        |e: &Element| e.role == "button" && e.name == text(UiText::AppOptions),
        log,
    )
    .await;
    press(
        window,
        "Contacts",
        |e: &Element| e.name == text(UiText::ContactsTitle) && !e.actions.is_empty(),
        log,
    )
    .await;
    shown_without(
        window,
        &format!("{present} on Contacts, {absent} not"),
        contact_row(present),
        contact_row(absent),
        log,
    )
    .await;
    press(
        window,
        "Contacts' back arrow",
        |e: &Element| e.role == "button" && e.name == text(UiText::BackToConversations),
        log,
    )
    .await;
}

/// §13, "no list, search or chooser mixes two identities" and "a direct
/// message reaching identity B from a route only identity A holds as a
/// contact is titled by the short `PeerId`, never by A's name" (census
/// items 8 and 12(c)): A holds Ada, the other daemon's peer on its
/// `human` route, and B holds Bo, a stranger's route. The peer writes to
/// A and to B. In front of A the Chats list shows the conversation as
/// Ada, and Contacts lists Ada and not Bo; switched to B, the list shows
/// B's conversation with the same route titled by the short `PeerId` and
/// nothing titled Ada, and Contacts lists Bo and not Ada; switched back
/// to A, A's list and contacts are shown again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_identity_shows_its_own_conversations_and_contacts_across_a_switch_and_back() {
    let _focus = display::exclusive().await;
    let (world, b) = world_with_b(true).await;
    let peer_route = human();
    contact_under(&world.a, &human(), "Ada", &world.b_peer, &peer_route);
    let stranger = interweave_test_support::e2e::stranger();
    contact_under(&world.a, &b, "Bo", &stranger, &human());
    let bus = Bus::connect().await;
    let (mut client, window) = up(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());

    let mut peer = crate::world::Peer::new(&world.b);
    for (serial, to) in [(81, human()), (82, b.clone())] {
        peer.deliver(
            &world.a_peer,
            Some(to),
            &crate::world::envelope(serial, "hello"),
            || world.logs(),
        )
        .await;
    }
    until_store(
        "the peer's messages committed under A and under B",
        || {
            count_under(&world.a, "unread_inbound", &human()) == 1
                && count_under(&world.a, "unread_inbound", &b) == 1
        },
        &log,
    )
    .await;

    let short = short_peer(world.b_peer.as_str());
    shown_without(
        &window,
        "A's conversation titled Ada, none by the short PeerId",
        chat_row("Ada".to_owned()),
        chat_row(short.clone()),
        &log,
    )
    .await;
    contacts_show(&window, "Ada", "Bo", &log).await;

    switch_to(&window, true, &log).await;
    shown_without(
        &window,
        "B's conversation titled by the short PeerId, none Ada",
        chat_row(short.clone()),
        chat_row("Ada".to_owned()),
        &log,
    )
    .await;
    contacts_show(&window, "Bo", "Ada", &log).await;

    switch_to(&window, false, &log).await;
    shown_without(
        &window,
        "A's conversation again, titled Ada",
        chat_row("Ada".to_owned()),
        chat_row(short),
        &log,
    )
    .await;
    contacts_show(&window, "Ada", "Bo", &log).await;

    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}

/// Wait until the element `found` accepts holds the keyboard focus.
pub(crate) async fn until_focused(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let element = window.until(what, &found, log).await;
        if window.focused_now(&element).await == Some(true) {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "focus never reached {what}\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// `words` typed into the open conversation's message field on the
/// display's keyboard, as a person types, and sent with its Send button,
/// which names the identity sending (`SendAs`, two identities held): `as`.
/// Lowercase ASCII letters and spaces only: the keyboard is pressed with
/// no modifier.
pub(crate) async fn say(
    window: &Window<'_>,
    pid: u32,
    words: &str,
    r#as: &str,
    log: &dyn Fn() -> String,
) {
    let send = plain(&fill(text(UiText::SendAs), &[("identity", r#as)]));
    let field = |e: &Element| e.role == "entry" && e.name == text(UiText::Composer);
    display::focus(pid, log).await;
    let at = window.until("the message field", field, log).await;
    let (x, y, w, h) = window.extents(&at).await;
    let hand = display::Hand::new();
    hand.click(pid, x + w / 2, y + h / 2);
    until_focused(window, "the message field", field, log).await;
    for c in words.chars() {
        hand.key(u32::from(c));
    }
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let typed = window.until("the message field", field, log).await;
        if window.text_of(&typed).await == words {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{words:?} typed\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    press(
        window,
        &send.clone(),
        move |e: &Element| e.role == "button" && plain(&e.name) == send,
        log,
    )
    .await;
}

/// The origin the peer's facade read for the message whose text is
/// `words`.
pub(crate) fn origin_of(
    peer: &crate::world::Peer,
    words: &str,
) -> interweave_human_transport_client::Origin {
    peer.received
        .iter()
        .find(|r| r.envelope.text == words)
        .map_or_else(|| panic!("{words:?} received"), |r| r.origin.clone())
}

/// §13, "a conversation never changes identity: ... a second client
/// receiving from two identities of one node on one route reads each
/// conversation's own `EndpointId` as `source_endpoint` and never the
/// other's" (census item 7): the peer writes to A and to B; a message
/// typed in B's conversation with it, B in front, reaches the peer from
/// A's `PeerId` and B's `EndpointId`, and one typed in A's conversation
/// after the switch back from the same `PeerId` and A's `EndpointId`.
/// Each Send button names the identity it sends as.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_message_typed_in_front_of_b_reaches_the_peer_from_b_and_one_in_front_of_a_from_a() {
    use interweave_human_transport_client::Origin;
    let _focus = display::exclusive().await;
    let (world, b) = world_with_b(true).await;
    let bus = Bus::connect().await;
    let (mut client, window) = up(&world, &bus, &b).await;
    let pid = client.child.id();
    let log = || format!("{}\n{}", client.log(), world.logs());

    let mut peer = crate::world::Peer::new(&world.b);
    for (serial, to) in [(83, human()), (84, b.clone())] {
        peer.deliver(
            &world.a_peer,
            Some(to),
            &crate::world::envelope(serial, "hello"),
            || world.logs(),
        )
        .await;
    }
    until_store(
        "the peer's messages committed under A and under B",
        || {
            count_under(&world.a, "unread_inbound", &human()) == 1
                && count_under(&world.a, "unread_inbound", &b) == 1
        },
        &log,
    )
    .await;
    let short = short_peer(world.b_peer.as_str());

    switch_to(&window, true, &log).await;
    press(&window, "B's conversation", chat_row(short.clone()), &log).await;
    say(&window, pid, "from b", ALIAS, &log).await;
    peer.until("B's words at the peer", &log, |p| {
        p.received.iter().any(|r| r.envelope.text == "from b")
    })
    .await;

    switch_to(&window, false, &log).await;
    press(&window, "A's conversation", chat_row(short), &log).await;
    say(&window, pid, "from a", "human", &log).await;
    peer.until("A's words at the peer", &log, |p| {
        p.received.iter().any(|r| r.envelope.text == "from a")
    })
    .await;

    assert_eq!(
        origin_of(&peer, "from b"),
        Origin::Direct {
            peer: world.a_peer.clone(),
            endpoint: b.clone(),
        },
        "B's conversation sends from B"
    );
    assert_eq!(
        origin_of(&peer, "from a"),
        Origin::Direct {
            peer: world.a_peer.clone(),
            endpoint: human(),
        },
        "A's conversation sends from A"
    );
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}

/// §13, "trust is the identity's: ... with it trusted only by A, its
/// direct message to B's endpoint is refused at the route (`no_route` at
/// the sender) while one to A's is delivered" (census item 9). B's own set
/// is empty from the add and A's holds the peer. The peer's message to A
/// is admitted and shown in A's list; its message to B is answered
/// `RemoteEndpointUnavailable` -- the wire's `no_route` -- by the peer's
/// own daemon, nothing is committed under B and B's list, switched to,
/// shows no conversation with the peer. The person then trusts the peer
/// in front of B, written as the trust settings write it
/// (`admin.trust.set` with B's endpoint), and the peer's retry of the same
/// message reaches B and is shown in B's list.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_peer_trusted_by_a_alone_is_answered_no_route_at_b_and_delivered_at_a() {
    use interweave_local_client_api::{AdminCapability, AdminPort as _, TrustDirection};
    use interweave_transport_api::TransportError;

    use crate::harness::AdminOpen as _;
    use crate::harness::{identity_set, trust_admin};
    let _focus = display::exclusive().await;
    let (world, b) = world_with_b(false).await;
    let bus = Bus::connect().await;
    let (mut client, window) = up(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    {
        let admin = trust_admin(&world.a.binding()).await;
        let a_set = identity_set(&admin, &human(), TrustDirection::Inbound).await;
        let b_set = identity_set(&admin, &b, TrustDirection::Inbound).await;
        let holds = |set: &interweave_local_client_api::EndpointTrustView| {
            set.allowed.iter().any(|row| row.peer == world.b_peer)
        };
        assert!(
            holds(&a_set) && !holds(&b_set),
            "the premise: trusted by A alone: A {a_set:?}, B {b_set:?}"
        );
    }

    let mut peer = crate::world::Peer::new(&world.b);
    // A's first: the facade holds a later row to a peer behind one that
    // waits out its backoff, and B's is refused.
    peer.deliver(
        &world.a_peer,
        Some(human()),
        &crate::world::envelope(91, "to a"),
        || world.logs(),
    )
    .await;
    let to_b = crate::world::envelope(92, "to b");
    peer.send(&world.a_peer, Some(b.clone()), &to_b).await;
    peer.until("B's message answered no_route at the sender", &log, |p| {
        p.last_code(&to_b.app_message_id) == Some(&TransportError::RemoteEndpointUnavailable)
    })
    .await;
    until_store(
        "the message to A committed under A",
        || count_under(&world.a, "unread_inbound", &human()) == 1,
        &log,
    )
    .await;
    assert_eq!(
        count_under(&world.a, "unread_inbound", &b),
        0,
        "nothing under B"
    );

    let short = short_peer(world.b_peer.as_str());
    window
        .until(
            "A's conversation with the peer",
            chat_row(short.clone()),
            &log,
        )
        .await;
    switch_to(&window, true, &log).await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(chat_row(short.clone())),
        "B shows no conversation with the peer\n{}",
        crate::a11y::describe(&tree)
    );

    let admin = world
        .a
        .binding()
        .admin_port(&[AdminCapability::Trust])
        .await;
    assert_eq!(
        admin
            .set_endpoint_trust(b.clone(), world.b_peer.clone(), true)
            .await,
        Ok(interweave_local_client_api::TrustChange::Set),
        "the peer trusted in front of B"
    );
    drop(admin);
    peer.until("B's message admitted at B once B trusts", &log, |p| {
        p.accepted(&to_b.app_message_id)
    })
    .await;
    window
        .until("B's conversation with the peer", chat_row(short), &log)
        .await;
    assert_eq!(count_under(&world.a, "unread_inbound", &b), 1, "under B");
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}

/// Every kind of row an identity holds, written under `identity` in the
/// app's store while the window is stopped, as the person's use of it
/// leaves them: a message pending to a peer no daemon runs, one unread
/// and one read and kept (which leaves its read pair) from another, a
/// contact accepted on a third's route, a stored join of a channel, and
/// the identity's own card named `name`. `serial` makes the ids, apart
/// per identity.
pub(crate) fn seed_every_kind(home: &Home, identity: &EndpointId, serial: u64, name: &str) {
    use interweave_human_store::{
        AppMessageId, InboundKind, InboundOrigin, NewInbound, NewOutbound, OutboundDestination,
        OwnCard,
    };
    use interweave_transport_api::{
        ChannelId, DirectDestination, MAX_PAYLOAD_BYTES, MediaType, MessageId,
    };
    let stranger = interweave_test_support::e2e::stranger;
    let mut store = store_as(home, identity);
    let id = |n: u64| AppMessageId::parse(format!("{n:032x}")).expect("an id");
    store
        .commit_pending_outbound(&NewOutbound {
            app_message_id: id(serial),
            transport_message_id: MessageId::from_bytes(u128::from(serial).to_be_bytes()),
            destination: OutboundDestination::Direct(DirectDestination {
                peer: stranger(),
                endpoint: Some(human()),
            }),
            media_type: None,
            payload: b"never to be sent".to_vec(),
            created_at: wall_ms(),
        })
        .expect("pending");
    let from = stranger();
    for (n, kept) in [(serial + 1, false), (serial + 2, true)] {
        let encoded = interweave_human_chat_protocol::encode_outbound(
            &crate::world::envelope(n, "seeded"),
            MAX_PAYLOAD_BYTES,
        )
        .expect("it fits");
        let row = store
            .commit_unread_inbound(&NewInbound {
                app_message_id: id(n),
                origin: InboundOrigin {
                    peer: from.clone(),
                    endpoint: Some(human()),
                    channel: None,
                },
                media_type: Some(MediaType::parse(encoded.media_type).expect("a media type")),
                payload: encoded.bytes,
                received_at: wall_ms(),
                kind: InboundKind::Text,
            })
            .expect("unread");
        if kept {
            let read = store.mark_read(row, wall_ms()).expect("read");
            store.keep(&read, wall_ms()).expect("kept");
        }
    }
    drop(store);
    contact_under(home, identity, "Kit", &stranger(), &human());
    let mut store = store_as(home, identity);
    store
        .add_channel_join(&ChannelId::parse("news").expect("a channel"), wall_ms())
        .expect("a join");
    store
        .set_own_card(
            &OwnCard {
                endpoint: identity.clone(),
                name: name.to_owned(),
                surname: None,
                photo: None,
                person_saved: true,
            },
            wall_ms(),
        )
        .expect("the own card");
}

/// Each kind [`seed_every_kind`] writes, by the table it lands in.
const EVERY_KIND: [&str; 9] = [
    "pending_outbound",
    "unread_inbound",
    "kept_inbound",
    "read_pairs",
    "conversation_index",
    "contacts",
    "contact_routes",
    "channel_joins",
    "own_cards",
];

/// §13's Remove bullet with every kind of row B can hold (census item
/// 12(d)): A and B each hold a pending message, an unread and a kept one
/// with its read pair, their conversations, a contact and its route, a
/// stored join and an own card. Remove of B, pressed on B's page and
/// confirmed, leaves no row under B's `EndpointId` in any table of the
/// store, and every one of A's as it was before the Remove.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remove_of_b_takes_every_kind_of_bs_rows_and_leaves_as() {
    use crate::removing::{added, button, named, open_overflow, open_row, rows_under, total};
    let _focus = display::exclusive().await;
    let (home, mut daemon, b) = added().await;
    seed_every_kind(&home, &human(), 0x1000, "Ann");
    seed_every_kind(&home, &b, 0x2000, "Bea");
    for (identity, whose) in [(human(), "A"), (b.clone(), "B")] {
        let rows = rows_under(&home, &identity);
        for kind in EVERY_KIND {
            assert!(
                rows.iter().any(|(t, n)| t == kind && *n > 0),
                "the premise: {whose} holds a row of {kind}: {rows:?}"
            );
        }
    }
    let bus = Bus::connect().await;
    let mut client = app::start(&home);
    let log = || format!("{}\n{}", client.log(), daemon.log());
    let window = window_up(&bus, &home, &b, &client, &log).await;
    until_seeded(&home.binding(), &human(), &client).await;
    let a_before = rows_under(&home, &human());

    open_row(&window, "Bea", &log).await;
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
    window
        .until(
            "ConfirmIdentityRemoved",
            |e: &Element| e.name == "\u{2068}Bea\u{2069} removed",
            &log,
        )
        .await;
    until_store(
        "no row under B",
        || total(&rows_under(&home, &b)) == 0,
        &log,
    )
    .await;
    assert_eq!(
        rows_under(&home, &human()),
        a_before,
        "A's rows as they were"
    );
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}

/// How many distinct endpoints of a peer one identity may hold
/// (`interweave_profile_config::MAX_ENDPOINTS`).
const BOUND: usize = 64;

/// §13, "the 64 distinct endpoints the store holds for one remote `PeerId`
/// are counted for each identity over its own conversations and routes"
/// (census item 12(a)), against the shipped daemons: A holds 64 of the
/// peer's endpoints as contacts' routes, none of them the peer's `human`.
/// The peer then writes from `human`, a 65th for A and a first for B, to
/// both: both are admitted by the app's daemon, and the one to B is
/// committed under B while A commits nothing from it. B, in front, sends
/// to that endpoint from its conversation and the peer receives it. Then,
/// the window closed, the command line acting as A is refused a send to
/// the same endpoint by the bound's own name (`endpoint-bound`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_64_endpoints_of_a_peer_are_counted_for_each_identity_apart() {
    let _focus = display::exclusive().await;
    let (world, b) = world_with_b(true).await;
    for n in 0..BOUND {
        let route = interweave_test_support::endpoint_keys::endpoint_id(&format!("far{n}"));
        contact_under(&world.a, &human(), &format!("P{n}"), &world.b_peer, &route);
    }
    assert_eq!(
        store_as(&world.a, &human())
            .remote_endpoints(&world.b_peer)
            .expect("a count"),
        u64::try_from(BOUND).expect("small"),
        "the premise: A holds 64 of the peer's endpoints"
    );
    let bus = Bus::connect().await;
    let (mut client, window) = up(&world, &bus, &b).await;
    let pid = client.child.id();
    let log = || format!("{}\n{}", client.log(), world.logs());

    let mut peer = crate::world::Peer::new(&world.b);
    for (serial, to) in [(0x65, human()), (0x66, b.clone())] {
        peer.deliver(
            &world.a_peer,
            Some(to),
            &crate::world::envelope(serial, "from a new route"),
            || world.logs(),
        )
        .await;
    }
    until_store(
        "the message to B committed under B",
        || count_under(&world.a, "unread_inbound", &b) == 1,
        &log,
    )
    .await;
    // A's session drained its message before or about the moment B's was
    // committed; it is watched a while longer for a late commit.
    let quiet = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < quiet {
        assert_eq!(
            count_under(&world.a, "unread_inbound", &human()),
            0,
            "the 65th endpoint is committed under A nowhere\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    switch_to(&window, true, &log).await;
    press(
        &window,
        "B's conversation",
        chat_row(short_peer(world.b_peer.as_str())),
        &log,
    )
    .await;
    say(&window, pid, "to the new route", ALIAS, &log).await;
    peer.until("B's send at the peer", &log, |p| {
        p.received
            .iter()
            .any(|r| r.envelope.text == "to the new route")
    })
    .await;
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());

    let to = format!("{}/{}", world.b_peer.as_str(), human().as_str());
    let out = tokio::task::block_in_place(|| {
        crate::channels::cli(
            &world.a,
            &["--endpoint", human().as_str(), "send", &to, "-"],
            "past the bound",
        )
    });
    let said = crate::channels::said(&out);
    assert_ne!(out.status.code(), Some(0), "refused: {said}");
    assert!(
        said.contains("endpoint-bound"),
        "by the bound's name: {said}"
    );
}

/// The rows the app's store holds of `table`, under any identity.
fn count_all(home: &Home, table: &str) -> i64 {
    app_conn(home)
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .expect("a count")
}

/// Your identities opened from App options, a row named by each of
/// `present` shown and none named by any of `absent`.
pub(crate) async fn identities_show(
    window: &Window<'_>,
    present: &[&'static str],
    absent: &[&'static str],
    log: &dyn Fn() -> String,
) {
    use crate::removing::{button, named};
    press(window, "App options", button(text(UiText::AppOptions)), log).await;
    press(
        window,
        "Your identities",
        named(text(UiText::IdentitiesTitle)),
        log,
    )
    .await;
    for name in present {
        window
            .until(
                &format!("{name}'s row on Your identities"),
                contact_row(name),
                log,
            )
            .await;
    }
    let tree = window.read().await;
    for name in absent {
        assert!(
            !tree.iter().any(contact_row(name)),
            "no row named {name} on Your identities\n{}\n{}",
            crate::a11y::describe(&tree),
            log()
        );
    }
}

/// §13, "after a discard of the store the client still holds its first
/// identity and every added one, each named by its alias until the person
/// writes a name" (census item 10): A and B each hold rows, and their
/// cards are named Ann and Bea, their rows on Your identities so named.
/// The store's key file is lost; the confirmed discard recreates the store
/// and opens the app, which leases both identities again; no row either
/// identity held is left, the new store holds one card per identity with
/// no name the person wrote, and Your identities names each by its alias,
/// `human` and B's, and neither Ann nor Bea.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_discard_with_two_identities_held_keeps_both_named_by_their_aliases() {
    use interweave_human_store::store_key;

    use crate::removing::{added, button};
    let _focus = display::exclusive().await;
    let (home, mut daemon, b) = added().await;
    seed_every_kind(&home, &human(), 0x3000, "Ann");
    seed_every_kind(&home, &b, 0x4000, "Bea");
    let bus = Bus::connect().await;
    let mut client = app::start(&home);
    let log = || format!("{}\n{}", client.log(), daemon.log());
    let window = window_up(&bus, &home, &b, &client, &log).await;
    until_seeded(&home.binding(), &human(), &client).await;
    identities_show(&window, &["Ann", "Bea"], &[ALIAS, "human"], &log).await;
    drop(window);
    assert!(client.terminate().success(), "{}", client.log());

    std::fs::remove_file(store_key::key_path(&home.paths)).expect("the key file goes");
    let mut client = app::start(&home);
    let log = || format!("{}\n{}", client.log(), daemon.log());
    let screen = bus.window_of(client.child.id(), &log).await;
    press(
        &screen,
        "Delete stored data…",
        button(text(UiText::DiscardStore)),
        &log,
    )
    .await;
    press(
        &screen,
        "Delete stored data",
        button(text(UiText::DiscardStoreConfirm)),
        &log,
    )
    .await;
    let window = window_up(&bus, &home, &b, &client, &log).await;
    window
        .until(
            "the notice",
            crate::removing::named(text(UiText::StoreDiscarded)),
            &log,
        )
        .await;
    identities_show(&window, &["human", ALIAS], &["Ann", "Bea"], &log).await;
    for table in [
        "pending_outbound",
        "unread_inbound",
        "kept_inbound",
        "read_pairs",
        "contacts",
        "contact_routes",
        "channel_joins",
    ] {
        assert_eq!(count_all(&home, table), 0, "no row of {table} left");
    }
    let cards: Vec<(String, String)> = {
        let conn = app_conn(&home);
        let mut stmt = conn
            .prepare("SELECT endpoint_id, name FROM own_cards ORDER BY endpoint_id")
            .expect("a select");
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .expect("rows")
            .map(|r| r.expect("a row"))
            .collect()
    };
    // STATE.md: the recreated store makes one card per identity with its
    // route label, the EndpointId, as its name; the window shows the alias
    // in its place, as read above.
    let mut remade = vec![
        (human().as_str().to_owned(), human().as_str().to_owned()),
        (b.as_str().to_owned(), b.as_str().to_owned()),
    ];
    remade.sort();
    assert_eq!(cards, remade, "one card per identity, no name written");
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}
