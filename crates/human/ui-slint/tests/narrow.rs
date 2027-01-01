// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The window's surfaces in a narrow window (360 px, a phone's), filled
//! with the longest content a person meets -- a whole 52-character
//! `PeerId`, a long unbroken name, a long channel id, a long path, a
//! long refusal -- in both directions: nothing is laid out past the
//! window's edge. A `wrap: word-wrap` Text's implicit minimum width is its
//! LONGEST WORD, so one such word in a column widened the whole column
//! past the window (cards.rs, the contact page, holds the first case);
//! `common::outside_the_window` says why and what it excuses.
//!
//! Where the model reaches a surface in a few calls it is driven by the
//! model; an overlay whose model path is long elsewhere (the trust
//! page's pending sheet, the join page, the leave and migrated dialogs,
//! the viewfinder, the connect area, the transition) is filled through
//! the window's own properties, as `View::render` fills them, after the
//! last render: what is checked is the layout of what such a surface
//! draws, not how the model came to ask for it.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use i_slint_backend_testing::{ElementHandle, ElementQuery};
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{Destination, Origin, Received};
use interweave_human_core::RowId;
use interweave_human_ui_model::{
    ConversationKey, IdentityFlow, RecoveryReason, RuntimeHost, ScreenId, Start, StepFailed,
    UiModel,
};
use interweave_human_ui_slint::{
    IdentityInput, RefusalPage, RefusalView, View, apply_identity, identity_page,
};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, EndpointId, TransportIdentity};
use slint::{ComponentHandle as _, ModelRc, SharedString, VecModel};

const P: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
const Q: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";
const R: &str = "12D3KooWAkJJFJbqnb5JovQcRRUpVTqX2o8v2P3tg9wHSpnZmYjp";
/// A long surname, one word of 35 letters (made up).
const LONG_NAME: &str = "Annika Vastrikivimaanlahdenpohjoisrantalai";
/// A channel id of the grammar's alphabet with no break opportunity in it.
const LONG_CHANNEL: &str = "engineering_quality_assurance_release_coordination_working_group_q4";
/// A store path as a desktop's state directory names it, its last part
/// one long word.
const LONG_PATH: &str = "/home/someone/.local/state/interweave/profiles/desk/human/\
                         human_store_recovery_backup_2026_12_21_before_migration.sqlite";
/// A message whose one word is longer than any window: a link pasted
/// whole.
const LONG_WORD: &str = "https://example.org/interweave/releases/download/v0.23.0/\
                         interweave-human-desktop-x86_64-unknown-linux-gnu.tar.zst.minisig";
/// 2026-10-24 12:00 UTC.
const NOW: u64 = 1_792_843_200_000;
const NARROW: f32 = 360.0;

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

fn channel() -> ChannelId {
    ChannelId::parse(LONG_CHANNEL).expect("a channel id")
}

fn s(text: &str) -> SharedString {
    text.into()
}

fn strings(texts: &[&str]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        texts.iter().map(|t| s(t)).collect::<Vec<_>>(),
    ))
}

/// A sentence long enough to wrap over several lines, with `PeerId` in
/// it whole, as a refusal or a notice names one.
fn naming(p: &str) -> String {
    format!(
        "This device could not reach {p} at any address it holds, and it \
         will keep trying while the window is open."
    )
}

fn view(width: f32, rtl: bool) -> View {
    common::init_platform_once();
    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    view.set_clock(|| NOW, |_| 0);
    view.window().set_rtl(rtl);
    common::set_width(view.window(), width);
    view.window().show().expect("shown");
    view
}

/// Let one-shot timers and animations run.
fn settle() {
    for _ in 0..4 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(200));
        slint::platform::update_timers_and_animations();
    }
}

/// The root's loop, as far as these pages need it: each event applied.
fn take(view: &mut View, model: &mut UiModel) -> Vec<interweave_human_ui_model::Intent> {
    use interweave_human_ui_model::{Intent, ViewEvent};
    let mut out = Vec::new();
    for _ in 0..8 {
        let events = view.take_events(model);
        if events.is_empty() {
            break;
        }
        for event in events {
            match event {
                ViewEvent::Intent(Intent::MarkRead(row)) => model.read(row),
                ViewEvent::Intent(intent) => out.push(intent),
                ViewEvent::DraftChanged { key, draft } => model.draft_changed(key, draft),
                ViewEvent::Trust(input) => out.extend(model.trust_settings_mut().input(input)),
                ViewEvent::Peers(input) => out.extend(model.peers_input(input)),
                ViewEvent::Connect(input) => out.extend(model.connect_input(input)),
                ViewEvent::Channels(input) => drop(model.channels_input(input)),
                ViewEvent::SnackbarClosed(id) => model.snackbar_closed(id),
                _ => {}
            }
        }
        view.render(model);
    }
    out
}

/// Whether something drawn says `part`: the control that a check of a
/// surface is not vacuous.
fn says(root: &impl i_slint_backend_testing::ElementRoot, part: &str) -> bool {
    ElementQuery::from_root(root)
        .find_all()
        .into_iter()
        .any(|e| {
            e.accessible_label().is_some_and(|l| l.contains(part))
                || e.accessible_value().is_some_and(|v| v.contains(part))
        })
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

fn received(row: i64, p: &str, text: &str) -> Received {
    Received {
        row: RowId::from_stored(row),
        origin: Origin::Direct {
            peer: peer(p),
            endpoint: human(),
        },
        envelope: envelope(u128::try_from(row).expect("positive") + 1_000, text),
        received_at: NOW - 60_000,
    }
}

fn posted(row: i64, text: &str) -> Received {
    Received {
        row: RowId::from_stored(row),
        origin: Origin::Channel {
            channel: channel(),
            publisher: peer(Q),
        },
        envelope: envelope(u128::try_from(row).expect("positive") + 1_000, text),
        received_at: NOW - 30_000,
    }
}

fn sent(model: &mut UiModel, row: i64, text: &str) {
    model.sent(
        RowId::from_stored(row),
        &Destination::Direct {
            peer: peer(P),
            endpoint: Some(human()),
        },
        envelope(u128::try_from(row).expect("positive"), text),
        NOW - 10_000,
    );
}

/// A model with conversations of every kind and their longest content:
/// a direct one from P holding a long word, pending and failed sends, a
/// direct one from Q, and a channel with a long id.
fn filled() -> UiModel {
    use interweave_human_client_api::{ClientEvent, OutboundStatus, OutboundUpdate, SendProblem};
    use interweave_human_core::AppMessageId;
    let mut model = UiModel::new();
    model.received(received(1, P, LONG_WORD));
    model.received(received(2, P, &naming(Q)));
    model.received(received(3, Q, LONG_NAME));
    model.received(posted(4, LONG_WORD));
    sent(&mut model, 5, LONG_WORD);
    sent(&mut model, 6, &format!("{LONG_NAME} {P}"));
    model.client_event(ClientEvent::Outbound(OutboundUpdate {
        row: RowId::from_stored(6),
        app_message_id: AppMessageId::parse(format!("{:032x}", 6)).expect("an id"),
        status: OutboundStatus::NeedsAttention {
            problem: SendProblem::RouteUnavailable,
            may_have_reached: true,
        },
        last_code: None,
    }));
    model
}

/// Nothing laid out past the window (`common::assert_inside`), and every
/// focus ring Tab draws is whole inside it and its scroll areas
/// (`common::assert_rings_whole`): a control at the window's edge keeps
/// its ring's reach of room (j332), and so does one Tab scrolls to, at
/// the narrow test's 900 px and at a phone's 560 px, where more of each
/// surface scrolls (j334).
fn inside_and_whole(
    root: &(impl i_slint_backend_testing::ElementRoot + slint::ComponentHandle),
    width: f32,
    what: &str,
) {
    common::assert_inside(root, width, what);
    common::assert_rings_whole(root, what);
    common::set_size(root, width, 560.0);
    common::assert_rings_whole(root, &format!("{what}, 560 tall"));
}

/// Each width the window is shown at before it is checked at 360 px: the
/// narrow width itself, and a desktop's, narrowed (a layout that took its
/// sizes wide must give them back).
const FROM: [f32; 2] = [NARROW, 1000.0];

fn each_direction_and_width(mut check: impl FnMut(f32, bool)) {
    for rtl in [false, true] {
        for from in FROM {
            check(from, rtl);
        }
    }
}

/// Chats, the first window, with every kind of row and its longest
/// preview, at 360 px from narrow and from wide. Mutation (as run):
/// `OneLine`'s `overflow: elide` made `clip`, so a row's title and
/// preview ask their whole width: 23 elements outside.
#[test]
fn the_chats_list_stays_inside_a_narrow_window() {
    each_direction_and_width(|from, rtl| {
        let mut view = view(from, rtl);
        let model = filled();
        view.render(&model);
        settle();
        common::set_width(view.window(), NARROW);
        settle();
        assert!(
            says(view.window(), LONG_CHANNEL),
            "control: the channel's row"
        );
        inside_and_whole(
            view.window(),
            NARROW,
            &format!("Chats from {from}, rtl {rtl}"),
        );
    });
}

/// How many of a list's items make it scroll at a phone's 560 px: more
/// than fit, few enough that a walk of them and of the page's other stops
/// comes round within `assert_rings_whole`'s stops.
const MANY: usize = 14;

/// `MANY` peers, each its own: the lists below hold one row per peer.
fn many_peers() -> Vec<TransportIdentity> {
    (0..MANY)
        .map(|_| {
            interweave_profile_identity::ProfileIdentity::generate()
                .transport_identity()
                .expect("a peer")
        })
        .collect()
}

/// The control a press reaches by its label, as a screen reader's
/// activate presses it.
fn press(view: &View, label: interweave_human_ui_model::UiText) {
    use interweave_human_ui_model::placeholder_en;
    ElementHandle::find_by_accessible_label(view.window(), placeholder_en::text(label))
        .next()
        .unwrap_or_else(|| panic!("{label:?}"))
        .invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

/// A list that scrolls at a phone's 560 px, walked with Tab and with
/// Shift+Tab: every ring a stop draws whole, the stops Tab scrolls to
/// and from included -- the first and the last item at the scroll's
/// ends, the ones between at its edges (j334's rule, review F1 on #958).
/// `items` are what the list's items say: some in the testing tree at
/// rest and some not, since it drops what a Flickable clips, so the list
/// is shown and does scroll.
fn scrolled_whole(
    root: &(impl i_slint_backend_testing::ElementRoot + slint::ComponentHandle),
    items: &[String],
    what: &str,
) {
    common::set_size(root, NARROW, 560.0);
    settle();
    assert!(
        items.iter().any(|i| says(root, i)),
        "control: {what} shows its items"
    );
    assert!(
        items.iter().any(|i| !says(root, i)),
        "control: {what} scrolls at 560 px"
    );
    common::assert_rings_whole(root, &format!("{what}, 560 tall"));
    common::assert_rings_whole_backward(root, &format!("{what}, 560 tall"));
}

/// The Chats list holding more conversations than a phone shows: a row
/// Tab scrolls to keeps its ring's reach of room at the list's top and
/// bottom, either way. Mutation (as run): the row's `chats-flick.ring-room`
/// call removed fails it at Tab stop 9, the first row Tab brings in from
/// below, which the toolkit's reveal leaves flush with the list's bottom
/// and the window's, its ring's lower 5 px cut by both.
#[test]
fn the_chats_list_keeps_a_rings_room_where_tab_scrolls_it() {
    for rtl in [false, true] {
        let mut view = view(NARROW, rtl);
        let mut model = filled();
        let peers = many_peers();
        let previews: Vec<String> = (0..MANY).map(|n| format!("message {n:02}")).collect();
        for (n, (p, preview)) in peers.iter().zip(&previews).enumerate() {
            model.received(received(
                100 + i64::try_from(n).expect("small"),
                p.as_str(),
                preview,
            ));
        }
        view.render(&model);
        settle();
        // A row's name is its label, its preview only in its description.
        let titles: Vec<String> = peers
            .iter()
            .map(|p| interweave_human_ui_model::short_peer(p.as_str()))
            .collect();
        scrolled_whole(view.window(), &titles, &format!("Chats, rtl {rtl}"));
    }
}

/// Trust, its list of trusted peers longer than a phone shows: each
/// row's `PeerId` field and Remove keep their rings' room where Tab scrolls
/// to them. Mutation (as run): both `trusted-flick.ring-room` calls
/// removed fails it at Tab stop 14, cut at the list's bottom.
#[test]
fn the_trust_list_keeps_a_rings_room_where_tab_scrolls_it() {
    use interweave_human_client_api::{TrustList, TrustRow};
    use interweave_human_ui_model::UiText;
    for rtl in [false, true] {
        let mut view = view(NARROW, rtl);
        let mut model = filled();
        view.render(&model);
        press(&view, UiText::AppOptions);
        press(&view, UiText::TrustHeading);
        let _ = take(&mut view, &mut model);
        let peers = many_peers();
        model.trust_settings_mut().read(Ok(TrustList {
            local_peer: Some(peer(P)),
            allowed: peers.iter().cloned().map(TrustRow::added_here).collect(),
        }));
        view.render(&model);
        settle();
        assert!(view.window().get_trust_page(), "control: the page");
        let items: Vec<String> = peers.iter().map(|p| p.as_str().to_owned()).collect();
        scrolled_whole(view.window(), &items, &format!("Trust, rtl {rtl}"));
    }
}

/// Peers, its list of addresses longer than a phone shows: each row and
/// its controls keep their rings' room where Tab scrolls to them.
/// Mutation (as run): the row's `peers-flick.ring-room` call removed
/// fails it at Tab stop 7, a row cut at the list's bottom.
#[test]
fn the_peers_list_keeps_a_rings_room_where_tab_scrolls_it() {
    use interweave_human_client_api::{
        AddressList, AddressOrigin, PeerAddress, TrustList, TrustRow,
    };
    use interweave_human_ui_model::{Intent, UiText};
    for rtl in [false, true] {
        let mut view = view(NARROW, rtl);
        let mut model = filled();
        view.render(&model);
        press(&view, UiText::AppOptions);
        press(&view, UiText::PeersTitle);
        let asked = take(&mut view, &mut model);
        assert!(
            asked.contains(&Intent::ReadAddresses),
            "control: Peers asks its list: {asked:?}"
        );
        let peers = many_peers();
        model.trust_settings_mut().read(Ok(TrustList {
            local_peer: Some(peer(P)),
            allowed: peers.iter().cloned().map(TrustRow::added_here).collect(),
        }));
        let addresses = peers
            .iter()
            .enumerate()
            .map(|(n, p)| PeerAddress {
                address: format!("/ip4/192.168.1.{}/tcp/4001/p2p/{}", 20 + n, p.as_str()),
                peer: Some(p.clone()),
                origin: AddressOrigin::AddedHere,
                dialled: true,
            })
            .collect();
        model.addresses_read(Ok(AddressList { addresses }));
        view.render(&model);
        settle();
        let items: Vec<String> = peers
            .iter()
            .map(|p| interweave_human_ui_model::short_peer(p.as_str()))
            .collect();
        scrolled_whole(view.window(), &items, &format!("Peers, rtl {rtl}"));
    }
}

/// Contacts, longer than a phone shows: each contact's row keeps its
/// ring's room where Tab scrolls to it. Mutation (as run): the rows'
/// `cards-flick.ring-room` call removed fails it at Tab stop 8, a row cut
/// at the list's bottom.
#[test]
fn the_contacts_list_keeps_a_rings_room_where_tab_scrolls_it() {
    use interweave_human_ui_model::{ContactView, RouteView, UiText};
    for rtl in [false, true] {
        let mut view = view(NARROW, rtl);
        let mut model = filled();
        let peers = many_peers();
        let contacts = peers
            .iter()
            .enumerate()
            .map(|(n, p)| ContactView {
                contact_id: format!("c{n}"),
                name: format!("Contact {n:02}"),
                name_from_card: true,
                name_at: Some(NOW),
                photo_from_card: None,
                photo_at: None,
                photo: None,
                routes: vec![RouteView {
                    peer: p.clone(),
                    endpoint: human(),
                    fingerprint: Some("0123456789abcdef".to_owned()),
                }],
            })
            .collect();
        model.contacts_listed(contacts);
        view.render(&model);
        press(&view, UiText::AppOptions);
        press(&view, UiText::ContactsTitle);
        let _ = take(&mut view, &mut model);
        settle();
        let items: Vec<String> = (0..MANY).map(|n| format!("Contact {n:02}")).collect();
        scrolled_whole(view.window(), &items, &format!("Contacts, rtl {rtl}"));
    }
}

fn conversation(from: f32, rtl: bool, key: ConversationKey) -> (View, UiModel) {
    let mut view = view(from, rtl);
    let mut model = filled();
    view.select(key);
    let _ = take(&mut view, &mut model);
    view.render(&model);
    settle();
    common::set_width(view.window(), NARROW);
    settle();
    (view, model)
}

/// A direct conversation at 360 px: a received link of one long word, a
/// sentence naming a whole `PeerId`, a pending send and a failed one with
/// its line, and a notice above the messages with its action; then the
/// same with a channel's header, which carries the long id. Before the
/// fix the notice failed with 129 elements outside: `NoticeCard`'s Text,
/// a whole `PeerId` in it, took that word as its least width. Mutation
/// (as run): that Text's `min-width: 0px` removed fails it the same.
#[test]
fn a_conversation_stays_inside_a_narrow_window() {
    each_direction_and_width(|from, rtl| {
        let (view, _model) = conversation(from, rtl, direct(P));
        assert!(says(view.window(), "example.org"), "control: the long word");
        inside_and_whole(
            view.window(),
            NARROW,
            &format!("direct conversation from {from}, rtl {rtl}"),
        );
        let w = view.window();
        w.set_has_notice(true);
        w.set_notice(s(&naming(P)));
        w.set_has_notice_action(true);
        w.set_notice_action(s("Open Peers and add an address"));
        settle();
        assert!(says(w, "any address it holds"), "control: the notice");
        inside_and_whole(w, NARROW, &format!("a notice, from {from}, rtl {rtl}"));

        let (view, _model) = conversation(from, rtl, ConversationKey::Channel(channel()));
        inside_and_whole(
            view.window(),
            NARROW,
            &format!("channel conversation from {from}, rtl {rtl}"),
        );
    });
}

/// The conversation's details panel with a whole route (the `PeerId` and
/// the endpoint) and a long channel id, and the conversation's own
/// overflow menu with every item offered, at 360 px.
#[test]
fn the_details_panel_and_the_conversation_menu_stay_inside_a_narrow_window() {
    for rtl in [false, true] {
        let (view, _model) = conversation(NARROW, rtl, direct(P));
        let w = view.window();
        w.set_details_open(true);
        w.set_details_route(s(&format!("{P} / {}", human().as_str())));
        w.set_details_card(s(&format!("{LONG_NAME}'s card, received from {P}")));
        settle();
        assert!(says(w, "Vastrikivimaan"), "control: the panel");
        inside_and_whole(w, NARROW, &format!("details, rtl {rtl}"));

        let (view, _model) = conversation(NARROW, rtl, ConversationKey::Channel(channel()));
        let w = view.window();
        w.set_details_open(true);
        w.set_details_channel(s(LONG_CHANNEL));
        settle();
        inside_and_whole(w, NARROW, &format!("channel details, rtl {rtl}"));

        let (view, _model) = conversation(NARROW, rtl, direct(P));
        let w = view.window();
        w.set_hide_conversation_shown(true);
        w.set_share_offered(true);
        w.set_leave_offered(true);
        w.invoke_open_overflow_menu();
        settle();
        assert!(w.get_menu_open(), "control: the menu");
        inside_and_whole(w, NARROW, &format!("overflow menu, rtl {rtl}"));
    }
}

/// A message's menu, opened as a screen reader opens it (the bubble's
/// default action), on the long word's row at 360 px.
#[test]
fn a_messages_menu_stays_inside_a_narrow_window() {
    use slint::Model as _;
    for rtl in [false, true] {
        let (view, _model) = conversation(NARROW, rtl, direct(P));
        let w = view.window();
        let rows = w.get_messages();
        let label = (0..rows.row_count())
            .filter_map(|i| rows.row_data(i))
            .map(|r| r.label.to_string())
            .find(|l| l.contains("example.org"))
            .expect("the long word's row");
        let bubble = ElementHandle::find_by_accessible_label(w, &label)
            .find(|e| {
                e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem)
            })
            .expect("its bubble");
        bubble.invoke_accessible_default_action();
        settle();
        assert!(w.get_row_menu() >= 0, "control: the menu opened");
        inside_and_whole(w, NARROW, &format!("message menu, rtl {rtl}"));
    }
}

/// The Chats menu, at 360 px.
#[test]
fn the_chats_menu_stays_inside_a_narrow_window() {
    for rtl in [false, true] {
        let mut view = view(NARROW, rtl);
        view.render(&filled());
        view.window().invoke_open_chats_menu();
        settle();
        assert!(view.window().get_chats_menu_open(), "control: the menu");
        inside_and_whole(view.window(), NARROW, &format!("Chats menu, rtl {rtl}"));
    }
}

/// Join a channel at 360 px -- a page there -- with a long id typed, the
/// as-line naming a long name, and every line under the field: what is
/// needed, the refusal naming the id, the limit. It passed before any
/// change here. Mutation (as run): `RefusedLines`' id line `word-wrap`
/// without its `min-width: 0`, 29 elements outside.
#[test]
fn the_join_page_stays_inside_a_narrow_window() {
    each_direction_and_width(|from, rtl| {
        let mut view = view(from, rtl);
        view.render(&filled());
        let w = view.window();
        w.set_join_field(s(LONG_CHANNEL));
        let mut page = w.get_join_page();
        page.open = true;
        page.title = s("Join a channel");
        page.close = s("Close");
        page.as_line = s(&format!("Joining as {LONG_NAME}"));
        page.field_label = s("Channel ID");
        page.help = s("A channel's ID is given by whoever runs it; type or paste it whole.");
        page.needed = s("A channel ID is needed to join.");
        page.lead = s("Could not join");
        page.id = s(LONG_CHANNEL);
        page.reason = s("this device's transport refused it: the channel's limit is reached");
        page.refusal = s(&format!(
            "Could not join {LONG_CHANNEL}: the transport refused it."
        ));
        page.join = s("Join");
        page.join_name = s(&format!("Join {LONG_CHANNEL}"));
        page.join_enabled = true;
        page.limit = s("This device is in as many channels as it can be in at once.");
        w.set_join_page(page);
        settle();
        common::set_width(w, NARROW);
        settle();
        assert!(says(w, "Could not join"), "control: the refusal");
        inside_and_whole(w, NARROW, &format!("join page from {from}, rtl {rtl}"));
    });
}

/// Leave a channel's dialog, naming the long id in every line. Mutation
/// (as run): `FocusNote`'s Text without its `min-width: 0` fails it, 14
/// elements outside (and the connect area's test, 29).
#[test]
fn the_leave_dialog_stays_inside_a_narrow_window() {
    for rtl in [false, true] {
        let (view, _model) = conversation(NARROW, rtl, ConversationKey::Channel(channel()));
        let w = view.window();
        let mut dialog = w.get_leave_dialog();
        dialog.open = true;
        dialog.title = s(&format!("Leave {LONG_CHANNEL}?"));
        dialog.lines = strings(&[
            &format!("You stop receiving posts in {LONG_CHANNEL}."),
            "Its 3 unread posts and 2 kept ones are removed from this device.",
        ]);
        dialog.cancel = s("Cancel");
        dialog.leave = s("Leave");
        dialog.leave_name = s(&format!("Leave {LONG_CHANNEL}"));
        w.set_leave_dialog(dialog);
        settle();
        assert!(says(w, "You stop receiving"), "control: the dialog");
        inside_and_whole(w, NARROW, &format!("leave dialog, rtl {rtl}"));
    }
}

/// Trust, as Settings opens it, with this device's whole `PeerId`, two
/// trusted rows, the entry's error for two `PeerId`s typed as one, and
/// the pending sheet over it that names a third. It passed before any
/// change here; the mutations tried (the own `PeerId` field's and a
/// row's `char-wrap` made `word-wrap`) do not fail it, so it guards
/// later changes rather than a fix made here.
#[test]
fn the_trust_page_and_its_pending_sheet_stay_inside_a_narrow_window() {
    use interweave_human_client_api::{TrustList, TrustRow};
    use interweave_human_ui_model::{TrustInput, UiText, placeholder_en};
    each_direction_and_width(|from, rtl| {
        let mut view = view(from, rtl);
        let mut model = filled();
        view.render(&model);
        let press = |view: &View, label: UiText| {
            ElementHandle::find_by_accessible_label(view.window(), placeholder_en::text(label))
                .next()
                .unwrap_or_else(|| panic!("{label:?}"))
                .invoke_accessible_default_action();
            slint::platform::update_timers_and_animations();
        };
        press(&view, UiText::AppOptions);
        press(&view, UiText::TrustHeading);
        let _ = take(&mut view, &mut model);
        model.trust_settings_mut().read(Ok(TrustList {
            local_peer: Some(peer(P)),
            allowed: vec![TrustRow::configured(peer(Q)), TrustRow::added_here(peer(P))],
        }));
        let _ = model
            .trust_settings_mut()
            .input(TrustInput::EntryChanged(format!("{P}{Q}")));
        let _ = model.trust_settings_mut().input(TrustInput::ProposeAllow);
        view.render(&model);
        settle();
        common::set_width(view.window(), NARROW);
        settle();
        let w = view.window();
        assert!(w.get_trust_page(), "control: the page");
        assert!(
            !w.get_entry_error().is_empty(),
            "control: the entry's error"
        );
        inside_and_whole(w, NARROW, &format!("Trust from {from}, rtl {rtl}"));

        let _ = model
            .trust_settings_mut()
            .input(TrustInput::EntryChanged(R.to_owned()));
        let _ = model.trust_settings_mut().input(TrustInput::ProposeAllow);
        view.render(&model);
        settle();
        let w = view.window();
        assert!(w.get_has_pending(), "control: the sheet");
        inside_and_whole(w, NARROW, &format!("pending sheet from {from}, rtl {rtl}"));
    });
}

/// The migrated dialog, every line long. Before the fix it failed with 8
/// elements outside: its body's Texts took the path's last part, one
/// word, as their least width. Mutation (as run): the three Texts'
/// `min-width: 0px` removed, 6 outside.
#[test]
fn the_migrated_dialog_stays_inside_a_narrow_window() {
    for rtl in [false, true] {
        let mut view = view(NARROW, rtl);
        view.render(&filled());
        let w = view.window();
        w.set_migrated_open(true);
        w.set_migrated_title(s("What changed when this version first opened"));
        w.set_migrated_lines(strings(&[
            &format!("Your messages were moved to {LONG_PATH}."),
            &format!("{LONG_NAME} is now your default identity."),
        ]));
        w.set_migrated_why(s(
            "An earlier version kept them where this one cannot read them.",
        ));
        w.set_migrated_kept_what(s(&format!("Nothing was removed from {LONG_PATH}.")));
        w.set_migrated_ok_label(s("OK"));
        settle();
        assert!(says(w, "Nothing was removed"), "control: the dialog");
        inside_and_whole(w, NARROW, &format!("migrated dialog, rtl {rtl}"));
    }
}

/// The viewfinder with every line of it: why, the hint, a note naming
/// what was read.
#[test]
fn the_viewfinder_stays_inside_a_narrow_window() {
    for rtl in [false, true] {
        let mut view = view(NARROW, rtl);
        view.render(&filled());
        let w = view.window();
        w.set_viewfinder_open(true);
        w.set_viewfinder_why(s(
            "The camera reads an address code; nothing it sees leaves this device.",
        ));
        w.set_viewfinder_hint(s("Hold the code inside the frame."));
        w.set_viewfinder_note(s(&format!(
            "/ip4/203.0.113.7/tcp/4001/p2p/{P}/p2p-circuit/p2p/{Q} is not an address code."
        )));
        w.set_close_scanner_label(s("Close the scanner"));
        w.set_open_settings_shown(true);
        w.set_open_settings_label(s("Open settings"));
        settle();
        assert!(says(w, "not an address code"), "control: the viewfinder");
        inside_and_whole(w, NARROW, &format!("viewfinder, rtl {rtl}"));
    }
}

/// The connect area over Chats, with its line naming a whole `PeerId`.
#[test]
fn the_connect_area_stays_inside_a_narrow_window() {
    each_direction_and_width(|from, rtl| {
        let mut view = view(from, rtl);
        view.render(&filled());
        let w = view.window();
        w.set_connect_open(true);
        w.set_connect_title(s("Connect to a peer"));
        w.set_connect_body(s(
            "Add a peer's address to reach it, and trust its PeerId so it can reach you.",
        ));
        w.set_connect_line(s(&naming(P)));
        w.set_connect_line_trust(true);
        w.set_continue_label(s("Continue"));
        settle();
        common::set_width(w, NARROW);
        settle();
        assert!(says(w, "any address it holds"), "control: the line");
        inside_and_whole(w, NARROW, &format!("connect from {from}, rtl {rtl}"));
    });
}

/// The snackbar in a conversation, its text naming a long name and a
/// whole `PeerId`, with Undo.
#[test]
fn the_snackbar_stays_inside_a_narrow_window() {
    for rtl in [false, true] {
        let (view, _model) = conversation(NARROW, rtl, direct(P));
        let w = view.window();
        w.set_snack_text(s(&format!("Removed {LONG_NAME}'s route through {P}")));
        w.set_snack_undo(true);
        w.set_undo_label(s("Undo"));
        w.set_snack_id(w.get_snack_id() + 1);
        w.set_snack_shown(true);
        settle();
        assert!(says(w, "route through"), "control: the snackbar");
        inside_and_whole(w, NARROW, &format!("snackbar, rtl {rtl}"));
    }
}

/// The transition between identities, its text naming a long name.
#[test]
fn the_identity_transition_stays_inside_a_narrow_window() {
    for rtl in [false, true] {
        let mut view = view(NARROW, rtl);
        view.render(&filled());
        let w = view.window();
        let text = format!("Switching to {LONG_NAME}");
        let mut shown = w.get_id_transition();
        shown.shown = true;
        shown.text = s(&text);
        shown.said = s(&text);
        w.set_id_transition(shown);
        settle();
        assert!(says(w, "Switching to"), "control: the transition");
        // The transition offers no control and holds focus while shown,
        // so Tab draws no ring: nothing for `assert_rings_whole` to walk.
        common::assert_inside(w, NARROW, &format!("transition, rtl {rtl}"));
    }
}

/// One word per letter but x, as the identity tests' list.
const WORDS: &[&str] = &[
    "act", "action", "actor", "bean", "cabin", "dawn", "eagle", "fabric", "galaxy", "habit",
    "icon", "jacket", "kale", "label", "machine", "napkin", "oak", "paddle", "quarter", "rabbit",
    "saddle", "table", "ugly", "vacant", "wagon", "yard", "zebra", "zone",
];

fn take_word(flow: &mut IdentityFlow, word: &str) {
    for letter in word.chars() {
        if flow.picker().and_then(|p| p.chip(word)).is_some() {
            break;
        }
        apply_identity(flow, IdentityInput::Key(letter));
    }
    apply_identity(flow, IdentityInput::Chip(word.to_owned()));
}

/// Every page the identity screen shows on the way through creation and
/// restore, as the flow builds each: Welcome, the words with their format
/// id, the `PeerId` in groups, the check's picker, the end of creation;
/// the restore grid and its picker, the review, the restored `PeerId`,
/// the notice naming another `PeerId`; recovery with the expected one.
fn identity_pages() -> Vec<(String, interweave_human_ui_slint::IdentityPage)> {
    let mut pages = Vec::new();
    let keep = |flow: &IdentityFlow, pages: &mut Vec<_>| {
        pages.push((format!("{:?}", flow.screen()), identity_page(flow)));
    };
    let format = interweave_profile_identity::FORMAT;
    let mut flow = IdentityFlow::new(WORDS, format, Start::FirstRun { void_paper: true });
    keep(&flow, &mut pages);
    apply_identity(&mut flow, IdentityInput::Primary);
    keep(&flow, &mut pages);
    let words: [&'static str; 24] = WORDS[..24].try_into().expect("24 words");
    flow.created(words, peer(P), [3, 9]);
    keep(&flow, &mut pages);
    for _ in 0..3 {
        apply_identity(&mut flow, IdentityInput::Primary);
        keep(&flow, &mut pages);
    }
    for _ in 0..2 {
        let (position, _) = flow.check().expect("C3 checks a word");
        apply_identity(
            &mut flow,
            IdentityInput::Key(WORDS[position].chars().next().unwrap()),
        );
        keep(&flow, &mut pages);
        take_word(&mut flow, WORDS[position]);
    }
    assert_eq!(flow.screen(), ScreenId::C4, "control: at C4");
    keep(&flow, &mut pages);
    apply_identity(&mut flow, IdentityInput::Primary);
    flow.sealed(Err(StepFailed::Storage));
    keep(&flow, &mut pages);

    let mut flow = IdentityFlow::new(WORDS, format, Start::FirstRun { void_paper: false });
    apply_identity(&mut flow, IdentityInput::Secondary);
    keep(&flow, &mut pages);
    apply_identity(&mut flow, IdentityInput::Primary);
    keep(&flow, &mut pages);
    for (at, word) in WORDS[..24].iter().enumerate() {
        apply_identity(&mut flow, IdentityInput::Slot(at));
        if at == 0 {
            apply_identity(&mut flow, IdentityInput::Key('a'));
            keep(&flow, &mut pages);
        }
        take_word(&mut flow, word);
    }
    keep(&flow, &mut pages);
    // R2's words as the full list, which "Show all my words" opens over
    // 130 % text: a scroll of its own (j334).
    flow.review_words(true);
    assert!(flow.reviewing(), "control: R2's full list");
    keep(&flow, &mut pages);
    flow.review_words(false);
    apply_identity(&mut flow, IdentityInput::Primary);
    flow.checked(Some(peer(P)));
    assert_eq!(flow.screen(), ScreenId::R3, "control: at R3");
    keep(&flow, &mut pages);
    apply_identity(&mut flow, IdentityInput::Primary);
    flow.restored(Err(StepFailed::RestoreOther(peer(Q))));
    keep(&flow, &mut pages);

    let flow = IdentityFlow::new(
        WORDS,
        format,
        Start::Recovery {
            reason: RecoveryReason::Key,
            expected: Some(peer(P)),
            new_keys: true,
        },
    );
    keep(&flow, &mut pages);
    let flow = IdentityFlow::new(WORDS, format, Start::ShowPhrase);
    keep(&flow, &mut pages);
    pages
}

/// Each page of the identity screen at 360 px, and its dialog with long
/// items, from narrow and from wide. Before the fix the dialog failed
/// with its two item Texts outside (an item naming a whole `PeerId`).
/// Mutation (as run): the dialog item Text's `min-width: 0px` removed
/// fails it the same.
#[test]
fn the_identity_screens_pages_stay_inside_a_narrow_window() {
    let pages = identity_pages();
    assert!(pages.len() > 12, "control: every page kept");
    each_direction_and_width(|from, rtl| {
        for (name, page) in &pages {
            let view = view(from, rtl);
            view.show_identity(Some(page.clone()));
            settle();
            common::set_width(view.window(), NARROW);
            settle();
            assert!(view.window().get_identity_active(), "control: {name} shown");
            let what = format!("identity page {name} from {from}, rtl {rtl}");
            inside_and_whole(view.window(), NARROW, &what);
        }
        let (_, last) = pages.first().expect("a page");
        let view = view(from, rtl);
        view.show_identity(Some(interweave_human_ui_slint::IdentityPage {
            dialog: true,
            dialog_title: s(&format!("Delete {LONG_NAME}?")),
            dialog_lead: s("Deleting it removes from this device:"),
            dialog_items: strings(&[
                &format!("the key of {P}"),
                &format!("everything kept in {LONG_PATH}"),
            ]),
            dialog_note_a: s(&naming(Q)),
            dialog_note_b: s(&format!("{LONG_NAME} cannot be brought back.")),
            dialog_delete: s("Delete"),
            dialog_keep: s("Keep"),
            dialog_danger: true,
            ..last.clone()
        }));
        settle();
        common::set_width(view.window(), NARROW);
        settle();
        assert!(
            says(view.window(), "cannot be brought back"),
            "control: the dialog"
        );
        inside_and_whole(
            view.window(),
            NARROW,
            &format!("identity dialog from {from}, rtl {rtl}"),
        );
    });
}

/// The refusal window, and its dialog, with a long path and Try again
/// and Delete stored data offered, from narrow and from wide. The window
/// has no right-to-left property of its own (it draws before any model
/// says a direction), so it is checked left to right alone. Before the
/// fix the dialog failed with 9 elements outside: its lead, items and
/// notes took their longest word (a path's part, a `PeerId`) as their
/// least width, which widened the Flickable's viewport. Mutation (as
/// run): those four Texts' `min-width: 0px` removed fails it the same.
#[test]
fn the_refusal_window_and_its_dialog_stay_inside_a_narrow_window() {
    use interweave_human_ui_model::UiText;
    for from in FROM {
        common::init_platform_once();
        let view = RefusalView::new(&RefusalPage {
            reason: UiText::RefusalStoreRecovery,
            path: Some(LONG_PATH.to_owned()),
            can_retry: true,
            can_discard: true,
        })
        .expect("a window");
        let w = view.window();
        common::set_width(w, from);
        w.show().expect("shown");
        settle();
        common::set_width(w, NARROW);
        settle();
        assert!(says(w, "before_migration"), "control: the path");
        inside_and_whole(w, NARROW, &format!("refusal from {from}"));
        w.set_dialog_title(s("Delete stored data?"));
        w.set_dialog_lead(s("Deleting removes from this device:"));
        w.set_dialog_items(strings(&[
            LONG_PATH,
            &format!("the messages kept with {P}"),
        ]));
        w.set_dialog_note_a(s(&naming(Q)));
        w.set_dialog_note_b(s(&format!("{LONG_NAME} cannot bring them back.")));
        w.set_dialog_open(true);
        settle();
        assert!(says(w, "cannot bring them back"), "control: the dialog");
        inside_and_whole(w, NARROW, &format!("refusal dialog from {from}"));
    }
}

/// The sizing helpers draw a window narrower than 600 px at a phone's
/// 14 px text and a wider one at none (`common::set_size`), and keep a
/// size the test set itself, large text's, whichever the width. Mutation
/// (as run): `common::device_text` setting its size whatever is in force
/// fails "the test's kept narrow".
#[test]
fn device_text_keeps_a_size_the_test_set() {
    let view = view(NARROW, false);
    let w = view.window().window();
    let now = || {
        i_slint_core::window::WindowInner::from_pub(w)
            .context()
            .platform_default_font_size()
            .map(i_slint_core::lengths::LogicalLength::get)
    };
    assert_eq!(
        now(),
        Some(common::PHONE_DEFAULT_FONT_PX),
        "narrow: the phone's"
    );
    common::set_width(view.window(), 1000.0);
    assert_eq!(now(), None, "wide: the desktop's");
    common::default_font(w, Some(28.0));
    common::set_width(view.window(), NARROW);
    assert_eq!(now(), Some(28.0), "the test's kept narrow");
    common::set_width(view.window(), 1000.0);
    assert_eq!(now(), Some(28.0), "the test's kept wide");
}
