// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every document and every export prints a text of several languages in the project's language (doc 09 §4.7). The
//! sample with a marked word per language in every text the schemas name (`schemas/0.1`), so that a text added to a
//! record is walked too; its pages, lists, label files, drawings for drilling, PLC files and package hold no word of
//! another language.

use std::collections::{BTreeMap, BTreeSet};

use crate::common;

use ew_api::output::{
    DrillingAsk, DxfLayers, ExportOptions, ListFormat, NavKind, Paper, PdfDate, RowExport, RowsOutput,
    list_output, report_kinds, row_export, workbook_dump,
};
use ew_api::plc_exchange::{PlcFormat, PlcOptions};
use ew_api::{BomMode, LabelScope, Session};
use ew_reports::csv::{CsvOptions, Preset};
use ew_schema::{LibDocument, Record};
use serde_json::{Value, json};

const DATE: PdfDate = PdfDate::ymd(2026, 11, 27);

/// The schema of record kind `kind`.
fn schema(kind: &str) -> Value {
    let path = common::repo().join(format!("schemas/0.1/{kind}.schema.json"));
    serde_json::from_str(&std::fs::read_to_string(path).expect("the schema")).expect("JSON")
}

/// The texts of several languages the walk put into the project: the place of each by its number, and the places
/// the schemas name.
#[derive(Default)]
struct Marks {
    places: Vec<String>,
    named: BTreeSet<String>,
    /// How many records left an absent optional text at a place: every second one gets it, so that what prints
    /// without it is walked too.
    absent: BTreeMap<String, usize>,
}

impl Marks {
    fn text(&mut self, place: &str) -> Value {
        self.places.push(place.to_owned());
        let n = self.places.len() - 1;
        json!({"de-DE": format!("Xde{n}x"), "en-GB": format!("Xen{n}x"), "nl-NL": format!("Xnl{n}x")})
    }

    /// Marks every text of `value`, a value of the schema `node` at `place`.
    fn fill(&mut self, root: &Value, node: &Value, value: &mut Value, place: &str) {
        let node = resolved(root, node);
        for branch in ["anyOf", "oneOf", "allOf"] {
            for sub in node[branch].as_array().into_iter().flatten() {
                if fits(root, sub, value) {
                    self.fill(root, sub, value, place);
                }
            }
        }
        match value {
            Value::Object(members) => {
                for (key, sub) in node["properties"].as_object().into_iter().flatten() {
                    let at = format!("{place}.{key}");
                    if is_text(sub) {
                        let n = self.absent.entry(at.clone()).or_default();
                        if !members.contains_key(key) {
                            *n += 1;
                        }
                        if members.contains_key(key) || *n % 2 == 1 {
                            members.insert(key.clone(), self.text(&at));
                        }
                    } else if let Some(v) = members.get_mut(key) {
                        self.fill(root, sub, v, &at);
                    }
                }
                let free = &node["additionalProperties"];
                for (key, v) in members.iter_mut().filter(|_| free.is_object()) {
                    if node["properties"].get(key).is_some() {
                        continue;
                    }
                    if is_text(free) {
                        *v = self.text(&format!("{place}.*"));
                    } else {
                        self.fill(root, free, v, &format!("{place}.*"));
                    }
                }
            }
            Value::Array(items) => {
                for v in items {
                    if is_text(&node["items"]) {
                        *v = self.text(&format!("{place}[]"));
                    } else {
                        self.fill(root, &node["items"], v, &format!("{place}[]"));
                    }
                }
            }
            _ => {}
        }
    }

    /// The places of texts under the schema `node`, `above` the definitions it stands in.
    fn name(&mut self, root: &Value, node: &Value, place: &str, above: &[&str]) {
        if is_text(node) {
            self.named.insert(place.to_owned());
            return;
        }
        let def = node["$ref"].as_str();
        if def.is_some_and(|d| above.contains(&d)) {
            return;
        }
        let above: Vec<&str> = above.iter().copied().chain(def).collect();
        let node = resolved(root, node);
        for branch in ["anyOf", "oneOf", "allOf"] {
            for sub in node[branch].as_array().into_iter().flatten() {
                self.name(root, sub, place, &above);
            }
        }
        for (key, sub) in node["properties"].as_object().into_iter().flatten() {
            self.name(root, sub, &format!("{place}.{key}"), &above);
        }
        if node["additionalProperties"].is_object() {
            self.name(root, &node["additionalProperties"], &format!("{place}.*"), &above);
        }
        if node["items"].is_object() {
            self.name(root, &node["items"], &format!("{place}[]"), &above);
        }
    }
}

fn resolved<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
    match node["$ref"].as_str().and_then(|r| r.strip_prefix('#')) {
        Some(path) => root.pointer(path).expect("a definition"),
        None => node,
    }
}

/// Whether `node` is a text of several languages, or none.
fn is_text(node: &Value) -> bool {
    node["$ref"] == "#/$defs/MlText"
        || (node["anyOf"].as_array().into_iter().flatten()).any(|b| b["$ref"] == "#/$defs/MlText")
}

/// Whether `value` can be of the branch `node`: it has the members the branch needs.
fn fits(root: &Value, node: &Value, value: &Value) -> bool {
    let node = resolved(root, node);
    let needs = node["required"].as_array().into_iter().flatten();
    needs.filter_map(Value::as_str).all(|k| value.get(k).is_some())
}

/// The texts no document prints: the parts of a list's form and a symbol's further variants, which nothing draws yet, a
/// macro's names and why a finding is waived.
const NOT_PRINTED: [&str; 4] = ["form.data.", "symbol.extra_variants[]", "macro.", "waiver."];

/// `value`, a record of the sample, with the members whose texts the sample does not hold.
fn seeded(mut value: Value, columns: &BTreeMap<String, Vec<String>>) -> Value {
    let prim = json!({"text": {"pos": [0, 0], "text": "", "align": "top_left"}});
    let id = value["id"].as_str().unwrap_or_default().to_owned();
    match value["$k"].as_str().expect("a kind") {
        "project" => {
            value["user_prop_defs"] = json!([
                {"key": "order", "label": "", "value_kind": "text", "scope": ["project"]},
                {"key": "note", "label": "", "value_kind": "text", "scope": ["page"]},
            ]);
            value["user_props"] = json!([{"key": "order", "value": ""}]);
        }
        "page" => value["user_props"] = json!([{"key": "note", "value": ""}]),
        "part" => value["free_props"] = json!([{"key": "housing", "value": ""}]),
        "device" if value["strip"].is_object() => {
            value["strip"]["groups"] = json!([{"from_seq": 1, "to_seq": 2, "label": ""}]);
            // One strip's terminals print their function texts.
            if value["tag"]["counter"] == 1 {
                value["strip"]["label_mode"] = json!("function_text");
            }
        }
        "device" if value["plc_station"]["role"] == "valve_terminal" => {
            value["assembly"] = json!({"configs": [{"order_code": "VT-1"}, {"order_code": "VT-2"}]});
        }
        "representation" if value["box"].is_object() => value["box"]["inner"] = json!([prim]),
        "revision" => value["page_notes"] = json!([{"page": PAGE}]),
        "report_block" => {
            let texts = columns[&id].iter().map(|c| (c.clone(), json!("")));
            value["added_rows"] = json!([{"cells": Value::Object(texts.collect())}]);
            value["empty"] = json!({"one_page": ""});
        }
        "form" => {
            let drawn = value["graphics"].as_array().cloned().unwrap_or_default();
            value["graphics"] = drawn.into_iter().chain([prim]).collect();
            for cell in (value.get_mut("cells").and_then(Value::as_array_mut).into_iter()).flatten() {
                match cell["value"].as_str() {
                    Some("{project.drawing_id}") => cell["value"] = json!("{project.prop.order}"),
                    Some("{project.reference}") => cell["value"] = json!("{page.prop.note}"),
                    _ => {}
                }
            }
        }
        _ => {}
    }
    value
}

/// The sample's page 101.
const PAGE: &str = "019b76da-a809-7000-8000-000000000009";

/// What the sample has none of: a structure box with a caption, and a free text of every name one can be bound to, of
/// the page and of a symbol.
fn added(records: &[Record]) -> Vec<Value> {
    let rep = (records.iter())
        .find_map(|r| match r {
            Record::Representation(r) if r.page.to_string() == PAGE && !r.functions.is_empty() => Some(r.id),
            _ => None,
        })
        .expect("a symbol on 101");
    let id = |n: usize| ew_ids::Uuid::from_u128(0x1956_0000 + n as u128).to_string();
    let bound = (ew_derive::BINDABLE.iter().map(|b| json!({ "bind": b })))
        .chain((ew_derive::SYMBOL_BINDABLE.iter()).map(|b| json!({"bind": b, "of": rep.to_string()})));
    let texts = bound.enumerate().map(|(n, mut text)| {
        text["at"] = json!([20_000_000, 20_000_000 + 5_000_000 * n]);
        json!({"$k": "page_item", "id": id(n + 1), "page": PAGE, "kind": {"free_text": text}})
    });
    let outline = json!([[0, 0], [50_000_000, 0], [50_000_000, 30_000_000], [0, 30_000_000]]);
    texts
        .chain([
            json!({"$k": "structure_box", "id": id(0), "page": PAGE, "outline": outline,
            "style": "dotted", "caption": "", "assigns": {}}),
        ])
        .collect()
}

/// The sample with every text marked, in the project's language `language`.
fn marked(language: Option<&str>) -> (Session, Marks) {
    let (project, records, lib) = common::sample_records();
    let columns = {
        let sample = common::sample();
        let q = sample.query();
        let keys = |id| (ew_reports::rows_of(&q, id).columns.iter().map(|c| c.key.clone())).collect();
        (q.report_blocks().iter())
            .map(|(id, _)| (id.to_string(), keys(id)))
            .collect()
    };
    let mut marks = Marks::default();
    for entry in std::fs::read_dir(common::repo().join("schemas/0.1")).expect("the schemas") {
        let name = entry
            .expect("a file")
            .file_name()
            .into_string()
            .expect("its name");
        if let Some(kind) = name.strip_suffix(".schema.json").filter(|k| *k != "record") {
            let root = schema(kind);
            marks.name(&root, &root, kind, &[]);
        }
    }
    let mut mark = |v: Value| {
        let mut v = seeded(v, &columns);
        let root = schema(v["$k"].as_str().expect("a kind"));
        let place = v["$k"].as_str().expect("a kind").to_owned();
        marks.fill(&root, &root, &mut v, &place);
        v
    };
    let mut project = mark(serde_json::to_value(Record::Project(project)).expect("JSON"));
    match language {
        Some(tag) => project["languages"] = json!({ "source": tag }),
        None => _ = project.as_object_mut().expect("a record").remove("languages"),
    }
    let Record::Project(project) = Record::from_value(project).expect("the project") else {
        unreachable!("a project record")
    };
    let records = (records.iter().map(|r| serde_json::to_value(r).expect("JSON")))
        .chain(added(&records))
        .map(|v| Record::from_value(mark(v)).expect("a record"))
        .collect();
    let lib = (lib.iter())
        .map(|d| LibDocument::from_value(mark(serde_json::to_value(d).expect("JSON"))).expect("a document"))
        .collect();
    (common::session_of(project, records, lib), marks)
}

/// The text of a file, by its name's ending.
fn file_text(name: &str, bytes: &[u8]) -> String {
    if name.ends_with(".pdf") {
        super::package::pdf_texts(bytes).join("\n")
    } else if name.ends_with(".xlsx") {
        workbook_dump(bytes).expect("a workbook")
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

/// Every document and export of `s`: what it is and the text it holds.
fn documents(s: &Session) -> Vec<(String, String)> {
    let q = s.query();
    let mut out = Vec::new();
    let mut file = |name: String, bytes: &[u8]| {
        let text = file_text(&name, bytes);
        out.push((name, text));
    };
    let options = ExportOptions::default();
    for f in s.export_svg(&options).expect("the SVG").files {
        file(f.name, f.text.as_bytes());
    }
    let dxf = s.export_dxf(&options, &DxfLayers::default(), false);
    for f in dxf.expect("the DXF").files {
        file(f.name, f.text.as_bytes());
    }
    let pages = s.export_pages(&options).expect("the pages");
    let outline = format!(
        "{:?} {:?}",
        pages.options.title,
        ew_export::outline_entries(&pages.pages)
    );
    file("the PDF's title and outline".to_owned(), outline.as_bytes());
    let now = s.workbook_meta(Some(DATE)).date;
    let kinds = report_kinds()
        .into_iter()
        .map(|k| (RowExport::Kind(k.to_owned()), None));
    let blocks = (q.report_blocks().iter()).map(|(id, _)| (RowExport::Report, Some(id.to_string())));
    let assembly = (RowExport::Bom(BomMode::Assembly), None);
    for (what, block) in kinds.chain(blocks).chain([assembly]) {
        let block = block.as_deref();
        let Ok(rows) = row_export(&q, &what, block) else {
            continue;
        };
        let name = format!("{what:?} {block:?} of {}", rows.kind);
        file(format!("{name}.csv"), rows.csv.as_bytes());
        for format in [
            ListFormat::Csv(CsvOptions::preset(Preset::ExcelNl)),
            ListFormat::Xlsx(now),
        ] {
            match list_output(&q, &what, block, &format).expect("the list").output {
                RowsOutput::Csv(csv) => file(format!("list {name}.csv"), csv.as_bytes()),
                RowsOutput::Xlsx(bytes) => file(format!("list {name}.xlsx"), &bytes),
            }
        }
    }
    for kind in NavKind::ALL.into_iter().filter(|k| k.has_table()) {
        let table = s
            .table_export(&format!("nav:{}", kind.word()))
            .expect("the table");
        file(
            format!("the table {}", kind.word()),
            format!("{table:?}").as_bytes(),
        );
    }
    for f in s
        .label_files(&LabelScope::All, None, Some(DATE))
        .expect("the label files")
    {
        file(f.name, &f.bytes);
    }
    let ask = DrillingAsk {
        surfaces: s.drilling_surfaces(Paper::A4).iter().map(|x| x.surface).collect(),
        paper: Paper::A4,
        template: true,
        dxf: true,
        date: Some(DATE),
    };
    for f in s.drilling_files(&ask).expect("the drawings for drilling") {
        file(f.name, &f.bytes);
    }
    // An AML file holds a comment in every language it has, each under its own.
    for format in [PlcFormat::Plcopen, PlcFormat::TiaXlsx] {
        let e = s
            .plc_export(format, &PlcOptions::default())
            .expect("the PLC export");
        file(format!("the PLC file {}", e.file_name), &e.bytes);
    }
    let (_, entries) = super::package::package(s, &super::package::ask());
    for e in entries {
        file(format!("package {}", e.name), &e.data);
    }
    out
}

/// Every place of a text the schemas name holds one in the marked project, and none of its documents prints a word of a
/// language other than the project's: Dutch by its full tag and by its language alone, English where the project names
/// none.
#[test]
fn no_document_prints_a_text_in_another_language_than_the_project_s() {
    for (language, printed) in [(Some("nl-NL"), "Xnl"), (Some("nl"), "Xnl"), (None, "Xen")] {
        let (s, marks) = marked(language);
        let filled: BTreeSet<String> = marks.places.iter().cloned().collect();
        let left: Vec<&String> = (marks.named.difference(&filled))
            .filter(|n| !NOT_PRINTED.iter().any(|p| n.starts_with(p)))
            .collect();
        assert!(left.is_empty(), "no text in the walk's project: {left:#?}");
        let mut wrong: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
        let (mut right, mut packed) = (BTreeSet::new(), BTreeSet::new());
        for (name, text) in documents(&s) {
            assert!(
                !name.starts_with("the PLC file") || text.contains(printed),
                "no comment in {name}"
            );
            for (i, _) in text.match_indices('X') {
                let word = &text[i..];
                let Some((digits, _)) = word.get(3..).and_then(|w| w.split_once('x')) else {
                    continue;
                };
                let (Some(tag), Ok(n)) = (word.get(..3), digits.parse::<usize>()) else {
                    continue;
                };
                if tag == printed {
                    right.insert(marks.places[n].as_str());
                    if name.starts_with("package ") && name.ends_with(".xlsx") {
                        packed.insert(marks.places[n].as_str());
                    }
                } else if ["Xde", "Xen", "Xnl"].contains(&tag) {
                    let at = wrong.entry(&marks.places[n]).or_default();
                    at.insert(format!("{tag} in {name}"));
                }
            }
        }
        assert!(wrong.is_empty(), "a project in {language:?}: {wrong:#?}");
        assert!(right.contains("device.function_text"), "{right:#?}");
        // The rows typed into the lists are in the workshop's files.
        let typed = packed.iter().any(|p| p.starts_with("report_block.added_rows[]"));
        assert!(typed, "{packed:#?}");
    }
}
