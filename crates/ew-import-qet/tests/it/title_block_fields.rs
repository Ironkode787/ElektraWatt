// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! QET's own title-block variables become the project's and the pages' fields, and the title block prints
//! the fields, not the values as fixed texts (doc 14 §4.9): a page's `=` and `+` its structure, and the values every
//! folio shares the open revision's label, the designer and the drawing number. A value of QET's own variables the
//! folios do not share stays text. A variable of the person's own becomes a field of the project's own (doc 09 §2.10):
//! one value for the project where every folio has the same, else one for each page. A small hand-written project with
//! made-up content.

use ew_import_qet::QetProjectImporter;
use ew_import_qet::project::new_project_context;
use ew_interop_api::{ImportBatch, ImportInput};
use ew_schema::{LibDocument, Page, PartyRole, Record, Slot, StructureNode};

const TEMPLATE: &str = r#"<titleblocktemplates>
 <titleblocktemplate name="tb">
  <grid cols="t50%;t50%;" rows="10;10;10;">
   <field name="" col="0" row="0" displaylabel="false"><value><translation lang="en">%plant</translation></value></field>
   <field name="" col="1" row="0" displaylabel="false"><value><translation lang="en">%locmach</translation></value></field>
   <field name="" col="0" row="1" displaylabel="false"><value><translation lang="en">%indexrev</translation></value></field>
   <field name="" col="1" row="1" displaylabel="false"><value><translation lang="en">%author</translation></value></field>
   <field name="" col="0" row="2" displaylabel="false"><value><translation lang="en">%filename</translation></value></field>
   <field name="" col="1" row="2" displaylabel="false"><value><translation lang="en">%{customer}</translation></value></field>
  </grid>
 </titleblocktemplate>
</titleblocktemplates>"#;

fn diagram(folio: u32, locmach: &str, indexrev: &str) -> String {
    format!(
        r#"<diagram folio="{folio}" order="{folio}" title="F{folio}" plant="=P01" locmach="{locmach}" indexrev="{indexrev}" author="JD" filename="DWG-1" titleblocktemplate="tb" titleblocktemplateCollection="embedded"><properties><property name="customer">ACME</property></properties></diagram>"#
    )
}

fn import(revisions: [&str; 2]) -> ImportBatch {
    let xml = format!(
        "<project title=\"Fields\">{TEMPLATE}{}{}</project>",
        diagram(1, "+A1", revisions[0]),
        diagram(2, "+A2", revisions[1])
    );
    let input = ImportInput::new("x.qet", xml.into_bytes()).unwrap();
    QetProjectImporter::new()
        .import(&input, &mut new_project_context())
        .unwrap()
}

/// The cell values of the title block of each page, in page order.
fn cells(b: &ImportBatch) -> Vec<Vec<String>> {
    let form = |id| {
        b.lib.iter().find_map(|d| match d {
            LibDocument::Form(c) if c.id == id => Some(c.item.clone()),
            _ => None,
        })
    };
    let mut pages: Vec<&Page> = b
        .records
        .iter()
        .filter_map(|r| match r {
            Record::Page(p) => Some(p),
            _ => None,
        })
        .collect();
    pages.sort_by_key(|p| p.folio.number);
    pages
        .iter()
        .map(|p| {
            let frame = form(p.form.expect("a frame")).expect("the frame");
            let tb = form(frame.title_block.expect("a title block")).expect("the title block");
            tb.cells.iter().filter_map(|c| c.value.clone()).collect()
        })
        .collect()
}

#[test]
fn the_title_block_prints_the_fields_the_import_writes() {
    let b = import(["B", "B"]);
    let fields = [
        " {page.function}",
        " {page.location}",
        " {revision.current.label}",
        " {revision.current.author.name}",
        " {project.drawing_id}",
        " {project.prop.customer}",
    ];
    let c = cells(&b);
    assert_eq!(c[0], fields);
    assert_eq!(c[0], c[1], "both pages print one title block");
    // The fields hold the values.
    let nodes: Vec<(String, String)> = b
        .records
        .iter()
        .filter_map(|r| match r {
            Record::StructureNode(n) => Some((
                serde_json::to_value(&n.aspect).unwrap().to_string(),
                n.code.to_string(),
            )),
            _ => None,
        })
        .collect();
    for want in [
        ("\"function\"", "P01"),
        ("\"location\"", "A1"),
        ("\"location\"", "A2"),
    ] {
        assert!(
            nodes.iter().any(|(a, c)| (a.as_str(), c.as_str()) == want),
            "{want:?} in {nodes:?}"
        );
    }
    let node = |r: &Record| match r {
        Record::StructureNode(n) => Some(n.clone()),
        _ => None,
    };
    let all: Vec<StructureNode> = b.records.iter().filter_map(node).collect();
    let page_one = b
        .records
        .iter()
        .find_map(|r| match r {
            Record::Page(p) if p.folio.number == 1 => Some(p.clone()),
            _ => None,
        })
        .unwrap();
    let Some(Slot::Node(f)) = page_one.structure.function else {
        panic!("the page's function")
    };
    assert_eq!(
        all.iter().find(|n| n.id == f).map(|n| n.code.to_string()),
        Some("P01".into())
    );
    let revision = b.records.iter().find_map(|r| match r {
        Record::Revision(r) => Some(r.clone()),
        _ => None,
    });
    assert_eq!(
        revision.map(|r| (r.label.to_string(), r.is_open())),
        Some(("B".into(), true))
    );
    let project = b
        .records
        .iter()
        .find_map(|r| match r {
            Record::Project(p) => Some(p.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        project.master.drawing_id.map(|d| d.to_string()).as_deref(),
        Some("DWG-1")
    );
    assert_eq!(
        project
            .parties
            .iter()
            .map(|p| (p.role.clone(), p.name.clone()))
            .collect::<Vec<_>>(),
        [(PartyRole::Author, ew_mltext::MlText::neutral("JD"))]
    );
}

/// A text the file writes with its accent as a character of its own comes in composed (NFC), as every text a foreign
/// file brings: a page's title, and a location code, which names the one node the composed code names, where it stayed
/// a cell's text before.
#[test]
fn a_title_and_a_code_written_decomposed_come_in_composed() {
    let page = |folio: u32, title: &str, locmach: &str| {
        format!(
            r#"<diagram folio="{folio}" order="{folio}" title="{title}" plant="=P01" locmach="{locmach}" indexrev="B" author="JD" filename="DWG-1" titleblocktemplate="tb" titleblocktemplateCollection="embedded"/>"#
        )
    };
    let xml = format!(
        "<project title=\"Fields\">{TEMPLATE}{}{}</project>",
        page(1, "Cafe\u{301}", "+Ku\u{308}hl"),
        page(2, "Caf\u{e9}", "+K\u{fc}hl")
    );
    let input = ImportInput::new("x.qet", xml.into_bytes()).unwrap();
    let b = QetProjectImporter::new()
        .import(&input, &mut new_project_context())
        .unwrap();
    let locations: Vec<&StructureNode> = b
        .records
        .iter()
        .filter_map(|r| match r {
            Record::StructureNode(n) if serde_json::to_value(&n.aspect).unwrap() == "location" => Some(n),
            _ => None,
        })
        .collect();
    assert_eq!(
        locations.iter().map(|n| n.code.to_string()).collect::<Vec<_>>(),
        ["K\u{fc}hl"],
        "one node, composed"
    );
    for p in b.records.iter().filter_map(|r| match r {
        Record::Page(p) => Some(p),
        _ => None,
    }) {
        assert_eq!(
            p.title.neutral_or_first(),
            Some("Caf\u{e9}"),
            "page {}",
            p.folio.number
        );
        assert_eq!(
            p.structure.location,
            Some(Slot::Node(locations[0].id)),
            "page {}",
            p.folio.number
        );
    }
}

#[test]
fn a_value_the_folios_do_not_share_stays_text() {
    let b = import(["A", "B"]);
    let c = cells(&b);
    assert_eq!(c[0][2], " A");
    assert_eq!(c[1][2], " B");
    assert!(!b.records.iter().any(|r| matches!(r, Record::Revision(_))));
    // The page's own fields print on each page all the same.
    assert_eq!(c[0][0], " {page.function}");
}

/// A variable of the person's own is a field of the project's own: `customer`, the same on every folio, has one value
/// for the project; `sheet`, which the folios differ in, one for each page; each cell prints its field.
#[test]
fn a_variable_of_ones_own_becomes_a_field_of_the_projects_own() {
    let sheets = TEMPLATE.replace("%{customer}", "%{customer} %{sheet}");
    let diagram = |folio: u32, sheet: &str| {
        format!(
            r#"<diagram folio="{folio}" order="{folio}" title="F{folio}" titleblocktemplate="tb" titleblocktemplateCollection="embedded"><properties><property name="customer">ACME</property><property name="sheet">{sheet}</property></properties></diagram>"#
        )
    };
    let xml = format!(
        "<project title=\"Fields\">{sheets}{}{}</project>",
        diagram(1, "C-1"),
        diagram(2, "C-2")
    );
    let input = ImportInput::new("x.qet", xml.into_bytes()).unwrap();
    let b = QetProjectImporter::new()
        .import(&input, &mut new_project_context())
        .unwrap();
    let c = cells(&b);
    assert!(
        c[0].contains(&" {project.prop.customer} {page.prop.sheet}".to_owned()),
        "{:?}",
        c[0]
    );
    assert_eq!(c[0], c[1], "both pages print one title block");
    let project = b
        .records
        .iter()
        .find_map(|r| match r {
            Record::Project(p) => Some(p.clone()),
            _ => None,
        })
        .unwrap();
    let defs: Vec<(String, ew_mltext::MlText, String)> = project
        .user_prop_defs
        .iter()
        .map(|d| {
            (
                d.key.to_string(),
                d.label.clone(),
                serde_json::to_value(&d.scope).unwrap().to_string(),
            )
        })
        .collect();
    let neutral = ew_mltext::MlText::neutral;
    assert_eq!(
        defs,
        [
            (
                "customer".to_owned(),
                neutral("customer"),
                "[\"project\"]".to_owned()
            ),
            ("sheet".to_owned(), neutral("sheet"), "[\"page\"]".to_owned()),
        ]
    );
    assert_eq!(project.user_props.len(), 1);
    assert_eq!(project.user_props[0].value, ew_mltext::MlText::neutral("ACME"));
    let mut sheets: Vec<(u32, ew_mltext::MlText)> = b
        .records
        .iter()
        .filter_map(|r| match r {
            Record::Page(p) => Some((p.folio.number, p.user_props.first()?.value.clone())),
            _ => None,
        })
        .collect();
    sheets.sort_by_key(|(n, _)| *n);
    assert_eq!(sheets, [(1, neutral("C-1")), (2, neutral("C-2"))]);
    // The fields are the one place of their values: no copy of them stays beside them in `qet.properties`.
    assert!(
        !project.extra.contains_key("qet.properties"),
        "{:?}",
        project.extra
    );
    for r in &b.records {
        if let Record::Page(p) = r {
            assert!(!p.extra.contains_key("qet.properties"), "{:?}", p.extra);
        }
    }
}

/// A variable of the project's own properties is a field of the project's own too, and lives in the field alone: no
/// copy of it stays in `qet.project_properties`.
#[test]
fn a_project_variable_lives_in_its_field_alone() {
    let sites = TEMPLATE.replace("%{customer}", "%{site}");
    let diagram = |folio: u32| {
        format!(
            r#"<diagram folio="{folio}" order="{folio}" title="F{folio}" titleblocktemplate="tb" titleblocktemplateCollection="embedded"></diagram>"#
        )
    };
    let xml = format!(
        "<project title=\"Fields\"><properties><property name=\"site\">North</property></properties>{sites}{}{}</project>",
        diagram(1),
        diagram(2)
    );
    let input = ImportInput::new("x.qet", xml.into_bytes()).unwrap();
    let b = QetProjectImporter::new()
        .import(&input, &mut new_project_context())
        .unwrap();
    let project = b
        .records
        .iter()
        .find_map(|r| match r {
            Record::Project(p) => Some(p.clone()),
            _ => None,
        })
        .unwrap();
    assert!(
        project.user_prop_defs.iter().any(|d| d.key.as_str() == "site"),
        "{:?}",
        project.user_prop_defs
    );
    let kept = project.extra.get("qet.project_properties");
    assert!(
        kept.is_none_or(|v| v.get("site").is_none()),
        "{:?}",
        project.extra
    );
}
