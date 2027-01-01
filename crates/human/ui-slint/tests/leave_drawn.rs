// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The Leave dialog's Leave is filled in the `error` role and its Cancel is
//! not (design/2026-12-03-channel-join-leave.md §7.2: "Leave filled, in the
//! `error` role"), drawn by the desktop's own window and software renderer
//! at a phone's width: the colour inside each button, beside its label, is
//! read from the drawn frame and held to the palette's own `error`. One
//! test in this binary, since a process holds one window's event loop.
//!
//! What this cannot prove: the phone's renderer (Skia), and a dark scheme,
//! which takes the same role from the same palette.

#![cfg(feature = "desktop")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use i_slint_backend_testing::ElementHandle;
use interweave_human_ui_model::{
    ChannelsInput, ConversationKey, LeaveCounts, RuntimeHost, UiModel, UiText, placeholder_en,
};
use interweave_human_ui_slint::{Palette, View, ViewEvent};
use interweave_transport_api::ChannelId;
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

fn only(view: &View, label: &str) -> ElementHandle {
    let found: Vec<_> = ElementHandle::find_by_accessible_label(view.window(), label).collect();
    assert_eq!(found.len(), 1, "one {label:?}");
    found.into_iter().next().unwrap()
}

#[test]
fn the_leave_dialogs_leave_is_filled_in_the_error_role() {
    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(360.0, 800.0));
    common::phone_text(view.window().window());
    view.window().show().expect("shown");
    let x = ChannelId::parse("x").expect("valid");
    let mut model = UiModel::new();
    model.channels_listed(vec![(x.clone(), 1)], Vec::new());
    view.select(ConversationKey::Channel(x.clone()));
    settle(&mut view, &mut model);
    model.channels_input(ChannelsInput::OpenLeave(x.clone()));
    model.leave_counted(&x, Some(LeaveCounts::default()));
    settle(&mut view, &mut model);
    assert!(view.window().get_leave_dialog().open, "the premise: open");

    let shot = view
        .window()
        .window()
        .take_snapshot()
        .expect("the dialog drawn");
    let scale = view.window().window().scale_factor();
    let stride = usize::try_from(shot.width()).unwrap();
    // A point inside the button, 6 px in from its start edge: its fill,
    // clear of its label, which is centred.
    let fill_of = |label: &str| {
        let e = only(&view, label);
        let (at, size) = (e.absolute_position(), e.size());
        let x = physical(at.x + 6.0, scale);
        let y = physical(at.y + size.height / 2.0, scale);
        let p = shot.as_slice()[y * stride + x];
        (p.r, p.g, p.b)
    };
    let error = view.window().global::<Palette<'_>>().get_error();
    let want = (error.red(), error.green(), error.blue());
    let leave = fill_of(placeholder_en::text(UiText::LeaveAction));
    assert_eq!(leave, want, "Leave filled in `error`");
    let cancel = fill_of(placeholder_en::text(UiText::Cancel));
    assert_ne!(cancel, want, "Cancel is a text button, not in `error`");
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
