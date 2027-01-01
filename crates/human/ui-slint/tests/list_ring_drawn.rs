// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A focused Chats row draws its whole focus ring, bottom edge included
//! (design/2026-10-16-android-look.md section 7: "a 3 px ring 2 px outside
//! its edge"). The rows sit with no gap and each paints an opaque fill, so
//! the row after the focused one painted over the ring's bottom 5 px until
//! the focused row raised itself (`z: self.has-focus ? 1 : 0`). Paint order
//! is not in the testing backend's element tree, so this reads the frame
//! the desktop's own window and software renderer draws: `Palette.primary`
//! at the middle of each side of the ring of a row that is not the last,
//! at a phone's width, and again with the row below it the open
//! conversation (a wide window, where it is drawn selected). One test in
//! this binary, since a process holds one window's event loop.
//!
//! What this cannot prove: the phone's renderer (Skia), and the other
//! repeated tab stops, which the rule covers by reading their drawing (the
//! `FocusRing` comment in `app.slint`).

#![cfg(feature = "desktop")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use i_slint_backend_testing::ElementHandle;
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{Origin, Received};
use interweave_human_core::RowId;
use interweave_human_ui_model::{ConversationKey, RuntimeHost, UiModel};
use interweave_human_ui_slint::{Palette, View};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportIdentity};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle as _, Model as _};

fn human() -> EndpointId {
    endpoint_id("human")
}

fn received(row: i64, from: &TransportIdentity) -> Received {
    Received {
        row: RowId::from_stored(row),
        origin: Origin::Direct {
            peer: from.clone(),
            endpoint: human(),
        },
        envelope: HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{:032x}", row + 1_000),
            text: "hello".to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: u64::try_from(row).expect("positive"),
    }
}

fn key(view: &View, key: Key) {
    let text: slint::SharedString = key.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Tab until `<prefix>:<handle>` holds focus, by keyboard.
fn tab_to(view: &View, prefix: &str, handle: i32) {
    let want = format!("{prefix}:{handle}");
    for _ in 0..80 {
        key(view, Key::Tab);
        slint::platform::update_timers_and_animations();
        if view.window().get_focus_id() == want.as_str() {
            return;
        }
    }
    panic!("Tab never reached {want}");
}

fn tab_to_row(view: &View, handle: i32) {
    tab_to(view, "conversation", handle);
}

/// The four middles of the ring around `row`, as (side, the frame's pixel
/// there): the ring's stroke lies 2 to 5 px outside the row's edge, so its
/// middle is 3.5 px out.
fn ring_sides(view: &View, row_title: &str, nth: usize) -> Vec<(&'static str, (u8, u8, u8))> {
    let shot = view
        .window()
        .window()
        .take_snapshot()
        .expect("the window drawn");
    let scale = view.window().window().scale_factor();
    let stride = usize::try_from(shot.width()).unwrap();
    // Messages of a run read alike: the `nth` from the top.
    let mut found: Vec<_> =
        ElementHandle::find_by_accessible_label(view.window(), row_title).collect();
    found.sort_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y));
    let (at, size) = (found[nth].absolute_position(), found[nth].size());
    let (mid_x, mid_y) = (at.x + size.width / 2.0, at.y + size.height / 2.0);
    let out = 3.5;
    let at_xy = |x: f32, y: f32| {
        let p = shot.as_slice()[physical(y, scale) * stride + physical(x, scale)];
        (p.r, p.g, p.b)
    };
    vec![
        ("top", at_xy(mid_x, at.y - out)),
        ("bottom", at_xy(mid_x, at.y + size.height + out)),
        ("left", at_xy(at.x - out, mid_y)),
        ("right", at_xy(at.x + size.width + out, mid_y)),
    ]
}

fn assert_whole_ring(view: &View, row_title: &str, nth: usize, what: &str) {
    let primary = view.window().global::<Palette<'_>>().get_primary();
    let want = (primary.red(), primary.green(), primary.blue());
    for (side, got) in ring_sides(view, row_title, nth) {
        assert_eq!(got, want, "{what}: the ring's {side} edge is `primary`");
    }
}

#[test]
fn a_focused_row_that_is_not_the_last_draws_its_whole_ring() {
    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 800.0));
    common::phone_text(view.window().window());
    view.window().show().expect("shown");
    let mut model = UiModel::new();
    let peers: Vec<_> = (0..3)
        .map(|_| ProfileIdentity::generate().transport_identity().unwrap())
        .collect();
    for (row, peer) in (1_i64..).zip(&peers) {
        model.received(received(row, peer));
    }
    // Newest of all, with three messages a run: no more than 2 px between
    // their bubbles.
    let talker = ProfileIdentity::generate().transport_identity().unwrap();
    for row in 4..=6 {
        model.received(received(row, &talker));
    }
    view.render(&model);
    slint::platform::update_timers_and_animations();

    // Newest first: the talker heads the list.
    let rows: Vec<_> = view.window().get_conversations().iter().collect();
    assert_eq!(rows.len(), 4, "the premise: four rows");
    assert!(
        view.window().get_list_shown(),
        "the premise: the list shows"
    );

    // The first row of three: two follow it.
    tab_to_row(&view, rows[0].handle);
    view.render(&model);
    slint::platform::update_timers_and_animations();
    assert_whole_ring(&view, rows[0].title.as_str(), 0, "narrow, row 1 of 4");

    // The middle one, between two.
    tab_to_row(&view, rows[1].handle);
    view.render(&model);
    slint::platform::update_timers_and_animations();
    assert_whole_ring(&view, rows[1].title.as_str(), 0, "narrow, row 2 of 4");

    // The raised row keeps its place in the Tab order: one Tab per row
    // down, one Backtab back (a `z` that moved it to the end of the
    // traversal would fail here, not in the pixels).
    let on = |view: &View| view.window().get_focus_id().to_string();
    key(&view, Key::Tab);
    slint::platform::update_timers_and_animations();
    assert_eq!(
        on(&view),
        format!("conversation:{}", rows[2].handle),
        "Tab: row 3"
    );

    key(&view, Key::Backtab);
    slint::platform::update_timers_and_animations();
    assert_eq!(
        on(&view),
        format!("conversation:{}", rows[1].handle),
        "Backtab: row 2"
    );
    key(&view, Key::Backtab);
    slint::platform::update_timers_and_animations();
    assert_eq!(
        on(&view),
        format!("conversation:{}", rows[0].handle),
        "Backtab: row 1"
    );

    // Wide, with the row below the focused one open and so selected: its
    // fill is `primary-container`, as opaque as the others. Row 2 of the
    // list is the newest of the three single peers'.
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1000.0, 800.0));
    view.select(ConversationKey::Direct {
        peer: peers[2].clone(),
        endpoint: Some(human()),
    });
    drop(view.take_events(&model));
    view.render(&model);
    slint::platform::update_timers_and_animations();
    let rows: Vec<_> = view.window().get_conversations().iter().collect();
    assert!(rows[1].selected, "the premise: row 2 is the open one");
    tab_to_row(&view, rows[0].handle);
    view.render(&model);
    slint::platform::update_timers_and_animations();
    assert_whole_ring(
        &view,
        rows[0].title.as_str(),
        0,
        "wide, the row below selected",
    );

    // A message in a run, with its next bubble 2 px below. The ring is read
    // around the bubble's own element.
    view.select(ConversationKey::Direct {
        peer: talker.clone(),
        endpoint: Some(human()),
    });
    drop(view.take_events(&model));
    view.render(&model);
    slint::platform::update_timers_and_animations();
    let messages: Vec<_> = view.window().get_messages().iter().collect();
    assert_eq!(messages.len(), 3, "the premise: three messages");
    tab_to(&view, "item", messages[0].handle);
    view.render(&model);
    slint::platform::update_timers_and_animations();
    assert_whole_ring(&view, messages[0].label.as_str(), 0, "a message of a run");
}

/// A logical length on the window, in physical pixels of the snapshot.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a place on the window: never negative, and far under u32's range"
)]
fn physical(v: f32, scale: f32) -> usize {
    assert!(v >= 0.0, "on the window");
    (v * scale).floor() as usize
}
