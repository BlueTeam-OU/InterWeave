// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Turn off the first identity in the shipped client against the shipped
//! daemon (design/2026-11-04-identities.md acceptance 14, the exit gate;
//! `human-client-ui.md` §13's turning-off bullet; cards §5.2; ADR-0061
//! decision 7, ADR-0067 decision 5), driven as a screen reader drives it,
//! over AT-SPI: the profile of `e2e::identities` -- the first identity
//! and one added, both with keys the desktop opens -- the added one made
//! the default through its page, then the first turned off from its own
//! page, the daemon restarted on the composed profile, and the first
//! turned on again.
//!
//! What this does NOT prove: the first's conversations and contacts read
//! while it is off, and a message its composer refuses (the headless
//! `apps/human-desktop/tests/removing.rs` holds the composer's refusal);
//! a Turn off refused or lost by the daemon (app-core's
//! `tests/turn_off.rs`); Android's Turn off.

use std::time::Duration;

use interweave_human_ui_model::UiText;
use interweave_ipc_client::IpcAdmin;
use interweave_local_client_api::{
    AdminCapability, AdminPort as _, EndpointAdminView, EndpointTrustView, TrustDirection,
};
use interweave_test_support::e2e::identities::{ADDED_ALIAS, TwoIdentities};
use interweave_transport_api::{EndpointId, TransportError};

use crate::a11y::{Bus, Element, Window, describe};
use crate::common::{Home, PATIENCE};
use crate::display;
use crate::harness::AdminOpen as _;
use crate::harness::{self as human_app, until_lease_of, until_seeded};
use crate::removing::{
    button, named, open_overflow, open_row, press, text, until_default, window_up,
};

/// `IdentityUnavailable`'s English after the name: how a row reads an
/// identity listed as off.
const OFF: &str = "cannot send or receive right now.";

/// The daemon's endpoint list, read on one admin port the wait holds,
/// reopened when its daemon went away, until `done` holds.
pub(crate) async fn until_views(
    home: &Home,
    what: &str,
    done: impl Fn(&[EndpointAdminView]) -> bool,
    log: &dyn Fn() -> String,
) -> Vec<EndpointAdminView> {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut port: Option<IpcAdmin> = None;
    let mut last = Vec::new();
    loop {
        let admin = match port.take() {
            Some(admin) => admin,
            None => {
                home.binding()
                    .admin_port(&[AdminCapability::Endpoints])
                    .await
            }
        };
        match admin.leases().await {
            Ok(views) if done(&views) => return views,
            Ok(views) => {
                last = views;
                port = Some(admin);
            }
            Err(TransportError::BackendUnavailable | TransportError::ShuttingDown) => {}
            Err(e) => panic!("admin.endpoints.list: {e:?}\n{}", log()),
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "never: {what}; the list reads {last:?}\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// `id`'s row in `views`.
pub(crate) fn view<'v>(views: &'v [EndpointAdminView], id: &EndpointId) -> &'v EndpointAdminView {
    views
        .iter()
        .find(|v| &v.endpoint == id)
        .unwrap_or_else(|| panic!("{} listed: {views:?}", id.as_str()))
}

/// `id`'s own trusted set, both directions, as `admin.trust.list` reads it.
async fn trusted(home: &Home, id: &EndpointId) -> [EndpointTrustView; 2] {
    let admin = home.binding().admin_port(&[AdminCapability::Trust]).await;
    let mut sets = Vec::new();
    for direction in [TrustDirection::Inbound, TrustDirection::Outbound] {
        sets.push(
            admin
                .endpoint_trust(id.clone(), direction)
                .await
                .unwrap_or_else(|e| panic!("admin.trust.list {direction:?}: {e:?}")),
        );
    }
    sets.try_into().expect("two directions")
}

/// The Your identities rows, read once the first identity's row, named
/// `first`, is drawn: the first's and the added one's.
async fn rows(window: &Window<'_>, first: &str, log: &dyn Fn() -> String) -> (Element, Element) {
    let first_row = window
        .until(
            "the first identity's row",
            |e: &Element| e.role == "button" && e.name == first,
            log,
        )
        .await;
    let tree = window.read().await;
    let added_row = tree
        .iter()
        .find(|e| e.role == "button" && e.name == ADDED_ALIAS)
        .unwrap_or_else(|| panic!("the added identity's row\n{}", describe(&tree)))
        .clone();
    (first_row, added_row)
}

/// Acceptance 14 and §13's bullet, against the shipped daemon. With both
/// identities on and the added one made the default on its page, the
/// first identity's overflow offers Turn off and no Remove; Turn off says
/// `ConfirmIdentityOff`, and the daemon lists the first disabled and
/// unleased while the added one stays leased; Your identities lists the
/// first as off and the added one not. The daemon, restarted on the
/// composed profile, serves with the authored entry disabled and the
/// added one leased again, the default kept. The first's overflow then
/// offers Turn on, neither Turn off nor Remove; Turn on says
/// `ConfirmIdentityOn`, the daemon lists it enabled and leased again,
/// and its trusted set, both directions, is the one it held before.
/// Mutation seen to fail it: the turn-off item's key not mapped to its
/// intent (`ui-slint`'s `TURN_OFF_ITEM` arm removed) -- the press asks
/// nothing and `ConfirmIdentityOff` never shows.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn turn_off_the_first_identity_once_another_is_on() {
    let _focus = display::exclusive().await;
    let mut world = TwoIdentities::start().await;
    let (first, added) = (world.first.clone(), world.added.clone());
    let bus = Bus::connect().await;
    let mut app = human_app::start(&world.a);
    let log_of = |app: &crate::harness::App, world: &TwoIdentities| {
        format!("desktop:\n{}\n{}", app.log(), world.logs())
    };
    let window = window_up(&bus, &world.a, &added, &app, &|| log_of(&app, &world)).await;
    let binding = world.a.binding();
    until_seeded(&binding, &first, &app).await;

    // 1. The added identity made the default through its page.
    let log = || log_of(&app, &world);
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

    // 2. The first identity's trusted set before.
    let before = trusted(&world.a, &first).await;
    assert!(
        before.iter().all(|set| !set.allowed.is_empty()),
        "the premise: the first identity trusts B both ways; peers allowed, \
         inbound then outbound: {:?}",
        before.each_ref().map(|set| set.allowed.len())
    );

    // 3. The first identity's page: Turn off offered, Remove not.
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
    assert!(
        !first_row.description.contains(OFF),
        "the premise: the first is not listed as off: {first_row:?}"
    );
    let first_name = first_row.name.clone();
    window.activate(&first_row, "click").await;
    open_overflow(&window, UiText::TurnOffIdentity, &log).await;
    let tree = window.read().await;
    assert!(
        tree.iter().any(named(text(UiText::TurnOffIdentity)))
            && !tree.iter().any(named(text(UiText::RemoveIdentity))),
        "Turn off and no Remove on the first identity\n{}",
        describe(&tree)
    );
    press(
        &window,
        "Turn off this identity",
        named(text(UiText::TurnOffIdentity)),
        &log,
    )
    .await;
    window
        .until(
            "ConfirmIdentityOff",
            |e: &Element| e.name.ends_with("\u{2069} is now turned off"),
            &log,
        )
        .await;

    // 4. The daemon: the first disabled, its lease gone; the added one,
    // read at the same moment, still enabled and leased.
    until_lease_of(&binding, &first, false, &app).await;
    let views = until_views(
        &world.a,
        "the first disabled",
        |v| !view(v, &first).enabled,
        &log,
    )
    .await;
    assert!(view(&views, &first).lease.is_none(), "{views:?}");
    let other = view(&views, &added);
    assert!(other.enabled && other.lease.is_some(), "{views:?}");
    // The window: the first listed as off, the added one not.
    press(
        &window,
        "back",
        button(text(UiText::BackToIdentities)),
        &log,
    )
    .await;
    let (first_row, added_row) = rows(&window, &first_name, &log).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut first_row = first_row;
    while !first_row.description.contains(OFF) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the first never listed as off: {first_row:?}\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
        first_row = rows(&window, &first_name, &log).await.0;
    }
    assert!(!added_row.description.contains(OFF), "{added_row:?}");

    // 5. The composed-profile check: the daemon restarted serves with the
    // authored entry disabled and the added one leased again.
    assert!(
        world.a_daemon.terminate().await.success(),
        "{}",
        world.a_daemon.log()
    );
    world.a_daemon = world.a.start(&[]);
    world.a_daemon.serving(&world.a).await;
    let log = || log_of(&app, &world);
    until_lease_of(&binding, &added, true, &app).await;
    let views = until_views(&world.a, "the list after the restart", |_| true, &log).await;
    let off = view(&views, &first);
    assert!(
        !off.enabled && off.persisted && off.lease.is_none(),
        "the authored entry disabled: {views:?}"
    );
    let on = view(&views, &added);
    assert!(on.enabled && on.default && on.lease.is_some(), "{views:?}");

    // 6. Turn on from the first identity's page.
    let (first_row, _) = rows(&window, &first_name, &log).await;
    assert!(first_row.description.contains(OFF), "{first_row:?}");
    window.activate(&first_row, "click").await;
    open_overflow(&window, UiText::TurnOnIdentity, &log).await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(named(text(UiText::TurnOffIdentity)))
            && !tree.iter().any(named(text(UiText::RemoveIdentity))),
        "Turn on alone of the three\n{}",
        describe(&tree)
    );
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
    until_lease_of(&binding, &first, true, &app).await;
    let views = until_views(
        &world.a,
        "the first enabled",
        |v| view(v, &first).enabled,
        &log,
    )
    .await;
    assert!(view(&views, &first).lease.is_some(), "{views:?}");
    assert_eq!(
        trusted(&world.a, &first).await,
        before,
        "the first identity's trusted set unchanged"
    );

    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    assert!(
        world.a_daemon.terminate().await.success(),
        "{}",
        world.a_daemon.log()
    );
}
