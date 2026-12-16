// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The empty conversation's offer of a card in the shipped client
//! (design/2026-10-21-contact-cards.md section 5.3 and section 9 item 1's
//! row for the offer's Share a card holding focus as the offer
//! disappears), read and driven over AT-SPI as a screen reader reads the
//! window, the Tab a person's key through XTEST: B's route is a contact
//! of A's identity, written while the window is stopped, so its
//! conversation opens from the contact's page with nothing in it; Tab
//! reaches the offer's Share a card; B's daemon then delivers a message,
//! and focus lands on the conversation's header title, not in the
//! composer. A second case starts over a conversation whose card was
//! shared before the start: it shows no offer, its overflow still offers
//! Share a card (section 9 item 29 (c)).
//!
//! What this does NOT prove: the sheet's closes over an item that came
//! while it was up, an Undo bringing an item back, the Tab order around
//! the offer, and where it is drawn -- ui-slint's `tests/cards.rs` holds
//! each; Android, whose keyboard and `TalkBack` runs are its device
//! record's; a screen reader's own speech.

use std::time::Duration;

use interweave_human_ui_model::{UiText, fill, placeholder_en};

use crate::a11y::{Element, Window, describe};
use crate::common::{PATIENCE, human};
use crate::display;
use crate::harness::{self as app, until_lease, until_seeded};
use crate::world::{Peer, envelope, two_daemons};

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

/// `s` without the first-strong isolates a name is drawn in.
fn plain(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect()
}

/// Tab until the control `found` accepts holds the keyboard focus.
async fn tab_until_focused(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    for _ in 0..12 {
        if let Some(e) = window.read().await.into_iter().find(|e| found(e))
            && window.focused_now(&e).await == Some(true)
        {
            return;
        }
        display::tab();
        // The key's turn handled before the tree is read again.
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    panic!(
        "Tab never reached {what}\n{}\n{}",
        describe(&window.read().await),
        log()
    );
}

/// Wait until the control `found` accepts holds the keyboard focus.
async fn until_focused(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) -> Element {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let element = window.until(what, &found, log).await;
        if window.focused_now(&element).await == Some(true) {
            return element;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "focus never reached {what}\n{}\n{}",
            describe(&window.read().await),
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Section 9 item 1, "the offer's Share a card has focus and the offer
/// disappears": in the empty conversation with B, Tab to Share a card; B
/// sends a message; focus is on the header title, the composer's field
/// does not hold it (on the desktop, the on-screen keyboard's closing),
/// and the offer is gone. Mutation: the focus rule in ui-slint's
/// `render_share` removed (focus stays on no control the tree shows).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn focus_on_the_offer_lands_on_the_title_when_the_peer_writes() {
    let _focus = display::exclusive().await;
    let mut world = two_daemons().await;
    let b = world.b_peer.clone();
    crate::moving::seed(&world.a, &[("Ada", &[(b.clone(), human())])]);
    let bus = crate::a11y::Bus::connect().await;
    let mut client = app::start(&world.a);
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let log = || client.log();

    crate::moving::open_ada(&window, &log).await;
    let open = window
        .until(
            "the route's Open conversation",
            |e: &Element| e.role == "button" && e.name == text(UiText::OpenConversation),
            &log,
        )
        .await;
    window.activate(&open, "click").await;
    let offer = plain(&fill(text(UiText::ShareCardOffer), &[("title", "Ada")]));
    window
        .until(
            "the offer's line",
            |e: &Element| plain(&e.name) == offer,
            &log,
        )
        .await;
    let share = |e: &Element| e.role == "button" && e.name == text(UiText::ShareCard);
    tab_until_focused(&window, "the offer's Share a card", share, &log).await;

    let mut peer = Peer::new(&world.b);
    peer.until("B ready", || world.logs(), Peer::is_ready).await;
    peer.deliver(
        &world.a_peer,
        Some(human()),
        &envelope(71, "hello from B"),
        || world.logs(),
    )
    .await;
    let title = |e: &Element| plain(&e.name) == "Ada" && e.description == b.as_str();
    until_focused(&window, "the header title", title, &log).await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(|e| plain(&e.name) == offer),
        "the offer is gone:\n{}",
        describe(&tree)
    );
    let composer = tree
        .iter()
        .find(|e| e.role == "entry" && e.name == text(UiText::Composer))
        .expect("the composer");
    assert!(
        !window.focused(composer).await,
        "the composer's field holds no focus"
    );
    assert!(client.terminate().success(), "{}", client.log());
    assert!(
        world.a_daemon.terminate().await.success(),
        "{}",
        world.logs()
    );
    assert!(
        world.b_daemon.terminate().await.success(),
        "{}",
        world.logs()
    );
}

/// The conversation of the contact named `name`, from App options,
/// Contacts, its row and its route's Open conversation (§6.3).
async fn open_from_contact(window: &Window<'_>, name: &str, log: &dyn Fn() -> String) {
    let press = |what: &'static str, found: Box<dyn Fn(&Element) -> bool>| async move {
        let control = window.until(what, found, log).await;
        window.activate(&control, "click").await;
    };
    press(
        "App options",
        Box::new(|e: &Element| e.role == "button" && e.name == text(UiText::AppOptions)),
    )
    .await;
    press(
        "Contacts",
        Box::new(|e: &Element| e.name == text(UiText::ContactsTitle) && !e.actions.is_empty()),
    )
    .await;
    let name = name.to_owned();
    press(
        "the contact's row",
        Box::new(move |e: &Element| e.role == "button" && plain(&e.name) == name),
    )
    .await;
    press(
        "the route's Open conversation",
        Box::new(|e: &Element| e.role == "button" && e.name == text(UiText::OpenConversation)),
    )
    .await;
}

/// Section 9 item 29 (c) (contact-cards at 6308ef978), from the start
/// on: the card was shared with Bea before this start -- the
/// conversation's `card_shared_at` written while the app is stopped, the
/// value an Accepted writes -- and nothing of it is held. Opened from
/// her contact's page it shows no offer, and its overflow still offers
/// Share a card. Cee, never shared, opened first the same way, shows the
/// offer: the control that a conversation opened so does show it.
/// What it does not prove: the share's own run to Accepted, which
/// app-core's facade tests and `CardShared` carry; the wait after Bea's
/// header is a time (a page is a local read), not an event the window
/// tells. Mutation: the start's `cards_shared` not applied (the offer
/// shows in Bea's).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_card_shared_before_the_start_leaves_no_offer_and_share_in_the_overflow() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let (bea, cee) = (
        world.b_peer.clone(),
        interweave_test_support::e2e::stranger(),
    );
    crate::moving::seed(
        &world.a,
        &[
            ("Bea", &[(bea.clone(), human())]),
            ("Cee", &[(cee.clone(), human())]),
        ],
    );
    {
        let mut store = interweave_human_store::HumanStore::open_profile(
            &world.a.paths,
            &interweave_human_store::key_custody::FilesystemCustody,
            &human(),
            interweave_human_store::StoreOptions::default(),
        )
        .expect("the app's store");
        store
            .mark_card_shared(&bea, &human(), crate::world::wall_ms())
            .expect("card_shared_at written");
    }
    let bus = crate::a11y::Bus::connect().await;
    let mut client = app::start(&world.a);
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let log = || client.log();

    open_from_contact(&window, "Cee", &log).await;
    let offer = |name: &str| plain(&fill(text(UiText::ShareCardOffer), &[("title", name)]));
    let cee_offer = offer("Cee");
    window
        .until(
            "Cee's offer (control)",
            |e: &Element| plain(&e.name) == cee_offer,
            &log,
        )
        .await;

    open_from_contact(&window, "Bea", &log).await;
    let header = |e: &Element| plain(&e.name) == "Bea" && e.description == bea.as_str();
    window.until("Bea's header", header, &log).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let bea_offer = offer("Bea");
    let tree = window.read().await;
    assert!(
        !tree.iter().any(|e| plain(&e.name) == bea_offer),
        "no offer in Bea's:\n{}",
        describe(&tree)
    );
    let more = window
        .until(
            "the overflow",
            |e: &Element| e.role == "button" && e.name == text(UiText::MoreOptions),
            &log,
        )
        .await;
    window.activate(&more, "click").await;
    window
        .until(
            "the overflow's Share a card",
            |e: &Element| e.name == text(UiText::ShareCard) && !e.actions.is_empty(),
            &log,
        )
        .await;
    assert!(client.terminate().success(), "{}", client.log());
}
