// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The EW-CORE, EW-RDS, EW-NUM and EW-TERM rules of pages, texts, designations and terminals
//! (EW-CORE-021, -022, -025, -026, -061, -063, -071; EW-RDS-001, -002, -003, -007, -009, -010; EW-TERM-003,
//! -004), EW-CORE-008's `channel` half and EW-CORE-052's prevent mode. One positive and one negative
//! fixture per rule, the prevent rules refusing the candidate and only it, and the ID-permutation test.
//! EW-CORE-083 and -084 (the rule system) are tested in the engine's unit tests.

use crate::common;

use common::*;
use ew_checks::{Finding, Severity, prevent};
use ew_derive::Q;
use ew_schema::{AnyId, Kind};
use serde_json::{Value, json};

fn subjects(f: &[Finding]) -> Vec<String> {
    f.iter().map(|f| f.subject_english().clone()).collect()
}

// ---------------------------------------------------------------------------------------------------------
// Pages: EW-CORE-021, -022, -025, -026

const S1: u128 = 0x8000;
const PA: u128 = 0x8101;
const PB: u128 = 0x8102;

/// Section 1 (folios 100 to 199) with two pages of folios `a` and `b`.
fn folios_fx(a: u32, b: u32) -> Fx {
    let mut fx = Fx::new();
    fx.push(json!({
        "$k": "section", "id": us(S1), "number": 1, "folio_range": [100, 199], "title": {"en": "Section"},
    }));
    for (n, folio) in [(PA, a), (PB, b)] {
        fx.push(json!({
            "$k": "page", "id": us(n), "folio": {"number": folio, "section": us(S1)}, "kind": "multi_line",
            "structure": {}, "title": {"en": "page"}, "grid": {"num": 4_000_000, "den": 1},
        }));
    }
    fx
}

/// EW-CORE-021: a page whose folio lies outside its section's range is an error on that page; folios inside the
/// range are not reported.
#[test]
fn core021_reports_a_folio_outside_its_section() {
    let f = findings_of(&folios_fx(101, 250).build(), "EW-CORE-021");
    assert_eq!(
        texts(&f),
        [(
            "folio 250".to_owned(),
            "folio 250 is outside the folio range 100–199 of section 1. Renumber the page or move it to the section whose range contains 250."
                .to_owned()
        )]
    );
    assert_eq!(f[0].code, "101021");
    assert_eq!(f[0].severity, Severity::Error);
    assert_eq!(f[0].discriminator, "range");
    assert_eq!(targets(&f[0]), [(Kind::Section, uid(S1)), (Kind::Page, uid(PB))]);
    assert!(findings_of(&folios_fx(101, 199).build(), "EW-CORE-021").is_empty());
}

/// EW-CORE-022: two pages printing one folio are one error naming both; distinct folios are not reported.
#[test]
fn core022_reports_a_folio_printed_twice() {
    let f = findings_of(&folios_fx(101, 101).build(), "EW-CORE-022");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "101022");
    assert_eq!(f[0].severity, Severity::Error);
    assert_eq!(f[0].discriminator, "folio");
    assert_eq!(targets(&f[0]), [(Kind::Page, uid(PA)), (Kind::Page, uid(PB))]);
    assert!(
        f[0].message().starts_with("2 pages have folio 101"),
        "{}",
        f[0].message()
    );
    assert!(findings_of(&folios_fx(101, 102).build(), "EW-CORE-022").is_empty());
}

/// EW-CORE-022 prevent: renumbering a page onto another page's folio is refused; touching a page of a collision the
/// model already holds, without changing it, is not.
#[test]
fn core022_prevent_refuses_a_new_collision_only() {
    let before = folios_fx(101, 102).build();
    let after = folios_fx(101, 101).build();
    let key = (Kind::Page, uid(PB));
    let v = prevent(&Q::new(&before), &Q::new(&after), &[key]);
    assert_eq!(v.len(), 1, "{v:#?}");
    assert_eq!(v[0].rule, "EW-CORE-022");
    let v = prevent(&Q::new(&after), &Q::new(&after), &[key]);
    assert!(v.is_empty(), "{v:#?}");
    // A touch of another kind does not run the rule.
    let v = prevent(&Q::new(&before), &Q::new(&after), &[dev_key(0x1)]);
    assert!(v.iter().all(|f| f.rule != "EW-CORE-022"), "{v:#?}");
}

/// A strip `-X<counter>` with ID `n` and one terminal `n + 1`.
fn strip_with_terminal(fx: &mut Fx, n: u128, counter: u32) {
    fx.strip(n, counter);
    fx.push(json!({
        "$k": "device", "id": us(n + 1), "tag": {"letter": "X"}, "kind": "terminal",
        "terminal": {"strip": us(n), "seq": 1, "designation": "1"},
    }));
}

/// Two strips -X1 and -X2 and a terminal-diagram block whose manual selection is `manual`.
fn coverage_fx(manual: Value) -> Fx {
    let mut fx = folios_fx(101, 102);
    strip_with_terminal(&mut fx, 0x8200, 1);
    strip_with_terminal(&mut fx, 0x8300, 2);
    fx.form(0x8401);
    fx.push(json!({
        "$k": "report_block", "id": us(0x8400), "source": {"kind": "terminal_diagram"}, "manual": manual,
        "form": us(0x8401), "section": us(S1), "first_folio": 150,
    }));
    fx
}

/// EW-CORE-026: a strip a terminal-diagram block's selection leaves out is an info online and a warning in release;
/// a block over every strip leaves nothing out.
#[test]
fn core026_reports_a_strip_no_terminal_diagram_covers() {
    let fx = coverage_fx(json!({"include": [us(0x8200)]}));
    let f = findings_of(&fx.build(), "EW-CORE-026");
    assert_eq!(subjects(&f), ["-?X2"], "{f:#?}");
    assert_eq!(f[0].code, "101026");
    assert_eq!(f[0].severity, Severity::Info);
    assert_eq!(f[0].discriminator, "terminal_diagram");
    assert_eq!(targets(&f[0]), [(Kind::Device, uid(0x8300))]);
    let r = release_findings_of(&fx.build(), "EW-CORE-026");
    assert_eq!(r[0].severity, Severity::Warning);
    // An excluded strip is left out as well; a block without a selection covers every strip.
    let f = findings_of(
        &coverage_fx(json!({"exclude": [us(0x8200)]})).build(),
        "EW-CORE-026",
    );
    assert_eq!(subjects(&f), ["-?X1"], "{f:#?}");
    assert!(findings_of(&coverage_fx(json!({})).build(), "EW-CORE-026").is_empty());
}

/// EW-CORE-026: the cable overview covers every cable but those it excludes; a PLC overview covers the stations it
/// selects.
#[test]
fn core026_reports_a_cable_and_a_station_their_overviews_leave_out() {
    let mut fx = folios_fx(101, 102);
    fx.cable(0x8200, 1);
    fx.cable(0x8300, 2);
    fx.push(json!({"$k": "plc_config_project", "id": us(0x8600), "name": "PLC1", "profile": "siemens-tia-intl@2027.1"}));
    for (n, counter) in [(0x8610, 1), (0x8620, 2)] {
        fx.device(n, "A", Some(counter)).with(
            "plc_station",
            json!({"config_project": us(0x8600), "role": "cpu"}),
        );
    }
    fx.form(0x8401);
    for (n, kind, manual) in [
        (
            0x8400,
            "cable_overview_diagrams",
            json!({"exclude": [us(0x8300)]}),
        ),
        (0x8402, "plc_overview", json!({"include": [us(0x8610)]})),
    ] {
        fx.push(json!({
            "$k": "report_block", "id": us(n), "source": {"kind": kind}, "manual": manual,
            "form": us(0x8401), "section": us(S1), "first_folio": 150,
        }));
    }
    let f = findings_of(&fx.build(), "EW-CORE-026");
    let mut got: Vec<(String, &str)> = f
        .iter()
        .map(|f| (f.subject_english(), f.discriminator.as_str()))
        .collect();
    got.sort_unstable();
    assert_eq!(
        got,
        [
            ("-?A2".to_owned(), "plc_overview"),
            ("-W2".to_owned(), "cable_overview_diagrams")
        ],
        "{f:#?}"
    );
}

/// EW-CORE-025: a table of contents whose page count settles reports nothing (the unsettled case needs a form whose
/// rows per page are at most the number of TOC blocks; the derivation's own tests cover the fixpoint).
#[test]
fn core025_a_settled_toc_reports_nothing() {
    let mut fx = folios_fx(101, 102);
    fx.form(0x8501);
    fx.push(json!({
        "$k": "report_block", "id": us(0x8500), "source": {"kind": "toc"}, "form": us(0x8501),
        "section": us(S1), "first_folio": 150,
    }));
    let m = fx.build();
    assert!(findings_of(&m, "EW-CORE-025").is_empty());
    assert!(release_findings_of(&m, "EW-CORE-025").is_empty());
}

/// A report engine whose every block prints `pages` pages on whole folios from its first folio (`next_folio`).
struct WholeFolios {
    pages: u32,
}

impl ew_derive::ReportPagesProvider for WholeFolios {
    fn pages(
        &self,
        q: &Q,
        id: ew_ids::Id<ew_schema::ReportBlock>,
        _toc_pages: u32,
    ) -> Vec<ew_derive::GeneratedPage> {
        let Some(b) = q.report_blocks().get(id) else {
            return Vec::new();
        };
        let first = b.first_folio.unwrap_or(0);
        (0..self.pages)
            .map(|k| ew_derive::GeneratedPage {
                id: ew_ids::v5::report_page_id(id, k),
                block: id,
                index: k,
                section: b.section,
                number: first + k,
                label: (first + k).to_string(),
                title: ew_mltext::MlText::neutral("List"),
                rows: 0..0,
                group: None,
                form: b.form,
                note: None,
                printed: true,
            })
            .collect()
    }
}

/// EW-CORE-027: a list in section 1 (100 to 199) from folio 198 that grows to four whole folios prints 200 and 201
/// outside the range: one warning naming them, on the list and its section. Two pages fit and are not reported.
#[test]
fn core027_reports_a_list_that_grows_past_its_sections_range() {
    let mut fx = folios_fx(101, 102);
    fx.form(0x8501);
    fx.push(json!({
        "$k": "report_block", "id": us(0x8500), "source": {"kind": "device_list"}, "form": us(0x8501),
        "section": us(S1), "first_folio": 198,
    }));
    let m = fx.build();
    let found = |pages: u32| {
        let q = Q::new(&m).with_report_pages(std::sync::Arc::new(WholeFolios { pages }));
        let f: Vec<Finding> = ew_checks::run(&q, &ew_checks::FULL, ew_checks::CheckMode::Online)
            .findings
            .into_iter()
            .filter(|f| f.rule == "EW-CORE-027")
            .collect();
        assert_worded(&f);
        f
    };
    let f = found(4);
    assert_eq!(
        texts(&f),
        [(
            "folio 198".to_owned(),
            "the list on page 198 has 200, 201 outside the page range 100–199 of section 1. Widen the range of the section or start the list on an earlier page."
                .to_owned()
        )]
    );
    assert_eq!(f[0].severity, Severity::Warning);
    assert_eq!(f[0].discriminator, "range");
    assert_eq!(
        targets(&f[0]),
        [(Kind::Section, uid(S1)), (Kind::ReportBlock, uid(0x8500))]
    );
    assert!(found(2).is_empty(), "198 and 199 lie in the range");
}

/// A page of folio 101 of type `kind` on a frame whose cells print the given templates.
fn title_page_fx(kind: &str, cells: &[&str]) -> Fx {
    let mut fx = folios_fx(101, 102);
    fx.frame(0x8601, cells);
    let page = fx.rec_mut(&us(PA));
    page["kind"] = json!(kind);
    page["form"] = json!(us(0x8601));
    fx
}

/// EW-CORE-028: a title page names the fields of the project its frame prints that nobody filled in, once each in the
/// order of their cells: an info while drawing, a warning at a release. What the program fills or nobody types (the
/// supply, the logo) is not named, and no other page is judged.
#[test]
fn core028_reports_the_empty_cells_of_a_title_page_only() {
    let cells = [
        "{project.drawing_id}",
        "{project.object}",
        "{project.document_title}",
        "{project.supply}",
        "{project.logo}",
        "Rev. {project.drawing_id}",
        "{party.end_user.name}",
        "Fixed text",
    ];
    let m = title_page_fx("title_page", &cells).build();
    let f = findings_of(&m, "EW-CORE-028");
    assert_eq!(
        texts(&f),
        [(
            "folio 101".to_owned(),
            "title page 101 has empty cells: Drawing number, Name on the drawings, Subtitle, End user. Fill them in with Title block fields…"
                .to_owned()
        )]
    );
    assert_eq!(
        dutch(&m, "EW-CORE-028"),
        [
            "voorblad 101 heeft lege cellen: Tekeningnummer, Naam op de tekeningen, Ondertitel, Eindgebruiker. Vul ze in met Titelblokvelden…"
        ]
    );
    assert_eq!(f[0].severity, Severity::Info);
    let release: Vec<Severity> = (release_findings_of(&m, "EW-CORE-028").iter())
        .map(|f| f.severity)
        .collect();
    assert_eq!(release, [Severity::Warning]);
    assert_eq!(targets(&f[0]), [(Kind::Page, uid(PA))]);
    let other = title_page_fx("multi_line", &cells).build();
    assert!(findings_of(&other, "EW-CORE-028").is_empty(), "no title page");
    let own = title_page_fx("title_page", &["Fixed text", "{project.supply}"]).build();
    assert!(
        findings_of(&own, "EW-CORE-028").is_empty(),
        "nothing a person fills in"
    );
}

// ---------------------------------------------------------------------------------------------------------
// Texts and graphics: EW-CORE-061, -063, -071

/// The subject and message of EW-CORE-061 for a style of 0.94 mm named `name` (the name the Text styles page lists).
fn small_text(name: &str) -> (String, String) {
    (
        name.to_owned(),
        format!(
            "{name} is 0.94 mm high, too small to read on paper. Make it at least 1.20 mm in Text styles."
        ),
    )
}

/// Two functions on P1 (0x1001 and 0x1002) whose symbol has the text slots `slots`.
fn slots_fx(slots: Value) -> Fx {
    let mut fx = Fx::base();
    fx.with_symbol_slots(slots);
    fx.func(0x1001, P1);
    fx.func(0x1002, P1);
    fx
}

/// The CP-designation slots of both CPs, shown when `visible`.
fn cp_slots(visible: bool) -> Value {
    json!([
        {"kind": {"cp_designation": 0}, "pos": [-1_000_000, 0], "align": "middle_right", "visible": visible},
        {"kind": {"cp_designation": 1}, "pos": [-1_000_000, 1_000_000], "align": "middle_right", "visible": visible},
    ])
}

/// EW-CORE-061 (D-31, EF-12): only a text style the project prints with is reported; a project without drawn texts
/// (a new one, or one whose symbols carry no texts) reports none, though `cp.small` and `marker` are below the
/// minimum.
#[test]
fn core061_reports_nothing_without_drawn_texts() {
    assert!(findings_of(&Fx::new().build(), "EW-CORE-061").is_empty());
    assert!(findings_of(&Fx::base().build(), "EW-CORE-061").is_empty());
    let mut fx = Fx::base();
    fx.func(0x1001, P1);
    fx.func(0x1002, P1);
    fx.conn(0x3001, P1, cp(0x1001), cp(0x1002), &json!({}));
    assert!(findings_of(&fx.build(), "EW-CORE-061").is_empty());
    // Hidden CP-designation slots print nothing.
    assert!(findings_of(&slots_fx(cp_slots(false)).build(), "EW-CORE-061").is_empty());
}

/// EW-CORE-061: drawn CP labels (`cp.small`) give one finding for that style, however many labels there are, with no
/// target (FR-CHK-051); the other small style (`marker`) is not drawn and not reported.
#[test]
fn core061_reports_a_drawn_cp_label_style_once() {
    let f = findings_of(&slots_fx(cp_slots(true)).build(), "EW-CORE-061");
    assert_eq!(texts(&f), [small_text("Pin designation")]);
    assert_eq!(f[0].code, "104061");
    assert_eq!(f[0].severity, Severity::Warning);
    assert_eq!(f[0].discriminator, "cp.small");
    assert!(f[0].targets.is_empty());
    // A slot that names a larger style of the table prints with that style instead.
    let restyled = json!([
        {"kind": {"cp_designation": 0}, "pos": [0, 0], "align": "middle_right", "visible": true, "style": "pin"},
    ]);
    assert!(findings_of(&slots_fx(restyled).build(), "EW-CORE-061").is_empty());
}

/// EW-CORE-061 writes its millimetres with the project's decimal mark, in every language the message is read in: the
/// separator the project sets, else its print language's, else a point.
#[test]
fn core061_writes_the_decimal_mark_the_project_writes() {
    let message = |separator: Option<&str>, source: Option<&str>, lang: &str| {
        let mut fx = slots_fx(cp_slots(true));
        if let Some(s) = separator {
            fx.settings["formatting"]["decimal_separator"] = json!(s);
        }
        let model = source.map_or_else(|| fx.build(), |s| fx.build_in(s));
        let f = findings_of(&model, "EW-CORE-061");
        ew_checks::messages::render(&f[0], lang)
    };
    let comma = "Pin designation is 0,94 mm high, too small to read on paper. Make it at least 1,20 mm in Text styles.";
    assert_eq!(message(None, None, "en-GB"), small_text("Pin designation").1);
    assert_eq!(
        message(Some("point"), Some("nl-NL"), "en-GB"),
        small_text("Pin designation").1
    );
    assert_eq!(message(Some("comma"), None, "en-GB"), comma);
    assert_eq!(message(None, Some("nl-NL"), "en-GB"), comma);
    let dutch = message(None, None, "nl-NL");
    assert!(dutch.contains("0.94 mm") && dutch.contains("1.20 mm"), "{dutch}");
    let dutch = message(Some("comma"), None, "nl-NL");
    assert!(dutch.contains("0,94 mm") && dutch.contains("1,20 mm"), "{dutch}");
}

/// EW-CORE-061: a shown wire marker prints in `marker`; with the CP labels both small styles are reported, in the
/// table's order.
#[test]
fn core061_reports_a_shown_wire_marker() {
    let mut fx = slots_fx(cp_slots(true));
    fx.conn(
        0x3001,
        P1,
        cp(0x1001),
        cp(0x1002),
        &json!({"overrides": {"csa": "2.5", "colour": ["BK"], "show_marker": true}}),
    );
    let f = findings_of(&fx.build(), "EW-CORE-061");
    assert_eq!(
        texts(&f),
        [small_text("Pin designation"), small_text("Wire marker")]
    );
    // Every other style of the table is at or above the minimum.
    let small: Vec<&str> = ew_schema::BUILTIN_TEXT_STYLES
        .iter()
        .map(|(k, ..)| *k)
        .filter(|k| !["cp.small", "marker"].contains(k))
        .collect();
    assert!(small.iter().all(|k| f.iter().all(|x| x.discriminator != *k)));
}

/// A shown wire marker and the CP labels of [`core061_reports_a_shown_wire_marker`] under the project settings
/// `settings`.
fn marker_fx(settings: Value) -> Fx {
    let mut fx = slots_fx(cp_slots(true));
    fx.settings = settings;
    fx.conn(
        0x3001,
        P1,
        cp(0x1001),
        cp(0x1002),
        &json!({"overrides": {"csa": "2.5", "colour": ["BK"], "show_marker": true}}),
    );
    fx
}

/// EW-CORE-061 reads the project's effective text styles (ADR-0032 decision 5): the overrides of a new project
/// (`cp.small` and `marker` at 7 QET px, 1.32 mm cap height) silence it; an override that makes a used style small
/// is reported with its own height, and a size the effective table ignores (below 0.5 mm em) keeps the built-in row.
#[test]
fn core061_reads_the_project_text_styles() {
    let fresh = json!({"text_styles": {"cp.small": {"size": 1_852_083}, "marker": {"size": 1_852_083}}});
    assert!(findings_of(&marker_fx(fresh).build(), "EW-CORE-061").is_empty());
    // One of the two overridden: only the other is reported.
    let half = json!({"text_styles": {"marker": {"size": 1_852_083}}});
    let f = findings_of(&marker_fx(half).build(), "EW-CORE-061");
    assert_eq!(texts(&f), [small_text("Pin designation")]);
    // Set to 1.2 mm raises the style to the minimum and keeps the other entry.
    let fix = f[0].fix.as_ref().expect("a fix");
    assert_eq!(fix.command, "project.settings.set");
    assert_eq!(
        fix.params,
        json!({"member": "text_styles", "value": {"cp.small": {"size": 1_680_673}, "marker": {"size": 1_852_083}}})
    );
    // A tag style shrunk below the minimum: 1.5 mm em is a 1.07 mm cap height.
    let mut fx = slots_fx(json!([
        {"kind": "tag", "pos": [0, 0], "align": "middle_left", "visible": true},
    ]));
    fx.settings = json!({"text_styles": {"tag.main": {"size": 1_500_000}}});
    let f = findings_of(&fx.build(), "EW-CORE-061");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].subject_english(), "Device tag");
    assert!(f[0].message().contains("is 1.07 mm high"), "{}", f[0].message());
    // An out-of-range size in a file is ignored: the built-in 5 px row applies.
    let tiny = json!({"text_styles": {"cp.small": {"size": 100}, "marker": {"size": 100}}});
    let f = findings_of(&marker_fx(tiny).build(), "EW-CORE-061");
    assert_eq!(
        texts(&f),
        [small_text("Pin designation"), small_text("Wire marker")]
    );
}

/// A free text on P1 with the style `style` (none: the default).
fn text_fx(style: Option<&str>) -> Fx {
    let mut fx = Fx::base();
    let mut t = json!({"text": {"en": "Note"}, "at": [0, 0]});
    if let Some(s) = style {
        t["style"] = json!(s);
    }
    fx.push(json!({"$k": "page_item", "id": us(0x8600), "page": us(P1), "kind": {"free_text": t}}));
    fx
}

/// EW-CORE-063: a free text with a size outside the text-style table (an imported `qet.9`) is an info on its page;
/// a text of a table style or of the default style is not.
#[test]
fn core063_reports_a_text_outside_the_style_table() {
    let f = findings_of(&text_fx(Some("qet.9")).build(), "EW-CORE-063");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "104063");
    assert_eq!(f[0].severity, Severity::Info);
    assert_eq!(f[0].discriminator, "style");
    assert_eq!(targets(&f[0]), [(Kind::PageItem, uid(0x8600))]);
    assert!(f[0].message().contains("qet.9"), "{}", f[0].message());
    assert!(findings_of(&text_fx(Some("text.normal")).build(), "EW-CORE-063").is_empty());
    assert!(findings_of(&text_fx(None).build(), "EW-CORE-063").is_empty());
}

/// EW-CORE-063 and -061 read the project's effective table (ADR-0032): a free text naming a key the project extends
/// the table with (`note.big`) is styled; without the extension it is reported, as before.
#[test]
fn core063_accepts_a_project_extended_style() {
    assert_eq!(
        findings_of(&text_fx(Some("note.big")).build(), "EW-CORE-063").len(),
        1
    );
    let mut fx = text_fx(Some("note.big"));
    fx.settings = json!({"text_styles": {"note.big": {"size": 6_000_000}}});
    let model = fx.build();
    assert!(findings_of(&model, "EW-CORE-063").is_empty());
    // An extending style below the minimum is reported once it is used.
    let mut fx = text_fx(Some("note.tiny"));
    fx.settings = json!({"text_styles": {"note.tiny": {"size": 1_000_000}}});
    let f = findings_of(&fx.build(), "EW-CORE-061");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].subject_english(), "A text style of this project");
}

/// A line on P1 from the connection point of function 0x1001 (CP 0 at `(0, 0x1001 mm)`) to `b`, offset by `dy` nm.
fn line_fx(dy: i64) -> Fx {
    let mut fx = Fx::base();
    fx.func(0x1001, P1);
    let y = 0x1001_i64 * 1_000_000 + dy;
    fx.push(json!({
        "$k": "page_item", "id": us(0x8700), "page": us(P1),
        "kind": {"graphic": {"shape": {"line": {"a": [0, y], "b": [8_000_000, y]}}}},
    }));
    fx
}

/// EW-CORE-071: a graphic line that ends on a connection point is an info (it looks like a wire and is none); a
/// line that ends beside it is not.
#[test]
fn core071_reports_a_graphic_line_on_a_connection_point() {
    let f = findings_of(&line_fx(0).build(), "EW-CORE-071");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "104071");
    assert_eq!(f[0].severity, Severity::Info);
    assert!(targets(&f[0]).contains(&(Kind::PageItem, uid(0x8700))), "{f:#?}");
    assert!(f[0].fix.is_none());
    assert!(findings_of(&line_fx(1_000).build(), "EW-CORE-071").is_empty());
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-008 `channel` and EW-CORE-052 prevent

/// A device `-A1` (a PLC module when `module`) with channel 0.
fn channel_fx(module: bool) -> Fx {
    let mut fx = Fx::new();
    let dev = 0x500u128;
    let mut d = json!({"$k": "device", "id": us(dev), "tag": {"letter": "A", "counter": 1}});
    if module {
        d["plc_module"] = json!({});
    }
    fx.push(d);
    let channel: AnyId = ew_ids::v5::plc_channel_id(uid(dev), 0);
    fx.push(
        json!({"$k": "channel", "id": channel.to_string(), "module": us(dev), "number": 0, "kind": "di"}),
    );
    fx
}

/// A channel whose module device is no PLC module is EW-CORE-008 `channel` in release mode; a module's
/// channel is not.
#[test]
fn core008_reports_a_channel_of_a_device_that_is_no_module() {
    let f = release_findings_of(&channel_fx(false).build(), "EW-CORE-008");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].discriminator, "channel");
    assert_eq!(f[0].severity, Severity::Error);
    // The device is drawn on no page, so its designation keeps the open page number.
    assert_eq!(f[0].subject_english(), "-?A1:0");
    assert_eq!(
        f[0].message(),
        "channel -?A1:0 belongs to -?A1, which is not a PLC module. Delete the channel or make -?A1 a module again."
    );
    assert_eq!(f[0].targets.len(), 2);
    assert!(release_findings_of(&channel_fx(true).build(), "EW-CORE-008").is_empty());
}

/// Interruption points named `L-1`: a source per entry of `sources`.
fn ips_fx(sources: &[u128]) -> Fx {
    let mut fx = Fx::base();
    for n in sources {
        fx.ip(*n, P1, "L-1", "source");
    }
    fx.ip(0x3009, P2, "L-1", "target");
    fx
}

/// EW-CORE-052 refuses a second source point of a name; touching the points of an ambiguity the model
/// already holds, without a change, is not refused, and a touch of an ordinary device does not run the rule.
#[test]
fn core052_prevent_refuses_a_new_ambiguous_group_only() {
    let before = ips_fx(&[0x3001]).build();
    let after = ips_fx(&[0x3001, 0x3002]).build();
    let key = (Kind::Function, uid(0x3002));
    let v = prevent(&Q::new(&before), &Q::new(&after), &[key]);
    assert_eq!(v.len(), 1, "{v:#?}");
    assert_eq!(v[0].rule, "EW-CORE-052");
    let v = prevent(&Q::new(&after), &Q::new(&after), &[key]);
    assert!(v.is_empty(), "{v:#?}");
    let v = prevent(&Q::new(&before), &Q::new(&after), &[dev_key(0x1)]);
    assert!(v.is_empty(), "{v:#?}");
}

// ---------------------------------------------------------------------------------------------------------
// Designations: EW-RDS-001, -002, -003, -007, -009, -010

/// A drawn device `-1<letter>1` (ID 0x101) in the location `code` (none: no location).
fn designation_fx(letter: &str, code: Option<&str>) -> Fx {
    let mut fx = Fx::base();
    fx.drawn_device(0x101, letter, Some(1), P1);
    if let Some(c) = code {
        fx.push(json!({"$k": "structure_node", "id": us(0x900), "aspect": "location", "code": c}));
        fx.rec_mut(&us(0x101))["structure"] = json!({"location": us(0x900)});
    }
    fx
}

/// EW-RDS-001: a designation that does not parse (a lower-case letter code) is an error on the device; a
/// designation that parses is not.
#[test]
fn rds001_reports_a_designation_that_does_not_parse() {
    let f = findings_of(&designation_fx("k", None).build(), "EW-RDS-001");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "017001");
    assert_eq!(f[0].severity, Severity::Error);
    assert_eq!(f[0].discriminator, "parse");
    assert_eq!(targets(&f[0]), [(Kind::Device, uid(0x101))]);
    assert!(
        f[0].message().contains("is not a valid IEC 81346 designation"),
        "{}",
        f[0].message()
    );
    assert!(findings_of(&designation_fx("K", Some("A1")).build(), "EW-RDS-001").is_empty());
    // A structure code with separators parses as the project's known code it is.
    assert!(findings_of(&designation_fx("K", Some("J-E-206")).build(), "EW-RDS-001").is_empty());
}

/// EW-RDS-002: a structure code with separator characters is an info on its node; a plain code is not.
#[test]
fn rds002_reports_a_separator_in_a_structure_code() {
    let f = findings_of(&designation_fx("K", Some("J-E-206")).build(), "EW-RDS-002");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "017002");
    assert_eq!(f[0].severity, Severity::Info);
    assert_eq!(f[0].subject_english(), "+J-E-206");
    assert_eq!(targets(&f[0]), [(Kind::StructureNode, uid(0x900))]);
    assert!(findings_of(&designation_fx("K", Some("JE206")).build(), "EW-RDS-002").is_empty());
}

/// A device `-<letter>1` (ID 0x111, beside the page P2's 0x101) whose main function's definition has the category
/// `category`.
fn letter_fx(letter: &str, category: &str) -> Fx {
    let mut fx = Fx::base();
    fx.fndef_with(
        0x520,
        0x521,
        &[(0, "1", Value::Null), (1, "2", Value::Null)],
        &json!([]),
        &json!({"category": [category, "Generic", "Plain"]}),
    );
    fx.device(0x111, letter, Some(1));
    fx.push(json!({"$k": "function", "id": us(0x1101), "device": us(0x111), "def": us(0x520)}));
    fx.push(json!({
        "$k": "representation", "id": us(0x11101), "functions": [us(0x1101)], "page": us(P1),
        "symbol": us(0x521), "pos": [0, 0],
    }));
    fx
}

/// EW-RDS-003 (EF-18): a letter code that does not match the main function's category is a warning naming the
/// identifier set's letter; a matching letter, or a generic assembly definition, is not reported.
#[test]
fn rds003_reports_a_letter_against_the_function_category() {
    let f = findings_of(&letter_fx("T", "SensingTemperature").build(), "EW-RDS-003");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "017003");
    assert_eq!(f[0].severity, Severity::Warning);
    assert_eq!(f[0].discriminator, "letter");
    assert!(
        f[0].message().contains(
            "the letter T does not match the kind of device. The identifier set EN81346-2:2009 suggests B"
        ),
        "{}",
        f[0].message()
    );
    assert!(findings_of(&letter_fx("B", "SensingTemperature").build(), "EW-RDS-003").is_empty());
    assert!(findings_of(&letter_fx("U", "Assembly").build(), "EW-RDS-003").is_empty());
    // A name typed on the device is judged by its own letter: "B1" is right whatever letter it was numbered by, "T1"
    // is not.
    let named = |letter: &str, name: &str| {
        let mut fx = letter_fx(letter, "SensingTemperature");
        fx.rec_mut(&us(0x111))["tag"]["frozen"] = json!({"text": name});
        findings_of(&fx.build(), "EW-RDS-003").len()
    };
    assert_eq!(
        (named("T", "101B1"), named("B", "101T1"), named("T", "1")),
        (0, 1, 1)
    );
    // A dash in a name typed on the device parts no levels: only what follows its last is read, so a scheme of a
    // person's own (`P-101`) is judged by the letter code.
    assert_eq!(
        ["P-101", "PB-3", "MCB-12", "LS-201"].map(|name| named("B", name)),
        [0; 4]
    );
    // A name that starts with more letters than a letter code has is a word: nothing is said of it, whatever letter it
    // was numbered by. One of three letters is a code.
    assert_eq!(
        (named("B", "PUMP1"), named("T", "101PUMP"), named("B", "TXA1")),
        (0, 0, 1)
    );
}

/// EW-RDS-003 judges a device by its part's category where the part has one, as the device browser files and letters
/// it: a contactor's main function is its coil, of category Relay, but the part is SwitchingPower, letter Q. A contactor
/// placed from its coil or a contact takes the relay's K, which is accepted too.
#[test]
fn rds003_reads_the_parts_category_before_the_functions() {
    let contactor = |letter: &str| {
        let mut fx = letter_fx(letter, "Relay");
        fx.part(
            0x7100,
            "EW-GEN-CON-1",
            &json!({"category": ["SwitchingPower", "Contactor", "3P"]}),
        );
        fx.with_parts(0x111, &[0x7100]);
        fx.build()
    };
    assert!(findings_of(&contactor("Q"), "EW-RDS-003").is_empty());
    assert!(findings_of(&contactor("K"), "EW-RDS-003").is_empty());
    let f = findings_of(&contactor("F"), "EW-RDS-003");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(f[0].message().contains("suggests Q"), "{}", f[0].message());
}

/// EW-RDS-007: a letter code with I or O is a warning; an ordinary letter code is not.
#[test]
fn rds007_reports_reserved_letters() {
    let f = findings_of(&designation_fx("KO", None).build(), "EW-RDS-007");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "017007");
    assert_eq!(f[0].severity, Severity::Warning);
    assert_eq!(f[0].discriminator, "reserved");
    assert!(
        f[0].message().contains("O is not used in letter codes"),
        "{}",
        f[0].message()
    );
    assert!(findings_of(&designation_fx("KF", None).build(), "EW-RDS-007").is_empty());
}

/// EW-RDS-009: a letter code with a Cyrillic look-alike of a Latin letter is an error; Latin letters are not
/// reported.
#[test]
fn rds009_reports_a_confusable_character() {
    let f = findings_of(&designation_fx("\u{041A}", None).build(), "EW-RDS-009");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "017009");
    assert_eq!(f[0].severity, Severity::Error);
    assert_eq!(targets(&f[0]), [(Kind::Device, uid(0x101))]);
    assert!(findings_of(&designation_fx("K", None).build(), "EW-RDS-009").is_empty());
    // By the Unicode skeleton: a Cyrillic letter, a Greek one, a full-width one and an en dash, each named with the
    // text it looks like; a Cyrillic word that cannot pass for Latin text is no finding.
    for (text, want) in [
        ("\u{0420}", "U+0420 (looks like P)"),
        ("K\u{039C}", "U+039C (looks like M)"),
        ("\u{FF21}", "U+FF21 (looks like A)"),
        ("K\u{2013}", "U+2013 (looks like -)"),
    ] {
        let f = findings_of(&designation_fx(text, None).build(), "EW-RDS-009");
        assert!(
            f.len() == 1 && f[0].message().contains(want),
            "{text}: {want} in {f:#?}"
        );
    }
    assert!(findings_of(&designation_fx("Пускатель", None).build(), "EW-RDS-009").is_empty());
}

/// EW-RDS-009 prevent: renaming a letter code to a look-alike is refused; touching a device whose look-alike the
/// model already holds, without a change, is not.
#[test]
fn rds009_prevent_refuses_a_new_confusable_only() {
    let before = designation_fx("K", None).build();
    let after = designation_fx("\u{041A}", None).build();
    let v = prevent(&Q::new(&before), &Q::new(&after), &[dev_key(0x101)]);
    assert_eq!(v.len(), 1, "{v:#?}");
    assert_eq!(v[0].rule, "EW-RDS-009");
    let v = prevent(&Q::new(&after), &Q::new(&after), &[dev_key(0x101)]);
    assert!(v.is_empty(), "{v:#?}");
}

/// Two location nodes with the codes `a` and `b`.
fn variants_fx(a: &str, b: &str) -> Fx {
    let mut fx = Fx::new();
    fx.push(json!({"$k": "structure_node", "id": us(0x901), "aspect": "location", "code": a}));
    fx.push(json!({"$k": "structure_node", "id": us(0x902), "aspect": "location", "code": b}));
    fx
}

/// EW-RDS-010: two codes of one aspect that differ only in separators and case are one warning naming both;
/// distinct codes are not.
#[test]
fn rds010_reports_spelling_variants_of_a_structure_code() {
    let f = findings_of(&variants_fx("J-E-2416", "je2416").build(), "EW-RDS-010");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "017010");
    assert_eq!(f[0].severity, Severity::Warning);
    assert_eq!(f[0].discriminator, "spelling");
    assert_eq!(
        targets(&f[0]),
        [
            (Kind::StructureNode, uid(0x901)),
            (Kind::StructureNode, uid(0x902))
        ]
    );
    assert!(findings_of(&variants_fx("J-E-2416", "J-E-206").build(), "EW-RDS-010").is_empty());
}

// ---------------------------------------------------------------------------------------------------------
// Terminals: EW-TERM-003, -004

pub(crate) const STRIP: u128 = 0x10;
const FNDEF_TERM: u128 = 0x530;
const SYM_TERM: u128 = 0x531;

/// Strip -X1 with terminals `0x200 + seq` (seq 1 to `count`), each with a terminal function `0x1200 + seq` (CP 0
/// on side 1, CP 1 on side 2) drawn on P1; terminal 1 is spare when `spare`.
fn strip_fx(count: u32, spare: bool) -> Fx {
    let mut fx = Fx::base();
    fx.fndef_with(
        FNDEF_TERM,
        SYM_TERM,
        &[
            (0, "1", json!({"side": "side1"})),
            (1, "2", json!({"side": "side2"})),
        ],
        &json!([]),
        &json!({}),
    );
    fx.strip(STRIP, 1);
    for seq in 1..=count {
        let t = 0x200 + u128::from(seq);
        let mut d = json!({
            "$k": "device", "id": us(t), "tag": {"letter": "X"}, "kind": "terminal",
            "terminal": {"strip": us(STRIP), "seq": seq, "designation": seq.to_string()},
        });
        if spare && seq == 1 {
            d["state"] = json!("spare");
        }
        fx.push(d);
        let f = 0x1200 + u128::from(seq);
        fx.push(json!({"$k": "function", "id": us(f), "device": us(t), "def": us(FNDEF_TERM)}));
        fx.push(json!({
            "$k": "representation", "id": us(f + 0x10_000), "functions": [us(f)], "page": us(P1),
            "symbol": us(SYM_TERM), "pos": [i64::from(seq) * 8_000_000, 0],
        }));
    }
    fx
}

/// The spare terminal 1 of [`strip_fx`] wired on CP `idx` to function 0x1001.
pub(crate) fn spare_fx(idx: u16) -> Fx {
    let mut fx = strip_fx(2, true);
    fx.func(0x1001, P1);
    fx.conn(0x2001, P1, Ep::Cp(0x1201, idx), cp(0x1001), &Value::Null);
    fx
}

/// EW-TERM-003: a spare terminal wired on its field side (side 2 by default) is a warning; wired on side 1 it is not.
#[test]
fn term003_reports_a_spare_terminal_wired_on_its_field_side() {
    let f = findings_of(&spare_fx(1).build(), "EW-TERM-003");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "001003");
    assert_eq!(f[0].severity, Severity::Warning);
    assert_eq!(f[0].discriminator, "field-side");
    assert_eq!(targets(&f[0]), [(Kind::Device, uid(0x201))]);
    assert!(findings_of(&spare_fx(0).build(), "EW-TERM-003").is_empty());
}

/// Strip -X1 with three terminals and bridges of group 1 between the pairs `pairs` (by seq) on shaft `shaft`.
fn bridges_fx(pairs: &[(u32, u32, u8)]) -> Fx {
    groups_fx(
        3,
        &pairs.iter().map(|(a, b, s)| (*a, *b, *s, 1)).collect::<Vec<_>>(),
    )
}

/// Strip -X1 with `n` terminals and the bridges `bridges`, each (seq, seq, shaft, group).
fn groups_fx(n: u32, bridges: &[(u32, u32, u8, u16)]) -> Fx {
    let mut fx = strip_fx(n, false);
    for (i, (a, b, shaft, group)) in bridges.iter().enumerate() {
        fx.push(json!({
            "$k": "connection", "id": us(0x2100 + i as u128),
            "a": {"cp": [us(0x1200 + u128::from(*a)), 0]}, "b": {"cp": [us(0x1200 + u128::from(*b)), 0]},
            "kind": {"bridge": {"kind": "plug_in", "group": group, "shaft": shaft}},
        }));
    }
    fx
}

/// EW-TERM-004: a bridge over terminals 1 and 3 passes 2 and is valid (doc 08 §6.5), as a group over 1, 2 and 3 is;
/// two groups that reach over each other on one shaft are an error naming both; a group on two shafts is one.
#[test]
fn term004_reports_an_invalid_bridge_group() {
    assert!(findings_of(&bridges_fx(&[(1, 3, 1)]).build(), "EW-TERM-004").is_empty());
    assert!(findings_of(&bridges_fx(&[(1, 2, 1), (2, 3, 1)]).build(), "EW-TERM-004").is_empty());
    let f = findings_of(
        &groups_fx(4, &[(1, 3, 1, 1), (2, 4, 1, 2)]).build(),
        "EW-TERM-004",
    );
    assert_eq!(f.len(), 2, "one finding each: {f:#?}");
    assert_eq!(f[0].code, "001004");
    assert_eq!(f[0].severity, Severity::Error);
    assert_eq!(f[0].discriminator, "group-1");
    assert_eq!(targets(&f[0]), [(Kind::Connection, uid(0x2100))]);
    assert!(
        f[0].message()
            .starts_with("bridge group 1 of -1X1 is invalid: it overlaps bridge group 2"),
        "{}",
        f[0].message()
    );
    // The same two groups on a shaft each are valid.
    assert!(
        findings_of(
            &groups_fx(4, &[(1, 3, 1, 1), (2, 4, 2, 2)]).build(),
            "EW-TERM-004"
        )
        .is_empty()
    );
    let f = findings_of(&bridges_fx(&[(1, 2, 1), (2, 3, 2)]).build(), "EW-TERM-004");
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(
        f[0].message().contains("it runs over 2 shafts"),
        "{}",
        f[0].message()
    );
}

/// EW-TERM-004 prevent: a bridge that puts a group on a second shaft is refused; touching a group the model already
/// holds broken, without a change, is not.
#[test]
fn term004_prevent_refuses_a_new_invalid_group_only() {
    let before = bridges_fx(&[(1, 2, 1)]).build();
    let after = bridges_fx(&[(1, 2, 1), (2, 3, 2)]).build();
    let key = (Kind::Connection, uid(0x2101));
    let v = prevent(&Q::new(&before), &Q::new(&after), &[key]);
    assert_eq!(v.len(), 1, "{v:#?}");
    assert_eq!(v[0].rule, "EW-TERM-004");
    let v = prevent(&Q::new(&after), &Q::new(&after), &[key]);
    assert!(v.is_empty(), "{v:#?}");
}

// ---------------------------------------------------------------------------------------------------------
// ID permutation

/// One permutation case: the rule, its fixture and the ID pairs to swap.
type Case = (&'static str, Fx, Vec<(u128, u128)>);

/// The ID-permutation test of every part-4 rule: swapping record IDs (pages, strips, terminals, connections,
/// structure nodes, page items) changes no printed finding and no report order.
#[test]
fn findings_do_not_follow_record_ids() {
    let mut two_texts = text_fx(Some("qet.9"));
    two_texts.push(json!({"$k": "page_item", "id": us(0x8601), "page": us(P1),
        "kind": {"free_text": {"text": {"en": "Other"}, "at": [0, 4_000_000], "style": "qet.7"}}}));
    let cases: Vec<Case> = vec![
        ("EW-CORE-021", folios_fx(250, 260), vec![(PA, PB)]),
        ("EW-CORE-022", folios_fx(101, 101), vec![(PA, PB)]),
        (
            "EW-CORE-026",
            coverage_fx(json!({"include": [us(0x8200)]})),
            vec![(0x8200, 0x8300), (0x8201, 0x8301)],
        ),
        ("EW-CORE-061", slots_fx(cp_slots(true)), vec![(0x1001, 0x1002)]),
        ("EW-CORE-063", two_texts, vec![(0x8600, 0x8601)]),
        ("EW-CORE-071", line_fx(0), vec![(0x8700, 0x1001)]),
        ("EW-CORE-008", channel_fx(false), vec![]),
        (
            "EW-RDS-002",
            variants_fx("J-E-2416", "J-E-206"),
            vec![(0x901, 0x902)],
        ),
        (
            "EW-RDS-010",
            variants_fx("J-E-2416", "je2416"),
            vec![(0x901, 0x902)],
        ),
        ("EW-TERM-003", spare_fx(1), vec![(0x201, 0x202)]),
        (
            "EW-TERM-004",
            bridges_fx(&[(1, 2, 1), (2, 3, 2)]),
            vec![(0x1201, 0x1203), (0x201, 0x203)],
        ),
    ];
    for (rule, fx, pairs) in cases {
        let base = printed(&fx.build());
        assert!(base.iter().any(|l| l.starts_with(rule)), "{rule}: {base:#?}");
        assert_eq!(printed(&permuted(&fx, &pairs)), base, "{rule}");
    }
}
