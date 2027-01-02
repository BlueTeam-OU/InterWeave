// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The identity switch, the switcher, the switch's snackbar and the line
//! above Send (plan §30 step 1; contact-cards design §5.7.1 to §5.7.3 as
//! the identities note §4, §5, §5.2, §11 and §12 amend them), through
//! Slint's testing backend.
//!
//! These hand the model its identities directly and apply the view's
//! identity intents as a root would, app-core's model side apart. What is proved is the view's half: what the window draws,
//! names, focuses and returns for a press. NOT proved here: the rendered
//! look (a snapshot under the display wrapper is the check), a screen
//! reader's reading, and a phone's Back key reaching `handle-back`.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, ElementQuery};
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{Origin, Received};
use interweave_human_core::RowId;
use interweave_human_ui_model::{
    ConversationKey, FrontOutcome, HeldIdentity, IDENTITY_CAP, IdentityIntent, IdentityKey,
    IdentityState, Intent, KeyProblem, NotificationOpened, ProfileEndpoint, ProfileFacts,
    RuntimeHost, SWITCHING_HOLD_MS, Said, UiModel, UiText, cluster, isolated, placeholder_en,
};
use interweave_human_ui_slint::{CardsPage, View, ViewEvent};
use slint::Model as _;

mod common;
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::TransportIdentity;
use slint::ComponentHandle as _;
use slint::platform::{Key, WindowEvent};

fn key(tag: &str) -> IdentityKey {
    IdentityKey::new(endpoint_id(tag).as_str())
}

fn held(tags: &[&str]) -> Vec<HeldIdentity> {
    tags.iter()
        .enumerate()
        .map(|(i, tag)| HeldIdentity {
            key: key(tag),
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

fn hold(model: &mut UiModel, identities: Vec<HeldIdentity>) {
    model
        .identities_mut()
        .held_changed(identities)
        .expect("a held list");
}

/// A model holding `tags`, the first in front, with one conversation.
fn model_with(tags: &[&str]) -> (UiModel, ConversationKey) {
    let mut model = UiModel::new();
    hold(&mut model, held(tags));
    model.identities_mut().start(None);
    let peer: TransportIdentity = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer id");
    let human = endpoint_id("human");
    model.received(Received {
        row: RowId::from_stored(1),
        origin: Origin::Direct {
            peer: peer.clone(),
            endpoint: human.clone(),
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
    model.read(RowId::from_stored(1));
    let conversation = ConversationKey::Direct {
        peer,
        endpoint: Some(human),
    };
    (model, conversation)
}

thread_local! {
    static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A window `width` wide; the testing platform set once per thread, as a
/// test that makes two windows needs.
fn view(width: f32) -> View {
    if !PLATFORM.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, 800.0));
    common::phone_or_desktop_text(view.window().window(), width < 600.0);
    view.window().show().expect("shown");
    view
}

/// Every press since the last turn applied as a root would, then a render,
/// then the timers a focus request or a first focus waits on. Returns the
/// identity intents taken.
fn turn(view: &mut View, model: &mut UiModel) -> Vec<IdentityIntent> {
    let mut taken = Vec::new();
    for _ in 0..8 {
        let events = view.take_events(model);
        let intents = view.take_identity_intents();
        if events.is_empty() && intents.is_empty() {
            break;
        }
        for event in events {
            match event {
                ViewEvent::SnackbarClosed(id) => model.snackbar_closed(id),
                ViewEvent::DraftChanged { key, draft } => model.draft_changed(key, draft),
                ViewEvent::Intent(Intent::MarkRead(row)) => model.read(row),
                _ => {}
            }
        }
        for intent in intents {
            model.identities_mut().act(intent.clone(), false);
            taken.push(intent);
        }
    }
    view.render(model);
    for _ in 0..3 {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(2));
        slint::platform::update_timers_and_animations();
    }
    taken
}

fn press(view: &View, key: Key) {
    let text: slint::SharedString = key.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

fn focus_id(view: &View) -> String {
    view.window().get_focus_id().to_string()
}

fn labelled(view: &View, label: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(view.window(), label).collect()
}

fn one(view: &View, label: &str) -> ElementHandle {
    let found = labelled(view, label);
    assert_eq!(found.len(), 1, "one element labelled {label:?}");
    found.into_iter().next().unwrap()
}

/// Every accessible label in the window.
fn labels(view: &View) -> Vec<String> {
    ElementQuery::from_root(view.window())
        .find_all()
        .iter()
        .filter_map(ElementHandle::accessible_label)
        .map(|l| l.to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn name(tag: &str) -> String {
    isolated(&format!("Name {tag}"))
}

fn switch_label(tag: &str) -> String {
    format!("Identity: {}. Switch identity", name(tag))
}

/// Tab until focus is on `id`, at most `tries` times; the stops passed.
fn tab_to(view: &View, id: &str, tries: usize) -> Vec<String> {
    let mut passed = Vec::new();
    for _ in 0..tries {
        press(view, Key::Tab);
        let on = focus_id(view);
        passed.push(on.clone());
        if on == id {
            return passed;
        }
    }
    panic!("Tab never reached {id}; passed {passed:?}");
}

#[test]
fn with_one_identity_nothing_of_the_switch_is_shown() {
    for tags in [&["a"][..], &[][..]] {
        let (mut model, conversation) = model_with(tags);
        let mut view = view(1000.0);
        view.select(conversation);
        turn(&mut view, &mut model);
        let all = labels(&view);
        assert!(!all.is_empty(), "the tree is read");
        assert!(
            all.iter().any(|l| l == "Send"),
            "the control: Send is drawn, named as with one identity"
        );
        for label in &all {
            assert!(
                !label.contains("Switch identity")
                    && !label.starts_with("As ")
                    && !label.starts_with("Send as"),
                "{tags:?}: {label:?} names an identity"
            );
        }
        assert!(!view.window().get_id_switch().shown);
        assert!(!view.window().get_id_composer().shown);
        // Nothing opens the switcher: the root asked for it, the model
        // answers no.
        model
            .identities_mut()
            .act(IdentityIntent::OpenSwitcher, false);
        turn(&mut view, &mut model);
        assert!(!view.window().get_id_switcher().open);
        assert!(labelled(&view, "Switch identity").is_empty());
        // And Back has nothing of it to close.
        assert!(view.take_identity_intents().is_empty());
    }
    // The control: two held draw the switch and the line.
    let (mut model, conversation) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    assert_eq!(labelled(&view, &switch_label("a")).len(), 1);
    assert_eq!(labelled(&view, &format!("As {}", name("a"))).len(), 1);
}

#[test]
fn the_switch_names_the_identity_in_front_and_the_badges_words() {
    let mut identities = held(&["a", "b"]);
    identities[1].unread = 3;
    let (mut model, _) = model_with(&["a", "b"]);
    hold(&mut model, identities.clone());
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    let switch = one(
        &view,
        &format!(
            "{}. 3 unread messages in your other identity",
            switch_label("a")
        ),
    );
    assert!(switch.size().height >= 48.0, "at least 48 px high");
    assert_eq!(view.window().get_id_switch().count, "3");
    // Nothing unread there, a message not sent: a dot, no count, and the
    // not-sent sentence.
    identities[1].unread = 0;
    identities[1].not_sent = true;
    hold(&mut model, identities.clone());
    turn(&mut view, &mut model);
    one(
        &view,
        &format!(
            "{}. A message in your other identity was not sent.",
            switch_label("a")
        ),
    );
    let drawn = view.window().get_id_switch();
    assert!(drawn.badge && drawn.count.is_empty());
    // Nothing there: no badge.
    identities[1].not_sent = false;
    hold(&mut model, identities);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a"));
    assert!(!view.window().get_id_switch().badge);
}

/// identities.slint cannot call app.slint's `Drawn.spoken`, so the view
/// speaks its accessible texts itself: a character drawn as U+FFFD is
/// read in words, never silent (long-message note section 6).
#[test]
fn a_replaced_character_in_a_name_is_read_in_words() {
    let mut identities = held(&["a", "b"]);
    identities[0].card_name = Some("A\u{FFFD}".to_owned());
    let (mut model, conversation) = model_with(&["a", "b"]);
    hold(&mut model, identities);
    let mut view = view(1000.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    let words = ", character not shown,";
    let said = |raw: &str| cluster::spoken(raw, words).into_owned();
    let switch = said(&format!(
        "Identity: {}. Switch identity",
        isolated("A\u{FFFD}")
    ));
    assert!(switch.contains(words), "the premise: {switch:?}");
    one(&view, &switch).invoke_accessible_default_action();
    one(&view, &said(&format!("As {}", isolated("A\u{FFFD}"))));
    turn(&mut view, &mut model);
    one(&view, &said("A\u{FFFD}"));
}

/// identities.rs speaks through the crate's one rule, app.slint's
/// `Drawn.spoken`'s too: a no-break space a person typed in a card name,
/// "A\u{a0}B", is read as a plain space -- the switcher is labelled
/// "Identity: A B. Switch identity", the name isolated -- never with the
/// no-break space it is drawn with. Mutation: identities.rs speaking
/// through `cluster::spoken` alone.
#[test]
fn a_no_break_space_in_a_name_is_read_plain() {
    let mut identities = held(&["a", "b"]);
    identities[0].card_name = Some("A\u{a0}B".to_owned());
    let (mut model, conversation) = model_with(&["a", "b"]);
    hold(&mut model, identities);
    let mut view = view(1000.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    one(
        &view,
        &format!("Identity: {}. Switch identity", isolated("A B")),
    );
}

/// A press on the switcher's title after a Tab moves no focus
/// (design/2026-10-16-android-look.md section 7): the title is a stop for
/// the keyboard and the screen reader, not a text field. A pointer press
/// and release dispatched to the window, routing only. Mutation: the
/// title's `focus-on-click: false` taken off.
#[test]
fn a_press_on_the_switchers_title_moves_no_focus() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "identity-switcher-title", "control");
    press(&view, Key::Tab);
    turn(&mut view, &mut model);
    let at = focus_id(&view);
    assert_ne!(at, "identity-switcher-title", "control: Tab moved off it");
    let title = labelled(&view, "Switch identity")
        .into_iter()
        .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Text))
        .expect("the title");
    common::tap(view.window().window(), &title);
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), at, "the press left focus where it was");
    assert!(view.window().get_id_switcher().open, "and closed nothing");
}

#[test]
fn activating_the_switch_opens_the_switcher_and_escape_closes_it_with_nothing_changed() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::OpenSwitcher]);
    assert!(view.window().get_id_switcher().open);
    one(&view, "Switch identity");
    one(&view, "Name a");
    one(&view, "Name b");
    one(&view, "Your identities");
    assert_eq!(
        focus_id(&view),
        "identity-switcher-title",
        "its title takes focus as it opens (F1)"
    );
    assert_eq!(
        one(&view, "Name a").accessible_checked(),
        Some(true),
        "the identity in front is the chosen row"
    );
    assert_eq!(one(&view, "Name b").accessible_checked(), Some(false));

    press(&view, Key::Escape);
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::CloseSwitcher]);
    assert!(!view.window().get_id_switcher().open);
    assert!(labelled(&view, "Name b").is_empty(), "the switcher is gone");
    assert_eq!(
        model.identities().front(),
        Some(&key("a")),
        "nothing changed"
    );
    assert_eq!(model.identities().previous(), None);
    assert!(
        !view.window().get_id_snack_shown(),
        "no switch, no snackbar"
    );
    one(&view, &switch_label("a"));
    assert_eq!(
        focus_id(&view),
        "identity-switch",
        "back to the switch (F2)"
    );
}

#[test]
fn choosing_the_other_row_switches_names_it_and_offers_switch_back() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);

    one(&view, "Name b").invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::Choose(key("b"))]
    );
    assert!(
        !view.window().get_id_switcher().open,
        "closed by the choice"
    );
    assert_eq!(model.identities().front(), Some(&key("b")));
    one(&view, &switch_label("b"));
    let said = format!("You are now using {}", name("b"));
    assert_eq!(view.window().get_id_snack_text(), said.as_str());
    assert!(view.window().get_id_snack_shown());
    // The snackbar's text, and the live region that announced it.
    assert!(!labelled(&view, &said).is_empty());
    one(&view, "Switch back");
    assert_eq!(
        focus_id(&view),
        "identity-switch",
        "focus on the switch, which names the new identity (F3)"
    );
    let announced = [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ];
    assert!(announced.contains(&said), "announced: {announced:?}");

    one(&view, "Switch back").invoke_accessible_default_action();
    let taken = turn(&mut view, &mut model);
    assert!(
        matches!(taken.as_slice(), [IdentityIntent::SwitchBack(_)]),
        "{taken:?}"
    );
    assert_eq!(model.identities().front(), Some(&key("a")));
    one(&view, &switch_label("a"));
    assert_eq!(
        view.window().get_id_snack_text(),
        format!("You are now using {}", name("a")).as_str()
    );
    assert_eq!(focus_id(&view), "identity-switch");
}

#[test]
fn choosing_the_chosen_row_closes_the_switcher_with_nothing_changed() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(390.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    one(&view, "Name a").invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::Choose(key("a"))]
    );
    assert!(!view.window().get_id_switcher().open);
    assert_eq!(model.identities().previous(), None);
    assert!(!view.window().get_id_snack_shown());
    assert_eq!(focus_id(&view), "identity-switch");
}

#[test]
fn a_narrow_switcher_is_a_bottom_sheet_and_a_wide_one_hangs_under_the_bar() {
    for (width, sheet) in [(390.0_f32, true), (1000.0, false)] {
        let (mut model, _) = model_with(&["a", "b"]);
        let mut view = view(width);
        turn(&mut view, &mut model);
        one(&view, &switch_label("a")).invoke_accessible_default_action();
        turn(&mut view, &mut model);
        let last = one(&view, "Your identities");
        let title = one(&view, "Switch identity");
        let bottom = last.absolute_position().y + last.size().height;
        assert!(bottom <= 800.0, "{width}: Your identities in the window");
        assert!(
            title.absolute_position().y >= 56.0,
            "{width}: under the bar"
        );
        let row = one(&view, "Name b");
        assert!(row.size().height >= 56.0, "{width}: a 56 px row");
        if sheet {
            assert!(bottom > 700.0, "{width}: at the window's bottom ({bottom})");
            assert!(row.size().width > 300.0, "{width}: the window's width");
        } else {
            assert!(bottom < 600.0, "{width}: hangs under the bar ({bottom})");
            assert!(row.size().width <= 360.0, "{width}: a dialog's width");
        }
    }
}

/// The switch on Chats' bar is its own height however many identities
/// are held: the hidden measure of their names, one line each, once made
/// it 1,196 px tall with 64 and the bar taller than the window, the wide
/// switcher hanging from its foot. Mutation (as run): the measure's
/// `height: 0px` removed fails it at both widths.
#[test]
fn the_switch_keeps_its_height_with_every_identity_held() {
    let tags: Vec<String> = (0..IDENTITY_CAP).map(|i| format!("{i:02}")).collect();
    let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
    for width in [390.0_f32, 1000.0] {
        let (mut model, _) = model_with(&tags);
        let mut view = view(width);
        turn(&mut view, &mut model);
        let switch = one(&view, &switch_label("00"));
        assert_eq!(switch.size().height, 48.0, "{width}: the switch's height");
    }
}

/// The switcher holding as many identities as a node may, as a sheet
/// and as a dialog: a stop Tab or Shift+Tab scrolls to keeps its ring's
/// reach of room at the sheet's top and bottom (look section 7, j338).
/// Mutation (as run): the stops' `sheet-flick.ring-room` calls removed
/// fail it at the first row Tab brings in from below, which the
/// toolkit's reveal leaves flush with the sheet's edge.
#[test]
fn the_switchers_sheet_keeps_a_rings_room_where_tab_scrolls_it() {
    let tags: Vec<String> = (0..IDENTITY_CAP).map(|i| format!("{i:02}")).collect();
    let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
    for width in [390.0_f32, 1000.0] {
        let (mut model, _) = model_with(&tags);
        let mut view = view(width);
        turn(&mut view, &mut model);
        one(&view, &switch_label("00")).invoke_accessible_default_action();
        turn(&mut view, &mut model);
        // The last row starts below the window: drawn there, or not at all.
        let last = labelled(&view, "Name 63");
        assert!(
            !labelled(&view, "Name 01").is_empty()
                && last.iter().all(|e| e.absolute_position().y > 800.0),
            "control: {width}: the switcher scrolls"
        );
        common::assert_rings_whole(view.window(), &format!("the switcher at {width}"));
        common::assert_rings_whole_backward(view.window(), &format!("the switcher at {width}"));
    }
}

#[test]
fn the_as_line_and_send_as_follow_the_identity_in_front() {
    let (mut model, conversation) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    one(&view, &format!("As {}", name("a")));
    one(&view, &format!("Send as {}", name("a")));
    // A switch, as the switcher makes it.
    model
        .identities_mut()
        .act(IdentityIntent::OpenSwitcher, false);
    model
        .identities_mut()
        .act(IdentityIntent::Choose(key("b")), false);
    turn(&mut view, &mut model);
    one(&view, &format!("As {}", name("b")));
    one(&view, &format!("Send as {}", name("b")));
    assert!(labelled(&view, &format!("As {}", name("a"))).is_empty());
    // The line is text, never a control (cards §5.7.2).
    let line = one(&view, &format!("As {}", name("b")));
    assert_eq!(
        line.accessible_role(),
        Some(i_slint_backend_testing::AccessibleRole::Text)
    );
    // Above Send: it ends at or above the control's top.
    let send = one(&view, &format!("Send as {}", name("b")));
    assert!(
        line.absolute_position().y + line.size().height <= send.absolute_position().y,
        "the line stands above Send"
    );
}

#[test]
fn a_starting_identity_disables_send_with_its_reason() {
    let (mut model, conversation) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    view.window().set_draft("hi".into());
    let send = one(&view, &format!("Send as {}", name("a")));
    assert_eq!(
        send.accessible_enabled(),
        Some(true),
        "the control: it sends"
    );
    // Focus on Send as its identity stops being able to: to the field
    // (identities §5.2, F21).
    tab_to(&view, "send", 80);
    let mut identities = held(&["a", "b"]);
    identities[0].state = IdentityState::Starting {
        after_try_again: false,
    };
    hold(&mut model, identities);
    turn(&mut view, &mut model);
    let reason = format!("{} is connecting and cannot send yet.", name("a"));
    one(&view, &reason);
    assert!(labelled(&view, &format!("As {}", name("a"))).is_empty());
    // Text in the field, so only the identity's state holds Send back.
    view.window().set_draft("hi".into());
    // The name does not change with the state; the reason rides on the
    // control as its description.
    let send = one(&view, &format!("Send as {}", name("a")));
    assert_eq!(send.accessible_enabled(), Some(false), "Send disabled");
    assert_eq!(
        send.accessible_description().as_deref(),
        Some(reason.as_str()),
        "the reason is Send's description"
    );
    assert_eq!(focus_id(&view), "composer", "F21");
}

#[test]
fn could_not_start_offers_try_again_on_the_line_and_the_row() {
    let (mut model, conversation) = model_with(&["a", "b"]);
    let mut identities = held(&["a", "b"]);
    identities[0].state = IdentityState::NotHidden;
    hold(&mut model, identities);
    let mut view = view(1000.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    let try_again = labelled(&view, "Try again");
    assert_eq!(try_again.len(), 1, "the line's");
    try_again[0].invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::TryAgain(key("a"))]
    );
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    let try_again = labelled(&view, "Try again");
    assert_eq!(try_again.len(), 2, "the line's and the row's");
}

#[test]
fn tab_reaches_the_switch_and_every_stop_of_the_switcher() {
    let mut identities = held(&["a", "b", "c"]);
    identities[2].state = IdentityState::NotHidden;
    let (mut model, _) = model_with(&["a", "b", "c"]);
    hold(&mut model, identities);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    // Chats' bar: the title, the switch, the app's options.
    let passed = tab_to(&view, "identity-switch", 20);
    assert_eq!(
        passed.iter().rev().nth(1).map(String::as_str),
        Some("conversations-heading"),
        "after the title: {passed:?}"
    );
    press(&view, Key::Tab);
    assert_eq!(focus_id(&view), "app-options", "then the app's options");
    press(&view, Key::Backtab);
    assert_eq!(focus_id(&view), "identity-switch");
    // Enter opens it; Tab goes round its stops and never leaves it.
    press(&view, Key::Return);
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::OpenSwitcher]);
    assert_eq!(focus_id(&view), "identity-switcher-title");
    let mut stops = Vec::new();
    for _ in 0..6 {
        press(&view, Key::Tab);
        stops.push(focus_id(&view));
    }
    assert_eq!(
        stops,
        [
            "identity-row:0",
            "identity-row:1",
            "identity-row:2",
            "identity-try-again:2",
            "identity-your-identities",
            "identity-switcher-title",
        ]
    );
    press(&view, Key::Backtab);
    assert_eq!(
        focus_id(&view),
        "identity-your-identities",
        "round, backwards"
    );
    // Arrows move between the rows and stop at the ends.
    tab_to(&view, "identity-row:0", 4);
    press(&view, Key::DownArrow);
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "identity-row:1");
    press(&view, Key::DownArrow);
    turn(&mut view, &mut model);
    press(&view, Key::DownArrow);
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "identity-row:2", "the last row stays");
    press(&view, Key::UpArrow);
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "identity-row:1");
    // Enter on a row chooses it; Your identities by Enter.
    press(&view, Key::Return);
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::Choose(key("b"))]
    );
    press(&view, Key::Return);
    turn(&mut view, &mut model);
    tab_to(&view, "identity-your-identities", 8);
    press(&view, Key::Return);
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::OpenIdentities]
    );
    assert!(!view.window().get_id_switcher().open);
}

/// A notification of no one identity opens the switcher over a narrow
/// conversation and asks the root's Chats (`show_chats`): the switcher's
/// title keeps focus, nothing is sent to the Chats row behind its scrim
/// (#909 F1; look section 5, "Other ways of leaving keep their own
/// targets"). Mutation: `show_chats` placing Back to Chats' focus -- the
/// row takes focus from the title.
#[test]
fn show_chats_places_nothing_and_the_switcher_keeps_its_title() {
    let (mut model, conversation) = model_with(&["a", "b"]);
    let mut view = view(390.0);
    turn(&mut view, &mut model);
    view.select(conversation);
    turn(&mut view, &mut model);
    assert!(!view.window().get_list_shown(), "control: the pane shows");
    model
        .identities_mut()
        .act(IdentityIntent::OpenSwitcher, false);
    // The title has taken focus before the Chats is taken: on a phone the
    // wake, take and render after the switcher's draw outlast its 1 ms.
    turn(&mut view, &mut model);
    assert_eq!(focus_id(&view), "identity-switcher-title", "control");
    view.show_chats();
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    for _ in 0..12 {
        elapse(35);
    }
    assert!(view.window().get_list_shown(), "Chats under the switcher");
    assert_eq!(focus_id(&view), "identity-switcher-title");
}

#[test]
fn back_closes_the_switcher_with_nothing_changed() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(390.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    assert!(view.window().invoke_handle_back(), "Back is taken");
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::CloseSwitcher]);
    assert!(!view.window().get_id_switcher().open);
    assert_eq!(model.identities().front(), Some(&key("a")));
}

fn elapse(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    slint::platform::update_timers_and_animations();
}

/// A switch while the model's own snackbar is up: the switch's takes the
/// place, and the model's is closed (one at a time).
#[test]
fn a_switch_closes_the_models_snackbar_and_shows_its_own() {
    let (mut model, conversation) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    view.select(conversation.clone());
    turn(&mut view, &mut model);
    model.identifier_copied(conversation);
    turn(&mut view, &mut model);
    assert!(model.snackbar().is_some(), "the premise: the model's is up");
    assert!(view.window().get_snack_shown(), "the premise: drawn");
    assert!(!view.window().get_id_snack_shown());

    model
        .identities_mut()
        .act(IdentityIntent::OpenSwitcher, false);
    model
        .identities_mut()
        .act(IdentityIntent::Choose(key("b")), false);
    // The render that shows the switch's snackbar queues the model's
    // closing; the next take applies it.
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert!(view.window().get_id_snack_shown(), "the switch's is up");
    assert!(model.snackbar().is_none(), "the model's is closed");
    assert!(!view.window().get_snack_shown(), "and not drawn");
}

/// The model's snackbar opening while the switch's is up: the model's
/// takes the place and the switch's is closed, by its own intent.
#[test]
fn the_models_snackbar_closes_the_switchs() {
    let (mut model, conversation) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    view.select(conversation.clone());
    turn(&mut view, &mut model);
    model
        .identities_mut()
        .act(IdentityIntent::OpenSwitcher, false);
    model
        .identities_mut()
        .act(IdentityIntent::Choose(key("b")), false);
    turn(&mut view, &mut model);
    assert!(view.window().get_id_snack_shown(), "the premise");
    let id = u64::try_from(view.window().get_id_snack_id()).expect("an id");

    model.identifier_copied(conversation);
    // The render that draws the model's snackbar presses the switch's
    // close; the next take returns it.
    let mut taken = turn(&mut view, &mut model);
    taken.extend(turn(&mut view, &mut model));
    assert_eq!(taken, [IdentityIntent::SnackbarClosed(id)]);
    assert!(!view.window().get_id_snack_shown(), "the switch's is gone");
    assert!(model.snackbar().is_some(), "the model's stays");
    assert!(view.window().get_snack_shown());
}

#[test]
fn the_switchs_snackbar_closes_on_its_own_after_its_time() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    // Its time runs on the view's clock while focus is outside the span
    // to Switch back (`snack_wait`); here nothing holds focus.
    let clock = clocked(&mut view);
    turn(&mut view, &mut model);
    model
        .identities_mut()
        .act(IdentityIntent::OpenSwitcher, false);
    model
        .identities_mut()
        .act(IdentityIntent::Choose(key("b")), false);
    turn(&mut view, &mut model);
    assert!(view.window().get_id_snack_shown());
    let id = u64::try_from(view.window().get_id_snack_id()).expect("an id");
    view.window().set_focus_id(String::new().into());
    assert!(wait(&mut view, &mut model, &clock, 5).is_empty(), "not yet");
    assert!(view.window().get_id_snack_shown(), "up before its time");
    assert_eq!(
        wait(&mut view, &mut model, &clock, 2),
        [IdentityIntent::SnackbarClosed(id)]
    );
    assert!(!view.window().get_id_snack_shown(), "closed after it");
}

// --- The Chats bar, one row or two ---------------------------------------
//
// design/2026-11-04-identities.md section 12, "The Chats bar when the
// switch does not fit beside the title", and section 14's criterion 26.

type Edges = (f32, f32, f32, f32);

/// A control's box: its left, top, right and bottom edges.
fn edges(element: &ElementHandle) -> Edges {
    let (at, size) = (element.absolute_position(), element.size());
    (at.x, at.y, at.x + size.width, at.y + size.height)
}

/// The title, the network line, the switch and the app's options.
fn bar(view: &View) -> [Edges; 4] {
    let state = view.window().get_state_short().to_string();
    let options = view.window().get_app_options_label().to_string();
    let switch = view.window().get_id_switch().accessible.to_string();
    let title = view.window().get_conversations_heading().to_string();
    [
        edges(&one(view, &title)),
        edges(&one(view, &state)),
        edges(&one(view, &switch)),
        edges(&one(view, &options)),
    ]
}

/// Whether the switch and the app's options stand on a row of their own
/// under the title and its network line, rather than beside the title.
fn two_rows(view: &View) -> bool {
    let [title, line, switch, options] = bar(view);
    let under = |c: Edges| c.1 >= title.3.max(line.3) - 0.5;
    let beside = |c: Edges| c.1 < title.3 && c.3 > title.1;
    assert!(
        under(switch) == under(options) && beside(switch) == beside(options),
        "the switch and the app's options share a row: {switch:?} {options:?}"
    );
    assert!(
        under(switch) != beside(switch),
        "one or the other: {switch:?}"
    );
    under(switch)
}

/// The platform's default text size, 14 at 100 %.
fn text_size(view: &View, base: f32) {
    i_slint_core::window::WindowInner::from_pub(view.window().window())
        .context()
        .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(base)));
}

fn resize(view: &View, width: f32) {
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, 800.0));
    common::phone_or_desktop_text(view.window().window(), width < 600.0);
}

/// Two held, named `first` (in front) and `second`.
fn named(first: &str, second: &str) -> UiModel {
    let mut identities = held(&["a", "b"]);
    identities[0].card_name = Some(first.to_owned());
    identities[1].card_name = Some(second.to_owned());
    let (mut model, _) = model_with(&["a", "b"]);
    hold(&mut model, identities);
    model
}

/// Criterion 26: in the desktop's 280 px list pane the bar takes two
/// rows, the title whole on the first with the network line under it,
/// the switch at the start of the second and the app's options at its
/// end. Mutation: the row decision answering one row.
#[test]
fn the_chats_bar_takes_two_rows_in_the_desktops_list_pane() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    assert!(two_rows(&view), "two rows at 280 px");
    let [title, line, switch, options] = bar(&view);
    let whole = view.window().get_chats_title_whole();
    assert!(
        title.2 - title.0 >= whole,
        "the title whole on one line: {title:?}, {whole} wide"
    );
    assert!(
        title.0 >= 16.0 - 0.5 && title.2 <= 280.0 - 16.0 + 0.5,
        "{title:?}"
    );
    assert!(line.1 >= title.3 - 0.5, "the network line under the title");
    assert!(
        (switch.0 - 8.0).abs() < 0.5,
        "at the row's start: {switch:?}"
    );
    assert!(
        (options.2 - (280.0 - common::REACH)).abs() < 0.5,
        "at the row's end: {options:?}"
    );
    assert!(
        switch.2 <= options.0,
        "the name ellipsises short of the options"
    );
    assert!(switch.3 - switch.1 >= 48.0);
}

/// Criterion 26: the row count is the width's, the text size's and the
/// title's, never the name in front's. At every width from a phone's to
/// past the one-row threshold, and in the desktop's pane, switching
/// between a 40-grapheme name and a 3-grapheme one leaves the bar's
/// height and the title's place as they were. Mutation: the switch's
/// minimum taken from the name in front alone (identities.slint
/// `least-any` from `least-measure`).
#[test]
fn the_chats_bar_never_reflows_on_a_switch() {
    let long = "Wolfgang Amadeus Mozart of Salzburg town";
    assert_eq!(long.chars().count(), 40, "the premise: 40 graphemes");
    let mut model = named(long, "Ilo");
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    let mut layouts = std::collections::BTreeSet::new();
    let widths = (0..=110u16)
        .map(|n| 280.0 + 2.0 * f32::from(n))
        .chain([1000.0]);
    for width in widths {
        resize(&view, width);
        let mut seen = Vec::new();
        for front in ["a", "b", "a"] {
            model
                .identities_mut()
                .act(IdentityIntent::OpenSwitcher, false);
            model
                .identities_mut()
                .act(IdentityIntent::Choose(key(front)), false);
            turn(&mut view, &mut model);
            let name = if front == "a" { long } else { "Ilo" };
            one(
                &view,
                &format!("Identity: {}. Switch identity", isolated(name)),
            );
            let title = bar(&view)[0];
            seen.push((
                view.window().get_chats_bar_height(),
                title.0,
                title.1,
                two_rows(&view),
            ));
        }
        assert!(
            seen.iter().all(|s| *s == seen[0]),
            "at {width} px the bar moved on a switch: {seen:?}"
        );
        layouts.insert(seen[0].3);
    }
    assert_eq!(
        layouts.len(),
        2,
        "the premise: the widths cross the threshold"
    );
}

/// Criterion 26: at 200 % text the title is whole or wrapped, never
/// ellipsised: a single word wider than its row breaks inside the word
/// (identities section 12, as changed 2026-11-23), and its accessible
/// name is whole. The 280 px pane is where "Conversations" is wider than
/// its row, which the test asserts as its premise. Mutation: the title
/// not wrapping when its one word is too wide (it then elides on one
/// line).
#[test]
fn at_twice_the_text_the_title_is_whole_or_wrapped_never_cut() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    text_size(&view, 28.0);
    turn(&mut view, &mut model);
    // One line of the title's type at this size, from a title that fits.
    view.window().set_conversations_heading("Ab".into());
    slint::platform::update_timers_and_animations();
    let line = one(&view, "Ab").size().height;
    view.window()
        .set_conversations_heading("Conversations".into());
    slint::platform::update_timers_and_animations();
    let mut broke = false;
    for width in [1000.0, 360.0] {
        resize(&view, width);
        turn(&mut view, &mut model);
        assert!(two_rows(&view), "{width}: two rows at 200 %");
        let title = one(&view, "Conversations");
        let row = title.size().width;
        let (whole, word) = (
            view.window().get_chats_title_whole(),
            view.window().get_chats_title_word(),
        );
        if word > row {
            broke = true;
            assert!(
                title.size().height >= 2.0 * line - 1.0,
                "{width}: a word wider than its row ({word} in {row}) breaks onto \
                 two lines, not one elided line: {} against {line}",
                title.size().height
            );
        } else {
            assert!(
                whole <= row || title.size().height >= 2.0 * line - 1.0,
                "{width}: cut with every word fitting: {whole} {word} in {row}"
            );
        }
    }
    assert!(
        broke,
        "the premise: at some width the one word is wider than its row"
    );
    // A title of several words, each narrower than the row, the whole
    // wider: it wraps, and the bar grows to hold it.
    let height = view.window().get_chats_bar_height();
    let several = "Talks and threads with everyone";
    view.window().set_conversations_heading(several.into());
    slint::platform::update_timers_and_animations();
    let title = one(&view, several);
    let row = title.size().width;
    let (whole, word) = (
        view.window().get_chats_title_whole(),
        view.window().get_chats_title_word(),
    );
    assert!(
        whole > row && word <= row,
        "the premise: {whole} {word} in {row}"
    );
    assert!(
        title.size().height >= 2.0 * line - 1.0,
        "wrapped onto two lines or more: {} against {line}",
        title.size().height
    );
    assert!(
        view.window().get_chats_bar_height() > height,
        "the bar grew"
    );
    assert!(two_rows(&view));
}

/// The width the Chats bar's one row needs, measured as criterion 26
/// says: the whole title, the switch at its minimum (the widest held
/// identity's) and the app's options, with the bar's paddings and gaps
/// -- 16 px before the title, 8 px after it and after the switch, the
/// options' 48 px and their ring's reach from the window's edge.
fn one_row_width(view: &View) -> f32 {
    let window = view.window();
    16.0 + window.get_chats_title_whole()
        + 8.0
        + window.get_chats_switch_least()
        + 8.0
        + 48.0
        + common::REACH
}

/// Criterion 26: on a 360 dp phone at 100 % text the bar has the rows
/// its measured sum needs (`one_row_width`): one when it is at most
/// 360 px, two otherwise. Whether 360 px holds one row is the font's:
/// the sum is 340 px in `Noto Sans` and 361 px in `DejaVu Sans` (CI's),
/// two rows being the section's designed fallback. So the one-row form
/// is also read at the least width its sum gives, whatever the font:
/// one row there, as high as with one identity, in reading order, and
/// two rows 1 px narrower. Mutations (as run, in both fonts): the row
/// decision answering two rows always -- fails at 360 px in `Noto Sans`
/// and on "one row at 361 px" in `DejaVu Sans`; the switch's minimum
/// dropped from the decision's sum -- fails on "two rows 1 px narrower"
/// in `Noto Sans` and at 360 px in `DejaVu Sans`.
#[test]
fn on_a_phone_at_the_default_text_the_chats_bar_is_one_row() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(360.0);
    turn(&mut view, &mut model);
    let need = one_row_width(&view);
    assert_eq!(
        two_rows(&view),
        need > 360.0,
        "at 360 px the rows a {need} px sum needs"
    );
    let least = need.ceil();
    resize(&view, least);
    turn(&mut view, &mut model);
    assert!(
        (one_row_width(&view) - need).abs() < 0.5,
        "the premise: the sum is the width's at the phone's text"
    );
    assert!(!two_rows(&view), "one row at {least} px");
    assert!((view.window().get_chats_bar_height() - 64.0).abs() < 0.5);
    let [title, _, switch, options] = bar(&view);
    assert!(title.2 - title.0 >= view.window().get_chats_title_whole());
    assert!(
        title.2 <= switch.0 && switch.2 <= options.0,
        "in reading order"
    );
    resize(&view, least - 1.0);
    turn(&mut view, &mut model);
    assert!(
        two_rows(&view),
        "two rows 1 px narrower, at {}",
        least - 1.0
    );
}

/// Criterion 26 and section 11: Tab from the title reaches the switch,
/// then the app's options, in both layouts and in either direction, the
/// places mirrored right to left. The one row is read at the phone's
/// text at the least width its measured sum gives (`one_row_width`),
/// not at 360 px, which holds one row in `Noto Sans` and two in `DejaVu
/// Sans` (its sum 361 px). Mutation: the app's options declared before
/// the switch.
#[test]
fn tab_from_the_title_reaches_the_switch_then_the_options_in_both_layouts() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(360.0);
    turn(&mut view, &mut model);
    let phone = one_row_width(&view).ceil().max(360.0);
    for rtl in [false, true] {
        view.window().set_rtl(rtl);
        for (width, rows) in [(1000.0, true), (phone, false)] {
            resize(&view, width);
            turn(&mut view, &mut model);
            assert_eq!(two_rows(&view), rows, "rtl={rtl} {width}");
            tab_to(&view, "conversations-heading", 30);
            press(&view, Key::Tab);
            assert_eq!(focus_id(&view), "identity-switch", "rtl={rtl} {width}");
            press(&view, Key::Tab);
            assert_eq!(focus_id(&view), "app-options", "rtl={rtl} {width}");
            let [_, _, switch, options] = bar(&view);
            assert_eq!(
                options.0 < switch.0,
                rtl,
                "rtl={rtl} {width}: {switch:?} {options:?}"
            );
        }
    }
}

/// With one identity held there is no switch, and the bar is one row as
/// it was, the app's options straight after the title. Mutation: the
/// bar's row decision ignoring whether the switch is shown.
#[test]
fn with_one_identity_the_chats_bar_is_one_row_without_a_switch() {
    let (mut model, _) = model_with(&["a"]);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    assert!((view.window().get_chats_bar_height() - 64.0).abs() < 0.5);
    let options = view.window().get_app_options_label().to_string();
    let title = edges(&one(&view, "Conversations"));
    let button = edges(&one(&view, &options));
    assert!(button.1 < title.3 && button.3 > title.1, "beside the title");
    assert!(labels(&view).iter().all(|l| !l.contains("Switch identity")));
    tab_to(&view, "conversations-heading", 30);
    press(&view, Key::Tab);
    assert_eq!(focus_id(&view), "app-options", "no switch between");
}

/// Look acceptance 16, one identity held: at 200 % text on a 360 dp
/// phone and in the desktop's 280 px list pane, every letter of
/// "Conversations" shows, on one line or wrapped (inside the word when
/// the word is wider than its line), never ellipsised; the bar stays one
/// row, the app's options beside the title with their 48 dp target, the
/// row grown to hold the wrapped title, nothing overlapping. Both widths
/// are asserted to be ones where the word is wider than its line, so the
/// break is what is tested: at 32 px, a little over twice the text, since
/// at 28 px Slint 1.19's text measure (parley 0.12) fits the word in the
/// phone's line (280 of 283 px) and nothing breaks. Mutation: the title's
/// `wraps` back to `chats-bar.two-rows` (one elided line).
#[test]
fn with_one_identity_at_twice_the_text_the_title_wraps_never_cut() {
    let (mut model, _) = model_with(&["a"]);
    let mut view = view(1000.0);
    text_size(&view, 32.0);
    turn(&mut view, &mut model);
    // One line of the title's type at this size, from a title that fits.
    view.window().set_conversations_heading("Ab".into());
    slint::platform::update_timers_and_animations();
    let line = one(&view, "Ab").size().height;
    view.window()
        .set_conversations_heading("Conversations".into());
    slint::platform::update_timers_and_animations();
    let options = view.window().get_app_options_label().to_string();
    for rtl in [false, true] {
        view.window().set_rtl(rtl);
        for width in [1000.0, 360.0] {
            resize(&view, width);
            turn(&mut view, &mut model);
            let at = format!("rtl={rtl} {width}");
            assert!(
                labels(&view).iter().all(|l| !l.contains("Switch identity")),
                "{at}: the premise, no switch"
            );
            let heading = one(&view, "Conversations");
            let title = edges(&heading);
            let row = title.2 - title.0;
            let word = view.window().get_chats_title_word();
            assert!(
                word > row,
                "{at}: the premise, the word ({word}) wider than its line ({row})"
            );
            assert!(
                title.3 - title.1 >= 2.0 * line - 1.0,
                "{at}: broken onto two lines, not one elided line: {} against {line}",
                title.3 - title.1
            );
            let button = edges(&one(&view, &options));
            assert!(
                button.2 - button.0 >= 48.0 - 0.5 && button.3 - button.1 >= 48.0 - 0.5,
                "{at}: the ⋮'s 48 dp target: {button:?}"
            );
            assert!(
                button.1 < title.3 && button.3 > title.1,
                "{at}: one row, the options beside the title: {title:?} {button:?}"
            );
            assert!(
                if rtl {
                    button.2 <= title.0
                } else {
                    title.2 <= button.0
                },
                "{at}: the title and the options do not overlap: {title:?} {button:?}"
            );
            let bar = view.window().get_chats_bar_height();
            let state = view.window().get_state_short().to_string();
            let network = edges(&one(&view, &state));
            assert!(
                network.1 >= title.3 - 0.5 && network.3 <= bar + 0.5,
                "{at}: the network line under the title, inside the bar ({bar}): {network:?}"
            );
        }
    }
}

/// Look acceptance 16 at exactly 200 % text (28 px), one identity held:
/// "Conversations" on one line where its word fits the line, broken onto
/// two where it does not, never one elided line; the options beside it
/// with their 48 dp target, not overlapping. At 28 px Slint 1.19's text
/// measure fits the word in the 360 px phone's line (280 of 283 px), so
/// each width is held to what its line needs; the break itself, at both
/// widths, is `with_one_identity_at_twice_the_text_the_title_wraps_never_cut`'s
/// at 32 px. Mutation: the title's `wraps` back to `chats-bar.two-rows`
/// (one elided line where the word is wider than its line).
#[test]
fn with_one_identity_at_200_percent_text_the_title_shows_whole() {
    let (mut model, _) = model_with(&["a"]);
    let mut view = view(1000.0);
    text_size(&view, 28.0);
    turn(&mut view, &mut model);
    view.window().set_conversations_heading("Ab".into());
    slint::platform::update_timers_and_animations();
    let line = one(&view, "Ab").size().height;
    view.window()
        .set_conversations_heading("Conversations".into());
    slint::platform::update_timers_and_animations();
    let options = view.window().get_app_options_label().to_string();
    for rtl in [false, true] {
        view.window().set_rtl(rtl);
        for width in [1000.0, 360.0] {
            resize(&view, width);
            turn(&mut view, &mut model);
            let at = format!("rtl={rtl} {width}");
            let title = edges(&one(&view, "Conversations"));
            let row = title.2 - title.0;
            let word = view.window().get_chats_title_word();
            let tall = title.3 - title.1;
            if word > row {
                assert!(
                    tall >= 2.0 * line - 1.0,
                    "{at}: the word ({word}) wider than its line ({row}), broken onto two lines, not elided: {tall} against {line}"
                );
            } else {
                assert!(
                    tall < 2.0 * line - 1.0,
                    "{at}: the word ({word}) fits its line ({row}), on one line: {tall} against {line}"
                );
            }
            let button = edges(&one(&view, &options));
            assert!(
                button.2 - button.0 >= 48.0 - 0.5 && button.3 - button.1 >= 48.0 - 0.5,
                "{at}: the options' 48 dp target: {button:?}"
            );
            assert!(
                if rtl {
                    button.2 <= title.0
                } else {
                    title.2 <= button.0
                },
                "{at}: the title and the options do not overlap: {title:?} {button:?}"
            );
        }
    }
}

/// The switch's name ellipsises, never below the avatar and the name's
/// first three graphemes (identities.slint `IdentitySwitch`, cards
/// §5.7.1): a very wide name, in windows too narrow for it, draws a switch
/// no narrower than the one whose whole name is `Wid…` drawn with all the
/// room it wants, which is the avatar, the three graphemes and the
/// ellipsis. Mutation: `min-width` taken off the switch and off its name
/// (identities.slint `IdentitySwitch`).
#[test]
fn a_wide_name_never_ellipsises_the_switch_below_its_three_graphemes() {
    let wide = format!("Wid{}", "W".repeat(80));
    let width_of = |name: &str, window: f32| {
        let mut model = named(name, "Ilo");
        let mut view = view(window);
        turn(&mut view, &mut model);
        let label = format!("Identity: {}. Switch identity", isolated(name));
        one(&view, &label).size().width
    };
    let floor = width_of("Wid\u{2026}", 1000.0);
    assert!(
        floor > 48.0,
        "the premise: the floor is more than the avatar"
    );
    assert!(
        width_of(&wide, 1000.0) > floor + 100.0,
        "the premise: with room the wide name is much wider"
    );
    for window in [280.0, 200.0, 160.0, 120.0] {
        let drawn = width_of(&wide, window);
        assert!(
            drawn >= floor - 0.5,
            "at {window} px the switch is {drawn} wide, below {floor}"
        );
    }
}

fn en(text: UiText) -> &'static str {
    placeholder_en::text(text)
}

/// A model holding `tags` on a root that can add, Your identities opened
/// as the switcher's button opens it, drawn in a window `width` wide.
fn listed(tags: &[&str], width: f32) -> (View, UiModel) {
    let (mut model, _) = model_with(tags);
    model.identities_mut().set_adds(true);
    let mut view = view(width);
    turn(&mut view, &mut model);
    model
        .identities_mut()
        .act(IdentityIntent::OpenIdentities, false);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    (view, model)
}

/// Whether Your identities is the card page drawn.
fn list_drawn(view: &View) -> bool {
    view.window().get_cards_page() == CardsPage::Identities
}

/// Identities §11's reading order of Your identities: the back arrow,
/// the title, the shared-device statement, `IdentitiesUnlisted`, the rows
/// in order -- a row one stop, its Try again the next -- then Add an
/// identity; the title has focus as it opens (F4). At each stop the ring
/// is whole inside the page's scroll area (`common::ring_cut`).
/// Mutation: the unlisted line drawn before the statement.
#[test]
fn your_identities_tab_order_is_the_designs() {
    let mut identities = held(&["a", "b", "c"]);
    identities[1].state = IdentityState::NotHidden;
    let (mut view, mut model) = listed(&["a", "b", "c"], 1000.0);
    hold(&mut model, identities);
    turn(&mut view, &mut model);
    assert!(list_drawn(&view));
    assert_eq!(focus_id(&view), "cards-title", "F4: the title as it opens");
    press(&view, Key::Backtab);
    assert_eq!(focus_id(&view), "close-cards", "the back arrow before it");
    press(&view, Key::Tab);
    assert_eq!(focus_id(&view), "cards-title");
    let mut stops = Vec::new();
    for _ in 0..7 {
        press(&view, Key::Tab);
        slint::platform::update_timers_and_animations();
        let on = focus_id(&view);
        let cut = common::ring_cut(view.window()).expect("a ring at each stop");
        assert!(cut.is_empty(), "at {on:?}: {cut:#?}");
        stops.push(on);
    }
    assert_eq!(
        stops,
        [
            "identities-statement",
            "identities-unlisted",
            "identities-row:0",
            "identities-row:1",
            "identities-try-again:1",
            "identities-row:2",
            "identities-add",
        ]
    );
    // Enter on Add is Add; on a row, that row's page.
    press(&view, Key::Return);
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::Add]);
    tab_to(&view, "identities-row:2", 12);
    press(&view, Key::Return);
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::OpenRow(key("c"))]
    );
}

/// The accessible description of the one row named `tag`'s name.
fn row_description(view: &View, tag: &str) -> String {
    let found: Vec<_> = labelled(view, &format!("Name {tag}"))
        .into_iter()
        .filter(|e| e.accessible_description().is_some_and(|d| !d.is_empty()))
        .collect();
    assert_eq!(found.len(), 1, "one row named {tag}");
    found[0]
        .accessible_description()
        .map(|d| d.to_string())
        .unwrap_or_default()
}

/// Cards §5.1 and identities §6.1: a row's accessible name is its name
/// and its description reads the short `EndpointId` as `IdentityIdLabel`,
/// `IdentityDefault` on the default's row, `IdentityInFront` on the
/// identity in front's alone, and its state's line; one check mark is
/// drawn, the front's. Mutation: every row drawn in use.
#[test]
fn a_row_speaks_its_name_short_id_default_and_in_use() {
    let (mut view, mut model) = listed(&["a", "b", "c"], 1000.0);
    let mut identities = held(&["a", "b", "c"]);
    identities[2].state = IdentityState::NotHidden;
    hold(&mut model, identities);
    model.identities_mut().switch(&key("b"), false);
    turn(&mut view, &mut model);
    assert!(list_drawn(&view), "a switch leaves the list open");
    let id_line = |tag: &str| en(UiText::IdentityIdLabel).replace("{short}", &key(tag).short());
    let first = row_description(&view, "a");
    assert!(first.starts_with(&id_line("a")), "{first:?}");
    assert!(first.contains(en(UiText::IdentityDefault)), "{first:?}");
    assert!(!first.contains(en(UiText::IdentityInFront)), "{first:?}");
    let second = row_description(&view, "b");
    assert!(second.starts_with(&id_line("b")), "{second:?}");
    assert!(second.contains(en(UiText::IdentityInFront)), "{second:?}");
    assert!(!second.contains(en(UiText::IdentityDefault)), "{second:?}");
    let third = row_description(&view, "c");
    let state = model.identities().your_identities().expect("listed").rows[2]
        .state
        .as_ref()
        .map(Said::english)
        .expect("its state's line");
    assert!(third.contains(state.as_str()), "{third:?}");
    assert!(!third.contains(en(UiText::IdentityInFront)), "{third:?}");
    let rows = view.window().get_id_list().rows;
    let in_front: Vec<bool> = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .map(|r| r.in_front)
        .collect();
    assert_eq!(
        in_front,
        [false, true, false],
        "one check mark, the front's"
    );
    let drawn: Vec<String> = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .map(|r| r.second_line.to_string())
        .collect();
    assert_eq!(
        drawn,
        [key("a").short(), key("b").short(), key("c").short()]
    );
}

/// Identity-key §4.2 and §8 (acceptance 3): the row of the identity whose
/// key cannot be used draws `KeyStateRow` as its third line and reads it
/// straight after the short id ("{name}, {route label}, key cannot be
/// used"); the other row draws and reads none; the row still opens its
/// page. Mutation: the key line left out of the description, or drawn on
/// every row.
#[test]
fn a_row_whose_key_cannot_be_used_reads_key_state_row_after_its_short_id() {
    let (mut view, mut model) = listed(&["a", "b"], 1000.0);
    let mut identities = held(&["a", "b"]);
    identities[1].key_problem = Some(KeyProblem::Damaged);
    hold(&mut model, identities);
    turn(&mut view, &mut model);
    assert!(list_drawn(&view));
    let line = en(UiText::KeyStateRow);
    let rows = view.window().get_id_list().rows;
    let drawn: Vec<String> = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .map(|r| r.key_line.to_string())
        .collect();
    assert_eq!(drawn, [String::new(), line.to_owned()], "b's row alone");
    let id_line = |tag: &str| en(UiText::IdentityIdLabel).replace("{short}", &key(tag).short());
    let b = row_description(&view, "b");
    assert!(
        b.starts_with(&format!("{}. {line}", id_line("b"))),
        "read after the short id: {b:?}"
    );
    let a = row_description(&view, "a");
    assert!(!a.contains(line), "{a:?}");
    tab_to(&view, "identities-row:1", 12);
    press(&view, Key::Return);
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::OpenRow(key("b"))]
    );
}

/// The key line's warning icon is drawn on the row whose key cannot be used
/// alone, inside that row, at the line's start: left of the row's middle
/// left to right, right of it right to left, on a wide window and a narrow
/// one. Mutations: the icon removed from the line -- none drawn; the RTL
/// branch's icon placed before the text -- on the left right to left.
#[test]
fn the_key_lines_icon_is_drawn_at_its_start_in_both_directions() {
    let (mut view, mut model) = listed(&["a", "b"], 1000.0);
    let mut identities = held(&["a", "b"]);
    identities[1].key_problem = Some(KeyProblem::Exposed);
    hold(&mut model, identities);
    for rtl in [false, true] {
        view.window().set_rtl(rtl);
        for width in [1000.0, 390.0] {
            resize(&view, width);
            turn(&mut view, &mut model);
            let icons: Vec<_> =
                ElementHandle::find_by_element_type_name(view.window(), "IdWarningIcon").collect();
            assert_eq!(icons.len(), 1, "b's row alone, rtl={rtl} {width}");
            let row: Vec<_> = labelled(&view, "Name b")
                .into_iter()
                .filter(|e| e.accessible_description().is_some_and(|d| !d.is_empty()))
                .collect();
            let (row_at, row_size) = (row[0].absolute_position(), row[0].size());
            let (at, size) = (icons[0].absolute_position(), icons[0].size());
            assert!(
                at.x >= row_at.x && at.x + size.width <= row_at.x + row_size.width,
                "inside the row, rtl={rtl} {width}: {at:?} {row_at:?} {row_size:?}"
            );
            assert!(
                at.y >= row_at.y && at.y + size.height <= row_at.y + row_size.height,
                "inside the row, rtl={rtl} {width}: {at:?} {row_at:?} {row_size:?}"
            );
            let middle = row_at.x + row_size.width / 2.0;
            assert_eq!(
                at.x > middle,
                rtl,
                "at the line's start, rtl={rtl} {width}: {at:?} middle {middle}"
            );
        }
    }
}

/// Identities acceptance 9's first clause (`human-client-ui.md` §13): on
/// a profile at its 64 endpoints of which two are held identities and
/// the rest routes, Your identities draws `IdentityLimit`, and Add opens
/// nothing, focus going to the limit's line; with one endpoint fewer the
/// line is gone. The count is the endpoint list's, never the number
/// held. Mutation: `can_add` counting the identities held -- no line at
/// the bound.
#[test]
fn at_the_profiles_bound_add_shows_the_limit_whatever_the_number_held() {
    let (mut view, mut model) = listed(&["a", "b"], 1000.0);
    let routes: Vec<String> = (0..IDENTITY_CAP - 2).map(|n| format!("route{n}")).collect();
    let mut tags = vec!["a", "b"];
    tags.extend(routes.iter().map(String::as_str));
    let facts = |n: usize| ProfileFacts {
        endpoints: tags[..n]
            .iter()
            .map(|t| ProfileEndpoint {
                key: key(t),
                on: true,
            })
            .collect(),
        default: Some(key("a")),
    };
    let limit = en(UiText::IdentityLimit);

    model
        .identities_mut()
        .profile_told(facts(IDENTITY_CAP))
        .expect("64 endpoints");
    turn(&mut view, &mut model);
    assert_eq!(labelled(&view, limit).len(), 1, "the limit's line");
    one(&view, en(UiText::AddIdentity)).invoke_accessible_default_action();
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::Add]);
    turn(&mut view, &mut model);
    assert!(list_drawn(&view), "no form opened");
    assert_eq!(focus_id(&view), "identities-limit");

    model
        .identities_mut()
        .profile_told(facts(IDENTITY_CAP - 1))
        .expect("63 endpoints");
    turn(&mut view, &mut model);
    assert!(labelled(&view, limit).is_empty(), "below the bound");
    assert!(model.identities().can_add());
}

/// Plan §1.1, "Root can add": Add an identity is drawn only on a root
/// that said it can add, the page itself either way. Mutation: Add
/// drawn whatever the model says.
#[test]
fn a_view_whose_root_cannot_add_draws_no_add() {
    let (mut view, mut model) = listed(&["a", "b"], 1000.0);
    assert_eq!(labelled(&view, en(UiText::AddIdentity)).len(), 1);
    model.identities_mut().set_adds(false);
    turn(&mut view, &mut model);
    assert!(list_drawn(&view));
    assert_eq!(labelled(&view, en(UiText::IdentitiesUnlisted)).len(), 1);
    assert!(
        labelled(&view, en(UiText::AddIdentity)).is_empty(),
        "no Add"
    );
}

/// Cards §4 and §5.1: the app options' item reads Your card with one
/// identity held, and Your identities with two, where it opens the list
/// (switching nothing) in place of the card. Mutation: the item's text
/// left as Your card.
#[test]
fn the_menu_reads_your_identities_with_two_and_your_card_with_one() {
    let options = |view: &View| {
        one(view, &view.window().get_app_options_label()).invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
    };
    let (mut model, _) = model_with(&["a"]);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    options(&view);
    assert_eq!(labelled(&view, en(UiText::OwnCardTitle)).len(), 1);
    assert!(labelled(&view, en(UiText::IdentitiesTitle)).is_empty());

    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = self::view(1000.0);
    turn(&mut view, &mut model);
    options(&view);
    assert!(labelled(&view, en(UiText::OwnCardTitle)).is_empty());
    one(&view, en(UiText::IdentitiesTitle)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::OpenIdentities]
    );
    turn(&mut view, &mut model);
    assert!(list_drawn(&view), "the list, not the card");
    assert_eq!(
        model.identities().front(),
        Some(&key("a")),
        "nothing switched"
    );
}

/// Identities §6.1, U3: the switcher's Your identities opens the list,
/// where it opened nothing before, its title focused (F4); the list's
/// back arrow closes it, telling the model. Mutation: the view not
/// showing the page the model opened.
#[test]
fn the_switchers_button_opens_the_list() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    let button = view.window().get_id_switcher().identities.to_string();
    one(&view, &button).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::OpenIdentities]
    );
    turn(&mut view, &mut model);
    assert!(list_drawn(&view));
    assert!(!view.window().get_id_switcher().open);
    assert_eq!(focus_id(&view), "cards-title");
    assert_eq!(
        view.window().get_identities_title(),
        en(UiText::IdentitiesTitle)
    );

    assert!(view.window().invoke_handle_back(), "Back is taken");
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::CloseIdentities]
    );
    assert!(model.identities().your_identities().is_none());
    assert_eq!(view.window().get_cards_page(), CardsPage::None);
}

/// Another page taking the pane -- a conversation, Contacts -- leaves
/// Your identities, and the model is told once; it opens again only
/// when the model opens it again. Mutation: the close not asked.
#[test]
fn the_list_closes_when_another_page_takes_the_pane() {
    let (mut view, mut model) = listed(&["a", "b"], 1000.0);
    assert!(list_drawn(&view));
    one(&view, &view.window().get_app_options_label()).invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    one(&view, en(UiText::ContactsTitle)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::CloseIdentities]
    );
    assert!(model.identities().your_identities().is_none());
    assert_eq!(view.window().get_cards_page(), CardsPage::Contacts);
    model
        .identities_mut()
        .act(IdentityIntent::OpenIdentities, false);
    turn(&mut view, &mut model);
    assert!(list_drawn(&view), "opened again by the model");
}

/// Identities §12 and §3.1 of the plan: at 360 px and 200 % text the
/// shared-device statement and `IdentitiesUnlisted` wrap inside the
/// window, every line drawn: each note is as tall as its text, inside
/// the window's width, and the next begins under it. Mutation: the
/// note's text set `no-wrap`.
#[test]
fn the_statements_wrap_at_360_px_and_200_percent() {
    // What each note's height is in a wide window at 100 %, measured
    // before the text size changes, which every window of the thread
    // shares.
    let (wide, _) = listed(&["a", "b"], 1000.0);
    let unlisted = en(UiText::IdentitiesUnlisted);
    let wide_statement = wide.window().get_id_list().statement.to_string();
    let at_wide: Vec<f32> = [wide_statement.as_str(), unlisted]
        .iter()
        .map(|text| one(&wide, text).size().height)
        .collect();
    drop(wide);
    let (mut model, _) = model_with(&["a", "b"]);
    model.identities_mut().set_adds(true);
    let mut view = view(360.0);
    // Tall enough that the scroll area clips neither note: the testing
    // tree leaves out what a Flickable clips.
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(360.0, 3000.0));
    text_size(&view, 28.0);
    turn(&mut view, &mut model);
    model
        .identities_mut()
        .act(IdentityIntent::OpenIdentities, false);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert!(list_drawn(&view));
    let statement = view.window().get_id_list().statement.to_string();
    assert_eq!(statement, wide_statement);
    let mut tops = Vec::new();
    for (text, at_wide) in [statement.as_str(), unlisted].into_iter().zip(at_wide) {
        let note = one(&view, text);
        let box_ = edges(&note);
        assert!(
            box_.0 >= 0.0 && box_.2 <= 360.0,
            "{text:?} inside: {box_:?}"
        );
        let drawn = note
            .query_descendants()
            .match_type_name("Text")
            .find_first()
            .expect("its text");
        let text_box = edges(&drawn);
        assert!(
            text_box.3 <= box_.3 + 0.5,
            "{text:?}: its text {text_box:?} ends inside the note {box_:?}"
        );
        assert!(
            box_.3 - box_.1 >= 3.0 * at_wide,
            "{text:?} wraps over many more lines: {box_:?} against {at_wide} wide at 100 %"
        );
        tops.push(box_);
    }
    assert!(
        tops[1].1 >= tops[0].3,
        "the second begins under the first: {tops:?}"
    );
}

// --- Remove and Make default (identities §7, §11; cards §5.2) -----------

/// Time for a page focus request's retries to land (lib.rs: every 30 ms,
/// ten times at most).
fn settle_focus() {
    for _ in 0..12 {
        elapse(35);
    }
}

/// `tags` held on a root that changes identities and can add, `a` first,
/// default and in front, Your identities open and `tag`'s page over it,
/// in a window `width` wide and tall enough that the page's scroll clips
/// none of it (the testing tree leaves out what a Flickable clips).
fn paged(tags: &[&str], tag: &str, width: f32) -> (View, UiModel) {
    let (mut view, mut model) = listed(tags, width);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, 1600.0));
    common::phone_or_desktop_text(view.window().window(), width < 600.0);
    model.identities_mut().set_changes(true);
    model
        .identities_mut()
        .act(IdentityIntent::OpenRow(key(tag)), false);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);
    (view, model)
}

/// A turn after an act on the page of an identity behind the front,
/// which waits for that identity's own model (`View::take_page_events`):
/// here the one model stands for it.
fn page_turn(view: &mut View, model: &mut UiModel) -> Vec<IdentityIntent> {
    // The front's take holds the page's acts; the page's take does them.
    let mut taken = turn(view, model);
    let _ = view.take_page_events(model);
    taken.extend(turn(view, model));
    taken
}

/// The overflow button, by its name.
fn overflow_button(view: &View) -> ElementHandle {
    one(view, en(UiText::IdentityOptions))
}

/// The overflow's menu opened by its button, as a press opens it.
fn open_overflow(view: &View) {
    overflow_button(view).invoke_accessible_default_action();
    elapse(5);
    elapse(5);
    assert!(view.window().get_own_menu_open(), "the menu opened");
}

/// Remove chosen in `tag`'s page's overflow, as a press chooses it: the
/// dialog drawn, focus on Cancel.
fn open_remove(view: &mut View, model: &mut UiModel, tag: &str) {
    open_overflow(view);
    one(view, en(UiText::RemoveIdentity)).invoke_accessible_default_action();
    assert_eq!(turn(view, model), [IdentityIntent::Remove(key(tag))]);
    turn(view, model);
    settle_focus();
    assert!(view.window().get_id_remove().open, "the dialog drawn");
}

/// PR #910 r9: an identity's page names whose it is under its title, so
/// at 200 % text its app bar grows past the 72 px below the safe area
/// where the overflow's menu once hung, which put the menu over its
/// button. The bar is measured, and the menu hangs from the button's
/// bottom edge, in either direction and at either width (the contact's
/// page is cards.rs' `a_tall_cards_bar_keeps_its_menus_under_the_overflow`).
/// Mutation: the identity menu's `y` back at `safe-area-insets.top + 72px`
/// (as run: fails at its first pass, Make default's top at 80 px, over
/// the button's bottom at 85.5).
#[test]
fn a_tall_identity_bar_keeps_its_menu_under_the_overflow() {
    const NEAR: f32 = 0.5;
    for rtl in [false, true] {
        for width in [360.0_f32, 1000.0] {
            let how = format!("rtl={rtl} width={width}");
            let (mut view, mut model) = paged(&["a", "b"], "b", width);
            text_size(&view, 28.0);
            view.window().set_rtl(rtl);
            turn(&mut view, &mut model);
            settle_focus();
            let button = common::Edges::of(&overflow_button(&view));
            // The bar this case is about: grown past the old fixed place,
            // so a menu still hung there would start above the button's
            // bottom edge.
            assert!(
                button.bottom > 72.0 + 4.0,
                "{how}: the bar taller than the old 72 px place: button bottom {}",
                button.bottom
            );
            open_overflow(&view);
            let first = view
                .window()
                .get_own_overflow()
                .row_data(0)
                .expect("an item")
                .text
                .to_string();
            let item = common::Edges::of(&one(&view, &first));
            // The menu's top at the button's bottom edge, its first item
            // under the menu's 8 px of padding.
            assert!(
                (item.top - (button.bottom + 8.0)).abs() < NEAR,
                "{how}: the menu hangs from its button: {first:?} top {}, button bottom {}",
                item.top,
                button.bottom
            );
            assert!(
                item.left <= button.left && item.right >= button.right,
                "{how}: the menu under its button: {first:?} {}..{}, button {}..{}",
                item.left,
                item.right,
                button.left,
                button.right
            );
            i_slint_core::window::WindowInner::from_pub(view.window().window())
                .context()
                .set_platform_default_font_size(None);
        }
    }
}

/// Identities §11's reading order of an identity's page: as the card
/// editor's, then `IdentityAlias` and its Copy, then the overflow button
/// when it is drawn -- though the button stands in the app bar, Tab
/// reaches it after the Copy, and Shift+Tab from it goes back to the
/// Copy. Mutation: the button declared in the app bar, before the page.
#[test]
fn the_overflow_is_reached_by_tab_after_the_alias_and_its_copy() {
    let (view, _model) = paged(&["a", "b"], "b", 1000.0);
    assert_eq!(
        focus_id(&view),
        "cards-title",
        "the page opens on its title"
    );
    let passed = tab_to(&view, "own-options", 30);
    let n = passed.len();
    assert!(n >= 3, "{passed:?}");
    assert_eq!(
        passed[n - 3..],
        ["page-alias-line", "page-alias-copy", "own-options"],
        "{passed:?}"
    );
    let cut = common::ring_cut(view.window()).expect("a ring on the button");
    assert!(cut.is_empty(), "{cut:#?}");
    press(&view, Key::Backtab);
    assert_eq!(focus_id(&view), "page-alias-copy");
    // Drawn at the app bar's end, beside the title, not under the page.
    let button = edges(&overflow_button(&view));
    let title = edges(&one(&view, en(UiText::OwnCardTitle)));
    assert!(
        button.1 < title.3 && button.3 > title.1,
        "{button:?} {title:?}"
    );
    assert!(button.0 >= title.2, "after the title: {button:?} {title:?}");
}

/// Cards §5.2: the overflow is a list, one item a line, in its order --
/// Make default, then Remove this identity; an item the store disables
/// stays in the menu, read as not enabled, and choosing it asks nothing;
/// each enabled item asks its act of the identity whose page it is.
/// Mutations: the items drawn in one string; a disabled item choosing.
#[test]
fn the_overflow_lists_its_items_one_a_line_and_a_disabled_one_chooses_nothing() {
    let (mut view, mut model) = paged(&["a", "b", "c"], "c", 1000.0);
    open_overflow(&view);
    let make = one(&view, en(UiText::MakeDefault));
    let remove = one(&view, en(UiText::RemoveIdentity));
    assert!(
        edges(&make).3 <= edges(&remove).1,
        "Make default on the line above Remove"
    );
    assert_eq!(focus_id(&view), "own-make-default", "the first item");
    make.invoke_accessible_default_action();
    assert_eq!(
        view.take_identity_intents(),
        [IdentityIntent::MakeDefault(key("c"))]
    );
    assert!(!view.window().get_own_menu_open(), "the menu closed");

    model.identities_mut().set_store_degraded(true);
    turn(&mut view, &mut model);
    open_overflow(&view);
    let remove = one(&view, en(UiText::RemoveIdentity));
    assert_eq!(remove.accessible_enabled(), Some(false), "drawn disabled");
    remove.invoke_accessible_default_action();
    press(&view, Key::Tab);
    assert_eq!(focus_id(&view), "own-remove");
    press(&view, Key::Return);
    assert!(view.take_identity_intents().is_empty(), "nothing asked");
    assert!(view.window().get_own_menu_open(), "the menu stays");
}

/// Cards §5.2, "While a change runs": the overflow button shows a
/// progress indicator in place of its icon and is named
/// `IdentityChanging` -- with one identity, its form that names none --
/// and still opens its menu, every item disabled; at the change's end
/// it is `IdentityOptions` again. Mutation: the button's name left as
/// `IdentityOptions` while the change runs.
#[test]
fn while_a_change_runs_the_overflow_button_is_named_changing_and_shows_its_progress() {
    let (mut view, mut model) = paged(&["a", "b", "c"], "c", 1000.0);
    open_overflow(&view);
    one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    let changing = en(UiText::IdentityChanging).replace("{identity}", &name("c"));
    let button = one(&view, &changing);
    assert!(labelled(&view, en(UiText::IdentityOptions)).is_empty());
    let rings = ElementQuery::from_root(view.window())
        .match_type_name("ProgressRing")
        .find_all();
    assert_eq!(rings.len(), 1, "its progress, in place of its icon");
    let (ring, at) = (edges(&rings[0]), edges(&button));
    assert!(
        ring.0 >= at.0 && ring.2 <= at.2 && ring.1 >= at.1 && ring.3 <= at.3,
        "inside the button: {ring:?} {at:?}"
    );
    button.invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    assert!(view.window().get_own_menu_open(), "it still opens its menu");
    for item in [UiText::MakeDefault, UiText::RemoveIdentity] {
        assert_eq!(
            one(&view, en(item)).accessible_enabled(),
            Some(false),
            "{item:?}"
        );
    }
    press(&view, Key::Escape);
    let mut identities = held(&["a", "b", "c"]);
    identities[0].is_default = false;
    identities[2].is_default = true;
    hold(&mut model, identities);
    model
        .identities_mut()
        .default_ended(&key("c"), interweave_human_ui_model::DefaultEnding::Refused);
    turn(&mut view, &mut model);
    assert!(labelled(&view, &changing).is_empty(), "ended");
}

/// Cards §5.2 and identities F31: Make default done shows its snackbar
/// with Undo on the page and, the page's overflow left with no item, no
/// button is drawn and focus goes to the page's title; Undo asks the
/// Undo of that snackbar, and is drawn disabled while a change runs.
/// Mutations: focus left where the button was; the snackbar's action
/// asking Switch back.
#[test]
fn make_default_done_shows_its_undo_and_moves_focus_to_the_title() {
    let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
    open_overflow(&view);
    one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(focus_id(&view), "own-options", "focus stays on the button");
    let mut identities = held(&["a", "b"]);
    identities[0].is_default = false;
    identities[1].is_default = true;
    hold(&mut model, identities);
    model
        .identities_mut()
        .default_ended(&key("b"), interweave_human_ui_model::DefaultEnding::Done);
    turn(&mut view, &mut model);
    settle_focus();
    assert!(
        labelled(&view, en(UiText::IdentityOptions)).is_empty(),
        "F31: no button"
    );
    assert_eq!(focus_id(&view), "cards-title", "F31: the page's title");
    assert!(view.window().get_id_snack_shown());
    assert!(
        view.window().get_id_snack_on_cards(),
        "on the page in front"
    );
    let text = view.window().get_id_snack_text().to_string();
    assert!(text.contains(&name("b")), "{text:?}");
    assert_eq!(view.window().get_id_snack_action(), en(UiText::Undo));
    // The page says it is the default now.
    assert_eq!(labelled(&view, en(UiText::IdentityIsDefault)).len(), 1);
    let id = u64::try_from(view.window().get_id_snack_id()).expect("an id");
    let undo = labelled(&view, en(UiText::Undo));
    assert_eq!(undo.len(), 1, "one Undo drawn");
    undo[0].invoke_accessible_default_action();
    assert_eq!(
        view.take_identity_intents(),
        [IdentityIntent::UndoChange(id)]
    );
}

/// Identities §7 and F10: Remove in the overflow opens the dialog, focus
/// on Cancel; it reads the title, what goes one line each in the
/// design's order with the key's line, what others keep, then Cancel and
/// Remove, and Tab walks them in that order and goes round inside it,
/// every ring whole inside the dialog's scroll. Mutation: Tab from Remove
/// let out of the dialog.
#[test]
fn the_remove_dialog_opens_on_cancel_and_tab_walks_title_list_cancel_remove() {
    let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
    open_remove(&mut view, &mut model, "b");
    assert_eq!(focus_id(&view), "id-remove-cancel", "F10");
    let d = model.identities().remove_dialog().expect("the dialog");
    let lines: Vec<String> = d.loses.iter().map(Said::english).collect();
    assert_eq!(lines.len(), 8, "the heading and seven lines: {lines:?}");
    let key_line = en(UiText::IdentityRemoveKey).replace("{identity}", &name("b"));
    assert!(lines.contains(&key_line), "{lines:?}");
    // The channels it joined go too (channel join section 12), drawn in
    // the list as the model says it.
    let channels_line = en(UiText::IdentityRemoveLosesChannels).replace("{identity}", &name("b"));
    assert!(lines.contains(&channels_line), "{lines:?}");
    one(&view, &channels_line);
    assert_eq!(d.may_have_reached, None, "no count, no line");
    // Every line drawn, top to bottom in the model's order, as said.
    let tops: Vec<f32> = std::iter::once(d.title.english())
        .chain(lines.iter().cloned())
        .chain(std::iter::once(d.others_keep.english()))
        .map(|line| edges(&one(&view, &line)).1)
        .collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
    let mut stops = Vec::new();
    for _ in 0..12 {
        press(&view, Key::Tab);
        slint::platform::update_timers_and_animations();
        let on = focus_id(&view);
        let cut = common::ring_cut(view.window()).expect("a ring at each stop");
        assert!(cut.is_empty(), "at {on:?}: {cut:#?}");
        stops.push(on);
    }
    let mut want = vec!["id-remove-confirm".to_owned(), "id-remove-title".to_owned()];
    want.extend((0..8).map(|i| format!("id-remove-line:{i}")));
    want.extend(["id-remove-others".to_owned(), "id-remove-cancel".to_owned()]);
    assert_eq!(stops, want);
    press(&view, Key::Backtab);
    assert_eq!(focus_id(&view), "id-remove-others", "Shift+Tab back");
    press(&view, Key::Backtab);
    assert_eq!(focus_id(&view), "id-remove-line:7");
    // Remove is named by its label before it runs.
    one(&view, en(UiText::IdentityRemoveConfirm));
}

/// Cards §5.2 and F10: Enter on Cancel, Escape and Back each cancel --
/// the dialog closes, nothing changed, focus on the overflow button.
/// Mutation: Escape not cancelling.
#[test]
fn enter_on_cancel_escape_and_back_close_the_dialog_onto_the_overflow_button() {
    let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
    let ways: [&dyn Fn(&View); 3] = [
        &|v: &View| press(v, Key::Return),
        &|v: &View| press(v, Key::Escape),
        &|v: &View| assert!(v.window().invoke_handle_back(), "Back taken"),
    ];
    for (n, way) in ways.iter().enumerate() {
        open_remove(&mut view, &mut model, "b");
        assert_eq!(focus_id(&view), "id-remove-cancel", "run {n}: F10");
        way(&view);
        assert_eq!(
            turn(&mut view, &mut model),
            [IdentityIntent::RemoveCancel],
            "run {n}"
        );
        settle_focus();
        assert!(!view.window().get_id_remove().open, "run {n}: closed");
        assert_eq!(focus_id(&view), "own-options", "run {n}: on the button");
        assert!(
            model.identities().identity_page().is_some(),
            "run {n}: the page stays"
        );
    }
}

/// Identities §7, "While Remove runs", and F29: the dialog stays as it
/// was; Remove shows its progress and is named `IdentityRemoving`; Cancel
/// is disabled and Tab and Shift+Tab never reach it; Escape, Back and a
/// second press change nothing, and focus stays on Remove. Mutations:
/// Cancel left in the Tab order while Remove runs; Remove keeping its
/// label as its name.
#[test]
fn while_remove_runs_tab_does_not_reach_cancel_and_escape_leaves_the_dialog() {
    let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
    open_remove(&mut view, &mut model, "b");
    press(&view, Key::Tab);
    assert_eq!(focus_id(&view), "id-remove-confirm");
    press(&view, Key::Return);
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::RemoveConfirm]);
    let removing = en(UiText::IdentityRemoving).replace("{identity}", &name("b"));
    let remove = one(&view, &removing);
    assert!(remove.accessible_label().is_some());
    assert!(labelled(&view, en(UiText::IdentityRemoveConfirm)).is_empty());
    assert_eq!(
        one(&view, en(UiText::Cancel)).accessible_enabled(),
        Some(false)
    );
    assert!(
        ElementQuery::from_root(view.window())
            .match_type_name("ProgressRing")
            .find_first()
            .is_some(),
        "its progress"
    );
    assert_eq!(
        focus_id(&view),
        "id-remove-confirm",
        "focus stays on Remove"
    );
    for _ in 0..12 {
        press(&view, Key::Tab);
        assert_ne!(focus_id(&view), "id-remove-cancel", "Tab");
    }
    for _ in 0..12 {
        press(&view, Key::Backtab);
        assert_ne!(focus_id(&view), "id-remove-cancel", "Shift+Tab");
    }
    tab_to(&view, "id-remove-confirm", 12);
    press(&view, Key::Escape);
    assert!(view.window().invoke_handle_back(), "Back is taken");
    press(&view, Key::Return);
    let taken = turn(&mut view, &mut model);
    assert!(
        taken.iter().all(|i| *i == IdentityIntent::RemoveConfirm),
        "nothing but the second press, which the model drops: {taken:?}"
    );
    assert!(view.window().get_id_remove().open, "the dialog stays");
    assert!(view.window().get_id_remove().running);
    assert_eq!(focus_id(&view), "id-remove-confirm");
}

/// Identities §12 and F10: at 360 px and 200 % text the dialog's lines
/// wrap inside it, its lines scroll, and Cancel and Remove stay in the
/// window under them; Tab reaches each line, every ring whole inside the
/// scroll, and the count's line shows only with a count. Mutation: the
/// dialog as tall as all it holds, unbounded by the window.
#[test]
fn the_dialog_keeps_its_buttons_in_view_at_360_px_and_200_percent() {
    let (mut view, mut model) = paged(&["a", "b"], "b", 360.0);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(360.0, 800.0));
    text_size(&view, 28.0);
    turn(&mut view, &mut model);
    open_remove(&mut view, &mut model, "b");
    model.identities_mut().remove_count(&key("b"), 2);
    turn(&mut view, &mut model);
    let reached = model
        .identities()
        .remove_dialog()
        .and_then(|d| d.may_have_reached)
        .expect("the count's line")
        .english();
    assert_eq!(view.window().get_id_remove().may_have_reached, reached);
    for label in [en(UiText::Cancel), en(UiText::IdentityRemoveConfirm)] {
        let b = edges(&one(&view, label));
        assert!(
            b.0 >= 0.0 && b.2 <= 360.0 && b.1 >= 0.0 && b.3 <= 800.0,
            "{label:?} in the window: {b:?}"
        );
    }
    let cancel = edges(&one(&view, en(UiText::Cancel)));
    let title = model
        .identities()
        .remove_dialog()
        .expect("open")
        .title
        .english();
    // Walk every line: each comes into the scroll's view, wrapped inside
    // the dialog's width, its ring whole.
    let mut seen = Vec::new();
    for _ in 0..12 {
        press(&view, Key::Tab);
        slint::platform::update_timers_and_animations();
        let on = focus_id(&view);
        if on.starts_with("id-remove-line") || on == "id-remove-title" || on == "id-remove-reached"
        {
            let cut = common::ring_cut(view.window()).expect("a ring");
            assert!(cut.is_empty(), "at {on:?}: {cut:#?}");
            let ring = edges(&common::shown_ring(view.window()).expect("ring"));
            assert!(ring.0 >= 0.0 && ring.2 <= 360.0, "{on:?}: {ring:?}");
            assert!(ring.3 <= cancel.1, "{on:?} above the buttons: {ring:?}");
            seen.push(on);
        }
    }
    assert!(seen.contains(&"id-remove-reached".to_owned()), "{seen:?}");
    assert!(seen.contains(&"id-remove-line:6".to_owned()), "{seen:?}");
    // The title wraps over more than one line at this size.
    tab_to(&view, "id-remove-title", 14);
    let t = edges(&one(&view, &title));
    assert!(t.3 - t.1 > 2.0 * 28.0, "the title wraps: {t:?}");
}

/// Identities §7: a partly removed identity's page is the app bar,
/// `KeyMissing`, the alias line with its Copy, and an overflow of Remove
/// alone -- no card field, photo control or Save; Back leaves it with
/// nothing asked. Mutation: Save drawn on it.
#[test]
fn a_partly_removed_page_draws_no_field_no_photo_control_and_no_save() {
    let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
    let mut identities = held(&["a", "b"]);
    identities[1].state = IdentityState::PartlyRemoved;
    hold(&mut model, identities);
    turn(&mut view, &mut model);
    assert_eq!(labelled(&view, en(UiText::KeyMissing)).len(), 1);
    assert!(labelled(&view, en(UiText::Save)).is_empty(), "no Save");
    assert!(labelled(&view, en(UiText::AddPhoto)).is_empty(), "no photo");
    assert!(
        labelled(&view, en(UiText::CardSurname)).is_empty(),
        "no field"
    );
    let passed = tab_to(&view, "own-options", 20);
    assert!(
        !passed.iter().any(|s| s == "own-given" || s == "own-save"),
        "{passed:?}"
    );
    assert!(
        passed.contains(&"page-key-missing".to_owned()),
        "{passed:?}"
    );
    assert!(passed.contains(&"page-alias-copy".to_owned()), "{passed:?}");
    open_overflow(&view);
    assert_eq!(labelled(&view, en(UiText::RemoveIdentity)).len(), 1);
    assert!(
        labelled(&view, en(UiText::MakeDefault)).is_empty(),
        "Remove alone"
    );
    press(&view, Key::Escape);
    assert!(view.window().invoke_handle_back());
    assert!(!view.window().get_own_discard_open(), "nothing asked");
    assert_eq!(
        page_turn(&mut view, &mut model),
        [IdentityIntent::ClosePage]
    );
}

/// The page's closes after its dialog closed are told the model as the
/// way they went: its back arrow as `ClosePage`, back on the list; another
/// page taking the pane as `CloseIdentities`. Mutation: the view's close
/// of the page not told at once (`leave_model_page` skipped), which the
/// render then tells as a take-over.
#[test]
fn every_close_of_the_page_the_dialog_was_on_tells_the_model_the_way() {
    let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
    open_remove(&mut view, &mut model, "b");
    press(&view, Key::Escape);
    turn(&mut view, &mut model);
    one(&view, en(UiText::BackToIdentities)).invoke_accessible_default_action();
    assert_eq!(
        page_turn(&mut view, &mut model),
        [IdentityIntent::ClosePage]
    );
    assert!(list_drawn(&view), "back on the list");

    model
        .identities_mut()
        .act(IdentityIntent::OpenRow(key("b")), false);
    turn(&mut view, &mut model);
    open_remove(&mut view, &mut model, "b");
    assert!(view.window().invoke_handle_back());
    turn(&mut view, &mut model);
    one(&view, &view.window().get_app_options_label()).invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    one(&view, en(UiText::ContactsTitle)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::CloseIdentities]
    );
    assert_eq!(view.window().get_cards_page(), CardsPage::Contacts);
}

/// Cards §5.2, "Where it lands", and F11: a Remove done with two or more
/// left lands on Your identities, focus on the next row, its snackbar
/// naming the removed identity; with one left, Chats, focus on its title.
/// Mutation: no focus asked for Chats' title.
#[test]
fn a_remove_done_lands_by_what_is_left() {
    use interweave_human_ui_model::RemoveEnding;
    let (mut view, mut model) = paged(&["a", "b", "c"], "b", 1000.0);
    open_remove(&mut view, &mut model, "b");
    model
        .identities_mut()
        .act(IdentityIntent::RemoveConfirm, false);
    turn(&mut view, &mut model);
    let mut left = held(&["a", "b", "c"]);
    left.remove(1);
    hold(&mut model, left);
    model
        .identities_mut()
        .remove_ended(&key("b"), RemoveEnding::Done);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    settle_focus();
    assert!(list_drawn(&view));
    assert!(!view.window().get_id_remove().open);
    assert_eq!(focus_id(&view), "identities-row:1", "the next row, c's");
    assert!(view.window().get_id_snack_shown());
    let removed = en(UiText::ConfirmIdentityRemoved).replace("{identity}", &name("b"));
    assert_eq!(view.window().get_id_snack_text(), removed);
    assert_eq!(view.window().get_id_snack_action(), "", "no Undo");

    let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
    open_remove(&mut view, &mut model, "b");
    model
        .identities_mut()
        .act(IdentityIntent::RemoveConfirm, false);
    turn(&mut view, &mut model);
    hold(&mut model, held(&["a"]));
    model
        .identities_mut()
        .remove_ended(&key("b"), RemoveEnding::Done);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(view.window().get_cards_page(), CardsPage::None, "Chats");
    assert_eq!(focus_id(&view), "conversations-heading", "Chats' title");
    assert_eq!(view.window().get_id_snack_text(), removed);
    assert!(!view.window().get_id_snack_on_cards());
}

/// Cards §5.2, "When the device refuses", and F29: a Remove that ends
/// refused or not finished closes its dialog, shows its own snackbar on
/// the identity's page, and puts focus on the overflow button. Mutation:
/// no focus asked for the button.
#[test]
fn a_remove_not_done_closes_onto_the_overflow_button_with_its_snackbar() {
    use interweave_human_ui_model::RemoveEnding;
    for ending in [
        RemoveEnding::Refused,
        RemoveEnding::Unfinished,
        RemoveEnding::UnfinishedRows,
    ] {
        let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
        open_remove(&mut view, &mut model, "b");
        tab_to(&view, "id-remove-confirm", 12);
        press(&view, Key::Return);
        turn(&mut view, &mut model);
        model.identities_mut().remove_ended(&key("b"), ending);
        if ending == RemoveEnding::UnfinishedRows {
            let mut identities = held(&["a", "b"]);
            identities[1].state = IdentityState::PartlyRemoved;
            hold(&mut model, identities);
        }
        turn(&mut view, &mut model);
        settle_focus();
        assert!(!view.window().get_id_remove().open, "{ending:?}");
        assert_eq!(focus_id(&view), "own-options", "{ending:?}");
        let said = model
            .identities()
            .change_snackbar()
            .map(|(_, s)| s.english())
            .expect("its snackbar");
        assert_eq!(view.window().get_id_snack_text(), said, "{ending:?}");
        assert!(view.window().get_id_snack_on_cards(), "{ending:?}");
        // Drawn once; the announcement's slot says it too.
        let drawn: Vec<_> = labelled(&view, &said)
            .into_iter()
            .filter(|e| !e.id().is_some_and(|id| id.contains("announce")))
            .map(|e| (e.type_name(), e.id(), edges(&e)))
            .collect();
        assert_eq!(drawn.len(), 1, "{ending:?}: drawn once: {drawn:?}");
    }
}

/// Identities F22: an identity that leaves by the rule while focus is on
/// its row of Your identities puts focus on the next row, else the
/// previous; on its row in the switcher, the same there. Mutations: the
/// list's request dropped; the switcher's never asked of it.
#[test]
fn a_row_that_leaves_under_focus_hands_focus_to_its_neighbour() {
    // Your identities, the last row: the previous.
    let (mut view, mut model) = listed(&["a", "b", "c"], 1000.0);
    model.identities_mut().set_changes(true);
    tab_to(&view, "identities-row:2", 12);
    hold(&mut model, held(&["a", "b"]));
    model.identities_mut().left(&key("c"));
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(focus_id(&view), "identities-row:1");

    // The switcher, the last row: the previous, inside the switcher.
    let (mut model, _) = model_with(&["a", "b", "c"]);
    model.identities_mut().set_changes(true);
    let mut view = self::view(1000.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    tab_to(&view, "identity-row:2", 12);
    hold(&mut model, held(&["a", "b"]));
    model.identities_mut().left(&key("c"));
    turn(&mut view, &mut model);
    settle_focus();
    assert!(view.window().get_id_switcher().open, "the switcher stays");
    assert_eq!(focus_id(&view), "identity-row:1");
}

/// Identities §7: an identity held again takes its place in the held
/// order, so its row can be drawn above the focused one. Focus stays on
/// the identity whose row had it -- in Your identities and inside the
/// switcher -- never on the index, which is now another identity's row.
/// Mutations, each leaving focus on row 1, b's: the view's follow of a
/// moved row removed; its switcher arm alone removed; the switcher row's
/// take of a pending request in `init` removed (the row is made by the
/// pass that asks it, so it sees no change of `focus-seq`).
#[test]
fn a_row_held_again_above_the_focused_one_keeps_focus_on_its_identity() {
    // Your identities: c's row, the second, focused; b held again above it.
    let (mut view, mut model) = listed(&["a", "c"], 1000.0);
    model.identities_mut().set_changes(true);
    tab_to(&view, "identities-row:1", 12);
    hold(&mut model, held(&["a", "b", "c"]));
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(
        focus_id(&view),
        "identities-row:2",
        "c's row, now the third"
    );

    // The switcher: the same, inside the switcher.
    let (mut model, _) = model_with(&["a", "c"]);
    model.identities_mut().set_changes(true);
    let mut view = self::view(1000.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    tab_to(&view, "identity-row:1", 12);
    hold(&mut model, held(&["a", "b", "c"]));
    turn(&mut view, &mut model);
    settle_focus();
    assert!(view.window().get_id_switcher().open, "the switcher stays");
    assert_eq!(focus_id(&view), "identity-row:2", "c's row, now the third");
}

/// Identities §7, for a row's Try again: drawn in place by index like the
/// rows, so b held again above c -- b offering Try again too -- would
/// leave focus on b's Try again. Focus on c's Try again stays on c's, in
/// Your identities and inside the switcher; where c no longer offers one
/// after the move, on c's row. Mutations, each leaving focus on index 1,
/// b's: the follow of a moved Try again removed from the view; its
/// switcher arm alone removed; the switcher's Try again taking no request
/// pending as it is made (its `init`), the pass making it; and, with c's
/// Try again gone, the follow asking a Try again regardless, in Your
/// identities and, apart, in the switcher's arm.
#[test]
fn a_try_again_held_again_below_another_keeps_focus_on_its_identity() {
    let with_try_again = |tags: &[&str], offering: &[&str]| {
        let mut identities = held(tags);
        for (tag, identity) in tags.iter().zip(identities.iter_mut()) {
            if offering.contains(tag) {
                identity.state = IdentityState::NotHidden;
            }
        }
        identities
    };

    // Your identities: c's Try again, under the second row, focused.
    let (mut view, mut model) = listed(&["a", "c"], 1000.0);
    model.identities_mut().set_changes(true);
    hold(&mut model, with_try_again(&["a", "c"], &["c"]));
    turn(&mut view, &mut model);
    tab_to(&view, "identities-try-again:1", 12);
    hold(&mut model, with_try_again(&["a", "b", "c"], &["b", "c"]));
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(
        focus_id(&view),
        "identities-try-again:2",
        "c's Try again, under the third row"
    );

    // c's Try again gone in the same update: c's row.
    let (mut view, mut model) = listed(&["a", "c"], 1000.0);
    model.identities_mut().set_changes(true);
    hold(&mut model, with_try_again(&["a", "c"], &["c"]));
    turn(&mut view, &mut model);
    tab_to(&view, "identities-try-again:1", 12);
    hold(&mut model, with_try_again(&["a", "b", "c"], &["b"]));
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(focus_id(&view), "identities-row:2", "c's row, the third");

    // The switcher: the same, inside the switcher.
    let (mut model, _) = model_with(&["a", "c"]);
    model.identities_mut().set_changes(true);
    hold(&mut model, with_try_again(&["a", "c"], &["c"]));
    let mut view = self::view(1000.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    tab_to(&view, "identity-try-again:1", 12);
    hold(&mut model, with_try_again(&["a", "b", "c"], &["b", "c"]));
    turn(&mut view, &mut model);
    settle_focus();
    assert!(view.window().get_id_switcher().open, "the switcher stays");
    assert_eq!(
        focus_id(&view),
        "identity-try-again:2",
        "c's Try again, under the third row"
    );

    // The switcher, c's Try again gone in the same update: c's row there.
    let (mut model, _) = model_with(&["a", "c"]);
    model.identities_mut().set_changes(true);
    hold(&mut model, with_try_again(&["a", "c"], &["c"]));
    let mut view = self::view(1000.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    tab_to(&view, "identity-try-again:1", 12);
    hold(&mut model, with_try_again(&["a", "b", "c"], &["b"]));
    turn(&mut view, &mut model);
    settle_focus();
    assert!(view.window().get_id_switcher().open, "the switcher stays");
    assert_eq!(focus_id(&view), "identity-row:2", "c's row, the third");
}

/// Identities F22 and cards §5.2 in ONE render: an identity leaves by the
/// rule and another identity's change ends in the same update, each
/// moving focus from its own place. On Your identities, focus on the
/// leaving row (c's, the last) goes to the previous row though the end,
/// told after the leaving, asks `ChangeEnded`; on c's page over the
/// list, its menu open while its Make default runs, the end told before
/// b's leaving still closes the menu and puts focus on the button.
/// Mutations: the view ignoring the leaving's mark -- focus is not moved
/// to the row; the model asking the leaving's focus in the slot again --
/// the menu stays open.
#[test]
fn a_leaving_and_a_change_end_in_one_render_each_move_their_focus() {
    use interweave_human_ui_model::DefaultEnding;

    // Your identities: b's Make default runs, its page closed.
    let (mut view, mut model) = listed(&["a", "b", "c"], 1000.0);
    model.identities_mut().set_changes(true);
    model
        .identities_mut()
        .act(IdentityIntent::OpenRow(key("b")), false);
    assert_eq!(
        model
            .identities_mut()
            .act(IdentityIntent::MakeDefault(key("b")), false),
        FrontOutcome::SettingDefault(key("b"))
    );
    model.identities_mut().act(IdentityIntent::ClosePage, false);
    turn(&mut view, &mut model);
    settle_focus();
    tab_to(&view, "identities-row:2", 12);
    hold(&mut model, held(&["a", "b"]));
    model.identities_mut().left(&key("c"));
    model
        .identities_mut()
        .default_ended(&key("b"), DefaultEnding::Refused);
    turn(&mut view, &mut model);
    settle_focus();
    assert!(
        model.identities().change_snackbar().is_some(),
        "the premise: the change ended"
    );
    assert_eq!(focus_id(&view), "identities-row:1", "the row before c's");

    // c's page over the list, its menu open while its Make default runs.
    let (mut view, mut model) = paged(&["a", "b", "c"], "c", 1000.0);
    open_overflow(&view);
    one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    settle_focus();
    open_overflow_running(&view, "c");
    settle_focus();
    hold(&mut model, held(&["a", "c"]));
    model
        .identities_mut()
        .default_ended(&key("c"), DefaultEnding::Refused);
    model.identities_mut().left(&key("b"));
    turn(&mut view, &mut model);
    settle_focus();
    assert!(view.window().get_own_overflow_shown(), "the button stays");
    assert!(!view.window().get_own_menu_open(), "the menu closed");
    assert_eq!(focus_id(&view), "own-options", "on the button");
}

/// Cards §5.2 as d6e3be5ce writes it, "When its identity leaves while it runs", rendered: b's
/// Make default runs, its page closed, focus on b's row of Your
/// identities; b leaves by the rule and focus goes to the next row
/// (F22); then the change ends done. No snackbar is drawn, nothing is
/// announced and focus stays on that row. Mutation: the check in the
/// model's `change_ended` removed -- `ConfirmDefaultSet` is drawn.
#[test]
fn a_change_ending_after_its_identity_left_draws_and_moves_nothing() {
    use interweave_human_ui_model::DefaultEnding;

    let (mut view, mut model) = listed(&["a", "b", "c"], 1000.0);
    model.identities_mut().set_changes(true);
    model
        .identities_mut()
        .act(IdentityIntent::OpenRow(key("b")), false);
    assert_eq!(
        model
            .identities_mut()
            .act(IdentityIntent::MakeDefault(key("b")), false),
        FrontOutcome::SettingDefault(key("b"))
    );
    model.identities_mut().act(IdentityIntent::ClosePage, false);
    turn(&mut view, &mut model);
    settle_focus();
    tab_to(&view, "identities-row:1", 12);
    hold(&mut model, held(&["a", "c"]));
    model.identities_mut().left(&key("b"));
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(focus_id(&view), "identities-row:1", "F22: c's row");
    let said = announcements(&view);

    model
        .identities_mut()
        .default_ended(&key("b"), DefaultEnding::Done);
    turn(&mut view, &mut model);
    settle_focus();
    assert!(!view.window().get_id_snack_shown(), "no snackbar");
    assert_eq!(announcements(&view), said, "nothing announced");
    assert_eq!(focus_id(&view), "identities-row:1", "focus not moved");
}

/// Cards §5.2: the default's page says so with its help; an added
/// default says why it offers no Remove; with no identity the default,
/// Your identities says `IdentityNoDefault` above the rows. Mutation:
/// the default's line not drawn.
#[test]
fn the_pages_and_the_list_say_what_the_default_is() {
    let (mut view, mut model) = paged(&["a", "b"], "a", 1000.0);
    assert_eq!(labelled(&view, en(UiText::IdentityIsDefault)).len(), 1);
    assert_eq!(labelled(&view, en(UiText::IdentityDefaultHelp)).len(), 1);
    let mut identities = held(&["a", "b"]);
    identities[0].is_default = false;
    identities[1].is_default = true;
    hold(&mut model, identities);
    model.identities_mut().act(IdentityIntent::ClosePage, false);
    model
        .identities_mut()
        .act(IdentityIntent::OpenRow(key("b")), false);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert_eq!(labelled(&view, en(UiText::IdentityRemoveDefault)).len(), 1);
    assert_eq!(labelled(&view, en(UiText::IdentityIsDefault)).len(), 1);

    let mut none = held(&["a", "b"]);
    none[0].is_default = false;
    hold(&mut model, none);
    model.identities_mut().act(IdentityIntent::ClosePage, false);
    turn(&mut view, &mut model);
    assert!(list_drawn(&view));
    assert_eq!(labelled(&view, en(UiText::IdentityNoDefault)).len(), 1);
}

/// Cards §5.2: `CardDiscardChanges` is open while the model holds a
/// switch it asks about, and only then. A render that finds the switch
/// held opens it, once; its answer closes it in the window before the
/// root takes it, and no render opens it again while that answer waits;
/// a dialog the window closed with no answer reaching the model -- its
/// page closed under it, the answer refused -- opens again; and it
/// closes when the model no longer holds the switch. Mutations: opening
/// only as the model starts holding -- not open again after the close;
/// opening whenever held and closed -- open again under the waiting
/// answer; no close -- a dialog for a switch no one holds.
#[test]
fn the_switch_dialog_is_open_while_the_model_holds_the_switch() {
    let mut view = view(1200.0);
    let (mut model, _) = model_with(&["a", "b"]);
    model
        .identities_mut()
        .act(IdentityIntent::OpenSwitcher, true);
    model
        .identities_mut()
        .act(IdentityIntent::Choose(key("b")), true);
    assert!(model.identities().discard_asked(), "control: held");
    view.render(&model);
    assert!(view.window().get_own_discard_open(), "opened");
    view.render(&model);
    assert!(view.window().get_own_discard_open(), "still open");

    one(&view, en(UiText::KeepEditing)).invoke_accessible_default_action();
    assert!(
        !view.window().get_own_discard_open(),
        "the answer closed it"
    );
    view.render(&model);
    assert!(
        !view.window().get_own_discard_open(),
        "not again while its answer waits"
    );
    assert_eq!(view.take_identity_intents(), [IdentityIntent::KeepEditing]);

    // The answer taken by no model: the switch is still held.
    view.render(&model);
    assert!(view.window().get_own_discard_open(), "asked again");
    view.window().set_own_discard_open(false);
    view.render(&model);
    assert!(
        view.window().get_own_discard_open(),
        "closed by the window with no answer: asked again"
    );

    model
        .identities_mut()
        .act(IdentityIntent::KeepEditing, false);
    view.render(&model);
    assert!(
        !view.window().get_own_discard_open(),
        "closed with the switch it asked about"
    );
}

// --- A notification of another identity opening (cards §5.7.5; identities
// §9, §11 F18, §12) ---------------------------------------------------------

/// Another identity's notification opens: the transition covers the window
/// with that identity's name, announced once, and nothing of either
/// identity's content is in the accessibility tree or reachable by Tab
/// while it shows; Back is taken and leaves it as it is; when it ends,
/// Chats shows and its title takes focus (F18). Rendered by the testing
/// backend: what a screen reader reads is NOT proved here.
///
/// Mutations, each watched failing: the render not setting
/// `id-transition` -- the assert on `shown`; `panes` left visible under
/// it -- the labels assert, which lists the switch and the rest of Chats;
/// `handle-back` not taking it -- the Back assert; the render announcing
/// on every render -- the announcement slots change; the model not asking
/// `ChatsTitle` at its end -- focus is not on Chats' title.
#[test]
fn a_notifications_transition_covers_everything_is_said_once_and_ends_on_chats() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a"));
    assert!(!view.window().get_id_transition().shown, "none before");

    let outcome =
        model
            .identities_mut()
            .open_notification(NotificationOpened::Identity(key("b")), false, 0);
    assert!(matches!(outcome, FrontOutcome::Opening(_)), "{outcome:?}");
    turn(&mut view, &mut model);
    settle_focus();
    let said = format!("Switching to {}", name("b"));
    assert!(view.window().get_id_transition().shown);
    assert_eq!(view.window().get_id_transition().text, said.as_str());
    assert_eq!(focus_id(&view), "id-transition");
    let slots = |v: &View| {
        (
            v.window().get_announcement_a().to_string(),
            v.window().get_announcement_b().to_string(),
        )
    };
    let heard = slots(&view);
    assert!(heard.0 == said || heard.1 == said, "announced: {heard:?}");

    // Only the transition's words and the announcement of them exist.
    let all = labels(&view);
    assert!(
        !all.is_empty() && all.iter().all(|l| *l == said),
        "nothing else is in the tree: {all:?}"
    );

    // Said once: a later render is not another announcement.
    // (Each announcement swaps the two slots, so every render is checked
    // on its own: two would swap them back.)
    for _ in 0..3 {
        turn(&mut view, &mut model);
        assert_eq!(slots(&view), heard, "not said again");
    }

    // Tab and Shift+Tab reach nothing; Back is taken and changes nothing.
    for _ in 0..3 {
        press(&view, Key::Tab);
        assert_eq!(focus_id(&view), "id-transition");
    }
    press(&view, Key::Backtab);
    assert_eq!(focus_id(&view), "id-transition");
    assert!(view.window().invoke_handle_back(), "Back is taken");
    turn(&mut view, &mut model);
    assert!(view.window().get_id_transition().shown, "Back left it up");

    // Held its second and ready: Chats, with focus on its title.
    assert!(
        model
            .identities_mut()
            .opening_ready(SWITCHING_HOLD_MS)
            .is_some()
    );
    turn(&mut view, &mut model);
    settle_focus();
    assert!(!view.window().get_id_transition().shown, "gone");
    one(&view, &switch_label("b"));
    assert_eq!(
        focus_id(&view),
        "conversations-heading",
        "Chats' title takes focus (F18)"
    );
}

/// The facts of `tags`, each on but those in `off`, `default` the
/// default.
fn facts_of(tags: &[&str], off: &[&str], default: &str) -> ProfileFacts {
    ProfileFacts {
        endpoints: tags
            .iter()
            .map(|t| ProfileEndpoint {
                key: key(t),
                on: !off.contains(t),
            })
            .collect(),
        default: Some(key(default)),
    }
}

/// Cards §5.2: on the first identity's page, with an added identity on
/// and the default, the overflow draws Turn off this identity, which asks
/// Turn off of that identity, focus staying on the button; done, the
/// page's overflow draws Turn on this identity, which asks Turn on, and
/// the snackbar `ConfirmIdentityOff` shows. Mutation: the `turn-off` key
/// not mapped to its intent -- choosing it asks nothing.
#[test]
fn turn_off_and_turn_on_are_drawn_on_the_first_and_ask_their_acts() {
    let (mut view, mut model) = paged(&["a", "b"], "a", 1000.0);
    let mut identities = held(&["a", "b"]);
    identities[0].is_default = false;
    identities[1].is_default = true;
    hold(&mut model, identities);
    model
        .identities_mut()
        .profile_told(facts_of(&["a", "b"], &[], "b"))
        .expect("told");
    turn(&mut view, &mut model);
    open_overflow(&view);
    one(&view, en(UiText::TurnOffIdentity)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::TurnOff(key("a"))]
    );
    settle_focus();
    assert_eq!(focus_id(&view), "own-options", "focus stays on the button");
    let changing = en(UiText::IdentityChanging).replace("{identity}", &name("a"));
    assert_eq!(labelled(&view, &changing).len(), 1, "named while it runs");

    model
        .identities_mut()
        .profile_told(facts_of(&["a", "b"], &["a"], "b"))
        .expect("told");
    model.identities_mut().enabled_ended(
        &key("a"),
        false,
        interweave_human_ui_model::DefaultEnding::Done,
    );
    turn(&mut view, &mut model);
    let off = en(UiText::ConfirmIdentityOff).replace("{identity}", &name("a"));
    assert!(
        labels(&view).iter().any(|l| l.contains(&off)),
        "{:?}",
        labels(&view)
    );
    open_overflow(&view);
    assert!(labelled(&view, en(UiText::TurnOffIdentity)).is_empty());
    assert!(labelled(&view, en(UiText::RemoveIdentity)).is_empty());
    one(&view, en(UiText::TurnOnIdentity)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::TurnOn(key("a"))]
    );
}

/// One identity's own model, `front` in front of the held `tags`, with
/// one conversation from `peer`'s endpoint "theirs" and `peer` trusted:
/// the same peer under two identities is one conversation key and one
/// trust row key in both models.
fn own_model(tags: &[&str], front: &str, peer: &TransportIdentity) -> UiModel {
    use interweave_human_client_api::{TrustList, TrustRow};
    let mut model = UiModel::new();
    hold(&mut model, held(tags));
    model.identities_mut().start(Some(key(front)));
    model.received(Received {
        row: RowId::from_stored(1),
        origin: Origin::Direct {
            peer: peer.clone(),
            endpoint: endpoint_id("theirs"),
        },
        envelope: HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{:032x}", 1),
            text: format!("for {front}"),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: 1,
    });
    let _ = model.trust_settings_mut().opened();
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: None,
        allowed: vec![TrustRow::configured(peer.clone())],
    }));
    model
}

/// The one conversation row's handle and preview, and the one trust
/// row's handle.
fn drawn_handles(view: &View) -> (i32, String, i32) {
    let rows = view.window().get_conversations();
    assert_eq!(rows.row_count(), 1);
    let row = rows.row_data(0).unwrap();
    let trusted = view.window().get_trusted();
    assert_eq!(trusted.row_count(), 1);
    (
        row.handle,
        row.preview.to_string(),
        trusted.row_data(0).unwrap().handle,
    )
}

/// The view's events of one take, then a render of `model`.
fn taken(view: &mut View, model: &UiModel) -> Vec<ViewEvent> {
    let events = view.take_events(model);
    view.render(model);
    events
}

/// The switch case's ground on the window (android-e2e
/// `identity_add.rs`): a conversation row and a trust row of one peer
/// under each of two identities. A press carrying the handle of the
/// identity behind -- a select, a trust Remove -- opens nothing and
/// proposes nothing under the identity in front, in the moment between
/// the switch and its render as after it; once that identity is back in
/// front its rows have the handles they had, read as they did, and a
/// press carrying them acts. Mutations: the conversation and trust
/// handles keyed without the identity (`render` naming no front to
/// `IdentityHandles::front_is`) -- `b`'s rows take `a`'s handles, which
/// then open and propose under `b`; `front_changed` not clearing the
/// window's handle maps -- the press before the render opens `a`'s key
/// under `b`; a behind identity's handles dropped -- `a`'s rows come
/// back under new handles. What resolves a focus id to a row
/// (`IdentityHandles::key_of`) is held by the unit test
/// `a_behind_identitys_handle_names_nothing_until_it_is_back`.
#[test]
fn a_behind_identitys_press_reaches_no_row() {
    use interweave_human_ui_model::TrustInput;
    let peer: TransportIdentity = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer id");
    let both = ["a", "b"];
    let model_a = own_model(&both, "a", &peer);
    let model_b = own_model(&both, "b", &peer);
    let mut view = view(1000.0);
    view.render(&model_a);
    let (a_chat, a_preview, a_trust) = drawn_handles(&view);
    assert_eq!(a_preview, "for a");
    let none = placeholder_en::text(UiText::NoConversation);

    let _ = view.front_changed(&model_a);
    view.window().invoke_select(a_chat);
    view.window().invoke_trust_remove(a_trust);
    let events = taken(&mut view, &model_b);
    assert!(
        events.iter().all(|e| !matches!(e, ViewEvent::Trust(_))),
        "nothing proposed before the render: {events:?}"
    );
    assert_eq!(
        view.window().get_header_title(),
        none,
        "nothing opened before the render"
    );
    let (b_chat, b_preview, b_trust) = drawn_handles(&view);
    assert_eq!(b_preview, "for b");
    assert_ne!(a_chat, b_chat);
    assert_ne!(a_trust, b_trust);

    view.window().invoke_select(a_chat);
    view.window().invoke_trust_remove(a_trust);
    let events = taken(&mut view, &model_b);
    assert!(
        events.iter().all(|e| !matches!(e, ViewEvent::Trust(_))),
        "a's trust handle proposes nothing under b: {events:?}"
    );
    assert_eq!(
        view.window().get_header_title(),
        none,
        "a's conversation handle opens nothing under b"
    );

    let _ = view.front_changed(&model_b);
    view.render(&model_a);
    assert_eq!(
        drawn_handles(&view),
        (a_chat, a_preview, a_trust),
        "a's rows as they were, under their handles"
    );
    view.window().invoke_trust_remove(a_trust);
    let events = taken(&mut view, &model_a);
    assert!(
        events.contains(&ViewEvent::Trust(TrustInput::ProposeRevoke(peer))),
        "a's handle acts with a in front: {events:?}"
    );
    view.window().invoke_select(a_chat);
    let _ = taken(&mut view, &model_a);
    assert_ne!(
        view.window().get_header_title(),
        none,
        "a's conversation opens with a in front"
    );
}

// --- The wait of a snackbar with an action (message-swipe section 6) -----
//
// Acceptance 24: an identity snackbar with an action runs its time only
// while focus is outside the span to its action and the pointer is off
// it, and closes at two minutes whatever happens. NOT proved here: that a
// platform reports the pointer on the snackbar (the test writes
// `id-snack-pointer-on`).

type Clock = std::rc::Rc<std::cell::Cell<std::time::Instant>>;

/// The view's monotonic clock, stepped by hand.
fn clocked(view: &mut View) -> Clock {
    let clock: Clock = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    let c = std::rc::Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    clock
}

/// Step the clock `secs` one-second steps, a turn after each: the intents
/// taken.
fn wait(view: &mut View, model: &mut UiModel, clock: &Clock, secs: u64) -> Vec<IdentityIntent> {
    let mut taken = Vec::new();
    for _ in 0..secs {
        clock.set(clock.get() + Duration::from_secs(1));
        elapse(150);
        taken.extend(turn(view, model));
    }
    taken
}

/// `a`, the first, turned off from its page with `b` the default and on:
/// its snackbar `ConfirmIdentityOff` with Undo shown on the page, focus
/// on the overflow button, the clock's first look taken.
fn turned_off() -> (View, UiModel, Clock) {
    let (mut view, mut model) = paged(&["a", "b"], "a", 1000.0);
    let clock = clocked(&mut view);
    let mut identities = held(&["a", "b"]);
    identities[0].is_default = false;
    identities[1].is_default = true;
    hold(&mut model, identities);
    model
        .identities_mut()
        .profile_told(facts_of(&["a", "b"], &[], "b"))
        .expect("told");
    turn(&mut view, &mut model);
    open_overflow(&view);
    one(&view, en(UiText::TurnOffIdentity)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    settle_focus();
    model
        .identities_mut()
        .profile_told(facts_of(&["a", "b"], &["a"], "b"))
        .expect("told");
    model.identities_mut().enabled_ended(
        &key("a"),
        false,
        interweave_human_ui_model::DefaultEnding::Done,
    );
    turn(&mut view, &mut model);
    settle_focus();
    assert!(view.window().get_id_snack_shown(), "control: it shows");
    assert!(
        view.window().get_id_snack_on_cards(),
        "control: on the page"
    );
    assert_eq!(view.window().get_id_snack_action(), en(UiText::Undo));
    assert_eq!(focus_id(&view), "own-options", "control: focus stays");
    wait(&mut view, &mut model, &clock, 1);
    assert!(view.identity_snack_clock_running(), "control: on the clock");
    (view, model, clock)
}

/// Whether `taken` is exactly one close of the identity snackbar.
fn closed_once(taken: &[IdentityIntent]) -> bool {
    matches!(taken, [IdentityIntent::SnackbarClosed(_)])
}

/// Acceptance 24, with two identities held, both on, the added one the
/// default: on the first identity's page, Turn off; Turn on with its
/// answer held, and focus on the Undo shown disabled: the snackbar is
/// still up 10 s later, as with focus on an enabled one, and closes at
/// two minutes. Mutations: the Undo's key not ranked as the action;
/// the fixed single-shot timer kept; the cap dropped.
#[test]
fn a_turn_off_snackbar_waits_while_focus_is_on_its_disabled_undo() {
    let (mut view, mut model, clock) = turned_off();
    open_overflow(&view);
    one(&view, en(UiText::TurnOnIdentity)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::TurnOn(key("a"))]
    );
    assert!(
        !view.window().get_id_snack_action_enabled(),
        "control: the Undo is disabled while the change runs"
    );
    view.window().set_focus_id("identity-change-undo".into());
    assert!(wait(&mut view, &mut model, &clock, 10).is_empty());
    assert!(view.window().get_id_snack_shown(), "up 10 s later");
    let taken = wait(&mut view, &mut model, &clock, 111);
    assert!(
        closed_once(&taken),
        "two minutes after it appeared: {taken:?}"
    );
    assert!(!view.window().get_id_snack_shown());
    assert!(!view.identity_snack_clock_running(), "its poll stops");
}

/// The announcements in the window's two live-region slots.
fn announcements(view: &View) -> [String; 2] {
    [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ]
}

/// `turned_off`, then Turn on chosen with its answer held, and Shift+Tab
/// from the overflow button to the snackbar's Undo: focus on the held
/// Undo.
fn on_a_held_undo() -> (View, UiModel, Clock) {
    let (mut view, mut model, clock) = turned_off();
    open_overflow(&view);
    one(&view, en(UiText::TurnOnIdentity)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::TurnOn(key("a"))]
    );
    settle_focus();
    assert_eq!(focus_id(&view), "own-options", "control: on the button");
    press(&view, Key::Backtab);
    settle_focus();
    assert_eq!(
        focus_id(&view),
        "identity-change-undo",
        "Shift+Tab: the Undo"
    );
    (view, model, clock)
}

/// Cards §5.2, "While a change runs", and §9 item 1's held-Undo row: a
/// shown snackbar's Undo held by Turn on is named `IdentityUndoWaiting`
/// and read as unavailable, its visible label `Undo`; nothing is
/// announced as the hold starts; it keeps its Tab stop and focus, and
/// Return on it sends nothing. When Turn on ends -- done or refused --
/// its snackbar, which has no Undo, replaces the held one and focus on
/// the Undo goes to the page's overflow button. Mutations: the name left
/// empty while held; the held-Undo arm of the end's focus dropped (focus
/// lost with the Undo).
#[test]
fn a_held_undo_is_named_waiting_and_its_focus_goes_to_the_button_at_the_end() {
    let waiting = en(UiText::IdentityUndoWaiting);
    for ending in [
        interweave_human_ui_model::DefaultEnding::Done,
        interweave_human_ui_model::DefaultEnding::Refused,
    ] {
        let (mut view, mut model, _clock) = on_a_held_undo();
        let said = announcements(&view);
        let undo = one(&view, waiting);
        assert_eq!(undo.accessible_enabled(), Some(false), "unavailable");
        assert!(labelled(&view, en(UiText::Undo)).is_empty(), "one name");
        assert_eq!(
            view.window().get_id_snack_action(),
            en(UiText::Undo),
            "its visible label unchanged"
        );
        press(&view, Key::Return);
        assert!(
            turn(&mut view, &mut model).is_empty(),
            "a press sends nothing"
        );
        settle_focus();
        assert_eq!(focus_id(&view), "identity-change-undo", "focus kept");
        assert_eq!(announcements(&view), said, "nothing announced");

        let off: &[&str] = match ending {
            interweave_human_ui_model::DefaultEnding::Done => &[],
            _ => &["a"],
        };
        model
            .identities_mut()
            .profile_told(facts_of(&["a", "b"], off, "b"))
            .expect("told");
        model
            .identities_mut()
            .enabled_ended(&key("a"), true, ending);
        turn(&mut view, &mut model);
        settle_focus();
        assert!(
            view.window().get_id_snack_shown(),
            "{ending:?}: its snackbar"
        );
        assert_eq!(
            view.window().get_id_snack_action(),
            "",
            "{ending:?}: no Undo of its own"
        );
        assert!(labelled(&view, waiting).is_empty(), "{ending:?}");
        assert_eq!(focus_id(&view), "own-options", "{ending:?}: the button");
    }
}

/// Cards §5.2, "While a change runs", and item 25's run at the
/// snackbar's 2 minutes: with focus on a held Undo, the snackbar closes
/// at its 2 minutes and focus goes to the page's overflow button; the
/// change then ends not known, `IdentityChangeUnknown` shows, and focus
/// stays on the button. Mutation: the close's focus ask dropped (focus
/// lost with the snackbar).
#[test]
fn a_held_undos_snackbar_closing_at_two_minutes_moves_focus_to_the_button() {
    let (mut view, mut model, clock) = on_a_held_undo();
    assert!(wait(&mut view, &mut model, &clock, 10).is_empty());
    assert!(view.window().get_id_snack_shown(), "control: up 10 s later");
    let taken = wait(&mut view, &mut model, &clock, 111);
    assert!(closed_once(&taken), "at two minutes: {taken:?}");
    turn(&mut view, &mut model);
    settle_focus();
    assert!(!view.window().get_id_snack_shown());
    assert_eq!(focus_id(&view), "own-options", "the button");
    model.identities_mut().enabled_ended(
        &key("a"),
        true,
        interweave_human_ui_model::DefaultEnding::Unknown,
    );
    turn(&mut view, &mut model);
    settle_focus();
    let text = view.window().get_id_snack_text().to_string();
    assert!(text.starts_with("Could not tell"), "{text:?}");
    assert_eq!(focus_id(&view), "own-options", "stays on the button");
}

/// Cards §5.2, "While a change runs", from a page other than the one the
/// change ran on ("whichever screen is in front"): three held, the
/// second the default; Make default chosen on the third's page and done
/// after Back to Your identities, its Undo up there, on no identity's
/// page (cards §6.2 closes one shown on a page as the page is left);
/// Make default chosen on the first's page, holding that Undo; then
/// the second's page opened, the snackbar still drawn there, and Tab to
/// the held Undo. Make default ends done, its snackbar with an Undo of
/// its own replaces the held one, and focus goes to that Undo. Mutation:
/// the changed page's guard over the held-Undo arms (focus to the
/// overflow button).
#[test]
fn a_held_undo_on_another_page_gives_focus_to_the_new_undo() {
    let abc = ["a", "b", "c"];
    let defaulted = |at: usize| {
        let mut identities = held(&abc);
        for (i, h) in identities.iter_mut().enumerate() {
            h.is_default = i == at;
        }
        identities
    };
    let (mut view, mut model) = paged(&abc, "c", 1000.0);
    hold(&mut model, defaulted(1));
    turn(&mut view, &mut model);
    open_overflow(&view);
    one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    // Back to the list while it runs: its end's snackbar is shown on no
    // identity's page, which leaving a page does not close (§6.2).
    model.identities_mut().act(IdentityIntent::ClosePage, false);
    turn(&mut view, &mut model);
    hold(&mut model, defaulted(2));
    model
        .identities_mut()
        .default_ended(&key("c"), interweave_human_ui_model::DefaultEnding::Done);
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(
        view.window().get_id_snack_action(),
        en(UiText::Undo),
        "control"
    );

    model.identities_mut().act(IdentityIntent::ClosePage, false);
    model
        .identities_mut()
        .act(IdentityIntent::OpenRow(key("a")), false);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    settle_focus();
    open_overflow(&view);
    one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::MakeDefault(key("a"))]
    );

    model.identities_mut().act(IdentityIntent::ClosePage, false);
    model
        .identities_mut()
        .act(IdentityIntent::OpenRow(key("b")), false);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);
    assert!(view.window().get_id_snack_on_cards(), "control: drawn here");
    assert!(
        !view.window().get_id_snack_action_enabled(),
        "control: the Undo held"
    );
    tab_to_undo(&view, 30);

    hold(&mut model, defaulted(0));
    model
        .identities_mut()
        .default_ended(&key("a"), interweave_human_ui_model::DefaultEnding::Done);
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(view.window().get_id_snack_action(), en(UiText::Undo));
    assert!(view.window().get_id_snack_action_enabled(), "its own Undo");
    assert!(
        labelled(&view, en(UiText::IdentityUndoWaiting)).is_empty(),
        "no longer held"
    );
    assert_eq!(focus_id(&view), "identity-change-undo", "the new Undo");
}

/// Cards §5.2, "While a change runs", and identities F31 on the page
/// the change ran on only: three held, the first the default; Make
/// default chosen on the third's page, then the second's page opened and
/// focus Tabbed to its overflow button. Make default ends done, which
/// leaves the third's page with no overflow item, and focus stays on the
/// second's button. Mutation: F31's title rule without its changed-page
/// term (focus to the title).
#[test]
fn focus_on_another_pages_button_stays_when_a_change_ends() {
    let (mut view, mut model) = paged(&["a", "b", "c"], "c", 1000.0);
    open_overflow(&view);
    one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::MakeDefault(key("c"))]
    );
    model.identities_mut().act(IdentityIntent::ClosePage, false);
    model
        .identities_mut()
        .act(IdentityIntent::OpenRow(key("b")), false);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);
    tab_to(&view, "own-options", 30);
    settle_focus();
    assert_eq!(focus_id(&view), "own-options", "control: on b's button");

    let mut identities = held(&["a", "b", "c"]);
    identities[0].is_default = false;
    identities[2].is_default = true;
    hold(&mut model, identities);
    model
        .identities_mut()
        .default_ended(&key("c"), interweave_human_ui_model::DefaultEnding::Done);
    turn(&mut view, &mut model);
    settle_focus();
    assert!(
        view.window().get_own_overflow_shown(),
        "control: b's button"
    );
    assert_eq!(focus_id(&view), "own-options", "stays on b's button");
}

/// Tab, a key at a time, until focus is on the change snackbar's Undo:
/// at most `bound` presses.
fn tab_to_undo(view: &View, bound: usize) {
    for _ in 0..bound {
        if focus_id(view) == "identity-change-undo" {
            return;
        }
        press(view, Key::Tab);
        settle_focus();
    }
    assert_eq!(focus_id(view), "identity-change-undo", "Tab: the Undo");
}

/// Cards §5.2, "When a snackbar goes while its Undo has focus", §9 item
/// 1's row of it, its first keyboard run: two held, the other one on and
/// the default; the first turned off on its page, Shift+Tab to the
/// snackbar's Undo, not held, and wait: at its 2 minutes the snackbar
/// closes and focus is on the overflow button. Mutation: the going
/// said only while a change runs (focus lost with the Undo).
#[test]
fn an_undo_not_held_closing_at_two_minutes_moves_focus_to_the_button() {
    let (mut view, mut model, clock) = turned_off();
    press(&view, Key::Backtab);
    settle_focus();
    assert_eq!(
        focus_id(&view),
        "identity-change-undo",
        "Shift+Tab: the Undo"
    );
    assert!(
        one(&view, en(UiText::Undo)).accessible_enabled() != Some(false),
        "control: not held"
    );
    let taken = wait(&mut view, &mut model, &clock, 125);
    assert!(closed_once(&taken), "at two minutes: {taken:?}");
    turn(&mut view, &mut model);
    settle_focus();
    assert!(!view.window().get_id_snack_shown());
    assert_eq!(focus_id(&view), "own-options", "the button");
}

/// The same row's run for the page's title: two held, Make default
/// chosen on the one that is not the default, which leaves its overflow
/// with no item (identities F31); Tab to the snackbar's Undo and wait: at
/// its 2 minutes focus is on the page's title. Mutation: the title arm
/// dropped (focus to a button not drawn).
#[test]
fn a_make_default_undo_closing_at_two_minutes_moves_focus_to_the_title() {
    let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
    let clock = clocked(&mut view);
    open_overflow(&view);
    one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    let mut identities = held(&["a", "b"]);
    identities[0].is_default = false;
    identities[1].is_default = true;
    hold(&mut model, identities);
    model
        .identities_mut()
        .default_ended(&key("b"), interweave_human_ui_model::DefaultEnding::Done);
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(focus_id(&view), "cards-title", "control: F31");
    assert!(
        !view.window().get_own_overflow_shown(),
        "control: no button"
    );
    tab_to_undo(&view, 30);
    let taken = wait(&mut view, &mut model, &clock, 125);
    assert!(closed_once(&taken), "at two minutes: {taken:?}");
    turn(&mut view, &mut model);
    settle_focus();
    assert!(!view.window().get_id_snack_shown());
    assert_eq!(focus_id(&view), "cards-title", "the page's title");
}

/// The same row's run for a Make default's Undo withdrawn by a list that
/// answers (identity-key acceptance 47 (e)'s removal outside the app):
/// three held, the second the default, Make default chosen on the third
/// and done, Tab to its Undo; then the second identity's endpoint is gone
/// from the held list, and its leaving by the rule marks focus for the
/// rows (F22), with Your identities open under the page: the snackbar and
/// its Undo close and focus goes from the Undo as the row says, to the
/// overflow button while it is drawn, else to the page's title.
/// Mutation: the going's mark not acted on (`went_to` returning at
/// once) -- focus is lost with the Undo.
#[test]
fn a_make_default_undo_withdrawn_by_a_list_moves_focus_from_the_undo() {
    let abc = ["a", "b", "c"];
    let (mut view, mut model) = paged(&abc, "c", 1000.0);
    let mut identities = held(&abc);
    identities[0].is_default = false;
    identities[1].is_default = true;
    hold(&mut model, identities);
    turn(&mut view, &mut model);
    open_overflow(&view);
    one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    let mut identities = held(&abc);
    identities[0].is_default = false;
    identities[2].is_default = true;
    hold(&mut model, identities.clone());
    model
        .identities_mut()
        .default_ended(&key("c"), interweave_human_ui_model::DefaultEnding::Done);
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(
        view.window().get_id_snack_action(),
        en(UiText::Undo),
        "control"
    );
    let shown = view.window().get_own_overflow_shown();
    tab_to_undo(&view, 30);
    identities.retain(|h| h.key != key("b"));
    hold(&mut model, identities);
    model.identities_mut().left(&key("b"));
    turn(&mut view, &mut model);
    settle_focus();
    assert!(!view.window().get_id_snack_shown(), "withdrawn");
    assert_eq!(
        view.window().get_cards_page(),
        CardsPage::OwnCard,
        "the page stays"
    );
    let want = if shown { "own-options" } else { "cards-title" };
    assert_eq!(focus_id(&view), want, "button drawn: {shown}");
}

/// Cards §5.2, "When a snackbar goes while its Undo has focus", off an
/// identity's page: two held, Make default chosen on the second's page,
/// then Contacts opened while it runs; it ends done there, its snackbar
/// with its Undo shown on the Contacts list (§5.2: the end shows on the
/// screen in front), and Tab to the Undo. The Undo withdrawn by an
/// endpoint list with the previous default off, or its snackbar's 2
/// minutes passing: focus goes to the title of the page shown, as
/// identities F16 gives. Mutation: `went_to` returning on any card page
/// but an identity's (focus lost with the Undo).
#[test]
fn an_undo_going_on_another_card_page_gives_focus_to_its_title() {
    let ab = ["a", "b"];
    for withdrawn in [true, false] {
        let (mut view, mut model) = paged(&ab, "b", 1000.0);
        let clock = clocked(&mut view);
        model
            .identities_mut()
            .profile_told(facts_of(&ab, &[], "a"))
            .expect("told");
        turn(&mut view, &mut model);
        open_overflow(&view);
        one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
        assert_eq!(
            turn(&mut view, &mut model),
            [IdentityIntent::MakeDefault(key("b"))]
        );
        one(&view, &view.window().get_app_options_label()).invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        one(&view, en(UiText::ContactsTitle)).invoke_accessible_default_action();
        turn(&mut view, &mut model);
        assert_eq!(view.window().get_cards_page(), CardsPage::Contacts);

        let mut identities = held(&ab);
        identities[0].is_default = false;
        identities[1].is_default = true;
        hold(&mut model, identities);
        model
            .identities_mut()
            .default_ended(&key("b"), interweave_human_ui_model::DefaultEnding::Done);
        turn(&mut view, &mut model);
        settle_focus();
        assert_eq!(view.window().get_cards_page(), CardsPage::Contacts);
        assert!(view.window().get_id_snack_shown(), "control: its end shows");
        assert!(
            view.window().get_id_snack_on_cards(),
            "control: on Contacts"
        );
        assert_eq!(
            view.window().get_id_snack_action(),
            en(UiText::Undo),
            "control: with its Undo"
        );
        tab_to_undo(&view, 30);

        if withdrawn {
            model
                .identities_mut()
                .profile_told(facts_of(&ab, &["a"], "b"))
                .expect("told");
            turn(&mut view, &mut model);
        } else {
            let taken = wait(&mut view, &mut model, &clock, 125);
            assert!(closed_once(&taken), "at two minutes: {taken:?}");
            turn(&mut view, &mut model);
        }
        settle_focus();
        assert!(!view.window().get_id_snack_shown(), "withdrawn {withdrawn}");
        assert_eq!(view.window().get_cards_page(), CardsPage::Contacts);
        assert_eq!(
            focus_id(&view),
            "cards-title",
            "withdrawn {withdrawn}: the page's title"
        );
    }
}

/// Acceptance 24 on an identity's page, reading order as app.slint
/// declares it: the overflow button is declared after the page and the
/// snackbar, so with focus on it as the Undo appears the span is the Undo
/// and the button. Focus on either holds the snackbar. Mutation: the old
/// `at >= from` rule (the Undo, declared before the button, outside the
/// span).
#[test]
fn a_snackbar_waits_while_focus_is_on_the_overflow_button_or_the_undo_before_it() {
    let (mut view, mut model, clock) = turned_off();
    assert_eq!(focus_id(&view), "own-options", "control");
    assert!(wait(&mut view, &mut model, &clock, 10).is_empty());
    assert!(view.window().get_id_snack_shown(), "on the button, 10 s");
    view.window().set_focus_id("identity-change-undo".into());
    assert!(wait(&mut view, &mut model, &clock, 10).is_empty());
    assert!(view.window().get_id_snack_shown(), "on the Undo, 10 s more");
}

/// The same snackbar closes 6 s after focus is on a page control before
/// it (Shift+Tab on into the page) or on the bar's Back (Tab wrapped past
/// the button). Mutations: the button ranked in the bar, which puts the
/// page's controls inside the span; the wrap treated as in the span.
#[test]
fn a_snackbar_closes_when_focus_goes_into_the_page_or_wraps_to_back() {
    for off in ["own-given", "close-cards"] {
        let (mut view, mut model, clock) = turned_off();
        view.window().set_focus_id(off.into());
        assert!(wait(&mut view, &mut model, &clock, 5).is_empty(), "{off}");
        assert!(view.window().get_id_snack_shown(), "{off}: 5 s of 6");
        let taken = wait(&mut view, &mut model, &clock, 2);
        assert!(closed_once(&taken), "{off}: 6 s later: {taken:?}");
        assert!(!view.window().get_id_snack_shown(), "{off}");
    }
}

/// Focus before the control the snackbar was left at: it closes 6 s
/// later, through the identity press queue; back in the span before then,
/// the 6 s start again in full; the pointer on it holds it. Mutations:
/// the pointer ignored; every control ranked in the span; the deadline
/// not cleared as focus comes back.
#[test]
fn a_turn_off_snackbar_closes_six_seconds_after_focus_leaves_its_span() {
    let (mut view, mut model, clock) = turned_off();
    // The title is before the overflow button, the anchor.
    view.window().set_focus_id("cards-title".into());
    assert!(wait(&mut view, &mut model, &clock, 5).is_empty());
    assert!(view.window().get_id_snack_shown(), "5 s of 6");
    // Back at the Undo before the 6 s end, and out again: 6 s in full.
    view.window().set_focus_id("identity-change-undo".into());
    assert!(wait(&mut view, &mut model, &clock, 20).is_empty());
    view.window().set_focus_id("cards-title".into());
    assert!(wait(&mut view, &mut model, &clock, 5).is_empty());
    assert!(view.window().get_id_snack_shown(), "5 s of the new 6");
    // The pointer on it holds it.
    view.window().set_id_snack_pointer_on(true);
    assert!(wait(&mut view, &mut model, &clock, 30).is_empty());
    assert!(view.window().get_id_snack_shown(), "held by the pointer");
    view.window().set_id_snack_pointer_on(false);
    assert!(wait(&mut view, &mut model, &clock, 5).is_empty());
    let taken = wait(&mut view, &mut model, &clock, 2);
    assert!(closed_once(&taken), "6 s after the pointer left: {taken:?}");
    assert!(!view.window().get_id_snack_shown());
}

/// A dialog over the page is not on it: focus in the Remove dialog is
/// outside the span. Mutation: the dialog's keys ranked on the page.
#[test]
fn focus_in_a_dialog_over_the_page_is_outside_the_span() {
    let (mut view, mut model, clock) = turned_off();
    view.window().set_focus_id("id-remove-cancel".into());
    assert!(wait(&mut view, &mut model, &clock, 5).is_empty());
    let taken = wait(&mut view, &mut model, &clock, 2);
    assert!(closed_once(&taken), "{taken:?}");
}

/// Acceptance 24, "a menu takes its opener's place", on the identity's
/// page after Turn off: the overflow button's menu opens with focus on its
/// first item, which counts as focus on the button, the anchor, so the
/// snackbar is still shown 10 s later, and Escape puts focus back on the
/// button with it still shown. Mutation: the menu items judged by their
/// own keys, which stand after the button and so outside the span (the
/// old rule: 6 s and it closes); or their opener mapped to a control
/// before the button.
#[test]
fn a_menu_opened_from_the_overflow_button_takes_the_buttons_place() {
    let (mut view, mut model, clock) = turned_off();
    open_overflow(&view);
    let on = focus_id(&view);
    assert!(
        on.starts_with("own-") && on != "own-options",
        "control: focus is on an item of the menu: {on}"
    );
    assert!(wait(&mut view, &mut model, &clock, 10).is_empty());
    assert!(view.window().get_id_snack_shown(), "10 s later");
    press(&view, Key::Escape);
    settle_focus();
    assert_eq!(
        focus_id(&view),
        "own-options",
        "control: back on the button"
    );
    assert!(wait(&mut view, &mut model, &clock, 10).is_empty());
    assert!(view.window().get_id_snack_shown(), "and 10 s more");
}

/// The switch's snackbar, Switch back on Chats' pane: it waits while
/// focus is between the switch the choice left it on and Switch back, and
/// closes 6 s after focus is above the switch. Mutation: Switch back not
/// ranked as the action; the fixed timer kept.
#[test]
fn the_switch_snackbar_waits_on_the_way_to_switch_back() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    let clock = clocked(&mut view);
    turn(&mut view, &mut model);
    model
        .identities_mut()
        .act(IdentityIntent::OpenSwitcher, false);
    model
        .identities_mut()
        .act(IdentityIntent::Choose(key("b")), false);
    turn(&mut view, &mut model);
    settle_focus();
    assert!(view.window().get_id_snack_shown());
    assert!(!view.window().get_id_snack_action().is_empty());
    assert!(!view.window().get_id_snack_on_cards());
    view.window().set_focus_id("identity-switch".into());
    wait(&mut view, &mut model, &clock, 1);
    assert!(view.identity_snack_clock_running(), "on the clock");
    for inside in ["app-options", "identity-switch-back"] {
        view.window().set_focus_id(inside.into());
        assert!(
            wait(&mut view, &mut model, &clock, 10).is_empty(),
            "{inside}"
        );
        assert!(view.window().get_id_snack_shown(), "{inside}");
    }
    view.window().set_focus_id("conversations-heading".into());
    assert!(wait(&mut view, &mut model, &clock, 5).is_empty());
    assert!(view.window().get_id_snack_shown(), "5 s above the switch");
    let taken = wait(&mut view, &mut model, &clock, 2);
    assert!(closed_once(&taken), "{taken:?}");
    assert!(!view.window().get_id_snack_shown());
}

/// An identity snackbar with no action keeps its fixed time, on the
/// platform's clock and never the view's: Remove's `ConfirmIdentityRemoved`
/// has none. Mutation: every identity snackbar given the clock.
#[test]
fn an_identity_snackbar_without_an_action_closes_at_its_fixed_time() {
    use interweave_human_ui_model::RemoveEnding;
    let (mut view, mut model) = paged(&["a", "b", "c"], "b", 1000.0);
    let _clock = clocked(&mut view);
    open_remove(&mut view, &mut model, "b");
    model
        .identities_mut()
        .act(IdentityIntent::RemoveConfirm, false);
    turn(&mut view, &mut model);
    let mut left = held(&["a", "b", "c"]);
    left.remove(1);
    hold(&mut model, left);
    model
        .identities_mut()
        .remove_ended(&key("b"), RemoveEnding::Done);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert!(view.window().get_id_snack_shown());
    assert_eq!(view.window().get_id_snack_action(), "", "no action");
    assert!(!view.identity_snack_clock_running(), "no clock");
    elapse(5_000);
    assert!(turn(&mut view, &mut model).is_empty(), "not yet");
    elapse(1_100);
    assert!(
        closed_once(&turn(&mut view, &mut model)),
        "closed at its fixed time, the view's clock never stepped"
    );
}

/// Identities section 11, "Keys": a right-to-left window mirrors where
/// the controls stand and never their Tab order or reading order. The
/// "As" line holds its text and then its Try again in the tree in both
/// directions, Try again standing at the line's end side. Mutation: Try
/// again declared before the text under `root.rtl` again.
#[test]
fn bar_tab_order_the_as_lines_try_again_is_the_same_right_to_left() {
    let walk = |rtl: bool| {
        let (mut model, conversation) = model_with(&["a", "b"]);
        let mut identities = held(&["a", "b"]);
        identities[0].state = IdentityState::NotHidden;
        hold(&mut model, identities);
        let mut view = view(1000.0);
        view.window().set_rtl(rtl);
        view.select(conversation);
        turn(&mut view, &mut model);
        let said = view.window().get_id_composer().line_said.to_string();
        let try_again = one(&view, "Try again");
        let line = one(&view, &said);
        assert_eq!(
            try_again.absolute_position().x < line.absolute_position().x,
            rtl,
            "placed at the line's end side"
        );
        let order = common::reading_order(view.window(), &[&said, "Try again"]);
        tab_to(&view, "identity-composer-try-again", 40);
        let walk = common::tab_walk(
            view.window().window(),
            || focus_id(&view),
            || {
                for _ in 0..3 {
                    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(2));
                    slint::platform::update_timers_and_animations();
                }
            },
            4,
        );
        (walk, order, said)
    };
    let ((ltr, ltr_order, said), (rtl, rtl_order, _)) = (walk(false), walk(true));
    common::assert_tab_order_unmirrored(&ltr, &rtl, &["identity-composer-try-again"]);
    assert_eq!(rtl_order, ltr_order, "the reading order, right to left");
    assert_eq!(ltr_order, [said.as_str(), "Try again"]);
}

/// Your identities from the app options' item, its title taking focus as
/// the list opens (F4), with the endpoint list's answer to the opening
/// drawn before that focus lands, as on the A40 (37 ms after the page).
fn open_identities_from_menu(view: &mut View, model: &mut UiModel) {
    one(view, &view.window().get_app_options_label()).invoke_accessible_default_action();
    settle_focus();
    assert!(
        focus_id(view).starts_with("app-"),
        "the premise: focus on the app options, not {:?}",
        focus_id(view)
    );
    one(view, en(UiText::IdentitiesTitle)).invoke_accessible_default_action();
    for intent in view.take_identity_intents() {
        model.identities_mut().act(intent, false);
    }
    view.render(model);
    assert!(list_drawn(view), "the premise: the list opened");
    model
        .identities_mut()
        .profile_told(facts_of(&["a", "b"], &[], "a"))
        .expect("told");
    view.render(model);
    settle_focus();
}

/// A fresh model reads the view -- Android makes one at each change of
/// the service's running state -- and Your identities opened from the app
/// options under it takes focus on its title, not left on the menu item
/// (j378: the A40 and the Pixel, 2026-12-10, after a service stop and
/// start). Each model's requests are numbered from one process-wide
/// sequence (`ui-model`'s `next_mark`), so the fresh model's is above the
/// one the model before asked by. A model made with these identities,
/// their mark carried on (app-core's `made_new`), and shown again does not
/// take focus back from where the person moved it.
/// Mutation: `ask_focus` minting per model from one, or the view's
/// comparison back to `!=` with a per-model number.
#[test]
fn a_fresh_models_first_focus_request_is_carried_out() {
    let (mut before, _) = model_with(&["a", "b"]);
    let mut view = view(400.0);
    turn(&mut view, &mut before);
    open_identities_from_menu(&mut view, &mut before);
    assert_eq!(focus_id(&view), "cards-title", "control: the first model");
    let asked = before.identities().focus_request().map(|(seq, _)| seq);
    assert!(view.window().invoke_handle_back(), "Back is taken");
    turn(&mut view, &mut before);
    assert!(!list_drawn(&view), "control: the list closed");

    // The service stopped and started: a fresh model is drawn, then the
    // view is told, as Android's surface tells it at the take after the
    // render.
    let (mut model, _) = model_with(&["a", "b"]);
    view.render(&model);
    view.forget_window_reports();
    turn(&mut view, &mut model);
    open_identities_from_menu(&mut view, &mut model);
    assert_eq!(focus_id(&view), "cards-title", "F4 under the fresh model");
    assert!(
        model.identities().focus_request().map(|(seq, _)| seq) > asked,
        "the fresh model's request is newer than the one before's"
    );

    // A model made with these identities, their mark carried on, focus
    // moved by the person meanwhile.
    press(&view, Key::Backtab);
    assert_eq!(
        focus_id(&view),
        "close-cards",
        "control: moved by the person"
    );
    let mut made = UiModel::new();
    *made.identities_mut() = model.identities().clone();
    view.render(&made);
    view.forget_window_reports();
    view.render(&made);
    settle_focus();
    assert!(list_drawn(&view), "control: the list still open");
    assert_eq!(
        focus_id(&view),
        "close-cards",
        "the carried request not again"
    );
}

/// A kept model shown again after a newer one -- a service's models
/// outlive each other under the one view -- does not apply its last
/// request, carried out under it already, over where the person's focus
/// is: its mark is below the newer model's.
/// Mutation: the view's comparison back to `!=`.
#[test]
fn a_kept_model_shown_again_does_not_apply_its_last_request_over_a_newer_ones() {
    let (mut kept, _) = model_with(&["a", "b"]);
    let mut view = view(400.0);
    turn(&mut view, &mut kept);
    open_identities_from_menu(&mut view, &mut kept);
    assert_eq!(focus_id(&view), "cards-title", "control: the kept model");
    // The kept model's identities as they stand, as app-core's `made_new`
    // carries them into a model.
    let mut snapshot = UiModel::new();
    *snapshot.identities_mut() = kept.identities().clone();
    assert!(view.window().invoke_handle_back(), "Back is taken");
    turn(&mut view, &mut kept);

    let (mut newer, _) = model_with(&["a", "b"]);
    view.render(&newer);
    view.forget_window_reports();
    turn(&mut view, &mut newer);
    open_identities_from_menu(&mut view, &mut newer);
    assert_eq!(focus_id(&view), "cards-title", "control: the newer model");
    press(&view, Key::Backtab);
    assert_eq!(
        focus_id(&view),
        "close-cards",
        "control: moved by the person"
    );

    // The kept model as it was with its page open and its request carried
    // out, its mark below the newer model's.
    view.render(&snapshot);
    settle_focus();
    assert!(list_drawn(&view), "control: the kept model's list is open");
    assert_eq!(
        focus_id(&view),
        "close-cards",
        "the kept model's carried-out request does not move focus again"
    );
}

/// What the view carries out is the model's request when it is the newest
/// the view has seen: one asked at a fresh model's very first render,
/// before the view has seen any of its marks, is carried out.
/// Mutation: the view's comparison back to `!=` with a per-model number.
#[test]
fn a_fresh_models_request_asked_at_its_first_render_is_carried_out() {
    let (mut before, _) = model_with(&["a", "b"]);
    let mut view = view(400.0);
    turn(&mut view, &mut before);
    open_identities_from_menu(&mut view, &mut before);
    assert_eq!(focus_id(&view), "cards-title", "control: the first model");

    assert!(view.window().invoke_handle_back(), "Back is taken");
    turn(&mut view, &mut before);
    assert!(!list_drawn(&view), "control: the list closed");

    // The fresh model is asked to open the list before the view has drawn
    // it once: its request is asked at its very first render.
    let (mut model, _) = model_with(&["a", "b"]);
    one(&view, &view.window().get_app_options_label()).invoke_accessible_default_action();
    settle_focus();
    one(&view, en(UiText::IdentitiesTitle)).invoke_accessible_default_action();
    for intent in view.take_identity_intents() {
        model.identities_mut().act(intent, false);
    }
    assert!(
        model.identities().focus_request().is_some(),
        "the premise: asked before the first render"
    );
    view.render(&model);
    view.forget_window_reports();
    model
        .identities_mut()
        .profile_told(facts_of(&["a", "b"], &[], "a"))
        .expect("told");
    view.render(&model);
    settle_focus();
    assert!(list_drawn(&view), "the premise: the list opened");
    assert_eq!(focus_id(&view), "cards-title");
}

/// The centre of `element` in the window, in logical px.
fn centre(element: &ElementHandle) -> (f32, f32) {
    let (at, size) = (element.absolute_position(), element.size());
    (at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn pointer(view: &View, event: WindowEvent) {
    view.window().window().dispatch_event(event);
}

fn pass(ms: u64) {
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    slint::platform::update_timers_and_animations();
}

/// A finger down at `at`, held 120 ms (past a list's forwarding delay, so
/// the control under it sees every move), moved `dx` right in 4 px steps,
/// and lifted where it stopped. `dx` is past the slop, 8, and the lift is
/// where the control still is.
fn drag_right(view: &View, at: (f32, f32), dx: f32) {
    use slint::platform::PointerEventButton;
    let position = |dx: f32| slint::LogicalPosition::new(at.0 + dx, at.1);
    pointer(
        view,
        WindowEvent::PointerPressed {
            position: position(0.0),
            button: PointerEventButton::Left,
        },
    );
    pass(120);
    let mut moved = 0.0;
    while moved < dx {
        moved = (moved + 4.0_f32).min(dx);
        pass(16);
        pointer(
            view,
            WindowEvent::PointerMoved {
                position: position(moved),
            },
        );
    }
    pass(16);
    pointer(
        view,
        WindowEvent::PointerReleased {
            position: position(dx),
            button: PointerEventButton::Left,
        },
    );
    pass(16);
}

/// A finger down and up at `at`.
fn tap_at(view: &View, at: (f32, f32)) {
    use slint::platform::PointerEventButton;
    let position = slint::LogicalPosition::new(at.0, at.1);
    pointer(
        view,
        WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        },
    );
    pass(50);
    pointer(
        view,
        WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        },
    );
    pass(16);
}

/// A drag from inside `element` that passes the slop and is released
/// still inside it.
fn drag_within(view: &View, element: &ElementHandle) {
    let (at, size) = (element.absolute_position(), element.size());
    let from = centre(element);
    assert!(
        from.0 + 12.0 < at.x + size.width,
        "12 px right of the centre is inside {size:?}"
    );
    drag_right(view, from, 12.0);
}

/// Identities j411: a press acts only as a tap released within the slop of
/// where it went down. A drag past the slop, released over the control,
/// acts on nothing; a tap acts. The switch on Chats' bar opens the
/// switcher. Mutation: a plain `clicked =>` on `IdentitySwitch`'s
/// `PressArea`.
#[test]
fn a_drag_from_the_identity_switch_opens_nothing_and_a_tap_does() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    let switch = one(&view, &switch_label("a"));
    drag_within(&view, &switch);
    assert!(turn(&mut view, &mut model).is_empty(), "a drag");
    assert!(!view.window().get_id_switcher().open, "opened nothing");
    tap_at(&view, centre(&switch));
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::OpenSwitcher]);
    assert!(view.window().get_id_switcher().open);
}

/// A switcher row chooses its identity on a tap and nothing on a drag.
/// Mutation: a plain `clicked =>` on `IdSwitcherRow`'s `PressArea`.
#[test]
fn a_drag_from_a_switcher_row_chooses_nothing_and_a_tap_does() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    let row = one(&view, "Name b");
    drag_within(&view, &row);
    assert!(turn(&mut view, &mut model).is_empty(), "a drag");
    assert!(view.window().get_id_switcher().open, "still open");
    assert_eq!(model.identities().front(), Some(&key("a")));
    tap_at(&view, centre(&row));
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::Choose(key("b"))]
    );
}

/// The switcher's scrim closes it on a tap and not on a drag. Mutation: a
/// plain `clicked =>` on the scrim's `PressArea` in `IdentitySwitcher`.
#[test]
fn a_drag_across_the_switchers_scrim_leaves_it_open_and_a_tap_closes_it() {
    let (mut model, _) = model_with(&["a", "b"]);
    let mut view = view(1000.0);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    // Far from the bar and the panel hanging under it.
    let scrim = (900.0, 700.0);
    drag_right(&view, scrim, 12.0);
    let _ = turn(&mut view, &mut model);
    assert!(view.window().get_id_switcher().open, "a drag closed it");
    tap_at(&view, scrim);
    let _ = turn(&mut view, &mut model);
    assert!(!view.window().get_id_switcher().open, "a tap closes it");
}

/// A text button (here the conversation's Try again line) starts its act
/// on a tap and not on a drag. Mutation: a plain `clicked =>` on
/// `IdTextButton`'s enabled `PressArea`.
#[test]
fn a_drag_from_an_identity_text_button_acts_on_nothing_and_a_tap_does() {
    let (mut model, conversation) = model_with(&["a", "b"]);
    let mut identities = held(&["a", "b"]);
    identities[0].state = IdentityState::NotHidden;
    hold(&mut model, identities);
    let mut view = view(1000.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    let button = one(&view, "Try again");
    drag_within(&view, &button);
    assert!(turn(&mut view, &mut model).is_empty(), "a drag");
    tap_at(&view, centre(&button));
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::TryAgain(key("a"))]
    );
}

/// A row of Your identities opens its identity on a tap and nothing on a
/// drag. Mutation: a plain `clicked =>` on `IdListItem`'s `PressArea`.
#[test]
fn a_drag_from_a_row_of_your_identities_opens_nothing_and_a_tap_does() {
    let (mut view, mut model) = listed(&["a", "b"], 1000.0);
    let row = labelled(&view, "Name b")
        .into_iter()
        .find(|e| e.accessible_description().is_some_and(|d| !d.is_empty()))
        .expect("the row");
    drag_within(&view, &row);
    assert!(turn(&mut view, &mut model).is_empty(), "a drag");
    tap_at(&view, centre(&row));
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::OpenRow(key("b"))]
    );
}

/// The remove dialog's scrim cancels it on a tap and not on a drag.
/// Mutation: a plain `clicked =>` on the scrim's `PressArea` in app.slint
/// (the `id-remove.open` one).
#[test]
fn a_drag_across_a_dialogs_scrim_cancels_nothing_and_a_tap_cancels() {
    let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
    open_remove(&mut view, &mut model, "b");
    // Far from the dialog, which stands in the middle of the window.
    let scrim = (20.0, 1500.0);
    drag_right(&view, scrim, 12.0);
    assert!(turn(&mut view, &mut model).is_empty(), "a drag");
    assert!(view.window().get_id_remove().open, "still open");
    tap_at(&view, scrim);
    assert_eq!(turn(&mut view, &mut model), [IdentityIntent::RemoveCancel]);
    assert!(!view.window().get_id_remove().open, "closed");
}

/// The two announcement slots as they stand. Each announcement swaps
/// them, so a render that said nothing leaves them as they were.
fn slots(view: &View) -> (String, String) {
    (
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    )
}

/// A kept model shown again after a newer one -- its switch snackbar
/// still held, announced under it already -- is not announced again: its
/// mark is below the newer model's.
/// Mutation: the view's comparison back to `!=` (`snack_announced` in
/// `identities.rs`).
#[test]
fn a_kept_models_older_switch_snackbar_is_not_announced_again() {
    let switched = |model: &mut UiModel| {
        model
            .identities_mut()
            .act(IdentityIntent::OpenSwitcher, false);
        model
            .identities_mut()
            .act(IdentityIntent::Choose(key("b")), false);
    };
    let mut view = view(1000.0);
    let (mut kept, _) = model_with(&["a", "b"]);
    turn(&mut view, &mut kept);
    switched(&mut kept);
    turn(&mut view, &mut kept);
    assert!(view.window().get_id_snack_shown(), "control: the kept one");
    let kept_snack = kept.identities().switch_snackbar().map(|s| s.id);

    let (mut newer, _) = model_with(&["a", "b"]);
    view.render(&newer);
    switched(&mut newer);
    turn(&mut view, &mut newer);
    assert!(view.window().get_id_snack_shown(), "control: the newer one");
    assert!(
        kept_snack < newer.identities().switch_snackbar().map(|s| s.id),
        "control: the kept model's snackbar is older"
    );
    let heard = slots(&view);

    view.render(&kept);
    assert_eq!(slots(&view), heard, "the kept snackbar is not said again");
}

// --- A narrow window (360 px), the longest names ------------------------

/// A made-up name whose surname is one word of 35 letters,
/// longer than a 360 px row is wide at the list's text size.
fn long_name(tag: &str) -> String {
    format!("Annika Vastrikivimaanlahdenpohjoisrantalai{tag}")
}

/// [`held`] with every name and alias long, and unread and not-sent on
/// every row.
fn long_held(tags: &[&str]) -> Vec<HeldIdentity> {
    held(tags)
        .into_iter()
        .zip(tags)
        .map(|(h, tag)| HeldIdentity {
            card_name: Some(long_name(tag)),
            alias: format!("alias_of_the_identity_used_for_the_release_working_group_{tag}"),
            unread: 12,
            not_sent: true,
            ..h
        })
        .collect()
}

/// Every surface the identities draw, at 360 px in both directions, with
/// [`long_held`]'s names, shown at 360 px and at 1000 px then narrowed:
/// the chats bar's switch and the switcher over it, the as-line above the
/// composer and its Try again, Your identities, an identity's page and
/// its overflow menu, and the remove dialog naming the identity. Nothing
/// lies outside the window (`common::outside_the_window`). Before the fix
/// the switcher failed, its body 363 px in a 360 px window: a row's state
/// line names the identity, and the long surname was its least width.
/// Mutation (as run): `IdSwitcherRow`'s state Text without its
/// `min-width: 0px` fails it the same.
#[test]
fn the_identities_surfaces_stay_inside_a_narrow_window() {
    for rtl in [false, true] {
        for from in [360.0, 1000.0] {
            let at = |what: &str| format!("{what} from {from}, rtl {rtl}");
            let (mut model, conversation) = model_with(&["a", "b"]);
            let mut identities = long_held(&["a", "b"]);
            identities[1].state = IdentityState::NotHidden;
            hold(&mut model, identities);
            let mut view = view(from);
            view.window().set_rtl(rtl);
            turn(&mut view, &mut model);
            common::set_width(view.window(), 360.0);
            turn(&mut view, &mut model);
            assert!(view.window().get_id_switch().shown, "control: the switch");
            common::assert_inside(view.window(), 360.0, &at("Chats with the switch"));

            let switch = view.window().get_id_switch().accessible.to_string();
            one(&view, &switch).invoke_accessible_default_action();
            turn(&mut view, &mut model);
            assert!(
                view.window().get_id_switcher().open,
                "control: the switcher"
            );
            common::assert_inside(view.window(), 360.0, &at("the switcher"));
            press(&view, Key::Escape);
            turn(&mut view, &mut model);

            view.select(conversation.clone());
            turn(&mut view, &mut model);
            assert!(
                view.window().get_id_composer().shown,
                "control: the as-line"
            );
            common::assert_inside(view.window(), 360.0, &at("the as-line"));
            let mut identities = long_held(&["a", "b"]);
            identities[0].state = IdentityState::NotHidden;
            hold(&mut model, identities);
            turn(&mut view, &mut model);
            assert!(
                !view.window().get_id_composer().try_again.is_empty(),
                "control: Try again on the line"
            );
            common::assert_inside(view.window(), 360.0, &at("the as-line's Try again"));
        }

        for from in [360.0, 1000.0] {
            let at = |what: &str| format!("{what} from {from}, rtl {rtl}");
            let (mut model, _) = model_with(&["a", "b", "c"]);
            hold(&mut model, long_held(&["a", "b", "c"]));
            model.identities_mut().set_adds(true);
            model.identities_mut().set_changes(true);
            let mut view = view(from);
            view.window().set_rtl(rtl);
            turn(&mut view, &mut model);
            model
                .identities_mut()
                .act(IdentityIntent::OpenIdentities, false);
            turn(&mut view, &mut model);
            turn(&mut view, &mut model);
            common::set_size(view.window(), 360.0, 2000.0);
            turn(&mut view, &mut model);
            assert!(list_drawn(&view), "control: Your identities");
            common::assert_inside(view.window(), 360.0, &at("Your identities"));

            model
                .identities_mut()
                .act(IdentityIntent::OpenRow(key("c")), false);
            turn(&mut view, &mut model);
            turn(&mut view, &mut model);
            settle_focus();
            assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);
            common::assert_inside(view.window(), 360.0, &at("an identity's page"));
            open_overflow(&view);
            common::assert_inside(view.window(), 360.0, &at("its overflow menu"));
            press(&view, Key::Escape);
            settle_focus();
            open_remove(&mut view, &mut model, "c");
            common::assert_inside(view.window(), 360.0, &at("the remove dialog"));
        }
    }
}

/// Cards §5.2, "When a snackbar goes while its Undo has focus", last
/// sentences, with message-swipe §11 item 21's row "the snackbar is swiped
/// away or replaced, focus on its Undo" (as at its 2 minutes): Make default
/// chosen on an identity's page, the person goes on into a conversation and
/// Keeps a message there, Tabs to that Keep's Undo, and the change then
/// ends. Its snackbar replaces the conversation's, and focus, which was on
/// the Undo that is gone, goes where the 2-minute row sends it: the first
/// control of the action's row, a kept row's bubble, `item:<handle>`
/// (not the title, which a change's own end sends focus to only from its
/// page). Controls: the Keep's snackbar and focus on its `undo` before
/// the end. Mutation: `render_snack` not queueing `Input::SnackClosed`
/// for the model's snackbar it replaces -- the swipe snackbar stays
/// drawn.
#[test]
fn a_changes_end_replacing_the_swipe_snackbar_under_its_undo_focuses_the_kept_row() {
    let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
    open_overflow(&view);
    one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    settle_focus();
    // Leave the page for Chats and open the conversation, the change's
    // answer not yet told.
    let conversation = model.conversations().first().expect("one").key.clone();
    view.show_chats();
    turn(&mut view, &mut model);
    view.select(conversation.clone());
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(view.window().get_cards_page(), CardsPage::None, "Chats");
    let handle = view
        .window()
        .get_messages()
        .row_data(0)
        .expect("a row")
        .handle;
    let item = model.messages(&conversation)[0].key;
    model.kept(item, RowId::from_stored(700));
    turn(&mut view, &mut model);
    settle_focus();
    assert!(model.snackbar().is_some(), "control: the Keep's snackbar");
    assert!(view.window().get_snack_shown(), "control: drawn");
    tab_to(&view, "undo", 12);
    assert_eq!(focus_id(&view), "undo", "control: focus on the Undo");

    let mut identities = held(&["a", "b"]);
    identities[0].is_default = false;
    identities[1].is_default = true;
    hold(&mut model, identities);
    model
        .identities_mut()
        .default_ended(&key("b"), interweave_human_ui_model::DefaultEnding::Done);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    settle_focus();
    assert!(view.window().get_id_snack_shown(), "the change's snackbar");
    assert!(
        !view.window().get_id_snack_on_cards(),
        "on Chats' pane, not a page"
    );
    assert!(model.snackbar().is_none(), "model's snackbar closed");
    assert!(!view.window().get_snack_shown(), "and not drawn");
    assert_eq!(focus_id(&view), format!("item:{handle}"));
}

/// The menu opened by the button while `tag`'s change runs, when the
/// button is named `IdentityChanging`.
fn open_overflow_running(view: &View, tag: &str) {
    let changing = en(UiText::IdentityChanging).replace("{identity}", &name(tag));
    one(view, &changing).invoke_accessible_default_action();
    elapse(5);
    elapse(5);
    assert!(view.window().get_own_menu_open(), "the menu opened");
}

/// Turn on chosen on `a`'s page (off, behind `b`), then its menu opened
/// again from the button while the change runs, focus inside it.
fn turn_on_running_with_the_menu_open() -> (View, UiModel, Clock) {
    let (mut view, mut model, clock) = turned_off();
    open_overflow(&view);
    one(&view, en(UiText::TurnOnIdentity)).invoke_accessible_default_action();
    assert_eq!(
        turn(&mut view, &mut model),
        [IdentityIntent::TurnOn(key("a"))]
    );
    settle_focus();
    // The Undo of the Turn off is held; the button opens its menu still.
    open_overflow_running(&view, "a");
    settle_focus();
    assert!(
        focus_id(&view).starts_with("own-") && focus_id(&view) != "own-options",
        "control: focus in the menu: {}",
        focus_id(&view)
    );
    (view, model, clock)
}

/// Cards §5.2, "While a change runs", the focus table's "a change
/// refused" and "Turn on ... while it runs" rows: a Turn on that ends
/// (done or refused) with its menu open and focus in it closes the menu
/// though the button stays, and focus goes to the button. Mutation: the
/// view's close of the menu dropped. The Turn off's Undo is held here, so
/// the model's ask kept to ends that leave the button gone or an Undo
/// held still asks; that mutation is
/// `a_refused_make_default_closes_an_open_menu_and_other_focus_stays`'s.
#[test]
fn a_change_ending_with_its_menu_open_closes_it_and_focuses_the_button() {
    for ending in [
        interweave_human_ui_model::DefaultEnding::Done,
        interweave_human_ui_model::DefaultEnding::Refused,
    ] {
        let (mut view, mut model, _clock) = turn_on_running_with_the_menu_open();
        let off: &[&str] = match ending {
            interweave_human_ui_model::DefaultEnding::Done => &[],
            _ => &["a"],
        };
        model
            .identities_mut()
            .profile_told(facts_of(&["a", "b"], off, "b"))
            .expect("told");
        model
            .identities_mut()
            .enabled_ended(&key("a"), true, ending);
        turn(&mut view, &mut model);
        settle_focus();
        assert!(view.window().get_own_overflow_shown(), "{ending:?}: button");
        assert!(!view.window().get_own_menu_open(), "{ending:?}: closed");
        assert_eq!(focus_id(&view), "own-options", "{ending:?}: the button");
    }
}

/// Cards §5.2 and identities F31, a Make default ending done with the
/// menu open: the page is left with no item, so no button is drawn, the
/// menu closes and focus goes to the page's title. It pins the outcome,
/// not one arm: app.slint's `changed own-overflow-shown` handler (F28)
/// closes the menu and moves focus to the title on its own when the
/// button goes, so a mutation of `page_focus`'s button-gone arm alone
/// leaves it passing.
#[test]
fn make_default_ending_with_its_menu_open_closes_it_and_focuses_the_title() {
    let (mut view, mut model) = paged(&["a", "b"], "b", 1000.0);
    open_overflow(&view);
    one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    settle_focus();
    open_overflow_running(&view, "b");
    settle_focus();
    let mut identities = held(&["a", "b"]);
    identities[0].is_default = false;
    identities[1].is_default = true;
    hold(&mut model, identities);
    model
        .identities_mut()
        .default_ended(&key("b"), interweave_human_ui_model::DefaultEnding::Done);
    turn(&mut view, &mut model);
    settle_focus();
    assert!(!view.window().get_own_overflow_shown(), "no button");
    assert!(!view.window().get_own_menu_open(), "closed");
    assert_eq!(focus_id(&view), "cards-title", "the page's title");
}

/// Cards §5.2, "a change refused" with the menu open, three held, the
/// button staying: the menu closes, focus on the button. And focus
/// elsewhere (the page's title, menu closed) stays where it is at the
/// end. Mutations: the close dropped; the focus arm matching any focus.
#[test]
fn a_refused_make_default_closes_an_open_menu_and_other_focus_stays() {
    for elsewhere in [false, true] {
        let (mut view, mut model) = paged(&["a", "b", "c"], "c", 1000.0);
        open_overflow(&view);
        one(&view, en(UiText::MakeDefault)).invoke_accessible_default_action();
        turn(&mut view, &mut model);
        settle_focus();
        if elsewhere {
            tab_to(&view, "cards-title", 40);
            settle_focus();
            assert!(!view.window().get_own_menu_open());
        } else {
            open_overflow_running(&view, "c");
            settle_focus();
        }
        // Refused changes nothing: `c` keeps its Make default, its button.
        model
            .identities_mut()
            .default_ended(&key("c"), interweave_human_ui_model::DefaultEnding::Refused);
        turn(&mut view, &mut model);
        settle_focus();
        assert!(view.window().get_own_overflow_shown(), "the button stays");
        assert!(!view.window().get_own_menu_open(), "closed");
        let want = if elsewhere {
            "cards-title"
        } else {
            "own-options"
        };
        assert_eq!(focus_id(&view), want, "elsewhere {elsewhere}");
    }
}

// --- Where the switch's snackbar shows, and when it closes ---------------
//
// Cards §5.7.3's paragraph of that name, and §5.2's "When a snackbar goes
// while its Undo has focus" for Switch back (§9's rows "a conversation,
// Contacts, Trust, Your identities or a page opened over Chats on a
// narrow layout while the switch's snackbar shows" and "a switch's
// snackbar goes while focus is on Switch back"). NOT proved here: the
// rendered window (the desktop end-to-end cases), and the real root's
// models per identity, which app-core's model side holds.

/// Two held, `a` in front, then a switch to `b` from the switcher in a
/// window `width` wide on Chats: its snackbar shows, by its id.
fn switched_on(width: f32) -> (View, UiModel, ConversationKey, u64) {
    let (mut model, conversation) = model_with(&["a", "b"]);
    let mut view = view(width);
    turn(&mut view, &mut model);
    one(&view, &switch_label("a")).invoke_accessible_default_action();
    turn(&mut view, &mut model);
    one(&view, "Name b").invoke_accessible_default_action();
    turn(&mut view, &mut model);
    assert!(view.window().get_id_snack_shown(), "control: it shows");
    assert_eq!(model.identities().front(), Some(&key("b")));
    let id = u64::try_from(view.window().get_id_snack_id()).expect("an id");
    (view, model, conversation, id)
}

/// An item of the app options' menu, chosen.
fn from_options(view: &View, item: &str) {
    one(view, &view.window().get_app_options_label()).invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    one(view, item).invoke_accessible_default_action();
}

/// Whether the switch's snackbar is anywhere: in the model, drawn, or a
/// Switch back in the window.
fn switch_snack_anywhere(view: &View, model: &UiModel) -> bool {
    model.identities().switch_snackbar().is_some()
        || view.window().get_id_snack_shown()
        || !labelled(view, "Switch back").is_empty()
}

/// Each way of covering Chats on a narrow window closes the switch's
/// snackbar in the model, by its own close, which is no going; Back to
/// Chats shows none, and Tab reaches no Switch back. Mutations: the
/// `chats-shown` handler dropped (the snackbar kept in the model and drawn
/// again on Back); `SnackbarLeft` marking a going.
#[test]
fn chats_covered_on_a_narrow_window_closes_the_switch_snackbar() {
    type Cover = fn(&mut View, &ConversationKey);
    let ways: [(&str, Cover); 5] = [
        ("a conversation", |view, conversation| {
            view.select(conversation.clone());
        }),
        ("Contacts", |view, _| {
            from_options(view, en(UiText::ContactsTitle));
        }),
        ("Trust", |view, _| {
            let trust = view.window().get_trust_heading().to_string();
            from_options(view, &trust);
        }),
        ("Peers", |view, _| {
            let peers = view.window().get_peers_title().to_string();
            from_options(view, &peers);
        }),
        ("Your identities", |view, _| {
            from_options(view, en(UiText::IdentitiesTitle));
        }),
    ];
    for (way, cover) in ways {
        let (mut view, mut model, conversation, id) = switched_on(390.0);
        cover(&mut view, &conversation);
        let mut taken = turn(&mut view, &mut model);
        taken.extend(turn(&mut view, &mut model));
        assert!(
            !view.window().get_chats_shown(),
            "control, {way}: Chats is covered"
        );
        assert!(
            taken.contains(&IdentityIntent::SnackbarLeft(id)),
            "{way}: closed by Chats left: {taken:?}"
        );
        assert!(
            !taken.contains(&IdentityIntent::SnackbarClosed(id)),
            "{way}: no going: {taken:?}"
        );
        assert_eq!(model.identities().switch_snackbar(), None, "{way}");
        assert_eq!(model.identities().switch_went(), None, "{way}");
        assert!(view.window().invoke_handle_back(), "{way}: Back is taken");
        turn(&mut view, &mut model);
        turn(&mut view, &mut model);
        assert!(view.window().get_chats_shown(), "control, {way}: Chats");
        assert!(
            !switch_snack_anywhere(&view, &model),
            "{way}: none on Chats again"
        );
        let passed = (0..30)
            .map(|_| {
                press(&view, Key::Tab);
                focus_id(&view)
            })
            .collect::<Vec<_>>();
        assert!(
            !passed.iter().any(|k| k == "identity-switch-back"),
            "{way}: Tab reaches no Switch back: {passed:?}"
        );
        assert_eq!(model.identities().front(), Some(&key("b")), "{way}");
    }
}

/// The view's own half alone: Chats covered and shown again before the
/// root takes the close draws no Switch back while the close waits.
/// Mutation: the window not hidden at the handler (the snackbar drawn
/// again on Back, its close still queued).
#[test]
fn chats_shown_again_before_the_root_takes_the_close_draws_no_switch_back() {
    let (mut view, mut model, conversation, id) = switched_on(390.0);
    view.select(conversation);
    slint::platform::update_timers_and_animations();
    assert!(view.window().invoke_handle_back(), "Back is taken");
    slint::platform::update_timers_and_animations();
    assert!(view.window().get_chats_shown(), "control: Chats again");
    assert!(!view.window().get_id_snack_shown(), "not drawn");
    let mut taken = turn(&mut view, &mut model);
    taken.extend(turn(&mut view, &mut model));
    assert!(
        taken.contains(&IdentityIntent::SnackbarLeft(id)),
        "{taken:?}"
    );
    assert!(!switch_snack_anywhere(&view, &model));
}

/// A switch's snackbar that comes up while Chats is covered -- here a
/// switch the model makes under an open conversation on a narrow window,
/// which the root's own switch never leaves open -- is closed by the
/// render, not drawn and not announced. Mutation: the render's
/// `chats-shown` check dropped (it waits hidden, and Back shows it).
#[test]
fn a_switch_snackbar_up_while_chats_is_covered_is_closed_not_drawn() {
    let (mut model, conversation) = model_with(&["a", "b"]);
    let mut view = view(390.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    assert!(!view.window().get_chats_shown(), "control: covered");
    model
        .identities_mut()
        .act(IdentityIntent::OpenSwitcher, false);
    let outcome = model
        .identities_mut()
        .act(IdentityIntent::Choose(key("b")), false);
    assert!(matches!(outcome, FrontOutcome::Switched(_)), "{outcome:?}");
    let id = model.identities().switch_snackbar().map(|s| s.id);
    let mut taken = turn(&mut view, &mut model);
    taken.extend(turn(&mut view, &mut model));
    assert_eq!(
        taken,
        id.map(IdentityIntent::SnackbarLeft)
            .into_iter()
            .collect::<Vec<_>>()
    );
    let said = format!("You are now using {}", name("b"));
    let announced = [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ];
    assert!(!announced.contains(&said), "not announced: {announced:?}");
    assert!(view.window().invoke_handle_back(), "Back is taken");
    turn(&mut view, &mut model);
    assert!(!switch_snack_anywhere(&view, &model), "none on Chats");
}

/// A sheet or a menu over Chats leaves the switch's snackbar up, on a
/// narrow window and a wide one; on a wide window a conversation and
/// Contacts in the second pane leave it up too, since Chats is still
/// shown beside them. Mutation: `chats-shown` read as `list-shown` alone.
#[test]
fn a_sheet_a_menu_or_the_wide_second_pane_leave_the_switch_snackbar_up() {
    for width in [390.0, 1000.0] {
        let (mut view, mut model, _, id) = switched_on(width);
        // The switcher, a sheet over Chats, opened and closed.
        model
            .identities_mut()
            .act(IdentityIntent::OpenSwitcher, false);
        turn(&mut view, &mut model);
        assert!(view.window().get_id_switcher().open, "control: the sheet");
        model
            .identities_mut()
            .act(IdentityIntent::CloseSwitcher, false);
        turn(&mut view, &mut model);
        // The app options' menu, opened and closed.
        one(&view, &view.window().get_app_options_label()).invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        press(&view, Key::Escape);
        turn(&mut view, &mut model);
        turn(&mut view, &mut model);
        assert_eq!(
            model.identities().switch_snackbar().map(|s| s.id),
            Some(id),
            "{width}: up"
        );
        assert!(view.window().get_id_snack_shown(), "{width}: drawn");
    }
    let (mut view, mut model, conversation, id) = switched_on(1000.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert!(view.window().get_pane_shown(), "control: the conversation");
    from_options(&view, en(UiText::ContactsTitle));
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert_eq!(view.window().get_cards_page(), CardsPage::Contacts);
    assert_eq!(
        model.identities().switch_snackbar().map(|s| s.id),
        Some(id),
        "up beside the pane"
    );
    assert!(view.window().get_id_snack_shown(), "drawn beside the pane");
}

/// A wide window made narrow while its second pane holds a conversation
/// closes the switch's snackbar, and made wide again does not bring it
/// back; made narrow with nothing in the pane, it stays, and wide again
/// it stays. Mutation: the `chats-shown` handler dropped (no input is
/// queued by a resize, so nothing else closes it).
#[test]
fn a_wide_window_made_narrow_over_a_held_pane_closes_the_switch_snackbar() {
    let (mut view, mut model, conversation, id) = switched_on(1000.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    assert!(view.window().get_id_snack_shown(), "control: beside it");
    resize(&view, 390.0);
    // No render: a resize queues no input, so a root renders nothing for
    // it, and the window's own handler is what closes it.
    slint::platform::update_timers_and_animations();
    let taken = view.take_identity_intents();
    assert_eq!(taken, [IdentityIntent::SnackbarLeft(id)], "at the resize");
    assert!(
        !view.window().get_id_snack_shown(),
        "off the window at once"
    );
    for intent in taken {
        model.identities_mut().act(intent, false);
    }
    turn(&mut view, &mut model);
    assert_eq!(model.identities().switch_snackbar(), None);
    resize(&view, 1000.0);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert!(view.window().get_chats_shown(), "control: Chats again");
    assert!(!switch_snack_anywhere(&view, &model), "not back");

    // The control: nothing in the pane, so narrow shows Chats.
    let (mut view, mut model, _, id) = switched_on(1000.0);
    resize(&view, 390.0);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert_eq!(model.identities().switch_snackbar().map(|s| s.id), Some(id));
    assert!(view.window().get_id_snack_shown(), "narrow on Chats");
    resize(&view, 1000.0);
    turn(&mut view, &mut model);
    assert!(view.window().get_id_snack_shown(), "wide again");
}

/// On a wide window with a conversation in the second pane, the list
/// stepping aside while the keyboard is up closes the switch's snackbar,
/// focus staying in the composer, and the list coming back with the
/// keyboard's close brings no snackbar back; the keyboard up with room
/// enough for the list to stay leaves the snackbar up. The keyboard is
/// stood in for by the height it covers. Mutation: `chats-shown` without
/// its `list-aside` term (the snackbar hidden with the list, and drawn
/// again when the keyboard closes).
#[test]
fn the_list_stepping_aside_while_typing_closes_the_switch_snackbar() {
    // The control: 100 px covered leaves room for the list beside it.
    let (mut view, mut model, conversation, id) = switched_on(1000.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    view.window().set_keyboard_overlap(100.0);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert!(!view.window().get_list_aside(), "control: the list stays");
    assert_eq!(model.identities().switch_snackbar().map(|s| s.id), Some(id));
    assert!(view.window().get_id_snack_shown(), "up beside the list");
    view.window().set_keyboard_overlap(0.0);
    turn(&mut view, &mut model);

    // 600 px covered: 200 px above the keyboard, the list steps aside.
    let (mut view, mut model, conversation, id) = switched_on(1000.0);
    view.select(conversation);
    turn(&mut view, &mut model);
    // Focus into the composer, as the tap that raises the keyboard puts it.
    for _ in 0..40 {
        if focus_id(&view) == "composer" {
            break;
        }
        press(&view, Key::Tab);
    }
    assert_eq!(focus_id(&view), "composer", "control: in the composer");
    view.window().set_keyboard_overlap(600.0);
    // No render: the keyboard queues no input, so a root renders nothing
    // for it, and the window's own handler is what closes it.
    slint::platform::update_timers_and_animations();
    assert!(view.window().get_list_aside(), "control: the list aside");
    let taken = view.take_identity_intents();
    assert_eq!(
        taken,
        [IdentityIntent::SnackbarLeft(id)],
        "as it steps aside"
    );
    assert!(
        !view.window().get_id_snack_shown(),
        "off the window at once"
    );
    for intent in taken {
        model.identities_mut().act(intent, false);
    }
    turn(&mut view, &mut model);
    assert_eq!(model.identities().switch_snackbar(), None);
    assert_eq!(model.identities().switch_went(), None, "no going");
    assert_eq!(focus_id(&view), "composer", "focus stays in the composer");
    view.window().set_keyboard_overlap(0.0);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    assert!(view.window().get_chats_shown(), "control: the list is back");
    assert!(!switch_snack_anywhere(&view, &model), "not back");
    assert_eq!(model.identities().front(), Some(&key("b")));
}

/// Cards §5.2 for Switch back, its first keyboard run, on a wide window
/// and a narrow one: Tab to Switch back and wait: at the snackbar's 2
/// minutes focus is on the switch. Mutation: the went arm dropped
/// (focus left on the key of a control gone).
#[test]
fn switch_back_gone_at_its_time_gives_focus_to_the_switch() {
    for width in [1000.0, 390.0] {
        // The view's clock in place before the snackbar's time starts.
        let (mut model, _) = model_with(&["a", "b"]);
        let mut view = view(width);
        let clock = clocked(&mut view);
        turn(&mut view, &mut model);
        one(&view, &switch_label("a")).invoke_accessible_default_action();
        turn(&mut view, &mut model);
        one(&view, "Name b").invoke_accessible_default_action();
        turn(&mut view, &mut model);
        let id = u64::try_from(view.window().get_id_snack_id()).expect("an id");
        settle_focus();
        assert_eq!(focus_id(&view), "identity-switch", "control: F3");
        tab_to(&view, "identity-switch-back", 30);
        let taken = wait(&mut view, &mut model, &clock, 125);
        assert_eq!(taken, [IdentityIntent::SnackbarClosed(id)], "{width}");
        turn(&mut view, &mut model);
        settle_focus();
        assert!(!view.window().get_id_snack_shown(), "{width}");
        assert_eq!(focus_id(&view), "identity-switch", "{width}: the switch");
    }
}

/// The same row's replaced run, with the end of a Make default chosen on
/// `c`'s page before the person went back to Chats and switched: its
/// snackbar takes the switch's place, and focus on Switch back goes to
/// the switch, not to the new snackbar's action (drawn in the same place
/// on Chats); with focus elsewhere it stays. Mutations: the went arm
/// dropped; its focus check dropped (focus taken from the title).
#[test]
fn switch_back_replaced_by_a_changes_end_gives_focus_to_the_switch() {
    for on_it in [true, false] {
        let (mut model, _) = model_with(&["a", "b", "c"]);
        model.identities_mut().set_changes(true);
        let mut view = view(1000.0);
        turn(&mut view, &mut model);
        for intent in [
            IdentityIntent::OpenIdentities,
            IdentityIntent::OpenRow(key("c")),
            IdentityIntent::MakeDefault(key("c")),
            IdentityIntent::ClosePage,
            IdentityIntent::CloseIdentities,
        ] {
            model.identities_mut().act(intent, false);
            turn(&mut view, &mut model);
        }
        assert_eq!(view.window().get_cards_page(), CardsPage::None);
        model
            .identities_mut()
            .act(IdentityIntent::OpenSwitcher, false);
        model
            .identities_mut()
            .act(IdentityIntent::Choose(key("b")), false);
        turn(&mut view, &mut model);
        settle_focus();
        if on_it {
            tab_to(&view, "identity-switch-back", 30);
        } else {
            view.window().set_focus_id("heading".into());
        }
        assert!(
            model.identities().switch_snackbar().is_some(),
            "control: up"
        );
        let mut identities = held(&["a", "b", "c"]);
        identities[0].is_default = false;
        identities[2].is_default = true;
        hold(&mut model, identities);
        model
            .identities_mut()
            .default_ended(&key("c"), interweave_human_ui_model::DefaultEnding::Done);
        assert!(
            model.identities().change_snackbar().is_some(),
            "control: the end's in its place"
        );
        turn(&mut view, &mut model);
        settle_focus();
        let want = if on_it { "identity-switch" } else { "heading" };
        assert_eq!(focus_id(&view), want, "on Switch back {on_it}");
    }
}

/// Leaving Chats with focus on Switch back closes the snackbar without
/// a going: focus is where the way of leaving puts it, not the switch.
/// Mutation: `SnackbarLeft` marking a going.
#[test]
fn leaving_chats_from_switch_back_does_not_send_focus_to_the_switch() {
    let (mut view, mut model, conversation, _) = switched_on(390.0);
    settle_focus();
    tab_to(&view, "identity-switch-back", 30);
    view.select(conversation);
    turn(&mut view, &mut model);
    turn(&mut view, &mut model);
    settle_focus();
    assert_eq!(model.identities().switch_snackbar(), None);
    assert_eq!(model.identities().switch_went(), None);
    assert_ne!(focus_id(&view), "identity-switch");
}
