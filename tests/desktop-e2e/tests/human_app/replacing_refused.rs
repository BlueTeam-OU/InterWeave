// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Replace refused before step 1 in the shipped client against the
//! shipped daemon (design/2026-10-24-identity-key.md §5.4, "Refused
//! before step 1", §8's row for it, and acceptance 44's first run),
//! driven over AT-SPI as `replacing_first.rs` drives Replace: the same
//! profile -- the first identity held alone, its card written and its
//! key file absent, so the page Your card opens offers Replace -- with
//! its store degraded for real, as `storage.rs` degrades it: the shipped
//! binary's `--store-max-pages` set to the store's size, then a peer's
//! message too large for any page's free space. The case is its own
//! module, not one more in `replacing_first.rs`, because its world is
//! `storage.rs`'s two daemons and a scripted peer, not the one daemon
//! the replacements there run against; it borrows that module's helpers.
//!
//! What this does NOT prove: that the line is drawn in `error` -- a
//! colour, which the accessible tree does not carry: ui-slint draws it in
//! `Palette.error` (the `own-key-refused` line of
//! `crates/human/ui-slint/ui/app.slint`), and no test reads that colour;
//! and acceptance
//! 44's other runs -- the `replaces` records unreadable, a settle held
//! while the dialog is open, a press sent to the client directly -- which
//! need seams the shipped binary does not have
//! (`tools/checks/check_shipped_test_hooks.sh`), so they run in app-core
//! (`a_refusal_names_the_action_refused` in
//! `crates/human/app-core/tests/replacing.rs`), ui-model, ui-slint and the
//! desktop's headless window (`apps/human-desktop/tests/replacing.rs`).

use std::time::Duration;

use interweave_human_store::identity_key;
use interweave_human_ui_model::UiText;
use interweave_transport_api::EndpointId;

use crate::a11y::{Bus, Element, describe};
use crate::common::{Home, human};
use crate::display::{self, Hand};
use crate::harness::{self as human_app, until_lease, until_lease_of};
use crate::removing::{button, named, press, text};
use crate::replacing_first::{NAME, filled, records, tab_to, until_focused, window_of, write_card};
use crate::turning_off::until_views;
use crate::world::{Peer, app_conn, envelope, two_daemons};

/// The store's size in pages, read-only.
fn pages(home: &Home) -> u32 {
    app_conn(home)
        .query_row("PRAGMA page_count", [], |r| r.get(0))
        .expect("a page count")
}

/// How many files `endpoint-keys/` holds: none where it was never made.
fn key_files(home: &Home) -> usize {
    let dir = identity_key::key_path(&home.paths, &human());
    let dir = dir.parent().expect("the key directory");
    std::fs::read_dir(dir).map_or(0, Iterator::count)
}

/// How many lines of `log` are `line`, whatever the prefix before it.
fn lines_ending(log: &str, line: &str) -> usize {
    log.lines().filter(|l| l.ends_with(line)).count()
}

/// The client's log line for a Replace refused before step 1
/// (app-core's `IdentityTold::class`).
const REFUSED: &str = "identity: replace refused, nothing changed";

/// Identity-key acceptance 44's first run, in the shipped pair. The
/// store degraded -- the client gave up its lease, and the window shows
/// `StorageDegraded` -- before any press: Your card opens the first
/// identity's page, Replace and the dialog's Replace confirmed show
/// `KeyReplaceRefused`'s Replace form, focused, under Replace, which is
/// still offered, Shift+Tab from the line on Replace; no `KeyReplacing`
/// shown. The press leaves no key file, no `replaces` record, no
/// replacement begun in the client's log and the daemon's list as it
/// was (no administrative add). Replace pressed and confirmed again: the
/// line gone while the dialog is open, then shown and focused again.
///
/// Mutation (as run): app-core's `replace_refused`
/// (`crates/human/app-core/src/roster/replace.rs`) without its
/// `StorageHealth::Degraded` cause -- the client logs `replace running`
/// and the case fails with `KeyReplaceRefused` never in the tree.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn replace_on_a_degraded_store_is_refused_before_step_one() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let home = &world.a;
    write_card(home);
    let binding = home.binding();

    // A first run makes what a start writes; the quota is then exactly
    // the store's size, so the next row that needs a page finds it full.
    let mut first = human_app::start(home);
    until_lease(&binding, true, &first).await;
    assert!(first.terminate().success(), "{}", first.log());
    let quota = pages(home).to_string();

    let mut app = human_app::start_with(home, &["--store-max-pages", &quota]);
    let log = || format!("desktop:\n{}\n{}", app.log(), world.logs());
    until_lease_of(&binding, &human(), true, &app).await;
    let bus = Bus::connect().await;
    let window = window_of(&bus, &app, &log).await;

    // 1. The store degraded for real: a message larger than any page's
    // free space needs new pages, the client gives up its lease and
    // shows `StorageDegraded`.
    let mut peer = Peer::new(&world.b);
    peer.until("B ready", || world.logs(), Peer::is_ready).await;
    let filler = envelope(71, &"a message the full store cannot hold. ".repeat(1_000));
    peer.deliver(&world.a_peer, Some(human()), &filler, || world.logs())
        .await;
    until_lease(&binding, false, &app).await;
    window
        .until(
            "StorageDegraded",
            named(text(UiText::StorageDegraded)),
            &log,
        )
        .await;

    // What the press must leave as it is.
    let listed = |views: &[interweave_local_client_api::EndpointAdminView]| {
        let mut ids: Vec<EndpointId> = views.iter().map(|v| v.endpoint.clone()).collect();
        ids.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        ids
    };
    let before = listed(&until_views(home, "the list", |_| true, &log).await);
    // The example's other endpoint is not the human client's: the first
    // identity is still the one it holds.
    assert!(before.contains(&human()), "the premise: {before:?}");
    let keys = key_files(home);
    assert!(records(home).is_empty(), "the premise: no record");

    // 2. Your card: the first identity's page, its key missing, Replace.
    press(
        &window,
        "App options",
        button(text(UiText::AppOptions)),
        &log,
    )
    .await;
    press(
        &window,
        "Your card",
        named(text(UiText::OwnCardTitle)),
        &log,
    )
    .await;
    window
        .until("KeyMissing", named(text(UiText::KeyMissing)), &log)
        .await;
    let hand = Hand::new();
    for round in 1..=2 {
        let replace = tab_to(&window, button(text(UiText::KeyReplace)), &log).await;
        window.activate(&replace, "click").await;
        let confirm = window
            .until(
                "the dialog's Replace",
                button(text(UiText::KeyReplaceConfirm)),
                &log,
            )
            .await;
        // A press of Replace takes the line away: what shows next is this
        // press's answer, not the last one's.
        let tree = window.read().await;
        assert!(
            !tree.iter().any(filled(UiText::KeyReplaceRefused)),
            "no line while the dialog is open (round {round})\n{}",
            describe(&tree)
        );
        window.activate(&confirm, "click").await;

        // 3. Refused before step 1: the line, focused.
        let line = window
            .until(
                "KeyReplaceRefused",
                |e: &Element| filled(UiText::KeyReplaceRefused)(e) && e.name.contains(NAME),
                &log,
            )
            .await;
        until_focused(&window, &line, &log).await;
        let tree = window.read().await;
        assert!(
            !tree.iter().any(filled(UiText::KeyReplacing)),
            "no KeyReplacing (round {round})\n{}",
            describe(&tree)
        );
        // Under the actions, Replace still offered.
        let replace = tree
            .iter()
            .find(|e| button(text(UiText::KeyReplace))(e))
            .cloned()
            .unwrap_or_else(|| {
                panic!(
                    "Replace still offered (round {round})\n{}\n{}",
                    describe(&tree),
                    log()
                )
            });
        let settled = window.extents_settled(&[&replace, &line], &log).await;
        let ((_, replace_y, _, replace_h), (_, line_y, _, _)) = (settled[0], settled[1]);
        assert!(
            line_y >= replace_y + replace_h,
            "the line under Replace: line at {line_y}, Replace {replace_y}+{replace_h}"
        );
        assert_eq!(
            lines_ending(&app.log(), REFUSED),
            round,
            "one refusal logged per press\n{}",
            app.log()
        );
        if round == 1 {
            // Shift+Tab from the line reaches the action pressed.
            hand.shift_tab();
            until_focused(&window, &replace, &log).await;
        }

        // 4. Nothing generated, written or sent.
        assert_eq!(key_files(home), keys, "no key file");
        assert!(records(home).is_empty(), "no record");
        let app_log = app.log();
        assert!(
            !app_log.contains("identity: replace running")
                && !app_log.contains("identity: replaced"),
            "no replacement begun\n{app_log}"
        );
        // The list read a while after the press: an add would have been
        // answered by now.
        tokio::time::sleep(Duration::from_secs(1)).await;
        let after = listed(&until_views(home, "the list", |_| true, &log).await);
        assert_eq!(
            after, before,
            "no administrative add, no identity listed beyond those"
        );
    }

    assert!(app.running(), "degraded, not gone: {}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
}
