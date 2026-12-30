// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shell's texts through Fluent: the completeness gate; the pseudo-locale en-XA; the run-time switch. Part 4:
//! the arguments of every Dutch message, the terminology table.

use crate::common::{Tmp, done};
use ew_viewmodel::actions::{self, Menu, Submenu};
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::{Outcome, ShellModel};
use ew_viewmodel::{key, strings};
use serde_json::{Value, json};

/// An argument is a string, never reformatted as a number; a missing one shows as `{n}`, as before.
#[test]
fn arguments_are_strings() {
    assert_eq!(
        strings::format(key!("junction-wire-row"), &["1000", "1.50", "-0"]),
        "1000: 1.50 to -0"
    );
    assert_eq!(
        strings::format(key!("junction-wire-row"), &["A"]),
        "A: {1} to {2}"
    );
    assert_eq!(
        strings::text(key!("wizard-error-format")),
        "A numbering format contains {page}, {letter} and {counter}, in any order. Only capital letters, digits and - are allowed between them, and every opening brace needs a closing brace."
    );
}

/// Every choice of the form of Parts, in its rows and in its tables' columns, has its words in both languages: a port's
/// Connection reads "Buitendraad", never the word the file holds.
#[test]
fn every_choice_of_the_part_form_has_its_words_in_both_languages() {
    use ew_viewmodel::ew_api::output::FieldType;
    let sample = std::path::Path::new(crate::common::SAMPLE);
    let (session, _) = ew_viewmodel::ew_api::Session::open_read_only(sample, "test").expect("opens");
    let start = ew_viewmodel::ew_api::parts::start_named("fitting").expect("a start");
    let sheet = session.start_sheet(start).expect("its sheet");
    let mut fields: Vec<(String, &FieldType)> =
        sheet.rows.iter().map(|r| (r.path.to_owned(), &r.ty)).collect();
    for t in &sheet.tables {
        fields.extend((t.columns.iter()).map(|(member, ty)| (format!("{}[0].{member}", t.path), ty)));
    }
    let mut missing = Vec::new();
    let mut read = 0;
    for (path, ty) in &fields {
        let FieldType::Enum { options } = ty.inner() else {
            continue;
        };
        for value in options {
            read += 1;
            if strings::field_choice_texts("part", path, value).len() != 2 {
                missing.push(format!("{path}: {value}"));
            }
        }
    }
    assert!(read > 0, "the form has choices");
    assert_eq!(missing, Vec::<String>::new());
}

/// The completeness gate lists every en-GB key a shipped locale (en-GB, nl-NL) lacks.
#[test]
fn every_shipped_locale_has_every_key() {
    let locales = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("texts");
    let mut shipped: Vec<String> = std::fs::read_dir(&locales)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    shipped.sort();
    assert!(shipped.iter().any(|l| l == "en-GB"), "{shipped:?}");
    // The window's texts: its own files and those of the session and the commands.
    let ids = |locale: &str| -> Vec<&'static str> {
        strings::sources(locale)
            .flat_map(str::lines)
            .filter_map(|l| l.split_once(" =").map(|(id, _)| id))
            .collect()
    };
    let keys: Vec<&str> = ids("en-GB")
        .into_iter()
        .filter(|id| id.starts_with(|c: char| c.is_ascii_alphabetic()))
        .collect();
    let mut missing = Vec::new();
    for locale in &shipped {
        let ids = ids(locale);
        for key in &keys {
            if !ids.contains(key) {
                missing.push(format!("{locale}: {key}"));
            }
        }
    }
    assert_eq!(missing, Vec::<String>::new());
}

/// en-XA accents every letter, pads by 35 % of the length rounded up and brackets the text; the arguments stay
/// and are filled; en-GB is back after the switch.
#[test]
fn the_pseudo_locale_accents_pads_and_brackets() {
    assert!(strings::set_locale(strings::PSEUDO));
    assert_eq!(strings::locale(), "en-XA");
    // "File": 4 letters, 2 of padding (1.4 rounded up).
    assert_eq!(strings::text(key!("menu-file")), "⟦Ƒíĺé~~⟧");
    assert_eq!(
        strings::format(key!("junction-wire-row"), &["X1", "2", "3"]),
        "⟦X1: 2 ţó 3~~~~~~⟧"
    );
    assert!(!strings::set_locale("xx"));
    assert_eq!(strings::locale(), "en-XA");
    assert!(strings::set_locale("en"));
    assert_eq!(strings::text(key!("menu-file")), "File");
}

/// The shipped Dutch and a test language are offered with their own names and
/// switched at run time; a test language falls back to en-GB per message and never replaces a shipped one; the
/// pseudo-locale is never offered.
#[test]
fn a_test_language_switches_and_falls_back() {
    strings::register_locale_for_tests("fy", "language-name = Frysk\nmenu-view = Byld\n");
    strings::register_locale_for_tests("nl", "language-name = Test\nmenu-view = Test\n");
    assert!(strings::set_locale(strings::PSEUDO));
    let languages = strings::languages();
    assert_eq!(
        languages,
        [("en", "English"), ("nl", "Nederlands"), ("fy", "Frysk")]
    );
    assert!(strings::set_locale("fy"));
    assert_eq!(strings::text(key!("menu-view")), "Byld");
    assert_eq!(strings::text(key!("menu-file")), "File");
    assert_eq!(strings::rule_language(), "en-GB");
    assert!(strings::set_locale("nl"));
    assert_eq!(strings::locale(), "nl");
    assert_eq!(strings::text(key!("menu-view")), "Beeld");
    assert_eq!(strings::text(key!("menu-file")), "Bestand");
    assert_eq!(strings::rule_language(), "nl-NL");
    assert!(strings::set_locale("en"));
    assert_eq!(strings::text(key!("menu-view")), "View");
    assert_eq!(strings::rule_language(), "en-GB");
}

/// The `$pN` arguments of each message of the Fluent file `ftl`, by key: in a placeable `{ $pN }` or a function's
/// `{ IN_SENTENCE($pN) }`.
fn arguments(ftl: &str) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    ftl.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once(" = "))
        .map(|(key, text)| {
            let args = text
                .split('$')
                .skip(1)
                .map(|rest| rest.chars().take_while(char::is_ascii_alphanumeric).collect())
                .collect();
            (key.to_owned(), args)
        })
        .collect()
}

/// The window's files of the shipped locale `locale`, its own and those of the session and the commands, one after
/// the other.
fn shipped_file(locale: &str) -> String {
    strings::sources(locale).collect::<String>().replace("\r\n", "\n")
}

/// Doc 16a §8 item 5: in every shipped locale every whole toast text ends with its full stop. Exempt
/// by name: the toasts' button and label words, and the fragments composed into another toast's sentence.
#[test]
fn every_toast_ends_with_its_full_stop() {
    const LABELS: [&str; 12] = [
        "toast-show-folder",
        "toast-open-file",
        "toast-undo",
        "toast-close",
        "toast-open",
        "toast-dismiss",
        "toast-name",
        "toast-convert",
        "toast-show-block",
        "toast-show-changes",
        "toast-back-to-editor",
        "toast-place-contact",
    ];
    const FRAGMENTS: [&str; 4] = [
        "toast-external-git",
        "toast-cable-new-cores",
        "toast-cable-new-cores-one",
        "toast-device-retagged",
    ];
    for locale in ["en-GB", "nl-NL"] {
        let ftl = shipped_file(locale);
        let lines: Vec<&str> = ftl.lines().collect();
        let mut without = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let Some((key, text)) = line.split_once(" = ") else {
                continue;
            };
            if !key.starts_with("toast-") || LABELS.contains(&key) || FRAGMENTS.contains(&key) {
                continue;
            }
            // A message's last line holds its end.
            let end = lines[i + 1..]
                .iter()
                .take_while(|l| l.starts_with(' '))
                .last()
                .copied()
                .unwrap_or(text);
            if !end.trim_end().ends_with('.') {
                without.push(key);
            }
        }
        assert_eq!(without, Vec::<&str>::new(), "{locale}");
    }
}

/// Every key of every shipped locale takes the arguments of its en-GB message, no more and
/// no fewer, and a locale has no key en-GB lacks.
#[test]
fn every_message_takes_the_arguments_of_en_gb() {
    let en = arguments(&shipped_file("en-GB"));
    let locales = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("texts");
    let mut differ = Vec::new();
    for entry in std::fs::read_dir(&locales).unwrap() {
        let locale = entry.unwrap().file_name().to_string_lossy().into_owned();
        for (key, args) in arguments(&shipped_file(&locale)) {
            match en.get(&key) {
                None => differ.push(format!("{locale}: {key} is not an en-GB key")),
                Some(want) if *want != args => {
                    differ.push(format!("{locale}: {key} takes {args:?}, en-GB {want:?}"))
                }
                Some(_) => {}
            }
        }
    }
    assert_eq!(differ, Vec::<String>::new());
}

/// A row of the terminology table: the en-GB term, the nl-NL term and the rejected alternatives.
struct Term {
    en: String,
    nl: String,
    not: Vec<String>,
}

/// The terminology table at the head of the nl-NL file: its `# term: <en-GB> = <nl-NL> (not: <alt>, <alt>)` lines.
fn terms(ftl: &str) -> Vec<Term> {
    ftl.lines()
        .filter_map(|l| l.strip_prefix("# term: "))
        .map(|row| {
            let (en, rest) = row.split_once(" = ").expect("a row has en-GB = nl-NL");
            let (nl, not) = match rest.split_once(" (not: ") {
                Some((nl, not)) => (
                    nl,
                    not.strip_suffix(')')
                        .expect("a closing parenthesis")
                        .split(", ")
                        .map(str::to_owned)
                        .collect(),
                ),
                None => (rest, Vec::new()),
            };
            Term {
                en: en.to_owned(),
                nl: nl.to_owned(),
                not,
            }
        })
        .collect()
}

/// The stem of a one-word term: the word without its last consonant and one vowel of a doubled vowel before it,
/// so that a Dutch plural or compound counts ("klemmenstrook" → "klemmenstro", which "klemmenstroken" starts with).
fn stem(word: &str) -> String {
    let mut s: Vec<char> = word.chars().collect();
    if s.len() > 3 && s.last().is_some_and(|c| !"aeiou".contains(*c)) {
        s.pop();
        let n = s.len();
        if n >= 2 && s[n - 1] == s[n - 2] && "aeiou".contains(s[n - 1]) {
            s.pop();
        }
    }
    s.into_iter().collect()
}

/// Whether `term` is used in `texts` (lower case), case-insensitive and at the start of a word: a one-word term as a
/// word that starts with its stem, or with the whole term when its stem is shorter than four letters ("goot" is no
/// stem of "goed"); a term of several words (or with a hyphen) as a phrase that starts a word.
fn uses(texts: &str, term: &str) -> bool {
    let term = term.to_lowercase();
    let starts_word = |i: usize| i == 0 || !texts[..i].chars().next_back().is_some_and(char::is_alphanumeric);
    if term.chars().all(char::is_alphanumeric) {
        let stem = Some(stem(&term))
            .filter(|s| s.chars().count() >= 4)
            .unwrap_or_else(|| term.clone());
        texts
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word.starts_with(&stem))
    } else {
        texts.match_indices(&term).any(|(i, _)| starts_word(i))
    }
}

/// Whether the en-GB `term` is used in `texts` (lower case) as whole words: the term at the start of a word and
/// ending one, or followed by a plural's "s" or "es" that ends it ("terminals" is "terminal", "termination" is not;
/// "parts" is "part", "parties" is not).
fn en_uses(texts: &str, term: &str) -> bool {
    let term = term.to_lowercase();
    // An identifier's underscore joins its words: `props.accept_tag_proposal` holds no "tag".
    let alnum = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    texts.match_indices(&term).any(|(i, _)| {
        let rest = &texts[i + term.len()..];
        let rest = ["es", "s"]
            .iter()
            .find_map(|p| rest.strip_prefix(p).filter(|r| !alnum(r.chars().next())))
            .unwrap_or(rest);
        !alnum(texts[..i].chars().next_back()) && !alnum(rest.chars().next())
    })
}

/// The Dutch forms of a one-word term: the term and its plurals, "klem" "klemmen", "draad" "draden",
/// "kast" "kasten", "ader" "aders", "doorsnede" "doorsneden" ("pagina's" splits into "pagina" and "s").
fn nl_forms(term: &str) -> Vec<String> {
    let last = term.chars().last().map(String::from).unwrap_or_default();
    let mut forms = vec![
        term.to_owned(),
        format!("{term}s"),
        format!("{term}n"),
        format!("{term}en"),
        format!("{term}{last}en"),
        format!("{}{last}en", stem(term)),
    ];
    forms.sort();
    forms.dedup();
    forms
}

/// Whether the Dutch `term` is in `texts` (lower case) as a word or at a compound part's edge, so that a
/// compound by the table counts ("klemmenstrook" holds "klem", "draadartikel" "artikel", "proceskenmerk" "kenmerk")
/// and a word that only shares letters does not ("kleur" and "klep" hold no "klem", "kader" no "ader"): a one-word
/// term or its plural ([`nl_forms`]) starting a word, or after at least three letters ending one or, for a term of
/// six letters or more, standing inside it ("paneellayoutpagina"); a term of several words as a phrase starting a
/// word.
fn nl_has(texts: &str, term: &str) -> bool {
    let term = term.to_lowercase();
    if term.chars().all(char::is_alphanumeric) {
        let forms = nl_forms(&term);
        let long = term.chars().count() >= 6;
        texts.split(|c: char| !c.is_alphanumeric()).any(|word| {
            forms.iter().any(|f| {
                word.match_indices(f.as_str()).any(|(i, _)| {
                    let head = word[..i].chars().count();
                    head == 0 || (head >= 3 && (long || i + f.len() == word.len()))
                })
            })
        })
    } else {
        texts
            .match_indices(&term)
            .any(|(i, _)| i == 0 || !texts[..i].chars().next_back().is_some_and(char::is_alphanumeric))
    }
}

/// Whether the rejected Dutch word `alt` is in `texts` (lower case), inside a word too ("standaarddraadkleur"
/// holds "draadkleur"), once the row's own term `own` is taken out, its plural too ("kabelgoot" and "kabelgoten" hold
/// a duct's "goot" by right).
fn nl_rejected(texts: &str, alt: &str, own: &str) -> bool {
    let mut texts = texts.to_owned();
    if !own.is_empty() {
        // The longest form first, so that a plural goes whole.
        let mut forms = nl_forms(&own.to_lowercase());
        forms.sort_by_key(|f| std::cmp::Reverse(f.len()));
        for form in forms {
            texts = texts.replace(&form, " ");
        }
    }
    let alt = alt.to_lowercase();
    if alt.chars().all(char::is_alphanumeric) {
        nl_forms(&alt).iter().any(|f| texts.contains(f.as_str()))
    } else {
        texts.contains(&alt)
    }
}

/// The messages of the Fluent file `ftl` by key: each message's texts as `texts` reads them, its attributes, select
/// arms and continuation lines included.
fn messages_of(ftl: &str) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    let mut current: Option<(String, String)> = None;
    for line in ftl.lines() {
        let top = !line.starts_with(char::is_whitespace) && !line.starts_with('#') && !line.trim().is_empty();
        if top {
            if let Some((k, body)) = current.take() {
                out.insert(k, texts(&body));
            }
            let (k, v) = line.split_once('=').expect("a message has key = value");
            current = Some((k.trim().to_owned(), format!("k = {}", v.trim_start())));
        } else if let Some((_, body)) = &mut current
            && !line.starts_with('#')
        {
            body.push('\n');
            body.push_str(line);
        }
    }
    if let Some((k, body)) = current {
        out.insert(k, texts(&body));
    }
    out
}

/// The message texts of the Fluent file `ftl` in lower case, one per line: each message's value, its attributes
/// (`.title = …`), the arms of its selectors (`[one] …`, `*[other] …`) and its continuation lines,
/// with the placeables (`{ $cp_tag }`, a selector's head) left out: they are no words of the text.
fn texts(ftl: &str) -> String {
    ftl.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty() && !l.trim_start().starts_with(".was "))
        .map(|l| {
            let text = match l.split_once(" = ") {
                Some((_, text)) => text,
                None => {
                    let t = l.trim_start().trim_start_matches('*');
                    t.strip_prefix('[')
                        .and_then(|t| t.split_once(']'))
                        .map_or(t, |(_, text)| text)
                }
            };
            let mut words = String::new();
            let mut depth = 0usize;
            for c in text.chars() {
                match c {
                    '{' => depth += 1,
                    '}' => depth = depth.saturating_sub(1),
                    // A soft hyphen marks where the rail may break a name: the word is whole.
                    '\u{ad}' => {}
                    c if depth == 0 => words.push(c),
                    _ => {}
                }
            }
            words.to_lowercase()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The checks' nl-NL rule messages (`ew-checks`), which the Messages pane shows in Dutch.
fn rule_messages_nl() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ew-checks/texts/nl-NL/rules.ftl");
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

/// The messages whose en-GB text holds a table term in another sense than the table's, by (key, term, the
/// sense): the terminology table does not ask the row's Dutch term there.
const OTHER_SENSES: &[(&str, &str, &str)] = &[
    (
        "parts-pins-one-point",
        "terminal strip",
        "the terminal blocks of one device (klemmenblok), not a strip of terminals",
    ),
    (
        "part-field-fluid-ports-connection",
        "connection",
        "what a port of a part is, a column of the table Ports (Aansluiting)",
    ),
    (
        "part-field-fluid-ports-connection-in",
        "connection",
        "what a port of a part is, a column of the table Ports (Aansluiting)",
    ),
    (
        "part-port-screws-in",
        "part",
        "the piece whose port it goes into (onderdeel), no article",
    ),
    (
        "part-port-pushes-in",
        "part",
        "the piece whose port it goes into (onderdeel), no article",
    ),
    (
        "rule-ew-core-075",
        "part",
        "what is drawn on the page at the wire's ends (onderdeel), no article",
    ),
    (
        "rule-ew-core-076",
        "part",
        "what is drawn on the page at the wire's ends (onderdeel), no article",
    ),
    (
        "rule-ew-fl-029",
        "connection",
        "what a port of a part is, the column Connection (Aansluiting)",
    ),
    (
        "rule-ew-fl-031",
        "connection",
        "what a port of a part is, the column Connection (Aansluiting)",
    ),
    (
        "rule-ew-fl-032",
        "connection",
        "what a port of a part is, the column Connection (Aansluiting)",
    ),
    (
        "rule-ew-fl-032",
        "part",
        "one of the pieces in a line (onderdeel), no article",
    ),
    (
        "part-sheet-port-thread",
        "connection",
        "a port of a pneumatic part (aansluiting)",
    ),
    (
        "drilling-template",
        "template",
        "a template for drilling (boormal)",
    ),
    (
        "drilling-nothing",
        "template",
        "a template for drilling (boormal)",
    ),
    ("template-file", "template", "a template for drilling (boormal)"),
    (
        "drilling-written-both",
        "template",
        "a template for drilling (boormal)",
    ),
    (
        "drilling-written-template",
        "template",
        "a template for drilling (boormal)",
    ),
    (
        "report-kind-valve-terminal-config",
        "terminal",
        "a valve terminal (ventieleiland), not a strip's terminal",
    ),
    (
        "part-start-terminal-valve",
        "terminal",
        "a valve terminal (ventieleiland), not a strip's terminal",
    ),
    ("action-view-frame-stats", "frame", "a drawn frame of the window"),
    ("canvas-stats-frame", "frame", "a drawn frame of the window"),
    (
        "action-view-workspace-reset",
        "layout",
        "the window's layout (indeling)",
    ),
    (
        "action-view-workspace-save",
        "layout",
        "the window's layout (indeling)",
    ),
    ("banner-workspace-bad", "layout", "the window's layout (indeling)"),
    (
        "dialog-save-workspace",
        "layout",
        "the window's layout (indeling)",
    ),
    ("save-workspace-title", "layout", "the window's layout (indeling)"),
    ("layout-too-deep", "layout", "the window's layout (indeling)"),
    ("layout-too-many", "layout", "the window's layout (indeling)"),
    ("keymap-ctrl-alt", "layout", "a keyboard layout (indeling)"),
    (
        "choice-report_blocks-standard",
        "layout",
        "the report pages' layout (indeling)",
    ),
    ("wizard-hint-frame", "layout", "a frame's layout (opmaak)"),
    ("command-bond-create", "bond", "the verb (verbinden)"),
    ("toast-bind-off-card", "wire", "the verb (verbinden)"),
    ("rule-ew-pot-021", "wire", "the verb (verbinden)"),
    ("rule-ew-num-001", "unfreeze", "the separable verb (maak … los)"),
    // The printed sleeve on a wire's end (doc 13 §5.1: a merker, the owner's ruling), not the drawing's wire marker.
    (
        "label-set-wire-markers",
        "wire marker",
        "the sleeve on a wire's end (draadmerker)",
    ),
    (
        "rule-ew-core-071",
        "part",
        "the phrase \"takes part in\" (meetellen)",
    ),
    ("error-join-no-slot", "device", "the script parameter `device=`"),
    (
        "error-no-external",
        "connection",
        "the far device's connection (aansluiting) in `device:connection`",
    ),
    (
        "form-connection",
        "connection",
        "an external reference's far connection (aansluiting)",
    ),
    (
        "part-hint-fluid-ports",
        "connection",
        "a part's pneumatic ports as its data sheet names them (aansluitingen)",
    ),
    // The release's Git tag, named "the tag" or the verb (Git's own word, "tag").
    // A computer's terminal, where `ew` runs (de opdrachtregel).
    (
        "refusal-purge-human-only",
        "terminal",
        "a computer's terminal (opdrachtregel)",
    ),
    // A valve terminal (ventieleiland).
    (
        "reason-valve-no-part",
        "terminal",
        "a valve terminal (ventieleiland)",
    ),
    (
        "refusal-drive-room",
        "terminal",
        "a valve terminal (ventieleiland)",
    ),
    ("form-revision-git", "tag", "the verb of Git (taggen)"),
    ("error-revision-git", "tag", "a Git tag"),
    ("revision-complete-git", "tag", "a Git tag"),
    ("release-error-git-consent", "tag", "a Git tag"),
    ("release-error-tag-exists", "tag", "a Git tag"),
    // "not part of an assembly", a share (deel).
    (
        "refusal-layout-not-assembly",
        "part",
        "a share of an assembly (deel)",
    ),
    // A command, a member, a value or a library kind by its own name, a rule pack's code, a Git tag, a share.
    (
        "refusal-box-black-terminal",
        "device",
        "the command `device.place`",
    ),
    (
        "refusal-check-waive-rule-id",
        "core",
        "the rule pack code EW-CORE",
    ),
    ("refusal-library-copy-hash", "core", "the rule code EW-CORE-014"),
    // Another crate's error by its own words, a rule code, a language tag.
    ("refusal-schema-float", "core", "the rule code EW-CORE-007"),
    ("refusal-ident-lang-tag", "tag", "a language tag (taalcode)"),
    (
        "refusal-ident-lang-tag-canonical",
        "tag",
        "a language tag (taalcode)",
    ),
    (
        "refusal-fields-port-role-unknown",
        "device",
        "the port role value `device`",
    ),
    (
        "refusal-join-device-link",
        "part",
        "the phrase \"takes part in\" (neemt deel aan)",
    ),
    (
        "refusal-layout-carrier-edit-no-member",
        "part",
        "the member `part`",
    ),
    ("refusal-library-embed-kind", "part", "the library kind `part`"),
    (
        "refusal-library-embed-kind",
        "symbol",
        "the library kind `symbol`",
    ),
    ("refusal-paste-library-kind", "part", "the library kind `part`"),
    (
        "refusal-paste-library-kind",
        "symbol",
        "the library kind `symbol`",
    ),
    (
        "refusal-library-update-not-held",
        "library",
        "the command `library.embed`",
    ),
    (
        "refusal-library-update-not-held",
        "part",
        "the command `part.assign`",
    ),
    ("refusal-revision-git-tag", "tag", "a Git tag"),
    // What holes are made for: a device, a rail, a duct or a gland (onderdeel).
    (
        "rework-count-make-holes",
        "part",
        "a thing of the cabinet, no article (onderdeel)",
    ),
    // A part of a valve terminal drawn over several pages (deel, doc 11 §3.2).
    (
        "command-valve_terminal-draw_parts",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "action-fluid-parts",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "rack-parts-line",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "rack-parts-start",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "rack-parts-to-before",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "rack-parts-to-next",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "rack-parts-to-page",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "refusal-parts-no-folio",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "refusal-parts-no-room-one",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "refusal-parts-no-room",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "refusal-parts-not-fluid",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "refusal-parts-one-page",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "refusal-parts-order",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "refusal-terminal-drawn-in-parts",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "rule-ew-fl-021",
        "part",
        "a part of a terminal drawn over several pages (deel)",
    ),
    (
        "package-about-drilling-folder",
        "template",
        "a template for drilling (boormal)",
    ),
    (
        "package-holds-drilling",
        "template",
        "a template for drilling (boormal)",
    ),
    (
        "fix-rebind-map-channel",
        "part",
        "the position map (positietoewijzing)",
    ),
    (
        "refusal-drive-throttles-terminal",
        "exhaust",
        "the verb (ontlucht)",
    ),
    (
        "refusal-fields-line-kind",
        "exhaust",
        "the literal field value `exhaust`",
    ),
    (
        "rule-ew-lay-016",
        "assembly",
        "referred to by its tag placeable `{ $assembly }`",
    ),
    (
        "canvas-place-on-canvas",
        "canvas",
        "idiomatic Dutch for placing on the page (op de pagina plaatsen)",
    ),
    (
        "reason-drop-its-function",
        "canvas",
        "quotes the action Place on canvas (op de pagina plaatsen)",
    ),
    (
        "reason-nav-place-it",
        "canvas",
        "quotes the action Place on canvas (op de pagina plaatsen)",
    ),
];

/// The terminology table heads the nl-NL file with its rows; over the
/// messages, each Dutch term is used where its en-GB term is, and no rejected alternative is (one that is the Dutch
/// term of another row, "kabel" for a cable, is that row's).
#[test]
fn the_terminology_table_is_followed() {
    let nl = shipped_file("nl-NL");
    let table = terms(&nl);
    let rows: Vec<String> = table.iter().map(|t| format!("{} = {}", t.en, t.nl)).collect();
    for fixed in [
        "device = apparaat",
        "function = functie",
        "terminal = klem",
        "connection point = aansluitpunt",
        "connection = verbinding",
        "wire = draad",
        "wire colour = aderkleur",
        "wire marker = draadmerker",
        "interruption point = onderbrekingspunt",
        "terminal strip = klemmenstrook",
        "potential = potentiaal",
        "part = artikel",
        "messages = meldingen",
        "tag = kenmerk",
        "structure node = structuurknooppunt",
        "template = sjabloon",
        "title block = titelblok",
        "page = pagina",
        "cross-section = doorsnede",
    ] {
        assert!(rows.iter().any(|r| r == fixed), "the row {fixed}");
    }
    let header_ends = nl.find("\nmenu-file = ").unwrap();
    assert!(nl[..header_ends].contains("# term: device = apparaat (not: toestel, component)\n"));
    // The checks' Dutch messages follow the table too, select arms and attributes included.
    let rules = texts(&rule_messages_nl());
    // Message by message. Each table term an en-GB message holds as whole words (the longest first, a term
    // inside a longer one not counted again) is its Dutch term in the nl-NL message, inside a compound too. A rejected
    // word is refused at the start of a Dutch word: everywhere, or, when it is (in) another row's Dutch term ("kabel"
    // for a cable, "kabelgoot" for a duct), in the messages whose en-GB text holds this row's term and not that row's.
    let mut by_length: Vec<&Term> = table.iter().collect();
    by_length.sort_by_key(|t| std::cmp::Reverse(t.en.len()));
    let rule_file = |locale: &str| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ew-checks/texts")
            .join(locale)
            .join("rules.ftl");
        std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
    };
    // Each rejected word with the other rows whose Dutch term holds it: the same for every message, so found once.
    let rejected: Vec<(&Term, &String, Vec<&Term>)> = table
        .iter()
        .flat_map(|term| {
            let table = &table;
            term.not.iter().map(move |alt| {
                let owners = table
                    .iter()
                    .filter(|t| t.en != term.en && nl_rejected(&t.nl, alt, ""))
                    .collect();
                (term, alt, owners)
            })
        })
        .collect();
    // The lists' and forms' texts (`ew-reports`), which the window prints on its pages: every file of a language.
    let report_files = |locale: &str| {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ew-reports/texts")
            .join(locale);
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "ftl"))
            .collect();
        files.sort();
        files
            .iter()
            .map(|p| std::fs::read_to_string(p).unwrap().replace("\r\n", "\n"))
            .collect::<String>()
    };
    let mut wrong = Vec::new();
    for (en_file, nl_file) in [
        (shipped_file("en-GB"), nl.clone()),
        (rule_file("en-GB"), rule_messages_nl()),
        (report_files("en-GB"), report_files("nl-NL")),
    ] {
        let dutch_messages = messages_of(&nl_file);
        for (key, en) in messages_of(&en_file) {
            let Some(dutch) = dutch_messages.get(&key) else {
                continue;
            };
            // A Git tag is Git's own word, "git tag" taken out; a message that names it "the tag" is listed
            // in OTHER_SENSES, so a device tag beside Git is still asked for its kenmerk.
            let mut english = en.replace("git tag", " ");
            let other_sense = |term: &Term| OTHER_SENSES.iter().any(|(k, t, _)| *k == key && *t == term.en);
            let mut held = Vec::new();
            for term in &by_length {
                if !other_sense(term) && en_uses(&english, &term.en) {
                    held.push(*term);
                    if !nl_has(dutch, &term.nl) {
                        wrong.push(format!("{key}: {} is {}, not {dutch:?}", term.en, term.nl));
                    }
                    english = english.replace(&term.en.to_lowercase(), " ");
                }
            }
            for (term, alt, owners) in &rejected {
                let allowed = !owners.is_empty()
                    && (!held.iter().any(|t| t.en == term.en) || owners.iter().any(|o| en_uses(&en, &o.en)));
                if !allowed && !other_sense(term) && nl_rejected(dutch, alt, &term.nl) {
                    wrong.push(format!("{key}: {} is {alt}, not {}: {dutch:?}", term.en, term.nl));
                }
            }
        }
    }
    // The checks never speak of Git: there the whole word "tag" is rejected for kenmerk (the shell's Git tags are tags).
    if rules.split(|c: char| !c.is_alphanumeric()).any(|w| w == "tag") {
        wrong.push("tag is tag somewhere in the checks' messages, not kenmerk".to_owned());
    }
    assert_eq!(wrong, Vec::<String>::new());
    // The checks themselves: a plural counts for its stem, a rejected word is found.
    assert!(uses("twee klemmenstroken", "klemmenstrook"));
    assert!(uses("de apparaten", "apparaat"));
    assert!(!uses("een klemmenblok", "klemmenstrook"));
    assert!(uses("het toestel", "toestel"));
    assert!(!uses("een revisie kan", "goot") && uses("de goot", "goot") && !uses("de kabelgoot", "goot"));
    // The en-GB side takes whole words and a plural, the Dutch side a compound by the table.
    assert!(en_uses("two terminals", "terminal") && en_uses("a wire's part", "part"));
    assert!(!en_uses("termination", "terminal") && !en_uses("parties", "part"));
    assert!(en_uses("cross-sections", "cross-section") && !en_uses("departure", "part"));
    assert!(nl_has("draadartikel overschreven", "artikel") && nl_has("proceskenmerk", "kenmerk"));
    assert!(nl_has("git-kenmerk", "kenmerk") && !nl_has("een onderdeel", "artikel"));
    // A term whole, by its plural or at a compound part's edge, never by letters it shares.
    assert!(
        !nl_has("buitenlandse kleurcode", "klem")
            && !nl_has("de klep", "klem")
            && !nl_has("het kader", "ader")
    );
    assert!(
        nl_has("twee klemmen", "klem") && nl_has("de klemmenstrook", "klem") && nl_has("de draden", "draad")
    );
    assert!(
        nl_has("manier om aders", "ader") && nl_has("twee kasten", "kast") && !nl_has("de kassa", "kast")
    );
    assert!(nl_rejected("de standaarddraadkleur", "draadkleur", "aderkleur"));
    assert!(!nl_rejected("de kabelgoot", "goot", "kabelgoot") && nl_rejected("de goot", "goot", "kabelgoot"));
    let read =
        texts("k = a { $x ->\n    [one] de lay-out\n   *[other] { $y } onderdeel\n}\n    .hint = een tag\n");
    assert_eq!(read, "a \n de lay-out\n  onderdeel\n\neen tag");
}

/// What the program works out for a value is "computed" ("berekend") wherever a person reads it, in the texts of every
/// crate: no en-GB text says "derived" (the rules' "derivation profile" is a name, not this word), and a Dutch text says
/// "afgeleid" only where its en-GB twin says "inferred", a guess the program makes. A finding the window does not count
/// yet is "not counted yet" ("nog niet geteld", the table's row) in every place that shows it, the Properties chip, the
/// Messages header, row and note, the badges and the status bar: those files say "pending" nowhere in en-GB.
#[test]
fn a_computed_value_is_never_called_derived() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let read = |p: &std::path::Path| std::fs::read_to_string(p).map(|t| t.replace("\r\n", "\n"));
    let mut found = Vec::new();
    for krate in std::fs::read_dir(&crates).unwrap() {
        let en_dir = krate.unwrap().path().join("texts/en-GB");
        let Ok(files) = std::fs::read_dir(&en_dir) else {
            continue;
        };
        for file in files {
            let file = file.unwrap().path();
            let en = messages_of(&read(&file).unwrap());
            let nl_file = en_dir.join("../nl-NL").join(file.file_name().unwrap());
            let nl = read(&nl_file).map(|t| messages_of(&t)).unwrap_or_default();
            let words = |text: &str| -> Vec<String> {
                text.split(|c: char| !c.is_alphabetic())
                    .map(str::to_owned)
                    .collect()
            };
            for (key, text) in &en {
                if words(text).iter().any(|w| w == "derived") {
                    found.push(format!("en-GB {key} says derived"));
                }
            }
            for (key, text) in &nl {
                let inferred = en
                    .get(key)
                    .is_some_and(|t| words(t).iter().any(|w| w == "inferred"));
                if words(text).iter().any(|w| w.starts_with("afgeleid")) && !inferred {
                    found.push(format!("nl-NL {key} says afgeleid"));
                }
            }
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            if ["checks.ftl", "navigators.ftl", "properties.ftl", "window.ftl"].contains(&name.as_str()) {
                for (key, text) in &en {
                    if words(text).iter().any(|w| w == "pending") {
                        found.push(format!("en-GB {key} says pending"));
                    }
                }
            }
        }
    }
    assert_eq!(found, Vec::<String>::new());
}

/// The messages of `ftl` whose key starts with `prefix`, by key: their lower-case texts.
fn messages_with(ftl: &str, prefix: &str) -> std::collections::BTreeMap<String, String> {
    ftl.lines()
        .filter(|l| l.starts_with(prefix))
        .filter_map(|l| l.split_once(" = "))
        .map(|(k, v)| (k.to_owned(), v.to_lowercase()))
        .collect()
}

/// The record kinds' words (the derivation's table, which the headings read) and the fields' Dutch headings follow
/// the terminology table message by message, so a right use elsewhere cannot hide a wrong one: each table term an
/// en-GB heading holds (the longest first, a term inside a longer one not counted again) is its Dutch term in the
/// nl-NL heading.
#[test]
fn the_kind_and_field_headings_follow_the_table_each() {
    let nl_file = shipped_file("nl-NL");
    let mut table = terms(&nl_file);
    table.sort_by_key(|t| std::cmp::Reverse(t.en.len()));
    let en_file = shipped_file("en-GB");
    let kinds = |locale: &str| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ew-derive/texts")
            .join(locale)
            .join("kinds.ftl");
        std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
    };
    let (kinds_en, kinds_nl) = (kinds("en-GB"), kinds("nl-NL"));
    let mut wrong = Vec::new();
    for (en_file, nl_file, prefix) in [(&kinds_en, &kinds_nl, "record-"), (&en_file, &nl_file, "field-")] {
        let nl = messages_with(nl_file, prefix);
        for (key, en) in messages_with(en_file, prefix) {
            let dutch = nl.get(&key).unwrap_or_else(|| panic!("{key} has no Dutch text"));
            // A Git tag is Git's own word ("Git-tag"), not the drawing's device tag (the Git
            // exemption).
            let mut english = en.replace("git tag", " ");
            for term in &table {
                if en_uses(&english, &term.en) {
                    if !nl_has(dutch, &term.nl) {
                        wrong.push(format!("{key}: {} is {}, not {dutch:?}", term.en, term.nl));
                    }
                    english = english.replace(&term.en.to_lowercase(), " ");
                }
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// With the terminology table by whole words and Dutch compounds, the en-GB words stand as they were
/// (English is never changed for a Dutch check) and the Dutch headings are compounds by the table.
#[test]
fn the_wordings_the_stem_match_forced_are_back() {
    let en = messages_with(&shipped_file("en-GB"), "");
    let nl = messages_with(&shipped_file("nl-NL"), "");
    let text = |m: &std::collections::BTreeMap<String, String>, k: &str| m.get(k).cloned().unwrap();
    assert_eq!(text(&en, "field-word-parties"), "parties");
    assert_eq!(text(&en, "field-word-termination"), "termination");
    assert_eq!(text(&nl, "field-word-git-tag"), "git-tag");
    assert_eq!(text(&nl, "column-process-tag"), "proceskenmerk");
    assert_eq!(
        text(&nl, "field-connection-overrides-wire-part"),
        "draadartikel overschreven"
    );
    assert_eq!(text(&nl, "field-function-template-entry"), "artikelfunctie");
    assert_eq!(text(&nl, "field-word-wire-part"), "draadartikel");
}

/// The items of View ▸ Language: (label, parameters, checked).
fn language_items(shell: &ShellModel) -> Vec<(String, Value, bool)> {
    let menus = actions::menu_model(shell);
    let view = menus.iter().find(|m| m.menu == Menu::View).unwrap();
    view.submenu(Submenu::Language)
        .unwrap()
        .iter()
        .map(|i| (i.label.clone(), i.params.clone(), i.checked))
        .collect()
}

/// The model half: View ▸ Language lists the languages under their own names with the current one checked, and
/// `view.language` switches the menus at run time and back; an unknown value is refused in words.
#[test]
fn view_language_switches_the_menus_and_back() {
    let tmp = Tmp::new("lo2");
    let mut shell = tmp.sample_shell("102");
    let english = ("English".to_owned(), json!({"value": "en"}), true);
    assert_eq!(
        language_items(&shell),
        [
            english.clone(),
            ("Nederlands".to_owned(), json!({"value": "nl"}), false)
        ]
    );
    done(&mut shell, "view.language", json!({"value": "nl"}));
    assert_eq!(strings::locale(), "nl");
    assert_eq!(shell.settings().language, "nl");
    let view = actions::menu_model(&shell)
        .into_iter()
        .find(|m| m.menu == Menu::View)
        .unwrap();
    assert_eq!(view.label, "Beeld");
    assert!(
        language_items(&shell).contains(&("Nederlands".to_owned(), json!({"value": "nl"}), true)),
        "Nederlands is checked"
    );
    assert_eq!(
        shell.dispatch("view.language", &json!({"value": "xx"})),
        Outcome::Failed {
            message: "“xx” is geen van de keuzes: en, nl.".to_owned()
        }
    );
    done(&mut shell, "view.language", json!({"value": "en"}));
    assert_eq!(strings::locale(), "en");
    assert_eq!(strings::text(key!("menu-view")), "View");
    shell.shutdown();
}

/// With the UI in Dutch the Messages detail shows the nl-NL text of every rule that reports on the page
/// (EW-CORE-033 word for word, for the supply cable -101W1 made to lack its length); in English it is the finding's
/// own message.
#[test]
fn the_messages_detail_follows_the_ui_language() {
    let tmp = Tmp::new("lo4");
    let mut shell = tmp.sample_in(ew_viewmodel::shell::Mode::Headless, true, "101");
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [{"ref": "tag:-101W1"}],
            "path": "cable.length", "value": "missing"}}),
    );
    done(&mut shell, "messages.show", json!({"on": true}));
    let table = shell
        .nav(NavKind::Messages)
        .and_then(|n| n.table())
        .cloned()
        .unwrap();
    let first = |rule: &str| {
        table
            .nodes
            .iter()
            .find(|n| n.role == NavRole::Finding && n.cells[1] == rule)
            .unwrap_or_else(|| panic!("a {rule} finding"))
            .clone()
    };
    let detail = |shell: &mut ShellModel, key: &str| {
        done(shell, "navigator.row", json!({"kind": "messages", "key": key}));
        shell.messages_detail().unwrap().message
    };
    let pot = first("EW-CORE-033");
    let cable = pot.cells[2]
        .split_once(" has no length yet")
        .map(|(tag, _)| tag.to_owned())
        .expect("the cable's tag");
    // The first finding of every rule on the page: each reads in Dutch.
    let mut rules = std::collections::BTreeSet::new();
    let others: Vec<_> = table
        .nodes
        .iter()
        .filter(|n| n.role == NavRole::Finding && rules.insert(n.cells[1].clone()))
        .cloned()
        .collect();
    assert_eq!(detail(&mut shell, &pot.key), pot.cells[2]);
    done(&mut shell, "view.language", json!({"value": "nl"}));
    assert_eq!(
        detail(&mut shell, &pot.key),
        format!(
            "{cable} heeft nog geen lengte. Vul die in bij de eigenschappen, of routeer de kabel in de layout."
        )
    );
    assert!(cable.ends_with("-101W1"), "{cable}");

    for other in &others {
        assert_ne!(
            detail(&mut shell, &other.key),
            strings::sentence_start(&other.cells[2]),
            "{} reads in Dutch",
            other.cells[1]
        );
    }
    done(&mut shell, "view.language", json!({"value": "en"}));
    assert_eq!(detail(&mut shell, &pot.key), pot.cells[2]);
    shell.shutdown();
}

/// With the UI in Dutch a finding's quick fix is labelled in Dutch, in the Messages
/// detail and in the table's fix cell; in English it is the fix's English label, the CLI's.
#[test]
fn the_quick_fix_label_follows_the_ui_language() {
    let tmp = Tmp::new("lo4fix");
    let mut shell = tmp.sample_in(ew_viewmodel::shell::Mode::Headless, true, "102");
    // As MS3: page 102's own description gives EW-CORE-023's finding, whose fix drops it.
    let page = shell
        .page_rows()
        .iter()
        .find(|r| r.folio == "102")
        .map(|r| r.id.to_string())
        .unwrap();
    done(
        &mut shell,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "page", "targets": [page], "path": "description_override",
            "value": "Overridden"}}),
    );
    done(&mut shell, "messages.show", json!({"on": true}));
    let table = |shell: &ShellModel| {
        shell
            .nav(NavKind::Messages)
            .and_then(|n| n.table())
            .cloned()
            .unwrap()
    };
    let fixed = table(&shell)
        .nodes
        .iter()
        .find(|n| n.role == NavRole::Finding && n.cells[5] == "Remove override")
        .expect("a finding with the drop-override fix")
        .clone();
    let fix = |shell: &mut ShellModel| {
        done(
            shell,
            "navigator.row",
            json!({"kind": "messages", "key": fixed.key}),
        );
        shell.messages_detail().unwrap().fix
    };
    assert_eq!(fix(&mut shell).as_deref(), Some("Remove override"));
    done(&mut shell, "view.language", json!({"value": "nl"}));
    assert_eq!(fix(&mut shell).as_deref(), Some("Overschrijving verwijderen"));
    let row = table(&shell)
        .nodes
        .iter()
        .find(|n| n.key == fixed.key)
        .cloned()
        .unwrap();
    assert_eq!(row.cells[5], "Overschrijving verwijderen");
    done(&mut shell, "view.language", json!({"value": "en"}));
    assert_eq!(fix(&mut shell).as_deref(), Some("Remove override"));
    shell.shutdown();
}

/// Whole in both languages: an imported record is "an item" / "een item";
/// a tutorial is a "zelfstudie" in the Dutch window, as Help ▸ Zelfstudies names it; the Properties card's title puts
/// the command's title mid-sentence in Dutch (`IN_SENTENCE`), as the Preview tab does.
#[test]
fn the_reworded_texts_in_both_languages() {
    let texts = || {
        [
            strings::format(key!("refusal-import-unknown-kind"), &["X"]),
            strings::format(key!("refusal-import-removed"), &["X"]),
            strings::text(key!("action-help-tutorials")).to_owned(),
            strings::text(key!("submenu-tutorials")).to_owned(),
            strings::text(key!("start-tutorials")).to_owned(),
            strings::text(key!("banner-tutorial-copy")).to_owned(),
            strings::format(
                key!("card-title-properties"),
                &[strings::command_title("fields.set")],
            ),
        ]
    };
    assert_eq!(
        texts(),
        [
            "an item of an unknown kind (X)",
            "an imported item was removed: X",
            "Tutorials",
            "Tutorials",
            "Tutorials and guides",
            "A fresh copy of the sample project was made for the tutorials.",
            "Preview of Set property",
        ]
    );
    assert!(strings::set_locale("nl"));
    let dutch = texts();
    assert!(strings::set_locale("en"));
    assert_eq!(
        dutch,
        [
            "een item van een onbekende soort (X)",
            "een geïmporteerd item is verwijderd: X",
            "Zelfstudies",
            "Zelfstudies",
            "Zelfstudies en handleidingen",
            "Voor de zelfstudies is een nieuwe kopie van het voorbeeldproject gemaakt.",
            "Voorbeeld van eigenschap instellen",
        ]
    );
}

/// A member's or a value's word (`field-word-`, `choice-`, a field's own `field-`) names one thing wherever the window
/// shows it, so the words that read alike in English read alike in Dutch: a field that means another thing has its
/// own English words, but for the English words of [`TWO_MEANINGS`].
#[test]
fn the_member_words_that_read_alike_in_english_read_alike_in_dutch() {
    /// English words with two meanings that Dutch words apart, each with the Dutch words it may take: "Output" is a
    /// PLC's output ("Uitgang") and what the program puts out, the Output tab ("Uitvoer"); "Manual" is what is done by
    /// hand ("Handmatig") and a part's manual, a kind of document ("Handleiding").
    const TWO_MEANINGS: [(&str, [&str; 2]); 2] = [
        ("Manual", ["Handleiding", "Handmatig"]),
        ("Output", ["Uitgang", "Uitvoer"]),
    ];
    fn words(locale: &str) -> std::collections::BTreeMap<String, String> {
        shipped_file(locale)
            .lines()
            .filter_map(|l| l.split_once(" = "))
            .filter(|(k, _)| {
                k.starts_with("field-word-")
                    || k.starts_with("choice-")
                    || (k.starts_with("field-") && !k.starts_with("field-help-"))
            })
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect()
    }
    let (en, nl) = (words("en-GB"), words("nl-NL"));
    let mut dutch: std::collections::BTreeMap<&str, std::collections::BTreeSet<&str>> = Default::default();
    for (key, english) in &en {
        if let Some(d) = nl.get(key) {
            dutch.entry(english.as_str()).or_default().insert(d.as_str());
        }
    }
    let two: Vec<_> = (dutch.into_iter())
        .filter(|(e, d)| {
            let may = TWO_MEANINGS
                .iter()
                .find(|(w, _)| w == e)
                .map_or(&[][..], |(_, m)| &m[..]);
            d.len() > 1 && !d.iter().all(|w| may.contains(w))
        })
        .collect();
    assert_eq!(two, Vec::new());
}
