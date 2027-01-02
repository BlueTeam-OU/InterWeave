// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A refused channel id of the most characters an id holds, with no
//! space to break at, is drawn whole on the Join page at a phone's width:
//! broken over several lines at any character and never cut
//! (design/2026-12-03-channel-join-leave.md §3: "never truncated. Where a
//! line is too narrow, it breaks at any character"), drawn by the
//! desktop's own window and software renderer. The page is drawn, and the
//! id's text is found by its element: its box lies inside the page and
//! inside the scroll that holds it, it is several lines tall, and ink is
//! drawn in its last line, the last characters of the id. One test in this
//! binary, since a process holds one window's event loop.
//!
//! What this cannot prove: the phone's renderer (Skia, the same shared
//! text drawing), and the right-to-left layout.

#![cfg(feature = "desktop")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use i_slint_backend_testing::ElementHandle;
use interweave_human_ui_model::{ChannelsInput, RuntimeHost, UiModel};
use interweave_human_ui_slint::{View, ViewEvent};
use slint::ComponentHandle as _;

/// The root's loop: take, apply, render.
fn settle(view: &mut View, model: &mut UiModel) {
    for _ in 0..16 {
        let events = view.take_events(model);
        if events.is_empty() {
            break;
        }
        for event in events {
            if let ViewEvent::Channels(input) = event {
                model.channels_input(input);
            }
        }
    }
    view.render(model);
    slint::platform::update_timers_and_animations();
}

fn edges(e: &ElementHandle) -> (f32, f32, f32, f32) {
    let (at, size) = (e.absolute_position(), e.size());
    (at.x, at.y, at.x + size.width, at.y + size.height)
}

fn only(id: &str, view: &View) -> ElementHandle {
    let found: Vec<_> = ElementHandle::find_by_element_id(view.window(), id).collect();
    assert_eq!(found.len(), 1, "one {id}");
    found.into_iter().next().unwrap()
}

#[test]
fn a_long_id_breaks_and_is_never_cut() {
    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    let (width, height) = (360.0_f32, 800.0_f32);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, height));
    common::phone_text(view.window().window());
    view.window().show().expect("shown");
    let mut model = UiModel::new();
    model.channels_listed(Vec::new(), Vec::new());
    // 127 wide letters and a character the grammar refuses: refused for
    // that character, so the whole id is shown, 128 characters with no
    // place to break but anywhere.
    let typed = format!("{}!", "W".repeat(127));
    for input in [
        ChannelsInput::OpenJoin,
        ChannelsInput::Field(typed.clone()),
        ChannelsInput::Join,
    ] {
        model.channels_input(input);
    }
    settle(&mut view, &mut model);
    settle(&mut view, &mut model);
    let page = view.window().get_join_page();
    assert!(
        page.open && page.id.contains(&typed),
        "the premise: refused"
    );

    let line = only("RefusedLines::line", &view);
    let head = only("RefusedLines::head", &view);
    let flick = only("AppWindow::join-flick", &view);
    let (left, top, right, bottom) = edges(&line);
    let (_, flick_top, _, flick_bottom) = edges(&flick);
    let one_line = head.size().height;
    assert!(one_line > 0.0, "the premise: the lead is drawn");
    assert!(
        left >= 0.0 && right <= width,
        "the id's box {left}..{right} inside the page's {width}"
    );
    assert!(
        top >= flick_top && bottom <= flick_bottom,
        "the id's box {top}..{bottom} inside its scroll {flick_top}..{flick_bottom}"
    );
    // 128 letters in the code font are wider than a phone (seen drawn:
    // three lines at 360): broken, not one line cut at the page's side.
    assert!(
        bottom - top >= 2.0 * one_line,
        "128 letters at {width} break over lines: {} against a line of {one_line}",
        bottom - top
    );

    let shot = view
        .window()
        .window()
        .take_snapshot()
        .expect("the page drawn");
    let scale = view.window().window().scale_factor();
    let px = |v: f32| physical(v, scale);
    let stride = usize::try_from(shot.width()).unwrap();
    let pixels = shot.as_slice();
    let at = |x: usize, y: usize| pixels[y * stride + x];
    // The page's own surface, in its margin beside the line.
    let surface = at(px(2.0), px(top + 2.0));
    let inked = |y: usize| (px(left)..px(right)).any(|x| at(x, y) != surface);
    let rows: Vec<usize> = (px(top)..px(bottom)).filter(|y| inked(*y)).collect();
    let (Some(first), Some(last)) = (rows.first().copied(), rows.last().copied()) else {
        panic!("the id drew nothing");
    };
    // Its last line is drawn: ink within a line of the box's bottom, so
    // no line of the id was cut off below what the box holds.
    let last_band = px(bottom - one_line);
    assert!(
        last >= last_band,
        "ink ends at row {last}, a line above the box's end at {}",
        px(bottom)
    );
    assert!(first <= px(top + one_line), "ink starts on the first line");
    // And no ink of it in the page's margin at its far side.
    let margin = px(width - 2.0);
    assert!(
        !(px(top)..px(bottom)).any(|y| at(margin, y) != surface),
        "the id drew into the page's margin"
    );
}

/// A logical length on the window, in physical pixels of the snapshot.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a place on the window: never negative, and far under u32's range"
)]
fn physical(v: f32, scale: f32) -> usize {
    assert!(v >= 0.0, "on the window");
    (v * scale).floor() as usize
}
