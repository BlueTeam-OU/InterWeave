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

/// The long action's label `a_conversation_stays_inside_a_narrow_window`
/// shows, wider beside a wrapped message than a phone's banner leaves it:
/// acceptance 28's test label.
const LONG_ACTION: &str = "Open Peers and add an address";
/// A label of many words wider than any banner at 360 px (acceptance
/// 28, case 4).
const WIDER_ACTION: &str = "Open the Peers page of this device and add an address \
                            at which this device can reach the peer";
/// What the notice's message holds, found by: `naming`'s words.
const MESSAGE_PART: &str = "any address it holds";
/// Acceptance 28's two text sizes, at every width its cases walk: a
/// phone's 14 px (100 %) and 28 px (200 %). Set by the test at each,
/// never left to the window's default, which on a window 600 px wide or
/// more is the testing platform's 12 px (`common::set_size`).
const TEXT_SIZES: [Option<f32>; 2] = [Some(common::PHONE_DEFAULT_FONT_PX), Some(28.0)];
/// Acceptance 28's window height.
const SHORT: f32 = 560.0;

/// An element's box, left, top, right, bottom.
type Box4 = (f32, f32, f32, f32);

fn box_of(e: &ElementHandle) -> Box4 {
    let (at, size) = (e.absolute_position(), e.size());
    (at.x, at.y, at.x + size.width, at.y + size.height)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0
}

/// The text size a case asks, the window sized again so it is laid out
/// at it: `None` the device's default. Set after the size, since
/// `common::set_size` puts a wide window back to the desktop's default
/// when the size in force is a phone's 14 px.
fn text_size(w: &interweave_human_ui_slint::AppWindow, px: Option<f32>, width: f32) {
    common::set_size(w, width, SHORT);
    common::default_font(w.window(), px);
    settle();
}

/// The session notice naming P, its action labelled `action`, as
/// `a_conversation_stays_inside_a_narrow_window` sets it.
fn session_notice(w: &interweave_human_ui_slint::AppWindow, action: &str) {
    w.set_has_notice(true);
    w.set_has_session_notice(true);
    w.set_notice(s(&naming(P)));
    w.set_has_notice_action(true);
    w.set_notice_action(s(action));
    settle();
}

/// The no-reach notice on Chats, its message naming P and its action,
/// the Peers title, labelled `action`.
fn no_reach_notice(w: &interweave_human_ui_slint::AppWindow, action: &str) {
    w.set_no_reach_text(s(&naming(P)));
    w.set_peers_title(s(action));
    w.set_no_reach_shown(true);
    settle();
}

/// A notice drawn: its card, message, action and the action's label,
/// with the message's and the action's accessible labels.
struct Notice {
    card: Box4,
    message: Box4,
    action: Box4,
    label: Box4,
    message_said: String,
    action_said: String,
}

impl Notice {
    /// The card's inner edges: its 12 px padding in from each side.
    fn inner(&self) -> (f32, f32) {
        (self.card.0 + 12.0, self.card.2 - 12.0)
    }
}

/// The notice whose message holds `MESSAGE_PART` and whose action is
/// labelled `action`: the card by its component, the message by what it
/// says, the action by its name, the label as the Text inside the action.
fn notice(w: &interweave_human_ui_slint::AppWindow, action: &str) -> Notice {
    let all = ElementQuery::from_root(w).find_all();
    let message = all
        .iter()
        .find(|e| {
            e.type_name().as_deref() == Some("Text")
                && e.accessible_label()
                    .is_some_and(|l| l.contains(MESSAGE_PART))
        })
        .expect("the notice's message");
    let button = all
        .iter()
        .find(|e| {
            e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button)
                && e.accessible_label().is_some_and(|l| l.contains(action))
        })
        .expect("the notice's action");
    let inside = |b: Box4, of: Box4| {
        b.0 >= of.0 - 0.5 && b.1 >= of.1 - 0.5 && b.2 <= of.2 + 0.5 && b.3 <= of.3 + 0.5
    };
    let (m, a) = (box_of(message), box_of(button));
    let card = all
        .iter()
        .filter(|e| e.type_name().as_deref() == Some("NoticeCard"))
        .map(box_of)
        .find(|c| inside(m, *c))
        .expect("the card holding the message");
    let label = all
        .iter()
        .filter(|e| e.type_name().as_deref() == Some("Text"))
        .map(box_of)
        .find(|b| inside(*b, a) && b.2 > b.0)
        .unwrap_or_else(|| {
            let near: Vec<(Option<String>, Option<String>, Box4)> = all
                .iter()
                .map(|e| {
                    (
                        e.type_name().map(|t| t.to_string()),
                        e.id().map(|t| t.to_string()),
                        box_of(e),
                    )
                })
                .filter(|(_, _, b)| b.0 < a.2 && a.0 < b.2 && b.1 < a.3 && a.1 < b.3)
                .collect();
            panic!("the action's label: no Text inside the action {a:?}; over it {near:?}")
        });
    Notice {
        card,
        message: m,
        action: a,
        label,
        message_said: message.accessible_label().unwrap_or_default().to_string(),
        action_said: button.accessible_label().unwrap_or_default().to_string(),
    }
}

/// The stacked form (android-look §6 (notices), acceptance 28 case 1):
/// the message the banner's inner width, the action 8 px under it at the
/// inner end edge, at least 48 px tall, its label inside it and it inside
/// the banner.
fn assert_stacked(n: &Notice, rtl: bool, what: &str) {
    let (start, end) = n.inner();
    let what = format!(
        "{what}: card {:?} message {:?} action {:?} label {:?}",
        n.card, n.message, n.action, n.label
    );
    assert!(
        near(n.message.0, start) && near(n.message.2, end),
        "{what}: the message the banner's inner width"
    );
    assert!(
        near(n.action.1, n.message.3 + 8.0),
        "{what}: the action 8 px under the message"
    );
    if rtl {
        assert!(
            near(n.action.0, start),
            "{what}: at the inner end edge, the left"
        );
    } else {
        assert!(
            near(n.action.2, end),
            "{what}: at the inner end edge, the right"
        );
    }
    assert!(
        n.action.0 >= start - 0.5 && n.action.2 <= end + 0.5,
        "{what}: the action inside the banner"
    );
    assert!(
        n.action.3 - n.action.1 >= 48.0 - 0.5,
        "{what}: a 48 px target"
    );
    assert!(
        n.label.0 >= n.action.0 - 0.5 && n.label.2 <= n.action.2 + 0.5,
        "{what}: the label inside its button"
    );
}

/// The beside form (acceptance 28 case 3): the action on the message's
/// row at the inner end edge, the message's box ending 8 px or more
/// before it.
fn assert_beside(n: &Notice, rtl: bool, what: &str) {
    let (start, end) = n.inner();
    let what = format!(
        "{what}: card {:?} message {:?} action {:?}",
        n.card, n.message, n.action
    );
    assert!(
        n.action.1 < n.message.3 && n.message.1 < n.action.3,
        "{what}: the action on the message's row"
    );
    if rtl {
        assert!(
            near(n.action.0, start),
            "{what}: at the inner end edge, the left"
        );
        assert!(
            n.message.0 - n.action.2 >= 8.0 - 0.5,
            "{what}: the message ends 8 px or more before the action"
        );
    } else {
        assert!(
            near(n.action.2, end),
            "{what}: at the inner end edge, the right"
        );
        assert!(
            n.action.0 - n.message.2 >= 8.0 - 0.5,
            "{what}: the message ends 8 px or more before the action"
        );
    }
}

/// A conversation with P shown at `width` x 560, selected at 1000 px as
/// a desktop selects it, then sized.
fn conversation_at(width: f32, rtl: bool) -> (View, UiModel) {
    let (view, model) = conversation(1000.0, rtl, direct(P));
    common::set_size(view.window(), width, SHORT);
    settle();
    (view, model)
}

/// Chats at `width` x 560, filled.
fn chats_at(width: f32, rtl: bool) -> View {
    let mut view = view(width, rtl);
    view.render(&filled());
    common::set_size(view.window(), width, SHORT);
    settle();
    view
}

/// Acceptance 28, cases 1 and 2 (android-look §6 (notices)): a notice
/// with an action stacks where the space it is drawn in is narrower than
/// 600 px -- at 360 x 560 the session notice in a conversation and the
/// no-reach notice on Chats; at 800 x 560 the session notice in the
/// right-hand pane, 519 px wide; at 1000 x 560 the no-reach notice in the
/// 280 px list pane -- left to right and right to left, at 14 px and
/// 28 px text (`TEXT_SIZES`). Before the stack the action, 211 px beside the message at
/// 360 px, left the message 93 px and the notice 236 px tall.
/// Mutations (as run): `NoticeCard`'s `stacked` made false, every notice
/// beside, fails case 1 at "the message the banner's inner width"; the
/// pane's space read off `narrow` alone (the window on a narrow window,
/// unbounded on a wide one) fails case 2 at 800 px the same; the stacked
/// action's `target` left at 24 px fails "a 48 px target"; its row
/// aligned `start` both ways fails "at the inner end edge, the right";
/// the message's column left at 1 right to left when stacked fails "the
/// message the banner's inner width" right to left; a fitting button's
/// least height its target alone fails at 200 % in the 280 px list pane,
/// its label taller than it. With every notice beside and the beside
/// action not held to half its inner width, as before the stack,
/// `a_conversation_stays_inside_a_narrow_window` fails its ring walk too:
/// "a notice, from 360, rtl false, Tab stop 3", the messages cutting the
/// ring; with the half held it passes.
#[test]
fn a_notice_stacks_below_600_px_of_space() {
    for rtl in [false, true] {
        for px in TEXT_SIZES {
            let (view, _model) = conversation_at(NARROW, rtl);
            let w = view.window();
            text_size(w, px, NARROW);
            session_notice(w, LONG_ACTION);
            assert_stacked(
                &notice(w, LONG_ACTION),
                rtl,
                &format!("case 1, a conversation at 360, rtl {rtl}, {px:?}"),
            );

            let view = chats_at(NARROW, rtl);
            let w = view.window();
            text_size(w, px, NARROW);
            no_reach_notice(w, LONG_ACTION);
            assert_stacked(
                &notice(w, LONG_ACTION),
                rtl,
                &format!("case 1, the no-reach notice on Chats at 360, rtl {rtl}, {px:?}"),
            );

            let (view, _model) = conversation_at(800.0, rtl);
            let w = view.window();
            text_size(w, px, 800.0);
            session_notice(w, LONG_ACTION);
            assert_stacked(
                &notice(w, LONG_ACTION),
                rtl,
                &format!("case 2, the pane at 800, rtl {rtl}, {px:?}"),
            );

            let view = chats_at(1000.0, rtl);
            let w = view.window();
            text_size(w, px, 1000.0);
            no_reach_notice(w, LONG_ACTION);
            assert_stacked(
                &notice(w, LONG_ACTION),
                rtl,
                &format!("case 2, the no-reach notice in the list pane at 1000, rtl {rtl}, {px:?}"),
            );
            common::default_font(w.window(), None);
        }
    }
}

/// Acceptance 28, case 3: at 1000 x 560 the pane is 600 px or more and
/// the action stands beside the message, at the inner end edge, the
/// message's box ending 8 px or more before it, at 14 px and 28 px text
/// (`TEXT_SIZES`).
#[test]
fn a_notice_stands_beside_its_action_from_600_px_of_space() {
    for rtl in [false, true] {
        for px in TEXT_SIZES {
            let (view, _model) = conversation_at(1000.0, rtl);
            let w = view.window();
            text_size(w, px, 1000.0);
            session_notice(w, LONG_ACTION);
            assert_beside(
                &notice(w, LONG_ACTION),
                rtl,
                &format!("case 3 at 1000, rtl {rtl}, {px:?}"),
            );
            common::default_font(w.window(), None);
        }
    }
}

/// One word longer than any banner's inner line at 360 px (acceptance 28,
/// case 4): a word a translation may hold, made up.
const LONG_WORD_ACTION: &str = "Vertrauenswurdigkeitsuberprufungsadressenverwaltungsseite";

/// A one-word message, drawn nowhere else in the window.
const ONE_WORD: &str = "Notice";

/// One line of text at the size in force: the height of a notice's
/// message of one word, with no action beside it or under it, so the
/// message's row is its own line. The label is drawn at the same size
/// (app.slint `Type.body-medium`, `14rem / 14`, the window's default). A
/// label's own box is no measure of a line: a label that fits is drawn
/// the whole height of its button, 24 or 48 px. A label whose box is a
/// quarter taller than this line holds more than one line.
fn one_label_line(w: &interweave_human_ui_slint::AppWindow) -> f32 {
    w.set_has_notice(true);
    w.set_has_session_notice(true);
    w.set_notice(s(ONE_WORD));
    w.set_has_notice_action(false);
    w.set_notice_action(s(""));
    settle();
    let line = ElementQuery::from_root(w)
        .find_all()
        .into_iter()
        .find(|e| {
            e.type_name().as_deref() == Some("Text")
                && e.accessible_label().as_deref() == Some(ONE_WORD)
        })
        .map(|e| e.size().height)
        .expect("the one-word message");
    assert!(line > 0.0, "control: the one-word message is laid out");
    line
}

/// Acceptance 28, case 4: a label wider than the action's maximum width
/// makes the button that width, its label on more than one line inside
/// it. At 360 x 560, stacked, with the label of many words, at 14 px and
/// 28 px (`TEXT_SIZES`): the button the banner's inner width, taller than 48 px, nothing
/// past the window; with one word longer than the line, the word broken
/// over more than one line inside the button. At 1000 x 560 at 200 %,
/// beside: the button half the inner width, the message the rest less
/// 8 px. Mutations (as run): the beside action's least width not held
/// to half (its label's whole width) fails "the button half the inner
/// width" at 1000 px; no least width of its own (24 px) fails it too;
/// the notice's `fits` made false (in place of `action-wraps`; re-run
/// after round 1's fix) fails "at the inner end edge", the button its
/// whole label wide; the wrapping label's own least
/// width (the Text's) kept fails at 360 px, the label past its button.
#[test]
fn a_label_wider_than_its_maximum_width_wraps() {
    for rtl in [false, true] {
        for px in TEXT_SIZES {
            let (view, _model) = conversation_at(NARROW, rtl);
            let w = view.window();
            text_size(w, px, NARROW);
            let one_line = one_label_line(w);
            session_notice(w, WIDER_ACTION);
            let n = notice(w, WIDER_ACTION);
            let what = format!(
                "case 4 at 360, rtl {rtl}, {px:?}: card {:?} action {:?} label {:?}, one line {one_line}",
                n.card, n.action, n.label
            );
            assert_stacked(&n, rtl, &what);
            let (start, end) = n.inner();
            assert!(
                near(n.action.0, start) && near(n.action.2, end),
                "{what}: the button the banner's inner width"
            );
            assert!(
                n.label.3 - n.label.1 > 1.25 * one_line,
                "{what}: its label on more than one line"
            );
            assert!(n.action.3 - n.action.1 > 48.0, "{what}: taller than 48 px");
            common::assert_inside(w, NARROW, &what);

            session_notice(w, LONG_WORD_ACTION);
            let n = notice(w, LONG_WORD_ACTION);
            let what = format!(
                "case 4, one long word, rtl {rtl}, {px:?}: card {:?} action {:?} label {:?}, one line {one_line}",
                n.card, n.action, n.label
            );
            assert_stacked(&n, rtl, &what);
            assert!(
                n.label.3 - n.label.1 > 1.25 * one_line,
                "{what}: the word broken at the line's end"
            );
            common::assert_inside(w, NARROW, &what);
            common::default_font(w.window(), None);
        }

        let (view, _model) = conversation_at(1000.0, rtl);
        let w = view.window();
        text_size(w, Some(28.0), 1000.0);
        let one_line = one_label_line(w);
        session_notice(w, WIDER_ACTION);
        let n = notice(w, WIDER_ACTION);
        let what = format!(
            "case 4 at 1000, rtl {rtl}: card {:?} message {:?} action {:?} label {:?}, one line {one_line}",
            n.card, n.message, n.action, n.label
        );
        assert_beside(&n, rtl, &what);
        let (start, end) = n.inner();
        let half = (end - start) / 2.0;
        assert!(
            near(n.action.2 - n.action.0, half),
            "{what}: the button half the inner width, {half}"
        );
        assert!(
            near(n.message.2 - n.message.0, end - start - half - 8.0),
            "{what}: the message the rest less 8 px"
        );
        assert!(
            n.label.3 - n.label.1 > 1.25 * one_line,
            "{what}: its label on more than one line"
        );
        assert!(
            n.label.0 >= n.action.0 - 0.5 && n.label.2 <= n.action.2 + 0.5,
            "{what}: the label inside its button"
        );
        common::default_font(w.window(), None);
    }
}

/// The message `a_beside_action_is_never_wider_than_half_its_banner` and
/// `a_beside_action_that_fits_keeps_its_height` give the session notice:
/// a few words, one line at 1000 px at either text size, so the banner's
/// grid has room to spare beside it.
fn short_session_notice(w: &interweave_human_ui_slint::AppWindow, action: &str) {
    session_notice(w, action);
    w.set_notice(s(MESSAGE_PART));
    settle();
}

/// android-look §6 (notices), acceptance 28: beside, the action is never
/// wider than half the banner's inner width, whatever room its message
/// leaves. At 1000 x 560 with a message of a few words and the label of
/// many words (wider than half at 14 px and at 28 px), both directions:
/// the button at most half the inner width, its label on more than one
/// line inside it. Mutation (as run): the cell's `max-width` removed (its
/// least width alone, as before) fails "at most half the inner width" at
/// 14 px, the button 566.5 px of a 671 px inner width beside the short
/// message.
#[test]
fn a_beside_action_is_never_wider_than_half_its_banner() {
    for rtl in [false, true] {
        for px in TEXT_SIZES {
            let (view, _model) = conversation_at(1000.0, rtl);
            let w = view.window();
            text_size(w, px, 1000.0);
            let one_line = one_label_line(w);
            short_session_notice(w, WIDER_ACTION);
            let n = notice(w, WIDER_ACTION);
            let what = format!(
                "at 1000, rtl {rtl}, {px:?}: card {:?} message {:?} action {:?} label {:?}, one line {one_line}",
                n.card, n.message, n.action, n.label
            );
            assert_beside(&n, rtl, &what);
            let (start, end) = n.inner();
            let half = (end - start) / 2.0;
            assert!(
                n.action.2 - n.action.0 <= half + 0.5,
                "{what}: at most half the inner width, {half}"
            );
            assert!(
                n.label.3 - n.label.1 > 1.25 * one_line,
                "{what}: its label on more than one line"
            );
            assert!(
                n.label.0 >= n.action.0 - 0.5 && n.label.2 <= n.action.2 + 0.5,
                "{what}: the label inside its button"
            );
            common::default_font(w.window(), None);
        }
    }
}

/// android-look §6 (notices): beside is the form every notice with an
/// action had before the stack, the half cap the one change; only a
/// label wider than its maximum width grows the button, in either form.
/// So an action whose label fits keeps the geometry it had on main
/// (4ada09947, read from its code, not run): `ActionButton`'s default
/// 24 px target, no padding, its label no-wrap, so the button is as tall
/// as its row -- the message's one line, or 24 px where the line is
/// shorter -- and the banner is that row and its 12 px padding above and
/// below. At 1000 x 560 with a message of a few words and the label
/// "Peers", at 14 px and 28 px, both directions. And stacked, at 360 px,
/// the same label keeps the 48 px target and no more. Mutation (as run):
/// the notice's `fits` made true in both forms, as before this test,
/// fails "as tall as its row" at 14 px, the button 41 px tall against
/// the row's 24, its padding round a one-line label.
#[test]
fn a_beside_action_that_fits_keeps_its_height() {
    for rtl in [false, true] {
        for px in TEXT_SIZES {
            let (view, _model) = conversation_at(1000.0, rtl);
            let w = view.window();
            text_size(w, px, 1000.0);
            let one_line = one_label_line(w);
            short_session_notice(w, "Peers");
            let n = notice(w, "Peers");
            let what = format!(
                "at 1000, rtl {rtl}, {px:?}: card {:?} message {:?} action {:?}, one line {one_line}",
                n.card, n.message, n.action
            );
            assert_beside(&n, rtl, &what);
            let row = one_line.max(24.0);
            assert!(
                near(n.action.3 - n.action.1, row),
                "{what}: the action as tall as its row, {row}"
            );
            assert!(
                near(n.card.3 - n.card.1, row + 24.0),
                "{what}: the banner its row and its padding, {}",
                row + 24.0
            );

            let (view, _model) = conversation_at(NARROW, rtl);
            let w = view.window();
            text_size(w, px, NARROW);
            short_session_notice(w, "Peers");
            let n = notice(w, "Peers");
            let what = format!(
                "at 360, rtl {rtl}, {px:?}: card {:?} message {:?} action {:?}",
                n.card, n.message, n.action
            );
            assert_stacked(&n, rtl, &what);
            assert!(
                near(n.action.3 - n.action.1, 48.0),
                "{what}: the 48 px target and no more"
            );
            common::default_font(w.window(), None);
        }
    }
}

/// Acceptance 28, case 7: the form changes at 600 px of space and no
/// other: a wide window whose right-hand pane is 599 px (880 = 599 + the
/// list's 280 + the 1 px divider) stacks the session notice, and one
/// whose pane is 600 px stands it beside, its inner width 552 px, at
/// 14 px and 28 px text (`TEXT_SIZES`). Mutations (as run): "600 px or narrower" (`<=`) and a 601 px bound
/// each fail "the action on the message's row" at the 600 px pane.
#[test]
fn the_form_changes_at_600_px_of_space() {
    for rtl in [false, true] {
        for px in TEXT_SIZES {
            let (view, _model) = conversation_at(880.0, rtl);
            let w = view.window();
            text_size(w, px, 880.0);
            session_notice(w, LONG_ACTION);
            assert_stacked(
                &notice(w, LONG_ACTION),
                rtl,
                &format!("case 7, a 599 px pane, rtl {rtl}, {px:?}"),
            );
            text_size(w, px, 881.0);
            let n = notice(w, LONG_ACTION);
            let what = format!("case 7, a 600 px pane, rtl {rtl}, {px:?}");
            assert_beside(&n, rtl, &what);
            // The banner's 12 px margin and 12 px padding each side:
            // android-look §6 (notices)' 552 dp at a 600 dp space.
            let (start, end) = n.inner();
            assert!(
                near(end - start, 552.0),
                "{what}: an inner width of 552 px, not {}",
                end - start
            );
            common::default_font(w.window(), None);
        }
    }
}

/// Acceptance 28, case 8: at 1000 x 560 a session notice without an
/// action is its message alone, the banner's inner width.
#[test]
fn a_notice_without_an_action_is_its_message_alone() {
    for rtl in [false, true] {
        let (view, _model) = conversation_at(1000.0, rtl);
        let w = view.window();
        session_notice(w, LONG_ACTION);
        w.set_has_notice_action(false);
        w.set_notice_action(s(""));
        settle();
        let all = ElementQuery::from_root(w).find_all();
        let message = all
            .iter()
            .find(|e| {
                e.type_name().as_deref() == Some("Text")
                    && e.accessible_label()
                        .is_some_and(|l| l.contains(MESSAGE_PART))
            })
            .map(box_of)
            .expect("the message");
        let card = all
            .iter()
            .filter(|e| e.type_name().as_deref() == Some("NoticeCard"))
            .map(box_of)
            .find(|c| c.0 <= message.0 && message.2 <= c.2 && c.1 <= message.1)
            .expect("its card");
        assert!(
            near(message.0, card.0 + 12.0) && near(message.2, card.2 - 12.0),
            "case 8, rtl {rtl}: the message {message:?} the inner width of {card:?}"
        );
    }
}

fn press_tab(w: &interweave_human_ui_slint::AppWindow) {
    let tab: slint::SharedString = slint::platform::Key::Tab.into();
    w.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: tab.clone() });
    w.window()
        .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: tab });
    settle();
}

/// Tab from where focus stands round the window once: the focus ids of
/// the stops, in order, until the first comes again.
fn tab_round(w: &interweave_human_ui_slint::AppWindow) -> Vec<String> {
    let mut stops: Vec<String> = Vec::new();
    for _ in 0..48 {
        press_tab(w);
        let at = w.get_focus_id().to_string();
        if stops.first() == Some(&at) {
            break;
        }
        stops.push(at);
    }
    stops
}

/// Acceptance 28, case 5: in each form, Tab reaches the notice's action
/// once in a round of the window, the message is read before it, and
/// the same stops come in the same order in both directions.
#[test]
fn a_notices_action_is_one_stop_after_its_message() {
    let cases: [(&str, f32, &str); 4] = [
        ("a conversation at 360", NARROW, "notice"),
        ("the pane at 800", 800.0, "notice"),
        ("the pane at 1000", 1000.0, "notice"),
        ("Chats at 360", NARROW, "no-reach-peers"),
    ];
    for (what, width, key) in cases {
        let mut rounds = Vec::new();
        for rtl in [false, true] {
            let view = if key == "no-reach-peers" {
                let view = chats_at(width, rtl);
                no_reach_notice(view.window(), LONG_ACTION);
                view
            } else {
                let (view, _model) = conversation_at(width, rtl);
                session_notice(view.window(), LONG_ACTION);
                view
            };
            let w = view.window();
            let n = notice(w, LONG_ACTION);
            assert_eq!(
                common::reading_order(w, &[&n.action_said, &n.message_said]),
                vec![n.message_said.clone(), n.action_said.clone()],
                "{what}, rtl {rtl}: the message read before the action"
            );
            let round = tab_round(w);
            assert_eq!(
                round.iter().filter(|s| *s == key).count(),
                1,
                "{what}, rtl {rtl}: Tab reaches the action once: {round:?}"
            );
            rounds.push(round);
        }
        assert_eq!(rounds[0], rounds[1], "{what}: the same stops both ways");
    }
}

/// Tab until the session notice's action holds focus.
fn tab_to_the_notice(w: &interweave_human_ui_slint::AppWindow) {
    for _ in 0..48 {
        if w.get_focus_id() == "notice" {
            return;
        }
        press_tab(w);
    }
    panic!("Tab never reached the notice's action");
}

/// The widths acceptance 28's first resize row walks from 1000 px, and
/// whether the notice stacks at each: 800, 360, then back.
const RESIZES: [(f32, bool); 3] = [(800.0, true), (NARROW, true), (1000.0, false)];

/// Acceptance 28's first resize row: the action holds focus with its
/// ring, and the window goes from 1000 to 800 to 360 px wide and back;
/// at each width the action keeps focus, its ring drawn round it, as the
/// form changes under it -- it is moved, never made again. Mutation (as
/// run): the action split into two `if`s, one per form, fails at 800 px,
/// "a ring": focus went with the beside form's button.
#[test]
fn focus_stays_on_a_notices_action_across_a_resize() {
    for rtl in [false, true] {
        let (view, _model) = conversation_at(1000.0, rtl);
        let w = view.window();
        session_notice(w, LONG_ACTION);
        tab_to_the_notice(w);
        assert!(
            common::shown_ring(w).is_some(),
            "rtl {rtl}: control, the ring at 1000"
        );
        assert_beside(&notice(w, LONG_ACTION), rtl, &format!("rtl {rtl}, at 1000"));
        for (width, stacked) in RESIZES {
            common::set_size(w, width, SHORT);
            settle();
            let what = format!("rtl {rtl}, at {width}");
            let n = notice(w, LONG_ACTION);
            if stacked {
                assert_stacked(&n, rtl, &what);
            } else {
                assert_beside(&n, rtl, &what);
            }
            assert_eq!(w.get_focus_id(), "notice", "{what}: focus on the action");
            let ring = box_of(&common::shown_ring(w).unwrap_or_else(|| panic!("{what}: a ring")));
            let reach = common::REACH;
            assert!(
                near(ring.0, n.action.0 - reach)
                    && near(ring.1, n.action.1 - reach)
                    && near(ring.2, n.action.2 + reach)
                    && near(ring.3, n.action.3 + reach),
                "{what}: the ring {ring:?} round the action {:?}",
                n.action
            );
        }
    }
}

/// Acceptance 28's second resize row: after a pointer press on the
/// focused action focus is where it was with no ring drawn, and across the same resize focus does
/// not move and no ring appears. Mutation (as run): a change of form
/// turning keyboard mode on fails at 800 px, "no ring".
#[test]
fn a_resize_after_a_press_moves_no_focus_and_draws_no_ring() {
    for rtl in [false, true] {
        let (view, _model) = conversation_at(1000.0, rtl);
        let w = view.window();
        session_notice(w, LONG_ACTION);
        tab_to_the_notice(w);
        // A press on the action itself: it takes no focus on a press
        // (`focus-on-click: false`) and ends keyboard mode at the down, so
        // focus stays with no ring. Its press is queued to the root's
        // loop, which this test does not run.
        let action = ElementQuery::from_root(w)
            .find_all()
            .into_iter()
            .find(|e| {
                e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button)
                    && e.accessible_label()
                        .is_some_and(|l| l.contains(LONG_ACTION))
            })
            .expect("the action");
        common::tap(w.window(), &action);
        settle();
        let held = w.get_focus_id().to_string();
        assert_eq!(
            held, "notice",
            "rtl {rtl}: control, focus still on the action after the press"
        );
        assert!(
            common::shown_ring(w).is_none(),
            "rtl {rtl}: control, no ring after a press"
        );
        for (width, _) in RESIZES {
            common::set_size(w, width, SHORT);
            settle();
            let what = format!("rtl {rtl}, at {width}");
            assert_eq!(
                w.get_focus_id(),
                held.as_str(),
                "{what}: focus where it was"
            );
            assert!(common::shown_ring(w).is_none(), "{what}: no ring");
        }
    }
}

/// A list's height, the testing tree's id ending `id`.
fn list_height(w: &interweave_human_ui_slint::AppWindow, id: &str) -> f32 {
    let list = ElementQuery::from_root(w)
        .find_all()
        .into_iter()
        .find(|e| e.id().is_some_and(|i| i.ends_with(id)))
        .map_or_else(|| panic!("{id}"), |e| box_of(&e));
    list.3 - list.1
}

/// The least height of a row (a `ListItem`) drawn anywhere in the
/// window: measured before a notice takes the room, since the testing
/// tree leaves out what a list clips.
fn least_row(w: &interweave_human_ui_slint::AppWindow) -> f32 {
    ElementQuery::from_root(w)
        .find_all()
        .into_iter()
        .filter(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem))
        .map(|e| e.size().height)
        .filter(|h| *h > 0.0)
        .fold(f32::INFINITY, f32::min)
}

// ---- Acceptance 28, case 6: room at 28 px and 14 px ----
//
// android-look §6 (notices), "When the notices on Chats leave no room
// for a row": the notices on Chats stay fixed under the app bar while
// the room they leave holds one Chats row with its ring's reach above
// and below, and scroll with the list as its first items otherwise. What
// each check below proves is the geometry the testing backend lays out
// with this host's fonts (and CI's DejaVu); the Pixel run with Android's
// fonts is item 28's own and not this file's.

/// Acceptance 28, case 6, first check: at 28 px, with the
/// `NetworkDenied` notice stacked and fixed under a conversation's app
/// bar, the height left for the messages is reported, and one message of
/// one line with its ring's reach above and below fits in it. Passes on
/// this host's Noto Sans (166 px left, 102 px a message); fails on CI's
/// `DejaVu` Sans, where the notice is taller (97 px left, 100 px a
/// message, 110 with the ring's reach): ignored until the design decides
/// what such a conversation does (android-look §6, "Deliberately left
/// out"), run with `--include-ignored`. The report below runs always.
#[test]
#[ignore = "fails on CI's DejaVu Sans: 97 px left, 110 px needed (android-look §6)"]
fn case_6_a_conversation_at_200_percent_leaves_room_for_one_message() {
    use interweave_human_ui_model::{UiText, placeholder_en};
    for rtl in [false, true] {
        let (left, row) = conversation_room(rtl, &|t| placeholder_en::text(t).to_owned());
        eprintln!(
            "case 6, NetworkDenied in a conversation, en, rtl {rtl}: {left} px left to the \
             messages; one-line message {row} px"
        );
        assert!(
            row + 2.0 * common::REACH <= left,
            "rtl {rtl}: one message of {row} px with its ring's reach fits in {left} px ({})",
            placeholder_en::text(UiText::NetworkDenied)
        );
    }
}

/// Acceptance 28, case 6, last check: the same height, reported for each
/// locale the build ships with that locale's words. The build ships one,
/// English (`placeholder_en`); a locale added owes its line here. A
/// report, not a pass: what such a conversation does is the design's to
/// decide once the heights are known (§6, "Deliberately left out").
#[test]
fn case_6_the_room_left_in_a_conversation_is_reported_for_each_locale() {
    use interweave_human_ui_model::placeholder_en;
    let locales: [(&str, &dyn Fn(interweave_human_ui_model::UiText) -> String); 1] =
        [("en", &|t| placeholder_en::text(t).to_owned())];
    for (locale, words) in locales {
        for rtl in [false, true] {
            let (left, row) = conversation_room(rtl, words);
            eprintln!(
                "case 6, NetworkDenied in a conversation, {locale}, rtl {rtl}: {left} px left \
                 to the messages; one-line message {row} px; fits: {}",
                row + 2.0 * common::REACH <= left
            );
        }
    }
}

/// At 28 px on 360 x 560, a conversation whose newest message is one line
/// and whose `NetworkDenied` notice is stacked under its app bar, in the
/// words `words` gives: the messages' list's height, and the least
/// message row, measured before the notice shows (the testing tree leaves
/// out what the list clips).
fn conversation_room(
    rtl: bool,
    words: &dyn Fn(interweave_human_ui_model::UiText) -> String,
) -> (f32, f32) {
    use interweave_human_ui_model::UiText;
    let (mut view, mut model) = conversation_at(NARROW, rtl);
    // Received after the fixture's sends, so it is the newest row and the
    // one the list ends on.
    let mut reply = received(9, P, "OK");
    reply.received_at = NOW + 60_000;
    model.received(reply);
    view.render(&model);
    settle();
    let w = view.window();
    text_size(w, Some(28.0), NARROW);
    assert!(says(w, "OK"), "control: the one-line message");
    let row = least_row(w);
    model.network_access(false);
    view.render(&model);
    settle();
    let w = view.window();
    // The window's words, as the render set them, in the locale's.
    w.set_notice(s(&words(UiText::NetworkDenied)));
    w.set_notice_action(s(&words(UiText::AllowNetwork)));
    settle();
    assert!(
        says(w, &words(UiText::AllowNetwork)),
        "control: NetworkDenied's action"
    );
    let left = list_height(w, "::messages-flick");
    common::default_font(w.window(), None);
    (left, row)
}

/// `MANY` conversations more than `filled` holds: enough that the Chats
/// list scrolls at 14 px with the notices fixed (case 6 asks ten).
fn chats_full(width: f32, height: f32, rtl: bool, px: Option<f32>) -> View {
    use slint::Model as _;
    let mut view = view(width, rtl);
    let mut model = filled();
    for (n, p) in many_peers().iter().enumerate() {
        model.received(received(
            100 + i64::try_from(n).expect("small"),
            p.as_str(),
            &format!("message {n:02}"),
        ));
    }
    view.render(&model);
    assert!(
        view.window().get_conversations().row_count() >= 10,
        "control: ten conversations or more"
    );
    common::set_size(view.window(), width, height);
    common::default_font(view.window().window(), px);
    settle();
    view
}

/// The no-reach and `NetworkDenied` notices on Chats in the build's
/// words, each shown or not, after the last render.
fn build_notices(w: &interweave_human_ui_slint::AppWindow, no_reach: bool, session: bool) {
    use interweave_human_ui_model::{UiText, placeholder_en};
    let text = placeholder_en::text;
    w.set_no_reach_text(s(text(UiText::NoReachNotice)));
    w.set_peers_title(s(text(UiText::PeersTitle)));
    w.set_no_reach_shown(no_reach);
    w.set_has_notice(session);
    w.set_has_session_notice(session);
    w.set_notice(s(text(UiText::NetworkDenied)));
    w.set_has_notice_action(session);
    w.set_notice_action(s(text(UiText::AllowNetwork)));
    settle();
}

/// The box of the element whose id ends `id`.
fn by_id(w: &interweave_human_ui_slint::AppWindow, id: &str) -> Box4 {
    ElementQuery::from_root(w)
        .find_all()
        .into_iter()
        .find(|e| e.id().is_some_and(|i| i.ends_with(id)))
        .map_or_else(|| panic!("{id}"), |e| box_of(&e))
}

/// Chats' geometry: the app bar's bottom edge, the list's box, and every
/// notice card drawn, top to bottom.
struct ChatsDrawn {
    bar: f32,
    list: Box4,
    cards: Vec<Box4>,
}

fn chats_drawn(w: &interweave_human_ui_slint::AppWindow) -> ChatsDrawn {
    let mut cards: Vec<Box4> = ElementQuery::from_root(w)
        .find_all()
        .into_iter()
        .filter(|e| e.type_name().as_deref() == Some("NoticeCard"))
        .filter(|e| e.computed_opacity() > 0.0 && e.size().width > 0.0)
        .map(|e| box_of(&e))
        .collect();
    cards.sort_by(|a, b| a.1.total_cmp(&b.1));
    ChatsDrawn {
        bar: by_id(w, "::chats-bar").3,
        list: by_id(w, "::chats-flick"),
        cards,
    }
}

/// How far the Chats list is scrolled from its top, in px (0 at its top),
/// as the window says it (`chats-scrolled`): the testing tree leaves out
/// the rows' column once its top is scrolled away.
fn chats_scrolled(w: &interweave_human_ui_slint::AppWindow) -> f32 {
    w.get_chats_scrolled()
}

/// A wheel's scroll of the Chats list by `dy` px, down for a negative
/// one, over the list's lower end, where no notice stands.
fn wheel(w: &interweave_human_ui_slint::AppWindow, dy: f32) {
    let list = by_id(w, "::chats-flick");
    w.window()
        .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(f32::midpoint(list.0, list.2), list.3 - 10.0),
            delta_x: 0.0,
            delta_y: dy,
        });
    settle();
}

/// The Chats rows drawn: each one's label and box, top to bottom.
fn rows_drawn(w: &interweave_human_ui_slint::AppWindow) -> Vec<(String, Box4)> {
    let mut rows: Vec<(String, Box4)> = ElementQuery::from_root(w)
        .find_all()
        .into_iter()
        .filter(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem))
        .filter(|e| e.size().height > 0.0)
        .map(|e| {
            (
                e.accessible_label().unwrap_or_default().to_string(),
                box_of(&e),
            )
        })
        .collect();
    rows.sort_by(|a, b| a.1.1.total_cmp(&b.1.1));
    rows
}

/// The focus ring drawn whole: shown, inside the window and the scroll
/// holding it (`common::ring_cut`), and, while notices stand fixed over
/// the list's top, below them.
fn assert_ring_whole(w: &interweave_human_ui_slint::AppWindow, what: &str) -> Box4 {
    let ring = box_of(&common::shown_ring(w).unwrap_or_else(|| panic!("{what}: a ring")));
    let cut = common::ring_cut(w).expect("a ring");
    assert!(cut.is_empty(), "{what}: the ring {ring:?} cut: {cut:#?}");
    let d = chats_drawn(w);
    assert!(
        ring.1 >= d.bar - 0.5,
        "{what}: the ring {ring:?} below the app bar's {}",
        d.bar
    );
    if !w.get_chats_notices_scroll() {
        let covered = d.cards.last().map_or(d.bar, |c| c.3);
        let on_a_notice = d.cards.iter().any(|c| ring.1 < c.3 && c.1 < ring.3);
        assert!(
            on_a_notice || ring.1 >= covered - 0.5,
            "{what}: the ring {ring:?} below the fixed notices' {covered}"
        );
    }
    ring
}

/// Tab until focus is on `key`, at most 48 stops.
fn tab_to(w: &interweave_human_ui_slint::AppWindow, key: &str) {
    for _ in 0..48 {
        if w.get_focus_id() == key {
            return;
        }
        press_tab(w);
    }
    panic!("Tab never reached {key:?}, at {:?}", w.get_focus_id());
}

fn press_backtab(w: &interweave_human_ui_slint::AppWindow) {
    let tab: slint::SharedString = slint::platform::Key::Backtab.into();
    w.window()
        .dispatch_event(slint::platform::WindowEvent::KeyPressed { text: tab.clone() });
    w.window()
        .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: tab });
    settle();
}

/// The action labelled `label` drawn, with its label's box: the Text
/// inside it.
fn action_drawn(w: &interweave_human_ui_slint::AppWindow, label: &str) -> (Box4, Box4) {
    let all = ElementQuery::from_root(w).find_all();
    let a = all
        .iter()
        .find(|e| {
            e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button)
                && e.accessible_label().as_deref() == Some(label)
        })
        .map_or_else(|| panic!("the action {label:?} drawn"), box_of);
    let inside = |b: Box4, of: Box4| {
        b.0 >= of.0 - 0.5 && b.1 >= of.1 - 0.5 && b.2 <= of.2 + 0.5 && b.3 <= of.3 + 0.5
    };
    let text = all
        .iter()
        .filter(|e| e.type_name().as_deref() == Some("Text"))
        .map(box_of)
        .find(|b| inside(*b, a) && b.2 > b.0)
        .unwrap_or_else(|| panic!("{label:?}'s label"));
    (a, text)
}

/// The focused action `label` drawn whole: its ring whole round it
/// (`assert_ring_whole`), its whole label inside it, and the action
/// inside the list under the app bar.
fn assert_action_whole(w: &interweave_human_ui_slint::AppWindow, label: &str, what: &str) {
    let ring = assert_ring_whole(w, what);
    let (a, text) = action_drawn(w, label);
    let reach = common::REACH;
    assert!(
        near(ring.0, a.0 - reach) && near(ring.1, a.1 - reach) && near(ring.3, a.3 + reach),
        "{what}: the ring {ring:?} round the action {a:?}"
    );
    assert!(
        text.0 >= a.0 - 0.5 && text.2 <= a.2 + 0.5 && text.1 >= a.1 - 0.5 && text.3 <= a.3 + 0.5,
        "{what}: the label {text:?} inside the action {a:?}"
    );
    let d = chats_drawn(w);
    assert!(
        a.1 >= d.list.1 && a.3 <= d.list.3,
        "{what}: the action {a:?} in the list {:?}",
        d.list
    );
}

/// The first Chats row in the list's order holds focus, drawn whole with
/// its ring.
fn assert_first_row_focused(w: &interweave_human_ui_slint::AppWindow, what: &str) {
    use slint::Model as _;
    let first = w
        .get_conversations()
        .row_data(0)
        .expect("a first row")
        .handle;
    assert_eq!(
        w.get_focus_id().as_str(),
        format!("conversation:{first}"),
        "{what}: the first row"
    );
    let ring = assert_ring_whole(w, what);
    let row = rows_drawn(w)
        .into_iter()
        .map(|(_, b)| b)
        .find(|b| near(b.1, ring.1 + common::REACH) && near(b.3, ring.3 - common::REACH))
        .unwrap_or_else(|| panic!("{what}: a row under the ring {ring:?}"));
    let d = chats_drawn(w);
    assert!(
        row.1 >= d.list.1 && row.3 <= d.list.3,
        "{what}: the row {row:?} whole in the list {:?}",
        d.list
    );
}

/// Acceptance 28, case 6, the Chats check at 28 px: on 360 x 560 the
/// no-reach notice above the `NetworkDenied` notice, the build's words,
/// and ten conversations or more. The notices are the list's first
/// items, the no-reach notice first under the app bar, the session
/// notice under it; Tab reaches the session notice's action and the list
/// shows it whole with its ring; scrolling down, the session banner is
/// drawn whole before it leaves; Tab goes on to the first row, whole with
/// its ring; the list's end shows the last row whole; Shift+Tab from the
/// first row comes back to the session action, whole. Both directions.
/// Mutation (as run): the notices fixed whatever the room
/// (`chats-notices-scroll: false`) fails at "the session notice's action
/// whole", its ring (47, 524)-(341, 582) past the window's 560 px edge.
#[test]
fn case_6_at_200_percent_the_notices_on_chats_scroll_with_the_list() {
    use interweave_human_ui_model::{UiText, placeholder_en};
    let allow = placeholder_en::text(UiText::AllowNetwork);
    for rtl in [false, true] {
        let what = format!("rtl {rtl}");
        let view = chats_full(NARROW, SHORT, rtl, Some(28.0));
        let w = view.window();
        let row = least_row(w);
        build_notices(w, true, true);
        let d = chats_drawn(w);
        eprintln!(
            "case 6, 360 x 560 at 28 px, {what}: app bar ends at {}, room {} px, least row {row} \
             px ({} measured), notices {:?}",
            d.bar,
            w.get_chats_room(),
            w.get_chats_row_least(),
            d.cards.iter().map(|c| c.3 - c.1).collect::<Vec<_>>()
        );
        assert_eq!(d.cards.len(), 2, "{what}: both notices at the list's top");
        assert!(
            near(d.cards[0].1, d.bar),
            "{what}: the no-reach notice {:?} first under the app bar at {}",
            d.cards[0],
            d.bar
        );
        assert!(
            near(d.cards[1].1, d.cards[0].3),
            "{what}: the session notice {:?} under it",
            d.cards[1]
        );
        assert!(
            says(w, placeholder_en::text(UiText::NoReachNotice))
                && says(w, placeholder_en::text(UiText::NetworkDenied)),
            "{what}: the no-reach notice drawn before the session one"
        );

        tab_to(w, "no-reach-peers");
        press_tab(w);
        assert_eq!(
            w.get_focus_id(),
            "notice",
            "{what}: Tab to the session action"
        );
        assert_action_whole(
            w,
            allow,
            &format!("{what}: the session notice's action whole"),
        );

        // Down from the top by small steps: the session banner is drawn
        // whole in the list at one of them before it leaves.
        wheel(w, 10_000.0);
        let denied = placeholder_en::text(UiText::NetworkDenied);
        let mut whole_at = None;
        for step in 0..80 {
            let d = chats_drawn(w);
            let Some(m) = message_box_opt(w, denied) else {
                break;
            };
            let card = d
                .cards
                .iter()
                .copied()
                .find(|c| m.1 >= c.1 - 0.5 && m.3 <= c.3 + 0.5)
                .expect("the session banner round its message");
            if card.1 >= d.list.1 - 0.5 && card.3 <= d.list.3 + 0.5 {
                whole_at = Some(step * 10);
                break;
            }
            wheel(w, -10.0);
        }
        eprintln!("case 6, {what}: the session banner whole {whole_at:?} px from the top");
        assert!(
            whole_at.is_some(),
            "{what}: the session banner drawn whole once as the list scrolls"
        );

        wheel(w, 10_000.0);
        tab_to(w, "notice");
        press_tab(w);
        assert_first_row_focused(w, &format!("{what}: Tab from the session action"));

        assert_last_row_whole_at_the_end(w, &what);

        wheel(w, 100_000.0);
        tab_to(w, "notice");
        press_tab(w);
        press_backtab(w);
        assert_eq!(
            w.get_focus_id(),
            "notice",
            "{what}: Shift+Tab to the session action"
        );
        assert_action_whole(w, allow, &format!("{what}: back on the session action"));
        assert!(
            w.get_chats_notices_scroll(),
            "{what}: and the window says they scroll"
        );
        common::default_font(w.window(), None);
    }
}

/// Acceptance 28, case 6, the Chats check at 14 px: the same notices and
/// conversations, the notices fixed under the app bar while the list
/// scrolls to its end, and the last row whole under them. Mutation (as
/// run): the notices scrolling whatever the room
/// (`chats-notices-scroll: true`) fails at "the notices stay under the
/// app bar".
#[test]
fn case_6_at_100_percent_the_notices_on_chats_stay_fixed() {
    for rtl in [false, true] {
        let what = format!("rtl {rtl}");
        let view = chats_full(NARROW, SHORT, rtl, Some(common::PHONE_DEFAULT_FONT_PX));
        let w = view.window();
        build_notices(w, true, true);
        let top = chats_drawn(w);
        eprintln!(
            "case 6, 360 x 560 at 14 px, {what}: room {} px, least row {} px, notices {:?}",
            w.get_chats_room(),
            w.get_chats_row_least(),
            top.cards.iter().map(|c| c.3 - c.1).collect::<Vec<_>>()
        );
        assert_eq!(top.cards.len(), 2, "control: {what}, both notices");
        let rows_before = rows_drawn(w);
        wheel(w, -100_000.0);
        let end = chats_drawn(w);
        assert!(
            chats_scrolled(w) > 0.0,
            "control: {what}, the list scrolled"
        );
        assert_eq!(
            end.cards, top.cards,
            "{what}: the notices stay under the app bar"
        );
        assert!(near(end.cards[0].1, end.bar), "{what}: right under it");
        assert_ne!(
            rows_drawn(w),
            rows_before,
            "control: {what}, the rows moved"
        );
        let row = assert_last_row_whole_at_the_end(w, &what);
        assert!(
            row.1 >= end.cards[1].3 - 0.5,
            "{what}: the last row {row:?} under the notices {:?}",
            end.cards
        );
        assert!(
            !w.get_chats_notices_scroll(),
            "{what}: and the window says they are fixed"
        );
        common::default_font(w.window(), None);
    }
}

/// Acceptance 28, case 6, the banner measured twice at 28 px: with both
/// notices shown, scrolling with the list at its top, then with the
/// other taken away, fixed: the same width, x position and height, and
/// the room each leaves alone reported (253 px and 186 px in REPLY
/// 01a2d309, on this host's fonts). Mutations (as run): the notices drawn
/// inside the list column's 5 px padding while they scroll alone (`x`
/// and `width` following `chats-notices-scroll`) is refused by the Slint
/// compiler as a binding loop through `chats-room`, the loop android-look
/// §6 names; drawn there in both ways (`x: 5px`, `width: parent.width -
/// 10px`), it fails at "12 px from each side", the card at 17 px.
#[test]
fn case_6_a_banner_is_as_wide_and_as_tall_in_either_way() {
    for rtl in [false, true] {
        for (which, alone) in [("no-reach", (true, false)), ("session", (false, true))] {
            let what = format!("rtl {rtl}, the {which} notice");
            let view = chats_full(NARROW, SHORT, rtl, Some(28.0));
            let w = view.window();
            build_notices(w, true, true);
            assert!(
                w.get_chats_notices_scroll(),
                "control: {what}, scrolling with both"
            );
            let both = chats_drawn(w).cards;
            let scrolled = if which == "no-reach" {
                both[0]
            } else {
                both[1]
            };
            build_notices(w, alone.0, alone.1);
            eprintln!(
                "case 6, {what} alone at 28 px: {} px left for the list",
                w.get_chats_room()
            );
            if w.get_chats_notices_scroll() {
                // In CI's DejaVu Sans the session notice alone leaves less
                // than a row at 560 px; a taller window fixes it, the
                // banner's width the same.
                common::set_size(w, NARROW, 900.0);
                settle();
                eprintln!(
                    "case 6, {what} alone: fixed only at 360 x 900, {} px left",
                    w.get_chats_room()
                );
            }
            assert!(!w.get_chats_notices_scroll(), "{what}: alone, fixed");
            let fixed = chats_drawn(w).cards;
            assert_eq!(fixed.len(), 1, "control: {what}, alone");
            assert!(
                near(scrolled.0, fixed[0].0)
                    && near(scrolled.2, fixed[0].2)
                    && near(scrolled.3 - scrolled.1, fixed[0].3 - fixed[0].1),
                "{what}: the same box, scrolling {scrolled:?} and fixed {:?}",
                fixed[0]
            );
            assert!(
                near(fixed[0].0, 12.0) && near(fixed[0].2, NARROW - 12.0),
                "{what}: 12 px from each side, {:?}",
                fixed[0]
            );
            common::default_font(w.window(), None);
        }
    }
}

/// Acceptance 28, case 6, the landscape check: 915 x 411, the no-reach
/// notice in the 280 px list pane and none in the right-hand pane, ten
/// conversations or more. At 14 px the notice stays fixed while the list
/// scrolls to its end; at 28 px Tab to its action scrolls the list so the
/// action is whole with its ring, every line of its message is drawn at
/// some position as the list scrolls down from its top, and Tab from the
/// action reaches the first row, whole with its ring. Mutations (as run):
/// `chats-notices-scroll: false` fails at 28 px at "the action whole",
/// its ring to 420 px in the 411 px window; `true` fails at 14 px at "the
/// notice stays".
#[test]
fn case_6_a_landscape_window_scrolls_its_list_panes_notice_at_200_percent() {
    use interweave_human_ui_model::{UiText, placeholder_en};
    let peers = placeholder_en::text(UiText::PeersTitle);
    for rtl in [false, true] {
        let what = format!("915 x 411, rtl {rtl}");
        let view = chats_full(915.0, 411.0, rtl, Some(common::PHONE_DEFAULT_FONT_PX));
        let w = view.window();
        build_notices(w, true, false);
        let top = chats_drawn(w);
        assert_eq!(top.cards.len(), 1, "control: {what}, the no-reach notice");
        eprintln!(
            "case 6, {what} at 14 px: room {} px, notice {} px",
            w.get_chats_room(),
            top.cards[0].3 - top.cards[0].1
        );
        assert!(
            top.cards[0].2 - top.cards[0].0 <= 280.0 - 24.0 + 0.5,
            "control: {what}, in the list pane {:?}",
            top.cards[0]
        );
        wheel(w, -100_000.0);
        assert!(
            chats_scrolled(w) > 0.0,
            "control: {what}, 14 px, the list scrolled"
        );
        assert_eq!(
            chats_drawn(w).cards,
            top.cards,
            "{what}, 14 px: the notice stays"
        );
        assert!(
            !w.get_chats_notices_scroll(),
            "{what}, 14 px: and the window says it is fixed"
        );

        common::default_font(w.window(), Some(28.0));
        settle();
        wheel(w, 100_000.0);
        let at_top = chats_drawn(w);
        eprintln!(
            "case 6, {what} at 28 px: room {} px, notice {} px, least row {} px",
            w.get_chats_room(),
            at_top.cards[0].3 - at_top.cards[0].1,
            w.get_chats_row_least()
        );
        tab_to(w, "no-reach-peers");
        assert_action_whole(w, peers, &format!("{what}, 28 px: the action whole"));

        // Every line of the message drawn at some scroll position: the
        // parts of its box inside the list, gathered from the top down,
        // cover it.
        wheel(w, 100_000.0);
        let message = message_box(w, placeholder_en::text(UiText::NoReachNotice));
        let (mut seen_to, mut moved) = (message.1, 0.0);
        for _ in 0..200 {
            let list = chats_drawn(w).list;
            if let Some(m) = message_box_opt(w, placeholder_en::text(UiText::NoReachNotice)) {
                if m.1.max(list.1) <= seen_to + 0.5 {
                    seen_to = seen_to.max(m.3.min(list.3));
                }
            } else {
                break;
            }
            if seen_to >= message.3 - 0.5 {
                break;
            }
            wheel(w, -10.0);
            moved += 10.0;
        }
        assert!(
            seen_to >= message.3 - 0.5,
            "{what}, 28 px: the message {message:?} drawn to {seen_to}, scrolled {moved} px"
        );

        wheel(w, 100_000.0);
        tab_to(w, "no-reach-peers");
        press_tab(w);
        assert_first_row_focused(w, &format!("{what}, 28 px: Tab from the action"));
        assert!(
            w.get_chats_notices_scroll(),
            "{what}, 28 px: and the window says it scrolls"
        );
        common::default_font(w.window(), None);
    }
}

/// The Text whose label says `said`, if drawn.
fn message_box_opt(w: &interweave_human_ui_slint::AppWindow, said: &str) -> Option<Box4> {
    ElementQuery::from_root(w)
        .find_all()
        .into_iter()
        .find(|e| {
            e.type_name().as_deref() == Some("Text")
                && e.accessible_label().is_some_and(|l| l.contains(said))
        })
        .map(|e| box_of(&e))
}

/// Scroll the Chats list to its end: the last row in the list's order is
/// the lowest drawn, whole inside the list. Its box.
fn assert_last_row_whole_at_the_end(w: &interweave_human_ui_slint::AppWindow, what: &str) -> Box4 {
    use slint::Model as _;
    wheel(w, -100_000.0);
    let rows = w.get_conversations();
    let last = rows
        .row_data(rows.row_count() - 1)
        .expect("the last row")
        .title;
    let d = chats_drawn(w);
    let (label, end) = rows_drawn(w)
        .pop()
        .unwrap_or_else(|| panic!("{what}: a row drawn at the list's end"));
    assert!(
        label.contains(last.as_str()),
        "{what}: the lowest row drawn {label:?} is the last, {last:?}"
    );
    assert!(
        end.1 >= d.list.1 - 0.5 && end.3 <= d.list.3 + 0.5,
        "{what}: the last row {end:?} whole in {:?}",
        d.list
    );
    end
}

fn message_box(w: &interweave_human_ui_slint::AppWindow, said: &str) -> Box4 {
    message_box_opt(w, said).unwrap_or_else(|| panic!("the message {said:?}"))
}

/// The room test's row is a drawn row: `chats-row-least`, laid out as a
/// row's summary is, is the least Chats row drawn, at 14 px and at 28 px,
/// in both directions. Mutation (as run): the measure's bottom padding
/// 0px fails at 28 px, "drawn 89, measured 81" (at 14 px both are the
/// 72 px least).
#[test]
fn a_chats_rows_least_height_is_a_drawn_rows() {
    for rtl in [false, true] {
        for px in TEXT_SIZES {
            let view = chats_full(NARROW, SHORT, rtl, px);
            let w = view.window();
            let drawn = least_row(w);
            eprintln!(
                "Chats row at {px:?}, rtl {rtl}: least drawn {drawn} px, measured {} px",
                w.get_chats_row_least()
            );
            assert!(
                near(drawn, w.get_chats_row_least()),
                "rtl {rtl}, {px:?}: drawn {drawn}, measured {}",
                w.get_chats_row_least()
            );
            common::default_font(w.window(), None);
        }
    }
}

/// A drawn notice: its card, and its action's accessible label, box and
/// label box, if one was found.
type DrawnNotice = (Box4, Option<(String, Box4, Option<Box4>)>);

/// Every notice card drawn, with its action's box (the button labelled
/// exactly as one of `actions`) and that action's label box.
fn drawn_notices(w: &interweave_human_ui_slint::AppWindow, actions: &[&str]) -> Vec<DrawnNotice> {
    let all = ElementQuery::from_root(w).find_all();
    let inside = |b: Box4, of: Box4| {
        b.0 >= of.0 - 0.5 && b.1 >= of.1 - 0.5 && b.2 <= of.2 + 0.5 && b.3 <= of.3 + 0.5
    };
    all.iter()
        .filter(|e| e.type_name().as_deref() == Some("NoticeCard"))
        .filter(|e| e.computed_opacity() > 0.0 && e.size().width > 0.0)
        .map(|card| {
            let c = box_of(card);
            let action = all
                .iter()
                .filter(|e| {
                    e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button)
                })
                .filter_map(|e| {
                    let said = e.accessible_label()?.to_string();
                    actions.contains(&said.as_str()).then(|| (said, box_of(e)))
                })
                .find(|(_, a)| a.0 < c.2 && c.0 < a.2 && a.1 < c.3 && c.1 < a.3)
                .map(|(said, a)| {
                    let label = all
                        .iter()
                        .filter(|e| e.type_name().as_deref() == Some("Text"))
                        .map(box_of)
                        .find(|b| inside(*b, a) && b.2 > b.0);
                    (said, a, label)
                });
            (c, action)
        })
        .collect()
}

/// Whether each notice and its action is drawn whole: the card inside the
/// window, the action inside its card, the label inside its action.
fn whole(notices: &[DrawnNotice], window: Box4) -> Vec<String> {
    let inside = |b: Box4, of: Box4| {
        b.0 >= of.0 - 0.5 && b.1 >= of.1 - 0.5 && b.2 <= of.2 + 0.5 && b.3 <= of.3 + 0.5
    };
    notices
        .iter()
        .map(|(card, action)| match action {
            Some((said, a, label)) => format!(
                "card {card:?} in window {}; action {said:?} {a:?} in card {}; label {label:?} in action {}",
                inside(*card, window),
                inside(*a, *card),
                label.is_some_and(|l| inside(l, *a))
            ),
            None => format!("card {card:?} in window {}, no action found", inside(*card, window)),
        })
        .collect()
}

/// For the ux designer (android-look §6 (notices), acceptance 28, case 6's
/// figures, beside the `case_6_*` tests that hold its passes): with the
/// build's strings (`NoReachNotice` and `PeersTitle`, `NetworkDenied` and
/// `AllowNetwork`), the room the notices leave the Chats list for a row
/// (`chats-room`) and whether they scroll with it
/// (a) at 28 px on 360 x 560 under each notice alone, (b) there with both,
/// and whether each notice and its action is drawn whole, and (c) in a
/// landscape window of 915 x 411, its list pane 280 px, at 14 px and at
/// 28 px with both notices (the session notice then stands in the
/// right-hand pane). It prints the figures, run with `--nocapture`, and
/// asserts only that what it measures is shown.
#[test]
fn notice_room_on_chats_is_reported() {
    use interweave_human_ui_model::{UiText, placeholder_en};
    let text = placeholder_en::text;
    let actions = [text(UiText::PeersTitle), text(UiText::AllowNetwork)];
    let set = |w: &interweave_human_ui_slint::AppWindow, no_reach: bool, session: bool| {
        w.set_no_reach_text(s(text(UiText::NoReachNotice)));
        w.set_peers_title(s(text(UiText::PeersTitle)));
        w.set_no_reach_shown(no_reach);
        w.set_has_notice(session);
        w.set_has_session_notice(session);
        w.set_notice(s(text(UiText::NetworkDenied)));
        w.set_has_notice_action(session);
        w.set_notice_action(s(text(UiText::AllowNetwork)));
        settle();
    };
    let list = |w: &interweave_human_ui_slint::AppWindow| {
        ElementQuery::from_root(w)
            .find_all()
            .into_iter()
            .find(|e| e.id().is_some_and(|i| i.ends_with("::chats-flick")))
            .map(|e| box_of(&e))
            .expect("the Chats list")
    };
    for rtl in [false, true] {
        for (which, no_reach, session) in [
            ("(a) no-reach alone", true, false),
            ("(a) session notice alone", false, true),
            ("(b) both", true, true),
        ] {
            let view = chats_at(NARROW, rtl);
            let w = view.window();
            text_size(w, Some(28.0), NARROW);
            set(w, no_reach, session);
            let notices = drawn_notices(w, &actions);
            assert_eq!(
                notices.len(),
                usize::from(no_reach) + usize::from(session),
                "control: {which}, the notices shown"
            );
            let l = list(w);
            eprintln!(
                "{which}, 360 x 560 at 28 px, rtl {rtl}: list {l:?}, {} px left for a row, \
                 scrolling {}; notices {:?} px tall",
                w.get_chats_room(),
                w.get_chats_notices_scroll(),
                notices.iter().map(|(c, _)| c.3 - c.1).collect::<Vec<_>>()
            );
            for line in whole(&notices, (0.0, 0.0, NARROW, SHORT)) {
                eprintln!("    {line}");
            }
            common::default_font(w.window(), None);
        }
        for px in TEXT_SIZES {
            let view = chats_at(915.0, rtl);
            let w = view.window();
            common::set_size(w, 915.0, 411.0);
            common::default_font(w.window(), px);
            settle();
            set(w, true, true);
            let notices = drawn_notices(w, &actions);
            assert_eq!(
                notices.len(),
                2,
                "control: (c) at {px:?}, both notices shown"
            );
            let l = list(w);
            eprintln!(
                "(c) both, 915 x 411 at {px:?}, rtl {rtl}: list {l:?} ({} px wide), {} px left for \
                 a row, scrolling {}; notices {:?}",
                l.2 - l.0,
                w.get_chats_room(),
                w.get_chats_notices_scroll(),
                notices
                    .iter()
                    .map(|(c, a)| (c.2 - c.0, c.3 - c.1, a.as_ref().map(|a| a.0.clone())))
                    .collect::<Vec<_>>()
            );
            for line in whole(&notices, (0.0, 0.0, 915.0, 411.0)) {
                eprintln!("    {line}");
            }
            common::default_font(w.window(), None);
        }
    }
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

// ---- Acceptance 28's focus table, the Chats rows ----
//
// A change that takes the room across the test (one Chats row with its
// ring's reach above and below) changes only the way the notices are
// drawn: focus stays, its ring drawn or not as it was, the control that
// holds it in view, and with none held in the list or its notices the
// list shows its top (android-look §6 (notices)). The notices come from
// the model here, as the root's renders draw them. Not here: the rows a
// person's check with Orca, or the Pixel run, holds (the table's last
// column).

/// A model for the table's Chats rows: its session ready, so no session
/// notice shows unless a case makes one; `MANY` conversations more than
/// none; and with `no_reach`, both lists read and empty, so Chats shows
/// the no-reach notice.
fn table_model(no_reach: bool) -> UiModel {
    use interweave_human_client_api::{AddressList, ClientEvent, SessionState, TrustList};
    let mut model = UiModel::new();
    model.client_event(ClientEvent::Session(SessionState::Ready {
        endpoint: Some(human()),
    }));
    if no_reach {
        let _ = model.trust_settings_mut().opened();
        model.trust_settings_mut().read(Ok(TrustList {
            local_peer: Some(peer(P)),
            allowed: Vec::new(),
        }));
        let _ = model.read_addresses();
        model.addresses_read(Ok(AddressList::default()));
        assert!(model.no_reach(), "control: the no-reach notice wanted");
    }
    for (n, p) in many_peers().iter().enumerate() {
        model.received(received(
            100 + i64::try_from(n).expect("small"),
            p.as_str(),
            &format!("message {n:02}"),
        ));
    }
    model
}

/// Chats drawn from `model` on a window 360 px wide and `height` tall, at
/// 28 px.
fn table_view(rtl: bool, height: f32, model: &UiModel) -> View {
    let mut view = view(NARROW, rtl);
    view.render(model);
    common::set_size(view.window(), NARROW, height);
    common::default_font(view.window().window(), Some(28.0));
    settle();
    view
}

fn redraw(view: &mut View, model: &UiModel) {
    view.render(model);
    settle();
}

/// P-up as the unlock note's cases start: user presence configured, a
/// background-compatible record in force, Storage.
fn p_up() -> interweave_human_ui_model::UnlockFacts {
    use interweave_human_ui_model::{KeyUnlock, ResealLeft, UnlockFacts, UnlockReason};
    UnlockFacts {
        in_force: KeyUnlock::BackgroundCompatible,
        configured: Some(KeyUnlock::UserPresence),
        pending: Some(ResealLeft::Failed(UnlockReason::Storage)),
        restart_needs_unlock: Some(false),
    }
}

/// One of the three changes the table walks, each made and then undone:
/// the text size 28 -> 14 -> 28, the window's height 560 -> 900 -> 560,
/// the `NetworkDenied` notice taken away and shown again. Each half takes
/// the room across the test, which `step` checks: fixed after the first,
/// scrolling after the second.
#[derive(Clone, Copy, Debug)]
enum Change {
    TextSize,
    Height,
    Notice,
}

const CHANGES: [Change; 3] = [Change::TextSize, Change::Height, Change::Notice];

/// Make half `half` (0 or 1) of `change`.
fn step(view: &mut View, model: &mut UiModel, change: Change, half: usize, what: &str) {
    match (change, half) {
        (Change::TextSize, 0) => common::default_font(view.window().window(), Some(14.0)),
        (Change::TextSize, _) => common::default_font(view.window().window(), Some(28.0)),
        (Change::Height, 0) => common::set_size(view.window(), NARROW, 900.0),
        (Change::Height, _) => common::set_size(view.window(), NARROW, SHORT),
        (Change::Notice, 0) => {
            model.network_access(true);
            view.render(model);
        }
        (Change::Notice, _) => {
            model.network_access(false);
            view.render(model);
        }
    }
    settle();
    assert_eq!(
        view.window().get_chats_notices_scroll(),
        half == 1,
        "control: {what}, {change:?} half {half} takes the room across the test (room {})",
        view.window().get_chats_room()
    );
}

/// Chats at 28 px on 360 x 560 with the no-reach and `NetworkDenied`
/// notices, scrolling with the list.
fn both_notices(rtl: bool) -> (View, UiModel) {
    let mut model = table_model(true);
    model.network_access(false);
    let view = table_view(rtl, SHORT, &model);
    assert!(
        view.window().get_chats_notices_scroll(),
        "control: rtl {rtl}, the notices scroll"
    );
    (view, model)
}

/// Acceptance 28's focus table, its Chats rows with the ring drawn: the
/// session notice's action across the text size, and the same action
/// across the window's height, then the no-reach notice's action across
/// the session notice taken away and shown again: focus on the action,
/// its ring drawn whole and in view, at each; before each change back to
/// scrolling the rows are scrolled to the list's end under the fixed
/// notices, so the notices' move to the list's top takes the action out
/// of view unless the list follows it. Mutations (as run): `take-way`
/// not bumping `way-seq` fails the text size row going back to 28 px at
/// "a ring", the action scrolled away; the no-reach notice drawn twice,
/// one `if` per way, is refused by the Slint compiler as a binding loop
/// (the way reads the notices' height, which the `if`s then follow).
#[test]
fn chats_notices_keep_focus_and_its_ring_in_view_as_the_way_changes() {
    use interweave_human_ui_model::{UiText, placeholder_en};
    for rtl in [false, true] {
        for change in CHANGES {
            let (key, label) = match change {
                Change::Notice => ("no-reach-peers", placeholder_en::text(UiText::PeersTitle)),
                _ => ("notice", placeholder_en::text(UiText::AllowNetwork)),
            };
            let what = format!("rtl {rtl}, {change:?}, {key}");
            let (mut view, mut model) = both_notices(rtl);
            tab_to(view.window(), key);
            assert_action_whole(view.window(), label, &format!("{what}: control"));
            for half in [0, 1] {
                if half == 1 {
                    // Fixed, the rows scrolled to the list's end under the
                    // notices, the action in view: as the notices go back to
                    // the list's top, the list follows the action there.
                    wheel(view.window(), -100_000.0);
                    assert!(
                        chats_scrolled(view.window()) > 100.0,
                        "control: {what}, the list scrolled under the fixed notices"
                    );
                    assert_action_whole(
                        view.window(),
                        label,
                        &format!("{what}: control, scrolled"),
                    );
                }
                step(&mut view, &mut model, change, half, &what);
                let w = view.window();
                assert_eq!(w.get_focus_id(), key, "{what}, half {half}: focus kept");
                assert_action_whole(w, label, &format!("{what}, half {half}"));
            }
            common::default_font(view.window().window(), None);
        }
    }
}

/// The table's row for the same three changes with no ring drawn: Tab to
/// the no-reach notice's action, then a pointer press on the Chats
/// heading, which takes no focus and ends keyboard mode; across each
/// change focus stays on the action and no ring appears.
#[test]
fn chats_notices_move_no_focus_and_draw_no_ring_after_a_press() {
    for rtl in [false, true] {
        for change in CHANGES {
            let what = format!("rtl {rtl}, {change:?}");
            let (mut view, mut model) = both_notices(rtl);
            tab_to(view.window(), "no-reach-peers");
            let heading = ElementHandle::find_by_accessible_label(
                view.window(),
                view.window().get_conversations_heading().as_str(),
            )
            .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Text))
            .expect("the Chats heading");
            common::tap(view.window().window(), &heading);
            settle();
            assert_eq!(
                view.window().get_focus_id(),
                "no-reach-peers",
                "control: {what}, the press moved no focus"
            );
            assert!(
                common::shown_ring(view.window()).is_none(),
                "control: {what}, the press hid the ring"
            );
            for half in [0, 1] {
                step(&mut view, &mut model, change, half, &what);
                let w = view.window();
                assert_eq!(
                    w.get_focus_id(),
                    "no-reach-peers",
                    "{what}, half {half}: focus"
                );
                assert!(
                    common::shown_ring(w).is_none(),
                    "{what}, half {half}: no ring"
                );
            }
            common::default_font(view.window().window(), None);
        }
    }
}

/// The table's row for the same three changes with no control in the
/// list or its notices holding focus, the list scrolled to its middle
/// first: focus does not move, and after each change the list shows its
/// top. Mutation (as run): `take-way` without its `content-y = 0px`
/// fails the text size row at 14 px, "the list at its top, scrolled
/// 148".
#[test]
fn chats_notices_bring_the_list_to_its_top_as_the_way_changes_with_no_focus_in_it() {
    for rtl in [false, true] {
        for change in CHANGES {
            let what = format!("rtl {rtl}, {change:?}");
            let (mut view, mut model) = both_notices(rtl);
            let before = view.window().get_focus_id();
            assert!(
                !before.starts_with("conversation:")
                    && !["no-reach-peers", "notice"].contains(&before.as_str()),
                "control: {what}, no focus in the list, {before:?}"
            );
            for half in [0, 1] {
                wheel(view.window(), -400.0);
                assert!(
                    chats_scrolled(view.window()) > 100.0,
                    "control: {what}, half {half}, the list in its middle"
                );
                step(&mut view, &mut model, change, half, &what);
                let w = view.window();
                assert_eq!(w.get_focus_id(), before, "{what}, half {half}: focus");
                assert!(
                    chats_scrolled(w).abs() < 0.5,
                    "{what}, half {half}: the list at its top, scrolled {}",
                    chats_scrolled(w)
                );
            }
            common::default_font(view.window().window(), None);
        }
    }
}

/// The locked notice's card drawn, by its message.
fn locked_card(w: &interweave_human_ui_slint::AppWindow) -> Option<Box4> {
    use interweave_human_ui_model::{UiText, placeholder_en};
    let m = message_box_opt(w, placeholder_en::text(UiText::AuthenticationNeeded))?;
    chats_drawn(w)
        .cards
        .into_iter()
        .find(|c| m.1 >= c.1 - 0.5 && m.3 <= c.3 + 0.5)
}

/// The window's height the table's locked-notice rows set by
/// measurement, at 28 px on a window 360 px wide: the locked notice alone
/// leaves less than one row with its ring's reach under the app bar, and
/// the notice with its ring's reach above and below fits there. Measured
/// on a window 900 px tall: the app bar's height, the notice's and the
/// least row's.
fn locked_height(rtl: bool) -> (f32, f32) {
    let mut model = table_model(false);
    model.authentication_needed(true);
    let view = table_view(rtl, 900.0, &model);
    let w = view.window();
    let (bar, card, row) = (
        chats_drawn(w).bar,
        locked_card(w).expect("the locked notice"),
        w.get_chats_row_least(),
    );
    let notice = card.3 - card.1;
    let height = (bar + notice + 2.0 * common::REACH + row / 2.0).round();
    common::default_font(w.window(), None);
    (height, notice)
}

/// The table's row "Chats with the locked notice already shown": at 28 px
/// in a window 360 px wide whose height is set by measurement
/// (`locked_height`), the locked notice alone scrolls with the list; the
/// list scrolled to its end with focus on its last row; a later cancelled
/// prompt makes the notice take focus (`focus_locked_notice`), taking
/// nothing across the test. Focus goes to its Unlock, the notice scrolled
/// into view with its action, whole, the ring whole. Mutation (as run):
/// `notice-room` showing nothing fails at "the notice drawn": the
/// toolkit's own reveal brings the action alone to the list's top edge,
/// its message above the view.
#[test]
fn a_notice_that_takes_focus_is_scrolled_into_view_with_its_ring() {
    for rtl in [false, true] {
        let (height, notice) = locked_height(rtl);
        let mut model = table_model(false);
        model.authentication_needed(true);
        let mut view = table_view(rtl, height, &model);
        let w = view.window();
        let what = format!("rtl {rtl}, 360 x {height}");
        eprintln!(
            "focus table, the locked notice: window 360 x {height}, notice {notice} px, room {} px, \
             least row {} px",
            w.get_chats_room(),
            w.get_chats_row_least()
        );
        assert!(
            w.get_chats_notices_scroll(),
            "control: {what}, the notice scrolls"
        );
        assert!(
            notice + 2.0 * common::REACH <= height - chats_drawn(w).bar,
            "control: {what}, the notice with its ring's reach fits under the bar"
        );
        // Focus on a row, the ring drawn, then the list to its end.
        tab_to_a_row(w);
        wheel(w, -100_000.0);
        assert!(
            locked_card(w).is_none(),
            "control: {what}, the notice scrolled away"
        );
        view.focus_locked_notice();
        redraw(&mut view, &model);
        let w = view.window();
        assert!(w.get_chats_notices_scroll(), "{what}: still scrolling");
        assert_eq!(
            w.get_focus_id(),
            "notice",
            "{what}: focus on the locked notice"
        );
        let card = locked_card(w).unwrap_or_else(|| panic!("{what}: the notice drawn"));
        let d = chats_drawn(w);
        assert!(
            card.1 >= d.list.1 - 0.5 && card.3 <= d.list.3 + 0.5,
            "{what}: the notice {card:?} whole in the list {:?}",
            d.list
        );
        assert_action_whole(
            w,
            w.get_notice_action().as_str(),
            &format!("{what}: Unlock"),
        );
        common::default_font(w.window(), None);
    }
}

/// Tab until a Chats row holds focus, its ring drawn: the one in the
/// list's middle, or the first past the notices.
fn tab_to_a_row(w: &interweave_human_ui_slint::AppWindow) -> String {
    use slint::Model as _;
    let rows = w.get_conversations();
    let middle = rows.row_data(rows.row_count() / 2).expect("a row").handle;
    let key = format!("conversation:{middle}");
    tab_to(w, &key);
    assert!(common::shown_ring(w).is_some(), "control: the row's ring");
    key
}

/// The table's row "The window of the row above": that window, no notice
/// on Chats, so the room holds a row; Tab to a row in the list's middle;
/// then the locked notice shows and takes focus, its showing taking the
/// room across the test. Focus goes to the notice's Unlock, not the row,
/// the notice scrolled into view with its action, whole, its ring whole.
/// Mutation (as run): the Chats session notice taking no focus while the
/// notices scroll (`focus-wanted` also asking `!chats-notices-scroll`)
/// fails at "focus on the locked notice, not conversation:7", the row
/// keeping it. `notice-room` showing nothing passes here: the change of
/// way and the toolkit's reveal bring the whole card in.
#[test]
fn a_notice_that_shows_and_takes_focus_across_the_test_takes_it_from_a_row() {
    for rtl in [false, true] {
        let (height, _) = locked_height(rtl);
        let mut model = table_model(false);
        let mut view = table_view(rtl, height, &model);
        let what = format!("rtl {rtl}, 360 x {height}");
        assert!(
            !view.window().get_chats_notices_scroll(),
            "control: {what}, no notice, room for a row"
        );
        let row = tab_to_a_row(view.window());
        model.authentication_needed(true);
        view.focus_locked_notice();
        redraw(&mut view, &model);
        let w = view.window();
        assert!(
            w.get_chats_notices_scroll(),
            "control: {what}, across the test"
        );
        assert_eq!(
            w.get_focus_id(),
            "notice",
            "{what}: focus on the locked notice, not {row}"
        );
        let card = locked_card(w).unwrap_or_else(|| panic!("{what}: the notice drawn"));
        let d = chats_drawn(w);
        assert!(
            card.1 >= d.list.1 - 0.5 && card.3 <= d.list.3 + 0.5,
            "{what}: the notice {card:?} whole in the list {:?}",
            d.list
        );
        assert_action_whole(
            w,
            w.get_notice_action().as_str(),
            &format!("{what}: Unlock"),
        );
        common::default_font(w.window(), None);
    }
}

/// Each row drawn whole in the list, by label: where it is on the screen.
fn rows_in_view(w: &interweave_human_ui_slint::AppWindow) -> Vec<(String, f32)> {
    let list = chats_drawn(w).list;
    rows_drawn(w)
        .into_iter()
        .filter(|(_, b)| b.1 >= list.1 - 0.5 && b.3 <= list.3 + 0.5)
        .map(|(l, b)| (l, b.1))
        .collect()
}

fn assert_rows_stay(before: &[(String, f32)], after: &[(String, f32)], what: &str) {
    assert!(!before.is_empty(), "control: {what}, rows in view");
    let labels = |rows: &[(String, f32)]| rows.iter().map(|(l, _)| l.clone()).collect::<Vec<_>>();
    assert_eq!(
        labels(before),
        labels(after),
        "{what}: the same rows in view"
    );
    for ((l, y0), (_, y1)) in before.iter().zip(after) {
        assert!(near(*y0, *y1), "{what}: {l:?} moved from {y0} to {y1}");
    }
}

/// The table's row "At 360 x 400": at 28 px the no-reach notice alone
/// scrolls with the list; the list scrolled to its end; then the P-up
/// notice, which takes no focus, appears where the session notice stands.
/// Focus does not move, and every row in view stays where it was on the
/// screen. Mutations (as run): the list sent to its top as the notices'
/// height changes (`changed notices-h` setting `content-y = 0px`) and
/// the change not followed (no `content-y` set there) each fail at "the
/// same rows in view".
#[test]
fn a_notice_that_takes_no_focus_moves_no_row_in_view_as_it_shows() {
    for rtl in [false, true] {
        let what = format!("rtl {rtl}, 360 x 400");
        let mut model = table_model(true);
        let mut view = table_view(rtl, 400.0, &model);
        let w = view.window();
        assert!(w.get_chats_notices_scroll(), "control: {what}, scrolling");
        eprintln!(
            "focus table, 360 x 400 at 28 px: room {} px with the no-reach notice alone, least \
             row {} px",
            w.get_chats_room(),
            w.get_chats_row_least()
        );
        wheel(w, -100_000.0);
        let (focus, before) = (w.get_focus_id(), rows_in_view(w));
        model.unlock_facts(Some(p_up()), 1, false);
        redraw(&mut view, &model);
        let w = view.window();
        assert!(
            w.get_unlock_notice_shown(),
            "control: {what}, the P-up notice"
        );
        assert_eq!(w.get_focus_id(), focus, "{what}: focus");
        assert_rows_stay(&before, &rows_in_view(w), &what);
        wheel(w, 100_000.0);
        assert_eq!(
            chats_drawn(w).cards.len(),
            2,
            "{what}: both notices at the top"
        );
        common::default_font(w.window(), None);
    }
}

/// The table's swap row: at 28 px in a window 360 px wide whose height is
/// set by measurement, the notices scroll with the list with the
/// no-reach and `NetworkDenied` notices, and with the no-reach and P-up
/// notices, and are fixed with the no-reach notice alone; the list
/// scrolled so the notices and a row are above the view, with more rows
/// below it than either notice is tall; nothing in the list focused; then
/// `NetworkDenied` clears and the P-up notice takes its place in one model
/// update. Focus does not move, each row in view stays where it was, and
/// the list is not at its top. Mutations (as run): the notices' whole
/// height taken from the scroll in place of the change
/// (`content-y - notices-h` for `rows-at - notices-h`) fails at "the
/// same rows in view"; the way taken at once in a change handler, not on
/// the turn after, so it is tested on the pass that has the new card
/// half made, fails at "not at its top"; the change not followed fails
/// at a row moved from 146 to 180 px, the P-up card 34 px taller than
/// `NetworkDenied`'s.
#[test]
fn a_notice_that_takes_the_place_of_one_that_clears_is_one_change() {
    for rtl in [false, true] {
        // Measured at 900 px tall: the app bar, each notice, the least row.
        let mut model = table_model(true);
        model.unlock_facts(Some(p_up()), 1, false);
        model.network_access(false);
        let mut view = table_view(rtl, 900.0, &model);
        let w = view.window();
        let cards = chats_drawn(w).cards;
        assert_eq!(
            cards.len(),
            2,
            "control: rtl {rtl}, no-reach and NetworkDenied"
        );
        let (bar, row) = (chats_drawn(w).bar, w.get_chats_row_least());
        let (no_reach, denied) = (cards[0].3 - cards[0].1, cards[1].3 - cards[1].1);
        model.network_access(true);
        redraw(&mut view, &model);
        let w = view.window();
        assert!(
            w.get_unlock_notice_shown(),
            "control: rtl {rtl}, the P-up notice"
        );
        let cards = chats_drawn(w).cards;
        let pup = cards[1].3 - cards[1].1;
        let height = (bar + no_reach + row + 2.0 * common::REACH + denied.min(pup) / 2.0).round();
        let what = format!("rtl {rtl}, 360 x {height}");
        eprintln!(
            "focus table, the swap: window 360 x {height}; no-reach {no_reach} px, NetworkDenied \
             {denied} px, P-up {pup} px, least row {row} px"
        );
        assert!(
            height - bar - no_reach >= row + 2.0 * common::REACH,
            "control: {what}, the no-reach notice alone fixed"
        );
        common::set_size(w, NARROW, height);
        settle();
        assert!(
            w.get_chats_notices_scroll(),
            "control: {what}, no-reach and P-up scroll"
        );
        model.network_access(false);
        redraw(&mut view, &model);
        let w = view.window();
        assert!(
            w.get_chats_notices_scroll() && !w.get_unlock_notice_shown(),
            "control: {what}, no-reach and NetworkDenied scroll"
        );
        // The notices and a row above the view, and below it more rows
        // than either notice is tall.
        wheel(w, -100_000.0);
        let end = chats_scrolled(w);
        wheel(w, 100_000.0);
        let down = no_reach + denied + row + 40.0;
        wheel(w, -down);
        assert!(
            near(chats_scrolled(w), down),
            "control: {what}, scrolled {down}"
        );
        assert!(
            end - down > denied.max(pup),
            "control: {what}, {} px of rows below the view",
            end - down
        );
        let focus = w.get_focus_id();
        assert!(
            !focus.starts_with("conversation:") && focus != "no-reach-peers",
            "control: {what}, no focus in the list, {focus:?}"
        );
        let before = rows_in_view(w);
        model.network_access(true);
        redraw(&mut view, &model);
        let w = view.window();
        assert!(
            w.get_unlock_notice_shown(),
            "control: {what}, the swap made"
        );
        assert_eq!(w.get_focus_id(), focus, "{what}: focus");
        assert!(chats_scrolled(w) > 0.5, "{what}: not at its top");
        assert_rows_stay(&before, &rows_in_view(w), &what);
        common::default_font(w.window(), None);
    }
}

/// The notices stand in the list's scroll: a drag that starts on a
/// notice's message, or on its action, scrolls the list like a drag on a
/// row, and the press on the action presses nothing. On the testing
/// backend's mouse, at 28 px with both notices scrolling.
#[test]
fn a_drag_on_a_notice_scrolls_the_list() {
    use interweave_human_ui_model::{UiText, placeholder_en};
    use slint::platform::{PointerEventButton, WindowEvent};
    for rtl in [false, true] {
        for on in ["message", "action"] {
            let what = format!("rtl {rtl}, from the {on}");
            let (mut view, mut model) = both_notices(rtl);
            let w = view.window();
            let start = if on == "message" {
                message_box(w, placeholder_en::text(UiText::NoReachNotice))
            } else {
                action_drawn(w, placeholder_en::text(UiText::PeersTitle)).0
            };
            let (x, y) = (
                f32::midpoint(start.0, start.2),
                f32::midpoint(start.1, start.3),
            );
            let button = PointerEventButton::Left;
            w.window().dispatch_event(WindowEvent::PointerPressed {
                position: slint::LogicalPosition::new(x, y),
                button,
            });
            for k in 1..=20u8 {
                i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
                w.window().dispatch_event(WindowEvent::PointerMoved {
                    position: slint::LogicalPosition::new(x, y - 10.0 * f32::from(k)),
                });
            }
            w.window().dispatch_event(WindowEvent::PointerReleased {
                position: slint::LogicalPosition::new(x, y - 200.0),
                button,
            });
            settle();
            eprintln!("a drag {what}: the list scrolled {} px", chats_scrolled(w));
            assert!(chats_scrolled(w) > 50.0, "{what}: the list scrolled");
            assert!(
                take(&mut view, &mut model).is_empty(),
                "{what}: the drag pressed nothing"
            );
            assert!(!view.window().get_peers_page(), "{what}: Peers not opened");
            common::default_font(view.window().window(), None);
        }
    }
}

/// Fixed, the notices stand over the rows the list scrolled under them:
/// a tap on a notice's message is no row's, and opens nothing. At 14 px
/// with both notices, the list scrolled so rows lie under them. Mutation
/// (as run): the notices' `TouchArea` taken off fails at "Chats still
/// shown", the conversation under the message opened.
#[test]
fn a_tap_on_a_fixed_notice_opens_no_row_under_it() {
    use interweave_human_ui_model::{UiText, placeholder_en};
    for rtl in [false, true] {
        let what = format!("rtl {rtl}");
        let mut model = table_model(true);
        model.network_access(false);
        let mut view = table_view(rtl, SHORT, &model);
        common::default_font(view.window().window(), Some(common::PHONE_DEFAULT_FONT_PX));
        settle();
        let w = view.window();
        assert!(!w.get_chats_notices_scroll(), "control: {what}, fixed");
        wheel(w, -300.0);
        assert!(
            chats_scrolled(w) > 200.0,
            "control: {what}, rows under the notices"
        );
        let at = ElementQuery::from_root(w)
            .find_all()
            .into_iter()
            .filter(|e| e.type_name().as_deref() == Some("Text"))
            .find(|e| {
                e.accessible_label()
                    .is_some_and(|l| l.contains(placeholder_en::text(UiText::NoReachNotice)))
            })
            .expect("the message");
        common::tap(w.window(), &at);
        settle();
        let intents = take(&mut view, &mut model);
        assert!(intents.is_empty(), "{what}: opened nothing, {intents:?}");
        assert!(view.window().get_list_shown(), "{what}: Chats still shown");
        common::default_font(view.window().window(), None);
    }
}
