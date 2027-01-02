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
/// is not judged by that list (#547 F2). The window cuts a ring too: a
/// control nearer its edge than the ring's reach draws a ring without its
/// outer side (the Chats bar's ⋮ at 4 px, j332), reported as `"window"`.
/// `None` when no ring is shown, as for [`ring_overdraws`].
/// Mutation (as run): the Chats bar's `end-inset` back to 4px fails
/// narrow.rs' Chats list, Chats menu, join page and viewfinder cases at
/// the ⋮, its ring (303, 3)-(361, 61) in a 360 px window.
pub(crate) fn ring_cut(
    window: &(impl ElementRoot + slint::ComponentHandle),
) -> Option<Vec<String>> {
    Some(ring_cuts(window)?.into_iter().map(|c| c.said).collect())
}

/// One cut of the shown ring, as [`ring_cut`] reports it.
pub(crate) struct Cut {
    pub(crate) said: String,
}

/// [`ring_cut`]'s cuts.
pub(crate) fn ring_cuts(window: &(impl ElementRoot + slint::ComponentHandle)) -> Option<Vec<Cut>> {
    let ring = Edges::of(&shown_ring(window)?);
    let size = window
        .window()
        .size()
        .to_logical(window.window().scale_factor());
    let mut cut: Vec<Cut> = Vec::new();
    // Half a pixel of slack, as `outside_the_window` gives: a layout's
    // rounding, never a ring's reach.
    if ring.left < -0.5
        || ring.top < -0.5
        || ring.right > size.width + 0.5
        || ring.bottom > size.height + 0.5
    {
        cut.push(Cut {
            said: format!(
                "\"window\" (0, 0)-({}, {}) cuts the ring ({}, {})-({}, {})",
                size.width, size.height, ring.left, ring.top, ring.right, ring.bottom,
            ),
        });
    }
    let shown = |e: &ElementHandle| {
        e.type_name().as_deref() == Some("FocusRing") && e.computed_opacity() > 0.0
    };
    cut.extend(
        ElementQuery::from_root(window)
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
                (!inside).then(|| Cut {
                    said: format!(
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
                    ),
                })
            }),
    );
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

/// The window's default font size on a phone at 100 % text, in logical
/// px: the Android backend sets it to 14 x `Configuration.fontScale`
/// (`i-slint-backend-android-activity` 1.19, `javahelper.rs`
/// `font_scale_to_logical_length`, applied in `lib.rs` as the
/// configuration changes), Material's body medium. The testing platform
/// sets none, so a test window draws at Slint's own 12 px
/// (`i_slint_core::textlayout::DEFAULT_FONT_SIZE`), and app.slint's type
/// scale, written in `rem / 14`, draws 14 % smaller than on the phone: a
/// line that fits a phone-wide test window could be elided on the phone
/// (the contact page's title and twin mark, seen on a Pixel, j385).
pub(crate) const PHONE_DEFAULT_FONT_PX: f32 = 14.0;

/// Sets the default font size of every window on this thread (it is the
/// platform context's, not one window's) to `px`, or back to Slint's own
/// with `None`.
pub(crate) fn default_font(window: &slint::Window, px: Option<f32>) {
    i_slint_core::window::WindowInner::from_pub(window)
        .context()
        .set_platform_default_font_size(px.map(i_slint_core::lengths::LogicalLength::new));
}

/// A phone's text at 100 %: a test, or a helper of one, that lays out at
/// a phone's size calls this after sizing the window, so it measures what
/// the phone draws. A size the test set itself, large text's 28 px, is
/// kept (`device_text_keeps_a_size_the_test_set`, narrow.rs), so a sizing
/// helper may call it after the test chose one.
pub(crate) fn phone_text(window: &slint::Window) {
    device_text(window, Some(PHONE_DEFAULT_FONT_PX));
}

/// No platform size, as the testing platform starts: the desktop-wide
/// case of a test that also lays out at a phone's size, since the size is
/// the thread's and outlives the phone-wide window. A size the test set
/// itself is kept, as `phone_text` keeps it.
pub(crate) fn desktop_text(window: &slint::Window) {
    device_text(window, None);
}

/// `phone_text` when `phone`, else `desktop_text`: a test or helper that
/// lays out at both sizes in turn.
pub(crate) fn phone_or_desktop_text(window: &slint::Window, phone: bool) {
    device_text(window, phone.then_some(PHONE_DEFAULT_FONT_PX));
}

/// The device's size at 100 %, unless the one in force is neither a
/// phone's nor unset: that one a test chose.
fn device_text(window: &slint::Window, px: Option<f32>) {
    let now = i_slint_core::window::WindowInner::from_pub(window)
        .context()
        .platform_default_font_size()
        .map(i_slint_core::lengths::LogicalLength::get);
    if now.is_none() || now == Some(PHONE_DEFAULT_FONT_PX) {
        default_font(window, px);
    }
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
        // too wide, and is not judged here: `ring_cut` judges the ring
        // shown, against the window and every scroll area.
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
/// clips, so what is scrolled out of view is checked by no one. A window
/// narrower than the two-pane layout's 600 px (app.slint `narrow`) is a
/// phone's and draws at its text size, a wider one at the desktop's
/// (`phone_or_desktop_text`, which keeps a size the test set itself).
pub(crate) fn set_size(root: &impl slint::ComponentHandle, width: f32, height: f32) {
    root.window()
        .set_size(slint::LogicalSize::new(width, height));
    phone_or_desktop_text(root.window(), width < 600.0);
    slint::platform::update_timers_and_animations();
}

/// Tabs through the surface shown and, at each stop that draws a ring,
/// the ring is whole: inside the window and every scroll area holding it
/// (`ring_cut`). The walk ends when the ring is back where its first one
/// was, or after `STOPS` Tabs, and fails when no stop drew a ring, so a
/// surface Tab cannot reach is never passed unwalked. Tab presses only:
/// nothing is activated.
/// A stop Tab scrolls to is judged as any other: Slint's own reveal
/// leaves it flush with the scroll's edge, and the client gives it the
/// ring's reach of room (`Reveal.room`, j334).
/// Mutations (as run): the identity page's scroll content without its
/// `ring-reach` padding fails narrow.rs' identity pages at a side, and
/// without its top and bottom padding fails R2's first grid row at the
/// scroll's top (j334); `Reveal.room` returning its `at` unchanged failed
/// five narrow cases when j334 landed, four in the conversation's list at
/// 560 px tall and R2's page, and the four list walks added since
/// (narrow.rs `scrolled_whole`: Chats, Trust, Peers, Contacts) rest on it
/// too, each recording its own mutation.
pub(crate) fn assert_rings_whole(root: &(impl ElementRoot + slint::ComponentHandle), what: &str) {
    walk_rings(root, what, slint::platform::Key::Tab);
}

/// [`assert_rings_whole`] walked with Shift+Tab: a scroll Tab moves up
/// shows each stop flush with its top, where a forward walk meets only
/// the first stop as it wraps round.
pub(crate) fn assert_rings_whole_backward(
    root: &(impl ElementRoot + slint::ComponentHandle),
    what: &str,
) {
    walk_rings(
        root,
        &format!("{what}, Shift+Tab"),
        slint::platform::Key::Backtab,
    );
}

fn walk_rings(
    root: &(impl ElementRoot + slint::ComponentHandle),
    what: &str,
    key: slint::platform::Key,
) {
    const STOPS: usize = 48;
    let tab: slint::SharedString = key.into();
    let mut first = None;
    let mut rings = 0;
    for _ in 0..STOPS {
        root.window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: tab.clone() });
        root.window()
            .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: tab.clone() });
        slint::platform::update_timers_and_animations();
        let Some(ring) = shown_ring(root) else {
            continue;
        };
        let ring = Edges::of(&ring);
        let at = (ring.left, ring.top, ring.right, ring.bottom);
        if first == Some(at) {
            break;
        }
        first.get_or_insert(at);
        rings += 1;
        let cut: Vec<String> = ring_cuts(root)
            .expect("the ring found above")
            .into_iter()
            .map(|c| c.said)
            .collect();
        assert!(cut.is_empty(), "{what}, Tab stop {rings}: {cut:#?}");
    }
    assert!(rings > 0, "{what}: no Tab stop drew a ring");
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

/// An input method (Gboard) starts composing `word` in the focused text
/// field: Slint keeps it in the field's `preedit-text`, apart from `text`,
/// until focus leaves. The testing backend has no input method; this is
/// the event a backend dispatches for one.
pub(crate) fn compose(window: &slint::Window, word: &str) {
    use i_slint_core::input::{InternalKeyEvent, KeyEventType};
    use i_slint_core::platform::InternalEvent;
    window.dispatch_event(slint::platform::WindowEvent::internal(InternalEvent::Key(
        InternalKeyEvent {
            event_type: KeyEventType::UpdateComposition,
            preedit_text: word.into(),
            ..Default::default()
        },
    )));
}

/// Commits `typed` into the focused text field, as an input method
/// commits a word: inserted at the cursor, its `edited` run.
pub(crate) fn commit_typed(window: &slint::Window, typed: &str) {
    use i_slint_core::input::{InternalKeyEvent, KeyEventType};
    use i_slint_core::platform::InternalEvent;
    let mut event = InternalKeyEvent {
        event_type: KeyEventType::CommitComposition,
        ..Default::default()
    };
    event.key_event.text = typed.into();
    window.dispatch_event(slint::platform::WindowEvent::internal(InternalEvent::Key(
        event,
    )));
}

/// The focused text field's composition, `None` when no text field has
/// focus.
pub(crate) fn composition(window: &slint::Window) -> Option<String> {
    use i_slint_core::items::TextInput;
    let inner = i_slint_core::window::WindowInner::from_pub(window);
    let focused = inner.focus_item.borrow().upgrade()?;
    let input = focused.downcast::<TextInput>()?;
    Some(input.as_pin_ref().preedit_text().to_string())
}
