// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What the window does in front of one of two held user identities is
//! that identity's (plan §30's exit gate (b); `human-client-ui.md` §13;
//! ADR-0061 decisions 3 and 9): a share, an Accept and a new conversation
//! run under the identity in front and no other, a card proposal reaching
//! one identity reads only that identity's contacts, and the own card
//! page and the share sheet show the front's own card.
//!
//! As in `identities_two.rs`, the app's profile holds its first
//! identity, A (`human`), and one added as the add form adds one, B; the
//! other daemon's person is scripted through the human client's own
//! facade on that daemon's `human` endpoint ([`crate::world::Peer`]),
//! which reads each arrival's `source_endpoint` as the transport hands it
//! over. Each identity's own card is named before the window starts, A
//! [`A_NAME`] and B [`B_NAME`], so every control that names the identity
//! in front names it by that name.
//!
//! What this does NOT prove: an Accept at the counterparty, since an
//! Accept sends nothing there (`FacadeSide::accept_card` writes the
//! contact and no message) -- it is read in the store, by the identity
//! the contact is written under; a photo's pixels, since the window
//! gives an image no accessible content but its name; Android.

use interweave_human_store::OwnCard;
use interweave_human_transport_client::Origin;
use interweave_human_ui_model::{UiText, placeholder_en, short_peer};
use interweave_transport_api::EndpointId;

use crate::a11y::{Bus, Element, Window, describe};
use crate::channels::store_as;
use crate::common::{Home, human};
use crate::display;
use crate::identities_two::{
    chat_row, contact_row, contact_under, count_under, plain, say, until_store, up, world_with_b,
};
use crate::removing::{button, named, open_row, press};
use crate::world::{Peer, World, app_conn, envelope, wall_ms};

/// A's own card's name: a word no label of the window holds, so its
/// absence anywhere in the tree is read as the absence of A's name.
const A_NAME: &str = "Ottavia";

/// B's own card's name.
const B_NAME: &str = "Bea";

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

/// `identity`'s own card named `name`, with `photo` if any, written in
/// the app's store while the window is stopped, as the card editor's Save
/// writes one.
fn own_card(home: &Home, identity: &EndpointId, name: &str, photo: Option<Vec<u8>>) {
    store_as(home, identity)
        .set_own_card(
            &OwnCard {
                endpoint: identity.clone(),
                name: name.to_owned(),
                surname: None,
                photo,
                person_saved: true,
            },
            wall_ms(),
        )
        .expect("the own card");
}

/// A small JPEG, as the card editor's photo step leaves one.
fn jpeg() -> Vec<u8> {
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        32,
        32,
        image::Rgb([200, 40, 40]),
    ))
    .write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Jpeg,
    )
    .expect("a JPEG");
    bytes
}

/// [`world_with_b`], B trusting the other daemon's peer, each identity's
/// card named, A's with `a_photo`.
async fn world_named(a_photo: Option<Vec<u8>>) -> (World, EndpointId) {
    let (world, b) = world_with_b(true).await;
    // The first identity's key, which a share signs with; the added one's
    // is sealed by the add.
    interweave_test_support::e2e::identities::plant_first_key(&world.a);
    own_card(&world.a, &human(), A_NAME, a_photo);
    own_card(&world.a, &b, B_NAME, None);
    (world, b)
}

/// The identity switch, naming `name` as the identity in front.
fn switch_naming(name: &'static str) -> impl Fn(&Element) -> bool {
    let tail = text(UiText::IdentitySwitch)
        .rsplit_once('}')
        .map_or("", |(_, tail)| tail);
    move |e: &Element| e.role == "button" && e.name.contains(tail) && e.name.contains(name)
}

/// Switch the window from `from` to `to` through the switch and the
/// switcher's row, as a person does, and wait for the switch to name `to`.
async fn switch(
    window: &Window<'_>,
    from: &'static str,
    to: &'static str,
    log: &dyn Fn() -> String,
) {
    press(window, "the identity switch", switch_naming(from), log).await;
    press(
        window,
        "the switcher's row",
        move |e: &Element| e.role.contains("radio") && e.name.contains(to),
        log,
    )
    .await;
    window
        .until("the switch, naming it", switch_naming(to), log)
        .await;
}

/// The peer writes to A and to B, so each holds a conversation with it,
/// and both are committed.
async fn conversations_with_the_peer(
    peer: &mut Peer,
    world: &World,
    b: &EndpointId,
    serial: u64,
    log: &dyn Fn() -> String,
) {
    for (n, to) in [(serial, human()), (serial + 1, b.clone())] {
        peer.deliver(&world.a_peer, Some(to), &envelope(n, "hello"), || {
            world.logs()
        })
        .await;
    }
    until_store(
        "the peer's messages committed under A and under B",
        || {
            count_under(&world.a, "unread_inbound", &human()) == 1
                && count_under(&world.a, "unread_inbound", b) == 1
        },
        log,
    )
    .await;
}

/// The open conversation's overflow, then its Share a card: the share
/// sheet.
async fn open_share_sheet(window: &Window<'_>, log: &dyn Fn() -> String) {
    press(
        window,
        "the conversation's overflow",
        button(text(UiText::MoreOptions)),
        log,
    )
    .await;
    press(
        window,
        "Share a card",
        |e: &Element| e.name == text(UiText::ShareCard) && !e.actions.is_empty(),
        log,
    )
    .await;
    window
        .until(
            "the sheet's Share",
            button(text(UiText::ShareCardAction)),
            log,
        )
        .await;
}

/// Stage 22 gate (b) 1, the share: with two identities held, Share a
/// card pressed in the conversation with the peer in front of B reaches
/// the peer as a card from B's `EndpointId`, named as B's card, and one
/// pressed in front of A after the switch from A's `EndpointId`, named as
/// A's -- each from the one node's `PeerId`.
/// Mutation: the facade thread carrying out a share as the first identity
/// whatever identity the crossing names -- B's card reaches the peer from
/// A's `EndpointId`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_card_shared_in_front_of_b_reaches_the_peer_from_b_and_one_in_front_of_a_from_a() {
    let _focus = display::exclusive().await;
    let (world, b) = world_named(None).await;
    let bus = Bus::connect().await;
    let (mut client, window) = up(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    let mut peer = Peer::new(&world.b);
    conversations_with_the_peer(&mut peer, &world, &b, 0xa1, &log).await;
    let short = short_peer(world.b_peer.as_str());

    switch(&window, A_NAME, B_NAME, &log).await;
    press(&window, "B's conversation", chat_row(short.clone()), &log).await;
    open_share_sheet(&window, &log).await;
    press(
        &window,
        "the sheet's Share",
        button(text(UiText::ShareCardAction)),
        &log,
    )
    .await;
    peer.until("B's card at the peer", &log, |p| p.cards.len() == 1)
        .await;

    switch(&window, B_NAME, A_NAME, &log).await;
    press(&window, "A's conversation", chat_row(short), &log).await;
    open_share_sheet(&window, &log).await;
    press(
        &window,
        "the sheet's Share",
        button(text(UiText::ShareCardAction)),
        &log,
    )
    .await;
    peer.until("A's card at the peer", &log, |p| p.cards.len() == 2)
        .await;

    let got: Vec<_> = peer
        .cards
        .iter()
        .map(|c| (c.peer.clone(), c.endpoint.clone(), c.card.name.clone()))
        .collect();
    assert_eq!(
        got,
        vec![
            (world.a_peer.clone(), b.clone(), B_NAME.to_owned()),
            (world.a_peer.clone(), human(), A_NAME.to_owned()),
        ],
        "B's share from B, then A's from A"
    );
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}

/// A card from the peer's `human` route named `name`, signed under that
/// endpoint's TEST-ONLY key, its application id made from `serial`.
fn peer_card(world: &World, serial: u64, name: &str) -> (String, String) {
    use ed25519_dalek::Signer as _;
    let key = interweave_test_support::endpoint_keys::signing_key("human");
    let id = format!("{serial:032x}");
    let card = interweave_human_chat_protocol::build_card(
        &id,
        interweave_human_chat_protocol::CardDraft {
            name,
            surname: None,
            photo: None,
        },
        key.verifying_key().to_bytes(),
        interweave_human_chat_protocol::CardRoute {
            source_peer: &world.b_peer,
            source_endpoint: &human(),
        },
        Some(wall_ms()),
        |m| key.sign(m).to_bytes(),
    )
    .expect("a card within bounds");
    (id, card)
}

/// The peer shares its card with each of `to`, and each is admitted by
/// the app's daemon.
async fn cards_from_the_peer(
    peer: &mut Peer,
    world: &World,
    to: &[EndpointId],
    serial: u64,
    log: &dyn Fn() -> String,
) {
    // A card is built and committed against the facade's ready session.
    peer.until("the peer ready", log, Peer::is_ready).await;
    for (n, identity) in (serial..).zip(to) {
        let (id, card) = peer_card(world, n, "Pia");
        peer.send_card(&world.a_peer, identity.clone(), &card).await;
        peer.until("the card admitted at the app's daemon", log, |p| {
            p.accepted(&id)
        })
        .await;
    }
}

/// Stage 22 gate (b) 1, the Accept: the peer shares its card with A and
/// with B. Accept pressed on the proposal in B's conversation, B in
/// front, writes the contact under B and none under A; Accept pressed on
/// A's after the switch writes A's under A, B's left as it was. An Accept
/// sends nothing to the counterparty, so it is read where it writes.
/// Mutation: the facade thread carrying out an Accept as the first
/// identity whatever identity the crossing names -- no contact is written
/// under B.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn accept_in_front_of_b_writes_bs_contact_and_in_front_of_a_as() {
    let _focus = display::exclusive().await;
    let (world, b) = world_named(None).await;
    let bus = Bus::connect().await;
    let (mut client, window) = up(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    let mut peer = Peer::new(&world.b);
    cards_from_the_peer(&mut peer, &world, &[b.clone(), human()], 0xb1, &log).await;
    until_store(
        "the cards committed under A and under B",
        || {
            count_under(&world.a, "unread_inbound", &human()) == 1
                && count_under(&world.a, "unread_inbound", &b) == 1
        },
        &log,
    )
    .await;
    let short = short_peer(world.b_peer.as_str());

    switch(&window, A_NAME, B_NAME, &log).await;
    press(&window, "B's conversation", chat_row(short.clone()), &log).await;
    press(
        &window,
        "Accept on B's proposal",
        button(text(UiText::CardAccept)),
        &log,
    )
    .await;
    until_store(
        "the contact written under B",
        || count_under(&world.a, "contacts", &b) == 1,
        &log,
    )
    .await;
    assert_eq!(
        count_under(&world.a, "contacts", &human()),
        0,
        "nothing under A from B's Accept"
    );
    // The rendered half of j302: the conversation shows the Accept's
    // answer in the proposal's place, not an empty list. A poll cannot
    // see a single frame, so the per-update absence is the ui-slint and
    // app-core window tests'; this is what a person reads once it settles.
    // Mutation: ui-model card_answers keeping no answer -- the wait runs
    // out on "never in the tree: the Accept's answer row".
    let answered = text(UiText::CardAccepted).replace("{name}", "Pia");
    window
        .until(
            "the Accept's answer row",
            |e: &Element| plain(&e.name) == answered,
            &log,
        )
        .await;
    assert!(
        !window
            .read()
            .await
            .iter()
            .any(button(text(UiText::CardAccept))),
        "the proposal still offers Accept after it was answered"
    );

    switch(&window, B_NAME, A_NAME, &log).await;
    press(&window, "A's conversation", chat_row(short), &log).await;
    press(
        &window,
        "Accept on A's proposal",
        button(text(UiText::CardAccept)),
        &log,
    )
    .await;
    until_store(
        "the contact written under A",
        || count_under(&world.a, "contacts", &human()) == 1,
        &log,
    )
    .await;
    assert_eq!(count_under(&world.a, "contacts", &b), 1, "B's as it was");
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}

/// Contacts opened from App options, then `name`'s page, then its one
/// route's Open conversation.
async fn open_conversation_of(window: &Window<'_>, name: &'static str, log: &dyn Fn() -> String) {
    press(window, "App options", button(text(UiText::AppOptions)), log).await;
    press(
        window,
        "Contacts",
        |e: &Element| e.name == text(UiText::ContactsTitle) && !e.actions.is_empty(),
        log,
    )
    .await;
    press(window, "the contact's row", contact_row(name), log).await;
    press(
        window,
        "the route's Open conversation",
        button(text(UiText::OpenConversation)),
        log,
    )
    .await;
}

/// The Chats list of the identity in front, read once its title shows,
/// holds no conversation.
async fn no_conversation_listed(window: &Window<'_>, log: &dyn Fn() -> String) {
    window
        .until(
            "the Chats list's title",
            named(text(UiText::Conversations)),
            log,
        )
        .await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(|e| e.role == "list item"),
        "no conversation listed\n{}\n{}",
        describe(&tree),
        log()
    );
}

/// Stage 22 gate (b) 1, the new conversation: A holds Pam and B holds
/// Pat, each a contact on the peer's `human` route with no conversation.
/// B in front opens Pat's route -- a conversation new to B -- and a
/// message typed there reaches the peer from B's `EndpointId`; after the
/// switch, A opens Pam's, and its message reaches the peer from A's.
/// Mutation: the facade thread carrying out a send as the first identity
/// whatever identity the crossing names -- B's message reaches the peer
/// from A's `EndpointId`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_conversation_in_front_of_b_speaks_from_b_and_one_in_front_of_a_from_a() {
    let _focus = display::exclusive().await;
    let (world, b) = world_named(None).await;
    contact_under(&world.a, &human(), "Pam", &world.b_peer, &human());
    contact_under(&world.a, &b, "Pat", &world.b_peer, &human());
    // The contact's Accept indexes its route's conversation; no message
    // of it is held, so the Chats list has no row of it (read below).
    for identity in [human(), b.clone()] {
        for table in ["pending_outbound", "unread_inbound", "kept_inbound"] {
            assert_eq!(
                count_under(&world.a, table, &identity),
                0,
                "the premise: no {table} under {identity:?}"
            );
        }
    }
    let bus = Bus::connect().await;
    let (mut client, window) = up(&world, &bus, &b).await;
    let pid = client.child.id();
    let log = || format!("{}\n{}", client.log(), world.logs());
    let mut peer = Peer::new(&world.b);
    peer.until("the peer ready", &log, Peer::is_ready).await;

    switch(&window, A_NAME, B_NAME, &log).await;
    no_conversation_listed(&window, &log).await;
    open_conversation_of(&window, "Pat", &log).await;
    say(&window, pid, "new from b", B_NAME, &log).await;
    peer.until("B's words at the peer", &log, |p| {
        p.received.iter().any(|r| r.envelope.text == "new from b")
    })
    .await;

    switch(&window, B_NAME, A_NAME, &log).await;
    no_conversation_listed(&window, &log).await;
    open_conversation_of(&window, "Pam", &log).await;
    say(&window, pid, "new from a", A_NAME, &log).await;
    peer.until("A's words at the peer", &log, |p| {
        p.received.iter().any(|r| r.envelope.text == "new from a")
    })
    .await;

    let origin = |words: &str| crate::identities_two::origin_of(&peer, words);
    assert_eq!(
        origin("new from b"),
        Origin::Direct {
            peer: world.a_peer.clone(),
            endpoint: b.clone(),
        },
        "B's new conversation sends from B"
    );
    assert_eq!(
        origin("new from a"),
        Origin::Direct {
            peer: world.a_peer.clone(),
            endpoint: human(),
        },
        "A's new conversation sends from A"
    );
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}

/// Every row of `identity`'s contacts and their routes in the app's
/// store, read-only while the window runs: what an Accept could change.
fn contact_rows(home: &Home, identity: &EndpointId) -> Vec<String> {
    let conn = app_conn(home);
    let mut rows = Vec::new();
    for sql in [
        "SELECT contact_id, display_name, created_at, updated_at, name_source, name_at, \
         photo_source, photo_at, hex(photo) FROM contacts WHERE local_endpoint_id = ?1 \
         ORDER BY contact_id",
        "SELECT contact_id, peer_id, endpoint_id, device_label, verification_note, \
         last_seen, hex(identity_key), '', '' FROM contact_routes \
         WHERE local_endpoint_id = ?1 ORDER BY contact_id, peer_id, endpoint_id",
    ] {
        let mut stmt = conn.prepare(sql).expect("a select");
        let read = stmt
            .query_map([identity.as_str()], |r| {
                (0..9)
                    .map(|i| {
                        r.get::<_, rusqlite::types::Value>(i)
                            .map(|v| format!("{v:?}"))
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map(|v| v.join("|"))
            })
            .expect("rows");
        rows.extend(read.map(|r| r.expect("a row")));
    }
    rows
}

/// `identity`'s contacts, each as its name and one route's `PeerId` and
/// `EndpointId`.
fn named_routes(home: &Home, identity: &EndpointId) -> Vec<(String, String, String)> {
    let conn = app_conn(home);
    let mut stmt = conn
        .prepare(
            "SELECT c.display_name, r.peer_id, r.endpoint_id FROM contacts c \
             JOIN contact_routes r \
               ON r.contact_id = c.contact_id AND r.local_endpoint_id = c.local_endpoint_id \
             WHERE c.local_endpoint_id = ?1 ORDER BY c.display_name",
        )
        .expect("a select");
    stmt.query_map([identity.as_str()], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    })
    .expect("rows")
    .map(|r| r.expect("a row"))
    .collect()
}

/// Stage 22 gate (b) 2: A holds Ada, a contact on the peer's `human`
/// route, and B holds none. The peer shares its card, named Pia, with B
/// alone. B's proposal, in front of B, says Accept creates a contact
/// (`CardWillCreate`, under its `CardAccept`) and names no contact of A's
/// -- Ada appears nowhere in the window. B's Accept writes B's contact,
/// Pia on that route, and every row of A's contacts and routes is as it
/// was before the card came.
/// Mutation: the store's route lookup reading every identity's routes
/// -- B's proposal names Ada as the contact it updates.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_card_to_b_on_a_route_only_a_holds_creates_bs_contact_and_leaves_as() {
    let _focus = display::exclusive().await;
    let (world, b) = world_named(None).await;
    contact_under(&world.a, &human(), "Ada", &world.b_peer, &human());
    let a_before = contact_rows(&world.a, &human());
    assert_eq!(a_before.len(), 2, "the premise: Ada and her route");
    let bus = Bus::connect().await;
    let (mut client, window) = up(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    let mut peer = Peer::new(&world.b);
    cards_from_the_peer(&mut peer, &world, std::slice::from_ref(&b), 0xc1, &log).await;
    until_store(
        "the card committed under B",
        || count_under(&world.a, "unread_inbound", &b) == 1,
        &log,
    )
    .await;

    switch(&window, A_NAME, B_NAME, &log).await;
    press(
        &window,
        "B's conversation",
        chat_row(short_peer(world.b_peer.as_str())),
        &log,
    )
    .await;
    window
        .until(
            "the proposal's create line",
            named(text(UiText::CardWillCreate)),
            &log,
        )
        .await;
    let tree = window.read().await;
    assert!(
        tree.iter().any(button(text(UiText::CardAccept)))
            && !tree
                .iter()
                .any(|e| e.name.contains("Ada") || e.description.contains("Ada")),
        "B's proposal creates, and names no contact of A's\n{}\n{}",
        describe(&tree),
        log()
    );
    press(
        &window,
        "Accept on B's proposal",
        button(text(UiText::CardAccept)),
        &log,
    )
    .await;
    until_store(
        "B's contact written",
        || count_under(&world.a, "contacts", &b) == 1,
        &log,
    )
    .await;
    assert_eq!(
        named_routes(&world.a, &b),
        vec![(
            "Pia".to_owned(),
            world.b_peer.as_str().to_owned(),
            human().as_str().to_owned()
        )],
        "B's contact is Pia on the peer's route"
    );
    assert_eq!(
        contact_rows(&world.a, &human()),
        a_before,
        "A's contact and its route as they were"
    );
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}

/// Whether an element says A's name, as its name or its description.
fn says_a(e: &Element) -> bool {
    plain(&e.name).contains(A_NAME) || plain(&e.description).contains(A_NAME)
}

/// The own card page's photo circle, an image named by whether it holds
/// a photo (`CardPhotoLabel`) or not (`CardPhotoNone`).
fn photo_circle(label: UiText) -> impl Fn(&Element) -> bool {
    move |e: &Element| e.role == "image" && e.name == text(label)
}

/// The own card page of the identity in front, named `name` on Your
/// identities, opened and read: its name field holds `name`, its photo
/// circle is `circle`, and, when `bare`, nothing in the window says A's
/// name and no photo circle shows a photo. Then back to the conversations.
async fn own_card_page_shows(
    window: &Window<'_>,
    name: &'static str,
    circle: UiText,
    bare: bool,
    log: &dyn Fn() -> String,
) {
    open_row(window, name, log).await;
    window
        .until("the page's photo circle", photo_circle(circle), log)
        .await;
    let field = window
        .until(
            "the name field",
            |e: &Element| e.role == "entry" && e.name == text(UiText::CardName),
            log,
        )
        .await;
    assert_eq!(window.text_of(&field).await, name, "the field holds {name}");
    if bare {
        let tree = window.read().await;
        assert!(
            !tree.iter().any(says_a) && !tree.iter().any(photo_circle(UiText::CardPhotoLabel)),
            "B's card page: nothing of A's name or photo\n{}\n{}",
            describe(&tree),
            log()
        );
    }
    press(
        window,
        "the page's back arrow",
        button(text(UiText::BackToIdentities)),
        log,
    )
    .await;
    press(
        window,
        "Your identities' back arrow",
        button(text(UiText::BackToConversations)),
        log,
    )
    .await;
}

/// The share sheet of the conversation with the peer, B in front, opened
/// and read: it shows B's name as what goes, and nothing in the window
/// says A's name or that a photo goes. Then Cancel.
async fn share_sheet_shows_b(window: &Window<'_>, short: &str, log: &dyn Fn() -> String) {
    press(window, "B's conversation", chat_row(short.to_owned()), log).await;
    open_share_sheet(window, log).await;
    window
        .until(
            "B's name as what goes",
            |e: &Element| plain(&e.name) == B_NAME,
            log,
        )
        .await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(says_a) && !tree.iter().any(named(text(UiText::ShareCardWithPhoto))),
        "B's share sheet: nothing of A's name or photo\n{}\n{}",
        describe(&tree),
        log()
    );
    press(
        window,
        "the sheet's Cancel",
        button(text(UiText::Cancel)),
        log,
    )
    .await;
}

/// Stage 22 gate (b) 3: A's card is Ottavia with a photo, B's is Bea
/// without one. In front of B, B's own card page holds Bea, its photo
/// circle says no photo and nothing in the window says Ottavia or shows a
/// photo; B's share sheet in its conversation with the peer shows Bea as
/// what goes, and neither Ottavia nor `ShareCardWithPhoto`. Switched to
/// A, A's own card page holds Ottavia and its circle shows the photo --
/// the control that the window draws A's name and photo where they are
/// A's -- and switched back to B, B's page and sheet read as before.
/// Mutation: the identity view built from the first identity's own card
/// whatever identity it is for -- B's page holds Ottavia.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bs_card_page_and_share_sheet_never_show_as_name_or_photo_across_a_switch() {
    let _focus = display::exclusive().await;
    let (world, b) = world_named(Some(jpeg())).await;
    let bus = Bus::connect().await;
    let (mut client, window) = up(&world, &bus, &b).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    let mut peer = Peer::new(&world.b);
    peer.deliver(
        &world.a_peer,
        Some(b.clone()),
        &envelope(0xd1, "hello"),
        || world.logs(),
    )
    .await;
    until_store(
        "the peer's message committed under B",
        || count_under(&world.a, "unread_inbound", &b) == 1,
        &log,
    )
    .await;
    let short = short_peer(world.b_peer.as_str());

    switch(&window, A_NAME, B_NAME, &log).await;
    own_card_page_shows(&window, B_NAME, UiText::CardPhotoNone, true, &log).await;
    share_sheet_shows_b(&window, &short, &log).await;

    switch(&window, B_NAME, A_NAME, &log).await;
    own_card_page_shows(&window, A_NAME, UiText::CardPhotoLabel, false, &log).await;

    switch(&window, A_NAME, B_NAME, &log).await;
    own_card_page_shows(&window, B_NAME, UiText::CardPhotoNone, true, &log).await;
    share_sheet_shows_b(&window, &short, &log).await;
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}
