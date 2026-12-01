// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! An identity switch through the model side over the real view
//! (`design/2026-10-21-contact-cards.md` §5.2 "Leaving with unsaved
//! changes" and §5.7.3; `design/2026-11-04-identities.md` §5.3, §5.4):
//! app-core's `ModelSide` driving ui-slint's `View` on Slint's testing
//! backend, two identities held, each with its own model, the person's
//! acts made as a screen reader makes them, by accessible label and
//! default action, on a wide window, where the switch stays beside the
//! second pane.
//!
//! What it does NOT prove: a facade or a store (the crossings a switch
//! sends are dropped), a real window or a platform's focus, a narrow
//! layout (where the switch is reached only from Chats), and a
//! notification's opening, which no desktop route makes.

#![allow(clippy::expect_used, clippy::panic)]

use i_slint_backend_testing::ElementHandle;
use interweave_human_app_core::{Crossing, ModelSide, Opener, Update};
use interweave_human_desktop::app::SlintSurface;
use interweave_human_ui_model::{
    ConversationKey, HeldIdentity, IdentityKey, IdentityState, IdentityView, OwnKey, RuntimeHost,
    UiText, placeholder_en,
};
use interweave_human_ui_slint::{CardsPage, View};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportIdentity};
use slint::{ComponentHandle as _, Model as _};

/// 2026-10-24 12:00 UTC.
const NOW: u64 = 1_792_843_200_000;
const P: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
const Q: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";
const R: &str = "12D3KooWAkJJFJbqnb5JovQcRRUpVTqX2o8v2P3tg9wHSpnZmYjp";

fn first() -> EndpointId {
    endpoint_id("human")
}

fn second() -> EndpointId {
    endpoint_id("second")
}

fn peer(s: &str) -> TransportIdentity {
    TransportIdentity::parse(s).expect("a PeerId")
}

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

struct NoLinks;

impl Opener for NoLinks {
    fn open(&mut self, _destination: &str) {}
    fn ask_network_access(&mut self) {}
    fn authenticate(&mut self) {}
}

fn held(e: &EndpointId, alias: &str, is_first: bool) -> HeldIdentity {
    HeldIdentity {
        key: IdentityKey::new(e.as_str()),
        card_name: None,
        alias: alias.to_owned(),
        state: IdentityState::Ready,
        is_first,
        is_default: is_first,
        unread: 0,
        not_sent: false,
    }
}

fn card(e: &EndpointId, name: &str, at: &str) -> IdentityView {
    IdentityView {
        endpoint: e.clone(),
        name: name.to_owned(),
        given: name.to_owned(),
        surname: None,
        has_photo: false,
        photo: None,
        key: OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        peer: Some(peer(at)),
    }
}

/// A message from `P`'s endpoint "theirs", arrived a minute before
/// [`NOW`], as row `n` of the receiving identity's own store: the same
/// peer writing to both identities is the same conversation key in both
/// models, and each store numbers its rows from its own start.
fn message(n: i64, said: &str) -> Update {
    message_from(P, n, said)
}

/// The same from `from`.
fn message_from(from: &str, n: i64, said: &str) -> Update {
    Update::Received(interweave_human_transport_client::Received {
        row: interweave_human_ui_model::RowId::from_stored(n),
        origin: interweave_human_transport_client::Origin::Direct {
            peer: peer(from),
            endpoint: endpoint_id("theirs"),
        },
        envelope: interweave_human_chat_protocol::HumanChatV2 {
            v: 2,
            kind: interweave_human_chat_protocol::MessageKind::Text,
            app_message_id: format!("{n:032x}"),
            text: said.to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: NOW - 60_000,
    })
}

type Side = ModelSide<SlintSurface, NoLinks>;

/// Two identities held, "Ada" (the first) in front and "Bruno" behind,
/// each with its own card and one conversation of its own with `P`.
fn two_held() -> Side {
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    view.set_clock(|| NOW, |_| 0);
    view.window().show().expect("shown");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1200.0, 1600.0));
    let mut side = ModelSide::new(SlintSurface(view), NoLinks);
    side.carries_pages(true);
    assert!(side.hold(&[first(), second()], &first()));
    side.held_changed(&[held(&first(), "Ada", true), held(&second(), "Bruno", false)])
        .expect("two held");
    assert!(side.apply_as(&first(), Update::IdentityShown(card(&first(), "Ada", Q))));
    assert!(side.apply_as(
        &second(),
        Update::IdentityShown(card(&second(), "Bruno", R))
    ));
    assert!(side.apply_as(&first(), message(10, "for ada")));
    assert!(side.apply_as(&second(), message(10, "for bruno")));
    pump(&mut side);
    side
}

/// One pump as the desktop's root runs it (`App::pump`): the identity
/// acts, the add acts, the change acts, the turn, the page behind the
/// front; then the view's timers. Three of them, as a person's act
/// wakes the root again until nothing is left.
fn pump(side: &mut Side) {
    for _ in 0..3 {
        side.take_identity_acts(|_: Crossing| {});
        let _ = side.take_add_acts();
        let _ = side.take_identity_change_acts();
        let _ = side.turn();
        side.page_turn(|_: Crossing| {});
        settle();
    }
}

fn settle() {
    for _ in 0..2 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(5));
        slint::platform::update_timers_and_animations();
    }
}

fn view(side: &Side) -> &View {
    &side.surface().0
}

fn window(side: &Side) -> &interweave_human_ui_slint::AppWindow {
    view(side).window()
}

fn announcement(e: &ElementHandle) -> bool {
    e.id()
        .is_some_and(|id| id.ends_with("announce-a") || id.ends_with("announce-b"))
}

fn labelled(side: &Side, label: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(window(side), label)
        .filter(|e| !announcement(e))
        .collect()
}

/// The first control labelled `label` activated, then a pump.
fn press(side: &mut Side, label: &str) {
    let found = labelled(side, label);
    assert!(!found.is_empty(), "a control labelled {label:?}");
    found[0].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    pump(side);
}

/// The last control labelled `label`: a menu's item after a page's title
/// of the same words.
fn press_last(side: &mut Side, label: &str) {
    let found = labelled(side, label);
    let last = found.last().expect("a control");
    last.invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    pump(side);
}

fn front_name(side: &Side) -> String {
    window(side).get_id_switch().name.to_string()
}

/// The switch pressed and the row named `name` chosen in the switcher.
fn switch_to(side: &mut Side, name: &str) {
    let switch = window(side).get_id_switch().accessible.to_string();
    press(side, &switch);
    assert!(window(side).get_id_switcher().open, "the switcher open");
    // By its place, as the row's default action calls it: Your
    // identities, open under the switcher, draws a row of the same name.
    let rows = window(side).get_id_switcher().rows;
    let at = (0..rows.row_count())
        .find(|&i| rows.row_data(i).is_some_and(|r| r.name == name))
        .expect("its row in the switcher");
    window(side).invoke_id_row_chosen(i32::try_from(at).expect("a place"));
    pump(side);
}

/// The page of `name`, the identity in front, opened from its row of
/// Your identities, its given name typed over: an unsaved change.
fn page_with_a_change(side: &mut Side, name: &str) {
    press(side, text(UiText::AppOptions));
    press(side, text(UiText::IdentitiesTitle));
    let rows = window(side).get_id_list().rows;
    let said = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .find(|r| r.name == name)
        .map(|r| r.name_said.to_string())
        .expect("its row");
    press(side, &said);
    assert_eq!(window(side).get_cards_page(), CardsPage::OwnCard);
    assert_eq!(window(side).get_own_given(), name, "its own card");
    window(side).set_own_given("Grace".into());
}

/// The titles of the conversation rows the list draws.
fn rows(side: &Side) -> Vec<String> {
    let rows = window(side).get_conversations();
    (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .map(|r| r.preview.to_string())
        .collect()
}

/// The one conversation of the identity in front opened from the list.
fn open_the_conversation(side: &mut Side) {
    let rows = window(side).get_conversations();
    assert_eq!(
        rows.row_count(),
        1,
        "one conversation: {:?}",
        self::rows(side)
    );
    let title = rows.row_data(0).expect("a row").title.to_string();
    press(side, &title);
}

/// The message rows the conversation pane draws, by their labels.
fn messages_drawn(side: &Side) -> Vec<String> {
    let rows = window(side).get_messages();
    (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .map(|r| r.label.to_string())
        .collect()
}

/// The key of the conversation with `from`'s endpoint "theirs".
fn key_with(from: &str) -> ConversationKey {
    ConversationKey::Direct {
        peer: peer(from),
        endpoint: Some(endpoint_id("theirs")),
    }
}

/// The draft `identity`'s own model holds for the conversation with
/// `from`.
fn draft_of(side: &Side, identity: &EndpointId, from: &str) -> String {
    let model = side.model_of(identity).expect("held");
    model.composer(&key_with(from)).draft
}

// ---- 1. The unsaved-edit guard across a switch (cards §5.2, §5.7.3) ----

/// A switch from the switcher while the page of the identity in front
/// holds an unsaved change asks `CardDiscardChanges` first: nothing
/// switches before the answer, the change stays in the field. Continue
/// editing closes the dialog with the switch not made and focus back on
/// the switch; asked again, Close without saving lets the switch go on:
/// Bruno in front, the page closed with its change. Mutations: the
/// model side passing no unsaved edit -- Bruno comes in front unasked;
/// the dialog's answer not reaching the model -- the switch never comes;
/// the view opening the dialog on every render the model holds the
/// switch, not once -- the switch's own render of the old front opens it
/// again under Bruno.
#[test]
fn a_switch_over_an_unsaved_page_asks_first_and_goes_on_on_close_without_saving() {
    let mut side = two_held();
    page_with_a_change(&mut side, "Ada");
    switch_to(&mut side, "Bruno");
    assert!(window(&side).get_own_discard_open(), "asked");
    assert_eq!(side.front(), Some(&first()), "nothing switched yet");
    assert_eq!(front_name(&side), "Ada");
    assert_eq!(window(&side).get_own_given(), "Grace", "kept meanwhile");

    press(&mut side, text(UiText::KeepEditing));
    assert!(!window(&side).get_own_discard_open());
    assert_eq!(side.front(), Some(&first()), "the switch not made");
    assert_eq!(window(&side).get_cards_page(), CardsPage::OwnCard);
    assert_eq!(window(&side).get_own_given(), "Grace", "nothing lost");
    assert_eq!(window(&side).get_focus_id(), "identity-switch");
    assert!(
        side.model().identities().switch_snackbar().is_none(),
        "no switch, so no snackbar"
    );

    switch_to(&mut side, "Bruno");
    assert!(window(&side).get_own_discard_open(), "asked again");
    press(&mut side, text(UiText::DiscardChanges));
    assert!(!window(&side).get_own_discard_open());
    assert_eq!(side.front(), Some(&second()), "the switch went on");
    assert_eq!(front_name(&side), "Bruno");
    assert_eq!(
        window(&side).get_cards_page(),
        CardsPage::Identities,
        "the page closed, Your identities under it staying"
    );
    assert!(side.model().identities().switch_snackbar().is_some());
    assert_eq!(window(&side).get_focus_id(), "identity-switch");
    assert!(
        side.model_of(&first())
            .is_some_and(|m| m.identities().identity_page().is_none()),
        "no page left open behind"
    );
}

/// The same for Switch back on the switch's snackbar (§5.7.3, act 2):
/// with Bruno's page holding a change, Switch back asks first, and
/// switches back only on Close without saving. Mutation: the model side
/// passing no unsaved edit -- Ada comes back unasked.
#[test]
fn switch_back_over_an_unsaved_page_asks_first() {
    let mut side = two_held();
    switch_to(&mut side, "Bruno");
    assert_eq!(side.front(), Some(&second()));
    page_with_a_change(&mut side, "Bruno");
    assert!(shows_switch_back(&side), "the snackbar is still up");
    press(&mut side, text(UiText::SwitchBack));
    assert!(window(&side).get_own_discard_open(), "asked");
    assert_eq!(side.front(), Some(&second()), "nothing switched yet");
    press(&mut side, text(UiText::DiscardChanges));
    assert_eq!(side.front(), Some(&first()), "switched back");
    assert_eq!(window(&side).get_cards_page(), CardsPage::Identities);
}

fn shows_switch_back(side: &Side) -> bool {
    !labelled(side, text(UiText::SwitchBack)).is_empty()
}

/// With no unsaved change the switch is made at once, nothing asked
/// (§5.2: "With no unsaved change, each of these ways of leaving acts at
/// once"). Mutation: asking whatever the editor holds.
#[test]
fn a_switch_over_an_unchanged_page_asks_nothing() {
    let mut side = two_held();
    page_with_a_change(&mut side, "Ada");
    window(&side).set_own_given("Ada".into());
    switch_to(&mut side, "Bruno");
    assert!(!window(&side).get_own_discard_open(), "nothing asked");
    assert_eq!(side.front(), Some(&second()));
}

// ---- 2. What the view holds of one identity at a switch ----------------

/// Cards §5.7.3 and identities §5.4: a conversation open beside the list
/// closes at a switch -- here the same peer's conversation is held by
/// both identities, under one key, its rows numbered alike by each
/// store -- so nothing of the old identity's is drawn under the new name;
/// opened under Bruno it draws Bruno's message, never Ada's; switching
/// back, Ada's shows what it showed. Mutations: `front_changed` not
/// forwarded to the view, or the conversation kept by it -- the pane
/// stays open across the switch; the previews kept -- Bruno's row reads
/// Ada's message, which has the same row id in her store.
#[test]
fn a_switch_closes_the_open_conversation_and_draws_none_of_the_old_rows() {
    let mut side = two_held();
    open_the_conversation(&mut side);
    assert_eq!(messages_drawn(&side).len(), 1);
    assert!(messages_drawn(&side)[0].contains("for ada"));
    switch_to(&mut side, "Bruno");
    assert_eq!(side.front(), Some(&second()));
    assert!(
        messages_drawn(&side).is_empty(),
        "{:?}",
        messages_drawn(&side)
    );
    assert_eq!(
        window(&side).get_header_title(),
        text(UiText::NoConversation),
        "no conversation open"
    );
    assert_eq!(rows(&side), ["for bruno"]);
    open_the_conversation(&mut side);
    let drawn = messages_drawn(&side);
    assert!(
        drawn.len() == 1 && drawn[0].contains("for bruno"),
        "{drawn:?}"
    );

    switch_to(&mut side, "Ada");
    assert_eq!(rows(&side), ["for ada"]);
    open_the_conversation(&mut side);
    let drawn = messages_drawn(&side);
    assert!(
        drawn.len() == 1 && drawn[0].contains("for ada"),
        "{drawn:?}"
    );
}

/// Identities §5.4: at the switch every row of the old identity leaves
/// the list at once, with no frame of the old rows under the new name --
/// a conversation only Ada holds is not drawn under Bruno, not even as a
/// row sliding out. Mutation: the view's last drawn list kept across
/// the switch -- Ada's row is drawn leaving under Bruno.
/// (Reduced motion is off on the testing backend, so a row would slide.)
#[test]
fn no_row_of_the_old_identity_is_drawn_under_the_new_one() {
    let mut side = two_held();
    assert!(side.apply_as(&first(), message_from(Q, 12, "only ada")));
    pump(&mut side);
    let mut before = rows(&side);
    before.sort();
    assert_eq!(before, ["for ada", "only ada"]);
    switch_to(&mut side, "Bruno");
    assert_eq!(side.front(), Some(&second()));
    assert_eq!(rows(&side), ["for bruno"], "at once");
    switch_to(&mut side, "Ada");
    assert_eq!(rows(&side).len(), 2, "both back: {:?}", rows(&side));
}

/// Cards §5.7.3: "a draft stays in its conversation's composer ... and
/// nothing of the old identity's is carried into the new one's screens".
/// A draft typed in a conversation only Ada holds is not in the
/// composer under Bruno, and no conversation of it reaches Bruno's model
/// or list; it is in Ada's composer again once she is back in front.
/// Mutations: the view's composer text not dropped as the conversation
/// closes -- Ada's draft stays in the field under Bruno; `front_changed`
/// not forwarded -- Ada's rows are drawn in Bruno's list.
#[test]
fn a_draft_stays_with_its_identity() {
    let mut side = two_held();
    assert!(side.apply_as(&first(), message_from(Q, 12, "only ada")));
    pump(&mut side);
    open_row_with(&mut side, "only ada");
    window(&side).set_draft("half a thought".into());
    window(&side).invoke_draft_edited("half a thought".into());
    pump(&mut side);
    assert_eq!(draft_of(&side, &first(), Q), "half a thought");
    switch_to(&mut side, "Bruno");
    assert_eq!(window(&side).get_draft(), "", "not under Bruno");
    assert_eq!(rows(&side), ["for bruno"], "nothing of Ada's in his list");
    let bruno = side.model_of(&second()).expect("held");
    assert!(
        bruno.conversations().iter().all(|s| s.key != key_with(Q)),
        "never in Bruno's model"
    );
    assert_eq!(draft_of(&side, &second(), Q), "");
    open_the_conversation(&mut side);
    assert_eq!(window(&side).get_draft(), "", "not in Bruno's conversation");

    switch_to(&mut side, "Ada");
    assert_eq!(
        draft_of(&side, &first(), Q),
        "half a thought",
        "kept as Ada's"
    );
    open_row_with(&mut side, "only ada");
    assert_eq!(window(&side).get_draft(), "half a thought", "Ada's again");
}

/// The conversation whose row previews `preview` opened from the list.
fn open_row_with(side: &mut Side, preview: &str) {
    let rows = window(side).get_conversations();
    let title = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .find(|r| r.preview == preview)
        .map(|r| r.title.to_string())
        .expect("its row");
    press(side, &title);
}

/// Cards §5.7.3 and identities §5.3: on a wide layout a switch closes
/// the pane's pages of one identity -- Contacts, Trust, Peers -- and
/// Your identities, which belongs to none, stays. Mutations:
/// `front_changed` not forwarded -- each page stays open under Bruno;
/// Trust and Peers left out of it -- Trust stays; Your identities closed
/// with the other card pages -- it goes.
#[test]
fn a_switch_closes_contacts_trust_and_peers_and_keeps_your_identities() {
    let mut side = two_held();
    press(&mut side, text(UiText::AppOptions));
    press(&mut side, text(UiText::ContactsTitle));
    assert_eq!(window(&side).get_cards_page(), CardsPage::Contacts);
    switch_to(&mut side, "Bruno");
    assert_eq!(side.front(), Some(&second()));
    assert_eq!(window(&side).get_cards_page(), CardsPage::None, "Contacts");

    press(&mut side, text(UiText::AppOptions));
    press(&mut side, text(UiText::TrustHeading));
    assert!(window(&side).get_trust_page());
    switch_to(&mut side, "Ada");
    assert_eq!(side.front(), Some(&first()));
    assert!(!window(&side).get_trust_page(), "Trust");

    press(&mut side, text(UiText::AppOptions));
    press_last(&mut side, text(UiText::PeersTitle));
    assert!(window(&side).get_peers_page());
    switch_to(&mut side, "Bruno");
    assert_eq!(side.front(), Some(&second()));
    assert!(!window(&side).get_peers_page(), "Peers");
    // Bruno's Trust, closed by the switch away, opens again.
    press(&mut side, text(UiText::AppOptions));
    press(&mut side, text(UiText::TrustHeading));
    assert!(window(&side).get_trust_page(), "Trust again");

    press(&mut side, text(UiText::AppOptions));
    press(&mut side, text(UiText::IdentitiesTitle));
    assert_eq!(window(&side).get_cards_page(), CardsPage::Identities);
    switch_to(&mut side, "Ada");
    assert_eq!(side.front(), Some(&first()));
    assert_eq!(
        window(&side).get_cards_page(),
        CardsPage::Identities,
        "Your identities stays"
    );
}
