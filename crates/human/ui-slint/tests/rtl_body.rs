// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Design 2026-10-16-android-look.md section 7's right-to-left item and
//! section 11 item 27's parts "Panes", "A card page's body" and "Machine
//! strings", at a phone's 412 x 915 and a two-pane 1100 x 750, each case
//! right to left and, as the control, left to right. Drawn by the desktop's
//! software renderer, since where a Text's words stand inside its box is
//! read from its ink: a Text's box is its column's whole width whichever
//! way it is aligned (`share_sheet_start_edge.rs` reads the share sheet so).
//! Each case runs on its own thread, which holds its own platform.
//!
//! - Panes: right to left the list's pane stands at the right, the 1 px
//!   divider at its left, and the second pane fills the rest at the left,
//!   with the empty-pane placeholder, a conversation, a contact's page, an
//!   identity's page and the add-identity form in it; left to right the
//!   other way round. At the phone's width the one pane shown fills the
//!   window in both directions. Tab walks the same stops in both
//!   directions, the list's before the second pane's.
//! - A card page's body: on a contact's page, an identity's page and the
//!   add-identity form, the body's controls checked (a contact's photo,
//!   Save and Open conversation; an identity's and the form's photo
//!   circle and Add a photo) stand with their edge at the body's content
//!   edge at the start (the right, right to left), and the ink of every
//!   label and caption drawn in the body begins at the start edge.
//! - Machine strings: a contact's `PeerId` and fingerprint, an identity's
//!   key fingerprint and `PeerId`, and the id line of a conversation's
//!   Details (its `PeerId`, or a channel's `ChannelId`) stand at the left
//!   content edge in both directions, every wrapped line's ink beginning
//!   there, while their labels stand at the start edge.
//!
//! Mutations (as run, each failing the test named): the panes not
//! mirrored (`panes-mirrored` set false) -- fails
//! `the_panes_mirror_right_to_left_and_tab_goes_list_then_pane` at "the
//! empty pane", and `a_card_pages_body_stands_at_the_start_edge`; the
//! contact page's Save row kept at `alignment: start` -- fails
//! `a_card_pages_body_stands_at_the_start_edge` at "Save"; the identity
//! page's fingerprint `FocusLine` given `rtl: root.rtl` again -- fails
//! `machine_strings_stand_at_the_left_in_both_directions` at its second
//! line.
//!
//! What this cannot prove: the phone's renderer (Skia) and Android's
//! fonts; a Peers page address, which no element names for a test (its
//! rows' lines are `accessible-role: none`); text a person typed or
//! received, whose direction item 27 leaves to its own part.

#![cfg(feature = "desktop")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
// Logical pixels of a positive layout, at scale 1, as buffer indices.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

mod common;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, ElementQuery};
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{Origin, Received};
use interweave_human_core::RowId;
use interweave_human_ui_model::{
    ContactView, ConversationKey, IdentityView, RouteView, RuntimeHost, UiModel, UiText, isolated,
    placeholder_en,
};
use interweave_human_ui_slint::{CardsPage, View};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, TransportIdentity};
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle as _, PhysicalSize, PlatformError};

const PHONE: (u32, u32) = (412, 915);
const WIDE: (u32, u32) = (1100, 750);
/// The list pane's width on a wide window, and its divider's.
const LIST: f32 = 280.0;
const DIVIDER: f32 = 1.0;
/// A card page's padding, then its scrolled column's.
const PAGE_PAD: f32 = 12.0;
const COLUMN_PAD: f32 = 5.0;
/// The Details dialog's padding.
const DIALOG_PAD: f32 = 24.0;
const NEAR: f32 = 0.5;
/// How far inside its box a line's first or last ink may lie and still
/// stand at that edge: a glyph's side bearing.
const BEARING: f32 = 4.0;
const P: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
const Q: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";
/// Long enough to wrap at a phone's width, so a line after the first is
/// read too.
const FINGERPRINT: &str =
    "0123 4567 89ab cdef 0123 4567 89ab cdef 0123 4567 89ab cdef 0123 4567 89ab cdef";

struct Frames {
    window: Rc<MinimalSoftwareWindow>,
    now: Rc<Cell<Duration>>,
}

impl Platform for Frames {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.now.get()
    }
}

/// `f` on a thread of its own: a platform is set once per thread. A panic
/// is carried out as it was raised, its message kept.
fn on_own_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(f)
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

fn peer(s: &str) -> TransportIdentity {
    TransportIdentity::parse(s).expect("a PeerId")
}

fn direct(p: &str) -> ConversationKey {
    ConversationKey::Direct {
        peer: peer(p),
        endpoint: Some(endpoint_id("human")),
    }
}

fn received_from(p: &str) -> Received {
    Received {
        row: RowId::from_stored(1),
        origin: Origin::Direct {
            peer: peer(p),
            endpoint: endpoint_id("human"),
        },
        envelope: HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{:032x}", 1_001),
            text: "hello".to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: 1,
    }
}

fn contact() -> ContactView {
    ContactView {
        contact_id: "c1".to_owned(),
        name: "Ada".to_owned(),
        name_from_card: true,
        name_at: Some(1_792_843_200_000),
        photo_from_card: None,
        photo_at: None,
        photo: None,
        routes: vec![RouteView {
            peer: peer(P),
            endpoint: endpoint_id("human"),
            fingerprint: Some(FINGERPRINT.to_owned()),
        }],
    }
}

/// One identity held and in front, its page's card Ada, its key ready.
fn identity_model() -> UiModel {
    use interweave_human_ui_model::{HeldIdentity, IdentityKey, IdentityState, OwnKey};
    let mut model = UiModel::new();
    model
        .identities_mut()
        .held_changed(vec![HeldIdentity {
            key: IdentityKey::new(endpoint_id("human").as_str()),
            card_name: Some("Ada".to_owned()),
            card_saved: true,
            alias: "alias-0".to_owned(),
            state: IdentityState::Ready,
            is_first: true,
            is_default: true,
            unread: 0,
            not_sent: false,
            key_problem: None,
        }])
        .expect("a held list");
    model.identities_mut().start(None);
    model.identities_mut().set_adds(true);
    model.identity_shown(IdentityView {
        endpoint: endpoint_id("human"),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: false,
        photo: None,
        key: OwnKey::Ready {
            fingerprint: FINGERPRINT.to_owned(),
        },
        peer: Some(peer(Q)),
        person_saved: true,
    });
    model.contacts_listed(vec![contact()]);
    model.received(received_from(P));
    model
}

struct Screen {
    window: Rc<MinimalSoftwareWindow>,
    now: Rc<Cell<Duration>>,
    view: View,
    model: UiModel,
    width: u32,
    height: u32,
}

impl Screen {
    fn new((width, height): (u32, u32), rtl: bool) -> Self {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        let now = Rc::new(Cell::new(Duration::ZERO));
        slint::platform::set_platform(Box::new(Frames {
            window: Rc::clone(&window),
            now: Rc::clone(&now),
        }))
        .expect("the platform");
        window.set_size(PhysicalSize::new(width, height));
        let view = View::new(RuntimeHost::Daemon).expect("a window");
        view.window().show().expect("shown");
        view.window().set_rtl(rtl);
        let mut screen = Self {
            window,
            now,
            view,
            model: identity_model(),
            width,
            height,
        };
        screen.settle();
        screen
    }

    /// The root's loop -- the view's events, the identities' acts and an
    /// add form opened as a root opens one -- then time for every timer.
    fn settle(&mut self) {
        use interweave_human_ui_model::{AddForm, FrontOutcome};
        for _ in 0..8 {
            for event in self.view.take_window_events() {
                self.model.window_event(event);
            }
            let _ = self.view.take_events(&self.model);
            for intent in self.view.take_identity_intents() {
                if let FrontOutcome::OpenAdd(from) = self.model.identities_mut().act(intent, false)
                {
                    self.model
                        .identities_mut()
                        .set_form(Some(AddForm::open(from, true, 0)));
                }
            }
            let _ = self.view.take_add_intents();
            self.view.render(&self.model);
            self.now.set(self.now.get() + Duration::from_millis(200));
            slint::platform::update_timers_and_animations();
        }
    }

    fn rtl(&self) -> bool {
        self.view.window().get_rtl()
    }

    fn wide(&self) -> bool {
        self.width >= 600
    }

    /// The second pane's left and right edges, as item 27 places it.
    fn pane(&self) -> (f32, f32) {
        let w = self.width as f32;
        match (self.wide(), self.rtl()) {
            (false, _) => (0.0, w),
            (true, false) => (LIST + DIVIDER, w),
            (true, true) => (0.0, w - LIST - DIVIDER),
        }
    }

    /// The visible elements labelled `label`, the live regions left out.
    fn labelled(&self, label: &str) -> Vec<ElementHandle> {
        ElementHandle::find_by_accessible_label(self.view.window(), label)
            .filter(|e| {
                !e.id()
                    .is_some_and(|id| id.ends_with("announce-a") || id.ends_with("announce-b"))
            })
            .filter(|e| e.computed_opacity() > 0.0 && e.size().width > 0.0)
            .collect()
    }

    fn one(&self, label: &str, what: &str) -> ElementHandle {
        let found = self.labelled(label);
        assert_eq!(found.len(), 1, "{what}: one element labelled {label:?}");
        found.into_iter().next().unwrap()
    }

    fn by_id(&self, id: &str) -> ElementHandle {
        let found: Vec<_> = ElementHandle::find_by_element_id(self.view.window(), id).collect();
        assert_eq!(found.len(), 1, "one {id}");
        found.into_iter().next().unwrap()
    }

    fn press(&mut self, label: &str) {
        let found = self.labelled(label);
        assert!(!found.is_empty(), "a control labelled {label:?}");
        // The last: a menu's item is drawn after a page's title of the
        // same words.
        found.last().unwrap().invoke_accessible_default_action();
        self.settle();
    }

    fn open_contact(&mut self) {
        self.press(text(UiText::AppOptions));
        self.press(text(UiText::ContactsTitle));
        let title = interweave_human_ui_model::cluster::spoken(
            &isolated("Ada"),
            text(UiText::ReplacedCharacter),
        )
        .into_owned();
        self.press(&title);
        assert_eq!(self.view.window().get_cards_page(), CardsPage::Contact);
    }

    fn open_identity(&mut self) {
        self.press(text(UiText::AppOptions));
        self.press(text(UiText::OwnCardTitle));
        assert_eq!(self.view.window().get_cards_page(), CardsPage::OwnCard);
    }

    fn open_add_form(&mut self) {
        self.open_identity();
        self.press(text(UiText::IdentityOptions));
        self.press(text(UiText::AddAnotherIdentity));
        assert_eq!(self.view.window().get_cards_page(), CardsPage::AddIdentity);
    }

    fn key(&mut self, key: slint::platform::Key) {
        use slint::platform::WindowEvent;
        let key: slint::SharedString = key.into();
        let window = self.view.window().window();
        window.dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text: key });
        self.now.set(self.now.get() + Duration::from_millis(5));
        slint::platform::update_timers_and_animations();
    }

    /// The window drawn from nothing.
    fn drawn(&self) -> Ink {
        let mut buffer =
            vec![PremultipliedRgbaColor::default(); (self.width * self.height) as usize];
        self.window.window().request_redraw();
        self.window.draw_if_needed(|renderer| {
            renderer.render(&mut buffer, self.width as usize);
        });
        Ink {
            buffer,
            width: self.width as usize,
        }
    }
}

/// An element's box in the window.
#[derive(Debug, Clone, Copy)]
struct Edges {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Edges {
    fn of(e: &ElementHandle) -> Self {
        let (at, size) = (e.absolute_position(), e.size());
        Self {
            left: at.x,
            top: at.y,
            right: at.x + size.width,
            bottom: at.y + size.height,
        }
    }

    fn holds(&self, x: f32, y: f32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < NEAR
}

/// A drawn frame.
struct Ink {
    buffer: Vec<PremultipliedRgbaColor>,
    width: usize,
}

/// One drawn line of a text: the first and last pixel of ink in it.
#[derive(Debug)]
struct Line {
    first: f32,
    last: f32,
}

impl Ink {
    fn at(&self, x: usize, y: usize) -> (u8, u8, u8, u8) {
        let p = self.buffer[y * self.width + x];
        (p.red, p.green, p.blue, p.alpha)
    }

    /// The lines of ink inside `b`: rows that draw something other than
    /// the box's fill (its top left pixel), grouped where no row between
    /// draws.
    fn lines(&self, b: Edges) -> Vec<Line> {
        let (x0, y0) = (b.left.ceil() as usize, b.top.ceil() as usize);
        let (x1, y1) = (b.right.floor() as usize, b.bottom.floor() as usize);
        let fill = self.at(x0, y0);
        let mut lines: Vec<Line> = Vec::new();
        let mut open = false;
        for y in y0..y1 {
            let inked: Vec<usize> = (x0..x1).filter(|&x| self.at(x, y) != fill).collect();
            match (inked.first(), inked.last()) {
                (Some(&first), Some(&last)) => {
                    let (first, last) = (first as f32, last as f32 + 1.0);
                    if open {
                        let line = lines.last_mut().unwrap();
                        line.first = line.first.min(first);
                        line.last = line.last.max(last);
                    } else {
                        lines.push(Line { first, last });
                        open = true;
                    }
                }
                _ => open = false,
            }
        }
        lines
    }
}

/// The ink of the app's own words in `b` stands at the start edge: each
/// line's first ink at the box's left, or right to left its last at the
/// box's right. Whether the ink also stops short of the far edge, which
/// tells a text aligned from one edge from one that fills its box.
fn words_at_start(ink: &Ink, b: Edges, rtl: bool, what: &str) -> bool {
    let lines = ink.lines(b);
    assert!(!lines.is_empty(), "{what}: drew nothing in {b:?}");
    let mut short = false;
    for line in &lines {
        if rtl {
            assert!(
                b.right - line.last <= BEARING,
                "{what}: a line ends {} short of the right edge (box {b:?}, lines {lines:?})",
                b.right - line.last
            );
            short |= line.first - b.left > BEARING;
        } else {
            assert!(
                line.first - b.left <= BEARING,
                "{what}: a line begins {} past the left edge (box {b:?}, lines {lines:?})",
                line.first - b.left
            );
            short |= b.right - line.last > BEARING;
        }
    }
    short
}

/// A machine string in `b`: the box from `left`, and every line's ink
/// from the box's left, in both directions.
fn machine_at_left(ink: &Ink, b: Edges, left: f32, what: &str) -> usize {
    assert!(
        near(b.left, left),
        "{what}: its box at the left content edge {left}: {b:?}"
    );
    let lines = ink.lines(b);
    assert!(!lines.is_empty(), "{what}: drew nothing in {b:?}");
    for line in &lines {
        assert!(
            line.first - b.left <= BEARING,
            "{what}: a line begins {} past the left edge (box {b:?}, lines {lines:?})",
            line.first - b.left
        );
    }
    lines.len()
}

/// What item 27's Panes part says of the window as it stands: the list's
/// pane, the divider and the second pane `pane_id` side by side, the list
/// at the start edge. At the phone's width, the pane shown fills it.
fn assert_panes(screen: &Screen, pane_id: &str, what: &str) {
    let w = screen.width as f32;
    let h = screen.height as f32;
    let pane = Edges::of(&screen.by_id(pane_id));
    let (left, right) = screen.pane();
    assert!(
        near(pane.left, left) && near(pane.right, right),
        "{what}: the second pane at {left}..{right}: {pane:?}"
    );
    assert!(
        near(pane.top, 0.0) && near(pane.bottom, h),
        "{what}: the second pane the window's height: {pane:?}"
    );
    if !screen.wide() {
        return;
    }
    let list = Edges::of(&screen.by_id("AppWindow::list-pane"));
    let divider = Edges::of(&screen.by_id("AppWindow::pane-divider"));
    let (list_left, divider_left) = if screen.rtl() {
        (w - LIST, w - LIST - DIVIDER)
    } else {
        (0.0, LIST)
    };
    assert!(
        near(list.left, list_left) && near(list.right, list_left + LIST),
        "{what}: the list at {list_left}..{}: {list:?}",
        list_left + LIST
    );
    assert!(
        near(divider.left, divider_left) && near(divider.right, divider_left + DIVIDER),
        "{what}: the divider at {divider_left}..{}: {divider:?}",
        divider_left + DIVIDER
    );
}

/// The Tab walk from the window's first stop: each stop's focus id and
/// whether its ring is drawn over the list's pane or the second pane.
fn tab_sides(screen: &mut Screen) -> Vec<(String, &'static str)> {
    let list = Edges::of(&screen.by_id("AppWindow::list-pane"));
    let mut walk = Vec::new();
    for _ in 0..30 {
        screen.key(slint::platform::Key::Tab);
        let id = screen.view.window().get_focus_id().to_string();
        let side = common::shown_ring(screen.view.window()).map_or("none", |ring| {
            let ring = Edges::of(&ring);
            let (x, y) = (
                f32::midpoint(ring.left, ring.right),
                f32::midpoint(ring.top, ring.bottom),
            );
            if list.holds(x, y) { "list" } else { "pane" }
        });
        walk.push((id, side));
    }
    walk
}

/// The phone's one pane: the list, then a conversation, each filling the
/// window.
fn phone_panes_case(rtl: bool) {
    let how = format!("rtl={rtl}");
    let mut phone = Screen::new(PHONE, rtl);
    let list = Edges::of(&phone.by_id("AppWindow::list-pane"));
    assert!(
        near(list.left, 0.0) && near(list.right, PHONE.0 as f32),
        "{how} phone: the list fills the window: {list:?}"
    );
    phone.view.select(direct(P));
    phone.settle();
    assert_panes(
        &phone,
        "AppWindow::conversation-pane",
        &format!("{how} phone conversation"),
    );
}

fn panes_case(rtl: bool) -> Vec<(String, &'static str)> {
    let how = format!("rtl={rtl}");
    let mut screen = Screen::new(WIDE, rtl);
    assert_panes(
        &screen,
        "AppWindow::conversation-pane",
        &format!("{how} the empty pane"),
    );
    assert_eq!(
        screen.view.window().get_header_title(),
        text(UiText::NoConversation),
        "{how}: the placeholder shows"
    );
    screen.view.select(direct(P));
    screen.settle();
    assert_panes(
        &screen,
        "AppWindow::conversation-pane",
        &format!("{how} a conversation"),
    );
    let walk = tab_sides(&mut screen);
    screen.open_contact();
    assert_panes(
        &screen,
        "AppWindow::cards-pane",
        &format!("{how} a contact's page"),
    );
    screen.open_identity();
    assert_panes(
        &screen,
        "AppWindow::cards-pane",
        &format!("{how} an identity's page"),
    );
    screen.open_add_form();
    assert_panes(
        &screen,
        "AppWindow::cards-pane",
        &format!("{how} the add-identity form"),
    );
    walk
}

/// Item 27, Panes: see the file's header. The Tab walk is the same stops
/// in both directions, and a stop drawn over the list is followed by one
/// drawn over the second pane: Tab hands off from the list to the pane
/// whichever side each stands on.
#[test]
fn the_panes_mirror_right_to_left_and_tab_goes_list_then_pane() {
    on_own_thread(|| phone_panes_case(false));
    on_own_thread(|| phone_panes_case(true));
    let ltr = on_own_thread(|| panes_case(false));
    let rtl = on_own_thread(|| panes_case(true));
    assert_eq!(ltr, rtl, "the same stops, drawn over the same panes");
    let drawn: Vec<&str> = ltr
        .iter()
        .map(|(_, side)| *side)
        .filter(|side| *side != "none")
        .collect();
    assert!(
        drawn.windows(2).any(|w| w == ["list", "pane"]),
        "Tab goes from the list to the pane: {ltr:?}"
    );
}

/// The page shown, in its window: the body's content edges, then the
/// controls and texts of item 27's body part.
fn body_case(size: (u32, u32), rtl: bool, page: &'static str) {
    let mut screen = Screen::new(size, rtl);
    let what = format!("{page} {}x{} rtl={rtl}", size.0, size.1);
    let controls: Vec<String> = match page {
        "contact" => {
            screen.open_contact();
            vec![
                text(UiText::Save).to_owned(),
                text(UiText::OpenConversation).to_owned(),
            ]
        }
        "identity" => {
            screen.open_identity();
            vec![
                text(UiText::AddPhoto).to_owned(),
                screen.view.window().get_own_circle_label().to_string(),
            ]
        }
        _ => {
            screen.open_add_form();
            vec![
                text(UiText::AddPhoto).to_owned(),
                screen.view.window().get_add_form().circle.to_string(),
            ]
        }
    };
    let (pane_left, pane_right) = screen.pane();
    let flick = Edges::of(&screen.by_id("AppWindow::cards-flick"));
    assert!(
        near(flick.left, pane_left + PAGE_PAD) && near(flick.right, pane_right - PAGE_PAD),
        "{what}: the body inside the pane's padding: {flick:?}"
    );
    let (start_left, start_right) = (flick.left + COLUMN_PAD, flick.right - COLUMN_PAD);
    let at_start = |b: Edges, what: &str| {
        if rtl {
            assert!(
                near(b.right, start_right),
                "{what}: its right edge at the body's right content edge {start_right}: {b:?}"
            );
        } else {
            assert!(
                near(b.left, start_left),
                "{what}: its left edge at the body's left content edge {start_left}: {b:?}"
            );
        }
    };
    for label in &controls {
        at_start(
            Edges::of(&screen.one(label, &what)),
            &format!("{what}: {label:?}"),
        );
    }
    // The photo's circle itself, where the page draws one undecorated.
    if page == "contact" {
        let circles: Vec<_> = ElementQuery::from_root(screen.view.window())
            .find_all()
            .into_iter()
            .filter(|e| e.type_name().as_deref() == Some("PhotoCircle"))
            .filter(|e| flick.holds(Edges::of(e).left + 1.0, Edges::of(e).top + 1.0))
            .collect();
        assert_eq!(circles.len(), 1, "{what}: the contact's photo");
        at_start(Edges::of(&circles[0]), &format!("{what}: the photo"));
    }

    // Every label and caption in the body: the texts read in it, and the
    // fields' labels, which the field's input is named by instead.
    let machine: Vec<String> = [P, Q, FINGERPRINT]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let mut texts: Vec<ElementHandle> = ElementQuery::from_root(screen.view.window())
        .find_all()
        .into_iter()
        .filter(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Text))
        .filter(|e| e.computed_opacity() > 0.0 && e.size().width > 0.0 && e.size().height > 0.0)
        .filter(|e| {
            let b = Edges::of(e);
            b.top >= flick.top && b.bottom <= flick.bottom && b.left >= flick.left - NEAR
        })
        .filter(|e| {
            !e.accessible_label()
                .is_some_and(|l| machine.contains(&l.to_string()))
        })
        .collect();
    texts.extend(
        ElementHandle::find_by_element_id(screen.view.window(), "NameField::label-text")
            .filter(|e| e.size().width > 0.0),
    );
    assert!(
        texts.len() >= 3,
        "{what}: the body's texts found: {}",
        texts.len()
    );
    let ink = screen.drawn();
    let mut short = false;
    for t in &texts {
        let label = t
            .accessible_label()
            .map(|l| l.to_string())
            .unwrap_or_default();
        short |= words_at_start(&ink, Edges::of(t), rtl, &format!("{what}: {label:?}"));
    }
    assert!(
        short,
        "{what}: no text short of its far edge, so none was told apart"
    );
}

/// Item 27, A card page's body: see the file's header.
#[test]
fn a_card_pages_body_stands_at_the_start_edge() {
    for page in ["contact", "identity", "add form"] {
        for size in [PHONE, WIDE] {
            for rtl in [false, true] {
                on_own_thread(move || body_case(size, rtl, page));
            }
        }
    }
}

/// A card page's machine strings: each value from the left content edge,
/// its label at the start edge. Returns the most lines one value drew.
fn card_machine_case(size: (u32, u32), rtl: bool, page: &'static str) -> usize {
    let mut screen = Screen::new(size, rtl);
    let what = format!("{page} {}x{} rtl={rtl}", size.0, size.1);
    if page == "contact" {
        screen.open_contact();
    } else {
        screen.open_identity();
        assert_eq!(
            screen.view.window().get_own_fingerprint(),
            FINGERPRINT,
            "{what}: the fingerprint as the model gave it"
        );
    }
    let window = screen.view.window();
    let (peer_label, key_label) = (
        window.get_peer_id_label().to_string(),
        window.get_fingerprint_label().to_string(),
    );
    let pairs = if page == "contact" {
        [(peer_label, P), (key_label, FINGERPRINT)]
    } else {
        [(key_label, FINGERPRINT), (peer_label, Q)]
    };
    let flick = Edges::of(&screen.by_id("AppWindow::cards-flick"));
    let (left, right) = (flick.left + COLUMN_PAD, flick.right - COLUMN_PAD);
    let ink = screen.drawn();
    let mut most = 0;
    for (label, value) in &pairs {
        let value_box = Edges::of(&screen.one(value, &what));
        most = most.max(machine_at_left(
            &ink,
            value_box,
            left,
            &format!("{what}: {value:?}"),
        ));
        // The label: the element read just above the value.
        let labels: Vec<_> = screen
            .labelled(label)
            .into_iter()
            .map(|e| Edges::of(&e))
            .filter(|b| b.bottom <= value_box.top + NEAR && value_box.top - b.bottom < 16.0)
            .collect();
        assert_eq!(labels.len(), 1, "{what}: {label:?} just above its value");
        let b = labels[0];
        assert!(
            near(b.left, left) && near(b.right, right),
            "{what}: {label:?} across the column: {b:?}"
        );
        let short = words_at_start(&ink, b, rtl, &format!("{what}: {label:?}"));
        assert!(short, "{what}: {label:?} short of its far edge");
    }
    most
}

/// The id line of a conversation's Details: its value from the dialog's
/// left content edge, its label at the start edge.
fn details_case(size: (u32, u32), rtl: bool, channel: bool) -> usize {
    let mut screen = Screen::new(size, rtl);
    let what = format!(
        "details {} {}x{} rtl={rtl}",
        if channel { "channel" } else { "direct" },
        size.0,
        size.1
    );
    let key = if channel {
        let id = ChannelId::parse("x").expect("a channel id");
        screen
            .model
            .channels_listed(vec![(id.clone(), 1)], Vec::new());
        ConversationKey::Channel(id)
    } else {
        direct(P)
    };
    screen.settle();
    screen.view.select(key);
    screen.settle();
    screen.press(text(UiText::MoreOptions));
    screen.press(text(UiText::Details));
    let window = screen.view.window();
    let (label, value) = (
        window.get_details_id_label().to_string(),
        window.get_header_id().to_string(),
    );
    assert_eq!(
        label,
        text(if channel {
            UiText::DetailsChannelId
        } else {
            UiText::DetailsPeerId
        }),
        "{what}: the line's label"
    );
    let dialog = Edges::of(&screen.by_id("AppWindow::details-box"));
    let (left, right) = (dialog.left + DIALOG_PAD, dialog.right - DIALOG_PAD);
    let ink = screen.drawn();
    let value_box = Edges::of(&screen.one(&value, &what));
    let lines = machine_at_left(&ink, value_box, left, &format!("{what}: {value:?}"));
    let label_box = screen
        .labelled(&label)
        .into_iter()
        .map(|e| Edges::of(&e))
        .find(|b| dialog.holds(b.left + 1.0, b.top + 1.0))
        .unwrap_or_else(|| panic!("{what}: {label:?} in the dialog"));
    assert!(
        near(label_box.left, left) && near(label_box.right, right),
        "{what}: {label:?} across the dialog: {label_box:?}"
    );
    assert!(
        words_at_start(&ink, label_box, rtl, &format!("{what}: {label:?}")),
        "{what}: {label:?} short of its far edge"
    );
    lines
}

/// Item 27, Machine strings: see the file's header. A value long enough
/// to wrap is among them, so a line after the first is read too.
#[test]
fn machine_strings_stand_at_the_left_in_both_directions() {
    let mut most = 0;
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            for page in ["contact", "identity"] {
                most = most.max(on_own_thread(move || card_machine_case(size, rtl, page)));
            }
            for channel in [false, true] {
                most = most.max(on_own_thread(move || details_case(size, rtl, channel)));
            }
        }
    }
    assert!(most >= 2, "a wrapped value was read: at most {most} lines");
}
