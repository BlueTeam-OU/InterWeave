// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Screen-reader actions and keys beneath what covers them: while a
//! dialog, a sheet, a menu, the identity switcher or the Join page on
//! either width is open (layer 1), or a screen is drawn over everything (layer 2: the
//! identity screen, the viewfinder), or the identity screen's own dialog
//! is drawn over that screen's scrim (layer 3), no accessible action and no key on
//! an element beneath acts, and the top layer's own controls still do
//! (identities.slint `Layers`, app.slint `overlay-open` and `top-layer`).
//!
//! The scrim stops the pointer and each overlay traps Tab, Escape and
//! Back, but Slint keeps what lies beneath in the accessibility tree, and
//! an accessible action invoked there ran: a conversation row's default
//! action opened another conversation under the share sheet, and a
//! `TextInput`'s built-in set-value wrote the composer under it -- and any
//! read-only field at any time. AT-SPI's Focus action can also put focus
//! beneath, where Return or Space reached the control's own key handler.
//!
//! Each walk collects every element of the window before the cover
//! opens, opens it as a person does, then invokes every collected element
//! still in the tree: its default, increment, decrement and expand
//! actions, and a set-value on each text field. Then nothing is handed to
//! the root, the cover is still up, focus has not moved, no layer opened
//! or closed, and every field holds its text. The control,
//! `with_no_overlay_the_walk_acts`, runs the same walk with nothing open
//! and sees both rows choose. Each test then presses the top layer's own
//! controls by their default action, which catches one left on the wrong
//! `layer`. `no_key_acts_beneath_an_overlay` moves focus beneath by a
//! focus request, the route the testing backend gives to what AT-SPI's
//! Focus does, and sends Return, Space and typing.
//!
//! Mutations, each run alone and restored after (as run, 2026-12-21; the
//! failing tests and the assert they failed on). Before the layer number
//! (a bool `on-overlay`, `Layers.covered`):
//! - The Chats row's guard dropped: 16 walks, "handed to the root"
//!   (`MarkRead`).
//! - A message row's guard (its menu) dropped: the 4 walks over an open
//!   conversation with a scrim, "handed to the root".
//! - `ActionButton`'s: 5 (trust, contact menu, move, replace, card menu).
//! - `LinkButton`'s: the 5 walks over the conversation with the link.
//! - `IconButton`'s: 15.
//! - `MenuItem`'s: the contact menu's walk, over a route's menu open in
//!   place ("handed to the root": `DeleteRoute`).
//! - `CreateButton`'s: discard, remove, replace (the editor's Save).
//! - `OpenRow`'s: `nothing_acts_beneath_the_chats_menu_over_contacts`.
//! - `IdentitySwitch`'s: switcher, identity menu, replace.
//! - `IdTextButton`'s and `IdListItem`'s: the walk over Your identities
//!   ("handed to the root": `Add`, `OpenRow`).
//! - The composer's set-value unguarded: the 6 walks over an open direct
//!   or channel conversation ("handed to the root": `DraftChanged`).
//! - The trust page's own `PeerId` field's set-value with `!self.read-only`
//!   dropped: `a_read_only_field_refuses_a_set_value`, "the `PeerId` kept".
//!   The same mutation on `NameField` passes: an inert name field is also
//!   disabled, which the set-value refuses as well.
//! - Layer 1 taken off the share sheet's Cancel: "Cancel closes the
//!   sheet"; off the Chats menu's Trust: the chats menu and trust tests;
//!   the Join field's set-value asked on layer 0: "the field takes a
//!   screen reader's value"; `IdSwitcherRow`'s default made 0: "a row
//!   chosen closes it". `acts` ignoring the control's layer: 17 fail, on
//!   each overlay's own controls.
//! - `share-open` or `id-switcher.open` taken out of `overlay-open`: the
//!   share or switcher walk, on its control that a layer covers the panes.
//!
//! With the layer number:
//! - `wire_layers` not called in `View::new`: 22 fail, every walk on
//!   "handed to the root" and the key test on "Chats row under the sheet"
//!   (the unset pure callback answers 0).
//! - `top-layer` without its full-window term: the identity screen and
//!   viewfinder walks on their control "layer 2 on top", and the walk of
//!   the share sheet under the identity screen on "handed to the root"
//!   (`OwnCard`, from the sheet's Edit your card).
//! - `acts` as the bool was (`layer >= 1 || top == 0`): that last walk,
//!   on the same.
//! - `IdentityPrimary` on layer 1: "its own Continue acts".
//! - Layer 2 taken off the viewfinder's Close: "Close closes it".
//! - The Chats row's key guard dropped: "Chats row under the sheet";
//!   `ActionButton`'s: "Remove trust under the dialog"; the composer's
//!   `read-only` while covered dropped: "the composer is read-only while
//!   covered".
//! - The narrow Join page left out of `overlay-open` (`&& !root.narrow`,
//!   as it was): `nothing_acts_beneath_the_narrow_join_page`, on its
//!   control that a layer covers the panes.
//! - The identity screen's dialog (`nothing_acts_beneath_the_identity_screens_dialog`):
//!   `top-layer` without its layer-3 term fails on its control "layer 3
//!   on top"; the dialog's Keep entering on layer 2, "its own Keep
//!   entering acts"; the screen's key handler on layer 2 alone, "and
//!   stays in the dialog" (Tab left the screen for the panes);
//!   `IdentityPrimary`'s default action unguarded, "no identity input
//!   beneath the dialog" (`Primary`).
//!
//! NOT proved here: a platform's screen reader through AT-SPI or
//! `TalkBack` (the testing backend invokes the actions Slint declares);
//! AT-SPI's Focus action itself, which the testing backend cannot invoke,
//! and that focus is sent back up when it lands beneath (it is not); the
//! transition to another identity (`IdentityTransition`) under a walk,
//! which holds no control.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::time::Duration;

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use interweave_human_chat_protocol::{Card, HumanChatV2, MessageKind};
use interweave_human_client_api::{
    AddressList, ClientEvent, Origin, Received, SessionState, TrustList, TrustRow,
};
use interweave_human_core::RowId;
use interweave_human_ui_model::{
    ContactView, ConversationKey, HeldIdentity, IdentityIntent, IdentityKey, IdentityState,
    IdentityView, Intent, KeyProblem, KeyView, LeaveCounts, MigratedCounts, MigratedNotice, OwnKey,
    Proposal, ProposalContext, RouteView, RuntimeHost, UiModel, UiText, ValueChanges, isolated,
    placeholder_en,
};
use interweave_human_ui_slint::{CardsPage, IdentityInput, IdentityPage, View, ViewEvent};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, EndpointId, TransportIdentity};
use slint::platform::PointerEventButton;
use slint::{ComponentHandle as _, Model as _};

const P: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
const Q: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";
const R: &str = "12D3KooWAkJJFJbqnb5JovQcRRUpVTqX2o8v2P3tg9wHSpnZmYjp";
/// 2026-10-24 12:00 UTC.
const NOW: u64 = 1_792_843_200_000;

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

fn peer(s: &str) -> TransportIdentity {
    TransportIdentity::parse(s).expect("a PeerId")
}

fn human() -> EndpointId {
    endpoint_id("human")
}

fn direct(p: &str) -> ConversationKey {
    ConversationKey::Direct {
        peer: peer(p),
        endpoint: Some(human()),
    }
}

/// A window `width` wide and tall enough that no scroll clips what the
/// walk must reach (the testing tree leaves out what a Flickable clips).
fn view_on(host: RuntimeHost, width: f32) -> View {
    common::init_platform_once();
    let mut view = View::new(host).expect("a window");
    view.set_clock(|| NOW, |_| 0);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, 1600.0));
    common::phone_or_desktop_text(view.window().window(), width < 600.0);
    view.window().show().expect("shown");
    view.set_window_focused(true);
    view
}

fn view() -> View {
    view_on(RuntimeHost::Daemon, 1000.0)
}

fn elapse(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    slint::platform::update_timers_and_animations();
}

/// Time for a focus request's retries to land.
fn settle() {
    for _ in 0..12 {
        elapse(35);
    }
}

fn message(n: i64, from: &str, body: &str) -> Received {
    Received {
        row: RowId::from_stored(n),
        origin: Origin::Direct {
            peer: peer(from),
            endpoint: human(),
        },
        envelope: HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{n:032x}"),
            text: body.to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: NOW - 60_000 + u64::try_from(n).expect("positive"),
    }
}

fn ada() -> IdentityView {
    IdentityView {
        endpoint: human(),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: false,
        photo: None,
        key: OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        peer: Some(peer(R)),
        person_saved: true,
    }
}

/// The session running, an identity shown with a saved card, and two
/// conversations, each with an unread message: what every walk is over.
fn populate(model: &mut UiModel) {
    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    model.identity_shown(ada());
    model.received(message(
        1,
        P,
        "from p, see [the docs](https://example.org/a)",
    ));
    model.received(message(2, Q, "from q"));
}

fn populated() -> UiModel {
    let mut model = UiModel::new();
    populate(&mut model);
    model
}

/// What a root's model side does with an event, so the next render draws
/// what it asked for.
fn apply(model: &mut UiModel, event: ViewEvent) {
    match event {
        ViewEvent::Intent(intent) => match intent {
            Intent::MarkRead(row) => model.read(row),
            Intent::ShareCard(key) => drop(model.share_started(&key, false)),
            Intent::ShareCardWithoutPhoto(key) => drop(model.share_started(&key, true)),
            Intent::ShareSheetLeft => model.share_sheet_left(),
            Intent::ShareSheetOpened(key) => model.share_sheet_opened(&key),
            Intent::AcknowledgeMigrated => {
                model.migrated_notice(model.migrated().acknowledged());
            }
            _ => {}
        },
        ViewEvent::DraftChanged { key, draft } => model.draft_changed(key, draft),
        ViewEvent::Trust(input) => {
            if input == interweave_human_ui_model::TrustInput::Opened {
                let _ = model.unlock_line_seen();
            }
            drop(model.trust_settings_mut().input(input));
        }
        ViewEvent::Peers(input) => drop(model.peers_input(input)),
        ViewEvent::Connect(input) => drop(model.connect_input(input)),
        ViewEvent::Channels(input) => drop(model.channels_input(input)),
        ViewEvent::Undo(id) => drop(model.undo(id)),
        ViewEvent::SnackbarClosed(id) => model.snackbar_closed(id),
        ViewEvent::IdentifierCopied(key) => model.identifier_copied(key),
        ViewEvent::MessageCopied(key) => model.message_copied(key),
        ViewEvent::Move(input) => drop(model.move_input(input)),
    }
}

/// Everything handed to the root, applied as its model side applies it,
/// rendered, until nothing more comes; each event and identity intent as
/// its debug text.
fn drain(view: &mut View, model: &mut UiModel) -> Vec<String> {
    let mut seen = Vec::new();
    for _ in 0..16 {
        let mut events = view.take_events(model);
        events.extend(view.take_page_events(model));
        let intents = view.take_identity_intents();
        if events.is_empty() && intents.is_empty() {
            break;
        }
        for event in events {
            seen.push(format!("{event:?}"));
            apply(model, event);
        }
        for intent in intents {
            seen.push(format!("{intent:?}"));
            model.identities_mut().act(intent, false);
        }
        view.render(model);
    }
    let _ = view.take_window_events();
    view.render(model);
    settle();
    seen
}

fn labelled(view: &View, label: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(view.window(), label)
        .filter(|e| {
            !e.id()
                .is_some_and(|id| id.ends_with("announce-a") || id.ends_with("announce-b"))
        })
        .collect()
}

/// The last element labelled `label`: an overlay is drawn after what it
/// covers, so where a label stands beneath it too, this is the overlay's.
fn last(view: &View, label: &str) -> ElementHandle {
    labelled(view, label)
        .pop()
        .unwrap_or_else(|| panic!("an element labelled {label:?}"))
}

/// Press `label`'s last element by its default action, as a screen reader
/// does, and let the window run its change handlers.
fn press(view: &View, label: &str) {
    last(view, label).invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

fn focus(view: &View) -> String {
    view.window().get_focus_id().to_string()
}

/// Every overlay's flag, the one expression over them, and what screen
/// shows beneath.
fn layers(view: &View) -> Vec<(&'static str, String)> {
    let w = view.window();
    vec![
        ("top-layer", w.get_top_layer().to_string()),
        ("overlay-open", w.get_overlay_open().to_string()),
        ("identity-active", w.get_identity_active().to_string()),
        ("viewfinder-open", w.get_viewfinder_open().to_string()),
        ("menu-open", w.get_menu_open().to_string()),
        ("details-open", w.get_details_open().to_string()),
        ("chats-menu-open", w.get_chats_menu_open().to_string()),
        ("share-open", w.get_share_open().to_string()),
        ("own-menu-open", w.get_own_menu_open().to_string()),
        ("contact-menu-open", w.get_contact_menu_open().to_string()),
        ("row-menu", w.get_row_menu().to_string()),
        ("card-menu", w.get_card_menu().to_string()),
        ("id-remove", w.get_id_remove().open.to_string()),
        ("id-replace", w.get_id_replace().open.to_string()),
        ("id-switcher", w.get_id_switcher().open.to_string()),
        ("trust-page", w.get_trust_page().to_string()),
        ("has-pending", w.get_has_pending().to_string()),
        ("join-page", w.get_join_page().open.to_string()),
        ("move-dialog", w.get_move_dialog().open.to_string()),
        ("move-picker", w.get_move_dialog().picker.to_string()),
        ("leave-dialog", w.get_leave_dialog().open.to_string()),
        ("own-discard-open", w.get_own_discard_open().to_string()),
        ("migrated-open", w.get_migrated_open().to_string()),
        ("cards-page", format!("{:?}", w.get_cards_page())),
        ("header-title", w.get_header_title().to_string()),
    ]
}

/// Every element of the window, as a screen reader's walk finds them.
fn everything(view: &View) -> Vec<ElementHandle> {
    let all = ElementQuery::from_root(view.window()).find_all();
    assert!(all.len() > 20, "the walk found {} elements", all.len());
    all
}

/// Whether the collected elements hold a Chats row of the window's
/// conversations: the row whose default action once chose another
/// conversation beneath the share sheet.
fn holds_a_chats_row(view: &View, under: &[ElementHandle]) -> bool {
    let rows = view.window().get_conversations();
    let titles: Vec<String> = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .map(|r| r.title.to_string().replace('\u{a0}', " "))
        .collect();
    assert!(titles.len() >= 2, "two conversations listed: {titles:?}");
    under.iter().any(|e| {
        e.is_valid()
            && e.accessible_role() == Some(AccessibleRole::ListItem)
            && e.accessible_label()
                .is_some_and(|l| titles.contains(&l.to_string()))
    })
}

/// Every action a screen reader can invoke, on every element of `under`
/// still in the tree; how many were.
fn walk(under: &[ElementHandle]) -> usize {
    let mut reached = 0;
    for e in under.iter().filter(|e| e.is_valid()) {
        reached += 1;
        e.invoke_accessible_default_action();
        e.invoke_accessible_increment_action();
        e.invoke_accessible_decrement_action();
        e.invoke_accessible_expand_action();
        if e.accessible_role() == Some(AccessibleRole::TextInput) {
            e.set_accessible_value("walked");
        }
    }
    reached
}

/// The walk over `under`, collected before the overlay opened, while
/// `open` says it is: nothing acts.
fn assert_inert_beneath(
    view: &mut View,
    model: &mut UiModel,
    under: &[ElementHandle],
    open: impl Fn(&View) -> bool,
    what: &str,
) {
    let _ = drain(view, model);
    assert!(open(view), "{what}: control: the overlay is open");
    assert!(
        view.window().get_top_layer() > 0,
        "{what}: control: top-layer says a layer covers the panes"
    );
    assert!(
        holds_a_chats_row(view, under),
        "{what}: control: the walk holds a Chats row"
    );
    let layers_before = layers(view);
    let focus_before = focus(view);
    let values: Vec<Option<String>> = under
        .iter()
        .map(|e| {
            (e.is_valid() && e.accessible_role() == Some(AccessibleRole::TextInput))
                .then(|| e.accessible_value().unwrap_or_default().to_string())
        })
        .collect();
    let reached = walk(under);
    assert!(reached > 20, "{what}: the walk reached {reached}");
    settle();
    let mut handed: Vec<String> = view
        .take_events(model)
        .iter()
        .map(|e| format!("{e:?}"))
        .collect();
    handed.extend(
        view.take_page_events(model)
            .iter()
            .map(|e| format!("{e:?}")),
    );
    handed.extend(
        view.take_identity_intents()
            .iter()
            .map(|e| format!("{e:?}")),
    );
    assert!(handed.is_empty(), "{what}: handed to the root: {handed:?}");
    assert!(open(view), "{what}: the overlay is still open");
    assert_eq!(focus(view), focus_before, "{what}: focus has not moved");
    assert_eq!(
        layers(view),
        layers_before,
        "{what}: another overlay opened or closed"
    );
    for (e, before) in under.iter().zip(values) {
        if let Some(before) = before
            && e.is_valid()
        {
            assert_eq!(
                e.accessible_value().unwrap_or_default().to_string(),
                before,
                "{what}: every field keeps its text"
            );
        }
    }
}

/// The open conversation with `p`, as a pick from the list.
fn open_conversation(view: &mut View, model: &mut UiModel, p: &str) {
    view.select(direct(p));
    let _ = drain(view, model);
}

// --- the control -----------------------------------------------------------

/// With no overlay open, the same walk acts: the rows choose their
/// conversation (each read, a `MarkRead`) and the chats bar's controls
/// act. Each overlay a control opens is closed by Back before the walk
/// goes on, so one opened early does not make the rest inert. This is
/// what makes the walks under the overlays evidence: they reach elements
/// that act.
#[test]
fn with_no_overlay_the_walk_acts() {
    let mut view = view();
    let mut model = populated();
    let _ = drain(&mut view, &mut model);
    let under = everything(&view);
    assert!(holds_a_chats_row(&view, &under), "the walk holds the rows");
    assert!(!view.window().get_overlay_open(), "the premise");
    let mut handed = Vec::new();
    let mut reached = 0;
    for e in &under {
        if !e.is_valid() {
            continue;
        }
        reached += 1;
        walk(std::slice::from_ref(e));
        for _ in 0..4 {
            if view.window().get_top_layer() > 0 {
                let _ = view.back();
                slint::platform::update_timers_and_animations();
            }
        }
        handed.extend(drain(&mut view, &mut model));
    }
    assert!(reached > 20, "the walk reached {reached}");
    let reads = handed.iter().filter(|h| h.contains("MarkRead")).count();
    assert!(reads >= 2, "both rows chose their conversation: {handed:?}");
}

// --- the menus ---------------------------------------------------------------

/// The Chats bar's app options: the conversation list and the bar beneath
/// do nothing; the menu's items open what they name.
#[test]
fn nothing_acts_beneath_the_chats_menu() {
    let mut view = view();
    let mut model = populated();
    let _ = drain(&mut view, &mut model);
    let under = everything(&view);
    press(&view, text(UiText::AppOptions));
    settle();
    let open = |v: &View| v.window().get_chats_menu_open();
    assert_inert_beneath(&mut view, &mut model, &under, open, "chats menu");

    press(&view, text(UiText::TrustHeading));
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "an item closes the menu");
    assert!(view.window().get_trust_page(), "Trust opens");
}

/// The Chats menu over the Contacts list: its rows, each an `OpenRow`,
/// do nothing.
#[test]
fn nothing_acts_beneath_the_chats_menu_over_contacts() {
    let mut view = view();
    let mut model = populated();
    model.contacts_listed(vec![contact("c1", "Ada", P), contact("c2", "Bea", Q)]);
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::ContactsTitle));
    let _ = drain(&mut view, &mut model);
    let under = everything(&view);
    assert!(
        under
            .iter()
            .any(|e| e.type_name().as_deref() == Some("OpenRow")),
        "control: the Contacts rows are in the walk"
    );
    press(&view, text(UiText::AppOptions));
    settle();
    let open = |v: &View| v.window().get_chats_menu_open();
    assert_inert_beneath(
        &mut view,
        &mut model,
        &under,
        open,
        "chats menu over contacts",
    );
}

/// A conversation's overflow menu.
#[test]
fn nothing_acts_beneath_the_conversations_menu() {
    let mut view = view();
    let mut model = populated();
    open_conversation(&mut view, &mut model, P);
    let under = everything(&view);
    press(&view, text(UiText::MoreOptions));
    settle();
    let open = |v: &View| v.window().get_menu_open();
    assert_inert_beneath(&mut view, &mut model, &under, open, "conversation menu");

    press(&view, text(UiText::Details));
    let _ = drain(&mut view, &mut model);
    assert!(view.window().get_details_open(), "Details opens");
}

/// A message's menu, opened by the row's own default action, as a screen
/// reader opens it.
#[test]
fn nothing_acts_beneath_a_messages_menu() {
    let mut view = view();
    let mut model = populated();
    open_conversation(&mut view, &mut model, P);
    let under = everything(&view);
    let rows = view.window().get_messages();
    let row = rows.row_data(0).expect("a message row");
    let item = ElementQuery::from_root(view.window())
        .match_accessible_role(AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().as_deref() == Some(row.label.as_str()))
        .expect("the message's item");
    item.invoke_accessible_default_action();
    settle();
    let open = |v: &View| v.window().get_row_menu() >= 0;
    assert_inert_beneath(&mut view, &mut model, &under, open, "message menu");

    let items: Vec<ElementHandle> =
        ElementHandle::find_by_element_type_name(view.window(), "MenuItem").collect();
    assert!(!items.is_empty(), "the menu's items");
    items[0].invoke_accessible_default_action();
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "an item chosen closes the menu");
}

fn proposal_context() -> ProposalContext {
    ProposalContext {
        updates: None,
        shares_node: Vec::new(),
        same_name: Vec::new(),
        key_matches: Vec::new(),
        key: KeyView::New,
        fingerprint: "0123456789abcdef".to_owned(),
        changes_nothing: false,
        values: ValueChanges::default(),
    }
}

/// A received card's menu, opened by a secondary click on it.
#[test]
fn nothing_acts_beneath_a_cards_menu() {
    let mut view = view();
    let mut model = populated();
    model.card_received(Proposal {
        row: RowId::from_stored(3),
        peer: peer(P),
        endpoint: human(),
        card: Card {
            app_message_id: format!("{:032x}", 2_003),
            name: "Pia".to_owned(),
            surname: None,
            photo: None,
            identity_key: [1; 32],
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: NOW - 1_000,
        context: proposal_context(),
    });
    open_conversation(&mut view, &mut model, P);
    let under = everything(&view);
    let heading = view
        .window()
        .get_proposals()
        .row_data(0)
        .expect("a proposal")
        .heading;
    last(&view, heading.as_str()).mock_single_click(PointerEventButton::Right);
    settle();
    let open = |v: &View| v.window().get_card_menu() >= 0;
    assert_inert_beneath(&mut view, &mut model, &under, open, "card menu");

    // The menu's Accept: drawn after the row's own, which reads the same.
    press(&view, text(UiText::CardAccept));
    let handed = drain(&mut view, &mut model);
    assert!(!open(&view), "Accept closes the menu");
    assert!(
        handed.iter().any(|h| h.contains("Card")),
        "Accept answers the card: {handed:?}"
    );
}

fn contact(id: &str, name: &str, p: &str) -> ContactView {
    ContactView {
        contact_id: id.to_owned(),
        name: name.to_owned(),
        name_from_card: true,
        name_at: Some(NOW),
        photo_from_card: None,
        photo_at: None,
        photo: None,
        routes: vec![RouteView {
            peer: peer(p),
            endpoint: human(),
            fingerprint: None,
        }],
    }
}

/// The contact Ada's page, from the app options' Contacts.
fn contact_page(view: &mut View, model: &mut UiModel) {
    view.render(model);
    press(view, text(UiText::AppOptions));
    press(view, text(UiText::ContactsTitle));
    let _ = drain(view, model);
    press(view, &isolated("Ada"));
    let _ = drain(view, model);
    assert_eq!(view.window().get_cards_page(), CardsPage::Contact);
}

/// Ada on P and Q.
fn ada_on_two() -> ContactView {
    ContactView {
        routes: [P, Q]
            .iter()
            .map(|p| RouteView {
                peer: peer(p),
                endpoint: human(),
                fingerprint: None,
            })
            .collect(),
        ..contact("c1", "Ada", P)
    }
}

/// The menu button of the route row of `p` on a contact's page, pressed:
/// its menu opens in place, in the list, beneath any overlay.
fn open_route_menu(view: &View, p: &str) {
    let name = text(UiText::RouteMenu);
    let head = name.split('{').next().unwrap_or_default();
    let short = interweave_human_ui_model::short_peer(p);
    ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .rfind(|e| {
            e.accessible_label()
                .is_some_and(|l| l.starts_with(head) && l.contains(&short))
        })
        .expect("the route's menu button")
        .invoke_accessible_default_action();
    settle();
}

/// A contact's overflow menu, opened while a route's menu stands open in
/// place beneath it, so the walk reaches a `MenuItem` that is not the
/// overlay's.
#[test]
fn nothing_acts_beneath_a_contacts_menu() {
    let mut view = view();
    let mut model = populated();
    model.contacts_listed(vec![ada_on_two()]);
    contact_page(&mut view, &mut model);
    open_route_menu(&view, Q);
    let under = everything(&view);
    assert!(
        under
            .iter()
            .any(|e| e.type_name().as_deref() == Some("MenuItem")),
        "control: the route's menu items are in the walk"
    );
    press(&view, text(UiText::ContactOptions));
    settle();
    let open = |v: &View| v.window().get_contact_menu_open();
    assert_inert_beneath(&mut view, &mut model, &under, open, "contact menu");

    press(&view, text(UiText::DeleteContact));
    let handed = drain(&mut view, &mut model);
    assert!(!open(&view), "Delete closes the menu");
    assert!(!handed.is_empty(), "Delete asks the root");
}

// --- the dialogs and the sheet ---------------------------------------------

/// Details: Close and Copy act.
#[test]
fn nothing_acts_beneath_details() {
    let mut view = view();
    let mut model = populated();
    open_conversation(&mut view, &mut model, P);
    let under = everything(&view);
    let open_details = |view: &View| {
        press(view, text(UiText::MoreOptions));
        press(view, text(UiText::Details));
        settle();
    };
    open_details(&view);
    let open = |v: &View| v.window().get_details_open();
    assert_inert_beneath(&mut view, &mut model, &under, open, "details");

    press(&view, text(UiText::Close));
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "Close closes Details");
    open_details(&view);
    assert!(open(&view), "control: open again");
    press(&view, text(UiText::CopyPeerId));
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "Copy closes Details");
}

/// The share sheet: the conversation rows, the composer, the bar beneath
/// do nothing; Cancel closes it and Share sends the card.
#[test]
fn nothing_acts_beneath_the_share_sheet() {
    let mut view = view();
    let mut model = populated();
    open_conversation(&mut view, &mut model, P);
    let under = everything(&view);
    assert!(
        under
            .iter()
            .any(|e| e.accessible_role() == Some(AccessibleRole::TextInput)
                && e.accessible_read_only() == Some(false)),
        "control: the composer is in the walk"
    );
    assert!(
        under
            .iter()
            .any(|e| e.type_name().as_deref() == Some("LinkButton")),
        "control: a message's link is in the walk"
    );
    let open_sheet = |view: &View| {
        press(view, text(UiText::MoreOptions));
        let item = ElementHandle::find_by_accessible_label(view.window(), text(UiText::ShareCard))
            .find(|e| e.type_name().as_deref() == Some("MenuItem"))
            .expect("the overflow's Share a card");
        item.invoke_accessible_default_action();
        settle();
    };
    open_sheet(&view);
    let open = |v: &View| v.window().get_share_open();
    assert_inert_beneath(&mut view, &mut model, &under, open, "share sheet");

    press(&view, text(UiText::Cancel));
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "Cancel closes the sheet");
    open_sheet(&view);
    let _ = drain(&mut view, &mut model);
    assert!(open(&view), "control: open again");
    press(&view, text(UiText::ShareCardAction));
    let handed = drain(&mut view, &mut model);
    assert!(
        handed.iter().any(|h| h.contains("ShareCard")),
        "Share sends the card: {handed:?}"
    );
}

/// The trust change waiting for the person: the trust page's own
/// controls beneath do nothing; Do not change and Confirm act.
#[test]
fn nothing_acts_beneath_the_trust_dialog() {
    let mut view = view();
    let mut model = populated();
    let _ = drain(&mut view, &mut model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::TrustHeading));
    let _ = drain(&mut view, &mut model);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(peer(R)),
        allowed: vec![TrustRow::configured(peer(P)), TrustRow::configured(peer(Q))],
    }));
    view.render(&model);
    settle();
    let under = everything(&view);
    let ask = |view: &mut View, model: &mut UiModel| {
        labelled(view, text(UiText::RemoveTrust))
            .into_iter()
            .find(|e| e.accessible_description().as_deref() == Some(P))
            .expect("P's Remove trust")
            .invoke_accessible_default_action();
        let _ = drain(view, model);
    };
    ask(&mut view, &mut model);
    let open = |v: &View| v.window().get_trust_page() && v.window().get_has_pending();
    assert_inert_beneath(&mut view, &mut model, &under, open, "trust dialog");

    press(&view, text(UiText::CancelChange));
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "Do not change closes it");
    ask(&mut view, &mut model);
    assert!(open(&view), "control: asked again");
    let confirm = view.window().get_confirm_label();
    press(&view, confirm.as_str());
    let handed = drain(&mut view, &mut model);
    assert!(!open(&view), "Confirm closes it");
    assert!(
        handed.iter().any(|h| h.contains("Trust")),
        "Confirm hands the change over: {handed:?}"
    );
}

/// The wide Join page: its field takes a screen reader's value, and its
/// Join and its back arrow act.
#[test]
fn nothing_acts_beneath_the_wide_join_page() {
    let mut view = view();
    let mut model = populated();
    model.channels_listed(Vec::new(), Vec::new());
    let _ = drain(&mut view, &mut model);
    let under = everything(&view);
    let open_join = |view: &mut View, model: &mut UiModel| {
        press(view, text(UiText::AppOptions));
        settle();
        press(view, text(UiText::JoinChannelTitle));
        let _ = drain(view, model);
    };
    open_join(&mut view, &mut model);
    let open = |v: &View| v.window().get_join_page().open;
    assert_inert_beneath(&mut view, &mut model, &under, open, "join page");

    let field = ElementQuery::from_root(view.window())
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all()
        .into_iter()
        .rfind(|e| e.accessible_read_only() == Some(false))
        .expect("the page's field");
    field.set_accessible_value("room");
    let _ = drain(&mut view, &mut model);
    assert_eq!(
        field.accessible_value().as_deref(),
        Some("room"),
        "the field takes a screen reader's value"
    );
    press(&view, view.window().get_join_page().join.as_str());
    let handed = drain(&mut view, &mut model);
    assert!(
        handed.iter().any(|h| h.contains("Join")),
        "Join hands the channel over: {handed:?}"
    );
    let mut view = crate::view();
    let mut model = populated();
    model.channels_listed(Vec::new(), Vec::new());
    let _ = drain(&mut view, &mut model);
    open_join(&mut view, &mut model);
    press(&view, view.window().get_join_page().close.as_str());
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "the back arrow closes it");
}

/// The narrow Join page: no scrim, but drawn over the whole window, with
/// the panes beneath it still in the tree -- a screen reader's walk
/// reaches the Chats rows behind it -- so it is an overlay as the wide
/// dialog is (app.slint `overlay-open`). Nothing beneath acts; its field
/// takes a screen reader's value, and its Join and its back arrow act.
#[test]
fn nothing_acts_beneath_the_narrow_join_page() {
    let narrow = || {
        let mut view = view_on(RuntimeHost::Daemon, 400.0);
        let mut model = populated();
        model.channels_listed(Vec::new(), Vec::new());
        let _ = drain(&mut view, &mut model);
        assert!(view.window().get_narrow(), "control: a narrow window");
        (view, model)
    };
    let open_join = |view: &mut View, model: &mut UiModel| {
        press(view, text(UiText::AppOptions));
        settle();
        press(view, text(UiText::JoinChannelTitle));
        let _ = drain(view, model);
    };
    let (mut view, mut model) = narrow();
    let under = everything(&view);
    open_join(&mut view, &mut model);
    let open = |v: &View| v.window().get_join_page().open;
    assert!(
        holds_a_chats_row(&view, &everything(&view)),
        "control: the Chats rows are in the tree beneath the page"
    );
    assert_inert_beneath(&mut view, &mut model, &under, open, "narrow join page");

    let field = ElementQuery::from_root(view.window())
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all()
        .into_iter()
        .rfind(|e| e.accessible_read_only() == Some(false))
        .expect("the page's field");
    field.set_accessible_value("room");
    let _ = drain(&mut view, &mut model);
    assert_eq!(
        field.accessible_value().as_deref(),
        Some("room"),
        "the narrow page's field takes a screen reader's value"
    );
    press(&view, view.window().get_join_page().join.as_str());
    let handed = drain(&mut view, &mut model);
    assert!(
        handed.iter().any(|h| h.contains("Join")),
        "the narrow page's Join hands the channel over: {handed:?}"
    );
    let (mut view, mut model) = narrow();
    open_join(&mut view, &mut model);
    press(&view, view.window().get_join_page().close.as_str());
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "the narrow page's back arrow closes it");
}

/// The Leave dialog of a joined channel: Cancel and Leave act.
#[test]
fn nothing_acts_beneath_the_leave_dialog() {
    let channel = ChannelId::parse("x").expect("valid");
    let mut view = view();
    let mut model = populated();
    model.channels_listed(vec![(channel.clone(), 1)], Vec::new());
    view.select(ConversationKey::Channel(channel.clone()));
    let _ = drain(&mut view, &mut model);
    let under = everything(&view);
    let open_leave = |view: &mut View, model: &mut UiModel| {
        press(view, text(UiText::MoreOptions));
        settle();
        press(view, text(UiText::LeaveChannel));
        let _ = drain(view, model);
        model.leave_counted(&channel, Some(LeaveCounts::default()));
        let _ = drain(view, model);
    };
    open_leave(&mut view, &mut model);
    let open = |v: &View| v.window().get_leave_dialog().open;
    assert_inert_beneath(&mut view, &mut model, &under, open, "leave dialog");

    press(&view, view.window().get_leave_dialog().cancel.as_str());
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "Cancel closes it");
    open_leave(&mut view, &mut model);
    assert!(open(&view), "control: open again");
    press(&view, view.window().get_leave_dialog().leave.as_str());
    let handed = drain(&mut view, &mut model);
    assert!(
        handed.iter().any(|h| h.contains("ConfirmLeave")),
        "Leave hands it over: {handed:?}"
    );
}

/// Move's picker over a contact's page, then its confirmation: a picker
/// row chooses, Cancel ends it, Move confirms.
#[test]
fn nothing_acts_beneath_move_and_its_confirmation() {
    let mut view = view();
    let mut model = populated();
    model.contacts_listed(vec![ada_on_two(), contact("c2", "Bea", R)]);
    contact_page(&mut view, &mut model);
    let under = everything(&view);
    let route_menu = |view: &View| {
        open_route_menu(view, Q);
        press(view, text(UiText::MoveRoute));
        settle();
    };
    route_menu(&view);
    let _ = drain(&mut view, &mut model);
    let picker =
        |v: &View| v.window().get_move_dialog().open && v.window().get_move_dialog().picker;
    assert_inert_beneath(&mut view, &mut model, &under, picker, "move picker");

    press(&view, &isolated("Bea"));
    let _ = drain(&mut view, &mut model);
    let confirm =
        |v: &View| v.window().get_move_dialog().open && !v.window().get_move_dialog().picker;
    assert!(confirm(&view), "a picker row chooses: the confirmation");
    assert_inert_beneath(&mut view, &mut model, &under, confirm, "move confirmation");

    press(&view, view.window().get_move_dialog().cancel.as_str());
    let _ = drain(&mut view, &mut model);
    assert!(!view.window().get_move_dialog().open, "Cancel ends it");
    route_menu(&view);
    let _ = drain(&mut view, &mut model);
    press(&view, view.window().get_move_dialog().cancel.as_str());
    let _ = drain(&mut view, &mut model);
    assert!(
        !view.window().get_move_dialog().open,
        "the picker's Cancel ends it"
    );
    route_menu(&view);
    let _ = drain(&mut view, &mut model);
    press(&view, &isolated("Bea"));
    let _ = drain(&mut view, &mut model);
    press(&view, view.window().get_move_dialog().move_label.as_str());
    let handed = drain(&mut view, &mut model);
    assert!(
        handed.iter().any(|h| h.contains("Move")),
        "Move confirms: {handed:?}"
    );
}

/// The card editor's discard dialog, asked by a conversation picked
/// beside it with a change: Continue editing and Close without saving act.
#[test]
fn nothing_acts_beneath_the_discard_dialog() {
    let mut view = view();
    let mut model = populated();
    let _ = drain(&mut view, &mut model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = drain(&mut view, &mut model);
    assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);
    view.window().set_own_given("Grace".into());
    let under = everything(&view);
    let title = view
        .window()
        .get_conversations()
        .row_data(0)
        .expect("a conversation")
        .title
        .to_string();
    let pick = |view: &View| {
        labelled(view, &title)
            .into_iter()
            .find(|e| e.accessible_role() == Some(AccessibleRole::ListItem))
            .expect("the row")
            .invoke_accessible_default_action();
        settle();
    };
    pick(&view);
    let open = |v: &View| v.window().get_own_discard_open();
    assert_inert_beneath(&mut view, &mut model, &under, open, "discard dialog");

    press(&view, text(UiText::KeepEditing));
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "Continue editing closes it");
    assert_eq!(view.window().get_own_given(), "Grace", "nothing lost");
    pick(&view);
    assert!(open(&view), "control: asked again");
    press(&view, text(UiText::DiscardChanges));
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "Close without saving closes it");
    assert_eq!(
        view.window().get_cards_page(),
        CardsPage::None,
        "and leaves the editor"
    );
}

/// The migration's dialog, from its banner's Details: OK acts.
#[test]
fn nothing_acts_beneath_the_migrated_dialog() {
    let mut view = view();
    let mut model = populated();
    model.migrated_notice(MigratedNotice::Absent.found(Some(MigratedCounts {
        not_sent: 2,
        may_have_reached: 3,
        cards: 4,
        unread: 5,
        kept: 6,
        conversations: 7,
        contacts: 8,
        combined: 9,
    })));
    let _ = drain(&mut view, &mut model);
    let under = everything(&view);
    press(&view, text(UiText::Details));
    settle();
    let open = |v: &View| v.window().get_migrated_open();
    assert_inert_beneath(&mut view, &mut model, &under, open, "migrated dialog");

    press(&view, text(UiText::MigratedOk));
    let handed = drain(&mut view, &mut model);
    assert!(!open(&view), "OK closes it");
    assert!(
        handed.iter().any(|h| h.contains("AcknowledgeMigrated")),
        "OK acknowledges: {handed:?}"
    );
}

// --- the identities' overlays -----------------------------------------------

fn id_key(tag: &str) -> IdentityKey {
    IdentityKey::new(endpoint_id(tag).as_str())
}

fn held(tags: &[&str], problem: Option<&(&str, KeyProblem)>) -> Vec<HeldIdentity> {
    tags.iter()
        .enumerate()
        .map(|(i, tag)| HeldIdentity {
            key: id_key(tag),
            card_name: Some(format!("Name {tag}")),
            card_saved: true,
            alias: format!("alias-{tag}"),
            state: IdentityState::Ready,
            is_first: i == 0,
            is_default: i == 0,
            unread: 0,
            not_sent: false,
            key_problem: problem.filter(|(t, _)| t == tag).map(|(_, p)| p.clone()),
        })
        .collect()
}

/// `tags` held on a root that changes and adds identities, `front` in
/// front and shown, with the two conversations.
fn identities(tags: &[&str], front: &str, problem: Option<&(&str, KeyProblem)>) -> (View, UiModel) {
    let mut model = UiModel::new();
    let ids = model.identities_mut();
    ids.set_changes(true);
    ids.set_adds(true);
    ids.set_replaces_first(true);
    let own = problem.filter(|(t, _)| *t == front).map_or(
        OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        |(_, p)| OwnKey::Unusable(p.clone()),
    );
    ids.held_changed(held(tags, problem)).expect("held");
    ids.start(Some(id_key(front)));
    populate(&mut model);
    model.identity_shown(IdentityView {
        endpoint: endpoint_id(front),
        name: format!("Name {front}"),
        given: format!("Name {front}"),
        key: own,
        ..ada()
    });
    let mut view = view_on(RuntimeHost::Embedded, 1000.0);
    let _ = drain(&mut view, &mut model);
    (view, model)
}

/// `front`'s own page, over Your identities.
fn identity_page(view: &mut View, model: &mut UiModel, front: &str) {
    model
        .identities_mut()
        .act(IdentityIntent::OpenIdentities, false);
    model
        .identities_mut()
        .act(IdentityIntent::OpenRow(id_key(front)), false);
    let _ = drain(view, model);
    let _ = drain(view, model);
    assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);
}

/// The Chats menu over Your identities: its rows (`IdListItem`) and its
/// Add (`IdTextButton`) do nothing.
#[test]
fn nothing_acts_beneath_the_chats_menu_over_your_identities() {
    let (mut view, mut model) = identities(&["a", "b"], "a", None);
    model
        .identities_mut()
        .act(IdentityIntent::OpenIdentities, false);
    let _ = drain(&mut view, &mut model);
    let _ = drain(&mut view, &mut model);
    assert_eq!(view.window().get_cards_page(), CardsPage::Identities);
    let under = everything(&view);
    for kind in ["IdListItem", "IdTextButton"] {
        assert!(
            under.iter().any(|e| e.type_name().as_deref() == Some(kind)),
            "control: an {kind} is in the walk"
        );
    }
    press(&view, text(UiText::AppOptions));
    settle();
    let open = |v: &View| v.window().get_chats_menu_open();
    assert_inert_beneath(
        &mut view,
        &mut model,
        &under,
        open,
        "chats menu over your identities",
    );
}

/// The identity switcher: its rows choose, Escape closes it.
#[test]
fn nothing_acts_beneath_the_identity_switcher() {
    let (mut view, mut model) = identities(&["a", "b"], "a", None);
    let under = everything(&view);
    let switch = format!("Identity: {}. Switch identity", isolated("Name a"));
    press(&view, &switch);
    let _ = drain(&mut view, &mut model);
    let open = |v: &View| v.window().get_id_switcher().open;
    assert_inert_beneath(&mut view, &mut model, &under, open, "identity switcher");

    press(&view, "Name b");
    let handed = drain(&mut view, &mut model);
    assert!(!open(&view), "a row chosen closes it");
    assert!(
        handed.iter().any(|h| h.contains("Choose")),
        "the row chooses: {handed:?}"
    );
}

/// An identity page's overflow menu, then its Remove dialog: Remove in
/// the menu asks, Cancel closes the dialog and Remove confirms.
#[test]
fn nothing_acts_beneath_an_identitys_menu_and_its_remove_dialog() {
    let (mut view, mut model) = identities(&["a", "b"], "a", None);
    identity_page(&mut view, &mut model, "b");
    let under = everything(&view);
    let open_menu = |view: &View| {
        press(view, text(UiText::IdentityOptions));
        settle();
    };
    open_menu(&view);
    let menu = |v: &View| v.window().get_own_menu_open();
    assert_inert_beneath(&mut view, &mut model, &under, menu, "identity menu");

    press(&view, text(UiText::RemoveIdentity));
    let handed = drain(&mut view, &mut model);
    assert!(
        handed.iter().any(|h| h.contains("Remove")),
        "Remove asks: {handed:?}"
    );
    let _ = drain(&mut view, &mut model);
    let dialog = |v: &View| v.window().get_id_remove().open;
    assert!(dialog(&view), "the dialog drawn");
    assert_inert_beneath(&mut view, &mut model, &under, dialog, "remove dialog");

    press(&view, view.window().get_id_remove().cancel.as_str());
    let _ = drain(&mut view, &mut model);
    assert!(!dialog(&view), "Cancel closes it");
    open_menu(&view);
    press(&view, text(UiText::RemoveIdentity));
    let _ = drain(&mut view, &mut model);
    let _ = drain(&mut view, &mut model);
    assert!(dialog(&view), "control: open again");
    press(&view, view.window().get_id_remove().remove.as_str());
    let handed = drain(&mut view, &mut model);
    assert!(
        handed.iter().any(|h| h.contains("RemoveConfirm")),
        "Remove confirms: {handed:?}"
    );
}

/// The Replace dialog of an identity whose key is missing: Cancel closes
/// it and Replace confirms.
#[test]
fn nothing_acts_beneath_the_replace_dialog() {
    let (mut view, mut model) =
        identities(&["a", "b", "c"], "b", Some(&("b", KeyProblem::Missing)));
    identity_page(&mut view, &mut model, "b");
    let under = everything(&view);
    let open_dialog = |view: &mut View, model: &mut UiModel| {
        press(view, text(UiText::KeyReplace));
        let _ = drain(view, model);
        model.identities_mut().remove_count(&id_key("b"), 0);
        model
            .identities_mut()
            .replace_count(&id_key("b"), None, false);
        let _ = drain(view, model);
    };
    open_dialog(&mut view, &mut model);
    let open = |v: &View| v.window().get_id_replace().open;
    assert_inert_beneath(&mut view, &mut model, &under, open, "replace dialog");

    press(&view, view.window().get_id_replace().cancel.as_str());
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "Cancel closes it");
    open_dialog(&mut view, &mut model);
    assert!(open(&view), "control: open again");
    press(&view, view.window().get_id_replace().confirm.as_str());
    let handed = drain(&mut view, &mut model);
    assert!(
        handed.iter().any(|h| h.contains("ReplaceConfirm")),
        "Replace confirms: {handed:?}"
    );
}

// --- read-only fields ---------------------------------------------------------

/// A read-only field refuses a screen reader's set-value with no overlay
/// open: Slint's own set-value wrote the text and called `edited`
/// whatever `read-only` said. Two cases: the trust page's own `PeerId`,
/// read-only and enabled, so `read-only` alone refuses it; and the card
/// editor's name fields while its Save runs, inert (read-only and
/// disabled), with the same field editable as the control.
#[test]
fn a_read_only_field_refuses_a_set_value() {
    let mut view = view();
    let mut model = populated();
    let _ = drain(&mut view, &mut model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::TrustHeading));
    let _ = drain(&mut view, &mut model);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(peer(R)),
        allowed: vec![TrustRow::configured(peer(P))],
    }));
    view.render(&model);
    settle();
    assert!(!view.window().get_overlay_open(), "the premise: no overlay");
    let own = ElementQuery::from_root(view.window())
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_value().as_deref() == Some(R))
        .expect("the own PeerId's field");
    assert_eq!(own.accessible_read_only(), Some(true), "the premise");
    assert_eq!(own.accessible_enabled(), Some(true), "the premise");
    own.set_accessible_value("walked");
    assert_eq!(
        own.accessible_value().as_deref(),
        Some(R),
        "the PeerId kept"
    );
    assert!(
        drain(&mut view, &mut model).is_empty(),
        "nothing handed to the root"
    );
}

/// The card editor's inert name field; see the test above.
#[test]
fn an_inert_name_field_refuses_a_set_value() {
    let mut view = view();
    let mut model = populated();
    let _ = drain(&mut view, &mut model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = drain(&mut view, &mut model);
    assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);
    let given = || {
        ElementQuery::from_root(view.window())
            .match_accessible_role(AccessibleRole::TextInput)
            .find_all()
            .into_iter()
            .find(|e| {
                e.accessible_value().as_deref() == Some(view.window().get_own_given().as_str())
            })
            .expect("the given name's field")
    };
    assert!(!view.window().get_overlay_open(), "the premise: no overlay");

    view.window().set_own_saving(true);
    slint::platform::update_timers_and_animations();
    let field = given();
    assert_eq!(field.accessible_read_only(), Some(true), "inert: read-only");
    field.set_accessible_value("Bianca");
    assert_eq!(view.window().get_own_given(), "Ada", "the name kept");
    assert_eq!(field.accessible_value().as_deref(), Some("Ada"));

    view.window().set_own_saving(false);
    slint::platform::update_timers_and_animations();
    let field = given();
    assert_eq!(
        field.accessible_read_only(),
        Some(false),
        "control: editable"
    );
    field.set_accessible_value("Bianca");
    assert_eq!(
        view.window().get_own_given(),
        "Bianca",
        "control: an editable field takes it"
    );
}

// --- the screens drawn over everything ------------------------------------

/// Every identity-page input the view hands the root, recorded.
fn record_identity(view: &View) -> std::rc::Rc<std::cell::RefCell<Vec<IdentityInput>>> {
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = std::rc::Rc::clone(&seen);
    view.on_identity(move |input| log.borrow_mut().push(input));
    seen
}

/// An identity page with an enabled primary, Continue.
fn identity_page_shown() -> IdentityPage {
    IdentityPage {
        primary: "Continue".into(),
        primary_enabled: true,
        ..IdentityPage::default()
    }
}

/// The identity screen over the panes, nothing else open: no Chats row
/// or pane control acts beneath it, and its own Continue does.
#[test]
fn nothing_acts_beneath_the_identity_screen() {
    let mut view = view();
    let mut model = populated();
    let inputs = record_identity(&view);
    let _ = drain(&mut view, &mut model);
    let under = everything(&view);
    view.show_identity(Some(identity_page_shown()));
    settle();
    let open = |v: &View| v.window().get_identity_active();
    assert_eq!(view.window().get_top_layer(), 2, "control: layer 2 on top");
    assert_inert_beneath(&mut view, &mut model, &under, open, "identity screen");
    assert!(inputs.borrow().is_empty(), "no identity input beneath");

    press(&view, "Continue");
    assert_eq!(
        *inputs.borrow(),
        [IdentityInput::Primary],
        "its own Continue acts"
    );
}

/// The identity screen coming up over an open share sheet: the sheet's
/// own controls, beneath it now, do nothing, nor does anything under the
/// sheet.
#[test]
fn nothing_acts_on_an_overlay_beneath_the_identity_screen() {
    let mut view = view();
    let mut model = populated();
    let inputs = record_identity(&view);
    open_conversation(&mut view, &mut model, P);
    press(&view, text(UiText::MoreOptions));
    ElementHandle::find_by_accessible_label(view.window(), text(UiText::ShareCard))
        .find(|e| e.type_name().as_deref() == Some("MenuItem"))
        .expect("the overflow's Share a card")
        .invoke_accessible_default_action();
    let _ = drain(&mut view, &mut model);
    assert!(view.window().get_share_open(), "control: the sheet is up");
    let under = everything(&view);
    assert!(
        under
            .iter()
            .any(|e| e.accessible_label().as_deref() == Some(text(UiText::ShareCardAction))),
        "control: the sheet's Share is in the walk"
    );
    view.show_identity(Some(identity_page_shown()));
    settle();
    let open = |v: &View| v.window().get_identity_active() && v.window().get_share_open();
    assert_inert_beneath(
        &mut view,
        &mut model,
        &under,
        open,
        "share sheet under the identity screen",
    );
    assert!(inputs.borrow().is_empty(), "no identity input beneath");
}

/// An identity page with section 7's dialog shown over it.
fn identity_dialog_shown() -> IdentityPage {
    IdentityPage {
        dialog: true,
        dialog_title: "Discard the words?".into(),
        dialog_delete: "Discard".into(),
        dialog_keep: "Keep entering".into(),
        ..identity_page_shown()
    }
}

/// The identity screen's own dialog (identities section 7), over its
/// scrim on layer 3: the screen's controls beneath it -- Continue, the
/// keypad, the back arrow -- do nothing, nor does anything under the
/// screen; the dialog's two buttons act, and Tab still moves between them
/// (the screen's key handler is the dialog's too).
#[test]
fn nothing_acts_beneath_the_identity_screens_dialog() {
    let shown = || {
        let mut view = view();
        let mut model = populated();
        let inputs = record_identity(&view);
        let _ = drain(&mut view, &mut model);
        view.show_identity(Some(IdentityPage {
            picker: true,
            back_arrow: true,
            ..identity_page_shown()
        }));
        settle();
        (view, model, inputs)
    };
    let (mut view, mut model, inputs) = shown();
    let under = everything(&view);
    assert!(
        under
            .iter()
            .any(|e| e.accessible_label().as_deref() == Some("Continue")),
        "control: the screen's Continue is in the walk"
    );
    view.show_identity(Some(identity_dialog_shown()));
    settle();
    let open = |v: &View| v.window().get_identity_active() && v.window().get_identity().dialog;
    assert_eq!(view.window().get_top_layer(), 3, "control: layer 3 on top");
    assert_inert_beneath(&mut view, &mut model, &under, open, "identity dialog");
    assert!(
        inputs.borrow().is_empty(),
        "no identity input beneath the dialog: {:?}",
        inputs.borrow()
    );

    let before = focus(&view);
    let tab: slint::SharedString = slint::platform::Key::Tab.into();
    let w = view.window().window();
    w.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: tab.clone() });
    w.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: tab });
    settle();
    assert_ne!(
        focus(&view),
        before,
        "Tab moves between the dialog's buttons"
    );
    assert!(
        focus(&view).starts_with("identity-dialog-"),
        "and stays in the dialog: {}",
        focus(&view)
    );

    press(&view, "Keep entering");
    assert_eq!(
        *inputs.borrow(),
        [IdentityInput::Dialog(false)],
        "its own Keep entering acts"
    );
    inputs.borrow_mut().clear();
    press(&view, "Discard");
    assert_eq!(
        *inputs.borrow(),
        [IdentityInput::Dialog(true)],
        "its own Discard acts"
    );
}

/// The viewfinder over Peers' add page: nothing beneath acts, and its
/// Close does.
#[test]
fn nothing_acts_beneath_the_viewfinder() {
    let mut view = view();
    view.camera_hook(|_| {});
    let mut model = populated();
    let _ = drain(&mut view, &mut model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::PeersTitle));
    let _ = drain(&mut view, &mut model);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(peer(R)),
        allowed: vec![TrustRow::configured(peer(P))],
    }));
    model.addresses_read(Ok(AddressList::default()));
    view.render(&model);
    settle();
    press(&view, text(UiText::AddAddress));
    let _ = drain(&mut view, &mut model);
    view.offer_scans(true, false, false);
    view.render(&model);
    settle();
    let under = everything(&view);
    press(&view, text(UiText::ScanCode));
    let _ = drain(&mut view, &mut model);
    let open = |v: &View| v.window().get_viewfinder_open();
    assert_eq!(view.window().get_top_layer(), 2, "control: layer 2 on top");
    assert_inert_beneath(&mut view, &mut model, &under, open, "viewfinder");

    press(&view, text(UiText::CloseScanner));
    let _ = drain(&mut view, &mut model);
    assert!(!open(&view), "Close closes it");
}

// --- keys after a focus beneath -----------------------------------------------

/// Focus moved to `key` as a focus request moves it -- the route the
/// testing backend allows to AT-SPI's Focus action, which can put focus
/// beneath a scrim -- then Return and Space through the window.
fn focus_and_press(view: &View, key: &str) {
    let w = view.window();
    w.set_focus_target(key.into());
    w.set_focus_seq(w.get_focus_seq() + 1);
    slint::platform::update_timers_and_animations();
    for k in [
        slint::platform::Key::Return.into(),
        slint::SharedString::from(" "),
    ] {
        w.window()
            .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: k.clone() });
        w.window()
            .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: k });
    }
    slint::platform::update_timers_and_animations();
}

/// Text typed into whatever holds focus, a key at a time, then Return.
fn type_into_focus(view: &View, typed: &str) {
    let w = view.window().window();
    for c in typed.chars() {
        let k: slint::SharedString = c.to_string().into();
        w.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: k.clone() });
        w.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: k });
    }
    let k: slint::SharedString = slint::platform::Key::Return.into();
    w.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: k.clone() });
    w.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: k });
    slint::platform::update_timers_and_animations();
}

/// Everything handed to the root since the last take, as debug text.
fn handed(view: &mut View, model: &UiModel) -> Vec<String> {
    settle();
    let mut out: Vec<String> = view
        .take_events(model)
        .iter()
        .map(|e| format!("{e:?}"))
        .collect();
    out.extend(
        view.take_identity_intents()
            .iter()
            .map(|e| format!("{e:?}")),
    );
    out
}

/// With focus beneath an open overlay, Return and Space on a Chats row, a
/// trust row's Remove trust and the composer, and letters typed into the
/// composer, reach nothing: each control's own key handler and a field's
/// typing ask `Layers.acts` as its accessible action does. The control is
/// the same keys with no overlay open, which choose the row and remove.
/// Mutations (as run): the Chats row's key guard dropped fails "Chats
/// row under the sheet"; `ActionButton`'s fails "Remove trust under the
/// dialog"; the composer's `read-only` while covered dropped fails "the
/// composer keeps its text".
#[test]
fn no_key_acts_beneath_an_overlay() {
    // The control: no overlay, the row's keys choose it.
    let mut view = view();
    let mut model = populated();
    let _ = drain(&mut view, &mut model);
    let row = |view: &View, n: usize| {
        view.window()
            .get_conversations()
            .row_data(n)
            .expect("a row")
            .handle
    };
    let q = row(&view, 1);
    focus_and_press(&view, &format!("c:{q}"));
    let got = handed(&mut view, &model);
    assert!(
        got.iter().any(|h| h.contains("MarkRead")),
        "control: Return on a row with nothing open chooses it: {got:?}"
    );

    // The share sheet over P's conversation.
    let mut view = crate::view();
    let mut model = populated();
    open_conversation(&mut view, &mut model, P);
    let composer = ElementQuery::from_root(view.window())
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_read_only() == Some(false))
        .expect("the composer");
    press(&view, text(UiText::MoreOptions));
    ElementHandle::find_by_accessible_label(view.window(), text(UiText::ShareCard))
        .find(|e| e.type_name().as_deref() == Some("MenuItem"))
        .expect("the overflow's Share a card")
        .invoke_accessible_default_action();
    let _ = drain(&mut view, &mut model);
    assert!(view.window().get_share_open(), "control: the sheet is up");
    let header = view.window().get_header_title();
    let rows = view.window().get_conversations();
    let other = (0..rows.row_count())
        .filter_map(|n| rows.row_data(n))
        .find(|r| !r.selected)
        .expect("the row not open")
        .handle;
    focus_and_press(&view, &format!("c:{other}"));
    assert_eq!(
        view.window().get_focus_id(),
        format!("conversation:{other}"),
        "the premise: focus beneath"
    );
    assert!(
        handed(&mut view, &model).is_empty(),
        "Chats row under the sheet"
    );
    assert_eq!(
        view.window().get_header_title(),
        header,
        "no other conversation"
    );
    assert!(view.window().get_share_open(), "the sheet stays");

    assert_eq!(
        composer.accessible_read_only(),
        Some(true),
        "the composer is read-only while covered"
    );
    focus_and_press(&view, "composer");
    assert_eq!(
        view.window().get_focus_id(),
        "composer",
        "the premise: focus beneath"
    );
    type_into_focus(&view, "x");
    assert_eq!(
        composer.accessible_value().unwrap_or_default().as_str(),
        "",
        "the composer keeps its text"
    );
    assert!(
        handed(&mut view, &model).is_empty(),
        "the composer under the sheet"
    );

    // The trust dialog over the trust page: Remove trust beneath.
    let mut view = crate::view();
    let mut model = populated();
    let _ = drain(&mut view, &mut model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::TrustHeading));
    let _ = drain(&mut view, &mut model);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(peer(R)),
        allowed: vec![TrustRow::configured(peer(P)), TrustRow::configured(peer(Q))],
    }));
    view.render(&model);
    settle();
    let trusted = view.window().get_trusted();
    let handle_of = |p: &str| {
        (0..trusted.row_count())
            .filter_map(|i| trusted.row_data(i))
            .find(|r| r.peer.as_str() == p)
            .expect("listed")
            .handle
    };
    let (hp, hq) = (handle_of(P), handle_of(Q));
    focus_and_press(&view, &format!("remove:{hp}"));
    let _ = drain(&mut view, &mut model);
    assert!(
        view.window().get_has_pending(),
        "control: Return on Remove trust with nothing open asks"
    );
    focus_and_press(&view, &format!("remove:{hq}"));
    assert_eq!(
        view.window().get_focus_id(),
        format!("remove:{hq}"),
        "the premise: focus beneath"
    );
    assert!(
        handed(&mut view, &model).is_empty(),
        "Remove trust under the dialog"
    );
    assert_eq!(
        model
            .trust_settings()
            .pending()
            .map(|c| c.peer.as_str().to_owned()),
        Some(P.to_owned()),
        "P's change still the one asked"
    );
}
