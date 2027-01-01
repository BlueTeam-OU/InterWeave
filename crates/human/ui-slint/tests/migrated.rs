// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The Stage 22 migration notice's view
//! (design/2026-11-19-stage22-migration-notice.md): the banner in Chats'
//! notice slot under every session notice, its Details, the dialog of
//! what the update removed, and where focus goes -- section 6's table row
//! by row, and the view's half of section 9's acceptance items -- through
//! Slint's testing backend, as `views.rs` reads a window.
//!
//! What this cannot prove: that a platform adapter exports this tree or
//! that a screen reader says the live region (the desktop's AT-SPI cases
//! are desktop-e2e's), the store's row and its delete (app-core's
//! `tests/migrated.rs`; desktop-e2e's `human_app/migrated.rs`), a frame
//! drawn, or Android's own Back and font scale (the view's `back` and a
//! platform font size stand in for them).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use i_slint_backend_testing::ElementHandle;
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{ClientEvent, Origin, Received, SessionState};
use interweave_human_core::RowId;
use interweave_human_ui_model::{
    ConversationKey, HeldIdentity, IdentityKey, IdentityState, Intent, MigratedCounts,
    MigratedNotice, RuntimeHost, UiModel, UiText, fill, placeholder_en,
};
use interweave_human_ui_slint::{View, ViewEvent};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportIdentity};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle as _, Model as _};

thread_local! {
    static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A shown window `width` wide, the testing platform set once per thread.
fn view(width: f32) -> View {
    if !PLATFORM.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window().show().expect("shown");
    resize(&view, width, 800.0);
    view
}

fn resize(view: &View, width: f32, height: f32) {
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, height));
    common::phone_or_desktop_text(view.window().window(), width < 600.0);
    slint::platform::update_timers_and_animations();
}

fn human() -> EndpointId {
    endpoint_id("human")
}

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

/// One of each discard, each count different, so a line read under
/// another's number fails.
const ALL: MigratedCounts = MigratedCounts {
    not_sent: 2,
    may_have_reached: 3,
    cards: 4,
    unread: 5,
    kept: 6,
    conversations: 7,
    contacts: 8,
    combined: 9,
};

/// A model whose session runs, with one conversation, told `counts` as a
/// start's row. Returns the conversation.
fn model(counts: MigratedCounts) -> (UiModel, ConversationKey) {
    let mut model = UiModel::new();
    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    let peer: TransportIdentity = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer id");
    model.received(Received {
        row: RowId::from_stored(1),
        origin: Origin::Direct {
            peer: peer.clone(),
            endpoint: human(),
        },
        envelope: HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{:032x}", 1),
            text: "hello".to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: 1,
    });
    model.migrated_notice(MigratedNotice::Absent.found(Some(counts)));
    let key = ConversationKey::Direct {
        peer,
        endpoint: Some(human()),
    };
    (model, key)
}

/// The timers a render's focus asks run on, and the turn after.
fn settle() {
    slint::platform::update_timers_and_animations();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    slint::platform::update_timers_and_animations();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(50));
    slint::platform::update_timers_and_animations();
}

/// Render, lay the tree out as a frame would (an `if` element exists only
/// once walked), and let the focus asked land.
fn draw(view: &mut View, model: &UiModel) {
    view.render(model);
    let _ = i_slint_backend_testing::ElementQuery::from_root(view.window()).find_first();
    settle();
    let _ = i_slint_backend_testing::ElementQuery::from_root(view.window()).find_first();
    settle();
}

/// The root's loop: take until empty, applying OK's acknowledgement to
/// the model as the root's model side does (app-core `model_side.rs`).
fn take(view: &mut View, model: &mut UiModel) -> Vec<Intent> {
    let mut out = Vec::new();
    loop {
        let events = view.take_events(model);
        if events.is_empty() {
            settle();
            return out;
        }
        for event in events {
            match event {
                ViewEvent::Intent(Intent::AcknowledgeMigrated) => {
                    model.migrated_notice(model.migrated().acknowledged());
                    out.push(Intent::AcknowledgeMigrated);
                }
                ViewEvent::Intent(intent) => out.push(intent),
                ViewEvent::DraftChanged { key, draft } => model.draft_changed(key, draft),
                _ => {}
            }
        }
    }
}

fn labelled(view: &View, label: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(view.window(), label).collect()
}

fn the(view: &View, label: &str) -> ElementHandle {
    let mut found = labelled(view, label);
    assert_eq!(found.len(), 1, "exactly one element labelled {label:?}");
    found.remove(0)
}

fn focus(view: &View) -> String {
    view.window().get_focus_id().to_string()
}

fn key(view: &View, k: Key) {
    let k: slint::SharedString = k.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: k.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text: k });
    settle();
    let _ = i_slint_backend_testing::ElementQuery::from_root(view.window()).find_first();
    settle();
}

/// TAB until focus is on an element whose id starts with `prefix`.
fn tab_to(view: &View, prefix: &str) {
    for _ in 0..40 {
        if focus(view).starts_with(prefix) {
            return;
        }
        key(view, Key::Tab);
    }
    panic!("no TAB stop {prefix:?}");
}

fn banner_shown(view: &View) -> bool {
    !labelled(view, text(UiText::MigratedBanner)).is_empty()
}

/// The banner's Details: the `Details` whose description is the banner's
/// text (the card's rule, section 8).
fn details(view: &View) -> ElementHandle {
    let found: Vec<_> = labelled(view, text(UiText::Details))
        .into_iter()
        .filter(|e| e.accessible_description().as_deref() == Some(text(UiText::MigratedBanner)))
        .collect();
    assert_eq!(found.len(), 1, "one Details on the banner");
    found.into_iter().next().unwrap()
}

/// The dialog's count lines as section 4 words them for `counts`.
fn lines_of(counts: MigratedCounts) -> Vec<String> {
    counts
        .lines()
        .iter()
        .map(|l| fill(text(l.text), &[("n", &l.n.to_string())]))
        .collect()
}

/// The count lines the window was handed.
fn handed(view: &View) -> Vec<String> {
    let lines = view.window().get_migrated_lines();
    (0..lines.row_count())
        .filter_map(|i| lines.row_data(i))
        .map(|s| s.to_string())
        .collect()
}

/// Every element's label, in the tree's order: the order a screen reader
/// walks.
fn reading_order(view: &View) -> Vec<String> {
    i_slint_backend_testing::ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
        .collect()
}

/// Every text the window holds for a screen reader: labels and
/// descriptions.
fn all_texts(view: &View) -> Vec<String> {
    i_slint_backend_testing::ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .flat_map(|e| {
            [e.accessible_label(), e.accessible_description()]
                .into_iter()
                .flatten()
                .map(|s| s.to_string())
        })
        .collect()
}

/// Section 6 row 1, acceptance 2: an open with the row, nothing over
/// Chats, shows the banner with focus on its Details, whose description
/// is the banner's words; the card sits where the slot's session notice
/// sits, so nothing below the slot moved; and the live region is the
/// card's. Mutations: `follow_migrated` asking nothing fails the focus
/// assertion; `render_migrated` offering the banner under a session
/// notice fails "not under the locked notice".
#[test]
fn an_open_with_the_row_shows_the_banner_with_focus_on_details() {
    let mut view = view(390.0);
    let (mut model, _) = model(ALL);
    model.authentication_needed(true);
    draw(&mut view, &model);
    assert!(!banner_shown(&view), "not under the locked notice");
    let slot_y = the(&view, &notice_text(&view)).absolute_position().y;

    // A fresh window and model: the open itself.
    let mut view = self::view(390.0);
    let (model, _) = self::model(ALL);
    draw(&mut view, &model);
    let banner = the(&view, text(UiText::MigratedBanner));
    assert!(banner.size().width > 0.0, "laid out");
    assert_eq!(
        banner.accessible_live_region(),
        Some(i_slint_backend_testing::AccessibleLiveness::Polite),
        "the notice card's live region"
    );
    assert!(
        (banner.absolute_position().y - slot_y).abs() < 0.5,
        "in the slot's place: {} against {slot_y}",
        banner.absolute_position().y
    );
    let _ = details(&view);
    assert_eq!(focus(&view), "migrated-details", "focus on Details");
}

/// Row 1 on a wide window, no conversation open: the banner is the
/// pane's, and its Details takes focus at the open.
#[test]
fn a_wide_open_with_no_conversation_puts_focus_on_details() {
    let mut view = view(1000.0);
    let (model, _) = model(ALL);
    draw(&mut view, &model);
    assert!(banner_shown(&view), "the pane's banner");
    assert_eq!(focus(&view), "migrated-details");
}

/// The words of the one session notice drawn, read from the window.
fn notice_text(view: &View) -> String {
    view.window().get_notice().to_string()
}

/// Section 6 row 5 and 6, acceptance 3 and 5: Enter on Details opens the
/// dialog with focus on OK and the count lines in section 4's order,
/// each its count; a screen reader's activate opens it on its title.
/// The tree reads the title, the lines in order, why, what stayed, then
/// OK. Escape and Back close it, change nothing -- no intent, the banner
/// stays -- and put focus back on Details. Mutations: `open-migrated`
/// ignoring `by-key` fails "Enter: OK"; `close-migrated` not calling
/// back fails "Escape: Details"; handle-back without the dialog's arm
/// fails "Back takes it".
#[test]
fn details_opens_the_dialog_and_escape_or_back_closes_it_unchanged() {
    let mut view = view(390.0);
    let (mut model, _) = model(ALL);
    draw(&mut view, &model);
    assert_eq!(focus(&view), "migrated-details", "control");

    key(&view, Key::Return);
    assert!(view.window().get_migrated_open(), "Details opens it");
    assert_eq!(focus(&view), "migrated-ok", "Enter: OK");
    let lines = lines_of(ALL);
    assert_eq!(lines.len(), 8);
    assert_eq!(handed(&view), lines, "section 4's lines and counts");
    let order: Vec<String> = reading_order(&view)
        .into_iter()
        .filter(|l| {
            l == text(UiText::MigratedTitle)
                || lines.contains(l)
                || l == text(UiText::MigratedWhy)
                || l == text(UiText::MigratedKeptWhat)
                || l == text(UiText::MigratedOk)
        })
        .collect();
    let mut expected = vec![text(UiText::MigratedTitle).to_owned()];
    expected.extend(lines.iter().cloned());
    expected.extend([
        text(UiText::MigratedWhy).to_owned(),
        text(UiText::MigratedKeptWhat).to_owned(),
        text(UiText::MigratedOk).to_owned(),
    ]);
    assert_eq!(order, expected, "the reading order of section 8");

    key(&view, Key::Escape);
    assert!(!view.window().get_migrated_open(), "Escape closes it");
    assert!(
        take(&mut view, &mut model).is_empty(),
        "nothing for the model"
    );
    assert_eq!(focus(&view), "migrated-details", "Escape: Details");
    draw(&mut view, &model);
    assert!(banner_shown(&view), "the banner stays");

    details(&view).invoke_accessible_default_action();
    settle();
    assert_eq!(focus(&view), "migrated-title", "a screen reader: the title");
    assert!(view.back(), "Back takes it");
    assert!(!view.window().get_migrated_open(), "Back closes it");
    assert!(
        take(&mut view, &mut model).is_empty(),
        "nothing for the model"
    );
    assert_eq!(focus(&view), "migrated-details", "Back: Details");
    assert!(model.migrated_banner(), "the row is still wanted");
}

/// The dialog is modal: TAB moves between its title and OK and never to
/// the window under it.
#[test]
fn tab_stays_in_the_dialog() {
    let mut view = view(390.0);
    let (model, _) = model(ALL);
    draw(&mut view, &model);
    key(&view, Key::Return);
    assert_eq!(focus(&view), "migrated-ok");
    key(&view, Key::Tab);
    assert_eq!(focus(&view), "migrated-title");
    key(&view, Key::Tab);
    assert_eq!(focus(&view), "migrated-ok");
}

/// Acceptance 3, 4 and 4a's line selection, as the window draws it: only
/// never-attempted pending shows `MigratedNotSent` alone; only attempted
/// pending shows `MigratedMayHaveReached` and no not-sent line; one
/// combined contact shows `MigratedCombined` 1 alone; a lone card
/// proposal shows `MigratedCards` and no unread line. The selection is the
/// model's (ui-model `lines_follow_section_4s_order_and_skip_zero`); this
/// holds the window to it.
#[test]
fn the_dialog_draws_only_the_counts_above_zero() {
    let only = |f: fn(&mut MigratedCounts)| {
        let mut c = MigratedCounts::default();
        f(&mut c);
        c
    };
    for (counts, line) in [
        (
            only(|c| c.not_sent = 3),
            fill(text(UiText::MigratedNotSent), &[("n", "3")]),
        ),
        (
            only(|c| c.may_have_reached = 2),
            fill(text(UiText::MigratedMayHaveReached), &[("n", "2")]),
        ),
        (
            only(|c| c.combined = 1),
            fill(text(UiText::MigratedCombinedOne), &[("n", "1")]),
        ),
        (
            only(|c| c.cards = 1),
            fill(text(UiText::MigratedCardsOne), &[("n", "1")]),
        ),
    ] {
        let mut view = view(390.0);
        let (model, _) = model(counts);
        draw(&mut view, &model);
        key(&view, Key::Return);
        assert_eq!(handed(&view), std::slice::from_ref(&line), "{counts:?}");
        assert_eq!(labelled(&view, &line).len(), 1, "drawn: {line}");
        let texts = all_texts(&view);
        for other in [
            UiText::MigratedNotSent,
            UiText::MigratedNotSentOne,
            UiText::MigratedUnread,
            UiText::MigratedUnreadOne,
            UiText::MigratedKept,
            UiText::MigratedKeptOne,
        ] {
            let head = text(other).split("{n}").nth(1).expect("a template");
            if line.contains(head) {
                continue;
            }
            assert!(
                texts.iter().all(|t| !t.contains(head)),
                "{counts:?} draws no {other:?}"
            );
        }
    }
}

/// Section 6 row 7, acceptance 6's view half: OK closes the dialog,
/// raises `AcknowledgeMigrated` once, takes the banner away at once and
/// for good, and puts focus on the Chats list heading. Mutations: the
/// OK arm not setting `MigratedCloses::ok` fails "at a render before the root
/// has applied OK"; `migrated_closed` targeting Details after OK fails
/// the focus.
#[test]
fn ok_acknowledges_and_puts_focus_on_the_list_heading() {
    let mut view = view(390.0);
    let (mut model, _) = model(ALL);
    draw(&mut view, &model);
    key(&view, Key::Return);
    key(&view, Key::Return);
    assert!(!view.window().get_migrated_open(), "OK closes it");
    assert!(!banner_shown(&view), "gone at once");
    draw(&mut view, &model);
    assert!(
        !banner_shown(&view),
        "and at a render before the root has applied OK"
    );
    assert_eq!(
        take(&mut view, &mut model),
        [Intent::AcknowledgeMigrated],
        "the delete asked once"
    );
    draw(&mut view, &model);
    assert_eq!(focus(&view), "conversations-heading", "the list heading");
    assert!(!banner_shown(&view), "and gone after the model's answer");
    assert!(take(&mut view, &mut model).is_empty());
}

/// Section 6's last OK row: on a wide window with a conversation open
/// the banner is the pane's, as the discard's notice is, and OK puts
/// focus on the Chats pane's heading, not the conversation's.
#[test]
fn ok_on_a_wide_window_with_a_conversation_open_focuses_the_chats_heading() {
    let mut view = view(1000.0);
    let (mut model, conversation) = model(ALL);
    view.select(conversation.clone());
    let _ = take(&mut view, &mut model);
    draw(&mut view, &model);
    assert!(
        view.window().get_pane_shown(),
        "control: the conversation shows"
    );
    assert!(banner_shown(&view), "the pane's banner");
    details(&view).invoke_accessible_default_action();
    settle();
    let ok = the(&view, text(UiText::MigratedOk));
    ok.invoke_accessible_default_action();
    assert_eq!(take(&mut view, &mut model), [Intent::AcknowledgeMigrated]);
    draw(&mut view, &model);
    assert_eq!(focus(&view), "conversations-heading");
}

/// Section 3's "Never": a narrow window on a conversation does not show
/// the banner in its notice slot; back on Chats, it shows. Mutation: the
/// pane's card without `!narrow` fails it.
#[test]
fn a_narrow_conversation_never_shows_the_banner() {
    let mut view = view(390.0);
    let (mut model, conversation) = model(ALL);
    view.select(conversation.clone());
    let _ = take(&mut view, &mut model);
    view.window().set_list_shown(false);
    draw(&mut view, &model);
    assert!(!banner_shown(&view), "not in the conversation's slot");
    assert!(view.back(), "control: Back to Chats");
    let _ = take(&mut view, &mut model);
    draw(&mut view, &model);
    assert!(banner_shown(&view), "on Chats");
}

/// Section 6 row 2, acceptance 8's first run: opened under storage
/// degraded the banner is not drawn; when the notice goes, it shows with
/// focus on Details. Mutation: `follow_migrated` asking nothing fails it.
#[test]
fn the_banner_takes_focus_when_the_session_notice_before_it_goes() {
    let mut view = view(390.0);
    let (mut model, _) = model(ALL);
    model.client_event(ClientEvent::Session(SessionState::StorageDegraded));
    draw(&mut view, &model);
    assert!(!banner_shown(&view), "not under storage degraded");
    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    draw(&mut view, &model);
    assert!(banner_shown(&view));
    assert_eq!(focus(&view), "migrated-details");
}

/// The same with focus on the storage notice's own action when it goes.
/// Mutation: `moved_by_person` answering true for "notice" fails it.
#[test]
fn the_banner_takes_focus_from_a_session_notice_that_had_it() {
    let mut view = view(390.0);
    let (mut model, _) = model(ALL);
    model.client_event(ClientEvent::Session(SessionState::StorageDegraded));
    draw(&mut view, &model);
    tab_to(&view, "notice");
    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    draw(&mut view, &model);
    assert_eq!(focus(&view), "migrated-details");
}

/// Section 6 row 4, acceptance 8's second run: the person moved focus
/// into the list while storage degraded held the banner back; when it
/// shows, focus stays where they put it. Mutation: `follow_migrated`
/// without the `moved_by_person` check fails it.
#[test]
fn a_late_banner_leaves_focus_the_person_moved_on_chats() {
    let mut view = view(390.0);
    let (mut model, _) = model(ALL);
    model.client_event(ClientEvent::Session(SessionState::StorageDegraded));
    draw(&mut view, &model);
    tab_to(&view, "conversation:");
    let at = focus(&view);
    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    draw(&mut view, &model);
    assert!(banner_shown(&view), "control: it shows");
    assert_eq!(focus(&view), at, "focus stays");
}

/// Section 6 row 3: an identity screen raised at the open holds the
/// banner's focus; when it goes, focus is on Details -- also when the
/// person moved focus on that screen, where the identity-screen row
/// applies, not the late banner's. Mutation: `moved_by_person` without
/// `on_identity_page` fails it.
#[test]
fn the_banner_takes_focus_when_an_identity_screen_over_it_goes() {
    use interweave_human_ui_model::{IdentityFlow, RecoveryReason, Start};
    let mut view = view(390.0);
    let (model, _) = model(ALL);
    let k1 = IdentityFlow::new(
        &["act", "bean", "cabin"],
        interweave_profile_identity::FORMAT,
        Start::Recovery {
            reason: RecoveryReason::Key,
            expected: None,
            new_keys: false,
        },
    );
    let page = interweave_human_ui_slint::identity_page(&k1);
    let title = page.title.to_string();
    view.show_identity(Some(page));
    view.raise_identity_heading();
    let _ = labelled(&view, &title).len();
    draw(&mut view, &model);
    assert!(
        focus(&view) != "migrated-details",
        "held under K1: {}",
        focus(&view)
    );
    key(&view, Key::Tab);
    assert!(
        focus(&view).starts_with("identity-") || focus(&view) == "k1-heading",
        "control: focus moved on K1, {}",
        focus(&view)
    );
    view.show_identity(None);
    draw(&mut view, &model);
    assert_eq!(focus(&view), "migrated-details");
}

/// Section 5 and 6's row for a session notice raised under the dialog,
/// acceptance 9's view half: storage degraded rising leaves the dialog
/// open with focus where it was and takes the slot under it, the banner
/// gone from it; OK then closes the dialog, raises the intent -- the
/// delete is the facade's to refuse -- and puts focus on that notice's
/// action. Mutations: `render_migrated` hiding the dialog's lines when
/// the banner is not offered fails "the lines stay"; `migrated_closed`
/// ignoring the notice fails the last focus.
#[test]
fn a_session_notice_rising_under_the_dialog_takes_focus_after_ok() {
    let mut view = view(390.0);
    let (mut model, _) = model(ALL);
    draw(&mut view, &model);
    key(&view, Key::Return);
    assert_eq!(focus(&view), "migrated-ok", "control");

    model.client_event(ClientEvent::Session(SessionState::StorageDegraded));
    draw(&mut view, &model);
    assert!(view.window().get_migrated_open(), "the dialog stays open");
    assert_eq!(focus(&view), "migrated-ok", "focus where it was");
    assert!(!banner_shown(&view), "the slot is the notice's");
    assert_eq!(
        view.window().get_notice().as_str(),
        text(UiText::StorageDegraded),
        "storage degraded in the slot"
    );
    assert_eq!(handed(&view), lines_of(ALL), "the lines stay");

    key(&view, Key::Return);
    assert!(!view.window().get_migrated_open(), "OK closes it");
    assert_eq!(take(&mut view, &mut model), [Intent::AcknowledgeMigrated]);
    draw(&mut view, &model);
    assert_eq!(focus(&view), "notice", "focus on that notice");
    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    draw(&mut view, &model);
    assert!(!banner_shown(&view), "gone for the session");
}

/// Section 6's row for a session notice with no action raised under the
/// dialog: Reconnecting, which offers nothing to press, takes the slot,
/// and OK then puts focus on the Chats list heading, as OK alone does --
/// on a narrow window, where the slot is Chats', and on a wide one, where
/// it is the pane's. Mutation: `migrated_closed` deciding the notice's
/// stop without `get_has_notice_action()` asks a focus no control holds
/// and fails the focus on both widths.
#[test]
fn ok_under_a_session_notice_with_no_action_focuses_the_list_heading() {
    for width in [390.0, 1000.0] {
        let mut view = view(width);
        let (mut model, _) = model(ALL);
        draw(&mut view, &model);
        details(&view).invoke_accessible_default_action();
        settle();
        assert!(view.window().get_migrated_open(), "control: open");

        model.client_event(ClientEvent::Session(SessionState::Reconnecting {
            attempt: 1,
            next_at: 2,
        }));
        draw(&mut view, &model);
        assert!(view.window().get_migrated_open(), "the dialog stays open");
        assert!(view.window().get_has_notice(), "the notice takes the slot");
        assert!(
            !view.window().get_has_notice_action(),
            "control: a notice with no action"
        );

        the(&view, text(UiText::MigratedOk)).invoke_accessible_default_action();
        assert!(!view.window().get_migrated_open(), "OK closes it");
        assert_eq!(take(&mut view, &mut model), [Intent::AcknowledgeMigrated]);
        draw(&mut view, &model);
        assert_eq!(
            focus(&view),
            "conversations-heading",
            "{width} px: the list heading"
        );
    }
}

/// Section 6's last row: back from the background with the dialog open,
/// focus is on OK, wherever it was in the dialog. Mutation: the
/// `Input::Focus` arm without its dialog check fails it.
#[test]
fn back_from_the_background_the_dialog_has_focus_on_ok() {
    let mut view = view(390.0);
    let (mut model, _) = model(ALL);
    view.set_window_focused(true);
    let _ = take(&mut view, &mut model);
    draw(&mut view, &model);
    details(&view).invoke_accessible_default_action();
    settle();
    assert_eq!(focus(&view), "migrated-title", "control");
    view.set_window_focused(false);
    let _ = take(&mut view, &mut model);
    view.set_window_focused(true);
    let _ = take(&mut view, &mut model);
    assert!(view.window().get_migrated_open(), "still open");
    assert_eq!(focus(&view), "migrated-ok");
}

/// The discard's once-notice goes before the banner (`render_migrated`'s
/// comment says why both cannot be live in practice); closed, the banner
/// shows in its place. The P-up notice waits under the banner. Mutation:
/// `render_migrated` offered without `once.is_none()` fails the first;
/// the P-up notice's room without `!migrated_wanted` fails the last.
#[test]
fn the_migration_banner_waits_under_the_discards_notice() {
    let mut view = view(390.0);
    let (mut model, _) = model(ALL);
    // A P-up notice wanted too (unlock note section 4), the lowest.
    model.unlock_facts(
        Some(interweave_human_ui_model::UnlockFacts {
            in_force: interweave_human_ui_model::KeyUnlock::BackgroundCompatible,
            configured: Some(interweave_human_ui_model::KeyUnlock::UserPresence),
            pending: None,
            restart_needs_unlock: Some(false),
        }),
        1,
        false,
    );
    assert!(model.unlock_notice(), "control: the P-up notice is wanted");
    view.show_once(UiText::StoreDiscarded);
    draw(&mut view, &model);
    assert!(!banner_shown(&view), "the discard's first");
    the(&view, text(UiText::StoreDiscarded));
    the(&view, text(UiText::Close)).invoke_accessible_default_action();
    let _ = take(&mut view, &mut model);
    draw(&mut view, &model);
    assert!(banner_shown(&view), "then the banner");
    assert!(
        !view.window().get_unlock_notice_shown(),
        "no P-up notice beside it"
    );
}

fn held(tags: &[&str]) -> Vec<HeldIdentity> {
    tags.iter()
        .enumerate()
        .map(|(i, tag)| HeldIdentity {
            key: IdentityKey::new(endpoint_id(tag).as_str()),
            card_name: Some(format!("Name {tag}")),
            card_saved: true,
            alias: format!("alias-{tag}"),
            state: IdentityState::Ready,
            is_first: i == 0,
            is_default: i == 0,
            unread: 0,
            not_sent: false,
            key_problem: None,
        })
        .collect()
}

/// Acceptance 10: a second identity added and in front, the banner still
/// shows on Chats, and neither the banner nor the dialog names either
/// identity, by name, alias or endpoint.
#[test]
fn a_second_identity_in_front_still_sees_a_banner_naming_none() {
    let mut view = view(390.0);
    let (mut model, _) = model(ALL);
    model
        .identities_mut()
        .held_changed(held(&["a", "b"]))
        .expect("held");
    model.identities_mut().start(None);
    draw(&mut view, &model);
    assert!(banner_shown(&view), "control: the first in front");
    // The switch puts focus on the switch control (identities F2); the
    // banner stays.
    let _ = model
        .identities_mut()
        .switch(&IdentityKey::new(endpoint_id("b").as_str()), false);
    assert_eq!(
        model.identities().front(),
        Some(&IdentityKey::new(endpoint_id("b").as_str())),
        "control: the second in front"
    );
    draw(&mut view, &model);
    assert!(banner_shown(&view), "the banner shows");
    let mut texts = vec![
        text(UiText::MigratedBanner).to_owned(),
        details(&view).accessible_description().unwrap().to_string(),
    ];
    details(&view).invoke_accessible_default_action();
    settle();
    assert!(view.window().get_migrated_open());
    texts.extend(handed(&view));
    texts.extend(
        [
            UiText::MigratedTitle,
            UiText::MigratedWhy,
            UiText::MigratedKeptWhat,
            UiText::MigratedOk,
        ]
        .map(|t| text(t).to_owned()),
    );
    for t in &texts {
        assert!(labelled(&view, t).len() <= 1, "drawn once: {t}");
        for tag in ["a", "b"] {
            for name in [
                format!("Name {tag}"),
                format!("alias-{tag}"),
                endpoint_id(tag).as_str().to_owned(),
            ] {
                assert!(!t.contains(&name), "{t:?} names {name:?}");
            }
        }
    }
}

/// Acceptance 11: at twice the text size on a 360 px window, the
/// banner's text and Details are whole on screen, and the dialog, every
/// count shown, keeps OK inside the window: its text scrolls. Mutation:
/// the dialog's height without its `min(root.height - 32px, ..)` puts OK
/// past the window and fails "OK reachable".
#[test]
fn at_twice_the_text_the_banner_is_whole_and_ok_reachable() {
    let (width, height) = (360.0, 640.0);
    let mut view = view(width);
    i_slint_core::window::WindowInner::from_pub(view.window().window())
        .context()
        .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(28.0)));
    resize(&view, width, height);
    let (model, _) = model(ALL);
    draw(&mut view, &model);
    let inside = |e: &ElementHandle, what: &str| {
        let edges = common::Edges::of(e);
        assert!(
            edges.left >= 0.0 && edges.right <= width && edges.top >= 0.0 && edges.bottom <= height,
            "{what} inside the window: {}..{} x {}..{}",
            edges.left,
            edges.right,
            edges.top,
            edges.bottom
        );
    };
    let banner = the(&view, text(UiText::MigratedBanner));
    inside(&banner, "the banner's text");
    inside(&details(&view), "Details");
    key(&view, Key::Return);
    assert!(view.window().get_migrated_open());
    let ok = the(&view, text(UiText::MigratedOk));
    inside(&ok, "OK reachable");
    assert!(ok.size().height >= 48.0, "a 48 px target");
}
