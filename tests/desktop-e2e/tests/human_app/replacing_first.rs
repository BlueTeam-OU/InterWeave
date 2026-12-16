// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Replace the first identity in the shipped client against the shipped
//! daemon (ADR-0067 decision 5, A 2026-12-03 and 2026-12-04;
//! `architecture/clients/human/STATE.md`'s replacement paragraph;
//! design/2026-10-24-identity-key.md §5.1 to §5.4 and acceptance 22, 23
//! and 46), driven as a screen reader drives it, over AT-SPI: a profile
//! holding the first identity alone, its card written and its key file
//! at `endpoint-keys/` absent -- acceptance 11's lost-key state, the
//! shipped example naming a key file nothing wrote -- so its page, the
//! one Your card opens, offers Replace. Replace confirmed: the daemon
//! lists the first identity disabled and never removed, a new identity
//! enabled and the default, and the window is on the new identity's
//! page, `KeyReplaced` focused. The client started again shows
//! `KeyReplacedBy` on the first identity's page with no Replace and no
//! Finish replacing, and Turn on turns it on. The page scrolls: a control
//! below its view is not in the accessible tree until a Tab brings it in,
//! so the case Tabs to what it reads and Tabs the whole page round for
//! what must be absent.
//!
//! A finished replacement whose new identity the daemon's list lacks
//! (acceptance 47 (d), (e) and (f)) starts from this run and is
//! `replaced_lacking.rs`'s.
//!
//! What this does NOT prove: a cut between the turning off and the
//! record's second mark, or before the turning off (46 g and h,
//! acceptance 24's first-identity cuts): they need a seam the shipped
//! binary does not have (`tools/checks/check_shipped_test_hooks.sh`), and
//! run only in app-core's child-process cut test
//! (`crates/human/app-core/tests/replacing.rs`,
//! `a_cut_after_each_point_leaves_what_the_next_start_reads`); a turning
//! off the daemon refuses or loses (app-core's
//! `a_turning_off_refused_or_not_known_leaves_it_unfinished_and_unmarked`);
//! the first identity turned off and on by another client while the
//! window is closed (46 f); a screen reader on Android, and Android, whose roster does not
//! replace the first identity; `KeyReplaceChannels` (42), built and not
//! run here (ui-slint's
//! `the_replace_dialog_says_the_new_identity_joins_none_of_the_old_ones_channels`);
//! and `KeyReplaceRefused` (44) beyond its first run: the store degraded
//! is run against the shipped pair in `replacing_refused.rs`
//! (`replace_on_a_degraded_store_is_refused_before_step_one`), and the
//! other causes need seams the shipped binary does not have, so their
//! runs are app-core's (`a_refusal_names_the_action_refused` in
//! `crates/human/app-core/tests/replacing.rs`), ui-model's and
//! ui-slint's (`crates/human/ui-slint/tests/replacing.rs`), and the
//! desktop's headless window over app-core's scripted device
//! (`apps/human-desktop/tests/replacing.rs`): the records unreadable,
//! another replacement running and a press sent to the client directly;
//! not a screen reader, nor the new identity of a kept record pressed
//! through a seam.

use std::time::Duration;

use interweave_human_store::identity_key;
use interweave_human_store::{HumanStore, OwnCard, StoreOptions};
use interweave_human_ui_model::UiText;
use interweave_transport_api::EndpointId;

use crate::a11y::{Bus, Element, Window, describe};
use crate::common::{Daemon, Home, PATIENCE, example, free_port, human, stranger};
use crate::display;
use crate::harness::{self as human_app, App, until_lease_of};
use crate::removing::{button, named, open_overflow, press, text};
use crate::turning_off::{until_views, view};
use crate::world::app_conn;

/// The first identity's card name.
pub(crate) const NAME: &str = "Ada";

/// `IdentityUnavailable`'s English after the name: how a row reads an
/// identity listed as off.
pub(crate) const OFF: &str = "cannot send or receive right now.";

/// An element whose name is `t` with its `{placeholders}` filled: every
/// run of `t`'s own words between them is in the name, in order.
pub(crate) fn filled(t: UiText) -> impl Fn(&Element) -> bool {
    let runs: Vec<&'static str> = text(t)
        .split('{')
        .map(|part| part.split_once('}').map_or(part, |(_, rest)| rest))
        .filter(|run| !run.is_empty())
        .collect();
    assert!(!runs.is_empty(), "{t:?} has words of its own");
    move |e: &Element| {
        let mut from = 0;
        runs.iter().all(|run| match e.name[from..].find(run) {
            Some(at) => {
                from += at + run.len();
                true
            }
            None => false,
        })
    }
}

/// A profile with its daemon serving and the first identity alone: its
/// key file absent, its card named [`NAME`] in the human store. The
/// window is not started.
pub(crate) async fn first_alone() -> (Home, Daemon) {
    let home = Home::new("human-desktop");
    home.write_key();
    let listen = format!(
        "/ip4/127.0.0.1/tcp/{}",
        free_port(std::net::Ipv4Addr::LOCALHOST)
    );
    home.write_config(&example("human-desktop.yaml", &stranger(), &listen, None));
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;
    write_card(&home);
    (home, daemon)
}

/// The first identity's card, named [`NAME`], written in `home`'s human
/// store, its key file absent: the state whose page offers Replace.
pub(crate) fn write_card(home: &Home) {
    assert!(
        !identity_key::key_path(&home.paths, &human()).exists(),
        "the premise: the first identity's key file is absent"
    );
    let mut store = HumanStore::open_profile(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
        &human(),
        StoreOptions::default(),
    )
    .expect("the app's store");
    store
        .set_own_card(
            &OwnCard {
                endpoint: human(),
                name: NAME.to_owned(),
                surname: None,
                photo: None,
                person_saved: true,
            },
            crate::world::wall_ms(),
        )
        .expect("its card");
}

/// The window of `app`, given the display's focus.
pub(crate) async fn window_of<'b>(bus: &'b Bus, app: &App, log: &dyn Fn() -> String) -> Window<'b> {
    let pid = app.child.id();
    let window = bus.window_of(pid, || app.log()).await;
    display::focus(pid, log).await;
    window
}

/// Wait until `element` holds the keyboard focus.
pub(crate) async fn until_focused(
    window: &Window<'_>,
    element: &Element,
    log: &dyn Fn() -> String,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while window.focused_now(element).await != Some(true) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "never focused: {element:?}\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// More Tabs than a page holds stops.
pub(crate) const MOST_TABS: usize = 40;

/// The control `found`, Tab pressed until the tree holds it: a control
/// below the page's scrolled view is clipped, and the tree leaves out
/// what is clipped until focus scrolls it in, as a person's Tab does.
pub(crate) async fn tab_to(
    window: &Window<'_>,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) -> Element {
    for _ in 0..MOST_TABS {
        if let Some(e) = window.read().await.into_iter().find(|e| found(e)) {
            return e;
        }
        display::tab();
        // The key's turn handled before the tree is read again.
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    let tree = window.read().await;
    panic!(
        "{MOST_TABS} Tabs never reached the control\n{}\n{}",
        describe(&tree),
        log()
    );
}

/// The store's replacement records, old, new and the second mark, read
/// read-only while the app runs.
pub(crate) fn records(home: &Home) -> Vec<(String, String, bool)> {
    let conn = app_conn(home);
    let mut stmt = conn
        .prepare("SELECT old_endpoint_id, new_endpoint_id, turned_off FROM replaces")
        .expect("prepare");
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? == 1)))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows")
}

/// Acceptance 46 (k)'s run, from the window just started over
/// [`first_alone`]'s profile to the new identity's page: Your card opens
/// the first identity's page, its key missing, Replace opens the dialog,
/// which reads `KeyReplaceTurnsOff`, and the dialog's Replace ends on the
/// new identity's page, `KeyReplaced` focused. The daemon then lists the
/// first identity disabled and unleased, still listed, and the new one
/// enabled, the default and leased, its key sealed; the store's record
/// names both with its second mark set. The new identity is returned.
pub(crate) async fn replace_first(
    home: &Home,
    app: &App,
    window: &Window<'_>,
    log: &dyn Fn() -> String,
) -> EndpointId {
    let binding = home.binding();
    // 1. Your card: the first identity's page, its key missing, Replace.
    press(window, "App options", button(text(UiText::AppOptions)), log).await;
    press(window, "Your card", named(text(UiText::OwnCardTitle)), log).await;
    window
        .until("KeyMissing", named(text(UiText::KeyMissing)), log)
        .await;
    let replace = tab_to(window, button(text(UiText::KeyReplace)), log).await;
    window.activate(&replace, "click").await;

    // 2. The dialog says the first identity is then turned off.
    window
        .until(
            "KeyReplaceTurnsOff",
            filled(UiText::KeyReplaceTurnsOff),
            log,
        )
        .await;
    press(
        window,
        "the dialog's Replace",
        button(text(UiText::KeyReplaceConfirm)),
        log,
    )
    .await;

    // 3. The new identity's page, KeyReplaced focused.
    let line = window
        .until("KeyReplaced", filled(UiText::KeyReplaced), log)
        .await;
    until_focused(window, &line, log).await;

    // 4. The daemon: the first disabled, still listed, its lease gone; the
    // new one enabled, the default, leased.
    let views = until_views(
        home,
        "the first disabled, another the default",
        |v| {
            v.iter().any(|r| r.endpoint == human() && !r.enabled)
                && v.iter().any(|r| r.endpoint != human() && r.default)
        },
        log,
    )
    .await;
    let new: EndpointId = views
        .iter()
        .find(|r| r.default)
        .map(|r| r.endpoint.clone())
        .expect("a default");
    assert!(view(&views, &new).enabled, "{views:?}");
    until_lease_of(&binding, &human(), false, app).await;
    until_lease_of(&binding, &new, true, app).await;
    assert!(
        identity_key::key_path(&home.paths, &new).exists(),
        "the new key sealed"
    );
    assert_eq!(
        records(home),
        [(human().as_str().to_owned(), new.as_str().to_owned(), true)],
        "the record, its second mark set"
    );
    new
}

/// ADR-0067 decision 5 (A 2026-12-03) and acceptance 22, 23 and 46 (d)
/// and (k), against the shipped daemon. The first identity held alone:
/// Your card opens its page, which reads `KeyMissing` and offers Replace;
/// the dialog reads `KeyReplaceTurnsOff`; Replace ends on the new
/// identity's page with `KeyReplaced` focused. The daemon lists the first
/// identity disabled and unleased, still listed, and the new one enabled,
/// the default and leased; the store's record names both with its second
/// mark set. The client started again: the first identity's row reads
/// off, its page `KeyReplacedBy` with no Replace and no Finish replacing,
/// its overflow Turn on, which turns it on, leased again, the record
/// kept. Mutation seen to fail it: the desktop's roster built without
/// `replacing_first` (`apps/human-desktop/src/ipc.rs`) -- the Replace is
/// refused and `KeyReplaced` never shows.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn replacing_the_first_identity_turns_it_off_and_turn_on_brings_it_back() {
    let _focus = display::exclusive().await;
    let (home, mut daemon) = first_alone().await;
    let binding = home.binding();
    let bus = Bus::connect().await;
    let mut app = human_app::start(&home);
    let log = || format!("desktop:\n{}\n{}", app.log(), daemon.log());
    until_lease_of(&binding, &human(), true, &app).await;
    let window = window_of(&bus, &app, &log).await;

    let new = replace_first(&home, &app, &window, &log).await;

    // 5. The client started again.
    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    let mut app = human_app::start(&home);
    let log = || format!("desktop:\n{}\n{}", app.log(), daemon.log());
    until_lease_of(&binding, &new, true, &app).await;
    let window = window_of(&bus, &app, &log).await;
    press(
        &window,
        "App options",
        button(text(UiText::AppOptions)),
        &log,
    )
    .await;
    press(
        &window,
        "Your identities",
        named(text(UiText::IdentitiesTitle)),
        &log,
    )
    .await;
    let first_row = window
        .until(
            "the first identity's row, off",
            |e: &Element| e.role == "button" && e.name == NAME && e.description.contains(OFF),
            &log,
        )
        .await;
    window.activate(&first_row, "click").await;
    tab_to(&window, filled(UiText::KeyReplacedBy), &log).await;
    // Tab through the page to its end and round again, so nothing below
    // the scrolled view is missed: no Replace and no Finish replacing.
    for _ in 0..MOST_TABS {
        let tree = window.read().await;
        assert!(
            !tree.iter().any(named(text(UiText::KeyReplace)))
                && !tree.iter().any(named(text(UiText::KeyReplaceFinish))),
            "no Replace and no Finish replacing\n{}",
            describe(&tree)
        );
        display::tab();
        tokio::time::sleep(Duration::from_millis(150)).await;
    }

    // 6. Turn on.
    open_overflow(&window, UiText::TurnOnIdentity, &log).await;
    press(
        &window,
        "Turn on this identity",
        named(text(UiText::TurnOnIdentity)),
        &log,
    )
    .await;
    window
        .until(
            "ConfirmIdentityOn",
            |e: &Element| e.name.ends_with("\u{2069} is now turned on"),
            &log,
        )
        .await;
    until_lease_of(&binding, &human(), true, &app).await;
    let views = until_views(
        &home,
        "the first enabled",
        |v| v.iter().any(|r| r.endpoint == human() && r.enabled),
        &log,
    )
    .await;
    assert!(view(&views, &new).default, "the default kept: {views:?}");
    assert_eq!(
        records(&home),
        [(human().as_str().to_owned(), new.as_str().to_owned(), true)],
        "the record kept"
    );

    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}
