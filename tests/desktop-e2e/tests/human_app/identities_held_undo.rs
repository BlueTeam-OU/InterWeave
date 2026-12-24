// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A snackbar's Undo held by another identity change in the shipped
//! window, read over AT-SPI as a screen reader reads it, the keys the
//! display's (XTEST): the contact-cards design's §5.2 "While a change
//! runs" and §9 item 1's row of a snackbar's Undo reached while Make
//! default, Turn off, Turn on or an Undo of one runs, its Undo named
//! `IdentityUndoWaiting` and read as unavailable by a screen reader on
//! the desktop.
//!
//! The client is the hooked build ([`hooked_binary`]): while the file
//! `INTERWEAVE_TEST_IDENTITY_CHANGE_HOLD_FILE` names exists, a Make
//! default's or a Turn off's or Turn on's call is sent and answered by
//! the daemon as always, and its ending is kept from the window
//! (app-core's `IDENTITY_CHANGE_HOLD_FILE_VARIABLE`). The control that
//! the hold is live is the daemon's own list: it lists the identity
//! turned on while the window still shows the Turn off's snackbar with
//! its held Undo and no `ConfirmIdentityOn`.
//!
//! What this does NOT prove: that Return on the held Undo sent nothing
//! (the Turn off's Undo would turn the identity on, as the Turn on that
//! holds it does, and the daemon logs no `set_enabled`; ui-slint's
//! `a_held_undo_is_named_waiting_and_its_focus_goes_to_the_button_at_the_end`
//! holds it: the press asks nothing); a screen reader's own speech; an Undo held
//! by a Make default or by an Undo (the same hold holds them; no case
//! here); a Turn on refused while it held the Undo (ui-slint's
//! `a_held_undo_is_named_waiting_and_its_focus_goes_to_the_button_at_the_end`
//! has both endings); and Android, whose window has no accessibility tree
//! to read (look spec §7).

use std::time::Duration;

use interweave_human_ui_model::UiText;
use interweave_test_support::e2e::identities::{ADDED_ALIAS, TwoIdentities};

use crate::a11y::{Bus, Element, describe};
use crate::display::{self, Hand, RETURN};
use crate::harness::{self as human_app, until_lease_of, until_seeded};
use crate::moving_races::hooked_binary;
use crate::removing::{
    button, named, open_overflow, open_row, press, text, until_default, window_up,
};
use crate::turning_off::{until_views, view};

/// The hook's variable (app-core's `IDENTITY_CHANGE_HOLD_FILE_VARIABLE`).
const HOLD: &str = "INTERWEAVE_TEST_IDENTITY_CHANGE_HOLD_FILE";

/// The snackbar's Undo, free: its label alone, a press.
fn undo(e: &Element) -> bool {
    e.name == text(UiText::Undo) && e.actions == ["click"]
}

/// The same Undo while another change runs.
fn waiting(e: &Element) -> bool {
    e.name == text(UiText::IdentityUndoWaiting) && e.actions == ["click"]
}

/// The first identity turned off (the added one made the default first,
/// as `turning_off.rs` does), its snackbar's Undo read available; then,
/// the hold laid, Turn on chosen from the page's overflow: the daemon
/// lists the first enabled while the window keeps the Turn off's
/// snackbar, its Undo now named `IdentityUndoWaiting`, read unavailable
/// over AT-SPI, and no `ConfirmIdentityOn`. Shift+Tab from the overflow
/// button reaches the held Undo, a focus stop; Return on it moves no
/// focus and keeps it there. Released, `ConfirmIdentityOn` shows, no
/// held Undo is left, and focus is on the page's overflow button.
/// Mutations (2026-12-24): the hook's variable misnamed in this case, so
/// nothing is held, failed it, `ConfirmIdentityOn` shown at once; and,
/// the hooked client rebuilt, ui-slint's held Undo's name left empty
/// (`set_id_snack_action_name`) failed it, the Undo read by its label.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn an_undo_held_by_a_turn_on_reads_waiting_and_unavailable() {
    let _focus = display::exclusive().await;
    let world = TwoIdentities::start().await;
    let (first, added) = (world.first.clone(), world.added.clone());
    let hold = world.a.root.path().join("identity-change-hold");
    let named_hold = hold.to_str().expect("UTF-8").to_owned();
    let bus = Bus::connect().await;
    let mut app =
        human_app::start_binary_env(&hooked_binary(), &world.a, &[], &[(HOLD, &named_hold)]);
    let log = || format!("desktop:\n{}\n{}", app.log(), world.logs());
    let window = window_up(&bus, &world.a, &added, &app, &log).await;
    let binding = world.a.binding();
    until_seeded(&binding, &first, &app).await;

    open_row(&window, ADDED_ALIAS, &log).await;
    open_overflow(&window, UiText::MakeDefault, &log).await;
    press(
        &window,
        "Make default",
        named(text(UiText::MakeDefault)),
        &log,
    )
    .await;
    until_default(&world.a, &added, &log).await;
    press(
        &window,
        "back",
        button(text(UiText::BackToIdentities)),
        &log,
    )
    .await;
    let first_row = window
        .until(
            "the first identity's row",
            |e: &Element| {
                e.role == "button"
                    && e.name != ADDED_ALIAS
                    && e.description.contains(text(UiText::IdentityInFront))
            },
            &log,
        )
        .await;
    window.activate(&first_row, "click").await;
    open_overflow(&window, UiText::TurnOffIdentity, &log).await;
    press(
        &window,
        "Turn off this identity",
        named(text(UiText::TurnOffIdentity)),
        &log,
    )
    .await;
    let [_, free] = window
        .until_snackbar_and_undo(
            "ConfirmIdentityOff",
            &|e: &Element| e.name.ends_with("\u{2069} is now turned off"),
            &undo,
            &log,
        )
        .await;
    assert_eq!(
        window.enabled_now(&free).await,
        Some(true),
        "the Undo, nothing running: read available"
    );
    until_lease_of(&binding, &first, false, &app).await;

    std::fs::write(&hold, b"").expect("the hold file laid");
    open_overflow(&window, UiText::TurnOnIdentity, &log).await;
    press(
        &window,
        "Turn on this identity",
        named(text(UiText::TurnOnIdentity)),
        &log,
    )
    .await;
    until_views(
        &world.a,
        "the first enabled",
        |v| view(v, &first).enabled,
        &log,
    )
    .await;
    // A turn or two for an ending the hook failed to hold to reach the
    // window, so its absence is watched, not assumed.
    tokio::time::sleep(Duration::from_millis(1000)).await;
    let tree = window.read().await;
    assert!(
        !tree
            .iter()
            .any(|e| e.name.ends_with("\u{2069} is now turned on")),
        "no ConfirmIdentityOn while the Turn on's ending is held\n{}",
        describe(&tree)
    );
    assert!(
        !tree.iter().any(undo),
        "no Undo by its label alone while held\n{}",
        describe(&tree)
    );
    let undo_held = window.until("the held Undo", waiting, &log).await;
    assert_eq!(
        window.unavailable_now(&undo_held).await,
        Some(true),
        "the held Undo: read as unavailable over AT-SPI"
    );

    let hand = Hand::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while window.focused_now(&undo_held).await != Some(true) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "Shift+Tab never reached the held Undo\n{}\n{}",
            describe(&window.read().await),
            log()
        );
        hand.shift_tab();
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    let mut moves = window.focus_moves().await;
    moves.settle(Duration::from_millis(300)).await;
    hand.key(RETURN);
    assert!(
        !moves.gains_within(Duration::from_millis(1000)).await,
        "Return on the held Undo moves no focus"
    );
    assert_eq!(
        window.focused_now(&undo_held).await,
        Some(true),
        "focus kept on the held Undo\n{}",
        describe(&window.read().await)
    );

    std::fs::remove_file(&hold).expect("the hold file removed");
    window
        .until(
            "ConfirmIdentityOn",
            |e: &Element| e.name.ends_with("\u{2069} is now turned on"),
            &log,
        )
        .await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(waiting),
        "no held Undo once the Turn on ended\n{}",
        describe(&tree)
    );
    let options = window
        .until(
            "the overflow button",
            button(text(UiText::IdentityOptions)),
            &log,
        )
        .await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while window.focused_now(&options).await != Some(true) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "focus never went to the overflow button\n{}",
            describe(&window.read().await)
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    until_lease_of(&binding, &first, true, &app).await;
    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
}
