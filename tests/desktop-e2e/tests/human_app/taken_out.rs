// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The take-out run of `design/2026-11-04-identities.md`'s acceptance
//! item 13 (§7, "Kept rows are not a held identity"), in the shipped
//! desktop client against the shipped daemon, driven as a screen reader
//! drives it, over AT-SPI: an added identity that no replaces or
//! pending-add record names and that is not the default holds rows;
//! something other than the client takes its endpoint out of the
//! configuration with an `admin.endpoints.remove`, its key file not
//! deleted; the client stops holding it at the next list that answers
//! and keeps its rows; the endpoint configured again with an
//! `admin.endpoints.add`, the identity is held again with those rows,
//! without a snackbar, and trusts no one.
//!
//! What this does NOT prove: the step-2 run and its variants (the old
//! identity of a replaces record), a list made to answer by a
//! reconnection (the list that answers here is the one the client reads
//! as the daemon's endpoint set changes), Android, a screen reader's own
//! reading.

use std::time::Duration;

use interweave_human_ui_model::{UiText, fill};
use interweave_local_client_api::{
    AdminCapability, AdminPort as _, EndpointAddChange, EndpointRemoveChange,
};
use interweave_transport_api::EndpointId;

use crate::a11y::{Bus, Element, Window};
use crate::common::{Home, PATIENCE, human};
use crate::display;
use crate::harness::AdminOpen as _;
use crate::harness::{self as app, until_lease_of, until_seeded};
use crate::identities_two::{contact_row, contacts_show, identities_show, seed_every_kind};
use crate::removing::{added, button, press, rows_under, text, total, window_up};
use crate::replacing_first::records;
use crate::turning_off::until_views;

/// Wait until the tree holds a Your identities row named `name` (`listed`)
/// or none does.
async fn until_row(
    window: &Window<'_>,
    name: &'static str,
    listed: bool,
    log: &dyn Fn() -> String,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let tree = window.read().await;
        if tree.iter().any(contact_row(name)) == listed {
            // A row drawn again a moment after it was read gone is not
            // gone: the page is read three more times over a second.
            let mut steady = true;
            if !listed {
                for _ in 0..3 {
                    tokio::time::sleep(Duration::from_millis(400)).await;
                    steady &= !window.read().await.iter().any(contact_row(name));
                }
            }
            if steady {
                return;
            }
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the row {name} never {} Your identities\n{}\n{}",
            if listed { "appeared on" } else { "left" },
            crate::a11y::describe(&tree),
            log()
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// The window on the Chats list, App options drawn: a page left open is
/// closed by its back arrow, and one the client already closed (a list
/// that answers without the identity ends its page) is not pressed.
async fn to_chats(window: &Window<'_>, log: &dyn Fn() -> String) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let tree = window.read().await;
        // App options stays drawn over a page, so the page's back arrow is
        // what says a page is open.
        let back = tree
            .iter()
            .find(|e| button(text(UiText::BackToConversations))(e));
        if back.is_none() && tree.iter().any(button(text(UiText::AppOptions))) {
            return;
        }
        if let Some(back) = back {
            window.activate(back, "click").await;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "never back on the conversations\n{}\n{}",
            crate::a11y::describe(&tree),
            log()
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// `id`'s alias as `admin.endpoints.list` answers it through the admin
/// binding's `endpoints_result`.
async fn alias_of(home: &Home, id: &EndpointId) -> String {
    let admin = home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    let list = admin
        .endpoints_result()
        .await
        .expect("admin.endpoints.list");
    list.endpoints
        .into_iter()
        .find(|r| &r.id == id)
        .expect("the identity listed")
        .alias
        .expect("an added identity has an alias")
}

/// Nothing in the tree names the identity: not by its alias nor by its
/// card's name.
fn assert_unnamed(tree: &[Element], names: &[&str], what: &str, log: &dyn Fn() -> String) {
    assert!(
        !tree
            .iter()
            .any(|e| names.iter().any(|n| e.name.contains(n))),
        "{what}: nothing names the identity\n{}\n{}",
        crate::a11y::describe(tree),
        log()
    );
}

/// The take-out run: B, added and holding every kind of row, has its
/// endpoint removed outside the app with its key file left in place;
/// the window stops listing it in Your identities, the switcher and the
/// switch, and the store keeps its rows; the endpoint added again, B is
/// listed again with its rows and no announcement, its contacts are
/// shown, and its Trust page shows no one trusted.
///
/// Mutation: `Roster::listed` keeping such an identity held makes the
/// first wait for B's row to leave Your identities run out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_identity_taken_out_from_outside_keeps_its_rows_unheld_and_returns_when_configured_again()
 {
    const CARD: &str = "Bea";
    let _focus = display::exclusive().await;
    let (home, mut daemon, b) = added().await;
    seed_every_kind(&home, &b, 0x5000, CARD);
    assert!(
        records(&home).is_empty(),
        "the premise: no replaces record names B"
    );
    let before = rows_under(&home, &b);
    assert!(total(&before) > 0, "the premise: B holds rows: {before:?}");
    let alias = alias_of(&home, &b).await;

    let bus = Bus::connect().await;
    let mut client = app::start(&home);
    let log = || format!("{}\n{}", client.log(), daemon.log());
    let window = window_up(&bus, &home, &b, &client, &log).await;
    until_seeded(&home.binding(), &human(), &client).await;
    identities_show(&window, &["Bea"], &[], &log).await;
    to_chats(&window, &log).await;

    // The take-out: B is not the default, so the daemon removes it; its
    // key file stays.
    let admin = home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    assert!(
        !until_views(
            &home,
            "B listed",
            |v| v.iter().any(|r| r.endpoint == b),
            &log
        )
        .await
        .iter()
        .any(|r| r.endpoint == b && r.default),
        "the premise: B is not the default"
    );
    let change = admin
        .remove_endpoint(b.clone())
        .await
        .expect("admin.endpoints.remove");
    assert!(
        matches!(change, EndpointRemoveChange::Removed { .. }),
        "removed: {change:?}"
    );
    drop(admin);
    until_views(
        &home,
        "B unlisted",
        |v| v.iter().all(|r| r.endpoint != b),
        &log,
    )
    .await;
    assert!(
        interweave_human_store::identity_key::key_path(&home.paths, &b).exists(),
        "the premise: B's key file is left in place"
    );

    // The next list that answers: B is no longer held, its rows are.
    // Which list that is the client does not promise: the one Your
    // identities' opening reads, or one owed earlier (the opening above,
    // a session's start) that answers only after the take-out. Before
    // the menu is pressed, that earlier one leaves one identity held, so
    // the menu names Your card and no identity at all (identities §4);
    // either reading shows B unheld, and a B kept held keeps the menu on
    // Your identities with B's row on it.
    until_lease_of(&home.binding(), &b, false, &client).await;
    press(
        &window,
        "App options",
        button(text(UiText::AppOptions)),
        &log,
    )
    .await;
    let identities = |e: &Element| e.name == text(UiText::IdentitiesTitle) && !e.actions.is_empty();
    let card = |e: &Element| e.name == text(UiText::OwnCardTitle) && !e.actions.is_empty();
    let entry = window
        .until(
            "Your identities or Your card in App options",
            |e: &Element| identities(e) || card(e),
            &log,
        )
        .await;
    // Pressed either way, so that the menu closes as a person's choice
    // closes it; Your card's editor is left by its back arrow below.
    window.activate(&entry, "click").await;
    if identities(&entry) {
        window
            .until(
                "the first identity's row",
                |e: &Element| e.role == "button" && e.name.contains("human"),
                &log,
            )
            .await;
        until_row(&window, CARD, false, &log).await;
    }
    assert_unnamed(
        &window.read().await,
        &[CARD, &alias],
        "Your identities, or Your card",
        &log,
    );
    assert_eq!(
        rows_under(&home, &b),
        before,
        "B's rows are still in the store"
    );
    to_chats(&window, &log).await;
    // The switch and the switcher: one identity is held, so neither names
    // B; where the switch is drawn its switcher is opened and read.
    let tree = window.read().await;
    if let Some(switch) = tree
        .iter()
        .find(|e| e.role == "button" && e.name.contains("Switch identity"))
    {
        window.activate(switch, "click").await;
        window
            .until("the switcher", |e: &Element| e.role.contains("radio"), &log)
            .await;
    }
    assert_unnamed(&window.read().await, &[CARD, &alias], "the switch", &log);

    // Configured again, with the kept key file's name, the alias read
    // before the take-out and the client kind.
    let mut said = window.announcements().await;
    let admin = home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    let change = admin
        .add_endpoint(
            interweave_profile_config::endpoint_key::key_file_name(&b),
            alias.clone(),
            vec!["human-client".to_owned()],
        )
        .await
        .expect("admin.endpoints.add");
    assert_eq!(change, EndpointAddChange::Added(b.clone()), "added again");
    drop(admin);
    // With one identity held the menu has no Your identities to open, so
    // the next list that answers is a reconnection's: the daemon is
    // restarted and the client's sessions become ready again.
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
    daemon = home.start(&[]);
    daemon.serving(&home).await;
    let log = || format!("{}\n{}", client.log(), daemon.log());
    until_lease_of(&home.binding(), &b, true, &client).await;
    identities_show(&window, &[CARD, "human"], &[], &log).await;
    to_chats(&window, &log).await;
    let heard = said
        .within_apart_from_connectivity(Duration::from_secs(2))
        .await;
    // The restart's own "Reconnecting" is announced; a snackbar about the
    // identity (its return, an Undo, a refusal) would name it.
    assert!(
        heard
            .iter()
            .all(|said| !said.contains(CARD) && !said.contains(alias.as_str())),
        "no snackbar names the identity: {heard:?}"
    );
    assert_eq!(rows_under(&home, &b), before, "B's rows, all of them");

    // Listed again with its conversations, contacts and card.
    // The row reads by the card's name (Bea), not by the alias `switch_to` looks for.
    press(
        &window,
        "the identity switch",
        |e: &Element| e.role == "button" && e.name.contains("Switch identity"),
        &log,
    )
    .await;
    press(
        &window,
        "the switcher's row for Bea",
        |e: &Element| e.role.contains("radio") && e.name == CARD,
        &log,
    )
    .await;
    window
        .until(
            "the switch, naming Bea",
            |e: &Element| {
                e.role == "button" && e.name.contains("Switch identity") && e.name.contains(CARD)
            },
            &log,
        )
        .await;
    // The seed makes two direct conversations, each with a peer made
    // fresh (a pending send to one, an unread and a kept message from the
    // other), so their titles are not known here: the row read is the one
    // that carries the received messages, by its one unread.
    let unread = fill(text(UiText::UnreadCount), &[("count", "1")]);
    window
        .until(
            "B's conversation with its unread message on Chats",
            |e: &Element| {
                e.role == "list item"
                    && e.description.contains(text(UiText::DirectConversation))
                    && e.description.contains(&unread)
            },
            &log,
        )
        .await;
    contacts_show(&window, "Kit", "Ada", &log).await;
    press(
        &window,
        "App options",
        button(text(UiText::AppOptions)),
        &log,
    )
    .await;
    press(
        &window,
        "the app's Trust entry",
        button(text(UiText::TrustHeading)),
        &log,
    )
    .await;
    window
        .until(
            "no one trusted",
            |e: &Element| e.name == text(UiText::NoTrustedPeer),
            &log,
        )
        .await;
    assert!(client.running(), "{}", client.report());
    assert!(client.terminate().success(), "{}", client.log());
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}
