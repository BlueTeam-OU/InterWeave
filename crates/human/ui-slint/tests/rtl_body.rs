// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Design 2026-10-16-android-look.md section 7's right-to-left item and
//! section 11 item 27's parts "Panes", "A card page's body", "Machine
//! strings", "Typed and received text", "Row titles and author lines" and
//! "A reply line and an own card row", and section 7's "inside each pane
//! every place mirrors" on Chats' no-reach banner and the Peers pages
//! (Peers below; the Pixel 9a run of 2026-12-31, `apps/human-android/
//! device-runs/2026-12-31-pixel-9a-rtl-acceptance-27.md`, found them
//! unmirrored), at a phone's 412 x 915 and a
//! two-pane 1100 x 750, each case right to left and, as the control, left
//! to right. Drawn by the desktop's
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
//!   photo and Create; Remove photo on each of the three pages), the
//!   photo circles, stand with their edge at the body's content edge at
//!   the start (the right, right to left); a contact's photo line and
//!   Remove photo stand under its circle, in that order (cards section
//!   6.3); a contact route's menu button stands at the row's END (the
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
//!   the start edge. A just-opened empty name field's (the add form's)
//!   and composer's caret stand at the start edge, the address field's at
//!   the left, and a `PeerId` pasted into the empty address field at the
//!   left.
//! - Row titles and author lines: a Chats row titled with a short
//!   `PeerId`, a channel's row and a row titled with a Latin contact name
//!   have their title at the left in both directions; a row titled with a
//!   short `PeerId` and a route, always cut, has its ellipsis at its
//!   right in both directions; a Latin name with its mark at the left
//!   too, the mark at the name's right; a Hebrew name, alone or with its
//!   mark, at the right, the mark at the name's left; a name with no
//!   strong character, alone or with its mark, at the start edge, the
//!   mark at the name's right; each name's side the same before and
//!   after the mark appears. A cut title's ellipsis stands at the end of
//!   its direction. A channel bubble's author line stands at the left of
//!   the bubble's text area, under a wider body. The direction mark a row
//!   draws is said nowhere.
//! - A reply line and an own card row: the reply line at the start edge
//!   of the bubble's text area over a Latin and a Hebrew body; one's own
//!   card row's photo at the start edge, at the name's right right to
//!   left. The cases that draw Hebrew are
//!   `#[ignore]`d (item 27's Check): run them with `--ignored` on a host
//!   whose fonts draw Hebrew; on one without, they fail.
//! - Peers: the no-reach banner's words stand at its card's start edge
//!   and its Peers at the card's end edge, the card inside the list's
//!   pane. On the Peers page, empty and with rows, Show my address and
//!   Add an address stand at the body's start edge; a row stands at it,
//!   its menu button at the end edge and its Trust between; the row's
//!   short `PeerId` and host from the row's left in both directions, a
//!   contact's Latin name at the left, its state and origin at the start
//!   edge; a configured row's menu says why it cannot be removed at the
//!   start edge. Show my address: Copy all addresses and Copy `PeerId` at
//!   the start edge, its lines and `PeerId` from the left; with no address,
//!   its lines at the start edge. The add page's first step with three,
//!   two or one scan control: the first offered and Add at the start edge,
//!   each control after the one before it in reading order on one row, or
//!   each at the start edge on a row of its own where the one row's
//!   measured sum is wider than the column (the wide window always takes
//!   one row), the field's
//!   label and helper at the start edge, and Add's progress mark after it
//!   once pressed. Its second step: Trust at the start edge, Not now after
//!   it, Copy `PeerId` at the start edge, the full `PeerId` from the left.
//!   Every text of the app's drawn in each of these bodies begins at the
//!   start edge, and Tab walks the same stops in both directions (a row,
//!   its Trust, then its menu; the scan controls in reading order; Trust,
//!   then Not now).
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
//! the list ending at 338 for a room to 300. Row titles and the rest: the
//! row title aligned `root.rtl ? right : left` -- fails
//! `machine_and_latin_titles_stand_at_the_left_in_both_directions` right
//! to left at "Ada", the short `PeerId` and "#x", and
//! `a_latin_names_title_and_its_mark_stand_at_the_left`; the title's side
//! taken from `first_strong(&summary.drawn_title)` -- fails
//! `a_hebrew_names_title_and_its_mark_stand_at_the_right` left to right
//! at "with its mark", and not
//! `a_no_strong_names_title_and_its_mark_stand_at_the_start_edge`; the
//! title of a name with no strong character held at the left -- fails
//! that test right to left at the marked title; the name led by an RLM
//! -- fails it where it checks the mark at the name's right; the row
//! drawn without its direction mark -- fails
//! `a_hebrew_names_title_and_its_mark_stand_at_the_right` at the name's
//! columns and `a_cut_hebrew_titles_ellipsis_stands_at_its_left`
//! (the ellipsis then at the right); the author line given
//! `item.text-alignment` -- fails
//! `a_channel_bubbles_author_line_stands_at_the_left` right to left; the
//! row labelled by `row.title-drawn` -- fails
//! `a_rows_label_and_an_author_line_say_no_direction_mark` at the Chats
//! list; the reply line given `Bidi.side(row.body-strong, root.rtl)` --
//! fails both reply tests; the card row's photo drawn first in both
//! directions -- fails both own card row photo tests right to left; the
//! address field aligned by the window's start edge -- fails
//! `a_just_opened_fields_caret_stands_at_its_edge` and
//! `a_peer_id_pasted_into_an_empty_address_field_stands_at_the_left`
//! right to left. The side reading itself: no `UNHUNG_SPACE` for a line
//! before the last -- fails
//! `a_line_short_by_an_unhung_space_before_the_last_stands_at_its_side`,
//! and under `DejaVu Sans` alone
//! `a_received_hebrew_then_latin_paragraph_stands_at_the_right`; the last
//! line given it too -- fails
//! `a_last_line_short_by_an_unhung_space_is_at_no_side`; a typed field
//! read as lines (`side_of` in `typed_case`) -- fails
//! `typed_punctuation_alone_stands_at_the_start_edge` under `DejaVu Sans`
//! alone. Peers: the add
//! page's helper without `root.start-text` -- fails
//! `the_add_pages_first_step_mirrors_its_places` at "add (true, true,
//! true) 412x915 rtl=true" on the helper's ink; a Peers row's columns not
//! mirrored (the row `col: 0`, the menu after Trust both ways) -- fails
//! `the_peers_page_and_its_rows_mirror_their_places` at "Peers with rows
//! 412x915 rtl=true: row 0", the row's start edge; the no-reach card's
//! columns not mirrored (its words `col: 0`, its action `col: 1`) --
//! fails `the_no_reach_banner_mirrors_its_places` at "its words"; Open an
//! image's column counted from the left both ways -- fails the add page
//! test at "add (false, true, true) 412x915 rtl=true", Paste an image
//! drawn over it (with all three offered the middle column is the same
//! both ways, so that case alone would not); step two's Trust at `col: 0`
//! both ways -- fails `the_add_pages_trust_step_mirrors_its_places` at
//! "Not now after Trust"; a Peers row's name at `left` in place of
//! `Bidi.of` -- fails `the_peers_page_and_its_rows_mirror_their_places`
//! at "Peers with rows 412x915 rtl=true: a name with no strong character
//! at the start edge".
//!
//! What this cannot prove: the phone's renderer (Skia) and Android's
//! fonts; a Peers row's whole address, which the row does not draw (its
//! lines, `accessible-role: none`, are read by their element ids); Show's
//! line for more addresses than a code holds, which these cases do not
//! reach; emoji alone, which a host's
//! fonts may not draw (item 27 leaves it to the phone run); the order of
//! characters in a paragraph with no strong character, which the phone
//! run checks; the order of a pasted `PeerId`'s characters, which hold no
//! right-to-left letter; where a short `PeerId` and a route stand within
//! a row's title, which a route's length always cuts at these widths (its
//! ellipsis is read at its right instead).

#![cfg(feature = "desktop")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
// Logical pixels of a positive layout, at scale 1, as buffer indices.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, ElementQuery};
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{AddressOrigin, Origin, PeerAddress, Received};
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
const Q: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";
/// Long enough to wrap at a phone's width, so a line after the first is
/// read too.
const FINGERPRINT: &str =
    "0123 4567 89ab cdef 0123 4567 89ab cdef 0123 4567 89ab cdef 0123 4567 89ab cdef";

struct Frames {
    window: Rc<MinimalSoftwareWindow>,
    now: Rc<Cell<Duration>>,
    /// What a paste takes: a test puts it there.
    clipboard: Rc<RefCell<Option<String>>>,
}

impl Platform for Frames {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.now.get()
    }

    fn set_clipboard_text(&self, text: &str, clipboard: slint::platform::Clipboard) {
        if clipboard == slint::platform::Clipboard::DefaultClipboard {
            self.clipboard.replace(Some(text.to_owned()));
        }
    }

    fn clipboard_text(&self, clipboard: slint::platform::Clipboard) -> Option<String> {
        (clipboard == slint::platform::Clipboard::DefaultClipboard)
            .then(|| self.clipboard.borrow().clone())
            .flatten()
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
        photo_from_card: photo.then_some(true),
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
    clipboard: Rc<RefCell<Option<String>>>,
    view: View,
    model: UiModel,
    width: u32,
    height: u32,
}

impl Screen {
    fn new((width, height): (u32, u32), rtl: bool) -> Self {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        let now = Rc::new(Cell::new(Duration::ZERO));
        let clipboard = Rc::new(RefCell::new(None));
        slint::platform::set_platform(Box::new(Frames {
            window: Rc::clone(&window),
            now: Rc::clone(&now),
            clipboard: Rc::clone(&clipboard),
        }))
        .expect("the platform");
        window.set_size(PhysicalSize::new(width, height));
        let view = View::new(RuntimeHost::Daemon).expect("a window");
        view.window().show().expect("shown");
        view.window().set_rtl(rtl);
        // A window narrower than the two-pane layout's 600 px is a
        // phone's, and draws at its text size (`common::phone_text`).
        common::phone_or_desktop_text(view.window().window(), width < 600);
        let mut screen = Self {
            window,
            now,
            clipboard,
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
    if photo {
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
            // Cards section 6.3: "the 96 dp avatar; under it, the photo's
            // provenance line ..., and Remove photo", in both directions
            // (its start edge is held above with the other controls).
            let circle = Edges::of(&circles[0]);
            let source = screen.view.window().get_contact_photo_source().to_string();
            assert!(!source.is_empty(), "{what}: the photo's line is drawn");
            let line = Edges::of(&screen.one(&source, &what));
            let remove = Edges::of(&screen.one(text(UiText::RemovePhoto), &what));
            assert!(
                line.top >= circle.bottom && remove.top >= line.bottom,
                "{what}: under the photo {circle:?}, its line {line:?}, then Remove photo {remove:?}"
            );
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
    for (i, b) in actions.iter().chain(&creates).enumerate() {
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

/// How much further a wrapped line before a text's last may stop short of
/// its aligned edge: one space of the body's 16 px, in the widest font a
/// run draws it in (`DejaVu Sans`, CI's: 0.318 em, 5.1 px; `Noto Sans` 4.2).
/// Parley 0.12 does not apply UAX #9 L1 (its `line_break.rs`, "We don't
/// currently apply UAX #9 L1"), so a line's trailing space whose run is
/// not at the paragraph's level -- Latin words in a right-to-left one --
/// does not hang past the line's end but is drawn at the aligned edge.
/// Without it `a_received_hebrew_then_latin_paragraph_stands_at_the_right`
/// fails under `DejaVu Sans` alone (its middle line ends 5.4 px short).
const UNHUNG_SPACE: f32 = 6.0;

/// Which side of `b` every line of ink in it stands at: each line's first
/// ink at the box's left, and not every line's last at its right, or the
/// other way round. Ink at both or neither is no answer. A line before the
/// last may stand an [`UNHUNG_SPACE`] further in; the last line, with no
/// break after it, may not.
fn side_of(ink: &Ink, b: Edges, what: &str) -> Side {
    side_of_lines(&ink.lines(b), b, what)
}

/// [`side_of`] for a field that is one line by its own declaration
/// (`single-line: true`): all its ink is that one line. [`Ink::lines`]
/// splits a line where a row of pixels between its glyphs' parts draws
/// nothing, and "?!.," has one in both fonts measured -- the row
/// between the stems of "?" and "!" and their dots -- so it was read as
/// two lines, the upper ending 12 px short of the right edge in `DejaVu
/// Sans` (9 px in `Noto Sans`, inside the allowance for a line before
/// the last, which passed by that alone).
fn side_of_one_line(ink: &Ink, b: Edges, what: &str) -> Side {
    let line = ink.lines(b).into_iter().reduce(|a, l| Line {
        first: a.first.min(l.first),
        last: a.last.max(l.last),
    });
    side_of_lines(line.as_slice(), b, what)
}

fn side_of_lines(lines: &[Line], b: Edges, what: &str) -> Side {
    assert!(!lines.is_empty(), "{what}: drew nothing in {b:?}");
    let near = |at: usize| {
        BEARING
            + if at + 1 < lines.len() {
                UNHUNG_SPACE
            } else {
                0.0
            }
    };
    let left = lines
        .iter()
        .enumerate()
        .all(|(at, l)| l.first - b.left <= near(at));
    let right = lines
        .iter()
        .enumerate()
        .all(|(at, l)| b.right - l.last <= near(at));
    match (left, right) {
        (true, false) => Side::Left,
        (false, true) => Side::Right,
        _ => panic!("{what}: no one side (box {b:?}, lines {lines:?})"),
    }
}

/// A 100 x 30 frame with a line of ink across columns `first..last` in
/// each of its three 10 px bands, for reading [`side_of`] on known lines.
fn three_lines(lines: [(usize, usize); 3]) -> (Ink, Edges) {
    let width = 100;
    let mut buffer = vec![PremultipliedRgbaColor::default(); width * 30];
    for (band, (first, last)) in lines.into_iter().enumerate() {
        for y in band * 10 + 3..band * 10 + 7 {
            for x in first..last {
                buffer[y * width + x] = PremultipliedRgbaColor {
                    red: 255,
                    green: 255,
                    blue: 255,
                    alpha: 255,
                };
            }
        }
    }
    let b = Edges {
        left: 0.0,
        top: 0.0,
        right: 100.0,
        bottom: 30.0,
    };
    (Ink { buffer, width }, b)
}

/// A wrapped line before the last stopping one unhung space short of the
/// right edge still stands at the right ([`UNHUNG_SPACE`]).
#[test]
fn a_line_short_by_an_unhung_space_before_the_last_stands_at_its_side() {
    let (ink, b) = three_lines([(1, 100), (40, 94), (60, 100)]);
    assert_eq!(side_of(&ink, b, "middle line 6 short"), Side::Right);
}

/// The last line has no break after it, so no space to leave unhung: one
/// stopping as far short of the right edge is at neither side.
#[test]
#[should_panic(expected = "no one side")]
fn a_last_line_short_by_an_unhung_space_is_at_no_side() {
    let (ink, b) = three_lines([(1, 100), (40, 100), (60, 94)]);
    side_of(&ink, b, "last line 6 short");
}

/// One line drawn as parts with empty rows between them, as "?!.," is
/// (the stems above, the dots and the commas below), its upper parts
/// ending 12 px short of the right edge, as `DejaVu Sans` drew it: read
/// as one line it stands at the right ([`side_of_one_line`]), where read
/// as lines it is at no side, the test below.
#[test]
fn a_one_line_fields_parts_read_as_its_one_line() {
    let (ink, b) = three_lines([(70, 88), (70, 88), (72, 100)]);
    assert_eq!(side_of_one_line(&ink, b, "one line in parts"), Side::Right);
}

/// The control for the test above: the same ink read as lines.
#[test]
#[should_panic(expected = "no one side")]
fn a_one_line_fields_parts_read_as_lines_are_at_no_side() {
    let (ink, b) = three_lines([(70, 88), (70, 88), (72, 100)]);
    side_of(&ink, b, "one line in parts, as lines");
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
    // Both fields are one line: the name's TextInput says
    // `single-line: true`, the composer's takes Slint's default, true.
    side_of_one_line(&ink, Edges::of(&input), &what)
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

// Item 27's "Row titles and author lines" and "A reply line and an own
// card row" (the look's section 7, a Chats row's title): a Chats row's
// title and a channel bubble's author line follow what they show, read
// from their ink as the cases above are. Every title here is narrower
// than its area, but the cut ones, so a title at the left, at the right
// and at the start edge are told apart.

/// Peers no contact holds unless a case lists one for them (the Peers
/// page's rows name R's "1."): Chats titles their rows with a short
/// `PeerId`.
const R: &str = "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e";
const S: &str = "12D3KooW9xCm2jWjNVrwh51SWCQBMYdMyeU3NpT85QhLVkF6PcNM";
const T: &str = "12D3KooWAkJJFJbqnb5JovQcRRUpVTqX2o8v2P3tg9wHSpnZmYjp";
/// Short enough, with its mark, for a two-pane row's title.
const HEBREW_NAME: &str = "שרה";
/// Too long for a row's title at either width.
const LONG_LATIN_NAME: &str =
    "Ada Augusta King Byron Lovelace Countess of Lovelace and Analyst of Engines";
const LONG_HEBREW_NAME: &str =
    "שרה כהן לוי מירושלים הבירה שעל ההר הגבוה ליד הים התיכון והמדבר הגדול";

fn route(p: &str, at: &str) -> ConversationKey {
    ConversationKey::Direct {
        peer: peer(p),
        endpoint: Some(endpoint_id(at)),
    }
}

/// A message received from `p` on its route `at`, now: a row shows
/// today's time, short, which leaves its title the most room (a date
/// takes a wrapped column, and a marked title would not fit a two-pane
/// row beside it).
fn received_on(p: &str, at: &str, n: i64, body: &str) -> Received {
    let mut r = received_text(n, body);
    r.origin = Origin::Direct {
        peer: peer(p),
        endpoint: endpoint_id(at),
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after 1970");
    r.received_at = u64::try_from(now.as_millis()).expect("a time") + n.unsigned_abs();
    r
}

/// A contact `name` holding `p`'s route "human".
fn named(id: &str, name: &str, p: &str) -> ContactView {
    ContactView {
        contact_id: id.to_owned(),
        name: name.to_owned(),
        routes: vec![RouteView {
            peer: peer(p),
            endpoint: endpoint_id("human"),
            fingerprint: None,
        }],
        ..contact()
    }
}

/// A Chats row's title as drawn: its box, and the frame.
struct Title {
    b: Edges,
    ink: Ink,
}

impl Title {
    /// Every column of the box from its top: the pixels a column draws.
    fn column(&self, x: usize) -> Vec<(u8, u8, u8, u8)> {
        let (y0, y1) = (self.b.top.ceil() as usize, self.b.bottom.floor() as usize);
        (y0..y1).map(|y| self.ink.at(x, y)).collect()
    }

    /// The one line of ink: its first and last column.
    fn line(&self, what: &str) -> (usize, usize) {
        let lines = self.ink.lines(self.b);
        assert_eq!(lines.len(), 1, "{what}: one line of title ({lines:?})");
        (lines[0].first as usize, lines[0].last as usize)
    }

    fn side(&self, what: &str) -> Side {
        side_of(&self.ink, self.b, what)
    }

    /// A cut title's ink spans its box, but for an elided end's room.
    fn assert_cut(&self, what: &str) {
        let (first, last) = self.line(what);
        let (first, last) = (first as f32 - self.b.left, self.b.right - last as f32);
        assert!(
            first + last < (self.b.right - self.b.left) * 0.1,
            "{what}: cut, its ink across its box ({first} from the left, {last} from the right)"
        );
    }
}

impl Screen {
    /// The Chats row of `key` drawn now: its title's box and ink.
    fn title_of(&self, key: &ConversationKey, what: &str) -> Title {
        use slint::Model as _;
        let rows = self.view.window().get_conversations();
        let drawn = self.model.drawn_title(key);
        let index = (0..rows.row_count())
            .position(|i| rows.row_data(i).is_some_and(|r| r.title == drawn))
            .unwrap_or_else(|| panic!("{what}: a row titled {drawn:?}"));
        let mut titles: Vec<Edges> =
            ElementHandle::find_by_element_id(self.view.window(), "AppWindow::row-title")
                .map(|e| Edges::of(&e))
                .collect();
        assert_eq!(titles.len(), rows.row_count(), "{what}: one title a row");
        titles.sort_by(|a, b| a.top.total_cmp(&b.top));
        Title {
            b: titles[index],
            ink: self.drawn(),
        }
    }

    /// The model's contacts `contacts`, and a message received on each of
    /// `on`, the list drawn.
    fn titled(&mut self, contacts: Vec<ContactView>, on: &[(&str, &str)]) {
        self.model.contacts_listed(contacts);
        for (n, (p, at)) in (0..).zip(on) {
            self.model.received(received_on(p, at, n, "hello"));
        }
        self.settle();
    }
}

/// Each machine title -- a short `PeerId`, a short `PeerId` and a
/// route, a channel's "#" and its id -- and a Latin contact name: the
/// side its ink stands at.
fn machine_titles_case(size: (u32, u32), rtl: bool) -> Vec<(String, Side)> {
    let mut screen = Screen::new(size, rtl);
    let id = ChannelId::parse("x").expect("a channel id");
    screen
        .model
        .channels_listed(vec![(id.clone(), 1)], Vec::new());
    screen.titled(
        vec![named("c1", "Ada", P)],
        &[(P, "human"), (R, "human"), (T, "human"), (T, "other")],
    );
    let keys = [
        direct(P),
        direct(R),
        route(T, "human"),
        route(T, "other"),
        ConversationKey::Channel(id),
    ];
    // The premise: each title is the kind it is read as.
    let titles: Vec<String> = keys.iter().map(|k| screen.model.title(k)).collect();
    assert_eq!(titles[0], "Ada");
    assert_eq!(titles[1], interweave_human_ui_model::short_peer(R));
    let short = interweave_human_ui_model::short_peer(T);
    assert!(
        titles[2].starts_with(&format!("{short} / "))
            && titles[3].starts_with(&format!("{short} / ")),
        "{titles:?}"
    );
    assert_eq!(titles[4], "#x");
    keys.iter()
        .zip(titles)
        .enumerate()
        .map(|(i, (key, title))| {
            let what = format!("{title:?} {}x{} rtl={rtl}", size.0, size.1);
            let drawn = screen.title_of(key, &what);
            // A route is an endpoint's derived name (ADR-0067), as long as
            // a `PeerId`: a short `PeerId` and a route never fit a row's
            // title at these widths, so that title is cut, and it runs left
            // to right from the left when its ellipsis stands at its right
            // (its own short `PeerId`'s "…" is at its left).
            let stands = if (2..4).contains(&i) {
                drawn.assert_cut(&what);
                let (_, at_right) = ellipsis_ends(&drawn, &what);
                assert!(at_right, "{what}: cut at its right");
                Side::Left
            } else {
                drawn.side(&what)
            };
            (title, stands)
        })
        .collect()
}

/// Item 27: a row titled with a short `PeerId`, a channel's row and a row
/// titled with a Latin contact name have their title at the left, in both
/// directions; a row titled with a short `PeerId` and a route, which is
/// always cut, has its ellipsis at its right, the end of a left-to-right
/// title. Mutation: the row title
/// aligned by the window's start edge (`root.rtl ? right : left`) fails it
/// right to left at "Ada" and at the short `PeerId`.
#[test]
fn machine_and_latin_titles_stand_at_the_left_in_both_directions() {
    // Every title read before the verdict, so a failure names each.
    let mut wrong = Vec::new();
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            for (title, side) in on_own_thread(move || machine_titles_case(size, rtl)) {
                if side != Side::Left {
                    wrong.push(format!(
                        "{title:?} {}x{} rtl={rtl}: {side:?}",
                        size.0, size.1
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "not at the left: {wrong:#?}");
}

/// The peer the mark cases title: its short form, the mark, ends in
/// narrow letters, so "Ada" with its mark fits a two-pane row's title
/// area with room to spare. `P`'s tail ("4kx6nXTN") left it 2 px on
/// `DejaVu Sans`, CI's font (run 51752920532: ink 77..211 in 77..213,
/// reproduced here with `DejaVu Sans` as the only font), and this tail 32
/// px; on Noto Sans `P` left 28. A title that does not fit is cut, and
/// the cut title is the one case not narrower than its area
/// (`cut_case`).
const M: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBjitfijrti";

/// `name` titling `M`'s row alone, then with its mark once `S`'s
/// contact takes the same name: both titles as drawn.
fn mark_case(size: (u32, u32), rtl: bool, name: &'static str) -> (Title, Title) {
    let alone = on_own_thread(move || {
        let mut alone = Screen::new(size, rtl);
        alone.titled(vec![named("c1", name, M)], &[(M, "human"), (S, "human")]);
        assert_eq!(alone.model.title(&direct(M)), name, "alone");
        alone.title_of(&direct(M), "alone")
    });
    let marked = on_own_thread(move || marked_title(size, rtl, name));
    (alone, marked)
}

/// `name` titling `M`'s row with its mark, `S`'s contact of the same name.
fn marked_title(size: (u32, u32), rtl: bool, name: &'static str) -> Title {
    let mut marked = Screen::new(size, rtl);
    marked.titled(
        vec![named("c1", name, M), named("c2", name, S)],
        &[(M, "human"), (S, "human")],
    );
    let title = marked.model.title(&direct(M));
    assert!(
        title.starts_with(name) && title.len() > name.len(),
        "the mark appeared: {title:?}"
    );
    marked.title_of(&direct(M), "marked")
}

/// Item 27: `name`'s row has its title at `want(rtl)` alone and with its
/// mark beside it, the mark at the name's `mark` side. Where the mark
/// stands away from the title's side the name keeps its place in the box,
/// and its columns are drawn the same in the marked title. Where the mark
/// stands on the title's side the name moves by the mark's width, a
/// fraction of a pixel, and is shaded differently (seen right to left with
/// "2026": the same stroke at 206 alone and 228 marked), so it is found by
/// its ink: the name's per-column ink matches the marked line's end away
/// from `mark` better than the end at `mark`.
fn mark_cases(name: &'static str, want: fn(bool) -> Side, mark: Side) {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            let what = format!("{name:?} {}x{} rtl={rtl}", size.0, size.1);
            let want = want(rtl);
            let (alone, marked) = mark_case(size, rtl, name);
            assert_eq!(marked.side(&what), want, "{what}: with its mark");
            assert_eq!(alone.side(&what), want, "{what}: alone");
            // Narrower than its area: neither end cut.
            for (t, which) in [(&alone, "alone"), (&marked, "marked")] {
                assert_eq!(
                    ellipsis_ends(t, &what),
                    (false, false),
                    "{what}: {which}, not cut"
                );
            }
            let (a0, a1) = alone.line(&what);
            let (m0, m1) = marked.line(&what);
            let width = a1 - a0 + 1;
            assert!(
                m1 - m0 + 1 > width + 8,
                "{what}: the mark beside the name ({a0}..{a1} alone, {m0}..{m1} marked)"
            );
            if mark == want {
                let name_ink = alone.ink_profile(a0, width);
                let (near, far) = match mark {
                    Side::Right => (m0, m1 + 1 - width),
                    Side::Left => (m1 + 1 - width, m0),
                };
                let (name_end, mark_end) = (
                    marked.profile_distance(&name_ink, near),
                    marked.profile_distance(&name_ink, far),
                );
                let total: i64 = name_ink.iter().sum();
                assert!(
                    name_end < mark_end && name_end * 2 < total,
                    "{what}: the name at the marked line's end away from its mark \
                     (ink distance {name_end} there, {mark_end} at the mark's end, \
                     the name's ink {total})"
                );
            } else {
                // The name's columns, read from each box's own left.
                let shift = |x: usize, t: &Title| x - t.b.left.ceil() as usize;
                let kept = match want {
                    Side::Left => shift(m0, &marked) == shift(a0, &alone),
                    Side::Right => shift(m1, &marked) == shift(a1, &alone),
                };
                assert!(
                    kept,
                    "{what}: the name where it stood alone ({a0}..{a1} alone, {m0}..{m1} marked)"
                );
                for x in a0..=a1 {
                    let at = marked.b.left.ceil() as usize + shift(x, &alone);
                    assert_eq!(
                        alone.column(x),
                        marked.column(at),
                        "{what}: the name is drawn as it was alone (column {})",
                        x - a0
                    );
                }
            }
        }
    }
}

impl Title {
    /// The ink of `width` columns from `x`: each column's darkness summed.
    fn ink_profile(&self, x: usize, width: usize) -> Vec<i64> {
        (x..x + width)
            .map(|c| {
                self.column(c)
                    .iter()
                    .map(|&(r, g, b, _)| 765 - i64::from(r) - i64::from(g) - i64::from(b))
                    .sum()
            })
            .collect()
    }

    /// How far `profile` is from this title's ink from `x`, at the best of
    /// one column either way (a name moved by a fraction of a pixel).
    fn profile_distance(&self, profile: &[i64], x: usize) -> i64 {
        [x.saturating_sub(1), x, x + 1]
            .into_iter()
            .map(|from| {
                self.ink_profile(from, profile.len())
                    .iter()
                    .zip(profile)
                    .map(|(a, b)| (a - b).abs())
                    .sum::<i64>()
            })
            .min()
            .expect("three offsets")
    }
}

/// Item 27: a Latin name, alone and with its mark ("{name} ({peer})"),
/// at the left in both directions, the mark at the name's right, and the
/// same side before and after the mark appears. Mutation: the row title
/// aligned by the window's start edge fails it right to left.
#[test]
fn a_latin_names_title_and_its_mark_stand_at_the_left() {
    mark_cases("Ada", |_| Side::Left, Side::Right);
}

/// Item 27: a name with no strong character ("2026"), alone and with its
/// mark, at the start edge -- the left left to right, the right right to
/// left -- the mark at the name's right in both directions, and the same
/// side before and after the mark appears. Mutations: the title of a name
/// with no strong character held at the left (`TitleShows::Name(None)`
/// as `FirstStrong::Ltr` in `title_strong`) fails it right to left at the
/// marked title; the name led by an RLM in `row_title` fails it where it
/// checks that the mark stands at the name's right. The title's side
/// decided by the drawn title's first strong character does not: the
/// drawn title isolates the mark's short `PeerId` as well as the name, so
/// it holds no strong character outside an isolate and the side is the
/// start edge's either way.
#[test]
fn a_no_strong_names_title_and_its_mark_stand_at_the_start_edge() {
    mark_cases("2026", start, Side::Right);
}

/// Item 27: a Hebrew name, alone and with its mark, at the right in both
/// directions, the mark at the name's left. Mutations: the title's side
/// decided by the drawn title's first strong character (`first_strong(
/// &summary.drawn_title)`, whose name is isolated) fails it with the
/// layout set left to right at the marked title; the row drawn with no
/// direction mark fails it at the mark's side.
#[test]
#[ignore = "needs a font that draws Hebrew: run with --ignored (acceptance 27)"]
fn a_hebrew_names_title_and_its_mark_stand_at_the_right() {
    mark_cases(HEBREW_NAME, |_| Side::Right, Side::Left);
}

/// Which ends of a title's line are an ellipsis: from that end inward,
/// before the first column with ink in the line's upper half, at least
/// two separate dots -- runs of ink low in the line. Two, not three: the
/// renderer can draw the ellipsis's inner dot against the glyph before it
/// (seen at 1100 x 750, its columns then joined to a letter's). A name or
/// a route ends in no such pair; a short `PeerId` begins with its own
/// "…". At its left, at its right.
fn ellipsis_ends(title: &Title, what: &str) -> (bool, bool) {
    let (first, last) = title.line(what);
    let (y0, y1) = (title.b.top.ceil() as usize, title.b.bottom.floor() as usize);
    let fill = title.ink.at(title.b.left.ceil() as usize, y0);
    let rows = |x: usize| -> Option<(usize, usize)> {
        let inked: Vec<usize> = (y0..y1).filter(|&y| title.ink.at(x, y) != fill).collect();
        Some((*inked.first()?, *inked.last()?))
    };
    let spans: Vec<Option<(usize, usize)>> = (first..last).map(rows).collect();
    let top = spans.iter().flatten().map(|s| s.0).min().expect("ink");
    let bottom = spans.iter().flatten().map(|s| s.1).max().expect("ink");
    let low = top + (bottom - top) / 2;
    let dots = |columns: &mut dyn Iterator<Item = &Option<(usize, usize)>>| {
        let (mut runs, mut inside) = (0, false);
        for column in columns {
            match column {
                Some((t, _)) if *t <= low => break,
                Some(_) => {
                    runs += usize::from(!inside);
                    inside = true;
                }
                None => inside = false,
            }
        }
        runs >= 2
    };
    (dots(&mut spans.iter()), dots(&mut spans.iter().rev()))
}

/// `name`, too long for its row, with its mark: where its ellipsis
/// stands, and that the title was cut (its ink from edge to edge).
fn cut_case(size: (u32, u32), rtl: bool, name: &'static str) -> Option<Side> {
    let what = format!("cut {name:?} {}x{} rtl={rtl}", size.0, size.1);
    let mut screen = Screen::new(size, rtl);
    screen.titled(
        vec![named("c1", name, P), named("c2", name, S)],
        &[(P, "human"), (S, "human")],
    );
    let title = screen.title_of(&direct(P), &what);
    title.assert_cut(&what);
    match ellipsis_ends(&title, &what) {
        (true, false) => Some(Side::Left),
        (false, true) => Some(Side::Right),
        _ => None,
    }
}

fn cut_cases(name: &'static str, want: Side) {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            assert_eq!(
                on_own_thread(move || cut_case(size, rtl, name)),
                Some(want),
                "the ellipsis of {name:?} {}x{} rtl={rtl}",
                size.0,
                size.1
            );
        }
    }
}

/// The look's section 8 with section 7: a cut Latin title's ellipsis at
/// its right, in both directions. The control of the Hebrew case.
#[test]
fn a_cut_latin_titles_ellipsis_stands_at_its_right() {
    cut_cases(LONG_LATIN_NAME, Side::Right);
}

/// A cut Hebrew title's ellipsis at its left, in both directions: its
/// paragraph runs right to left, as its name does. Mutation: the row
/// drawn with no direction mark fails it, the ellipsis then at the right.
#[test]
#[ignore = "needs a font that draws Hebrew: run with --ignored (acceptance 27)"]
fn a_cut_hebrew_titles_ellipsis_stands_at_its_left() {
    cut_cases(LONG_HEBREW_NAME, Side::Left);
}

/// A channel's received bubble, its body `body`: the author line's side
/// in its box, its ink's width and the body's.
fn author_case(size: (u32, u32), rtl: bool, body: &'static str) -> (Side, f32, f32) {
    let what = format!("author {}x{} rtl={rtl}", size.0, size.1);
    let mut screen = Screen::new(size, rtl);
    let id = ChannelId::parse("x").expect("a channel id");
    let mut post = received_text(1, body);
    post.origin = Origin::Channel {
        channel: id.clone(),
        publisher: peer(R),
    };
    screen.model.received(post);
    screen.view.select(ConversationKey::Channel(id));
    screen.settle();
    let short = interweave_human_ui_model::short_peer(R);
    let authors: Vec<ElementHandle> = screen
        .labelled(&short)
        .into_iter()
        .filter(|e| e.accessible_description().as_deref() == Some(R))
        .collect();
    assert_eq!(authors.len(), 1, "{what}: one author line");
    let ink = screen.drawn();
    let author = Edges::of(&authors[0]);
    let stands = side_of(&ink, author, &what);
    let width = |b: Edges| {
        let lines = ink.lines(b);
        lines.iter().map(|l| l.last - l.first).fold(0.0, f32::max)
    };
    let body = Edges::of(&screen.one(body, &what));
    (stands, width(author), width(body))
}

/// Item 27: a channel's received bubble's author line, a short `PeerId`,
/// stands at the left of the bubble's text area in both directions, the
/// body wider than it. Mutation: the author line aligned by the window's
/// start edge (`item.text-alignment`) fails it right to left.
#[test]
fn a_channel_bubbles_author_line_stands_at_the_left() {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            let (side, author, body) = on_own_thread(move || author_case(size, rtl, LATIN));
            let what = format!("{}x{} rtl={rtl}", size.0, size.1);
            assert!(
                body > author,
                "{what}: the body {body} wider than the author {author}"
            );
            assert_eq!(side, Side::Left, "{what}");
        }
    }
}

/// Every accessible label, description and value in the window holds no
/// direction mark.
fn no_mark_said(screen: &Screen, what: &str) -> usize {
    let mut read = 0;
    for e in ElementQuery::from_root(screen.view.window()).find_all() {
        for said in [
            e.accessible_label(),
            e.accessible_description(),
            e.accessible_value(),
        ]
        .into_iter()
        .flatten()
        {
            read += 1;
            assert!(
                !said.contains(['\u{200e}', '\u{200f}']),
                "{what}: a direction mark said in {said:?} ({:?})",
                e.id()
            );
        }
    }
    read
}

fn spoken_case(size: (u32, u32), rtl: bool) {
    use slint::Model as _;
    let what = format!("{}x{} rtl={rtl}", size.0, size.1);
    let mut screen = Screen::new(size, rtl);
    let id = ChannelId::parse("x").expect("a channel id");
    let mut post = received_text(9, LATIN);
    post.origin = Origin::Channel {
        channel: id.clone(),
        publisher: peer(R),
    };
    screen.model.received(post);
    screen.titled(
        vec![
            named("c1", "Ada", P),
            named("c2", "Ada", S),
            named("c3", HEBREW_NAME, T),
        ],
        &[(P, "human"), (S, "human"), (T, "human")],
    );
    // The premise: the rows draw their marks.
    let rows = screen.view.window().get_conversations();
    let drawn: Vec<String> = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .map(|r| r.title_drawn.to_string())
        .collect();
    assert_eq!(
        drawn.iter().filter(|t| t.starts_with('\u{200e}')).count(),
        2,
        "{what}: the Latin names' rows lead with LRM: {drawn:?}"
    );
    assert_eq!(
        drawn.iter().filter(|t| t.starts_with('\u{200f}')).count(),
        1,
        "{what}: the Hebrew name's row leads with RLM: {drawn:?}"
    );
    for row in (0..rows.row_count()).filter_map(|i| rows.row_data(i)) {
        assert!(
            !row.title.contains(['\u{200e}', '\u{200f}']),
            "{what}: the row's said title {:?}",
            row.title
        );
    }
    assert!(no_mark_said(&screen, &format!("{what} Chats")) > 0);
    for key in [direct(P), direct(T)] {
        let title = screen.model.drawn_title(&key);
        let label =
            interweave_human_ui_model::cluster::spoken(&title, text(UiText::ReplacedCharacter))
                .into_owned();
        screen.one(
            &label,
            &format!("{what}: the row of {title:?} by its label"),
        );
    }
    // A title is drawn text a person cannot select: no field to copy from.
    for row_title in ElementHandle::find_by_element_id(screen.view.window(), "AppWindow::row-title")
    {
        assert!(
            row_title
                .query_descendants()
                .find_all()
                .iter()
                .all(|e| e.type_name().as_deref() != Some("TextInput")),
            "{what}: a row's title holds no field"
        );
    }
    // The app bar of a marked title's conversation, and the author line.
    screen.view.select(direct(P));
    screen.settle();
    no_mark_said(&screen, &format!("{what} Ada's conversation"));
    screen.view.select(direct(T));
    screen.settle();
    no_mark_said(&screen, &format!("{what} the Hebrew name's conversation"));
    screen.view.select(ConversationKey::Channel(id));
    screen.settle();
    no_mark_said(&screen, &format!("{what} the channel"));
}

/// The look's section 7: the direction mark a row draws is never said --
/// not in the row's label or description, an author line's, the
/// conversation's app bar, or anything else a screen reader is given --
/// and a row's title holds no field to copy it from. Mutation: the row
/// labelled by `row.title-drawn` fails it at the Chats list.
#[test]
fn a_rows_label_and_an_author_line_say_no_direction_mark() {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            on_own_thread(move || spoken_case(size, rtl));
        }
    }
}

impl Screen {
    /// `which` just opened, nothing typed in it yet.
    fn just_opened(&mut self, which: Field) -> ElementHandle {
        match which {
            Field::Name => {
                self.open_add_form();
                let found: Vec<ElementHandle> = self
                    .labelled(text(UiText::CardName))
                    .into_iter()
                    .filter(|e| e.type_name().as_deref() == Some("TextInput"))
                    .collect();
                assert_eq!(found.len(), 1, "the add form's name field");
                found.into_iter().next().unwrap()
            }
            Field::Composer | Field::Address => field(self, which),
        }
    }

    /// Frames over more than one blink of a focused field's caret, each
    /// to be read against the first.
    fn blinking(&mut self) -> (Ink, Vec<Ink>) {
        let first = self.drawn();
        let mut frames = Vec::new();
        for _ in 0..4 {
            self.now.set(self.now.get() + Duration::from_millis(300));
            slint::platform::update_timers_and_animations();
            frames.push(self.drawn());
        }
        (first, frames)
    }
}

/// `which` just opened empty, then pressed into: its caret's side.
fn opened_case(size: (u32, u32), rtl: bool, which: Field) -> Side {
    let mut screen = Screen::new(size, rtl);
    let what = format!("{which:?} just opened {}x{} rtl={rtl}", size.0, size.1);
    let input = screen.just_opened(which);
    assert_eq!(
        input.accessible_value().as_deref().unwrap_or(""),
        "",
        "{what}: opened empty"
    );
    screen.click(&input);
    let (first, frames) = screen.blinking();
    let caret = caret_in(&first, &frames, Edges::of(&input), &what);
    eprintln!("{what}: caret {caret:?}");
    caret_side(caret, &what)
}

/// Item 27: a just-opened empty name field's (the add form's) and
/// composer's caret stand at the right right to left, the address field's
/// at the left; left to right, all at the left. Mutation: the address
/// field aligned by the window's start edge fails it right to left.
#[test]
fn a_just_opened_fields_caret_stands_at_its_edge() {
    for which in [Field::Name, Field::Composer, Field::Address] {
        for size in [PHONE, WIDE] {
            for rtl in [false, true] {
                let want = if matches!(which, Field::Address) {
                    Side::Left
                } else {
                    start(rtl)
                };
                assert_eq!(
                    on_own_thread(move || opened_case(size, rtl, which)),
                    want,
                    "{which:?} {}x{} rtl={rtl}",
                    size.0,
                    size.1
                );
            }
        }
    }
}

/// A `PeerId` pasted (Control+V, the clipboard holding it) into the
/// empty address field: what the field holds, and its text's side.
fn pasted_case(size: (u32, u32), rtl: bool) -> (String, Side) {
    use slint::platform::{Key, WindowEvent};
    let mut screen = Screen::new(size, rtl);
    let what = format!("pasted {}x{} rtl={rtl}", size.0, size.1);
    let input = field(&mut screen, Field::Address);
    screen.click(&input);
    screen.clipboard.replace(Some(P.to_owned()));
    let window = screen.view.window().window();
    let control: slint::SharedString = Key::Control.into();
    window.dispatch_event(WindowEvent::KeyPressed {
        text: control.clone(),
    });
    window.dispatch_event(WindowEvent::KeyPressed { text: "v".into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: "v".into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: control });
    screen.settle();
    let held = input.accessible_value().unwrap_or_default().to_string();
    let ink = screen.drawn();
    // From 2 px above the field's text, as `emptied_case` reads it.
    let b = Edges::of(&input);
    let read = Edges {
        top: b.top - 2.0,
        ..b
    };
    (held, last_line_side(&ink, read, &what))
}

/// The side of a wrapped field's last line: its first line fills the
/// box, and its lines' ink touches, so the side is read from the rows of
/// the last line's letters -- from 10 to 3 px above the lowest ink.
fn last_line_side(ink: &Ink, b: Edges, what: &str) -> Side {
    let (x0, y0) = (b.left.ceil() as usize, b.top.ceil() as usize);
    let (x1, y1) = (b.right.floor() as usize, b.bottom.floor() as usize);
    let fill = ink.at(x0, y0);
    let span = |y: usize| -> Option<(usize, usize)> {
        let inked: Vec<usize> = (x0..x1).filter(|&x| ink.at(x, y) != fill).collect();
        Some((*inked.first()?, *inked.last()?))
    };
    let lowest = (y0..y1)
        .rev()
        .find(|&y| span(y).is_some())
        .unwrap_or_else(|| panic!("{what}: drew nothing in {b:?}"));
    let spans: Vec<(usize, usize)> = (lowest - 10..=lowest - 3).filter_map(span).collect();
    let first = spans.iter().map(|s| s.0).min().expect("letters") as f32;
    let last = spans.iter().map(|s| s.1).max().expect("letters") as f32 + 1.0;
    match (first - b.left <= BEARING, b.right - last <= BEARING) {
        (true, false) => Side::Left,
        (false, true) => Side::Right,
        _ => panic!("{what}: its last line {first}..{last} in {b:?}"),
    }
}

/// Item 27: a `PeerId` pasted into an empty address field stands at the
/// left, in both directions. Its characters' order is not read: a
/// `PeerId` has no right-to-left character to reorder. Mutation: the
/// address field aligned by the window's start edge fails it right to
/// left.
#[test]
fn a_peer_id_pasted_into_an_empty_address_field_stands_at_the_left() {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            let (held, side) = on_own_thread(move || pasted_case(size, rtl));
            let what = format!("{}x{} rtl={rtl}", size.0, size.1);
            assert_eq!(held, P, "{what}: the paste reached the field");
            assert_eq!(side, Side::Left, "{what}");
        }
    }
}

/// A received message replying to one not held, its body `body`: the
/// reply line's side in its box.
fn reply_case(size: (u32, u32), rtl: bool, body: &'static str) -> Side {
    let what = format!("reply over {body:?} {}x{} rtl={rtl}", size.0, size.1);
    let mut screen = Screen::new(size, rtl);
    let mut r = received_text(1, body);
    r.envelope.reply_to = Some("f".repeat(32));
    screen.model.received(r);
    screen.view.select(direct(P));
    screen.settle();
    let reply = Edges::of(&screen.one(text(UiText::ReplyUnavailable), &what));
    let ink = screen.drawn();
    side_of(&ink, reply, &what)
}

fn reply_cases(body: &'static str) {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            assert_eq!(
                on_own_thread(move || reply_case(size, rtl, body)),
                start(rtl),
                "{}x{} rtl={rtl}",
                size.0,
                size.1
            );
        }
    }
}

/// Item 27: a reply line, the app's own words, stands at the start edge
/// of its bubble's text area over a Latin body: at the right right to
/// left. Mutation: the reply line aligned by the body's side
/// (`Bidi.side(row.body-strong, root.rtl)`) fails it right to left.
#[test]
fn a_reply_line_over_a_latin_body_stands_at_the_start_edge() {
    reply_cases(LATIN);
}

/// Item 27: the same over a Hebrew body: at the right right to left, and
/// at the left left to right, whatever the body's script.
#[test]
#[ignore = "needs a font that draws Hebrew: run with --ignored (acceptance 27)"]
fn a_reply_line_over_a_hebrew_body_stands_at_the_start_edge() {
    reply_cases(HEBREW);
}

/// One's own card row, the card carrying `name`: the photo's box and the
/// name's text box.
fn card_photo_case(size: (u32, u32), rtl: bool, name: &'static str) -> (Edges, Edges, Side) {
    let mut screen = Screen::new(size, rtl);
    let what = format!("card photo {name:?} {}x{} rtl={rtl}", size.0, size.1);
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
    let photos: Vec<ElementHandle> = ElementQuery::from_root(screen.view.window())
        .find_all()
        .into_iter()
        .filter(|e| e.type_name().as_deref() == Some("CardRowPhoto"))
        .collect();
    assert_eq!(photos.len(), 1, "{what}: one card row photo");
    let name_box = Edges::of(&screen.by_id("AppWindow::card-name"));
    let ink = screen.drawn();
    (
        Edges::of(&photos[0]),
        name_box,
        side_of(&ink, name_box, &what),
    )
}

/// Item 27: an own card row, sent in a conversation, has its photo at the
/// start edge, at the right of the card's name right to left, and the
/// name at the side of its first strong character. Mutation: the photo
/// drawn first whatever the direction fails it right to left.
fn card_photo_cases(name: &'static str, want: Side) {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            let what = format!("{name:?} {}x{} rtl={rtl}", size.0, size.1);
            let (photo, name_box, side) = on_own_thread(move || card_photo_case(size, rtl, name));
            if rtl {
                assert!(
                    photo.left >= name_box.right,
                    "{what}: the photo {photo:?} at the right of the name {name_box:?}"
                );
            } else {
                assert!(
                    photo.right <= name_box.left,
                    "{what}: the photo {photo:?} at the left of the name {name_box:?}"
                );
            }
            assert_eq!(side, want, "{what}: the name's side");
        }
    }
}

/// See `card_photo_cases`: a Latin name.
#[test]
fn an_own_card_rows_photo_stands_at_the_start_edge_beside_a_latin_name() {
    card_photo_cases("Ada", Side::Left);
}

/// See `card_photo_cases`: a Hebrew name, at the right.
#[test]
#[ignore = "needs a font that draws Hebrew: run with --ignored (acceptance 27)"]
fn an_own_card_rows_photo_stands_at_the_start_edge_beside_a_hebrew_name() {
    card_photo_cases(HEBREW_NAME, Side::Right);
}

// Item 27's Peers part (the look's section 7, "Inside each pane every
// place mirrors"): Chats' no-reach banner, the Peers page, its rows, Show
// my address and the add page's two steps, each read at both widths and
// in both directions against the box of the pane that holds it.

/// `p`'s address as the add page takes it and a row draws its host from.
fn address_of(p: &str) -> String {
    format!("/ip4/192.168.1.20/tcp/4001/p2p/{p}")
}

fn address_row(p: &str, configured: bool) -> PeerAddress {
    PeerAddress {
        address: address_of(p),
        peer: Some(peer(p)),
        origin: if configured {
            AddressOrigin::Configured
        } else {
            AddressOrigin::AddedHere
        },
        dialled: true,
    }
}

/// `b` with its edge at the start edge: its right at `right` right to
/// left, its left at `left` left to right.
fn at_start_edge(b: Edges, rtl: bool, (left, right): (f32, f32), what: &str) {
    if rtl {
        assert!(
            near(b.right, right),
            "{what}: its right edge at the start edge {right}: {b:?}"
        );
    } else {
        assert!(
            near(b.left, left),
            "{what}: its left edge at the start edge {left}: {b:?}"
        );
    }
}

/// `b` with its edge at the end edge: the start edge's mirror.
fn at_end_edge(b: Edges, rtl: bool, (left, right): (f32, f32), what: &str) {
    if rtl {
        assert!(
            near(b.left, left),
            "{what}: its left edge at the end edge {left}: {b:?}"
        );
    } else {
        assert!(
            near(b.right, right),
            "{what}: its right edge at the end edge {right}: {b:?}"
        );
    }
}

/// `later` beside `first`, past it in the reading direction: at its left
/// right to left, at its right left to right.
fn after_in_reading(first: Edges, later: Edges, rtl: bool, what: &str) {
    if rtl {
        assert!(
            later.right <= first.left,
            "{what}: {later:?} at the left of {first:?}"
        );
    } else {
        assert!(
            later.left >= first.right,
            "{what}: {later:?} at the right of {first:?}"
        );
    }
}

impl Screen {
    /// Peers from the app's options, both its lists read in: `trusted`
    /// allowed, `rows` the addresses.
    fn open_peers(&mut self, trusted: &[&str], rows: Vec<PeerAddress>) {
        use interweave_human_client_api::{AddressList, TrustList, TrustRow};
        self.press(text(UiText::AppOptions));
        self.press(text(UiText::PeersTitle));
        self.model.trust_settings_mut().read(Ok(TrustList {
            local_peer: Some(peer(Q)),
            allowed: trusted
                .iter()
                .map(|p| TrustRow::added_here(peer(p)))
                .collect(),
        }));
        self.model
            .addresses_read(Ok(AddressList { addresses: rows }));
        self.settle();
        assert!(self.view.window().get_peers_page(), "Peers");
    }

    /// The Peers body, held inside its pane's padding, and its content
    /// edges.
    fn peers_body(&self, what: &str) -> (Edges, (f32, f32)) {
        let (pane_left, pane_right) = self.pane();
        let flick = Edges::of(&self.by_id("AppWindow::peers-flick"));
        assert!(
            near(flick.left, pane_left + PAGE_PAD) && near(flick.right, pane_right - PAGE_PAD),
            "{what}: the body inside the pane's padding: {flick:?}"
        );
        (flick, (flick.left + COLUMN_PAD, flick.right - COLUMN_PAD))
    }

    /// The one visible element labelled `label` whose box starts in `b`.
    fn one_in(&self, label: &str, b: Edges, what: &str) -> ElementHandle {
        let found: Vec<ElementHandle> = self
            .labelled(label)
            .into_iter()
            .filter(|e| {
                let at = Edges::of(e);
                b.holds(at.left + 1.0, at.top + 1.0)
            })
            .collect();
        assert_eq!(found.len(), 1, "{what}: one {label:?} in {b:?}");
        found.into_iter().next().unwrap()
    }

    /// The Tab walk from where focus stands: each stop's focus id.
    fn tab_ids(&mut self, stops: usize) -> Vec<String> {
        (0..stops)
            .map(|_| {
                self.key(slint::platform::Key::Tab);
                self.view.window().get_focus_id().to_string()
            })
            .collect()
    }

    /// Every app's-words text drawn in `body`: a text read as one, not
    /// one of `machine` (a machine string, or a name a person typed, each
    /// with its own side) and not an address or a list of them.
    fn words_in(&self, body: Edges, machine: &[String]) -> Vec<ElementHandle> {
        ElementQuery::from_root(self.view.window())
            .find_all()
            .into_iter()
            .filter(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Text))
            .filter(|e| e.computed_opacity() > 0.0 && e.size().width > 0.0 && e.size().height > 0.0)
            .filter(|e| {
                let b = Edges::of(e);
                b.top >= body.top
                    && b.bottom <= body.bottom
                    && b.left >= body.left - NEAR
                    && b.right <= body.right + NEAR
            })
            .filter(|e| {
                e.accessible_label().is_some_and(|l| {
                    !l.is_empty() && !machine.contains(&l.to_string()) && !l.starts_with('/')
                })
            })
            .collect()
    }

    /// Each text in `texts` at the start edge, and at least one short of
    /// its far edge, so a text aligned at its start is told apart from one
    /// filling its box.
    fn words_stand_at_start(&self, texts: &[ElementHandle], least: usize, what: &str) {
        assert!(
            texts.len() >= least,
            "{what}: the body's texts found: {}",
            texts.len()
        );
        let ink = self.drawn();
        let rtl = self.rtl();
        let mut short = false;
        for t in texts {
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
}

/// Chats' no-reach banner, both lists read and empty: its words at the
/// card's start edge, its Peers at the card's end edge, the card inside
/// the list's pane. Returns the Tab walk.
fn no_reach_case(size: (u32, u32), rtl: bool) -> Vec<String> {
    use interweave_human_client_api::{AddressList, TrustList};
    let mut screen = Screen::new(size, rtl);
    let what = format!("no-reach {}x{} rtl={rtl}", size.0, size.1);
    let _ = screen.model.trust_settings_mut().opened();
    screen.model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(peer(Q)),
        allowed: Vec::new(),
    }));
    let _ = screen.model.read_addresses();
    screen.model.addresses_read(Ok(AddressList::default()));
    screen.settle();
    let window = screen.view.window();
    assert!(window.get_no_reach_shown(), "{what}: the banner");
    let (message, action) = (
        window.get_no_reach_text().to_string(),
        window.get_peers_title().to_string(),
    );
    let list = Edges::of(&screen.by_id("AppWindow::list-pane"));
    // The card that holds the banner's words: on a phone another notice
    // card stands under it in this model.
    let words = Edges::of(&screen.one(&message, &what));
    let cards: Vec<Edges> = ElementQuery::from_root(screen.view.window())
        .find_all()
        .into_iter()
        .filter(|e| e.type_name().as_deref() == Some("NoticeCard"))
        .filter(|e| e.computed_opacity() > 0.0 && e.size().width > 0.0)
        .map(|e| Edges::of(&e))
        .filter(|c| c.holds(words.left + 1.0, words.top + 1.0))
        .collect();
    assert_eq!(cards.len(), 1, "{what}: one notice card: {cards:?}");
    let card = cards[0];
    assert!(
        card.left >= list.left - NEAR && card.right <= list.right + NEAR,
        "{what}: the card {card:?} in the list's pane {list:?}"
    );
    // The card's padding.
    let edges = (card.left + 12.0, card.right - 12.0);
    let peers = Edges::of(&screen.one_in(&action, card, &what));
    at_start_edge(words, rtl, edges, &format!("{what}: its words"));
    at_end_edge(peers, rtl, edges, &format!("{what}: its Peers"));
    // The no-reach notice stands in Chats' pane, under 600 px at every
    // window width, so its action is always stacked under its words
    // (android-look §6 (notices), acceptance 28 case 1 and 2): read after
    // them in both directions because it is below them, at the end edge.
    assert!(
        peers.top >= words.bottom,
        "{what}: Peers {peers:?} under its words {words:?}"
    );
    let ink = screen.drawn();
    words_at_start(&ink, words, rtl, &format!("{what}: {message:?}"));
    screen.tab_ids(12)
}

/// Item 27's Peers part, the no-reach banner: see the file's header.
#[test]
fn the_no_reach_banner_mirrors_its_places() {
    for size in [PHONE, WIDE] {
        let ltr = on_own_thread(move || no_reach_case(size, false));
        let rtl = on_own_thread(move || no_reach_case(size, true));
        assert_eq!(ltr, rtl, "{size:?}: the same stops in the same order");
        assert!(
            ltr.iter().any(|id| id == "no-reach-peers"),
            "{size:?}: the banner's Peers is a stop: {ltr:?}"
        );
    }
}

/// The Peers page, its list read: Show my address and Add an address at
/// the start edge, every text of the app's at it too; with `rows`, an
/// added row needing trust (P, Ada's) and a configured trusted one (R,
/// held by a contact named "1."), each row at the start edge, its menu at the end edge and Trust
/// between, its short `PeerId` and host from the row's left, its name at
/// its first strong character's side. Returns the Tab walk.
fn peers_list_case(size: (u32, u32), rtl: bool, rows: bool) -> Vec<String> {
    use slint::Model as _;
    let mut screen = Screen::new(size, rtl);
    let what = format!(
        "Peers{} {}x{} rtl={rtl}",
        if rows { " with rows" } else { "" },
        size.0,
        size.1
    );
    if rows {
        // R's contact is named with no strong character, so its name
        // stands at the start edge, the right right to left: Ada's, Latin,
        // stands at the left both ways and would not see a lost `Bidi.of`.
        screen
            .model
            .contacts_listed(vec![contact(), named("c-r", "1.", R)]);
        screen.open_peers(&[R], vec![address_row(P, false), address_row(R, true)]);
    } else {
        screen.open_peers(&[], Vec::new());
    }
    let (body, edges) = screen.peers_body(&what);
    let window = screen.view.window();
    for label in [
        window.get_show_my_address_label().to_string(),
        window.get_add_address_label().to_string(),
    ] {
        at_start_edge(
            Edges::of(&screen.one_in(&label, body, &what)),
            rtl,
            edges,
            &format!("{what}: {label:?}"),
        );
    }
    let drawn = window.get_peer_rows();
    let rows_drawn: Vec<_> = (0..drawn.row_count())
        .map(|i| drawn.row_data(i).expect("a row"))
        .collect();
    assert_eq!(rows_drawn.len(), if rows { 2 } else { 0 }, "{what}: rows");
    // The rows' short `PeerId`s and their names, whose sides are read
    // below.
    let machine: Vec<String> = rows_drawn
        .iter()
        .flat_map(|r| {
            std::iter::once(r.peer.to_string()).chain(r.names.iter().map(|n| n.to_string()))
        })
        .collect();
    let texts = screen.words_in(body, &machine);
    screen.words_stand_at_start(&texts, if rows { 1 } else { 2 }, &what);

    let ink = screen.drawn();
    let by_id = |id: &str| -> Vec<Edges> {
        ElementHandle::find_by_element_id(screen.view.window(), id)
            .filter(|e| e.computed_opacity() > 0.0 && e.size().width > 0.0)
            .map(|e| Edges::of(&e))
            .collect()
    };
    let (row_boxes, peers, hosts, names, states, origins) = (
        by_id("AppWindow::peer-row"),
        by_id("AppWindow::row-peer"),
        by_id("AppWindow::row-host"),
        by_id("AppWindow::row-name"),
        by_id("AppWindow::row-state"),
        by_id("AppWindow::row-origin"),
    );
    for (part, found) in [
        ("rows", &row_boxes),
        ("PeerIds", &peers),
        ("hosts", &hosts),
        ("states", &states),
        ("origins", &origins),
    ] {
        assert_eq!(found.len(), rows_drawn.len(), "{what}: the rows' {part}");
    }
    for (i, row) in rows_drawn.iter().enumerate() {
        let how = format!("{what}: row {i} {:?}", row.peer);
        let row_box = row_boxes[i];
        at_start_edge(row_box, rtl, edges, &format!("{how}, the row"));
        let menu = Edges::of(&screen.one_in(&row.menu_label, body, &how));
        at_end_edge(menu, rtl, edges, &format!("{how}, its menu"));
        if row.needs_trust {
            let trust: Vec<Edges> = screen
                .labelled(text(UiText::TrustThisPeer))
                .iter()
                .filter(|e| e.accessible_description().as_deref() == Some(row.peer.as_str()))
                .map(Edges::of)
                .collect();
            assert_eq!(trust.len(), 1, "{how}: its Trust");
            after_in_reading(
                row_box,
                trust[0],
                rtl,
                &format!("{how}, Trust after the row"),
            );
            after_in_reading(trust[0], menu, rtl, &format!("{how}, the menu after Trust"));
        } else {
            after_in_reading(
                row_box,
                menu,
                rtl,
                &format!("{how}, the menu after the row"),
            );
        }
        // Machine strings from the row's left in both directions.
        machine_at_left(&ink, peers[i], row_box.left, &format!("{how}, its PeerId"));
        machine_at_left(&ink, hosts[i], row_box.left, &format!("{how}, its host"));
        // The app's words at the start edge.
        for (kind, b) in [("state", states[i]), ("origin", origins[i])] {
            words_at_start(&ink, b, rtl, &format!("{how}, its {kind}"));
        }
    }
    if rows {
        // P's one name, Ada, Latin: at the left in both directions; R's,
        // "1.", no strong character: at the start edge.
        assert_eq!(names.len(), 2, "{what}: each row names its contact");
        assert_eq!(
            side_of(&ink, names[0], &format!("{what}: Ada")),
            Side::Left,
            "{what}: a Latin name at the left"
        );
        assert_eq!(
            side_of(&ink, names[1], &format!("{what}: \"1.\"")),
            if rtl { Side::Right } else { Side::Left },
            "{what}: a name with no strong character at the start edge"
        );
    }
    let walk = screen.tab_ids(40);
    if rows {
        // A configured row's menu says why it cannot be removed, at the
        // start edge.
        let configured = &rows_drawn[1];
        screen.press(&configured.menu_label);
        let (body, _) = screen.peers_body(&what);
        let why = screen.view.window().get_not_removable_label().to_string();
        let ink = screen.drawn();
        words_at_start(
            &ink,
            Edges::of(&screen.one_in(&why, body, &what)),
            rtl,
            &format!("{what}: {why:?}"),
        );
    }
    walk
}

/// Item 27's Peers part, the Peers page and its rows: see the file's
/// header. Tab walks the same stops in both directions, a row before its
/// Trust and its Trust before its menu.
#[test]
fn the_peers_page_and_its_rows_mirror_their_places() {
    for size in [PHONE, WIDE] {
        for rows in [false, true] {
            let ltr = on_own_thread(move || peers_list_case(size, false, rows));
            let rtl = on_own_thread(move || peers_list_case(size, true, rows));
            assert_eq!(ltr, rtl, "{size:?} rows={rows}: the same stops");
            if rows {
                let at = |prefix: &str| {
                    ltr.iter()
                        .position(|id| id.starts_with(prefix))
                        .unwrap_or_else(|| panic!("{size:?}: {prefix} reached: {ltr:?}"))
                };
                assert!(
                    at("row:") < at("row-trust:") && at("row-trust:") < at("row-menu:"),
                    "{size:?}: the row, its Trust, then its menu: {ltr:?}"
                );
            }
        }
    }
}

/// Show my address, its lines read (or, `none`, no address read): the
/// lines and the `PeerId` from the body's left, the copy buttons at the
/// start edge, every text of the app's at it.
fn show_case(size: (u32, u32), rtl: bool, none: bool) {
    use interweave_human_client_api::ShowAddresses;
    let mut screen = Screen::new(size, rtl);
    let what = format!(
        "Show{} {}x{} rtl={rtl}",
        if none { " none" } else { "" },
        size.0,
        size.1
    );
    screen.open_peers(&[], Vec::new());
    screen.press(text(UiText::ShowMyAddress));
    let lines = vec![format!("/ip4/203.0.113.9/tcp/4001/p2p/{Q}"), address_of(Q)];
    screen.model.own_addresses_read(Ok(ShowAddresses {
        peer: peer(Q),
        addresses: if none { Vec::new() } else { lines.clone() },
        truncated: false,
    }));
    screen.settle();
    assert!(screen.view.window().get_peers_show_open(), "{what}: Show");
    let (body, edges) = screen.peers_body(&what);
    let machine = vec![Q.to_owned()];
    let texts = screen.words_in(body, &machine);
    screen.words_stand_at_start(&texts, if none { 3 } else { 1 }, &what);
    if none {
        return;
    }
    let window = screen.view.window();
    for label in [
        window.get_copy_addresses_label().to_string(),
        window.get_copy_peer_id_label().to_string(),
    ] {
        at_start_edge(
            Edges::of(&screen.one_in(&label, body, &what)),
            rtl,
            edges,
            &format!("{what}: {label:?}"),
        );
    }
    let ink = screen.drawn();
    let shown = window.get_show_lines().to_string();
    assert_eq!(shown, lines.join("\n"), "{what}: the lines");
    let lines_box: Vec<Edges> = ElementQuery::from_root(screen.view.window())
        .find_all()
        .into_iter()
        .filter(|e| e.type_name().as_deref() == Some("TextInput"))
        .filter(|e| e.computed_opacity() > 0.0 && e.size().width > 0.0)
        .map(|e| Edges::of(&e))
        .filter(|b| body.holds(b.left + 1.0, b.top + 1.0))
        .collect();
    assert_eq!(lines_box.len(), 1, "{what}: the lines' field");
    assert!(
        machine_at_left(&ink, lines_box[0], edges.0, &format!("{what}: the lines")) >= 2,
        "{what}: each line read"
    );
    machine_at_left(
        &ink,
        Edges::of(&screen.one_in(Q, body, &what)),
        edges.0,
        &format!("{what}: the PeerId"),
    );
}

/// Item 27's Peers part, Show my address: see the file's header.
#[test]
fn show_my_address_stands_its_words_at_the_start_and_its_lines_at_the_left() {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            for none in [false, true] {
                on_own_thread(move || show_case(size, rtl, none));
            }
        }
    }
}

/// The add page's step one, the scan controls `scans` offered: the
/// field's label, its helper and every text of the app's at the start
/// edge, the first scan control and Add at the start edge, each scan
/// control after the one before it in reading order, beside it on one
/// row or under it at the start edge stacked; Add pressed, its progress
/// after it. Returns the Tab walk and whether the controls stacked.
fn add_case(size: (u32, u32), rtl: bool, scans: (bool, bool, bool)) -> (Vec<String>, bool) {
    let mut screen = Screen::new(size, rtl);
    let what = format!("add {scans:?} {}x{} rtl={rtl}", size.0, size.1);
    screen.view.offer_scans(scans.0, scans.1, scans.2);
    screen.open_add_address();
    let (body, edges) = screen.peers_body(&what);
    let window = screen.view.window();
    let offered: Vec<String> = [
        (scans.0, window.get_scan_code_label()),
        (scans.1, window.get_open_image_label()),
        (scans.2, window.get_paste_image_label()),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, label)| label.to_string())
    .collect();
    let boxes: Vec<Edges> = offered
        .iter()
        .map(|label| Edges::of(&screen.one_in(label, body, &what)))
        .collect();
    // The form the measured one row takes in this column, whatever the
    // font: one row, mirrored, or one control per row, each at the start
    // edge (tests/peers.rs `the_scan_controls_*` hold the switch).
    let stacked = window.get_scan_row_least() > edges.1 - edges.0;
    at_start_edge(boxes[0], rtl, edges, &format!("{what}: {:?}", offered[0]));
    for (i, pair) in boxes.windows(2).enumerate() {
        let said = format!("{what}: {:?} after {:?}", offered[i + 1], offered[i]);
        if stacked {
            at_start_edge(pair[1], rtl, edges, &said);
            assert!(pair[1].top >= pair[0].bottom, "{said}: on the next row");
        } else {
            after_in_reading(pair[0], pair[1], rtl, &said);
        }
    }
    let add_label = window.get_add_action_label().to_string();
    at_start_edge(
        Edges::of(&screen.one_in(&add_label, body, &what)),
        rtl,
        edges,
        &format!("{what}: Add"),
    );
    let mut texts = screen.words_in(body, &[]);
    texts.push(screen.by_id("AppWindow::address-label"));
    screen.words_stand_at_start(&texts, 2, &what);
    let walk = screen.tab_ids(12);

    // Add pressed with an address: it waits, its progress mark beside it.
    screen
        .view
        .window()
        .invoke_address_edited(address_of(T).into());
    screen.settle();
    screen.press(&add_label);
    assert!(screen.view.window().get_add_waiting(), "{what}: Add waits");
    let waiting = screen.view.window().get_add_waiting_label().to_string();
    let add = Edges::of(&screen.one_in(&waiting, body, &what));
    at_start_edge(add, rtl, edges, &format!("{what}: Add waiting"));
    let mark = Edges::of(&screen.by_id("AppWindow::add-wait-mark"));
    after_in_reading(add, mark, rtl, &format!("{what}: the progress after Add"));
    (walk, stacked)
}

/// Item 27's Peers part, the add page's step one: see the file's header.
/// Tab walks the same stops in both directions, the scan controls in
/// reading order.
#[test]
fn the_add_pages_first_step_mirrors_its_places() {
    for size in [PHONE, WIDE] {
        for scans in [
            (true, true, true),
            (false, true, true),
            (true, false, false),
        ] {
            let (ltr, stacked) = on_own_thread(move || add_case(size, false, scans));
            let (rtl, rtl_stacked) = on_own_thread(move || add_case(size, true, scans));
            assert_eq!(
                stacked, rtl_stacked,
                "{size:?} {scans:?}: one form both ways"
            );
            // The wide window's pane holds every set on one row in any
            // font, so the mirrored row is read there whatever the phone's
            // width gives.
            assert!(
                size != WIDE || !stacked,
                "{size:?} {scans:?}: one row on the wide window"
            );
            assert_eq!(ltr, rtl, "{size:?} {scans:?}: the same stops");
            let order: Vec<&str> = ltr
                .iter()
                .map(String::as_str)
                .filter(|id| ["scan-code", "open-image", "paste-image"].contains(id))
                .collect();
            let want: Vec<&str> = [
                (scans.0, "scan-code"),
                (scans.1, "open-image"),
                (scans.2, "paste-image"),
            ]
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, id)| id)
            .collect();
            assert!(
                order.starts_with(&want),
                "{size:?} {scans:?}: the scan controls in reading order: {ltr:?}"
            );
        }
    }
}

/// The add page's step two, T's address added: Trust at the start edge
/// and Not now after it, Copy `PeerId` and every text of the app's at the
/// start edge, the full `PeerId` from the body's left. Returns the Tab
/// walk.
fn trust_step_case(size: (u32, u32), rtl: bool) -> Vec<String> {
    use interweave_human_client_api::{AddressAnswer, AddressList, AddressOutcome};
    let mut screen = Screen::new(size, rtl);
    let what = format!("trust step {}x{} rtl={rtl}", size.0, size.1);
    screen.open_add_address();
    let line = address_of(T);
    screen
        .view
        .window()
        .invoke_address_edited(line.clone().into());
    screen.settle();
    let add = screen.view.window().get_add_action_label().to_string();
    screen.press(&add);
    screen.model.addresses_added(
        std::slice::from_ref(&line),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(peer(T)),
            },
            list: Ok(AddressList {
                addresses: vec![address_row(T, false)],
            }),
        }),
    );
    screen.settle();
    let window = screen.view.window();
    assert!(!window.get_add_step_one(), "{what}: step one done");
    assert_ne!(window.get_add_result().as_str(), "", "{what}: its line");
    let (body, edges) = screen.peers_body(&what);
    let trust = Edges::of(&screen.one_in(&window.get_trust_this_label(), body, &what));
    let later = Edges::of(&screen.one_in(&window.get_not_now_label(), body, &what));
    at_start_edge(trust, rtl, edges, &format!("{what}: Trust"));
    after_in_reading(trust, later, rtl, &format!("{what}: Not now after Trust"));
    at_start_edge(
        Edges::of(&screen.one_in(&window.get_copy_peer_id_label(), body, &what)),
        rtl,
        edges,
        &format!("{what}: Copy PeerId"),
    );
    let machine = vec![T.to_owned()];
    let texts = screen.words_in(body, &machine);
    screen.words_stand_at_start(&texts, 4, &what);
    let ink = screen.drawn();
    machine_at_left(
        &ink,
        Edges::of(&screen.one_in(T, body, &what)),
        edges.0,
        &format!("{what}: the PeerId"),
    );
    screen.tab_ids(12)
}

/// Item 27's Peers part, the add page's step two: see the file's header.
/// Tab walks the same stops in both directions, Trust before Not now.
#[test]
fn the_add_pages_trust_step_mirrors_its_places() {
    for size in [PHONE, WIDE] {
        let ltr = on_own_thread(move || trust_step_case(size, false));
        let rtl = on_own_thread(move || trust_step_case(size, true));
        assert_eq!(ltr, rtl, "{size:?}: the same stops");
        let at = |prefix: &str| {
            ltr.iter()
                .position(|id| id.starts_with(prefix))
                .unwrap_or_else(|| panic!("{size:?}: {prefix} reached: {ltr:?}"))
        };
        assert!(
            at("block-trust:") < at("block-later:"),
            "{size:?}: Trust, then Not now: {ltr:?}"
        );
    }
}

/// One `MarkedLine` drawn on a Contacts row or a contact page's bar, in
/// the window's own coordinates: the line, its name, its mark and the one
/// space between the two.
struct MarkedParts {
    line: Edges,
    name: Edges,
    mark: Edges,
    gap: Edges,
}

impl Screen {
    /// The topmost `MarkedLine` drawn, its parts. Whichever side the mark
    /// stands at, it is `left-text` or `right-text`, and its space the
    /// `left-gap` or `right-gap` beside it: exactly one of each is drawn.
    fn marked_parts(&self, what: &str) -> MarkedParts {
        let drawn = |e: &ElementHandle| e.size().width > 0.0 && e.size().height > 0.0;
        let mut lines: Vec<ElementHandle> =
            ElementHandle::find_by_element_type_name(self.view.window(), "MarkedLine")
                .filter(drawn)
                .collect();
        assert!(!lines.is_empty(), "{what}: a MarkedLine drawn");
        lines.sort_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y));
        let line = Edges::of(&lines[0]);
        let inside = |id: &str| -> Vec<Edges> {
            ElementHandle::find_by_element_id(self.view.window(), id)
                .filter(drawn)
                .map(|e| Edges::of(&e))
                .filter(|e| {
                    e.top >= line.top - 0.5
                        && e.top <= line.bottom
                        && e.left >= line.left - 0.5
                        && e.right <= line.right + 0.5
                })
                .collect()
        };
        let one = |ids: [&str; 2], which: &str| -> Edges {
            let found: Vec<Edges> = ids.iter().flat_map(|id| inside(id)).collect();
            assert_eq!(found.len(), 1, "{what}: one {which} in the line: {found:?}");
            found[0]
        };
        let names = inside("MarkedLine::name-text");
        assert_eq!(names.len(), 1, "{what}: one name in the line");
        MarkedParts {
            line,
            name: names[0],
            mark: one(["MarkedLine::left-text", "MarkedLine::right-text"], "mark"),
            gap: one(["MarkedLine::left-gap", "MarkedLine::right-gap"], "space"),
        }
    }

    /// The Contacts list opened, the contacts `listed`.
    fn open_contacts(&mut self, listed: Vec<ContactView>) {
        self.model.contacts_listed(listed);
        self.press(text(UiText::AppOptions));
        self.press(text(UiText::ContactsTitle));
        assert_eq!(self.view.window().get_cards_page(), CardsPage::Contacts);
    }
}

/// Where a name with its mark stands, by the name's direction `name_rtl`:
/// a left-to-right name is the line's left, the space and the mark after
/// it; a right-to-left name its right, the space and the mark at its left.
/// The space is one space's width, between the two, and never at the
/// line's edge.
fn assert_marked(p: &MarkedParts, name_rtl: bool, what: &str) {
    let space = p.gap.right - p.gap.left;
    assert!(
        (2.0..=10.0).contains(&space),
        "{what}: one space between name and mark, {space} wide"
    );
    if name_rtl {
        assert!(
            near(p.name.right, p.line.right),
            "{what}: the name flush at the line's right: {:?} in {:?}",
            p.name,
            p.line
        );
        assert!(
            near(p.gap.right, p.name.left) && near(p.mark.right, p.gap.left),
            "{what}: the space between the mark and the name, the mark at its left: \
             mark {:?} gap {:?} name {:?}",
            p.mark,
            p.gap,
            p.name
        );
    } else {
        assert!(
            near(p.name.left, p.line.left),
            "{what}: the name flush at the line's left: {:?} in {:?}",
            p.name,
            p.line
        );
        assert!(
            near(p.gap.left, p.name.right) && near(p.mark.left, p.gap.right),
            "{what}: the space between the name and the mark, the mark at its right: \
             name {:?} gap {:?} mark {:?}",
            p.name,
            p.gap,
            p.mark
        );
    }
}

/// `name`'s contact `c1` and a same-named `c2`, so that each title carries
/// its mark.
fn twins(name: &str) -> Vec<ContactView> {
    vec![named("c1", name, M), named("c2", name, S)]
}

/// Look 7, acceptance 27: a contact's mark stands by its NAME's
/// direction as a Chats row's does, in both window directions, and the
/// space is between the two parts. Latin: "Ada (...)" from the left;
/// Hebrew: the mark at the name's left, the name flush right; a name
/// with no strong character: the window's start. Mutation: `MarkedLine`'s
/// `name-rtl` replaced by `root.rtl` fails the Latin name right to left
/// and the Hebrew name left to right; the space left in the mark's text
/// (not split off) fails the right-to-left cases where it lands at the
/// line's edge.
fn contacts_row_case(size: (u32, u32), rtl: bool, name: &'static str, name_rtl: bool) {
    let what = format!("Contacts row {name:?} {}x{} rtl={rtl}", size.0, size.1);
    let mut screen = Screen::new(size, rtl);
    screen.open_contacts(twins(name));
    assert_marked(&screen.marked_parts(&what), name_rtl, &what);
}

fn contact_page_case(size: (u32, u32), rtl: bool, name: &'static str, name_rtl: bool) {
    let what = format!("Contact page bar {name:?} {}x{} rtl={rtl}", size.0, size.1);
    let mut screen = Screen::new(size, rtl);
    let listed = twins(name);
    screen.open_contacts(listed.clone());
    // Titled once the twins are listed: the mark is the title's.
    let label = interweave_human_ui_model::cluster::spoken(
        &screen.model.contact_row_title(&listed[0]).text(),
        text(UiText::ReplacedCharacter),
    )
    .into_owned();
    screen.press(&label);
    assert_eq!(screen.view.window().get_cards_page(), CardsPage::Contact);
    assert_marked(&screen.marked_parts(&what), name_rtl, &what);
}

fn marked_cases(case: fn((u32, u32), bool, &'static str, bool)) {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            on_own_thread(move || case(size, rtl, "Ada", false));
            on_own_thread(move || case(size, rtl, HEBREW_NAME, true));
            // No strong character: the window's start edge.
            on_own_thread(move || case(size, rtl, "2026", rtl));
        }
    }
}

/// Look 7 / acceptance 27: see [`contacts_row_case`].
#[test]
fn a_contacts_rows_mark_follows_its_names_direction_with_one_space() {
    marked_cases(contacts_row_case);
}

/// Look 7 / acceptance 27: a contact page's top bar, as the row's.
#[test]
fn a_contact_pages_bar_mark_follows_its_names_direction_with_one_space() {
    marked_cases(contact_page_case);
}

/// The avatar of a Contacts row stands at the start edge: the left, or
/// the right of a right-to-left window, 16 px in, the name beside it.
/// Mutation: `OpenRow`'s avatar drawn first in both directions fails it
/// right to left.
#[test]
fn a_contacts_rows_avatar_stands_at_the_start_edge() {
    for size in [PHONE, WIDE] {
        for rtl in [false, true] {
            on_own_thread(move || {
                let what = format!("Contacts row avatar {}x{} rtl={rtl}", size.0, size.1);
                let mut screen = Screen::new(size, rtl);
                screen.open_contacts(twins("Ada"));
                let mut rows: Vec<ElementHandle> =
                    ElementHandle::find_by_element_type_name(screen.view.window(), "OpenRow")
                        .filter(|e| e.size().width > 0.0)
                        .collect();
                rows.sort_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y));
                assert!(rows.len() >= 2, "{what}: both rows drawn");
                let row = Edges::of(&rows[0]);
                let avatars: Vec<Edges> =
                    ElementHandle::find_by_element_type_name(screen.view.window(), "PhotoCircle")
                        .map(|e| Edges::of(&e))
                        .filter(|e| e.top >= row.top - 0.5 && e.bottom <= row.bottom + 0.5)
                        .collect();
                assert_eq!(avatars.len(), 1, "{what}: one avatar in the row");
                let avatar = avatars[0];
                let parts = screen.marked_parts(&what);
                if rtl {
                    assert!(
                        near(avatar.right, row.right - 16.0),
                        "{what}: at the right, 16 in: {avatar:?} in {row:?}"
                    );
                    assert!(
                        parts.line.right <= avatar.left,
                        "{what}: the name beside it"
                    );
                } else {
                    assert!(
                        near(avatar.left, row.left + 16.0),
                        "{what}: at the left, 16 in: {avatar:?} in {row:?}"
                    );
                    assert!(
                        parts.line.left >= avatar.right,
                        "{what}: the name beside it"
                    );
                }
            });
        }
    }
}
