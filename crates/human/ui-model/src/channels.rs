// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The channels an identity joined (design/2026-12-03-channel-join-leave.md;
//! `architecture/clients/human/STATE.md`, "An identity's joined
//! channels"): what the person typed on the Join page, read as a
//! `ChannelId` the transport would take, or refused with the first fault
//! the design names; and where each channel stands for the identity whose
//! model this is, which the Chats list, a conversation's line in its
//! composer's place, its overflow and its Details read.

use std::collections::{BTreeMap, BTreeSet};

use interweave_transport_api::ChannelId;
use unicode_segmentation::UnicodeSegmentation;

use crate::identities::Said;
use crate::labels::{UiText, visible_destination};

/// Why what was typed is not a channel ID, the first fault in the
/// design's order (§5.1, steps 2 and 3). A position counts grapheme
/// clusters, the first being 1, so a character typed as a letter and a
/// combining mark is one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdProblem {
    /// Nothing is left once the ends and one leading `#` are trimmed:
    /// `ChannelIdNeeded`.
    Needed,
    /// A character that is not allowed, other than a space:
    /// `ChannelIdChar`. The first cluster holding a scalar that is not
    /// ASCII, else the first byte outside the grammar. `char` is the whole
    /// cluster, a control or an invisible character in it named by its
    /// code point (`<U+200B>`), so the quotes never hold a blank
    /// (`a_character_is_a_cluster_and_an_invisible_one_is_named_by_its_code_point`).
    Char {
        /// The character as the refusal names it.
        char: String,
        /// Its place.
        position: usize,
    },
    /// A space inside the id, named in words: `ChannelIdSpace`.
    Space {
        /// Its place.
        position: usize,
    },
    /// More than [`ChannelId::MAX_BYTES`] characters, every one ASCII by
    /// then, so a character is a byte: `ChannelIdTooLong`.
    TooLong {
        /// How many were typed.
        count: usize,
    },
    /// The first character is not a letter or a digit: `ChannelIdFirst`.
    First,
}

impl IdProblem {
    /// The refusal's reason, filled.
    #[must_use]
    pub fn reason(&self) -> Said {
        match self {
            Self::Needed => Said::of(UiText::ChannelIdNeeded),
            Self::Char { char, position } => Said::of(UiText::ChannelIdChar)
                .with("char", char.clone())
                .with("position", position.to_string()),
            Self::Space { position } => {
                Said::of(UiText::ChannelIdSpace).with("position", position.to_string())
            }
            Self::TooLong { count } => {
                Said::of(UiText::ChannelIdTooLong).with("n", count.to_string())
            }
            Self::First => Said::of(UiText::ChannelIdFirst),
        }
    }
}

/// What was typed, trimmed as the Join page trims it (§5.1, step 1):
/// spaces and tabs at both ends dropped, then one leading `#`. `#` is no
/// byte of a `ChannelId`, so the trim never turns one channel into another:
/// an id typed whole reads as itself
/// (`a_typed_id_is_accepted_exactly_when_the_transport_parses_it`). It is
/// also what a refusal shows as "the id as typed".
#[must_use]
pub fn trimmed(text: &str) -> &str {
    let ends = text.trim_matches([' ', '\t']);
    ends.strip_prefix('#').unwrap_or(ends)
}

/// What was typed, as the `ChannelId` it names, or the first fault in the
/// design's order: empty, then a character that is not ASCII, then the
/// length, then the first character, then any other character. It is
/// `Ok` exactly when [`ChannelId::parse`] takes the trimmed text
/// (`a_typed_id_is_accepted_exactly_when_the_transport_parses_it`), so
/// the page never sends what the transport refuses, nor refuses what it
/// takes.
///
/// # Errors
///
/// The first [`IdProblem`].
pub fn typed(text: &str) -> Result<ChannelId, IdProblem> {
    let id = trimmed(text);
    if id.is_empty() {
        return Err(IdProblem::Needed);
    }
    // Before the length, so that a length is a count of ASCII characters,
    // the count the person reads (§5.1: 65 "é" are refused for the "é",
    // never as too long).
    if let Some((index, cluster)) = id.graphemes(true).enumerate().find(|(_, g)| !g.is_ascii()) {
        return Err(IdProblem::Char {
            char: visible_destination(cluster),
            position: index + 1,
        });
    }
    if id.len() > ChannelId::MAX_BYTES {
        return Err(IdProblem::TooLong { count: id.len() });
    }
    if !id.as_bytes()[0].is_ascii_alphanumeric() {
        return Err(IdProblem::First);
    }
    if let Some((index, cluster)) = id
        .graphemes(true)
        .enumerate()
        .find(|(_, g)| !g.bytes().all(allowed))
    {
        let position = index + 1;
        return Err(if cluster == " " {
            IdProblem::Space { position }
        } else {
            IdProblem::Char {
                char: visible_destination(cluster),
                position,
            }
        });
    }
    // Every fault the grammar names was refused above; the parse is the
    // transport's own word on it.
    ChannelId::parse(id).map_err(|_| IdProblem::First)
}

/// A byte the grammar takes past the first.
const fn allowed(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'/' | b'-')
}

/// Where a channel stands for the identity whose model this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelStanding {
    /// A stored join holds it, and the session did not refuse it.
    Joined,
    /// A stored join holds it, and the session refused it at its open or
    /// after (§8): `ChannelNotJoinedNow` on its row.
    NotJoinedNow,
    /// The configuration's (`channels.desired`), the first identity's
    /// alone: no Leave, also where a stored join names it too.
    Settings,
    /// Left in this run (§7.3): `ChannelLeftTag`.
    Left,
    /// Neither a stored join nor the configuration holds it and it was not
    /// left in this run: a failed Join's posts, or a channel left before a
    /// restart (§6.4; STATE.md, A 2026-12-05): `ChannelNotHeldTag`.
    NotHeld,
}

impl ChannelStanding {
    /// The words a Chats row ends its second line with, after the
    /// preview: a left or a not-joined channel's tag.
    #[must_use]
    pub const fn row_tag(self) -> Option<UiText> {
        match self {
            Self::Left => Some(UiText::ChannelLeftTag),
            Self::NotHeld => Some(UiText::ChannelNotHeldTag),
            Self::Joined | Self::NotJoinedNow | Self::Settings => None,
        }
    }

    /// The words a Chats row shows in its preview's place: a refused
    /// stored join's `ChannelNotJoinedNow` (§8). A row with no post reads
    /// `ChannelNoPostsYet` (§5.3) where this says nothing.
    #[must_use]
    pub const fn in_preview_place(self) -> Option<UiText> {
        match self {
            Self::NotJoinedNow => Some(UiText::ChannelNotJoinedNow),
            Self::Joined | Self::Settings | Self::Left | Self::NotHeld => None,
        }
    }

    /// Whether a post may be sent from its conversation: the composer
    /// shows, rather than a line in its place.
    const fn composes(self) -> bool {
        matches!(self, Self::Joined | Self::Settings)
    }

    /// Whether it is listed only while it holds an unread or kept post
    /// (STATE.md: "after a Leave the conversation stays listed while it
    /// holds an unread or kept row and no longer").
    pub(crate) const fn listed_while_held(self) -> bool {
        matches!(self, Self::Left | Self::NotHeld)
    }
}

/// What stands in a channel conversation's composer's place (§6.4, §7.3,
/// §8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLineView {
    /// `JoinRefusedLead` before `text` when the line's Join was refused;
    /// no id follows it, the conversation names the channel.
    pub lead: Option<UiText>,
    /// The line: `ChannelLeftLine`, `ChannelNotHeldLine`,
    /// `ChannelNotJoinedLine` (its `{reason}` filled from `reason`), or
    /// the refusal's reason after `lead`.
    pub text: Said,
    /// `ChannelNotJoinedLine`'s `{reason}`, which a view fills from its
    /// own rendering of this.
    pub reason: Option<Said>,
    /// The button at its end: `JoinAgain`, `JoinAction` or `TryAgain`.
    pub button: UiText,
    /// While its Join runs: the button's accessible name, `Joining`, and
    /// the button inert with progress in it.
    pub running: Option<Said>,
}

/// What the model knows of the identity whose model this is, for the
/// texts and the checks here.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ctx {
    /// It is the first identity: the configuration's channels are its.
    pub(crate) first: bool,
    /// Its name, isolated, with two or more identities held.
    pub(crate) name: Option<String>,
}

/// The channels of one identity, and the Join and Leave in hand.
#[derive(Debug, Clone, Default)]
pub(crate) struct Channels {
    /// The root said what is joined: before it, nothing here changes what
    /// a model shows, as for a root that names no channel.
    told: bool,
    /// The stored joins, with their `joined_at`.
    joined: BTreeMap<ChannelId, u64>,
    /// The configuration's channels, as the client read them at its start.
    configured: BTreeSet<ChannelId>,
    /// The stored joins the session does not hold now.
    refused: BTreeSet<ChannelId>,
    /// The channels left in this run, by the order of their Leave.
    left: BTreeMap<ChannelId, u64>,
}

/// `one` with one identity held, `named` naming it with two or more.
fn said_as(ctx: &Ctx, one: UiText, named: UiText) -> Said {
    match &ctx.name {
        Some(name) => Said::of(named).with("identity", name.clone()),
        None => Said::of(one),
    }
}

impl Channels {
    pub(crate) fn listed(&mut self, joined: Vec<(ChannelId, u64)>, configured: Vec<ChannelId>) {
        self.told = true;
        self.joined = joined.into_iter().collect();
        self.configured = configured.into_iter().collect();
        self.refused.retain(|c| self.joined.contains_key(c));
        // A channel joined again elsewhere -- another window, the command
        // line -- is no longer the one left here.
        self.left.retain(|c, _| !self.joined.contains_key(c));
    }

    pub(crate) fn refused_changed(&mut self, refused: Vec<ChannelId>) {
        self.refused = refused.into_iter().collect();
    }

    pub(crate) fn standing(&self, ctx: &Ctx, channel: &ChannelId) -> Option<ChannelStanding> {
        if !self.told {
            return None;
        }
        Some(if ctx.first && self.configured.contains(channel) {
            ChannelStanding::Settings
        } else if self.joined.contains_key(channel) {
            if self.refused.contains(channel) {
                ChannelStanding::NotJoinedNow
            } else {
                ChannelStanding::Joined
            }
        } else if self.left.contains_key(channel) {
            ChannelStanding::Left
        } else {
            ChannelStanding::NotHeld
        })
    }

    /// Every channel listed before any post: the stored joins at their
    /// `joined_at`, and for the first identity the configuration's, with
    /// no time.
    pub(crate) fn listed_before_posts(&self, ctx: &Ctx) -> Vec<(ChannelId, Option<u64>)> {
        if !self.told {
            return Vec::new();
        }
        let mut out: Vec<(ChannelId, Option<u64>)> = Vec::new();
        if ctx.first {
            out.extend(self.configured.iter().map(|c| (c.clone(), None)));
        }
        out.extend(
            self.joined
                .iter()
                .filter(|(c, _)| !(ctx.first && self.configured.contains(*c)))
                .map(|(c, at)| (c.clone(), Some(*at))),
        );
        out
    }

    /// The channel's Leave is offered: a stored join stands for it and the
    /// configuration does not name it for this identity (§7.1).
    pub(crate) fn leave_offered(&self, ctx: &Ctx, channel: &ChannelId) -> bool {
        matches!(
            self.standing(ctx, channel),
            Some(ChannelStanding::Joined | ChannelStanding::NotJoinedNow)
        )
    }

    pub(crate) fn details(&self, ctx: &Ctx, channel: &ChannelId) -> Option<Said> {
        (self.standing(ctx, channel) == Some(ChannelStanding::Settings)).then(|| {
            said_as(
                ctx,
                UiText::ChannelFromSettings,
                UiText::ChannelFromSettingsAs,
            )
        })
    }

    pub(crate) fn line(&self, ctx: &Ctx, channel: &ChannelId) -> Option<ChannelLineView> {
        let standing = self.standing(ctx, channel)?;
        if standing.composes() {
            return None;
        }
        let (text, reason, button) = match standing {
            ChannelStanding::NotJoinedNow => (
                Said::of(UiText::ChannelNotJoinedLine),
                Some(said_as(
                    ctx,
                    UiText::ChannelNotJoinedReason,
                    UiText::ChannelNotJoinedReasonAs,
                )),
                UiText::TryAgain,
            ),
            ChannelStanding::Left => (
                said_as(ctx, UiText::ChannelLeftLine, UiText::ChannelLeftLineAs),
                None,
                UiText::JoinAgain,
            ),
            _ => (
                said_as(
                    ctx,
                    UiText::ChannelNotHeldLine,
                    UiText::ChannelNotHeldLineAs,
                ),
                None,
                UiText::JoinAction,
            ),
        };
        Some(ChannelLineView {
            lead: None,
            text,
            reason,
            button,
            running: None,
        })
    }

    /// A left channel's conversation closed with nothing unread or kept:
    /// it leaves the list, and nothing of it need be remembered as left.
    pub(crate) fn forget_left(&mut self, channel: &ChannelId) {
        self.left.remove(channel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_id_is_trimmed_and_loses_one_leading_hash() {
        assert_eq!(typed(" #test.one ").unwrap().as_str(), "test.one");
        assert_eq!(typed("\t#test.one\t").unwrap().as_str(), "test.one");
        assert_eq!(typed("test.one").unwrap().as_str(), "test.one");
        assert_eq!(typed("##x"), Err(IdProblem::First), "one # only");
        assert_eq!(typed("# x"), Err(IdProblem::First), "a space after the #");
        assert_eq!(typed("#"), Err(IdProblem::Needed));
        assert_eq!(typed(" \t "), Err(IdProblem::Needed));
        assert_eq!(trimmed(" #Test One "), "Test One");
    }

    /// Design acceptance 3's four inputs, exactly. Mutation: the length
    /// checked before the non-ASCII character -- 65 "é" are 130 bytes and
    /// read as too long.
    #[test]
    fn each_refused_id_names_its_first_fault_in_the_designs_order() {
        assert_eq!(typed("Test One"), Err(IdProblem::Space { position: 5 }));
        assert_eq!(typed(".x"), Err(IdProblem::First));
        let long = "a".repeat(129);
        assert_eq!(typed(&long), Err(IdProblem::TooLong { count: 129 }));
        assert_eq!(
            typed(&"é".repeat(65)),
            Err(IdProblem::Char {
                char: "é".to_owned(),
                position: 1
            })
        );
        assert_eq!(
            IdProblem::Space { position: 5 }.reason().english(),
            "A space at position 5 is not allowed in a channel ID."
        );
        assert_eq!(
            IdProblem::TooLong { count: 129 }.reason().english(),
            "A channel ID has at most 128 characters. This one has 129."
        );
    }

    /// The ux proposal as built: a position counts clusters, a letter with
    /// a combining mark is one character named whole, and an invisible or
    /// control character is named by its code point. Mutation: positions
    /// counted in scalars -- the "!" after "é" reads at position 4.
    #[test]
    fn a_character_is_a_cluster_and_an_invisible_one_is_named_by_its_code_point() {
        assert_eq!(
            typed("ae\u{301}x"),
            Err(IdProblem::Char {
                char: "e\u{301}".to_owned(),
                position: 2
            })
        );
        assert_eq!(
            typed("a\u{200B}b"),
            Err(IdProblem::Char {
                char: "<U+200B>".to_owned(),
                position: 2
            })
        );
        assert_eq!(
            typed("ab\tc"),
            Err(IdProblem::Char {
                char: "<U+0009>".to_owned(),
                position: 3
            })
        );
        assert_eq!(
            typed("ab!c"),
            Err(IdProblem::Char {
                char: "!".to_owned(),
                position: 3
            })
        );
        assert_eq!(
            IdProblem::Char {
                char: "!".to_owned(),
                position: 3
            }
            .reason()
            .english(),
            "\"!\" at position 3 is not allowed in a channel ID."
        );
    }

    /// Over every string of up to three characters from an alphabet that
    /// holds each class the grammar and the trim name, and at the length
    /// bound: `typed` is `Ok` exactly when the transport parses the
    /// trimmed text, and names the same id. Mutation: `.` left out of
    /// `allowed` -- "a.b" is refused here and parsed there.
    #[test]
    fn a_typed_id_is_accepted_exactly_when_the_transport_parses_it() {
        let alphabet = [
            "a", "Z", "0", ".", "_", ":", "/", "-", "#", " ", "\t", "é", "\u{200B}", "!", "\n",
        ];
        let mut inputs: Vec<String> = vec![String::new()];
        for _ in 0..3 {
            let mut longer = Vec::new();
            for s in &inputs {
                for c in alphabet {
                    longer.push(format!("{s}{c}"));
                }
            }
            inputs.extend(longer);
        }
        for n in [127, 128, 129] {
            inputs.push("a".repeat(n));
            inputs.push(format!("#{}", "b".repeat(n)));
            inputs.push(format!(" {}-", "c".repeat(n - 1)));
        }
        for input in &inputs {
            let ours = typed(input);
            let theirs = ChannelId::parse(trimmed(input));
            assert_eq!(
                ours.as_ref().ok().map(ChannelId::as_str),
                theirs.as_ref().ok().map(ChannelId::as_str),
                "{input:?}: {ours:?} against {theirs:?}"
            );
            if let Ok(whole) = ChannelId::parse(input.as_str()) {
                assert_eq!(ours.as_ref(), Ok(&whole), "{input:?} reads as itself");
            }
        }
    }
}
