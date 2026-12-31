// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Contact cards, drawn (plan section 29 step 4;
//! `design/2026-10-21-contact-cards.md`): a conversation's proposals, the
//! Contacts list, a contact's page, the own card's page, the share sheet
//! and Details' card line, from `ui-model`'s cards. Every word is a
//! label's; every press goes back through the queue as a [`CardsInput`],
//! judged against the model when it is taken.
//!
//! What a proposal shows of its photo is only that there is one: the
//! model holds a received photo's bytes undecoded until Accept, and a
//! `ProposalItem` exposes no more than that it exists, so no image of it
//! is drawn
//! (`a_proposal_names_the_claim_beside_the_full_peer_id_and_draws_no_image_before_accept`). A received name is drawn inside an isolate wherever it
//! sits inside other text ([`isolated`]).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use interweave_human_ui_model::{
    AcceptLine, AddFrom, AddIntent, AddValues, Avatar, AvatarHue, CardAnswer, ContactView,
    ContactsState, ConversationKey, FocusTarget, IdentityIntent, IdentityKey, Intent, KeyProblem,
    KeyStep, MoveInput, NotSavedText, OwnPhotoStep, OwnSaveState, Photo, PhotoChange, PhotoEdit,
    PhotoState, ProposalItem, ProposalNote, RowId, ShareForm, ShareState, UiModel, UiText,
    ViewEvent, fill, isolated, name_problem, placeholder_en, short_peer,
};

use interweave_transport_api::EndpointId;
use slint::{
    ComponentHandle as _, Image, Model as _, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString,
    VecModel,
};

use crate::generated::{
    AppWindow, CardsPage, ContactListRow, ContactRouteRow, OverflowEntry, ProposalNoteRow,
    ProposalRow, SwipeKind,
};
use crate::{Input, Shared, View, enqueue};

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

/// What the person did on a card screen, as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CardsInput {
    /// A proposal's Accept or Decline: the model's own intent for the row
    /// as it was drawn, offered again when taken or dropped.
    Answer(Intent),
    /// The same answer by a touch swipe (design section 5.4.4), which
    /// leaves focus where it was unless it was inside the row (swipe spec
    /// section 7).
    Swiped(Intent),
    /// Contacts or the own card opened from the app's options.
    Open(Opened),
    /// The card page closed: Back, Escape, or the back arrow.
    Close,
    /// The card page closed on the way to another page: as `Close`,
    /// without its way back.
    CloseOnward,
    /// A contact opened from the list, by its id.
    Contact(String),
    /// A proposal's "Open your contact" link: the row's handle and the
    /// note's place among its notes.
    ProposalContact(i32, i32),
    /// The own card's Add a photo or Change photo: the platform's picker.
    ChoosePhoto,
    /// What the picker came to for its request: the image as its file
    /// holds it, or `None` when nothing was chosen (or it could not be
    /// read).
    PhotoPicked(PhotoRequest, Option<Vec<u8>>),
    /// A contact's name saved: the contact, and the field as typed.
    SaveName(String, String),
    /// A contact's photo removed.
    RemoveContactPhoto(String),
    /// A contact deleted, once its confirmation was pressed.
    DeleteContact(String),
    /// The own card saved: the two fields as typed.
    SaveOwn(String, String),
    /// The own card's photo removed.
    RemoveOwnPhoto,
    /// The share sheet's primary that sends, for the conversation it was
    /// opened on: Share, or, `true`, Share without the photo -- the form
    /// the sheet showed when it was pressed.
    Share(ConversationKey, bool),
    /// The identity's key block: Try again.
    KeyTryAgain,
    /// The key block's replacement action: Replace with a new identity,
    /// Finish replacing or Open {new}.
    KeyReplace,
    /// A row of the share-again list, by its place as drawn.
    ShareAgainRow(i32),
    /// Done under the share-again list.
    ShareAgainDone,
    /// The share sheet's way to the identity's card page -- Open your
    /// card while the key cannot be used, Edit your card, Add your name --
    /// and whether the empty conversation's offer opened that sheet
    /// (app.slint `share-from-offer`).
    OpenCardFromShare {
        /// The sheet's origin, which the sheet shown again on the way
        /// back takes up.
        from_offer: bool,
        /// The focus key of the control that opened the page, where
        /// focus returns with the sheet.
        opener: String,
    },
    /// An identity's page's Copy beside its alias.
    CopyAlias,
    /// A contact page's route row's Open conversation, by the row's place
    /// as drawn.
    RouteOpen(i32),
    /// A route menu's Remove from this contact, by the row's place.
    RouteRemove(i32),
    /// A route menu's Move to another contact, by the row's place: the
    /// model's picker opens on the route as drawn.
    RouteMove(i32),
}

/// One opening of the photo picker, minted by the editor before the
/// picker opens, unique in the process, and carried back with its answer:
/// only the answer to the editor's latest request, made while that editor
/// is still open, is taken, so a slow read cannot replace a newer pick,
/// nor an old editor's pick reach a new one (j68 P3-2,
/// `a_late_answer_to_an_earlier_pick_changes_nothing`,
/// `an_answer_after_the_editor_closed_and_reopened_changes_nothing`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhotoRequest(pub u64);

/// What the editor asks of the platform's photo picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoPick {
    /// Open the picker for this request. An earlier request's read still
    /// running is no longer wanted.
    Open(PhotoRequest),
    /// The editor that asked closed: the outstanding request's read is no
    /// longer wanted.
    Abandon,
}

/// Which card page the app's options opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opened {
    /// Contacts.
    Contacts,
    /// The own card.
    OwnCard,
}

/// What the callbacks resolve against: the rows and the page as drawn.
#[derive(Default)]
pub(crate) struct Drawn {
    /// Each drawn proposal's Accept and Decline, by its handle.
    answers: HashMap<i32, (Intent, Intent)>,
    /// Each drawn contact row's id, by its handle.
    contacts: HashMap<i32, String>,
    /// The contact each drawn proposal link opens, by the row's handle and
    /// the note's place.
    links: HashMap<(i32, i32), String>,
    /// The contact whose page is drawn.
    contact: Option<String>,
    /// The conversation the share sheet can share for.
    shareable: Option<ConversationKey>,
    /// Whether the sheet as last drawn offers Share without the photo:
    /// what its primary, pressed, confirms.
    share_without_photo: bool,
    /// The saved own card as the editor's Back judges it: its name and
    /// surname, and whether the editor's photo differs from it.
    own_saved: Option<(String, Option<String>, bool)>,
    /// A photo removed or picked in the editor that `own_saved` does not
    /// yet show: set when the queue accepts it, and cleared at the first
    /// render after its take that runs outside `View::take_events`. The
    /// model applies what a take raised before any such render, while a
    /// take can render before the model has it, and after the take nothing
    /// renders until the facade answers
    /// (`back_after_a_queued_photo_change_asks`,
    /// `back_after_a_photo_change_taken_and_not_yet_drawn_asks`,
    /// `back_after_a_second_unusable_pick_closes_at_once`).
    pub(crate) own_photo_queued: bool,
    /// Such a change has been taken since the last render outside a take.
    own_photo_taken: bool,
    /// The photo picker's request the open editor waits on, if any.
    photo_request: Option<PhotoRequest>,
}

/// The last photo request minted in this process: unique across views, so
/// a read an old window's picker started cannot answer a new window's
/// request of the same number (#483, the judge's aside).
static PHOTO_REQUESTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl Drawn {
    /// Whether `input` removes or picks the editor's photo: a change Back
    /// asks about before the model has it. An answer to any request but
    /// the one waited on changes nothing.
    pub(crate) fn changes_own_photo(&self, input: &Input) -> bool {
        match input {
            Input::Cards(CardsInput::RemoveOwnPhoto) => true,
            Input::Cards(CardsInput::PhotoPicked(request, Some(_))) => {
                self.photo_request == Some(*request)
            }
            _ => false,
        }
    }
}

/// The card screens' callbacks: each becomes an input, taken as the others
/// are.
/// The card pages' title, a heading focus rests on: where Contacts and Your
/// card put focus when opened (contact-cards section 9 item 1), and where
/// Contacts' Try again puts it as its row goes (start-window section 7).
pub(crate) const CARDS_TITLE_FOCUS: &str = "cards-title";

pub(crate) fn wire(window: &AppWindow, shared: &Rc<RefCell<Shared>>) {
    let s = Rc::clone(shared);
    window.on_contact_in_view(move |handle, shown| {
        // Only a row coming into view asks the root for a turn: its photo
        // is to be read; one leaving waits for the next.
        if shown {
            crate::flag(&s, |s| {
                s.window_view.contact_rows.insert(handle);
            });
        } else {
            s.borrow_mut().window_view.contact_rows.remove(&handle);
        }
    });
    let s = Rc::clone(shared);
    window.on_contacts_try_again(move || {
        crate::flag(&s, |s| s.window_view.contacts_try_again = true);
    });
    let on = |s: &Rc<RefCell<Shared>>, input: CardsInput| {
        let s = Rc::clone(s);
        move || enqueue(&s, Input::Cards(input.clone()))
    };
    window.on_open_contacts(on(shared, CardsInput::Open(Opened::Contacts)));
    window.on_open_own_card(on(shared, CardsInput::Open(Opened::OwnCard)));
    window.on_close_cards(on(shared, CardsInput::Close));
    window.on_close_cards_onward(on(shared, CardsInput::CloseOnward));
    window.on_own_card_remove_photo(on(shared, CardsInput::RemoveOwnPhoto));
    window.on_own_card_choose_photo(on(shared, CardsInput::ChoosePhoto));
    // The add form's Add a photo opens the same picker, for the form.
    window.on_add_choose_photo(on(shared, CardsInput::ChoosePhoto));
    window.on_page_alias_copy(on(shared, CardsInput::CopyAlias));
    let s = Rc::clone(shared);
    window.on_route_open(move |at| enqueue(&s, Input::Cards(CardsInput::RouteOpen(at))));
    let s = Rc::clone(shared);
    window.on_route_remove(move |at| enqueue(&s, Input::Cards(CardsInput::RouteRemove(at))));
    let s = Rc::clone(shared);
    window.on_route_move(move |at| enqueue(&s, Input::Cards(CardsInput::RouteMove(at))));
    // Move's dialog: each press names the dialog it was made on, which
    // the model judges against the one it holds.
    let dialog = |id: i32| u64::try_from(id).unwrap_or(u64::MAX);
    let s = Rc::clone(shared);
    window.on_move_choose(move |id, row| {
        if let Ok(row) = usize::try_from(row) {
            enqueue(
                &s,
                Input::Move(MoveInput::Choose {
                    dialog: dialog(id),
                    row,
                }),
            );
        }
    });
    let s = Rc::clone(shared);
    window.on_move_cancel(move |id| {
        enqueue(&s, Input::Move(MoveInput::Cancel { dialog: dialog(id) }));
    });
    let s = Rc::clone(shared);
    window.on_move_confirm(move |id| {
        enqueue(&s, Input::Move(MoveInput::Move { dialog: dialog(id) }));
    });
    // Unsaved, as Save would write it: names trimmed, an empty surname
    // none, and the photo as the model judges it (design 5.2).
    let s = Rc::clone(shared);
    window.on_own_card_unsaved(move |given, surname| {
        let shared = s.borrow();
        let Some((saved_given, saved_surname, photo_unsaved)) = shared.cards.own_saved.as_ref()
        else {
            return false;
        };
        let surname = surname.trim();
        shared.cards.own_photo_queued
            || *photo_unsaved
            || given.trim() != saved_given
            || saved_surname.as_deref().unwrap_or("") != surname
    });
    let s = Rc::clone(shared);
    window.on_own_photo_picked_done(move || {
        let picked = s.borrow().photo_pick.lock().ok().and_then(|mut p| p.take());
        if let Some(picked) = picked {
            enqueue(&s, Input::Cards(picked));
        }
    });
    let s = Rc::clone(shared);
    window.on_proposal_accept(move |handle| {
        let answer = s.borrow().cards.answers.get(&handle).map(|a| a.0.clone());
        if let Some(intent) = answer {
            enqueue(&s, Input::Cards(CardsInput::Answer(intent)));
        }
    });
    let s = Rc::clone(shared);
    window.on_proposal_open_contact(move |handle, note| {
        enqueue(&s, Input::Cards(CardsInput::ProposalContact(handle, note)));
    });
    let s = Rc::clone(shared);
    window.on_proposal_decline(move |handle| {
        let answer = s.borrow().cards.answers.get(&handle).map(|a| a.1.clone());
        if let Some(intent) = answer {
            enqueue(&s, Input::Cards(CardsInput::Answer(intent)));
        }
    });
    let s = Rc::clone(shared);
    window.on_contact_chosen(move |handle| {
        let id = s.borrow().cards.contacts.get(&handle).cloned();
        if let Some(id) = id {
            enqueue(&s, Input::Cards(CardsInput::Contact(id)));
        }
    });
    let s = Rc::clone(shared);
    let w = window.as_weak();
    window.on_contact_save(move || {
        let id = s.borrow().cards.contact.clone();
        if let (Some(id), Some(w)) = (id, w.upgrade()) {
            let typed = w.get_contact_name_draft().to_string();
            enqueue(&s, Input::Cards(CardsInput::SaveName(id, typed)));
        }
    });
    let s = Rc::clone(shared);
    window.on_contact_remove_photo(move || {
        let id = s.borrow().cards.contact.clone();
        if let Some(id) = id {
            enqueue(&s, Input::Cards(CardsInput::RemoveContactPhoto(id)));
        }
    });
    let s = Rc::clone(shared);
    window.on_contact_delete(move || {
        let id = s.borrow().cards.contact.clone();
        if let Some(id) = id {
            enqueue(&s, Input::Cards(CardsInput::DeleteContact(id)));
        }
    });
    let s = Rc::clone(shared);
    let w = window.as_weak();
    window.on_own_card_save(move || {
        if let Some(w) = w.upgrade() {
            let input = CardsInput::SaveOwn(
                w.get_own_given().to_string(),
                w.get_own_surname().to_string(),
            );
            enqueue(&s, Input::Cards(input));
        }
    });
    window.on_own_key_try_again(on(shared, CardsInput::KeyTryAgain));
    window.on_own_key_replace_pressed(on(shared, CardsInput::KeyReplace));
    window.on_own_share_done_pressed(on(shared, CardsInput::ShareAgainDone));
    let s = Rc::clone(shared);
    window.on_own_share_row(move |at| enqueue(&s, Input::Cards(CardsInput::ShareAgainRow(at))));
    let s = Rc::clone(shared);
    window.on_share_open_card(move |from_offer, opener| {
        enqueue(
            &s,
            Input::Cards(CardsInput::OpenCardFromShare {
                from_offer,
                opener: opener.into(),
            }),
        );
    });
    let s = Rc::clone(shared);
    let w = window.as_weak();
    window.on_share_confirmed(move || {
        let (key, without_photo) = {
            let shared = s.borrow();
            (
                shared.cards.shareable.clone(),
                shared.cards.share_without_photo,
            )
        };
        if let Some(key) = key {
            enqueue(&s, Input::Cards(CardsInput::Share(key, without_photo)));
        } else if let Some(window) = w.upgrade() {
            // Nothing queued: no take will let go of the press's hold.
            window.set_share_pressed(false);
        }
    });
}

/// The empty conversation offer's Share a card (app.slint's
/// `share-offer`), as it reports focus.
const OFFER_FOCUS: &str = "share-offer";

/// The share sheet's Add your name and Cancel (app.slint's `share-create`,
/// `share-cancel`), as they report focus.
const SHARE_CREATE_FOCUS: &str = "share-create";
const SHARE_CANCEL_FOCUS: &str = "share-cancel";

/// The line above the sheet's actions after a Share that sent nothing
/// (app.slint's `share-not-sent`), as it reports focus.
const SHARE_NOT_SENT_FOCUS: &str = "share-not-sent";
/// The share sheet's primary that sends, Share or Share without the
/// photo: focused only on a sheet opened over a Share already running,
/// which it cannot activate again (design 5.3, "One Share at a time in
/// an identity").
const SHARE_CONFIRM_FOCUS: &str = "share-confirm";

/// How long a Share runs before its primary shows its progress
/// (contact-cards design 5.3, "While Share runs": 400 ms, a hypothesis
/// the design names, and no minimum time on screen).
pub(crate) const SHARE_PROGRESS_AFTER_MS: i32 = 400;

/// Where focus goes once the share-again list leaves Your card
/// (identity-key §8): the fingerprint row where the page draws it, else
/// the key block's first stop in its drawn order, else the page's title.
/// The list is drawn beside a key problem too -- a new identity whose key
/// is exposed, or not opened yet -- where no fingerprint row is drawn;
/// focus asked of a control not drawn lands nowhere
/// (`share_again_done_beside_a_key_problem_lands_on_a_drawn_stop`). Read
/// from what the window draws, so the key block is rendered first.
fn after_share_again(window: &AppWindow) -> String {
    if !window.get_page_key_missing().is_empty() {
        return CARDS_TITLE_FOCUS.to_owned();
    }
    if !window.get_own_key_problem() {
        return "own-key-fingerprint".to_owned();
    }
    if !window.get_own_key_path().is_empty() {
        return "own-key-path".to_owned();
    }
    let before = window.get_own_key_before();
    if let Some(i) = (0..before.row_count()).find(|&i| before.row_data(i).is_some_and(|l| l.stop)) {
        return format!("own-key-before:{i}");
    }
    // While a replacement runs, its progress line stands in place of
    // every action.
    let progress = !window.get_own_key_progress().is_empty();
    let stop = if progress {
        Some("own-key-progress")
    } else if window.get_own_key_try_shown() {
        Some("own-key-try")
    } else if !window.get_own_key_replace().is_empty() {
        Some("own-key-replace")
    } else if !window.get_own_key_failure().is_empty() {
        Some("own-key-failure")
    } else if !window.get_own_key_after().is_empty() {
        Some("own-key-after")
    } else {
        None
    };
    stop.unwrap_or(CARDS_TITLE_FOCUS).to_owned()
}

/// A key problem's reason line (design/2026-10-24-identity-key.md section
/// 3's table).
fn key_reason(problem: &KeyProblem) -> &'static str {
    text(match problem {
        KeyProblem::LostOnDevice => UiText::KeyLostDevice,
        KeyProblem::BelowDevice => UiText::KeyBelowDevice,
        KeyProblem::OtherDevice => UiText::KeyOtherDevice,
        KeyProblem::NewerVersion => UiText::KeyNewerVersion,
        KeyProblem::Damaged => UiText::KeyDamaged,
        KeyProblem::Exposed => UiText::KeyExposed,
        KeyProblem::DirUnsafe { .. } => UiText::KeyDirUnsafe,
        KeyProblem::NotNow => UiText::KeyNotNow,
        KeyProblem::Missing => UiText::KeyMissing,
    })
}

/// A name's initials, as the look spec draws an avatar without a photo:
/// the first character of its first word and of its last, uppercased.
pub(crate) fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let first = words.first().and_then(|w| w.chars().next());
    let last = (words.len() > 1)
        .then(|| words.last().and_then(|w| w.chars().next()))
        .flatten();
    first
        .into_iter()
        .chain(last)
        .flat_map(char::to_uppercase)
        .collect()
}

const fn hue(hue: AvatarHue) -> i32 {
    match hue {
        AvatarHue::Teal => 0,
        AvatarHue::Amber => 1,
        AvatarHue::Navy => 2,
    }
}

/// A contact's hue: the one its first route's `PeerId` already picks, so a
/// contact keeps its colour when it gains a name.
fn contact_hue(contact: &ContactView) -> i32 {
    contact.routes.first().map_or(0, |r| {
        hue(Avatar::of(&ConversationKey::Direct {
            peer: r.peer.clone(),
            endpoint: Some(r.endpoint.clone()),
        })
        .hue)
    })
}

/// The image a row holds where it shows no photo, in place of Slint's
/// empty image. That one equals nothing, not even its own clone (1.18.1's
/// `ImageInner::eq` ends `_ => false`), so a row holding it differed from
/// itself made again: every render set every such row, and Slint lays a
/// set row out again -- each page of messages re-laid every row already
/// held (j77). Clones of this one share its pixel, so they compare equal;
/// it is not drawn, since the row's `has-photo` is false.
pub(crate) fn no_photo() -> Image {
    thread_local! {
        static NO_PHOTO: Image = Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::new(1, 1));
    }
    NO_PHOTO.with(Clone::clone)
}

/// A photo as a row draws it. Each call copies the pixels into a buffer
/// of its own, and images compare by buffer, so a row's photo is made once
/// and its clone kept (`photo_images`, a message's `DrawnBody`): one made
/// again would differ, and its row be set and laid out again.
pub(crate) fn image(photo: &Photo) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &photo.rgba,
        photo.width,
        photo.height,
    ))
}

/// A proposal as its row draws it; `received` is the line saying when it
/// came.
fn proposal_row(handle: i32, p: &ProposalItem, received: &str) -> ProposalRow {
    let name = isolated(&p.name);
    let swipe = p.swipe();
    let swipe_key = proposal_swipe_key(p.row);
    // Unread contacts: no comparison with them, so no case line but the
    // one saying why Accept is not offered (start-window section 11).
    let context = if p.contacts_unread {
        text(UiText::CardContactsUnread).to_owned()
    } else {
        match &p.accept {
            AcceptLine::Creates => text(UiText::CardWillCreate).to_owned(),
            AcceptLine::Updates(contact) => {
                fill(text(UiText::CardUpdates), &[("name", &isolated(contact))])
            }
            // Case S says the card matches only when nothing is kept by a
            // local choice: otherwise the kept lines stand in its place
            // (design 5.4.1 as #443 left it).
            AcceptLine::Matches(_)
                if p.values.kept_name || p.values.photo != PhotoChange::Unchanged =>
            {
                String::new()
            }
            AcceptLine::Matches(contact) => {
                fill(text(UiText::CardSame), &[("contact", &isolated(contact))])
            }
        }
    };
    // What Accept changes and which of the person's edits it keeps, right
    // after the context line (design section 5.4.1, cases U and E).
    let contact = match &p.accept {
        AcceptLine::Updates(c) | AcceptLine::Matches(c) => c.as_str(),
        AcceptLine::Creates => "",
    };
    let values = &p.values;
    let value_lines = [
        values
            .new_name
            .as_ref()
            .map(|name| fill(text(UiText::CardUpdatesName), &[("name", &isolated(name))])),
        values
            .kept_name
            .then(|| fill(text(UiText::CardKeepsEdit), &[("name", &isolated(contact))])),
        match values.photo {
            PhotoChange::Unchanged => None,
            PhotoChange::New => Some(text(UiText::CardUpdatesPhoto).to_owned()),
            PhotoChange::Removed => Some(text(UiText::CardUpdatesPhotoRemoved).to_owned()),
            PhotoChange::Kept => Some(text(UiText::CardKeepsPhoto).to_owned()),
            PhotoChange::KeptNone => Some(text(UiText::CardKeepsNoPhoto).to_owned()),
        },
    ]
    .into_iter()
    .flatten()
    .map(|line| ProposalNoteRow {
        text: line.into(),
        warning: false,
        link: SharedString::new(),
    });
    let notes: Vec<ProposalNoteRow> = value_lines
        .chain(p.notes.iter().map(|n| {
            let (template, contact, warning) = match n {
                ProposalNote::SameName(c) => (UiText::CardSameName, &c.name, true),
                ProposalNote::SharesNode(c) => (UiText::CardSharesNode, c, false),
                ProposalNote::KeyMatches(c) => (UiText::CardKeyMatches, c, false),
            };
            // The same-name contact's page, a step away (design 5.4.1).
            let link = match n {
                ProposalNote::SameName(c) => {
                    fill(text(UiText::ShowContact), &[("name", &isolated(&c.name))])
                }
                ProposalNote::SharesNode(_) | ProposalNote::KeyMatches(_) => String::new(),
            };
            ProposalNoteRow {
                text: fill(text(template), &[("contact", &isolated(contact))]).into(),
                warning,
                link: link.into(),
            }
        }))
        .collect();
    ProposalRow {
        handle,
        after: -1,
        day: SharedString::new(),
        heading: fill(text(UiText::CardProposal), &[("name", &name)]).into(),
        full_name: name.into(),
        // Only when Accept would write the card's photo: a local choice
        // keeps it unused, and its kept line says so (design 5.4).
        photo_line: if p.has_photo
            && !matches!(p.values.photo, PhotoChange::Kept | PhotoChange::KeptNone)
        {
            text(UiText::CardIncludesPhoto).into()
        } else {
            SharedString::new()
        },
        peer_label: text(UiText::DetailsPeerId).into(),
        peer: p.peer.as_str().into(),
        fingerprint_label: text(UiText::Fingerprint).into(),
        fingerprint: p.fingerprint.as_str().into(),
        context: context.into(),
        notes: ModelRc::new(VecModel::from(notes)),
        // Nothing is lost by closing a card that changes nothing.
        goes: if matches!(p.accept, AcceptLine::Matches(_)) {
            SharedString::new()
        } else {
            text(UiText::CardGoesAtClose).into()
        },
        received: received.into(),
        closes: matches!(p.accept, AcceptLine::Matches(_)) && !p.contacts_unread,
        accept_offered: !p.contacts_unread,
        accept: text(p.accept_text()).into(),
        decline: text(UiText::CardDecline).into(),
        swipe_key: swipe_key.into(),
        end_kind: if swipe.accept {
            SwipeKind::Accept
        } else {
            SwipeKind::None
        },
        end_label: text(p.accept_text()).into(),
        start_kind: if swipe.decline {
            SwipeKind::Decline
        } else {
            SwipeKind::None
        },
        start_label: text(UiText::CardDecline).into(),
        copy: text(UiText::CopyPeerId).into(),
        answered: false,
        answer: SharedString::new(),
        photo_note: SharedString::new(),
        hint: SharedString::new(),
    }
}

/// A proposal row's swipe key: by its card's row, which a re-render
/// keeps, where its handle is its place in the list.
fn proposal_swipe_key(row: RowId) -> String {
    format!("p:{}", row.get())
}

/// The confirmation row an Accept left in its proposal's place (design
/// section 5.4.2): `name` is the contact's name as it stands.
fn answer_row(handle: i32, a: &CardAnswer, name: &str, hinted: bool) -> ProposalRow {
    let template = if a.created {
        UiText::CardAccepted
    } else {
        UiText::CardUpdated
    };
    ProposalRow {
        handle,
        after: -1,
        day: SharedString::new(),
        answered: true,
        answer: fill(text(template), &[("name", &isolated(name))]).into(),
        photo_note: match (a.photo_dropped, a.photo_removed) {
            (true, true) => text(UiText::CardPhotoNotUsedRemoved).into(),
            (true, false) => text(UiText::CardPhotoNotUsed).into(),
            (false, _) => SharedString::new(),
        },
        hint: if hinted {
            text(UiText::CardUndoHint).into()
        } else {
            SharedString::new()
        },
        ..ProposalRow::default()
    }
}

/// What the proposals list draws, in the conversation's time order: a
/// proposal, or the confirmation row of one accepted, with the contact's
/// name as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    Proposal(ProposalItem),
    /// The answer, its contact's name, and whether its Accept's snackbar
    /// is open (its Undo hint read with it).
    Answer(CardAnswer, String, bool),
}

/// The message each drawn card row follows, by its handle, for the reading
/// order a snackbar's span is judged in (`snack_wait`).
fn shared_after(shared: &RefCell<crate::Shared>, places: &[(i32, String)]) {
    shared.borrow_mut().order.card_after = places.iter().map(|(after, _)| *after).collect();
}

impl Entry {
    fn place(&self) -> (u64, RowId) {
        match self {
            Self::Proposal(p) => (p.received_at, p.row),
            Self::Answer(a, _, _) => (a.received_at, a.row),
        }
    }
}

/// A clipboard that copies a text and says whether the platform took it.
pub(crate) type AliasBoard = Rc<dyn Fn(&str) -> bool>;

/// The view's card state: the page open and what was last drawn, so a
/// list is replaced only when what it shows changed (a fresh model would
/// rebuild a focused button and drop its focus).
#[derive(Default)]
pub(crate) struct CardScreens {
    pub(crate) page: Option<CardsPage>,
    contact: Option<String>,
    proposals_shown: Vec<Entry>,
    /// Where each drawn card row sits among the messages: the message it
    /// follows and its day separator, as last drawn.
    proposal_places: Vec<(i32, String)>,
    /// The platform's 12- or 24-hour setting the rows were drawn in: each
    /// row's `CardReceivedAt` time is in it, so a change draws them again
    /// (`a_cards_received_time_follows_the_hour_setting`).
    proposals_hour24: Option<bool>,
    proposals: Option<Rc<VecModel<ProposalRow>>>,
    /// Each drawn row's card and whether it is a confirmation row, in the
    /// order drawn: the rows are updated in place by it, so a touch on a
    /// row judged again keeps its grab (design section 5.4.4: a left drag
    /// goes on when the warning appears).
    proposal_keys: Vec<(RowId, bool)>,
    /// Each drawn row's handle and whether it is a confirmation row, by
    /// the card's row: where [`FocusTarget::Proposal`] moves focus.
    ///
    /// [`FocusTarget::Proposal`]: interweave_human_ui_model::FocusTarget::Proposal
    pub(crate) drawn_rows: HashMap<RowId, (i32, bool)>,
    /// The proposal whose own Accept or Decline was pressed last: its
    /// answer moves focus, as a message row's own button does.
    pub(crate) pressed: Option<RowId>,
    /// The proposals drawn with Decline alone, the contacts unread: focus
    /// that would go to Accept goes to Decline (start-window section 11).
    pub(crate) decline_only: HashSet<RowId>,
    /// The contacts' state as last drawn, when Try again's read began, and
    /// focus placed on the page by Try again.
    contacts_state: Option<ContactsState>,
    reading_since: Option<std::time::Instant>,
    /// Each photo drawn, by its contact and photo time: the same image
    /// each render, so a row whose photo did not change is not set again
    /// (`a_contact_rows_photo_replaces_its_initials_in_place_when_it_arrives`).
    photo_images: HashMap<(String, Option<u64>), Image>,
    /// A contact chosen whose page waits for its photo (start-window
    /// section 11: a contact page opens with its photo).
    contact_waiting: Option<String>,
    contacts_shown: Vec<ContactView>,
    contact_rows: Option<Rc<VecModel<ContactListRow>>>,
    contact_drawn: Option<ContactView>,
    own_drawn: Option<(String, Option<String>, Option<Photo>)>,
    contact_error: String,
    own_errors: (String, String),
    /// The key step as last drawn: what a change of it moves focus to.
    key_step_drawn: Option<KeyStep>,
    /// Try again pressed for this problem, until its answer is drawn.
    retrying: Option<KeyProblem>,
    /// Whose key block was last drawn -- the identity in front, or the one
    /// whose page is behind it: what the block's replacement action names
    /// (design/2026-10-24-identity-key.md section 5).
    key_owner: Option<IdentityKey>,
    /// The share-again list's rows as last drawn, by place: what a row's
    /// press opens (section 5.4).
    share_rows: Vec<interweave_human_ui_model::ShareAgainEntry>,
    /// The identity whose share-again list this showing of its card page
    /// has asked for: asked once per opening.
    share_asked: Option<IdentityKey>,
    /// A row's conversation to open the share sheet on, once it is shown.
    share_after_select: Option<ConversationKey>,
    /// The conversation the empty conversation's offer was last drawn in
    /// (section 5.3): the offer going there while its button holds focus
    /// sends focus to the header title.
    offer_on: Option<ConversationKey>,
    /// The conversation whose offer this render took away from under its
    /// focused button, sending focus to the header title: the render's
    /// outcome places no focus of its own.
    pub(crate) offer_left_focused: Option<ConversationKey>,
    /// The row that opened a conversation, by place, with the list's
    /// length then: where focus returns on the card page (section 8).
    share_opened: Option<(usize, interweave_human_ui_model::ShareAgainEntry)>,
    /// The row focus was put on as the page showed again, by place.
    share_focused: Option<usize>,
    /// The conversation whose share sheet opened the card page, whether
    /// the offer had opened that sheet, and the focus key of the sheet's
    /// control that opened the page: Back and a valid Save return to its
    /// sheet (design/2026-10-24-identity-key.md section 4.3, contact-cards
    /// sections 5.2 and 5.3), which then closes where its first showing
    /// would have (contact-cards section 5.3).
    return_to_share: Option<(ConversationKey, bool, String)>,
    /// The conversation the open share sheet was opened for, as the last
    /// render found it: shown another, the sheet closes as Cancel closes
    /// it, so its Share never sends to a conversation the sheet did not
    /// name (`View::render_share`).
    share_key: Option<ConversationKey>,
    /// The open sheet follows a Share: from its press, or a render that
    /// finds one under way, until a render after the model applied it
    /// finds it ended (contact-cards design 5.3, "While Share runs").
    share_following: SheetShare,
    /// The proposal link that opened the contact page: its conversation,
    /// its card and the note's place (contact-cards design section 9's
    /// focus table: Back returns to the control that opened it).
    pub(crate) return_to_link: Option<(ConversationKey, RowId, i32)>,
    /// That link, focused once its conversation draws it again.
    focus_link: Option<(RowId, i32)>,
    /// The platform's photo picker, when the root gives one (Android's
    /// Photo Picker); the desktop build has its file dialog.
    pub(crate) photo_picker: Option<Rc<dyn Fn(PhotoPick)>>,
    /// The last announcement the editor's photo or Save owed (the model's
    /// `own_said`) that this view has taken, by the identity whose model
    /// numbered it: a number above it is announced once, while the editor
    /// is shown (design 5.2, "Focus and speech in the photo step").
    own_said_taken: HashMap<String, u64>,
    /// Where the shown editor stands with a Save of its card
    /// (`View::render_own_save`).
    own_save_view: EditorSave,
    /// A written Save closed the editor and owes its model the editor's
    /// letting go: `true` for the model of a page behind the front
    /// (`View::take_own_save_owed`).
    own_save_owed: Option<bool>,
    /// The photo the editor's circle was last given, once it was given
    /// one: redrawn whenever what it should show changes, a saved card's
    /// photo included, not only when the step does (#449 F1).
    own_photo_drawn: Option<DrawnPhoto>,
    /// A render made by `View::take_events` itself, before the model has
    /// applied what the take raised.
    pub(crate) rendering_in_take: bool,
    /// A contact deleted from its page: the list's first row takes focus
    /// once the list is drawn without it (design section 9's focus table).
    deleted: Option<String>,
    /// The page the identities' model shows that this view last opened.
    model_shown: Option<ModelPage>,
    /// The front's own card page as last told the identities' model
    /// ([`IdentityIntent::OwnCard`]), while the model has not applied it.
    own_card_told: Option<OwnCardTold>,
    /// That page was left by the view -- its Back or a Save, an onward
    /// way, or another page taking the pane -- and its close was asked of
    /// the model, which has not applied it yet: it is not opened again
    /// meanwhile.
    model_leaving: bool,
    /// The page shown is an identity's behind the front: its editor is
    /// drawn from that identity's model ([`View::render_page`]), and what
    /// the person does on it waits for [`View::take_page_events`].
    pub(crate) behind: bool,
    /// Whose that page is, while [`Self::behind`].
    pub(crate) behind_key: Option<IdentityKey>,
    /// What the person did on that page, held for its own model.
    pub(crate) page_inputs: PageInputs,
    /// The add form's values a page opens holding, its card not saved
    /// (F9): put in the fields once they are drawn.
    page_unsaved: Option<AddValues>,
    /// The alias the page's Copy copies, as drawn.
    page_alias: Option<String>,
    /// The platform's clipboard for that Copy, when the root gives one
    /// that says whether it took the copy; else the window's field.
    pub(crate) alias_board: Option<AliasBoard>,
    /// The Copy's snackbar's time.
    page_snack_timer: Option<slint::Timer>,
    /// The page the identities' model shows that this render opened,
    /// whose controls may not be laid out yet (`View::focus_page_control`).
    pub(crate) opened_now: Option<ModelPage>,
    /// The contact page's routes, in the order their rows are drawn: what
    /// a row's place names, for its presses.
    routes_drawn: Vec<(interweave_transport_api::TransportIdentity, EndpointId)>,
    /// The route rows, the window's `contact-routes`, updated by route.
    route_rows: Option<Rc<VecModel<ContactRouteRow>>>,
    /// Each drawn route's handle, its `ContactRouteRow.handle`: what its
    /// controls' focus keys end with, so a key names the same route's
    /// control whatever rows come or go before it.
    route_handles: crate::Handles<(interweave_transport_api::TransportIdentity, EndpointId)>,
    /// What the route rows said beyond the contact as last drawn -- each
    /// row's trust word and menu, and the trust line -- so a render that
    /// finds it and the contact as drawn leaves the rows as they are.
    routes_said: Option<RoutesSaid>,
    /// The contact whose page opened since the last take: its route rows
    /// ask for the trust set's read (identities design section 5.1).
    trust_read_owed: Option<String>,
    /// The contact page shown was opened by a Move or its Undo: its Back
    /// goes to the Contacts list, since the page it came from may be gone
    /// (contact-cards design section 6.3).
    landed: Option<Landed>,
    /// The highest outcome a Move's landing or its Undo was followed for,
    /// by its mark: an outcome is followed when it is above this, so a kept
    /// model's older one, shown again after a newer model's, is not
    /// followed again (test `a_kept_models_older_move_is_not_followed_again`).
    move_followed: Option<u64>,
    /// Move's dialog as last drawn: its id and whether it was the
    /// confirmation, so its first focus is asked once per stage.
    move_shown: Option<(u64, bool)>,
}

/// Whether the open share sheet follows a Share (`View::render_share`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum SheetShare {
    /// No Share followed.
    #[default]
    Idle,
    /// One is under way: the sheet is held until its ending is drawn.
    Following,
    /// One found under way by a render, not pressed on this sheet: held
    /// as [`Self::Following`] is, its progress shown at once.
    Found,
}

/// Where the shown own card editor stands with a Save of its card
/// (`View::render_own_save`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum EditorSave {
    /// No Save followed.
    #[default]
    Idle,
    /// It follows a Save: from its press, or from a render that finds one
    /// under way, until a render after the model applied it finds it
    /// ended.
    Following,
    /// The Save it followed wrote nothing: the next render asks focus on
    /// this control, which the render that drew the ending made.
    FocusOwed(&'static str),
}

/// Which page a Move or its Undo opened.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Landed {
    /// The moved-to contact's, after a Move: focus goes to its title
    /// (identities design F20).
    Target(String),
    /// The source's, after the Move's Undo.
    Source,
}

/// What a contact page's route rows say beyond the contact itself.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RoutesSaid {
    rows: Vec<(String, interweave_human_ui_model::RouteActions)>,
    line: String,
}

/// The most inputs held for the page of an identity behind the front
/// between two page turns: as many as the view's own input queue; one
/// past it is refused (`page_inputs_past_the_cap_are_refused`). Only a
/// root that carries such pages opens one (app-core's
/// `ModelSide::carries_pages`); its `page_turn` drains them while the
/// page is that identity's, and a render that finds the model showing no
/// page of that identity drops them (`PageInputs::owner`).
const PAGE_INPUT_CAP: usize = crate::INPUT_CAP;

/// What the person did on the page of an identity behind the front,
/// waiting for [`View::take_page_events`].
#[derive(Debug, Default)]
pub(crate) struct PageInputs {
    queue: std::collections::VecDeque<CardsInput>,
    refused: u64,
    /// Whose page the inputs were made on: they are resolved only
    /// against that identity's model, and dropped once the model shows
    /// no page of it behind the front -- a switch, or the page closed
    /// before a page turn took them -- so another identity's page never
    /// takes them (`inputs_held_for_a_page_that_went_reach_no_other_page`).
    owner: Option<IdentityKey>,
}

impl PageInputs {
    /// Hold `input`, made on `owner`'s page, or refuse it at the cap.
    /// Inputs held for another identity's page are dropped first.
    pub(crate) fn push(&mut self, owner: &IdentityKey, input: CardsInput) -> bool {
        if self.owner.as_ref() != Some(owner) {
            self.queue.clear();
            self.owner = Some(owner.clone());
        }
        if self.queue.len() >= PAGE_INPUT_CAP {
            self.refused = self.refused.saturating_add(1);
            return false;
        }
        self.queue.push_back(input);
        true
    }

    /// The model shows `page`'s identity's page behind the front, or no
    /// such page: inputs held for any other are dropped.
    fn keep_for(&mut self, page: Option<&IdentityKey>) {
        if self.owner.is_some() && self.owner.as_ref() != page {
            self.queue.clear();
            self.owner = None;
        }
    }
}

/// A card page the identities' model opens and closes, rather than the
/// view: shown while the model says it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModelPage {
    /// Your identities (cards §5.1).
    Identities,
    /// The add form (identities §6.2), by where it was opened from.
    AddForm(AddFrom),
    /// An identity's page, opened from its row (identities §6.2 step 4):
    /// the card editor, for that identity.
    Page,
}

/// What tells the model the person left a page it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Leaving {
    /// An act of the identities.
    Identity(IdentityIntent),
    /// An act of the add form, which the form judges: leaving may ask
    /// first, or do nothing while Create runs.
    Add(AddIntent),
}

/// What the view told the identities' model of the front's own card
/// page ([`IdentityIntent::OwnCard`]): the identity shown, or `None` for
/// the page left.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OwnCardTold(Option<IdentityKey>);

impl ModelPage {
    /// The page the model shows now, if any: the form over the list.
    fn wanted(model: &UiModel) -> Option<Self> {
        let ids = model.identities();
        if let Some(form) = ids.add_form() {
            return Some(Self::AddForm(form.from()));
        }
        if ids.identity_page().is_some() {
            return Some(Self::Page);
        }
        ids.your_identities().map(|_| Self::Identities)
    }

    const fn cards_page(self) -> CardsPage {
        match self {
            Self::Identities => CardsPage::Identities,
            Self::AddForm(_) => CardsPage::AddIdentity,
            Self::Page => CardsPage::OwnCard,
        }
    }

    /// What tells the model the person left it.
    const fn close(self) -> Leaving {
        match self {
            Self::Identities => Leaving::Identity(IdentityIntent::CloseIdentities),
            Self::AddForm(_) => Leaving::Add(AddIntent::Leave),
            Self::Page => Leaving::Identity(IdentityIntent::ClosePage),
        }
    }

    /// What tells the model another page took the pane from it, or the
    /// person left it onward: an identity's page, over Your identities,
    /// leaves the list with it, since its own close returns to the list,
    /// which would then be opened again over the page the person went to
    /// (`a_save_held_then_contacts_saves_and_keeps_contacts`,
    /// `close_without_saving_on_the_front_page_goes_on_to_the_conversation`).
    const fn taken_over(self) -> Leaving {
        match self {
            Self::Page => Leaving::Identity(IdentityIntent::CloseIdentities),
            page => page.close(),
        }
    }
}

impl CardScreens {
    /// The ways back a card page was opened with -- to a proposal's link,
    /// to a share sheet -- forgotten whenever a card page opens: from the
    /// app options, from the share sheet, from a proposal's link. A page
    /// left some other way (another conversation chosen) keeps them only
    /// until then, and a later Back is that page's own (#440 F1).
    fn forget_returns(&mut self) {
        self.return_to_link = None;
        self.focus_link = None;
        self.return_to_share = None;
    }

    /// The conversation whose share sheet opened the card page shown, held
    /// as its way back: the page is over that conversation, and the sheet
    /// stands behind it.
    pub(crate) fn sheet_under(&self) -> Option<&ConversationKey> {
        self.return_to_share.as_ref().map(|(key, ..)| key)
    }

    /// The conversation whose proposal link opened the contact page shown,
    /// held as its way back: the page is over that conversation.
    pub(crate) fn link_under(&self) -> Option<&ConversationKey> {
        self.return_to_link.as_ref().map(|(key, ..)| key)
    }
}

impl View {
    /// The contact's name as the person saved it, or nothing to write.
    fn save_name(&mut self, model: &UiModel, id: String, typed: &str) -> Vec<Intent> {
        let Some(stored) = model.contact(&id).map(|c| c.name.clone()) else {
            return Vec::new();
        };
        let name = typed.trim().to_owned();
        // The field shows a stored name in its drawn form, a character
        // past the cluster bound one U+FFFD; that form, unedited, is
        // not a name the person gave, and saving it would replace the
        // one received (HUMAN-CHAT.md, Clusters: only a draft is
        // replaced).
        let drawn = interweave_human_ui_model::cluster::drawable(&stored);
        if drawn != stored && name == drawn.trim() {
            self.cards.contact_error.clear();
            return Vec::new();
        }
        if let Some(problem) = name_problem(&name) {
            text(problem.text()).clone_into(&mut self.cards.contact_error);
            self.focus_key("contact-name".to_owned());
            return Vec::new();
        }
        self.cards.contact_error.clear();
        vec![Intent::RenameContact {
            contact_id: id,
            name,
        }]
    }

    /// Take one card input: an intent for the model, or a page change.
    pub(crate) fn take_cards(&mut self, model: &UiModel, input: CardsInput) -> Vec<Intent> {
        let window = self.window.clone_strong();
        let by_button = matches!(input, CardsInput::Answer(_));
        match input {
            CardsInput::Answer(intent) | CardsInput::Swiped(intent) => {
                let offered = match &intent {
                    Intent::AcceptCard(row) | Intent::DeclineCard(row) => {
                        // A swipe is judged again here, on the row as the
                        // model holds it now: a card judged again into the
                        // same-name warning since the finger lifted accepts
                        // nothing (design section 5.4.4, #433 round 3 F1;
                        // `a_swiped_accept_is_refused_once_the_row_is_warned`).
                        let swipe_allows = by_button
                            || self
                                .shown
                                .as_ref()
                                .and_then(|key| {
                                    model.proposals(key).into_iter().find(|p| p.row == *row)
                                })
                                .is_some_and(|p| {
                                    let swipe = p.swipe();
                                    if matches!(intent, Intent::AcceptCard(_)) {
                                        swipe.accept
                                    } else {
                                        swipe.decline
                                    }
                                });
                        let offered = swipe_allows && model.card_actions(*row).contains(&intent);
                        // The row's own button: its answer moves focus
                        // whatever the focus id last said (swipe spec 7).
                        // A swipe claims nothing: focus moves only if it
                        // was inside the row.
                        if offered && by_button {
                            self.cards.pressed = Some(*row);
                        }
                        offered
                    }
                    _ => false,
                };
                return offered.then_some(intent).into_iter().collect();
            }
            CardsInput::KeyTryAgain => {
                self.cards.retrying = model.key_problem().cloned();
                return model.retry_key().into_iter().collect();
            }
            // The model judges it against the block it holds now: an
            // action no longer offered asks nothing.
            CardsInput::KeyReplace => {
                if let Some(key) = self.cards.key_owner.clone() {
                    self.identities
                        .queue(&self.shared, IdentityIntent::ReplaceAction(key));
                }
                return Vec::new();
            }
            CardsInput::ShareAgainDone => {
                if let Some(key) = self.cards.key_owner.clone() {
                    self.identities
                        .queue(&self.shared, IdentityIntent::ShareAgainDone(key));
                    // The list and Done go: what stands after it (section 8).
                    self.focus_key_after_draw(after_share_again(&self.window));
                }
                return Vec::new();
            }
            CardsInput::ShareAgainRow(at) => {
                return self.open_share_again_row(model, at);
            }
            CardsInput::RouteOpen(at) => return self.open_route(model, at),
            CardsInput::RouteRemove(at) => {
                // The model's own offer for the route as drawn: a row whose
                // contact changed since raises nothing.
                if let (Some(id), Some((peer, endpoint))) = (
                    self.cards.contact.clone(),
                    usize::try_from(at)
                        .ok()
                        .and_then(|i| self.cards.routes_drawn.get(i)),
                ) {
                    return model
                        .delete_route(&id, peer, endpoint)
                        .into_iter()
                        .collect();
                }
            }
            // Handed to the model as Move's own input, before this
            // (`View::route_move_event`).
            CardsInput::RouteMove(_) => {}
            CardsInput::CopyAlias => self.copy_alias(),
            CardsInput::OpenCardFromShare { from_offer, opener } => {
                let raised = self.take_cards(model, CardsInput::Open(Opened::OwnCard));
                // After the open, which forgets every earlier way back.
                self.cards.return_to_share =
                    self.shown.clone().map(|key| (key, from_offer, opener));
                return raised;
            }
            // Your card while its editor is open leaves nothing: the
            // editor stays with its changes, nothing is asked, and focus
            // goes where the page's opening puts it (design 5.2,
            // `your_card_while_its_editor_is_open_leaves_nothing`).
            CardsInput::Open(Opened::OwnCard)
                if self.page == crate::Page::Cards
                    && self.cards.page == Some(CardsPage::OwnCard) =>
            {
                self.focus_key_after_draw(CARDS_TITLE_FOCUS.to_owned());
            }
            CardsInput::Open(opened) => {
                // Opened from outside the cards, the page's title is a
                // control this render makes.
                let from_outside = self.page != crate::Page::Cards;
                self.forget_page();
                let page = match opened {
                    Opened::Contacts => CardsPage::Contacts,
                    Opened::OwnCard => CardsPage::OwnCard,
                };
                self.page = crate::Page::Cards;
                self.cards.page = Some(page);
                self.cards.contact = None;
                self.cards.contact_drawn = None;
                self.cards.own_drawn = None;
                self.cards.own_errors = (String::new(), String::new());
                window.set_cards_page(page);
                self.focus_new_control(CARDS_TITLE_FOCUS.to_owned(), from_outside);
                // The editor opens on the card as saved, with no line a
                // Save of an earlier editor left.
                if page == CardsPage::OwnCard && editor_held(model) {
                    return vec![Intent::ForgetOwnPhoto];
                }
            }
            // The page a Move or its Undo opened: Back to the Contacts list
            // (contact-cards design section 6.3).
            CardsInput::Close
                if self.cards.landed.is_some() && self.cards.page == Some(CardsPage::Contact) =>
            {
                self.cards.landed = None;
                return self.take_cards(model, CardsInput::Open(Opened::Contacts));
            }
            input @ (CardsInput::Close | CardsInput::CloseOnward) => {
                let onward = matches!(input, CardsInput::CloseOnward);
                if onward {
                    self.cards.forget_returns();
                }
                // The form's leaving is the form's: it may ask first, or
                // do nothing while Create runs, so the page stays until
                // the model closes it.
                if let Some(ModelPage::AddForm(_)) = self.leave_model_page(onward) {
                    return Vec::new();
                }
                let own = self.cards.page == Some(CardsPage::OwnCard);
                self.close_cards(&window);
                self.return_from_cards(&window, false);
                if own {
                    // A photo chosen or removed and not saved goes with
                    // the editor, and the line its last Save left.
                    let forget = editor_held(model).then_some(Intent::ForgetOwnPhoto);
                    return std::iter::once(Intent::CloseKeyStep)
                        .chain(forget)
                        .collect();
                }
            }
            CardsInput::Contact(id) => {
                if model.contact(&id).is_some() {
                    self.open_contact_with_photo(model, &window, id);
                }
            }
            CardsInput::ProposalContact(handle, note) => {
                let id = self
                    .shared
                    .borrow()
                    .cards
                    .links
                    .get(&(handle, note))
                    .cloned();
                let row = self
                    .cards
                    .drawn_rows
                    .iter()
                    .find(|(_, drawn)| **drawn == (handle, false))
                    .map(|(row, _)| *row);
                if let (Some(id), Some(row), Some(key)) = (id, row, self.shown.clone())
                    && model.contact(&id).is_some()
                {
                    self.cards.forget_returns();
                    self.cards.return_to_link = Some((key, row, note));
                    self.page = crate::Page::Cards;
                    self.open_contact_with_photo(model, &window, id);
                }
            }
            CardsInput::SaveName(id, typed) => return self.save_name(model, id, &typed),
            CardsInput::RemoveContactPhoto(id) => {
                // A stored photo, read or not: one that cannot be read is
                // still offered for removal (start-window section 11).
                if model.contact_has_photo(&id) {
                    return vec![Intent::SetContactPhoto {
                        contact_id: id,
                        photo: PhotoEdit::Remove,
                    }];
                }
            }
            CardsInput::DeleteContact(id) => {
                if let Some(intent) = model.delete_contact(&id) {
                    self.cards.page = Some(CardsPage::Contacts);
                    self.cards.contact = None;
                    window.set_cards_page(CardsPage::Contacts);
                    // Until the list is drawn without it, the page's back
                    // arrow; then its first row.
                    self.focus_key_after_draw("close-cards".to_owned());
                    self.cards.deleted = Some(id);
                    return vec![intent];
                }
            }
            CardsInput::SaveOwn(given, surname) => {
                return self.save_own(model, &given, &surname, true);
            }
            photo @ (CardsInput::RemoveOwnPhoto
            | CardsInput::ChoosePhoto
            | CardsInput::PhotoPicked(..)) => return self.take_own_photo(model, photo),
            CardsInput::Share(key, without_photo) => {
                // Shared for the conversation still shown, by the
                // model's own offer, in the form the sheet showed; a
                // second while one runs asks nothing, and the sheet is
                // held from the press until the Share's ending
                // (`render_share`). A sheet a render closed between the
                // press and this take sends nothing: its Share would go
                // from a sheet no longer up.
                if self.shown.as_ref() == Some(&key)
                    && self.cards.share_following == SheetShare::Idle
                    && window.get_share_open()
                {
                    let intent = if without_photo {
                        model.share_card_without_photo(&key)
                    } else {
                        model.share_card(&key)
                    };
                    if let Some(intent) = intent {
                        self.cards.share_following = SheetShare::Following;
                        return vec![intent];
                    }
                }
                // Refused: the press's hold goes with it, as no render
                // may follow a take that asks nothing.
                window.set_share_pressed(false);
            }
        }
        Vec::new()
    }

    /// The own card editor's photo (contact-cards design 5.2).
    fn take_own_photo(&mut self, model: &UiModel, input: CardsInput) -> Vec<Intent> {
        let input = {
            let mut shared = self.shared.borrow_mut();
            let drawn = &mut shared.cards;
            if drawn.changes_own_photo(&Input::Cards(input.clone())) {
                drawn.own_photo_taken = true;
            }
            match input {
                // Not the answer the editor waits on: an earlier request's,
                // or one made before the editor closed.
                CardsInput::PhotoPicked(request, _) if drawn.photo_request != Some(request) => {
                    return Vec::new();
                }
                CardsInput::PhotoPicked(..) => {
                    drawn.photo_request = None;
                    input
                }
                input => input,
            }
        };
        // The add form's photo is the form's: the picker's answer goes to
        // it as an act, prepared by the root for no identity (§6.2).
        if self.cards.page == Some(CardsPage::AddIdentity) {
            match input {
                CardsInput::PhotoPicked(_, picked) => {
                    self.focus_key("add-choose-photo".to_owned());
                    if let Some(chosen) = picked {
                        self.add_forms
                            .queue(&self.shared, AddIntent::ChoosePhoto(chosen));
                    }
                }
                CardsInput::ChoosePhoto => {
                    let request = PhotoRequest(
                        PHOTO_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1,
                    );
                    self.shared.borrow_mut().cards.photo_request = Some(request);
                    self.pick_photo(request);
                }
                _ => {}
            }
            return Vec::new();
        }
        if self.cards.page != Some(CardsPage::OwnCard) {
            return Vec::new();
        }
        // While a Save runs the photo's buttons are not operable, and a
        // picker's answer that comes meanwhile is dropped, focus staying on
        // Save: what is written is what the person saw when they chose it
        // (design 5.2, "While Save runs";
        // `a_save_keeps_the_editor_open_until_it_is_written`).
        if self.cards.own_save_view == EditorSave::Following {
            return Vec::new();
        }
        match input {
            // An unsaved change, which Save writes: Add a photo takes Change
            // photo's place, and focus.
            CardsInput::RemoveOwnPhoto if edit_photo(model).is_some() => {
                self.focus_key_after_draw("own-choose-photo".to_owned());
                vec![Intent::RemoveOwnPhoto]
            }
            CardsInput::ChoosePhoto => {
                let request = PhotoRequest(
                    PHOTO_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1,
                );
                self.shared.borrow_mut().cards.photo_request = Some(request);
                self.pick_photo(request);
                Vec::new()
            }
            // Focus is on the button that opened the picker, chosen or
            // not; a cancel changes nothing.
            CardsInput::PhotoPicked(_, picked) => {
                self.focus_key("own-choose-photo".to_owned());
                picked.map(Intent::ChooseOwnPhoto).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }

    /// The platform's photo picker: the root's, else the desktop's file
    /// dialog on a thread of its own, whose answer comes back as
    /// [`CardsInput::PhotoPicked`]. With neither, nothing opens; the page
    /// then offers no control that asks.
    fn pick_photo(&self, request: PhotoRequest) {
        if let Some(pick) = self.cards.photo_picker.as_ref() {
            pick(PhotoPick::Open(request));
        } else {
            self.pick_photo_file(request);
        }
    }

    /// The identity in front changed ([`View::front_changed`]): a card
    /// page of one identity -- Contacts, a contact, the card editor --
    /// closes with its ways back, while the profile's pages stay: Your
    /// identities and the add form. An identity's page opened from its
    /// row is the model's, which the switch closed
    /// (`Identities::switch`); the render after this one shows what is
    /// under it. The card editor -- the front's own, opened from Your
    /// card or a share sheet, which a second identity held meanwhile
    /// leaves open -- closes as its Back closes it: its key step and an
    /// unsaved photo let go in `left`, the old front's model, through
    /// `leaving` (`a_switch_closes_the_card_editor_as_its_back_does`).
    /// True when the pane is left with no page.
    pub(crate) fn front_changed_cards(
        &mut self,
        left: &UiModel,
        leaving: &mut Vec<ViewEvent>,
    ) -> bool {
        let model_page = self.cards.model_shown == Some(ModelPage::Page);
        match self.cards.page {
            Some(CardsPage::Identities | CardsPage::AddIdentity) => false,
            Some(CardsPage::OwnCard) if model_page => false,
            page => {
                if page == Some(CardsPage::OwnCard) {
                    leaving.push(ViewEvent::Intent(Intent::CloseKeyStep));
                    if editor_held(left) {
                        leaving.push(ViewEvent::Intent(Intent::ForgetOwnPhoto));
                    }
                }
                self.forget_page();
                let window = self.window.clone_strong();
                self.close_cards(&window);
                true
            }
        }
    }

    /// A card page opening in place of the one shown: the ways back are
    /// forgotten, and what an editor before it asked the picker is
    /// dropped.
    fn forget_page(&mut self) {
        self.abandon_photo_pick();
        self.cards.forget_returns();
    }

    /// The editor's Save: the card's input rules first, whose problems
    /// show under their fields when the editor is `shown`; then, if
    /// `shown`, the editor stays open showing the Save under way, focus on
    /// Save, until the model says how it ended ([`Self::render_own_save`];
    /// design 5.2, "While Save runs"). A Save while one runs asks nothing.
    /// Not shown -- a Save held for a page the person has since left --
    /// the save goes on, its key step closed with the page, and nothing
    /// the person sees now changes.
    fn save_own(
        &mut self,
        model: &UiModel,
        given: &str,
        surname: &str,
        shown: bool,
    ) -> Vec<Intent> {
        // A second activation does nothing: not even the input rules,
        // whose lines would change what the person saw when they chose it
        // (`a_save_keeps_the_editor_open_until_it_is_written`).
        if shown
            && (self.cards.own_save_view == EditorSave::Following
                || model.own_save() == OwnSaveState::Saving)
        {
            return Vec::new();
        }
        let given = given.trim().to_owned();
        let surname = surname.trim().to_owned();
        let given_problem = name_problem(&given);
        let surname_problem = (!surname.is_empty())
            .then(|| name_problem(&surname))
            .flatten();
        if given_problem.is_some() || surname_problem.is_some() {
            if shown {
                self.cards.own_errors = (
                    given_problem.map_or_else(String::new, |p| text(p.text()).to_owned()),
                    surname_problem.map_or_else(String::new, |p| text(p.text()).to_owned()),
                );
                let first = if given_problem.is_some() {
                    "own-given"
                } else {
                    "own-surname"
                };
                self.focus_key(first.to_owned());
            }
            return Vec::new();
        }
        if shown {
            self.cards.own_errors = (String::new(), String::new());
        }
        if model.identity().is_none() {
            return Vec::new();
        }
        let save = Intent::SetOwnCard {
            name: given,
            surname: (!surname.is_empty()).then_some(surname),
            photo: model.own_photo_edit(),
        };
        if shown {
            // Followed until it ends; focus on Save, which keeps it while
            // the controls around it go inert -- a Save chosen by Enter in
            // a field would otherwise lose it with the field.
            self.cards.own_save_view = EditorSave::Following;
            self.focus_key("own-save".to_owned());
            return vec![save];
        }
        vec![save, Intent::CloseKeyStep]
    }

    /// The editor's Save as the model holds it (design 5.2, "While Save
    /// runs, and a Save that writes nothing"), drawn from `model`, the
    /// editor's own -- the front's, or that of the identity whose page is
    /// behind it ([`View::render_page`]). A Save this editor follows ends
    /// once: written, the editor closes as a valid Save closed it before
    /// its write was waited for -- or the way of leaving chosen meanwhile
    /// acts in its place -- and the model is owed its letting go
    /// ([`Self::take_own_save_owed`]); not written, focus goes to the line
    /// above Save, or the photo's button after a photo that cannot be
    /// used, unless a way of leaving was held, which asks first. Not
    /// followed in a render the take makes before the model has the Save
    /// ([`CardScreens::rendering_in_take`]).
    fn render_own_save(&mut self, model: &UiModel, window: &AppWindow) {
        let shown = self.page == crate::Page::Cards && self.cards.page == Some(CardsPage::OwnCard);
        let state = model.own_save();
        // Where the last ending put focus, asked one render after the one
        // that set the line: a Save refused at once ends while Save's own
        // focus request is still pending, which the ending's would only
        // replace -- one bump, which a control made in the same render
        // does not see (desktop-e2e's card_save.rs,
        // `a_save_the_store_refuses_leaves_the_editor_open_with_its_line`).
        // The line exists only once the window has drawn it, and an ending
        // the facade's clock decides (5 s held, 30 s for a photo) comes to
        // an idle window, where both of `focus_key_after_draw`'s bumps
        // passed before that frame in about half of CI's runs: asked again
        // until focus moves (`View::focus_new_control`; card_save.rs'
        // `a_save_held_from_its_write_ends_at_5_seconds_and_is_never_written`
        // and `a_save_whose_photo_is_slow_ends_at_30_seconds_and_not_before`).
        if let EditorSave::FocusOwed(to) = self.cards.own_save_view {
            self.cards.own_save_view = EditorSave::Idle;
            if shown {
                self.focus_new_control(to.to_owned(), true);
            }
        }
        let following = self.cards.own_save_view == EditorSave::Following;
        if !shown {
            self.cards.own_save_view = EditorSave::Idle;
        } else if state == OwnSaveState::Saving {
            // One the editor did not start -- a Save held for a page left,
            // the editor opened again -- is followed as its own.
            self.cards.own_save_view = EditorSave::Following;
        } else if following && !self.cards.rendering_in_take {
            self.cards.own_save_view = EditorSave::Idle;
            match state {
                OwnSaveState::Saved => self.own_save_written(window),
                OwnSaveState::NotSaved(line) => {
                    let to = if line.text == NotSavedText::Photo && self.photo_choosable() {
                        "own-choose-photo"
                    } else {
                        "own-not-saved"
                    };
                    if !window.invoke_own_save_ended(false, to.into()) {
                        self.cards.own_save_view = EditorSave::FocusOwed(to);
                        self.wake_after(std::time::Duration::ZERO);
                    }
                }
                // Refused before it ran: nothing to end.
                OwnSaveState::Idle | OwnSaveState::Saving => {}
            }
        }
        let saving = shown && self.cards.own_save_view == EditorSave::Following;
        window.set_own_saving(saving);
        window.set_own_saving_label(text(UiText::CardSaving).into());
        let line = match state {
            OwnSaveState::NotSaved(line) if shown && !saving => text(line.text.text()),
            _ => "",
        };
        window.set_own_not_saved(line.into());
    }

    /// A Save the editor followed was written: the model is owed the
    /// editor's letting go, and the way of leaving held while it ran acts,
    /// else the editor closes back to where it was opened from, as Back
    /// closes it, focus as "On a valid Save" says (design 5.2).
    fn own_save_written(&mut self, window: &AppWindow) {
        self.cards.own_save_owed = Some(self.cards.behind);
        if window.invoke_own_save_ended(true, SharedString::new()) {
            return;
        }
        // A back way: an identity's page returns to Your identities on its
        // row, as its Back does
        // (`a_valid_save_on_a_page_behind_returns_to_its_row`).
        self.leave_model_page(false);
        window.invoke_cards_left();
        self.close_cards(window);
        self.return_from_cards(window, true);
    }

    /// What a written Save owes the editor's model once it closed --
    /// its key step closed with the page, as on Back, and its Save state
    /// let go, so no editor opened later starts from it -- taken by the
    /// take of the model it was drawn from: the front's
    /// (`behind` false, [`View::take_events`]) or the page's behind it.
    pub(crate) fn take_own_save_owed(&mut self, behind: bool) -> Vec<ViewEvent> {
        if self.cards.own_save_owed != Some(behind) {
            return Vec::new();
        }
        self.cards.own_save_owed = None;
        vec![
            ViewEvent::Intent(Intent::CloseKeyStep),
            ViewEvent::Intent(Intent::ForgetOwnPhoto),
        ]
    }

    /// The editor closing: the request it waits on, if any, is no longer
    /// wanted. The desktop's file dialog cannot be called back; its answer
    /// is dropped when it comes.
    fn abandon_photo_pick(&self) {
        let waited = self.shared.borrow_mut().cards.photo_request.take();
        if waited.is_some()
            && let Some(pick) = self.cards.photo_picker.as_ref()
        {
            pick(PhotoPick::Abandon);
        }
    }

    /// The desktop's file dialog, on a thread of its own.
    #[cfg(not(feature = "desktop"))]
    #[allow(clippy::unused_self, reason = "the desktop build's has a self to use")]
    const fn pick_photo_file(&self, _: PhotoRequest) {}

    /// The desktop's file dialog, on a thread of its own.
    #[cfg(feature = "desktop")]
    fn pick_photo_file(&self, request: PhotoRequest) {
        {
            let slot = std::sync::Arc::clone(&self.shared.borrow().photo_pick);
            let window = slint::ComponentHandle::as_weak(&self.window);
            let filter = text(UiText::CodeImageFilter).to_owned();
            let answer = move |picked: Option<Vec<u8>>| {
                if let Ok(mut held) = slot.lock() {
                    *held = Some(CardsInput::PhotoPicked(request, picked));
                }
                let _ = window.upgrade_in_event_loop(|w| w.invoke_own_photo_picked_done());
            };
            let spawned = std::thread::Builder::new()
                .name("photo-dialog".to_owned())
                .spawn(move || answer(crate::scan_images::photo_file(&filter)));
            if spawned.is_err() {
                enqueue(
                    &self.shared,
                    Input::Cards(CardsInput::PhotoPicked(request, None)),
                );
            }
        }
    }

    /// Whether this build can choose a photo: the root's picker, or the
    /// desktop's file dialog.
    pub(crate) fn photo_choosable(&self) -> bool {
        self.cards.photo_picker.is_some() || cfg!(feature = "desktop")
    }

    /// The contacts whose avatars the card pages show now: the Contacts
    /// rows in view while the list is drawn, the contact whose page is
    /// open or waited for. What a page no longer draws is not among them,
    /// however its rows went (`leaving_contacts_hides_the_avatars_it_showed`).
    pub(crate) fn avatars_shown(&self) -> HashSet<String> {
        let shared = self.shared.borrow();
        let mut shown = HashSet::new();
        match self.cards.page {
            Some(CardsPage::Contacts) => {
                shown.extend(
                    shared
                        .window_view
                        .contact_rows
                        .iter()
                        .filter_map(|h| shared.cards.contacts.get(h).cloned()),
                );
            }
            Some(CardsPage::Contact) => shown.extend(self.cards.contact.clone()),
            _ => {}
        }
        shown.extend(self.cards.contact_waiting.clone());
        shown
    }

    /// Open a contact's page with its photo: one not read yet is asked,
    /// and the page waits for it, with no loading state, so it opens on the
    /// photo when the photo can be read (start-window section 11;
    /// `a_contact_page_waits_for_its_photo_and_an_unreadable_one_keeps_remove_photo`).
    fn open_contact_with_photo(&mut self, model: &UiModel, window: &AppWindow, id: String) {
        if model.contact_photo(&id) == PhotoState::Initials {
            self.cards.trust_read_owed = Some(id.clone());
            self.cards.contact_waiting = Some(id);
        } else {
            self.cards.contact_waiting = None;
            self.open_contact(window, id);
        }
    }

    /// Show contact `id`'s page, focus on its back arrow.
    fn open_contact(&mut self, window: &AppWindow, id: String) {
        self.cards.page = Some(CardsPage::Contact);
        self.cards.contact = Some(id);
        self.cards.contact_drawn = None;
        self.cards.routes_said = None;
        self.cards.trust_read_owed = self.cards.contact.clone();
        self.cards.landed = None;
        window.set_route_menu(-1);
        self.cards.contact_error.clear();
        window.set_cards_page(CardsPage::Contact);
        // A contact's link in a conversation opens the cards over it: the
        // back arrow is then a control this render makes
        // ([`View::focus_new_control`]).
        self.focus_new_control("close-cards".to_owned(), true);
    }

    /// Where the card pages return to once closed -- by Back, or by a
    /// valid Save when `saved`: a contact a proposal's link opened goes
    /// back to that link, in its conversation, and a card page the share
    /// sheet opened to that sheet (design sections 5.2, 5.3, 9), focus on
    /// the sheet's control that opened it (section 9: "a card saved"),
    /// except after Add your name's Save: the card is named then, Add
    /// your name goes, and the sheet's opening rule puts focus on Cancel
    /// ahead of the Share the name brings, never on it
    /// (tests/cards.rs `add_your_name_returns_to_the_sheet_on_back_and_on_save`).
    fn return_from_cards(&mut self, window: &AppWindow, saved: bool) {
        if let Some((key, row, note)) = self.cards.return_to_link.take()
            && self.shown.as_ref() == Some(&key)
        {
            window.set_list_shown(false);
            self.cards.focus_link = Some((row, note));
        }
        if let Some((key, from_offer, opener)) = self.cards.return_to_share.take()
            && self.shown.as_ref() == Some(&key)
        {
            let back = if saved && opener == SHARE_CREATE_FOCUS {
                SHARE_CANCEL_FOCUS.to_owned()
            } else {
                opener
            };
            window.set_share_focus_back(back.into());
            window.set_share_from_offer(from_offer);
            window.set_share_open(true);
        }
    }

    fn close_cards(&mut self, window: &AppWindow) {
        self.abandon_photo_pick();
        self.page = crate::Page::Conversation;
        self.cards.page = None;
        self.cards.contact = None;
        self.cards.landed = None;
        window.set_cards_page(CardsPage::None);
        window.set_contact_menu_open(false);
        window.set_route_menu(-1);
        window.set_own_discard_open(false);
        // A way of leaving held while a Save ran goes with the editor.
        window.set_own_held_then(-1);
    }

    /// The focus key a contact's focus target names on the card page
    /// drawn, if it is drawn: the Contacts list's first row, else its
    /// empty text (contact-cards section 9); a contact's row; a contact
    /// page's back arrow; its Remove photo.
    pub(crate) fn contact_focus(&self, focus: &FocusTarget) -> Option<String> {
        let shared = self.shared.borrow();
        let drawn = &shared.cards;
        let page = self.cards.page;
        match focus {
            FocusTarget::Contacts => (page == Some(CardsPage::Contacts)).then(|| {
                drawn
                    .contacts
                    .keys()
                    .min()
                    .map_or_else(|| "contacts-empty".to_owned(), |h| format!("contact:{h}"))
            }),
            // The restored row on the Contacts list; where the list is not
            // the page shown (the snackbar lives on a contact page too),
            // the title of the page shown, which does not change
            // (contact-cards section 9, "Undo of Delete contact").
            FocusTarget::Contact(id) => match page {
                Some(CardsPage::Contacts) => drawn
                    .contacts
                    .iter()
                    .find(|(_, c)| *c == id)
                    .map(|(h, _)| format!("contact:{h}")),
                Some(CardsPage::Contact) => Some(CARDS_TITLE_FOCUS.to_owned()),
                _ => None,
            },
            // The page a Move landed on: its title (F20).
            FocusTarget::ContactPage(id) => (page == Some(CardsPage::Contact)
                && self.cards.contact.as_ref() == Some(id))
            .then(|| {
                if matches!(&self.cards.landed, Some(Landed::Target(t)) if t == id) {
                    CARDS_TITLE_FOCUS.to_owned()
                } else {
                    "close-cards".to_owned()
                }
            }),
            FocusTarget::ContactRemovePhoto(id) => (page == Some(CardsPage::Contact)
                && self.cards.contact.as_ref() == Some(id))
            .then(|| "contact-remove-photo".to_owned()),
            // A route row's controls, by the route, while its row is drawn:
            // the rows are drawn before focus is placed.
            FocusTarget::RouteOpen {
                contact_id,
                peer,
                endpoint,
            }
            | FocusTarget::RouteMenu {
                contact_id,
                peer,
                endpoint,
            } => {
                let route = (peer.clone(), endpoint.clone());
                let handle = (page == Some(CardsPage::Contact)
                    && self.cards.contact.as_ref() == Some(contact_id)
                    && self.cards.routes_drawn.contains(&route))
                .then(|| self.cards.route_handles.handle_of(&route))
                .flatten()?;
                Some(if matches!(focus, FocusTarget::RouteOpen { .. }) {
                    format!("route-open:{handle}")
                } else {
                    format!("route-menu:{handle}")
                })
            }
            // The title of the card page shown (F16).
            FocusTarget::CardsTitle => {
                matches!(page, Some(CardsPage::Contact | CardsPage::Contacts))
                    .then(|| CARDS_TITLE_FOCUS.to_owned())
            }
            _ => None,
        }
    }

    /// Tell the model the person left `page`.
    fn tell_left(&self, page: ModelPage) {
        self.tell(page.close());
    }

    /// The view closing the card page it shows: when that page is one the
    /// identities' model shows, the model is told now which way the
    /// person went -- a back way (the back arrow, Back, Escape, a valid
    /// Save) as the page's close, an onward way (Close without saving's
    /// go-on, the root's Chats) as another page taking the pane -- and,
    /// but for the add form, whose leaving is the form's, is not shown it
    /// again meanwhile. The render's take-over arm is left only the
    /// take-overs no close told. Returns the page told, if any.
    fn leave_model_page(&mut self, onward: bool) -> Option<ModelPage> {
        let page = self
            .cards
            .model_shown
            .filter(|page| self.cards.page == Some(page.cards_page()))?;
        if !matches!(page, ModelPage::AddForm(_)) {
            self.cards.model_leaving = true;
        }
        if onward {
            self.tell_taken_over(page);
        } else {
            self.tell_left(page);
        }
        Some(page)
    }

    /// Tell the identities' model whether the front's own card page shows
    /// -- the card editor on the pane with no identity's page of Your
    /// identities drawn in it -- each time that differs from what the
    /// model holds: whichever way the page opened or was left (Your card,
    /// a share sheet's Open your card, Back, another page, a switch), the
    /// first render after it tells the change, once while the model has
    /// not applied it. `KeyReplaceRefused` on that page is shown while it is
    /// open and gone once it is left (identity-key §5.4; the desktop's
    /// `a_refusal_on_your_card_is_gone_when_your_card_opens_again`).
    fn tell_own_card(&mut self, model: &UiModel) {
        let open = self.page == crate::Page::Cards
            && self.cards.page == Some(CardsPage::OwnCard)
            && self.cards.model_shown != Some(ModelPage::Page);
        let shown = model
            .identity()
            .filter(|_| open)
            .map(|own| IdentityKey::new(own.endpoint.as_str()));
        if model.identities().own_card() == shown.as_ref() {
            self.cards.own_card_told = None;
        } else if self.cards.own_card_told.as_ref().map(|t| &t.0) != Some(&shown) {
            self.cards.own_card_told = Some(OwnCardTold(shown.clone()));
            self.identities
                .queue(&self.shared, IdentityIntent::OwnCard(shown));
        }
    }

    /// Tell the model another page took the pane from `page`.
    fn tell_taken_over(&self, page: ModelPage) {
        self.tell(page.taken_over());
    }

    fn tell(&self, leaving: Leaving) {
        match leaving {
            Leaving::Identity(intent) => self.identities.queue(&self.shared, intent),
            Leaving::Add(intent) => self.add_forms.queue(&self.shared, intent),
        }
    }

    /// Show the card page the identities' model shows, and close one it no
    /// longer does. A page the person left by the view -- its back arrow,
    /// Back, Escape or a valid Save, an onward way (Close without saving's
    /// go-on, the root's Chats), or another page taking the pane -- has its
    /// close asked of the model once ([`Self::leave_model_page`], or the
    /// take-over arm below for a take-over no close told), and is not
    /// opened again until the model shows another
    /// (`the_list_closes_when_another_page_takes_the_pane`,
    /// `every_close_of_the_page_the_dialog_was_on_tells_the_model_the_way`).
    /// A page the model itself stops showing -- a Remove done, an identity
    /// that left by the rule, landing on the list or on Chats (cards §5.2,
    /// "Where it lands") -- is closed here, nothing told; the Remove
    /// dialog over a page is the model's and closes nothing of the page.
    fn render_model_pages(&mut self, model: &UiModel, window: &AppWindow) {
        let showing = |view: &Self, page: ModelPage| {
            view.page == crate::Page::Cards && view.cards.page == Some(page.cards_page())
        };
        self.cards.opened_now = None;
        let wanted = ModelPage::wanted(model);
        if let Some(form @ ModelPage::AddForm(_)) = self.cards.model_shown
            && !matches!(wanted, Some(ModelPage::AddForm(_)))
            && self.add_form_went_onward()
            && showing(self, form)
            && window.invoke_add_form_went()
        {
            // The form was let go after a way of leaving that puts another
            // page in its place, which is now going on: the list it was
            // opened over is left with it, as the list is when any page
            // takes the pane, and not opened for the renders before the
            // way's page is taken
            // (`another_page_from_a_filled_add_form_asks_and_goes_on_after_close_without_saving`).
            self.cards.model_shown = wanted;
            self.cards.model_leaving = wanted.is_some();
            if let Some(page) = wanted {
                self.tell_taken_over(page);
            }
            return;
        }
        match wanted {
            None => {
                match self.cards.model_shown.take() {
                    // A form opened from the card editor returns to it
                    // (`BackToCard`), focus on the overflow that opened
                    // it, or on the title once that holds no item (F28).
                    Some(page @ ModelPage::AddForm(AddFrom::Card)) if showing(self, page) => {
                        // A pick the form waits on is the form's, never
                        // the editor's it returns to: its answer reaches
                        // no editor (`a_pick_left_on_a_form_from_the_card_editor_is_abandoned`).
                        // Not `forget_page`: Back keeps the editor's ways
                        // back.
                        self.abandon_photo_pick();
                        self.cards.page = Some(CardsPage::OwnCard);
                        self.cards.own_drawn = None;
                        self.cards.own_errors = (String::new(), String::new());
                        window.set_cards_page(CardsPage::OwnCard);
                        let ids = model.identities();
                        let to =
                            if ids.editor_overflow().is_some() || !ids.editor_items().is_empty() {
                                crate::identities::OVERFLOW_FOCUS
                            } else {
                                CARDS_TITLE_FOCUS
                            };
                        // The editor's page is made by this render, and so
                        // may be the overflow ([`View::focus_new_control`]).
                        self.focus_new_control(to.to_owned(), true);
                    }
                    Some(page) if showing(self, page) => {
                        window.invoke_cards_left();
                        self.close_cards(window);
                    }
                    _ => {}
                }
                self.cards.model_leaving = false;
            }
            Some(page) if showing(self, page) => {
                self.cards.model_leaving = false;
                self.cards.model_shown = Some(page);
            }
            // The add form is never marked left here: a way off it asks
            // the model first (app.slint's `ask-before-leaving`), and a
            // page that took the pane without asking gives it back to the
            // form while the model holds it, which the arm below opens
            // again with what it held, so it is never held unseen
            // (`a_page_taking_the_pane_unasked_gives_it_back_to_the_add_form`).
            Some(page)
                if self.cards.model_shown == Some(page)
                    && !matches!(page, ModelPage::AddForm(_)) =>
            {
                // Not shown and not told: every close the view makes tells
                // its way at once (`View::leave_model_page`), so what is
                // left is another page that took the pane, an onward way.
                if !std::mem::replace(&mut self.cards.model_leaving, true) {
                    self.tell_taken_over(page);
                }
            }
            Some(page) => {
                // Back from a form opened from the list: on Add, which
                // opened it; Done's own focus request comes after this
                // and replaces it (F6).
                if self.cards.model_shown == Some(ModelPage::AddForm(AddFrom::Identities))
                    && page == ModelPage::Identities
                {
                    // The list, and its Add, are made by this render
                    // ([`View::focus_new_control`]).
                    self.focus_new_control("identities-add".to_owned(), true);
                }
                self.forget_page();
                self.page = crate::Page::Cards;
                self.cards.page = Some(page.cards_page());
                self.cards.contact = None;
                self.cards.contact_drawn = None;
                self.cards.own_drawn = None;
                window.set_cards_page(page.cards_page());
                window.set_list_shown(false);
                self.cards.model_shown = Some(page);
                self.cards.model_leaving = false;
                self.cards.opened_now = Some(page);
                if page == ModelPage::Page {
                    // The page opens on its title, as Your card does, and
                    // with the form's values Done did not save (F9).
                    self.cards.own_errors = (String::new(), String::new());
                    self.cards.page_unsaved =
                        model.identities().identity_page().and_then(|p| p.unsaved);
                    self.focus_page_control(CARDS_TITLE_FOCUS.to_owned());
                }
            }
        }
    }

    /// What an identity's page shows over the editor (identities §6.2
    /// step 4): whose it is, its back arrow's name, its alias and Copy.
    /// Whether the page is of an identity behind the front, whose editor
    /// [`View::render_page`] draws from its own model.
    fn render_page_extras(&mut self, model: &UiModel, window: &AppWindow) {
        let modelled = model.identities().identity_page();
        // Held inputs wait for the page they were made on while the model
        // still shows it, though the view may have left it meanwhile
        // (its close is told the model only now): a Save made before
        // another page took the pane is still that identity's.
        self.cards.page_inputs.keep_for(
            modelled
                .as_ref()
                .filter(|p| p.not_in_front.is_some())
                .map(|p| &p.key),
        );
        let page = modelled.filter(|_| self.cards.page == Some(CardsPage::OwnCard));
        self.cards.behind = page.as_ref().is_some_and(|p| p.not_in_front.is_some());
        self.cards.behind_key = page
            .as_ref()
            .filter(|_| self.cards.behind)
            .map(|p| p.key.clone());
        self.cards.page_alias = page
            .as_ref()
            .and_then(|p| p.alias.as_ref().map(|a| a.alias.clone()));
        let said = |s: Option<&interweave_human_ui_model::Said>| {
            s.map(interweave_human_ui_model::Said::english)
                .unwrap_or_default()
        };
        window.set_page_back(page.as_ref().map_or("", |p| text(p.back)).into());
        window.set_page_subtitle(page.as_ref().map_or("", |p| p.subtitle.as_str()).into());
        window.set_page_not_in_front(
            said(page.as_ref().and_then(|p| p.not_in_front.as_ref())).into(),
        );
        let alias = page.as_ref().and_then(|p| p.alias.as_ref());
        window.set_page_alias_line(said(alias.map(|a| &a.said)).into());
        window.set_page_copy(alias.map_or("", |a| text(a.copy)).into());
        window.set_page_copy_name(alias.map_or("", |a| text(a.copy_name)).into());
        self.render_overflow(model, window, page.as_ref());
    }

    /// The card page's overflow (cards §5.2) and its lines about the
    /// default: an identity's page's own, else -- the card editor, the
    /// page of the identity in front -- Add another identity with one held
    /// and the front's items. A partly removed identity's page draws
    /// `KeyMissing` and no field (identities §7).
    fn render_overflow(
        &self,
        model: &UiModel,
        window: &AppWindow,
        page: Option<&interweave_human_ui_model::IdentityPageView>,
    ) {
        let ids = model.identities();
        let shown = self.cards.page == Some(CardsPage::OwnCard);
        let entry = |item: &interweave_human_ui_model::OverflowItem| OverflowEntry {
            text: text(item.text).into(),
            enabled: !item.disabled,
            key: crate::identities::item_key(item.item).into(),
        };
        // The editor is the front's page with two or more held: its lines
        // are that page's. With one held, only its own (field 4 shows with
        // two or more, cards §5.2).
        let editor_page = (ids.held().len() > 1).then(|| ids.editor_page()).flatten();
        let (items, changing, key, lines) = if let Some(p) = page {
            (
                p.overflow.iter().map(entry).collect::<Vec<_>>(),
                p.changing.clone(),
                Some(p.key.clone()),
                Some(p.clone()),
            )
        } else {
            let mut items: Vec<OverflowEntry> = ids
                .editor_overflow()
                .map(|t| OverflowEntry {
                    text: text(t).into(),
                    enabled: !ids.editor_overflow_disabled(),
                    key: crate::identities::ADD_ANOTHER_ITEM.into(),
                })
                .into_iter()
                .collect();
            items.extend(ids.editor_items().iter().map(entry));
            (
                items,
                ids.editor_changing(),
                ids.front().cloned(),
                editor_page,
            )
        };
        let (items, changing) = if shown {
            (items, changing)
        } else {
            (Vec::new(), None)
        };
        self.identities.set_overflow_key(key.filter(|_| shown));
        // In place while the count holds: a menu item made again loses the
        // focus it holds, as when a change starts with the menu open.
        let drawn = window.get_own_overflow();
        if drawn.row_count() == items.len() {
            for (at, e) in items.into_iter().enumerate() {
                if drawn.row_data(at).as_ref() != Some(&e) {
                    drawn.set_row_data(at, e);
                }
            }
        } else {
            window.set_own_overflow(ModelRc::from(Rc::new(VecModel::from(items))));
        }
        window.set_own_overflow_changing(
            changing
                .as_ref()
                .map(interweave_human_ui_model::Said::english)
                .unwrap_or_default()
                .into(),
        );
        let line = |t: Option<UiText>| SharedString::from(t.map_or("", text));
        let lines = lines.filter(|_| shown);
        window.set_page_is_default(line(lines.as_ref().and_then(|p| p.is_default)));
        window.set_page_default_help(line(lines.as_ref().and_then(|p| p.default_help)));
        window.set_page_remove_default(line(lines.as_ref().and_then(|p| p.remove_default)));
        window.set_page_needs_on(line(lines.as_ref().and_then(|p| p.needs_on)));
        window.set_page_key_missing(line(page.filter(|_| shown).and_then(|p| p.key_missing)));
        window.set_page_no_default(line(
            ids.editor_no_default().filter(|_| shown && page.is_none()),
        ));
    }

    /// The form's values a page opens holding, put in the fields once the
    /// card's own are drawn: unsaved changes, which Back asks about.
    fn apply_page_unsaved(&mut self, window: &AppWindow) {
        if self.cards.own_drawn.is_none() {
            return;
        }
        if let Some(values) = self.cards.page_unsaved.take() {
            window.set_own_given(values.name.into());
            window.set_own_surname(values.surname.into());
        }
    }

    /// The page's Copy (identities §6.2, "Its Copy"): the alias alone to
    /// the clipboard; `AliasCopied` where the platform confirms nothing
    /// itself, `AliasNotCopied` when the copy is refused. Focus stays on
    /// Copy: nothing here moves it.
    fn copy_alias(&mut self) {
        let Some(alias) = self.cards.page_alias.clone() else {
            return;
        };
        let copied = if let Some(board) = self.cards.alias_board.as_ref() {
            board(&alias)
        } else {
            self.window.invoke_copy_alias(alias.into());
            true
        };
        let said = if !copied {
            Some(UiText::AliasNotCopied)
        } else if self.copy_feedback.get() == crate::CopyFeedback::Snackbar {
            Some(UiText::AliasCopied)
        } else {
            None
        };
        let Some(said) = said else {
            return;
        };
        self.window.set_page_snack(text(said).into());
        self.announce(text(said).to_owned());
        let timer = slint::Timer::default();
        let weak = slint::ComponentHandle::as_weak(&self.window);
        let ms = self.shared.borrow().touch.snackbar_ms;
        timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(ms),
            move || {
                if let Some(w) = weak.upgrade() {
                    w.set_page_snack(SharedString::new());
                }
            },
        );
        self.cards.page_snack_timer = Some(timer);
    }

    /// The root's clipboard for an identity's page's Copy, which says
    /// whether the platform took the copy: a refusal shows
    /// `AliasNotCopied`. Without one the window's field copies, and no
    /// refusal can be seen.
    pub fn set_alias_clipboard(&mut self, board: AliasBoard) {
        self.cards.alias_board = Some(board);
    }

    /// Draw the page of an identity behind the front from `model`, THAT
    /// identity's (app-core's `ModelSide::page_turn`): its card in the
    /// editor, its photo and its key. Nothing when no such page shows.
    pub fn render_page(&mut self, model: &UiModel) {
        if !self.cards.behind || self.cards.page != Some(CardsPage::OwnCard) {
            return;
        }
        let window = self.window.clone_strong();
        self.render_own_save(model, &window);
        self.render_own(model, &window);
        let said = self.render_own_photo(model, &window);
        self.render_key(model, &window);
        self.apply_page_unsaved(&window);
        if let Some(said) = said {
            self.announce(said);
        }
    }

    /// What the person did on the page of an identity behind the front
    /// since the last take, resolved against `model`, that identity's:
    /// its Save, its photo, its key, its closing. Held from the front's
    /// own take, so no act of it is made as the identity in front
    /// (`save_on_a_page_behind_waits_for_its_own_model`).
    /// When the view left the page before this take -- another page took
    /// the pane in the same pump -- only a Save made on it is carried out,
    /// and nothing closes the page the person went to
    /// (`a_save_held_then_contacts_saves_and_keeps_contacts`).
    pub fn take_page_events(&mut self, model: &UiModel) -> Vec<ViewEvent> {
        let mut out = self.take_own_save_owed(true);
        let shown = self.page == crate::Page::Cards && self.cards.page == Some(CardsPage::OwnCard);
        while let Some(input) = self.cards.page_inputs.queue.pop_front() {
            if !shown {
                if let CardsInput::SaveOwn(given, surname) = input {
                    out.extend(
                        self.save_own(model, &given, &surname, false)
                            .into_iter()
                            .map(ViewEvent::Intent),
                    );
                }
                continue;
            }
            out.extend(
                self.take_cards(model, input)
                    .into_iter()
                    .map(ViewEvent::Intent),
            );
        }
        out
    }

    /// How many inputs on a page of an identity behind the front were
    /// refused at the cap since the view was made.
    #[must_use]
    pub fn refused_page_inputs(&self) -> u64 {
        self.cards.page_inputs.refused
    }

    /// Draw the card screens from `model`.
    pub(crate) fn render_cards(&mut self, model: &UiModel) -> Option<String> {
        let window = self.window.clone_strong();
        self.render_model_pages(model, &window);
        // Another page took the pane -- the trust settings, Peers, a
        // conversation picked from the list -- so no card page is open.
        if self.page != crate::Page::Cards && self.cards.page.is_some() {
            self.cards.page = None;
            self.cards.contact = None;
            window.set_cards_page(CardsPage::None);
            window.set_contact_menu_open(false);
            window.set_own_discard_open(false);
            window.set_own_held_then(-1);
        }
        // Before the page is drawn: a Save written closes it. The page of
        // an identity behind the front follows its own model's Save
        // (`render_page`).
        let editor = self.page == crate::Page::Cards && self.cards.page == Some(CardsPage::OwnCard);
        if !(editor && self.cards.behind) {
            self.render_own_save(model, &window);
        }
        self.tell_own_card(model);
        // A pick is waited on only while its editor is shown: whichever way
        // the editor went -- Back, another card page, another page taking
        // the pane -- the platform is told its read is no longer wanted
        // (#483 F3).
        if !matches!(
            self.cards.page,
            Some(CardsPage::OwnCard | CardsPage::AddIdentity)
        ) {
            self.abandon_photo_pick();
        }
        self.render_proposals(model, &window);
        // A contact chosen whose photo was not read: its page opens once
        // the photo is in, or known unreadable; gone, or the person went
        // elsewhere meanwhile, it does not.
        if let Some(id) = self.cards.contact_waiting.clone() {
            if self.page != crate::Page::Cards || model.contact(&id).is_none() {
                self.cards.contact_waiting = None;
            } else if model.contact_photo(&id) != PhotoState::Initials {
                self.cards.contact_waiting = None;
                self.open_contact(&window, id);
            }
        }
        // A contact's page whose contact is gone shows the list.
        if self.cards.page == Some(CardsPage::Contact)
            && self
                .cards
                .contact
                .as_ref()
                .is_none_or(|id| model.contact(id).is_none())
        {
            self.cards.page = Some(CardsPage::Contacts);
            self.cards.contact = None;
            window.set_cards_page(CardsPage::Contacts);
        }
        let contacts_said = self.render_contacts(model, &window);
        self.render_contact(model, &window);
        self.render_page_extras(model, &window);
        // The page of an identity behind the front edits THAT identity's
        // card: its editor is drawn from its own model (`render_page`),
        // never from the front's, which would write the front's card into
        // the fields.
        let photo_said = if self.cards.behind {
            None
        } else {
            self.render_own(model, &window);
            let said = self.render_own_photo(model, &window);
            self.render_key(model, &window);
            self.apply_page_unsaved(&window);
            said
        };
        let said = photo_said.or(contacts_said);
        self.render_share(model, &window);
        said
    }

    /// The identity's key on its card page (design/2026-10-24-identity-
    /// key.md sections 4.1 and 6): the block in the fingerprint's place
    /// while it cannot be used, with Try again where its kind offers it
    /// and nothing else to press -- no new key is made in the identity's
    /// place, since the key is the identity (ADR-0067 decision 5;
    /// `the_key_block_offers_no_new_key_and_try_again_where_it_may_pass`)
    /// -- and Try again's answer; focus moves as section 8's table says.
    fn render_key(&mut self, model: &UiModel, window: &AppWindow) {
        let problem = model.key_problem().cloned();
        let step = model.key_step().cloned();
        window.set_own_key_problem(problem.is_some());
        window.set_own_key_title(text(UiText::KeyStateTitle).into());
        window.set_own_key_try_label(text(UiText::TryAgain).into());
        let (label, _) = text(UiText::KeyDirUnsafePath)
            .split_once("{path}")
            .unwrap_or((text(UiText::KeyDirUnsafePath), ""));
        window.set_own_key_path_label(label.trim_end().into());
        window.set_own_key_reason(problem.as_ref().map_or("", key_reason).into());
        window.set_own_key_path(
            match &problem {
                Some(KeyProblem::DirUnsafe { folder }) => folder.as_str(),
                _ => "",
            }
            .into(),
        );
        window.set_own_key_try_shown(problem.as_ref().is_some_and(KeyProblem::offers_try_again));
        // Whose block this is: the page's own identity, in front or behind
        // (`render_page` draws a page behind from its own model).
        let owner = model
            .identity()
            .map(|own| IdentityKey::new(own.endpoint.as_str()));
        let ids = model.identities();
        // Section 3: `KeyCannotShareOff` while the identity is off, in the
        // same place and as plain text, so a Turn on or Turn off that ends
        // with the page open changes it with no focus moved
        // (`the_consequence_line_follows_the_identity_on_and_off`).
        window.set_own_key_cannot_share(
            text(
                owner
                    .as_ref()
                    .map_or(UiText::KeyCannotShare, |k| ids.cannot_share_line(k)),
            )
            .into(),
        );
        let block = owner
            .as_ref()
            .filter(|_| problem.is_some())
            .and_then(|k| ids.replace_block(k));
        self.cards.key_owner.clone_from(&owner);
        // Design §3: every kind whose Try again cannot open the key says
        // no new key can be made for it, so the person does not look for
        // one; the model says it, or the new identity's line of the record
        // naming it (`KeyReplaceNewRemove`, `KeyReplaceNewUnknown`) in its
        // place, where it knows the identity (section 5.3).
        let no_new_key = match &block {
            Some(b) => b
                .no_new_key
                .as_ref()
                .map(interweave_human_ui_model::Said::english)
                .unwrap_or_default(),
            None if problem.as_ref().is_some_and(|p| !p.offers_try_again()) => {
                text(UiText::KeyNoNewKey).to_owned()
            }
            None => String::new(),
        };
        window.set_own_key_no_new_key(no_new_key.into());
        Self::render_replace_block(window, block.as_ref());
        // `KeyReplaced` on the new identity's page, this session's: under
        // the fingerprint row, or above the key block where the key cannot
        // be used (`key_replaced_is_drawn_beside_a_key_problem`).
        window.set_own_key_replaced(
            owner
                .as_ref()
                .and_then(|k| ids.replaced_line(k))
                .map(|s| s.english())
                .unwrap_or_default()
                .into(),
        );
        window.set_own_key_failure(
            match &step {
                Some(KeyStep::StillNotNow) => text(UiText::KeyNotNowAgain),
                None => "",
            }
            .into(),
        );
        // After every line of the key block: where focus goes once the
        // list leaves is read from what the block draws.
        self.render_share_again(model, window, owner.as_ref());
        // Focus, once per change of step (section 8), on a line this
        // render makes: asked until it lands (`View::focus_new_control`).
        let before = std::mem::replace(&mut self.cards.key_step_drawn, step.clone());
        if before != step && matches!(step, Some(KeyStep::StillNotNow)) {
            // The line is made by this render ([`View::focus_new_control`]).
            self.focus_new_control("own-key-failure".to_owned(), true);
        }
        // Try again's answer: opened, focus on the fingerprint row.
        if let Some(tried) = self.cards.retrying.clone()
            && problem.as_ref() != Some(&tried)
        {
            self.cards.retrying = None;
            if problem.is_none() {
                // The key block is made by this render
                // ([`View::focus_new_control`]).
                self.focus_new_control("own-key-fingerprint".to_owned(), true);
            }
        } else if matches!(step, Some(KeyStep::StillNotNow)) {
            self.cards.retrying = None;
        }
    }

    /// What a replacement adds to the key block (identity-key §5.1 to
    /// §5.4): its action, the lines read before it, its progress line in
    /// place of every action while it runs, and the line under the
    /// actions. Nothing of it where `block` is `None`.
    fn render_replace_block(
        window: &AppWindow,
        block: Option<&interweave_human_ui_model::ReplaceBlockView>,
    ) {
        use interweave_human_ui_model::Said;
        let said = |s: Option<&Said>| s.map(Said::english).unwrap_or_default();
        let action = block.and_then(|b| b.action.as_ref());
        window.set_own_key_replace(said(action.map(|a| &a.said)).into());
        window.set_own_key_replace_text(action.is_some_and(|a| a.text_button));
        window.set_own_key_needs_name(said(block.and_then(|b| b.needs_name.as_ref())).into());
        window.set_own_key_progress(said(block.and_then(|b| b.progress.as_ref())).into());
        let after = block.and_then(|b| b.after.as_ref());
        window.set_own_key_after(said(after.map(|l| &l.said)).into());
        window.set_own_key_after_error(after.is_some_and(|l| l.error));
        // `KeyReplaceRefused`, in `error`, drawn under the actions and
        // before `own-key-after` (identity-key §5.4).
        window.set_own_key_refused(
            said(block.and_then(|b| b.refused.as_ref()).map(|l| &l.said)).into(),
        );
        // `KeyReplaceTrustFullRemove` and `KeyReplacedBy` are read in order
        // after the line they follow and are no stop of their own; every
        // other line is focused when its stop ends there (section 8;
        // `a_replaced_first_identitys_block_reads_replaced_by_and_offers_nothing`).
        // `KeyReplacedBy` still takes focus where a marked record's settle
        // ends on it, and Tab passes it once focus has left
        // (`a_marked_settle_ending_added_focuses_replaced_by_and_tab_passes_it`).
        let before: Vec<crate::generated::KeyLineShown> = block
            .map(|b| {
                b.before
                    .iter()
                    .map(|l| crate::generated::KeyLineShown {
                        text: l.said.english().into(),
                        stop: !matches!(
                            l.said.text,
                            UiText::KeyReplaceTrustFullRemove | UiText::KeyReplacedBy
                        ),
                        focus_only: l.said.text == UiText::KeyReplacedBy,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let drawn = window.get_own_key_before();
        let same = drawn.row_count() == before.len()
            && before
                .iter()
                .enumerate()
                .all(|(i, l)| drawn.row_data(i).as_ref() == Some(l));
        if !same {
            window.set_own_key_before(ModelRc::from(Rc::new(VecModel::from(before))));
        }
    }

    /// The new identity's share-again list on its card page (identity-key
    /// §5.4), asked of the root once each time the page shows, so it is
    /// shown across leaving the page and a restart; and where focus goes
    /// back to after a row's conversation (§8). Drawn on the page of the
    /// identity in front alone: a row opens a conversation of it.
    fn render_share_again(
        &mut self,
        model: &UiModel,
        window: &AppWindow,
        owner: Option<&IdentityKey>,
    ) {
        let shown = self.page == crate::Page::Cards
            && self.cards.page == Some(CardsPage::OwnCard)
            && !self.cards.behind;
        // With one identity held no replacement has been made: a new
        // identity is held beside the identity that remains (section 5.1
        // offers no Replace of the first identity in this build).
        if !shown {
            self.cards.share_asked = None;
        } else if let Some(key) = owner
            && model.identities().shows_identity()
            && self.cards.share_asked.as_ref() != Some(key)
        {
            self.cards.share_asked = Some(key.clone());
            self.identities
                .queue(&self.shared, IdentityIntent::ShareAgainAsk(key.clone()));
        }
        let list = owner
            .filter(|_| shown)
            .and_then(|k| model.identities().share_again(k));
        let rows = list.as_ref().map(|l| l.rows.clone()).unwrap_or_default();
        window.set_own_share_title(list.as_ref().map_or("", |l| text(l.title)).into());
        window.set_own_share_done(list.as_ref().map_or("", |l| text(l.done)).into());
        if rows != self.cards.share_rows {
            let texts: Vec<SharedString> = rows.iter().map(|r| r.text().into()).collect();
            window.set_own_share_rows(ModelRc::from(Rc::new(VecModel::from(texts))));
            self.cards.share_rows.clone_from(&rows);
        }
        // The render that opens the page leaves focus to the opening's
        // own request (the title); the next one, which the list's ask
        // wakes, moves it.
        if !shown || self.cards.opened_now.is_some() {
            return;
        }
        // Back from a row's conversation: the row that opened it while the
        // list holds it; once shared it leaves, and focus goes to the row
        // in its place, else Done, else what stands after the list.
        if let Some((at, entry)) = self.cards.share_opened.take() {
            if let Some(i) = rows.iter().position(|r| *r == entry) {
                if self.cards.share_focused != Some(i) {
                    self.cards.share_focused = Some(i);
                    // Rows replaced whole by this render
                    // ([`View::focus_new_control`]).
                    self.focus_new_control(format!("own-share-row:{i}"), true);
                }
                self.cards.share_opened = Some((at, entry));
            } else {
                self.cards.share_focused = None;
                let to = if at < rows.len() {
                    format!("own-share-row:{at}")
                } else if rows.is_empty() {
                    after_share_again(window)
                } else {
                    "own-share-done".to_owned()
                };
                self.focus_new_control(to, true);
            }
        }
    }

    /// The trust set's read a contact page opened since the last take
    /// asks for, once (identities design section 5.1).
    pub(crate) fn take_trust_read(&mut self) -> Option<ViewEvent> {
        self.cards
            .trust_read_owed
            .take()
            .map(|_| ViewEvent::Trust(interweave_human_ui_model::TrustInput::ContactPageOpened))
    }

    /// A route row's Open conversation (contact-cards design section 6.3):
    /// that route's direct conversation, as a share-again row opens one --
    /// an empty one when nothing of it is held
    /// (`open_conversation_opens_a_route_with_nothing_held`).
    fn open_route(&mut self, model: &UiModel, at: i32) -> Vec<Intent> {
        if self.cards.behind {
            return Vec::new();
        }
        let Some((peer, endpoint)) = usize::try_from(at)
            .ok()
            .and_then(|i| self.cards.routes_drawn.get(i).cloned())
        else {
            return Vec::new();
        };
        let key = ConversationKey::Direct {
            peer,
            endpoint: Some(endpoint),
        };
        let raised = self.take_cards(model, CardsInput::CloseOnward);
        enqueue(&self.shared, Input::Select(key));
        raised
    }

    /// A share-again row (identity-key §5.4): the conversation of the
    /// identity in front with that row's route -- a new one where it has
    /// none -- with the share sheet open on it.
    fn open_share_again_row(&mut self, model: &UiModel, at: i32) -> Vec<Intent> {
        if self.cards.behind {
            return Vec::new();
        }
        let Some((at, row)) = usize::try_from(at)
            .ok()
            .and_then(|i| self.cards.share_rows.get(i).cloned().map(|r| (i, r)))
        else {
            return Vec::new();
        };
        let key = ConversationKey::Direct {
            peer: row.peer.clone(),
            endpoint: Some(row.endpoint.clone()),
        };
        let raised = self.take_cards(model, CardsInput::CloseOnward);
        self.cards.share_opened = Some((at, row));
        self.cards.share_focused = None;
        self.cards.share_after_select = Some(key.clone());
        enqueue(&self.shared, Input::Select(key));
        raised
    }

    /// When a card came, as its row says it: the date and the time.
    fn received(&self, at_ms: u64) -> String {
        fill(
            text(UiText::CardReceivedAt),
            &[
                ("date", &self.clock.full_date(at_ms)),
                // One unit where the line wraps (look note section 9).
                (
                    "time",
                    &crate::clock::unbroken(&self.clock.time_text(at_ms)),
                ),
            ],
        )
    }

    /// The shown conversation's card rows -- its proposals and the
    /// answers to them -- in the order drawn: by when each card arrived.
    fn card_entries(&self, model: &UiModel) -> Vec<Entry> {
        // The card whose Accept's snackbar is open, with its Undo.
        let undo_open_for = model
            .snackbar()
            .filter(|s| s.undo && crate::swipe::is_accept(s.confirms))
            .and_then(|s| s.card);
        let mut shown: Vec<Entry> = match (&self.page, &self.shown) {
            (crate::Page::Conversation, Some(key)) => model
                .proposals(key)
                .into_iter()
                .map(Entry::Proposal)
                .chain(model.card_answers(key).into_iter().map(|a| {
                    let name = model
                        .contact(&a.contact_id)
                        .map_or_else(|| a.name.clone(), |c| c.name.clone());
                    let hinted = undo_open_for == Some(a.row);
                    Entry::Answer(a, name, hinted)
                }))
                .collect(),
            _ => Vec::new(),
        };
        shown.sort_by_key(Entry::place);
        shown
    }

    /// When each of the shown conversation's card rows arrived, in order.
    pub(crate) fn card_times(&self, model: &UiModel) -> Vec<u64> {
        self.card_entries(model)
            .iter()
            .map(|e| e.place().0)
            .collect()
    }

    /// Where each card row sits among the messages as drawn (design 5.4:
    /// at its place in time): after the last message that arrived no
    /// later than it, else before them all (-1), with a day separator
    /// when its day differs from the row drawn just before it. The same
    /// rule `render_messages` counts cards by.
    fn card_places(&self, shown: &[Entry]) -> Vec<(i32, String)> {
        let mut out = Vec::with_capacity(shown.len());
        let mut previous: Option<(i32, u64)> = None;
        for entry in shown {
            let at = entry.place().0;
            let message = self.message_times.iter().rev().find(|(_, m)| *m <= at);
            let after = message.map_or(-1, |(handle, _)| *handle);
            let before = match previous {
                Some((slot, time)) if slot == after => Some(time),
                _ => message.map(|(_, m)| *m),
            };
            let day = self.clock.local(at).day;
            let separator = match before {
                Some(time) if self.clock.local(time).day == day => String::new(),
                _ => self.clock.separator(at),
            };
            previous = Some((after, at));
            out.push((after, separator));
        }
        out
    }

    fn render_proposals(&mut self, model: &UiModel, window: &AppWindow) {
        let shown = self.card_entries(model);
        let places = self.card_places(&shown);
        let rows = Rc::clone(
            self.cards
                .proposals
                .get_or_insert_with(|| Rc::new(VecModel::default())),
        );
        if shown != self.cards.proposals_shown
            || places != self.cards.proposal_places
            || self.cards.proposals_hour24 != Some(self.clock.hour24)
        {
            let mut answers = HashMap::new();
            let mut swipes = HashMap::new();
            let mut handles = HashMap::new();
            let mut links = HashMap::new();
            let mut decline_only = HashSet::new();
            let drawn: Vec<ProposalRow> = shown
                .iter()
                .enumerate()
                .map(|(i, entry)| {
                    let handle = i32::try_from(i).unwrap_or(i32::MAX);
                    let (after, day) = places.get(i).cloned().unwrap_or((-1, String::new()));
                    let p = match entry {
                        Entry::Answer(a, name, hinted) => {
                            handles.insert(a.row, (handle, true));
                            return ProposalRow {
                                after,
                                day: day.into(),
                                ..answer_row(handle, a, name, *hinted)
                            };
                        }
                        Entry::Proposal(p) => p,
                    };
                    handles.insert(p.row, (handle, false));
                    // Case S offers Decline alone, which the row's one
                    // button, Close, raises whichever callback it takes.
                    match model.card_actions(p.row).as_slice() {
                        [accept, decline] => {
                            answers.insert(handle, (accept.clone(), decline.clone()));
                            // Its swipes raise the same intents, each way
                            // its case offers (design section 5.4.4).
                            let swipe = p.swipe();
                            if swipe.accept || swipe.decline {
                                swipes.insert(
                                    proposal_swipe_key(p.row),
                                    crate::swipe::Swipeable::Proposal {
                                        accept: swipe.accept.then(|| accept.clone()),
                                        decline: swipe.decline.then(|| decline.clone()),
                                    },
                                );
                            }
                        }
                        [only] => {
                            answers.insert(handle, (only.clone(), only.clone()));
                            // Unread contacts: Decline alone, a left swipe
                            // declining as it always does (section 11).
                            if p.contacts_unread {
                                decline_only.insert(p.row);
                                swipes.insert(
                                    proposal_swipe_key(p.row),
                                    crate::swipe::Swipeable::Proposal {
                                        accept: None,
                                        decline: Some(only.clone()),
                                    },
                                );
                            }
                        }
                        _ => {}
                    }
                    let row = ProposalRow {
                        after,
                        day: day.into(),
                        ..proposal_row(handle, p, &self.received(p.received_at))
                    };
                    // The notes after the value lines are the model's, in
                    // its order: a same-name one links its contact.
                    let first = slint::Model::row_count(&row.notes) - p.notes.len();
                    for (k, note) in p.notes.iter().enumerate() {
                        if let ProposalNote::SameName(c) = note {
                            let at = i32::try_from(first + k).unwrap_or(i32::MAX);
                            links.insert((handle, at), c.contact_id.clone());
                        }
                    }
                    row
                })
                .collect();
            // A proposal's open menu shows the answers its row had: a row
            // changed, moved or gone closes it (message-swipe section 7),
            // so no entry acts on another card at its place (#433 F2).
            let menu = window.get_card_menu();
            if menu >= 0 {
                let was = usize::try_from(menu)
                    .ok()
                    .and_then(|i| self.cards.proposals_shown.get(i));
                let now = usize::try_from(menu).ok().and_then(|i| shown.get(i));
                if was != now {
                    window.set_card_menu(-1);
                    // Still drawn elsewhere or changed: focus on its first
                    // control. Gone: the removal's rule decides.
                    let row = was.map(Entry::place).map(|(_, row)| row);
                    let found = row
                        .and_then(|row| shown.iter().enumerate().find(|(_, e)| e.place().1 == row));
                    if let Some((at, entry)) = found {
                        // The row may be made by this render
                        // ([`View::focus_new_control`]).
                        self.focus_new_control(
                            match entry {
                                Entry::Proposal(_) => format!("proposal-copy:{at}"),
                                Entry::Answer(..) => format!("answer:{at}"),
                            },
                            true,
                        );
                    }
                }
            }
            let keys: Vec<(RowId, bool)> = shown
                .iter()
                .map(|e| (e.place().1, matches!(e, Entry::Answer(..))))
                .collect();
            crate::update_by_key(&*rows, &mut self.cards.proposal_keys, &keys, &drawn);
            let mut shared = self.shared.borrow_mut();
            shared.cards.answers = answers;
            shared.cards.links = links;
            shared.swipes.retain(|k, _| !k.starts_with("p:"));
            shared.swipes.extend(swipes);
            drop(shared);
            self.cards.drawn_rows = handles;
            self.cards.decline_only = decline_only;
            self.cards.proposals_shown = shown;
            shared_after(&self.shared, &places);
            self.cards.proposal_places = places;
            self.cards.proposals_hour24 = Some(self.clock.hour24);
        }
        window.set_proposals(ModelRc::from(rows));
        // Back from the contact a link opened: the link, drawn again; its
        // row's first control if the link went meanwhile.
        if self.page == crate::Page::Conversation
            && let Some((row, note)) = self.cards.focus_link.take()
            && let Some((handle, false)) = self.cards.drawn_rows.get(&row).copied()
        {
            let linked = self
                .shared
                .borrow()
                .cards
                .links
                .contains_key(&(handle, note));
            // The conversation's rows are made again by this render, as
            // the cards close over them ([`View::focus_new_control`]).
            self.focus_new_control(
                if linked {
                    format!("proposal-contact:{handle}:{note}")
                } else {
                    format!("proposal-copy:{handle}")
                },
                true,
            );
        }
    }

    fn render_contacts(&mut self, model: &UiModel, window: &AppWindow) -> Option<String> {
        let (said, answered) = self.render_contacts_state(model, window);
        window.set_contacts_title(text(UiText::ContactsTitle).into());
        window.set_own_card_title(text(UiText::OwnCardTitle).into());
        window.set_contacts_empty(text(UiText::ContactsEmpty).into());
        // The model holds the contacts in the client's one order
        // (human-client-ui.md section 3); the list is drawn in it.
        let contacts: Vec<ContactView> = model.contacts().to_vec();
        let rows = Rc::clone(
            self.cards
                .contact_rows
                .get_or_insert_with(|| Rc::new(VecModel::default())),
        );
        // Each row's photo as the model holds it now: one read on demand
        // replaces the initials in place when it arrives (start-window
        // section 11), so the rows are set one by one, a reset dropping a
        // touch held in the list.
        let mut ids = HashMap::new();
        let mut live = HashSet::new();
        let drawn: Vec<ContactListRow> = contacts
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let handle = i32::try_from(i).unwrap_or(i32::MAX);
                ids.insert(handle, c.contact_id.clone());
                let photo = self.photo_image(model, c, &mut live);
                // Its title as its own row's rule gives it (contact-cards
                // design 6.1): the name, with the same-name mark when
                // another contact shares it.
                let title = model.contact_row_title(c);
                let (before, gap_before) = title.before_apart();
                let (after, gap_after) = title.after_apart();
                ContactListRow {
                    handle,
                    name: title.text().into(),
                    title_before: before.into(),
                    title_gap_before: gap_before,
                    title_name: title.name.as_str().into(),
                    title_after: after.into(),
                    title_gap_after: gap_after,
                    title_strong: crate::first_strong(&c.name),
                    letters: initials(&c.name).into(),
                    hue: contact_hue(c),
                    has_photo: photo.is_some(),
                    photo: photo.unwrap_or_else(no_photo),
                }
            })
            .collect();
        let same_rows = rows.row_count() == drawn.len()
            && contacts
                .iter()
                .zip(&self.cards.contacts_shown)
                .all(|(a, b)| a.contact_id == b.contact_id);
        // Rows made again report their place again: what the rows said
        // before is no longer theirs.
        if !same_rows || self.cards.page != Some(CardsPage::Contacts) {
            self.shared.borrow_mut().window_view.contact_rows.clear();
        }
        if same_rows {
            for (i, row) in drawn.iter().enumerate() {
                if rows.row_data(i).as_ref() != Some(row) {
                    rows.set_row_data(i, row.clone());
                }
            }
        } else {
            rows.set_vec(drawn);
        }
        if let Some(contact) = self
            .cards
            .contact
            .clone()
            .and_then(|id| model.contact(&id).cloned())
        {
            let _ = self.photo_image(model, &contact, &mut live);
        }
        self.cards.photo_images.retain(|key, _| live.contains(key));
        self.shared.borrow_mut().cards.contacts = ids;
        self.cards.contacts_shown = contacts;
        // A deleted contact gone from the list: focus on its first row,
        // else its empty text (contact-cards section 9). A delete the
        // store refused leaves it listed, and focus where it is.
        if self.cards.page != Some(CardsPage::Contacts) {
            self.cards.deleted = None;
        } else if let Some(id) = self.cards.deleted.take() {
            if self.cards.contacts_shown.iter().any(|c| c.contact_id == id) {
                self.cards.deleted = Some(id);
            } else if let Some(key) = self.contact_focus(&FocusTarget::Contacts) {
                // A row or the empty text, made by this render
                // ([`View::focus_new_control`]).
                self.focus_new_control(key, true);
            }
        }
        window.set_contact_rows(ModelRc::from(rows));
        // Try again's read answered while focus is still where it put it
        // (section 7's table): success on the first row, else where an
        // empty list puts it; failure on the new row's Try again.
        if let Some(read) = answered
            && window.get_focus_id() == CARDS_TITLE_FOCUS
        {
            let key = if read {
                self.contact_focus(&FocusTarget::Contacts)
            } else {
                Some("contacts-try-again".to_owned())
            };
            if let Some(key) = key {
                self.focus_new_control(key, true);
            }
        }
        said
    }

    /// The Contacts list's read state (start-window section 11): the
    /// failure row while the contacts are unread, the progress row once
    /// Try again's read has taken 250 ms, `ContactsLoadFailed` announced
    /// once as a failure arises with Contacts open -- a list opened
    /// already failed says nothing -- and, as Try again's read answers,
    /// whether it read them.
    fn render_contacts_state(
        &mut self,
        model: &UiModel,
        window: &AppWindow,
    ) -> (Option<String>, Option<bool>) {
        let state = model.contacts_state();
        window.set_contacts_load_failed(text(UiText::ContactsLoadFailed).into());
        window.set_contacts_loading(text(UiText::ContactsLoading).into());
        window.set_contacts_unread(state != ContactsState::Read);
        window.set_contacts_reading(state == ContactsState::Reading);
        let now = (self.monotonic)();
        let loading_shown = if state == ContactsState::Reading {
            let since = *self.cards.reading_since.get_or_insert(now);
            let waited = now.saturating_duration_since(since);
            let after = crate::window_marks::LOADING_SHOWN_AFTER;
            if waited < after {
                self.wake_after(after.saturating_sub(waited));
            }
            waited >= after
        } else {
            self.cards.reading_since = None;
            false
        };
        window.set_contacts_loading_shown(loading_shown);
        let open = self.cards.page == Some(CardsPage::Contacts);
        let before = self.cards.contacts_state.replace(state);
        let said = (open
            && state == ContactsState::Unread
            && before.is_some_and(|b| b != ContactsState::Unread))
        .then(|| text(UiText::ContactsLoadFailed).to_owned());
        let answered = (before == Some(ContactsState::Reading) && state != ContactsState::Reading)
            .then_some(state == ContactsState::Read);
        (said, answered)
    }

    /// `contact`'s photo as drawn, when the model holds it decoded: the
    /// same image each render while its photo time stands. Its key is
    /// added to `live`, which the cache is trimmed to.
    fn photo_image(
        &mut self,
        model: &UiModel,
        contact: &ContactView,
        live: &mut HashSet<(String, Option<u64>)>,
    ) -> Option<Image> {
        let PhotoState::Shown(photo) = model.contact_photo(&contact.contact_id) else {
            return None;
        };
        let key = (contact.contact_id.clone(), contact.photo_at);
        live.insert(key.clone());
        Some(
            self.cards
                .photo_images
                .entry(key)
                .or_insert_with(|| image(photo))
                .clone(),
        )
    }

    fn render_contact(&mut self, model: &UiModel, window: &AppWindow) {
        window.set_name_label(text(UiText::CardName).into());
        window.set_save_label(text(UiText::Save).into());
        window.set_remove_photo_label(text(UiText::RemovePhoto).into());
        window.set_delete_contact_label(text(UiText::DeleteContact).into());
        window.set_contact_options_label(text(UiText::ContactOptions).into());
        window.set_cards_cancel_label(text(UiText::Cancel).into());
        window.set_routes_heading(text(UiText::Conversations).into());
        window.set_peer_id_label(text(UiText::DetailsPeerId).into());
        window.set_fingerprint_label(text(UiText::Fingerprint).into());
        window.set_contact_name_error(self.cards.contact_error.as_str().into());
        let contact = self
            .cards
            .contact
            .as_ref()
            .and_then(|id| model.contact(id))
            .cloned();
        self.shared.borrow_mut().cards.contact = contact.as_ref().map(|c| c.contact_id.clone());
        let Some(contact) = contact else {
            self.cards.contact_drawn = None;
            return;
        };
        // The photo as the model holds it, whatever else changed: read on
        // demand, a photo that cannot be read leaves the initials and
        // Remove photo, since the contact still has one to remove.
        let mut live = HashSet::new();
        let photo = self.photo_image(model, &contact, &mut live);
        window.set_contact_photo_shown(photo.is_some());
        window.set_contact_photo(photo.unwrap_or_default());
        let stored = model.contact_has_photo(&contact.contact_id);
        window.set_contact_has_photo(stored);
        self.render_routes(model, window, &contact);
        // The title as the contact's own row gives it (contact-cards
        // design 6.3), set on every render: its mark follows the other
        // contacts, a same-name one listed or gone, while this one is
        // unchanged.
        let title = model.contact_row_title(&contact);
        window.set_contact_title(title.text().into());
        let (before, gap_before) = title.before_apart();
        let (after, gap_after) = title.after_apart();
        window.set_contact_title_before(before.into());
        window.set_contact_title_gap_before(gap_before);
        window.set_contact_title_name(title.name.as_str().into());
        window.set_contact_title_after(after.into());
        window.set_contact_title_gap_after(gap_after);
        window.set_contact_title_strong(crate::first_strong(&contact.name));
        if self.cards.contact_drawn.as_ref() == Some(&contact) {
            return;
        }
        // The field takes the name once per change of the contact, never
        // while the person types.
        if self
            .cards
            .contact_drawn
            .as_ref()
            .is_none_or(|d| d.name != contact.name)
        {
            window.set_contact_name_draft(
                interweave_human_ui_model::cluster::drawable(&contact.name)
                    .as_ref()
                    .into(),
            );
        }
        window.set_contact_letters(initials(&contact.name).into());
        window.set_contact_hue(contact_hue(&contact));
        // A provenance line whose time the store does not hold is not
        // drawn, never drawn ending in ", " (cards section 6.3; tests/cards.rs
        // `a_provenance_line_with_no_time_or_source_is_not_drawn`).
        let provenance = |template: UiText, at: Option<u64>| {
            at.map(|at| fill(text(template), &[("date", &self.clock.full_date(at))]))
                .unwrap_or_default()
        };
        let name_source = if contact.name_from_card {
            UiText::ContactNameFromCard
        } else {
            UiText::ContactNameTyped
        };
        window.set_contact_name_source(provenance(name_source, contact.name_at).into());
        // A photo whose source the store did not record is neither the
        // person's choice nor known to be a card's, so it has no line.
        let photo_source = match (stored, contact.photo_from_card) {
            (true, Some(true)) => Some(UiText::ContactPhotoFromCard),
            (true, Some(false)) => Some(UiText::ContactPhotoChosen),
            (false, Some(false)) => Some(UiText::ContactPhotoRemoved),
            (true, None) | (false, _) => None,
        };
        window.set_contact_photo_source(
            photo_source
                .map(|t| provenance(t, contact.photo_at))
                .unwrap_or_default()
                .into(),
        );
        self.cards.contact_drawn = Some(contact);
    }

    /// A contact page's route rows (contact-cards design section 6.3,
    /// identities design sections 5.1 and 10): each row's title, its full
    /// `PeerId`, fingerprint and sharing lines, its trust in words while
    /// the trust set is known, Open conversation, and its menu button when
    /// the menu holds an item; the trust line above the rows once the set
    /// is unread. A render that finds the contact and what the rows say as
    /// drawn leaves them; else they are updated by route, in place.
    fn render_routes(&mut self, model: &UiModel, window: &AppWindow, contact: &ContactView) {
        window.set_open_conversation_label(text(UiText::OpenConversation).into());
        window.set_remove_route_label(text(UiText::RemoveRoute).into());
        window.set_move_route_label(text(UiText::MoveRoute).into());
        let said = RoutesSaid {
            rows: contact
                .routes
                .iter()
                .map(|r| {
                    (
                        model
                            .route_trust_word(&r.peer)
                            .map(|w| w.english())
                            .unwrap_or_default(),
                        model.route_actions(&contact.contact_id, &r.peer, &r.endpoint),
                    )
                })
                .collect(),
            line: match model.contact_trust_line() {
                Some(interweave_human_ui_model::ContactTrustLine::Unread(said)) => said.english(),
                Some(interweave_human_ui_model::ContactTrustLine::NotPermitted) => {
                    placeholder_en::host_text(
                        self.host,
                        interweave_human_ui_model::HostText::ContactTrustNotPermitted,
                    )
                    .to_owned()
                }
                None => String::new(),
            },
        };
        if self.cards.contact_drawn.as_ref() == Some(contact)
            && self.cards.routes_said.as_ref() == Some(&said)
        {
            return;
        }
        window.set_contact_trust_line(said.line.as_str().into());
        let mut shares = false;
        let keys: Vec<_> = contact
            .routes
            .iter()
            .map(|r| (r.peer.clone(), r.endpoint.clone()))
            .collect();
        let handles = &mut self.cards.route_handles;
        handles.retain(&keys);
        let routes: Vec<ContactRouteRow> = contact
            .routes
            .iter()
            .zip(&keys)
            .zip(&said.rows)
            .map(|((r, key), (trust, actions))| {
                let sharing: Vec<SharedString> = model
                    .contacts_sharing(&contact.contact_id, &r.peer)
                    .iter()
                    .map(|c| {
                        fill(
                            text(UiText::ContactSharesDevice),
                            &[("name", &isolated(&c.name))],
                        )
                        .into()
                    })
                    .collect();
                shares |= !sharing.is_empty();
                let title = route_title(&r.peer, &r.endpoint);
                ContactRouteRow {
                    handle: handles.of(key),
                    menu_name: fill(text(UiText::RouteMenu), &[("routetitle", &title)]).into(),
                    title: title.into(),
                    peer: r.peer.as_str().into(),
                    fingerprint: r.fingerprint.clone().unwrap_or_default().into(),
                    sharing: ModelRc::new(VecModel::from(sharing)),
                    trust: trust.as_str().into(),
                    menu: actions.any(),
                    can_move: actions.move_,
                    can_remove: actions.remove,
                }
            })
            .collect();
        // A menu open on a route whose menu is now empty, or on a route
        // gone, closes; one on a route still drawn stays on it, whatever
        // rows came or went before it (the menu is keyed by the route's
        // handle: `the_open_route_menu_stays_on_its_route_when_a_row_comes_before_it`).
        let open = window.get_route_menu();
        if open >= 0 && !routes.iter().any(|r| r.handle == open && r.menu) {
            window.set_route_menu(-1);
        }
        // By route, in place: a row set again in a new list is a control
        // made anew, which drops focus held in it, and the facade's change
        // and the contacts it reads again can be drawn by two renders, the
        // first placing focus on a row the second would make anew (F14,
        // `route_removed_focus_lands_on_the_kept_row_when_the_contacts_come_a_render_later`).
        let rows = Rc::clone(self.cards.route_rows.get_or_insert_with(|| {
            let rows = Rc::new(VecModel::default());
            window.set_contact_routes(ModelRc::from(Rc::clone(&rows)));
            rows
        }));
        crate::update_by_key(&*rows, &mut self.cards.routes_drawn, &keys, &routes);
        window.set_contact_shares_note(if shares {
            text(UiText::ContactSharesDeviceNote).into()
        } else {
            SharedString::new()
        });
        self.cards.routes_said = Some(said);
    }

    /// The editor's photo (design 5.2): the circle, its label, the
    /// progress while a chosen photo is prepared, and what the model owes
    /// the live region -- `PhotoAdded` when one is ready, `PhotoUnusable`
    /// when it cannot be used, or `CardNotSavedPhoto` in its place -- each
    /// once.
    fn render_own_photo(&mut self, model: &UiModel, window: &AppWindow) -> Option<String> {
        window.set_discard_title(text(UiText::CardDiscardChanges).into());
        window.set_keep_editing_label(text(UiText::KeepEditing).into());
        window.set_discard_label(text(UiText::DiscardChanges).into());
        let mut shared = self.shared.borrow_mut();
        shared.cards.own_saved = model.identity().map(|i| {
            (
                i.given.clone(),
                i.surname.clone(),
                model.own_photo_unsaved(),
            )
        });
        if !self.cards.rendering_in_take && std::mem::take(&mut shared.cards.own_photo_taken) {
            let queued = shared
                .inputs
                .iter()
                .any(|i| shared.cards.changes_own_photo(i));
            shared.cards.own_photo_queued = queued;
        }
        drop(shared);
        window.set_add_photo_label(text(UiText::AddPhoto).into());
        window.set_change_photo_label(text(UiText::ChangePhoto).into());
        window.set_own_photo_choosable(self.photo_choosable());
        let step = model.own_photo().cloned();
        let shown = edit_photo(model);
        window.set_own_edit_has_photo(shown.is_some());
        window.set_own_photo_preparing(matches!(step, Some(OwnPhotoStep::Preparing)));
        window.set_own_circle_label(
            text(match (&step, shown) {
                (Some(OwnPhotoStep::Preparing), _) => UiText::CardPhotoPreparing,
                (_, Some(_)) => UiText::CardPhotoLabel,
                (_, None) => UiText::CardPhotoNone,
            })
            .into(),
        );
        window.set_own_photo_unusable(
            if matches!(step, Some(OwnPhotoStep::Unusable)) {
                text(UiText::PhotoUnusable)
            } else {
                ""
            }
            .into(),
        );
        if self.cards.own_photo_drawn.as_ref().map(|d| d.0.as_ref()) != Some(shown) {
            window.set_own_edit_photo(shown.map(image).unwrap_or_default());
            self.cards.own_photo_drawn = Some(DrawnPhoto(shown.cloned()));
        }
        // What to say is the model's alone (`own_said`): `PhotoAdded`,
        // `PhotoUnusable`, or `CardNotSavedPhoto` in its place, each once,
        // so nothing is read twice. What the model owed before this view
        // first drew that identity's model is taken unsaid: it was owed to
        // no editor this view showed.
        let owner = model.identity()?.endpoint.as_str().to_owned();
        let seq = model.own_said().map_or(0, |said| said.seq);
        let shown = self.page == crate::Page::Cards && self.cards.page == Some(CardsPage::OwnCard);
        // The mark only rises: said under a model made after the one
        // that last spoke, not under one older than it shown again
        // (`a_kept_models_older_own_card_line_does_not_lower_what_the_view_has_said`).
        let taken = self.cards.own_said_taken.get(&owner).copied();
        self.cards
            .own_said_taken
            .insert(owner, taken.map_or(seq, |t| t.max(seq)));
        let said = model
            .own_said()
            .filter(|_| shown && taken.is_some_and(|t| seq > t))?;
        Some(text(said.text).to_owned())
    }

    fn render_own(&mut self, model: &UiModel, window: &AppWindow) {
        window.set_surname_label(text(UiText::CardSurname).into());
        window.set_own_photo_note(text(UiText::CardPhotoElsewhere).into());
        window.set_own_shared_note(text(UiText::CardSharedStays).into());
        window.set_own_given_error(self.cards.own_errors.0.as_str().into());
        window.set_own_surname_error(self.cards.own_errors.1.as_str().into());
        let Some(own) = model.identity() else {
            return;
        };
        // The fingerprint can appear without the card changing: a key
        // opened again by Try again.
        window.set_own_fingerprint(own.key.fingerprint().unwrap_or_default().into());
        let drawn = (own.given.clone(), own.surname.clone(), own.photo.clone());
        if self.cards.own_drawn.as_ref() == Some(&drawn) {
            return;
        }
        // The fields take the card's values when it changes, or when the
        // page opens; never while the person types.
        window.set_own_given(own.given.as_str().into());
        window.set_own_surname(own.surname.clone().unwrap_or_default().into());
        window.set_own_letters(initials(&own.name).into());
        // The identity's own hue, its EndpointId's, known before its
        // PeerId is: it never changes when the PeerId arrives (design 5.1,
        // `the_own_initials_keep_the_identitys_hue`).
        window.set_own_hue(hue(AvatarHue::of_identity(&own.endpoint)));
        window.set_own_has_photo(own.photo.is_some());
        window.set_own_photo(own.photo.as_ref().map(image).unwrap_or_default());
        window.set_own_peer(
            own.peer
                .as_ref()
                .map(interweave_transport_api::TransportIdentity::as_str)
                .unwrap_or_default()
                .into(),
        );
        self.cards.own_drawn = Some(drawn);
    }

    /// The network service stopped (Android's `ViewSide::take_stopped`):
    /// the share sheet closes as Cancel closes it, whether a Share runs or
    /// not, focus going where Cancel sends it, never the composer, and its
    /// line goes with it. At every stop, the lock's included -- after which
    /// the set-aside conversation shows again without the sheet -- since
    /// which kind a stop is is known only after the stopped window was
    /// drawn (contact-cards design 5.3, "The network service stopping or
    /// starting under the sheet";
    /// `the_sheet_closes_at_every_stop_and_the_kept_model_shows_none`).
    /// What the model still holds of the sheet's last Share is let go of
    /// at the next take ([`Self::take_share_left_owed`]), so no model shown
    /// after the stop opens the sheet or draws its line again.
    ///
    /// A sheet behind the card page its own control opened closes too: the
    /// way back to it goes, and so does the way back of an opening still
    /// queued, whose page then opens as the app options open it. Leaving
    /// the page shows what the window then shows, without the sheet, focus
    /// where the window puts it (contact-cards design 5.3, ux-designer's
    /// ruling of 2026-12-20 on "closes at every stop";
    /// `a_stop_behind_the_card_page_lets_the_sheet_go`).
    pub fn close_share_at_stop(&mut self) {
        if self.window.get_share_open() {
            self.window.invoke_close_share_unasked();
        }
        self.cards.return_to_share = None;
        for input in &mut self.shared.borrow_mut().inputs {
            if matches!(input, Input::Cards(CardsInput::OpenCardFromShare { .. })) {
                *input = Input::Cards(CardsInput::Open(Opened::OwnCard));
            }
        }
    }

    /// What a sheet left owes the model: [`Intent::ShareSheetLeft`] while
    /// the sheet is closed with no way back to it held and the model still
    /// holds what its last Share left, so the line goes with the sheet
    /// (design 5.3, "The line above the actions"). A Share under way is
    /// let go of once it ended, with no sheet up: a sheet closed by
    /// anything but the person -- another conversation or identity shown,
    /// a stop of the service ([`Self::close_share_at_stop`]) -- tells
    /// nothing of its Share once it is gone
    /// (design 5.3, "When something other than the person's action on the
    /// sheet closes the sheet"). Asked at each take, so a close by Cancel
    /// in the window is seen at the take after it. A sheet that closed
    /// while its Share ran lets that Share go unshown, so it holds nothing
    /// more of what the app changes on its own (design 5.3: "A change
    /// waits only while the sheet that shows the running Share is up").
    ///
    /// An open sheet over the conversation whose Share runs unshown -- one
    /// a window made again was told of -- owes
    /// [`Intent::ShareSheetOpened`]: from then on that Share holds what
    /// the app changes on its own, and its ending is told on this sheet
    /// (design 5.3, "One Share at a time in an identity"). So does a sheet
    /// that found that Share running at a render and whose Share was
    /// answered before this take told the model: it showed the Share
    /// running, and the model tells it its ending
    /// ([`UiModel::share_ended_unshown_in`]; tests/cards.rs
    /// `a_share_answered_before_the_sheet_over_it_is_told_is_told_its_ending`).
    pub(crate) fn take_share_left_owed(&self, model: &UiModel) -> Vec<ViewEvent> {
        if self.window.get_share_open() {
            return match (model.share_state(), self.cards.share_key.as_ref()) {
                (
                    ShareState::Running {
                        key, shown: false, ..
                    },
                    Some(sheet),
                ) if key == sheet => {
                    vec![ViewEvent::Intent(Intent::ShareSheetOpened(key.clone()))]
                }
                (_, Some(sheet))
                    if self.cards.share_following == SheetShare::Found
                        && model.share_ended_unshown_in(sheet) =>
                {
                    vec![ViewEvent::Intent(Intent::ShareSheetOpened(sheet.clone()))]
                }
                _ => Vec::new(),
            };
        }
        // A card page the sheet's own control opened is a way back, held
        // once its input is taken: one still queued counts as held.
        let opening = self
            .shared
            .borrow()
            .inputs
            .iter()
            .any(|input| matches!(input, Input::Cards(CardsInput::OpenCardFromShare { .. })));
        let left = self.cards.return_to_share.is_none() && !opening && model.share_sheet_holds();
        if !left {
            return Vec::new();
        }
        vec![ViewEvent::Intent(Intent::ShareSheetLeft)]
    }

    /// The share sheet's Share (contact-cards design 5.3, "While Share
    /// runs, and a Share that sends nothing"): followed from its press
    /// until a render after the model applied it finds it ended -- made,
    /// the sheet closes to its opener; its answer lost at a stop, it
    /// closes as Cancel closes it, the store deciding what the
    /// conversation shows; nothing sent, focus moves to the line above
    /// the actions. A model that no longer holds the Share at all -- one
    /// made again under the view with no stop told, as Android's reattach
    /// to its hub makes one -- closes the sheet as Cancel closes it too,
    /// telling nothing, as a stop does ([`Self::close_share_at_stop`];
    /// section 5.3, "The network service stopping or starting under the
    /// sheet"; `a_model_made_again_without_the_running_share_closes_the_sheet`).
    /// Not judged in a render the take makes before the model has the
    /// Share ([`CardScreens::rendering_in_take`]). Returns whether the
    /// sheet is held for it.
    ///
    /// A sheet opened over the conversation whose Share still runs -- the
    /// identity's one Share, which its model holds while no sheet shows it
    /// -- shows that Share as "While Share runs" says, held, with focus on
    /// Share, which cannot be activated again (design 5.3, "One Share at a
    /// time in an identity"; tests/cards.rs
    /// `a_sheet_opened_over_a_running_share_shows_it_held_with_focus_on_share`).
    /// A Share chosen on a sheet over another conversation while it runs
    /// sends nothing: the line shows, focused, and the sheet stays
    /// (`a_share_chosen_over_another_conversation_while_one_runs_shows_the_line`).
    fn render_share_run(&mut self, model: &UiModel, window: &AppWindow) -> bool {
        let state = model.share_state();
        let sheet = self.cards.share_key.clone();
        if sheet.as_ref().is_some_and(|k| state.running_in(k)) {
            // Found under way, not pressed here: a press follows it from
            // its take (`take_cards`).
            if self.cards.share_following == SheetShare::Idle {
                self.cards.share_following = SheetShare::Found;
                self.focus_new_control(SHARE_CONFIRM_FOCUS.to_owned(), true);
                // The take that tells the model this sheet shows it
                // (`take_share_left_owed`) runs at the wake.
                self.wake_after(std::time::Duration::ZERO);
            }
        } else if self.cards.share_following == SheetShare::Found
            && sheet
                .as_ref()
                .is_some_and(|k| model.share_ended_unshown_in(k))
        {
            // Found running, and answered before the take told the model
            // this sheet shows it: held as it was until that take, which
            // has the model tell its ending here
            // (`take_share_left_owed`), rather than closed as Cancel
            // closes it. The wake asked at the finding runs that take.
        } else if self.cards.share_following != SheetShare::Idle && !self.cards.rendering_in_take {
            self.cards.share_following = SheetShare::Idle;
            match state {
                // Closed by this render: the take that lets the model go
                // of the ending runs at the wake (`take_share_left_owed`).
                ShareState::Made { key } if sheet.as_ref() == Some(key) => {
                    window.invoke_share_made();
                    self.wake_after(std::time::Duration::ZERO);
                }
                ShareState::Lost { key } if sheet.as_ref() == Some(key) => {
                    window.invoke_close_share_unasked();
                    self.wake_after(std::time::Duration::ZERO);
                }
                // The line is made by this render: its request is asked
                // again until it lands (`View::focus_new_control`, as for
                // the editor's line, d8106b709).
                ShareState::NotSent { key, .. } if sheet.as_ref() == Some(key) => {
                    self.focus_new_control(SHARE_NOT_SENT_FOCUS.to_owned(), true);
                }
                // Chosen while the identity's Share of another conversation
                // runs: this one sent nothing, and its line, kept beside
                // that Share, is focused as any such line is.
                _ if sheet
                    .as_ref()
                    .is_some_and(|k| model.share_not_sent_line(k).is_some()) =>
                {
                    self.focus_new_control(SHARE_NOT_SENT_FOCUS.to_owned(), true);
                }
                // A model made again holding no Share: closed as Cancel
                // closes it, with no line.
                _ if window.get_share_open() => {
                    window.invoke_close_share_unasked();
                    self.wake_after(std::time::Duration::ZERO);
                }
                // For a sheet since closed.
                _ => {}
            }
        }
        if !window.get_share_open() {
            self.cards.share_following = SheetShare::Idle;
            self.cards.share_key = None;
        }
        let running = self.cards.share_following != SheetShare::Idle;
        window.set_share_running(running);
        // A Share found running shows its progress, and is named
        // `ShareCardSending`, from the sheet's first render: Share's label
        // there would read as an offer of a second Share. The 400 ms wait
        // is a press's on this sheet alone (contact-cards design 5.3, ux's
        // ruling REPLY 01a296e3;
        // `a_sheet_opened_over_a_running_share_shows_its_progress_at_once`).
        window.set_share_found(self.cards.share_following == SheetShare::Found);
        // The press's hold (app.slint `share-pressed`) passes to `running`
        // once the take has the Share; while its input still waits in the
        // queue -- a root renders before it takes -- it stays, and with
        // none queued (taken, or never queued) it goes. A sheet closed
        // before the take drops its hold in app.slint's `close-share-to`
        // and a take that refuses drops it in `take_cards`; this line ends
        // the hold of a Share that was taken, and
        // `the_sheet_is_held_from_the_press_before_the_take` fails on its
        // "closable once it ended" if it stops doing so.
        let queued = self
            .shared
            .borrow()
            .inputs
            .iter()
            .any(|i| matches!(i, Input::Cards(CardsInput::Share(..))));
        if !queued {
            window.set_share_pressed(false);
        }
        window.set_share_sending_label(text(UiText::ShareCardSending).into());
        window.set_share_progress_after(SHARE_PROGRESS_AFTER_MS);
        let line = sheet
            .as_ref()
            .filter(|_| !running)
            .and_then(|k| model.share_not_sent_line(k));
        window.set_share_not_sent(line.map_or("", text).into());
        running
    }

    fn render_share(&mut self, model: &UiModel, window: &AppWindow) {
        let key = match self.page {
            crate::Page::Conversation => self.shown.clone(),
            _ => None,
        };
        let offered = key.as_ref().and_then(|k| model.share_card(k)).is_some();
        window.set_share_offered(offered);
        window.set_share_label(text(UiText::ShareCard).into());
        // Closed here, the sheet's origin goes with it, as every close in
        // app.slint clears it: a sheet shown later from Rust is not the
        // offer's unless it says so (tests/cards.rs
        // `a_sheet_closed_from_rust_leaves_no_origin_to_the_next`).
        if !offered {
            window.set_share_open(false);
            window.set_share_from_offer(false);
        }
        // Another conversation shown under the sheet -- one that offers a
        // card too, as a notification opens one: the sheet closes as
        // Cancel closes it, so its Share never goes to a conversation it
        // did not name (`the_sheet_closes_when_another_conversation_is_shown`).
        if window.get_share_open()
            && self
                .cards
                .share_key
                .as_ref()
                .is_some_and(|was| key.as_ref() != Some(was))
        {
            window.invoke_close_share_unasked();
        }
        self.cards.share_key = if window.get_share_open() {
            self.cards.share_key.clone().or_else(|| key.clone())
        } else {
            None
        };
        // A share-again row's conversation, now shown: its share sheet
        // opens (design/2026-10-24-identity-key.md section 5.4), not the
        // offer's.
        if offered && key.is_some() && self.cards.share_after_select == key {
            self.cards.share_after_select = None;
            window.set_share_from_offer(false);
            window.set_share_open(true);
        }
        if window.get_share_open() && self.cards.share_key.is_none() {
            self.cards.share_key.clone_from(&key);
        }
        self.shared.borrow_mut().cards.shareable = key.clone().filter(|_| offered);
        let running = self.render_share_run(model, window);
        let title = key
            .as_ref()
            .map(|k| model.drawn_title(k))
            .unwrap_or_default();
        // The offer in an empty direct conversation (section 5.3): gone
        // because the conversation starts to show an item -- one arrived,
        // or an Undo brought one back -- while its button held focus,
        // focus goes to the conversation's header title, never the
        // composer and never the item, over the Undo's own focus on its
        // restored row, which `render_swipe` then leaves alone
        // (`focus_on_the_offer_goes_to_the_title_when_an_item_comes`,
        // `focus_on_the_offer_goes_to_the_title_when_an_undo_brings_an_item_back`).
        let offer_on = key.clone().filter(|k| model.share_card_offered(k));
        self.cards.offer_left_focused = self
            .cards
            .offer_on
            .clone()
            .filter(|_| offer_on.is_none() && window.get_focus_id() == OFFER_FOCUS)
            .filter(|was| key.as_ref() == Some(was));
        if self.cards.offer_left_focused.is_some() {
            self.focus_new_control(crate::channels::HEADER_FOCUS.to_owned(), false);
        }
        self.cards.offer_on.clone_from(&offer_on);
        window.set_share_offer(
            offer_on
                .map(|_| fill(text(UiText::ShareCardOffer), &[("title", &title)]))
                .unwrap_or_default()
                .into(),
        );
        if !running {
            self.render_share_form(model, window, &title);
        }
        // Details: whether this identity's card was shared here, and when.
        let details = match &key {
            Some(
                k @ ConversationKey::Direct {
                    endpoint: Some(_), ..
                },
            ) => model.card_shared_at(k).map_or_else(
                || text(UiText::DetailsNoCard).to_owned(),
                |at| {
                    fill(
                        text(UiText::DetailsCardShared),
                        &[("date", &self.clock.full_date(at))],
                    )
                },
            ),
            _ => String::new(),
        };
        window.set_details_card(details.into());
    }

    /// The sheet's form as the model holds it now (section 5.3): never
    /// drawn while a Share runs, so the sheet stays as it was when Share
    /// was chosen -- a fit told meanwhile is drawn with the ending, the
    /// line and the form from one answer
    /// (`a_running_share_holds_the_sheet`).
    fn render_share_form(&mut self, model: &UiModel, window: &AppWindow, title: &str) {
        window.set_share_title(fill(text(UiText::ShareCardTitle), &[("title", title)]).into());
        window.set_share_preview_heading(
            fill(text(UiText::ShareCardPreview), &[("title", title)]).into(),
        );
        window.set_share_edit_label(text(UiText::EditCard).into());
        window.set_share_create_label(text(UiText::CreateCard).into());
        // The key cannot be used: the sheet says why and leads to the card
        // page, over "no name yet" (design/2026-10-24-identity-key.md 4.3).
        let problem = model.key_problem();
        window.set_share_key_reason(problem.map_or("", key_reason).into());
        window.set_share_key_path(
            match problem {
                Some(KeyProblem::DirUnsafe { folder }) => folder.as_str(),
                _ => "",
            }
            .into(),
        );
        window.set_share_key_blocked(text(UiText::KeyCannotShareHere).into());
        window.set_share_open_card_label(text(UiText::KeyOpenCard).into());
        // The form by the card's name and its fit (section 5.3): what the
        // preview shows, the line over the limit, and the primary that
        // sends -- none when nothing fits.
        // The model's one reading of it, which a Share's ending compares
        // with the form it was chosen in (`UiModel::share_shown`).
        let shown = model.share_shown();
        let (form, photo_goes) = (shown.form, shown.photo_goes);
        let (action, limit) = match form {
            ShareForm::NoName => (None, None),
            ShareForm::Share => (Some(UiText::ShareCardAction), None),
            ShareForm::WithoutPhoto => (
                Some(UiText::ShareCardWithoutPhoto),
                Some(UiText::ShareCardNoPhoto),
            ),
            ShareForm::TooLarge => (None, Some(UiText::ShareCardTooLarge)),
        };
        window.set_share_no_name(if form == ShareForm::NoName {
            text(UiText::ShareCardNoName).into()
        } else {
            SharedString::new()
        });
        window.set_share_preview_name(
            model
                .identity()
                .map(|own| isolated(&own.name))
                .unwrap_or_default()
                .into(),
        );
        window.set_share_photo_goes(photo_goes);
        window.set_share_preview_photo(if photo_goes {
            text(UiText::ShareCardWithPhoto).into()
        } else {
            SharedString::new()
        });
        window.set_share_limit(limit.map_or("", text).into());
        // The note says what the primary sends, and stands only while
        // there is one that sends (section 5.3): with the photo, or of
        // the name alone; none in "no name yet" or when nothing fits
        // (tests/cards.rs
        // `every_share_sheet_form_draws_its_controls_and_opens_its_focus`).
        let note = action.map(|_| {
            if photo_goes {
                UiText::ShareCardNote
            } else {
                UiText::ShareCardNoteNoPhoto
            }
        });
        window.set_share_note(note.map_or("", text).into());
        window.set_share_action(action.map_or("", text).into());
        self.shared.borrow_mut().cards.share_without_photo = form == ShareForm::WithoutPhoto;
    }
}

/// Move's picker and confirmation, and where a Move and its Undo land
/// (identities design sections 10 and 11, contact-cards design section
/// 6.3 and section 9).
impl View {
    /// Move chosen in the menu of the route row drawn at `at`: the model's
    /// own input for the route, while the contact page shows it.
    pub(crate) fn route_move_event(&self, at: i32) -> Option<ViewEvent> {
        let source = self.cards.contact.clone()?;
        let (peer, endpoint) = usize::try_from(at)
            .ok()
            .and_then(|i| self.cards.routes_drawn.get(i))?
            .clone();
        Some(ViewEvent::Move(MoveInput::Open {
            source,
            peer,
            endpoint,
        }))
    }

    /// A Move done opens the moved-to contact's page, focus on its title
    /// (F20); its Undo, done, the source's page, focus on the moved
    /// route's row (cards section 9); either page's Back goes to the
    /// Contacts list, since the page before may be gone. Called before
    /// the card pages are drawn and before the outcome places focus,
    /// once per outcome, while a card page shows.
    pub(crate) fn follow_move(&mut self, model: &UiModel) {
        let Some(outcome) = model.outcome() else {
            return;
        };
        if self
            .cards
            .move_followed
            .is_some_and(|seen| outcome.id <= seen)
            || self.page != crate::Page::Cards
        {
            return;
        }
        self.cards.move_followed = Some(outcome.id);
        let moved = model
            .snackbar()
            .is_some_and(|s| s.confirms == interweave_human_ui_model::Confirmation::RouteMoved);
        let window = self.window.clone_strong();
        match &outcome.focus {
            Some(FocusTarget::ContactPage(target))
                if moved && outcome.announce.is_some() && model.contact(target).is_some() =>
            {
                self.open_contact(&window, target.clone());
                self.cards.landed = Some(Landed::Target(target.clone()));
            }
            Some(FocusTarget::RouteOpen { contact_id, .. })
                if outcome.announce == Some(interweave_human_ui_model::Announce::Restored)
                    && self.cards.contact.as_ref() != Some(contact_id)
                    && model.contact(contact_id).is_some() =>
            {
                self.open_contact(&window, contact_id.clone());
                self.cards.landed = Some(Landed::Source);
            }
            _ => {}
        }
    }

    /// Move's dialog as the model holds it: its rows as the Contacts list
    /// draws them, `ContactRoutes` under a title from two routes, and the
    /// confirmation's words. Focus goes to the picker's first row as it
    /// opens (cards section 9 item 1) and to the confirmation's Cancel as
    /// it shows; the picker's title and `MoveRouteNoneSameDevice` are said
    /// as it opens (identities design section 10). Returns what to say.
    pub(crate) fn render_move(&mut self, model: &UiModel) -> Option<String> {
        let window = self.window.clone_strong();
        let Some(dialog) = model.move_dialog() else {
            if self.cards.move_shown.take().is_some() {
                window.set_move_dialog(crate::generated::MoveDialogShown::default());
            }
            return None;
        };
        let stage = (dialog.id, dialog.confirmation.is_some());
        let id = i32::try_from(dialog.id).unwrap_or(i32::MAX);
        // The rows are the snapshot the picker opened with, avatars
        // included: once this dialog is drawn, each row keeps the photo it
        // was drawn with, since a photo read live (a contact deleted, its
        // photo changed, a read landing) would set the rows anew and drop
        // a focused row's focus
        // (`a_picker_row_keeps_its_photo_and_focus_when_the_contact_changes`).
        let drawn = window.get_move_dialog();
        let kept = (drawn.open && drawn.id == id).then_some(drawn.rows);
        let mut live = HashSet::new();
        let rows: Vec<crate::generated::MoveRowShown> = dialog
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let (has_photo, photo) =
                    if let Some(was) = kept.as_ref().and_then(|rows| rows.row_data(i)) {
                        (was.has_photo, was.photo)
                    } else {
                        let photo = self.photo_image(model, &row.contact, &mut live);
                        (photo.is_some(), photo.unwrap_or_else(no_photo))
                    };
                crate::generated::MoveRowShown {
                    title: row.title.as_str().into(),
                    routes: if row.routes >= 2 {
                        fill(
                            text(UiText::ContactRoutes),
                            &[("n", &row.routes.to_string())],
                        )
                        .into()
                    } else {
                        SharedString::new()
                    },
                    letters: initials(&row.contact.name).into(),
                    hue: contact_hue(&row.contact),
                    has_photo,
                    photo,
                }
            })
            .collect();
        let note = if dialog.left_out {
            text(UiText::MoveRouteNoneSameDevice)
        } else {
            ""
        };
        let confirmation = dialog.confirmation.as_ref();
        let shown = crate::generated::MoveDialogShown {
            open: true,
            id,
            picker: confirmation.is_none(),
            title: text(UiText::MoveRoutePickerTitle).into(),
            note: note.into(),
            rows: ModelRc::new(VecModel::from(rows)),
            sentence: confirmation
                .map(|c| c.sentence.english())
                .unwrap_or_default()
                .into(),
            last: confirmation
                .and_then(|c| c.last.as_ref())
                .map(interweave_human_ui_model::Said::english)
                .unwrap_or_default()
                .into(),
            peer_label: text(UiText::DetailsPeerId).into(),
            peer: dialog.full_peer().into(),
            move_label: text(UiText::Move).into(),
            pressed: confirmation.is_some_and(|c| c.pressed),
            cancel: text(UiText::Cancel).into(),
        };
        if !same_move_dialog(&window.get_move_dialog(), &shown) {
            window.set_move_dialog(shown);
        }
        if self.cards.move_shown == Some(stage) {
            return None;
        }
        self.cards.move_shown = Some(stage);
        if stage.1 {
            self.focus_new_control("move-cancel".to_owned(), true);
            None
        } else {
            self.focus_new_control("move-row:0".to_owned(), true);
            Some(if note.is_empty() {
                text(UiText::MoveRoutePickerTitle).to_owned()
            } else {
                fill(
                    text(UiText::AnnounceBoth),
                    &[
                        ("first", text(UiText::MoveRoutePickerTitle)),
                        ("rest", note),
                    ],
                )
            })
        }
    }
}

/// Whether two drawings of Move's dialog show the same: set again, the
/// rows would be made anew and a focused row would lose its focus.
fn same_move_dialog(
    a: &crate::generated::MoveDialogShown,
    b: &crate::generated::MoveDialogShown,
) -> bool {
    a.open == b.open
        && a.id == b.id
        && a.picker == b.picker
        && a.note == b.note
        && a.sentence == b.sentence
        && a.last == b.last
        && a.pressed == b.pressed
        && a.peer == b.peer
        && a.rows.row_count() == b.rows.row_count()
        && a.rows.iter().zip(b.rows.iter()).all(|(x, y)| {
            x.title == y.title
                && x.routes == y.routes
                && x.has_photo == y.has_photo
                && x.letters == y.letters
        })
}

/// A route as the contact page names it: the short `PeerId` and the route
/// label, as a direct conversation's title builds it.
fn route_title(
    peer: &interweave_transport_api::TransportIdentity,
    endpoint: &EndpointId,
) -> String {
    fill(
        text(UiText::DirectTitle),
        &[
            ("peer", &short_peer(peer.as_str())),
            ("route", endpoint.as_str()),
        ],
    )
}

/// Whether the model holds something of an editor that its closing or a
/// new editor's opening lets go ([`Intent::ForgetOwnPhoto`]): a photo
/// chosen or removed and not saved, or what the last Save left -- its
/// line, or its written state -- so no editor opens on another's
/// (`an_editor_opened_again_starts_with_no_save_ending`). A Save under
/// way is not let go by it: it ends as the facade side tells it.
fn editor_held(model: &UiModel) -> bool {
    model.own_photo().is_some()
        || matches!(
            model.own_save(),
            OwnSaveState::Saved | OwnSaveState::NotSaved(_)
        )
}

/// The photo the own card's editor shows: the chosen one once prepared,
/// none once removed; while a choice is prepared or after it proved
/// unusable, what it showed before that choice (design 5.2: the buttons
/// stay as they were; #449 F2); else the card's as saved.
fn edit_photo(model: &UiModel) -> Option<&Photo> {
    let saved = model.identity().and_then(|i| i.photo.as_ref());
    match model.own_photo() {
        Some(OwnPhotoStep::Preparing | OwnPhotoStep::Unusable) => {
            shown_by(model.own_photo_before(), saved)
        }
        step => shown_by(step, saved),
    }
}

/// What a step shows: its prepared photo, none once removed, else the
/// card's as saved.
fn shown_by<'a>(step: Option<&'a OwnPhotoStep>, saved: Option<&'a Photo>) -> Option<&'a Photo> {
    match step {
        Some(OwnPhotoStep::Prepared(photo)) => Some(photo),
        Some(OwnPhotoStep::Removed) => None,
        Some(OwnPhotoStep::Preparing | OwnPhotoStep::Unusable) | None => saved,
    }
}

/// The photo the editor's circle was given: a photo, or none.
struct DrawnPhoto(Option<Photo>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_inputs_past_the_cap_are_refused() {
        let b = IdentityKey::new("b");
        let mut inputs = PageInputs::default();
        for _ in 0..PAGE_INPUT_CAP {
            assert!(inputs.push(&b, CardsInput::Close));
        }
        assert!(!inputs.push(&b, CardsInput::ChoosePhoto));
        assert_eq!(inputs.queue.len(), PAGE_INPUT_CAP);
        assert_eq!(inputs.refused, 1);
        assert!(matches!(inputs.queue.back(), Some(CardsInput::Close)));
    }

    /// Inputs held for one identity's page are dropped when another's
    /// page holds one, and when the model shows no page of theirs.
    /// Mutation: `keep_for` keeping whatever page shows.
    #[test]
    fn page_inputs_are_held_for_their_own_page_alone() {
        let (a, b) = (IdentityKey::new("a"), IdentityKey::new("b"));
        let mut inputs = PageInputs::default();
        assert!(inputs.push(&b, CardsInput::Close));
        inputs.keep_for(Some(&b));
        assert_eq!(inputs.queue.len(), 1, "its own page kept");
        assert!(inputs.push(&a, CardsInput::ChoosePhoto));
        assert_eq!(inputs.queue.len(), 1, "b's dropped for a's");
        inputs.keep_for(Some(&b));
        assert!(inputs.queue.is_empty(), "a's dropped on b's page");
        assert!(inputs.push(&a, CardsInput::Close));
        inputs.keep_for(None);
        assert!(inputs.queue.is_empty(), "no page");
    }
}
