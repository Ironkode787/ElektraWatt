// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Project-local part copies: `parts.csv` with its CP patterns, function templates
//! and cable cores. `library_id` is the project ID (doc 05 §13.2), `item_id = v5(ns, "parts|{key}")`.

use std::collections::BTreeMap;

use ew_ids::Id;
use ew_ids::v5;
use ew_interop_api::TablesSay;
use ew_schema::{
    AccessoryKind, CableCore, ClampKey, Confidence, CpData, EnclosureSection, FluidSection, ItemMeta,
    KeyedList, LibCopy, LibDocument, LibItem, LibRef, Library, Manufacturer, MechData, MountKind, OrderUnit,
    Part, PartKind, PartSections, PlateSection, PotentialType, RailSection, Sha256, Side, TemplateFn,
};
use serde::Serialize;
use sha2::Digest;

use super::{CpInfo, Cx, PartInfo, TemplateInfo, fresh};
use crate::ids::{record_id, source_key};
use crate::table::{Rd, Row, Table, parse_ident};

const KINDS: &[(&str, PartKind)] = &[
    ("device", PartKind::Device),
    ("terminal", PartKind::Terminal),
    ("cable", PartKind::Cable),
    ("wire", PartKind::Wire),
    ("ferrule", PartKind::Ferrule),
    ("marker", PartKind::Marker),
    ("duct", PartKind::Duct),
    ("rail", PartKind::Rail),
    ("busbar", PartKind::Busbar),
    ("end_bracket", PartKind::EndBracket),
    ("enclosure", PartKind::Enclosure),
    ("mounting_plate", PartKind::MountingPlate),
    ("tube", PartKind::Tube),
    ("accessory", PartKind::Accessory),
    ("configured", PartKind::Configured),
];

/// The strip accessories an `accessory` part says it is (`Part.accessory_kind`): the four a person adds to a strip at a
/// place of its own; an end bracket is a part kind of its own.
const ACCESSORY_KINDS: &[(&str, AccessoryKind)] = &[
    ("end_plate", AccessoryKind::EndPlate),
    ("partition", AccessoryKind::Partition),
    ("cover", AccessoryKind::Cover),
    ("marker", AccessoryKind::Marker),
];

/// Potential roles of CP cells.
pub(crate) const ROLES: &[(&str, PotentialType)] = &[
    ("l1", PotentialType::L1),
    ("l2", PotentialType::L2),
    ("l3", PotentialType::L3),
    ("l", PotentialType::L),
    ("n", PotentialType::N),
    ("pe", PotentialType::Pe),
    ("pen", PotentialType::Pen),
    ("fe", PotentialType::Fe),
    ("l_plus", PotentialType::LPlus),
    ("l_minus", PotentialType::LMinus),
    ("m", PotentialType::M),
    ("signal", PotentialType::Signal),
    ("undefined", PotentialType::Undefined),
];

/// Mount kinds of `mount_kind` and `rail_profile` cells (the `snake_case` names of [`MountKind`]).
pub(crate) const MOUNT_KINDS: &[(&str, MountKind)] = &[
    ("ts35x7_5", MountKind::Ts35x7_5),
    ("ts35x15", MountKind::Ts35x15),
    ("ts32", MountKind::Ts32),
    ("ts15", MountKind::Ts15),
    ("screw", MountKind::Screw),
    ("busbar_adapter", MountKind::BusbarAdapter),
    ("door_cutout", MountKind::DoorCutout),
    ("on_parent", MountKind::OnParent),
    ("none", MountKind::None),
];

/// The mechanical columns of a `parts.csv` row: `mech` and the carrier sections.
struct MechCells {
    mech: Option<MechData>,
    enclosure: Option<(Vec<ew_units::Nm>, Option<String>)>,
    plate: Option<Vec<ew_units::Nm>>,
    rail: Option<MountKind>,
}

/// Reads the mechanical columns: `width`, `height`, `depth` (mm) and `mount_kind` give `mech` (absent when all are
/// empty); `enclosure` (`W;H;D` mm) and `enclosure_plate` (a `parts` key) the enclosure section; `plate` (`W;H` mm)
/// the mounting-plate section; `rail_profile` the rail section.
fn mech_cells(r: &mut Rd<'_>) -> MechCells {
    let width = r.mm("width");
    let height = r.mm("height");
    let depth = r.mm("depth");
    let mount_kind = r.choice("mount_kind", MOUNT_KINDS);
    let any = width.is_some() || height.is_some() || depth.is_some() || mount_kind.is_some();
    let mech = any.then(|| MechData {
        width,
        height,
        depth,
        mount_kind,
        ..MechData::default()
    });
    let size = r.mm_list("enclosure", 3);
    let plate_key = r.text("enclosure_plate").map(str::to_owned);
    if size.is_none() && plate_key.is_some() {
        r.fail(TablesSay::ColumnNeeds {
            column: ew_interop_api::Datum::from_file("enclosure_plate"),
            other: ew_interop_api::Datum::from_file("enclosure"),
        });
    }
    MechCells {
        mech,
        enclosure: size.map(|s| (s, plate_key)),
        plate: r.mm_list("plate", 2),
        rail: r.choice("rail_profile", MOUNT_KINDS),
    }
}

/// Terminal sides of CP cells.
pub(crate) const SIDES: &[(&str, Side)] = &[("side1", Side::Side1), ("side2", Side::Side2)];

/// A clamp cell: `a` … `z`, `s<n>` (shaft) or `rail`.
pub(crate) fn parse_clamp(col: &str, s: &str) -> Result<ClampKey, TablesSay> {
    if s == "rail" {
        return Ok(ClampKey::RailFoot);
    }
    if let Some(n) = s.strip_prefix('s')
        && let Ok(n) = n.parse::<u8>()
    {
        return Ok(ClampKey::Shaft(n));
    }
    let mut chars = s.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_lowercase() => Ok(ClampKey::Clamp(c)),
        _ => Err(TablesSay::ClampBad {
            column: ew_interop_api::Datum::from_file(col),
            value: ew_interop_api::Datum::from_file(s),
        }),
    }
}

fn clamp(r: &mut Rd<'_>, col: &str) -> Option<ClampKey> {
    let s = r.text(col)?;
    match parse_clamp(col, s) {
        Ok(c) => Some(c),
        Err(e) => {
            r.fail(e);
            None
        }
    }
}

/// The SHA-256 of the item's compact JSON (doc 05 §13.2, EW-CORE-014).
fn item_sha256<T: Serialize>(item: &T) -> Sha256 {
    let json = serde_json::to_string(item).unwrap_or_default();
    Sha256(sha2::Sha256::digest(json.as_bytes()).into())
}

/// Groups the rows of a child table by their `part` cell, reporting rows of unknown parts.
fn by_part<'t>(
    cx: &mut Cx<'_>,
    table: Option<&'t Table>,
    parts: &BTreeMap<String, ()>,
) -> BTreeMap<String, Vec<Row<'t>>> {
    let mut out: BTreeMap<String, Vec<Row<'t>>> = BTreeMap::new();
    let mut seen = BTreeMap::<String, ()>::new();
    for row in table.into_iter().flat_map(Table::rows) {
        if !fresh(&mut cx.findings, row, &seen) {
            continue;
        }
        seen.insert(row.key().to_owned(), ());
        match row.get("part") {
            Some(p) if parts.contains_key(p) => out.entry(p.to_owned()).or_default().push(row),
            Some(p) => cx.unresolved(row, TablesSay::unknown(ew_interop_api::Thing::PART, p)),
            None => cx.malformed(
                row,
                TablesSay::CellEmpty {
                    column: ew_interop_api::Datum::from_file("part"),
                },
            ),
        }
    }
    out
}

/// Emits every part as a project-local library copy and fills `cx.parts`.
pub(crate) fn emit(
    cx: &mut Cx<'_>,
    parts: Option<&Table>,
    part_cps: Option<&Table>,
    templates: Option<&Table>,
    cores: Option<&Table>,
    part_plc: Option<&Table>,
) {
    let mut plc = super::plc::read_part_plc(cx, part_plc);
    let Some(parts) = parts else {
        super::plc::report_unknown_parts(cx, plc);
        return;
    };
    let mut keys = BTreeMap::new();
    let mut heads = Vec::new();
    for row in parts.rows() {
        if !fresh(&mut cx.findings, row, &keys) {
            continue;
        }
        // Into a project the key becomes the copy's `ItemMeta.key`: refuse it here, with its row.
        if cx.part_source.is_some()
            && let Err(e) = parse_ident("key", row.key())
        {
            cx.malformed(row, e);
            continue;
        }
        let mut r = row.reader();
        let manufacturer = r.req_ident("manufacturer");
        let part_number = r.req_ident("part_number");
        let kind = r.choice("kind", KINDS).unwrap_or_default();
        // Read on an accessory part only: on another kind the cell says nothing the part keeps.
        let accessory_kind = r
            .choice("accessory_kind", ACCESSORY_KINDS)
            .filter(|_| kind == PartKind::Accessory);
        let type_designation = r.ident("type_designation");
        let description = r.mltext("description");
        let unit = r
            .choice(
                "unit",
                &[
                    ("piece", OrderUnit::Piece),
                    ("m", OrderUnit::Metre),
                    ("set", OrderUnit::Set),
                ],
            )
            .unwrap_or_default();
        let test_data = r.flag("test_data");
        let tech_data = r.tech_data("tech_data");
        let mech = mech_cells(&mut r);
        // The solenoids a valve part declares (its fluid section)
        let mut solenoids = Vec::new();
        for s in r.list("solenoids") {
            match parse_ident("solenoids", s) {
                Ok(s) => solenoids.push(s),
                Err(e) => r.fail(e),
            }
        }
        if let Err(e) = r.finish() {
            cx.malformed(row, e);
            continue;
        }
        let (Some(manufacturer), Some(part_number)) = (manufacturer, part_number) else {
            continue;
        };
        keys.insert(row.key().to_owned(), ());
        heads.push((
            row,
            manufacturer,
            part_number,
            kind,
            accessory_kind,
            type_designation,
            description,
            unit,
            test_data,
            tech_data,
            mech,
            solenoids,
        ));
    }

    let mut cps = by_part(cx, part_cps, &keys);
    let mut tpls = by_part(cx, templates, &keys);
    let mut cable = by_part(cx, cores, &keys);
    let library = Id::<Library>::from_uuid(cx.project.as_uuid());
    // The manufacturers the emitted parts name, by name, with the source of the first part naming
    // each: one project-local manufacturer copy each, after the parts.
    let mut manufacturers: BTreeMap<String, (ew_mltext::Ident, String)> = BTreeMap::new();

    for (
        row,
        manufacturer,
        part_number,
        kind,
        accessory_kind,
        type_designation,
        description,
        unit,
        test_data,
        tech_data,
        mech,
        solenoids,
    ) in heads
    {
        let key = row.key().to_owned();
        // The enclosure section's plate part names another row of the table.
        let enclosure = match mech.enclosure {
            None => None,
            Some((size, plate)) => {
                if let Some(p) = plate.as_deref().filter(|p| !keys.contains_key(*p)) {
                    cx.unresolved(
                        row,
                        TablesSay::unknown_in(ew_interop_api::Thing::PART, p, "enclosure_plate"),
                    );
                    continue;
                }
                Some(EnclosureSection {
                    width: size.first().copied(),
                    height: size.get(1).copied(),
                    depth: size.get(2).copied(),
                    wall: None,
                    plate: plate.map(|p| LibRef {
                        library,
                        item: record_id::<LibItem>("parts", &p),
                        version_req: "*".into(),
                        extra: Default::default(),
                    }),
                    doors: Vec::new(),
                    edge_margin: None,
                    usable_depth: None,
                    extra: Default::default(),
                })
            }
        };
        // CP pattern.
        let mut pattern = BTreeMap::new();
        let mut cp_data = Vec::new();
        for crow in cps.remove(&key).unwrap_or_default() {
            let mut r = crow.reader();
            let idx = r.req_uint::<u16>("idx");
            let designation = r.req_ident("designation");
            let potential_role = r.choice("potential_role", ROLES);
            let level = r.uint::<u8>("level");
            let side = r.choice("side", SIDES);
            let clamp = clamp(&mut r, "clamp");
            if let Some(i) = idx
                && pattern.contains_key(&i)
            {
                r.fail(TablesSay::PatternIndexRepeats { index: i.into() });
            }
            if let Err(e) = r.finish() {
                cx.malformed(crow, e);
                continue;
            }
            let (Some(idx), Some(designation)) = (idx, designation) else {
                continue;
            };
            pattern.insert(
                idx,
                CpInfo {
                    idx,
                    designation: designation.clone(),
                    side: side.clone(),
                    clamp: clamp.clone(),
                },
            );
            cp_data.push(CpData {
                idx,
                designation,
                potential_role,
                output: None,
                level,
                side,
                clamp,
                clamp_type: None,
                csa_min: None,
                csa_max: None,
                max_conductors: None,
                twin_ferrule: false,
                face: None,
                extra: Default::default(),
            });
        }
        // Function templates, in `n` order.
        let mut template_rows = Vec::new();
        for trow in tpls.remove(&key).unwrap_or_default() {
            let mut r = trow.reader();
            let n = r.req_uint::<u32>("n");
            let fndef = r.req("fndef").map(str::to_owned);
            let main = r.flag("main");
            let list: Vec<&str> = r.list("cps");
            // a part without a CP pattern names none: its functions take their FnDef's CPs
            if list.is_empty() && !pattern.is_empty() {
                r.fail(TablesSay::TemplateCpsEmpty);
            }
            let mut idxs = Vec::new();
            for i in list {
                match i.parse::<u16>() {
                    Ok(i) if pattern.contains_key(&i) => idxs.push(i),
                    _ => r.fail(TablesSay::TemplateCpNotInPattern {
                        value: ew_interop_api::Datum::from_file(i),
                    }),
                }
            }
            if let Err(e) = r.finish() {
                cx.malformed(trow, e);
                continue;
            }
            let (Some(n), Some(fndef)) = (n, fndef) else {
                continue;
            };
            let Some(lib_ref) = cx.lib.fndef_ref(&fndef) else {
                cx.unresolved(trow, TablesSay::unknown(ew_interop_api::Thing::FNDEF, fndef));
                continue;
            };
            cx.used_lib.insert(fndef.clone());
            template_rows.push((n, fndef, main, idxs, lib_ref));
        }
        template_rows.sort_by_key(|t| t.0);
        // Cable cores, in `n` order.
        let mut core_rows = Vec::new();
        for crow in cable.remove(&key).unwrap_or_default() {
            let mut r = crow.reader();
            let n = r.req_uint::<u32>("n");
            let core = r.req_ident("core");
            let colour = r.colour("colour");
            let csa = r.csa("csa");
            let shield = r.flag("shield");
            let pair = r.uint::<u8>("pair");
            let foreign = r.take_foreign();
            if let Err(e) = r.finish() {
                cx.malformed(crow, e);
                continue;
            }
            let (Some(n), Some(core)) = (n, core) else {
                continue;
            };
            // No command edits a part copy yet: the finding carries no quick fix.
            cx.findings.foreign_colours(crow, foreign, None);
            core_rows.push((
                n,
                CableCore {
                    core,
                    colour,
                    csa,
                    shield,
                    pair,
                    extra: Default::default(),
                },
            ));
        }
        core_rows.sort_by_key(|c| c.0);

        let Ok(cp_pattern) = KeyedList::from_vec(cp_data) else {
            cx.malformed(row, TablesSay::PatternIndexesRepeat);
            continue;
        };
        let source = match &cx.part_source {
            Some(file) => file.clone(),
            None => format!("golden.table:{}", source_key("parts", &key)),
        };
        manufacturers
            .entry(manufacturer.as_str().to_owned())
            .or_insert_with(|| (manufacturer.clone(), source.clone()));
        let mut meta = ItemMeta {
            key: parse_ident("key", &key).ok(),
            licence: bootstrap_licence(cx),
            sources: vec![source],
            ..ItemMeta::default()
        };
        if test_data {
            for section in ["part", "cp_pattern", "function_template", "sections"] {
                meta.confidence.insert(section.into(), Confidence::Test);
            }
        }
        let item = Part {
            meta,
            kind,
            manufacturer: LibRef {
                library,
                item: record_id::<LibItem>("manufacturers", manufacturer.as_str()),
                version_req: "*".into(),
                extra: Default::default(),
            },
            part_number,
            type_designation,
            order_number: None,
            gtin: None,
            description,
            category: None,
            tech_data,
            free_props: KeyedList::default(),
            unit,
            cp_pattern,
            function_template: template_rows
                .iter()
                .map(|(_, _, main, idxs, lib_ref)| TemplateFn {
                    fndef: lib_ref.clone(),
                    main: *main,
                    cps: idxs.clone(),
                    symbol: None,
                    extra: Default::default(),
                })
                .collect(),
            mech: mech.mech,
            sections: PartSections {
                cable_cores: core_rows.into_iter().map(|c| c.1).collect(),
                plc: plc.remove(&key).map(|(_, section)| section),
                enclosure,
                rail: mech.rail.map(|profile| RailSection {
                    profile,
                    stock_length: None,
                    extra: Default::default(),
                }),
                mounting_plate: mech.plate.map(|s| PlateSection {
                    width: s.first().copied(),
                    height: s.get(1).copied(),
                    thickness: None,
                    extra: Default::default(),
                }),
                fluid: (!solenoids.is_empty()).then(|| FluidSection {
                    solenoids,
                    ..FluidSection::default()
                }),
                ..PartSections::default()
            },
            accessories: Vec::new(),
            alternatives: Vec::new(),
            configured: None,
            variants: Default::default(),
            macros: Vec::new(),
            box_: None,
            bus_symbol: None,
            accessory_kind,
            as_read: None,
            documents: Vec::new(),
            extra: Default::default(),
        };
        let item_id = record_id::<LibItem>("parts", &key);
        let copy = LibCopy {
            id: v5::lib_copy_id(library.as_uuid(), item_id.as_uuid()),
            v: 1,
            library_id: library,
            item_id,
            version: "1.0.0".into(),
            sha256: item_sha256(&item),
            item,
        };
        cx.parts.insert(
            key,
            PartInfo {
                id: copy.id,
                pattern,
                templates: template_rows
                    .into_iter()
                    .map(|(_, fndef, main, cps, _)| TemplateInfo { fndef, main, cps })
                    .collect(),
            },
        );
        cx.local_lib.push(LibDocument::Part(copy));
    }
    // The manufacturer master copies the parts name, project-local like them (
    // `item_id = v5(ns, "manufacturers|<name>")`), keyed and named by the name the table gives, in name order.
    for (name, (ident, source)) in manufacturers {
        let item = Manufacturer {
            meta: ItemMeta {
                licence: bootstrap_licence(cx),
                sources: vec![source],
                ..ItemMeta::default()
            },
            key: ident,
            name: ew_mltext::MlText::neutral(&name),
            aliases: Vec::new(),
            brands: Vec::new(),
            extra: Default::default(),
        };
        let item_id = record_id::<LibItem>("manufacturers", &name);
        cx.local_lib.push(LibDocument::Manufacturer(LibCopy {
            id: v5::lib_copy_id(library.as_uuid(), item_id.as_uuid()),
            v: 1,
            library_id: library,
            item_id,
            version: "1.0.0".into(),
            sha256: item_sha256(&item),
            item,
        }));
    }
    super::plc::report_unknown_parts(cx, plc);
}

/// The licence of a part or manufacturer copy: `CC0-1.0` for the CSV bootstrap (doc 07 §3.8); none for a
/// user's `ew import parts`, whose licence is the user's to state.
fn bootstrap_licence(cx: &Cx<'_>) -> Option<String> {
    cx.part_source.is_none().then(|| "CC0-1.0".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps() {
        assert_eq!(parse_clamp("", "b"), Ok(ClampKey::Clamp('b')));
        assert_eq!(parse_clamp("", "s1"), Ok(ClampKey::Shaft(1)));
        assert_eq!(parse_clamp("", "rail"), Ok(ClampKey::RailFoot));
        assert!(parse_clamp("", "B").is_err());
        assert!(parse_clamp("", "ab").is_err());
    }
}
