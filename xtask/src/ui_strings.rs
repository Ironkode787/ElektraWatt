// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The UI-text rule of `cargo xtask rules` (NFR-I18N-02): no string literal with a letter reaches an egui text call in
//! `crates/ew-ui/src`. Every shell text comes from a Fluent key (`strings::text`).
//!
//! The scan is lexical. A text call is a method `label(`, `button(`, `small_button(`, `selectable_label(`,
//! `checkbox(`, `heading(`, `menu_button(`, `collapsing(`, `hint_text(` or `on_hover_text(`, a painter's `text(`
//! (`painter().text(`, `painter.text(`), a constructor `RichText::new(`, `Button::new(` or `Label::new(`, or a
//! `WidgetInfo` name (`WidgetInfo::labeled(`, `WidgetInfo::selected(`); every string literal inside its parentheses
//! is checked (of `menu_button(` and `collapsing(` only the first argument, the title, not the closure),
//! except the key of `key!`, `count_key!` and `Key::run_time`. A literal bound to a variable first and
//! passed by name is out of its reach. A literal without a letter outside its `format!` placeholders and its escapes
//! passes (`"{}"`, `"{} / {}: {}"`, `"\u{2605}"`, `", "`): symbols, separators and digits are no words. A
//! `#[cfg(test)]` module, comments and the test tool's own files are not scanned.
//!
//! A second check keeps a text the program stores in several languages made from a text key: no string literal in
//! `crates/ew-ui/src` or `crates/ew-viewmodel/src` is the tag of a shipped language (a folder of
//! `crates/ew-viewmodel/texts`: `en-GB`, `nl-NL`), outside `strings.rs`, which loads the languages. Such a text is
//! `strings::shipped_render_map` of a key, and a loop over the languages is `strings::shipped_tags`.

use std::path::Path;

use anyhow::{Context, Result};

/// The scanned directory.
const SCANNED: &str = "crates/ew-ui/src";

/// The directories whose source names no language tag.
const TAGLESS: [&str; 2] = ["crates/ew-ui/src", "crates/ew-viewmodel/src"];

/// The file that loads the shipped languages and so names them.
const TAGS_HOME: &str = "crates/ew-viewmodel/src/strings.rs";

/// The folder of the shell's texts, one folder per shipped language.
const TEXTS: &str = "crates/ew-viewmodel/texts";

/// The calls whose arguments reach a text of the window.
const TEXT_CALLS: &[&str] = &[
    "label",
    "button",
    "small_button",
    "selectable_label",
    "checkbox",
    "heading",
    "menu_button",
    "collapsing",
    "hint_text",
    "on_hover_text",
];
/// The constructors `<type>::<fn>` whose arguments reach a text of the window.
const TEXT_PATHS: &[(&str, &str)] = &[
    ("RichText", "new"),
    ("Button", "new"),
    ("Label", "new"),
    ("WidgetInfo", "labeled"),
    ("WidgetInfo", "selected"),
];
/// The calls whose string arguments are text keys, not texts.
const KEY_CALLS: &[&str] = &["key", "count_key", "run_time"];

#[derive(Clone, Debug, PartialEq)]
enum Tok<'s> {
    Ident(&'s str),
    /// A string literal as written between its quotes, and its line.
    Str(&'s str, usize),
    Punct(char),
}

/// The tokens of `src` that matter here: identifiers, string literals and punctuation; comments, char literals,
/// lifetimes and numbers are dropped. The code after a line `#[cfg(test)]` is not read (the test module ends a file).
fn tokens(src: &str) -> Vec<Tok<'_>> {
    let src = src.find("\n#[cfg(test)]").map_or(src, |at| &src[..at]);
    let b = src.as_bytes();
    let mut out = Vec::new();
    let (mut i, mut line) = (0, 1);
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
        } else if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                line += usize::from(b[i] == b'\n');
                i += 1;
            }
            i += 2;
        } else if c == b'"' || (c == b'r' && b[i + 1..].iter().find(|x| **x != b'#') == Some(&b'"')) {
            // A raw string `r#"…"#` or a plain one with escapes.
            let (start_line, hashes) = (
                line,
                if c == b'r' {
                    let mut h = 0;
                    i += 1;
                    while b.get(i) == Some(&b'#') {
                        h += 1;
                        i += 1;
                    }
                    Some(h)
                } else {
                    None
                },
            );
            i += 1;
            let start = i;
            loop {
                if i >= b.len() {
                    break;
                }
                match (b[i], hashes) {
                    (b'\\', None) => i += 2,
                    (b'"', None) => break,
                    (b'"', Some(h)) if b[i + 1..].iter().take(h).filter(|x| **x == b'#').count() == h => {
                        break;
                    }
                    (b'\n', _) => {
                        line += 1;
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
            let end = i.min(b.len());
            out.push(Tok::Str(&src[start..end], start_line));
            i = end + 1 + hashes.unwrap_or(0);
        } else if c == b'\'' {
            // A char literal ('x', '\n', '\u{..}') or a lifetime ('a).
            let close = if b.get(i + 1) == Some(&b'\\') {
                b[i + 3..].iter().position(|x| *x == b'\'').map(|p| i + 3 + p)
            } else if b.get(i + 2) == Some(&b'\'') {
                Some(i + 2)
            } else {
                src[i + 1..]
                    .char_indices()
                    .nth(1)
                    .filter(|(_, ch)| *ch == '\'')
                    .map(|(p, _)| i + 1 + p)
            };
            i = close.map_or(i + 1, |c| c + 1);
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Ident(&src[start..i]));
        } else if c.is_ascii_digit() {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.') {
                i += 1;
            }
        } else if c.is_ascii() {
            if !c.is_ascii_whitespace() {
                out.push(Tok::Punct(char::from(c)));
            }
            i += 1;
        } else {
            i += src[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out
}

/// Whether the literal `lit`, as written in the source, holds no letter outside its `format!` placeholders (`{…}`)
/// and its escapes (`\n`, `\u{…}`).
fn no_letter(lit: &str) -> bool {
    let mut chars = lit.chars();
    while let Some(c) = chars.next() {
        match c {
            '{' => {
                if !chars.by_ref().any(|c| c == '}') {
                    return false;
                }
            }
            '\\' => {
                if chars.next() == Some('u') && !chars.by_ref().any(|c| c == '}') {
                    return false;
                }
            }
            c if c.is_alphabetic() => return false,
            _ => {}
        }
    }
    true
}

/// The literals of `src` with a letter that reach a text call: (line, literal).
fn findings(src: &str) -> Vec<(usize, &str)> {
    let toks = tokens(src);
    let mut out = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        let Tok::Ident(name) = t else { continue };
        if toks.get(i + 1) != Some(&Tok::Punct('(')) {
            continue;
        }
        let path = |ty: &str| {
            i >= 3
                && toks[i - 1] == Tok::Punct(':')
                && toks[i - 2] == Tok::Punct(':')
                && toks[i - 3] == Tok::Ident(ty)
        };
        let method = i > 0 && toks[i - 1] == Tok::Punct('.');
        // A painter's `text(`: `painter().text(` or `painter.text(`.
        let painter = *name == "text"
            && method
            && (toks.get(i.wrapping_sub(2)) == Some(&Tok::Ident("painter"))
                || (i >= 4
                    && toks[i - 2] == Tok::Punct(')')
                    && toks[i - 3] == Tok::Punct('(')
                    && toks[i - 4] == Tok::Ident("painter")));
        let is_call = (TEXT_CALLS.contains(name) && method)
            || painter
            || TEXT_PATHS.iter().any(|(ty, f)| f == name && path(ty));
        if !is_call {
            continue;
        }
        // The arguments: up to the matching `)`; the keys inside `key!(…)` and `run_time(…)` are skipped. Of
        // `menu_button(` and `collapsing(` only the title, up to the first comma: the closure's calls are their own.
        let title_only = method && matches!(*name, "menu_button" | "collapsing");
        let mut depth = 0usize;
        let mut key_depth: Option<usize> = None;
        let mut j = i + 1;
        while j < toks.len() {
            match &toks[j] {
                Tok::Punct('(' | '[' | '{') => depth += 1,
                Tok::Punct(')' | ']' | '}') => {
                    depth -= 1;
                    if key_depth.is_some_and(|d| depth < d) {
                        key_depth = None;
                    }
                    if depth == 0 {
                        break;
                    }
                }
                Tok::Punct(',') if title_only && depth == 1 => break,
                Tok::Ident(k) if key_depth.is_none() && KEY_CALLS.contains(k) => {
                    let opens = |n: usize| matches!(toks.get(n), Some(Tok::Punct('(')));
                    if opens(j + 1) || (toks.get(j + 1) == Some(&Tok::Punct('!')) && opens(j + 2)) {
                        key_depth = Some(depth + 1);
                    }
                }
                Tok::Str(lit, line) if key_depth.is_none() && !no_letter(lit) => out.push((*line, *lit)),
                _ => {}
            }
            j += 1;
        }
    }
    out
}

/// The `.rs` files under `dir`, sorted.
fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        if path.is_dir() {
            rust_files(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    out.sort();
    Ok(())
}

/// The string literals of `src` that are one of the language `tags`: (line, literal).
fn tag_findings<'s>(src: &'s str, tags: &[String]) -> Vec<(usize, &'s str)> {
    tokens(src)
        .into_iter()
        .filter_map(|t| match t {
            Tok::Str(lit, line) if tags.iter().any(|tag| tag == lit) => Some((line, lit)),
            _ => None,
        })
        .collect()
}

/// The tags of the shipped languages: the folders of the shell's texts.
fn shipped_tags(root: &Path) -> Result<Vec<String>> {
    let dir = root.join(TEXTS);
    let mut tags = Vec::new();
    for entry in std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        if entry.path().is_dir() {
            tags.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    Ok(tags)
}

/// The violations of the UI-text rule in the repository at `root`: each literal with its file and line.
pub(crate) fn check(root: &Path) -> Result<Vec<String>> {
    let relative = |path: &Path| {
        path.strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    };
    let mut files = Vec::new();
    rust_files(&root.join(SCANNED), &mut files)?;
    let mut out = Vec::new();
    for path in files {
        let rel = relative(&path);
        // The test tool's frames and messages (`--visual`) reach no egui text call.
        if rel.ends_with("/visual.rs") {
            continue;
        }
        let src = std::fs::read_to_string(&path).with_context(|| format!("reading {rel}"))?;
        for (line, lit) in findings(&src) {
            out.push(format!(
                "{rel}:{line}: the literal \"{lit}\" reaches an egui text call; give it a key in \
                 a file of crates/ew-viewmodel/texts/en-GB/"
            ));
        }
    }
    let tags = shipped_tags(root)?;
    for dir in TAGLESS {
        let mut files = Vec::new();
        rust_files(&root.join(dir), &mut files)?;
        for path in files {
            let rel = relative(&path);
            if rel == TAGS_HOME {
                continue;
            }
            let src = std::fs::read_to_string(&path).with_context(|| format!("reading {rel}"))?;
            for (line, lit) in tag_findings(&src, &tags) {
                out.push(format!(
                    "{rel}:{line}: the language tag \"{lit}\" is written out; make a text stored in several \
                     languages with strings::shipped_render_map of a key in crates/ew-viewmodel/texts, and loop \
                     over the languages with strings::shipped_tags"
                ));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(src: &str) -> Vec<(usize, &str)> {
        findings(src)
    }

    /// Every text call is read, a literal inside `format!` too; keys, placeholders, symbols, comments, other calls and
    /// the test module are not.
    #[test]
    fn the_calls_keys_and_exceptions() {
        let src = r##"
fn f(ui: &mut Ui) {
    ui.button(format!("{} items", n));
    let _ = r.on_hover_text("Tip");
    RichText::new("Big");
    WidgetInfo::labeled(WidgetType::Button, true, "Name");
    WidgetInfo::selected(WidgetType::Checkbox, true, on, r#"Raw "x""#);
    ui.label(strings::text(key!("menu-file")));
    ui.label(strings::text(Key::run_time(&format!("tool-{name}"))));
    ui.label(format!("{a}{b}"));
    ui.label("▸");
    // ui.label("Comment");
    let c = '"'; let q = '\''; let l: &'static str = "x"; field_label("device", "tag");
    egui::Id::new("id");
}
#[cfg(test)]
mod tests { fn t(ui: &mut Ui) { ui.label("Test"); } }
"##;
        assert_eq!(
            found(src),
            [
                (3, "{} items"),
                (4, "Tip"),
                (5, "Big"),
                (6, "Name"),
                (7, r#"Raw "x""#),
            ]
        );
    }

    /// Each call of the widened list is read; a painter's `text(` only on a painter, and another `.text(`
    /// or a `new(` of another type not.
    #[test]
    fn the_widened_calls() {
        let src = r##"
fn f(ui: &mut Ui) {
    ui.heading("Heading");
    ui.selectable_label(on, "Selectable");
    ui.checkbox(&mut on, "Check");
    ui.small_button("Small");
    ui.menu_button("Menu", |ui| {});
    ui.collapsing("Collapsing", |ui| {});
    TextEdit::singleline(&mut s).hint_text("Hint");
    Button::new("Button");
    egui::Label::new("Label");
    ui.painter().text(pos, align, "Painted", font, colour);
    painter.text(pos, align, "Painter", font, colour);
    chord.text("Not a text call");
    Id::new("not a text");
}
"##;
        assert_eq!(
            found(src),
            [
                (3, "Heading"),
                (4, "Selectable"),
                (5, "Check"),
                (6, "Small"),
                (7, "Menu"),
                (8, "Collapsing"),
                (9, "Hint"),
                (10, "Button"),
                (11, "Label"),
                (12, "Painted"),
                (13, "Painter"),
            ]
        );
    }

    /// Of `menu_button(` and `collapsing(` only the title is read, so a literal in the closure that reaches
    /// no text (`Id::new`) is not found.
    #[test]
    fn a_menu_closure_literal_is_not_a_text() {
        let src = r##"
fn f(ui: &mut Ui) {
    ui.menu_button("Menu", |ui| {
        ui.push_id(Id::new("menu id"), |ui| {});
    });
    ui.collapsing(title, |ui| {
        let _ = egui::Id::new("collapsing id");
    });
}
"##;
        assert_eq!(found(src), [(3, "Menu")]);
    }

    /// A text call nested in the closure of `menu_button(` or `collapsing(` is found once, by its own call.
    #[test]
    fn a_nested_label_is_found_once() {
        let src = r##"
fn f(ui: &mut Ui) {
    ui.menu_button(title, |ui| {
        ui.label("In the menu");
    });
    ui.collapsing("Section", |ui| {
        ui.label("In the section");
    });
}
"##;
        assert_eq!(
            found(src),
            [(4, "In the menu"), (6, "Section"), (7, "In the section")]
        );
    }

    /// A literal that is a shipped tag is found, whether it is a map key or a pair's first part; a longer text that holds
    /// one, a comment and the test module are not.
    #[test]
    fn a_language_tag_literal_is_found() {
        let tags = ["en-GB".to_owned(), "nl-NL".to_owned()];
        let src = r##"
fn f() {
    let a = json!({ "en-GB": english, "nl-NL": dutch });
    let b = [("en-GB", x)];
    let c = "has no en-GB";
    // "en-GB"
}
#[cfg(test)]
mod tests { fn t() { let _ = "nl-NL"; } }
"##;
        assert_eq!(
            tag_findings(src, &tags),
            [(3, "en-GB"), (3, "nl-NL"), (4, "en-GB")]
        );
    }

    /// Placeholders, escapes, symbols, separators and digits are no letters; a word is.
    #[test]
    fn a_literal_without_a_letter_passes() {
        assert!(no_letter("{}"));
        assert!(no_letter("{a}{b:>3}"));
        assert!(no_letter(""));
        assert!(no_letter("{a} {b}"));
        assert!(no_letter("{} / {}: {}"));
        assert!(no_letter("\\u{2605}"));
        assert!(no_letter("\\n"));
        assert!(no_letter("· {state}"));
        assert!(no_letter("-"));
        assert!(!no_letter("{} items"));
        assert!(!no_letter("▸ Next"));
    }
}
