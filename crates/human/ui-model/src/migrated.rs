// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The Stage 22 migration notice
//! (design/2026-11-19-stage22-migration-notice.md): what schema v14
//! discarded, as eight content-free counts the store kept in one
//! `settings` row (STATE.md §Migrations), and whether Chats shows the
//! banner for them in this session.
//!
//! The notice is the client's, never an identity's: every row it counts
//! was written before the update, when the client held one identity, and
//! its words name none (design §3, "Which identity"). So the composition
//! root holds one [`MigratedNotice`] for the session and tells it to every
//! identity's model alike.

use crate::labels::{UiText, by_count};

/// What schema v14 discarded, as the store counted it: each count one
/// thing a person would call gone or changed (design §1). The fields are
/// the store's counts under the names the dialog's lines use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MigratedCounts {
    /// Pending messages never attempted: not sent.
    pub not_sent: u64,
    /// Pending messages attempted before the update: they may have been
    /// sent, and are never said as not sent
    /// (`never_attempted_says_not_sent_and_attempted_never_does`). Direct
    /// and channel posts both count here, so no text names a peer or a
    /// channel (`the_may_have_reached_line_names_neither_a_peer_nor_a_channel`).
    pub may_have_reached: u64,
    /// Unread contact card proposals.
    pub cards: u64,
    /// Unread messages, no card among them.
    pub unread: u64,
    /// Kept messages.
    pub kept: u64,
    /// Conversations.
    pub conversations: u64,
    /// Contacts deleted with their last route.
    pub contacts: u64,
    /// Contacts merged into another contact of the same person.
    pub combined: u64,
}

/// One line of the dialog: its text, by the count's one/other form, and
/// the number that fills its `{n}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigratedLine {
    /// The line's text, a template holding `{n}`.
    pub text: UiText,
    /// The count, above zero.
    pub n: u64,
}

impl MigratedCounts {
    /// Whether any count is above zero: a row of zeros shows nothing
    /// (design §3).
    #[must_use]
    pub const fn any(&self) -> bool {
        self.not_sent != 0
            || self.may_have_reached != 0
            || self.cards != 0
            || self.unread != 0
            || self.kept != 0
            || self.conversations != 0
            || self.contacts != 0
            || self.combined != 0
    }

    /// The dialog's count lines: one per count above zero, in design §4's
    /// order -- the person's own sends first, those not sent before those
    /// that may have reached, then the card proposals, which a person may
    /// act on, then the rest -- each its one/other text by
    /// [`by_count`] (`lines_follow_section_4s_order_and_skip_zero`,
    /// `each_line_takes_its_one_form_at_1_and_its_other_form_past_it`).
    #[must_use]
    pub fn lines(&self) -> Vec<MigratedLine> {
        [
            (
                self.not_sent,
                UiText::MigratedNotSentOne,
                UiText::MigratedNotSent,
            ),
            (
                self.may_have_reached,
                UiText::MigratedMayHaveReachedOne,
                UiText::MigratedMayHaveReached,
            ),
            (self.cards, UiText::MigratedCardsOne, UiText::MigratedCards),
            (
                self.unread,
                UiText::MigratedUnreadOne,
                UiText::MigratedUnread,
            ),
            (self.kept, UiText::MigratedKeptOne, UiText::MigratedKept),
            (
                self.conversations,
                UiText::MigratedConversationsOne,
                UiText::MigratedConversations,
            ),
            (
                self.contacts,
                UiText::MigratedContactsOne,
                UiText::MigratedContacts,
            ),
            (
                self.combined,
                UiText::MigratedCombinedOne,
                UiText::MigratedCombined,
            ),
        ]
        .into_iter()
        .filter(|(n, _, _)| *n != 0)
        .map(|(n, one, other)| MigratedLine {
            text: by_count(n, one, other),
            n,
        })
        .collect()
    }
}

/// The notice in this session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MigratedNotice {
    /// No start has carried a count above zero.
    #[default]
    Absent,
    /// A start carried these counts, and the person has not pressed OK.
    Shown(MigratedCounts),
    /// The person pressed OK: gone for the rest of the session, whatever
    /// a later start carries (design §5).
    Acknowledged,
}

impl MigratedNotice {
    /// What a start carried: the row's counts, or `None` for a store that
    /// holds no row or whose row could not be read. An acknowledged notice
    /// stays gone -- the delete may have been refused, so the row can
    /// still be there (`an_acknowledged_notice_stays_gone_when_a_later_start_carries_the_row`);
    /// a shown one stays shown when a start carries nothing, since only
    /// OK takes it away (`a_shown_notice_stays_when_a_later_start_carries_none`);
    /// and a row of zeros shows nothing.
    #[must_use]
    pub const fn found(self, counts: Option<MigratedCounts>) -> Self {
        match (self, counts) {
            (Self::Acknowledged, _) => Self::Acknowledged,
            (_, Some(counts)) if counts.any() => Self::Shown(counts),
            (held, _) => held,
        }
    }

    /// The person pressed OK.
    #[must_use]
    pub const fn acknowledged(self) -> Self {
        Self::Acknowledged
    }

    /// Whether the banner is wanted: shown and not acknowledged. Where it
    /// goes under a session notice is the view's (design §3).
    #[must_use]
    pub const fn banner(&self) -> bool {
        matches!(self, Self::Shown(_))
    }

    /// The dialog's count lines; none unless shown.
    #[must_use]
    pub fn lines(&self) -> Vec<MigratedLine> {
        match self {
            Self::Shown(counts) => counts.lines(),
            Self::Absent | Self::Acknowledged => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: UiText, n: u64) -> MigratedLine {
        MigratedLine { text, n }
    }

    /// Every count at 2: the eight lines, each the other form, in §4's
    /// order; a row of zeros gives no line. Mutations: the array's
    /// not-sent and may-have-reached rows swapped fails the first
    /// assertion; the zero filter removed fails the second.
    #[test]
    fn lines_follow_section_4s_order_and_skip_zero() {
        let all = MigratedCounts {
            not_sent: 2,
            may_have_reached: 2,
            cards: 2,
            unread: 2,
            kept: 2,
            conversations: 2,
            contacts: 2,
            combined: 2,
        };
        assert_eq!(
            all.lines(),
            [
                line(UiText::MigratedNotSent, 2),
                line(UiText::MigratedMayHaveReached, 2),
                line(UiText::MigratedCards, 2),
                line(UiText::MigratedUnread, 2),
                line(UiText::MigratedKept, 2),
                line(UiText::MigratedConversations, 2),
                line(UiText::MigratedContacts, 2),
                line(UiText::MigratedCombined, 2),
            ]
        );
        assert_eq!(MigratedCounts::default().lines(), []);
        assert!(!MigratedCounts::default().any());
    }

    /// Only never-attempted pending: exactly one `MigratedNotSent` line
    /// (acceptance 3). Only attempted pending: `MigratedMayHaveReached`
    /// and no not-sent line, so an attempted send is never said as not
    /// sent (acceptance 4). Mutation: `may_have_reached` read into the
    /// not-sent row fails it.
    #[test]
    fn never_attempted_says_not_sent_and_attempted_never_does() {
        let only_not_sent = MigratedCounts {
            not_sent: 3,
            ..MigratedCounts::default()
        };
        assert_eq!(only_not_sent.lines(), [line(UiText::MigratedNotSent, 3)]);

        let only_attempted = MigratedCounts {
            may_have_reached: 3,
            ..MigratedCounts::default()
        };
        assert_eq!(
            only_attempted.lines(),
            [line(UiText::MigratedMayHaveReached, 3)]
        );
        assert!(
            only_attempted
                .lines()
                .iter()
                .all(|l| !matches!(l.text, UiText::MigratedNotSent | UiText::MigratedNotSentOne)),
            "an attempted send is never said as not sent"
        );
    }

    /// The may-have-reached line holds direct and channel posts alike
    /// (migration notice acceptance 4b), so its words name neither a peer
    /// nor a channel, in either form. Mutation: "the peer" written into
    /// `MigratedMayHaveReached` -- fails.
    #[test]
    fn the_may_have_reached_line_names_neither_a_peer_nor_a_channel() {
        for key in [
            UiText::MigratedMayHaveReachedOne,
            UiText::MigratedMayHaveReached,
        ] {
            let text = crate::labels::placeholder_en::text(key).to_ascii_lowercase();
            assert!(!text.contains("peer"), "{text}");
            assert!(!text.contains("channel"), "{text}");
        }
    }

    /// At 1 each line takes its one form, at 2 its other form.
    /// Mutation: `by_count`'s arguments swapped in any row fails it.
    #[test]
    fn each_line_takes_its_one_form_at_1_and_its_other_form_past_it() {
        let at = |n| MigratedCounts {
            not_sent: n,
            may_have_reached: n,
            cards: n,
            unread: n,
            kept: n,
            conversations: n,
            contacts: n,
            combined: n,
        };
        let one: Vec<UiText> = at(1).lines().iter().map(|l| l.text).collect();
        assert_eq!(
            one,
            [
                UiText::MigratedNotSentOne,
                UiText::MigratedMayHaveReachedOne,
                UiText::MigratedCardsOne,
                UiText::MigratedUnreadOne,
                UiText::MigratedKeptOne,
                UiText::MigratedConversationsOne,
                UiText::MigratedContactsOne,
                UiText::MigratedCombinedOne,
            ]
        );
        assert!(at(1).lines().iter().all(|l| l.n == 1));
        let other: Vec<UiText> = at(2).lines().iter().map(|l| l.text).collect();
        assert_eq!(
            other,
            [
                UiText::MigratedNotSent,
                UiText::MigratedMayHaveReached,
                UiText::MigratedCards,
                UiText::MigratedUnread,
                UiText::MigratedKept,
                UiText::MigratedConversations,
                UiText::MigratedContacts,
                UiText::MigratedCombined,
            ]
        );
    }

    fn some() -> MigratedCounts {
        MigratedCounts {
            unread: 1,
            ..MigratedCounts::default()
        }
    }

    /// OK, then a later start carrying the row again -- the delete was
    /// refused under a degraded store, so the row is still there: the
    /// banner stays gone. Mutation: `found` without its `Acknowledged`
    /// arm fails it.
    #[test]
    fn an_acknowledged_notice_stays_gone_when_a_later_start_carries_the_row() {
        let shown = MigratedNotice::Absent.found(Some(some()));
        assert!(shown.banner());
        let gone = shown.acknowledged();
        assert!(!gone.banner());
        let again = gone.found(Some(some()));
        assert_eq!(again, MigratedNotice::Acknowledged);
        assert!(!again.banner());
        assert!(again.lines().is_empty());
    }

    /// A shown notice is taken away by OK alone: a later start that
    /// carries no row (its read failed) or a row of zeros leaves it.
    /// A row of zeros shows nothing on its own. Mutation: `found`'s last
    /// arm answering `Absent` fails it.
    #[test]
    fn a_shown_notice_stays_when_a_later_start_carries_none() {
        let shown = MigratedNotice::Absent.found(Some(some()));
        assert_eq!(shown.found(None), shown);
        assert_eq!(shown.found(Some(MigratedCounts::default())), shown);
        assert_eq!(
            MigratedNotice::Absent.found(Some(MigratedCounts::default())),
            MigratedNotice::Absent,
            "a row of zeros shows nothing"
        );
        assert_eq!(MigratedNotice::Absent.found(None), MigratedNotice::Absent);
    }
}
