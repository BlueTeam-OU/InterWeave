// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The direction of text a person typed or received
//! (design/2026-10-16-android-look.md section 7's right-to-left item):
//! it stands at the side of its first strong character, and text with none
//! at the window's start edge, which is a view's to know.
//!
//! The toolkit orders the characters of each paragraph by that
//! paragraph's own first strong character, left to right with none (not
//! read by a test here: ui-slint's `tests/rtl_body.rs` leaves it to the
//! phone run).
//! What a view sets is the side a text stands at, and it gives all of a
//! text's paragraphs one side, a received message's drawn lines among
//! them. So the side is the first paragraph's that has a strong
//! character: a paragraph of digits alone does not decide it. Tests:
//! ui-slint's `tests/rtl_body.rs`
//! `received_digits_then_latin_paragraphs_stand_at_the_left`,
//! `received_hebrew_then_latin_paragraphs_stand_at_the_right` and
//! `received_latin_then_hebrew_paragraphs_stand_at_the_left` (the last
//! two `#[ignore]`d for a font that draws Hebrew), each every paragraph
//! at the first strong one's side; here
//! `a_paragraph_with_no_strong_character_gives_way_to_the_next`.

use icu_properties::CodePointMapData;
use icu_properties::props::BidiClass;

/// A strong direction: what a text's first strong character says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strong {
    /// A left-to-right letter (`Bidi_Class` L): Latin, Greek, Cyrillic,
    /// Han and most scripts.
    Ltr,
    /// A right-to-left letter (`Bidi_Class` R or AL): Hebrew, Arabic.
    Rtl,
}

/// The direction of `text`'s first strong character, as UAX #9's rules
/// P2 and P3 find a paragraph's, taken over its paragraphs in order: a
/// paragraph with no strong character is passed over for the next, and
/// `None` is a text where no paragraph has one (digits, punctuation,
/// emoji, spaces, an empty text). As P2 says, a character between an
/// isolate initiator (LRI, RLI, FSI) and its matching PDI is not looked
/// at, and an initiator with no matching PDI hides the rest of its
/// paragraph; a paragraph separator (`Bidi_Class` B: a line break among
/// them) ends every isolate. Embeddings and overrides (LRE, RLE, LRO, RLO)
/// are not strong and hide nothing, as in P2.
#[must_use]
pub fn first_strong(text: &str) -> Option<Strong> {
    let classes = CodePointMapData::<BidiClass>::new();
    let mut isolates: usize = 0;
    for c in text.chars() {
        match classes.get(c) {
            BidiClass::ParagraphSeparator => isolates = 0,
            BidiClass::LeftToRightIsolate
            | BidiClass::RightToLeftIsolate
            | BidiClass::FirstStrongIsolate => isolates += 1,
            BidiClass::PopDirectionalIsolate => isolates = isolates.saturating_sub(1),
            BidiClass::LeftToRight if isolates == 0 => return Some(Strong::Ltr),
            BidiClass::RightToLeft | BidiClass::ArabicLetter if isolates == 0 => {
                return Some(Strong::Rtl);
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{Strong, first_strong};

    #[test]
    fn latin_is_left_to_right() {
        assert_eq!(first_strong("hello"), Some(Strong::Ltr));
        assert_eq!(first_strong("  , Ada"), Some(Strong::Ltr));
    }

    #[test]
    fn hebrew_and_arabic_are_right_to_left() {
        assert_eq!(first_strong("שלום"), Some(Strong::Rtl));
        assert_eq!(first_strong("مرحبا"), Some(Strong::Rtl));
        // A mixed paragraph takes its first word's.
        assert_eq!(first_strong("שלום hello world"), Some(Strong::Rtl));
        assert_eq!(first_strong("hello שלום"), Some(Strong::Ltr));
    }

    #[test]
    fn digits_punctuation_emoji_and_nothing_have_no_strong_character() {
        assert_eq!(first_strong("1234"), None);
        assert_eq!(first_strong("1."), None);
        assert_eq!(first_strong("?!.,;:-()"), None);
        assert_eq!(first_strong("\u{1F600}\u{1F44D}"), None);
        assert_eq!(first_strong("   "), None);
        assert_eq!(first_strong(""), None);
        // Arabic-Indic digits are AN, not strong.
        assert_eq!(first_strong("\u{0661}\u{0662}"), None);
    }

    #[test]
    fn digits_then_a_letter_take_the_letters() {
        assert_eq!(first_strong("12 Ada"), Some(Strong::Ltr));
        assert_eq!(first_strong("12 שלום"), Some(Strong::Rtl));
    }

    #[test]
    fn a_paragraph_with_no_strong_character_gives_way_to_the_next() {
        assert_eq!(first_strong("123\nhello"), Some(Strong::Ltr));
        assert_eq!(first_strong("123\nשלום"), Some(Strong::Rtl));
        assert_eq!(first_strong("1.\n\n?\u{2029}مرحبا"), Some(Strong::Rtl));
        assert_eq!(first_strong("123\n456"), None);
    }

    #[test]
    fn the_first_paragraph_with_a_strong_character_decides() {
        assert_eq!(first_strong("שלום\nhello"), Some(Strong::Rtl));
        assert_eq!(first_strong("hello\nשלום"), Some(Strong::Ltr));
    }

    #[test]
    fn an_isolate_is_not_looked_into() {
        // FSI Ada PDI, then Hebrew: the isolate is passed over.
        assert_eq!(first_strong("\u{2068}Ada\u{2069} שלום"), Some(Strong::Rtl));
        assert_eq!(
            first_strong("\u{2067}שלום\u{2069} hello"),
            Some(Strong::Ltr)
        );
        assert_eq!(first_strong("\u{2066}hello\u{2069}"), None);
        // Nested: the outer PDI is the match.
        assert_eq!(
            first_strong("\u{2068}a\u{2066}b\u{2069}c\u{2069}שלום"),
            Some(Strong::Rtl)
        );
    }

    #[test]
    fn an_unmatched_isolate_hides_the_rest_of_its_paragraph_only() {
        assert_eq!(first_strong("\u{2068}hello"), None);
        assert_eq!(first_strong("\u{2068}hello\nשלום"), Some(Strong::Rtl));
        // A PDI with nothing open is no strong character and opens nothing.
        assert_eq!(first_strong("\u{2069}hello"), Some(Strong::Ltr));
    }

    #[test]
    fn embeddings_and_marks_hide_nothing() {
        // RLE then Latin: the embedding is not strong and hides nothing.
        assert_eq!(first_strong("\u{202B}hello\u{202C}"), Some(Strong::Ltr));
        // A right-to-left mark is a strong character (R).
        assert_eq!(first_strong("\u{200F}hello"), Some(Strong::Rtl));
    }
}
