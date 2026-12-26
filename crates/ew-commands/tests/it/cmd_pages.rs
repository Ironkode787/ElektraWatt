// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `page.create`, `page.delete`, `page.renumber`, `page.reorder`, `structure.create_node`, `section.create` and
//! `report_block.create`.
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{
    CreatePage, CreateReportBlock, CreateSection, CreateStructureNode, DeletePages, KindName, PageScope,
    RenumberPages, ReorderPages, SetFields,
};
use ew_commands::{CmdError, DynCommand, Engine, Receipt};
use ew_ids::Id;
use ew_model::Entity;
use ew_model::fixture::*;
use ew_rds::Aspect;
use ew_schema::{
    Connection, ContinuationPolicy, Device, EmptyPolicy, Function, Open, Page, ReportBlock, ReportKind,
    ReportSource, Representation, Section, StructureNode,
};

fn has<T: Entity<Marker = T>>(e: &Engine, id: Id<T>) -> bool {
    e.model().table::<T>().get(&id).is_some()
}

fn folio_of(e: &Engine, id: Id<Page>) -> (Option<Id<Section>>, u32, Option<String>) {
    let p = e.model().table::<Page>().get(&id).expect("page").clone();
    (
        p.folio.section,
        p.folio.number,
        p.folio.label.as_ref().map(|l| l.as_str().to_owned()),
    )
}

fn bulk(e: &mut Engine, cmd: &dyn DynCommand) -> Result<Receipt, CmdError> {
    let p = e.preview(cmd)?;
    e.commit(p)
}

fn delete(pages: &[Id<Page>], delete_devices: bool) -> DeletePages {
    DeletePages {
        pages: pages.to_vec(),
        delete_devices,
    }
}

fn renumber(scope: PageScope, start: u32, step: u32, keep_gaps: bool) -> RenumberPages {
    RenumberPages {
        scope,
        start,
        step,
        keep_gaps,
    }
}

fn node(aspect: Aspect, code: &str, parent: Option<Id<StructureNode>>) -> CreateStructureNode {
    CreateStructureNode {
        aspect,
        code: ident(code),
        parent,
        aliases: vec![],
        description: Default::default(),
    }
}

fn block(first_folio: Option<u32>) -> CreateReportBlock {
    CreateReportBlock {
        source: ReportSource::Kind(ReportKind::Toc),
        form: FORM,
        section: Some(SEC1),
        first_folio,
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
    }
}

// ---------------------------------------------------------------------------------------------------------
// page.create

#[test]
fn create_page_with_an_explicit_folio() {
    let mut e = engine(mini_model());
    let mut cmd = CreatePage::at(Some(SEC1), 110);
    cmd.title = ew_mltext::MlText::neutral("New");
    let r = e.execute(&cmd).unwrap();
    let id: Id<Page> = typed(r.outcome.primary.unwrap());
    assert_eq!(folio_of(&e, id), (Some(SEC1), 110, None));
    let p = e.model().table::<Page>().get(&id).unwrap().clone();
    assert_eq!(p.title, ew_mltext::MlText::neutral("New"));
}

#[test]
fn create_page_rejections() {
    let mut e = engine(mini_model());
    let mut none = CreatePage::at(Some(SEC1), 0);
    none.number = None;
    assert!(reason(e.execute(&none)).contains("specify a folio"));
    let mut report = CreatePage::at(Some(SEC1), 120);
    report.kind = ew_schema::PageType::Report;
    assert!(reason(e.execute(&report)).contains("report"));
    assert!(reason(e.execute(&CreatePage::at(Some(SEC1), 101))).contains("already has folio 101"));
}

/// The section made for a page that a command makes where no section is for its kind (doc 06 §2.3, "Where a made
/// page goes"): made in the same step, the page in it, the notice naming it; one Undo takes both. Beside a `section` it
/// is refused.
#[test]
fn create_page_makes_its_section_in_the_same_step() {
    let mut e = engine(mini_model());
    let made = CreateSection {
        number: 7,
        folio_range: (700, 799),
        title: ew_mltext::MlText::neutral("Graphic"),
        divider: false,
        structure: Default::default(),
    };
    let mut cmd = CreatePage::at(None, 700);
    cmd.new_section = Some(made.clone());
    let r = e.execute(&cmd).unwrap();
    let id: Id<Page> = typed(r.outcome.primary.unwrap());
    let section = folio_of(&e, id).0.expect("the page stands in a section");
    let s = e.model().table::<Section>().get(&section).unwrap().clone();
    assert_eq!((s.number, s.folio_range), (7, (700, 799)));
    let keys: Vec<&str> = r.outcome.notices.iter().map(|n| n.key()).collect();
    assert_eq!(keys, ["notice-section-made"]);
    e.undo(&ew_commands::Origin::Gui).unwrap();
    assert!(!has(&e, section), "one undo step");
    assert!(!has(&e, id));
    let mut both = CreatePage::at(Some(SEC1), 150);
    both.new_section = Some(made);
    assert!(reason(e.execute(&both)).contains("new_section"));
}

/// `rep.move_to_new_page` without a title takes the title of the page the symbols come from (a page made for what
/// moves off a page continues it), and its folio number stands in the section whose range holds it.
#[test]
fn a_new_page_for_moved_symbols_takes_its_page_s_title_and_the_section_of_its_number() {
    let mut e = engine(mini_model());
    // Every symbol of page 101, so that no wire ends behind.
    let reps: Vec<Id<Representation>> = e
        .model()
        .table::<Representation>()
        .iter()
        .filter(|(_, r)| r.page == PAGE_101)
        .map(|(id, _)| *id)
        .collect();
    let cmd = ew_commands::commands::MoveRepsToNewPage {
        reps,
        title: Default::default(),
        number: Some(150),
        items: Vec::new(),
        new_section: None,
        keep: None,
    };
    let r = e.execute(&cmd).unwrap();
    let id: Id<Page> = typed(r.outcome.primary.unwrap());
    let title = |id: Id<Page>| e.model().table::<Page>().get(&id).unwrap().title.clone();
    assert_eq!(title(id), title(PAGE_101));
    assert_eq!(folio_of(&e, id), (Some(SEC1), 150, None));
}

fn labelled(section: Option<Id<Section>>, number: u32, label: &str) -> CreatePage {
    let mut c = CreatePage::at(section, number);
    c.label = Some(ident(label));
    c
}

/// FR-PAG-012, FR-CHK-038: an explicit folio outside the section's range is refused with the range; a
/// page in no section has no range.
#[test]
fn create_page_refuses_a_folio_outside_the_section_range() {
    let mut e = engine(mini_model());
    assert_eq!(
        reason(e.execute(&CreatePage::at(Some(SEC1), 210))),
        "folio 210 is outside the folio range 100 to 199 of section 1. Choose a folio in the range."
    );
    assert!(
        reason(e.execute(&CreatePage::at(Some(SEC1), 99)))
            .contains("outside the folio range 100 to 199 of section 1")
    );
    e.execute(&CreatePage::at(Some(SEC1), 199))
        .expect("the range's last folio");
    e.execute(&CreatePage::at(None, 5000))
        .expect("no section, no range");
}

/// FR-PAG-009: the first folio of a section with a divider prints the divider; a sub-page of it does not.
#[test]
fn create_page_refuses_the_divider_folio() {
    let mut e = engine(mini_model());
    let sec2: Id<Section> = typed(
        e.execute(&section_cmd(2, 200, 299))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    assert_eq!(
        reason(e.execute(&CreatePage::at(Some(sec2), 200))),
        "folio 200 is the divider page of section 2. Choose another folio."
    );
    e.execute(&labelled(Some(sec2), 200, "200.1"))
        .expect("a sub-page after the divider");
    e.execute(&CreatePage::at(Some(sec2), 201))
        .expect("the next folio");
}

/// FR-REP-041: a folio a report block of the section generates is refused: the first folio, and with
/// sub-page continuation its sub-pages; with next-folio continuation the first folio only; a block of another
/// section and an embedded block refuse nothing.
#[test]
fn create_page_refuses_a_folio_a_report_block_generates() {
    let mut e = engine(mini_model());
    bulk(&mut e, &block(Some(190))).expect("a sub-page block at 190");
    let mut next = block(Some(180));
    next.continuation = ContinuationPolicy::NextFolio;
    bulk(&mut e, &next).expect("a next-folio block at 180");
    assert_eq!(
        reason(e.execute(&CreatePage::at(Some(SEC1), 190))),
        "folio 190 is used by a page of the report block at folio 190. Choose another folio."
    );
    assert_eq!(
        reason(e.execute(&labelled(Some(SEC1), 190, "190.2"))),
        "folio 190.2 is used by a page of the report block at folio 190. Choose another folio."
    );
    e.execute(&labelled(Some(SEC1), 190, "190a"))
        .expect("190a is not a continuation");
    assert!(reason(e.execute(&CreatePage::at(Some(SEC1), 180))).contains("report block at folio 180"));
    e.execute(&labelled(Some(SEC1), 180, "180.1"))
        .expect("a next-folio block has no sub-pages");
    e.execute(&CreatePage::at(None, 190))
        .expect("a block of another section");
}

/// When several refusals apply to one folio, the first of the order range, divider, report
/// block, duplicate is the one the reason names.
#[test]
fn create_page_names_the_first_of_several_refusals() {
    // A report block of section 2 whose first folio is the divider's: no command makes it, so the project is
    // loaded with it, as a file may hold it.
    let (p, mut records, _) = mini_project_parts();
    let sec2: Id<Section> = id(0xf200);
    let mut divided = section(sec2, 2, 200, 299, "Terminals");
    divided.divider = true;
    records.push(ew_schema::Record::Section(divided));
    let mut on_divider = report_block(id(0xf201), 200);
    on_divider.section = Some(sec2);
    records.push(ew_schema::Record::ReportBlock(on_divider));
    let mut e = engine(ew_model::Model::from_records(p, records, library()).expect("a loadable project"));
    // Range before divider: number 300 is outside 200 to 299, and its label prints the divider's folio "200".
    assert_eq!(
        reason(e.execute(&labelled(Some(sec2), 300, "200"))),
        "folio 200 is outside the folio range 200 to 299 of section 2. Choose a folio in the range."
    );
    // Divider before report block: folio 200 is the divider page and the page the block at 200 generates.
    assert_eq!(
        reason(e.execute(&CreatePage::at(Some(sec2), 200))),
        "folio 200 is the divider page of section 2. Choose another folio."
    );
    // Report block before duplicate: no command makes a page that prints "190" beside a block at 190,
    // so the project is loaded with both, as a file may hold them.
    let (p, mut records, _) = mini_project_parts();
    let mut printed = ew_schema::Record::Page(page(id(0xf190), Some(SEC1), 191, "Prints 190"));
    if let ew_schema::Record::Page(pg) = &mut printed {
        pg.folio.label = Some(ident("190"));
    }
    records.push(printed);
    records.push(ew_schema::Record::ReportBlock(report_block(id(0xf191), 190)));
    let mut both = engine(ew_model::Model::from_records(p, records, library()).expect("a loadable project"));
    assert_eq!(
        reason(both.execute(&CreatePage::at(Some(SEC1), 190))),
        "folio 190 is used by a page of the report block at folio 190. Choose another folio."
    );
    // The duplicate alone, last in the order.
    assert_eq!(
        reason(e.execute(&CreatePage::at(Some(SEC1), 101))),
        "page 101 Power Supply 1 - Main Current already has folio 101. Choose a free folio."
    );
}

/// FR-PAG-012: two pages of a section may not print the same folio, whatever their numbers; the refusal names the page
/// that has it, by its folio and title.
#[test]
fn create_page_refuses_a_printed_folio_another_page_prints() {
    let mut e = engine(mini_model());
    assert_eq!(
        reason(e.execute(&labelled(Some(SEC1), 102, "101"))),
        "page 101 Power Supply 1 - Main Current already has folio 101. Choose a free folio."
    );
    e.execute(&labelled(Some(SEC1), 101, "101.1")).unwrap();
    assert!(reason(e.execute(&labelled(Some(SEC1), 101, "101.1"))).contains("already has folio 101.1"));
}

// ---------------------------------------------------------------------------------------------------------
// page.delete

#[test]
fn delete_page_cascades_and_keeps_devices() {
    let mut e = engine(mini_model());
    bulk(&mut e, &delete(&[PAGE_101], false)).unwrap();
    assert!(!has(&e, PAGE_101));
    assert!(has(&e, PAGE_102));
    assert!(!has::<Representation>(&e, REP_101F1));
    assert!(!has::<Representation>(&e, REP_IP_101));
    assert!(
        !has::<Function>(&e, FN_IP_101),
        "an IP function goes with its representation"
    );
    assert!(!has::<Connection>(&e, CON_W11A));
    assert!(has::<Function>(&e, FN_101F1), "the function stays, unplaced");
    assert!(has::<Device>(&e, DEV_101F1));
    assert!(has::<Device>(&e, DEV_102G1));
}

#[test]
fn delete_page_with_devices_removes_the_unplaced_ones() {
    let mut e = engine(mini_model());
    bulk(&mut e, &delete(&[PAGE_101], true)).unwrap();
    assert!(!has::<Device>(&e, DEV_101F1));
    assert!(!has::<Function>(&e, FN_101F1));
    assert!(has::<Device>(&e, DEV_102G1));
    assert!(has::<Representation>(&e, REP_102G1));
}

#[test]
fn delete_devices_skips_a_strip_with_terminals() {
    let mut e = engine(mini_model());
    // Page 102 places the terminal strip X1031, whose terminals still reference it: it is kept, unplaced, and a
    // notice says what needs it.
    let r = bulk(&mut e, &delete(&[PAGE_102], true)).unwrap();
    assert!(!has(&e, PAGE_102));
    assert!(has::<Device>(&e, DEV_X1031));
    assert!(!has::<Device>(&e, DEV_102G1));
    let said = notices(&r);
    assert!(
        said.iter()
            .any(|n| n.contains("X1031") && n.contains("still needs it")),
        "{said:?}"
    );
}

#[test]
fn delete_pages_rejections() {
    let mut e = engine(mini_model());
    assert!(reason(bulk(&mut e, &delete(&[], false))).contains("at least one"));
    let missing: Id<Page> = id(0xdead);
    assert!(matches!(
        bulk(&mut e, &delete(&[missing], false)),
        Err(CmdError::NotFound { .. })
    ));
    let err = e.execute(&delete(&[PAGE_101], false)).unwrap_err();
    assert!(matches!(err, CmdError::NeedsPreview { .. }), "{err:?}");
}

// ---------------------------------------------------------------------------------------------------------
// page.renumber

#[test]
fn renumber_section_keeps_every_reference() {
    let mut e = engine(mini_model());
    let before = lines(e.model());
    bulk(&mut e, &renumber(PageScope::Section(SEC1), 171, 1, false)).unwrap();
    assert_eq!(folio_of(&e, PAGE_101), (Some(SEC1), 171, None));
    assert_eq!(folio_of(&e, PAGE_102), (Some(SEC1), 172, None));
    // Only the two page rows changed; every representation and connection still names its page.
    let after = lines(e.model());
    let changed: Vec<_> = before
        .iter()
        .zip(&after)
        .filter(|(a, b)| a != b)
        .map(|(a, _)| a.0)
        .collect();
    assert_eq!(changed.len(), 2);
    assert!(changed.iter().all(|k| k.0 == ew_schema::Kind::Page));
}

#[test]
fn renumber_with_step() {
    let mut e = engine(mini_model());
    bulk(&mut e, &renumber(PageScope::Project, 110, 5, false)).unwrap();
    assert_eq!(folio_of(&e, PAGE_101).1, 110);
    assert_eq!(folio_of(&e, PAGE_102).1, 115);
}

fn with_page_105() -> (Engine, Id<Page>) {
    let mut e = engine(mini_model());
    let r = e.execute(&CreatePage::at(Some(SEC1), 105)).unwrap();
    let id = typed(r.outcome.primary.unwrap());
    (e, id)
}

#[test]
fn renumber_keeps_gaps_or_compacts() {
    for (keep_gaps, want) in [(true, [110, 112, 118]), (false, [110, 112, 114])] {
        let (mut e, gap) = with_page_105();
        bulk(&mut e, &renumber(PageScope::Section(SEC1), 110, 2, keep_gaps)).unwrap();
        assert_eq!(
            [PAGE_101, PAGE_102, gap].map(|p| folio_of(&e, p).1),
            want,
            "keep_gaps {keep_gaps}"
        );
    }
}

#[test]
fn renumber_sub_pages_move_together() {
    let mut e = engine(mini_model());
    let mut sub = CreatePage::at(Some(SEC1), 101);
    sub.label = Some(ident("1"));
    let a: Id<Page> = typed(e.execute(&sub).unwrap().outcome.primary.unwrap());
    let scope = PageScope::Pages(vec![PAGE_102, a, PAGE_101]);
    bulk(&mut e, &renumber(scope, 120, 1, false)).unwrap();
    assert_eq!(folio_of(&e, PAGE_101), (Some(SEC1), 120, None));
    assert_eq!(folio_of(&e, a), (Some(SEC1), 120, Some("1".into())));
    assert_eq!(folio_of(&e, PAGE_102), (Some(SEC1), 121, None));
}

/// A label whose leading number segment is the page's old printed folio follows the new folio.
#[test]
fn renumber_rewrites_sub_page_labels() {
    let mut e = engine(mini_model());
    let mk = |e: &mut Engine, section: Option<Id<Section>>, number: u32, label: &str| -> Id<Page> {
        typed(
            e.execute(&labelled(section, number, label))
                .unwrap()
                .outcome
                .primary
                .unwrap(),
        )
    };
    let own = mk(&mut e, Some(SEC1), 150, "150");
    let first = mk(&mut e, Some(SEC1), 101, "101.1");
    let nested = mk(&mut e, Some(SEC1), 101, "101.1.1");
    let letter = mk(&mut e, Some(SEC1), 101, "101a");
    let longer = mk(&mut e, Some(SEC1), 101, "1011.1");
    let other = mk(&mut e, None, 101, "101.1");
    bulk(
        &mut e,
        &renumber(
            PageScope::Pages(vec![PAGE_101, own, first, nested, letter, longer]),
            120,
            1,
            false,
        ),
    )
    .unwrap();
    let label = |e: &Engine, p| folio_of(e, p).2;
    assert_eq!(folio_of(&e, PAGE_101), (Some(SEC1), 120, None));
    assert_eq!(folio_of(&e, own), (Some(SEC1), 121, Some("121".into())));
    assert_eq!(label(&e, first).as_deref(), Some("120.1"));
    assert_eq!(label(&e, nested).as_deref(), Some("120.1.1"));
    assert_eq!(label(&e, letter).as_deref(), Some("101a"));
    assert_eq!(label(&e, longer).as_deref(), Some("1011.1"));
    assert_eq!(folio_of(&e, other), (None, 101, Some("101.1".into())));
}

/// The relabelling is part of the renumbering's transaction (one undo), and a page takes its sub-page along, number and
/// label, though only the page is named.
#[test]
fn renumber_sub_page_labels_undo_in_one_step() {
    let mut e = engine(mini_model());
    let sub: Id<Page> = typed(
        e.execute(&labelled(Some(SEC1), 101, "101.1"))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    let before = lines(e.model());
    bulk(&mut e, &renumber(PageScope::Pages(vec![PAGE_101]), 120, 1, false)).unwrap();
    assert_eq!(folio_of(&e, sub), (Some(SEC1), 120, Some("120.1".into())));
    e.undo(&ew_commands::Origin::Gui).unwrap();
    assert_eq!(lines(e.model()), before);
}

/// A sub-page renumbered alone leaves its page and the page's other sub-pages as they are.
#[test]
fn a_sub_page_renumbered_alone_takes_nothing_along() {
    let mut e = engine(mini_model());
    let [first, second]: [Id<Page>; 2] = ["101.1", "101.2"].map(|label| {
        typed(
            e.execute(&labelled(Some(SEC1), 101, label))
                .unwrap()
                .outcome
                .primary
                .unwrap(),
        )
    });
    bulk(&mut e, &renumber(PageScope::Pages(vec![first]), 120, 1, false)).unwrap();
    assert_eq!(folio_of(&e, first), (Some(SEC1), 120, Some("120.1".into())));
    assert_eq!(folio_of(&e, second), (Some(SEC1), 101, Some("101.2".into())));
    assert_eq!(folio_of(&e, PAGE_101), (Some(SEC1), 101, None));
}

/// A rewritten label may not collide with the printed folio of another page of the section.
#[test]
fn renumber_refuses_a_rewritten_label_that_collides() {
    let mut e = engine(mini_model());
    e.execute(&labelled(Some(SEC1), 101, "101.1")).unwrap();
    e.execute(&labelled(Some(SEC1), 150, "120.1")).unwrap();
    let reason = reason(bulk(
        &mut e,
        &renumber(PageScope::Pages(vec![PAGE_101]), 120, 1, false),
    ));
    assert!(reason.contains("120.1"), "{reason}");
}

#[test]
fn renumber_rejections() {
    let mut e = engine(mini_model());
    let zero_step = reason(bulk(&mut e, &renumber(PageScope::Section(SEC1), 10, 0, false)));
    assert!(zero_step.contains("step"));
    let empty = reason(bulk(&mut e, &renumber(PageScope::Pages(vec![]), 10, 1, false)));
    assert!(empty.contains("no pages"));
    // A page outside the scope holds the target folio.
    e.execute(&CreatePage::at(Some(SEC1), 151)).unwrap();
    let scope = PageScope::Pages(vec![PAGE_101, PAGE_102]);
    let clash = reason(bulk(&mut e, &renumber(scope, 150, 1, false)));
    assert!(clash.contains("151"), "{clash}");
}

// ---------------------------------------------------------------------------------------------------------
// page.reorder

fn reorder(pages: &[Id<Page>], before: Option<Id<Page>>, section: Option<Id<Section>>) -> ReorderPages {
    ReorderPages {
        pages: pages.to_vec(),
        before,
        section,
    }
}

fn new_page(e: &mut Engine, cmd: &CreatePage) -> Id<Page> {
    typed(e.execute(cmd).unwrap().outcome.primary.unwrap())
}

/// Section 1 as 101, 102, 103 and 106 (the two new pages returned in this order).
fn with_pages_103_and_106() -> (Engine, Id<Page>, Id<Page>) {
    let mut e = engine(mini_model());
    let p103 = new_page(&mut e, &CreatePage::at(Some(SEC1), 103));
    let p106 = new_page(&mut e, &CreatePage::at(Some(SEC1), 106));
    (e, p103, p106)
}

fn reorder_error(r: Result<Receipt, CmdError>) -> (String, String) {
    match r {
        Err(CmdError::InvalidParams { command, path, text }) => {
            assert_eq!(command, "page.reorder");
            (path, text.english())
        }
        other => panic!("expected InvalidParams, got {other:?}"),
    }
}

#[test]
fn reorder_moves_a_page_before_another_and_swaps_the_keys() {
    let (mut e, p103, p106) = with_pages_103_and_106();
    let r = bulk(&mut e, &reorder(&[p106], Some(p103), None)).unwrap();
    assert_eq!(folio_of(&e, PAGE_101), (Some(SEC1), 101, None));
    assert_eq!(folio_of(&e, PAGE_102), (Some(SEC1), 102, None));
    assert_eq!(folio_of(&e, p106), (Some(SEC1), 103, None));
    assert_eq!(folio_of(&e, p103), (Some(SEC1), 106, None));
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        ["106 → 103", "103 → 106"]
    );
}

#[test]
fn reorder_to_the_section_end() {
    let mut e = engine(mini_model());
    let r = bulk(&mut e, &reorder(&[PAGE_101], None, Some(SEC1))).unwrap();
    assert_eq!(folio_of(&e, PAGE_102), (Some(SEC1), 101, None));
    assert_eq!(folio_of(&e, PAGE_101), (Some(SEC1), 102, None));
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        ["102 → 101", "101 → 102"]
    );
}

#[test]
fn reorder_moves_labelled_keys_as_whole_keys() {
    let mut e = engine(mini_model());
    let sec = typed(
        e.execute(&section_cmd(2, 200, 299))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    let p5 = new_page(&mut e, &CreatePage::at(Some(sec), 205));
    let p51 = new_page(&mut e, &labelled(Some(sec), 205, "205.1"));
    let p6 = new_page(&mut e, &CreatePage::at(Some(sec), 206));
    let r = bulk(&mut e, &reorder(&[p6], Some(p5), None)).unwrap();
    assert_eq!(folio_of(&e, p6), (Some(sec), 205, None));
    assert_eq!(folio_of(&e, p5), (Some(sec), 205, Some("205.1".into())));
    assert_eq!(folio_of(&e, p51), (Some(sec), 206, None));
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        ["206 → 205", "205 → 205.1", "205.1 → 206"]
    );
}

#[test]
fn reorder_undo_restores_every_folio() {
    let (mut e, p103, p106) = with_pages_103_and_106();
    let before = lines(e.model());
    bulk(&mut e, &reorder(&[p106], Some(p103), None)).unwrap();
    assert_ne!(lines(e.model()), before);
    e.undo(&ew_commands::Origin::Gui).unwrap();
    assert_eq!(lines(e.model()), before);
    assert_eq!(folio_of(&e, p103), (Some(SEC1), 103, None));
    assert_eq!(folio_of(&e, p106), (Some(SEC1), 106, None));
}

#[test]
fn reorder_front_matter() {
    let mut e = engine(mini_model());
    let a = new_page(&mut e, &CreatePage::at(None, 10));
    let b = new_page(&mut e, &CreatePage::at(None, 11));
    let r = bulk(&mut e, &reorder(&[a], None, None)).unwrap();
    assert_eq!(folio_of(&e, b), (None, 10, None));
    assert_eq!(folio_of(&e, a), (None, 11, None));
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        ["11 → 10", "10 → 11"]
    );
    // A page of a section comes into the front matter after its last page; its section keeps a gap.
    let r = bulk(&mut e, &reorder(&[PAGE_101], None, None)).unwrap();
    assert_eq!(folio_of(&e, PAGE_101), (None, 12, None));
    assert_eq!(folio_of(&e, PAGE_102), (Some(SEC1), 102, None));
    assert_eq!(
        r.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        ["101 moves to the front matter as 12"]
    );
}

#[test]
fn reorder_refusals() {
    let mut e = engine(mini_model());
    let missing_page: Id<Page> = id(0x9999);
    let missing_section: Id<Section> = id(0x9998);
    let many: Vec<Id<Page>> = (0..1001).map(|n| id(0x9000 + n)).collect();
    let cases: Vec<(&str, ReorderPages, &str, String)> = vec![
        (
            "an empty list",
            reorder(&[], None, Some(SEC1)),
            "/pages",
            "specify at least one page".into(),
        ),
        (
            "more than 1000 pages",
            reorder(&many, None, Some(SEC1)),
            "/pages",
            "no more than 1000 pages can be moved at once".into(),
        ),
        (
            // The page by its folio, never its ID
            "a page listed twice",
            reorder(&[PAGE_101, PAGE_102, PAGE_101], None, Some(SEC1)),
            "/pages/2",
            "page 101 is listed twice".into(),
        ),
        (
            "an unknown page",
            reorder(&[PAGE_101, missing_page], None, Some(SEC1)),
            "/pages/1",
            "the page is not in the project".into(),
        ),
        (
            "an unknown before",
            reorder(&[PAGE_101], Some(missing_page), None),
            "/before",
            "the page is not in the project".into(),
        ),
        (
            "before together with section",
            reorder(&[PAGE_101], Some(PAGE_102), Some(SEC1)),
            "/section",
            "specify either before or section, not both".into(),
        ),
        (
            "an unknown section",
            reorder(&[PAGE_101], None, Some(missing_section)),
            "/section",
            format!("no section {missing_section}"),
        ),
        (
            "a before that is moved",
            reorder(&[PAGE_101], Some(PAGE_101), None),
            "/before",
            "pages cannot be moved before a page that is itself moved. Choose a page that is not moved."
                .into(),
        ),
        (
            "an order that does not change (before)",
            reorder(&[PAGE_101], Some(PAGE_102), None),
            "/pages",
            "the pages are already in this order".into(),
        ),
        (
            "an order that does not change (section end)",
            reorder(&[PAGE_102], None, Some(SEC1)),
            "/pages",
            "the pages are already in this order".into(),
        ),
    ];
    for (case, cmd, want_path, want_message) in cases {
        let (path, message) = reorder_error(bulk(&mut e, &cmd));
        assert_eq!(
            (path.as_str(), message.as_str()),
            (want_path, want_message.as_str()),
            "{case}"
        );
    }
}

/// The English notices of a receipt.
fn notices(r: &Receipt) -> Vec<String> {
    r.outcome.notices.iter().map(ew_l10n::Text::english).collect()
}

/// Pages that come from another section take new folios after the target's last page (an empty section's first free
/// folio, past its divider); the section they leave keeps the numbers of the pages that stay. Before a page of the
/// target, its places shift by one and one folio is added after its last. One undo restores every folio.
#[test]
fn reorder_into_another_section_adds_folios_after_its_last() {
    let mut e = engine(mini_model());
    let sec = typed(
        e.execute(&section_cmd(2, 200, 299))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    let p150 = new_page(&mut e, &CreatePage::at(Some(SEC1), 150));
    let before = lines(e.model());
    let r = bulk(&mut e, &reorder(&[PAGE_101], None, Some(sec))).unwrap();
    assert_eq!(folio_of(&e, PAGE_101), (Some(sec), 201, None));
    assert_eq!(folio_of(&e, PAGE_102), (Some(SEC1), 102, None), "a gap at 101");
    assert_eq!(notices(&r), ["101 moves to section 2 as 201"]);
    bulk(&mut e, &reorder(&[PAGE_102], None, Some(sec))).unwrap();
    assert_eq!(folio_of(&e, PAGE_102), (Some(sec), 202, None));
    let r = bulk(&mut e, &reorder(&[p150], Some(PAGE_101), None)).unwrap();
    assert_eq!(
        [p150, PAGE_101, PAGE_102].map(|p| folio_of(&e, p).1),
        [201, 202, 203]
    );
    assert_eq!(
        notices(&r),
        ["150 moves to section 2 as 201", "201 → 202", "202 → 203"]
    );
    for _ in 0..3 {
        e.undo(&ew_commands::Origin::Gui).unwrap();
    }
    assert_eq!(lines(e.model()), before);
}

/// A page that comes into a section skips the folios its lists generate, and one past the end of the section's range
/// is refused in words, nothing changed.
#[test]
fn reorder_into_a_section_skips_its_lists_and_stops_at_its_range() {
    let mut e = engine(mini_model());
    let sec = typed(
        e.execute(&section_cmd(2, 200, 202))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    let mut list = block(Some(201));
    list.section = Some(sec);
    bulk(&mut e, &list).expect("a list at 201");
    bulk(&mut e, &reorder(&[PAGE_101], None, Some(sec))).unwrap();
    assert_eq!(folio_of(&e, PAGE_101), (Some(sec), 202, None));
    let before = lines(e.model());
    assert_eq!(
        reason(bulk(&mut e, &reorder(&[PAGE_102], None, Some(sec)))),
        "Section 2 ends at 202 and its last page is 202. Use Edit section… to make the range larger first."
    );
    assert_eq!(lines(e.model()), before);
}

/// A page that enters a section whose last page lies below its range (a project saved by 0.4.0) takes the first free
/// folio after that page inside the range, never one of another section's numbers; the next one comes after it.
#[test]
fn a_page_entering_a_section_below_its_range_takes_a_folio_inside_it() {
    let mut e = engine(below_range_model());
    bulk(&mut e, &reorder(&[PAGE_101], None, Some(SEC2_BELOW))).unwrap();
    assert_eq!(folio_of(&e, PAGE_101), (Some(SEC2_BELOW), 200, None));
    bulk(&mut e, &reorder(&[PAGE_102], None, Some(SEC2_BELOW))).unwrap();
    assert_eq!(folio_of(&e, PAGE_102), (Some(SEC2_BELOW), 201, None));
}

/// Before a page of a section that holds a page below its range, the pages would take that page's number: refused
/// in rule 4's words (doc 03 §6), nothing changed; so is a move to the end that shifts it.
#[test]
fn a_move_that_would_give_a_page_a_number_below_its_range_is_refused() {
    let mut e = engine(below_range_model());
    bulk(&mut e, &reorder(&[PAGE_101], None, Some(SEC2_BELOW))).unwrap();
    let before = lines(e.model());
    let refusal = "Section 2 has pages outside its range 200–299. A page would get folio 150. Use Page ▸ Renumber pages… first.";
    assert_eq!(
        reason(bulk(&mut e, &reorder(&[PAGE_102], Some(PAGE_150), None))),
        refusal
    );
    assert_eq!(
        reason(bulk(&mut e, &reorder(&[PAGE_150], None, Some(SEC2_BELOW)))),
        refusal
    );
    assert_eq!(lines(e.model()), before);
}

/// A page made after a page below its section's range takes the range's first free folio, not a sub-page below it.
#[test]
fn a_page_made_after_one_below_its_range_takes_a_folio_inside_it() {
    let mut e = engine(below_range_model());
    let made = new_page(
        &mut e,
        &CreatePage {
            after: Some(PAGE_150),
            ..CreatePage::default()
        },
    );
    assert_eq!(folio_of(&e, made), (Some(SEC2_BELOW), 200, None));
}

// ---------------------------------------------------------------------------------------------------------
// structure.create_node

#[test]
fn create_structure_node() {
    let mut e = engine(mini_model());
    let mut cmd = node(Aspect::Function, "A1", Some(FUNC_P01));
    cmd.aliases = vec![ident("b"), ident("a"), ident("b")];
    let r = e.execute(&cmd).unwrap();
    let n = e
        .model()
        .table::<StructureNode>()
        .get(&typed(r.outcome.primary.unwrap()))
        .unwrap()
        .clone();
    assert_eq!(n.aspect, Open::Known(Aspect::Function));
    assert_eq!(n.code.as_str(), "A1");
    assert_eq!(n.parent, Some(FUNC_P01));
    assert_eq!(n.order, 0);
    let aliases: Vec<&str> = n.aliases.iter().map(|a| a.as_str()).collect();
    assert_eq!(aliases, ["a", "b"]);
}

#[test]
fn create_structure_node_rejections() {
    let mut e = engine(mini_model());
    assert!(reason(e.execute(&node(Aspect::Product, "X", None))).contains("product"));
    let wrong = reason(e.execute(&node(Aspect::Location, "X", Some(FUNC_P01))));
    assert!(wrong.contains("another aspect"));
    let dup = reason(e.execute(&node(Aspect::Function, "P01", None)));
    assert!(dup.contains("already exists"));
    let missing: Id<StructureNode> = id(0xdead);
    assert!(matches!(
        e.execute(&node(Aspect::Function, "X", Some(missing))),
        Err(CmdError::NotFound { .. })
    ));
    // The same code under another parent or in another aspect is fine.
    e.execute(&node(Aspect::Function, "P01", Some(FUNC_P01))).unwrap();
    e.execute(&node(Aspect::Location, "P01", None)).unwrap();
}

// ---------------------------------------------------------------------------------------------------------
// section.create

fn section_cmd(number: u16, from: u32, to: u32) -> CreateSection {
    CreateSection {
        number,
        folio_range: (from, to),
        title: ew_mltext::MlText::neutral("Terminals"),
        divider: true,
        structure: Default::default(),
    }
}

#[test]
fn create_section() {
    let mut e = engine(mini_model());
    let r = e.execute(&section_cmd(2, 200, 299)).unwrap();
    let s = e
        .model()
        .table::<Section>()
        .get(&typed(r.outcome.primary.unwrap()))
        .unwrap()
        .clone();
    assert_eq!((s.number, s.folio_range, s.divider), (2, (200, 299), true));
    assert_eq!(s.title, ew_mltext::MlText::neutral("Terminals"));
}

#[test]
fn create_section_rejections() {
    let mut e = engine(mini_model());
    assert!(reason(e.execute(&section_cmd(2, 299, 200))).contains("folio_range"));
    assert!(reason(e.execute(&section_cmd(1, 200, 299))).contains("number 1"));
    assert!(reason(e.execute(&section_cmd(2, 150, 250))).contains("overlaps"));
    assert!(reason(e.execute(&section_cmd(2, 0, 100))).contains("overlaps"));
    e.execute(&section_cmd(2, 200, 200)).unwrap();
}

// ---------------------------------------------------------------------------------------------------------
// report_block.create

#[test]
fn create_report_block() {
    let mut e = engine(mini_model());
    let r = e.execute(&block(Some(907))).unwrap();
    let b = e
        .model()
        .table::<ReportBlock>()
        .get(&typed(r.outcome.primary.unwrap()))
        .unwrap()
        .clone();
    assert_eq!(b.first_folio, Some(907));
    assert_eq!(b.section, Some(SEC1));
    assert_eq!(b.form, FORM);
    assert_eq!(b.source, ReportSource::Kind(ReportKind::Toc));
    assert!(b.embedded.is_none());
}

#[test]
fn create_report_block_rejections() {
    let mut e = engine(mini_model());
    assert!(reason(e.execute(&block(None))).contains("first_folio"));
    let mut bad_form = block(Some(907));
    bad_form.form = id(0xdead);
    assert!(matches!(e.execute(&bad_form), Err(CmdError::NotFound { .. })));
    let mut bad_section = block(Some(907));
    bad_section.section = Some(id(0xdead));
    assert!(matches!(e.execute(&bad_section), Err(CmdError::NotFound { .. })));
}

/// A page-oriented block whose generated pages a page of its section already holds is
/// refused in the words of `page.create`: the first folio; with sub-page continuation a `<first>.<k>`; the first folio
/// of another page-oriented block of the section. A block of another section and an embedded block refuse nothing.
#[test]
fn create_report_block_refuses_a_folio_a_page_holds() {
    let mut e = engine(mini_model());
    assert_eq!(
        reason(e.execute(&block(Some(101)))),
        "folio 101 already exists in this section. Choose a free folio."
    );
    e.execute(&labelled(Some(SEC1), 150, "150.2")).unwrap();
    assert_eq!(
        reason(e.execute(&block(Some(150)))),
        "folio 150.2 already exists in this section. Choose a free folio."
    );
    let mut next = block(Some(150));
    next.continuation = ContinuationPolicy::NextFolio;
    e.execute(&next).expect("a next-folio block has no sub-pages");
    assert_eq!(
        reason(e.execute(&next)),
        "folio 150 already exists in this section. Choose a free folio."
    );
    let mut elsewhere = block(Some(101));
    elsewhere.section = None;
    e.execute(&elsewhere).expect("a block of another section");
    let mut embedded = block(Some(101));
    embedded.embedded = Some(ew_schema::EmbedSpec {
        page: PAGE_101,
        rect: serde_json::from_str("[[10000000,10000000],[120000000,90000000]]").unwrap(),
        extra: Default::default(),
    });
    e.execute(&embedded).expect("an embedded block generates no page");
}

/// A page-oriented table-of-contents block of section 1 at `first`, as a project file holds it.
fn report_block(block: Id<ReportBlock>, first: u32) -> ReportBlock {
    ReportBlock {
        id: block,
        v: 1,
        source: ReportSource::Kind(ReportKind::Toc),
        manual: Default::default(),
        sort: vec![],
        group: None,
        form: FORM,
        section: Some(SEC1),
        first_folio: Some(first),
        continuation: ContinuationPolicy::default(),
        title: Default::default(),
        empty: EmptyPolicy::default(),
        embedded: None,
        source_ref: None,
        columns: Vec::new(),
        caption: Default::default(),
        legend: Default::default(),
        added_rows: Vec::new(),
        layout_page: None,
        extra: Default::default(),
    }
}

/// `fields.set` of a report block's `path` to `value`.
fn set_block(block: Id<ReportBlock>, path: &str, value: serde_json::Value) -> SetFields {
    set_fields(KindName::ReportBlock, block.cast(), path, value)
}

/// `fields.set` of a block's first folio or continuation refuses, in `page.create`'s words, the
/// pages a page of the section already holds: a first folio a page prints, a sub-page continuation over a page
/// `<first>.<k>`, another block's first folio. The block's own folio is no conflict; nothing changes on a refusal.
#[test]
fn set_fields_refuses_a_report_block_folio_a_page_holds() {
    let mut e = engine(mini_model());
    e.execute(&labelled(Some(SEC1), 191, "190"))
        .expect("a page that prints 190");
    let mut next = block(Some(189));
    next.continuation = ContinuationPolicy::NextFolio;
    let moved: Id<ReportBlock> = typed(bulk(&mut e, &next).unwrap().outcome.primary.unwrap());
    let before = e.model().table::<ReportBlock>().get(&moved).unwrap().clone();
    assert_eq!(
        reason(e.execute(&set_block(moved, "first_folio", serde_json::json!(190)))),
        "folio 190 already exists in this section. Choose a free folio."
    );
    e.execute(&labelled(Some(SEC1), 189, "189.1"))
        .expect("a page that prints 189.1");
    assert_eq!(
        reason(e.execute(&set_block(moved, "continuation", serde_json::json!("sub_page")))),
        "folio 189.1 already exists in this section. Choose a free folio."
    );
    bulk(&mut e, &block(Some(185))).expect("another block at 185");
    assert_eq!(
        reason(e.execute(&set_block(moved, "first_folio", serde_json::json!(185)))),
        "folio 185 already exists in this section. Choose a free folio."
    );
    assert_eq!(*e.model().table::<ReportBlock>().get(&moved).unwrap(), before);
    e.execute(&set_block(moved, "first_folio", serde_json::json!(189)))
        .expect("its own folio is free");
    e.execute(&set_block(moved, "first_folio", serde_json::json!(186)))
        .expect("a free folio");
}

/// The divider page of a section holds the section's first folio against every command that sets a
/// folio: `report_block.create` and `fields.set` of a block's first folio refuse it in `page.create`'s words for a
/// page that exists, `page.renumber` and `page.create` name the divider. Nothing changes on a refusal.
#[test]
fn every_folio_path_refuses_the_divider_folio() {
    let mut e = engine(mini_model());
    let sec2: Id<Section> = typed(
        e.execute(&section_cmd(2, 200, 299))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    let mut on_divider = block(Some(200));
    on_divider.section = Some(sec2);
    assert_eq!(
        reason(e.execute(&on_divider)),
        "folio 200 already exists in this section. Choose a free folio."
    );
    let mut next = block(Some(201));
    next.section = Some(sec2);
    let moved: Id<ReportBlock> = typed(bulk(&mut e, &next).unwrap().outcome.primary.unwrap());
    let before = e.model().table::<ReportBlock>().get(&moved).unwrap().clone();
    assert_eq!(
        reason(e.execute(&set_block(moved, "first_folio", serde_json::json!(200)))),
        "folio 200 already exists in this section. Choose a free folio."
    );
    assert_eq!(*e.model().table::<ReportBlock>().get(&moved).unwrap(), before);
    let page: Id<Page> = typed(
        e.execute(&CreatePage::at(Some(sec2), 250))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    assert_eq!(
        reason(bulk(
            &mut e,
            &renumber(PageScope::Pages(vec![page]), 200, 1, false)
        )),
        "folio 200 is the divider page of section 2. Choose another folio."
    );
    assert_eq!(folio_of(&e, page), (Some(sec2), 250, None));
    assert_eq!(
        reason(e.execute(&CreatePage::at(Some(sec2), 200))),
        "folio 200 is the divider page of section 2. Choose another folio."
    );
    bulk(&mut e, &renumber(PageScope::Pages(vec![page]), 260, 1, false)).expect("a free folio");
}

/// `page.renumber` refuses, in `page.create`'s words, a new printed folio a page-oriented report
/// block of the section generates: its first folio, and with sub-page continuation a `<first>.<k>` that a sub-page
/// label takes when it follows its page. Nothing changes on a refusal; a free folio goes through.
#[test]
fn renumber_refuses_a_folio_a_report_block_generates() {
    let mut e = engine(mini_model());
    bulk(&mut e, &block(Some(190))).expect("a sub-page block at 190");
    let before = lines(e.model());
    assert_eq!(
        reason(bulk(
            &mut e,
            &renumber(PageScope::Pages(vec![PAGE_101]), 190, 1, false)
        )),
        "folio 190 is used by a page of the report block at folio 190. Choose another folio."
    );
    assert_eq!(lines(e.model()), before);
    let lettered: Id<Page> = typed(
        e.execute(&labelled(Some(SEC1), 160, "160a"))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    e.execute(&labelled(Some(SEC1), 160, "160.1"))
        .expect("a sub-page of 160");
    let with_pages = lines(e.model());
    assert_eq!(
        reason(bulk(
            &mut e,
            &renumber(PageScope::Pages(vec![lettered]), 190, 1, false)
        )),
        "folio 190.1 is used by a page of the report block at folio 190. Choose another folio."
    );
    assert_eq!(lines(e.model()), with_pages);
    bulk(&mut e, &renumber(PageScope::Pages(vec![PAGE_101]), 170, 1, false)).expect("a free folio");
}

/// `page.renumber` refuses a new folio outside its section's folio range, as `page.create`
/// does; nothing changes on a refusal.
#[test]
fn renumber_refuses_a_folio_outside_its_section() {
    let mut e = engine(mini_model());
    let before = lines(e.model());
    assert_eq!(
        reason(bulk(
            &mut e,
            &renumber(PageScope::Pages(vec![PAGE_101, PAGE_102]), 199, 1, false)
        )),
        "folio 200 is outside the folios 100 to 199 of section 1. Choose another `start` or `step`."
    );
    assert_eq!(lines(e.model()), before);
    bulk(
        &mut e,
        &renumber(PageScope::Pages(vec![PAGE_101, PAGE_102]), 198, 1, false),
    )
    .expect("inside the range");
}

/// `fields.set` of a section's `divider` or `folio_range` refuses a divider onto a folio a
/// page of the section prints or a page-oriented report block of the section starts at; nothing changes on a refusal,
/// and without a divider the range is free.
#[test]
fn set_fields_refuses_a_divider_onto_a_held_folio() {
    let mut e = engine(mini_model());
    let set = |path: &str, value: serde_json::Value| set_fields(KindName::Section, SEC1.cast(), path, value);
    e.execute(&set("folio_range", serde_json::json!([101, 199])))
        .expect("no divider");
    let before = lines(e.model());
    assert_eq!(
        reason(e.execute(&set("divider", serde_json::json!(true)))),
        "folio 101 is already used by a page. Choose another folio for the divider of section 1."
    );
    assert_eq!(lines(e.model()), before);
    e.execute(&set("folio_range", serde_json::json!([100, 199])))
        .expect("a free first folio");
    e.execute(&set("divider", serde_json::json!(true)))
        .expect("a free divider folio");
    bulk(&mut e, &block(Some(150))).expect("a block at 150");
    let before = lines(e.model());
    assert_eq!(
        reason(e.execute(&set("folio_range", serde_json::json!([150, 199])))),
        "folio 150 is already used by a report block. Choose another folio for the divider of section 1."
    );
    assert_eq!(lines(e.model()), before);
}

/// `fields.set` of a section's `folio_range` refuses what `section.create` refuses (a range that runs backwards or
/// overlaps another section's) and a range that leaves a page of the section outside it, in words; nothing changes on a
/// refusal.
#[test]
fn set_fields_refuses_a_section_range_that_overlaps_or_leaves_a_page_out() {
    let mut e = engine(mini_model());
    e.execute(&section_cmd(2, 200, 299)).expect("section 2");
    let set = |range: serde_json::Value| set_fields(KindName::Section, SEC1.cast(), "folio_range", range);
    let before = lines(e.model());
    assert_eq!(
        reason(e.execute(&set(serde_json::json!([100, 250])))),
        "folio range 100-250 overlaps section 2 (200-299). Choose a free range."
    );
    assert_eq!(
        reason(e.execute(&set(serde_json::json!([100, 101])))),
        "page 102 of section 1 would be outside folio range 100-101. Choose a range that includes all pages of the section."
    );
    assert!(reason(e.execute(&set(serde_json::json!([199, 100])))).contains("folio_range"));
    assert_eq!(lines(e.model()), before);
    e.execute(&set(serde_json::json!([100, 102])))
        .expect("a range that holds the section's pages");
    // A list's pages are the section's too: a range short of a page-oriented report block's first folio is refused.
    e.execute(&set(serde_json::json!([100, 199])))
        .expect("room for a list");
    bulk(&mut e, &block(Some(150))).expect("a block at 150");
    let before = lines(e.model());
    assert_eq!(
        reason(e.execute(&set(serde_json::json!([100, 120])))),
        "page 150 of section 1 would be outside folio range 100-120. Choose a range that includes all pages of the section."
    );
    assert_eq!(lines(e.model()), before);
}

/// The shipped frame without the grid (`content/forms`), the form of the report blocks, in the `lib/` JSON
/// form: a library item the mini project does not embed.
const NOGRID: &str = include_str!("../../../../content/forms/ew.frame.qet-a4-landscape-nogrid.json");
/// The title block that frame names: its closure.
const TITLE_BLOCK: &str = include_str!("../../../../content/forms/ew.titleblock.qet-a4.json");

fn shipped(text: &str) -> (serde_json::Value, Id<ew_schema::FormDef>, ew_model::AnyKey) {
    let doc: serde_json::Value = serde_json::from_str(text).unwrap();
    let id: Id<ew_schema::FormDef> = doc["id"].as_str().unwrap().parse().unwrap();
    let kind = ew_schema::LibDocument::from_value(doc.clone())
        .unwrap()
        .kind()
        .unwrap();
    (doc, id, (kind, id.cast()))
}

fn nogrid() -> (serde_json::Value, Id<ew_schema::FormDef>, ew_model::AnyKey) {
    shipped(NOGRID)
}

fn with_copy(first_folio: u32, form: Id<ew_schema::FormDef>, copy: &serde_json::Value) -> CreateReportBlock {
    let mut b = block(Some(first_folio));
    b.form = form;
    b.form_copies = vec![copy.clone(), shipped(TITLE_BLOCK).0];
    b
}

/// The form comes from the library with the block, in one transaction and one undo step; a second block
/// uses the copy the project holds.
#[test]
fn report_block_create_embeds_its_form_from_the_library_in_one_step() {
    let mut e = engine(mini_model());
    let before = lines(e.model());
    let (doc, form, key) = nogrid();
    let tb = shipped(TITLE_BLOCK).2;
    assert!(
        !e.model().contains(&key),
        "the fixture does not embed the shipped form"
    );
    let r = e.execute(&with_copy(950, form, &doc)).unwrap();
    let block_key = r.outcome.primary.unwrap();
    assert_eq!(r.created, vec![key, tb, block_key], "the copies, then the block");
    let b = e
        .model()
        .table::<ReportBlock>()
        .get(&typed(block_key))
        .unwrap()
        .clone();
    assert_eq!(b.form, form);
    e.undo(&ew_commands::Origin::Gui).unwrap();
    assert_eq!(
        lines(e.model()),
        before,
        "one undo step removes the block and the copy"
    );
    e.redo(&ew_commands::Origin::Gui).unwrap();
    assert!(e.model().contains(&key) && e.model().contains(&block_key));
    // The same item again: the held copy is used, nothing is embedded twice.
    let r = e.execute(&with_copy(960, form, &doc)).unwrap();
    assert_eq!(r.created.len(), 1, "only the block: {:?}", r.created);
}

#[test]
fn report_block_create_refuses_a_form_copy_that_does_not_fit() {
    let mut e = engine(mini_model());
    let (doc, form, _) = nogrid();
    // `form` is not the copy's ID.
    match e.execute(&with_copy(950, FORM, &doc)) {
        Err(CmdError::InvalidParams { path, .. }) => assert_eq!(path, "/form"),
        other => panic!("{other:?}"),
    }
    // A copy whose hash is not its item's.
    let mut forged = doc.clone();
    forged["sheet"]["width"] = serde_json::json!(1);
    match e.execute(&with_copy(950, form, &forged)) {
        Err(CmdError::InvalidParams { path, .. }) => assert_eq!(path, "/form_copies/0/sha256"),
        other => panic!("{other:?}"),
    }
    // A library document of another kind.
    let symbol: serde_json::Value =
        serde_json::from_str(include_str!("../../../../content/symbols/ew.gen.blackbox.json")).unwrap();
    let sid: Id<ew_schema::FormDef> = symbol["id"].as_str().unwrap().parse().unwrap();
    match e.execute(&with_copy(950, sid, &symbol)) {
        Err(CmdError::InvalidParams { path, .. }) => assert_eq!(path, "/form_copies/0"),
        other => panic!("{other:?}"),
    }
    // The same item twice.
    let mut twice = with_copy(950, form, &doc);
    twice.form_copies.push(doc.clone());
    match e.execute(&twice) {
        Err(CmdError::InvalidParams { path, .. }) => assert_eq!(path, "/form_copies/2"),
        other => panic!("{other:?}"),
    }
    // Without its closure the frame names a title block the project does not hold (EW-INV-001).
    let mut alone = with_copy(950, form, &doc);
    alone.form_copies.truncate(1);
    assert!(e.execute(&alone).is_err());
    // Another version of an item the project holds: "update from library".
    e.execute(&with_copy(950, form, &doc)).unwrap();
    let mut other = doc.clone();
    other["sheet"]["width"] = serde_json::json!(420_000_000);
    let parsed = ew_schema::LibDocument::from_value(other.clone()).unwrap();
    let hash = ew_format::library_copy_hash(&parsed).unwrap();
    other["sha256"] = serde_json::json!(ew_schema::Sha256(hash).to_string());
    assert!(reason(e.execute(&with_copy(960, form, &other))).contains("update from library"));
}

/// Doc 03 §5 rule 5 (normaliser `page_slots`): whichever command changes a page's slot or its section's, a page keeps a
/// slot only where it differs from what its section gives: `fields.set` on the section drops the pages' equal slot,
/// `fields.set` on a page drops a node equal to the section's and a `none` where the section gives none and keeps a
/// `none` where it gives one, `page.create` stores no slot its section gives. Undo restores the stored slots.
#[test]
fn a_page_stores_only_what_differs_from_its_section() {
    use ew_schema::{Slot, StructureAssignment};
    let mut e = engine(mini_model());
    let f1: Id<StructureNode> = typed(
        e.execute(&node(Aspect::Function, "PUMP1", None))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    let set = |kind: KindName, target: Id<()>, path: &str, value: serde_json::Value| SetFields {
        kind,
        targets: vec![target],
        path: path.into(),
        value,
        copies: vec![],
    };
    let stored = |e: &Engine, p: Id<Page>| e.model().table::<Page>().get(&p).unwrap().structure.clone();
    let page = |location: Option<Slot>, function: Option<Slot>| StructureAssignment {
        location,
        function,
        ..Default::default()
    };
    // Both pages of the section hold +LOC as their own; the section now gives it.
    assert_eq!(stored(&e, PAGE_101), page(Some(Slot::Node(LOC)), None));
    e.execute(&set(
        KindName::Section,
        SEC1.cast(),
        "structure.location",
        serde_json::json!(LOC.to_string()),
    ))
    .unwrap();
    assert_eq!(
        stored(&e, PAGE_101),
        page(None, None),
        "the section's node is not stored twice"
    );
    assert_eq!(stored(&e, PAGE_102), page(None, None));
    e.undo(&ew_commands::Origin::Gui).unwrap();
    assert_eq!(
        stored(&e, PAGE_101),
        page(Some(Slot::Node(LOC)), None),
        "undo restores the stored slot"
    );
    e.execute(&set(
        KindName::Section,
        SEC1.cast(),
        "structure.location",
        serde_json::json!(LOC.to_string()),
    ))
    .unwrap();
    // A page's `none` stays where the section gives a node and goes where it gives none; its node equal to the
    // section's goes.
    e.execute(&set(
        KindName::Page,
        PAGE_101.cast(),
        "structure.location",
        serde_json::json!("none"),
    ))
    .unwrap();
    e.execute(&set(
        KindName::Page,
        PAGE_101.cast(),
        "structure.function",
        serde_json::json!("none"),
    ))
    .unwrap();
    assert_eq!(stored(&e, PAGE_101), page(Some(Slot::None), None));
    e.execute(&set(
        KindName::Page,
        PAGE_101.cast(),
        "structure.location",
        serde_json::json!(LOC.to_string()),
    ))
    .unwrap();
    assert_eq!(stored(&e, PAGE_101), page(None, None));
    e.execute(&set(
        KindName::Page,
        PAGE_102.cast(),
        "structure.function",
        serde_json::json!(f1.to_string()),
    ))
    .unwrap();
    assert_eq!(
        stored(&e, PAGE_102),
        page(None, Some(Slot::Node(f1))),
        "a node the section does not give"
    );
    // A page made in the section with the section's node holds none of its own.
    let mut create = CreatePage::at(Some(SEC1), 150);
    create.structure = page(Some(Slot::Node(LOC)), Some(Slot::Node(f1)));
    let made = new_page(&mut e, &create);
    assert_eq!(stored(&e, made), page(None, Some(Slot::Node(f1))));
}

#[test]
fn structure_move_merge_delete_and_fields_set() {
    use ew_commands::commands::{
        DeleteNodeMode, DeleteStructureNode, KindName, MergeStructureNodes, MoveStructureNode, SetFields,
    };

    let mut e = engine(mini_model());
    let fn_a: Id<StructureNode> = typed(
        e.execute(&node(Aspect::Function, "A", None))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    let fn_b: Id<StructureNode> = typed(
        e.execute(&node(Aspect::Function, "B", None))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    let fn_sub: Id<StructureNode> = typed(
        e.execute(&node(Aspect::Function, "S1", Some(fn_a)))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );

    // Move refuses cross-aspect and cycle.
    assert!(
        reason(e.execute(&MoveStructureNode {
            node: fn_sub,
            parent: Some(LOC),
            order: None,
        }))
        .contains("another aspect")
    );
    assert!(
        reason(e.preview(&MoveStructureNode {
            node: fn_a,
            parent: Some(fn_sub),
            order: None,
        }))
        .contains("descendants")
    );

    // Move reparents fn_sub under fn_b.
    e.execute(&MoveStructureNode {
        node: fn_sub,
        parent: Some(fn_b),
        order: Some(0),
    })
    .unwrap();
    assert_eq!(
        e.model().table::<StructureNode>().get(&fn_sub).unwrap().parent,
        Some(fn_b)
    );

    // Set Section.structure.function via fields.set and reject wrong aspect.
    e.execute(&SetFields {
        kind: KindName::Section,
        targets: vec![SEC1.cast()],
        path: "structure.function".into(),
        value: serde_json::json!(fn_a.to_string()),
        copies: vec![],
    })
    .unwrap();
    assert!(
        e.execute(&SetFields {
            kind: KindName::Section,
            targets: vec![SEC1.cast()],
            path: "structure.function".into(),
            value: serde_json::json!(LOC.to_string()),
            copies: vec![],
        })
        .is_err()
    );

    // Merge fn_a into fn_b (rewires SEC1 from fn_a -> fn_b and deletes fn_a).
    let merge = MergeStructureNodes {
        from: fn_a,
        into: fn_b,
        keep_alias: true,
    };
    let preview = e.preview(&merge).unwrap();
    e.commit(preview).unwrap();
    assert!(e.model().table::<StructureNode>().get(&fn_a).is_none());
    assert_eq!(
        e.model()
            .table::<Section>()
            .get(&SEC1)
            .unwrap()
            .structure
            .function,
        Some(ew_schema::Slot::Node(fn_b))
    );
    assert!(
        e.model()
            .table::<StructureNode>()
            .get(&fn_b)
            .unwrap()
            .aliases
            .iter()
            .any(|a| a.as_str() == "A")
    );

    // Delete fn_b fails with FailIfUsed because it has fn_sub and SEC1.
    assert!(
        reason(e.execute(&DeleteStructureNode {
            node: fn_b,
            mode: DeleteNodeMode::FailIfUsed,
        }))
        .contains("in use")
    );

    // ClearReferences { delete_children: true } removes fn_b and fn_sub and clears SEC1.structure.function.
    let del = DeleteStructureNode {
        node: fn_b,
        mode: DeleteNodeMode::ClearReferences {
            delete_children: true,
        },
    };
    let preview = e.preview(&del).unwrap();
    e.commit(preview).unwrap();
    assert!(e.model().table::<StructureNode>().get(&fn_b).is_none());
    assert!(e.model().table::<StructureNode>().get(&fn_sub).is_none());
    assert_eq!(
        e.model()
            .table::<Section>()
            .get(&SEC1)
            .unwrap()
            .structure
            .function,
        None
    );

    // Deleting a location with a LayoutSpace via ClearReferences is refused.
    let loc_cab: Id<StructureNode> = typed(
        e.execute(&node(Aspect::Location, "CAB_DEL", None))
            .unwrap()
            .outcome
            .primary
            .unwrap(),
    );
    e.execute(&ew_commands::commands::CreateLayoutSpace {
        location: loc_cab,
        name: None,
    })
    .unwrap();
    assert!(
        reason(e.preview(&DeleteStructureNode {
            node: loc_cab,
            mode: DeleteNodeMode::ClearReferences {
                delete_children: false,
            },
        }))
        .contains("panel layout")
    );
}
