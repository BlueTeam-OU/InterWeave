// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What more than one of these test binaries reads of a drawn window.

// Each test binary compiles this module whole and uses its own part.
#![allow(dead_code)]

use i_slint_backend_testing::{ElementHandle, ElementQuery, ElementRoot};

/// How far a focus ring reaches outside its control, as app.slint's
/// `FocusMode.ring-reach` says and each `FocusRing` is placed;
/// `ring_reach_is_where_the_ring_is_drawn` in cards.rs holds this, the
/// global and one drawn ring (a `FocusLine`'s) equal.
pub(crate) const REACH: f32 = 5.0;

/// An element's box in the window: left, top, right, bottom.
pub(crate) struct Edges {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
}

impl Edges {
    pub(crate) fn of(e: &ElementHandle) -> Self {
        let (at, size) = (e.absolute_position(), e.size());
        Self {
            left: at.x,
            top: at.y,
            right: at.x + size.width,
            bottom: at.y + size.height,
        }
    }

    fn centre(&self) -> (f32, f32) {
        (
            f32::midpoint(self.left, self.right),
            f32::midpoint(self.top, self.bottom),
        )
    }

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
    }
}

/// The one focus ring drawn, if any: it shows only for keyboard focus.
pub(crate) fn shown_ring(window: &impl ElementRoot) -> Option<ElementHandle> {
    ElementQuery::from_root(window)
        .find_all()
        .into_iter()
        .find(|e| e.type_name().as_deref() == Some("FocusRing") && e.computed_opacity() > 0.0)
}

/// The drawn text within the shown focus ring's reach of its control: a
/// ring 5 px outside the control draws over a neighbour laid out nearer
/// than that (the own card's fingerprint under its label at 2 px, A40
/// 2026-11-03). Text inside the control's box is its own. `None` when no
/// ring is shown, so a walk cannot pass a stop it never checked.
pub(crate) fn ring_overdraws(window: &impl ElementRoot) -> Option<Vec<String>> {
    let ring = Edges::of(&shown_ring(window)?);
    let elements = ElementQuery::from_root(window).find_all();
    // A text for a screen reader only is clipped to a 1 px point, which
    // centres it there (app.slint's announcement slots, the Messages
    // heading): it is said and never seen.
    let points: Vec<_> = elements
        .iter()
        .filter(|e| Edges::near((e.size().width, e.size().height), (1.0, 1.0)))
        .map(|e| Edges::of(e).centre())
        .collect();
    let over = elements
        .iter()
        .filter(|e| e.type_name().as_deref() == Some("Text") && e.computed_opacity() > 0.0)
        .filter_map(|e| {
            let text = Edges::of(e);
            let said_only = points.iter().any(|p| Edges::near(*p, text.centre()));
            let drawn = text.right > text.left && text.bottom > text.top;
            let touches = text.left < ring.right
                && text.right > ring.left
                && text.top < ring.bottom
                && text.bottom > ring.top;
            let own = text.left >= ring.left + REACH
                && text.right <= ring.right - REACH
                && text.top >= ring.top + REACH
                && text.bottom <= ring.bottom - REACH;
            (!said_only && drawn && touches && !own).then(|| {
                format!(
                    "{:?} at ({}, {})-({}, {}) under the ring ({}, {})-({}, {})",
                    e.accessible_label().or_else(|| e.id()),
                    text.left,
                    text.top,
                    text.right,
                    text.bottom,
                    ring.left,
                    ring.top,
                    ring.right,
                    ring.bottom,
                )
            })
        })
        .collect();
    Some(over)
}

/// Each scroll area holding the shown ring's control that cuts the ring:
/// a `Flickable` clips, so a control in one keeps a ring's reach of room
/// inside it, or its ring is drawn without the sides that fall outside
/// (the refusal screen's path, seen rendered in j83). A scroll area holds
/// the control when the ring is among its descendants (each `FocusRing`
/// sits beside its control), so an overlay drawn over another view's list
/// is not judged by that list (#547 F2). `None` when no ring is shown, as
/// for [`ring_overdraws`].
pub(crate) fn ring_cut(window: &impl ElementRoot) -> Option<Vec<String>> {
    let ring = Edges::of(&shown_ring(window)?);
    let shown = |e: &ElementHandle| {
        e.type_name().as_deref() == Some("FocusRing") && e.computed_opacity() > 0.0
    };
    let cut = ElementQuery::from_root(window)
        .find_all()
        .into_iter()
        .filter(|e| e.type_name().as_deref() == Some("Flickable"))
        .filter(|e| {
            e.query_descendants()
                .match_predicate(shown)
                .find_first()
                .is_some()
        })
        .filter_map(|e| {
            let area = Edges::of(&e);
            let inside = ring.left >= area.left
                && ring.right <= area.right
                && ring.top >= area.top
                && ring.bottom <= area.bottom;
            (!inside).then(|| {
                format!(
                    "{:?} ({}, {})-({}, {}) cuts the ring ({}, {})-({}, {})",
                    e.id(),
                    area.left,
                    area.top,
                    area.right,
                    area.bottom,
                    ring.left,
                    ring.top,
                    ring.right,
                    ring.bottom,
                )
            })
        })
        .collect();
    Some(cut)
}

/// Ctrl+Tab, pressed and released: a Tab that moves no focus, in Slint's
/// navigation and in every modal's own (`FocusMode.navigates`).
pub(crate) fn ctrl_tab(window: &slint::Window) {
    use slint::platform::{Key, WindowEvent};
    let (ctrl, tab): (slint::SharedString, slint::SharedString) =
        (Key::Control.into(), Key::Tab.into());
    window.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    window.dispatch_event(WindowEvent::KeyPressed { text: tab.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text: tab });
    window.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    slint::platform::update_timers_and_animations();
}

/// In a modal that took focus by a call (no ring yet), Ctrl+Tab moves no
/// focus and draws no ring, and Tab moves focus and draws it: the modal's
/// own Tab handler and the window's `KeyboardScope` ask one rule
/// (`FocusMode.navigates`, #547 F1). Returns where Tab moved focus.
pub(crate) fn modal_tab(
    root: &impl ElementRoot,
    window: &slint::Window,
    focus: impl Fn() -> String,
    settle: impl Fn(),
) -> String {
    let at = focus();
    assert!(shown_ring(root).is_none(), "control: no ring at {at:?} yet");
    ctrl_tab(window);
    settle();
    assert_eq!(focus(), at, "Ctrl+Tab moves no focus");
    assert!(shown_ring(root).is_none(), "Ctrl+Tab draws no ring");
    let tab: slint::SharedString = slint::platform::Key::Tab.into();
    window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: tab.clone() });
    window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: tab });
    settle();
    let to = focus();
    assert_ne!(to, at, "Tab moves focus");
    assert!(shown_ring(root).is_some(), "Tab draws the ring at {to:?}");
    to
}

/// The testing platform, once per thread: a second call panics, and a test
/// that opens one screen in each direction makes two views.
pub(crate) fn init_platform_once() {
    thread_local!(static SET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    SET.with(|set| {
        if !set.replace(true) {
            i_slint_backend_testing::init_no_event_loop();
        }
    });
}

/// A mouse press and release at the centre of `element` (no finger id:
/// Slint routes it as a mouse, not a touch).
pub(crate) fn tap(window: &slint::Window, element: &ElementHandle) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let (at, size) = (element.absolute_position(), element.size());
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    window.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
}

/// `labels` in the order the element tree holds their accessible
/// elements, which is the reading order of a screen reader: a bar's title
/// is no Tab stop, so only this order tells its place against the arrow's.
/// A label on several elements (a heading and the text inside it) stands
/// where its last one does.
pub(crate) fn reading_order(root: &impl ElementRoot, labels: &[&str]) -> Vec<String> {
    let mut last: Vec<(usize, String)> = Vec::new();
    for label in labels {
        let at = ElementQuery::from_root(root)
            .find_all()
            .iter()
            .rposition(|e| e.accessible_label().as_deref() == Some(*label))
            .unwrap_or_else(|| panic!("an element labelled {label:?}"));
        last.push((at, (*label).to_owned()));
    }
    last.sort();
    last.into_iter().map(|(_, l)| l).collect()
}

/// The ranking `page` of the snackbar wait held to the stops `walk` really
/// visited between the first and last of `expected`, in this window's
/// direction.
pub(crate) fn assert_ranking_follows(
    page: interweave_human_ui_slint::rank_probe::Page,
    walk: &TabWalk,
    expected: &[&str],
) {
    interweave_human_ui_slint::rank_probe::ascends(page, &walk.segment(expected))
        .unwrap_or_else(|e| panic!("{e}; walked {:?}", walk.line()));
}

/// The stops Tab and Shift+Tab reach from where focus stands.
pub(crate) struct TabWalk {
    pub(crate) start: String,
    pub(crate) forward: Vec<String>,
    pub(crate) backward: Vec<String>,
}

impl TabWalk {
    /// The stops in Tab order: what Shift+Tab reached, farthest first, the
    /// start, then what Tab reached.
    pub(crate) fn line(&self) -> Vec<&str> {
        self.backward
            .iter()
            .rev()
            .chain(std::iter::once(&self.start))
            .chain(&self.forward)
            .map(String::as_str)
            .collect()
    }

    /// The stops of [`TabWalk::line`] from a visit of the first of
    /// `expected` to the next of its last, with no other visit of the first
    /// between, as walked: what a ranking of the page is held to. A walk
    /// that leaves the page and comes round has more than one such start.
    pub(crate) fn segment(&self, expected: &[&str]) -> Vec<&str> {
        let line = self.line();
        let (first, last) = (expected[0], expected[expected.len() - 1]);
        for start in (0..line.len()).filter(|&i| line[i] == first) {
            let tail = &line[start + 1..];
            let end = tail.iter().position(|s| *s == last);
            let again = tail.iter().position(|s| *s == first);
            if let Some(end) = end
                && again.is_none_or(|again| end < again)
            {
                return line[start..=start + 1 + end].to_vec();
            }
        }
        panic!("{expected:?} not walked in one pass: {line:?}");
    }
}

/// Press Tab `steps` times from where focus stands, then Shift+Tab as many
/// times back to the start and `steps` past it, reading `focus` after each.
pub(crate) fn tab_walk(
    window: &slint::Window,
    focus: impl Fn() -> String,
    settle: impl Fn(),
    steps: usize,
) -> TabWalk {
    use slint::platform::{Key, WindowEvent};
    let press = |key: Key| {
        let key: slint::SharedString = key.into();
        window.dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text: key });
        settle();
        focus()
    };
    settle();
    let start = focus();
    let forward: Vec<String> = (0..steps).map(|_| press(Key::Tab)).collect();
    for _ in 0..steps {
        let _ = press(Key::Backtab);
    }
    let backward = (0..steps).map(|_| press(Key::Backtab)).collect();
    TabWalk {
        start,
        forward,
        backward,
    }
}

/// The claim of identities section 11 for one bar: a right-to-left window
/// mirrors where the controls stand, never their Tab order. The walks of
/// the same screen in the two directions are equal, and `expected` (the
/// left-to-right order) is among the stops, in that order, so a walk that
/// reached nothing of the bar cannot pass.
pub(crate) fn assert_tab_order_unmirrored(ltr: &TabWalk, rtl: &TabWalk, expected: &[&str]) {
    assert_eq!(ltr.start, rtl.start, "the same stop to begin with");
    assert_eq!(ltr.forward, rtl.forward, "Tab, right to left");
    assert_eq!(ltr.backward, rtl.backward, "Shift+Tab, right to left");
    let line = ltr.line();
    let mut at = 0;
    for stop in expected {
        let found = line[at..]
            .iter()
            .position(|s| s == stop)
            .unwrap_or_else(|| panic!("{stop:?} after position {at} of {line:?}"));
        at += found + 1;
    }
}

/// Every element of the window with a size lies inside it, in a narrow
/// window: a `wrap: word-wrap` Text's implicit minimum width is its
/// LONGEST WORD, and a peer's 52-character `PeerId` is one word, so a
/// column holding such a Text widened past the window and cut its Name
/// field and route lines at the right edge. The word-wrapped Texts take
/// `min-width: 0px` (see `ui/app.slint`); a `char-wrap` Text keeps no
/// lower bound of its own (i-slint-core 1.18 `items/text.rs`). The only
/// elements excused are what is drawn nowhere (opacity 0, a resting focus
/// ring), and the 1 px screen-reader points named below.
/// Mutation: remove the contact page's route title's `min-width: 0px`
/// (its `DirectTitle` holds the whole `PeerId`) and cards.rs'
/// `the_contact_page_stays_inside_a_narrow_window` fails.
pub(crate) fn outside_the_window(root: &impl ElementRoot, width: f32) -> Vec<String> {
    let mut offenders = Vec::new();
    for e in ElementQuery::from_root(root).find_all() {
        let edges = Edges::of(&e);
        if e.size().width <= 0.0 || e.size().height <= 0.0 {
            continue;
        }
        // Drawn nowhere: a focus ring while focus is not the keyboard's
        // (`FocusRing`'s opacity). Its 5 px reach past a control near the
        // window's edge is a placement question, not a column laid out
        // too wide, and is not judged here (the Chats bar's edge buttons
        // reach 1 px past the window, a known gap; `ring_cut` checks
        // Flickables only).
        if e.computed_opacity() <= 0.0 {
            continue;
        }
        // The two live-region Texts and the message list's heading sit in
        // a 1 px clipped Rectangle: deliberately a point, drawn nowhere
        // and kept in the accessibility tree for a screen reader
        // (`ui/app.slint`, `announce-a`, `messages-heading-text`).
        if e.id().is_some_and(|id| {
            id.ends_with("::announce-a")
                || id.ends_with("::announce-b")
                || id.ends_with("::messages-heading-text")
        }) {
            continue;
        }
        if edges.left < -0.5 || edges.right > width + 0.5 {
            offenders.push(format!(
                "{} id {:?} label {:?}: left {} right {} (window {width})",
                e.type_name().unwrap_or_default(),
                e.id(),
                e.accessible_label(),
                edges.left,
                edges.right,
            ));
        }
    }
    offenders
}

/// Sizes the window `width` wide and 900 tall, and lays it out again.
pub(crate) fn set_width(root: &impl slint::ComponentHandle, width: f32) {
    set_size(root, width, 900.0);
}

/// Sizes the window, and lays it out again. A page checked whole wants a
/// window taller than it: the testing tree leaves out what a Flickable
/// clips, so what is scrolled out of view is checked by no one.
pub(crate) fn set_size(root: &impl slint::ComponentHandle, width: f32, height: f32) {
    root.window()
        .set_size(slint::LogicalSize::new(width, height));
    slint::platform::update_timers_and_animations();
}

/// Fails naming every element [`outside_the_window`] finds.
pub(crate) fn assert_inside(root: &impl ElementRoot, width: f32, what: &str) {
    let offenders = outside_the_window(root, width);
    assert!(
        offenders.is_empty(),
        "{what} at {width}: {} outside:\n{}",
        offenders.len(),
        offenders.join("\n")
    );
}
