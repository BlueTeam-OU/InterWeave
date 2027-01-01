// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A message body as a view draws it: `chat-protocol`'s block tree,
//! flattened into lines of plain text, and the links it carries. Here
//! rather than in a view so that the first line a Chats preview cuts is
//! the same whether its row is held or read from the store for the start
//! (design/2026-10-27-start-window.md section 3): the facade has no view.
//!
//! The tree is the one parse of the remote bytes (ADR-0050 rule 6). What
//! leaves this module is plain text for `Text` elements -- never markup
//! for a second parser to read (architect-cto's B6 ruling: Slint's own
//! `StyledText` is not given remote-derived text). So inline emphasis,
//! strong, strikethrough and code spans are drawn as their text alone; a
//! link's label stays where it stood, and its destination becomes a
//! separate control; an image is a placeholder naming its alt text, or
//! only that it is an image when the alt text is empty or blank, and
//! nothing is fetched.
//!
//! A line leaves here in pieces within a piece's count ceiling
//! ([`PIECE_GRAPHEMES`], [`PIECE_LINES`]). That ceiling does not bound
//! what a piece draws -- a character's glyph is the font's, and 1,600
//! emoji draw past 8,000 logical px -- so HUMAN-CHAT.md's item extent
//! (Bounds, A 2026-11-07) is kept by measure, in the view that lays the
//! piece out. The desktop's software renderer keeps a
//! filled rectangle's geometry in 16 bits and panics on one taller than
//! 32,767 physical pixels, and a line's surfaces -- a code block's fill,
//! a quote's bar -- are as tall as the line (j92). Its text alone would
//! not: drawn with a vector font, as the desktop's are, one text item
//! 80,000 physical pixels tall was measured to draw.

use std::borrow::Cow;

use interweave_human_chat_protocol::{Block, Inline, Rendered};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::labels::{UiText, fill, placeholder_en, visible_destination};

/// How an image is named in text, from its alt text, in the interface's
/// words: what a body or a preview shows in an image's place, the same for
/// a view and the facade.
#[must_use]
pub fn image_text(alt: &str) -> String {
    if alt.trim().is_empty() {
        placeholder_en::text(UiText::ImageNotShownWithoutAlt).to_owned()
    } else {
        fill(placeholder_en::text(UiText::ImageNotShown), &[("alt", alt)])
    }
}

/// What a line is, which decides how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Running text: a paragraph, a list item's text, raw HTML shown
    /// literally.
    Text,
    /// A heading, its level 1 to 6.
    Heading(u8),
    /// A code block, as written.
    Code,
    /// A thematic break.
    Rule,
    /// A table's header row, its cells joined.
    TableHeader,
    /// A table body row, its cells joined.
    TableRow,
}

/// The most characters a link control's label holds as shown, each
/// weighed by [`crate::cluster::weight`]: the whole-body figure, which HUMAN-CHAT.md's Bounds give every
/// drawn item (A 2026-11-04 (ii)). A label is never cut, so past it a link
/// has no control.
pub const LABEL_GRAPHEMES: usize = 2000;

/// A link's control's label as a view shows it: its words and the
/// destination with every hidden code point spelled out
/// (`visible_destination`), whole, never cut.
#[must_use]
pub fn link_label(destination: &str) -> String {
    fill(
        placeholder_en::text(UiText::OpenLink),
        &[("destination", &visible_destination(destination))],
    )
}

/// Whether a link gets a control: only when its label, as shown, is within
/// [`LABEL_GRAPHEMES`] and holds no character past the cluster bound. A
/// label is never cut or replaced in part -- either could show one host
/// and open another -- so a link past either has its text drawn inert, as
/// a link of a scheme outside the allow-list does (HUMAN-CHAT.md, Bounds,
/// A 2026-11-04 (ii)).
fn has_control(destination: &str) -> bool {
    let label = link_label(destination);
    crate::cluster::weighted(&label) <= LABEL_GRAPHEMES && crate::cluster::fits(&label)
}

/// Whether a line is a piece of the line before it, and where it was cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// A line of its own.
    Starts,
    /// The rest of the line before, cut at a line break the text has:
    /// drawn against it, it reads as the text did.
    AfterBreak,
    /// The rest of the line before, cut inside a run with no line break,
    /// at a word boundary (or between characters where the run has none):
    /// that piece ends early, a ragged line the text did not have, the
    /// seam design/2026-11-04-long-message.md section 5.2 accepts.
    MidLine,
}

/// The most characters one drawn piece holds, each weighed by
/// [`crate::cluster::weight`]: the most the conversation's preview of a
/// cut body holds (design/2026-11-04-long-message.md section 6). A count
/// ceiling only: the drawn extent is the view's to keep, by measure.
pub const PIECE_GRAPHEMES: usize = 1600;

/// The most lines, as the text breaks them, one drawn piece holds: the
/// preview's line bound, for the same reason.
pub const PIECE_LINES: usize = 32;

/// Whether `grapheme` ends a line wherever it stands: a mandatory break of
/// UAX #14 -- LF, CR or CRLF, VT, FF, NEL, U+2028 and U+2029. The desktop's
/// text layout starts a new line at every one, not at LF alone, so a piece
/// that counted LF alone could hold a line for every character.
#[must_use]
pub fn is_line_break(grapheme: &str) -> bool {
    grapheme.ends_with([
        '\n', '\r', '\u{B}', '\u{C}', '\u{85}', '\u{2028}', '\u{2029}',
    ])
}

/// One drawn line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// What the line is.
    pub kind: Kind,
    /// How many lists and quotes it sits in.
    pub depth: usize,
    /// Whether any enclosing block is a quote.
    pub quoted: bool,
    /// A list item's marker on its first line: `•`, or `3.`. Each piece of
    /// that line carries it too, so a view can keep its room before the
    /// text and the pieces stay in line; the view draws and says it on the
    /// first piece.
    pub marker: String,
    /// Its text, plain: no markup is left in it.
    pub text: String,
    /// Whether it is a piece of the line before.
    pub join: Join,
}

/// A body: its lines, and its links' destinations in the order they
/// appear. Every destination is one the tree kept, so an allowlisted
/// scheme, and one whose control's label is within the figures
/// ([`link_label`]); the view checks the scheme again on activation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Body {
    /// The lines, in the order they are drawn.
    pub lines: Vec<Line>,
    /// The links' destinations, in the order they appear.
    pub links: Vec<String>,
}

/// Separates a table row's cells.
const CELL_SEPARATOR: &str = " | ";

/// `rendered`, flattened. `image` names an image placeholder from its alt
/// text, in the view's words.
pub fn flatten(rendered: &Rendered, image: &dyn Fn(&str) -> String) -> Body {
    pieced(whole(rendered, image))
}

/// [`flatten`], with each link's place: the index in the body's lines of
/// the last piece of the line its text is in, after which the reader
/// draws its control (design/2026-11-04-long-message.md section 5.1).
pub fn flatten_placed(rendered: &Rendered, image: &dyn Fn(&str) -> String) -> (Body, Vec<usize>) {
    placed(whole(rendered, image))
}

/// `whole`'s lines in pieces within the bounds, its links as they are.
pub(crate) fn pieced(whole: Whole) -> Body {
    placed(whole).0
}

/// [`pieced`], with each link's place as [`flatten_placed`] gives it.
fn placed(whole: Whole) -> (Body, Vec<usize>) {
    let mut lines = Vec::new();
    let mut last_piece = Vec::with_capacity(whole.lines.len());
    for line in whole.lines {
        lines.extend(line.into_pieces());
        last_piece.push(lines.len().saturating_sub(1));
    }
    let places = whole
        .links
        .iter()
        .map(|(line, _)| {
            last_piece
                .get(*line)
                .copied()
                .unwrap_or_else(|| lines.len().saturating_sub(1))
        })
        .collect();
    let destinations = whole.links.into_iter().map(|(_, link)| link).collect();
    (
        Body {
            lines,
            links: destinations,
        },
        places,
    )
}

/// A body before its lines are cut into pieces: each line whole, each
/// character past the cluster bound already one replacement, and each
/// link with the index of the line its text is in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Whole {
    pub(crate) lines: Vec<Line>,
    pub(crate) links: Vec<(usize, String)>,
    /// The plain-text fallback: one line of the source, whose line breaks
    /// are its lines.
    pub(crate) plain: bool,
}

/// `rendered`'s lines, whole.
pub(crate) fn whole(rendered: &Rendered, image: &dyn Fn(&str) -> String) -> Whole {
    let mut whole = Whole::default();
    match rendered {
        // Past a bound: the source as received, one block of plain text.
        Rendered::PlainText { source, .. } => {
            whole.plain = true;
            whole.lines.push(Line {
                kind: Kind::Text,
                depth: 0,
                quoted: false,
                marker: String::new(),
                text: source.clone(),
                join: Join::Starts,
            });
        }
        Rendered::Markdown(blocks) => {
            let mut walk = Walk {
                body: &mut whole,
                image,
                soft_break: ' ',
            };
            for block in blocks {
                walk.block(block, 0, false, "");
            }
        }
    }
    whole.lines = whole.lines.into_iter().map(Line::drawable).collect();
    whole
}

impl Line {
    /// This line with every character past the cluster bound drawn as one
    /// replacement ([`crate::cluster`]), before it is counted or cut.
    fn drawable(mut self) -> Self {
        if let Cow::Owned(text) = crate::cluster::drawable(&self.text) {
            self.text = text;
        }
        self
    }

    /// This line in pieces within the bounds, each with its marker.
    fn into_pieces(self) -> Vec<Self> {
        let cuts = pieces(&self.text);
        if cuts.len() == 1 {
            return vec![self];
        }
        cuts.iter()
            .map(|&(text, join)| Self {
                kind: self.kind,
                depth: self.depth,
                quoted: self.quoted,
                marker: self.marker.clone(),
                text: text.to_owned(),
                join,
            })
            .collect()
    }
}

/// `text` cut into pieces of at most [`PIECE_GRAPHEMES`] characters and
/// [`PIECE_LINES`] lines, each with how it joins the one before: at the
/// last line break inside the bound, whose break the cut takes the place
/// of; else at the last word boundary, the space before it kept with the
/// piece it ends; else between two characters. Never inside a character.
#[must_use]
pub fn pieces(text: &str) -> Vec<(&str, Join)> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut join = Join::Starts;
    loop {
        // Where the most a piece may hold ends, if `rest` holds more, and
        // the last break before that end. Ending at a piece's last break
        // drops the break, so the piece holds a line more than it breaks.
        // `beyond` is where the character after that end ends: a word may
        // begin at the end itself, which only the character after says.
        let mut cap = None;
        let mut beyond = rest.len();
        let mut last_break = None;
        let mut breaks = 0;
        let mut taken = 0;
        for (at, grapheme) in rest.grapheme_indices(true) {
            taken += crate::cluster::weight(grapheme);
            if taken > PIECE_GRAPHEMES {
                cap = Some(at);
                beyond = at + grapheme.len();
                break;
            }
            if is_line_break(grapheme) {
                breaks += 1;
                last_break = Some((at, grapheme.len()));
                if breaks == PIECE_LINES {
                    cap = Some(at);
                    break;
                }
            }
        }
        let Some(cap) = cap else {
            out.push((rest, join));
            return out;
        };
        let (end, next, next_join) = match last_break {
            Some((at, len)) if at > 0 => (at, at + len, Join::AfterBreak),
            _ => {
                let at = word_cut(&rest[..beyond], cap).unwrap_or(cap);
                (at, at, Join::MidLine)
            }
        };
        out.push((&rest[..end], join));
        rest = &rest[next..];
        if rest.is_empty() {
            return out;
        }
        join = next_join;
    }
}

/// `piece` in two near its middle, as [`crate::cluster::weight`] weighs
/// it, for a view whose layout measured it past the item extent
/// (HUMAN-CHAT.md Bounds, A 2026-11-07: split by measure, never by a
/// count -- the measure says whether to split, this only where): at the
/// line break nearest the middle, which the cut takes the place of; else
/// at the last word boundary up to the middle; else at the middle. Never
/// inside a character, and neither half empty. `None` for a piece of one
/// character, which no cut makes smaller.
#[must_use]
pub fn halves(piece: &str) -> Option<(&str, &str, Join)> {
    let total = crate::cluster::weighted(piece);
    let mut weight = 0;
    let mut middle = None;
    for (at, grapheme) in piece.grapheme_indices(true) {
        // Never at the start: a character weighs at least one.
        if weight * 2 >= total {
            middle = Some((at, at + grapheme.len()));
            break;
        }
        weight += crate::cluster::weight(grapheme);
    }
    let (middle, beyond) = middle?;
    // A break with something on both sides of it.
    let nearest_break = piece
        .grapheme_indices(true)
        .filter(|&(at, grapheme)| {
            is_line_break(grapheme) && at > 0 && at + grapheme.len() < piece.len()
        })
        .min_by_key(|&(at, _)| at.abs_diff(middle));
    if let Some((at, grapheme)) = nearest_break {
        return Some((
            &piece[..at],
            &piece[at + grapheme.len()..],
            Join::AfterBreak,
        ));
    }
    let at = word_cut(&piece[..beyond], middle).unwrap_or(middle);
    Some((&piece[..at], &piece[at..], Join::MidLine))
}

/// The last word boundary in `head`, past its start and at most `cap`,
/// where a word begins, so that the next piece starts with a word and not
/// with the space before it.
fn word_cut(head: &str, cap: usize) -> Option<usize> {
    head.split_word_bound_indices()
        .rev()
        .find(|&(at, word)| at > 0 && at <= cap && !word.starts_with(char::is_whitespace))
        .map(|(at, _)| at)
}

/// The first line of `rendered` as the person wrote it, as plain text:
/// the first non-blank line of the drawn text, with a soft line break
/// ending a line as it did in the source (design/2026-10-16-android-look.md
/// section 5.2: markup gone, a link's text kept). When no line draws text
/// -- a body of marks alone, ">" or "---" -- the first non-blank line of
/// `source`, the text `rendered` was rendered from, marks and all. Empty
/// only when the source is blank
/// (`a_body_of_marks_alone_previews_as_it_was_typed`).
pub fn first_line(rendered: &Rendered, source: &str, image: &dyn Fn(&str) -> String) -> String {
    let mut body = Whole::default();
    match rendered {
        Rendered::PlainText { source, .. } => return first_source_line(source).to_owned(),
        Rendered::Markdown(blocks) => {
            let mut walk = Walk {
                body: &mut body,
                image,
                soft_break: '\n',
            };
            for block in blocks {
                walk.block(block, 0, false, "");
            }
        }
    }
    // A line that draws only its marker -- an empty list item -- previews
    // as that marker, so "1." alone is not an empty preview (j424 D1); a
    // marker beside text is markup and goes. A body that draws no text
    // previews as it was typed (android-look 5.2, item 6;
    // `an_empty_container_draws_its_marker_and_previews_it`,
    // `a_body_of_marks_alone_previews_as_it_was_typed`).
    body.lines
        .iter()
        .find_map(|line| {
            line.text
                .lines()
                .map(str::trim)
                .find(|text| !text.is_empty())
                .or(Some(line.marker.as_str()))
                .filter(|shown| !shown.is_empty())
        })
        .unwrap_or_else(|| first_source_line(source))
        .to_owned()
}

/// The first non-blank line of `source`, its edge white space removed.
fn first_source_line(source: &str) -> &str {
    source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
}

struct Walk<'a> {
    body: &'a mut Whole,
    image: &'a dyn Fn(&str) -> String,
    /// What a soft line break becomes: a space where the body is drawn,
    /// and the line's end for a preview, which shows only the first.
    soft_break: char,
}

impl Walk<'_> {
    /// Push `block`'s lines. `marker` is given to its first line only:
    /// a list item's second paragraph is not numbered again.
    fn block(&mut self, block: &Block, depth: usize, quoted: bool, marker: &str) {
        let line = |kind, text| Line {
            kind,
            depth,
            quoted,
            marker: marker.to_owned(),
            text,
            join: Join::Starts,
        };
        match block {
            Block::Paragraph(content) => {
                let text = self.inlines(content);
                self.body.lines.push(line(Kind::Text, text));
            }
            Block::Heading { level, content } => {
                let text = self.inlines(content);
                self.body.lines.push(line(Kind::Heading(*level), text));
            }
            Block::Code { text, .. } => {
                // The final newline a fence leaves is not a line.
                let text = text.strip_suffix('\n').unwrap_or(text).to_owned();
                self.body.lines.push(line(Kind::Code, text));
            }
            Block::Html(html) => self.body.lines.push(line(Kind::Text, html.clone())),
            Block::Rule => self.body.lines.push(line(Kind::Rule, String::new())),
            Block::Table { header, rows, .. } => {
                let header = self.cells(header);
                self.body.lines.push(line(Kind::TableHeader, header));
                for row in rows {
                    let row = self.cells(row);
                    self.body.lines.push(Line {
                        marker: String::new(),
                        ..line(Kind::TableRow, row)
                    });
                }
            }
            // An empty container is still drawn, as its marker on a line of
            // its own: its lines come only from its inner blocks, so "1."
            // or a bare ">" -- CommonMark's list with one empty item, its
            // empty quote -- would otherwise draw nothing at all, and the
            // person's message would be an empty bubble (j424 D1;
            // `an_empty_container_draws_its_marker_and_previews_it`).
            Block::Quote(blocks) if blocks.is_empty() => {
                self.body.lines.push(Line {
                    depth: depth + 1,
                    quoted: true,
                    ..line(Kind::Text, String::new())
                });
            }
            Block::Quote(blocks) => {
                for (i, inner) in blocks.iter().enumerate() {
                    let marker = if i == 0 { marker } else { "" };
                    self.block(inner, depth + 1, true, marker);
                }
            }
            Block::List { start, items } => {
                for (n, item) in items.iter().enumerate() {
                    let marker = match start {
                        Some(first) => format!("{}.", first.saturating_add(n as u64)),
                        None => "\u{2022}".to_owned(),
                    };
                    if item.is_empty() {
                        self.body.lines.push(Line {
                            depth: depth + 1,
                            marker: marker.clone(),
                            ..line(Kind::Text, String::new())
                        });
                    }
                    for (i, inner) in item.iter().enumerate() {
                        let marker = if i == 0 { marker.as_str() } else { "" };
                        self.block(inner, depth + 1, quoted, marker);
                    }
                }
            }
        }
    }

    fn cells(&mut self, cells: &[Vec<Inline>]) -> String {
        cells
            .iter()
            .map(|cell| self.inlines(cell))
            .collect::<Vec<_>>()
            .join(CELL_SEPARATOR)
    }

    fn inlines(&mut self, content: &[Inline]) -> String {
        let mut text = String::new();
        self.push_inlines(content, &mut text);
        text
    }

    fn push_inlines(&mut self, content: &[Inline], out: &mut String) {
        for inline in content {
            match inline {
                Inline::Text(text) | Inline::Code(text) | Inline::Html(text) => out.push_str(text),
                Inline::Emphasis(inner) | Inline::Strong(inner) | Inline::Strikethrough(inner) => {
                    self.push_inlines(inner, out);
                }
                Inline::Link {
                    destination,
                    content,
                } => {
                    self.push_inlines(content, out);
                    if has_control(destination) {
                        // The line being built is pushed next, at this index.
                        let line = self.body.lines.len();
                        self.body.links.push((line, destination.clone()));
                    }
                }
                Inline::Image { alt, .. } => {
                    let alt = self.inlines(alt);
                    out.push_str(&(self.image)(&alt));
                }
                Inline::SoftBreak => out.push(self.soft_break),
                Inline::HardBreak => out.push('\n'),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use interweave_human_chat_protocol::render;

    use super::{Body, Kind, Line, flatten};

    #[test]
    fn a_preview_is_the_first_line_as_written_with_its_markup_gone() {
        let first = |source: &str| {
            super::first_line(&render(source), source, &|alt| format!("[image: {alt}]"))
        };
        assert_eq!(
            first("**Bold** and [the site](https://example.org)\nsecond"),
            "Bold and the site"
        );
        assert_eq!(first("\n\n# Title\n\nbody"), "Title");
        assert_eq!(first("---\n\n- item one\n- item two"), "item one");
        assert_eq!(first("```\nlet x = 1;\nlet y = 2;\n```"), "let x = 1;");
        assert_eq!(
            first("![a cat](https://example.org/c.png) hi"),
            "[image: a cat] hi"
        );
        assert_eq!(first(""), "");
    }

    fn body(source: &str) -> Body {
        flatten(&render(source), &|alt| format!("[image: {alt}]"))
    }

    fn line(kind: Kind, depth: usize, quoted: bool, marker: &str, text: &str) -> Line {
        Line {
            kind,
            depth,
            quoted,
            marker: marker.to_owned(),
            text: text.to_owned(),
            join: super::Join::Starts,
        }
    }

    #[test]
    fn blocks_become_lines_of_their_text_and_inline_marks_drop_to_text() {
        let got = body(
            "# Title\n\nSome *soft* and **strong** ~~gone~~ `code`.\n\n---\n\n```rust\nfn x() {}\n```\n",
        );
        assert_eq!(
            got.lines,
            [
                line(Kind::Heading(1), 0, false, "", "Title"),
                line(Kind::Text, 0, false, "", "Some soft and strong gone code."),
                line(Kind::Rule, 0, false, "", ""),
                line(Kind::Code, 0, false, "", "fn x() {}"),
            ]
        );
        assert!(got.links.is_empty());
    }

    #[test]
    fn lists_and_quotes_nest_by_depth_and_number_from_their_start() {
        let got = body("3. three\n4. four\n   - inner\n\n> quoted\n> > deeper\n");
        assert_eq!(
            got.lines,
            [
                line(Kind::Text, 1, false, "3.", "three"),
                line(Kind::Text, 1, false, "4.", "four"),
                line(Kind::Text, 2, false, "\u{2022}", "inner"),
                line(Kind::Text, 1, true, "", "quoted"),
                line(Kind::Text, 2, true, "", "deeper"),
            ]
        );
    }

    /// j424 D1: "1." is a list of one EMPTY item, and a bare ">" an empty
    /// quote; each still draws a line, and the preview of "1." is "1.".
    #[test]
    fn an_empty_container_draws_its_marker_and_previews_it() {
        assert_eq!(body("1.").lines, [line(Kind::Text, 1, false, "1.", "")]);
        assert_eq!(
            body("1. one\n2.\n-\n").lines,
            [
                line(Kind::Text, 1, false, "1.", "one"),
                line(Kind::Text, 1, false, "2.", ""),
                line(Kind::Text, 1, false, "\u{2022}", ""),
            ]
        );
        assert_eq!(body(">").lines, [line(Kind::Text, 1, true, "", "")]);
        assert_eq!(
            body("- > \n").lines,
            [line(Kind::Text, 2, true, "\u{2022}", "")]
        );
        let first =
            |source: &str| super::first_line(&render(source), source, &|alt| alt.to_owned());
        assert_eq!(first("1."), "1.");
        assert_eq!(first("1.\n2. two"), "1.");
        assert_eq!(first("- item one"), "item one", "a marker beside text goes");
        assert_eq!(first(">"), ">");
    }

    /// Android look 5.2 and item 6: a message that draws only marks still
    /// previews -- a drawn marker as drawn, and a body that draws no text
    /// as its first non-blank line typed, edge white space removed -- and
    /// the first line that draws text wins over a marks-only one above it.
    /// Mutations: the source fallback removed (">" previews as nothing);
    /// the fallback taken before the drawn lines ("> hello" previews as
    /// "> hello").
    #[test]
    fn a_body_of_marks_alone_previews_as_it_was_typed() {
        let first =
            |source: &str| super::first_line(&render(source), source, &|alt| alt.to_owned());
        assert_eq!(first("1."), "1.");
        assert_eq!(first("-"), "\u{2022}", "the marker the bubble draws");
        assert_eq!(first(">"), ">");
        assert_eq!(first("  ---  "), "---");
        assert_eq!(first("#"), "#");
        assert_eq!(first("\n\n>\n"), ">", "the first non-blank line");
        assert_eq!(first("> hello"), "hello");
        assert_eq!(first("1. milk"), "milk");
        assert_eq!(first(">\n\nhello"), "hello", "a line that draws text wins");
    }

    #[test]
    fn a_link_keeps_its_label_in_place_and_its_destination_becomes_a_link() {
        let got = body("See [the docs](https://example.org/a) and [mail](mailto:a@example.org).");
        assert_eq!(
            got.lines,
            [line(Kind::Text, 0, false, "", "See the docs and mail.")]
        );
        assert_eq!(got.links, ["https://example.org/a", "mailto:a@example.org"]);
    }

    #[test]
    fn a_link_outside_the_allowlist_is_its_text_alone() {
        let got = body("[click](javascript:alert(1)) and [file](file:///etc/passwd)");
        assert_eq!(
            got.lines,
            [line(Kind::Text, 0, false, "", "click and file")]
        );
        assert!(got.links.is_empty(), "no control for an inert link");
    }

    /// Each link's place is the last piece of the line its text is in:
    /// a line cut into pieces puts it after the last, and a line with two
    /// links places both there (section 5.1).
    #[test]
    fn a_link_is_placed_after_the_last_piece_of_its_line() {
        let long = "word ".repeat(1_000);
        let source = format!(
            "[a](https://e.org/1) first\n\nmiddle\n\n{long}[b](https://e.org/2) and [c](https://e.org/3)\n\nlast"
        );
        let (drawn, places) = super::flatten_placed(&render(&source), &|alt| alt.to_owned());
        assert_eq!(drawn, body(&source), "the same body as flatten");
        assert_eq!(drawn.links.len(), 3);
        let long_pieces = drawn.lines.len() - 3;
        assert!(long_pieces > 1, "the long line is cut: {long_pieces}");
        assert_eq!(places, [0, 1 + long_pieces, 1 + long_pieces]);
        assert_eq!(
            drawn.lines[places[1] + 1].text,
            "last",
            "after the long line's last piece"
        );
    }

    #[test]
    fn an_image_is_a_placeholder_naming_its_alt_and_never_a_link() {
        let got = body("![a cat](https://example.org/cat.png)");
        assert_eq!(
            got.lines,
            [line(Kind::Text, 0, false, "", "[image: a cat]")]
        );
        assert!(got.links.is_empty(), "the image's address is not offered");
    }

    #[test]
    fn raw_html_is_literal_text() {
        let got = body("<b>bold?</b>\n\ninline <i>x</i> html\n");
        assert_eq!(
            got.lines,
            [
                line(Kind::Text, 0, false, "", "<b>bold?</b>"),
                line(Kind::Text, 0, false, "", "inline <i>x</i> html"),
            ]
        );
    }

    #[test]
    fn a_table_is_a_header_and_rows_of_joined_cells() {
        let got = body("| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n");
        assert_eq!(
            got.lines,
            [
                line(Kind::TableHeader, 0, false, "", "a | b"),
                line(Kind::TableRow, 0, false, "", "1 | 2"),
                line(Kind::TableRow, 0, false, "", "3 | 4"),
            ]
        );
    }

    #[test]
    fn a_source_past_a_bound_is_one_line_of_the_source() {
        let deep = format!("{}x", "> ".repeat(17));
        let got = body(&deep);
        assert_eq!(got.lines, [line(Kind::Text, 0, false, "", &deep)]);
        assert!(got.links.is_empty());
    }

    mod halves {
        use super::super::{Join, halves};

        #[test]
        fn one_character_has_no_halves() {
            assert_eq!(halves(""), None);
            assert_eq!(halves("x"), None);
            assert_eq!(halves("e\u{301}"), None, "one character of two code points");
        }

        #[test]
        fn running_text_is_cut_where_a_word_begins_up_to_the_middle() {
            let (head, tail, join) = halves("one two three four").expect("halves");
            assert_eq!(
                (head, tail, join),
                ("one two ", "three four", Join::MidLine)
            );
        }

        #[test]
        fn a_run_with_no_word_boundary_is_cut_at_its_middle_never_inside_a_character() {
            assert_eq!(
                halves(&"x".repeat(10)),
                Some(("xxxxx", "xxxxx", Join::MidLine))
            );
            let run = "e\u{301}".repeat(5);
            let (head, tail, _) = halves(&run).expect("halves");
            // Five characters: the head takes the middle one.
            assert_eq!(head, "e\u{301}".repeat(3), "whole characters");
            assert_eq!(tail, "e\u{301}".repeat(2));
        }

        #[test]
        fn the_middle_is_by_weight() {
            // Four wide characters weigh as the eight narrow ones after
            // them, all of one word (Hangul and Latin letters join), so
            // only the weight places the cut.
            let text = format!("{}{}", "\u{AC00}".repeat(4), "a".repeat(8));
            let (head, tail, _) = halves(&text).expect("halves");
            assert_eq!(head, "\u{AC00}".repeat(4));
            assert_eq!(tail, "a".repeat(8));
        }

        #[test]
        fn the_line_break_nearest_the_middle_is_taken_and_dropped() {
            let (head, tail, join) = halves("aaaaaaaa\nb\ncccccccc").expect("halves");
            assert_eq!(
                (head, tail, join),
                ("aaaaaaaa\nb", "cccccccc", Join::AfterBreak)
            );
            // A break nothing follows divides nothing.
            assert_eq!(halves("aaaa\n").map(|h| h.2), Some(Join::MidLine));
        }
    }

    mod pieces {
        use unicode_segmentation::UnicodeSegmentation as _;

        use super::super::{Join, Kind, PIECE_GRAPHEMES, PIECE_LINES, pieces};
        use super::body;

        /// Characters as the piece's ceiling counts them: weighed.
        fn graphemes(text: &str) -> usize {
            crate::cluster::weighted(text)
        }

        /// The text again, from its pieces: a break where one was cut.
        fn joined(cut: &[(&str, Join)]) -> String {
            let mut text = String::new();
            for &(piece, join) in cut {
                if join == Join::AfterBreak {
                    text.push('\n');
                }
                text.push_str(piece);
            }
            text
        }

        /// A piece's lines as the layout breaks them.
        fn lines(piece: &str) -> usize {
            1 + piece
                .graphemes(true)
                .filter(|g| super::super::is_line_break(g))
                .count()
        }

        #[test]
        fn every_mandatory_break_counts_as_a_line() {
            for brk in ["\r", "\u{B}", "\u{C}", "\u{85}", "\u{2028}", "\u{2029}"] {
                let text = format!("a{brk}").repeat(PIECE_GRAPHEMES / 2);
                let cut = pieces(&text);
                within_bounds(&cut);
                assert!(cut.len() > 1, "{brk:?} breaks a line");
                assert_eq!(
                    lines(cut[0].0),
                    PIECE_LINES,
                    "{brk:?}: a piece takes all it may"
                );
                assert_eq!(
                    cut[1].1,
                    Join::AfterBreak,
                    "{brk:?} is cut at, not inside a run"
                );
            }
        }

        fn within_bounds(cut: &[(&str, Join)]) {
            for &(piece, _) in cut {
                assert!(
                    graphemes(piece) <= PIECE_GRAPHEMES,
                    "{} characters",
                    graphemes(piece)
                );
                assert!(lines(piece) <= PIECE_LINES, "{} lines", lines(piece));
            }
        }

        #[test]
        fn a_line_within_both_bounds_is_one_piece() {
            let text = "x".repeat(PIECE_GRAPHEMES);
            assert_eq!(pieces(&text), [(text.as_str(), Join::Starts)]);
            let lines = vec!["line"; PIECE_LINES].join("\n");
            assert_eq!(pieces(&lines), [(lines.as_str(), Join::Starts)]);
        }

        #[test]
        fn lines_past_the_bound_are_cut_at_a_break_which_the_cut_replaces() {
            let text = (0..=PIECE_LINES * 3)
                .map(|n| format!("line {n}"))
                .collect::<Vec<_>>()
                .join("\n");
            let cut = pieces(&text);
            within_bounds(&cut);
            assert_eq!(cut.len(), 4);
            assert_eq!(
                cut[0].0.lines().count(),
                PIECE_LINES,
                "a piece takes all the lines it may"
            );
            assert_eq!(cut[0].1, Join::Starts);
            assert!(cut[1..].iter().all(|&(_, join)| join == Join::AfterBreak));
            assert!(
                cut.iter()
                    .all(|&(piece, _)| !piece.starts_with('\n') && !piece.ends_with('\n'))
            );
            assert_eq!(joined(&cut), text);
        }

        #[test]
        fn a_run_with_no_break_is_cut_where_a_word_begins() {
            let text = "a word or two, ".repeat(400);
            let cut = pieces(&text);
            within_bounds(&cut);
            assert!(cut.len() > 1);
            assert!(cut[1..].iter().all(|&(_, join)| join == Join::MidLine));
            for &(piece, _) in &cut[1..] {
                assert!(
                    piece.starts_with(|c: char| c.is_alphanumeric()),
                    "{:?}",
                    &piece[..10]
                );
            }
            assert_eq!(joined(&cut), text, "nothing dropped, nothing repeated");
        }

        #[test]
        fn a_cut_never_leaves_the_next_piece_starting_with_spaces() {
            // The bound falls inside a run of spaces: the cut goes back to
            // where the last word began, the spaces kept with the first.
            let text = format!("a {}{}y", "x".repeat(PIECE_GRAPHEMES - 10), " ".repeat(20));
            let cut = pieces(&text);
            assert_eq!(cut[0], ("a ", Join::Starts));
            assert!(cut[1].0.starts_with('x'));
            assert_eq!(joined(&cut), text);
        }

        #[test]
        fn a_break_inside_the_bound_is_cut_at_before_a_word_boundary() {
            // The break is seamless, a word boundary is not.
            let text = format!("first\n{}", "word ".repeat(PIECE_GRAPHEMES));
            let cut = pieces(&text);
            assert_eq!(cut[0], ("first", Join::Starts));
            assert_eq!(cut[1].1, Join::AfterBreak);
            assert_eq!(joined(&cut), text);
        }

        #[test]
        fn a_run_with_no_word_boundary_is_cut_between_characters_never_inside_one() {
            // One word of combining sequences, then of a family emoji: a
            // grapheme of several code points, which a cut must not part.
            // The emoji weighs two, so its run takes twice the pieces.
            for (unit, n) in [
                ("e\u{301}", 3),
                ("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}", 5),
            ] {
                let text = unit.repeat(PIECE_GRAPHEMES * 2 + 5);
                let cut = pieces(&text);
                within_bounds(&cut);
                assert_eq!(cut.len(), n, "{unit:?}");
                assert_eq!(graphemes(cut[0].0), PIECE_GRAPHEMES);
                assert!(
                    cut.iter().all(|&(piece, _)| piece.starts_with(unit)),
                    "{unit:?}"
                );
                assert_eq!(joined(&cut), text);
            }
        }

        #[test]
        fn a_script_written_without_spaces_is_cut_between_its_characters() {
            // Each wide character weighs two: 3,200 of them are 6,400.
            let text = "\u{6f22}\u{5b57}".repeat(PIECE_GRAPHEMES);
            let cut = pieces(&text);
            within_bounds(&cut);
            assert_eq!(cut.len(), 4);
            assert_eq!(joined(&cut), text);
        }

        #[test]
        fn a_crlf_break_is_cut_whole() {
            let text = vec!["line"; PIECE_LINES + 1].join("\r\n");
            let cut = pieces(&text);
            assert_eq!(cut.len(), 2);
            assert!(
                !cut[0].0.ends_with('\r'),
                "the break is one character and goes whole"
            );
            assert_eq!(cut[1], ("line", Join::AfterBreak));
        }

        #[test]
        fn a_body_line_past_the_bound_leaves_flatten_in_pieces_its_marker_on_the_first() {
            let code = (0..=PIECE_LINES)
                .map(|n| format!("let x{n} = {n};"))
                .collect::<Vec<_>>();
            let got = body(&format!(
                "- item\n\n  ```\n  {}\n  ```\n",
                code.join("\n  ")
            ));
            let kinds = got
                .lines
                .iter()
                .map(|l| (l.kind, l.join))
                .collect::<Vec<_>>();
            assert_eq!(
                kinds,
                [
                    (Kind::Text, Join::Starts),
                    (Kind::Code, Join::Starts),
                    (Kind::Code, Join::AfterBreak),
                ]
            );
            assert_eq!(got.lines[2].text, code[PIECE_LINES]);
            assert!(
                got.lines[1..]
                    .iter()
                    .all(|l| l.depth == 1 && l.marker.is_empty())
            );

            let long = format!("3. {}", "word ".repeat(PIECE_GRAPHEMES));
            let got = body(&long);
            assert_eq!(
                got.lines.len(),
                pieces(&"word ".repeat(PIECE_GRAPHEMES)).len()
            );
            assert!(got.lines.len() > 1);
            assert_eq!(got.lines[0].marker, "3.");
            assert!(
                got.lines[1..]
                    .iter()
                    .all(|l| l.marker == "3." && l.join == Join::MidLine)
            );
        }
    }

    #[test]
    fn a_link_whose_label_would_pass_the_figures_gets_no_control_its_text_kept() {
        use super::{LABEL_GRAPHEMES, link_label};

        let words = link_label("").chars().count();
        let at = format!("https://e.org/{}", "a".repeat(LABEL_GRAPHEMES - words - 14));
        assert_eq!(
            link_label(&at).chars().count(),
            LABEL_GRAPHEMES,
            "the case at the bound"
        );
        let past = format!("{at}a");
        let got = body(&format!("[at]({at}) and [past]({past})"));
        assert_eq!(got.lines, [line(Kind::Text, 0, false, "", "at and past")]);
        assert_eq!(got.links, [at], "a label of 2,000 is drawn, of 2,001 not");

        // Short in the source, long as shown: each hidden code point is
        // spelled out on the label.
        let hidden = format!("https://e.org/a{}", "\u{FE0F}".repeat(LABEL_GRAPHEMES / 8));
        assert!(hidden.chars().count() < LABEL_GRAPHEMES);
        let got = body(&format!("[padded]({hidden})"));
        assert_eq!(got.lines, [line(Kind::Text, 0, false, "", "padded")]);
        assert!(got.links.is_empty(), "counted as shown, not as sent");
        // Few characters, weighed past the figure: a wide one counts two
        // (A 2026-11-07). The same path in narrow letters keeps its control.
        let half = LABEL_GRAPHEMES / 2;
        let wide = format!("https://e.org/{}", "\u{6F22}".repeat(half));
        let narrow = format!("https://e.org/{}", "a".repeat(half));
        assert!(link_label(&wide).chars().count() < LABEL_GRAPHEMES);
        let got = body(&format!("[wide]({wide}) and [narrow]({narrow})"));
        assert_eq!(got.links, [narrow], "weighed, the wide label is past");
    }

    #[test]
    fn a_character_past_the_cluster_bound_is_drawn_as_one_replacement() {
        use crate::cluster::{CLUSTER_CODE_POINTS, REPLACEMENT};

        let marked = |marks: usize| format!("a{}", "\u{301}".repeat(marks));
        let at = marked(CLUSTER_CODE_POINTS - 1);
        assert_eq!(
            body(&format!("x {at} y")).lines[0].text,
            format!("x {at} y")
        );
        for marks in [CLUSTER_CODE_POINTS, 255] {
            let got = body(&format!(
                "x {} y\n\n```\n{}\n```",
                marked(marks),
                marked(marks)
            ));
            assert_eq!(
                got.lines[0].text,
                format!("x {REPLACEMENT} y"),
                "{marks} marks"
            );
            assert_eq!(got.lines[1].text, REPLACEMENT.to_string(), "in code too");
        }
        // Past a bound, the source as one line: drawn the same way.
        let deep = format!("{}{}", "> ".repeat(17), marked(255));
        assert!(body(&deep).lines[0].text.ends_with(REPLACEMENT));

        // A link whose label would hold one gets no control.
        let got = body(&format!("[see](https://e.org/{})", marked(255)));
        assert_eq!(got.lines[0].text, "see");
        assert!(got.links.is_empty(), "a label is never drawn in part");
    }
}
