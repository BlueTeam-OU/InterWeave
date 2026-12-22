// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A snackbar with an action waits while the person is on their way to it
//! (`design/2026-10-16-message-swipe.md` section 6 and acceptance 24),
//! driven through Slint's testing backend with the view's monotonic clock
//! stepped by hand.
//!
//! NOT proved here: that a platform reports the pointer on the snackbar
//! (`Snackbar.pointer-on` is written by the test), or that the window's
//! system focus is not what a platform reports in `focus-id` -- the
//! window's `focus-id` is only written as a control gains focus.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use interweave_test_support::endpoint_keys::endpoint_id;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use i_slint_backend_testing::ElementHandle;
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{
    ClientEvent, Destination, Origin, OutboundStatus, OutboundUpdate, Received,
};
use interweave_human_core::AppMessageId;
use interweave_human_core::RowId;
use interweave_human_ui_model::{
    ConversationKey, IdentityKey, Intent, RuntimeHost, UiModel, UiText, placeholder_en,
};
use interweave_human_ui_slint::{CardsPage, FocusMode, View, ViewEvent};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::{EndpointId, TransportIdentity};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle as _, Model as _};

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

/// A message from `from`, read.
fn read(model: &mut UiModel, row: i64, from: &TransportIdentity, text: &str) {
    model.received(Received {
        row: RowId::from_stored(row),
        origin: Origin::Direct {
            peer: from.clone(),
            endpoint: human(),
        },
        envelope: HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{:032x}", u128::try_from(row).expect("positive") + 1_000),
            text: text.to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: u64::try_from(row).expect("positive"),
    });
    model.read(RowId::from_stored(row));
}

fn view() -> View {
    // One backend per thread: a test makes several views.
    thread_local! {
        static BACKEND: Cell<bool> = const { Cell::new(false) };
    }
    if !BACKEND.with(|b| b.replace(true)) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    view
}

/// The root's half, as app-core's model side does it.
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
                ViewEvent::Intent(intent) => out.push(intent),
                ViewEvent::Undo(id) => out.extend(model.undo(id)),
                ViewEvent::SnackbarClosed(id) => model.snackbar_closed(id),
                _ => {}
            }
        }
    }
    view.render(model);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(0));
    out
}

fn key(view: &View, key: Key) {
    let text: slint::SharedString = key.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

fn tab_to(view: &View, prefix: &str) -> String {
    for _ in 0..60 {
        key(view, Key::Tab);
        let on = view.window().get_focus_id().to_string();
        if on.starts_with(prefix) {
            return on;
        }
    }
    panic!("Tab never reached {prefix}");
}

fn handle(view: &View, index: usize) -> i32 {
    view.window()
        .get_messages()
        .row_data(index)
        .expect("a row")
        .handle
}

type Clock = Rc<Cell<Instant>>;

/// Step the view's monotonic clock by `ms`, fire the poll, and turn.
fn advance_ms(view: &mut View, model: &mut UiModel, clock: &Clock, ms: u64) {
    clock.set(clock.get() + Duration::from_millis(ms));
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(150));
    slint::platform::update_timers_and_animations();
    let _ = turn(view, model);
}

/// `secs` one-second steps.
fn advance(view: &mut View, model: &mut UiModel, clock: &Clock, secs: u64) {
    for _ in 0..secs {
        advance_ms(view, model, clock, 1_000);
    }
}

/// Ten read rows with a clock the test steps.
fn ten_rows() -> (View, UiModel, Clock, Vec<i32>) {
    let clock: Clock = Rc::new(Cell::new(Instant::now()));
    let mut view = view();
    let c = Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    let mut model = UiModel::new();
    let alice = peer();
    for n in 0..10 {
        read(&mut model, n + 1, &alice, "text");
    }
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let handles = (0..10).map(|i| handle(&view, i)).collect();
    (view, model, clock, handles)
}

/// Dismiss row `at` from its menu by keyboard (Dismiss is the second item,
/// after Keep): focus goes where Dismiss puts it.
fn dismiss(view: &mut View, model: &mut UiModel, handles: &[i32], at: usize) {
    tab_to(view, &format!("item:{}", handles[at]));
    key(view, Key::Return);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(2));
    slint::platform::update_timers_and_animations();
    tab_to(view, &format!("action:{}:1", handles[at]));
    key(view, Key::Return);
    let _ = turn(view, model);
    assert!(model.snackbar().is_some(), "control: Dismiss opened it");
}

/// The third of ten dismissed: focus is where Dismiss put it (the fourth
/// row), and the clock's first look has taken its anchor there.
fn dismissed_third() -> (View, UiModel, Clock, Vec<i32>) {
    let (mut view, mut model, clock, handles) = ten_rows();
    dismiss(&mut view, &mut model, &handles, 2);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("item:{}", handles[3]),
        "control: focus is where Dismiss put it"
    );
    advance_ms(&mut view, &mut model, &clock, 100);
    (view, model, clock, handles)
}

/// Acceptance 24 (a): focus left where Dismiss put it, the snackbar is
/// still up 10 s later, and closes two minutes after it appeared.
/// Mutations: the single-shot timer kept; the cap dropped.
#[test]
fn a_dismiss_snackbar_waits_while_focus_stays_where_dismiss_put_it() {
    let (mut view, mut model, clock, _) = dismissed_third();
    advance(&mut view, &mut model, &clock, 10);
    assert!(model.snackbar().is_some(), "up 10 s later");
    advance(&mut view, &mut model, &clock, 100);
    assert!(model.snackbar().is_some(), "and 110 s");
    advance(&mut view, &mut model, &clock, 11);
    assert!(model.snackbar().is_none(), "closed by two minutes");
    assert!(!view.snack_clock_running(), "its poll stops with it");
}

/// (b): focus moved to the Undo after more than 6 s, Undo pressed: the
/// message is back. Mutation: the Undo not in the span.
#[test]
fn undo_pressed_after_the_wait_brings_the_message_back() {
    let (mut view, mut model, clock, _) = dismissed_third();
    advance(&mut view, &mut model, &clock, 7);
    tab_to(&view, "undo");
    advance(&mut view, &mut model, &clock, 10);
    assert!(model.snackbar().is_some(), "on the Undo, still up");
    key(&view, Key::Return);
    let _ = turn(&mut view, &mut model);
    advance(&mut view, &mut model, &clock, 1);
    assert!(model.snackbar().is_none(), "Undo closed it");
    assert_eq!(view.window().get_messages().row_count(), 10, "back");
}

/// (c): focus on a control above the row it landed on lets the full time
/// run; back inside the span before it ends keeps the snackbar, and the
/// time starts again in full on the next exit. Mutations: the deadline
/// never cleared; every control inside the span.
#[test]
fn leaving_the_span_runs_the_full_time_and_each_return_starts_it_over() {
    let (mut view, mut model, clock, handles) = dismissed_third();
    view.window().set_focus_id("header-title".into());
    advance(&mut view, &mut model, &clock, 5);
    assert!(model.snackbar().is_some(), "5 s outside");
    view.window()
        .set_focus_id(format!("item:{}", handles[5]).into());
    advance(&mut view, &mut model, &clock, 4);
    view.window()
        .set_focus_id(format!("item:{}", handles[1]).into());
    advance(&mut view, &mut model, &clock, 5);
    assert!(
        model.snackbar().is_some(),
        "5 s of the next exit, the first 5 s forgotten"
    );
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.snackbar().is_none(), "6 s after leaving the span");
}

/// (d): the pointer on the snackbar holds it with focus outside, it
/// closes 6 s after the pointer leaves, and kept on it goes at two
/// minutes. Mutation: the pointer ignored.
#[test]
fn the_pointer_on_the_snackbar_holds_it_until_two_minutes() {
    let (mut view, mut model, clock, _) = dismissed_third();
    view.window().set_focus_id("header-title".into());
    view.window().set_snack_pointer_on(true);
    advance(&mut view, &mut model, &clock, 10);
    assert!(model.snackbar().is_some(), "held past 6 s");
    view.window().set_snack_pointer_on(false);
    advance(&mut view, &mut model, &clock, 5);
    assert!(model.snackbar().is_some(), "5 s after it left");
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.snackbar().is_none(), "6 s after the pointer left");

    let (mut view, mut model, clock, _) = dismissed_third();
    view.window().set_focus_id("header-title".into());
    view.window().set_snack_pointer_on(true);
    advance(&mut view, &mut model, &clock, 110);
    assert!(model.snackbar().is_some(), "kept on it");
    advance(&mut view, &mut model, &clock, 11);
    assert!(model.snackbar().is_none(), "two minutes");
}

/// A replacement snackbar under a pointer that rests on the old one: the
/// Slint instance stays, its hover does not change, so `pointer-on` is
/// not reported again and the root property must not be reset for the new
/// snackbar, or its time runs under the pointer. Mutation: the reset at a
/// new snackbar's start restored. What this cannot show: Slint's hover
/// cannot be driven here to change under a resting pointer, so the
/// `init` that syncs a newly created instance is not exercised; only the
/// absence of the reset is.
#[test]
fn a_replacement_snackbar_keeps_the_pointer_report_of_a_resting_pointer() {
    let (mut view, mut model, clock, handles) = dismissed_third();
    view.window().set_focus_id("header-title".into());
    view.window().set_snack_pointer_on(true);
    advance(&mut view, &mut model, &clock, 3);
    // Dismiss another row: a new snackbar replaces the first.
    dismiss(&mut view, &mut model, &handles, 6);
    // The new clock takes its anchor from the row Dismiss focused first,
    // so that `header-title` is outside its span and only the pointer
    // holds the snackbar.
    advance_ms(&mut view, &mut model, &clock, 100);
    view.window().set_focus_id("header-title".into());
    advance(&mut view, &mut model, &clock, 1);
    assert!(
        view.window().get_snack_pointer_on(),
        "the report stands for the replacement"
    );
    advance(&mut view, &mut model, &clock, 10);
    assert!(model.snackbar().is_some(), "held under the pointer");
}

/// The middle of the snackbar as drawn after a Dismiss of row `at`, found
/// in a window of its own so the test's window has had no snackbar yet.
fn snack_spot() -> slint::LogicalPosition {
    let (mut view, mut model, _clock, handles) = ten_rows();
    dismiss(&mut view, &mut model, &handles, 2);
    let bar = ElementHandle::find_by_element_type_name(view.window(), "Snackbar")
        .next()
        .expect("the snackbar is drawn");
    let (at, size) = (bar.absolute_position(), bar.size());
    slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

/// The pointer as the platform reports it: to Slint, which sets hover, and
/// to the view, which replays it when a snackbar appears.
fn pointer_to(view: &View, at: Option<slint::LogicalPosition>) {
    let window = view.window().window();
    match at {
        Some(position) => window.dispatch_event(WindowEvent::PointerMoved { position }),
        None => window.dispatch_event(WindowEvent::PointerExited),
    }
    view.set_pointer(at);
}

/// Ten rows, the pointer resting on the spot where a Dismiss will draw its
/// snackbar, and none drawn yet (the UX run's runs 1 and 2).
fn pointer_rests_where_it_will_appear() -> (View, UiModel, Clock, Vec<i32>) {
    let spot = snack_spot();
    let (mut view, mut model, clock, handles) = ten_rows();
    pointer_to(&view, Some(spot));
    dismiss(&mut view, &mut model, &handles, 2);
    advance_ms(&mut view, &mut model, &clock, 100);
    (view, model, clock, handles)
}

/// A snackbar that appears under a pointer that has not moved since holds
/// like one the pointer came to: Slint sets hover only from a pointer
/// event, so the view replays the last position when one appears. Focus
/// leaves the span with no pointer event, and the snackbar is still up
/// well past 6 s, and closes 6 s after the pointer is moved off.
/// Mutation: `replay_pointer` not called at the end of `render`.
#[test]
fn a_snackbar_appearing_under_a_resting_pointer_holds() {
    let (mut view, mut model, clock, _) = pointer_rests_where_it_will_appear();
    view.window().set_focus_id("header-title".into());
    advance(&mut view, &mut model, &clock, 10);
    assert!(view.window().get_snack_pointer_on(), "reported on");
    assert!(model.snackbar().is_some(), "held past 6 s by the pointer");
    pointer_to(&view, Some(slint::LogicalPosition::new(1.0, 1.0)));
    advance(&mut view, &mut model, &clock, 5);
    assert!(model.snackbar().is_some(), "5 s after it moved off");
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.snackbar().is_none(), "6 s after it moved off");
}

/// The middle of the snackbar as the reader's site draws it.
fn snack_spot_in_reader() -> slint::LogicalPosition {
    let (mut view, mut model, _clock, handles) = ten_rows();
    dismiss(&mut view, &mut model, &handles, 2);
    view.window().set_reader_open(true);
    let _ = turn(&mut view, &mut model);
    let bar = ElementHandle::find_by_element_type_name(view.window(), "Snackbar")
        .next()
        .expect("the snackbar is drawn over the reader");
    let (at, size) = (bar.absolute_position(), bar.size());
    slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

/// A card page open over Chats, a change's snackbar (Make default done)
/// drawn on it; the model and window around it, and the clock the view
/// reads, which the test steps.
fn change_snackbar_on_a_card_page() -> (View, UiModel, Clock) {
    use interweave_human_ui_model::{DefaultEnding, HeldIdentity, IdentityIntent, IdentityState};
    let key = |tag: &str| IdentityKey::new(endpoint_id(tag).as_str());
    let held = |default: &str| -> Vec<HeldIdentity> {
        ["a", "b"]
            .iter()
            .enumerate()
            .map(|(i, tag)| HeldIdentity {
                key: key(tag),
                card_name: Some(format!("Name {tag}")),
                card_saved: true,
                alias: format!("alias-{tag}"),
                state: IdentityState::Ready,
                is_first: i == 0,
                is_default: *tag == default,
                unread: 0,
                not_sent: false,
                key_problem: None,
            })
            .collect()
    };
    let mut model = UiModel::new();
    model
        .identities_mut()
        .held_changed(held("a"))
        .expect("held");
    model.identities_mut().start(None);
    model.identities_mut().set_changes(true);
    let clock: Clock = Rc::new(Cell::new(Instant::now()));
    let mut view = view();
    let c = Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    let _ = turn(&mut view, &mut model);
    model
        .identities_mut()
        .act(IdentityIntent::OpenIdentities, false);
    model
        .identities_mut()
        .act(IdentityIntent::OpenRow(key("b")), false);
    let _ = turn(&mut view, &mut model);
    let _ = turn(&mut view, &mut model);
    model
        .identities_mut()
        .act(IdentityIntent::MakeDefault(key("b")), false);
    let _ = turn(&mut view, &mut model);
    model
        .identities_mut()
        .held_changed(held("b"))
        .expect("held");
    model
        .identities_mut()
        .default_ended(&key("b"), DefaultEnding::Done);
    let _ = turn(&mut view, &mut model);
    assert!(view.window().get_id_snack_shown(), "control: it is up");
    assert!(
        view.window().get_id_snack_on_cards(),
        "control: on the page"
    );
    (view, model, clock)
}

/// The identity snackbar keeps its id and moves from the card page to
/// Chats' pane (the page closes), which draws it at the other Slint site:
/// the new instance reports the pointer off, so a rest under it is
/// replayed again.
fn identity_snackbar_to_chats(view: &mut View, model: &mut UiModel) {
    view.window().set_cards_page(CardsPage::None);
    let _ = turn(view, model);
    assert!(view.window().get_id_snack_shown(), "control: still up");
    assert!(!view.window().get_id_snack_on_cards(), "control: on Chats");
}

fn identity_snack_centre(view: &View) -> slint::LogicalPosition {
    let bar = ElementHandle::find_by_element_type_name(view.window(), "Snackbar")
        .next()
        .expect("the identity snackbar is drawn");
    let (at, size) = (bar.absolute_position(), bar.size());
    slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
}

/// A snackbar that Slint re-creates at another site while its id stays
/// still waits under a pointer that has not moved: the conversation's
/// moving into the reader, and the identity's moving from a card page to
/// Chats. Each site's instance starts with the pointer report off, and the
/// replay is what sets it, so the render's key for the slot must change
/// with the site. Mutation: `replay_pointer`'s tuple without the reader
/// and the card-page flags.
#[test]
fn a_snackbar_site_change_under_a_resting_pointer_still_waits() {
    let spot = snack_spot_in_reader();
    let (mut view, mut model, clock, handles) = ten_rows();
    pointer_to(&view, Some(spot));
    dismiss(&mut view, &mut model, &handles, 2);
    advance_ms(&mut view, &mut model, &clock, 100);
    view.window().set_reader_open(true);
    advance_ms(&mut view, &mut model, &clock, 100);
    view.window().set_focus_id("header-title".into());
    advance(&mut view, &mut model, &clock, 10);
    assert!(
        view.window().get_snack_pointer_on(),
        "the reader's instance reports the pointer"
    );
    assert!(model.snackbar().is_some(), "held past 6 s over the reader");

    let spot = {
        let (mut view, mut model, _) = change_snackbar_on_a_card_page();
        identity_snackbar_to_chats(&mut view, &mut model);
        identity_snack_centre(&view)
    };
    let (mut view, mut model, clock) = change_snackbar_on_a_card_page();
    pointer_to(&view, Some(spot));
    identity_snackbar_to_chats(&mut view, &mut model);
    assert!(
        view.window().get_id_snack_pointer_on(),
        "Chats' instance reports the pointer"
    );
    // The wait itself: well past the snackbar's time under a pointer that
    // has not moved, it is still up and has asked for no close.
    advance(&mut view, &mut model, &clock, 10);
    assert!(view.window().get_id_snack_shown(), "still drawn");
    assert!(
        !view.take_identity_intents().iter().any(|i| matches!(
            i,
            interweave_human_ui_model::IdentityIntent::SnackbarClosed(_)
        )),
        "no close asked while the pointer rests on it"
    );
}

/// The other direction: a pointer that left while no snackbar was drawn
/// holds nothing of the next. Moved elsewhere in the window, and gone from
/// the window, each after a first snackbar held and closed. Mutation: the
/// position kept when the pointer exits (`set_pointer(None)` ignored).
#[test]
fn a_pointer_that_left_while_no_snackbar_was_up_holds_the_next_not() {
    for leaves in [
        Some(slint::LogicalPosition::new(1.0, 1.0)),
        None::<slint::LogicalPosition>,
    ] {
        let (mut view, mut model, clock, handles) = pointer_rests_where_it_will_appear();
        view.window().set_focus_id("header-title".into());
        advance(&mut view, &mut model, &clock, 3);
        assert!(view.window().get_snack_pointer_on(), "control: held");
        // The first snackbar goes at its cap, with the pointer on it.
        advance(&mut view, &mut model, &clock, 120);
        assert!(model.snackbar().is_none(), "control: the cap");
        assert!(!view.window().get_snack_pointer_on(), "reset with it");
        pointer_to(&view, leaves);
        dismiss(&mut view, &mut model, &handles, 6);
        advance_ms(&mut view, &mut model, &clock, 100);
        view.window().set_focus_id("header-title".into());
        advance(&mut view, &mut model, &clock, 1);
        assert!(!view.window().get_snack_pointer_on(), "{leaves:?}");
        advance(&mut view, &mut model, &clock, 6);
        assert!(model.snackbar().is_none(), "{leaves:?}: closed in 6 s");
    }
}

/// With a button down the move is not replayed: it would be a drag's.
/// Mutation: the pressed check dropped.
#[test]
fn no_move_is_replayed_while_a_button_is_down() {
    let spot = snack_spot();
    let (mut view, mut model, _clock, handles) = ten_rows();
    pointer_to(&view, Some(spot));
    view.set_pointer_pressed(true);
    dismiss(&mut view, &mut model, &handles, 2);
    assert!(!view.window().get_snack_pointer_on(), "nothing replayed");
}

/// A replayed move reaches Slint as any move does: no row's swipe starts
/// or ends, nothing is dismissed or undone, and keyboard mode and focus
/// stay. Mutation: the replay sent as a press.
#[test]
fn a_replayed_pointer_starts_no_swipe_and_changes_no_focus_mode() {
    let spot = snack_spot();
    let (mut view, mut model, _clock, handles) = ten_rows();
    pointer_to(&view, Some(spot));
    view.window().global::<FocusMode<'_>>().set_keyboard(true);
    dismiss(&mut view, &mut model, &handles, 2);
    let focus = view.window().get_focus_id();
    let rows = view.window().get_messages().row_count();
    // More snackbars, each replacing the last under the same pointer.
    dismiss(&mut view, &mut model, &handles, 6);
    assert!(view.window().get_snack_pointer_on(), "control: replayed");
    assert!(
        view.window().global::<FocusMode<'_>>().get_keyboard(),
        "keyboard mode kept"
    );
    assert!(!focus.is_empty(), "control: a row held focus");
    // Neither a swipe's dismiss nor a tap's Undo ran: the rows are what
    // they were before the replacement, and its snackbar is up.
    assert_eq!(view.window().get_messages().row_count(), rows);
    assert!(model.snackbar().is_some(), "not dismissed by a swipe");
}

/// (e): the window losing the system's focus changes nothing: the clock
/// does not start with focus in the span. Mutation: focus read as empty
/// while the window is inactive.
#[test]
fn a_deactivated_window_starts_no_clock() {
    let (mut view, mut model, clock, handles) = dismissed_third();
    view.window()
        .window()
        .dispatch_event(WindowEvent::WindowActiveChanged(false));
    advance(&mut view, &mut model, &clock, 10);
    assert!(model.snackbar().is_some(), "still up");
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("item:{}", handles[3]),
        "focus-id untouched"
    );
}

/// (f): nothing focused as it appears: the span is the Undo alone, so
/// focus on a row runs the clock and focus on the Undo holds it.
/// Mutation: an empty focus taken as the anchor.
#[test]
fn with_nothing_focused_the_span_is_the_undo_alone() {
    for on_undo in [false, true] {
        let (mut view, mut model, clock, handles) = ten_rows();
        dismiss(&mut view, &mut model, &handles, 2);
        // Focus was gone before the clock's first look.
        view.window().set_focus_id("".into());
        advance_ms(&mut view, &mut model, &clock, 100);
        if on_undo {
            view.window().set_focus_id("undo".into());
        } else {
            view.window()
                .set_focus_id(format!("item:{}", handles[9]).into());
        }
        advance(&mut view, &mut model, &clock, 8);
        assert_eq!(
            model.snackbar().is_none(),
            !on_undo,
            "on the Undo: {on_undo}"
        );
    }
}

/// (g): a replacement snackbar takes its anchor from where focus is
/// then. The anchor is the row Dismiss put focus on; a second Dismiss of
/// that row replaces the snackbar (a new id, a fresh clock), whose anchor
/// is taken from the focus the second Dismiss left, not from the old row.
/// This does not reach the replacement of an anchor that leaves while the
/// snackbar stays up: a Dismiss opens a new snackbar. A Cancel's answer
/// that arrives after the snackbar was opened reaches it
/// (`an_anchor_that_leaves_*`, below), and the unit tests of `snack_wait.rs`
/// hold each rule. No mutation is named: the one tried, the new clock
/// seeded with the old anchor's key, is replaced by `in_span` as that row
/// is gone, so it passes too.
#[test]
fn an_anchor_whose_row_leaves_is_taken_again_where_focus_goes() {
    let (mut view, mut model, clock, handles) = dismissed_third();
    // Focus is on the fourth row, the anchor; dismiss that row too.
    dismiss(&mut view, &mut model, &handles, 3);
    advance_ms(&mut view, &mut model, &clock, 100);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("item:{}", handles[4]),
        "focus went to the next row"
    );
    // A row still drawn above the new anchor: outside.
    view.window()
        .set_focus_id(format!("item:{}", handles[1]).into());
    advance(&mut view, &mut model, &clock, 8);
    assert!(model.snackbar().is_none(), "the row before the new anchor");
}

/// Acceptance 24 (h): the composer is declared after the snackbar, so it
/// is past the span: focus moved on from the Undo to it closes the
/// snackbar 6 s later (no channel line is drawn in a direct conversation,
/// the composer is the first control after the snackbar). Mutation: the
/// action ranked after the composer (the old "later than everything").
#[test]
fn focus_moved_on_from_the_undo_to_the_composer_closes_it_six_seconds_later() {
    let (mut view, mut model, clock, _) = dismissed_third();
    view.window().set_focus_id("undo".into());
    advance(&mut view, &mut model, &clock, 10);
    assert!(model.snackbar().is_some(), "on the Undo, held");
    view.window().set_focus_id("composer".into());
    advance(&mut view, &mut model, &clock, 5);
    assert!(model.snackbar().is_some(), "5 s of 6");
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.snackbar().is_none(), "6 s after the composer");
}

/// Acceptance 24, "a menu takes its opener's place", in a conversation:
/// the header's overflow button is before the rows, outside the span, and
/// its open menu takes focus on an item that counts as the button. The
/// snackbar closes 6 s after focus first left the span, with the menu open
/// all that time. Mutation: the header's items' opener mapped to the Undo
/// (the item judged in the span, held to two minutes).
#[test]
fn an_open_header_menu_counts_as_its_button_outside_the_span() {
    let (mut view, mut model, clock, _) = dismissed_third();
    view.window().set_focus_id("header-title".into());
    advance(&mut view, &mut model, &clock, 1);
    let label = placeholder_en::text(UiText::MoreOptions);
    ElementHandle::find_by_accessible_label(view.window(), label)
        .next()
        .expect("the overflow button")
        .invoke_accessible_default_action();
    // The menu takes focus on its first item once it is in the window.
    for _ in 0..12 {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(35));
        slint::platform::update_timers_and_animations();
    }
    let on = view.window().get_focus_id().to_string();
    assert!(
        [
            "hide-conversation",
            "share-card",
            "details",
            "leave-channel"
        ]
        .contains(&on.as_str()),
        "control: focus is on an item of the open menu: {on}"
    );
    advance(&mut view, &mut model, &clock, 4);
    assert!(model.snackbar().is_some(), "5 s after it left the span");
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.snackbar().is_none(), "6 s after, the menu open");
}

/// Whether message row `index` of `count` is drawn inside the window.
fn in_view(view: &View, index: usize, count: usize) -> bool {
    let window = view.window().window();
    let height = window.size().to_logical(window.scale_factor()).height;
    i_slint_backend_testing::ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .any(|e| {
            e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem)
                && e.accessible_item_selectable() != Some(true)
                && e.accessible_item_index() == Some(index)
                && e.accessible_item_count() == Some(count)
                && e.absolute_position().y >= 0.0
                && e.absolute_position().y + e.size().height <= height
        })
}

/// Acceptance 24, "a scrolled-out anchor has not left": after a Dismiss in
/// a long conversation the wheel scrolls the row focus landed on out of
/// view. Ten seconds later the snackbar is still shown, the list has not
/// been scrolled back and focus is still on the row. A row that left would
/// leave focus on a control that is no longer ranked, and the time would
/// run. What this does not pin: that a ranking read from the viewport
/// would fail it (there is none to mutate: `ConversationPage` reads the
/// model's rows only), so it is the observable of that, not a mutation
/// test.
#[test]
fn a_scrolled_out_anchor_has_not_left() {
    const MANY: i64 = 40;
    let clock: Clock = Rc::new(Cell::new(Instant::now()));
    let mut view = view();
    let c = Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 600.0));
    let mut model = UiModel::new();
    let alice = peer();
    for n in 1..=MANY {
        read(&mut model, n, &alice, &format!("message number {n}"));
    }
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let handles: Vec<i32> = (0..40).map(|i| handle(&view, i)).collect();
    dismiss(&mut view, &mut model, &handles, 30);
    advance_ms(&mut view, &mut model, &clock, 100);
    let anchor = format!("item:{}", handles[31]);
    assert_eq!(view.window().get_focus_id().as_str(), anchor, "control");
    // The dismissed row is gone: the anchor is the 31st of 39.
    advance(&mut view, &mut model, &clock, 1);
    assert!(in_view(&view, 30, 39), "control: the anchor's row is shown");
    view.window()
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(195.0, 300.0),
            delta_x: 0.0,
            delta_y: 100_000.0,
        });
    advance(&mut view, &mut model, &clock, 1);
    assert!(!in_view(&view, 30, 39), "control: scrolled out of view");
    advance(&mut view, &mut model, &clock, 10);
    assert!(model.snackbar().is_some(), "still shown 10 s later");
    assert!(!in_view(&view, 30, 39), "the app has not scrolled it back");
    assert_eq!(view.window().get_focus_id().as_str(), anchor, "focus too");
}

// --- An anchor that leaves the page (acceptance 24) -----------------------

/// A message to `to`, pending, its text holding a link.
fn pending(model: &mut UiModel, row: i64, to: &TransportIdentity, text: &str) {
    model.sent(
        RowId::from_stored(row),
        &Destination::Direct {
            peer: to.clone(),
            endpoint: Some(human()),
        },
        HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{:032x}", u128::try_from(row).expect("positive")),
            text: text.to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        u64::try_from(row).expect("positive"),
    );
}

const WIDTH: f32 = 360.0;
const WINDOW: f32 = 400.0;

/// An Android touch swipe: what the row's handler reports.
fn swipe(view: &View, key: &str, dx: f32, steps: u32) {
    let window = view.window();
    for i in 1..=steps {
        #[allow(clippy::cast_precision_loss)]
        let f = i as f32 / steps as f32;
        window.invoke_swipe_moved(
            key.into(),
            200.0,
            300.0,
            200.0 + dx * f,
            300.0,
            WIDTH,
            WINDOW,
        );
    }
    window.invoke_swipe_ended(key.into());
}

/// Rows 1, 2, 4 and 5 read and row 3 pending with a link in it, in a window
/// that draws them all. The Cancel of row 3 is raised by a touch swipe, as
/// the root does (`cancel_requested`), and not answered. Then row 2 is
/// dismissed from its menu, which opens the snackbar under test after the
/// Cancel was issued: focus lands on the pending row, which still stands
/// (the slide-out holds it out, and the model keeps it until the facade
/// answers), and the clock has taken it as the anchor.
fn cancel_in_flight() -> (View, UiModel, Clock, Vec<i32>, Intent) {
    let clock: Clock = Rc::new(Cell::new(Instant::now()));
    let mut view = view();
    let c = Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(900.0, 1200.0));
    let mut model = UiModel::new();
    let alice = peer();
    read(&mut model, 1, &alice, "one");
    read(&mut model, 2, &alice, "two");
    pending(
        &mut model,
        3,
        &alice,
        "out, see [this](https://example.com/a)",
    );
    read(&mut model, 4, &alice, "four");
    read(&mut model, 5, &alice, "five");
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let handles: Vec<i32> = (0..5).map(|i| handle(&view, i)).collect();
    swipe(&view, &format!("m:{}", handles[2]), -170.0, 8);
    let intents = turn(&mut view, &mut model);
    let Some(cancel @ Intent::Cancel(row)) = intents.first().cloned() else {
        panic!("Cancel at commit: {intents:?}");
    };
    model.cancel_requested(row);
    assert_eq!(
        view.window().get_messages().row_count(),
        5,
        "control: the slid-out row is still one of the model's"
    );
    dismiss(&mut view, &mut model, &handles, 1);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("item:{}", handles[2]),
        "control: focus is on the pending row, the anchor"
    );
    advance_ms(&mut view, &mut model, &clock, 100);
    (view, model, clock, handles, cancel)
}

/// The facade answers the Cancel: it succeeded. The snackbar opened since
/// stays (`UiModel::cancelled`), and the row leaves the page with focus
/// moving to the next row if it was inside the row.
fn cancel_answered(view: &mut View, model: &mut UiModel, clock: &Clock, cancel: &Intent) {
    let Intent::Cancel(row) = cancel else {
        panic!("a Cancel");
    };
    model.client_event(ClientEvent::Outbound(OutboundUpdate {
        row: *row,
        app_message_id: AppMessageId::parse(format!("{:032x}", 3)).expect("id"),
        status: OutboundStatus::Cancelled {
            may_have_reached: false,
        },
        last_code: None,
    }));
    model.cancelled(*row, true);
    // The first render starts the row's space closing, the next ends it.
    advance(view, model, clock, 2);
    assert_eq!(
        view.window().get_messages().row_count(),
        3,
        "control: the row left the page, the dismissed one with it"
    );
}

/// Acceptance 24, "an anchor that leaves the page", with focus on the
/// composer, which is after the Undo: the pending anchor row leaves as the
/// Cancel is answered while the snackbar shows, which neither restarts nor
/// stops the time: it closes 6 s after focus reached the composer (the
/// answer takes 2 s of the view's clock to settle).
/// Mutation: the anchor taken again from focus where it leaves (the
/// composer becomes the anchor, its own span, and the snackbar is held to
/// two minutes).
#[test]
fn an_anchor_that_leaves_with_focus_on_the_composer_leaves_the_time_running() {
    let (mut view, mut model, clock, _, cancel) = cancel_in_flight();
    view.window().set_focus_id("composer".into());
    advance_ms(&mut view, &mut model, &clock, 100);
    cancel_answered(&mut view, &mut model, &clock, &cancel);
    advance(&mut view, &mut model, &clock, 3);
    assert!(model.snackbar().is_some(), "5 s after the composer");
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.snackbar().is_none(), "6 s after it");
}

/// With focus on the row after the anchor, the row leaving, the span is
/// that row and the Undo: still shown 10 s after. Mutation: the
/// replacement taken as the last control of the page rather than the
/// nearest (the row focus is on would be before it).
#[test]
fn an_anchor_that_leaves_keeps_focus_on_a_row_further_down_in_the_span() {
    let (mut view, mut model, clock, handles, cancel) = cancel_in_flight();
    view.window()
        .set_focus_id(format!("item:{}", handles[3]).into());
    advance_ms(&mut view, &mut model, &clock, 100);
    cancel_answered(&mut view, &mut model, &clock, &cancel);
    advance(&mut view, &mut model, &clock, 10);
    assert!(model.snackbar().is_some(), "10 s after the row left");
}

/// With focus on the row's link, which leaves with the row, focus goes to
/// the next row (message-swipe section 7, as the answer moves it), which
/// takes the anchor: the snackbar is still shown 10 s later, and closes 6 s
/// after focus is above that row. Mutation: the replacement taken as the
/// action alone (the next row is outside the span, and it closes 6 s
/// after).
#[test]
fn an_anchor_that_leaves_with_focus_on_its_link_gives_the_anchor_to_the_next_row() {
    let (mut view, mut model, clock, handles, cancel) = cancel_in_flight();
    let link = tab_to(&view, &format!("link:{}:", handles[2]));
    advance_ms(&mut view, &mut model, &clock, 100);
    cancel_answered(&mut view, &mut model, &clock, &cancel);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("item:{}", handles[3]),
        "control: focus went to the next row from {link}"
    );
    advance(&mut view, &mut model, &clock, 10);
    assert!(model.snackbar().is_some(), "10 s after the row left");
    // The next row is the anchor: the row before it is outside the span.
    view.window()
        .set_focus_id(format!("item:{}", handles[0]).into());
    advance(&mut view, &mut model, &clock, 5);
    assert!(model.snackbar().is_some(), "5 s of 6");
    advance(&mut view, &mut model, &clock, 2);
    assert!(model.snackbar().is_none(), "6 s after it");
}

/// A snackbar with no action keeps its fixed time: Copy's confirmation
/// replaces the Dismiss's, and with the view's clock never stepped only
/// the fixed timer can close it. Mutation: the clock used for every
/// snackbar.
#[test]
fn a_snackbar_without_an_action_closes_at_its_fixed_time() {
    let (mut view, mut model, _, handles) = ten_rows();
    dismiss(&mut view, &mut model, &handles, 2);
    let open = model.conversations()[0].key.clone();
    model.message_copied(open);
    let _ = turn(&mut view, &mut model);
    let copied = model.snackbar().expect("Copy's snackbar");
    assert!(!copied.undo, "control: it has no action");
    assert!(!view.snack_clock_running(), "no clock for it");
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(5_000));
    let _ = turn(&mut view, &mut model);
    assert!(model.snackbar().is_some(), "up for 6 s");
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1_100));
    let _ = turn(&mut view, &mut model);
    assert!(model.snackbar().is_none(), "then closed");
}

// --- The windowed start, the wheel and real focus (acceptance 24) ---------

/// A few frames' worth of the toolkit's work: the testing backend draws
/// nothing, so each frame's layout is forced by reading where the
/// elements stand, as a draw would.
fn settle(view: &View) {
    for _ in 0..4 {
        slint::platform::update_timers_and_animations();
        for element in i_slint_backend_testing::ElementQuery::from_root(view.window()).find_all() {
            let _ = element.absolute_position();
        }
    }
}

/// The root's part in the windowed mode: the view's window reports
/// applied, then the model drawn.
fn apply(view: &mut View, model: &mut UiModel) {
    settle(view);
    for event in view.take_window_events() {
        model.window_event(event);
    }
    view.render(model);
}

/// A `turn` that also carries the window's reports, as the shipped root
/// does.
fn turn_windowed(view: &mut View, model: &mut UiModel) -> Vec<Intent> {
    let out = turn(view, model);
    apply(view, model);
    out
}

/// `secs` one-second steps, windowed.
fn advance_windowed(view: &mut View, model: &mut UiModel, clock: &Clock, secs: u64) {
    for _ in 0..secs {
        clock.set(clock.get() + Duration::from_millis(1_000));
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(150));
        slint::platform::update_timers_and_animations();
        let _ = turn_windowed(view, model);
    }
}

/// `n` read rows from one peer in a model that started windowed, as the
/// shipped app's does (the rows arrive as a page), opened in a 390 x 600
/// window; the rows' handles, oldest first.
fn windowed_read(n: i64) -> (View, UiModel, Clock, Vec<i32>) {
    use interweave_human_ui_model as m;
    let clock: Clock = Rc::new(Cell::new(Instant::now()));
    let mut view = view();
    let c = Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 600.0));
    let alice = peer();
    let mut model = UiModel::new();
    model.started(
        Vec::new(),
        vec![m::StoredSummary {
            conversation: direct(&alice),
            unread: u64::try_from(n).expect("positive"),
            kept: 0,
            newest: Some(m::NewestRow {
                table: m::Table::Unread,
                row: RowId::from_stored(n),
                received_at: u64::try_from(n).expect("positive"),
                preview: m::preview::cut("newest"),
                card: false,
            }),
        }],
        Some(RowId::from_stored(i64::MAX)),
    );
    view.select(direct(&alice));
    let _ = view.take_events(&model);
    view.render(&model);
    apply(&mut view, &mut model);
    let mut asks = model.take_page_asks();
    assert_eq!(asks.len(), 1, "control: the first page is asked: {asks:?}");
    let unread = (1..=n)
        .map(|r| m::ListedInbound {
            row: RowId::from_stored(r),
            origin: Origin::Direct {
                peer: alice.clone(),
                endpoint: human(),
            },
            envelope: HumanChatV2 {
                v: 2,
                kind: MessageKind::Text,
                app_message_id: format!("{:032x}", u128::try_from(r).expect("positive") + 1_000),
                text: format!("message number {r}"),
                reply_to: None,
                sent_at_ms: None,
                from_endpoint: None,
            },
            received_at: u64::try_from(r).expect("positive"),
        })
        .collect();
    model.page_arrived(m::PageRows {
        ask: asks.remove(0),
        unread,
        kept: Vec::new(),
        proposals: Vec::new(),
        end: m::PageEnd::Exhausted,
    });
    // Read, as a person reading down a conversation leaves them: a read
    // message offers Dismiss.
    for r in 1..=n {
        model.read(RowId::from_stored(r));
    }
    let _ = turn_windowed(&mut view, &mut model);
    let count = view.window().get_messages().row_count();
    assert_eq!(count, usize::try_from(n).expect("small"), "control: rows");
    let handles = (0..count).map(|i| handle(&view, i)).collect();
    (view, model, clock, handles)
}

/// One notch of a wheel, as a platform reports it, over the list.
fn notch(view: &View, delta_y: f32) {
    view.window()
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(195.0, 300.0),
            delta_x: 0.0,
            delta_y,
        });
    slint::platform::update_timers_and_animations();
}

/// The message rows as laid out: index, count, top and height.
fn drawn_rows(view: &View) -> String {
    let rows: Vec<String> = i_slint_backend_testing::ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .filter(|e| {
            e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem)
                && e.accessible_item_selectable() != Some(true)
        })
        .map(|e| {
            format!(
                "{:?}/{:?}@{:.0}+{:.0}",
                e.accessible_item_index(),
                e.accessible_item_count(),
                e.absolute_position().y,
                e.size().height
            )
        })
        .collect();
    rows.join(" ")
}

/// 40 read rows (the shipped, windowed model), focus taken to one in view
/// by Tab (a dismissed row's neighbour that focus lands on is such a row:
/// `a_dismiss_snackbar_waits_while_focus_stays_where_dismiss_put_it`);
/// then `notches` notches of `delta_y` over the list, the pointer off it,
/// ten seconds on. Returns whether that row is still in view and where
/// the next Tab lands.
fn wheel_then_tab(notches: usize, delta_y: f32) -> (bool, String) {
    let (mut view, mut model, clock, handles) = windowed_read(40);
    // The windowed list opens at its newest end, rows 34 to 39 in view; Tab
    // takes focus to the 38th.
    tab_to(&view, &format!("item:{}", handles[37]));
    advance_windowed(&mut view, &mut model, &clock, 1);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("item:{}", handles[37]),
        "control"
    );
    assert!(
        in_view(&view, 37, 40),
        "control: the focused row is in view before the wheel; drawn: {}",
        drawn_rows(&view)
    );
    for _ in 0..notches {
        notch(&view, delta_y);
        let _ = turn_windowed(&mut view, &mut model);
    }
    view.window()
        .window()
        .dispatch_event(WindowEvent::PointerExited);
    advance_windowed(&mut view, &mut model, &clock, 10);
    let shown = in_view(&view, 37, 40);
    key(&view, Key::Tab);
    (shown, view.window().get_focus_id().to_string())
}

/// Control for the test below: a wheel that leaves the anchor's row in
/// view leaves focus on it, so the next Tab goes on from it.
#[test]
fn a_wheel_that_keeps_the_focused_row_in_view_leaves_focus_on_it() {
    let (shown, landed) = wheel_then_tab(0, 0.0);
    assert!(shown, "control: the row is still in view");
    assert!(
        landed.starts_with("item:") || landed.starts_with("action:"),
        "Tab went on from the anchor's row, got {landed}"
    );
}

/// F2 of the UX run: the wheel scrolling the anchor's row out of view
/// leaves the keyboard focus on it (message-swipe section 6, "a control
/// scrolled out of view stays the anchor"; acceptance 24). Read as Slint
/// holds it, not as `focus-id` says: `focus-id` is written as a control
/// GAINS focus, so only where the next Tab lands shows focus lost. The
/// model is the shipped one (started windowed), the notches small and
/// many, the pointer then off the list.
///
/// FAILS, and is ignored, because the toolkit does it: i-slint-core
/// 1.18.1 `window.rs` drops the focus item at the start of every pointer
/// event (line 846) and key event (line 1306) while it is clipped out of
/// view, a row scrolled out of a Flickable included, though the same
/// crate lets Tab walk onto such a row (`is_visible_or_clipped_by_flickable`,
/// line 1608). The row's element is alive; no code of ours drops it.
/// Decided 2026-12-14 (architect-cto): the vendored patch of
/// i-slint-core is deferred, the design stands, and this clause of
/// acceptance 24 is carried to the owner's release gate as not met and
/// toolkit-limited; the record is the plan's section 18 ("Found after the
/// close, from ux-designer's run of the message-swipe design's acceptance
/// 24"). Un-ignore when the toolkit keeps focus on a control clipped out
/// of view, by a Slint release or a vendored patch.
#[test]
#[ignore = "Slint 1.18.1 drops focus from a control clipped out of view at the next input event (window.rs:846, :1306); carried to the release gate as not met and toolkit-limited (plan section 18, ruled 2026-12-14); un-ignore when the toolkit keeps that focus"]
fn the_wheel_scrolling_the_focused_row_out_leaves_focus_on_it() {
    let (shown, landed) = wheel_then_tab(8, 120.0);
    assert!(!shown, "control: the wheel took its row out of view");
    assert!(
        landed.starts_with("item:") || landed.starts_with("action:"),
        "Tab went on from the anchor's row, got {landed}"
    );
}

/// Swipe spec section 11 item 19, the third run: Dismiss chosen from
/// another row's menu while a swiped Cancel waits is another action's
/// result, which ends the hold at once (section 8, "The hold ends"): the
/// Cancel's row springs back before 1.5 s, still pending. Mutation: the
/// hold ended by its bound alone (the row stays out).
#[test]
fn another_rows_dismiss_springs_a_waiting_cancels_row_back_at_once() {
    let clock: Clock = Rc::new(Cell::new(Instant::now()));
    let mut view = view();
    let c = Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    let mut model = UiModel::new();
    let alice = peer();
    read(&mut model, 1, &alice, "one");
    read(&mut model, 2, &alice, "two");
    pending(&mut model, 3, &alice, "out");
    view.select(direct(&alice));
    let _ = turn(&mut view, &mut model);
    let handles: Vec<i32> = (0..3).map(|i| handle(&view, i)).collect();
    let started = Instant::now();
    swipe(&view, &format!("m:{}", handles[2]), -170.0, 8);
    let intents = turn(&mut view, &mut model);
    let Some(Intent::Cancel(row)) = intents.first().cloned() else {
        panic!("Cancel at commit: {intents:?}");
    };
    model.cancel_requested(row);
    view.render(&model);
    assert!(
        (view.window().get_swipe_offset() + WIDTH).abs() < 0.01,
        "control: held out while the Cancel waits"
    );
    dismiss(&mut view, &mut model, &handles, 1);
    assert!(
        started.elapsed() < Duration::from_millis(1_500),
        "control: inside the bound"
    );
    assert!(
        view.window().get_swipe_offset().abs() < 0.01,
        "sprung back at the Dismiss"
    );
    assert_eq!(view.window().get_messages().row_count(), 3, "still pending");
}
