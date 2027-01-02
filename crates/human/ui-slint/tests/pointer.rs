// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A touch on a row as the window delivers it: pointer events dispatched
//! to the window, through Slint's own `SwipeGestureHandler`, list and
//! touch areas, rather than the row's callbacks invoked directly
//! (`design/2026-10-16-message-swipe.md` §3, §4 and §10).
//!
//! What this proves beyond `swipe.rs`: which callbacks the toolkit makes
//! for a drag a row does not offer, and that a drag never reaches a
//! control as a tap. NOT proved: a device's event timing, the system's
//! slop or what the screen reader reads.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use interweave_test_support::endpoint_keys::endpoint_id;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use interweave_human_chat_protocol::Card;
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{Origin, Received};
use interweave_human_core::RowId;
use interweave_human_ui_model::{
    CardOutcome, ContactRef, ContactView, ConversationKey, Intent, KeyView, Proposal,
    ProposalContext, RouteView, RuntimeHost, UiModel, UiText, ValueChanges, placeholder_en,
};
use interweave_human_ui_slint::{TouchSettings, View, ViewEvent};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::{EndpointId, TransportIdentity};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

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

/// A message from `from`, unread.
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

/// A phone-sized window with focus, so a conversation on screen is read.
fn phone() -> View {
    i_slint_backend_testing::init_no_event_loop();
    let view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 800.0));
    common::phone_text(view.window().window());
    view.set_window_focused(true);
    view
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
                ViewEvent::Intent(Intent::Hide(item)) => model.hide(item),
                ViewEvent::Intent(Intent::HideConversation(key)) => model.hide_conversation(&key),
                ViewEvent::Intent(intent) => out.push(intent),
                ViewEvent::Undo(id) => out.extend(model.undo(id)),
                ViewEvent::SnackbarClosed(id) => model.snackbar_closed(id),
                ViewEvent::IdentifierCopied(key) => model.identifier_copied(key),
                ViewEvent::MessageCopied(key) => model.message_copied(key),
                ViewEvent::DraftChanged { key, draft } => model.draft_changed(key, draft),
                ViewEvent::Trust(_)
                | ViewEvent::Peers(_)
                | ViewEvent::Connect(_)
                | ViewEvent::Channels(_)
                | ViewEvent::Move(_) => {}
            }
        }
    }
    view.render(model);
    tick(0);
    out
}

/// Let `ms` pass, timers included: a press inside the list reaches the
/// row only after the toolkit's forwarding delay.
fn tick(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
}

/// The centre of the conversation row titled as row `index` is.
fn conversation_centre(view: &View, index: usize) -> (f32, f32) {
    let title = view
        .window()
        .get_conversations()
        .row_data(index)
        .expect("a row")
        .title;
    let found: Vec<ElementHandle> =
        ElementHandle::find_by_accessible_label(view.window(), title.as_str()).collect();
    let row = found.first().expect("the row is drawn");
    let (at, size) = (row.absolute_position(), row.size());
    (at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn event(view: &View, event: WindowEvent) {
    view.window().window().dispatch_event(event);
}

/// A finger down at `from`, moved by `dx` in 10 dp steps 16 ms apart,
/// then lifted where it stopped.
fn drag(view: &View, from: (f32, f32), dx: f32) {
    drag_via(view, from, &[dx]);
}

/// A finger down at `from` and held there 120 ms, then moved through each
/// horizontal offset from it in turn, in 10 dp steps 16 ms apart, and
/// lifted where it stopped. The hold outlasts the list's forwarding delay
/// (about 100 ms), so the control under the finger sees every move: moves
/// before the press reaches it are never seen.
fn drag_via(view: &View, from: (f32, f32), offsets: &[f32]) {
    let position = |dx: f32| LogicalPosition::new(from.0 + dx, from.1);
    event(
        view,
        WindowEvent::PointerPressed {
            position: position(0.0),
            button: PointerEventButton::Left,
        },
    );
    tick(120);
    let mut was = 0.0;
    for &to in offsets {
        let steps = ((to - was).abs() / 10.0).ceil();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        for i in 1..=steps as u32 {
            tick(16);
            #[allow(clippy::cast_precision_loss)]
            let dx = was + (to - was) * (i as f32 / steps);
            event(
                view,
                WindowEvent::PointerMoved {
                    position: position(dx),
                },
            );
        }
        was = to;
    }
    tick(16);
    event(
        view,
        WindowEvent::PointerReleased {
            position: position(was),
            button: PointerEventButton::Left,
        },
    );
    tick(16);
}

/// A finger down and up at `at`, as a tap.
fn tap(view: &View, at: (f32, f32)) {
    let position = LogicalPosition::new(at.0, at.1);
    event(
        view,
        WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        },
    );
    tick(50);
    event(
        view,
        WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        },
    );
    tick(16);
}

/// Item 17: a drag on a Chats row that offers no swipe is not a tap. It
/// neither opens the conversation nor reads it. The control is a tap on
/// the same row, which does both.
#[test]
fn a_drag_on_a_conversation_row_offering_no_swipe_opens_and_reads_nothing() {
    let mut view = phone();
    let mut model = UiModel::new();
    let alice = peer();
    received(&mut model, 1, &alice, "unread, so the row does not move");
    let _ = turn(&mut view, &mut model);
    assert!(view.window().get_list_shown(), "the list is on screen");
    let centre = conversation_centre(&view, 0);

    for dx in [-150.0, 150.0] {
        drag(&view, centre, dx);
        let raised = turn(&mut view, &mut model);
        assert!(raised.is_empty(), "a {dx} drag raised {raised:?}");
        assert!(view.window().get_list_shown(), "a {dx} drag opened it");
    }

    tap(&view, centre);
    let raised = turn(&mut view, &mut model);
    assert!(!view.window().get_list_shown(), "the tap opens it");
    assert_eq!(raised, vec![Intent::MarkRead(RowId::from_stored(1))]);
    let _ = direct(&alice);
}

/// The point on message row `index` a finger lands on away from its
/// controls: the author's name, at the row's top.
fn message_text_at(view: &View, index: usize) -> (f32, f32) {
    let label = view
        .window()
        .get_messages()
        .row_data(index)
        .expect("a row")
        .label;
    let found: Vec<ElementHandle> =
        ElementHandle::find_by_accessible_label(view.window(), label.as_str()).collect();
    let row = found.first().expect("the row is drawn");
    let at = row.absolute_position();
    (250.0, at.y + 10.0)
}

/// Item 5: on a kept row, a right drag (which it does not offer) leaves
/// the next left drag, from the same point, tracking and committing its
/// Unkeep.
#[test]
fn a_drag_a_row_does_not_offer_leaves_the_next_drag_its_own() {
    let mut view = phone();
    let mut model = UiModel::new();
    let alice = peer();
    received(&mut model, 1, &alice, "kept");
    model.read(RowId::from_stored(1));
    let key = direct(&alice);
    view.select(key.clone());
    let _ = turn(&mut view, &mut model);
    let item = model.messages(&key)[0].key;
    model.kept(item, RowId::from_stored(10));
    let _ = turn(&mut view, &mut model);
    let at = message_text_at(&view, 0);

    drag(&view, at, 120.0);
    let raised = turn(&mut view, &mut model);
    assert!(raised.is_empty(), "right offers nothing: {raised:?}");
    drag(&view, at, -200.0);
    let raised = turn(&mut view, &mut model);
    assert!(
        matches!(raised.as_slice(), [Intent::Unkeep(_)]),
        "the left drag after it: {raised:?}"
    );
}

/// The centre of the control labelled `label`, which must be drawn once.
fn control_centre(view: &View, label: &str) -> (f32, f32) {
    let found: Vec<ElementHandle> =
        ElementHandle::find_by_accessible_label(view.window(), label).collect();
    assert_eq!(found.len(), 1, "one {label}");
    let (at, size) = (found[0].absolute_position(), found[0].size());
    (at.x + size.width / 2.0, at.y + size.height / 2.0)
}

/// Open message row `index`'s menu as a screen reader does, by the row's
/// default action.
fn open_menu(view: &View, index: usize) {
    let label = view
        .window()
        .get_messages()
        .row_data(index)
        .expect("a row")
        .label;
    i_slint_backend_testing::ElementQuery::from_root(view.window())
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().as_deref() == Some(label.as_str()))
        .expect("the row's item")
        .invoke_accessible_default_action();
    tick(2);
}

/// A kept row, read, in a phone-sized view: it offers Unkeep.
fn kept_row() -> (View, UiModel) {
    let mut view = phone();
    let mut model = UiModel::new();
    let alice = peer();
    received(&mut model, 1, &alice, "kept");
    model.read(RowId::from_stored(1));
    let key = direct(&alice);
    view.select(key.clone());
    let _ = turn(&mut view, &mut model);
    let item = model.messages(&key)[0].key;
    model.kept(item, RowId::from_stored(10));
    let _ = turn(&mut view, &mut model);
    (view, model)
}

/// §4 (revised for #304 F2): a press held within the slop for the
/// platform's long-press time opens the row's menu; a press that passed
/// the slop first never does, however long it is held; neither raises an
/// intent. The menu opens with one haptic tick.
#[test]
fn a_press_held_within_the_slop_opens_the_rows_menu_and_one_past_it_never_does() {
    let (mut view, mut model) = kept_row();
    view.set_touch_settings(TouchSettings {
        long_press_ms: 400,
        ..TouchSettings::default()
    });
    let ticks = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = std::rc::Rc::clone(&ticks);
    view.on_haptic(move || counted.set(counted.get() + 1));
    let at = message_text_at(&view, 0);
    let handle = view
        .window()
        .get_messages()
        .row_data(0)
        .expect("a row")
        .handle;
    let press = |view: &View, moved: f32, hold: u64| {
        let position = |dx: f32| LogicalPosition::new(at.0 + dx, at.1);
        event(
            view,
            WindowEvent::PointerPressed {
                position: position(0.0),
                button: PointerEventButton::Left,
            },
        );
        tick(120);
        if moved != 0.0 {
            event(
                view,
                WindowEvent::PointerMoved {
                    position: position(moved),
                },
            );
        }
        tick(hold);
        let opened = view.window().get_row_menu();
        event(
            view,
            WindowEvent::PointerReleased {
                position: position(moved),
                button: PointerEventButton::Left,
            },
        );
        tick(16);
        opened
    };
    assert_eq!(
        press(&view, 0.0, 200),
        -1,
        "control: under the long-press time"
    );
    assert_eq!(
        press(&view, 0.0, 400),
        handle,
        "held within the slop: its menu"
    );
    assert_eq!(ticks.get(), 1, "one haptic tick as it opens");
    view.window().invoke_close_row_menu();
    // To the right, which a kept row does not offer, so no swipe takes it.
    assert_eq!(press(&view, 30.0, 800), -1, "past the slop first: never");
    assert!(turn(&mut view, &mut model).is_empty());
}

/// §7: a secondary click on a bubble opens its menu at once.
#[test]
fn a_secondary_click_opens_the_rows_menu() {
    let (view, _) = kept_row();
    let at = message_text_at(&view, 0);
    let handle = view
        .window()
        .get_messages()
        .row_data(0)
        .expect("a row")
        .handle;
    let position = LogicalPosition::new(at.0, at.1);
    event(
        &view,
        WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Right,
        },
    );
    tick(16);
    event(
        &view,
        WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Right,
        },
    );
    tick(16);
    assert_eq!(view.window().get_row_menu(), handle);
}

/// §4: a drag that starts on an item of an open menu presses nothing,
/// even released over it; a tap on it presses it.
#[test]
fn a_drag_from_a_menu_item_never_presses_it_and_a_tap_does() {
    let (mut view, mut model) = kept_row();
    open_menu(&view, 0);
    let unkeep = placeholder_en::text(UiText::Unkeep);
    let on = control_centre(&view, unkeep);

    // 30 is past the slop and still over the item.
    drag(&view, on, 30.0);
    assert_eq!(control_centre(&view, unkeep), on, "the menu stayed");
    let raised = turn(&mut view, &mut model);
    assert!(raised.is_empty(), "a right drag from {unkeep}: {raised:?}");

    // Out past the slop and back: the press did not stay within it.
    drag_via(&view, on, &[30.0, 0.0]);
    let raised = turn(&mut view, &mut model);
    assert!(raised.is_empty(), "out and back on {unkeep}: {raised:?}");

    tap(&view, on);
    let raised = turn(&mut view, &mut model);
    assert!(
        matches!(raised.as_slice(), [Intent::Unkeep(_)]),
        "a tap on {unkeep}: {raised:?}"
    );
}

/// The tap's slop is the platform's, as the swipe's is: with a slop of 40
/// a 30 dp wander is still the menu item's tap.
#[test]
fn a_taps_slop_is_the_platforms() {
    let (mut view, mut model) = kept_row();
    view.set_touch_settings(TouchSettings {
        slop: 40.0,
        ..TouchSettings::default()
    });
    open_menu(&view, 0);
    let unkeep = placeholder_en::text(UiText::Unkeep);
    drag_via(&view, control_centre(&view, unkeep), &[30.0, 0.0]);
    let raised = turn(&mut view, &mut model);
    assert!(
        matches!(raised.as_slice(), [Intent::Unkeep(_)]),
        "within a 40 slop: {raised:?}"
    );
}

/// #304 F5: the focus ring is for keyboard focus only. A tap that opens
/// the conversation's menu, whose first item then takes focus, draws no
/// ring; a Tab draws one; a tap clears it again.
#[test]
fn the_focus_ring_shows_for_the_keyboard_never_for_a_tap() {
    let (view, _) = kept_row();
    let rings = |view: &View| {
        i_slint_backend_testing::ElementQuery::from_root(view.window())
            .find_all()
            .into_iter()
            .filter(|e| e.type_name().as_deref() == Some("FocusRing"))
            .filter(|r| r.computed_opacity() > 0.0)
            .count()
    };
    tap(
        &view,
        control_centre(&view, placeholder_en::text(UiText::MoreOptions)),
    );
    tick(10);
    tick(10);
    assert!(view.window().get_menu_open(), "control: the tap opened it");
    assert!(
        !view.window().get_focus_id().is_empty(),
        "control: focus moved"
    );
    assert_eq!(rings(&view), 0, "a tap draws no ring");
    let key: slint::SharedString = slint::platform::Key::Tab.into();
    event(&view, WindowEvent::KeyPressed { text: key.clone() });
    event(&view, WindowEvent::KeyReleased { text: key });
    tick(10);
    assert_eq!(rings(&view), 1, "a Tab draws one");
    tap(&view, message_text_at(&view, 0));
    tick(10);
    assert_eq!(rings(&view), 0, "a tap clears it");
}

/// A card from `from`, judged under `context`, its name its row's so
/// each heading is its own.
fn proposal(model: &mut UiModel, row: i64, from: &TransportIdentity, context: ProposalContext) {
    model.card_received(Proposal {
        row: RowId::from_stored(row),
        peer: from.clone(),
        endpoint: human(),
        card: Card {
            app_message_id: format!("{:032x}", 2_000 + row),
            name: format!("Ada {row}"),
            surname: None,
            photo: None,
            identity_key: [1; 32],
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: u64::try_from(row).expect("positive"),
        context,
    });
}

fn judged(updates: Option<&str>, same_name: bool, changes_nothing: bool) -> ProposalContext {
    let named = |id: &str| ContactRef {
        contact_id: id.to_owned(),
        name: "Ada".to_owned(),
    };
    ProposalContext {
        updates: updates.map(named),
        shares_node: Vec::new(),
        same_name: if same_name {
            vec![named("d")]
        } else {
            Vec::new()
        },
        key_matches: Vec::new(),
        key: KeyView::New,
        fingerprint: "0123456789abcdef".to_owned(),
        changes_nothing,
        values: ValueChanges::default(),
    }
}

/// A card's answers among what a turn raised; showing it reads it too.
fn answers(raised: Vec<Intent>) -> Vec<Intent> {
    raised
        .into_iter()
        .filter(|i| matches!(i, Intent::AcceptCard(_) | Intent::DeclineCard(_)))
        .collect()
}

/// The centre of proposal `index`'s heading.
fn proposal_heading_at(view: &View, index: usize) -> (f32, f32) {
    let heading = view
        .window()
        .get_proposals()
        .row_data(index)
        .expect("a proposal")
        .heading;
    let found: Vec<ElementHandle> =
        ElementHandle::find_by_accessible_label(view.window(), heading.as_str()).collect();
    let text = found.first().expect("the heading is drawn");
    let (at, size) = (text.absolute_position(), text.size());
    (at.x + size.width / 2.0, at.y + size.height / 2.0)
}

/// Contact-cards design section 5.4.4, through the toolkit's handler: a
/// proposal's right swipe raises its Accept and its left swipe its
/// Decline, the same intents its buttons raise; a row warned of a
/// clashing name (case D here) raises nothing to the right, and case S
/// moves neither way. Which way a case offers
/// is the model's (`ProposalItem::swipe`, its own test); this holds the
/// view to it. Mutations: the view not registering the row's swipe; the
/// directions swapped in `Swipeable::toward`; the message or conversation
/// render dropping the proposals' swipe keys with its own.
#[test]
fn a_proposal_swipes_to_accept_and_decline_as_its_case_offers() {
    let mut view = phone();
    let mut model = UiModel::new();
    let cases = [
        ("N", judged(None, false, false), true, true),
        ("D", judged(None, true, false), false, true),
        ("S", judged(Some("c1"), false, true), false, false),
    ];
    for (n, (case, context, accepts, declines)) in (1_i64..).zip(cases) {
        // Each case its own conversation, a message above its card.
        let from = peer();
        let row = RowId::from_stored(n);
        proposal(&mut model, n, &from, context);
        received(&mut model, 10 + n, &from, "hello");
        view.select(direct(&from));
        let _ = turn(&mut view, &mut model);
        let at = proposal_heading_at(&view, 0);

        drag(&view, at, 180.0);
        let raised = answers(turn(&mut view, &mut model));
        let accept = if accepts {
            vec![Intent::AcceptCard(row)]
        } else {
            Vec::new()
        };
        assert_eq!(raised, accept, "case {case}, right");
        // The row springs back before the next touch.
        tick(300);
        slint::platform::update_timers_and_animations();
        let at = proposal_heading_at(&view, 0);
        drag(&view, at, -180.0);
        let raised = answers(turn(&mut view, &mut model));
        let decline = if declines {
            vec![Intent::DeclineCard(row)]
        } else {
            Vec::new()
        };
        assert_eq!(raised, decline, "case {case}, left");
    }
}

/// Message-swipe section 7, which contact-cards 5.4.4 takes for the
/// proposal row: a touch swipe leaves focus where it was. An Accept by
/// its button sends focus to the confirmation row (tests/cards.rs); one
/// by swipe, with focus outside the row, does not. Mutation: a swiped
/// answer claiming focus as the button's does.
#[test]
fn an_accept_by_swipe_leaves_focus_where_it_was() {
    let mut view = phone();
    let mut model = UiModel::new();
    let alice = peer();
    proposal(&mut model, 1, &alice, judged(None, false, false));
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    view.window().set_focus_id("composer".into());

    drag(&view, proposal_heading_at(&view, 0), 180.0);
    let raised = answers(turn(&mut view, &mut model));
    assert_eq!(raised, vec![Intent::AcceptCard(RowId::from_stored(1))]);
    model.card_resolved(
        RowId::from_stored(1),
        CardOutcome::Accepted {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
            created: true,
            photo_dropped: false,
            photo_removed: false,
        },
    );
    model.contacts_listed(vec![ContactView {
        contact_id: "c1".to_owned(),
        name: "Ada 1".to_owned(),
        name_from_card: true,
        name_at: Some(1),
        photo_from_card: None,
        photo_at: None,
        photo: None,
        routes: vec![RouteView {
            peer: alice.clone(),
            endpoint: human(),
            fingerprint: None,
        }],
    }]);
    let _ = turn(&mut view, &mut model);
    assert_eq!(
        view.window().get_proposals().row_count(),
        1,
        "its confirmation"
    );
    tick(16);
    slint::platform::update_timers_and_animations();
    assert!(
        !view.window().get_focus_target().starts_with("answer:"),
        "focus asked for {:?}",
        view.window().get_focus_target()
    );
}

/// The labels of the open menu's entries, in order.
fn menu_items(view: &View) -> Vec<String> {
    ElementHandle::find_by_element_type_name(view.window(), "MenuItem")
        .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
        .collect()
}

/// A press on `at` held `hold` ms, moved `moved` px first; whether the
/// proposal's menu was open before the finger lifted.
fn hold(view: &View, at: (f32, f32), moved: f32, hold: u64, button: PointerEventButton) -> i32 {
    let position = |dx: f32| LogicalPosition::new(at.0 + dx, at.1);
    event(
        view,
        WindowEvent::PointerPressed {
            position: position(0.0),
            button,
        },
    );
    tick(120);
    if moved != 0.0 {
        event(
            view,
            WindowEvent::PointerMoved {
                position: position(moved),
            },
        );
    }
    tick(hold);
    let opened = view.window().get_card_menu();
    event(
        view,
        WindowEvent::PointerReleased {
            position: position(moved),
            button,
        },
    );
    tick(16);
    opened
}

/// Contact-cards design section 5.4.4 with message-swipe section 7's menu:
/// a press on a proposal held within the slop for the long-press time
/// opens its menu with one haptic tick, a press past the slop never does,
/// and a secondary click opens it at once. It holds the answers the row
/// shows under the case's labels -- Accept and Decline, or Close alone --
/// then Copy `PeerId`, and an entry chosen is the row's answer. Mutations:
/// the timer running past the slop; Close's entry drawn beside an Accept
/// in case S; an entry raising the other answer.
#[test]
fn a_proposals_menu_opens_by_long_press_and_holds_its_cases_answers() {
    let mut view = phone();
    view.set_touch_settings(TouchSettings {
        long_press_ms: 400,
        ..TouchSettings::default()
    });
    let ticks = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = std::rc::Rc::clone(&ticks);
    view.on_haptic(move || counted.set(counted.get() + 1));
    let mut model = UiModel::new();
    let alice = peer();
    proposal(&mut model, 1, &alice, judged(None, false, false));
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let at = proposal_heading_at(&view, 0);
    let text = placeholder_en::text;

    assert_eq!(
        hold(&view, at, 0.0, 200, PointerEventButton::Left),
        -1,
        "control: too short"
    );
    assert_eq!(
        hold(&view, at, 0.0, 400, PointerEventButton::Left),
        0,
        "held: its menu"
    );
    assert_eq!(ticks.get(), 1, "one haptic tick as it opens");
    assert_eq!(
        menu_items(&view),
        [
            text(UiText::CardAccept),
            text(UiText::CardDecline),
            text(UiText::CopyPeerId)
        ]
    );
    view.window().invoke_close_card_menu();
    assert_eq!(
        hold(&view, at, 0.0, 16, PointerEventButton::Right),
        0,
        "a secondary click"
    );

    let decline = ElementHandle::find_by_element_type_name(view.window(), "MenuItem")
        .find(|e| e.accessible_label().as_deref() == Some(text(UiText::CardDecline)))
        .expect("Decline's entry");
    decline.invoke_accessible_default_action();
    tick(16);
    assert_eq!(view.window().get_card_menu(), -1, "closed by its choice");
    assert_eq!(
        answers(turn(&mut view, &mut model)),
        vec![Intent::DeclineCard(RowId::from_stored(1))]
    );

    // Case S: Close alone, then Copy `PeerId`.
    let bob = peer();
    proposal(&mut model, 2, &bob, judged(Some("c1"), false, true));
    view.select(direct(&bob));
    let _ = turn(&mut view, &mut model);
    let at = proposal_heading_at(&view, 0);
    // A row that swipes neither way, so no swipe takes the drag from it.
    assert_eq!(
        hold(&view, at, 30.0, 800, PointerEventButton::Left),
        -1,
        "past the slop first: never"
    );
    assert!(answers(turn(&mut view, &mut model)).is_empty());
    assert_eq!(hold(&view, at, 0.0, 400, PointerEventButton::Left), 0);
    assert_eq!(
        menu_items(&view),
        [text(UiText::Close), text(UiText::CopyPeerId)]
    );
}

/// #433 F2 (message-swipe section 7): a proposal's open menu closes once
/// its row moves -- an earlier card gone, which renumbers the rows under
/// it -- so no entry acts on the card now at its place; a card added
/// after it leaves it open. Mutation: the rebuild not closing the menu.
#[test]
fn a_proposals_menu_closes_when_its_row_moves() {
    let mut view = phone();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 1600.0));
    common::phone_text(view.window().window());
    let mut model = UiModel::new();
    let alice = peer();
    proposal(&mut model, 1, &alice, judged(None, false, false));
    proposal(&mut model, 2, &alice, judged(None, false, false));
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let at = proposal_heading_at(&view, 1);
    assert_eq!(
        hold(&view, at, 0.0, 16, PointerEventButton::Right),
        1,
        "its menu"
    );

    proposal(&mut model, 3, &alice, judged(None, false, false));
    let _ = turn(&mut view, &mut model);
    assert_eq!(
        view.window().get_card_menu(),
        1,
        "a card after it: still open"
    );

    model.card_gone(RowId::from_stored(1));
    let _ = turn(&mut view, &mut model);
    assert_eq!(view.window().get_card_menu(), -1, "its row moved: closed");
}

/// Keys pressed and released in order, then released in reverse.
fn chord(view: &View, keys: &[slint::platform::Key]) {
    let window = view.window().window();
    let texts: Vec<slint::SharedString> = keys.iter().map(|k| (*k).into()).collect();
    for text in &texts {
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    }
    for text in texts.iter().rev() {
        window.dispatch_event(WindowEvent::KeyReleased { text: text.clone() });
    }
    tick(2);
}

/// #433 F3, contact-cards design section 5.4.4 with message-swipe
/// section 7: the proposal's menu opens from the keyboard -- the Menu key
/// or Shift+F10 on any of the card's controls -- and a key the card does
/// not take opens nothing. Mutation: the card's key handler dropped.
#[test]
fn a_proposals_menu_opens_from_the_keyboard() {
    use slint::platform::Key;
    let mut view = phone();
    let mut model = UiModel::new();
    let alice = peer();
    proposal(&mut model, 1, &alice, judged(None, false, false));
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let focus_accept = |view: &View| {
        let window = view.window();
        window.set_focus_target("proposal-accept:0".into());
        window.set_focus_seq(window.get_focus_seq() + 1);
        tick(2);
        assert_eq!(window.get_focus_id().as_str(), "proposal-accept:0");
    };
    focus_accept(&view);
    chord(&view, &[Key::Tab]);
    assert_eq!(
        view.window().get_card_menu(),
        -1,
        "control: Tab opens nothing"
    );
    focus_accept(&view);
    chord(&view, &[Key::Menu]);
    assert_eq!(view.window().get_card_menu(), 0, "the Menu key");
    view.window().invoke_close_card_menu();
    focus_accept(&view);
    chord(&view, &[Key::Shift, Key::F10]);
    assert_eq!(view.window().get_card_menu(), 0, "Shift+F10");
}

/// #433 round 3 F1, design section 5.4.4: a swipe is judged again when it
/// is taken. A right swipe released on a row without the same-name warning,
/// whose card is judged again into it before the root takes the swipe,
/// accepts nothing; the button still does. Mutation: the take judging a
/// swipe by the row's buttons alone.
#[test]
fn a_swiped_accept_is_refused_once_the_row_is_warned() {
    let mut view = phone();
    let mut model = UiModel::new();
    let alice = peer();
    proposal(&mut model, 1, &alice, judged(None, false, false));
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);

    drag(&view, proposal_heading_at(&view, 0), 180.0);
    // Judged again before the take, as an update the root applies first.
    let warned = Proposal {
        row: RowId::from_stored(1),
        peer: alice.clone(),
        endpoint: human(),
        card: Card {
            app_message_id: format!("{:032x}", 2_001),
            name: "Ada 1".to_owned(),
            surname: None,
            photo: None,
            identity_key: [1; 32],
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: 1,
        context: judged(None, true, false),
    };
    model.card_judged(warned);
    view.render(&model);
    assert!(
        answers(turn(&mut view, &mut model)).is_empty(),
        "the warned row accepts nothing by swipe"
    );

    // The control: its button still accepts.
    let accept = ElementHandle::find_by_accessible_label(
        view.window(),
        placeholder_en::text(UiText::AcceptAsNew),
    )
    .next()
    .expect("its Accept");
    accept.invoke_accessible_default_action();
    assert_eq!(
        answers(turn(&mut view, &mut model)),
        vec![Intent::AcceptCard(RowId::from_stored(1))]
    );
}

/// A finger down on `from`, held past the list's forwarding delay; each
/// later [`Finger::to`] moves it in 10 dp steps 16 ms apart.
struct Finger {
    from: (f32, f32),
    was: f32,
}

impl Finger {
    fn down(view: &View, from: (f32, f32)) -> Self {
        event(
            view,
            WindowEvent::PointerPressed {
                position: LogicalPosition::new(from.0, from.1),
                button: PointerEventButton::Left,
            },
        );
        tick(120);
        Self { from, was: 0.0 }
    }

    fn to(&mut self, view: &View, dx: f32) {
        let steps = ((dx - self.was).abs() / 10.0).ceil();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        for i in 1..=steps as u32 {
            tick(16);
            #[allow(clippy::cast_precision_loss)]
            let at = self.was + (dx - self.was) * (i as f32 / steps);
            event(
                view,
                WindowEvent::PointerMoved {
                    position: LogicalPosition::new(self.from.0 + at, self.from.1),
                },
            );
        }
        self.was = dx;
    }

    fn up(self, view: &View) {
        tick(16);
        event(
            view,
            WindowEvent::PointerReleased {
                position: LogicalPosition::new(self.from.0 + self.was, self.from.1),
                button: PointerEventButton::Left,
            },
        );
        tick(16);
    }
}

/// Contact-cards design section 5.4.4: when the same-name warning appears
/// during a right drag on a proposal, the drag is cancelled -- the row back
/// at rest at once, as after a release short of the threshold -- and the
/// rest of the touch accepts nothing; a left drag goes on and declines.
/// Mutations: `swipe::reoffered` not called by the render; the proposal
/// rows replaced whole rather than updated in place.
#[test]
fn a_warning_appearing_under_a_right_drag_cancels_it() {
    let mut view = phone();
    let mut model = UiModel::new();
    let alice = peer();
    proposal(&mut model, 1, &alice, judged(None, false, false));
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let judge = |model: &mut UiModel, view: &mut View, warned: bool| {
        model.card_judged(Proposal {
            row: RowId::from_stored(1),
            peer: alice.clone(),
            endpoint: human(),
            card: Card {
                app_message_id: format!("{:032x}", 2_001),
                name: "Ada 1".to_owned(),
                surname: None,
                photo: None,
                identity_key: [1; 32],
                sent_at_ms: None,
                from_endpoint: None,
            },
            received_at: 1,
            context: judged(None, warned, false),
        });
        view.render(model);
        tick(16);
    };

    let mut finger = Finger::down(&view, proposal_heading_at(&view, 0));
    finger.to(&view, 60.0);
    assert!(
        view.window().get_swipe_offset() > 50.0,
        "control: the row follows the finger"
    );
    judge(&mut model, &mut view, true);
    assert_eq!(
        view.window().get_swipe_offset(),
        0.0,
        "back at rest at once"
    );
    assert!(!view.window().get_swipe_tracking());
    finger.to(&view, 220.0);
    assert_eq!(
        view.window().get_swipe_offset(),
        0.0,
        "the rest of the touch does not move it"
    );
    finger.up(&view);
    assert!(
        answers(turn(&mut view, &mut model)).is_empty(),
        "nothing accepted"
    );

    // A left drag, the warning appearing under it: Decline is the same
    // either way.
    judge(&mut model, &mut view, false);
    let mut finger = Finger::down(&view, proposal_heading_at(&view, 0));
    finger.to(&view, -60.0);
    judge(&mut model, &mut view, true);
    assert!(view.window().get_swipe_offset() < -50.0, "still dragging");
    finger.to(&view, -220.0);
    finger.up(&view);
    assert_eq!(
        answers(turn(&mut view, &mut model)),
        vec![Intent::DeclineCard(RowId::from_stored(1))]
    );
}

/// Contact-cards design section 5.4.4 and section 9's focus table: a
/// proposal's menu closed with nothing chosen, or by Copy `PeerId`, puts
/// focus back on the control the key was pressed on; after a long press
/// or a secondary click, on Copy `PeerId`. Mutation: the close always
/// focusing Copy `PeerId`.
#[test]
fn a_proposals_menu_gives_focus_back_where_it_came_from() {
    use slint::platform::Key;
    let mut view = phone();
    let mut model = UiModel::new();
    let alice = peer();
    proposal(&mut model, 1, &alice, judged(None, false, false));
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let focus = |view: &View, key: &str| {
        let window = view.window();
        window.set_focus_target(key.into());
        window.set_focus_seq(window.get_focus_seq() + 1);
        tick(2);
        assert_eq!(window.get_focus_id().as_str(), key);
    };

    focus(&view, "proposal-accept:0");
    chord(&view, &[Key::Menu]);
    assert_eq!(view.window().get_card_menu(), 0);
    chord(&view, &[Key::Escape]);
    tick(2);
    assert_eq!(view.window().get_card_menu(), -1, "closed");
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "proposal-accept:0",
        "back on the control the key was pressed on"
    );

    chord(&view, &[Key::Backtab]);
    assert_eq!(view.window().get_focus_id().as_str(), "proposal-decline:0");
    chord(&view, &[Key::Shift, Key::F10]);
    let copy = ElementHandle::find_by_element_type_name(view.window(), "MenuItem")
        .find(|e| e.accessible_label().as_deref() == Some(placeholder_en::text(UiText::CopyPeerId)))
        .expect("Copy PeerId's entry");
    copy.invoke_accessible_default_action();
    tick(2);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "proposal-decline:0",
        "Copy leaves the row: the same place"
    );

    focus(&view, "proposal-accept:0");
    assert_eq!(
        hold(
            &view,
            proposal_heading_at(&view, 0),
            0.0,
            16,
            PointerEventButton::Right
        ),
        0,
        "a secondary click"
    );
    view.window().invoke_close_card_menu();
    tick(2);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "proposal-copy:0",
        "no key: the row's first control"
    );
}

/// Contact-cards design section 5.4.4, a warned row: a long press that
/// slides onto the menu's Accept and is released there chooses nothing,
/// and the menu stays open; Accept is chosen by a press that starts and
/// ends on it. What holds it is the toolkit's grab -- the press stays
/// the card's touch area, so no menu item sees its release -- and this
/// test is what fails if a change hands that press to the menu.
#[test]
fn a_warned_rows_menu_accepts_by_a_tap_never_by_the_long_press_release() {
    let mut view = phone();
    view.set_touch_settings(TouchSettings {
        long_press_ms: 400,
        ..TouchSettings::default()
    });
    let mut model = UiModel::new();
    let alice = peer();
    proposal(&mut model, 1, &alice, judged(None, true, false));
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let at = proposal_heading_at(&view, 0);
    let accept_item = |view: &View| {
        let item = ElementHandle::find_by_element_type_name(view.window(), "MenuItem")
            .find(|e| {
                e.accessible_label().as_deref() == Some(placeholder_en::text(UiText::AcceptAsNew))
            })
            .expect("the menu's Accept, under the case's label");
        let (p, size) = (item.absolute_position(), item.size());
        (p.x + size.width / 2.0, p.y + size.height / 2.0)
    };

    event(
        &view,
        WindowEvent::PointerPressed {
            position: LogicalPosition::new(at.0, at.1),
            button: PointerEventButton::Left,
        },
    );
    tick(120);
    tick(400);
    assert_eq!(view.window().get_card_menu(), 0, "held: its menu");
    let on = accept_item(&view);
    for f in [0.25_f32, 0.5, 0.75, 1.0] {
        tick(16);
        event(
            &view,
            WindowEvent::PointerMoved {
                position: LogicalPosition::new(at.0 + (on.0 - at.0) * f, at.1 + (on.1 - at.1) * f),
            },
        );
    }
    tick(16);
    event(
        &view,
        WindowEvent::PointerReleased {
            position: LogicalPosition::new(on.0, on.1),
            button: PointerEventButton::Left,
        },
    );
    tick(16);
    assert!(
        answers(turn(&mut view, &mut model)).is_empty(),
        "the long press's release chose nothing"
    );
    assert_eq!(view.window().get_card_menu(), 0, "the menu stays open");

    tap(&view, accept_item(&view));
    assert_eq!(
        answers(turn(&mut view, &mut model)),
        vec![Intent::AcceptCard(RowId::from_stored(1))],
        "control: a tap on Accept"
    );
}

/// A point inside the end-side bubble of the message row whose spoken
/// label starts with `start`: near its top, 40 px in from its end.
fn row_labelled_at(view: &View, start: &str) -> (f32, f32) {
    let item = i_slint_backend_testing::ElementQuery::from_root(view.window())
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().is_some_and(|l| l.starts_with(start)))
        .expect("the row is drawn");
    let (at, size) = (item.absolute_position(), item.size());
    (at.x + size.width - 40.0, at.y + 10.0)
}

/// [`hold`] for a message row: whether its menu was open before the lift.
fn hold_row(view: &View, at: (f32, f32), hold_ms: u64, button: PointerEventButton) -> i32 {
    let position = LogicalPosition::new(at.0, at.1);
    event(view, WindowEvent::PointerPressed { position, button });
    tick(120);
    tick(hold_ms);
    let opened = view.window().get_row_menu();
    event(view, WindowEvent::PointerReleased { position, button });
    tick(16);
    opened
}

/// Contact-cards 5.5 and its item 27: one's own card row opens its menu
/// by a long press with one haptic tick, holding exactly Retry then
/// Cancel; once accepted no opener opens anything and no tick plays.
/// Mutation: the long-press timer running on a row with no menu.
#[test]
fn an_own_card_rows_menu_by_long_press_and_none_once_accepted() {
    use interweave_human_client_api::{ClientEvent, OutboundStatus, OutboundUpdate, SendProblem};
    let mut view = phone();
    view.set_touch_settings(TouchSettings {
        long_press_ms: 400,
        ..TouchSettings::default()
    });
    let ticks = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = std::rc::Rc::clone(&ticks);
    view.on_haptic(move || counted.set(counted.get() + 1));
    let mut model = UiModel::new();
    let alice = peer();
    model.card_queued(
        RowId::from_stored(1),
        direct(&alice),
        format!("{:032x}", 1),
        interweave_human_ui_model::SentCard {
            name: "Ada Lovelace".to_owned(),
            photo: None,
        },
        1,
    );
    let status = |s: OutboundStatus| {
        ClientEvent::Outbound(OutboundUpdate {
            row: RowId::from_stored(1),
            app_message_id: interweave_human_core::AppMessageId::parse(format!("{:032x}", 1))
                .expect("id"),
            status: s,
            last_code: None,
        })
    };
    model.client_event(status(OutboundStatus::NeedsAttention {
        problem: SendProblem::PeerUntrusted,
        may_have_reached: false,
    }));
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let card_line = placeholder_en::text(UiText::CardSentLabel);
    let at = row_labelled_at(&view, card_line);
    let handle = view
        .window()
        .get_messages()
        .row_data(0)
        .expect("a row")
        .handle;
    assert_eq!(
        hold_row(&view, at, 400, PointerEventButton::Left),
        handle,
        "control: held, its menu"
    );
    assert_eq!(ticks.get(), 1, "one tick as it opens");
    assert_eq!(
        menu_items(&view),
        [
            placeholder_en::text(UiText::Retry),
            placeholder_en::text(UiText::Cancel)
        ]
    );
    view.window().invoke_close_row_menu();

    model.client_event(status(OutboundStatus::Accepted { endpoint: human() }));
    let _ = turn(&mut view, &mut model);
    let at = row_labelled_at(&view, card_line);
    assert_eq!(
        hold_row(&view, at, 400, PointerEventButton::Left),
        -1,
        "long press"
    );
    assert_eq!(ticks.get(), 1, "no tick");
    assert_eq!(
        hold_row(&view, at, 16, PointerEventButton::Right),
        -1,
        "secondary click"
    );
}

/// A row's long press opens its menu every time, not only the first: the
/// long-press timer once stopped itself by assigning its own `running`,
/// which drops its binding, so a second long press on the same row opened
/// nothing. Mutation: the timer stopping itself that way again.
#[test]
fn a_second_long_press_on_a_row_opens_its_menu_again() {
    let (view, _model) = kept_row();
    view.set_touch_settings(TouchSettings {
        long_press_ms: 400,
        ..TouchSettings::default()
    });
    let at = message_text_at(&view, 0);
    let handle = view
        .window()
        .get_messages()
        .row_data(0)
        .expect("a row")
        .handle;
    for n in 1..=2 {
        assert_eq!(
            hold_row(&view, at, 400, PointerEventButton::Left),
            handle,
            "long press {n}"
        );
        view.window().invoke_close_row_menu();
        tick(16);
    }
}

/// A proposal's long press opens its menu every time too, for the same
/// reason as a message row's. Mutation: its timer stopping itself by
/// assigning its own `running`.
#[test]
fn a_second_long_press_on_a_proposal_opens_its_menu_again() {
    let mut view = phone();
    view.set_touch_settings(TouchSettings {
        long_press_ms: 400,
        ..TouchSettings::default()
    });
    let mut model = UiModel::new();
    let alice = peer();
    proposal(&mut model, 1, &alice, judged(None, false, false));
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let at = proposal_heading_at(&view, 0);
    for n in 1..=2 {
        assert_eq!(
            hold(&view, at, 0.0, 400, PointerEventButton::Left),
            0,
            "long press {n}"
        );
        view.window().invoke_close_card_menu();
        tick(16);
    }
}

/// j411: a menu's scrim closes it on a tap, and a drag from the scrim
/// past the slop, released on it, closes nothing: a drag is a scroll or
/// a swipe, and the system's cancelled touch (Back's gesture) arrives as
/// such a release. Mutation: a plain `clicked =>` on the `PressArea` of
/// app.slint's `row-menu >= 0` scrim.
#[test]
fn a_drag_across_a_menus_scrim_leaves_it_open_and_a_tap_closes_it() {
    let (mut view, mut model) = kept_row();
    open_menu(&view, 0);
    assert!(
        view.window().get_row_menu() >= 0,
        "control: the menu is open"
    );
    // The top-left corner: no menu item, row or bar control is there.
    let scrim = (6.0, 6.0);
    drag(&view, scrim, 12.0);
    let raised = turn(&mut view, &mut model);
    assert!(raised.is_empty(), "a drag on the scrim: {raised:?}");
    assert!(view.window().get_row_menu() >= 0, "a drag closed the menu");
    tap(&view, scrim);
    let _ = turn(&mut view, &mut model);
    assert!(view.window().get_row_menu() < 0, "a tap closes the menu");
}

/// j411: the composer's box focuses the input on a tap in its margin
/// beside the field, and a drag across it past the slop focuses nothing.
/// Mutation: a plain `clicked =>` on the box's `PressArea`.
#[test]
fn a_drag_across_the_composer_box_focuses_nothing_and_a_tap_does() {
    let (mut view, mut model) = kept_row();
    let input = i_slint_backend_testing::ElementQuery::from_root(view.window())
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::TextInput)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_enabled() == Some(true))
        .expect("the composer's input");
    let (at, size) = (input.absolute_position(), input.size());
    // The box's margin left of the field, 20 px wide: a press 14 px
    // left of the field and a drag of 12 ends 2 px from it.
    let margin = (at.x - 14.0, at.y + size.height / 2.0);
    assert_ne!(view.window().get_focus_id(), "composer", "control");
    drag(&view, margin, 12.0);
    let _ = turn(&mut view, &mut model);
    assert_ne!(
        view.window().get_focus_id(),
        "composer",
        "a drag focused it"
    );
    tap(&view, margin);
    let _ = turn(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id(), "composer", "a tap focuses it");
}
