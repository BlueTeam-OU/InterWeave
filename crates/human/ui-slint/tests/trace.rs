// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The debug build's trace (`src/trace.rs`), from the window a person
//! steps through: Peers, Show holding this device's addresses and
//! `PeerId`, an add of another peer's address, its trust block and its
//! Trust answered, with a contact's name on the row. What the trace
//! says is checked against everything those pages held: kinds only.

#![allow(clippy::expect_used, clippy::panic)]

mod common;

use interweave_test_support::endpoint_keys::endpoint_id;
use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use interweave_human_client_api::{
    AddressAnswer, AddressList, AddressOrigin, AddressOutcome, AddressRefused, PeerAddress,
    ShowAddresses, TrustList, TrustRow,
};
use interweave_human_ui_model::{
    ContactView, Intent, RouteView, RuntimeHost, TrustChange, UiModel, UiText, placeholder_en,
    short_peer,
};
use interweave_human_ui_slint::{View, ViewEvent};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::TransportIdentity;
use slint::ComponentHandle as _;

fn peer() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer")
}

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

fn press(view: &View, label: &str) {
    // Not the announcement slots, which carry what is said.
    let found: Vec<ElementHandle> = ElementHandle::find_by_accessible_label(view.window(), label)
        .filter(|e| {
            !e.id()
                .is_some_and(|id| id.ends_with("announce-a") || id.ends_with("announce-b"))
        })
        .collect();
    assert!(!found.is_empty(), "a control labelled {label:?}");
    found[0].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

/// The root's loop: take, apply, take again, until empty.
fn intents(view: &mut View, model: &mut UiModel) -> Vec<Intent> {
    let mut out = Vec::new();
    loop {
        let events = view.take_events(model);
        if events.is_empty() {
            view.render(model);
            slint::platform::update_timers_and_animations();
            return out;
        }
        for event in events {
            match event {
                ViewEvent::Intent(intent) => out.push(intent),
                ViewEvent::DraftChanged { key, draft } => model.draft_changed(key, draft),
                ViewEvent::Trust(input) => out.extend(model.trust_settings_mut().input(input)),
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
        view.render(model);
    }
}

#[test]
fn a_trace_carries_no_address_peer_or_name() {
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let mut model = UiModel::new();
    let (me, them, known) = (peer(), peer(), peer());
    let my_lines = vec![
        format!("/ip4/203.0.113.9/tcp/4001/p2p/{}", me.as_str()),
        format!("/ip4/192.168.1.20/tcp/4001/p2p/{}", me.as_str()),
    ];
    let theirs = format!("/ip4/192.168.1.30/tcp/4001/p2p/{}", them.as_str());
    let known_at = format!("/ip4/192.168.1.40/tcp/4001/p2p/{}", known.as_str());
    model.contacts_listed(vec![ContactView {
        contact_id: "1".to_owned(),
        name: "Smith, John".to_owned(),
        name_from_card: true,
        name_at: None,
        photo_from_card: None,
        photo_at: None,
        photo: None,
        routes: vec![RouteView {
            peer: known.clone(),
            endpoint: endpoint_id("home"),
            fingerprint: None,
        }],
    }]);
    view.render(&model);

    // Peers, with a known peer's row.
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::PeersTitle));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ReadTrust, Intent::ReadAddresses]
    );
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: vec![TrustRow::added_here(known.clone())],
    }));
    model.addresses_read(Ok(AddressList {
        addresses: vec![PeerAddress {
            address: known_at.clone(),
            peer: Some(known.clone()),
            origin: AddressOrigin::AddedHere,
            dialled: true,
        }],
    }));
    view.render(&model);

    // Show, holding this device's addresses and PeerId; then back.
    press(&view, text(UiText::ShowMyAddress));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ReadOwnAddresses]
    );
    model.own_addresses_read(Ok(ShowAddresses {
        peer: me.clone(),
        addresses: my_lines.clone(),
        truncated: false,
    }));
    view.render(&model);
    slint::platform::update_timers_and_animations();
    view.leave_show();
    let _ = intents(&mut view, &mut model);

    // An add of the other peer's address, its block, and Trust answered.
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    view.window().invoke_address_edited(theirs.clone().into());
    press(&view, text(UiText::AddAction));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::AddAddresses(vec![theirs.clone()])]
    );
    model.addresses_added(
        std::slice::from_ref(&theirs),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(them.clone()),
            },
            list: Ok(AddressList {
                addresses: vec![PeerAddress {
                    address: theirs.clone(),
                    peer: Some(them.clone()),
                    origin: AddressOrigin::AddedHere,
                    dialled: true,
                }],
            }),
        }),
    );
    view.render(&model);
    press(&view, text(UiText::TrustThisPeer));
    let change = TrustChange {
        peer: them.clone(),
        allowed: true,
    };
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::SetTrust(change.clone())]
    );
    model.trust_settings_mut().set(
        change,
        Ok(TrustList {
            local_peer: Some(me.clone()),
            allowed: vec![
                TrustRow::added_here(known.clone()),
                TrustRow::added_here(them.clone()),
            ],
        }),
    );
    view.render(&model);
    slint::platform::update_timers_and_animations();

    let said = said.borrow();
    let mut held: Vec<String> = vec![
        "Smith, John".to_owned(),
        "Smith".to_owned(),
        "John".to_owned(),
    ];
    for p in [&me, &them, &known] {
        held.push(p.as_str().to_owned());
        held.push(short_peer(p.as_str()));
    }
    held.extend(my_lines);
    held.extend([theirs, known_at]);
    held.extend(["203.0.113.9", "192.168.1.", "4001"].map(str::to_owned));
    for line in said.iter() {
        assert!(line.starts_with("ui-trace "), "{line}");
        for h in &held {
            assert!(!line.contains(h.as_str()), "{line:?} carries {h:?}");
        }
    }
    // And the trace was live through every page: the control for the
    // absence above.
    for expected in [
        "ui-trace page=peers",
        "ui-trace show=shown",
        "ui-trace show=closed",
        "ui-trace page=peers-add",
        "ui-trace add=added lines=1",
        "ui-trace page=peers-add-trust",
    ] {
        assert!(
            said.iter().any(|l| l == expected),
            "{expected:?} in {said:#?}"
        );
    }
    assert!(
        said.iter()
            .any(|l| l.starts_with("ui-trace block:") && l.ends_with("=trusted")),
        "the block's Trust answered, in {said:#?}"
    );
    assert!(
        said.iter().any(|l| l.starts_with("ui-trace focus=")),
        "focus reported, in {said:#?}"
    );
}

/// An owed start says `connect=owed` on Chats until both reads answer,
/// then `connect=open` with Connect's page: the line a driver waits for
/// before it judges where the app settled. A start that owes nothing
/// says `connect=not-owed` from its first render.
#[test]
fn the_trace_says_where_the_start_stands_on_connect() {
    i_slint_backend_testing::init_no_event_loop();
    let trace = |view: &mut View| {
        let said = Rc::new(RefCell::new(Vec::<String>::new()));
        let to = Rc::clone(&said);
        view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
        said
    };
    let me = peer();

    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let said = trace(&mut view);
    let mut model = UiModel::new();
    model.connect_owed();
    view.render(&model);
    assert!(said.borrow().contains(&"ui-trace connect=owed".to_owned()));
    assert!(
        said.borrow()
            .contains(&"ui-trace page=conversations".to_owned())
    );
    let first = said.borrow().len();
    assert_eq!(model.read_addresses(), Some(Intent::ReadAddresses));
    assert_eq!(model.trust_settings_mut().opened(), Some(Intent::ReadTrust));
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: Vec::new(),
    }));
    model.addresses_read(Ok(AddressList::default()));
    assert!(model.connect_turn().is_some());
    view.render(&model);
    let after = said.borrow()[first..].to_vec();
    assert!(
        after.contains(&"ui-trace connect=open".to_owned()),
        "{after:?}"
    );
    assert!(
        after.contains(&"ui-trace page=connect".to_owned()),
        "{after:?}"
    );

    let mut quiet = View::new(RuntimeHost::Embedded).expect("a window");
    quiet.window().show().expect("shown");
    let said = trace(&mut quiet);
    quiet.render(&UiModel::new());
    assert!(
        said.borrow()
            .contains(&"ui-trace connect=not-owed".to_owned())
    );
}

fn tab(view: &View) {
    use slint::platform::{Key, WindowEvent};
    let key: slint::SharedString = Key::Tab.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text: key });
}

/// Show my phrase as a driver steps it: Settings' Show recovery phrase
/// reached by TAB says its focus key, the screens over the window say
/// theirs as the root names them, and the key waiting for the person is
/// said as offline with its notice until it is unlocked.
#[test]
fn the_trace_says_the_identity_flow_and_the_locked_state() {
    use interweave_human_ui_model::ScreenId;
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let mut model = UiModel::new();
    model.authentication_needed(true);
    view.render(&model);
    for expected in [
        "ui-trace connectivity=offline",
        "ui-trace notice=authentication-needed",
    ] {
        assert!(
            said.borrow().iter().any(|l| l == expected),
            "{expected:?} in {:#?}",
            said.borrow()
        );
    }
    let first = said.borrow().len();
    model.authentication_needed(false);
    view.render(&model);
    // A model whose session never opened is still re-opening: the
    // notice the unlock leaves is the session's own.
    assert_eq!(
        said.borrow()[first..],
        [
            "ui-trace connectivity=unknown",
            "ui-trace notice=reconnecting"
        ]
    );

    view.offer_show_phrase(|| {});
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::TrustHeading));
    let _ = intents(&mut view, &mut model);
    // Bounded: Settings holds a few dozen stops at most.
    let reached = (0..64).any(|_| {
        tab(&view);
        said.borrow()
            .last()
            .is_some_and(|l| l == "ui-trace focus=show-phrase")
    });
    assert!(reached, "show-phrase by TAB in {:#?}", said.borrow());

    let first = said.borrow().len();
    for screen in [ScreenId::S1, ScreenId::S1, ScreenId::S2, ScreenId::Done] {
        view.trace_identity(Some(screen), None);
    }
    assert_eq!(
        said.borrow()[first..],
        [
            "ui-trace identity=s1",
            "ui-trace identity=s2",
            "ui-trace identity=closed",
        ]
    );
}

/// R1 and K1 with a restore are said to warn, from the pages the flow
/// hands the window, and R2 and K1 with nothing to restore are not: the
/// line TM-48's device case reads instead of the screen
/// (`tests/android-e2e/tests/identity_lines.rs`).
#[test]
fn the_trace_says_which_identity_page_carries_the_warning() {
    use interweave_human_ui_model::{IdentityFlow, RecoveryReason, ScreenId, Start};
    use interweave_human_ui_slint::{IdentityInput, apply_identity, identity_page};
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let mut say = |flow: &IdentityFlow| {
        let page = identity_page(flow);
        view.trace_identity(Some(flow.screen()), Some(&page));
    };

    let mut first_run = IdentityFlow::new(
        &["abandon"],
        interweave_profile_identity::FORMAT,
        Start::FirstRun { void_paper: false },
    );
    say(&first_run);
    let _ = apply_identity(&mut first_run, IdentityInput::Secondary);
    assert_eq!(first_run.screen(), ScreenId::R1);
    say(&first_run);
    let _ = apply_identity(&mut first_run, IdentityInput::Primary);
    assert_eq!(first_run.screen(), ScreenId::R2);
    say(&first_run);
    let recovery = |expected| {
        IdentityFlow::new(
            &["abandon"],
            interweave_profile_identity::FORMAT,
            Start::Recovery {
                reason: RecoveryReason::Key,
                expected,
                new_keys: false,
            },
        )
    };
    say(&recovery(Some(peer())));
    say(&recovery(None));
    assert_eq!(
        *said.borrow(),
        [
            "ui-trace identity=w",
            "ui-trace identity=r1",
            "ui-trace warns=active-elsewhere",
            "ui-trace identity=r2",
            "ui-trace warns=none",
            "ui-trace identity=k1",
            "ui-trace warns=active-elsewhere",
            "ui-trace warns=none",
        ]
    );
}

/// S1 from Settings, as a driver steps it: TAB reaches the primary
/// action, which says its focus key, and Enter on it is the primary --
/// the press that raises the phrase prompt. The keyboard cannot leave
/// the page for the window behind it on the way.
#[test]
fn the_identity_primary_is_reached_by_tab_and_pressed_by_enter() {
    use interweave_human_ui_model::{IdentityFlow, Start};
    use interweave_human_ui_slint::{IdentityInput, identity_page};
    use slint::platform::{Key, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let model = UiModel::new();
    view.render(&model);
    let inputs = Rc::new(RefCell::new(Vec::new()));
    let into = Rc::clone(&inputs);
    view.on_identity(move |input| into.borrow_mut().push(input));
    let flow = IdentityFlow::new(
        &["abandon"],
        interweave_profile_identity::FORMAT,
        Start::ShowPhrase,
    );
    view.show_identity(Some(identity_page(&flow)));
    slint::platform::update_timers_and_animations();
    let first = said.borrow().len();
    let reached = (0..16).any(|_| {
        tab(&view);
        said.borrow()
            .last()
            .is_some_and(|l| l == "ui-trace focus=identity-primary")
    });
    assert!(reached, "identity-primary by TAB in {:#?}", said.borrow());
    // Past the page's last stop, TAB comes round to its first again.
    for _ in 0..4 {
        tab(&view);
    }
    let lines = said.borrow()[first..].to_vec();
    for line in &lines {
        assert!(
            line.starts_with("ui-trace focus=identity-"),
            "focus left the page: {lines:#?}"
        );
    }
    while said.borrow().last().map(String::as_str) != Some("ui-trace focus=identity-primary") {
        tab(&view);
    }
    let key: slint::SharedString = Key::Return.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text: key });
    assert_eq!(*inputs.borrow(), [IdentityInput::Primary]);
}

/// A prompt answered says where focus stands once it settled: R's Try
/// again cancelled leaves focus where it was, and the trace states it
/// (j98, A15); granted, R goes with its button and the move to Chats'
/// heading is said once, with no statement after it (A14).
#[test]
fn a_prompt_answered_says_where_focus_stands() {
    use interweave_human_ui_model::{StoreRecovery, StoreScreen};
    use interweave_human_ui_slint::store_page;
    let settle = || {
        for _ in 0..3 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
            slint::platform::update_timers_and_animations();
        }
    };
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let model = UiModel::new();
    view.render(&model);
    view.show_identity(Some(store_page(&StoreRecovery::new(
        StoreScreen::Recovery,
        1,
    ))));
    slint::platform::update_timers_and_animations();
    let reached = (0..16).any(|_| {
        tab(&view);
        let _ =
            ElementHandle::find_by_accessible_label(view.window(), text(UiText::TryAgain)).count();
        said.borrow()
            .last()
            .is_some_and(|l| l == "ui-trace focus=identity-primary")
    });
    assert!(reached, "Try again by TAB in {:#?}", said.borrow());

    let first = said.borrow().len();
    settle();
    assert_eq!(said.borrow().len(), first, "control: nothing unasked");
    view.trace_focus_settled();
    settle();
    assert_eq!(
        said.borrow()[first..],
        ["ui-trace focus=identity-primary"],
        "cancelled: focus stays, and is said"
    );

    let first = said.borrow().len();
    view.trace_focus_settled();
    view.show_identity(None);
    view.render(&model);
    settle();
    assert_eq!(
        said.borrow()[first..],
        ["ui-trace focus=conversations-heading"],
        "granted: the move is said, once"
    );
}

/// A screen that comes without a focus move still has focus stated: a
/// conversation opened from Chats, and R rising over a start's refusal
/// (j98, 3b item 4), each once it settled. Mutation: without the
/// statements neither says a focus line.
#[test]
fn a_screen_change_says_where_focus_stands() {
    use interweave_human_ui_model::{ConversationKey, StoreRecovery, StoreScreen};
    use interweave_human_ui_slint::store_page;
    let settle = || {
        for _ in 0..3 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
            slint::platform::update_timers_and_animations();
        }
    };
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let mut model = UiModel::new();
    view.render(&model);
    settle();

    let first = said.borrow().len();
    view.select(ConversationKey::Direct {
        peer: peer(),
        endpoint: None,
    });
    let _ = intents(&mut view, &mut model);
    settle();
    let lines = said.borrow()[first..].to_vec();
    assert_eq!(
        lines.first().map(String::as_str),
        Some("ui-trace page=conversation")
    );
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.starts_with("ui-trace focus="))
            .count(),
        1,
        "the conversation's focus, once, in {lines:#?}"
    );

    let first = said.borrow().len();
    view.show_identity(Some(store_page(&StoreRecovery::new(
        StoreScreen::Recovery,
        1,
    ))));
    settle();
    let lines = said.borrow()[first..].to_vec();
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.starts_with("ui-trace focus="))
            .count(),
        1,
        "R's focus, once, in {lines:#?}"
    );
}

/// R raised by a refused start: the trace names its heading's own key,
/// which is what identity note section 10 item 15 reads, and nothing
/// else once it settled.
#[test]
fn a_raised_r_says_its_heading() {
    use interweave_human_ui_model::{StoreRecovery, StoreScreen};
    use interweave_human_ui_slint::store_page;
    let settle = || {
        for _ in 0..3 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
            slint::platform::update_timers_and_animations();
        }
    };
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let model = UiModel::new();
    view.render(&model);
    settle();

    let first = said.borrow().len();
    let r = store_page(&StoreRecovery::new(StoreScreen::Recovery, 1));
    let title = r.title.to_string();
    view.show_identity(Some(r));
    view.raise_identity_heading();
    // A headless window makes the heading, inside an `if`, only when the
    // tree is walked; a real one draws first.
    let _ = ElementHandle::find_by_accessible_label(view.window(), &title).count();
    settle();
    let focus: Vec<String> = said.borrow()[first..]
        .iter()
        .filter(|l| l.starts_with("ui-trace focus="))
        .cloned()
        .collect();
    assert!(
        !focus.is_empty() && focus.iter().all(|l| l == "ui-trace focus=r-heading"),
        "R's heading, and only it, in {:#?}",
        said.borrow()[first..].to_vec()
    );
}

/// Welcome's two actions: TAB steps through them in reading order and
/// round again, Shift+TAB back, and neither reaches the window behind.
#[test]
fn the_identity_page_keeps_tab_on_its_own_stops() {
    use interweave_human_ui_model::{IdentityFlow, Start};
    use interweave_human_ui_slint::identity_page;
    use slint::platform::{Key, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    view.render(&UiModel::new());
    let flow = IdentityFlow::new(
        &["abandon"],
        interweave_profile_identity::FORMAT,
        Start::FirstRun { void_paper: false },
    );
    view.show_identity(Some(identity_page(&flow)));
    slint::platform::update_timers_and_animations();
    let first = said.borrow().len();
    // Ctrl+Tab is no Tab of the page's (`FocusMode.navigates`), and draws
    // no ring; Tab draws it, the page having taken focus by a call.
    common::ctrl_tab(view.window().window());
    assert_eq!(said.borrow().len(), first, "Ctrl+Tab moves no focus");
    assert!(
        common::shown_ring(view.window()).is_none(),
        "control: no ring yet"
    );
    for _ in 0..3 {
        tab(&view);
    }
    assert!(
        common::shown_ring(view.window()).is_some(),
        "Tab draws the ring"
    );
    let key: slint::SharedString = Key::Backtab.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: key.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text: key });
    assert_eq!(
        said.borrow()[first..],
        [
            "ui-trace focus=identity-primary",
            "ui-trace focus=identity-secondary",
            "ui-trace focus=identity-primary",
            "ui-trace focus=identity-secondary",
        ]
    );
}

fn tap(view: &View, x: f32, y: f32) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let position = slint::LogicalPosition::new(x, y);
    let window = view.window().window();
    window.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
}

/// One word per letter but x, so the keypad has a disabled key; "act"
/// is a whole word that starts two more, so its chip leads a row of
/// three (design/2026-10-19-android-identity.md section 4).
const WORDS: &[&str] = &[
    "act", "action", "actor", "bean", "cabin", "dawn", "eagle", "fabric", "galaxy", "habit",
    "icon", "jacket", "kale", "label", "machine", "napkin", "oak", "paddle", "quarter", "rabbit",
    "saddle", "table", "ugly", "vacant", "wagon", "yard", "zebra", "zone",
];

/// The identity page as the root runs it: each input applied to the
/// flow and the page shown again, then two timer turns, as the app's
/// loop gives them.
struct Identity {
    view: View,
    flow: interweave_human_ui_model::IdentityFlow,
    said: Rc<RefCell<Vec<String>>>,
    queued: Rc<RefCell<Vec<interweave_human_ui_slint::IdentityInput>>>,
    applied: Vec<interweave_human_ui_slint::IdentityInput>,
}

impl Identity {
    fn new(flow: interweave_human_ui_model::IdentityFlow) -> Self {
        common::init_platform_once();
        let mut view = View::new(RuntimeHost::Embedded).expect("a window");
        view.window().show().expect("shown");
        let said = Rc::new(RefCell::new(Vec::<String>::new()));
        let to = Rc::clone(&said);
        view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
        view.render(&UiModel::new());
        let queued = Rc::new(RefCell::new(Vec::new()));
        let into = Rc::clone(&queued);
        view.on_identity(move |input| into.borrow_mut().push(input));
        let mut page = Self {
            view,
            flow,
            said,
            queued,
            applied: Vec::new(),
        };
        page.settle();
        page
    }

    /// R2, the restore's word entry, with nothing entered.
    fn at_r2() -> Self {
        use interweave_human_ui_model::{IdentityFlow, ScreenId, Start};
        use interweave_human_ui_slint::{IdentityInput, apply_identity};
        let mut flow = IdentityFlow::new(
            WORDS,
            interweave_profile_identity::FORMAT,
            Start::FirstRun { void_paper: false },
        );
        apply_identity(&mut flow, IdentityInput::Secondary);
        apply_identity(&mut flow, IdentityInput::Primary);
        assert_eq!(flow.screen(), ScreenId::R2, "control: at R2");
        Self::new(flow)
    }

    /// C3, checking positions 8 and 20 (galaxy, saddle) of WORDS' first
    /// 24, with nothing entered.
    fn at_c3() -> Self {
        use interweave_human_ui_model::{IdentityFlow, ScreenId, Start};
        use interweave_human_ui_slint::{IdentityInput, apply_identity};
        use interweave_transport_api::TransportIdentity;
        let mut flow = IdentityFlow::new(
            WORDS,
            interweave_profile_identity::FORMAT,
            Start::FirstRun { void_paper: false },
        );
        apply_identity(&mut flow, IdentityInput::Primary);
        let words: [&'static str; 24] = WORDS[..24].try_into().expect("24 words");
        let peer = TransportIdentity::parse("12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e")
            .expect("a PeerId");
        flow.created(words, peer, [8, 20]);
        // C2's words, its PeerId page, then C3.
        for _ in 0..3 {
            apply_identity(&mut flow, IdentityInput::Primary);
        }
        assert_eq!(flow.screen(), ScreenId::C3, "control: at C3");
        Self::new(flow)
    }

    fn settle(&mut self) {
        let queued: Vec<_> = self.queued.borrow_mut().drain(..).collect();
        for input in queued {
            self.applied.push(input.clone());
            interweave_human_ui_slint::apply_identity(&mut self.flow, input);
        }
        self.view
            .show_identity(Some(interweave_human_ui_slint::identity_page(&self.flow)));
        // A headless window makes an element inside an `if` only when
        // the tree is walked; a real one draws first.
        let _ = ElementHandle::find_by_accessible_label(self.view.window(), "q").count();
        for _ in 0..2 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
            slint::platform::update_timers_and_animations();
        }
    }

    fn key(&mut self, key: impl Into<slint::SharedString>) {
        use slint::platform::WindowEvent;
        let text = key.into();
        let window = self.view.window().window();
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
        self.settle();
    }

    /// Keys dispatched in one batch, before the inputs they queued are
    /// applied: as an event loop that drains every pending input event
    /// before its timers run hands them over.
    fn burst(&mut self, keys: &[slint::SharedString]) {
        use slint::platform::WindowEvent;
        let window = self.view.window().window();
        for text in keys {
            window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            window.dispatch_event(WindowEvent::KeyReleased { text: text.clone() });
        }
        self.settle();
    }

    fn tab(&mut self) {
        self.key(slint::platform::Key::Tab);
    }

    fn backtab(&mut self) {
        self.key(slint::platform::Key::Backtab);
    }

    /// Tab with Shift held, as a hardware keyboard may send Shift+Tab.
    fn shift_tab(&mut self) {
        use slint::platform::{Key, WindowEvent};
        let (shift, tab): (slint::SharedString, slint::SharedString) =
            (Key::Shift.into(), Key::Tab.into());
        let window = self.view.window().window();
        window.dispatch_event(WindowEvent::KeyPressed {
            text: shift.clone(),
        });
        window.dispatch_event(WindowEvent::KeyPressed { text: tab.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text: tab });
        window.dispatch_event(WindowEvent::KeyReleased { text: shift });
        self.settle();
    }

    fn enter(&mut self) {
        self.key(slint::platform::Key::Return);
    }

    fn last(&self) -> String {
        self.said.borrow().last().cloned().unwrap_or_default()
    }

    /// The word the restore holds at `position`.
    fn word(&self, position: usize) -> Option<&'static str> {
        self.flow.entry().and_then(|entry| entry.word(position))
    }

    /// The letters typed at the position being entered.
    fn typed(&self) -> String {
        self.flow
            .picker()
            .map(|picker| picker.typed().to_owned())
            .unwrap_or_default()
    }

    /// What the page's controls did since the last call.
    fn take(&mut self) -> Vec<interweave_human_ui_slint::IdentityInput> {
        std::mem::take(&mut self.applied)
    }
}

/// R2 by keyboard alone (design section 8): TAB reaches every grid
/// position, then every key of the keypad in its reading order, a
/// disabled one too, then the actions, and comes round; Enter presses
/// the focused key and focus stays on it while the page is rebuilt.
#[test]
fn r2_reaches_every_position_and_key_by_tab_in_reading_order() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    // R2 opens on the first key; back round to the primary, the last.
    for _ in 0..26 {
        page.backtab();
    }
    assert_eq!(page.last(), "ui-trace focus=identity-primary", "control");
    // The app bar's arrow heads the order (section 8).
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-back");
    for i in 0..24 {
        page.tab();
        assert_eq!(page.last(), format!("ui-trace focus=identity-slot:{i}"));
    }
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Slot(23)]);
    // A position chosen hands focus to the keypad's first key, typing
    // (section 8); the key's focus line names the kind alone, never its
    // letter. Off it and back, to navigate.
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.tab();
    page.backtab();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('q')], "the first key is q");
    // The page rebuilt; focus stayed on q, so the next stop is w.
    page.key(slint::platform::Key::Backspace);
    page.take();
    page.tab();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('w')]);
    page.key(slint::platform::Key::Backspace);
    page.take();
    // On to x, which no word continues with: a stop, pressing nothing.
    for _ in 0..19 {
        page.tab();
    }
    page.enter();
    assert_eq!(page.take(), [], "x is disabled and keeps its stop");
    for _ in 0..5 {
        page.tab();
    }
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('m')], "m is the last key");
    page.key(slint::platform::Key::Backspace);
    page.take();
    let first = page.said.borrow().len();
    loop {
        page.tab();
        if page.last() == "ui-trace focus=identity-slot:0" {
            break;
        }
        assert!(page.said.borrow().len() - first < 8, "came round");
    }
    let lines = page.said.borrow()[first..].to_vec();
    assert_eq!(
        lines[..4],
        [
            "ui-trace focus=identity-delete",
            "ui-trace focus=identity-clear",
            "ui-trace focus=identity-primary",
            "ui-trace focus=identity-back",
        ]
    );
    for line in &lines {
        assert!(line.starts_with("ui-trace focus=identity-"), "{lines:#?}");
    }
}

/// A chip filled a position: focus goes to the keypad's first enabled
/// key (section 8). Enter takes the whole-word chip when the letters
/// typed are a word, beside the words it starts.
#[test]
fn a_chip_hands_focus_to_the_keypads_first_enabled_key() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    for letter in ["z", "e"] {
        page.key(letter);
    }
    assert_eq!(
        page.take(),
        [IdentityInput::Key('z'), IdentityInput::Key('e')]
    );
    // R2 opened on the first key; the one chip left is the stop before.
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-chip");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Chip("zebra".to_owned())]);
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    // A chip taken by Enter returns typing too (section 8): Enter then
    // presses no key, and with no letters takes nothing.
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter], "no key pressed");
    assert_eq!(page.typed(), "");
    // Control: focus is on q, the first enabled, so TAB and Enter press w.
    page.tab();
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Key('w')],
        "q, the first enabled"
    );

    // Typing again: Enter is the suggestion rule's, not the focused
    // key's, and with three words and no whole one it takes nothing.
    page.key(slint::platform::Key::Backspace);
    page.key("a");
    page.enter();
    assert_eq!(
        page.take(),
        [
            IdentityInput::Delete,
            IdentityInput::Key('a'),
            IdentityInput::Enter
        ]
    );
    assert_eq!(page.typed(), "a", "no chip taken, no key pressed");
    for letter in ["c", "t"] {
        page.key(letter);
    }
    page.take();
    let chips = interweave_human_ui_slint::identity_page(&page.flow).chips;
    assert_eq!(
        slint::Model::row_count(&chips),
        3,
        "control: act, action, actor"
    );
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter]);
    assert_eq!(page.word(1), Some("act"));
    // Still typing after the rule's Enter: Space and Enter add nothing to
    // the key focus went to.
    page.key(" ");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter], "Space sends nothing");
    assert_eq!(page.typed(), "", "typing: Space and Enter press no key");
    // TAB is navigating again: Enter presses the focused key, w after q.
    page.tab();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('w')]);
}

impl Identity {
    /// R2 with positions 1 to 23 filled from WORDS but `empty` (an
    /// index), and position 24 current.
    fn at_r2_but_24(empty: Option<usize>) -> Self {
        use interweave_human_ui_model::{IdentityFlow, ScreenId, Start};
        use interweave_human_ui_slint::{IdentityInput, apply_identity};
        let mut flow = IdentityFlow::new(
            WORDS,
            interweave_profile_identity::FORMAT,
            Start::FirstRun { void_paper: false },
        );
        apply_identity(&mut flow, IdentityInput::Secondary);
        apply_identity(&mut flow, IdentityInput::Primary);
        assert_eq!(flow.screen(), ScreenId::R2, "control: at R2");
        for (at, word) in WORDS[..23].iter().enumerate() {
            if Some(at) == empty {
                continue;
            }
            apply_identity(&mut flow, IdentityInput::Slot(at));
            take_word(&mut flow, word);
        }
        apply_identity(&mut flow, IdentityInput::Slot(23));
        let entry = flow.entry().expect("R2's entry");
        assert_eq!(entry.current(), 23, "control: 24 current");
        assert_eq!(
            (0..23).filter(|&at| entry.word(at).is_none()).count(),
            usize::from(empty.is_some()),
            "control: only `empty` left empty"
        );
        Self::new(flow)
    }
}

/// The exception to the chip's rule (section 8): a chip that leaves no
/// R2 position empty sets navigating with focus on Check my words, so
/// the next Enter runs the check rather than doing nothing on a key.
#[test]
fn a_chip_that_fills_the_last_empty_position_hands_focus_to_check() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2_but_24(None);
    page.take();
    page.key("v");
    assert_eq!(page.take(), [IdentityInput::Key('v')]);
    // vacant is the one chip; the stop before the first key.
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-chip", "control");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Chip("vacant".to_owned())]);
    assert_eq!(page.word(23), Some("vacant"));
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "navigating");
    // R2 waits on the check, which the root runs off the page.
    assert!(page.flow.waiting(), "the check started");
}

/// Acceptance 15's held check (design section 8, section 6 Check
/// running): while the check runs, a typed "a", a tap on position 5,
/// Escape and another Enter change no word and open nothing, focus stays
/// on Check my words, shown disabled, and the back arrow is inactive.
/// The mode stays navigating: had the "a" or the tap set typing, the
/// Enter would go to the suggestion rule and send an Enter. A failed
/// checksum then shows the banner with focus on it, the 24 words as
/// they were.
#[test]
fn the_words_are_held_while_the_check_runs() {
    use i_slint_backend_testing::AccessibleRole;
    use interweave_human_ui_model::{ScreenId, UiText};
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2_but_24(None);
    page.key("v");
    page.backtab();
    page.enter();
    assert_eq!(page.word(23), Some("vacant"), "control: 24 filled");
    assert_eq!(page.last(), "ui-trace focus=identity-primary", "control");
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: navigating");
    assert!(page.flow.waiting(), "control: the check runs");
    let said = page.said_count();
    let check = |page: &Identity| {
        ElementHandle::find_by_accessible_label(page.view.window(), text(UiText::IdCheckWords))
            .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
            .expect("Check my words")
    };
    assert_eq!(
        check(&page).accessible_enabled(),
        Some(false),
        "shown disabled"
    );

    page.key("a");
    page.tap(&["5 cabin"]);
    page.key(Key::Escape);
    page.enter();
    assert_eq!(
        page.take(),
        [
            IdentityInput::Key('a'),
            IdentityInput::Slot(4),
            IdentityInput::Back
        ],
        "the Enter pressed the disabled check, navigating, and sent nothing"
    );
    let words: Vec<_> = (0..24).map(|p| page.word(p)).collect();
    let all: Vec<_> = WORDS[..24].iter().copied().map(Some).collect();
    assert_eq!(words, all, "no word changed");
    assert_eq!(page.typed(), "", "no letter typed");
    assert_eq!(page.flow.screen(), ScreenId::R2);
    assert!(!page.flow.discard_asked(), "no discard dialog");
    assert_eq!(page.said_count(), said, "focus never moved");
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    let shown = interweave_human_ui_slint::identity_page(&page.flow);
    assert!(
        shown.back_arrow && !shown.back_active,
        "the arrow is inactive"
    );

    page.flow.checked(None);
    page.settle();
    assert_eq!(page.last(), "ui-trace focus=identity-banner");
    let words: Vec<_> = (0..24).map(|p| page.word(p)).collect();
    assert_eq!(words, all, "all 24 words as they were");
    assert_eq!(
        check(&page).accessible_enabled(),
        Some(true),
        "control: enabled again"
    );
}

/// The held check with letters typed (#697 F1): position 5 reopened and
/// cut to "cab", so a key, delete, clear and the cabin chip are all
/// live. While the check runs, a tapped key, Backspace, a tapped delete,
/// a tapped clear and a tapped chip each reach the flow, which refuses
/// them, and leave the mode navigating. A tap on Check moves no focus,
/// so focus stays on delete, where "cab" left it, and the Enter after
/// each probe presses delete, which the flow holds too. Had a probe set
/// typing, that Enter would go to the suggestion rule and send an Enter.
#[test]
fn a_held_input_with_letters_typed_leaves_the_mode_navigating() {
    use interweave_human_ui_model::{ScreenId, UiText};
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2_but_24(None);
    page.key("v");
    page.backtab();
    page.enter();
    assert_eq!(page.word(23), Some("vacant"), "control: 24 filled");
    page.tap(&["5 cabin"]);
    for _ in 0..2 {
        page.key(Key::Backspace);
    }
    assert_eq!(page.typed(), "cab", "control: letters typed");
    page.take();
    page.tap(&[text(UiText::IdCheckWords)]);
    assert_eq!(page.take(), [IdentityInput::Primary], "control: checked");
    assert!(page.flow.waiting(), "control: the check runs");
    assert_eq!(page.last(), "ui-trace focus=identity-delete", "control");
    let said = page.said_count();

    let probes: [(&str, IdentityInput); 5] = [
        ("i", IdentityInput::Key('i')),
        ("backspace", IdentityInput::Delete),
        (text(UiText::IdKeyDelete), IdentityInput::Delete),
        (text(UiText::IdKeyClear), IdentityInput::Clear),
        ("cabin", IdentityInput::Chip("cabin".to_owned())),
    ];
    for (probe, sent) in probes {
        if probe == "backspace" {
            page.key(Key::Backspace);
        } else {
            page.tap(&[probe]);
        }
        page.enter();
        assert_eq!(
            page.take(),
            [sent, IdentityInput::Delete],
            "{probe}: held, still navigating on delete"
        );
        assert_eq!(page.typed(), "cab", "{probe}: no letter changed");
    }
    let words: Vec<_> = (0..24).map(|p| page.word(p)).collect();
    let all: Vec<_> = WORDS[..24].iter().copied().map(Some).collect();
    assert_eq!(words, all, "no word changed");
    assert_eq!(page.flow.screen(), ScreenId::R2);
    assert_eq!(page.said_count(), said, "focus never moved");
    assert_eq!(page.last(), "ui-trace focus=identity-delete");
}

/// What the platform's clipboard holds: the testing backend keeps the
/// last copy and gives it back as a paste would read it.
fn clipboard(view: &View) -> Option<String> {
    i_slint_core::window::WindowInner::from_pub(view.window().window())
        .context()
        .platform()
        .clipboard_text(i_slint_core::platform::Clipboard::DefaultClipboard)
}

/// A valid check opens R3 with focus on its question, R3 having no
/// title, not on Yes: an Enter pressed again before the person read the
/// `PeerId` sends nothing (design section 8, #697 review P-1). TAB then
/// reaches Copy `PeerId`, then Yes, and Yes opens R4 with focus on its
/// title; TAB there reaches Copy `PeerId`, then Continue (acceptance 15's
/// second run).
#[test]
fn a_valid_check_puts_focus_on_r3s_question_and_yes_on_r4s_title() {
    use interweave_human_ui_model::{ScreenId, UiText};
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2_but_24(None);
    page.key("v");
    page.backtab();
    page.enter();
    assert_eq!(page.last(), "ui-trace focus=identity-primary", "control");
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: checked");

    page.flow.checked(Some(peer()));
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::R3, "control: R3");
    assert_eq!(page.last(), "ui-trace focus=r3-question");
    page.enter();
    assert_eq!(page.take(), [], "the second Enter answers nothing");
    assert_eq!(page.flow.screen(), ScreenId::R3);
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-copy");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-copy", "back once");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    let shown = interweave_human_ui_slint::identity_page(&page.flow);
    assert_eq!(shown.primary, text(UiText::IdR3Yes), "control: Yes");

    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Primary],
        "control: Yes pressed"
    );
    page.flow.restored(Ok(()));
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::R4, "control: R4");
    assert_eq!(page.last(), "ui-trace focus=r4-heading");
    page.enter();
    assert_eq!(page.take(), [], "Continue is not pressed unread");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-copy");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    let shown = interweave_human_ui_slint::identity_page(&page.flow);
    assert_eq!(shown.primary, text(UiText::IdContinue), "Continue");
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-copy", "back once");
}

/// The arrows reach R3's question and Copy `PeerId` as they reach every
/// other stop (section 8): Down from the question to Copy, Down again to
/// Yes, and Up back to Copy and the question, on a phone's width.
#[test]
fn the_arrows_reach_r3s_question_and_copy() {
    use interweave_human_ui_model::ScreenId;
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2_but_24(None);
    page.view
        .window()
        .window()
        .set_size(slint::LogicalSize::new(360.0, 640.0));
    common::phone_text(page.view.window().window());
    page.key("v");
    page.backtab();
    page.enter();
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: checked");
    page.flow.checked(Some(peer()));
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::R3, "control: R3");
    assert_eq!(page.last(), "ui-trace focus=r3-question", "control");
    page.key(Key::DownArrow);
    assert_eq!(page.last(), "ui-trace focus=identity-copy");
    page.key(Key::DownArrow);
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    page.key(Key::UpArrow);
    assert_eq!(page.last(), "ui-trace focus=identity-copy");
    page.key(Key::UpArrow);
    assert_eq!(page.last(), "ui-trace focus=r3-question");
}

/// The focus lines `keys` give on R3 after a failed restore, at `width`,
/// from the banner, where the failure puts focus.
fn r3_notice_arrows(width: f32, keys: &[slint::platform::Key]) -> Vec<String> {
    use interweave_human_ui_model::{ScreenId, StepFailed};
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2_but_24(None);
    page.view
        .window()
        .window()
        .set_size(slint::LogicalSize::new(width, 640.0));
    common::phone_or_desktop_text(page.view.window().window(), width < 600.0);
    page.key("v");
    page.backtab();
    page.enter();
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: checked");
    page.flow.checked(Some(peer()));
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::R3, "control: R3");
    page.flow.primary();
    page.flow.restored(Err(StepFailed::Storage));
    page.settle();
    assert_eq!(page.last(), "ui-trace focus=identity-banner", "control");
    let mut lines = Vec::new();
    for &key in keys {
        page.key(key);
        lines.push(page.last());
    }
    lines
}

/// The arrows on R3 with a failed restore's notice (section 8's R3
/// order, banner, Try again, question, Copy): on a phone's width Down
/// from the banner reaches Try again under its text, then the question
/// and Copy, and Up walks back the same way. Mutation: `question-idx`
/// not counting the notice's action fails here.
#[test]
fn the_arrows_reach_r3s_try_again_under_its_notice() {
    use slint::platform::Key::{DownArrow as Down, UpArrow as Up};
    let walk = |lines: &[&str]| {
        lines
            .iter()
            .map(|l| format!("ui-trace focus={l}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        r3_notice_arrows(360.0, &[Down, Down, Down, Up, Up, Up]),
        walk(&[
            "identity-notice-action",
            "r3-question",
            "identity-copy",
            "r3-question",
            "identity-notice-action",
            "identity-banner",
        ])
    );
}

/// The same R3 on a wide window, 900 px: the arrows still reach Try
/// again and the question, by another walk. Down from the banner goes to
/// the question, Copy and Yes; Up from Copy reaches Try again, and Up from
/// it the back arrow.
#[test]
fn the_arrows_reach_r3s_try_again_on_a_wide_window() {
    use slint::platform::Key::{DownArrow as Down, UpArrow as Up};
    let walk = |lines: &[&str]| {
        lines
            .iter()
            .map(|l| format!("ui-trace focus={l}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        r3_notice_arrows(900.0, &[Down, Down, Down, Up, Up, Up]),
        walk(&[
            "r3-question",
            "identity-copy",
            "identity-primary",
            "identity-copy",
            "identity-notice-action",
            "identity-back",
        ])
    );
}

/// Copy `PeerId` on R3 and on R4 (design section 5): Enter on it, and a
/// screen reader's activate, put the `PeerId`'s canonical string on the
/// clipboard -- no group spaces -- and focus stays on it; nothing reaches
/// the flow. R3 has no title, and its question is the page's stop.
#[test]
fn copy_peer_id_on_r3_and_r4_copies_the_canonical_string() {
    use i_slint_backend_testing::AccessibleRole;
    use interweave_human_ui_model::{ScreenId, UiText};
    use interweave_human_ui_slint::IdentityInput;
    use slint::Model as _;
    let copy = |page: &Identity| {
        ElementHandle::find_by_accessible_label(page.view.window(), text(UiText::CopyPeerId))
            .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
            .expect("Copy PeerId")
    };
    let mut page = Identity::at_r2_but_24(None);
    page.key("v");
    page.backtab();
    page.enter();
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: checked");
    let derived = peer();
    page.flow.checked(Some(derived.clone()));
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::R3, "control: R3");

    let shown = interweave_human_ui_slint::identity_page(&page.flow);
    assert_eq!(shown.title, "", "R3 has no title");
    assert_eq!(shown.question, text(UiText::IdR3Question));
    assert!(
        !shown
            .paragraphs
            .iter()
            .any(|p| p == text(UiText::IdR3Question)),
        "the question is not a paragraph too"
    );
    assert!(
        ElementHandle::find_by_accessible_label(page.view.window(), text(UiText::IdR1Title))
            .next()
            .is_none(),
        "no title drawn"
    );
    assert!(
        shown.peer_groups.contains(' '),
        "control: the groups are spaced"
    );

    assert_eq!(clipboard(&page.view), None, "control: nothing copied");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-copy", "control");
    page.enter();
    assert_eq!(clipboard(&page.view).as_deref(), Some(derived.as_str()));
    assert_eq!(page.take(), [], "nothing for the flow");
    assert_eq!(page.last(), "ui-trace focus=identity-copy", "focus stays");
    assert_eq!(page.view.window().get_focus_id(), "identity-copy");

    page.tab();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: Yes");
    page.flow.restored(Ok(()));
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::R4, "control: R4");
    // A screen reader's activate, the clipboard emptied first.
    i_slint_core::window::WindowInner::from_pub(page.view.window().window())
        .context()
        .platform()
        .set_clipboard_text("", i_slint_core::platform::Clipboard::DefaultClipboard);
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-copy", "control");
    copy(&page).invoke_accessible_default_action();
    page.settle();
    assert_eq!(clipboard(&page.view).as_deref(), Some(derived.as_str()));
    assert_eq!(page.take(), [], "nothing for the flow");
    assert_eq!(page.last(), "ui-trace focus=identity-copy", "focus stays");
}

impl Identity {
    /// R3 after a valid check of WORDS' first 24, focus on its question
    /// (acceptance 15's second run, as far as R3).
    fn at_r3() -> Self {
        use interweave_human_ui_model::ScreenId;
        use interweave_human_ui_slint::IdentityInput;
        let mut page = Self::at_r2_but_24(None);
        page.key("v");
        page.backtab();
        page.enter();
        page.take();
        page.enter();
        assert_eq!(page.take(), [IdentityInput::Primary], "control: checked");
        page.flow.checked(Some(peer()));
        page.settle();
        assert_eq!(page.flow.screen(), ScreenId::R3, "control: R3");
        assert_eq!(page.last(), "ui-trace focus=r3-question", "control");
        page
    }

    /// The one button labelled `label` on the page: whether it is shown
    /// enabled.
    fn enabled(&self, label: &str) -> Option<bool> {
        use i_slint_backend_testing::AccessibleRole;
        let mut found = ElementHandle::find_by_accessible_label(self.view.window(), label)
            .filter(|e| e.accessible_role() == Some(AccessibleRole::Button));
        let button = found
            .next()
            .unwrap_or_else(|| panic!("no button labelled {label:?}"));
        assert!(found.next().is_none(), "one button labelled {label:?}");
        button.accessible_enabled()
    }
}

/// Acceptance 15's fourth run (design section 8, While R3's restore
/// runs; section 7, Back while R3's restore runs): Enter on Yes starts
/// the restore, left unanswered. Meanwhile Back, a second Enter, a Space
/// and a screen reader's activate on Yes start no second restore and
/// leave R3 open with focus on Yes; Yes and No show disabled and the
/// back arrow inactive. TAB reaches No, and Enter there leaves R3 open.
/// A success then opens R4 with focus on its title, though focus was on
/// No. A tap on held Yes or No presses nothing either. Mutation: `page`
/// leaving R3's primary or secondary enabled while the restore runs
/// sends the Enter, and `ActionButton`'s `TapArea` enabled while the
/// button is not sends the taps, and each fails here.
#[test]
fn r3_holds_yes_no_and_back_while_its_restore_runs() {
    use interweave_human_ui_model::{ScreenId, UiText};
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r3();
    page.tab();
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-primary", "control");
    assert_eq!(page.enabled(text(UiText::IdR3Yes)), Some(true), "control");
    assert_eq!(page.enabled(text(UiText::IdR3No)), Some(true), "control");
    assert_eq!(page.enabled(text(UiText::AddClose)), Some(true), "control");
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: Yes");
    assert!(page.flow.waiting(), "control: the restore runs");
    let said = page.said_count();
    assert_eq!(page.enabled(text(UiText::IdR3Yes)), Some(false), "Yes");
    assert_eq!(page.enabled(text(UiText::IdR3No)), Some(false), "No");
    assert_eq!(
        page.enabled(text(UiText::AddClose)),
        Some(false),
        "the back arrow is inactive"
    );

    page.key(Key::Escape);
    page.enter();
    page.key(" ");
    page.activate(text(UiText::IdR3Yes));
    page.tap(&[text(UiText::AddClose)]);
    assert_eq!(
        page.take(),
        [IdentityInput::Back],
        "only Back reached the flow, which holds it"
    );
    assert_eq!(page.flow.screen(), ScreenId::R3, "R3 open");
    assert!(page.flow.waiting(), "one restore, still running");
    assert_eq!(page.said_count(), said, "focus never moved");
    assert_eq!(page.last(), "ui-trace focus=identity-primary");

    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-secondary");
    page.enter();
    assert_eq!(page.take(), [], "No pressed nothing");
    assert_eq!(page.flow.screen(), ScreenId::R3, "R3 open, no word changed");
    // A tap moves no focus (section 8): from Yes, a tap on held Yes and
    // No leaves it there. Mutation: ActionButton's `focus-on-click:
    // false` and its disabled `TouchArea` both removed fails here; the
    // press test below holds the `TouchArea` alone
    // (`a_press_on_held_no_moves_no_focus_and_acts_on_nothing`).
    page.shift_tab();
    assert_eq!(page.last(), "ui-trace focus=identity-primary", "control");
    let said = page.said_count();
    page.tap(&[text(UiText::IdR3Yes), text(UiText::IdR3No)]);
    assert_eq!(page.take(), [], "a tap on held Yes or No presses nothing");
    assert!(page.flow.waiting(), "still the one restore");
    assert_eq!(page.said_count(), said, "a tap moved no focus");
    assert_eq!(page.last(), "ui-trace focus=identity-primary");

    page.flow.restored(Ok(()));
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::R4, "control: R4");
    assert_eq!(page.last(), "ui-trace focus=r4-heading");
}

/// A press on held No while R3's restore runs, focus on Yes, ends
/// keyboard mode at the down, moves no focus and reaches nothing behind
/// the button: pointer events dispatched to the window after a Tab, the
/// down first, then the release. Mutations: `ActionButton`'s disabled
/// `TouchArea` removed fails at "the down ended keyboard mode"; it and
/// `focus-on-click: false` both removed fails at "the down moved no
/// focus" too.
#[test]
fn a_press_on_held_no_moves_no_focus_and_acts_on_nothing() {
    use interweave_human_ui_model::{ScreenId, UiText};
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::{PointerEventButton, WindowEvent};
    let mut page = Identity::at_r3();
    page.tab();
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-primary", "control");
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: Yes");
    assert!(page.flow.waiting(), "control: the restore runs");
    assert_eq!(page.enabled(text(UiText::IdR3No)), Some(false), "held");
    let said = page.said_count();
    let no = ElementHandle::find_by_accessible_label(page.view.window(), text(UiText::IdR3No))
        .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button))
        .expect("the No button");
    let (at, size) = (no.absolute_position(), no.size());
    let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    assert!(
        page.view
            .window()
            .global::<interweave_human_ui_slint::FocusMode<'_>>()
            .get_keyboard(),
        "control: keyboard mode before the press"
    );
    page.view
        .window()
        .window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    page.settle();
    assert!(
        !page
            .view
            .window()
            .global::<interweave_human_ui_slint::FocusMode<'_>>()
            .get_keyboard(),
        "the down ended keyboard mode"
    );
    assert_eq!(page.said_count(), said, "the down moved no focus");
    assert_eq!(page.take(), [], "the down reached nothing");
    page.view
        .window()
        .window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    page.settle();
    assert_eq!(page.take(), [], "nothing behind the button acted");
    assert!(page.flow.waiting(), "still the one restore");
    assert_eq!(page.flow.screen(), ScreenId::R3, "R3 open");
    assert_eq!(page.said_count(), said, "focus did not move");
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
}

/// Acceptance 15's fifth run (design section 6's last paragraph, section
/// 8's R3 order): a refusal that wrote nothing shows `IdStorageFailed`
/// with focus on it and Try again under its text, the same `PeerId`, and
/// No still in the secondary's place. TAB reaches Try again, then the
/// question; Shift+TAB returns to Try again, whose Enter starts the
/// restore again, left unanswered. While it runs Yes, No and Try again
/// show disabled, focus stays on Try again, and a second Enter, a Space
/// and a screen reader's activate on it start nothing, nor does a tap on
/// it, on Yes or on No; Copy `PeerId`, reached by TAB, still copies.
/// Mutation: `question-idx` not counting the notice's action, the
/// action left enabled while held, or `ActionButton`'s `TapArea` enabled
/// while the button is not, fails here.
#[test]
fn r3s_notice_carries_try_again_under_it_held_while_the_restore_runs() {
    use interweave_human_ui_model::{ScreenId, StepFailed, UiText};
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r3();
    let derived = page.flow.peer().expect("R3 shows a PeerId").clone();
    page.tab();
    page.tab();
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: Yes");
    page.flow.restored(Err(StepFailed::Storage));
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::R3);
    assert_eq!(page.last(), "ui-trace focus=identity-banner");
    let shown = interweave_human_ui_slint::identity_page(&page.flow);
    assert_eq!(shown.notice, text(UiText::IdStorageFailed));
    assert_eq!(shown.notice_action, text(UiText::TryAgain));
    assert_eq!(shown.secondary, text(UiText::IdR3No), "No keeps its place");
    assert_eq!(shown.peer_id, derived.as_str(), "the same PeerId");

    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-notice-action");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=r3-question");
    page.shift_tab();
    assert_eq!(page.last(), "ui-trace focus=identity-notice-action");
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::NoticeAction], "Try again");
    assert!(page.flow.waiting(), "the restore runs again");
    let said = page.said_count();
    assert_eq!(page.enabled(text(UiText::IdR3Yes)), Some(false), "Yes");
    assert_eq!(page.enabled(text(UiText::IdR3No)), Some(false), "No");
    assert_eq!(
        page.enabled(text(UiText::TryAgain)),
        Some(false),
        "Try again"
    );

    page.enter();
    page.key(" ");
    page.activate(text(UiText::TryAgain));
    assert_eq!(page.take(), [], "no second restore");
    assert_eq!(page.said_count(), said, "focus never moved");
    assert_eq!(page.last(), "ui-trace focus=identity-notice-action");
    let shown = interweave_human_ui_slint::identity_page(&page.flow);
    assert_eq!(shown.notice, text(UiText::IdStorageFailed), "it stays");

    page.tab();
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-copy", "control");
    page.enter();
    assert_eq!(clipboard(&page.view).as_deref(), Some(derived.as_str()));
    assert_eq!(page.take(), [], "nothing for the flow");
    assert!(page.flow.waiting(), "the restore still runs");
    // A tap moves no focus (section 8), held action or not.
    let said = page.said_count();
    page.tap(&[
        text(UiText::TryAgain),
        text(UiText::IdR3Yes),
        text(UiText::IdR3No),
    ]);
    assert_eq!(page.take(), [], "a tap on a held action presses nothing");
    assert!(page.flow.waiting(), "still the one restore");
    assert_eq!(page.said_count(), said, "a tap moved no focus");
    assert_eq!(page.last(), "ui-trace focus=identity-copy");
}

/// Acceptance 15's sixth run (design section 8, "When R3's 'Yes,
/// restore it' succeeds"): the restore answered as authentication
/// needed, then the prompt cancelled, leaves R3 as it was -- no notice,
/// Yes and No enabled again, focus on Yes -- and nothing restores until
/// Yes is pressed again. Mutation: `cancelled_step` leaving R3 held
/// keeps Yes disabled, and fails here.
#[test]
fn a_cancelled_restore_prompt_leaves_r3_as_it_was() {
    use interweave_human_ui_model::{ScreenId, UiText};
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r3();
    page.tab();
    page.tab();
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: Yes");
    assert!(page.flow.waiting(), "control: held for the prompt");

    // The root's gate raised the prompt; its cancel drops the restore.
    page.flow.cancelled_step();
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::R3);
    assert!(!page.flow.waiting(), "no restore asked");
    let shown = interweave_human_ui_slint::identity_page(&page.flow);
    assert_eq!(shown.notice, "", "no notice");
    assert_eq!(page.enabled(text(UiText::IdR3Yes)), Some(true), "Yes");
    assert_eq!(page.enabled(text(UiText::IdR3No)), Some(true), "No");
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    assert_eq!(page.take(), [], "nothing pressed");

    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "Yes again");
    assert!(page.flow.waiting(), "the restore asked again");
}

/// After K1 a valid check restores the record's `PeerId` and opens R4
/// directly, focus on its title, not on Continue (section 8).
#[test]
fn a_valid_check_after_k1_puts_focus_on_r4s_title() {
    use interweave_human_ui_model::{IdentityFlow, RecoveryReason, ScreenId, Start};
    use interweave_human_ui_slint::{IdentityInput, apply_identity};
    let expected = peer();
    let mut flow = IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::Recovery {
            reason: RecoveryReason::Key,
            expected: Some(expected.clone()),
            new_keys: false,
        },
    );
    apply_identity(&mut flow, IdentityInput::Primary);
    assert_eq!(flow.screen(), ScreenId::R2, "control: at R2");
    for (at, word) in WORDS[..24].iter().enumerate() {
        apply_identity(&mut flow, IdentityInput::Slot(at));
        take_word(&mut flow, word);
    }
    let mut page = Identity::new(flow);
    tab_to(&mut page, "ui-trace focus=identity-primary");
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: checked");
    page.flow.checked(Some(expected));
    page.flow.restored(Ok(()));
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::R4, "control: R4");
    assert_eq!(page.last(), "ui-trace focus=r4-heading");
}

/// A check whose result is the notice already showing gives it focus
/// again (section 8, "a section 6 banner or notice takes focus"; #697
/// review P-2): a second Check after a failed checksum, with no edit,
/// fails the same way, and focus goes from Check my words to the banner.
#[test]
fn a_repeated_notice_takes_focus_at_the_result() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2_but_24(None);
    page.key("v");
    page.backtab();
    page.enter();
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: checked");
    page.flow.checked(None);
    page.settle();
    assert_eq!(page.last(), "ui-trace focus=identity-banner", "control");

    tab_to(&mut page, "ui-trace focus=identity-primary");
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "control: again");
    page.flow.checked(None);
    page.settle();
    assert_eq!(page.last(), "ui-trace focus=identity-banner");
}

/// The same chip with position 3 still empty keeps the chip's rule:
/// position 3 becomes current, focus on the keypad's first enabled key,
/// typing, so the next Enter does nothing.
#[test]
fn a_chip_that_leaves_a_position_empty_hands_focus_to_the_keypad() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2_but_24(Some(2));
    page.take();
    page.key("v");
    assert_eq!(page.take(), [IdentityInput::Key('v')]);
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-chip", "control");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Chip("vacant".to_owned())]);
    assert_eq!(
        page.flow.entry().expect("R2").current(),
        2,
        "position 3 current"
    );
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter], "typing");
}

/// The exception is a chip's alone: on an R2 with every position filled
/// and no check running, a grid position chosen to edit keeps its own
/// rule, focus on the keypad's first enabled key, typing (section 8).
#[test]
fn a_position_chosen_on_a_full_r2_hands_focus_to_the_keypad() {
    use interweave_human_ui_model::{IdentityFlow, ScreenId, Start};
    use interweave_human_ui_slint::{IdentityInput, apply_identity};
    let mut flow = IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::FirstRun { void_paper: false },
    );
    apply_identity(&mut flow, IdentityInput::Secondary);
    apply_identity(&mut flow, IdentityInput::Primary);
    assert_eq!(flow.screen(), ScreenId::R2, "control: at R2");
    for (at, word) in WORDS[..24].iter().enumerate() {
        apply_identity(&mut flow, IdentityInput::Slot(at));
        take_word(&mut flow, word);
    }
    assert!(
        flow.entry().expect("R2's entry").complete(),
        "control: full"
    );
    let mut page = Identity::new(flow);
    page.take();
    for _ in 0..60 {
        if page.last() == "ui-trace focus=identity-slot:0" {
            break;
        }
        page.tab();
    }
    // Each TAB rebuilds the page with no chip taken: focus moves on, and
    // is never pulled back to Check my words.
    assert_eq!(
        page.last(),
        "ui-trace focus=identity-slot:0",
        "TAB reaches position 1"
    );
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Slot(0)]);
    assert!(!page.flow.waiting(), "control: no check running");
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter], "typing");
}

/// Enter judged on the letters typed, not on the page shown: letters and
/// Enter that reach the window before the page is rebuilt for them take
/// the whole-word chip all the same (j261).
#[test]
fn enter_takes_the_whole_word_typed_before_the_page_caught_up() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    // Off the first key, so the chip's focus rule has somewhere to move.
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: w");
    page.burst(&letters_then("act", &[slint::platform::Key::Return]));
    assert_eq!(
        page.take(),
        [
            IdentityInput::Key('a'),
            IdentityInput::Key('c'),
            IdentityInput::Key('t'),
            IdentityInput::Enter,
        ]
    );
    assert_eq!(page.word(0), Some("act"), "the whole word was taken");
    assert_eq!(page.typed(), "");
    // The chip's focus rule followed the page that showed it taken: on
    // q, the first enabled key, so TAB and Enter press w, not e.
    page.tab();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('w')]);
}

/// `word`'s letters, then `keys`, as one burst gives them.
fn letters_then(word: &str, keys: &[slint::platform::Key]) -> Vec<slint::SharedString> {
    word.chars()
        .map(|letter| slint::SharedString::from(letter.to_string()))
        .chain(keys.iter().map(|key| (*key).into()))
        .collect()
}

/// An Enter queued behind the Escape that asks the discard dialog takes
/// nothing: in the order the keys came, the dialog was up (#634 F1).
#[test]
fn enter_queued_behind_the_discard_dialog_takes_nothing() {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    page.burst(&letters_then("act", &[Key::Escape, Key::Return]));
    assert_eq!(
        page.take(),
        [
            IdentityInput::Key('a'),
            IdentityInput::Key('c'),
            IdentityInput::Key('t'),
            IdentityInput::Back,
            IdentityInput::Enter,
        ],
        "control: the stale page let the Enter through"
    );
    assert!(page.flow.discard_asked());
    assert_eq!(page.word(0), None, "no word taken behind the dialog");
    assert_eq!(page.typed(), "act");
}

/// Type `word`'s letters on `flow` until it is a chip, then take it.
fn take_word(flow: &mut interweave_human_ui_model::IdentityFlow, word: &str) {
    use interweave_human_ui_slint::{IdentityInput, apply_identity};
    for letter in word.chars() {
        if flow.picker().and_then(|p| p.chip(word)).is_some() {
            break;
        }
        apply_identity(flow, IdentityInput::Key(letter));
    }
    apply_identity(flow, IdentityInput::Chip(word.to_owned()));
}

impl Identity {
    /// TAB until `control` has focus, at most once round the page.
    fn focus_on(&mut self, control: &str) {
        let line = format!("ui-trace focus=identity-{control}");
        for _ in 0..80 {
            if self.last() == line {
                return;
            }
            self.tab();
        }
        panic!("{control} never took focus");
    }
}

/// Check my words, pressed by a Return queued behind the Escape that
/// asks the discard dialog, checks nothing: in the order the keys came,
/// the dialog was up (#634 review, pre-existing 1).
#[test]
fn check_queued_behind_the_discard_dialog_checks_nothing() {
    use interweave_human_ui_model::{Effect, IdentityFlow, ScreenId, Start};
    use interweave_human_ui_slint::{IdentityInput, apply_identity};
    use slint::platform::Key;
    let mut flow = IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::FirstRun { void_paper: false },
    );
    apply_identity(&mut flow, IdentityInput::Secondary);
    apply_identity(&mut flow, IdentityInput::Primary);
    for word in &WORDS[..24] {
        take_word(&mut flow, word);
    }
    assert!(
        flow.entry()
            .is_some_and(interweave_human_ui_model::PhraseEntry::complete),
        "control: full"
    );
    let mut page = Identity::new(flow);
    page.focus_on("primary");
    page.burst(&letters_then("", &[Key::Escape, Key::Return]));
    assert_eq!(
        page.take(),
        [IdentityInput::Back, IdentityInput::Primary],
        "control: the stale page let the Return through"
    );
    assert!(page.flow.discard_asked(), "the dialog stays up");
    assert_eq!(page.flow.screen(), ScreenId::R2);
    page.flow.discard(false);
    assert_eq!(
        page.flow.primary(),
        [Effect::Check(WORDS[..24].join(" "))],
        "no check was started behind the dialog"
    );
}

/// C3's Try again and Show words again, pressed by a Return queued
/// behind the Escape that asks the discard dialog, do nothing (#634
/// review, pre-existing 1).
#[test]
fn c3s_try_again_queued_behind_the_discard_dialog_does_nothing() {
    c3s_action_queued_behind_the_dialog(
        "secondary",
        &interweave_human_ui_slint::IdentityInput::Secondary,
    );
}

/// As above, for Show words again.
#[test]
fn c3s_show_words_again_queued_behind_the_discard_dialog_does_nothing() {
    c3s_action_queued_behind_the_dialog(
        "tertiary",
        &interweave_human_ui_slint::IdentityInput::Tertiary,
    );
}

fn c3s_action_queued_behind_the_dialog(
    control: &str,
    input: &interweave_human_ui_slint::IdentityInput,
) {
    use interweave_human_ui_model::ScreenId;
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_c3();
    take_word(&mut page.flow, "galaxy");
    take_word(&mut page.flow, "habit");
    assert_eq!(page.flow.check(), Some((20, Some(20))), "control: wrong");
    page.settle();
    page.take();
    page.focus_on(control);
    page.burst(&letters_then("", &[Key::Escape, Key::Return]));
    assert_eq!(
        page.take(),
        [IdentityInput::Back, input.clone()],
        "control: the stale page let the Return through"
    );
    assert!(page.flow.discard_asked(), "the dialog stays up");
    assert_eq!(page.flow.screen(), ScreenId::C3);
    assert_eq!(page.flow.check(), Some((20, Some(20))), "nothing acted");
}

impl Identity {
    /// A mouse tap (no finger id) on the middle of the element whose accessible
    /// label is `label` (a button's, or a text's when `text`), queued as
    /// a pointer press and release with no turn after it, so a burst of
    /// keys can follow in the same batch.
    fn tap_queued(&mut self, label: &str, text: bool) {
        use i_slint_backend_testing::AccessibleRole;
        use slint::platform::{PointerEventButton, WindowEvent};
        let role = if text {
            AccessibleRole::Text
        } else {
            AccessibleRole::Button
        };
        let found = ElementHandle::find_by_accessible_label(self.view.window(), label)
            .find(|e| e.accessible_role() == Some(role))
            .unwrap_or_else(|| panic!("no {role:?} labelled {label:?}"));
        let (at, size) = (found.absolute_position(), found.size());
        let position =
            slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
        let window = self.view.window().window();
        window.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        window.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
    }

    /// A screen reader's activate on the button labelled `label`.
    fn activate(&mut self, label: &str) {
        use i_slint_backend_testing::AccessibleRole;
        ElementHandle::find_by_accessible_label(self.view.window(), label)
            .find(|e| e.accessible_role() == Some(AccessibleRole::Button))
            .unwrap_or_else(|| panic!("no button labelled {label:?}"))
            .invoke_accessible_default_action();
        self.settle();
    }

    /// Mouse taps on the buttons labelled `labels`, each applied before
    /// the next.
    fn tap(&mut self, labels: &[&str]) {
        for label in labels {
            self.tap_queued(label, false);
            self.settle();
        }
    }

    /// The position line R2 or C3 shows over the letters, as said.
    fn position_text(&self) -> String {
        interweave_human_ui_slint::identity_page(&self.flow)
            .position
            .to_string()
    }

    /// How many focus lines the trace has said.
    fn said_count(&self) -> usize {
        self.said.borrow().len()
    }
}

/// A tap on an enabled key is typing, and moves no focus (design
/// section 8, acceptance 15): on a newly opened R2 a tap on a leaves
/// focus on q, which "a" disables, and Enter and Space then send no
/// press of it -- Enter is the suggestion rule's, and with three words
/// and none whole it takes nothing. Replaces #644's test, written when a
/// tap set navigating.
#[test]
fn a_tapped_key_is_typing_and_moves_no_focus() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: q");
    let lines = page.said_count();
    page.tap(&["a"]);
    assert_eq!(page.take(), [IdentityInput::Key('a')]);
    assert_eq!(page.said_count(), lines, "the tap moved no focus");
    page.key(" ");
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Enter],
        "typing: Space sends nothing, Enter is the rule's"
    );
    assert_eq!(page.typed(), "a", "no chip taken, no key pressed");
    assert_eq!(page.word(0), None);
    // Control: focus is still q, so TAB and Enter press w; a tap that
    // had taken focus to a would lead to s.
    page.key(slint::platform::Key::Backspace);
    page.take();
    page.tab();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('w')], "focus was on q");
}

/// Taps on a, c and t, then Enter, take the whole-word chip "act"
/// (acceptance 15's "car"), whether the Enter comes after the last tap
/// was applied or in one burst with it, before the page caught up.
#[test]
fn taps_then_enter_take_the_whole_word() {
    taps_then_enter(false);
}

/// As above, the last tap and the Enter in one burst.
#[test]
fn taps_then_enter_in_one_burst_take_the_whole_word() {
    taps_then_enter(true);
}

fn taps_then_enter(burst: bool) {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    page.tap(&["a", "c"]);
    page.tap_queued("t", false);
    if !burst {
        page.settle();
    }
    page.burst(&letters_then("", &[Key::Return]));
    assert_eq!(
        page.take(),
        [
            IdentityInput::Key('a'),
            IdentityInput::Key('c'),
            IdentityInput::Key('t'),
            IdentityInput::Enter,
        ]
    );
    assert_eq!(page.word(0), Some("act"), "Enter took the whole word");
}

/// After a Tab to a key, a tap on another is typing all the same: Enter
/// does not press the focused key.
#[test]
fn a_tap_after_tab_is_typing() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: w");
    page.tap(&["a"]);
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('a'), IdentityInput::Enter]);
    assert_eq!(page.typed(), "a", "w was not pressed");
}

/// A tap on the delete key is typing: "acti", a tap on delete, Enter
/// takes "act". A tap on the clear key is typing too, and Enter then
/// takes nothing. Pressed by Enter instead, each is navigating, so a
/// second Enter presses it again.
#[test]
fn tapped_delete_and_clear_are_typing_and_pressed_ones_navigate() {
    use interweave_human_ui_model::UiText;
    use interweave_human_ui_slint::IdentityInput;
    let (delete, clear) = (text(UiText::IdKeyDelete), text(UiText::IdKeyClear));
    let mut page = Identity::at_r2();
    page.tap(&["a", "c", "t", "i", delete]);
    page.enter();
    assert_eq!(page.take().last(), Some(&IdentityInput::Enter));
    assert_eq!(page.word(0), Some("act"), "Enter took the whole word");

    page.tap(&["a", clear]);
    assert_eq!(page.typed(), "", "control: cleared");
    page.enter();
    assert_eq!(
        page.take(),
        [
            IdentityInput::Key('a'),
            IdentityInput::Clear,
            IdentityInput::Enter
        ]
    );
    assert_eq!(page.word(1), None, "nothing taken");

    // Control: delete pressed by Enter navigates, so the next Enter
    // presses it again.
    page.tap(&["a", "c"]);
    page.focus_on("delete");
    page.take();
    page.enter();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Delete, IdentityInput::Delete]);
    assert_eq!(page.typed(), "");
}

/// A tap on text that does nothing -- the position line, the letters --
/// leaves the mode as it was: typing after taps on a, c and t, so Enter
/// takes "act"; navigating after a Tab to w, so Enter presses w.
#[test]
fn a_tap_on_text_leaves_the_mode_as_it_was() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    page.tap(&["a", "c", "t"]);
    let position = page.position_text();
    let lines = page.said_count();
    page.tap_queued(&position, true);
    page.settle();
    assert_eq!(page.said_count(), lines, "the tap moved no focus");
    page.enter();
    assert_eq!(page.take().last(), Some(&IdentityInput::Enter));
    assert_eq!(page.word(0), Some("act"), "still typing");

    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: w");
    let position = page.position_text();
    page.tap_queued(&position, true);
    page.settle();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('w')], "still navigating");
}

/// A tap on a disabled key or the disabled primary acts on nothing, so
/// it leaves the mode as it was and moves no focus: navigating on w, a
/// tap on each, then Enter presses w.
#[test]
fn a_tap_on_a_disabled_key_leaves_the_mode_as_it_was() {
    use interweave_human_ui_model::UiText;
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: w");
    // A fresh R2 enables every key but x, and the primary waits for 24
    // words: both taps land on a disabled control.
    page.tap(&["x", text(UiText::IdCheckWords)]);
    page.enter();
    // Navigating, focus still on w: a tap that took focus would press
    // x or the primary (nothing), one that set typing would send Enter.
    assert_eq!(page.take(), [IdentityInput::Key('w')]);
}

/// On Android (`FocusMode.touch-ends-keyboard`, as its `View::new` sets
/// it) a touch on a disabled key after a Tab hides the ring as the
/// finger lifts, and leaves focus and the mode as they were: a press the
/// disabled key's `TapArea` does not take is seen by the window's
/// `KeyboardScope` all the same. Routing on the testing backend, not a
/// device's touch. Mutation: `KeyboardScope`'s `changed has-hover` taken
/// off (the ring stays).
#[test]
fn a_touch_on_a_disabled_key_hides_the_ring_and_leaves_the_mode() {
    use i_slint_core::input::TouchPhase;
    use i_slint_core::platform::InternalEvent;
    use interweave_human_ui_slint::{FocusMode, IdentityInput};
    use slint::platform::WindowEvent;
    let mut page = Identity::at_r2();
    page.view
        .window()
        .global::<FocusMode<'_>>()
        .set_touch_ends_keyboard(true);
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: w");
    let keyboard = |page: &Identity| page.view.window().global::<FocusMode<'_>>().get_keyboard();
    assert!(keyboard(&page), "control: the Tab drew the ring");
    let x = ElementHandle::find_by_accessible_label(page.view.window(), "x")
        .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button))
        .expect("the x key");
    let (at, size) = (x.absolute_position(), x.size());
    let position =
        i_slint_core::lengths::LogicalPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        page.view
            .window()
            .window()
            .dispatch_event(WindowEvent::internal(InternalEvent::Touch {
                id: 0,
                position,
                phase,
                // No sample time: the runtime takes the current animation tick, as for a mouse event.
                event_time: None,
                history: i_slint_core::input::TouchHistory::default(),
            }));
        page.settle();
    }
    assert!(!keyboard(&page), "the ring is hidden");
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Key('w')],
        "focus and mode as they were"
    );
}

/// The same on Android for the disabled primary: a fresh R2's primary
/// waits for 24 words, so a touch on it, started and lifted, hides the
/// ring as the finger lifts, moves no focus and leaves the mode
/// navigating (Enter still presses w). Routing on the testing backend,
/// not a device's touch. Mutation: `KeyboardScope`'s `changed has-hover`
/// emptied (the ring stays).
#[test]
fn a_touch_on_the_disabled_primary_hides_the_ring_and_leaves_the_mode() {
    use i_slint_core::input::TouchPhase;
    use i_slint_core::platform::InternalEvent;
    use interweave_human_ui_model::UiText;
    use interweave_human_ui_slint::{FocusMode, IdentityInput};
    use slint::platform::WindowEvent;
    let mut page = Identity::at_r2();
    page.view
        .window()
        .global::<FocusMode<'_>>()
        .set_touch_ends_keyboard(true);
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: w");
    let keyboard = |page: &Identity| page.view.window().global::<FocusMode<'_>>().get_keyboard();
    assert!(keyboard(&page), "control: the Tab drew the ring");
    let primary =
        ElementHandle::find_by_accessible_label(page.view.window(), text(UiText::IdCheckWords))
            .next()
            .expect("the primary");
    let (at, size) = (primary.absolute_position(), primary.size());
    let position =
        i_slint_core::lengths::LogicalPoint::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let said = page.said_count();
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        page.view
            .window()
            .window()
            .dispatch_event(WindowEvent::internal(InternalEvent::Touch {
                id: 0,
                position,
                phase,
                // No sample time: the runtime takes the current animation tick, as for a mouse event.
                event_time: None,
                history: i_slint_core::input::TouchHistory::default(),
            }));
        page.settle();
        if phase == TouchPhase::Started {
            assert!(
                keyboard(&page),
                "control: the ring stays while the finger is down"
            );
        }
    }
    assert!(!keyboard(&page), "the ring is hidden");
    assert_eq!(page.said_count(), said, "the touch moved no focus");
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Key('w')],
        "focus and mode as they were"
    );
}

/// A screen reader's activate is a press, not a tap (ux-designer,
/// REPLY 01a1d262): after a tap on a key, delete or clear set typing,
/// activating the same control sets navigating, so Enter presses the
/// focused key rather than sending the suggestion rule's Enter.
#[test]
fn a_screen_reader_activate_after_a_tap_navigates() {
    use interweave_human_ui_model::UiText;
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    // Each control is tapped before it is activated: `by-tap` is the
    // control's own, so only a tap on the same one could leave it set. A
    // key is a new element on each page, so its tap and activate come in
    // one batch, before the page is rebuilt.
    let (delete, clear) = (text(UiText::IdKeyDelete), text(UiText::IdKeyClear));
    for (taps, control, typed) in [
        (&["r", "a"][..], "b", "rabb"),
        (&["a", "c", delete], delete, ""),
        (&["a", clear, "a"], clear, ""),
    ] {
        page.tap(taps);
        if control == "b" {
            page.tap_queued("b", false);
        }
        page.take();
        page.activate(control);
        assert_eq!(page.typed(), typed, "control: {control} acted");
        page.take();
        page.enter();
        assert_ne!(page.take(), [IdentityInput::Enter], "{control}: typing");
        page.tap(&[text(UiText::IdKeyClear)]);
        page.take();
    }
}

/// Identity acceptance 15, the screen-reader check as a host test
/// (design section 8): on a newly opened R2, an activate on the disabled
/// x does nothing and leaves typing, so Enter is the suggestion rule's;
/// then letters typed with focus on a key, and that key activated, and
/// the next Enter presses it again. The design's "ap", p, "app" needs a
/// word list with "ap" words; WORDS has rabbit, so "ra", b, "rabb".
#[test]
fn a_screen_reader_activate_then_enter_presses_the_key_again() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    page.activate("x");
    assert_eq!(page.typed(), "", "control: x is disabled");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter], "still typing");
    // From q along the reading order (q to p, a to l, z x c v) to b.
    for _ in 0..23 {
        page.tab();
    }
    page.key("r");
    page.key("a");
    page.take();
    page.activate("b");
    assert_eq!(page.typed(), "rab");
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('b')], "navigating, on b");
    assert_eq!(page.typed(), "rabb");
}

/// A chip tapped fills the position and returns typing, focus on the
/// first enabled key: Enter then takes nothing.
#[test]
fn a_tapped_chip_returns_typing_on_the_first_enabled_key() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    page.tab();
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: e");
    page.key("z");
    page.tap(&["zebra"]);
    assert_eq!(page.word(0), Some("zebra"));
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.take();
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Enter],
        "typing: no key pressed"
    );
    assert_eq!(page.typed(), "");
    // Control: the focus is q, the first enabled key, so TAB and Enter
    // press w; on e, where it was, they would press r.
    page.tab();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('w')]);
}

/// A grid position chosen, by a tap or by Enter, puts focus on the
/// keypad's first enabled key, typing: Enter then takes the whole-word
/// chip, so the position keeps its word. When the word put back leaves
/// no letter enabled, focus goes to the delete key.
#[test]
fn a_chosen_position_returns_typing_on_the_keypad() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    take_word(&mut page.flow, "act");
    take_word(&mut page.flow, "zebra");
    page.settle();
    page.take();
    page.tap(&["1 act"]);
    assert_eq!(page.take(), [IdentityInput::Slot(0)]);
    assert_eq!(page.typed(), "act", "control: the word put back");
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter]);
    assert_eq!(page.word(0), Some("act"), "position 1 keeps its word");

    // By Enter on the focused position, the word no letter continues.
    page.focus_on("slot:1");
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Slot(1)]);
    assert_eq!(page.typed(), "zebra", "control: the word put back");
    assert_eq!(page.last(), "ui-trace focus=identity-delete");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter], "typing: not delete");
    assert_eq!(page.word(1), Some("zebra"), "position 2 keeps its word");
}

/// A focused chip the letters take off the row hands focus to the
/// keypad's first enabled key; one that stays keeps it, wherever the row
/// puts it.
#[test]
fn a_focused_chip_the_letters_remove_hands_focus_to_the_keypad() {
    let mut page = Identity::at_r2();
    page.key("a");
    page.key("c");
    // act, action, actor: back from q to the first chip, act.
    for _ in 0..3 {
        page.backtab();
    }
    assert_eq!(page.last(), "ui-trace focus=identity-chip", "control");
    page.tap(&["t", "i"]);
    assert_eq!(page.typed(), "acti", "control: only action is left");
    assert_eq!(page.last(), "ui-trace focus=identity-key", "act left");
    page.take();
    // Control: focus is on o, the one enabled key, so Tab and Enter
    // reach the key after it, p, which is disabled: nothing.
    page.tab();
    page.enter();
    assert_eq!(page.take(), [], "p is disabled");
}

/// A focused chip the letters keep holds focus and follows its word
/// wherever the row puts it: action, second of act, action and actor,
/// is first and alone after "i", and second again after delete. One
/// `Identity` per test: a second one panics (`init_no_event_loop`).
#[test]
fn a_focused_chip_the_letters_keep_holds_focus() {
    use interweave_human_ui_model::UiText;
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    for letter in ["a", "c", "t"] {
        page.key(letter);
    }
    // From q: actor, then action.
    page.backtab();
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-chip", "control");
    page.take();
    page.tap(&["i"]);
    assert_eq!(page.typed(), "acti", "control: action alone is left");
    // The trace says a focus line once while it holds, so a chip kept is
    // the last line still.
    assert_eq!(page.last(), "ui-trace focus=identity-chip", "on a chip");
    page.tap(&[text(UiText::IdKeyDelete)]);
    assert_eq!(page.typed(), "act", "control: act, action, actor again");
    assert_eq!(page.last(), "ui-trace focus=identity-chip", "on a chip");
    // Focus followed action back to second, so Tab reaches actor; held
    // at the first chip's index it would reach action.
    page.take();
    page.tab();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Chip("actor".to_owned())]);
}

/// app.slint's `chip-index` looks at four chips, the most a row holds.
#[test]
fn the_chip_row_holds_at_most_four() {
    assert_eq!(interweave_human_ui_model::MAX_CHIPS, 4);
}

/// C3 by keyboard: letters and Enter in one burst take the word and move
/// to the second position, focus on the first enabled key (#634 F3).
#[test]
fn c3s_enter_takes_the_word_typed() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_c3();
    page.tab();
    page.burst(&letters_then("gal", &[slint::platform::Key::Return]));
    assert_eq!(page.take().last(), Some(&IdentityInput::Enter));
    assert_eq!(
        page.flow.check(),
        Some((20, None)),
        "galaxy, the right word"
    );
    page.tab();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('w')], "focus was on q");
}

/// The platform's text size: 14 px is 100 %, as Android's font scale
/// sets it.
fn text_size(page: &mut Identity, px: f32) {
    i_slint_core::window::WindowInner::from_pub(page.view.window().window())
        .context()
        .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(px)));
    page.settle();
    page.settle();
}

/// Over 130 % font R2's grid is one button, "Show all my words", that
/// opens the words as a full list (section 4.4, section 8): the list
/// opens on the current position's row, Tab goes back arrow then rows,
/// no letter reaches the hidden picker, Back closes it onto the button
/// with nothing asked, a row closes it onto that position with focus on
/// the first enabled key, and the text falling to 100 % closes it onto
/// the grid's current position. At exactly 130 % the grid stays.
#[test]
fn r2s_grid_is_a_full_list_behind_a_button_over_130_percent() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    text_size(&mut page, 28.0);
    for letter in ["a", "c", "t"] {
        page.key(letter);
    }
    page.enter();
    assert_eq!(page.take().last(), Some(&IdentityInput::Enter));
    assert_eq!(page.word(0), Some("act"));
    assert_eq!(
        page.flow
            .entry()
            .map(interweave_human_ui_model::PhraseEntry::current),
        Some(1),
        "control"
    );

    // Focus is on the first key after the chip: the stop before it is
    // the button, the grid's one stop, and before it, at the banner-less
    // page's start, the app bar's arrow.
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-review");
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-back");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-review");
    page.tab();
    assert_eq!(
        page.last(),
        "ui-trace focus=identity-key",
        "the button is the grid's one stop"
    );
    page.backtab();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Review(true)]);
    assert!(page.flow.reviewing());
    assert_eq!(
        page.last(),
        "ui-trace focus=identity-slot:1",
        "the current row"
    );
    page.backtab();
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-back");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-slot:0");
    let first = page.said.borrow().len();
    for _ in 0..24 {
        page.tab();
    }
    assert_eq!(
        page.said.borrow()[first..].last().map(String::as_str),
        Some("ui-trace focus=identity-back"),
        "rows 1 to 24, then round to the arrow: nothing of R2 behind"
    );
    page.key("b");
    page.key(slint::platform::Key::Backspace);
    assert_eq!(page.take(), [], "no letter edits a word unseen");
    assert_eq!(
        ElementHandle::find_by_accessible_label(page.view.window(), "q").count(),
        0,
        "R2's keypad is hidden under the list"
    );

    page.key(slint::platform::Key::Escape);
    assert_eq!(page.take(), [IdentityInput::Back]);
    assert!(!page.flow.reviewing() && !page.flow.discard_asked());
    assert_eq!(
        page.last(),
        "ui-trace focus=identity-review",
        "what opened it"
    );

    // The arrow is Back too.
    page.enter();
    page.backtab();
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-back");
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Review(true), IdentityInput::Back]
    );
    assert!(!page.flow.reviewing() && !page.flow.discard_asked());

    // A row: the list closes and R2 edits that position.
    page.enter();
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-slot:0");
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Review(true), IdentityInput::Slot(0)]
    );
    assert!(!page.flow.reviewing());
    assert_eq!(
        page.flow
            .picker()
            .map(interweave_human_ui_model::WordPicker::typed),
        Some("act")
    );
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    // In typing mode: Enter is the suggestion rule's, taking "act".
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter]);
    assert_eq!(page.word(0), Some("act"));

    // The text back to 100 % closes the list onto the grid.
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-review");
    page.enter();
    page.take();
    assert!(page.flow.reviewing(), "control: open");
    text_size(&mut page, 14.0);
    assert_eq!(page.take(), [IdentityInput::Review(false)]);
    assert!(!page.flow.reviewing());
    assert_eq!(
        page.last(),
        "ui-trace focus=identity-slot:1",
        "the grid's current"
    );

    // Exactly 130 %: still the grid.
    text_size(&mut page, 18.2);
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-slot:2");
}

/// The full list opens with the current position in view (section 4.4):
/// position 21 at 200 % on a 360 x 640 window, far below the first rows.
#[test]
fn r2s_full_list_opens_with_the_current_row_in_view() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    page.view
        .window()
        .window()
        .set_size(slint::LogicalSize::new(360.0, 640.0));
    common::phone_text(page.view.window().window());
    text_size(&mut page, 28.0);
    interweave_human_ui_slint::apply_identity(&mut page.flow, IdentityInput::Slot(20));
    page.settle();
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-review", "control");
    page.enter();
    assert_eq!(page.last(), "ui-trace focus=identity-slot:20");
    // A row the Flickable clips away is not in the tree at all.
    let inside = |label: &str| {
        ElementHandle::find_by_accessible_label(page.view.window(), label)
            .filter(|e| {
                e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button)
            })
            .any(|e| {
                let (y, h) = (e.absolute_position().y, e.size().height);
                y >= 0.0 && y + h <= 640.0
            })
    };
    assert!(inside("21"), "the current row shows");
    assert!(!inside("1"), "control: the list scrolled to reach it");
}

/// C3's Back with a word entered asks the same dialog as R2's (section
/// 7): Continue entering stays on C3 with the letters, Delete words goes
/// back to C2's `PeerId` page, and with nothing entered Back goes straight
/// back.
#[test]
fn c3_back_with_words_entered_asks_the_discard_dialog() {
    use interweave_human_ui_model::ScreenId;
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_c3();
    page.key("g");
    page.key(Key::Escape);
    assert_eq!(page.take(), [IdentityInput::Key('g'), IdentityInput::Back]);
    assert!(page.flow.discard_asked(), "letters typed: the dialog shows");
    assert_eq!(page.last(), "ui-trace focus=identity-dialog-keep");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Dialog(false)]);
    assert_eq!(page.flow.screen(), ScreenId::C3);
    assert_eq!(
        page.flow.picker().map(|p| p.typed().to_owned()),
        Some("g".to_owned()),
        "Continue entering keeps the letters"
    );
    page.key(Key::Escape);
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-dialog-delete");
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Back, IdentityInput::Dialog(true)]
    );
    assert_eq!(
        page.flow.screen(),
        ScreenId::C2PeerId,
        "Delete words: back to C2's PeerId page"
    );
    page.flow.primary();
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::C3);
    page.key(Key::Escape);
    assert_eq!(page.take(), [IdentityInput::Back]);
    assert!(!page.flow.discard_asked());
    assert_eq!(
        page.flow.screen(),
        ScreenId::C2PeerId,
        "nothing entered: straight back"
    );
}

/// A banner that appears takes focus (section 8): Welcome's refused
/// lock, from its primary.
#[test]
fn a_banner_that_appears_takes_focus() {
    use interweave_human_ui_model::{IdentityFlow, Start, StepFailed};
    let mut page = Identity::new(IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::FirstRun { void_paper: false },
    ));
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    page.flow.held(Err(StepFailed::Busy));
    page.settle();
    assert_eq!(page.last(), "ui-trace focus=identity-banner");
    // Shown again, it stays where the person moved focus.
    page.tab();
    let at = page.last();
    assert_ne!(at, "ui-trace focus=identity-banner", "control: off it");
    page.settle();
    assert_eq!(page.last(), at);
    // No tap moves focus (section 8), the banner's text included.
    let notice = interweave_human_ui_slint::identity_page(&page.flow).notice;
    page.tap_queued(&notice, true);
    page.settle();
    assert_eq!(page.last(), at, "the tap left focus where it was");
}

/// The discard dialog (section 7): it opens with focus on Continue
/// entering, keeps TAB and every letter to itself, and closing gives
/// focus back to what had it; Back on it continues entering.
#[test]
fn the_discard_dialog_takes_focus_holds_it_and_gives_it_back() {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    page.key("o");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('o'), IdentityInput::Enter]);
    assert_eq!(page.word(0), Some("oak"));
    // Focus on w, the second key.
    page.tab();
    page.key(Key::Escape);
    assert!(page.flow.discard_asked(), "control: the dialog shows");
    assert_eq!(page.last(), "ui-trace focus=identity-dialog-keep");
    // Ctrl+Tab moves no focus in the dialog (`FocusMode.navigates`).
    let first = page.said.borrow().len();
    common::ctrl_tab(page.view.window().window());
    page.settle();
    assert_eq!(page.said.borrow().len(), first, "Ctrl+Tab moves no focus");
    page.tab();
    page.tab();
    page.backtab();
    assert_eq!(
        page.said.borrow()[first..],
        [
            "ui-trace focus=identity-dialog-delete",
            "ui-trace focus=identity-dialog-keep",
            "ui-trace focus=identity-dialog-delete",
        ]
    );
    page.key("b");
    page.key(Key::Backspace);
    assert_eq!(page.take(), [IdentityInput::Back], "only Escape's Back");
    page.tab();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Dialog(false)]);
    assert!(!page.flow.discard_asked());
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('w')], "back on w");

    // A tap outside the dialog is Continue entering too.
    page.key(Key::Backspace);
    page.key(Key::Escape);
    page.take();
    assert!(page.flow.discard_asked(), "control: the dialog shows");
    tap(&page.view, 2.0, 2.0);
    page.settle();
    assert_eq!(page.take(), [IdentityInput::Dialog(false)]);

    page.key(Key::Escape);
    page.key(Key::Escape);
    assert!(!page.flow.discard_asked(), "Back on the dialog continues");
    assert_eq!(
        page.flow.entry().and_then(|e| e.word(0)),
        Some("oak"),
        "and keeps the words"
    );
}

/// Shift+TAB steps back through R2's stops in the reverse of TAB's
/// order, across the segments: the last key, the actions, round to the
/// app bar's arrow and into the grid.
#[test]
fn the_identity_page_steps_back_in_reverse_order() {
    let mut page = Identity::at_r2();
    tab_to(&mut page, "ui-trace focus=identity-delete");
    page.backtab();
    let mut forward = vec![page.last()];
    for _ in 0..6 {
        page.tab();
        forward.push(page.last());
    }
    let mut back = vec![page.last()];
    for _ in 0..6 {
        page.backtab();
        back.push(page.last());
    }
    back.reverse();
    assert_eq!(back, forward);
    assert!(
        forward[0] == "ui-trace focus=identity-key"
            && forward[4] == "ui-trace focus=identity-back"
            && forward[6] == "ui-trace focus=identity-slot:1",
        "control: the walk crosses the segments: {forward:#?}"
    );
    // Shift+Tab can come as Tab with Shift held, as Slint's own
    // navigation takes it: back, from the grid's first row to the arrow.
    tab_to(&mut page, "ui-trace focus=identity-slot:0");
    page.shift_tab();
    assert_eq!(
        page.last(),
        "ui-trace focus=identity-back",
        "Tab with Shift steps back"
    );
    // Ctrl+Tab is no Tab of the page's (`FocusMode.navigates`).
    let before = page.said.borrow().len();
    common::ctrl_tab(page.view.window().window());
    page.settle();
    assert_eq!(page.said.borrow().len(), before, "Ctrl+Tab moves no focus");
}

/// Over 130 % font, a full-list row whose word no letter continues
/// puts focus on the delete key, the keypad having no enabled key
/// (section 8).
#[test]
fn a_row_whose_word_no_letter_continues_focuses_delete() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    text_size(&mut page, 28.0);
    page.key("o");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('o'), IdentityInput::Enter]);
    assert_eq!(page.word(0), Some("oak"));
    tab_to(&mut page, "ui-trace focus=identity-review");
    page.enter();
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-slot:0", "control");
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Review(true), IdentityInput::Slot(0)]
    );
    assert_eq!(
        page.flow
            .picker()
            .map(interweave_human_ui_model::WordPicker::typed),
        Some("oak"),
        "control: no word continues oak"
    );
    assert_eq!(page.last(), "ui-trace focus=identity-delete");
    // Typing: Enter is the suggestion rule's, taking the whole word, not
    // the focused delete.
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter]);
    assert_eq!(page.word(0), Some("oak"));
}

/// Back from R2 that K1 opened puts focus on K1's "Enter my phrase"
/// (section 7).
#[test]
fn back_from_r2_to_k1_focuses_its_primary() {
    use interweave_human_ui_model::{IdentityFlow, RecoveryReason, ScreenId, Start};
    use interweave_transport_api::TransportIdentity;
    use slint::platform::Key;
    let peer = TransportIdentity::parse("12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e")
        .expect("a PeerId");
    let flow = IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::Recovery {
            reason: RecoveryReason::Key,
            expected: Some(peer),
            new_keys: false,
        },
    );
    let mut page = Identity::new(flow);
    assert_eq!(page.flow.screen(), ScreenId::K1, "control");
    tab_to(&mut page, "ui-trace focus=identity-primary");
    page.enter();
    assert_eq!(page.flow.screen(), ScreenId::R2, "control: opened");
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.key(Key::Escape);
    assert_eq!(page.flow.screen(), ScreenId::K1);
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
}

/// The dialog reached with no Tab before it: it opens on Continue
/// entering with no ring, Ctrl+Tab moves no focus and draws none, and
/// Tab moves to delete and draws it (#547's `FocusMode.navigates`).
#[test]
fn the_discard_dialog_draws_its_ring_on_tab_and_not_on_ctrl_tab() {
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    page.key("o");
    page.enter();
    page.key(Key::Escape);
    assert!(page.flow.discard_asked(), "control: the dialog shows");
    assert_eq!(page.last(), "ui-trace focus=identity-dialog-keep");
    assert!(
        common::shown_ring(page.view.window()).is_none(),
        "control: no ring yet"
    );
    let before = page.said.borrow().len();
    common::ctrl_tab(page.view.window().window());
    page.settle();
    assert_eq!(page.said.borrow().len(), before, "Ctrl+Tab moves no focus");
    assert!(
        common::shown_ring(page.view.window()).is_none(),
        "Ctrl+Tab draws no ring"
    );
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-dialog-delete");
    assert!(
        common::shown_ring(page.view.window()).is_some(),
        "Tab draws the ring"
    );
}

/// TAB until focus is on `line`, a bounded number of times.
fn tab_to(page: &mut Identity, line: &str) {
    for _ in 0..64 {
        if page.last() == line {
            return;
        }
        page.tab();
    }
    panic!("TAB never reached {line}");
}

/// No tap moves focus (section 8): a tap on K1's title, a focus stop,
/// leaves focus where it was.
#[test]
fn the_heading_takes_no_tap() {
    use interweave_human_ui_model::{IdentityFlow, RecoveryReason, Start};
    use interweave_transport_api::TransportIdentity;
    let peer = TransportIdentity::parse("12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e")
        .expect("a PeerId");
    let mut page = Identity::new(IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::Recovery {
            reason: RecoveryReason::Key,
            expected: Some(peer),
            new_keys: false,
        },
    ));
    let shown = interweave_human_ui_slint::identity_page(&page.flow);
    assert!(
        !shown.heading_key.is_empty(),
        "control: K1's title is a stop"
    );
    // TAB reaches the title, then the primary.
    tab_to(&mut page, "ui-trace focus=k1-heading");
    tab_to(&mut page, "ui-trace focus=identity-primary");
    let at = page.last();
    page.tap_queued(&shown.title, true);
    page.settle();
    assert_eq!(page.last(), at, "the tap left focus where it was");
}

/// R1, the restore's first screen, with nothing entered.
fn at_r1() -> Identity {
    use interweave_human_ui_model::{IdentityFlow, ScreenId, Start};
    use interweave_human_ui_slint::{IdentityInput, apply_identity};
    let mut flow = IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::FirstRun { void_paper: false },
    );
    apply_identity(&mut flow, IdentityInput::Secondary);
    assert_eq!(flow.screen(), ScreenId::R1, "control: at R1");
    Identity::new(flow)
}

/// R2 and C3 open with focus on the keypad's first enabled key, in
/// typing mode (section 8, acceptance 15): Enter takes nothing with no
/// suggestion, after letters with no single suggestion it still takes
/// nothing, Space never presses the key, and Enter after a whole word
/// takes its chip. Opened by R1's primary, pressed by Enter, it is
/// typing all the same.
#[test]
fn r2_and_c3_open_on_the_first_enabled_key_typing() {
    use interweave_human_ui_model::ScreenId;
    use interweave_human_ui_slint::IdentityInput;
    let mut page = at_r1();
    // The app bar's arrow, then the primary.
    page.tab();
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-primary", "control");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary]);
    assert_eq!(page.flow.screen(), ScreenId::R2, "control: opened");
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.enter();
    page.key(" ");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter, IdentityInput::Enter]);
    assert_eq!(page.typed(), "", "typing: nothing to take, q not pressed");
    for letter in ["a", "c"] {
        page.key(letter);
    }
    page.enter();
    page.key(" ");
    page.enter();
    assert_eq!(
        page.take(),
        [
            IdentityInput::Key('a'),
            IdentityInput::Key('c'),
            IdentityInput::Enter,
            IdentityInput::Enter
        ],
    );
    assert_eq!(
        page.typed(),
        "ac",
        "three words fit ac: Enter and Space take nothing"
    );
    page.key("t");
    page.enter();
    page.key(" ");
    assert_eq!(
        page.take(),
        [IdentityInput::Key('t'), IdentityInput::Enter],
        "Space sends nothing"
    );
    assert_eq!(page.word(0), Some("act"), "the whole word's chip");
    assert_eq!(page.typed(), "", "then Space nothing");
}

/// C3 opens on the first enabled key, typing, as R2 does (section 8).
#[test]
fn c3_opens_on_the_first_enabled_key_typing() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_c3();
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.enter();
    page.key(" ");
    assert_eq!(page.take(), [IdentityInput::Enter]);
    assert_eq!(page.typed(), "", "C3 opens typing too: q not pressed");
}

/// Back from R2 puts focus on R1's "Enter my words", which opened it
/// (section 7), with nothing entered and by Delete words.
#[test]
fn back_from_r2_focuses_what_opened_it() {
    use interweave_human_ui_model::ScreenId;
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = at_r1();
    // The app bar's arrow, then the primary.
    page.tab();
    page.tab();
    page.enter();
    assert_eq!(page.flow.screen(), ScreenId::R2, "control");
    page.key(Key::Escape);
    assert_eq!(page.flow.screen(), ScreenId::R1);
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    page.take();
    page.enter();
    page.key("o");
    page.enter();
    assert_eq!(
        page.take(),
        [
            IdentityInput::Primary,
            IdentityInput::Key('o'),
            IdentityInput::Enter
        ],
        "control: R2 again, a word entered"
    );
    assert_eq!(page.word(0), Some("oak"));
    page.key(Key::Escape);
    assert!(page.flow.discard_asked(), "control: a word entered");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-dialog-delete");
    page.enter();
    assert_eq!(page.flow.screen(), ScreenId::R1);
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    assert_eq!(
        page.take().last(),
        Some(&IdentityInput::Dialog(true)),
        "control: Delete words"
    );
}

/// Back from C3 puts focus on the primary of C2's `PeerId` page, which
/// opened it (section 7), with nothing entered and by Delete words.
#[test]
fn back_from_c3_focuses_what_opened_it() {
    use interweave_human_ui_model::ScreenId;
    use slint::platform::Key;
    let mut page = Identity::at_c3();
    page.key(Key::Escape);
    assert_eq!(page.flow.screen(), ScreenId::C2PeerId);
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    page.enter();
    assert_eq!(page.flow.screen(), ScreenId::C3, "control: it opened C3");
    page.key("g");
    page.key(Key::Escape);
    page.tab();
    page.enter();
    assert_eq!(page.flow.screen(), ScreenId::C2PeerId);
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
}

/// Between C2's two pages (section 8): forward, focus goes to the `PeerId`
/// page's title; Back to the words page returns it to the primary that
/// left it. Mutation: dropping either branch of the view's page rule
/// leaves focus elsewhere and fails here.
#[test]
fn between_c2s_pages_focus_goes_to_the_title_forward_and_the_primary_back() {
    use interweave_human_ui_model::ScreenId;
    use slint::platform::Key;
    let mut page = Identity::at_c3();
    page.key(Key::Escape);
    assert_eq!(page.flow.screen(), ScreenId::C2PeerId, "control");
    page.key(Key::Escape);
    assert_eq!(page.flow.screen(), ScreenId::C2, "Back to the words");
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    page.enter();
    assert_eq!(page.flow.screen(), ScreenId::C2PeerId, "forward");
    assert_eq!(page.last(), "ui-trace focus=peer-id-heading");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-copy");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    page.key(Key::Escape);
    assert_eq!(page.flow.screen(), ScreenId::C2);
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
}

/// Closing the discard dialog gives back the mode of the moment Back was
/// pressed (section 8): typing, with focus on q (enabled), Back, a Tab
/// between the dialog's actions and Back again, and Enter still presses
/// no key.
#[test]
fn closing_the_dialog_restores_the_mode_of_backs_moment() {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    page.key("o");
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Key('o'), IdentityInput::Enter],
        "control: typing, a word entered, focus on q"
    );
    assert_eq!(page.word(0), Some("oak"));
    page.key(Key::Escape);
    assert!(page.flow.discard_asked(), "control: the dialog shows");
    page.tab();
    page.tab();
    page.key(Key::Escape);
    assert!(!page.flow.discard_asked(), "control: closed");
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.enter();
    assert_eq!(
        page.take(),
        [
            IdentityInput::Back,
            IdentityInput::Back,
            IdentityInput::Enter
        ],
    );
    assert_eq!(page.typed(), "", "typing again: Enter presses no key");
}

/// Arrows move focus to the nearest stop their way (section 8), a
/// disabled key included, and Enter after an arrow presses that key:
/// Down from q is a, Down again z, Right x (no word has it), Right c;
/// across and down the grid's positions too.
#[test]
fn arrows_move_focus_to_the_nearest_stop_their_way() {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    page.key(Key::DownArrow);
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('a')], "below q");
    page.key(Key::Backspace);
    page.key(Key::DownArrow);
    page.key(Key::RightArrow);
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Delete], "x: disabled, a stop");
    page.key(Key::RightArrow);
    page.key(" ");
    assert_eq!(page.take(), [IdentityInput::Key('c')], "Space presses c");
    page.key(Key::Backspace);
    page.take();
    tab_to(&mut page, "ui-trace focus=identity-slot:0");
    page.key(Key::RightArrow);
    assert_eq!(page.last(), "ui-trace focus=identity-slot:1");
    page.key(Key::DownArrow);
    assert_eq!(page.last(), "ui-trace focus=identity-slot:5");
    page.key(Key::LeftArrow);
    assert_eq!(page.last(), "ui-trace focus=identity-slot:4");
    page.key(Key::UpArrow);
    assert_eq!(page.last(), "ui-trace focus=identity-slot:0");
    // A Tab after an arrow goes on from where the arrow left focus.
    page.key(Key::RightArrow);
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-slot:2");
}

/// An arrow never lands on a grid position the page's Flickable has
/// scrolled out of view, though its place lies the arrow's way: Up from
/// q on a short window reaches a position in view.
#[test]
fn an_arrow_skips_a_position_scrolled_out_of_view() {
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    page.view
        .window()
        .window()
        .set_size(slint::LogicalSize::new(360.0, 640.0));
    common::phone_text(page.view.window().window());
    page.settle();
    // A position the Flickable clips is not in the tree.
    let shown = |page: &Identity| -> Vec<usize> {
        (0..24)
            .filter(|i| {
                ElementHandle::find_by_accessible_label(page.view.window(), &(i + 1).to_string())
                    .any(|e| {
                        e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button)
                    })
            })
            .collect()
    };
    let before = shown(&page);
    assert!(before.len() < 24, "control: some positions scrolled away");
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: on q");
    page.key(Key::UpArrow);
    let at: usize = page
        .last()
        .strip_prefix("ui-trace focus=identity-slot:")
        .and_then(|i| i.parse().ok())
        .expect("a position");
    assert!(before.contains(&at), "slot {at} was in view: {before:?}");
}

/// Section 3's app bar: every screen whose Back stays in the app shows
/// the back arrow at the start side, labelled `AddClose`, heading the
/// page's TAB order, and pressing it is Back; W, a first screen, shows
/// none and TAB never meets one. In RTL the arrow is at the end side.
/// Mutation: without the page's arrow (or with `back_arrow` false), C1
/// has no `identity-back` stop and this fails; drawn on W, the count
/// there fails.
#[test]
fn the_app_bar_arrow_is_back_on_every_screen_that_has_one() {
    use interweave_human_ui_model::{IdentityFlow, ScreenId, Start};
    use interweave_human_ui_slint::{IdentityInput, apply_identity};
    let arrows = |page: &Identity| {
        ElementHandle::find_by_accessible_label(page.view.window(), text(UiText::AddClose))
            .filter(|e| {
                e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button)
            })
            .map(|e| e.absolute_position().x)
            .collect::<Vec<_>>()
    };

    let width = 360.0;
    let sized = |page: &mut Identity| {
        page.view
            .window()
            .window()
            .set_size(slint::LogicalSize::new(width, 640.0));
        common::phone_text(page.view.window().window());
        page.settle();
    };
    let mut page = Identity::new(IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::FirstRun { void_paper: false },
    ));
    sized(&mut page);
    assert_eq!(
        arrows(&page),
        Vec::<f32>::new(),
        "W leaves the app: no arrow"
    );
    let first = page.said.borrow().len();
    for _ in 0..4 {
        page.tab();
    }
    assert!(
        page.said.borrow()[first..]
            .iter()
            .all(|l| l != "ui-trace focus=identity-back"),
        "{:#?}",
        page.said.borrow()
    );

    apply_identity(&mut page.flow, IdentityInput::Primary);
    page.settle();
    assert_eq!(page.flow.screen(), ScreenId::C1, "control");
    let at = arrows(&page);
    assert_eq!(at.len(), 1, "C1's arrow");
    assert!(at[0] < width / 2.0, "at the start side: {at:?} of {width}");
    // The first TAB from the page itself reaches the arrow, then the
    // primary; Enter on the arrow is Back.
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-back");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-primary");
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-back");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Back]);
    assert_eq!(page.flow.screen(), ScreenId::W);

    // One platform per test: S1 on the same window.
    page.flow = IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::ShowPhrase,
    );
    page.view.window().set_rtl(true);
    sized(&mut page);
    let at = arrows(&page);
    assert_eq!(at.len(), 1, "S1's arrow, in RTL");
    assert!(
        at[0] > width / 2.0,
        "at the end side in RTL: {at:?} of {width}"
    );
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-back");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Back]);
}

/// The notice in Chats' slot is named whichever it is: the discard's
/// shown once, and the unlock note's P-up notice, each under the
/// session notices (j245 finding 2).
#[test]
fn the_discards_and_the_p_up_notice_are_named() {
    use interweave_human_ui_model::{KeyUnlock, UnlockFacts};
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    // Wide: the pane carries the notice, under its offline line.
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1000.0, 800.0));
    slint::platform::update_timers_and_animations();
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let mut model = UiModel::new();
    model.client_event(interweave_human_client_api::ClientEvent::Session(
        interweave_human_client_api::SessionState::Ready { endpoint: None },
    ));
    model.unlock_facts(
        Some(UnlockFacts {
            in_force: KeyUnlock::BackgroundCompatible,
            configured: Some(KeyUnlock::UserPresence),
            pending: None,
            restart_needs_unlock: Some(false),
        }),
        1,
        false,
    );
    view.show_once(UiText::StoreDiscarded);
    view.render(&model);
    model.network_access(false);
    view.render(&model);
    model.network_access(true);
    view.render(&model);
    // Offline on this wide window: the pane's offline line hides both,
    // so the trace names neither though both are held (#610 review F3).
    model.client_event(interweave_human_client_api::ClientEvent::Connectivity(
        interweave_human_client_api::Connectivity::Offline,
    ));
    view.render(&model);
    model.client_event(interweave_human_client_api::ClientEvent::Connectivity(
        interweave_human_client_api::Connectivity::OnlineDirect,
    ));
    view.render(&model);
    press(&view, text(UiText::Close));
    view.render(&model);
    model.client_event(interweave_human_client_api::ClientEvent::Connectivity(
        interweave_human_client_api::Connectivity::Offline,
    ));
    view.render(&model);
    let said = said.borrow();
    let notices: Vec<&String> = said
        .iter()
        .filter(|l| l.starts_with("ui-trace notice="))
        .collect();
    assert_eq!(
        notices,
        [
            "ui-trace notice=store-discarded",
            "ui-trace notice=network-denied",
            "ui-trace notice=store-discarded",
            "ui-trace notice=none",
            "ui-trace notice=store-discarded",
            "ui-trace notice=unlock-pending",
            "ui-trace notice=none",
        ],
        "in {said:#?}"
    );
}

/// The migration banner is named in the slot it is drawn in, under a
/// session notice, and gone after OK: what desktop-e2e's
/// `human_app/migrated.rs` waits on. Mutation: `drawn_notice` without the
/// migration arm fails the first line.
#[test]
fn the_migration_banner_is_named() {
    use interweave_human_ui_model::{MigratedCounts, MigratedNotice};
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 800.0));
    common::phone_text(view.window().window());
    slint::platform::update_timers_and_animations();
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let mut model = UiModel::new();
    let ready = || {
        interweave_human_client_api::ClientEvent::Session(
            interweave_human_client_api::SessionState::Ready { endpoint: None },
        )
    };
    model.client_event(ready());
    model.migrated_notice(MigratedNotice::Absent.found(Some(MigratedCounts {
        kept: 1,
        ..MigratedCounts::default()
    })));
    view.render(&model);
    model.client_event(interweave_human_client_api::ClientEvent::Session(
        interweave_human_client_api::SessionState::StorageDegraded,
    ));
    view.render(&model);
    model.client_event(ready());
    view.render(&model);
    let _ = i_slint_backend_testing::ElementQuery::from_root(view.window()).find_first();
    press(&view, text(UiText::Details));
    let _ = i_slint_backend_testing::ElementQuery::from_root(view.window()).find_first();
    press(&view, text(UiText::MigratedOk));
    for intent in intents(&mut view, &mut model) {
        if intent == Intent::AcknowledgeMigrated {
            model.migrated_notice(model.migrated().acknowledged());
        }
    }
    view.render(&model);
    let said = said.borrow();
    let notices: Vec<&String> = said
        .iter()
        .filter(|l| l.starts_with("ui-trace notice="))
        .collect();
    assert_eq!(
        notices,
        [
            "ui-trace notice=migrated",
            "ui-trace notice=storage-degraded",
            "ui-trace notice=migrated",
            "ui-trace notice=none",
        ],
        "in {said:#?}"
    );
}

/// A typed add refused is an answer the trace says, as a result is: a
/// driver waiting on the add fails on it instead of on its patience
/// (A40, 2026-11-09: a `PeerId` typed by key events lost its capitals and
/// the refusal printed nothing). The same refusal again is said again,
/// after the `none` the next Add's send clears it with.
#[test]
fn a_refused_add_is_said_each_time() {
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let mut model = UiModel::new();
    let me = peer();
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::PeersTitle));
    let _ = intents(&mut view, &mut model);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me),
        allowed: Vec::new(),
    }));
    model.addresses_read(Ok(AddressList::default()));
    view.render(&model);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    let lowered = format!("/ip4/192.168.1.30/tcp/4001/p2p/{}", peer().as_str()).to_lowercase();
    view.window().invoke_address_edited(lowered.clone().into());
    for _ in 0..2 {
        press(&view, text(UiText::AddAction));
        assert_eq!(
            intents(&mut view, &mut model),
            vec![Intent::AddAddresses(vec![lowered.clone()])]
        );
        model.addresses_added(
            std::slice::from_ref(&lowered),
            Ok(AddressAnswer {
                outcome: AddressOutcome::Refused(AddressRefused::Grammar),
                list: Ok(AddressList::default()),
            }),
        );
        view.render(&model);
    }

    let said = said.borrow();
    let answers: Vec<&String> = said
        .iter()
        .filter(|l| l.starts_with("ui-trace add=") || l.starts_with("ui-trace note="))
        .collect();
    assert_eq!(
        answers,
        [
            "ui-trace add=waiting",
            "ui-trace note=refused:grammar",
            "ui-trace add=waiting",
            "ui-trace note=none",
            "ui-trace note=refused:grammar",
        ],
        "in {said:#?}"
    );
    for line in said.iter() {
        assert!(!line.contains("192.168.1.30"), "{line:?}");
    }
}

/// The same note set again with nothing between is said again: Add
/// pressed twice on an empty field sets `address-needed` twice and never
/// `none` (trace.rs's note count, #608 F4).
#[test]
fn the_same_note_set_twice_is_said_twice() {
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let mut model = UiModel::new();
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::PeersTitle));
    let _ = intents(&mut view, &mut model);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(peer()),
        allowed: Vec::new(),
    }));
    model.addresses_read(Ok(AddressList::default()));
    view.render(&model);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    for _ in 0..2 {
        press(&view, text(UiText::AddAction));
        assert!(intents(&mut view, &mut model).is_empty(), "nothing to send");
        view.render(&model);
    }
    let said = said.borrow();
    let notes: Vec<&String> = said
        .iter()
        .filter(|l| l.starts_with("ui-trace note="))
        .collect();
    assert_eq!(
        notes,
        [
            "ui-trace note=address-needed",
            "ui-trace note=address-needed"
        ],
        "in {said:#?}"
    );
}

/// The scan's own sets are said again too: a scan control pressed twice
/// with the field filled says `scan-after-field` twice, and the same
/// refused code scanned twice says its refusal twice (#608 F8).
#[test]
fn a_scan_note_set_twice_is_said_twice() {
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    view.window().show().expect("shown");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    view.camera_hook(|_| {});
    let mut model = UiModel::new();
    let me = peer();
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::PeersTitle));
    let _ = intents(&mut view, &mut model);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: Vec::new(),
    }));
    model.addresses_read(Ok(AddressList::default()));
    view.render(&model);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    view.offer_scans(true, false, false);
    view.render(&model);

    let typed = format!("/ip4/192.168.1.30/tcp/4001/p2p/{}", peer().as_str());
    view.window().invoke_address_edited(typed.into());
    let _ = intents(&mut view, &mut model);
    for _ in 0..2 {
        press(&view, text(UiText::ScanCode));
        assert!(intents(&mut view, &mut model).is_empty(), "nothing to send");
    }
    view.window().invoke_address_edited("".into());
    let _ = intents(&mut view, &mut model);
    let own = format!("/ip4/192.168.1.20/tcp/4001/p2p/{}", me.as_str());
    for _ in 0..2 {
        press(&view, text(UiText::ScanCode));
        let _ = intents(&mut view, &mut model);
        assert!(view.window().get_viewfinder_open(), "the scanner opens");
        view.camera_read(&own);
        assert!(intents(&mut view, &mut model).is_empty(), "nothing to send");
    }

    let said = said.borrow();
    let notes: Vec<&String> = said
        .iter()
        .filter(|l| l.starts_with("ui-trace note="))
        .collect();
    assert_eq!(
        notes,
        [
            "ui-trace note=scan-after-field",
            "ui-trace note=scan-after-field",
            "ui-trace note=none",
            "ui-trace note=refused:own-address",
            "ui-trace note=refused:own-address",
        ],
        "in {said:#?}"
    );
}

/// A page drawn under an identity screen is said when the screen goes,
/// so the first `page=` after a held C4's Continue is the page shown --
/// Connect -- never Chats under the screen and then Connect (add-a-peer
/// §5.1, §8 item 12). What else changed is said as it changes.
/// Mutation: saying the covered page at its render fails here.
#[test]
fn a_page_under_an_identity_screen_is_said_when_the_screen_goes() {
    use interweave_human_ui_model::ScreenId;
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Embedded).expect("a window");
    let said = Rc::new(RefCell::new(Vec::<String>::new()));
    let to = Rc::clone(&said);
    view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
    let page = |said: &Rc<RefCell<Vec<String>>>| {
        said.borrow()
            .iter()
            .filter(|l| l.starts_with("ui-trace page="))
            .cloned()
            .collect::<Vec<_>>()
    };

    view.trace_identity(Some(ScreenId::C4), None);
    let mut model = UiModel::new();
    model.connect_owed();
    view.render(&model);
    assert_eq!(page(&said), Vec::<String>::new(), "Chats, covered: unsaid");
    assert!(
        said.borrow().iter().any(|l| l == "ui-trace connect=owed"),
        "the rest is said: {:#?}",
        said.borrow()
    );
    // Both start reads answered on two empty lists: Connect opens.
    let _ = model.read_addresses();
    let _ = model.trust_settings_mut().opened();
    model
        .trust_settings_mut()
        .read(Ok(interweave_human_client_api::TrustList {
            local_peer: Some(peer()),
            allowed: Vec::new(),
        }));
    model.addresses_read(Ok(interweave_human_client_api::AddressList {
        addresses: Vec::new(),
    }));
    assert_eq!(
        model.connect_turn(),
        Some(interweave_human_ui_model::ConnectGate::Open),
        "control"
    );
    view.render(&model);
    assert_eq!(
        page(&said),
        Vec::<String>::new(),
        "Connect, covered: unsaid"
    );
    view.trace_identity(Some(ScreenId::Done), None);
    let lines = said.borrow().clone();
    let closed = lines
        .iter()
        .position(|l| l == "ui-trace identity=closed")
        .expect("the screen went");
    assert_eq!(page(&said), ["ui-trace page=connect"], "{lines:#?}");
    assert!(
        lines[closed..].iter().any(|l| l == "ui-trace page=connect"),
        "after the screen went"
    );
}

impl Identity {
    /// The window recreated (a language change, Don't keep activities):
    /// this view ends and a new one shows the same flow, as the Android
    /// root's park and rebind do (human-android onboard.rs), handed the
    /// stop this page had when `keep` is set and nothing when it is not.
    /// One test backend serves both windows.
    fn recreate(&mut self, keep: bool) {
        self.recreate_with(keep, |_| {});
    }

    /// As [`Self::recreate`], with `before` run on the new view before
    /// its page shows: its size, its font, a heading's ask.
    fn recreate_with(&mut self, keep: bool, before: impl FnOnce(&View)) {
        let stop = self.view.identity_stop();
        assert!(stop.is_some(), "control: a stop was focused");
        let mut view = View::new(RuntimeHost::Embedded).expect("a window");
        view.window().show().expect("shown");
        let to = Rc::clone(&self.said);
        view.on_trace(move |line| to.borrow_mut().push(line.to_owned()));
        view.render(&UiModel::new());
        let into = Rc::clone(&self.queued);
        view.on_identity(move |input| into.borrow_mut().push(input));
        if let (true, Some(stop)) = (keep, stop) {
            view.keep_identity_stop(stop);
        }
        before(&view);
        let _ = self.view.window().hide();
        self.view = view;
        self.said.borrow_mut().clear();
        self.settle();
    }
}

/// A recreation moves no focus (section 6, The hold): R2's keypad key
/// that had focus has it in the new window, by its place, and so does
/// the mode -- navigating, so Enter presses it. Without the kept stop
/// the new window gives R2 its opening focus, the first enabled key,
/// typing.
#[test]
fn a_recreation_keeps_focus_on_r2s_key() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    // Control: today's opening focus, q, typing.
    page.recreate(false);
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Enter],
        "typing: no key pressed"
    );
    // From q to w, navigating.
    page.tab();
    page.recreate(true);
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('w')], "w, navigating");
    // A letter typed on w returns typing, which the new window keeps:
    // Enter is the suggestion rule's and presses no key.
    page.key("w");
    page.take();
    page.recreate(true);
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Enter],
        "typing: no key pressed"
    );
}

/// The chip that had focus has it in the new window, the keypad's
/// first enabled key not.
#[test]
fn a_recreation_keeps_focus_on_r2s_chip() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    for letter in ["a", "c", "t"] {
        page.key(letter);
    }
    // From q: actor, then action.
    page.backtab();
    page.backtab();
    assert_eq!(page.last(), "ui-trace focus=identity-chip", "control");
    page.take();
    page.recreate(true);
    assert_eq!(page.last(), "ui-trace focus=identity-chip");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Chip("action".to_owned())]);
}

/// R3 kept with focus on Copy `PeerId` shows it there again, not on its
/// question.
#[test]
fn a_recreation_keeps_focus_on_r3s_copy() {
    use slint::platform::Key;
    let mut page = Identity::at_r3();
    page.key(Key::DownArrow);
    assert_eq!(page.last(), "ui-trace focus=identity-copy", "control");
    page.recreate(true);
    assert_eq!(page.last(), "ui-trace focus=identity-copy");
    page.key(Key::DownArrow);
    assert_eq!(page.last(), "ui-trace focus=identity-primary", "from Copy");
}

/// R2's discard dialog kept: focus on the action that had it, and
/// closing the dialog gives focus back to what had it before the
/// dialog, as in the window that opened it.
#[test]
fn a_recreation_keeps_focus_in_r2s_discard_dialog() {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    for letter in ["a", "c", "t"] {
        page.key(letter);
    }
    page.enter();
    assert_eq!(page.word(0), Some("act"), "control: a word entered");
    // From q, the first enabled key, to w, navigating.
    page.tab();
    page.key(Key::Escape);
    assert!(page.flow.discard_asked(), "control: the dialog shows");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-dialog-delete");
    page.take();
    page.recreate(true);
    assert_eq!(page.last(), "ui-trace focus=identity-dialog-delete");
    page.tab();
    assert_eq!(page.last(), "ui-trace focus=identity-dialog-keep");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Dialog(false)]);
    assert_eq!(page.last(), "ui-trace focus=identity-key", "back under it");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('w')], "w, navigating");
}

/// A page that hid takes its stop with it: shown again with no stop
/// focused (Welcome opens on none), the window holds no stop for a
/// recreation, and the next window opens the page as it would have.
#[test]
fn a_page_shown_again_holds_no_stop_of_the_last() {
    use interweave_human_ui_model::{IdentityFlow, Start};
    use slint::platform::Key;
    let mut page = Identity::at_r3();
    page.key(Key::DownArrow);
    assert!(page.view.identity_stop().is_some(), "control: Copy focused");
    page.view.show_identity(None);
    // The page's element goes once the tree is walked, as a real
    // window's next draw takes it away.
    let _ = ElementHandle::find_by_accessible_label(page.view.window(), "q").count();
    page.flow = IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::FirstRun { void_paper: false },
    );
    page.settle();
    assert_eq!(page.view.identity_stop(), None);
}

fn width(view: &View, px: f32) {
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(px, 640.0));
    common::phone_or_desktop_text(view.window().window(), px < 600.0);
}

/// A key kept into a window on the other side of 340, the keypad's
/// layout switch (section 4.3), is the same letter there: b in the
/// alphabetical sevens is b in QWERTY, and n back again, not the key at
/// its old place (#764 F1).
#[test]
fn a_recreation_across_the_layout_switch_keeps_the_letter() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    page.on_b_in_the_sevens();
    page.take();
    page.recreate_with(true, |view| width(view, 400.0));
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('b')], "b, not w");
    // The b taken off, then from b to n, QWERTY's next, and back to the
    // sevens.
    page.key(slint::platform::Key::Backspace);
    page.tab();
    page.take();
    page.recreate_with(true, |view| width(view, 330.0));
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('n')], "n, not y");
}

/// The discard dialog opened while typing gives typing back when it
/// closes, in the new window as in the old (#764 F2).
#[test]
fn a_recreation_keeps_the_dialogs_way_back_typing() {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    for letter in ["a", "c", "t"] {
        page.key(letter);
    }
    page.enter();
    assert_eq!(page.word(0), Some("act"), "control: a word entered");
    page.key("b");
    page.key(Key::Escape);
    assert!(page.flow.discard_asked(), "control: the dialog shows");
    page.take();
    page.recreate(true);
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Dialog(false)]);
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Enter],
        "typing: no key pressed"
    );
}

/// A kept stop the new page lacks leaves the page's opening focus: R2's
/// last grid position kept into a window whose text is over 130 %, where
/// the grid is one button, opens on the first enabled key, typing (#764
/// F2).
#[test]
fn a_kept_stop_the_page_lacks_leaves_its_opening_focus() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    // From the first key back to the grid's last position.
    page.backtab();
    assert!(
        page.last().starts_with("ui-trace focus=identity-slot"),
        "control: {}",
        page.last()
    );
    page.take();
    page.recreate_with(true, |view| {
        i_slint_core::window::WindowInner::from_pub(view.window().window())
            .context()
            .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(20.0)));
    });
    page.settle();
    assert_eq!(page.last(), "ui-trace focus=identity-key");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter], "typing: the opening");
}

/// A refused start's heading comes before a kept stop, and the stop it
/// left unused is no later page's: C2's `PeerId` page shown again holds
/// none (#764 F2 and its risk).
#[test]
fn a_heading_ask_comes_before_a_kept_stop_and_drops_it() {
    use interweave_human_ui_model::{IdentityFlow, ScreenId, Start};
    use interweave_human_ui_slint::{IdentityInput, apply_identity};
    use interweave_transport_api::TransportIdentity;
    let mut flow = IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::FirstRun { void_paper: false },
    );
    apply_identity(&mut flow, IdentityInput::Primary);
    let words: [&'static str; 24] = WORDS[..24].try_into().expect("24 words");
    let peer = TransportIdentity::parse("12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e")
        .expect("a PeerId");
    flow.created(words, peer, [8, 20]);
    // C2's words, then its PeerId page.
    for _ in 0..2 {
        apply_identity(&mut flow, IdentityInput::Primary);
    }
    assert_eq!(
        flow.screen(),
        ScreenId::C2PeerId,
        "control: the PeerId page"
    );
    let mut page = Identity::new(flow);
    // Off the title to a stop of its own.
    page.tab();
    let kept = page.last();
    assert_ne!(
        kept, "ui-trace focus=peer-id-heading",
        "control: off the title"
    );
    page.recreate_with(true, View::raise_identity_heading);
    assert_eq!(page.last(), "ui-trace focus=peer-id-heading");
    page.view.show_identity(None);
    let _ = ElementHandle::find_by_accessible_label(page.view.window(), "q").count();
    page.settle();
    assert_eq!(page.view.identity_stop(), None, "the kept stop went unused");
}

/// The dialog's way back to a key, kept into a window of the other
/// layout, is the same letter there (#764 F1).
#[test]
fn a_recreation_across_the_layout_switch_maps_the_dialogs_way_back() {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    width(&page.view, 330.0);
    page.settle();
    for letter in ["a", "c", "t"] {
        page.key(letter);
    }
    page.enter();
    assert_eq!(page.word(0), Some("act"), "control: a word entered");
    // a, the first enabled key in the sevens, then b, navigating.
    page.tab();
    page.key(Key::Escape);
    assert!(page.flow.discard_asked(), "control: the dialog shows");
    page.take();
    page.recreate_with(true, |view| width(view, 400.0));
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Dialog(false)]);
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('b')], "b, not w");
}

/// A kept stop handed to a page that left before it was ever built is no
/// later page's: the page shown next opens as it would have.
#[test]
fn a_kept_stop_no_page_took_goes_with_the_page() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    // q to w, navigating.
    page.tab();
    page.take();
    let shown = interweave_human_ui_slint::identity_page(&page.flow);
    page.recreate_with(true, move |view| {
        view.show_identity(Some(shown));
        view.show_identity(None);
        let _ = ElementHandle::find_by_accessible_label(view.window(), "q").count();
    });
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Enter], "typing: the opening");
}

/// A stop's Debug output names nothing of it: a key's index and its
/// layout would name a letter of the phrase (#764 F3).
#[test]
fn a_kept_stops_debug_says_nothing_of_it() {
    let mut page = Identity::at_r2();
    page.tab();
    assert_eq!(
        format!("{:?}", page.view.identity_stop()),
        "Some(IdentityStop(..))"
    );
}

/// The window's width crossing 340 says no stop of its own: Welcome,
/// which opens on none, holds none after it (#764 round 2, risk a); and
/// on R2 the key kept is the one focus stands on at the recreation,
/// which a live switch before it kept on its letter: b in the sevens,
/// b in QWERTY, b again.
#[test]
fn a_resize_across_the_layout_switch_says_no_stop() {
    use interweave_human_ui_model::{IdentityFlow, Start};
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::new(IdentityFlow::new(
        WORDS,
        interweave_profile_identity::FORMAT,
        Start::FirstRun { void_paper: false },
    ));
    width(&page.view, 330.0);
    page.settle();
    width(&page.view, 400.0);
    page.settle();
    assert_eq!(page.view.identity_stop(), None, "Welcome: no stop focused");

    // On to R2, through R1, in the same window.
    for input in [IdentityInput::Secondary, IdentityInput::Primary] {
        interweave_human_ui_slint::apply_identity(&mut page.flow, input);
    }
    assert_eq!(
        page.flow.screen(),
        interweave_human_ui_model::ScreenId::R2,
        "control: at R2"
    );
    width(&page.view, 330.0);
    page.settle();
    // a, the first enabled key in the sevens, then b; then wider, where
    // focus stands on b still.
    page.tab();
    width(&page.view, 400.0);
    page.settle();
    page.take();
    page.recreate_with(true, |view| width(view, 330.0));
    page.enter();
    assert_eq!(
        page.take(),
        [IdentityInput::Key('b')],
        "b, the key focused at the recreation"
    );
}

/// The dialog's way back keeps the layout it was saved in through a live
/// switch while the dialog shows: b saved in the sevens, the window
/// widened under the dialog, focus moved between its actions there, then
/// a recreation; Keep gives focus back to b, not w (#764 round 3 F4).
#[test]
fn a_dialogs_way_back_keeps_the_layout_it_was_saved_in() {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    width(&page.view, 330.0);
    page.settle();
    for letter in ["a", "c", "t"] {
        page.key(letter);
    }
    page.enter();
    assert_eq!(page.word(0), Some("act"), "control: a word entered");
    // a, the first enabled key in the sevens, then b, navigating.
    page.tab();
    page.key(Key::Escape);
    assert!(page.flow.discard_asked(), "control: the dialog shows");
    width(&page.view, 400.0);
    page.settle();
    // Keep to Delete and back, each stamped in QWERTY.
    page.tab();
    page.tab();
    assert_eq!(
        page.last(),
        "ui-trace focus=identity-dialog-keep",
        "control"
    );
    page.take();
    page.recreate_with(true, |view| width(view, 400.0));
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Dialog(false)]);
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('b')], "b, not w");
}

impl Identity {
    /// The event loop's turns after a resize, with no page shown again:
    /// a window that changes size renders no new page, as `settle`
    /// would hand it, so only the resize's own rules can move focus.
    /// What the page asked meanwhile is applied to the flow, so `take`
    /// and `typed` after it say what the resize did (#768 F1).
    fn turn(&mut self) {
        let _ = ElementHandle::find_by_accessible_label(self.view.window(), "q").count();
        for _ in 0..2 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
            slint::platform::update_timers_and_animations();
        }
        let _ = ElementHandle::find_by_accessible_label(self.view.window(), "q").count();
        let queued: Vec<_> = self.queued.borrow_mut().drain(..).collect();
        for input in queued {
            self.applied.push(input.clone());
            interweave_human_ui_slint::apply_identity(&mut self.flow, input);
        }
    }

    /// The window narrowed to 330 under the opening's q, kept on its
    /// letter there, then back along the sevens' reading order to b,
    /// navigating. The two sevens rows above q hold 14 keys, a and b
    /// begin the first.
    fn on_b_in_the_sevens(&mut self) {
        width(&self.view, 330.0);
        self.settle();
        for _ in 0..15 {
            self.backtab();
        }
    }
}

/// Which way focus is moved onto the key before the live switch.
#[derive(Clone, Copy)]
enum Mode {
    Navigating,
    Typing,
}

/// Section 4.3's live switch (acceptance 14): with focus on `letter`
/// -- b in the sevens, or w by one Tab from the opening's q in QWERTY
/// -- the window turns `to` wide across 340. Nothing is typed
/// or asked of the flow, and the trace says nothing but the key's focus;
/// the mode is the one focus had, and focus is on `letter`. Typing, an
/// Enter is the flow's; Left then moves to v, the key left of both b in
/// QWERTY and w in the sevens -- from the key at the same place (w in
/// QWERTY, b in the sevens) it would reach q or a.
fn a_live_switch_keeps(mut page: Identity, to: f32, letter: char, mode: Mode) {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: q");
    if letter == 'b' {
        page.on_b_in_the_sevens();
    } else {
        width(&page.view, 400.0);
        page.settle();
        page.tab();
    }
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: a key");
    if let Mode::Typing = mode {
        // A letter typed and taken back: typing, on the key Tab reached.
        page.key("c");
        page.key(Key::Backspace);
    }
    assert_eq!(page.typed(), "", "control: nothing typed");
    page.take();
    let said = page.said_count();
    width(&page.view, to);
    page.turn();
    assert_eq!(page.take(), [], "nothing asked of the flow");
    assert_eq!(page.typed(), "", "nothing typed");
    assert!(
        page.said.borrow()[said..]
            .iter()
            .all(|line| line == "ui-trace focus=identity-key"),
        "nothing said but the key's focus: {:?}",
        &page.said.borrow()[said..]
    );
    match mode {
        Mode::Navigating => {
            page.enter();
            assert_eq!(page.take(), [IdentityInput::Key(letter)], "the same letter");
        }
        Mode::Typing => {
            page.enter();
            assert_eq!(page.take(), [IdentityInput::Enter], "typing still");
            page.key(Key::LeftArrow);
            page.enter();
            assert_eq!(
                page.take(),
                [IdentityInput::Key('v')],
                "left of {letter}, in the layout it moved to"
            );
        }
    }
}

#[test]
fn a_live_switch_keeps_the_focused_keys_letter_r2_wider_navigating() {
    a_live_switch_keeps(Identity::at_r2(), 400.0, 'b', Mode::Navigating);
}

#[test]
fn a_live_switch_keeps_the_focused_keys_letter_r2_wider_typing() {
    a_live_switch_keeps(Identity::at_r2(), 400.0, 'b', Mode::Typing);
}

#[test]
fn a_live_switch_keeps_the_focused_keys_letter_r2_narrower_navigating() {
    a_live_switch_keeps(Identity::at_r2(), 330.0, 'w', Mode::Navigating);
}

#[test]
fn a_live_switch_keeps_the_focused_keys_letter_r2_narrower_typing() {
    a_live_switch_keeps(Identity::at_r2(), 330.0, 'w', Mode::Typing);
}

#[test]
fn a_live_switch_keeps_the_focused_keys_letter_c3_wider_navigating() {
    a_live_switch_keeps(Identity::at_c3(), 400.0, 'b', Mode::Navigating);
}

#[test]
fn a_live_switch_keeps_the_focused_keys_letter_c3_wider_typing() {
    a_live_switch_keeps(Identity::at_c3(), 400.0, 'b', Mode::Typing);
}

#[test]
fn a_live_switch_keeps_the_focused_keys_letter_c3_narrower_navigating() {
    a_live_switch_keeps(Identity::at_c3(), 330.0, 'w', Mode::Navigating);
}

#[test]
fn a_live_switch_keeps_the_focused_keys_letter_c3_narrower_typing() {
    a_live_switch_keeps(Identity::at_c3(), 330.0, 'w', Mode::Typing);
}

/// Two more letters kept across the switch, at the ends of their
/// layouts: p, the end of QWERTY's first row, narrowing, and z, the
/// sevens' last, widening. Focus is on the same letter after each
/// (#768 round 1, risk 2).
#[test]
fn a_live_switch_keeps_the_letters_at_the_layouts_ends() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    // q to p: nine on in QWERTY's first row.
    for _ in 0..9 {
        page.tab();
    }
    page.take();
    width(&page.view, 330.0);
    page.turn();
    assert_eq!(page.take(), [], "nothing asked of the flow");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('p')], "p in the sevens");
    page.key(slint::platform::Key::Backspace);
    // p, the sevens' sixteenth, to z, its twenty-sixth.
    for _ in 0..10 {
        page.tab();
    }
    page.take();
    width(&page.view, 400.0);
    page.turn();
    assert_eq!(page.take(), [], "nothing asked of the flow");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('z')], "z in QWERTY");
}

/// The width crossing 340 and back with one timer turn between: the
/// first crossing's key is wanted, not yet focused (it is focused at the
/// rebump, after the next draw), when the second comes, and focus ends
/// on the same letter: b, not x, the key at b's QWERTY place in the
/// sevens (#768 round 1, risk 1).
#[test]
fn a_live_switch_there_and_back_keeps_the_letter() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    page.on_b_in_the_sevens();
    page.take();
    width(&page.view, 400.0);
    // One timer turn and no draw: the switch's rule has run, its key is
    // wanted at the rebump.
    slint::platform::update_timers_and_animations();
    width(&page.view, 330.0);
    page.turn();
    page.turn();
    assert_eq!(page.take(), [], "nothing asked of the flow");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('b')], "b, not x");
}

/// A running window runs its timers before it draws, so in the turn a
/// crossing's rule runs the old layout's keys still stand. None takes
/// focus in that turn -- the stop said is the one before it -- where a
/// focus request then would land on the old key at the new place: x on
/// the way to b widening, v to w narrowing (measured with the key's
/// focus traced). After the draw, `letter` takes it (#768 round 2,
/// risk 1).
fn a_live_switch_takes_no_other_key_on_the_way(mut page: Identity, letter: char) {
    use interweave_human_ui_slint::IdentityInput;
    let to = if letter == 'b' {
        page.on_b_in_the_sevens();
        400.0
    } else {
        width(&page.view, 400.0);
        page.settle();
        page.tab();
        330.0
    };
    assert_eq!(page.last(), "ui-trace focus=identity-key", "control: a key");
    page.take();
    let before = page.view.identity_stop();
    assert!(before.is_some(), "control: a stop said");
    width(&page.view, to);
    slint::platform::update_timers_and_animations();
    assert_eq!(
        page.view.identity_stop(),
        before,
        "no key took focus before the draw"
    );
    page.turn();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key(letter)], "{letter}");
}

#[test]
fn a_live_switch_takes_no_other_key_on_the_way_wider() {
    a_live_switch_takes_no_other_key_on_the_way(Identity::at_r2(), 'b');
}

#[test]
fn a_live_switch_takes_no_other_key_on_the_way_narrower() {
    a_live_switch_takes_no_other_key_on_the_way(Identity::at_r2(), 'w');
}

/// The width crossing 340 after the dialog has opened over a focused
/// key and before its Keep, made only at the next draw, has taken
/// focus: focus goes to Keep, not back to a key under the dialog, and
/// the way back is the same letter (#768 round 2, risk 2). Keep's
/// focus reads `want-seg` alone, so this passes with the switch rule's
/// `want-seg` guard removed as well; the notice's case below needs it.
#[test]
fn a_live_switch_as_the_dialog_opens_leaves_focus_to_the_dialog() {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::{Key, WindowEvent};
    let mut page = Identity::at_r2();
    width(&page.view, 330.0);
    page.settle();
    for letter in ["a", "c", "t"] {
        page.key(letter);
    }
    page.enter();
    assert_eq!(page.word(0), Some("act"), "control: a word entered");
    // a, the first enabled key in the sevens, then b, navigating.
    page.tab();
    page.take();
    let escape: slint::SharedString = Key::Escape.into();
    let window = page.view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed {
        text: escape.clone(),
    });
    window.dispatch_event(WindowEvent::KeyReleased { text: escape });
    // The dialog's page shown and its rule run, then the width crossing
    // and its rule run in a turn with no time passed: the rebump that
    // focuses Keep is not yet due.
    let queued: Vec<_> = page.queued.borrow_mut().drain(..).collect();
    for input in queued {
        page.applied.push(input.clone());
        interweave_human_ui_slint::apply_identity(&mut page.flow, input);
    }
    assert!(page.flow.discard_asked(), "control: the dialog asked");
    page.take();
    page.view
        .show_identity(Some(interweave_human_ui_slint::identity_page(&page.flow)));
    slint::platform::update_timers_and_animations();
    width(&page.view, 400.0);
    slint::platform::update_timers_and_animations();
    page.settle();
    // Focus on Keep, said: an Enter alone would not show it, the
    // dialog answering Keep to an Enter on a key under it too.
    assert_eq!(page.last(), "ui-trace focus=identity-dialog-keep");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Dialog(false)], "Keep");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('b')], "b, not w");
}

/// A check's failure notice arriving while a key has focus, and the
/// width crossing 340 before the banner, made only at the next draw,
/// has taken focus: focus goes to the banner, the notice's own rule
/// (section 8), not to the key's letter in the new layout (#768 round
/// 3, F5). Mutation: the switch rule without its `want-seg` guard.
#[test]
fn a_live_switch_as_a_notice_arrives_leaves_focus_to_the_banner() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2_but_24(None);
    page.key("v");
    page.backtab();
    page.enter();
    assert_eq!(
        page.last(),
        "ui-trace focus=identity-primary",
        "control: 24 filled"
    );
    page.tab();
    tab_to(&mut page, "ui-trace focus=identity-key");
    page.take();
    // The check asked and failed, its page shown and its rule run, then
    // the width crossing and its rule run in a turn with no time passed:
    // the rebump that focuses the banner is not yet due.
    interweave_human_ui_slint::apply_identity(&mut page.flow, IdentityInput::Primary);
    page.flow.checked(None);
    page.view
        .show_identity(Some(interweave_human_ui_slint::identity_page(&page.flow)));
    slint::platform::update_timers_and_animations();
    width(&page.view, 330.0);
    slint::platform::update_timers_and_animations();
    page.turn();
    assert_eq!(page.last(), "ui-trace focus=identity-banner");
    assert_eq!(page.take(), [], "nothing asked of the flow");
}

/// With focus off the keypad, on `control`, a live switch across 340
/// either way leaves it there: no focus line is said and nothing is
/// asked of the flow; the caller's Enter then shows what is focused.
fn a_live_switch_holds(page: &mut Identity, control: &str) {
    for (from, to) in [(400.0, 330.0), (330.0, 400.0)] {
        width(&page.view, from);
        page.settle();
        page.focus_on(control);
        page.take();
        let said = page.said_count();
        width(&page.view, to);
        page.turn();
        assert_eq!(page.said_count(), said, "focus did not move: {control}");
        assert_eq!(page.take(), [], "nothing asked of the flow");
    }
}

/// A chip keeps focus through the switch (acceptance 14).
#[test]
fn a_live_switch_holds_a_focused_chip() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    for letter in ["a", "c", "t"] {
        page.key(letter);
    }
    a_live_switch_holds(&mut page, "chip");
    page.enter();
    assert!(
        matches!(page.take().as_slice(), [IdentityInput::Chip(_)]),
        "a chip pressed"
    );
}

/// A grid position keeps focus through the switch (acceptance 14).
#[test]
fn a_live_switch_holds_a_focused_position() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    a_live_switch_holds(&mut page, "slot:0");
    page.enter();
    assert!(
        page.take() == [IdentityInput::Slot(0)],
        "a position pressed"
    );
}

/// The delete key and the clear key keep focus through the switch
/// (acceptance 14): pressed after it, each takes back what it did
/// before, a letter or the word typed.
#[test]
fn a_live_switch_holds_the_focused_delete_and_clear_keys() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    for letter in ["a", "c", "t"] {
        page.key(letter);
    }
    a_live_switch_holds(&mut page, "delete");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Delete], "the delete key");
    a_live_switch_holds(&mut page, "clear");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Clear], "the clear key");
}

/// The grid's button, over 130 % font, keeps focus through the switch
/// (acceptance 14).
#[test]
fn a_live_switch_holds_the_focused_grid_button() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2();
    text_size(&mut page, 20.0);
    a_live_switch_holds(&mut page, "review");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Review(true)], "the full list");
}

/// The primary action keeps focus through the switch (acceptance 14):
/// on a full R2, Check my words.
#[test]
fn a_live_switch_holds_the_focused_primary() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2_but_24(None);
    take_word(&mut page.flow, WORDS[23]);
    page.settle();
    a_live_switch_holds(&mut page, "primary");
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Primary], "the check");
}

/// The dialog's way back across a live switch while it shows, with no
/// recreation: b saved in the sevens, the window widened under the
/// dialog, Keep gives focus back to b in QWERTY, not w.
#[test]
fn a_dialogs_way_back_across_a_live_switch_is_the_same_letter() {
    use interweave_human_ui_slint::IdentityInput;
    use slint::platform::Key;
    let mut page = Identity::at_r2();
    width(&page.view, 330.0);
    page.settle();
    for letter in ["a", "c", "t"] {
        page.key(letter);
    }
    page.enter();
    assert_eq!(page.word(0), Some("act"), "control: a word entered");
    // a, the first enabled key in the sevens, then b, navigating.
    page.tab();
    page.key(Key::Escape);
    assert!(page.flow.discard_asked(), "control: the dialog shows");
    width(&page.view, 400.0);
    page.settle();
    page.take();
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Dialog(false)]);
    page.enter();
    assert_eq!(page.take(), [IdentityInput::Key('b')], "b, not w");
}

/// A page shown again before a new notice's banner has taken focus --
/// a second render in the same turn, no time passed -- leaves focus to
/// the banner: the rebuild keeps the stop still wanted, not the key
/// focus stood on (j345).
#[test]
fn a_second_render_as_a_notice_arrives_leaves_focus_to_the_banner() {
    use interweave_human_ui_slint::IdentityInput;
    let mut page = Identity::at_r2_but_24(None);
    page.key("v");
    page.backtab();
    page.enter();
    assert_eq!(
        page.last(),
        "ui-trace focus=identity-primary",
        "control: 24 filled"
    );
    page.tab();
    tab_to(&mut page, "ui-trace focus=identity-key");
    page.take();
    interweave_human_ui_slint::apply_identity(&mut page.flow, IdentityInput::Primary);
    page.flow.checked(None);
    for _ in 0..2 {
        page.view
            .show_identity(Some(interweave_human_ui_slint::identity_page(&page.flow)));
        slint::platform::update_timers_and_animations();
    }
    page.turn();
    assert_eq!(page.last(), "ui-trace focus=identity-banner");
    assert_eq!(page.take(), [], "nothing asked of the flow");
}

/// Identities section 11, "Keys": a right-to-left window mirrors where
/// the controls stand and never their Tab order or reading order. R2's
/// full list has its own app bar, the arrow and a title that is no stop:
/// the arrow first in the tree in both directions. Mutation: the list's
/// arrow declared after the title under `root.rtl` again.
#[test]
fn bar_tab_order_the_full_lists_app_bar_is_the_same_right_to_left() {
    let walk = |rtl: bool| {
        let mut page = Identity::at_r2();
        // Over 130 % font the grid is one button, "Show all my words".
        text_size(&mut page, 28.0);
        page.view.window().set_rtl(rtl);
        page.settle();
        tab_to(&mut page, "ui-trace focus=identity-review");
        page.enter();
        assert!(page.flow.reviewing(), "control: the full list is open");
        let data = interweave_human_ui_slint::identity_page(&page.flow);
        let (back, title) = (
            text(UiText::AddClose).to_owned(),
            data.review_label.to_string(),
        );
        let x = |label: &str| {
            let found = ElementHandle::find_by_accessible_label(page.view.window(), label);
            found.last().expect("a control").absolute_position().x
        };
        assert_eq!(x(&back) > x(&title), rtl, "placed mirrored");
        let order = common::reading_order(page.view.window(), &[back.as_str(), title.as_str()]);
        let walk = common::tab_walk(
            page.view.window().window(),
            || page.view.window().get_focus_id().to_string(),
            || {
                for _ in 0..2 {
                    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(
                        10,
                    ));
                    slint::platform::update_timers_and_animations();
                }
            },
            6,
        );
        // Nothing declared later takes the pointer from the placed arrow:
        // a tap on it closes the list.
        let arrow = ElementHandle::find_by_accessible_label(page.view.window(), &back)
            .last()
            .expect("the arrow");
        common::tap(page.view.window().window(), &arrow);
        page.settle();
        assert!(
            !page.flow.reviewing(),
            "the arrow closes the list (rtl {rtl})"
        );
        (walk, order, back, title)
    };
    let ((ltr, ltr_order, back, title), (rtl, rtl_order, _, _)) = (walk(false), walk(true));
    common::assert_tab_order_unmirrored(&ltr, &rtl, &["identity-back", "identity-slot:0"]);
    assert_eq!(rtl_order, ltr_order, "the reading order, right to left");
    assert_eq!(ltr_order, [back, title]);
}
