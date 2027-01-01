// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Chats from the store's summaries (design/2026-10-27-start-window.md
//! sections 3 and 6.1): a conversation is listed with the store's count of
//! its unread rows and a preview of its newest shown row, whether or not
//! any of its rows is held. A model started from summaries is in the
//! windowed mode; one given a whole listing is not, and lists only what it
//! holds, as it always has.

use std::collections::{BTreeMap, BTreeSet};

use interweave_human_chat_protocol::{Block, Inline, Rendered, render};
use interweave_human_core::RowId;

use super::{ConversationKey, Direction, ItemKey, LastMessage, ListedOutbound, Table, UiModel};
use crate::labels::LabelKey;
use crate::preview::Preview;

/// What the store says of one conversation at the start, or when it is
/// asked again: its unread rows of a kind this build shows -- messages and
/// cards, one per row -- and its newest such row, unread or kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSummary {
    /// The conversation.
    pub conversation: ConversationKey,
    /// Its unread rows the store holds, held or not.
    pub unread: u64,
    /// Its kept rows the store holds, held or not: a left or not-joined
    /// channel stays listed while it holds one (STATE.md, an identity's
    /// joined channels).
    pub kept: u64,
    /// Its newest shown row, `None` when it holds none (a conversation of
    /// pending rows alone, which are held).
    pub newest: Option<NewestRow>,
}

/// A conversation's newest shown row, as Chats previews it without holding
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewestRow {
    /// Its table: unread or kept.
    pub table: Table,
    /// Its row.
    pub row: RowId,
    /// When it reached this app.
    pub received_at: u64,
    /// Its first line, cut ([`crate::preview`]).
    pub preview: Preview,
    /// A contact card someone sent, which a view previews as that.
    pub card: bool,
}

/// The windowed mode's state: each conversation's summary, kept current
/// as rows arrive and are read, and re-based whenever the store is asked
/// again.
#[derive(Debug, Default)]
pub(super) struct Summaries {
    by: BTreeMap<ConversationKey, StoredSummary>,
    /// The unread table's high-water mark when the counts were read: a row
    /// at or below it is in them already, though handed over after them.
    counted_through: Option<RowId>,
    /// The highest row the drain has handed over since. A page leaves a row
    /// at or below it to the drain: handed over, the drain counted it; not
    /// yet, the drain counts it when it comes. Neither needs the drain to
    /// hand rows over in any order.
    handed_through: Option<RowId>,
    /// Rows a page brought and counted before the drain handed them over:
    /// the drain counts them no more. A row leaves when the drain hands it
    /// over, or at a relist's re-base, so it holds only rows committed and
    /// not handed over yet.
    paged_first: BTreeSet<RowId>,
    /// Conversations hidden from Chats for the session, each with the
    /// newest row the summaries showed when it was hidden. Kept here and
    /// not read off the held items, which a closed snackbar drops. A key
    /// enters only for a conversation these summaries list, and leaves on
    /// a new row in it ([`Self::arrived`]), an Undo ([`Self::unhide`]), or
    /// a re-base that no longer lists it, lists a newer newest row, or
    /// counts an unread or kept row of it ([`Self::keep_hidden_of`]); so it
    /// is no larger than the summaries, which the store's listing bounds
    /// (`hidden_marks_are_bounded_by_the_listed_conversations`, below).
    hidden: BTreeMap<ConversationKey, NewestRow>,
    /// Per listed conversation, the row of its summary's `newest` that a
    /// single-message Hide dismissed. Kept here for the same reason as
    /// `hidden`: the held item that says it is dropped when the Hide's
    /// snackbar closes, while the stored newest stays. It counts only while
    /// the summary's newest is still that row
    /// (`a_mark_does_not_count_once_the_newest_is_another_row`, below; a
    /// guard for a future writer of `newest`, since every path that writes
    /// one today drops the mark as well), leaves on an Undo of that Hide ([`Self::undismiss`]) or a newer
    /// arrival ([`Self::arrived`]), and a re-base starts it empty, the
    /// store's newest being the truth then. A key enters only for a
    /// conversation these summaries list, so it is no larger than they are
    /// (`dismissed_marks_are_bounded_by_the_listed_conversations`, below).
    dismissed: BTreeMap<ConversationKey, ItemKey>,
    /// Per listed conversation, the unread cards a page set aside as
    /// corrupt ([`UiModel::card_set_aside`]): kept apart from the store's
    /// count, which still holds their rows, so only what the person is
    /// shown -- the badge and the earlier-unread line -- leaves them out,
    /// while Hide and the hidden marks go on seeing a row the store holds
    /// (`a_set_aside_card_leaves_the_badge_and_still_refuses_the_hide`,
    /// `tests/swipe.rs`). A key enters only for a conversation these
    /// summaries list, so it is no larger than they are
    /// (`a_card_set_aside_leaves_its_conversations_count`, below); a
    /// re-base starts
    /// it empty, and the caller applies its set-aside rows again.
    set_aside: BTreeMap<ConversationKey, u64>,
    /// Per listed conversation, the ask for its newest stored row after
    /// the summary's `newest` row left the store: one record per
    /// conversation, a later ask replacing an earlier (so no larger than
    /// the summaries,
    /// `newest_asks_are_bounded_by_the_listed_conversations`, below).
    /// It leaves with its answer or failure, with a newer row that
    /// replaces `newest` ([`Self::arrived`]), and at a re-base, which
    /// starts it empty: an answer from before the re-base finds no record
    /// and changes nothing.
    newest_asks: BTreeMap<ConversationKey, PendingNewest>,
}

/// An ask for a conversation's newest stored row, as the summaries keep it.
#[derive(Debug)]
struct PendingNewest {
    /// The ask's [`NewestAsk::seq`].
    seq: u64,
    /// The row of the summary's `newest` that left the store.
    left: ItemKey,
    /// Whether [`UiModel::take_newest_asks`] has handed it out.
    taken: bool,
}

/// What the model asks the store: the newest unread or kept row it holds
/// of `conversation`, since the one the summary names left it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NewestAsk {
    /// The conversation.
    pub conversation: ConversationKey,
    /// Which ask this is: an answer counts only for the latest ask of its
    /// conversation, never one a later ask replaced.
    pub seq: u64,
}

impl Summaries {
    fn of(summaries: Vec<StoredSummary>, counted_through: Option<RowId>) -> Self {
        Self {
            by: summaries
                .into_iter()
                .map(|s| (s.conversation.clone(), s))
                .collect(),
            counted_through,
            handed_through: None,
            paged_first: BTreeSet::new(),
            hidden: BTreeMap::new(),
            dismissed: BTreeMap::new(),
            set_aside: BTreeMap::new(),
            newest_asks: BTreeMap::new(),
        }
    }

    /// Hide `conversation` from the list, if these summaries list it.
    pub(super) fn hide(&mut self, conversation: &ConversationKey) {
        if let Some(newest) = self.by.get(conversation).and_then(|s| s.newest.clone()) {
            self.hidden.insert(conversation.clone(), newest);
        }
    }

    /// Bring `conversation` back to the list.
    pub(super) fn unhide(&mut self, conversation: &ConversationKey) {
        self.hidden.remove(conversation);
    }

    /// Mark `row` dismissed if it is the very newest row these summaries
    /// show of `conversation`; any other row leaves the summary as it is.
    pub(super) fn dismiss(&mut self, conversation: &ConversationKey, row: ItemKey) {
        if self
            .by
            .get(conversation)
            .and_then(|s| s.newest.as_ref())
            .is_some_and(|n| n.last().key == row)
        {
            self.dismissed.insert(conversation.clone(), row);
        }
    }

    /// Take back the dismissal of `row` in `conversation`, if that is the
    /// row marked: an Undo of another Hide leaves an earlier mark alone.
    pub(super) fn undismiss(&mut self, conversation: &ConversationKey, row: ItemKey) {
        if self.dismissed.get(conversation) == Some(&row) {
            self.dismissed.remove(conversation);
        }
    }

    /// Whether `conversation`'s newest row is the one a Hide dismissed.
    pub(super) fn newest_dismissed(&self, conversation: &ConversationKey) -> bool {
        self.dismissed.get(conversation).is_some_and(|row| {
            self.by
                .get(conversation)
                .and_then(|s| s.newest.as_ref())
                .is_some_and(|n| n.last().key == *row)
        })
    }

    /// Whether `conversation` is hidden from the list.
    pub(super) fn is_hidden(&self, conversation: &ConversationKey) -> bool {
        self.hidden.contains_key(conversation)
    }

    /// Carry `old`'s hidden conversations over a re-base: only those these
    /// summaries still list with the very newest row they were hidden at
    /// and holding no unread or kept row -- a conversation the store shows
    /// anew is listed again (`a_rebase_keeps_the_mark_only_for_the_same_newest_row`
    /// and `a_rebase_counting_unread_or_kept_rows_lists_a_hidden_conversation`,
    /// `tests/swipe.rs`).
    fn keep_hidden_of(&mut self, old: BTreeMap<ConversationKey, NewestRow>) {
        self.hidden = old
            .into_iter()
            .filter(|(key, newest)| {
                self.by.get(key).is_some_and(|s| {
                    s.unread == 0 && s.kept == 0 && s.newest.as_ref() == Some(newest)
                })
            })
            .collect();
    }

    fn above_mark(&self, row: RowId) -> bool {
        self.counted_through.is_none_or(|mark| row > mark)
    }

    /// Whether `row`, which the drain hands over now, is new to the counts:
    /// committed after they were read -- the facade hands over rows it
    /// committed before a start's read, held when a session closed, after
    /// it -- and not counted already by a page that brought it first.
    pub(super) fn handed_over(&mut self, row: RowId) -> bool {
        self.handed_through = self.handed_through.max(Some(row));
        let paged = self.paged_first.remove(&row);
        self.above_mark(row) && !paged
    }

    /// Whether `row`, which a page brings, is new to the counts: above the
    /// start's mark and past every row the drain handed over, so committed
    /// and not handed over yet; counted once, here, however often a page
    /// brings it again.
    pub(super) fn paged(&mut self, row: RowId) -> bool {
        self.above_mark(row)
            && self.handed_through.is_none_or(|h| row > h)
            && self.paged_first.insert(row)
    }

    /// A row the store committed unread: counted, and the newest if it is.
    /// A new row brings a hidden conversation back to the list.
    pub(super) fn arrived(&mut self, conversation: &ConversationKey, newest: NewestRow) {
        self.hidden.remove(conversation);
        let summary = self
            .by
            .entry(conversation.clone())
            .or_insert_with(|| StoredSummary {
                conversation: conversation.clone(),
                unread: 0,
                kept: 0,
                newest: None,
            });
        summary.unread += 1;
        if summary
            .newest
            .as_ref()
            .is_none_or(|n| (n.received_at, n.row) <= (newest.received_at, newest.row))
        {
            summary.newest = Some(newest);
            self.dismissed.remove(conversation);
            self.newest_asks.remove(conversation);
        }
    }

    /// The message held as `item` was kept, as `kept`'s row: a stored row
    /// of its own now, in the table the unread row it was read from left.
    /// It is the conversation's newest stored row when nothing newer is
    /// stored, so the summary previews it from here on, whatever the
    /// store's answer to an ask for the newest said before the Keep
    /// (`a_kept_newest_is_the_row_once_the_stored_answer_is_older`); a Hide
    /// of the message that stands stays on the row that replaces it.
    pub(super) fn kept_as_newest(
        &mut self,
        conversation: &ConversationKey,
        item: ItemKey,
        kept: NewestRow,
    ) {
        let Some(summary) = self.by.get_mut(conversation) else {
            return;
        };
        if summary
            .newest
            .as_ref()
            .is_some_and(|n| n.received_at > kept.received_at)
        {
            return;
        }
        let new_key = kept.last().key;
        summary.newest = Some(kept);
        self.newest_asks.remove(conversation);
        if self.dismissed.get(conversation) == Some(&item) {
            self.dismissed.insert(conversation.clone(), new_key);
        }
    }

    /// Whether `row` is the newest row these summaries show of
    /// `conversation`.
    fn is_newest(&self, conversation: &ConversationKey, row: ItemKey) -> bool {
        self.by
            .get(conversation)
            .and_then(|s| s.newest.as_ref())
            .is_some_and(|n| n.last().key == row)
    }

    /// An unread row of `conversation` left the unread table: read, or
    /// resolved. (The caller asks for the newest too, when the row was it:
    /// [`UiModel::row_left_store`].)
    pub(super) fn left_unread(&mut self, conversation: &ConversationKey) {
        if let Some(summary) = self.by.get_mut(conversation) {
            summary.unread = summary.unread.saturating_sub(1);
        }
    }

    /// The store's count of `conversation`'s unread rows, as kept current.
    pub(super) fn unread_of(&self, conversation: &ConversationKey) -> u64 {
        self.by.get(conversation).map_or(0, |s| s.unread)
    }

    /// The count of `conversation`'s unread rows shown to the person: the
    /// store's, less the cards a page set aside.
    pub(super) fn shown_unread_of(&self, conversation: &ConversationKey) -> u64 {
        self.unread_of(conversation)
            .saturating_sub(self.set_aside.get(conversation).copied().unwrap_or(0))
    }

    /// The store's count of `conversation`'s kept rows, as kept current.
    pub(super) fn kept_of(&self, conversation: &ConversationKey) -> u64 {
        self.by.get(conversation).map_or(0, |s| s.kept)
    }

    /// A row of `conversation` was kept (`added`) or no longer is.
    pub(super) fn kept_changed(&mut self, conversation: &ConversationKey, added: bool) {
        if let Some(summary) = self.by.get_mut(conversation) {
            summary.kept = if added {
                summary.kept.saturating_add(1)
            } else {
                summary.kept.saturating_sub(1)
            };
        } else if added {
            self.by.insert(
                conversation.clone(),
                StoredSummary {
                    conversation: conversation.clone(),
                    unread: 0,
                    kept: 1,
                    newest: None,
                },
            );
        }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &StoredSummary> {
        self.by.values()
    }
}

impl NewestRow {
    /// The row as the list's [`LastMessage`]: received, its preview its
    /// body, as a single paragraph of the plain text the cut kept -- which
    /// the first line of gives back unchanged.
    pub(super) fn last(&self) -> LastMessage {
        LastMessage {
            key: ItemKey(self.table, self.row),
            direction: Direction::Inbound,
            label: match self.table {
                Table::Kept => LabelKey::Kept,
                _ => LabelKey::Unread,
            },
            body: std::sync::Arc::new(Rendered::Markdown(vec![Block::Paragraph(vec![
                Inline::Text(self.preview.text.clone()),
            ])])),
            local_at: self.received_at,
            card: self.card,
            preview: self.preview.clone(),
        }
    }

    /// The newest row a message received now is, from its text.
    pub(super) fn received(row: RowId, received_at: u64, text: &str) -> Self {
        Self::message(Table::Unread, row, received_at, text)
    }

    /// A stored message's row, unread or kept, from its envelope's text:
    /// previewed as a row the window loads is, so it reads the same once
    /// loaded.
    #[must_use]
    pub fn message(table: Table, row: RowId, received_at: u64, text: &str) -> Self {
        Self {
            table,
            row,
            received_at,
            preview: crate::preview::preview(&render(text), text, &crate::body::image_text),
            card: false,
        }
    }

    /// The newest row a card received now is: previewed as a card, never
    /// by the name it claims.
    #[must_use]
    pub const fn card(row: RowId, received_at: u64) -> Self {
        Self {
            table: Table::Unread,
            row,
            received_at,
            preview: Preview {
                text: String::new(),
                cut: false,
            },
            card: true,
        }
    }
}

impl UiModel {
    /// A row of `conversation` left the store (read, resolved while
    /// unread, or its Keep removed). When it is the row the summary
    /// previews, the summary names a row the store no longer holds, so the
    /// store is asked for the newest it holds now
    /// ([`Self::take_newest_asks`]); until it answers, the stored newest
    /// stays the preview. Any other row leaves the summary as it is.
    pub(super) fn row_left_store(&mut self, conversation: &ConversationKey, key: ItemKey) {
        let Some(windowed) = self.windowed.as_mut() else {
            return;
        };
        if !windowed.is_newest(conversation, key) {
            return;
        }
        self.newest_asked += 1;
        windowed.newest_asks.insert(
            conversation.clone(),
            PendingNewest {
                seq: self.newest_asked,
                left: key,
                taken: false,
            },
        );
    }

    /// What the store is to be asked since the last take: the newest row
    /// of each conversation whose summary's newest left it. The model
    /// keeps one record per conversation, a later ask replacing an
    /// earlier one, so the records -- and the asks one take hands out --
    /// are no more than the summaries list
    /// (`newest_asks_are_bounded_by_the_listed_conversations`); an answer
    /// to a replaced ask is told apart by its number and changes nothing.
    pub fn take_newest_asks(&mut self) -> Vec<NewestAsk> {
        let Some(windowed) = self.windowed.as_mut() else {
            return Vec::new();
        };
        windowed
            .newest_asks
            .iter_mut()
            .filter(|(_, p)| !p.taken)
            .map(|(conversation, pending)| {
                pending.taken = true;
                NewestAsk {
                    conversation: conversation.clone(),
                    seq: pending.seq,
                }
            })
            .collect()
    }

    /// The store's answer to `ask`: `newest` is the newest unread or kept
    /// row it holds of the conversation. It replaces the summary's only
    /// while `ask` is the latest of its conversation and no row has
    /// replaced the one that left since; a re-base drops every ask, so an
    /// answer from before it changes nothing. `None` while the summary
    /// still counts an unread or kept row keeps the current newest: the
    /// store holds a row this build cannot show (a damaged card a page set
    /// aside), listed with the preview the start gave it.
    pub fn newest_read(&mut self, ask: &NewestAsk, newest: Option<NewestRow>) {
        let Some(windowed) = self.windowed.as_mut() else {
            return;
        };
        let Some(pending) = windowed
            .newest_asks
            .get(&ask.conversation)
            .filter(|p| p.seq == ask.seq)
        else {
            return;
        };
        let left = pending.left;
        windowed.newest_asks.remove(&ask.conversation);
        if !windowed.is_newest(&ask.conversation, left) {
            return;
        }
        let Some(summary) = windowed.by.get_mut(&ask.conversation) else {
            return;
        };
        if newest.is_none() && (summary.unread > 0 || summary.kept > 0) {
            return;
        }
        summary.newest = newest;
        windowed.dismissed.remove(&ask.conversation);
    }

    /// The store could not answer `ask`: the stored newest stays, as it
    /// did before the ask.
    pub fn newest_failed(&mut self, ask: &NewestAsk) {
        if let Some(windowed) = self.windowed.as_mut()
            && windowed
                .newest_asks
                .get(&ask.conversation)
                .is_some_and(|p| p.seq == ask.seq)
        {
            windowed.newest_asks.remove(&ask.conversation);
        }
    }

    /// The start from the store's summaries rather than every row: the
    /// pending rows, held as at any start, and each conversation's count
    /// and newest row, with the unread table's high-water mark read beside
    /// them (`HumanStore::unread_high_water`): a row handed over later whose
    /// id is at or below it is in the counts already. The model is in the
    /// windowed mode from here on. A start on a model already started --
    /// Android's view listed again from a newer facade, which may follow
    /// rows the older one wrote after its stop -- re-bases as
    /// [`UiModel::summaries_listed`] does, the open window opening again
    /// on a row it never held (`a_second_start_opens_the_window_again_on_a_row_never_held`).
    pub fn started(
        &mut self,
        pending: Vec<ListedOutbound>,
        summaries: Vec<StoredSummary>,
        counted_through: Option<RowId>,
    ) {
        self.pending_listed(pending);
        if self.windowed.is_some() {
            self.summaries_listed(summaries, counted_through);
        } else {
            self.windowed = Some(Summaries::of(summaries, counted_through));
        }
    }

    /// The summaries asked again -- the store said rows are waiting there:
    /// every count and newest row re-based on the store's, and on its mark.
    /// The open conversation's rows the facade could not hand over are
    /// newer than any its window held, and no edge reads newer rows: when
    /// the store's newest is one of them the window opens again, at the
    /// newest row, as any opening does (design section 4).
    pub fn summaries_listed(
        &mut self,
        summaries: Vec<StoredSummary>,
        counted_through: Option<RowId>,
    ) {
        if self.windowed.is_none() {
            return;
        }
        let mut summaries = Summaries::of(summaries, counted_through);
        if let Some(old) = self.windowed.as_mut() {
            summaries.keep_hidden_of(std::mem::take(&mut old.hidden));
        }
        let missed = self.windows.open_conversation().cloned().filter(|open| {
            summaries
                .by
                .get(open)
                .and_then(|s| s.newest.as_ref())
                .is_some_and(|n| {
                    self.windows.missed(
                        open,
                        super::window::PageMark {
                            received_at: n.received_at,
                            kept: n.table == Table::Kept,
                            row: n.row,
                        },
                    )
                })
        });
        self.windowed = Some(summaries);
        if let Some(open) = missed {
            self.open_window(open);
        }
    }

    /// An unread card of `conversation` at `row` that the store's page set
    /// aside as corrupt leaves the conversation's shown unread count for
    /// this session: the row stays unread in the store, which counts it
    /// again at the next start, and the store's count, which Hide reads,
    /// keeps it. Only a row the counts hold is taken off them -- one at or
    /// below the mark of the start or relist they were read at; a damaged
    /// card committed after that was never counted, since the drain hands
    /// over no card it cannot read. Nothing under zero; a conversation not
    /// listed has no count to lower.
    pub fn card_set_aside(&mut self, conversation: &ConversationKey, row: RowId) {
        if let Some(windowed) = self.windowed.as_mut()
            && !windowed.above_mark(row)
            && windowed.by.contains_key(conversation)
        {
            *windowed.set_aside.entry(conversation.clone()).or_default() += 1;
        }
    }

    /// Whether the model started from summaries.
    #[must_use]
    pub const fn windowed(&self) -> bool {
        self.windowed.is_some()
    }
}

/// A summary-only preview's [`Preview`], so held and stored rows agree.
pub(super) fn held_preview(body: &Rendered, source: &str) -> Preview {
    crate::preview::preview(body, source, &crate::body::image_text)
}

#[cfg(test)]
mod tests {
    use interweave_human_chat_protocol::{Card, HumanChatV2, MessageKind};
    use interweave_human_client_api::{Destination, Origin, Received};
    use interweave_human_core::RowId;
    use interweave_test_support::endpoint_keys::endpoint_id;
    use interweave_transport_api::{EndpointId, TransportIdentity};

    use super::super::cards::{KeyView, Proposal, ProposalContext, ValueChanges};
    use super::{NewestRow, StoredSummary};
    use crate::model::{ConversationKey, Direction, ItemKey, Table, UiModel};
    use crate::preview::cut;

    const P: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
    const Q: &str = "12D3KooWK99VoVxNE7XzyBwXEzW7xhK7Gpv85r9F3V3fyKSUKPH5";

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

    fn summary(p: &str, unread: u64, table: Table, row: i64, at: u64, text: &str) -> StoredSummary {
        StoredSummary {
            conversation: direct(p),
            unread,
            kept: u64::from(table == Table::Kept),
            newest: Some(NewestRow {
                table,
                row: RowId::from_stored(row),
                received_at: at,
                preview: cut(text),
                card: false,
            }),
        }
    }

    fn envelope(n: u32, text: &str) -> HumanChatV2 {
        HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{n:032x}"),
            text: text.to_owned(),
            reply_to: None,
            sent_at_ms: None,
            from_endpoint: None,
        }
    }

    fn received(row: i64, p: &str, at: u64, text: &str) -> Received {
        Received {
            row: RowId::from_stored(row),
            origin: Origin::Direct {
                peer: peer(p),
                endpoint: human(),
            },
            envelope: envelope(u32::try_from(row).expect("small"), text),
            received_at: at,
        }
    }

    fn card(row: i64, p: &str, at: u64) -> Proposal {
        Proposal {
            row: RowId::from_stored(row),
            peer: peer(p),
            endpoint: human(),
            card: Card {
                app_message_id: "0".repeat(32),
                name: "Ada".to_owned(),
                surname: None,
                photo: None,
                identity_key: [1; 32],
                sent_at_ms: None,
                from_endpoint: None,
            },
            received_at: at,
            context: ProposalContext {
                updates: None,
                shares_node: Vec::new(),
                same_name: Vec::new(),
                key_matches: Vec::new(),
                key: KeyView::New,
                fingerprint: "0123456789abcdef".to_owned(),
                changes_nothing: false,
                values: ValueChanges::default(),
            },
        }
    }

    fn listed(model: &UiModel, p: &str) -> crate::model::ConversationSummary {
        model
            .conversations()
            .into_iter()
            .find(|s| s.key == direct(p))
            .expect("listed")
    }

    /// j424 D4: four routes of one peer, listed by the store and none
    /// opened, so no row is held: every row's title and the bar's carry
    /// the route (human-client-ui.md §4), as they do once rows are held.
    /// Mutation: `peers_with_routes` counting held rows alone titled all
    /// four by the short `PeerId`.
    #[test]
    fn routes_listed_and_not_held_are_told_apart_by_their_route() {
        let on = |route: &str| ConversationKey::Direct {
            peer: peer(P),
            endpoint: Some(endpoint_id(route)),
        };
        let routes = ["human", "phone", "laptop", "tablet"];
        let mut model = UiModel::new();
        let stored = routes
            .iter()
            .zip(1..)
            .map(|(route, row)| StoredSummary {
                conversation: on(route),
                ..summary(P, 1, Table::Unread, row, 10, "hi")
            })
            .collect();
        model.started(Vec::new(), stored, None);
        assert!(model.is_empty(), "no row is held");
        let short = crate::labels::short_peer(P);
        for route in routes {
            let key = on(route);
            let titled = format!("{short} / {}", endpoint_id(route).as_str());
            assert_eq!(model.title(&key), titled, "the bar of {route}");
            let row = model
                .conversations()
                .into_iter()
                .find(|s| s.key == key)
                .expect("listed");
            assert_eq!(row.title, titled, "the row of {route}");
        }
    }

    /// Every conversation is listed with the store's count of its unread
    /// rows, none of them held: a flood of 5,000 shows 5,000 and its
    /// newest row's preview; a kept-only conversation is listed too
    /// (design §3, §10 items 1 and 2). Mutations: the badge counting held
    /// rows alone; a summary with nothing unread left out.
    #[test]
    fn every_conversation_is_listed_with_the_stores_count_under_a_flood() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![
                summary(P, 5_000, Table::Unread, 9_000, 50, "the newest of many"),
                summary(Q, 0, Table::Kept, 7, 10, "kept long ago"),
            ],
            None,
        );
        assert!(model.windowed());
        assert!(model.is_empty(), "no row is held");
        let flood = listed(&model, P);
        assert_eq!(flood.unread, 5_000);
        assert_eq!(
            flood.last.as_ref().unwrap().preview.shown(),
            "the newest of many"
        );
        let kept = listed(&model, Q);
        assert_eq!(kept.unread, 0);
        assert_eq!(kept.last.as_ref().unwrap().preview.shown(), "kept long ago");
        assert_eq!(model.conversations()[0].key, direct(P), "newest first");
    }

    /// A card set aside leaves its conversation's count, never below zero,
    /// and a conversation not listed is left alone; a card above the mark
    /// the counts were read at was never in them and takes nothing off.
    /// Mutations: the set-aside count not taken off the badge -- the count
    /// stands; the mark ignored -- the card above it lowers the count; the
    /// listed check removed -- the unlisted conversation is counted aside.
    #[test]
    fn a_card_set_aside_leaves_its_conversations_count() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 2, Table::Unread, 1, 10, "older")],
            Some(RowId::from_stored(20)),
        );
        model.card_set_aside(&direct(P), RowId::from_stored(21));
        assert_eq!(listed(&model, P).unread, 2, "above the mark: never counted");
        model.card_set_aside(&direct(P), RowId::from_stored(5));
        assert_eq!(listed(&model, P).unread, 1);
        model.card_set_aside(&direct(P), RowId::from_stored(6));
        model.card_set_aside(&direct(P), RowId::from_stored(7));
        assert_eq!(listed(&model, P).unread, 0, "never below zero");
        model.card_set_aside(&direct(Q), RowId::from_stored(8));
        assert!(
            model.conversations().iter().all(|s| s.key != direct(Q)),
            "an unlisted conversation is not made"
        );
        assert!(
            model
                .windowed
                .as_ref()
                .is_some_and(|w| !w.set_aside.contains_key(&direct(Q))),
            "nor counted aside: a row of it arriving later would show 0"
        );
    }

    /// A row that arrives is counted once and is the preview; read, it
    /// leaves the count -- the store's count, kept current. Mutations: the
    /// arrival not counted; the read not taken off; a held unread row
    /// counted again on top of the store's count.
    #[test]
    fn an_arrival_counts_once_and_a_read_leaves_the_count() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 2, Table::Unread, 1, 10, "older")],
            None,
        );
        // Open, so the arrival is held and can be read.
        model.window_input(crate::model::window::WindowInput::Opened(direct(P)));
        model.received(received(5, P, 20, "just now"));
        let now = listed(&model, P);
        assert_eq!(now.unread, 3);
        assert_eq!(now.last.as_ref().unwrap().preview.shown(), "just now");
        model.received(received(5, P, 20, "just now"));
        assert_eq!(listed(&model, P).unread, 3, "the same row once");

        model.read(RowId::from_stored(5));
        assert_eq!(listed(&model, P).unread, 2);
        assert_eq!(
            listed(&model, P).last.as_ref().unwrap().preview.shown(),
            "just now",
            "still the newest, read"
        );
    }

    /// A row of this session newer than the store's newest -- one's own
    /// sent message -- is the preview, as a held row newer than the
    /// summary's always is (design §10 item 3a). Mutation: the summary's
    /// newest always winning.
    #[test]
    fn a_session_row_newer_than_the_stored_newest_is_the_preview() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 1, Table::Unread, 1, 10, "theirs")],
            None,
        );
        model.sent(
            RowId::from_stored(2),
            &Destination::Direct {
                peer: peer(P),
                endpoint: Some(human()),
            },
            envelope(2, "mine, later"),
            30,
        );
        let now = listed(&model, P);
        assert_eq!(now.last.as_ref().unwrap().direction, Direction::Outbound);
        assert_eq!(now.last.as_ref().unwrap().preview.shown(), "mine, later");
        assert_eq!(now.unread, 1, "an own row is never unread");
    }

    /// A card someone sent counts in the badge and is the preview, as a
    /// card (contact-cards §5.4.5, start-window §3); read, it leaves the
    /// count. A model given a whole listing counts and previews it alike,
    /// from the proposal it holds. Mutation: the card's arrival not counted.
    #[test]
    fn a_card_counts_in_the_badge_in_both_modes() {
        let mut model = UiModel::new();
        model.started(Vec::new(), Vec::new(), None);
        model.window_input(crate::model::window::WindowInput::Opened(direct(P)));
        model.card_arrived(card(3, P, 40));
        let now = listed(&model, P);
        assert_eq!(now.unread, 1);
        assert!(now.last.as_ref().unwrap().card);
        assert_eq!(now.last.as_ref().unwrap().direction, Direction::Inbound);
        assert!(
            !now.last.as_ref().unwrap().preview.shown().contains("Ada"),
            "never by the name it claims"
        );
        model.read(RowId::from_stored(3));
        assert_eq!(listed(&model, P).unread, 0, "read, it leaves the count");

        let mut listed_mode = UiModel::new();
        listed_mode.card_arrived(card(3, P, 40));
        let held = listed(&listed_mode, P);
        assert_eq!(held.unread, 1, "the listed mode counts it too, once");
        assert!(held.last.as_ref().unwrap().card);
        listed_mode.read(RowId::from_stored(3));
        assert_eq!(listed(&listed_mode, P).unread, 0, "read, it leaves it");
    }

    /// A card the store already counts, handed over with a page or a
    /// listing, is not counted again; read, it leaves the count at zero
    /// (#498 review F1). Mutation: `card_received` counting as an arrival.
    #[test]
    fn a_stored_card_handed_over_is_counted_once() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![StoredSummary {
                conversation: direct(P),
                unread: 1,
                kept: 0,
                newest: Some(NewestRow::card(RowId::from_stored(3), 40)),
            }],
            None,
        );
        model.card_received(card(3, P, 40));
        assert_eq!(listed(&model, P).unread, 1);
        model.read(RowId::from_stored(3));
        assert_eq!(listed(&model, P).unread, 0);
    }

    /// A row the facade committed before the start's read and hands over
    /// after it -- held when a session closed -- is in the store's count
    /// already: a message or a card at or below the mark counts nothing, a
    /// row above it once (design section 3). Mutation: the mark ignored.
    #[test]
    fn a_row_the_starts_count_already_holds_is_not_counted_again() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 2, Table::Unread, 4, 10, "counted")],
            Some(RowId::from_stored(4)),
        );
        model.window_input(crate::model::window::WindowInput::Opened(direct(P)));
        model.received(received(3, P, 9, "held at the close"));
        model.card_arrived(card(4, P, 10));
        assert_eq!(listed(&model, P).unread, 2, "both in the count already");
        model.received(received(5, P, 20, "after the read"));
        assert_eq!(listed(&model, P).unread, 3);
    }

    /// Each row counts once whatever order the drain hands rows over in:
    /// a row a page counted first is not counted by the drain even after a
    /// newer row came first, and leaves the set when it is handed over; a
    /// row at or below the highest handed over that a page brings is left
    /// to the drain, which counts it once when it comes (#501 review F4).
    /// Mutations: the set trimmed past the highest row handed over; a
    /// handed-over row left in the set.
    #[test]
    fn a_row_counts_once_whatever_order_the_drain_hands_rows_over_in() {
        let mut summaries = super::Summaries::of(Vec::new(), Some(RowId::from_stored(10)));
        assert!(summaries.paged(RowId::from_stored(11)));
        assert!(!summaries.paged(RowId::from_stored(11)), "once");
        assert!(
            summaries.handed_over(RowId::from_stored(13)),
            "newer, first"
        );
        assert!(
            !summaries.handed_over(RowId::from_stored(11)),
            "the page counted it"
        );
        assert!(summaries.paged_first.is_empty(), "handed over, it leaves");

        assert!(
            !summaries.paged(RowId::from_stored(12)),
            "below 13: the drain's"
        );
        assert!(
            summaries.handed_over(RowId::from_stored(12)),
            "counted when it comes"
        );
        assert!(summaries.paged_first.is_empty());
    }

    /// Asked again, the store's summaries replace the counts the session
    /// kept. Mutation: the re-base ignored.
    #[test]
    fn summaries_asked_again_rebase_every_count() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 2, Table::Unread, 1, 10, "older")],
            None,
        );
        model.received(received(5, P, 20, "just now"));
        model.summaries_listed(
            vec![summary(P, 7, Table::Unread, 9, 60, "after a while")],
            None,
        );
        let now = listed(&model, P);
        assert_eq!(now.unread, 7);
        assert_eq!(now.last.as_ref().unwrap().preview.shown(), "after a while");
    }

    /// The hidden marks hold only conversations the summaries list: a hide
    /// of one they do not list leaves no mark, so the marks are no more
    /// than the summaries are, and a re-base that drops a conversation
    /// drops its mark. Mutation: `hide` inserting without the summary.
    #[test]
    fn hidden_marks_are_bounded_by_the_listed_conversations() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 0, Table::Unread, 1, 10, "read")],
            None,
        );
        let windowed = model.windowed.as_mut().expect("windowed");
        windowed.hide(&direct(Q));
        assert!(!windowed.is_hidden(&direct(Q)), "not listed: no mark");
        assert!(windowed.hidden.is_empty());
        windowed.hide(&direct(P));
        assert_eq!(windowed.hidden.len(), 1);
        model.summaries_listed(Vec::new(), None);
        assert!(
            model.windowed.as_ref().expect("windowed").hidden.is_empty(),
            "a re-base that lists nothing drops the mark"
        );
    }

    /// The ask for a conversation's newest holds one record per listed
    /// conversation: successive newest rows read of one conversation
    /// queue one ask, the latest, and a row of a conversation the
    /// summaries do not list queues none. Mutation: `row_left_store`
    /// keying the record by the row, or queueing without `is_newest`.
    #[test]
    fn newest_asks_are_bounded_by_the_listed_conversations() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 3, Table::Unread, 3, 10, "three")],
            None,
        );
        for (row, at) in [(3_i64, 10_u64), (2, 9), (1, 8)] {
            // Each left row is the newest at the time: an answer names it.
            model.row_left_store(&direct(P), ItemKey(Table::Unread, RowId::from_stored(row)));
            let ask = model.take_newest_asks().pop().expect("an ask");
            model.newest_read(
                &ask,
                Some(NewestRow::message(
                    Table::Unread,
                    RowId::from_stored(row - 1),
                    at - 1,
                    "older",
                )),
            );
        }
        // Two leave before any is taken: one record, the later ask.
        model.row_left_store(&direct(P), ItemKey(Table::Unread, RowId::from_stored(0)));
        model.row_left_store(&direct(P), ItemKey(Table::Unread, RowId::from_stored(0)));
        model.row_left_store(&direct(Q), ItemKey(Table::Unread, RowId::from_stored(5)));
        let windowed = model.windowed.as_ref().expect("windowed");
        assert_eq!(
            windowed.newest_asks.len(),
            1,
            "one conversation, one record"
        );
        assert!(!windowed.newest_asks.contains_key(&direct(Q)), "not listed");
        assert_eq!(model.take_newest_asks().len(), 1);
        assert!(model.take_newest_asks().is_empty(), "taken once");
        model.summaries_listed(Vec::new(), None);
        assert!(
            model
                .windowed
                .as_ref()
                .expect("windowed")
                .newest_asks
                .is_empty(),
            "a re-base drops the records"
        );
    }

    /// A message read, its stored answer older (or none), then kept: the
    /// kept row is the conversation's newest stored row, so the summary
    /// names it -- the row would otherwise preview the older row, or lose
    /// the conversation, once the held item is let go. A Keep of a message
    /// older than the newest leaves the newest alone. White-box: the kept
    /// item is held and shown, so no view tells the summary's newest
    /// apart. Mutations: `kept` not calling `kept_as_newest`;
    /// `kept_as_newest` not comparing times.
    #[test]
    fn a_kept_newest_is_the_row_once_the_stored_answer_is_older() {
        let held = |r: Received| crate::model::ListedInbound {
            row: r.row,
            origin: r.origin,
            envelope: r.envelope,
            received_at: r.received_at,
        };
        let newest = |m: &UiModel| {
            m.windowed
                .as_ref()
                .expect("windowed")
                .by
                .get(&direct(P))
                .and_then(|s| s.newest.clone())
                .map(|n| (n.table, n.row, n.preview.shown().into_owned()))
        };
        let row = RowId::from_stored;
        for answer in [
            Some(NewestRow::message(Table::Unread, row(1), 1, "older")),
            None,
        ] {
            let mut model = UiModel::new();
            model.started(
                Vec::new(),
                vec![summary(P, 2, Table::Unread, 2, 2, "newer")],
                None,
            );
            model.unread_listed(vec![
                held(received(1, P, 1, "older")),
                held(received(2, P, 2, "newer")),
            ]);
            model.read(row(2));
            let ask = model.take_newest_asks().pop().expect("an ask");
            model.newest_read(&ask, answer.clone());
            model.read(row(1));
            model.kept(ItemKey(Table::Unread, row(2)), row(20));
            assert_eq!(
                newest(&model),
                Some((Table::Kept, row(20), "newer".to_owned())),
                "{answer:?}: the kept row"
            );
            assert!(model.take_newest_asks().is_empty());
        }
        // A Keep of a message older than the newest stored row changes
        // nothing.
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 2, Table::Unread, 2, 2, "newer")],
            None,
        );
        model.unread_listed(vec![held(received(1, P, 1, "older"))]);
        model.read(row(1));
        model.kept(ItemKey(Table::Unread, row(1)), row(10));
        assert_eq!(
            newest(&model),
            Some((Table::Unread, row(2), "newer".to_owned()))
        );
    }

    /// An answer to an older ask changes nothing once a newer ask of the
    /// conversation is out: the arrival of a newer row cleared the first,
    /// the row's own leaving made the second. White-box, because a public
    /// path to two asks of one conversation passes through a held row that
    /// the windowed arrival does not make. Mutation: `newest_read` not
    /// comparing `ask.seq` with the record's.
    #[test]
    fn an_older_asks_answer_after_a_newer_ask_changes_nothing() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 3, Table::Unread, 3, 10, "three")],
            None,
        );
        let row = |n: i64| ItemKey(Table::Unread, RowId::from_stored(n));
        model.row_left_store(&direct(P), row(3));
        let first = model.take_newest_asks().pop().expect("an ask");
        model.windowed.as_mut().expect("windowed").arrived(
            &direct(P),
            NewestRow::received(RowId::from_stored(4), 11, "four"),
        );
        model.row_left_store(&direct(P), row(4));
        let second = model.take_newest_asks().pop().expect("an ask");
        assert_ne!(first.seq, second.seq);
        let older = NewestRow::message(Table::Unread, RowId::from_stored(1), 1, "one");
        model.newest_read(&first, Some(older.clone()));
        let newest = |m: &UiModel| {
            m.windowed
                .as_ref()
                .expect("windowed")
                .by
                .get(&direct(P))
                .and_then(|s| s.newest.clone())
        };
        assert_eq!(
            newest(&model).map(|n| n.row),
            Some(RowId::from_stored(4)),
            "the first's answer is ignored"
        );
        model.newest_read(&second, Some(older.clone()));
        assert_eq!(newest(&model), Some(older), "the latest's answer counts");
    }

    /// The dismissed marks hold only a listed conversation's newest row: a
    /// dismissal of a conversation the summaries do not list, or of a row
    /// that is not its newest, leaves no mark, and a re-base drops the one
    /// there is. Mutation: `dismiss` inserting without the check.
    #[test]
    fn dismissed_marks_are_bounded_by_the_listed_conversations() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 0, Table::Unread, 1, 10, "read")],
            None,
        );
        let newest = ItemKey(Table::Unread, RowId::from_stored(1));
        let windowed = model.windowed.as_mut().expect("windowed");
        windowed.dismiss(&direct(Q), newest);
        assert!(windowed.dismissed.is_empty(), "not listed: no mark");
        windowed.dismiss(&direct(P), ItemKey(Table::Unread, RowId::from_stored(0)));
        assert!(windowed.dismissed.is_empty(), "not its newest: no mark");
        windowed.dismiss(&direct(P), newest);
        windowed.dismiss(&direct(P), newest);
        assert_eq!(windowed.dismissed.len(), 1);
        assert!(windowed.newest_dismissed(&direct(P)));
        model.summaries_listed(Vec::new(), None);
        assert!(
            model
                .windowed
                .as_ref()
                .expect("windowed")
                .dismissed
                .is_empty(),
            "a re-base drops the mark"
        );
    }

    /// A mark counts only while the summary's newest is the row it names:
    /// with the newest replaced by another row and the mark left in place,
    /// `newest_dismissed` says no. White-box, because every path that
    /// writes `newest` today also drops the mark. Mutation:
    /// `newest_dismissed` reading only whether a mark exists.
    #[test]
    fn a_mark_does_not_count_once_the_newest_is_another_row() {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 0, Table::Unread, 1, 10, "read")],
            None,
        );
        let windowed = model.windowed.as_mut().expect("windowed");
        windowed.dismiss(&direct(P), ItemKey(Table::Unread, RowId::from_stored(1)));
        assert!(windowed.newest_dismissed(&direct(P)), "control: marked");
        let stored = windowed.by.get_mut(&direct(P)).expect("listed");
        if let Some(newest) = stored.newest.as_mut() {
            newest.row = RowId::from_stored(2);
        }
        assert_eq!(windowed.dismissed.len(), 1, "the mark is still there");
        assert!(!windowed.newest_dismissed(&direct(P)));
    }

    /// A conversation `P` whose two rows, 1 ("older") and 2 ("newer", the
    /// store's newest), are held and read, the newer one just hidden.
    fn newer_hidden() -> UiModel {
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 2, Table::Unread, 2, 2, "newer")],
            Some(RowId::from_stored(2)),
        );
        let held = |r: Received| crate::model::ListedInbound {
            row: r.row,
            origin: r.origin,
            envelope: r.envelope,
            received_at: r.received_at,
        };
        model.unread_listed(vec![
            held(received(1, P, 1, "older")),
            held(received(2, P, 2, "newer")),
        ]);
        model.read(RowId::from_stored(1));
        model.read(RowId::from_stored(2));
        model.hide(ItemKey(Table::Unread, RowId::from_stored(2)));
        model
    }

    fn preview_of(model: &UiModel) -> String {
        listed(model, P)
            .last
            .map(|l| l.preview.shown().to_string())
            .expect("a preview")
    }

    /// The dismissal of the newest row is kept past the Hide's snackbar,
    /// and the older held row is the preview throughout. Mutations: the
    /// mark not set by `hide`; `conversations` not reading it; the mark
    /// read off the held items, which the closing snackbar drops.
    #[test]
    fn a_dismissed_newest_stays_dismissed_after_the_snackbar_closes() {
        let mut model = newer_hidden();
        assert!(
            model
                .windowed
                .as_ref()
                .unwrap()
                .newest_dismissed(&direct(P))
        );
        assert_eq!(preview_of(&model), "older");
        let id = model.snackbar().expect("the Hide's snackbar").id;
        model.snackbar_closed(id);
        assert!(
            model
                .windowed
                .as_ref()
                .unwrap()
                .newest_dismissed(&direct(P))
        );
        assert_eq!(
            preview_of(&model),
            "older",
            "the item is gone, the mark not"
        );
    }

    /// An Undo of the Hide takes the dismissal back. Mutation: `unhide`
    /// not clearing it.
    #[test]
    fn an_undo_takes_the_dismissal_back() {
        let mut model = newer_hidden();
        let id = model.snackbar().expect("a snackbar").id;
        assert_eq!(model.undo(id), None);
        assert!(
            !model
                .windowed
                .as_ref()
                .unwrap()
                .newest_dismissed(&direct(P))
        );
        assert_eq!(preview_of(&model), "newer");
    }

    /// A newer arrival makes the dismissal moot and removes it. Mutation:
    /// `arrived` leaving the mark.
    #[test]
    fn a_newer_arrival_removes_the_dismissal() {
        let mut model = newer_hidden();
        let id = model.snackbar().expect("a snackbar").id;
        model.snackbar_closed(id);
        model.received(received(3, P, 3, "newest"));
        let windowed = model.windowed.as_ref().unwrap();
        assert!(!windowed.newest_dismissed(&direct(P)));
        assert!(windowed.dismissed.is_empty());
        assert_eq!(preview_of(&model), "newest");
    }

    /// A re-base starts without the mark: the store's newest is the truth.
    /// Mutation: `summaries_listed` carrying `dismissed` over.
    #[test]
    fn a_relist_drops_the_dismissal() {
        let mut model = newer_hidden();
        let id = model.snackbar().expect("a snackbar").id;
        model.snackbar_closed(id);
        model.summaries_listed(
            vec![summary(P, 1, Table::Unread, 2, 2, "newer")],
            Some(RowId::from_stored(2)),
        );
        assert!(model.windowed.as_ref().unwrap().dismissed.is_empty());
        assert_eq!(preview_of(&model), "newer");
    }

    /// A path notice for a peer whose conversation the start summarised is
    /// kept, though no row of it is held: Chats' route indicator shows for
    /// it. One for a peer no conversation is with is not. Mutation: a path
    /// kept only for a peer with a held row.
    #[test]
    fn a_summarised_conversations_path_is_kept() {
        use interweave_human_client_api::ClientEvent;
        use interweave_transport_api::PeerPath;
        let mut model = UiModel::new();
        model.started(
            Vec::new(),
            vec![summary(P, 3, Table::Unread, 9, 9, "hi")],
            None,
        );
        assert!(model.messages(&direct(P)).is_empty(), "no row held");
        model.client_event(ClientEvent::PeerPath {
            peer: peer(P),
            path: PeerPath::Direct,
        });
        model.client_event(ClientEvent::PeerPath {
            peer: peer(Q),
            path: PeerPath::Direct,
        });
        assert_eq!(model.path(&direct(P)), Some(PeerPath::Direct));
        assert_eq!(model.path(&direct(Q)), None, "no conversation with Q");
    }
}
