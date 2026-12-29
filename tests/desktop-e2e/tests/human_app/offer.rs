// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The empty conversation's offer of a card in the shipped client
//! (design/2026-10-21-contact-cards.md section 5.3 and section 9 item 1's
//! row for the offer's Share a card holding focus as the offer
//! disappears), read and driven over AT-SPI as a screen reader reads the
//! window, the Tab a person's key through XTEST: B's route is a contact
//! of A's identity, written while the window is stopped, so its
//! conversation opens from the contact's page with nothing in it; Tab
//! reaches the offer's Share a card; B's daemon then delivers a message,
//! and focus lands on the conversation's header title, not in the
//! composer. A second case starts over a conversation whose card was
//! shared before the start: it shows no offer, its overflow still offers
//! Share a card (section 9 item 29 (c)). A third walks the share sheet
//! by keys: where focus opens, Enter closing it unsent, and its Tab order
//! (section 9 item 1's row "the share sheet opens").
//!
//! What this does NOT prove: the sheet's closes over an item that came
//! while it was up, an Undo bringing an item back, the Tab order around
//! the offer, and where it is drawn -- ui-slint's `tests/cards.rs` holds
//! each; Android, whose keyboard and `TalkBack` runs are its device
//! record's; a screen reader's own speech.

use std::time::Duration;

use interweave_human_ui_model::{UiText, fill, placeholder_en};

use crate::a11y::{Element, Window, describe};
use crate::common::{PATIENCE, human};
use crate::display;
use crate::harness::{self as app, until_lease, until_seeded};
use crate::world::{Peer, envelope, two_daemons};

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

/// `s` without the first-strong isolates a name is drawn in.
pub(crate) fn plain(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect()
}

/// Tab until the control `found` accepts holds the keyboard focus.
pub(crate) async fn tab_until_focused(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    for _ in 0..12 {
        if let Some(e) = window.read().await.into_iter().find(|e| found(e))
            && window.focused_now(&e).await == Some(true)
        {
            return;
        }
        display::tab();
        // The key's turn handled before the tree is read again.
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    panic!(
        "Tab never reached {what}\n{}\n{}",
        describe(&window.read().await),
        log()
    );
}

/// Wait until the control `found` accepts holds the keyboard focus.
pub(crate) async fn until_focused(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) -> Element {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let element = window.until(what, &found, log).await;
        if window.focused_now(&element).await == Some(true) {
            return element;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "focus never reached {what}\n{}\n{}",
            describe(&window.read().await),
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Section 9 item 1, "the offer's Share a card has focus and the offer
/// disappears": in the empty conversation with B, Tab to Share a card; B
/// sends a message; focus is on the header title, the composer's field
/// does not hold it (on the desktop, the on-screen keyboard's closing),
/// and the offer is gone. Mutation: the focus rule in ui-slint's
/// `render_share` removed (focus stays on no control the tree shows).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn focus_on_the_offer_lands_on_the_title_when_the_peer_writes() {
    let _focus = display::exclusive().await;
    let mut world = two_daemons().await;
    let b = world.b_peer.clone();
    crate::moving::seed(&world.a, &[("Ada", &[(b.clone(), human())])]);
    let bus = crate::a11y::Bus::connect().await;
    let mut client = app::start(&world.a);
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let log = || client.log();

    crate::moving::open_ada(&window, &log).await;
    let open = window
        .until(
            "the route's Open conversation",
            |e: &Element| e.role == "button" && e.name == text(UiText::OpenConversation),
            &log,
        )
        .await;
    window.activate(&open, "click").await;
    let offer = plain(&fill(text(UiText::ShareCardOffer), &[("title", "Ada")]));
    window
        .until(
            "the offer's line",
            |e: &Element| plain(&e.name) == offer,
            &log,
        )
        .await;
    let share = |e: &Element| e.role == "button" && e.name == text(UiText::ShareCard);
    tab_until_focused(&window, "the offer's Share a card", share, &log).await;

    let mut peer = Peer::new(&world.b);
    peer.until("B ready", || world.logs(), Peer::is_ready).await;
    peer.deliver(
        &world.a_peer,
        Some(human()),
        &envelope(71, "hello from B"),
        || world.logs(),
    )
    .await;
    let title = |e: &Element| plain(&e.name) == "Ada" && e.description == b.as_str();
    until_focused(&window, "the header title", title, &log).await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(|e| plain(&e.name) == offer),
        "the offer is gone:\n{}",
        describe(&tree)
    );
    let composer = tree
        .iter()
        .find(|e| e.role == "entry" && e.name == text(UiText::Composer))
        .expect("the composer");
    assert!(
        !window.focused(composer).await,
        "the composer's field holds no focus"
    );
    assert!(client.terminate().success(), "{}", client.log());
    assert!(
        world.a_daemon.terminate().await.success(),
        "{}",
        world.logs()
    );
    assert!(
        world.b_daemon.terminate().await.success(),
        "{}",
        world.logs()
    );
}

/// The share sheet, opened by keys alone from the conversation's
/// overflow: Tab to More options, Enter on it, Enter on its first item,
/// Share a card (the conversation has no item, so no Hide comes first).
pub(crate) async fn sheet_by_keys(window: &Window<'_>, log: &dyn Fn() -> String) {
    let more = |e: &Element| e.role == "button" && e.name == text(UiText::MoreOptions);
    tab_until_focused(window, "More options", more, log).await;
    display::Hand::new().key(display::RETURN);
    // Two controls read Share a card while the menu is open, the offer's
    // and the menu's: the one that holds focus is the menu's.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    'focused: loop {
        for e in window.read().await {
            if e.name == text(UiText::ShareCard)
                && !e.actions.is_empty()
                && window.focused_now(&e).await == Some(true)
            {
                break 'focused;
            }
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "focus never reached the overflow's Share a card\n{}\n{}",
            describe(&window.read().await),
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    display::Hand::new().key(display::RETURN);
}

/// `human`'s TEST-ONLY key written at filesystem custody where the app's
/// key source opens it, as `transportctl endpoint init` lays one out: a
/// card is signed by its endpoint's own key (ADR-0067), and without it the
/// sheet shows the key-unusable form (identity-key §4.3) instead.
pub(crate) fn install_human_key(home: &crate::common::Home) {
    use interweave_profile_config::endpoint_key;
    let (signing, id) = interweave_test_support::endpoint_keys::endpoint_keys("human");
    let public = signing.verifying_key().to_bytes();
    let header = endpoint_key::header_bytes(
        endpoint_key::Custody::FilesystemOnly,
        id.as_str().as_bytes(),
        &public,
    )
    .expect("a header");
    let line = endpoint_key::encode_record(&header, &signing.to_bytes());
    interweave_profile_config::create_private_exclusive_within(
        &interweave_human_store::identity_key::key_path(&home.paths, &id),
        line.as_bytes(),
        home.paths.boundary(),
    )
    .expect("installed");
}

/// A button of the sheet named `label`.
pub(crate) fn sheet_button(label: UiText) -> impl Fn(&Element) -> bool {
    move |e: &Element| e.role == "button" && e.name == text(label)
}

/// Section 9 item 1's row "the share sheet opens" (contact-cards §5.3,
/// "Focus when the sheet opens"), by keys through XTEST in the shipped
/// client: for an identity whose card was never saved the sheet opens on
/// Add your name; once saved (written while the app is stopped), it
/// opens on Cancel, so a second Enter closes it and nothing is sent --
/// the empty conversation still shows the offer, which an own card row
/// would replace -- and, opened again, Tab lands on Edit your card, then
/// on Share. What it does not prove: the forms over the payload limit,
/// which the shipped client's 49,152-byte limit never reaches with a
/// card's bounded photo (ui-slint's `tests/cards.rs` and app-core's hold
/// them); Edit your card's round trip (ui-slint's). Mutation (as run):
/// the sheet's opening on Share -- fails on "the sheet's Cancel".
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_share_sheet_opens_on_cancel_and_tabs_to_edit_then_share() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let b = world.b_peer.clone();
    crate::moving::seed(&world.a, &[("Bea", &[(b.clone(), human())])]);
    install_human_key(&world.a);
    let bus = crate::a11y::Bus::connect().await;
    let offer = plain(&fill(text(UiText::ShareCardOffer), &[("title", "Bea")]));

    // The card never saved: Add your name.
    {
        let mut client = app::start(&world.a);
        let binding = world.a.binding();
        until_lease(&binding, true, &client).await;
        until_seeded(&binding, &human(), &client).await;
        let pid = client.child.id();
        let window = bus.window_of(pid, || client.log()).await;
        display::focus(pid, &|| client.log()).await;
        let log = || client.log();
        open_from_contact(&window, "Bea", &log).await;
        window
            .until(
                "the offer's line",
                |e: &Element| plain(&e.name) == offer,
                &log,
            )
            .await;
        sheet_by_keys(&window, &log).await;
        until_focused(
            &window,
            "the sheet's Add your name",
            sheet_button(UiText::CreateCard),
            &log,
        )
        .await;
        let tree = window.read().await;
        assert!(
            !tree.iter().any(sheet_button(UiText::EditCard)),
            "no Edit your card without a name:\n{}",
            describe(&tree)
        );
        assert!(client.terminate().success(), "{}", client.log());
    }

    crate::channels::store_as(&world.a, &human())
        .set_own_card(
            &interweave_human_store::OwnCard {
                endpoint: human(),
                name: "Ann".to_owned(),
                surname: None,
                photo: None,
                person_saved: true,
            },
            crate::world::wall_ms(),
        )
        .expect("the own card");
    let mut client = app::start(&world.a);
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let log = || client.log();
    open_from_contact(&window, "Bea", &log).await;
    window
        .until(
            "the offer's line",
            |e: &Element| plain(&e.name) == offer,
            &log,
        )
        .await;
    sheet_by_keys(&window, &log).await;
    until_focused(
        &window,
        "the sheet's Cancel",
        sheet_button(UiText::Cancel),
        &log,
    )
    .await;
    display::Hand::new().key(display::RETURN);
    let more = |e: &Element| e.role == "button" && e.name == text(UiText::MoreOptions);
    until_focused(&window, "More options, the sheet closed", more, &log).await;
    // A share would have put its own card row in the offer's place.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let tree = window.read().await;
    assert!(
        tree.iter().any(|e| plain(&e.name) == offer),
        "nothing sent: the offer stands:\n{}",
        describe(&tree)
    );
    assert!(
        !tree.iter().any(sheet_button(UiText::ShareCardAction)),
        "the sheet is closed:\n{}",
        describe(&tree)
    );

    sheet_by_keys(&window, &log).await;
    until_focused(
        &window,
        "the sheet's Cancel, again",
        sheet_button(UiText::Cancel),
        &log,
    )
    .await;
    display::tab();
    until_focused(
        &window,
        "Edit your card, one Tab on",
        sheet_button(UiText::EditCard),
        &log,
    )
    .await;
    display::tab();
    until_focused(
        &window,
        "Share, two Tabs on",
        sheet_button(UiText::ShareCardAction),
        &log,
    )
    .await;
    assert!(client.terminate().success(), "{}", client.log());
}

/// The conversation of the contact named `name`, from App options,
/// Contacts, its row and its route's Open conversation (§6.3).
pub(crate) async fn open_from_contact(window: &Window<'_>, name: &str, log: &dyn Fn() -> String) {
    let press = |what: &'static str, found: Box<dyn Fn(&Element) -> bool>| async move {
        let control = window.until(what, found, log).await;
        window.activate(&control, "click").await;
    };
    press(
        "App options",
        Box::new(|e: &Element| e.role == "button" && e.name == text(UiText::AppOptions)),
    )
    .await;
    press(
        "Contacts",
        Box::new(|e: &Element| e.name == text(UiText::ContactsTitle) && !e.actions.is_empty()),
    )
    .await;
    let name = name.to_owned();
    press(
        "the contact's row",
        Box::new(move |e: &Element| e.role == "button" && plain(&e.name) == name),
    )
    .await;
    press(
        "the route's Open conversation",
        Box::new(|e: &Element| e.role == "button" && e.name == text(UiText::OpenConversation)),
    )
    .await;
}

/// Section 9 item 29 (c) (contact-cards at 6308ef978), from the start
/// on: the card was shared with Bea before this start -- the
/// conversation's `card_shared_at` written while the app is stopped, the
/// value an Accepted writes -- and nothing of it is held. Opened from
/// her contact's page it shows no offer, and its overflow still offers
/// Share a card. Cee, never shared, opened first the same way, shows the
/// offer: the control that a conversation opened so does show it.
/// What it does not prove: the share's own run to Accepted, which
/// app-core's facade tests and `CardShared` carry; the wait after Bea's
/// header is a time (a page is a local read), not an event the window
/// tells. Mutation: the start's `cards_shared` not applied (the offer
/// shows in Bea's).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_card_shared_before_the_start_leaves_no_offer_and_share_in_the_overflow() {
    let _focus = display::exclusive().await;
    let world = two_daemons().await;
    let (bea, cee) = (
        world.b_peer.clone(),
        interweave_test_support::e2e::stranger(),
    );
    crate::moving::seed(
        &world.a,
        &[
            ("Bea", &[(bea.clone(), human())]),
            ("Cee", &[(cee.clone(), human())]),
        ],
    );
    {
        let mut store = interweave_human_store::HumanStore::open_profile(
            &world.a.paths,
            &interweave_human_store::key_custody::FilesystemCustody,
            &human(),
            interweave_human_store::StoreOptions::default(),
        )
        .expect("the app's store");
        store
            .mark_card_shared(&bea, &human(), crate::world::wall_ms())
            .expect("card_shared_at written");
    }
    let bus = crate::a11y::Bus::connect().await;
    let mut client = app::start(&world.a);
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let log = || client.log();

    open_from_contact(&window, "Cee", &log).await;
    let offer = |name: &str| plain(&fill(text(UiText::ShareCardOffer), &[("title", name)]));
    let cee_offer = offer("Cee");
    window
        .until(
            "Cee's offer (control)",
            |e: &Element| plain(&e.name) == cee_offer,
            &log,
        )
        .await;

    open_from_contact(&window, "Bea", &log).await;
    let header = |e: &Element| plain(&e.name) == "Bea" && e.description == bea.as_str();
    window.until("Bea's header", header, &log).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let bea_offer = offer("Bea");
    let tree = window.read().await;
    assert!(
        !tree.iter().any(|e| plain(&e.name) == bea_offer),
        "no offer in Bea's:\n{}",
        describe(&tree)
    );
    let more = window
        .until(
            "the overflow",
            |e: &Element| e.role == "button" && e.name == text(UiText::MoreOptions),
            &log,
        )
        .await;
    window.activate(&more, "click").await;
    window
        .until(
            "the overflow's Share a card",
            |e: &Element| e.name == text(UiText::ShareCard) && !e.actions.is_empty(),
            &log,
        )
        .await;
    assert!(client.terminate().success(), "{}", client.log());
}
