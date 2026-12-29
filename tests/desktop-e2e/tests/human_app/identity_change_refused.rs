// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! An identity change the device refuses, in the hooked client against the
//! shipped daemon (design/2026-10-21-contact-cards.md acceptance 25;
//! design/2026-11-04-identities.md acceptance 14a): while the file
//! `INTERWEAVE_TEST_REFUSE_IDENTITY_CHANGES_FILE` names exists, a Make
//! default, a Turn off or a Turn on (and the Undo of one) is answered as a
//! refusal by name (transport-client's `change_refusal`), so the client
//! shows `IdentityChangeFailed` and changes nothing.
//!
//! With two identities held, the first the default: the hook laid, Make
//! default on the added one's page shows `IdentityChangeFailedDefault`,
//! the hook's own stderr line is in the client's log, and the daemon's
//! default is still the first, read back over `admin.endpoints.list`. The
//! file removed, the same press makes the added one the default: the
//! switch is at run time, which 14a's Make default done, then its Undo
//! refused, needs.
//!
//! What this does NOT prove: a refused Turn off, Turn on or Undo in the
//! window (the hook refuses all four kinds alike,
//! `tests/change_refusal_env.rs` in transport-client holds the kinds; the
//! window's own text for each is app-core's `tests/turn_off.rs`).

use interweave_human_ui_model::UiText;
use interweave_test_support::e2e::identities::{ADDED_ALIAS, TwoIdentities};

use crate::a11y::{Bus, Element};
use crate::display;
use crate::harness::{self as human_app, until_seeded};
use crate::moving_races::hooked_binary;
use crate::removing::{named, open_overflow, open_row, press, text, until_default, window_up};
use crate::turning_off::{until_views, view};

/// The hook's variable (transport-client's
/// `REFUSE_IDENTITY_CHANGES_FILE_VARIABLE`).
const REFUSE: &str = "INTERWEAVE_TEST_REFUSE_IDENTITY_CHANGES_FILE";

/// Whether a snackbar's line is the refused default's, for either of its
/// two wordings (`IdentityChangeFailedDefaultOne` and `...Default`).
fn failed_default(e: &Element) -> bool {
    [
        UiText::IdentityChangeFailedDefaultOne,
        UiText::IdentityChangeFailedDefault,
    ]
    .into_iter()
    .any(|key| {
        let (before, after) = text(key)
            .split_once("{identity}")
            .unwrap_or((text(key), ""));
        e.name.starts_with(before) && e.name.ends_with(after)
    })
}

/// Acceptance 25's refused call and 14a's refused Undo, as far as one
/// Make default reaches them. Mutation seen to fail it: the hook's
/// intercept in `endpoint_admin.rs` (`Change::new`) removed -- the press
/// is done and `IdentityChangeFailed` never shows.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a hooked build: INTERWEAVE_HOOKED_DESKTOP names it (see hooked_binary)"]
async fn a_make_default_the_device_refuses_shows_the_failure_and_changes_nothing() {
    let _focus = display::exclusive().await;
    let mut world = TwoIdentities::start().await;
    let (first, added) = (world.first.clone(), world.added.clone());
    let refuse = world.a.root.path().join("refuse-identity-changes");
    let named_file = refuse.to_str().expect("UTF-8").to_owned();
    let bus = Bus::connect().await;
    let mut app =
        human_app::start_binary_env(&hooked_binary(), &world.a, &[], &[(REFUSE, &named_file)]);
    let log = || format!("desktop:\n{}\n{}", app.log(), world.logs());
    let window = window_up(&bus, &world.a, &added, &app, &log).await;
    let binding = world.a.binding();
    until_seeded(&binding, &first, &app).await;

    // 1. The hook laid: Make default on the added identity's page is refused.
    std::fs::write(&refuse, b"").expect("the refusal file laid");
    open_row(&window, ADDED_ALIAS, &log).await;
    open_overflow(&window, UiText::MakeDefault, &log).await;
    press(
        &window,
        "Make default",
        named(text(UiText::MakeDefault)),
        &log,
    )
    .await;
    window
        .until("IdentityChangeFailedDefault", failed_default, &log)
        .await;
    assert!(
        app.log()
            .contains("human-desktop: test-hooks: identity change refused (make default"),
        "the hook says it refused\n{}",
        app.log()
    );
    // Nothing changed: the daemon's default is still the first.
    let views = until_views(&world.a, "the list read back", |_| true, &log).await;
    assert!(view(&views, &first).default, "{views:?}");
    assert!(!view(&views, &added).default, "{views:?}");

    // 2. The file removed: the same press is done.
    std::fs::remove_file(&refuse).expect("the refusal file removed");
    open_overflow(&window, UiText::MakeDefault, &log).await;
    press(
        &window,
        "Make default",
        named(text(UiText::MakeDefault)),
        &log,
    )
    .await;
    until_default(&world.a, &added, &log).await;

    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    assert!(
        world.a_daemon.terminate().await.success(),
        "{}",
        world.a_daemon.log()
    );
}
