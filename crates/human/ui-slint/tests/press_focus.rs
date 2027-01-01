// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A press and the focus ring (design/2026-10-16-android-look.md
//! section 7): a press moves focus only onto a text field, and on
//! Android a touch ends keyboard mode, so the ring is hidden until the
//! next Tab or arrow, without moving focus. Pointer events and touch
//! points dispatched to the window after a Tab, through the toolkit's own
//! routing, on a phone-sized window.
//!
//! What this proves: routing -- where focus is, whether the window took
//! a press, and `FocusMode.keyboard` -- on the testing backend, with
//! `FocusMode.touch-ends-keyboard` set by the test as Android's
//! `View::new` sets it. NOT proved: a device's event stream, and the
//! desktop's winit filter, which the testing backend never calls
//! (`only_a_press_ends_keyboard_mode` in lib.rs, desktop-e2e `ring.rs`).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use i_slint_core::input::TouchPhase;
use i_slint_core::platform::InternalEvent;
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{Origin, Received};
use interweave_human_core::RowId;
use interweave_human_ui_model::{ConversationKey, Intent, RuntimeHost, UiModel};
use interweave_human_ui_slint::{FocusMode, View, ViewEvent};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportIdentity};
use slint::platform::{Key, PointerEventButton, WindowEvent, WindowEventDispatchResult};
use slint::{ComponentHandle as _, LogicalPosition};

fn peer() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer id")
}

fn human() -> EndpointId {
    endpoint_id("human")
}

fn direct(peer: &TransportIdentity) -> ConversationKey {
    ConversationKey::Direct {
        peer: peer.clone(),
        endpoint: Some(human()),
    }
}

fn received(model: &mut UiModel, row: i64, from: &TransportIdentity, text: &str) {
    model.received(Received {
        row: RowId::from_stored(row),
        origin: Origin::Direct {
            peer: from.clone(),
            endpoint: human(),
        },
        envelope: HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{:032x}", 1_000 + row),
            text: text.to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: u64::try_from(row).expect("positive"),
    });
}

/// A phone-sized window with focus over Chats with two conversations,
/// `android` as Android's `View::new` leaves `touch-ends-keyboard`.
fn phone(android: bool) -> (View, UiModel, TransportIdentity) {
    common::init_platform_once();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 800.0));
    common::phone_text(view.window().window());
    view.set_window_focused(true);
    view.window()
        .global::<FocusMode<'_>>()
        .set_touch_ends_keyboard(android);
    let mut model = UiModel::new();
    let (alice, bob) = (peer(), peer());
    received(&mut model, 1, &alice, "Hello");
    received(&mut model, 2, &bob, "Hi");
    turn(&mut view, &mut model);
    (view, model, alice)
}

/// The root's loop, as app-core's model side runs it.
fn turn(view: &mut View, model: &mut UiModel) -> Vec<Intent> {
    let mut out = Vec::new();
    loop {
        let events = view.take_events(model);
        if events.is_empty() {
            break;
        }
        for event in events {
            match event {
                ViewEvent::Intent(Intent::MarkRead(row)) => model.read(row),
                ViewEvent::Intent(intent) => out.push(intent),
                ViewEvent::DraftChanged { key, draft } => model.draft_changed(key, draft),
                _ => {}
            }
        }
    }
    view.render(model);
    settle();
    out
}

fn settle() {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(16));
    slint::platform::update_timers_and_animations();
}

fn keyboard(view: &View) -> bool {
    view.window().global::<FocusMode<'_>>().get_keyboard()
}

fn tab(view: &mut View, model: &mut UiModel) {
    let text: slint::SharedString = Key::Tab.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
    turn(view, model);
}

/// Where the one drawn ring is: focus, while the ring is shown.
fn ring(view: &View) -> Option<(f32, f32)> {
    common::shown_ring(view.window()).map(|r| {
        let at = r.absolute_position();
        (at.x, at.y)
    })
}

/// Tab until a ring is drawn on a stop other than the Chats heading,
/// which the tests press, and say where: a press on the stop that holds
/// focus would keep it there whatever the press did.
fn tab_to_a_stop(view: &mut View, model: &mut UiModel) -> (f32, f32) {
    for _ in 0..8 {
        tab(view, model);
        if view.window().get_focus_id() == "conversations-heading" {
            continue;
        }
        if let Some(at) = ring(view) {
            return at;
        }
    }
    panic!("no Tab drew a ring off the heading");
}

/// The Chats heading: a focus stop that takes no focus on a press.
fn heading(view: &View) -> ElementHandle {
    let label = view.window().get_conversations_heading();
    ElementHandle::find_by_accessible_label(view.window(), label.as_str())
        .find(|e| e.accessible_role() == Some(AccessibleRole::Text))
        .expect("the Chats heading")
}

fn centre(e: &ElementHandle) -> LogicalPosition {
    let (at, size) = (e.absolute_position(), e.size());
    LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn touch(view: &View, phase: TouchPhase, at: LogicalPosition) {
    view.window()
        .window()
        .dispatch_event(WindowEvent::internal(InternalEvent::Touch {
            id: 0,
            position: i_slint_core::lengths::LogicalPoint::new(at.x, at.y),
            phase,
            // No sample time: the runtime takes the current animation tick, as for a mouse event.
            event_time: None,
            history: i_slint_core::input::TouchHistory::default(),
        }));
}

/// Where a Tab from the first stop goes, in a window no press reached.
fn next_after_first_stop() -> (f32, f32) {
    let (mut view, mut model, _) = phone(false);
    tab_to_a_stop(&mut view, &mut model);
    tab(&mut view, &mut model);
    ring(&view).expect("a ring")
}

/// A mouse press on a heading after a Tab, on the desktop's path: the
/// press is the heading's -- the window takes it, so it reaches nothing
/// behind (the stop's own `TouchArea`), and that ends keyboard mode at
/// the press -- and focus stays where the person was: the next Tab goes
/// on from there. Mutation: the heading's `TouchArea` taken off (the
/// window takes no press). Its `focus-on-click: false` taken off alone
/// fails no test here, as the `TouchArea` takes the press before the
/// scope would: that line is compile.rs
/// `no_focus_scope_takes_focus_on_a_press`'.
#[test]
fn a_press_on_a_stop_that_takes_no_focus_is_still_its_own() {
    let (mut view, mut model, _) = phone(false);
    tab_to_a_stop(&mut view, &mut model);
    let position = centre(&heading(&view));
    let button = PointerEventButton::Left;
    let window = view.window().window();
    let taken = window
        .dispatch_event_with_result(WindowEvent::PointerPressed { position, button })
        .expect("dispatched");
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    turn(&mut view, &mut model);
    assert_eq!(
        taken,
        WindowEventDispatchResult::Accepted,
        "the heading took it"
    );
    assert!(!keyboard(&view), "the press ended keyboard mode");
    assert_ne!(view.window().get_focus_id(), "conversations-heading");
    tab(&mut view, &mut model);
    assert_eq!(
        ring(&view),
        Some(next_after_first_stop()),
        "Tab went on from there"
    );
}

/// On Android a touch on a heading after a Tab hides the ring at the
/// touch, as the heading's own `TouchArea` ends keyboard mode, and moves
/// no focus: the next Tab draws the ring where a Tab from the first stop
/// goes. Mutation: as above.
#[test]
fn a_touch_on_a_heading_hides_the_ring_and_moves_no_focus() {
    let (mut view, mut model, _) = phone(true);
    tab_to_a_stop(&mut view, &mut model);
    assert!(keyboard(&view), "control: a Tab drew the ring");
    let position = centre(&heading(&view));
    touch(&view, TouchPhase::Started, position);
    turn(&mut view, &mut model);
    assert!(!keyboard(&view), "the touch ended keyboard mode");
    touch(&view, TouchPhase::Ended, position);
    turn(&mut view, &mut model);
    assert_eq!(ring(&view), None);
    assert_ne!(view.window().get_focus_id(), "conversations-heading");
    tab(&mut view, &mut model);
    assert_eq!(
        ring(&view),
        Some(next_after_first_stop()),
        "Tab went on from there"
    );
}

/// On Android a touch on a text field after a Tab gives it focus and
/// hides the ring as the finger lifts -- not while it is down, as the
/// field takes the press and no element's callback runs for it; the
/// window's `KeyboardScope` sees the touch end. Mutation: the
/// `changed has-hover` in `KeyboardScope` taken off (the ring stays).
#[test]
fn a_touch_on_a_text_field_takes_focus_and_hides_the_ring_as_it_lifts() {
    let (mut view, mut model, alice) = phone(true);
    view.select(direct(&alice));
    turn(&mut view, &mut model);
    let at = tab_to_a_stop(&mut view, &mut model);
    assert_ne!(
        view.window().get_focus_id(),
        "composer",
        "control: elsewhere"
    );
    let composer = ElementHandle::find_by_accessible_label(
        view.window(),
        interweave_human_ui_model::placeholder_en::text(
            interweave_human_ui_model::UiText::Composer,
        ),
    )
    .find(|e| e.accessible_role() == Some(AccessibleRole::TextInput))
    .expect("the composer");
    let position = centre(&composer);
    touch(&view, TouchPhase::Started, position);
    turn(&mut view, &mut model);
    assert!(keyboard(&view), "while the finger is down");
    assert_ne!(ring(&view), None, "the ring is still drawn: {at:?}");
    touch(&view, TouchPhase::Ended, position);
    turn(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id(), "composer");
    assert!(!keyboard(&view), "the lift hid the ring");
}

/// On Android a touch the system cancels after a Tab hides the ring once
/// the cancel is processed, and moves no focus: `TouchState::process_ended`
/// pushes the same Released and Exit for a cancel as for a lift, so the
/// window's `KeyboardScope` sees `has-hover` fall. The touch lands where
/// nothing takes the press (the control: the ring is still drawn while
/// the finger is down), so only the cancel can end keyboard mode.
/// Mutation: `KeyboardScope`'s `changed has-hover` emptied (the ring
/// stays).
#[test]
fn a_cancelled_touch_hides_the_ring_and_moves_no_focus() {
    let (mut view, mut model, _) = phone(true);
    tab_to_a_stop(&mut view, &mut model);
    assert!(keyboard(&view), "control: a Tab drew the ring");
    let focus = view.window().get_focus_id();
    let position = LogicalPosition::new(195.0, 790.0);
    touch(&view, TouchPhase::Started, position);
    turn(&mut view, &mut model);
    assert!(keyboard(&view), "control: nothing took the press");
    touch(&view, TouchPhase::Cancelled, position);
    turn(&mut view, &mut model);
    assert!(!keyboard(&view), "the cancel ended keyboard mode");
    assert_eq!(ring(&view), None);
    assert_eq!(view.window().get_focus_id(), focus, "focus did not move");
    tab(&mut view, &mut model);
    assert_eq!(
        ring(&view),
        Some(next_after_first_stop()),
        "Tab went on from where focus was"
    );
}

/// A pointer that only hovers hides no ring, on Android or on the
/// desktop's path. Mutation: `KeyboardScope` ending keyboard mode as
/// `has-hover` rises rather than falls.
#[test]
fn a_hover_hides_no_ring() {
    for android in [false, true] {
        let (mut view, mut model, _) = phone(android);
        let at = tab_to_a_stop(&mut view, &mut model);
        let position = centre(&heading(&view));
        for dx in [0.0, 10.0, 20.0] {
            view.window()
                .window()
                .dispatch_event(WindowEvent::PointerMoved {
                    position: LogicalPosition::new(position.x + dx, position.y),
                });
            turn(&mut view, &mut model);
        }
        assert!(keyboard(&view), "android {android}: the ring stays");
        assert_eq!(ring(&view), Some(at), "android {android}");
    }
}

/// On the desktop's path the window's touch area is off: a cursor that
/// hovers and then leaves the window, which lowers an enabled area's
/// `has-hover`, hides no ring. Mutation: the area's `enabled` bound to
/// `true`.
#[test]
fn off_android_a_cursor_leaving_the_window_hides_no_ring() {
    let (mut view, mut model, _) = phone(false);
    let at = tab_to_a_stop(&mut view, &mut model);
    let position = centre(&heading(&view));
    view.window()
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    turn(&mut view, &mut model);
    view.window()
        .window()
        .dispatch_event(WindowEvent::PointerExited);
    turn(&mut view, &mut model);
    assert!(keyboard(&view), "the ring stays");
    assert_eq!(ring(&view), Some(at));
}
