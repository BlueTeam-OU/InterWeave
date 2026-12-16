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
//! composer.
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
