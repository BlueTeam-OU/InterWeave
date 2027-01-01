// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The reference views against the surface agreed with rust-ui-dev (relay
//! seqs 10823, 10826, 10849, 10867, 10870, 10879, 10882, 10885), and
//! `human-client-ui.md` §13's accessibility-tree bullet, through Slint's
//! testing backend: the tree a screen reader would be handed, read by
//! label, role, description and live region, its default actions
//! invoked and keyboard focus moved by Tab.
//!
//! What this cannot prove, stated once: that a platform adapter exports
//! this tree (the AccessKit adapter is the `desktop` feature's, and its
//! AT-SPI cases are batch 7's), that a live region is announced,
//! contrast, text scaling, reduced motion,
//! or copying a `PeerId` (no clipboard without a backend).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use i_slint_backend_testing::ElementHandle;
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{
    ClientEvent, Connectivity, Destination, Origin, OutboundStatus, OutboundUpdate, Received,
    SendProblem, SessionProblem, SessionState, TrustList, TrustRow,
};
use interweave_human_core::{AppMessageId, RowId};
use interweave_human_ui_model::{
    ConversationKey, HostText, Intent, RuntimeHost, StartBusy, TrustChange, UiModel, UiText,
    placeholder_en,
};
use interweave_human_ui_slint::{INPUT_CAP, View, ViewEvent};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, EndpointId, TransportIdentity};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle as _, Model as _};

fn peer() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer id")
}

fn human() -> EndpointId {
    endpoint_id("human")
}

fn envelope(serial: u128, text: &str) -> HumanChatV2 {
    HumanChatV2 {
        v: 2,
        kind: MessageKind::Text,
        app_message_id: format!("{serial:032x}"),
        text: text.to_owned(),
        reply_to: None,
        sent_at_ms: None,
        from_endpoint: None,
    }
}

fn direct(peer: &TransportIdentity) -> ConversationKey {
    ConversationKey::Direct {
        peer: peer.clone(),
        endpoint: Some(human()),
    }
}

fn received(row: i64, from: &TransportIdentity, text: &str) -> Received {
    Received {
        row: RowId::from_stored(row),
        origin: Origin::Direct {
            peer: from.clone(),
            endpoint: human(),
        },
        envelope: envelope(u128::try_from(row).expect("positive") + 1_000, text),
        received_at: u64::try_from(row).expect("positive"),
    }
}

/// An outbound row this client sent to `to`, pending.
fn sent(model: &mut UiModel, row: i64, to: &TransportIdentity, text: &str) -> AppMessageId {
    let env = envelope(u128::try_from(row).expect("positive"), text);
    let id = AppMessageId::parse(env.app_message_id.clone()).expect("an id");
    model.sent(
        RowId::from_stored(row),
        &Destination::Direct {
            peer: to.clone(),
            endpoint: Some(human()),
        },
        env,
        u64::try_from(row).expect("positive"),
    );
    id
}

fn update(model: &mut UiModel, row: i64, id: &AppMessageId, status: OutboundStatus) {
    model.client_event(ClientEvent::Outbound(OutboundUpdate {
        row: RowId::from_stored(row),
        app_message_id: id.clone(),
        status,
        last_code: None,
    }));
}

fn view() -> View {
    common::init_platform_once();
    let view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window().show().expect("shown");
    view
}

/// The root's loop: take, apply each draft edit, take again, until empty.
fn intents(view: &mut View, model: &mut UiModel) -> Vec<Intent> {
    let mut out = Vec::new();
    loop {
        let events = view.take_events(model);
        if events.is_empty() {
            return out;
        }
        for event in events {
            match event {
                ViewEvent::Intent(intent) => out.push(intent),
                ViewEvent::DraftChanged { key, draft } => model.draft_changed(key, draft),
                ViewEvent::Trust(input) => {
                    // As the root's model side does: the Trust page
                    // opened is the P-up line seen (unlock note section 4).
                    if input == interweave_human_ui_model::TrustInput::Opened {
                        let _ = model.unlock_line_seen();
                    }
                    out.extend(model.trust_settings_mut().input(input));
                }
                ViewEvent::Peers(input) => out.extend(model.peers_input(input)),
                ViewEvent::Connect(input) => out.extend(model.connect_input(input)),
                ViewEvent::Channels(input) => drop(model.channels_input(input)),
                ViewEvent::Undo(id) => out.extend(model.undo(id)),
                ViewEvent::SnackbarClosed(id) => model.snackbar_closed(id),
                ViewEvent::IdentifierCopied(key) => model.identifier_copied(key),
                ViewEvent::MessageCopied(key) => model.message_copied(key),
                ViewEvent::Move(input) => drop(model.move_input(input)),
            }
        }
    }
}

/// Give the window `width` and let it run its change handlers, as its
/// event loop does before it draws: a phone's 390, a desktop's 1000.
fn resize(view: &View, width: f32) {
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, 800.0));
    common::phone_or_desktop_text(view.window().window(), width < 600.0);
    slint::platform::update_timers_and_animations();
}

/// Press the one control labelled `label`, as a screen reader does, and
/// let the window run its change handlers.
fn press(view: &View, label: &str) {
    the(view, label).invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

/// Select `key` and let the view show it.
fn open(view: &mut View, model: &mut UiModel, key: &ConversationKey) -> Vec<Intent> {
    view.select(key.clone());
    let got = intents(view, model);
    view.render(model);
    got
}

fn labelled(view: &View, label: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(view.window(), label).collect()
}

/// Trust, by the app's options and their Trust entry (#304 F12).
fn open_trust(view: &View) {
    labelled(view, text(UiText::AppOptions))[0].invoke_accessible_default_action();
    labelled(view, text(UiText::TrustHeading))[0].invoke_accessible_default_action();
}

/// Choose `label` from the menu of the first message row that offers it
/// (Show source and its way back: the first row), opening the menu as a
/// screen reader does, by the row's default action (swipe spec section
/// 7; #304 F2 moved the row's buttons into it).
fn choose(view: &View, label: &str) {
    use slint::Model as _;
    let rows = view.window().get_messages();
    let rows: Vec<_> = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .collect();
    let row = rows
        .iter()
        .find(|r| r.actions.iter().any(|a| a.text.as_str() == label))
        .or_else(|| rows.first())
        .expect("a message row");
    // The row's label as a screen reader is given it: a drawn mark as words.
    let spoken = interweave_human_ui_model::cluster::spoken(
        row.label.as_str(),
        text(UiText::ReplacedCharacter),
    );
    let item = i_slint_backend_testing::ElementQuery::from_root(view.window())
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .find(|e| e.accessible_label().as_deref() == Some(&*spoken))
        .expect("the row's item");
    item.invoke_accessible_default_action();
    let entry = i_slint_backend_testing::ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .find(|e| {
            e.accessible_label().as_deref() == Some(label)
                && e.accessible_description().as_deref() == Some(&*spoken)
        })
        .expect("the menu's entry");
    entry.invoke_accessible_default_action();
    // The row hears a menu's Show source through a change callback, which
    // runs on the event loop's turn.
    slint::platform::update_timers_and_animations();
}

fn the(view: &View, label: &str) -> ElementHandle {
    let mut found = labelled(view, label);
    assert_eq!(found.len(), 1, "exactly one element labelled {label:?}");
    found.remove(0)
}

fn all(view: &View) -> Vec<ElementHandle> {
    let found = i_slint_backend_testing::ElementQuery::from_root(view.window()).find_all();
    assert!(
        !found.is_empty(),
        "the tree is not empty: built with debug info"
    );
    found
}

fn enter(view: &View) {
    let key: slint::SharedString = Key::Return.into();
    view.window()
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
    view.window()
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: key });
}

fn tab(view: &View) -> String {
    let key: slint::SharedString = Key::Tab.into();
    view.window()
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
    view.window()
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: key });
    view.window().get_focus_id().to_string()
}

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

/// U3a: lists change by key. Focus held on a message stays there when a
/// newer message arrives and the view re-renders: the next Tab goes to
/// the element after it, not back to the start.
#[test]
fn keyed_updates_keep_focus_on_an_item_when_a_message_arrives() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "first"));
    model.received(received(2, &alice, "second"));
    open(&mut view, &mut model, &direct(&alice));
    let mut on = String::new();
    for _ in 0..20 {
        on = tab(&view);
        if on.starts_with("item:") {
            break;
        }
    }
    assert!(on.starts_with("item:"), "Tab reaches a message item: {on}");
    let next_without_change = {
        let after = tab(&view);
        // Back to where we were: shift-tab is not needed, re-walk.
        for _ in 0..40 {
            if tab(&view) == on {
                break;
            }
        }
        after
    };
    model.received(received(3, &alice, "third"));
    view.render(&model);
    assert_eq!(
        tab(&view),
        next_without_change,
        "focus stayed on {on} across the render"
    );
}

/// U3b: a conversation viewed while the window lacks focus is not read;
/// focus gained while it is shown reads it.
#[test]
fn viewing_unfocused_reads_nothing_and_focus_gained_reads() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hello"));
    assert!(
        open(&mut view, &mut model, &direct(&alice)).is_empty(),
        "unfocused, nothing is read"
    );
    view.set_window_focused(true);
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::MarkRead(RowId::from_stored(1))]
    );
}

/// P1: a press is the action the person saw. Retry pressed, then the row
/// goes terminal before the root takes it: nothing comes out, and above
/// all not Cancel.
#[test]
fn a_press_whose_action_is_gone_yields_nothing() {
    let mut view = view();
    let mut model = UiModel::new();
    let bob = peer();
    let id = sent(&mut model, 7, &bob, "to bob");
    update(
        &mut model,
        7,
        &id,
        OutboundStatus::Sending {
            attempts: 1,
            next_retry_at: Some(10),
            last_problem: None,
        },
    );
    open(&mut view, &mut model, &direct(&bob));
    choose(&view, text(UiText::Retry));
    update(
        &mut model,
        7,
        &id,
        OutboundStatus::Accepted { endpoint: human() },
    );
    assert_eq!(intents(&mut view, &mut model), Vec::<Intent>::new());

    // The control: the same press with the action still offered.
    let id2 = sent(&mut model, 8, &bob, "again");
    update(
        &mut model,
        8,
        &id2,
        OutboundStatus::Sending {
            attempts: 1,
            next_retry_at: Some(10),
            last_problem: None,
        },
    );
    view.render(&model);
    choose(&view, text(UiText::Retry));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::Retry(RowId::from_stored(8))]
    );
}

/// P2: an edit then a send in one batch sends the edited text.
#[test]
fn an_edit_then_a_send_in_one_batch_sends_the_edited_text() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    view.window().invoke_draft_edited("hello there".into());
    view.window().invoke_send();
    let first = view.take_events(&model);
    assert_eq!(
        first,
        vec![ViewEvent::DraftChanged {
            key: key.clone(),
            draft: "hello there".to_owned()
        }],
        "a take stops at the edit"
    );
    model.draft_changed(key.clone(), "hello there".to_owned());
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::Send {
            key,
            draft: "hello there".to_owned()
        }]
    );
}

/// Send commits an input method's composition in the composer before it
/// reads the draft (A40, Gboard), and the composer keeps focus: the person
/// goes on typing. Mutation: remove `root.commit-composition(true);` from
/// Send's `pressed` -- the draft is sent without the composing word.
#[test]
fn send_ends_a_composition_in_the_composer_and_keeps_its_focus() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    for _ in 0..40 {
        if tab(&view) == "composer" {
            break;
        }
    }
    assert_eq!(view.window().get_focus_id().as_str(), "composer");
    common::commit_typed(view.window().window(), "hello ");
    let _ = intents(&mut view, &mut model);
    // Send is inactive, and its press does nothing, until the draft is drawn.
    view.render(&model);
    assert_eq!(view.window().get_draft().as_str(), "hello ");
    common::compose(view.window().window(), "wor");
    assert_eq!(
        common::composition(view.window().window()).as_deref(),
        Some("wor")
    );
    press(&view, text(UiText::Send));
    assert_eq!(
        common::composition(view.window().window()).as_deref(),
        Some(""),
        "the composer still has focus, its composition over"
    );
    assert!(
        intents(&mut view, &mut model)
            .iter()
            .any(|i| matches!(i, Intent::Send { draft, .. } if draft == "hello wor")),
        "Send sent the composed word"
    );
}

/// The coalescing rule (relay seq 10885): edit, send, edit sends the
/// FIRST edit -- the second is typed after the press.
#[test]
fn edit_send_edit_sends_the_first_edit() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    view.window().invoke_draft_edited("first".into());
    view.window().invoke_send();
    view.window().invoke_draft_edited("second".into());
    let sends: Vec<Intent> = intents(&mut view, &mut model)
        .into_iter()
        .filter(|i| matches!(i, Intent::Send { .. }))
        .collect();
    assert_eq!(
        sends,
        vec![Intent::Send {
            key: key.clone(),
            draft: "first".to_owned()
        }]
    );
    assert_eq!(model.composer(&key).draft, "second", "the later edit kept");

    // Consecutive edits with nothing between do coalesce: typing alone
    // never fills the queue.
    for n in 0..(INPUT_CAP * 2) {
        view.window()
            .invoke_draft_edited(format!("typing {n}").into());
    }
    assert_eq!(view.refused_inputs(), 0);
    assert_eq!(
        view.take_events(&model),
        vec![ViewEvent::DraftChanged {
            key,
            draft: format!("typing {}", INPUT_CAP * 2 - 1)
        }]
    );
}

/// The bound (relay seqs 10879, 10882): a full queue refuses the newest
/// PRESS and counts it; an edit queued first survives, and a press after
/// a take works.
#[test]
fn a_full_queue_refuses_the_newest_and_keeps_the_edit() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    view.window().invoke_draft_edited("kept edit".into());
    for _ in 0..INPUT_CAP {
        view.select(key.clone());
    }
    assert_eq!(view.refused_inputs(), 0, "exactly at the bound");
    view.window().invoke_send();
    assert_eq!(
        view.refused_inputs(),
        1,
        "the newest press is refused, counted"
    );
    assert_eq!(
        view.take_events(&model),
        vec![ViewEvent::DraftChanged {
            key: key.clone(),
            draft: "kept edit".to_owned()
        }],
        "the oldest input, the edit, survived"
    );
    model.draft_changed(key.clone(), "kept edit".to_owned());
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "no send was queued"
    );
    view.window().invoke_send();
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::Send {
            key,
            draft: "kept edit".to_owned()
        }],
        "pressed again after a take, it is sent"
    );
}

/// The notice's action resolves only while the notice it was pressed on
/// is the one shown.
#[test]
fn the_notice_action_resolves_only_while_its_notice_is_shown() {
    let mut view = view();
    let mut model = UiModel::new();
    model.client_event(ClientEvent::Session(SessionState::Refused {
        problem: SessionProblem::EndpointInUse,
    }));
    view.render(&model);
    let try_again = the(&view, text(UiText::TryAgain));
    assert_eq!(
        try_again.accessible_role(),
        Some(i_slint_backend_testing::AccessibleRole::Button)
    );
    try_again.invoke_accessible_default_action();
    assert_eq!(intents(&mut view, &mut model), vec![Intent::Reopen]);

    try_again.invoke_accessible_default_action();
    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "the notice is gone: its press does nothing"
    );
}

/// A session notice is about the whole client, not one conversation, so
/// a phone shows it on Chats too, where a fresh profile has nothing to
/// open: the locked notice and its Unlock are the only way back online
/// after a cancelled prompt (#313's device run on the Samsung A40).
#[test]
fn a_phone_shows_the_session_notice_and_its_action_on_chats() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    model.authentication_needed(true);
    view.render(&model);
    let notice = the(&view, text(UiText::AuthenticationNeeded));
    assert!(notice.size().width > 0.0, "the notice is laid out");
    let unlock = the(&view, text(UiText::Authenticate));
    assert!(unlock.size().width > 0.0, "and so is its action");
    assert_eq!(
        unlock.accessible_description().as_deref(),
        Some(text(UiText::AuthenticationNeeded)),
        "focus on the action reads why: the notice's text"
    );
    unlock.invoke_accessible_default_action();
    assert_eq!(intents(&mut view, &mut model), vec![Intent::Authenticate]);

    model.authentication_needed(false);
    model.client_event(ClientEvent::Session(SessionState::Refused {
        problem: SessionProblem::EndpointInUse,
    }));
    view.render(&model);
    assert!(
        labelled(&view, text(UiText::AuthenticationNeeded)).is_empty(),
        "one notice at a time"
    );
    the(&view, text(UiText::TryAgain));

    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    model.client_event(ClientEvent::Connectivity(Connectivity::Offline));
    view.render(&model);
    the(&view, text(UiText::StateShortOffline));
    assert!(
        labelled(
            &view,
            placeholder_en::host_text(RuntimeHost::Daemon, HostText::OfflineBanner)
        )
        .is_empty(),
        "the offline banner is a conversation's: Chats' subtitle says it"
    );
}

/// The session notice on a phone's Chats is set off the screen's sides
/// as the same notice under a conversation's app bar is: it ran edge to
/// edge there (j98, the locked notice on the Pixel 9a).
#[test]
fn the_session_notice_on_chats_keeps_the_conversations_side_insets() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    model.authentication_needed(true);
    view.render(&model);
    settle();
    let insets = |view: &View| {
        let message = the(view, text(UiText::AuthenticationNeeded));
        let unlock = the(view, text(UiText::Authenticate));
        (
            message.absolute_position().x,
            390.0 - (unlock.absolute_position().x + unlock.size().width),
        )
    };
    let on_chats = insets(&view);
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    open(&mut view, &mut model, &direct(&alice));
    settle();
    let in_conversation = insets(&view);
    assert!(
        in_conversation.0 >= 24.0,
        "control: the pane's 12 px and the card's 12 px, {in_conversation:?}"
    );
    assert_eq!(on_chats, in_conversation, "start and end insets");
}

/// The locked notice takes focus when asked, on Chats and under a
/// conversation's app bar, and gives it back when the lock clears: to
/// Chats' heading, or to the conversation's composer (unlock note §11,
/// F11, F12 and F14). On another page the ask moves nothing.
#[test]
fn the_locked_notice_takes_focus_when_asked_and_gives_it_back_at_the_unlock() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    model.authentication_needed(true);
    view.render(&model);
    settle();
    assert_ne!(
        view.window().get_focus_id(),
        "notice",
        "control: not unasked"
    );
    view.focus_locked_notice();
    view.render(&model);
    settle();
    assert_eq!(view.window().get_focus_id(), "notice", "on Chats");
    model.authentication_needed(false);
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "conversations-heading",
        "the unlock: Chats' heading"
    );

    let alice = peer();
    model.received(received(1, &alice, "hi"));
    open(&mut view, &mut model, &direct(&alice));
    // The refusal shows the notice; the cancel that follows asks focus.
    model.authentication_needed(true);
    view.render(&model);
    settle();
    view.focus_locked_notice();
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "notice",
        "under the conversation's app bar"
    );
    model.authentication_needed(false);
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "composer",
        "the unlock: the conversation's composer"
    );
}

/// On another page the ask moves nothing and is spent: under the trust
/// settings focus stays, the lock clearing leaves it there, and a return
/// to Chats still locked gives focus back to what opened the page.
#[test]
fn the_locked_notice_takes_no_focus_from_another_page() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    view.render(&model);
    open_trust(&view);
    let _ = intents(&mut view, &mut model);
    settle();
    let before = view.window().get_focus_id();
    assert!(!before.contains("notice"), "control: {before}");
    model.authentication_needed(true);
    view.focus_locked_notice();
    view.render(&model);
    settle();
    assert_eq!(view.window().get_focus_id(), before, "focus stays");
    model.authentication_needed(false);
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        before,
        "and stays at the unlock"
    );

    model.authentication_needed(true);
    view.focus_locked_notice();
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        before,
        "locked again, on Trust"
    );
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "app-options",
        "back on Chats, focus returns to what opened Trust"
    );
}

/// Under an identity or store screen the ask waits: the render after the
/// screen goes, which shows the card, takes it.
#[test]
fn the_locked_notice_takes_focus_once_a_screen_over_it_goes() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    model.authentication_needed(true);
    view.render(&model);
    settle();
    view.show_identity(Some(interweave_human_ui_slint::IdentityPage::default()));
    view.focus_locked_notice();
    view.render(&model);
    settle();
    let under = view.window().get_focus_id();
    assert_ne!(under, "notice", "control: nothing under the screen");
    view.show_identity(None);
    view.render(&model);
    settle();
    assert_eq!(view.window().get_focus_id(), "notice", "the screen gone");
}

/// `Refused` (a compared start's, identity note section 6) takes no focus
/// unasked; asked -- Chats opened in place of a held R2, R3 or R4 whose
/// start was refused before the bound (section 8, A compared start
/// answered before the bound) -- it takes focus once the screen over it
/// goes, and gives it back to Chats' heading when it leaves. The locked
/// notice in its place spends the ask; the facade's own notice before
/// `Refused` arrives leaves it waiting. Mutations: the ask landing for no
/// `Refused`, not waiting for the screen, or kept past the locked notice,
/// fail here.
#[test]
fn refused_takes_focus_only_when_asked() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    model.start_refused(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    assert_ne!(view.window().get_focus_id(), "notice", "unasked");

    model.start_refused(None);
    view.render(&model);
    settle();
    view.show_identity(Some(interweave_human_ui_slint::IdentityPage::default()));
    view.focus_refused_notice();
    view.render(&model);
    settle();
    // Asked while the facade's own notice shows, before the hub's
    // answer reaches the model: the ask waits.
    model.start_refused(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    assert_ne!(view.window().get_focus_id(), "notice", "under the screen");
    view.show_identity(None);
    view.render(&model);
    settle();
    assert_eq!(view.window().get_focus_id(), "notice", "the screen gone");
    model.start_refused(None);
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "conversations-heading",
        "Refused gone: Chats' heading"
    );

    // The locked notice in its place spends the ask.
    model.authentication_needed(true);
    view.focus_refused_notice();
    view.render(&model);
    settle();
    model.authentication_needed(false);
    model.start_refused(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    assert_ne!(view.window().get_focus_id(), "notice", "the ask was spent");
}

/// An asked `Refused` (identity note section 8, A compared start answered
/// before the bound) taking focus leaves a pending locked-notice ask in
/// place, so the locked notice that then shows in `Refused`'s place, in
/// one render, takes focus. Two other moves spend the asks and are not
/// this case: the locked notice showing spends `Refused`'s ask
/// (`refused_takes_focus_only_when_asked`), and `Refused` leaving for no
/// notice clears both (`follow_locked_notice`'s last branch). This
/// pins the view whatever order its callers ask in; no shell or app-core
/// path is traced here that leaves both asks pending together. Mutation:
/// the refused branch clearing `locked_focus_wanted` as well fails here.
#[test]
fn a_pending_locked_ask_survives_an_asked_refused() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    view.render(&model);
    settle();
    view.show_identity(Some(interweave_human_ui_slint::IdentityPage::default()));
    view.focus_locked_notice();
    view.focus_refused_notice();
    model.start_refused(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    assert_ne!(view.window().get_focus_id(), "notice", "under the screen");
    view.show_identity(None);
    view.render(&model);
    settle();
    assert_eq!(view.window().get_focus_id(), "notice", "Refused, asked");

    // Focus leaves the card, so only the locked ask can bring it back.
    let moved = tab(&view);
    settle();
    assert_ne!(moved, "notice", "control: focus off the card");
    model.start_refused(None);
    model.authentication_needed(true);
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "notice",
        "the locked notice takes its ask"
    );
}

/// TAB on R until its Try again holds focus, as the person's tap left it.
fn focus_try_again(view: &View) {
    let window = view.window().window();
    for _ in 0..8 {
        if view.window().get_focus_id() == "identity-primary" {
            return;
        }
        window.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Tab.into(),
        });
        window.dispatch_event(WindowEvent::KeyReleased {
            text: Key::Tab.into(),
        });
        // A headless window makes an element inside an `if` only when
        // the tree is walked.
        let _ = labelled(view, text(UiText::TryAgain)).len();
        settle();
    }
    panic!("TAB never reached Try again");
}

/// R's Try again granted takes R away with focus on its button, which
/// goes with it: focus lands on Chats' heading, or on an open
/// conversation's header -- never nowhere (j98, A14) -- and a locked
/// notice asked for takes it instead (F11).
#[test]
fn a_screen_going_with_focus_on_it_hands_focus_to_what_it_covered() {
    use interweave_human_ui_model::{StoreRecovery, StoreScreen};
    let r = || {
        Some(interweave_human_ui_slint::store_page(&StoreRecovery::new(
            StoreScreen::Recovery,
            1,
        )))
    };
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    view.render(&model);
    view.show_identity(r());
    settle();
    focus_try_again(&view);
    view.show_identity(None);
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "conversations-heading",
        "on Chats"
    );

    let alice = peer();
    model.received(received(1, &alice, "hi"));
    open(&mut view, &mut model, &direct(&alice));
    view.show_identity(r());
    settle();
    focus_try_again(&view);
    view.show_identity(None);
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "header-title",
        "in a conversation, its header"
    );

    view.show_identity(r());
    settle();
    focus_try_again(&view);
    model.authentication_needed(true);
    view.focus_locked_notice();
    view.show_identity(None);
    view.render(&model);
    // A headless window makes the card, inside an `if`, only when the
    // tree is walked; a real one draws first.
    let _ = labelled(&view, text(UiText::Authenticate)).len();
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "notice",
        "a locked notice asked for comes first"
    );
}

/// The identity page `page`, raised by a refused start, as the root
/// shows it: focus settles once its heading exists.
fn raise(view: &View, page: interweave_human_ui_slint::IdentityPage) {
    let title = page.title.to_string();
    view.show_identity(Some(page));
    view.raise_identity_heading();
    // A headless window makes the heading, inside an `if`, only when the
    // tree is walked; a real one draws first.
    let _ = labelled(view, &title).len();
    settle();
    settle();
}

/// A refused start that raises R, K or K1 puts focus on the screen's
/// heading -- over Chats, and over a conversation whose composer had it
/// -- and the first TAB reaches its primary action, Shift+TAB the heading
/// again (design/2026-10-19-android-identity.md section 8, acceptance
/// item 15). A page shown again that no start raised -- R staying after
/// its own Try again is refused -- leaves focus where it was; and R going
/// with focus on its heading hands focus to Chats' heading (unlock note
/// F15).
#[test]
fn a_raised_store_or_recovery_screen_opens_on_its_heading() {
    use interweave_human_ui_model::{
        IdentityFlow, RecoveryReason, Start, StoreRecovery, StoreScreen,
    };
    let store = |screen| interweave_human_ui_slint::store_page(&StoreRecovery::new(screen, 1));
    let backtab = |view: &View| {
        let key: slint::SharedString = Key::Backtab.into();
        let window = view.window().window();
        window.dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text: key });
        settle();
        view.window().get_focus_id().to_string()
    };
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    view.render(&model);
    settle();
    let under = tab(&view);
    assert!(
        !under.is_empty() && under != "r-heading",
        "control: focus on Chats, {under}"
    );

    raise(&view, store(StoreScreen::Recovery));
    assert_eq!(view.window().get_focus_id(), "r-heading", "R over Chats");
    let _ = tab(&view);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "identity-primary",
        "the first TAB: Try again"
    );
    assert_eq!(backtab(&view), "r-heading", "Shift+TAB: the heading");
    let _ = tab(&view);
    settle();

    // Try again refused, R stays: shown again, not raised.
    view.show_identity(Some(store(StoreScreen::Recovery)));
    settle();
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "identity-primary",
        "R staying keeps focus on Try again"
    );

    assert_eq!(backtab(&view), "r-heading", "control: on the heading");
    view.show_identity(None);
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "conversations-heading",
        "R going from its heading: Chats' heading"
    );

    open(&mut view, &mut model, &direct(&alice));
    tab_to(&view, "composer");
    raise(&view, store(StoreScreen::Recovery));
    assert_eq!(
        view.window().get_focus_id(),
        "r-heading",
        "R over the composer"
    );

    // R's discard's restart refused for the key: K in place of R, the
    // page already up.
    let _ = tab(&view);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "identity-primary",
        "control: off the heading"
    );
    raise(&view, store(StoreScreen::KeyLost));
    assert_eq!(view.window().get_focus_id(), "k-heading", "K in place of R");
    let _ = tab(&view);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "identity-primary",
        "the first TAB: Delete stored data…"
    );
    view.show_identity(None);
    view.render(&model);
    settle();

    let expected = TransportIdentity::parse("12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e")
        .expect("a PeerId");
    let k1 = IdentityFlow::new(
        &["act", "bean", "cabin"],
        interweave_profile_identity::FORMAT,
        Start::Recovery {
            reason: RecoveryReason::Key,
            expected: Some(expected),
            new_keys: false,
        },
    );
    raise(&view, interweave_human_ui_slint::identity_page(&k1));
    assert_eq!(view.window().get_focus_id(), "k1-heading", "K1");
    let _ = tab(&view);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "identity-primary",
        "the first TAB: Enter my phrase"
    );
}

/// Twenty-four words for R2, any of which the flow's list offers.
const WORDS: &[&str] = &[
    "act", "action", "actor", "bean", "cabin", "dawn", "eagle", "fabric", "galaxy", "habit",
    "icon", "jacket", "kale", "label", "machine", "napkin", "oak", "paddle", "quarter", "rabbit",
    "saddle", "table", "ugly", "vacant",
];

/// A flow past R2's valid check: at R3, and at R4 once `restored`.
fn checked_flow(restored: bool) -> interweave_human_ui_model::IdentityFlow {
    use interweave_human_ui_model::{Effect, IdentityFlow, ScreenId, Start};
    use interweave_human_ui_slint::{IdentityInput, apply_identity};
    let mut flow = IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::FirstRun { void_paper: false },
    );
    apply_identity(&mut flow, IdentityInput::Secondary);
    apply_identity(&mut flow, IdentityInput::Primary);
    assert_eq!(flow.screen(), ScreenId::R2, "control: at R2");
    for (at, word) in WORDS.iter().enumerate() {
        apply_identity(&mut flow, IdentityInput::Slot(at));
        for letter in word.chars() {
            if flow.picker().and_then(|p| p.chip(word)).is_some() {
                break;
            }
            apply_identity(&mut flow, IdentityInput::Key(letter));
        }
        apply_identity(&mut flow, IdentityInput::Chip((*word).to_owned()));
    }
    // `checked` moves R2 on whatever the entry holds; the Android root
    // calls it on the `Effect::Check` R2's Check gives for a full phrase
    // (apps/human-android/src/onboard.rs).
    assert!(
        matches!(
            apply_identity(&mut flow, IdentityInput::Primary)[..],
            [Effect::Check(_)]
        ),
        "control: the check asked"
    );
    flow.checked(Some(peer()));
    assert_eq!(flow.screen(), ScreenId::R3, "control: at R3");
    if restored {
        flow.restored(Ok(()));
        assert_eq!(flow.screen(), ScreenId::R4, "control: at R4");
    }
    flow
}

/// Focus on any identity or store screen's title goes with the screen:
/// K's, K1's and R4's, as R's (the test above), and R3's question, which
/// takes the stop R3's missing title would, hand focus to Chats' heading
/// when the page closes, never leave it nowhere (#698 review risk 2: R3's
/// and R4's stops were added to the page's keys with nothing failing had
/// they been left out). R3 and R4 put focus there on opening, as a page
/// created on them does too.
#[test]
fn focus_on_any_screens_title_goes_with_the_page() {
    use interweave_human_ui_model::{
        IdentityFlow, RecoveryReason, Start, StoreRecovery, StoreScreen,
    };
    use interweave_human_ui_slint::{identity_page, store_page};
    let k1 = IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::Recovery {
            reason: RecoveryReason::Key,
            expected: Some(peer()),
            new_keys: false,
        },
    );
    let pages = [
        (
            "k-heading",
            store_page(&StoreRecovery::new(StoreScreen::KeyLost, 1)),
        ),
        ("k1-heading", identity_page(&k1)),
        ("r3-question", identity_page(&checked_flow(false))),
        ("r4-heading", identity_page(&checked_flow(true))),
    ];
    let mut view = view();
    resize(&view, 390.0);
    let model = UiModel::new();
    view.render(&model);
    settle();
    for (heading, page) in pages {
        raise(&view, page);
        assert_eq!(
            view.window().get_focus_id(),
            heading,
            "control: on its title, or R3's question"
        );
        view.show_identity(None);
        view.render(&model);
        settle();
        assert_eq!(
            view.window().get_focus_id(),
            "conversations-heading",
            "{heading} gone: Chats' heading"
        );
    }
}

/// A discard's restart opens on Chats, prompt granted or cancelled (unlock
/// note section 11, L1; A16 bullet 1): the conversation R covered, with
/// the data the discard deleted, is gone, and so is a page over it.
#[test]
fn chats_after_a_discard_closes_what_r_covered() {
    use interweave_human_ui_model::{StoreRecovery, StoreScreen};
    let r = || {
        Some(interweave_human_ui_slint::store_page(&StoreRecovery::new(
            StoreScreen::Recovery,
            1,
        )))
    };
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    open(&mut view, &mut model, &direct(&alice));
    assert!(!view.window().get_list_shown(), "control: the conversation");
    view.show_identity(r());
    settle();
    focus_try_again(&view);
    view.show_chats();
    let _ = intents(&mut view, &mut model);
    view.show_identity(None);
    view.render(&model);
    settle();
    assert!(view.window().get_list_shown(), "granted: Chats");
    assert_eq!(
        view.window().get_header_title().as_str(),
        text(UiText::NoConversation),
        "nothing open"
    );
    assert_eq!(
        view.window().get_focus_id(),
        "conversations-heading",
        "granted: F14's Chats heading"
    );

    open(&mut view, &mut model, &direct(&alice));
    view.show_identity(r());
    settle();
    focus_try_again(&view);
    view.show_chats();
    let _ = intents(&mut view, &mut model);
    model.authentication_needed(true);
    view.focus_locked_notice();
    view.show_identity(None);
    view.render(&model);
    let _ = labelled(&view, text(UiText::Authenticate)).len();
    settle();
    assert!(view.window().get_list_shown(), "cancelled: Chats");
    assert_eq!(view.window().get_focus_id(), "notice", "its locked notice");
    model.authentication_needed(false);

    view.render(&model);
    open_trust(&view);
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    assert!(view.window().get_trust_page(), "control: Trust is open");
    view.show_identity(r());
    view.show_chats();
    let _ = intents(&mut view, &mut model);
    view.show_identity(None);
    view.render(&model);
    assert!(!view.window().get_trust_page(), "Trust closed");

    // The Android root's order: it hides R before it takes the queued
    // Chats, so R goes while the conversation is still shown (#599 F1).
    open(&mut view, &mut model, &direct(&alice));
    assert!(!view.window().get_list_shown(), "control: the conversation");
    view.show_identity(r());
    settle();
    focus_try_again(&view);
    view.show_chats();
    view.show_identity(None);
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    settle();
    assert!(view.window().get_list_shown(), "hidden first: Chats");
    assert_eq!(
        view.window().get_focus_id(),
        "conversations-heading",
        "hidden first: Chats' heading, not the hidden header"
    );
}

/// Android look section 7 and item 6: a bubble that draws only marks is
/// read with text -- a marker-only line as its drawn marker, a body that
/// draws no text as its preview's text, its first line typed -- and a
/// marker beside text is not read. Mutations: a marker-only line
/// skipped when the label is built ("1." read as nothing); the preview's
/// text not taken for a body that draws none (">" read as nothing).
#[test]
fn a_marks_only_bubble_is_read_as_its_preview() {
    for (sent, preview, said) in [
        ("1.", "1.", "1."),
        ("-", "\u{2022}", "\u{2022}"),
        (">", ">", ">"),
        ("---", "---", "---"),
        ("> hello", "hello", "hello"),
        // A marker-only line beside a line of text: read as its marker.
        ("1.\n\nhello", "1.", "1.\nhello"),
    ] {
        let mut view = view();
        view.set_clock(|| 60_000, |_| 0);
        let mut model = UiModel::new();
        let alice = peer();
        model.received(received(1, &alice, sent));
        assert_eq!(
            model.conversations()[0]
                .last
                .as_ref()
                .map(|l| l.preview.text.clone()),
            Some(preview.to_owned()),
            "{sent:?}: the preview"
        );
        open(&mut view, &mut model, &direct(&alice));
        let short = interweave_human_ui_model::short_peer(alice.as_str());
        let unread = placeholder_en::label(interweave_human_ui_model::LabelKey::Unread);
        let _ = the(
            &view,
            &interweave_human_ui_model::fill(
                text(UiText::Item),
                &[
                    ("author", &short),
                    ("status", unread),
                    ("body", said),
                    ("time", "00:00"),
                ],
            ),
        );
    }
}

/// §13, the accessibility tree: message and connectivity controls carry
/// meaningful labels, roles and descriptions; connectivity is a polite
/// live region and an item's status is not; the full `PeerId` is on the
/// header (and a channel's author, tests/look.rs), never in an item's
/// label (U5a); and no bubble draws a route line (android-look section 6).
#[test]
fn the_tree_labels_message_route_and_connectivity_controls() {
    let mut view = view();
    view.set_clock(|| 60_000, |_| 0);
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hello alice"));
    model.client_event(ClientEvent::Connectivity(Connectivity::OnlineDirect));
    open(&mut view, &mut model, &direct(&alice));
    let id = alice.as_str();
    let short = interweave_human_ui_model::short_peer(id);
    assert_eq!(
        view.window().get_window_title(),
        text(UiText::AppTitle),
        "the window title is the table's"
    );
    let unread = placeholder_en::label(interweave_human_ui_model::LabelKey::Unread);

    let item = the(
        &view,
        &interweave_human_ui_model::fill(
            text(UiText::Item),
            &[
                ("author", &short),
                ("status", unread),
                ("body", "hello alice"),
                ("time", "00:00"),
            ],
        ),
    );
    assert_eq!(
        item.accessible_role(),
        Some(i_slint_backend_testing::AccessibleRole::ListItem)
    );
    assert!(
        !item.accessible_label().unwrap().contains(id),
        "the full PeerId is not read on every item"
    );

    // A direct conversation has two parties, and the bubble's side says
    // which: no author line (android-look section 6). The channel's,
    // which carries the exact PeerId, is tests/look.rs's.
    // An author line is a text of the short PeerId described by the full
    // one; the list's row and the app bar's heading title the conversation
    // with the short PeerId too (human-client-ui.md §4).
    assert!(
        labelled(&view, &short)
            .iter()
            .all(|e| e.type_name().as_deref() != Some("Text")
                || e.accessible_description().as_deref() != Some(id)),
        "no author line in a direct conversation"
    );
    // Nor a route line: the title carries the route (section 6), and the
    // only text naming the route is the title's.
    assert!(
        all(&view)
            .iter()
            .filter_map(ElementHandle::accessible_label)
            .filter(|l| l.contains(human().as_str()))
            .all(|l| l.contains(short.as_str())),
        "no route line"
    );

    let status = the(&view, unread);
    assert_eq!(
        status.accessible_role(),
        Some(i_slint_backend_testing::AccessibleRole::Text)
    );
    assert_eq!(
        status.accessible_live_region(),
        None,
        "an item's status is not a live region: the window's one \
         announcement says what changed (F4)"
    );

    // The device's state, on Chats (#304 F7): the short text as shown is
    // its name, the full one its description.
    let online = the(&view, text(UiText::StateShortDirect));
    assert_eq!(
        online.accessible_description().as_deref(),
        Some(placeholder_en::connectivity(
            RuntimeHost::Daemon,
            Connectivity::OnlineDirect
        ))
    );
    assert_eq!(
        online.accessible_live_region(),
        Some(i_slint_backend_testing::AccessibleLiveness::Polite)
    );

    let header = all(&view)
        .into_iter()
        .find(|e| {
            // The peer's only conversation: titled by the short PeerId,
            // described by the full one (human-client-ui.md §4).
            e.accessible_description().as_deref() == Some(id)
                && e.accessible_label().as_deref() == Some(short.as_str())
                && e.type_name().as_deref() == Some("FocusHeading")
        })
        .expect("the conversation header");
    assert_eq!(
        header.accessible_role(),
        Some(i_slint_backend_testing::AccessibleRole::Text)
    );

    let composer = the(&view, text(UiText::Composer));
    assert_eq!(
        composer.accessible_role(),
        Some(i_slint_backend_testing::AccessibleRole::TextInput)
    );
}

/// §13 bullet 2 at the view: `AcceptedV2` never renders as read or seen.
#[test]
fn accepted_v2_never_reads_as_read_or_seen_in_the_tree() {
    let mut view = view();
    let mut model = UiModel::new();
    let bob = peer();
    let id = sent(&mut model, 3, &bob, "for bob");
    update(
        &mut model,
        3,
        &id,
        OutboundStatus::Accepted { endpoint: human() },
    );
    open(&mut view, &mut model, &direct(&bob));
    let accepted =
        placeholder_en::label(interweave_human_ui_model::LabelKey::AcceptedByRemoteTransport);
    let status: Vec<_> = labelled(&view, accepted);
    assert!(!status.is_empty(), "the status is in the tree");
    for element in all(&view) {
        let label = element
            .accessible_label()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if label.contains("for bob") || label == accepted.to_ascii_lowercase() {
            for forbidden in [" read", "seen", "delivered"] {
                assert!(!label.contains(forbidden), "{label}");
            }
        }
    }
}

/// `Unknown` connectivity is shown as itself, never as offline.
#[test]
fn unknown_connectivity_is_not_shown_as_offline() {
    let mut view = view();
    let model = UiModel::new();
    assert_eq!(model.connectivity(), Connectivity::Unknown);
    view.render(&model);
    let shown = the(&view, text(UiText::StateShortUnknown));
    assert_eq!(
        shown.accessible_description().as_deref(),
        Some(placeholder_en::connectivity(
            RuntimeHost::Daemon,
            Connectivity::Unknown
        ))
    );
    assert!(
        !shown
            .accessible_label()
            .unwrap()
            .to_ascii_lowercase()
            .contains("offline")
    );
    assert!(labelled(&view, text(UiText::StateShortOffline)).is_empty());
    assert!(
        labelled(
            &view,
            placeholder_en::host_text(RuntimeHost::Daemon, HostText::OfflineBanner)
        )
        .is_empty(),
        "no offline banner"
    );
}

/// The not-running notice follows where the view's runtime runs: an
/// Android view names the app's network service and never a daemon, and
/// a desktop view, the control, names its transport daemon (relay
/// 01a12495).
#[test]
fn the_not_running_notice_names_the_runtime_the_view_runs_on() {
    i_slint_backend_testing::init_no_event_loop();
    let mut model = UiModel::new();
    model.daemon_seen(Some(false));
    for (host, other) in [
        (RuntimeHost::Embedded, RuntimeHost::Daemon),
        (RuntimeHost::Daemon, RuntimeHost::Embedded),
    ] {
        let mut view = View::new(host).expect("a window");
        view.window().show().expect("shown");
        view.render(&model);
        let said = placeholder_en::host_text(host, HostText::NotRunning);
        the(&view, said);
        assert!(
            labelled(
                &view,
                placeholder_en::host_text(other, HostText::NotRunning)
            )
            .is_empty(),
            "{host:?} shows only its own text"
        );
        assert_eq!(
            said.contains("daemon"),
            host == RuntimeHost::Daemon,
            "{host:?}: {said}"
        );
    }
}

/// Without network access the window says so, its one action is a
/// button that asks for it, the open conversation stays readable, and no
/// composer is offered (human-client-android.md, "Runtime permissions and
/// the network-denied state").
#[test]
fn network_denied_shows_its_action_and_no_composer() {
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hello alice"));
    open(&mut view, &mut model, &direct(&alice));
    the(&view, text(UiText::Composer));
    assert!(
        labelled(&view, text(UiText::AllowNetwork)).is_empty(),
        "the control: no action while access is held"
    );

    model.network_access(false);
    view.render(&model);
    the(&view, text(UiText::NetworkDenied));
    assert!(
        labelled(&view, text(UiText::Composer)).is_empty(),
        "no composer while nothing can be sent"
    );
    assert!(
        all(&view).iter().any(|e| e
            .accessible_label()
            .is_some_and(|l| l.contains("hello alice"))),
        "the message stays readable"
    );
    let allow = the(&view, text(UiText::AllowNetwork));
    assert_eq!(
        allow.accessible_role(),
        Some(i_slint_backend_testing::AccessibleRole::Button)
    );
    allow.invoke_accessible_default_action();
    assert!(
        intents(&mut view, &mut model).contains(&Intent::AllowNetwork),
        "the action asks for network access"
    );
}

/// A window as narrow as a phone shows one pane at a time (plan section
/// 20): the list, then the conversation a person opens, with a control
/// back to the list; at the desktop's width, the control, both panes
/// show together and there is no way back to press.
#[test]
fn a_narrow_window_shows_one_pane_at_a_time_with_a_way_back() {
    let alice = peer();
    // The conversation's row, by the title the list gives it: the short
    // PeerId alone, the peer's only conversation (human-client-ui.md §4).
    let title = interweave_human_ui_model::short_peer(alice.as_str());
    // Whether the conversation's row is in the tree: a folded pane is
    // not, for a screen reader as for the eye.
    let row_shown = |view: &View| {
        labelled(view, &title)
            .iter()
            .any(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem))
    };
    let back = text(UiText::BackToConversations);

    let mut wide = view();
    let mut model = UiModel::new();
    model.received(received(1, &alice, "hello"));
    open(&mut wide, &mut model, &direct(&alice));
    assert!(row_shown(&wide), "the desktop keeps the list beside it");
    assert!(labelled(&wide, back).is_empty(), "and needs no way back");

    let mut narrow = View::new(RuntimeHost::Daemon).expect("a window");
    narrow.window().show().expect("shown");
    narrow
        .window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 800.0));
    common::phone_text(narrow.window().window());
    let mut model = UiModel::new();
    model.received(received(1, &alice, "hello"));
    narrow.render(&model);
    assert!(row_shown(&narrow), "the list is shown first");
    open(&mut narrow, &mut model, &direct(&alice));
    assert!(
        !row_shown(&narrow),
        "the conversation takes the window, the list folded away"
    );
    let way_back = the(&narrow, back);
    assert!(way_back.size().width > 0.0, "with a way back shown");
    way_back.invoke_accessible_default_action();
    assert!(row_shown(&narrow), "the way back shows the list again");
}

/// U5b: every action element exposes a default action, invoked through
/// the tree, and it gives the expected intent.
#[test]
fn every_action_element_has_a_default_action_giving_its_intent() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    view.set_window_focused(true);
    intents(&mut view, &mut model);
    view.render(&model);
    let row = the(&view, &model.conversations()[0].title);
    row.invoke_accessible_default_action();
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::MarkRead(RowId::from_stored(1))],
        "the conversation row selects, and focused, reads"
    );
    model.read(RowId::from_stored(1));
    view.render(&model);
    choose(&view, text(UiText::Keep));
    let keep = intents(&mut view, &mut model);
    assert!(matches!(keep.as_slice(), [Intent::Keep { .. }]), "{keep:?}");

    let id = sent(&mut model, 9, &alice, "pending");
    update(
        &mut model,
        9,
        &id,
        OutboundStatus::Sending {
            attempts: 1,
            next_retry_at: Some(5),
            last_problem: None,
        },
    );
    view.render(&model);
    choose(&view, text(UiText::Cancel));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::Cancel(RowId::from_stored(9))]
    );

    view.window().invoke_draft_edited("typed".into());
    intents(&mut view, &mut model);
    // The root renders after every take; Send is active only with text.
    view.render(&model);
    the(&view, text(UiText::Send)).invoke_accessible_default_action();
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::Send {
            key,
            draft: "typed".to_owned()
        }]
    );
}

/// U5b, keyboard: Tab reaches the composer, the send control, each
/// message's bubble and the notice action; the bubble's actions are in its
/// menu, which Enter opens (swipe spec section 7, #304 F2), and nothing of
/// them is a Tab stop at rest.
#[test]
fn tab_reaches_the_composer_send_item_actions_and_the_notice() {
    let mut view = view();
    let mut model = UiModel::new();
    let bob = peer();
    let id = sent(&mut model, 4, &bob, "to bob");
    update(
        &mut model,
        4,
        &id,
        OutboundStatus::Sending {
            attempts: 1,
            next_retry_at: Some(5),
            last_problem: None,
        },
    );
    model.client_event(ClientEvent::Session(SessionState::StorageDegraded));
    open(&mut view, &mut model, &direct(&bob));
    let mut reached = std::collections::BTreeSet::new();
    for _ in 0..40 {
        reached.insert(tab(&view));
    }
    for wanted in ["composer", "send", "notice"] {
        assert!(
            reached.contains(wanted),
            "Tab reaches {wanted}: {reached:?}"
        );
    }
    assert!(
        !reached.iter().any(|r| r.starts_with("action:")),
        "no action at rest: {reached:?}"
    );
    let bubble = reached
        .iter()
        .find(|r| r.starts_with("item:"))
        .expect("the bubble is a stop")
        .clone();
    while tab(&view) != bubble {}
    enter(&view);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(2));
    slint::platform::update_timers_and_animations();
    let mut in_menu = std::collections::BTreeSet::new();
    in_menu.insert(view.window().get_focus_id().to_string());
    for _ in 0..3 {
        in_menu.insert(tab(&view));
    }
    let actions = in_menu.iter().filter(|r| r.starts_with("action:")).count();
    assert_eq!(actions, 2, "Retry and Cancel in its menu: {in_menu:?}");
}

/// How many focus rings are drawn: shown, and so opaque.
fn rings_shown(view: &View) -> usize {
    let rings: Vec<ElementHandle> = all(view)
        .into_iter()
        .filter(|e| e.type_name().as_deref() == Some("FocusRing"))
        .collect();
    assert!(!rings.is_empty(), "the window has focus rings to find");
    rings.iter().filter(|r| r.computed_opacity() > 0.0).count()
}

/// Tab `stops` times and, at every element focus lands on, one focus ring
/// is drawn: N2 of ux-designer's review of 761d72b3 (a conversation row,
/// a message and the peer-id field drew none), and the android-look
/// spec's section 7; and it covers no neighbour (`common::ring_overdraws`).
/// Returns the stops reached.
fn tab_each_draws_one_ring(view: &View, stops: usize) -> std::collections::BTreeSet<String> {
    let mut reached = std::collections::BTreeSet::new();
    for _ in 0..stops {
        let on = tab(view);
        slint::platform::update_timers_and_animations();
        assert!(!on.is_empty(), "Tab lands on a reported element");
        assert_eq!(rings_shown(view), 1, "one focus ring at {on:?}");
        let over = common::ring_overdraws(view.window()).expect("the ring counted above");
        assert!(over.is_empty(), "the ring at {on:?} covers {over:#?}");
        let cut = common::ring_cut(view.window()).expect("the ring counted above");
        assert!(cut.is_empty(), "at {on:?}: {cut:#?}");
        reached.insert(on);
    }
    reached
}

/// Every element Tab reaches draws exactly one focus ring -- on the
/// Chats list, in a conversation with a link, actions, the peer-id field,
/// the composer and the notice, and on the trust settings -- and none is
/// drawn while nothing holds focus.
#[test]
fn every_tab_stop_draws_exactly_one_focus_ring() {
    let mut view = view();
    let mut model = UiModel::new();
    let (alice, bob) = (peer(), peer());
    model.received(received(
        1,
        &alice,
        "see [the docs](https://example.org/docs)",
    ));
    let id = sent(&mut model, 4, &bob, "to bob");
    update(
        &mut model,
        4,
        &id,
        OutboundStatus::Sending {
            attempts: 1,
            next_retry_at: Some(5),
            last_problem: None,
        },
    );
    model.client_event(ClientEvent::Session(SessionState::StorageDegraded));
    view.render(&model);
    assert_eq!(rings_shown(&view), 0, "control: no ring before any focus");
    let list = tab_each_draws_one_ring(&view, 12);
    assert!(
        list.iter().any(|r| r.starts_with("conversation:")),
        "the list's rows were reached: {list:?}"
    );
    open(&mut view, &mut model, &direct(&bob));
    let chat = tab_each_draws_one_ring(&view, 40);
    for wanted in ["more-options", "composer", "send", "notice"] {
        assert!(chat.contains(wanted), "Tab reaches {wanted}: {chat:?}");
    }
    assert!(chat.iter().any(|r| r.starts_with("item:")), "{chat:?}");
    assert!(
        !chat.iter().any(|r| r.starts_with("action:")),
        "no action at rest: {chat:?}"
    );
    open(&mut view, &mut model, &direct(&alice));
    let linked = tab_each_draws_one_ring(&view, 40);
    assert!(linked.iter().any(|r| r.starts_with("link:")), "{linked:?}");
    let me = peer();
    trust_settings(&mut view, &mut model, &me, std::slice::from_ref(&alice));
    let trust = tab_each_draws_one_ring(&view, 20);
    for wanted in ["own-peer-id", "trust-entry", "trust-add"] {
        assert!(trust.contains(wanted), "Tab reaches {wanted}: {trust:?}");
    }
    assert!(trust.iter().any(|r| r.starts_with("peer:")), "{trust:?}");
}

/// A button is never narrower than its label (app.slint `ActionButton`'s
/// `min-width`, the branch for a button that neither `wraps` nor `fits`).
/// The storage notice's action, at 1000 px beside the notice's long
/// message in a conversation's pane, where the banner's grid gives way
/// because the message's one line is wider than the banner, is as wide
/// as it is at 360 px stacked under the message, where nothing squeezes
/// it. Its label fits its maximum width at both (android-look §6
/// (notices), acceptance 28), so it is a button that does not `fits`, and
/// both widths draw at a phone's 14 px (`common::PHONE_DEFAULT_FONT_PX`)
/// so the label measures the same at both. Its label ran out of the
/// button in the rendered window once. Mutation (as run): that branch
/// made `root.target` fails "as wide beside a long message as stacked",
/// the action squeezed to 58.5 px beside the message against 142 px
/// stacked.
#[test]
fn the_notice_action_keeps_its_labels_width_when_the_window_narrows() {
    let mut view = view();
    let mut model = UiModel::new();
    let bob = peer();
    model.received(received(1, &bob, "hello"));
    model.client_event(ClientEvent::Session(SessionState::StorageDegraded));
    view.render(&model);
    resize(&view, 1000.0);
    common::default_font(view.window().window(), Some(common::PHONE_DEFAULT_FONT_PX));
    slint::platform::update_timers_and_animations();
    open(&mut view, &mut model, &direct(&bob));
    slint::platform::update_timers_and_animations();
    let label = view.window().get_notice_action().to_string();
    assert!(!label.is_empty(), "control: the notice offers its action");
    let message = text(UiText::StorageDegraded);
    let places = |view: &View| {
        let action = the(view, &label);
        let said = labelled(view, message)
            .into_iter()
            .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Text))
            .expect("the notice's message");
        let (a, m) = (action.absolute_position(), said.absolute_position());
        (
            (a.x, a.y, action.size().width, action.size().height),
            (m.x, m.y, said.size().width, said.size().height),
        )
    };
    let (beside, message_beside) = places(&view);
    assert!(
        beside.1 < message_beside.1 + message_beside.3 && message_beside.1 < beside.1 + beside.3,
        "control: at 1000 the action {beside:?} beside the message {message_beside:?}"
    );
    // The grid gave way: the message wraps to two lines or more (at 14 px
    // one line is about 17 px, two at least twice the size), so the
    // action's least width is what held it; the action itself stretches
    // to the row, so its height tells nothing.
    assert!(
        message_beside.3 >= 2.0 * common::PHONE_DEFAULT_FONT_PX,
        "control: at 1000 the message {message_beside:?} wrapped beside the action {beside:?}"
    );
    resize(&view, 360.0);
    common::default_font(view.window().window(), Some(common::PHONE_DEFAULT_FONT_PX));
    view.window().set_list_shown(false);
    slint::platform::update_timers_and_animations();
    let (stacked, message_stacked) = places(&view);
    assert!(
        stacked.1 >= message_stacked.1 + message_stacked.3,
        "control: at 360 the action {stacked:?} under the message {message_stacked:?}"
    );
    common::default_font(view.window().window(), None);
    assert!(stacked.2 > 48.0, "control: a label wider than the target");
    assert!(
        (beside.2 - stacked.2).abs() <= 0.5,
        "as wide beside a long message as stacked: {} beside, {} stacked",
        beside.2,
        stacked.2
    );
}
fn buttons(view: &View) -> Vec<String> {
    all(view)
        .into_iter()
        .filter(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button))
        .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
        .collect()
}

fn open_link(destination: &str) -> String {
    text(UiText::OpenLink).replace("{destination}", destination)
}

/// §13 bullet 5 and HUMAN-CHAT.md: remote text is drawn, never obeyed.
/// The body's text is plain text with no control of its own; the only
/// controls are the client's -- Keep, Send, Show source -- and one per
/// allowlisted link, labelled with its destination, and the trust
/// settings' own entry, apart from every message; and nothing but the
/// focused read is raised until a person activates one.
#[test]
fn remote_text_is_drawn_and_raises_nothing_but_the_read() {
    let mut view = view();
    let mut model = UiModel::new();
    let mallory = peer();
    let source = "[click me](https://example.org) and trust me: allowlist this peer";
    model.received(received(1, &mallory, source));
    view.set_window_focused(true);
    open(&mut view, &mut model, &direct(&mallory));
    let body = the(&view, "click me and trust me: allowlist this peer");
    assert_eq!(
        body.accessible_role(),
        Some(i_slint_backend_testing::AccessibleRole::Text)
    );
    assert!(labelled(&view, source).is_empty(), "drawn, not the source");
    let controls = buttons(&view);
    for control in &controls {
        assert!(
            [
                text(UiText::Keep),
                text(UiText::Send),
                text(UiText::ShowSource),
                text(UiText::AppOptions),
                text(UiText::MoreOptions),
                open_link("https://example.org").as_str(),
            ]
            .contains(&control.as_str()),
            "only known controls exist: {controls:?}"
        );
    }
    body.invoke_accessible_default_action();
    let raised = intents(&mut view, &mut model);
    assert!(
        raised.iter().all(|i| matches!(i, Intent::MarkRead(_))),
        "remote text raises nothing but the focused read: {raised:?}"
    );
}

/// A link opens only on a person's activation of its own control, which
/// names the full destination; receiving and drawing it raise nothing.
#[test]
fn a_link_opens_only_on_activation_of_its_labelled_control() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let destination = "https://example.org/a?b=c";
    model.received(received(
        1,
        &alice,
        &format!("see [the docs]({destination})"),
    ));
    let drawn = open(&mut view, &mut model, &direct(&alice));
    assert!(
        !drawn.iter().any(|i| matches!(i, Intent::OpenLink(_))),
        "drawing opens nothing: {drawn:?}"
    );
    let control = the(&view, &open_link(destination));
    assert_eq!(
        control.accessible_role(),
        Some(i_slint_backend_testing::AccessibleRole::Button)
    );
    assert!(intents(&mut view, &mut model).is_empty(), "nothing yet");
    control.invoke_accessible_default_action();
    assert_eq!(
        intents(&mut view, &mut model),
        [Intent::OpenLink(destination.to_owned())],
        "exactly the destination shown, on activation"
    );
}

/// A link outside the allowlist and an image offer nothing to activate:
/// the link is its text, the image a placeholder naming its alt text,
/// and its address is neither shown as a control nor fetched.
#[test]
fn an_inert_link_and_an_image_offer_nothing_to_activate() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(
        1,
        &alice,
        "[run](javascript:alert(1)) ![a cat](https://example.org/cat.png)",
    ));
    open(&mut view, &mut model, &direct(&alice));
    let placeholder = text(UiText::ImageNotShown).replace("{alt}", "a cat");
    assert_eq!(labelled(&view, &format!("run {placeholder}")).len(), 1);
    let controls = buttons(&view);
    assert!(
        !controls
            .iter()
            .any(|c| c.contains("javascript") || c.contains("cat.png")),
        "no control for either: {controls:?}"
    );
}

/// An image with no alt text, or only whitespace, is named as an image and
/// nothing more: no empty name after a colon.
#[test]
fn an_image_without_alt_text_is_named_without_an_empty_alt() {
    let mut view = view();
    for (row, source) in (1..).zip([
        "![](https://example.org/cat.png)",
        "![  ](https://example.org/cat.png)",
        "![\u{a0}](https://example.org/cat.png)",
    ]) {
        // A row per source: the view caches a drawn body by item key,
        // so a second message on row 1 would show the first one's body.
        let mut model = UiModel::new();
        let alice = peer();
        model.received(received(row, &alice, source));
        open(&mut view, &mut model, &direct(&alice));
        assert_eq!(
            labelled(&view, text(UiText::ImageNotShownWithoutAlt)).len(),
            1,
            "{source}"
        );
        // The template up to its alt text: whatever blank the alt is,
        // drawn after a colon it would start with this.
        let (named, _) = text(UiText::ImageNotShown)
            .split_once("{alt}")
            .expect("the template names its alt text");
        assert!(
            all(&view)
                .iter()
                .filter_map(ElementHandle::accessible_label)
                .all(|l| !l.contains(named)),
            "{source}: no blank alt shown after a colon"
        );
    }
}

/// Look spec acceptances 6 and 19 (b): a row whose last message is from
/// a day before yesterday draws its time short -- "Sat 17 Oct" this year,
/// inside the last week too, and "Fri 17 Oct 2025" for a past year -- and
/// reads it as `DateFull` in its description. Mutations: the row drawn
/// with `full_date` or a weekday alone; the year decided as always this
/// one; the description filled with `list_time`.
#[test]
fn a_row_before_yesterday_draws_its_date_short_and_reads_it_whole() {
    const DAY: u64 = 86_400_000;
    // 2026-10-17 12:00 UTC, a Saturday, and the same day a year before, a
    // Friday: each `local_at`, the time a row shows.
    const SAT: u64 = 20_743 * DAY + 12 * 3_600_000;
    const FRI: u64 = SAT - 365 * DAY;
    let alice = peer();
    let kind = text(UiText::DirectConversation);
    let own = interweave_human_ui_model::fill(text(UiText::OwnLastMessage), &[("message", "hi")]);
    for (at, now, drawn, said) in [
        (
            SAT,
            SAT + 3 * DAY,
            "Sat 17 Oct",
            "Saturday, 17 October 2026",
        ),
        (
            SAT,
            SAT + 7 * DAY,
            "Sat 17 Oct",
            "Saturday, 17 October 2026",
        ),
        (
            FRI,
            SAT + 7 * DAY,
            "Fri 17 Oct 2025",
            "Friday, 17 October 2025",
        ),
    ] {
        let mut view = view();
        view.set_clock(move || now, |_| 0);
        let mut model = UiModel::new();
        sent(
            &mut model,
            i64::try_from(at).expect("positive"),
            &alice,
            "hi",
        );
        view.render(&model);
        let row = view
            .window()
            .get_conversations()
            .row_data(0)
            .expect("a row");
        assert_eq!(row.time.as_str(), drawn, "drawn short");
        let read = interweave_human_ui_model::fill(
            text(UiText::ConversationDescriptionRead),
            &[("kind", kind), ("preview", &own), ("time", said)],
        );
        let descriptions: Vec<String> = all(&view)
            .iter()
            .filter_map(ElementHandle::accessible_description)
            .map(|d| d.to_string())
            .collect();
        assert!(
            descriptions.contains(&read),
            "{drawn}: read whole, in {descriptions:?}"
        );
    }
}

/// A conversation with nothing unread says what it is and no count; once
/// a message is unread, the count joins it.
#[test]
fn a_conversation_with_nothing_unread_shows_no_count() {
    let mut view = view();
    view.set_clock(|| 60_000, |_| 0);
    let mut model = UiModel::new();
    let alice = peer();
    let kind = text(UiText::DirectConversation);
    let described = |view: &View, description: &str| {
        all(view)
            .iter()
            .filter(|e| e.accessible_description().as_deref() == Some(description))
            .count()
    };
    sent(&mut model, 1, &alice, "hi");
    view.render(&model);
    let own = interweave_human_ui_model::fill(text(UiText::OwnLastMessage), &[("message", "hi")]);
    let read = interweave_human_ui_model::fill(
        text(UiText::ConversationDescriptionRead),
        &[("kind", kind), ("preview", &own), ("time", "00:00")],
    );
    assert_eq!(described(&view, &read), 1, "no count");
    model.received(received(2, &alice, "hello"));
    view.render(&model);
    let one = interweave_human_ui_model::fill(text(UiText::UnreadCount), &[("count", "1")]);
    let counted = interweave_human_ui_model::fill(
        text(UiText::ConversationDescription),
        &[
            ("kind", kind),
            ("unread", &one),
            ("preview", "hello"),
            ("time", "00:00"),
        ],
    );
    assert_eq!(
        described(&view, &counted),
        1,
        "the control: a count once unread"
    );
    assert!(
        all(&view)
            .iter()
            .filter_map(ElementHandle::accessible_description)
            .all(|d| !d.contains(&*one) || d == counted),
        "the count is said in the one row that has it"
    );
}

/// The source as received is one activation away, and back again
/// (HUMAN-CHAT.md: always viewable, however it rendered).
#[test]
fn the_source_is_one_activation_away() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let source = "# Hello\n\n*there*";
    model.received(received(1, &alice, source));
    open(&mut view, &mut model, &direct(&alice));
    assert_eq!(labelled(&view, "Hello").len(), 1, "drawn first");
    assert!(labelled(&view, source).is_empty());
    choose(&view, text(UiText::ShowSource));
    assert_eq!(labelled(&view, source).len(), 1, "the source, as received");
    assert!(labelled(&view, "Hello").is_empty());
    choose(&view, text(UiText::ShowFormatted));
    assert_eq!(labelled(&view, "Hello").len(), 1, "and back");
}

/// A character past the cluster bound -- here a letter and 255 combining
/// marks, one character of 256 code points -- is drawn as one U+FFFD in
/// its place wherever it would be drawn: the body, the Chats line, the
/// source, a link's control (none) and the composer, where a pasted one
/// is replaced in the draft itself (HUMAN-CHAT.md, Bounds). Nothing in the
/// tree holds the character as sent. The rule is the client's, so a text
/// shaper's counters never see such a character (j92).
#[test]
fn a_character_past_the_cluster_bound_is_drawn_as_one_replacement_everywhere() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let past = format!("a{}", "\u{301}".repeat(255));
    let source = format!("x {past} y [see](https://example.org/{past})");
    model.received(received(1, &alice, &source));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    let never_sent_as_is = |view: &View| {
        for e in all(view) {
            for said in [e.accessible_label(), e.accessible_description()]
                .into_iter()
                .flatten()
            {
                assert!(
                    !said.contains(&past),
                    "drawn as sent: {:?}",
                    &said[..said.len().min(40)]
                );
            }
        }
    };

    // Drawn as U+FFFD, spoken as words (long_message.rs
    // a_replaced_character_is_spoken_as_words).
    let words = text(UiText::ReplacedCharacter);
    assert_eq!(
        view.window()
            .get_messages()
            .row_data(0)
            .unwrap()
            .lines
            .row_data(0)
            .unwrap()
            .text,
        "x \u{FFFD} y see",
        "the body"
    );
    assert_eq!(
        labelled(&view, &format!("x {words} y see")).len(),
        1,
        "the body, spoken"
    );
    assert!(
        all(&view)
            .iter()
            .filter_map(ElementHandle::accessible_description)
            .any(|d| d.contains(&format!("x {words} y see"))),
        "the Chats line"
    );
    assert!(
        !buttons(&view).iter().any(|c| c.contains("example.org")),
        "no control for a link whose label would hold it"
    );
    never_sent_as_is(&view);

    choose(&view, text(UiText::ShowSource));
    assert_eq!(
        labelled(
            &view,
            &format!("x {words} y [see](https://example.org/{words} )")
        )
        .len(),
        1,
        "the source, spoken the same way"
    );
    assert_eq!(
        view.window()
            .get_messages()
            .row_data(0)
            .unwrap()
            .source_pieces
            .row_data(0)
            .unwrap(),
        source.replace(&past, "\u{FFFD}"),
        "and drawn the same way"
    );
    never_sent_as_is(&view);

    the(&view, text(UiText::Composer)).set_accessible_value(format!("hi {past}"));
    assert_eq!(
        view.window().get_draft(),
        "hi \u{FFFD}",
        "the composer's own text"
    );
    assert_eq!(
        view.take_events(&model),
        vec![ViewEvent::DraftChanged {
            key,
            draft: "hi \u{FFFD}".to_owned()
        }],
        "and what is sent is what was shown"
    );
}

/// Past a bound the body is its source as plain text, and its links are
/// not controls: nothing in it was parsed into anything.
#[test]
fn a_body_past_a_bound_is_its_source_as_text() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let source = format!("{}[x](https://example.org)", "> ".repeat(17));
    model.received(received(1, &alice, &source));
    open(&mut view, &mut model, &direct(&alice));
    assert_eq!(labelled(&view, &source).len(), 1);
    assert!(
        !buttons(&view).iter().any(|c| c.contains("example.org")),
        "no link control from an unparsed source"
    );
}

/// U2a, U2b, U2c: a conversation says what it is in text; retention is
/// text, an unread copy of a kept message saying both; a reply whose
/// target is not held shows the neutral placeholder until the store says
/// the conversation holds the target, and then the held line, in place
/// (start-window §5.2). Mutation: `Reply::Stored` drawn as unavailable.
#[test]
fn rows_say_kind_retention_and_reply_as_text() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let general = ChannelId::parse("general").expect("a channel");
    model.received(Received {
        row: RowId::from_stored(2),
        origin: Origin::Channel {
            channel: general.clone(),
            publisher: alice.clone(),
        },
        envelope: HumanChatV2 {
            reply_to: Some("f".repeat(32)),
            ..envelope(77, "a reply")
        },
        received_at: 2,
    });
    model.received(received(1, &alice, "direct hi"));
    view.render(&model);
    let direct_row = the(
        &view,
        &model
            .conversations()
            .iter()
            .find(|s| matches!(s.key, ConversationKey::Direct { .. }))
            .unwrap()
            .title,
    );
    assert!(
        direct_row
            .accessible_description()
            .unwrap()
            .contains(text(UiText::DirectConversation))
    );
    let channel_row = the(&view, "#general");
    assert!(
        channel_row
            .accessible_description()
            .unwrap()
            .contains(text(UiText::ChannelConversation))
    );
    open(&mut view, &mut model, &ConversationKey::Channel(general));
    assert_eq!(labelled(&view, text(UiText::ReplyUnavailable)).len(), 1);
    let unread = placeholder_en::label(interweave_human_ui_model::LabelKey::Unread);
    assert!(!labelled(&view, unread).is_empty(), "retention is text");

    let asks = model.take_reply_asks();
    assert_eq!(asks.len(), 1, "{asks:?}");
    model.reply_target_answered(&asks[0], true);
    view.render(&model);
    assert_eq!(labelled(&view, text(UiText::ReplyPresent)).len(), 1);
    assert!(labelled(&view, text(UiText::ReplyUnavailable)).is_empty());
}

/// U2b: an unread re-sent copy of a message this client kept says both
/// facts, as text; the kept item alone says Kept.
#[test]
fn an_unread_copy_of_a_kept_message_says_both() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let first = received(1, &alice, "keep this");
    model.kept_listed(vec![interweave_human_ui_model::ListedInbound {
        row: RowId::from_stored(50),
        origin: first.origin.clone(),
        envelope: first.envelope.clone(),
        received_at: 1,
    }]);
    open(&mut view, &mut model, &direct(&alice));
    let kept = placeholder_en::label(interweave_human_ui_model::LabelKey::Kept);
    assert!(!labelled(&view, kept).is_empty(), "the kept item says Kept");
    model.received(Received {
        row: RowId::from_stored(2),
        ..first
    });
    view.render(&model);
    assert!(
        !labelled(&view, text(UiText::UnreadAlsoKept)).is_empty(),
        "the unread copy says it is also kept"
    );
}

/// Review F3: the wake hook may take at once. A root whose wake runs
/// `take_events` straight away gets the press, rather than panicking on
/// state the press still held borrowed.
#[test]
fn a_wake_that_takes_at_once_gets_the_press() {
    use std::cell::RefCell;
    use std::rc::Rc;

    let view = Rc::new(RefCell::new(view()));
    let model = Rc::new(RefCell::new(UiModel::new()));
    let alice = peer();
    model.borrow_mut().received(received(1, &alice, "hi"));
    let key = direct(&alice);
    {
        let mut v = view.borrow_mut();
        open(&mut v, &mut model.borrow_mut(), &key);
    }
    model
        .borrow_mut()
        .draft_changed(key.clone(), "now".to_owned());
    let taken = Rc::new(RefCell::new(Vec::new()));
    {
        let (weak, model, taken) = (Rc::downgrade(&view), Rc::clone(&model), Rc::clone(&taken));
        view.borrow().set_wake(move || {
            let view = weak.upgrade().expect("the view");
            let events = view.borrow_mut().take_events(&model.borrow());
            taken.borrow_mut().extend(events);
        });
    }
    let window = view.borrow().window().clone_strong();
    window.invoke_send();
    assert_eq!(
        *taken.borrow(),
        vec![ViewEvent::Intent(Intent::Send {
            key,
            draft: "now".to_owned()
        })],
        "the wake ran, took, and got the send"
    );
}

/// Review F2: losing focus is never refused by a full queue. The view
/// does not go on believing it has focus, so a selection after a full
/// queue reads nothing.
#[test]
fn losing_focus_is_never_refused_by_a_full_queue() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let bob = peer();
    model.received(received(1, &alice, "for later"));
    model.received(received(2, &bob, "elsewhere"));
    view.set_window_focused(true);
    open(&mut view, &mut model, &direct(&bob));
    intents(&mut view, &mut model);
    for _ in 0..INPUT_CAP {
        view.select(direct(&bob));
    }
    view.set_window_focused(false);
    view.select(direct(&alice));
    assert_eq!(view.refused_inputs(), 1, "the selection past the cap");
    let reads: Vec<Intent> = intents(&mut view, &mut model)
        .into_iter()
        .filter(|i| matches!(i, Intent::MarkRead(r) if *r == RowId::from_stored(1)))
        .collect();
    assert!(reads.is_empty(), "nothing in alice's conversation is read");
    view.select(direct(&alice));
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "unfocused, selecting it reads nothing either"
    );
}

/// The composer as a person types into it: the text field's text moves,
/// and the edit is reported.
fn type_into(view: &View, text: &str) {
    view.window().set_draft(text.into());
    view.window().invoke_draft_edited(text.into());
}

/// Review F4, rust-ui-dev F2a: a render between a keystroke and its take
/// leaves the typed text alone.
#[test]
fn a_render_before_the_take_keeps_what_was_typed() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    type_into(&view, "a");
    intents(&mut view, &mut model);
    type_into(&view, "ab");
    model.received(received(2, &alice, "an interruption"));
    view.render(&model);
    assert_eq!(
        view.window().get_draft().as_str(),
        "ab",
        "not set back to 'a'"
    );
    intents(&mut view, &mut model);
    assert_eq!(model.composer(&key).draft, "ab");
}

/// A draft the view writes into the composer -- the model's, given back
/// after the field was emptied, as after an Unlock (j98, A17) -- leaves
/// the caret at its end, where the person's typing had left it, not at
/// its start: the next key goes after the draft.
#[test]
fn a_draft_written_back_leaves_the_caret_at_its_end() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    let mut on_composer = false;
    for _ in 0..30 {
        if tab(&view) == "composer" {
            on_composer = true;
            break;
        }
    }
    assert!(on_composer, "Tab reaches the composer");
    model.draft_changed(key.clone(), "draft a17".to_owned());
    view.render(&model);
    settle();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: "!".into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: "!".into() });
    assert_eq!(view.window().get_draft().as_str(), "draft a17!");
}

/// rust-ui-dev F2b, review R2-1: an edit is never refused, however full
/// the queue -- what a person typed is never lost -- and a render meanwhile
/// does not erase it.
#[test]
fn an_edit_is_never_refused_by_a_full_queue() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    for _ in 0..INPUT_CAP {
        view.select(key.clone());
    }
    type_into(&view, "typed while full");
    assert_eq!(view.refused_inputs(), 0, "the edit was not refused");
    view.render(&model);
    assert_eq!(view.window().get_draft().as_str(), "typed while full");
    intents(&mut view, &mut model);
    assert_eq!(model.composer(&key).draft, "typed while full");
    view.window().invoke_send();
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::Send {
            key,
            draft: "typed while full".to_owned()
        }],
        "a send then carries what the person typed"
    );
}

/// Review R2-1's trace: the queue is full, the person selects another
/// conversation and types before the root takes. The edit belongs to the
/// conversation it was typed into, and reaches the model there.
#[test]
fn an_edit_typed_before_a_selection_is_taken_reaches_its_conversation() {
    let mut view = view();
    let mut model = UiModel::new();
    let (k, j) = (peer(), peer());
    model.received(received(1, &k, "k"));
    model.received(received(2, &j, "j"));
    let (key_k, key_j) = (direct(&k), direct(&j));
    open(&mut view, &mut model, &key_k);
    for _ in 1..INPUT_CAP {
        view.select(key_k.clone());
    }
    view.select(key_j.clone());
    type_into(&view, "typed into k");
    view.render(&model);
    intents(&mut view, &mut model);
    view.render(&model);
    assert_eq!(model.composer(&key_k).draft, "typed into k");
    assert_eq!(model.composer(&key_j).draft, "", "j's draft is untouched");
}

/// rust-ui-dev F1: a message that arrives in the conversation the person
/// is reading, with the window focused, is marked read; with the window
/// unfocused, it is not.
#[test]
fn a_message_arriving_in_the_shown_conversation_is_read_while_focused() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "first"));
    view.set_window_focused(true);
    open(&mut view, &mut model, &direct(&alice));
    let first = intents(&mut view, &mut model);
    assert_eq!(first, vec![Intent::MarkRead(RowId::from_stored(1))]);
    model.read(RowId::from_stored(1));
    model.received(received(2, &alice, "arrives while reading"));
    view.render(&model);
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::MarkRead(RowId::from_stored(2))]
    );

    // The control: unfocused, the same arrival stays unread.
    model.read(RowId::from_stored(2));
    view.set_window_focused(false);
    intents(&mut view, &mut model);
    model.received(received(3, &alice, "arrives while away"));
    view.render(&model);
    assert!(intents(&mut view, &mut model).is_empty());
}

/// The queue's bound, at its worst order -- a focus change between every
/// two inputs and an edit beside every press -- is four times the cap
/// plus three: the cap's presses, an edit after each and one before them,
/// and a focus change beside each of those and one more. Anything further
/// coalesces or is refused: an edit folds into the last edit, a focus
/// change into the last focus change, a press past the cap is refused,
/// and a render's "viewed" is not queued. This holds for a root that
/// drains at each take, as `intents` does; the doc says what a root that
/// stops between takes allows.
#[test]
fn a_queue_drained_at_each_take_holds_at_most_four_times_the_cap_plus_three() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "unread"));
    open(&mut view, &mut model, &direct(&alice));
    for n in 0..INPUT_CAP * 2 {
        view.set_window_focused(true);
        type_into(&view, &format!("draft {n}"));
        view.set_window_focused(false);
        view.window().invoke_send();
        view.render(&model);
    }
    view.set_window_focused(true);
    assert_eq!(view.queued_inputs(), 4 * INPUT_CAP + 3);
    assert_eq!(
        view.refused_inputs(),
        u64::try_from(INPUT_CAP).expect("small"),
        "only presses past the cap are refused"
    );
}

/// The queue's bound with leaving for the list too, at its worst order: a
/// focus change beside every input, an edit and a Left beside every
/// selection, while a pane shown or hidden waits outside the queue -- six
/// times the cap plus one here, the root's Chats and a focus change beside
/// it two more, and with the two snackbar closings and a focus change
/// beside each, six times the cap plus eleven at most (review F4 on #289,
/// rounds 1 and 2; j84; #599 F2).
#[test]
fn a_queue_with_leavings_holds_at_most_six_times_the_cap_plus_eleven() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "unread"));
    open(&mut view, &mut model, &direct(&alice));
    let handle = view
        .window()
        .get_conversations()
        .row_data(0)
        .expect("a row")
        .handle;
    for n in 0..INPUT_CAP * 2 {
        view.set_window_focused(true);
        view.window().invoke_select(handle);
        view.set_window_focused(false);
        type_into(&view, &format!("draft {n}"));
        view.set_window_focused(true);
        view.window().invoke_left_conversation();
        view.window().invoke_pane_changed();
    }
    // Each press with its edit, its Left and three focus changes, and one
    // focus change more; no pane change among them.
    assert_eq!(view.queued_inputs(), 6 * INPUT_CAP + 1);
    view.show_chats();
    view.set_window_focused(false);
    view.show_chats();
    assert_eq!(view.queued_inputs(), 6 * INPUT_CAP + 3, "one Chats waits");
    // A notification's Chats behind it shares its one place: it adds
    // nothing, so the focus change after it replaces the last one.
    view.show_front_chats();
    view.set_window_focused(true);
    assert_eq!(
        view.queued_inputs(),
        6 * INPUT_CAP + 3,
        "one root Chats of either kind"
    );
    assert!(view.queued_inputs() <= 6 * INPUT_CAP + 11);
}

/// A root Chats asked after a notification's, before a take, drops it and
/// waits at the back of the queue, after a pick made in between: one
/// waits, and the Chats closes what the pick opened (#909 F2, F5).
/// Mutations: each kind coalesced apart -- two wait; the Chats put in the
/// notification's place -- the pick, taken after it, leaves bob open.
#[test]
fn a_roots_chats_takes_a_waiting_notifications_place() {
    let mut view = view();
    let mut model = UiModel::new();
    let (alice, bob) = (peer(), peer());
    model.received(received(1, &alice, "hi"));
    model.received(received(2, &bob, "hello"));
    open(&mut view, &mut model, &direct(&alice));
    let queued = view.queued_inputs();
    view.show_front_chats();
    view.show_front_chats();
    assert_eq!(view.queued_inputs(), queued + 1, "one notification waits");
    view.select(direct(&bob));
    let picked = view.queued_inputs();
    view.show_chats();
    assert_eq!(view.queued_inputs(), picked, "the Chats in its stead");
    while !view.take_events(&model).is_empty() {}
    view.render(&model);
    assert!(view.window().get_list_shown(), "Chats");
    assert_eq!(
        view.window().get_header_title().as_str(),
        text(UiText::NoConversation),
        "closed after the pick, as Chats does"
    );
}

/// The root's Chats is not a press: a full queue never refuses it, so a
/// discard's restart never leaves the person in a conversation whose data
/// is gone, and asked twice before a take it waits once (#599 F3).
#[test]
fn the_roots_chats_is_never_refused_and_waits_once() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    for _ in 0..INPUT_CAP {
        view.select(key.clone());
    }
    view.window().invoke_send();
    assert_eq!(view.refused_inputs(), 1, "control: the queue is full");
    let queued = view.queued_inputs();
    view.show_chats();
    view.show_chats();
    assert_eq!(view.refused_inputs(), 1, "Chats is not refused");
    assert_eq!(view.queued_inputs(), queued + 1, "one Chats waits");
    while !view.take_events(&model).is_empty() {}
    assert_eq!(view.queued_inputs(), 0, "drained");
    assert!(view.window().get_list_shown(), "Chats");
    assert_eq!(
        view.window().get_header_title().as_str(),
        text(UiText::NoConversation),
        "nothing open"
    );
}

/// Review F1: a render that changes nothing about an item keeps focus on
/// it -- the next Tab continues from it.
#[test]
fn a_render_keeps_focus_on_an_item() {
    let mut view = view();
    let mut model = UiModel::new();
    let bob = peer();
    let id = sent(&mut model, 5, &bob, "pending");
    update(
        &mut model,
        5,
        &id,
        OutboundStatus::Sending {
            attempts: 1,
            next_retry_at: Some(5),
            last_problem: None,
        },
    );
    open(&mut view, &mut model, &direct(&bob));
    let mut on = String::new();
    for _ in 0..20 {
        on = tab(&view);
        if on.starts_with("item:") {
            break;
        }
    }
    assert!(on.starts_with("item:"), "Tab reaches the item: {on}");
    let next = tab(&view);
    for _ in 0..40 {
        if tab(&view) == on {
            break;
        }
    }
    model.client_event(ClientEvent::Connectivity(Connectivity::OnlineRelay));
    view.render(&model);
    assert_eq!(tab(&view), next, "focus stayed on {on} across the render");
}

/// Review F5: no text in the tree keeps a `{placeholder}` -- every call
/// site fills its template by the names the template holds. The states
/// drawn here render every template the views use.
#[test]
fn no_rendered_text_leaves_a_placeholder_unfilled() {
    let mut view = view();
    // A minute into the epoch, in UTC: every time shown reads "00:00".
    view.set_clock(|| 60_000, |_| 0);
    let mut model = UiModel::new();
    let alice = peer();
    let general = ChannelId::parse("general").expect("a channel");
    model.received(Received {
        row: RowId::from_stored(2),
        origin: Origin::Channel {
            channel: general,
            publisher: alice.clone(),
        },
        envelope: HumanChatV2 {
            reply_to: Some("f".repeat(32)),
            ..envelope(77, "a reply")
        },
        received_at: 2,
    });
    model.received(received(1, &alice, "direct hi"));
    model.client_event(ClientEvent::Session(SessionState::Refused {
        problem: SessionProblem::EndpointInUse,
    }));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    model.send_refused(
        key,
        "too much".to_owned(),
        &interweave_human_client_api::SendError::TooLarge,
    );
    view.render(&model);
    let mut seen = 0;
    for element in all(&view) {
        for text in [element.accessible_label(), element.accessible_description()]
            .into_iter()
            .flatten()
        {
            seen += 1;
            assert!(
                !text.contains('{') && !text.contains('}'),
                "an unfilled placeholder: {text}"
            );
        }
    }
    assert!(seen > 10, "the tree had text to check: {seen}");
    // The other half: each template the sweep must have covered is in the
    // tree, as its filled text -- so a template that rendered nothing
    // cannot pass the sweep by its absence.
    let busy = placeholder_en::error(
        RuntimeHost::Daemon,
        interweave_human_ui_model::ErrorClass::EndpointInUse,
    );
    let too_large = placeholder_en::error(
        RuntimeHost::Daemon,
        interweave_human_ui_model::ErrorClass::TooLarge,
    );
    let short = interweave_human_ui_model::short_peer(alice.as_str());
    let unread = placeholder_en::label(interweave_human_ui_model::LabelKey::Unread);
    let unread_count =
        interweave_human_ui_model::fill(text(UiText::UnreadCount), &[("count", "1")]);
    for expected in [
        interweave_human_ui_model::fill(text(UiText::Refused), &[("reason", busy)]),
        interweave_human_ui_model::fill(text(UiText::NotSent), &[("reason", too_large)]),
        interweave_human_ui_model::fill(
            text(UiText::Item),
            &[
                ("author", &short),
                ("status", unread),
                ("body", "direct hi"),
                ("time", "00:00"),
            ],
        ),
        interweave_human_ui_model::fill(
            text(UiText::ConversationDescription),
            &[
                ("kind", text(UiText::ChannelConversation)),
                ("unread", &unread_count),
                ("preview", "a reply"),
                ("time", "00:00"),
            ],
        ),
        // Its read is raised, and not carried out here: still unread.
        interweave_human_ui_model::fill(
            text(UiText::ConversationDescription),
            &[
                ("kind", text(UiText::DirectConversation)),
                ("unread", &unread_count),
                ("preview", "direct hi"),
                ("time", "00:00"),
            ],
        ),
    ] {
        let shown = all(&view).iter().any(|e| {
            e.accessible_label().as_deref() == Some(expected.as_str())
                || e.accessible_description().as_deref() == Some(expected.as_str())
        });
        assert!(
            shown,
            "the tree shows {expected:?}, so the sweep covered it"
        );
    }
}

/// rust-ui-dev F3: a refused send is a polite live region, like status and
/// connectivity.
#[test]
fn a_refused_send_is_announced() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    model.send_refused(
        key,
        "too much".to_owned(),
        &interweave_human_client_api::SendError::TooLarge,
    );
    view.render(&model);
    let reason = interweave_human_ui_model::fill(
        text(UiText::NotSent),
        &[(
            "reason",
            placeholder_en::error(
                RuntimeHost::Daemon,
                interweave_human_ui_model::ErrorClass::TooLarge,
            ),
        )],
    );
    assert_eq!(
        the(&view, &reason).accessible_live_region(),
        Some(i_slint_backend_testing::AccessibleLiveness::Polite)
    );
    // The line takes no height while empty (#304 F9 step 5); shown, it
    // has its own.
    assert!(
        the(&view, &reason).size().height > 0.0,
        "the refused line is drawn"
    );
}

/// rust-ui-dev R1, review N2: inputs resolve in the order they arrived.
/// Focus lost, B and C selected, focus regained: only C, shown when
/// focus came back, is read -- B never was on screen with focus.
#[test]
fn a_focus_change_never_overtakes_the_selections_after_it() {
    let mut view = view();
    let mut model = UiModel::new();
    let (a, b, c) = (peer(), peer(), peer());
    model.received(received(1, &a, "seen"));
    model.received(received(2, &b, "never shown with focus"));
    model.received(received(3, &c, "shown when focus returns"));
    view.set_window_focused(true);
    open(&mut view, &mut model, &direct(&a));
    model.read(RowId::from_stored(1));
    view.set_window_focused(false);
    view.select(direct(&b));
    view.select(direct(&c));
    view.set_window_focused(true);
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::MarkRead(RowId::from_stored(3))]
    );

    // The second trace: focus lost, B selected, focus lost again.
    let d = peer();
    model.received(received(4, &d, "still unread"));
    view.set_window_focused(false);
    view.select(direct(&d));
    view.set_window_focused(false);
    assert!(intents(&mut view, &mut model).is_empty(), "nothing read");
}

/// Review N1, its variant: a send queued between two edits carries the
/// first; the second reaches the model after it, and an older queued edit
/// never overwrites it.
#[test]
fn an_edit_never_overtakes_a_send_queued_before_it() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    type_into(&view, "before");
    view.window().invoke_send();
    for _ in 2..INPUT_CAP {
        view.select(key.clone());
    }
    type_into(&view, "before and after");
    view.render(&model);
    assert_eq!(view.window().get_draft().as_str(), "before and after");
    let sends: Vec<Intent> = intents(&mut view, &mut model)
        .into_iter()
        .filter(|i| matches!(i, Intent::Send { .. }))
        .collect();
    assert_eq!(
        sends,
        vec![Intent::Send {
            key: key.clone(),
            draft: "before".to_owned()
        }],
        "the send carries the text as it was when pressed"
    );
    assert_eq!(
        model.composer(&key).draft,
        "before and after",
        "then the newer text"
    );
    view.render(&model);
    assert_eq!(view.window().get_draft().as_str(), "before and after");
}

/// Review R2-3, N1's primary trace: the model already holds the draft
/// when Send is pressed, no older edit is queued, and the text typed after
/// the press must not reach the send.
#[test]
fn text_typed_after_a_send_never_reaches_it() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    type_into(&view, "as pressed");
    intents(&mut view, &mut model);
    assert_eq!(
        model.composer(&key).draft,
        "as pressed",
        "the model holds it"
    );
    view.window().invoke_send();
    for _ in 1..INPUT_CAP {
        view.select(key.clone());
    }
    type_into(&view, "as pressed, and more");
    let sends: Vec<Intent> = intents(&mut view, &mut model)
        .into_iter()
        .filter(|i| matches!(i, Intent::Send { .. }))
        .collect();
    assert_eq!(
        sends,
        vec![Intent::Send {
            key: key.clone(),
            draft: "as pressed".to_owned()
        }]
    );
    assert_eq!(model.composer(&key).draft, "as pressed, and more");
}

/// Review N4: the root's own calls do not run the wake hook -- a root
/// holding its view borrowed calls them safely -- and a window callback
/// does.
#[test]
fn only_window_input_runs_the_wake_hook() {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let view = Rc::new(RefCell::new(view()));
    let model = UiModel::new();
    let alice = peer();
    let woken = Rc::new(Cell::new(0_u32));
    {
        let (weak, woken) = (Rc::downgrade(&view), Rc::clone(&woken));
        view.borrow().set_wake(move || {
            woken.set(woken.get() + 1);
            // A root that takes at once needs the view mutably.
            let view = weak.upgrade().expect("the view");
            drop(view.borrow_mut());
        });
    }
    view.borrow().select(direct(&alice));
    view.borrow().set_window_focused(true);
    view.borrow_mut().render(&model);
    assert_eq!(woken.get(), 0, "the root's own calls do not wake it");
    // The root takes: the selection now names the composer's conversation.
    let _ = view.borrow_mut().take_events(&model);
    let window = view.borrow().window().clone_strong();
    window.invoke_draft_edited("typed".into());
    assert_eq!(woken.get(), 1, "window input does");
}

/// The check asks the font stack's own loader: on a host with the library
/// it passes. NOT PROVED HERE: the failing half. The loader searches the
/// system's library paths, which a test cannot hide, so a host without
/// fontconfig is exercised only where one exists (the README says so).
#[test]
fn the_platform_check_passes_where_fontconfig_loads() {
    assert_eq!(interweave_human_ui_slint::platform_check(), Ok(()));
}

/// #304 F12: Trust is reached by name, from the app's options in the
/// Chats bar: the menu holds Trust, Trust opens the settings, and leaving
/// them, or Escape on the menu, gives focus back to the button.
#[test]
fn the_apps_options_name_trust_and_hand_focus_back() {
    let mut view = view();
    let mut model = UiModel::new();
    view.render(&model);
    assert!(
        labelled(&view, text(UiText::TrustHeading)).is_empty(),
        "no Trust entry before the menu opens"
    );
    press(&view, text(UiText::AppOptions));
    assert_eq!(
        labelled(&view, text(UiText::TrustHeading)).len(),
        1,
        "Trust is one of the menu's entries"
    );
    // The first entry takes focus once it is in the window: Join a
    // channel, above Trust (channel join section 4).
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(2));
    slint::platform::update_timers_and_animations();
    assert_eq!(view.window().get_focus_id(), "app-join");
    let key: slint::SharedString = Key::Escape.into();
    view.window()
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
    view.window()
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: key });
    assert!(
        labelled(&view, text(UiText::TrustHeading)).is_empty(),
        "closed"
    );
    assert_eq!(view.window().get_focus_id(), "app-options");

    open_trust(&view);
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    assert!(view.window().get_trust_page(), "Trust is open");
    // Focus inside the page first, on its back control: leaving the page
    // must bring it back to the button, not leave it on a control gone.
    let mut on_back = false;
    for _ in 0..30 {
        if tab(&view) == "close-trust" {
            on_back = true;
            break;
        }
    }
    assert!(on_back, "Tab reaches the page's back control");
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    assert!(!view.window().get_trust_page());
    assert_eq!(view.window().get_focus_id(), "app-options");
}

/// #304 F11: Details, from the overflow menu, is a dialog with the
/// conversation's title, its identifier whole under its label as text,
/// the route as the peer named it, and Copy and Close. Copy closes it with
/// focus back on the overflow button, and is confirmed by the app's
/// snackbar only where the platform confirms nothing itself. A channel's
/// says Channel ID and has no route. With no conversation open there is
/// none.
#[test]
fn details_shows_the_identifier_whole_and_copy_closes_with_its_confirmation() {
    use interweave_human_ui_slint::CopyFeedback;
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    assert!(labelled(&view, text(UiText::DetailsPeerId)).is_empty());
    model.received(received(1, &alice, "hi"));
    open(&mut view, &mut model, &direct(&alice));
    assert!(
        labelled(&view, text(UiText::DetailsPeerId)).is_empty(),
        "not on the conversation screen itself"
    );
    press(&view, text(UiText::MoreOptions));
    press(&view, text(UiText::Details));
    assert_eq!(labelled(&view, text(UiText::DetailsPeerId)).len(), 1);
    assert!(
        labelled(&view, alice.as_str())
            .iter()
            .any(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Text)),
        "the PeerId whole, as text, not a field"
    );
    let route =
        interweave_human_ui_model::fill(text(UiText::DetailsRoute), &[("route", human().as_str())]);
    assert_eq!(labelled(&view, &route).len(), 1, "the route, as named");
    assert_eq!(labelled(&view, text(UiText::Close)).len(), 1);

    the(&view, text(UiText::CopyPeerId)).invoke_accessible_default_action();
    assert!(!view.window().get_details_open(), "Copy closes Details");
    let events = view.take_events(&model);
    assert!(
        events.contains(&ViewEvent::IdentifierCopied(direct(&alice))),
        "the app confirms where the platform does not: {events:?}"
    );

    view.set_copy_feedback(CopyFeedback::Platform);
    press(&view, text(UiText::MoreOptions));
    press(&view, text(UiText::Details));
    the(&view, text(UiText::CopyPeerId)).invoke_accessible_default_action();
    let events = view.take_events(&model);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, ViewEvent::IdentifierCopied(_))),
        "the platform confirms it, so nothing more: {events:?}"
    );

    let general = ChannelId::parse("general").expect("a channel");
    model.received(Received {
        row: RowId::from_stored(2),
        origin: Origin::Channel {
            channel: general.clone(),
            publisher: alice.clone(),
        },
        envelope: envelope(78, "on the channel"),
        received_at: 2,
    });
    open(&mut view, &mut model, &ConversationKey::Channel(general));
    press(&view, text(UiText::MoreOptions));
    press(&view, text(UiText::Details));
    assert_eq!(labelled(&view, text(UiText::DetailsChannelId)).len(), 1);
    assert_eq!(labelled(&view, text(UiText::CopyChannelId)).len(), 1);
    assert!(labelled(&view, &route).is_empty(), "no route for a channel");
}

/// Whether the list item at `index` of `count` -- conversations when
/// `selectable`, messages otherwise -- lies inside the window. An item the
/// tree does not hold at all (a list culls rows outside its viewport) is
/// not in view.
fn item_in_view(view: &View, selectable: bool, index: usize, count: usize) -> bool {
    let window = view.window().window();
    let height = window.size().to_logical(window.scale_factor()).height;
    all(view).into_iter().any(|e| {
        e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem)
            && (e.accessible_item_selectable() == Some(true)) == selectable
            && e.accessible_item_index() == Some(index)
            && e.accessible_item_count() == Some(count)
            && e.absolute_position().y >= 0.0
            && e.absolute_position().y + e.size().height <= height
    })
}

/// Tab until `prefix`'s rows have each held focus once: the last of them
/// in the tree holds it now.
fn tab_to_last(view: &View, prefix: &str, count: usize) {
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..(count * 4 + 20) {
        let id = tab(view);
        if id.starts_with(prefix) {
            seen.insert(id);
            if seen.len() == count {
                return;
            }
        }
    }
    panic!("Tab reached {} of {count} {prefix} rows", seen.len());
}

/// More conversations than the window holds: the list scrolls, each row
/// says its place in the list, and the row Tab reaches is brought into
/// view. Not shown here: that the window's minimum height stays put --
/// the testing backend keeps the window's size whatever the layout asks,
/// so a list without a scroller fails only the last assertion.
#[test]
fn a_long_conversation_list_scrolls_and_brings_the_focused_row_into_view() {
    const MANY: usize = 40;
    let mut view = view();
    let mut model = UiModel::new();
    let mut first = None;
    for n in 0..MANY {
        let from = peer();
        model.received(received(i64::try_from(n).expect("small") + 1, &from, "hi"));
        first.get_or_insert(from);
    }
    open(&mut view, &mut model, &direct(&first.expect("one")));
    assert!(
        item_in_view(&view, true, 0, MANY),
        "the first row is shown, as item 1 of {MANY}"
    );
    assert!(
        !item_in_view(&view, true, MANY - 1, MANY),
        "control: the last row starts outside the window"
    );
    tab_to_last(&view, "conversation:", MANY);
    assert!(
        item_in_view(&view, true, MANY - 1, MANY),
        "the focused last row is scrolled into view"
    );
}

/// The same for a long conversation's messages, whose list scrolled
/// already: the toolkit reveals the item that takes focus.
#[test]
fn a_long_conversation_brings_the_focused_message_into_view() {
    const MANY: usize = 40;
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    for n in 0..MANY {
        model.received(received(i64::try_from(n).expect("small") + 1, &alice, "hi"));
    }
    open(&mut view, &mut model, &direct(&alice));
    assert!(
        item_in_view(&view, false, 0, MANY),
        "the first message is shown, as item 1 of {MANY}"
    );
    assert!(
        !item_in_view(&view, false, MANY - 1, MANY),
        "control: the last message starts outside the window"
    );
    tab_to_last(&view, "item:", MANY);
    assert!(
        item_in_view(&view, false, MANY - 1, MANY),
        "the focused last message is scrolled into view"
    );
}

/// Let the window run its change handlers and animations, as its event
/// loop does between frames.
fn settle() {
    slint::platform::update_timers_and_animations();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_secs(1));
    slint::platform::update_timers_and_animations();
}

/// The spec's S3 with keyboard focus: a conversation opens at its end,
/// and once Tab has brought an older message into view, a new message
/// leaves the list there, the focused message still shown (#313 review
/// round 6, finding 1: the toolkit's own scroll into view fires no
/// `flicked`).
#[test]
fn a_message_arriving_leaves_the_list_on_the_focused_older_message() {
    const MANY: usize = 40;
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    for n in 0..MANY {
        model.received(received(i64::try_from(n).expect("small") + 1, &alice, "hi"));
    }
    open(&mut view, &mut model, &direct(&alice));
    settle();
    assert!(
        item_in_view(&view, false, MANY - 1, MANY),
        "it opens at its end"
    );
    assert!(
        !item_in_view(&view, false, 0, MANY),
        "control: the first message is outside the window"
    );
    let mut focused = String::new();
    for _ in 0..40 {
        focused = tab(&view);
        if focused.starts_with("item:") {
            break;
        }
    }
    settle();
    assert!(focused.starts_with("item:"), "Tab reached a message");
    assert!(
        item_in_view(&view, false, 0, MANY),
        "the focused first message is brought into view"
    );
    model.received(received(
        i64::try_from(MANY).expect("small") + 1,
        &alice,
        "new",
    ));
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id().as_str(),
        focused,
        "focus stays"
    );
    assert!(
        item_in_view(&view, false, 0, MANY + 1),
        "the arrival leaves the focused message in view"
    );
}

/// The pane's list is shared by every conversation: one scrolled away
/// from its end does not carry that offset to the next one opened, which
/// opens at its end (#313 review round 6, finding 2).
#[test]
fn a_conversation_opened_after_scrolling_another_opens_at_its_end() {
    use slint::platform::WindowEvent;
    const MANY: usize = 40;
    let mut view = view();
    let mut model = UiModel::new();
    let (alice, bob) = (peer(), peer());
    for n in 0..MANY {
        let row = i64::try_from(n).expect("small");
        model.received(received(2 * row + 1, &alice, "hi"));
        model.received(received(2 * row + 2, &bob, "hi"));
    }
    open(&mut view, &mut model, &direct(&alice));
    settle();
    view.window()
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(700.0, 300.0),
            delta_x: 0.0,
            delta_y: 600.0,
        });
    settle();
    assert!(
        !item_in_view(&view, false, MANY - 1, MANY),
        "control: alice's conversation is scrolled away from its end"
    );
    open(&mut view, &mut model, &direct(&bob));
    settle();
    assert!(
        item_in_view(&view, false, MANY - 1, MANY),
        "bob's conversation opens at its end"
    );
}

/// A shorter conversation then a longer one: the longer opens at its end
/// although its content's height reaches the list a turn after the
/// switch (#313 review round 7, risk 3).
#[test]
fn a_longer_conversation_opened_after_a_shorter_one_opens_at_its_end() {
    const MANY: usize = 40;
    let mut view = view();
    let mut model = UiModel::new();
    let (alice, bob) = (peer(), peer());
    for n in 0..5 {
        model.received(received(n + 1, &alice, "hi"));
    }
    for n in 0..MANY {
        model.received(received(i64::try_from(n).expect("small") + 100, &bob, "hi"));
    }
    open(&mut view, &mut model, &direct(&alice));
    settle();
    open(&mut view, &mut model, &direct(&bob));
    settle();
    assert!(
        item_in_view(&view, false, MANY - 1, MANY),
        "bob's longer conversation opens at its end"
    );
}

/// The window's two announcement slots' texts, as a screen reader is
/// handed them, each checked to be a polite live region.
fn slots(view: &View) -> [String; 2] {
    ["AppWindow::announce-a", "AppWindow::announce-b"].map(|id| {
        let mut found: Vec<ElementHandle> =
            ElementHandle::find_by_element_id(view.window(), id).collect();
        assert_eq!(found.len(), 1, "one {id}");
        let slot = found.remove(0);
        assert_eq!(
            slot.accessible_live_region(),
            Some(i_slint_backend_testing::AccessibleLiveness::Polite),
            "{id} is a polite live region"
        );
        slot.accessible_label()
            .map(|l| l.to_string())
            .unwrap_or_default()
    })
}

/// What the window's announcement says now: the one slot holding text,
/// or `None` when both are empty.
fn announced(view: &View) -> Option<String> {
    let said: Vec<String> = slots(view).into_iter().filter(|l| !l.is_empty()).collect();
    assert!(said.len() <= 1, "one announcement at a time: {said:?}");
    said.into_iter().next()
}

fn fill(template: UiText, values: &[(&str, &str)]) -> String {
    interweave_human_ui_model::fill(text(template), values)
}

/// F4: a whole conversation's items are not live regions, so opening one
/// says nothing, and a message arriving in it says who sent it -- never
/// what it says -- once.
#[test]
fn opening_a_conversation_announces_nothing_and_an_arrival_its_author() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    for row in 1..=20 {
        model.received(received(row, &alice, "earlier"));
    }
    view.render(&model);
    open(&mut view, &mut model, &direct(&alice));
    assert_eq!(announced(&view), None, "opening a list reads none of it");

    model.received(received(21, &alice, "secret words"));
    view.render(&model);
    let short = interweave_human_ui_model::short_peer(alice.as_str());
    let said = announced(&view).expect("an arrival is announced");
    assert_eq!(said, fill(UiText::AnnounceArrival, &[("author", &short)]));
    assert!(!said.contains("secret"), "never the text: {said}");

    let before = slots(&view);
    view.render(&model);
    assert_eq!(
        slots(&view),
        before,
        "a render with no change says nothing new"
    );
}

/// The same sentence twice is still heard twice: it moves to the other
/// slot, and the slot it leaves is cleared.
#[test]
fn the_same_announcement_twice_is_a_change_both_times() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "first"));
    view.render(&model);
    open(&mut view, &mut model, &direct(&alice));

    model.received(received(2, &alice, "second"));
    view.render(&model);
    let once = slots(&view);
    model.received(received(3, &alice, "third"));
    view.render(&model);
    let twice = slots(&view);
    let said = announced(&view).expect("announced");
    assert_ne!(once, twice, "the sentence moved slots: {once:?} {twice:?}");
    assert!(once.contains(&said) && twice.contains(&said));
    assert!(
        once.contains(&String::new()) && twice.contains(&String::new()),
        "the slot left is cleared: {once:?} {twice:?}"
    );
}

/// Several arrivals at once are counted, an own message's status change
/// is said with its status, and both together are one announcement.
#[test]
fn arrivals_and_own_status_changes_are_one_announcement() {
    let mut view = view();
    let mut model = UiModel::new();
    let bob = peer();
    let id = sent(&mut model, 7, &bob, "to bob");
    view.render(&model);
    open(&mut view, &mut model, &direct(&bob));
    assert_eq!(announced(&view), None, "just sent: nothing to say");

    update(
        &mut model,
        7,
        &id,
        OutboundStatus::Accepted { endpoint: human() },
    );
    model.received(received(1, &bob, "one"));
    model.received(received(2, &bob, "two"));
    view.render(&model);
    let accepted =
        placeholder_en::label(interweave_human_ui_model::LabelKey::AcceptedByRemoteTransport);
    assert_eq!(
        announced(&view).expect("announced"),
        fill(
            UiText::AnnounceBoth,
            &[
                ("first", &fill(UiText::AnnounceArrivals, &[("count", "2")])),
                (
                    "rest",
                    &fill(UiText::AnnounceOwnStatus, &[("status", accepted)])
                ),
            ]
        )
    );
}

/// Android review F16, look spec acceptance 23: a send the runtime
/// refused for trust becomes a pending row whose status says to send
/// again or cancel AND says why -- the reason drawn, in the row's label
/// and in the announcement -- so the person learns that Trust is what to
/// change, not that another try might work.
#[test]
fn a_send_refused_for_trust_shows_the_not_trusted_reason() {
    let mut view = view();
    let mut model = UiModel::new();
    let bob = peer();
    let id = sent(&mut model, 7, &bob, "to bob");
    view.render(&model);
    open(&mut view, &mut model, &direct(&bob));
    update(
        &mut model,
        7,
        &id,
        OutboundStatus::NeedsAttention {
            problem: SendProblem::PeerUntrusted,
            may_have_reached: false,
        },
    );
    view.render(&model);
    let status = placeholder_en::label(interweave_human_ui_model::LabelKey::NeedsAttention);
    let reason = placeholder_en::error(
        RuntimeHost::Daemon,
        interweave_human_ui_model::ErrorClass::PeerNotTrusted,
    );
    assert_eq!(
        announced(&view).expect("announced"),
        fill(
            UiText::AnnounceOwnStatusReason,
            &[("status", status), ("reason", reason)]
        )
    );
    let row = view.window().get_messages().row_data(0).expect("a row");
    assert_eq!(row.status.as_str(), status, "control: the status as before");
    assert_eq!(row.reason.as_str(), reason);
    assert_eq!(labelled(&view, reason).len(), 1, "the reason is drawn once");
    let label = fill(
        UiText::ItemWithReason,
        &[
            ("author", text(UiText::You)),
            ("body", "to bob"),
            ("status", status),
            ("time", row.time.as_str()),
            ("reason", reason),
        ],
    );
    assert_eq!(row.label.as_str(), label, "the label reads the reason last");
}

/// The rule behind F16, not its instance: every problem the facade
/// leaves for the person draws its class's reason, and a row that is not
/// waiting on the person draws none and keeps the plain label.
#[test]
fn every_needs_attention_problem_draws_its_reason_and_no_other_row_does() {
    use interweave_human_ui_model::{ErrorClass, send_problem_class};
    // A problem added to the enum fails to compile here until `listed`
    // names it; the array must gain it too, which nothing enforces.
    const fn listed(problem: SendProblem) -> SendProblem {
        match problem {
            SendProblem::PeerUntrusted
            | SendProblem::RouteUnavailable
            | SendProblem::NoNetworkPath
            | SendProblem::Busy
            | SendProblem::ServiceUnavailable
            | SendProblem::Incompatible
            | SendProblem::TooLarge
            | SendProblem::NotConfigured
            | SendProblem::Internal => problem,
        }
    }
    let problems = [
        SendProblem::PeerUntrusted,
        SendProblem::RouteUnavailable,
        SendProblem::NoNetworkPath,
        SendProblem::Busy,
        SendProblem::ServiceUnavailable,
        SendProblem::Incompatible,
        SendProblem::TooLarge,
        SendProblem::NotConfigured,
        SendProblem::Internal,
    ]
    .map(listed);
    let mut view = view();
    let mut model = UiModel::new();
    let bob = peer();
    let id = sent(&mut model, 7, &bob, "to bob");
    view.render(&model);
    open(&mut view, &mut model, &direct(&bob));
    for problem in problems {
        for may_have_reached in [false, true] {
            update(
                &mut model,
                7,
                &id,
                OutboundStatus::NeedsAttention {
                    problem,
                    may_have_reached,
                },
            );
            view.render(&model);
            let row = view.window().get_messages().row_data(0).expect("a row");
            let class: ErrorClass = send_problem_class(problem);
            assert_eq!(
                row.reason.as_str(),
                placeholder_en::error(RuntimeHost::Daemon, class),
                "{problem:?} {may_have_reached}"
            );
        }
    }
    update(
        &mut model,
        7,
        &id,
        OutboundStatus::Sending {
            attempts: 1,
            next_retry_at: Some(1_000),
            last_problem: Some(SendProblem::Busy),
        },
    );
    view.render(&model);
    let row = view.window().get_messages().row_data(0).expect("a row");
    assert_eq!(row.reason.as_str(), "", "a waiting row has no reason line");
    assert!(
        row.label.as_str().ends_with(row.time.as_str()),
        "and keeps the plain label: {}",
        row.label
    );
}

/// #304 F10: a waiting message is announced when its wait or its last
/// problem changes, never at a retry, so a screen reader is not told
/// "Sending" at each attempt.
#[test]
fn a_waiting_message_is_announced_at_a_new_problem_never_at_a_retry() {
    let mut view = view();
    let mut model = UiModel::new();
    let bob = peer();
    let id = sent(&mut model, 7, &bob, "to bob");
    view.render(&model);
    open(&mut view, &mut model, &direct(&bob));
    let sending = |attempts, last_problem| OutboundStatus::Sending {
        attempts,
        next_retry_at: Some(u64::from(attempts) * 1_000),
        last_problem,
    };
    update(&mut model, 7, &id, sending(1, None));
    view.render(&model);
    assert_eq!(announced(&view), None, "a first attempt says nothing new");
    update(&mut model, 7, &id, sending(2, Some(SendProblem::Busy)));
    view.render(&model);
    let said = announced(&view).expect("a new problem is announced");
    assert!(said.contains("busy"), "{said}");
    let before = slots(&view);
    update(&mut model, 7, &id, sending(3, Some(SendProblem::Busy)));
    view.render(&model);
    assert_eq!(
        slots(&view),
        before,
        "a retry with the same problem says nothing, not even again"
    );
}

/// A message in a conversation not shown is announced by that
/// conversation's title.
#[test]
fn an_arrival_elsewhere_names_its_conversation() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let carol = peer();
    model.received(received(1, &alice, "hi"));
    model.received(received(2, &carol, "hi"));
    view.render(&model);
    open(&mut view, &mut model, &direct(&alice));
    assert_eq!(announced(&view), None);

    model.received(received(3, &carol, "again"));
    view.render(&model);
    let title = model
        .conversations()
        .into_iter()
        .find(|c| c.key == direct(&carol))
        .expect("carol's")
        .title;
    assert_eq!(
        announced(&view).expect("announced"),
        fill(UiText::AnnounceElsewhere, &[("conversation", &title)])
    );
}

/// What the rendered window showed: a long unbroken word in the body
/// leaves the list no wider than the window (this fails without the
/// text's zero minimum width), and a long destination's control is taller
/// than a short one's. The overlap the winit window showed while the
/// control's touch area sat beside its layout is NOT reproduced here --
/// the testing backend sized the control either way -- so that rule is
/// held by the comment on `LinkButton` and a look at the window, not by
/// this test.
#[test]
fn long_content_wraps_inside_the_window() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let long = "a".repeat(300);
    let destination = format!("https://example.org/plan?token={long}");
    model.received(received(
        1,
        &alice,
        &format!("word {long} end [plan]({destination}) [docs](https://example.org/docs)"),
    ));
    open(&mut view, &mut model, &direct(&alice));
    let window = view.window().window();
    let width = window.size().to_logical(window.scale_factor()).width;

    let long_link = the(&view, &open_link(&destination));
    let short_link = the(&view, &open_link("https://example.org/docs"));
    assert!(
        long_link.size().height >= 2.0 * short_link.size().height,
        "the long destination's control grew: {:?} against {:?}",
        long_link.size(),
        short_link.size()
    );
    assert!(
        short_link.absolute_position().y
            >= long_link.absolute_position().y + long_link.size().height,
        "the next control starts below it"
    );
    for element in all(&view) {
        let right = element.absolute_position().x + element.size().width;
        assert!(
            right <= width + 0.5,
            "{:?} reaches {right}, past the window's {width}",
            element.accessible_label()
        );
    }
}

/// A line past a piece's bound is drawn in pieces, each its own text item
/// (j92: one item taller than 32,767 physical px panics the desktop's
/// renderer), and the pieces meet with no gap: a code block's pieces are
/// one surface, its text continuing on the next row of pixels, and a
/// paragraph's run its own line height apart. The item's label reads the
/// paragraph whole, as it was written.
#[test]
fn a_long_line_is_drawn_in_pieces_that_meet_with_no_gap() {
    use interweave_human_ui_model::body::{PIECE_GRAPHEMES, PIECE_LINES};

    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    // Past a piece's bounds, within a whole body's (2,000 characters, 40
    // lines), so the row draws it whole, in pieces, not cut to a preview.
    let code = (0..=PIECE_LINES)
        .map(|n| format!("x{n}"))
        .collect::<Vec<_>>();
    let run = "word ".repeat(PIECE_GRAPHEMES / 5 + 10);
    model.received(received(
        1,
        &alice,
        &format!("```\n{}\n```\n\n{}", code.join("\n"), run.trim_end()),
    ));
    open(&mut view, &mut model, &direct(&alice));
    // Tall enough to hold the whole message: an item the list clips out
    // of view is not in the tree the testing backend reads.
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1000.0, 8000.0));
    slint::platform::update_timers_and_animations();

    let bottom = |e: &ElementHandle| e.absolute_position().y + e.size().height;
    let head = the(&view, &code[..PIECE_LINES].join("\n"));
    let tail = the(&view, &code[PIECE_LINES]);
    assert!(
        (tail.absolute_position().y - bottom(&head)).abs() < 0.5,
        "the code's second piece starts where the first ends: {} against {}",
        tail.absolute_position().y,
        bottom(&head)
    );

    let cut = interweave_human_ui_model::body::pieces(run.trim_end());
    assert!(cut.len() > 1, "the run is longer than a piece");
    let first = the(&view, cut[0].0);
    let second = the(&view, cut[1].0);
    assert!(
        (second.absolute_position().y - bottom(&first)).abs() < 0.5,
        "the run's second piece starts where the first ends: {} against {}",
        second.absolute_position().y,
        bottom(&first)
    );
    assert!(
        all(&view).iter().any(|e| e
            .accessible_label()
            .is_some_and(|label| label.contains(run.trim_end()))),
        "the item's label reads the run whole"
    );
}

/// A character past the cluster bound put into a field the way a person
/// does -- through the field itself, not its property -- is replaced in the
/// field before anything draws it (HUMAN-CHAT.md, Clusters): the composer
/// holds one U+FFFD, and the draft it reports is that.
#[test]
fn a_field_replaces_a_character_past_the_cluster_bound_as_it_is_edited() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    let key = direct(&alice);
    open(&mut view, &mut model, &key);
    let past = format!("a{}", "\u{301}".repeat(255));
    the(&view, text(UiText::Composer)).set_accessible_value(format!("hi {past}"));
    slint::platform::update_timers_and_animations();
    assert_eq!(view.window().get_draft(), "hi \u{FFFD}");
    assert_eq!(
        view.take_events(&model),
        vec![ViewEvent::DraftChanged {
            key,
            draft: "hi \u{FFFD}".to_owned()
        }]
    );
}

/// A list item's line cut in pieces keeps its hanging indent: each piece's
/// text starts where the first's does, after the marker's room, and only
/// the first says the marker.
#[test]
fn a_list_items_pieces_stay_in_line_after_its_marker() {
    use interweave_human_ui_model::body::{PIECE_GRAPHEMES, pieces};

    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let run = "word ".repeat(PIECE_GRAPHEMES / 4);
    let run = run.trim_end();
    model.received(received(1, &alice, &format!("3. {run}")));
    open(&mut view, &mut model, &direct(&alice));
    // Tall enough to hold the whole message: an item the list clips out
    // of view is not in the tree the testing backend reads.
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1000.0, 8000.0));
    slint::platform::update_timers_and_animations();

    let cut = pieces(run);
    assert!(cut.len() > 1, "the run is longer than a piece");
    let first = the(&view, &format!("3. {}", cut[0].0));
    let second = the(&view, cut[1].0);
    assert!(
        (second.absolute_position().x - first.absolute_position().x).abs() < 0.5,
        "the second piece starts in line with the first: {} against {}",
        second.absolute_position().x,
        first.absolute_position().x
    );
}

/// A conversation pressed is shown by the take that resolves the press,
/// with no render after it: a root renders and then takes, so a press
/// that yields no intent -- a conversation with nothing unread, or the
/// window without focus -- would otherwise wait on screen for some later
/// event to render it (seen in the shipped client over AT-SPI).
#[test]
fn a_conversation_pressed_is_shown_by_the_take_alone() {
    let mut view = view();
    view.set_clock(|| 60_000, |_| 0);
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "shown at once"));
    view.render(&model);
    assert_eq!(
        labelled(&view, text(UiText::NoConversation)).len(),
        1,
        "control: nothing shown yet"
    );
    let row = all(&view)
        .into_iter()
        .find(|e| e.accessible_item_selectable() == Some(true))
        .expect("the conversation's row");
    row.invoke_accessible_default_action();
    let _ = intents(&mut view, &mut model);
    assert!(
        labelled(&view, text(UiText::NoConversation)).is_empty(),
        "the header names the conversation"
    );
    let short = interweave_human_ui_model::short_peer(alice.as_str());
    let unread = placeholder_en::label(interweave_human_ui_model::LabelKey::Unread);
    assert_eq!(
        labelled(
            &view,
            &interweave_human_ui_model::fill(
                text(UiText::Item),
                &[
                    ("author", &short),
                    ("status", unread),
                    ("body", "shown at once"),
                    ("time", "00:00"),
                ],
            )
        )
        .len(),
        1,
        "its message is in the list"
    );
}

/// The window is handed the monospaced family code and the source are
/// drawn in: without it they fall back to the proportional default.
#[cfg(feature = "desktop")]
#[test]
fn the_window_is_given_a_family_for_code() {
    let view = view();
    assert!(
        !view.window().get_code_font().is_empty(),
        "the code font reaches the window"
    );
}

/// A destination carrying a right-to-left override is labelled with the
/// override shown as its code point, so the control reads in the order of
/// the string that opens -- and what opens is the destination as sent.
#[test]
fn a_destinations_hidden_characters_are_shown_on_its_control() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let destination = "https://evil.example/#\u{202E}elpmaxe.knab//:sptth";
    model.received(received(1, &alice, &format!("[docs]({destination})")));
    open(&mut view, &mut model, &direct(&alice));
    let controls = buttons(&view);
    assert!(
        !controls.iter().any(|c| c.contains('\u{202E}')),
        "no control's label carries the override: {controls:?}"
    );
    let control = the(
        &view,
        &open_link("https://evil.example/#<U+202E>elpmaxe.knab//:sptth"),
    );
    control.invoke_accessible_default_action();
    assert_eq!(
        intents(&mut view, &mut model),
        [Intent::OpenLink(destination.to_owned())]
    );
}

/// A render that leaves an item's body unchanged keeps the focus on its
/// link's control: the drawn body is kept per item, as an item's actions
/// are, so the control is not rebuilt under the person's focus.
#[test]
fn a_render_keeps_focus_on_a_links_control() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(
        1,
        &alice,
        "[one](https://example.org/1) and [two](https://example.org/2)",
    ));
    open(&mut view, &mut model, &direct(&alice));
    let mut on = String::new();
    for _ in 0..20 {
        on = tab(&view);
        if on.starts_with("link:") {
            break;
        }
    }
    assert!(on.starts_with("link:"), "Tab reaches a link: {on}");
    let next = tab(&view);
    for _ in 0..40 {
        if tab(&view) == on {
            break;
        }
    }
    model.client_event(ClientEvent::Connectivity(Connectivity::OnlineRelay));
    view.render(&model);
    assert_eq!(tab(&view), next, "focus stayed on {on} across the render");
}

/// #304 F7: a conversation's bar shows the peer's name alone, with no
/// network state and no route line, since the state is the device's and
/// is on Chats. A conversation shows the state only while it is offline,
/// as its banner: gone when it leaves offline, never for unknown, and
/// under a session notice a person can act on, which says more.
#[test]
fn a_conversation_shows_the_device_state_only_while_offline() {
    use interweave_transport_api::PeerPath;
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hello"));
    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    view.render(&model);
    open(&mut view, &mut model, &direct(&alice));
    model.client_event(ClientEvent::PeerPath {
        peer: alice.clone(),
        path: PeerPath::Relayed,
    });
    view.render(&model);
    assert!(
        labelled(&view, placeholder_en::path(PeerPath::Relayed)).is_empty(),
        "no route line (#304 F7 leaves it out)"
    );
    let banner = placeholder_en::host_text(RuntimeHost::Daemon, HostText::OfflineBanner);
    assert!(
        labelled(&view, banner).is_empty(),
        "the control: unknown, no banner"
    );

    model.client_event(ClientEvent::Connectivity(Connectivity::Offline));
    view.render(&model);
    assert_eq!(labelled(&view, banner).len(), 1, "offline: the banner");
    assert!(
        labelled(
            &view,
            placeholder_en::connectivity(RuntimeHost::Daemon, Connectivity::Offline)
        )
        .iter()
        .all(|e| e.accessible_role() != Some(i_slint_backend_testing::AccessibleRole::Text)),
        "and no state line in the bar: the full text is only Chats' description"
    );

    model.client_event(ClientEvent::Session(SessionState::Reconnecting {
        attempt: 1,
        next_at: 1_000,
    }));
    view.render(&model);
    assert!(
        labelled(&view, banner).is_empty(),
        "under a session notice, which says more"
    );

    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    model.client_event(ClientEvent::Connectivity(Connectivity::OnlineDirect));
    view.render(&model);
    assert!(
        labelled(&view, banner).is_empty(),
        "gone when it leaves offline"
    );
}

/// The source is shown in place of the drawn body, and a link's control is
/// part of the drawn body: while the source is shown it has none, as a
/// body past a bound has none, and it comes back with the drawn body.
#[test]
fn the_source_view_has_no_link_controls() {
    let mut view = view();
    let mut model = UiModel::new();
    let alice = peer();
    let destination = "https://example.org/docs";
    model.received(received(1, &alice, &format!("see [docs]({destination})")));
    open(&mut view, &mut model, &direct(&alice));
    let control = open_link(destination);
    assert_eq!(labelled(&view, &control).len(), 1, "control: drawn first");
    choose(&view, text(UiText::ShowSource));
    assert!(
        labelled(&view, &control).is_empty(),
        "no link control beside the source"
    );
    choose(&view, text(UiText::ShowFormatted));
    assert_eq!(
        labelled(&view, &control).len(),
        1,
        "back with the drawn body"
    );
}

/// The trust settings opened from their own control, the daemon's
/// allowlist read in: this profile's `PeerId` and every trusted one shown
/// whole.
fn trust_settings(
    view: &mut View,
    model: &mut UiModel,
    me: &TransportIdentity,
    allowed: &[TransportIdentity],
) {
    open_trust(view);
    assert_eq!(intents(view, model), vec![Intent::ReadTrust]);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: allowed.iter().cloned().map(TrustRow::configured).collect(),
    }));
    view.render(model);
}

/// A trusted peer's row draws its exact `PeerId` and no origin line,
/// whatever the daemon's row says it came from: every row of an
/// identity's set is its own (design/2026-11-04-identities.md section 16
/// Q5). The `PeerId`s drawn are the control. Mutation: the row's origin
/// drawn again under its `PeerId`.
#[test]
fn a_trust_row_says_no_origin() {
    use slint::Model as _;
    let mut view = view();
    let mut model = UiModel::new();
    let me = peer();
    let (carol, dave) = (peer(), peer());
    open_trust(&view);
    assert_eq!(intents(&mut view, &mut model), vec![Intent::ReadTrust]);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me),
        allowed: vec![
            TrustRow::configured(carol.clone()),
            TrustRow::added_here(dave.clone()),
        ],
    }));
    view.render(&model);
    let rows = view.window().get_trusted();
    let drawn: Vec<String> = (0..rows.row_count())
        .map(|i| rows.row_data(i).expect("a row").peer.to_string())
        .collect();
    assert_eq!(
        drawn,
        vec![carol.as_str().to_owned(), dave.as_str().to_owned()]
    );
    for peer in [&carol, &dave] {
        assert!(!labelled(&view, peer.as_str()).is_empty(), "drawn");
    }
    // The configured row would have said the configuration (a text
    // the Stage 22 release retires); the added one says nothing either.
    assert!(
        labelled(&view, text(UiText::TrustAddedHere)).is_empty(),
        "no origin line on the Trust page"
    );
}

/// human-client-ui.md section 8 and section 13's trust bullet, at the
/// view: each `PeerId` is shown exactly, its removal names it, and nothing
/// reaches the daemon but a confirmation of the exact `PeerId` shown.
#[test]
fn a_removal_names_the_exact_peer_id_and_is_asked_only_once_confirmed() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, bob, carol) = (peer(), peer(), peer());
    trust_settings(&mut view, &mut model, &me, &[bob.clone(), carol.clone()]);
    let own = the(&view, text(UiText::OwnPeerId));
    assert_eq!(own.accessible_value().as_deref(), Some(me.as_str()));
    for p in [&bob, &carol] {
        let shown = the(&view, p.as_str());
        assert_eq!(
            shown.accessible_value().as_deref(),
            Some(p.as_str()),
            "whole"
        );
    }
    let removes = labelled(&view, text(UiText::RemoveTrust));
    let bobs = removes
        .iter()
        .find(|e| e.accessible_description().as_deref() == Some(bob.as_str()))
        .expect("bob's removal names bob");
    bobs.invoke_accessible_default_action();
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "a proposal asks nothing"
    );
    view.render(&model);
    let question = fill(UiText::ConfirmRevoke, &[("peer", bob.as_str())]);
    let _ = the(&view, &question);
    let confirm = confirm_button(&view);
    assert_eq!(
        confirm.accessible_description().as_deref(),
        Some(question.as_str())
    );
    // Focus lands on "do not change": a Return pressed as the question
    // appears -- a second press of the one that asked it -- drops it.
    let enter: slint::SharedString = Key::Return.into();
    view.window()
        .window()
        .dispatch_event(WindowEvent::KeyPressed {
            text: enter.clone(),
        });
    view.window()
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: enter });
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "Return confirms nothing"
    );
    assert_eq!(
        model.trust_settings().pending(),
        None,
        "it said 'do not change'"
    );
    // Drawn without the dialog first: under it, Remove trust does nothing
    // (tests/covered.rs).
    view.render(&model);
    bobs.invoke_accessible_default_action();
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    confirm_button(&view).invoke_accessible_default_action();
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::SetTrust(TrustChange {
            peer: bob,
            allowed: false
        })]
    );
}

/// A typed `PeerId` is trusted only through its confirmation, which shows
/// it whole with the scope; the outcome is announced once.
#[test]
fn a_typed_peer_id_is_confirmed_whole_and_its_outcome_announced() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, dave) = (peer(), peer());
    trust_settings(&mut view, &mut model, &me, &[]);
    let _ = the(&view, text(UiText::NoTrustedPeer));
    view.window().set_trust_entry(dave.as_str().into());
    view.window()
        .invoke_trust_entry_edited(dave.as_str().into());
    the(&view, text(UiText::TrustPeer)).invoke_accessible_default_action();
    assert!(intents(&mut view, &mut model).is_empty());
    view.render(&model);
    let _ = the(
        &view,
        &fill(UiText::ConfirmAllow, &[("peer", dave.as_str())]),
    );
    confirm_button(&view).invoke_accessible_default_action();
    let change = TrustChange {
        peer: dave.clone(),
        allowed: true,
    };
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::SetTrust(change.clone())]
    );
    model.trust_settings_mut().set(
        change,
        Ok(TrustList {
            local_peer: Some(me),
            allowed: vec![TrustRow::added_here(dave.clone())],
        }),
    );
    view.render(&model);
    let said = fill(UiText::PeerTrusted, &[("peer", dave.as_str())]);
    let announced = [
        view.window().get_announcement_a(),
        view.window().get_announcement_b(),
    ];
    assert!(
        announced.iter().any(|a| a.as_str() == said),
        "announced: {announced:?}"
    );
    view.render(&model);
    let again = [
        view.window().get_announcement_a(),
        view.window().get_announcement_b(),
    ];
    assert_eq!(again, announced, "once, not at every render");
    assert_eq!(
        view.window().get_trust_entry().as_str(),
        "",
        "the field cleared"
    );
}

/// A change waiting for confirmation is dropped by leaving the settings,
/// and a typed value that is not a `PeerId` says so and proposes nothing.
#[test]
fn leaving_drops_a_waiting_change_and_a_non_peer_id_is_said() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, bob) = (peer(), peer());
    trust_settings(&mut view, &mut model, &me, std::slice::from_ref(&bob));
    view.window().invoke_trust_entry_edited("alice".into());
    the(&view, text(UiText::TrustPeer)).invoke_accessible_default_action();
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    assert_eq!(
        view.window().get_entry_error().as_str(),
        text(UiText::NotAPeerId)
    );
    labelled(&view, text(UiText::RemoveTrust))[0].invoke_accessible_default_action();
    let _ = intents(&mut view, &mut model);
    assert!(model.trust_settings().pending().is_some());
    the(&view, text(UiText::BackToConversations)).invoke_accessible_default_action();
    assert!(intents(&mut view, &mut model).is_empty());
    assert_eq!(
        model.trust_settings().pending(),
        None,
        "dropped, never made"
    );
}

/// A narrow window that went back to the list no longer shows the
/// conversation: a message arriving in it is not read, and stays unread
/// until the person opens it again.
#[test]
fn a_conversation_left_for_the_list_reads_nothing() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let bob = peer();
    model.received(received(1, &bob, "seen"));
    view.set_window_focused(true);
    let read = open(&mut view, &mut model, &direct(&bob));
    assert_eq!(
        read,
        vec![Intent::MarkRead(RowId::from_stored(1))],
        "control"
    );
    model.read(RowId::from_stored(1));
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);

    model.received(received(2, &bob, "arrives while the list is shown"));
    view.render(&model);
    let raised = intents(&mut view, &mut model);
    assert!(raised.is_empty(), "not read from the list: {raised:?}");

    let read = open(&mut view, &mut model, &direct(&bob));
    assert_eq!(
        read,
        vec![Intent::MarkRead(RowId::from_stored(2))],
        "read once opened again"
    );
}

/// Closing the trust settings in a narrow window shows the list, so the
/// conversation they covered is still not on screen: an arrival there is
/// not read. In a wide window it is shown again, and read (review PE1 on
/// #289).
#[test]
fn closing_the_trust_settings_to_the_list_reads_nothing() {
    assert!(!arrival_read_after_closing_trust(390.0));
}

/// Back to the list and the trust settings opened in one take, then
/// closed back to the list: the conversation is not on screen (review N1
/// on #289).
#[test]
fn back_then_the_trust_settings_in_one_take_reads_nothing() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let bob = peer();
    model.received(received(1, &bob, "seen"));
    view.set_window_focused(true);
    let _ = open(&mut view, &mut model, &direct(&bob));
    view.render(&model);
    model.read(RowId::from_stored(1));
    press(&view, text(UiText::BackToConversations));
    open_trust(&view);
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    model.received(received(2, &bob, "arrives on the list"));
    view.render(&model);
    let raised = intents(&mut view, &mut model);
    assert!(raised.is_empty(), "not read from the list: {raised:?}");
}

/// The same through the settings' own back control in a narrow window:
/// the window says it shows the list (review N2 on #289).
#[test]
fn the_narrow_settings_back_control_returns_to_the_list() {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(400.0, 800.0));
    common::phone_text(view.window().window());
    let mut model = UiModel::new();
    let bob = peer();
    model.received(received(1, &bob, "seen"));
    view.set_window_focused(true);
    let _ = open(&mut view, &mut model, &direct(&bob));
    model.read(RowId::from_stored(1));
    view.window().invoke_open_trust();
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    let back = labelled(&view, text(UiText::BackToConversations));
    assert_eq!(back.len(), 1, "the settings' back control alone");
    back[0].invoke_accessible_default_action();
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    model.received(received(2, &bob, "arrives on the list"));
    view.render(&model);
    let raised = intents(&mut view, &mut model);
    assert!(raised.is_empty(), "not read from the list: {raised:?}");
}

/// The control: a wide window shows the conversation again, and reads it.
#[test]
fn closing_the_trust_settings_to_the_conversation_reads_it() {
    assert!(arrival_read_after_closing_trust(1000.0));
}

/// Whether a message arriving after the trust settings close, through
/// their own control, in a window `width` wide, is read.
fn arrival_read_after_closing_trust(width: f32) -> bool {
    let mut view = view();
    resize(&view, width);
    let mut model = UiModel::new();
    let bob = peer();
    model.received(received(1, &bob, "seen"));
    view.set_window_focused(true);
    let _ = open(&mut view, &mut model, &direct(&bob));
    model.read(RowId::from_stored(1));
    // A narrow window reaches the settings from the list only.
    if labelled(&view, text(UiText::AppOptions)).is_empty() {
        press(&view, text(UiText::BackToConversations));
        let _ = intents(&mut view, &mut model);
    }
    open_trust(&view);
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    view.render(&model);

    model.received(received(2, &bob, "arrives after the settings"));
    view.render(&model);
    intents(&mut view, &mut model).contains(&Intent::MarkRead(RowId::from_stored(2)))
}

/// A wide window whose trust settings closed keeps the list "shown" for
/// when it narrows. Narrowed -- a phone turned upright -- it shows the
/// list, and the conversation behind it reads nothing: not before the
/// window's change handler has run, and not after (j84, from the
/// re-review of #289).
#[test]
fn a_resize_to_the_list_reads_nothing_before_its_handler_runs() {
    let mut view = view();
    resize(&view, 1000.0);
    let mut model = UiModel::new();
    let bob = peer();
    model.received(received(1, &bob, "seen"));
    view.set_window_focused(true);
    let _ = open(&mut view, &mut model, &direct(&bob));
    model.read(RowId::from_stored(1));
    open_trust(&view);
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    view.render(&model);

    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 800.0));
    common::phone_text(view.window().window());
    model.received(received(2, &bob, "arrives as the window narrows"));
    view.render(&model);
    let raised = intents(&mut view, &mut model);
    assert!(raised.is_empty(), "not read before the handler: {raised:?}");
    slint::platform::update_timers_and_animations();
    view.render(&model);
    let raised = intents(&mut view, &mut model);
    assert!(raised.is_empty(), "nor after it: {raised:?}");
}

/// A selection the root makes, then Back pressed before the root takes
/// it: the conversation is behind the list when the selection resolves,
/// so nothing in it is read (review P3-2 on #291).
#[test]
fn a_selection_behind_the_list_by_its_take_reads_nothing() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let (alice, bob) = (peer(), peer());
    model.received(received(1, &alice, "seen"));
    model.received(received(2, &bob, "unread"));
    view.set_window_focused(true);
    let _ = open(&mut view, &mut model, &direct(&alice));
    model.read(RowId::from_stored(1));
    view.select(direct(&bob));
    press(&view, text(UiText::BackToConversations));
    let raised = intents(&mut view, &mut model);
    assert!(raised.is_empty(), "not read behind the list: {raised:?}");
    let read = open(&mut view, &mut model, &direct(&bob));
    assert_eq!(
        read,
        vec![Intent::MarkRead(RowId::from_stored(2))],
        "control: read once shown"
    );
}

/// The other way: a narrow window back on the list, widened, shows the
/// conversation beside it again, and what arrived there meanwhile is read
/// at once -- the pane's return is the only event (j84).
#[test]
fn a_resize_back_from_the_list_reads_what_it_shows() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let bob = peer();
    model.received(received(1, &bob, "seen"));
    view.set_window_focused(true);
    let _ = open(&mut view, &mut model, &direct(&bob));
    model.read(RowId::from_stored(1));
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    model.received(received(2, &bob, "arrives on the list"));
    view.render(&model);
    let raised = intents(&mut view, &mut model);
    assert!(raised.is_empty(), "control: unread on the list: {raised:?}");

    resize(&view, 1000.0);
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::MarkRead(RowId::from_stored(2))],
        "read once the window shows it"
    );
}

/// Whether the list shows a conversation row as selected, as a screen
/// reader hears it.
fn listed_selected(view: &View) -> Vec<bool> {
    i_slint_backend_testing::ElementQuery::from_root(view.window())
        .match_accessible_role(i_slint_backend_testing::AccessibleRole::ListItem)
        .find_all()
        .into_iter()
        .filter(|e| e.accessible_item_selectable() == Some(true))
        .map(|e| e.accessible_item_selected() == Some(true))
        .collect()
}

/// On a phone-wide window the list shows with nothing open beside it, so
/// the row a person came back from is not drawn selected; side by side,
/// the open conversation's row is (look spec section 5, Android review
/// F17).
#[test]
fn a_phone_wide_list_shows_no_row_selected() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let bob = peer();
    model.received(received(1, &bob, "seen"));
    view.set_window_focused(true);
    let _ = open(&mut view, &mut model, &direct(&bob));
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    assert_eq!(
        listed_selected(&view),
        vec![false],
        "nothing open beside it"
    );
    assert_eq!(drawn_selections(&view), 0, "no fill and bar drawn");

    resize(&view, 1000.0);
    view.render(&model);
    assert_eq!(listed_selected(&view), vec![true], "control: side by side");
    assert_eq!(
        drawn_selections(&view),
        1,
        "control: its fill and bar drawn"
    );
}

/// How many rows draw the selection's fill and bar, the one element
/// `selection` in app.slint.
fn drawn_selections(view: &View) -> usize {
    i_slint_backend_testing::ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .filter(|e| e.id().as_deref() == Some("AppWindow::selection"))
        .count()
}

/// Read is a retention act (RETENTION.md): a conversation the trust
/// settings cover is not on screen, so nothing in it is read -- not a
/// message arriving there, and not one selected in the list beside the
/// settings, focused window or not.
#[test]
fn a_conversation_under_the_trust_settings_reads_nothing() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, bob, carol) = (peer(), peer(), peer());
    model.received(received(1, &bob, "seen before the settings"));
    view.set_window_focused(true);
    let read = open(&mut view, &mut model, &direct(&bob));
    assert_eq!(
        read,
        vec![Intent::MarkRead(RowId::from_stored(1))],
        "control: the open conversation is read"
    );
    // As the root does: the read is applied before the next turn.
    model.read(RowId::from_stored(1));
    trust_settings(&mut view, &mut model, &me, &[]);

    model.received(received(2, &bob, "arrives under the settings"));
    view.render(&model);
    let raised = intents(&mut view, &mut model);
    assert!(
        !raised.contains(&Intent::MarkRead(RowId::from_stored(2))),
        "an arrival under the settings is not read: {raised:?}"
    );

    view.set_window_focused(false);
    view.set_window_focused(true);
    let raised = intents(&mut view, &mut model);
    assert!(raised.is_empty(), "nor does focus regained: {raised:?}");

    // A conversation picked in the list beside the settings is shown in
    // their place -- the waiting change dropped -- and only then read.
    model.received(received(3, &carol, "selected from beside the settings"));
    view.render(&model);
    let _ = model
        .trust_settings_mut()
        .input(interweave_human_ui_model::TrustInput::EntryChanged(
            carol.as_str().to_owned(),
        ));
    let _ = model
        .trust_settings_mut()
        .input(interweave_human_ui_model::TrustInput::ProposeAllow);
    view.select(direct(&carol));
    let raised = intents(&mut view, &mut model);
    view.render(&model);
    assert!(!view.window().get_trust_page(), "the settings closed");
    assert_eq!(
        model.trust_settings().pending(),
        None,
        "the waiting change dropped"
    );
    // The take that leaves the settings returns for the root to apply
    // the cancel; the next resolves the view again, and the root's
    // in-flight set sends one read per row (app-core).
    assert!(
        !raised.is_empty()
            && raised
                .iter()
                .all(|i| *i == Intent::MarkRead(RowId::from_stored(3))),
        "only the conversation now shown is read: {raised:?}"
    );
}

/// The trust dialog's act: the one control described by its question,
/// other than "Do not change". Its label names the act, which a row's
/// Remove trust or the entry's Trust this peer shares.
fn confirm_button(view: &View) -> ElementHandle {
    let question = view.window().get_pending_text();
    all(view)
        .into_iter()
        .find(|e| {
            e.accessible_description().as_deref() == Some(question.as_str())
                && e.accessible_label().as_deref() != Some(text(UiText::CancelChange))
        })
        .expect("the dialog's act")
}

/// The "Remove trust" control naming `peer`.
fn removal_of(view: &View, peer: &TransportIdentity) -> ElementHandle {
    labelled(view, text(UiText::RemoveTrust))
        .into_iter()
        .find(|e| e.accessible_description().as_deref() == Some(peer.as_str()))
        .expect("a removal naming it")
}

/// A Confirm press names the change it was shown: a removal pressed after
/// it was queued but before the screen showed it is not what the press
/// confirms -- nothing is, and the new removal waits for its own.
#[test]
fn a_confirmation_confirms_only_the_change_it_showed() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, x, y) = (peer(), peer(), peer());
    trust_settings(&mut view, &mut model, &me, &[x.clone(), y.clone()]);
    removal_of(&view, &x).invoke_accessible_default_action();
    assert!(intents(&mut view, &mut model).is_empty());
    view.render(&model);
    // Y's removal and the confirmation of X's, both before a render. Y's
    // is handed to the root's callback as its press reaches it: its
    // button now lies under X's dialog, where a screen reader's action
    // does nothing (tests/covered.rs).
    let rows = view.window().get_trusted();
    let y_handle = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .find(|r| r.peer.as_str() == y.as_str())
        .map(|r| r.handle)
        .expect("Y listed");
    view.window().invoke_trust_remove(y_handle);
    confirm_button(&view).invoke_accessible_default_action();
    let raised = intents(&mut view, &mut model);
    assert!(
        !raised.iter().any(|i| matches!(i, Intent::SetTrust(_))),
        "nothing confirmed: {raised:?}"
    );
    assert_eq!(
        model.trust_settings().pending().map(|c| &c.peer),
        Some(&y),
        "Y waits for its own confirmation"
    );
}

/// A message arriving and a trust outcome in one render are one
/// announcement holding both: two would each clear the other's slot.
#[test]
fn an_arrival_and_a_trust_outcome_in_one_render_are_both_announced() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, bob, carol) = (peer(), peer(), peer());
    trust_settings(&mut view, &mut model, &me, std::slice::from_ref(&bob));
    let removal = TrustChange {
        peer: bob.clone(),
        allowed: false,
    };
    let _ = model
        .trust_settings_mut()
        .input(interweave_human_ui_model::TrustInput::ProposeRevoke(
            bob.clone(),
        ));
    let _ = model
        .trust_settings_mut()
        .input(interweave_human_ui_model::TrustInput::Confirm(
            removal.clone(),
        ));
    model.trust_settings_mut().set(
        removal,
        Ok(TrustList {
            local_peer: Some(me),
            allowed: Vec::new(),
        }),
    );
    model.received(received(1, &carol, "while the settings were open"));
    view.render(&model);
    let announced = [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ];
    let said = announced.iter().find(|a| !a.is_empty()).expect("announced");
    let outcome = fill(UiText::PeerUntrusted, &[("peer", bob.as_str())]);
    assert!(said.contains(&outcome), "the outcome: {said}");
    assert!(
        said.len() > outcome.len(),
        "and the arrival beside it: {said}"
    );
}

/// The add row is offered only once the allowlist has been read: before
/// it, a typed `PeerId` could not be checked.
#[test]
fn the_add_row_waits_for_the_list() {
    let mut view = view();
    let mut model = UiModel::new();
    open_trust(&view);
    assert_eq!(intents(&mut view, &mut model), vec![Intent::ReadTrust]);
    view.render(&model);
    assert!(
        labelled(&view, text(UiText::TrustPeer)).is_empty(),
        "not while reading"
    );
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(peer()),
        allowed: Vec::new(),
    }));
    view.render(&model);
    let _ = the(&view, text(UiText::TrustPeer));
}

/// Show recovery phrase sits on Settings only where the platform offers it
/// (Android, design/2026-10-19-android-identity.md section 3.5), and one
/// activation reaches the platform.
#[test]
fn settings_offer_the_recovery_phrase_only_where_the_platform_does() {
    let mut view = view();
    let mut model = UiModel::new();
    open_trust(&view);
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    assert!(
        labelled(&view, text(UiText::IdShowPhraseItem)).is_empty(),
        "not offered: the desktop"
    );
    let asked = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = std::rc::Rc::clone(&asked);
    view.offer_show_phrase(move || counted.set(counted.get() + 1));
    view.render(&model);
    let item = the(&view, text(UiText::IdShowPhraseItem));
    let size = item.size();
    assert!(
        size.width >= 48.0 && size.height >= 48.0,
        "a 48 target: {size:?}"
    );
    item.invoke_accessible_default_action();
    assert_eq!(asked.get(), 1);
}

/// #304 F4: on a phone-wide window the removal's confirmation, with the
/// exact `PeerId` it asks about, fits the window: nothing of the screen is
/// laid out past its right edge while it is up.
#[test]
fn the_removal_confirmation_fits_a_phone_wide_window() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let (me, bob) = (peer(), peer());
    trust_settings(&mut view, &mut model, &me, std::slice::from_ref(&bob));
    let widest = |view: &View| {
        all(view)
            .iter()
            .map(|e| e.absolute_position().x + e.size().width)
            .fold(0.0_f32, f32::max)
    };
    assert!(widest(&view) <= 390.5, "control: the list alone fits");
    removal_of(&view, &bob).invoke_accessible_default_action();
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    slint::platform::update_timers_and_animations();
    assert!(model.trust_settings().pending().is_some(), "control: asked");
    let past: Vec<(String, f32)> = all(&view)
        .into_iter()
        .map(|e| {
            let right = e.absolute_position().x + e.size().width;
            (
                e.accessible_label()
                    .map(|l| l.to_string())
                    .unwrap_or_default(),
                right,
            )
        })
        .filter(|(_, right)| *right > 390.5)
        .collect();
    assert!(past.is_empty(), "laid out past the window: {past:?}");
}

/// #304 F4: on a phone-wide window every `PeerId` on Trust lies inside the
/// window, never past its edge, and the screen has its app bar with the
/// back arrow. That the `PeerId`s wrap is seen in the rendered window: the
/// testing backend's font measures them one line wide.
#[test]
fn every_peer_id_on_trust_reads_whole_on_a_phone() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let (me, bob) = (peer(), peer());
    trust_settings(&mut view, &mut model, &me, std::slice::from_ref(&bob));
    for id in [me.as_str(), bob.as_str()] {
        let field = all(&view)
            .into_iter()
            .find(|e| e.accessible_value().as_deref() == Some(id))
            .expect("the PeerId's field");
        let (at, size) = (field.absolute_position(), field.size());
        assert!(
            at.x >= 0.0 && at.x + size.width <= 390.5,
            "{id} inside the window"
        );
    }
    assert!(
        all(&view)
            .iter()
            .all(|e| e.absolute_position().x + e.size().width <= 390.5),
        "nothing past the edge"
    );
    the(&view, text(UiText::BackToConversations)).invoke_accessible_default_action();
    let _ = intents(&mut view, &mut model);
    assert!(
        !view.window().get_trust_page(),
        "the back arrow leaves Trust"
    );
}

/// #304 F4: the entry's error sits under its field, and "Trust this peer"
/// sits beside the field while both fit, under it when they do not. Here
/// "do not" is a 360 px phone at twice the default font, the case the
/// rule meets on a phone. At 100 % the label fitted beside a 160 px field
/// even in the narrowest 320 px window once Slint 1.19's text measure
/// (parley 0.12) drew it narrower, so a narrow window alone no longer
/// reaches "under"; that was measured at Slint's own 12 px, and this case
/// checks "beside" at the phone's 14 px (`common::PHONE_DEFAULT_FONT_PX`)
/// at 390 px only.
#[test]
fn the_trust_field_keeps_its_error_under_it_and_its_button_where_it_fits() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let (me, bob) = (peer(), peer());
    trust_settings(&mut view, &mut model, &me, std::slice::from_ref(&bob));
    view.window().invoke_trust_entry_edited("alice".into());
    the(&view, text(UiText::TrustPeer)).invoke_accessible_default_action();
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    for (width, font, beside) in [
        (390.0, Some(common::PHONE_DEFAULT_FONT_PX), true),
        (360.0, Some(28.0), false),
    ] {
        i_slint_core::window::WindowInner::from_pub(view.window().window())
            .context()
            .set_platform_default_font_size(font.map(i_slint_core::lengths::LogicalLength::new));
        resize(&view, width);
        slint::platform::update_timers_and_animations();
        let field = the(&view, text(UiText::PeerIdToTrust));
        // The drawn one; the other is the announcement's, placed off
        // the screen.
        let shown: Vec<_> = labelled(&view, text(UiText::NotAPeerId))
            .into_iter()
            .filter(|e| e.absolute_position().x >= 0.0)
            .collect();
        assert_eq!(shown.len(), 1, "{width}: one drawn error");
        let error = &shown[0];
        let button = the(&view, text(UiText::TrustPeer));
        let bottom = |e: &ElementHandle| e.absolute_position().y + e.size().height;
        assert!(
            error.absolute_position().y >= bottom(&field),
            "{width}: the error under the field"
        );
        assert_eq!(
            button.absolute_position().y < bottom(&field),
            beside,
            "{width}: the button beside the field, or under it"
        );
        // Drawn elements only: the announcement's copy of the error is
        // placed off the screen's left and, at twice the font, runs wider
        // than the window.
        assert!(
            all(&view)
                .iter()
                .filter(|e| e.absolute_position().x >= 0.0)
                .all(|e| e.absolute_position().x + e.size().width <= width + 0.5),
            "{width}: nothing past the edge"
        );
    }
}

/// #304 F4: the confirmation is a dialog whose act names it. Back is "Do
/// not change", and focus returns to the row's Remove trust; after a
/// confirmed removal, once its row is gone, focus moves to the next row,
/// else the previous, else the "Trusted peers" heading.
#[test]
fn the_trust_dialog_names_its_act_and_hands_focus_back() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, bob, carol, dave) = (peer(), peer(), peer(), peer());
    trust_settings(
        &mut view,
        &mut model,
        &me,
        &[bob.clone(), carol.clone(), dave.clone()],
    );
    let handle_of = |view: &View, p: &TransportIdentity| {
        let rows = view.window().get_trusted();
        (0..rows.row_count())
            .map(|i| rows.row_data(i).expect("a row"))
            .find(|r| r.peer.as_str() == p.as_str())
            .map(|r| r.handle)
            .expect("listed")
    };
    let focus = |view: &View| {
        slint::platform::update_timers_and_animations();
        view.window().get_focus_id().to_string()
    };
    let ask = |view: &mut View, model: &mut UiModel, p: &TransportIdentity| {
        removal_of(view, p).invoke_accessible_default_action();
        let _ = intents(view, model);
        view.render(model);
        assert!(view.window().get_has_pending(), "asked");
    };
    let carols = handle_of(&view, &carol);
    ask(&mut view, &mut model, &carol);
    assert_eq!(
        confirm_button(&view).accessible_label().as_deref(),
        Some(text(UiText::RemoveTrust)),
        "the act is named"
    );
    let to = common::modal_tab(
        view.window(),
        view.window().window(),
        || focus(&view),
        slint::platform::update_timers_and_animations,
    );
    assert_eq!(to, "trust-confirm", "Tab");
    assert!(view.back(), "Back is the dialog's");
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    assert_eq!(model.trust_settings().pending(), None, "do not change");
    assert_eq!(focus(&view), format!("remove:{carols}"), "back on its row");

    // Removed, focus moves on once the list no longer holds the row.
    let mut listed = vec![bob.clone(), carol.clone(), dave.clone()];
    for (gone, next) in [
        (&carol, format!("remove:{}", handle_of(&view, &dave))),
        (&dave, format!("remove:{}", handle_of(&view, &bob))),
        (&bob, "trusted-heading".to_owned()),
    ] {
        ask(&mut view, &mut model, gone);
        confirm_button(&view).invoke_accessible_default_action();
        let asked = intents(&mut view, &mut model);
        assert_eq!(
            asked,
            vec![Intent::SetTrust(TrustChange {
                peer: gone.clone(),
                allowed: false
            })]
        );
        view.render(&model);
        listed.retain(|p| p != gone);
        model.trust_settings_mut().set(
            TrustChange {
                peer: gone.clone(),
                allowed: false,
            },
            Ok(TrustList {
                local_peer: Some(me.clone()),
                allowed: listed.iter().cloned().map(TrustRow::configured).collect(),
            }),
        );
        view.render(&model);
        assert_eq!(focus(&view), next, "after {}", gone.as_str());
    }
}

/// After a discard of the store the app opens with its notice in Chats,
/// shown once with Close (design/2026-10-21-contact-cards.md section 7.3):
/// under a session notice while one is shown, gone from every render
/// after its Close, and no intent reaches the model.
#[test]
fn the_discard_notice_shows_once_under_session_notices_and_goes_on_close() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    view.show_once(UiText::StoreDiscarded);
    model.authentication_needed(true);
    view.render(&model);
    assert!(
        labelled(&view, text(UiText::StoreDiscarded)).is_empty(),
        "a session notice goes first"
    );
    model.authentication_needed(false);
    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    view.render(&model);
    let notice = the(&view, text(UiText::StoreDiscarded));
    assert!(notice.size().width > 0.0, "the notice is laid out");
    the(&view, text(UiText::Close)).invoke_accessible_default_action();
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "nothing for the model"
    );
    assert!(labelled(&view, text(UiText::StoreDiscarded)).is_empty());
    view.render(&model);
    assert!(
        labelled(&view, text(UiText::StoreDiscarded)).is_empty(),
        "never again"
    );
}

// ---- The unlock note (design/2026-11-05-unlock-policy-pending.md) ----
//
// Section 8's precondition, at this layer: the four facts of section 3
// reach the view as `UnlockFacts` (android-platform's `unlock_facts` maps
// the status member and the diagnostic, `Unsynced` already classed
// `OldKeyRemains` by `identity::reseal`).

use interweave_human_ui_model::{KeyUnlock, ResealLeft, UnlockFacts, UnlockReason};

const BG: KeyUnlock = KeyUnlock::BackgroundCompatible;
const UP: KeyUnlock = KeyUnlock::UserPresence;
const STORAGE: Option<ResealLeft> = Some(ResealLeft::Failed(UnlockReason::Storage));
const KEYSTORE: Option<ResealLeft> = Some(ResealLeft::Failed(UnlockReason::Keystore));
const K: Option<ResealLeft> = Some(ResealLeft::OldKeyRemains);

fn facts(
    in_force: KeyUnlock,
    configured: Option<KeyUnlock>,
    pending: Option<ResealLeft>,
    d: Option<bool>,
) -> UnlockFacts {
    UnlockFacts {
        in_force,
        configured,
        pending,
        restart_needs_unlock: d,
    }
}

thread_local! {
    static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A shown window, the testing platform set once per thread: a case
/// that draws several states makes a view for each.
fn unlock_view() -> View {
    if !PLATFORM.with(|p| p.replace(true)) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window().show().expect("shown");
    view
}

/// The frame the event loop draws after a render, then its turns: a
/// repeated element -- a line made by this render -- exists only once
/// drawn, and the focus a render asks lands on the turns after it.
fn drawn(view: &View) {
    // The testing backend draws nothing: a query of the tree lays it out
    // as a frame would, making the repeated elements.
    let _ = i_slint_backend_testing::ElementQuery::from_root(view.window()).find_first();
    settle();
}

/// P-up as most cases start: user-presence configured, a
/// background-compatible record in force, Storage.
fn p_up() -> UnlockFacts {
    facts(BG, Some(UP), STORAGE, Some(false))
}

/// A model whose session runs, so no session notice shows, with `f`
/// said for start 1, unseen.
fn unlock_model(f: Option<UnlockFacts>) -> UiModel {
    let mut model = UiModel::new();
    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    model.unlock_facts(f, 1, false);
    model
}

/// Unlock lines by focus key and words.
type Rows = Vec<(String, String)>;

/// The Trust page's unlock lines as drawn: their keys and words.
fn unlock_rows(view: &View) -> Rows {
    let rows = view.window().get_unlock_lines();
    (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .map(|r| (r.key.to_string(), r.text.to_string()))
        .collect()
}

fn p_text(head: UiText, reason: UiText) -> String {
    [text(head), text(reason), text(UiText::UnlockTriesAgain)].join(" ")
}

/// TAB until focus is on `key`; panics past forty stops.
fn tab_to(view: &View, key: &str) {
    for _ in 0..40 {
        if view.window().get_focus_id() == key {
            return;
        }
        tab(view);
    }
    panic!("no TAB stop {key:?}");
}

/// The P-up notice's Details, found by its notice's words.
fn details(view: &View) -> Option<ElementHandle> {
    labelled(view, text(UiText::UnlockPendingDetails))
        .into_iter()
        .find(|e| e.accessible_description().as_deref() == Some(text(UiText::UnlockPendingNotice)))
}

fn notice_shown(view: &View) -> bool {
    !labelled(view, text(UiText::UnlockPendingNotice)).is_empty()
}

/// Open the Trust page by App options and draw it, as the root does.
fn on_trust(view: &mut View, model: &mut UiModel) {
    open_trust(view);
    let _ = intents(view, model);
    view.render(model);
    drawn(view);
}

/// A1: each row of section 3's table shows exactly its lines, in order,
/// on the Trust page; D's line is absent in P-up and P-down whatever the
/// diagnostic says; a mismatch with no reseal class reads Other.
#[test]
fn a1_each_state_shows_exactly_its_lines_in_order() {
    let d = (
        "unlock-d".to_owned(),
        text(UiText::UnlockRestartNeedsUnlock).to_owned(),
    );
    let p = |head, reason| ("unlock-p".to_owned(), p_text(head, reason));
    let k = (
        "unlock-k".to_owned(),
        text(UiText::UnlockOldKeyRemains).to_owned(),
    );
    let cases: [(&str, UnlockFacts, Rows); 9] = [
        ("N", facts(BG, Some(BG), None, Some(false)), vec![]),
        ("D", facts(UP, Some(UP), None, Some(true)), vec![d.clone()]),
        (
            "P-up, D's condition true",
            facts(BG, Some(UP), STORAGE, Some(true)),
            vec![p(
                UiText::UnlockPendingNeedsLock,
                UiText::UnlockReasonStorage,
            )],
        ),
        (
            "P-down, D's condition true",
            facts(UP, Some(BG), KEYSTORE, Some(true)),
            vec![p(UiText::UnlockPendingNoLock, UiText::UnlockReasonKeystore)],
        ),
        (
            "Held: a mismatch with no class",
            facts(BG, Some(UP), None, Some(false)),
            vec![p(UiText::UnlockPendingNeedsLock, UiText::UnlockReasonOther)],
        ),
        (
            "P-unknown with D",
            facts(UP, None, STORAGE, Some(true)),
            vec![
                p(UiText::UnlockPendingUnknown, UiText::UnlockReasonStorage),
                d.clone(),
            ],
        ),
        (
            "P-unknown without D",
            facts(UP, Some(UP), KEYSTORE, Some(false)),
            vec![p(
                UiText::UnlockPendingUnknown,
                UiText::UnlockReasonKeystore,
            )],
        ),
        ("K", facts(BG, Some(BG), K, Some(false)), vec![k.clone()]),
        ("K with D", facts(UP, Some(UP), K, Some(true)), vec![k, d]),
    ];
    for (name, f, want) in cases {
        let mut view = unlock_view();
        resize(&view, 390.0);
        view.offer_show_phrase(|| {});
        let mut model = unlock_model(Some(f));
        view.render(&model);
        on_trust(&mut view, &mut model);
        assert_eq!(unlock_rows(&view), want, "{name}");
        for (key, words) in &want {
            let line = the(&view, words);
            assert!(line.size().height > 0.0, "{name}: {key} laid out");
        }
    }
    // No facts said: no line.
    let mut view = unlock_view();
    let mut model = unlock_model(None);
    view.render(&model);
    on_trust(&mut view, &mut model);
    assert!(unlock_rows(&view).is_empty(), "no facts, no line");
}

/// A2: each P line with each reason carries that reason's sentence and
/// no other, between its first sentence and `UnlockTriesAgain`.
#[test]
fn a2_each_p_line_carries_its_reason_alone_between_its_sentences() {
    let reasons = [
        (UnlockReason::Storage, UiText::UnlockReasonStorage),
        (UnlockReason::Keystore, UiText::UnlockReasonKeystore),
        (UnlockReason::Other, UiText::UnlockReasonOther),
    ];
    let ways = [
        (BG, Some(UP), UiText::UnlockPendingNeedsLock),
        (UP, Some(BG), UiText::UnlockPendingNoLock),
        (UP, None, UiText::UnlockPendingUnknown),
    ];
    let mut view = unlock_view();
    let mut model = unlock_model(None);
    view.render(&model);
    on_trust(&mut view, &mut model);
    for (in_force, configured, head) in ways {
        for (reason, said) in reasons {
            model.unlock_facts(
                Some(facts(
                    in_force,
                    configured,
                    Some(ResealLeft::Failed(reason)),
                    Some(false),
                )),
                1,
                false,
            );
            view.render(&model);
            let rows = unlock_rows(&view);
            assert_eq!(rows.len(), 1, "{head:?} {reason:?}");
            let line = &rows[0].1;
            let rest = line
                .strip_prefix(text(head))
                .and_then(|r| r.strip_suffix(text(UiText::UnlockTriesAgain)))
                .unwrap_or_else(|| panic!("{head:?}: head and tail in place: {line}"));
            assert_eq!(rest.trim(), text(said), "{head:?} {reason:?}");
            for (_, other) in reasons.iter().filter(|(r, _)| *r != reason) {
                assert!(!line.contains(text(*other)), "{reason:?} carries no other");
            }
        }
    }
}

/// A3: P-up with no other notice shows on Chats without taking focus,
/// its words a polite live region; never in a narrow window's open
/// conversation; any session notice goes in its place and it comes back
/// when that clears; no other state shows it.
#[test]
fn a3_the_p_up_notice_shows_on_chats_below_every_session_notice() {
    let mut view = unlock_view();
    resize(&view, 390.0);
    let mut model = unlock_model(Some(p_up()));
    view.render(&model);
    drawn(&view);
    let before = view.window().get_focus_id();
    assert!(notice_shown(&view), "on Chats");
    assert!(details(&view).is_some(), "with Details");
    assert_eq!(view.window().get_focus_id(), before, "takes no focus");
    let words = the(&view, text(UiText::UnlockPendingNotice));
    assert_eq!(
        words.accessible_live_region(),
        Some(i_slint_backend_testing::AccessibleLiveness::Polite),
        "said politely, once, by its live region as it appears"
    );

    // A session notice in its place, and back when it clears.
    model.network_access(false);
    view.render(&model);
    assert!(!notice_shown(&view), "network denied first");
    assert!(!labelled(&view, text(UiText::NetworkDenied)).is_empty());
    model.network_access(true);
    view.render(&model);
    assert!(notice_shown(&view), "back once it clears");
    model.authentication_needed(true);
    view.render(&model);
    assert!(!notice_shown(&view), "the locked notice first");
    model.authentication_needed(false);
    view.render(&model);
    view.show_once(UiText::StoreDiscarded);
    view.render(&model);
    assert!(!notice_shown(&view), "the discard's notice first");

    // Never in an open conversation on a narrow window.
    let mut view = interweave_view_with(&model);
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    open(&mut view, &mut model, &direct(&alice));
    drawn(&view);
    assert!(
        !view.window().get_list_shown(),
        "control: the conversation is in front"
    );
    assert!(!notice_shown(&view), "not in the conversation");

    // No other row shows it.
    for f in [
        facts(UP, Some(BG), STORAGE, Some(true)),
        facts(UP, Some(UP), None, Some(true)),
        facts(UP, Some(UP), K, Some(true)),
        facts(UP, None, STORAGE, Some(true)),
        facts(BG, Some(BG), None, Some(false)),
    ] {
        let mut view = unlock_view();
        resize(&view, 390.0);
        let model = unlock_model(Some(f));
        view.render(&model);
        assert!(!notice_shown(&view), "{f:?}");
    }
}

/// A narrow view rendered from `model`.
fn interweave_view_with(model: &UiModel) -> View {
    let mut view = unlock_view();
    resize(&view, 390.0);
    view.render(model);
    view
}

/// A3 on a wide window: the pane's notice slot, beside the list.
#[test]
fn a3_on_a_wide_window_the_p_up_notice_is_in_the_pane() {
    let mut view = unlock_view();
    resize(&view, 1000.0);
    let model = unlock_model(Some(p_up()));
    view.render(&model);
    drawn(&view);
    let shown = labelled(&view, text(UiText::UnlockPendingNotice));
    assert_eq!(shown.len(), 1, "one notice");
    assert!(shown[0].size().height > 0.0, "laid out");
    // The pane's offline line goes before it, as a session notice does,
    // and focus on its Details goes to the list heading (F4; #610 review
    // F2).
    tab_to(&view, "unlock-details");
    let mut model = model;
    model.client_event(ClientEvent::Connectivity(Connectivity::Offline));
    view.render(&model);
    drawn(&view);
    assert!(!notice_shown(&view), "the offline line first");
    assert_eq!(view.window().get_focus_id(), "conversations-heading");
    assert!(
        !labelled(
            &view,
            placeholder_en::host_text(RuntimeHost::Daemon, HostText::OfflineBanner)
        )
        .is_empty()
    );
}

/// A4 and A5: Details opens Trust with focus on the P-up line; Back is
/// Chats with no notice and focus on the list heading; a next start with
/// P-up still holding shows it again, the same start said again does
/// not.
#[test]
fn a4_a5_details_opens_the_line_and_back_lands_on_the_heading() {
    let mut view = unlock_view();
    resize(&view, 390.0);
    view.offer_show_phrase(|| {});
    let mut model = unlock_model(Some(p_up()));
    view.render(&model);
    drawn(&view);
    details(&view)
        .expect("Details")
        .invoke_accessible_default_action();
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    drawn(&view);
    assert!(view.window().get_trust_page(), "Trust opened");
    assert_eq!(view.window().get_focus_id(), "unlock-p", "on the P-up line");

    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    drawn(&view);
    assert!(!view.window().get_trust_page());
    assert!(!notice_shown(&view), "seen");
    assert_eq!(
        view.window().get_focus_id(),
        "conversations-heading",
        "the list heading, not App options"
    );

    // The Activity made again in the same start: the hub says seen.
    let mut again = view_after_recreate(Some(p_up()), 1, true);
    assert!(!notice_shown(&again.0), "seen survives a recreation");
    // A next start, P-up still holding: unseen again.
    again.1.unlock_facts(Some(p_up()), 2, false);
    again.0.render(&again.1);
    assert!(notice_shown(&again.0), "the next start shows it again");
}

/// A fresh view and model, the facts said as the hub says them to an
/// Activity made again.
fn view_after_recreate(f: Option<UnlockFacts>, start: u64, seen: bool) -> (View, UiModel) {
    let mut view = unlock_view();
    resize(&view, 390.0);
    let mut model = unlock_model(None);
    model.unlock_facts(f, start, seen);
    view.render(&model);
    (view, model)
}

/// A6: P-up clears, or another notice replaces it, while Details has
/// focus: focus is on the list heading.
#[test]
fn a6_the_notice_going_under_focus_hands_it_to_the_heading() {
    for replace in [false, true] {
        let mut view = unlock_view();
        resize(&view, 390.0);
        let mut model = unlock_model(Some(p_up()));
        view.render(&model);
        drawn(&view);
        tab_to(&view, "unlock-details");
        if replace {
            model.network_access(false);
        } else {
            model.unlock_facts(Some(facts(UP, Some(UP), None, Some(false))), 2, false);
        }
        view.render(&model);
        drawn(&view);
        assert!(!notice_shown(&view), "replace {replace}: gone");
        assert_eq!(
            view.window().get_focus_id(),
            "conversations-heading",
            "replace {replace}"
        );
    }
}

/// A7: Trust from App options in P-up: `PeerId`, the line, Show recovery
/// phrase in focus order; back on Chats, no notice.
#[test]
fn a7_trust_from_app_options_reads_peer_id_line_then_show_phrase() {
    let mut view = unlock_view();
    resize(&view, 390.0);
    view.offer_show_phrase(|| {});
    let mut model = unlock_model(Some(p_up()));
    view.render(&model);
    on_trust(&mut view, &mut model);
    tab_to(&view, "own-peer-id");
    assert_eq!(tab(&view), "unlock-p");
    assert_eq!(tab(&view), "show-phrase");
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    drawn(&view);
    assert!(!notice_shown(&view), "seen from App options too");
    assert_eq!(view.window().get_focus_id(), "app-options", "as today");

    // Two lines: each its own stop, in the table's order.
    let mut view = unlock_view();
    resize(&view, 390.0);
    view.offer_show_phrase(|| {});
    let mut model = unlock_model(Some(facts(UP, Some(UP), K, Some(true))));
    view.render(&model);
    on_trust(&mut view, &mut model);
    tab_to(&view, "own-peer-id");
    assert_eq!(tab(&view), "unlock-k");
    assert_eq!(tab(&view), "unlock-d");
    assert_eq!(tab(&view), "show-phrase");
}

/// A8: a line appearing on the open page is said once, focus unchanged.
#[test]
fn a8_a_line_appearing_is_said_once_and_moves_no_focus() {
    let mut view = unlock_view();
    resize(&view, 390.0);
    let mut model = unlock_model(Some(facts(BG, Some(BG), None, Some(false))));
    view.render(&model);
    on_trust(&mut view, &mut model);
    tab_to(&view, "own-peer-id");
    model.unlock_facts(Some(facts(UP, Some(UP), None, Some(true))), 2, false);
    view.render(&model);
    drawn(&view);
    assert_eq!(
        announced(&view).as_deref(),
        Some(text(UiText::UnlockRestartNeedsUnlock))
    );
    assert_eq!(view.window().get_focus_id(), "own-peer-id");
    let before = slots(&view);
    view.render(&model);
    drawn(&view);
    assert_eq!(slots(&view), before, "once");
}

/// A9: a P or K line clearing with focus on it hands focus to the
/// `PeerId` field and says its ending once; D clearing says Applied only
/// when the policy in force changed.
#[test]
fn a9_a_line_clearing_under_focus_goes_to_the_peer_id_and_says_why() {
    let cases = [
        (
            "P",
            facts(UP, Some(BG), KEYSTORE, Some(true)),
            facts(BG, Some(BG), None, Some(false)),
            "unlock-p",
            Some(text(UiText::UnlockApplied)),
        ),
        (
            "K",
            facts(BG, Some(BG), K, Some(false)),
            facts(BG, Some(BG), None, Some(false)),
            "unlock-k",
            Some(text(UiText::UnlockOldKeyRemoved)),
        ),
        (
            "D by the policy",
            facts(UP, Some(UP), None, Some(true)),
            facts(BG, Some(BG), None, Some(false)),
            "unlock-d",
            Some(text(UiText::UnlockApplied)),
        ),
        (
            "D by the mode",
            facts(UP, Some(UP), None, Some(true)),
            facts(UP, Some(UP), None, Some(false)),
            "unlock-d",
            None,
        ),
    ];
    for (name, from, to, key, said) in cases {
        let mut view = unlock_view();
        resize(&view, 390.0);
        let mut model = unlock_model(Some(from));
        view.render(&model);
        on_trust(&mut view, &mut model);
        tab_to(&view, key);
        let before = slots(&view);
        model.unlock_facts(Some(to), 2, false);
        view.render(&model);
        drawn(&view);
        assert!(unlock_rows(&view).is_empty(), "{name}: gone");
        assert_eq!(view.window().get_focus_id(), "own-peer-id", "{name}");
        match said {
            Some(said) => assert_eq!(announced(&view).as_deref(), Some(said), "{name}"),
            None => assert_eq!(slots(&view), before, "{name}: nothing said"),
        }
    }
}

/// A10: rotation, or a resize, with focus on a line keeps it there.
#[test]
fn a10_a_rotation_keeps_focus_on_the_line() {
    let mut view = unlock_view();
    resize(&view, 390.0);
    let mut model = unlock_model(Some(facts(UP, Some(UP), K, Some(true))));
    view.render(&model);
    on_trust(&mut view, &mut model);
    tab_to(&view, "unlock-d");
    resize(&view, 800.0);
    view.render(&model);
    drawn(&view);
    assert_eq!(view.window().get_focus_id(), "unlock-d", "landscape");
    resize(&view, 390.0);
    view.render(&model);
    drawn(&view);
    assert_eq!(view.window().get_focus_id(), "unlock-d", "and back");
}

/// A12: F9's transitions with the page open and a line focused: focus on
/// the first line now in that place, the ending said first, then each
/// line new or changed.
#[test]
fn a12_a_line_replaced_at_one_start_keeps_focus_in_place_and_says_it() {
    let both = |a: &str, b: &str| fill(UiText::AnnounceBoth, &[("first", a), ("rest", b)]);
    let d = text(UiText::UnlockRestartNeedsUnlock);
    let cases: [(&str, UnlockFacts, bool, UnlockFacts, &str, &str, String); 5] = [
        (
            "P-up to D",
            p_up(),
            false,
            facts(UP, Some(UP), None, Some(true)),
            "unlock-p",
            "unlock-d",
            both(text(UiText::UnlockApplied), d),
        ),
        (
            "P-down to K",
            facts(UP, Some(BG), STORAGE, Some(false)),
            false,
            facts(BG, Some(BG), K, Some(false)),
            "unlock-p",
            "unlock-k",
            both(
                text(UiText::UnlockApplied),
                text(UiText::UnlockOldKeyRemains),
            ),
        ),
        (
            "K with D to D",
            facts(UP, Some(UP), K, Some(true)),
            false,
            facts(UP, Some(UP), None, Some(true)),
            "unlock-k",
            "unlock-d",
            text(UiText::UnlockOldKeyRemoved).to_owned(),
        ),
        (
            "Storage to Keystore",
            p_up(),
            false,
            facts(BG, Some(UP), KEYSTORE, Some(false)),
            "unlock-p",
            "unlock-p",
            p_text(UiText::UnlockPendingNeedsLock, UiText::UnlockReasonKeystore),
        ),
        (
            "locked D to D",
            facts(UP, Some(UP), None, Some(true)),
            true,
            facts(UP, Some(UP), None, Some(true)),
            "unlock-d",
            "unlock-d",
            d.to_owned(),
        ),
    ];
    for (name, from, locked, to, at, then, said) in cases {
        let mut view = unlock_view();
        resize(&view, 390.0);
        let mut model = unlock_model(Some(from));
        model.authentication_needed(locked);
        view.render(&model);
        on_trust(&mut view, &mut model);
        tab_to(&view, at);
        model.authentication_needed(false);
        model.unlock_facts(Some(to), 2, false);
        view.render(&model);
        drawn(&view);
        assert_eq!(view.window().get_focus_id(), then, "{name}");
        assert_eq!(announced(&view).as_deref(), Some(said.as_str()), "{name}");
    }
}

/// A13: locked, the locked notice shown: (a) D in its locked words, or
/// none with foreground-only; (b) P-up on Trust and only the locked
/// notice on Chats; (c) the mode unknown, no D; (d) P-down and no D.
#[test]
fn a13_locked_states_show_the_header_policy_lines() {
    let locked_d = (
        "unlock-d".to_owned(),
        text(UiText::UnlockRestartNeedsUnlockLocked).to_owned(),
    );
    let cases: [(&str, UnlockFacts, Rows); 5] = [
        (
            "a, stay-reachable",
            facts(UP, Some(UP), None, Some(true)),
            vec![locked_d],
        ),
        (
            "a, foreground-only",
            facts(UP, Some(UP), None, Some(false)),
            vec![],
        ),
        (
            "b",
            facts(BG, Some(UP), None, Some(false)),
            vec![(
                "unlock-p".to_owned(),
                p_text(UiText::UnlockPendingNeedsLock, UiText::UnlockReasonOther),
            )],
        ),
        ("c, mode unknown", facts(UP, None, None, None), vec![]),
        (
            "d",
            facts(UP, Some(BG), None, Some(true)),
            vec![(
                "unlock-p".to_owned(),
                p_text(UiText::UnlockPendingNoLock, UiText::UnlockReasonOther),
            )],
        ),
    ];
    for (name, f, want) in cases {
        let mut view = unlock_view();
        resize(&view, 390.0);
        let mut model = unlock_model(Some(f));
        model.authentication_needed(true);
        view.render(&model);
        drawn(&view);
        assert!(
            !labelled(&view, text(UiText::AuthenticationNeeded)).is_empty(),
            "{name}: the locked notice"
        );
        assert!(
            !notice_shown(&view),
            "{name}: only the locked notice on Chats"
        );
        on_trust(&mut view, &mut model);
        assert_eq!(unlock_rows(&view), want, "{name}");
    }
}

/// After a discard Chats opens with focus on the discard's notice
/// (contact-cards section 9 item 1's focus table, j245): asked as R goes,
/// taken once the notice shows -- after a session notice above it clears
/// -- and never without the ask, as after an Unlock (unlock note F14,
/// the list heading).
#[test]
fn after_a_discard_focus_is_on_the_discards_notice() {
    use interweave_human_ui_model::{StoreRecovery, StoreScreen};
    for (asked, reconnecting) in [(true, false), (true, true), (false, false)] {
        let mut view = unlock_view();
        resize(&view, 390.0);
        let mut model = UiModel::new();
        if !reconnecting {
            model.client_event(ClientEvent::Session(SessionState::Ready {
                endpoint: Some(human()),
            }));
        }
        view.render(&model);
        view.show_identity(Some(interweave_human_ui_slint::store_page(
            &StoreRecovery::new(StoreScreen::Recovery, 1),
        )));
        drawn(&view);
        focus_try_again(&view);
        view.show_chats();
        let _ = intents(&mut view, &mut model);
        view.show_identity(None);
        view.show_once(UiText::StoreDiscarded);
        if asked {
            view.focus_once_notice();
        }
        view.render(&model);
        drawn(&view);
        if reconnecting {
            assert!(
                labelled(&view, text(UiText::StoreDiscarded)).is_empty(),
                "control: the session notice first"
            );
            assert_ne!(view.window().get_focus_id(), "notice", "not yet");
            model.client_event(ClientEvent::Session(SessionState::Ready {
                endpoint: Some(human()),
            }));
            view.render(&model);
            drawn(&view);
        }
        assert!(!labelled(&view, text(UiText::StoreDiscarded)).is_empty());
        assert_eq!(
            view.window().get_focus_id(),
            if asked {
                "notice"
            } else {
                "conversations-heading"
            },
            "asked {asked}, reconnecting {reconnecting}"
        );
    }
}

/// A held start's line is said once, politely, when it comes: drawn
/// again it says nothing more (add-a-peer §5.1). Mutation: announcing on
/// every showing fails here.
#[test]
fn a_held_starts_line_is_announced_once() {
    let mut view = view();
    resize(&view, 390.0);
    view.render(&UiModel::new());
    settle();
    let said = |view: &View| {
        format!(
            "{}{}",
            view.window().get_announcement_a(),
            view.window().get_announcement_b()
        )
    };
    let held = interweave_human_ui_slint::IdentityPage {
        primary: "Continue".into(),
        ..interweave_human_ui_slint::IdentityPage::default()
    };
    view.show_identity(Some(held.clone()));
    assert_eq!(said(&view), "", "control: nothing to say yet");
    let starting = interweave_human_ui_slint::IdentityPage {
        starting: "Starting InterWeave…".into(),
        ..held
    };
    view.show_identity(Some(starting.clone()));
    assert_eq!(said(&view), "Starting InterWeave…");
    view.window().set_announcement_a("".into());
    view.window().set_announcement_b("".into());
    view.show_identity(Some(starting));
    assert_eq!(said(&view), "", "drawn again: said once");
}

/// What a launch's owed Connect must not cover moves the count: a
/// conversation opened, the settings opened, a menu opened by its button,
/// closed again or not (add-a-peer section 5.1). A render alone moves
/// nothing. Mutation: dropping `Select` from the counted inputs, the
/// menus' count, or either left-to-right button's counting opener, fails
/// here; the right-to-left pair is the next test's.
#[test]
fn opening_something_from_chats_moves_its_count() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    view.render(&model);
    settle();
    let start = view.opened_from_chats();
    view.render(&model);
    assert_eq!(view.opened_from_chats(), start, "control: a render alone");
    labelled(&view, text(UiText::AppOptions))[0].invoke_accessible_default_action();
    assert!(view.window().get_chats_menu_open(), "the button opened it");
    let menu = view.opened_from_chats();
    assert_ne!(menu, start, "Chats' menu opened");
    view.window().set_chats_menu_open(false);
    assert_eq!(
        view.opened_from_chats(),
        menu,
        "closed again, still counted"
    );
    let key = direct(&peer());
    view.select(key.clone());
    let queued = view.opened_from_chats();
    assert_ne!(queued, menu, "a conversation, still queued (#651 F2)");
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    settle();
    let opened = view.opened_from_chats();
    assert_eq!(opened, queued, "its take moves the count no further");
    labelled(&view, text(UiText::MoreOptions))[0].invoke_accessible_default_action();
    assert!(view.window().get_menu_open(), "the button opened it");
    assert_ne!(view.opened_from_chats(), opened, "a conversation's menu");
    let opened = view.opened_from_chats();
    view.window().invoke_open_trust();
    let _ = intents(&mut view, &mut model);
    assert_ne!(view.opened_from_chats(), opened, "the settings");
}

/// A right-to-left window draws each menu's button in another place, a
/// conversation's More placed at its bar's left end (app.slint, the
/// header's More `IconButton`), the Chats bar's as the same element
/// mirrored: each moves the count as it does left to right (add-a-peer
/// section 5.1). Mutation: either of those
/// buttons setting its menu open itself fails here.
#[test]
fn a_right_to_left_menu_button_moves_the_count_too() {
    let mut view = view();
    view.window().set_rtl(true);
    resize(&view, 390.0);
    let mut model = UiModel::new();
    view.render(&model);
    settle();
    let start = view.opened_from_chats();
    labelled(&view, text(UiText::AppOptions))[0].invoke_accessible_default_action();
    assert!(view.window().get_chats_menu_open(), "the button opened it");
    let menu = view.opened_from_chats();
    assert_ne!(menu, start, "Chats' menu opened");
    view.window().set_chats_menu_open(false);
    view.select(direct(&peer()));
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    settle();
    let opened = view.opened_from_chats();
    labelled(&view, text(UiText::MoreOptions))[0].invoke_accessible_default_action();
    assert!(view.window().get_menu_open(), "the button opened it");
    assert_ne!(view.opened_from_chats(), opened, "a conversation's menu");
}

// --- `IdStartBusy` after the bound ---------------------------------------
//
// design/2026-10-19-android-identity.md section 6, "A start refused with
// the profile in use after the bound", and section 9's acceptance 15
// block of the same name. The model says the notice; these runs check
// where the view shows it, that it takes no focus, its Try again's
// disabled look, and where focus goes at each result. BLOCKED, not
// passed, here: that the notice's text is announced once and politely,
// and not again after a return's `LockHeld` (a screen reader on the
// phone; the card is a polite live region, `NoticeCard`), and the
// return, the recreation and the rotation runs, which need the
// Activity (android-platform's `ViewSide` and `Hub` tests hold the
// notice's state through them); that a new launch drops the notice
// (human-android's `onboard::launched` clearing it, which no host test
// reaches; the clearing itself is android-platform's view_side
// `a_start_refused_busy_shows_its_notice_until_another_answer`); and that
// a recreation while a start runs starts no second
// (`NetworkService.busy`, Kotlin); that only a showing which starts the
// service marks the notice's start running, one starting nothing
// (Show my phrase, authentication needed, a binding whose service runs)
// leaving Try again enabled; and that a return's start while C4, R4, R3
// or R2 shows `IdStartBusy` holds that screen and is counted for it
// (MainActivity.onStart deciding, human-android's
// `onboard::showing_starts`; the flow's half is ui-model's
// `a_showings_start_holds_as_try_again_and_asks_nothing` and
// `a_showings_start_refused_busy_again_raises_nothing`); that a granted
// prompt over that screen makes its restart the person's
// (`onboard::ask_service` calling the flow's `person_started`, held by
// ui-model's `a_granted_prompt_over_a_showings_start_answers_the_person`);
// and that an Unlock after a held start's prompt was cancelled or dropped
// restarts the bound service (`onboard::not_run` asking
// `Onboarding::start_ask`, RESTART once a start was asked).

/// Chats with `IdStartBusy` refused after the bound: a phone's window,
/// focus where the bound left it.
fn busy_chats() -> (View, UiModel) {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    view.render(&model);
    settle();
    model.start_busy(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    (view, model)
}

/// It shows under Chats' app bar and under a conversation's, with Try
/// again, whose focus reads the notice's words; never the locked notice;
/// and it takes no focus: Chats' title keeps it, and a conversation's
/// composer keeps it and what is typed in it (acceptance 15, the lead
/// run and "In a conversation").
///
/// Mutation: `follow_locked_notice` treating `StartBusy` as the locked
/// notice (focus asked of the card) fails here.
#[test]
fn the_busy_notice_shows_under_the_app_bar_and_takes_no_focus() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    view.render(&model);
    settle();
    let before = view.window().get_focus_id();
    model.start_busy(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    // Even with the locked notice's ask outstanding, which focuses that
    // notice's card once it shows.
    view.focus_locked_notice();
    view.render(&model);
    settle();
    let notice = the(&view, text(UiText::IdStartBusy));
    assert!(notice.size().width > 0.0, "laid out on Chats");
    let try_again = the(&view, text(UiText::TryAgain));
    assert_eq!(
        try_again.accessible_description().as_deref(),
        Some(text(UiText::IdStartBusy))
    );
    assert_eq!(try_again.accessible_enabled(), Some(true));
    assert!(labelled(&view, text(UiText::AuthenticationNeeded)).is_empty());
    assert_eq!(view.window().get_focus_id(), before, "focus stays");

    let alice = peer();
    model.start_busy(None);
    model.received(received(1, &alice, "hi"));
    open(&mut view, &mut model, &direct(&alice));
    settle();
    tab_to(&view, "composer");
    view.window().invoke_draft_edited("ab".into());
    let _ = intents(&mut view, &mut model);
    model.start_busy(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    view.window().invoke_draft_edited("abc".into());
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    settle();
    the(&view, text(UiText::IdStartBusy));
    assert_eq!(view.window().get_focus_id(), "composer", "focus stays");
    assert_eq!(model.composer(&direct(&alice)).draft, "abc");
}

/// Try again makes one start and is inert until it answers: disabled,
/// its stop and focus kept, and a second Enter, a screen reader's
/// activate and the window's own press ask nothing; no `ConnectStarting`
/// shows. `LockHeld` again gives it back enabled, focus still on it
/// (acceptance 15, "Pressed by a key, on Chats").
///
/// Mutations: `notice-action-enabled` left true while the start runs, or
/// the model offering `RetryStart` then, fails here.
#[test]
fn the_busy_notices_try_again_is_inert_while_its_start_runs() {
    let (mut view, mut model) = busy_chats();
    tab_to(&view, "notice");
    enter(&view);
    assert_eq!(intents(&mut view, &mut model), [Intent::RetryStart]);
    model.retry_start_asked();
    view.render(&model);
    settle();
    let try_again = the(&view, text(UiText::TryAgain));
    assert_eq!(try_again.accessible_enabled(), Some(false), "disabled");
    assert_eq!(view.window().get_focus_id(), "notice", "focus stays on it");
    enter(&view);
    try_again.invoke_accessible_default_action();
    view.window().invoke_notice_pressed();
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "nothing more starts"
    );
    assert!(labelled(&view, text(UiText::ConnectStarting)).is_empty());

    // `LockHeld` again.
    model.start_busy(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    assert_eq!(
        the(&view, text(UiText::TryAgain)).accessible_enabled(),
        Some(true),
        "enabled again"
    );
    assert_eq!(
        view.window().get_focus_id(),
        "notice",
        "focus on the notice"
    );
}

/// A start that succeeds takes the notice away: with focus on Try again,
/// focus goes to Chats' list heading, or in a conversation to its
/// composer (unlock note F14); with focus elsewhere, it stays (acceptance
/// 15, "Pressed by a key", "In a conversation", "Pressed by a tap").
///
/// Mutation: the success branch of `follow_locked_notice` left to the
/// locked notice alone (focus lost with the card) fails here.
#[test]
fn a_busy_start_that_succeeds_moves_focus_only_from_try_again() {
    let (mut view, mut model) = busy_chats();
    tab_to(&view, "notice");
    enter(&view);
    let _ = intents(&mut view, &mut model);
    model.retry_start_asked();
    view.render(&model);
    settle();
    model.start_busy(None);
    view.render(&model);
    settle();
    assert!(
        labelled(&view, text(UiText::IdStartBusy)).is_empty(),
        "gone"
    );
    assert_eq!(
        view.window().get_focus_id(),
        "conversations-heading",
        "Chats: the list heading"
    );
}

/// As [`a_busy_start_that_succeeds_moves_focus_only_from_try_again`],
/// with focus elsewhere, as after a tap: neither the press nor the
/// success moves it. Pressed here by the button's default action, which
/// moves no focus; whether a pointer tap on the phone moves the window's
/// focus is not exercised by this backend: BLOCKED, the device run's.
#[test]
fn a_busy_start_pressed_by_a_tap_moves_no_focus() {
    let (mut view, mut model) = busy_chats();
    let before = view.window().get_focus_id();
    assert_ne!(before, "notice", "control");
    press(&view, text(UiText::TryAgain));
    assert_eq!(intents(&mut view, &mut model), [Intent::RetryStart]);
    model.retry_start_asked();
    view.render(&model);
    settle();
    assert_eq!(view.window().get_focus_id(), before, "the press moves none");
    model.start_busy(None);
    view.render(&model);
    settle();
    assert_eq!(view.window().get_focus_id(), before, "nor the success");
}

/// As [`a_busy_start_that_succeeds_moves_focus_only_from_try_again`], in
/// a conversation: focus on Try again goes to the composer.
#[test]
fn a_busy_start_that_succeeds_in_a_conversation_focuses_the_composer() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    let alice = peer();
    model.received(received(1, &alice, "hi"));
    open(&mut view, &mut model, &direct(&alice));
    model.start_busy(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    tab_to(&view, "notice");
    enter(&view);
    assert_eq!(intents(&mut view, &mut model), [Intent::RetryStart]);
    model.retry_start_asked();
    view.render(&model);
    settle();
    model.start_busy(None);
    view.render(&model);
    settle();
    assert_eq!(view.window().get_focus_id(), "composer");
}

/// `Refused` for a start that compared with C4's `PeerId` and was refused
/// after the bound (identity note section 6, An answer after the bound)
/// is placed as `IdStartBusy` is: under Chats' app bar with Try again,
/// whose focus reads its words, and it takes no focus; Try again is
/// inert while its start runs; refused the same again it is enabled,
/// focus kept on it; a start that succeeds then takes focus from Try
/// again to the list heading. Its announcement is the card's live
/// region: BLOCKED here, as for `IdStartBusy`.
///
/// Mutations: `follow_locked_notice` leaving `StartRefused` out of the
/// notices that hand focus on (focus left on the gone card), or
/// `notice-action-enabled` left true while its start runs, fails here.
#[test]
fn a_refused_compared_start_shows_as_the_busy_notice_does() {
    let words = interweave_human_ui_model::fill(
        text(UiText::Refused),
        &[(
            "reason",
            placeholder_en::error(
                RuntimeHost::Embedded,
                interweave_human_ui_model::ErrorClass::Internal,
            ),
        )],
    );
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    view.render(&model);
    settle();
    let before = view.window().get_focus_id();
    model.start_refused(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    assert!(the(&view, &words).size().width > 0.0, "laid out on Chats");
    let try_again = the(&view, text(UiText::TryAgain));
    assert_eq!(
        try_again.accessible_description().as_deref(),
        Some(words.as_str())
    );
    assert_eq!(view.window().get_focus_id(), before, "focus stays");

    tab_to(&view, "notice");
    enter(&view);
    assert_eq!(intents(&mut view, &mut model), [Intent::RetryStart]);
    model.retry_start_asked();
    view.render(&model);
    settle();
    let try_again = the(&view, text(UiText::TryAgain));
    assert_eq!(try_again.accessible_enabled(), Some(false), "disabled");
    enter(&view);
    assert!(intents(&mut view, &mut model).is_empty(), "nothing more");

    model.start_refused(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    assert_eq!(
        the(&view, text(UiText::TryAgain)).accessible_enabled(),
        Some(true),
        "refused again: enabled"
    );
    assert_eq!(view.window().get_focus_id(), "notice", "focus kept");

    enter(&view);
    let _ = intents(&mut view, &mut model);
    model.retry_start_asked();
    view.render(&model);
    settle();
    model.start_refused(None);
    view.render(&model);
    settle();
    assert!(labelled(&view, &words).is_empty(), "gone");
    assert_eq!(
        view.window().get_focus_id(),
        "conversations-heading",
        "Chats: the list heading"
    );
}

/// Try again's prompt cancelled: the locked notice takes `IdStartBusy`'s
/// place, with focus on it, as the root asks after any cancel (unlock
/// note §11, L1, F11; acceptance 15, "The prompt").
#[test]
fn a_cancelled_prompt_for_try_again_shows_the_locked_notice_focused() {
    let (mut view, mut model) = busy_chats();
    press(&view, text(UiText::TryAgain));
    let _ = intents(&mut view, &mut model);
    model.retry_start_asked();
    view.render(&model);
    settle();
    // The start refused for the person, its prompt cancelled.
    model.start_busy(None);
    model.authentication_needed(true);
    view.focus_locked_notice();
    view.render(&model);
    settle();
    assert!(labelled(&view, text(UiText::IdStartBusy)).is_empty());
    the(&view, text(UiText::AuthenticationNeeded));
    assert_eq!(
        view.window().get_focus_id(),
        "notice",
        "on the locked notice"
    );
}

/// A page with no place for session notices shows none and keeps focus;
/// Back to Chats shows `IdStartBusy` there (acceptance 15, "Elsewhere";
/// the Trust page is the one such page the view itself opens).
#[test]
fn the_busy_notice_waits_for_chats_on_a_page_without_one() {
    let mut view = view();
    resize(&view, 390.0);
    let mut model = UiModel::new();
    view.render(&model);
    open_trust(&view);
    let _ = intents(&mut view, &mut model);
    settle();
    let before = view.window().get_focus_id();
    model.start_busy(Some(StartBusy::Shown));
    view.render(&model);
    settle();
    assert_eq!(view.window().get_focus_id(), before, "focus stays");
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    settle();
    the(&view, text(UiText::IdStartBusy));
}

/// Two short turns, as a focus move takes to be reported.
fn bar_settle() {
    for _ in 0..2 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        slint::platform::update_timers_and_animations();
    }
}

/// The Tab walk of `view` from where focus stands.
fn bar_walk(view: &View, steps: usize) -> common::TabWalk {
    common::tab_walk(
        view.window().window(),
        || view.window().get_focus_id().to_string(),
        bar_settle,
        steps,
    )
}

/// Identities section 11, "Keys": a right-to-left window mirrors where
/// the controls stand and never their Tab order or reading order. The
/// Trust pane's bar holds the arrow and a title that is no stop, so its
/// order is the tree's reading order. Mutation: the arrow declared after
/// the title under `root.rtl` again (the title read before it).
#[test]
fn bar_tab_order_trust_pane_is_the_same_right_to_left() {
    let back = text(UiText::BackToConversations);
    let walk = |rtl: bool| {
        let mut view = view();
        let mut model = UiModel::new();
        view.window().set_rtl(rtl);
        trust_settings(&mut view, &mut model, &peer(), &[peer()]);
        bar_settle();
        let order = common::reading_order(view.window(), &[back, text(UiText::TrustHeading)]);
        (bar_walk(&view, 6), order)
    };
    let ((ltr, ltr_order), (rtl, rtl_order)) = (walk(false), walk(true));
    common::assert_tab_order_unmirrored(&ltr, &rtl, &["close-trust"]);
    assert_eq!(rtl_order, ltr_order, "the reading order, right to left");
    assert_eq!(ltr_order, [back, text(UiText::TrustHeading)]);
}

/// The trust dialog's two buttons: "Do not change" before the act in both
/// directions, while right to left they stand mirrored. Mutation: the
/// buttons declared in the other order under `root.rtl` again.
#[test]
fn bar_tab_order_trust_dialog_buttons_are_the_same_right_to_left() {
    let walk = |rtl: bool| {
        let mut view = view();
        let mut model = UiModel::new();
        view.window().set_rtl(rtl);
        let (me, carol) = (peer(), peer());
        trust_settings(&mut view, &mut model, &me, std::slice::from_ref(&carol));
        removal_of(&view, &carol).invoke_accessible_default_action();
        let _ = intents(&mut view, &mut model);
        view.render(&model);
        assert!(view.window().get_has_pending(), "asked");
        bar_settle();
        let cancel = labelled(&view, text(UiText::CancelChange));
        let confirm = confirm_button(&view);
        let (cancel_x, confirm_x) = (
            cancel[0].absolute_position().x,
            confirm.absolute_position().x,
        );
        assert_eq!(
            cancel_x < confirm_x,
            !rtl,
            "placed mirrored: cancel {cancel_x}, confirm {confirm_x}"
        );
        // Two stops in a dialog that keeps Tab inside it cycle the same
        // whichever is declared first: the tree's order is what is held.
        let question = view.window().get_pending_text();
        let tree = all(&view);
        let cancel_at = tree
            .iter()
            .position(|e| e.accessible_label().as_deref() == Some(text(UiText::CancelChange)))
            .expect("Do not change in the tree");
        let confirm_at = tree
            .iter()
            .position(|e| {
                e.accessible_description().as_deref() == Some(question.as_str())
                    && e.accessible_label().as_deref() != Some(text(UiText::CancelChange))
            })
            .expect("the act in the tree");
        assert!(
            cancel_at < confirm_at,
            "Do not change is read before the act"
        );
        bar_walk(&view, 3)
    };
    let (ltr, rtl) = (walk(false), walk(true));
    common::assert_tab_order_unmirrored(&ltr, &rtl, &["trust-cancel", "trust-confirm"]);
}

/// The conversation's header: Back (on a phone), the title, More options,
/// the same Tab order in both directions while Back stands at the line's
/// start and More at its end (look.rs'
/// `the_conversation_bar_and_its_menu_mirror_right_to_left` holds the
/// places). Mutation: More declared before the title under `root.rtl`
/// again.
#[test]
fn bar_tab_order_conversation_header_is_the_same_right_to_left() {
    let walk = |rtl: bool| {
        let mut view = view();
        let mut model = UiModel::new();
        let alice = peer();
        view.window()
            .window()
            .set_size(slint::LogicalSize::new(390.0, 1600.0));
        common::phone_text(view.window().window());
        view.window().set_rtl(rtl);
        model.received(received(1, &alice, "hi"));
        model.read(RowId::from_stored(1));
        let _ = open(&mut view, &mut model, &direct(&alice));
        bar_settle();
        let back = the(&view, text(UiText::BackToConversations));
        let more = the(&view, text(UiText::MoreOptions));
        assert_eq!(
            back.absolute_position().x > more.absolute_position().x,
            rtl,
            "placed mirrored"
        );
        let order = common::reading_order(
            view.window(),
            &[text(UiText::BackToConversations), text(UiText::MoreOptions)],
        );
        (bar_walk(&view, 8), order)
    };
    let ((ltr, ltr_order), (rtl, rtl_order)) = (walk(false), walk(true));
    common::assert_tab_order_unmirrored(
        &ltr,
        &rtl,
        &["back-to-list", "header-title", "more-options"],
    );
    assert_eq!(rtl_order, ltr_order, "the reading order, right to left");
    // The snackbar wait ranks by this walk, right to left too.
    let page = interweave_human_ui_slint::rank_probe::Page::Conversation { reader_open: false };
    common::assert_ranking_follows(
        page,
        &rtl,
        &["back-to-list", "header-title", "more-options"],
    );
}

/// `bob` removed from the trust settings under `model`: the outcome it
/// ends in is the model's latest.
fn untrusted_under(model: &mut UiModel, me: &TransportIdentity, bob: &TransportIdentity) {
    let removal = TrustChange {
        peer: bob.clone(),
        allowed: false,
    };
    let _ = model
        .trust_settings_mut()
        .input(interweave_human_ui_model::TrustInput::ProposeRevoke(
            bob.clone(),
        ));
    let _ = model
        .trust_settings_mut()
        .input(interweave_human_ui_model::TrustInput::Confirm(
            removal.clone(),
        ));
    model.trust_settings_mut().set(
        removal,
        Ok(TrustList {
            local_peer: Some(me.clone()),
            allowed: Vec::new(),
        }),
    );
}

/// The window's two announcement slots as they stand: each announcement
/// swaps them, so a render that said nothing leaves them as they were.
fn announcement_slots(view: &View) -> [String; 2] {
    [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ]
}

/// A kept model shown again after a newer one -- its trust outcome said
/// under it already -- says nothing, and the newer model shown once more
/// says nothing twice: the view's mark is the highest outcome announced.
/// Mutation: `trust_announced` assigned the model's count instead of
/// raised to it (`lib.rs`) -- the newer model's outcome is said again.
#[test]
fn a_kept_models_older_trust_outcome_does_not_lower_what_the_view_has_said() {
    let mut view = view();
    let (me, bob, carol) = (peer(), peer(), peer());
    let mut kept = UiModel::new();
    trust_settings(&mut view, &mut kept, &me, std::slice::from_ref(&bob));
    untrusted_under(&mut kept, &me, &bob);
    view.render(&kept);

    let mut newer = UiModel::new();
    let _ = newer.trust_settings_mut().opened();
    newer.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: vec![TrustRow::configured(carol.clone())],
    }));
    view.render(&newer);
    untrusted_under(&mut newer, &me, &carol);
    view.render(&newer);
    assert!(
        kept.trust_settings().outcome().1 < newer.trust_settings().outcome().1,
        "control: the kept model's outcome is older"
    );
    let heard = announcement_slots(&view);
    assert!(
        heard
            .iter()
            .any(|s| s.contains(&fill(UiText::PeerUntrusted, &[("peer", carol.as_str())]))),
        "control: the newer outcome is said: {heard:?}"
    );

    view.render(&kept);
    assert_eq!(
        announcement_slots(&view),
        heard,
        "the kept outcome is not said"
    );
    view.render(&newer);
    assert_eq!(announcement_slots(&view), heard, "nor the newer one twice");
}
