// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A row's actions as swipes and buttons, Hide, and the snackbar's Undo
//! (`design/2026-10-16-message-swipe.md`; `human-client-ui.md` §6).
//!
//! A swipe is a shortcut for a row button: both name a [`RowAction`], and
//! [`UiModel::intent_for`] answers it from what [`UiModel::actions`]
//! offers at that moment, so the swipe never decides legality itself and
//! a row whose state changed under the finger raises nothing (§8).
//!
//! Every action runs when it is committed. An Undo is the REVERSE action,
//! never a cancelled delay: if the app dies while a snackbar is up, the
//! message is as the snackbar said (§5). So nothing here waits for a
//! snackbar to close before raising an intent, and closing one raises
//! none -- it only lets go of what the Undo needed
//! ([`UiModel::take_released`]).

use interweave_human_core::RowId;
use interweave_transport_api::{EndpointId, TransportIdentity};

use super::{ConversationKey, Direction, Intent, ItemKey, Table, UiModel};
use crate::labels::UiText;

/// What a row's swipe or button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowAction {
    /// Keep a read message.
    Keep,
    /// Drop a read, unkept message from this session (Hide for now).
    Hide,
    /// Remove Keep from a kept message.
    Unkeep,
    /// Retry a pending message now.
    Retry,
    /// Cancel a pending message.
    Cancel,
}

/// Which action a row's swipe offers in each direction, named by the
/// direction of reading rather than the screen: `toward_end` is a swipe
/// toward the end of a line -- right in a left-to-right layout, left in a
/// right-to-left one, which the view mirrors (§3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SwipeOffer {
    /// Keep or Retry.
    pub toward_end: Option<RowAction>,
    /// Hide, Unkeep or Cancel.
    pub toward_start: Option<RowAction>,
}

/// What a snackbar confirms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    /// A message was kept.
    Kept,
    /// A message was hidden for this session.
    Hidden,
    /// Keep was removed.
    Unkept,
    /// A send was cancelled: in the words of the row's own cancelled
    /// label, since the cancelled attempt may have reached the receiver.
    Cancelled {
        /// Whether an attempt may have reached the remote.
        may_have_reached: bool,
        /// The post belongs to a channel's conversation, which has no
        /// single peer: the words name the channel (design §9).
        channel: bool,
    },
    /// A conversation was hidden from the list.
    ConversationHidden,
    /// Details' Copy put the conversation's whole identifier on the
    /// clipboard: a direct conversation's `PeerId`, or a channel's id.
    /// Shown only where the platform confirms nothing itself (#304 F11).
    IdentifierCopied {
        /// A channel's id rather than a `PeerId`.
        channel: bool,
    },
    /// Copy message source put a message's whole source on the clipboard
    /// (design/2026-11-04-long-message.md section 5.3).
    MessageCopied,
    /// A first Cancel was refused because too many Cancels are waiting for
    /// an answer: nothing was sent and the message is still waiting to be
    /// sent (design §8, "A first Cancel refused because too many are
    /// waiting"). It names no peer, so a channel's post says the same.
    CancelRefusedTooMany,
    /// A card's Accept created a contact (contact-cards design 5.4.2,
    /// cases N, D and P).
    ContactSaved,
    /// A card's Accept updated a contact (cases U and E).
    ContactUpdated,
    /// A card was declined (5.4.3).
    CardDeclined,
    /// A contact was deleted (contact-cards design section 6.3).
    ContactDeleted,
    /// A contact's photo was removed (section 6.3).
    PhotoRemoved,
    /// A route was removed from its contact (identities design section
    /// 10): its words name the contact, and the peer when `trusted`, as
    /// [`Snackbar::said`] holds them.
    RouteRemoved {
        /// Whether, as Remove ran, the trust list was read, held the
        /// route's `PeerId`, and no change of its trust was unfinished
        /// (`removes_snackbar_says_still_trusted_only_on_a_read_list_holding_the_peer_with_no_change_unfinished`).
        trusted: bool,
    },
    /// A route was moved to another contact (contact-cards design
    /// section 6.3): its words name that contact, as [`Snackbar::said`]
    /// holds them.
    RouteMoved,
    /// Move moved nothing, because what its confirmation said no longer
    /// held (identities design section 10): no Undo, since nothing moved.
    RouteNotMoved,
}

/// A contact's change whose snackbar offers an Undo (contact-cards
/// design section 6.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContactChange {
    /// The contact was deleted, with its routes.
    Deleted,
    /// Its photo was removed.
    PhotoRemoved,
    /// One of its routes was removed from it (identities design section
    /// 10); the route is [`UiModel::route_removed`]'s.
    RouteRemoved,
    /// One of its routes was moved to another contact (contact-cards
    /// design section 6.3), deleting it when the route was its last; the
    /// route is [`UiModel::route_moved`]'s.
    RouteMoved,
}

/// The one snackbar, while it is up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snackbar {
    /// Its identity, a mark of the process-wide sequence
    /// ([`crate::mark::next_mark`]): the view closes or undoes THIS one by
    /// it, so an answer to a snackbar already replaced, or to one of
    /// another model, does nothing
    /// (`another_models_snackbar_id_closes_nothing_of_a_fresh_model`).
    pub id: u64,
    /// What it confirms.
    pub confirms: Confirmation,
    /// Whether it offers Undo now. Never an Undo that would fail: with no
    /// content left to keep, or no cancelled record to restore, it has
    /// none (§8).
    pub undo: bool,
    /// The conversation it is shown in, or `None` on the conversation
    /// list (a conversation hide).
    pub conversation: Option<ConversationKey>,
    /// The card whose Accept or Decline it confirms, by its row.
    pub card: Option<RowId>,
    /// The contact whose change it confirms: such a snackbar is shown on
    /// the card pages, not in a conversation or on the list.
    pub contact: Option<String>,
    /// Its words, filled as the snackbar opened, for a confirmation that
    /// names what it acted on: a contact renamed or deleted while it shows
    /// does not change what it said. `None` for one whose words are its
    /// [`Confirmation`] alone.
    pub said: Option<crate::Said>,
}

/// Where focus goes after an action took a row away, brought it back or
/// changed its buttons (§7, §10): never to the top of the list, never lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusTarget {
    /// A message row's first control.
    Item(ItemKey),
    /// A conversation's row on the conversation list.
    Conversation(ConversationKey),
    /// A conversation's header title, once no row of it is left: never
    /// the composer, which would open the phone's keyboard unasked.
    Header(ConversationKey),
    /// The conversation list's heading, once no conversation is left on it.
    ConversationsHeading,
    /// A card's proposal, or the confirmation row its Accept left in its
    /// place, by the card's row: the row's first control.
    Proposal(RowId),
    /// A card's proposal's Accept, or Close where the card changes nothing:
    /// where an Undo of its answer sends focus (contact-cards design
    /// section 9's focus table).
    ProposalAccept(RowId),
    /// The Contacts list: its first row, else its empty text (the focus
    /// table's "contact deleted").
    Contacts,
    /// A contact's row on the Contacts list.
    Contact(String),
    /// A contact's page: its title.
    ContactPage(String),
    /// A contact's Remove photo, on its page.
    ContactRemovePhoto(String),
    /// A route row's Open conversation, on its contact's page.
    RouteOpen {
        /// The contact whose page shows the row.
        contact_id: String,
        /// The route's `PeerId`.
        peer: TransportIdentity,
        /// The route's `EndpointId`.
        endpoint: EndpointId,
    },
    /// A route row's menu button, on its contact's page.
    RouteMenu {
        /// The contact whose page shows the row.
        contact_id: String,
        /// The route's `PeerId`.
        peer: TransportIdentity,
        /// The route's `EndpointId`.
        endpoint: EndpointId,
    },
    /// The title of the card page shown, the contact page or the Contacts
    /// list: where a route's Undo withdrawn while focused, or refused,
    /// sends focus (identities design section 11, F16).
    CardsTitle,
}

/// What the view says once, through its polite live region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Announce {
    /// A snackbar opened: say what it confirms.
    Confirmed(Confirmation),
    /// An Undo brought the state back.
    Restored,
}

/// The latest outcome of a swipe, a button or an Undo, for the view to
/// act on once: each has a new `id`, a mark above every one before it of
/// any model ([`crate::mark::next_mark`]), and the view acts on an id
/// above the last it acted on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Its identity.
    pub id: u64,
    /// What to announce, if anything. A refusal by the store says nothing
    /// here: the existing storage notice and refusal announcement say it.
    /// A Cancel the client refused because too many wait says
    /// [`Confirmation::CancelRefusedTooMany`], whether or not it opened a
    /// snackbar.
    pub announce: Option<Announce>,
    /// Where focus goes, or `None` to leave it where it is.
    pub focus: Option<FocusTarget>,
    /// The row this outcome took away, or whose buttons it changed -- a
    /// Keep or Unkeep: `focus` is moved only if focus was inside that row
    /// (§7, §10), or, for a Keep or Unkeep, if the row's own button made
    /// it, which the view knows and the model does not. A touch that
    /// swiped a row leaves focus where it was, so the list does not jump.
    /// `None`: `focus` is moved wherever focus is.
    pub moves_from: Option<FocusTarget>,
}

/// A snackbar closed with no Undo taken -- its timeout, a swipe away, a
/// newer snackbar, leaving, an arrival (§7, §8, §10): where focus goes if
/// the closed snackbar's Undo held it, since that control is gone. The
/// view knows where focus was, and acts on an `id` above the last it acted
/// on, so once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoClosed {
    /// Its identity.
    pub id: u64,
    /// The conversation the snackbar was shown in, or `None` on the
    /// conversation list. Once the person has left it, focus goes to its
    /// row on the list instead of `focus` (§7).
    pub conversation: Option<ConversationKey>,
    /// The row the closed snackbar's action was about, if it is still
    /// shown, else where focus goes after its removal: the next row, the
    /// previous one, the header title, or on the list the next
    /// conversation, the previous one, the list's heading.
    pub focus: FocusTarget,
}

/// What a closed snackbar's Undo no longer needs, for the root to let go
/// of on the facade side ([`UiModel::take_released`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Released {
    /// The read copies held for Keep of messages now hidden: by the row
    /// whose release handed each over, as [`Intent::Keep`]'s `from`.
    pub copies: Vec<(Table, RowId)>,
    /// The cancelled pending records held for their Undo, by the rows the
    /// cancels ended: one per snackbar closed or replaced, however many
    /// that was since the last take.
    pub cancelled: Vec<RowId>,
    /// The cards held for the Undo of their Accept or Decline, by row.
    pub cards: Vec<RowId>,
    /// The contacts' deleted rows or removed photos held for an Undo, by
    /// the facade side's hold for each change.
    pub contacts: Vec<u64>,
}

impl Released {
    /// Whether there is nothing to let go of.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.copies.is_empty()
            && self.cancelled.is_empty()
            && self.cards.is_empty()
            && self.contacts.is_empty()
    }
}

/// What an open snackbar's Undo does.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Undo {
    /// Undo of Keep: Unkeep the row the Keep made.
    Unkeep { item: ItemKey, kept_row: RowId },
    /// Undo of Unkeep: the Keep `actions` offers on it then.
    Keep { item: ItemKey },
    /// Undo of Cancel: restore the record the facade side holds, if it
    /// holds one.
    Restore {
        item: ItemKey,
        row: RowId,
        restorable: bool,
    },
    /// Undo of Hide, of one message or of a conversation's.
    Unhide {
        items: Vec<ItemKey>,
        conversation: Option<ConversationKey>,
    },
    /// Undo of a card's Accept or Decline: the facade side holds the
    /// card and what the Accept changed.
    Card { row: RowId },
    /// Undo of a contact's delete or photo removal: the facade side holds
    /// what was removed.
    Contact {
        contact_id: String,
        change: ContactChange,
        hold: u64,
        /// The route a route's change acted on: where its Undo, done,
        /// sends focus (F15).
        route: Option<(TransportIdentity, EndpointId)>,
    },
    /// Nothing to take back: a copy changes nothing here.
    None,
}

impl Undo {
    /// The items the Undo needs held: not evicted while it is offered.
    fn items(&self) -> Vec<ItemKey> {
        match self {
            Self::Unkeep { item, .. } | Self::Keep { item } | Self::Restore { item, .. } => {
                vec![*item]
            }
            Self::Unhide { items, .. } => items.clone(),
            Self::Card { .. } | Self::Contact { .. } | Self::None => Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
struct Open {
    id: u64,
    confirms: Confirmation,
    conversation: Option<ConversationKey>,
    undo: Undo,
    /// Where the action sent focus: for a conversation hide, the hidden
    /// row's place on the list, which the list no longer holds.
    sent_focus: Option<Box<FocusTarget>>,
    /// Its words as they were filled when it opened ([`Snackbar::said`]).
    said: Option<crate::Said>,
    /// The contact a snackbar with no Undo is about, shown on the card
    /// pages as a contact's change is ([`Snackbar::contact`]).
    contact: Option<String>,
}

/// An Undo raised and not answered yet: its result restores the state
/// and is announced as such, never confirmed with a snackbar of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Awaiting {
    Unkept(ItemKey),
    Kept(ItemKey),
    Restored(ItemKey),
    /// The Undo of a card's answer.
    Card(RowId),
}

/// The swipe state the model holds.
#[derive(Debug, Default)]
pub(super) struct SwipeState {
    /// The mark of the last snackbar, outcome or closing made
    /// ([`crate::mark::next_mark`]): a Cancel stamps itself with it, and a
    /// snackbar opened later has a higher id.
    seq: u64,
    open: Option<Open>,
    awaiting: Option<Awaiting>,
    /// Items whose Keep is on its way: one entry per Keep issued, each gone
    /// at its answer or its refusal, so bounded by the Keeps in flight.
    keeping: std::collections::HashSet<ItemKey>,
    /// Cancels on their way, by the pending row each cancels, with the
    /// sequence number when it was issued: a snackbar with a later id was
    /// opened by an action taken after the Cancel, and the Cancel's answer
    /// never takes it away (§6). Each gone at its answer or its refusal,
    /// so bounded by the Cancels in flight.
    cancelling: std::collections::HashMap<RowId, u64>,
    outcome: Option<Outcome>,
    undo_closed: Option<UndoClosed>,
    released: Released,
    /// Where the answer a card Undo takes back sent focus: where a
    /// refused Undo sends it again.
    card_focus: Option<Box<FocusTarget>>,
    /// A contact's Undo raised and not answered yet, by its hold.
    contact_awaiting: Option<(String, ContactChange, u64)>,
    /// Where that Undo, done, sends focus when its change was a route's:
    /// the restored row's Open conversation (F15).
    // Boxed: a `FocusTarget` is 80 bytes, and the model is held by value
    // across the awaits of every root loop.
    contact_restore_focus: Option<Box<FocusTarget>>,
}

impl SwipeState {
    /// Whether `key` must stay held: an open snackbar's Undo needs it, or
    /// a Keep of it is on its way and its answer attaches a row the store
    /// holds -- so the session cap never evicts it (review of #289, round
    /// 3).
    pub(super) fn protects(&self, key: &ItemKey) -> bool {
        self.keeping.contains(key)
            || self
                .open
                .as_ref()
                .is_some_and(|o| o.undo.items().contains(key))
    }
}

impl UiModel {
    /// The actions a row offers as buttons, in order (§7): Keep and Hide
    /// on a read, unkept message, Unkeep on a kept one, Retry and Cancel
    /// on a pending one, none on anything else.
    #[must_use]
    pub fn row_actions(&self, key: ItemKey) -> Vec<RowAction> {
        let mut list: Vec<RowAction> = self
            .actions(key)
            .iter()
            .filter_map(|intent| match intent {
                Intent::Keep { .. } => Some(RowAction::Keep),
                Intent::Unkeep(_) => Some(RowAction::Unkeep),
                Intent::Retry(_) => Some(RowAction::Retry),
                Intent::Cancel(_) => Some(RowAction::Cancel),
                _ => None,
            })
            .collect();
        if self.hide_offered(key) {
            list.push(RowAction::Hide);
        }
        list
    }

    /// Which way the row may be swiped (§3): a direction exactly when its
    /// action is legal now. Keep and Retry toward the end, Hide, Unkeep
    /// and Cancel toward the start.
    #[must_use]
    pub fn swipe_offer(&self, key: ItemKey) -> SwipeOffer {
        let actions = self.row_actions(key);
        let has = |a| actions.contains(&a);
        SwipeOffer {
            toward_end: [RowAction::Keep, RowAction::Retry]
                .into_iter()
                .find(|a| has(*a)),
            toward_start: [RowAction::Hide, RowAction::Unkeep, RowAction::Cancel]
                .into_iter()
                .find(|a| has(*a)),
        }
    }

    /// The intent `action` on `key` raises NOW, or `None` if it is no
    /// longer legal: a swipe is re-checked at commit, and a row whose
    /// state changed under the finger springs back (§8).
    #[must_use]
    pub fn intent_for(&self, key: ItemKey, action: RowAction) -> Option<Intent> {
        if action == RowAction::Hide {
            return self.hide_offered(key).then_some(Intent::Hide(key));
        }
        self.actions(key).into_iter().find(|intent| {
            matches!(
                (action, intent),
                (RowAction::Keep, Intent::Keep { .. })
                    | (RowAction::Unkeep, Intent::Unkeep(_))
                    | (RowAction::Retry, Intent::Retry(_))
                    | (RowAction::Cancel, Intent::Cancel(_))
            )
        })
    }

    /// Hide is offered on every read, unkept received message, with or
    /// without the content Keep would need: hiding needs no copy (§3).
    fn hide_offered(&self, key: ItemKey) -> bool {
        // Not while a Keep is on its way: its answer attaches a row the
        // store holds, and the item must still be here to take it (review
        // F1 on #289, round 2).
        !self.swipe.keeping.contains(&key)
            && self.items.get(&key).is_some_and(|item| {
                !item.hidden && item.direction == Direction::Inbound && item.rows.is_empty()
            })
    }

    /// The root issued `intent`: a Keep is on its way to the store until it
    /// is answered ([`Self::kept`]) or refused ([`Self::intent_refused`]).
    pub fn keep_requested(&mut self, intent: &Intent) {
        if let Intent::Keep { item, .. } = intent {
            self.swipe.keeping.insert(*item);
        }
    }

    /// The root issued the Cancel of pending `row`: until it is answered
    /// ([`Self::cancelled`]) or refused ([`Self::intent_refused`]), the
    /// snackbar up now stays, with its Undo (§6).
    pub fn cancel_requested(&mut self, row: RowId) {
        // A second Cancel of the same row while the first waits keeps the
        // first's mark: the snackbars after it are still the newer ones.
        self.swipe.cancelling.entry(row).or_insert(self.swipe.seq);
    }

    /// Whether conversation `key` may be hidden from the list (§10): it
    /// shows something, and every message it shows is a read, unkept
    /// received one or a sent one the transport is done with. Nothing
    /// unread, kept or pending -- in the windowed mode, held or in the
    /// store.
    #[must_use]
    pub fn conversation_hide_offered(&self, key: &ConversationKey) -> bool {
        // §6: a channel the identity joined or the configuration names is
        // listed whether or not it holds a post, so a hide would do nothing.
        if let ConversationKey::Channel(channel) = key
            && self
                .channel_standing(channel)
                .is_some_and(|s| !s.listed_while_held())
        {
            return false;
        }
        // The windowed mode's summary counts the store's rows, held or not:
        // a conversation the store holds an unread or kept row of is not
        // one this hides, and the mark would hide those rows too.
        if let Some(windowed) = &self.windowed
            && (windowed.unread_of(key) > 0 || windowed.kept_of(key) > 0)
        {
            return false;
        }
        // The listed mode lists a held received card proposal's
        // conversation (`conversations`), so a hide would leave the row
        // where it was. The windowed mode needs no such check: its Hide
        // conversation always marks the summary hidden, and the proposal
        // loop of `conversations` only edits rows already listed, so a
        // held proposal, read or not, does not bring the row back
        // (`a_read_proposal_does_not_stop_a_windowed_conversation_being_hidden`).
        if self.windowed.is_none()
            && self.cards.held().any(|(p, _)| {
                *key == ConversationKey::Direct {
                    peer: p.peer.clone(),
                    endpoint: Some(p.endpoint.clone()),
                }
            })
        {
            return false;
        }
        let mut shown = self
            .items
            .values()
            .filter(|i| &i.conversation == key && !i.hidden)
            .peekable();
        shown.peek().is_some()
            && shown.all(|item| match &item.outbound {
                Some(status) => status.is_terminal(),
                None => item.rows.is_empty(),
            })
            // Nor while a Keep of one of them is on its way: its answer
            // attaches a row the store holds (review of #289, round 3).
            && !self
                .items
                .iter()
                .any(|(k, i)| &i.conversation == key && self.swipe.keeping.contains(k))
    }

    /// The intent hiding conversation `key` raises now, if it is offered.
    #[must_use]
    pub fn hide_conversation_intent(&self, key: &ConversationKey) -> Option<Intent> {
        self.conversation_hide_offered(key)
            .then(|| Intent::HideConversation(key.clone()))
    }

    // --- results -----------------------------------------------------------

    /// Hide `key` for the rest of the session: it leaves the list now and
    /// the session's memory once its snackbar closes. Writes nothing --
    /// its durable copy went when it was read (`human-client-ui.md` §6).
    pub fn hide(&mut self, key: ItemKey) {
        if !self.hide_offered(key) {
            return;
        }
        let Some(conversation) = self.items.get(&key).map(|i| i.conversation.clone()) else {
            return;
        };
        let focus = self.focus_after_leaving(&conversation, key);
        if let Some(item) = self.items.get_mut(&key) {
            item.hidden = true;
        }
        // The summary's newest row, if this was it, stays dismissed after
        // the snackbar drops the item (`Summaries::dismiss`).
        if let Some(windowed) = self.windowed.as_mut() {
            windowed.dismiss(&conversation, key);
        }
        // The last shown message of a conversation the store holds nothing
        // unread or kept of takes the conversation off the list with it, as
        // in a model that lists only what it holds; the summary would
        // otherwise go on listing it. A received card proposal the model
        // holds, read or not, is a row of the conversation the app can show
        // and keeps it listed (start-window §3), so it is something left.
        let proposal_left = self.cards.held().any(|(p, _)| {
            conversation
                == ConversationKey::Direct {
                    peer: p.peer.clone(),
                    endpoint: Some(p.endpoint.clone()),
                }
        });
        let nothing_left = !proposal_left
            && !self
                .items
                .values()
                .any(|i| i.conversation == conversation && !i.hidden);
        if nothing_left
            && let Some(windowed) = self.windowed.as_mut()
            && windowed.unread_of(&conversation) == 0
            && windowed.kept_of(&conversation) == 0
        {
            windowed.hide(&conversation);
        }
        self.open(
            Confirmation::Hidden,
            Some(conversation),
            Undo::Unhide {
                items: vec![key],
                conversation: None,
            },
            focus,
            Some(FocusTarget::Item(key)),
        );
    }

    /// Hide conversation `key` from the list, every message in it as
    /// [`Self::hide`] hides one (§10). In the windowed mode the list also
    /// takes it from the summaries, which outlive the messages held, until
    /// a new message, an Undo or a re-base showing it anew lists it again.
    pub fn hide_conversation(&mut self, key: &ConversationKey) {
        if !self.conversation_hide_offered(key) {
            return;
        }
        let list = self.conversations();
        let at = list.iter().position(|c| &c.key == key);
        let focus = at
            .and_then(|i| {
                list.get(i + 1)
                    .or_else(|| i.checked_sub(1).and_then(|p| list.get(p)))
            })
            .map_or(FocusTarget::ConversationsHeading, |c| {
                FocusTarget::Conversation(c.key.clone())
            });
        let items: Vec<ItemKey> = self
            .items
            .iter()
            .filter(|(_, i)| &i.conversation == key && !i.hidden)
            .map(|(k, _)| *k)
            .collect();
        for k in &items {
            if let Some(item) = self.items.get_mut(k) {
                item.hidden = true;
            }
        }
        // The summaries list the conversation whether or not any row of it
        // is held, and outlive the snackbar's items.
        if let Some(windowed) = self.windowed.as_mut() {
            windowed.hide(key);
        }
        self.open(
            Confirmation::ConversationHidden,
            None,
            Undo::Unhide {
                items,
                conversation: Some(key.clone()),
            },
            Some(focus),
            Some(FocusTarget::Conversation(key.clone())),
        );
    }

    /// The facade cancelled pending `row` as the person asked: the row
    /// leaves the list, and `restorable` says whether the facade side
    /// holds the record an Undo would restore (§8).
    ///
    /// A snackbar opened after this Cancel was issued -- the person acted
    /// again while it waited -- stays if it offers an Undo or a channel's
    /// Try again: the cancel is then only announced, and offers no Undo of
    /// its own (§6). One with no
    /// action, as the refusal of a later Cancel for too many waiting, is
    /// replaced by this Cancel's snackbar and its Undo, since it holds no
    /// way back to keep (§8,
    /// `a_cancels_success_replaces_a_newer_snackbar_without_an_action`,
    /// `a_cancels_success_leaves_a_newer_leave_failed_snackbar_its_try_again`).
    pub fn cancelled(&mut self, row: RowId, restorable: bool) {
        let issued = self.swipe.cancelling.remove(&row);
        // An own card row's Cancelled no person asked for (the root marks
        // each Cancel it issues, `cancel_requested`), with no record kept:
        // a replacement's step 3 withdrew it
        // (design/2026-10-24-identity-key.md §5.3). It shows no snackbar of
        // its own, and the open Cancel snackbar of an own card row closes,
        // since the step let go of what its Undo would restore
        // (`a_withdrawn_card_row_closes_a_card_rows_cancel_snackbar`).
        let card_row = self
            .items
            .values()
            .any(|i| i.last_pending == Some(row) && i.card.is_some());
        if issued.is_none() && !restorable && card_row {
            self.withdrawn(row);
            return;
        }
        // The terminal update released the row, so it is found by the
        // pending row it last held: its first, or the one a restore gave it.
        let key = self
            .items
            .iter()
            .find(|(_, i)| i.last_pending == Some(row))
            .map(|(k, _)| *k);
        let Some(key) = key else {
            // No item to show a snackbar for: no Undo can be offered, so
            // the record the facade side holds for one is let go now.
            if restorable {
                self.swipe.released.cancelled.push(row);
            }
            return;
        };
        let Some((conversation, may_have_reached)) = self.items.get(&key).map(|i| {
            (
                i.conversation.clone(),
                matches!(
                    i.outbound,
                    Some(interweave_human_client_api::OutboundStatus::Cancelled {
                        may_have_reached: true
                    })
                ),
            )
        }) else {
            return;
        };
        let focus = self.focus_after_leaving(&conversation, key);
        if let Some(item) = self.items.get_mut(&key) {
            item.hidden = true;
        }
        let confirms = Confirmation::Cancelled {
            may_have_reached,
            channel: matches!(conversation, ConversationKey::Channel { .. }),
        };
        // A channel's snackbar draws its id from the same marks, so its
        // Try again is newer by the same test (§6,
        // `a_cancels_success_leaves_a_newer_leave_failed_snackbar_its_try_again`).
        let newer_up = issued.is_some_and(|at| {
            self.swipe
                .open
                .as_ref()
                .is_some_and(|o| o.id > at && self.undo_offered(&o.undo))
                || self
                    .channels
                    .snack()
                    .is_some_and(|s| s.id > at && s.try_again)
        });
        if newer_up {
            // No snackbar, so no Undo: what an Undo would have needed goes
            // now, as when a snackbar closes.
            self.drop_items(&[key]);
            if restorable {
                self.swipe.released.cancelled.push(row);
            }
            self.set_outcome(
                Some(Announce::Confirmed(confirms)),
                focus,
                Some(FocusTarget::Item(key)),
            );
            return;
        }
        self.open(
            confirms,
            Some(conversation),
            Undo::Restore {
                item: key,
                row,
                restorable,
            },
            focus,
            Some(FocusTarget::Item(key)),
        );
    }

    /// Pending `row` was withdrawn with no Undo: its item leaves the list,
    /// focus inside it moving as a Cancel's does -- to the next message,
    /// else the one before, else the header, never lost
    /// (`a_withdrawn_card_row_moves_focus_that_was_in_it`) -- and an open
    /// Cancel snackbar of an own card row closes with its Undo.
    fn withdrawn(&mut self, row: RowId) {
        if let Some((key, conversation)) = self
            .items
            .iter()
            .find(|(_, i)| i.last_pending == Some(row))
            .map(|(k, i)| (*k, i.conversation.clone()))
        {
            let focus = self.focus_after_leaving(&conversation, key);
            self.drop_items(&[key]);
            self.set_outcome(None, focus, Some(FocusTarget::Item(key)));
        }
        self.card_undos_withdrawn();
    }

    /// The facade side let go of every own card row's Undo -- a
    /// replacement's step 3 (identity-key §5.3), whether or not it then
    /// withdrew a row: an open Cancel snackbar of an own card row closes
    /// with its Undo, which would restore nothing now
    /// (`a_card_rows_undo_let_go_closes_its_snackbar`).
    pub fn card_undos_withdrawn(&mut self) {
        let closes = self.swipe.open.as_ref().is_some_and(|o| match &o.undo {
            Undo::Restore { item, .. } => self.items.get(item).is_some_and(|i| i.card.is_some()),
            _ => false,
        });
        if closes && let Some(open) = self.swipe.open.take() {
            self.closed_under(&open);
            self.finish(open);
        }
    }

    /// A Keep of `key` was answered: it is no longer on its way, whether or
    /// not the item is still held.
    pub(super) fn keep_answered(&mut self, key: ItemKey) {
        self.swipe.keeping.remove(&key);
    }

    /// The root kept `key` as `kept_row`: confirmed with a snackbar, or,
    /// when it was an Undo of Unkeep, announced as restored.
    pub(super) fn swipe_kept(&mut self, key: ItemKey, kept_row: RowId) {
        if self.swipe.awaiting == Some(Awaiting::Kept(key)) {
            self.swipe.awaiting = None;
            self.set_outcome(Some(Announce::Restored), Some(FocusTarget::Item(key)), None);
            return;
        }
        let conversation = self.items.get(&key).map(|i| i.conversation.clone());
        // The row's buttons change, so a pressed one is gone: focus goes
        // to the row's first control (§7).
        self.open(
            Confirmation::Kept,
            conversation,
            Undo::Unkeep {
                item: key,
                kept_row,
            },
            Some(FocusTarget::Item(key)),
            Some(FocusTarget::Item(key)),
        );
    }

    /// The root removed Keep from `key`'s kept row.
    pub(super) fn swipe_unkept(&mut self, key: ItemKey) {
        if self.swipe.awaiting == Some(Awaiting::Unkept(key)) {
            self.swipe.awaiting = None;
            self.set_outcome(Some(Announce::Restored), Some(FocusTarget::Item(key)), None);
            return;
        }
        let conversation = self.items.get(&key).map(|i| i.conversation.clone());
        // The row's buttons change, so a pressed one is gone: focus goes
        // to the row's first control (§7).
        self.open(
            Confirmation::Unkept,
            conversation,
            Undo::Keep { item: key },
            Some(FocusTarget::Item(key)),
            Some(FocusTarget::Item(key)),
        );
    }

    /// The facade side restored the record cancelled as `cancelled` as the
    /// pending row `row`: the message is back in its place, pending, under
    /// the key it was first shown with.
    pub fn restored(&mut self, cancelled: RowId, row: RowId) {
        let Some(Awaiting::Restored(key)) = self.swipe.awaiting else {
            return;
        };
        if self.items.get(&key).and_then(|i| i.last_pending) != Some(cancelled) {
            return;
        }
        self.swipe.awaiting = None;
        if let Some(item) = self.items.get_mut(&key) {
            item.hidden = false;
            item.last_pending = Some(row);
            item.rows.push((Table::Pending, row));
            item.outbound = Some(interweave_human_client_api::OutboundStatus::Sending {
                attempts: 0,
                next_retry_at: None,
                last_problem: None,
            });
        }
        self.by_row.insert((Table::Pending, row), key);
        if self.ephemeral_set.remove(&key) {
            self.ephemeral.retain(|k| *k != key);
        }
        // A status the facade reported before this answer arrived.
        if let Some(update) = self.held.remove(&row) {
            self.held_order.retain(|r| *r != row);
            self.apply(update);
        }
        self.set_outcome(Some(Announce::Restored), Some(FocusTarget::Item(key)), None);
    }

    /// An intent was refused (storage degraded or full, or nothing left
    /// to act on). If it was an Undo, the snackbar is already closed and
    /// focus goes where the action itself sent it (§7): a refused Undo of
    /// Cancel to the next row, as the cancel did -- the message stays
    /// cancelled, and its record is let go -- and a refused Undo of
    /// Unkeep or Keep to that row, still in place.
    ///
    /// Any other refusal is an outcome with nothing to say and nowhere to
    /// move focus: a row a swipe slid out for it -- a Cancel the store
    /// refused -- springs back on it, and focus stays (§8).
    pub fn intent_refused(&mut self, intent: &Intent) {
        if let Intent::UndoContact {
            contact_id,
            change,
            hold,
        } = intent
            && self.swipe.contact_awaiting.as_ref() == Some(&(contact_id.clone(), *change, *hold))
        {
            // The change stands, as the snackbar said; what its Undo
            // needed is let go, and focus goes where the change sent it.
            self.swipe.contact_awaiting = None;
            self.swipe.contact_restore_focus = None;
            self.swipe.released.contacts.push(*hold);
            // A refused Undo of Delete contact is F16's, the title of the
            // page shown, and not the list's first row a delete sent focus
            // to: the page shown may be a contact page (contact-cards
            // section 9, "Undo of Delete contact").
            let focus = match change {
                ContactChange::Deleted => FocusTarget::CardsTitle,
                _ => contact_closed_focus(contact_id, *change),
            };
            self.set_outcome(None, Some(focus), None);
            return;
        }
        // A Remove from this contact the store refused changed nothing and
        // opened no snackbar: focus as F33 gives it (identities design
        // section 10, ux-designer's 0c787f2d4).
        // A Move the store refused is the same (section 10, "A Move or a
        // Remove from this contact that the store refuses"): nothing
        // changed, no snackbar, not even `MoveRouteNotMoved`.
        if let Intent::DeleteRoute {
            contact_id,
            peer,
            endpoint,
        }
        | Intent::MoveRoute {
            source: contact_id,
            peer,
            endpoint,
            ..
        } = intent
        {
            // Move's confirmation closes (section 10).
            self.move_answered(contact_id, peer, endpoint);
            let focus = self.route_unchanged_focus(contact_id, peer, endpoint);
            self.set_outcome(None, Some(focus), None);
            return;
        }
        match intent {
            Intent::Keep { item, .. } => {
                self.swipe.keeping.remove(item);
            }
            Intent::Cancel(row) => {
                self.swipe.cancelling.remove(row);
            }
            _ => {}
        }
        let Some(awaiting) = self.swipe.awaiting else {
            self.set_outcome(None, None, None);
            return;
        };
        let matches = match (awaiting, intent) {
            (Awaiting::Kept(key), Intent::Keep { item, .. }) => key == *item,
            (Awaiting::Unkept(key), Intent::Unkeep(row)) => self
                .items
                .get(&key)
                .is_some_and(|i| i.rows.contains(&(Table::Kept, *row))),
            (Awaiting::Restored(_), Intent::Restore(_)) => true,
            (Awaiting::Card(awaited), Intent::UndoCard(row)) => awaited == *row,
            _ => false,
        };
        if !matches {
            self.set_outcome(None, None, None);
            return;
        }
        self.swipe.awaiting = None;
        match awaiting {
            Awaiting::Kept(key) | Awaiting::Unkept(key) => {
                self.set_outcome(None, Some(FocusTarget::Item(key)), None);
            }
            Awaiting::Restored(key) => {
                let focus = self
                    .items
                    .get(&key)
                    .map(|i| i.conversation.clone())
                    .and_then(|c| self.focus_after_leaving(&c, key));
                self.drop_items(&[key]);
                if let Intent::Restore(row) = intent {
                    self.swipe.released.cancelled.push(*row);
                }
                self.set_outcome(None, focus, None);
            }
            Awaiting::Card(row) => {
                // The answer stands, as the snackbar said; what its Undo
                // needed is let go. For a Decline that is the card itself:
                // the Undo press itself closed the snackbar (`undo` takes
                // `swipe.open`; message-swipe §7), the refusal only lets the
                // card go, and a declined card whose Undo window has closed does not
                // come back -- the peer can send it again (contact-cards
                // §5.4.3; cards.rs `a_refused_undo_of_a_decline_lets_the_card_go`).
                self.swipe.released.cards.push(row);
                let focus = self.swipe.card_focus.take().map(|focus| *focus);
                self.set_outcome(None, focus, None);
            }
        }
    }

    // --- the snackbar -------------------------------------------------------

    /// The snackbar, if one is up.
    #[must_use]
    pub fn snackbar(&self) -> Option<Snackbar> {
        let open = self.swipe.open.as_ref()?;
        Some(Snackbar {
            id: open.id,
            confirms: open.confirms,
            undo: self.undo_offered(&open.undo),
            conversation: open.conversation.clone(),
            card: match open.undo {
                Undo::Card { row } => Some(row),
                _ => None,
            },
            contact: match &open.undo {
                Undo::Contact { contact_id, .. } => Some(contact_id.clone()),
                _ => open.contact.clone(),
            },
            said: open.said.clone(),
        })
    }

    fn undo_offered(&self, undo: &Undo) -> bool {
        match undo {
            Undo::Unkeep { item, kept_row } => self
                .items
                .get(item)
                .is_some_and(|i| i.rows.contains(&(Table::Kept, *kept_row))),
            Undo::Keep { item } => self.intent_for(*item, RowAction::Keep).is_some(),
            Undo::Restore {
                item, restorable, ..
            } => *restorable && self.items.contains_key(item),
            Undo::Unhide { items, .. } => items.iter().any(|k| self.items.contains_key(k)),
            // The facade side holds it until this snackbar closes; one it
            // no longer holds answers the Undo with a refusal.
            Undo::Card { .. } | Undo::Contact { .. } => true,
            Undo::None => false,
        }
    }

    /// The person pressed the Undo of snackbar `id`. The snackbar closes,
    /// and the reverse action is raised for the root to carry out -- or,
    /// for a Hide, done here, since a Hide wrote nothing. `None` when the
    /// snackbar is gone, replaced, or offers no Undo now.
    pub fn undo(&mut self, id: u64) -> Option<Intent> {
        if self.swipe.open.as_ref().map(|o| o.id) != Some(id) {
            return None;
        }
        let open = self.swipe.open.take()?;
        if !self.undo_offered(&open.undo) {
            self.closed_under(&open);
            self.finish(open);
            return None;
        }
        match open.undo {
            Undo::Unkeep { item, kept_row } => {
                self.swipe.awaiting = Some(Awaiting::Unkept(item));
                Some(Intent::Unkeep(kept_row))
            }
            Undo::Keep { item } => {
                self.swipe.awaiting = Some(Awaiting::Kept(item));
                self.intent_for(item, RowAction::Keep)
            }
            Undo::Restore { item, row, .. } => {
                self.swipe.awaiting = Some(Awaiting::Restored(item));
                Some(Intent::Restore(row))
            }
            Undo::Unhide {
                items,
                conversation,
            } => {
                self.unhide_all(&items, conversation.as_ref());
                let focus = match conversation {
                    Some(c) => Some(FocusTarget::Conversation(c)),
                    None => items.first().map(|k| FocusTarget::Item(*k)),
                };
                self.set_outcome(Some(Announce::Restored), focus, None);
                None
            }
            Undo::Card { row } => {
                self.swipe.awaiting = Some(Awaiting::Card(row));
                self.swipe.card_focus = open.sent_focus;
                Some(Intent::UndoCard(row))
            }
            Undo::Contact {
                contact_id,
                change,
                hold,
                route,
            } => {
                self.swipe.contact_awaiting = Some((contact_id.clone(), change, hold));
                self.swipe.contact_restore_focus = route.map(|(peer, endpoint)| {
                    Box::new(FocusTarget::RouteOpen {
                        contact_id: contact_id.clone(),
                        peer,
                        endpoint,
                    })
                });
                Some(Intent::UndoContact {
                    contact_id,
                    change,
                    hold,
                })
            }
            Undo::None => None,
        }
    }

    /// Snackbar `id` closed -- its timeout, a swipe away, leaving the
    /// conversation, the app leaving the foreground -- with no Undo. The
    /// action already happened; only what its Undo needed is let go.
    pub fn snackbar_closed(&mut self, id: u64) {
        if self.swipe.open.as_ref().map(|o| o.id) == Some(id)
            && let Some(open) = self.swipe.open.take()
        {
            self.closed_under(&open);
            self.finish(open);
        }
    }

    /// The latest outcome, for the view to act on once by its id.
    #[must_use]
    pub const fn outcome(&self) -> Option<&Outcome> {
        self.swipe.outcome.as_ref()
    }

    /// The latest snackbar closed with no Undo taken, for the view to act
    /// on once by its id: where focus goes if that Undo held it.
    #[must_use]
    pub const fn undo_closed(&self) -> Option<&UndoClosed> {
        self.swipe.undo_closed.as_ref()
    }

    /// Details' Copy put the identifier of `conversation` on the clipboard,
    /// on a platform that confirms nothing itself: the one snackbar says
    /// so, with no Undo. Focus is the view's: back on the overflow button.
    pub fn identifier_copied(&mut self, conversation: ConversationKey) {
        let channel = matches!(conversation, ConversationKey::Channel(_));
        self.open(
            Confirmation::IdentifierCopied { channel },
            Some(conversation),
            Undo::None,
            None,
            None,
        );
    }

    /// Copy message source put a message of `conversation` on the
    /// clipboard, on a platform that confirms nothing itself: the one
    /// snackbar says so, with no Undo -- a copy changes nothing to undo
    /// (design/2026-11-04-long-message.md section 5.3).
    pub fn message_copied(&mut self, conversation: ConversationKey) {
        self.open(
            Confirmation::MessageCopied,
            Some(conversation),
            Undo::None,
            None,
            None,
        );
    }

    /// The root refused a first Cancel of pending `row` because too many
    /// Cancels already wait for an answer (design §8): nothing was sent,
    /// and the person is told, with no action and the same words announced.
    ///
    /// A snackbar that offers an action -- an Undo, or a channel's Try
    /// again -- stays with it and the refusal is only announced: a refusal
    /// never takes an earlier action's way back (§6). One without an
    /// action, which includes an Undo-less "Sending canceled", is
    /// replaced. Each refusal is an outcome of its own, so each is
    /// announced, and a refusal snackbar still up is replaced by a new one
    /// with its time from the start. Focus never moves.
    pub fn cancel_refused_too_many(&mut self, row: RowId) {
        let says = Some(Announce::Confirmed(Confirmation::CancelRefusedTooMany));
        let undo_up = self
            .swipe
            .open
            .as_ref()
            .is_some_and(|o| self.undo_offered(&o.undo));
        let channel_action_up = self.channels.snack().is_some_and(|s| s.try_again);
        if undo_up || channel_action_up {
            self.set_outcome(says, None, None);
            return;
        }
        // The row's own conversation, as the snackbar of its Cancel would
        // have named it; a row no item holds is shown wherever the person is.
        let conversation = self
            .items
            .values()
            .find(|i| i.last_pending == Some(row))
            .map(|i| i.conversation.clone());
        self.open(
            Confirmation::CancelRefusedTooMany,
            conversation,
            Undo::None,
            None,
            None,
        );
    }

    /// What closed snackbars no longer need, for the root to let go of.
    pub fn take_released(&mut self) -> Released {
        std::mem::take(&mut self.swipe.released)
    }

    // --- cards ---------------------------------------------------------------

    /// Open the snackbar of a card's answer, its Undo the card's. An
    /// unannounced one says nothing through the live region: Accept's,
    /// whose confirmation row, focused, already says it (contact-cards
    /// design section 8, ux-designer's #416).
    pub(super) fn open_card_snackbar(
        &mut self,
        confirms: Confirmation,
        conversation: ConversationKey,
        row: RowId,
        focus: Option<FocusTarget>,
        announced: bool,
    ) {
        self.open(
            confirms,
            Some(conversation),
            Undo::Card { row },
            focus,
            Some(FocusTarget::Proposal(row)),
        );
        if !announced && let Some(outcome) = self.swipe.outcome.as_mut() {
            outcome.announce = None;
        }
    }

    /// Close the open snackbar if its Undo is a card's: the facade side
    /// holds one card answer, and every answer replaces it, so an answer
    /// that opens no snackbar of its own -- case S's Close, a proposal
    /// the model let go -- leaves no Undo the facade can no longer carry
    /// out (#414 F1).
    pub(super) fn close_card_snackbar(&mut self) {
        let card = self
            .swipe
            .open
            .as_ref()
            .is_some_and(|o| matches!(o.undo, Undo::Card { .. }));
        if card && let Some(open) = self.swipe.open.take() {
            self.closed_under(&open);
            self.finish(open);
        }
    }

    /// Let go of what the facade side holds for the Undo of `row`'s answer.
    pub(super) fn swipe_release_card(&mut self, row: RowId) {
        self.swipe.released.cards.push(row);
    }

    /// An outcome of a card's answer that opens no snackbar.
    pub(super) fn card_outcome(&mut self, announce: Option<Announce>, focus: Option<FocusTarget>) {
        self.set_outcome(announce, focus, None);
    }

    /// The Undo of `row`'s answer was carried out and its proposal could
    /// not return: announced as done, focus on `focus`, or where the
    /// answer sent it.
    pub(super) fn card_undone_without_row(&mut self, row: RowId, focus: Option<FocusTarget>) {
        if self.swipe.awaiting != Some(Awaiting::Card(row)) {
            return;
        }
        self.swipe.awaiting = None;
        let sent = self.swipe.card_focus.take().map(|focus| *focus);
        self.set_outcome(Some(Announce::Restored), focus.or(sent), None);
    }

    /// The Undo of `row`'s answer was carried out: announced as restored,
    /// focus on the proposal. A restore the model did not ask for -- none
    /// awaited -- is shown and says nothing.
    pub(super) fn card_undone(&mut self, row: RowId) {
        if self.swipe.awaiting != Some(Awaiting::Card(row)) {
            return;
        }
        self.swipe.awaiting = None;
        self.swipe.card_focus = None;
        self.set_outcome(
            Some(Announce::Restored),
            Some(FocusTarget::ProposalAccept(row)),
            None,
        );
    }

    // --- contacts -------------------------------------------------------------

    /// A contact's change was written: its snackbar opens on the card
    /// pages, with the Undo the facade side holds what for (contact-cards
    /// design section 6.3). Announced, as section 8 says. Focus is the
    /// view's: a delete closes the page to the list.
    /// A route's removal is [`UiModel::route_removed`], which knows the
    /// route; here it opens the plain snackbar with no route to focus.
    pub fn contact_changed(&mut self, contact_id: String, change: ContactChange, hold: u64) {
        let confirms = match change {
            ContactChange::Deleted => Confirmation::ContactDeleted,
            ContactChange::PhotoRemoved => Confirmation::PhotoRemoved,
            ContactChange::RouteRemoved => Confirmation::RouteRemoved { trusted: false },
            ContactChange::RouteMoved => Confirmation::RouteMoved,
        };
        self.open(
            confirms,
            None,
            Undo::Contact {
                contact_id,
                change,
                hold,
                route: None,
            },
            None,
            None,
        );
    }

    /// A route was removed from its contact (identities design section
    /// 10), held for its Undo as `hold`: its snackbar opens on the card
    /// pages, saying the peer is still trusted only when, as Remove ran,
    /// the trust list was read, held the `PeerId`, and no change of its
    /// trust was unfinished ([`UiModel::still_trusted`]); else the plain
    /// `ConfirmRouteRemoved`, which says nothing of trust. Its words are
    /// filled now. Focus goes to the next route row's Open conversation,
    /// else the previous one's (F14): the contact always keeps one. Call
    /// it before the contacts are read again, while the model still
    /// holds the route's row in its place.
    pub fn route_removed(
        &mut self,
        contact_id: String,
        peer: TransportIdentity,
        endpoint: EndpointId,
        hold: u64,
    ) {
        let trusted = self.still_trusted(&peer);
        let contact = self.contact(&contact_id);
        let name = contact.map_or_else(String::new, |c| crate::labels::isolated(&c.name));
        let text = match (
            trusted,
            self.identities
                .naming_front(UiText::ConfirmRouteRemovedTrustedAs),
        ) {
            (true, Some(said)) => said,
            (true, None) => crate::Said::of(UiText::ConfirmRouteRemovedTrusted),
            (false, _) => crate::Said::of(UiText::ConfirmRouteRemoved),
        };
        let said = if trusted {
            text.with("peer", crate::labels::short_peer(peer.as_str()))
        } else {
            text
        }
        .with("contact", name);
        let focus = contact.and_then(|c| {
            let at = c
                .routes
                .iter()
                .position(|r| r.peer == peer && r.endpoint == endpoint)?;
            let next = c
                .routes
                .get(at + 1)
                .or_else(|| at.checked_sub(1).and_then(|i| c.routes.get(i)))?;
            Some(FocusTarget::RouteOpen {
                contact_id: contact_id.clone(),
                peer: next.peer.clone(),
                endpoint: next.endpoint.clone(),
            })
        });
        self.open(
            Confirmation::RouteRemoved { trusted },
            None,
            Undo::Contact {
                contact_id,
                change: ContactChange::RouteRemoved,
                hold,
                route: Some((peer, endpoint)),
            },
            focus,
            None,
        );
        if let Some(open) = self.swipe.open.as_mut() {
            open.said = Some(said);
        }
    }

    /// A route was moved from the contact `source` to `target`
    /// (contact-cards design section 6.3), held for its Undo as `hold`:
    /// `ConfirmRouteMoved` opens on the card pages, naming `target` as it
    /// is named now, with Undo. Focus goes to the target's page title
    /// (identities design section 11, F20), which the view opens; the
    /// Undo, done, sends it to the moved route's row on the source's page
    /// (contact-cards design section 9).
    pub fn route_moved(
        &mut self,
        source: String,
        target: &str,
        peer: TransportIdentity,
        endpoint: EndpointId,
        hold: u64,
    ) {
        self.move_answered(&source, &peer, &endpoint);
        let other = self
            .contact(target)
            .map_or_else(String::new, |c| crate::labels::isolated(&c.name));
        let said = crate::Said::of(UiText::ConfirmRouteMoved).with("other", other);
        self.open(
            Confirmation::RouteMoved,
            None,
            Undo::Contact {
                contact_id: source,
                change: ContactChange::RouteMoved,
                hold,
                route: Some((peer, endpoint)),
            },
            Some(FocusTarget::ContactPage(target.to_owned())),
            None,
        );
        if let Some(open) = self.swipe.open.as_mut() {
            open.said = Some(said);
        }
    }

    /// Move moved nothing: what its confirmation said no longer held when
    /// it was pressed (identities design section 10). `MoveRouteNotMoved`
    /// opens on the card pages with no Undo, since nothing moved, and is
    /// announced; focus goes as F33 gives it, judged on the contacts as
    /// they are now, so call it after they are read again
    /// (`a_move_not_moved_shows_its_snackbar_on_the_card_pages_with_no_undo`).
    pub fn route_not_moved(
        &mut self,
        source: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) {
        // Its confirmation closes first (section 10).
        self.move_answered(source, peer, endpoint);
        let focus = self.route_unchanged_focus(source, peer, endpoint);
        self.open(
            Confirmation::RouteNotMoved,
            None,
            Undo::None,
            Some(focus),
            None,
        );
        if let Some(open) = self.swipe.open.as_mut() {
            open.contact = Some(source.to_owned());
        }
    }

    /// The facade side let go of the Undo it held as `hold`, since writing
    /// it back would break a rule or lose a write: a route the deleted
    /// contact held, or the route a Remove took, came under a contact,
    /// which would put one route under two (contact-cards design section
    /// 6.3, identities design section 10); a card on a moved route was
    /// accepted, whose write no Move undo can tell apart. Its snackbar
    /// closes, as by its timeout. An Accept's Undo that the store withholds
    /// is answered as a failed `UndoCard` instead.
    pub fn contact_undo_withdrawn(&mut self, hold: u64) {
        let offered = self
            .swipe
            .open
            .as_ref()
            .is_some_and(|o| matches!(&o.undo, Undo::Contact { hold: h, .. } if *h == hold));
        if offered && let Some(open) = self.swipe.open.take() {
            self.closed_under(&open);
            self.finish(open);
        }
    }

    /// The Undo of `contact_id`'s change was carried out: announced as
    /// restored, focus on the restored contact's row, or its Remove photo
    /// again. A restore the model did not ask for says nothing.
    pub fn contact_restored(&mut self, contact_id: &str, change: ContactChange) {
        if self
            .swipe
            .contact_awaiting
            .as_ref()
            .is_none_or(|(id, c, _)| id != contact_id || *c != change)
        {
            return;
        }
        self.swipe.contact_awaiting = None;
        let route = self.swipe.contact_restore_focus.take().map(|focus| *focus);
        let focus = match change {
            ContactChange::Deleted => FocusTarget::Contact(contact_id.to_owned()),
            ContactChange::PhotoRemoved => FocusTarget::ContactRemovePhoto(contact_id.to_owned()),
            // F15: the restored row's Open conversation; a Move's, the
            // moved route's row on the source's page (cards section 9).
            ContactChange::RouteRemoved | ContactChange::RouteMoved => {
                route.unwrap_or(FocusTarget::CardsTitle)
            }
        };
        self.set_outcome(Some(Announce::Restored), Some(focus), None);
    }

    // --- internals ----------------------------------------------------------

    fn open(
        &mut self,
        confirms: Confirmation,
        conversation: Option<ConversationKey>,
        undo: Undo,
        focus: Option<FocusTarget>,
        moves_from: Option<FocusTarget>,
    ) {
        // One at a time: a new one replaces the old, and the old one's
        // Undo goes with it (§6).
        if let Some(old) = self.swipe.open.take() {
            self.closed_under(&old);
            self.finish(old);
        }
        // A channel's snackbar too: there is one snackbar
        // (`one_snackbar_at_a_time_across_channels_and_rows`).
        self.channel_snack_closed();
        self.swipe.seq = crate::mark::next_mark();
        self.swipe.open = Some(Open {
            id: self.swipe.seq,
            confirms,
            conversation,
            undo,
            sent_focus: focus.clone().map(Box::new),
            said: None,
            contact: None,
        });
        self.set_outcome(Some(Announce::Confirmed(confirms)), focus, moves_from);
    }

    /// An outcome that says nothing and sends focus to `focus`.
    pub(super) fn set_focus_outcome(&mut self, focus: FocusTarget) {
        self.set_outcome(None, Some(focus), None);
    }

    fn set_outcome(
        &mut self,
        announce: Option<Announce>,
        focus: Option<FocusTarget>,
        moves_from: Option<FocusTarget>,
    ) {
        self.swipe.seq = crate::mark::next_mark();
        self.swipe.outcome = Some(Outcome {
            id: self.swipe.seq,
            announce,
            focus,
            moves_from,
        });
    }

    /// Let go of what a closed snackbar's Undo needed: a hidden or
    /// cancelled message leaves the session's memory, and the copy or
    /// record the facade side held for it is released. Anything else the
    /// Undo held goes back under the session cap.
    fn finish(&mut self, open: Open) {
        match open.undo {
            Undo::Unhide { items, .. } => {
                // A row attached closes this snackbar first
                // (`row_attached`), and a hidden item offers no Keep
                // (`actions`), so none holds a row. One whose Keep was
                // issued before it was hidden is shown again, never
                // dropped: its answer attaches a row the store holds.
                let (kept, gone): (Vec<ItemKey>, Vec<ItemKey>) = items
                    .into_iter()
                    .partition(|k| self.swipe.keeping.contains(k));
                self.unhide(&kept);
                for key in &gone {
                    if let Some(from) = self.items.get(key).and_then(|i| i.released_from) {
                        self.swipe.released.copies.push(from);
                    }
                }
                self.drop_items(&gone);
            }
            Undo::Restore { item, row, .. } => {
                self.drop_items(&[item]);
                self.swipe.released.cancelled.push(row);
            }
            Undo::Unkeep { .. } | Undo::Keep { .. } => self.evict(),
            Undo::Card { row } => self.swipe.released.cards.push(row),
            Undo::Contact { hold, .. } => self.swipe.released.contacts.push(hold),
            Undo::None => {}
        }
    }

    /// Snackbar `open` closed with no Undo taken: say where focus goes if
    /// its Undo held it (§7). Called before [`Self::finish`] drops what the
    /// Undo held, since a removed row's place is found by it.
    fn closed_under(&mut self, open: &Open) {
        // A copy's snackbar held nothing in place: focus stays where the
        // view put it, on the overflow button.
        if matches!(open.undo, Undo::None) {
            return;
        }
        let shown = |key: &ItemKey| self.items.get(key).is_some_and(|i| !i.hidden);
        let about = |key: ItemKey| {
            if shown(&key) {
                return Some(FocusTarget::Item(key));
            }
            open.conversation
                .as_ref()
                .and_then(|c| self.focus_after_leaving(c, key))
        };
        let focus = match &open.undo {
            Undo::Unkeep { item, .. } | Undo::Keep { item } | Undo::Restore { item, .. } => {
                about(*item)
            }
            Undo::Unhide {
                conversation: Some(c),
                ..
            } => {
                if self.conversations().iter().any(|row| &row.key == c) {
                    Some(FocusTarget::Conversation(c.clone()))
                } else {
                    open.sent_focus.as_deref().cloned()
                }
            }
            Undo::Unhide { items, .. } => items.first().and_then(|k| about(*k)),
            // The confirmation row an Accept left, else where the answer
            // sent focus.
            Undo::Card { row } => {
                if self.cards.shows(*row) {
                    Some(FocusTarget::Proposal(*row))
                } else {
                    open.sent_focus.as_deref().cloned()
                }
            }
            Undo::Contact {
                contact_id, change, ..
            } => Some(contact_closed_focus(contact_id, *change)),
            Undo::None => None,
        };
        // No row left to name: the conversation's header title, or the
        // list's heading -- never lost.
        let focus = focus.unwrap_or_else(|| {
            open.conversation
                .clone()
                .map_or(FocusTarget::ConversationsHeading, FocusTarget::Header)
        });
        self.swipe.seq = crate::mark::next_mark();
        self.swipe.undo_closed = Some(UndoClosed {
            id: self.swipe.seq,
            conversation: open.conversation.clone(),
            focus,
        });
    }

    fn unhide(&mut self, items: &[ItemKey]) {
        for key in items {
            if let Some(item) = self.items.get_mut(key) {
                item.hidden = false;
                if let Some(windowed) = self.windowed.as_mut() {
                    windowed.undismiss(&item.conversation, *key);
                }
            }
        }
    }

    /// Take back a Hide: its items shown again and, for a conversation's,
    /// the conversation listed again.
    fn unhide_all(&mut self, items: &[ItemKey], conversation: Option<&ConversationKey>) {
        // A message's own Hide may have hidden its conversation with it
        // (`hide`), so the items' conversations come back too.
        let of_items: Vec<ConversationKey> = items
            .iter()
            .filter_map(|k| self.items.get(k).map(|i| i.conversation.clone()))
            .collect();
        self.unhide(items);
        if let Some(windowed) = self.windowed.as_mut() {
            for c in of_items.iter().chain(conversation) {
                windowed.unhide(c);
            }
        }
    }

    /// A store row was attached to `key` -- a Keep answered, a copy of the
    /// message received: a message the store holds is never hidden. The
    /// snackbar that hid it closes with nothing dropped, the others it hid
    /// shown again, as an Undo would (review F1 on #289).
    pub(super) fn row_attached(&mut self, key: ItemKey) {
        let was_hidden = self.items.get(&key).is_some_and(|i| i.hidden);
        if let Some(item) = self.items.get_mut(&key) {
            item.hidden = false;
            if let Some(windowed) = self.windowed.as_mut() {
                windowed.undismiss(&item.conversation, key);
            }
        }
        let hid_it =
            self.swipe.open.as_ref().is_some_and(
                |o| matches!(&o.undo, Undo::Unhide { items, .. } if items.contains(&key)),
            );
        if hid_it && let Some(open) = self.swipe.open.take() {
            if let Undo::Unhide {
                items,
                conversation,
            } = &open.undo
            {
                self.unhide_all(items, conversation.as_ref());
            }
            self.closed_under(&open);
            self.evict();
        } else if was_hidden {
            self.evict();
        }
    }

    /// A message arrived in `conversation`: if the open snackbar hid it,
    /// the arrival wins and nothing is lost -- the conversation comes back
    /// whole, as an Undo would bring it, and the snackbar closes (§10).
    pub(super) fn arrived_in(&mut self, conversation: &ConversationKey) {
        let hid_it = self.swipe.open.as_ref().is_some_and(
            |o| matches!(&o.undo, Undo::Unhide { conversation: Some(c), .. } if c == conversation),
        );
        if hid_it && let Some(open) = self.swipe.open.take() {
            if let Undo::Unhide {
                items,
                conversation,
            } = &open.undo
            {
                self.unhide_all(items, conversation.as_ref());
            }
            self.closed_under(&open);
            self.evict();
        }
    }

    /// Where focus goes when `key` leaves `conversation`'s list: the next
    /// row, else the previous one. Placed by the list's own order, so a
    /// row already hidden -- a refused restore -- still has a place to
    /// leave from. With no row left, the conversation's header title
    /// (§7): never the composer, which would open the phone's keyboard
    /// unasked (seen on the Pixel). `None` only for an item not held.
    fn focus_after_leaving(
        &self,
        conversation: &ConversationKey,
        key: ItemKey,
    ) -> Option<FocusTarget> {
        let place = self.items.get(&key).map(|i| (i.local_at, key))?;
        let shown: Vec<(u64, ItemKey)> = self
            .messages(conversation)
            .iter()
            .map(|m| (m.local_at, m.key))
            .filter(|p| p.1 != key)
            .collect();
        shown
            .iter()
            .find(|p| **p > place)
            .or_else(|| shown.iter().rev().find(|p| **p < place))
            .map_or_else(
                || FocusTarget::Header(conversation.clone()),
                |p| FocusTarget::Item(p.1),
            )
            .into()
    }
}

/// Where focus goes once a contact's change stands and its Undo is gone:
/// the Contacts list after a delete (the focus table's "contact deleted"),
/// the contact page's title after a photo removal, its Remove photo gone,
/// and the title of the card page shown after a route's removal or Move
/// (F16).
fn contact_closed_focus(contact_id: &str, change: ContactChange) -> FocusTarget {
    match change {
        ContactChange::Deleted => FocusTarget::Contacts,
        ContactChange::PhotoRemoved => FocusTarget::ContactPage(contact_id.to_owned()),
        ContactChange::RouteRemoved | ContactChange::RouteMoved => FocusTarget::CardsTitle,
    }
}
