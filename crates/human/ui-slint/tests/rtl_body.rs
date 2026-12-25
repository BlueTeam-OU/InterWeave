// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Design 2026-10-16-android-look.md section 7's right-to-left item and
//! section 11 item 27's parts "Panes", "A card page's body", "Machine
//! strings" and "Typed and received text", at a phone's 412 x 915 and a two-pane 1100 x 750, each case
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
//!   directions, the list's before the second pane's. The panes share
//!   one grid row, yet a pane shown ends at the room's end: the Chats
//!   list at 412 x 600, at large text, above a keyboard over its lower
//!   300 px, and each second pane and the list in a 900 x 300 window.
//! - A card page's body: on a contact's page, an identity's page and the
//!   add-identity form, each with and without a photo, every button
//!   drawn in the body (a contact's Save and Open conversation; an
//!   identity's Add or Change a photo and Save; the form's Add or Change a
//!   photo and Create; Remove photo on the identity page and the form),
//!   the photo circles, stand with their edge at the body's content edge
//!   at the start (the right, right to left); a contact's Remove photo
//!   stands in the photo's row, beside the circle on its end side, 16 px
//!   from it; a contact route's menu button stands at the row's END (the
//!   left content edge right to left); each name field's box fills the
//!   column; and the ink of every label and caption drawn in the body
//!   begins at the start edge.
//! - Machine strings: a contact's `PeerId` and fingerprint, an identity's
//!   key fingerprint and `PeerId`, and the id line of a conversation's
//!   Details (its `PeerId`, or a channel's `ChannelId`) stand at the left
//!   content edge in both directions, every wrapped line's ink beginning
//!   there, while their labels stand at the start edge.
//! - Typed and received text: in a contact's name field and the composer,
//!   Latin stands at the left in both directions, Hebrew and a Hebrew
//!   word then Latin at the right, and digits alone or punctuation alone
//!   at the start edge; an emptied field's caret, focused, stands at the
//!   start edge, and the empty composer's placeholder too. The address
//!   field's text stands at the left, and its emptied caret at the left in
//!   both directions. A received message's paragraphs stand at its
//!   bubble's left text edge, or right, by the first paragraph with a
//!   strong character: a wrapped Latin one at the left, a wrapped Hebrew
//!   one at the right, Hebrew then Latin at the right, Latin then Hebrew
//!   at the left, digits alone then Latin at the left. A Chats row's
//!   received Latin preview stands at the left, a channel's words in its
//!   preview's place at the start edge. One's own card row's name stands
//!   at the left when Latin, and digits alone or punctuation alone at
//!   the start edge. The cases that draw Hebrew are
//!   `#[ignore]`d (item 27's Check): run them with `--ignored` on a host
//!   whose fonts draw Hebrew; on one without, they fail.
//!
//! Mutations (as run, each failing the test named): the panes not
//! mirrored (`panes-mirrored` set false) -- fails
//! `the_panes_mirror_right_to_left_and_tab_goes_list_then_pane` at "the
//! empty pane", and `a_card_pages_body_stands_at_the_start_edge`; the
//! contact page's Save row kept at `alignment: start` -- fails
//! `a_card_pages_body_stands_at_the_start_edge` at "Save"; the identity
//! page's fingerprint `FocusLine` given `rtl: root.rtl` again -- fails
//! `machine_strings_stand_at_the_left_in_both_directions` at its second
//! line; ui-model's `first_strong` returning `None` at the first paragraph
//! separator -- fails `received_digits_then_latin_paragraphs_stand_at_the_left`
//! right to left at 412 x 915; the composer aligned by `root.rtl` alone --
//! fails `typed_latin_stands_at_the_left_in_both_directions` at "Composer
//! "Ada Lovelace" 412x915 rtl=true"; a card row's `card_name_strong` set
//! to `FirstStrong::None` -- fails `a_card_rows_name_stands_at_its_texts_side`
//! at "Ada" right to left; the add form's Create row at `alignment: start`
//! -- fails `a_card_pages_body_stands_at_the_start_edge` at "add form
//! 412x915 rtl=true: button 1" (the Create); the contact route row's
//! columns not mirrored (Open conversation `col: 0`, the menu `col: 1`
//! both ways) -- fails the same test at "contact 412x915 rtl=true: "Open
//! conversation""; the contact photo row's circle not moved (declared first
//! in both directions) -- fails it at "contact 412x915 rtl=true: the
//! photo". (The menu's column alone set to 1 breaks the body's width and
//! fails the padding check first, so the menu's END edge assertion has no
//! mutation of its own here); the conversation pane without its hidden
//! minimum guard -- fails
//! `a_phones_list_under_the_keyboard_is_not_stretched_by_the_hidden_pane`,
//! the list ending at 338 for a room to 300.
//!
//! What this cannot prove: the phone's renderer (Skia) and Android's
//! fonts; a Peers page address, which no element names for a test (its
//! rows' lines are `accessible-role: none`); emoji alone, which a host's
//! fonts may not draw (item 27 leaves it to the phone run); the order of
//! characters in a paragraph with no strong character, which the phone
//! run checks.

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
    AddForm, AddFrom, AddValues, ContactView, ConversationKey, IdentityView, Photo, RouteView,
    RuntimeHost, UiModel, UiText, isolated, placeholder_en,
};
use interweave_human_ui_slint::{CardsPage, View, ViewEvent};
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
const R: &str = "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e";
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
    contact_with(false)
}

/// A photo that is drawn: the page offers Remove photo for it.
fn a_photo() -> Photo {
    Photo {
        width: 2,
        height: 2,
        rgba: vec![200; 16],
    }
}

fn contact_with(photo: bool) -> ContactView {
    ContactView {
        contact_id: "c1".to_owned(),
        name: "Ada".to_owned(),
        name_from_card: true,
        name_at: Some(1_792_843_200_000),
        photo_from_card: None,
        photo_at: photo.then_some(1_792_843_200_000),
        photo: photo.then(a_photo),
        routes: vec![RouteView {
            peer: peer(P),
            endpoint: endpoint_id("human"),
            fingerprint: Some(FINGERPRINT.to_owned()),
        }],
    }
}

fn own_view(photo: bool) -> IdentityView {
    use interweave_human_ui_model::OwnKey;
    IdentityView {
        endpoint: endpoint_id("human"),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: photo,
        photo: photo.then(a_photo),
        key: OwnKey::Ready {
            fingerprint: FINGERPRINT.to_owned(),
        },
        peer: Some(peer(Q)),
        person_saved: true,
    }
}

/// One identity held and in front, its page's card Ada, its key ready.
fn identity_model() -> UiModel {
    use interweave_human_ui_model::{HeldIdentity, IdentityKey, IdentityState};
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
    model.identity_shown(own_view(false));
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
            // A typed draft and the Peers page's field reach the model, so a
            // render does not write the model's back over them.
            for event in self.view.take_events(&self.model) {
                match event {
                    ViewEvent::DraftChanged { key, draft } => self.model.draft_changed(key, draft),
                    ViewEvent::Peers(input) => drop(self.model.peers_input(input)),
                    _ => {}
                }
            }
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

/// `page` opened in `screen`, with a photo or without; the labels of the
/// controls both the page and its photo variant draw.
fn open_body(screen: &mut Screen, page: &str, photo: bool) -> Vec<String> {
    match page {
        "contact" => {
            // A second contact, so a route may be moved to it and the
            // route's menu button is drawn.
            let bea = ContactView {
                contact_id: "c2".to_owned(),
                name: "Bea".to_owned(),
                routes: vec![RouteView {
                    peer: peer(R),
                    endpoint: endpoint_id("human"),
                    fingerprint: None,
                }],
                ..contact()
            };
            screen.model.contacts_listed(vec![contact_with(photo), bea]);
            screen.open_contact();
            vec![
                text(UiText::Save).to_owned(),
                text(UiText::OpenConversation).to_owned(),
            ]
        }
        "identity" => {
            screen.model.identity_shown(own_view(photo));
            screen.open_identity();
            vec![
                text(if photo {
                    UiText::ChangePhoto
                } else {
                    UiText::AddPhoto
                })
                .to_owned(),
                screen.view.window().get_own_circle_label().to_string(),
            ]
        }
        _ => {
            screen.open_add_form();
            let mut form = AddForm::open(AddFrom::Identities, true, 0);
            assert!(form.edit(AddValues {
                name: "Ada".to_owned(),
                surname: String::new(),
                photo,
            }));
            if photo {
                let seq = form.photo_chosen().expect("a choice");
                form.photo_prepared(seq, Some((vec![0; 4], a_photo())));
            }
            screen.model.identities_mut().set_form(Some(form));
            screen.settle();
            assert_eq!(
                screen.view.window().get_cards_page(),
                CardsPage::AddIdentity
            );
            vec![
                text(if photo {
                    UiText::ChangePhoto
                } else {
                    UiText::AddPhoto
                })
                .to_owned(),
                screen.view.window().get_add_form().circle.to_string(),
            ]
        }
    }
}

/// The page shown, in its window: the body's content edges, then the
/// controls and texts of item 27's body part.
fn body_case(size: (u32, u32), rtl: bool, page: &'static str, photo: bool) {
    let mut screen = Screen::new(size, rtl);
    let what = format!(
        "{page}{} {}x{} rtl={rtl}",
        if photo { " with a photo" } else { "" },
        size.0,
        size.1
    );
    // Remove photo is drawn only for a photo, so the case with one is its
    // own run.
    let mut controls = open_body(&mut screen, page, photo);
    // The contact page's Remove photo is not at the body's start edge: its
    // lines stand beside the photo's circle (checked below), unlike the
    // identity page's and the form's, whose buttons are under the circle.
    if photo && page != "contact" {
        controls.push(text(UiText::RemovePhoto).to_owned());
    }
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
        if photo {
            // app.slint: "The photo at the start edge and its lines beside
            // it": the lines column, Remove photo included, stands on the
            // photo's end side, 16 px from the circle (section 7's mirror).
            let remove = Edges::of(&screen.one(text(UiText::RemovePhoto), &what));
            let circle = Edges::of(&circles[0]);
            if rtl {
                assert!(
                    near(remove.right, circle.left - 16.0),
                    "{what}: Remove photo's right edge 16 px left of the photo {circle:?}: {remove:?}"
                );
            } else {
                assert!(
                    near(remove.left, circle.right + 16.0),
                    "{what}: Remove photo's left edge 16 px right of the photo {circle:?}: {remove:?}"
                );
            }
        }
    }

    // Every button the body draws, found by what it is rather than by its
    // label, so a control added to a page is held to the start edge too:
    // Remove photo, Open conversation, Save, Create and the rest (look 27:
    // "every other control in the body"). Each stands at the start edge
    // because its row is aligned `root.start-row`.
    let in_body = |e: &ElementHandle| {
        let b = Edges::of(e);
        e.computed_opacity() > 0.0
            && e.size().width > 0.0
            && b.top >= flick.top
            && b.bottom <= flick.bottom
            && b.left >= flick.left - NEAR
    };
    let of_type = |name: &str| -> Vec<ElementHandle> {
        ElementQuery::from_root(screen.view.window())
            .find_all()
            .into_iter()
            .filter(|e| e.type_name().as_deref() == Some(name))
            .filter(in_body)
            .collect()
    };
    let (actions, creates) = (of_type("ActionButton"), of_type("CreateButton"));
    let beside_photo = text(UiText::RemovePhoto);
    for (i, b) in actions.iter().chain(&creates).enumerate() {
        if page == "contact" && b.accessible_label().is_some_and(|l| l == beside_photo) {
            continue;
        }
        at_start(Edges::of(b), &format!("{what}: button {i}"));
    }
    // At the least: a contact's Save and Open conversation; an identity's
    // and the form's Add (or Change) photo and Save (or Create); and in
    // each Remove photo when there is a photo.
    assert!(
        actions.len() + creates.len() >= 2 + usize::from(photo),
        "{what}: the body's buttons found: {}",
        actions.len() + creates.len()
    );
    if page != "contact" {
        assert_eq!(creates.len(), 1, "{what}: the page's Save or Create");
    }
    // The contact's route menu button stands at the row's END, not its
    // start: look section 7 mirrors a trailing control to the row's end, so
    // right to left it stands at the left content edge and left to right at
    // the right one, Open conversation being the one at the start.
    if page == "contact" {
        let menus = of_type("IconButton");
        assert_eq!(menus.len(), 1, "{what}: the route's menu button");
        let b = Edges::of(&menus[0]);
        if rtl {
            assert!(
                near(b.left, start_left),
                "{what}: the route menu at the left content edge {start_left}: {b:?}"
            );
        } else {
            assert!(
                near(b.right, start_right),
                "{what}: the route menu at the right content edge {start_right}: {b:?}"
            );
        }
    }
    // Name fields: the box fills the column, so both its edges are the
    // body's content edges (the text inside is inset, and which side it
    // stands at is the typed-text cases' question, not this one's).
    let boxes: Vec<_> = ElementHandle::find_by_element_id(screen.view.window(), "NameField::box")
        .filter(|e| e.size().width > 0.0)
        .collect();
    assert_eq!(
        boxes.len(),
        if page == "contact" { 1 } else { 2 },
        "{what}: the name fields' boxes"
    );
    for (i, e) in boxes.iter().enumerate() {
        let b = Edges::of(e);
        assert!(
            near(b.left, start_left) && near(b.right, start_right),
            "{what}: name field {i} fills the column {start_left}..{start_right}: {b:?}"
        );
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
        for photo in [false, true] {
            for size in [PHONE, WIDE] {
                for rtl in [false, true] {
                    on_own_thread(move || body_case(size, rtl, page, photo));
                }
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

// Item 27, Typed and received text (the look's section 7, "Text keeps its
// own direction"): text a person typed or received stands at the side of
// its first strong character, text with none at the window's start edge,
// and a machine string's field at the left. Each case reads which side of
// its field's or bubble's text box the ink stands at.

/// A text's ink side in its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

const fn start(rtl: bool) -> Side {
    if rtl { Side::Right } else { Side::Left }
}

/// Which side of `b` every line of ink in it stands at: each line's first
/// ink at the box's left, and not every line's last at its right, or the
/// other way round. Ink at both or neither is no answer.
fn side_of(ink: &Ink, b: Edges, what: &str) -> Side {
    let lines = ink.lines(b);
    assert!(!lines.is_empty(), "{what}: drew nothing in {b:?}");
    let left = lines.iter().all(|l| l.first - b.left <= BEARING);
    let right = lines.iter().all(|l| b.right - l.last <= BEARING);
    match (left, right) {
        (true, false) => Side::Left,
        (false, true) => Side::Right,
        _ => panic!("{what}: no one side (box {b:?}, lines {lines:?})"),
    }
}

/// Where the caret stands in `b`: the columns some frame of `later`
/// draws differently from `first`, the frames a focused field's caret
/// blinking in and nothing else drawn in the box changing. Its distance
/// from the box's left and right.
fn caret_in(first: &Ink, later: &[Ink], b: Edges, what: &str) -> (f32, f32) {
    let (x0, y0) = (b.left.ceil() as usize, b.top.ceil() as usize);
    let (x1, y1) = (b.right.floor() as usize, b.bottom.floor() as usize);
    let columns: Vec<usize> = (x0..x1)
        .filter(|&x| {
            later
                .iter()
                .any(|after| (y0..y1).any(|y| first.at(x, y) != after.at(x, y)))
        })
        .collect();
    let (Some(&first), Some(&last)) = (columns.first(), columns.last()) else {
        panic!("{what}: no caret drawn in {b:?}");
    };
    assert!(
        last - first < 6,
        "{what}: the caret is one narrow mark, not columns {first}..={last}"
    );
    (first as f32 - b.left, b.right - (last as f32 + 1.0))
}

/// The caret's side: within a glyph's bearing of one edge.
fn caret_side((from_left, from_right): (f32, f32), what: &str) -> Side {
    match (from_left <= BEARING, from_right <= BEARING) {
        (true, false) => Side::Left,
        (false, true) => Side::Right,
        _ => panic!("{what}: the caret {from_left} from the left, {from_right} from the right"),
    }
}

impl Screen {
    /// A press and release at the middle of `e`, as a person's.
    fn click(&self, e: &ElementHandle) {
        use slint::platform::{PointerEventButton, WindowEvent};
        let b = Edges::of(e);
        let position = slint::LogicalPosition::new(
            f32::midpoint(b.left, b.right),
            f32::midpoint(b.top, b.bottom),
        );
        let window = self.view.window().window();
        window.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        window.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
    }

    fn open_add_address(&mut self) {
        use interweave_human_client_api::{AddressList, TrustList};
        self.press(text(UiText::AppOptions));
        self.press(text(UiText::PeersTitle));
        self.model.trust_settings_mut().read(Ok(TrustList {
            local_peer: Some(peer(Q)),
            allowed: Vec::new(),
        }));
        self.model.addresses_read(Ok(AddressList {
            addresses: Vec::new(),
        }));
        self.settle();
        self.press(text(UiText::AddAddress));
        assert!(self.view.window().get_add_step_one(), "the add page");
    }
}

/// The fields a person types into, and the address field, a machine
/// string's.
#[derive(Debug, Clone, Copy)]
enum Field {
    Name,
    Composer,
    Address,
}

/// `which`, opened in its page.
fn field(screen: &mut Screen, which: Field) -> ElementHandle {
    match which {
        Field::Name => {
            screen.open_contact();
            screen.by_id("NameField::input")
        }
        Field::Composer => {
            screen.view.select(direct(P));
            screen.settle();
            screen.by_id("AppWindow::input")
        }
        Field::Address => {
            screen.open_add_address();
            screen.by_id("AppWindow::address-input")
        }
    }
}

/// `typed` in `which`: the side its ink stands at.
fn typed_case(size: (u32, u32), rtl: bool, which: Field, typed: &'static str) -> Side {
    let mut screen = Screen::new(size, rtl);
    let what = format!("{which:?} {typed:?} {}x{} rtl={rtl}", size.0, size.1);
    let input = field(&mut screen, which);
    input.set_accessible_value(typed);
    screen.settle();
    assert_eq!(
        input.accessible_value().as_deref(),
        Some(typed),
        "{what}: the field holds it"
    );
    let ink = screen.drawn();
    side_of(&ink, Edges::of(&input), &what)
}

/// The side `typed` stands at in the name field and the composer, at both
/// widths and in both directions, held to `want(rtl)`.
fn typed_cases(typed: &'static str, want: fn(bool) -> Side) {
    for which in [Field::Name, Field::Composer] {
        for size in [PHONE, WIDE] {
            for rtl in [false, true] {
                let got = on_own_thread(move || typed_case(size, rtl, which, typed));
                assert_eq!(
                    got,
                    want(rtl),
                    "{which:?} {typed:?} {}x{} rtl={rtl}",
                    size.0,
                    size.1
                );
            }
        }
    }
}

/// Item 27: Latin typed stands at the left in both directions.
#[test]
fn typed_latin_stands_at_the_left_in_both_directions() {
    typed_cases("Ada Lovelace", |_| Side::Left);
}

/// Item 27: digits alone, no strong character, at the window's start edge.
#[test]
fn typed_digits_alone_stand_at_the_start_edge() {
    typed_cases("2026", start);
}

/// Item 27: punctuation alone, no strong character, at the start edge.
#[test]
fn typed_punctuation_alone_stands_at_the_start_edge() {
    typed_cases("?!.,", start);
}

/// Item 27: Hebrew typed stands at the right in both directions.
#[test]
#[ignore = "needs a font that draws Hebrew: run with --ignored (acceptance 27)"]
fn typed_hebrew_stands_at_the_right_in_both_directions() {
    typed_cases("שלום עולם", |_| Side::Right);
}

/// Item 27: a Hebrew word, then Latin words, at the first word's side.
#[test]
#[ignore = "needs a font that draws Hebrew: run with --ignored (acceptance 27)"]
fn typed_hebrew_then_latin_stands_at_the_right_in_both_directions() {
    typed_cases("שלום and then Latin words", |_| Side::Right);
}

/// `which` given a text, then emptied, then focused by a press: where its
/// caret stands, and the composer's placeholder at the start edge.
fn emptied_case(size: (u32, u32), rtl: bool, which: Field) -> (Side, (f32, f32)) {
    let mut screen = Screen::new(size, rtl);
    let what = format!("{which:?} emptied {}x{} rtl={rtl}", size.0, size.1);
    let input = field(&mut screen, which);
    let address = matches!(which, Field::Address);
    input.set_accessible_value(if address {
        "/ip4/192.0.2.1/tcp/4001"
    } else {
        "Ada"
    });
    screen.settle();
    if address {
        let ink = screen.drawn();
        // From 2 px above the field's text, in its box's padding: the
        // multi-line field draws its first line from its top left pixel,
        // which `lines` takes as the fill.
        let b = Edges::of(&input);
        let read = Edges {
            top: b.top - 2.0,
            ..b
        };
        assert_eq!(
            side_of(&ink, read, &what),
            Side::Left,
            "{what}: the address from the left"
        );
    }
    input.set_accessible_value("");
    screen.settle();
    let b = Edges::of(&input);
    let before = screen.drawn();
    if matches!(which, Field::Composer) {
        // Read across the placeholder's width over the field's line: its
        // box is the pill's whole height, whose rounded ends are not fill.
        let placeholder = Edges {
            top: b.top,
            bottom: b.bottom,
            ..Edges::of(&screen.by_id("AppWindow::composer-placeholder"))
        };
        assert!(
            words_at_start(
                &before,
                placeholder,
                rtl,
                &format!("{what}: the placeholder")
            ),
            "{what}: the placeholder short of its far edge"
        );
    }
    screen.click(&input);
    // The caret blinks: frames over more than one blink, each against
    // the first, so the caret is what comes and goes whichever phase the
    // press left it in (the address field holds focus from its page's
    // opening, so the press alone need change nothing).
    let first = screen.drawn();
    let mut frames = Vec::new();
    for _ in 0..4 {
        screen
            .now
            .set(screen.now.get() + Duration::from_millis(300));
        slint::platform::update_timers_and_animations();
        frames.push(screen.drawn());
    }
    let caret = caret_in(&first, &frames, b, &what);
    (caret_side(caret, &what), caret)
}

/// Item 27: an emptied name field's and composer's caret stand at the
/// start edge, the address field's at the left in both directions. Each
/// caret's distance from its box's edges is printed (`--nocapture`).
#[test]
fn an_emptied_fields_caret_stands_at_its_edge() {
    for which in [Field::Name, Field::Composer, Field::Address] {
        for size in [PHONE, WIDE] {
            for rtl in [false, true] {
                let (got, (from_left, from_right)) =
                    on_own_thread(move || emptied_case(size, rtl, which));
                eprintln!(
                    "caret {which:?} {}x{} rtl={rtl}: {from_left} px from the left, {from_right} px from the right",
                    size.0, size.1
                );
                let want = if matches!(which, Field::Address) {
                    Side::Left
                } else {
                    start(rtl)
                };
                assert_eq!(got, want, "{which:?} {}x{} rtl={rtl}", size.0, size.1);
            }
        }
    }
}

fn received_text(n: i64, body: &str) -> Received {
    let mut r = received_from(P);
    r.row = RowId::from_stored(100 + n);
    r.envelope.app_message_id = format!("{:032x}", 2_000 + n);
    body.clone_into(&mut r.envelope.text);
    r.received_at = 10 + n.unsigned_abs();
    r
}

/// Long enough to wrap in a bubble at both widths.
const LATIN: &str = "The quick brown fox jumps over the lazy dog, then keeps on running across the wide field until the evening comes and the light goes";
const HEBREW: &str = "שלום עולם, זהו משפט ארוך בעברית שנכתב כדי לעטוף לשתי שורות או יותר בתוך הבועה של ההודעה שהתקבלה כאן ועכשיו, ועוד מילים";

/// A received message of `paragraphs`, each its own line of the body: the
/// side each paragraph's ink stands at in its bubble, and how many lines
/// the most wrapped one drew.
fn received_case(
    size: (u32, u32),
    rtl: bool,
    paragraphs: &'static [&'static str],
) -> (Vec<Side>, usize) {
    let mut screen = Screen::new(size, rtl);
    let what = format!("received {}x{} rtl={rtl}", size.0, size.1);
    screen
        .model
        .received(received_text(1, &paragraphs.join("\n\n")));
    screen.view.select(direct(P));
    screen.settle();
    let ink = screen.drawn();
    let mut most = 0;
    let sides = paragraphs
        .iter()
        .map(|p| {
            let b = Edges::of(&screen.one(p, &what));
            most = most.max(ink.lines(b).len());
            side_of(&ink, b, &format!("{what}: {p:?}"))
        })
        .collect();
    (sides, most)
}

/// Every paragraph of a received message at `want`'s side in its bubble,
/// at both widths and in both directions.
fn received_cases(paragraphs: &'static [&'static str], want: fn(bool) -> Side) {
    let mut most = 0;
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            let (sides, lines) = on_own_thread(move || received_case(size, rtl, paragraphs));
            most = most.max(lines);
            assert_eq!(
                sides,
                vec![want(rtl); paragraphs.len()],
                "{paragraphs:?} {}x{} rtl={rtl}",
                size.0,
                size.1
            );
        }
    }
    assert!(
        most >= 2,
        "a wrapped paragraph was read: at most {most} lines"
    );
}

/// Item 27: a received Latin paragraph, wrapped, at its bubble's left.
#[test]
fn a_received_latin_paragraph_stands_at_the_left() {
    received_cases(&[LATIN], |_| Side::Left);
}

/// Item 27: a received Hebrew paragraph, wrapped, at its bubble's right.
#[test]
#[ignore = "needs a font that draws Hebrew: run with --ignored (acceptance 27)"]
fn a_received_hebrew_paragraph_stands_at_the_right() {
    received_cases(&[HEBREW], |_| Side::Right);
}

/// Item 27: a received Hebrew word then Latin words, at the right.
#[test]
#[ignore = "needs a font that draws Hebrew: run with --ignored (acceptance 27)"]
fn a_received_hebrew_then_latin_paragraph_stands_at_the_right() {
    received_cases(
        &[
            "שלום and then the rest of this paragraph goes on in Latin words for long enough to wrap onto a second line",
        ],
        |_| Side::Right,
    );
}

/// Item 27: Hebrew then Latin paragraphs, both at the right.
#[test]
#[ignore = "needs a font that draws Hebrew: run with --ignored (acceptance 27)"]
fn received_hebrew_then_latin_paragraphs_stand_at_the_right() {
    received_cases(&[HEBREW, "And a Latin one"], |_| Side::Right);
}

/// Item 27: Latin then Hebrew paragraphs, both at the left.
#[test]
#[ignore = "needs a font that draws Hebrew: run with --ignored (acceptance 27)"]
fn received_latin_then_hebrew_paragraphs_stand_at_the_left() {
    received_cases(&[LATIN, "שלום עולם"], |_| Side::Left);
}

/// Item 27: digits alone, then a Latin paragraph: the first paragraph
/// with a strong character decides, so both at the left, right to left
/// too, not at the window's start edge.
#[test]
fn received_digits_then_latin_paragraphs_stand_at_the_left() {
    received_cases(&["2026", LATIN], |_| Side::Left);
}

/// A Chats row's preview: the side its ink stands at in its box.
fn preview_case(size: (u32, u32), rtl: bool, channel: bool) -> Side {
    use slint::Model as _;
    let mut screen = Screen::new(size, rtl);
    let what = format!("preview channel={channel} {}x{} rtl={rtl}", size.0, size.1);
    let shown = if channel {
        // A channel with no post: its preview is the app's words.
        let id = ChannelId::parse("x").expect("a channel id");
        screen.model.channels_listed(vec![(id, 1)], Vec::new());
        text(UiText::ChannelNoPostsYet)
    } else {
        screen.model.received(received_text(1, "Hello there"));
        "Hello there"
    };
    screen.settle();
    let rows = screen.view.window().get_conversations();
    let index = (0..rows.row_count())
        .position(|i| rows.row_data(i).is_some_and(|r| r.preview == shown))
        .unwrap_or_else(|| panic!("{what}: a row previewing {shown:?}"));
    let mut previews: Vec<Edges> =
        ElementHandle::find_by_element_id(screen.view.window(), "AppWindow::row-preview")
            .map(|e| Edges::of(&e))
            .collect();
    assert_eq!(
        previews.len(),
        rows.row_count(),
        "{what}: one preview a row"
    );
    previews.sort_by(|a, b| a.top.total_cmp(&b.top));
    let ink = screen.drawn();
    side_of(&ink, previews[index], &what)
}

/// The look's section 7: a row's preview of a received message stands at
/// its text's side, and one in the app's own words at the start edge.
#[test]
fn a_rows_preview_stands_at_its_texts_side() {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            assert_eq!(
                on_own_thread(move || preview_case(size, rtl, false)),
                Side::Left,
                "a received Latin preview {}x{} rtl={rtl}",
                size.0,
                size.1
            );
            assert_eq!(
                on_own_thread(move || preview_case(size, rtl, true)),
                start(rtl),
                "a channel's words {}x{} rtl={rtl}",
                size.0,
                size.1
            );
        }
    }
}

/// One's own card row in a conversation, the card carrying `name`: the
/// side the name's ink stands at in its text box.
fn card_name_case(size: (u32, u32), rtl: bool, name: &'static str) -> Side {
    let mut screen = Screen::new(size, rtl);
    let what = format!("card name {name:?} {}x{} rtl={rtl}", size.0, size.1);
    screen.model.card_queued(
        RowId::from_stored(200),
        direct(P),
        format!("{:032x}", 3_000),
        interweave_human_ui_model::SentCard {
            name: name.to_owned(),
            photo: None,
        },
        50,
    );
    screen.view.select(direct(P));
    screen.settle();
    let b = Edges::of(&screen.by_id("AppWindow::card-name"));
    let ink = screen.drawn();
    side_of(&ink, b, &what)
}

/// The look's section 7: a card row's name stands at its own text's
/// side, as a received body does: Latin at the left in both directions,
/// digits alone or punctuation alone at the start edge. Mutation: the
/// row's `card_name_strong` set to `FirstStrong::None` fails it right to
/// left at "Ada".
#[test]
fn a_card_rows_name_stands_at_its_texts_side() {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            for (name, want) in [
                ("Ada", Side::Left),
                ("2026", start(rtl)),
                ("?!.,", start(rtl)),
            ] {
                assert_eq!(
                    on_own_thread(move || card_name_case(size, rtl, name)),
                    want,
                    "{name:?} {}x{} rtl={rtl}",
                    size.0,
                    size.1
                );
            }
        }
    }
}

// The panes' grid has one row, and a grid's row is as tall as its
// tallest child's minimum, hidden children's too: a pane whose minimum
// is taller than the room would stretch the one shown past the window's
// end. Each case reads the visible panes' bottoms.

impl Screen {
    /// The window's default font size, as a person's large text sets it.
    fn text_size(&self, px: f32) {
        i_slint_core::window::WindowInner::from_pub(self.view.window().window())
            .context()
            .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(px)));
    }

    /// Each pane in `ids` that is visible ends at or above `bottom`.
    fn panes_end_by(&self, ids: &[&str], bottom: f32, what: &str) {
        let mut read = 0;
        for id in ids {
            for e in ElementHandle::find_by_element_id(self.view.window(), id) {
                if e.computed_opacity() <= 0.0 || e.size().width <= 0.0 {
                    continue;
                }
                read += 1;
                let b = Edges::of(&e);
                eprintln!("{what}: {id} {b:?} (room to {bottom})");
                assert!(
                    b.bottom <= bottom + NEAR,
                    "{what}: {id} ends at {} past the room's end {bottom}: {b:?}",
                    b.bottom
                );
            }
        }
        assert!(read > 0, "{what}: no pane read");
    }
}

const PANE_IDS: [&str; 5] = [
    "AppWindow::list-pane",
    "AppWindow::peers-pane",
    "AppWindow::cards-pane",
    "AppWindow::conversation-pane",
    "AppWindow::trust-pane",
];

/// A phone's width, short, at large text, the keyboard up over the
/// Chats list: the list, the one pane shown, ends above the keyboard,
/// with no conversation selected and with one selected and Back pressed.
fn phone_list_under_keyboard(rtl: bool) {
    let mut screen = Screen::new((412, 600), rtl);
    screen.text_size(28.0);
    screen.settle();
    let covered = 300.0;
    screen.view.window().set_keyboard_overlap(covered);
    screen.settle();
    let bottom = 600.0 - covered;
    let what = format!("phone list rtl={rtl}");
    assert!(screen.view.window().get_list_shown(), "{what}: the list");
    screen.panes_end_by(&PANE_IDS, bottom, &what);

    screen.view.window().set_keyboard_overlap(0.0);
    screen.view.select(direct(P));
    screen.settle();
    assert!(screen.view.window().invoke_handle_back(), "{what}: Back");
    screen.settle();
    screen.view.window().set_keyboard_overlap(covered);
    screen.settle();
    assert!(
        screen.view.window().get_list_shown(),
        "{what}: the list again"
    );
    screen.panes_end_by(&PANE_IDS, bottom, &format!("{what}, after a conversation"));
}

/// The grid's row height, (a): see above.
#[test]
fn a_phones_list_under_the_keyboard_is_not_stretched_by_the_hidden_pane() {
    for rtl in [false, true] {
        on_own_thread(move || phone_list_under_keyboard(rtl));
    }
}

/// A wide, short window: each second pane beside the list, and both end
/// at the window's end.
fn wide_short_panes(rtl: bool) {
    let (w, h) = (900, 300);
    let mut screen = Screen::new((w, h), rtl);
    let what = format!("{w}x{h} rtl={rtl}");
    let bottom = h as f32;
    screen.panes_end_by(&PANE_IDS, bottom, &format!("{what} the empty pane"));
    screen.view.select(direct(P));
    screen.settle();
    screen.panes_end_by(&PANE_IDS, bottom, &format!("{what} a conversation"));
    screen.open_contact();
    screen.panes_end_by(&PANE_IDS, bottom, &format!("{what} a contact's page"));
    screen.open_identity();
    screen.panes_end_by(&PANE_IDS, bottom, &format!("{what} an identity's page"));
    screen.press(text(UiText::AppOptions));
    screen.press(text(UiText::TrustHeading));
    assert!(screen.view.window().get_trust_page(), "{what}: Trust");
    screen.panes_end_by(&PANE_IDS, bottom, &format!("{what} Trust"));
    screen.press(text(UiText::AppOptions));
    screen.press(text(UiText::PeersTitle));
    assert!(screen.view.window().get_peers_page(), "{what}: Peers");
    screen.panes_end_by(&PANE_IDS, bottom, &format!("{what} Peers"));
}

/// The grid's row height, (b): see above.
#[test]
fn a_wide_short_windows_panes_end_at_its_end() {
    for rtl in [false, true] {
        on_own_thread(move || wide_short_panes(rtl));
    }
}
