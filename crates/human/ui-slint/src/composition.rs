// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Ends an input method's composition before an action reads a field.
//!
//! Slint keeps the word an input method (Android's Gboard) is still
//! composing in the `TextInput`'s separate `preedit-text`, never in `text`,
//! so no `edited` carries it and an action that reads the field reads it
//! without that word. The only place Slint folds it into `text` (and calls
//! `edited`) is the field losing focus, and the app's buttons take no
//! focus on a press (`focus-on-click: false`), so a press never does. Every
//! action that reads a field -- Add, Send, Create, Save, Join -- calls
//! `commit-composition` (app.slint) first: the field's `edited` is then
//! queued before the action, in order (`enqueue` keeps it), and a property
//! the action reads has the word.
//!
//! One Rust function rather than a `clear-focus()` at each press: the
//! fields sit under `if`s the buttons are not under, so no id reaches them.
//!
//! Limit, Slint's: a tap inside a field while a word is composing moves the
//! word to the tap point, as Slint splices the composition in at the cursor.

use i_slint_core::items::{FocusReason, TextInput};
use i_slint_core::window::WindowInner;

/// Takes focus off the focused field, if a text field has it, so Slint
/// commits its composition; with `keep_focus` it is given back at once,
/// for a field the person goes on typing in (the composer after Send).
/// The keyboard may flicker on a device with `keep_focus`.
pub(crate) fn commit(window: &slint::Window, keep_focus: bool) {
    let inner = WindowInner::from_pub(window);
    // The borrow ends with this statement: `set_focus_item` takes it again.
    let focused = inner.focus_item.borrow().upgrade();
    let Some(item) = focused else { return };
    if item.downcast::<TextInput>().is_none() {
        return;
    }
    inner.set_focus_item(&item, false, FocusReason::Programmatic);
    if keep_focus {
        inner.set_focus_item(&item, true, FocusReason::Programmatic);
    }
}
