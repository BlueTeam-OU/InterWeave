// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Back to Chats in a narrow window (`design/2026-10-16-android-look.md`
//! section 5 and section 11 item 24): leaving a conversation for the list
//! puts focus on that conversation's row wherever the list now draws it,
//! scrolled into view, or on the "Conversations" heading when it has no
//! row, whichever control held focus or none.
//!
//! What is proved is the view's half: the focus id the window holds once
//! the root's turn that took the Back has rendered. NOT proved here: that
//! a device draws the ring (the Android build has no accessibility tree,
//! item 24 asks a screenshot), `TalkBack`, and Escape on the desktop, which
//! does not close a conversation in a narrow window yet.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{Origin, Received};
use interweave_human_core::RowId;
use interweave_human_ui_model::{
    ChannelAct, ChannelsInput, ContactView, ConversationKey, Intent, LeaveCounts, LeaveEnding,
    ListedInbound, NewestRow, PageEnd, PageRows, RouteView, RuntimeHost, StoredSummary, Table,
    UiModel, UiText, isolated, placeholder_en,
};
use interweave_human_ui_slint::{View, ViewEvent};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, EndpointId, TransportIdentity};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition, Model as _};

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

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

fn ch(name: &str) -> ChannelId {
    ChannelId::parse(name).expect("valid")
}

fn channel(name: &str) -> ConversationKey {
    ConversationKey::Channel(ch(name))
}

fn envelope(serial: u128, text: &str) -> HumanChatV2 {
    HumanChatV2 {
        v: 2,
        kind: MessageKind::Text,
        app_message_id: format!("{serial:032x}"),
        text: text.to_owned(),
        reply_to: None,
        sent_at_ms: None,
        from_endpoint: None,
    }
}

fn arrival(row: i64, from: &TransportIdentity, at: u64) -> Received {
    Received {
        row: RowId::from_stored(row),
        origin: Origin::Direct {
            peer: from.clone(),
            endpoint: human(),
        },
        envelope: envelope(u128::try_from(row).expect("positive") + 1_000, "text"),
        received_at: at,
    }
}

/// A message from `from`, read, at `row`'s own time.
fn read(model: &mut UiModel, row: i64, from: &TransportIdentity) {
    model.received(arrival(row, from, u64::try_from(row).expect("positive")));
    model.read(RowId::from_stored(row));
}

fn post(row: i64, name: &str, at: u64) -> Received {
    Received {
        row: RowId::from_stored(row),
        origin: Origin::Channel {
            channel: ch(name),
            publisher: peer(),
        },
        envelope: envelope(u128::try_from(row).expect("positive") + 2_000, "a post"),
        received_at: at,
    }
}

thread_local! {
    static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A window `width` wide, shown.
fn view_of(host: RuntimeHost, width: f32) -> View {
    // The platform is set once per thread, and a test may open several
    // windows.
    if !PLATFORM.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let view = View::new(host).expect("a window");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, 800.0));
    view.window().show().expect("shown");
    view
}

/// A phone-wide window, as the Pixel 9a's portrait one.
fn narrow() -> View {
    view_of(RuntimeHost::Daemon, 390.0)
}

fn elapse(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    slint::platform::update_timers_and_animations();
}

/// Time for a focus request's retries to land.
fn settle() {
    for _ in 0..12 {
        elapse(35);
    }
}

/// What the root does of a turn: render, then takes until one comes back
/// empty, then the view's window reports applied to the model, drawn
/// again when they changed what is drawn
/// (`app-core`'s `ModelSide::turn`). The intents the model does not
/// resolve itself are returned.
fn turn(view: &mut View, model: &mut UiModel) -> Vec<Intent> {
    let mut out = Vec::new();
    view.render(model);
    // As the root does, what an event changed is drawn once the takes
    // come back empty and the window's reports are applied, never between
    // them: a Closed report applied first is what drops a left channel's
    // row before the render that places focus.
    let mut unrendered = false;
    loop {
        let events = view.take_events(model);
        if events.is_empty() {
            for event in view.take_window_events() {
                unrendered |= model.window_event(event);
            }
            if std::mem::take(&mut unrendered) {
                view.render(model);
                continue;
            }
            break;
        }
        unrendered = true;
        for event in events {
            match event {
                ViewEvent::Intent(Intent::Hide(item)) => model.hide(item),
                ViewEvent::Intent(Intent::HideConversation(key)) => model.hide_conversation(&key),
                ViewEvent::Intent(Intent::MarkRead(row)) => model.read(row),
                // The share sheet's opening and leaving, as model_side
                // applies them.
                ViewEvent::Intent(Intent::ShareSheetOpened(key)) => model.share_sheet_opened(&key),
                ViewEvent::Intent(Intent::ShareSheetLeft) => model.share_sheet_left(),
                ViewEvent::Intent(intent) => out.push(intent),
                ViewEvent::Undo(id) => out.extend(model.undo(id)),
                ViewEvent::SnackbarClosed(id) => model.snackbar_closed(id),
                ViewEvent::Channels(input) => drop(model.channels_input(input)),
                ViewEvent::IdentifierCopied(key) => model.identifier_copied(key),
                ViewEvent::MessageCopied(key) => model.message_copied(key),
                ViewEvent::DraftChanged { key, draft } => model.draft_changed(key, draft),
                ViewEvent::Trust(_)
                | ViewEvent::Peers(_)
                | ViewEvent::Connect(_)
                | ViewEvent::Move(_) => {}
            }
        }
    }
    // The wake the view asked for at the Back: the root's next turn.
    elapse(1);
    view.render(model);
    settle();
    out
}

fn open(view: &mut View, model: &mut UiModel, key: &ConversationKey) {
    view.select(key.clone());
    let _ = turn(view, model);
    assert!(!view.window().get_list_shown(), "control: the pane shows");
}

fn focus_id(view: &View) -> String {
    view.window().get_focus_id().to_string()
}

fn key(view: &View, key: Key) {
    let text: slint::SharedString = key.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Tab until the focused control's `focus-id` starts with `prefix`.
fn tab_to(view: &View, prefix: &str) -> String {
    for _ in 0..80 {
        key(view, Key::Tab);
        let on = focus_id(view);
        if on.starts_with(prefix) {
            return on;
        }
    }
    panic!("Tab never reached {prefix}");
}

fn labelled(view: &View, label: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(view.window(), label).collect()
}

/// Choose Dismiss from the menu of the first message row that offers it,
/// as a screen reader does.
fn dismiss_first(view: &mut View, model: &mut UiModel) {
    let rows = view.window().get_messages();
    let rows: Vec<_> = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .collect();
    let label = text(UiText::Dismiss);
    let row = rows
        .iter()
        .find(|r| r.actions.iter().any(|a| a.text.as_str() == label))
        .expect("a row offering Dismiss");
    let item = ElementQuery::from_root(view.window())
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().as_deref() == Some(row.label.as_str()))
        .unwrap_or_else(|| {
            let labels: Vec<_> = ElementQuery::from_root(view.window())
                .find_all()
                .iter()
                .filter(|e| e.accessible_label().is_some())
                .map(|e| (e.accessible_label(), e.accessible_role()))
                .collect();
            panic!("the row's item {:?} among {labels:?}", row.label)
        });
    item.invoke_accessible_default_action();
    let entry = ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .find(|e| {
            e.accessible_label().as_deref() == Some(label)
                && e.accessible_description().as_deref() == Some(row.label.as_str())
        })
        .expect("the menu's entry");
    entry.invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    let _ = turn(view, model);
}

/// The back arrow activated by a screen reader: its accessible action,
/// which counts as Enter (look §5) and changes no keyboard mode.
fn activate_back_arrow(view: &View) {
    labelled(view, text(UiText::BackToConversations))[0].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

/// The back arrow tapped by a finger: a pointer down and up at its centre.
fn tap_back_arrow(view: &View) {
    let arrow = labelled(view, text(UiText::BackToConversations))
        .into_iter()
        .next()
        .expect("the back arrow");
    let (at, size) = (arrow.absolute_position(), arrow.size());
    let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let window = view.window().window();
    window.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
    slint::platform::update_timers_and_animations();
}

/// `n` direct conversations, read, the one of peer `n - 1` newest and so
/// first on the list.
fn chats(n: usize) -> (UiModel, Vec<TransportIdentity>) {
    let mut model = UiModel::new();
    let peers: Vec<_> = (0..n).map(|_| peer()).collect();
    for (i, p) in peers.iter().enumerate() {
        read(&mut model, i64::try_from(i).expect("small") + 1, p);
    }
    (model, peers)
}

/// The list's handle of `key`'s row, if the window draws one.
fn row_handle(view: &View, model: &UiModel, key: &ConversationKey) -> Option<i32> {
    let title = model.title(key);
    let rows = view.window().get_conversations();
    (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .find(|r| r.title.as_str() == title && !r.leaving)
        .map(|r| r.handle)
}

/// `key`'s row's place in the list as drawn, and how many rows there are.
fn row_place(view: &View, model: &UiModel, key: &ConversationKey) -> Option<(usize, usize)> {
    let title = model.title(key);
    let rows = view.window().get_conversations();
    let all: Vec<_> = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .collect();
    let at = all.iter().position(|r| r.title.as_str() == title)?;
    Some((at, all.len()))
}

/// The row of `key` neither first nor last, as item 24 asks of its
/// premise.
fn assert_in_the_middle(view: &View, model: &UiModel, key: &ConversationKey) {
    let (at, of) = row_place(view, model, key).expect("listed");
    assert!(of >= 3, "control: at least three rows, {of}");
    assert!(at > 0 && at + 1 < of, "control: row {at} of {of}");
}

/// The focused row's ring is drawn: keyboard mode, which only a Tab sets,
/// is still on after the person left, so the row shows what a keyboard
/// holder sees (item 24).
fn assert_ring_on_row(view: &View, model: &UiModel, key: &ConversationKey) {
    let (at, of) = row_place(view, model, key).expect("listed");
    let row = list_row_element(view, at, of);
    let ring = common::shown_ring(view.window()).expect("a ring is drawn");
    let (r, b) = (common::Edges::of(&row), common::Edges::of(&ring));
    assert!(
        b.left <= r.right && b.right >= r.left && b.top <= r.bottom && b.bottom >= r.top,
        "the drawn ring is the row's"
    );
}

fn assert_on_row(view: &View, model: &UiModel, key: &ConversationKey) {
    let handle = row_handle(view, model, key).expect("control: the conversation has a row");
    assert_eq!(focus_id(view), format!("conversation:{handle}"));
}

/// Focus is on the "Conversations" heading and the list is what shows.
fn assert_on_heading(view: &View) {
    assert_eq!(focus_id(view), "conversations-heading");
}

fn assert_list_shown(view: &View) {
    assert!(view.window().get_narrow(), "control: narrow");
    assert!(view.window().get_list_shown(), "control: the list shows");
}

/// Whether the list row at `index` of `count` lies wholly inside the
/// window.
fn row_in_view(view: &View, index: usize, count: usize) -> bool {
    let window = view.window().window();
    let height = window.size().to_logical(window.scale_factor()).height;
    ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .any(|e| {
            e.accessible_role() == Some(AccessibleRole::ListItem)
                && e.accessible_item_selectable() == Some(true)
                && e.accessible_item_index() == Some(index)
                && e.accessible_item_count() == Some(count)
                && e.absolute_position().y >= 0.0
                && e.absolute_position().y + e.size().height <= height
        })
}

/// The Chats row at `index`, its box.
fn list_row_element(view: &View, index: usize, count: usize) -> ElementHandle {
    ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .find(|e| {
            e.accessible_role() == Some(AccessibleRole::ListItem)
                && e.accessible_item_selectable() == Some(true)
                && e.accessible_item_index() == Some(index)
                && e.accessible_item_count() == Some(count)
        })
        .expect("the row's item")
}

// --- item 24, case 1 ---------------------------------------------------

/// Item 24 row 1: the back arrow pressed with Enter, focus on it: that
/// conversation's row takes focus and its ring is drawn. Mutation: no
/// placement -- focus is left on a control that went with the pane.
#[test]
fn the_back_arrow_pressed_with_enter_focuses_the_conversations_row_with_its_ring() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let left = direct(&peers[2]);
    view.render(&model);
    assert_in_the_middle(&view, &model, &left);
    open(&mut view, &mut model, &left);
    assert_eq!(tab_to(&view, "back-to-list"), "back-to-list");
    key(&view, Key::Return);
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_row(&view, &model, &left);
    assert_ring_on_row(&view, &model, &left);
}

// --- item 24, case 2 ---------------------------------------------------

/// Item 24 row 2: Android's Back (`View::back`), focus on a bubble, the
/// composer, the header title or the menu button, one run each: the row.
/// Mutation: no placement -- focus stays on whatever went with the pane.
#[test]
fn back_with_focus_in_the_conversation_focuses_its_row_whichever_control_had_it() {
    for on in ["item:", "composer", "header-title", "more-options"] {
        let mut view = narrow();
        let (mut model, peers) = chats(5);
        let left = direct(&peers[2]);
        view.render(&model);
        assert_in_the_middle(&view, &model, &left);
        open(&mut view, &mut model, &left);
        let reached = tab_to(&view, on);
        assert!(reached.starts_with(on), "{on}: the premise, on {reached}");
        assert!(view.back(), "{on}: a screen took Back");
        let _ = turn(&mut view, &mut model);
        assert_list_shown(&view);
        assert_on_row(&view, &model, &left);
        assert_ring_on_row(&view, &model, &left);
    }
}

// --- item 24, case 3 ---------------------------------------------------

/// Item 24 row 3: a touch on the back arrow, or a Back gesture, while no
/// control holds keyboard focus: the row all the same. Mutation: no
/// placement.
#[test]
fn back_with_no_control_focused_focuses_the_conversations_row() {
    for by_touch in [true, false] {
        let mut view = narrow();
        let (mut model, peers) = chats(5);
        let left = direct(&peers[2]);
        view.render(&model);
        open(&mut view, &mut model, &left);
        view.window().set_focus_id(slint::SharedString::new());
        assert_eq!(focus_id(&view), "", "control: no control reports focus");
        if by_touch {
            tap_back_arrow(&view);
        } else {
            assert!(view.back());
        }
        let _ = turn(&mut view, &mut model);
        assert_list_shown(&view);
        assert_on_row(&view, &model, &left);
        assert!(
            common::shown_ring(view.window()).is_none(),
            "no keyboard held focus, so no ring after a touch or a gesture"
        );
    }
}

/// Design F5: a person who used Tab inside the conversation, then tapped
/// the back arrow, gets the row focused with no ring -- the touch ended
/// keyboard mode. Mutation: the placement drawing its ring whatever the
/// mode -- the ring shows. Control: the Tab drew a ring in the pane.
#[test]
fn a_tap_on_the_back_arrow_after_tabbing_focuses_the_row_without_its_ring() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let left = direct(&peers[2]);
    view.render(&model);
    open(&mut view, &mut model, &left);
    tab_to(&view, "item:");
    assert!(
        common::shown_ring(view.window()).is_some(),
        "control: the Tab drew a ring"
    );
    tap_back_arrow(&view);
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_row(&view, &model, &left);
    assert!(
        common::shown_ring(view.window()).is_none(),
        "a touch ended keyboard mode: no ring"
    );
}

/// Item 24's setup for a press and an activate on the back arrow while
/// another control shows its ring: the middle row of five open, its
/// message kept, and the snackbar's Undo of that Keep reached by Tab. The
/// kept message keeps the conversation listed.
fn undo_of_a_keep_tabbed_to(
    view: &mut View,
    model: &mut UiModel,
    peers: &[TransportIdentity],
) -> ConversationKey {
    let left = direct(&peers[2]);
    view.render(model);
    assert_in_the_middle(view, model, &left);
    open(view, model, &left);
    let item = model.messages(&left)[0].key;
    model.kept(item, RowId::from_stored(700));
    let _ = turn(view, model);
    assert!(model.snackbar().is_some(), "control: the Keep's snackbar");
    assert_eq!(tab_to(view, "undo"), "undo");
    assert!(
        common::shown_ring(view.window()).is_some(),
        "control: the Undo shows its ring"
    );
    left
}

/// Item 24, the press while another control shows its ring: Tab to the
/// snackbar's Undo of a Keep, then a press on the back arrow by a finger
/// or a pointer. The row takes focus with no ring: the press is the
/// person's latest input (look §5's exception). Mutation: the arrow's
/// press leaving keyboard mode on -- the row's ring is drawn.
#[test]
fn a_press_on_the_back_arrow_while_the_undo_of_a_keep_shows_its_ring_focuses_the_row_without_it() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let left = undo_of_a_keep_tabbed_to(&mut view, &mut model, &peers);
    tap_back_arrow(&view);
    let _ = turn(&mut view, &mut model);
    assert!(model.snackbar().is_none(), "control: closed by leaving");
    assert_list_shown(&view);
    assert_on_row(&view, &model, &left);
    assert!(
        common::shown_ring(view.window()).is_none(),
        "a press on the arrow hides the ring"
    );
}

/// Item 24, the screen reader's activate with the same setup: the back
/// arrow's accessible action while the Undo shows its ring. It counts as
/// Enter, so the row takes focus with its ring. Mutation: the activate
/// ending keyboard mode -- no ring is drawn.
#[test]
fn a_screen_readers_activate_on_the_back_arrow_while_the_undo_shows_its_ring_focuses_the_row_with_it()
 {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let left = undo_of_a_keep_tabbed_to(&mut view, &mut model, &peers);
    activate_back_arrow(&view);
    let _ = turn(&mut view, &mut model);
    assert!(model.snackbar().is_none(), "control: closed by leaving");
    assert_list_shown(&view);
    assert_on_row(&view, &model, &left);
    assert_ring_on_row(&view, &model, &left);
}

/// A finger down on the message row at `index`, held past the list's
/// forwarding delay, moved by `dx` in 10 dp steps and lifted: a touch
/// swipe, as a finger makes it.
fn touch_swipe(view: &View, index: usize, dx: f32) {
    let label = view
        .window()
        .get_messages()
        .row_data(index)
        .expect("a row")
        .label;
    let row = labelled(view, label.as_str())
        .into_iter()
        .next()
        .expect("the row is drawn");
    let (x, y) = (
        row.absolute_position().x + 150.0,
        row.absolute_position().y + 10.0,
    );
    let window = view.window().window();
    window.dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(x, y),
        button: PointerEventButton::Left,
    });
    elapse(120);
    let steps = (dx.abs() / 10.0).ceil();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    for i in 1..=steps as u32 {
        elapse(16);
        #[allow(clippy::cast_precision_loss)]
        let at = dx * (i as f32 / steps);
        window.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x + at, y),
        });
    }
    elapse(16);
    window.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(x + dx, y),
        button: PointerEventButton::Left,
    });
    elapse(16);
}

/// Item 24, the touch that does not move focus: Tab to a bubble, then a
/// touch swipe Keep on another message row, then Android's Back gesture
/// or a notification opened (one run each). The swipe's touch hid the
/// ring, so the row takes focus with none. Mutation: the row's press
/// leaving keyboard mode on -- the ring is left drawn.
#[test]
fn a_touch_swipe_keep_after_tabbing_to_a_bubble_leaves_the_row_focused_without_its_ring() {
    for by_notification in [false, true] {
        let mut view = narrow();
        let (mut model, peers) = chats(5);
        let left = direct(&peers[2]);
        model.received(arrival(600, &peers[2], 3));
        model.read(RowId::from_stored(600));
        view.render(&model);
        assert_in_the_middle(&view, &model, &left);
        open(&mut view, &mut model, &left);
        let on = tab_to(&view, "item:");
        assert!(
            common::shown_ring(view.window()).is_some(),
            "control: the Tab drew a ring"
        );
        let rows = view.window().get_messages();
        let other = (0..rows.row_count())
            .find(|&i| {
                rows.row_data(i)
                    .is_some_and(|r| on != format!("item:{}", r.handle))
            })
            .expect("another message row");
        touch_swipe(&view, other, 160.0);
        let intents = turn(&mut view, &mut model);
        let [Intent::Keep { item, .. }] = intents.as_slice() else {
            panic!("control: the swipe kept the other row: {intents:?}");
        };
        model.kept(*item, RowId::from_stored(700));
        let _ = turn(&mut view, &mut model);
        assert!(
            common::shown_ring(view.window()).is_none(),
            "the swipe's touch hides the ring"
        );
        if by_notification {
            view.show_front_chats();
        } else {
            assert!(view.back(), "a screen took Back");
        }
        let _ = turn(&mut view, &mut model);
        assert_list_shown(&view);
        assert_on_row(&view, &model, &left);
        assert!(
            common::shown_ring(view.window()).is_none(),
            "by notification {by_notification}: no ring after the touch"
        );
    }
}

// --- item 24, case 4 ---------------------------------------------------

/// Item 24 row 4: a message arrives in another conversation while this one
/// is open and moves this one's row down: the row at its new place,
/// scrolled into view. The list is long enough to scroll, so a row at its
/// new place is out of view until focus brings it in. Mutation: the row
/// looked up before the arrival -- focus goes to its old place, or the
/// list stays unscrolled.
#[test]
fn a_row_moved_down_by_an_arrival_is_focused_at_its_new_place_in_view() {
    const MANY: usize = 40;
    let mut view = narrow();
    let (mut model, peers) = chats(MANY);
    let left = direct(&peers[MANY - 1 - 20]);
    view.render(&model);
    let before = row_place(&view, &model, &left).expect("listed").0;
    open(&mut view, &mut model, &left);
    // The oldest conversation's new message moves it above this one.
    model.received(arrival(500, &peers[0], 500));
    let _ = turn(&mut view, &mut model);
    assert!(view.back());
    // One render, and the focus request not yet carried out: the list
    // is unscrolled.
    view.render(&model);
    let (at, of) = row_place(&view, &model, &left).expect("listed");
    assert_eq!(at, before + 1, "control: the arrival moved the row down");
    assert!(
        !row_in_view(&view, at, of),
        "control: its new place starts outside the window"
    );
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_row(&view, &model, &left);
    assert!(row_in_view(&view, at, of), "scrolled into view");
}

// --- item 24, direct conversations that lose their row -----------------

/// Item 24 row 7: every message row of a direct conversation dismissed
/// while it is open: Back goes to the heading. Mutation: no fallback --
/// focus is left cleared.
#[test]
fn a_direct_conversation_with_every_message_dismissed_goes_back_to_the_heading() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let left = direct(&peers[2]);
    // One more message in it, so every row is dismissed one by one; older
    // than the others, so the row stays in the middle.
    model.received(arrival(600, &peers[2], 3));
    model.read(RowId::from_stored(600));
    view.render(&model);
    assert_in_the_middle(&view, &model, &left);
    open(&mut view, &mut model, &left);
    while !model.messages(&left).is_empty() {
        dismiss_first(&mut view, &mut model);
    }
    assert!(
        model.conversations().iter().all(|c| c.key != left),
        "control: the conversation holds nothing and has no row"
    );
    assert!(view.back());
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert!(
        row_handle(&view, &model, &left).is_none(),
        "control: no row"
    );
    assert_on_heading(&view);
}

/// A card `from` proposes as proposal row `row`, received at `at`.
fn card_from(from: &TransportIdentity, row: i64, at: u64) -> interweave_human_ui_model::Proposal {
    use interweave_human_chat_protocol::Card;
    use interweave_human_ui_model::{KeyView, Proposal, ProposalContext, ValueChanges};
    Proposal {
        row: RowId::from_stored(row),
        peer: from.clone(),
        endpoint: human(),
        card: Card {
            app_message_id: format!("{:032x}", 2_000 + row),
            name: "Ada".to_owned(),
            surname: None,
            photo: None,
            identity_key: [1; 32],
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: at,
        context: ProposalContext {
            updates: None,
            shares_node: Vec::new(),
            same_name: Vec::new(),
            key_matches: Vec::new(),
            key: KeyView::New,
            fingerprint: "0123456789abcdef".to_owned(),
            changes_nothing: false,
            values: ValueChanges::default(),
        },
    }
}

/// Item 24 row 7's neighbour: every message row of a direct conversation
/// dismissed while it still holds a received card proposal, neither
/// accepted nor declined: Back goes to that conversation's row, not the
/// heading, in the listed model and the windowed one, the proposal shown
/// (read) and not (unread). The unread run is the window unfocused, the
/// state a backgrounded app holds: a proposal is read by being drawn in a
/// focused window (`viewed_intents`), so an open conversation can hold an
/// unread one only then; its message was read earlier. Mutation: the
/// placement choosing the heading whenever no message is held -- every case
/// fails. Not caught here: `hide` counting no held proposal as something
/// left, which the open conversation's row outlives until it is closed; that
/// is ui-model `tests/swipe.rs`'s
/// `a_conversation_holding_a_received_proposal_stays_listed_after_every_message_is_hidden`.
#[test]
fn a_direct_conversation_with_every_message_dismissed_and_a_received_proposal_goes_back_to_its_row()
{
    for windowed in [false, true] {
        for shown in [true, false] {
            let case = format!("windowed {windowed}, proposal shown {shown}");
            // A new View for each case: one window per loop iteration.
            let mut view = narrow();
            view.set_window_focused(shown);
            let p = peer();
            let left = direct(&p);
            let proposal = card_from(&p, 601, 25);
            let mut model = UiModel::new();
            if windowed {
                let others: Vec<_> = (0..4).map(|_| peer()).collect();
                let mut summaries: Vec<_> = others
                    .iter()
                    .enumerate()
                    .map(|(i, o)| StoredSummary {
                        conversation: direct(o),
                        unread: 0,
                        kept: 0,
                        newest: Some(NewestRow::message(
                            Table::Unread,
                            RowId::from_stored(i64::try_from(i).expect("small") + 1),
                            10 * (u64::try_from(i).expect("small") + 1),
                            "text",
                        )),
                    })
                    .collect();
                // Between the second and the third of the others.
                summaries.insert(
                    2,
                    StoredSummary {
                        conversation: left.clone(),
                        unread: 2,
                        kept: 0,
                        newest: Some(NewestRow::card(RowId::from_stored(601), 25)),
                    },
                );
                model.started(Vec::new(), summaries, None);
            } else {
                for (i, o) in (0..4).map(|_| peer()).enumerate() {
                    read(&mut model, 10 * (i64::try_from(i).expect("small") + 1), &o);
                }
                model.received(arrival(600, &p, 25));
                model.read(RowId::from_stored(600));
                model.card_received(proposal.clone());
            }
            view.render(&model);
            assert_in_the_middle(&view, &model, &left);
            open(&mut view, &mut model, &left);
            if windowed {
                let mut asks = model.take_page_asks();
                assert_eq!(asks.len(), 1, "{case}: one page asked: {asks:?}");
                let held = arrival(600, &p, 25);
                model.page_arrived(PageRows {
                    ask: asks.remove(0),
                    unread: vec![ListedInbound {
                        row: held.row,
                        origin: held.origin,
                        envelope: held.envelope,
                        received_at: held.received_at,
                    }],
                    kept: Vec::new(),
                    proposals: vec![proposal.clone()],
                    end: PageEnd::Exhausted,
                });
                let _ = turn(&mut view, &mut model);
                // Only a read message offers Dismiss: a focused window read
                // it by drawing it, an unfocused one is told it was read.
                if !shown {
                    model.read(RowId::from_stored(600));
                    let _ = turn(&mut view, &mut model);
                }
            }
            assert_eq!(
                model.proposals_viewed(&left, true).is_empty(),
                shown,
                "{case}: control: the proposal is read exactly when shown"
            );
            let mut dismissed = 0;
            while !model.messages(&left).is_empty() {
                dismiss_first(&mut view, &mut model);
                dismissed += 1;
                assert!(dismissed <= 4, "{case}: control: dismissing ends");
            }
            assert!(dismissed >= 1, "{case}: control: a message was dismissed");
            assert!(
                model.conversations().iter().any(|c| c.key == left),
                "{case}: control: the held proposal keeps the conversation listed"
            );
            assert!(view.back(), "{case}");
            let _ = turn(&mut view, &mut model);
            assert_list_shown(&view);
            assert_on_row(&view, &model, &left);
        }
    }
}

/// Item 24 row 8: every message row of a joined channel dismissed: a
/// joined channel always keeps its row, and Back goes to it. Mutation:
/// the heading chosen whenever nothing is held.
#[test]
fn a_joined_channel_with_every_post_dismissed_goes_back_to_its_row() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    model.channels_listed(vec![(ch("news"), 3)], Vec::new());
    model.received(post(700, "news", 3));
    model.read(RowId::from_stored(700));
    let left = channel("news");
    view.render(&model);
    assert_in_the_middle(&view, &model, &left);
    let _ = &peers;
    open(&mut view, &mut model, &left);
    while !model.messages(&left).is_empty() {
        dismiss_first(&mut view, &mut model);
    }
    assert!(view.back());
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_row(&view, &model, &left);
}

// --- item 24, case 9 ---------------------------------------------------

/// Item 24 row 9: a direct conversation opened with no item by "Open
/// conversation" on a contact's route row, nothing sent: Back goes to the
/// heading. Mutation: no fallback.
#[test]
fn an_empty_conversation_opened_from_a_contacts_route_goes_back_to_the_heading() {
    let mut view = narrow();
    let (mut model, _peers) = chats(5);
    let ada = peer();
    let route = RouteView {
        peer: ada.clone(),
        endpoint: human(),
        fingerprint: None,
    };
    model.contacts_listed(vec![ContactView {
        contact_id: "c1".to_owned(),
        name: "Ada".to_owned(),
        name_from_card: true,
        name_at: Some(1),
        photo_from_card: None,
        photo_at: None,
        photo: None,
        routes: vec![route],
    }]);
    view.render(&model);
    let press = |view: &mut View, model: &mut UiModel, label: &str| {
        let found = labelled(view, label);
        assert!(!found.is_empty(), "a control labelled {label:?}");
        found[0].invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        let _ = turn(view, model);
    };
    press(&mut view, &mut model, text(UiText::AppOptions));
    press(&mut view, &mut model, text(UiText::ContactsTitle));
    let spoken = interweave_human_ui_model::cluster::spoken(
        &isolated("Ada"),
        text(UiText::ReplacedCharacter),
    )
    .into_owned();
    press(&mut view, &mut model, &spoken);
    press(&mut view, &mut model, text(UiText::OpenConversation));
    assert_eq!(
        view.window().get_header_title().as_str(),
        model.drawn_title(&direct(&ada)),
        "control: the route's conversation, empty"
    );
    assert!(
        model.conversations().iter().all(|c| c.key != direct(&ada)),
        "control: nothing of it is listed"
    );
    assert!(view.back());
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert!(row_handle(&view, &model, &direct(&ada)).is_none());
    assert_on_heading(&view);
}

// --- item 24, notification with the row gone ---------------------------

/// Item 24 row 10, the row gone: a notification of the identity in front
/// (`show_front_chats`) while a narrow conversation whose every message
/// was dismissed is open, focus on its header: the heading. The row
/// standing is `a_front_notification_in_a_narrow_window_focuses_the_conversations_row`.
/// Mutation: no fallback -- focus stays on the header that went.
#[test]
fn a_front_notification_with_the_row_gone_goes_to_the_heading() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let left = direct(&peers[2]);
    view.render(&model);
    open(&mut view, &mut model, &left);
    dismiss_first(&mut view, &mut model);
    assert!(model.conversations().iter().all(|c| c.key != left));
    tab_to(&view, "header-title");
    view.show_front_chats();
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_heading(&view);
}

// --- item 24, Undo and Try again ----------------------------------------

/// Item 24 row 11: the snackbar's Undo had focus and the row is gone:
/// Back goes to the heading. Mutation: the fallback missing -- the Undo
/// path clears focus.
#[test]
fn back_from_the_undo_with_the_row_gone_goes_to_the_heading() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let left = direct(&peers[2]);
    view.render(&model);
    open(&mut view, &mut model, &left);
    dismiss_first(&mut view, &mut model);
    assert!(model.conversations().iter().all(|c| c.key != left));
    assert_eq!(tab_to(&view, "undo"), "undo");
    activate_back_arrow(&view);
    let _ = turn(&mut view, &mut model);
    assert!(model.snackbar().is_none(), "control: closed by leaving");
    assert_list_shown(&view);
    assert_on_heading(&view);
}

/// The Undo with the row standing keeps going to the row (the existing
/// behaviour, here with the middle row of five).
#[test]
fn back_from_the_undo_with_the_row_standing_goes_to_the_row() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let left = direct(&peers[2]);
    model.received(arrival(600, &peers[2], 3));
    model.read(RowId::from_stored(600));
    view.render(&model);
    open(&mut view, &mut model, &left);
    dismiss_first(&mut view, &mut model);
    assert!(model.conversations().iter().any(|c| c.key == left));
    assert_eq!(tab_to(&view, "undo"), "undo");
    activate_back_arrow(&view);
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_row(&view, &model, &left);
}

/// A joined channel's conversation open, its Leave pressed and refused:
/// the snackbar's Try again focused.
fn leave_failed_with_try_again_focused(view: &mut View, model: &mut UiModel, name: &str) -> String {
    let key = channel(name);
    open(view, model, &key);
    view.window().invoke_open_overflow_menu();
    settle();
    labelled(view, text(UiText::LeaveChannel))[0].invoke_accessible_default_action();
    let acts = model_acts(view, model);
    assert_eq!(acts, [ChannelAct::CountLeave(ch(name))]);
    model.leave_counted(&ch(name), Some(LeaveCounts::default()));
    let _ = turn(view, model);
    labelled(view, text(UiText::LeaveAction))[0].invoke_accessible_default_action();
    let _ = model_acts(view, model);
    model.leave_ended(&ch(name), &LeaveEnding::Failed);
    let _ = turn(view, model);
    assert!(view.window().get_chan_snack_shown(), "control: Try again");
    tab_to(view, "channel-snack-action")
}

/// The turn's channel acts, as the root asks them of the model.
fn model_acts(view: &mut View, model: &mut UiModel) -> Vec<ChannelAct> {
    let mut acts = Vec::new();
    view.render(model);
    for _ in 0..16 {
        let events = view.take_events(model);
        if events.is_empty() {
            break;
        }
        for event in events {
            match event {
                ViewEvent::Channels(input) => acts.extend(model.channels_input(input)),
                ViewEvent::SnackbarClosed(id) => model.snackbar_closed(id),
                _ => {}
            }
        }
        view.render(model);
    }
    settle();
    acts
}

/// Item 24 row 12: a channel's "Leave failed" Try again focused, then
/// Back: the channel's row (it is still joined, so it keeps one). Mutation:
/// no placement -- focus goes with the snackbar.
#[test]
fn back_from_a_leave_failed_try_again_goes_to_the_channels_row() {
    let mut view = narrow();
    let (mut model, _peers) = chats(5);
    model.channels_listed(vec![(ch("news"), 3)], Vec::new());
    view.render(&model);
    let left = channel("news");
    assert_in_the_middle(&view, &model, &left);
    let on = leave_failed_with_try_again_focused(&mut view, &mut model, "news");
    assert_eq!(on, "channel-snack-action", "control: Try again holds focus");
    assert!(view.back());
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_row(&view, &model, &left);
}

// --- item 24, channel rows that go -------------------------------------

/// The store's summaries of `peers`' read conversations, the later peer
/// the newer.
fn direct_summaries(peers: &[TransportIdentity]) -> Vec<StoredSummary> {
    peers
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let at = u64::try_from(i).expect("small") + 1;
            StoredSummary {
                conversation: direct(p),
                unread: 0,
                kept: 0,
                newest: Some(NewestRow::message(
                    Table::Unread,
                    RowId::from_stored(i64::try_from(i).expect("small") + 1),
                    at,
                    "text",
                )),
            }
        })
        .collect()
}

/// A model with channel `name` and `others` read direct conversations,
/// for a channel whose conversation is open and left (its Leave done)
/// with nothing unread or kept, in the root's windowed mode, where the
/// open conversation keeps its row until it is closed.
fn windowed_with_channel(name: &str, others: usize) -> (UiModel, Vec<TransportIdentity>) {
    let mut model = UiModel::new();
    let peers: Vec<_> = (0..others).map(|_| peer()).collect();
    model.started(Vec::new(), direct_summaries(&peers), None);
    model.channels_listed(vec![(ch(name), 3)], Vec::new());
    (model, peers)
}

/// Item 24 row 5: a channel left while open, holding nothing unread or
/// kept, then Back: the heading. The open conversation keeps its row
/// until the root applies the window's close, which is after Back: the
/// placement sees the row gone. Mutation: the row looked up before the
/// window's close is applied.
#[test]
fn a_channel_left_while_open_goes_back_to_the_heading() {
    let mut view = narrow();
    view.set_window_focused(true);
    let (mut model, _peers) = windowed_with_channel("news", 4);
    view.render(&model);
    let key = channel("news");
    assert_in_the_middle(&view, &model, &key);
    open(&mut view, &mut model, &key);
    // The one post it holds, read by the opening: a left channel with no
    // post would have no row to keep while open.
    answer(&mut model, "news", Goes::Read, &[800], PageEnd::Exhausted);
    let _ = turn(&mut view, &mut model);
    model.channels_input(ChannelsInput::OpenLeave(ch("news")));
    model.leave_counted(&ch("news"), Some(LeaveCounts::default()));
    model.channels_input(ChannelsInput::ConfirmLeave);
    model.leave_ended(
        &ch("news"),
        &LeaveEnding::Done {
            cancelled: Vec::new(),
        },
    );
    let _ = turn(&mut view, &mut model);
    assert!(
        held_by(&model, "news"),
        "control: the open conversation keeps its row while open"
    );
    assert!(view.back());
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert!(!held_by(&model, "news"), "control: no row");
    assert_on_heading(&view);
}

// --- item 24 row 6: a channel listed only by what it holds --------------

/// How a channel's last held post goes.
#[derive(Clone, Copy, Debug)]
enum Goes {
    /// Read: by the opening, or by loading earlier rows.
    Read,
    /// Kept, then unkept.
    Unkept,
}

fn listed_inbound(name: &str, row: i64, at: u64) -> ListedInbound {
    let r = post(row, name, at);
    ListedInbound {
        row: r.row,
        origin: r.origin,
        envelope: r.envelope,
        received_at: r.received_at,
    }
}

/// A windowed model of four held direct conversations and the store's
/// summary of `name`, which holds `unread` unread posts or one kept one;
/// the channel's standing is `left` (left earlier in this process) or not
/// joined.
fn windowed_channel(name: &str, goes: Goes, unread: u64, left: bool) -> UiModel {
    let mut model = UiModel::new();
    let (table, held_unread, held_kept) = match goes {
        Goes::Read => (Table::Unread, unread, 0),
        Goes::Unkept => (Table::Kept, 0, 1),
    };
    let peers: Vec<_> = (0..4).map(|_| peer()).collect();
    let mut summaries = direct_summaries(&peers);
    summaries.push(StoredSummary {
        conversation: channel(name),
        unread: held_unread,
        kept: held_kept,
        newest: Some(NewestRow::message(table, RowId::from_stored(900), 3, "hi")),
    });
    model.started(Vec::new(), summaries, Some(RowId::from_stored(i64::MAX)));
    model.channels_listed(Vec::new(), Vec::new());
    if left {
        model.carry_channels_left(vec![ch(name)]);
    }
    model
}

/// The page the model asked of `name`, answered with `rows`' posts, in
/// `table`, more remaining as `end` says.
fn answer(model: &mut UiModel, name: &str, goes: Goes, rows: &[i64], end: PageEnd) {
    let mut asks = model.take_page_asks();
    assert_eq!(asks.len(), 1, "one page asked: {asks:?}");
    let ask = asks.remove(0);
    let listed: Vec<_> = rows.iter().map(|r| listed_inbound(name, *r, 3)).collect();
    let (unread, kept) = match goes {
        Goes::Read => (listed, Vec::new()),
        Goes::Unkept => (Vec::new(), listed),
    };
    model.page_arrived(PageRows {
        ask,
        unread,
        kept,
        proposals: Vec::new(),
        end,
    });
}

fn held_by(model: &UiModel, name: &str) -> bool {
    model.conversations().iter().any(|c| c.key == channel(name))
}

/// One run of item 24 row 6: `name` opened, its last held post goes the
/// way `goes` says, then Back: the heading, the channel having no row.
fn channel_listed_by_what_it_holds_goes_back_to_the_heading(goes: Goes, left: bool) {
    let name = "stranger";
    let key = channel(name);
    let mut view = narrow();
    view.set_window_focused(true);
    let mut model = windowed_channel(name, goes, 1, left);
    view.render(&model);
    assert_in_the_middle(&view, &model, &key);
    open(&mut view, &mut model, &key);
    answer(&mut model, name, goes, &[900], PageEnd::Exhausted);
    let _ = turn(&mut view, &mut model);
    if matches!(goes, Goes::Unkept) {
        model.unkept(RowId::from_stored(900));
        let _ = turn(&mut view, &mut model);
    }
    assert!(
        held_by(&model, name),
        "control: the open conversation keeps its row while open"
    );
    assert!(view.back());
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert!(
        !held_by(&model, name) && row_handle(&view, &model, &key).is_none(),
        "control: nothing held, no row"
    );
    assert_on_heading(&view);
}

/// Item 24 row 6, the channel not joined, read by the opening.
#[test]
fn a_not_joined_channel_read_by_its_opening_goes_back_to_the_heading() {
    channel_listed_by_what_it_holds_goes_back_to_the_heading(Goes::Read, false);
}

/// Item 24 row 6, the channel not joined, its one kept post unkept.
#[test]
fn a_not_joined_channel_with_its_kept_post_unkept_goes_back_to_the_heading() {
    channel_listed_by_what_it_holds_goes_back_to_the_heading(Goes::Unkept, false);
}

/// Item 24 row 6, the channel left earlier, its unread read by the opening
/// (the single-page form; the paged form is the next test).
#[test]
fn a_left_channel_read_by_its_opening_goes_back_to_the_heading() {
    channel_listed_by_what_it_holds_goes_back_to_the_heading(Goes::Read, true);
}

/// Item 24 row 6, the channel left earlier, its one kept post unkept.
#[test]
fn a_left_channel_with_its_kept_post_unkept_goes_back_to_the_heading() {
    channel_listed_by_what_it_holds_goes_back_to_the_heading(Goes::Unkept, true);
}

/// Item 24 row 6's fourth run as the table words it: the channel left
/// earlier held more unread posts than its window loads, and its last
/// unread post is read by loading earlier rows.
#[test]
fn a_left_channel_read_by_loading_earlier_rows_goes_back_to_the_heading() {
    use interweave_human_ui_model::{Edge, WindowInput};
    let name = "stranger";
    let key = channel(name);
    let mut view = narrow();
    view.set_window_focused(true);
    let mut model = windowed_channel(name, Goes::Read, 12, true);
    view.render(&model);
    assert_in_the_middle(&view, &model, &key);
    open(&mut view, &mut model, &key);
    answer(
        &mut model,
        name,
        Goes::Read,
        &(105..=112).collect::<Vec<_>>(),
        PageEnd::More,
    );
    let _ = turn(&mut view, &mut model);
    assert!(
        model
            .conversations()
            .iter()
            .any(|c| c.key == key && c.unread > 0),
        "control: unread posts remain beyond the window"
    );
    model.window_input(WindowInput::Reached {
        conversation: key.clone(),
        edge: Edge::Top,
    });
    answer(
        &mut model,
        name,
        Goes::Read,
        &(101..=104).collect::<Vec<_>>(),
        PageEnd::Exhausted,
    );
    let _ = turn(&mut view, &mut model);
    assert!(held_by(&model, name), "control: still open, so listed");
    assert!(view.back());
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert!(row_handle(&view, &model, &key).is_none(), "control: no row");
    assert_on_heading(&view);
}

// --- a notification of the identity in front ----------------------------

/// The identity-in-front notification in a WIDE window: the open
/// conversation stays shown, selected, with its messages, and focus on
/// the bubble stays; `show_chats`, which the store discard's restart and
/// the switcher use, still closes it (the control). Mutation:
/// `show_front_chats` taking the Chats input -- the conversation closes.
#[test]
fn a_front_notification_leaves_a_wide_windows_conversation_and_focus_as_they_are() {
    let mut view = view_of(RuntimeHost::Daemon, 1000.0);
    let (mut model, peers) = chats(5);
    let key = direct(&peers[2]);
    view.render(&model);
    open(&mut view, &mut model, &key);
    let bubble = tab_to(&view, "item:");
    let title = view.window().get_header_title().to_string();
    let rows = view.window().get_messages().row_count();
    assert!(!title.is_empty() && rows > 0, "control: a conversation");
    view.show_front_chats();
    let _ = turn(&mut view, &mut model);
    assert!(!view.window().get_narrow(), "control: wide");
    assert!(!view.window().get_list_shown(), "still the conversation's");
    assert_eq!(view.window().get_header_title().as_str(), title);
    assert_eq!(view.window().get_messages().row_count(), rows);
    assert_eq!(focus_id(&view), bubble, "focus stays on the bubble");

    view.show_chats();
    let _ = turn(&mut view, &mut model);
    assert_eq!(
        view.window().get_messages().row_count(),
        0,
        "control: show_chats closes it in every width"
    );
}

/// The same notification in a NARROW window is Back to Chats: the row.
/// Mutation: the narrow case treated as the wide one -- focus stays on
/// the bubble that went with the pane.
#[test]
fn a_front_notification_in_a_narrow_window_focuses_the_conversations_row() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let key = direct(&peers[2]);
    view.render(&model);
    open(&mut view, &mut model, &key);
    tab_to(&view, "item:");
    view.show_front_chats();
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_row(&view, &model, &key);
    assert_ring_on_row(&view, &model, &key);
}

/// A conversation's snackbar leaves the screen the moment a notification
/// of the identity in front is queued in a narrow window, which closes
/// the conversation, so its Undo cannot be pressed after the close; in a
/// wide window, where the conversation stays, it stays up. Mutation: the
/// notification not judged as closing the snackbar -- the narrow one
/// stays drawn; judged so in every width -- the wide one goes.
#[test]
fn a_front_notification_hides_the_snackbar_only_where_it_closes_the_conversation() {
    for (width, closes) in [(390.0_f32, true), (1000.0, false)] {
        let mut view = view_of(RuntimeHost::Daemon, width);
        let (mut model, peers) = chats(5);
        let left = direct(&peers[2]);
        view.render(&model);
        open(&mut view, &mut model, &left);
        dismiss_first(&mut view, &mut model);
        assert!(view.window().get_snack_shown(), "{width}: control: drawn");
        view.show_front_chats();
        assert_eq!(
            view.window().get_snack_shown(),
            !closes,
            "{width}: before any take"
        );
        // The root renders before it takes: the render leaves it as it is.
        view.render(&model);
        assert_eq!(
            view.window().get_snack_shown(),
            !closes,
            "{width}: after the render before the take"
        );
    }
}

// --- item 24: a listed conversation whose page shows no item ------------

/// A direct conversation Chats lists by the store's summary, whose page
/// shows no item -- the facade set its one damaged received card aside --
/// opened, then Back: its row, since the list still holds it (start-window
/// section 6.1). Mutation: the heading chosen whenever the page is empty.
#[test]
fn a_listed_conversation_whose_page_shows_no_item_goes_back_to_its_row() {
    let mut view = narrow();
    let peers: Vec<_> = (0..5).map(|_| peer()).collect();
    let mut model = UiModel::new();
    model.started(Vec::new(), direct_summaries(&peers), None);
    let key = direct(&peers[2]);
    view.render(&model);
    assert_in_the_middle(&view, &model, &key);
    open(&mut view, &mut model, &key);
    let mut asks = model.take_page_asks();
    assert_eq!(asks.len(), 1, "one page asked: {asks:?}");
    model.page_arrived(PageRows {
        ask: asks.remove(0),
        unread: Vec::new(),
        kept: Vec::new(),
        proposals: Vec::new(),
        end: PageEnd::Exhausted,
    });
    let _ = turn(&mut view, &mut model);
    assert!(model.messages(&key).is_empty(), "control: no item to show");
    assert!(view.back());
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert!(
        model.conversations().iter().any(|c| c.key == key),
        "control: the list holds it"
    );
    assert_on_row(&view, &model, &key);
}

// --- the identity page over a conversation, and Chats queued ------------

/// Recovery's page, the identity page the tests below raise.
fn recovery_page() -> interweave_human_ui_slint::IdentityPage {
    use interweave_human_ui_model::{StoreRecovery, StoreScreen};
    interweave_human_ui_slint::store_page(&StoreRecovery::new(StoreScreen::Recovery, 1))
}

/// TAB on the identity page until its Try again holds focus.
fn focus_try_again(view: &View) {
    for _ in 0..8 {
        if focus_id(view) == "identity-primary" {
            return;
        }
        key(view, Key::Tab);
        // A headless window makes an element inside an `if` only when
        // the tree is walked.
        let _ = labelled(view, text(UiText::TryAgain)).len();
        settle();
    }
    panic!("TAB never reached Try again");
}

/// The identity page going while a notification of the identity in front
/// waits (`heading_for_chats`, `chats_queued`'s `FrontChats` term): the
/// page's close puts focus on Chats' heading, and the notification's take
/// then leaves that to it, since the conversation it closes was covered by
/// the page, not left by the person -- the row is not focused. Mutation:
/// `&& !covered` dropped from `take_chats_asked` -- the take records the
/// conversation and focus goes to its row; the `FrontChats` term dropped
/// from `chats_queued` -- the page's close puts focus on the header of the
/// conversation, where the notification's take then closes nothing for it.
#[test]
fn a_front_notification_queued_behind_the_identity_page_focuses_the_heading() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let key = direct(&peers[2]);
    view.render(&model);
    open(&mut view, &mut model, &key);
    view.show_identity(Some(recovery_page()));
    settle();
    focus_try_again(&view);
    view.show_front_chats();
    view.show_identity(None);
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_heading(&view);
}

// --- Back and a notification in one take --------------------------------

/// Back, then a notification of the identity in front, taken together in
/// a narrow window: the person left the conversation for Chats, so focus
/// goes to its row. Mutation: the notification's take clearing the Back's
/// record -- focus stays on the bubble that went with the pane.
#[test]
fn back_then_a_front_notification_in_one_take_focuses_the_row() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let key = direct(&peers[2]);
    view.render(&model);
    open(&mut view, &mut model, &key);
    tab_to(&view, "item:");
    assert!(view.back());
    view.show_front_chats();
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_row(&view, &model, &key);
}

/// The notification, then Back, in one take. Mutations: Back's take
/// overwriting the key the notification recorded with the `shown` it
/// closed; the notification ignoring a Back whose pane is already hidden.
#[test]
fn a_front_notification_then_back_in_one_take_focuses_the_row() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let key = direct(&peers[2]);
    view.render(&model);
    open(&mut view, &mut model, &key);
    tab_to(&view, "item:");
    view.show_front_chats();
    // Back hides the pane at once, ahead of the notification's take.
    let _ = view.back();
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_row(&view, &model, &key);
}

// --- a page open in a wide window ---------------------------------------

/// Wide, a page (Trust) open under the identity page and a notification
/// of the identity in front waiting behind it: the page's close puts
/// focus on Chats' heading, as it does for the root's Chats. Mutation:
/// `chats_queued` counting the notification only in a narrow window --
/// focus stays on the identity page's control that went.
#[test]
fn a_front_notification_behind_a_page_and_the_identity_page_focuses_the_heading() {
    let mut view = view_of(RuntimeHost::Daemon, 1000.0);
    let (mut model, _peers) = chats(5);
    view.render(&model);
    let _ = turn(&mut view, &mut model);
    labelled(&view, text(UiText::AppOptions))[0].invoke_accessible_default_action();
    labelled(&view, text(UiText::TrustHeading))[0].invoke_accessible_default_action();
    let _ = turn(&mut view, &mut model);
    view.show_identity(Some(recovery_page()));
    settle();
    focus_try_again(&view);
    view.show_front_chats();
    view.show_identity(None);
    let _ = turn(&mut view, &mut model);
    assert_on_heading(&view);
}

// --- a notification of the identity in front: item 1's row --------------
//
// contact-cards §5.7.5 and its item-1 row "a notification of the identity
// in front opened": the row's keyboard runs, at the view.

/// The identity in front, with a key: named, the share sheet offers Edit
/// your card; not, "No name yet" and Add your name in its place.
fn front_identity(named: bool) -> interweave_human_ui_model::IdentityView {
    let name = if named {
        "Ada".to_owned()
    } else {
        human().as_str().to_owned()
    };
    interweave_human_ui_model::IdentityView {
        endpoint: human(),
        name: name.clone(),
        given: name,
        surname: None,
        has_photo: false,
        photo: None,
        key: interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        peer: Some(peer()),
        person_saved: named,
    }
}

/// Press the control labelled `label`, the first the window draws.
fn press(view: &View, label: &str) {
    let found = labelled(view, label);
    assert!(!found.is_empty(), "a control labelled {label:?}");
    found[0].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

/// Tab until focus is on `id` itself.
fn tab_until(view: &View, id: &str) {
    for _ in 0..80 {
        if focus_id(view) == id {
            return;
        }
        key(view, Key::Tab);
    }
    panic!("Tab never reached {id}");
}

/// `key`'s conversation shown, its share sheet up from the overflow.
fn sheet_over(view: &mut View, model: &mut UiModel, key: &ConversationKey) {
    view.set_window_focused(true);
    view.select(key.clone());
    let _ = turn(view, model);
    press(view, text(UiText::MoreOptions));
    let share: Vec<ElementHandle> = labelled(view, text(UiText::ShareCard))
        .into_iter()
        .filter(|e| e.type_name().as_deref() == Some("MenuItem"))
        .collect();
    assert_eq!(share.len(), 1, "the overflow's Share a card");
    share[0].invoke_accessible_default_action();
    let _ = turn(view, model);
    assert!(view.window().get_share_open(), "control: the sheet is up");
}

/// The sheet's control labelled `label` pressed, opening the editor in
/// the sheet's place; nothing changed in it.
fn editor_from_the_sheet(view: &mut View, model: &mut UiModel, label: UiText) {
    press(view, text(label));
    let _ = turn(view, model);
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "control: the editor"
    );
    assert!(
        !view.window().get_share_open(),
        "control: in the sheet's place"
    );
}

/// Run 1: narrow, from a conversation with focus on its header title:
/// Chats shows, focus on that conversation's row. Mutation (as run): the
/// narrow notification recording no conversation left in
/// `take_chats_asked` -- focus is not on the row.
#[test]
fn a_front_notification_from_the_header_title_focuses_the_conversations_row() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    let key = direct(&peers[2]);
    view.render(&model);
    open(&mut view, &mut model, &key);
    tab_until(&view, "header-title");
    view.show_front_chats();
    let _ = turn(&mut view, &mut model);
    assert_list_shown(&view);
    assert_on_row(&view, &model, &key);
}

/// Run 2: narrow, from Contacts opened from the menu: Chats shows, focus
/// on its title -- a page opened from the menu, "anywhere else".
/// Mutation (as run): no focus asked when the notification closes a
/// page -- focus stays on the Contacts title that went.
#[test]
fn a_front_notification_over_contacts_from_the_menu_focuses_chats_title() {
    let mut view = narrow();
    let (mut model, _peers) = chats(5);
    view.set_window_focused(true);
    let _ = turn(&mut view, &mut model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::ContactsTitle));
    let _ = turn(&mut view, &mut model);
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contacts,
        "control: Contacts"
    );
    view.show_front_chats();
    let _ = turn(&mut view, &mut model);
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::None
    );
    assert_list_shown(&view);
    assert_on_heading(&view);
}

/// Run 3: wide, a conversation in the second pane, focus on its composer:
/// the conversation stays shown, focus stays on the composer. Mutation
/// (as run): `front_keeps_conversation` false for a conversation -- the
/// notification takes Chats beside the list.
#[test]
fn a_front_notification_beside_the_list_leaves_focus_on_the_composer() {
    let mut view = view_of(RuntimeHost::Daemon, 1000.0);
    let (mut model, peers) = chats(5);
    let key = direct(&peers[2]);
    view.set_window_focused(true);
    view.render(&model);
    view.select(key);
    let _ = turn(&mut view, &mut model);
    let title = view.window().get_header_title().to_string();
    tab_until(&view, "composer");
    view.show_front_chats();
    let _ = turn(&mut view, &mut model);
    assert!(!view.window().get_narrow(), "control: wide");
    assert_eq!(view.window().get_header_title().as_str(), title, "stays");
    assert_eq!(focus_id(&view), "composer");
}

/// The general rule's narrow case with the sheet itself up: the sheet
/// closes with its conversation, focus on that conversation's row.
/// Mutation (as run): the narrow notification recording no conversation
/// left -- focus is not on the row.
#[test]
fn a_front_notification_over_the_share_sheet_in_a_narrow_window_focuses_the_row() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    model.identity_shown(front_identity(true));
    let key = direct(&peers[2]);
    view.render(&model);
    sheet_over(&mut view, &mut model, &key);
    view.show_front_chats();
    let _ = turn(&mut view, &mut model);
    assert!(!view.window().get_share_open(), "closed with it");
    assert_list_shown(&view);
    assert_on_row(&view, &model, &key);
}

/// Run 4: narrow, the share sheet over a direct conversation and the
/// editor opened by its Edit your card, nothing changed: Chats shows,
/// focus on that conversation's row -- the page over the conversation
/// closed with it. Mutation (as run): `card_page_over_shown` dropped
/// from the conversation left -- focus stays on the editor's title that
/// went.
#[test]
fn a_front_notification_over_the_editor_from_the_sheet_in_a_narrow_window_focuses_the_row() {
    let mut view = narrow();
    let (mut model, peers) = chats(5);
    model.identity_shown(front_identity(true));
    let key = direct(&peers[2]);
    view.render(&model);
    sheet_over(&mut view, &mut model, &key);
    editor_from_the_sheet(&mut view, &mut model, UiText::EditCard);
    view.show_front_chats();
    let _ = turn(&mut view, &mut model);
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::None
    );
    assert!(!view.window().get_share_open(), "the sheet went with it");
    assert_list_shown(&view);
    assert_on_row(&view, &model, &key);
}

/// Runs 5 and 6: wide, the editor opened from a sheet by Edit your card,
/// or by Add your name on a sheet whose card has no name, nothing
/// changed: the editor closes, the sheet shows again over its
/// conversation, focus on the control that opened the page, as after
/// Back from it. Mutations (as run): `front_keeps_conversation` false
/// for a card page -- the sheet stays closed; the page closed onward
/// (`CloseOnward`, forgetting the way back) -- the same.
#[test]
fn a_front_notification_over_the_editor_from_a_beside_sheet_returns_to_the_sheet() {
    for (named, opener, id) in [
        (true, UiText::EditCard, "share-edit"),
        (false, UiText::CreateCard, "share-create"),
    ] {
        let mut view = view_of(RuntimeHost::Daemon, 1000.0);
        let (mut model, peers) = chats(5);
        model.identity_shown(front_identity(named));
        let key = direct(&peers[2]);
        view.render(&model);
        sheet_over(&mut view, &mut model, &key);
        let title = view.window().get_header_title().to_string();
        editor_from_the_sheet(&mut view, &mut model, opener);
        view.show_front_chats();
        let _ = turn(&mut view, &mut model);
        assert_eq!(
            view.window().get_cards_page(),
            interweave_human_ui_slint::CardsPage::None,
            "{id}: the editor closed"
        );
        assert!(view.window().get_share_open(), "{id}: the sheet again");
        assert_eq!(
            view.window().get_header_title().as_str(),
            title,
            "{id}: over its conversation"
        );
        assert_eq!(focus_id(&view), id, "{id}: its opener");
    }
}

/// Runs 5's case with the identity page raised over the editor and the
/// notification queued behind it: the editor still goes back to its
/// sheet, focus on Edit your card, whatever the identity page's close
/// asked first. Mutation (as run): the notification taking a beside
/// sheet's card page onward (`CloseOnward`) -- the sheet stays closed.
#[test]
fn a_front_notification_behind_the_identity_page_over_a_beside_sheets_editor_returns_to_the_sheet()
{
    let mut view = view_of(RuntimeHost::Daemon, 1000.0);
    let (mut model, peers) = chats(5);
    model.identity_shown(front_identity(true));
    let key = direct(&peers[2]);
    view.render(&model);
    sheet_over(&mut view, &mut model, &key);
    editor_from_the_sheet(&mut view, &mut model, UiText::EditCard);
    view.show_identity(Some(recovery_page()));
    settle();
    focus_try_again(&view);
    view.show_front_chats();
    view.show_identity(None);
    let _ = turn(&mut view, &mut model);
    assert!(view.window().get_share_open(), "the sheet again");
    assert_eq!(focus_id(&view), "share-edit");
}

/// "Anywhere else": wide, Trust opened from the menu while a conversation
/// showed beside the list: the page closes, focus on Chats' title.
/// Mutation (as run): no focus asked when the notification closes a
/// page -- focus stays on the menu item that went.
#[test]
fn a_front_notification_over_trust_beside_the_list_focuses_chats_title() {
    let mut view = view_of(RuntimeHost::Daemon, 1000.0);
    let (mut model, peers) = chats(5);
    let key = direct(&peers[2]);
    view.set_window_focused(true);
    view.render(&model);
    view.select(key);
    let _ = turn(&mut view, &mut model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::TrustHeading));
    let _ = turn(&mut view, &mut model);
    view.show_front_chats();
    let _ = turn(&mut view, &mut model);
    assert_on_heading(&view);
}

/// "Anywhere else", narrow: Trust opened by the unlock notice's Details
/// over a conversation -- Trust is no page of the cards note, so it is
/// not a page over that conversation -- closes at the notification,
/// Chats shows, focus on its title, never the conversation's row. Two
/// ways to Trust: the window's `unlock-details` with the conversation in
/// front (the path `open-unlock-details` runs), and the notice's own
/// Details on Chats after Back from the conversation, which stays the
/// view's shown one. Mutations (as run): the conversation under Trust
/// counted as the one left in `take_chats_asked` -- focus on its row; no
/// focus asked when the notification closes a page -- focus stays on
/// Trust's unlock line that went.
#[test]
fn a_front_notification_over_trust_from_unlock_details_focuses_chats_title() {
    use interweave_human_client_api::{ClientEvent, SessionState};
    use interweave_human_ui_model::{KeyUnlock, ResealLeft, UnlockFacts, UnlockReason};
    for from_notice in [false, true] {
        let mut view = narrow();
        let (mut model, peers) = chats(5);
        model.client_event(ClientEvent::Session(SessionState::Ready {
            endpoint: Some(human()),
        }));
        // P-up: the notice with Details (design/2026-11-05-unlock-policy-pending.md).
        model.unlock_facts(
            Some(UnlockFacts {
                in_force: KeyUnlock::BackgroundCompatible,
                configured: Some(KeyUnlock::UserPresence),
                pending: Some(ResealLeft::Failed(UnlockReason::Storage)),
                restart_needs_unlock: Some(false),
            }),
            1,
            false,
        );
        let key = direct(&peers[2]);
        view.set_window_focused(true);
        view.render(&model);
        open(&mut view, &mut model, &key);
        if from_notice {
            assert!(view.back());
            let _ = turn(&mut view, &mut model);
            assert_on_row(&view, &model, &key);
            let details: Vec<ElementHandle> = labelled(&view, text(UiText::UnlockPendingDetails))
                .into_iter()
                .filter(|e| {
                    e.accessible_description().as_deref() == Some(text(UiText::UnlockPendingNotice))
                })
                .collect();
            assert_eq!(details.len(), 1, "control: the notice's Details");
            details[0].invoke_accessible_default_action();
        } else {
            view.window().invoke_unlock_details();
        }
        let _ = turn(&mut view, &mut model);
        assert!(
            view.window().get_trust_page(),
            "{from_notice}: control: Trust"
        );
        view.show_front_chats();
        let _ = turn(&mut view, &mut model);
        assert!(
            !view.window().get_trust_page(),
            "{from_notice}: Trust closed"
        );
        assert_list_shown(&view);
        assert_on_heading(&view);
    }
}
