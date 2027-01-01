// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Design 2026-10-16-android-look.md section 7, "Everything mirrors": every
//! text of the share sheet sits at the start edge -- the left, and right to
//! left the right -- in every form of the sheet, with and without the line
//! a Share that sent nothing leaves; the preview's photo stands at the
//! start edge beside its name. A Text's box is the column's whole width
//! whichever way it is aligned, so what is read is its ink, drawn by the
//! desktop's own window and software renderer: the first and last pixel
//! of the box that is not the sheet's fill. The sheet is set through the
//! window's own properties, as the root's render sets them, so no form
//! needs a model. One test in this binary, since a process holds one
//! window's event loop.
//!
//! Mutations (as run): one Text's `horizontal-alignment` dropped -- fails
//! on that text right to left; the name's photo drawn at the left right to
//! left (`if root.rtl: PhotoCircle` removed) -- fails on "the photo at the
//! start edge".
//!
//! What this cannot prove: the key folder's label (`PathField`), which is
//! not in the accessibility tree.

#![cfg(feature = "desktop")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use i_slint_backend_testing::ElementHandle;
use interweave_human_ui_model::RuntimeHost;
use interweave_human_ui_slint::{AppWindow, View};
use slint::ComponentHandle as _;

/// One form: what its texts say, set on the window.
struct Form {
    name: &'static str,
    set: fn(&AppWindow),
    /// Every text it draws, as the screen reader is given it.
    texts: &'static [&'static str],
}

const NOT_SENT: &str = "Not sent.";

const FORMS: &[Form] = &[
    Form {
        name: "fits",
        set: |w| {
            w.set_share_preview_heading("What Bea will see".into());
            w.set_share_preview_name("Ada".into());
            w.set_share_preview_photo("With your photo".into());
            w.set_share_note("Photo goes.".into());
        },
        texts: &["What Bea will see", "Ada", "With your photo", "Photo goes."],
    },
    Form {
        name: "without the photo",
        set: |w| {
            w.set_share_preview_heading("What Bea will see".into());
            w.set_share_preview_name("Ada".into());
            w.set_share_limit("No photo.".into());
            w.set_share_note("Photo stays.".into());
        },
        texts: &["What Bea will see", "Ada", "No photo.", "Photo stays."],
    },
    Form {
        name: "nothing fits",
        set: |w| {
            w.set_share_preview_heading("What Bea will see".into());
            w.set_share_preview_name("Ada".into());
            w.set_share_limit("Too large.".into());
        },
        texts: &["What Bea will see", "Ada", "Too large."],
    },
    Form {
        name: "no name yet",
        set: |w| w.set_share_no_name("No name yet.".into()),
        texts: &["No name yet."],
    },
    Form {
        name: "the key cannot be used",
        set: |w| {
            w.set_share_key_reason("Key unsafe.".into());
            w.set_share_key_blocked("Cannot share.".into());
            w.set_share_key_path("/k".into());
        },
        texts: &["Key unsafe.", "Cannot share."],
    },
];

fn found(view: &View, label: &str) -> ElementHandle {
    let all: Vec<_> = ElementHandle::find_by_accessible_label(view.window(), label).collect();
    assert_eq!(all.len(), 1, "one {label:?}");
    all.into_iter().next().unwrap()
}

fn edges(e: &ElementHandle) -> (f32, f32, f32, f32) {
    let (at, size) = (e.absolute_position(), e.size());
    (at.x, at.y, at.x + size.width, at.y + size.height)
}

/// A logical length on the window, in physical pixels of the snapshot.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a place on the window: never negative, and far under usize's range"
)]
fn physical(v: f32, scale: f32) -> usize {
    assert!(v >= 0.0, "on the window");
    (v * scale).floor() as usize
}

#[test]
fn every_share_sheet_text_sits_at_the_start_edge() {
    let view = View::new(RuntimeHost::Daemon).expect("a window");
    let w = view.window();
    // Tall, so that nothing scrolls and every text is drawn.
    w.window().set_size(slint::LogicalSize::new(360.0, 1600.0));
    common::phone_text(w.window());
    w.show().expect("shown");
    for form in FORMS {
        for not_sent in [false, true] {
            for rtl in [false, true] {
                let case = format!("{}, not sent {not_sent}, rtl {rtl}", form.name);
                w.set_share_title("Share with Bea".into());
                w.set_share_preview_heading("".into());
                w.set_share_preview_name("".into());
                w.set_share_preview_photo("".into());
                w.set_share_note("".into());
                w.set_share_limit("".into());
                w.set_share_no_name("".into());
                w.set_share_key_reason("".into());
                w.set_share_key_blocked("".into());
                w.set_share_key_path("".into());
                w.set_share_not_sent(if not_sent { NOT_SENT } else { "" }.into());
                w.set_cards_cancel_label("Cancel".into());
                w.set_share_edit_label("Edit".into());
                w.set_share_action("Share".into());
                (form.set)(w);
                w.set_rtl(rtl);
                w.set_share_open(true);
                slint::platform::update_timers_and_animations();

                let mut texts: Vec<&str> = form.texts.to_vec();
                texts.push("Share with Bea");
                if not_sent {
                    texts.push(NOT_SENT);
                }
                let shot = w.window().take_snapshot().expect("the sheet drawn");
                let scale = w.window().scale_factor();
                let stride = usize::try_from(shot.width()).unwrap();
                let pixels = shot.as_slice();
                let at = |x: f32, y: f32| pixels[physical(y, scale) * stride + physical(x, scale)];
                let step = 1.0 / scale;
                let mut short_of_far_edge = false;
                for label in texts {
                    let (left, top, right, bottom) = edges(&found(&view, label));
                    // The sheet's fill, a pixel inside the box's corner.
                    let fill = at(left + 0.5, top + 0.5);
                    let (mut first, mut last) = (f32::MAX, f32::MIN);
                    let mut y = top;
                    while y < bottom {
                        let mut x = left;
                        while x < right {
                            if at(x, y) != fill {
                                first = first.min(x);
                                last = last.max(x + step);
                            }
                            x += step;
                        }
                        y += step;
                    }
                    assert!(first < last, "{case}: {label:?} drew nothing");
                    if rtl {
                        assert!(
                            right - last <= 4.0,
                            "{case}: {label:?} ends {} short of the right edge",
                            right - last
                        );
                        short_of_far_edge |= first - left > 4.0;
                    } else {
                        assert!(
                            first - left <= 4.0,
                            "{case}: {label:?} begins {} past the left edge",
                            first - left
                        );
                        short_of_far_edge |= right - last > 4.0;
                    }
                }
                if form.texts.contains(&"Ada") {
                    let circles: Vec<_> =
                        ElementHandle::find_by_element_type_name(w, "PhotoCircle").collect();
                    assert_eq!(circles.len(), 1, "{case}: the preview's photo");
                    let (l, _, r, _) = edges(&circles[0]);
                    let (name_l, _, name_r, _) = edges(&found(&view, "Ada"));
                    assert!(
                        if rtl {
                            l >= name_r - 0.5
                        } else {
                            r <= name_l + 0.5
                        },
                        "{case}: the photo at the start edge, beside the name"
                    );
                }
                // The check can fail: some text is short of the edge it
                // does not read from.
                assert!(short_of_far_edge, "{case}: no text short of its far edge");
            }
        }
    }
}
