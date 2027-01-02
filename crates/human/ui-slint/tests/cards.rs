// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Contact cards, drawn (plan section 29 step 4;
//! `design/2026-10-21-contact-cards.md`; `human-client-ui.md` section 13):
//! a proposal in its conversation, the Contacts list, a contact's page,
//! the own card and the share sheet, driven as a screen reader drives
//! them, by each control's accessible label and default action, with the
//! model given what the facade hands over. What the window shows and asks
//! is checked here; what the store and the facade do with an answer is
//! app-core's (`tests/cards.rs` there), and no platform's accessibility
//! tool reads this tree here.

#![allow(clippy::expect_used, clippy::panic)]

mod common;

use i_slint_backend_testing::ElementHandle;
use interweave_human_chat_protocol::{Card, CardPhoto, CardRoute, Classified, classify};
use interweave_human_core::RowId;
use interweave_human_ui_model::{
    CardOutcome, ContactRef, ContactView, ConversationKey, IdentityView, Intent, KeyView,
    OwnSaveEnd, Photo, PhotoEdit, Proposal, ProposalContext, RouteView, RuntimeHost, UiModel,
    UiText, fill, isolated, placeholder_en,
};
use interweave_human_ui_slint::{PhotoPick, PhotoRequest, View, ViewEvent};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{ChannelId, EndpointId, TransportIdentity};
use slint::{ComponentHandle as _, Model as _};

const P: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
const Q: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";
const R: &str = "12D3KooWAkJJFJbqnb5JovQcRRUpVTqX2o8v2P3tg9wHSpnZmYjp";
/// 2026-10-24 12:00 UTC.
const NOW: u64 = 1_792_843_200_000;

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

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

fn view() -> View {
    common::init_platform_once();
    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    view.set_clock(|| NOW, |_| 0);
    view.window().show().expect("shown");
    view
}

thread_local! {
    /// What the editor asked of the photo picker, in order, as
    /// [`record_picks`] hooks it.
    static PICKS: std::cell::RefCell<Vec<PhotoPick>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The platform's picker, as a root hooks it: each ask recorded.
fn record_picks(view: &mut View) {
    view.photo_picker_hook(|pick| PICKS.with(|p| p.borrow_mut().push(pick)));
}

/// What the editor asked of the picker so far.
fn picks() -> Vec<PhotoPick> {
    PICKS.with(|p| p.borrow().clone())
}

/// The request the picker was last opened for.
fn last_request() -> PhotoRequest {
    picks()
        .into_iter()
        .rev()
        .find_map(|pick| match pick {
            PhotoPick::Open(request) => Some(request),
            PhotoPick::Abandon => None,
        })
        .expect("the picker opened")
}

/// Add a photo or Change photo pressed and taken, and the picker's answer
/// to it handed back, as the root runs it: the answer is queued, not yet
/// taken.
fn pick(view: &mut View, model: &mut UiModel, chosen: Option<Vec<u8>>) {
    view.window().invoke_own_card_choose_photo();
    let _ = intents(view, model);
    view.photo_picked(last_request(), chosen);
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
                ViewEvent::Intent(intent) => {
                    if let Intent::MarkRead(row) = &intent {
                        model.read(*row);
                    }
                    // A Save starts in the model as model_side starts it;
                    // how it ends is each test's to say (`save_ends`).
                    if matches!(intent, Intent::SetOwnCard { .. }) {
                        assert!(model.own_save_started(), "no Save under way");
                    }
                    // A Share starts in the model as model_side starts it,
                    // a second refused there; how it ends is each test's
                    // (`share_ends`).
                    match &intent {
                        Intent::ShareCard(key) | Intent::ShareCardWithoutPhoto(key) => {
                            let without = matches!(intent, Intent::ShareCardWithoutPhoto(_));
                            if !model.share_started(key, without) {
                                continue;
                            }
                        }
                        Intent::ShareSheetLeft => {
                            model.share_sheet_left();
                            continue;
                        }
                        Intent::ShareSheetOpened(key) => {
                            model.share_sheet_opened(key);
                            continue;
                        }
                        _ => {}
                    }
                    out.push(intent);
                }
                ViewEvent::DraftChanged { key, draft } => model.draft_changed(key, draft),
                ViewEvent::Trust(input) => out.extend(model.trust_settings_mut().input(input)),
                ViewEvent::Peers(input) => out.extend(model.peers_input(input)),
                ViewEvent::Connect(input) => out.extend(model.connect_input(input)),
                ViewEvent::Channels(input) => drop(model.channels_input(input)),
                ViewEvent::Undo(id) => out.extend(model.undo(id)),
                ViewEvent::SnackbarClosed(id) => model.snackbar_closed(id),
                ViewEvent::IdentifierCopied(key) => model.identifier_copied(key),
                ViewEvent::MessageCopied(key) => model.message_copied(key),
                ViewEvent::Move(input) => out.extend(model.move_input(input)),
            }
        }
        view.render(model);
    }
}

fn announcement(e: &ElementHandle) -> bool {
    e.id()
        .is_some_and(|id| id.ends_with("announce-a") || id.ends_with("announce-b"))
}

fn labelled(view: &View, label: &str) -> Vec<ElementHandle> {
    ElementHandle::find_by_accessible_label(view.window(), label)
        .filter(|e| !announcement(e))
        .collect()
}

fn shows(view: &View, label: &str) -> bool {
    !labelled(view, label).is_empty()
}

fn press(view: &View, label: &str) {
    let found = labelled(view, label);
    assert!(!found.is_empty(), "a control labelled {label:?}");
    found[0].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

/// The overflow menu's Share a card, open: in an empty conversation the
/// offer's button reads the same (contact-cards section 5.3), and this is
/// the menu's.
fn press_overflow_share(view: &View) {
    let found: Vec<ElementHandle> = labelled(view, text(UiText::ShareCard))
        .into_iter()
        .filter(|e| e.type_name().as_deref() == Some("MenuItem"))
        .collect();
    assert_eq!(found.len(), 1, "the overflow's Share a card");
    found[0].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

/// Let a view's one-shot timers run: a dialog's first focus. Two turns,
/// since a row created on the first turn starts its own timer then.
fn settle() {
    for _ in 0..2 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(5));
        slint::platform::update_timers_and_animations();
    }
}

/// Every element the window draws as an image.
fn images(view: &View) -> usize {
    ElementHandle::find_by_element_type_name(view.window(), "Image")
        .filter(|e| {
            let size = e.size();
            size.width > 0.0 && size.height > 0.0
        })
        .count()
}

fn row(n: i64) -> RowId {
    RowId::from_stored(n)
}

fn context() -> ProposalContext {
    ProposalContext {
        updates: None,
        shares_node: Vec::new(),
        same_name: Vec::new(),
        key_matches: Vec::new(),
        key: KeyView::New,
        fingerprint: "0123456789abcdef".to_owned(),
        changes_nothing: false,
        values: interweave_human_ui_model::ValueChanges::default(),
    }
}

fn card(name: &str, photo: bool) -> Card {
    Card {
        app_message_id: "0".repeat(32),
        name: name.to_owned(),
        surname: None,
        photo: photo.then(|| CardPhoto {
            media_type: "image/png",
            bytes: vec![0x89, b'P', b'N', b'G'],
        }),
        identity_key: [1; 32],
        sent_at_ms: None,
        from_endpoint: None,
    }
}

fn proposal(n: i64, p: &str, card: Card, context: ProposalContext) -> Proposal {
    Proposal {
        row: row(n),
        peer: peer(p),
        endpoint: human(),
        card,
        received_at: NOW,
        context,
    }
}

fn photo() -> Photo {
    Photo {
        width: 4,
        height: 4,
        rgba: vec![200; 64],
    }
}

fn contact(id: &str, name: &str, p: &str) -> ContactView {
    ContactView {
        contact_id: id.to_owned(),
        name: name.to_owned(),
        name_from_card: true,
        name_at: Some(NOW),
        photo_from_card: None,
        photo_at: None,
        photo: None,
        routes: vec![RouteView {
            peer: peer(p),
            endpoint: human(),
            fingerprint: Some("0123456789abcdef".to_owned()),
        }],
    }
}

/// The conversation with `p` shown, the window focused.
fn shown(view: &mut View, model: &mut UiModel, p: &str) -> Vec<Intent> {
    view.set_window_focused(true);
    view.select(direct(p));
    intents(view, model)
}

/// Section 13 bullets 1 and 3: before Accept the claim is never without
/// the full `PeerId` beside it, the row says a photo is there and draws
/// none -- no image anywhere in the window -- and showing the
/// conversation reads it. The photo is drawn once the card is accepted and
/// the contact holds it, and not before. Mutation: an image drawn for the
/// proposal's photo line, or the full `PeerId` swapped for the short one.
#[test]
fn a_proposal_names_the_claim_beside_the_full_peer_id_and_draws_no_image_before_accept() {
    let mut view = view();
    let mut model = UiModel::new();
    model.card_received(proposal(1, P, card("Ada", true), context()));
    let raised = shown(&mut view, &mut model, P);
    assert!(
        raised.contains(&Intent::MarkRead(row(1))),
        "shown is read: {raised:?}"
    );
    let heading = fill(text(UiText::CardProposal), &[("name", &isolated("Ada"))]);
    assert!(shows(&view, &heading), "the claim, as a claim");
    assert!(shows(&view, P), "the full PeerId beside it");
    assert!(shows(&view, text(UiText::CardIncludesPhoto)));
    assert_eq!(images(&view), 0, "no image before Accept");

    press(&view, text(UiText::CardAccept));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::AcceptCard(row(1))]
    );
    // What the facade hands over after Accept: the proposal gone, the
    // contact with its photo decoded.
    model.card_resolved(
        row(1),
        CardOutcome::Accepted {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
            created: true,
            photo_dropped: false,
            photo_removed: false,
        },
    );
    let mut ada = contact("c1", "Ada", P);
    ada.photo = Some(photo());
    ada.photo_from_card = Some(true);
    ada.photo_at = Some(NOW);
    model.contacts_listed(vec![ada]);
    view.render(&model);
    assert!(!shows(&view, &heading), "the proposal is gone");
    assert!(
        shows(
            &view,
            &fill(text(UiText::CardAccepted), &[("name", &isolated("Ada"))])
        ),
        "its confirmation row stands in its place (design 5.4.2)"
    );
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::ContactsTitle));
    let _ = intents(&mut view, &mut model);
    assert!(images(&view) >= 1, "the accepted photo is drawn");
}

/// An Accept's answer row is drawn from the `CardResolved` on, before the
/// contacts it wrote are listed: the desktop draws between the facade's
/// updates, and a conversation whose proposal went and whose row did not
/// come is blank. A listing that holds the contact keeps the one row.
/// Mutation: `card_answers` keeps only answers whose contact is held (the
/// first render has no confirmation row).
#[test]
fn the_confirmation_row_is_drawn_before_the_contacts_are_listed() {
    let mut view = view();
    let mut model = UiModel::new();
    model.card_received(proposal(1, P, card("Ada", false), context()));
    let _ = shown(&mut view, &mut model, P);
    press(&view, text(UiText::CardAccept));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::AcceptCard(row(1))]
    );
    model.card_resolved(
        row(1),
        CardOutcome::Accepted {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
            created: true,
            photo_dropped: false,
            photo_removed: false,
        },
    );
    let heading = fill(text(UiText::CardProposal), &[("name", &isolated("Ada"))]);
    let saved = fill(text(UiText::CardAccepted), &[("name", &isolated("Ada"))]);
    view.render(&model);
    assert!(!shows(&view, &heading), "the proposal is gone");
    assert!(shows(&view, &saved), "the row stands with no contact held");
    model.contacts_listed(vec![contact("c1", "Ada", P)]);
    view.render(&model);
    assert!(
        shows(&view, &saved),
        "and stands once the contact is listed"
    );
}

/// Section 13 bullets 2 and 4: Accept's label and context line say what it
/// will do before it runs -- Update contact naming the contact it updates,
/// a same-name contact on another `PeerId` named -- and the row offers
/// Accept, Decline and Copy `PeerId`, no Keep; Decline answers its own row.
/// Mutation: the context line dropped, or a Keep offered.
#[test]
fn accepts_label_and_context_say_what_it_will_do_and_decline_answers_its_row() {
    let mut view = view();
    let mut model = UiModel::new();
    model.card_received(proposal(
        1,
        P,
        card("Ada", false),
        ProposalContext {
            updates: Some(ContactRef {
                contact_id: "c1".to_owned(),
                name: "Countess".to_owned(),
            }),
            same_name: vec![ContactRef {
                contact_id: "c2".to_owned(),
                name: "Ada".to_owned(),
            }],
            ..context()
        },
    ));
    let _ = shown(&mut view, &mut model, P);
    // A frame on: the list keeps its end in view once its content's
    // height has changed, which a read before it would miss.
    settle();
    assert!(shows(&view, text(UiText::UpdateContact)));
    assert!(!shows(&view, text(UiText::CardAccept)));
    assert!(shows(
        &view,
        &fill(
            text(UiText::CardUpdates),
            &[("name", &isolated("Countess"))]
        )
    ));
    assert!(shows(
        &view,
        &fill(text(UiText::CardSameName), &[("contact", &isolated("Ada"))])
    ));
    assert!(shows(&view, text(UiText::CopyPeerId)));
    assert!(shows(&view, &received_noon()), "when the card came");
    assert!(!shows(&view, text(UiText::Keep)), "a proposal has no Keep");
    press(&view, text(UiText::CardDecline));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::DeclineCard(row(1))]
    );
}

/// What the row says of when its card came, at the tests' clock (NOW is
/// 2026-10-24 12:00 UTC, the offset zero).
fn received_noon() -> String {
    fill(
        text(UiText::CardReceivedAt),
        &[("date", "Saturday, 24 October 2026"), ("time", "12:00")],
    )
}

// Case S (design/2026-10-21-contact-cards.md section 5.4.1): a card that
// changes nothing says it matches the contact, offers Close alone in
// Accept's place, says nothing of being removed at close, and Close
// answers as Decline. The row says when the card came, as every proposal
// does. Mutations: Decline drawn
// beside Close; Close raising Accept; the received line not drawn.
#[test]
fn a_card_that_changes_nothing_offers_close_alone_and_says_when_it_came() {
    let mut view = view();
    let mut model = UiModel::new();
    model.card_received(proposal(
        1,
        P,
        card("Ada", false),
        ProposalContext {
            updates: Some(ContactRef {
                contact_id: "c1".to_owned(),
                name: "Countess".to_owned(),
            }),
            key: KeyView::Same,
            changes_nothing: true,
            values: interweave_human_ui_model::ValueChanges::default(),
            ..context()
        },
    ));
    let _ = shown(&mut view, &mut model, P);
    assert!(shows(
        &view,
        &fill(
            text(UiText::CardSame),
            &[("contact", &isolated("Countess"))]
        )
    ));
    assert!(shows(&view, text(UiText::Close)));
    assert!(
        !shows(&view, text(UiText::CardDecline)),
        "no Decline in case S"
    );
    assert!(!shows(&view, text(UiText::UpdateContact)));
    assert!(!shows(&view, text(UiText::CardGoesAtClose)));
    assert!(shows(&view, &received_noon()));
    press(&view, text(UiText::Close));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::DeclineCard(row(1))]
    );
}

/// Every element of the window, in the tree's order: the order keyboard
/// focus and a screen reader follow.
fn in_order(view: &View) -> Vec<ElementHandle> {
    i_slint_backend_testing::ElementQuery::from_root(view.window())
        .match_descendants()
        .find_all()
}

/// The element labelled `label`'s place in the tree's reading order.
fn reading_index(view: &View, label: &str) -> usize {
    let order: Vec<String> = in_order(view)
        .iter()
        .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
        .collect();
    order
        .iter()
        .position(|l| l == label)
        .unwrap_or_else(|| panic!("{label:?} is not in the tree: {order:?}"))
}

/// Section 13 bullet 26: the card's fingerprint is read before Accept in
/// the tree's order (the order keyboard focus and a screen reader follow),
/// and Accept is not where focus starts. No key change is said: a card
/// with another key is another route (ADR-0067 decision 5).
#[test]
fn a_proposals_fingerprint_is_read_before_accept_and_accept_has_no_focus() {
    let mut view = view();
    let mut model = UiModel::new();
    model.card_received(proposal(
        1,
        P,
        card("Ada", false),
        ProposalContext {
            key: KeyView::Same,
            ..context()
        },
    ));
    let _ = shown(&mut view, &mut model, P);
    // The label and the value are two elements; both are measured, the
    // value being what the person compares.
    let accept = reading_index(&view, text(UiText::CardAccept));
    let decline = reading_index(&view, text(UiText::CardDecline));
    for (what, at) in [
        ("label", reading_index(&view, text(UiText::Fingerprint))),
        ("value", reading_index(&view, "0123456789abcdef")),
    ] {
        assert!(
            at < accept,
            "the fingerprint's {what} is read before Accept"
        );
        assert!(at < decline, "and before Decline");
    }
    assert!(
        !view.window().get_focus_id().starts_with("proposal-accept"),
        "Accept is not the initial focus"
    );
    // Reached by its control, as a keyboard reaches it.
    press(&view, text(UiText::CardAccept));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::AcceptCard(row(1))]
    );
}

fn open_contact(view: &mut View, model: &mut UiModel, name: &str) {
    open_contact_titled(view, model, &isolated(name));
}

/// The Contacts list opened, then the row whose title is `title`, as a
/// screen reader reads it.
fn open_contact_titled(view: &mut View, model: &mut UiModel, title: &str) {
    open_contacts(view, model);
    press(view, &spoken(title));
    let _ = intents(view, model);
    settle();
}

/// `drawn` as a screen reader is given it: a drawn mark spoken as words.
fn spoken(drawn: &str) -> String {
    interweave_human_ui_model::cluster::spoken(drawn, text(UiText::ReplacedCharacter)).into_owned()
}

/// Contact-cards section 6.3 and acceptance 30's two states no step on a
/// device reaches, through the model's state: a name or photo whose time
/// the store does not hold draws no provenance line, never one ending in
/// ", ", and a photo whose source the store did not record draws no photo
/// line. The control first: the same contact with its times and a recorded
/// source draws both. With no name line, Save moves up by at least the
/// page's 12 px spacing: the line takes no room. Mutations: the missing
/// time filled with nothing; the unrecorded source read as the person's
/// choice; the name line drawn empty rather than not at all.
#[test]
fn a_provenance_line_with_no_time_or_source_is_not_drawn() {
    let mut view = view();
    let mut model = UiModel::new();
    let mut ada = contact("c1", "Ada", P);
    ada.name_from_card = false;
    ada.photo = Some(photo());
    ada.photo_from_card = Some(false);
    ada.photo_at = Some(NOW);
    model.contacts_listed(vec![ada.clone()]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    let date = [("date", "Saturday, 24 October 2026")];
    let typed = fill(text(UiText::ContactNameTyped), &date);
    let chosen = fill(text(UiText::ContactPhotoChosen), &date);
    assert_eq!(view.window().get_contact_name_source(), typed, "control");
    assert_eq!(view.window().get_contact_photo_source(), chosen, "control");
    assert!(shows(&view, &typed), "control: the name's line drawn");
    let save_at = |view: &View| labelled(view, text(UiText::Save))[0].absolute_position().y;
    let with_line = save_at(&view);

    // No time held for either value.
    model.contacts_listed(vec![ContactView {
        name_at: None,
        photo_at: None,
        ..ada.clone()
    }]);
    let _ = intents(&mut view, &mut model);
    assert_eq!(view.window().get_contact_name_source(), "");
    assert_eq!(view.window().get_contact_photo_source(), "");
    settle();
    assert!(
        save_at(&view) <= with_line - 12.0,
        "no room kept: Save at {} against {with_line} with the line",
        save_at(&view)
    );
    let empty = [("date", "")];
    for line in [
        fill(text(UiText::ContactNameTyped), &empty),
        fill(text(UiText::ContactPhotoChosen), &empty),
    ] {
        assert!(!shows(&view, &line), "never drawn as {line:?}");
    }

    // A photo whose source the store did not record, its time held.
    model.contacts_listed(vec![ContactView {
        photo_from_card: None,
        ..ada
    }]);
    let _ = intents(&mut view, &mut model);
    assert_eq!(view.window().get_contact_photo_source(), "");
    assert!(!shows(&view, &chosen), "not the person's choice");
    assert_eq!(
        view.window().get_contact_name_source(),
        typed,
        "the name's line stays"
    );
}

/// Plan section 29's exit gate and section 13 bullet 8: the contact page
/// says where each value came from and when -- a card's name and photo,
/// or the person's -- and a later card's Accept, as the facade lists the
/// contact after it, leaves the person's name on the page as theirs.
/// Mutation: the sources swapped, or the date left out.
#[test]
fn the_contact_page_says_where_each_value_came_from_and_a_local_edit_stands() {
    let mut view = view();
    let mut model = UiModel::new();
    let mut ada = contact("c1", "Ada", P);
    ada.photo = Some(photo());
    ada.photo_from_card = Some(true);
    ada.photo_at = Some(NOW);
    model.contacts_listed(vec![ada.clone()]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    // `{date}` is the calendar date, never the list's "12:00".
    assert_eq!(
        view.window().get_contact_name_source(),
        fill(
            text(UiText::ContactNameFromCard),
            &[("date", "Saturday, 24 October 2026")]
        )
    );
    assert!(
        view.window()
            .get_contact_photo_source()
            .starts_with("Photo from their card, ")
    );

    // The person renames it; the facade answers with the contact listed
    // again, the name theirs.
    view.window().set_contact_name_draft("Countess".into());
    press(&view, text(UiText::Save));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::RenameContact {
            contact_id: "c1".to_owned(),
            name: "Countess".to_owned(),
        }]
    );
    let mut edited = ada.clone();
    edited.name = "Countess".to_owned();
    edited.name_from_card = false;
    model.contacts_listed(vec![edited.clone()]);
    view.render(&model);
    assert!(
        view.window()
            .get_contact_name_source()
            .starts_with("Name you entered, ")
    );
    // A later card from the route arrives and is accepted: the facade
    // lists the contact with the person's name kept (app-core's
    // `a_later_card_keeps_the_persons_name_and_names_the_photo_it_removes`).
    model.card_received(proposal(2, P, card("Ada again", false), context()));
    model.card_resolved(
        row(2),
        CardOutcome::Accepted {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
            created: false,
            photo_dropped: false,
            photo_removed: false,
        },
    );
    model.contacts_listed(vec![edited]);
    view.render(&model);
    assert_eq!(view.window().get_contact_name_draft(), "Countess");
    assert_eq!(view.window().get_contact_title(), isolated("Countess"));
    assert!(
        view.window()
            .get_contact_name_source()
            .starts_with("Name you entered, ")
    );
}

/// A received name holding a character past the cluster bound is shown in
/// the name field in its drawn form, one U+FFFD; Save with nothing typed
/// writes nothing, so the name received stays, and stays the card's
/// (HUMAN-CHAT.md, Clusters: only a draft is replaced). A name the person
/// types there is saved as typed. Mutation: the unedited check taken out.
#[test]
fn saving_a_drawn_name_unedited_writes_nothing() {
    let mut view = view();
    let mut model = UiModel::new();
    let received = format!("Ada \u{e1}{}", "\u{301}".repeat(39));
    model.contacts_listed(vec![contact("c1", &received, P)]);
    view.render(&model);
    open_contact(&mut view, &mut model, &received);
    assert_eq!(view.window().get_contact_name_draft(), "Ada \u{FFFD}");
    press(&view, text(UiText::Save));
    assert_eq!(
        intents(&mut view, &mut model),
        Vec::new(),
        "nothing typed, nothing saved"
    );

    view.window().set_contact_name_draft("Ada L".into());
    press(&view, text(UiText::Save));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::RenameContact {
            contact_id: "c1".to_owned(),
            name: "Ada L".to_owned(),
        }]
    );
}

/// Section 13 bullet 10: every received name is drawn inside an isolate
/// wherever it sits in other text -- the proposal's claim and notes, the
/// Contacts list, a contact's page and the conversation's title.
/// Mutation: the isolate dropped from one of them.
#[test]
fn every_received_name_is_drawn_isolated() {
    let rtl = "\u{5d0}\u{5d3}\u{5d4}";
    let mut view = view();
    let mut model = UiModel::new();
    model.card_received(proposal(
        1,
        Q,
        card(rtl, false),
        ProposalContext {
            same_name: vec![ContactRef {
                contact_id: "c1".to_owned(),
                name: rtl.to_owned(),
            }],
            ..context()
        },
    ));
    model.contacts_listed(vec![contact("c1", rtl, P)]);
    let _ = shown(&mut view, &mut model, Q);
    assert!(shows(
        &view,
        &fill(text(UiText::CardProposal), &[("name", &isolated(rtl))])
    ));
    assert!(shows(
        &view,
        &fill(text(UiText::CardSameName), &[("contact", &isolated(rtl))])
    ));
    view.select(direct(P));
    let _ = intents(&mut view, &mut model);
    assert_eq!(view.window().get_header_title(), isolated(rtl), "the title");
    open_contact(&mut view, &mut model, rtl);
    assert_eq!(view.window().get_contact_title(), isolated(rtl));
    // A message from the contact puts its conversation in the list, whose
    // row draws the title isolated too. Mutation: the row drawing `title`.
    model.received(interweave_human_client_api::Received {
        row: row(2),
        origin: interweave_human_client_api::Origin::Direct {
            peer: peer(P),
            endpoint: human(),
        },
        envelope: interweave_human_chat_protocol::HumanChatV2 {
            v: 2,
            kind: interweave_human_chat_protocol::MessageKind::Text,
            app_message_id: "1".repeat(32),
            text: "hello".to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: NOW,
    });
    let _ = intents(&mut view, &mut model);
    let rows = view.window().get_conversations();
    assert!(
        (0..rows.row_count()).any(|i| rows.row_data(i).is_some_and(|r| r.title == isolated(rtl))),
        "the list row's title"
    );
}

/// A name holding a character past the cluster bound is drawn with one
/// U+FFFD, and wherever the client sets an accessible text for it --
/// the proposal, the conversation's header, the Contacts list, the
/// contact's page and the Chats row -- a screen reader is given
/// `ReplacedCharacter`'s words in its place, never the mark (long-message
/// note section 6, A12). The name field's value is the person's to edit
/// and keeps the mark, as the draft does.
#[test]
fn a_drawn_names_mark_is_spoken_as_words_wherever_it_is_labelled() {
    let name = format!("Ada \u{e1}{}", "\u{301}".repeat(39));
    let mut view = view();
    let mut model = UiModel::new();
    let never_the_mark = |view: &View, place: &str| {
        let found = i_slint_backend_testing::ElementQuery::from_root(view.window()).find_all();
        let said: Vec<String> = found
            .iter()
            .flat_map(|e| [e.accessible_label(), e.accessible_description()])
            .flatten()
            .map(|s| s.to_string())
            .collect();
        let marked: Vec<&String> = said.iter().filter(|s| s.contains('\u{FFFD}')).collect();
        assert!(
            marked.is_empty(),
            "{place}: never the mark itself: {marked:?}"
        );
        assert!(
            said.iter()
                .any(|s| s.contains(text(UiText::ReplacedCharacter))),
            "{place}: the words"
        );
    };
    model.contacts_listed(vec![contact("c1", &name, P)]);
    view.render(&model);
    open_contact(&mut view, &mut model, &name);
    assert_eq!(
        view.window().get_contact_name_draft(),
        "Ada \u{FFFD}",
        "the field the person edits keeps the mark"
    );
    never_the_mark(&view, "the contact's page");

    model.card_received(proposal(1, Q, card(&name, false), context()));
    let _ = shown(&mut view, &mut model, Q);
    never_the_mark(&view, "the proposal");

    view.select(direct(P));
    let _ = intents(&mut view, &mut model);
    assert!(
        view.window().get_header_title().contains('\u{FFFD}'),
        "control: the header draws the mark"
    );
    never_the_mark(&view, "the header");

    model.received(message(2, "hello", NOW));
    let _ = intents(&mut view, &mut model);
    never_the_mark(&view, "the Chats row");
}

/// TM-56 (`tests/SECURITY-MATRIX.md`): two contacts of one name, from
/// two `PeerId`s, are told apart where the person reads them -- each
/// conversation's header, and its row in the list as the view hands it
/// over and as a screen reader reads the row's item -- by the short
/// `PeerId` beside the name, each its own and never the other's. The model's rule is its own test
/// (`a_contacts_name_titles_its_conversation_told_apart_by_the_short_peer_id_when_shared`);
/// this one is the window's. Mutations: the header, the row's title or
/// the row item's accessible label cut to the contact's name. What the
/// row's text draws is not read here.
#[test]
fn two_same_name_contacts_are_drawn_told_apart_by_their_short_peer_ids() {
    let mut view = view();
    let mut model = UiModel::new();
    model.contacts_listed(vec![contact("c1", "Ada", P), contact("c2", "Ada", Q)]);
    for (n, p) in [(1, P), (2, Q)] {
        model.received(interweave_human_client_api::Received {
            origin: interweave_human_client_api::Origin::Direct {
                peer: peer(p),
                endpoint: human(),
            },
            ..message(n, "hello", NOW)
        });
    }
    let _ = intents(&mut view, &mut model);
    let mut titles = Vec::new();
    for (p, other) in [(P, Q), (Q, P)] {
        let title = conversation_twin_title("Ada", p);
        assert!(
            !title.contains(&interweave_human_ui_model::short_peer(other)),
            "the other's short PeerId differs from this one's"
        );
        let _ = shown(&mut view, &mut model, p);
        assert_eq!(view.window().get_header_title(), title, "the header of {p}");
        let rows = view.window().get_conversations();
        assert_eq!(
            (0..rows.row_count())
                .filter(|&i| rows.row_data(i).is_some_and(|r| r.title == title))
                .count(),
            1,
            "one list row titled {title:?}"
        );
        // The list's item, not the header, which carries the same label.
        assert_eq!(
            labelled(&view, &title)
                .iter()
                .filter(|e| {
                    e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::ListItem)
                })
                .count(),
            1,
            "one list item read as {title:?}"
        );
        titles.push(title);
    }
    assert_ne!(titles[0], titles[1], "the two titles differ");
    // The control: a name no other contact holds is its title alone.
    let mut model = UiModel::new();
    model.contacts_listed(vec![contact("c1", "Ada", P), contact("c2", "Max", Q)]);
    let _ = shown(&mut view, &mut model, P);
    assert_eq!(
        view.window().get_header_title(),
        isolated("Ada"),
        "the control"
    );
}

/// `ContactTitle` filled with `name`, isolated, and the short form of `p`.
fn twin_title(name: &str, p: &str) -> String {
    fill(
        text(UiText::ContactTitle),
        &[
            ("name", &isolated(name)),
            ("peer", &interweave_human_ui_model::short_peer(p)),
        ],
    )
}

/// [`twin_title`] as a conversation's title is drawn: its short `PeerId`,
/// a machine string, in a left-to-right isolate too.
fn conversation_twin_title(name: &str, p: &str) -> String {
    let short = interweave_human_ui_model::short_peer(p);
    fill(
        text(UiText::ContactTitle),
        &[
            ("name", &isolated(name)),
            ("peer", &format!("\u{2066}{short}\u{2069}")),
        ],
    )
}

/// A contact with a route on each of `peers`.
fn contact_on(id: &str, name: &str, peers: &[&str]) -> ContactView {
    ContactView {
        routes: peers
            .iter()
            .map(|p| RouteView {
                peer: peer(p),
                endpoint: human(),
                fingerprint: None,
            })
            .collect(),
        ..contact(id, name, peers[0])
    }
}

/// Contact-cards design 6.1 and 6.3, acceptance 9, `human-client-ui.md`
/// §13 (A 2026-12-05): two contacts of one name are told apart on their
/// Contacts rows and on their contact pages' titles by their short
/// `PeerId`s, as a screen reader is given each, the row's label and the
/// heading's being the whole title; a contact with two routes and no
/// other of its name is its name alone on both. The page's title follows
/// the other contacts while the page shows: the twin deleted, the mark
/// goes. The model's rule is its own test
/// (`a_contacts_own_row_title_is_marked_for_a_same_name_contact_and_never_for_its_routes`).
/// Mutations: the row's label cut to the name; the page's title set only
/// when the contact itself changes (the twin's going leaves the mark).
#[test]
fn a_twin_contacts_row_and_page_title_carry_its_short_peer_id_and_no_routes_mark() {
    use i_slint_backend_testing::AccessibleRole;
    let short = interweave_human_ui_model::short_peer;
    let mut view = view();
    let mut model = UiModel::new();
    model.contacts_listed(vec![
        contact("c1", "Ada", P),
        contact("c2", "Ada", Q),
        contact_on("c3", "Bea", &[R, S]),
    ]);
    open_contacts(&mut view, &mut model);
    let rows: Vec<_> = view.window().get_contact_rows().iter().collect();
    for p in [P, Q] {
        let title = twin_title("Ada", p);
        let row = rows
            .iter()
            .find(|r| r.name == title)
            .unwrap_or_else(|| panic!("a row titled {title:?}: {rows:?}"));
        assert_eq!(row.title_name, isolated("Ada"), "the name, drawn apart");
        assert!(row.title_after.contains(&short(p)), "the mark, after it");
        let read = labelled(&view, &spoken(&title))
            .iter()
            .filter(|e| e.accessible_role() == Some(AccessibleRole::Button))
            .count();
        assert_eq!(read, 1, "one row read as {title:?}");
    }
    let bea = rows
        .iter()
        .find(|r| r.title_name == isolated("Bea"))
        .expect("Bea's row");
    assert_eq!(
        (bea.name.as_str(), bea.title_after.as_str()),
        (isolated("Bea").as_str(), ""),
        "two routes, no other Bea: the name alone"
    );

    press(&view, &spoken(&isolated("Bea")));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(view.window().get_contact_title(), isolated("Bea"));
    assert_eq!(view.window().get_contact_title_after(), "");

    open_contact_titled(&mut view, &mut model, &twin_title("Ada", P));
    let title = twin_title("Ada", P);
    assert_eq!(view.window().get_contact_title(), title, "its row's title");
    assert_eq!(view.window().get_contact_title_name(), isolated("Ada"));
    assert!(view.window().get_contact_title_after().contains(&short(P)));
    assert!(
        labelled(&view, &spoken(&title))
            .iter()
            .any(|e| e.accessible_role() == Some(AccessibleRole::Text)),
        "the heading read as {title:?}"
    );

    model.contacts_listed(vec![
        contact("c1", "Ada", P),
        contact_on("c3", "Bea", &[R, S]),
    ]);
    view.render(&model);
    assert_eq!(
        view.window().get_contact_title(),
        isolated("Ada"),
        "the twin gone, the mark goes"
    );
    assert_eq!(view.window().get_contact_title_after(), "");
}

/// Contact-cards design 6.1 ("Long names"), 6.3: at a phone's width of
/// 390 px and its 14 px text (`common::phone_text`) a twin's name too
/// long for its line is ellipsised and its mark stays whole -- as wide as
/// beside a short name, inside the line's clip and after the name -- on
/// the Contacts row and on the contact page's title. The premises,
/// checked: a short name is not cut, a long one takes every width its
/// mark leaves. Mutations: the name's minimum width its whole width (the
/// mark is pushed out of the line); the mark ellipsised and stretching
/// beside an uncapped name (it is squeezed).
#[test]
fn a_long_twin_names_mark_stays_whole_at_a_phones_width() {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 800.0));
    common::phone_text(view.window().window());
    let long = "Augusta Ada King Noel Byron Countess of Lovelace of Ockham Park";
    let twins = |name: &str| vec![contact("c1", name, P), contact("c2", name, Q)];
    let mut model = UiModel::new();
    // The same contacts relisted under the short names or the long, the
    // view drawn again where it stands.
    let relisted = |view: &mut View, model: &mut UiModel, name: &str| {
        model.contacts_listed(twins(name));
        view.render(model);
        settle();
    };
    model.contacts_listed(twins("Ada"));
    open_contacts(&mut view, &mut model);
    let rows = marked_lines(&view, 2, "the short rows");
    relisted(&mut view, &mut model, long);
    let long_rows = marked_lines(&view, 2, "the Contacts rows");
    press(&view, &spoken(&twin_title(long, P)));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(view.window().get_contact_title(), twin_title(long, P));
    let long_page = marked_lines(&view, 1, "the contact page's title");
    relisted(&mut view, &mut model, "Ada");
    assert_eq!(view.window().get_contact_title(), twin_title("Ada", P));
    let page = marked_lines(&view, 1, "the short page title");
    for (place, short) in [("the short rows", &rows), ("the short page title", &page)] {
        for line in short {
            assert!(
                line.name + line.gap + line.mark < line.width - 1.0,
                "the premise, {place}: a short name is not cut: {line:?}"
            );
        }
    }
    for (place, short, long) in [
        ("the Contacts rows", &rows, &long_rows),
        ("the contact page's title", &page, &long_page),
    ] {
        for (short, long) in short.iter().zip(long.iter()) {
            assert!(
                long.mark >= short.mark - 0.5,
                "{place}: the mark as wide as beside a short name: {long:?} against {short:?}"
            );
            assert!(
                long.name + long.gap + long.mark >= long.width - 1.0,
                "the premise, {place}: the name takes every width its mark leaves: {long:?}"
            );
        }
    }
}

/// One `MarkedLine` as drawn: its width, its name's, the space's and its mark's.
#[derive(Debug)]
struct Marked {
    width: f32,
    name: f32,
    gap: f32,
    mark: f32,
}

/// Each `MarkedLine` drawn -- `n` of them, top to bottom -- with its name
/// and its mark inside its own box and inside the window, the mark after
/// the name.
fn marked_lines(view: &View, n: usize, place: &str) -> Vec<Marked> {
    let drawn = |e: &ElementHandle| e.size().width > 0.0 && e.size().height > 0.0;
    let mut lines: Vec<ElementHandle> =
        ElementHandle::find_by_element_type_name(view.window(), "MarkedLine")
            .filter(drawn)
            .collect();
    assert_eq!(lines.len(), n, "{place}: lines drawn with a mark");
    lines.sort_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y));
    let mut out = Vec::new();
    for line in &lines {
        let (at, size) = (line.absolute_position(), line.size());
        assert!(
            at.x >= 0.0 && at.x + size.width <= 390.5,
            "{place}: the line inside the window: {at:?} {size:?}"
        );
        let inside = |id: &str| -> Vec<ElementHandle> {
            ElementHandle::find_by_element_id(view.window(), id)
                .filter(drawn)
                .filter(|e| {
                    let y = e.absolute_position().y;
                    y >= at.y - 0.5 && y <= at.y + size.height
                })
                .collect()
        };
        let (names, marks) = (
            inside("MarkedLine::name-text"),
            inside("MarkedLine::right-text"),
        );
        assert_eq!(
            (names.len(), marks.len()),
            (1, 1),
            "{place}: one name and one mark in the line"
        );
        let (name, mark) = (&names[0], &marks[0]);
        // The space between them is its own Text since j424 D3, drawn on
        // the mark's side; a line without it has none.
        let gap: f32 = inside("MarkedLine::right-gap")
            .iter()
            .map(|g| g.size().width)
            .sum();
        let (name_x, name_w) = (name.absolute_position().x, name.size().width);
        let (mark_x, mark_w) = (mark.absolute_position().x, mark.size().width);
        assert!(
            mark_x + mark_w <= at.x + size.width + 0.5,
            "{place}: the mark inside the line: {mark_x}+{mark_w} past {}+{}",
            at.x,
            size.width
        );
        assert!(
            name_x + name_w <= mark_x + 0.5,
            "{place}: the name ends before its mark"
        );
        out.push(Marked {
            width: size.width,
            name: name_w,
            gap,
            mark: mark_w,
        });
    }
    out
}

const MINUTE: u64 = 60_000;
const DAY: u64 = 86_400_000;

/// A text message from `P`, arrived at `at`.
fn message(n: i64, text: &str, at: u64) -> interweave_human_client_api::Received {
    interweave_human_client_api::Received {
        row: row(n),
        origin: interweave_human_client_api::Origin::Direct {
            peer: peer(P),
            endpoint: human(),
        },
        envelope: interweave_human_chat_protocol::HumanChatV2 {
            v: 2,
            kind: interweave_human_chat_protocol::MessageKind::Text,
            app_message_id: format!("{n:032x}"),
            text: text.to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        },
        received_at: at,
    }
}

/// The top of what in the conversation pane says `part` -- a message's
/// item and its body both do -- leaving out the list's preview of the same
/// message, beside it on a wide window.
fn top_of(view: &View, part: &str) -> f32 {
    // The pane's left edge: the card's, less its margin.
    let pane = ElementHandle::find_by_element_type_name(view.window(), "ProposalCard")
        .next()
        .expect("a card")
        .absolute_position()
        .x
        - 16.0;
    let found: Vec<ElementHandle> = i_slint_backend_testing::ElementQuery::from_root(view.window())
        .find_all()
        .into_iter()
        .filter(|e| e.absolute_position().x > pane)
        .filter(|e| e.accessible_label().is_some_and(|l| l.contains(part)))
        .collect();
    found
        .iter()
        .map(|e| e.absolute_position().y)
        .reduce(f32::min)
        .unwrap_or_else(|| panic!("something saying {part:?}"))
}

/// The top of the conversation's one proposal card.
fn card_top(view: &View) -> f32 {
    let cards: Vec<ElementHandle> =
        ElementHandle::find_by_element_type_name(view.window(), "ProposalCard").collect();
    assert_eq!(cards.len(), 1, "one card drawn");
    cards[0].absolute_position().y
}

/// The conversation with `P`, shown in a window tall enough for it all.
fn conversation(model: &mut UiModel) -> View {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(900.0, 2400.0));
    let _ = shown(&mut view, model, P);
    settle();
    view
}

/// Contact-cards design 5.4: a received card is a row of its own "at its
/// place in time" -- between the messages it arrived between, not after
/// them all -- and on the day it shares with them it draws no separator
/// of its own. Mutation: every card after the last message.
#[test]
fn a_card_is_drawn_between_the_messages_it_arrived_between() {
    let mut model = UiModel::new();
    model.received(message(10, "the message before", NOW - 2 * MINUTE));
    model.card_received(Proposal {
        received_at: NOW - MINUTE,
        ..proposal(1, P, card("Ada", false), context())
    });
    model.received(message(11, "the message after", NOW));
    let view = conversation(&mut model);
    let card = card_top(&view);
    assert!(
        top_of(&view, "the message before") < card,
        "after the first"
    );
    assert!(
        card < top_of(&view, "the message after"),
        "before the second"
    );
    assert_eq!(
        labelled(&view, text(UiText::Today)).len(),
        1,
        "one day, one separator"
    );
}

/// At a phone's width, where the card's lines wrap, a card drawn after a
/// message is whole: its row as tall as the card, so nothing of it is
/// clipped, and the next message below its end. Seen rendered under Xvfb:
/// the card's end, below Accept, cut off and the next bubble against it.
/// Mutation: the card's row measured without its card.
#[test]
fn a_card_between_messages_is_whole_at_a_phones_width() {
    let mut model = UiModel::new();
    model.received(message(10, "the message before", NOW - 2 * MINUTE));
    model.card_received(Proposal {
        received_at: NOW - MINUTE,
        ..proposal(1, P, card("Ada", false), context())
    });
    model.received(message(11, "the message after", NOW));
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(420.0, 2400.0));
    common::phone_text(view.window().window());
    let _ = shown(&mut view, &mut model, P);
    settle();
    let card = ElementHandle::find_by_element_type_name(view.window(), "ProposalCard")
        .next()
        .expect("a card");
    let entry = ElementHandle::find_by_element_type_name(view.window(), "ProposalEntry")
        .next()
        .expect("its row");
    let card_end = card.absolute_position().y + card.size().height;
    let entry_end = entry.absolute_position().y + entry.size().height;
    assert!(
        card_end <= entry_end + 0.5,
        "the card ends at {card_end}, its row at {entry_end}"
    );
    assert!(
        card_end <= top_of(&view, "the message after"),
        "the next message below the card's end"
    );
    let accept = bounds(&view, text(UiText::CardAccept));
    assert!(accept.3 < card_end, "Accept inside the card");
}

/// The same for a card answered, its confirmation row with the photo
/// note, at 320 px with 200 % text where the note wraps: the row is whole
/// and the next message below it. Mutation: the answered content a
/// conditional layout of the card's again.
#[test]
fn an_answered_card_between_messages_is_whole_with_large_text() {
    let mut model = UiModel::new();
    model.received(message(10, "the message before", NOW - 2 * MINUTE));
    model.card_received(Proposal {
        received_at: NOW - MINUTE,
        ..proposal(1, P, card("Ada", true), context())
    });
    model.received(message(11, "the message after", NOW));
    let mut view = view();
    i_slint_core::window::WindowInner::from_pub(view.window().window())
        .context()
        .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(28.0)));
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(320.0, 4000.0));
    let _ = shown(&mut view, &mut model, P);
    press(&view, text(UiText::CardAccept));
    let _ = intents(&mut view, &mut model);
    model.card_resolved(
        row(1),
        CardOutcome::Accepted {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
            created: true,
            photo_dropped: true,
            photo_removed: false,
        },
    );
    model.contacts_listed(vec![contact("c1", "Ada", P)]);
    view.render(&model);
    settle();
    assert!(
        shows(&view, text(UiText::CardPhotoNotUsed)),
        "the note drawn"
    );
    let card = ElementHandle::find_by_element_type_name(view.window(), "ProposalCard")
        .next()
        .expect("the answered card");
    let card_end = card.absolute_position().y + card.size().height;
    let note = bounds(&view, text(UiText::CardPhotoNotUsed));
    assert!(
        note.3 < card_end,
        "the note inside the card: {note:?}, {card_end}"
    );
    assert!(
        card_end <= top_of(&view, "the message after"),
        "the next message below the card's end"
    );
}

/// A card that opens a day heads it: the day separator is drawn above the
/// card, and the message after it, on that day too, draws none. Mutations:
/// the card drawing no separator; the message after it keeping its own.
#[test]
fn a_card_on_a_new_day_heads_it_and_the_message_after_it_does_not() {
    let mut model = UiModel::new();
    model.received(message(10, "yesterday's message", NOW - DAY));
    model.card_received(Proposal {
        received_at: NOW - 2 * MINUTE,
        ..proposal(1, P, card("Ada", false), context())
    });
    model.received(message(11, "today's message", NOW));
    let view = conversation(&mut model);
    assert_eq!(labelled(&view, text(UiText::Yesterday)).len(), 1);
    let today = labelled(&view, text(UiText::Today));
    assert_eq!(today.len(), 1, "one separator for today");
    let today = today[0].absolute_position().y;
    let card = card_top(&view);
    assert!(top_of(&view, "yesterday's message") < today);
    assert!(today < card + 40.0 && card < top_of(&view, "today's message"));
    let proposal_heading = top_of(&view, "This peer says they are");
    assert!(today < proposal_heading, "the separator above the card");
}

/// Look acceptance 8 where a card meets a day change: a card that opens a
/// day before yesterday draws the whole date above it, and the next
/// message, a day later, draws its own whole date. Mutations: either
/// separator site (`card_places`, the message after a card) through a
/// weekday alone.
#[test]
fn a_card_before_yesterday_and_the_message_after_it_read_whole_dates() {
    let mut model = UiModel::new();
    model.card_received(Proposal {
        received_at: NOW - 4 * DAY,
        ..proposal(1, P, card("Ada", false), context())
    });
    model.received(message(11, "wednesday's message", NOW - 3 * DAY));
    let view = conversation(&mut model);
    // NOW is Saturday 24 October 2026.
    let tuesday = labelled(&view, "Tuesday, 20 October 2026");
    let wednesday = labelled(&view, "Wednesday, 21 October 2026");
    assert_eq!((tuesday.len(), wednesday.len()), (1, 1));
    assert!(tuesday[0].absolute_position().y < card_top(&view) + 40.0);
    assert!(wednesday[0].absolute_position().y < top_of(&view, "wednesday's message"));
}

/// Look note section 9 and contact-cards acceptance 30: a card's
/// `CardReceivedAt` time of day is filled with a no-break space, so its
/// line holds it as one unit, and its date is whole, `DateFull`, for a
/// card received today too: received at NOW, 12:00 UTC, set to 12 hours
/// before the 900 px conversation is drawn, its row draws "Card received
/// Saturday, 24 October 2026 at 12:00\u{a0}PM", and a screen reader is given
/// it with a plain space, "... at 12:00 PM". It holds the filled value, not a
/// drawn wrap. Mutations: the `{time}` without `unbroken`; `Drawn.spoken`
/// passing the no-break space on.
#[test]
fn a_cards_received_time_is_drawn_unbroken() {
    use interweave_human_ui_slint::TouchSettings;
    let mut model = UiModel::new();
    model.card_received(Proposal {
        received_at: NOW,
        ..proposal(1, P, card("Ada", false), context())
    });
    // The phone's 12-hour setting before the conversation is drawn.
    let mut view = view();
    view.set_touch_settings(TouchSettings {
        hour24: false,
        ..TouchSettings::default()
    });
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(900.0, 2400.0));
    let _ = shown(&mut view, &mut model, P);
    settle();
    let line = |time: &str| {
        fill(
            text(UiText::CardReceivedAt),
            &[("date", "Saturday, 24 October 2026"), ("time", time)],
        )
    };
    let row = view
        .window()
        .get_proposals()
        .row_data(0)
        .expect("a card row");
    assert_eq!(row.received.as_str(), line("12:00\u{a0}PM"), "drawn");
    assert!(shows(&view, &line("12:00 PM")), "read plain");
    assert!(!shows(&view, &line("12:00\u{a0}PM")), "never read unbroken");
}

/// Contact-cards section 5.4 and look note section 9: a card row's
/// `CardReceivedAt` time is the time of day as a bubble shows it, so it
/// follows the platform's 12- or 24-hour setting at the next render, as
/// the list's times do -- there and back -- never keeping the form it was
/// first drawn in: received at NOW, 12:00 UTC, in the 900 px conversation,
/// it is read "Card received Saturday, 24 October 2026 at 12:00", then "...
/// at 12:00 PM", then "... at 12:00" again. Mutation: the proposal rows
/// rebuilt only when the cards or their places change.
#[test]
fn a_cards_received_time_follows_the_hour_setting() {
    use interweave_human_ui_slint::TouchSettings;
    let mut model = UiModel::new();
    model.card_received(Proposal {
        received_at: NOW,
        ..proposal(1, P, card("Ada", false), context())
    });
    let mut view = conversation(&mut model);
    let line = |time: &str| {
        fill(
            text(UiText::CardReceivedAt),
            &[("date", "Saturday, 24 October 2026"), ("time", time)],
        )
    };
    assert!(shows(&view, &line("12:00")), "24-hour until told");
    for (hour24, time) in [(false, "12:00 PM"), (true, "12:00")] {
        view.set_touch_settings(TouchSettings {
            hour24,
            ..TouchSettings::default()
        });
        let _ = intents(&mut view, &mut model);
        settle();
        assert!(
            shows(&view, &line(time)),
            "{time:?} once the setting is {hour24}"
        );
    }
}

/// A card's whole-date separator at a large text size in a narrow window
/// keeps the room of its wrapped lines inside the window, above the card:
/// its space is measured at the width it is drawn at. Mutation: its
/// `day-measure` without `width: root.width`, which leaves one line's
/// room for two. That the drawn Text wraps in that room is seen
/// rendered, not here: the testing backend gives no drawn text's extent.
#[test]
fn a_cards_separator_wraps_above_it_at_a_large_text_size() {
    const WIDTH: f32 = 360.0;
    let mut model = UiModel::new();
    model.card_received(Proposal {
        received_at: NOW - 4 * DAY,
        ..proposal(1, P, card("Ada", false), context())
    });
    let view = conversation(&mut model);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(WIDTH, 2400.0));
    // A phone-wide window draws at the phone's 14 px, the 100 % that the
    // 42 px below is three times; left at the toolkit's 12 px, one line
    // measured short of a phone's.
    common::phone_text(view.window().window());
    settle();
    let one_line = labelled(&view, "Tuesday, 20 October 2026")[0].size().height;
    // 300 % of the default 14 px.
    i_slint_core::window::WindowInner::from_pub(view.window().window())
        .context()
        .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(42.0)));
    settle();
    let day = labelled(&view, "Tuesday, 20 October 2026");
    assert_eq!(day.len(), 1, "one separator");
    let (at, size) = (day[0].absolute_position(), day[0].size());
    assert!(
        at.x >= -0.5 && at.x + size.width <= WIDTH + 0.5,
        "inside the window: {at:?} {size:?}"
    );
    // Three times the text on one line is three times the height: more
    // than four is a second line's room.
    assert!(
        size.height > 4.0 * one_line,
        "two lines' room: {size:?} against {one_line} at 100 %"
    );
    assert!(
        at.y + size.height <= card_top(&view) + 0.5,
        "above the card: {at:?} {size:?}, card at {}",
        card_top(&view)
    );
}

/// A card that arrived before every message is drawn above them, and the
/// first message, on its day, draws no separator. Mutation: the cards
/// before the first message dropped.
#[test]
fn a_card_before_every_message_is_drawn_above_them() {
    let mut model = UiModel::new();
    model.card_received(Proposal {
        received_at: NOW - 2 * MINUTE,
        ..proposal(1, P, card("Ada", false), context())
    });
    model.received(message(10, "the first message", NOW));
    let view = conversation(&mut model);
    assert!(card_top(&view) < top_of(&view, "the first message"));
    assert_eq!(
        labelled(&view, text(UiText::Today)).len(),
        1,
        "one separator"
    );
}

/// A message leaving -- hidden, its space closing -- holds no card: the
/// card that followed it is drawn after the message before it, and stays
/// in view while the row closes rather than closing with it. Mutation: a
/// leaving row holding the cards that follow it.
#[test]
fn a_card_after_a_leaving_message_stays_while_the_row_closes() {
    let mut model = UiModel::new();
    model.received(message(10, "the message that stays", NOW - 3 * MINUTE));
    model.received(message(11, "the message hidden", NOW - 2 * MINUTE));
    for n in [10, 11] {
        model.read(row(n));
    }
    model.card_received(Proposal {
        received_at: NOW - MINUTE,
        ..proposal(1, P, card("Ada", false), context())
    });
    let mut view = conversation(&mut model);
    let hidden = model.messages(&direct(P))[1].key;
    model.hide(hidden);
    view.render(&model);
    for frame in 0..20 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
        let cards: Vec<ElementHandle> =
            ElementHandle::find_by_element_type_name(view.window(), "ProposalCard").collect();
        assert_eq!(cards.len(), 1, "frame {frame}: the card is drawn");
        assert!(
            top_of(&view, "the message that stays") < cards[0].absolute_position().y,
            "frame {frame}: after the message before it"
        );
    }
}

/// Contact-cards design 5.2: a valid Save closes Your card back to where
/// it was opened from -- on a phone, from the app options, the Chats list,
/// with focus back on the app options button -- as Back does. Seen on the
/// Pixel: a page titled "Select a conversation" with nothing on it.
/// Mutation: Save closing the page without showing the list.
#[test]
fn saving_your_card_closes_it_back_to_the_list() {
    let (mut view, mut model) = own_editor(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    assert!(
        !view.window().get_list_shown(),
        "control: the page covers the list"
    );
    view.window().set_own_given("Augusta".into());
    press(&view, text(UiText::Save));
    let raised = intents(&mut view, &mut model);
    settle();
    assert!(
        raised
            .iter()
            .any(|i| matches!(i, Intent::SetOwnCard { name, .. } if name == "Augusta")),
        "saved: {raised:?}"
    );
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "open until the store has written it"
    );
    let raised = save_ends(&mut view, &mut model, OwnSaveEnd::Written);
    // The page left as Back leaves it: its key step closed too.
    assert!(raised.contains(&Intent::CloseKeyStep), "{raised:?}");
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::None
    );
    assert!(
        view.window().get_list_shown(),
        "the Chats list, not an empty page"
    );
    assert_eq!(view.window().get_focus_id(), "app-options");
}

/// Contact-cards design 5.2 field 1: the photo buttons stand under the
/// circle, and what could not be used under them -- seen on the Pixel in
/// a column beside the circle (ux-designer's review of #449). Mutation:
/// the buttons beside the circle again.
#[test]
fn the_photo_buttons_and_the_unusable_line_stand_under_the_circle() {
    let (mut view, mut model) = own_editor(ada(
        true,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    // A picked image that cannot be used, as the root runs it.
    pick(&mut view, &mut model, Some(vec![1, 2, 3]));
    for event in view.take_events(&model) {
        if let ViewEvent::Intent(Intent::ChooseOwnPhoto(_)) = event {
            let seq = model.own_photo_chosen();
            model.own_photo_prepared(seq, None);
        }
    }
    view.render(&model);
    settle();
    let circle = bounds(&view, text(UiText::CardPhotoLabel));
    let change = bounds(&view, text(UiText::ChangePhoto));
    let remove = bounds(&view, text(UiText::RemovePhoto));
    let unusable = bounds(&view, text(UiText::PhotoUnusable));
    assert!(circle.3 <= change.1, "Change photo under the circle");
    assert!(change.3 <= remove.1, "Remove photo under Change photo");
    assert!(
        remove.3 <= unusable.1,
        "the unusable line under the buttons"
    );
}

/// Contact-cards design 5.2 field 1 and 5.1: the own initials are on the
/// identity's hue, its `EndpointId`'s, known from the start -- so the circle
/// keeps its colour when the `PeerId` becomes known (seen on the Pixel: teal
/// before the first Save, amber after). Mutation: the hue taken from the
/// `PeerId`, teal while it is unknown.
#[test]
fn the_own_initials_keep_the_identitys_hue() {
    // The derived id of "human" is one that picks amber (measured; the
    // derived id of "work" picks teal, which would not tell the two apart).
    let own = endpoint_id("human");
    let identity = |peer_known: bool| IdentityView {
        endpoint: own.clone(),
        peer: peer_known.then(|| peer(Q)),
        ..ada(
            false,
            interweave_human_ui_model::OwnKey::Ready {
                fingerprint: "0123456789abcdef".to_owned(),
            },
        )
    };
    let (mut view, mut model) = own_editor(identity(false));
    let before = view.window().get_own_hue();
    model.identity_shown(identity(true));
    view.render(&model);
    let _ = intents(&mut view, &mut model);
    assert_eq!(
        view.window().get_own_hue(),
        before,
        "unchanged once the PeerId is known"
    );
    // "human"'s derived id picks amber by section 5.1's rule; teal is what
    // an unknown PeerId gave.
    assert_ne!(
        before, 0,
        "the identity's own hue, not teal for want of a PeerId"
    );
}

/// A message heading a day leaves while a card of that day follows it:
/// the card moves up under the message before, heads the day itself, and
/// the leaving row no longer hands the day's separator over -- one
/// separator is read for the day throughout (swipe spec section 5).
/// Mutation: the leaving row keeping its hand-over.
#[test]
fn a_card_that_moves_up_takes_its_days_separator_from_a_leaving_row() {
    let mut model = UiModel::new();
    model.received(message(10, "yesterday's message", NOW - DAY));
    model.received(message(11, "the message hidden", NOW - 3 * MINUTE));
    model.received(message(12, "the message after", NOW));
    for n in [10, 11, 12] {
        model.read(row(n));
    }
    model.card_received(Proposal {
        received_at: NOW - 2 * MINUTE,
        ..proposal(1, P, card("Ada", false), context())
    });
    let mut view = conversation(&mut model);
    assert_eq!(labelled(&view, text(UiText::Today)).len(), 1, "control");
    let hidden = model.messages(&direct(P))[1].key;
    model.hide(hidden);
    view.render(&model);
    for frame in 0..20 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(16));
        assert_eq!(
            labelled(&view, text(UiText::Today)).len(),
            1,
            "frame {frame}: one separator read for today"
        );
    }
}

/// The other order: the card came BEFORE the leaving message, so it moves
/// past nothing and heads no day of the leaving row's. The leaving row
/// keeps handing its separator over, and the message after it draws none
/// of its own while it closes -- one separator shows for the day and
/// changes hands where it stands (swipe spec section 5). Mutation: the
/// hand-over dropped whenever a card precedes the next message.
#[test]
fn a_card_before_a_leaving_row_leaves_its_hand_over_alone() {
    let mut model = UiModel::new();
    model.received(message(10, "yesterday's message", NOW - DAY));
    model.received(message(11, "the message hidden", NOW - 3 * MINUTE));
    model.received(message(12, "the message after", NOW));
    for n in [10, 11, 12] {
        model.read(row(n));
    }
    model.card_received(Proposal {
        received_at: NOW - DAY + MINUTE,
        ..proposal(1, P, card("Ada", false), context())
    });
    let mut view = conversation(&mut model);
    let hidden = model.messages(&direct(P))[1].key;
    model.hide(hidden);
    view.render(&model);
    let rows = view.window().get_messages();
    let today = text(UiText::Today);
    let drawn: Vec<(bool, bool, String)> = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .map(|r| (r.leaving, r.hand_over, r.day.to_string()))
        .collect();
    assert!(
        drawn
            .iter()
            .any(|(leaving, hand_over, day)| *leaving && *hand_over && day == today),
        "the leaving row hands today over: {drawn:?}"
    );
    assert!(
        drawn
            .iter()
            .all(|(leaving, _, day)| *leaving || day != today),
        "no kept row draws today of its own meanwhile: {drawn:?}"
    );
}

/// Two rows leave together with a card between them: it moved up past
/// the first, not the second, which keeps handing its day's separator over,
/// and the message after them draws none meanwhile. Mutation: the hand-over
/// taken from every leaving row once a card passed the first.
#[test]
fn a_card_between_two_leaving_rows_takes_no_hand_over_from_the_later() {
    let mut model = UiModel::new();
    model.received(message(10, "yesterday's first", NOW - DAY - 10 * MINUTE));
    model.received(message(11, "yesterday's hidden", NOW - DAY - 5 * MINUTE));
    model.received(message(12, "today's hidden", NOW - 3 * MINUTE));
    model.received(message(13, "the message after", NOW));
    for n in [10, 11, 12, 13] {
        model.read(row(n));
    }
    model.card_received(Proposal {
        received_at: NOW - DAY,
        ..proposal(1, P, card("Ada", false), context())
    });
    let mut view = conversation(&mut model);
    let keys: Vec<_> = model.messages(&direct(P)).iter().map(|m| m.key).collect();
    model.hide(keys[1]);
    model.hide(keys[2]);
    view.render(&model);
    let rows = view.window().get_messages();
    let today = text(UiText::Today);
    let drawn: Vec<(bool, bool, String)> = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .map(|r| (r.leaving, r.hand_over, r.day.to_string()))
        .collect();
    assert!(
        drawn
            .iter()
            .any(|(leaving, hand_over, day)| *leaving && *hand_over && day == today),
        "the later leaving row still hands today over: {drawn:?}"
    );
    assert!(
        drawn
            .iter()
            .all(|(leaving, _, day)| *leaving || day != today),
        "no kept row draws today of its own meanwhile: {drawn:?}"
    );
}

/// A wide window: the conversation list beside the own card's editor,
/// which holds a change; the list's one row's title.
fn wide_editor_with_a_change() -> (View, UiModel, String) {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1200.0, 1600.0));
    record_picks(&mut view);
    let mut model = UiModel::new();
    model.identity_shown(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    model.received(message(10, "hello", NOW - MINUTE));
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::OwnCard
    );
    view.window().set_own_given("Grace".into());
    let title = view
        .window()
        .get_conversations()
        .row_data(0)
        .expect("a conversation")
        .title
        .to_string();
    (view, model, title)
}

/// Contact-cards design 5.2, "Leaving with unsaved changes": on a wide
/// layout, a conversation picked in the list beside the editor asks first.
/// Continue editing keeps the editor and its change, focus on the picked
/// row; Close without saving leaves the editor and opens the conversation.
/// Mutation: the pick not asking.
#[test]
fn a_conversation_picked_beside_the_editor_with_a_change_asks_first() {
    let (mut view, mut model, title) = wide_editor_with_a_change();
    let handle = view
        .window()
        .get_conversations()
        .row_data(0)
        .expect("a row")
        .handle;
    let pick = |view: &View| {
        labelled(view, &title)[0].invoke_accessible_default_action();
        settle();
    };
    pick(&view);
    assert!(view.window().get_own_discard_open(), "asked");
    let _ = intents(&mut view, &mut model);
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "the editor stays while it asks"
    );
    press(&view, text(UiText::KeepEditing));
    settle();
    assert!(!view.window().get_own_discard_open());
    assert_eq!(view.window().get_own_given(), "Grace", "nothing lost");
    assert_eq!(
        view.window().get_focus_id().as_str(),
        format!("conversation:{handle}"),
        "focus on the picked row"
    );

    pick(&view);
    press(&view, text(UiText::DiscardChanges));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::None,
        "the editor left"
    );
    assert_eq!(
        view.window().get_header_title().as_str(),
        title,
        "the conversation open"
    );
}

/// The same for a page opened from the app options in the editor's place:
/// Continue editing sends focus to the app options button, the menu item
/// being gone; Close without saving opens the page. Mutations: Trust,
/// Peers or Contacts not asking; Close without saving not going on.
#[test]
fn a_page_from_the_app_options_with_a_change_asks_first() {
    let (mut view, mut model, _) = wide_editor_with_a_change();
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::TrustHeading));
    settle();
    assert!(view.window().get_own_discard_open(), "Trust asks");
    press(&view, text(UiText::KeepEditing));
    settle();
    assert!(!view.window().get_trust_page(), "Trust not opened");
    assert_eq!(view.window().get_focus_id().as_str(), "app-options");

    // Peers, a page added after the design's list, by its rule.
    press(&view, text(UiText::AppOptions));
    press_last(&view, text(UiText::PeersTitle));
    settle();
    assert!(view.window().get_own_discard_open(), "Peers asks");
    press(&view, text(UiText::KeepEditing));
    settle();

    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::ContactsTitle));
    settle();
    assert!(view.window().get_own_discard_open(), "Contacts asks");
    press(&view, text(UiText::DiscardChanges));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contacts,
        "Contacts open in its place"
    );
}

/// Your card from the app options while the editor is open leaves
/// nothing: the editor stays with its change, nothing is asked, and focus
/// goes where the page's opening puts it. Mutation: the page reopened.
#[test]
fn your_card_while_its_editor_is_open_leaves_nothing() {
    let (mut view, mut model, _) = wide_editor_with_a_change();
    press(&view, text(UiText::AppOptions));
    // The menu's item, after the page's own title of the same words.
    press_last(&view, text(UiText::OwnCardTitle));
    assert!(
        !view.window().get_chats_menu_open(),
        "control: the item was pressed"
    );
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(!view.window().get_own_discard_open(), "nothing asked");
    assert_eq!(view.window().get_own_given(), "Grace", "its change kept");
    assert_eq!(view.window().get_focus_id().as_str(), "cards-title");
}

/// A Tab from one text field to the next draws the ring on the second
/// when the first took focus by a call: a text field is told no focus
/// reason, so only the window's `KeyboardScope` sees that Tab (#546 F1).
/// Mutation: the scope's capture setting no keyboard mode.
#[test]
fn tab_between_name_fields_after_a_focus_call_draws_the_ring() {
    let (view, _model) = own_editor(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    let window = view.window();
    window.set_focus_target("own-given".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    assert_eq!(view.window().get_focus_id(), "own-given", "control");
    assert!(
        common::shown_ring(view.window()).is_none(),
        "control: focus by a call draws no ring"
    );
    for (k, to) in [
        (slint::platform::Key::Tab, "own-surname"),
        (slint::platform::Key::Backtab, "own-given"),
    ] {
        key(&view, k);
        settle();
        assert_eq!(view.window().get_focus_id(), to, "{k:?}");
        assert!(common::shown_ring(view.window()).is_some(), "ring at {to}");
    }
}

/// On the desktop, Escape on a card page is its Back (contact-cards
/// design section 4): from an editor field with a change it asks, the
/// dialog's own Escape is Continue editing, and with nothing to lose it
/// closes the page. Mutation: the card pages taking no Escape.
#[test]
fn escape_on_a_card_page_is_its_back() {
    let (mut view, mut model) = own_editor(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    let window = view.window();
    window.set_focus_target("own-given".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    assert_eq!(view.window().get_focus_id(), "own-given", "control");
    view.window().set_own_given("Grace".into());
    key(&view, slint::platform::Key::Escape);
    settle();
    assert!(view.window().get_own_discard_open(), "Escape asks");
    key(&view, slint::platform::Key::Escape);
    settle();
    assert!(
        !view.window().get_own_discard_open(),
        "the dialog's Escape keeps editing"
    );
    assert_eq!(view.window().get_own_given(), "Grace");

    view.window().set_own_given("Ada".into());
    key(&view, slint::platform::Key::Escape);
    settle();
    assert!(!view.window().get_own_discard_open(), "nothing to lose");
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::None,
        "the page closed"
    );
}

/// #463 F1: an editor the share sheet opened, left by Close without saving
/// after a conversation was picked beside it, opens that conversation and
/// nothing else -- the way back to the sheet is Back's alone. Mutation:
/// Close without saving taking the editor's way back.
#[test]
fn closing_without_saving_after_a_pick_opens_no_share_sheet() {
    use interweave_human_ui_model::KeyProblem;
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1200.0, 1600.0));
    let mut model = UiModel::new();
    model.identity_shown(keyless(KeyProblem::DirUnsafe {
        folder: "/home/ada/.local/state/interweave/default/identity-keys".to_owned(),
    }));
    model.received(message(10, "from the first", NOW - 2 * MINUTE));
    model.received(interweave_human_client_api::Received {
        origin: interweave_human_client_api::Origin::Direct {
            peer: peer(R),
            endpoint: human(),
        },
        ..message(11, "from the second", NOW - MINUTE)
    });
    let _ = shown(&mut view, &mut model, P);
    press(&view, text(UiText::MoreOptions));
    press_overflow_share(&view);
    let _ = intents(&mut view, &mut model);
    settle();
    press(&view, text(UiText::KeyOpenCard));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "control: the editor, from the sheet"
    );
    view.window().set_own_given("Grace".into());
    let rows = view.window().get_conversations();
    let second = (0..rows.row_count())
        .filter_map(|i| rows.row_data(i))
        .find(|r| r.title.as_str() != view.window().get_header_title().as_str())
        .expect("the other conversation")
        .title
        .to_string();
    labelled(&view, &second)[0].invoke_accessible_default_action();
    settle();
    assert!(view.window().get_own_discard_open(), "asked");
    press(&view, text(UiText::DiscardChanges));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_header_title().as_str(),
        second,
        "the conversation picked"
    );
    assert!(!view.window().get_share_open(), "no share sheet over it");
}

/// #463 F3 on a contact's overflow (contact-cards design sections 4 and
/// 6.3, identities section 11's keys): Escape, Back and a press outside
/// close its menu with nothing chosen, the contact's page stays, and focus
/// goes back to the overflow button. Mutations: Back closing the page
/// under the open menu; Escape leaving focus in the closed menu; the
/// scrim's press not closing it.
#[test]
fn a_contacts_overflow_menu_closes_on_escape_back_and_a_press_outside() {
    let mut view = view();
    let mut model = UiModel::new();
    model.contacts_listed(vec![contact("c1", "Ada", P)]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    for how in ["escape", "back", "a press outside"] {
        press(&view, text(UiText::ContactOptions));
        settle();
        assert!(
            view.window().get_contact_menu_open(),
            "{how}: control: open"
        );
        assert_eq!(focus(&view), "contact-delete", "{how}: its first item");
        match how {
            "escape" => key(&view, slint::platform::Key::Escape),
            "back" => assert!(view.window().invoke_handle_back()),
            // Beside the menu, over the page: the scrim takes it.
            _ => tap_at(&view, (4.0, 200.0)),
        }
        assert!(
            intents(&mut view, &mut model).is_empty(),
            "{how}: nothing done"
        );
        settle();
        assert!(!view.window().get_contact_menu_open(), "{how}: closed");
        assert!(
            !shows(&view, text(UiText::DeleteContact)),
            "{how}: its item gone"
        );
        assert_eq!(
            view.window().get_cards_page(),
            interweave_human_ui_slint::CardsPage::Contact,
            "{how}: the contact's page stays"
        );
        assert_eq!(focus(&view), "contact-options", "{how}: on its button");
    }
}

/// #463 F2: the no-reach notice's Peers action asks too, and Continue
/// editing puts focus back on that action, which is still there -- the
/// app options button is only for a menu item gone with its menu.
/// Mutation: the notice's way taking the app options button's return.
#[test]
fn continue_editing_after_the_no_reach_notice_refocuses_its_action() {
    let (mut view, mut model, _) = wide_editor_with_a_change();
    let _ = model.trust_settings_mut().opened();
    model
        .trust_settings_mut()
        .read(Ok(interweave_human_client_api::TrustList {
            local_peer: Some(peer(Q)),
            allowed: Vec::new(),
        }));
    let _ = model.read_addresses();
    model.addresses_read(Ok(interweave_human_client_api::AddressList::default()));
    view.render(&model);
    settle();
    assert!(view.window().get_no_reach_shown(), "control: the notice");
    let window = view.window();
    window.set_focus_target("no-reach-peers".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "no-reach-peers",
        "control: on it"
    );
    key(&view, slint::platform::Key::Return);
    settle();
    assert!(
        view.window().get_own_discard_open(),
        "the notice's Peers asks"
    );
    press(&view, text(UiText::KeepEditing));
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "no-reach-peers",
        "focus back on it"
    );
    let _ = intents(&mut view, &mut model);
}

/// Close without saving goes on to the page asked: Trust from the app
/// options opens Trust. Mutation: the Trust branch dropped or swapped.
#[test]
fn closing_without_saving_on_the_way_to_trust_opens_trust() {
    let (mut view, mut model, _) = wide_editor_with_a_change();
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::TrustHeading));
    settle();
    press(&view, text(UiText::DiscardChanges));
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(view.window().get_trust_page(), "Trust open");
    assert!(!view.window().get_peers_page());
}

/// The same for Peers. Mutation: the Peers branch dropped or swapped.
#[test]
fn closing_without_saving_on_the_way_to_peers_opens_peers() {
    let (mut view, mut model, _) = wide_editor_with_a_change();
    press(&view, text(UiText::AppOptions));
    press_last(&view, text(UiText::PeersTitle));
    settle();
    press(&view, text(UiText::DiscardChanges));
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(view.window().get_peers_page(), "Peers open");
    assert!(!view.window().get_trust_page());
}

/// The fixture's test-only key, as the card parser reads it from the
/// fixture's valid vector, and the fingerprint the vector states.
fn fixture_key() -> ([u8; 32], String) {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../fixtures/human-chat-v2/human-chat-v2-contact-card.json"
    ))
    .expect("the fixture");
    let vector = &fixture["vectors"][0];
    let route_peer = peer(vector["received_on"]["peer_id"].as_str().expect("peer"));
    let route_endpoint = EndpointId::parse_derived(
        vector["received_on"]["source_endpoint"]
            .as_str()
            .expect("e"),
    )
    .expect("endpoint");
    let envelope = serde_json::to_string(&vector["envelope"]).expect("json");
    let Classified::Card(card) = classify(
        &envelope,
        CardRoute {
            source_peer: &route_peer,
            source_endpoint: &route_endpoint,
        },
    ) else {
        panic!("the fixture's first vector is a valid card");
    };
    let fingerprint = vector["signer"]["fingerprint_hex"]
        .as_str()
        .expect("fingerprint")
        .to_owned();
    (card.identity_key, fingerprint)
}

/// Section 13 bullets 27 and 28: the identity page and the contact page
/// show the fingerprint ADR-0063 decision 1 defines beside the `PeerId` --
/// for the fixture's test key, the vector's -- and a typed route shows no
/// fingerprint and nothing shaped like one. Mutation: the fingerprint
/// label drawn for a route without one.
#[test]
fn the_fingerprint_shows_beside_the_peer_id_and_a_typed_route_shows_none() {
    let (key, vector) = fixture_key();
    let fingerprint = interweave_human_store::identity_key::Fingerprint::of(&key).to_string();
    assert_eq!(
        fingerprint, vector,
        "the client's fingerprint is the vector's"
    );
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(IdentityView {
        endpoint: human(),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: false,
        photo: None,
        key: interweave_human_ui_model::OwnKey::Ready {
            fingerprint: fingerprint.clone(),
        },
        peer: Some(peer(P)),
        person_saved: true,
    });
    let mut carded = contact("c1", "Ada", Q);
    carded.routes[0].fingerprint = Some(fingerprint.clone());
    let mut typed = contact("c2", "Bob", P);
    typed.routes[0].fingerprint = None;
    typed.name_from_card = false;
    model.contacts_listed(vec![carded, typed]);
    view.render(&model);

    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    assert!(shows(&view, &fingerprint), "the identity page");
    assert!(shows(&view, P), "beside the PeerId");
    assert!(
        reading_index(&view, text(UiText::Fingerprint)) < reading_index(&view, P),
        "the fingerprint, then the PeerId"
    );

    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    open_contact(&mut view, &mut model, "Ada");
    assert!(shows(&view, &fingerprint), "the contact page");
    assert!(shows(&view, Q));

    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    open_contact(&mut view, &mut model, "Bob");
    assert!(shows(&view, P));
    assert!(
        !shows(&view, text(UiText::Fingerprint)),
        "a typed route: no fingerprint label"
    );
    let hexlike = |l: &str| l.len() == 16 && l.chars().all(|c| c.is_ascii_hexdigit());
    let found: Vec<String> = in_order(&view)
        .iter()
        .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
        .filter(|l| hexlike(l))
        .collect();
    assert!(found.is_empty(), "nothing shaped like one: {found:?}");
}

/// The Share under way ended as the facade side tells it, `made` or not,
/// and the root's loop run: the view draws the ending, then the take its
/// wake asks for runs.
fn share_ends(view: &mut View, model: &mut UiModel, made: bool) {
    model.share_ended(made);
    let _ = intents(view, model);
    settle();
    let _ = intents(view, model);
}

/// The sheet's primary, by its focus key: what it is read as.
fn primary_label(view: &View) -> String {
    ElementHandle::find_by_element_type_name(view.window(), "ActionButton")
        .find(|e| {
            e.accessible_label().is_some_and(|l| {
                l == text(UiText::ShareCardAction) || l == text(UiText::ShareCardSending)
            })
        })
        .and_then(|e| e.accessible_label())
        .map(|l| l.to_string())
        .unwrap_or_default()
}

/// Contact-cards §5.3, "After Share", and section 9 item 31 (b)'s end: the
/// sheet stays up from Share's press until the Share's row is made, then
/// closes, focus back on the overflow button that opened it, and what the
/// Share left goes with it (`ShareSheetLeft`). Mutations (as run):
/// `render_share_run` not closing on `Made` (`invoke_share_made` dropped)
/// -- fails on "made: closed"; the Slint press closing the sheet as
/// before (`close-share-to(true)` back in `pressed`) -- fails on "held
/// until it ends"; the owed `ShareSheetLeft` not raised -- fails on "the
/// model let go".
#[test]
fn the_sheet_closes_only_once_the_shares_row_is_made() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    sheet_from_the_overflow(&mut view, &mut model);
    press(&view, text(UiText::ShareCardAction));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ShareCard(direct(P))]
    );
    settle();
    assert!(view.window().get_share_open(), "held until it ends");
    assert!(view.window().get_share_running());
    share_ends(&mut view, &mut model, true);
    assert!(!view.window().get_share_open(), "made: closed");
    assert!(!view.window().get_share_running());
    assert_eq!(view.window().get_focus_id(), "more-options", "its opener");
    assert_eq!(
        model.share_state(),
        &interweave_human_ui_model::ShareState::Idle,
        "the model let go"
    );
}

/// Section 5.3, "While Share runs", and section 9 item 1's row for it: the
/// sheet is held -- Escape, Back, a tap on the scrim and Cancel leave it
/// up, a second Enter on Share asks nothing, Tab and Shift+Tab leave focus
/// where it was -- and drawn as it was when Share was chosen: a fit told
/// meanwhile changes nothing on it until the ending, which draws the new
/// form and its line together. Mutations (as run): the `share-running`
/// guard (`share-held` since) dropped from `close-share` -- fails on "Escape"; the sheet's Tab
/// interception dropped -- fails on "Tab" (focus leaves the sheet for
/// what is under the scrim); `render_share` drawing the form while
/// running -- fails on "a fit told mid-run draws nothing".
#[test]
fn a_running_share_holds_the_sheet() {
    use interweave_human_ui_model::CardFit;
    use slint::platform::Key;
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(ada(true, ready_key()));
    model.card_fit_told(CardFit::Fits);
    sheet_from_the_overflow(&mut view, &mut model);
    key(&view, Key::Tab);
    key(&view, Key::Tab);
    settle();
    assert_eq!(view.window().get_focus_id(), "share-confirm", "control");
    key(&view, Key::Return);
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ShareCard(direct(P))]
    );
    settle();
    key(&view, Key::Return);
    assert!(intents(&mut view, &mut model).is_empty(), "a second Enter");
    key(&view, Key::Escape);
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_share_open(), "Escape");
    assert!(view.back(), "Back is taken");
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_share_open(), "Back");
    tap_at(&view, (2.0, 2.0));
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_share_open(), "a tap on the scrim");
    press(&view, text(UiText::Cancel));
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_share_open(), "Cancel");
    for k in [Key::Tab, Key::Backtab, Key::Tab] {
        key(&view, k);
        settle();
        assert_eq!(view.window().get_focus_id(), "share-confirm", "Tab: {k:?}");
    }
    model.card_fit_told(CardFit::WithoutPhoto);
    let _ = intents(&mut view, &mut model);
    assert_eq!(
        view.window().get_share_action(),
        text(UiText::ShareCardAction),
        "a fit told mid-run draws nothing"
    );
    assert!(view.window().get_share_photo_goes());
    share_ends(&mut view, &mut model, false);
    assert!(view.window().get_share_open(), "not sent: still up");
    assert_eq!(
        view.window().get_share_action(),
        text(UiText::ShareCardWithoutPhoto),
        "the new form with the ending"
    );
    assert!(shows(&view, text(UiText::ShareCardNoPhoto)));
    assert_eq!(
        view.window().get_share_not_sent(),
        text(UiText::ShareCardNotSentChanged),
        "and its line"
    );
    assert_eq!(view.window().get_focus_id(), "share-not-sent");
}

/// Section 5.3, "While Share runs": the sheet is held from the press of
/// Share itself, not from the render after the root's wake has taken it.
/// Both roots take on a deferred wake (`ui_slint::defer`, a zero timer),
/// so an Escape, a Back, a tap on the scrim, Cancel or Edit your card the
/// window handles first must leave the sheet up, the Share going ahead,
/// and Tab must leave focus where it was. The hold passes to the running
/// Share and goes with its ending, and a sheet the root closed before the
/// take sends nothing, so a sheet is never left held with nothing
/// running. Mutations (as run): the press's `share-pressed = true`
/// dropped from the primary -- fails on "Escape before the take";
/// `render_share_run` not clearing `share-pressed` -- fails on "closable
/// once it ended"; `take_cards` not refusing a Share whose sheet is
/// closed -- fails on "closed before the take: nothing sent".
#[test]
fn the_sheet_is_held_from_the_press_before_the_take() {
    use slint::platform::Key;
    type Closer = (&'static str, fn(&mut View));
    let closers: [Closer; 5] = [
        ("Escape", |v| key(v, Key::Escape)),
        ("Back", |v| assert!(v.back(), "Back is taken")),
        ("a tap on the scrim", |v| tap_at(v, (2.0, 2.0))),
        ("Cancel", |v| press(v, text(UiText::Cancel))),
        ("Edit your card", |v| press(v, text(UiText::EditCard))),
    ];
    for (name, close) in closers {
        let mut view = view();
        let mut model = UiModel::new();
        model.identity_shown(sharer());
        sheet_from_the_overflow(&mut view, &mut model);
        press(&view, text(UiText::ShareCardAction));
        close(&mut view);
        assert!(
            view.window().get_share_open(),
            "{name} before the take: the sheet stays up"
        );
        assert_eq!(
            intents(&mut view, &mut model),
            vec![Intent::ShareCard(direct(P))],
            "{name} before the take: the Share goes ahead, and nothing else"
        );
        assert!(
            view.window().get_share_open(),
            "{name}: held after the take"
        );
        assert!(view.window().get_share_running(), "{name}: running");
        share_ends(&mut view, &mut model, false);
        assert!(view.window().get_share_open(), "{name}: not sent, still up");
        assert_eq!(
            view.window().get_share_not_sent(),
            text(UiText::ShareCardNotSent),
            "{name}: and its line"
        );
    }
    // Tab before the take: focus stays on the primary.
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    sheet_from_the_overflow(&mut view, &mut model);
    key(&view, Key::Tab);
    key(&view, Key::Tab);
    settle();
    assert_eq!(view.window().get_focus_id(), "share-confirm", "control");
    key(&view, Key::Return);
    key(&view, Key::Tab);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "share-confirm",
        "Tab before the take"
    );
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ShareCard(direct(P))],
        "Tab before the take: the Share goes ahead"
    );
    share_ends(&mut view, &mut model, false);
    press(&view, text(UiText::Cancel));
    let _ = intents(&mut view, &mut model);
    assert!(!view.window().get_share_open(), "closable once it ended");
    // A sheet the root closes between the press and the take -- a stop
    // -- sends nothing, and the sheet opened next is not held.
    let mut view = crate::view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    sheet_from_the_overflow(&mut view, &mut model);
    press(&view, text(UiText::ShareCardAction));
    view.close_share_at_stop();
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "closed before the take: nothing sent"
    );
    assert!(!view.window().get_share_open());
    press(&view, text(UiText::MoreOptions));
    press_overflow_share(&view);
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_share_open(), "opened again");
    press(&view, text(UiText::Cancel));
    let _ = intents(&mut view, &mut model);
    assert!(
        !view.window().get_share_open(),
        "not held: Cancel closes it"
    );
}

/// Section 5.3, "The network service stopping or starting under the
/// sheet", as ux-designer ruled on 2026-12-20: "closes at every stop"
/// covers a sheet behind the card page its own control opened. After a
/// stop -- the lock's, whose set-aside model shows the conversation
/// again, included -- Back from that page shows the conversation without
/// the sheet, focus never on the composer; and an opening the stop finds
/// still queued opens the page with no way back to the sheet. Mutations
/// (as run): `close_share_at_stop` keeping `return_to_share` -- fails on
/// "page open: no sheet after Back"; keeping a queued opening as it was
/// -- fails on "queued: no sheet after Back".
#[test]
fn a_stop_behind_the_card_page_lets_the_sheet_go() {
    for queued in [false, true] {
        for lock in [false, true] {
            let case = format!(
                "{}{}",
                if queued { "queued" } else { "page open" },
                if lock { ", lock" } else { "" }
            );
            let mut view = view();
            view.window()
                .window()
                .set_size(slint::PhysicalSize::new(900, 1600));
            let mut model = UiModel::new();
            model.identity_shown(nameless());
            sheet_from_the_overflow(&mut view, &mut model);
            press(&view, text(UiText::CreateCard));
            if !queued {
                let _ = intents(&mut view, &mut model);
                settle();
                assert_eq!(
                    view.window().get_cards_page(),
                    interweave_human_ui_slint::CardsPage::OwnCard,
                    "{case}: control: the card page"
                );
            }
            view.close_share_at_stop();
            let mut stopped = UiModel::new();
            stopped.identity_shown(nameless());
            let shown = if lock { &mut model } else { &mut stopped };
            let _ = intents(&mut view, shown);
            settle();
            assert_eq!(
                view.window().get_cards_page(),
                interweave_human_ui_slint::CardsPage::OwnCard,
                "{case}: the card page"
            );
            press(&view, text(UiText::BackToConversations));
            let _ = intents(&mut view, shown);
            settle();
            let _ = intents(&mut view, shown);
            assert!(
                !view.window().get_share_open(),
                "{case}: no sheet after Back"
            );
            assert_eq!(
                view.window().get_cards_page(),
                interweave_human_ui_slint::CardsPage::None,
                "{case}: the page left"
            );
            assert_ne!(
                view.window().get_focus_id(),
                "composer",
                "{case}: never the composer"
            );
        }
    }
}

/// Section 5.3: from 400 ms after Share is chosen, and not before, the
/// primary shows its progress and is read as `ShareCardSending`, until the
/// Share ends; an ending sooner shows none. Mutations (as run): the
/// threshold made 300 (`SHARE_PROGRESS_AFTER_MS`) -- fails at 399 ms; the
/// indicator kept after the ending (`late` not cleared) -- fails on "the
/// next Share starts without it".
#[test]
fn the_share_indicator_shows_from_400_ms() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    sheet_from_the_overflow(&mut view, &mut model);
    press(&view, text(UiText::ShareCardAction));
    let _ = intents(&mut view, &mut model);
    slint::platform::update_timers_and_animations();
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(399));
    slint::platform::update_timers_and_animations();
    assert_eq!(
        primary_label(&view),
        text(UiText::ShareCardAction),
        "at 399 ms"
    );
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1));
    slint::platform::update_timers_and_animations();
    assert_eq!(
        primary_label(&view),
        text(UiText::ShareCardSending),
        "at 400 ms"
    );
    share_ends(&mut view, &mut model, false);
    assert_eq!(primary_label(&view), text(UiText::ShareCardAction), "ended");
    focus_on(&view, "share-confirm");
    key(&view, slint::platform::Key::Return);
    let _ = intents(&mut view, &mut model);
    slint::platform::update_timers_and_animations();
    assert_eq!(
        primary_label(&view),
        text(UiText::ShareCardAction),
        "the next Share starts without it"
    );
}

/// Section 5.3, "A Share that sent nothing", and section 9 item 31 (a)
/// and (c): the sheet stays in its form, `ShareCardNotSent` shows above
/// the actions and has focus, and Enter there sends nothing; the line
/// stays across a visit to Edit your card and back, and goes when the
/// sheet closes by Cancel -- a sheet opened again shows none. Mutations
/// (as run): the line's focus request dropped -- fails on "focus on the
/// line"; `ShareSheetLeft` owed with the card page's way back held --
/// fails on "back from Edit your card: the line stays".
#[test]
fn a_share_that_sent_nothing_says_so_on_the_sheet_until_it_closes() {
    use slint::platform::Key;
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::PhysicalSize::new(900, 1600));
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    sheet_from_the_overflow(&mut view, &mut model);
    press(&view, text(UiText::ShareCardAction));
    let _ = intents(&mut view, &mut model);
    share_ends(&mut view, &mut model, false);
    assert!(view.window().get_share_open(), "the sheet stays");
    assert_eq!(
        view.window().get_share_action(),
        text(UiText::ShareCardAction),
        "in its form"
    );
    assert!(shows(&view, text(UiText::ShareCardNotSent)));
    assert_eq!(
        view.window().get_focus_id(),
        "share-not-sent",
        "focus on the line"
    );
    key(&view, Key::Return);
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "Enter sends nothing"
    );
    assert!(view.window().get_share_open());

    press(&view, text(UiText::EditCard));
    let _ = intents(&mut view, &mut model);
    settle();
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(view.window().get_share_open(), "control: back on the sheet");
    assert!(
        shows(&view, text(UiText::ShareCardNotSent)),
        "back from Edit your card: the line stays"
    );
    press(&view, text(UiText::Cancel));
    let _ = intents(&mut view, &mut model);
    assert!(!view.window().get_share_open());
    assert_eq!(
        model.share_state(),
        &interweave_human_ui_model::ShareState::Idle,
        "it goes with the sheet"
    );
    press(&view, text(UiText::MoreOptions));
    press_overflow_share(&view);
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(
        !shows(&view, text(UiText::ShareCardNotSent)),
        "none on a new sheet"
    );
}

/// The coordinator's correction to j343: a Share whose answer a stop took
/// away closes the sheet as Cancel does, focus on its opener, with no
/// line -- the store decides what the conversation shows. Mutation (as
/// run): `Lost` drawn as `NotSent` (the arm dropped from
/// `render_share_run`) -- fails on "closed".
#[test]
fn a_share_whose_answer_was_lost_closes_the_sheet_with_no_line() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    sheet_from_the_overflow(&mut view, &mut model);
    press(&view, text(UiText::ShareCardAction));
    let _ = intents(&mut view, &mut model);
    model.share_lost();
    let _ = intents(&mut view, &mut model);
    settle();
    let _ = intents(&mut view, &mut model);
    assert!(!view.window().get_share_open(), "closed");
    assert_eq!(view.window().get_share_not_sent(), "", "no line");
    assert_eq!(view.window().get_focus_id(), "more-options");
    assert_eq!(
        model.share_state(),
        &interweave_human_ui_model::ShareState::Idle
    );
}

/// The coordinator's correction to j343: the sheet names one
/// conversation, so when another is shown under it -- one that offers a
/// card too, as an Android notification opens -- it closes as Cancel
/// closes it, and its Share never goes to the conversation now shown.
/// Mutation (as run): the key check dropped from `render_share` -- fails
/// on "closed".
#[test]
fn the_sheet_closes_when_another_conversation_is_shown() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    sheet_from_the_overflow(&mut view, &mut model);
    view.select(direct(Q));
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(!view.window().get_share_open(), "closed");
    assert!(!view.window().get_share_from_offer());
    assert!(
        !shows(&view, text(UiText::ShareCardAction)),
        "no Share left to send to the conversation shown"
    );
}

/// Section 5.3, "The network service stopping or starting under the
/// sheet", and section 9 item 1's row and item 31 (i): at every stop the
/// root closes the sheet (`View::close_share_at_stop`, Android's
/// `ViewSide::take_stopped`) as Cancel closes it -- with no Share chosen,
/// with a Share running, and with `ShareCardNotSent` showing -- its line
/// going with it and focus on its opener, never the composer; the Share's
/// outcome is not told. After the lock's stop the set-aside model is
/// shown again, its Share lost or its line held: the sheet stays closed,
/// with no line, and what the model held of it is let go of. Mutation (as
/// run): `close_share_at_stop` closing nothing -- fails on "no Share: the
/// stop closes it" and on "the line: the stop closes it".
#[test]
fn the_sheet_closes_at_every_stop_and_the_kept_model_shows_none() {
    use interweave_human_ui_model::ShareState;
    for share in ["no Share", "running", "the line"] {
        for lock in [false, true] {
            let mut view = view();
            let mut model = UiModel::new();
            model.identity_shown(sharer());
            sheet_from_the_overflow(&mut view, &mut model);
            match share {
                "running" => {
                    press(&view, text(UiText::ShareCardAction));
                    let _ = intents(&mut view, &mut model);
                    settle();
                    assert!(view.window().get_share_running(), "control: running");
                }
                "the line" => {
                    press(&view, text(UiText::ShareCardAction));
                    let _ = intents(&mut view, &mut model);
                    share_ends(&mut view, &mut model, false);
                    assert!(
                        shows(&view, text(UiText::ShareCardNotSent)),
                        "control: the line"
                    );
                }
                _ => {}
            }
            // The stop: the stopped model's Share loses its answer
            // (`ModelSide::stopped`), the root closes the sheet, and the
            // window shows the model the stop makes.
            model.share_lost();
            view.close_share_at_stop();
            let mut stopped = UiModel::new();
            stopped.identity_shown(sharer());
            let _ = intents(&mut view, &mut stopped);
            settle();
            let _ = intents(&mut view, &mut stopped);
            assert!(
                !view.window().get_share_open(),
                "{share}: the stop closes it"
            );
            assert!(!view.window().get_share_running(), "{share}");
            assert_eq!(view.window().get_share_not_sent(), "", "{share}: no line");
            assert_eq!(
                view.window().get_focus_id(),
                "more-options",
                "{share}: its opener, never the composer"
            );
            if lock {
                // The lock's stop: the model set aside shown again.
                let _ = intents(&mut view, &mut model);
                settle();
                let _ = intents(&mut view, &mut model);
                assert!(
                    !view.window().get_share_open(),
                    "{share}: the kept model opens none"
                );
                assert_eq!(view.window().get_share_not_sent(), "", "{share}");
                assert!(!shows(&view, text(UiText::ShareCardNotSent)), "{share}");
                assert!(!view.window().get_own_discard_open(), "nothing asked");
                assert_eq!(
                    view.window().get_focus_id(),
                    "more-options",
                    "{share}: focus stays, never the composer"
                );
                assert_eq!(model.share_state(), &ShareState::Idle, "{share}: let go");
            }
        }
    }
}

/// A model made again under the sheet that no longer holds its running
/// Share -- the one a reattach to the hub makes, with no stop told --
/// closes the sheet as Cancel closes it, focus on its opener, telling
/// nothing (section 5.3). Mutation (as run): the arm closing the sheet
/// for a model that holds no Share dropped from `render_share_run` --
/// fails on "a model made again: closed".
#[test]
fn a_model_made_again_without_the_running_share_closes_the_sheet() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    sheet_from_the_overflow(&mut view, &mut model);
    press(&view, text(UiText::ShareCardAction));
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(view.window().get_share_running(), "control: running");
    let mut made = UiModel::new();
    made.identity_shown(sharer());
    let _ = intents(&mut view, &mut made);
    settle();
    let _ = intents(&mut view, &mut made);
    assert!(
        !view.window().get_share_open(),
        "a model made again: closed"
    );
    assert!(!view.window().get_share_running());
    assert_eq!(view.window().get_share_not_sent(), "", "no line");
    assert_eq!(view.window().get_focus_id(), "more-options", "its opener");
}

/// The sheet opened from the overflow of the conversation with `p`, its
/// first focus taken, as [`sheet_from_the_overflow`] opens P's.
fn sheet_over(view: &mut View, model: &mut UiModel, p: &str) {
    let _ = shown(view, model, p);
    press(view, text(UiText::MoreOptions));
    press_overflow_share(view);
    let _ = intents(view, model);
    settle();
    let _ = intents(view, model);
    assert!(view.window().get_share_open(), "the sheet is up");
}

/// Item 31 (l), the view's part: contact-cards §5.3, "One Share at a
/// time in an identity", the sheet opened over the conversation whose
/// Share still runs after its earlier sheet closed (a window made again,
/// whose model was told of the Share: `UiModel::share_carried`; §9's
/// acceptance row for it). The sheet shows that Share as "While Share
/// runs" says: its form drawn, held -- Escape and Back leave it up --
/// with focus on Share, which Enter cannot activate again; the model is
/// told the sheet shows it, so it holds what the app changes on its own;
/// and its ending is told there, as for any Share: made, the sheet
/// closes to its opener; not sent, the line, focused.
///
/// The form is the one drawn over the conversation before the sheet
/// opened: `render_share` draws it at every render while no Share is
/// followed, so a Share found under way needs no draw of its own.
///
/// Mutations (as run): `take_share_left_owed` not owing
/// `ShareSheetOpened` -- fails on "the model knows the sheet shows it";
/// the share-confirm button's `focus-wanted` removed from app.slint --
/// fails on "focus on Share". Not load-bearing here, as run: the focus
/// request of `render_share_run` and the opening timer's share-confirm
/// branch in app.slint, each dropped alone and both dropped, all pass --
/// with no request for Share, the timer asks for Cancel, which is
/// disabled while held and unfocused, and focus goes on to Share. They
/// stay so that focus on Share does not rest on that.
#[test]
fn a_sheet_opened_over_a_running_share_shows_it_held_with_focus_on_share() {
    use slint::platform::Key;
    for made in [true, false] {
        let mut view = view();
        let mut model = UiModel::new();
        model.identity_shown(sharer());
        model.share_carried(&direct(P), false);
        sheet_over(&mut view, &mut model, P);
        assert!(view.window().get_share_running(), "made {made}: held");
        assert!(
            model.share_state().shown_running(),
            "made {made}: the model knows the sheet shows it"
        );
        assert_eq!(
            view.window().get_share_action(),
            text(UiText::ShareCardAction),
            "made {made}: its form drawn"
        );
        assert_eq!(
            view.window().get_focus_id(),
            "share-confirm",
            "made {made}: focus on Share"
        );
        key(&view, Key::Return);
        assert!(
            intents(&mut view, &mut model).is_empty(),
            "made {made}: Enter sends nothing more"
        );
        key(&view, Key::Escape);
        let _ = intents(&mut view, &mut model);
        assert!(view.back(), "Back is taken");
        let _ = intents(&mut view, &mut model);
        assert!(view.window().get_share_open(), "made {made}: Escape, Back");
        share_ends(&mut view, &mut model, made);
        if made {
            assert!(!view.window().get_share_open(), "made: closed");
            assert_eq!(view.window().get_focus_id(), "more-options", "its opener");
        } else {
            assert!(view.window().get_share_open(), "not sent: still up");
            assert_eq!(
                view.window().get_share_not_sent(),
                text(UiText::ShareCardNotSent)
            );
            assert_eq!(view.window().get_focus_id(), "share-not-sent");
        }
    }
}

/// Contact-cards §5.3, "One Share at a time in an identity", with the
/// Share's answer applied between the render that finds the sheet over
/// it and the take that tells the model the sheet shows it
/// (`ShareSheetOpened`, asked at a zero-delay wake): the sheet showed the
/// Share running, so its ending is told there as for any Share -- made,
/// the sheet closes to its opener; not sent, it stays with the line
/// focused -- and not closed as Cancel closes it. As #954's head did:
/// the model, not yet told, ended the Share with nothing to tell, and the
/// next render closed the sheet as Cancel closes it.
///
/// Mutations (as run, 2026-12-21): `take_share_left_owed` not owing
/// `ShareSheetOpened` for an ending kept unshown -- fails on "made:
/// closed"; `render_share_run` not holding a found sheet until that take
/// -- fails on "not sent: still up"; the opening timer's branch for the
/// line dropped from app.slint -- fails on focus, `share-cancel` for
/// `share-not-sent` (the line was drawn before the sheet's first focus
/// was taken, which then asked for Cancel).
#[test]
fn a_share_answered_before_the_sheet_over_it_is_told_is_told_its_ending() {
    for made in [true, false] {
        let mut view = view();
        let mut model = UiModel::new();
        model.identity_shown(sharer());
        model.share_carried(&direct(P), false);
        let _ = shown(&mut view, &mut model, P);
        press(&view, text(UiText::MoreOptions));
        press_overflow_share(&view);
        // The root's turn: its take, with no sheet rendered yet to owe
        // anything, then the render that finds the Share under way.
        assert!(
            view.take_events(&model).is_empty(),
            "made {made}: the take before the opening render owes nothing"
        );
        view.render(&model);
        assert!(
            view.window().get_share_open(),
            "made {made}: the sheet is up"
        );
        assert!(
            view.window().get_share_running(),
            "made {made}: control: the sheet shows the Share running"
        );
        assert!(
            !model.share_state().shown_running(),
            "made {made}: control: the model not yet told"
        );
        // The answer, applied before the wake's take.
        model.share_ended(made);
        view.render(&model);
        let _ = intents(&mut view, &mut model);
        settle();
        let _ = intents(&mut view, &mut model);
        settle();
        let _ = intents(&mut view, &mut model);
        if made {
            assert!(!view.window().get_share_open(), "made: closed");
            assert_eq!(view.window().get_focus_id(), "more-options", "its opener");
            assert!(
                !model.share_sheet_holds(),
                "made: the ending let go of with the sheet"
            );
        } else {
            assert!(view.window().get_share_open(), "not sent: still up");
            assert_eq!(
                view.window().get_share_not_sent(),
                text(UiText::ShareCardNotSent),
                "not sent: the line"
            );
            assert_eq!(view.window().get_focus_id(), "share-not-sent");
        }
    }
}

/// Item 31 (l), the view's part: contact-cards §5.3, "One Share at a
/// time in an identity", a sheet opened over Q's conversation while the
/// identity's Share in P's runs. It shows its form as usual, with no
/// line and focus on Cancel; Share chosen there sends nothing and ends
/// at once as a Share that sent nothing: the sheet stays, with
/// `ShareCardNotSent` focused. P's Share ending changes nothing on Q's
/// sheet, and Share chosen on it after that runs as any Share does.
///
/// Mutations (as run): `render_share_run`'s arm for a line beside a
/// running Share removed -- fails on "the sheet stays" (the sheet closes
/// as Cancel closes it, as #941's head did); the line read from the
/// Share's own state alone (`ShareState::not_sent_line`) -- fails on
/// "the line".
#[test]
fn a_share_chosen_over_another_conversation_while_one_runs_shows_the_line() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    model.share_carried(&direct(P), false);
    sheet_over(&mut view, &mut model, Q);
    assert!(!view.window().get_share_running(), "Q's sheet is not held");
    assert_eq!(view.window().get_share_not_sent(), "", "no line");
    assert_eq!(view.window().get_focus_id(), "share-cancel");
    press(&view, text(UiText::ShareCardAction));
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "nothing sent while P's Share runs"
    );
    settle();
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_share_open(), "the sheet stays");
    assert_eq!(
        view.window().get_share_not_sent(),
        text(UiText::ShareCardNotSent),
        "the line"
    );
    assert_eq!(view.window().get_focus_id(), "share-not-sent");
    assert!(model.share_state().running_in(&direct(P)), "P's goes on");

    model.share_ended(true);
    let _ = intents(&mut view, &mut model);
    settle();
    let _ = intents(&mut view, &mut model);
    assert!(
        view.window().get_share_open(),
        "nothing changes on Q's sheet"
    );
    assert_eq!(
        view.window().get_share_not_sent(),
        text(UiText::ShareCardNotSent)
    );
    press(&view, text(UiText::ShareCardAction));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ShareCard(direct(Q))],
        "then Share runs"
    );
    settle();
    assert!(view.window().get_share_running());
    share_ends(&mut view, &mut model, true);
    assert!(!view.window().get_share_open(), "and closes once made");
}

/// Item 31 (l), the view's part: contact-cards §5.3, "A Share's ending
/// is told only on a sheet that showed that Share running". P's Share
/// ends as one that sent nothing while no sheet shows it; a sheet opened
/// over P afterwards shows its form with no line and focus on Cancel.
/// Two rules each hold it alone, so this view test is not the proof of
/// either: `UiModel::share_ended` ending an unshown Share with nothing to
/// tell (its own mutation fails ui-model's
/// `a_share_chosen_over_another_conversation_while_one_runs_sends_nothing_beside_it`),
/// and `take_share_left_owed` letting go of an ending while no sheet is
/// up. Mutation (as run): the first alone dropped -- passes here.
#[test]
fn a_share_that_ended_while_no_sheet_showed_it_leaves_no_line() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    model.share_carried(&direct(P), false);
    model.share_ended(false);
    sheet_over(&mut view, &mut model, P);
    assert!(!view.window().get_share_running());
    assert_eq!(view.window().get_share_not_sent(), "", "no line");
    assert_eq!(view.window().get_focus_id(), "share-cancel");
}

/// Contact-cards §5.3, ux's ruling on a sheet opened over a Share already
/// running (REPLY 01a296e3): Share shows its progress at once, named
/// `ShareCardSending`, from the opening render with no timer advanced --
/// never Share's label meanwhile, which would read as an offer of a
/// second Share. The 400 ms wait belongs to a press on the sheet alone:
/// a Share pressed on a sheet still shows Share's label at its first
/// render.
///
/// Mutations (as run): `render_share_run` not setting `share-found` --
/// fails on "at once"; app.slint's primary reading `share.late` alone for
/// its name -- fails on "at once" too; `take_cards` following a press as
/// `SheetShare::Found` -- fails on "a press waits".
#[test]
fn a_sheet_opened_over_a_running_share_shows_its_progress_at_once() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    model.share_carried(&direct(P), false);
    let _ = shown(&mut view, &mut model, P);
    press(&view, text(UiText::MoreOptions));
    press_overflow_share(&view);
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_share_running(), "control: held");
    assert_eq!(
        primary_label(&view),
        text(UiText::ShareCardSending),
        "at once"
    );

    // A press on a sheet: Share's label until the wait has run.
    let mut view = self::view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    sheet_from_the_overflow(&mut view, &mut model);
    press(&view, text(UiText::ShareCardAction));
    let _ = intents(&mut view, &mut model);
    assert!(
        view.window().get_share_running(),
        "control: pressed and held"
    );
    assert_eq!(
        primary_label(&view),
        text(UiText::ShareCardAction),
        "a press waits"
    );
}

/// Item 31 (l), the view's part: contact-cards §5.3 at 32b71d390, "A line
/// holds no change by itself". With P's Share running and no sheet
/// showing it, and Q's sheet showing the line of a Share chosen there, a
/// notification of the identity in front is carried out at once (the
/// model side holds nothing: app-core's
/// `a_notification_opened_while_a_beside_line_shows_goes_at_once`), and
/// the sheet closes only where the change takes Q's conversation away:
/// on a phone, where the identity's Chats take the conversation's place,
/// it closes with its line; beside the list, where the conversation
/// stays, the sheet and its line stay as they are.
///
/// Mutation (as run): `show_front_chats` closing the sheet as it queues
/// the opening, whatever the layout -- fails on "beside the list: it
/// stays".
#[test]
fn a_beside_sheet_closes_at_an_opening_only_when_its_conversation_goes() {
    for phone in [true, false] {
        let mut view = view();
        if phone {
            view.window()
                .window()
                .set_size(slint::LogicalSize::new(390.0, 1600.0));
            common::phone_text(view.window().window());
        }
        let mut model = UiModel::new();
        model.identity_shown(sharer());
        model.share_carried(&direct(P), false);
        sheet_over(&mut view, &mut model, Q);
        press(&view, text(UiText::ShareCardAction));
        let _ = intents(&mut view, &mut model);
        settle();
        let _ = intents(&mut view, &mut model);
        assert_eq!(
            view.window().get_share_not_sent(),
            text(UiText::ShareCardNotSent),
            "phone {phone}: control: Q's line"
        );
        view.show_front_chats();
        let _ = intents(&mut view, &mut model);
        settle();
        let _ = intents(&mut view, &mut model);
        if phone {
            assert!(!view.window().get_share_open(), "its Chats: closed");
            assert_eq!(view.window().get_share_not_sent(), "", "with its line");
        } else {
            assert!(view.window().get_share_open(), "beside the list: it stays");
            assert_eq!(
                view.window().get_share_not_sent(),
                text(UiText::ShareCardNotSent),
                "with its line"
            );
        }
    }
}

/// Section 5.3: the sheet is never shown over another identity's screen
/// -- a switch, a notification of another identity, or the identity in
/// front leaving the held list -- and it closes with its line, which the
/// new front's model knows nothing of and no later sheet shows. The
/// identity in front's own notification, which shows its Chats in the
/// conversation's place on a phone, closes it too. Two closes in
/// `render_share` each hold it alone -- the sheet closed when no
/// conversation offering it is shown, and the key check -- so dropping
/// one passes (as run); mutation (as run): both dropped -- fails on
/// "another identity: closed".
#[test]
fn the_sheet_closes_with_its_line_when_another_identity_or_chats_shows() {
    for front_chats in [false, true] {
        let mut view = view();
        view.window()
            .window()
            .set_size(slint::LogicalSize::new(390.0, 1600.0));
        common::phone_text(view.window().window());
        let mut model = UiModel::new();
        model.identity_shown(sharer());
        sheet_from_the_overflow(&mut view, &mut model);
        press(&view, text(UiText::ShareCardAction));
        let _ = intents(&mut view, &mut model);
        share_ends(&mut view, &mut model, false);
        assert!(
            shows(&view, text(UiText::ShareCardNotSent)),
            "control: the line"
        );
        if front_chats {
            view.show_front_chats();
            let _ = intents(&mut view, &mut model);
            settle();
            assert!(!view.window().get_share_open(), "its Chats: closed");
            assert_eq!(view.window().get_share_not_sent(), "");
            continue;
        }
        let _ = view.front_changed(&model);
        let mut other = UiModel::new();
        other.identity_shown(sharer());
        let _ = intents(&mut view, &mut other);
        settle();
        assert!(!view.window().get_share_open(), "another identity: closed");
        assert_eq!(view.window().get_share_not_sent(), "", "no line");
        // A sheet the new front opens shows none.
        sheet_from_the_overflow(&mut view, &mut other);
        assert!(!shows(&view, text(UiText::ShareCardNotSent)));
    }
}

/// A key that opened.
fn ready_key() -> interweave_human_ui_model::OwnKey {
    interweave_human_ui_model::OwnKey::Ready {
        fingerprint: "0123456789abcdef".to_owned(),
    }
}

/// Section 13 bullet 6: Share is offered in a direct conversation's menu
/// and never in a channel's; the sheet shows what goes and who gets it,
/// focus starts on Cancel, Cancel sends nothing, and Share sends this
/// conversation's card, the sheet closing once its row is made. Mutation:
/// Share offered in a channel, or the sheet's Share sent on open.
#[test]
fn share_shows_what_goes_first_and_sends_only_on_share_in_a_direct_conversation() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(IdentityView {
        endpoint: human(),
        name: "Ada Lovelace".to_owned(),
        given: "Ada".to_owned(),
        surname: Some("Lovelace".to_owned()),
        has_photo: false,
        photo: None,
        key: interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        peer: Some(peer(Q)),
        person_saved: true,
    });
    let _ = shown(&mut view, &mut model, P);
    press(&view, text(UiText::MoreOptions));
    press_overflow_share(&view);
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "opening the sheet sends nothing"
    );
    let title = model.drawn_title(&direct(P));
    assert!(shows(
        &view,
        &fill(text(UiText::ShareCardTitle), &[("title", &title)])
    ));
    assert!(shows(&view, &isolated("Ada Lovelace")), "what goes");
    settle();
    assert_eq!(view.window().get_focus_id(), "share-cancel");
    press(&view, text(UiText::Cancel));
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "Cancel sends nothing"
    );

    press(&view, text(UiText::MoreOptions));
    press_overflow_share(&view);
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "opening the sheet sends nothing"
    );
    press(&view, text(UiText::ShareCardAction));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ShareCard(direct(P))]
    );
    settle();
    assert!(view.window().get_share_open(), "held while it runs");
    share_ends(&mut view, &mut model, true);
    assert!(!view.window().get_share_open(), "closed once made");
    // The facade says it went; Details says when, as a date.
    model.card_shared(direct(P), NOW);
    view.render(&model);
    assert_eq!(
        view.window().get_details_card(),
        fill(
            text(UiText::DetailsCardShared),
            &[("date", "Saturday, 24 October 2026")]
        )
    );

    let room = ConversationKey::Channel(ChannelId::parse("room").expect("a channel"));
    view.select(room);
    let _ = intents(&mut view, &mut model);
    press(&view, text(UiText::MoreOptions));
    assert!(!shows(&view, text(UiText::ShareCard)), "never in a channel");
}

/// The own card: a name refused in place with the reason, focus on its
/// field and nothing sent; a valid edit saved with the photo kept; the
/// photo removed keeping the names.
/// Mutation: an empty name sent to the facade.
#[test]
fn the_own_card_refuses_an_empty_name_in_place_and_saves_a_valid_one() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(IdentityView {
        endpoint: human(),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: true,
        photo: Some(photo()),
        key: interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        peer: Some(peer(Q)),
        person_saved: true,
    });
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    assert_eq!(view.window().get_own_given(), "Ada");
    assert!(images(&view) >= 1, "the own photo, as it is sent");

    view.window().set_own_given("   ".into());
    press(&view, text(UiText::Save));
    assert!(intents(&mut view, &mut model).is_empty(), "nothing sent");
    assert_eq!(
        view.window().get_own_given_error(),
        text(UiText::CardNameNeeded)
    );

    // Remove photo is an unsaved change (design 5.2 as #443 proposes it):
    // nothing written until Save. The model's side of it, as model_side
    // applies it.
    press(&view, text(UiText::RemovePhoto));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::RemoveOwnPhoto],
        "nothing saved yet"
    );
    model.own_photo_removed();

    view.window().set_own_given("Ada".into());
    view.window().set_own_surname("Lovelace".into());
    press(&view, text(UiText::Save));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::SetOwnCard {
            name: "Ada".to_owned(),
            surname: Some("Lovelace".to_owned()),
            photo: PhotoEdit::Remove,
        }],
        "the names and the removal, written together"
    );
    // The page and its key step close once the Save is written.
    let raised = save_ends(&mut view, &mut model, OwnSaveEnd::Written);
    assert!(raised.contains(&Intent::CloseKeyStep), "{raised:?}");
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::None
    );
}

/// The Save under way ended as `end` says, as the facade side tells it,
/// and the root's turn after the update: the view drawn, then what it
/// raised taken and applied -- a letting go of the editor applied as
/// `model_side` applies it.
fn save_ends(view: &mut View, model: &mut UiModel, end: OwnSaveEnd) -> Vec<Intent> {
    model.own_save_ended(end);
    view.render(model);
    let raised = intents(view, model);
    if raised.contains(&Intent::ForgetOwnPhoto) {
        model.own_photo_forgotten();
    }
    settle();
    raised
}

fn ready() -> interweave_human_ui_model::OwnKey {
    interweave_human_ui_model::OwnKey::Ready {
        fingerprint: "0123456789abcdef".to_owned(),
    }
}

/// The front's own editor, one identity held on a root that can add (so
/// its overflow offers Add another identity), "Ada" with a photo, her
/// given name changed to "Bianca" and, with `photo`, a picture chosen and
/// still being prepared (its choice number returned); then Save, the
/// Save under way in the model.
fn saving_editor(photo: bool) -> (View, UiModel, Option<u64>) {
    saving_editor_of(photo, 1)
}

/// [`saving_editor`] with `held` identities held, the front's own editor
/// opened as the share sheet's Edit your card opens it.
fn saving_editor_of(photo: bool, held: usize) -> (View, UiModel, Option<u64>) {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 1600.0));
    common::phone_text(view.window().window());
    record_picks(&mut view);
    let mut model = held_model(held);
    model.identity_shown(if held == 1 {
        ada(true, ready())
    } else {
        // The identity in front, as `held_model` names it.
        IdentityView {
            endpoint: endpoint_id("id0"),
            ..ada(true, ready())
        }
    });
    if held == 1 {
        own_card(&mut view, &mut model);
    } else {
        view.render(&model);
        // As the share sheet's Edit your card opens it, in the list's
        // place on a phone.
        view.window().set_list_shown(false);
        view.window().invoke_open_own_card();
        let _ = intents(&mut view, &mut model);
        for intent in view.take_identity_intents() {
            model.identities_mut().act(intent, false);
        }
        view.render(&model);
        settle();
    }
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "control: the editor"
    );
    let seq = photo.then(|| {
        pick(&mut view, &mut model, Some(vec![1, 2, 3]));
        let raised = intents(&mut view, &mut model);
        assert!(
            raised
                .iter()
                .any(|i| matches!(i, Intent::ChooseOwnPhoto(_))),
            "{raised:?}"
        );
        // As model_side applies the choice.
        let seq = model.own_photo_chosen();
        view.render(&model);
        seq
    });
    view.window().set_own_given("Bianca".into());
    press(&view, text(UiText::Save));
    let raised = intents(&mut view, &mut model);
    settle();
    assert!(
        raised
            .iter()
            .any(|i| matches!(i, Intent::SetOwnCard { name, .. } if name == "Bianca")),
        "{raised:?}"
    );
    (view, model, seq)
}

/// Contact-cards design 5.2, "While Save runs", and section 9 item 1's
/// row for it: a valid Save leaves the editor open, Save showing its
/// progress and named `CardSaving`, focus on it; the fields, the photo's
/// buttons and the overflow button are inert and Tab does not reach them;
/// a second Save, by its button or by Enter in a field, and the photo's
/// buttons ask nothing. Once the Save is written the editor closes as a
/// valid Save closed it, and the model is owed the key step's close and
/// the editor's letting go. Mutations (as run): `save_own` closing at the
/// press again; the second-activation guard dropped; a name field not
/// inert; the overflow button left active; a pick opened while saving.
#[test]
fn a_save_keeps_the_editor_open_until_it_is_written() {
    let (mut view, mut model, _) = saving_editor(false);
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "open while it runs"
    );
    assert!(view.window().get_own_saving());
    assert!(
        shows(&view, text(UiText::CardSaving)),
        "Save named CardSaving"
    );
    assert_eq!(focus(&view), "own-save", "focus on Save");
    assert_eq!(view.window().get_own_given(), "Bianca", "as chosen");

    // Tab goes round the page and never stops on an inert control.
    let inert = [
        "own-given",
        "own-surname",
        "own-choose-photo",
        "own-remove-photo",
        "own-options",
    ];
    let mut stops = Vec::new();
    for _ in 0..30 {
        let on = tab_stops(&view, 1).remove(0);
        if on == "own-save" {
            break;
        }
        stops.push(on);
    }
    assert!(
        stops.iter().any(|s| s == "cards-title"),
        "Tab went round: {stops:?}"
    );
    assert!(
        !stops.iter().any(|s| inert.contains(&s.as_str())),
        "{stops:?}"
    );

    // Nothing asks anything while it runs.
    let picks_before = picks().len();
    press(&view, text(UiText::CardSaving));
    view.window().invoke_own_card_save();
    view.window().invoke_own_card_choose_photo();
    view.window().invoke_own_card_remove_photo();
    labelled(&view, text(UiText::IdentityOptions))[0].invoke_accessible_default_action();
    settle();
    assert!(intents(&mut view, &mut model).is_empty(), "nothing asked");
    assert_eq!(picks().len(), picks_before, "no picker opened");
    assert!(!view.window().get_own_menu_open(), "no menu");
    assert!(view.window().get_own_saving(), "still saving");
    assert_eq!(focus(&view), "own-save", "focus kept");

    // Written: the card as written, then Done.
    model.identity_shown(IdentityView {
        given: "Bianca".to_owned(),
        name: "Bianca".to_owned(),
        ..ada(true, ready())
    });
    let raised = save_ends(&mut view, &mut model, OwnSaveEnd::Written);
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::None,
        "closed once written"
    );
    assert!(view.window().get_list_shown(), "the Chats list");
    assert_eq!(focus(&view), "app-options");
    assert!(raised.contains(&Intent::CloseKeyStep), "{raised:?}");
    assert!(raised.contains(&Intent::ForgetOwnPhoto), "{raised:?}");
    assert_eq!(
        model.own_save(),
        interweave_human_ui_model::OwnSaveState::Idle,
        "let go"
    );
}

/// The line above Save, as the window draws it.
fn line_above_save(view: &View) -> String {
    view.window().get_own_not_saved().to_string()
}

/// The line above Save is made by the window when it next lays out, not by
/// the render that sets it; on the desktop's event loop the ending's focus
/// timers can all run first, as they did on every CI run of desktop-e2e's
/// `card_save.rs` from bdd6b118 on. Here the timers run with nothing laying
/// the window out, then the window is drawn: focus still reaches the line.
/// Mutation (as run): `focus_key_after_draw` in place of
/// `focus_new_control` for the line, and focus stays on Save.
#[test]
fn the_line_above_save_takes_focus_when_drawn_after_the_request() {
    let (mut view, mut model, _) = saving_editor(false);
    model.own_save_ended(OwnSaveEnd::NotWritten);
    view.render(&model);
    view.render(&model);
    for _ in 0..4 {
        slint::platform::update_timers_and_animations();
    }
    assert_ne!(focus(&view), "own-not-saved", "the premise: not drawn yet");
    // Drawn: the testing backend lays the window out for a query.
    assert!(shows(&view, text(UiText::CardNotSaved)));
    for _ in 0..4 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(30));
        slint::platform::update_timers_and_animations();
    }
    assert_eq!(focus(&view), "own-not-saved");
}

/// Design 5.2, "A Save that wrote nothing", and acceptance 28 (a): the
/// store's refusal (or the queue's 5 s bound) leaves the editor open with
/// what it held, `CardNotSaved` above Save, in a stop focus moves to, no
/// announcement; Back then asks `CardDiscardChanges`; and the next Save
/// takes the line away while it runs. Mutations (as run): focus left on
/// Save; the line announced; the line kept while the next Save runs.
#[test]
fn a_save_the_store_refused_says_so_above_save_and_focuses_it() {
    let (mut view, mut model, _) = saving_editor(false);
    let said = announced(&view);
    save_ends(&mut view, &mut model, OwnSaveEnd::NotWritten);
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard
    );
    assert!(!view.window().get_own_saving(), "operable again");
    assert_eq!(view.window().get_own_given(), "Bianca", "the change kept");
    assert_eq!(line_above_save(&view), text(UiText::CardNotSaved));
    assert!(shows(&view, text(UiText::CardNotSaved)), "a stop, read");
    assert_eq!(focus(&view), "own-not-saved", "focus on the line");
    assert_eq!(announced(&view), said, "nothing announced");
    let line = bounds(&view, text(UiText::CardNotSaved));
    let save = bounds(&view, text(UiText::Save));
    assert!(line.3 <= save.1, "the line above Save");

    // Still unsaved: Back asks.
    assert!(view.window().invoke_handle_back());
    settle();
    assert!(view.window().get_own_discard_open(), "Back asks");
    press(&view, text(UiText::KeepEditing));
    settle();

    // The next Save takes the line while it runs.
    press(&view, text(UiText::Save));
    let raised = intents(&mut view, &mut model);
    assert!(
        raised
            .iter()
            .any(|i| matches!(i, Intent::SetOwnCard { .. })),
        "Save is the way on: {raised:?}"
    );
    assert_eq!(line_above_save(&view), "", "gone while it runs");
    assert!(view.window().get_own_saving());
}

/// Design 5.2, "A photo that cannot be used, found while Save waits for
/// it", and acceptance 28 (d): the line is `CardNotSavedPhoto`, focus
/// goes to the photo's button (Change photo, the card having one), and
/// `CardNotSavedPhoto` is announced once, `PhotoUnusable` never, though
/// it shows under the circle; a second render says nothing again.
/// Mutations (as run): focus on the line; the view announcing the photo
/// step's own `PhotoUnusable` beside the model's.
#[test]
fn a_save_an_unusable_photo_stopped_focuses_the_photos_button_and_says_why_once() {
    let (mut view, mut model, _) = saving_editor(true);
    save_ends(&mut view, &mut model, OwnSaveEnd::PhotoUnusable);
    assert_eq!(line_above_save(&view), text(UiText::CardNotSavedPhoto));
    assert!(
        shows(&view, text(UiText::PhotoUnusable)),
        "under the circle"
    );
    assert_eq!(focus(&view), "own-choose-photo");
    assert!(shows(&view, text(UiText::ChangePhoto)), "Change photo");
    let said = announced(&view);
    assert!(
        said.iter().any(|s| s == text(UiText::CardNotSavedPhoto)),
        "{said:?}"
    );
    assert!(
        !said.iter().any(|s| s.contains(text(UiText::PhotoUnusable))),
        "{said:?}"
    );
    view.render(&model);
    settle();
    assert_eq!(announced(&view), said, "once");
}

/// Design 5.2, "A photo not ready within 30 seconds" and "The line above
/// Save", acceptance 28 (d2): the line is `CardNotSavedPhotoSlow`, focus
/// on it, nothing announced, the circle still preparing and the editor
/// operable; the picture then prepared makes the line `CardNotSaved` in
/// place, focus staying on it, and `PhotoAdded` alone is announced.
/// Mutations (as run): the slow ending focusing the photo's button; the
/// line drawn from the ending once and not the model's line.
#[test]
fn a_save_whose_photo_was_slow_says_so_and_the_line_follows_the_photo() {
    let (mut view, mut model, seq) = saving_editor(true);
    let said = announced(&view);
    save_ends(&mut view, &mut model, OwnSaveEnd::PhotoNotReady);
    assert_eq!(line_above_save(&view), text(UiText::CardNotSavedPhotoSlow));
    assert_eq!(focus(&view), "own-not-saved");
    assert_eq!(announced(&view), said, "nothing announced");
    assert!(view.window().get_own_photo_preparing(), "still preparing");
    assert!(!view.window().get_own_saving(), "operable");

    model.own_photo_prepared(seq.expect("a choice"), Some(photo()));
    view.render(&model);
    settle();
    assert_eq!(line_above_save(&view), text(UiText::CardNotSaved));
    assert_eq!(focus(&view), "own-not-saved", "focus stays on it");
    let now = announced(&view);
    assert!(now.iter().any(|s| s == text(UiText::PhotoAdded)), "{now:?}");
    assert!(
        !now.iter().any(|s| s.contains(text(UiText::CardNotSaved))),
        "the change of text not announced: {now:?}"
    );
}

/// Design 5.2, "A way of leaving chosen while Save runs", and section 9
/// item 1's row for it: Back while Save runs does nothing then; after a
/// Save that wrote it acts at once, in place of Save's own closing, with
/// no `CardDiscardChanges`; after one that wrote nothing the dialog opens
/// over the editor and its line, and Continue editing puts focus on the
/// line -- or on the photo's button after a photo that cannot be used.
/// Close without saving then lets the editor go, its line with it. A
/// switch the model holds meanwhile (`ask-for-switch`) is held the same
/// way. Mutations (as run): the hold dropped (Back closing at once); a
/// held way acting after a Save that wrote nothing without asking;
/// Continue editing returning focus to Save.
#[test]
fn a_way_of_leaving_chosen_while_save_runs_acts_when_it_ends() {
    // Written: Back acts at once when it ends, nothing asked.
    let (mut view, mut model, _) = saving_editor(false);
    assert!(view.window().invoke_handle_back(), "Back taken");
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "nothing while it runs"
    );
    assert!(!view.window().get_own_discard_open(), "nothing asked");
    let raised = save_ends(&mut view, &mut model, OwnSaveEnd::Written);
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(!view.window().get_own_discard_open(), "nothing asked after");
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::None,
        "Back closed it"
    );
    assert_eq!(focus(&view), "app-options", "where Back puts it");
    assert!(raised.contains(&Intent::ForgetOwnPhoto), "{raised:?}");

    // Not written: the dialog, then Continue editing on the line.
    let (mut view, mut model, _) = saving_editor(false);
    assert!(view.window().invoke_handle_back());
    settle();
    save_ends(&mut view, &mut model, OwnSaveEnd::NotWritten);
    assert!(view.window().get_own_discard_open(), "asked");
    assert_eq!(line_above_save(&view), text(UiText::CardNotSaved));
    press(&view, text(UiText::KeepEditing));
    settle();
    assert_eq!(focus(&view), "own-not-saved");
    assert_eq!(line_above_save(&view), text(UiText::CardNotSaved));
    // Back again, Close without saving: the editor goes with its line.
    assert!(view.window().invoke_handle_back());
    settle();
    press(&view, text(UiText::DiscardChanges));
    let raised = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::None
    );
    assert!(raised.contains(&Intent::ForgetOwnPhoto), "{raised:?}");

    // A photo that cannot be used: Continue editing on its button.
    let (mut view, mut model, _) = saving_editor(true);
    assert!(view.window().invoke_handle_back());
    settle();
    save_ends(&mut view, &mut model, OwnSaveEnd::PhotoUnusable);
    assert!(view.window().get_own_discard_open(), "asked");
    press(&view, text(UiText::KeepEditing));
    settle();
    assert_eq!(focus(&view), "own-choose-photo");

    // A switch the model holds: held, then asked.
    let (mut view, mut model, _) = saving_editor_of(false, 2);
    let other = interweave_human_ui_model::IdentityKey::new(endpoint_id("id1").as_str());
    // The fields as saved: only the Save under way makes it unsaved.
    view.window().set_own_given("Ada".into());
    assert_eq!(
        model.identities_mut().switch(&other, view.unsaved_edit()),
        interweave_human_ui_model::FrontOutcome::AskDiscard,
        "the editor counts as unsaved while its Save runs"
    );
    view.render(&model);
    settle();
    assert!(!view.window().get_own_discard_open(), "held");
    save_ends(&mut view, &mut model, OwnSaveEnd::NotWritten);
    assert!(view.window().get_own_discard_open(), "asked once it ended");
}

/// The last way of leaving chosen while Save runs is the one that acts
/// (design 5.2): on a wide window, a conversation picked beside the
/// editor, then Back -- Back acts; and Back, then the pick -- the
/// conversation opens, its header title what the pick opened. Mutation:
/// the first way kept.
#[test]
fn the_last_way_of_leaving_chosen_while_save_runs_is_the_one_that_acts() {
    for pick_last in [false, true] {
        let (mut view, mut model, title) = wide_editor_with_a_change();
        press(&view, text(UiText::Save));
        let _ = intents(&mut view, &mut model);
        settle();
        assert!(view.window().get_own_saving(), "control: saving");
        let pick = |view: &View| {
            labelled(view, &title)[0].invoke_accessible_default_action();
            settle();
        };
        if pick_last {
            assert!(view.window().invoke_handle_back());
            pick(&view);
        } else {
            pick(&view);
            assert!(view.window().invoke_handle_back());
        }
        settle();
        assert!(!view.window().get_own_discard_open(), "nothing asked");
        save_ends(&mut view, &mut model, OwnSaveEnd::Written);
        let _ = intents(&mut view, &mut model);
        settle();
        assert_eq!(
            cards_page(&view),
            interweave_human_ui_slint::CardsPage::None
        );
        if pick_last {
            assert_eq!(view.window().get_header_title().as_str(), title);
        } else {
            assert_eq!(focus(&view), "app-options", "Back's");
        }
    }
}

/// A Save's ending reaches no editor but its own (design 5.2, "The line
/// above Save": the line stays until the next Save starts or the editor
/// closes): the editor left while a Save runs by a way that is not held
/// (the model's answer to a notification of the identity in front once
/// nothing is unsaved, or after Close without saving: `show_front_chats`
/// is called here directly, as app-core calls it), the Save then refused, Your
/// card opened again asks the model to let the ending go, and the editor
/// shows no line and no progress. Mutation (as run): `editor_held`
/// ignoring the Save's state.
#[test]
fn an_editor_opened_again_starts_with_no_save_ending() {
    let (mut view, mut model, _) = saving_editor(false);
    view.show_front_chats();
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::None,
        "control: left unheld"
    );
    model.own_save_ended(OwnSaveEnd::NotWritten);
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let raised = intents(&mut view, &mut model);
    assert!(raised.contains(&Intent::ForgetOwnPhoto), "{raised:?}");
    model.own_photo_forgotten();
    view.render(&model);
    settle();
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard
    );
    assert_eq!(line_above_save(&view), "", "no line of another editor");
    assert!(!view.window().get_own_saving());
}

/// Design 5.2, "Leaving with unsaved changes": Your identities, from the
/// app options or the switcher, is a way off the editor like any other:
/// with a change it asks first, and Close without saving opens it; while
/// Save runs it is held. Mutation: Your identities opening at once.
#[test]
fn your_identities_over_a_change_asks_first() {
    use interweave_human_ui_model::IdentityIntent;
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 1600.0));
    common::phone_text(view.window().window());
    let mut model = held_model(2);
    model.identity_shown(ada(false, ready()));
    view.render(&model);
    // The front's own editor, as the share sheet's Edit your card opens it.
    view.window().invoke_open_own_card();
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard
    );
    view.window().set_own_given("Grace".into());
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::IdentitiesTitle));
    settle();
    assert!(view.window().get_own_discard_open(), "asked");
    let asked = view.take_identity_intents();
    assert!(
        !asked.contains(&IdentityIntent::OpenIdentities),
        "nothing opened: {asked:?}"
    );
    press(&view, text(UiText::DiscardChanges));
    settle();
    let opened = view.take_identity_intents();
    assert!(
        opened.contains(&IdentityIntent::OpenIdentities),
        "{opened:?}"
    );
}

/// Design 5.2, "Leaving with unsaved changes": a notification's
/// conversation opening over the editor, though it is of the identity in
/// front (which switches nothing), asks `CardDiscardChanges` first as the
/// model holds it: the dialog opens and the editor stays; Continue editing
/// keeps the editor and its change; asked again, Close without saving lets
/// the editor go, as app-core carries the model's answer
/// (`ShowChats` then `show_front_chats`). Mutation (as run): the model's
/// hold in `open_notification` dropped -- the first assert fails.
#[test]
fn a_notification_of_the_front_over_a_change_asks_first() {
    use interweave_human_ui_model::{
        FrontOutcome, IdentityIntent, IdentityKey, NotificationOpened,
    };
    let (mut view, mut model, _) = saving_editor_of(false, 2);
    // The fields as saved, then changed: the editor holds a change, no Save.
    view.window().set_own_given("Ada".into());
    save_ends(&mut view, &mut model, OwnSaveEnd::NotWritten);
    view.window().set_own_given("Grace".into());
    settle();
    assert!(view.unsaved_edit(), "control: a change");
    let front = IdentityKey::new(endpoint_id("id0").as_str());
    let opened = NotificationOpened::Identity(front);
    assert_eq!(
        model
            .identities_mut()
            .open_notification(opened.clone(), view.unsaved_edit(), 0),
        FrontOutcome::AskDiscard
    );
    view.render(&model);
    settle();
    assert!(view.window().get_own_discard_open(), "asked");
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard
    );

    press(&view, text(UiText::KeepEditing));
    settle();
    let answered = view.take_identity_intents();
    assert!(
        answered.contains(&IdentityIntent::KeepEditing),
        "{answered:?}"
    );
    for intent in answered {
        model.identities_mut().act(intent, true);
    }
    view.render(&model);
    settle();
    assert!(!model.identities().discard_asked(), "dropped");
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "kept"
    );
    assert_eq!(
        view.window().get_own_given().as_str(),
        "Grace",
        "the change"
    );

    // Asked again; Close without saving.
    model
        .identities_mut()
        .open_notification(opened, view.unsaved_edit(), 0);
    view.render(&model);
    settle();
    assert!(view.window().get_own_discard_open(), "asked again");
    press(&view, text(UiText::DiscardChanges));
    settle();
    let answered = view.take_identity_intents();
    assert!(
        answered.contains(&IdentityIntent::DiscardChanges),
        "{answered:?}"
    );
    assert_eq!(
        model.identities_mut().discard_confirmed(0),
        FrontOutcome::ShowChats
    );
    view.show_front_chats();
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::None,
        "the editor went"
    );
}

/// The same notification while Save runs is held with no dialog, as a held
/// switch is; the Save not written opens the dialog, and written asks
/// nothing and goes on (the view answers the model's hold as Close without
/// saving). Mutation (as run): `ask-for-switch` not going through
/// `hold-while-saving` -- the first assert after the notification fails.
#[test]
fn a_notification_of_the_front_while_save_runs_is_held_until_it_ends() {
    use interweave_human_ui_model::{
        FrontOutcome, IdentityIntent, IdentityKey, NotificationOpened,
    };
    let opened = || NotificationOpened::Identity(IdentityKey::new(endpoint_id("id0").as_str()));
    for written in [false, true] {
        let (mut view, mut model, _) = saving_editor_of(false, 2);
        // The fields as saved: only the Save under way makes it unsaved.
        view.window().set_own_given("Ada".into());
        assert_eq!(
            model
                .identities_mut()
                .open_notification(opened(), view.unsaved_edit(), 0),
            FrontOutcome::AskDiscard,
            "the editor counts as unsaved while its Save runs"
        );
        view.render(&model);
        settle();
        assert!(!view.window().get_own_discard_open(), "held");
        assert_eq!(
            cards_page(&view),
            interweave_human_ui_slint::CardsPage::OwnCard
        );
        if written {
            save_ends(&mut view, &mut model, OwnSaveEnd::Written);
            assert!(!view.window().get_own_discard_open(), "nothing asked");
            let raised = view.take_identity_intents();
            assert!(
                raised.contains(&IdentityIntent::DiscardChanges),
                "{raised:?}"
            );
        } else {
            save_ends(&mut view, &mut model, OwnSaveEnd::NotWritten);
            assert!(view.window().get_own_discard_open(), "asked once it ended");
            assert_eq!(
                cards_page(&view),
                interweave_human_ui_slint::CardsPage::OwnCard
            );
        }
    }
}

/// Your identities, from the app options, chosen while the front editor's
/// Save runs is held: no `OpenIdentities` is raised until it ends, and
/// after a Save that wrote it opens at once. Mutation (as run):
/// `hold-while-saving` returning false -- the first assert fails.
#[test]
fn your_identities_while_save_runs_is_held_until_it_ends() {
    use interweave_human_ui_model::IdentityIntent;
    // Wide, so the list and its app options stay beside the editor.
    let (mut view, mut model, _) = saving_editor_of(false, 2);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1200.0, 1600.0));
    view.render(&model);
    settle();
    assert!(view.window().get_own_saving(), "control: saving");
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::IdentitiesTitle));
    settle();
    let held = view.take_identity_intents();
    assert!(!held.contains(&IdentityIntent::OpenIdentities), "{held:?}");
    assert!(!view.window().get_own_discard_open(), "nothing asked");
    save_ends(&mut view, &mut model, OwnSaveEnd::Written);
    let opened = view.take_identity_intents();
    assert!(
        opened.contains(&IdentityIntent::OpenIdentities),
        "{opened:?}"
    );
}

/// The one control labelled `label`.
fn one(view: &View, label: &str) -> ElementHandle {
    let found = labelled(view, label);
    assert_eq!(found.len(), 1, "one control labelled {label:?}");
    found.into_iter().next().expect("one")
}

/// Contact-cards design section 6.3 and cards section 5.2: a card
/// page's app bar is the back arrow at the start, the title, then the
/// overflow at the end, mirrored right to left, and Tab goes back arrow,
/// title, overflow in either direction; the overflow's menu opens under
/// its button. On a narrow window the page is the window; on a wide one
/// it is the pane beside the list and its 1 px divider, after them left
/// to right and before them right to left (the panes mirror, acceptance
/// 27), so the bar's ends are the pane's. A contact's page and an
/// identity's, whose overflow is placed over its slot from after the
/// page; and pages without an overflow, whose title reaches the bar's
/// end. Mutations: the back arrow's place not mirrored; the contact
/// overflow's; the identity overflow's; the right-to-left spacer at the
/// overflow's end dropped, the title running under it; either menu
/// at the window's left edge right to left; the back arrow declared
/// after the title; the identity overflow's slot drawn without
/// `own-overflow-shown`.
#[test]
fn the_cards_app_bar_mirrors_right_to_left_and_tabs_in_reading_order() {
    const NEAR: f32 = 0.5;
    for rtl in [false, true] {
        for width in [360.0_f32, 1000.0] {
            let how = format!("rtl={rtl} width={width}");
            // The pane's edges: when wide, the list and its divider stand
            // at the left left to right, at the right right to left.
            let (pane_left, pane_right) = match (width < 600.0, rtl) {
                (true, _) => (0.0, width),
                (false, false) => (280.0 + 1.0, width),
                (false, true) => (0.0, width - 280.0 - 1.0),
            };
            // The bar's ends, inside the page's 12 px padding.
            let (start, end) = (pane_left + 12.0, pane_right - 12.0);
            // The bar's edge a control at its start, or its end, is on.
            let (start_at, end_at) = if rtl { (end, start) } else { (start, end) };
            let edge = |e: &common::Edges, at: f32| {
                if (at - start).abs() < NEAR {
                    e.left
                } else {
                    e.right
                }
            };
            let check_bar = |view: &View, options: &str, title: &str, what: &str| {
                let back = common::Edges::of(&one(view, &view.window().get_cards_back()));
                let button = common::Edges::of(&one(view, options));
                let title = common::Edges::of(&one(view, &spoken(title)));
                // The title stands between the two buttons, which are
                // placed by x over the layout's spacers: without the
                // spacer at the overflow's end the title would run under
                // the button.
                let (first, last) = if rtl {
                    (&button, &back)
                } else {
                    (&back, &button)
                };
                assert!(
                    title.left >= first.right - NEAR && title.right <= last.left + NEAR,
                    "{how} {what}: the title between the buttons: {}..{} within {}..{}",
                    title.left,
                    title.right,
                    first.right,
                    last.left
                );
                assert!(
                    (edge(&back, start_at) - start_at).abs() < NEAR,
                    "{how} {what}: the back arrow at the start, {start_at}: {}..{}",
                    back.left,
                    back.right
                );
                assert!(
                    (edge(&button, end_at) - end_at).abs() < NEAR,
                    "{how} {what}: the overflow at the end, {end_at}: {}..{}",
                    button.left,
                    button.right
                );
                assert!(
                    (back.top - button.top).abs() < NEAR,
                    "{how} {what}: one row"
                );
                button
            };
            let under = |item: &ElementHandle, button: &common::Edges, what: &str| {
                let item = common::Edges::of(item);
                assert!(
                    item.left <= button.left
                        && item.right >= button.right
                        && item.top >= button.bottom - NEAR,
                    "{how} {what}: the menu under its button: item {}..{} below {}, button {}..{}",
                    item.left,
                    item.right,
                    item.top,
                    button.left,
                    button.right
                );
                assert!(
                    item.left >= pane_left && item.right <= pane_right,
                    "{how} {what}: the menu over the page, not the list"
                );
            };

            // A contact's page.
            let mut view = second_view();
            view.window()
                .window()
                .set_size(slint::LogicalSize::new(width, 720.0));
            common::phone_or_desktop_text(view.window().window(), width < 600.0);
            view.window().set_rtl(rtl);
            let mut model = UiModel::new();
            model.contacts_listed(vec![contact("c1", "Ada", P)]);
            view.render(&model);
            open_contact(&mut view, &mut model, "Ada");
            let title = view.window().get_contact_title().to_string();
            let button = check_bar(&view, text(UiText::ContactOptions), &title, "contact");
            let window = view.window();
            window.set_focus_target("close-cards".into());
            window.set_focus_seq(window.get_focus_seq() + 1);
            settle();
            assert_eq!(focus(&view), "close-cards", "{how} contact: control");
            assert_eq!(
                tab_stops(&view, 2),
                ["cards-title", "contact-options"],
                "{how} contact: back arrow, title, overflow"
            );
            press(&view, text(UiText::ContactOptions));
            settle();
            under(&one(&view, text(UiText::DeleteContact)), &button, "contact");

            // An identity's page, its overflow offering Add another.
            let mut view = second_view();
            view.window()
                .window()
                .set_size(slint::LogicalSize::new(width, 720.0));
            common::phone_or_desktop_text(view.window().window(), width < 600.0);
            view.window().set_rtl(rtl);
            let mut model = held_model(1);
            model.identity_shown(ada(
                false,
                interweave_human_ui_model::OwnKey::Ready {
                    fingerprint: "0123456789abcdef".to_owned(),
                },
            ));
            own_card(&mut view, &mut model);
            let title = view.window().get_own_card_title().to_string();
            let button = check_bar(&view, text(UiText::IdentityOptions), &title, "identity");
            let window = view.window();
            window.set_focus_target("close-cards".into());
            window.set_focus_seq(window.get_focus_seq() + 1);
            settle();
            assert_eq!(focus(&view), "close-cards", "{how} identity: control");
            assert_eq!(
                tab_stops(&view, 1),
                ["cards-title"],
                "{how} identity: back arrow, then title"
            );
            press(&view, text(UiText::IdentityOptions));
            settle();
            under(
                &one(&view, text(UiText::AddAnotherIdentity)),
                &button,
                "identity",
            );

            // Pages without an overflow -- the Contacts list, and an
            // identity's page with two held (identities F28) -- give the
            // title the bar's end: no empty column and no 48 px slot stands
            // in it, whichever the direction.
            let no_overflow = |view: &View, title: &str, what: &str| {
                let back = common::Edges::of(&one(view, &view.window().get_cards_back()));
                let title = common::Edges::of(&one(view, &spoken(title)));
                assert!(
                    (edge(&back, start_at) - start_at).abs() < NEAR,
                    "{how} {what}: the back arrow at the start, {start_at}: {}..{}",
                    back.left,
                    back.right
                );
                assert!(
                    (edge(&title, end_at) - end_at).abs() < NEAR,
                    "{how} {what}: the title to the bar's end, {end_at}: {}..{}",
                    title.left,
                    title.right
                );
            };
            let mut view = second_view();
            view.window()
                .window()
                .set_size(slint::LogicalSize::new(width, 720.0));
            common::phone_or_desktop_text(view.window().window(), width < 600.0);
            view.window().set_rtl(rtl);
            let mut model = UiModel::new();
            open_contacts(&mut view, &mut model);
            no_overflow(&view, text(UiText::ContactsTitle), "contacts");

            let (view, _model, _behind) = behind_page();
            view.window()
                .window()
                .set_size(slint::LogicalSize::new(width, 720.0));
            common::phone_or_desktop_text(view.window().window(), width < 600.0);
            view.window().set_rtl(rtl);
            settle();
            assert!(
                !shows(&view, text(UiText::IdentityOptions)),
                "{how}: no overflow"
            );
            let title = view.window().get_own_card_title().to_string();
            no_overflow(&view, &title, "identity with two held");
        }
    }
}

/// PR #910 r9: a card page's overflow menus hung at a fixed 72 px below
/// the safe area, so a bar grown past it put the menu over its button.
/// The bar is now measured as the conversation's is, and the menu hangs
/// from the button's bottom edge however tall the bar, in either
/// direction and at either width. A contact's title is one line and
/// keeps its bar at 64 px at 200 % text (measured: More's bottom at 68),
/// so this case draws it at 80 px text, past that, to hold the contact's
/// menu to the measured place. The testing backend shapes with the host's
/// fonts, so how tall a size draws the bar is the host's: at 40 px More's
/// bottom was 79 here and 73 on CI's runner, under the premise's 76
/// (#927's run 49601735331); at 80 px it is 122 here, 46 px over it.
/// An identity's page, whose name under the title grows its bar at
/// 200 %, is identities.rs'
/// `a_tall_identity_bar_keeps_its_menu_under_the_overflow`. Mutation:
/// the contact menu's `y` back at `safe-area-insets.top + 72px` (as
/// run: fails at its first pass, Delete contact's top at 80 px against
/// the button's bottom at 122).
#[test]
fn a_tall_cards_bar_keeps_its_menus_under_the_overflow() {
    const NEAR: f32 = 0.5;
    let text_size = |view: &View, px: Option<f32>| {
        i_slint_core::window::WindowInner::from_pub(view.window().window())
            .context()
            .set_platform_default_font_size(px.map(i_slint_core::lengths::LogicalLength::new));
    };
    let under = |item: &ElementHandle, button: &common::Edges, how: &str| {
        let item = common::Edges::of(item);
        // The bar this case is about: grown past the old fixed place, so
        // a menu still hung there would start above the button's bottom.
        assert!(
            button.bottom > 72.0 + 4.0,
            "{how}: the bar taller than the old 72 px place: button bottom {}",
            button.bottom
        );
        // The menu's top at the button's bottom edge, its first item under
        // the menu's 8 px of padding.
        assert!(
            (item.top - (button.bottom + 8.0)).abs() < NEAR,
            "{how}: the menu hangs from its button: item top {}, button bottom {}",
            item.top,
            button.bottom
        );
        assert!(
            item.left <= button.left && item.right >= button.right,
            "{how}: the menu under its button: item {}..{}, button {}..{}",
            item.left,
            item.right,
            button.left,
            button.right
        );
    };
    for rtl in [false, true] {
        for width in [360.0_f32, 1000.0] {
            // A contact's page.
            let how = format!("rtl={rtl} width={width} contact");
            let mut view = second_view();
            view.window()
                .window()
                .set_size(slint::LogicalSize::new(width, 1600.0));
            view.window().set_rtl(rtl);
            text_size(&view, Some(80.0));
            let mut model = UiModel::new();
            model.contacts_listed(vec![contact("c1", "Ada", P)]);
            view.render(&model);
            open_contact(&mut view, &mut model, "Ada");
            let button = common::Edges::of(&one(&view, text(UiText::ContactOptions)));
            press(&view, text(UiText::ContactOptions));
            settle();
            under(&one(&view, text(UiText::DeleteContact)), &button, &how);
            text_size(&view, None);
        }
    }
}

/// Contact-cards design section 6.3: Delete contact is the contact
/// page's app-bar overflow, and acts at once with Undo. The page itself
/// holds no Delete contact; the overflow button comes right after the
/// title in Tab order (the app bar before the page, identities section
/// 11's "as cards section 6.3") and is a 48 px target on a narrow window;
/// its menu holds Delete contact, 48 px tall, which raises the delete
/// with no confirmation and closes the page to the list. As the facade
/// answers -- the change, then the list read without the contact -- the
/// snackbar says `ConfirmContactDeleted` with its Undo and focus is on
/// the list's first row; Undo raises the contact's Undo, and once the
/// facade has read the list back and answered the restore, focus is on
/// the restored contact's row. Mutations: Delete contact drawn back in
/// the page; the menu's Delete asking first; the overflow declared after
/// the page.
#[test]
fn delete_contact_is_in_the_overflow_and_deletes_at_once_with_undo() {
    use interweave_human_ui_model::ContactChange;
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::PhysicalSize::new(360, 720));
    common::phone_text(view.window().window());
    let mut model = UiModel::new();
    let ada = contact("c1", "Ada", P);
    let bob = contact("c2", "Bob", Q);
    model.contacts_listed(vec![ada.clone(), bob.clone()]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    assert!(
        !shows(&view, text(UiText::DeleteContact)),
        "no Delete contact in the page"
    );
    let window = view.window();
    window.set_focus_target("close-cards".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    assert_eq!(focus(&view), "close-cards", "control: from the back arrow");
    assert_eq!(
        tab_stops(&view, 2),
        ["cards-title", "contact-options"],
        "the app bar, its overflow last, before the page"
    );
    let button = labelled(&view, text(UiText::ContactOptions));
    assert_eq!(button.len(), 1, "one overflow button");
    let size = button[0].size();
    assert!(size.width >= 48.0 && size.height >= 48.0, "{size:?}");

    press(&view, text(UiText::ContactOptions));
    settle();
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "opening does nothing"
    );
    assert_eq!(focus(&view), "contact-delete", "focus on its item");
    let item = labelled(&view, text(UiText::DeleteContact));
    assert_eq!(item.len(), 1, "the menu's Delete contact");
    let (at, size) = (item[0].absolute_position(), item[0].size());
    assert!(size.height >= 48.0, "{size:?}");
    assert!(
        at.x >= 0.0 && at.x + size.width <= 360.0,
        "the menu in the window: {at:?} {size:?}"
    );

    item[0].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::DeleteContact {
            contact_id: "c1".to_owned()
        }],
        "deleted at once, nothing asked"
    );
    assert!(!view.window().get_contact_menu_open(), "the menu closed");
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contacts,
        "the page closed to the list"
    );

    // As the facade answers a delete: the change, then the list.
    model.contact_changed("c1".to_owned(), ContactChange::Deleted, 1);
    model.contacts_listed(vec![bob.clone()]);
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(shows(&view, text(UiText::ConfirmContactDeleted)));
    assert!(shows(&view, text(UiText::Undo)), "with its Undo");
    assert_eq!(focus(&view), "contact:0", "the list's first row, Bob's");

    press(&view, text(UiText::Undo));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::UndoContact {
            contact_id: "c1".to_owned(),
            change: ContactChange::Deleted,
            hold: 1,
        }]
    );
    // As the facade answers the Undo: the list read back, then the
    // restore.
    model.contacts_listed(vec![ada, bob]);
    model.contact_restored("c1", ContactChange::Deleted);
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(!shows(&view, text(UiText::ConfirmContactDeleted)), "closed");
    assert_eq!(focus(&view), "contact:0", "Ada's row, back first");
}

/// Delete contact, then its Undo pressed with another contact's page shown
/// (contact-cards section 9, "Undo of Delete contact"): the page does not
/// change and focus goes to its title.
#[test]
fn undo_of_delete_contact_on_another_contacts_page_focuses_that_pages_title() {
    use interweave_human_ui_model::ContactChange;
    let mut view = view();
    let mut model = UiModel::new();
    let ada = contact("c1", "Ada", P);
    let bob = contact("c2", "Bob", Q);
    model.contacts_listed(vec![ada.clone(), bob.clone()]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    press(&view, text(UiText::ContactOptions));
    settle();
    labelled(&view, text(UiText::DeleteContact))[0].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    let _ = intents(&mut view, &mut model);
    model.contact_changed("c1".to_owned(), ContactChange::Deleted, 1);
    model.contacts_listed(vec![bob.clone()]);
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(shows(&view, text(UiText::Undo)), "the snackbar is up");

    press(&view, &spoken(&isolated("Bob")));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contact,
        "Bob's page is shown"
    );
    assert!(shows(&view, text(UiText::Undo)), "the snackbar lives on it");
    press(&view, text(UiText::Undo));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::UndoContact {
            contact_id: "c1".to_owned(),
            change: ContactChange::Deleted,
            hold: 1,
        }]
    );
    model.contacts_listed(vec![ada, bob]);
    model.contact_restored("c1", ContactChange::Deleted);
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contact,
        "the page shown does not change"
    );
    assert_eq!(focus(&view), "cards-title", "the title of Bob's page");
}

/// An Undo of Delete contact the store refuses, pressed on the Contacts
/// list: focus goes to the list's title, identities F16.
#[test]
fn refused_undo_of_delete_contact_focuses_the_lists_title() {
    use interweave_human_ui_model::ContactChange;
    let mut view = view();
    let mut model = UiModel::new();
    let ada = contact("c1", "Ada", P);
    let bob = contact("c2", "Bob", Q);
    model.contacts_listed(vec![ada, bob.clone()]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    press(&view, text(UiText::ContactOptions));
    settle();
    labelled(&view, text(UiText::DeleteContact))[0].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    let _ = intents(&mut view, &mut model);
    model.contact_changed("c1".to_owned(), ContactChange::Deleted, 1);
    model.contacts_listed(vec![bob]);
    let _ = intents(&mut view, &mut model);
    settle();
    press(&view, text(UiText::Undo));
    let undo = intents(&mut view, &mut model);
    assert_eq!(undo.len(), 1);
    // As the facade answers a refused Undo: the intent refused.
    model.intent_refused(&undo[0]);
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contacts
    );
    assert_eq!(focus(&view), "cards-title", "the list's title");
}

/// Contacts with none says how one is made; every row is a control
/// labelled by its title, the name drawn in it in the client's one order (human-client-ui.md
/// section 3): the root's collation, so case stands together and an
/// accent never sends a name past "Zoe". Mutation: the view sorting the
/// rows again by lowercase then code point ("Åke" drawn last).
#[test]
fn contacts_with_none_say_how_one_is_made_and_each_row_opens_its_contact() {
    let mut view = view();
    let mut model = UiModel::new();
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::ContactsTitle));
    let _ = intents(&mut view, &mut model);
    assert!(shows(&view, text(UiText::ContactsEmpty)));
    // The fixture every site's test orders, as the store reads it.
    let fixture = ["Zoe", "Ben", "Chloe", "Åke", "ben"];
    model.contacts_listed(
        fixture
            .iter()
            .enumerate()
            .map(|(i, n)| {
                // A route of its own for each contact, as the store keeps them.
                let mut c = contact(&format!("c{i}"), n, P);
                c.routes[0].endpoint = endpoint_id(&format!("e{i}"));
                c
            })
            .collect(),
    );
    view.render(&model);
    assert!(!shows(&view, text(UiText::ContactsEmpty)));
    let rows = view.window().get_contact_rows();
    let names: Vec<String> = rows.iter().map(|r| r.title_name.to_string()).collect();
    let order: Vec<String> = ["Åke", "ben", "Ben", "Chloe", "Zoe"]
        .iter()
        .map(|n| isolated(n))
        .collect();
    assert_eq!(names, order, "by name, collated");
    // "ben" and "Ben" are one name by the same-name rule's case key, so
    // each row is labelled with its short PeerId beside the name
    // (contact-cards design 6.1).
    press(&view, &twin_title("ben", P));
    let _ = intents(&mut view, &mut model);
    assert_eq!(view.window().get_contact_title(), twin_title("ben", P));
}

/// Section 13 bullet 5: a contact's page shows each conversation's
/// `PeerId` and names this identity's other contacts on the same device,
/// with the note that they may be one person and are never combined; a
/// contact on another device is not named. Mutation: the same-device
/// lines left undrawn.
#[test]
fn a_contact_page_names_the_other_contacts_on_its_device_and_no_other() {
    let mut view = view();
    let mut model = UiModel::new();
    let mut work = contact("c2", "Ada at work", P);
    work.routes[0].endpoint = endpoint_id("work");
    model.contacts_listed(vec![contact("c1", "Ada", P), work, contact("c3", "Bob", Q)]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    assert!(shows(&view, P), "the conversation's PeerId");
    assert!(shows(
        &view,
        &fill(
            text(UiText::ContactSharesDevice),
            &[("name", &isolated("Ada at work"))]
        )
    ));
    assert!(shows(&view, text(UiText::ContactSharesDeviceNote)));
    assert!(!shows(
        &view,
        &fill(
            text(UiText::ContactSharesDevice),
            &[("name", &isolated("Bob"))]
        )
    ));

    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    open_contact(&mut view, &mut model, "Bob");
    assert!(
        !shows(&view, text(UiText::ContactSharesDeviceNote)),
        "alone on its device: no note"
    );
}

/// Contact-cards design 5.4.2 and 5.4.3, drawn: Decline takes the row
/// away with "Card declined" and its Undo; the Undo raises the card's
/// Undo and the proposal is drawn again, focus on its Accept.
/// Accept leaves its confirmation row, which takes focus, and its own
/// snackbar replaces the last one.
#[test]
fn a_cards_answer_shows_its_snackbar_and_undo_draws_the_proposal_again() {
    let mut view = view();
    let mut model = UiModel::new();
    model.card_received(proposal(1, P, card("Ada", false), context()));
    let _ = shown(&mut view, &mut model, P);
    let heading = fill(text(UiText::CardProposal), &[("name", &isolated("Ada"))]);
    press(&view, text(UiText::CardDecline));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::DeclineCard(row(1))]
    );
    model.card_resolved(row(1), CardOutcome::Declined);
    view.render(&model);
    assert!(!shows(&view, &heading), "the row is gone");
    assert!(shows(&view, text(UiText::ConfirmCardDeclined)));

    press(&view, text(UiText::Undo));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::UndoCard(row(1))]
    );
    model.card_restored(proposal(1, P, card("Ada", false), context()));
    view.render(&model);
    settle();
    assert!(shows(&view, &heading), "the proposal is back");
    assert_eq!(
        view.window().get_focus_target().as_str(),
        "proposal-accept:0",
        "focus on its Accept (design section 9's focus table)"
    );

    press(&view, text(UiText::CardAccept));
    let _ = intents(&mut view, &mut model);
    model.card_resolved(
        row(1),
        CardOutcome::Accepted {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
            created: true,
            photo_dropped: true,
            photo_removed: false,
        },
    );
    model.contacts_listed(vec![contact("c1", "Ada", P)]);
    view.render(&model);
    settle();
    assert!(shows(&view, text(UiText::ConfirmContactSaved)));
    assert!(shows(&view, text(UiText::CardPhotoNotUsed)));
    assert_eq!(view.window().get_focus_target().as_str(), "answer:0");
}

/// Step the view's monotonic clock and its timers by `by`.
fn step(clock: &std::rc::Rc<std::cell::Cell<std::time::Instant>>, by: std::time::Duration) {
    clock.set(clock.get() + by);
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(150));
    slint::platform::update_timers_and_animations();
}

/// Contact-cards design 5.4.2 and section 8 as #416 settles them: after
/// Accept the confirmation row carries `CardUndoHint` while the snackbar
/// is open, and the snackbar's timeout waits while focus is between the
/// row and its Undo; once focus leaves that span the full time runs, and
/// two minutes after the Accept it closes whatever focus does.
/// Mutation: the single-shot timeout kept for Accept, or the hint dropped.
#[test]
fn an_accept_snackbar_waits_while_focus_is_in_its_span() {
    let clock = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    let mut view = view();
    let c = std::rc::Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    let mut model = UiModel::new();
    let accept = |view: &mut View, model: &mut UiModel, n: i64| {
        model.card_received(proposal(n, P, card("Ada", false), context()));
        let _ = shown(view, model, P);
        press(view, text(UiText::CardAccept));
        let _ = intents(view, model);
        model.card_resolved(
            row(n),
            CardOutcome::Accepted {
                contact_id: "c1".to_owned(),
                name: "Ada".to_owned(),
                created: true,
                photo_dropped: false,
                photo_removed: false,
            },
        );
        model.contacts_listed(vec![contact("c1", "Ada", P)]);
        view.render(model);
        settle();
    };
    accept(&mut view, &mut model, 1);
    let saved = fill(text(UiText::CardAccepted), &[("name", &isolated("Ada"))]);
    let row_line = labelled(&view, &saved);
    assert_eq!(
        row_line[0].accessible_description().as_deref(),
        Some(text(UiText::CardUndoHint)),
        "the hint says where Undo is"
    );
    view.window().set_focus_id("answer:0".into());
    step(&clock, std::time::Duration::from_secs(10));
    let _ = intents(&mut view, &mut model);
    assert!(
        model.snackbar().is_some(),
        "waits while focus is on the row"
    );
    // The composer is declared after the snackbar, so it is past the
    // span (design 5.4.2): the full time runs with focus on it.
    view.window().set_focus_id("composer".into());
    step(&clock, std::time::Duration::from_millis(100));
    step(&clock, std::time::Duration::from_secs(7));
    let _ = intents(&mut view, &mut model);
    assert!(
        model.snackbar().is_none(),
        "the full time ran with focus on the composer, outside the span"
    );
    view.render(&model);
    assert!(
        !view.snack_clock_running(),
        "its poll stops with it (#414 F5)"
    );
    assert!(
        labelled(&view, &saved)[0]
            .accessible_description()
            .is_none_or(|d| d.is_empty()),
        "the hint goes with the snackbar"
    );

    accept(&mut view, &mut model, 2);
    view.window().set_focus_id("undo".into());
    step(&clock, std::time::Duration::from_secs(121));
    let _ = intents(&mut view, &mut model);
    assert!(model.snackbar().is_none(), "closed by two minutes");
}

/// The span's "any message ... after it", drawn: the card stands between
/// two messages, and after its Accept focus on the message after it keeps
/// the snackbar waiting, while focus on the message before it lets the
/// full time run. Mutation: the drawn order not kept for the span.
#[test]
fn an_accept_snackbar_waits_on_a_message_after_its_row_and_not_before() {
    let clock = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    let mut model = UiModel::new();
    model.received(message(10, "the message before", NOW - 3 * MINUTE));
    model.card_received(Proposal {
        received_at: NOW - 2 * MINUTE,
        ..proposal(1, P, card("Ada", false), context())
    });
    model.received(message(11, "the message after", NOW));
    let mut view = conversation(&mut model);
    let c = std::rc::Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    press(&view, text(UiText::CardAccept));
    let _ = intents(&mut view, &mut model);
    model.card_resolved(
        row(1),
        CardOutcome::Accepted {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
            created: true,
            photo_dropped: false,
            photo_removed: false,
        },
    );
    model.contacts_listed(vec![contact("c1", "Ada", P)]);
    view.render(&model);
    settle();
    let messages = view.window().get_messages();
    let handle = |i: usize| messages.row_data(i).expect("a message").handle;
    let (before, after) = (handle(0), handle(1));

    // Two polls, as for the message before: the first would start the
    // full time, the second would close on it.
    view.window().set_focus_id(format!("item:{after}").into());
    step(&clock, std::time::Duration::from_millis(100));
    step(&clock, std::time::Duration::from_secs(7));
    let _ = intents(&mut view, &mut model);
    assert!(
        model.snackbar().is_some(),
        "waits on the message after the row"
    );

    view.window().set_focus_id(format!("item:{before}").into());
    step(&clock, std::time::Duration::from_millis(100));
    step(&clock, std::time::Duration::from_secs(7));
    let _ = intents(&mut view, &mut model);
    assert!(
        model.snackbar().is_none(),
        "the full time ran on the message before it"
    );
}

fn keyless(problem: interweave_human_ui_model::KeyProblem) -> IdentityView {
    IdentityView {
        endpoint: human(),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: false,
        photo: None,
        key: interweave_human_ui_model::OwnKey::Unusable(problem),
        peer: Some(peer(Q)),
        person_saved: true,
    }
}

/// Press the last control labelled `label`: a dialog's, over a page's
/// control of the same name.
fn press_last(view: &View, label: &str) {
    let found = labelled(view, label);
    found
        .last()
        .expect("a control")
        .invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
}

/// The words the removed control and its confirmation showed: drawn
/// nowhere since ADR-0067 decision 5 (a new key is a new identity), so a
/// search for them must find nothing on the card page.
const NEW_KEY_WORDS: &[&str] = &["Make a new key", "Make a new key for Ada?"];

/// Tab from the card page's first field until focus comes back round:
/// every focus id met, in order.
fn tab_round(view: &View) -> Vec<String> {
    let window = view.window();
    window.set_focus_target("own-given".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    let mut met = vec![view.window().get_focus_id().to_string()];
    for _ in 0..40 {
        key(view, slint::platform::Key::Tab);
        settle();
        let at = view.window().get_focus_id().to_string();
        if met.contains(&at) {
            break;
        }
        met.push(at);
    }
    met
}

/// design/2026-10-24-identity-key.md sections 4.1 and 8 under ADR-0067
/// decision 5, drawn: the key block in the fingerprint's place says what
/// happened and what it stops, and offers no new key -- no control and
/// no confirmation, and no focus stop for one -- for any kind; Try again
/// stays where the kind may pass, reached by Tab, and a kind with nothing
/// to press leaves no gap where a button row would stand. Mutations: the
/// Make a new key button back in the block; the button row drawn with no
/// button in it.
#[test]
fn the_key_block_offers_no_new_key_and_try_again_where_it_may_pass() {
    use interweave_human_ui_model::KeyProblem;
    let mut view = view();
    // Tall enough for the whole page: the search finds what is on screen.
    view.window()
        .window()
        .set_size(slint::PhysicalSize::new(900, 1400));
    let mut model = UiModel::new();
    model.identity_shown(keyless(KeyProblem::Damaged));
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    settle();
    for line in [
        UiText::KeyStateTitle,
        UiText::KeyDamaged,
        UiText::KeyCannotShare,
        UiText::KeyNoNewKey,
    ] {
        assert!(shows(&view, text(line)), "{line:?}");
    }
    assert!(
        !shows(&view, text(UiText::Fingerprint)),
        "no fingerprint row"
    );
    assert!(
        !shows(&view, text(UiText::TryAgain)),
        "damage: no Try again"
    );
    // A kind with nothing to press: the block's last line, then the
    // PeerId's label at the page's spacing, as below Try again.
    let below = |view: &View, last: &str| {
        let (_, _, _, bottom) = bounds(view, last);
        let (_, top, _, _) = bounds(view, text(UiText::DetailsPeerId));
        top - bottom
    };
    let nothing_to_press = below(&view, text(UiText::KeyNoNewKey));

    let kinds = [
        KeyProblem::LostOnDevice,
        KeyProblem::BelowDevice,
        KeyProblem::OtherDevice,
        KeyProblem::NewerVersion,
        KeyProblem::Damaged,
        KeyProblem::Exposed,
        KeyProblem::DirUnsafe {
            folder: "/home/ada/.local/state/interweave/default/endpoint-keys".to_owned(),
        },
        KeyProblem::NotNow,
        KeyProblem::Missing,
    ];
    for problem in kinds {
        model.identity_shown(keyless(problem.clone()));
        view.render(&model);
        settle();
        assert!(shows(&view, text(UiText::KeyStateTitle)), "{problem:?}");
        for words in NEW_KEY_WORDS {
            assert!(!shows(&view, words), "{problem:?}: {words:?} drawn");
        }
        let met = tab_round(&view);
        assert!(
            !met.iter().any(|at| at.contains("new")),
            "{problem:?}: a focus stop for a new key: {met:?}"
        );
        let offers = problem.offers_try_again();
        assert_eq!(shows(&view, text(UiText::TryAgain)), offers, "{problem:?}");
        assert_eq!(
            shows(&view, text(UiText::KeyNoNewKey)),
            !offers,
            "{problem:?}: KeyNoNewKey exactly where Try again is not offered"
        );
        assert_eq!(
            met.iter().any(|at| at == "own-key-try"),
            offers,
            "{problem:?}: Tab reaches Try again where it is offered: {met:?}"
        );
        if matches!(problem, KeyProblem::DirUnsafe { .. }) {
            assert!(met.iter().any(|at| at == "own-key-path"), "{met:?}");
        }
        assert!(
            met.iter().any(|at| at == "own-save"),
            "{problem:?}: Save still reached: {met:?}"
        );
        if problem == KeyProblem::NotNow {
            let under_try_again = below(&view, text(UiText::TryAgain));
            assert!(
                (nothing_to_press - under_try_again).abs() < 0.5,
                "no gap where the button row was: {nothing_to_press} below the \
                 last line, {under_try_again} below Try again"
            );
        }
    }
}

/// Sections 4.3 and 8, acceptance items 4 and 18, drawn: the share sheet
/// while the key folder is not safe says why with the folder's location,
/// that the card cannot be shared, and offers Open your card -- focused --
/// in Share's place.
#[test]
fn the_share_sheet_says_the_key_cannot_be_used_and_opens_the_card_page() {
    use interweave_human_ui_model::KeyProblem;
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::PhysicalSize::new(900, 1400));
    let mut model = UiModel::new();
    model.identity_shown(keyless(KeyProblem::DirUnsafe {
        folder: "/home/ada/.local/state/interweave/default/identity-keys".to_owned(),
    }));
    let _ = shown(&mut view, &mut model, P);
    press(&view, text(UiText::MoreOptions));
    press_overflow_share(&view);
    let _ = intents(&mut view, &mut model);
    settle();
    for line in [
        UiText::KeyDirUnsafe,
        UiText::KeyCannotShareHere,
        UiText::KeyOpenCard,
    ] {
        assert!(shows(&view, text(line)), "{line:?}");
    }
    assert!(
        !shows(&view, text(UiText::ShareCardAction)),
        "no Share, never shown disabled"
    );
    assert!(
        !shows(&view, text(UiText::KeyNoNewKey)),
        "never in the share sheet"
    );
    for note in [UiText::ShareCardNote, UiText::ShareCardNoteNoPhoto] {
        assert!(!shows(&view, text(note)), "no note: nothing goes: {note:?}");
    }
    assert_eq!(view.window().get_focus_target(), "share-open-card");
    press(&view, text(UiText::KeyOpenCard));
    let _ = intents(&mut view, &mut model);
    assert!(shows(&view, text(UiText::KeyStateTitle)), "the card page");
    for words in NEW_KEY_WORDS {
        assert!(!shows(&view, words), "no new key there: {words:?}");
    }
    assert!(shows(&view, text(UiText::TryAgain)));
}

/// The unsaved-changes dialog's two actions are one per line, each the
/// width of its title's column, Close without saving first, as the
/// proposal's: at 320 px with 200 % text the two labels cannot sit side
/// by side, and the longer one wraps inside its button. Mutations: the
/// actions back on one line; Close without saving not wrapping.
#[test]
fn the_unsaved_changes_dialog_fits_a_narrow_window_with_large_text() {
    let width = 320.0;
    let mut view = view();
    i_slint_core::window::WindowInner::from_pub(view.window().window())
        .context()
        .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(28.0)));
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, 2400.0));
    let mut model = UiModel::new();
    model.identity_shown(IdentityView {
        endpoint: human(),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: false,
        photo: None,
        key: interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        peer: Some(peer(Q)),
        person_saved: true,
    });
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    settle();
    view.window().set_own_given("Grace".into());
    assert!(view.window().invoke_handle_back());
    settle();
    assert!(view.window().get_own_discard_open());

    let title = bounds(&view, text(UiText::CardDiscardChanges));
    let close = bounds(&view, text(UiText::DiscardChanges));
    let keep = bounds(&view, text(UiText::KeepEditing));
    for (label, b) in [("title", title), ("Close", close), ("Continue", keep)] {
        assert!(
            b.0 >= 0.0 && b.2 <= width,
            "{label} at {b:?}, inside {width} px"
        );
    }
    assert!(close.3 <= keep.1, "Close without saving on a line above");
    for (label, b) in [("Close", close), ("Continue", keep)] {
        assert!(
            (b.0 - title.0).abs() < 0.5 && (b.2 - title.2).abs() < 0.5,
            "{label} the column's full width: {b:?}, the title {title:?}"
        );
    }
}

/// The bounds of the one element labelled `label`.
fn bounds(view: &View, label: &str) -> (f32, f32, f32, f32) {
    let found = labelled(view, label);
    assert_eq!(found.len(), 1, "one {label:?}");
    let (at, size) = (found[0].absolute_position(), found[0].size());
    (at.x, at.y, at.x + size.width, at.y + size.height)
}

/// A proposal's row holds what it says: its heading and its Accept lie
/// inside the card's fill, so the card is drawn behind them and the list
/// reaches its end. Its children were all conditional once, which pass no
/// size up, and the card was drawn 0 px tall with its text spilling below
/// it; then, its size implicit, measured before its lines wrapped, and a
/// phone drew Accept under it. Mutations: the card's body layout taken
/// away; its two height bindings taken away.
#[test]
fn a_proposal_row_is_as_tall_as_what_it_says() {
    let mut view = view();
    // Phone-wide, where its lines wrap most.
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 800.0));
    common::phone_text(view.window().window());
    let mut model = UiModel::new();
    model.card_received(proposal(1, P, card("Ada", false), context()));
    let _ = shown(&mut view, &mut model, P);
    let cards: Vec<ElementHandle> =
        ElementHandle::find_by_element_type_name(view.window(), "ProposalCard").collect();
    assert_eq!(cards.len(), 1, "one card");
    let (at, size) = (cards[0].absolute_position(), cards[0].size());
    let card = (at.x, at.y, at.x + size.width, at.y + size.height);
    let heading = fill(text(UiText::CardProposal), &[("name", &isolated("Ada"))]);
    for label in [heading.as_str(), text(UiText::CardAccept)] {
        let inner = bounds(&view, label);
        assert!(
            inner.1 >= card.1 && inner.3 <= card.3,
            "{label:?} at {inner:?} inside the card at {card:?}"
        );
    }
}

/// Its case D card as a phone draws it, with its longest Accept label,
/// "Accept as a new contact": the window `width` wide, text at `font`
/// px when given (Android's 200 % is 28). Every edge is checked against
/// the window and the card, and the answers against each other.
fn case_d_at(width: f32, font: Option<f32>) {
    let mut view = view();
    if let Some(px) = font {
        i_slint_core::window::WindowInner::from_pub(view.window().window())
            .context()
            .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(px)));
    }
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, 2400.0));
    let mut model = UiModel::new();
    model.card_received(proposal(
        1,
        P,
        card("Ada", false),
        ProposalContext {
            same_name: vec![ContactRef {
                contact_id: "c2".to_owned(),
                name: "Ada".to_owned(),
            }],
            ..context()
        },
    ));
    let _ = shown(&mut view, &mut model, P);
    assert!(shows(&view, text(UiText::AcceptAsNew)), "case D");
    let cards: Vec<ElementHandle> =
        ElementHandle::find_by_element_type_name(view.window(), "ProposalCard").collect();
    let (at, size) = (cards[0].absolute_position(), cards[0].size());
    let card = (at.x, at.y, at.x + size.width, at.y + size.height);
    assert!(
        card.0 >= 0.0 && card.2 <= width,
        "the card at {card:?}, inside {width} px"
    );
    let decline = bounds(&view, text(UiText::CardDecline));
    let accept = bounds(&view, text(UiText::AcceptAsNew));
    for (label, b) in [("Decline", decline), ("Accept", accept)] {
        assert!(
            b.0 >= card.0 && b.2 <= card.2 && b.1 >= card.1 && b.3 <= card.3,
            "{label} at {b:?} inside the card at {card:?}"
        );
    }
    assert!(decline.3 <= accept.1, "Decline on a line above Accept");
    assert!(
        (decline.0 - accept.0).abs() < 0.5 && (decline.2 - accept.2).abs() < 0.5,
        "each the column's full width: {decline:?} {accept:?}"
    );
}

/// A proposal's answers are one per line, each the full width of the
/// card's column, Decline first: a case D card fits a phone with its
/// longest Accept (ux-designer's answer of 2026-10-25 to design section
/// 8, provisional until the contact-cards revision). Copy `PeerId` sat on
/// the action line once and pushed it 23 px past its row. Mutations:
/// Copy `PeerId` back on the action line; the answers on one line.
#[test]
fn a_proposal_fits_a_phone_with_its_longest_accept() {
    case_d_at(390.0, None);
}

/// The same at 320 px with 200 % text, where "Accept as a new contact"
/// no longer fits one line and wraps inside its button. Mutation:
/// Accept's label not wrapping (`wraps` off), which sets the card wider
/// than the window.
#[test]
fn a_proposal_fits_a_narrow_window_with_large_text() {
    case_d_at(320.0, Some(28.0));
}

/// Contact-cards design section 6.3 on the card pages: Delete contact's
/// snackbar shows on the Contacts list with its Undo, which raises the
/// Undo and, once the contact is back, sends focus to its row; leaving
/// the card pages closes it. Remove photo's shows on the contact's page,
/// and its Undo sends focus back to Remove photo. Mutations: leaving not
/// closing it; the restored focus not mapped, to the row or to Remove
/// photo.
#[test]
fn a_contacts_delete_and_photo_removal_show_their_undo_on_the_card_pages() {
    use interweave_human_ui_model::ContactChange;
    let mut view = view();
    let mut model = UiModel::new();
    let ada = ContactView {
        photo: Some(photo()),
        photo_from_card: Some(true),
        photo_at: Some(NOW),
        ..contact("c1", "Ada", P)
    };
    model.contacts_listed(vec![ada.clone()]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");

    // As the facade answers a Delete: the list, then the change.
    model.contacts_listed(Vec::new());
    model.contact_changed("c1".to_owned(), ContactChange::Deleted, 1);
    let _ = intents(&mut view, &mut model);
    assert!(shows(&view, text(UiText::ConfirmContactDeleted)));
    press(&view, text(UiText::Undo));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::UndoContact {
            contact_id: "c1".to_owned(),
            change: ContactChange::Deleted,
            hold: 1,
        }]
    );
    model.contacts_listed(vec![ada.clone()]);
    model.contact_restored("c1", ContactChange::Deleted);
    let _ = intents(&mut view, &mut model);
    settle();
    // Where focus is, not only where it was asked for: a row taking no
    // focus request once left it on the back arrow.
    assert_eq!(view.window().get_focus_id().as_str(), "contact:0");

    // Deleted again, then the card pages left: the snackbar closes.
    model.contacts_listed(Vec::new());
    model.contact_changed("c1".to_owned(), ContactChange::Deleted, 2);
    let _ = intents(&mut view, &mut model);
    assert!(shows(&view, text(UiText::ConfirmContactDeleted)));
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    let _ = intents(&mut view, &mut model);
    assert!(model.snackbar().is_none(), "closed by leaving");
    assert_eq!(model.take_released().contacts, vec![2]);
    assert!(!shows(&view, text(UiText::ConfirmContactDeleted)));

    // Remove photo, on the contact's page.
    model.contacts_listed(vec![ada.clone()]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    press(&view, text(UiText::RemovePhoto));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::SetContactPhoto {
            contact_id: "c1".to_owned(),
            photo: PhotoEdit::Remove,
        }]
    );
    model.contacts_listed(vec![ContactView {
        photo: None,
        photo_from_card: Some(false),
        ..ada.clone()
    }]);
    model.contact_changed("c1".to_owned(), ContactChange::PhotoRemoved, 3);
    let _ = intents(&mut view, &mut model);
    assert!(shows(&view, text(UiText::ConfirmPhotoRemoved)));
    press(&view, text(UiText::Undo));
    let _ = intents(&mut view, &mut model);
    model.contacts_listed(vec![ada]);
    model.contact_restored("c1", ContactChange::PhotoRemoved);
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_focus_id().as_str(),
        "contact-remove-photo"
    );
}

/// Message-swipe acceptance 24 on a contact's page: Remove photo's
/// snackbar waits while focus is between the control its action left focus
/// on and its Undo (the page's controls in the page's layout order), and
/// the full time runs once focus is above it. Mutations: the page ranked
/// as the conversation; the single-shot timer kept.
#[test]
fn a_contact_pages_snackbar_waits_on_the_way_to_its_undo() {
    use interweave_human_ui_model::ContactChange;
    let clock = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    let mut view = view();
    let c = std::rc::Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    let mut model = UiModel::new();
    let ada = ContactView {
        photo: Some(photo()),
        photo_from_card: Some(true),
        photo_at: Some(NOW),
        ..contact("c1", "Ada", P)
    };
    model.contacts_listed(vec![ada.clone()]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    press(&view, text(UiText::RemovePhoto));
    let _ = intents(&mut view, &mut model);
    model.contacts_listed(vec![ContactView {
        photo: None,
        photo_from_card: Some(false),
        ..ada
    }]);
    model.contact_changed("c1".to_owned(), ContactChange::PhotoRemoved, 3);
    let _ = intents(&mut view, &mut model);
    assert!(shows(&view, text(UiText::ConfirmPhotoRemoved)));
    // Where the action left focus, as the clock's first look finds it.
    view.window().set_focus_id("contact-name".into());
    let second = std::time::Duration::from_secs(1);
    step(&clock, std::time::Duration::from_millis(100));
    let _ = intents(&mut view, &mut model);
    for inside in ["contact-name", "contact-save", "undo"] {
        view.window().set_focus_id(inside.into());
        for _ in 0..10 {
            step(&clock, second);
            let _ = intents(&mut view, &mut model);
        }
        assert!(model.snackbar().is_some(), "waits on {inside}");
    }
    view.window().set_focus_id("cards-title".into());
    for _ in 0..5 {
        step(&clock, second);
        let _ = intents(&mut view, &mut model);
    }
    assert!(model.snackbar().is_some(), "5 s above the page's control");
    for _ in 0..2 {
        step(&clock, second);
        let _ = intents(&mut view, &mut model);
    }
    assert!(model.snackbar().is_none(), "6 s after leaving the span");
}

/// #433 F6, contact-cards design 5.4.1 cases U and E as the row draws
/// them: the values Accept changes and the person's edits it keeps, each
/// a line read right after the context line. Mutation: the value lines
/// not drawn.
#[test]
fn a_proposal_reads_the_values_accept_changes_after_its_context_line() {
    let mut view = view();
    let mut model = UiModel::new();
    let countess = ContactRef {
        contact_id: "c1".to_owned(),
        name: "Countess".to_owned(),
    };
    model.card_received(proposal(
        1,
        P,
        card("Ada", true),
        ProposalContext {
            updates: Some(countess.clone()),
            values: interweave_human_ui_model::ValueChanges {
                new_name: Some("Ada King".to_owned()),
                photo: interweave_human_ui_model::PhotoChange::New,
                ..interweave_human_ui_model::ValueChanges::default()
            },
            ..context()
        },
    ));
    let _ = shown(&mut view, &mut model, P);
    let context_line = fill(
        text(UiText::CardUpdates),
        &[("name", &isolated("Countess"))],
    );
    let new_name = fill(
        text(UiText::CardUpdatesName),
        &[("name", &isolated("Ada King"))],
    );
    let at = reading_index(&view, &context_line);
    assert_eq!(reading_index(&view, &new_name), at + 1, "case U, the name");
    assert_eq!(
        reading_index(&view, text(UiText::CardUpdatesPhoto)),
        at + 2,
        "and the photo"
    );

    model.card_received(proposal(
        2,
        Q,
        card("Ada", true),
        ProposalContext {
            updates: Some(countess),
            values: interweave_human_ui_model::ValueChanges {
                kept_name: true,
                photo: interweave_human_ui_model::PhotoChange::Kept,
                ..interweave_human_ui_model::ValueChanges::default()
            },
            ..context()
        },
    ));
    let _ = shown(&mut view, &mut model, Q);
    let kept = fill(
        text(UiText::CardKeepsEdit),
        &[("name", &isolated("Countess"))],
    );
    let at = reading_index(&view, &context_line);
    assert_eq!(reading_index(&view, &kept), at + 1, "case E, the name");
    assert_eq!(
        reading_index(&view, text(UiText::CardKeepsPhoto)),
        at + 2,
        "and the photo"
    );

    // Case E with a card carrying no photo: the edit stays, and the
    // contact's photo, from a card, goes (#435).
    model.card_received(proposal(
        3,
        R,
        card("Ada", false),
        ProposalContext {
            updates: Some(ContactRef {
                contact_id: "c3".to_owned(),
                name: "Countess".to_owned(),
            }),
            values: interweave_human_ui_model::ValueChanges {
                kept_name: true,
                photo: interweave_human_ui_model::PhotoChange::Removed,
                ..interweave_human_ui_model::ValueChanges::default()
            },
            ..context()
        },
    ));
    let _ = shown(&mut view, &mut model, R);
    let at = reading_index(&view, &context_line);
    assert_eq!(reading_index(&view, &kept), at + 1, "case E, the name");
    assert_eq!(
        reading_index(&view, text(UiText::CardUpdatesPhotoRemoved)),
        at + 2,
        "and the photo that goes"
    );
    assert!(!shows(&view, text(UiText::CardUpdatesPhoto)));
}

/// Contact-cards design 5.4.2: an Accept whose card photo was unusable
/// says so on the confirmation row, and says the previous photo went too
/// when the Accept removed one. Mutation: the note ignoring
/// `photo_removed`.
#[test]
fn an_unusable_photo_note_says_when_the_previous_photo_went() {
    let mut view = view();
    let mut model = UiModel::new();
    for (n, from, removed) in [(1, P, false), (2, Q, true)] {
        model.card_received(proposal(n, from, card("Ada", true), context()));
        let _ = shown(&mut view, &mut model, from);
        press(&view, text(UiText::CardAccept));
        let _ = intents(&mut view, &mut model);
        model.card_resolved(
            row(n),
            CardOutcome::Accepted {
                contact_id: format!("c{n}"),
                name: "Ada".to_owned(),
                created: false,
                photo_dropped: true,
                photo_removed: removed,
            },
        );
        model.contacts_listed(vec![contact(&format!("c{n}"), "Ada", from)]);
        view.render(&model);
        settle();
        let (said, not) = if removed {
            (UiText::CardPhotoNotUsedRemoved, UiText::CardPhotoNotUsed)
        } else {
            (UiText::CardPhotoNotUsed, UiText::CardPhotoNotUsedRemoved)
        };
        assert!(shows(&view, text(said)), "removed {removed}");
        assert!(!shows(&view, text(not)), "removed {removed}");
    }
}

/// One key pressed and released.
fn key(view: &View, key: slint::platform::Key) {
    let text: slint::SharedString = key.into();
    let window = view.window().window();
    window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
}

/// Contact-cards design 5.4.1 and section 9: a row showing `CardSameName`
/// links the contact it names, "Open your contact {name}", in focus order
/// after Copy `PeerId` and before Decline; the link opens that contact's
/// page, and Back returns to the link in its conversation. A note that is
/// no same-name warning has no link. Mutations: the link dropped from the
/// note; Close not returning to it.
#[test]
fn a_same_name_warning_links_its_contact_and_back_returns_to_the_link() {
    use slint::platform::Key;
    let mut view = view();
    let mut model = UiModel::new();
    model.contacts_listed(vec![contact("c1", "Ada", Q), contact("c2", "Bea", R)]);
    model.card_received(proposal(
        1,
        P,
        card("Ada", false),
        ProposalContext {
            same_name: vec![ContactRef {
                contact_id: "c1".to_owned(),
                name: "Ada".to_owned(),
            }],
            shares_node: vec![ContactRef {
                contact_id: "c2".to_owned(),
                name: "Bea".to_owned(),
            }],
            ..context()
        },
    ));
    let _ = shown(&mut view, &mut model, P);
    let link = fill(text(UiText::ShowContact), &[("name", &isolated("Ada"))]);
    assert_eq!(labelled(&view, &link).len(), 1, "the same-name note's");
    let other = fill(text(UiText::ShowContact), &[("name", &isolated("Bea"))]);
    assert!(!shows(&view, &other), "a shares-a-device note has none");

    let window = view.window();
    window.set_focus_target("proposal-copy:0".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    assert_eq!(window.get_focus_id(), "proposal-copy:0");
    let order: Vec<String> = (0..3)
        .map(|_| {
            key(&view, Key::Tab);
            view.window().get_focus_id().to_string()
        })
        .collect();
    assert_eq!(
        order,
        [
            "proposal-contact:0:0",
            "proposal-decline:0",
            "proposal-accept:0"
        ],
        "Copy PeerId, the link, Decline, Accept"
    );

    key(&view, Key::Backtab);
    key(&view, Key::Backtab);
    assert_eq!(view.window().get_focus_id(), "proposal-contact:0:0");
    key(&view, Key::Return);
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contact
    );
    assert_eq!(view.window().get_contact_title(), isolated("Ada"));
    assert_eq!(view.window().get_focus_id(), "close-cards");

    key(&view, Key::Return);
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::None
    );
    assert!(shows(&view, &link), "the conversation, shown again");
    assert_eq!(
        view.window().get_focus_id(),
        "proposal-contact:0:0",
        "Back returns to the link"
    );
}

/// Contact-cards 5.7.5: on a phone, a notification of the identity in
/// front opened while the contact page a proposal's link opened is over
/// its conversation: the page closes with the conversation, Chats shows,
/// focus on that conversation's row ("also where a page of this note
/// ... over that conversation closed with it"). Mutation (as run): the
/// link's page left out of `card_page_over_shown` -- focus goes nowhere
/// on the list.
#[test]
fn a_front_notification_over_a_contact_a_link_opened_on_a_phone_focuses_the_row() {
    let view = link_page_then_front(390.0);
    assert!(view.window().get_list_shown(), "Chats");
    assert!(
        focus(&view).starts_with("conversation:"),
        "the conversation's row: {}",
        focus(&view)
    );
}

/// The same beside the list: §5.7.5 keeps only a share sheet up over its
/// conversation, so the link's page is "anywhere else" -- it closes,
/// focus on the title of Chats (the coordinator's ruling of 2026-12-25).
/// Mutation (as run): no focus asked when the notification closes a page
/// -- focus stays on the page's back arrow that went.
#[test]
fn a_front_notification_over_a_contact_a_link_opened_beside_the_list_focuses_chats_title() {
    let view = link_page_then_front(1000.0);
    assert!(!view.window().get_narrow(), "control: wide");
    assert_eq!(focus(&view), "conversations-heading");
}

/// A window `width` wide showing P's proposal, its same-name link pressed
/// to the contact's page, then a notification of the identity in front
/// opened and taken.
fn link_page_then_front(width: f32) -> View {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, 1600.0));
    common::phone_or_desktop_text(view.window().window(), width < 600.0);
    let mut model = UiModel::new();
    model.contacts_listed(vec![contact("c1", "Ada", Q)]);
    model.card_received(proposal(
        1,
        P,
        card("Ada", false),
        ProposalContext {
            same_name: vec![ContactRef {
                contact_id: "c1".to_owned(),
                name: "Ada".to_owned(),
            }],
            ..context()
        },
    ));
    let _ = shown(&mut view, &mut model, P);
    let link = fill(text(UiText::ShowContact), &[("name", &isolated("Ada"))]);
    press(&view, &link);
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contact,
        "control: the link's contact"
    );
    view.show_front_chats();
    let _ = intents(&mut view, &mut model);
    settle();
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::None
    );
    view
}

/// Contact-cards design section 9's focus table, "contact deleted": the
/// Contacts list's first row once the list is drawn without the deleted
/// contact, else the page's back arrow, the empty text being no focus
/// stop. Mutation: the focus left on the back arrow after the delete.
#[test]
fn a_deleted_contact_leaves_focus_on_the_lists_first_row() {
    let mut view = view();
    let mut model = UiModel::new();
    model.contacts_listed(vec![contact("c1", "Ada", P), contact("c2", "Bob", Q)]);
    view.render(&model);
    let delete = |view: &mut View, model: &mut UiModel, name: &str, id: &str| {
        open_contact(view, model, name);
        press(view, text(UiText::ContactOptions));
        settle();
        press(view, text(UiText::DeleteContact));
        assert_eq!(
            intents(view, model),
            vec![Intent::DeleteContact {
                contact_id: id.to_owned()
            }]
        );
        settle();
    };

    delete(&mut view, &mut model, "Ada", "c1");
    assert_eq!(view.window().get_focus_id(), "close-cards", "until it goes");
    model.contacts_listed(vec![contact("c2", "Bob", Q)]);
    view.render(&model);
    settle();
    assert_eq!(view.window().get_focus_id(), "contact:0", "Bob's row");

    delete(&mut view, &mut model, "Bob", "c2");
    model.contacts_listed(Vec::new());
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_focus_id(),
        "contacts-empty",
        "none left: its empty text"
    );
}

/// #440 F1: a card page left some other way than its Back -- another
/// conversation chosen -- forgets the way back it was opened with, so a
/// later Back from a page the app options opened is that page's own: the
/// list shown, no old proposal link focused, no old share sheet opened.
/// Mutations: `forget_returns` not called when a card page opens from
/// the app options, or from a proposal's link; the share sheet's way
/// back set before the open, which forgets it.
#[test]
fn a_card_page_left_another_way_forgets_its_way_back() {
    use interweave_human_ui_model::KeyProblem;
    use slint::platform::Key;
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(keyless(KeyProblem::DirUnsafe {
        folder: "/home/ada/.local/state/interweave/default/identity-keys".to_owned(),
    }));
    model.contacts_listed(vec![contact("c1", "Ada", Q)]);
    model.card_received(proposal(
        1,
        P,
        card("Ada", false),
        ProposalContext {
            same_name: vec![ContactRef {
                contact_id: "c1".to_owned(),
                name: "Ada".to_owned(),
            }],
            ..context()
        },
    ));
    let back_from_contacts = |view: &mut View, model: &mut UiModel| {
        let _ = shown(view, model, P);
        press(view, text(UiText::AppOptions));
        press(view, text(UiText::ContactsTitle));
        let _ = intents(view, model);
        settle();
        assert_eq!(view.window().get_focus_id(), "cards-title");
        press(view, text(UiText::BackToConversations));
        let _ = intents(view, model);
        settle();
    };

    // The proposal's link, then another conversation.
    let _ = shown(&mut view, &mut model, P);
    let link = fill(text(UiText::ShowContact), &[("name", &isolated("Ada"))]);
    press(&view, &link);
    let _ = intents(&mut view, &mut model);
    let _ = shown(&mut view, &mut model, R);
    back_from_contacts(&mut view, &mut model);
    assert!(view.window().get_list_shown(), "Back is the page's own");
    assert_ne!(view.window().get_focus_id(), "proposal-contact:0:0");

    // The share sheet's Open your card: its Back is to the sheet.
    let open_card_from_share = |view: &mut View, model: &mut UiModel| {
        let _ = shown(view, model, P);
        press(view, text(UiText::MoreOptions));
        press_overflow_share(view);
        let _ = intents(view, model);
        settle();
        press(view, text(UiText::KeyOpenCard));
        let _ = intents(view, model);
        settle();
    };
    open_card_from_share(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id(), "cards-title");
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    assert!(view.window().get_share_open(), "control: back to the sheet");
    view.window().set_share_open(false);

    // A valid Save returns there too, as Back does (design 5.2). Mutation:
    // Save closing the page without its way back.
    open_card_from_share(&mut view, &mut model);
    press(&view, text(UiText::Save));
    let _ = intents(&mut view, &mut model);
    save_ends(&mut view, &mut model, OwnSaveEnd::Written);
    assert!(view.window().get_share_open(), "saved, back to the sheet");
    view.window().set_share_open(false);

    // Then another conversation chosen instead.
    open_card_from_share(&mut view, &mut model);
    let _ = shown(&mut view, &mut model, R);
    back_from_contacts(&mut view, &mut model);
    assert!(!view.window().get_share_open(), "no old share sheet");

    // The sheet's way back left the same way, then a proposal's link:
    // its Back is the link's alone (round 2).
    open_card_from_share(&mut view, &mut model);
    let _ = shown(&mut view, &mut model, R);
    let _ = shown(&mut view, &mut model, P);
    press(&view, &link);
    let _ = intents(&mut view, &mut model);
    settle();
    key(&view, Key::Return);
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(!view.window().get_share_open(), "no old share sheet");
    assert_eq!(view.window().get_focus_id(), "proposal-contact:0:0");
}

/// What the window's announcement slots say now.
fn announced(view: &View) -> Vec<String> {
    ["AppWindow::announce-a", "AppWindow::announce-b"]
        .iter()
        .flat_map(|id| ElementHandle::find_by_element_id(view.window(), id))
        .filter_map(|e| e.accessible_label().map(|l| l.to_string()))
        .filter(|l| !l.is_empty())
        .collect()
}

/// Contact-cards design 5.2, with the focus and speech #443 proposes:
/// Add a photo opens the platform's picker, and what it picks goes to the
/// facade side to prepare; a cancel changes nothing. While it is prepared
/// the circle reads `CardPhotoPreparing`; once ready it shows the photo
/// and reads `CardPhotoLabel`, Change photo and Remove photo are offered,
/// focus stays on the button and `PhotoAdded` is announced; an unusable
/// one shows and announces `PhotoUnusable`; closing the page lets an
/// unsaved choice go. Mutations: the picked bytes not raised; the circle's
/// label left as it was; no announcement when the photo is ready; Close
/// keeping the choice.
#[test]
fn the_editor_chooses_a_photo_through_the_platforms_picker() {
    let mut view = view();
    record_picks(&mut view);
    let mut model = UiModel::new();
    model.identity_shown(IdentityView {
        endpoint: human(),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: false,
        photo: None,
        key: interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        peer: Some(peer(Q)),
        person_saved: true,
    });
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(
        !shows(&view, text(UiText::CardPhotoElsewhere)),
        "a picker here"
    );
    assert!(
        shows(&view, text(UiText::CardPhotoNone)),
        "the circle, no photo"
    );
    assert!(!shows(&view, text(UiText::RemovePhoto)));

    press(&view, text(UiText::AddPhoto));
    let _ = intents(&mut view, &mut model);
    assert_eq!(picks().len(), 1, "the platform's picker");
    view.photo_picked(last_request(), None);
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "a cancel: nothing"
    );

    pick(&mut view, &mut model, Some(vec![1, 2, 3]));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ChooseOwnPhoto(vec![1, 2, 3])]
    );
    settle();
    assert_eq!(view.window().get_focus_id(), "own-choose-photo");
    let first = model.own_photo_chosen();
    view.render(&model);
    settle();
    assert!(shows(&view, text(UiText::CardPhotoPreparing)));
    assert!(view.window().get_own_photo_preparing());
    assert!(announced(&view).is_empty(), "the start is not announced");

    model.own_photo_prepared(first, Some(photo()));
    view.render(&model);
    settle();
    assert!(shows(&view, text(UiText::CardPhotoLabel)));
    assert!(shows(&view, text(UiText::ChangePhoto)));
    assert!(shows(&view, text(UiText::RemovePhoto)));
    assert!(images(&view) >= 1, "the prepared photo, drawn");
    assert_eq!(announced(&view), vec![text(UiText::PhotoAdded).to_owned()]);
    assert_eq!(view.window().get_focus_id(), "own-choose-photo");

    press(&view, text(UiText::ChangePhoto));
    let _ = intents(&mut view, &mut model);
    view.photo_picked(last_request(), Some(vec![9]));
    let _ = intents(&mut view, &mut model);
    let second = model.own_photo_chosen();
    view.render(&model);
    model.own_photo_prepared(second, None);
    view.render(&model);
    settle();
    assert!(shows(&view, text(UiText::PhotoUnusable)));
    assert_eq!(
        announced(&view),
        vec![text(UiText::PhotoUnusable).to_owned()]
    );

    view.window().invoke_close_cards();
    let raised = intents(&mut view, &mut model);
    assert!(
        raised.contains(&Intent::ForgetOwnPhoto),
        "the unsaved choice goes: {raised:?}"
    );
}

/// Contact-cards design 5.4 and 5.4.1 as #443 left them: case S says
/// `CardSame` only when nothing is kept by a local choice, the kept line
/// standing in its place otherwise; `CardIncludesPhoto` shows only when
/// Accept would write the card's photo. Mutations: `CardSame` drawn beside
/// a kept line; the photo line drawn whenever the card carries one.
#[test]
fn a_matching_card_says_it_matches_only_when_nothing_is_kept() {
    use interweave_human_ui_model::{PhotoChange, ValueChanges};
    let mut view = view();
    let mut model = UiModel::new();
    let ada = ContactRef {
        contact_id: "c1".to_owned(),
        name: "Ada".to_owned(),
    };
    let same = fill(text(UiText::CardSame), &[("contact", &isolated("Ada"))]);
    let judged = |photo: PhotoChange, matches: bool| ProposalContext {
        updates: Some(ada.clone()),
        changes_nothing: matches,
        values: ValueChanges {
            photo,
            ..ValueChanges::default()
        },
        ..context()
    };

    model.card_received(proposal(
        1,
        P,
        card("Ada", true),
        judged(PhotoChange::KeptNone, true),
    ));
    let _ = shown(&mut view, &mut model, P);
    assert!(shows(&view, text(UiText::CardKeepsNoPhoto)));
    assert!(!shows(&view, &same), "the kept line in its place");
    assert!(
        !shows(&view, text(UiText::CardIncludesPhoto)),
        "the photo is not used"
    );

    model.card_received(proposal(
        2,
        Q,
        card("Ada", false),
        judged(PhotoChange::Unchanged, true),
    ));
    let _ = shown(&mut view, &mut model, Q);
    assert!(shows(&view, &same), "nothing kept: it matches");

    model.card_received(proposal(
        3,
        R,
        card("Ada", true),
        judged(PhotoChange::New, false),
    ));
    let _ = shown(&mut view, &mut model, R);
    assert!(
        shows(&view, text(UiText::CardIncludesPhoto)),
        "control: written"
    );
}

/// #449 F1: the editor's circle draws the card's saved photo when it
/// opens with nothing chosen, and the new one after a Save that changed
/// it, not a blank or an earlier one. Mutation: the circle's image set
/// only when the photo step changes.
#[test]
fn the_editor_draws_the_saved_photo_and_follows_a_new_one() {
    let mut view = view();
    record_picks(&mut view);
    let mut model = UiModel::new();
    let identity = |photo: Option<Photo>| IdentityView {
        endpoint: human(),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: photo.is_some(),
        photo,
        key: interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        peer: Some(peer(Q)),
        person_saved: true,
    };
    model.identity_shown(identity(Some(photo())));
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    settle();
    let drawn = |view: &View| {
        let image = view.window().get_own_edit_photo();
        let size = image.size();
        (size.width, size.height)
    };
    assert!(view.window().get_own_edit_has_photo());
    assert_eq!(drawn(&view), (4, 4), "the saved photo, drawn");

    let other = Photo {
        width: 8,
        height: 8,
        rgba: vec![90; 256],
    };
    model.identity_shown(identity(Some(other)));
    view.render(&model);
    assert_eq!(drawn(&view), (8, 8), "the card's new photo");
}

/// #449 F2, design 5.2: while a choice is prepared the buttons and circle
/// stay as they were before it -- Change photo and Remove photo over a
/// photo prepared earlier, Add a photo and no Remove photo after a
/// removal -- and an unusable choice leaves them so. Mutation: the circle
/// following the saved card while a choice is prepared.
#[test]
fn while_a_photo_is_prepared_the_editor_stays_as_it_was_before() {
    let mut view = view();
    record_picks(&mut view);
    let mut model = UiModel::new();
    model.identity_shown(IdentityView {
        endpoint: human(),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: false,
        photo: None,
        key: interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        peer: Some(peer(Q)),
        person_saved: true,
    });
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    let first = model.own_photo_chosen();
    model.own_photo_prepared(first, Some(photo()));
    view.render(&model);

    let _second = model.own_photo_chosen();
    view.render(&model);
    assert!(
        shows(&view, text(UiText::ChangePhoto)),
        "as before the choice"
    );
    assert!(shows(&view, text(UiText::RemovePhoto)));
    assert!(view.window().get_own_edit_has_photo(), "the earlier photo");
    let third = model.own_photo_chosen();
    model.own_photo_prepared(third, None);
    view.render(&model);
    assert!(shows(&view, text(UiText::PhotoUnusable)));
    assert!(shows(&view, text(UiText::ChangePhoto)), "still as before");

    model.own_photo_removed();
    let _fourth = model.own_photo_chosen();
    view.render(&model);
    assert!(
        shows(&view, text(UiText::AddPhoto)),
        "the removal stays shown"
    );
    assert!(!shows(&view, text(UiText::RemovePhoto)));
    assert!(!view.window().get_own_edit_has_photo());
}

/// A tap at `at`, in the window's logical pixels.
fn tap_at(view: &View, at: (f32, f32)) {
    use slint::platform::{PointerEventButton, WindowEvent};
    let position = slint::LogicalPosition::new(at.0, at.1);
    let window = view.window().window();
    window.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    window.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
    settle();
}

/// The own card editor open for `identity`, ready to be changed.
fn own_editor(identity: IdentityView) -> (View, UiModel) {
    let mut view = view();
    // Phone-wide: the editor covers the list, as on the phone.
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 1600.0));
    common::phone_text(view.window().window());
    record_picks(&mut view);
    let mut model = UiModel::new();
    model.identity_shown(identity);
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::OwnCard
    );
    (view, model)
}

fn ada(has_photo: bool, key: interweave_human_ui_model::OwnKey) -> IdentityView {
    IdentityView {
        endpoint: human(),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo,
        photo: has_photo.then(photo),
        key,
        peer: Some(peer(Q)),
        person_saved: true,
    }
}

/// Design 5.2's focus table: Continue editing gives focus back to the
/// field that had it, for EVERY control the editor offers -- each reached
/// by Tab from the given name, through the photo, the key and Save. Save,
/// Remove photo and the key's folder once took no focus request, and
/// focus went nowhere. Mutation: any one of them losing its request.
fn focus_comes_back_everywhere(
    key_state: interweave_human_ui_model::OwnKey,
    prepare: impl FnOnce(&mut UiModel),
    expect: &[&str],
) {
    let mut seen = Vec::new();
    {
        let (mut view, mut model) = own_editor(ada(true, key_state));
        prepare(&mut model);
        view.render(&model);
        settle();
        let window = view.window();
        window.set_own_given("Grace".into());
        window.set_focus_target("own-given".into());
        window.set_focus_seq(window.get_focus_seq() + 1);
        settle();
        let mut here = Vec::new();
        for _ in 0..40 {
            let at = view.window().get_focus_id().to_string();
            if here.contains(&at) {
                break;
            }
            assert!(view.window().invoke_handle_back(), "Back at {at}");
            let _ = intents(&mut view, &mut model);
            settle();
            assert!(view.window().get_own_discard_open(), "asked at {at}");
            assert_eq!(view.window().get_focus_id(), "discard-keep", "at {at}");
            press(&view, text(UiText::KeepEditing));
            let _ = intents(&mut view, &mut model);
            settle();
            assert!(!view.window().get_own_discard_open());
            assert_eq!(view.window().get_focus_id(), at.as_str(), "focus back");
            here.push(at);
            key(&view, slint::platform::Key::Tab);
            settle();
        }
        seen.extend(here);
    }
    for control in expect {
        assert!(
            seen.iter().any(|s| s.starts_with(control)),
            "{control} reached by Tab: {seen:?}"
        );
    }
}

#[test]
fn continue_editing_gives_focus_back_to_each_control() {
    focus_comes_back_everywhere(
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        |_| {},
        &["own-given", "own-surname", "own-remove-photo", "own-save"],
    );
}

/// On a wide window the list stands beside the editor: Back with focus
/// there, then Continue editing, puts focus on the editor's first field,
/// where the change is. Mutation: the return taken as it was.
#[test]
fn continue_editing_from_beside_the_editor_goes_to_its_first_field() {
    let (mut view, mut model) = own_editor(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1200.0, 1600.0));
    view.render(&model);
    settle();
    view.window().set_own_given("Grace".into());
    view.window().set_focus_target("own-given".into());
    view.window()
        .set_focus_seq(view.window().get_focus_seq() + 1);
    settle();
    let mut outside = None;
    for _ in 0..40 {
        key(&view, slint::platform::Key::Tab);
        settle();
        let at = view.window().get_focus_id().to_string();
        if !at.starts_with("own-") && at != "close-cards" {
            outside = Some(at);
            break;
        }
    }
    let outside = outside.expect("Tab reaches the list beside the editor");
    assert!(view.window().invoke_handle_back());
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(view.window().get_own_discard_open(), "asked from {outside}");
    press(&view, text(UiText::KeepEditing));
    settle();
    assert_eq!(view.window().get_focus_id(), "own-given", "from {outside}");
}

/// The same with the key's folder shown, a field of its own.
#[test]
fn continue_editing_gives_focus_back_to_the_key_folder() {
    focus_comes_back_everywhere(
        interweave_human_ui_model::OwnKey::Unusable(
            interweave_human_ui_model::KeyProblem::DirUnsafe {
                folder: "/home/ada/.local/share/interweave/keys".to_owned(),
            },
        ),
        |_| {},
        &["own-key-path"],
    );
}

/// The unsaved-changes dialog's other answers, beside Back: Escape and
/// the scrim are Continue editing, and Tab stays on its two buttons.
/// Mutations: Escape, the scrim or Continue editing's press not keeping
/// the editor; Tab leaving the dialog.
#[test]
fn the_unsaved_changes_dialog_answers_escape_the_scrim_and_tab() {
    let (mut view, mut model) = own_editor(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    let ask = |view: &mut View, model: &mut UiModel| {
        let window = view.window();
        window.set_focus_target("own-given".into());
        window.set_focus_seq(window.get_focus_seq() + 1);
        settle();
        assert!(view.window().invoke_handle_back());
        let _ = intents(view, model);
        settle();
        assert!(view.window().get_own_discard_open());
        assert_eq!(view.window().get_focus_id(), "discard-keep");
    };
    let kept = |view: &View, how: &str| {
        assert!(!view.window().get_own_discard_open(), "{how}: closed");
        assert_eq!(
            view.window().get_cards_page(),
            interweave_human_ui_slint::CardsPage::OwnCard,
            "{how}: the editor stays"
        );
        assert_eq!(
            view.window().get_own_given(),
            "Grace",
            "{how}: nothing lost"
        );
        assert_eq!(
            view.window().get_focus_id(),
            "own-given",
            "{how}: focus back"
        );
    };
    view.window().set_own_given("Grace".into());

    ask(&mut view, &mut model);
    let to = common::modal_tab(
        view.window(),
        view.window().window(),
        || view.window().get_focus_id().to_string(),
        settle,
    );
    assert_eq!(to, "discard-confirm", "Tab");
    key(&view, slint::platform::Key::Tab);
    settle();
    assert_eq!(view.window().get_focus_id(), "discard-keep", "Tab again");
    key(&view, slint::platform::Key::Backtab);
    settle();
    assert_eq!(view.window().get_focus_id(), "discard-confirm", "Shift+Tab");
    key(&view, slint::platform::Key::Escape);
    settle();
    kept(&view, "Escape");

    ask(&mut view, &mut model);
    tap_at(&view, (4.0, 4.0));
    kept(&view, "the scrim");

    ask(&mut view, &mut model);
    press(&view, text(UiText::KeepEditing));
    kept(&view, "Continue editing");
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "keeping raises nothing"
    );
}

/// A photo removed or picked is a change from the moment it is queued,
/// before the model takes it: Back in between asks rather than closing
/// and dropping it. A picker cancelled is no change. Mutation: the
/// queued mark never set.
#[test]
fn back_after_a_queued_photo_change_asks() {
    let ready = || interweave_human_ui_model::OwnKey::Ready {
        fingerprint: "0123456789abcdef".to_owned(),
    };
    let (view, _model) = own_editor(ada(true, ready()));
    press(&view, text(UiText::RemovePhoto));
    // Not taken: no turn has run since the press.
    assert!(view.window().invoke_handle_back());
    assert!(view.window().get_own_discard_open(), "a queued removal");
}

/// The mark outlives the take: a turn renders FIRST and takes after, and
/// nothing renders again until the facade answers, so a Back after the
/// take is judged against a drawing that predates the change. Only a
/// render with the change gone from the queue -- the model holding it --
/// clears it. Mutations: the mark cleared at the take; cleared at any
/// render.
#[test]
fn back_after_a_photo_change_taken_and_not_yet_drawn_asks() {
    let (mut view, mut model) = own_editor(ada(
        true,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    let asks = |view: &View, when: &str| {
        assert!(view.window().invoke_handle_back(), "{when}");
        assert!(view.window().get_own_discard_open(), "asks {when}");
        // Back on the dialog is Continue editing.
        assert!(view.window().invoke_handle_back());
        assert!(!view.window().get_own_discard_open());
    };
    press(&view, text(UiText::RemovePhoto));
    // A turn's opening render, the removal still queued.
    view.render(&model);
    asks(&view, "after a render with the removal queued");
    // Taken, and not drawn: as a turn leaves it until the facade answers.
    let taken = view.take_events(&model);
    assert!(!taken.is_empty(), "the removal was taken");
    asks(&view, "after the take, before a render");
    // The model holds it and a render shows it: asked for by the model.
    for event in taken {
        if let interweave_human_ui_slint::ViewEvent::Intent(Intent::RemoveOwnPhoto) = event {
            model.own_photo_removed();
        }
    }
    view.render(&model);
    asks(&view, "once drawn");
    let _ = intents(&mut view, &mut model);
}

/// A pick the model has applied and drawn is no longer pending, even when
/// what it drew equals what was drawn before: a second unusable image
/// over an unchanged card leaves the editor unchanged, and Back closes it
/// at once. Mutation: the mark cleared only when the drawn photo step
/// changes.
#[test]
fn back_after_a_second_unusable_pick_closes_at_once() {
    let (mut view, mut model) = own_editor(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    // As a root runs it: a render opens each turn, the take follows, the
    // model applies what was taken, and the facade's answer renders.
    let unusable_pick = |view: &mut View, model: &mut UiModel| {
        pick(view, model, Some(vec![1, 2, 3]));
        view.render(model);
        for event in view.take_events(model) {
            if let interweave_human_ui_slint::ViewEvent::Intent(Intent::ChooseOwnPhoto(_)) = event {
                let seq = model.own_photo_chosen();
                model.own_photo_prepared(seq, None);
            }
        }
        view.render(model);
        settle();
    };
    unusable_pick(&mut view, &mut model);
    unusable_pick(&mut view, &mut model);
    assert!(view.window().invoke_handle_back());
    assert!(!view.window().get_own_discard_open(), "nothing changed");
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::None,
        "closed at once"
    );
}

/// A Remove photo the full queue refused never arrives, so it is no
/// change: Back on the otherwise unchanged editor does not ask. Mutation:
/// the mark set before the queue's answer.
#[test]
fn a_refused_photo_change_is_no_change() {
    let (view, _model) = own_editor(ada(
        true,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    for _ in 0..interweave_human_ui_slint::INPUT_CAP {
        view.select(direct(P));
    }
    press(&view, text(UiText::RemovePhoto));
    assert_eq!(view.refused_inputs(), 1, "control: refused");
    assert!(view.window().invoke_handle_back());
    assert!(
        !view.window().get_own_discard_open(),
        "nothing to ask about"
    );
}

/// The same for a photo picked and not yet taken; a picker cancelled is
/// no change.
#[test]
fn back_after_a_queued_pick_asks_and_after_a_cancel_does_not() {
    let (mut view, mut model) = own_editor(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    pick(&mut view, &mut model, None);
    assert!(view.window().invoke_handle_back());
    assert!(
        !view.window().get_own_discard_open(),
        "a cancel is no change"
    );
    let _ = intents(&mut view, &mut model);
    settle();

    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    settle();
    pick(&mut view, &mut model, Some(vec![1, 2, 3]));
    assert!(view.window().invoke_handle_back());
    assert!(view.window().get_own_discard_open(), "a queued photo");
}

/// j68 P3-2: the picker opened twice, the first read slow. Each opening
/// carries its own request, and only the answer to the latest is taken,
/// whichever order they arrive in: the earlier one's late answer replaces
/// nothing, and is no change Back asks about. Mutation: the answer taken
/// without its request compared.
#[test]
fn a_late_answer_to_an_earlier_pick_changes_nothing() {
    let (mut view, mut model) = own_editor(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    view.window().invoke_own_card_choose_photo();
    let _ = intents(&mut view, &mut model);
    let first = last_request();
    view.window().invoke_own_card_choose_photo();
    let _ = intents(&mut view, &mut model);
    let second = last_request();
    assert_ne!(first, second, "a request of its own each time");
    assert_eq!(
        picks(),
        vec![PhotoPick::Open(first), PhotoPick::Open(second)],
        "the second opening tells the platform the first is not wanted"
    );

    // The first read finishes after the second, and before it.
    view.photo_picked(second, Some(vec![2]));
    view.photo_picked(first, Some(vec![1]));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ChooseOwnPhoto(vec![2])],
        "the latest pick, and only it"
    );
    view.photo_picked(first, Some(vec![1]));
    assert!(
        view.window().invoke_handle_back(),
        "control: Back is the editor's"
    );
    let raised = intents(&mut view, &mut model);
    assert!(
        !raised.contains(&Intent::ChooseOwnPhoto(vec![1])),
        "the earlier pick never replaces the later: {raised:?}"
    );
}

/// j68 P3-2: an answer that comes after the editor that asked closed is
/// not the reopened editor's: the close tells the platform the read is no
/// longer wanted, the answer changes nothing, and a new pick in the new
/// editor is taken. Mutation: the request kept across the close.
#[test]
fn an_answer_after_the_editor_closed_and_reopened_changes_nothing() {
    let (mut view, mut model) = own_editor(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    view.window().invoke_own_card_choose_photo();
    let _ = intents(&mut view, &mut model);
    let asked = last_request();
    assert!(view.window().invoke_handle_back());
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::None,
        "control: the editor closed"
    );
    assert_eq!(picks().last(), Some(&PhotoPick::Abandon));

    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    settle();
    view.photo_picked(asked, Some(vec![1]));
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "the closed editor's pick reaches nothing"
    );
    assert!(view.window().invoke_handle_back());
    assert!(
        !view.window().get_own_discard_open(),
        "and is no change to ask about"
    );
    let _ = intents(&mut view, &mut model);
    settle();

    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut model);
    pick(&mut view, &mut model, Some(vec![2]));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ChooseOwnPhoto(vec![2])],
        "a pick of the open editor's own is taken"
    );
}

/// #483 F3: the editor closed because another page took the pane -- here
/// a conversation picked -- tells the platform its pick's read is no
/// longer wanted, as Back does. Mutation: the abandon only on Back and on
/// another card page.
#[test]
fn an_editor_another_page_replaced_abandons_its_pick() {
    let (mut view, mut model) = own_editor(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    view.window().invoke_own_card_choose_photo();
    let _ = intents(&mut view, &mut model);
    let asked = last_request();
    view.select(direct(Q));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::None,
        "control: the editor gave the pane up"
    );
    assert_eq!(picks().last(), Some(&PhotoPick::Abandon));
    view.photo_picked(asked, Some(vec![1]));
    assert!(intents(&mut view, &mut model).is_empty());
}

/// #483, the judge's aside: requests are unique across views, so a read an
/// old window's picker started cannot answer a new window's request.
/// Mutation: a counter of each view's own.
#[test]
fn a_new_views_request_is_never_an_old_views() {
    let (mut old, mut old_model) = own_editor(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    old.window().invoke_own_card_choose_photo();
    let _ = intents(&mut old, &mut old_model);
    let old_request = last_request();
    // The new window on a thread of its own, as a platform of its own.
    let (new_request, raised) = std::thread::spawn(move || {
        let (mut new, mut new_model) = own_editor(ada(
            false,
            interweave_human_ui_model::OwnKey::Ready {
                fingerprint: "0123456789abcdef".to_owned(),
            },
        ));
        new.window().invoke_own_card_choose_photo();
        let _ = intents(&mut new, &mut new_model);
        let request = last_request();
        new.photo_picked(old_request, Some(vec![1]));
        (request, intents(&mut new, &mut new_model))
    })
    .join()
    .expect("the new window");
    assert_ne!(new_request, old_request);
    assert!(
        raised.is_empty(),
        "the old window's read answers nothing here: {raised:?}"
    );
}

/// Contact-cards design 5.2 and item 11: Back on the own card's editor
/// with unsaved changes opens `CardDiscardChanges`, focus on Continue
/// editing; Back or Continue editing returns to the field that had focus;
/// Discard leaves without saving. With no change -- a trailing space
/// alone, or nothing -- Back leaves at once. Remove photo is a change on a
/// card with a photo. Mutations: the dialog never asked; a trailing space
/// counted as a change.
#[test]
fn back_with_unsaved_changes_asks_before_the_editor_closes() {
    use interweave_human_ui_slint::CardsPage;
    let mut view = view();
    record_picks(&mut view);
    let mut model = UiModel::new();
    model.identity_shown(IdentityView {
        endpoint: human(),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: true,
        photo: Some(photo()),
        key: interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        peer: Some(peer(Q)),
        person_saved: true,
    });
    view.render(&model);
    let open = |view: &mut View, model: &mut UiModel| {
        press(view, text(UiText::AppOptions));
        press(view, text(UiText::OwnCardTitle));
        let _ = intents(view, model);
        settle();
        assert_eq!(view.window().get_cards_page(), CardsPage::OwnCard);
    };
    let back = |view: &mut View, model: &mut UiModel| {
        assert!(view.window().invoke_handle_back());
        let _ = intents(view, model);
        settle();
    };

    // No change, a trailing space alone: Back leaves at once.
    open(&mut view, &mut model);
    view.window().set_own_given("Ada ".into());
    back(&mut view, &mut model);
    assert!(!view.window().get_own_discard_open());
    assert_eq!(view.window().get_cards_page(), CardsPage::None);

    // A new name: Back asks, focus on Continue editing.
    open(&mut view, &mut model);
    let window = view.window();
    window.set_focus_target("own-given".into());
    window.set_focus_seq(window.get_focus_seq() + 1);
    settle();
    view.window().set_own_given("Augusta".into());
    back(&mut view, &mut model);
    assert!(view.window().get_own_discard_open(), "asked");
    assert!(shows(&view, text(UiText::CardDiscardChanges)));
    assert_eq!(view.window().get_focus_id(), "discard-keep");
    assert_eq!(
        view.window().get_cards_page(),
        CardsPage::OwnCard,
        "still open"
    );
    // Back on the dialog is Continue editing: focus where it was.
    back(&mut view, &mut model);
    assert!(!view.window().get_own_discard_open());
    assert_eq!(view.window().get_own_given(), "Augusta", "nothing lost");
    assert_eq!(view.window().get_focus_id(), "own-given");

    // Discard: the editor closes, nothing saved.
    back(&mut view, &mut model);
    press(&view, text(UiText::DiscardChanges));
    let raised = intents(&mut view, &mut model);
    settle();
    assert_eq!(view.window().get_cards_page(), CardsPage::None);
    assert!(
        !raised
            .iter()
            .any(|i| matches!(i, Intent::SetOwnCard { .. })),
        "nothing saved: {raised:?}"
    );

    // Item 11: Remove photo, then Back asks; Discard keeps the saved photo.
    open(&mut view, &mut model);
    press(&view, text(UiText::RemovePhoto));
    let _ = intents(&mut view, &mut model);
    model.own_photo_removed();
    view.render(&model);
    back(&mut view, &mut model);
    assert!(
        view.window().get_own_discard_open(),
        "a removal is a change"
    );
    press(&view, text(UiText::DiscardChanges));
    let raised = intents(&mut view, &mut model);
    assert!(raised.contains(&Intent::ForgetOwnPhoto), "{raised:?}");
}

/// The window's reports applied by the model, as the root applies them.
fn window_events(view: &mut View, model: &mut UiModel) {
    for event in view.take_window_events() {
        model.window_event(event);
    }
    view.render(model);
    settle();
}

/// Start-window section 11 (U6): while the contacts are unread a proposal
/// says why it cannot be accepted, in place of its case line, and offers
/// Decline alone, in its own place -- never case S's Close -- with no
/// Accept in the row or its menu; a left swipe declines it. Mutations:
/// Accept still drawn; no left swipe.
#[test]
fn while_the_contacts_are_unread_a_proposal_offers_decline_alone() {
    let mut view = view();
    let mut model = UiModel::new();
    model.contacts_directory(Err(()));
    model.card_received(proposal(1, P, card("Ada", false), context()));
    let _ = shown(&mut view, &mut model, P);
    assert!(shows(&view, text(UiText::CardContactsUnread)));
    assert!(!shows(&view, text(UiText::CardWillCreate)), "no case line");
    assert!(shows(&view, text(UiText::CardDecline)));
    for accept in [UiText::CardAccept, UiText::AcceptAsNew, UiText::Close] {
        assert!(!shows(&view, text(accept)), "no {accept:?}");
    }
    let window = view.window();
    for i in 1..=8u8 {
        let dx = -300.0 * f32::from(i) / 8.0;
        window.invoke_swipe_moved("p:1".into(), 200.0, 300.0, 200.0 + dx, 300.0, 390.0, 390.0);
    }
    window.invoke_swipe_ended("p:1".into());
    slint::platform::update_timers_and_animations();
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::DeclineCard(row(1))],
        "a left swipe declines"
    );
}

/// Start-window section 11 and section 7's table: unread contacts show
/// the failure row alone, never `ContactsEmpty`; Try again reads them
/// once, its row going and focus put on the page, the progress row only
/// once the read has taken 250 ms; a second failure shows the row again,
/// focus on its Try again, announced once; a list opened already failed
/// says nothing. Mutations: `ContactsEmpty` shown; no read asked; the
/// progress row at once; the failure not announced; announced on opening.
#[test]
fn unread_contacts_show_their_failure_row_alone_and_try_again_reads_them() {
    let mut view = view();
    let at = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    let read = std::rc::Rc::clone(&at);
    view.set_monotonic(move || read.get());
    let mut model = UiModel::new();
    model.contacts_directory(Err(()));
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::ContactsTitle));
    let _ = intents(&mut view, &mut model);
    settle();
    let failed = text(UiText::ContactsLoadFailed);
    let announced = |view: &View| {
        [
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        ]
        .iter()
        .any(|a| a.contains(failed))
    };
    assert!(shows(&view, failed));
    assert!(!shows(&view, text(UiText::ContactsEmpty)), "no empty claim");
    assert!(!announced(&view), "opened already failed: nothing said");

    press(&view, text(UiText::TryAgain));
    let events = view.take_window_events();
    assert!(
        events.contains(&interweave_human_ui_model::WindowEvent::ContactsTryAgain),
        "{events:?}"
    );
    for event in events {
        model.window_event(event);
    }
    assert!(model.take_contacts_ask(), "one read asked");
    view.render(&model);
    settle();
    assert!(!shows(&view, failed), "the row goes at once");
    assert_eq!(
        view.window().get_focus_id(),
        "cards-title",
        "the page title"
    );
    let loading = text(UiText::ContactsLoading);
    assert!(!shows(&view, loading), "no progress row at once");
    at.set(at.get() + std::time::Duration::from_millis(250));
    view.render(&model);
    assert!(shows(&view, loading), "the progress row at 250 ms");

    model.contacts_directory(Err(()));
    view.render(&model);
    settle();
    assert!(shows(&view, failed));
    assert!(announced(&view), "a failed Try again is announced");
    assert_eq!(view.window().get_focus_id(), "contacts-try-again");

    press(&view, text(UiText::TryAgain));
    window_events(&mut view, &mut model);
    model.contacts_directory(Ok(Vec::new()));
    view.render(&model);
    settle();
    assert!(!shows(&view, failed));
    assert!(shows(&view, text(UiText::ContactsEmpty)), "read: none");
}

/// A windowed model whose contacts, read without their photos, are
/// `count` contacts named "Contact N", each with a photo not read yet.
fn windowed_contacts(count: usize) -> UiModel {
    let mut model = UiModel::new();
    model.started(Vec::new(), Vec::new(), None);
    model.contacts_directory(Ok((0..count)
        .map(|i| interweave_human_ui_model::DirectoryContact {
            view: ContactView {
                photo_at: Some(5),
                ..contact(&format!("c{i}"), &format!("Contact {i}"), P)
            },
            has_photo: true,
        })
        .collect()));
    model
}

fn open_contacts(view: &mut View, model: &mut UiModel) {
    view.render(model);
    press(view, text(UiText::AppOptions));
    // The menu's item: drawn after the Contacts page's own title of the
    // same words, which a press beneath the open menu no longer reaches
    // (tests/covered.rs).
    labelled(view, text(UiText::ContactsTitle))
        .last()
        .expect("the menu's Contacts")
        .invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    let _ = intents(view, model);
    settle();
    window_events(view, model);
}

fn photo_asks(view: &mut View) -> usize {
    view.take_window_events()
        .iter()
        .filter(|e| matches!(e, interweave_human_ui_model::WindowEvent::PhotoShown(_)))
        .count()
}

/// Start-window section 11: a Contacts row's photo is read as the row
/// shows, its initials standing at the photo's size until it arrives,
/// which replaces them in place: the row's name does not move. Mutation:
/// the arrived photo never drawn, the rows set only when the contacts
/// change.
#[test]
fn a_contact_rows_photo_replaces_its_initials_in_place_when_it_arrives() {
    let mut view = view();
    let mut model = windowed_contacts(1);
    open_contacts(&mut view, &mut model);
    let asks = model.take_photo_asks();
    assert_eq!(asks.len(), 1, "read as the row shows: {asks:?}");
    assert_eq!(images(&view), 0, "initials meanwhile");
    let name_at = labelled(&view, &isolated("Contact 0"))[0].absolute_position();
    model.photo_arrived("c0", Some(5), Some(photo()));
    view.render(&model);
    settle();
    assert_eq!(images(&view), 1, "the photo in place");
    assert_eq!(
        labelled(&view, &isolated("Contact 0"))[0].absolute_position(),
        name_at,
        "nothing else moves"
    );
}

/// Only the rows in view ask for their photos, so a long list never holds
/// more photos than its view shows. Mutation: every row said in view.
#[test]
fn only_the_contact_rows_in_view_read_their_photos() {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 800.0));
    common::phone_text(view.window().window());
    let mut model = windowed_contacts(200);
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::ContactsTitle));
    let _ = intents(&mut view, &mut model);
    settle();
    let asked = photo_asks(&mut view);
    assert!(asked > 0 && asked < 50, "{asked} of 200 asked");
}

/// A contact's page opens with its photo: choosing a contact whose photo
/// was not read waits for it, with no loading state, and opens on it; one
/// that cannot be read opens on the initials with Remove photo, the photo
/// still stored, and its press removes it. Mutations: the page opened at
/// once on the initials; Remove photo offered, or its press honoured, by
/// the photo's bytes.
#[test]
fn a_contact_page_waits_for_its_photo_and_an_unreadable_one_keeps_remove_photo() {
    let mut view = view();
    let mut model = windowed_contacts(2);
    open_contacts(&mut view, &mut model);
    let _ = model.take_photo_asks();
    press(&view, &isolated("Contact 0"));
    let _ = intents(&mut view, &mut model);
    window_events(&mut view, &mut model);
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contacts,
        "waits for the photo"
    );
    model.photo_arrived("c0", Some(5), Some(photo()));
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contact
    );
    assert!(
        view.window().get_contact_photo_shown(),
        "opens on its photo"
    );

    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    settle();
    if !shows(&view, &isolated("Contact 1")) {
        open_contacts(&mut view, &mut model);
    }
    press(&view, &isolated("Contact 1"));
    let _ = intents(&mut view, &mut model);
    window_events(&mut view, &mut model);
    model.photo_arrived("c1", Some(5), None);
    view.render(&model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contact
    );
    assert!(!view.window().get_contact_photo_shown(), "initials");
    assert!(shows(&view, text(UiText::RemovePhoto)), "still removable");
    press(&view, text(UiText::RemovePhoto));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::SetContactPhoto {
            contact_id: "c1".to_owned(),
            photo: PhotoEdit::Remove,
        }],
        "and removed by its press"
    );
}

fn avatar_reports(view: &mut View) -> (usize, usize) {
    let events = view.take_window_events();
    let count = |shown: bool| {
        events
            .iter()
            .filter(|e| {
                matches!(
                    (e, shown),
                    (interweave_human_ui_model::WindowEvent::PhotoShown(_), true)
                        | (
                            interweave_human_ui_model::WindowEvent::PhotoHidden(_),
                            false
                        )
                )
            })
            .count()
    };
    (count(true), count(false))
}

/// Leaving Contacts hides every avatar it showed, though its rows went
/// with no word of their own, so the photo cache can let them go; coming
/// back shows them again (#512 review F3: the cache's bound rests on what
/// is shown). Mutation: avatars reported only by the rows' own changes --
/// nothing hidden on leaving.
#[test]
fn leaving_contacts_hides_the_avatars_it_showed() {
    let mut view = view();
    let mut model = windowed_contacts(3);
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::ContactsTitle));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(avatar_reports(&mut view), (3, 0));
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    settle();
    assert_eq!(avatar_reports(&mut view), (0, 3), "all hidden on leaving");
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::ContactsTitle));
    let _ = intents(&mut view, &mut model);
    view.render(&model);
    settle();
    assert_eq!(avatar_reports(&mut view), (3, 0), "shown again");
}

/// Start-window section 11 (U6): while the contacts are unread, a
/// proposal's menu offers Decline and no Accept, as its row does.
/// Mutation: the menu's Accept offered whatever the row offers.
#[test]
fn while_the_contacts_are_unread_a_proposals_menu_offers_no_accept() {
    let mut view = view();
    let mut model = UiModel::new();
    model.contacts_directory(Err(()));
    model.card_received(proposal(1, P, card("Ada", false), context()));
    let _ = shown(&mut view, &mut model, P);
    let mut on_card = false;
    for _ in 0..200 {
        key(&view, slint::platform::Key::Tab);
        if view.window().get_focus_id().starts_with("proposal-") {
            on_card = true;
            break;
        }
    }
    assert!(on_card, "a proposal's control takes focus");
    key(&view, slint::platform::Key::Menu);
    settle();
    assert!(view.window().get_card_menu() >= 0, "the menu opened");
    assert!(
        labelled(&view, text(UiText::CardDecline)).len() >= 2,
        "Decline in the row and the menu"
    );
    for accept in [UiText::CardAccept, UiText::AcceptAsNew, UiText::Close] {
        assert!(!shows(&view, text(accept)), "no {accept:?}");
    }
}

/// ux-designer's check of the marks inside an Accept snackbar's span
/// (contact-cards 5.4.2 as the INFO of 2026-10-30 rules it): a gap's
/// failure row drawn after the confirmation row is in the span, so with
/// focus on its Try again for longer than the snackbar's time the
/// snackbar still waits, and its Undo is still reached. Mutation: a
/// window mark's place not read for the span.
#[test]
fn an_accept_snackbar_waits_on_a_gaps_try_again_after_its_row() {
    use interweave_human_ui_model::preview::cut;
    use interweave_human_ui_model::{
        Edge, ListedInbound, NewestRow, PageEnd, PageRows, READ_PROPOSAL_CAP, SESSION_ITEM_CAP,
        StoredSummary, Table, WindowInput,
    };
    let clock = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    let key = direct(P);
    let at = |n: i64| NOW - u64::try_from(20 - n).expect("small") * MINUTE;
    let listed = |n: i64| {
        let m = message(n, &format!("message {n}"), at(n));
        ListedInbound {
            row: m.row,
            origin: m.origin,
            envelope: m.envelope,
            received_at: m.received_at,
        }
    };
    let page = |model: &mut UiModel, rows: std::ops::RangeInclusive<i64>, proposals, end| {
        let mut asks = model.take_page_asks();
        assert_eq!(asks.len(), 1, "{asks:?}");
        model.page_arrived(PageRows {
            ask: asks.remove(0),
            unread: Vec::new(),
            kept: rows.map(listed).collect(),
            proposals,
            end,
        });
    };
    let mut model = UiModel::new();
    model.set_bounds_for_test(SESSION_ITEM_CAP, 12, READ_PROPOSAL_CAP);
    model.started(
        Vec::new(),
        vec![StoredSummary {
            kept: 0,
            conversation: key.clone(),
            unread: 0,
            newest: Some(NewestRow {
                table: Table::Kept,
                row: row(16),
                received_at: at(16),
                preview: cut("message 16"),
                card: false,
            }),
        }],
        Some(row(i64::MAX)),
    );
    model.contacts_directory(Ok(Vec::new()));
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(900.0, 2400.0));
    let c = std::rc::Rc::clone(&clock);
    view.set_monotonic(move || c.get());
    let _ = shown(&mut view, &mut model, P);
    for event in view.take_window_events() {
        model.window_event(event);
    }

    // The newest page, then the rest up to the start, the card among the
    // oldest rows; focus on the oldest; then an arrival past the ceiling
    // of 12 lets go of the rows farthest from focus, short of the newest:
    // a gap below the card.
    page(&mut model, 9..=16, Vec::new(), PageEnd::More);
    model.window_input(WindowInput::Reached {
        conversation: key.clone(),
        edge: Edge::Top,
    });
    let card_row = row(1_000);
    page(
        &mut model,
        1..=8,
        vec![Proposal {
            received_at: at(3) + MINUTE / 2,
            ..proposal(1_000, P, card("Ada", false), context())
        }],
        PageEnd::Exhausted,
    );
    let oldest = model.messages(&key)[0].key;
    model.window_input(WindowInput::Place {
        conversation: key.clone(),
        focused: Some(oldest),
        in_view: Vec::new(),
    });
    model.received(message(17, "message 17", at(17)));
    let gap = model
        .window_edges(&key)
        .into_iter()
        .find_map(|(edge, _)| match edge {
            Edge::GapUpper(id) => Some(id),
            _ => None,
        })
        .expect("a gap");
    view.render(&model);
    settle();

    press(&view, text(UiText::CardAccept));
    let _ = intents(&mut view, &mut model);
    model.card_resolved(
        card_row,
        CardOutcome::Accepted {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
            created: true,
            photo_dropped: false,
            photo_removed: false,
        },
    );
    model.contacts_listed(vec![contact("c1", "Ada", P)]);
    view.render(&model);
    settle();
    assert!(model.snackbar().is_some(), "the Accept's snackbar");

    model.window_input(WindowInput::Reached {
        conversation: key.clone(),
        edge: Edge::GapUpper(gap),
    });
    let mut asks = model.take_page_asks();
    assert_eq!(asks.len(), 1, "the gap's page: {asks:?}");
    model.page_failed(&asks.remove(0));
    view.render(&model);
    settle();
    assert!(
        shows(&view, text(UiText::EarlierLoadFailed)),
        "the failure row"
    );
    view.window()
        .set_focus_id(format!("mark-action:u{gap}").as_str().into());
    // Two ticks: the first starts the full time if focus is outside the
    // span, and the second, past it, would close the snackbar.
    step(&clock, std::time::Duration::from_millis(100));
    step(&clock, std::time::Duration::from_secs(10));
    let _ = intents(&mut view, &mut model);
    assert!(
        model.snackbar().is_some(),
        "waits while focus is on the gap's Try again"
    );
    view.render(&model);
    press(&view, text(UiText::Undo));
    assert_eq!(
        intents(&mut view, &mut model),
        [Intent::UndoCard(card_row)],
        "its Undo is reached"
    );
}

/// #517 review F1: Android makes a fresh model under a view that still
/// shows what the last one read. Once told so, the view reports the
/// conversation it shows as opened -- with nothing to close, since the
/// fresh model has no window -- and every avatar in view as shown, so the
/// fresh model pages the conversation and asks for the photos. Without
/// it the view reports nothing: it told the last model already. Mutation:
/// `forget_window_reports` forgetting nothing.
#[test]
fn a_fresh_model_is_told_the_open_conversation_and_avatars_again() {
    use interweave_human_ui_model::preview::cut;
    use interweave_human_ui_model::{NewestRow, StoredSummary, Table, WindowEvent, WindowInput};
    let started = || {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![StoredSummary {
                kept: 0,
                conversation: direct(P),
                unread: 1,
                newest: Some(NewestRow {
                    table: Table::Unread,
                    row: row(1),
                    received_at: NOW,
                    preview: cut("hello"),
                    card: false,
                }),
            }],
            Some(row(i64::MAX)),
        );
        model
    };
    let mut view = view();
    let mut model = started();
    let _ = shown(&mut view, &mut model, P);
    view.render(&model);
    settle();
    let opened = WindowEvent::Input(WindowInput::Opened(direct(P)));
    assert!(
        view.take_window_events().contains(&opened),
        "the first model"
    );

    let fresh = started();
    view.render(&fresh);
    settle();
    assert!(
        view.take_window_events().is_empty(),
        "control: nothing new to report without being told"
    );
    view.forget_window_reports();
    let again = view.take_window_events();
    assert_eq!(again.first(), Some(&opened), "told again: {again:?}");
    assert!(
        !again
            .iter()
            .any(|e| matches!(e, WindowEvent::Input(WindowInput::Closed(_)))),
        "the fresh model has nothing to close: {again:?}"
    );

    let mut model = windowed_contacts(3);
    open_contacts(&mut view, &mut model);
    let fresh = windowed_contacts(3);
    view.render(&fresh);
    settle();
    assert_eq!(avatar_reports(&mut view), (0, 0), "control");
    view.forget_window_reports();
    assert_eq!(avatar_reports(&mut view), (3, 0), "every avatar in view");
}

/// A render that changes nothing leaves every contact row equal to what
/// it was, with a photo or without: the list sets only a row that
/// differs, and a set row is laid out again (j77). Mutation: the empty
/// image `Image::default()` for a contact with no photo.
#[test]
fn a_render_that_changes_nothing_leaves_every_contact_row_equal() {
    let mut view = view();
    let mut model = UiModel::new();
    model.started(Vec::new(), Vec::new(), None);
    model.contacts_directory(Ok(vec![
        interweave_human_ui_model::DirectoryContact {
            view: ContactView {
                photo_at: Some(5),
                ..contact("c0", "Contact 0", P)
            },
            has_photo: true,
        },
        interweave_human_ui_model::DirectoryContact {
            view: contact("c1", "Contact 1", P),
            has_photo: false,
        },
    ]));
    open_contacts(&mut view, &mut model);
    model.photo_arrived("c0", Some(5), Some(photo()));
    view.render(&model);
    let before: Vec<_> = view.window().get_contact_rows().iter().collect();
    assert_eq!(
        before.iter().map(|r| r.has_photo).collect::<Vec<_>>(),
        [true, false],
        "control: one row with its photo, one without"
    );
    view.render(&model);
    let after: Vec<_> = view.window().get_contact_rows().iter().collect();
    for (index, (was, is)) in before.iter().zip(&after).enumerate() {
        assert!(was == is, "row {index} made again differs");
    }
}

/// The card page scrolls to its last line at a phone's sizes. On the
/// Galaxy A40 (about 411 x 891 logical pixels, either way up) a damaged
/// key's last control lay below the page's scroll extent and could not be
/// reached by touch or by Tab, and in landscape the fingerprint was cut in
/// half (j54's device run, 2026-11-03): the page took its height from its
/// column's measured height, and a wrapped Text under a conditional layout
/// is measured a line short. The other tests here open the page in a window
/// tall enough for all of it, which is why none saw it. Both cases check
/// the page's last line, the `PeerId`, and the damaged case also its
/// block's last line, since it offers nothing to press. Mutation: the
/// height taken off a wrapped Text these two states draw (the key-problem
/// block, the `PeerId`).
#[test]
fn the_card_page_scrolls_to_its_last_line_at_a_phones_sizes() {
    use interweave_human_ui_model::{KeyProblem, OwnKey};
    let ready = || OwnKey::Ready {
        fingerprint: "0123456789abcdef".to_owned(),
    };
    // One view, as the platform is set up once per test.
    let (mut view, mut model) = own_editor(keyless(KeyProblem::Damaged));
    // The phone's fonts measure taller than these: the phone's default
    // size (14 px at 100 %, `common::PHONE_DEFAULT_FONT_PX`; Slint's own
    // 12 px before j385), then large text, so the line is not met by a
    // few pixels' luck.
    for font in [Some(common::PHONE_DEFAULT_FONT_PX), Some(28.0)] {
        i_slint_core::window::WindowInner::from_pub(view.window().window())
            .context()
            .set_platform_default_font_size(font.map(i_slint_core::lengths::LogicalLength::new));
        for (width, height) in [(411.0, 891.0), (891.0, 411.0), (320.0, 568.0)] {
            for (case, identity, lasts) in [
                (
                    "damaged",
                    keyless(KeyProblem::Damaged),
                    vec![text(UiText::KeyNoNewKey), Q],
                ),
                ("ready", ada(true, ready()), vec![Q]),
            ] {
                model.identity_shown(identity);
                view.window()
                    .window()
                    .set_size(slint::LogicalSize::new(width, height));
                view.render(&model);
                settle();
                view.window().window().dispatch_event(
                    slint::platform::WindowEvent::PointerScrolled {
                        position: slint::LogicalPosition::new(width / 2.0, height / 2.0),
                        delta_x: 0.0,
                        delta_y: -100_000.0,
                    },
                );
                settle();
                for last in &lasts {
                    let (_, top, _, bottom) = bounds(&view, last);
                    assert!(
                        top >= 0.0 && bottom <= height,
                        "{case} at {width}x{height}, font {font:?}: {last:?} spans \
                     {top}..{bottom}, the window ends at {height}"
                    );
                }
            }
        }
    }
}

/// Tab `stops` times; at each stop that draws a focus ring, it covers
/// no neighbour (`common::ring_overdraws`). Returns the stops checked so,
/// which a test asserts holds the stops it is about: a stop reached
/// before keyboard mode draws no ring and checks nothing.
fn tab_each_ring_covers_nothing(view: &View, stops: usize) -> std::collections::BTreeSet<String> {
    let mut checked = std::collections::BTreeSet::new();
    for _ in 0..stops {
        key(view, slint::platform::Key::Tab);
        slint::platform::update_timers_and_animations();
        let on = view.window().get_focus_id().to_string();
        if let Some(over) = common::ring_overdraws(view.window()) {
            assert!(over.is_empty(), "the ring at {on:?} covers {over:#?}");
            let cut = common::ring_cut(view.window()).expect("the ring above");
            assert!(cut.is_empty(), "at {on:?}: {cut:#?}");
            checked.insert(on);
        }
    }
    checked
}

/// The own card page, opened from the app's options.
fn own_card(view: &mut View, model: &mut UiModel) {
    view.render(model);
    press(view, text(UiText::AppOptions));
    press(view, text(UiText::OwnCardTitle));
    let _ = intents(view, model);
    // The page's showing, which the render tells the identities' model
    // (`IdentityIntent::OwnCard`), applied as a root applies it.
    for intent in view.take_identity_intents() {
        model.identities_mut().act(intent, false);
    }
    settle();
}

/// Try again's failure line is made by the window when it next lays out,
/// after the render that asks its focus: with the focus timers run first,
/// as the desktop's event loop can run them, focus still reaches it once
/// drawn ([`the_line_above_save_takes_focus_when_drawn_after_the_request`]
/// for the class). Mutation (as run): `focus_key_after_draw` in place of
/// `focus_new_control`, and focus stays on the page's title.
#[test]
fn the_key_failure_line_takes_focus_when_drawn_after_the_request() {
    use interweave_human_ui_model::KeyProblem;
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::PhysicalSize::new(900, 1400));
    let mut model = UiModel::new();
    model.identity_shown(keyless(KeyProblem::NotNow));
    own_card(&mut view, &mut model);
    model.key_retried(keyless(KeyProblem::NotNow));
    view.render(&model);
    for _ in 0..4 {
        slint::platform::update_timers_and_animations();
    }
    assert_ne!(
        focus(&view),
        "own-key-failure",
        "the premise: not drawn yet"
    );
    assert!(shows(&view, text(UiText::KeyNotNowAgain)));
    for _ in 0..4 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(30));
        slint::platform::update_timers_and_animations();
    }
    assert_eq!(focus(&view), "own-key-failure");
}

/// A focus ring draws over no neighbour on the own card page, in each
/// state of its key -- the fingerprint under its label, the key folder's
/// path under its label, Try again's failure line -- and the name fields
/// under their labels (A40 2026-11-03: the ring over the fingerprint's label).
/// Mutations: the fingerprint's 2 px spacing back; the name field's 4 px.
#[test]
fn no_focus_ring_on_the_own_card_page_covers_a_neighbour() {
    use interweave_human_ui_model::{KeyProblem, OwnKey};
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::PhysicalSize::new(900, 1400));
    let mut model = UiModel::new();
    model.identity_shown(IdentityView {
        key: OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        ..keyless(KeyProblem::Damaged)
    });
    own_card(&mut view, &mut model);
    let ready = tab_each_ring_covers_nothing(&view, 20);
    for stop in ["own-key-fingerprint", "own-given", "own-surname"] {
        assert!(ready.contains(stop), "{stop}: {ready:?}");
    }

    model.identity_shown(keyless(KeyProblem::NotNow));
    model.key_retried(keyless(KeyProblem::NotNow));
    view.render(&model);
    settle();
    let failed = tab_each_ring_covers_nothing(&view, 20);
    assert!(failed.contains("own-key-failure"), "{failed:?}");

    model.key_step_closed();
    model.identity_shown(keyless(KeyProblem::DirUnsafe {
        folder: "/home/ada/.local/state/interweave/default/identity-keys".to_owned(),
    }));
    view.render(&model);
    settle();
    let folder = tab_each_ring_covers_nothing(&view, 20);
    assert!(folder.contains("own-key-path"), "{folder:?}");
}

/// `FocusMode.ring-reach`, the tests' `common::REACH` and where a ring is
/// drawn are one distance: the ring on the fingerprint's line stands that
/// far outside the line on every side. Mutation: a `FocusLine`'s ring
/// placed at 4 px.
#[test]
fn ring_reach_is_where_the_ring_is_drawn() {
    use interweave_human_ui_model::{KeyProblem, OwnKey};
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::PhysicalSize::new(900, 1400));
    let mut model = UiModel::new();
    model.identity_shown(IdentityView {
        key: OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        ..keyless(KeyProblem::Damaged)
    });
    own_card(&mut view, &mut model);
    let mut on = String::new();
    for _ in 0..20 {
        key(&view, slint::platform::Key::Tab);
        slint::platform::update_timers_and_animations();
        on = view.window().get_focus_id().to_string();
        if on == "own-key-fingerprint" {
            break;
        }
    }
    assert_eq!(on, "own-key-fingerprint", "Tab reaches the fingerprint");
    let reach = view
        .window()
        .global::<interweave_human_ui_slint::FocusMode<'_>>()
        .get_ring_reach();
    assert!((reach - common::REACH).abs() < 0.01, "{reach}");
    let ring = common::Edges::of(&common::shown_ring(view.window()).expect("a ring"));
    let line = common::Edges::of(
        &ElementHandle::find_by_element_type_name(view.window(), "FocusLine")
            .find(|e| e.accessible_label().as_deref() == Some("0123456789abcdef"))
            .expect("the fingerprint's line"),
    );
    for (side, by) in [
        ("left", line.left - ring.left),
        ("top", line.top - ring.top),
        ("right", ring.right - line.right),
        ("bottom", ring.bottom - line.bottom),
    ] {
        assert!((by - reach).abs() < 0.01, "{side}: {by} against {reach}");
    }
}

/// A focus ring draws over no neighbour on a proposal: Copy `PeerId`
/// under the `PeerId`, and a same-name note's link to its contact under
/// the note. Mutations: the `PeerId`'s 2 px spacing back; the note's 4 px.
#[test]
fn no_focus_ring_on_a_proposal_covers_a_neighbour() {
    let mut model = UiModel::new();
    model.contacts_listed(vec![contact("c1", "Ada", Q)]);
    let same_name = ProposalContext {
        same_name: vec![interweave_human_ui_model::ContactRef {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
        }],
        ..context()
    };
    model.card_received(proposal(1, P, card("Ada", false), same_name));
    let view = conversation(&mut model);
    let checked = tab_each_ring_covers_nothing(&view, 20);
    for stop in ["proposal-copy:", "proposal-contact:"] {
        assert!(
            checked.iter().any(|on| on.starts_with(stop)),
            "{stop}: {checked:?}"
        );
    }
}

/// A focus ring draws over no neighbour on an answered card: its line,
/// a `FocusLine` like the own card's.
#[test]
fn no_focus_ring_on_an_answered_card_covers_a_neighbour() {
    let mut model = UiModel::new();
    model.card_received(proposal(1, P, card("Ada", false), context()));
    let mut view = conversation(&mut model);
    press(&view, text(UiText::CardAccept));
    let _ = intents(&mut view, &mut model);
    model.card_resolved(
        row(1),
        CardOutcome::Accepted {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
            created: true,
            photo_dropped: false,
            photo_removed: false,
        },
    );
    model.contacts_listed(vec![contact("c1", "Ada", P)]);
    view.render(&model);
    settle();
    let answered = tab_each_ring_covers_nothing(&view, 20);
    assert!(
        answered.iter().any(|on| on.starts_with("answer:")),
        "{answered:?}"
    );
}

/// A focus ring draws over no neighbour on the Contacts list: each row
/// against the next. Mutation: the list's 4 px spacing back.
#[test]
fn no_focus_ring_on_the_contacts_list_covers_a_neighbour() {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::PhysicalSize::new(900, 1400));
    let mut model = UiModel::new();
    model.contacts_listed(vec![
        contact("c1", "Ada", P),
        contact("c2", "Bob", Q),
        contact("c3", "Cy", R),
    ]);
    open_contacts(&mut view, &mut model);
    let checked = tab_each_ring_covers_nothing(&view, 20);
    assert!(
        checked
            .iter()
            .filter(|on| on.starts_with("contact:"))
            .count()
            == 3,
        "{checked:?}"
    );
}

/// Every control of a proposal taller than the list's window is a TAB
/// stop: Copy `PeerId`, the same-name note's link, Decline and Update
/// contact, in that order. Slint's TAB skips a control hidden by a
/// clipping ancestor other than a `Flickable`, and the row clipped
/// always, for its swipe, so with the card's end below the window
/// Decline and Update contact were never reached (the Samsung A40,
/// 2026-11-13, `tests/android-e2e/runs/2026-11-13-samsung-a40-cluster-bound.md`,
/// Not counted). Mutation: the row's `clip: true` back.
#[test]
fn every_control_of_a_proposal_taller_than_the_window_is_a_tab_stop() {
    use slint::platform::Key;
    let mut view = view();
    // Phone-wide, short and at Android's 200 % text (28 px): the card is
    // taller than the window, so some of it is always out of the list's.
    i_slint_core::window::WindowInner::from_pub(view.window().window())
        .context()
        .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(28.0)));
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(390.0, 640.0));
    let mut model = UiModel::new();
    model.contacts_listed(vec![contact("c1", "Ada", P), contact("c2", "Ada", Q)]);
    model.card_received(proposal(
        1,
        P,
        card("Ada King", true),
        ProposalContext {
            updates: Some(ContactRef {
                contact_id: "c1".to_owned(),
                name: "Ada".to_owned(),
            }),
            same_name: vec![ContactRef {
                contact_id: "c2".to_owned(),
                name: "Ada".to_owned(),
            }],
            key: KeyView::Same,
            values: interweave_human_ui_model::ValueChanges {
                new_name: Some("Ada King".to_owned()),
                photo: interweave_human_ui_model::PhotoChange::New,
                ..interweave_human_ui_model::ValueChanges::default()
            },
            ..context()
        },
    ));
    let _ = shown(&mut view, &mut model, P);
    // The case this is about: the card is taller than the window, so
    // wherever the list stands part of it is out of view.
    let cards: Vec<ElementHandle> =
        ElementHandle::find_by_element_type_name(view.window(), "ProposalCard").collect();
    assert_eq!(cards.len(), 1, "one card");
    let tall = cards[0].size().height;
    assert!(
        tall > 640.0,
        "the card is {tall} px tall, inside the window"
    );
    // TAB from the window's start, as a person does: a stop is reached
    // or skipped by the walk, never by a focus request.
    let walk: Vec<String> = (0..12)
        .map(|_| {
            key(&view, Key::Tab);
            settle();
            view.window().get_focus_id().to_string()
        })
        .collect();
    let copy = walk
        .iter()
        .position(|k| k == "proposal-copy:0")
        .unwrap_or_else(|| panic!("Copy PeerId reached: {walk:?}"));
    assert_eq!(
        walk[copy + 1..copy + 4],
        [
            "proposal-contact:0:2",
            "proposal-decline:0",
            "proposal-accept:0"
        ],
        "Copy PeerId, the link, Decline, Update contact: {walk:?}"
    );
}

// The add form (identities §6.2, plan §30 PR 3 commit 12). A test root
// carries the form's acts as app-core's model side does
// (`ModelSide::take_add_acts`): the form held here, told to the model.

/// The form as the root holds it, and whether a seed was answered.
struct FormRoot {
    form: Option<interweave_human_ui_model::AddForm>,
    seeded: bool,
}

thread_local! {
    /// The testing platform is set on this thread.
    static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A window as [`view`] makes one, the testing platform set once per
/// thread, as a test that makes two windows needs.
fn second_view() -> View {
    if !PLATFORM.replace(true) {
        return view();
    }
    let mut view = View::new(RuntimeHost::Daemon).expect("a window");
    view.set_clock(|| NOW, |_| 0);
    view.window().show().expect("shown");
    view
}

/// One held identity in front, or `n` held, on a root that can add.
fn held_model(n: usize) -> UiModel {
    use interweave_human_ui_model::{HeldIdentity, IdentityKey, IdentityState};
    let mut model = UiModel::new();
    let held = (0..n)
        .map(|i| HeldIdentity {
            key: IdentityKey::new(endpoint_id(&format!("id{i}")).as_str()),
            card_name: Some(format!("Name {i}")),
            card_saved: true,
            alias: format!("alias-{i}"),
            state: IdentityState::Ready,
            is_first: i == 0,
            is_default: i == 0,
            unread: 0,
            not_sent: false,
            key_problem: None,
        })
        .collect();
    model
        .identities_mut()
        .held_changed(held)
        .expect("a held list");
    model.identities_mut().start(None);
    model.identities_mut().set_adds(true);
    model
}

/// Every act since the last turn carried out as a root would, then a
/// render and the timers a focus request waits on. Returns the add acts
/// taken.
fn form_turn(
    view: &mut View,
    model: &mut UiModel,
    root: &mut FormRoot,
) -> Vec<interweave_human_ui_model::AddIntent> {
    use interweave_human_ui_model::{AddForm, AddIntent, AddValues, FrontOutcome, Leave};
    let mut taken = Vec::new();
    for _ in 0..8 {
        let events = view.take_events(model);
        let identity = view.take_identity_intents();
        let acts = view.take_add_intents();
        if events.is_empty() && identity.is_empty() && acts.is_empty() {
            break;
        }
        for intent in identity {
            if let FrontOutcome::OpenAdd(from) = model.identities_mut().act(intent, false)
                && root.form.is_none()
            {
                root.form = Some(AddForm::open(from, root.seeded, 0));
            }
        }
        for act in acts {
            taken.push(act.clone());
            let Some(form) = root.form.as_mut() else {
                continue;
            };
            let left = match act {
                AddIntent::Edited { name, surname } => {
                    let photo = form.values().photo;
                    form.edit(AddValues {
                        name,
                        surname,
                        photo,
                    });
                    false
                }
                AddIntent::Focused(at) => {
                    form.focused(at);
                    false
                }
                AddIntent::ChoosePhoto(_) => {
                    form.photo_chosen();
                    false
                }
                AddIntent::RemovePhoto => {
                    form.photo_removed();
                    false
                }
                AddIntent::Create => {
                    form.create_checked();
                    false
                }
                AddIntent::TryAgain => {
                    form.try_again();
                    false
                }
                AddIntent::Leave => form.ask_leave() == Leave::Go,
                AddIntent::Discard(close) => form.discard_answered(close),
            };
            if left {
                root.form = None;
            }
        }
        model.identities_mut().set_form(root.form.clone());
    }
    model.identities_mut().set_form(root.form.clone());
    view.render(model);
    settle();
    view.render(model);
    settle();
    taken
}

/// The form open from Your identities (two held) or from the card
/// editor (one held), its seed answered or not, in a window `width` wide.
fn add_form(
    from: interweave_human_ui_model::AddFrom,
    seeded: bool,
    width: f32,
) -> (View, UiModel, FormRoot) {
    use interweave_human_ui_model::{AddForm, AddFrom, IdentityIntent};
    let mut view = second_view();
    // A platform picker, so the photo's button is drawn.
    record_picks(&mut view);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(width, 1400.0));
    common::phone_or_desktop_text(view.window().window(), width < 600.0);
    let mut model = held_model(if from == AddFrom::Identities { 2 } else { 1 });
    if from == AddFrom::Identities {
        model
            .identities_mut()
            .act(IdentityIntent::OpenIdentities, false);
    }
    let mut root = FormRoot {
        form: Some(AddForm::open(from, seeded, 0)),
        seeded,
    };
    form_turn(&mut view, &mut model, &mut root);
    (view, model, root)
}

fn focus(view: &View) -> String {
    view.window().get_focus_id().to_string()
}

/// Type `typed` into the focused field, a key at a time.
fn type_text(view: &View, typed: &str) {
    for c in typed.chars() {
        let text: slint::SharedString = c.to_string().into();
        let window = view.window().window();
        window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    }
}

/// Tab `n` times from where focus is, each stop's ring whole inside its
/// scroll area (`common::ring_cut`); the stops passed.
fn tab_stops(view: &View, n: usize) -> Vec<String> {
    (0..n)
        .map(|_| {
            key(view, slint::platform::Key::Tab);
            settle();
            let on = focus(view);
            if let Some(cut) = common::ring_cut(view.window()) {
                assert!(cut.is_empty(), "at {on:?}: {cut:#?}");
            }
            on
        })
        .collect()
}

/// Identities §11's reading order of the add form: the back arrow, the
/// title, the photo's button, Name, Family name, `IdentityNewNote`, the
/// line above Create when one shows, then Create; with the seed not
/// answered, `IdentityAddWaitsSeed` and its Try again in Create's place.
/// The Name field has focus as the form opens (F5). Mutation: the note
/// drawn after Create.
#[test]
fn the_add_form_tab_order_is_the_designs() {
    use interweave_human_ui_model::{AddEnding, AddFrom};
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1000.0);
    assert_eq!(focus(&view), "add-name", "F5");
    key(&view, slint::platform::Key::Backtab);
    key(&view, slint::platform::Key::Backtab);
    key(&view, slint::platform::Key::Backtab);
    settle();
    assert_eq!(focus(&view), "close-cards");
    assert_eq!(
        tab_stops(&view, 6),
        [
            "cards-title",
            "add-choose-photo",
            "add-name",
            "add-surname",
            "add-note",
            "add-create",
        ]
    );
    // A line above Create is a stop between the note and Create.
    let form = root.form.as_mut().expect("open");
    form.edit(interweave_human_ui_model::AddValues {
        name: "Anna".to_owned(),
        surname: String::new(),
        photo: false,
    });
    assert!(form.create());
    form.ended(AddEnding::Failed);
    form_turn(&mut view, &mut model, &mut root);
    assert_eq!(focus(&view), "add-line-above", "F7");
    assert_eq!(tab_stops(&view, 1), ["add-create"]);

    // The seed not answered: the line and Try again in Create's place.
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, false, 1000.0);
    root.form.as_mut().expect("open").seed_told(false);
    form_turn(&mut view, &mut model, &mut root);
    assert_eq!(focus(&view), "add-name", "focus was not on Create");
    assert_eq!(
        tab_stops(&view, 4),
        ["add-surname", "add-note", "add-in-place", "add-try-again"]
    );
}

/// Identities §11: in a field Enter presses the form's primary, Create,
/// and Space types a space. Mutation: the field's `accepted` not wired
/// to Create.
#[test]
fn enter_in_a_field_presses_create_and_space_types_a_space() {
    use interweave_human_ui_model::{AddFrom, AddIntent};
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1000.0);
    assert_eq!(focus(&view), "add-name");
    type_text(&view, "Anna Rossi");
    let acts = form_turn(&mut view, &mut model, &mut root);
    assert!(acts.contains(&AddIntent::Edited {
        name: "Anna Rossi".to_owned(),
        surname: String::new()
    }));
    assert_eq!(view.window().get_add_name(), "Anna Rossi", "a space typed");
    key(&view, slint::platform::Key::Return);
    let acts = form_turn(&mut view, &mut model, &mut root);
    assert!(acts.contains(&AddIntent::Create), "{acts:?}");
    assert!(root.form.as_ref().expect("open").running());
}

/// j424 D6: a word still composing in the name field when Create is
/// pressed is in the name Create reads. The form learns its fields through
/// a `changed` handler, which the commit's key event runs before Create is
/// queued. Mutations: Create's press without `commit-composition`; the
/// commit made by the field's focus-out alone (which drops the word on the
/// desktop).
#[test]
fn create_reads_a_composition_its_press_committed() {
    use interweave_human_ui_model::{AddFrom, AddIntent};
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1000.0);
    assert_eq!(focus(&view), "add-name");
    type_text(&view, "Anna ");
    let _ = form_turn(&mut view, &mut model, &mut root);
    common::compose(view.window().window(), "Rossi");
    let create = view.window().get_add_form().create_label.to_string();
    press(&view, &create);
    let acts = view.take_add_intents();
    let edited = AddIntent::Edited {
        name: "Anna Rossi".to_owned(),
        surname: String::new(),
    };
    let at = |want: &AddIntent| acts.iter().position(|a| a == want);
    assert!(
        matches!((at(&edited), at(&AddIntent::Create)), (Some(e), Some(c)) if e < c),
        "the composed word reaches the form before Create: {acts:?}"
    );
}

/// Identities §6.2 step 1: while Create runs, the back arrow, Escape and
/// Back do nothing -- the form stays, no dialog opens -- and the fields
/// take no input. Mutation: the view closing the form's page itself.
#[test]
fn back_and_escape_are_inert_while_create_runs() {
    use interweave_human_ui_model::{AddFrom, AddIntent, AddValues};
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1000.0);
    let form = root.form.as_mut().expect("open");
    form.edit(AddValues {
        name: "Anna".to_owned(),
        surname: String::new(),
        photo: false,
    });
    assert!(form.create());
    form_turn(&mut view, &mut model, &mut root);
    assert!(view.window().get_add_form().inert);
    for way in ["arrow", "escape", "back"] {
        match way {
            "arrow" => press(&view, text(UiText::BackToIdentities)),
            "escape" => key(&view, slint::platform::Key::Escape),
            _ => assert!(view.window().invoke_handle_back()),
        }
        let acts = form_turn(&mut view, &mut model, &mut root);
        assert!(acts.contains(&AddIntent::Leave), "{way}: {acts:?}");
        assert!(root.form.is_some(), "{way}: the form stays");
        assert_eq!(
            view.window().get_cards_page(),
            interweave_human_ui_slint::CardsPage::AddIdentity,
            "{way}"
        );
        assert!(!view.window().get_own_discard_open(), "{way}: no dialog");
    }
}

/// Identities §6.2 and §12: Create is read as `IdentityAddChecking`
/// while the seed is asked, as Create once it is answered, and as
/// `IdentityCreating` with the name while it runs (its progress:
/// `create_shows_its_progress_after_the_threshold_of_the_seeds_ask`).
/// Mutation: Create's accessible name left as its label.
#[test]
fn create_is_read_as_checking_then_as_creating_by_name() {
    use interweave_human_ui_model::{AddFrom, AddValues};
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, false, 1000.0);
    assert!(shows(&view, text(UiText::IdentityAddChecking)));
    assert!(!shows(&view, text(UiText::CreateIdentity)));
    root.form.as_mut().expect("open").seed_told(true);
    form_turn(&mut view, &mut model, &mut root);
    assert!(shows(&view, text(UiText::CreateIdentity)));
    let form = root.form.as_mut().expect("open");
    form.edit(AddValues {
        name: "Anna".to_owned(),
        surname: "Rossi".to_owned(),
        photo: false,
    });
    assert!(form.create());
    form_turn(&mut view, &mut model, &mut root);
    let creating = fill(
        text(UiText::IdentityCreating),
        &[("name", &isolated("Anna Rossi"))],
    );
    assert!(shows(&view, &creating), "read as {creating:?}");
    assert!(view.window().get_add_form().create_running);
}

/// Cards §7.2's threshold, which the window times: Create read as
/// `IdentityAddChecking` while the seed is asked shows no progress at
/// once nor shortly before `PROGRESS_AFTER_MS`, and its progress at
/// it; while Create runs, at once. Mutations: the threshold given to
/// the window not ui-model's; the indicator at once; never.
#[test]
fn create_shows_its_progress_after_the_threshold_of_the_seeds_ask() {
    use interweave_human_ui_model::{AddFrom, AddValues, PROGRESS_AFTER_MS};
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, false, 1000.0);
    assert!(shows(&view, text(UiText::IdentityAddChecking)), "control");
    assert!(!create_progress(&view), "not at once");
    // The form's opening settled the window for at most 20 ms of mock
    // time since Create started waiting (`form_turn`).
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(
        PROGRESS_AFTER_MS - 25,
    ));
    slint::platform::update_timers_and_animations();
    assert!(!create_progress(&view), "not before the threshold");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(25));
    slint::platform::update_timers_and_animations();
    assert!(create_progress(&view), "at the threshold");

    let form = root.form.as_mut().expect("open");
    form.seed_told(true);
    form.edit(AddValues {
        name: "Anna".to_owned(),
        surname: String::new(),
        photo: false,
    });
    assert!(form.create());
    form_turn(&mut view, &mut model, &mut root);
    assert!(create_progress(&view), "at once while it runs");
}

/// Whether Create's progress indicator is drawn: a progress ring inside
/// the form's Create.
fn create_progress(view: &View) -> bool {
    let create: Vec<_> = ElementHandle::find_by_element_type_name(view.window(), "CreateButton")
        .map(|e| (e.absolute_position(), e.size()))
        .collect();
    assert_eq!(create.len(), 1, "one Create drawn");
    let (at, size) = create[0];
    ElementHandle::find_by_element_type_name(view.window(), "ProgressRing").any(|r| {
        let p = r.absolute_position();
        let s = r.size();
        s.width > 0.0
            && p.x >= at.x
            && p.y >= at.y
            && p.x + s.width <= at.x + size.width
            && p.y + s.height <= at.y + size.height
    })
}

/// Identities §6.2, "A photo still being prepared", and F32 (acceptance
/// 11e's view half): while the form's photo is prepared Create is drawn,
/// read as `IdentityAddPhotoPreparing`, with no progress at once and its
/// progress past 300 ms; Enter on it starts nothing and focus stays on
/// it; once the photo is prepared Create is read as Create again, its
/// progress gone, focus still on it. Mutations: the name not given while
/// preparing; the indicator at once; the indicator never; focus moved.
#[test]
fn create_waits_for_a_photo_being_prepared() {
    use interweave_human_ui_model::{AddFrom, AddIntent, AddValues};
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1000.0);
    let form = root.form.as_mut().expect("open");
    form.edit(AddValues {
        name: "Anna".to_owned(),
        surname: String::new(),
        photo: false,
    });
    form_turn(&mut view, &mut model, &mut root);
    for _ in 0..3 {
        key(&view, slint::platform::Key::Tab);
    }
    settle();
    assert_eq!(focus(&view), "add-create");
    assert!(!create_progress(&view), "Create takes input");

    let seq = root
        .form
        .as_mut()
        .expect("open")
        .photo_chosen()
        .expect("a choice");
    form_turn(&mut view, &mut model, &mut root);
    assert!(shows(&view, text(UiText::IdentityAddPhotoPreparing)));
    assert!(!shows(&view, text(UiText::CreateIdentity)));
    assert!(!create_progress(&view), "no progress at once");
    assert_eq!(focus(&view), "add-create", "F32");
    key(&view, slint::platform::Key::Return);
    let acts = form_turn(&mut view, &mut model, &mut root);
    assert!(acts.contains(&AddIntent::Create), "{acts:?}");
    assert!(!root.form.as_ref().expect("open").running(), "inert");
    assert_eq!(focus(&view), "add-create", "F32: stays");
    assert!(!create_progress(&view), "under 300 ms");
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(300));
    slint::platform::update_timers_and_animations();
    assert!(create_progress(&view), "past 300 ms");
    assert!(shows(&view, text(UiText::IdentityAddPhotoPreparing)));

    root.form
        .as_mut()
        .expect("open")
        .photo_prepared(seq, Some((vec![1], photo())));
    form_turn(&mut view, &mut model, &mut root);
    assert!(shows(&view, text(UiText::CreateIdentity)));
    assert!(!shows(&view, text(UiText::IdentityAddPhotoPreparing)));
    assert!(!create_progress(&view), "the wait ended");
    assert_eq!(focus(&view), "add-create", "F32: after");
}

/// Cards §5.2's photo step on the form, acceptance 11e's third run: a
/// second picture chosen over a prepared one keeps the buttons as they
/// were -- Change photo and Remove photo drawn while it is prepared, the
/// circle read `CardPhotoPreparing` -- and Remove photo ends the wait:
/// Create takes input, with no photo carried. Mutation: Remove photo
/// drawn only for a prepared photo.
#[test]
fn remove_photo_is_drawn_while_a_second_picture_is_prepared_and_ends_the_wait() {
    use interweave_human_ui_model::{AddFrom, AddIntent, AddValues};
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1000.0);
    let form = root.form.as_mut().expect("open");
    form.edit(AddValues {
        name: "Anna".to_owned(),
        surname: String::new(),
        photo: false,
    });
    let first = form.photo_chosen().expect("a first picture");
    form.photo_prepared(first, Some((vec![1], photo())));
    form_turn(&mut view, &mut model, &mut root);
    assert!(shows(&view, text(UiText::RemovePhoto)), "a photo shown");

    let _second = root
        .form
        .as_mut()
        .expect("open")
        .photo_chosen()
        .expect("a second picture");
    form_turn(&mut view, &mut model, &mut root);
    assert!(shows(&view, text(UiText::CardPhotoPreparing)));
    assert!(
        shows(&view, text(UiText::ChangePhoto)),
        "as before the choice"
    );
    assert!(
        shows(&view, text(UiText::RemovePhoto)),
        "as before the choice"
    );
    assert!(shows(&view, text(UiText::IdentityAddPhotoPreparing)));

    press(&view, text(UiText::RemovePhoto));
    let acts = form_turn(&mut view, &mut model, &mut root);
    assert!(acts.contains(&AddIntent::RemovePhoto), "{acts:?}");
    assert!(!shows(&view, text(UiText::IdentityAddPhotoPreparing)));
    assert!(shows(&view, text(UiText::CreateIdentity)), "the wait ended");
    assert!(!shows(&view, text(UiText::RemovePhoto)), "no photo now");
    assert_eq!(root.form.as_ref().expect("open").card().2, None);
}

/// The announcement slots as they stand.
fn slots(view: &View) -> (String, String) {
    let w = view.window();
    (
        w.get_announcement_a().to_string(),
        w.get_announcement_b().to_string(),
    )
}

/// Cards §5.2's photo step, which the form's is (ux-designer's ruling,
/// REPLY 01a22504): `PhotoAdded` is announced once when the form's photo
/// is prepared, `PhotoUnusable` once when the picture is found unusable,
/// and Remove photo cancelling a preparation announces nothing. Once:
/// further renders leave the slots as they were. Mutations: no
/// announcement returned; `PhotoUnusable` not announced; an
/// announcement on every render.
#[test]
fn the_add_forms_photo_step_announces_each_end_once() {
    use interweave_human_ui_model::AddFrom;
    type End = fn(&mut interweave_human_ui_model::AddForm, u64);
    let ends: [(&str, End, Option<UiText>); 3] = [
        (
            "prepared",
            |f, s| f.photo_prepared(s, Some((vec![1], photo()))),
            Some(UiText::PhotoAdded),
        ),
        (
            "unusable",
            |f, s| f.photo_prepared(s, None),
            Some(UiText::PhotoUnusable),
        ),
        (
            "removed",
            |f, _| {
                f.photo_removed();
            },
            None,
        ),
    ];
    for (end, finish, said) in ends {
        let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1000.0);
        let seq = root
            .form
            .as_mut()
            .expect("open")
            .photo_chosen()
            .expect("a choice");
        form_turn(&mut view, &mut model, &mut root);
        assert!(announced(&view).is_empty(), "{end}: the start is not");
        finish(root.form.as_mut().expect("open"), seq);
        form_turn(&mut view, &mut model, &mut root);
        let expected: Vec<String> = said.map(|t| text(t).to_owned()).into_iter().collect();
        assert_eq!(announced(&view), expected, "{end}");
        // One render alone: an announcement on it would move the text to
        // the other slot (two would move it back).
        let after = slots(&view);
        view.render(&model);
        settle();
        assert_eq!(slots(&view), after, "{end}: once");
        type_text(&view, "Anna");
        form_turn(&mut view, &mut model, &mut root);
        view.render(&model);
        settle();
        assert_eq!(slots(&view), after, "{end}: once, after a change");
    }
}

/// Identities §11 and §12: each line -- the line above Create, the line
/// in its place -- is a focus stop that takes focus when it shows (F7,
/// F8), is read by its text, and keeps its ring whole: the page's body
/// is padded by the ring's reach inside its scroll area. Mutation: the
/// line above not a focus stop.
#[test]
fn each_line_is_a_focus_stop_revealed_and_read() {
    use interweave_human_ui_model::{AddEnding, AddFrom, AddValues};
    for (ending, key_id) in [
        (AddEnding::Failed, "add-line-above"),
        (AddEnding::Unknown, "add-line-above"),
        (AddEnding::NotFinished, "add-line-above"),
        (AddEnding::Limit, "add-in-place"),
        (AddEnding::KeyGone, "add-in-place"),
    ] {
        let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1000.0);
        let form = root.form.as_mut().expect("open");
        form.edit(AddValues {
            name: "Anna".to_owned(),
            surname: String::new(),
            photo: false,
        });
        assert!(form.create());
        form.ended(ending.clone());
        let drawn = form.view();
        form_turn(&mut view, &mut model, &mut root);
        assert_eq!(focus(&view), key_id, "{ending:?}");
        let said = drawn
            .line_above
            .or(drawn.in_place.map(|p| p.said))
            .expect("a line")
            .english();
        assert!(shows(&view, &said), "{ending:?} read as {said:?}");
        // The ring at the line, by Tab back and forth.
        key(&view, slint::platform::Key::Backtab);
        key(&view, slint::platform::Key::Tab);
        settle();
        assert_eq!(focus(&view), key_id);
        let cut = common::ring_cut(view.window()).expect("a ring");
        assert!(cut.is_empty(), "{ending:?}: {cut:#?}");
    }
}

/// Identities §6.2, the seed not answered: `IdentityAddWaitsSeed` and Try
/// again stand in Create's place, Create not drawn; focus moves to the
/// line from the inert Create (F25); Try again is inert while it asks,
/// focus staying on it (F27); a seed answered brings Create back, focus
/// on it from the line or Try again. Mutation: the line drawn beside
/// Create.
#[test]
fn the_waits_line_and_try_again_take_creates_place() {
    use interweave_human_ui_model::{AddFrom, AddIntent};
    let (mut view, mut model, mut root) = add_form(AddFrom::Card, false, 1000.0);
    root.form
        .as_mut()
        .expect("open")
        .focused(interweave_human_ui_model::AddFocus::Create);
    root.form.as_mut().expect("open").seed_told(false);
    form_turn(&mut view, &mut model, &mut root);
    assert!(shows(&view, text(UiText::IdentityAddWaitsSeed)));
    assert!(!shows(&view, text(UiText::CreateIdentity)));
    assert!(!shows(&view, text(UiText::IdentityAddChecking)));
    assert_eq!(focus(&view), "add-in-place", "F25");
    key(&view, slint::platform::Key::Tab);
    settle();
    assert_eq!(focus(&view), "add-try-again");
    key(&view, slint::platform::Key::Return);
    let acts = form_turn(&mut view, &mut model, &mut root);
    assert!(acts.contains(&AddIntent::TryAgain));
    assert!(
        !view.window().get_add_form().try_enabled,
        "inert while asked"
    );
    assert!(view.window().get_add_form().try_progress);
    assert_eq!(focus(&view), "add-try-again", "F27");
    root.form.as_mut().expect("open").seed_told(true);
    form_turn(&mut view, &mut model, &mut root);
    assert!(shows(&view, text(UiText::CreateIdentity)));
    assert!(!shows(&view, text(UiText::IdentityAddWaitsSeed)));
    assert_eq!(focus(&view), "add-create", "F25's second case");
}

/// Identities §6.2 "Leaving asks first", run (w), F26: the back arrow,
/// Escape and Back on a form whose Name holds text open
/// `CardDiscardChanges`, focus on Continue editing, which keeps the form
/// and returns focus where it was; Close without saving leaves; on an
/// empty form none of them asks. Mutation: the dialog not opened from
/// the model's ask.
#[test]
fn back_escape_and_the_arrow_ask_before_leaving_a_filled_form() {
    use interweave_human_ui_model::AddFrom;
    for way in ["arrow", "escape", "back"] {
        let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1000.0);
        type_text(&view, "Anna");
        form_turn(&mut view, &mut model, &mut root);
        let leave = |view: &View| match way {
            "arrow" => press(view, text(UiText::BackToIdentities)),
            "escape" => key(view, slint::platform::Key::Escape),
            _ => assert!(view.window().invoke_handle_back()),
        };
        leave(&view);
        form_turn(&mut view, &mut model, &mut root);
        assert!(view.window().get_own_discard_open(), "{way}: asks");
        settle();
        assert_eq!(focus(&view), "discard-keep", "{way}: F26");
        press(&view, text(UiText::KeepEditing));
        form_turn(&mut view, &mut model, &mut root);
        assert!(!view.window().get_own_discard_open());
        assert!(root.form.is_some(), "{way}: kept");
        assert_eq!(view.window().get_add_name(), "Anna");
        // The arrow is pressed by its default action, which moves no
        // focus: the field had it when the dialog opened.
        assert_eq!(focus(&view), "add-name", "{way}: focus back");
        leave(&view);
        form_turn(&mut view, &mut model, &mut root);
        press(&view, text(UiText::DiscardChanges));
        form_turn(&mut view, &mut model, &mut root);
        assert!(root.form.is_none(), "{way}: left");
        assert_eq!(
            view.window().get_cards_page(),
            interweave_human_ui_slint::CardsPage::Identities,
            "{way}: back on the list"
        );
    }
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1000.0);
    key(&view, slint::platform::Key::Escape);
    form_turn(&mut view, &mut model, &mut root);
    assert!(!view.window().get_own_discard_open(), "empty: no ask");
    assert!(root.form.is_none(), "empty: left");
}

/// Contacts from the app options, in the add form's place.
fn contacts_from_the_app_options(view: &View) {
    press(view, text(UiText::AppOptions));
    press(view, text(UiText::ContactsTitle));
}

fn cards_page(view: &View) -> interweave_human_ui_slint::CardsPage {
    view.window().get_cards_page()
}

/// Cards §5.2 and identities §6.2, "Leaving asks first": a page from the
/// app options in a filled add form's place asks first. Continue editing
/// keeps the form as it was, focus on the app options button; Close
/// without saving discards the form and THEN opens the page picked, the
/// list the form was opened over left with it; a later Add opens a fresh
/// form. Mutations: the add form not asked by the app options' pages
/// (`ask-before-leaving`); the way taken not going on once the form is
/// let go; the list shown again after it.
#[test]
fn another_page_from_a_filled_add_form_asks_and_goes_on_after_close_without_saving() {
    use interweave_human_ui_model::AddFrom;
    use interweave_human_ui_slint::CardsPage;
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1200.0);
    type_text(&view, "Anna");
    form_turn(&mut view, &mut model, &mut root);
    contacts_from_the_app_options(&view);
    form_turn(&mut view, &mut model, &mut root);
    assert!(view.window().get_own_discard_open(), "asks");
    assert_eq!(cards_page(&view), CardsPage::AddIdentity, "stays");
    press(&view, text(UiText::KeepEditing));
    form_turn(&mut view, &mut model, &mut root);
    assert!(!view.window().get_own_discard_open());
    assert!(root.form.is_some(), "kept");
    assert_eq!(cards_page(&view), CardsPage::AddIdentity, "still shown");
    assert_eq!(view.window().get_add_name(), "Anna");
    assert_eq!(focus(&view), "app-options", "the menu item went with it");

    contacts_from_the_app_options(&view);
    form_turn(&mut view, &mut model, &mut root);
    assert!(view.window().get_own_discard_open(), "asks again");
    press(&view, text(UiText::DiscardChanges));
    form_turn(&mut view, &mut model, &mut root);
    // The page picked opens at the take after the form is let go, which
    // a root makes at once (its wake); the list is not opened meanwhile.
    assert!(root.form.is_none(), "discarded");
    assert_ne!(
        cards_page(&view),
        CardsPage::Identities,
        "no list meanwhile"
    );
    form_turn(&mut view, &mut model, &mut root);
    assert_eq!(cards_page(&view), CardsPage::Contacts, "then Contacts");
    assert!(!model.identities().identities_open(), "the list left too");
    assert!(!view.window().get_own_discard_open());

    press(&view, text(UiText::AppOptions));
    press_last(&view, text(UiText::IdentitiesTitle));
    form_turn(&mut view, &mut model, &mut root);
    assert_eq!(cards_page(&view), CardsPage::Identities);
    press(&view, text(UiText::AddIdentity));
    form_turn(&mut view, &mut model, &mut root);
    assert_eq!(cards_page(&view), CardsPage::AddIdentity, "Add opens");
    assert!(
        root.form
            .as_ref()
            .is_some_and(|f| f.values().name.is_empty()),
        "a fresh form"
    );
    assert_eq!(view.window().get_add_name(), "");
}

/// The same for a conversation picked in the list beside the form: it
/// asks, and Close without saving opens the conversation. Mutation: the
/// pick not asked of the add form.
#[test]
fn a_conversation_picked_beside_a_filled_add_form_asks_first() {
    use interweave_human_ui_model::AddFrom;
    use interweave_human_ui_slint::CardsPage;
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1200.0);
    model.received(message(10, "hello", NOW - MINUTE));
    type_text(&view, "Anna");
    form_turn(&mut view, &mut model, &mut root);
    let title = view
        .window()
        .get_conversations()
        .row_data(0)
        .expect("a conversation")
        .title
        .to_string();
    labelled(&view, &title)[0].invoke_accessible_default_action();
    form_turn(&mut view, &mut model, &mut root);
    assert!(view.window().get_own_discard_open(), "asks");
    assert_eq!(cards_page(&view), CardsPage::AddIdentity, "stays");
    assert!(root.form.is_some());
    press(&view, text(UiText::DiscardChanges));
    form_turn(&mut view, &mut model, &mut root);
    form_turn(&mut view, &mut model, &mut root);
    assert!(root.form.is_none(), "discarded");
    assert_eq!(cards_page(&view), CardsPage::None, "the form left");
    assert_eq!(
        view.window().get_header_title().as_str(),
        title,
        "the conversation open"
    );
}

/// While Create runs, a page from the app options does nothing, as Back
/// does: the form stays, nothing is asked, and the way taken is not
/// carried out later when the form goes at Done. Mutations: the form not
/// shown again; the way kept past the running Create.
#[test]
fn another_page_from_a_running_add_form_does_nothing() {
    use interweave_human_ui_model::{AddEnding, AddFrom, IdentityKey};
    use interweave_human_ui_slint::CardsPage;
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1200.0);
    type_text(&view, "Anna");
    form_turn(&mut view, &mut model, &mut root);
    press(&view, text(UiText::CreateIdentity));
    form_turn(&mut view, &mut model, &mut root);
    assert!(
        root.form
            .as_ref()
            .is_some_and(interweave_human_ui_model::AddForm::running),
        "control"
    );
    contacts_from_the_app_options(&view);
    form_turn(&mut view, &mut model, &mut root);
    form_turn(&mut view, &mut model, &mut root);
    assert!(!view.window().get_own_discard_open(), "nothing asked");
    assert_eq!(cards_page(&view), CardsPage::AddIdentity, "the form stays");
    assert!(
        root.form
            .as_ref()
            .is_some_and(interweave_human_ui_model::AddForm::running)
    );
    // Done: the form goes, and the list it was opened over shows.
    let done = root.form.as_mut().expect("open").ended(AddEnding::Done {
        key: IdentityKey::new("new"),
        card_saved: true,
    });
    assert!(done.is_some(), "control: Done");
    root.form = None;
    form_turn(&mut view, &mut model, &mut root);
    form_turn(&mut view, &mut model, &mut root);
    assert_eq!(cards_page(&view), CardsPage::Identities, "not Contacts");
}

/// A blank form asks nothing: Contacts from the app options shows
/// Contacts, not Your identities under the form. Mutation: the way taken
/// not going on once the model lets the form go.
#[test]
fn another_page_from_a_blank_add_form_shows_that_page() {
    use interweave_human_ui_model::AddFrom;
    use interweave_human_ui_slint::CardsPage;
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1200.0);
    contacts_from_the_app_options(&view);
    form_turn(&mut view, &mut model, &mut root);
    form_turn(&mut view, &mut model, &mut root);
    assert!(!view.window().get_own_discard_open(), "nothing asked");
    assert!(root.form.is_none(), "left");
    assert_eq!(cards_page(&view), CardsPage::Contacts);
    assert!(!model.identities().identities_open(), "the list left too");
}

/// A page that takes the pane by no way that asks gives it back to the
/// form while the model holds it, drawn with what it held: the form is
/// never held unseen. Mutation: the form marked left as the list is.
#[test]
fn a_page_taking_the_pane_unasked_gives_it_back_to_the_add_form() {
    use interweave_human_ui_model::AddFrom;
    use interweave_human_ui_slint::CardsPage;
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 1200.0);
    type_text(&view, "Anna");
    form_turn(&mut view, &mut model, &mut root);
    // The window's callback itself, as no control on the form calls it.
    view.window().invoke_open_contacts();
    form_turn(&mut view, &mut model, &mut root);
    form_turn(&mut view, &mut model, &mut root);
    assert!(root.form.is_some(), "held");
    assert_eq!(cards_page(&view), CardsPage::AddIdentity, "shown again");
    assert_eq!(view.window().get_add_name(), "Anna", "with what it held");
    // And its leaving still asks.
    key(&view, slint::platform::Key::Escape);
    form_turn(&mut view, &mut model, &mut root);
    assert!(view.window().get_own_discard_open(), "asks");
}

/// Identities §6.2 run (x): the form's back arrow is read as
/// `BackToIdentities` when it was opened from Your identities and as
/// `BackToCard` from the card editor, which Back returns to. Mutation:
/// the arrow read as `BackToConversations`.
#[test]
fn the_back_arrow_reads_where_it_leads() {
    use interweave_human_ui_model::AddFrom;
    let (view, _, _) = add_form(AddFrom::Identities, true, 1000.0);
    assert!(shows(&view, text(UiText::BackToIdentities)));
    assert!(!shows(&view, text(UiText::BackToConversations)));
    let (mut view, mut model, mut root) = add_form(AddFrom::Card, true, 1000.0);
    assert!(shows(&view, text(UiText::BackToCard)));
    press(&view, text(UiText::BackToCard));
    form_turn(&mut view, &mut model, &mut root);
    assert!(root.form.is_none());
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "back on the card editor"
    );
}

/// A pick asked on a form opened from the card editor is the form's:
/// Back from the form, the picker still open, abandons it, and its later
/// answer reaches no editor -- never the card editor Back returns to as
/// its own photo change. Mutation: the return arm not abandoning.
#[test]
fn a_pick_left_on_a_form_from_the_card_editor_is_abandoned() {
    use interweave_human_ui_model::AddFrom;
    let (mut view, mut model, mut root) = add_form(AddFrom::Card, true, 1000.0);
    press(&view, text(UiText::AddPhoto));
    form_turn(&mut view, &mut model, &mut root);
    let request = last_request();
    let before = picks().len();
    press(&view, text(UiText::BackToCard));
    form_turn(&mut view, &mut model, &mut root);
    assert!(root.form.is_none(), "a blank form leaves at once");
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard
    );
    assert_eq!(picks()[before..], [PhotoPick::Abandon], "abandoned");
    view.photo_picked(request, Some(vec![7, 7]));
    let late = intents(&mut view, &mut model);
    assert!(
        !late.iter().any(|i| matches!(i, Intent::ChooseOwnPhoto(_))),
        "{late:?}"
    );
    assert!(view.take_add_intents().is_empty(), "no form takes it");
}

/// Identities §12: at 360 px and 200 % text, with a long name whose
/// lines carry it, every line of the form wraps inside the window.
/// Mutation: the line above Create set not to wrap.
#[test]
fn a_long_name_and_200_percent_text_wrap_at_360_px() {
    use interweave_human_ui_model::{AddEnding, AddFrom, AddValues};
    let (mut view, mut model, mut root) = add_form(AddFrom::Identities, true, 360.0);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(360.0, 4000.0));
    i_slint_core::window::WindowInner::from_pub(view.window().window())
        .context()
        .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(28.0)));
    let long = "Annamaria Benedetta Rossi-Bianchi-Esposito";
    let form = root.form.as_mut().expect("open");
    form.edit(AddValues {
        name: long.to_owned(),
        surname: String::new(),
        photo: false,
    });
    assert!(form.create());
    form.ended(AddEnding::Unknown);
    let said = form.view().line_above.expect("a line").english();
    form_turn(&mut view, &mut model, &mut root);
    for label in [
        said.as_str(),
        text(UiText::IdentityNewNote),
        text(UiText::AddIdentityTitle),
    ] {
        let found = labelled(&view, label);
        assert!(!found.is_empty(), "{label:?} drawn");
        for e in found {
            let (at, size) = (e.absolute_position(), e.size());
            assert!(
                at.x >= 0.0 && at.x + size.width <= 360.0 + 0.5,
                "{label:?} inside 360 px: {at:?} {size:?}"
            );
        }
    }
    let line = &labelled(&view, &said)[0];
    let note = &labelled(&view, text(UiText::IdentityNewNote))[0];
    assert!(
        line.size().height > 3.0 * note.size().height / 2.0,
        "the line wraps over more lines than the note: {} against {}",
        line.size().height,
        note.size().height
    );
    i_slint_core::window::WindowInner::from_pub(view.window().window())
        .context()
        .set_platform_default_font_size(None);
}

/// Cards §5.2 and identities F28: the card editor's overflow, named
/// `IdentityOptions`, offers Add another identity with one identity held
/// on a root that can add, which opens the form from the card; with two
/// held, or on a root that cannot add, no overflow button is drawn; a
/// second identity found while its menu is open closes the menu, focus
/// on the page's title. Mutation: the button drawn whatever the model
/// says.
#[test]
fn the_editors_overflow_offers_add_another_identity_with_one_held_alone() {
    use interweave_human_ui_model::{FrontOutcome, IdentityIntent};
    let mut view = view();
    let mut model = held_model(1);
    model.identity_shown(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    own_card(&mut view, &mut model);
    assert!(shows(&view, text(UiText::IdentityOptions)));
    press(&view, text(UiText::IdentityOptions));
    settle();
    press(&view, text(UiText::AddAnotherIdentity));
    let intents = view.take_identity_intents();
    assert_eq!(intents, [IdentityIntent::AddAnother]);
    assert_eq!(
        model
            .identities_mut()
            .act(IdentityIntent::AddAnother, false),
        FrontOutcome::OpenAdd(interweave_human_ui_model::AddFrom::Card)
    );

    model.identities_mut().set_adds(false);
    view.render(&model);
    settle();
    assert!(!shows(&view, text(UiText::IdentityOptions)), "cannot add");
    model.identities_mut().set_adds(true);
    view.render(&model);
    settle();

    // F28: the menu open, a second identity held.
    press(&view, text(UiText::IdentityOptions));
    settle();
    assert!(view.window().get_own_menu_open());
    let two = held_model(2);
    model
        .identities_mut()
        .held_changed(two.identities().held().to_vec())
        .expect("two held");
    view.render(&model);
    settle();
    settle();
    assert!(!view.window().get_own_menu_open(), "the menu closed");
    assert!(!shows(&view, text(UiText::IdentityOptions)), "no button");
    assert!(!shows(&view, text(UiText::AddAnotherIdentity)));
    assert_eq!(focus(&view), "cards-title", "F28");
}

/// Identities §6.2, "With the store degraded", acceptance 11d's second
/// run: with one identity held and the store degraded the card editor's
/// overflow button stays drawn and its menu shows Add another identity
/// disabled -- read as not enabled, and choosing it by press or by key
/// asks nothing and leaves the menu open; once the store takes writes
/// it is enabled and asks Add another. Mutations: the item enabled while
/// degraded; the item removed instead of disabled; not enabled again
/// after.
#[test]
fn add_another_is_drawn_disabled_while_the_store_is_degraded() {
    use interweave_human_ui_model::IdentityIntent;
    let mut view = view();
    let mut model = held_model(1);
    model.identity_shown(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    own_card(&mut view, &mut model);
    model.identities_mut().set_store_degraded(true);
    view.render(&model);
    settle();
    assert!(shows(&view, text(UiText::IdentityOptions)), "F28: drawn");
    press(&view, text(UiText::IdentityOptions));
    settle();
    assert!(view.window().get_own_menu_open());
    let item = |v: &View| labelled(v, text(UiText::AddAnotherIdentity));
    assert_eq!(item(&view).len(), 1, "still an item");
    assert_eq!(item(&view)[0].accessible_enabled(), Some(false));
    item(&view)[0].invoke_accessible_default_action();
    settle();
    assert_eq!(focus(&view), "own-add-another", "the first entry");
    key(&view, slint::platform::Key::Return);
    settle();
    assert!(view.take_identity_intents().is_empty(), "nothing asked");
    assert!(view.window().get_own_menu_open(), "the menu stays");

    model.identities_mut().set_store_degraded(false);
    view.render(&model);
    settle();
    assert_eq!(item(&view)[0].accessible_enabled(), Some(true));
    press(&view, text(UiText::AddAnotherIdentity));
    assert_eq!(view.take_identity_intents(), [IdentityIntent::AddAnother]);
}

// The page of an identity not in front (identities §6.2 step 4, plan §30
// PR 3 commit 13): the card editor drawn from THAT identity's model, as
// app-core's `ModelSide::page_turn` hands it to the view.

/// The second identity's own model, its card "Bruno".
fn behind_model() -> UiModel {
    let mut behind = held_model(2);
    behind.identity_shown(IdentityView {
        endpoint: endpoint_id("id1"),
        name: "Bruno".to_owned(),
        given: "Bruno".to_owned(),
        surname: None,
        has_photo: false,
        photo: None,
        key: interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "fedcba9876543210".to_owned(),
        },
        peer: Some(peer(Q)),
        person_saved: true,
    });
    behind
}

/// One turn as a root drives a page behind the front: the front's acts
/// taken and applied, the page's taken against its own model; then the
/// front drawn, and the page drawn from its own. Returns the page's
/// intents and the front's.
fn page_turn(view: &mut View, model: &mut UiModel, behind: &UiModel) -> (Vec<Intent>, Vec<Intent>) {
    let (mut page, mut front) = (Vec::new(), Vec::new());
    for _ in 0..4 {
        for event in view.take_events(model) {
            if let ViewEvent::Intent(intent) = event {
                front.push(intent);
            }
        }
        for intent in view.take_identity_intents() {
            model.identities_mut().act(intent, false);
        }
        for event in view.take_page_events(behind) {
            if let ViewEvent::Intent(intent) = event {
                page.push(intent);
            }
        }
        view.render(model);
        view.render_page(behind);
        settle();
    }
    (page, front)
}

/// [`page_turn`] with each model starting the Save its take raised, as
/// `model_side` starts it in the model the Save is made on: the front's, or
/// the page's own.
fn save_turn(
    view: &mut View,
    model: &mut UiModel,
    behind: &mut UiModel,
) -> (Vec<Intent>, Vec<Intent>) {
    let (mut page, mut front) = (Vec::new(), Vec::new());
    let started = |model: &mut UiModel, intent: &Intent| {
        if matches!(intent, Intent::SetOwnCard { .. }) {
            assert!(model.own_save_started(), "no Save under way");
        }
    };
    for _ in 0..4 {
        for event in view.take_events(model) {
            if let ViewEvent::Intent(intent) = event {
                started(model, &intent);
                front.push(intent);
            }
        }
        for intent in view.take_identity_intents() {
            model.identities_mut().act(intent, false);
        }
        for event in view.take_page_events(behind) {
            if let ViewEvent::Intent(intent) = event {
                started(behind, &intent);
                page.push(intent);
            }
        }
        view.render(model);
        view.render_page(behind);
        settle();
    }
    (page, front)
}

/// Two held, "Ada" in front, the page of the second identity opened from
/// its row of Your identities.
fn behind_page() -> (View, UiModel, UiModel) {
    use interweave_human_ui_model::{IdentityIntent, IdentityKey};
    let mut view = second_view();
    record_picks(&mut view);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1000.0, 1600.0));
    let mut model = held_model(2);
    model.identity_shown(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    let behind = behind_model();
    model
        .identities_mut()
        .act(IdentityIntent::OpenIdentities, false);
    model.identities_mut().act(
        IdentityIntent::OpenRow(IdentityKey::new(endpoint_id("id1").as_str())),
        false,
    );
    page_turn(&mut view, &mut model, &behind);
    (view, model, behind)
}

/// Identities §11's reading order of an identity's page: as the card
/// editor's (cards §5.2), here after `IdentityNotInFront` under the app
/// bar, then `IdentityAlias` and its Copy, with no overflow button while
/// two are held (Q-A1 (a)). Mutation: the alias line keyed as an editor
/// stop.
#[test]
fn the_page_tab_order_is_the_editors_then_the_alias_and_its_copy() {
    let (view, _model, _behind) = behind_page();
    assert_eq!(focus(&view), "cards-title", "the page opens on its title");
    let mut stops = Vec::new();
    for _ in 0..20 {
        let on = tab_stops(&view, 1).remove(0);
        stops.push(on.clone());
        if on == "page-alias-copy" {
            break;
        }
    }
    assert_eq!(stops.first().map(String::as_str), Some("page-not-in-front"));
    let n = stops.len();
    assert!(n >= 4, "{stops:?}");
    assert_eq!(
        stops[n - 2..],
        ["page-alias-line", "page-alias-copy"],
        "{stops:?}"
    );
    assert!(
        stops[1..n - 2].iter().all(|s| s.starts_with("own-")),
        "the editor's own stops between: {stops:?}"
    );
    assert!(stops.contains(&"own-save".to_owned()), "{stops:?}");
    assert!(!shows(&view, text(UiText::IdentityOptions)), "no overflow");
}

/// Identities §6.2 step 4 and run (x): the page names its identity under
/// the title, says with `IdentityNotInFront` that it is not the one in
/// front, draws THAT identity's card in the editor, not the front's, and
/// its back arrow reads `BackToIdentities`, returning to the list.
/// Mutation: the page's editor not drawn from its own model.
#[test]
fn the_page_reads_whose_it_is_and_its_back_arrow_reads_back_to_your_identities() {
    let (mut view, mut model, behind) = behind_page();
    assert_eq!(view.window().get_own_given(), "Bruno", "its own card");
    assert_eq!(view.window().get_page_subtitle(), "Name 1");
    let line = fill(
        text(UiText::IdentityNotInFront),
        &[
            ("front", &isolated("Name 0")),
            ("identity", &isolated("Name 1")),
        ],
    );
    assert!(shows(&view, &line), "{line:?}");
    assert!(shows(&view, text(UiText::BackToIdentities)));
    assert!(!shows(&view, text(UiText::BackToConversations)));
    press(&view, text(UiText::BackToIdentities));
    page_turn(&mut view, &mut model, &behind);
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Identities,
        "back on the list"
    );
    assert!(model.identities().identity_page().is_none());
}

/// A Save on the page of an identity behind the front is that identity's:
/// the view holds it from the front's take and gives it, resolved against
/// that identity's model, to `take_page_events`. Mutation: the page's
/// acts taken as the front's.
#[test]
fn save_on_a_page_behind_waits_for_its_own_model() {
    let (mut view, mut model, behind) = behind_page();
    view.window().set_own_given("Bruna".into());
    press(&view, text(UiText::Save));
    let (page, front) = page_turn(&mut view, &mut model, &behind);
    assert!(
        page.iter().any(|i| matches!(
            i,
            Intent::SetOwnCard { name, .. } if name == "Bruna"
        )),
        "{page:?}"
    );
    assert!(
        !front.iter().any(|i| matches!(i, Intent::SetOwnCard { .. })),
        "{front:?}"
    );
}

/// Inputs held for the page of an identity behind the front are that
/// page's alone: a Save held on B's page, the page closed before a page
/// turn took it, is never applied to the page of A opened after, though
/// A is behind the front too. Mutation: held inputs kept whatever page
/// the model shows.
#[test]
fn inputs_held_for_a_page_that_went_reach_no_other_page() {
    use interweave_human_ui_model::{IdentityIntent, IdentityKey};
    let mut view = second_view();
    record_picks(&mut view);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1000.0, 1600.0));
    let mut model = held_model(3);
    model.identity_shown(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    let behind = behind_model();
    let ids = model.identities_mut();
    ids.act(IdentityIntent::OpenIdentities, false);
    ids.act(
        IdentityIntent::OpenRow(IdentityKey::new(endpoint_id("id1").as_str())),
        false,
    );
    page_turn(&mut view, &mut model, &behind);
    assert_eq!(view.window().get_own_given(), "Bruno", "B's page");

    view.window().set_own_given("Bruna".into());
    press(&view, text(UiText::Save));
    // The front's take holds the Save; no page turn takes it.
    let front: Vec<_> = view.take_events(&model);
    assert!(front.is_empty(), "{front:?}");
    model.identities_mut().act(IdentityIntent::ClosePage, false);
    view.render(&model);
    settle();
    model.identities_mut().act(
        IdentityIntent::OpenRow(IdentityKey::new(endpoint_id("id2").as_str())),
        false,
    );
    view.render(&model);
    settle();
    let (page, front) = page_turn(&mut view, &mut model, &behind);
    let saved = |i: &Intent| matches!(i, Intent::SetOwnCard { .. });
    assert!(!page.iter().any(saved), "{page:?}");
    assert!(!front.iter().any(saved), "{front:?}");
}

/// A Save held on a page behind the front, then Contacts from the app
/// options in the same take -- the fields as saved, so nothing asks
/// first: the Save is still that identity's and is carried out, and the
/// Contacts page the person went to stays shown, neither closed by the
/// late Save nor replaced by Your identities, which the page was over.
/// Mutations: the late Save closing the cards as a shown editor's does;
/// the page's take-over told the model as its Back.
#[test]
fn a_save_held_then_contacts_saves_and_keeps_contacts() {
    let (mut view, mut model, behind) = behind_page();
    press(&view, text(UiText::Save));
    contacts_from_the_app_options(&view);
    assert!(!view.window().get_own_discard_open(), "nothing asked");
    let (page, _front) = page_turn(&mut view, &mut model, &behind);
    assert!(
        page.iter().any(|i| matches!(
            i,
            Intent::SetOwnCard { name, .. } if name == "Bruno"
        )),
        "{page:?}"
    );
    assert!(!model.identities().identities_open(), "the list left too");
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::Contacts,
        "Contacts kept"
    );
}

/// Two held, "Ada" in front, the page of the identity in front opened
/// from its row of Your identities, in a window wide enough to draw the
/// conversations beside it, one conversation held. Returns that
/// conversation's title.
fn front_page() -> (View, UiModel, UiModel, String) {
    use interweave_human_ui_model::{IdentityIntent, IdentityKey};
    let mut view = second_view();
    record_picks(&mut view);
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1200.0, 1600.0));
    let mut model = held_model(2);
    model.identity_shown(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    model.received(message(10, "hello", NOW - MINUTE));
    let behind = behind_model();
    model
        .identities_mut()
        .act(IdentityIntent::OpenIdentities, false);
    model.identities_mut().act(
        IdentityIntent::OpenRow(IdentityKey::new(endpoint_id("id0").as_str())),
        false,
    );
    page_turn(&mut view, &mut model, &behind);
    let page = model.identities().identity_page().expect("a page");
    assert!(page.not_in_front.is_none(), "control: the front's own page");
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard
    );
    assert_eq!(view.window().get_own_given(), "Ada", "control: its card");
    let title = view
        .window()
        .get_conversations()
        .row_data(0)
        .expect("a conversation")
        .title
        .to_string();
    (view, model, behind, title)
}

/// Back on Your identities, on the row of `id`, no page over it.
fn on_the_list_at(view: &View, model: &UiModel, id: &str) {
    use interweave_human_ui_model::IdentityKey;
    assert_eq!(
        cards_page(view),
        interweave_human_ui_slint::CardsPage::Identities,
        "back on the list"
    );
    let ids = model.identities();
    assert!(ids.identities_open(), "the list open");
    assert!(ids.identity_page().is_none(), "no page over it");
    assert_eq!(
        ids.focus_row(),
        Some(&IdentityKey::new(endpoint_id(id).as_str())),
        "focus asked on its row"
    );
    assert!(
        focus(view).starts_with("identities-row:"),
        "{}",
        focus(view)
    );
}

/// Cards §5.2, identities §6.2: a valid Save on an identity's page closes
/// it back to where it was opened from, as its Back does -- Your
/// identities, on that identity's row -- here the page of an identity
/// behind the front (#795 R2 F8).
/// Mutation: the Save's close not told the model, which the render then
/// takes for another page taking the pane, and closes the list.
#[test]
fn a_valid_save_on_a_page_behind_returns_to_its_row() {
    let (mut view, mut model, mut behind) = behind_page();
    view.window().set_own_given("Bruna".into());
    press(&view, text(UiText::Save));
    let (page, _front) = save_turn(&mut view, &mut model, &mut behind);
    assert!(
        page.iter()
            .any(|i| matches!(i, Intent::SetOwnCard { name, .. } if name == "Bruna")),
        "saved: {page:?}"
    );
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "open until the page's own model has it written"
    );
    assert!(view.window().get_own_saving(), "the page's Save under way");
    behind.own_save_ended(OwnSaveEnd::Written);
    let (page, front) = save_turn(&mut view, &mut model, &mut behind);
    on_the_list_at(&view, &model, "id1");
    // The page's model, never the front's, is owed the letting go.
    assert!(page.contains(&Intent::ForgetOwnPhoto), "{page:?}");
    assert!(!front.contains(&Intent::ForgetOwnPhoto), "{front:?}");
}

/// The same for the page of the identity in front, whose Save is the
/// front's own. Mutation: as above.
#[test]
fn a_valid_save_on_the_front_identitys_page_returns_to_its_row() {
    let (mut view, mut model, mut behind, _) = front_page();
    view.window().set_own_given("Augusta".into());
    press(&view, text(UiText::Save));
    let (_page, front) = save_turn(&mut view, &mut model, &mut behind);
    assert!(
        front
            .iter()
            .any(|i| matches!(i, Intent::SetOwnCard { name, .. } if name == "Augusta")),
        "saved: {front:?}"
    );
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "open until written"
    );
    model.own_save_ended(OwnSaveEnd::Written);
    save_turn(&mut view, &mut model, &mut behind);
    on_the_list_at(&view, &model, "id0");
}

/// The same Save on Your card opened from the app options, Your
/// identities never opened: the editor closes to Chats, no card page and
/// no list opened by it: a guard that the Save's tell to the identities'
/// model leaves a card no model page shows where it was. Then the same
/// Save while the model holds a page the view has not drawn yet -- a
/// second identity found and its page opened by the root before the
/// Save is taken: the Save tells the model nothing, so that page stands
/// and is drawn next, never closed by a close that was not its own
/// (#795's carried weak guard). Mutation: `leave_model_page` telling
/// `ClosePage` whatever page it leaves.
#[test]
fn a_save_on_your_card_from_the_app_options_closes_to_chats() {
    use interweave_human_ui_model::{IdentityIntent, IdentityKey};
    let mut view = second_view();
    // One held: the app options offer Your card itself.
    let mut model = held_model(1);
    model.identity_shown(ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    ));
    let mut behind = behind_model();
    own_card(&mut view, &mut model);
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard
    );
    view.window().set_own_given("Augusta".into());
    press(&view, text(UiText::Save));
    let (_page, front) = save_turn(&mut view, &mut model, &mut behind);
    assert!(
        front
            .iter()
            .any(|i| matches!(i, Intent::SetOwnCard { name, .. } if name == "Augusta")),
        "saved: {front:?}"
    );
    model.own_save_ended(OwnSaveEnd::Written);
    let (_page, front) = save_turn(&mut view, &mut model, &mut behind);
    assert!(front.contains(&Intent::ForgetOwnPhoto), "{front:?}");
    model.own_photo_forgotten();
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::None
    );
    assert!(!model.identities().identities_open(), "no list");
    assert!(view.window().get_list_shown(), "the Chats list");

    // Your card again, then a page the model holds and the view has not
    // drawn: what a close the Save told wrongly would close.
    own_card(&mut view, &mut model);
    let two = held_model(2);
    let ids = model.identities_mut();
    ids.held_changed(two.identities().held().to_vec())
        .expect("two held");
    ids.act(IdentityIntent::OpenIdentities, false);
    let second = IdentityKey::new(endpoint_id("id1").as_str());
    ids.act(IdentityIntent::OpenRow(second.clone()), false);
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "control: Your card still drawn"
    );
    view.window().set_own_given("Augusta".into());
    press(&view, text(UiText::Save));
    page_turn(&mut view, &mut model, &behind);
    assert_eq!(
        model.identities().identity_page().map(|p| p.key),
        Some(second),
        "the model's page stands"
    );
    assert_eq!(view.window().get_page_subtitle(), "Name 1", "and is drawn");
}

/// Cards §5.2, "Leaving with unsaved changes": on the page of the
/// identity in front, holding a change, a conversation picked and Close
/// without saving goes on to that conversation, Your identities left with
/// the page (#795 R2 P-1). Mutation: the onward close told the model as the page's Back,
/// which returns to the list, opened again over the conversation.
#[test]
fn close_without_saving_on_the_front_page_goes_on_to_the_conversation() {
    let (mut view, mut model, behind, title) = front_page();
    view.window().set_own_given("Grace".into());
    labelled(&view, &title)[0].invoke_accessible_default_action();
    settle();
    assert!(view.window().get_own_discard_open(), "asked");
    press(&view, text(UiText::DiscardChanges));
    page_turn(&mut view, &mut model, &behind);
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::None
    );
    assert_eq!(
        view.window().get_header_title().as_str(),
        title,
        "the conversation open"
    );
    assert!(!model.identities().identities_open(), "the list left too");
    assert!(model.identities().identity_page().is_none());
}

/// The root's Chats ([`View::show_chats`], after a store discard) from
/// the page of the identity in front is an onward way too: no list
/// opened again over Chats. Mutation: as above.
#[test]
fn chats_from_the_front_identitys_page_opens_no_list() {
    let (mut view, mut model, behind, _) = front_page();
    view.show_chats();
    page_turn(&mut view, &mut model, &behind);
    assert_eq!(
        cards_page(&view),
        interweave_human_ui_slint::CardsPage::None
    );
    assert!(!model.identities().identities_open(), "no list reopened");
    assert!(model.identities().identity_page().is_none());
}

/// Identities §6.2 "Its Copy" and acceptance 8: Copy, named
/// `CopyAliasName`, puts the alias alone on the clipboard and says
/// `AliasCopied`, focus staying on Copy; a copy the platform refuses says
/// `AliasNotCopied`, focus staying on Copy. Mutations: the line's words
/// copied with the alias; the refusal said as a copy.
#[test]
fn copy_puts_the_alias_on_the_clipboard() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let (mut view, mut model, behind) = behind_page();
    let copied: Rc<RefCell<Vec<String>>> = Rc::default();
    let takes = Rc::new(std::cell::Cell::new(true));
    let (c, t) = (Rc::clone(&copied), Rc::clone(&takes));
    view.set_alias_clipboard(Rc::new(move |alias: &str| {
        c.borrow_mut().push(alias.to_owned());
        t.get()
    }));
    assert!(shows(&view, text(UiText::CopyAliasName)));
    for _ in 0..20 {
        if tab_stops(&view, 1)[0] == "page-alias-copy" {
            break;
        }
    }
    assert_eq!(focus(&view), "page-alias-copy");
    key(&view, slint::platform::Key::Return);
    page_turn(&mut view, &mut model, &behind);
    assert_eq!(*copied.borrow(), ["alias-1"], "the alias alone");
    assert_eq!(view.window().get_page_snack(), text(UiText::AliasCopied));
    assert_eq!(focus(&view), "page-alias-copy", "focus stays");

    takes.set(false);
    key(&view, slint::platform::Key::Return);
    page_turn(&mut view, &mut model, &behind);
    assert_eq!(copied.borrow().len(), 2);
    assert_eq!(view.window().get_page_snack(), text(UiText::AliasNotCopied));
    assert!(shows(&view, text(UiText::AliasNotCopied)));
    assert_eq!(focus(&view), "page-alias-copy", "focus stays");
}

/// A page's focus request is asked again until it lands (the desktop's
/// event loop can lay a page out after its first asks), and never takes
/// focus back from where the person moved it since: F5 lands on Name,
/// the person tabs on at once, and long after, focus is where the person
/// put it. Mutation: the retry not stopping when focus moved.
#[test]
fn a_page_focus_retry_never_takes_focus_back_from_the_person() {
    use interweave_human_ui_model::AddFrom;
    let (view, _model, _root) = add_form(AddFrom::Identities, true, 1000.0);
    assert_eq!(focus(&view), "add-name", "F5");
    key(&view, slint::platform::Key::Tab);
    slint::platform::update_timers_and_animations();
    assert_eq!(focus(&view), "add-surname");
    for _ in 0..20 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(30));
        slint::platform::update_timers_and_animations();
    }
    assert_eq!(focus(&view), "add-surname", "not taken back");
}

/// Ada with a route on each of `peers`.
fn ada_on(peers: &[&str]) -> ContactView {
    ContactView {
        routes: peers
            .iter()
            .map(|p| RouteView {
                peer: peer(p),
                endpoint: human(),
                fingerprint: None,
            })
            .collect(),
        ..contact("c1", "Ada", P)
    }
}

/// A route row's own text, as `DirectTitle` builds it: what its menu
/// button is named by.
fn route_row_text(p: &str) -> String {
    fill(
        text(UiText::DirectTitle),
        &[
            ("peer", &interweave_human_ui_model::short_peer(p)),
            ("route", human().as_str()),
        ],
    )
}

/// The menu button's name for the row of `p`.
fn route_menu_name(p: &str) -> String {
    fill(
        text(UiText::RouteMenu),
        &[("routetitle", &route_row_text(p))],
    )
}

/// The page shown on a contact with routes on `peers`.
fn contact_page(peers: &[&str]) -> (View, UiModel) {
    let mut view = view();
    let mut model = UiModel::new();
    model.contacts_listed(vec![ada_on(peers)]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    (view, model)
}

/// Identities design section 10 and acceptance 18: a route row's menu
/// holds Remove from this contact while the contact holds two routes; on
/// its only route the menu would hold nothing, so no button is drawn.
/// Mutation: the button drawn whatever the menu holds.
#[test]
fn a_route_rows_menu_holds_remove_only_with_two_routes_and_is_absent_when_empty() {
    let (mut view, mut model) = contact_page(&[P, Q]);
    assert!(shows(&view, text(UiText::OpenConversation)));
    press(&view, &route_menu_name(P));
    settle();
    assert!(
        shows(&view, text(UiText::RemoveRoute)),
        "Remove in the menu"
    );

    // Down to its route on P, while the menu is open: the menu closes
    // with its button, which is no longer drawn.
    model.contacts_listed(vec![ada_on(&[P])]);
    let _ = intents(&mut view, &mut model);
    assert!(shows(&view, text(UiText::OpenConversation)));
    assert!(!shows(&view, &route_menu_name(P)), "no menu button");
    assert!(!shows(&view, text(UiText::RemoveRoute)));
}

/// Identities design section 10: two routes' menu buttons are named by
/// their rows' own text, so they differ, even where the conversations'
/// titles could be one. Mutation: the button named by the conversation's
/// title.
#[test]
fn two_route_menus_are_named_by_their_rows_text() {
    let (view, _model) = contact_page(&[P, Q]);
    assert_ne!(route_menu_name(P), route_menu_name(Q));
    assert_eq!(labelled(&view, &route_menu_name(P)).len(), 1);
    assert_eq!(labelled(&view, &route_menu_name(Q)).len(), 1);
}

/// Identities design section 11, F14 and F15, on the page: Remove from
/// this contact raises the model's own intent; once the facade answers,
/// focus goes to the next row's Open conversation, and the Undo, done, to
/// the restored row's; the snackbar says its words, naming the contact.
/// Mutation: the view mapping a route's Open conversation to the page's
/// title.
#[test]
fn remove_from_this_contact_moves_focus_to_the_next_rows_open_conversation() {
    use interweave_human_ui_model::ContactChange;
    let (mut view, mut model) = contact_page(&[P, Q, R]);
    press(&view, &route_menu_name(Q));
    settle();
    press(&view, text(UiText::RemoveRoute));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::DeleteRoute {
            contact_id: "c1".to_owned(),
            peer: peer(Q),
            endpoint: human(),
        }]
    );
    // As the facade answers: the change, then the contacts read again.
    model.route_removed("c1".to_owned(), peer(Q), human(), 1);
    model.contacts_listed(vec![ada_on(&[P, R])]);
    let _ = intents(&mut view, &mut model);
    settle();
    // Each route's handle, given as its row was first drawn: P 0, Q 1, R
    // 2; a route drawn again after it was gone, a new one.
    assert_eq!(focus(&view), "route-open:2", "R's");
    assert!(shows(
        &view,
        &fill(
            text(UiText::ConfirmRouteRemoved),
            &[("contact", &isolated("Ada"))]
        )
    ));
    press(&view, text(UiText::Undo));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::UndoContact {
            contact_id: "c1".to_owned(),
            change: ContactChange::RouteRemoved,
            hold: 1,
        }]
    );
    model.contacts_listed(vec![ada_on(&[P, Q, R])]);
    model.contact_restored("c1", ContactChange::RouteRemoved);
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(focus(&view), "route-open:3", "Q's, restored");
}

/// When the facade's answer is drawn, as the desktop's turns can split
/// it: in one render, or a render between its two updates.
#[derive(Clone, Copy, Debug)]
enum Turns {
    Together,
    Apart,
}

/// Ada on `[P, Q]` (P sorts first, as the store lists them), `removed`
/// taken through its menu and the facade's two answers drawn as `turns`
/// says: the change, then the contacts read again. With `undo`, the
/// snackbar's Undo too, its answers -- the contacts, then the restore --
/// drawn as `turns` says. Then Return on what holds focus, as a keyboard
/// person reaches it -- `focus_id` still names a control gone with its
/// rows: the `PeerId` of the conversation it opened, empty when it
/// opened none.
fn route_focus_after(removed: &str, turns: Turns, undo: bool) -> String {
    use interweave_human_ui_model::ContactChange;
    let kept = if removed == P { Q } else { P };
    let (mut view, mut model) = contact_page(&[P, Q]);
    press(&view, &route_menu_name(removed));
    settle();
    press(&view, text(UiText::RemoveRoute));
    let _ = intents(&mut view, &mut model);
    model.route_removed("c1".to_owned(), peer(removed), human(), 1);
    if matches!(turns, Turns::Apart) {
        let _ = intents(&mut view, &mut model);
        settle();
    }
    model.contacts_listed(vec![ada_on(&[kept])]);
    let _ = intents(&mut view, &mut model);
    settle();
    if undo {
        press(&view, text(UiText::Undo));
        let _ = intents(&mut view, &mut model);
        model.contacts_listed(vec![ada_on(&[P, Q])]);
        if matches!(turns, Turns::Apart) {
            let _ = intents(&mut view, &mut model);
            settle();
        }
        model.contact_restored("c1", ContactChange::RouteRemoved);
        let _ = intents(&mut view, &mut model);
        settle();
    }
    key(&view, slint::platform::Key::Return);
    let _ = intents(&mut view, &mut model);
    settle();
    view.window().get_header_id().to_string()
}

/// Identities design section 11, F14, as the desktop's turns can deliver
/// the facade's answer: the change drawn by one render and the contacts
/// read again by the next. Focus is on the kept row's Open conversation
/// once the rows are drawn again, the removed row standing first -- so
/// the kept row's place changes -- and, in the next test, last; and in
/// one render as well. Mutation: the route rows set as a new list each
/// time instead of updated by route (each Apart case opened nothing).
#[test]
fn route_removed_focus_lands_on_the_kept_row_when_the_contacts_come_a_render_later() {
    assert_eq!(route_focus_after(P, Turns::Apart, false), Q);
}

/// As above, the removed row standing last, so the kept row's place
/// stays.
#[test]
fn route_removed_focus_lands_on_the_kept_first_row_when_the_contacts_come_a_render_later() {
    assert_eq!(route_focus_after(Q, Turns::Apart, false), P);
}

/// As above, the change and the contacts drawn by one render.
#[test]
fn route_removed_focus_lands_on_the_kept_row_drawn_with_the_change() {
    assert_eq!(route_focus_after(P, Turns::Together, false), Q);
}

/// F15 after F14 drawn a render apart: the Undo's contacts drawn by one
/// render and the restore by the next, focus on the restored row's Open
/// conversation. What it cannot show: the testing backend makes the
/// restored row's controls before a focus request's bumps pass, so the
/// request asked again until focus moves is proved by desktop-e2e
/// `moving.rs` alone (its F15, measured failing without it).
#[test]
fn a_restored_routes_focus_lands_on_its_row_when_the_restore_comes_a_render_later() {
    assert_eq!(route_focus_after(P, Turns::Apart, true), P);
}

/// Identities design section 11, F12 and F13: the route menu opens with
/// focus on its first item, and Escape closes it with focus on its
/// button. Mutation: Escape not handing focus back to the button.
#[test]
fn the_route_menu_closes_on_escape_with_focus_on_its_button() {
    let (view, _model) = contact_page(&[P, Q]);
    press(&view, &route_menu_name(Q));
    settle();
    assert_eq!(focus(&view), "route-remove:1");
    key(&view, slint::platform::Key::Escape);
    settle();
    assert!(!shows(&view, text(UiText::RemoveRoute)), "closed");
    assert_eq!(focus(&view), "route-menu:1");
}

/// Contact-cards design section 6.3 and the Move plan's Q9: Open
/// conversation opens the route's direct conversation, an empty one when
/// nothing of it is held, and leaves the card pages. Mutation: the row's
/// place resolved against another row.
#[test]
fn open_conversation_opens_a_route_with_nothing_held() {
    let (mut view, mut model) = contact_page(&[P, Q]);
    assert!(model.conversations().is_empty(), "nothing held");
    let open = labelled(&view, text(UiText::OpenConversation));
    assert_eq!(open.len(), 2);
    open[1].invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(!shows(&view, &route_menu_name(Q)), "the card page left");
    assert_eq!(
        view.window().get_header_title().as_str(),
        model.drawn_title(&direct(Q)),
        "Q's conversation, empty"
    );
}

/// Identities design section 5.1 (43a5c587e, 19e9426a3): opening a
/// contact page asks for the trust set's read; while it has not answered
/// the rows say no trust and no line stands; a failed read puts
/// `ContactTrustUnread` above the rows; a read that answers gives each row
/// its word and takes the line away. Mutation: the line drawn while the
/// read is on its way.
#[test]
fn a_route_row_says_its_trust_only_from_a_known_set_and_the_line_once_unread() {
    use interweave_human_client_api::{TrustList, TrustProblem, TrustRow};
    let mut view = view();
    let mut model = UiModel::new();
    model.contacts_listed(vec![ada_on(&[P, Q])]);
    view.render(&model);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::ContactsTitle));
    let _ = intents(&mut view, &mut model);
    let spoken = interweave_human_ui_model::cluster::spoken(
        &isolated("Ada"),
        text(UiText::ReplacedCharacter),
    )
    .into_owned();
    press(&view, &spoken);
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ReadTrust],
        "the page asks for the read"
    );
    assert!(!shows(&view, text(UiText::ContactRouteTrusted)));
    assert!(!shows(&view, text(UiText::ContactRouteNotTrusted)));
    assert!(
        !shows(&view, text(UiText::ContactTrustUnread)),
        "on its way"
    );

    model
        .trust_settings_mut()
        .read(Err(TrustProblem::Unavailable));
    view.render(&model);
    assert!(shows(&view, text(UiText::ContactTrustUnread)));
    assert!(
        !shows(&view, text(UiText::ContactRouteNotTrusted)),
        "no guess"
    );

    let _ = model.trust_settings_mut().opened();
    model.trust_settings_mut().read(Ok(TrustList {
        local_peer: None,
        allowed: vec![TrustRow::configured(peer(P))],
    }));
    view.render(&model);
    assert!(!shows(&view, text(UiText::ContactTrustUnread)));
    assert_eq!(labelled(&view, text(UiText::ContactRouteTrusted)).len(), 1);
    assert_eq!(
        labelled(&view, text(UiText::ContactRouteNotTrusted)).len(),
        1
    );
}

/// The carried item (d): the open route menu is keyed by its route's
/// handle, so a row arriving before it leaves the menu under its own
/// row, not under the row that now stands in its place. Mutation: the
/// menu keyed by the row's place (it then opens under R's row).
#[test]
fn the_open_route_menu_stays_on_its_route_when_a_row_comes_before_it() {
    let mut view = view();
    // Tall enough that no row is clipped out of the tree.
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(900.0, 2400.0));
    let mut model = UiModel::new();
    model.contacts_listed(vec![ada_on(&[P, Q])]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    press(&view, &route_menu_name(P));
    settle();
    let item = labelled(&view, text(UiText::RemoveRoute));
    assert_eq!(item.len(), 1);
    assert_eq!(
        item[0].accessible_description().as_deref(),
        Some(route_row_text(P).as_str())
    );
    // R arrives before both rows.
    model.contacts_listed(vec![ada_on(&[R, P, Q])]);
    let _ = intents(&mut view, &mut model);
    settle();
    let item = labelled(&view, text(UiText::RemoveRoute));
    assert_eq!(item.len(), 1, "one menu, still open");
    assert_eq!(
        item[0].accessible_description().as_deref(),
        Some(route_row_text(P).as_str()),
        "under P's row"
    );
    // P leaves: its menu closes with it.
    model.contacts_listed(vec![ada_on(&[R, Q])]);
    let _ = intents(&mut view, &mut model);
    assert!(!shows(&view, text(UiText::RemoveRoute)), "closed");
}

/// A fourth `PeerId`, for a contact holding two routes beside the three.
const S: &str = "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e";

/// `name`, as a screen reader reads a drawn name.
fn spoken_name(name: &str) -> String {
    interweave_human_ui_model::cluster::spoken(&isolated(name), text(UiText::ReplacedCharacter))
        .into_owned()
}

/// Ada (c1) on P and Q, Bea (c2) on R and S, Cee (c3) on P: Ada's page
/// shown, and Move chosen in Q's route menu when `on_q`, else in P's. On
/// P, Cee is left out; on Q, nobody is.
fn picker(on_q: bool) -> (View, UiModel) {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(900.0, 2400.0));
    let mut model = UiModel::new();
    let bea = ContactView {
        routes: [R, S]
            .iter()
            .map(|p| RouteView {
                peer: peer(p),
                endpoint: human(),
                fingerprint: None,
            })
            .collect(),
        ..contact("c2", "Bea", R)
    };
    model.contacts_listed(vec![ada_on(&[P, Q]), bea, contact("c3", "Cee", P)]);
    view.render(&model);
    open_contact(&mut view, &mut model, "Ada");
    open_picker(&mut view, &mut model, on_q);
    (view, model)
}

/// Move chosen again in Q's route menu when `on_q`, else in P's.
fn open_picker(view: &mut View, model: &mut UiModel, on_q: bool) {
    let route = if on_q { Q } else { P };
    press(view, &route_menu_name(route));
    settle();
    press(view, text(UiText::MoveRoute));
    assert!(intents(view, model).is_empty(), "nothing asked");
    settle();
}

/// Escape on whatever Move's dialog shows: it ends.
fn end_move(view: &mut View, model: &mut UiModel) {
    key(view, slint::platform::Key::Escape);
    let _ = intents(view, model);
    settle();
    assert_eq!(model.move_dialog(), None);
}

/// Identities design section 10 and acceptance 18, cards section 9 item
/// 1: the picker opens with focus on its first row; `MoveRouteNoneSameDevice`
/// stands under its title when a contact was left out and is absent
/// otherwise; a row with two routes reads its title, then
/// `ContactRoutes`. Mutation: the first focus asked of the title.
#[test]
fn the_picker_opens_with_focus_on_its_first_row_and_its_note_above_the_rows() {
    let (mut view, mut model) = picker(false);
    let dialog = model.move_dialog().expect("the picker");
    assert_eq!(dialog.rows.len(), 1, "Bea alone: Cee holds P");
    assert!(shows(&view, text(UiText::MoveRoutePickerTitle)));
    assert!(shows(&view, text(UiText::MoveRouteNoneSameDevice)));
    let routes = fill(text(UiText::ContactRoutes), &[("n", "2")]);
    assert!(
        shows(&view, &format!("{}, {routes}", spoken_name("Bea"))),
        "the title, then ContactRoutes"
    );
    assert_eq!(focus(&view), "move-row:0");

    end_move(&mut view, &mut model);
    open_picker(&mut view, &mut model, true);
    assert_eq!(model.move_dialog().expect("shown").rows.len(), 2);
    assert!(!shows(&view, text(UiText::MoveRouteNoneSameDevice)));
    assert!(
        shows(&view, &spoken_name("Cee")),
        "one route: the title alone"
    );
    assert_eq!(focus(&view), "move-row:0");
}

/// Identities design section 10, the picker a snapshot taken as it
/// opens: a listed contact deleted, or its photo removed, while the
/// picker shows leaves its row drawn as it opened -- its photo still
/// shown -- and focus on it, and Escape still ends the dialog. Escape is
/// the check that keyboard focus stayed in the dialog: `focus_id` names
/// what the view asked for and still says `move-row:0` once the row's
/// focus is gone. Mutation (as run): each row's photo read live at every
/// render -- in each case alone, the row loses its photo and, the rows
/// set anew, Escape no longer ends the dialog.
#[test]
fn a_picker_row_keeps_its_photo_and_focus_when_the_contact_changes() {
    let bea = |with_photo: bool| ContactView {
        routes: [R, S]
            .iter()
            .map(|p| RouteView {
                peer: peer(p),
                endpoint: human(),
                fingerprint: None,
            })
            .collect(),
        photo: with_photo.then(photo),
        photo_at: with_photo.then_some(NOW),
        ..contact("c2", "Bea", R)
    };
    let row_has_photo = |view: &View| {
        view.window()
            .get_move_dialog()
            .rows
            .row_data(0)
            .expect("Bea's row")
            .has_photo
    };
    let (mut view, mut model) = picker(false);
    end_move(&mut view, &mut model);
    for deleted in [true, false] {
        model.contacts_listed(vec![ada_on(&[P, Q]), bea(true), contact("c3", "Cee", P)]);
        let _ = intents(&mut view, &mut model);
        settle();
        open_picker(&mut view, &mut model, false);
        assert_eq!(focus(&view), "move-row:0", "{deleted}: the setup");
        assert!(row_has_photo(&view), "{deleted}: the setup");
        let listed = if deleted {
            vec![ada_on(&[P, Q]), contact("c3", "Cee", P)]
        } else {
            vec![ada_on(&[P, Q]), bea(false), contact("c3", "Cee", P)]
        };
        model.contacts_listed(listed);
        let _ = intents(&mut view, &mut model);
        settle();
        assert_eq!(
            model.move_dialog().expect("still shown").rows.len(),
            1,
            "{deleted}"
        );
        assert_eq!(focus(&view), "move-row:0", "{deleted}: focus stays");
        assert!(row_has_photo(&view), "{deleted}: the photo it opened with");
        end_move(&mut view, &mut model);
    }
}

/// Identities design section 10: a row is chosen by a click, by Enter and
/// by Space, and choosing asks nothing of the facade: the confirmation
/// replaces the picker, focus on its Cancel, the full `PeerId` shown.
/// Mutation: the picker row's Space unhandled.
#[test]
fn a_row_is_chosen_by_click_enter_and_space_and_nothing_is_asked() {
    use slint::platform::Key;
    let (mut view, mut model) = picker(false);
    for how in 0..3 {
        if how > 0 {
            end_move(&mut view, &mut model);
            open_picker(&mut view, &mut model, false);
        }
        match how {
            0 => press(
                &view,
                &format!(
                    "{}, {}",
                    spoken_name("Bea"),
                    fill(text(UiText::ContactRoutes), &[("n", "2")])
                ),
            ),
            1 => key(&view, Key::Return),
            _ => key(&view, Key::Space),
        }
        assert!(
            intents(&mut view, &mut model).is_empty(),
            "{how}: nothing asked"
        );
        settle();
        let sentence = model
            .move_dialog()
            .and_then(|d| d.confirmation.as_ref())
            .map_or_else(
                || panic!("{how}: the confirmation"),
                |c| c.sentence.english(),
            );
        assert!(shows(&view, &sentence), "{how}");
        assert!(
            !shows(&view, text(UiText::MoveRoutePickerTitle)),
            "{how}: no picker"
        );
        assert!(shows(&view, P), "{how}: the full PeerId");
        assert_eq!(focus(&view), "move-cancel", "{how}");
    }
}

/// Identities design section 10 and F33: Cancel and Escape end the Move
/// in the picker and in the confirmation alike -- the confirmation's
/// Cancel shows no picker -- with focus on the route's menu button.
/// Mutation: the confirmation's Cancel taking the dialog back to the
/// picker (ui-model's own test holds it), and Escape in the picker not
/// handled.
#[test]
fn cancel_and_escape_end_the_move_with_focus_on_the_menu_button() {
    use slint::platform::Key;
    let (mut view, mut model) = picker(false);
    for (confirm, escape) in [(false, false), (false, true), (true, false), (true, true)] {
        if model.move_dialog().is_none() {
            open_picker(&mut view, &mut model, false);
        }
        if confirm {
            key(&view, Key::Return);
            let _ = intents(&mut view, &mut model);
            settle();
        }
        if escape {
            key(&view, Key::Escape);
        } else {
            let cancel = labelled(&view, text(UiText::Cancel));
            cancel
                .last()
                .expect("Cancel")
                .invoke_accessible_default_action();
            slint::platform::update_timers_and_animations();
        }
        assert!(intents(&mut view, &mut model).is_empty());
        settle();
        assert_eq!(model.move_dialog(), None, "{confirm} {escape}: ended");
        assert!(!shows(&view, text(UiText::MoveRoutePickerTitle)));
        assert_eq!(focus(&view), "route-menu:0", "{confirm} {escape}: F33");
    }
}

/// Contact-cards design section 6.3, identities design F20: Move raises
/// the confirmation's intent; once done, the moved-to contact's page
/// opens, focus on its title, and its Back goes to the Contacts list.
/// Mutation: the page's Back closing the card pages as before.
#[test]
fn move_done_opens_the_target_page_with_focus_on_its_title_and_back_to_the_list() {
    use slint::platform::Key;
    let (mut view, mut model) = picker(false);
    key(&view, Key::Return);
    let _ = intents(&mut view, &mut model);
    settle();
    let moved = labelled(&view, text(UiText::Move));
    moved
        .last()
        .expect("Move")
        .invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::MoveRoute {
            source: "c1".to_owned(),
            peer: peer(P),
            endpoint: human(),
            target: "c2".to_owned(),
            said_last: Some(false),
        }]
    );
    // As the facade answers: the Move, then the contacts read again.
    model.route_moved("c1".to_owned(), "c2", peer(P), human(), 1);
    let bea = ContactView {
        routes: [P, R, S]
            .iter()
            .map(|p| RouteView {
                peer: peer(p),
                endpoint: human(),
                fingerprint: None,
            })
            .collect(),
        ..contact("c2", "Bea", R)
    };
    model.contacts_listed(vec![ada_on(&[Q]), bea, contact("c3", "Cee", P)]);
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(model.move_dialog(), None, "closed");
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contact
    );
    assert_eq!(view.window().get_contact_title().as_str(), isolated("Bea"));
    assert_eq!(focus(&view), "cards-title", "F20");
    assert!(shows(
        &view,
        &fill(
            text(UiText::ConfirmRouteMoved),
            &[("other", &isolated("Bea"))]
        )
    ));
    key(&view, Key::Escape);
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contacts,
        "Back to the Contacts list"
    );
}

/// Identities design section 10: a Move whose confirmation no longer
/// holds closes the dialog and shows `MoveRouteNotMoved` with no Undo on
/// the contact page, focus as F33 gives it.
#[test]
fn not_moved_closes_the_dialog_and_shows_its_snackbar_with_no_undo() {
    use slint::platform::Key;
    let (mut view, mut model) = picker(false);
    key(&view, Key::Return);
    let _ = intents(&mut view, &mut model);
    settle();
    let moved = labelled(&view, text(UiText::Move));
    moved
        .last()
        .expect("Move")
        .invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    assert_eq!(intents(&mut view, &mut model).len(), 1);
    model.contacts_listed(vec![ada_on(&[P, Q]), contact("c3", "Cee", P)]);
    model.route_not_moved("c1", &peer(P), &human());
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(model.move_dialog(), None);
    assert!(shows(&view, text(UiText::MoveRouteNotMoved)));
    assert!(!shows(&view, text(UiText::Undo)), "nothing moved");
    assert_eq!(focus(&view), "route-menu:0", "F33: Remove keeps the menu");
}

/// Identities section 11, "Keys": a right-to-left window mirrors where
/// the controls stand and never their Tab order or reading order. A
/// contact's bar holds Back, the title and the overflow: Back at the
/// line's start and the overflow at its end, in that tree order in both
/// directions. Mutation: Back declared after the title under `root.rtl`
/// again.
#[test]
fn bar_tab_order_contact_page_is_the_same_right_to_left() {
    let walk = |rtl: bool| {
        let mut view = view();
        let mut model = UiModel::new();
        view.window().set_rtl(rtl);
        model.contacts_listed(vec![contact("c1", "Ada", P)]);
        view.render(&model);
        open_contact(&mut view, &mut model, "Ada");
        settle();
        let back = view.window().get_cards_back().to_string();
        let options = text(UiText::ContactOptions);
        let order = common::reading_order(view.window(), &[&back, options]);
        let walk = common::tab_walk(view.window().window(), || focus(&view), settle, 6);
        (walk, order, back)
    };
    let ((ltr, ltr_order, back), (rtl, rtl_order, _)) = (walk(false), walk(true));
    common::assert_tab_order_unmirrored(
        &ltr,
        &rtl,
        &["close-cards", "cards-title", "contact-options"],
    );
    assert_eq!(rtl_order, ltr_order, "the reading order, right to left");
    assert_eq!(ltr_order, [back.as_str(), text(UiText::ContactOptions)]);
    // The snackbar wait ranks by this walk, right to left too.
    common::assert_ranking_follows(
        interweave_human_ui_slint::rank_probe::Page::Contact,
        &rtl,
        &["close-cards", "cards-title", "contact-options"],
    );
}

/// The identity whose card the offer's sheet shares: named, its key
/// ready.
fn sharer() -> IdentityView {
    ada(
        false,
        interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
    )
}

/// The empty conversation's offer, as `key`'s title fills it.
fn offer_text(model: &UiModel, key: &ConversationKey) -> String {
    fill(
        text(UiText::ShareCardOffer),
        &[("title", &model.drawn_title(key))],
    )
}

/// The offer's Share a card: the one button of that label, the overflow
/// menu closed.
fn offer_buttons(view: &View) -> Vec<ElementHandle> {
    labelled(view, text(UiText::ShareCard))
        .into_iter()
        .filter(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Button))
        .collect()
}

/// Put focus on the control `target` names, as a root's request does.
fn focus_on(view: &View, target: &str) {
    let window = view.window();
    window.set_focus_target(target.into());
    window.set_focus_seq(window.get_focus_seq().wrapping_add(1));
    settle();
}

/// The empty conversation with P shown, Tab pressed from its header title
/// to the offer's Share a card, which then holds keyboard focus.
fn tabbed_to_the_offer(view: &mut View, model: &mut UiModel) {
    let _ = shown(view, model, P);
    settle();
    focus_on(view, "h");
    for _ in 0..4 {
        if view.window().get_focus_id() == "share-offer" {
            break;
        }
        key(view, slint::platform::Key::Tab);
        settle();
    }
    assert_eq!(
        view.window().get_focus_id(),
        "share-offer",
        "Tab reaches it"
    );
}

/// Focus is on the conversation's header title, and not in the composer's
/// field (contact-cards section 9 item 1: "the on-screen keyboard
/// closed"), nor on a message row.
fn on_the_title(view: &View, case: &str) {
    settle();
    // The composer's field reports "composer" as it gains focus, so a
    // focus that reached it after the title would read so here.
    assert_eq!(view.window().get_focus_id(), "header-title", "{case}");
}

/// Contact-cards section 5.3, "The offer in an empty conversation": an
/// empty direct conversation shows `ShareCardOffer` with its title, and
/// Share a card under it, centred where the empty list is; the button
/// opens the share sheet and sends nothing. A channel shows no offer,
/// and the first item takes it away. Mutations: the offer drawn for a
/// channel; its button not opening the sheet; the button at the line's
/// start.
#[test]
fn the_offer_is_drawn_centred_in_an_empty_direct_conversation_and_opens_the_sheet() {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(900.0, 700.0));
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    let _ = shown(&mut view, &mut model, P);
    settle();
    let line = offer_text(&model, &direct(P));
    let drawn = labelled(&view, &line);
    assert_eq!(drawn.len(), 1, "the offer's line once");
    let buttons = offer_buttons(&view);
    assert_eq!(buttons.len(), 1, "Share a card, the menu closed");
    // Centred: the line's middle and the button's are one, and both are
    // down in the empty list, between the header and the composer.
    let middle = |e: &ElementHandle| e.absolute_position().x + e.size().width / 2.0;
    let composer = ElementHandle::find_by_element_id(view.window(), "AppWindow::composer-box")
        .next()
        .expect("the composer");
    let (line_mid, button_mid) = (middle(&drawn[0]), middle(&buttons[0]));
    assert!(
        (line_mid - button_mid).abs() < 1.0,
        "the line's middle at {line_mid}, the button's at {button_mid}"
    );
    let composer_mid = middle(&composer);
    assert!(
        (line_mid - composer_mid).abs() < 40.0,
        "in the pane's middle: {line_mid} against the composer's {composer_mid}"
    );
    let line_top = drawn[0].absolute_position().y;
    assert!(
        line_top > 200.0 && line_top < composer.absolute_position().y,
        "down in the empty list, not at its top: {line_top}"
    );
    // A press of the pointer, as a person's mouse press makes it.
    common::tap(view.window().window(), &buttons[0]);
    slint::platform::update_timers_and_animations();
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "opening the sheet sends nothing"
    );
    assert!(view.window().get_share_open(), "the share sheet opens");
    let title = model.drawn_title(&direct(P));
    assert!(shows(
        &view,
        &fill(text(UiText::ShareCardTitle), &[("title", &title)])
    ));
    press(&view, text(UiText::Cancel));
    let _ = intents(&mut view, &mut model);

    let room = ConversationKey::Channel(ChannelId::parse("room").expect("a channel"));
    view.select(room);
    let _ = intents(&mut view, &mut model);
    assert_eq!(view.window().get_share_offer(), "", "never in a channel");

    view.select(direct(P));
    let _ = intents(&mut view, &mut model);
    assert!(shows(&view, &line), "control: back in P, the offer");
    model.received(message(2, "hello", NOW));
    let _ = intents(&mut view, &mut model);
    assert!(!shows(&view, &line), "gone with the first item");
    assert!(offer_buttons(&view).is_empty(), "its button with it");
}

/// Section 5.3 and section 9 item 1: the offer takes no focus as the
/// conversation opens, and Tab reaches Share a card after the header and
/// before the composer; its focus ring covers nothing and is not cut.
/// Mutations: the button given `focus-wanted: true`; the spacing under
/// the line below the ring's reach. Not one: the offer declared before
/// the list -- the empty list holds no control, so the walk is the same,
/// and that mutation passed every ui-slint test, the pointer tap on the
/// button in
/// `the_offer_is_drawn_centred_in_an_empty_direct_conversation_and_opens_the_sheet`
/// included (#927 F8, 2026-12-16).
#[test]
fn the_offer_takes_no_focus_on_open_and_tab_reaches_it_between_header_and_composer() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    let _ = shown(&mut view, &mut model, P);
    settle();
    assert_ne!(
        view.window().get_focus_id(),
        "share-offer",
        "no focus on open"
    );
    focus_on(&view, "h");
    let mut walk = Vec::new();
    for _ in 0..3 {
        key(&view, slint::platform::Key::Tab);
        settle();
        walk.push(view.window().get_focus_id().to_string());
    }
    assert_eq!(walk, ["more-options", "share-offer", "composer"]);
    focus_on(&view, "h");
    let checked = tab_each_ring_covers_nothing(&view, 3);
    assert!(checked.contains("share-offer"), "{checked:?}");
}

/// Section 5.3 and section 9 item 1, "the offer's Share a card has focus
/// and the offer goes": the counterparty's message arrives while the
/// button holds focus, and focus goes to the header title -- not the
/// composer, not the new row. Mutation: the focus rule in `render_share`
/// removed (focus is left on the gone button).
#[test]
fn focus_on_the_offer_goes_to_the_title_when_an_item_comes() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    tabbed_to_the_offer(&mut view, &mut model);
    model.received(message(2, "hello", NOW));
    let _ = intents(&mut view, &mut model);
    assert!(offer_buttons(&view).is_empty(), "the offer went");
    on_the_title(&view, "a message arrived");
}

/// Section 5.3 (contact-cards at 6308ef978): an Undo that
/// brings an item back takes the offer away as an arrival does, and
/// focus on its button goes to the header title. Mutation: the focus rule
/// in `render_share` removed.
#[test]
fn focus_on_the_offer_goes_to_the_title_when_an_undo_brings_an_item_back() {
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    model.received(message(2, "hello", NOW));
    let _ = shown(&mut view, &mut model, P);
    let item = model.messages(&direct(P))[0].key;
    model.hide(item);
    let _ = intents(&mut view, &mut model);
    let line = offer_text(&model, &direct(P));
    assert!(
        shows(&view, &line),
        "hidden: the conversation shows no item"
    );
    tabbed_to_the_offer(&mut view, &mut model);
    let id = model.snackbar().expect("Hide's snackbar").id;
    let _ = model.undo(id);
    let _ = intents(&mut view, &mut model);
    assert!(offer_buttons(&view).is_empty(), "the Undo brought it back");
    on_the_title(&view, "an Undo brought the item back");
}

/// Section 5.3 and section 9 item 1 (contact-cards at 6308ef978), the
/// sheet closed without Share, in any way: opened from the offer, Cancel
/// and Escape each return focus to the offer's Share a card while the
/// offer still shows; when an item arrived while the sheet was up, so the
/// offer disappeared, each puts focus on the header title, never the
/// composer. Back and a press on the scrim call the same `close-share`
/// in app.slint, the one rule for every close. Share from the offer puts
/// focus on the header title too. Mutations: `close-share` bumping the
/// overflow's sequence alone (focus on More options); the offer's
/// presence not asked (focus left on the gone button).
#[test]
fn the_sheet_closed_without_share_returns_to_the_offer_or_the_title() {
    use slint::platform::Key;
    /// One way the sheet closes without Share.
    type Close = fn(&View);
    let closes: [(&str, Close); 2] = [
        ("Cancel", |view| press(view, text(UiText::Cancel))),
        ("Escape", |view| key(view, Key::Escape)),
    ];
    for (n, (how, close)) in (2_i64..).zip(closes) {
        let mut view = self::view();
        let mut model = UiModel::new();
        model.identity_shown(sharer());
        tabbed_to_the_offer(&mut view, &mut model);
        key(&view, Key::Return);
        settle();
        assert!(
            view.window().get_share_open(),
            "{how}: opened from the offer"
        );
        close(&view);
        let _ = intents(&mut view, &mut model);
        settle();
        assert!(!view.window().get_share_open(), "{how}: closed");
        assert_eq!(
            view.window().get_focus_id(),
            "share-offer",
            "{how}, the offer still shown: its button"
        );

        // Again, an item arriving under the sheet.
        key(&view, Key::Return);
        settle();
        assert!(
            view.window().get_share_open(),
            "{how}: the sheet is up again"
        );
        model.received(message(n, "hello", NOW));
        let _ = intents(&mut view, &mut model);
        assert!(view.window().get_share_open(), "{how}: the sheet stays up");
        assert_eq!(view.window().get_share_offer(), "", "{how}: the offer went");
        close(&view);
        let _ = intents(&mut view, &mut model);
        assert!(!view.window().get_share_open(), "{how}: closed again");
        on_the_title(&view, how);
    }

    // Share from the offer: the new row replaces the button.
    let mut view = self::view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    tabbed_to_the_offer(&mut view, &mut model);
    key(&view, Key::Return);
    settle();
    press(&view, text(UiText::ShareCardAction));
    assert_eq!(
        intents(&mut view, &mut model),
        vec![Intent::ShareCard(direct(P))]
    );
    share_ends(&mut view, &mut model, true);
    on_the_title(&view, "after Share");
}

/// Section 5.3 and section 9 item 1 across the card page (#927 F6): a
/// sheet the offer opened while the key cannot be used, left by Open your
/// card and shown again by the card page's Back, closes without Share --
/// Cancel or Escape -- to the offer's Share a card, as its first showing
/// would; not to More options, which the sheet shown again would close to
/// were its origin lost on the way. Mutation (as run): `return_from_cards`
/// not setting `share-from-offer` -- fails on "more-options".
#[test]
fn a_sheet_the_offer_opened_closes_to_it_after_the_card_page() {
    use interweave_human_ui_model::KeyProblem;
    use slint::platform::Key;
    /// One way the sheet closes without Share.
    type Close = fn(&View);
    let closes: [(&str, Close); 2] = [
        ("Cancel", |view| press(view, text(UiText::Cancel))),
        ("Escape", |view| key(view, Key::Escape)),
    ];
    for (how, close) in closes {
        let mut view = self::view();
        view.window()
            .window()
            .set_size(slint::PhysicalSize::new(900, 1400));
        let mut model = UiModel::new();
        model.identity_shown(keyless(KeyProblem::Damaged));
        tabbed_to_the_offer(&mut view, &mut model);
        key(&view, Key::Return);
        settle();
        assert!(
            view.window().get_share_open(),
            "{how}: opened from the offer"
        );
        press(&view, text(UiText::KeyOpenCard));
        let _ = intents(&mut view, &mut model);
        settle();
        assert_eq!(
            view.window().get_cards_page(),
            interweave_human_ui_slint::CardsPage::OwnCard,
            "{how}: control: the card page, from the sheet"
        );
        press(&view, text(UiText::BackToConversations));
        let _ = intents(&mut view, &mut model);
        settle();
        assert!(
            view.window().get_share_open(),
            "{how}: control: back to the sheet"
        );
        close(&view);
        let _ = intents(&mut view, &mut model);
        settle();
        assert!(!view.window().get_share_open(), "{how}: closed");
        assert_eq!(
            view.window().get_focus_id(),
            "share-offer",
            "{how}: the offer still shown: its button"
        );
    }
}

/// #927 F6's related risk: the sheet's origin goes with every close, so
/// no sheet opened later inherits it -- the sheet closed from Rust
/// (`render_share`, as the conversation shown stops offering Share) as
/// much as by Cancel in app.slint. The overflow's Share sets the origin
/// itself; a sheet Rust opens again (`return_from_cards`,
/// `share_after_select`) sets it too, so what this pins is the reset on
/// the close. Mutation (as run): `render_share` closing the sheet without
/// clearing `share-from-offer` -- fails on "closed from Rust".
#[test]
fn a_sheet_closed_from_rust_leaves_no_origin_to_the_next() {
    use slint::platform::Key;
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    tabbed_to_the_offer(&mut view, &mut model);
    key(&view, Key::Return);
    settle();
    assert!(view.window().get_share_open(), "opened from the offer");
    assert!(view.window().get_share_from_offer(), "control: its origin");
    press(&view, text(UiText::Cancel));
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(!view.window().get_share_from_offer(), "closed by Cancel");

    key(&view, Key::Return);
    settle();
    assert!(view.window().get_share_from_offer(), "control: open again");
    let room = ConversationKey::Channel(ChannelId::parse("room").expect("a channel"));
    view.select(room);
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(
        !view.window().get_share_open(),
        "control: closed from Rust in a channel"
    );
    assert!(!view.window().get_share_from_offer(), "closed from Rust");
}

/// An identity whose card the person never saved: the route label the
/// store made it with, its own `EndpointId` string, and the saved mark
/// unset (contact-cards section 5.3, "No name yet").
fn nameless() -> IdentityView {
    let mut view = sharer();
    human().as_str().clone_into(&mut view.given);
    view.name.clone_from(&view.given);
    view.person_saved = false;
    view
}

/// [`nameless`] once the person saved it with the label kept as the name:
/// the label's text, the saved mark set.
fn label_saved() -> IdentityView {
    IdentityView {
        person_saved: true,
        ..nameless()
    }
}

/// The sheet opened from the overflow of the conversation with P, its
/// first focus taken.
fn sheet_from_the_overflow(view: &mut View, model: &mut UiModel) {
    let _ = shown(view, model, P);
    press(view, text(UiText::MoreOptions));
    press_overflow_share(view);
    assert!(
        intents(view, model).is_empty(),
        "opening the sheet sends nothing"
    );
    settle();
    assert!(view.window().get_share_open(), "the sheet is up");
}

/// Contact-cards section 5.3, every form of the sheet drawn: its texts,
/// its controls, what its primary sends and where focus opens -- Cancel
/// whenever the primary would send or none is offered, Add your name
/// when the card has no name. Edit your card stands in every form with a
/// name, and never in "no name yet", where it would open the page Add
/// your name opens. Over the limit the preview draws the initials, never
/// "With your photo", and says the photo cannot go. The note stands only
/// while the primary sends the card, saying whether the photo goes
/// (`ShareCardNote`) or not (`ShareCardNoteNoPhoto`). "No name yet" is
/// the card's saved mark, never its text: the route label saved as the
/// name draws the preview and Share, focus on Cancel (section 9's "a
/// card saved" row, the label left as the name). Mutations (as run):
/// `share_form` asking the name's text (`given == endpoint`, no surname)
/// in place of the mark -- fails on "the label saved as the name";
/// `render_share` drawing Share for `WithoutPhoto` -- fails on its
/// primary; the sheet's opening putting focus on Cancel in "no name
/// yet" -- fails there; Edit your card drawn in "no name yet" -- fails
/// there; `share-photo-goes` set from the card alone -- fails on "the
/// initials, not the photo"; the note set whatever the primary -- fails
/// on "nothing fits: no `ShareCardNoteNoPhoto`"; `ShareCardNote` whether or
/// not the photo goes -- fails on the card with no photo.
#[test]
fn every_share_sheet_form_draws_its_controls_and_opens_its_focus() {
    use interweave_human_ui_model::{CardFit, OwnKey};
    struct Form {
        name: &'static str,
        identity: IdentityView,
        fit: Option<CardFit>,
        shown: &'static [UiText],
        absent: &'static [UiText],
        focus: &'static str,
        sends: Option<Intent>,
    }
    let ready = || OwnKey::Ready {
        fingerprint: "0123456789abcdef".to_owned(),
    };
    let forms = [
        Form {
            name: "fits, with its photo",
            identity: ada(true, ready()),
            fit: Some(CardFit::Fits),
            shown: &[
                UiText::Cancel,
                UiText::EditCard,
                UiText::ShareCardAction,
                UiText::ShareCardWithPhoto,
                UiText::ShareCardNote,
            ],
            absent: &[
                UiText::CreateCard,
                UiText::ShareCardNoName,
                UiText::ShareCardNoPhoto,
                UiText::ShareCardWithoutPhoto,
                UiText::ShareCardTooLarge,
                UiText::ShareCardNoteNoPhoto,
            ],
            focus: "share-cancel",
            sends: Some(Intent::ShareCard(direct(P))),
        },
        Form {
            name: "fit not measured yet, no photo on the card",
            identity: sharer(),
            fit: None,
            shown: &[
                UiText::Cancel,
                UiText::EditCard,
                UiText::ShareCardAction,
                UiText::ShareCardNoteNoPhoto,
            ],
            absent: &[
                UiText::ShareCardNoPhoto,
                UiText::ShareCardTooLarge,
                UiText::ShareCardNote,
            ],
            focus: "share-cancel",
            sends: Some(Intent::ShareCard(direct(P))),
        },
        Form {
            name: "over the limit with the photo",
            identity: ada(true, ready()),
            fit: Some(CardFit::WithoutPhoto),
            shown: &[
                UiText::Cancel,
                UiText::EditCard,
                UiText::ShareCardWithoutPhoto,
                UiText::ShareCardNoPhoto,
                UiText::ShareCardNoteNoPhoto,
            ],
            absent: &[
                UiText::ShareCardAction,
                UiText::ShareCardWithPhoto,
                UiText::ShareCardTooLarge,
                UiText::CreateCard,
                UiText::ShareCardNote,
            ],
            focus: "share-cancel",
            sends: Some(Intent::ShareCardWithoutPhoto(direct(P))),
        },
        Form {
            name: "nothing fits",
            identity: ada(true, ready()),
            fit: Some(CardFit::TooLarge),
            shown: &[UiText::Cancel, UiText::EditCard, UiText::ShareCardTooLarge],
            absent: &[
                UiText::ShareCardAction,
                UiText::ShareCardWithoutPhoto,
                UiText::ShareCardWithPhoto,
                UiText::ShareCardNoPhoto,
                UiText::CreateCard,
                UiText::ShareCardNote,
                UiText::ShareCardNoteNoPhoto,
            ],
            focus: "share-cancel",
            sends: None,
        },
        Form {
            name: "no name yet",
            identity: nameless(),
            fit: Some(CardFit::Fits),
            shown: &[UiText::Cancel, UiText::CreateCard, UiText::ShareCardNoName],
            absent: &[
                UiText::EditCard,
                UiText::ShareCardAction,
                UiText::ShareCardWithoutPhoto,
                UiText::ShareCardNoPhoto,
                UiText::ShareCardTooLarge,
                UiText::ShareCardNote,
                UiText::ShareCardNoteNoPhoto,
            ],
            focus: "share-create",
            sends: None,
        },
        Form {
            name: "the label saved as the name",
            identity: label_saved(),
            fit: Some(CardFit::Fits),
            shown: &[
                UiText::Cancel,
                UiText::EditCard,
                UiText::ShareCardAction,
                UiText::ShareCardNoteNoPhoto,
            ],
            absent: &[
                UiText::CreateCard,
                UiText::ShareCardNoName,
                UiText::ShareCardTooLarge,
            ],
            focus: "share-cancel",
            sends: Some(Intent::ShareCard(direct(P))),
        },
    ];
    for form in forms {
        let name = form.name;
        let mut view = view();
        view.window()
            .window()
            .set_size(slint::PhysicalSize::new(900, 1600));
        let mut model = UiModel::new();
        let photo_held = form.identity.has_photo;
        model.identity_shown(form.identity);
        if let Some(fit) = form.fit {
            model.card_fit_told(fit);
        }
        sheet_from_the_overflow(&mut view, &mut model);
        for t in form.shown {
            assert!(shows(&view, text(*t)), "{name}: {t:?} shown");
        }
        for t in form.absent {
            assert!(!shows(&view, text(*t)), "{name}: no {t:?}");
        }
        assert_eq!(view.window().get_focus_id(), form.focus, "{name}: focus");
        if photo_held {
            assert_eq!(
                view.window().get_share_photo_goes(),
                form.fit == Some(CardFit::Fits),
                "{name}: the initials, not the photo, when it cannot go"
            );
        }
        if let Some(sends) = form.sends {
            let primary = if matches!(sends, Intent::ShareCardWithoutPhoto(_)) {
                UiText::ShareCardWithoutPhoto
            } else {
                UiText::ShareCardAction
            };
            press(&view, text(primary));
            assert_eq!(intents(&mut view, &mut model), vec![sends], "{name}");
        }
    }
}

/// Section 9 item 1's row "the share sheet opens", in a window: opened
/// from the overflow by Enter, a second Enter lands on Cancel and the
/// sheet closes with nothing sent; opened again, Tab goes to Edit your
/// card, then to Share -- the order Cancel, Edit your card, Share; and for
/// a card with no name, the sheet opens on Add your name. Mutations (as
/// run): Edit your card after Share in the sheet -- fails on the first
/// Tab; the opening focus on Share (a focus request on it) -- fails on
/// the opening focus.
#[test]
fn the_sheet_opens_on_cancel_and_tabs_cancel_edit_then_share() {
    use slint::platform::Key;
    let mut view = view();
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    sheet_from_the_overflow(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id(), "share-cancel");
    key(&view, Key::Return);
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "Enter closes: nothing sent"
    );
    settle();
    assert!(!view.window().get_share_open(), "Enter closes");
    press(&view, text(UiText::MoreOptions));
    press_overflow_share(&view);
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(view.window().get_focus_id(), "share-cancel");
    key(&view, Key::Tab);
    settle();
    assert_eq!(view.window().get_focus_id(), "share-edit", "first Tab");
    key(&view, Key::Tab);
    settle();
    assert_eq!(view.window().get_focus_id(), "share-confirm", "second Tab");
    assert!(
        intents(&mut view, &mut model).is_empty(),
        "focus on Share sends nothing"
    );

    let mut view = self::view();
    let mut model = UiModel::new();
    model.identity_shown(nameless());
    sheet_from_the_overflow(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id(), "share-create", "no name");
}

/// Contact-cards sections 5.2, 5.3 and section 9 ("a card saved"): Edit
/// your card opens the identity's card page; its Back and its valid Save
/// each return to the sheet, focus on Edit your card, the sheet keeping
/// its origin -- opened from the offer, its Cancel still closes to the
/// offer's Share a card (#927 F6) -- and the Save writing the card. No
/// return puts focus on Share. Mutations (as run): `save_own` not
/// returning to the sheet (`return_from_cards` dropped there) -- fails
/// on "after Save: the sheet"; `return_from_cards` not setting
/// `share-focus-back` -- fails on "after Back: Edit your card".
#[test]
fn edit_your_card_returns_to_the_sheet_on_back_and_on_save() {
    use slint::platform::Key;
    for from_offer in [false, true] {
        let mut view = view();
        view.window()
            .window()
            .set_size(slint::PhysicalSize::new(900, 1600));
        let mut model = UiModel::new();
        model.identity_shown(sharer());
        if from_offer {
            tabbed_to_the_offer(&mut view, &mut model);
            key(&view, Key::Return);
            settle();
        } else {
            sheet_from_the_overflow(&mut view, &mut model);
        }
        let case = if from_offer { "offer" } else { "overflow" };
        press(&view, text(UiText::EditCard));
        let _ = intents(&mut view, &mut model);
        settle();
        assert_eq!(
            view.window().get_cards_page(),
            interweave_human_ui_slint::CardsPage::OwnCard,
            "{case}: the card page"
        );
        assert!(
            !view.window().get_share_open(),
            "{case}: in the sheet's place"
        );
        press(&view, text(UiText::BackToConversations));
        let _ = intents(&mut view, &mut model);
        settle();
        assert!(
            view.window().get_share_open(),
            "{case}: after Back: the sheet"
        );
        assert_eq!(
            view.window().get_focus_id(),
            "share-edit",
            "{case}: after Back: Edit your card"
        );
        assert_eq!(view.window().get_share_from_offer(), from_offer, "{case}");

        press(&view, text(UiText::EditCard));
        let _ = intents(&mut view, &mut model);
        settle();
        view.window().set_own_given("Grace".into());
        press(&view, text(UiText::Save));
        let raised = intents(&mut view, &mut model);
        assert!(
            raised
                .iter()
                .any(|i| matches!(i, Intent::SetOwnCard { name, .. } if name == "Grace")),
            "{case}: the Save writes: {raised:?}"
        );
        settle();
        assert!(
            !view.window().get_share_open(),
            "{case}: not before it is written"
        );
        save_ends(&mut view, &mut model, OwnSaveEnd::Written);
        assert!(
            view.window().get_share_open(),
            "{case}: after Save: the sheet"
        );
        assert_eq!(
            view.window().get_focus_id(),
            "share-edit",
            "{case}: after Save: Edit your card"
        );
        press(&view, text(UiText::Cancel));
        let _ = intents(&mut view, &mut model);
        settle();
        assert!(!view.window().get_share_open(), "{case}: closed");
        if from_offer {
            assert_eq!(
                view.window().get_focus_id(),
                "share-offer",
                "{case}: Cancel closes to the offer"
            );
        } else {
            assert_ne!(
                view.window().get_focus_id(),
                "share-offer",
                "{case}: never the offer"
            );
        }
    }
}

/// Identity-key section 4.3 and its focus row "Back from 4.1 to the sheet,
/// Try again opened the key", with contact-cards 5.2's rule for a sheet
/// control no longer shown: back on the sheet once the key opened, Open
/// your card is gone, and the sheet shows the state cards 5.3 gives the
/// card, focus where the sheet would open in it -- Cancel when the card
/// can be shared, never Share; Add your name when the card has no name
/// either. Mutation (as run): the sheet's opening taking the opener
/// whether or not it is still drawn (`share.drawn` dropped from the
/// check) -- fails on "named: share-cancel".
#[test]
fn back_on_the_sheet_after_try_again_opened_the_key_focuses_by_the_opening_rule() {
    use interweave_human_ui_model::KeyProblem;
    for (case, opened, focus, shown) in [
        ("named", sharer(), "share-cancel", UiText::ShareCardAction),
        ("no name", nameless(), "share-create", UiText::CreateCard),
    ] {
        let mut view = view();
        view.window()
            .window()
            .set_size(slint::PhysicalSize::new(900, 1600));
        let mut model = UiModel::new();
        let mut keyless = opened.clone();
        keyless.key = interweave_human_ui_model::OwnKey::Unusable(KeyProblem::NotNow);
        model.identity_shown(keyless);
        sheet_from_the_overflow(&mut view, &mut model);
        assert_eq!(
            view.window().get_focus_id(),
            "share-open-card",
            "{case}: control"
        );
        press(&view, text(UiText::KeyOpenCard));
        let _ = intents(&mut view, &mut model);
        settle();
        // Try again opened the key: the page is told the identity anew.
        model.identity_shown(opened);
        view.render(&model);
        press(&view, text(UiText::BackToConversations));
        let _ = intents(&mut view, &mut model);
        settle();
        assert!(view.window().get_share_open(), "{case}: back on the sheet");
        assert!(shows(&view, text(shown)), "{case}: its state now");
        assert_eq!(view.window().get_focus_id(), focus, "{case}: {focus}");
    }
}

/// Contact-cards section 5.3, "No name yet": Add your name opens the
/// card page; its Back returns to the sheet unchanged, focus on Add your
/// name; its Save returns to the sheet, which shows the preview once the
/// card is named, focus on Cancel -- Add your name gone with the form it
/// stood in, and Share, which the name brings, never focused. Mutations
/// (as run): `return_from_cards` keeping Add your name as the focus after
/// its Save -- fails on "after Save, before the answer: Cancel"; the
/// page's Back not returning to the sheet -- fails on "after Back".
#[test]
fn add_your_name_returns_to_the_sheet_on_back_and_on_save() {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::PhysicalSize::new(900, 1600));
    let mut model = UiModel::new();
    model.identity_shown(nameless());
    sheet_from_the_overflow(&mut view, &mut model);
    assert_eq!(view.window().get_focus_id(), "share-create");
    press(&view, text(UiText::CreateCard));
    let _ = intents(&mut view, &mut model);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::OwnCard,
        "the card page"
    );
    press(&view, text(UiText::BackToConversations));
    let _ = intents(&mut view, &mut model);
    settle();
    assert!(view.window().get_share_open(), "after Back");
    assert!(shows(&view, text(UiText::ShareCardNoName)), "unchanged");
    assert_eq!(
        view.window().get_focus_id(),
        "share-create",
        "after Back: Add your name"
    );

    press(&view, text(UiText::CreateCard));
    let _ = intents(&mut view, &mut model);
    settle();
    view.window().set_own_given("Ada".into());
    press(&view, text(UiText::Save));
    let raised = intents(&mut view, &mut model);
    assert!(
        raised
            .iter()
            .any(|i| matches!(i, Intent::SetOwnCard { name, .. } if name == "Ada")),
        "the Save writes: {raised:?}"
    );
    settle();
    assert!(!view.window().get_share_open(), "not before it is written");
    // The facade's answer: the card as written, then the Save's ending
    // (app-core's `own_saves_due` tells Done after the card).
    model.identity_shown(sharer());
    save_ends(&mut view, &mut model, OwnSaveEnd::Written);
    assert!(view.window().get_share_open(), "after Save: the sheet");
    assert!(shows(&view, &isolated("Ada")), "the preview filled");
    assert!(shows(&view, text(UiText::ShareCardAction)));
    assert_eq!(
        view.window().get_focus_id(),
        "share-cancel",
        "after Save: Cancel"
    );
}

/// Contact-cards section 5.3 on a phone: a 360 x 740 window at 200 %
/// text, every form of the sheet, left to right and right to left. The
/// sheet is never taller than the window: what does not fit scrolls.
/// Every control is reached by Tab, in the order key folder, Cancel,
/// Edit your card or Open your card or Add your name, the primary, and
/// each one focused lies inside the sheet, its ring whole and uncut, the
/// sheet inside the window; scrolled to its end the last action is
/// shown, and to its start the title. The actions stand one a line, the
/// column's full width: three labels cannot sit side by side there. The
/// preview's heading, "What {title} will see", under a contact's long
/// name with a word longer than the line, wraps inside the column --
/// taller than two of its own lines under a short title -- never
/// clipped at the sheet's edge. Mutations (as run): the sheet's height
/// uncapped (`min(..., root.height - 48px)` dropped) -- fails on "the
/// sheet inside the window"; no reveal on focus (the toolkit's own
/// scroll alone) -- fails on "share-confirm's ring whole inside the
/// scroll"; the scroll's `content-width` left to the toolkit -- fails
/// on "the heading inside the column"; the actions back on one line
/// (`HorizontalLayout`) -- fails on "one a line"; the heading's `wrap`
/// dropped -- fails on "the heading wraps, not clipped". The
/// `min-width: 0px` of the
/// sheet's other wrapped Texts added passes: the scroll's width is
/// set, so the long word does not widen it. Each form is drawn again
/// with the line a Share that sent nothing leaves, a stop before Cancel
/// in every form (section 5.3); mutation (as run): the line drawn only
/// in the named forms -- fails on the key's form.
#[test]
fn every_share_sheet_form_fits_a_phone_with_large_text() {
    use interweave_human_ui_model::{CardFit, KeyProblem, OwnKey};
    let ready = || OwnKey::Ready {
        fingerprint: "0123456789abcdef".to_owned(),
    };
    let keyed = IdentityView {
        has_photo: true,
        ..keyless(KeyProblem::DirUnsafe {
            folder: "/home/ada/.local/state/interweave/default/identity-keys".to_owned(),
        })
    };
    // Each form: its identity, its fit, and the sheet's controls in Tab
    // order with what each is labelled.
    let forms: [SheetForm; 7] = [
        (
            "fits",
            false,
            ada(true, ready()),
            CardFit::Fits,
            vec![
                ("share-cancel", text(UiText::Cancel)),
                ("share-edit", text(UiText::EditCard)),
                ("share-confirm", text(UiText::ShareCardAction)),
            ],
        ),
        (
            "fits",
            true,
            ada(true, ready()),
            CardFit::Fits,
            vec![
                ("share-cancel", text(UiText::Cancel)),
                ("share-edit", text(UiText::EditCard)),
                ("share-confirm", text(UiText::ShareCardAction)),
            ],
        ),
        (
            "without the photo",
            false,
            ada(true, ready()),
            CardFit::WithoutPhoto,
            vec![
                ("share-cancel", text(UiText::Cancel)),
                ("share-edit", text(UiText::EditCard)),
                ("share-confirm", text(UiText::ShareCardWithoutPhoto)),
            ],
        ),
        (
            "without the photo",
            true,
            ada(true, ready()),
            CardFit::WithoutPhoto,
            vec![
                ("share-cancel", text(UiText::Cancel)),
                ("share-edit", text(UiText::EditCard)),
                ("share-confirm", text(UiText::ShareCardWithoutPhoto)),
            ],
        ),
        (
            "nothing fits",
            false,
            ada(true, ready()),
            CardFit::TooLarge,
            vec![
                ("share-cancel", text(UiText::Cancel)),
                ("share-edit", text(UiText::EditCard)),
            ],
        ),
        (
            "no name yet",
            false,
            nameless(),
            CardFit::Fits,
            vec![
                ("share-cancel", text(UiText::Cancel)),
                ("share-create", text(UiText::CreateCard)),
            ],
        ),
        (
            "the key cannot be used",
            false,
            keyed,
            CardFit::Fits,
            vec![
                ("share-key-path", ""),
                ("share-cancel", text(UiText::Cancel)),
                ("share-open-card", text(UiText::KeyOpenCard)),
            ],
        ),
    ];
    for form in forms {
        the_sheet_fits_a_phone(form);
    }
}

/// A form of the share sheet: its name, its direction, the identity and
/// fit it is drawn for, and its controls in Tab order with what each is
/// labelled ("" for the key's folder, which a field shows).
type SheetForm = (
    &'static str,
    bool,
    IdentityView,
    interweave_human_ui_model::CardFit,
    Vec<(&'static str, &'static str)>,
);

/// The share sheet's scroll.
fn share_flick(view: &View) -> ElementHandle {
    ElementHandle::find_by_element_id(view.window(), "AppWindow::share-flick")
        .next()
        .expect("the sheet's scroll")
}

/// [`every_share_sheet_form_fits_a_phone_with_large_text`] for one form.
fn the_sheet_fits_a_phone((name, rtl, identity, fit, controls): SheetForm) {
    use slint::platform::Key;
    let flick = share_flick;
    let (width, height) = (360.0_f32, 740.0_f32);
    let long = "Adalovelacebyronkingnoelmilbankeoftheroyalsocietyofmathematicians Lovelace";
    // Each form again after a Share that sent nothing: its line above the
    // actions, in every form, a stop of its own before Cancel (section 5.3).
    for line in [false, true] {
        let case = format!("{name}, rtl {rtl}, line {line}");
        let mut controls = controls.clone();
        let mut view = view();
        i_slint_core::window::WindowInner::from_pub(view.window().window())
            .context()
            .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(28.0)));
        view.window()
            .window()
            .set_size(slint::LogicalSize::new(width, height));
        view.window().set_rtl(rtl);
        let mut model = UiModel::new();
        model.identity_shown(identity.clone());
        model.card_fit_told(fit);
        // The heading under a short title first: one line, the measure of
        // a line.
        model.contacts_listed(vec![contact("c1", "Bea", P)]);
        sheet_from_the_overflow(&mut view, &mut model);
        if line {
            assert!(model.share_started(&direct(P), false));
            model.share_ended(false);
            view.render(&model);
            settle();
            let said = model
                .share_state()
                .not_sent_line(&direct(P))
                .expect("a line");
            let at = controls
                .iter()
                .position(|(k, _)| *k == "share-cancel")
                .expect("Cancel");
            controls.insert(at, ("share-not-sent", text(said)));
        }
        let heading = |model: &UiModel| {
            fill(
                text(UiText::ShareCardPreview),
                &[("title", &model.drawn_title(&direct(P)))],
            )
        };
        let named = controls.iter().any(|(k, _)| *k == "share-edit");
        let one_line = if named {
            flick(&view).scroll(0.0, 2_000.0);
            settle();
            Some(bounds(&view, &heading(&model)))
        } else {
            None
        };
        model.contacts_listed(vec![contact("c1", long, P)]);
        view.render(&model);
        settle();
        let sheet = common::Edges::of(
            &ElementHandle::find_by_element_id(view.window(), "AppWindow::share")
                .next()
                .expect("the sheet"),
        );
        assert!(
            sheet.top >= 0.0
                && sheet.bottom <= height + 0.5
                && sheet.left >= 0.0
                && sheet.right <= width + 0.5,
            "{case}: the sheet inside the window: ({}, {})-({}, {})",
            sheet.left,
            sheet.top,
            sheet.right,
            sheet.bottom
        );
        // The premise of the scroll: under the long title every form
        // needs more than the window here, so the sheet stands at its cap.
        assert!(
            sheet.bottom - sheet.top >= height - 48.5,
            "{case}: at the cap: {} of {height}",
            sheet.bottom - sheet.top
        );
        let inside_the_sheet = |e: &common::Edges| {
            e.left >= sheet.left - 0.5
                && e.right <= sheet.right + 0.5
                && e.top >= sheet.top - 0.5
                && e.bottom <= sheet.bottom + 0.5
        };

        // Scrolled to its start: the title, and the heading wrapped inside
        // the column.
        flick(&view).scroll(0.0, 2_000.0);
        settle();
        let title = fill(
            text(UiText::ShareCardTitle),
            &[("title", &model.drawn_title(&direct(P)))],
        );
        let shown_title = common::Edges::of(&labelled(&view, &title)[0]);
        assert!(
            inside_the_sheet(&shown_title),
            "{case}: scrolled to its start, the title"
        );
        let column = (sheet.left + 24.0, sheet.right - 24.0);
        if let Some(one_line) = one_line {
            let head = bounds(&view, &heading(&model));
            assert!(
                head.0 >= column.0 - 0.5 && head.2 <= column.1 + 0.5,
                "{case}: the heading inside the column: {head:?}, column {column:?}"
            );
            assert!(
                head.3 - head.1 > 2.0 * (one_line.3 - one_line.1),
                "{case}: the heading wraps, not clipped: {head:?} against one line {one_line:?}"
            );
        }
        // Scrolled to its end: the last action.
        flick(&view).scroll(0.0, -2_000.0);
        settle();
        let (_, last) = controls[controls.len() - 1];
        let shown_last = common::Edges::of(&labelled(&view, last)[0]);
        assert!(
            inside_the_sheet(&shown_last),
            "{case}: scrolled to its end, {last:?}"
        );

        // By Tab, from the sheet's start: back out of its first control,
        // then forward through every one of them, each scrolled in.
        flick(&view).scroll(0.0, 2_000.0);
        settle();
        let keys: Vec<&str> = controls.iter().map(|(k, _)| *k).collect();
        for _ in 0..8 {
            if !keys.contains(&view.window().get_focus_id().as_str()) {
                break;
            }
            key(&view, Key::Backtab);
            settle();
        }
        let mut walked = Vec::new();
        for _ in 0..8 {
            key(&view, Key::Tab);
            settle();
            let at = view.window().get_focus_id().to_string();
            let Some((k, label)) = controls.iter().find(|(k, _)| *k == at) else {
                if walked.is_empty() {
                    continue;
                }
                break;
            };
            walked.push(*k);
            let ring = common::Edges::of(
                &common::shown_ring(view.window())
                    .unwrap_or_else(|| panic!("{case}: a ring at {k}")),
            );
            // Whole inside the scroll, which clips what it draws.
            let shows = common::Edges::of(&flick(&view));
            assert!(
                ring.left >= shows.left - 0.5
                    && ring.right <= shows.right + 0.5
                    && ring.top >= shows.top - 0.5
                    && ring.bottom <= shows.bottom + 0.5,
                "{case}: {k}'s ring whole inside the scroll: ({}, {})-({}, {}) in ({}, {})-({}, {})",
                ring.left,
                ring.top,
                ring.right,
                ring.bottom,
                shows.left,
                shows.top,
                shows.right,
                shows.bottom
            );
            let cut = common::ring_cut(view.window()).expect("the ring");
            assert!(cut.is_empty(), "{case}: {k}'s ring cut: {cut:#?}");
            if !label.is_empty() {
                let b = common::Edges::of(&labelled(&view, label)[0]);
                assert!(inside_the_sheet(&b), "{case}: {k} inside the sheet");
                assert!(
                    (b.left - column.0).abs() < 0.5 && (b.right - column.1).abs() < 0.5,
                    "{case}: {k} one a line, the column's width: ({}, {}) against {column:?}",
                    b.left,
                    b.right
                );
            }
        }
        assert_eq!(walked, keys, "{case}: every control by Tab, in order");
    }
}

/// Section 5.3 in a 360 px window, left to right and right to left, under
/// a contact's long name with a word longer than the line: the offer's
/// line wraps -- several lines tall where a short title's is one -- and
/// it and its button stay inside the window. Mutation: the line's
/// `wrap: word-wrap` dropped.
#[test]
fn the_offer_stays_inside_a_360_px_window_in_both_directions() {
    let long = "Adalovelacebyronkingnoelmilbankeoftheroyalsocietyofmathematicians Lovelace";
    let drawn = |name: &str, rtl: bool| {
        let mut view = view();
        view.window()
            .window()
            .set_size(slint::LogicalSize::new(360.0, 720.0));
        common::phone_text(view.window().window());
        view.window().set_rtl(rtl);
        let mut model = UiModel::new();
        model.identity_shown(sharer());
        model.contacts_listed(vec![contact("c1", name, P)]);
        let _ = shown(&mut view, &mut model, P);
        settle();
        let line = offer_text(&model, &direct(P));
        (view, line)
    };
    for rtl in [false, true] {
        let (short, short_line) = drawn("Bea", rtl);
        let one_line = labelled(&short, &short_line)[0].size().height;
        let (view, line) = drawn(long, rtl);
        let parts: Vec<ElementHandle> = labelled(&view, &line)
            .into_iter()
            .chain(offer_buttons(&view))
            .collect();
        assert_eq!(parts.len(), 2, "rtl {rtl}: the line and the button");
        assert!(
            parts[0].size().height > 2.0 * one_line,
            "rtl {rtl}: the long line wraps: {} against one line's {one_line}",
            parts[0].size().height
        );
        for e in parts {
            let (at, size) = (e.absolute_position(), e.size());
            assert!(
                at.x >= 0.0
                    && at.x + size.width <= 360.5
                    && at.y >= 0.0
                    && at.y + size.height <= 720.5,
                "rtl {rtl}: {:?} at {at:?} {size:?}",
                e.accessible_label()
            );
        }
    }
}

/// Section 5.3 (the ux-designer's ruling of 2026-12-15, point 2b): while
/// the conversation's identity cannot share -- its key blocked, or no
/// card read, so no name -- the offer still shows and its button still
/// opens the sheet, which says why (identity-key design 4.3). Mutation:
/// the offer asked of the identity's key or name.
#[test]
fn the_offer_stands_while_the_identity_cannot_share_and_opens_the_sheet() {
    use interweave_human_ui_model::KeyProblem;
    for (case, identity) in [
        ("key blocked", Some(keyless(KeyProblem::Damaged))),
        ("no card", None),
    ] {
        let mut view = view();
        let mut model = UiModel::new();
        if let Some(identity) = identity {
            model.identity_shown(identity);
        }
        let _ = shown(&mut view, &mut model, P);
        settle();
        assert!(
            shows(&view, &offer_text(&model, &direct(P))),
            "{case}: the offer"
        );
        let buttons = offer_buttons(&view);
        assert_eq!(buttons.len(), 1, "{case}: its Share a card");
        buttons[0].invoke_accessible_default_action();
        slint::platform::update_timers_and_animations();
        assert!(intents(&mut view, &mut model).is_empty(), "{case}");
        assert!(view.window().get_share_open(), "{case}: the sheet opens");
    }
}

/// The offer at 200 % text in a narrow window with the keyboard up and
/// the composer focused, under a long title: taller than the area.
fn tall_offer() -> (View, UiModel) {
    let mut view = view();
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(360.0, 720.0));
    i_slint_core::window::WindowInner::from_pub(view.window().window())
        .context()
        .set_platform_default_font_size(Some(i_slint_core::lengths::LogicalLength::new(28.0)));
    let mut model = UiModel::new();
    model.identity_shown(sharer());
    model.contacts_listed(vec![contact(
        "c1",
        "Augusta Ada King, Countess of Lovelace, née Byron, of the Royal Society",
        P,
    )]);
    let _ = shown(&mut view, &mut model, P);
    // The composer focused as a person reaches it, by Tab, then the
    // keyboard up over it.
    focus_on(&view, "h");
    for _ in 0..4 {
        if view.window().get_focus_id() == "composer" {
            break;
        }
        key(&view, slint::platform::Key::Tab);
        settle();
    }
    view.window().set_keyboard_overlap(300.0);
    settle();
    view.render(&model);
    settle();
    (view, model)
}

/// The offer's Flickable, and whether `e` lies wholly inside what it
/// shows.
fn inside_the_offer_area(view: &View, control: &ElementHandle) -> bool {
    let area = ElementHandle::find_by_element_id(view.window(), "AppWindow::offer-flick")
        .next()
        .expect("the offer's area");
    let (top, height) = (area.absolute_position().y, area.size().height);
    let (at, size) = (control.absolute_position().y, control.size().height);
    at >= top - 0.5 && at + size <= top + height + 0.5
}

/// Contact-cards §5.3 and §9 item 29 (d) (at 6308ef978): taller than the
/// area -- 200 % text, narrow, the keyboard up -- the offer starts at the
/// area's top and the area scrolls; Share a card, below the fold, is
/// reached by Tab (Shift+Tab from the composer), which brings it inside
/// the area, its ring neither cut nor over the line, and by scrolling.
/// Mutations: the offer's area not scrolling (its content no taller than
/// it: the button stays below its end); focus not showing the area's end
/// (the toolkit's scroll brings the button in and cuts its ring).
#[test]
fn the_offer_scrolls_and_share_a_card_is_reached_in_a_short_pane_at_large_text() {
    use slint::platform::Key;
    let (view, model) = tall_offer();
    let line = offer_text(&model, &direct(P));
    let area = ElementHandle::find_by_element_id(view.window(), "AppWindow::offer-flick")
        .next()
        .expect("the offer's area");
    let text_top = labelled(&view, &line)[0].absolute_position().y;
    assert!(
        (text_top - area.absolute_position().y).abs() < 12.0,
        "starts at the area's top: {text_top} against {}",
        area.absolute_position().y
    );
    // The testing tree leaves out what the area clips: below its end,
    // Share a card is not found.
    assert!(
        offer_buttons(&view).is_empty(),
        "control: Share a card starts below the area's end"
    );
    assert_eq!(view.window().get_focus_id(), "composer", "control: typing");
    key(&view, Key::Backtab);
    settle();
    assert_eq!(view.window().get_focus_id(), "share-offer", "Shift+Tab");
    let button = offer_buttons(&view);
    assert_eq!(button.len(), 1, "focused, drawn");
    assert!(
        inside_the_offer_area(&view, &button[0]),
        "focused, inside the area"
    );
    if let Some(over) = common::ring_overdraws(view.window()) {
        assert!(over.is_empty(), "the ring covers {over:#?}");
        let cut = common::ring_cut(view.window()).expect("the ring");
        assert!(cut.is_empty(), "the ring cut: {cut:#?}");
    }

    // By scrolling, the keyboard's focus left where it was.
    let (view, _model) = tall_offer();
    let area = ElementHandle::find_by_element_id(view.window(), "AppWindow::offer-flick")
        .next()
        .expect("the offer's area");
    area.scroll(0.0, -2_000.0);
    settle();
    let button = offer_buttons(&view);
    assert_eq!(button.len(), 1, "scrolled, drawn");
    assert!(
        inside_the_offer_area(&view, &button[0]),
        "scrolled, inside the area"
    );
}

#[test]
fn the_contact_page_stays_inside_a_narrow_window() {
    for width in [360.0, 400.0] {
        for rtl in [false, true] {
            let mut view = second_view();
            view.window().set_rtl(rtl);
            common::set_width(view.window(), width);
            let mut model = UiModel::new();
            model.contacts_listed(vec![contact("c1", "Ada", P)]);
            view.render(&model);
            open_contact(&mut view, &mut model, "Ada");
            common::assert_inside(view.window(), width, &format!("contact page, rtl {rtl}"));
        }
    }
}

#[test]
fn the_contact_page_opened_wide_and_narrowed_stays_inside() {
    for width in [360.0, 400.0] {
        for rtl in [false, true] {
            let mut view = second_view();
            view.window().set_rtl(rtl);
            common::set_width(view.window(), 1000.0);
            let mut model = UiModel::new();
            model.contacts_listed(vec![contact("c1", "Ada", P)]);
            view.render(&model);
            open_contact(&mut view, &mut model, "Ada");
            common::set_width(view.window(), width);
            common::assert_inside(
                view.window(),
                width,
                &format!("narrowed contact page, rtl {rtl}"),
            );
        }
    }
}

#[test]
fn the_own_card_page_stays_inside_a_narrow_window() {
    use interweave_human_ui_model::{KeyProblem, OwnKey};
    for width in [360.0, 400.0] {
        for rtl in [false, true] {
            let mut view = second_view();
            view.window().set_rtl(rtl);
            common::set_width(view.window(), width);
            let mut model = UiModel::new();
            model.identity_shown(IdentityView {
                key: OwnKey::Ready {
                    fingerprint: "0123456789abcdef".to_owned(),
                },
                ..keyless(KeyProblem::Damaged)
            });
            own_card(&mut view, &mut model);
            common::assert_inside(view.window(), width, &format!("own card page, rtl {rtl}"));
        }
    }
}

/// Design 5.2's line above Save and Save while it runs, at 360 px with
/// 200 % text (Android's 28 px), in both directions, with the longest
/// line (`CardNotSavedPhoto`) and a long given name: nothing outside the
/// window, the line wrapped over several lines inside it, and Save the
/// same size running as not. Mutations (as run): the line's Text without
/// `min-width: 0`; the progress drawn beside the label, widening Save.
#[test]
fn the_line_above_save_and_save_running_stay_inside_360_px_at_200_percent() {
    let scale = |view: &View, px: Option<f32>| {
        i_slint_core::window::WindowInner::from_pub(view.window().window())
            .context()
            .set_platform_default_font_size(px.map(i_slint_core::lengths::LogicalLength::new));
    };
    for rtl in [false, true] {
        let (mut view, mut model, _) = saving_editor(true);
        view.window().set_rtl(rtl);
        view.window()
            .window()
            .set_size(slint::LogicalSize::new(360.0, 4000.0));
        scale(&view, Some(28.0));
        view.window()
            .set_own_given("Annamaria Benedetta Rossi-Bianchi-Esposito".into());
        view.render(&model);
        settle();
        assert!(view.window().get_own_saving(), "control: running");
        let running = bounds(&view, text(UiText::CardSaving));
        common::assert_inside(view.window(), 360.0, &format!("Save running, rtl {rtl}"));

        save_ends(&mut view, &mut model, OwnSaveEnd::PhotoUnusable);
        common::assert_inside(
            view.window(),
            360.0,
            &format!("the photo's line, rtl {rtl}"),
        );
        let line = bounds(&view, text(UiText::CardNotSavedPhoto));
        let save = bounds(&view, text(UiText::Save));
        assert!(
            line.3 - line.1 > 3.0 * 28.0,
            "rtl {rtl}: the line wraps inside the window: {line:?}"
        );
        assert!(line.3 <= save.1, "rtl {rtl}: above Save");
        assert!(
            ((save.2 - save.0) - (running.2 - running.0)).abs() < 0.5,
            "rtl {rtl}: Save keeps its width: {save:?} against {running:?}"
        );
        scale(&view, None);
    }
}

#[test]
fn the_add_contact_form_stays_inside_a_narrow_window() {
    use interweave_human_ui_model::AddFrom;
    for width in [360.0, 400.0] {
        for rtl in [false, true] {
            for from in [AddFrom::Identities, AddFrom::Card] {
                let (view, _model, _root) = add_form(from, true, width);
                view.window().set_rtl(rtl);
                common::set_width(view.window(), width);
                common::assert_inside(
                    view.window(),
                    width,
                    &format!("add form {from:?}, rtl {rtl}"),
                );
            }
        }
    }
}

#[test]
fn the_contacts_list_stays_inside_a_narrow_window() {
    for width in [360.0, 400.0] {
        for rtl in [false, true] {
            let mut view = second_view();
            view.window().set_rtl(rtl);
            common::set_width(view.window(), width);
            let mut model = UiModel::new();
            model.contacts_listed(vec![contact("c1", "Ada", P), contact("c2", "Bo", Q)]);
            view.render(&model);
            open_contacts(&mut view, &mut model);
            common::assert_inside(view.window(), width, &format!("contacts list, rtl {rtl}"));
        }
    }
}

/// A made-up name whose surname is one word of 35 letters.
const LONG_NAME: &str = "Annika Vastrikivimaanlahdenpohjoisrantalai";

/// A made-up name of one word of 60 letters: wider than what a 360 px
/// window's share-sheet preview leaves beside its photo in both fonts
/// the suite runs in (469 px from 100 px in `Noto Sans`, unbroken),
/// where [`LONG_NAME`]'s 35-letter surname is so in `DejaVu Sans` alone
/// (292 px from 100 px, CI run 53207755100).
const ONE_WORD: &str = "Vastrikivimaanlahdenpohjoisrantalaisenkylanvanhimmanpoikanen";

/// The window `from` wide and tall enough that no page's scroll clips
/// what is checked (the testing tree leaves out what a Flickable clips),
/// in `rtl`.
fn narrow_view(from: f32, rtl: bool) -> View {
    let view = second_view();
    view.window().set_rtl(rtl);
    common::set_size(view.window(), from, 2000.0);
    view
}

/// Narrowed to 360 px, the window's height kept.
fn narrowed(view: &View) {
    common::set_size(view.window(), 360.0, 2000.0);
    settle();
}

/// A received card in its conversation -- the claimed long name beside
/// the whole `PeerId` -- and the card's menu, at 360 px in both
/// directions, shown narrow and shown wide then narrowed: nothing lies
/// outside the window. It passed before any change here. Mutation (as
/// run): `ProposalCard`'s `PeerId` line `word-wrap` in place of
/// `char-wrap`, 53 elements outside.
#[test]
fn a_received_card_and_its_menu_stay_inside_a_narrow_window() {
    for rtl in [false, true] {
        for from in [360.0, 1000.0] {
            let at = |what: &str| format!("{what} from {from}, rtl {rtl}");
            let mut view = narrow_view(from, rtl);
            let mut model = UiModel::new();
            model.contacts_listed(vec![contact("c1", LONG_NAME, Q)]);
            let mut context = context();
            context.same_name = vec![ContactRef {
                contact_id: "c1".to_owned(),
                name: LONG_NAME.to_owned(),
            }];
            model.card_received(proposal(1, P, card(LONG_NAME, true), context));
            let _ = shown(&mut view, &mut model, P);
            settle();
            narrowed(&view);
            assert!(shows(&view, P), "control: the card");
            common::assert_inside(view.window(), 360.0, &at("a received card"));
            let mut on_card = false;
            for _ in 0..200 {
                key(&view, slint::platform::Key::Tab);
                if view.window().get_focus_id().starts_with("proposal-") {
                    on_card = true;
                    break;
                }
            }
            assert!(on_card, "control: a proposal's control takes focus");
            key(&view, slint::platform::Key::Menu);
            settle();
            assert!(view.window().get_card_menu() >= 0, "control: the menu");
            common::assert_inside(view.window(), 360.0, &at("a card's menu"));
        }
    }
}

/// A contact's page with two routes and a long name, its overflow menu,
/// a route's menu, and Move's picker and its confirmation naming another
/// long-named contact, at 360 px in both directions, shown narrow and
/// shown wide then narrowed: nothing lies outside the window. It passed
/// before any change here. Mutations (as run): the confirmation's
/// `PeerId` line `word-wrap` without its `min-width: 0`, 8 outside;
/// `OneLine`'s `overflow: elide` made `clip`, the picker 10 outside.
#[test]
fn a_contacts_menus_and_move_stay_inside_a_narrow_window() {
    let bea = || ContactView {
        routes: [R, S]
            .iter()
            .map(|p| RouteView {
                peer: peer(p),
                endpoint: human(),
                fingerprint: None,
            })
            .collect(),
        ..contact("c2", &format!("{LONG_NAME}junior"), R)
    };
    let ada = || ContactView {
        name: LONG_NAME.to_owned(),
        ..ada_on(&[P, Q])
    };
    for rtl in [false, true] {
        for from in [360.0, 1000.0] {
            let at = |what: &str| format!("{what} from {from}, rtl {rtl}");
            let mut view = narrow_view(from, rtl);
            let mut model = UiModel::new();
            model.contacts_listed(vec![ada(), bea()]);
            view.render(&model);
            open_contact(&mut view, &mut model, LONG_NAME);
            narrowed(&view);
            common::assert_inside(view.window(), 360.0, &at("the contact page"));

            press(&view, text(UiText::ContactOptions));
            settle();
            assert!(view.window().get_contact_menu_open(), "control: its menu");
            common::assert_inside(view.window(), 360.0, &at("the contact's menu"));
            key(&view, slint::platform::Key::Escape);
            settle();

            press(&view, &route_menu_name(P));
            settle();
            common::assert_inside(view.window(), 360.0, &at("a route's menu"));
            press(&view, text(UiText::MoveRoute));
            let _ = intents(&mut view, &mut model);
            settle();
            assert!(
                view.window().get_move_dialog().picker,
                "control: the picker"
            );
            common::assert_inside(view.window(), 360.0, &at("Move's picker"));
            key(&view, slint::platform::Key::Return);
            let _ = intents(&mut view, &mut model);
            settle();
            let dialog = view.window().get_move_dialog();
            assert!(dialog.open && !dialog.picker, "control: the confirmation");
            common::assert_inside(view.window(), 360.0, &at("Move's confirmation"));
        }
    }
}

/// Your card's editor with a long name typed and its overflow menu, the
/// discard dialog over it, and the share sheet of a conversation with a
/// long-named card, at 360 px in both directions, shown narrow and shown
/// wide then narrowed, the sheet of a card named one word wider than the
/// preview's row (`ONE_WORD`, broken onto two lines), and the sheet again
/// for a card whose key folder is unsafe: nothing lies outside the
/// window. Mutation (as run): the preview name's `min-width: 0px`
/// removed -- fails on "the share sheet, one word" in either font, and
/// in `DejaVu Sans` (CI's) already on "the share sheet", whose 35-letter
/// surname it drew 292 px wide from 100 px. Tried and not failing it:
/// the preview heading's `min-width: 0px` removed; `PathField`'s
/// `char-wrap` made `word-wrap`.
#[test]
fn the_own_card_menu_discard_and_share_sheet_stay_inside_a_narrow_window() {
    let long_card = || IdentityView {
        name: LONG_NAME.to_owned(),
        given: "Annika".to_owned(),
        surname: Some("Vastrikivimaanlahdenpohjoisrantalai".to_owned()),
        ..sharer()
    };
    for rtl in [false, true] {
        for from in [360.0, 1000.0] {
            let at = |what: &str| format!("{what} from {from}, rtl {rtl}");
            let mut view = narrow_view(from, rtl);
            let mut model = UiModel::new();
            model.identity_shown(long_card());
            own_card(&mut view, &mut model);
            narrowed(&view);
            view.window()
                .set_own_given("Hubertus-Maximilian-Konstantin".into());
            settle();
            common::assert_inside(view.window(), 360.0, &at("your card, edited"));
            if view.window().get_own_overflow_shown() {
                labelled(&view, text(UiText::IdentityOptions))[0]
                    .invoke_accessible_default_action();
                settle();
                assert!(view.window().get_own_menu_open(), "control: its menu");
                common::assert_inside(view.window(), 360.0, &at("your card's menu"));
                key(&view, slint::platform::Key::Escape);
                settle();
            }
            let window = view.window();
            window.set_focus_target("own-given".into());
            window.set_focus_seq(window.get_focus_seq() + 1);
            settle();
            key(&view, slint::platform::Key::Escape);
            settle();
            assert!(view.window().get_own_discard_open(), "control: asked");
            common::assert_inside(view.window(), 360.0, &at("the discard dialog"));

            let mut view = narrow_view(from, rtl);
            let mut model = UiModel::new();
            model.identity_shown(long_card());
            model.received(message(1, &format!("{LONG_NAME} {P}"), NOW - MINUTE));
            sheet_from_the_overflow(&mut view, &mut model);
            narrowed(&view);
            common::assert_inside(view.window(), 360.0, &at("the share sheet"));

            // The sheet of a card named one word wider than what the
            // preview's photo leaves it in any font: the name breaks
            // inside the word, on two lines or more, and the row stays in
            // the window. One line of the name's type is Ada's.
            let sheet_of = |name: &str| {
                let mut view = narrow_view(from, rtl);
                let mut model = UiModel::new();
                model.identity_shown(IdentityView {
                    name: name.to_owned(),
                    ..sharer()
                });
                model.received(message(1, "hello", NOW - MINUTE));
                sheet_from_the_overflow(&mut view, &mut model);
                narrowed(&view);
                let shown: Vec<f32> = labelled(&view, &isolated(name))
                    .iter()
                    .filter(|e| e.type_name().as_deref() == Some("Text"))
                    .map(|e| e.size().height)
                    .collect();
                assert_eq!(shown.len(), 1, "{}: the preview's name", at(name));
                (view, shown[0])
            };
            let (_, line) = sheet_of("Ada");
            let (view, height) = sheet_of(ONE_WORD);
            common::assert_inside(view.window(), 360.0, &at("the share sheet, one word"));
            assert!(
                height >= 2.0 * line - 0.5,
                "{}: the premise, the word broken onto two lines: {height} against {line}",
                at("the one-word name")
            );

            // The sheet of a card whose key folder is unsafe: the reason
            // and the folder's whole path in its place.
            let folder = "/home/someone/.local/state/interweave/profiles/desk/\
                          endpoint_keys_kept_for_the_release_working_group_identity";
            let mut view = narrow_view(from, rtl);
            let mut model = UiModel::new();
            model.identity_shown(IdentityView {
                name: LONG_NAME.to_owned(),
                ..keyless(interweave_human_ui_model::KeyProblem::DirUnsafe {
                    folder: folder.to_owned(),
                })
            });
            model.received(message(1, "hello", NOW - MINUTE));
            sheet_from_the_overflow(&mut view, &mut model);
            narrowed(&view);
            assert_eq!(
                view.window().get_share_key_path(),
                folder,
                "control: the path"
            );
            common::assert_inside(view.window(), 360.0, &at("the share sheet, key folder"));
        }
    }
}

/// The picker's Move confirmed and answered as the facade answers it, the
/// contacts read again: Ada's route P is now Bea's, Bea's page open.
fn confirm_move(view: &mut View, model: &mut UiModel) {
    key(view, slint::platform::Key::Return);
    let _ = intents(view, model);
    settle();
    labelled(view, text(UiText::Move))
        .last()
        .expect("Move")
        .invoke_accessible_default_action();
    slint::platform::update_timers_and_animations();
    let moved = intents(view, model);
    assert!(
        matches!(moved.as_slice(), [Intent::MoveRoute { .. }]),
        "control: the Move is asked"
    );
    model.route_moved("c1".to_owned(), "c2", peer(P), human(), 1);
    let bea = ContactView {
        routes: [P, R, S]
            .iter()
            .map(|p| RouteView {
                peer: peer(p),
                endpoint: human(),
                fingerprint: None,
            })
            .collect(),
        ..contact("c2", "Bea", R)
    };
    model.contacts_listed(vec![ada_on(&[Q]), bea, contact("c3", "Cee", P)]);
    let _ = intents(view, model);
    settle();
}

/// A kept model shown again after a newer one -- its Move's outcome
/// followed under it already -- does not follow it again, opening Bea's
/// page over where the person has gone: its outcome's mark is below the
/// newer model's.
/// Mutation: the view's comparison back to `==` (`move_followed` in
/// `cards.rs`).
#[test]
fn a_kept_models_older_move_is_not_followed_again() {
    use slint::platform::Key;
    let (mut view, mut kept) = picker(false);
    confirm_move(&mut view, &mut kept);
    assert_eq!(view.window().get_contact_title().as_str(), isolated("Bea"));
    key(&view, Key::Escape);
    let _ = intents(&mut view, &mut kept);
    settle();

    let mut newer = {
        let mut model = UiModel::new();
        let bea = ContactView {
            routes: [R, S]
                .iter()
                .map(|p| RouteView {
                    peer: peer(p),
                    endpoint: human(),
                    fingerprint: None,
                })
                .collect(),
            ..contact("c2", "Bea", R)
        };
        model.contacts_listed(vec![ada_on(&[P, Q]), bea, contact("c3", "Cee", P)]);
        model
    };
    view.render(&newer);
    open_contact(&mut view, &mut newer, "Ada");
    open_picker(&mut view, &mut newer, false);
    confirm_move(&mut view, &mut newer);
    assert_eq!(view.window().get_contact_title().as_str(), isolated("Bea"));
    assert!(
        kept.outcome().map(|o| o.id) < newer.outcome().map(|o| o.id),
        "control: the kept model's outcome is older"
    );
    key(&view, Key::Escape);
    let _ = intents(&mut view, &mut newer);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contacts,
        "control: the person is back on the Contacts list"
    );

    view.render(&kept);
    let _ = intents(&mut view, &mut kept);
    settle();
    assert_eq!(
        view.window().get_cards_page(),
        interweave_human_ui_slint::CardsPage::Contacts,
        "the kept model's carried-out Move is not followed again"
    );
}

/// The own card's identity as `model` is told it: the same under every
/// model of one identity.
fn own_identity_shown(model: &mut UiModel) {
    model.identity_shown(IdentityView {
        endpoint: human(),
        name: "Ada".to_owned(),
        given: "Ada".to_owned(),
        surname: None,
        has_photo: false,
        photo: None,
        key: interweave_human_ui_model::OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        },
        peer: Some(peer(Q)),
        person_saved: true,
    });
}

/// A kept model shown again after a newer one -- the own card's `PhotoAdded`
/// said under it already -- says nothing, and the newer model shown once
/// more says nothing twice: what is taken per identity is the highest said,
/// not the last.
/// Mutation: `own_said_taken` assigned the model's mark instead of raised
/// to it (`cards.rs`) -- the newer model's line is said again.
#[test]
fn a_kept_models_older_own_card_line_does_not_lower_what_the_view_has_said() {
    let mut view = view();
    let mut kept = UiModel::new();
    own_identity_shown(&mut kept);
    view.render(&kept);
    press(&view, text(UiText::AppOptions));
    press(&view, text(UiText::OwnCardTitle));
    let _ = intents(&mut view, &mut kept);
    settle();
    let first = kept.own_photo_chosen();
    kept.own_photo_prepared(first, Some(photo()));
    view.render(&kept);
    settle();
    assert_eq!(
        announced(&view),
        vec![text(UiText::PhotoAdded).to_owned()],
        "control: the kept model's line is said"
    );

    let mut newer = UiModel::new();
    own_identity_shown(&mut newer);
    view.render(&newer);
    let first = newer.own_photo_chosen();
    newer.own_photo_prepared(first, Some(photo()));
    view.render(&newer);
    settle();
    assert!(
        kept.own_said().map(|s| s.seq) < newer.own_said().map(|s| s.seq),
        "control: the kept model's line is older"
    );
    // The slots themselves: each announcement swaps them, so a line said
    // again changes them though `announced` lists the same words.
    let slots = |view: &View| {
        (
            view.window().get_announcement_a().to_string(),
            view.window().get_announcement_b().to_string(),
        )
    };
    let heard = slots(&view);
    assert_eq!(announced(&view), vec![text(UiText::PhotoAdded).to_owned()]);

    view.render(&kept);
    settle();
    assert_eq!(slots(&view), heard, "the kept model's line is not said");
    view.render(&newer);
    settle();
    assert_eq!(slots(&view), heard, "nor the newer model's twice");
}
