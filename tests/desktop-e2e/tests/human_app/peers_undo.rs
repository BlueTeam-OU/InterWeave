// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Peers' Undo by keyboard in the shipped window
//! (`design/2026-10-22-add-a-peer.md` §5.7's Undo row, "the row back,
//! focus on it", and §8's focus table): an address `transportctl` added
//! is removed from its row's menu, Tab reaches the snackbar's Undo, Enter
//! presses it, and the keyboard focus lands on the row brought back, as
//! the platform's accessibility tree reports it. The key is the display's
//! (XTEST), the tree read over AT-SPI as a screen reader reads it.
//!
//! What this does not prove: Undo by pointer or by an accessible action,
//! Undo's Try again, a screen reader's own speech, and Android, whose
//! keyboard runs are its device record's.

use std::time::Duration;

use interweave_human_ui_model::{UiText, fill, placeholder_en, short_peer};

use crate::a11y::{Bus, Element, Window, describe};
use crate::common::PATIENCE;
use crate::display;
use crate::harness::{self as app, until_lease};
use crate::package::transportctl_ok;
use crate::world::two_daemons;

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

/// Tab until the control `found` accepts holds the keyboard focus.
pub(crate) async fn tab_until_focused(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    for _ in 0..24 {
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

/// The keyboard focus, as the tree reports it, on the element `found`
/// accepts within [`PATIENCE`].
pub(crate) async fn until_focused(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        if let Some(e) = window.read().await.into_iter().find(|e| found(e))
            && window.focused_now(&e).await == Some(true)
        {
            return;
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

/// §5.7 "Undo | as Undo done: the row back, focus on it", by keyboard.
/// The row brought back is a control the render asking its focus makes,
/// so a request made only by `focus_key_after_draw`'s two bumps can pass
/// before it exists and leave focus on the window's frame. Mutation:
/// Peers' fresh focus request in ui-slint's `render_peers` made by
/// `focus_key_after_draw` alone, as it was before -- this case and the
/// next failed in 8 of 9 runs there (2026-12-19), and passed in 6 of 6
/// with it: the bumps race the window's first layout of the row.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn undo_by_keyboard_on_peers_puts_focus_on_the_row_it_brought_back() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let peer = libp2p::identity::Keypair::generate_ed25519()
        .public()
        .to_peer_id()
        .to_string();
    let address = format!("/ip4/192.168.1.20/tcp/4001/p2p/{peer}");
    transportctl_ok(&world.a, &["peers", "add", &address], "");
    let short = short_peer(&peer);

    let bus = Bus::connect().await;
    let mut client = app::start(&world.a);
    until_lease(&world.a.binding(), true, &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, || client.log()).await;
    let log = || client.log();
    let press = |name: String| move |e: &Element| e.name == name && e.actions == ["click"];
    for (what, name) in [
        ("the app's options", text(UiText::AppOptions).to_owned()),
        ("the app's Peers entry", text(UiText::PeersTitle).to_owned()),
        (
            "the row's menu",
            fill(text(UiText::PeerMenu), &[("peer", &short)]),
        ),
        ("Remove", text(UiText::RemoveAddress).to_owned()),
    ] {
        let control = window.until(what, press(name), &log).await;
        window.activate(&control, "click").await;
    }
    window
        .until(
            "the removal's snackbar",
            |e: &Element| e.name == text(UiText::ConfirmAddressRemoved),
            &log,
        )
        .await;
    let is_row = |e: &Element| e.name == short && e.actions.is_empty();
    assert!(
        !window.read().await.iter().any(is_row),
        "the control: the row is gone\n{}",
        describe(&window.read().await)
    );

    let undo = |e: &Element| e.name == text(UiText::Undo) && e.actions == ["click"];
    tab_until_focused(&window, "the snackbar's Undo", undo, &log).await;
    display::Hand::new().key(display::RETURN);

    until_focused(&window, "the row brought back", is_row, &log).await;
    assert!(
        transportctl_ok(&world.a, &["peers", "addresses"], "")
            .lines()
            .any(|l| l.contains(&address)),
        "added back"
    );
    assert!(client.terminate().success(), "{}", client.log());
}

/// The same with the Remove made by keyboard too, as a person without a
/// pointer makes it, and a second row left on the page: Tab to the row's
/// menu, Enter, Tab to Remove, Enter; then Tab to Undo and Enter.
///
/// Every focus gain the platform reports is heard, from each Enter to
/// where focus lands (§5.2, §8's "Remove pressed, its answer awaited"
/// row): the first after Remove is that row's menu button, the row
/// drawn as it was, then the row after it once the answer took this one
/// (the configured route to B, rows added here showing first);
/// after Undo, the row brought back. None lands on the window's frame
/// between them, as it did while the pressed Remove item went with its
/// menu asking no focus for the daemon's round trip, and while the
/// answer's render dropped the focused control and made the new target
/// in one pass that only a later turn focused (j430, measured over this
/// method). Mutations, each run three times with the client rebuilt
/// (2026-12-20): Remove's press asking no focus again failed 3 of 3, the
/// frame heard first; `View::focus_new_control` asking nothing at once
/// and leaving nothing pending failed 3 of 3, the frame heard between
/// the menu button and the next row. Unmutated, 3 of 3 passed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn undo_after_a_keyboard_remove_puts_focus_on_the_row_it_brought_back() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let fresh = || {
        let peer = libp2p::identity::Keypair::generate_ed25519()
            .public()
            .to_peer_id()
            .to_string();
        let address = format!("/ip4/192.168.1.20/tcp/4001/p2p/{peer}");
        (peer, address)
    };
    let (peer, address) = fresh();
    let (_, other) = fresh();
    transportctl_ok(&world.a, &["peers", "add", &address], "");
    transportctl_ok(&world.a, &["peers", "add", &other], "");
    let short = short_peer(&peer);

    let bus = Bus::connect().await;
    let mut client = app::start(&world.a);
    until_lease(&world.a.binding(), true, &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, || client.log()).await;
    let log = || client.log();
    let press = |name: String| move |e: &Element| e.name == name && e.actions == ["click"];
    for (what, name) in [
        ("the app's options", text(UiText::AppOptions).to_owned()),
        ("the app's Peers entry", text(UiText::PeersTitle).to_owned()),
    ] {
        let control = window.until(what, press(name), &log).await;
        window.activate(&control, "click").await;
    }
    let is_row = |e: &Element| e.name == short && e.actions.is_empty();
    window.until("the row", is_row, &log).await;
    let hand = display::Hand::new();
    let menu = fill(text(UiText::PeerMenu), &[("peer", &short)]);
    tab_until_focused(&window, "the row's menu", press(menu.clone()), &log).await;
    hand.key(display::RETURN);
    tab_until_focused(
        &window,
        "Remove",
        press(text(UiText::RemoveAddress).to_owned()),
        &log,
    )
    .await;
    let mut moves = window.focus_moves().await;
    moves.settle(Duration::from_millis(300)).await;
    hand.key(display::RETURN);
    // A row is read as a label with no action; the next is any row but
    // the one removed.
    let is_next = |e: &Element| e.role == "label" && e.actions.is_empty() && e.name != short;
    let heard = window.gains_until(&mut moves, is_next, &log).await;
    assert_eq!(
        heard.first().map(String::as_str),
        Some(format!("button: {menu} [\"click\"]").as_str()),
        "the first gain after Remove is the row's menu button: {heard:?}"
    );
    assert!(
        !heard.iter().any(|h| h.starts_with("frame:")),
        "no gain on the window between Remove and the next row: {heard:?}"
    );
    window
        .until(
            "the removal's snackbar",
            |e: &Element| e.name == text(UiText::ConfirmAddressRemoved),
            &log,
        )
        .await;
    assert!(
        !window.read().await.iter().any(is_row),
        "the control: the row is gone\n{}",
        describe(&window.read().await)
    );

    let undo = |e: &Element| e.name == text(UiText::Undo) && e.actions == ["click"];
    tab_until_focused(&window, "the snackbar's Undo", undo, &log).await;
    moves.settle(Duration::from_millis(300)).await;
    hand.key(display::RETURN);
    let heard = window.gains_until(&mut moves, is_row, &log).await;
    assert!(
        !heard.iter().any(|h| h.starts_with("frame:")),
        "no gain on the window between Undo and the row brought back: {heard:?}"
    );

    until_focused(&window, "the row brought back", is_row, &log).await;
    assert!(client.terminate().success(), "{}", client.log());
}
