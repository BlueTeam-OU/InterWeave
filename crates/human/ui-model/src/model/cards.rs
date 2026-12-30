// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Contact cards in the model (plan §29 step 2; `human-client-ui.md` §3
//! and §13; ADR-0059, ADR-0063).
//!
//! A received card is a PROPOSAL, held apart from the messages: shown in
//! its conversation with the full `PeerId` beside the name it claims,
//! never in the conversation list, a notification or an announcement,
//! and offering Accept and Decline and nothing else -- no Keep. What it
//! would do is told before it runs: whether Accept creates a contact or
//! updates one (whose own edits stay), a contact of the same name on
//! another node, and a contact sharing its node. No key change is shown:
//! an `EndpointId` derives from its key, so a card with another key is
//! another route (ADR-0067 decision 5). The facade computes that
//! context, since only it holds the store and the key; the model only
//! shows it.
//!
//! A conversation's title becomes its contact's name once the person
//! accepted a card on its route, told apart by the short `PeerId` when
//! another contact has the same name.

use std::collections::BTreeMap;

use interweave_human_chat_protocol::Card;
use interweave_human_core::{NameKeys, RowId};
use interweave_transport_api::{EndpointId, TransportIdentity};

use super::swipe::{Confirmation, FocusTarget};
use super::{ConversationKey, Intent, ItemKey, RouteLabel, Table, UiModel};
use crate::labels::{UiText, fill, isolated, placeholder_en, short_peer};
use unicode_normalization::UnicodeNormalization as _;

/// A photo decoded for display, after Accept or from the person's own
/// card: the facade decodes it within the card's 256 × 256 bound. A
/// received photo is not decoded before Accept: the model holds the
/// card's bytes as they came, and a proposal exposes only
/// [`ProposalItem::has_photo`] (app-core's
/// `a_photo_reaches_the_screens_decoded_only_once_it_is_accepted_with_its_time`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Photo {
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
    /// Its pixels, RGBA, row by row.
    pub rgba: Vec<u8>,
}

/// The identity's own card as one share sent it, shown in its own card
/// row (contact-cards section 5.5): what went, never the card as it is
/// now -- an edit after the share does not rewrite the row (app-core's
/// `a_shared_card_is_its_own_card_row_as_it_went`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SentCard {
    /// The name and surname it carried, as one line.
    pub name: String,
    /// Its photo, decoded from the bytes it carried, if any.
    pub photo: Option<Photo>,
}

/// Why a name typed for a card or a contact cannot be saved, checked on
/// Save and shown under its field (design section 5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem {
    /// Empty, or spaces only.
    Needed,
    /// Over 64 characters after NFC.
    TooLong,
    /// A control, format, line or paragraph separator character.
    BadCharacters,
}

impl NameProblem {
    /// What its field says.
    #[must_use]
    pub const fn text(self) -> UiText {
        match self {
            Self::Needed => UiText::CardNameNeeded,
            Self::TooLong => UiText::CardNameTooLong,
            Self::BadCharacters => UiText::CardNameBadCharacters,
        }
    }
}

/// What is wrong with `name` as a card's name or surname, by the card's
/// own rule (`check_draft`, HUMAN-CHAT.md section Contact card), or
/// nothing: a name the facade would refuse is refused here first, with
/// the reason a person can act on.
#[must_use]
pub fn name_problem(name: &str) -> Option<NameProblem> {
    if name.trim().is_empty() {
        return Some(NameProblem::Needed);
    }
    let passes = |name: &str| {
        interweave_human_chat_protocol::check_draft(interweave_human_chat_protocol::CardDraft {
            name,
            surname: None,
            photo: None,
        })
        .is_ok()
    };
    if passes(name) {
        return None;
    }
    // The rule counts after NFC, which can lengthen a name. A character it
    // refuses is found first, in pieces short enough that length is not
    // the reason (a prefix of an NFC string is NFC), so a long name with a
    // line break is asked to lose the line break, which the person cannot
    // otherwise see; only a clean name is too long.
    let nfc: Vec<char> = name.nfc().collect();
    let max = interweave_human_chat_protocol::MAX_CARD_NAME_SCALARS;
    let clean = nfc
        .chunks(max)
        .all(|piece| passes(&piece.iter().collect::<String>()));
    if clean && nfc.len() > max {
        Some(NameProblem::TooLong)
    } else {
        Some(NameProblem::BadCharacters)
    }
}

/// What an edit does to a photo.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PhotoEdit {
    /// Leave it as it is.
    Keep,
    /// Remove it.
    Remove,
    /// The image the person chose, as its file holds it: re-encoded and
    /// stripped of every metadata block before anything keeps it.
    Chosen(Vec<u8>),
    /// The photo the facade side prepared from the last
    /// [`Intent::ChooseOwnPhoto`](crate::Intent::ChooseOwnPhoto), as the
    /// editor previewed it; the card stays as it was if there is none.
    /// The bytes are the facade side's own, never the view's.
    Prepared,
}

/// What a new photo choice falls back to, as the model shows it: the
/// facade side keeps a prepared photo as the fallback only when its number
/// is the one named here, found under any answer the model has not taken
/// yet, so a Save writes what the editor showed (#449 F4; app-core's
/// `a_choices_fallback_is_what_the_model_showed` and
/// `a_basis_finds_its_photo_under_an_answer_not_taken`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhotoBasis {
    /// The saved card's photo, or none.
    Card,
    /// Removed in the editor.
    Removed,
    /// The prepared photo of this choice.
    Prepared(u64),
}

/// The photo the own card's editor holds, chosen and not yet saved
/// (contact-cards design section 5.2, "The photo").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnPhotoStep {
    /// Being prepared: the circle shows progress, and Save waits for it.
    Preparing,
    /// Prepared: exactly what a share sends, decoded for the preview.
    Prepared(Photo),
    /// It could not be read or prepared: the card stays as it was
    /// (`PhotoUnusable`).
    Unusable,
    /// Removed in the editor, which Save writes (design 5.2 as #443
    /// proposes it: an unsaved change, with no snackbar and no Undo).
    Removed,
}

/// Where the own card editor's Save stands (contact-cards design section
/// 5.2, "While Save runs, and a Save that writes nothing"): the editor
/// closes, and says saved, only once the store has written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OwnSaveState {
    /// No Save since the editor's last ending, or the editor let go.
    #[default]
    Idle,
    /// A Save is under way: Save shows `CardSaving`, and nothing the
    /// editor holds changes until it ends.
    Saving,
    /// The last Save wrote: what the editor closes on.
    Saved,
    /// The last Save wrote nothing: this line shows above Save.
    NotSaved(NotSavedLine),
}

/// Where the share sheet's Share stands (contact-cards design 5.3, "While
/// Share runs, and a Share that sends nothing"): the sheet closes only
/// once the card's row is made, and a Share that sent nothing is said on
/// the sheet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ShareState {
    /// No Share since the sheet was last left, or none ever.
    #[default]
    Idle,
    /// A Share of `key`'s conversation is under way, chosen while the
    /// sheet showed `chosen`: the sheet is held, and a second Share of
    /// this identity asks nothing, until the facade side ends it: one
    /// Share at a time in an identity (design 5.3, j367). Each identity
    /// has a model of its own, so this is that identity's one Share.
    Running {
        /// The conversation it shares in.
        key: ConversationKey,
        /// What the sheet showed when it was chosen.
        chosen: ShareShown,
        /// Whether a share sheet over `key` shows it now. A Share chosen
        /// on a sheet starts shown. A Share the model was told of
        /// ([`UiModel::share_carried`]) starts unshown, and so does one
        /// whose sheet was left before it answered. Only a shown Share
        /// holds what the app changes on its own, and only a shown
        /// Share's ending is told (design 5.3: "A change waits only while
        /// the sheet that shows the running Share is up"; "A Share's
        /// ending is told only on a sheet that showed that Share
        /// running").
        shown: bool,
    },
    /// The last Share made its row: what the sheet closes on.
    Made {
        /// The conversation it shared in.
        key: ConversationKey,
    },
    /// The answer to the last Share was lost at a stop of the service
    /// that had taken it: its row may have been written or not, as after
    /// a kill (design 5.3, "A kill while Share runs"), so the sheet says
    /// neither, and closes as Cancel closes it; the store decides what the
    /// conversation shows.
    Lost {
        /// The conversation it was chosen in.
        key: ConversationKey,
    },
    /// The last Share sent nothing: the line above the sheet's actions,
    /// `ShareCardNotSentChanged` when `changed`, else `ShareCardNotSent`.
    NotSent {
        /// The conversation it was chosen in.
        key: ConversationKey,
        /// Whether the sheet's form, measured again as the Share ended,
        /// differs from the one it was chosen in. Decided once, then.
        changed: bool,
    },
}

impl ShareState {
    /// The line above the sheet's actions for `key`'s sheet, if a Share
    /// there sent nothing.
    #[must_use]
    pub fn not_sent_line(&self, key: &ConversationKey) -> Option<UiText> {
        match self {
            Self::NotSent { key: k, changed } if k == key => Some(if *changed {
                UiText::ShareCardNotSentChanged
            } else {
                UiText::ShareCardNotSent
            }),
            _ => None,
        }
    }

    /// Whether a Share of `key`'s conversation is under way.
    #[must_use]
    pub fn running_in(&self, key: &ConversationKey) -> bool {
        matches!(self, Self::Running { key: k, .. } if k == key)
    }

    /// Whether a Share runs and a share sheet shows it. This is what
    /// holds the changes the app makes on its own (design 5.3, "While
    /// the sheet shows its Share running").
    #[must_use]
    pub const fn shown_running(&self) -> bool {
        matches!(self, Self::Running { shown: true, .. })
    }
}

/// The line on a sheet over another conversation of an identity whose
/// Share runs, after a Share chosen there sent nothing (design 5.3, "One
/// Share at a time in an identity"). It is kept beside the running Share
/// and does not end it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BesideLine {
    /// The conversation of the sheet that shows it.
    key: ConversationKey,
    /// `ShareCardNotSentChanged` when the form measured again differs
    /// from the form it was chosen in.
    changed: bool,
}

/// What the share sheet shows, as far as a Share's ending compares it
/// (design 5.3: "the primary changed or is gone, the preview lost its
/// photo, or another state replaced the preview"): the key's form, the
/// form by the card's name and fit, and whether the photo goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShareShown {
    /// The key cannot be used: identity-key §4.3's form, over every other.
    pub keyed: bool,
    /// The form by the card's name and its fit.
    pub form: ShareForm,
    /// Whether the preview shows the card's photo, which then goes.
    pub photo_goes: bool,
}

/// The line above Save after a Save that wrote nothing (design 5.2, "The
/// line above Save").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotSavedLine {
    /// The text it shows.
    pub text: NotSavedText,
    /// Whether the photo stopped the Save that left it: it showed
    /// `CardNotSavedPhoto` or `CardNotSavedPhotoSlow`, or is the
    /// `CardNotSaved` one of those became. Only then does a picture found
    /// unusable make it `CardNotSavedPhoto`.
    pub from_photo: bool,
}

/// Which of the three lines above Save shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSavedText {
    /// `CardNotSaved`: the store refused, the queue's bound dropped it,
    /// or a photo line's cause changed since.
    NotSaved,
    /// `CardNotSavedPhoto`: the new photo cannot be used.
    Photo,
    /// `CardNotSavedPhotoSlow`: the new photo was not ready within the
    /// bound, and is still being prepared.
    PhotoSlow,
}

impl NotSavedText {
    /// The text this line shows.
    #[must_use]
    pub const fn text(self) -> UiText {
        match self {
            Self::NotSaved => UiText::CardNotSaved,
            Self::Photo => UiText::CardNotSavedPhoto,
            Self::PhotoSlow => UiText::CardNotSavedPhotoSlow,
        }
    }
}

/// How a Save of the own card ended, as the facade side told it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnSaveEnd {
    /// The store wrote it.
    Written,
    /// Nothing was written: the store refused, or the queue's bound
    /// dropped it before its write started.
    NotWritten,
    /// Nothing was written: the photo it waited for cannot be used.
    PhotoUnusable,
    /// Nothing was written: the photo it waited for was not ready within
    /// the bound; its preparation goes on.
    PhotoNotReady,
}

/// What the own card editor's last photo or Save change owes the live
/// region, once (design 5.2, "Focus and speech in the photo step"): a view
/// announces `text` when `seq` is one it has not announced, so nothing is
/// read twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnSaid {
    /// This announcement's mark ([`crate::mark::next_mark`]): each new
    /// one is above every one before it, of any model.
    pub seq: u64,
    /// `PhotoAdded`, `PhotoUnusable`, or `CardNotSavedPhoto` in its place.
    pub text: UiText,
}

/// A contact named in a proposal's context.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContactRef {
    /// The store's id for it.
    pub contact_id: String,
    /// Its name, as accepted or edited.
    pub name: String,
}

/// How a card's identity key stands against its route's record.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum KeyView {
    /// The route records no key: the first card on it, or a typed one.
    New,
    /// The card carries the recorded key.
    Same,
}

/// What a received card would do, as the facade read it from the store.
/// Accept carries the one the person was shown, and the facade refuses it
/// when the store no longer agrees, so no Accept writes what was not shown.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProposalContext {
    /// The contact holding the card's route, which Accept updates.
    pub updates: Option<ContactRef>,
    /// Contacts on another endpoint of the card's `PeerId`.
    pub shares_node: Vec<ContactRef>,
    /// Contacts of the card's name on other `PeerId`s.
    pub same_name: Vec<ContactRef>,
    /// Contacts holding the card's key on another `PeerId`.
    pub key_matches: Vec<ContactRef>,
    /// The key against the route's record.
    pub key: KeyView,
    /// The card's key's fingerprint, 16 lowercase hex characters.
    pub fingerprint: String,
    /// Accept would write nothing (design section 5.4.1, case S): a
    /// contact holds the route under the key the card carries, and each
    /// of its values is the person's or already the card's. The proposal
    /// then offers Close alone.
    pub changes_nothing: bool,
    /// Which of the contact's values Accept would change and which of the
    /// person's own it keeps (cases U and E); empty with no contact.
    pub values: ValueChanges,
}

/// What Accept would do to the contact holding the card's route, value by
/// value (contact-cards design section 5.4.1, cases U and E).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ValueChanges {
    /// The name it would take, when it changes.
    pub new_name: Option<String>,
    /// The card's name differs from one the person chose, which stays.
    pub kept_name: bool,
    /// What becomes of the contact's photo.
    pub photo: PhotoChange,
}

/// What Accept would do to the contact's photo (contact-cards design
/// section 5.4.1, cases U and E): one line, or none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PhotoChange {
    /// Nothing changes, and nothing is said.
    #[default]
    Unchanged,
    /// The card's photo would replace the contact's (`CardUpdatesPhoto`).
    New,
    /// The card carries none, so the contact's, which the person did not
    /// choose, would go (`CardUpdatesPhotoRemoved`).
    Removed,
    /// The person chose the contact's photo, which stays whatever the
    /// card carries (`CardKeepsPhoto`).
    Kept,
    /// The card carries a photo, and the person removed the contact's:
    /// it stays without one and the card's is not used
    /// (`CardKeepsNoPhoto`, contact-cards design 5.4.1).
    KeptNone,
}

/// What became of a proposal the person answered: what the confirmation
/// row and the snackbar say (contact-cards design sections 5.4.2, 5.4.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardOutcome {
    /// Accepted: a contact was created or updated.
    Accepted {
        /// The contact.
        contact_id: String,
        /// The contact's name as the Accept wrote it.
        name: String,
        /// Whether Accept created it (cases N, D and P) rather than
        /// updating one (U and E).
        created: bool,
        /// The card carried a photo that did not decode within its
        /// bound, so the contact was saved without it.
        photo_dropped: bool,
        /// The contact's previous photo, which the person did not
        /// choose, went with this Accept (`CardPhotoNotUsedRemoved` when
        /// `photo_dropped` too).
        photo_removed: bool,
    },
    /// Declined: nothing was written.
    Declined,
}

/// A card committed unread, with its context: what [`UiModel::card_received`]
/// takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    /// Its unread row.
    pub row: RowId,
    /// The authenticated source peer.
    pub peer: TransportIdentity,
    /// The source endpoint: the remote identity it presents.
    pub endpoint: EndpointId,
    /// The parsed card.
    pub card: Card,
    /// When it was committed, on the local wall clock.
    pub received_at: u64,
    /// What Accept would do.
    pub context: ProposalContext,
}

/// What Accept's context line says it will do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceptLine {
    /// Create a contact.
    Creates,
    /// Update this contact, whose own edits stay.
    Updates(String),
    /// Nothing: this contact already matches the card (case S).
    Matches(String),
}

/// A note a proposal shows before Accept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposalNote {
    /// A contact of the same name on another node, which the note links
    /// to (`ShowContact`, contact-cards design 5.4.1).
    SameName(ContactRef),
    /// A contact on the same node, another identity of it.
    SharesNode(String),
    /// A contact holding the same key on another node.
    KeyMatches(String),
}

/// A proposal as its conversation shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalItem {
    /// Its unread row, which Accept and Decline name.
    pub row: RowId,
    /// The full `PeerId`, always beside the name.
    pub peer: TransportIdentity,
    /// The route label the peer asserts.
    pub route: RouteLabel,
    /// The name and surname the card claims, as plain text.
    pub name: String,
    /// Whether the card carries a photo; it is not decoded before Accept.
    pub has_photo: bool,
    /// The card's key's fingerprint.
    pub fingerprint: String,
    /// The key against the route's record.
    pub key: KeyView,
    /// What Accept will do.
    pub accept: AcceptLine,
    /// The notes to show before Accept.
    pub notes: Vec<ProposalNote>,
    /// Which values Accept changes and which edits it keeps.
    pub values: ValueChanges,
    /// When it arrived.
    pub received_at: u64,
    /// The contacts could not be read: the card was compared with none, so
    /// it shows `CardContactsUnread` in place of its case, with no notes,
    /// and offers no Accept (design/2026-10-27-start-window.md section 11).
    pub contacts_unread: bool,
    /// Case P: how many contacts on the card's `PeerId` there are besides
    /// the one its note names (`CardSharesDeviceMany`).
    pub shares_node_others: usize,
}

impl ProposalItem {
    /// Accept's label, which says what it does before it runs (design
    /// section 5.4.1): Close when the card changes nothing, Update
    /// contact when a contact holds the route,
    /// Accept as a new contact beside one of the same name on another
    /// `PeerId` or one on the same device, else Accept.
    #[must_use]
    pub fn accept_text(&self) -> UiText {
        match self.accept {
            AcceptLine::Matches(_) => UiText::Close,
            AcceptLine::Updates(_) => UiText::UpdateContact,
            AcceptLine::Creates
                if self.notes.iter().any(|n| {
                    matches!(n, ProposalNote::SameName(_) | ProposalNote::SharesNode(_))
                }) =>
            {
                UiText::AcceptAsNew
            }
            AcceptLine::Creates => UiText::CardAccept,
        }
    }

    /// Which ways the proposal's row swipes (contact-cards design section
    /// 5.4.4): toward the line's end Accept, toward its start Decline.
    /// Case S moves neither way, since Close is no swipe action. A row
    /// that shows `CardSameName` -- case D, and P, U or E when Accept
    /// would write a clashing name -- never accepts by swipe (the owner's
    /// O2, "whenever warned"): a swipe can happen without reading, and a
    /// stranger saved under a contact's name by a stray thumb is the
    /// impersonation ADR-0059 makes visible. Its Accept button, or its
    /// menu's Accept, saves it: each pressed on purpose, beside the
    /// warning (`a_proposal_swipes_both_ways_but_never_accepts_when_warned_or_moves_in_s`).
    /// Judged on what the row shows now, so a row judged again after a
    /// change (5.4.5) swipes as it then reads.
    #[must_use]
    pub fn swipe(&self) -> CardSwipe {
        let closes = matches!(self.accept, AcceptLine::Matches(_));
        let warned = self
            .notes
            .iter()
            .any(|n| matches!(n, ProposalNote::SameName(_)));
        CardSwipe {
            accept: !closes && !warned && !self.contacts_unread,
            decline: !closes,
        }
    }
}

/// Which ways a proposal's row swipes, named by the direction of reading
/// as [`super::swipe::SwipeOffer`] is: the view mirrors them right to left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CardSwipe {
    /// Toward the line's end: Accept, under the label of its case.
    pub accept: bool,
    /// Toward the line's start: Decline.
    pub decline: bool,
}

/// Why a contact page's route rows show no trust word, said once above
/// the first of them ([`UiModel::contact_trust_line`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContactTrustLine {
    /// `ContactTrustUnread`, or its "As" form: the words, filled.
    Unread(crate::Said),
    /// `ContactTrustNotPermitted`, a host text with no "As" form.
    NotPermitted,
}

/// What a route row's menu holds, in its order (identities design
/// section 10); the menu button is drawn only when one of them is true.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RouteActions {
    /// Move to another contact.
    pub move_: bool,
    /// Remove from this contact.
    pub remove: bool,
}

impl RouteActions {
    /// Whether the menu holds anything, so its button is drawn.
    #[must_use]
    pub const fn any(self) -> bool {
        self.move_ || self.remove
    }
}

/// Why the command line's Move of a route is refused, nothing sent
/// ([`UiModel::move_route_now`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveRefusal {
    /// No contact of the identity in front has the source's id.
    NoSuchContact,
    /// The source holds no such route.
    NotInSource,
    /// The source is the target.
    SameContact,
    /// No contact of the identity in front has the target's id: another
    /// identity's contact is never one (ADR-0061 decision 4).
    NoSuchTarget,
    /// The target holds a route of the route's `PeerId` already: a
    /// contact holds one route per `PeerId`.
    PeerHeld,
}

/// One route of a contact, for its page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteView {
    /// The `PeerId`.
    pub peer: TransportIdentity,
    /// The remote identity's `EndpointId`.
    pub endpoint: EndpointId,
    /// The fingerprint of the key an accepted card recorded, if any: a
    /// typed route has none, and shows nothing shaped like one.
    pub fingerprint: Option<String>,
}

/// A contact, for its page and for titles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactView {
    /// The store's id for it.
    pub contact_id: String,
    /// Its name.
    pub name: String,
    /// Whether the name came from a card (else the person wrote it).
    pub name_from_card: bool,
    /// When the name was last set, if known.
    pub name_at: Option<u64>,
    /// Where the photo came from, if there is one: from a card or not.
    /// The person's removal is theirs too: a photo of `None` with
    /// `Some(false)` here is one the person took away.
    pub photo_from_card: Option<bool>,
    /// When the photo was last set or removed, if known.
    pub photo_at: Option<u64>,
    /// The photo, decoded for display.
    pub photo: Option<Photo>,
    /// Its routes.
    pub routes: Vec<RouteView>,
}

/// A contact's title on its own row and on its page
/// ([`UiModel::contact_row_title`]), in its three parts: the template's
/// words before the name, the name, and the mark after it. A view draws
/// the name ellipsised and the parts around it whole, so a long name at
/// a phone's width never cuts the mark away (contact-cards design 6.1,
/// "Long names"; ui-slint's `tests/cards.rs`
/// `a_long_twin_names_mark_stays_whole_at_a_phones_width`); a screen
/// reader is given [`ContactRowTitle::text`], the whole title.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContactRowTitle {
    /// The template's text before the name: empty in English.
    pub before: String,
    /// The name, isolated.
    pub name: String,
    /// The template's text after the name, the mark in it: empty when
    /// the title is the name alone.
    pub after: String,
}

impl ContactRowTitle {
    /// The whole title, as one line: what the row and the page's title
    /// are labelled with.
    #[must_use]
    pub fn text(&self) -> String {
        format!("{}{}{}", self.before, self.name, self.after)
    }

    /// `template` filled with `values`, split around its `{name}`, which
    /// takes `name`. A template without `{name}` is the whole of
    /// `before`, so the title still reads it whole.
    fn around(template: &str, name: String, values: &[(&str, &str)]) -> Self {
        match template.split_once("{name}") {
            Some((before, after)) => Self {
                before: fill(before, values),
                name,
                after: fill(after, values),
            },
            None => Self {
                before: fill(template, values),
                ..Self::default()
            },
        }
    }
}

/// Whether the identity's own card fits the profile's payload limit, as
/// the facade side measured it with the encoding a share sends
/// (`card_fits`, contact-cards design 5.3, "Too large for this
/// profile").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardFit {
    /// The card as held -- its photo with it, when it has one -- fits.
    Fits,
    /// Only the card without its photo fits.
    WithoutPhoto,
    /// Not even the card without its photo fits.
    TooLarge,
}

/// What the share sheet offers, by the identity's card and its fit
/// (contact-cards design 5.3). The key-unusable form (identity-key
/// §4.3) is the key's, which the view asks first and which wins over
/// every one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareForm {
    /// The card has no name yet: `ShareCardNoName` in the preview's
    /// place, and Add your name (`CreateCard`) as the primary.
    NoName,
    /// The preview and Share: the card as held goes, or its fit is not
    /// known yet, in which case a Share over the limit sends nothing
    /// (the facade side's `CardNotSent`).
    Share,
    /// The preview with initials in the photo's place, `ShareCardNoPhoto`,
    /// and Share without the photo.
    WithoutPhoto,
    /// `ShareCardTooLarge`, and no primary.
    TooLarge,
}

/// The identity in front, for its page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityView {
    /// The identity.
    pub endpoint: EndpointId,
    /// Its own card's name and surname.
    pub name: String,
    /// Its own card's name alone, as the person typed it.
    pub given: String,
    /// Its own card's surname, if any.
    pub surname: Option<String>,
    /// Whether its own card has a photo.
    pub has_photo: bool,
    /// Its own card's photo, decoded for display: exactly what a share
    /// sends.
    pub photo: Option<Photo>,
    /// Its key: its fingerprint, or why it cannot be used.
    pub key: OwnKey,
    /// This node's `PeerId`, beside the fingerprint, once known.
    pub peer: Option<TransportIdentity>,
    /// Whether the person has saved its own card (the store's
    /// `own_cards.person_saved`): `false` is the share sheet's "No name
    /// yet" whatever the card's name reads, `true` from the first Save,
    /// the route label kept as the name included (contact-cards design
    /// 5.3; `the_sheets_no_name_form_follows_the_saved_mark_not_the_name`).
    pub person_saved: bool,
}

/// An identity's own key as the client can use it
/// (design/2026-10-24-identity-key.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnKey {
    /// It opened: its fingerprint, 16 lowercase hex characters.
    Ready {
        /// The fingerprint.
        fingerprint: String,
    },
    /// It was refused at open, for this reason.
    Unusable(KeyProblem),
}

impl OwnKey {
    /// The fingerprint, when the key opened.
    #[must_use]
    pub fn fingerprint(&self) -> Option<&str> {
        match self {
            Self::Ready { fingerprint } => Some(fingerprint),
            Self::Unusable(_) => None,
        }
    }
}

/// Why an identity's key cannot be used, in the person's terms (section 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyProblem {
    /// The platform no longer lets the client use it.
    LostOnDevice,
    /// Protected less than this device requires.
    BelowDevice,
    /// Saved on another device and usable only there.
    OtherDevice,
    /// A format this version does not know; a newer one may read it.
    NewerVersion,
    /// Not a valid key file for this identity.
    Damaged,
    /// Other users may read or change it.
    Exposed,
    /// The key folder is not one only this account owns.
    DirUnsafe {
        /// The folder's full path, shown under the reason.
        folder: String,
    },
    /// A problem that may be temporary.
    NotNow,
    /// Gone from this device after the card was shared.
    Missing,
}

impl KeyProblem {
    /// Whether Try again is offered: for a problem that may pass, or a
    /// folder the person can fix.
    #[must_use]
    pub const fn offers_try_again(&self) -> bool {
        matches!(self, Self::NotNow | Self::DirUnsafe { .. })
    }
}

/// Where Try again stands on the card page (section 6), this session:
/// held until the page is left. No step makes a new key: the key is the
/// identity (ADR-0067 decision 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyStep {
    /// Try again refused with the same kind.
    StillNotNow,
}

/// How many proposals shown and read the model holds: as many as the
/// facade holds read copies of (app-core's `READ_COPY_CAP`, which a test
/// there holds equal), since past it an Accept could only fail.
pub const READ_PROPOSAL_CAP: usize = 256;

/// The model's card state.
#[derive(Debug, Clone, Default)]
pub(super) struct Cards {
    proposals: BTreeMap<RowId, Proposal>,
    /// The proposals shown and so read: their durable copy is gone, and
    /// they last until the session ends unless the person acts or hides
    /// their conversation (RETENTION.md: unread until shown, gone at exit
    /// once shown).
    read: std::collections::BTreeSet<RowId>,
    /// The order they were read in, oldest first: the cap's eviction order.
    read_order: std::collections::VecDeque<RowId>,
    /// The read proposals a conversation hide took off the list while its
    /// snackbar is up (message-swipe design §10): still held, so the Undo
    /// brings them back in place, but shown and counted nowhere
    /// ([`Self::held`], [`UiModel::proposals`], [`UiModel::card_actions`]).
    /// Only read proposals are put here ([`Self::hide`]); the snackbar
    /// closing drops them ([`Self::drop_hidden`]).
    hidden: std::collections::BTreeSet<RowId>,
    contacts: Vec<ContactView>,
    /// Each contact's name keys, at its index in `contacts`: made once
    /// per list, so a title asks the same-name rule without remaking
    /// every contact's keys.
    name_keys: Vec<NameKeys>,
    identity: Option<IdentityView>,
    /// When each conversation last shared its identity's card, this
    /// session: what the conversation's details show.
    shared: BTreeMap<ConversationKey, u64>,
    /// The confirmation rows Accepts left this session, in place of their
    /// proposals (contact-cards design 5.4.2), up to [`READ_PROPOSAL_CAP`],
    /// the oldest going first.
    answers: BTreeMap<RowId, CardAnswer>,
    /// The answers left since the contacts were last listed: each row's
    /// contact may not be held yet, the directory that holds it being on
    /// its way after the Accept, and [`UiModel::card_answers`] draws the
    /// row all the same until a listing says otherwise.
    unlisted: std::collections::BTreeSet<RowId>,
    /// Try again, on the card page.
    key_step: Option<KeyStep>,
    /// The editor's chosen photo, until it is saved or the editor closes.
    own_photo: Option<OwnPhotoStep>,
    /// What the editor showed before the choice being prepared, or found
    /// unusable: a prepared photo, a removal, or (`None`) the saved card's
    /// (design 5.2: the buttons stay as they were before the choice).
    own_photo_before: Option<OwnPhotoStep>,
    /// The last choice's number: an answer for an earlier one is not
    /// this one's.
    own_photo_seq: u64,
    /// The number of the choice whose prepared photo the editor shows,
    /// or showed before the choice now held.
    own_photo_shown_seq: u64,
    /// Where the editor's Save stands.
    own_save: OwnSaveState,
    /// What the editor's last photo or Save change announces, if anything.
    own_said: Option<OwnSaid>,
    /// The read-proposal bound when a test build set one lower than
    /// [`READ_PROPOSAL_CAP`] (`UiModel::set_bounds_for_test`).
    cap: Option<usize>,
    /// The own card's fit as the facade side last measured it; `None`
    /// until it has (its key or this node's `PeerId` not yet held).
    fit: Option<CardFit>,
    /// Where the share sheet's Share stands.
    share: ShareState,
    /// The line of a Share chosen on a sheet over another conversation
    /// while `share` ran, kept beside it.
    share_beside: Option<BesideLine>,
    /// A notification's opening that came while a Share ran, held until
    /// the Share ends (design 5.3, "A notification opened while Share
    /// runs").
    share_opening: Option<HeldOpening>,
    /// How a Share no sheet was known to show ended -- `Made`, `Lost` or
    /// `NotSent` -- while `share` went to `Idle`: kept so a sheet that
    /// had already rendered it running, and had not yet told the model so
    /// ([`UiModel::share_sheet_opened`] at the next take), is told its
    /// ending all the same ([`UiModel::share_ended_unshown_in`]). At most
    /// one, the last Share's: read only while `share` is `Idle`, so a
    /// Share run since hides it until its own ending replaces it; gone
    /// with the sheet's leaving, or once a sheet took it.
    share_unshown_end: Option<ShareState>,
}

/// A notification's opening held behind a running Share
/// ([`UiModel::hold_opening_while_sharing`]).
#[derive(Debug, Clone)]
enum HeldOpening {
    /// The Share has not ended.
    Waiting(crate::NotificationOpened),
    /// The Share made its row, or the sheet closed before it answered:
    /// the opening is carried out now
    /// ([`UiModel::take_opening_after_share`]).
    Due(crate::NotificationOpened),
}

/// The confirmation row an Accept leaves in its proposal's place: "You
/// saved {name} as a contact." or "You updated your contact {name}.",
/// the name as the contact holds it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardAnswer {
    /// The card's row: where it stands, and what an Undo takes back.
    pub row: RowId,
    /// The route the card came on.
    pub peer: TransportIdentity,
    /// The route's endpoint.
    pub endpoint: EndpointId,
    /// The contact saved or updated.
    pub contact_id: String,
    /// The contact's name as the Accept wrote it: what the row says until
    /// the contacts are listed and the held contact's own name stands.
    pub name: String,
    /// Whether it was created (cases N, D and P) rather than updated.
    pub created: bool,
    /// The card's photo did not decode and was not saved
    /// (`CardPhotoNotUsed`).
    pub photo_dropped: bool,
    /// The contact's previous photo went too (`CardPhotoNotUsedRemoved`
    /// in place of `CardPhotoNotUsed`).
    pub photo_removed: bool,
    /// When the card arrived: its place in the conversation.
    pub received_at: u64,
}

impl Cards {
    /// The unread proposals of a conversation: what showing it reads.
    pub(super) fn unread_in(&self, peer: &TransportIdentity, endpoint: &EndpointId) -> Vec<RowId> {
        self.proposals
            .values()
            .filter(|p| &p.peer == peer && &p.endpoint == endpoint && !self.read.contains(&p.row))
            .map(|p| p.row)
            .collect()
    }

    /// Every proposal held and not hidden by a conversation hide, with
    /// whether it was read: what a conversation is listed by, unread or
    /// read (start-window design §3).
    pub(super) fn held(&self) -> impl Iterator<Item = (&Proposal, bool)> {
        self.proposals
            .values()
            .filter(|p| !self.hidden.contains(&p.row))
            .map(|p| (p, self.read.contains(&p.row)))
    }

    /// The proposals of a conversation a hide may take with it: read,
    /// held, and not hidden already.
    pub(super) fn read_in(&self, peer: &TransportIdentity, endpoint: &EndpointId) -> Vec<RowId> {
        self.held()
            .filter(|(p, was_read)| *was_read && &p.peer == peer && &p.endpoint == endpoint)
            .map(|(p, _)| p.row)
            .collect()
    }

    /// Hide the read proposals `rows` for the session.
    pub(super) fn hide(&mut self, rows: &[RowId]) {
        self.hidden
            .extend(rows.iter().filter(|r| self.read.contains(r)));
    }

    /// Show the proposals `rows` again.
    pub(super) fn unhide(&mut self, rows: &[RowId]) {
        for row in rows {
            self.hidden.remove(row);
        }
    }

    /// Whether a conversation hide took the proposal at `row` off the list.
    pub(super) fn is_hidden(&self, row: RowId) -> bool {
        self.hidden.contains(&row)
    }

    /// The hidden proposals among `rows` leave the session. The rows that
    /// were still held and hidden are returned: the facade side holds a
    /// copy of each.
    pub(super) fn drop_hidden(&mut self, rows: &[RowId]) -> Vec<RowId> {
        let mut dropped = Vec::new();
        for row in rows {
            if self.hidden.contains(row) && self.resolved(*row).is_some() {
                dropped.push(*row);
            }
        }
        dropped
    }

    /// Stop holding `conversation`'s unread proposals, which stay unread in
    /// the store for its next opening. A read one has no stored row and
    /// stays, under [`READ_PROPOSAL_CAP`].
    pub(super) fn let_go_unread(&mut self, conversation: &ConversationKey) {
        if let ConversationKey::Direct {
            peer,
            endpoint: Some(at),
        } = conversation
        {
            for row in self.unread_in(peer, at) {
                self.proposals.remove(&row);
            }
        }
    }

    /// How many read proposals are held: what [`READ_PROPOSAL_CAP`] bounds.
    pub(super) fn read_count(&self) -> usize {
        self.read.len()
    }

    /// The conversation of a proposal held unread: `None` once it was read,
    /// or for a row no proposal is.
    pub(super) fn unread_conversation(&self, row: RowId) -> Option<ConversationKey> {
        self.proposals
            .get(&row)
            .filter(|_| !self.read.contains(&row))
            .map(|p| ConversationKey::Direct {
                peer: p.peer.clone(),
                endpoint: Some(p.endpoint.clone()),
            })
    }

    /// A row was marked read: if it is a proposal's, it is shown now.
    /// Past [`READ_PROPOSAL_CAP`], the oldest read one goes: the store no
    /// longer holds it, and the facade no longer holds its copy either.
    pub(super) fn read(&mut self, row: RowId) {
        if self.proposals.contains_key(&row) && self.read.insert(row) {
            self.read_order.push_back(row);
        }
        while self.read_order.len() > self.read_cap() {
            if let Some(oldest) = self.read_order.pop_front() {
                self.read.remove(&oldest);
                self.hidden.remove(&oldest);
                self.proposals.remove(&oldest);
            }
        }
    }

    /// The read-proposal bound held to.
    fn read_cap(&self) -> usize {
        self.cap.unwrap_or(READ_PROPOSAL_CAP)
    }

    /// Hold to `cap` read proposals: a test build's lower bound.
    #[cfg(feature = "test-hooks")]
    pub(super) const fn set_read_cap(&mut self, cap: usize) {
        self.cap = Some(cap);
    }

    fn resolved(&mut self, row: RowId) -> Option<Proposal> {
        let proposal = self.proposals.remove(&row);
        self.hidden.remove(&row);
        if self.read.remove(&row) {
            self.read_order.retain(|r| *r != row);
        }
        proposal
    }

    /// Whether a proposal or its confirmation row stands at `row`.
    pub(super) fn shows(&self, row: RowId) -> bool {
        (self.proposals.contains_key(&row) && !self.hidden.contains(&row))
            || self.answers.contains_key(&row)
    }

    fn answered(&mut self, answer: CardAnswer) {
        self.unlisted.insert(answer.row);
        self.answers.insert(answer.row, answer);
        while self.answers.len() > self.read_cap() {
            self.answers.pop_first();
        }
    }

    /// The contact holding a direct route, if any.
    pub(crate) fn contact_for(
        &self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Option<&ContactView> {
        self.contacts.iter().find(|c| {
            c.routes
                .iter()
                .any(|r| &r.peer == peer && &r.endpoint == endpoint)
        })
    }

    /// Whether another contact than `contact_id` has `name` by the
    /// store's same-name rule (contact-cards design 5.4.1, STATE.md schema
    /// v12): a lookalike spelling too, so a peer cannot pass as a contact
    /// in a title the warning would have caught (`human-client-ui.md` §13
    /// bullet 9). One pair at a time, as the rule is not transitive.
    pub(super) fn name_is_shared(&self, contact_id: &str, name: &str) -> bool {
        let keys = NameKeys::of(name);
        self.contacts
            .iter()
            .zip(&self.name_keys)
            .any(|(c, other)| c.contact_id != contact_id && keys.same_as(other))
    }
}

fn card_name(card: &Card) -> String {
    card.surname
        .as_ref()
        .map_or_else(|| card.name.clone(), |s| format!("{} {s}", card.name))
}

impl UiModel {
    /// A card the store holds unread, with its context: listed at a start
    /// or a relist, or read with a conversation's page. In the windowed
    /// mode it is already among the store's count, so nothing is counted
    /// (`a_stored_card_handed_over_is_counted_once`); a card the drain just
    /// committed is [`UiModel::card_arrived`].
    pub fn card_received(&mut self, proposal: Proposal) {
        let conversation = ConversationKey::Direct {
            peer: proposal.peer.clone(),
            endpoint: Some(proposal.endpoint.clone()),
        };
        self.windows.holds_card(
            &conversation,
            proposal.row,
            super::window::PageMark {
                received_at: proposal.received_at,
                kept: false,
                row: proposal.row,
            },
        );
        self.cards.proposals.insert(proposal.row, proposal);
        self.card_marks_follow();
    }

    /// The open window's card marks follow the proposals held. Every
    /// change to the proposals held ends here -- an arrival, a copy gone,
    /// an answer, a read past the read-proposal bound, an Undo -- so no
    /// mark outlives its proposal, where the held-row ceiling would read
    /// it as a held row bounding a gap (`card_marks_are_the_held_proposals_alone`,
    /// `a_declined_oldest_card_bounds_no_gap`). A window's opening and
    /// closing drop its marks with it.
    pub(super) fn card_marks_follow(&mut self) {
        let held = &self.cards.proposals;
        self.windows.retain_card_marks(|row| held.contains_key(row));
    }

    /// A card the drain just committed unread, with its context: as
    /// [`UiModel::card_received`], and in the windowed mode new to the
    /// store's count too, so the conversation's badge takes it and it is
    /// the newest row -- once, a card already held being counted already
    /// (#498 review F1). The facade hands its drained cards here once it
    /// starts windowed, the next batch.
    pub fn card_arrived(&mut self, proposal: Proposal) {
        let conversation = ConversationKey::Direct {
            peer: proposal.peer.clone(),
            endpoint: Some(proposal.endpoint.clone()),
        };
        // As a message's arrival is: a conversation an open snackbar hid
        // comes back whole, its hidden proposals with it.
        if !self.cards.proposals.contains_key(&proposal.row) {
            self.arrived_in(&conversation);
        }
        if let Some(windowed) = self.windowed.as_mut()
            && windowed.handed_over(proposal.row)
            && !self.cards.proposals.contains_key(&proposal.row)
        {
            windowed.arrived(
                &conversation,
                super::summaries::NewestRow::card(proposal.row, proposal.received_at),
            );
        }
        // As a message is: a closed conversation holds only its summary.
        if self.windowed.is_some() && self.windows.open_conversation() != Some(&conversation) {
            return;
        }
        self.windows.seen(
            &conversation,
            super::window::PageMark {
                received_at: proposal.received_at,
                kept: false,
                row: proposal.row,
            },
        );
        self.card_received(proposal);
    }

    /// A proposal held here, judged again by the facade after a contact
    /// changed: its context replaces the one shown, and whether it was
    /// shown stays as it was. A row no longer held -- resolved, or past
    /// the read bound -- is not brought back.
    pub fn card_judged(&mut self, proposal: Proposal) {
        if let Some(held) = self.cards.proposals.get_mut(&proposal.row) {
            *held = proposal;
        }
    }

    /// What showing a conversation's card proposals reads: each unread
    /// one's [`Intent::MarkRead`], which removes its durable copy, so a
    /// proposal shown and left undecided is gone at the session's end
    /// (RETENTION.md: a card is unread content until shown). A view calls
    /// it when it renders the proposals, never from
    /// [`UiModel::conversation_viewed`]: a conversation shown without
    /// them has not shown the card.
    #[must_use]
    pub fn proposals_viewed(&self, key: &ConversationKey, focused: bool) -> Vec<Intent> {
        let ConversationKey::Direct {
            peer,
            endpoint: Some(at),
        } = key
        else {
            return Vec::new();
        };
        if !focused {
            return Vec::new();
        }
        self.cards
            .unread_in(peer, at)
            .into_iter()
            .map(Intent::MarkRead)
            .collect()
    }

    /// A proposal whose copy is gone: it leaves the conversation, with
    /// nothing to confirm or undo.
    pub fn card_gone(&mut self, row: RowId) {
        self.cards.resolved(row);
        self.card_marks_follow();
    }

    /// The person's answer to a proposal was carried out: an Accept leaves
    /// a confirmation row in its place and a Decline takes it away, each
    /// with the snackbar and its Undo; case S's Close takes it away with
    /// none (contact-cards design 5.4.1 to 5.4.3). A row the model no
    /// longer holds is confirmed by nothing, and what its Undo would have
    /// needed is let go.
    pub fn card_resolved(&mut self, row: RowId, outcome: CardOutcome) {
        let leaving = self.focus_after_proposal(row);
        // The facade side replaced the answer it held for an open card
        // snackbar's Undo with this one: that Undo is gone whatever this
        // answer opens.
        self.close_card_snackbar();
        // Resolved while still unread, its unread row is gone from the
        // store: the count loses it.
        if let Some(conversation) = self
            .cards
            .unread_conversation(row)
            .filter(|_| self.windowed.is_some())
        {
            if let Some(windowed) = self.windowed.as_mut() {
                windowed.left_unread(&conversation);
            }
            self.row_left_store(&conversation, ItemKey(Table::Unread, row));
        }
        let resolved = self.cards.resolved(row);
        self.card_marks_follow();
        let Some(proposal) = resolved else {
            self.swipe_release_card(row);
            return;
        };
        let conversation = ConversationKey::Direct {
            peer: proposal.peer.clone(),
            endpoint: Some(proposal.endpoint.clone()),
        };
        match outcome {
            CardOutcome::Accepted {
                contact_id,
                name,
                created,
                photo_dropped,
                photo_removed,
            } => {
                self.cards.answered(CardAnswer {
                    row,
                    peer: proposal.peer,
                    endpoint: proposal.endpoint,
                    contact_id,
                    name,
                    created,
                    photo_dropped,
                    photo_removed,
                    received_at: proposal.received_at,
                });
                let confirms = if created {
                    Confirmation::ContactSaved
                } else {
                    Confirmation::ContactUpdated
                };
                // The row is replaced in place, so a pressed button is
                // gone: focus goes to the confirmation row.
                self.open_card_snackbar(
                    confirms,
                    conversation,
                    row,
                    Some(FocusTarget::Proposal(row)),
                    false,
                );
            }
            CardOutcome::Declined
                if proposal.context.changes_nothing && proposal.context.updates.is_some() =>
            {
                self.swipe_release_card(row);
                self.card_outcome(None, leaving);
            }
            CardOutcome::Declined => {
                self.open_card_snackbar(
                    Confirmation::CardDeclined,
                    conversation,
                    row,
                    leaving,
                    true,
                );
            }
        }
    }

    /// An Undo brought a resolved proposal back, read, judged as the store
    /// stands now: its confirmation row goes, and the Undo is announced as
    /// done with focus on the proposal.
    pub fn card_restored(&mut self, proposal: Proposal) {
        let row = proposal.row;
        self.cards.answers.remove(&row);
        self.windows.holds_card(
            &ConversationKey::Direct {
                peer: proposal.peer.clone(),
                endpoint: Some(proposal.endpoint.clone()),
            },
            row,
            super::window::PageMark {
                received_at: proposal.received_at,
                kept: false,
                row,
            },
        );
        self.cards.proposals.insert(row, proposal);
        self.cards.read(row);
        self.card_marks_follow();
        self.card_undone(row);
    }

    /// An Undo of `row`'s answer was carried out but its card could not be
    /// judged again (#414 F2): the proposal does not return, its
    /// confirmation row goes -- the store no longer holds what it says --
    /// and the Undo is announced as done, focus on the conversation's
    /// header for an Accept's row, else where the Decline sent it.
    pub fn card_not_restored(&mut self, row: RowId) {
        let answered = self
            .cards
            .answers
            .remove(&row)
            .map(|a| ConversationKey::Direct {
                peer: a.peer,
                endpoint: Some(a.endpoint),
            });
        self.card_undone_without_row(row, answered.map(FocusTarget::Header));
    }

    /// Where focus goes when the proposal at `row` leaves its conversation:
    /// the next proposal, else the previous one, else the conversation's
    /// header title.
    fn focus_after_proposal(&self, row: RowId) -> Option<FocusTarget> {
        let proposal = self.cards.proposals.get(&row)?;
        let key = ConversationKey::Direct {
            peer: proposal.peer.clone(),
            endpoint: Some(proposal.endpoint.clone()),
        };
        let rows: Vec<RowId> = self.proposals(&key).iter().map(|p| p.row).collect();
        let at = rows.iter().position(|r| *r == row)?;
        Some(
            rows.get(at + 1)
                .or_else(|| at.checked_sub(1).and_then(|p| rows.get(p)))
                .map_or(FocusTarget::Header(key), |r| FocusTarget::Proposal(*r)),
        )
    }

    /// The confirmation rows Accepts left in a conversation this session,
    /// oldest first, each while its contact is held, or from its Accept
    /// until the contacts are next listed.
    #[must_use]
    pub fn card_answers(&self, key: &ConversationKey) -> Vec<CardAnswer> {
        let ConversationKey::Direct {
            peer,
            endpoint: Some(at),
        } = key
        else {
            return Vec::new();
        };
        let mut list: Vec<CardAnswer> = self
            .cards
            .answers
            .values()
            .filter(|a| &a.peer == peer && &a.endpoint == at)
            // A row that names a contact no longer held -- deleted since,
            // or an Undo the store wrote and then could not read back --
            // would say something no longer true. Not yet held counts as
            // held until a listing: the directory follows the Accept as
            // its own update, and the row must not go between the two.
            .filter(|a| {
                self.contact(&a.contact_id).is_some() || self.cards.unlisted.contains(&a.row)
            })
            .cloned()
            .collect();
        list.sort_by_key(|a| (a.received_at, a.row));
        list
    }

    /// This identity's card was shared on `key` at `at`: its Accepted
    /// wrote `card_shared_at`, this session or before it (a start tells
    /// what is stored).
    pub fn card_shared(&mut self, key: ConversationKey, at: u64) {
        self.cards.shared.insert(key, at);
    }

    /// When this identity's card was last shared on `key`, as told: by an
    /// Accepted this session, or by the start from the store.
    #[must_use]
    pub fn card_shared_at(&self, key: &ConversationKey) -> Option<u64> {
        self.cards.shared.get(key).copied()
    }

    /// The contacts, as the directory the facade read holds them, held in
    /// the client's one order ([`crate::contact_order`]) whatever order
    /// the store read them in.
    pub fn contacts_listed(&mut self, mut contacts: Vec<ContactView>) {
        contacts.sort_by(crate::contact_order);
        self.cards.name_keys = contacts.iter().map(|c| NameKeys::of(&c.name)).collect();
        self.cards.contacts = contacts;
        self.cards.unlisted.clear();
    }

    /// The identity in front, as the facade read it.
    pub fn identity_shown(&mut self, identity: IdentityView) {
        self.cards.identity = Some(identity);
    }

    /// The identity in front's key problem, if its key cannot be used.
    #[must_use]
    pub fn key_problem(&self) -> Option<&KeyProblem> {
        match &self.cards.identity.as_ref()?.key {
            OwnKey::Unusable(problem) => Some(problem),
            OwnKey::Ready { .. } => None,
        }
    }

    /// Where Try again stands.
    #[must_use]
    pub const fn key_step(&self) -> Option<&KeyStep> {
        self.cards.key_step.as_ref()
    }

    /// Try again, when its problem offers it.
    #[must_use]
    pub fn retry_key(&self) -> Option<Intent> {
        self.key_problem()
            .is_some_and(KeyProblem::offers_try_again)
            .then_some(Intent::RetryKey)
    }

    /// Try again's answer: the identity as the open found it; the same
    /// temporary kind again says so.
    pub fn key_retried(&mut self, identity: IdentityView) {
        let again = matches!(identity.key, OwnKey::Unusable(KeyProblem::NotNow))
            && matches!(self.key_problem(), Some(KeyProblem::NotNow));
        self.cards.identity = Some(identity);
        self.cards.key_step = again.then_some(KeyStep::StillNotNow);
    }

    /// A photo chosen in the own card's editor: being prepared, under the
    /// number its answer must carry. Any earlier choice not saved is
    /// replaced; what the editor showed before it is kept, to show while
    /// it is prepared and should it be unusable (design 5.2).
    pub fn own_photo_chosen(&mut self) -> u64 {
        let was = self.cards.own_photo.take();
        self.cards.own_photo_before = match was {
            Some(shown @ (OwnPhotoStep::Prepared(_) | OwnPhotoStep::Removed)) => Some(shown),
            Some(OwnPhotoStep::Preparing | OwnPhotoStep::Unusable) => {
                self.cards.own_photo_before.take()
            }
            None => None,
        };
        self.cards.own_photo = Some(OwnPhotoStep::Preparing);
        self.cards.own_photo_seq += 1;
        self.line_follows_photo(false);
        self.cards.own_photo_seq
    }

    /// What preparing choice `seq` came to: the photo as a share would
    /// send it, or `None` when it could not be read or prepared. Only the
    /// last choice, still being prepared, takes it: an earlier choice's
    /// answer, or one forgotten, removed or saved meanwhile, changes
    /// nothing.
    pub fn own_photo_prepared(&mut self, seq: u64, photo: Option<Photo>) {
        if seq != self.cards.own_photo_seq
            || !matches!(self.cards.own_photo, Some(OwnPhotoStep::Preparing))
        {
            return;
        }
        let said = if let Some(photo) = photo {
            self.cards.own_photo = Some(OwnPhotoStep::Prepared(photo));
            self.cards.own_photo_before = None;
            self.cards.own_photo_shown_seq = seq;
            self.line_follows_photo(false)
        } else {
            self.cards.own_photo = Some(OwnPhotoStep::Unusable);
            self.line_follows_photo(true)
        };
        self.say(said);
    }

    /// Remove photo in the editor: no photo, once saved. A photo being
    /// prepared is dropped, and its answer changes nothing.
    pub fn own_photo_removed(&mut self) {
        self.cards.own_photo = Some(OwnPhotoStep::Removed);
        self.cards.own_photo_before = None;
        self.line_follows_photo(false);
    }

    /// The editor closed: the chosen photo is let go, and with it what
    /// its last Save left -- the line above Save, or its saved state. A
    /// Save still under way is not: it ends as the facade side tells it.
    pub fn own_photo_forgotten(&mut self) {
        self.cards.own_photo = None;
        self.cards.own_photo_before = None;
        if self.cards.own_save != OwnSaveState::Saving {
            self.cards.own_save = OwnSaveState::Idle;
        }
    }

    /// The line above Save follows the photo (design 5.2, "The line above
    /// Save"): a picture prepared, chosen or removed (`unusable` false)
    /// makes it `CardNotSaved`; a picture found unusable makes it
    /// `CardNotSavedPhoto` only when the photo stopped the Save that left
    /// it, and leaves it otherwise. What the change announces:
    /// `PhotoAdded` for a prepared picture, `PhotoUnusable` for an
    /// unusable one, or `CardNotSavedPhoto` in its place when the line
    /// became that -- `None` for a choice or a removal, which the step
    /// does not announce.
    fn line_follows_photo(&mut self, unusable: bool) -> Option<UiText> {
        let prepared = matches!(self.cards.own_photo, Some(OwnPhotoStep::Prepared(_)));
        let OwnSaveState::NotSaved(line) = &mut self.cards.own_save else {
            return if unusable {
                Some(UiText::PhotoUnusable)
            } else {
                prepared.then_some(UiText::PhotoAdded)
            };
        };
        if unusable {
            if !line.from_photo {
                return Some(UiText::PhotoUnusable);
            }
            line.text = NotSavedText::Photo;
            return Some(UiText::CardNotSavedPhoto);
        }
        line.text = NotSavedText::NotSaved;
        prepared.then_some(UiText::PhotoAdded)
    }

    /// Owe the live region `text`, once, under the next mark.
    fn say(&mut self, text: Option<UiText>) {
        if let Some(text) = text {
            self.cards.own_said = Some(OwnSaid {
                seq: crate::mark::next_mark(),
                text,
            });
        }
    }

    /// The person chose Save: it runs, and any line above Save goes.
    /// False, and nothing changed, while a Save is already under way: a
    /// second activation does nothing (design 5.2, "While Save runs").
    pub fn own_save_started(&mut self) -> bool {
        if self.cards.own_save == OwnSaveState::Saving {
            return false;
        }
        self.cards.own_save = OwnSaveState::Saving;
        true
    }

    /// The Save under way ended as `end` says (design 5.2): written, the
    /// editor's photo is let go and the editor is saved, what it closes
    /// on; not, it keeps its photo and fields as before Save and the line
    /// above Save says why. A photo that cannot be used leaves the photo
    /// step as an unusable choice does, and `CardNotSavedPhoto` is
    /// announced in `PhotoUnusable`'s place. With no Save under way it
    /// changes nothing.
    pub fn own_save_ended(&mut self, end: OwnSaveEnd) {
        if self.cards.own_save != OwnSaveState::Saving {
            return;
        }
        let line = |text, from_photo| OwnSaveState::NotSaved(NotSavedLine { text, from_photo });
        self.cards.own_save = match end {
            OwnSaveEnd::Written => {
                self.cards.own_photo = None;
                self.cards.own_photo_before = None;
                OwnSaveState::Saved
            }
            OwnSaveEnd::NotWritten => line(NotSavedText::NotSaved, false),
            OwnSaveEnd::PhotoUnusable => {
                if matches!(self.cards.own_photo, Some(OwnPhotoStep::Preparing)) {
                    self.cards.own_photo = Some(OwnPhotoStep::Unusable);
                }
                self.say(Some(UiText::CardNotSavedPhoto));
                line(NotSavedText::Photo, true)
            }
            OwnSaveEnd::PhotoNotReady => line(NotSavedText::PhotoSlow, true),
        };
    }

    /// Where the editor's Save stands.
    #[must_use]
    pub const fn own_save(&self) -> OwnSaveState {
        self.cards.own_save
    }

    /// What the editor's last photo or Save change announces, under its
    /// number: a view announces it when the number is new to it.
    #[must_use]
    pub const fn own_said(&self) -> Option<OwnSaid> {
        self.cards.own_said
    }

    /// The editor's chosen photo, if any.
    #[must_use]
    pub const fn own_photo(&self) -> Option<&OwnPhotoStep> {
        self.cards.own_photo.as_ref()
    }

    /// What the last choice falls back to, for the facade side to keep:
    /// what the editor showed before it.
    #[must_use]
    pub const fn own_photo_basis(&self) -> PhotoBasis {
        match self.cards.own_photo_before {
            Some(OwnPhotoStep::Prepared(_)) => PhotoBasis::Prepared(self.cards.own_photo_shown_seq),
            Some(OwnPhotoStep::Removed) => PhotoBasis::Removed,
            Some(OwnPhotoStep::Preparing | OwnPhotoStep::Unusable) | None => PhotoBasis::Card,
        }
    }

    /// What the editor showed before the choice being prepared or found
    /// unusable: a prepared photo or a removal; `None` for the saved
    /// card's photo.
    #[must_use]
    pub const fn own_photo_before(&self) -> Option<&OwnPhotoStep> {
        self.cards.own_photo_before.as_ref()
    }

    /// Whether the editor's photo differs from the saved card's, as design
    /// 5.2 judges unsaved changes: a removal over a card with no photo, or
    /// an unusable choice over what the card already shows, is none.
    #[must_use]
    pub fn own_photo_unsaved(&self) -> bool {
        let saved = self.identity().is_some_and(|i| i.has_photo);
        let shows = |step: Option<&OwnPhotoStep>| match step {
            Some(OwnPhotoStep::Prepared(_)) => true,
            Some(OwnPhotoStep::Removed) => saved,
            Some(OwnPhotoStep::Preparing | OwnPhotoStep::Unusable) | None => false,
        };
        match self.own_photo() {
            None => false,
            // A photo on its way is a change whatever it comes to.
            Some(OwnPhotoStep::Preparing) => true,
            Some(OwnPhotoStep::Unusable) => shows(self.own_photo_before()),
            step => shows(step),
        }
    }

    /// What Save does to the photo: no photo after Remove; the facade
    /// side's own while a choice is held -- the prepared one, or, while it
    /// is prepared or when it is unusable, what the editor showed before
    /// it (the facade side keeps that too); else the card's as it is.
    #[must_use]
    pub const fn own_photo_edit(&self) -> PhotoEdit {
        match self.cards.own_photo {
            Some(OwnPhotoStep::Removed) => PhotoEdit::Remove,
            Some(OwnPhotoStep::Preparing | OwnPhotoStep::Prepared(_) | OwnPhotoStep::Unusable) => {
                PhotoEdit::Prepared
            }
            None => PhotoEdit::Keep,
        }
    }

    /// The card page left: what it showed of a key step goes.
    pub fn key_step_closed(&mut self) {
        self.cards.key_step = None;
    }

    /// The context a proposal was shown with: what its Accept carries.
    #[must_use]
    pub fn proposal_context(&self, row: RowId) -> Option<&ProposalContext> {
        self.cards.proposals.get(&row).map(|p| &p.context)
    }

    /// A conversation's proposals, oldest first.
    #[must_use]
    pub fn proposals(&self, key: &ConversationKey) -> Vec<ProposalItem> {
        let ConversationKey::Direct {
            peer,
            endpoint: Some(at),
        } = key
        else {
            return Vec::new();
        };
        let mut list: Vec<ProposalItem> = self
            .cards
            .proposals
            .values()
            .filter(|p| &p.peer == peer && &p.endpoint == at && !self.cards.is_hidden(p.row))
            .map(|p| self.proposal_item(p))
            .collect();
        list.sort_by_key(|p| (p.received_at, p.row));
        list
    }

    /// The item proposal `p` shows as, whether or not a conversation holds
    /// it: what [`Self::proposals`] lists for it once held. A view that
    /// prints a card's arrival for a conversation not open reads it here
    /// (`a_received_cards_item_is_the_one_its_held_proposal_shows`).
    #[must_use]
    pub fn proposal_item(&self, p: &Proposal) -> ProposalItem {
        let c = &p.context;
        // Each kind of note in the contacts' one order, so the
        // contact a note names first is the list's first; the
        // context itself stays as the store read it, since Accept
        // carries it back to be compared.
        let ordered = |refs: &[ContactRef]| {
            let mut refs = refs.to_vec();
            crate::order::sort_refs(&mut refs, &self.cards.contacts);
            refs
        };
        // One contact named, the first in the Contacts list's order,
        // whichever the store gave first (design/2026-10-27-start-
        // window.md section 11, contact-cards 5.4.1): case P names
        // the first and counts the others.
        let mut notes = Vec::new();
        notes.extend(
            ordered(&c.same_name)
                .into_iter()
                .take(1)
                .map(ProposalNote::SameName),
        );
        let shares = ordered(&c.shares_node);
        let shares_node_others = shares.len().saturating_sub(1);
        notes.extend(
            shares
                .into_iter()
                .take(1)
                .map(|r| ProposalNote::SharesNode(r.name)),
        );
        notes.extend(
            ordered(&c.key_matches)
                .into_iter()
                .map(|r| ProposalNote::KeyMatches(r.name)),
        );
        let contacts_unread = self.directory.state != super::directory::ContactsState::Read;
        if contacts_unread {
            notes.clear();
        }
        ProposalItem {
            contacts_unread,
            shares_node_others: if contacts_unread {
                0
            } else {
                shares_node_others
            },
            row: p.row,
            peer: p.peer.clone(),
            route: RouteLabel::from(&p.endpoint),
            name: card_name(&p.card),
            has_photo: p.card.photo.is_some(),
            fingerprint: c.fingerprint.clone(),
            key: c.key.clone(),
            accept: match &c.updates {
                None => AcceptLine::Creates,
                Some(u) if c.changes_nothing => AcceptLine::Matches(u.name.clone()),
                Some(u) => AcceptLine::Updates(u.name.clone()),
            },
            notes,
            values: c.values.clone(),
            received_at: p.received_at,
        }
    }

    /// The direct conversations holding a proposal: a way to reach one
    /// that holds no message yet, which names nothing of the card.
    #[must_use]
    pub fn proposal_conversations(&self) -> Vec<ConversationKey> {
        let mut keys: Vec<ConversationKey> = self
            .cards
            .held()
            .map(|(p, _)| ConversationKey::Direct {
                peer: p.peer.clone(),
                endpoint: Some(p.endpoint.clone()),
            })
            .collect();
        keys.sort();
        keys.dedup();
        keys
    }

    /// What a proposal offers: Accept and Decline, and no Keep; a card
    /// that changes nothing, Decline alone, which its row labels Close
    /// (case S): an Accept there would write nothing the person sees.
    #[must_use]
    pub fn card_actions(&self, row: RowId) -> Vec<Intent> {
        // A proposal a conversation hide took off the list offers nothing:
        // it is not shown, and its Undo is the snackbar's.
        match self
            .cards
            .proposals
            .get(&row)
            .filter(|_| !self.cards.is_hidden(row))
        {
            Some(_) if self.directory.state != super::directory::ContactsState::Read => {
                vec![Intent::DeclineCard(row)]
            }
            Some(p) if p.context.changes_nothing && p.context.updates.is_some() => {
                vec![Intent::DeclineCard(row)]
            }
            Some(_) => vec![Intent::AcceptCard(row), Intent::DeclineCard(row)],
            None => Vec::new(),
        }
    }

    /// Share this conversation's identity's card: in a direct
    /// conversation on a route, never a channel, and only by the person's
    /// act (this intent, which nothing raises on its own).
    #[must_use]
    pub fn share_card(&self, key: &ConversationKey) -> Option<Intent> {
        match key {
            ConversationKey::Direct {
                endpoint: Some(_), ..
            } => Some(Intent::ShareCard(key.clone())),
            _ => None,
        }
    }

    /// The share sheet's Share without the photo, confirmed: where
    /// [`share_card`](Self::share_card) offers Share, the card without
    /// its photo. The form the person confirmed is what goes, whatever
    /// fit was measured since: sending less than was shown discloses
    /// nothing the sheet did not show.
    #[must_use]
    pub fn share_card_without_photo(&self, key: &ConversationKey) -> Option<Intent> {
        self.share_card(key)
            .map(|_| Intent::ShareCardWithoutPhoto(key.clone()))
    }

    /// The own card's fit, as the facade side measured it: told whenever
    /// the card, the key or this node's `PeerId` changed.
    pub const fn card_fit_told(&mut self, fit: CardFit) {
        self.cards.fit = Some(fit);
    }

    /// What the share sheet offers (contact-cards design 5.3): no name
    /// yet -- no card read, or a card the person has not saved, whatever
    /// its name reads -- else by the card's fit, Share while it is not
    /// known (`the_sheets_form_follows_the_name_and_the_fit`;
    /// `the_sheets_no_name_form_follows_the_saved_mark_not_the_name`).
    #[must_use]
    pub fn share_form(&self) -> ShareForm {
        let Some(own) = self.cards.identity.as_ref() else {
            return ShareForm::NoName;
        };
        if !own.person_saved {
            return ShareForm::NoName;
        }
        match self.cards.fit {
            None | Some(CardFit::Fits) => ShareForm::Share,
            Some(CardFit::WithoutPhoto) => ShareForm::WithoutPhoto,
            Some(CardFit::TooLarge) => ShareForm::TooLarge,
        }
    }

    /// What the share sheet shows now: whether the key's form stands, the
    /// form by the card's name and fit, and whether the photo goes -- the
    /// card's, in "no name yet" and Share; never over the limit. The one
    /// reading ui-slint's `render_share` draws and a Share's ending
    /// compares (`a_shares_line_says_changed_only_when_the_form_differs`).
    #[must_use]
    pub fn share_shown(&self) -> ShareShown {
        let form = self.share_form();
        let has_photo = self.identity().is_some_and(|own| own.has_photo);
        ShareShown {
            keyed: self.key_problem().is_some(),
            form,
            photo_goes: has_photo && matches!(form, ShareForm::NoName | ShareForm::Share),
        }
    }

    /// The form a Share pressed now is chosen in: what the sheet shows,
    /// its key's form aside, with the primary pressed naming the form.
    /// The sheet draws Share without the photo only in its own form, and
    /// a fit told between the drawing and the press does not change what
    /// was seen.
    fn share_chosen(&self, without_photo: bool) -> ShareShown {
        let mut chosen = self.share_shown();
        chosen.keyed = false;
        let pressed = if without_photo {
            ShareForm::WithoutPhoto
        } else {
            ShareForm::Share
        };
        if chosen.form != pressed {
            chosen.form = pressed;
            chosen.photo_goes = !without_photo && self.identity().is_some_and(|own| own.has_photo);
        }
        chosen
    }

    /// The share sheet's Share (or, `without_photo`, Share without the
    /// photo) chosen in `key`'s conversation: it runs, shown, what the
    /// sheet shows is kept as the form it was chosen in, and any line a
    /// Share before it left goes. Answers whether it runs, so that the
    /// root sends it.
    ///
    /// False, and nothing changed, while a Share of `key` is already under
    /// way: a second activation does nothing (design 5.3, "While Share
    /// runs"). False too while a Share of another conversation of this
    /// identity runs, since one Share runs at a time in an identity
    /// (design 5.3, j367): this one sends nothing and ends at once as a
    /// Share that sent nothing, with the line on its own sheet, chosen as
    /// any ending chooses it. The running Share goes on and is not ended
    /// (`a_share_chosen_over_another_conversation_while_one_runs_sends_nothing_beside_it`).
    pub fn share_started(&mut self, key: &ConversationKey, without_photo: bool) -> bool {
        match &self.cards.share {
            ShareState::Running { key: running, .. } if running == key => false,
            ShareState::Running { .. } => {
                let changed = self.share_shown() != self.share_chosen(without_photo);
                self.cards.share_beside = Some(BesideLine {
                    key: key.clone(),
                    changed,
                });
                false
            }
            _ => {
                self.cards.share = ShareState::Running {
                    key: key.clone(),
                    chosen: self.share_chosen(without_photo),
                    shown: true,
                };
                self.cards.share_beside = None;
                true
            }
        }
    }

    /// A Share this model did not start runs in `key`'s conversation: the
    /// one Share of this identity, which a window made again learns from
    /// what outlives it (Android's hub; design 5.3, "One Share at a time
    /// in an identity": "the model of the new window knows each
    /// identity's running Share"). It runs unshown until a sheet over
    /// `key` shows it ([`Self::share_sheet_opened`]), so until then it
    /// holds nothing and its ending is told on no sheet. `without_photo`
    /// names the form that was pressed, the form its ending compares
    /// with. A Share already under way is kept as it is
    /// (`a_share_carried_runs_unshown_until_a_sheet_over_it_shows_it`).
    pub fn share_carried(&mut self, key: &ConversationKey, without_photo: bool) {
        if matches!(self.cards.share, ShareState::Running { .. }) {
            return;
        }
        self.cards.share = ShareState::Running {
            key: key.clone(),
            chosen: self.share_chosen(without_photo),
            shown: false,
        };
    }

    /// A share sheet over `key`'s conversation shows its running Share,
    /// one the sheet did not start: from here it holds what the app
    /// changes on its own, and its ending is told on this sheet (design
    /// 5.3). With no Share of `key` under way it changes nothing, but for
    /// one that ended after the sheet rendered it running and before this
    /// was told ([`Self::share_ended_unshown_in`]): that sheet showed it
    /// running, so its ending is the sheet's to tell, as if it had been
    /// shown when it ended (`tests/cards.rs`
    /// `a_share_answered_before_the_sheet_over_it_is_told_is_told_its_ending`).
    pub fn share_sheet_opened(&mut self, key: &ConversationKey) {
        if let ShareState::Running {
            key: running,
            shown,
            ..
        } = &mut self.cards.share
        {
            if running == key {
                *shown = true;
            }
            return;
        }
        if self.share_ended_unshown_in(key) {
            self.cards.share = self.cards.share_unshown_end.take().unwrap_or_default();
        }
    }

    /// Whether the last Share, of `key`'s conversation, ended while no
    /// sheet was known to show it, and nothing has run since: what a sheet
    /// that found it running before the model was told asks the model to
    /// tell ([`Self::share_sheet_opened`]).
    #[must_use]
    pub fn share_ended_unshown_in(&self, key: &ConversationKey) -> bool {
        matches!(self.cards.share, ShareState::Idle)
            && matches!(
                &self.cards.share_unshown_end,
                Some(
                    ShareState::Made { key: k }
                        | ShareState::Lost { key: k }
                        | ShareState::NotSent { key: k, .. }
                ) if k == key
            )
    }

    /// The Share under way ended: `made`, its row exists, and the sheet
    /// closes on it; not, nothing was sent, and the line above the actions
    /// says so -- `ShareCardNotSentChanged` when what the sheet shows now,
    /// the card measured again, differs from the form the Share was chosen
    /// in. The line is chosen here, once, and no later change of the form
    /// chooses it again (design 5.3, "The line above the actions"). With
    /// no Share under way it changes nothing. A Share no sheet shows ends
    /// with nothing to tell: its ending is told only on a sheet that
    /// showed it running, and a sheet opened later shows no line for it
    /// (design 5.3, "One Share at a time in an identity"; §11).
    pub fn share_ended(&mut self, made: bool) {
        let ShareState::Running { key, chosen, shown } = &self.cards.share else {
            return;
        };
        let shown = *shown;
        let key = key.clone();
        let ending = if made {
            ShareState::Made { key }
        } else {
            let changed = self.share_shown() != *chosen;
            ShareState::NotSent { key, changed }
        };
        if !shown {
            self.cards.share = ShareState::Idle;
            self.cards.share_unshown_end = Some(ending);
            return;
        }
        self.cards.share = ending;
        // An opening held behind it goes on once the row is made, and is
        // dropped when nothing was sent: the line is the only place the
        // person learns that, and an opening would close the sheet with it
        // (design 5.3, "A notification opened while Share runs").
        self.cards.share_opening = match self.cards.share_opening.take() {
            Some(HeldOpening::Waiting(opened)) if made => Some(HeldOpening::Due(opened)),
            _ => None,
        };
    }

    /// The Share under way lost its answer: the service that had taken it
    /// stopped before it answered, so whether its row was made is the
    /// store's to say ([`ShareState::Lost`]). With no Share under way it
    /// changes nothing, and a Share no sheet shows ends with nothing to
    /// tell, as [`Self::share_ended`] ends one.
    ///
    /// The sheet closes with no answer told, so an opening held behind the
    /// Share is due, carried out as if the notification had been opened
    /// as the sheet closed: no line is left that it would hide (design
    /// 5.3, "When something other than the person's action on the sheet
    /// closes the sheet"). Where the model is put away with the sheet --
    /// a stop of the service, the identity in front leaving the held list
    /// -- the root takes it from here and carries it where openings wait.
    pub fn share_lost(&mut self) {
        if let ShareState::Running { key, shown, .. } = &self.cards.share {
            let ending = ShareState::Lost { key: key.clone() };
            if *shown {
                self.cards.share = ending;
            } else {
                self.cards.share = ShareState::Idle;
                self.cards.share_unshown_end = Some(ending);
            }
            if let Some(HeldOpening::Waiting(opened)) = self.cards.share_opening.take() {
                self.cards.share_opening = Some(HeldOpening::Due(opened));
            }
        }
    }

    /// A notification's opening (identities §9) that came while a share
    /// sheet shows its Share running: held, with nothing asked and nothing
    /// changed, until the Share ends -- carried out once its row is made
    /// or its answer was lost ([`Self::take_opening_after_share`],
    /// [`Self::share_lost`]) or once the sheet was left before it answered
    /// ([`Self::share_sheet_left`]), dropped once it sent nothing (design
    /// 5.3, "A notification opened while Share runs"; a later opening
    /// replaces an earlier one held). With no Share under way, or one that
    /// no sheet shows, it is handed back, to be carried out at once (design
    /// 5.3: an opening "while a Share runs and no sheet shows it ... is
    /// carried out at once";
    /// `an_opening_is_held_only_behind_a_share_a_sheet_shows`).
    ///
    /// # Errors
    /// The opening itself, when no shown Share runs.
    pub fn hold_opening_while_sharing(
        &mut self,
        opened: crate::NotificationOpened,
    ) -> Result<(), crate::NotificationOpened> {
        if !self.cards.share.shown_running() {
            return Err(opened);
        }
        self.cards.share_opening = Some(HeldOpening::Waiting(opened));
        Ok(())
    }

    /// The opening held behind a Share that has since made its row or
    /// lost its answer, once: to be carried out now, as if the
    /// notification had been opened at this moment (design 5.3).
    pub fn take_opening_after_share(&mut self) -> Option<crate::NotificationOpened> {
        match self.cards.share_opening.take() {
            Some(HeldOpening::Due(opened)) => Some(opened),
            waiting => {
                self.cards.share_opening = waiting;
                None
            }
        }
    }

    /// An opening owed by a model put away before its Share answered --
    /// the identity in front leaving the held list -- handed to this one,
    /// due now: [`Self::take_opening_after_share`] gives it once, as if
    /// the notification had been opened then (design 5.3). It replaces any
    /// opening this model holds.
    pub fn owe_opening(&mut self, opened: crate::NotificationOpened) {
        self.cards.share_opening = Some(HeldOpening::Due(opened));
    }

    /// The share sheet was left -- closed, and not on its way back from a
    /// card page it opened: what its last Share left goes, and so does a
    /// line beside a running Share. A Share under way is not let go: it
    /// ends as the facade side tells it, but unshown from here, so it
    /// holds nothing more and its ending is told on no sheet; an opening
    /// held behind it is due, carried out as if opened as the sheet closed
    /// (design 5.3, "When something other than the person's action on the
    /// sheet closes the sheet"; `a_sheet_left_while_its_share_runs_lets_go_of_what_it_held`).
    pub fn share_sheet_left(&mut self) {
        self.cards.share_beside = None;
        self.cards.share_unshown_end = None;
        if let ShareState::Running { shown, .. } = &mut self.cards.share {
            *shown = false;
            if let Some(HeldOpening::Waiting(opened)) = self.cards.share_opening.take() {
                self.cards.share_opening = Some(HeldOpening::Due(opened));
            }
        } else {
            self.cards.share = ShareState::Idle;
        }
    }

    /// Whether a sheet's leaving would let go of anything: an ending of a
    /// Share it showed, a shown Share running, or a line beside one. A
    /// root owes [`Intent::ShareSheetLeft`] once a sheet is gone while
    /// this holds, and not otherwise, so it owes it once.
    #[must_use]
    pub const fn share_sheet_holds(&self) -> bool {
        self.cards.share_beside.is_some()
            || !matches!(
                self.cards.share,
                ShareState::Idle | ShareState::Running { shown: false, .. }
            )
    }

    /// The line above the actions of `key`'s sheet, if a Share there sent
    /// nothing: the identity's last Share's, or the line of one chosen
    /// there while another conversation's Share ran (design 5.3).
    #[must_use]
    pub fn share_not_sent_line(&self, key: &ConversationKey) -> Option<UiText> {
        self.cards.share.not_sent_line(key).or_else(|| {
            self.cards
                .share_beside
                .as_ref()
                .filter(|beside| beside.key == *key)
                .map(|beside| {
                    if beside.changed {
                        UiText::ShareCardNotSentChanged
                    } else {
                        UiText::ShareCardNotSent
                    }
                })
        })
    }

    /// Where the share sheet's Share stands.
    #[must_use]
    pub const fn share_state(&self) -> &ShareState {
        &self.cards.share
    }

    /// Whether `key` shows the empty conversation's offer of a card
    /// (design section 5.3): a conversation
    /// [`share_card`](Self::share_card) offers Share in, while it shows
    /// no item -- no message and no card row, its own card's included,
    /// whichever way it went -- and while its card was never shared
    /// there ([`card_shared_at`](Self::card_shared_at) holds no value,
    /// `the_offer_goes_once_the_card_was_shared_there`); Share stays in
    /// the overflow either way. Nothing is stored for the offer itself:
    /// it is back whenever the conversation shows no item again. Whether
    /// the identity can share (its key, its card's name) does not hide it:
    /// the sheet it opens says that.
    #[must_use]
    pub fn share_card_offered(&self, key: &ConversationKey) -> bool {
        self.share_card(key).is_some()
            && self.card_shared_at(key).is_none()
            && self.shows_no_item(key)
    }

    /// Delete a contact the model holds, by the person's act alone.
    #[must_use]
    pub fn delete_contact(&self, contact_id: &str) -> Option<Intent> {
        self.contact(contact_id).map(|c| Intent::DeleteContact {
            contact_id: c.contact_id.clone(),
        })
    }

    /// Delete one route of a contact the model holds, by the person's act
    /// alone: offered only while the contact holds the route and another,
    /// since the last route goes only with its contact
    /// (`a_route_is_deleted_only_while_its_contact_holds_another`).
    #[must_use]
    pub fn delete_route(
        &self,
        contact_id: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Option<Intent> {
        let contact = self.contact(contact_id)?;
        let held = contact
            .routes
            .iter()
            .any(|r| &r.peer == peer && &r.endpoint == endpoint);
        (held && contact.routes.len() > 1).then(|| Intent::DeleteRoute {
            contact_id: contact.contact_id.clone(),
            peer: peer.clone(),
            endpoint: endpoint.clone(),
        })
    }

    /// What a route row's menu holds (identities design section 10): Move
    /// to another contact while the contact holds the route and another
    /// contact holds no route of its `PeerId` (contact-cards design 6.3);
    /// Remove from this contact while the contact holds the route and
    /// another, as [`UiModel::delete_route`] offers it. The menu button is
    /// absent when both are false.
    #[must_use]
    pub fn route_actions(
        &self,
        contact_id: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> RouteActions {
        let held = self.contact(contact_id).is_some_and(|c| {
            c.routes
                .iter()
                .any(|r| &r.peer == peer && &r.endpoint == endpoint)
        });
        RouteActions {
            move_: held && self.move_offered(contact_id, peer),
            remove: self.delete_route(contact_id, peer, endpoint).is_some(),
        }
    }

    /// The command line's Move of a route (architect-cto's ruling M3: at
    /// once, with no confirmation): the intent, or why it is refused,
    /// judged on the contacts the model holds. The intent says nothing
    /// was told (`said_last: None`), and the store checks the rest again
    /// in the transaction that moves
    /// (`the_command_lines_move_is_refused_for_each_reason_before_anything_is_sent`).
    ///
    /// # Errors
    /// The [`MoveRefusal`] that stops it.
    pub fn move_route_now(
        &self,
        source: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
        target: &str,
    ) -> Result<Intent, MoveRefusal> {
        let from = self.contact(source).ok_or(MoveRefusal::NoSuchContact)?;
        if !from
            .routes
            .iter()
            .any(|r| &r.peer == peer && &r.endpoint == endpoint)
        {
            return Err(MoveRefusal::NotInSource);
        }
        if source == target {
            return Err(MoveRefusal::SameContact);
        }
        let to = self.contact(target).ok_or(MoveRefusal::NoSuchTarget)?;
        if to.routes.iter().any(|r| &r.peer == peer) {
            return Err(MoveRefusal::PeerHeld);
        }
        Ok(Intent::MoveRoute {
            source: source.to_owned(),
            peer: peer.clone(),
            endpoint: endpoint.clone(),
            target: target.to_owned(),
            said_last: None,
        })
    }

    /// A route's trust, from its `PeerId`'s alone (contact-cards design
    /// section 6.3, never another route's): `None` while the identity's
    /// trust list is not the daemon's word -- not read yet, its read
    /// failed, or a change may have altered it -- so a row never says
    /// "Not trusted" of a peer it cannot tell; a trust step's allow
    /// answered as made reads trusted meanwhile, as Peers' rows do
    /// (`a_route_rows_trust_is_said_only_from_a_list_the_daemon_gave`).
    #[must_use]
    pub fn route_trust(&self, peer: &TransportIdentity) -> Option<bool> {
        match self.trust.confirmed_list() {
            Some(list) => Some(list.allows(peer)),
            None => self.trust.trusted_here(peer).then_some(true),
        }
    }

    /// [`UiModel::route_trust`] in words: `ContactRouteTrusted` or
    /// `ContactRouteNotTrusted`, their "As" forms naming the identity in
    /// front while two or more are held; `None` when it is unknown.
    #[must_use]
    pub fn route_trust_word(&self, peer: &TransportIdentity) -> Option<crate::Said> {
        let trusted = self.route_trust(peer)?;
        let (one, held) = if trusted {
            (UiText::ContactRouteTrusted, UiText::ContactRouteTrustedAs)
        } else {
            (
                UiText::ContactRouteNotTrusted,
                UiText::ContactRouteNotTrustedAs,
            )
        };
        Some(
            self.identities
                .naming_front(held)
                .unwrap_or_else(|| crate::Said::of(one)),
        )
    }

    /// Whether Remove from this contact's snackbar may say the identity
    /// still trusts `peer` (identities design section 10): the trust list
    /// is the daemon's word, it holds `peer`, and no change of `peer`'s
    /// trust is unfinished
    /// (`removes_snackbar_says_still_trusted_only_on_a_read_list_holding_the_peer_with_no_change_unfinished`,
    /// its revoke run and its lost-answer run). A change whose answer was
    /// lost already leaves the list not the daemon's word
    /// ([`crate::trust::TrustSettings::confirmed_list`] is `None` while
    /// [`crate::trust::TrustSettings::is_pending`] holds), so the one clause of its own
    /// is a change on its way, during which the list read before it is
    /// still the daemon's word.
    pub(super) fn still_trusted(&self, peer: &TransportIdentity) -> bool {
        self.trust.confirmed_list().is_some_and(|l| l.allows(peer))
            && self.trust.in_flight().is_none_or(|c| &c.peer != peer)
    }

    /// The line above a contact page's first route row while its rows
    /// show no trust word because the trust set is unread (identities
    /// design section 5.1 as 43a5c587e and 19e9426a3 give it; add-a-peer
    /// section 5.2 defines unread): `ContactTrustNotPermitted` when the
    /// read was refused, else `ContactTrustUnread`, its "As" form naming
    /// the identity in front while two or more are held; never with Try
    /// again. `None` while the set is the daemon's word, and while no
    /// read has answered or one is on its way, when nothing stands in the
    /// words' place
    /// (`a_contact_pages_trust_line_stands_only_once_the_set_is_unread`).
    #[must_use]
    pub fn contact_trust_line(&self) -> Option<ContactTrustLine> {
        if self.trust.read_answered() != Some(false) {
            return None;
        }
        Some(match self.trust.outcome().0 {
            Some(
                crate::trust::TrustOutcome::Problem(
                    interweave_human_client_api::TrustProblem::NotPermitted,
                )
                | crate::trust::TrustOutcome::NotReadAgain(
                    interweave_human_client_api::TrustProblem::NotPermitted,
                ),
            ) => ContactTrustLine::NotPermitted,
            _ => ContactTrustLine::Unread(
                self.identities
                    .naming_front(UiText::ContactTrustUnreadAs)
                    .unwrap_or_else(|| crate::Said::of(UiText::ContactTrustUnread)),
            ),
        })
    }

    /// Where focus goes when a route's action ends with nothing changed
    /// (identities design section 11, F33, as extended by ux-designer's
    /// 0c787f2d4 to a Remove from this contact the store refuses): the
    /// route's menu button; when the menu would hold nothing now, the row's
    /// Open conversation; when the contact no longer holds the route, the
    /// page's title. Judged on the contacts as they are now.
    pub(super) fn route_unchanged_focus(
        &self,
        contact_id: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> FocusTarget {
        let held = self.contact(contact_id).is_some_and(|c| {
            c.routes
                .iter()
                .any(|r| &r.peer == peer && &r.endpoint == endpoint)
        });
        if !held {
            return FocusTarget::CardsTitle;
        }
        let route = (contact_id.to_owned(), peer.clone(), endpoint.clone());
        if self.route_actions(contact_id, peer, endpoint).any() {
            FocusTarget::RouteMenu {
                contact_id: route.0,
                peer: route.1,
                endpoint: route.2,
            }
        } else {
            FocusTarget::RouteOpen {
                contact_id: route.0,
                peer: route.1,
                endpoint: route.2,
            }
        }
    }

    /// A contact's page opened: [`crate::trust::TrustSettings::contact_page_opened`],
    /// which a view reaches as `ViewEvent::Trust(TrustInput::ContactPageOpened)`.
    pub fn contact_page_opened(&mut self) -> Option<Intent> {
        self.trust.contact_page_opened()
    }

    /// The contact a direct conversation's route belongs to, if any.
    #[must_use]
    pub fn contact_on(&self, key: &ConversationKey) -> Option<&ContactView> {
        match key {
            ConversationKey::Direct {
                peer,
                endpoint: Some(at),
            } => self.cards.contact_for(peer, at),
            _ => None,
        }
    }

    /// The other contacts of this identity with a route on `peer`: what a
    /// contact page names under a route sharing its device (ADR-0061
    /// decision 4).
    #[must_use]
    pub fn contacts_sharing(
        &self,
        contact_id: &str,
        peer: &TransportIdentity,
    ) -> Vec<&ContactView> {
        self.cards
            .contacts
            .iter()
            .filter(|c| c.contact_id != contact_id && c.routes.iter().any(|r| &r.peer == peer))
            .collect()
    }

    /// The contacts in the client's one order: by name under the root's
    /// Unicode collation, then by the smallest route
    /// ([`crate::contact_order`]; human-client-ui.md section 3). Every
    /// list of contacts a person sees is this one, a view's and the
    /// command line's alike.
    #[must_use]
    pub fn contacts(&self) -> &[ContactView] {
        &self.cards.contacts
    }

    /// The names of every contact of the identity in front with a route
    /// on `peer`, for Peers' rows (add-a-peer design section 5.2): one
    /// per line, never joined, since a typed name may hold "and" or a
    /// comma. In the contacts' one order ([`UiModel::contacts`]), which
    /// they are held in.
    #[must_use]
    pub fn contact_names_on(&self, peer: &TransportIdentity) -> Vec<String> {
        self.cards
            .contacts
            .iter()
            .filter(|c| c.routes.iter().any(|r| &r.peer == peer))
            .map(|c| c.name.clone())
            .collect()
    }

    /// One contact.
    #[must_use]
    pub fn contact(&self, contact_id: &str) -> Option<&ContactView> {
        self.cards
            .contacts
            .iter()
            .find(|c| c.contact_id == contact_id)
    }

    /// A contact's title on its own row -- the Contacts list, Move's
    /// picker -- and as its contact page's title (contact-cards design 6.1
    /// and 6.3; `human-client-ui.md` §13, A 2026-12-05): its name,
    /// isolated, with `ContactTitle`'s short `PeerId` of its first route,
    /// in the list's order of routes, when another contact of the identity
    /// in front has the same name by the same-name rule, a lookalike
    /// included. Never a mark for the routes it holds: a contact with two
    /// routes and no same-name contact is its name alone
    /// (`a_contacts_own_row_title_is_marked_for_a_same_name_contact_and_never_for_its_routes`).
    /// The same-`PeerId` twin's route mark is not built (architect-cto's
    /// ruling of 2026-12-08 on the Move plan's Q1), as for the titles
    /// elsewhere.
    #[must_use]
    pub fn contact_row_title(&self, contact: &ContactView) -> ContactRowTitle {
        let name = isolated(&contact.name);
        let first = contact.routes.iter().min_by(|a, b| {
            (a.peer.as_str(), a.endpoint.as_str()).cmp(&(b.peer.as_str(), b.endpoint.as_str()))
        });
        match first {
            Some(r)
                if self
                    .cards
                    .name_is_shared(&contact.contact_id, &contact.name) =>
            {
                ContactRowTitle::around(
                    placeholder_en::text(UiText::ContactTitle),
                    name,
                    &[("peer", &short_peer(r.peer.as_str()))],
                )
            }
            _ => ContactRowTitle {
                name,
                ..ContactRowTitle::default()
            },
        }
    }

    /// The identity in front.
    #[must_use]
    pub const fn identity(&self) -> Option<&IdentityView> {
        self.cards.identity.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::labels::{UiText, placeholder_en};
    use interweave_test_support::endpoint_keys::endpoint_id;

    const P: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
    const Q: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";

    fn peer(s: &str) -> TransportIdentity {
        TransportIdentity::parse(s).expect("a PeerId")
    }

    fn endpoint(s: &str) -> EndpointId {
        endpoint_id(s)
    }

    fn direct(p: &str, e: &str) -> ConversationKey {
        ConversationKey::Direct {
            peer: peer(p),
            endpoint: Some(endpoint(e)),
        }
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
            values: ValueChanges::default(),
        }
    }

    fn proposal(n: i64, p: &str, name: &str, context: ProposalContext) -> Proposal {
        Proposal {
            row: row(n),
            peer: peer(p),
            endpoint: endpoint("human"),
            card: Card {
                app_message_id: "0".repeat(32),
                name: name.to_owned(),
                surname: Some("Lovelace".to_owned()),
                photo: None,
                identity_key: [1; 32],
                sent_at_ms: None,
                from_endpoint: None,
            },
            received_at: u64::try_from(n).expect("small"),
            context,
        }
    }

    #[test]
    fn proposals_shown_and_read_are_held_up_to_the_cap_oldest_going_first() {
        let mut model = UiModel::new();
        let total = READ_PROPOSAL_CAP + 2;
        for n in 1..=i64::try_from(total).expect("small") {
            model.card_received(proposal(n, P, "Ada", context()));
            model.read(row(n));
        }
        let held = model.proposals(&direct(P, "human"));
        assert_eq!(held.len(), READ_PROPOSAL_CAP);
        assert_eq!(held[0].row, row(3), "the two read first are gone");
        assert!(model.proposal_context(row(1)).is_none());
        // An unread proposal is the store's to bound: it is never evicted.
        model.card_received(proposal(10_000, P, "Ada", context()));
        model.card_received(proposal(10_001, P, "Ada", context()));
        model.read(row(10_001));
        assert!(model.proposal_context(row(10_000)).is_some());
        // A resolved one leaves the order, so it does not count twice.
        model.card_gone(row(10_001));
        assert_eq!(
            model.proposals(&direct(P, "human")).len(),
            READ_PROPOSAL_CAP
        );
    }

    fn contact(id: &str, name: &str, p: &str) -> ContactView {
        ContactView {
            contact_id: id.to_owned(),
            name: name.to_owned(),
            name_from_card: true,
            name_at: None,
            photo_from_card: None,
            photo_at: None,
            photo: None,
            routes: vec![RouteView {
                peer: peer(p),
                endpoint: endpoint("human"),
                fingerprint: Some("0123456789abcdef".to_owned()),
            }],
        }
    }

    #[test]
    fn the_contacts_a_peers_row_and_a_proposals_notes_take_one_order() {
        // The fixture every site's test orders (human-client-ui.md section
        // 3): the store reads "Zoe", "Ben", "Chloe", "Åke", "ben" in that
        // order. A proposal names one contact of a case P, the first in
        // that order, and counts the others (start-window section 11).
        // Mutations: `contacts_listed` keeping the store's order (the list
        // and the row read Zoe first); `proposals` sorting nothing (the
        // notes keep the context's order); the others counted with the
        // one named.
        let fixture = ["Zoe", "Ben", "Chloe", "Åke", "ben"];
        let order = ["Åke", "ben", "Ben", "Chloe", "Zoe"];
        let mut model = UiModel::new();
        model.contacts_listed(
            fixture
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    let mut c = contact(&format!("c{i}"), n, P);
                    c.routes[0].endpoint = endpoint(&format!("e{i}"));
                    c
                })
                .collect(),
        );
        let listed: Vec<&str> = model.contacts().iter().map(|c| c.name.as_str()).collect();
        assert_eq!(listed, order, "the Contacts list");
        assert_eq!(
            model.contact_names_on(&peer(P)),
            order,
            "a Peers row's names"
        );
        let refs: Vec<ContactRef> = fixture
            .iter()
            .enumerate()
            .map(|(i, n)| ContactRef {
                contact_id: format!("c{i}"),
                name: (*n).to_owned(),
            })
            .collect();
        let mut standing = context();
        standing.shares_node = refs.clone();
        standing.key_matches = refs;
        model.card_received(proposal(1, P, "Ada", standing));
        let notes = &model.proposals(&direct(P, "human"))[0].notes;
        let named = |want: fn(&ProposalNote) -> Option<&str>| -> Vec<&str> {
            notes.iter().filter_map(want).collect()
        };
        let shares = named(|n| match n {
            ProposalNote::SharesNode(name) => Some(name.as_str()),
            _ => None,
        });
        assert_eq!(shares, ["Åke"], "case P names the first in order alone");
        assert_eq!(
            model.proposals(&direct(P, "human"))[0].shares_node_others,
            4
        );
        let keys = named(|n| match n {
            ProposalNote::KeyMatches(name) => Some(name.as_str()),
            _ => None,
        });
        assert_eq!(keys, order);
    }

    /// Of two contacts of one name, `CardSameName` names the one first in
    /// the Contacts list's order: same name, so the one whose route's
    /// `PeerId` sorts first by code point, whichever the store gave first
    /// (start-window section 11, contact-cards 6.2). Mutations: the note
    /// naming the store's first; every contact of the name named.
    #[test]
    fn two_contacts_of_one_name_the_note_names_the_one_first_in_order() {
        let mut model = UiModel::new();
        model.contacts_listed(vec![
            contact("on-k", "Anna Rossi", Q),
            contact("on-d", "Anna Rossi", P),
        ]);
        let mut standing = context();
        standing.same_name = ["on-k", "on-d"]
            .iter()
            .map(|id| ContactRef {
                contact_id: (*id).to_owned(),
                name: "Anna Rossi".to_owned(),
            })
            .collect();
        model.card_received(proposal(1, P, "Anna", standing));
        let same: Vec<String> = model.proposals(&direct(P, "human"))[0]
            .notes
            .iter()
            .filter_map(|n| match n {
                ProposalNote::SameName(r) => Some(r.contact_id.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(same, ["on-d"], "D sorts before K");
    }

    #[test]
    fn a_proposal_shows_the_full_peer_id_beside_the_name_and_offers_accept_and_decline_and_no_keep()
    {
        let mut model = UiModel::new();
        model.card_received(proposal(1, P, "Ada", context()));
        let shown = model.proposals(&direct(P, "human"));
        assert_eq!(shown.len(), 1);
        assert_eq!(
            shown[0].peer.as_str(),
            P,
            "the full PeerId, never the short one"
        );
        assert_eq!(
            shown[0].name, "Ada Lovelace",
            "the name, a space, the surname"
        );
        assert_eq!(shown[0].fingerprint, "0123456789abcdef");
        assert_eq!(
            model.card_actions(row(1)),
            vec![Intent::AcceptCard(row(1)), Intent::DeclineCard(row(1))],
            "Accept and Decline, and no Keep"
        );
        assert!(
            model.proposals(&direct(Q, "human")).is_empty(),
            "only its own conversation"
        );
    }

    #[test]
    fn a_card_lists_its_conversation_but_never_by_the_name_it_claims() {
        let mut model = UiModel::new();
        model.card_received(proposal(1, P, "Ada", context()));
        let listed = model.conversations();
        assert_eq!(
            listed.len(),
            1,
            "start-window §3: it lists its conversation"
        );
        assert!(
            !listed[0]
                .last
                .as_ref()
                .unwrap()
                .preview
                .shown()
                .contains("Ada"),
            "no summary carries its name"
        );
        assert_eq!(model.proposal_conversations(), vec![direct(P, "human")]);
        let titled = model.title(&direct(P, "human"));
        assert!(
            !titled.contains("Ada"),
            "the title is not the card's claim: {titled}"
        );
    }

    #[test]
    fn accepts_context_line_and_notes_say_what_it_will_do_before_it_runs() {
        let mut model = UiModel::new();
        model.card_received(proposal(1, P, "Ada", context()));
        assert_eq!(
            model.proposals(&direct(P, "human"))[0].accept,
            AcceptLine::Creates
        );
        let updating = ProposalContext {
            updates: Some(ContactRef {
                contact_id: "c1".to_owned(),
                name: "Countess".to_owned(),
            }),
            same_name: vec![ContactRef {
                contact_id: "c2".to_owned(),
                name: "Ada Lovelace".to_owned(),
            }],
            shares_node: vec![ContactRef {
                contact_id: "c3".to_owned(),
                name: "Ada at work".to_owned(),
            }],
            key: KeyView::Same,
            ..context()
        };
        model.card_received(proposal(2, Q, "Ada", updating));
        let shown = &model.proposals(&direct(Q, "human"))[0];
        assert_eq!(shown.accept, AcceptLine::Updates("Countess".to_owned()));
        assert_eq!(
            shown.notes,
            vec![
                ProposalNote::SameName(ContactRef {
                    contact_id: "c2".to_owned(),
                    name: "Ada Lovelace".to_owned(),
                }),
                ProposalNote::SharesNode("Ada at work".to_owned())
            ]
        );
        assert_eq!(
            shown.key,
            KeyView::Same,
            "the key as it stands, shown before Accept"
        );
    }

    #[test]
    fn a_resolved_proposal_is_gone() {
        let mut model = UiModel::new();
        model.card_received(proposal(1, P, "Ada", context()));
        model.card_gone(row(1));
        assert!(model.proposals(&direct(P, "human")).is_empty());
        assert!(model.card_actions(row(1)).is_empty());
    }

    #[test]
    fn share_is_offered_in_a_direct_conversation_on_a_route_and_never_in_a_channel() {
        let model = UiModel::new();
        let key = direct(P, "human");
        assert_eq!(model.share_card(&key), Some(Intent::ShareCard(key)));
        let channel = ConversationKey::Channel(
            interweave_transport_api::ChannelId::parse("room").expect("a channel"),
        );
        assert_eq!(model.share_card(&channel), None);
        let no_route = ConversationKey::Direct {
            peer: peer(P),
            endpoint: None,
        };
        assert_eq!(model.share_card(&no_route), None);
        assert_eq!(model.share_card_without_photo(&channel), None);
        assert_eq!(model.share_card_without_photo(&no_route), None);
        let key = direct(P, "human");
        assert_eq!(
            model.share_card_without_photo(&key),
            Some(Intent::ShareCardWithoutPhoto(key))
        );
    }

    /// A named identity, its key ready, with a photo when `photo`.
    fn sharing(photo: bool) -> IdentityView {
        IdentityView {
            has_photo: photo,
            ..own(OwnKey::Ready {
                fingerprint: "0".repeat(16),
            })
        }
    }

    /// Contact-cards §5.3, "While Share runs": a Share runs until the
    /// facade side ends it, a second one asks nothing while it does, an
    /// ending with none under way changes nothing, and only an ending
    /// that made the row says made. A Share's start lets go of the line
    /// the one before it left. Mutations (as run): `share_started`
    /// admitting a second Share -- fails on "a second activation does
    /// nothing"; `share_ended` changing the state with no Share under way
    /// (its `else` setting `Idle`) -- fails on "one ending each".
    #[test]
    fn a_share_runs_until_its_ending_and_a_second_asks_nothing() {
        let key = direct(P, "human");
        let mut model = UiModel::new();
        model.identity_shown(sharing(false));
        model.share_ended(true);
        assert_eq!(model.share_state(), &ShareState::Idle, "no Share under way");
        model.share_ended(false);
        assert_eq!(model.share_state(), &ShareState::Idle, "nor not sent");

        assert!(model.share_started(&key, false));
        assert!(model.share_state().running_in(&key));
        assert!(
            !model.share_started(&key, false),
            "a second activation does nothing"
        );
        assert!(
            !model.share_started(&key, true),
            "nor Share without the photo"
        );
        model.share_ended(false);
        assert_eq!(
            model.share_state(),
            &ShareState::NotSent {
                key: key.clone(),
                changed: false
            }
        );
        assert_eq!(
            model.share_state().not_sent_line(&key),
            Some(UiText::ShareCardNotSent)
        );
        assert_eq!(
            model.share_state().not_sent_line(&direct(Q, "human")),
            None,
            "another conversation's sheet shows no line"
        );
        model.share_ended(true);
        assert!(
            matches!(model.share_state(), ShareState::NotSent { .. }),
            "one ending each"
        );

        assert!(model.share_started(&key, false), "Share is the way on");
        assert!(model.share_state().running_in(&key), "the line goes");
        model.share_ended(true);
        assert_eq!(model.share_state(), &ShareState::Made { key: key.clone() });
    }

    /// Design 5.3, "A Share that sent nothing": the line is
    /// `ShareCardNotSentChanged` only when the form the sheet shows as the
    /// Share ends differs from the one it was chosen in -- the photo no
    /// longer fits, nothing fits, the key became unusable -- and
    /// `ShareCardNotSent` when it is the same; the form is the one the
    /// primary pressed names. Mutations (as run): `changed` always false
    /// -- fails on "now without the photo"; `changed` compared by `form`
    /// alone (keyed dropped from the comparison) -- fails on "the key
    /// went"; `chosen` taken from `share_shown` with the press ignored
    /// -- fails on "Share pressed as drawn, a fit told before the press".
    #[test]
    fn a_shares_line_says_changed_only_when_the_form_differs() {
        let key = direct(P, "human");
        let ended = |identity: IdentityView,
                     fit: Option<CardFit>,
                     without: bool,
                     then: &dyn Fn(&mut UiModel)| {
            let mut model = UiModel::new();
            model.identity_shown(identity);
            if let Some(fit) = fit {
                model.card_fit_told(fit);
            }
            assert!(model.share_started(&key, without));
            then(&mut model);
            model.share_ended(false);
            model.share_state().not_sent_line(&key)
        };
        let same = Some(UiText::ShareCardNotSent);
        let changed = Some(UiText::ShareCardNotSentChanged);
        assert_eq!(
            ended(sharing(true), Some(CardFit::Fits), false, &|_| {}),
            same,
            "the same form"
        );
        assert_eq!(
            ended(sharing(true), None, false, &|m| m
                .card_fit_told(CardFit::Fits)),
            same,
            "measured as it was assumed"
        );
        assert_eq!(
            ended(sharing(true), Some(CardFit::Fits), false, &|m| m
                .card_fit_told(CardFit::WithoutPhoto)),
            changed,
            "now without the photo"
        );
        assert_eq!(
            ended(sharing(false), Some(CardFit::Fits), false, &|m| m
                .card_fit_told(CardFit::TooLarge)),
            changed,
            "now nothing fits"
        );
        assert_eq!(
            ended(sharing(true), Some(CardFit::WithoutPhoto), true, &|m| m
                .card_fit_told(CardFit::TooLarge)),
            changed,
            "without the photo, now nothing fits"
        );
        assert_eq!(
            ended(sharing(true), Some(CardFit::WithoutPhoto), true, &|_| {}),
            same,
            "Share without the photo, pressed as drawn"
        );
        assert_eq!(
            ended(sharing(true), Some(CardFit::WithoutPhoto), false, &|_| {}),
            changed,
            "Share pressed as drawn, a fit told before the press"
        );
        assert_eq!(
            ended(sharing(false), Some(CardFit::Fits), false, &|m| m
                .identity_shown(own(OwnKey::Unusable(KeyProblem::Damaged)))),
            changed,
            "the key went"
        );
    }

    /// Design 5.3, "The line above the actions": its text is chosen once,
    /// when the Share ends, and stays through later changes of the form
    /// -- a fit told, the card edited -- until the next Share starts or
    /// the sheet is left; leaving the sheet does not let go of a Share
    /// under way. Mutations (as run): `card_fit_told` marking a `NotSent`
    /// changed -- fails on "not chosen again";
    /// `share_sheet_left` letting go of `Running` -- fails on "a Share
    /// under way stays"; `share_sheet_left` leaving `Made` -- fails on
    /// "made, left".
    #[test]
    fn a_shares_line_is_chosen_once_and_goes_with_the_sheet_or_the_next_share() {
        let key = direct(P, "human");
        let mut model = UiModel::new();
        model.identity_shown(sharing(true));
        model.card_fit_told(CardFit::Fits);
        assert!(model.share_started(&key, false));
        model.share_ended(false);
        model.card_fit_told(CardFit::WithoutPhoto);
        assert_eq!(
            model.share_state().not_sent_line(&key),
            Some(UiText::ShareCardNotSent),
            "not chosen again"
        );
        model.share_sheet_left();
        assert_eq!(model.share_state(), &ShareState::Idle, "left: it goes");

        assert!(model.share_started(&key, true));
        model.card_fit_told(CardFit::TooLarge);
        model.share_ended(false);
        model.card_fit_told(CardFit::WithoutPhoto);
        assert_eq!(
            model.share_state().not_sent_line(&key),
            Some(UiText::ShareCardNotSentChanged),
            "changed, and kept once the form is back"
        );
        assert!(model.share_started(&key, true), "the next Share");
        model.share_sheet_left();
        assert!(
            model.share_state().running_in(&key),
            "a Share under way stays"
        );
        model.share_ended(true);
        model.share_sheet_left();
        assert_eq!(model.share_state(), &ShareState::Idle, "made, left");
    }

    /// Design 5.3, "A notification opened while Share runs" and "When
    /// something other than the person's action on the sheet closes the
    /// sheet": an opening is held only while a Share runs, a later one
    /// replacing it; it is due once the Share made its row or lost its
    /// answer (the sheet closing before Share answers), taken once, and
    /// dropped when the Share sent nothing, so no later Share carries it.
    /// Mutations (as run): `hold_opening_while_sharing` holding with no
    /// Share under way -- fails on "no Share: handed back"; `share_ended`
    /// making it due whatever the ending -- fails on "not sent: dropped";
    /// `share_lost` dropping it -- fails on "lost: carried"; `share_lost`
    /// leaving it waiting -- fails on "lost: carried" too.
    #[test]
    fn an_opening_held_behind_a_share_goes_on_once_its_row_is_made_or_its_answer_lost() {
        use crate::{IdentityKey, NotificationOpened};
        let key = direct(P, "human");
        let opened = |k: &str| NotificationOpened::Identity(IdentityKey::new(k));
        let mut model = UiModel::new();
        model.identity_shown(sharing(false));
        assert_eq!(
            model.hold_opening_while_sharing(opened("a")),
            Err(opened("a")),
            "no Share: handed back"
        );

        assert!(model.share_started(&key, false));
        assert_eq!(model.hold_opening_while_sharing(opened("a")), Ok(()));
        assert_eq!(model.hold_opening_while_sharing(opened("b")), Ok(()));
        assert_eq!(model.take_opening_after_share(), None, "still waiting");
        model.share_ended(true);
        assert_eq!(
            model.take_opening_after_share(),
            Some(opened("b")),
            "the latest"
        );
        assert_eq!(model.take_opening_after_share(), None, "once");

        model.share_sheet_left();
        assert!(model.share_started(&key, false));
        assert_eq!(model.hold_opening_while_sharing(opened("a")), Ok(()));
        model.share_ended(false);
        assert_eq!(model.take_opening_after_share(), None, "not sent: dropped");

        assert!(model.share_started(&key, false));
        assert_eq!(model.hold_opening_while_sharing(opened("a")), Ok(()));
        model.share_lost();
        assert_eq!(
            model.take_opening_after_share(),
            Some(opened("a")),
            "lost: carried"
        );
        assert_eq!(model.take_opening_after_share(), None, "lost: once");

        // Not sent: no later Share carries what was dropped.
        model.share_sheet_left();
        assert!(model.share_started(&key, false));
        assert_eq!(model.hold_opening_while_sharing(opened("a")), Ok(()));
        model.share_ended(false);
        model.share_sheet_left();
        assert!(model.share_started(&key, false));
        model.share_ended(true);
        assert_eq!(
            model.take_opening_after_share(),
            None,
            "not sent: no later Share carries it"
        );
    }

    /// Design 5.3, "A kill while Share runs", for a stop: a Share whose
    /// answer a stop took away says neither made nor not sent -- no line
    /// -- and goes with the sheet; one with no Share under way changes
    /// nothing. Mutation (as run): `share_lost` setting `NotSent` -- fails
    /// on the `Lost` it asserts.
    #[test]
    fn a_share_whose_answer_was_lost_says_neither_and_goes_with_the_sheet() {
        let key = direct(P, "human");
        let mut model = UiModel::new();
        model.identity_shown(sharing(false));
        model.share_lost();
        assert_eq!(model.share_state(), &ShareState::Idle, "nothing under way");
        assert!(model.share_started(&key, false));
        model.share_lost();
        assert_eq!(model.share_state(), &ShareState::Lost { key: key.clone() });
        assert_eq!(model.share_state().not_sent_line(&key), None, "no line");
        model.share_ended(false);
        assert_eq!(
            model.share_state(),
            &ShareState::Lost { key: key.clone() },
            "ended once"
        );
        model.share_sheet_left();
        assert_eq!(model.share_state(), &ShareState::Idle);
    }

    /// Item 31 (l), in the model: design 5.3, "One Share at a time in an
    /// identity". While a Share of P's conversation runs, a Share chosen
    /// on a sheet over Q's conversation of the same identity sends
    /// nothing: no second Share starts, the line shows on Q's sheet alone,
    /// and P's Share goes on and ends as it would have. A second press on
    /// Q replaces the line rather than adding one, and the line is chosen
    /// as any ending chooses it. P's ending, while no sheet shows it,
    /// leaves no line for P and changes nothing on Q's sheet; once P's
    /// Share has ended, Share on Q's sheet runs as any Share does, and the
    /// line goes.
    ///
    /// Mutations (as run): `share_started`'s arm for another
    /// conversation's running Share removed, so a Share starts as when
    /// none runs -- fails on "no second Share of the identity";
    /// `share_beside` not set there -- fails on "the line on Q's sheet";
    /// `share_ended` telling the ending of a Share no sheet shows (its
    /// `!shown` return removed) -- fails on "P's ending, told on no
    /// sheet, leaves no line"; `share_sheet_left` keeping `share_beside`
    /// -- fails on "the line goes with Q's sheet".
    #[test]
    fn a_share_chosen_over_another_conversation_while_one_runs_sends_nothing_beside_it() {
        let p = direct(P, "human");
        let q = direct(Q, "human");
        let mut model = UiModel::new();
        model.identity_shown(sharing(true));
        model.card_fit_told(CardFit::Fits);
        // P's Share runs; the window was made again, so no sheet shows it.
        model.share_carried(&p, false);
        assert!(
            !model.share_started(&q, false),
            "no second Share of the identity"
        );
        assert!(model.share_state().running_in(&p), "P's Share goes on");
        assert_eq!(
            model.share_not_sent_line(&q),
            Some(UiText::ShareCardNotSent),
            "the line on Q's sheet"
        );
        assert_eq!(model.share_not_sent_line(&p), None, "and on no other");
        assert!(model.share_sheet_holds(), "Q's sheet holds its line");

        // Pressed in a form the sheet drew before a fit changed it: the
        // line says that what can be shared has changed, and replaces the
        // first.
        assert!(!model.share_started(&q, true));
        assert_eq!(
            model.share_not_sent_line(&q),
            Some(UiText::ShareCardNotSentChanged),
            "one line, chosen again"
        );

        model.share_ended(false);
        assert_eq!(
            model.share_state(),
            &ShareState::Idle,
            "P's ending, told on no sheet, leaves no line"
        );
        assert_eq!(model.share_not_sent_line(&p), None);
        assert_eq!(
            model.share_not_sent_line(&q),
            Some(UiText::ShareCardNotSentChanged),
            "nothing changes on Q's sheet"
        );
        assert!(model.share_started(&q, false), "then Share on Q runs");
        assert_eq!(model.share_not_sent_line(&q), None, "and the line goes");
        model.share_ended(true);
        assert_eq!(model.share_state(), &ShareState::Made { key: q.clone() });

        // The line goes with the sheet that showed it.
        model.share_sheet_left();
        model.share_carried(&p, false);
        assert!(!model.share_started(&q, false));
        model.share_sheet_left();
        assert_eq!(
            model.share_not_sent_line(&q),
            None,
            "the line goes with Q's sheet"
        );
        assert!(model.share_state().running_in(&p), "P's Share still runs");
        assert!(!model.share_sheet_holds(), "nothing left to let go of");
    }

    /// Design 5.3: a Share that ends while no sheet is known to show it
    /// tells nothing -- no line, nothing held -- but its ending is kept
    /// for a sheet that had already shown it running when the model is
    /// told so after the answer (`share_sheet_opened`): made, the sheet's
    /// close; not sent, the line; lost, the close as Cancel. Only over its
    /// own conversation, never while a later Share runs, and never after
    /// the sheet was left. The view asks it only of a sheet that found the
    /// Share running (ui-slint tests/cards.rs
    /// `a_share_answered_before_the_sheet_over_it_is_told_is_told_its_ending`).
    ///
    /// Mutations (as run): `share_sheet_opened` not taking the kept ending
    /// -- fails on "told once the sheet that showed it says so";
    /// `share_sheet_left` not dropping it -- fails on "gone with the
    /// sheet"; `share_ended_unshown_in` not asking for `Idle` -- fails on
    /// "not while the next Share runs".
    #[test]
    fn a_share_ended_unshown_is_told_to_the_sheet_that_showed_it() {
        let p = direct(P, "human");
        let q = direct(Q, "human");
        for ending in ["made", "not sent", "lost"] {
            let mut model = UiModel::new();
            model.identity_shown(sharing(false));
            model.share_carried(&p, false);
            match ending {
                "made" => model.share_ended(true),
                "not sent" => model.share_ended(false),
                _ => model.share_lost(),
            }
            assert_eq!(model.share_state(), &ShareState::Idle, "{ending}");
            assert_eq!(model.share_not_sent_line(&p), None, "{ending}: no line");
            assert!(!model.share_sheet_holds(), "{ending}: nothing held");
            assert!(model.share_ended_unshown_in(&p), "{ending}: kept");
            assert!(!model.share_ended_unshown_in(&q), "{ending}: P's alone");
            model.share_sheet_opened(&q);
            assert_eq!(model.share_state(), &ShareState::Idle, "{ending}: not Q's");
            model.share_sheet_opened(&p);
            let told = match ending {
                "made" => ShareState::Made { key: p.clone() },
                "not sent" => ShareState::NotSent {
                    key: p.clone(),
                    changed: false,
                },
                _ => ShareState::Lost { key: p.clone() },
            };
            assert_eq!(
                model.share_state(),
                &told,
                "{ending}: told once the sheet that showed it says so"
            );
            assert!(!model.share_ended_unshown_in(&p), "{ending}: once");
        }
        let mut model = UiModel::new();
        model.identity_shown(sharing(false));
        model.share_carried(&p, false);
        model.share_ended(false);
        model.share_carried(&q, false);
        assert!(
            !model.share_ended_unshown_in(&p),
            "not while the next Share runs"
        );
        model.share_lost();
        assert!(
            !model.share_ended_unshown_in(&p) && model.share_ended_unshown_in(&q),
            "the last Share's alone"
        );
        let mut model = UiModel::new();
        model.identity_shown(sharing(false));
        model.share_carried(&p, false);
        model.share_ended(false);
        model.share_sheet_left();
        assert!(!model.share_ended_unshown_in(&p), "gone with the sheet");
    }

    /// Item 31 (l), in the model: design 5.3, "One Share at a time in an
    /// identity" and "A change waits only while the sheet that shows the
    /// running Share is up". A Share the model is told of runs unshown: it
    /// cannot be started again and holds no opening; a sheet over another
    /// conversation does not show it; a sheet over its own conversation
    /// does, and from then on it holds an opening and its ending is told
    /// there. A Share already under way is kept when another is told.
    ///
    /// Mutations (as run): `share_carried` starting the Share shown --
    /// fails on "carried unshown";
    /// `hold_opening_while_sharing` holding behind any running Share --
    /// fails on "an unshown Share holds no opening"; `share_sheet_opened` changing nothing -- fails on
    /// "shown on its own sheet"; `share_sheet_opened` not comparing the
    /// conversation -- fails on "not by another conversation's sheet";
    /// `share_carried` replacing a Share under way -- fails on "a Share
    /// under way is kept".
    #[test]
    fn a_share_carried_runs_unshown_until_a_sheet_over_it_shows_it() {
        use crate::{IdentityKey, NotificationOpened};
        let opened = NotificationOpened::Identity(IdentityKey::new("work"));
        let p = direct(P, "human");
        let q = direct(Q, "human");
        let mut model = UiModel::new();
        model.identity_shown(sharing(false));
        model.share_carried(&p, false);
        assert!(model.share_state().running_in(&p));
        assert!(!model.share_state().shown_running(), "carried unshown");
        assert!(!model.share_started(&p, false), "cannot be activated again");
        assert_eq!(
            model.hold_opening_while_sharing(opened.clone()),
            Err(opened.clone()),
            "an unshown Share holds no opening"
        );
        assert!(!model.share_sheet_holds());

        model.share_sheet_opened(&q);
        assert!(
            !model.share_state().shown_running(),
            "not by another conversation's sheet"
        );
        model.share_sheet_opened(&p);
        assert!(
            model.share_state().shown_running(),
            "shown on its own sheet"
        );
        assert_eq!(model.hold_opening_while_sharing(opened.clone()), Ok(()));
        model.share_carried(&q, true);
        assert!(
            model.share_state().running_in(&p),
            "a Share under way is kept"
        );
        assert!(model.share_state().shown_running());
        model.share_ended(false);
        assert_eq!(
            model.share_not_sent_line(&p),
            Some(UiText::ShareCardNotSent),
            "told on the sheet that showed it"
        );
        assert_eq!(model.take_opening_after_share(), None, "not sent: dropped");
    }

    /// Design 5.3, "When something other than the person's action on the
    /// sheet closes the sheet": a sheet left while its Share runs lets go
    /// of what it held. The Share goes on, unshown, so its ending is told
    /// on no sheet; an opening held behind it is due at the leaving, as
    /// if opened then; and the leaving is owed once.
    ///
    /// Mutations (as run): `share_sheet_left` leaving `shown` set -- fails
    /// on "unshown once left"; `share_sheet_left` leaving the opening
    /// waiting -- fails on "due at the leaving"; `share_sheet_holds`
    /// counting an unshown running Share -- fails on "owed once".
    #[test]
    fn a_sheet_left_while_its_share_runs_lets_go_of_what_it_held() {
        use crate::{IdentityKey, NotificationOpened};
        let opened = NotificationOpened::Identity(IdentityKey::new("work"));
        let p = direct(P, "human");
        let mut model = UiModel::new();
        model.identity_shown(sharing(false));
        assert!(model.share_started(&p, false));
        assert!(model.share_sheet_holds(), "a shown Share is held");
        assert_eq!(model.hold_opening_while_sharing(opened.clone()), Ok(()));
        model.share_sheet_left();
        assert!(model.share_state().running_in(&p), "the Share goes on");
        assert!(!model.share_state().shown_running(), "unshown once left");
        assert!(!model.share_sheet_holds(), "owed once");
        assert_eq!(
            model.take_opening_after_share(),
            Some(opened),
            "due at the leaving"
        );
        model.share_lost();
        assert_eq!(
            model.share_state(),
            &ShareState::Idle,
            "an unshown Share's lost answer is told nowhere"
        );
    }

    /// Contact-cards §5.3: the sheet's form by the card and its fit --
    /// no card read, no name; a card read, Share while its fit is not
    /// measured, then the fit's form, which a later measure replaces.
    /// Mutations (as run): the fit's `WithoutPhoto` arm answering
    /// `Share` -- fails on "over the limit with the photo"; `None`
    /// answering `TooLarge` -- fails on "not measured yet".
    #[test]
    fn the_sheets_form_follows_the_name_and_the_fit() {
        let mut model = UiModel::new();
        assert_eq!(model.share_form(), ShareForm::NoName, "no card read");
        model.identity_shown(own(OwnKey::Ready {
            fingerprint: "0".repeat(16),
        }));
        assert_eq!(model.share_form(), ShareForm::Share, "not measured yet");
        model.card_fit_told(CardFit::WithoutPhoto);
        assert_eq!(
            model.share_form(),
            ShareForm::WithoutPhoto,
            "over the limit with the photo"
        );
        model.card_fit_told(CardFit::TooLarge);
        assert_eq!(model.share_form(), ShareForm::TooLarge, "nothing fits");
        model.card_fit_told(CardFit::Fits);
        assert_eq!(model.share_form(), ShareForm::Share, "fits again");
    }

    /// Contact-cards §5.3 and §5.7.6, "No name yet": the card holds the
    /// route label the client made for it and the person has not saved
    /// it since -- the sheet's no-name form whatever its fit -- and it
    /// ends at the first Save, whatever the name, the label included. The
    /// form reads the saved mark, never the name: the label saved as the
    /// name is Share, and a card unsaved under any name is no name yet.
    /// Mutations (as run): the mark check dropped from `share_form` --
    /// fails on "never saved"; `share_form` asking the name's text again
    /// (`given == endpoint && surname.is_none()`) in place of the mark --
    /// fails on "the label saved as the name".
    #[test]
    fn the_sheets_no_name_form_follows_the_saved_mark_not_the_name() {
        let mut model = UiModel::new();
        let mut view = own(OwnKey::Ready {
            fingerprint: "0".repeat(16),
        });
        view.given = endpoint("human").as_str().to_owned();
        view.name.clone_from(&view.given);
        view.person_saved = false;
        model.identity_shown(view.clone());
        model.card_fit_told(CardFit::Fits);
        assert_eq!(model.share_form(), ShareForm::NoName, "never saved");
        view.person_saved = true;
        model.identity_shown(view.clone());
        assert_eq!(
            model.share_form(),
            ShareForm::Share,
            "the label saved as the name"
        );
        view.given = "Ada".to_owned();
        view.name = "Ada".to_owned();
        view.person_saved = false;
        model.identity_shown(view);
        assert_eq!(
            model.share_form(),
            ShareForm::NoName,
            "unsaved under another name"
        );
    }

    /// Contact-cards §5.3, "The offer in an empty conversation": a direct
    /// conversation on a route that shows no item offers a card, one that
    /// shows a received message does not, and a channel never does.
    /// Mutation (as run): the offer asked of `share_card` alone -- a
    /// channel would not tell it apart; fails on "an item shown".
    #[test]
    fn the_offer_stands_in_an_empty_direct_conversation_and_never_in_a_channel() {
        let mut model = UiModel::new();
        assert!(model.share_card_offered(&direct(P, "human")));
        received_on(&mut model, 1, P);
        assert!(
            !model.share_card_offered(&direct(P, "human")),
            "an item shown"
        );
        let channel = ConversationKey::Channel(
            interweave_transport_api::ChannelId::parse("room").expect("a channel"),
        );
        assert!(!model.share_card_offered(&channel));
        let no_route = ConversationKey::Direct {
            peer: peer(P),
            endpoint: None,
        };
        assert!(!model.share_card_offered(&no_route), "no sheet to open");
    }

    /// §5.3: the offer goes with the first item either way -- a message
    /// received, a message sent, a card received, one's own card row --
    /// and is back when the conversation shows no item again (nothing
    /// stored), and goes again when an Undo brings the item back.
    /// Mutations: `shows_no_item` not asking the drawn rows (every case
    /// fails), or not asking the proposals (the card case fails).
    #[test]
    fn the_offer_goes_with_the_first_item_either_way_and_is_back_with_none() {
        let key = direct(P, "human");
        let mut received = UiModel::new();
        received_on(&mut received, 1, P);
        assert!(!received.share_card_offered(&key), "a message received");

        let mut sent = UiModel::new();
        sent.sent(
            row(2),
            &interweave_human_client_api::Destination::Direct {
                peer: peer(P),
                endpoint: Some(endpoint("human")),
            },
            interweave_human_chat_protocol::HumanChatV2 {
                v: 2,
                kind: interweave_human_chat_protocol::MessageKind::Text,
                app_message_id: "2".repeat(32),
                text: "hi".to_owned(),
                reply_to: None,
                sent_at_ms: None,
                from_endpoint: None,
            },
            2,
        );
        assert!(!sent.share_card_offered(&key), "a message sent");

        let mut card = UiModel::new();
        card.card_received(proposal(3, P, "Ada", context()));
        assert!(!card.share_card_offered(&key), "a card received");
        card.card_resolved(row(3), CardOutcome::Declined);
        assert!(card.share_card_offered(&key), "no item again: back");

        let mut own = UiModel::new();
        own.card_queued(
            row(4),
            key.clone(),
            "4".repeat(32),
            SentCard {
                name: "Ada".to_owned(),
                photo: None,
            },
            4,
        );
        assert!(!own.share_card_offered(&key), "one's own card row");

        // Hidden, the conversation shows no item; the Undo shows it again.
        received.read(row(1));
        let item = received.messages(&key)[0].key;
        received.hide(item);
        assert!(received.share_card_offered(&key), "hidden: no item shown");
        let id = received.snackbar().expect("Hide's snackbar").id;
        let _ = received.undo(id);
        assert!(
            !received.share_card_offered(&key),
            "the Undo brings it back"
        );
    }

    /// §5.3: an Accept's answer row is drawn, and so an item, from the
    /// Accept on, before the contacts listed again hold its contact; once
    /// a listing has come without the contact (deleted since), the row is
    /// gone and the offer is back. Mutation: the `unlisted` clause of
    /// `card_answers` removed (the row and the item go between the Accept
    /// and the listing).
    #[test]
    fn an_answer_is_an_item_until_a_listing_leaves_its_contact_out() {
        let key = direct(P, "human");
        let mut model = UiModel::new();
        model.card_received(proposal(1, P, "Ada", context()));
        model.card_resolved(row(1), saved("c1"));
        assert_eq!(
            model.card_answers(&key).len(),
            1,
            "drawn before any listing"
        );
        assert!(!model.share_card_offered(&key), "and an item");
        model.contacts_listed(vec![contact("c1", "Ada", P)]);
        assert!(!model.share_card_offered(&key), "drawn");
        model.contacts_listed(Vec::new());
        assert!(model.share_card_offered(&key), "its contact gone: no item");
    }

    /// §5.3 (contact-cards at 6308ef978): the offer shows only while the
    /// conversation's `card_shared_at` holds no value -- once told, an
    /// empty conversation offers none, and Share stays offered in the
    /// overflow; a card queued and not yet accepted is no share, so its
    /// Cancel brings the offer back. Mutation: the gate on
    /// `card_shared_at` dropped.
    #[test]
    fn the_offer_goes_once_the_card_was_shared_there() {
        let key = direct(P, "human");
        let mut model = UiModel::new();
        model.card_queued(
            row(4),
            key.clone(),
            "4".repeat(32),
            SentCard {
                name: "Ada".to_owned(),
                photo: None,
            },
            4,
        );
        assert!(!model.share_card_offered(&key), "control: its row shows");
        assert!(model.card_shared_at(&key).is_none(), "queued is no share");
        model.cancel_requested(row(4));
        model.cancelled(row(4), true);
        assert!(model.share_card_offered(&key), "cancelled: back");

        let mut model = UiModel::new();
        assert!(model.share_card_offered(&key), "control: never shared");
        model.card_shared(key.clone(), 7);
        assert!(!model.share_card_offered(&key), "shared: no offer");
        assert_eq!(
            model.share_card(&key),
            Some(Intent::ShareCard(key.clone())),
            "the overflow's Share stays"
        );
    }

    #[test]
    fn a_contacts_name_titles_its_conversation_told_apart_by_the_short_peer_id_when_shared() {
        let mut model = UiModel::new();
        model.contacts_listed(vec![contact("c1", "Ada", P)]);
        // Plain for a terminal or a script, isolated where a view draws it;
        // the list's summary carries both. Mutations: `title` isolated (the
        // CLI's conversations would print U+FFFD around the name);
        // `drawn_title` plain.
        assert_eq!(model.title(&direct(P, "human")), "Ada", "the name, plain");
        assert_eq!(
            model.drawn_title(&direct(P, "human")),
            "\u{2068}Ada\u{2069}",
            "the name, isolated where it is drawn"
        );
        model.contacts_listed(vec![contact("c1", "Ada", P), contact("c2", "Ada", Q)]);
        let p_title = model.drawn_title(&direct(P, "human"));
        let q_title = model.drawn_title(&direct(Q, "human"));
        assert_ne!(
            p_title, q_title,
            "two contacts of one name are told apart in the title"
        );
        assert!(p_title.contains("Ada") && q_title.contains("Ada"));
        assert_eq!(p_title, drawn_marked("Ada", P));
    }

    /// The look's section 7: a mark's short `PeerId` and route, machine
    /// strings, are each in a left-to-right isolate where the title is
    /// drawn, so a right-to-left name does not reorder them; plain for a
    /// terminal. Mutation: the mark's parts left bare in the drawn title
    /// fails it.
    #[test]
    fn a_marks_machine_strings_are_isolated_where_drawn() {
        let hebrew = "\u{5e9}\u{5e8}\u{5d4}";
        let tail = &P[P.len() - 8..];
        let mut model = UiModel::new();
        model.contacts_listed(vec![contact("c1", hebrew, P), contact("c2", hebrew, Q)]);
        assert_eq!(
            model.drawn_title(&direct(P, "human")),
            format!("\u{2068}{hebrew}\u{2069} (\u{2066}\u{2026}{tail}\u{2069})")
        );
        assert_eq!(
            model.title(&direct(P, "human")),
            format!("{hebrew} (\u{2026}{tail})")
        );
    }

    /// [`marked`] as a view draws it: the name and the short `PeerId` each
    /// isolated.
    fn drawn_marked(name: &str, p: &str) -> String {
        crate::labels::fill(
            placeholder_en::text(UiText::ContactTitle),
            &[
                ("name", &crate::labels::isolated(name)),
                (
                    "peer",
                    &format!("\u{2066}{}\u{2069}", crate::labels::short_peer(p)),
                ),
            ],
        )
    }

    /// [`marked_both`] as a view draws it: the name, the short `PeerId`
    /// and the route each isolated.
    fn drawn_marked_both(name: &str, p: &str, route: &str) -> String {
        crate::labels::fill(
            placeholder_en::text(UiText::ContactTitleTwinBoth),
            &[
                ("name", &crate::labels::isolated(name)),
                (
                    "peer",
                    &format!("\u{2066}{}\u{2069}", crate::labels::short_peer(p)),
                ),
                (
                    "route",
                    &format!("\u{2066}{}\u{2069}", endpoint(route).as_str()),
                ),
            ],
        )
    }

    /// The look's section 7, a Chats row's title: what a title shows is a
    /// machine string -- a short `PeerId`, a `DirectTitle` or a channel's
    /// -- or a contact's name, with the NAME's first strong character,
    /// alone or with its mark, so a second contact of the same name gives
    /// the row a mark and not another side; a name with no strong
    /// character has none. The summaries the list draws carry the same.
    /// Mutations: `title_shows` taking `first_strong` of the drawn title
    /// (its name and its mark's parts isolated, so `None` alone and with
    /// its mark) fails
    /// it at "Ada" alone, `Name(None)`; `Machine` for every title fails it
    /// at "Ada" alone too.
    #[test]
    fn a_titles_kind_is_its_names_with_or_without_its_mark() {
        use crate::TitleShows;
        use crate::direction::Strong;
        let hebrew = "\u{5e9}\u{5e8}\u{5d4}";
        let mut model = UiModel::new();
        received_on(&mut model, 1, P);
        received_on(&mut model, 2, Q);
        let channel = ConversationKey::Channel(
            interweave_transport_api::ChannelId::parse("room").expect("a channel id"),
        );
        assert_eq!(model.title_shows(&direct(P, "human")), TitleShows::Machine);
        assert_eq!(model.title_shows(&direct(P, "other")), TitleShows::Machine);
        assert_eq!(model.title_shows(&channel), TitleShows::Machine);
        for (name, strong) in [
            ("Ada", Some(Strong::Ltr)),
            (hebrew, Some(Strong::Rtl)),
            ("2026", None),
        ] {
            model.contacts_listed(vec![contact("c1", name, P)]);
            let alone = model.drawn_title(&direct(P, "human"));
            assert_eq!(alone, crate::labels::isolated(name), "{name:?} alone");
            assert_eq!(
                model.title_shows(&direct(P, "human")),
                TitleShows::Name(strong),
                "{name:?} alone"
            );
            model.contacts_listed(vec![contact("c1", name, P), contact("c2", name, Q)]);
            assert_ne!(
                model.drawn_title(&direct(P, "human")),
                alone,
                "{name:?}: the mark appeared"
            );
            for p in [P, Q] {
                assert_eq!(
                    model.title_shows(&direct(p, "human")),
                    TitleShows::Name(strong),
                    "{name:?} with its mark"
                );
            }
            assert!(
                model
                    .conversations()
                    .iter()
                    .all(|s| s.title_shows == TitleShows::Name(strong)),
                "{name:?}: the list's rows say the same"
            );
        }
    }

    /// Twin titles (`human-client-ui.md` §13 bullet 9, design 6.1) ask the
    /// store's same-name rule, not exact equality: two contacts whose names
    /// are the same by any one key each carry their own short `PeerId`, a
    /// pair per key that joins it, and a pair no key joins carries none.
    /// Each title is checked for its own `PeerId`, never only told apart
    /// from the other: a lookalike pair is already unequal without one.
    /// Mutation: `name_is_shared` comparing names exactly.
    #[test]
    fn a_lookalike_name_titles_both_contacts_with_their_short_peer_ids() {
        for (a, b) in [
            ("\u{392}ob", "Bob"),
            ("Al\u{17f}ie", "Alfie"),
            ("J\u{ff10}hn", "John"),
            ("Ian", "ian"),
        ] {
            let mut model = UiModel::new();
            model.contacts_listed(vec![contact("c1", a, P), contact("c2", b, Q)]);
            for (name, p) in [(a, P), (b, Q)] {
                assert_eq!(
                    model.title(&direct(p, "human")),
                    crate::labels::fill(
                        placeholder_en::text(UiText::ContactTitle),
                        &[("name", name), ("peer", &crate::labels::short_peer(p))]
                    ),
                    "{name:?} beside {a:?}/{b:?}"
                );
            }
        }
        let mut model = UiModel::new();
        model.contacts_listed(vec![contact("c1", "Mia", P), contact("c2", "Max", Q)]);
        assert_eq!(model.title(&direct(P, "human")), "Mia", "the control");
        assert_eq!(model.title(&direct(Q, "human")), "Max", "the control");
    }

    /// `contact()` with a route on each of `peers`.
    fn contact_on(id: &str, name: &str, peers: &[&str]) -> ContactView {
        ContactView {
            routes: peers
                .iter()
                .map(|p| RouteView {
                    peer: peer(p),
                    endpoint: endpoint("human"),
                    fingerprint: None,
                })
                .collect(),
            ..contact(id, name, P)
        }
    }

    /// `ContactTitle` filled with `name` and the short form of `p`.
    fn marked(name: &str, p: &str) -> String {
        crate::labels::fill(
            placeholder_en::text(UiText::ContactTitle),
            &[("name", name), ("peer", &crate::labels::short_peer(p))],
        )
    }

    /// A message received on `p`, so the list holds its conversation.
    fn received_on(model: &mut UiModel, n: i64, p: &str) {
        model.unread_listed(vec![crate::ListedInbound {
            row: row(n),
            origin: interweave_human_client_api::Origin::Direct {
                peer: peer(p),
                endpoint: endpoint("human"),
            },
            envelope: interweave_human_chat_protocol::HumanChatV2 {
                v: 2,
                kind: interweave_human_chat_protocol::MessageKind::Text,
                app_message_id: format!("{n:032x}"),
                text: "hello".to_owned(),
                reply_to: None,
                sent_at_ms: None,
                from_endpoint: None,
            },
            received_at: u64::try_from(n).expect("small"),
        }]);
    }

    /// `human-client-ui.md` §13 (A 2026-12-05): a contact holding two
    /// routes titles each conversation with the name and that route's
    /// short `PeerId`, in the title, the drawn title and the list's
    /// summary alike. Mutation: `>= 2` read as `> 2`.
    #[test]
    fn a_contact_with_two_routes_titles_each_conversation_with_its_short_peer_id() {
        let mut model = UiModel::new();
        received_on(&mut model, 1, P);
        received_on(&mut model, 2, Q);
        model.contacts_listed(vec![contact_on("c1", "Ada", &[P, Q])]);
        for p in [P, Q] {
            assert_eq!(model.title(&direct(p, "human")), marked("Ada", p));
            assert_eq!(
                model.drawn_title(&direct(p, "human")),
                drawn_marked("Ada", p)
            );
        }
        assert_ne!(
            model.title(&direct(P, "human")),
            model.title(&direct(Q, "human"))
        );
        let mut summaries: Vec<(String, String)> = model
            .conversations()
            .into_iter()
            .map(|s| (s.title, s.drawn_title))
            .collect();
        summaries.sort();
        let mut expected: Vec<(String, String)> = [P, Q]
            .iter()
            .map(|p| (marked("Ada", p), drawn_marked("Ada", p)))
            .collect();
        expected.sort();
        assert_eq!(summaries, expected, "the list's rows say the same");
    }

    /// A contact back to one route (Remove from this contact, or a Move
    /// away) is titled by its name alone again.
    #[test]
    fn a_contact_back_to_one_route_is_titled_by_its_name_alone() {
        let mut model = UiModel::new();
        model.contacts_listed(vec![contact_on("c1", "Ada", &[P, Q])]);
        assert_eq!(model.title(&direct(P, "human")), marked("Ada", P));
        model.contacts_listed(vec![contact_on("c1", "Ada", &[P])]);
        assert_eq!(model.title(&direct(P, "human")), "Ada");
        assert_eq!(model.title(&direct(Q, "human")), short_title(Q));
    }

    /// The untitled form of a conversation on `p` with no contact.
    fn short_title(p: &str) -> String {
        UiModel::new().title(&direct(p, "human"))
    }

    /// Contact-cards design 6.1 and 6.3, `human-client-ui.md` §13 (A
    /// 2026-12-05): a contact's own row and its page's title carry the
    /// short `PeerId` of its first route in the list's order of routes
    /// when another contact has the same name, a lookalike included, and
    /// never a mark for holding several routes. The name is its own part,
    /// isolated, and the mark is after it, so a view can ellipsise the
    /// name alone. Mutations: the mark given for two routes too (the
    /// two-route contact alone is marked); the first route taken in the
    /// order held, not the list's (`Q` in place of `R`); the mark given
    /// whatever the names (the controls are marked).
    #[test]
    fn a_contacts_own_row_title_is_marked_for_a_same_name_contact_and_never_for_its_routes() {
        const R: &str = "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e";
        let isolated = crate::labels::isolated;
        let short = crate::labels::short_peer;
        let mut model = UiModel::new();
        // Two routes, held in an order that is not the list's: R sorts
        // before Q.
        let two_routes = contact_on("c1", "Ada", &[Q, R]);
        model.contacts_listed(vec![two_routes.clone(), contact("c2", "Max", P)]);
        let alone = model.contact_row_title(&two_routes);
        assert_eq!(alone.text(), isolated("Ada"), "two routes, no mark");
        assert_eq!((alone.before.as_str(), alone.after.as_str()), ("", ""));

        model.contacts_listed(vec![two_routes.clone(), contact("c2", "Ada", P)]);
        let title = model.contact_row_title(&two_routes);
        assert_eq!(
            title.text(),
            marked(&isolated("Ada"), R),
            "its first route's"
        );
        assert_eq!(title.name, isolated("Ada"), "the name, its own part");
        assert!(title.after.contains(&short(R)), "the mark after the name");
        assert!(
            !title.text().contains(&short(Q)),
            "one mark, never a route's each"
        );
        let twin = model.contact("c2").expect("listed").clone();
        assert_eq!(
            model.contact_row_title(&twin).text(),
            marked(&isolated("Ada"), P)
        );

        for (a, b) in [("\u{392}ob", "Bob"), ("Mia", "Max")] {
            let mut model = UiModel::new();
            model.contacts_listed(vec![contact("c1", a, P), contact("c2", b, Q)]);
            let shared = a != "Mia";
            for (id, name, p) in [("c1", a, P), ("c2", b, Q)] {
                let c = model.contact(id).expect("listed").clone();
                let want = if shared {
                    marked(&isolated(name), p)
                } else {
                    isolated(name)
                };
                assert_eq!(model.contact_row_title(&c).text(), want, "{name:?}");
            }
        }
    }

    /// `human-client-ui.md` §13: where a two-route contact's name is
    /// shared too, the one `PeerId` mark stands once, never twice.
    /// Mutation: the shared-name mark and the route mark applied one
    /// after the other.
    #[test]
    fn a_two_route_contact_whose_name_is_shared_carries_its_peer_id_once() {
        const R: &str = "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e";
        let mut model = UiModel::new();
        model.contacts_listed(vec![
            contact_on("c1", "Ada", &[P, Q]),
            contact_on("c2", "Ada", &[R]),
        ]);
        for p in [P, Q] {
            let title = model.title(&direct(p, "human"));
            assert_eq!(title, marked("Ada", p));
            assert_eq!(
                title.matches(&crate::labels::short_peer(p)).count(),
                1,
                "{title}"
            );
        }
        assert_eq!(model.title(&direct(R, "human")), marked("Ada", R));
    }

    /// `ContactTitleTwinBoth` filled with `name`, the short form of `p`
    /// and the route `route`.
    fn marked_both(name: &str, p: &str, route: &str) -> String {
        crate::labels::fill(
            placeholder_en::text(UiText::ContactTitleTwinBoth),
            &[
                ("name", name),
                ("peer", &crate::labels::short_peer(p)),
                ("route", endpoint(route).as_str()),
            ],
        )
    }

    /// A one-route contact on `p` at the route `route`.
    fn contact_at(id: &str, name: &str, p: &str, route: &str) -> ContactView {
        ContactView {
            routes: vec![RouteView {
                peer: peer(p),
                endpoint: endpoint(route),
                fingerprint: None,
            }],
            ..contact(id, name, p)
        }
    }

    /// Contact-cards design 6.1 as ux-designer's 1e9b4e14b gives it: a
    /// conversation of a contact with two routes carries the route's label
    /// after its short `PeerId` whenever the identity in front has another
    /// conversation with that `PeerId` -- under a contact of the same name,
    /// of another name, or under none -- and only the `PeerId` with none;
    /// never the `DirectTitle` form. Mutation: the other conversation
    /// looked for among same-name contacts alone (the other-name and
    /// no-contact runs keep the `PeerId` alone).
    #[test]
    fn a_two_route_contacts_title_adds_its_route_beside_any_other_conversation_with_its_peer_id() {
        type Run = (&'static str, fn(&mut UiModel));
        let ada = || contact_on("c1", "Ada", &[P, Q]);
        // None: each route by its PeerId alone.
        let mut model = UiModel::new();
        model.contacts_listed(vec![ada()]);
        assert_eq!(model.title(&direct(P, "human")), marked("Ada", P));
        assert_eq!(model.title(&direct(Q, "human")), marked("Ada", Q));

        let runs: [Run; 3] = [
            ("a same-name contact on P", |m| {
                m.contacts_listed(vec![
                    contact_on("c1", "Ada", &[P, Q]),
                    contact_at("c2", "Ada", P, "other"),
                ]);
            }),
            ("another name's contact on P", |m| {
                m.contacts_listed(vec![
                    contact_on("c1", "Ada", &[P, Q]),
                    contact_at("c2", "Bea", P, "other"),
                ]);
            }),
            ("a conversation with P under no contact", |m| {
                m.unread_listed(vec![crate::ListedInbound {
                    row: row(9),
                    origin: interweave_human_client_api::Origin::Direct {
                        peer: peer(P),
                        endpoint: endpoint("other"),
                    },
                    envelope: interweave_human_chat_protocol::HumanChatV2 {
                        v: 2,
                        kind: interweave_human_chat_protocol::MessageKind::Text,
                        app_message_id: format!("{:032x}", 9),
                        text: "hello".to_owned(),
                        reply_to: None,
                        sent_at_ms: None,
                        from_endpoint: None,
                    },
                    received_at: 9,
                }]);
                m.contacts_listed(vec![contact_on("c1", "Ada", &[P, Q])]);
            }),
        ];
        for (run, set) in runs {
            let mut model = UiModel::new();
            set(&mut model);
            assert_eq!(
                model.title(&direct(P, "human")),
                marked_both("Ada", P, "human"),
                "{run}"
            );
            assert_eq!(
                model.drawn_title(&direct(P, "human")),
                drawn_marked_both("Ada", P, "human"),
                "{run}"
            );
            assert_eq!(
                model.title(&direct(Q, "human")),
                marked("Ada", Q),
                "{run}: Q has no other conversation"
            );
        }
    }

    /// Identities design section 10 as ux-designer's 0c787f2d4 extends
    /// it: a Remove from this contact the store refuses changes nothing
    /// and opens no snackbar, and focus goes as F33 gives it -- the route's
    /// menu button, else its Open conversation when the menu holds nothing
    /// now, else the page's title. Mutation: the refusal of a Remove
    /// taking the generic path (focus left where it was).
    #[test]
    fn a_refused_remove_opens_no_snackbar_and_sends_focus_as_f33() {
        let route = |p: &str| (peer(p), endpoint("human"));
        let mut model = UiModel::new();
        model.contacts_listed(vec![contact_on("c1", "Ada", &[P, Q])]);
        let (p, human) = route(P);
        let remove = model.delete_route("c1", &p, &human).expect("offered");
        model.intent_refused(&remove);
        assert!(model.snackbar().is_none(), "no snackbar of any kind");
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::RouteMenu {
                contact_id: "c1".to_owned(),
                peer: p.clone(),
                endpoint: human.clone(),
            })
        );
        // The contact down to that route since: its menu holds nothing.
        model.contacts_listed(vec![contact_on("c1", "Ada", &[P])]);
        model.intent_refused(&remove);
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::RouteOpen {
                contact_id: "c1".to_owned(),
                peer: p,
                endpoint: human,
            })
        );
        // The route no longer under the contact: the page's title.
        model.contacts_listed(vec![contact_on("c1", "Ada", &[Q])]);
        model.intent_refused(&remove);
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::CardsTitle)
        );
        assert!(model.snackbar().is_none());
    }

    /// Identities design section 10 as ux-designer's 43a5c587e amends it:
    /// while no read of the trust set has answered, or one is on its way,
    /// nothing stands above the route rows; once the set is unread, the
    /// Peers line does -- `PeersTrustNotPermitted` for a refused read --
    /// with no Try again; a read that answers takes it away. Mutation:
    /// the line given while a read is still on its way.
    #[test]
    fn a_contact_pages_trust_line_stands_only_once_the_set_is_unread() {
        use interweave_human_client_api::TrustProblem;
        let mut model = UiModel::new();
        assert_eq!(model.contact_trust_line(), None, "no read answered");
        assert_eq!(model.contact_page_opened(), Some(Intent::ReadTrust));
        assert_eq!(model.contact_trust_line(), None, "held back on its way");
        model
            .trust_settings_mut()
            .read(Err(TrustProblem::Unavailable));
        assert_eq!(
            model.contact_trust_line(),
            Some(ContactTrustLine::Unread(crate::Said::of(
                UiText::ContactTrustUnread
            )))
        );
        assert_eq!(model.route_trust(&peer(P)), None, "and no word");
        // Opened again: the read goes out, and the line waits for it.
        assert_eq!(model.contact_page_opened(), Some(Intent::ReadTrust));
        assert_eq!(model.contact_trust_line(), None, "a read on its way");
        model
            .trust_settings_mut()
            .read(Err(TrustProblem::NotPermitted));
        assert_eq!(
            model.contact_trust_line(),
            Some(ContactTrustLine::NotPermitted)
        );
        assert_eq!(model.contact_page_opened(), Some(Intent::ReadTrust));
        model
            .trust_settings_mut()
            .read(Ok(interweave_human_client_api::TrustList {
                local_peer: None,
                allowed: vec![interweave_human_client_api::TrustRow::configured(peer(P))],
            }));
        assert_eq!(model.contact_trust_line(), None, "the words came");
        assert_eq!(model.route_trust(&peer(P)), Some(true));

        // Two identities held (acceptance 4): the As form names A.
        let mut model = crate::model::channel_list::tests::two_held("a");
        assert_eq!(model.contact_page_opened(), Some(Intent::ReadTrust));
        model
            .trust_settings_mut()
            .read(Err(TrustProblem::Unavailable));
        let Some(ContactTrustLine::Unread(said)) = model.contact_trust_line() else {
            panic!("the line stands");
        };
        assert_eq!(said.text, UiText::ContactTrustUnreadAs);
        assert_eq!(
            said.english(),
            "The list of peers that \u{2068}Ann a\u{2069} trusts could not be read, so this page does not show whether \u{2068}Ann a\u{2069} trusts the PeerId of each route."
        );
    }

    /// The identity's trust list read as allowing `peers`.
    fn trust_read(model: &mut UiModel, peers: &[&str]) {
        let trust = model.trust_settings_mut();
        assert_eq!(trust.opened(), Some(Intent::ReadTrust));
        trust.read(Ok(interweave_human_client_api::TrustList {
            local_peer: None,
            allowed: peers
                .iter()
                .map(|p| interweave_human_client_api::TrustRow::configured(peer(p)))
                .collect(),
        }));
    }

    /// Identities design section 10 and acceptance 18: a route row's menu
    /// holds Remove from this contact only while the contact holds the
    /// route and another; Move while another contact holds no route of its
    /// `PeerId`; on a contact's only route with Move not offered either,
    /// nothing, so no button.
    /// Mutation: `delete_route`'s `len() > 1` read as `>= 1`.
    #[test]
    fn the_route_menu_holds_remove_only_while_the_contact_holds_two_routes() {
        const R: &str = "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e";
        let mut model = UiModel::new();
        model.contacts_listed(vec![
            contact_on("c1", "Ada", &[P, Q]),
            contact_on("c2", "Bea", &[R]),
        ]);
        let human = endpoint("human");
        for p in [P, Q] {
            let actions = model.route_actions("c1", &peer(p), &human);
            assert_eq!(
                actions,
                RouteActions {
                    move_: true,
                    remove: true
                }
            );
            assert!(actions.any());
        }
        let only = model.route_actions("c2", &peer(R), &human);
        assert_eq!(
            only,
            RouteActions {
                move_: true,
                remove: false
            },
            "no Remove on the last route; Move to Ada"
        );
        model.contacts_listed(vec![contact_on("c2", "Bea", &[R])]);
        let only = model.route_actions("c2", &peer(R), &human);
        assert_eq!(only, RouteActions::default(), "nothing, alone");
        assert!(!only.any(), "the menu button is absent");
        assert!(
            !model.route_actions("c1", &peer(R), &human).any(),
            "a route the contact does not hold"
        );
    }

    /// Contact-cards design section 6.3 and the Move plan's Q6: a route
    /// row says its trust only from a list that is the daemon's word, the
    /// "As" form with two identities held, and nothing while the list is
    /// unread or its read failed. Opening a contact's page asks for the
    /// read the row needs, once. Mutation: `route_trust` reading the list
    /// as last read (`list()`), which says "Not trusted" after a failure.
    #[test]
    fn a_route_rows_trust_is_said_only_from_a_list_the_daemon_gave() {
        let mut model = UiModel::new();
        assert_eq!(model.route_trust(&peer(P)), None, "unread");
        assert_eq!(model.route_trust_word(&peer(P)), None);
        assert_eq!(model.contact_page_opened(), Some(Intent::ReadTrust));
        assert_eq!(model.contact_page_opened(), None, "one read at a time");
        model
            .trust_settings_mut()
            .read(Ok(interweave_human_client_api::TrustList {
                local_peer: None,
                allowed: vec![interweave_human_client_api::TrustRow::configured(peer(P))],
            }));
        assert_eq!(model.contact_page_opened(), None, "read");
        assert_eq!(model.route_trust(&peer(P)), Some(true));
        assert_eq!(model.route_trust(&peer(Q)), Some(false));
        assert_eq!(
            model.route_trust_word(&peer(P)),
            Some(crate::Said::of(UiText::ContactRouteTrusted))
        );
        assert_eq!(
            model.route_trust_word(&peer(Q)),
            Some(crate::Said::of(UiText::ContactRouteNotTrusted))
        );

        // A later read that fails: the list is no longer the daemon's
        // word, and the row says nothing rather than a guess.
        assert_eq!(model.trust_settings_mut().opened(), Some(Intent::ReadTrust));
        model
            .trust_settings_mut()
            .read(Err(interweave_human_client_api::TrustProblem::Unavailable));
        assert_eq!(model.route_trust(&peer(P)), None);
        assert_eq!(
            model.route_trust(&peer(Q)),
            None,
            "never a false Not trusted"
        );

        let mut model = crate::model::channel_list::tests::two_held("a");
        trust_read(&mut model, &[P]);
        let trusted = model.route_trust_word(&peer(P)).expect("known");
        assert_eq!(trusted.text, UiText::ContactRouteTrustedAs);
        assert_eq!(trusted.english(), "Trusted by \u{2068}Ann a\u{2069}");
        let not = model.route_trust_word(&peer(Q)).expect("known");
        assert_eq!(not.text, UiText::ContactRouteNotTrustedAs);
    }

    /// Identities design section 10 and acceptance 19: Remove's snackbar
    /// says the peer is still trusted only when, as Remove ran, the trust
    /// list was read, held the `PeerId`, and no trust change of it was
    /// unfinished; in every other run it is the plain
    /// `ConfirmRouteRemoved`, naming the contact. Mutation: the clause on
    /// a change on its way dropped (the revoke run says "still trust").
    #[test]
    fn removes_snackbar_says_still_trusted_only_on_a_read_list_holding_the_peer_with_no_change_unfinished()
     {
        use super::super::swipe::ContactChange;
        let two = || {
            let mut model = UiModel::new();
            model.contacts_listed(vec![contact_on("c1", "Ada", &[P, Q])]);
            model
        };
        let removed = |model: &mut UiModel| {
            model.route_removed("c1".to_owned(), peer(P), endpoint("human"), 1);
            model.snackbar().expect("up")
        };
        let plain = |model: &mut UiModel, run: &str| {
            let snack = removed(model);
            assert_eq!(
                snack.confirms,
                Confirmation::RouteRemoved { trusted: false },
                "{run}"
            );
            let said = snack.said.expect("named");
            assert_eq!(said.text, UiText::ConfirmRouteRemoved, "{run}");
            assert_eq!(
                said.english(),
                "Conversation removed from \u{2068}Ada\u{2069}",
                "{run}"
            );
        };

        // Read, holding P, nothing unfinished: the Trusted form.
        let mut model = two();
        trust_read(&mut model, &[P]);
        let snack = removed(&mut model);
        assert_eq!(snack.confirms, Confirmation::RouteRemoved { trusted: true });
        assert_eq!(snack.contact.as_deref(), Some("c1"), "on the card pages");
        assert!(snack.undo);
        let said = snack.said.expect("named");
        assert_eq!(said.text, UiText::ConfirmRouteRemovedTrusted);
        assert_eq!(
            said.english(),
            format!(
                "Conversation removed from \u{2068}Ada\u{2069}. You still trust {}.",
                crate::labels::short_peer(P)
            )
        );
        assert_eq!(
            model.outcome().and_then(|o| o.announce),
            Some(crate::Announce::Confirmed(Confirmation::RouteRemoved {
                trusted: true
            })),
            "announced"
        );
        // Renamed while it shows: the words stay what they were.
        model.contacts_listed(vec![contact_on("c1", "Countess", &[Q])]);
        assert_eq!(
            model.snackbar().expect("up").said.expect("named").english(),
            said.english()
        );
        assert_eq!(
            model.undo(model.snackbar().expect("up").id),
            Some(Intent::UndoContact {
                contact_id: "c1".to_owned(),
                change: ContactChange::RouteRemoved,
                hold: 1,
            })
        );

        // The list not read yet.
        plain(&mut two(), "unread");
        // Its read failed after it held P.
        let mut model = two();
        trust_read(&mut model, &[P]);
        let _ = model.trust_settings_mut().opened();
        model
            .trust_settings_mut()
            .read(Err(interweave_human_client_api::TrustProblem::Unavailable));
        plain(&mut model, "read failed");
        // A revoke of P on its way.
        let mut model = two();
        trust_read(&mut model, &[P]);
        let revoke = crate::trust::TrustChange {
            peer: peer(P),
            allowed: false,
        };
        model.trust_settings_mut().propose_revoke(&peer(P));
        assert!(model.trust_settings_mut().confirm(&revoke).is_some());
        plain(&mut model, "revoke unfinished");
        // That revoke's answer lost.
        model.trust_settings_mut().answer_lost(&peer(P));
        plain(&mut model, "revoke lost");
        // P not trusted, and a Trust of it on its way.
        let mut model = two();
        trust_read(&mut model, &[]);
        let allow = model
            .trust_settings_mut()
            .propose_allow_of(&peer(P))
            .expect("proposed");
        assert!(model.trust_settings_mut().confirm(&allow).is_some());
        plain(&mut model, "trust unfinished");

        // With two identities held, the As form names the one in front.
        let mut model = crate::model::channel_list::tests::two_held("a");
        model.contacts_listed(vec![contact_on("c1", "Ada", &[P, Q])]);
        trust_read(&mut model, &[P]);
        let said = removed(&mut model).said.expect("named");
        assert_eq!(said.text, UiText::ConfirmRouteRemovedTrustedAs);
        assert_eq!(
            said.english(),
            format!(
                "Conversation removed from \u{2068}Ada\u{2069}. \u{2068}Ann a\u{2069} still trusts {}.",
                crate::labels::short_peer(P)
            )
        );
    }

    /// Identities design section 11, F14 and F15: Remove sends focus to
    /// the next route row's Open conversation, else the previous one's;
    /// its Undo, done, to the restored row's. Mutation: F14 taking the
    /// previous row first.
    #[test]
    fn removes_focus_goes_to_the_next_rows_open_conversation_and_its_undo_to_the_restored_row() {
        use super::super::swipe::ContactChange;
        const R: &str = "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e";
        let open = |p: &str| FocusTarget::RouteOpen {
            contact_id: "c1".to_owned(),
            peer: peer(p),
            endpoint: endpoint("human"),
        };
        let mut model = UiModel::new();
        model.contacts_listed(vec![contact_on("c1", "Ada", &[P, Q, R])]);
        model.route_removed("c1".to_owned(), peer(Q), endpoint("human"), 1);
        assert_eq!(model.outcome().and_then(|o| o.focus.clone()), Some(open(R)));
        let id = model.snackbar().expect("up").id;
        let undo = model.undo(id).expect("raised");
        assert_eq!(
            undo,
            Intent::UndoContact {
                contact_id: "c1".to_owned(),
                change: ContactChange::RouteRemoved,
                hold: 1,
            }
        );
        model.contact_restored("c1", ContactChange::RouteRemoved);
        let outcome = model.outcome().expect("restored");
        assert_eq!(outcome.announce, Some(crate::Announce::Restored));
        assert_eq!(outcome.focus, Some(open(Q)), "the restored row");

        // The last row: the previous one.
        model.route_removed("c1".to_owned(), peer(R), endpoint("human"), 2);
        assert_eq!(model.outcome().and_then(|o| o.focus.clone()), Some(open(Q)));
    }

    /// Identities design section 11, F16: a route's Undo refused when
    /// pressed, or withdrawn while it shows, sends focus to the title of
    /// the card page shown, and lets go of its hold. Mutation:
    /// `contact_closed_focus` sending a route's to the contact page's
    /// title by its id.
    #[test]
    fn a_refused_or_withdrawn_route_undo_sends_focus_to_the_page_title() {
        let mut model = UiModel::new();
        model.contacts_listed(vec![contact_on("c1", "Ada", &[P, Q])]);
        model.route_removed("c1".to_owned(), peer(P), endpoint("human"), 1);
        let id = model.snackbar().expect("up").id;
        let undo = model.undo(id).expect("raised");
        model.intent_refused(&undo);
        assert_eq!(model.take_released().contacts, vec![1]);
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::CardsTitle)
        );
        model.contact_restored("c1", super::super::swipe::ContactChange::RouteRemoved);
        assert_ne!(
            model.outcome().and_then(|o| o.announce),
            Some(crate::Announce::Restored),
            "nothing awaited any more"
        );

        model.route_removed("c1".to_owned(), peer(P), endpoint("human"), 2);
        model.contact_undo_withdrawn(2);
        assert!(model.snackbar().is_none());
        assert_eq!(model.take_released().contacts, vec![2]);
        assert_eq!(
            model.undo_closed().map(|u| u.focus.clone()),
            Some(FocusTarget::CardsTitle)
        );
    }

    const R: &str = "12D3KooWRBy97UB99e3J6hiPesre1MZeuNQvfan4gBziswrRJsNK";

    /// A contact `id` named `name` holding the routes `(p, e)`.
    fn contact_with(id: &str, name: &str, routes: &[(&str, &str)]) -> ContactView {
        ContactView {
            routes: routes
                .iter()
                .map(|(p, e)| RouteView {
                    peer: peer(p),
                    endpoint: endpoint(e),
                    fingerprint: None,
                })
                .collect(),
            ..contact(id, name, P)
        }
    }

    /// Architect-cto's ruling M3: the command line's Move runs at once
    /// and is refused, nothing sent, when the source does not hold the
    /// route, the target is the source, is no contact of the identity in
    /// front, or holds a route of the `PeerId`. Mutation: the target's
    /// `PeerId` check dropped.
    #[test]
    fn the_command_lines_move_is_refused_for_each_reason_before_anything_is_sent() {
        use super::MoveRefusal;
        let mut model = UiModel::new();
        model.contacts_listed(vec![
            contact_with("c1", "Ada", &[(P, "human"), (Q, "human")]),
            contact_with("c2", "Bea", &[(R, "human")]),
            contact_with("c3", "Cee", &[(Q, "other")]),
        ]);
        let human = endpoint("human");
        let now = |s: &str, p: &str, t: &str| model.move_route_now(s, &peer(p), &human, t);
        assert_eq!(
            now("c1", Q, "c2"),
            Ok(Intent::MoveRoute {
                source: "c1".to_owned(),
                peer: peer(Q),
                endpoint: human.clone(),
                target: "c2".to_owned(),
                said_last: None,
            })
        );
        assert!(now("c1", P, "c3").is_ok(), "Cee holds Q, not P");
        assert_eq!(now("c9", Q, "c2"), Err(MoveRefusal::NoSuchContact));
        assert_eq!(now("c2", Q, "c1"), Err(MoveRefusal::NotInSource));
        assert_eq!(now("c1", Q, "c1"), Err(MoveRefusal::SameContact));
        assert_eq!(
            now("c1", Q, "c9"),
            Err(MoveRefusal::NoSuchTarget),
            "another identity's contact is none the model holds"
        );
        assert_eq!(now("c1", Q, "c3"), Err(MoveRefusal::PeerHeld));
    }

    /// Contact-cards design section 6.3: `ConfirmRouteMoved` names the
    /// target as it was when the snackbar opened, offers Undo on the card
    /// pages, sends focus to the target's page title (F20), and its Undo,
    /// done, to the moved route's row on the source's page (section 9).
    /// Mutation: a restored Move's focus sent to the page title.
    #[test]
    fn a_moves_snackbar_names_its_target_and_its_undo_returns_focus_to_the_route() {
        let mut model = UiModel::new();
        model.contacts_listed(vec![
            contact_with("c1", "Ada", &[(P, "human"), (Q, "human")]),
            contact_with("c2", "Bea", &[(R, "human")]),
        ]);
        model.route_moved("c1".to_owned(), "c2", peer(Q), endpoint("human"), 4);
        let snack = model.snackbar().expect("up");
        assert_eq!(snack.confirms, Confirmation::RouteMoved);
        assert!(snack.undo);
        assert_eq!(snack.contact.as_deref(), Some("c1"), "on the card pages");
        assert_eq!(
            snack.said.as_ref().map(crate::Said::english),
            Some(crate::labels::fill(
                placeholder_en::text(UiText::ConfirmRouteMoved),
                &[("other", &crate::labels::isolated("Bea"))]
            ))
        );
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::ContactPage("c2".to_owned())),
            "F20"
        );
        // Renamed while it shows: it says what it said.
        model.contacts_listed(vec![
            contact_with("c1", "Ada", &[(P, "human")]),
            contact_with("c2", "Beatrice", &[(R, "human"), (Q, "human")]),
        ]);
        assert_eq!(model.snackbar().expect("up").said, snack.said);

        let undo = model.undo(snack.id).expect("raised");
        assert_eq!(
            undo,
            Intent::UndoContact {
                contact_id: "c1".to_owned(),
                change: super::super::swipe::ContactChange::RouteMoved,
                hold: 4,
            }
        );
        model.contact_restored("c1", super::super::swipe::ContactChange::RouteMoved);
        let outcome = model.outcome().expect("restored");
        assert_eq!(outcome.announce, Some(crate::Announce::Restored));
        assert_eq!(
            outcome.focus,
            Some(FocusTarget::RouteOpen {
                contact_id: "c1".to_owned(),
                peer: peer(Q),
                endpoint: endpoint("human"),
            })
        );
    }

    /// Identities design section 10: `MoveRouteNotMoved` opens on the card
    /// pages with no Undo, is announced, and sends focus as F33 gives it on
    /// the contacts as they are now: the route's menu button, its Open
    /// conversation when the menu would hold nothing, the page's title
    /// when the route left the contact. Mutation: the snackbar opened with
    /// no contact, so it shows off the card pages.
    #[test]
    fn a_move_not_moved_shows_its_snackbar_on_the_card_pages_with_no_undo() {
        let mut model = UiModel::new();
        let human = endpoint("human");
        let route = |p: &str| (peer(p), endpoint("human"));
        model.contacts_listed(vec![contact_with(
            "c1",
            "Ada",
            &[(P, "human"), (Q, "human")],
        )]);
        model.route_not_moved("c1", &peer(Q), &human);
        let snack = model.snackbar().expect("up");
        assert_eq!(snack.confirms, Confirmation::RouteNotMoved);
        assert!(!snack.undo, "nothing moved");
        assert_eq!(snack.contact.as_deref(), Some("c1"), "on the card pages");
        let outcome = model.outcome().expect("said");
        assert_eq!(
            outcome.announce,
            Some(crate::Announce::Confirmed(Confirmation::RouteNotMoved))
        );
        let (p, e) = route(Q);
        assert_eq!(
            outcome.focus,
            Some(FocusTarget::RouteMenu {
                contact_id: "c1".to_owned(),
                peer: p,
                endpoint: e,
            })
        );

        model.contacts_listed(vec![contact_with("c1", "Ada", &[(P, "human")])]);
        model.route_not_moved("c1", &peer(P), &human);
        let (p, e) = route(P);
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::RouteOpen {
                contact_id: "c1".to_owned(),
                peer: p,
                endpoint: e,
            }),
            "the menu would hold nothing"
        );
        model.route_not_moved("c1", &peer(Q), &human);
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::CardsTitle),
            "the route left the contact"
        );
    }

    /// Identities design section 10, "A Move or a Remove from this contact
    /// that the store refuses": nothing changed, so no snackbar opens --
    /// not `ConfirmRouteMoved`, not `MoveRouteNotMoved` -- and focus goes as
    /// F33 gives it. Mutation: the refused Move not answered by the route's
    /// F33 arm (no focus set).
    #[test]
    fn a_move_the_store_refuses_opens_no_snackbar_and_sends_focus_as_f33() {
        let mut model = UiModel::new();
        model.contacts_listed(vec![
            contact_with("c1", "Ada", &[(P, "human"), (Q, "human")]),
            contact_with("c2", "Bea", &[(R, "human")]),
        ]);
        let intent = model
            .move_route_now("c1", &peer(Q), &endpoint("human"), "c2")
            .expect("offered");
        model.intent_refused(&intent);
        assert!(model.snackbar().is_none());
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::RouteMenu {
                contact_id: "c1".to_owned(),
                peer: peer(Q),
                endpoint: endpoint("human"),
            })
        );
    }

    /// Identities design section 11, F16: a Move's Undo refused when
    /// pressed, or withdrawn while it shows, sends focus to the title of
    /// the card page shown and lets go of its hold. Mutation:
    /// `contact_closed_focus` sending a Move's to the source's page.
    #[test]
    fn a_moves_undo_refused_or_withdrawn_sends_focus_to_the_page_title() {
        let mut model = UiModel::new();
        model.contacts_listed(vec![
            contact_with("c1", "Ada", &[(P, "human"), (Q, "human")]),
            contact_with("c2", "Bea", &[(R, "human")]),
        ]);
        model.route_moved("c1".to_owned(), "c2", peer(Q), endpoint("human"), 1);
        let id = model.snackbar().expect("up").id;
        let undo = model.undo(id).expect("raised");
        model.intent_refused(&undo);
        assert_eq!(model.take_released().contacts, vec![1]);
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::CardsTitle)
        );

        model.route_moved("c1".to_owned(), "c2", peer(Q), endpoint("human"), 2);
        model.contact_undo_withdrawn(2);
        assert!(model.snackbar().is_none());
        assert_eq!(model.take_released().contacts, vec![2]);
        assert_eq!(
            model.undo_closed().map(|u| u.focus.clone()),
            Some(FocusTarget::CardsTitle)
        );
    }

    #[test]
    fn a_route_is_deleted_only_while_its_contact_holds_another() {
        let route = |p: &str| RouteView {
            peer: peer(p),
            endpoint: endpoint("human"),
            fingerprint: None,
        };
        let contact = |routes: Vec<RouteView>| ContactView {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
            name_from_card: true,
            name_at: None,
            photo_from_card: None,
            photo_at: None,
            photo: None,
            routes,
        };
        let mut model = UiModel::new();
        let human = endpoint("human");
        assert_eq!(model.delete_route("c1", &peer(P), &human), None);
        model.contacts_listed(vec![contact(vec![route(P), route(Q)])]);
        let delete = model.delete_route("c1", &peer(Q), &human).expect("offered");
        assert_eq!(
            delete,
            Intent::DeleteRoute {
                contact_id: "c1".to_owned(),
                peer: peer(Q),
                endpoint: human.clone(),
            }
        );
        assert!(model.offers(&delete));
        assert_eq!(
            model.delete_route("c1", &peer(Q), &endpoint("other")),
            None,
            "a route the contact does not hold"
        );
        assert_eq!(model.delete_route("c2", &peer(Q), &human), None);
        model.contacts_listed(vec![contact(vec![route(P)])]);
        assert!(!model.offers(&delete), "a route gone is not deleted twice");
        assert_eq!(
            model.delete_route("c1", &peer(P), &human),
            None,
            "the last route goes only with its contact"
        );
    }

    #[test]
    fn delete_is_offered_for_a_contact_held_and_only_while_it_is() {
        let mut model = UiModel::new();
        assert_eq!(
            model.delete_contact("c1"),
            None,
            "nothing held, nothing offered"
        );
        model.contacts_listed(vec![ContactView {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
            name_from_card: true,
            name_at: None,
            photo_from_card: None,
            photo_at: None,
            photo: None,
            routes: Vec::new(),
        }]);
        let delete = model.delete_contact("c1").expect("offered");
        assert_eq!(
            delete,
            Intent::DeleteContact {
                contact_id: "c1".to_owned()
            }
        );
        assert!(model.offers(&delete));
        model.contacts_listed(Vec::new());
        assert!(
            !model.offers(&delete),
            "a contact gone is not deleted twice"
        );
    }

    #[test]
    fn a_name_is_refused_on_save_for_the_reason_a_person_can_act_on() {
        assert_eq!(name_problem(""), Some(NameProblem::Needed));
        assert_eq!(
            name_problem("   "),
            Some(NameProblem::Needed),
            "spaces only"
        );
        assert_eq!(name_problem(&"a".repeat(64)), None, "64 is the bound");
        assert_eq!(name_problem(&"a".repeat(65)), Some(NameProblem::TooLong));
        assert_eq!(
            name_problem("Ada\nLovelace"),
            Some(NameProblem::BadCharacters)
        );
        assert_eq!(
            name_problem("Ada\u{202e}"),
            Some(NameProblem::BadCharacters),
            "a bidirectional control, which could close an isolate"
        );
        assert_eq!(name_problem("Ada Lovelace"), None);
        // Counted after NFC, as the rule counts: 64 U+0958 are 128 scalars
        // there, too long and nothing else. Mutation: counting raw chars.
        assert_eq!(
            name_problem(&"\u{0958}".repeat(64)),
            Some(NameProblem::TooLong)
        );
        // A bad character is the reason even in a long name, and past the
        // first 64. Mutations: length tested first; only the first piece
        // checked.
        assert_eq!(
            name_problem(&format!("{}\n", "a".repeat(70))),
            Some(NameProblem::BadCharacters)
        );
        assert_eq!(
            name_problem(&format!("{}\n{}", "a".repeat(10), "a".repeat(70))),
            Some(NameProblem::BadCharacters)
        );
        // What the facade's own rule says, for every case above.
        for (name, ok) in [("Ada", true), ("Ada\u{2069}", false), ("", false)] {
            let draft = interweave_human_chat_protocol::CardDraft {
                name,
                surname: None,
                photo: None,
            };
            assert_eq!(
                interweave_human_chat_protocol::check_draft(draft).is_ok(),
                ok,
                "{name:?}"
            );
            assert_eq!(name_problem(name).is_none(), ok, "{name:?}");
        }
    }

    // A proposal judged again replaces a held one in place, shown state
    // kept, and brings back none the model no longer holds. Mutations:
    // `card_judged` inserting; `card_judged` clearing the read mark.
    #[test]
    fn a_proposal_judged_again_replaces_only_a_held_one_and_keeps_it_shown() {
        let mut model = UiModel::new();
        model.card_received(proposal(1, P, "Ada", context()));
        model.read(row(1));
        let changed = ProposalContext {
            changes_nothing: true,
            values: ValueChanges::default(),
            updates: Some(ContactRef {
                contact_id: "c1".to_owned(),
                name: "Ada".to_owned(),
            }),
            ..context()
        };
        model.card_judged(proposal(1, P, "Ada", changed));
        let shown = model.proposals(&direct(P, "human"));
        assert_eq!(shown[0].accept, AcceptLine::Matches("Ada".to_owned()));
        assert!(
            model.proposals_viewed(&direct(P, "human"), true).is_empty(),
            "still shown"
        );
        model.card_judged(proposal(2, P, "Ada", context()));
        assert_eq!(
            model.proposals(&direct(P, "human")).len(),
            1,
            "row 2 not brought back"
        );
    }

    #[test]
    fn accepts_label_says_whether_it_creates_beside_another_or_updates() {
        let mut model = UiModel::new();
        model.card_received(proposal(1, P, "Ada", context()));
        let shown = |m: &UiModel, p: &str| m.proposals(&direct(p, "human"))[0].accept_text();
        assert_eq!(shown(&model, P), UiText::CardAccept, "case N");
        let near = |kind: &str| ContactRef {
            contact_id: kind.to_owned(),
            name: "Ada".to_owned(),
        };
        model.card_received(proposal(
            2,
            Q,
            "Ada",
            ProposalContext {
                same_name: vec![near("d")],
                ..context()
            },
        ));
        assert_eq!(shown(&model, Q), UiText::AcceptAsNew, "case D");
        model.card_gone(row(2));
        model.card_received(proposal(
            3,
            Q,
            "Ada",
            ProposalContext {
                shares_node: vec![near("p")],
                ..context()
            },
        ));
        assert_eq!(shown(&model, Q), UiText::AcceptAsNew, "case P");
        model.card_gone(row(3));
        model.card_received(proposal(
            4,
            Q,
            "Ada",
            ProposalContext {
                updates: Some(near("u")),
                same_name: vec![near("d")],
                ..context()
            },
        ));
        assert_eq!(
            shown(&model, Q),
            UiText::UpdateContact,
            "case U, whatever else"
        );
        model.card_gone(row(4));
        model.card_received(proposal(
            5,
            Q,
            "Ada",
            ProposalContext {
                updates: Some(near("u")),
                changes_nothing: true,
                values: ValueChanges::default(),
                ..context()
            },
        ));
        assert_eq!(shown(&model, Q), UiText::Close, "case S");
        assert_eq!(
            model.proposals(&direct(Q, "human"))[0].accept,
            AcceptLine::Matches("Ada".to_owned())
        );
        assert_eq!(
            model.card_actions(row(5)),
            vec![Intent::DeclineCard(row(5))],
            "Close alone, which declines"
        );
    }

    // Section 5.4.4's swipes by case, from the same contexts the labels
    // are judged on: no Accept swipe wherever CardSameName shows (O2), the
    // same cases without it keeping theirs. Mutations: `closes` not
    // withholding Decline (case S moves); `warned` dropped (a warned row
    // accepts by swipe).
    #[test]
    fn a_proposal_swipes_both_ways_but_never_accepts_when_warned_or_moves_in_s() {
        let near = |kind: &str| ContactRef {
            contact_id: kind.to_owned(),
            name: "Ada".to_owned(),
        };
        let both = CardSwipe {
            accept: true,
            decline: true,
        };
        let cases = [
            ("N", context(), both),
            (
                "D",
                ProposalContext {
                    same_name: vec![near("d")],
                    ..context()
                },
                CardSwipe {
                    accept: false,
                    decline: true,
                },
            ),
            (
                "P",
                ProposalContext {
                    shares_node: vec![near("p")],
                    ..context()
                },
                both,
            ),
            (
                "P, warned",
                ProposalContext {
                    shares_node: vec![near("p")],
                    same_name: vec![near("d")],
                    ..context()
                },
                CardSwipe {
                    accept: false,
                    decline: true,
                },
            ),
            (
                "U",
                ProposalContext {
                    updates: Some(near("u")),
                    ..context()
                },
                both,
            ),
            (
                "U, warned",
                ProposalContext {
                    updates: Some(near("u")),
                    same_name: vec![near("d")],
                    ..context()
                },
                CardSwipe {
                    accept: false,
                    decline: true,
                },
            ),
            (
                "S",
                ProposalContext {
                    updates: Some(near("u")),
                    changes_nothing: true,
                    values: ValueChanges::default(),
                    ..context()
                },
                CardSwipe::default(),
            ),
        ];
        for (n, (case, judged, swipe)) in cases.into_iter().enumerate() {
            let mut model = UiModel::new();
            let at = i64::try_from(n).expect("small");
            model.card_received(proposal(at + 1, Q, "Ada", judged));
            let shown = model.proposals(&direct(Q, "human"));
            assert_eq!(shown[0].swipe(), swipe, "case {case}");
        }
    }

    #[test]
    fn a_contact_page_names_only_the_other_contacts_on_the_same_peer() {
        let mut model = UiModel::new();
        let mut work = contact("c2", "Ada at work", P);
        work.routes[0].endpoint = endpoint("work");
        model.contacts_listed(vec![contact("c1", "Ada", P), work, contact("c3", "Bob", Q)]);
        let sharing: Vec<&str> = model
            .contacts_sharing("c1", &peer(P))
            .iter()
            .map(|c| c.contact_id.as_str())
            .collect();
        assert_eq!(sharing, vec!["c2"], "not itself, not another device");
        assert_eq!(
            model
                .contact_on(&direct(P, "work"))
                .map(|c| c.contact_id.as_str()),
            Some("c2")
        );
        assert!(model.contact_on(&direct(Q, "work")).is_none());
    }

    fn saved(contact_id: &str) -> CardOutcome {
        CardOutcome::Accepted {
            contact_id: contact_id.to_owned(),
            name: "Ada".to_owned(),
            created: true,
            photo_dropped: false,
            photo_removed: false,
        }
    }

    /// Contact-cards design 5.4.2: an Accept leaves a confirmation row in
    /// the proposal's place, focused, with the snackbar "Contact saved"
    /// and its Undo; the Undo asks the facade for the card back, and the
    /// proposal returns read, its confirmation row gone, announced and
    /// focused.
    #[test]
    fn an_accept_leaves_a_confirmation_row_and_its_undo_brings_the_proposal_back_read() {
        use crate::{Announce, Confirmation, FocusTarget};
        let mut model = UiModel::new();
        let key = direct(P, "human");
        model.card_received(proposal(1, P, "Ada", context()));
        model.card_resolved(row(1), saved("c1"));
        model.contacts_listed(vec![contact("c1", "Ada", P)]);
        assert!(model.proposals(&key).is_empty());
        let answers = model.card_answers(&key);
        assert_eq!(answers.len(), 1);
        assert!(answers[0].created);
        assert_eq!(answers[0].contact_id, "c1");
        let snack = model.snackbar().expect("a snackbar");
        assert_eq!(snack.confirms, Confirmation::ContactSaved);
        assert!(snack.undo);
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::Proposal(row(1)))
        );
        assert_eq!(
            model.outcome().and_then(|o| o.announce),
            None,
            "the focused confirmation row says it; the snackbar is not announced"
        );

        assert_eq!(model.undo(snack.id), Some(Intent::UndoCard(row(1))));
        assert!(model.snackbar().is_none());
        model.card_restored(proposal(1, P, "Ada", context()));
        assert!(
            model.card_answers(&key).is_empty(),
            "the confirmation row goes"
        );
        assert_eq!(model.proposals(&key).len(), 1, "the proposal is back");
        assert!(
            model.proposals_viewed(&key, true).is_empty(),
            "read: showing it again reads nothing"
        );
        let outcome = model.outcome().expect("an outcome");
        assert_eq!(outcome.announce, Some(Announce::Restored));
        assert_eq!(outcome.focus, Some(FocusTarget::ProposalAccept(row(1))));
        assert!(
            model.take_released().cards.is_empty(),
            "an Undo taken releases nothing: the facade gave it back"
        );
    }

    /// 5.4.3: a Decline takes the proposal away, focus to the next one,
    /// with "Card declined" and its Undo; closing the snackbar lets go of
    /// what the facade side held for the Undo.
    #[test]
    fn a_decline_takes_the_row_away_and_its_closed_snackbar_releases_the_card() {
        use crate::{Confirmation, FocusTarget};
        let mut model = UiModel::new();
        model.card_received(proposal(1, P, "Ada", context()));
        model.card_received(proposal(2, P, "Ada", context()));
        model.card_resolved(row(1), CardOutcome::Declined);
        let snack = model.snackbar().expect("a snackbar");
        assert_eq!(snack.confirms, Confirmation::CardDeclined);
        assert_eq!(
            model.outcome().and_then(|o| o.announce),
            Some(crate::Announce::Confirmed(Confirmation::CardDeclined)),
            "no row stays to say a Decline: the snackbar is announced"
        );
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::Proposal(row(2))),
            "the next proposal"
        );
        assert!(
            model.card_answers(&direct(P, "human")).is_empty(),
            "no confirmation row"
        );
        model.snackbar_closed(snack.id);
        assert_eq!(model.take_released().cards, vec![row(1)]);

        // The last one leaves for the conversation's header title.
        model.card_resolved(row(2), CardOutcome::Declined);
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::Header(direct(P, "human")))
        );
        // A newer answer replaces the snackbar, and the older Undo's card
        // is let go with it.
        model.card_received(proposal(3, P, "Grace", context()));
        model.card_resolved(row(3), saved("c3"));
        assert_eq!(model.take_released().cards, vec![row(2)]);
    }

    /// Case S's Close removes the row as Decline does, without a snackbar,
    /// and nothing is held for an Undo.
    #[test]
    fn case_s_close_takes_the_row_away_with_no_snackbar() {
        let mut model = UiModel::new();
        let mut same = context();
        same.updates = Some(crate::ContactRef {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
        });
        same.changes_nothing = true;
        model.card_received(proposal(1, P, "Ada", same));
        model.card_resolved(row(1), CardOutcome::Declined);
        assert!(model.snackbar().is_none());
        assert_eq!(model.take_released().cards, vec![row(1)]);
    }

    /// A refused Undo leaves the answer as the snackbar said: focus where
    /// the answer sent it, and the card let go.
    #[test]
    fn a_refused_undo_leaves_the_answer_and_lets_the_card_go() {
        use crate::FocusTarget;
        let mut model = UiModel::new();
        model.card_received(proposal(1, P, "Ada", context()));
        model.card_resolved(row(1), saved("c1"));
        model.contacts_listed(vec![contact("c1", "Ada", P)]);
        let id = model.snackbar().expect("up").id;
        let undo = model.undo(id).expect("an Undo");
        model.intent_refused(&undo);
        assert_eq!(model.card_answers(&direct(P, "human")).len(), 1);
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::Proposal(row(1)))
        );
        assert_eq!(model.take_released().cards, vec![row(1)]);
    }

    /// Pressing Undo on a Decline closes its snackbar (message-swipe §7);
    /// the refusal of that Undo then lets the card go, held for no second
    /// Undo: a declined card whose Undo window has closed does not come
    /// back, and the peer can send it again (contact-cards §5.4.3).
    /// Mutation (as run): the refusal not releasing the row -- fails on
    /// "assertion `left == right` failed" of the released list.
    #[test]
    fn a_refused_undo_of_a_decline_lets_the_card_go() {
        let mut model = UiModel::new();
        model.card_received(proposal(1, P, "Ada", context()));
        model.card_resolved(row(1), CardOutcome::Declined);
        let id = model.snackbar().expect("Card declined").id;
        assert!(model.take_released().cards.is_empty(), "held for the Undo");
        let undo = model.undo(id).expect("an Undo");
        assert!(model.snackbar().is_none(), "the press closed it");
        model.intent_refused(&undo);
        assert_eq!(model.take_released().cards, vec![row(1)]);
    }

    /// #414 F1: an answer that opens no snackbar -- case S's Close here --
    /// still replaces the card the facade side held for the open
    /// snackbar's Undo, so that snackbar closes and offers no Undo the
    /// facade would refuse.
    #[test]
    fn an_answer_with_no_snackbar_closes_the_open_card_snackbar() {
        let mut model = UiModel::new();
        model.card_received(proposal(1, P, "Ada", context()));
        let mut same = context();
        same.updates = Some(crate::ContactRef {
            contact_id: "c1".to_owned(),
            name: "Ada".to_owned(),
        });
        same.changes_nothing = true;
        model.card_received(proposal(2, P, "Ada", same));
        model.card_resolved(row(1), saved("c1"));
        assert!(model.snackbar().is_some(), "Contact saved, with Undo");
        model.card_resolved(row(2), CardOutcome::Declined);
        assert!(model.snackbar().is_none(), "its Undo is gone: closed");
        let mut released = model.take_released().cards;
        released.sort();
        assert_eq!(released, vec![row(1), row(2)]);
    }

    /// #414 F2: a confirmation row shows from its Accept until a listing
    /// leaves its contact out, so a contact gone -- deleted, or an Undo
    /// written but not read back -- leaves no row saying it was saved.
    /// Mutation: the filter on `contact(..)` removed (the row outlives
    /// the listing without its contact).
    #[test]
    fn a_confirmation_row_shows_from_the_accept_until_a_listing_leaves_its_contact_out() {
        let mut model = UiModel::new();
        let key = direct(P, "human");
        model.card_received(proposal(1, P, "Ada", context()));
        model.card_resolved(row(1), saved("c1"));
        let before = model.card_answers(&key);
        assert_eq!(before.len(), 1, "drawn before any listing");
        assert_eq!(before[0].name, "Ada", "with the name the Accept wrote");
        model.contacts_listed(vec![contact("c1", "Ada", P)]);
        assert_eq!(model.card_answers(&key).len(), 1);
        model.contacts_listed(Vec::new());
        assert!(model.card_answers(&key).is_empty(), "gone with its contact");
    }

    /// #414 F2: an Undo carried out whose card could not be judged again
    /// drops the confirmation row the store no longer backs, and is
    /// announced as done, focus on the header, never refused.
    #[test]
    fn an_undo_whose_card_is_not_back_drops_the_row_and_says_it_was_done() {
        use crate::{Announce, FocusTarget};
        let mut model = UiModel::new();
        let key = direct(P, "human");
        model.card_received(proposal(1, P, "Ada", context()));
        model.card_resolved(row(1), saved("c1"));
        model.contacts_listed(vec![contact("c1", "Ada", P)]);
        let id = model.snackbar().expect("up").id;
        assert_eq!(model.undo(id), Some(Intent::UndoCard(row(1))));
        // The Undo updated the contact back; it is still held.
        model.card_not_restored(row(1));
        assert!(model.card_answers(&key).is_empty(), "the row goes");
        assert!(model.proposals(&key).is_empty(), "nothing returns");
        let outcome = model.outcome().expect("an outcome");
        assert_eq!(outcome.announce, Some(Announce::Restored));
        assert_eq!(outcome.focus, Some(FocusTarget::Header(key)));
    }

    fn own(key: OwnKey) -> IdentityView {
        IdentityView {
            endpoint: endpoint("human"),
            name: "Ada".to_owned(),
            given: "Ada".to_owned(),
            surname: None,
            has_photo: false,
            photo: None,
            key,
            peer: None,
            person_saved: true,
        }
    }

    /// design/2026-10-24-identity-key.md section 6: Try again is offered
    /// for a problem that may pass and for a key folder the person can
    /// fix, never for any other kind; refused with the same temporary
    /// kind it says so, and an open ends the step. Mutations: `NotNow`
    /// or `DirUnsafe` taken out of `offers_try_again`; `Damaged` put in.
    #[test]
    fn try_again_is_offered_where_the_problem_may_pass_and_says_a_repeat() {
        let mut model = UiModel::new();
        model.identity_shown(own(OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        }));
        assert_eq!(model.retry_key(), None, "a key that opens offers none");

        for problem in [
            KeyProblem::LostOnDevice,
            KeyProblem::BelowDevice,
            KeyProblem::OtherDevice,
            KeyProblem::NewerVersion,
            KeyProblem::Damaged,
            KeyProblem::Exposed,
            KeyProblem::Missing,
        ] {
            model.identity_shown(own(OwnKey::Unusable(problem.clone())));
            assert_eq!(model.retry_key(), None, "{problem:?} is not tried again");
        }

        model.identity_shown(own(OwnKey::Unusable(KeyProblem::DirUnsafe {
            folder: "/x".to_owned(),
        })));
        assert_eq!(model.retry_key(), Some(Intent::RetryKey));

        model.identity_shown(own(OwnKey::Unusable(KeyProblem::NotNow)));
        assert_eq!(model.retry_key(), Some(Intent::RetryKey));
        model.key_retried(own(OwnKey::Unusable(KeyProblem::NotNow)));
        assert_eq!(model.key_step(), Some(&KeyStep::StillNotNow));
        model.key_step_closed();
        assert_eq!(model.key_step(), None, "the page left");
        model.key_retried(own(OwnKey::Unusable(KeyProblem::NotNow)));
        assert_eq!(model.key_step(), Some(&KeyStep::StillNotNow));
        model.key_retried(own(OwnKey::Ready {
            fingerprint: "0123456789abcdef".to_owned(),
        }));
        assert_eq!(model.key_step(), None, "opened");
    }

    // Contact-cards design section 6.3: Delete contact and Remove photo
    // each open a snackbar on the card pages with an Undo the facade side
    // carries out; its answer restores and is announced, a refusal or a
    // close lets go of what it held, and focus goes by the focus table.
    // Mutations: the snackbar not naming its contact; a close not
    // releasing it; a refused Undo leaving it awaited.
    #[test]
    fn a_contacts_delete_and_photo_removal_offer_an_undo_that_restores() {
        use super::super::swipe::ContactChange;
        let mut model = UiModel::new();
        model.contact_changed("c1".to_owned(), ContactChange::Deleted, 1);
        let snack = model.snackbar().expect("up");
        assert_eq!(snack.confirms, Confirmation::ContactDeleted);
        assert_eq!(snack.contact.as_deref(), Some("c1"));
        assert_eq!(snack.conversation, None);
        assert!(snack.undo);
        assert_eq!(
            model.outcome().and_then(|o| o.announce),
            Some(crate::Announce::Confirmed(Confirmation::ContactDeleted)),
            "announced (section 8)"
        );
        assert_eq!(
            model.undo(snack.id),
            Some(Intent::UndoContact {
                contact_id: "c1".to_owned(),
                change: ContactChange::Deleted,
                hold: 1,
            })
        );
        assert!(model.snackbar().is_none());
        model.contact_restored("c1", ContactChange::Deleted);
        let outcome = model.outcome().expect("restored");
        assert_eq!(outcome.announce, Some(crate::Announce::Restored));
        assert_eq!(outcome.focus, Some(FocusTarget::Contact("c1".to_owned())));
        assert!(model.take_released().is_empty(), "the Undo used it");

        // A refused Undo: the removal stands, its hold let go.
        model.contact_changed("c2".to_owned(), ContactChange::PhotoRemoved, 2);
        let snack = model.snackbar().expect("up");
        assert_eq!(snack.confirms, Confirmation::PhotoRemoved);
        let undo = model.undo(snack.id).expect("raised");
        model.intent_refused(&undo);
        assert_eq!(model.take_released().contacts, vec![2]);
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::ContactPage("c2".to_owned()))
        );
        model.contact_restored("c2", ContactChange::PhotoRemoved);
        assert_ne!(
            model.outcome().and_then(|o| o.announce),
            Some(crate::Announce::Restored),
            "nothing awaited any more"
        );

        // A refused Undo of Delete contact: F16, the title of the page
        // shown, not the list's first row.
        model.contact_changed("c5".to_owned(), ContactChange::Deleted, 5);
        let undo = model
            .undo(model.snackbar().expect("up").id)
            .expect("raised");
        model.intent_refused(&undo);
        assert_eq!(model.take_released().contacts, vec![5]);
        assert_eq!(
            model.outcome().and_then(|o| o.focus.clone()),
            Some(FocusTarget::CardsTitle),
            "mutation: the refusal path sending it to Contacts"
        );

        // Closed with no Undo: let go, focus on the list if it held it.
        model.contact_changed("c3".to_owned(), ContactChange::Deleted, 3);
        let id = model.snackbar().expect("up").id;
        model.snackbar_closed(id);
        assert_eq!(model.take_released().contacts, vec![3]);
        assert_eq!(
            model.undo_closed().map(|u| u.focus.clone()),
            Some(FocusTarget::Contacts)
        );

        // Withdrawn: another hold's withdrawal closes nothing.
        model.contact_changed("c4".to_owned(), ContactChange::Deleted, 4);
        model.contact_undo_withdrawn(5);
        assert!(model.snackbar().is_some());
        model.contact_undo_withdrawn(4);
        assert!(model.snackbar().is_none());
        assert_eq!(model.take_released().contacts, vec![4]);
    }

    // #433 F1: two changes of one contact in a row -- Remove photo, then
    // Delete -- release the first change's hold alone, and the second's
    // Undo names its own. Mutation: a release by the contact's id, which
    // let the facade side drop the newer hold.
    #[test]
    fn a_contacts_second_change_releases_the_first_hold_and_keeps_its_own() {
        use super::super::swipe::ContactChange;
        let mut model = UiModel::new();
        model.contact_changed("c1".to_owned(), ContactChange::PhotoRemoved, 7);
        model.contact_changed("c1".to_owned(), ContactChange::Deleted, 8);
        assert_eq!(model.take_released().contacts, vec![7], "the replaced one");
        let id = model.snackbar().expect("up").id;
        assert_eq!(
            model.undo(id),
            Some(Intent::UndoContact {
                contact_id: "c1".to_owned(),
                change: ContactChange::Deleted,
                hold: 8,
            })
        );
    }

    /// Contact-cards design section 5.2, "The photo": a chosen photo is
    /// being prepared, and Save then takes the facade side's own; an
    /// answer counts only for the last choice still being prepared; while
    /// a choice is prepared or found unusable, what the editor showed
    /// before it stays known (a prepared photo, a removal, or the saved
    /// card's); Remove is an unsaved removal. Mutations: an earlier
    /// choice's answer taken for a later one; what was shown before
    /// forgotten at a second choice; Save keeping the card's photo while
    /// one is prepared.
    #[test]
    fn a_chosen_photo_is_prepared_before_save_takes_it() {
        let photo = |n: u8| Photo {
            width: 2,
            height: 2,
            rgba: vec![n; 16],
        };
        let mut model = UiModel::new();
        assert_eq!(model.own_photo(), None);
        assert_eq!(model.own_photo_edit(), PhotoEdit::Keep, "nothing chosen");

        let first = model.own_photo_chosen();
        assert_eq!(model.own_photo(), Some(&OwnPhotoStep::Preparing));
        assert_eq!(model.own_photo_before(), None, "the saved card's, before");
        assert_eq!(model.own_photo_basis(), PhotoBasis::Card);
        assert_eq!(
            model.own_photo_edit(),
            PhotoEdit::Prepared,
            "Save waits for it"
        );
        model.own_photo_prepared(first, Some(photo(1)));
        assert_eq!(model.own_photo(), Some(&OwnPhotoStep::Prepared(photo(1))));

        // A second choice: P1 is what the editor showed before it, through
        // an earlier answer arriving late, and through an unusable one.
        let second = model.own_photo_chosen();
        assert_eq!(
            model.own_photo_before(),
            Some(&OwnPhotoStep::Prepared(photo(1)))
        );
        assert_eq!(
            model.own_photo_basis(),
            PhotoBasis::Prepared(first),
            "by its number"
        );
        model.own_photo_prepared(first, Some(photo(9)));
        assert_eq!(
            model.own_photo(),
            Some(&OwnPhotoStep::Preparing),
            "not this choice's"
        );
        let third = model.own_photo_chosen();
        assert_eq!(
            model.own_photo_before(),
            Some(&OwnPhotoStep::Prepared(photo(1))),
            "a choice replacing one being prepared keeps what was shown before"
        );
        model.own_photo_prepared(second, Some(photo(2)));
        assert_eq!(model.own_photo(), Some(&OwnPhotoStep::Preparing));
        model.own_photo_prepared(third, None);
        assert_eq!(model.own_photo(), Some(&OwnPhotoStep::Unusable));
        assert_eq!(
            model.own_photo_before(),
            Some(&OwnPhotoStep::Prepared(photo(1)))
        );
        assert_eq!(
            model.own_photo_edit(),
            PhotoEdit::Prepared,
            "the facade side keeps P1 for Save"
        );

        // Remove, then a choice: the removal is what was shown before.
        model.own_photo_removed();
        assert_eq!(model.own_photo_edit(), PhotoEdit::Remove);
        let fourth = model.own_photo_chosen();
        assert_eq!(model.own_photo_before(), Some(&OwnPhotoStep::Removed));
        assert_eq!(model.own_photo_basis(), PhotoBasis::Removed);
        model.own_photo_removed();
        model.own_photo_prepared(fourth, Some(photo(4)));
        assert_eq!(model.own_photo(), Some(&OwnPhotoStep::Removed), "dropped");

        let fifth = model.own_photo_chosen();
        model.own_photo_forgotten();
        model.own_photo_prepared(fifth, Some(photo(5)));
        assert_eq!(model.own_photo(), None, "a late answer changes nothing");
        assert_eq!(model.own_photo_before(), None);
    }

    /// Design 5.2: unsaved changes are judged against the saved card. A
    /// photo prepared or on its way is one; a removal is one only over a
    /// card with a photo; an unusable choice is one only if what the editor
    /// showed before it was. Mutation: a removal counted whatever the card
    /// holds.
    #[test]
    fn the_editors_photo_is_unsaved_only_when_it_differs_from_the_card() {
        let photo = Photo {
            width: 2,
            height: 2,
            rgba: vec![1; 16],
        };
        let identity = |has_photo: bool| IdentityView {
            endpoint: endpoint_id("human"),
            name: "Ada".to_owned(),
            given: "Ada".to_owned(),
            surname: None,
            has_photo,
            photo: has_photo.then(|| photo.clone()),
            key: OwnKey::Ready {
                fingerprint: "0123456789abcdef".to_owned(),
            },
            peer: None,
            person_saved: true,
        };
        let mut model = UiModel::new();
        model.identity_shown(identity(false));
        assert!(!model.own_photo_unsaved(), "nothing chosen");
        model.own_photo_removed();
        assert!(!model.own_photo_unsaved(), "no photo removed from no photo");
        let seq = model.own_photo_chosen();
        assert!(model.own_photo_unsaved(), "one on its way");
        model.own_photo_prepared(seq, None);
        assert!(!model.own_photo_unsaved(), "unusable over the card's none");
        let seq = model.own_photo_chosen();
        model.own_photo_prepared(seq, Some(photo.clone()));
        assert!(model.own_photo_unsaved(), "a prepared one");

        model.own_photo_forgotten();
        model.identity_shown(identity(true));
        model.own_photo_removed();
        assert!(model.own_photo_unsaved(), "the card's photo removed");
        let seq = model.own_photo_chosen();
        model.own_photo_prepared(seq, None);
        assert!(model.own_photo_unsaved(), "unusable over a removal");
    }

    fn two_by_two(n: u8) -> Photo {
        Photo {
            width: 2,
            height: 2,
            rgba: vec![n; 16],
        }
    }

    /// The line a model's Save left, else a panic naming the state.
    fn line(model: &UiModel) -> NotSavedLine {
        match model.own_save() {
            OwnSaveState::NotSaved(line) => line,
            other => panic!("no line above Save: {other:?}"),
        }
    }

    /// What the model announces since `before`, the number it last showed.
    fn said_since(model: &UiModel, before: u64) -> Option<UiText> {
        model
            .own_said()
            .filter(|said| said.seq > before)
            .map(|said| said.text)
    }

    fn said_seq(model: &UiModel) -> u64 {
        model.own_said().map_or(0, |said| said.seq)
    }

    /// Contact-cards design 5.2, "While Save runs": a Save runs until the
    /// facade side ends it, a second one asks nothing while it does, and
    /// its ending is the only thing that says saved: written, the photo is
    /// let go and the editor is saved; not written, the photo and the line
    /// stay. Every ending but the photo's names `CardNotSaved`, from no
    /// photo; an ending with no Save under way changes nothing.
    /// Mutations: `own_save_started` admitting a second Save; a store
    /// refusal leaving the photo forgotten; an ending applied while no
    /// Save runs.
    #[test]
    fn a_save_runs_until_its_ending_and_only_written_says_saved() {
        let mut model = UiModel::new();
        assert_eq!(model.own_save(), OwnSaveState::Idle);
        model.own_save_ended(OwnSaveEnd::Written);
        assert_eq!(model.own_save(), OwnSaveState::Idle, "no Save under way");

        let seq = model.own_photo_chosen();
        model.own_photo_prepared(seq, Some(two_by_two(1)));
        assert!(model.own_save_started());
        assert_eq!(model.own_save(), OwnSaveState::Saving);
        assert!(
            !model.own_save_started(),
            "a second activation does nothing"
        );
        model.own_save_ended(OwnSaveEnd::NotWritten);
        assert_eq!(
            line(&model),
            NotSavedLine {
                text: NotSavedText::NotSaved,
                from_photo: false,
            }
        );
        assert_eq!(line(&model).text.text(), UiText::CardNotSaved);
        assert_eq!(
            model.own_photo(),
            Some(&OwnPhotoStep::Prepared(two_by_two(1))),
            "the editor keeps its photo"
        );
        assert_eq!(model.own_photo_edit(), PhotoEdit::Prepared);

        assert!(model.own_save_started(), "Save is the way on");
        assert_eq!(model.own_save(), OwnSaveState::Saving, "the line goes");
        model.own_save_ended(OwnSaveEnd::Written);
        assert_eq!(model.own_save(), OwnSaveState::Saved);
        assert_eq!(model.own_photo(), None, "the choice is done");
        model.own_save_ended(OwnSaveEnd::NotWritten);
        assert_eq!(model.own_save(), OwnSaveState::Saved, "one ending each");

        model.own_photo_forgotten();
        assert_eq!(model.own_save(), OwnSaveState::Idle, "the editor let go");
        assert!(model.own_save_started());
        model.own_photo_forgotten();
        assert_eq!(
            model.own_save(),
            OwnSaveState::Saving,
            "a Save under way ends as the facade side tells it"
        );
    }

    /// Design 5.2, "A photo that cannot be used, found while Save waits
    /// for it": the photo step is an unusable choice's, the line is
    /// `CardNotSavedPhoto`, and it is announced in `PhotoUnusable`'s place;
    /// Save then saves the card without it. "A photo not ready within 30
    /// seconds": the photo is still being prepared, the line is
    /// `CardNotSavedPhotoSlow`, and nothing is announced. Mutations: the
    /// unusable ending leaving the step `Preparing`; the slow ending
    /// announcing; either marked not from the photo.
    #[test]
    fn a_save_the_photo_stopped_names_the_photo() {
        let mut model = UiModel::new();
        let seq = model.own_photo_chosen();
        assert!(model.own_save_started());
        let before = said_seq(&model);
        model.own_save_ended(OwnSaveEnd::PhotoUnusable);
        assert_eq!(
            line(&model),
            NotSavedLine {
                text: NotSavedText::Photo,
                from_photo: true,
            }
        );
        assert_eq!(line(&model).text.text(), UiText::CardNotSavedPhoto);
        assert_eq!(model.own_photo(), Some(&OwnPhotoStep::Unusable));
        assert_eq!(said_since(&model, before), Some(UiText::CardNotSavedPhoto));
        assert_eq!(
            model.own_photo_edit(),
            PhotoEdit::Prepared,
            "the facade side's fallback: the card without the new photo"
        );
        // An answer for that choice after the ending changes nothing.
        let before = said_seq(&model);
        model.own_photo_prepared(seq, None);
        assert_eq!(said_since(&model, before), None);

        let mut model = UiModel::new();
        model.own_photo_chosen();
        assert!(model.own_save_started());
        let before = said_seq(&model);
        model.own_save_ended(OwnSaveEnd::PhotoNotReady);
        assert_eq!(
            line(&model),
            NotSavedLine {
                text: NotSavedText::PhotoSlow,
                from_photo: true,
            }
        );
        assert_eq!(line(&model).text.text(), UiText::CardNotSavedPhotoSlow);
        assert_eq!(model.own_photo(), Some(&OwnPhotoStep::Preparing), "goes on");
        assert_eq!(said_since(&model, before), None, "focus presents it");
    }

    /// Design 5.2, "The line above Save": while it shows, a picture
    /// prepared, chosen or removed makes it `CardNotSaved`; a picture
    /// found unusable makes it `CardNotSavedPhoto` only when the photo
    /// stopped the Save that left it, so a line left by the store stays
    /// `CardNotSaved`. What is announced: `PhotoAdded` for a prepared
    /// picture, nothing for a choice or a removal, `PhotoUnusable` for an
    /// unusable one -- or `CardNotSavedPhoto` in its place when the line
    /// became that, never both. Acceptance 28 (a)'s second run, (d)'s
    /// second and third, (d2)'s first three. Mutations: `from_photo` not
    /// kept when a photo line becomes `CardNotSaved`; an unusable picture
    /// naming the photo whatever left the line; the line left as it was
    /// on a choice; `PhotoUnusable` announced beside `CardNotSavedPhoto`.
    #[test]
    fn the_line_above_save_follows_the_photo_and_nothing_is_read_twice() {
        let not_saved = |from_photo| NotSavedLine {
            text: NotSavedText::NotSaved,
            from_photo,
        };
        let photo_line = NotSavedLine {
            text: NotSavedText::Photo,
            from_photo: true,
        };
        // (a), second run: a line the store left, then an unusable picture.
        let mut model = UiModel::new();
        assert!(model.own_save_started());
        model.own_save_ended(OwnSaveEnd::NotWritten);
        let seq = model.own_photo_chosen();
        assert_eq!(line(&model), not_saved(false));
        let before = said_seq(&model);
        model.own_photo_prepared(seq, None);
        assert_eq!(line(&model), not_saved(false), "never names the photo");
        assert_eq!(said_since(&model, before), Some(UiText::PhotoUnusable));

        // (d), second run: another picture after the unusable one, then it
        // is prepared.
        let stopped_by_unusable = || {
            let mut model = UiModel::new();
            model.own_photo_chosen();
            assert!(model.own_save_started());
            model.own_save_ended(OwnSaveEnd::PhotoUnusable);
            model
        };
        let mut model = stopped_by_unusable();
        let before = said_seq(&model);
        let seq = model.own_photo_chosen();
        assert_eq!(line(&model), not_saved(true), "at once, at the choice");
        assert_eq!(said_since(&model, before), None);
        model.own_photo_prepared(seq, Some(two_by_two(2)));
        assert_eq!(line(&model), not_saved(true));
        assert_eq!(said_since(&model, before), Some(UiText::PhotoAdded));

        // (d), third run: the other picture is unusable too.
        let mut model = stopped_by_unusable();
        let seq = model.own_photo_chosen();
        let before = said_seq(&model);
        model.own_photo_prepared(seq, None);
        assert_eq!(line(&model), photo_line);
        assert_eq!(
            said_since(&model, before),
            Some(UiText::CardNotSavedPhoto),
            "in PhotoUnusable's place"
        );

        // (d2): the slow photo prepared, then removed, then unusable.
        let slow = || {
            let mut model = UiModel::new();
            let seq = model.own_photo_chosen();
            assert!(model.own_save_started());
            model.own_save_ended(OwnSaveEnd::PhotoNotReady);
            (model, seq)
        };
        let (mut model, seq) = slow();
        let before = said_seq(&model);
        model.own_photo_prepared(seq, Some(two_by_two(3)));
        assert_eq!(line(&model), not_saved(true));
        assert_eq!(said_since(&model, before), Some(UiText::PhotoAdded));
        let (mut model, _) = slow();
        let before = said_seq(&model);
        model.own_photo_removed();
        assert_eq!(line(&model), not_saved(true));
        assert_eq!(said_since(&model, before), None, "nothing announced");
        let (mut model, seq) = slow();
        let before = said_seq(&model);
        model.own_photo_prepared(seq, None);
        assert_eq!(line(&model), photo_line);
        assert_eq!(said_since(&model, before), Some(UiText::CardNotSavedPhoto));

        // A photo line that became `CardNotSaved` still names the photo
        // when a later picture is unusable.
        let (mut model, seq) = slow();
        model.own_photo_prepared(seq, Some(two_by_two(3)));
        let seq = model.own_photo_chosen();
        let before = said_seq(&model);
        model.own_photo_prepared(seq, None);
        assert_eq!(line(&model), photo_line);
        assert_eq!(said_since(&model, before), Some(UiText::CardNotSavedPhoto));

        // With no line, the photo step's own announcements.
        let mut model = UiModel::new();
        let seq = model.own_photo_chosen();
        let before = said_seq(&model);
        model.own_photo_prepared(seq, Some(two_by_two(4)));
        assert_eq!(said_since(&model, before), Some(UiText::PhotoAdded));
        let seq = model.own_photo_chosen();
        let before = said_seq(&model);
        model.own_photo_prepared(seq, None);
        assert_eq!(said_since(&model, before), Some(UiText::PhotoUnusable));
        assert_eq!(model.own_save(), OwnSaveState::Idle);
    }
}
