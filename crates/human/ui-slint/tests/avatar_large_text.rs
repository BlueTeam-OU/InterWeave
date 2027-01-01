// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! An avatar at large text (design/2026-10-16-android-look.md section 5.1,
//! section 11 item 26), drawn by the desktop's software renderer at a
//! phone's 360 px: at 100 %, 200 % and 300 % of the default font size,
//! left to right and right to left, the Chats row's 40 px circle, the
//! conversation bar's 36 px one and the contact page's 96 px one keep
//! their size, and every pixel of their letters' ink lies inside the
//! circle; in the bar the circle stands 8 px from the name's box. Each
//! with "WW" (the widest Latin pair) and "#", each made by the model as
//! the person reaches them: a `PeerId` ending "WW", a channel, a
//! contact's name. Two full-width characters exist only as a contact's
//! initials, so that case names a contact "山田 太郎" and reads its
//! initials where the model gives them: on its page, and on the row and
//! bar of a conversation with its peer. It is ignored by default, so a
//! host without the fonts (CI's) reports it ignored, never passed; run
//! with `--ignored` on a host whose fonts draw the characters. The contact
//! page's circle clips its letters, so there the ink must stay clear of
//! the edge, where an overflowing glyph would show cut. Each test runs on
//! its own thread and so holds its own platform.
//!
//! What this cannot prove: the phone's renderer (Skia) and Android's
//! fonts, whose run on the Pixel 9a item 26 still owes; a dark scheme
//! other than the one the window starts in (the ink is told from the fill
//! by colour, and both schemes' pairs are held 4.5:1 apart by look.rs).

#![cfg(feature = "desktop")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
// Logical pixels of a positive layout, at scale 1, as buffer indices.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, ElementQuery};
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{Origin, Received};
use interweave_human_core::RowId;
use interweave_human_ui_model::{
    ContactView, ConversationKey, RouteView, RuntimeHost, UiModel, UiText, isolated, placeholder_en,
};
use interweave_human_ui_slint::{Palette, View};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, TransportIdentity};
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::platform::{Platform, WindowAdapter};
use slint::{Color, ComponentHandle as _, Model as _, PhysicalSize, PlatformError};

const WIDTH: u32 = 360;
const HEIGHT: u32 = 800;
/// A canonical Ed25519 `PeerId` whose last two characters, the avatar's
/// letters, are "WW": the tail of a base58 number changes only the key's
/// last bytes, which `TransportIdentity::parse` leaves free.
const WW_PEER: &str = "12D3KooWA284B2yjxoAAqAFwwVj6eRQ8DogF3t8wdpMzZ8Hh8wWW";
/// 100 %, 200 % and 300 % of the 14 px default.
const FONTS: [f32; 3] = [14.0, 28.0, 42.0];
/// How far past the circle's edge an ink pixel's centre may lie: the
/// glyph's antialiased edge.
const ANTIALIAS: f32 = 1.0;
/// How far inside its circle the ink of a CLIPPED avatar (the contact
/// page's, in `PhotoCircle`'s round clip) must stay: the clip hides ink
/// past the edge, so a glyph that overflows shows as ink cut off at the
/// edge, and only ink clear of it shows the letters whole.
const CLEAR: f32 = 1.0;
/// How far around the circle ink is looked for: less than the bar's 8 px
/// gap, so the name's own text, drawn in a colour near the letters' in
/// either scheme, is never read as the avatar's.
const MARGIN: i32 = 6;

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

/// `f` on a thread of its own: a platform is set once per thread, and a
/// case that wants a fresh window wants a fresh platform. A panic is
/// carried out as it was raised, its message kept.
fn on_own_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(f)
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

struct Screen {
    window: Rc<MinimalSoftwareWindow>,
    now: Rc<Cell<Duration>>,
    view: View,
    model: UiModel,
}

impl Screen {
    fn new() -> Self {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        let now = Rc::new(Cell::new(Duration::ZERO));
        slint::platform::set_platform(Box::new(Frames {
            window: Rc::clone(&window),
            now: Rc::clone(&now),
        }))
        .expect("the platform");
        window.set_size(PhysicalSize::new(WIDTH, HEIGHT));
        let view = View::new(RuntimeHost::Daemon).expect("a window");
        view.window().show().expect("shown");
        let mut screen = Self {
            window,
            now,
            view,
            model: UiModel::new(),
        };
        // A 360 px window is a phone's and draws at its 14 px (100 %), not
        // the toolkit's 12 px, before any case asks a size of its own.
        screen.font(FONTS[0]);
        screen
    }

    /// The root's loop, then time enough for every animation and one-shot
    /// timer to run out.
    fn settle(&mut self) {
        for _ in 0..8 {
            for event in self.view.take_window_events() {
                self.model.window_event(event);
            }
            let _ = self.view.take_events(&self.model);
            self.view.render(&self.model);
            self.now.set(self.now.get() + Duration::from_millis(200));
            slint::platform::update_timers_and_animations();
        }
    }

    fn font(&mut self, px: f32) {
        i_slint_core::window::WindowInner::from_pub(self.view.window().window())
            .context()
            .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(px)));
        self.settle();
    }

    fn rtl(&mut self, rtl: bool) {
        self.view.window().set_rtl(rtl);
        self.settle();
    }

    /// The window drawn from nothing.
    fn drawn(&self) -> Vec<PremultipliedRgbaColor> {
        let mut buffer = vec![PremultipliedRgbaColor::default(); (WIDTH * HEIGHT) as usize];
        self.window.window().request_redraw();
        self.window.draw_if_needed(|renderer| {
            renderer.render(&mut buffer, WIDTH as usize);
        });
        buffer
    }

    fn press(&mut self, label: &str) {
        let found: Vec<_> = ElementHandle::find_by_accessible_label(self.view.window(), label)
            .filter(|e| {
                !e.id()
                    .is_some_and(|id| id.ends_with("announce-a") || id.ends_with("announce-b"))
            })
            .collect();
        assert!(!found.is_empty(), "a control labelled {label:?}");
        // The last: a menu's item is drawn after a page's title of the
        // same words.
        found
            .last()
            .expect("one")
            .invoke_accessible_default_action();
        self.settle();
    }

    fn open_contact(&mut self, name: &str) {
        self.press(placeholder_en::text(UiText::AppOptions));
        self.press(placeholder_en::text(UiText::ContactsTitle));
        let title = interweave_human_ui_model::cluster::spoken(
            &isolated(name),
            placeholder_en::text(UiText::ReplacedCharacter),
        )
        .into_owned();
        self.press(&title);
        assert_eq!(
            self.view.window().get_cards_page(),
            interweave_human_ui_slint::CardsPage::Contact,
            "the premise: {name:?}'s page is open"
        );
    }
}

/// An element's box: left, top, width, height.
#[derive(Debug, Clone, Copy)]
struct Place {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Place {
    fn of(e: &ElementHandle) -> Self {
        let (at, size) = (e.absolute_position(), e.size());
        Self {
            x: at.x,
            y: at.y,
            w: size.width,
            h: size.height,
        }
    }
}

/// Every avatar drawn now: its circle's box.
fn avatars(view: &View) -> Vec<Place> {
    ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .filter(|e| e.type_name().as_deref() == Some("Avatar") && e.computed_opacity() > 0.0)
        .map(|e| Place::of(&e))
        .filter(|p| p.w > 0.0 && p.h > 0.0)
        .filter(|p| p.x + p.w > 0.0 && p.x < WIDTH as f32)
        .collect()
}

/// The one avatar of `size` drawn, as the place's own: a circle that took
/// another size is not found, and that fails here.
fn the_avatar(view: &View, size: f32, what: &str) -> Place {
    let all = avatars(view);
    let found: Vec<_> = all
        .iter()
        .filter(|p| (p.w - size).abs() < 0.01 && (p.h - size).abs() < 0.01)
        .copied()
        .collect();
    assert_eq!(
        found.len(),
        1,
        "{what}: one {size} px avatar, its circle's size kept; every avatar drawn: {all:?}"
    );
    found[0]
}

/// The letters' ink around `circle`: its bounding box relative to the
/// circle's box, its pixel count, and how far its farthest pixel centre
/// lies past the circle's edge (negative inside).
#[derive(Debug)]
struct Ink {
    pixels: usize,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    past_edge: f32,
    farthest: (i32, i32),
}

fn distance(pixel: PremultipliedRgbaColor, colour: Color) -> f32 {
    let d = |a: u8, b: u8| f32::from(a) - f32::from(b);
    let (r, g, b) = (
        d(pixel.red, colour.red()),
        d(pixel.green, colour.green()),
        d(pixel.blue, colour.blue()),
    );
    (r * r + g * g + b * b).sqrt()
}

/// A pixel is ink when it is nearer the letters' colour than the fill's,
/// and within half the way from the fill to it: at least half covered
/// over the fill, and over what lies outside the circle a pixel of the
/// same coverage, which is what an overflow draws.
fn ink(buffer: &[PremultipliedRgbaColor], circle: Place, fill: Color, letters: Color) -> Ink {
    let reach = distance(
        PremultipliedRgbaColor {
            red: fill.red(),
            green: fill.green(),
            blue: fill.blue(),
            alpha: 255,
        },
        letters,
    );
    let (cx, cy, r) = (
        circle.x + circle.w / 2.0,
        circle.y + circle.h / 2.0,
        circle.w / 2.0,
    );
    let (x0, y0) = (
        (circle.x.floor() as i32 - MARGIN).max(0),
        (circle.y.floor() as i32 - MARGIN).max(0),
    );
    let (x1, y1) = (
        ((circle.x + circle.w).ceil() as i32 + MARGIN).min(i32::try_from(WIDTH).expect("a width")),
        ((circle.y + circle.h).ceil() as i32 + MARGIN)
            .min(i32::try_from(HEIGHT).expect("a height")),
    );
    let mut found = Ink {
        pixels: 0,
        left: f32::MAX,
        top: f32::MAX,
        right: f32::MIN,
        bottom: f32::MIN,
        past_edge: f32::MIN,
        farthest: (0, 0),
    };
    for y in y0..y1 {
        for x in x0..x1 {
            let p = &buffer[y as usize * WIDTH as usize + x as usize];
            let to_ink = distance(*p, letters);
            let to_fill = distance(*p, fill);
            if to_ink >= to_fill || to_ink > reach / 2.0 {
                continue;
            }
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            found.pixels += 1;
            found.left = found.left.min(px - 0.5 - circle.x);
            found.top = found.top.min(py - 0.5 - circle.y);
            found.right = found.right.max(px + 0.5 - circle.x);
            found.bottom = found.bottom.max(py + 0.5 - circle.y);
            let past = (px - cx).hypot(py - cy) - r;
            if past > found.past_edge {
                found.past_edge = past;
                found.farthest = (x, y);
            }
        }
    }
    found
}

fn colours(view: &View, hue: i32) -> (Color, Color) {
    let p = view.window().global::<Palette<'_>>();
    match hue {
        1 => (p.get_avatar_amber(), p.get_on_avatar_amber()),
        2 => (p.get_avatar_navy(), p.get_on_avatar_navy()),
        _ => (p.get_avatar_teal(), p.get_on_avatar_teal()),
    }
}

/// The avatar of `size` drawn now keeps its size and holds its letters'
/// ink inside its circle; the ink is returned for the report.
fn assert_ink_inside(screen: &Screen, size: f32, hue: i32, clipped: bool, what: &str) -> Ink {
    let circle = the_avatar(&screen.view, size, what);
    let (fill, letters) = colours(&screen.view, hue);
    let found = ink(&screen.drawn(), circle, fill, letters);
    eprintln!(
        "{what}: {size} px circle at ({}, {}), ink {} px, x {:.0}..{:.0} y {:.0}..{:.0} \
         ({:.0} x {:.0}), farthest {:.2} px past the edge",
        circle.x,
        circle.y,
        found.pixels,
        found.left,
        found.right,
        found.top,
        found.bottom,
        found.right - found.left,
        found.bottom - found.top,
        found.past_edge
    );
    assert!(found.pixels > 0, "{what}: the letters drew ink");
    let bound = if clipped { -CLEAR } else { ANTIALIAS };
    assert!(
        found.past_edge <= bound,
        "{what}: ink at {:?} lies {:.2} px past the {size} px circle's edge, more than \
         {bound} (clipped: {clipped}): {found:?}",
        found.farthest,
        found.past_edge
    );
    found
}

fn received_from(peer: &TransportIdentity) -> Received {
    Received {
        row: RowId::from_stored(1),
        origin: Origin::Direct {
            peer: peer.clone(),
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

/// The two conversations whose avatars the list and the bar show: a
/// direct one whose `PeerId` ends "WW", and a channel's "#".
fn conversations() -> [(ConversationKey, &'static str); 2] {
    let peer = TransportIdentity::parse(WW_PEER).expect("a canonical PeerId");
    [
        (
            ConversationKey::Direct {
                peer,
                endpoint: Some(endpoint_id("human")),
            },
            "WW",
        ),
        (
            ConversationKey::Channel(ChannelId::parse("x").expect("a channel id")),
            "#",
        ),
    ]
}

fn held(screen: &mut Screen, key: &ConversationKey) {
    match key {
        ConversationKey::Direct { peer, .. } => screen.model.received(received_from(peer)),
        ConversationKey::Channel(id) => screen
            .model
            .channels_listed(vec![(id.clone(), 1)], Vec::new()),
    }
    screen.settle();
}

/// Item 26 on the Chats list: the row's 40 px circle and its letters.
#[test]
fn the_chats_rows_avatar_keeps_its_size_and_its_letters_inside() {
    for (key, letters) in conversations() {
        on_own_thread(move || {
            let mut screen = Screen::new();
            held(&mut screen, &key);
            let rows = screen.view.window().get_conversations();
            assert_eq!(rows.row_count(), 1, "one row");
            let row = rows.row_data(0).expect("a row");
            assert_eq!(row.avatar_letters, letters, "the model's letters");
            for rtl in [false, true] {
                screen.rtl(rtl);
                for px in FONTS {
                    screen.font(px);
                    let what = format!("list {letters:?} rtl {rtl} font {px}");
                    assert_ink_inside(&screen, 40.0, row.avatar_hue, false, &what);
                }
            }
        });
    }
}

/// Item 26 in a conversation's bar: the 36 px circle, its letters, and
/// the 8 px between the circle and the name's box, on the name's side in
/// each direction.
#[test]
fn the_bars_avatar_keeps_its_size_its_letters_inside_and_8_px_to_the_name() {
    for (key, letters) in conversations() {
        on_own_thread(move || {
            let mut screen = Screen::new();
            held(&mut screen, &key);
            screen.view.select(key.clone());
            screen.settle();
            assert_eq!(
                screen.view.window().get_header_avatar_letters(),
                letters,
                "the model's letters"
            );
            let hue = screen.view.window().get_header_avatar_hue();
            let title = screen.view.window().get_header_title().to_string();
            for rtl in [false, true] {
                screen.rtl(rtl);
                for px in FONTS {
                    screen.font(px);
                    let what = format!("bar {letters:?} rtl {rtl} font {px}");
                    let _ = assert_ink_inside(&screen, 36.0, hue, false, &what);
                    let avatar = the_avatar(&screen.view, 36.0, &what);
                    let headings: Vec<Place> = ElementQuery::from_root(screen.view.window())
                        .find_all()
                        .into_iter()
                        .filter(|e| {
                            e.type_name().as_deref() == Some("FocusHeading")
                                && e.computed_opacity() > 0.0
                                && e.accessible_label().is_some_and(|l| {
                                    interweave_human_ui_model::cluster::spoken(
                                        &title,
                                        placeholder_en::text(UiText::ReplacedCharacter),
                                    ) == l.as_str()
                                })
                        })
                        .map(|e| Place::of(&e))
                        .filter(|p| p.w > 0.0)
                        .collect();
                    assert_eq!(
                        headings.len(),
                        1,
                        "{what}: the bar's one heading: {headings:?}"
                    );
                    let name = headings[0];
                    let gap = if rtl {
                        avatar.x - (name.x + name.w)
                    } else {
                        name.x - (avatar.x + avatar.w)
                    };
                    eprintln!("{what}: circle {avatar:?}, name's box {name:?}, gap {gap}");
                    assert!(
                        (gap - 8.0).abs() < 0.01,
                        "{what}: 8 px between the circle and the name's box, not {gap}"
                    );
                }
            }
        });
    }
}

fn contact(name: &str) -> ContactView {
    ContactView {
        contact_id: "c1".to_owned(),
        name: name.to_owned(),
        name_from_card: false,
        name_at: None,
        photo_from_card: None,
        photo_at: None,
        photo: None,
        routes: vec![RouteView {
            peer: TransportIdentity::parse(WW_PEER).expect("a canonical PeerId"),
            endpoint: endpoint_id("human"),
            fingerprint: None,
        }],
    }
}

/// The contact page of a contact named `name`, at every font size and in
/// both directions: each run's ink, or the first failure.
fn contact_page_runs(name: &str, letters: &str) -> Vec<(String, Ink)> {
    let mut screen = Screen::new();
    screen.model.contacts_listed(vec![contact(name)]);
    screen.settle();
    screen.open_contact(name);
    assert_eq!(
        screen.view.window().get_contact_letters(),
        letters,
        "the page's letters, the name's initials"
    );
    let hue = screen.view.window().get_contact_hue();
    let mut runs = Vec::new();
    for rtl in [false, true] {
        screen.rtl(rtl);
        for px in FONTS {
            screen.font(px);
            let what = format!("contact page {letters:?} rtl {rtl} font {px}");
            let found = assert_ink_inside(&screen, 96.0, hue, true, &what);
            runs.push((what, found));
        }
    }
    runs
}

/// Item 26 on a contact's page: the 96 px circle drawn with no photo and
/// the name's initials in it.
#[test]
fn the_contact_pages_avatar_keeps_its_size_and_its_letters_inside() {
    for (name, letters) in [("Walter Williams", "WW"), ("#", "#")] {
        let _ = on_own_thread(move || contact_page_runs(name, letters));
    }
}

/// Two full-width characters, a Japanese name's initials (contact cards
/// section 6.1), on the contact page, run when asked (`--ignored`) on a
/// host whose fonts draw them. A character no font holds draws the primary font's missing
/// glyph, so the pair is compared with two unassigned code points drawn
/// the same way: the same ink is no drawing of the pair. Ignored by
/// default, so a host whose fonts may not draw the pair (CI's) reports
/// it ignored, never passed; run with `--ignored`, it fails where the
/// fonts do not draw the pair, since then it was asked for and not run.
#[test]
#[ignore = "needs fonts that draw 山太 (Noto CJK): cargo test -- --ignored"]
fn the_contact_pages_avatar_holds_two_full_width_initials_where_the_fonts_draw_them() {
    let missing = on_own_thread(|| {
        let mut screen = Screen::new();
        let name = "\u{0378} \u{0379}";
        screen.model.contacts_listed(vec![contact(name)]);
        screen.settle();
        screen.open_contact(name);
        let circle = the_avatar(&screen.view, 96.0, "missing glyphs");
        let (fill, letters) = colours(&screen.view, screen.view.window().get_contact_hue());
        let found = ink(&screen.drawn(), circle, fill, letters);
        (
            found.pixels,
            found.right - found.left,
            found.bottom - found.top,
        )
    });
    let probe = on_own_thread(|| {
        let mut screen = Screen::new();
        let name = "山田 太郎";
        screen.model.contacts_listed(vec![contact(name)]);
        screen.settle();
        screen.open_contact(name);
        let circle = the_avatar(&screen.view, 96.0, "full-width probe");
        let (fill, letters) = colours(&screen.view, screen.view.window().get_contact_hue());
        let found = ink(&screen.drawn(), circle, fill, letters);
        (
            found.pixels,
            found.right - found.left,
            found.bottom - found.top,
        )
    });
    assert!(
        probe.0 > 0 && probe != missing,
        "NOT RUN: the host's fonts do not draw \"山太\" (ink {probe:?}, missing glyphs \
         {missing:?}); item 26's full-width case is not met by this run"
    );
    let runs = on_own_thread(|| contact_page_runs("山田 太郎", "山太"));
    eprintln!("full-width case RUN: {} cases passed", runs.len());
}

/// Where a named contact's full-width initials are drawn beside the
/// contact page's: the Chats row's 40 px circle and the conversation
/// bar's 36 px one.
#[derive(Clone, Copy, Debug)]
enum Beside {
    Row,
    Bar,
}

impl Beside {
    const fn size(self) -> f32 {
        match self {
            Self::Row => 40.0,
            Self::Bar => 36.0,
        }
    }
}

/// The conversation with the `PeerId` ending "WW", held, its contact
/// named `name`, on the Chats list, or opened for its bar: the letters
/// and hue the view was given there.
fn named_conversation(name: &str, at: Beside) -> (Screen, String, i32) {
    let mut screen = Screen::new();
    screen.model.contacts_listed(vec![contact(name)]);
    screen.settle();
    let [(key, _), _] = conversations();
    held(&mut screen, &key);
    match at {
        Beside::Row => {
            let row = screen
                .view
                .window()
                .get_conversations()
                .row_data(0)
                .expect("a row");
            (screen, row.avatar_letters.to_string(), row.avatar_hue)
        }
        Beside::Bar => {
            screen.view.select(key);
            screen.settle();
            let letters = screen.view.window().get_header_avatar_letters().to_string();
            let hue = screen.view.window().get_header_avatar_hue();
            (screen, letters, hue)
        }
    }
}

/// The ink in a named contact's circle at the default size, as
/// [`the_contact_pages_avatar_holds_two_full_width_initials_where_the_fonts_draw_them`]
/// compares it, after the letters the view was given are `letters`.
fn named_ink(name: &'static str, letters: &'static str, at: Beside) -> (usize, f32, f32) {
    on_own_thread(move || {
        let (screen, given, hue) = named_conversation(name, at);
        assert_eq!(given, letters, "{at:?}: the name's initials");
        let circle = the_avatar(&screen.view, at.size(), "full-width probe");
        let (fill, letters) = colours(&screen.view, hue);
        let found = ink(&screen.drawn(), circle, fill, letters);
        (
            found.pixels,
            found.right - found.left,
            found.bottom - found.top,
        )
    })
}

/// Item 26's full-width case on the Chats row and the conversation bar:
/// a contact named "山田 太郎" gives both its initials "山太" (contact
/// cards section 6.1), and at every font size and in both directions
/// their ink lies inside the circle. Ignored by default and judged as the
/// contact page's case is: against two unassigned code points, so a host
/// whose fonts do not draw the pair fails when asked, never passes.
#[test]
#[ignore = "needs fonts that draw 山太 (Noto CJK): cargo test -- --ignored"]
fn the_chats_rows_and_bars_avatars_hold_two_full_width_initials_where_the_fonts_draw_them() {
    for at in [Beside::Row, Beside::Bar] {
        let missing = named_ink("\u{0378} \u{0379}", "\u{0378}\u{0379}", at);
        let probe = named_ink("山田 太郎", "山太", at);
        assert!(
            probe.0 > 0 && probe != missing,
            "NOT RUN: {at:?}: the host's fonts do not draw \"山太\" (ink {probe:?}, missing \
             glyphs {missing:?}); item 26's full-width case is not met by this run"
        );
        let runs = on_own_thread(move || {
            let (mut screen, letters, hue) = named_conversation("山田 太郎", at);
            assert_eq!(letters, "山太", "{at:?}: the name's initials");
            let mut runs = 0;
            for rtl in [false, true] {
                screen.rtl(rtl);
                for px in FONTS {
                    screen.font(px);
                    let what = format!("{at:?} {letters:?} rtl {rtl} font {px}");
                    let _ = assert_ink_inside(&screen, at.size(), hue, false, &what);
                    runs += 1;
                }
            }
            runs
        });
        eprintln!("full-width case RUN: {at:?}: {runs} cases passed");
    }
}

/// Contact cards section 6.1 on the Chats row and the conversation bar: a
/// named contact's avatar is its initials there as on its page, on its
/// `PeerId`'s pair, in a default run. Mutation: the bar's avatar made by
/// `Avatar::of` rather than `conversation_avatar` (lib.rs).
#[test]
fn a_named_contacts_row_and_bar_draw_its_initials_on_its_peer_ids_pair() {
    for at in [Beside::Row, Beside::Bar] {
        let (letters, hue) = on_own_thread(move || {
            let (_, letters, hue) = named_conversation("Ada King Lovelace", at);
            (letters, hue)
        });
        assert_eq!(letters, "AL", "{at:?}: the name's initials");
        let unnamed = on_own_thread(move || {
            let mut screen = Screen::new();
            let [(key, _), _] = conversations();
            held(&mut screen, &key);
            screen.view.select(key);
            screen.settle();
            screen.view.window().get_header_avatar_hue()
        });
        assert_eq!(hue, unnamed, "{at:?}: the PeerId's pair, named or not");
    }
}
