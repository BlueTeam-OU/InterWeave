// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A focused text field scrolled out of view keeps its input method
//! (the plan's section 18, Met 2026-12-23: on Slint 1.19.1 such a field
//! keeps its focus, and whether its input method stays up with it was
//! measured on neither the desktop nor a phone).
//!
//! What is read here is what i-slint-core asks of the window's input
//! method: the testing backend records each request its window is given.
//! The platform side is not run. In Slint 1.19.1 the winit backend turns
//! `Disable` into `set_ime_allowed(false)` and the Android backend into
//! hiding the soft keyboard, and neither hides it on any other request
//! (a reading of each backend's `input_method_request`, not a
//! measurement); no desktop input method and no phone take part.

#![allow(clippy::expect_used, clippy::panic)]

mod common;

use i_slint_backend_testing::ElementHandle;
use i_slint_backend_testing::testing_backend::TestingWindow;
use i_slint_core::input::{InternalKeyEvent, KeyEvent, KeyEventType};
use i_slint_core::window::{InputMethodRequest, WindowInner};
use interweave_human_client_api::{
    AddressAnswer, AddressList, AddressOutcome, AddressRefused, TrustList,
};
use interweave_human_ui_model::{Intent, PeersInput, RuntimeHost, UiModel, UiText, placeholder_en};
use interweave_human_ui_slint::{View, ViewEvent};
use interweave_profile_identity::ProfileIdentity;
use slint::ComponentHandle as _;
use slint::platform::{Key, WindowEvent};

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

/// The requests the window's input method was given since the last
/// call, which empties the record.
fn take_requests(view: &View) -> Vec<InputMethodRequest> {
    WindowInner::from_pub(view.window().window())
        .window_adapter()
        .internal(i_slint_core::InternalToken)
        .and_then(|wa| (wa as &dyn core::any::Any).downcast_ref::<TestingWindow>())
        .map(|window| {
            let requests = window.ime_requests();
            window.clear_ime_requests();
            requests
        })
        .expect("the testing backend's window")
}

fn disables(requests: &[InputMethodRequest]) -> usize {
    requests
        .iter()
        .filter(|r| matches!(r, InputMethodRequest::Disable))
        .count()
}

/// The root's loop: take, apply, take again, until empty.
fn settle(view: &mut View, model: &mut UiModel) -> Vec<Intent> {
    let mut out = Vec::new();
    loop {
        let events = view.take_events(model);
        if events.is_empty() {
            view.render(model);
            return out;
        }
        for event in events {
            match event {
                ViewEvent::Intent(intent) => out.push(intent),
                ViewEvent::Peers(input) => out.extend(model.peers_input(input)),
                ViewEvent::DraftChanged { key, draft } => model.draft_changed(key, draft),
                other => panic!("not asked of this page: {other:?}"),
            }
        }
        view.render(model);
    }
}

fn press(view: &View, label: &str) {
    let found: Vec<ElementHandle> =
        ElementHandle::find_by_accessible_label(view.window(), label).collect();
    assert!(!found.is_empty(), "a control labelled {label:?}");
    found[0].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

/// The address field, while any of it is in view: the testing tree
/// leaves out what a Flickable clips whole.
fn field(view: &View) -> Option<ElementHandle> {
    ElementHandle::find_by_accessible_label(view.window(), text(UiText::AddressField))
        .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::TextInput))
}

/// The top of the add page's scroll area, in the window.
fn page_top(view: &View) -> f32 {
    i_slint_backend_testing::ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .find(|e| e.id().is_some_and(|id| id.ends_with("::peers-flick")))
        .expect("the Peers page's scroll area")
        .absolute_position()
        .y
}

/// Text the input method commits, delivered as the winit backend
/// delivers `Ime::Commit`.
fn commit(view: &View, text: &str) {
    let mut key_event = KeyEvent::default();
    key_event.text = text.into();
    view.window()
        .window()
        .dispatch_event(WindowEvent::internal(InternalKeyEvent {
            event_type: KeyEventType::CommitComposition,
            key_event,
            ..Default::default()
        }));
    slint::platform::update_timers_and_animations();
}

/// The add page in a small window, its long address refused, so the
/// field keeps the address and has the refusal under it: a page that
/// scrolls the field wholly out of view. The scan controls are the
/// Linux desktop's (an image file and the clipboard's image), and the
/// camera's, for room.
fn refused_add_page() -> (View, UiModel, String) {
    common::init_platform_once();
    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window().show().expect("shown");
    view.offer_scans(true, true, true);
    common::set_size(view.window(), 320.0, 320.0);
    let mut model = UiModel::new();
    let peer = || {
        ProfileIdentity::generate()
            .transport_identity()
            .expect("a peer")
    };
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::PeersTitle));
    assert_eq!(
        settle(&mut view, &mut model),
        vec![Intent::ReadTrust, Intent::ReadAddresses]
    );
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(peer()),
        allowed: vec![],
    }));
    model.addresses_read(Ok(AddressList::default()));
    view.render(&model);
    press(&view, text(UiText::AddAddress));
    assert!(settle(&mut view, &mut model).is_empty());
    let long = format!(
        "/ip4/203.0.113.7/tcp/4001/p2p/{}/p2p-circuit/p2p/{}",
        peer().as_str(),
        peer().as_str()
    );
    view.window().invoke_address_edited(long.clone().into());
    assert!(settle(&mut view, &mut model).is_empty());
    // The model's Add, as the page's button gives it: the button is
    // already below the fold of this window.
    assert_eq!(
        model.peers_input(PeersInput::Add),
        vec![Intent::AddAddresses(vec![long.clone()])]
    );
    model.addresses_added(
        std::slice::from_ref(&long),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Refused(AddressRefused::Grammar),
            list: Ok(AddressList::default()),
        }),
    );
    view.render(&model);
    assert!(settle(&mut view, &mut model).is_empty());
    (view, model, long)
}

/// The person clicks back into the refused address to mend it, wheels
/// the page down until the field is out of view, and the input method
/// then commits a character. On Slint 1.19.1 the input method is not
/// disabled by the scroll: it is updated with the field's moving cursor,
/// out of view too, and the commit lands in the field at its cursor;
/// that cursor change scrolls the field back into view (i-slint-core's
/// `TextInput` reveals its cursor on every cursor move). Tab away is what
/// disables it, once, which is also the control that the record is live.
#[test]
fn a_field_wheeled_out_of_view_keeps_its_input_method() {
    let (mut view, mut model, long) = refused_add_page();
    let at = field(&view).expect("the field, in view");
    take_requests(&view);
    common::tap(view.window().window(), &at);
    assert!(settle(&mut view, &mut model).is_empty());
    assert_eq!(view.window().get_focus_id().as_str(), "address-field");
    let focused = take_requests(&view);
    assert!(
        focused
            .iter()
            .any(|r| matches!(r, InputMethodRequest::Enable(_))),
        "control: the click enables the input method, got {focused:?}"
    );

    for _ in 0..10 {
        view.window()
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(160.0, 200.0),
                delta_x: 0.0,
                delta_y: -60.0,
            });
        slint::platform::update_timers_and_animations();
        assert!(settle(&mut view, &mut model).is_empty());
    }
    view.window()
        .window()
        .dispatch_event(WindowEvent::PointerExited);
    assert!(settle(&mut view, &mut model).is_empty());
    assert!(
        field(&view).is_none(),
        "control: the wheel took the field out of view"
    );
    let scrolled = take_requests(&view);
    assert_eq!(
        disables(&scrolled),
        0,
        "kept through the scroll: {scrolled:?}"
    );
    let Some(InputMethodRequest::Update(last)) = scrolled.last() else {
        panic!("the input method follows the field's cursor, got {scrolled:?}");
    };
    assert!(
        last.cursor_rect_origin.y + last.cursor_rect_size.height < page_top(&view),
        "the cursor it was given is out of view too: {last:?}"
    );

    commit(&view, "~");
    assert!(settle(&mut view, &mut model).is_empty());
    let typed = view.window().get_address_text();
    assert_eq!(
        typed.replace('~', ""),
        long,
        "the commit adds to the field and nothing else"
    );
    assert_eq!(
        typed.matches('~').count(),
        1,
        "the commit lands in the field"
    );
    assert!(
        field(&view).is_some(),
        "the commit brings the field back into view"
    );
    let committed = take_requests(&view);
    assert_eq!(
        disables(&committed),
        0,
        "kept through the commit: {committed:?}"
    );

    let tab: slint::SharedString = Key::Tab.into();
    let window = view.window().window();
    window.dispatch_event(WindowEvent::KeyPressed { text: tab.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text: tab });
    assert!(settle(&mut view, &mut model).is_empty());
    assert_ne!(view.window().get_focus_id().as_str(), "address-field");
    let left = take_requests(&view);
    assert_eq!(
        disables(&left),
        1,
        "control: leaving the field disables it, got {left:?}"
    );
}
