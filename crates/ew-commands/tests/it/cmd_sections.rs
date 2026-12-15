// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `section.reorder` and the order of the sections' numbers and ranges (doc 03 §6): a section moved takes the place it
//! comes to, with its pages, their labels and its lists at the same distance from its first folio.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{
    CreatePage, CreateReportBlock, CreateSection, KindName, ReorderSections, SetFields,
};
use ew_commands::{CmdError, DynCommand, Engine, Receipt};
use ew_ids::Id;
use ew_model::fixture::*;
use ew_schema::{ContinuationPolicy, EmptyPolicy, Page, ReportBlock, ReportKind, ReportSource, Section};

fn bulk(e: &mut Engine, cmd: &dyn DynCommand) -> Result<Receipt, CmdError> {
    let p = e.preview(cmd)?;
    e.commit(p)
}

/// A section made by `section.create`, with a divider.
fn section(e: &mut Engine, number: u16, (from, to): (u32, u32), title: &str) -> Id<Section> {
    made(
        e.execute(&CreateSection {
            number,
            folio_range: (from, to),
            title: ew_mltext::MlText::neutral(title),
            divider: true,
            structure: Default::default(),
        })
        .expect("the section"),
    )
}

fn page(e: &mut Engine, section: Id<Section>, number: u32, label: Option<&str>) -> Id<Page> {
    let mut cmd = CreatePage::at(Some(section), number);
    cmd.label = label.map(ident);
    made(e.execute(&cmd).expect("the page"))
}

/// A parts list of `section` at `first`.
fn list(e: &mut Engine, section: Id<Section>, first: u32) -> Id<ReportBlock> {
    made(
        bulk(
            e,
            &CreateReportBlock {
                source: ReportSource::Kind(ReportKind::Toc),
                form: FORM,
                section: Some(section),
                first_folio: Some(first),
                title: Default::default(),
                manual: Default::default(),
                sort: vec![],
                group: None,
                continuation: ContinuationPolicy::default(),
                empty: EmptyPolicy::default(),
                embedded: None,
                columns: Vec::new(),
                form_copies: Vec::new(),
                layout_page: None,
            },
        )
        .expect("the list"),
    )
}

fn reorder(sections: &[Id<Section>], before: Option<Id<Section>>) -> ReorderSections {
    ReorderSections {
        sections: sections.to_vec(),
        before,
    }
}

/// A section's number and range.
fn place(e: &Engine, s: Id<Section>) -> (u16, (u32, u32)) {
    let s = row(e, s);
    (s.number, s.folio_range)
}

/// A page's printed folio.
fn folio(e: &Engine, p: Id<Page>) -> String {
    let p = row(e, p);
    p.folio
        .label
        .as_ref()
        .map_or_else(|| p.folio.number.to_string(), |l| l.as_str().to_owned())
}

/// Two neighbours swap their numbers and ranges; every page keeps its distance from its section's first folio, a
/// sub-page's label follows its page, and a list's first folio moves by the same distance. The notices name the sections
/// first, then the pages; one undo restores everything.
#[test]
fn neighbours_swap_places_with_their_pages_labels_and_lists() {
    let mut e = engine(mini_model());
    let pneumatics = section(&mut e, 2, (200, 299), "Pneumatics");
    let p201 = page(&mut e, pneumatics, 201, None);
    let p2011 = page(&mut e, pneumatics, 201, Some("201.1"));
    let p250 = page(&mut e, pneumatics, 250, None);
    let parts = list(&mut e, pneumatics, 260);
    let before = lines(e.model());
    let r = bulk(&mut e, &reorder(&[pneumatics], Some(SEC1))).expect("the move");
    assert_eq!(place(&e, pneumatics), (1, (100, 199)));
    assert_eq!(place(&e, SEC1), (2, (200, 299)));
    assert_eq!(
        [p201, p2011, p250, PAGE_101, PAGE_102].map(|p| folio(&e, p)),
        ["101", "101.1", "150", "201", "202"]
    );
    assert_eq!(row(&e, parts).first_folio, Some(160));
    let notices: Vec<String> = r.outcome.notices.iter().map(ew_l10n::Text::english).collect();
    assert_eq!(
        notices[..2],
        [
            "Section 2 “Pneumatics” → 1 (100–199)",
            "Section 1 “Wiring Definition” → 2 (200–299)"
        ]
    );
    assert!(notices.contains(&"201.1 → 101.1".to_owned()), "{notices:?}");
    e.undo(&ew_commands::Origin::Gui).expect("undo");
    assert_eq!(lines(e.model()), before);
}

/// Across a gap of numbers (1, 2, 6) a section moved before another takes that one's place, and the sections it passes
/// shift by one place: a section a person made himself, "Safety" as 6, before 2 takes 2 (200–299), and 2 takes 6.
#[test]
fn a_section_takes_the_place_it_comes_to_across_a_gap_of_numbers() {
    let mut e = engine(mini_model());
    let pneumatics = section(&mut e, 2, (200, 299), "Pneumatics");
    let safety = section(&mut e, 6, (600, 699), "Safety");
    let p610 = page(&mut e, safety, 610, None);
    bulk(&mut e, &reorder(&[safety], Some(pneumatics))).expect("the move");
    assert_eq!(place(&e, SEC1), (1, (100, 199)), "a place it does not pass stays");
    assert_eq!(place(&e, safety), (2, (200, 299)));
    assert_eq!(place(&e, pneumatics), (6, (600, 699)));
    assert_eq!(folio(&e, p610), "210");
    // To the end: the first section goes after the last.
    bulk(&mut e, &reorder(&[SEC1], None)).expect("to the end");
    assert_eq!([SEC1, safety, pneumatics].map(|s| place(&e, s).0), [6, 1, 2]);
}

/// A section whose page would fall past the end of the range it comes to is refused in words, nothing changed; so is a
/// list's first folio; and an order that does not change.
#[test]
fn a_page_past_the_new_range_refuses_the_move() {
    let mut e = engine(mini_model());
    let supply = section(&mut e, 2, (200, 249), "Supply");
    let control = section(&mut e, 3, (300, 399), "Control");
    page(&mut e, control, 380, None);
    let before = lines(e.model());
    assert_eq!(
        reason(bulk(&mut e, &reorder(&[control], Some(supply)))),
        "Section “Control” cannot take the range 200–249: its page 380 is 80 folios after its first, and that range \
         holds 50. Renumber its pages first (Page ▸ Renumber pages…)."
    );
    assert_eq!(lines(e.model()), before);
    let lists = section(&mut e, 4, (400, 409), "Lists");
    let short = section(&mut e, 5, (500, 504), "Short");
    list(&mut e, lists, 408);
    let before_lists = lines(e.model());
    assert!(
        reason(bulk(&mut e, &reorder(&[short], Some(lists))))
            .contains("its page 408 is 8 folios after its first"),
        "a list's first folio is the section's"
    );
    assert_eq!(lines(e.model()), before_lists);
    assert!(matches!(
        bulk(&mut e, &reorder(&[supply], Some(control))),
        Err(CmdError::InvalidParams { .. })
    ));
    assert_eq!(lines(e.model()), before_lists);
}

/// A section that holds a page below its range (a project saved by 0.4.0) does not move: the page has no distance from
/// the range's first folio to keep, and a number it took would be another section's. Refused in rule 4's words (doc 03
/// §6): the move's advice is to renumber the pages first. Nothing changed.
#[test]
fn a_section_with_a_page_below_its_range_does_not_move() {
    let mut e = engine(below_range_model());
    let before = lines(e.model());
    assert_eq!(
        reason(bulk(&mut e, &reorder(&[SEC2_BELOW], Some(SEC1)))),
        "Section “Control” cannot take the range 100–199: its page 150 lies before its range's first folio 200. \
         Renumber its pages first (Page ▸ Renumber pages…)."
    );
    assert_eq!(lines(e.model()), before);
}

/// `section.create` and `fields.set` of a section's range refuse a range that stands out of the sections' number order,
/// naming the section it does not clear and where the range may go.
#[test]
fn a_range_out_of_the_number_order_is_refused() {
    let mut e = engine(mini_model());
    let pneumatics = section(&mut e, 2, (200, 299), "Pneumatics");
    let create = |number, from, to| CreateSection {
        number,
        folio_range: (from, to),
        title: Default::default(),
        divider: false,
        structure: Default::default(),
    };
    assert_eq!(
        reason(e.execute(&create(5, 10, 20))),
        "section 5's folio range 10-20 lies before the range of section 2 (200-299), which comes before it; ranges \
         stand in the sections' order: choose a range after 299, or move the section in Pages"
    );
    let lists = made::<Section>(e.execute(&create(9, 900, 999)).expect("in order"));
    let set = |s: Id<Section>, range: serde_json::Value| -> SetFields {
        set_fields(KindName::Section, s.cast(), "folio_range", range)
    };
    let before = lines(e.model());
    assert_eq!(
        reason(e.execute(&set(pneumatics, serde_json::json!([1000, 1010])))),
        "section 2's folio range 1000-1010 lies after the range of section 9 (900-999), which comes after it; ranges \
         stand in the sections' order: choose a range before 900, or move the section in Pages"
    );
    assert_eq!(lines(e.model()), before);
    e.execute(&set(lists, serde_json::json!([300, 999])))
        .expect("a wider range in its place");
}
