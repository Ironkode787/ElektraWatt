// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `profile_tables`: the embedded colour and standard-size tables of the cover (FR-REP-028, FR-REP-038; doc
//! 08 §4.2).
//!
//! The rows are generated from the project's colour and size profiles (`ProjectSettings.extra`
//! `colour_profile` and `size_profile`, doc 03 §5.1), never typed on the cover. They fall into groups, told
//! apart by the last column `table`; the cover form gives each group its own region
//! ([doc 09](../../../../docs/design/09-reports-forms-output.md) §2.2). The kind supplies the texts of the
//! regions as rows of their own: a [`RowKind::GroupHeader`] row is the title of a table, a
//! [`RowKind::GroupFooter`] row a caption or note under one (not a `Heading`: the arrangement of a row set
//! reads a heading as the head of the rows after it and drops one without data rows); their text is in the first
//! cell.
//!
//! | `table` | Rows |
//! |---|---|
//! | `colours` | the title "WIRE COLOURS", one data row per profile row (voltage class, function, potential type, colour name, colour code), then the profile's standards text as a caption — or the company-convention caption when an edited custom table names no standard (the basis text stays metadata) |
//! | `control`, `mains` | the title, then one data row per colour code that has the class's standard size, in the order of the size profile: colour name, colour code, size |
//! | `note` | the note "If size or sign is not indicated in diagram, standard size or sign is to be used." (doc 08 §4.2) |
//!
//! A project without a colour or size profile has no rows of that part (the built-in defaults of the
//! derivation profile have no cover table), and no note. The note is derived text of the wire-marker mode
//! "only explicit overrides"; the mode is not a setting of this format yet, so
//! the note is printed whenever the cover has a table. The row IDs are the group and the index inside it.

use std::collections::BTreeMap;

use ew_derive::Q;
use ew_mltext::MlText;
use ew_schema::{ColourSpec, ReportBlock, ReportKind, Unit};
use ew_units::Dec3;
use serde_json::Value;

use crate::kind::ReportKindDef;
use crate::rowset::{Cell, CellType, ColumnDef, QtyUnit, Row, RowId, RowKey, RowKind, RowSet};
use ew_derive::colour_text;

/// The colour and size tables of the cover.
#[derive(Clone, Copy, Debug)]
pub struct ProfileTables;

/// The groups, in cover order.
pub const GROUPS: [&str; 4] = ["colours", "control", "mains", "note"];

impl ReportKindDef for ProfileTables {
    fn kind(&self) -> ReportKind {
        ReportKind::ProfileTables
    }

    fn group(&self) -> crate::KindGroup {
        crate::KindGroup::Lists
    }

    fn printed(&self) -> Option<&'static [&'static str]> {
        Some(&[
            "voltage_class",
            "function",
            "potential_type",
            "colour",
            "code",
            "size",
        ])
    }

    fn filed(&self) -> &'static [&'static str] {
        &["table"]
    }

    fn columns(&self) -> Vec<ColumnDef> {
        vec![
            ColumnDef::new("voltage_class", CellType::Text, text!("column-voltage-class")).weighted(16),
            ColumnDef::new("function", CellType::Text, text!("column-function")).weighted(18),
            ColumnDef::new("potential_type", CellType::Text, text!("column-potential-type")).weighted(14),
            ColumnDef::new("colour", CellType::Text, text!("column-colour")).weighted(16),
            ColumnDef::new("code", CellType::Colour, text!("column-code")).weighted(10),
            ColumnDef::new("size", CellType::Qty, text!("column-size")).weighted(10),
            ColumnDef::new("table", CellType::Ident, text!("column-table")).weighted(10),
        ]
    }

    fn rows(&self, q: &Q, _block: &ReportBlock) -> RowSet {
        let mut set = RowSet::new(self.columns());
        let extra = &q.project().settings.extra;
        let mut names: BTreeMap<String, (MlText, ColourSpec)> = BTreeMap::new();
        if let Some(profile) = extra.get("colour_profile") {
            colours(profile, &mut set, &mut names);
        }
        if let Some(profile) = extra.get("size_profile") {
            sizes(profile, extra.get("colour_profile"), &mut set, &names);
        }
        if !set.rows.is_empty() {
            set.rows.push(text_row(
                "note",
                RowKind::GroupFooter,
                "note",
                crate::words::in_languages(&text!("cell-sizes-note")),
            ));
        }
        set
    }
}

/// The text of a multi-language member (`{"en": "…"}`), empty when absent or malformed.
fn ml(v: Option<&Value>) -> MlText {
    v.and_then(|v| serde_json::from_value::<MlText>(v.clone()).ok())
        .unwrap_or_default()
}

fn id(group: &str, index: usize) -> RowId {
    RowId(vec![
        RowKey::Name(group.to_owned()),
        RowKey::Index(u32::try_from(index).unwrap_or(u32::MAX)),
    ])
}

/// The cells of a row of seven columns, with `group` last.
fn cells(group: &str, fill: Vec<(usize, Cell)>) -> Vec<Cell> {
    let mut out = vec![Cell::Empty; 7];
    for (i, c) in fill {
        out[i] = c;
    }
    out[6] = Cell::Ident(group.to_owned());
    out
}

/// A group header or heading row: `text` in the first cell; `tag` tells it from the data rows of its group.
fn text_row(group: &str, kind: RowKind, tag: &str, text: MlText) -> Row {
    Row {
        id: RowId(vec![RowKey::Name(group.to_owned()), RowKey::Name(tag.to_owned())]),
        kind,
        cells: cells(group, vec![(0, Cell::Text(text))]),
        links: Vec::new(),
        sources: Vec::new(),
    }
}

/// The title of the table of `group`, empty for another group.
fn title_of(group: &str) -> MlText {
    let title = match group {
        "colours" => text!("title-colour-definitions"),
        "control" => text!("title-sizes-control"),
        "mains" => text!("title-sizes-mains"),
        _ => return MlText::default(),
    };
    crate::words::in_languages(&title)
}

fn colours(profile: &Value, set: &mut RowSet, names: &mut BTreeMap<String, (MlText, ColourSpec)>) {
    let mut rows = Vec::new();
    let list = profile
        .get("rows")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    for (i, row) in list.iter().enumerate() {
        let Some(colour) = row
            .get("colour")
            .and_then(|c| serde_json::from_value::<ColourSpec>(c.clone()).ok())
        else {
            continue;
        };
        let name = ml(row.get("colour_name"));
        names
            .entry(colour_text(&colour))
            .or_insert_with(|| (name.clone(), colour.clone()));
        rows.push(Row::data(
            id("colours", i),
            cells(
                "colours",
                vec![
                    (0, Cell::Text(ml(row.get("group")))),
                    (1, Cell::Text(ml(row.get("function")))),
                    (2, Cell::Text(ml(row.get("potential_type")))),
                    (3, Cell::Text(name)),
                    (4, Cell::Colour(colour)),
                ],
            ),
        ));
    }
    if rows.is_empty() {
        return;
    }
    set.rows.push(text_row(
        "colours",
        RowKind::GroupHeader,
        "title",
        title_of("colours"),
    ));
    set.rows.extend(rows);
    let standards = ml(profile.get("standards"));
    let caption = if !standards.is_empty() {
        Some(standards)
    } else if profile.get("basis").and_then(Value::as_str) == Some("company_convention") {
        Some(crate::words::in_languages(&text!("cell-colours-company")))
    } else {
        None
    };
    if let Some(caption) = caption {
        set.rows
            .push(text_row("colours", RowKind::GroupFooter, "standards", caption));
    }
}

/// The name of a colour the colour table's rows do not name, from its code and the colour profile's words for it
/// (`DBU`: "Dark Blue", "Donkerblauw"), each word with a capital as the rows name their colours; the code as it is where
/// the profile has no words for it.
fn code_name(colour_profile: Option<&Value>, code: &str, colour: &ColourSpec) -> MlText {
    let Some(words) = ew_derive::profile_colour_words(colour_profile, colour, " / ") else {
        return MlText::neutral(code);
    };
    let named = crate::words::in_languages(&words);
    MlText::from_langs(named.languages().filter_map(|tag| {
        let text = named.get(tag)?;
        let titled: Vec<String> = text
            .split(' ')
            .map(|word| {
                let mut chars = word.chars();
                chars
                    .next()
                    .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
            })
            .collect();
        Some((tag.clone(), titled.join(" ")))
    }))
}

fn sizes(
    profile: &Value,
    colour_profile: Option<&Value>,
    set: &mut RowSet,
    names: &BTreeMap<String, (MlText, ColourSpec)>,
) {
    let list = profile
        .get("rows")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    for group in ["control", "mains"] {
        let Some(row) = list
            .iter()
            .find(|r| r.get("class").and_then(Value::as_str) == Some(group))
        else {
            continue;
        };
        let Some(csa) = row
            .get("csa")
            .and_then(Value::as_str)
            .and_then(|s| s.parse::<Dec3>().ok())
        else {
            continue;
        };
        // The codes with their order, sorted by it (stable: equal orders keep the table order).
        let mut codes: Vec<(u64, &str)> = row
            .get("codes")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(|c| {
                Some((
                    c.get("order").and_then(Value::as_u64).unwrap_or(u64::MAX),
                    c.get("code")?.as_str()?,
                ))
            })
            .collect();
        codes.sort_by_key(|(order, _)| *order);
        let mut rows = Vec::new();
        for (i, (_, code)) in codes.into_iter().enumerate() {
            // A code the colour table's rows do not name is named as the table names a colour, by its words.
            let (name, colour) = match names.get(code) {
                Some(found) => found.clone(),
                None => match serde_json::from_value::<ColourSpec>(serde_json::json!([code])) {
                    Ok(colour) => (code_name(colour_profile, code, &colour), colour),
                    Err(_) => continue,
                },
            };
            rows.push(Row::data(
                id(group, i),
                cells(
                    group,
                    vec![
                        (3, Cell::Text(name)),
                        (4, Cell::Colour(colour)),
                        (5, Cell::Qty(csa, QtyUnit::Unit(Unit::Mm2))),
                    ],
                ),
            ));
        }
        if rows.is_empty() {
            continue;
        }
        set.rows
            .push(text_row(group, RowKind::GroupHeader, "title", title_of(group)));
        set.rows.extend(rows);
    }
}

#[cfg(test)]
mod tests {
    use super::ProfileTables;
    use crate::kind::ReportKindDef;
    use crate::rowset::{Cell, RowKind};
    use ew_derive::Q;
    use ew_ids::Uuid;
    use ew_schema::{Project, ReportBlock};
    use serde_json::json;

    fn run_profile_tables(settings: serde_json::Value) -> crate::rowset::RowSet {
        let project: Project = serde_json::from_value(json!({
            "id": Uuid::from_u128(1).hyphenated().to_string(),
            "derivation_profile": "2027.1",
            "settings": settings,
        }))
        .unwrap();
        let m = ew_model::Model::from_records(project, [], []).unwrap();
        let q = Q::new(&m);
        let block: ReportBlock = serde_json::from_value(json!({
            "$k": "report_block",
            "id": Uuid::from_u128(2).hyphenated().to_string(),
            "source": { "kind": "profile_tables" },
            "form": Uuid::from_u128(3).hyphenated().to_string(),
            "first_folio": 1,
        }))
        .unwrap();
        ProfileTables.rows(&q, &block)
    }

    /// A size table names the colour of a code the colour table's rows do not name as the table names a colour, by words
    /// (the company code DBU, declared dark blue: "Dark Blue", "Donkerblauw"), and prints a code the profile does not
    /// declare as it is.
    #[test]
    fn a_size_code_the_colour_rows_do_not_name_is_named_by_its_words() {
        let set = run_profile_tables(json!({
            "colour_profile": {
                "key": "company.custom",
                "basis": "company_convention",
                "verified": false,
                "codes": [{ "base": "BU", "code": "DBU", "export_as": "DBU", "shade": "dark" }],
                "rows": [{
                    "group": { "en": "24 VDC" },
                    "function": { "en": "Positive" },
                    "potential_type": { "en": "L+" },
                    "colour": ["BU"],
                    "colour_name": { "en": "Blue", "nl": "Blauw" }
                }]
            },
            "size_profile": {
                "key": "company.custom",
                "rows": [{
                    "class": "control",
                    "csa": "0.75",
                    "codes": [{ "code": "DBU", "order": 1 }, { "code": "BU", "order": 2 }, { "code": "XYZ", "order": 3 }]
                }]
            }
        }));
        let names: Vec<&ew_mltext::MlText> = set
            .rows
            .iter()
            .filter(|r| matches!(&r.cells[6], Cell::Ident(g) if g == "control") && r.kind == RowKind::Data)
            .filter_map(|r| match &r.cells[3] {
                Cell::Text(ml) => Some(ml),
                _ => None,
            })
            .collect();
        let [dark, blue, other] = names[..] else {
            panic!("three codes: {names:?}");
        };
        let word = |ml: &ew_mltext::MlText, tag: &str| ml.get(&tag.parse().unwrap()).map(str::to_owned);
        assert_eq!(word(dark, "en-GB").as_deref(), Some("Dark Blue"));
        assert_eq!(word(dark, "nl-NL").as_deref(), Some("Donkerblauw"));
        assert_eq!(word(blue, "en").as_deref(), Some("Blue"), "a row's own name");
        assert_eq!(other.as_neutral(), Some("XYZ"), "no words for it: the code");
    }

    #[test]
    fn colours_caption_keeps_standards_for_unedited_preset_and_uses_company_own_when_edited() {
        let with_standard = run_profile_tables(json!({
            "colour_profile": {
                "key": "company.custom",
                "basis": "standard",
                "standards": { "en": "EN 60204-1 13.2 / IEC 60757" },
                "verified": false,
                "rows": [{
                    "group": { "en": "AC power" },
                    "function": { "en": "Line" },
                    "potential_type": { "en": "L1" },
                    "colour": ["BK"],
                    "colour_name": { "en": "Black" }
                }]
            }
        }));
        let footer = with_standard
            .rows
            .iter()
            .find(|r| {
                r.kind == RowKind::GroupFooter && matches!(&r.cells[6], Cell::Ident(g) if g == "colours")
            })
            .expect("colours caption");
        let Cell::Text(ml) = &footer.cells[0] else {
            panic!("text cell");
        };
        assert_eq!(ml.neutral_or_first(), Some("EN 60204-1 13.2 / IEC 60757"));

        let edited_company = run_profile_tables(json!({
            "colour_profile": {
                "key": "company.custom",
                "basis": "company_convention",
                "verified": false,
                "rows": [{
                    "group": { "en": "AC power" },
                    "function": { "en": "Line" },
                    "potential_type": { "en": "L1" },
                    "colour": ["RD"],
                    "colour_name": { "en": "Red", "nl": "Rood" }
                }]
            }
        }));
        let footer = edited_company
            .rows
            .iter()
            .find(|r| {
                r.kind == RowKind::GroupFooter && matches!(&r.cells[6], Cell::Ident(g) if g == "colours")
            })
            .expect("company colours caption");
        let Cell::Text(ml) = &footer.cells[0] else {
            panic!("text cell");
        };
        let en = ml.text_for(&"en-GB".parse().unwrap()).unwrap();
        let nl = ml.text_for(&"nl-NL".parse().unwrap()).unwrap();
        assert!(en.contains("Company's own"), "en: {en}");
        assert!(nl.contains("Eigen kleurconventie"), "nl: {nl}");
        assert!(!en.contains("60204") && !en.contains("60445") && !en.contains("60757"));
        assert!(!nl.contains("60204") && !nl.contains("60445") && !nl.contains("60757"));
    }
}
