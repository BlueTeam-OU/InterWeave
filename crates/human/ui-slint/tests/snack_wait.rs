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

use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{Origin, Received};
use interweave_human_core::RowId;
use interweave_human_ui_model::{ConversationKey, Intent, RuntimeHost, UiModel};
use interweave_human_ui_slint::{View, ViewEvent};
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
/// This does not reach the re-anchor branch (one snackbar staying up
/// while its anchor's control leaves): every way a row leaves in a
/// conversation here opens a new snackbar, so that branch is held by the
/// unit test `an_anchor_that_left_the_page_is_taken_again`
/// (`snack_wait.rs`), not by this view test. No mutation is named: the
/// one tried, the new clock seeded with the old anchor's key, is reset to
/// untaken by `in_span` as that row is gone, so it passes too.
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
