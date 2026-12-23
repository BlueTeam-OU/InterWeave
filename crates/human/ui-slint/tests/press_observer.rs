// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What the toolkit tells a `TouchArea` that holds a whole window of the
//! presses its children take: the premise of each window's
//! `KeyboardScope`, which ends keyboard mode as a touch ends on Android
//! (design/2026-10-16-android-look.md section 7). A small window of its
//! own, the views' controls' kinds under one such area, driven by touch
//! points as the Android backend gives them (`InternalEvent::Touch`,
//! i-slint-backend-android-activity 1.18.1 `MotionAction::Down`/`Up`)
//! and by the plain pointer events a mouse's hover makes there
//! (`HoverMove` as `PointerMoved`).
//!
//! What this proves: the order and the values the toolkit gives the
//! area's `has-hover`, and that the area changes nothing its children
//! are given. NOT proved: a device's own event stream, which only an
//! Android run shows.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::time::Duration;

use i_slint_core::input::TouchPhase;
use i_slint_core::platform::InternalEvent;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle as _, LogicalPosition};

mod window {
    #![allow(missing_docs)]
    // Slint 1.19 warns, as a deprecation, on a `slint!` with no
    // `#[edition]` or one older than 1.19. The probe stands for the views,
    // which build.rs compiles with no edition and so with 1.18's language
    // behaviour. Raising both to 1.19 changes layout, Flickable, default
    // geometry and states, so it is a migration of its own, not part of
    // the toolkit bump.
    #![allow(deprecated)]
    slint::slint! {
        export component Probe inherits Window {
            width: 300px;
            height: 400px;
            // The area under test, on or off: off, the window is the
            // control the children's results are compared with.
            in property <bool> observe: true;
            in-out property <int> rises;
            in-out property <int> falls;
            in-out property <int> taps;
            in-out property <float> caret-x: -1;
            out property <bool> field-focused: field.has-focus;
            out property <length> flick-y: flick.content-y;
            out property <int> swipes;
            TouchArea {
                enabled: root.observe;
                changed has-hover => {
                    if (self.has-hover) { root.rises += 1; } else { root.falls += 1; }
                }
                VerticalLayout {
                    field := TextInput {
                        height: 100px;
                        text: "abcdef";
                        cursor-position-changed(p) => { root.caret-x = p.x / 1px; }
                    }
                    TouchArea {
                        height: 100px;
                        clicked => { root.taps += 1; }
                    }
                    flick := Flickable {
                        height: 100px;
                        content-height: 1000px;
                        Rectangle { height: 1000px; }
                    }
                    SwipeGestureHandler {
                        height: 100px;
                        handle-swipe-left: true;
                        swiped => { root.swipes += 1; }
                        TouchArea {}
                    }
                }
            }
        }
    }
}
use window::Probe;

fn probe(observe: bool) -> Probe {
    thread_local! {
        static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if !PLATFORM.with(|set| set.replace(true)) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let p = Probe::new().unwrap();
    p.set_observe(observe);
    p.show().unwrap();
    turn();
    p
}

fn touch(p: &Probe, phase: TouchPhase, x: f32, y: f32) {
    p.window()
        .dispatch_event(WindowEvent::internal(InternalEvent::Touch {
            id: 0,
            position: i_slint_core::lengths::LogicalPoint::new(x, y),
            phase,
            // No sample time: the runtime takes the current animation tick, as for a mouse event.
            event_time: None,
            history: i_slint_core::input::TouchHistory::default(),
        }));
}

fn pointer(p: &Probe, event: WindowEvent) {
    p.window().dispatch_event(event);
}

fn turn() {
    slint::platform::update_timers_and_animations();
}

/// How many times `has-hover` rose and fell, as its change handler saw.
fn edges(p: &Probe) -> (i32, i32) {
    (p.get_rises(), p.get_falls())
}

/// A touch raises `has-hover` and its end lowers it, a text field taking
/// the touch included, and the field still takes focus and the caret: the
/// edge `KeyboardScope` ends keyboard mode on. Again at the same point.
#[test]
fn a_touch_on_a_text_field_rises_and_falls_and_the_field_takes_it() {
    let p = probe(true);
    assert_eq!(edges(&p), (0, 0));
    touch(&p, TouchPhase::Started, 290.0, 50.0);
    turn();
    assert_eq!(edges(&p), (1, 0), "the touch raised it");
    touch(&p, TouchPhase::Ended, 290.0, 50.0);
    turn();
    assert_eq!(edges(&p), (1, 1), "its end lowered it");
    assert!(p.get_field_focused(), "the field took focus");
    assert!(p.get_caret_x() > 0.0, "and the caret: {}", p.get_caret_x());
    touch(&p, TouchPhase::Started, 290.0, 50.0);
    turn();
    touch(&p, TouchPhase::Ended, 290.0, 50.0);
    turn();
    assert_eq!(edges(&p), (2, 2), "a second touch at the same point");
}

/// A tap whose down and up reach the window in one batch, with no turn
/// between, is seen whole: the window runs the change handlers before it
/// routes each pointer event (i-slint-core 1.18.1
/// `WindowInner::process_mouse_input`, `ensure_tree_instantiated`), so
/// the rise is handled before the release and the exit lower it.
#[test]
fn a_tap_in_one_batch_still_falls() {
    let p = probe(true);
    for (round, at) in [(1, 150.0), (2, 150.0), (3, 160.0)] {
        touch(&p, TouchPhase::Started, at, 150.0);
        touch(&p, TouchPhase::Ended, at, 150.0);
        turn();
        assert_eq!(edges(&p), (round, round), "tap {round} at {at}");
        assert_eq!(p.get_taps(), round);
    }
}

/// A mouse that hovers raises `has-hover` and never lowers it: on
/// Android a hover is a move (`HoverMove`), and nothing makes the exit
/// a touch's end does (`HoverExit` is unhandled). Its button is a touch
/// there (`MotionAction::Down`/`Up`), so a click falls as a touch does;
/// a hover after it rises again, and lowers nothing. The rise is a
/// touch's and a hover's alike, which is why the fall is the edge used.
#[test]
fn a_hover_never_falls_and_a_click_does() {
    let p = probe(true);
    pointer(
        &p,
        WindowEvent::PointerMoved {
            position: LogicalPosition::new(150.0, 150.0),
        },
    );
    turn();
    pointer(
        &p,
        WindowEvent::PointerMoved {
            position: LogicalPosition::new(160.0, 150.0),
        },
    );
    turn();
    assert_eq!(edges(&p), (1, 0), "a hover rose, once");
    touch(&p, TouchPhase::Started, 160.0, 150.0);
    turn();
    assert_eq!(edges(&p), (1, 0), "the button's down, already hovering");
    touch(&p, TouchPhase::Ended, 160.0, 150.0);
    turn();
    assert_eq!(edges(&p), (1, 1), "its up fell");
    pointer(
        &p,
        WindowEvent::PointerMoved {
            position: LogicalPosition::new(170.0, 150.0),
        },
    );
    turn();
    assert_eq!(
        edges(&p),
        (2, 1),
        "a hover after it rose, and lowered nothing"
    );
    assert_eq!(p.get_taps(), 1);
}

/// A desktop mouse's press while hovering moves neither edge: the desktop
/// ends keyboard mode in its winit filter instead (lib.rs
/// `press_ends_keyboard_mode`), and leaves the area off.
#[test]
fn a_desktop_press_while_hovering_moves_no_edge() {
    let p = probe(true);
    let at = LogicalPosition::new(160.0, 150.0);
    pointer(&p, WindowEvent::PointerMoved { position: at });
    turn();
    let hovered = edges(&p);
    let button = PointerEventButton::Left;
    pointer(
        &p,
        WindowEvent::PointerPressed {
            position: at,
            button,
        },
    );
    turn();
    pointer(
        &p,
        WindowEvent::PointerReleased {
            position: at,
            button,
        },
    );
    turn();
    assert_eq!(edges(&p), hovered);
    assert_eq!(p.get_taps(), 1);
}

fn children_given(observe: bool) -> (i32, f32, i32, bool, f32) {
    let p = probe(observe);
    touch(&p, TouchPhase::Started, 150.0, 150.0);
    turn();
    touch(&p, TouchPhase::Ended, 150.0, 150.0);
    turn();
    touch(&p, TouchPhase::Started, 150.0, 290.0);
    turn();
    for y in [280.0, 260.0, 240.0, 220.0] {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
        touch(&p, TouchPhase::Moved, 150.0, y);
        turn();
    }
    touch(&p, TouchPhase::Ended, 150.0, 220.0);
    turn();
    touch(&p, TouchPhase::Started, 250.0, 350.0);
    turn();
    for x in [230.0, 200.0, 150.0, 100.0, 50.0] {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
        touch(&p, TouchPhase::Moved, x, 350.0);
        turn();
    }
    touch(&p, TouchPhase::Ended, 50.0, 350.0);
    turn();
    touch(&p, TouchPhase::Started, 290.0, 50.0);
    turn();
    touch(&p, TouchPhase::Ended, 290.0, 50.0);
    turn();
    // Keys move no edge.
    let before = edges(&p);
    for text in ["\t", "x"] {
        pointer(&p, WindowEvent::KeyPressed { text: text.into() });
        pointer(&p, WindowEvent::KeyReleased { text: text.into() });
    }
    turn();
    assert_eq!(edges(&p), before, "observe {observe}: a key moved an edge");
    (
        p.get_taps(),
        p.get_flick_y(),
        p.get_swipes(),
        p.get_field_focused(),
        p.get_caret_x(),
    )
}

/// The area under everything changes nothing its children are given: a
/// tap, a drag that scrolls, a swipe and a touch on the field come out
/// the same with it and without it.
#[test]
fn the_children_are_given_the_same_with_the_area_and_without() {
    let without = children_given(false);
    assert!(
        without.0 == 1 && without.1 < 0.0 && without.2 == 1 && without.3,
        "control: {without:?}"
    );
    assert_eq!(children_given(true), without);
}
