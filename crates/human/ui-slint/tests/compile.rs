// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The views compile without a single diagnostic.
//!
//! The build compiles `ui/app.slint` too, but a warning there is printed
//! and the build goes on, and Slint 1.18 warns of a binding loop that it
//! "may cause panic at runtime". One such loop -- the panes' widths
//! following `narrow`, which reads the window's width, which Slint took
//! from the panes -- held a desktop window wider than 600 px whatever it
//! was resized to. So the views are compiled again here, as the build
//! does, and any warning fails.
//!
//! A warning or an error fails; an info does not. Slint 1.19 began
//! reporting infos, which its compiler calls suggestions that do not
//! affect the compilation: that no edition is set (the views keep 1.18's
//! language behaviour on purpose, since 1.19's changes layout, Flickable,
//! default geometry and states, a migration of its own), and that a
//! binding restates a property's default (35 in the views at the bump,
//! left as written).

#![allow(clippy::expect_used)]

use std::path::Path;

use i_slint_compiler::CompilerConfiguration;
use i_slint_compiler::diagnostics::BuildDiagnostics;
use i_slint_compiler::generator::OutputFormat;

#[test]
fn the_views_compile_without_a_warning() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/app.slint");
    let mut diag = BuildDiagnostics::default();
    let syntax = i_slint_compiler::parser::parse_file(&path, &mut diag);
    assert!(!diag.has_errors(), "{}", diag.to_string_vec().join("\n"));
    let syntax = syntax.expect("parsed");
    let config = CompilerConfiguration::new(OutputFormat::Llr);
    let (_, diag, _) =
        spin_on::spin_on(i_slint_compiler::compile_syntax_node(syntax, diag, config));
    let all: Vec<String> = diag
        .iter()
        .filter(|d| {
            matches!(
                d.level(),
                i_slint_compiler::diagnostics::DiagnosticLevel::Error
                    | i_slint_compiler::diagnostics::DiagnosticLevel::Warning
            )
        })
        .map(ToString::to_string)
        .collect();
    assert!(
        all.is_empty(),
        "the views compile with diagnostics:\n{}",
        all.join("\n")
    );
}

/// Every wrapped `Text` in the views carries a height of its own. Slint
/// 1.18 measures a word- or char-wrapped Text under a conditional or
/// repeated layout as if it did not wrap, a line short per wrapped line,
/// so a container sized from layout info ends before what it draws: the
/// card page's scroll stopped above Make a new key on a phone (j54's device
/// run on the Galaxy A40, 2026-11-03). `min-height: self.preferred-height`
/// is the cure, since a Text's own preferred height comes from the width
/// it is drawn at. Held for every one rather than for those under a
/// condition today, since a Text moves under one in a later change without
/// anyone looking at its height. Mutation: the line taken off any one.
#[test]
fn every_wrapped_text_has_a_height_of_its_own() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/app.slint");
    let source = std::fs::read_to_string(&path).expect("app.slint");
    let lines: Vec<&str> = source.lines().collect();
    let (checked, missing) = wrap_scan(&lines);
    // 113 when this was written: a floor, so a scan that stops finding
    // them fails rather than checks nothing.
    assert!(
        checked >= 100,
        "the scan found only {checked} wrapped Texts in app.slint"
    );
    assert!(
        missing.is_empty(),
        "wrapped Text without min-height: self.preferred-height:\n{}",
        missing.join("\n")
    );
}

/// The wrapped Texts the scan checked, and every line it refuses: a
/// wrapped Text without a height of its own, a wrap it cannot read.
fn wrap_scan(lines: &[&str]) -> (usize, Vec<String>) {
    let mut missing = Vec::new();
    let mut checked = 0_usize;
    for (at, line) in lines.iter().enumerate() {
        let code = code_of(line);
        let Some(value) = code
            .trim_start()
            .strip_prefix("wrap")
            .and_then(|rest| rest.trim_start().strip_prefix(':'))
        else {
            // A `wrap:` after something else on its line (a one-line
            // `Text { wrap: word-wrap; }`) is an element this scan cannot
            // read, so it is refused rather than passed unread.
            if binds_wrap(&code) {
                missing.push(format!("{}: wrap not on a line of its own", at + 1));
            }
            continue;
        };
        let value = value.trim().trim_end_matches(';').trim();
        // An expression such as `root.wraps ? word-wrap : no-wrap` is held
        // as wrapped when it names a wrapping mode; one naming no mode at
        // all cannot be read here, so it is refused rather than passed.
        if value == "no-wrap" {
            continue;
        }
        if !value.contains("word-wrap") && !value.contains("char-wrap") {
            missing.push(format!("{}: wrap bound to {value:?}", at + 1));
            continue;
        }
        let Some(open) = element_start(lines, at) else {
            missing.push(format!("{}: no element opens above it", at + 1));
            continue;
        };
        if element_name(lines[open]) != Some("Text") {
            continue;
        }
        checked += 1;
        let own = direct_bindings(lines, open);
        if !own.iter().any(|b| *b == "min-height" || *b == "height") {
            missing.push(format!("{}: {}", open + 1, lines[open].trim()));
        }
    }
    (checked, missing)
}

/// The scan itself refuses a one-line Text, which the line walk cannot
/// place, and passes the same Text written one binding to a line.
#[test]
fn the_wrap_scan_refuses_a_wrap_it_cannot_place() {
    let inline = ["Text { wrap: word-wrap; }"];
    let (_, missing) = wrap_scan(&inline);
    assert_eq!(missing, ["1: wrap not on a line of its own"]);
    let placed = [
        "Text {",
        "    wrap: word-wrap;",
        "    min-height: self.preferred-height;",
        "}",
    ];
    assert_eq!(wrap_scan(&placed), (1, Vec::new()));
}

/// Every field a person edits draws its own text, so each one replaces a
/// character past the cluster bound as its text changes, through the
/// `Drawn` global (HUMAN-CHAT.md, Clusters; j92): a `TextInput` that is not
/// read-only has `Drawn.drawable(self.text)` in its own block. A field added
/// without it would draw a pasted character of 256 code points and stop
/// the desktop. Mutation: the line taken out of any one.
#[test]
fn every_edited_field_draws_its_text_within_the_cluster_bound() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/app.slint");
    let source = std::fs::read_to_string(&path).expect("app.slint");
    let lines: Vec<&str> = source.lines().collect();
    let (checked, missing) = field_scan(&lines);
    // Four when this was written: a floor, so a scan that stops finding
    // them fails rather than checks nothing.
    assert!(checked >= 4, "the scan found only {checked} edited fields");
    assert!(
        missing.is_empty(),
        "an edited field without Drawn.drawable:\n{}",
        missing.join("\n")
    );
}

/// The edited `TextInput`s the scan checked, and each one it refuses.
fn field_scan(lines: &[&str]) -> (usize, Vec<String>) {
    let mut checked = 0_usize;
    let mut missing = Vec::new();
    for (open, line) in lines.iter().enumerate() {
        if element_name(&code_of(line)) != Some("TextInput") {
            continue;
        }
        let mut depth = 0_i32;
        let mut block = String::new();
        for line in &lines[open..] {
            depth += braces(line, '{') - braces(line, '}');
            block.push_str(&code_of(line));
            block.push('\n');
            if depth <= 0 {
                break;
            }
        }
        if block.contains("read-only: true") {
            continue;
        }
        checked += 1;
        if !block.contains("Drawn.drawable(self.text)") {
            missing.push(format!("{}: {}", open + 1, line.trim()));
        }
    }
    (checked, missing)
}

/// The field scan refuses an edited field without the replacement and
/// passes a read-only one and one with it.
#[test]
fn the_field_scan_refuses_a_field_without_the_replacement() {
    let bare = ["input := TextInput {", "    text <=> root.x;", "}"];
    assert_eq!(
        field_scan(&bare),
        (1, vec!["1: input := TextInput {".to_owned()])
    );
    let read_only = ["TextInput {", "    read-only: true;", "}"];
    assert_eq!(field_scan(&read_only), (0, Vec::new()));
    let kept = [
        "TextInput {",
        "    edited => { self.text = Drawn.drawable(self.text); }",
        "}",
    ];
    assert_eq!(field_scan(&kept), (1, Vec::new()));
}

/// Every accessible label and description in the views goes through
/// `Drawn.spoken`, so a U+FFFD a person sees is never given to a screen
/// reader as the mark itself, whichever text it is in -- a body, a name,
/// a title (design/2026-11-04-long-message.md section 6). A site written
/// without it reads the mark on whatever screen it is. Mutation: the call
/// taken off any one.
#[test]
fn every_accessible_text_goes_through_spoken() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/app.slint");
    let source = std::fs::read_to_string(&path).expect("app.slint");
    let lines: Vec<&str> = source.lines().collect();
    let (checked, missing) = spoken_scan(&lines);
    // 161 when this was written: a floor, so a scan that stops finding
    // them fails rather than checks nothing.
    assert!(
        checked >= 150,
        "the scan found only {checked} accessible texts"
    );
    assert!(
        missing.is_empty(),
        "an accessible text without Drawn.spoken:\n{}",
        missing.join("\n")
    );
}

/// The accessible labels and descriptions the scan checked, and each one
/// it refuses.
fn spoken_scan(lines: &[&str]) -> (usize, Vec<String>) {
    let mut checked = 0_usize;
    let mut missing = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let code = code_of(line);
        let Some(value) = ["accessible-label:", "accessible-description:"]
            .iter()
            .find_map(|key| code.trim().strip_prefix(key))
        else {
            continue;
        };
        checked += 1;
        let value = value.trim();
        if !(value.starts_with("Drawn.spoken(") && value.ends_with(");")) {
            missing.push(format!("{}: {}", index + 1, line.trim()));
        }
    }
    (checked, missing)
}

/// The spoken scan refuses a label or description not wrapped whole.
#[test]
fn the_spoken_scan_refuses_a_text_not_wrapped() {
    let lines = [
        "accessible-label: Drawn.spoken(self.text);",
        "accessible-description: Drawn.spoken(a ? b : c);",
        "accessible-label: self.text;",
        "accessible-description: Drawn.spoken(a) + b;",
    ];
    assert_eq!(
        spoken_scan(&lines),
        (
            4,
            vec![
                "3: accessible-label: self.text;".to_owned(),
                "4: accessible-description: Drawn.spoken(a) + b;".to_owned(),
            ]
        )
    );
}

/// Every elided `Text` in the views is drawn inside a box that clips it:
/// its parent a layout, and that layout's parent an element binding
/// `clip: true`. Slint 1.18.1 clips a Text to its own box only under
/// `overflow: clip`, so under `elide` a character at the cluster bound drew
/// its 31 stacked marks up to the nearest clipping ancestor: over a Chats
/// row's name, and from the conversation's title through the status bar
/// (tests/android-e2e/runs/2026-11-13-samsung-a40-cluster-bound.md).
/// Mutation: `clip: true` taken off `OneLine` or `FocusHeading`'s box.
#[test]
fn every_elided_text_is_clipped_to_its_box() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/app.slint");
    let source = std::fs::read_to_string(&path).expect("app.slint");
    let lines: Vec<&str> = source.lines().collect();
    let (checked, missing) = elide_scan(&lines);
    // Two when this was written, `OneLine`'s and `FocusHeading`'s: a
    // floor, so a scan that stops finding them fails rather than checks
    // nothing.
    assert!(checked >= 2, "the scan found only {checked} elided Texts");
    assert!(
        missing.is_empty(),
        "an elided Text not in a clipping box:\n{}",
        missing.join("\n")
    );
}

/// The elided Texts the scan checked, and each one it refuses: an
/// `overflow` naming `elide` outside a Text, or a Text whose parent is not
/// a layout inside an element binding `clip: true`.
fn elide_scan(lines: &[&str]) -> (usize, Vec<String>) {
    let mut checked = 0_usize;
    let mut missing = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let code = code_of(line);
        let Some(value) = code
            .trim_start()
            .strip_prefix("overflow")
            .and_then(|rest| rest.trim_start().strip_prefix(':'))
        else {
            continue;
        };
        if !value.contains("elide") {
            continue;
        }
        let place = |what: &str| format!("{}: {what}", at + 1);
        let Some(open) = element_start(lines, at) else {
            missing.push(place("no element opens above it"));
            continue;
        };
        if element_name(lines[open]) != Some("Text") {
            missing.push(place("elide outside a Text"));
            continue;
        }
        checked += 1;
        let layout = element_start(lines, open);
        let in_layout = layout
            .and_then(|l| element_name(lines[l]))
            .is_some_and(|name| name.ends_with("Layout"));
        let boxed = layout
            .and_then(|l| element_start(lines, l))
            .is_some_and(|b| binds_clip_true(lines, b));
        if !(in_layout && boxed) {
            missing.push(format!("{}: {}", open + 1, lines[open].trim()));
        }
    }
    (checked, missing)
}

/// Whether the element opening at `open` binds `clip: true` itself, not
/// in a child.
fn binds_clip_true(lines: &[&str], open: usize) -> bool {
    let mut depth = 0_i32;
    for line in &lines[open + 1..] {
        if depth == 0 && code_of(line).trim() == "clip: true;" {
            return true;
        }
        depth += braces(line, '{') - braces(line, '}');
        if depth < 0 {
            return false;
        }
    }
    false
}

/// The elide scan passes a Text in a layout in a clipping box, and refuses
/// one whose box does not clip, one with no layout between, a clip bound
/// only in a child, and an elide outside a Text.
#[test]
fn the_elide_scan_refuses_an_unclipped_elided_text() {
    let clipped = [
        "Rectangle {",
        "    clip: true;",
        "    HorizontalLayout {",
        "        Text {",
        "            overflow: elide;",
        "        }",
        "    }",
        "}",
    ];
    assert_eq!(elide_scan(&clipped), (1, Vec::new()));
    let open = [
        "Rectangle {",
        "    clip: false;",
        "    HorizontalLayout {",
        "        Text {",
        "            overflow: root.wraps ? clip : elide;",
        "        }",
        "    }",
        "}",
    ];
    assert_eq!(elide_scan(&open), (1, vec!["4: Text {".to_owned()]));
    let no_layout = [
        "Rectangle {",
        "    clip: true;",
        "    Text {",
        "        overflow: elide;",
        "    }",
        "}",
    ];
    assert_eq!(elide_scan(&no_layout), (1, vec!["3: Text {".to_owned()]));
    let child_clip = [
        "Rectangle {",
        "    HorizontalLayout {",
        "        Rectangle { clip: true; }",
        "        Text {",
        "            overflow: elide;",
        "        }",
        "    }",
        "}",
    ];
    assert_eq!(elide_scan(&child_clip), (1, vec!["4: Text {".to_owned()]));
    let not_text = ["Foo {", "    overflow: elide;", "}"];
    assert_eq!(
        elide_scan(&not_text),
        (0, vec!["2: elide outside a Text".to_owned()])
    );
}

/// The line that opens the element holding line `at`: walking up, the
/// first `{` not closed in between.
fn element_start(lines: &[&str], at: usize) -> Option<usize> {
    let mut depth = 0_i32;
    for index in (0..at).rev() {
        let line = lines[index];
        depth += braces(line, '}') - braces(line, '{');
        if depth < 0 {
            return Some(index);
        }
    }
    None
}

/// The element type an opening line names: `Text {`, `name := Text {`,
/// `if cond: Text {`, `for x in xs: Text {`.
fn element_name(line: &str) -> Option<&str> {
    let head = line.trim().strip_suffix('{')?.trim_end();
    let head = head.rsplit(":=").next()?.trim();
    let head = head.rsplit(": ").next()?.trim();
    head.split_whitespace().last()
}

/// The names of the bindings written directly in the element opening at
/// `open`, not in its children.
fn direct_bindings<'a>(lines: &[&'a str], open: usize) -> Vec<&'a str> {
    let mut depth = 0_i32;
    let mut names = Vec::new();
    for line in &lines[open + 1..] {
        if depth == 0
            && let Some((name, _)) = line.trim().split_once(':')
        {
            names.push(name.trim());
        }
        depth += braces(line, '{') - braces(line, '}');
        if depth < 0 {
            break;
        }
    }
    names
}

/// How many of `brace` the line's code holds, its comment left out.
fn braces(line: &str, brace: char) -> i32 {
    let code = line.split("//").next().unwrap_or_default();
    i32::try_from(code.matches(brace).count()).unwrap_or(i32::MAX)
}

/// A line's code: string literals emptied (their quotes kept), `/* */`
/// comments and a `//` comment left out, so neither a string nor a
/// comment reads as a binding.
fn code_of(line: &str) -> String {
    let mut code = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                code.push('"');
                while let Some(c) = chars.next() {
                    if c == '\\' {
                        chars.next();
                    } else if c == '"' {
                        code.push('"');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'/') => break,
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = ' ';
                for c in chars.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
                code.push(' ');
            }
            c => code.push(c),
        }
    }
    code
}

/// Whether code binds the `wrap` property: the word `wrap` standing
/// alone (not `title-wrap` or `word-wrap`), then a colon after any
/// whitespace.
fn binds_wrap(code: &str) -> bool {
    code.match_indices("wrap").any(|(at, _)| {
        let before = code[..at].chars().next_back();
        let alone = before.is_none_or(|c| c.is_whitespace() || c == '{' || c == ';');
        alone && code[at + 4..].trim_start().starts_with(':')
    })
}

/// The wrap scan finds a binding however it is spaced, and nothing else:
/// the inline shapes the line scan must refuse, and the strings, comments,
/// other properties and ternaries it must leave alone.
#[test]
fn a_wrap_binding_is_found_as_a_word_and_nothing_else_is() {
    for binding in [
        "Text { wrap: word-wrap; }",
        "Text { wrap  : word-wrap; }",
        "Text { wrap\t: char-wrap; }",
        "Text { text: \"see http://x\"; wrap: word-wrap; }",
        "Text { text: \"a;\"; wrap: word-wrap; }",
    ] {
        assert!(binds_wrap(&code_of(binding)), "{binding}");
    }
    for other in [
        "text: \"Line wrap: on\";",
        "in property <TextWrap> title-wrap: word-wrap;",
        "property <TextWrap> mode: root.narrow ? word-wrap : no-wrap;",
        "x: 1px; /* wrap: word-wrap */",
        "x: 1px; // wrap: word-wrap",
    ] {
        assert!(!binds_wrap(&code_of(other)), "{other}");
    }
}

/// A press moves focus only onto a text field
/// (design/2026-10-16-android-look.md section 7,
/// design/2026-10-19-android-identity.md section 8): every `FocusScope`
/// in the views -- a component inheriting one, or one written inline --
/// binds `focus-on-click: false` itself, so a button, a row, a heading or
/// a note takes no focus on a press, enabled or disabled. A `TextInput`
/// is no `FocusScope` and keeps the toolkit's own press focus. What a
/// press then does is tested in `tests/press_focus.rs`. Mutation: the line
/// taken off any one scope, outer or inner (the switcher's `title` inside
/// its `panel`), or set to `true`.
#[test]
fn no_focus_scope_takes_focus_on_a_press() {
    for file in ["ui/app.slint", "ui/identities.slint"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let source = std::fs::read_to_string(&path).expect("a view");
        let lines: Vec<&str> = source.lines().collect();
        let (checked, refused) = focus_scope_scan(&lines);
        // A floor of 8, the smaller file's count when this was written
        // (app.slint's is several times it), applied to both: a scan
        // that stops finding scopes fails rather than checks nothing.
        assert!(checked >= 8, "{file}: the scan found only {checked} scopes");
        assert!(
            refused.is_empty(),
            "{file}: a FocusScope that takes focus on a press:\n{}",
            refused.join("\n")
        );
    }
}

/// The scopes the scan checked, and each one it refuses: a `FocusScope`
/// that does not bind `focus-on-click: false` directly (not in a child),
/// a line naming `FocusScope` the scan cannot read as an element opening,
/// and any `focus-on-click: true`.
fn focus_scope_scan(lines: &[&str]) -> (usize, Vec<String>) {
    let mut checked = 0_usize;
    let mut refused = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let code = code_of(line);
        let place = || format!("{}: {}", at + 1, line.trim());
        if code.split_whitespace().collect::<String>() == "focus-on-click:true;" {
            refused.push(place());
            continue;
        }
        if !code.contains("FocusScope") {
            continue;
        }
        if element_name(&code) != Some("FocusScope") {
            refused.push(format!("{} (not read as an element)", place()));
            continue;
        }
        checked += 1;
        let mut depth = 0_i32;
        let mut binds = false;
        for inner in &lines[at + 1..] {
            if depth == 0 && code_of(inner).trim() == "focus-on-click: false;" {
                binds = true;
            }
            depth += braces(inner, '{') - braces(inner, '}');
            if depth < 0 {
                break;
            }
        }
        if !binds {
            refused.push(place());
        }
    }
    (checked, refused)
}

/// The scope scan passes a component, an element and a named element
/// that each bind the line, and refuses a scope whose child binds it, an
/// outer scope whose inner one does, an inner whose outer does, a `true`,
/// and a scope it cannot read.
#[test]
fn the_focus_scope_scan_refuses_a_scope_that_takes_a_press() {
    let bound = [
        "component A inherits FocusScope {",
        "    focus-on-click: false;",
        "}",
        "if root.open: b := FocusScope {",
        "    x: 0; // focus-on-click: true;",
        "    focus-on-click: false;",
        "}",
        "for row in root.rows: FocusScope { // a row",
        "    focus-on-click: false;",
        "}",
    ];
    assert_eq!(focus_scope_scan(&bound), (3, Vec::new()));
    let in_child = [
        "component A inherits FocusScope {",
        "    Rectangle {",
        "        focus-on-click: false;",
        "    }",
        "}",
    ];
    assert_eq!(
        focus_scope_scan(&in_child),
        (1, vec!["1: component A inherits FocusScope {".to_owned()])
    );
    let inner_only = [
        "panel := FocusScope {",
        "    title := FocusScope {",
        "        focus-on-click: false;",
        "    }",
        "}",
    ];
    assert_eq!(
        focus_scope_scan(&inner_only),
        (2, vec!["1: panel := FocusScope {".to_owned()])
    );
    let outer_only = [
        "panel := FocusScope {",
        "    focus-on-click: false;",
        "    title := FocusScope {",
        "        x: 0;",
        "    }",
        "}",
    ];
    assert_eq!(
        focus_scope_scan(&outer_only),
        (2, vec!["3: title := FocusScope {".to_owned()])
    );
    let set_true = ["Foo {", "    focus-on-click : true;", "}"];
    assert_eq!(
        focus_scope_scan(&set_true),
        (0, vec!["2: focus-on-click : true;".to_owned()])
    );
    let unread = ["FocusScope { focus-on-click: false; }"];
    assert_eq!(focus_scope_scan(&unread).1.len(), 1);
}

/// `clicked` is bound in exactly one element of the views: `PressArea`'s
/// definition in identities.slint, which acts on a press only as a tap
/// released within the slop of where it went down. Slint turns a touch the
/// system cancels (Android's Back gesture) into a release, so a plain
/// `TouchArea { clicked => ... }` anywhere else acts on a cancelled drag;
/// every press-to-act area is a `PressArea`, or a `TapArea`, which
/// inherits it and draws the press. What a drag from each does is tested
/// in tests/pointer.rs and tests/identities.rs. The scan reads
/// `clicked =>`, `clicked() =>` and `clicked <=>`, on a line of its own or
/// in a one-line element. Mutation: a plain `clicked => { ... }` put on
/// any `TouchArea`, or a `PressArea`'s `tapped =>` turned back to
/// `clicked =>`.
#[test]
fn clicked_is_bound_in_one_element_only() {
    let mut in_base = 0_usize;
    let mut users = 0_usize;
    for file in ["ui/app.slint", "ui/identities.slint"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let source = std::fs::read_to_string(&path).expect("a view");
        let lines: Vec<&str> = source.lines().collect();
        let (base, found, refused) = clicked_scan(&lines);
        assert!(
            refused.is_empty(),
            "{file}: `clicked` bound outside the press area:\n{}",
            refused.join("\n")
        );
        in_base += base;
        users += found;
    }
    assert_eq!(in_base, 1, "`clicked` is bound once, in PressArea");
    // A floor, the count when this was written (30) less a margin of 4: a
    // scan that stops finding the press areas' users fails rather than
    // checks nothing.
    assert!(users >= 26, "the scan found only {users} press areas");
}

/// The `clicked` bindings in the press area's definition, the elements
/// naming `PressArea` or `TapArea` (not a definition inheriting one), and
/// each `clicked` binding anywhere else, by line.
fn clicked_scan(lines: &[&str]) -> (usize, usize, Vec<String>) {
    let mut in_base = 0_usize;
    let mut users = 0_usize;
    let mut refused = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let code = code_of(line);
        for name in ["PressArea", "TapArea"] {
            users += code
                .match_indices(name)
                .filter(|(from, _)| {
                    let before = &code[..*from];
                    let word = !before.ends_with(|c: char| c.is_alphanumeric() || c == '-');
                    word && !before.trim_end().ends_with("inherits")
                        && code[from + name.len()..].trim_start().starts_with('{')
                })
                .count();
        }
        for (from, _) in code.match_indices("clicked") {
            let before = &code[..from];
            let alone = before.is_empty()
                || before.ends_with(|c: char| c.is_whitespace() || c == '{' || c == ';');
            let after = code[from + 7..].trim_start();
            let after = after.strip_prefix("()").unwrap_or(after).trim_start();
            if !alone || !(after.starts_with("=>") || after.starts_with("<=>")) {
                continue;
            }
            let opening = if before.trim().is_empty() {
                element_start(lines, at).map(|open| code_of(lines[open]))
            } else {
                Some(before.to_owned())
            };
            if opening.is_some_and(|open| open.contains("component PressArea inherits")) {
                in_base += 1;
            } else {
                refused.push(format!("{}: {}", at + 1, line.trim()));
            }
        }
    }
    (in_base, users, refused)
}

/// The scan counts the press area's own `clicked` and its users, and
/// refuses a one-line `TouchArea { clicked => ... }`, a multi-line one, one
/// under `if cond:`, a `clicked() =>`, a `clicked <=>` alias and a binding
/// in a component that is not the press area, and passes a comment and a
/// string holding the words.
#[test]
fn the_clicked_scan_refuses_a_press_that_acts_on_a_cancelled_drag() {
    let base = [
        "export component PressArea inherits TouchArea {",
        "    clicked => {",
        "        if (!self.drifted) { root.tapped(); }",
        "    }",
        "}",
        "component TapArea inherits PressArea {",
        "}",
        "PressArea { tapped => { root.go(); } }",
        "if root.open: TapArea {",
        "    // clicked => { root.go(); }",
        "    accessible-label: \"clicked => x\";",
        "}",
    ];
    assert_eq!(clicked_scan(&base), (1, 2, Vec::new()));
    let one_line = ["Foo {", "    TouchArea { clicked => { root.go(); } }", "}"];
    assert_eq!(
        clicked_scan(&one_line).2,
        vec!["2: TouchArea { clicked => { root.go(); } }".to_owned()]
    );
    let multi = [
        "Foo {",
        "    TouchArea {",
        "        clicked => {",
        "        }",
        "    }",
        "}",
    ];
    assert_eq!(clicked_scan(&multi).2, vec!["3: clicked => {".to_owned()]);
    let conditional = [
        "if root.open: TouchArea {",
        "    width: root.width;",
        "    clicked => { root.close(); }",
        "}",
    ];
    assert_eq!(
        clicked_scan(&conditional).2,
        vec!["3: clicked => { root.close(); }".to_owned()]
    );
    let call_form = ["Foo {", "    clicked() => { }", "}"];
    assert_eq!(clicked_scan(&call_form).2.len(), 1);
    let alias = ["Foo {", "    clicked <=> root.go;", "}"];
    assert_eq!(clicked_scan(&alias).2.len(), 1);
    let elsewhere = [
        "component Other inherits TouchArea {",
        "    clicked => { }",
        "}",
    ];
    assert_eq!(clicked_scan(&elsewhere).0, 0);
    assert_eq!(clicked_scan(&elsewhere).2.len(), 1);
}

/// Every accessible action declared in the views asks `Layers.acts`
/// (identities.slint) before it acts, and every `TextInput` declares its
/// own set-value, which asks it too. Slint keeps what lies under an
/// overlay's translucent scrim in the accessibility tree, so an action
/// that does not ask runs beneath an open dialog, sheet or menu; and a
/// `TextInput` without its own set-value keeps Slint's, which writes the
/// text and calls `edited` whatever `read-only` says. What the guard does
/// is tests/covered.rs'; this holds that a new handler or field cannot
/// leave it out. Mutation: `Layers.acts(...)` taken out of any one
/// handler, or the set-value taken off any one `TextInput`.
#[test]
fn every_accessible_action_asks_whether_it_acts() {
    let mut handlers = 0_usize;
    let mut inputs = 0_usize;
    for file in ["ui/app.slint", "ui/identities.slint"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let source = std::fs::read_to_string(&path).expect("a view");
        let lines: Vec<&str> = source.lines().collect();
        let (found, fields, refused) = action_scan(&lines);
        assert!(
            refused.is_empty(),
            "{file}: an accessible action that does not ask `Layers.acts`:\n{}",
            refused.join("\n")
        );
        handlers += found;
        inputs += fields;
    }
    // Floors, the counts when this was written (14 default actions and 13
    // set-values; 13 TextInputs): a scan that stops finding them fails
    // rather than checks nothing.
    assert!(handlers >= 27, "the scan found only {handlers} handlers");
    assert!(inputs >= 13, "the scan found only {inputs} TextInputs");
}

/// The accessible-action handlers, the `TextInput` elements, and each
/// handler not asking `Layers.acts` or `TextInput` without its own
/// set-value, by line.
fn action_scan(lines: &[&str]) -> (usize, usize, Vec<String>) {
    let mut handlers = 0_usize;
    let mut inputs = 0_usize;
    let mut refused = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let code = code_of(line);
        if let Some(from) = code.find("accessible-action-")
            && code[from..].contains("=>")
        {
            handlers += 1;
            let mut body = String::new();
            let mut depth = 0_i32;
            for next in &lines[at..] {
                let next = code_of(next);
                depth += braces(&next, '{') - braces(&next, '}');
                body.push_str(&next);
                if depth <= 0 {
                    break;
                }
            }
            if !body.contains("Layers.acts(") {
                refused.push(format!("{}: {}", at + 1, line.trim()));
            }
        }
        let opens_input = code.match_indices("TextInput").any(|(from, _)| {
            let before = &code[..from];
            !before.ends_with(|c: char| c.is_alphanumeric() || c == '-')
                && !before.trim_end().ends_with("inherits")
                && code[from + "TextInput".len()..]
                    .trim_start()
                    .starts_with('{')
        });
        if opens_input {
            inputs += 1;
            let mut depth = 0_i32;
            let mut declared = false;
            for next in &lines[at + 1..] {
                let next = code_of(next);
                if depth == 0 && next.trim_start().starts_with("accessible-action-set-value") {
                    declared = true;
                }
                depth += braces(&next, '{') - braces(&next, '}');
                if depth < 0 {
                    break;
                }
            }
            if !declared {
                refused.push(format!(
                    "{}: {} without its own set-value",
                    at + 1,
                    line.trim()
                ));
            }
        }
    }
    (handlers, inputs, refused)
}

/// The scan passes a guarded handler on one line or several and a
/// `TextInput` with its own set-value, and refuses a handler without the
/// guard, one whose guard is only in a comment, a `TextInput` without a
/// set-value, and one whose set-value is a child's, not its own.
#[test]
fn the_action_scan_refuses_an_action_that_does_not_ask() {
    let passing = [
        "component B inherits FocusScope {",
        "    accessible-action-default => { if (Layers.acts(root.layer)) { root.pressed(); } }",
        "    accessible-action-increment => {",
        "        if (Layers.acts(0)) {",
        "            root.up();",
        "        }",
        "    }",
        "    input := TextInput {",
        "        accessible-action-set-value(value) => {",
        "            if (!self.read-only && Layers.acts(0)) { self.text = value; }",
        "        }",
        "    }",
        "}",
    ];
    assert_eq!(action_scan(&passing), (3, 1, Vec::new()));
    let bare = [
        "B {",
        "    accessible-action-default => { root.pressed(); }",
        "}",
    ];
    assert_eq!(
        action_scan(&bare).2,
        vec!["2: accessible-action-default => { root.pressed(); }".to_owned()]
    );
    let multi = [
        "B {",
        "    accessible-action-expand => {",
        "        root.open();",
        "    }",
        "    accessible-action-default => { if (Layers.acts(0)) { root.go(); } }",
        "}",
    ];
    assert_eq!(action_scan(&multi).2.len(), 1);
    let commented = [
        "B {",
        "    accessible-action-default => { root.go(); } // Layers.acts(0)",
        "}",
    ];
    assert_eq!(action_scan(&commented).2.len(), 1);
    let no_value = ["if root.shown: TextInput {", "    read-only: true;", "}"];
    assert_eq!(
        action_scan(&no_value),
        (
            0,
            1,
            vec!["1: if root.shown: TextInput { without its own set-value".to_owned()]
        )
    );
    let childs = [
        "TextInput {",
        "    Rectangle {",
        "        accessible-action-set-value(v) => { if (Layers.acts(0)) { } }",
        "    }",
        "}",
    ];
    assert_eq!(action_scan(&childs).2.len(), 1);
}

/// Every key handler that acts, and every field's Return (`accepted`),
/// asks `Layers.acts` too. AT-SPI's Focus action can put focus on a
/// control beneath an overlay's scrim or a full-window screen, and a key
/// then reaches that control's own handler, and the handlers of the
/// elements around it, all beneath. A handler that touches neither
/// `root.` nor `self.` -- `KeyboardScope`'s, which only marks keyboard
/// mode -- acts on nothing and is left out. `RefusalWindow` is its own
/// window with no overlay of `Layers`' (its dialog guards its own keys)
/// and is not scanned. What the guard does is tests/covered.rs'
/// (`no_key_acts_beneath_an_overlay`). Mutation: `Layers.acts(...)` taken
/// out of any one key handler or `accepted`.
#[test]
fn every_key_that_acts_asks_whether_it_acts() {
    let mut handlers = 0_usize;
    for file in ["ui/app.slint", "ui/identities.slint"] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
        let source = std::fs::read_to_string(&path).expect("a view");
        let lines: Vec<&str> = source
            .lines()
            .take_while(|l| !l.starts_with("export component RefusalWindow"))
            .collect();
        let (found, refused) = key_scan(&lines);
        assert!(
            refused.is_empty(),
            "{file}: a key handler that does not ask `Layers.acts`:\n{}",
            refused.join("\n")
        );
        handlers += found;
    }
    // A floor, the count when this was written (36 key handlers and 2
    // `accepted`): a scan that stops finding them fails rather than checks
    // nothing.
    assert!(
        handlers >= 38,
        "the scan found only {handlers} key handlers"
    );
}

/// The key handlers and `accepted` handlers that act, and each not asking
/// `Layers.acts`, by line.
fn key_scan(lines: &[&str]) -> (usize, Vec<String>) {
    let mut handlers = 0_usize;
    let mut refused = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let code = code_of(line);
        let trimmed = code.trim_start();
        let is_key = (trimmed.starts_with("key-pressed(")
            || trimmed.starts_with("capture-key-pressed(")
            || trimmed.starts_with("key-released(")
            || trimmed.starts_with("capture-key-released(")
            || trimmed.starts_with("accepted"))
            && code.contains("=>");
        // A field's Return: `accepted` bound on a TextInput, not a
        // component's callback of that name, which the field's calls.
        if !is_key
            || (trimmed.starts_with("accepted")
                && element_start(lines, at).and_then(|open| element_name(lines[open]))
                    != Some("TextInput"))
        {
            continue;
        }
        let mut body = String::new();
        let mut depth = 0_i32;
        for next in &lines[at..] {
            let next = code_of(next);
            depth += braces(&next, '{') - braces(&next, '}');
            body.push_str(&next);
            if depth <= 0 {
                break;
            }
        }
        if !body.contains("root.") && !body.contains("self.") {
            continue;
        }
        handlers += 1;
        if !body.contains("Layers.acts(") {
            refused.push(format!("{}: {}", at + 1, line.trim()));
        }
    }
    (handlers, refused)
}

/// The key scan passes a guarded key handler and `accepted`, leaves out a
/// handler that acts on nothing, and refuses an unguarded key handler, a
/// capture handler, a release handler and an `accepted`.
#[test]
fn the_key_scan_refuses_a_key_that_does_not_ask() {
    let passing = [
        "component B inherits FocusScope {",
        "    key-pressed(event) => {",
        "        if (!Layers.acts(root.layer)) { return reject; }",
        "        if (event.text == Key.Return) { root.pressed(); }",
        "        reject",
        "    }",
        "    capture-key-pressed(event) => {",
        "        if (FocusMode.navigates(event)) { FocusMode.keyboard = true; }",
        "        reject",
        "    }",
        "    TextInput {",
        "        accepted => { if (Layers.acts(0)) { root.go(); } }",
        "    }",
        "    NameField {",
        "        accepted => { root.save(); }",
        "    }",
        "}",
    ];
    assert_eq!(key_scan(&passing), (2, Vec::new()));
    for opening in [
        "key-pressed(event) => {",
        "capture-key-pressed(event) => {",
        "key-released(event) => {",
        "accepted => {",
    ] {
        let bare = [
            "TextInput {".to_owned(),
            format!("    {opening}"),
            "        root.pressed();".to_owned(),
            "    }".to_owned(),
            "}".to_owned(),
        ];
        let bare: Vec<&str> = bare.iter().map(String::as_str).collect();
        assert_eq!(key_scan(&bare).1.len(), 1, "{opening}");
    }
}
