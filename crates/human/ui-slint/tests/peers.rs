// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Peers by address, drawn (`design/2026-10-22-add-a-peer.md`): the
//! window driven as a screen reader drives it, by each control's
//! accessible label and default action, its answers given as the facade
//! would hand them over. What the window shows and asks is checked; the
//! runtime's rules are not, and no platform's accessibility tool reads
//! this tree here.

#![allow(clippy::expect_used, clippy::panic)]

mod common;

use i_slint_backend_testing::ElementHandle;
use interweave_human_client_api::{
    AddressAnswer, AddressList, AddressOrigin, AddressOutcome, AddressRefused, PeerAddress,
    TrustList, TrustRow,
};
use interweave_human_ui_model::{
    HeldIdentity, HostText, IdentityKey, IdentityState, Intent, PeersInput, RuntimeHost,
    TrustChange, UiModel, UiText, fill, placeholder_en, short_peer,
};
use interweave_human_ui_slint::{View, ViewEvent};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::TransportIdentity;
use slint::{ComponentHandle as _, Model as _};

fn peer() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer")
}

fn at(p: &TransportIdentity) -> String {
    format!("/ip4/192.168.1.20/tcp/4001/p2p/{}", p.as_str())
}

fn added(p: &TransportIdentity) -> PeerAddress {
    PeerAddress {
        address: at(p),
        peer: Some(p.clone()),
        origin: AddressOrigin::AddedHere,
        dialled: true,
    }
}

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

fn view() -> View {
    common::init_platform_once();
    let view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window().show().expect("shown");
    view
}

/// The root's loop: take, apply, take again, until empty.
fn intents(view: &mut View, model: &mut UiModel) -> Vec<Intent> {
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

/// The window's announcement slots: they carry what is said, not an item
/// a person moves to.
fn announcement(e: &ElementHandle) -> bool {
    e.id()
        .is_some_and(|id| id.ends_with("announce-a") || id.ends_with("announce-b"))
}

fn labelled(view: &View, label: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(view.window(), label)
        .filter(|e| !announcement(e))
        .collect()
}

fn press(view: &View, label: &str) {
    let found = labelled(view, label);
    assert!(!found.is_empty(), "a control labelled {label:?}");
    found[0].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

/// Peers from the app's options, both lists read in.
fn open_peers(
    view: &mut View,
    model: &mut UiModel,
    me: &TransportIdentity,
    trusted: &[TransportIdentity],
    rows: &[PeerAddress],
) {
    press(view, text(UiText::AppOptions));
    press(view, text(UiText::PeersTitle));
    assert_eq!(
        intents(view, model),
        vec![Intent::ReadTrust, Intent::ReadAddresses]
    );
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: trusted.iter().cloned().map(TrustRow::added_here).collect(),
    }));
    model.addresses_read(Ok(AddressList {
        addresses: rows.to_vec(),
    }));
    view.render(model);
}

/// Each row says its peer in short, the host and port, what this device
/// does with the address, and where it comes from; a row needing trust
/// offers Trust.
#[test]
fn each_row_says_its_peer_host_state_and_origin() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, t, u) = (peer(), peer(), peer());
    let configured = PeerAddress {
        origin: AddressOrigin::Configured,
        ..added(&t)
    };
    open_peers(
        &mut view,
        &mut model,
        &me,
        std::slice::from_ref(&t),
        &[configured, added(&u)],
    );
    assert!(view.window().get_peers_page());
    let rows = view.window().get_peer_rows();
    let drawn: Vec<(String, String, String, String, bool, bool)> = (0..rows.row_count())
        .map(|i| {
            let r = rows.row_data(i).expect("a row");
            (
                r.peer.to_string(),
                r.host.to_string(),
                r.state.to_string(),
                r.origin.to_string(),
                r.needs_trust,
                r.removable,
            )
        })
        .collect();
    assert_eq!(
        drawn,
        vec![
            (
                short_peer(u.as_str()),
                "192.168.1.20:4001".to_owned(),
                text(UiText::PeerStateNeedsTrust).to_owned(),
                text(UiText::TrustAddedHere).to_owned(),
                true,
                true,
            ),
            (
                short_peer(t.as_str()),
                "192.168.1.20:4001".to_owned(),
                text(UiText::PeerStateTrusted).to_owned(),
                text(UiText::PeerFromConfig).to_owned(),
                false,
                false,
            ),
        ]
    );
    let menu = fill(text(UiText::PeerMenu), &[("peer", &short_peer(u.as_str()))]);
    assert_eq!(
        labelled(&view, &menu).len(),
        1,
        "each row's menu names its peer"
    );
}

/// A typed address goes out whole from the add page; its untrusted peer
/// gets a block naming the full `PeerId`, whose Trust is the confirmed
/// change.
#[test]
fn a_typed_address_is_added_and_its_peer_trusted_from_the_page() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, them) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    assert_eq!(
        view.window().get_peers_empty().as_str(),
        text(UiText::PeersEmpty)
    );
    press(&view, text(UiText::AddAddress));
    assert!(intents(&mut view, &mut model).is_empty());
    assert!(view.window().get_peers_add_open());
    view.window()
        .invoke_address_edited(format!("  {}\n", at(&them)).into());
    press(&view, text(UiText::AddAction));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::AddAddresses(vec![at(&them)])]
    );
    model.addresses_added(
        &[at(&them)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(them.clone()),
            },
            list: Ok(AddressList {
                addresses: vec![added(&them)],
            }),
        }),
    );
    view.render(&model);
    let short = short_peer(them.as_str());
    assert_eq!(
        view.window().get_add_result().as_str(),
        fill(text(UiText::AddedLineOne), &[("peer", &short)])
    );
    let blocks = view.window().get_trust_blocks();
    let block = blocks.row_data(0).expect("a block");
    assert_eq!(block.peer.as_str(), them.as_str(), "the full PeerId");
    assert_eq!(
        block.title.as_str(),
        fill(text(UiText::TrustStepTitle), &[("peer", &short)])
    );
    assert!(
        labelled(&view, them.as_str())
            .iter()
            .any(|e| e.accessible_label().as_deref() == Some(them.as_str()))
    );
    let trust = labelled(&view, text(UiText::TrustThisPeer));
    assert_eq!(trust.len(), 1, "one block, one Trust");
    assert_eq!(
        trust[0].accessible_description().as_deref(),
        Some(them.as_str())
    );
    trust[0].invoke_accessible_default_action();
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::SetTrust(TrustChange {
            peer: them,
            allowed: true
        })]
    );
}

/// An input method's word still being composed when Add is pressed: Slint
/// keeps it apart from the field's text, and a press on Add takes no
/// focus (`focus-on-click: false`), so Add read the field without it (A40
/// on an Android phone, Gboard holding the pasted address's last letters).
/// Add now commits the composition first (`commit-composition`,
/// src/composition.rs): the whole address is added, and the field's
/// composition is over. Mutation: remove `root.commit-composition(false);`
/// from Add's `pressed` -- the address is added without its last letters.
#[test]
fn add_ends_a_composition_in_the_address_field_before_it_reads_it() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, them) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id().as_str(), "address-field");
    let address = at(&them);
    let (typed, composing) = address.split_at(address.len() - 4);
    common::commit_typed(view.window().window(), typed);
    common::compose(view.window().window(), composing);
    assert_eq!(
        common::composition(view.window().window()).as_deref(),
        Some(composing),
        "the address's last characters are being composed in the focused field"
    );
    press(&view, text(UiText::AddAction));
    assert_eq!(
        common::composition(view.window().window()),
        None,
        "Add took focus off the field, its composition over"
    );
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::AddAddresses(vec![at(&them)])]
    );
}

/// A refusal is said under the field, naming the line and its reason;
/// nothing else is shown as done.
#[test]
fn a_refused_address_is_named_under_the_field() {
    let mut view = view();
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    let line = "/ip4/127.0.0.1/tcp/1/p2p/x".to_owned();
    view.window().invoke_address_edited(line.clone().into());
    press(&view, text(UiText::AddAction));
    let _ = intents(&mut view, &mut model);
    model.addresses_added(
        std::slice::from_ref(&line),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Refused(AddressRefused::SpecialUse),
            list: Ok(AddressList::default()),
        }),
    );
    view.render(&model);
    assert_eq!(
        view.window().get_field_note().as_str(),
        fill(
            text(UiText::AddRefused),
            &[("line", &line), ("reason", text(UiText::RefusedSpecialUse))]
        )
    );
    assert_eq!(view.window().get_add_result().as_str(), "");
    assert_eq!(view.window().get_address_text().as_str(), line, "kept");
}

/// Chats says it can reach no one while both lists are read and empty,
/// and its action opens Peers; an address read in hides it.
#[test]
fn the_no_reach_notice_opens_peers_and_goes_with_an_address() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, them) = (peer(), peer());
    let _ = model.trust_settings_mut().opened();
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me),
        allowed: Vec::new(),
    }));
    let _ = model.read_addresses();
    model.addresses_read(Ok(AddressList::default()));
    view.render(&model);
    assert!(view.window().get_no_reach_shown());
    assert_eq!(
        labelled(&view, text(UiText::NoReachNotice)).len(),
        1,
        "read by a screen reader"
    );
    press(&view, text(UiText::PeersTitle));
    let asked = intents(&mut view, &mut model);
    assert!(asked.contains(&Intent::ReadAddresses), "{asked:?}");
    assert!(view.window().get_peers_page());

    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&them)],
    }));
    view.render(&model);
    assert!(!view.window().get_no_reach_shown());
}

/// Remove from a row's menu goes out at once; its snackbar offers Undo,
/// which adds the address again.
#[test]
fn remove_from_a_rows_menu_offers_undo() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a)]);
    let menu = fill(text(UiText::PeerMenu), &[("peer", &short_peer(a.as_str()))]);
    press(&view, &menu);
    press(&view, text(UiText::RemoveAddress));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::RemoveAddress(at(&a))]
    );
    model.address_removed(
        &at(&a),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList::default()),
        }),
    );
    view.render(&model);
    assert!(view.window().get_peers_snack_shown());
    assert_eq!(
        view.window().get_peers_snack_text().as_str(),
        text(UiText::ConfirmAddressRemoved)
    );
    press(&view, text(UiText::Undo));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::AddAddresses(vec![at(&a)])]
    );
}

/// Every labelled element of `view` that is laid out lies inside the
/// window's width.
fn overflowing(view: &View, width: f32) -> Vec<String> {
    i_slint_backend_testing::ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .filter(|e| e.accessible_label().is_some_and(|l| !l.is_empty()) && e.size().width > 0.0)
        .filter(|e| !announcement(e))
        .filter(|e| e.absolute_position().x + e.size().width > width + 0.5)
        .map(|e| {
            format!(
                "{:?} at {} + {}",
                e.accessible_label(),
                e.absolute_position().x,
                e.size().width
            )
        })
        .collect()
}

/// A phone's narrowest window, 320 px: Peers with a configuration row and
/// an added one, then the add page with a refusal and a step-two block,
/// keep every element inside the window.
#[test]
fn peers_and_the_add_page_fit_a_320_px_window() {
    let mut view = view();
    let mut model = UiModel::new();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(320.0, 800.0));
    common::phone_text(view.window().window());
    slint::platform::update_timers_and_animations();
    let (me, c, a) = (peer(), peer(), peer());
    let configured = PeerAddress {
        origin: AddressOrigin::Configured,
        address: format!(
            "/ip6/2001:db8:85a3:8d3:1319:8a2e:370:7348/udp/4001/quic-v1/p2p/{}",
            c.as_str()
        ),
        ..added(&c)
    };
    open_peers(&mut view, &mut model, &me, &[], &[configured, added(&a)]);
    let menu = fill(text(UiText::PeerMenu), &[("peer", &short_peer(c.as_str()))]);
    press(&view, &menu);
    view.render(&model);
    assert_eq!(overflowing(&view, 320.0), Vec::<String>::new(), "Peers");

    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    let long = format!(
        "/ip4/203.0.113.7/tcp/4001/p2p/{}/p2p-circuit/p2p/{}",
        peer().as_str(),
        a.as_str()
    );
    view.window().invoke_address_edited(long.clone().into());
    press(&view, text(UiText::AddAction));
    let _ = intents(&mut view, &mut model);
    model.addresses_added(
        std::slice::from_ref(&long),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Refused(AddressRefused::Grammar),
            list: Ok(AddressList::default()),
        }),
    );
    view.render(&model);
    assert_eq!(overflowing(&view, 320.0), Vec::<String>::new(), "a refusal");
    // The refused line alone, never cut: it wraps over more lines than
    // the words above it take.
    let height = |id: &str| {
        let found: Vec<_> =
            ElementHandle::find_by_element_id(view.window(), &format!("RefusedLines::{id}"))
                .collect();
        assert_eq!(found.len(), 1, "{id}");
        found[0].size().height
    };
    assert!(
        height("line") > 1.5 * height("head"),
        "{} / {}",
        height("line"),
        height("head")
    );

    let them = peer();
    view.window().invoke_address_edited(at(&them).into());
    press(&view, text(UiText::AddAction));
    let _ = intents(&mut view, &mut model);
    model.addresses_added(
        &[at(&them)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(them.clone()),
            },
            list: Ok(AddressList {
                addresses: vec![added(&them)],
            }),
        }),
    );
    view.render(&model);
    assert_eq!(view.window().get_trust_blocks().row_count(), 1);
    assert_eq!(overflowing(&view, 320.0), Vec::<String>::new(), "step two");
}

/// A row's Trust opens the trust step for its peer alone: no field and
/// no Add above the block, so nothing drawn is a control a press would
/// not reach. Add an address draws step one.
#[test]
fn a_rows_trust_draws_the_trust_step_without_step_one() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, u) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&u)]);
    let row = view.window().get_peer_rows().row_data(0).expect("a row");
    assert!(row.needs_trust);
    view.window().invoke_row_trust(row.handle);
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_peers_add_open());
    assert_eq!(view.window().get_trust_blocks().row_count(), 1);
    assert!(!view.window().get_add_step_one());
    assert!(
        labelled(&view, text(UiText::AddAction)).is_empty(),
        "no Add above the trust step"
    );

    // A second window: the testing platform is set up once per thread.
    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window().show().expect("shown");
    let mut model = UiModel::new();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_add_step_one());
    assert!(!labelled(&view, text(UiText::AddAction)).is_empty());
}

/// The trust list unread: every row is drawn with no trust state, the
/// trust-unread line stands where the line on what trust means would,
/// and its Try again reads trust again (section 5.2's trust unread).
#[test]
fn an_unread_trust_list_draws_its_line_and_no_row_state() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, t) = (peer(), peer());
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::PeersTitle));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ReadTrust, Intent::ReadAddresses]
    );
    model
        .trust_settings_mut()
        .read(Err(interweave_human_client_api::TrustProblem::Unavailable));
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&t)],
    }));
    view.render(&model);

    let row = view.window().get_peer_rows().row_data(0).expect("a row");
    assert_eq!(row.state, "", "no trust state claimed");
    assert!(row.needs_trust, "Trust stays offered");
    assert_eq!(
        view.window().get_peers_trust_line(),
        text(UiText::PeersTrustUnread)
    );
    assert!(!labelled(&view, text(UiText::PeersTrustUnread)).is_empty());
    assert!(
        labelled(&view, text(UiText::PeersNoTrust)).is_empty(),
        "the trust line stands in its place"
    );
    for state in [UiText::PeerStateTrusted, UiText::PeerStateNeedsTrust] {
        assert!(labelled(&view, text(state)).is_empty());
    }

    press(&view, text(UiText::TryAgain));
    assert_eq!(intents(&mut view, &mut model), vec![Intent::ReadTrust]);
    model
        .trust_settings_mut()
        .read(Err(interweave_human_client_api::TrustProblem::Unavailable));
    let _ = model.peers_turn();
    view.render(&model);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "trust-retry",
        "failed again: focus stays on Try again"
    );
    press(&view, text(UiText::TryAgain));
    let _ = intents(&mut view, &mut model);
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me),
        allowed: vec![TrustRow::added_here(t)],
    }));
    let _ = model.peers_turn();
    view.render(&model);
    assert_eq!(view.window().get_peers_trust_line(), "");
    let row = view.window().get_peer_rows().row_data(0).expect("a row");
    assert_eq!(row.state, text(UiText::PeerStateTrusted));
}

/// A removal whose outcome is unknown puts keyboard focus on the
/// snackbar's Try again (design section 8), not where the row's menu was.
#[test]
fn an_unknown_removal_focuses_the_snackbars_try_again() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a)]);
    // Focus where the Remove's press leaves it, the removal's place
    // (section 5.2): the answer moves focus only from there.
    let menu = format!("row-menu:{}", row_handle(&view, &at(&a)));
    focus_on(&mut view, &mut model, &menu);
    let _ = model.peers_input(interweave_human_ui_model::PeersInput::Remove(at(&a)));
    model.address_removed(
        &at(&a),
        Err(
            interweave_human_client_api::AddressChangeFailure::Unconfirmed(
                interweave_human_client_api::AddressProblem::Unavailable,
            ),
        ),
    );
    assert_eq!(model.peers_turn(), Some(Intent::ReadAddresses));
    model.addresses_read(Err(
        interweave_human_client_api::AddressProblem::Unavailable,
    ));
    view.render(&model);
    // A focus moves on a timer's turn and is reported a turn later.
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    assert!(view.window().get_peers_snack_shown());
    assert!(
        view.window().get_peers_snack_action_shown(),
        "{:?}",
        view.window().get_peers_snack_text()
    );
    assert_eq!(
        view.window().get_focus_target().as_str(),
        "peers-snack-action"
    );
    // A render after it, as the root's turn makes: the id stands.
    view.render(&model);
    assert_eq!(view.window().get_focus_id().as_str(), "peers-snack-action");
}

/// The back arrow of the add page and of Show is `AddClose` (design
/// sections 5.3, 5.4, acceptance 7): each goes back to Peers, so it never
/// reads "Back to conversations", which the same arrow reads on Peers
/// itself, where it does go there. Each direction is walked: the arrow is
/// placed at the start side of the bar in each.
#[test]
fn the_add_and_show_pages_back_arrow_names_no_conversations() {
    let mut view = view();
    let mut model = UiModel::new();
    open_peers(&mut view, &mut model, &peer(), &[], &[]);
    for rtl in [false, true] {
        view.window().set_rtl(rtl);
        view.render(&model);
        back_arrow_names_no_conversations(&mut view, &mut model, rtl);
    }
}

fn back_arrow_names_no_conversations(view: &mut View, model: &mut UiModel, rtl: bool) {
    let on_peers = labelled(view, text(UiText::BackToConversations)).len();
    assert!(on_peers > 0, "Peers' arrow goes to the conversations");
    assert!(labelled(view, text(UiText::AddClose)).is_empty());

    press(view, text(UiText::AddAddress));
    let _ = intents(view, model);
    assert!(view.window().get_peers_add_open());
    assert_eq!(
        labelled(view, text(UiText::BackToConversations)).len(),
        on_peers - 1,
        "the add page's arrow no longer says conversations (rtl {rtl})"
    );
    press(view, text(UiText::AddClose));
    let _ = intents(view, model);
    for _ in 0..2 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    }
    view.render(model);
    assert!(!view.window().get_peers_add_open(), "back to Peers");
    assert!(
        view.window().get_peers_page(),
        "Peers, not the conversations"
    );
    assert_eq!(view.window().get_focus_id().as_str(), "add-address");
    assert!(labelled(view, text(UiText::AddClose)).is_empty());

    press(view, text(UiText::ShowMyAddress));
    let _ = intents(view, model);
    slint::platform::update_timers_and_animations();
    assert!(view.window().get_peers_show_open());
    assert_eq!(
        labelled(view, text(UiText::BackToConversations)).len(),
        on_peers - 1,
        "Show's arrow no longer says conversations (rtl {rtl})"
    );
    press(view, text(UiText::AddClose));
    let _ = intents(view, model);
    for _ in 0..2 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    }
    view.render(model);
    assert!(!view.window().get_peers_show_open(), "back to Peers");
    assert!(view.window().get_peers_page());
    assert_eq!(view.window().get_focus_id().as_str(), "show-my-address");
    assert!(labelled(view, text(UiText::AddClose)).is_empty());
}

/// Escape on the add page is its Back (design section 5.3), from
/// wherever focus is on it: on step one it discards the field and focus
/// goes to Add an address; on step two it is Done, and the page closes
/// with its snackbar.
#[test]
fn escape_on_the_add_page_is_its_back() {
    use slint::platform::{Key, WindowEvent};
    let escape = |view: &View| {
        let text: slint::SharedString = Key::Escape.into();
        let window = view.window().window();
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
    };
    let settle = |view: &mut View, model: &mut UiModel| {
        let _ = intents(view, model);
        for _ in 0..2 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        }
        view.render(model);
    };
    let mut view = view();
    let mut model = UiModel::new();
    let (me, u) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);

    // Step one, focus where opening the page put it.
    press(&view, text(UiText::AddAddress));
    settle(&mut view, &mut model);
    assert!(view.window().get_peers_add_open());
    assert!(!view.window().get_focus_id().is_empty());
    escape(&view);
    settle(&mut view, &mut model);
    assert!(!view.window().get_peers_add_open(), "step one discarded");
    assert_eq!(view.window().get_focus_id().as_str(), "add-address");

    // Step two, focus in a block: Done.
    press(&view, text(UiText::AddAddress));
    settle(&mut view, &mut model);
    let _ = model.peers_input(interweave_human_ui_model::PeersInput::FieldChanged(at(&u)));
    let _ = model.peers_input(interweave_human_ui_model::PeersInput::Add);
    model.addresses_added(
        &[at(&u)],
        Ok(interweave_human_client_api::AddressAnswer {
            outcome: interweave_human_client_api::AddressOutcome::Added {
                peer: Some(u.clone()),
            },
            list: Ok(AddressList {
                addresses: vec![added(&u)],
            }),
        }),
    );
    settle(&mut view, &mut model);
    assert_eq!(view.window().get_trust_blocks().row_count(), 1);
    escape(&view);
    settle(&mut view, &mut model);
    assert!(!view.window().get_peers_add_open(), "step two: Done");
    assert!(view.window().get_peers_snack_shown());
}

/// What step two draws and where focus lands (design sections 5.3 and
/// 8): a block decided by Not now keeps its Trust but not its Not now; a
/// Trust awaited gives way to its waiting line, which takes focus.
#[test]
fn step_two_draws_waiting_and_later_blocks_and_focus_lands() {
    use interweave_human_ui_model::PeersInput;
    let settle = |view: &mut View, model: &mut UiModel| {
        view.render(model);
        for _ in 0..2 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        }
        view.render(model);
    };
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    let two = format!("{}\n{}", at(&a), at(&b));
    let _ = model.peers_input(interweave_human_ui_model::PeersInput::ScanPressed(
        interweave_human_ui_model::ScanControl::Camera,
    ));
    let _ = model.peers_input(PeersInput::Scanned(two));
    model.addresses_added(
        &[at(&a), at(&b)],
        Ok(interweave_human_client_api::AddressAnswer {
            outcome: interweave_human_client_api::AddressOutcome::Added { peer: None },
            list: Ok(AddressList {
                addresses: vec![added(&a), added(&b)],
            }),
        }),
    );
    settle(&mut view, &mut model);
    let _ = model.peers_input(PeersInput::NotNow(a.clone()));
    settle(&mut view, &mut model);
    assert_eq!(
        labelled(&view, text(UiText::TrustThisPeer)).len(),
        2,
        "A, decided by Not now, keeps its Trust"
    );
    assert_eq!(
        labelled(&view, text(UiText::NotNow)).len(),
        1,
        "only B, undecided, has Not now"
    );
    let _ = model.peers_input(PeersInput::Trust(b.clone()));
    settle(&mut view, &mut model);
    let blocks = view.window().get_trust_blocks();
    let (first, second) = (
        blocks.row_data(0).expect("a"),
        blocks.row_data(1).expect("b"),
    );
    assert!(second.waiting, "B's Trust is awaited");
    assert!(
        !second.buttons,
        "B's Trust and Not now gave way to its line"
    );
    assert_eq!(
        second.state.as_str(),
        fill(
            text(UiText::TrustStepWaiting),
            &[("peer", &short_peer(b.as_str()))]
        )
    );
    assert!(
        first.later && first.buttons && first.trust_offered,
        "A keeps its Trust"
    );
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("block-state:{}", second.handle),
        "B's Trust pressed last: focus on its waiting line"
    );
}

/// An add refused as not permitted puts keyboard focus on the line under
/// Add, which says why (design section 8).
#[test]
fn a_barred_add_focuses_the_line_under_add() {
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    let _ = model.peers_input(PeersInput::FieldChanged(at(&a)));
    let _ = model.peers_input(PeersInput::Add);
    model.addresses_added(
        &[at(&a)],
        Err(interweave_human_client_api::AddressChangeFailure::NotMade(
            interweave_human_client_api::AddressProblem::NotPermitted,
        )),
    );
    view.render(&model);
    for _ in 0..2 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    }
    view.render(&model);
    assert_eq!(view.window().get_focus_id().as_str(), "add-note");
}

/// A row whose `PeerId` has contacts draws each name on its own line
/// above the short `PeerId`, each its own screen-reader item (design
/// section 5.2).
#[test]
fn a_rows_contact_names_are_drawn_one_per_line() {
    use interweave_human_ui_model::{ContactView, RouteView};
    let mut view = view();
    let mut model = UiModel::new();
    let (me, p) = (peer(), peer());
    let contact = |id: &str, name: &str, endpoint: &str| ContactView {
        contact_id: id.to_owned(),
        name: name.to_owned(),
        name_from_card: true,
        name_at: None,
        photo_from_card: None,
        photo_at: None,
        photo: None,
        routes: vec![RouteView {
            peer: p.clone(),
            endpoint: endpoint_id(endpoint),
            fingerprint: None,
        }],
    };
    model.contacts_listed(vec![
        contact("1", "Smith, John", "home"),
        contact("2", "Ann", "work"),
    ]);
    open_peers(&mut view, &mut model, &me, &[], &[added(&p)]);
    let row = view.window().get_peer_rows().row_data(0).expect("a row");
    let names: Vec<String> = (0..row.names.row_count())
        .map(|i| row.names.row_data(i).expect("a name").to_string())
        .collect();
    assert_eq!(names, vec!["Ann".to_owned(), "Smith, John".to_owned()]);
    // Each name its own screen-reader item, never one label joining them;
    // the row itself is named by its short PeerId.
    assert_eq!(labelled(&view, "Ann").len(), 1);
    assert_eq!(labelled(&view, "Smith, John").len(), 1);
    assert!(!labelled(&view, &short_peer(p.as_str())).is_empty());
}

/// An add left unknown and retried without a write keeps the same note,
/// which a live region hears no change in: the view says it again as
/// the render's announcement (design sections 5.7 and 8).
#[test]
fn an_unknown_add_retried_without_a_write_is_said_again() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    use interweave_human_ui_model::PeersInput;
    let slots = |view: &View| {
        (
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        )
    };
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    let _ = model.peers_input(PeersInput::FieldChanged(at(&a)));
    let _ = model.peers_input(PeersInput::Add);
    model.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = model.peers_turn();
    model.addresses_read(Err(AddressProblem::Unavailable));
    view.render(&model);
    let before = slots(&view);
    let _ = model.peers_input(PeersInput::Add);
    model.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    view.render(&model);
    let after = slots(&view);
    assert_ne!(after, before, "said again");
    let note = view.window().get_add_note().to_string();
    assert!(!note.is_empty());
    assert!(after.0 == note || after.1 == note, "{after:?} / {note}");
}

/// A trust step refused because another admin connection's later change
/// stands says so on its block, once the list read again does not list
/// the peer.
#[test]
fn a_superseded_trust_says_a_later_change_was_kept() {
    use interweave_human_client_api::{TrustList, TrustSetFailure};
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    let _ = model.peers_input(PeersInput::FieldChanged(at(&a)));
    let _ = model.peers_input(PeersInput::Add);
    model.addresses_added(
        &[at(&a)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            list: Ok(AddressList {
                addresses: vec![added(&a)],
            }),
        }),
    );
    let _ = model.peers_turn();
    view.render(&model);
    let change = TrustChange {
        peer: a.clone(),
        allowed: true,
    };
    let _ = model.peers_input(PeersInput::Trust(a.clone()));
    model
        .trust_settings_mut()
        .set(change, Err(TrustSetFailure::Superseded));
    let _ = model.peers_turn();
    assert_eq!(
        model.trust_settings_mut().take_reread(),
        Some(Intent::ReadTrust)
    );
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: Vec::new(),
    }));
    let _ = model.peers_turn();
    view.render(&model);
    let block = view.window().get_trust_blocks().row_data(0).expect("a");
    assert_eq!(
        block.problem.as_str(),
        fill(
            text(UiText::TrustStepSuperseded),
            &[("peer", &short_peer(a.as_str()))]
        )
    );
}

/// In the trust settings, a change refused because another admin
/// connection's later change stands says so, with the peer in full.
#[test]
fn a_superseded_change_in_the_settings_says_a_later_change_was_kept() {
    use interweave_human_client_api::{TrustList, TrustSetFailure};
    use interweave_human_ui_model::TrustInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::TrustHeading));
    let _ = intents(&mut view, &mut model);
    let settings = model.trust_settings_mut();
    // The read the page's opening sent, answered.
    settings.read(Ok(TrustList {
        local_peer: Some(me),
        allowed: Vec::new(),
    }));
    let _ = settings.input(TrustInput::EntryChanged(a.as_str().to_owned()));
    let _ = settings.input(TrustInput::ProposeAllow);
    let again = TrustChange {
        peer: a.clone(),
        allowed: true,
    };
    assert_eq!(
        settings.input(TrustInput::Confirm(again.clone())),
        Some(Intent::SetTrust(again.clone()))
    );
    settings.set(again, Err(TrustSetFailure::Superseded));
    view.render(&model);
    assert_eq!(
        view.window().get_trust_outcome().as_str(),
        text(UiText::TrustSuperseded).replace("{peer}", a.as_str())
    );
}

/// On Peers a trust step's outcome is its block's to say: a Trust whose
/// answer was lost and not read back, pressed again and failing before
/// it was sent, leaves the block unknown, focus on its line -- and the
/// trust settings' "nothing was changed", which is not known, is neither
/// announced nor left for the Trust page (design sections 5.7 and 8).
#[test]
fn a_pending_trust_retried_without_a_write_says_no_nothing_changed() {
    use interweave_human_client_api::{TrustProblem, TrustSetFailure};
    use interweave_human_ui_model::{BlockProblem, PeersInput};
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    let _ = model.peers_input(PeersInput::FieldChanged(at(&a)));
    let _ = model.peers_input(PeersInput::Add);
    model.addresses_added(
        &[at(&a)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            list: Ok(AddressList {
                addresses: vec![added(&a)],
            }),
        }),
    );
    let _ = model.peers_turn();
    view.render(&model);
    let change = TrustChange {
        peer: a.clone(),
        allowed: true,
    };
    let _ = model.peers_input(PeersInput::Trust(a.clone()));
    model.trust_settings_mut().set(
        change.clone(),
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    );
    let _ = model.peers_turn();
    view.render(&model);
    assert_eq!(
        model.trust_settings_mut().take_reread(),
        Some(Intent::ReadTrust)
    );
    model
        .trust_settings_mut()
        .read(Err(TrustProblem::Unavailable));
    let _ = model.peers_turn();
    view.render(&model);
    // The step's re-read failing is its block's to say: never the
    // settings' "open the trust settings again".
    let again = text(UiText::TrustNotReadAgain);
    for slot in [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ] {
        assert!(!slot.contains(again), "{slot:?}");
    }
    assert_eq!(
        intents(&mut view, &mut model),
        Vec::<Intent>::new(),
        "settled"
    );
    let _ = model.peers_input(PeersInput::Trust(a.clone()));
    model.trust_settings_mut().set(
        change,
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    let _ = model.peers_turn();
    view.render(&model);
    for _ in 0..2 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    }
    view.render(&model);
    let block = view.window().get_trust_blocks().row_data(0).expect("a");
    assert_eq!(
        model
            .peers()
            .blocks(model.trust_settings())
            .first()
            .and_then(|b| b.problem),
        Some(BlockProblem::Unknown)
    );
    let not_written = placeholder_en::trust_problem(RuntimeHost::Daemon, TrustProblem::Unavailable);
    for slot in [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ] {
        assert!(!slot.contains(not_written), "{slot:?}");
    }
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("block-problem:{}", block.handle)
    );
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::TrustHeading));
    let _ = intents(&mut view, &mut model);
    assert_eq!(view.window().get_trust_outcome().as_str(), "");
}

/// Focus asked for a row a read showed gone -- a row's trust step closing
/// after another administrator removed its address -- goes to the row
/// after its place, and the screen reader hears why first; a row still
/// there takes focus with nothing said (design section 8).
#[test]
fn a_row_gone_when_focus_returns_is_said_and_focus_goes_after_it() {
    row_focus_returns(true);
}

/// The control: the same row still listed takes focus, nothing said.
#[test]
fn a_row_still_there_when_focus_returns_takes_it_unsaid() {
    row_focus_returns(false);
}

fn row_focus_returns(removed: bool) {
    use interweave_human_ui_model::PeersInput;
    let settle = |view: &mut View, model: &mut UiModel| {
        view.render(model);
        for _ in 0..2 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        }
        view.render(model);
    };
    let gone = text(UiText::PeerRowGoneAfterAct);
    let slots = |view: &View| {
        [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ]
    };
    {
        let mut view = view();
        let mut model = UiModel::new();
        let (me, a, b, c) = (peer(), peer(), peer(), peer());
        // Added rows show newest first: C, B, A.
        open_peers(
            &mut view,
            &mut model,
            &me,
            &[],
            &[added(&a), added(&b), added(&c)],
        );
        let _ = model.peers_input(PeersInput::TrustRow(at(&b)));
        settle(&mut view, &mut model);
        if removed {
            model.addresses_read(Ok(AddressList {
                addresses: vec![added(&a), added(&c)],
            }));
        }
        let _ = model.peers_input(PeersInput::Close);
        settle(&mut view, &mut model);
        let rows = view.window().get_peer_rows();
        let handle = (0..rows.row_count())
            .filter_map(|i| rows.row_data(i))
            .find(|r| r.address.as_str() == at(if removed { &a } else { &b }))
            .expect("the row")
            .handle;
        assert_eq!(
            view.window().get_focus_id().as_str(),
            format!("row:{handle}"),
            "removed: {removed}"
        );
        let said = slots(&view).iter().any(|s| s.starts_with(gone));
        assert_eq!(said, removed, "{:?}", slots(&view));
    }
}

/// A trust outcome is said by where its change was made, not by the page
/// on show when its answer lands: a change confirmed in the trust
/// settings is announced and shown there even if Peers is open when it
/// is answered; a trust step's is its block's, so landing on the Trust
/// page says nothing and leaves nothing shown there.
#[test]
fn a_trust_outcome_is_said_where_its_change_was_made() {
    use interweave_human_client_api::{TrustProblem, TrustSetFailure};
    use interweave_human_ui_model::{PeersInput, TrustInput};
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    // No row on show while the Trust page is opened by its menu entry:
    // a row's Trust is labelled "Trust" too.
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let slots = |view: &View| {
        [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ]
    };
    let to_trust = |view: &mut View, model: &mut UiModel| {
        press(view, text(UiText::AppOptions));
        press(view, text(UiText::TrustHeading));
        let _ = intents(view, model);
    };
    let to_peers = |view: &mut View, model: &mut UiModel| {
        press(view, text(UiText::AppOptions));
        press(view, text(UiText::PeersTitle));
        let _ = intents(view, model);
    };

    // A trust read that fails while Peers is on show is its trust line's
    // to say, never the settings' "nothing was changed".
    assert_eq!(model.trust_settings_mut().opened(), Some(Intent::ReadTrust));
    model
        .trust_settings_mut()
        .read(Err(TrustProblem::Unavailable));
    view.render(&model);
    let unreachable = placeholder_en::trust_problem(RuntimeHost::Daemon, TrustProblem::Unavailable);
    assert!(
        !slots(&view).iter().any(|s| s.contains(unreachable)),
        "{:?}",
        slots(&view)
    );
    assert!(
        view.window().get_peers_trust_line() != "",
        "the line says it"
    );

    // Confirmed in the settings, answered while Peers is open.
    to_trust(&mut view, &mut model);
    let settings = model.trust_settings_mut();
    let _ = settings.input(TrustInput::EntryChanged(a.as_str().to_owned()));
    let _ = settings.input(TrustInput::ProposeAllow);
    let change = TrustChange {
        peer: a.clone(),
        allowed: true,
    };
    assert_eq!(
        settings.input(TrustInput::Confirm(change.clone())),
        Some(Intent::SetTrust(change.clone()))
    );
    to_peers(&mut view, &mut model);
    model
        .trust_settings_mut()
        .set(change, Err(TrustSetFailure::NotMade(TrustProblem::Refused)));
    view.render(&model);
    let refused = placeholder_en::trust_problem(RuntimeHost::Daemon, TrustProblem::Refused);
    assert!(
        slots(&view).iter().any(|s| s.contains(refused)),
        "announced: {:?}",
        slots(&view)
    );
    to_trust(&mut view, &mut model);
    assert_eq!(view.window().get_trust_outcome().as_str(), refused, "shown");

    // A trust step's Trust, answered once the Trust page is open.
    to_peers(&mut view, &mut model);
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&b)],
    }));
    view.render(&model);
    let _ = model.peers_input(PeersInput::TrustRow(at(&b)));
    let step = TrustChange {
        peer: b.clone(),
        allowed: true,
    };
    assert_eq!(
        model.peers_input(PeersInput::Trust(b.clone())),
        vec![Intent::SetTrust(step.clone())]
    );
    view.render(&model);
    to_trust(&mut view, &mut model);
    let before = slots(&view);
    model.trust_settings_mut().set(
        step,
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
    );
    view.render(&model);
    let not_written = placeholder_en::trust_problem(RuntimeHost::Daemon, TrustProblem::Unavailable);
    assert!(
        !slots(&view).iter().any(|s| s.contains(not_written)),
        "{before:?} -> {:?}",
        slots(&view)
    );
    assert_eq!(
        view.window().get_trust_outcome().as_str(),
        "",
        "nothing left"
    );

    // A trust step's answer made but not read back, its re-read on its way
    // as the Trust page opens and failing there: a read, said on that
    // page, which draws the list from before the change.
    to_peers(&mut view, &mut model);
    // The read the Trust page's opening sent, answered.
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: Vec::new(),
    }));
    let c = peer();
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&b), added(&c)],
    }));
    view.render(&model);
    // B's block takes its answer at the turn's end, then is let go.
    let _ = model.peers_turn();
    let _ = model.peers_input(PeersInput::NotNow(b.clone()));
    assert!(!model.peers().add_open());
    let _ = model.peers_input(PeersInput::TrustRow(at(&c)));
    let trusted = TrustChange {
        peer: c.clone(),
        allowed: true,
    };
    assert_eq!(
        model.peers_input(PeersInput::Trust(c.clone())),
        vec![Intent::SetTrust(trusted.clone())]
    );
    model.trust_settings_mut().set(
        trusted,
        Err(TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable)),
    );
    let _ = model.peers_turn();
    assert_eq!(
        model.trust_settings_mut().take_reread(),
        Some(Intent::ReadTrust)
    );
    to_trust(&mut view, &mut model);
    model
        .trust_settings_mut()
        .read(Err(TrustProblem::Unavailable));
    view.render(&model);
    let stale = text(UiText::TrustNotReadAgain);
    assert!(
        slots(&view).iter().any(|s| s.contains(stale)),
        "announced: {:?}",
        slots(&view)
    );
    assert_eq!(view.window().get_trust_outcome().as_str(), stale, "shown");
}

/// A refused add's words are drawn in three lines, as ux-designer-01
/// laid them out (REPLY 01a16704): what was not added, the refused line
/// alone in the code font, then why -- typed under the field, scanned
/// under the scan controls -- while each note's label is still the
/// whole sentence. Any other note is drawn as one sentence.
#[test]
fn a_refused_line_is_drawn_alone_between_its_words() {
    use interweave_human_ui_model::{PeersInput, Refusal};
    let mut view = view();
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    let own = at(&me);
    let _ = model.peers_input(PeersInput::FieldChanged(own.clone()));
    let _ = model.peers_input(PeersInput::Add);
    view.render(&model);
    let w = view.window();
    let sentence = fill(
        text(UiText::AddRefused),
        &[("line", &own), ("reason", text(UiText::RefusedOwnAddress))],
    );
    assert_eq!(w.get_field_note().as_str(), sentence, "the label");
    assert_eq!(w.get_refused_line().as_str(), own, "the line alone");
    assert_eq!(w.get_refused_head().as_str(), "Not added:");
    assert_eq!(
        w.get_refused_tail().as_str(),
        text(UiText::RefusedOwnAddress),
        "no full stop before the reason"
    );
    assert_eq!(
        labelled(&view, &sentence).len(),
        1,
        "one item reads the sentence"
    );
    assert!(labelled(&view, &own).is_empty(), "the line is drawn only");

    // Scanned: under the scan controls, the same three lines.
    let _ = model.peers_input(PeersInput::FieldChanged(String::new()));
    let code = format!("{}\n{own}", at(&peer()));
    let _ = model.peers_input(interweave_human_ui_model::PeersInput::ScanPressed(
        interweave_human_ui_model::ScanControl::Camera,
    ));
    let _ = model.scanned(&code);
    view.render(&model);
    let w = view.window();
    assert_eq!(w.get_scan_note().as_str(), sentence);
    assert_eq!(w.get_refused_line().as_str(), own);
    assert!(matches!(
        model.peers().add_page_note(),
        Some(interweave_human_ui_model::AddNote::Refused {
            why: Refusal::OwnAddress,
            ..
        })
    ));

    // Any other note: one sentence, no lines.
    let _ = model.peers_input(PeersInput::Add);
    view.render(&model);
    assert_eq!(view.window().get_refused_line().as_str(), "");
}

/// A refusal of the whole add -- the list off, a code of too many lines --
/// names no line (design section 5.3): it draws the lead
/// and the reason only, its label the two read together, and a typed one
/// leaves the caret at the field's end with nothing selected.
#[test]
fn a_refusal_of_the_whole_add_names_no_line() {
    use interweave_human_ui_model::{CODE_LINES, PeersInput, Refusal};
    let settle = |view: &mut View, model: &mut UiModel| {
        view.render(model);
        for _ in 0..2 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        }
        view.render(model);
    };
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    let line = at(&a);
    let _ = model.peers_input(PeersInput::FieldChanged(line.clone()));
    let _ = model.peers_input(PeersInput::Add);
    model.addresses_added(
        std::slice::from_ref(&line),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Refused(AddressRefused::ListOff),
            list: Ok(AddressList::default()),
        }),
    );
    settle(&mut view, &mut model);
    let w = view.window();
    let reason = text(UiText::RefusedListOff).to_owned();
    let label = format!("{} {reason}", text(UiText::AddRefusedLead));
    assert_eq!(w.get_field_note().as_str(), label, "lead and reason");
    assert_eq!(w.get_refused_head().as_str(), text(UiText::AddRefusedLead));
    assert_eq!(w.get_refused_line().as_str(), "", "no line named");
    assert_eq!(w.get_refused_tail().as_str(), reason);
    assert_eq!(labelled(&view, &label).len(), 1, "one item reads it");
    let end = i32::try_from(line.len()).expect("fits");
    assert_eq!(
        (w.get_address_select_from(), w.get_address_select_to()),
        (end, end),
        "the caret at the end, nothing selected"
    );
    assert_eq!(w.get_focus_id().as_str(), "address-field");

    // A code of too many lines: the same, under the scan controls.
    let _ = model.peers_input(PeersInput::FieldChanged(String::new()));
    let long: Vec<String> = (0..=CODE_LINES).map(|_| at(&peer())).collect();
    let _ = model.peers_input(interweave_human_ui_model::PeersInput::ScanPressed(
        interweave_human_ui_model::ScanControl::Camera,
    ));
    let _ = model.scanned(&long.join("\n"));
    view.render(&model);
    let w = view.window();
    assert!(matches!(
        model.peers().add_page_note(),
        Some(interweave_human_ui_model::AddNote::Refused {
            why: Refusal::TooMany,
            ..
        })
    ));
    assert_eq!(w.get_refused_line().as_str(), "", "no line named");
    assert!(
        w.get_scan_note()
            .as_str()
            .starts_with(text(UiText::AddRefusedLead)),
        "{}",
        w.get_scan_note()
    );
    assert!(!w.get_scan_note().contains(long[CODE_LINES].as_str()));
}

/// A read that lands after a focus request was drawn but before its
/// deferred move -- a row's trust step closed, then another
/// administrator's removal read in -- is judged again: focus goes to the
/// row after the gone row's place, else the one before, and the screen
/// reader hears why first, once for the request (design section 8).
#[test]
fn a_row_gone_before_its_focus_moves_is_said_and_focus_follows() {
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    open_peers(
        &mut view,
        &mut model,
        &me,
        &[],
        &[added(&a), added(&b), added(&c)],
    );
    let _ = model.peers_input(PeersInput::TrustRow(at(&b)));
    view.render(&model);
    let _ = model.peers_input(PeersInput::Close);
    // The return to B's row is drawn; its move waits for the next turn.
    view.render(&model);
    let gone = text(UiText::PeerRowGoneAfterAct);
    let slots = |view: &View| {
        [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ]
    };
    assert!(
        !slots(&view).iter().any(|s| s.contains(gone)),
        "B still listed"
    );
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&a), added(&c)],
    }));
    view.render(&model);
    assert!(
        slots(&view).iter().any(|s| s.starts_with(gone)),
        "{:?}",
        slots(&view)
    );
    // A second read before the move takes A too: focus follows to the
    // row before B's place, and nothing more is said for this request.
    let said = slots(&view);
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&c)],
    }));
    view.render(&model);
    assert_eq!(slots(&view), said, "said once");
    for _ in 0..3 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    }
    view.render(&model);
    let rows = view.window().get_peer_rows();
    let handle = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .find(|r| r.address.as_str() == at(&c))
        .expect("C's row")
        .handle;
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("row:{handle}"),
        "the row before B's place, A gone too"
    );
}

/// The view holds the field while an add is on its way, as the model
/// does (design section 5.3).
#[test]
fn the_field_is_read_only_while_its_add_is_on_its_way() {
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    view.render(&model);
    assert!(!view.window().get_peers_add_busy(), "free before the add");
    let _ = model.peers_input(PeersInput::FieldChanged(at(&a)));
    let _ = model.peers_input(PeersInput::Add);
    view.render(&model);
    assert!(view.window().get_peers_add_busy(), "held while on its way");
    model.addresses_added(
        &[at(&a)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Refused(AddressRefused::Grammar),
            list: Ok(AddressList::default()),
        }),
    );
    view.render(&model);
    assert!(!view.window().get_peers_add_busy(), "free once answered");
}

/// The trust line's Try again failing with the same words says the line
/// again, focus kept on Try again, each time (design section 8): the
/// settings' own outcome is not said on Peers, so nothing else would.
#[test]
fn a_trust_retry_that_fails_again_says_the_line_again() {
    use interweave_human_client_api::TrustProblem;
    use interweave_human_ui_model::PeersInput;
    let settle = |view: &mut View, model: &mut UiModel| {
        view.render(model);
        for _ in 0..2 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        }
        view.render(model);
    };
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a)]);
    let _ = model.trust_settings_mut().opened();
    model
        .trust_settings_mut()
        .read(Err(TrustProblem::Unavailable));
    settle(&mut view, &mut model);
    let line = text(UiText::PeersTrustUnread);
    assert_eq!(view.window().get_peers_trust_line().as_str(), line);
    for round in 0..2 {
        let before = [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ];
        assert_eq!(
            model.peers_input(PeersInput::TrustReadAgain),
            vec![Intent::ReadTrust]
        );
        model
            .trust_settings_mut()
            .read(Err(TrustProblem::Unavailable));
        let _ = model.peers_turn();
        settle(&mut view, &mut model);
        let after = [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ];
        assert_ne!(after, before, "round {round}: said again");
        assert!(after.iter().any(|s| s.contains(line)), "{after:?}");
        assert_eq!(view.window().get_focus_id().as_str(), "trust-retry");
    }
}

/// A note under the field is said once each time it is set, the first
/// time included, focus staying on the field or not (design section 5.3):
/// the field no longer carries it as its description, so a focus move
/// does not say it twice. The barred line under Add, which focus is sent
/// to, is not live, for the same reason.
#[test]
fn a_note_under_the_field_is_said_once_each_time_it_is_set() {
    use interweave_human_client_api::AddressProblem;
    use interweave_human_ui_model::PeersInput;
    let slots = |view: &View| {
        [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ]
    };
    let mut view = view();
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    view.render(&model);
    // Add with the field empty.
    let _ = model.peers_input(PeersInput::Add);
    view.render(&model);
    let needed = text(UiText::AddressNeeded);
    assert!(
        slots(&view).iter().any(|s| s == needed),
        "{:?}",
        slots(&view)
    );
    // This device's own address, twice: said the first time, and again.
    let own = at(&me);
    let _ = model.peers_input(PeersInput::FieldChanged(own.clone()));
    for round in 0..2 {
        let before = slots(&view);
        let _ = model.peers_input(PeersInput::Add);
        view.render(&model);
        let note = view.window().get_field_note().to_string();
        assert!(note.contains(&own), "{note}");
        assert_ne!(slots(&view), before, "round {round}: said");
        assert!(slots(&view).contains(&note), "{:?}", slots(&view));
    }
    let field = ElementHandle::find_by_accessible_label(view.window(), text(UiText::AddressField))
        .next()
        .expect("the field");
    assert_eq!(field.accessible_description(), None, "not carried");

    // Not permitted: the line under Add takes focus, and is not live.
    let _ = model.peers_input(PeersInput::FieldChanged(at(&peer())));
    let _ = model.peers_input(PeersInput::Add);
    let line = model.peers().field().to_owned();
    model.addresses_added(
        &[line],
        Err(interweave_human_client_api::AddressChangeFailure::NotMade(
            AddressProblem::NotPermitted,
        )),
    );
    view.render(&model);
    assert!(!view.window().get_add_note_live());
}

/// Focus on a row, or a control of it, however it got there -- here
/// landed back after a row's trust step closed, or on a failed removal's
/// menu -- and a later read drops that row: focus goes to the row after
/// its place, `PeerRowGone` said first (design section 8's second
/// row-gone row). Focus the person moved elsewhere stays, nothing said.
#[test]
fn a_focused_row_a_later_read_drops_is_said_and_focus_follows() {
    row_held_then_dropped(Held::TrustStep);
}

/// The menu of a row whose removal failed, focused, then dropped.
#[test]
fn a_focused_row_menu_a_later_read_drops_is_said_and_focus_follows() {
    row_held_then_dropped(Held::RemoveFailed);
}

/// A row the person reached by Tab or pointer, with no act on it.
#[test]
fn a_row_reached_without_an_act_a_later_read_drops_is_said() {
    row_held_then_dropped(Held::Reached);
}

/// A control of such a row -- its Trust -- reached the same way.
#[test]
fn a_row_control_reached_without_an_act_a_later_read_drops_is_said() {
    row_held_then_dropped(Held::ReachedTrust);
}

/// The control: the person moved focus elsewhere before the read.
#[test]
fn a_dropped_row_focus_moved_from_is_left_alone() {
    row_held_then_dropped(Held::MovedAway);
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    TrustStep,
    RemoveFailed,
    Reached,
    ReachedTrust,
    MovedAway,
}

fn row_held_then_dropped(held: Held) {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    use interweave_human_ui_model::PeersInput;
    let settle = |view: &mut View, model: &mut UiModel| {
        view.render(model);
        for _ in 0..3 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        }
        view.render(model);
    };
    let slots = |view: &View| {
        [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ]
    };
    let handle_of = |view: &View, address: &str| {
        let rows = view.window().get_peer_rows();
        (0..rows.row_count())
            .filter_map(|i| rows.row_data(i))
            .find(|r| r.address.as_str() == address)
            .expect("the row")
            .handle
    };
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    open_peers(
        &mut view,
        &mut model,
        &me,
        &[],
        &[added(&a), added(&b), added(&c)],
    );
    let b_handle = handle_of(&view, &at(&b));
    match held {
        Held::TrustStep | Held::MovedAway => {
            let _ = model.peers_input(PeersInput::TrustRow(at(&b)));
            settle(&mut view, &mut model);
            let _ = model.peers_input(PeersInput::NotNow(b.clone()));
            settle(&mut view, &mut model);
            assert_eq!(
                view.window().get_focus_id().as_str(),
                format!("row:{b_handle}"),
                "landed on B"
            );
        }
        Held::RemoveFailed => {
            // Where a Remove's press leaves it: the answer moves focus
            // only from the removal's place (section 5.2).
            focus_on(&mut view, &mut model, &format!("row-menu:{b_handle}"));
            let _ = model.peers_input(PeersInput::Remove(at(&b)));
            model.address_removed(
                &at(&b),
                Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
            );
            settle(&mut view, &mut model);
            assert_eq!(
                view.window().get_focus_id().as_str(),
                format!("row-menu:{b_handle}"),
                "landed on B's menu"
            );
        }
        // Focus moved to the row or its Trust by the view itself, as a
        // Tab or a pointer moves it, with no request of the model's: the
        // control's own focused handler names it.
        Held::Reached | Held::ReachedTrust => {
            settle(&mut view, &mut model);
            let key = if held == Held::Reached {
                "row"
            } else {
                "row-trust"
            };
            let key = format!("{key}:{b_handle}");
            view.window().set_focus_target(key.clone().into());
            view.window()
                .set_focus_seq(view.window().get_focus_seq().wrapping_add(1));
            settle(&mut view, &mut model);
            assert_eq!(view.window().get_focus_id().as_str(), key, "on B");
        }
    }
    if held == Held::MovedAway {
        view.window().set_focus_id("add-address".into());
    }
    let before = slots(&view);
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&a), added(&c)],
    }));
    view.render(&model);
    if held == Held::MovedAway {
        assert_eq!(slots(&view), before, "nothing said");
        settle(&mut view, &mut model);
        assert_eq!(view.window().get_focus_id().as_str(), "add-address");
        return;
    }
    let gone = text(UiText::PeerRowGone);
    assert!(
        slots(&view).iter().any(|s| s.starts_with(gone)),
        "{:?}",
        slots(&view)
    );
    settle(&mut view, &mut model);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("row:{}", handle_of(&view, &at(&a))),
        "the row after B's place"
    );
}

/// A removal left unknown, its snackbar leaving with focus on its Try
/// again: focus waits on that row's menu button while the list is read
/// again, and the read decides it by where focus is when it answers
/// (design section 8) -- still on the row, as Remove done without it
/// (the row after it) or `RemoveFailed` with it (its menu button);
/// moved elsewhere, it stays. Neither row-gone text is said.
#[test]
fn a_removal_read_back_without_its_row_moves_focus_from_it_unsaid() {
    removal_read_back(false, false);
}

/// The same read back listing the row: `RemoveFailed`, focus on the
/// row's menu button.
#[test]
fn a_removal_read_back_with_its_row_keeps_focus_on_its_menu() {
    removal_read_back(true, false);
}

/// The control: focus moved elsewhere before the read answered stays.
#[test]
fn a_removal_read_back_leaves_focus_moved_elsewhere() {
    removal_read_back(false, true);
}

fn removal_read_back(kept: bool, moved: bool) {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    use interweave_human_ui_model::PeersInput;
    let case = format!("kept {kept}, moved {moved}");
    let settle = |view: &mut View, model: &mut UiModel| {
        view.render(model);
        for _ in 0..3 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        }
        view.render(model);
    };
    let handle_of = |view: &View, address: &str| {
        let rows = view.window().get_peer_rows();
        (0..rows.row_count())
            .filter_map(|i| rows.row_data(i))
            .find(|r| r.address.as_str() == address)
            .expect("the row")
            .handle
    };
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    open_peers(
        &mut view,
        &mut model,
        &me,
        &[],
        &[added(&a), added(&b), added(&c)],
    );
    let b_handle = handle_of(&view, &at(&b));
    // Focus where the Remove's press leaves it, the removal's place
    // (section 5.2): the answer moves focus only from there.
    let menu = format!("row-menu:{}", row_handle(&view, &at(&b)));
    focus_on(&mut view, &mut model, &menu);
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = model.peers_turn();
    model.addresses_read(Err(AddressProblem::Unavailable));
    settle(&mut view, &mut model);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "peers-snack-action",
        "{case}: on Try again"
    );
    let id = view.window().get_peers_snack_id();
    view.window().invoke_peers_snack_closed(id);
    let _ = intents(&mut view, &mut model);
    settle(&mut view, &mut model);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("row-menu:{b_handle}"),
        "{case}: B's menu button while it reads"
    );
    if moved {
        view.window().set_focus_target("add-address".into());
        view.window()
            .set_focus_seq(view.window().get_focus_seq().wrapping_add(1));
        settle(&mut view, &mut model);
        assert_eq!(view.window().get_focus_id().as_str(), "add-address");
    }
    let rows = if kept {
        vec![added(&a), added(&b), added(&c)]
    } else {
        vec![added(&a), added(&c)]
    };
    let said = [text(UiText::PeerRowGone), text(UiText::PeerRowGoneAfterAct)];
    assert_eq!(model.peers_turn(), Some(Intent::ReadAddresses), "{case}");
    model.addresses_read(Ok(AddressList { addresses: rows }));
    view.render(&model);
    for slot in [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ] {
        assert!(
            !said.iter().any(|gone| slot.contains(gone)),
            "{case}: {slot}"
        );
    }
    settle(&mut view, &mut model);
    let wanted = match (kept, moved) {
        (_, true) => "add-address".to_owned(),
        (true, false) => format!("row-menu:{b_handle}"),
        (false, false) => format!("row:{}", handle_of(&view, &at(&a))),
    };
    assert_eq!(view.window().get_focus_id().as_str(), wanted, "{case}");
}

fn settle_view(view: &mut View, model: &mut UiModel) {
    view.render(model);
    for _ in 0..3 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    }
    view.render(model);
}

fn row_handle(view: &View, address: &str) -> i32 {
    let rows = view.window().get_peer_rows();
    (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .find(|r| r.address.as_str() == address)
        .expect("the row")
        .handle
}

/// A removal left unknown, focus moved off its Try again before its
/// snackbar goes, `focus-id` left naming the action (no control having
/// rewritten it): the action's own focus says it was not there, so
/// focus is sent to no row menu (design section 8: focus anywhere else
/// stays).
#[test]
fn a_stale_focus_id_alone_sends_no_focus_to_the_row_menu() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    // Focus where the Remove's press leaves it, the removal's place
    // (section 5.2): the answer moves focus only from there.
    let menu = format!("row-menu:{}", row_handle(&view, &at(&b)));
    focus_on(&mut view, &mut model, &menu);
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = model.peers_turn();
    model.addresses_read(Err(AddressProblem::Unavailable));
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id().as_str(), "peers-snack-action");
    view.window().set_focus_target("add-address".into());
    view.window()
        .set_focus_seq(view.window().get_focus_seq().wrapping_add(1));
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id().as_str(), "add-address");
    // The stale record: what a control with no focus handler would leave.
    view.window().set_focus_id("peers-snack-action".into());
    let id = view.window().get_peers_snack_id();
    view.window().invoke_peers_snack_closed(id);
    let _ = intents(&mut view, &mut model);
    assert_ne!(
        model.peers().focus().0,
        Some(interweave_human_ui_model::PeersFocus::RowMenu(at(&b))),
        "no row menu asked"
    );
}

/// Focus on a row a read drops is sent to the row after its place; a
/// second read dropping that row too before the move applies sends it
/// on from the first row's place, said once (design section 8).
#[test]
fn a_scheduled_move_whose_target_a_read_drops_is_aimed_again() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    open_peers(
        &mut view,
        &mut model,
        &me,
        &[],
        &[added(&a), added(&b), added(&c)],
    );
    settle_view(&mut view, &mut model);
    let (b_handle, c_handle) = (row_handle(&view, &at(&b)), row_handle(&view, &at(&c)));
    let key = format!("row:{b_handle}");
    view.window().set_focus_target(key.clone().into());
    view.window()
        .set_focus_seq(view.window().get_focus_seq().wrapping_add(1));
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id().as_str(), key, "on B");
    let slots = |view: &View| {
        [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ]
    };
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&a), added(&c)],
    }));
    view.render(&model);
    let said = slots(&view);
    assert!(
        said.iter()
            .any(|s| s.starts_with(text(UiText::PeerRowGone))),
        "{said:?}"
    );
    // Before the move to A applies, A goes too.
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&c)],
    }));
    view.render(&model);
    assert_eq!(slots(&view), said, "said once");
    settle_view(&mut view, &mut model);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("row:{c_handle}"),
        "from B's place: none after, C before"
    );
}

/// An Undo refused by name shows that refusal's own words, and no Try
/// again (design section 5.2).
#[test]
fn an_undo_refused_by_name_is_drawn_in_its_own_words_without_an_action() {
    use interweave_human_client_api::{AddressAnswer, AddressOutcome, AddressRefused};
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&me)]);
    let _ = model.peers_input(PeersInput::Remove(at(&me)));
    model.address_removed(
        &at(&me),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList {
                addresses: vec![added(&a)],
            }),
        }),
    );
    let _ = model.peers_input(PeersInput::Undo);
    model.addresses_added(
        &[at(&me)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Refused(AddressRefused::OwnPeer),
            list: Ok(AddressList {
                addresses: vec![added(&a)],
            }),
        }),
    );
    view.render(&model);
    assert_eq!(
        view.window().get_peers_snack_text().as_str(),
        text(UiText::RefusedOwnAddress)
    );
    assert!(!view.window().get_peers_snack_action_shown());
}

/// A new snackbar's action holds no focus until it takes it: a record
/// left true by an earlier snackbar that went from under focus does not
/// carry over to one whose action is never focused -- here a removal's,
/// which sends focus to the next row.
#[test]
fn a_new_snackbar_starts_with_its_action_unfocused() {
    use interweave_human_client_api::{AddressAnswer, AddressOutcome};
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    view.window().set_peers_snack_action_focused(true);
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.address_removed(
        &at(&b),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList {
                addresses: vec![added(&a)],
            }),
        }),
    );
    settle_view(&mut view, &mut model);
    assert!(view.window().get_peers_snack_shown());
    assert!(!view.window().get_peers_snack_action_focused());
}

/// A removal left unknown, its Try again pressed from the snackbar and
/// writing nothing: the new snackbar comes up on the same focused action
/// (design section 8: a Try again that writes nothing stays on Try
/// again). When it goes, focus that was on that Try again still waits on
/// the row's menu button while the list is read again.
#[test]
fn a_try_again_that_writes_nothing_keeps_its_action_focused_for_the_read_back() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    // Focus where the Remove's press leaves it, the removal's place
    // (section 5.2): the answer moves focus only from there.
    let menu = format!("row-menu:{}", row_handle(&view, &at(&b)));
    focus_on(&mut view, &mut model, &menu);
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = model.peers_turn();
    model.addresses_read(Err(AddressProblem::Unavailable));
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id().as_str(), "peers-snack-action");
    let first = view.window().get_peers_snack_id();
    view.window().invoke_peers_snack_pressed(first);
    let asked = intents(&mut view, &mut model);
    assert_eq!(asked, vec![Intent::RemoveAddress(at(&b))], "Try again");
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    settle_view(&mut view, &mut model);
    let second = view.window().get_peers_snack_id();
    assert_ne!(second, first, "a new snackbar");
    assert_eq!(view.window().get_focus_id().as_str(), "peers-snack-action");
    view.window().invoke_peers_snack_closed(second);
    let _ = intents(&mut view, &mut model);
    assert_eq!(
        model.peers().focus().0,
        Some(interweave_human_ui_model::PeersFocus::RowMenu(at(&b))),
        "on B's menu button while it reads"
    );
}

/// A snackbar whose action holds focus goes from under it: a render
/// between its closing and the take destroys the action, and its record
/// still says focus was there, so focus waits on the row's menu button
/// (design section 8).
#[test]
fn a_snackbar_gone_before_its_close_is_taken_still_reports_its_focus() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    // Focus where the Remove's press leaves it, the removal's place
    // (section 5.2): the answer moves focus only from there.
    let menu = format!("row-menu:{}", row_handle(&view, &at(&b)));
    focus_on(&mut view, &mut model, &menu);
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = model.peers_turn();
    model.addresses_read(Err(AddressProblem::Unavailable));
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id().as_str(), "peers-snack-action");
    view.window()
        .invoke_peers_snack_closed(view.window().get_peers_snack_id());
    settle_view(&mut view, &mut model);
    assert!(
        !view.window().get_peers_snack_shown(),
        "gone before the take"
    );
    let _ = intents(&mut view, &mut model);
    assert_eq!(
        model.peers().focus().0,
        Some(interweave_human_ui_model::PeersFocus::RowMenu(at(&b)))
    );
}

/// A row's menu open when the add page or a row's trust step covers the
/// list: the menu goes with the list, so one Back closes the page (design
/// section 5.3), not a menu that is no longer drawn, and focus goes where
/// closing the page sends it (section 8): Add an address, or the row.
#[test]
fn a_row_menu_open_under_the_add_page_leaves_back_to_the_page() {
    row_menu_under_a_page(Under::AddPage, Close::Back);
}

/// The same with a row's trust step opened over the open menu.
#[test]
fn a_row_menu_open_under_a_trust_step_leaves_back_to_the_page() {
    row_menu_under_a_page(Under::TrustStep, Close::Back);
}

/// The page closed by its own back arrow instead: the menu does not come
/// back with the rows to take focus from where closing sends it.
#[test]
fn a_row_menu_covered_by_a_page_does_not_come_back_when_it_closes() {
    row_menu_under_a_page(Under::AddPage, Close::Arrow);
}

#[derive(Clone, Copy, PartialEq)]
enum Under {
    AddPage,
    TrustStep,
}

#[derive(Clone, Copy, PartialEq)]
enum Close {
    Back,
    Arrow,
}

fn row_menu_under_a_page(under: Under, close: Close) {
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    settle_view(&mut view, &mut model);
    let (a_handle, b_handle) = (row_handle(&view, &at(&a)), row_handle(&view, &at(&b)));
    view.window().set_peer_menu(a_handle);
    if under == Under::TrustStep {
        let _ = model.peers_input(PeersInput::TrustRow(at(&b)));
    } else {
        press(&view, text(UiText::AddAddress));
        let _ = intents(&mut view, &mut model);
    }
    settle_view(&mut view, &mut model);
    assert!(view.window().get_peers_add_open(), "the page is open");
    assert_eq!(
        view.window().get_peer_menu(),
        -1,
        "the menu went with the list"
    );
    match close {
        Close::Back => assert!(view.back(), "Back taken"),
        Close::Arrow => {
            let _ = model.peers_input(PeersInput::Close);
        }
    }
    let _ = intents(&mut view, &mut model);
    settle_view(&mut view, &mut model);
    settle_view(&mut view, &mut model);
    assert!(
        !view.window().get_peers_add_open(),
        "one Back closes the page"
    );
    assert_eq!(view.window().get_peer_menu(), -1, "no menu back");
    let wanted = match under {
        Under::AddPage => "add-address".to_owned(),
        Under::TrustStep => format!("row:{b_handle}"),
    };
    assert_eq!(view.window().get_focus_id().as_str(), wanted);
}

/// A row's menu open while focus is on another row, and a read drops the
/// menu's row: the menu goes with it, so Back is not spent closing a menu
/// no one sees, and focus stays where the person put it.
#[test]
fn a_row_menu_whose_row_a_read_drops_goes_with_it() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    settle_view(&mut view, &mut model);
    let (a_handle, b_handle) = (row_handle(&view, &at(&a)), row_handle(&view, &at(&b)));
    view.window().set_peer_menu(a_handle);
    // The open menu's first item takes focus; the person then moves on.
    settle_view(&mut view, &mut model);
    let key = format!("row:{b_handle}");
    view.window().set_focus_target(key.clone().into());
    view.window()
        .set_focus_seq(view.window().get_focus_seq().wrapping_add(1));
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id().as_str(), key, "on B");
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&b)],
    }));
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_peer_menu(), -1, "A's menu went with A");
    assert_eq!(
        view.window().get_focus_id().as_str(),
        key,
        "focus stays on B"
    );
}

/// Peers at 320 px with 200% text -- the platform's default font size at
/// 28 px, as Android's font scale sets it -- keeps every element inside
/// the window: a row's short `PeerId` wraps rather than set the row's
/// width, so its Trust and menu stay on screen (design sections 6 and 8,
/// human-client-ui section 11).
#[test]
fn a_peers_row_fits_a_narrow_window_with_large_text() {
    let mut view = view();
    let mut model = UiModel::new();
    i_slint_core::window::WindowInner::from_pub(view.window().window())
        .context()
        .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(28.0)));
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(320.0, 1600.0));
    slint::platform::update_timers_and_animations();
    // A wide short PeerId -- the tail with the most wide letters of many
    // drawn -- so a row that would not wrap it does not fit by luck.
    let wide = |p: &TransportIdentity| {
        short_peer(p.as_str())
            .chars()
            .filter(|c| matches!(c, 'W' | 'M' | 'm' | 'w'))
            .count()
    };
    let a = (0..500).map(|_| peer()).max_by_key(wide).expect("a peer");
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[added(&a)]);
    view.render(&model);
    assert_eq!(overflowing(&view, 320.0), Vec::<String>::new());
    // Inside the Peers column too, not only the window: its help line
    // spans the column, and a control past its end is cut off by the
    // pane's clip before it reaches the window's edge.
    let edge = |label: &str| {
        let e = ElementHandle::find_by_accessible_label(view.window(), label)
            .next()
            .unwrap_or_else(|| panic!("{label}"));
        e.absolute_position().x + e.size().width
    };
    let column = edge(text(UiText::PeersNoTrust));
    let menu = fill(text(UiText::PeerMenu), &[("peer", &short_peer(a.as_str()))]);
    for control in [text(UiText::TrustThisPeer), menu.as_str()] {
        assert!(
            edge(control) <= column + 0.5,
            "{control} ends at {} past the column at {column}",
            edge(control)
        );
    }
}

/// An add on its way (design 5.3): Add keeps focus and reads `AddWaiting`
/// beside a progress mark, said once as the wait begins and not again on
/// later draws; the answer gives Add back its own label.
#[test]
fn an_add_on_its_way_reads_adding_and_is_said_once() {
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, them) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    let _ = model.peers_input(PeersInput::FieldChanged(at(&them)));
    settle_view(&mut view, &mut model);
    view.window().set_focus_target("add-action".into());
    view.window()
        .set_focus_seq(view.window().get_focus_seq().wrapping_add(1));
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id().as_str(), "add-action");
    let slots = |view: &View| {
        [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ]
    };
    let _ = model.peers_input(PeersInput::Add);
    view.render(&model);
    let waiting = text(UiText::AddWaiting);
    assert!(view.window().get_add_waiting());
    assert!(
        ElementHandle::find_by_accessible_label(view.window(), waiting)
            .next()
            .is_some(),
        "Add reads {waiting}"
    );
    let mark = |view: &View| {
        ElementHandle::find_by_element_id(view.window(), "AppWindow::add-wait-mark")
            .next()
            .is_some()
    };
    assert!(mark(&view), "the progress mark beside it");
    let said = slots(&view);
    assert!(said.iter().any(|s| s.starts_with(waiting)), "{said:?}");
    settle_view(&mut view, &mut model);
    assert_eq!(slots(&view), said, "said once");
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "add-action",
        "focus kept"
    );
    model.addresses_added(
        &[at(&them)],
        Ok(interweave_human_client_api::AddressAnswer {
            outcome: interweave_human_client_api::AddressOutcome::Refused(
                interweave_human_client_api::AddressRefused::Grammar,
            ),
            list: Ok(AddressList { addresses: vec![] }),
        }),
    );
    view.render(&model);
    assert!(!view.window().get_add_waiting());
    assert!(!mark(&view), "the mark gone with the wait");
    assert!(
        ElementHandle::find_by_accessible_label(view.window(), text(UiText::AddAction))
            .next()
            .is_some(),
        "Add's own label back"
    );
}

/// The desktop's image controls are drawn once offered and not before;
/// an image with no code says so under them with focus back on the
/// control used (§5.5, §8). With no image reader compiled -- this crate
/// without its `desktop` feature -- a press ends the scan at once as a
/// cancelled one, focus back on the control; with it, a press would open
/// the platform's dialog, so the scan is opened through the model.
#[test]
fn the_image_controls_scan_and_an_image_without_a_code_is_said_under_them() {
    use interweave_human_ui_model::{PeersInput, ScanControl};
    let mut view = view();
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    assert!(
        labelled(&view, text(UiText::OpenCodeImage)).is_empty(),
        "not offered"
    );

    view.offer_scans(false, true, true);
    view.render(&model);
    assert!(
        labelled(&view, text(UiText::ScanCode)).is_empty(),
        "no camera here"
    );
    assert_eq!(labelled(&view, text(UiText::PasteCodeImage)).len(), 1);
    for (control, label, key) in [
        (ScanControl::OpenImage, UiText::OpenCodeImage, "open-image"),
        (
            ScanControl::PasteImage,
            UiText::PasteCodeImage,
            "paste-image",
        ),
    ] {
        let _ = model.peers_input(PeersInput::ScanPressed(control));
        view.render(&model);
        assert!(model.peers().scan_open());
        let _ = model.peers_input(PeersInput::ImageNoCode);
        let _ = intents(&mut view, &mut model);
        assert_eq!(
            view.window().get_scan_note().as_str(),
            text(UiText::ImageNoCode)
        );
        slint::platform::update_timers_and_animations();
        assert_eq!(view.window().get_focus_target().as_str(), key);
        if !cfg!(feature = "desktop") {
            press(&view, text(label));
            // The press, then the reader's at-once ending, each a turn.
            let _ = intents(&mut view, &mut model);
            let _ = intents(&mut view, &mut model);
            assert!(!model.peers().scan_open(), "no reader: ended at once");
        }
        // Focus moves on a timer's turn, after the render that asks it.
        slint::platform::update_timers_and_animations();
        assert_eq!(view.window().get_focus_target().as_str(), key);
    }
}

/// Show my address on Peers reads this device's addresses only when
/// pressed; the page puts its warning first, focused, then a code that
/// decodes to exactly the lines listed under it, Copy all addresses and
/// the `PeerId` alone; Back closes it, focus back on its control (§5.4,
/// §6, §8).
#[test]
fn show_draws_a_code_that_reads_back_as_its_lines() {
    use interweave_human_client_api::ShowAddresses;
    use interweave_human_ui_model::PeersInput;
    use interweave_human_ui_slint::code::{CodeRead, read_rgba};
    let mut view = view();
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    assert!(!view.window().get_peers_show_open());
    press(&view, text(UiText::ShowMyAddress));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ReadOwnAddresses]
    );
    slint::platform::update_timers_and_animations();
    assert!(view.window().get_peers_show_open());
    assert_eq!(view.window().get_focus_target().as_str(), "show-warning");
    assert_eq!(labelled(&view, text(UiText::ShowWarning)).len(), 1);
    assert!(
        !view.window().get_show_code_shown(),
        "nothing before the read"
    );

    let lines = vec![
        format!("/ip4/203.0.113.9/tcp/4001/p2p/{}", me.as_str()),
        format!("/ip4/192.168.1.20/tcp/4001/p2p/{}", me.as_str()),
    ];
    model.own_addresses_read(Ok(ShowAddresses {
        peer: me.clone(),
        addresses: lines.clone(),
        truncated: false,
    }));
    view.render(&model);
    let w = view.window();
    assert!(w.get_show_code_shown());
    assert!(w.get_show_code_drawn());
    assert!(labelled(&view, text(UiText::ShowTooManyForCode)).is_empty());
    let label = text(UiText::QrLabelOther).replace("{n}", "2");
    assert_eq!(
        labelled(&view, &label).len(),
        1,
        "the code is one labelled item"
    );
    assert_eq!(w.get_show_lines().as_str(), lines.join("\n"));
    assert_eq!(w.get_show_peer().as_str(), me.as_str());
    assert_eq!(labelled(&view, text(UiText::CopyAddresses)).len(), 1);
    // What is drawn is what is listed: the code, scaled as a screen
    // shows it, reads back as the lines.
    let code = w.get_show_code().to_rgba8().expect("pixels");
    let (cw, ch) = (code.width() as usize, code.height() as usize);
    let mut big = Vec::with_capacity(cw * ch * 64);
    for y in 0..ch * 4 {
        for x in 0..cw * 4 {
            let p = code.as_slice()[(y / 4) * cw + x / 4];
            big.extend_from_slice(&[p.r, p.g, p.b, p.a]);
        }
    }
    assert_eq!(
        read_rgba(cw * 4, ch * 4, &big),
        CodeRead::Text(lines.join("\n"))
    );

    let _ = model.peers_input(PeersInput::CloseShow);
    view.render(&model);
    slint::platform::update_timers_and_animations();
    assert!(!view.window().get_peers_show_open());
    assert_eq!(view.window().get_focus_target().as_str(), "show-my-address");
}

/// Sixteen lines past what any code holds (version 40-L, 2953 bytes) draw
/// no image and announce no code, `ShowTooManyForCode` standing in its
/// place, while the lines and the `PeerId` still show (#409 r3 F2;
/// add-a-peer §5.4).
#[test]
fn show_announces_no_code_for_lines_no_code_holds() {
    use interweave_human_client_api::ShowAddresses;
    let mut view = view();
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    press(&view, text(UiText::ShowMyAddress));
    let _ = intents(&mut view, &mut model);
    // Circuit routes through IPv6 relays in full form, as a device with
    // several relays lists them: about 190 bytes each.
    let lines: Vec<String> = (0..16)
        .map(|i| {
            format!(
                "/ip6/2001:0db8:0000:0000:0000:0000:0000:{i:04x}/udp/4001/quic-v1/p2p/{relay}/p2p-circuit/p2p/{me}",
                relay = me.as_str(),
                me = me.as_str(),
            )
        })
        .collect();
    assert!(lines.join("\n").len() > 2953, "past version 40-L");
    model.own_addresses_read(Ok(ShowAddresses {
        peer: me.clone(),
        addresses: lines.clone(),
        truncated: false,
    }));
    view.render(&model);
    let w = view.window();
    assert!(w.get_show_code_shown());
    assert!(!w.get_show_code_drawn(), "no code is drawn");
    let label = text(UiText::QrLabelOther).replace("{n}", "16");
    assert!(labelled(&view, &label).is_empty(), "no code is announced");
    let too_many = labelled(&view, text(UiText::ShowTooManyForCode));
    assert_eq!(too_many.len(), 1, "why there is no code, in its place");
    // In the code's place: after the warning, before the lines.
    let warning = labelled(&view, text(UiText::ShowWarning));
    let listed = labelled(&view, &lines.join("\n"));
    let y = |e: &ElementHandle| e.absolute_position().y;
    assert!(
        y(&warning[0]) < y(&too_many[0]) && y(&too_many[0]) < y(&listed[0]),
        "warning {}, line {}, lines {}",
        y(&warning[0]),
        y(&too_many[0]),
        y(&listed[0])
    );
    assert_eq!(w.get_show_lines().as_str(), lines.join("\n"));
    assert_eq!(w.get_show_peer().as_str(), me.as_str());
}

/// No address is said with what to do and no reason, never as a failure; a
/// failed read is never "no address", with Try again only where a retry
/// may mend it, focus on its line (§5.4, §8).
#[test]
fn show_says_no_address_and_a_failed_read_apart() {
    use interweave_human_client_api::{AddressProblem, ShowAddresses};
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenShow);
    model.own_addresses_read(Ok(ShowAddresses {
        peer: me.clone(),
        addresses: Vec::new(),
        truncated: false,
    }));
    view.render(&model);
    let w = view.window();
    assert!(!w.get_show_code_shown());
    assert_eq!(w.get_show_none().as_str(), text(UiText::ShowNoAddress));
    for reason in [UiText::ShowNoAddressOffline, UiText::ShowNoAddressLocalOnly] {
        assert!(
            labelled(&view, text(reason)).is_empty(),
            "no reason is claimed"
        );
    }
    assert_eq!(
        w.get_show_none_what().as_str(),
        text(UiText::ShowNoAddressWhat)
    );
    assert_eq!(w.get_show_problem().as_str(), "");
    let _ = model.peers_input(PeersInput::CloseShow);

    for (problem, words, retry) in [
        (
            AddressProblem::Unavailable,
            text(UiText::ShowReadFailed),
            true,
        ),
        (
            AddressProblem::Incompatible,
            placeholder_en::host_text(RuntimeHost::Daemon, HostText::ShowIncompatible),
            false,
        ),
        (
            AddressProblem::NotPermitted,
            placeholder_en::host_text(RuntimeHost::Daemon, HostText::ShowNotPermitted),
            false,
        ),
    ] {
        let _ = model.peers_input(PeersInput::OpenShow);
        model.own_addresses_read(Err(problem));
        view.render(&model);
        slint::platform::update_timers_and_animations();
        let w = view.window();
        assert_eq!(w.get_show_problem().as_str(), words);
        assert_eq!(w.get_show_none().as_str(), "", "never no address");
        assert_eq!(w.get_show_problem_retry(), retry, "{problem:?}");
        assert_eq!(w.get_focus_target().as_str(), "show-problem");
        let _ = model.peers_input(PeersInput::CloseShow);
    }
}

/// Where the platform secures the window, Show asks the flag on as it
/// opens and draws no address until the platform says it is on; leaving
/// the screen closes Show (§5.4). The testing backend cannot say when a
/// frame was drawn, so the flag is never asked off here: kept on rather
/// than cleared early.
#[test]
fn show_draws_no_address_until_the_window_is_secured() {
    use interweave_human_client_api::ShowAddresses;
    use interweave_human_ui_model::PeersInput;
    use std::cell::RefCell;
    use std::rc::Rc;
    let mut view = view();
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    let open = view.guard_show(move |on| log.borrow_mut().push(on));
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    assert!(asked.borrow().is_empty(), "nothing asked before Show");
    assert!(!open.get(), "not open before Show");
    // A confirmation no ask is waiting on secures nothing to come.
    view.show_secured();
    let _ = model.peers_input(PeersInput::OpenShow);
    model.own_addresses_read(Ok(ShowAddresses {
        peer: me.clone(),
        addresses: vec![at(&me)],
        truncated: false,
    }));
    view.render(&model);
    assert_eq!(*asked.borrow(), vec![true]);
    assert!(open.get(), "open once asked on, before it is secured");
    let w = view.window();
    assert!(!w.get_show_code_shown(), "held until secured");
    assert_eq!(w.get_show_lines().as_str(), "", "no line either");
    assert_eq!(labelled(&view, text(UiText::ShowWarning)).len(), 1);

    view.show_secured();
    view.render(&model);
    assert!(view.window().get_show_code_shown());
    assert_eq!(*asked.borrow(), vec![true], "asked once");

    view.leave_show();
    let _ = intents(&mut view, &mut model);
    assert_eq!(model.peers().show(), None, "leaving the screen closes Show");
    view.render(&model);
    assert!(!open.get(), "closed with the screen, its off still waiting");
    assert_eq!(
        *asked.borrow(),
        vec![true],
        "never off before a frame is known drawn"
    );
}

/// A scan's own line is drawn under the scan controls and said once as
/// it is set, focus staying on the control it came from (§5.5).
#[test]
fn a_scan_line_is_drawn_under_the_controls_and_said_once() {
    use interweave_human_ui_model::{PeersInput, ScanControl};
    let slots = |view: &View| {
        format!(
            "{}{}",
            view.window().get_announcement_a(),
            view.window().get_announcement_b()
        )
    };
    let mut view = view();
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    view.offer_scans(false, true, true);
    view.render(&model);
    for (given, words) in [
        (PeersInput::ImageUnreadable, text(UiText::ImageUnreadable)),
        (PeersInput::ClipboardNoImage, text(UiText::ClipboardNoImage)),
        (
            PeersInput::ClipboardUnreadable,
            text(UiText::ClipboardUnreadable),
        ),
    ] {
        let _ = model.peers_input(PeersInput::ScanPressed(ScanControl::PasteImage));
        view.render(&model);
        let _ = model.peers_input(given);
        view.render(&model);
        assert_eq!(view.window().get_scan_note().as_str(), words);
        assert!(slots(&view).contains(words), "said as it is set");
        let before = slots(&view);
        view.render(&model);
        assert_eq!(slots(&view), before, "said once");
    }
}

/// Leaving Peers closes Show, never left open behind another page: to
/// the trust settings, by a conversation picked, or closing Peers
/// (§5.4; #409 F1).
#[test]
fn leaving_peers_closes_show() {
    use interweave_human_client_api::ShowAddresses;
    use interweave_human_ui_model::PeersInput;
    let me = peer();
    let open_show = |view: &mut View, model: &mut UiModel| {
        let _ = model.peers_input(PeersInput::OpenShow);
        model.own_addresses_read(Ok(ShowAddresses {
            peer: me.clone(),
            addresses: vec![at(&me)],
            truncated: false,
        }));
        view.render(model);
        assert!(model.peers().show().is_some());
    };
    let mut view = view();
    let mut model = UiModel::new();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    open_show(&mut view, &mut model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::TrustHeading));
    let _ = intents(&mut view, &mut model);
    assert!(model.peers().show().is_none(), "to the trust settings");

    // Back to Peers, Show again, then Peers closed.
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::PeersTitle));
    let _ = intents(&mut view, &mut model);
    open_show(&mut view, &mut model);
    view.window().invoke_close_peers();
    let _ = intents(&mut view, &mut model);
    assert!(model.peers().show().is_none(), "Peers closed");
}

/// Each image source is offered on its own: the desktop offers the file
/// and withholds the clipboard's image until it can be read within the
/// file's bounds (#409 F1).
#[test]
fn the_clipboard_image_is_offered_apart_from_the_file() {
    let mut view = view();
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    view.offer_scans(false, true, false);
    view.render(&model);
    assert_eq!(labelled(&view, text(UiText::OpenCodeImage)).len(), 1);
    assert!(
        labelled(&view, text(UiText::PasteCodeImage)).is_empty(),
        "withheld"
    );
    view.offer_scans(false, true, true);
    view.render(&model);
    assert_eq!(labelled(&view, text(UiText::PasteCodeImage)).len(), 1);
}

/// The facade's answer to a change refused `superseded`, its list read
/// back holding `rows`.
#[allow(clippy::unnecessary_wraps)]
fn superseded(
    rows: &[PeerAddress],
) -> Result<AddressAnswer, interweave_human_client_api::AddressChangeFailure> {
    Ok(AddressAnswer {
        outcome: AddressOutcome::Refused(AddressRefused::Superseded),
        list: Ok(AddressList {
            addresses: rows.to_vec(),
        }),
    })
}

/// An add refused `superseded`, its read back lacking the line, says
/// `AddSuperseded` under Add -- one line and several by their own texts
/// -- announced, and never the not-written `AddFailed` (design §5.7).
#[test]
fn a_superseded_add_of_one_line_says_so_under_add() {
    superseded_add(false);
}

/// The same for several lines, by its own text.
#[test]
fn a_superseded_add_of_several_lines_says_so_under_add() {
    superseded_add(true);
}

fn superseded_add(several: bool) {
    use interweave_human_ui_model::PeersInput;
    {
        let mut view = view();
        let mut model = UiModel::new();
        let (me, a, b) = (peer(), peer(), peer());
        open_peers(&mut view, &mut model, &me, &[], &[]);
        let lines = if several {
            vec![at(&a), at(&b)]
        } else {
            vec![at(&a)]
        };
        let _ = model.peers_input(PeersInput::OpenAdd);
        let _ = model.peers_input(PeersInput::FieldChanged(lines.join("\n")));
        let _ = model.peers_input(PeersInput::Add);
        model.addresses_added(&lines, superseded(&[]));
        view.render(&model);
        let expected = if several {
            UiText::AddSupersededOther
        } else {
            UiText::AddSupersededOne
        };
        assert_eq!(view.window().get_add_note().as_str(), text(expected));
        assert!(view.window().get_add_note_live(), "announced");
    }
}

/// A removal refused `superseded` and read back with its row shows
/// `RemoveSuperseded` with no action; it is still up after a snackbar
/// with an action would have gone, closes at 10 seconds, and stays while
/// the pointer is on it (design §5.7).
#[test]
fn a_superseded_removal_snackbar_has_no_action_and_stays_ten_seconds() {
    superseded_removal_snackbar(false);
}

/// The same snackbar, the pointer on it at 10 seconds: it stays, and
/// goes once the pointer leaves.
#[test]
fn a_superseded_removal_snackbar_stays_while_the_pointer_is_on_it() {
    superseded_removal_snackbar(true);
}

/// With the platform's timeout longer than 10 seconds, the longer one
/// holds (Android's accessibility timeout, design §5.7).
#[test]
fn a_superseded_removal_snackbar_takes_the_platforms_longer_timeout() {
    let step = |view: &mut View, model: &mut UiModel, ms: u64| {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
        let _ = intents(view, model);
    };
    let mut view = view();
    view.set_touch_settings(interweave_human_ui_slint::TouchSettings {
        snackbar_ms: 15_000,
        ..interweave_human_ui_slint::TouchSettings::default()
    });
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a)]);
    let _ = model.peers_input(interweave_human_ui_model::PeersInput::Remove(at(&a)));
    model.address_removed(&at(&a), superseded(&[added(&a)]));
    view.render(&model);
    step(&mut view, &mut model, 10_100);
    assert!(view.window().get_peers_snack_shown(), "up past 10 s");
    step(&mut view, &mut model, 5_000);
    assert!(!view.window().get_peers_snack_shown(), "gone at 15 s");
}

fn superseded_removal_snackbar(pointer: bool) {
    use slint::platform::WindowEvent;
    let step = |view: &mut View, model: &mut UiModel, ms: u64| {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
        let _ = intents(view, model);
    };
    {
        let mut view = view();
        let mut model = UiModel::new();
        let (me, a) = (peer(), peer());
        open_peers(&mut view, &mut model, &me, &[], &[added(&a)]);
        let _ = model.peers_input(interweave_human_ui_model::PeersInput::Remove(at(&a)));
        model.address_removed(&at(&a), superseded(&[added(&a)]));
        view.render(&model);
        assert!(view.window().get_peers_snack_shown());
        assert_eq!(
            view.window().get_peers_snack_text().as_str(),
            text(UiText::RemoveSuperseded)
        );
        assert!(!view.window().get_peers_snack_action_shown(), "no action");
        if pointer {
            let line = labelled(&view, text(UiText::RemoveSuperseded));
            let at = line[0].absolute_position();
            view.window()
                .window()
                .dispatch_event(WindowEvent::PointerMoved {
                    position: slint::LogicalPosition::new(at.x + 2.0, at.y + 2.0),
                });
            step(&mut view, &mut model, 10);
            assert!(
                view.window().get_peers_snack_pointer_on(),
                "the pointer seen"
            );
        }
        step(&mut view, &mut model, 6_100);
        assert!(view.window().get_peers_snack_shown(), "up past 6 s");
        step(&mut view, &mut model, 4_000);
        assert_eq!(
            view.window().get_peers_snack_shown(),
            pointer,
            "at 10 s: gone, unless the pointer is on it"
        );
        if pointer {
            view.window()
                .window()
                .dispatch_event(WindowEvent::PointerExited);
            step(&mut view, &mut model, 10);
            step(&mut view, &mut model, 1_100);
            assert!(!view.window().get_peers_snack_shown(), "gone once left");
        }
    }
}

/// An Undo refused `superseded` and read back without its row shows
/// `UndoSuperseded`, with no action.
#[test]
fn a_superseded_undo_says_it_was_not_added_back() {
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a)]);
    let _ = model.peers_input(PeersInput::Remove(at(&a)));
    model.address_removed(
        &at(&a),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList::default()),
        }),
    );
    let _ = model.peers_input(PeersInput::Undo);
    model.addresses_added(&[at(&a)], superseded(&[]));
    view.render(&model);
    assert_eq!(
        view.window().get_peers_snack_text().as_str(),
        text(UiText::UndoSuperseded)
    );
    assert!(!view.window().get_peers_snack_action_shown(), "no action");
}

/// A superseded Trust whose trust list cannot be read again says
/// `TrustStepSupersededUnread` on its block, never `TrustStepUnknown`.
#[test]
fn a_superseded_trust_left_unread_says_so_on_its_block() {
    use interweave_human_client_api::{TrustProblem, TrustSetFailure};
    use interweave_human_ui_model::PeersInput;
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    let _ = model.peers_input(PeersInput::FieldChanged(at(&a)));
    let _ = model.peers_input(PeersInput::Add);
    model.addresses_added(
        &[at(&a)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            list: Ok(AddressList {
                addresses: vec![added(&a)],
            }),
        }),
    );
    let _ = model.peers_turn();
    let change = TrustChange {
        peer: a.clone(),
        allowed: true,
    };
    let _ = model.peers_input(PeersInput::Trust(a.clone()));
    model
        .trust_settings_mut()
        .set(change, Err(TrustSetFailure::Superseded));
    let _ = model.peers_turn();
    let _ = model.trust_settings_mut().take_reread();
    model
        .trust_settings_mut()
        .read(Err(TrustProblem::Unavailable));
    let _ = model.peers_turn();
    view.render(&model);
    let block = view.window().get_trust_blocks().row_data(0).expect("a");
    assert_eq!(
        block.problem.as_str(),
        fill(
            text(UiText::TrustStepSupersededUnread),
            &[("peer", &short_peer(a.as_str()))]
        )
    );
}

/// Scan a code opens the viewfinder and asks the platform's camera:
/// what the camera is for until the first frame, then the frames and
/// the hint; a code that is no address list says so and stays; an
/// address list is the scan's add, the viewfinder closing and the camera
/// stopping; Close stops it too, focus back on Scan a code (§5.5, §8).
#[test]
fn the_viewfinder_reads_a_code_and_stops_the_camera() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let mut view = view();
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    view.camera_hook(move |on| log.borrow_mut().push(on));
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    view.offer_scans(true, false, false);
    view.render(&model);
    // Closed with its ✕: the camera stops, focus on Scan a code.
    press(&view, text(UiText::ScanCode));
    let _ = intents(&mut view, &mut model);
    assert_eq!(*asked.borrow(), vec![true]);
    assert!(view.window().get_viewfinder_open());
    assert_eq!(labelled(&view, text(UiText::CloseScanner)).len(), 1);
    press(&view, text(UiText::CloseScanner));
    let _ = intents(&mut view, &mut model);
    slint::platform::update_timers_and_animations();
    assert!(!view.window().get_viewfinder_open());
    assert_eq!(*asked.borrow(), vec![true, false]);
    assert_eq!(view.window().get_focus_target().as_str(), "scan-code");

    press(&view, text(UiText::ScanCode));
    let _ = intents(&mut view, &mut model);
    assert_eq!(*asked.borrow(), vec![true, false, true]);
    let w = view.window();
    assert!(w.get_viewfinder_open());
    assert!(!w.get_viewfinder_has_frame());
    assert_eq!(
        labelled(&view, text(UiText::CameraWhy)).len(),
        1,
        "before a frame"
    );

    view.camera_frame(4, 4, &[128; 16]);
    view.render(&model);
    assert!(view.window().get_viewfinder_has_frame());
    assert_eq!(labelled(&view, text(UiText::ScanHint)).len(), 1);

    view.camera_read("https://example.org");
    view.render(&model);
    assert!(view.window().get_viewfinder_open(), "stays open");
    assert_eq!(
        view.window().get_viewfinder_note().as_str(),
        text(UiText::ScanNotAddress)
    );

    let code = at(&peer());
    view.camera_read(&code);
    let sent = intents(&mut view, &mut model);
    assert_eq!(sent, vec![Intent::AddAddresses(vec![code])]);
    assert!(!view.window().get_viewfinder_open());
    assert_eq!(
        *asked.borrow(),
        vec![true, false, true, false],
        "the camera stopped"
    );
}

/// The camera refused for good: its line under the scan controls with
/// Open settings, which opens the platform's settings; back from them,
/// focus on Scan a code. Refused once: its line, no Open settings
/// (§5.5, §8).
#[test]
fn a_camera_refused_for_good_offers_open_settings() {
    use std::cell::Cell;
    use std::rc::Rc;
    let mut view = view();
    view.camera_hook(|_| {});
    let opened = Rc::new(Cell::new(0));
    let count = Rc::clone(&opened);
    view.on_open_settings(move || count.set(count.get() + 1));
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    view.offer_scans(true, false, false);
    view.render(&model);
    for (for_good, words) in [
        (false, text(UiText::CameraDenied)),
        (true, text(UiText::CameraDeniedSettings)),
    ] {
        press(&view, text(UiText::ScanCode));
        let _ = intents(&mut view, &mut model);
        view.camera_denied(for_good);
        let _ = intents(&mut view, &mut model);
        assert!(!view.window().get_viewfinder_open());
        assert_eq!(view.window().get_scan_note().as_str(), words);
        assert_eq!(
            labelled(&view, text(UiText::OpenAppSettings)).len(),
            usize::from(for_good)
        );
    }
    press(&view, text(UiText::OpenAppSettings));
    assert_eq!(opened.get(), 1);
    view.settings_returned();
    let _ = intents(&mut view, &mut model);
    slint::platform::update_timers_and_animations();
    assert_eq!(view.window().get_focus_target().as_str(), "scan-code");
}

/// The camera stopping under an open scan -- it failed, the system took
/// it, or the app left the screen -- closes the viewfinder as its ✕ does;
/// with no scan open it does nothing (§5.5).
#[test]
fn the_camera_stopping_closes_the_viewfinder() {
    let mut view = view();
    view.camera_hook(|_| {});
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    view.offer_scans(true, false, false);
    view.render(&model);
    view.camera_closed();
    assert_eq!(view.queued_inputs(), 0, "no scan open: nothing queued");
    press(&view, text(UiText::ScanCode));
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_viewfinder_open());
    view.camera_closed();
    let _ = intents(&mut view, &mut model);
    assert!(!view.window().get_viewfinder_open());
    assert!(!model.peers().scan_open());
}

/// The viewfinder is modal: Tab and Backtab keep focus on its Close,
/// never the add page under it, and draw its ring though the press that
/// opened it left keyboard mode; and when it closes, its last frame goes
/// with it, no picture kept (#418 F3, F5; #546 F1).
#[test]
fn the_viewfinder_keeps_focus_and_keeps_no_frame() {
    use slint::platform::{Key, WindowEvent};
    let key = |view: &View, k: Key| {
        let text: slint::SharedString = k.into();
        let window = view.window().window();
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
        slint::platform::update_timers_and_animations();
    };
    let mut view = view();
    view.camera_hook(|_| {});
    let mut model = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut model, &me, &[], &[]);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    view.offer_scans(true, false, false);
    view.render(&model);
    press(&view, text(UiText::ScanCode));
    let _ = intents(&mut view, &mut model);
    // The window's draw makes the viewfinder's controls before focus
    // moves; headless, a walk of the tree stands for it. Focus moves a
    // turn after the render, and once more the turn after.
    assert_eq!(labelled(&view, text(UiText::CloseScanner)).len(), 1);
    slint::platform::update_timers_and_animations();
    slint::platform::update_timers_and_animations();
    assert_eq!(view.window().get_focus_target().as_str(), "close-scanner");
    assert_eq!(view.window().get_focus_id().as_str(), "close-scanner");
    assert!(
        common::shown_ring(view.window()).is_none(),
        "control: no ring before a key"
    );
    for k in [Key::Tab, Key::Backtab, Key::Tab] {
        key(&view, k);
        assert_eq!(
            view.window().get_focus_id().as_str(),
            "close-scanner",
            "{k:?}"
        );
        assert!(common::shown_ring(view.window()).is_some(), "{k:?}");
    }
    view.camera_frame(4, 4, &[128; 16]);
    view.render(&model);
    assert!(view.window().get_viewfinder_frame().size().width > 0);
    press(&view, text(UiText::CloseScanner));
    let _ = intents(&mut view, &mut model);
    assert_eq!(
        view.window().get_viewfinder_frame().size().width,
        0,
        "the last frame went with the viewfinder"
    );
}

/// A one-block step 2 whose Trust was left unknown, focus on its Trust,
/// then decided trusted by a read the person did not ask for: its Trust
/// and Not now go, Done shows below it as the page's exit and focus goes
/// there (design sections 5.3 and 8).
#[test]
fn a_one_block_page_decided_by_an_unasked_read_sends_trusts_focus_to_done() {
    decided_unasked(false, Held2::Trust);
}

/// The same with focus on the block's Not now.
#[test]
fn a_one_block_page_decided_by_an_unasked_read_sends_not_nows_focus_to_done() {
    decided_unasked(false, Held2::NotNow);
}

/// The same with focus on the block's problem line, where the unknown
/// Trust put it: the new line takes its place and focus, and is read
/// there rather than said as well.
#[test]
fn a_block_decided_by_an_unasked_read_moves_its_lines_focus_to_the_new_line() {
    decided_unasked(false, Held2::Problem);
}

/// A block of several, focus on its Trust: the next undecided block's
/// title.
#[test]
fn a_block_of_several_decided_by_an_unasked_read_sends_focus_to_the_next() {
    decided_unasked(true, Held2::Trust);
}

/// A block of several decided by Not now, which sent focus to the next
/// block's title, then reached again at its Trust by Shift+Tab: the
/// read's move to that same title is made again, never taken for the
/// one already carried out (#482 review F1).
#[test]
fn a_move_to_the_title_an_earlier_act_sent_focus_to_is_made_again() {
    decided_unasked(true, Held2::TrustAfterNotNow);
}

/// The control: focus on the block's title, which stays, stays.
#[test]
fn a_block_decided_by_an_unasked_read_leaves_focus_elsewhere_alone() {
    decided_unasked(false, Held2::Title);
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Held2 {
    Trust,
    TrustAfterNotNow,
    NotNow,
    Problem,
    Title,
}

fn decided_unasked(several: bool, held: Held2) {
    use interweave_human_client_api::{TrustProblem, TrustSetFailure};
    use interweave_human_ui_model::PeersInput;
    let settle = |view: &mut View, model: &mut UiModel| {
        view.render(model);
        for _ in 0..3 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        }
        view.render(model);
    };
    let block_of = |view: &View, i: usize| {
        view.window()
            .get_trust_blocks()
            .row_data(i)
            .expect("a block")
    };
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    if several {
        let _ = model.peers_input(PeersInput::FieldChanged(format!("{}\n{}", at(&a), at(&b))));
        let _ = model.peers_input(PeersInput::Add);
        model.addresses_added(
            &[at(&a), at(&b)],
            Ok(AddressAnswer {
                outcome: AddressOutcome::Added { peer: None },
                list: Ok(AddressList {
                    addresses: vec![added(&a), added(&b)],
                }),
            }),
        );
    } else {
        let _ = model.peers_input(PeersInput::FieldChanged(at(&a)));
        let _ = model.peers_input(PeersInput::Add);
        model.addresses_added(
            &[at(&a)],
            Ok(AddressAnswer {
                outcome: AddressOutcome::Added {
                    peer: Some(a.clone()),
                },
                list: Ok(AddressList {
                    addresses: vec![added(&a)],
                }),
            }),
        );
    }
    let _ = model.peers_turn();
    settle(&mut view, &mut model);
    let _ = model.peers_input(PeersInput::Trust(a.clone()));
    model.trust_settings_mut().set(
        TrustChange {
            peer: a.clone(),
            allowed: true,
        },
        Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
    );
    let _ = model.peers_turn();
    let _ = model.trust_settings_mut().take_reread();
    model
        .trust_settings_mut()
        .read(Err(TrustProblem::Unavailable));
    let _ = model.peers_turn();
    settle(&mut view, &mut model);
    let first = block_of(&view, 0);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("block-problem:{}", first.handle),
        "the unknown Trust put focus on its line"
    );
    assert_eq!(
        view.window().get_blocks_done_shown(),
        several,
        "one undecided block: no Done"
    );
    // Reached from the line as a person reaches them: Shift+Tab to Not
    // now, again to Trust; the title by the app's own request.
    if held == Held2::TrustAfterNotNow {
        // Not now on A: focus to B's title, as the model asks.
        let _ = model.peers_input(PeersInput::NotNow(a.clone()));
        settle(&mut view, &mut model);
        assert_eq!(
            view.window().get_focus_id().as_str(),
            format!("block:{}", block_of(&view, 1).handle),
            "Not now sent focus to B's title"
        );
    }
    let backtabs = match held {
        // Back from B's title: A's line, then A's Trust, kept after Not now.
        Held2::Trust | Held2::TrustAfterNotNow => 2,
        Held2::NotNow => 1,
        Held2::Problem | Held2::Title => 0,
    };
    for _ in 0..backtabs {
        let text: slint::SharedString = slint::platform::Key::Backtab.into();
        let window = view.window().window();
        window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
        slint::platform::update_timers_and_animations();
    }
    if held == Held2::Title {
        let key = format!("block:{}", first.handle);
        view.window().set_focus_target(key.into());
        view.window()
            .set_focus_seq(view.window().get_focus_seq().wrapping_add(1));
        settle(&mut view, &mut model);
    }
    let on = match held {
        Held2::Trust | Held2::TrustAfterNotNow => "block-trust",
        Held2::NotNow => "block-later",
        Held2::Problem => "block-problem",
        Held2::Title => "block",
    };
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("{on}:{}", first.handle),
        "on A's control"
    );
    // The daemon back: Peers reads the trust list again, unasked.
    let _ = model.trust_settings_mut().opened();
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: vec![TrustRow::added_here(a.clone())],
    }));
    let _ = model.peers_turn();
    // Drawn twice before the move applies, as a turn can: the model's
    // older request is not re-judged over the move (#482 review).
    view.render(&model);
    settle(&mut view, &mut model);
    assert!(model.peers().add_open(), "the page stays open");
    let first = block_of(&view, 0);
    assert!(!first.buttons, "A's Trust and Not now went");
    assert_eq!(first.state.as_str(), text(UiText::TrustStepDone));
    assert!(view.window().get_blocks_done_shown(), "Done shows");
    assert_eq!(labelled(&view, text(UiText::IdDone)).len(), 1, "Done drawn");
    let expected = match held {
        Held2::Trust | Held2::NotNow | Held2::TrustAfterNotNow if several => {
            format!("block:{}", block_of(&view, 1).handle)
        }
        Held2::Trust | Held2::NotNow | Held2::TrustAfterNotNow => "peers-done".to_owned(),
        Held2::Problem => format!("block-state:{}", first.handle),
        Held2::Title => format!("block:{}", first.handle),
    };
    assert_eq!(
        view.window().get_focus_id().as_str(),
        expected,
        "{held:?}, several {several}"
    );
    // Read on focus there, the new line is not said by its live region
    // as well; anywhere else it is the announcement.
    assert_eq!(first.state_live, held != Held2::Problem, "{held:?}");
}

fn ident(tag: &str) -> IdentityKey {
    IdentityKey::new(endpoint_id(tag).as_str())
}

/// A model holding `a` and `b` with `front` in front: its own Peers, not
/// yet read.
fn own(front: &str) -> UiModel {
    let held = ["a", "b"]
        .iter()
        .enumerate()
        .map(|(i, tag)| HeldIdentity {
            key: ident(tag),
            card_name: None,
            card_saved: false,
            alias: (*tag).to_owned(),
            state: IdentityState::Ready,
            is_first: i == 0,
            is_default: i == 0,
            unread: 0,
            not_sent: false,
            key_problem: None,
        })
        .collect();
    let mut model = UiModel::new();
    model
        .identities_mut()
        .held_changed(held)
        .expect("a held list");
    model.identities_mut().start(Some(ident(front)));
    model
}

fn read_rows(model: &mut UiModel, rows: &[PeerAddress]) {
    model.addresses_read(Ok(AddressList {
        addresses: rows.to_vec(),
    }));
}

/// The view's events of one take, then a render of `model`.
fn taken(view: &mut View, model: &UiModel) -> Vec<ViewEvent> {
    let events = view.take_events(model);
    view.render(model);
    events
}

fn removes(events: &[ViewEvent], address: &str) -> bool {
    events
        .iter()
        .any(|e| matches!(e, ViewEvent::Peers(PeersInput::Remove(a)) if a == address))
}

/// `model` with step two's block for `p` drawn: its address scanned and
/// added, its trust read.
fn add_block(model: &mut UiModel, p: &TransportIdentity) {
    let _ = model.peers_input(PeersInput::OpenAdd);
    let _ = model.peers_input(PeersInput::ScanPressed(
        interweave_human_ui_model::ScanControl::Camera,
    ));
    let _ = model.peers_input(PeersInput::Scanned(at(p)));
    model.addresses_added(
        &[at(p)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added { peer: None },
            list: Ok(AddressList {
                addresses: vec![added(p)],
            }),
        }),
    );
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: None,
        allowed: vec![],
    }));
}

fn block_handle(view: &View) -> i32 {
    let blocks = view.window().get_trust_blocks();
    assert_eq!(blocks.row_count(), 1, "one block drawn");
    blocks.row_data(0).expect("a block").handle
}

fn trusts(events: &[ViewEvent], p: &TransportIdentity) -> bool {
    events
        .iter()
        .any(|e| matches!(e, ViewEvent::Peers(PeersInput::Trust(t)) if t == p))
}

fn peers_said(events: &[ViewEvent]) -> bool {
    events.iter().any(|e| matches!(e, ViewEvent::Peers(_)))
}

/// A block shows the front identity's trust, so the handle one identity's
/// block had names nothing under the other, whose block of the same peer
/// has a handle of its own, and is the block's again when its identity is
/// back. Mutation: `block_handles` back on a plain `Handles` -- both
/// identities' blocks of the peer share a handle, which then trusts under
/// `b`.
#[test]
fn a_behind_identitys_block_handle_names_nothing() {
    let mut view = view();
    let p = peer();
    let (mut a, mut b) = (own("a"), own("b"));
    add_block(&mut a, &p);
    add_block(&mut b, &p);
    view.render(&a);
    let under_a = block_handle(&view);
    view.window().invoke_block_trust(under_a);
    assert!(
        trusts(&view.take_events(&a), &p),
        "control: a's block trusts under a"
    );

    let _ = view.front_changed(&a);
    view.render(&b);
    let under_b = block_handle(&view);
    assert_ne!(under_a, under_b, "b's block of the same peer is its own");
    view.window().invoke_block_trust(under_a);
    view.window().invoke_block_not_now(under_a);
    let events = taken(&mut view, &b);
    assert!(!peers_said(&events), "a's handle acts under b: {events:?}");
    view.window().invoke_block_trust(under_b);
    assert!(trusts(&taken(&mut view, &b), &p), "b's own acts");

    let _ = view.front_changed(&b);
    view.render(&a);
    assert_eq!(block_handle(&view), under_a, "a's block, as it was");
}

/// Between a switch and the render that draws the new front the window
/// still holds the old front's blocks, and a press of one reaches no
/// block. Mutation: `front_changed` not clearing the window's block map
/// -- the press trusts the peer.
#[test]
fn a_block_handle_acts_nowhere_between_a_switch_and_its_render() {
    let mut view = view();
    let p = peer();
    let (mut a, mut b) = (own("a"), own("b"));
    add_block(&mut a, &p);
    add_block(&mut b, &p);
    view.render(&a);
    let handle = block_handle(&view);
    let _ = view.front_changed(&a);
    view.window().invoke_block_trust(handle);
    view.window().invoke_block_not_now(handle);
    let events = taken(&mut view, &b);
    assert!(
        !peers_said(&events),
        "nothing before the render: {events:?}"
    );
}

/// A block's handle goes when its identity is no longer held -- removed,
/// or replaced by another key -- and when the block leaves the front's
/// page: the same peer's block is given a new handle each time, never one
/// already given. Mutations: `front_is` keeping an identity that is not
/// held -- `b`'s block returns under its old handle; `render_add_page`
/// not retaining -- the block that left returns under its old handle.
#[test]
fn block_handles_go_with_their_identity_and_their_block() {
    let mut view = view();
    let p = peer();
    let mut b = own("b");
    add_block(&mut b, &p);
    view.render(&b);
    let first = block_handle(&view);

    let _ = view.front_changed(&b);
    let mut removed = own("a");
    removed
        .identities_mut()
        .held_changed(vec![held_one("a")])
        .expect("a held list");
    view.render(&removed);
    let mut again = own("b");
    add_block(&mut again, &p);
    let _ = view.front_changed(&removed);
    view.render(&again);
    let second = block_handle(&view);
    assert_ne!(second, first, "b was removed: its block's handle went");

    let _ = view.front_changed(&again);
    let mut replaced = own("a");
    replaced
        .identities_mut()
        .held_changed(vec![held_one("a"), held_one("c")])
        .expect("a held list");
    view.render(&replaced);
    let _ = view.front_changed(&replaced);
    view.render(&again);
    let third = block_handle(&view);
    assert_ne!(third, second, "b was replaced by c: its handle went");

    let _ = again.peers_input(PeersInput::Close);
    view.render(&again);
    assert_eq!(view.window().get_trust_blocks().row_count(), 0);
    add_block(&mut again, &p);
    view.render(&again);
    assert_ne!(block_handle(&view), third, "the block left the page");
}

fn held_one(tag: &str) -> HeldIdentity {
    HeldIdentity {
        key: ident(tag),
        card_name: None,
        card_saved: false,
        alias: tag.to_owned(),
        state: IdentityState::Ready,
        is_first: tag == "a",
        is_default: tag == "a",
        unread: 0,
        not_sent: false,
        key_problem: None,
    }
}

/// The address rows are the profile's, the same under both identities, so
/// a row's handle is the row's for the launch: an identity that has not
/// read Peers draws none and knows none, which drops no handle, and the
/// row is found under the handle it had when an identity that has read
/// them is back -- or a fresh model the root made at a running-state
/// change draws the identity's own rows again (the Android switch case
/// took the host's row as `row-menu:0` and found it as `row-menu:1`).
/// Mutation: `render_peer_list` retaining whatever the model read -- the
/// row comes back under a new handle.
#[test]
fn a_rows_handle_survives_an_identity_that_has_not_read_peers() {
    let mut view = view();
    let p = peer();
    let mut a = own("a");
    read_rows(&mut a, &[added(&p)]);
    let b = own("b");
    view.render(&a);
    let handle = row_handle(&view, &at(&p));

    let _ = view.front_changed(&a);
    view.render(&b);
    assert_eq!(view.window().get_peer_rows().row_count(), 0, "b read none");
    let _ = view.front_changed(&b);
    view.render(&a);
    assert_eq!(row_handle(&view, &at(&p)), handle, "after a switch back");

    view.render(&own("a"));
    view.render(&a);
    assert_eq!(row_handle(&view, &at(&p)), handle, "after a fresh model");
}

/// The address rows are the profile's, but each identity's model holds its
/// own read of them. Here b holds an older list, without the row, as an
/// identity behind does when an add is answered under the one in front
/// (app-core's `AddressesAdded` arm). Drawing that list after a switch is
/// no sign the row went, and the row, drawn again under the
/// identity that added it, has the handle it had and acts under it.
/// Mutation: `AddressHandles::drawn` keeping only its own rows on the first
/// render under a front (the `None` arm retaining to `keys`) -- b's older
/// list drops the row's handle and a gets a new one.
#[test]
fn a_rows_handle_survives_an_identity_holding_an_older_read() {
    let mut view = view();
    let (p, other) = (peer(), peer());
    let mut a = own("a");
    let mut b = own("b");
    read_rows(&mut b, &[added(&other)]);
    read_rows(&mut a, &[added(&other), added(&p)]);
    view.render(&a);
    let handle = row_handle(&view, &at(&p));

    let _ = view.front_changed(&a);
    view.render(&b);
    assert_eq!(
        view.window().get_peer_rows().row_count(),
        1,
        "b's older read"
    );
    let _ = view.front_changed(&b);
    view.render(&a);
    assert_eq!(row_handle(&view, &at(&p)), handle, "after the switch back");
    view.window().invoke_row_remove(handle);
    assert!(
        removes(&view.take_events(&a), &at(&p)),
        "the kept handle presses the row"
    );
}

/// Under one front a read that drops a row drops its handle, and the
/// rows the drawn list still carries keep theirs, across the switch too.
/// Mutation: `AddressHandles::drawn` never retaining -- the row comes
/// back under the handle it had.
#[test]
fn a_read_under_one_front_after_a_switch_still_drops_a_handle() {
    let mut view = view();
    let (p, q) = (peer(), peer());
    let mut a = own("a");
    let mut b = own("b");
    read_rows(&mut b, &[added(&p), added(&q)]);
    read_rows(&mut a, &[added(&p), added(&q)]);
    view.render(&a);
    let (hp, hq) = (row_handle(&view, &at(&p)), row_handle(&view, &at(&q)));
    let _ = view.front_changed(&a);
    view.render(&b);
    read_rows(&mut b, &[added(&q)]);
    view.render(&b);
    let _ = view.front_changed(&b);
    read_rows(&mut b, &[added(&p), added(&q)]);
    view.render(&b);
    assert_ne!(
        row_handle(&view, &at(&p)),
        hp,
        "p's handle went with its row"
    );
    assert_eq!(row_handle(&view, &at(&q)), hq, "q kept its own");
}

/// A row a read no longer carries loses its handle, and the handle is not
/// given to another row: what a read keeps is what it carries. Mutation:
/// `render_peer_list` not retaining -- the dropped row comes back under
/// the handle it had.
#[test]
fn a_row_a_read_drops_loses_its_handle() {
    let mut view = view();
    let (p, q) = (peer(), peer());
    let mut model = own("a");
    read_rows(&mut model, &[added(&p), added(&q)]);
    view.render(&model);
    let (hp, hq) = (row_handle(&view, &at(&p)), row_handle(&view, &at(&q)));
    read_rows(&mut model, &[added(&q)]);
    view.render(&model);
    read_rows(&mut model, &[added(&p), added(&q)]);
    view.render(&model);
    let again = row_handle(&view, &at(&p));
    assert_ne!(again, hp, "a dropped row's handle is not kept");
    assert_ne!(again, hq, "and is not another's");
    assert_eq!(row_handle(&view, &at(&q)), hq, "a kept row keeps its own");
}

/// Between a switch and the render that draws the new front the window
/// still holds the old front's rows, and a press carrying a row's handle
/// reaches no row, as after the render a press of a row the front does not
/// draw. Mutations: `front_changed` not clearing the window's row map --
/// the press proposes the removal; `AddressHandles::key_of` not asking
/// `acting` is the unit test `no_handle_names_a_row_between_a_switch_and_its_render`.
#[test]
fn a_row_handle_acts_nowhere_between_a_switch_and_its_render() {
    let mut view = view();
    let p = peer();
    let mut a = own("a");
    read_rows(&mut a, &[added(&p)]);
    let b = own("b");
    view.render(&a);
    let handle = row_handle(&view, &at(&p));
    view.window().invoke_row_remove(handle);
    assert!(
        removes(&view.take_events(&a), &at(&p)),
        "control: the press removes the row while its identity is in front"
    );

    let _ = view.front_changed(&a);
    view.window().invoke_row_remove(handle);
    view.window().invoke_row_trust(handle);
    let events = taken(&mut view, &b);
    assert!(
        events.iter().all(|e| !matches!(e, ViewEvent::Peers(_))),
        "nothing before the render: {events:?}"
    );
    view.window().invoke_row_remove(handle);
    let events = taken(&mut view, &b);
    assert!(
        events.iter().all(|e| !matches!(e, ViewEvent::Peers(_))),
        "nothing under an identity that read no row: {events:?}"
    );
}

// --- The wait of a snackbar with an action (message-swipe section 6) -----
//
// Acceptance 24: Peers' snackbar with Undo or Try again runs its time
// only while focus is outside the span to its action and the pointer is
// off it, and closes at two minutes whatever they do. Add-a-peer section
// 5.2 adds that no time runs while its action is held by a change
// awaiting its answer, and that the time and its two minutes start again
// in full when that wait ends. NOT proved here:
// that a platform reports the pointer on the snackbar (the test writes
// `peers-snack-pointer-on`).

type Clock = std::rc::Rc<std::cell::Cell<std::time::Instant>>;

/// Step the view's monotonic clock `secs` one-second steps, the root's
/// loop after each.
fn wait(view: &mut View, model: &mut UiModel, clock: &Clock, secs: u64) {
    for _ in 0..secs {
        clock.set(clock.get() + std::time::Duration::from_secs(1));
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(150));
        slint::platform::update_timers_and_animations();
        let _ = intents(view, model);
    }
}

/// An added address removed from its row's menu: its snackbar offers
/// Undo, focus on Add an address, the clock's first look taken.
fn removed() -> (View, UiModel, Clock) {
    let clock: Clock = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    let mut view = view();
    let c = std::rc::Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a)]);
    press(
        &view,
        &fill(text(UiText::PeerMenu), &[("peer", &short_peer(a.as_str()))]),
    );
    press(&view, text(UiText::RemoveAddress));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::RemoveAddress(at(&a))]
    );
    model.address_removed(
        &at(&a),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList::default()),
        }),
    );
    view.render(&model);
    assert!(view.window().get_peers_snack_shown(), "control: it shows");
    assert!(
        view.window().get_peers_snack_action_shown(),
        "control: Undo"
    );
    // Whatever focus the removal asked for lands before the anchor is read.
    for _ in 0..12 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(35));
        slint::platform::update_timers_and_animations();
        let _ = intents(&mut view, &mut model);
    }
    view.window().set_focus_id("add-address".into());
    wait(&mut view, &mut model, &clock, 1);
    assert!(view.peers_snack_clock_running(), "control: on the clock");
    (view, model, clock)
}

/// How the person came to the Remove.
#[derive(Debug, Clone, Copy)]
enum Visit {
    /// The address was there as Peers opened.
    Before,
    /// The address was added in this visit of the page.
    AfterAdd,
    /// Peers was closed and opened again after both.
    Reopened,
}

/// An added address removed from its row's menu with a configuration
/// address left under it: Remove puts focus on that remaining row, and
/// nothing else moves it (the snackbar's first look finds it there). The
/// clock's first look is taken.
fn removed_beside_a_configuration_row(visit: Visit) -> (View, UiModel, Clock) {
    let clock: Clock = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    let mut view = view();
    let c = std::rc::Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    let mut model = UiModel::new();
    let (me, t, a) = (peer(), peer(), peer());
    let configured = PeerAddress {
        origin: AddressOrigin::Configured,
        ..added(&t)
    };
    let trusted = [t.clone(), a.clone()];
    match visit {
        Visit::Before => open_peers(
            &mut view,
            &mut model,
            &me,
            &trusted,
            &[configured.clone(), added(&a)],
        ),
        Visit::AfterAdd => {
            open_peers(
                &mut view,
                &mut model,
                &me,
                &trusted,
                std::slice::from_ref(&configured),
            );
            press(&view, text(UiText::AddAddress));
            assert!(intents(&mut view, &mut model).is_empty());
            view.window().invoke_address_edited(at(&a).into());
            press(&view, text(UiText::AddAction));
            assert_eq!(
                intents(&mut view, &mut model),
                vec![Intent::AddAddresses(vec![at(&a)])]
            );
            model.addresses_added(
                &[at(&a)],
                Ok(AddressAnswer {
                    outcome: AddressOutcome::Added {
                        peer: Some(a.clone()),
                    },
                    list: Ok(AddressList {
                        addresses: vec![configured.clone(), added(&a)],
                    }),
                }),
            );
            view.render(&model);
        }
        Visit::Reopened => {
            open_peers(
                &mut view,
                &mut model,
                &me,
                &trusted,
                &[configured.clone(), added(&a)],
            );
            press(&view, text(UiText::BackToConversations));
            let _ = intents(&mut view, &mut model);
            assert!(!view.window().get_peers_page(), "control: closed");
            open_peers(
                &mut view,
                &mut model,
                &me,
                &trusted,
                &[configured.clone(), added(&a)],
            );
        }
    }
    press(
        &view,
        &fill(text(UiText::PeerMenu), &[("peer", &short_peer(a.as_str()))]),
    );
    press(&view, text(UiText::RemoveAddress));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::RemoveAddress(at(&a))]
    );
    model.address_removed(
        &at(&a),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList {
                addresses: vec![configured],
            }),
        }),
    );
    view.render(&model);
    assert!(view.window().get_peers_snack_shown(), "control: it shows");
    assert!(
        view.window().get_peers_snack_action_shown(),
        "control: Undo"
    );
    // The focus the removal asked for lands before the anchor is read, and
    // is left as it is.
    for _ in 0..12 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(35));
        slint::platform::update_timers_and_animations();
        let _ = intents(&mut view, &mut model);
    }
    wait(&mut view, &mut model, &clock, 1);
    (view, model, clock)
}

/// Acceptance 24 on Peers (Remove), as a person meets it: Remove leaves
/// focus on the row that remains, the configuration address, which is in
/// the span (the row stands before the Undo it is on its way to), so the
/// snackbar is still up 10 s later whether the address was there as Peers
/// opened, was added in the same visit, or Peers was reopened after
/// both. Mutation: the peer row's own focus key (`row:<handle>`) left
/// unranked -- the anchor never taken, the row read outside the span, and
/// the snackbar closes 6 s after it appeared.
#[test]
fn a_remove_snackbar_waits_while_focus_is_on_the_row_that_remains() {
    for visit in [Visit::Before, Visit::AfterAdd, Visit::Reopened] {
        let (mut view, mut model, clock) = removed_beside_a_configuration_row(visit);
        let focus = view.window().get_focus_id().to_string();
        assert!(
            focus.starts_with("row:"),
            "control ({visit:?}): focus is on the remaining row, got {focus}"
        );
        assert!(
            view.peers_snack_clock_running(),
            "control ({visit:?}): on the clock"
        );
        wait(&mut view, &mut model, &clock, 10);
        assert!(
            view.window().get_peers_snack_shown(),
            "{visit:?}: up 10 s later"
        );
    }
}

/// The rule behind `a_remove_snackbar_waits_while_focus_is_on_the_row_that_remains`:
/// every stop Tab visits on a populated Peers page -- a configuration row,
/// an added row needing trust -- is a control the snackbar's span ranks
/// (a stop it does not rank reads as outside every span, so a snackbar
/// whose anchor is there closes 6 s on). Mutation: `row:` left out of
/// `PEERS_ROW_KEYS`.
#[test]
fn every_stop_tab_visits_on_a_populated_peers_page_is_ranked() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, t, u) = (peer(), peer(), peer());
    let configured = PeerAddress {
        origin: AddressOrigin::Configured,
        ..added(&t)
    };
    open_peers(
        &mut view,
        &mut model,
        &me,
        std::slice::from_ref(&t),
        &[configured, added(&u)],
    );
    bar_settle();
    let walk = common::tab_walk(
        view.window().window(),
        || view.window().get_focus_id().to_string(),
        bar_settle,
        40,
    );
    let line = walk.line();
    assert!(
        line.iter().any(|k| k.starts_with("row:"))
            && line.iter().any(|k| k.starts_with("row-menu:")),
        "control: the walk reached the rows: {line:?}"
    );
    // The Chats pane beside the page in a window this wide is another
    // page's: Tab walks on to it and round again.
    let unranked: Vec<&str> = interweave_human_ui_slint::rank_probe::unranked_on_peers(&line)
        .into_iter()
        .filter(|key| !matches!(*key, "conversations-heading" | "app-options"))
        .collect();
    assert!(
        unranked.is_empty(),
        "unranked stops {unranked:?} in {line:?}"
    );
}

/// Acceptance 24 on Peers (Remove): focus left where Remove put it, the
/// snackbar is up 10 s later, and focus at its Undo is in the span too; it
/// closes two minutes after it appeared. Mutations: the fixed
/// single-shot timer kept; the cap dropped; the Undo's key unranked.
#[test]
fn a_remove_snackbar_waits_while_focus_stays_and_closes_at_two_minutes() {
    let (mut view, mut model, clock) = removed();
    wait(&mut view, &mut model, &clock, 10);
    assert!(view.window().get_peers_snack_shown(), "up 10 s later");
    view.window().set_focus_id("peers-snack-action".into());
    wait(&mut view, &mut model, &clock, 50);
    assert!(view.window().get_peers_snack_shown(), "on its Undo");
    wait(&mut view, &mut model, &clock, 60);
    assert!(
        !view.window().get_peers_snack_shown(),
        "two minutes after it appeared"
    );
    assert!(!view.peers_snack_clock_running(), "its poll stops");
}

/// Focus moved before the control Remove left it on: the snackbar closes
/// 6 s later; coming back into the span before then starts the 6 s again
/// in full; the pointer on it holds it. Mutations: the pointer ignored;
/// every control ranked in the span; the deadline never cleared.
#[test]
fn a_remove_snackbar_closes_six_seconds_after_focus_moves_before_its_anchor() {
    let (mut view, mut model, clock) = removed();
    view.window().set_focus_id("peers-title".into());
    wait(&mut view, &mut model, &clock, 5);
    assert!(view.window().get_peers_snack_shown(), "5 s of 6");
    view.window().set_focus_id("peers-done".into());
    wait(&mut view, &mut model, &clock, 20);
    view.window().set_focus_id("peers-title".into());
    wait(&mut view, &mut model, &clock, 5);
    assert!(view.window().get_peers_snack_shown(), "5 s of the new 6");
    view.window().set_peers_snack_pointer_on(true);
    wait(&mut view, &mut model, &clock, 30);
    assert!(view.window().get_peers_snack_shown(), "held by the pointer");
    view.window().set_peers_snack_pointer_on(false);
    wait(&mut view, &mut model, &clock, 5);
    assert!(view.window().get_peers_snack_shown(), "5 s since it left");
    wait(&mut view, &mut model, &clock, 2);
    assert!(
        !view.window().get_peers_snack_shown(),
        "6 s after the pointer left"
    );
}

/// Add-a-peer section 5.2: Undo pressed, its change awaited, holds the
/// action, and the snackbar does not close by time while it is held --
/// focus left before its anchor, outside the span, so neither the span nor
/// the pointer holds it -- past its 6 s and past its two minutes; the
/// answer then takes it away as section 5.7 gives (an Undo done). Mutation:
/// the hold ignored (`SnackWait::hold` never setting `held`): it closes 6 s
/// after focus left.
#[test]
fn a_peers_snackbar_held_by_its_own_change_stays_until_the_answer() {
    let (mut view, mut model, clock) = removed();
    let id = view.window().get_peers_snack_id();
    view.window().set_focus_id("peers-title".into());
    wait(&mut view, &mut model, &clock, 2);
    view.window().invoke_peers_snack_pressed(id);
    let asked = intents(&mut view, &mut model);
    let [Intent::AddAddresses(lines)] = asked.as_slice() else {
        panic!("control: Undo asks the add back, got {asked:?}");
    };
    let lines = lines.clone();
    assert!(
        view.window().get_peers_busy(),
        "control: its change awaited"
    );
    // Focus where the press left it is the action's; put it back outside.
    view.window().set_focus_id("peers-title".into());
    wait(&mut view, &mut model, &clock, 10);
    assert!(view.window().get_peers_snack_shown(), "held past its 6 s");
    wait(&mut view, &mut model, &clock, 120);
    assert!(view.window().get_peers_snack_shown(), "held past 2 minutes");
    assert_eq!(view.window().get_peers_snack_id(), id, "control: the same");
    let address = lines[0].clone();
    model.addresses_added(
        &lines,
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added { peer: None },
            list: Ok(AddressList {
                addresses: vec![PeerAddress {
                    address,
                    ..added(&peer())
                }],
            }),
        }),
    );
    let _ = intents(&mut view, &mut model);
    assert!(!view.window().get_peers_busy(), "control: the wait ended");
    assert!(!view.window().get_peers_snack_shown(), "the Undo's answer");
    assert!(!view.peers_snack_clock_running(), "its poll stops");
}

/// Add-a-peer section 5.2: another change awaited holds the action too --
/// here an add whose page Back closed, whose answer shows no snackbar of
/// its own (section 5.3) and leaves this one shown. Focus outside the span
/// with 3 s of the 6 run, the add then holds it past its two minutes; when
/// the wait ends its time starts again from its full length: still shown
/// 5 s after, gone by 7 s. Mutations: the hold ignored (gone before the
/// wait ends); the two minutes left counted from its appearing (gone at
/// the first look after); the 3 s left of its timeout resumed (gone 3 s
/// after).
#[test]
fn a_peers_snackbar_held_by_another_change_starts_its_time_again_in_full() {
    let (mut view, mut model, clock) = removed();
    let id = view.window().get_peers_snack_id();
    view.window().set_focus_id("peers-title".into());
    wait(&mut view, &mut model, &clock, 3);
    assert!(view.window().get_peers_snack_shown(), "control: 3 s of 6");
    let c = at(&peer());
    let mut asked = model.peers_input(PeersInput::OpenAdd);
    asked.extend(model.peers_input(PeersInput::FieldChanged(c.clone())));
    asked.extend(model.peers_input(PeersInput::Add));
    asked.extend(model.peers_input(PeersInput::Close));
    assert_eq!(asked, vec![Intent::AddAddresses(vec![c.clone()])]);
    view.render(&model);
    assert!(view.window().get_peers_busy(), "control: the add awaited");
    // The close sends focus to Add an address, in the span: back outside.
    settle_view(&mut view, &mut model);
    view.window().set_focus_id("peers-title".into());
    wait(&mut view, &mut model, &clock, 130);
    assert!(view.window().get_peers_snack_shown(), "held past 2 minutes");
    model.addresses_added(
        std::slice::from_ref(&c),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added { peer: None },
            list: Ok(AddressList {
                addresses: vec![PeerAddress {
                    address: c.clone(),
                    ..added(&peer())
                }],
            }),
        }),
    );
    view.render(&model);
    assert!(!view.window().get_peers_busy(), "control: the wait ended");
    assert!(
        view.window().get_peers_snack_shown(),
        "control: still shown"
    );
    assert_eq!(view.window().get_peers_snack_id(), id, "control: the same");
    assert_eq!(view.window().get_focus_id().as_str(), "peers-title");
    wait(&mut view, &mut model, &clock, 5);
    assert!(
        view.window().get_peers_snack_shown(),
        "5 s of its full 6 from the wait's end"
    );
    wait(&mut view, &mut model, &clock, 2);
    assert!(!view.window().get_peers_snack_shown(), "its full 6 s ran");
}

/// A snackbar with no action keeps its fixed time and runs no clock: the
/// superseded removal's, whose view clock is never stepped. Mutation:
/// every Peers snackbar given the clock.
#[test]
fn a_peers_snackbar_without_an_action_runs_no_clock_and_closes_at_ten_seconds() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a)]);
    let _ = model.peers_input(interweave_human_ui_model::PeersInput::Remove(at(&a)));
    model.address_removed(&at(&a), superseded(&[added(&a)]));
    view.render(&model);
    assert!(view.window().get_peers_snack_shown());
    assert!(!view.window().get_peers_snack_action_shown(), "no action");
    assert!(!view.peers_snack_clock_running(), "no clock");
    for ms in [6_100, 3_000] {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
        let _ = intents(&mut view, &mut model);
        assert!(view.window().get_peers_snack_shown(), "{ms}");
    }
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1_000));
    let _ = intents(&mut view, &mut model);
    assert!(!view.window().get_peers_snack_shown(), "gone at 10 s");
}

/// Two short turns, as a focus move takes to be reported.
fn bar_settle() {
    for _ in 0..2 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        slint::platform::update_timers_and_animations();
    }
}

/// Identities section 11, "Keys": a right-to-left window mirrors where
/// the controls stand and never their Tab order or reading order. On
/// Peers, Close comes first and the title next in both directions, the
/// arrow standing at the right right to left. Mutation: Close declared
/// after the title under `root.rtl` again.
#[test]
fn bar_tab_order_peers_is_the_same_right_to_left() {
    let back = text(UiText::BackToConversations);
    let walk = |rtl: bool| {
        let mut view = view();
        let mut model = UiModel::new();
        view.window().set_rtl(rtl);
        open_peers(&mut view, &mut model, &peer(), &[], &[]);
        bar_settle();
        let arrow = labelled(&view, back);
        assert_eq!(arrow.len(), 1, "one arrow");
        let title = labelled(&view, text(UiText::PeersTitle));
        assert_eq!(
            arrow[0].absolute_position().x > title.last().expect("a title").absolute_position().x,
            rtl,
            "placed mirrored"
        );
        let order = common::reading_order(view.window(), &[back, text(UiText::PeersTitle)]);
        let walk = common::tab_walk(
            view.window().window(),
            || view.window().get_focus_id().to_string(),
            bar_settle,
            6,
        );
        // Nothing declared later takes the pointer from the placed arrow.
        common::tap(view.window().window(), &arrow[0]);
        let _ = intents(&mut view, &mut model);
        assert!(
            !view.window().get_peers_page(),
            "a tap on the arrow closes Peers (rtl {rtl})"
        );
        (walk, order)
    };
    let ((ltr, ltr_order), (rtl, rtl_order)) = (walk(false), walk(true));
    common::assert_tab_order_unmirrored(&ltr, &rtl, &["close-peers", "peers-title"]);
    assert_eq!(rtl_order, ltr_order, "the reading order, right to left");
    assert_eq!(ltr_order, [back, text(UiText::PeersTitle)]);
    // The snackbar wait ranks by this walk, right to left too.
    common::assert_ranking_follows(
        interweave_human_ui_slint::rank_probe::Page::Peers,
        &rtl,
        &["close-peers", "peers-title"],
    );
}

/// Time for a focus the page asked to land.
fn settle_peers_focus() {
    for _ in 0..12 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(35));
        slint::platform::update_timers_and_animations();
    }
}

/// Peers from the app options under a fresh model -- Android makes one at
/// each change of the service's running state -- takes focus on its title
/// as it does under the first model: the fresh model's focus mark is
/// above the one the model before asked by, as every model's marks come
/// from one process-wide sequence (identities'
/// `a_fresh_models_first_focus_request_is_carried_out`, j378).
/// Mutation: Peers' `ask_focus` counting per model from one.
#[test]
fn peers_under_a_fresh_model_takes_focus_on_its_title() {
    let mut view = view();
    let mut before = UiModel::new();
    let me = peer();
    open_peers(&mut view, &mut before, &me, &[], &[]);
    settle_peers_focus();
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "peers-title",
        "control: the first model"
    );
    let asked = before.peers().focus().1;
    view.window().invoke_close_peers();
    let _ = intents(&mut view, &mut before);
    settle_peers_focus();
    assert!(!view.window().get_peers_page(), "control: Peers closed");

    let mut model = UiModel::new();
    view.render(&model);
    view.forget_window_reports();
    view.render(&model);
    open_peers(&mut view, &mut model, &me, &[], &[]);
    settle_peers_focus();
    assert_eq!(view.window().get_focus_id().as_str(), "peers-title");
    assert!(
        model.peers().focus().1 > asked,
        "the fresh model's is newer"
    );
}

/// A kept Peers model, shown again after a newer one has asked focus, moves
/// no focus: its mark is non-zero -- it asked once, and that request was
/// carried out -- but below the one the view carried out last.
/// Mutation: the view's comparison back to `!=` (`peers.rs`, `fresh`) --
/// focus goes to the title again.
#[test]
fn a_kept_peers_models_older_focus_request_moves_no_focus() {
    let mut view = view();
    let me = peer();
    let mut kept = UiModel::new();
    open_peers(&mut view, &mut kept, &me, &[], &[]);
    settle_peers_focus();
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "peers-title",
        "control: the kept model's request is carried out"
    );
    view.window().invoke_close_peers();
    let _ = intents(&mut view, &mut kept);
    settle_peers_focus();

    let mut newer = UiModel::new();
    view.render(&newer);
    open_peers(&mut view, &mut newer, &me, &[], &[]);
    settle_peers_focus();
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "peers-title",
        "control: the newer model's request is carried out"
    );
    let (older, newest) = (kept.peers().focus().1, newer.peers().focus().1);
    assert!(0 < older && older < newest, "control: {older} < {newest}");

    // The person moves on; the kept model is drawn again under the open
    // page.
    let window = view.window();
    window.set_focus_target("add-address".into());
    window.set_focus_seq(window.get_focus_seq().wrapping_add(1));
    settle_peers_focus();
    assert_eq!(view.window().get_focus_id().as_str(), "add-address");
    view.render(&kept);
    settle_peers_focus();
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "add-address",
        "the kept model's carried-out request is not applied again"
    );
}

/// Undo done puts focus on the row it brought back (design section 5.7's
/// Undo row, section 8): Tab to the snackbar's Undo and Enter, its answer
/// given, and the row the answer lists again holds focus. Mutation: the
/// model's `undone` asking no focus fails it. What it cannot see: the
/// desktop event loop passing both focus bumps before the new row exists,
/// which the testing backend never does -- desktop-e2e `peers_undo.rs`
/// holds that.
#[test]
fn an_undo_done_focuses_the_row_it_brought_back() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    let menu = fill(text(UiText::PeerMenu), &[("peer", &short_peer(a.as_str()))]);
    press(&view, &menu);
    press(&view, text(UiText::RemoveAddress));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::RemoveAddress(at(&a))]
    );
    model.address_removed(
        &at(&a),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList {
                addresses: vec![added(&b)],
            }),
        }),
    );
    view.render(&model);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    // The person Tabs to Undo and presses Enter on it.
    let key = |view: &View, k: slint::platform::Key| {
        let text: slint::SharedString = k.into();
        let window = view.window().window();
        window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
        slint::platform::update_timers_and_animations();
    };
    for _ in 0..30 {
        if view.window().get_focus_id().as_str() == "peers-snack-action" {
            break;
        }
        key(&view, slint::platform::Key::Tab);
        let _ = intents(&mut view, &mut model);
    }
    assert_eq!(view.window().get_focus_id().as_str(), "peers-snack-action");
    key(&view, slint::platform::Key::Return);
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::AddAddresses(vec![at(&a)])]
    );
    model.addresses_added(
        &[at(&a)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            list: Ok(AddressList {
                addresses: vec![added(&a), added(&b)],
            }),
        }),
    );
    let _ = intents(&mut view, &mut model);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    view.render(&model);
    assert!(
        !view.window().get_peers_snack_shown(),
        "as Undo done: no snackbar"
    );
    let id = view.window().get_focus_id();
    assert!(
        id.starts_with("row:"),
        "focus on the row brought back, not {id:?}"
    );
    let ring = common::shown_ring(view.window());
    assert!(ring.is_some(), "a ring drawn on it");
}

/// The window's two announcement slots as they stand: each announcement
/// swaps them, so a render that said nothing leaves them as they were.
fn announcement_slots(view: &View) -> [String; 2] {
    [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ]
}

/// A model made after the page was opened, as `open_peers` leaves one: both
/// lists read in.
fn peers_read(me: &TransportIdentity, rows: &[PeerAddress]) -> UiModel {
    let mut model = UiModel::new();
    let _ = model.trust_settings_mut().opened();
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: Some(me.clone()),
        allowed: Vec::new(),
    }));
    model.addresses_read(Ok(AddressList {
        addresses: rows.to_vec(),
    }));
    model
}

/// `act` under a kept model and then under a newer one, as models of one
/// identity are made under one view; then the kept model drawn again and
/// the newer one once more. Each said what `act` makes it say, once: the
/// renders after say nothing, for the view's marks are the highest it has
/// seen, not the last.
fn kept_models_say_nothing_twice(rows: &[PeerAddress], act: impl Fn(&mut View, &mut UiModel)) {
    let mut view = view();
    let me = peer();
    let mut kept = UiModel::new();
    open_peers(&mut view, &mut kept, &me, &[], rows);
    let before = announcement_slots(&view);
    act(&mut view, &mut kept);
    assert_ne!(
        announcement_slots(&view),
        before,
        "control: the kept said it"
    );
    let mut newer = peers_read(&me, rows);
    view.render(&newer);
    let before = announcement_slots(&view);
    act(&mut view, &mut newer);
    let heard = announcement_slots(&view);
    assert_ne!(heard, before, "control: the newer said it");

    view.render(&kept);
    assert_eq!(
        announcement_slots(&view),
        heard,
        "the kept model said nothing"
    );
    view.render(&newer);
    assert_eq!(announcement_slots(&view), heard, "nor the newer, again");
}

/// A note under the field said under a kept model is not said again when
/// that model is drawn after a newer one's, nor is the newer one's said
/// twice. Mutation: `note_seen` assigned the model's count instead of
/// raised to it (`peers.rs`).
#[test]
fn a_kept_peers_models_older_note_does_not_lower_what_the_view_has_said() {
    kept_models_say_nothing_twice(&[], |view, model| {
        let _ = model.peers_input(PeersInput::OpenAdd);
        view.render(model);
        let _ = model.peers_input(PeersInput::Add);
        view.render(model);
    });
}

/// The trust line said again under a kept model is not said again when
/// that model is drawn after a newer one's. Mutation: `trust_line_seen`
/// assigned the model's mark instead of raised to it (`peers.rs`).
#[test]
fn a_kept_peers_models_older_trust_line_does_not_lower_what_the_view_has_said() {
    use interweave_human_client_api::TrustProblem;
    let a = peer();
    kept_models_say_nothing_twice(&[added(&a)], |view, model| {
        let settle = |view: &mut View, model: &mut UiModel| {
            view.render(model);
            for _ in 0..2 {
                i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
            }
            view.render(model);
        };
        let _ = model.trust_settings_mut().opened();
        model
            .trust_settings_mut()
            .read(Err(TrustProblem::Unavailable));
        settle(view, model);
        assert_eq!(
            model.peers_input(PeersInput::TrustReadAgain),
            vec![Intent::ReadTrust]
        );
        model
            .trust_settings_mut()
            .read(Err(TrustProblem::Unavailable));
        let _ = model.peers_turn();
        settle(view, model);
    });
}

/// `UndoCheckedListed` said under a kept model is not said again when that
/// model is drawn after a newer one's. Mutation: `undo_listed_seen`
/// assigned the model's mark instead of raised to it (`peers.rs`).
#[test]
fn a_kept_peers_models_older_undo_checked_listed_does_not_lower_what_the_view_has_said() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let a = peer();
    kept_models_say_nothing_twice(&[added(&a)], |view, model| {
        let _ = model.peers_input(PeersInput::Remove(at(&a)));
        model.address_removed(
            &at(&a),
            Ok(AddressAnswer {
                outcome: AddressOutcome::Removed,
                list: Ok(AddressList::default()),
            }),
        );
        let _ = model.peers_input(PeersInput::Undo);
        model.addresses_added(
            &[at(&a)],
            Err(AddressChangeFailure::Unconfirmed(
                AddressProblem::Unavailable,
            )),
        );
        model.addresses_read(Err(AddressProblem::Unavailable));
        let _ = model.peers_input(PeersInput::SnackClosed { from_action: false });
        view.render(model);
        let before = announcement_slots(view);
        model.addresses_read(Ok(AddressList {
            addresses: vec![added(&a)],
        }));
        view.render(model);
        assert_ne!(announcement_slots(view), before, "control: said");
    });
}

/// A snackbar announced under a kept model is not announced again when that
/// model is drawn after a newer one's. Mutation: `snack_seen` assigned the
/// model's count instead of raised to it (`peers.rs`).
#[test]
fn a_kept_peers_models_older_snackbar_does_not_lower_what_the_view_has_said() {
    let a = peer();
    kept_models_say_nothing_twice(&[added(&a)], |view, model| {
        let _ = model.peers_input(PeersInput::Remove(at(&a)));
        model.address_removed(
            &at(&a),
            Ok(AddressAnswer {
                outcome: AddressOutcome::Removed,
                list: Ok(AddressList::default()),
            }),
        );
        view.render(model);
        assert!(view.window().get_peers_snack_shown(), "control: drawn");
    });
}

/// A removal's read back, said to the view under a kept model, is not
/// carried out again when that model is drawn after a newer one's: focus
/// the person put on the row's own control stays, though the newer model's
/// read back is for that row. Mutation: `read_back_seen` assigned the
/// model's mark instead of raised to it (`peers.rs`) -- focus goes to the
/// row's menu button again.
#[test]
fn a_kept_peers_models_older_read_back_does_not_lower_what_the_view_has_carried_out() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let settle = |view: &mut View, model: &mut UiModel| {
        view.render(model);
        for _ in 0..3 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
        }
        view.render(model);
    };
    let handle_of = |view: &View, address: &str| {
        let rows = view.window().get_peer_rows();
        (0..rows.row_count())
            .filter_map(|i| rows.row_data(i))
            .find(|r| r.address.as_str() == address)
            .expect("the row")
            .handle
    };
    let (me, a, b) = (peer(), peer(), peer());
    let rows = [added(&a), added(&b)];
    // B's removal, unconfirmed, its snackbar gone and the read that
    // follows listing the row: the read back puts focus on B's menu.
    let removed_and_read_back = |view: &mut View, model: &mut UiModel| {
        // Focus where the Remove's press leaves it, the removal's place
        // (section 5.2): the answer moves focus only from there.
        let menu = format!("row-menu:{}", handle_of(view, &at(&b)));
        focus_on(view, model, &menu);
        let _ = model.peers_input(PeersInput::Remove(at(&b)));
        model.address_removed(
            &at(&b),
            Err(AddressChangeFailure::Unconfirmed(
                AddressProblem::Unavailable,
            )),
        );
        let _ = model.peers_turn();
        model.addresses_read(Err(AddressProblem::Unavailable));
        settle(view, model);
        let id = view.window().get_peers_snack_id();
        view.window().invoke_peers_snack_closed(id);
        let _ = intents(view, model);
        settle(view, model);
        assert_eq!(model.peers_turn(), Some(Intent::ReadAddresses));
        model.addresses_read(Ok(AddressList {
            addresses: rows.to_vec(),
        }));
        settle(view, model);
        let menu = format!("row-menu:{}", handle_of(view, &at(&b)));
        assert_eq!(view.window().get_focus_id().as_str(), menu, "control");
    };

    let mut view = view();
    let mut kept = UiModel::new();
    open_peers(&mut view, &mut kept, &me, &[], &rows);
    removed_and_read_back(&mut view, &mut kept);
    let mut newer = peers_read(&me, &rows);
    view.render(&newer);
    removed_and_read_back(&mut view, &mut newer);
    assert!(
        kept.peers().read_back().1 < newer.peers().read_back().1,
        "control: the kept model's read back is older"
    );

    // The person moves focus to the row itself.
    let row = format!("row:{}", handle_of(&view, &at(&b)));
    let window = view.window();
    window.set_focus_target(row.clone().into());
    window.set_focus_seq(window.get_focus_seq().wrapping_add(1));
    settle(&mut view, &mut newer);
    assert_eq!(view.window().get_focus_id().as_str(), row, "control: moved");

    settle(&mut view, &mut kept);
    assert_eq!(view.window().get_focus_id().as_str(), row, "the kept one");
    settle(&mut view, &mut newer);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        row,
        "the newer one's read back is not carried out again"
    );
}

/// A snackbar taken with its row, carried out under a newer model, is
/// not carried out again when a kept model with an older mark is drawn
/// between: focus on the kept model's own snackbar action is no Try
/// again of the newer model's taken snackbar. Mutation:
/// `snack_taken_seen` assigned the model's mark instead of raised to it
/// (`peers.rs`) -- `PeerRowGoneAfterAct` is said again.
#[test]
fn a_kept_peers_models_older_snack_taken_does_not_lower_what_the_view_has_carried_out() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    let rows = [added(&a), added(&b), added(&c)];
    let failed = || Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable));
    // B's removal not made, focus on its Try again, then a read without B.
    let taken = |view: &mut View, model: &mut UiModel| {
        let menu = format!("row-menu:{}", row_handle(view, &at(&b)));
        focus_on(view, model, &menu);
        let _ = model.peers_input(PeersInput::Remove(at(&b)));
        model.address_removed(&at(&b), failed());
        settle_view(view, model);
        focus_on(view, model, "peers-snack-action");
        model.addresses_read(Ok(AddressList {
            addresses: vec![added(&a), added(&c)],
        }));
        settle_view(view, model);
        let a_row = format!("row:{}", row_handle(view, &at(&a)));
        assert_eq!(view.window().get_focus_id().as_str(), a_row, "control");
    };

    let mut view = view();
    let mut kept = UiModel::new();
    open_peers(&mut view, &mut kept, &me, &[], &rows);
    taken(&mut view, &mut kept);
    let mut newer = peers_read(&me, &rows);
    view.render(&newer);
    taken(&mut view, &mut newer);
    assert!(
        kept.peers().snack_taken().1 < newer.peers().snack_taken().1,
        "control: the kept model's take is older"
    );

    // The kept model shows a snackbar of its own, focus on its action.
    let _ = kept.peers_input(PeersInput::Remove(at(&a)));
    kept.address_removed(&at(&a), failed());
    settle_view(&mut view, &mut kept);
    focus_on(&mut view, &mut kept, "peers-snack-action");
    assert!(view.window().get_peers_snack_shown(), "control: on show");
    let before = [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ];
    view.render(&newer);
    let slots = [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ];
    assert_eq!(
        slots, before,
        "the newer one's take is not carried out again"
    );
}

/// Focus on a control by its key, as a person's Tab would put it there.
fn focus_on(view: &mut View, model: &mut UiModel, key: &str) {
    // Any request still on its way lands first: Peers' title, opening.
    settle_view(view, model);
    view.window().set_focus_target(key.into());
    view.window()
        .set_focus_seq(view.window().get_focus_seq().wrapping_add(1));
    settle_view(view, model);
    assert_eq!(view.window().get_focus_id().as_str(), key, "the control");
}

/// A Remove's answer moves focus only while focus is still on the
/// removal's place, that row or a control of it (design sections 5.2 and
/// 8): Remove done to the next row, `RemoveFailed` to the row's menu
/// button, neither row-gone text said; focus the person moved elsewhere
/// while the answer was awaited stays where they put it, the snackbar
/// shown as usual.
#[test]
fn a_removals_answer_moves_focus_only_from_its_place() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    for (done, moved) in [(true, false), (false, false), (true, true), (false, true)] {
        let case = format!("done {done}, moved {moved}");
        let mut view = view();
        let mut model = UiModel::new();
        let (me, a, b, c) = (peer(), peer(), peer(), peer());
        // Added rows show newest first: C, B, A.
        open_peers(
            &mut view,
            &mut model,
            &me,
            &[],
            &[added(&a), added(&b), added(&c)],
        );
        let b_handle = row_handle(&view, &at(&b));
        focus_on(&mut view, &mut model, &format!("row-menu:{b_handle}"));
        assert_eq!(
            model.peers_input(PeersInput::Remove(at(&b))),
            vec![Intent::RemoveAddress(at(&b))],
            "{case}"
        );
        view.render(&model);
        if moved {
            focus_on(&mut view, &mut model, "add-address");
        }
        let reply = if done {
            Ok(AddressAnswer {
                outcome: AddressOutcome::Removed,
                list: Ok(AddressList {
                    addresses: vec![added(&a), added(&c)],
                }),
            })
        } else {
            Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable))
        };
        model.address_removed(&at(&b), reply);
        view.render(&model);
        assert!(
            view.window().get_peers_snack_shown(),
            "{case}: its snackbar"
        );
        let said = [text(UiText::PeerRowGone), text(UiText::PeerRowGoneAfterAct)];
        for slot in [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ] {
            assert!(!said.iter().any(|g| slot.contains(g)), "{case}: {slot}");
        }
        settle_view(&mut view, &mut model);
        let wanted = match (done, moved) {
            (_, true) => "add-address".to_owned(),
            (true, false) => format!("row:{}", row_handle(&view, &at(&a))),
            (false, false) => format!("row-menu:{b_handle}"),
        };
        assert_eq!(view.window().get_focus_id().as_str(), wanted, "{case}");
    }
}

/// A Remove answered `RemoveFailed`, and a read that no longer lists
/// its row, both reaching the model before the view renders: focus on
/// the row's menu button, the removal's place, goes to the row drawn
/// after it, `PeerRowGoneAfterAct` said first (design section 8's first
/// row-gone row), and `PeerRowGone` not said.
#[test]
fn a_failed_removals_row_a_read_drops_is_said_as_focus_moves() {
    failed_removal_then_dropped(false);
}

/// The control: focus moved off the removal's place before the answer,
/// so nothing is said and focus stays where the person put it.
#[test]
fn a_failed_removals_row_dropped_with_focus_moved_off_says_nothing() {
    failed_removal_then_dropped(true);
}

fn failed_removal_then_dropped(moved: bool) {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    open_peers(
        &mut view,
        &mut model,
        &me,
        &[],
        &[added(&a), added(&b), added(&c)],
    );
    let b_handle = row_handle(&view, &at(&b));
    let c_key = format!("row:{}", row_handle(&view, &at(&c)));
    focus_on(&mut view, &mut model, &format!("row-menu:{b_handle}"));
    assert_eq!(
        model.peers_input(PeersInput::Remove(at(&b))),
        vec![Intent::RemoveAddress(at(&b))]
    );
    view.render(&model);
    if moved {
        focus_on(&mut view, &mut model, &c_key);
    }
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&a), added(&c)],
    }));
    view.render(&model);
    let slots = [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ];
    let after_act = text(UiText::PeerRowGoneAfterAct);
    assert_eq!(
        slots.iter().any(|s| s.starts_with(after_act)),
        !moved,
        "moved {moved}: {slots:?}"
    );
    let focused = text(UiText::PeerRowGone);
    assert!(
        !slots.iter().any(|s| s.contains(focused)),
        "moved {moved}: {slots:?}"
    );
    // The outcome and the dropping read in one render: no snackbar
    // drawn, and PeerRowGoneAfterAct alone, with no RemoveFailed line
    // (design section 5.7).
    assert!(!view.window().get_peers_snack_shown(), "moved {moved}");
    let failed = text(UiText::RemoveFailed);
    assert!(
        !slots.iter().any(|s| s.contains(failed)),
        "moved {moved}: {slots:?}"
    );
    if !moved {
        assert!(slots.iter().any(|s| s == after_act), "alone: {slots:?}");
    }
    settle_view(&mut view, &mut model);
    let wanted = if moved {
        c_key
    } else {
        format!("row:{}", row_handle(&view, &at(&a)))
    };
    assert_eq!(
        view.window().get_focus_id().as_str(),
        wanted,
        "moved {moved}"
    );
}

/// An Undo left unknown whose snackbar the person closed, focus put on
/// Add an address meanwhile, the read that decides it listing the
/// address (design section 8): `UndoCheckedListed` is announced once, no
/// line is drawn, and focus stays where it was.
#[test]
fn an_undo_a_read_lists_after_its_snackbar_went_is_announced_once_and_moves_no_focus() {
    use interweave_human_client_api::{
        AddressAnswer, AddressChangeFailure, AddressOutcome, AddressProblem,
    };
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a)]);
    let _ = model.peers_input(PeersInput::Remove(at(&a)));
    model.address_removed(
        &at(&a),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList { addresses: vec![] }),
        }),
    );
    let _ = model.peers_input(PeersInput::Undo);
    model.addresses_added(
        &[at(&a)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = model.peers_turn();
    model.addresses_read(Err(AddressProblem::Unavailable));
    settle_view(&mut view, &mut model);
    assert_eq!(
        view.window().get_peers_snack_text().as_str(),
        text(UiText::UndoUnknown),
        "control: on show"
    );
    focus_on(&mut view, &mut model, "add-address");
    let id = view.window().get_peers_snack_id();
    view.window().invoke_peers_snack_closed(id);
    let _ = intents(&mut view, &mut model);
    assert!(!view.window().get_peers_snack_shown(), "gone");
    // The read that decides it is the next one that arrives, as the one a
    // session becoming ready starts.
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&a)],
    }));
    view.render(&model);
    let slots = |view: &View| {
        [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ]
    };
    let said = slots(&view);
    let listed = text(UiText::UndoCheckedListed);
    assert_eq!(
        said.iter().filter(|s| s.as_str() == listed).count(),
        1,
        "said once, alone: {said:?}"
    );
    assert!(!view.window().get_peers_snack_shown(), "no visible line");
    settle_view(&mut view, &mut model);
    assert_eq!(slots(&view), said, "said once");
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "add-address",
        "focus stays where it was"
    );
}

/// A `RemoveFailed` landing once a failed read has left Peers unreadable
/// says no `PeerRowGoneAfterAct` when a later read lacks the row, and moves
/// no focus (design sections 5.7 and 8). `batched`: the failed read, the
/// answer and the later read all reach the model before the view renders,
/// with focus still on the row's menu. A pin: it passes without the model's
/// change too, since the failed read's own focus request for the problem
/// line is a fresh one in that render and holds back any read back; the
/// model's `a_failed_removal_landing_on_unreadable_peers_*` tests are what
/// fail without it.
#[test]
fn a_failed_removal_on_unreadable_peers_says_no_row_gone_after_a_later_read() {
    for batched in [false, true] {
        failed_removal_on_unreadable_peers(batched);
    }
}

fn failed_removal_on_unreadable_peers(batched: bool) {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let case = format!("batched {batched}");
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    // Added rows show newest first: B, A.
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    let menu = format!("row-menu:{}", row_handle(&view, &at(&b)));
    focus_on(&mut view, &mut model, &menu);
    // A read on its way as Remove is pressed, and failing before its answer.
    let _ = model.peers_input(PeersInput::Opened);
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.addresses_read(Err(AddressProblem::Unavailable));
    if !batched {
        settle_view(&mut view, &mut model);
    }
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    if !batched {
        settle_view(&mut view, &mut model);
        assert!(
            !view.window().get_peers_snack_shown(),
            "{case}: no snackbar"
        );
    }
    let focus_before = view.window().get_focus_id().to_string();
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&a)],
    }));
    view.render(&model);
    let slots = [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ];
    let after_act = text(UiText::PeerRowGoneAfterAct);
    assert!(
        !slots.iter().any(|s| s.contains(after_act)),
        "{case}: {slots:?}"
    );
    assert!(!view.window().get_peers_snack_shown(), "{case}");
    if !batched {
        settle_view(&mut view, &mut model);
        assert_eq!(
            view.window().get_focus_id().as_str(),
            focus_before,
            "{case}: focus not moved"
        );
    }
}

/// Focus on the Try again of a `RemoveFailed` snackbar that a read
/// takes away with its row: the snackbar goes, focus goes to the row
/// drawn after the row's place, `PeerRowGoneAfterAct` said first (design
/// sections 5.7 and 8).
#[test]
fn focus_on_a_failed_removals_try_again_follows_its_row_gone() {
    failed_removals_snackbar_taken(false);
}

/// The control: focus elsewhere stays, and nothing is said.
#[test]
fn a_failed_removals_snackbar_gone_with_focus_elsewhere_says_nothing() {
    failed_removals_snackbar_taken(true);
}

fn failed_removals_snackbar_taken(elsewhere: bool) {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let case = format!("elsewhere {elsewhere}");
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    open_peers(
        &mut view,
        &mut model,
        &me,
        &[],
        &[added(&a), added(&b), added(&c)],
    );
    let b_handle = row_handle(&view, &at(&b));
    let c_key = format!("row:{}", row_handle(&view, &at(&c)));
    focus_on(&mut view, &mut model, &format!("row-menu:{b_handle}"));
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    settle_view(&mut view, &mut model);
    assert!(view.window().get_peers_snack_shown(), "{case}: on show");
    let key = if elsewhere {
        c_key.as_str()
    } else {
        "peers-snack-action"
    };
    focus_on(&mut view, &mut model, key);
    let before = [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ];
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&a), added(&c)],
    }));
    view.render(&model);
    assert!(!view.window().get_peers_snack_shown(), "{case}: taken");
    let slots = [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ];
    if elsewhere {
        assert_eq!(slots, before, "{case}: nothing said");
    } else {
        let after_act = text(UiText::PeerRowGoneAfterAct);
        assert!(slots.iter().any(|s| s == after_act), "{case}: {slots:?}");
    }
    settle_view(&mut view, &mut model);
    let wanted = if elsewhere {
        c_key
    } else {
        format!("row:{}", row_handle(&view, &at(&a)))
    };
    assert_eq!(view.window().get_focus_id().as_str(), wanted, "{case}");
}

/// Focus on an earlier snackbar's held Undo while a removal from a row's
/// menu awaits its answer, and that answer's snackbar has no action
/// (`RemoveSuperseded`): the Undo goes, and focus follows the answer to
/// the row's menu button as from the removal's place, never left on the
/// window (design sections 5.2 and 8).
#[test]
fn focus_on_an_earlier_snackbars_action_follows_an_answer_with_none() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    open_peers(
        &mut view,
        &mut model,
        &me,
        &[],
        &[added(&a), added(&b), added(&c)],
    );
    let c_menu = format!("row-menu:{}", row_handle(&view, &at(&c)));
    focus_on(&mut view, &mut model, &c_menu);
    let _ = model.peers_input(PeersInput::Remove(at(&c)));
    model.address_removed(
        &at(&c),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList {
                addresses: vec![added(&a), added(&b)],
            }),
        }),
    );
    settle_view(&mut view, &mut model);
    assert!(
        view.window().get_peers_snack_action_shown(),
        "control: Undo"
    );
    let b_menu = format!("row-menu:{}", row_handle(&view, &at(&b)));
    focus_on(&mut view, &mut model, &b_menu);
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    focus_on(&mut view, &mut model, "peers-snack-action");
    assert_eq!(view.window().get_focus_id().as_str(), "peers-snack-action");
    model.address_removed(&at(&b), superseded(&[added(&a), added(&b)]));
    settle_view(&mut view, &mut model);
    assert!(!view.window().get_peers_snack_action_shown(), "no action");
    let b_menu = format!("row-menu:{}", row_handle(&view, &at(&b)));
    assert_eq!(view.window().get_focus_id().as_str(), b_menu);
}

/// Focus on the Try again of a `RemoveFailed` snackbar when a read
/// fails: Peers shows no list, the snackbar goes with it, focus goes to
/// the problem line, and no row-gone text is said (design sections 5.7
/// and 8).
#[test]
fn a_failed_read_sends_focus_on_try_again_to_the_problem_line() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    open_peers(
        &mut view,
        &mut model,
        &me,
        &[],
        &[added(&a), added(&b), added(&c)],
    );
    let b_handle = row_handle(&view, &at(&b));
    focus_on(&mut view, &mut model, &format!("row-menu:{b_handle}"));
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    settle_view(&mut view, &mut model);
    assert!(view.window().get_peers_snack_shown(), "on show");
    focus_on(&mut view, &mut model, "peers-snack-action");
    model.addresses_read(Err(AddressProblem::Unavailable));
    view.render(&model);
    assert!(!view.window().get_peers_snack_shown(), "taken");
    let slots = [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ];
    for gone in [UiText::PeerRowGoneAfterAct, UiText::PeerRowGone] {
        let gone = text(gone);
        assert!(!slots.iter().any(|s| s.contains(gone)), "{slots:?}");
    }
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id().as_str(), "peers-problem");
}

/// Focus on another control of a row -- its Trust -- as a `RemoveFailed`
/// sends it to the row's menu, and a read dropping the row before that
/// move lands: section 8's first row-gone row, `PeerRowGoneAfterAct`,
/// not the second row's `PeerRowGone`.
#[test]
fn focus_on_a_rows_control_while_its_menu_was_asked_is_gone_after_act() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b, c) = (peer(), peer(), peer(), peer());
    // Added rows show newest first: C, B, A.
    open_peers(
        &mut view,
        &mut model,
        &me,
        &[],
        &[added(&a), added(&b), added(&c)],
    );
    let b_handle = row_handle(&view, &at(&b));
    let trust = format!("row-trust:{b_handle}");
    focus_on(&mut view, &mut model, &trust);
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    // The move to B's menu is drawn; it waits for the next turn.
    view.render(&model);
    assert_eq!(view.window().get_focus_id().as_str(), trust, "not reached");
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&a), added(&c)],
    }));
    view.render(&model);
    let slots = [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ];
    let after_act = text(UiText::PeerRowGoneAfterAct);
    assert!(slots.iter().any(|s| s == after_act), "{slots:?}");
    let focused = text(UiText::PeerRowGone);
    assert!(!slots.iter().any(|s| s.contains(focused)), "{slots:?}");
    settle_view(&mut view, &mut model);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("row:{}", row_handle(&view, &at(&a)))
    );
}

/// A removal sent again by the snackbar's Try again: that Try again is
/// the removal's place too (design section 5.2), so focus on it moves as
/// the answer says -- Remove done, to the row after.
#[test]
fn a_removal_try_again_answered_moves_focus_from_the_snackbars_action() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    // Shown B, A.
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    view.render(&model);
    focus_on(&mut view, &mut model, "peers-snack-action");
    press(&view, text(UiText::TryAgain));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::RemoveAddress(at(&b))]
    );
    model.address_removed(
        &at(&b),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList {
                addresses: vec![added(&a)],
            }),
        }),
    );
    settle_view(&mut view, &mut model);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("row:{}", row_handle(&view, &at(&a)))
    );
}

/// At a Remove's press, focus goes to that row's menu button, as after
/// Copy or Escape, the row drawn as it was while its answer is awaited
/// (design section 5.2): never left on the item the menu took with it.
#[test]
fn a_remove_press_puts_focus_on_its_rows_menu_button() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    settle_view(&mut view, &mut model);
    let menu = fill(text(UiText::PeerMenu), &[("peer", &short_peer(a.as_str()))]);
    press(&view, &menu);
    settle_view(&mut view, &mut model);
    press(&view, text(UiText::RemoveAddress));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::RemoveAddress(at(&a))]
    );
    settle_view(&mut view, &mut model);
    let a_handle = row_handle(&view, &at(&a));
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("row-menu:{a_handle}")
    );
    assert_eq!(view.window().get_peer_menu(), -1, "its menu closed");
    assert_eq!(
        view.window().get_peer_rows().row_count(),
        2,
        "drawn as it was"
    );
}

fn key(view: &View, k: impl Into<slint::SharedString>) {
    let k: slint::SharedString = k.into();
    let window = view.window().window();
    window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: k.clone() });
    window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: k });
}

fn menu_of(p: &TransportIdentity) -> String {
    fill(text(UiText::PeerMenu), &[("peer", &short_peer(p.as_str()))])
}

/// Rows A and B (shown B, A), B's Remove pressed and its answer awaited,
/// focus on B's menu button.
fn removal_awaited(view: &mut View, model: &mut UiModel) -> (TransportIdentity, TransportIdentity) {
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(view, model, &me, &[], &[added(&a), added(&b)]);
    settle_view(view, model);
    press(view, &menu_of(&b));
    settle_view(view, model);
    press(view, text(UiText::RemoveAddress));
    assert_eq!(intents(view, model), vec![Intent::RemoveAddress(at(&b))]);
    settle_view(view, model);
    assert!(model.peers().busy(), "control: awaited");
    (a, b)
}

fn removed_done(model: &mut UiModel, b: &TransportIdentity, rows: Vec<PeerAddress>) {
    model.address_removed(
        &at(b),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList { addresses: rows }),
        }),
    );
}

/// One address change at a time (design section 5.2): while one awaits
/// its answer, Remove in any row's menu reads `RemoveWaiting`, is marked
/// unavailable in its accessible state (read so over Linux's AT-SPI:
/// desktop-e2e `peers_held.rs`, `read_unavailable_while_held`), and a
/// press -- Enter or its
/// accessible action -- sends nothing, the menu staying open and focus
/// on it; when the answer ends the wait it reads Remove again where it
/// is, focus unmoved, since it is not the removal's place.
#[test]
fn every_rows_remove_waits_while_a_change_is_awaited() {
    let mut view = view();
    let mut model = UiModel::new();
    let (a, b) = removal_awaited(&mut view, &mut model);
    press(&view, &menu_of(&a));
    settle_view(&mut view, &mut model);
    let a_handle = row_handle(&view, &at(&a));
    assert_eq!(view.window().get_peer_menu(), a_handle, "A's menu open");
    let waiting = labelled(&view, text(UiText::RemoveWaiting));
    assert_eq!(waiting.len(), 1, "A's Remove waits");
    assert_eq!(waiting[0].accessible_enabled(), Some(false), "unavailable");
    assert!(labelled(&view, text(UiText::RemoveAddress)).is_empty());
    key(&view, slint::platform::Key::Tab);
    settle_view(&mut view, &mut model);
    let on_it = format!("row-remove:{a_handle}");
    assert_eq!(view.window().get_focus_id().as_str(), on_it, "control");
    key(&view, slint::platform::Key::Return);
    settle_view(&mut view, &mut model);
    waiting[0].invoke_accessible_default_action();
    settle_view(&mut view, &mut model);
    assert!(intents(&mut view, &mut model).is_empty(), "nothing sent");
    assert_eq!(
        view.window().get_peer_menu(),
        a_handle,
        "the menu stays open"
    );
    assert_eq!(view.window().get_focus_id().as_str(), on_it, "focus kept");

    removed_done(&mut model, &b, vec![added(&a)]);
    settle_view(&mut view, &mut model);
    let back = labelled(&view, text(UiText::RemoveAddress));
    assert_eq!(back.len(), 1, "Remove again");
    assert_eq!(back[0].accessible_enabled(), Some(true));
    assert_eq!(view.window().get_focus_id().as_str(), on_it, "unmoved");
}

/// Focus on `RemoveWaiting` in the awaited row's own menu is on the
/// removal's place (design section 5.2): a Remove answered done takes
/// the row and its menu away, and focus goes to the row after it.
#[test]
fn remove_waiting_in_the_awaited_rows_menu_follows_the_removal() {
    let mut view = view();
    let mut model = UiModel::new();
    let (a, b) = removal_awaited(&mut view, &mut model);
    let b_handle = row_handle(&view, &at(&b));
    press(&view, &menu_of(&b));
    settle_view(&mut view, &mut model);
    key(&view, slint::platform::Key::Tab);
    settle_view(&mut view, &mut model);
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("row-remove:{b_handle}"),
        "control: on B's RemoveWaiting"
    );
    removed_done(&mut model, &b, vec![added(&a)]);
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_peer_menu(), -1, "its menu went with it");
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("row:{}", row_handle(&view, &at(&a)))
    );
}

/// A snackbar's action is held while its own change awaits its answer
/// (design section 5.2): pressed once, its change is sent and the
/// snackbar stays drawn, the action unavailable and a second press
/// sending nothing, until the answer.
#[test]
fn a_snackbars_action_is_held_while_its_change_is_awaited() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a)]);
    let _ = model.peers_input(PeersInput::Remove(at(&a)));
    removed_done(&mut model, &a, Vec::new());
    settle_view(&mut view, &mut model);
    let undo = labelled(&view, text(UiText::Undo));
    assert_eq!(undo[0].accessible_enabled(), Some(true), "control");
    press(&view, text(UiText::Undo));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::AddAddresses(vec![at(&a)])]
    );
    settle_view(&mut view, &mut model);
    assert!(
        view.window().get_peers_snack_shown(),
        "drawn until the answer"
    );
    assert_eq!(
        view.window().get_peers_snack_action().as_str(),
        text(UiText::Undo),
        "drawn under its own label"
    );
    let undo = labelled(&view, &held_name(UiText::SnackActionUnderWay, UiText::Undo));
    assert_eq!(undo.len(), 1, "named by its own change's hold");
    assert_eq!(undo[0].accessible_enabled(), Some(false), "unavailable");
    undo[0].invoke_accessible_default_action();
    settle_view(&mut view, &mut model);
    assert!(intents(&mut view, &mut model).is_empty(), "nothing sent");
}

/// A held snackbar action's accessible name: its label, then which
/// change holds it.
fn held_name(hold: UiText, action: UiText) -> String {
    fill(text(hold), &[("action", text(action))])
}

/// The snackbar's action named by the change that holds it (design
/// section 5.2, `SnackActionUnderWay`, `SnackActionWaitingOther`): its
/// label alone while free; `SnackActionWaitingOther` while another change
/// -- an add Back left out -- awaits its answer, back to its label when
/// that wait ends with the same snackbar kept; `SnackActionUnderWay`
/// while its own Undo awaits, through the read back of a lost answer.
/// Its drawn label is `Undo` throughout. Each hold's name is announced
/// once, politely, as it begins with focus on the action, its own press
/// included, and its end says nothing (section 5.2). Mutations: the name
/// set only as a new snackbar shows (no hold's name reaches the snackbar
/// on show); the two holds swapped; the rising edge said on every render
/// (said again through the read back); the announcement dropped.
#[test]
fn a_held_snackbar_actions_name_says_which_change_holds_it() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let (mut view, mut model, _clock) = removed();
    let id = view.window().get_peers_snack_id();
    focus_on(&mut view, &mut model, "peers-snack-action");
    let undo = text(UiText::Undo);
    let other = held_name(UiText::SnackActionWaitingOther, UiText::Undo);
    let own = held_name(UiText::SnackActionUnderWay, UiText::Undo);
    let drawn = |view: &View| view.window().get_peers_snack_action().to_string();
    assert_eq!(labelled(&view, undo).len(), 1, "control: its label alone");
    let before = announcements(&view);

    // Another change: an add Back left out.
    let c = at(&peer());
    let mut asked = model.peers_input(PeersInput::OpenAdd);
    asked.extend(model.peers_input(PeersInput::FieldChanged(c.clone())));
    asked.extend(model.peers_input(PeersInput::Add));
    asked.extend(model.peers_input(PeersInput::Close));
    assert_eq!(asked, vec![Intent::AddAddresses(vec![c.clone()])]);
    focus_on(&mut view, &mut model, "peers-snack-action");
    let held = labelled(&view, &other);
    assert_eq!(held.len(), 1, "another change's hold");
    assert_eq!(held[0].accessible_enabled(), Some(false));
    assert!(labelled(&view, undo).is_empty(), "not its label alone");
    assert_eq!(drawn(&view), undo, "drawn as ever");
    let said = announcements(&view);
    assert_eq!(
        said.iter().filter(|s| s.contains(&other)).count(),
        1,
        "the hold's name said once as it begins: {said:?} (before {before:?})"
    );
    // A stretch that must say nothing starts from empty slots, so any
    // announcement in it shows: settle_view renders twice, and the two
    // slots flip back to what they were after two of the same.
    let quiet = |view: &View| {
        view.window().set_announcement_a("".into());
        view.window().set_announcement_b("".into());
    };
    quiet(&view);

    // That wait ends, the same snackbar kept: its label alone again.
    model.addresses_added(
        std::slice::from_ref(&c),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added { peer: None },
            list: Ok(AddressList {
                addresses: vec![PeerAddress {
                    address: c.clone(),
                    ..added(&peer())
                }],
            }),
        }),
    );
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_peers_snack_id(), id, "control: the same");
    assert_eq!(
        announcements(&view),
        [String::new(), String::new()],
        "its end says nothing"
    );
    assert!(labelled(&view, &other).is_empty(), "the hold's name went");
    let free = labelled(&view, undo);
    assert_eq!(free.len(), 1, "its label alone");
    assert_eq!(free[0].accessible_enabled(), Some(true));

    // Its own Undo, through a lost answer's read back.
    press(&view, undo);
    let sent = intents(&mut view, &mut model);
    assert_eq!(sent.len(), 1, "the Undo sent: {sent:?}");
    settle_view(&mut view, &mut model);
    let pressed = announcements(&view);
    assert_eq!(
        pressed.iter().filter(|s| s.contains(&own)).count(),
        1,
        "its own hold's name said once, at its press: {pressed:?}"
    );
    assert_eq!(labelled(&view, &own).len(), 1, "its own change's hold");
    assert!(labelled(&view, &other).is_empty());
    assert_eq!(drawn(&view), undo, "drawn as ever");
    let Intent::AddAddresses(lines) = &sent[0] else {
        panic!("an add: {sent:?}")
    };
    quiet(&view);
    model.addresses_added(
        lines,
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    assert_eq!(model.peers_turn(), Some(Intent::ReadAddresses));
    settle_view(&mut view, &mut model);
    assert!(model.peers().busy(), "control: the read back");
    assert_eq!(view.window().get_peers_snack_id(), id, "control: the same");
    assert_eq!(labelled(&view, &own).len(), 1, "through the read back");
    assert_eq!(
        announcements(&view),
        [String::new(), String::new()],
        "the read back says it again nowhere"
    );
}

/// The moment-2 class rule (j430): a control the render makes for a
/// focus request takes focus in the pass that makes it, when it is one
/// that takes the window's pending request in its `init` -- Peers' rows,
/// row menu buttons, Add an address, the snackbar's action and the
/// problem line (lib.rs `View::focus_new_control`) -- here the restored
/// row under an Undo, the snackbar's Undo gone from under focus in that
/// same pass, with the window's `focus-id` naming it, before any timer or
/// later turn runs; only a tree walk, as a draw does, makes it here.
/// Another control made for a request takes it from the bumps and
/// retries, a turn later.
#[test]
fn an_undone_row_takes_focus_in_the_pass_that_makes_it() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    let menu = format!("row-menu:{}", row_handle(&view, &at(&a)));
    focus_on(&mut view, &mut model, &menu);
    let _ = model.peers_input(PeersInput::Remove(at(&a)));
    removed_done(&mut model, &a, vec![added(&b)]);
    settle_view(&mut view, &mut model);
    focus_on(&mut view, &mut model, "peers-snack-action");
    press(&view, text(UiText::Undo));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::AddAddresses(vec![at(&a)])]
    );
    settle_view(&mut view, &mut model);
    model.addresses_added(
        &[at(&a)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            list: Ok(AddressList {
                addresses: vec![added(&a), added(&b)],
            }),
        }),
    );
    view.render(&model);
    // The draw's walk, no timer run.
    assert!(
        !labelled(&view, &short_peer(a.as_str())).is_empty(),
        "drawn"
    );
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("row:{}", row_handle(&view, &at(&a))),
        "taken in the pass that made it"
    );
}

/// The same rule for Peers' problem line (design section 8): a keyboard
/// Remove answered not permitted takes Peers to its unreadable state,
/// the row and its menu button focus was on dropped, and the line made
/// in that pass takes focus as it is made, `focus-id` naming it before
/// any timer or later turn runs. The window's `focus-id` is reported
/// only once the line has focus (app.slint `FocusNote`'s `init`); the test
/// API reads no element's focus.
#[test]
fn a_barred_removals_problem_line_takes_focus_in_the_pass_that_makes_it() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    let menu = format!("row-menu:{}", row_handle(&view, &at(&a)));
    focus_on(&mut view, &mut model, &menu);
    let _ = model.peers_input(PeersInput::Remove(at(&a)));
    view.render(&model);
    model.address_removed(
        &at(&a),
        Err(AddressChangeFailure::NotMade(AddressProblem::NotPermitted)),
    );
    view.render(&model);
    let problem = view.window().get_peers_problem().to_string();
    // The draw's walk, no timer run.
    assert!(!labelled(&view, &problem).is_empty(), "drawn");
    assert!(
        view.window().get_peer_rows().row_count() == 0,
        "control: the row and its menu button gone"
    );
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "peers-problem",
        "taken in the pass that made it"
    );
}

/// The rule's guard: a request is taken in `init` only while it is
/// pending, never because a control made later carries the key focus
/// was once asked for. A removal left unknown takes focus to its
/// snackbar's Try again as that is made; focus moved on, the snackbar
/// left and the read back's snackbar made with an action under the same
/// key, which takes nothing back.
#[test]
fn a_control_made_again_takes_no_focus_back_once_focus_moved() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    let menu = format!("row-menu:{}", row_handle(&view, &at(&b)));
    focus_on(&mut view, &mut model, &menu);
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    let _ = model.peers_turn();
    model.addresses_read(Err(AddressProblem::Unavailable));
    view.render(&model);
    let _ = labelled(&view, text(UiText::TryAgain));
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "peers-snack-action",
        "control: taken as it was made"
    );
    focus_on(&mut view, &mut model, "add-address");
    let id = view.window().get_peers_snack_id();
    view.window().invoke_peers_snack_closed(id);
    let _ = intents(&mut view, &mut model);
    settle_view(&mut view, &mut model);
    assert!(!view.window().get_peers_snack_shown(), "control: gone");
    assert_eq!(model.peers_turn(), Some(Intent::ReadAddresses));
    model.addresses_read(Ok(AddressList {
        addresses: vec![added(&a)],
    }));
    view.render(&model);
    let undo = labelled(&view, text(UiText::Undo));
    assert_eq!(
        undo.len(),
        1,
        "control: made again, an action under its key"
    );
    assert_eq!(view.window().get_focus_id().as_str(), "add-address");
    settle_view(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id().as_str(), "add-address");
}

/// A Remove left unknown moves focus to its snackbar's Try again only
/// from the removal's place (design sections 5.2 and 8): from the row's
/// menu button, to Try again; focus the person moved elsewhere while the
/// answer and its read back were awaited stays.
#[test]
fn a_removal_left_unknown_moves_focus_to_try_again_only_from_its_place() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    for moved in [false, true] {
        let mut view = view();
        let mut model = UiModel::new();
        let (me, a, b) = (peer(), peer(), peer());
        open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
        let menu = format!("row-menu:{}", row_handle(&view, &at(&b)));
        focus_on(&mut view, &mut model, &menu);
        let _ = model.peers_input(PeersInput::Remove(at(&b)));
        view.render(&model);
        if moved {
            focus_on(&mut view, &mut model, "add-address");
        }
        model.address_removed(
            &at(&b),
            Err(AddressChangeFailure::Unconfirmed(
                AddressProblem::Unavailable,
            )),
        );
        let _ = model.peers_turn();
        model.addresses_read(Err(AddressProblem::Unavailable));
        settle_view(&mut view, &mut model);
        assert!(view.window().get_peers_snack_shown(), "moved {moved}");
        let wanted = if moved {
            "add-address"
        } else {
            "peers-snack-action"
        };
        assert_eq!(
            view.window().get_focus_id().as_str(),
            wanted,
            "moved {moved}"
        );
    }
}

/// A removal left unknown, sent again by its Try again and answered as
/// writing nothing, is said unknown again (design sections 5.2, 5.7 and
/// 8): focus still on that Try again, its place, stays there; focus the
/// person moved to Add an address while the answer was awaited stays
/// where they put it, the snackbar said anew.
#[test]
fn a_removal_unknown_again_leaves_focus_moved_off_its_try_again() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    for moved in [false, true] {
        let mut view = view();
        let mut model = UiModel::new();
        let (me, a, b) = (peer(), peer(), peer());
        open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
        let menu = format!("row-menu:{}", row_handle(&view, &at(&b)));
        focus_on(&mut view, &mut model, &menu);
        let _ = model.peers_input(PeersInput::Remove(at(&b)));
        model.address_removed(
            &at(&b),
            Err(AddressChangeFailure::Unconfirmed(
                AddressProblem::Unavailable,
            )),
        );
        let _ = model.peers_turn();
        model.addresses_read(Err(AddressProblem::Unavailable));
        settle_view(&mut view, &mut model);
        assert_eq!(
            view.window().get_focus_id().as_str(),
            "peers-snack-action",
            "control: on Try again"
        );
        press(&view, text(UiText::TryAgain));
        assert_eq!(
            intents(&mut view, &mut model),
            vec![Intent::RemoveAddress(at(&b))]
        );
        settle_view(&mut view, &mut model);
        if moved {
            focus_on(&mut view, &mut model, "add-address");
        }
        model.address_removed(
            &at(&b),
            Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
        );
        settle_view(&mut view, &mut model);
        assert!(view.window().get_peers_snack_shown(), "moved {moved}");
        let wanted = if moved {
            "add-address"
        } else {
            "peers-snack-action"
        };
        assert_eq!(
            view.window().get_focus_id().as_str(),
            wanted,
            "moved {moved}"
        );
    }
}

/// A removal sent again by Try again, focus moved off it while the
/// answer was awaited, `focus-id` left naming the action (no control
/// having rewritten it): the action's own focus says it was not there,
/// so the answer moves nothing (design section 5.2: focus anywhere else
/// stays).
#[test]
fn a_stale_focus_id_alone_moves_no_focus_from_the_snackbars_action() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    let _ = model.peers_input(PeersInput::Remove(at(&b)));
    model.address_removed(
        &at(&b),
        Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
    );
    view.render(&model);
    focus_on(&mut view, &mut model, "peers-snack-action");
    press(&view, text(UiText::TryAgain));
    let _ = intents(&mut view, &mut model);
    focus_on(&mut view, &mut model, "add-address");
    // The stale record: what a control with no focus handler would leave.
    view.window().set_focus_id("peers-snack-action".into());
    model.address_removed(
        &at(&b),
        Ok(AddressAnswer {
            outcome: AddressOutcome::Removed,
            list: Ok(AddressList {
                addresses: vec![added(&a)],
            }),
        }),
    );
    settle_view(&mut view, &mut model);
    assert_ne!(
        view.window().get_focus_id().as_str(),
        format!("row:{}", row_handle(&view, &at(&a))),
        "focus not moved to the row after"
    );
}

fn announcements(view: &View) -> [String; 2] {
    [
        view.window().get_announcement_a().to_string(),
        view.window().get_announcement_b().to_string(),
    ]
}

fn address_field(view: &View) -> ElementHandle {
    ElementHandle::find_by_element_id(view.window(), "AppWindow::address-input")
        .next()
        .expect("the address field")
}

fn wait_mark(view: &View) -> bool {
    ElementHandle::find_by_element_id(view.window(), "AppWindow::add-wait-mark")
        .next()
        .is_some()
}

/// The page opened while another change awaits its answer (design 5.2,
/// `AddWaitingOther`): the line stands under Add, said once and not as a
/// live region, the field read-only and focused as on any open, Add and
/// the scan controls unavailable and pressing nothing; the wait ending
/// takes the line away, says nothing and moves no focus, and Add takes a
/// press again.
#[test]
fn a_page_opened_during_another_change_says_its_wait_once() {
    let mut view = view();
    let mut model = UiModel::new();
    let (a, b) = removal_awaited(&mut view, &mut model);
    view.offer_scans(true, true, true);
    let before = announcements(&view);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    settle_view(&mut view, &mut model);
    let other = text(UiText::AddWaitingOther);
    assert!(view.window().get_add_waiting_other());
    assert!(!view.window().get_add_waiting(), "not its own add");
    assert_eq!(labelled(&view, other).len(), 1, "the line, one node");
    let said = announcements(&view);
    assert_ne!(said, before, "said as the page opened");
    assert_eq!(
        said.iter().filter(|s| s.starts_with(other)).count(),
        1,
        "{said:?}"
    );
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "address-field",
        "the field takes focus as on any open"
    );
    settle_view(&mut view, &mut model);
    assert_eq!(announcements(&view), said, "said once");
    assert_eq!(
        address_field(&view).accessible_read_only(),
        Some(true),
        "the field is read-only during the wait"
    );

    // Held: unavailable, labelled as ever, pressing nothing.
    for label in [
        text(UiText::AddAction),
        text(UiText::ScanCode),
        text(UiText::OpenCodeImage),
        text(UiText::PasteCodeImage),
    ] {
        let held = labelled(&view, label);
        assert_eq!(held.len(), 1, "{label} keeps its own label");
        assert_eq!(held[0].accessible_enabled(), Some(false), "{label}");
        held[0].invoke_accessible_default_action();
        settle_view(&mut view, &mut model);
        assert!(intents(&mut view, &mut model).is_empty(), "{label}");
    }
    assert!(!wait_mark(&view), "no mark: it is not Add's own wait");

    // The wait ends: the line goes, nothing said, focus unmoved.
    removed_done(&mut model, &b, vec![added(&a)]);
    settle_view(&mut view, &mut model);
    assert!(!view.window().get_add_waiting_other());
    assert!(labelled(&view, other).is_empty(), "the line went");
    assert_eq!(
        address_field(&view).accessible_read_only(),
        Some(false),
        "the field is free again"
    );
    // The removal's own answer is said as ever; the wait's end adds none.
    assert!(
        !announcements(&view).iter().any(|s| s.contains(other)),
        "its end says nothing of the wait: {:?}",
        announcements(&view)
    );
    assert_eq!(view.window().get_focus_id().as_str(), "address-field");
    let add = labelled(&view, text(UiText::AddAction));
    assert_eq!(add[0].accessible_enabled(), Some(true), "Add free again");
}

/// Held is not dimmed (add-a-peer section 6: only a snackbar's held
/// action may dim): Add, Scan a code, Open an image and Paste an image
/// are drawn at full opacity through another change's wait, themselves
/// and everything drawn in them, though unavailable. Mutation:
/// `ActionButton`'s drawn opacity read from `acts` instead of
/// `enabled-action` -- each held control is drawn at 38 %.
#[test]
fn the_held_controls_are_drawn_at_full_contrast_during_another_changes_wait() {
    let mut view = view();
    let mut model = UiModel::new();
    let _ = removal_awaited(&mut view, &mut model);
    view.offer_scans(true, true, true);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    settle_view(&mut view, &mut model);
    assert!(view.window().get_add_waiting_other());
    for label in [
        text(UiText::AddAction),
        text(UiText::ScanCode),
        text(UiText::OpenCodeImage),
        text(UiText::PasteCodeImage),
    ] {
        let held = labelled(&view, label);
        assert_eq!(held.len(), 1, "{label}");
        assert_eq!(held[0].accessible_enabled(), Some(false), "{label} held");
        // What it draws: the parts not hidden outright (a hidden one
        // reads 0), as `tests/look.rs` takes them.
        let drawn: Vec<_> = held[0]
            .query_descendants()
            .find_all()
            .into_iter()
            .filter(|part| part.computed_opacity() > 0.0)
            .collect();
        assert!(!drawn.is_empty(), "{label} draws something");
        for part in &drawn {
            assert!(
                (part.computed_opacity() - 1.0).abs() < f32::EPSILON,
                "{label}: {:?} drawn at {}",
                part.type_name(),
                part.computed_opacity()
            );
        }
    }
}

/// The wait begun with the page open: said once as it begins, focus
/// where it was.
#[test]
fn another_change_begun_under_the_open_page_is_said_once() {
    let mut view = view();
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    // A removal done, its snackbar's Undo on screen: the snackbar stays
    // with the page open (§5.2), and its Undo is how a wait starts under
    // the page -- the rows a Remove is pressed on are covered by it.
    let _ = model.peers_input(PeersInput::Remove(at(&a)));
    removed_done(&mut model, &a, vec![added(&b)]);
    settle_view(&mut view, &mut model);
    let _ = model.peers_input(PeersInput::OpenAdd);
    settle_view(&mut view, &mut model);
    assert!(!view.window().get_add_waiting_other(), "nothing awaited");
    let before = announcements(&view);
    let focus = view.window().get_focus_id().to_string();
    let sent = model.peers_input(PeersInput::Undo);
    assert_eq!(
        sent,
        vec![Intent::AddAddresses(vec![at(&a)])],
        "Undo sent under the page"
    );
    settle_view(&mut view, &mut model);
    let other = text(UiText::AddWaitingOther);
    assert!(view.window().get_add_waiting_other());
    let said = announcements(&view);
    assert_ne!(said, before);
    assert_eq!(said.iter().filter(|s| s.starts_with(other)).count(), 1);
    assert_eq!(view.window().get_focus_id().as_str(), focus, "unmoved");
    settle_view(&mut view, &mut model);
    assert_eq!(announcements(&view), said, "said once");
    model.addresses_added(
        &[at(&a)],
        Ok(AddressAnswer {
            outcome: AddressOutcome::Added {
                peer: Some(a.clone()),
            },
            list: Ok(AddressList {
                addresses: vec![added(&a), added(&b)],
            }),
        }),
    );
    settle_view(&mut view, &mut model);
    assert!(!view.window().get_add_waiting_other(), "the Undo answered");
    // The Undo answered under the page says nothing of its own, so the
    // slots are exactly as the wait's start left them: its end said
    // nothing, the wait not said again.
    assert_eq!(announcements(&view), said, "its end says nothing");
    assert_eq!(view.window().get_focus_id().as_str(), focus, "unmoved");
}

/// A code holding addresses that the camera reads during another
/// change's wait is not taken, and "the viewfinder goes on as it was,
/// nothing said" (§5.2): the note a non-address code left stays on show
/// and is not said a second time, the viewfinder open. Mutation: the
/// address code clearing the viewfinder's flag in `camera_read` -- the next
/// render blanks the note and the next non-address code says it again.
#[test]
fn an_address_code_read_during_another_changes_wait_leaves_the_viewfinder_as_it_was() {
    let mut view = view();
    view.camera_hook(|_| {});
    let mut model = UiModel::new();
    let (me, a, b) = (peer(), peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[added(&a), added(&b)]);
    let _ = model.peers_input(PeersInput::Remove(at(&a)));
    removed_done(&mut model, &a, vec![added(&b)]);
    settle_view(&mut view, &mut model);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    view.offer_scans(true, false, false);
    view.render(&model);
    press(&view, text(UiText::ScanCode));
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_viewfinder_open());
    let note = text(UiText::ScanNotAddress);

    view.camera_read("https://example.org");
    view.render(&model);
    assert_eq!(view.window().get_viewfinder_note().as_str(), note);

    let sent = model.peers_input(PeersInput::Undo);
    assert_eq!(sent, vec![Intent::AddAddresses(vec![at(&a)])]);
    settle_view(&mut view, &mut model);
    assert!(view.window().get_add_waiting_other());
    assert!(view.window().get_viewfinder_open());

    view.camera_read(&at(&peer()));
    assert_eq!(intents(&mut view, &mut model), Vec::<Intent>::new());
    assert!(view.window().get_viewfinder_open(), "stays open");
    assert_eq!(
        view.window().get_viewfinder_note().as_str(),
        note,
        "the note stays on show, not blanked to be said again"
    );
    view.camera_read("https://example.org");
    view.render(&model);
    assert_eq!(view.window().get_viewfinder_note().as_str(), note);
    assert!(view.window().get_viewfinder_open());
}

/// The page's own add is Add's own wait, `AddWaiting` and its mark, from
/// the press through the read back of a lost answer to the outcome: said
/// once in all, focus on Add, and never the other-change line.
#[test]
fn the_pages_own_add_through_its_read_back_is_one_wait() {
    use interweave_human_client_api::{AddressChangeFailure, AddressProblem};
    let mut view = view();
    let mut model = UiModel::new();
    let (me, them) = (peer(), peer());
    open_peers(&mut view, &mut model, &me, &[], &[]);
    let _ = model.peers_input(PeersInput::OpenAdd);
    let _ = model.peers_input(PeersInput::FieldChanged(at(&them)));
    settle_view(&mut view, &mut model);
    focus_on(&mut view, &mut model, "add-action");
    let _ = model.peers_input(PeersInput::Add);
    settle_view(&mut view, &mut model);
    let waiting = text(UiText::AddWaiting);
    let said = announcements(&view);
    assert_eq!(said.iter().filter(|s| s.starts_with(waiting)).count(), 1);
    assert!(!view.window().get_add_waiting_other());
    model.addresses_added(
        &[at(&them)],
        Err(AddressChangeFailure::Unconfirmed(
            AddressProblem::Unavailable,
        )),
    );
    settle_view(&mut view, &mut model);
    assert!(view.window().get_add_waiting(), "the read back is owed");
    assert!(wait_mark(&view));
    assert_eq!(
        labelled(&view, waiting).len(),
        1,
        "Add still reads {waiting}"
    );
    assert!(!view.window().get_add_waiting_other());
    assert_eq!(model.peers_turn(), Some(Intent::ReadAddresses));
    settle_view(&mut view, &mut model);
    assert!(view.window().get_add_waiting(), "the read going");
    assert!(wait_mark(&view));
    assert_eq!(announcements(&view), said, "nothing said as it starts");
    assert_eq!(view.window().get_focus_id().as_str(), "add-action");
    assert!(
        labelled(&view, text(UiText::AddWaitingOther)).is_empty(),
        "never the other-change line"
    );
}

/// The add page's step one `width` wide, tall enough to hold it whole,
/// `scans` offered, at `px` text or, with `None`, a phone's at 100 %.
fn add_page(width: f32, px: Option<f32>, rtl: bool, scans: (bool, bool, bool)) -> View {
    let mut view = view();
    let mut model = UiModel::new();
    match px {
        Some(px) => common::default_font(view.window().window(), Some(px)),
        None => common::phone_text(view.window().window()),
    }
    view.window().set_rtl(rtl);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, 1600.0));
    view.offer_scans(scans.0, scans.1, scans.2);
    open_peers(&mut view, &mut model, &peer(), &[], &[]);
    press(&view, text(UiText::AddAddress));
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_add_step_one(), "the add page");
    slint::platform::update_timers_and_animations();
    view
}

/// The offered scan controls' labels and focus keys, in reading order.
fn offered_scans(scans: (bool, bool, bool)) -> Vec<(&'static str, &'static str)> {
    [
        (scans.0, text(UiText::ScanCode), "scan-code"),
        (scans.1, text(UiText::OpenCodeImage), "open-image"),
        (scans.2, text(UiText::PasteCodeImage), "paste-image"),
    ]
    .into_iter()
    .filter(|(on, _, _)| *on)
    .map(|(_, label, key)| (label, key))
    .collect()
}

fn the_one(view: &View, label: &str) -> common::Edges {
    let found = labelled(view, label);
    assert_eq!(found.len(), 1, "one {label:?}");
    common::Edges::of(&found[0])
}

/// The Peers column's content edges: the scroll's, less the column's
/// 5 px padding each side.
fn column_edges(view: &View) -> (f32, f32) {
    let flick = ElementHandle::find_by_element_id(view.window(), "AppWindow::peers-flick")
        .next()
        .expect("the Peers scroll");
    let b = common::Edges::of(&flick);
    (b.left + 5.0, b.right - 5.0)
}

fn starts_at(b: &common::Edges, rtl: bool, (left, right): (f32, f32)) -> bool {
    if rtl {
        (b.right - right).abs() < 0.5
    } else {
        (b.left - left).abs() < 0.5
    }
}

/// Each of `labels` at the start edge, one per row in reading order.
fn assert_stacked_at_start(view: &View, labels: &[&str], rtl: bool, what: &str) {
    let column = column_edges(view);
    let boxes: Vec<common::Edges> = labels.iter().map(|l| the_one(view, l)).collect();
    for (label, b) in labels.iter().zip(&boxes) {
        assert!(
            starts_at(b, rtl, column),
            "{what}: {label:?} at the start edge of {column:?}: {} .. {}",
            b.left,
            b.right
        );
    }
    for (i, pair) in boxes.windows(2).enumerate() {
        assert!(
            pair[1].top >= pair[0].bottom,
            "{what}: {:?} on a row under {:?}",
            labels[i + 1],
            labels[i]
        );
    }
}

/// Each of `labels` drawn whole: every Text its button draws lies inside
/// the button's box, so no line of it is cut at the button's edge.
fn assert_labels_whole(view: &View, labels: &[&str], what: &str) {
    for label in labels {
        let found = labelled(view, label);
        assert_eq!(found.len(), 1, "{what}: one {label:?}");
        let button = common::Edges::of(&found[0]);
        let texts: Vec<ElementHandle> = found[0]
            .query_descendants()
            .find_all()
            .into_iter()
            .filter(|e| e.type_name().as_deref() == Some("Text") && e.size().width > 0.0)
            .collect();
        assert!(!texts.is_empty(), "{what}: {label:?} draws its label");
        for t in &texts {
            let b = common::Edges::of(t);
            assert!(
                b.left >= button.left - 0.5
                    && b.right <= button.right + 0.5
                    && b.top >= button.top - 0.5
                    && b.bottom <= button.bottom + 0.5,
                "{what}: {label:?}'s text {} .. {} x {} .. {} inside its button {} .. {} x {} .. {}",
                b.left,
                b.right,
                b.top,
                b.bottom,
                button.left,
                button.right,
                button.top,
                button.bottom
            );
        }
    }
}

/// Each of `labels` on one row from the start edge, each past the one
/// before it in the reading direction, the row as wide as `sum`.
fn assert_one_row(view: &View, labels: &[&str], rtl: bool, sum: f32, what: &str) {
    let column = column_edges(view);
    let boxes: Vec<common::Edges> = labels.iter().map(|l| the_one(view, l)).collect();
    assert!(
        starts_at(&boxes[0], rtl, column),
        "{what}: the first at the start edge"
    );
    for (i, pair) in boxes.windows(2).enumerate() {
        assert!((pair[1].top - pair[0].top).abs() < 0.5, "{what}: one row");
        let after = if rtl {
            pair[1].right <= pair[0].left
        } else {
            pair[1].left >= pair[0].right
        };
        assert!(after, "{what}: {:?} after {:?}", labels[i + 1], labels[i]);
    }
    let (first, last) = (&boxes[0], &boxes[boxes.len() - 1]);
    let extent = if rtl {
        first.right - last.left
    } else {
        last.right - first.left
    };
    assert!(
        (extent - sum).abs() < 0.5,
        "{what}: the row is the measured {sum} px: {extent}"
    );
}

/// At 200 % text on a 412 px phone the scan controls' one row is wider
/// than the column, all three offered and the desktop's Open and Paste
/// alike: they stand one per row at the start edge, in reading and Tab
/// order, the same stops in both directions, and every element of the
/// page -- Add at the start edge too -- stays inside the window
/// (acceptance: every screen at 200 % text). Mutation (as run, in
/// `DejaVu Sans` and `Noto Sans`): the measured decision answering one
/// row always fails here, the scan grid running to 711 px and 632 px of
/// the 412, and fails the three tests after this one too.
#[test]
fn the_scan_controls_stack_at_the_start_edge_at_twice_the_text() {
    const PHONE: f32 = 412.0;
    for scans in [(true, true, true), (false, true, true)] {
        let offered = offered_scans(scans);
        let labels: Vec<&str> = offered.iter().map(|(l, _)| *l).collect();
        let keys: Vec<&str> = offered.iter().map(|(_, k)| *k).collect();
        let mut walks = Vec::new();
        for rtl in [false, true] {
            let what = format!("{scans:?} rtl={rtl}");
            let view = add_page(PHONE, Some(28.0), rtl, scans);
            let window = view.window();
            let column = column_edges(&view);
            assert!(
                window.get_scan_row_least() > column.1 - column.0,
                "{what}: the premise, a row wider than the column: {} against {column:?}",
                window.get_scan_row_least()
            );
            common::assert_inside(window, PHONE, &what);
            assert_stacked_at_start(&view, &labels, rtl, &what);
            assert_labels_whole(&view, &labels, &what);
            let add = the_one(&view, text(UiText::AddAction));
            assert!(
                starts_at(&add, rtl, column),
                "{what}: Add at the start edge"
            );
            assert_eq!(
                common::reading_order(window, &labels),
                labels,
                "{what}: reading order"
            );
            walks.push(common::tab_walk(
                window.window(),
                || view.window().get_focus_id().to_string(),
                slint::platform::update_timers_and_animations,
                10,
            ));
        }
        common::assert_tab_order_unmirrored(&walks[0], &walks[1], &keys);
    }
}

/// A scan control's label wider than the column wraps inside its button,
/// which stays at the start edge and inside the window, growing taller
/// to hold its lines. Mutation (as run, both fonts): Open an image's
/// `fits: false` fails here, the grid running past the window.
#[test]
fn a_scan_label_wider_than_the_column_wraps_inside_its_button() {
    const PHONE: f32 = 412.0;
    const LONG: &str =
        "Open an image of a code from this device's files or a folder shared with it";
    for rtl in [false, true] {
        let what = format!("rtl={rtl}");
        let view = add_page(PHONE, Some(28.0), rtl, (true, true, true));
        view.window().set_open_image_label(LONG.into());
        slint::platform::update_timers_and_animations();
        common::assert_inside(view.window(), PHONE, &what);
        let labels = [text(UiText::ScanCode), LONG, text(UiText::PasteCodeImage)];
        assert_stacked_at_start(&view, &labels, rtl, &what);
        assert_labels_whole(&view, &labels, &what);
        let open = the_one(&view, LONG);
        let scan = the_one(&view, text(UiText::ScanCode));
        assert!(
            open.bottom - open.top > 1.5 * (scan.bottom - scan.top),
            "{what}: wrapped, taller than a one-line button"
        );
    }
}

/// The form follows the measured sum, whatever the font draws: with all
/// three offered at a phone's text, a column 1 px wider than the one
/// row's sum holds the row, mirrored right to left, and 1 px narrower
/// stacks it. At 412 px the sum is under the column in `Noto Sans` and
/// over it in `DejaVu Sans`, CI's, so a phone's width alone tests one
/// form per font.
#[test]
fn the_scan_controls_take_one_row_exactly_when_their_sum_fits() {
    let scans = (true, true, true);
    let labels: Vec<&str> = offered_scans(scans).iter().map(|(l, _)| *l).collect();
    // The pane's 12 px padding and the column's 5 px, each side.
    let side = 2.0 * 12.0 + 2.0 * 5.0;
    for rtl in [false, true] {
        let sum = add_page(412.0, None, rtl, scans)
            .window()
            .get_scan_row_least();
        let wider = add_page(sum + side + 1.0, None, rtl, scans);
        let column = column_edges(&wider);
        assert!(
            (column.1 - column.0 - (sum + 1.0)).abs() < 0.5,
            "the premise: a column 1 px wider than {sum}: {column:?}"
        );
        assert_one_row(
            &wider,
            &labels,
            rtl,
            sum,
            &format!("{sum} + 1 px rtl={rtl}"),
        );
        let narrower = add_page(sum + side - 1.0, None, rtl, scans);
        assert_stacked_at_start(&narrower, &labels, rtl, &format!("{sum} - 1 px rtl={rtl}"));
    }
}

/// A scan label shorter than 32 px still counts its control's 48 px
/// target in the row's sum, as `ActionButton`'s least width does: a
/// short translation must not make the sum narrower than the row drawn.
/// Mutation: `max(48px, ...)` dropped from `scan-code-least` or
/// `open-image-least` fails here, the sum being the labels' width.
#[test]
fn a_short_scan_label_counts_its_controls_target() {
    let view = add_page(412.0, None, false, (true, true, false));
    view.window().set_scan_code_label("QR".into());
    view.window().set_open_image_label("QR".into());
    slint::platform::update_timers_and_animations();
    let sum = view.window().get_scan_row_least();
    assert!(
        (sum - (48.0 + 8.0 + 48.0)).abs() < 0.01,
        "two short labels count two 48 px targets and the gap: {sum}"
    );
}

/// Tab until the control `key` holds focus.
fn tab_to(view: &View, key: &str) {
    use slint::platform::{Key, WindowEvent};
    let tab: slint::SharedString = Key::Tab.into();
    for _ in 0..24 {
        if view.window().get_focus_id() == key {
            return;
        }
        let window = view.window().window();
        window.dispatch_event(WindowEvent::KeyPressed { text: tab.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text: tab.clone() });
        slint::platform::update_timers_and_animations();
    }
    panic!("Tab never reached {key}");
}

/// Focus on `label`'s control, its ring drawn round it.
fn assert_ring_round(view: &View, key: &str, label: &str, what: &str) {
    assert_eq!(view.window().get_focus_id(), key, "{what}: focus on it");
    let ring = common::shown_ring(view.window()).unwrap_or_else(|| panic!("{what}: a ring"));
    let (ring, at) = (common::Edges::of(&ring), the_one(view, label));
    let reach = common::REACH;
    assert!(
        (ring.left - (at.left - reach)).abs() < 0.5
            && (ring.right - (at.right + reach)).abs() < 0.5
            && (ring.top - (at.top - reach)).abs() < 0.5
            && (ring.bottom - (at.bottom + reach)).abs() < 0.5,
        "{what}: the ring round {label:?}"
    );
}

/// A change between one row and stacked, by the window's width and by
/// the text size, leaves focus on the scan control that held it with its
/// ring round it, nothing said again: the controls are moved, never made
/// again, and which one has focus decides nothing of the form. Mutation
/// (as run, both fonts): Paste an image split into two `if`s, one per
/// form, fails at the first narrowing, "a ring".
#[test]
fn focus_stays_on_a_scan_control_as_its_row_stacks_and_back() {
    let scans = (true, true, true);
    let labels: Vec<&str> = offered_scans(scans).iter().map(|(l, _)| *l).collect();
    let side = 2.0 * 12.0 + 2.0 * 5.0;
    for rtl in [false, true] {
        for (label, key) in [
            (text(UiText::OpenCodeImage), "open-image"),
            (text(UiText::PasteCodeImage), "paste-image"),
        ] {
            let sum = add_page(412.0, None, rtl, scans)
                .window()
                .get_scan_row_least();
            let one_row = sum + side + 1.0;
            let view = add_page(one_row, None, rtl, scans);
            tab_to(&view, key);
            let what = format!("{key} rtl={rtl}");
            assert_one_row(&view, &labels, rtl, sum, &format!("{what}, one row"));
            assert_ring_round(&view, key, label, &format!("{what}, one row"));
            let said = announcements(&view);
            let form = |view: &View, stacked: bool, what: &str| {
                if stacked {
                    assert_stacked_at_start(view, &labels, rtl, what);
                } else {
                    assert_one_row(view, &labels, rtl, sum, what);
                }
                assert_ring_round(view, key, label, what);
                assert_eq!(announcements(view), said, "{what}: nothing said again");
            };
            for (width, stacked) in [(one_row - 2.0, true), (one_row, false)] {
                view.window()
                    .window()
                    .set_size(slint::LogicalSize::new(width, 1600.0));
                slint::platform::update_timers_and_animations();
                form(&view, stacked, &format!("{what}, {width} px wide"));
            }
            for (px, stacked) in [(28.0, true), (common::PHONE_DEFAULT_FONT_PX, false)] {
                common::default_font(view.window().window(), Some(px));
                slint::platform::update_timers_and_animations();
                form(&view, stacked, &format!("{what}, {px} px text"));
            }
        }
    }
}

// What the next tests check on EVERY focus stop of the add page, in the
// order Tab reaches them (add-a-peer §8 items 1 and 11): the back arrow,
// the title, the address field, Scan a code, Open an image, Paste an
// image, the line under the scan controls, Open settings, Add and the
// line under Add.
//
// Not reachable on the desktop, and why: Scan a code (the camera), the
// camera's lines under the scan controls and Open settings are offered
// only where `offer_scans` offers the camera, which the desktop never
// does ("an image file, never a webcam", apps/human-desktop
// `window.rs` `SCANS`); Android alone shows them, and there Scan a code
// stands alone, so the scan controls never change form (§5.3). The tests
// offer all three controls -- the one window both platforms share -- so
// these stops are held in the one window in which their position moves
// with the form, and the line and Open settings are given to the window
// as the camera's refusal gives them (`a_camera_refused_for_good_offers_open_settings`
// drives the model to the same properties).

const FIRST_NOTE: &str = "That picture holds no address code.";
const LAST_NOTE: &str = "Add is not permitted while the list cannot be read.";

/// Every stop of the add page, with the box its ring stands 5 px outside.
fn add_page_stops(view: &View) -> Vec<(&'static str, common::Edges)> {
    let window = view.window();
    let field = ElementHandle::find_by_element_id(window, "AppWindow::address-box")
        .next()
        .expect("the address field's box");
    vec![
        (
            "close-peers",
            the_one(view, window.get_add_close_label().as_str()),
        ),
        (
            "peers-title",
            the_one(view, window.get_add_title().as_str()),
        ),
        ("address-field", common::Edges::of(&field)),
        ("scan-code", the_one(view, text(UiText::ScanCode))),
        ("open-image", the_one(view, text(UiText::OpenCodeImage))),
        ("paste-image", the_one(view, text(UiText::PasteCodeImage))),
        (
            "add-page-note",
            the_one(view, window.get_scan_note().as_str()),
        ),
        (
            "open-settings",
            the_one(view, text(UiText::OpenAppSettings)),
        ),
        ("add-action", the_one(view, text(UiText::AddAction))),
        ("add-note", the_one(view, LAST_NOTE)),
    ]
}

/// The add page with every stop drawn, one row wide (the width, with the
/// measured sum), `rtl` either way, `height` tall.
fn add_page_with_every_stop(rtl: bool, height: f32) -> (View, f32) {
    let sum = add_page(412.0, None, rtl, (true, true, true))
        .window()
        .get_scan_row_least();
    let one_row = sum + 2.0 * 12.0 + 2.0 * 5.0 + 1.0;
    let view = add_page(one_row, None, rtl, (true, true, true));
    let window = view.window();
    window.set_scan_note(FIRST_NOTE.into());
    window.set_open_settings_shown(true);
    window.set_open_settings_label(text(UiText::OpenAppSettings).into());
    window.set_add_note(LAST_NOTE.into());
    window
        .window()
        .set_size(slint::LogicalSize::new(one_row, height));
    slint::platform::update_timers_and_animations();
    (view, one_row)
}

/// A refused scan's refusal as the line under the scan controls: the
/// whole sentence, drawn as a group of the lead, the line refused and the
/// reason (`RefusedLines`), one stop (add-a-peer section 5.5).
const REFUSED_LEAD: &str = "Nothing was added:";
const REFUSED_LINE: &str = "not-an-address";
const REFUSED_REASON: &str = "that is not an address.";

/// `add_page_with_every_stop`, with the line under the scan controls a
/// refused scan's group when `refused`.
fn add_page_with_the_line(rtl: bool, refused: bool, height: f32) -> (View, f32) {
    let (view, one_row) = add_page_with_every_stop(rtl, height);
    if refused {
        let window = view.window();
        window.set_scan_note(format!("{REFUSED_LEAD} {REFUSED_LINE} {REFUSED_REASON}").into());
        window.set_refused_head(REFUSED_LEAD.into());
        window.set_refused_line(REFUSED_LINE.into());
        window.set_refused_tail(REFUSED_REASON.into());
        slint::platform::update_timers_and_animations();
    }
    (view, one_row)
}

fn box_of(view: &View, key: &str) -> common::Edges {
    add_page_stops(view)
        .into_iter()
        .find(|(k, _)| *k == key)
        .expect("a stop")
        .1
}

/// The shown ring stands round `at`: no side nearer than it, none more
/// than the ring's reach and a pixel past it.
fn assert_ring_at(view: &View, at: &common::Edges, what: &str) {
    let ring = common::shown_ring(view.window()).unwrap_or_else(|| panic!("{what}: a ring"));
    let ring = common::Edges::of(&ring);
    let (lo, hi) = (common::REACH - 1.0, common::REACH + 1.0);
    let gaps = [
        at.left - ring.left,
        ring.right - at.right,
        at.top - ring.top,
        ring.bottom - at.bottom,
    ];
    assert!(
        gaps.iter().all(|g| (lo..=hi).contains(g)),
        "{what}: the ring round the control: {gaps:?} against the reach"
    );
}

/// The ring of the stop `key`: round its box, or none for the title,
/// which takes focus and draws no ring (`FocusHeading`).
fn assert_stop_ring(view: &View, key: &str, what: &str) {
    if key == "peers-title" {
        assert!(
            common::shown_ring(view.window()).is_none(),
            "{what}: the title draws none"
        );
    } else {
        assert_ring_at(view, &box_of(view, key), what);
    }
}

/// Each change of form the other tests make, in turn, ending one row:
/// the width `one_row - 2` px (stacked) and `one_row`, then 28 px text
/// (stacked) and a phone's 14 px. `then` sees the view after each.
fn through_the_forms(view: &View, one_row: f32, height: f32, then: impl Fn(&View, &str)) {
    for width in [one_row - 2.0, one_row] {
        view.window()
            .window()
            .set_size(slint::LogicalSize::new(width, height));
        slint::platform::update_timers_and_animations();
        then(view, &format!("{width} px wide"));
    }
    for px in [28.0, common::PHONE_DEFAULT_FONT_PX] {
        common::default_font(view.window().window(), Some(px));
        slint::platform::update_timers_and_animations();
        then(view, &format!("{px} px text"));
    }
}

/// Focus on each stop of the add page stays on it across a change of
/// form, one row to stacked and back, by the window's width and by the
/// text size, left to right and right to left, with its ring round it
/// and nothing said again (`focus_stays_on_a_scan_control_as_its_row_stacks_and_back`
/// is the exact-box test of Open and Paste). Mutations (as run, at the
/// first narrowing, each restored): the scan grid's `changed stacked`
/// setting `FocusMode.keyboard` true fails at `peers-title` ("draws
/// none") and false at `close-peers` ("a ring"); Scan a code, the address
/// box or Add's row made a `for` over a model that changes with the form,
/// so it is made again, fails at `scan-code`, `address-field` and
/// `add-action` ("a ring"); the line under the scan controls a refused
/// scan's group (`refused`: the lead, the line refused and the reason as
/// one stop, section 5.5), made again on a change of form only when the
/// refused words are set, fails at `add-page-note rtl=false refused=true`
/// ("a ring") and leaves the plain note's cases green. Each case runs
/// with the line a plain note and a refused scan's group.
#[test]
fn focus_stays_on_every_stop_of_the_add_page_as_the_scan_controls_stack_and_back() {
    for (rtl, refused) in [(false, false), (true, false), (false, true), (true, true)] {
        let keys: Vec<&str> = {
            let (view, _) = add_page_with_the_line(rtl, refused, 1600.0);
            add_page_stops(&view).iter().map(|(k, _)| *k).collect()
        };
        for key in keys {
            let (view, one_row) = add_page_with_the_line(rtl, refused, 1600.0);
            tab_to(&view, key);
            let what = format!("{key} rtl={rtl} refused={refused}");
            assert_stop_ring(&view, key, &format!("{what}, one row"));
            let said = announcements(&view);
            through_the_forms(&view, one_row, 1600.0, |view, when| {
                let what = format!("{what}, {when}");
                assert_eq!(view.window().get_focus_id(), key, "{what}: focus stays");
                assert_stop_ring(view, key, &what);
                assert_eq!(announcements(view), said, "{what}: nothing said again");
            });
        }
    }
}

/// A touch's lift on `view`'s window at `at`.
fn touch_at(view: &View, at: (f32, f32)) {
    use i_slint_core::input::TouchPhase;
    use i_slint_core::platform::InternalEvent;
    use slint::platform::WindowEvent;
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        view.window()
            .window()
            .dispatch_event(WindowEvent::internal(InternalEvent::Touch {
                id: 0,
                position: i_slint_core::lengths::LogicalPoint::new(at.0, at.1),
                phase,
                event_time: None,
                history: i_slint_core::input::TouchHistory::default(),
            }));
        slint::platform::update_timers_and_animations();
    }
}

/// A focus whose ring is not drawn stays where it is, with no ring, across
/// the change of form both ways, by width and by text size, on every stop
/// of the add page. Only a text field takes focus from a press, so the
/// address field is given it by a touch after a Tab (keyboard mode ends as
/// the finger lifts); each other stop is reached by Tab and its ring ended
/// by a touch that reaches nothing. The last assertion is a Tab: the
/// focus id outlives a control made again, so only where Tab goes says
/// the control still holds focus. Mutations (as run, each restored): the
/// grid's `changed stacked` setting `FocusMode.keyboard` true fails at
/// `close-peers` ("no ring"); Scan a code, the address box or Add's row
/// made again on a change of form fails at `scan-code`, `address-field`
/// and `add-action` ("Tab goes on from it"; without that assertion the
/// first of them passed); the refused scan's group made again on a change
/// of form fails at `add-page-note rtl=false refused=true` ("Tab goes on
/// from it"). Each case runs with the line under the scan controls a
/// plain note and a refused scan's group.
#[test]
fn a_focus_with_no_ring_drawn_stays_so_on_every_stop_as_the_scan_controls_stack_and_back() {
    use slint::ComponentHandle as _;
    for (rtl, refused) in [(false, false), (true, false), (false, true), (true, true)] {
        let keys: Vec<&str> = {
            let (view, _) = add_page_with_the_line(rtl, refused, 1600.0);
            add_page_stops(&view).iter().map(|(k, _)| *k).collect()
        };
        for (i, key) in keys.iter().copied().enumerate() {
            let (view, one_row) = add_page_with_the_line(rtl, refused, 1600.0);
            view.window()
                .global::<interweave_human_ui_slint::FocusMode<'_>>()
                .set_touch_ends_keyboard(true);
            let what = format!("{key} rtl={rtl} refused={refused}");
            tab_to(
                &view,
                if key == "address-field" {
                    "scan-code"
                } else {
                    key
                },
            );
            // A heading's focus has no ring to end: nothing to touch.
            let heading = key == "peers-title";
            assert_eq!(
                common::shown_ring(view.window()).is_some(),
                !heading,
                "{what}: control"
            );
            if heading {
            } else if key == "address-field" {
                let at = box_of(&view, key);
                touch_at(
                    &view,
                    (
                        f32::midpoint(at.left, at.right),
                        f32::midpoint(at.top, at.bottom),
                    ),
                );
            } else {
                touch_at(&view, (1.0, 1590.0));
            }
            assert_eq!(view.window().get_focus_id(), key, "{what}: focus");
            assert!(
                common::shown_ring(view.window()).is_none(),
                "{what}: no ring"
            );
            let said = announcements(&view);
            through_the_forms(&view, one_row, 1600.0, |view, when| {
                let what = format!("{what}, {when}");
                assert_eq!(view.window().get_focus_id(), key, "{what}: focus stays");
                assert!(
                    common::shown_ring(view.window()).is_none(),
                    "{what}: no ring"
                );
                assert_eq!(announcements(view), said, "{what}: nothing said again");
            });
            // The focus id is the last control to say it had focus, so a
            // control made again would leave it standing: the next Tab
            // must go on from this stop, not from the window's start.
            if let Some(next) = keys.get(i + 1) {
                let tab: slint::SharedString = slint::platform::Key::Tab.into();
                let window = view.window().window();
                window
                    .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: tab.clone() });
                window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: tab });
                slint::platform::update_timers_and_animations();
                assert_eq!(
                    view.window().get_focus_id(),
                    *next,
                    "{what}: Tab goes on from it"
                );
            }
        }
    }
}

/// A window short enough that stacking the scan controls moves Add out of
/// the page's scroll view, measured (figures in px at a phone's 14 px
/// text, left to right, the one-row width 1 px over the measured sum,
/// every stop drawn, the host's Noto Sans): the scroll view
/// runs from 84 px to the window's bottom less 12. With Add focused by
/// Tab, a window 500 px tall holds Add at 414..462 (ring 409..467) in the
/// one row, inside the view to 488; stacked, the form's two added rows
/// move Add to 526..574 (ring 521..579) where no scroll was made, past
/// the view's 488. The window holds the premise between 479 px (the row's
/// ring still fits) and 590 px (stacked's would not).
///
/// After the change the focused control stands in the scroll view with
/// its ring whole (add-a-peer section 5.3, look spec section 7's focus
/// scroll). Before the scroll was built the toolkit alone held it: stacked,
/// Add was scrolled to 440..488 -- its box flush with the view's bottom --
/// and its ring 435..493 ran 5 px past the view, which `ring_cut`
/// reported. Built: each stop below the scan grid, holding focus, asks the
/// Peers scroll for `Reveal.room` when the grid's `stacked` changes
/// (`peers-flick.form-seq`); measured, stacked, Add stands at 435..483 and
/// its ring 430..488, the view's bottom, in both directions. Mutation (as run, restored): the grid's
/// `changed stacked` left out fails at the first stacking ("373 px wide",
/// Add 440..488 in the view 84..488) with the ring cut by 5 px.
#[test]
fn the_focused_control_is_scrolled_into_view_with_its_ring_whole_as_the_form_changes() {
    const SHORT: f32 = 500.0;
    for rtl in [false, true] {
        // The premise, from a tall window where nothing scrolls.
        let (tall, one_row) = add_page_with_every_stop(rtl, 1600.0);
        let add_row = the_one(&tall, text(UiText::AddAction));
        tall.window()
            .window()
            .set_size(slint::LogicalSize::new(one_row - 2.0, 1600.0));
        slint::platform::update_timers_and_animations();
        let add_stacked = the_one(&tall, text(UiText::AddAction));

        let (view, one_row) = add_page_with_every_stop(rtl, SHORT);
        tab_to(&view, "add-action");
        let scroll = |view: &View| {
            common::Edges::of(
                &ElementHandle::find_by_element_id(view.window(), "AppWindow::peers-flick")
                    .next()
                    .expect("the Peers scroll"),
            )
        };
        let shown = scroll(&view);
        let reach = common::REACH;
        assert!(
            add_row.bottom + reach <= shown.bottom,
            "the premise: the one row's Add and ring fit the {SHORT} px window"
        );
        assert!(
            add_stacked.bottom + reach > shown.bottom,
            "the premise: unscrolled, stacked Add's ring ends {} past the view's {}",
            add_stacked.bottom + reach,
            shown.bottom
        );
        let whole = |view: &View, what: &str| {
            let view_box = scroll(view);
            let add = the_one(view, text(UiText::AddAction));
            assert_eq!(view.window().get_focus_id(), "add-action", "{what}: focus");
            assert!(
                add.top >= view_box.top && add.bottom <= view_box.bottom,
                "{what}: Add {}..{} in the view {}..{}",
                add.top,
                add.bottom,
                view_box.top,
                view_box.bottom
            );
            assert_eq!(
                common::ring_cut(view.window()),
                Some(Vec::new()),
                "{what}: the ring whole, Add {}..{} in the view {}..{}",
                add.top,
                add.bottom,
                view_box.top,
                view_box.bottom
            );
        };
        whole(&view, "one row");
        through_the_forms(&view, one_row, SHORT, |view, when| {
            whole(view, &format!("rtl={rtl}, {when}"));
        });
    }
}
