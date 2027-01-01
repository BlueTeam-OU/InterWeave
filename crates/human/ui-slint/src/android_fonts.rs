// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The font fallbacks Android's `fonts.xml` declares and the toolkit's
//! font stack does not read (finding j424 D2).
//!
//! fontique 0.12.0's Android backend (`backend/android.rs`) turns a
//! `<family lang="...">` into a script or locale fallback only through a
//! `postScriptName` on one of its non-`fallbackFor` fonts; a family that
//! names its fonts by file alone gets no fallback, and its script falls
//! to the default family, which has no glyph for it. On a Pixel 9a
//! (Android 17) 45 of 148 lang families are of that kind -- Hebrew among
//! them, so every Hebrew string drew as boxes. And no family without a
//! `lang` is read at all, so a symbol such as U+25BE, a Common character
//! that takes the script of the text around it (Latin when it stands
//! alone, `parley_engine`'s itemizer), finds no font either. Which
//! families are of either kind is held against a Pixel excerpt of the
//! file (`the_pixel_excerpt_completes_exactly_the_file_named_families`,
//! `a_family_fontique_maps_is_left_alone_even_beside_its_serif`).
//!
//! [`completion`] reads which families those are, a pure function of the
//! file's text and a lookup from a font file to a family; the Android
//! build's [`complete`] applies it to the collection the renderer lays
//! text out with.

use roxmltree::{Document, Node};

/// What a lang family serves, as `fonts.xml` writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FallbackLang {
    /// `und-Xxxx`: the script `Xxxx` (its four letters, as written).
    Script([u8; 4]),
    /// Any other tag: a locale, parsed by the caller as fontique does.
    Locale(String),
}

/// The fallbacks fontique did not build from one `fonts.xml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Completion<F> {
    /// Each language a skipped family serves, with the families serving
    /// it in the file's order, once each. A language whose files resolve
    /// to no family is absent.
    pub(crate) by_lang: Vec<(FallbackLang, Vec<F>)>,
    /// The script-neutral families, in the file's order, once each: every
    /// unnamed family without a `lang`, and every `und-Zsym` family
    /// whether fontique took it or not. Zsym is no value of Unicode's
    /// Script property, so the text a symbol stands in is itemized under
    /// another script and a Zsym key is not asked.
    pub(crate) symbols: Vec<F>,
}

/// Why a `fonts.xml` gives nothing.
#[derive(Debug)]
pub(crate) enum Unreadable {
    /// It is not XML.
    Xml(roxmltree::Error),
    /// Its root is not the `familyset` fontique reads.
    NotAFamilySet,
}

impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Xml(e) => write!(f, "not XML: {e}"),
            Self::NotAFamilySet => f.write_str("its root is not a familyset"),
        }
    }
}

/// The fallbacks `xml` declares that fontique 0.12.0 skipped, each font
/// file resolved to a family by `family_of(file name, index in its
/// collection)`.
///
/// A family fontique skipped is, as its backend reads the file, a
/// `<family>` child of the root with a `lang` and no `name` none of whose
/// fonts without `fallbackFor` carries a `postScriptName`. fontique also
/// skips a family whose `postScriptName` names no scanned font, which
/// this cannot see; such a family is left to fontique here.
///
/// # Errors
/// [`Unreadable`]: the text is not XML, or not a `familyset`.
pub(crate) fn completion<F: Copy + PartialEq>(
    xml: &str,
    mut family_of: impl FnMut(&str, u32) -> Option<F>,
) -> Result<Completion<F>, Unreadable> {
    let doc = Document::parse(xml).map_err(Unreadable::Xml)?;
    let root = doc.root_element();
    // fontique's own condition, so a file it reads is read here too.
    let familyset = root.tag_name().name() == "familyset"
        || root
            .attribute("version")
            .and_then(|v| v.parse::<usize>().ok())
            .is_some_and(|v| v >= 21);
    if !familyset {
        return Err(Unreadable::NotAFamilySet);
    }
    let mut out = Completion {
        by_lang: Vec::new(),
        symbols: Vec::new(),
    };
    for family in root.children().filter(|c| c.tag_name().name() == "family") {
        // A named family is fontique's `name` branch, never a fallback
        // (`a_file_named_locale_family_completes_its_tag_and_reads_its_face_index`).
        if family.attribute("name").is_some() {
            continue;
        }
        let general: Vec<Node<'_, '_>> = family
            .children()
            .filter(|c| c.tag_name().name() == "font" && c.attribute("fallbackFor").is_none())
            .collect();
        let mut families = Vec::new();
        for font in &general {
            if let Some(id) = family_of(&font_file(*font), font_index(*font)) {
                push_once(&mut families, id);
            }
        }
        let Some(langs) = family.attribute("lang") else {
            for id in families {
                push_once(&mut out.symbols, id);
            }
            continue;
        };
        let langs: Vec<&str> = langs.split(',').map(str::trim).collect();
        if langs.contains(&"und-Zsym") {
            for id in &families {
                push_once(&mut out.symbols, *id);
            }
        }
        if general
            .iter()
            .any(|f| f.attribute("postScriptName").is_some())
        {
            continue;
        }
        if families.is_empty() {
            continue;
        }
        for lang in langs {
            let Some(lang) = fallback_lang(lang) else {
                continue;
            };
            let at = out
                .by_lang
                .iter()
                .position(|(l, _)| *l == lang)
                .unwrap_or_else(|| {
                    out.by_lang.push((lang, Vec::new()));
                    out.by_lang.len() - 1
                });
            for id in &families {
                push_once(&mut out.by_lang[at].1, *id);
            }
        }
    }
    Ok(out)
}

/// `und-Xxxx` as a script, any other non-empty tag as a locale.
fn fallback_lang(tag: &str) -> Option<FallbackLang> {
    if let Some(script) = tag.strip_prefix("und-") {
        let bytes: [u8; 4] = script.as_bytes().try_into().ok()?;
        return bytes
            .iter()
            .all(u8::is_ascii_alphabetic)
            .then_some(FallbackLang::Script(bytes));
    }
    (!tag.is_empty()).then(|| FallbackLang::Locale(tag.to_owned()))
}

/// A `<font>`'s file name: its text, before any `<axis>`, trimmed.
fn font_file(font: Node<'_, '_>) -> String {
    font.children()
        .filter(Node::is_text)
        .filter_map(|t| t.text())
        .collect::<String>()
        .trim()
        .to_owned()
}

/// A `<font>`'s face in its file: `index`, or the first.
fn font_index(font: Node<'_, '_>) -> u32 {
    font.attribute("index")
        .and_then(|i| i.parse().ok())
        .unwrap_or(0)
}

/// `existing` with each of `ours` it lacks after it, in order; `None`
/// when it lacks none. What the collection answered for a key stays
/// first and in its order, so a fallback fontique built is not displaced.
fn after_existing<F: Copy + PartialEq>(mut existing: Vec<F>, ours: &[F]) -> Option<Vec<F>> {
    let before = existing.len();
    for id in ours {
        push_once(&mut existing, *id);
    }
    (existing.len() > before).then_some(existing)
}

fn push_once<F: PartialEq>(list: &mut Vec<F>, id: F) {
    if !list.contains(&id) {
        list.push(id);
    }
}

/// The most of `fonts.xml` read: the phone's is 111,452 bytes, and a file
/// past this is refused whole rather than parsed cut.
pub(crate) const FONTS_XML_CAP: u64 = 1024 * 1024;

/// What [`complete`] added, for the app's one log line.
#[cfg(all(feature = "android", target_os = "android"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontFallbacks {
    /// The fallback keys given families fontique had not.
    pub keys: usize,
    /// The script-neutral families offered after Latin and Common text.
    pub symbols: usize,
}

/// Complete the renderer's font collection from `$ANDROID_ROOT/etc/fonts.xml`
/// (`/system` without the variable, as fontique reads it): every key
/// [`completion`] names gets its families after what the collection
/// already answers for it, so no fallback fontique built is replaced or
/// moved, and the script-neutral families follow Latin and Common text.
///
/// Call it once, after [`crate::init_android`] and before the first
/// window: a renderer's copy of the collection re-reads the shared
/// fallbacks when it next asks a different key than its last
/// (fontique `Inner::fallback_families` and `sync_shared`).
///
/// # Errors
/// Why nothing was added: the file is missing, too long or unreadable.
#[cfg(all(feature = "android", target_os = "android"))]
pub fn complete() -> Result<FontFallbacks, String> {
    use std::collections::HashMap;
    use std::io::Read as _;
    use std::path::Path;

    use slint::fontique_012::fontique::{
        FallbackKey, FamilyId, Language, Script, ScriptExt as _, SourceKind,
    };

    let root = std::env::var("ANDROID_ROOT").unwrap_or_else(|_| "/system".to_owned());
    let xml_path = Path::new(&root).join("etc/fonts.xml");
    let fonts_dir = Path::new(&root).join("fonts");
    let mut xml = String::new();
    std::fs::File::open(&xml_path)
        .and_then(|f| f.take(FONTS_XML_CAP + 1).read_to_string(&mut xml))
        .map_err(|e| format!("{}: {e}", xml_path.display()))?;
    if xml.len() as u64 > FONTS_XML_CAP {
        return Err(format!(
            "{}: longer than {FONTS_XML_CAP} bytes",
            xml_path.display()
        ));
    }

    let mut collection = slint::fontique_012::shared_collection();
    let mut by_file: HashMap<(String, u32), FamilyId> = HashMap::new();
    let ids: Vec<FamilyId> = collection.family_ids().collect();
    for id in ids {
        let Some(info) = collection.family(id) else {
            continue;
        };
        for font in info.fonts() {
            if let SourceKind::Path(path) = font.source().kind()
                && path.parent() == Some(fonts_dir.as_path())
                && let Some(name) = path.file_name().and_then(|n| n.to_str())
            {
                by_file.entry((name.to_owned(), font.index())).or_insert(id);
            }
        }
    }
    let found = completion(&xml, |file, index| {
        by_file.get(&(file.to_owned(), index)).copied()
    })
    .map_err(|e| format!("{}: {e}", xml_path.display()))?;

    let mut extend = |key: FallbackKey, families: &[FamilyId]| {
        if !key.is_tracked() {
            return false;
        }
        let existing: Vec<FamilyId> = collection.fallback_families(key).collect();
        after_existing(existing, families)
            .is_some_and(|merged| collection.set_fallbacks(key, merged.into_iter()))
    };

    let mut keys = 0;
    for (lang, families) in &found.by_lang {
        let mut targets: Vec<FallbackKey> = Vec::new();
        match lang {
            FallbackLang::Script(bytes) => targets.push(Script::from_bytes(*bytes).into()),
            FallbackLang::Locale(tag) => {
                let Ok(locale) = Language::parse(tag) else {
                    continue;
                };
                // As fontique: the locale's own script, Hant serving Hani too.
                if let Some(script) = locale.script().and_then(|s| s.parse::<Script>().ok()) {
                    targets.push(script.into());
                    if script == Script::from_bytes(*b"Hant") {
                        targets.push(Script::from_bytes(*b"Hani").into());
                    }
                }
                // And the locale under every script fontique tracks it for.
                for (script, _) in Script::all_samples() {
                    let key = FallbackKey::new(*script, Some(&locale));
                    if key.is_tracked() && key.locale().is_some() {
                        targets.push(key);
                    }
                }
            }
        }
        for key in targets {
            if extend(key, families) {
                keys += 1;
            }
        }
    }
    for script in [*b"Latn", *b"Zyyy"] {
        if extend(Script::from_bytes(script).into(), &found.symbols) {
            keys += 1;
        }
    }
    Ok(FontFallbacks {
        keys,
        symbols: found.symbols.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trimmed from a Pixel 9a's `/system/etc/fonts.xml` (Android 17,
    /// `GrapheneOS` build 2026122601; the platform's own file, Apache-2.0),
    /// each family as the phone has it but for the `<axis>` lines dropped
    /// from all but one font and the elided weights.
    const PIXEL_EXCERPT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<familyset version="23">
  <family name="sans-serif">
    <font weight="400" style="normal">
      Roboto-Regular.ttf
      <axis tag="wght" stylevalue="400"/>
    </font>
  </family>
  <alias name="arial" to="sans-serif" />
  <family lang="und-Arab" variant="elegant">
    <font weight="400" style="normal" postScriptName="NotoNaskhArabic">NotoNaskhArabic-Regular.ttf</font>
    <font weight="700" style="normal">NotoNaskhArabic-Bold.ttf</font>
  </family>
  <family lang="und-Ethi">
    <font weight="400" style="normal" postScriptName="NotoSansEthiopic-Regular">
      NotoSansEthiopic-VF.ttf
      <axis tag="wght" stylevalue="400"/>
    </font>
    <font weight="400" style="normal" fallbackFor="serif" postScriptName="NotoSerifEthiopic-Regular">
      NotoSerifEthiopic-VF.ttf
    </font>
  </family>
  <family lang="und-Hebr">
    <font weight="400" style="normal">NotoSansHebrew-Regular.ttf</font>
    <font weight="700" style="normal">NotoSansHebrew-Bold.ttf</font>
    <font weight="400" style="normal" fallbackFor="serif">
      NotoSerifHebrew-Regular.ttf
    </font>
  </family>
  <family lang="und-Gujr" variant="elegant">
    <font weight="400" style="normal">NotoSansGujarati-Regular.ttf</font>
    <font weight="700" style="normal">NotoSansGujarati-Bold.ttf</font>
  </family>
  <family lang="und-Gujr" variant="compact">
    <font weight="400" style="normal" postScriptName="NotoSansGujaratiUI">NotoSansGujaratiUI-Regular.ttf</font>
    <font weight="700" style="normal">NotoSansGujaratiUI-Bold.ttf</font>
  </family>
  <family lang="und-Mymr" variant="elegant">
    <font weight="400" style="normal">NotoSansMyanmar-Regular.otf</font>
  </family>
  <family lang="und-Mymr" variant="compact">
    <font weight="400" style="normal">NotoSansMyanmarUI-Regular.otf</font>
  </family>
  <family>
    <font weight="400" style="normal">NotoSansSymbols-Regular-Subsetted.ttf</font>
  </family>
  <family lang="ja">
    <font weight="400" style="normal" index="0" postScriptName="NotoSansCJKJP-Regular">
      NotoSansCJK-Regular.ttc
    </font>
    <font weight="400" style="normal" index="0" fallbackFor="serif" postScriptName="NotoSerifCJKjp-Regular">NotoSerifCJK-Regular.ttc</font>
  </family>
  <family lang="und-Zsye">
    <font weight="400" style="normal">NotoColorEmoji.ttf</font>
  </family>
  <family lang="und-Zsym">
    <font weight="400" style="normal">NotoSansSymbols-Regular-Subsetted2.ttf</font>
  </family>
</familyset>
"#;

    /// The phone's files to the families its scan gives them: a family
    /// per font name, every file present.
    fn pixel_family(file: &str, index: u32) -> Option<&'static str> {
        Some(match (file, index) {
            ("Roboto-Regular.ttf", 0) => "Roboto",
            ("NotoNaskhArabic-Regular.ttf" | "NotoNaskhArabic-Bold.ttf", 0) => "Noto Naskh Arabic",
            ("NotoSansEthiopic-VF.ttf", 0) => "Noto Sans Ethiopic",
            ("NotoSerifEthiopic-VF.ttf", 0) => "Noto Serif Ethiopic",
            ("NotoSansHebrew-Regular.ttf" | "NotoSansHebrew-Bold.ttf", 0) => "Noto Sans Hebrew",
            ("NotoSerifHebrew-Regular.ttf", 0) => "Noto Serif Hebrew",
            ("NotoSansGujarati-Regular.ttf" | "NotoSansGujarati-Bold.ttf", 0) => {
                "Noto Sans Gujarati"
            }
            ("NotoSansGujaratiUI-Regular.ttf" | "NotoSansGujaratiUI-Bold.ttf", 0) => {
                "Noto Sans Gujarati UI"
            }
            ("NotoSansMyanmar-Regular.otf", 0) => "Noto Sans Myanmar",
            ("NotoSansMyanmarUI-Regular.otf", 0) => "Noto Sans Myanmar UI",
            ("NotoSansSymbols-Regular-Subsetted.ttf", 0) => "Noto Sans Symbols",
            ("NotoSansSymbols-Regular-Subsetted2.ttf", 0) => "Noto Sans Symbols 2",
            ("NotoSansCJK-Regular.ttc", 0) => "Noto Sans CJK JP",
            ("NotoSerifCJK-Regular.ttc", 0) => "Noto Serif CJK JP",
            ("NotoColorEmoji.ttf", 0) => "Noto Color Emoji",
            _ => return None,
        })
    }

    fn script(s: [u8; 4]) -> FallbackLang {
        FallbackLang::Script(s)
    }

    #[test]
    fn the_pixel_excerpt_completes_exactly_the_file_named_families() {
        let found = completion(PIXEL_EXCERPT, pixel_family).expect("the excerpt reads");
        assert_eq!(
            found.by_lang,
            vec![
                // Its Bold is the same family, and its serif fallbackFor font
                // is not a general fallback.
                (script(*b"Hebr"), vec!["Noto Sans Hebrew"]),
                // The elegant variant only: fontique took the compact one by
                // its postScriptName.
                (script(*b"Gujr"), vec!["Noto Sans Gujarati"]),
                // Two skipped variants of one script: one key, file order.
                (
                    script(*b"Mymr"),
                    vec!["Noto Sans Myanmar", "Noto Sans Myanmar UI"]
                ),
                (script(*b"Zsye"), vec!["Noto Color Emoji"]),
                (script(*b"Zsym"), vec!["Noto Sans Symbols 2"]),
            ],
            "Arab, Ethi and ja name a postScriptName fontique maps; the named \
             sans-serif family is no fallback"
        );
        assert_eq!(
            found.symbols,
            vec!["Noto Sans Symbols", "Noto Sans Symbols 2"],
            "the lang-less unnamed family and und-Zsym, in file order"
        );
    }

    #[test]
    fn a_family_fontique_maps_is_left_alone_even_beside_its_serif() {
        let found = completion(PIXEL_EXCERPT, pixel_family).expect("the excerpt reads");
        for (_, families) in &found.by_lang {
            for gone in [
                "Noto Sans Ethiopic",
                "Noto Serif Ethiopic",
                "Noto Naskh Arabic",
                "Noto Sans Gujarati UI",
                "Noto Sans CJK JP",
                "Noto Serif Hebrew",
                "Noto Serif CJK JP",
                "Roboto",
            ] {
                assert!(!families.contains(&gone), "{gone} completed: {found:?}");
            }
        }
    }

    #[test]
    fn a_file_no_family_owns_is_dropped_and_an_empty_family_adds_no_key() {
        let found = completion(PIXEL_EXCERPT, |file, index| {
            (file != "NotoSansHebrew-Regular.ttf" && file != "NotoSansHebrew-Bold.ttf")
                .then(|| pixel_family(file, index))
                .flatten()
        })
        .expect("the excerpt reads");
        assert!(
            found.by_lang.iter().all(|(l, _)| *l != script(*b"Hebr")),
            "{found:?}"
        );
        let found = completion(PIXEL_EXCERPT, |file, index| {
            (file != "NotoSansMyanmarUI-Regular.otf")
                .then(|| pixel_family(file, index))
                .flatten()
        })
        .expect("the excerpt reads");
        assert!(
            found
                .by_lang
                .contains(&(script(*b"Mymr"), vec!["Noto Sans Myanmar"])),
            "{found:?}"
        );
    }

    /// SYNTHETIC: the phone's file has no file-named locale family, so the
    /// locale path is held by one written for it.
    #[test]
    fn a_file_named_locale_family_completes_its_tag_and_reads_its_face_index() {
        let xml = r#"<familyset>
  <family lang="ko,und-Kore">
    <font weight="400" style="normal" index="1">NotoSansCJK-Regular.ttc</font>
  </family>
  <family name="named" lang="und-Hebr">
    <font weight="400" style="normal">NotoSansHebrew-Regular.ttf</font>
  </family>
</familyset>"#;
        let found = completion(xml, |file, index| match (file, index) {
            ("NotoSansCJK-Regular.ttc", 1) => Some("Noto Sans CJK KR"),
            ("NotoSansCJK-Regular.ttc", _) => Some("Noto Sans CJK JP"),
            ("NotoSansHebrew-Regular.ttf", _) => Some("Noto Sans Hebrew"),
            _ => None,
        })
        .expect("reads");
        assert_eq!(
            found.by_lang,
            vec![
                (
                    FallbackLang::Locale("ko".to_owned()),
                    vec!["Noto Sans CJK KR"]
                ),
                (script(*b"Kore"), vec!["Noto Sans CJK KR"]),
            ],
            "a family with a name is fontique's name branch, never a fallback"
        );
        assert!(found.symbols.is_empty());
    }

    #[test]
    fn a_file_that_is_not_a_familyset_gives_nothing() {
        assert!(matches!(
            completion::<u8>("<fonts/>", |_, _| Some(0)),
            Err(Unreadable::NotAFamilySet)
        ));
        assert!(matches!(
            completion::<u8>("<familyset><family", |_, _| Some(0)),
            Err(Unreadable::Xml(_))
        ));
        // fontique reads any root of version 21 or later too.
        assert!(completion::<u8>(r#"<fonts version="21"/>"#, |_, _| Some(0)).is_ok());
    }

    #[test]
    fn a_malformed_script_tag_is_no_key() {
        assert_eq!(fallback_lang("und-Hebrew"), None);
        assert_eq!(fallback_lang("und-H3br"), None);
        assert_eq!(fallback_lang(""), None);
        assert_eq!(fallback_lang("und-Hebr"), Some(script(*b"Hebr")));
    }

    #[test]
    fn what_the_collection_answers_stays_first() {
        assert_eq!(
            after_existing(vec!["Roboto Flex"], &["Noto Sans Hebrew"]),
            Some(vec!["Roboto Flex", "Noto Sans Hebrew"])
        );
        assert_eq!(
            after_existing(vec!["UI", "B"], &["A", "UI", "B", "C"]),
            Some(vec!["UI", "B", "A", "C"]),
            "fontique's entry keeps its place, ours follow once each"
        );
        assert_eq!(
            after_existing(vec!["A"], &["A"]),
            None,
            "nothing new, nothing set"
        );
        assert_eq!(after_existing::<&str>(vec![], &[]), None);
    }

    // The cap holds the phone's file, checked where it is compiled.
    const _: () = assert!(111_452 < FONTS_XML_CAP);
}
