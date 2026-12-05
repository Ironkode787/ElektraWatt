// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The rule pages of the book (`reference/rules/`), from the rule catalogue snapshot of `ew-checks`, and the check of
//! the hand-written rule notes beside them.

use super::*;

/// The rule catalogue snapshot: a mirror of the JSON that `crates/ew-checks/tests/it/catalogue.rs` writes (the licence
/// boundary keeps the real types out). Every struct denies unknown fields, so a new catalogue field fails docs-gen
/// until it is mirrored here.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalogue {
    rules: Vec<Rule>,
    schemes: Vec<SchemeInfo>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SchemeInfo {
    name: String,
    purpose: String,
    lenient: bool,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    id: String,
    code: String,
    pack: String,
    title: String,
    kind: String,
    modes: Vec<String>,
    severity: String,
    release_severity: Option<String>,
    scope: String,
    supersedes: Vec<String>,
    release: String,
    waivable: bool,
    schemes: Vec<RuleScheme>,
    /// Whether the rule's open findings are open items: `null` when not.
    #[serde(default)]
    open_item: Option<OpenItem>,
    /// The rule's page reference, `reference/rules/<id in lower case>` (FR-CHK-015).
    docs: String,
    /// The en-GB `.hint` of the rule's Fluent message.
    hint: String,
}

/// The `open_item` member of a catalogue rule.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenItem {
    category: String,
    discriminator: Option<String>,
}

impl OpenItem {
    /// The rule page's "Open item" cell for `item`: the category, with the discriminator when only some findings are.
    fn cell(item: Option<&OpenItem>) -> String {
        match item {
            None => "no".to_owned(),
            Some(OpenItem {
                category,
                discriminator: None,
            }) => cell(category),
            Some(OpenItem {
                category,
                discriminator: Some(d),
            }) => format!("{} (findings with discriminator `{d}` only)", cell(category)),
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleScheme {
    name: String,
    online: bool,
    release: bool,
}

/// The rule catalogue snapshot; a field the mirror does not know is refused.
fn parse_catalogue(text: &str) -> Result<Catalogue> {
    serde_json::from_str(text).with_context(|| format!("parsing {CATALOGUE}"))
}

/// The rule pages: per pack an index page, per rule a page of its own, nested below its pack in
/// `SUMMARY.md`, and the rule reference's index. Returns the `SUMMARY.md` entries and the problems of the rule
/// notes (T1 to T4).
pub(super) fn rule_pages(
    root: &Path,
    files: &mut BTreeMap<String, String>,
) -> Result<(SummaryItems, Vec<String>)> {
    let text = read_lf(&root.join(CATALOGUE))?.with_context(|| format!("{CATALOGUE} is missing"))?;
    let catalogue = parse_catalogue(&text)?;
    let notes = read_notes(root)?;
    let problems = notes_problems(&catalogue.rules, &notes);
    let mut packs: BTreeMap<&str, Vec<&Rule>> = BTreeMap::new();
    for rule in &catalogue.rules {
        packs.entry(rule.pack.as_str()).or_default().push(rule);
    }
    let mut items = SummaryItems::new();
    let mut rows = String::new();
    for (pack, rules) in &packs {
        let page = pack_page_path(pack);
        let file = page
            .strip_prefix(&format!("{RULES_DIR}/"))
            .unwrap_or(&page)
            .to_owned();
        files.insert(page.clone(), pack_page(pack, rules));
        items.push(((*pack).to_owned(), page, 0));
        for r in rules {
            let rule_page = rule_page_path(&r.id);
            if r.docs.as_str() != rule_page.trim_end_matches(".md") {
                bail!(
                    "{CATALOGUE}: {}: docs \"{}\" names no page docs-gen writes ({})",
                    r.id,
                    r.docs,
                    rule_page.trim_end_matches(".md")
                );
            }
            let note = notes.get(&rule_file(&r.id)).map(String::as_str).unwrap_or("");
            files.insert(rule_page.clone(), rule_page_text(r, note));
            items.push((r.id.clone(), rule_page, 1));
        }
        let _ = writeln!(
            rows,
            "| [`{pack}`]({file}) | {} | {} |",
            rules.len(),
            rules
                .iter()
                .map(|r| format!("[`{}`]({})", r.id, rule_file(&r.id)))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    let schemes: Vec<String> = catalogue
        .schemes
        .iter()
        .map(|s| {
            format!(
                "| `{}` | {} | {} |",
                s.name,
                cell(&s.purpose),
                if s.lenient { "yes" } else { "no" }
            )
        })
        .collect();
    let mut page = String::new();
    let _ = write!(
        page,
        "# Rule reference\n\n{}\n\n\
         A rule checks one property of a project and reports findings with the rule's ID, for example `EW-TERM-002`. \
         Rules are grouped in packs; a check scheme selects the rules a run executes. This reference lists the {} \
         shipped rules of the rule registry, one page per rule and an index page per pack, with the rule notes \
         [`{RULE_NOTES}`]({}). The rule catalogue of the design is \
         [doc 15 §4]({}).\n\n\
         A rule's page says what the rule checks and why, the standard it rests on by number and clause, an \
         example, how to fix a finding and whether a finding can be waived. F1 on a finding \
         in the Messages pane opens the page of its rule.\n\n\
         ## Packs\n\n| Pack | Rules | IDs |\n|---|---|---|\n{rows}\n\
         ## Schemes\n\n| Scheme | Purpose | Lenient |\n|---|---|---|\n{}\n",
        header("the rule registry and the rule notes"),
        catalogue.rules.len(),
        repo_tree_link(RULE_NOTES),
        repo_link("docs/design/15-rule-catalogue.md", Some("4-rule-catalogue")),
        schemes.join("\n"),
    );
    files.insert(format!("{RULES_DIR}/index.md"), page);
    Ok((items, problems))
}

/// The file name of a rule's page, as a link from a page of [`RULES_DIR`]: `ew-core-033.md`.
fn rule_file(id: &str) -> String {
    format!("{}.md", id.to_lowercase())
}

/// The index page of one rule pack: its rules, each linking its page.
fn pack_page(pack: &str, rules: &[&Rule]) -> String {
    let mut out = format!("# Rule pack {pack}\n\n{}\n\n", header("the rule registry"));
    let _ = write!(out, "{} rule(s) in this pack.", rules.len());
    if let Some((_, title, anchor)) = PACK_SECTIONS.iter().find(|(p, _, _)| p == &pack) {
        let _ = write!(
            out,
            " The catalogue entry of the pack is [doc 15 §{title}]({}).",
            repo_link("docs/design/15-rule-catalogue.md", Some(anchor)),
        );
    }
    out.push_str(
        "\n\n| ID | Title | Kind | Severity | Release severity | Modes | Scope |\n|---|---|---|---|---|---|---|\n",
    );
    for r in rules {
        let _ = writeln!(
            out,
            "| [`{}`]({}) | {} | {} | {} | {} | {} | {} |",
            r.id,
            rule_file(&r.id),
            cell(&r.title),
            r.kind,
            r.severity,
            r.release_severity.as_deref().unwrap_or("same"),
            r.modes.join(", "),
            r.scope,
        );
    }
    out
}

/// The page of one rule: the title; what it checks, why and the standard, from the rule's notes; the
/// notes' example; how to fix (the hint, then the notes); waiving (from
/// `waivable`, then the notes); then the rule's data.
fn rule_page_text(r: &Rule, notes: &str) -> String {
    let section = |heading: &str| {
        notes_section(notes, heading)
            .map(|(_, body)| body)
            .unwrap_or_default()
    };
    let supersedes: Vec<String> = r.supersedes.iter().map(|s| format!("`{s}`")).collect();
    let running = |online: bool| -> String {
        let names: Vec<String> = r
            .schemes
            .iter()
            .filter(|s| if online { s.online } else { s.release })
            .map(|s| format!("`{}`", s.name))
            .collect();
        if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(", ")
        }
    };
    format!(
        "# {id} {title}\n\n{header}\n\n\
         Pack [{pack}]({pack_file}).\n\n\
         ## What it checks\n\n{checks}\n\n\
         ## Why\n\n{why}\n\n\
         ## Standard\n\n{standard}\n\n\
         ## Example\n\n{example}\n\n\
         ## How to fix\n\n{hint}{fix}\n\n\
         ## Waiving\n\n{waivable}\n\n{waiving}\n\n\
         ## Rule data\n\n\
         | Item | Value |\n|---|---|\n\
         | ID | `{id}` |\n\
         | Code | `{code}` |\n\
         | Pack | `{pack}` |\n\
         | Kind | {kind} |\n\
         | Severity | {severity} |\n\
         | Release severity | {release_severity} |\n\
         | Modes | {modes} |\n\
         | Scope | {scope} |\n\
         | Waivable | {waivable_cell} |\n\
         | Pack content | {release} |\n\
         | Supersedes | {supersedes} |\n\
         | Open item | {open_item} |\n\
         | Runs in schemes, online mode | {online} |\n\
         | Runs in schemes, release mode | {release_mode} |\n",
        id = r.id,
        title = clean(&r.title),
        header = header(&format!(
            "the rule registry and {RULE_NOTES}/{}",
            rule_file(&r.id)
        )),
        pack = r.pack,
        pack_file = rule_file(&r.pack),
        checks = section("What it checks"),
        why = section("Why"),
        standard = section("Standard"),
        example = section("Example"),
        // An integrity rule has no hint: its finding carries the reader's own text.
        hint = if r.hint.is_empty() {
            String::new()
        } else {
            format!("{}\n\n", clean(&r.hint))
        },
        fix = section("How to fix"),
        waivable = if r.waivable {
            "This rule's findings can be waived."
        } else {
            "This rule's findings cannot be waived."
        },
        waiving = section("Waiving"),
        code = r.code,
        kind = r.kind,
        severity = r.severity,
        release_severity = r.release_severity.as_deref().unwrap_or("same as severity"),
        // An integrity rule runs when the project is opened (doc 15 §4.2's mode n), which no mode word names.
        modes = if r.kind == "integrity" {
            ["on open"]
                .into_iter()
                .chain(r.modes.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            r.modes.join(", ")
        },
        scope = r.scope,
        waivable_cell = if r.waivable { "yes" } else { "no" },
        release = r.release,
        supersedes = if supersedes.is_empty() {
            "none".to_owned()
        } else {
            supersedes.join(", ")
        },
        open_item = OpenItem::cell(r.open_item.as_ref()),
        online = running(true),
        release_mode = running(false),
    )
}

// ---------------------------------------------------------------------------------------------------------------
// The rule notes

/// The hand-written notes of the shipped rules, one file per rule ID (CC-BY-4.0, outside the book's source).
const RULE_NOTES: &str = "docs/book/rule-notes";
/// The headings of a rule's notes, in this order, each with a non-empty section.
const NOTES_HEADINGS: [&str; 6] = [
    "What it checks",
    "Why",
    "Standard",
    "Example",
    "How to fix",
    "Waiving",
];
/// The one line of **Standard** for a rule that rests on no standard.
const NO_STANDARD: &str = "No standard: a project-hygiene rule.";

/// The notes files of [`RULE_NOTES`], by file name.
fn read_notes(root: &Path) -> Result<BTreeMap<String, String>> {
    let mut notes = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(root.join(RULE_NOTES)) else {
        return Ok(notes);
    };
    for entry in entries {
        let entry = entry.with_context(|| format!("reading {RULE_NOTES}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let text = read_lf(&entry.path())?.unwrap_or_default();
        notes.insert(name, text);
    }
    Ok(notes)
}

/// The section of `heading` (`## <heading>`) in a notes text: the line number of its heading (from 1) and its
/// body, trimmed; `None` when the heading is missing.
fn notes_section(text: &str, heading: &str) -> Option<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.trim_end() == format!("## {heading}"))?;
    let body: Vec<&str> = lines[at + 1..]
        .iter()
        .take_while(|l| !l.starts_with("## "))
        .copied()
        .collect();
    Some((at + 1, body.join("\n").trim().to_owned()))
}

/// The problems of the rule notes (T1 to T4): a shipped rule without notes, a heading missing, empty or out of
/// order, a notes file for no shipped rule, and a line that quotes or cites a standard outside the form.
fn notes_problems(rules: &[Rule], notes: &BTreeMap<String, String>) -> Vec<String> {
    let mut problems = Vec::new();
    let files: BTreeSet<String> = rules.iter().map(|r| rule_file(&r.id)).collect();
    for file in &files {
        let Some(text) = notes.get(file) else {
            problems.push(format!(
                "{RULE_NOTES}/{file} is missing: every shipped rule needs its notes (NFR-DOC-02)"
            ));
            continue;
        };
        let mut after = 0;
        for heading in NOTES_HEADINGS {
            match notes_section(text, heading) {
                Some((line, body)) if line > after && !body.is_empty() => after = line,
                _ => problems.push(format!(
                    "{RULE_NOTES}/{file}: the section \"## {heading}\" is missing or empty"
                )),
            }
        }
        let standard = notes_section(text, "Standard").map_or(0, |(line, _)| line);
        let mut in_standard = false;
        for (i, line) in text.lines().enumerate() {
            if line.starts_with("## ") {
                in_standard = i + 1 == standard;
                continue;
            }
            let quoted = line.trim_start().starts_with('>');
            if quoted || (in_standard && !line.trim().is_empty() && !is_citation(line)) {
                problems.push(format!(
                    "{RULE_NOTES}/{file}:{}: cite a standard by number and clause only, as \"<body> \
                     <number>[:<year>], <clause>\" (NFR-COMP-05)",
                    i + 1
                ));
            }
        }
    }
    for name in notes.keys().filter(|n| !files.contains(*n)) {
        problems.push(format!("{RULE_NOTES}/{name} names no shipped rule"));
    }
    problems
}

/// Whether a line of **Standard** is a citation of the form, `<body> <number>[:<year>], <clause>` with an optional
/// note in brackets and an optional list marker, or [`NO_STANDARD`]: the body is upper-case words (`IEC`,
/// `ISO/IEC`, `EN`), the number digits and hyphens, the year four digits, and the clause a clause number, or `Annex`,
/// `Table` or `Figure` and its number, several joined by `and`; no quotation marks.
fn is_citation(line: &str) -> bool {
    let line = line.trim();
    let line = line.strip_prefix("- ").unwrap_or(line);
    if line == NO_STANDARD {
        return true;
    }
    if line.contains(['"', '“', '”', '„', '«', '»']) {
        return false;
    }
    let line = match line
        .strip_suffix(')')
        .and_then(|l| l.rfind(" (").map(|at| &l[..at]))
    {
        Some(head) => head,
        None => line,
    };
    let Some((head, clause)) = line.split_once(", ") else {
        return false;
    };
    let mut words: Vec<&str> = head.split(' ').collect();
    let Some(number) = words.pop() else {
        return false;
    };
    let (number, year) = number.split_once(':').unwrap_or((number, ""));
    let body_ok = !words.is_empty()
        && words
            .iter()
            .all(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_uppercase() || c == '/'));
    let number_ok = number.starts_with(|c: char| c.is_ascii_digit())
        && number.chars().all(|c| c.is_ascii_digit() || c == '-');
    let year_ok = year.is_empty() || (year.len() == 4 && year.chars().all(|c| c.is_ascii_digit()));
    let clause_number = |s: &str| {
        s.starts_with(|c: char| c.is_ascii_alphanumeric())
            && s.chars().any(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
            && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
    };
    let clause_ok = clause.split(" and ").all(|part| {
        let words: Vec<&str> = part.split(' ').collect();
        match words.as_slice() {
            [n] => clause_number(n) && n.starts_with(|c: char| c.is_ascii_digit()),
            [kind, n] => ["Annex", "Table", "Figure"].contains(kind) && clause_number(n),
            _ => false,
        }
    });
    body_ok && number_ok && year_ok && clause_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule_fixture() -> Rule {
        Rule {
            id: "EW-TERM-002".into(),
            code: "001002".into(),
            pack: "EW-TERM".into(),
            title: "Duplicate designation".into(),
            kind: "conflict".into(),
            modes: vec!["online".into(), "prevent".into()],
            severity: "error".into(),
            release_severity: None,
            scope: "strip".into(),
            supersedes: vec![],
            release: "MVP".into(),
            waivable: true,
            schemes: vec![
                RuleScheme {
                    name: "drafting".into(),
                    online: true,
                    release: false,
                },
                RuleScheme {
                    name: "full".into(),
                    online: true,
                    release: true,
                },
            ],
            open_item: None,
            docs: "reference/rules/ew-term-002".into(),
            hint: "Renumber the strip.".into(),
        }
    }

    /// A complete notes text, its Standard section `standard`.
    fn notes_fixture(standard: &str) -> String {
        format!(
            "## What it checks\n\nTwo terminals.\n\n## Why\n\nWiring.\n\n## Standard\n\n{standard}\n\n## Example\n\n\
             Give two terminals one designation.\n\n## How to fix\n\nRenumber.\n\n## Waiving\n\nRarely.\n"
        )
    }

    /// A pack's index page links each rule's page; a rule's page holds the sections in order, the
    /// example, the hint, the waiving sentence and the rule's data.
    #[test]
    fn a_rule_page_has_the_sections_in_order_and_the_pack_page_links_it() {
        let rule = rule_fixture();
        let page = pack_page("EW-TERM", &[&rule]);
        assert!(
            page.contains("| [`EW-TERM-002`](ew-term-002.md) | Duplicate designation | conflict | error |"),
            "{page}"
        );
        assert!(page.contains("#44-ew-term-and-ew-pot"), "{page}");
        let notes = notes_fixture("- IEC 60204-1:2016, 13.2.2 (unverified)");
        let page = rule_page_text(&rule, &notes);
        let headings: Vec<&str> = page.lines().filter(|l| l.starts_with('#')).collect();
        assert_eq!(
            headings,
            [
                "# EW-TERM-002 Duplicate designation",
                "## What it checks",
                "## Why",
                "## Standard",
                "## Example",
                "## How to fix",
                "## Waiving",
                "## Rule data",
            ]
        );
        assert!(
            page.contains(
                "## Example\n\nGive two terminals one designation.\n\n## How to fix\n\nRenumber the strip.\n\n\
                 Renumber.\n\n## Waiving\n\nThis rule's findings can be waived.\n\nRarely.\n\n"
            ),
            "{page}"
        );
        assert!(
            page.contains("## Standard\n\n- IEC 60204-1:2016, 13.2.2 (unverified)\n\n"),
            "{page}"
        );
        assert!(
            page.contains("| Runs in schemes, online mode | `drafting`, `full` |"),
            "{page}"
        );
        assert!(
            page.contains("| Runs in schemes, release mode | `full` |"),
            "{page}"
        );
        let integrity = Rule {
            waivable: false,
            ..rule.clone()
        };
        let page = rule_page_text(&integrity, &notes);
        assert!(
            page.contains("## Waiving\n\nThis rule's findings cannot be waived.\n\nRarely."),
            "{page}"
        );
        // An integrity rule of opening a project: no hint, and its modes start with the open.
        let on_open = Rule {
            kind: "integrity".into(),
            modes: vec!["release".into()],
            hint: String::new(),
            ..integrity.clone()
        };
        let page = rule_page_text(&on_open, &notes);
        assert!(
            page.contains("## How to fix\n\nRenumber.\n\n## Waiving"),
            "{page}"
        );
        assert!(page.contains("| Modes | on open, release |"), "{page}");
        let bus = Rule {
            open_item: Some(OpenItem {
                category: "TBD value".into(),
                discriminator: Some("address".into()),
            }),
            ..rule.clone()
        };
        assert!(
            rule_page_text(&bus, &notes)
                .contains("| Open item | TBD value (findings with discriminator `address` only) |")
        );
    }

    /// T1 to T4 on fixture notes, each text whole.
    #[test]
    fn the_rule_notes_are_checked_for_presence_sections_and_citations() {
        let rules = [
            rule_fixture(),
            Rule {
                id: "EW-TERM-001".into(),
                docs: "reference/rules/ew-term-001".into(),
                ..rule_fixture()
            },
        ];
        let good = notes_fixture("- IEC 60204-1:2016, 13.2.2\n- IEC 60445:2021, 6.2.2 and Table 1");
        let notes: BTreeMap<String, String> = [("ew-term-002.md".to_owned(), good.clone())].into();
        assert_eq!(
            notes_problems(&rules, &notes),
            [
                "docs/book/rule-notes/ew-term-001.md is missing: every shipped rule needs its notes (NFR-DOC-02)"
            ]
        );
        let no_why = good.replace("## Why\n\nWiring.\n\n", "");
        let empty_fix = good.replace("Renumber.\n", "");
        let notes: BTreeMap<String, String> = [
            ("ew-term-001.md".to_owned(), no_why),
            ("ew-term-002.md".to_owned(), empty_fix),
            ("ew-term-099.md".to_owned(), good.clone()),
            ("readme.txt".to_owned(), String::new()),
        ]
        .into();
        assert_eq!(
            notes_problems(&rules, &notes),
            [
                "docs/book/rule-notes/ew-term-001.md: the section \"## Why\" is missing or empty",
                "docs/book/rule-notes/ew-term-002.md: the section \"## How to fix\" is missing or empty",
                "docs/book/rule-notes/ew-term-099.md names no shipped rule",
                "docs/book/rule-notes/readme.txt names no shipped rule",
            ]
        );
        let t4 = |line: usize| {
            format!(
                "docs/book/rule-notes/ew-term-002.md:{line}: cite a standard by number and clause only, as \"<body> \
                 <number>[:<year>], <clause>\" (NFR-COMP-05)"
            )
        };
        for standard in [
            "- IEC 60204-1:2016",
            "- IEC 60204-1:2016, \"protective bonding shall be provided\"",
            "- The standard asks for bonding.",
            "- iec 60204-1, 8.2",
        ] {
            let notes: BTreeMap<String, String> = [
                ("ew-term-002.md".to_owned(), notes_fixture(standard)),
                ("ew-term-001.md".to_owned(), good.clone()),
            ]
            .into();
            assert_eq!(notes_problems(&rules, &notes), [t4(11)], "{standard}");
        }
        let quoted = good.replace("Wiring.", "> Every terminal shall be marked.");
        let notes: BTreeMap<String, String> = [
            ("ew-term-002.md".to_owned(), quoted),
            ("ew-term-001.md".to_owned(), good.clone()),
        ]
        .into();
        assert_eq!(notes_problems(&rules, &notes), [t4(7)]);
        for line in [
            NO_STANDARD,
            "- ISO/IEC 81346-2:2019, Table 2",
            "IEC 60364-5-54, 543.3.1 (unverified)",
            "- IEC 60204-1:2016, Annex A",
        ] {
            assert!(is_citation(line), "{line}");
        }
    }

    /// A catalogue field the mirror structs do not know fails docs-gen, at every level.
    #[test]
    fn an_unknown_catalogue_field_is_refused() {
        let refusal = |text: &str| format!("{:#}", parse_catalogue(text).err().expect("refused"));
        assert_eq!(
            refusal(r#"{"rules": [], "schemes": [], "notes": 1}"#),
            "parsing target/reference/rules.json: unknown field `notes`, expected `rules` or `schemes` at \
             line 1 column 36"
        );
        assert_eq!(
            refusal(
                r#"{"rules": [], "schemes": [{"name": "a", "purpose": "b", "lenient": false, "colour": "red"}]}"#
            ),
            "parsing target/reference/rules.json: unknown field `colour`, expected one of `name`, `purpose`, \
             `lenient` at line 1 column 82"
        );
    }
}
