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
        card_saved: false,
        alias: alias.to_owned(),
        state: IdentityState::Ready,
        is_first,
        is_default: is_first,
        unread: 0,
        not_sent: false,
        key_problem: None,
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
        person_saved: true,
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
    let mut side = new_side();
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

/// The model side over a wide window, no identity named yet.
fn new_side() -> Side {
    i_slint_backend_testing::init_no_event_loop();
    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    view.set_clock(|| NOW, |_| 0);
    view.window().show().expect("shown");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1200.0, 1600.0));
    let mut side = ModelSide::new(SlintSurface(view), NoLinks);
    side.carries_pages(true);
    side
}

fn third() -> EndpointId {
    endpoint_id("third")
}

/// Ada, Bruno and "Carol" held by the list, Ada in front; Carol with a
/// model of her own when `carol_has_model`, else one the list holds and
/// the model side was never named (added after the identities were
/// named).
fn three_held(carol_has_model: bool) -> Side {
    let mut side = new_side();
    let named = if carol_has_model {
        vec![first(), second(), third()]
    } else {
        vec![first(), second()]
    };
    assert!(side.hold(&named, &first()));
    side.held_changed(&[
        held(&first(), "Ada", true),
        held(&second(), "Bruno", false),
        held(&third(), "Carol", false),
    ])
    .expect("three held");
    assert!(side.apply_as(&first(), Update::IdentityShown(card(&first(), "Ada", Q))));
    assert!(side.apply_as(
        &second(),
        Update::IdentityShown(card(&second(), "Bruno", R))
    ));
    if carol_has_model {
        assert!(side.apply_as(&third(), Update::IdentityShown(card(&third(), "Carol", P))));
    }
    pump(&mut side);
    side
}

/// One pump as the desktop's root runs it (`App::pump`): the identity
/// acts, the add acts, the change acts, the turn, the page behind the
/// front; then the view's timers. Three of them, as a person's act
/// wakes the root again until nothing is left.
fn pump(side: &mut Side) {
    for _ in 0..3 {
        side.take_identity_acts(0, |_: Crossing| {});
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
    press_last(side, text(UiText::IdentitiesTitle));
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
/// the dialog's answer not reaching the model -- the switch never comes.
/// When the dialog opens and closes is the view's rule, tested in
/// ui-slint's `the_switch_dialog_is_open_while_the_model_holds_the_switch`.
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

/// Switch back over an unsaved page, then Continue editing (cards §5.2,
/// §5.7.3, acceptance 20): the snackbar closed when Switch back was
/// pressed and stays gone -- shown again it would offer the switch the
/// person just declined -- and focus goes to the switch, Switch back
/// being gone with its snackbar. Mutations, each seen to fail here:
/// `SwitchBack` leaving its snackbar up (the model's assert); Continue
/// editing on a held switch returning focus to `cards-title` instead of
/// `identity-switch`.
#[test]
fn switch_back_then_continue_editing_leaves_the_snackbar_gone_and_focus_on_the_switch() {
    let mut side = two_held();
    switch_to(&mut side, "Bruno");
    page_with_a_change(&mut side, "Bruno");
    assert!(shows_switch_back(&side), "the snackbar is up before");
    press(&mut side, text(UiText::SwitchBack));
    assert!(window(&side).get_own_discard_open(), "asked");

    press(&mut side, text(UiText::KeepEditing));
    assert!(!window(&side).get_own_discard_open());
    assert_eq!(side.front(), Some(&second()), "nothing switched");
    assert_eq!(window(&side).get_own_given(), "Grace", "nothing lost");
    assert!(
        side.model().identities().switch_snackbar().is_none(),
        "the model holds no snackbar"
    );
    assert!(!shows_switch_back(&side), "none drawn");
    assert_eq!(window(&side).get_focus_id(), "identity-switch");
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

/// Identities §5.3 and the trust settings' own rule: a switch away from
/// Trust drops the change waiting there in the old identity's model, as
/// every other way off the settings does, and one from Peers its add
/// page; neither is shown again when that identity is back in front.
/// Mutations: the view's leaving events not applied to the old model --
/// Ada's confirmation and Bruno's add page are still held behind.
#[test]
fn a_switch_drops_what_trust_and_peers_wait_on_in_the_old_identitys_model() {
    let mut side = two_held();
    press(&mut side, text(UiText::AppOptions));
    press_last(&mut side, text(UiText::TrustHeading));
    assert!(side.apply_as(
        &first(),
        Update::TrustRead(Ok(interweave_human_transport_client::TrustList::default()))
    ));
    pump(&mut side);
    window(&side).invoke_trust_entry_edited(R.into());
    window(&side).invoke_trust_add();
    pump(&mut side);
    assert!(
        side.model().trust_settings().pending().is_some(),
        "control: a change waits"
    );
    // The change waits in its confirmation dialog, over a scrim: the
    // switch beneath takes no press and no screen reader's action
    // (ui-slint's tests/covered.rs), so the switcher is opened by the
    // switch's own callback, as a press reaching it would.
    window(&side).invoke_id_switch_pressed();
    pump(&mut side);
    assert!(window(&side).get_id_switcher().open, "the switcher open");
    let rows = window(&side).get_id_switcher().rows;
    let at = (0..rows.row_count())
        .find(|&i| rows.row_data(i).is_some_and(|r| r.name == "Bruno"))
        .expect("its row in the switcher");
    window(&side).invoke_id_row_chosen(i32::try_from(at).expect("a place"));
    pump(&mut side);
    assert_eq!(side.front(), Some(&second()));
    assert_eq!(
        side.model_of(&first())
            .expect("held")
            .trust_settings()
            .pending(),
        None,
        "dropped with the page"
    );

    press(&mut side, text(UiText::AppOptions));
    press_last(&mut side, text(UiText::PeersTitle));
    window(&side).invoke_peers_open_add();
    pump(&mut side);
    assert!(side.model().peers().add_open(), "control: the add page");
    switch_to(&mut side, "Ada");
    assert_eq!(side.front(), Some(&first()));
    assert!(
        !side.model_of(&second()).expect("held").peers().add_open(),
        "closed with Peers"
    );
}

/// The card editor opened from a conversation's share sheet is the
/// front's own, not an identity's page, and can be open with two held;
/// a switch closes it as its Back does: the photo chosen and not saved
/// goes with it, in the old identity's model. Mutation: the switch
/// closing the editor in the view only -- Ada's model keeps the photo.
#[test]
fn a_switch_closes_the_card_editor_as_its_back_does() {
    let mut side = two_held();
    let asked = std::rc::Rc::new(std::cell::Cell::new(None));
    let seen = std::rc::Rc::clone(&asked);
    side.surface_mut().0.photo_picker_hook(move |pick| {
        if let interweave_human_ui_slint::PhotoPick::Open(request) = pick {
            seen.set(Some(request));
        }
    });
    open_the_conversation(&mut side);
    window(&side).invoke_share_open_card(false, "share-open-card".into());
    pump(&mut side);
    assert_eq!(window(&side).get_cards_page(), CardsPage::OwnCard);
    assert!(
        side.model().identities().identity_page().is_none(),
        "the editor, not a page"
    );
    window(&side).invoke_own_card_choose_photo();
    pump(&mut side);
    let request = asked.get().expect("the picker asked");
    view(&side).photo_picked(request, Some(vec![1, 2, 3]));
    pump(&mut side);
    assert!(
        side.model().own_photo().is_some(),
        "control: a photo chosen"
    );
    switch_to(&mut side, "Bruno");
    if window(&side).get_own_discard_open() {
        press(&mut side, text(UiText::DiscardChanges));
    }
    assert_eq!(side.front(), Some(&second()));
    assert!(
        side.model_of(&first()).expect("held").own_photo().is_none(),
        "the photo went with the editor"
    );
}

// ---- 3. A held switch no answer reached (cards §5.2) --------------------

/// The page holding the change closed under the dialog -- another
/// process of the profile removed the identity whose page it was -- so
/// the dialog closes with no answer: the held switch goes with it, and
/// the next switch over an unsaved change asks again. Mutation: the
/// model keeping the held switch when its page is gone, as f30b40161
/// did -- the dialog stays open, asking about a change no page holds.
#[test]
fn a_page_gone_under_the_dialog_drops_the_held_switch() {
    let mut side = three_held(true);
    page_with_a_change(&mut side, "Bruno");
    switch_to(&mut side, "Carol");
    assert!(window(&side).get_own_discard_open(), "asked");
    side.held_changed(&[held(&first(), "Ada", true), held(&third(), "Carol", false)])
        .expect("Bruno gone");
    pump(&mut side);
    assert!(!window(&side).get_own_discard_open(), "gone with the page");
    assert!(
        !side.model().identities().discard_asked(),
        "nothing held for no one to answer"
    );
    assert_eq!(side.front(), Some(&first()));

    page_with_a_change(&mut side, "Ada");
    switch_to(&mut side, "Carol");
    assert!(window(&side).get_own_discard_open(), "asked again");
    press(&mut side, text(UiText::DiscardChanges));
    assert_eq!(side.front(), Some(&third()));
}

/// Close without saving toward an identity the list holds and the model
/// side has no model for switches nothing, and holds nothing after: the
/// next switch over the unsaved change asks again. Mutation: the model
/// in front keeping the held switch the decided copy carried on -- it
/// is still held after the answer.
#[test]
fn close_without_saving_toward_an_identity_with_no_model_holds_nothing() {
    let mut side = three_held(false);
    page_with_a_change(&mut side, "Ada");
    switch_to(&mut side, "Carol");
    assert!(window(&side).get_own_discard_open(), "asked");
    press(&mut side, text(UiText::DiscardChanges));
    assert_eq!(side.front(), Some(&first()), "no model: nothing switched");
    assert!(!side.model().identities().discard_asked(), "nothing held");

    switch_to(&mut side, "Bruno");
    assert!(window(&side).get_own_discard_open(), "asked again");
    press(&mut side, text(UiText::DiscardChanges));
    assert_eq!(side.front(), Some(&second()));
}

/// The dialog's answer refused at the view's press bound never reaches
/// the model, which still holds the switch: the dialog opens again, and
/// the answer given then is taken. Mutation: the view opening the dialog
/// only as the model starts holding -- it never opens again.
#[test]
fn an_answer_refused_at_the_bound_asks_again() {
    let mut side = two_held();
    page_with_a_change(&mut side, "Ada");
    switch_to(&mut side, "Bruno");
    assert!(window(&side).get_own_discard_open(), "asked");
    for _ in 0..interweave_human_ui_slint::INPUT_CAP {
        window(&side).invoke_id_snack_closed(9_999);
    }
    let refused = view(&side).refused_identity_intents();
    labelled(&side, text(UiText::DiscardChanges))[0].invoke_accessible_default_action();
    assert_eq!(
        view(&side).refused_identity_intents(),
        refused + 1,
        "control: the answer refused"
    );
    assert!(!window(&side).get_own_discard_open(), "closed by the press");
    pump(&mut side);
    assert_eq!(side.front(), Some(&first()), "nothing switched");
    assert!(window(&side).get_own_discard_open(), "asked again");
    press(&mut side, text(UiText::DiscardChanges));
    assert_eq!(side.front(), Some(&second()));
}

/// What the person did under an identity that leaves before it is taken
/// -- another process removed the identity in front -- is not taken
/// against the identity that comes in front: a draft typed and sent
/// under Ada is neither sent nor kept as Bruno's. Mutation: the view's
/// queue kept across the change of front -- Bruno sends Ada's text.
#[test]
fn what_was_done_under_a_front_that_left_is_not_taken_as_the_next() {
    let mut side = two_held();
    open_the_conversation(&mut side);
    window(&side).set_draft("from ada".into());
    window(&side).invoke_draft_edited("from ada".into());
    window(&side).invoke_send();
    side.held_changed(&[held(&second(), "Bruno", true)])
        .expect("Ada gone");
    assert_eq!(side.front(), Some(&second()));
    let mut sent = Vec::new();
    for _ in 0..3 {
        side.take_identity_acts(0, |_: Crossing| {});
        sent.extend(side.turn());
        settle();
    }
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, interweave_human_app_core::Command::Send { .. })),
        "{sent:?}"
    );
    assert_eq!(draft_of(&side, &second(), P), "", "not Bruno's draft");
}
