// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Where the switch's snackbar shows, and when it closes (contact-cards
//! design §5.7.3), and where focus goes when it goes from Switch back
//! (§5.2, "When a snackbar goes while its Undo has focus"): the desktop
//! runs of §9's rows "a conversation, Contacts, Trust, Your identities or
//! a page opened over Chats on a narrow layout while the switch's
//! snackbar shows" and "a switch's snackbar goes while focus is on Switch
//! back", against the shipped daemons, the window two identities held:
//! the first, A, and B added (`identities_two.rs`'s world).
//!
//! The switcher and the conversation's row are pressed over AT-SPI as a
//! screen reader presses them; Tab and Shift+Tab are the display's
//! keyboard. What this does NOT prove: Android, whose runs the row also
//! names; the change's-end run of the second row, which waits for a hook
//! that holds a change's answer, as item 25's Turn on runs do; and the
//! other coverings of Chats (Contacts, Trust, Your identities, a page),
//! which the view's tests run (`crates/human/ui-slint/tests/identities.rs`).

use std::time::{Duration, Instant};

use interweave_human_ui_model::{UiText, placeholder_en, short_peer};

use crate::a11y::{Bus, Element, Window, describe};
use crate::channels::{ALIAS, switch_to};
use crate::display::{self, Hand};
use crate::identities_two::{chat_row, count_under, until_store, up, world_with_b};
use crate::world::{Peer, envelope};

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

fn switch_back(e: &Element) -> bool {
    e.role == "button" && e.name == text(UiText::SwitchBack)
}

/// The switch, naming the added identity, B.
fn switch_naming_b(e: &Element) -> bool {
    let tail = text(UiText::IdentitySwitch)
        .rsplit_once('}')
        .map_or("", |(_, tail)| tail);
    e.role == "button" && e.name.contains(tail) && e.name.contains(ALIAS)
}

/// The window up with B in front, by the switcher, after the peer wrote
/// to B, so that B's Chats lists one conversation: its row and the
/// window's pid.
async fn switched<'b>(
    world: &crate::world::World,
    bus: &'b Bus,
    b: &interweave_transport_api::EndpointId,
    width: u32,
) -> (crate::harness::App, Window<'b>, u32) {
    let (client, window) = up(world, bus, b).await;
    let pid = client.child.id();
    let log = || format!("{}\n{}", client.log(), world.logs());
    let mut peer = Peer::new(&world.b);
    peer.deliver(
        &world.a_peer,
        Some(b.clone()),
        &envelope(91, "hello"),
        || world.logs(),
    )
    .await;
    until_store(
        "the peer's message committed under B",
        || count_under(&world.a, "unread_inbound", b) == 1,
        &log,
    )
    .await;
    // Below the 600 px the window turns narrow at (app.slint's `narrow`),
    // above its 320 px minimum; 1000 px is wide.
    display::resize(pid, width, 740);
    switch_to(&window, true, &log).await;
    window.until("Switch back", switch_back, &log).await;
    (client, window, pid)
}

/// The tree holds no Switch back.
async fn no_switch_back(window: &Window<'_>, what: &str, log: &dyn Fn() -> String) {
    let tree = window.read().await;
    assert!(
        !tree.iter().any(switch_back),
        "{what}: no Switch back\n{}\n{}",
        describe(&tree),
        log()
    );
}

/// §9's row of a covering on a narrow layout, its keyboard run: on a
/// narrow window, switched to B from the switcher, a conversation opened
/// from Chats within the snackbar's 2 minutes and Back taken within 3 s
/// of opening it -- before the snackbar's own time, which runs once focus
/// is off Chats, could have closed one only hidden under the
/// conversation: no snackbar on Chats, and Tab and Shift+Tab reach no
/// Switch back.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conversation_over_narrow_chats_closes_the_switch_snackbar_for_good() {
    let _focus = display::exclusive().await;
    let (world, b) = world_with_b(true).await;
    let bus = Bus::connect().await;
    let (mut client, window, pid) = switched(&world, &bus, &b, 480).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    let short = short_peer(world.b_peer.as_str());
    let row = window
        .until("B's conversation", chat_row(short.clone()), &log)
        .await;
    let opened = Instant::now();
    window.activate(&row, "click").await;
    let back = window
        .until(
            "the conversation's Back",
            |e: &Element| e.role == "button" && e.name == text(UiText::BackToConversations),
            &log,
        )
        .await;
    window.activate(&back, "click").await;
    let took = opened.elapsed();
    assert!(
        took < Duration::from_secs(3),
        "Back within 3 s of opening, or a snackbar only hidden could have \
         closed at its own time: took {took:?}"
    );
    window.until("Chats again", chat_row(short), &log).await;
    no_switch_back(&window, "back on Chats", &log).await;
    display::focus(pid, &log).await;
    let hand = Hand::new();
    let mut moves = window.focus_moves().await;
    let mut passed = Vec::new();
    for forward in [true, false] {
        for _ in 0..12 {
            if forward {
                hand.key(display::TAB);
            } else {
                hand.shift_tab();
            }
            let at = window.next_focused(&mut moves, &log).await;
            passed.push(format!("{}: {}", at.role, at.name));
            assert!(
                !switch_back(&at),
                "Tab and Shift+Tab reach no Switch back: {passed:?}"
            );
        }
    }
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}

/// The same row's second desktop run: on a wide window, B's conversation
/// opened in the second pane while the snackbar shows beside it, the
/// window made narrow within 2 s of opening it and wide again within 2 s
/// of narrowing it: the snackbar closes when the window is made narrow,
/// and wide again shows it no more. Read before the snackbar's own time,
/// running since focus left Chats for the conversation, could have closed
/// one only hidden.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_wide_window_made_narrow_over_a_conversation_closes_the_switch_snackbar() {
    let _focus = display::exclusive().await;
    let (world, b) = world_with_b(true).await;
    let bus = Bus::connect().await;
    let (mut client, window, pid) = switched(&world, &bus, &b, 1000).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    let short = short_peer(world.b_peer.as_str());
    let row = window
        .until("B's conversation", chat_row(short), &log)
        .await;
    let opened = Instant::now();
    window.activate(&row, "click").await;
    display::resize(pid, 480, 740);
    let narrowed = Instant::now();
    let to_narrow = narrowed - opened;
    // The window's size is the display's at once; the client lays out at
    // its next frame, so the narrow layout is waited for as its Back.
    window
        .until(
            "the narrow layout's Back",
            |e: &Element| e.role == "button" && e.name == text(UiText::BackToConversations),
            &log,
        )
        .await;
    display::resize(pid, 1000, 740);
    let to_wide = narrowed.elapsed();
    assert!(
        to_narrow < Duration::from_secs(2) && to_wide < Duration::from_secs(2),
        "narrow within 2 s of opening, wide within 2 s of that: {to_narrow:?}, {to_wide:?}"
    );
    // Wide again: the list beside the conversation, read once it is.
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let tree = window.read().await;
        let back = tree
            .iter()
            .any(|e| e.role == "button" && e.name == text(UiText::BackToConversations));
        if !back {
            break;
        }
        assert!(Instant::now() < deadline, "never wide again\n{}", log());
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let read_at = opened.elapsed();
    no_switch_back(&window, "wide again", &log).await;
    assert!(
        read_at < Duration::from_secs(6),
        "read within the snackbar's 6 s off its span, or one only hidden \
         could have closed at its own time: {read_at:?}"
    );
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}

/// §9's row of a switch's snackbar going from Switch back, its first
/// keyboard run: switched to B from the switcher, Tab to Switch back, and
/// wait: at the snackbar's 2 minutes focus is on the switch.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn switch_back_gone_at_its_two_minutes_leaves_focus_on_the_switch() {
    let _focus = display::exclusive().await;
    let (world, b) = world_with_b(true).await;
    let bus = Bus::connect().await;
    let (mut client, window, pid) = switched(&world, &bus, &b, 1000).await;
    let log = || format!("{}\n{}", client.log(), world.logs());
    display::focus(pid, &log).await;
    let hand = Hand::new();
    let mut moves = window.focus_moves().await;
    let mut passed = Vec::new();
    loop {
        hand.key(display::TAB);
        let at = window.next_focused(&mut moves, &log).await;
        passed.push(format!("{}: {}", at.role, at.name));
        if switch_back(&at) {
            break;
        }
        assert!(
            passed.len() < 30,
            "Tab never reached Switch back: {passed:?}"
        );
    }
    let on_it = Instant::now();
    // At its 2 minutes, whatever focus does (message-swipe §6): waited
    // for past them, then read.
    let deadline = on_it + Duration::from_secs(150);
    loop {
        let tree = window.read().await;
        if !tree.iter().any(switch_back) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the snackbar never closed\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let gone = on_it.elapsed();
    assert!(
        gone >= Duration::from_secs(110),
        "closed at its 2 minutes, not before: {gone:?}"
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let switch = window.until("the switch", switch_naming_b, &log).await;
        if window.focused_now(&switch).await == Some(true) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "focus never reached the switch\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
}
