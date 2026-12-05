// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The channels an identity joined (design/2026-12-03-channel-join-leave.md;
//! `architecture/clients/human/STATE.md`, "An identity's joined
//! channels"): what the person typed on the Join page, read as a
//! `ChannelId` the transport would take, or refused with the first fault
//! the design names.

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
