// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Ends an input method's composition before an action reads a field.
//!
//! Slint keeps the word an input method (Android's Gboard, a desktop
//! IME) is still composing in the `TextInput`'s separate `preedit-text`,
//! never in `text`, so no `edited` carries it and an action that reads
//! the field reads it without that word. The app's buttons take no focus
//! on a press (`focus-on-click: false`), so a press does not end it either.
//! Every action that reads a field -- Add, Send, Create, Save, Join --
//! calls `commit-composition` (app.slint) first, which commits the word
//! into `text` as the input method's own commit does: the field's `edited`
//! runs then, before the action, and so does a `changed` handler on the
//! property the field is bound to (the Add form's), which Slint runs as it
//! processes that key event (`create_reads_a_composition_its_press_committed`).
//!
//! The commit is ours rather than the field's focus-out, which commits on
//! Android alone and drops the word elsewhere (Slint 1.19.1,
//! `TextInput::focus_event`); the focus-out that follows still tells the
//! input method its composition is over, so it does not go on composing
//! a word the field already holds.
//!
//! One Rust function rather than a `clear-focus()` at each press: the
//! fields sit under `if`s the buttons are not under, so no id reaches them.
//!
//! Limit, Slint's: a tap inside a field while a word is composing moves the
//! word to the tap point, as Slint splices the composition in at the cursor.

use i_slint_core::input::{InternalKeyEvent, KeyEventType};
use i_slint_core::items::{FocusReason, TextInput};
use i_slint_core::platform::InternalEvent;
use i_slint_core::window::WindowInner;

/// Commits the focused text field's composition into its text, if a text
/// field has focus, then takes focus off it so the input method ends the
/// composition too; with `keep_focus` focus is given back at once, for a
/// field the person goes on typing in (the composer after Send). The
/// keyboard may flicker on a device with `keep_focus`.
/// (`add_ends_a_composition_in_the_address_field_before_it_reads_it`,
/// `send_ends_a_composition_in_the_composer_and_keeps_its_focus`.)
pub(crate) fn commit(window: &slint::Window, keep_focus: bool) {
    let inner = WindowInner::from_pub(window);
    // The borrow ends with this statement: `set_focus_item` takes it again.
    let focused = inner.focus_item.borrow().upgrade();
    let Some(item) = focused else { return };
    let Some(input) = item.downcast::<TextInput>() else {
        return;
    };
    let word = input.as_pin_ref().preedit_text();
    if !word.is_empty() {
        let mut event = InternalKeyEvent {
            event_type: KeyEventType::CommitComposition,
            ..Default::default()
        };
        event.key_event.text = word;
        window.dispatch_event(slint::platform::WindowEvent::internal(InternalEvent::Key(
            event,
        )));
    }
    inner.set_focus_item(&item, false, FocusReason::Programmatic);
    if keep_focus {
        inner.set_focus_item(&item, true, FocusReason::Programmatic);
    }
}
