// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The app bar's title is drawn as the window's property says, frame
//! after frame, drawn the way the shipped window draws: the software
//! renderer into ONE buffer it reuses (`RepaintBufferType::ReusedBuffer`,
//! as the winit backend sets it when the display reports buffer age 1),
//! so only what a frame marks dirty is redrawn. A drawn test that takes a
//! fresh snapshot each time cannot see a title left behind by a partial
//! redraw (the UX run: Peers drew "Add an address" after Add returned).
//! The frames kept are compared pixel by pixel with a frame drawn from
//! scratch.
//!
//! What this cannot prove: the display server's buffer age (the shipped
//! window asks softbuffer for it; 1 is a reused buffer, 2 swapped ones),
//! or the phone's renderer (Skia). Each test runs on its own thread and
//! so holds its own platform.

#![cfg(feature = "desktop")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]
// Logical pixels of a positive layout, at scale 1, as buffer indices.
#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

mod common;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use interweave_human_client_api::{
    AddressAnswer, AddressList, AddressOrigin, AddressOutcome, TrustList, TrustRow,
};
use interweave_human_ui_model::{
    Intent, RuntimeHost, UiModel, UiText, fill, placeholder_en, short_peer,
};
use interweave_human_ui_slint::{View, ViewEvent};
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle as _, PhysicalSize, PlatformError};

const WIDTH: u32 = 900;
const HEIGHT: u32 = 640;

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

type Buffer = Vec<PremultipliedRgbaColor>;

fn blank() -> Buffer {
    vec![PremultipliedRgbaColor::default(); (WIDTH * HEIGHT) as usize]
}

struct Screen {
    window: Rc<MinimalSoftwareWindow>,
    now: Rc<Cell<Duration>>,
    /// The one buffer every frame is drawn into, as the shipped window's.
    buffer: Buffer,
}

impl Screen {
    /// The time moves on, timers and animations run, and the frame is
    /// drawn into the kept buffer if anything is dirty.
    fn frame(&mut self, ms: u64) {
        self.now.set(self.now.get() + Duration::from_millis(ms));
        slint::platform::update_timers_and_animations();
        self.window.draw_if_needed(|renderer| {
            renderer.render(&mut self.buffer, WIDTH as usize);
        });
    }

    fn frames(&mut self, count: u32) {
        // 200 ms a frame, so every animation of the page has run out.
        for _ in 0..count {
            self.frame(200);
        }
    }

    /// The window drawn from nothing, as a first frame.
    fn drawn_from_scratch(&self) -> Buffer {
        let mut fresh = blank();
        self.window.window().request_redraw();
        self.window.draw_if_needed(|renderer| {
            renderer.set_repaint_buffer_type(RepaintBufferType::NewBuffer);
            renderer.render(&mut fresh, WIDTH as usize);
            renderer.set_repaint_buffer_type(RepaintBufferType::ReusedBuffer);
        });
        fresh
    }
}

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

fn press(view: &View, label: &str) {
    let found: Vec<_> = ElementHandle::find_by_accessible_label(view.window(), label)
        .filter(|e| {
            !e.id()
                .is_some_and(|id| id.ends_with("announce-a") || id.ends_with("announce-b"))
        })
        .collect();
    assert!(!found.is_empty(), "a control labelled {label:?}");
    found[0].invoke_accessible_default_action();
}

fn turn(view: &mut View, model: &mut UiModel) {
    loop {
        let events = view.take_events(model);
        if events.is_empty() {
            view.render(model);
            return;
        }
        for event in events {
            match event {
                ViewEvent::Peers(input) => drop(model.peers_input(input)),
                ViewEvent::Trust(input) => drop(model.trust_settings_mut().input(input)),
                ViewEvent::SnackbarClosed(id) => model.snackbar_closed(id),
                ViewEvent::Intent(Intent::Hide(item)) => model.hide(item),
                _ => {}
            }
        }
        view.render(model);
    }
}

/// Peers' app bar between its two 48 px cells, the title's place, in
/// pixels (the window is drawn at scale 1).
fn title_place(view: &View) -> (usize, usize, usize, usize) {
    let bar = ElementHandle::find_by_element_id(view.window(), "AppWindow::peers-bar")
        .next()
        .expect("Peers' app bar");
    let (at, size) = (bar.absolute_position(), bar.size());
    let (x0, x1) = (at.x + 56.0, at.x + size.width - 56.0);
    (
        x0 as usize,
        at.y as usize,
        x1 as usize,
        (at.y + size.height) as usize,
    )
}

/// The app bar's title as the window draws it now: the drawn kept buffer
/// against one drawn from scratch, over the title's place. (Outside it
/// the two differ by a few antialiased pixels of the app-options glyph, a
/// path the software renderer draws over what is there; not the title's.)
fn assert_drawn_as_a_fresh_frame(screen: &mut Screen, view: &View, what: &str) {
    let kept = screen.buffer.clone();
    let fresh = screen.drawn_from_scratch();
    let (x0, y0, x1, y1) = title_place(view);
    let mut differing = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let (p, q) = (
                &kept[y * WIDTH as usize + x],
                &fresh[y * WIDTH as usize + x],
            );
            if (p.red, p.green, p.blue, p.alpha) != (q.red, q.green, q.blue, q.alpha) {
                differing.push((x, y));
            }
        }
    }
    assert!(
        differing.is_empty(),
        "{what}: {} pixels of the title's place ({x0},{y0})..({x1},{y1}) left in the reused \
         buffer differ from a frame drawn from scratch, first {:?}",
        differing.len(),
        differing.first()
    );
}

/// Open Peers, open Add an address, return; and again through a Remove's
/// snackbar. After each step the buffer the shipped window would show is
/// the window's property drawn.
#[test]
fn the_title_after_add_returns_to_peers_is_peers() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    let now = Rc::new(Cell::new(Duration::ZERO));
    slint::platform::set_platform(Box::new(Frames {
        window: Rc::clone(&window),
        now: Rc::clone(&now),
    }))
    .expect("the platform");
    window.set_size(PhysicalSize::new(WIDTH, HEIGHT));
    let mut screen = Screen {
        window,
        now,
        buffer: blank(),
    };

    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window().show().expect("shown");
    let mut model = UiModel::new();
    screen.frames(4);

    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::PeersTitle));
    turn(&mut view, &mut model);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: None,
        allowed: Vec::new(),
    }));
    model.addresses_read(Ok(AddressList {
        addresses: Vec::new(),
    }));
    view.render(&model);
    screen.frames(8);
    assert!(view.window().get_peers_page(), "control: on Peers");
    assert_drawn_as_a_fresh_frame(&mut screen, &view, "Peers opened");

    // Each way back, in each width and direction.
    for (width, rtl, escape) in [
        (WIDTH, false, false),
        (WIDTH, true, false),
        (360, false, false),
        (360, true, true),
        (WIDTH, false, true),
    ] {
        let what = format!("{width} px, rtl {rtl}, escape {escape}");
        screen.window.set_size(PhysicalSize::new(width, HEIGHT));
        common::phone_or_desktop_text(view.window().window(), width < 600);
        view.window().set_rtl(rtl);
        turn(&mut view, &mut model);
        screen.frames(8);
        press(&view, text(UiText::AddAddress));
        turn(&mut view, &mut model);
        screen.frames(8);
        assert!(view.window().get_peers_add_open(), "control: Add is open");
        assert_drawn_as_a_fresh_frame(&mut screen, &view, &format!("{what}: Add open"));

        if escape {
            let text: slint::SharedString = slint::platform::Key::Escape.into();
            let window = view.window().window();
            window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
            window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
        } else {
            press(&view, text(UiText::AddClose));
        }
        turn(&mut view, &mut model);
        // Frame by frame, as the window draws while the page leaves.
        for _ in 0..8 {
            screen.frame(50);
        }
        screen.frames(8);
        assert!(!view.window().get_peers_add_open(), "control: back");
        assert_drawn_as_a_fresh_frame(&mut screen, &view, &format!("{what}: back on Peers"));
    }
}

fn key(view: &View, k: impl Into<slint::SharedString>) {
    let k: slint::SharedString = k.into();
    let window = view.window().window();
    window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: k.clone() });
    window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: k });
}

/// What the app bar's heading says now: the accessible label of the
/// heading standing in the Peers bar, which is the heading's `text`.
fn heading_text(view: &View) -> String {
    let (x0, y0, x1, y1) = title_place(view);
    let found: Vec<String> = i_slint_backend_testing::ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .filter(|e| {
            let at = e.absolute_position();
            at.x as usize >= x0
                && (at.x as usize) < x1
                && at.y as usize >= y0
                && (at.y as usize) < y1
        })
        .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
        .collect();
    assert_eq!(found.len(), 1, "one heading in Peers' bar: {found:?}");
    found.into_iter().next().expect("one")
}

/// The UX run, keys and all: Peers, Tab and Return to Add an address, a
/// typed address, Tab and Return on the form's Add, the facade's answer
/// and its snackbar, then a Remove from a row's menu, at 900 x 640. After
/// each step the drawn title, the heading's own text and `peers-add-open`
/// are read apart, so a stale property is told from a stale draw.
#[test]
fn the_title_after_a_keyboard_add_and_a_remove_is_peers() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    let now = Rc::new(Cell::new(Duration::ZERO));
    slint::platform::set_platform(Box::new(Frames {
        window: Rc::clone(&window),
        now: Rc::clone(&now),
    }))
    .expect("the platform");
    window.set_size(PhysicalSize::new(WIDTH, HEIGHT));
    let mut screen = Screen {
        window,
        now,
        buffer: blank(),
    };
    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window().show().expect("shown");
    let mut model = UiModel::new();
    screen.frames(4);

    let identity = |n: u8| {
        interweave_profile_identity::ProfileIdentity::generate()
            .transport_identity()
            .unwrap_or_else(|_| panic!("a peer {n}"))
    };
    let (me, old, new) = (identity(0), identity(1), identity(2));
    let at = |p: &interweave_transport_api::TransportIdentity| {
        format!("/ip4/192.168.1.20/tcp/4001/p2p/{}", p.as_str())
    };
    let row = |p: &interweave_transport_api::TransportIdentity, origin| {
        interweave_human_client_api::PeerAddress {
            address: at(p),
            peer: Some(p.clone()),
            origin,
            dialled: true,
        }
    };

    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::PeersTitle));
    turn(&mut view, &mut model);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me),
        // The new peer is trusted already, so its add finishes at once
        // with "Address added" and no trust step, as the UX run's did.
        allowed: vec![
            TrustRow::added_here(old.clone()),
            TrustRow::added_here(new.clone()),
        ],
    }));
    model.addresses_read(Ok(AddressList {
        addresses: vec![row(&old, AddressOrigin::Configured)],
    }));
    view.render(&model);
    screen.frames(8);

    let check = |screen: &mut Screen, view: &View, step: &str, title: &str, add_open: bool| {
        screen.frames(8);
        assert_eq!(
            view.window().get_peers_add_open(),
            add_open,
            "{step}: add-open"
        );
        assert_eq!(heading_text(view), title, "{step}: the heading's text");
        assert_drawn_as_a_fresh_frame(screen, view, step);
    };
    let (peers, add) = (text(UiText::PeersTitle), text(UiText::AddAddress));
    check(&mut screen, &view, "Peers opened", peers, false);
    let peers_pixels = title_pixels(&screen, &view);

    // Tab to the page's Add an address button (the first stop here is
    // Show my address; the UX run's first Tab may have started elsewhere).
    let mut tabs = 0;
    while view.window().get_focus_id().as_str() != "add-address" {
        tabs += 1;
        assert!(tabs <= 6, "Tab reaches Add an address");
        key(&view, slint::platform::Key::Tab);
        turn(&mut view, &mut model);
        screen.frames(2);
    }
    eprintln!("Add an address reached by {tabs} Tabs");
    key(&view, slint::platform::Key::Return);
    turn(&mut view, &mut model);
    check(&mut screen, &view, "Add opened by Return", add, true);
    let add_pixels = title_pixels(&screen, &view);
    assert_ne!(add_pixels, peers_pixels, "control: the two titles differ");

    for c in at(&new).chars() {
        key(&view, c.to_string());
    }
    turn(&mut view, &mut model);
    screen.frames(2);
    eprintln!("focus after typing: {}", view.window().get_focus_id());
    key(&view, slint::platform::Key::Tab);
    turn(&mut view, &mut model);
    screen.frames(2);
    eprintln!("focus after Tab: {}", view.window().get_focus_id());
    key(&view, slint::platform::Key::Return);
    assert_eq!(
        peers_asks(&mut view, &mut model),
        vec![Intent::AddAddresses(vec![at(&new)])]
    );
    // The on-its-way state is drawn before the facade answers.
    view.render(&model);
    for _ in 0..4 {
        screen.frame(50);
    }
    screen.frames(2);
    model.addresses_added(
        &[at(&new)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(new.clone()),
            },
            list: Ok(AddressList {
                addresses: vec![
                    row(&new, AddressOrigin::AddedHere),
                    row(&old, AddressOrigin::Configured),
                ],
            }),
        }),
    );
    view.render(&model);
    let mut focus_seen = vec![view.window().get_focus_id().to_string()];
    for _ in 0..4 {
        screen.frame(50);
        focus_seen.push(view.window().get_focus_id().to_string());
    }
    eprintln!("focus after the answer, frame by frame: {focus_seen:?}");
    assert!(
        view.window().get_peers_snack_shown(),
        "control: the snackbar"
    );
    assert_eq!(
        view.window().get_peers_snack_text().as_str(),
        text(UiText::ConfirmAddressAdded)
    );
    check(
        &mut screen,
        &view,
        "after the add, snackbar up",
        peers,
        false,
    );
    assert_eq!(
        title_pixels(&screen, &view),
        peers_pixels,
        "after the add the title's pixels are those of Peers opened"
    );
    assert_ne!(
        title_pixels(&screen, &view),
        add_pixels,
        "control: Add's differ"
    );

    // A Remove from the first row's menu, by the accessible actions.
    let menu = fill(
        text(UiText::PeerMenu),
        &[("peer", &short_peer(new.as_str()))],
    );
    press(&view, &menu);
    turn(&mut view, &mut model);
    screen.frames(2);
    press(&view, text(UiText::RemoveAddress));
    assert_eq!(
        peers_asks(&mut view, &mut model),
        vec![Intent::RemoveAddress(at(&new))]
    );
    view.render(&model);
    screen.frames(2);
    model.address_removed(
        &at(&new),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList {
                addresses: vec![row(&old, AddressOrigin::Configured)],
            }),
        }),
    );
    view.render(&model);
    for _ in 0..4 {
        screen.frame(50);
    }
    assert!(
        view.window().get_peers_snack_shown(),
        "control: Remove's snackbar"
    );
    check(
        &mut screen,
        &view,
        "after the remove, snackbar up",
        peers,
        false,
    );
    assert_eq!(
        title_pixels(&screen, &view),
        peers_pixels,
        "after the remove the title's pixels are those of Peers opened"
    );
}

/// What the page's Peers events ask of the facade, taken until none is left.
fn peers_asks(view: &mut View, model: &mut UiModel) -> Vec<Intent> {
    let mut asked = Vec::new();
    loop {
        let events = view.take_events(&*model);
        if events.is_empty() {
            return asked;
        }
        for event in events {
            if let ViewEvent::Peers(input) = event {
                asked.extend(model.peers_input(input));
            }
        }
    }
}

/// The title's place, as drawn into the kept buffer now.
fn title_pixels(screen: &Screen, view: &View) -> Vec<(u8, u8, u8, u8)> {
    let (x0, y0, x1, y1) = title_place(view);
    let mut out = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let p = &screen.buffer[y * WIDTH as usize + x];
            out.push((p.red, p.green, p.blue, p.alpha));
        }
    }
    out
}
