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
//! The list that stops holding it is whichever answers first after the
//! take-out: one Your identities' opening asks for, or one asked earlier
//! (that opening, a session's start) still running; the client promises
//! no order among them, so the case waits for its result, App options
//! naming Your card. The return's list is a reconnection's: the daemon
//! is restarted.
//!
//! What this does NOT prove: the step-2 run and its variants (the old
//! identity of a replaces record), Android, a screen reader's own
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
use crate::identities_two::{contacts_show, identities_show, seed_every_kind};
use crate::removing::{added, button, press, rows_under, text, total, window_up};
use crate::replacing_first::records;
use crate::turning_off::until_views;

/// The window on the Chats list, App options drawn: a page left open is
/// closed by its back arrow, and one the client already closed (a list
/// that answers without the identity ends its page) is not pressed.
async fn to_chats(window: &Window<'_>, log: &dyn Fn() -> String) {
    to_chats_checked(window, &|_| {}, log).await;
}

/// [`to_chats`], holding every tree it reads to `check` first.
async fn to_chats_checked(
    window: &Window<'_>,
    check: &dyn Fn(&[Element]),
    log: &dyn Fn() -> String,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let tree = window.read().await;
        check(&tree);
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

/// Whether an element says an identity is not hidden, in either of the
/// line's two wordings (`IdentityNotHidden` names the identity, twice;
/// `IdentityNotHiddenOne` does not), in its name or its description:
/// every piece of the wording between its `{identity}` places is in the
/// text, in order, whatever name fills them.
fn says_not_hidden(e: &Element) -> bool {
    [UiText::IdentityNotHidden, UiText::IdentityNotHiddenOne]
        .into_iter()
        .any(|key| {
            [&e.name, &e.description]
                .into_iter()
                .any(|s| fills(text(key), s))
        })
}

/// Whether `s` holds `template`'s fixed pieces (the text between its
/// `{identity}` places) in order, as a filled template does.
fn fills(template: &str, s: &str) -> bool {
    let mut rest = s;
    for piece in template.split("{identity}").filter(|p| !p.is_empty()) {
        let Some(at) = rest.find(piece) else {
            return false;
        };
        rest = &rest[at + piece.len()..];
    }
    true
}

/// Fails the run on a tree in which a row says an identity is not
/// hidden.
fn no_not_hidden(tree: &[Element], log: &dyn Fn() -> String) {
    if let Some(said) = tree.iter().find(|e| says_not_hidden(e)) {
        panic!(
            "a row read IdentityNotHidden before the list: {:?}\n{}",
            said.name,
            log()
        );
    }
}

/// App options until its one entry names Your card, which it does with
/// one identity held and Your identities with two (cards §4; ui-slint's
/// `the_menu_reads_your_identities_with_two_and_your_card_with_one`).
/// Each round that finds Your identities opens it, which asks for a
/// list, and goes back to Chats; the round that finds Your card presses
/// it, closing the menu as a person's choice does, and leaves its editor
/// by the back arrow. Which entry it was is decided from the read
/// before the press: a list that ends the hold between the read and the
/// press opens Your card on a round counted as Your identities, which
/// goes back to Chats, and the next round reads Your card.
///
/// The trees a round reads itself and through `to_chats_checked` --
/// after the menu entry is pressed, with Your identities or Your card
/// open, until the window is back on Chats -- are held to
/// [`says_not_hidden`]: from the take-out until the list that ends the
/// hold, no identity's row reads `IdentityNotHidden` (identities
/// acceptance 13). The reads inside `press` and `Window::until`, of
/// Chats with App options and its menu, are not. A state shown between
/// two reads is not seen, so a pass shows only that no read found it.
async fn until_one_held(window: &Window<'_>, log: &dyn Fn() -> String) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let entry = |e: &Element| {
        !e.actions.is_empty()
            && (e.name == text(UiText::IdentitiesTitle) || e.name == text(UiText::OwnCardTitle))
    };
    loop {
        press(window, "App options", button(text(UiText::AppOptions)), log).await;
        let found = window
            .until("Your identities or Your card in App options", entry, log)
            .await;
        window.activate(&found, "click").await;
        // The press closes the menu; what it opened, if it is still
        // open, is left by to_chats.
        loop {
            let tree = window.read().await;
            no_not_hidden(&tree, log);
            if !tree.iter().any(entry) {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "App options' menu never closed\n{}",
                log()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let card = found.name == text(UiText::OwnCardTitle);
        to_chats_checked(window, &|tree| no_not_hidden(tree, log), log).await;
        if card {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "App options never named Your card: B is still held\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// The take-out run: B, added and holding every kind of row, has its
/// endpoint removed outside the app with its key file left in place;
/// the window stops naming identities (App options names Your card),
/// the switcher and the switch name no B, and the store keeps its rows;
/// the endpoint added again, B is listed again with its rows and no
/// announcement, its contacts are shown, and its Trust page shows no
/// one trusted.
///
/// Mutation: `Roster::listed` keeping such an identity held makes the
/// wait for App options to name Your card run out.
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
    until_lease_of(&home.binding(), &b, false, &client).await;
    until_one_held(&window, &log).await;
    assert_unnamed(&window.read().await, &[CARD, &alias], "Chats", &log);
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

#[cfg(test)]
mod tests {
    use interweave_human_ui_model::{UiText, fill};

    use super::{fills, text};

    /// The row's two wordings as the model fills them (the name isolated,
    /// `IdentityNotHidden` naming it twice) are found; another state's
    /// line naming the same identity is not.
    #[test]
    fn the_not_hidden_wordings_are_found_as_drawn() {
        let named = fill(
            text(UiText::IdentityNotHidden),
            &[("identity", "\u{2068}Bea\u{2069}")],
        );
        assert!(fills(text(UiText::IdentityNotHidden), &named), "{named:?}");
        assert!(fills(
            text(UiText::IdentityNotHiddenOne),
            text(UiText::IdentityNotHiddenOne)
        ));
        let other = fill(
            text(UiText::IdentityUnavailable),
            &[("identity", "\u{2068}Bea\u{2069}")],
        );
        assert!(!fills(text(UiText::IdentityNotHidden), &other), "{other:?}");
        assert!(
            !fills(text(UiText::IdentityNotHiddenOne), &other),
            "{other:?}"
        );
    }
}
