// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fluid 1.0 commands (doc 11 §4.3): `fluid.medium.edit`, `fluid.medium.define`, `fluid.tube.set`,
//! `fluid.length.set`, the `fluid` member of `project.settings.set` (its refusals of Fluid settings…), normaliser N-FL-5
//! (`tube_tags`), the tube table's `fields.set` paths of a line's fittings, `connection.draw`'s `copies`, `valve.add`'s
//! refusal of a PLC part and invariant EW-INV-025 (FI-06).
// A reader of ew-model's raw API (ADR-0001 amendment 2): the workspace clippy.toml guard does not apply here.
#![allow(clippy::disallowed_methods)]

use crate::common;

use common::*;
use ew_commands::commands::{
    AddValve, DefineMedium, EditMedium, MediumParam, SetLength, SetProjectSettings, SetTube, TubeField,
};
use ew_commands::{CmdError, Engine};
use ew_ids::Id;
use ew_mltext::MlText;
use ew_model::Model;
use ew_model::fixture::*;
use ew_schema::{
    Connection, ConnectionKind, Device, Discipline, Endpoint, FluidLine, FnDef, FnRole, Function, KeyedList,
    LengthSource, LibDocument, Medium, MediumDef, NumberSpec, Part, PartUse, Record, TubeMaterial, TubeSpec,
};
use ew_units::{Dec3, Nm};
use serde_json::json;

pub(crate) const PNEU: Id<FnDef> = id(0x7a00);
const DEV_A: Id<Device> = id(0x7a10);
const DEV_B: Id<Device> = id(0x7a11);
pub(crate) const FN_A: Id<Function> = id(0x7a20);
pub(crate) const FN_B: Id<Function> = id(0x7a21);
pub(crate) const LINE: Id<Connection> = id(0x7a30);
pub(crate) const LINE_2: Id<Connection> = id(0x7a31);
const TUBE_PART: Id<Part> = id(0x7a40);

/// A model with two pneumatic devices -?Q91 and -?Q92 (CPs "1", "2") joined by two fluid lines on page 102, a wire of
/// the mini project, and a tube part.
fn model() -> Model {
    model_with(Vec::new())
}

/// [`model`] with the library documents `extra`.
pub(crate) fn model_with(extra: Vec<LibDocument>) -> Model {
    let (p, mut records, _) = mini_project_parts();
    let mut lib = library();
    lib.extend(extra);
    let mut def = fndef(PNEU, &["1", "2"]);
    let cps = def
        .item
        .cps
        .iter()
        .cloned()
        .map(|mut c| {
            c.discipline = Discipline::Pneumatic;
            c
        })
        .collect();
    def.item.cps = KeyedList::from_vec(cps).expect("distinct CP indexes");
    lib.push(LibDocument::Fndef(def));
    lib.push(LibDocument::Part(part(TUBE_PART, "PUN-6X1")));
    for (dev, f, n) in [(DEV_A, FN_A, 91), (DEV_B, FN_B, 92)] {
        records.push(Record::Device(device(dev, "Q", n)));
        records.push(Record::Function(function(f, dev, PNEU, FnRole::Main)));
    }
    for (c, i) in [(LINE, 0), (LINE_2, 1)] {
        let mut line = connection(c, Some(PAGE_102), Endpoint::Cp(FN_A, i), Endpoint::Cp(FN_B, i));
        line.kind = ConnectionKind::Fluid(Box::default());
        records.push(Record::Connection(line));
    }
    Model::from_records(p, records, lib).expect("the fluid model")
}

/// A bulk command run through its preview.
fn bulk(e: &mut Engine, cmd: &dyn ew_commands::DynCommand) -> Result<ew_commands::Receipt, CmdError> {
    let p = e.preview(cmd)?;
    e.commit(p)
}

fn refusal(r: Result<ew_commands::Receipt, CmdError>) -> String {
    match r {
        Err(CmdError::Rejected { text, .. }) => text.english(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn line(e: &Engine, c: Id<Connection>) -> FluidLine {
    match &e.model().table::<Connection>().get(&c).expect("the line").kind {
        ConnectionKind::Fluid(l) => (**l).clone(),
        other => panic!("no fluid line: {other:?}"),
    }
}

fn air() -> MediumParam {
    MediumParam {
        name: MlText::neutral("compressed air 6 bar"),
        code: None,
        discipline: Discipline::Pneumatic,
        p_nom: Dec3::from_int(6).expect("6"),
        quality: None,
        t_range: None,
        colour: None,
        default_tube: TubeSpec::default(),
        line_kind_tubes: Vec::new(),
    }
}

/// A medium is made, changed and deleted with its definition points; an empty name and an electrical discipline are
/// refused in words.
#[test]
fn a_medium_is_made_changed_and_deleted_with_its_definitions() {
    let mut e = engine(model());
    let made = e
        .execute(&EditMedium {
            at: Vec::new(),
            medium: None,
            set: Some(air()),
        })
        .expect("a medium");
    let m: Id<Medium> = made.outcome.primary.expect("the medium").1.cast();
    let mut renamed = air();
    renamed.name = MlText::neutral("air 4 bar");
    e.execute(&EditMedium {
        at: Vec::new(),
        medium: Some(m),
        set: Some(renamed),
    })
    .expect("renamed");
    assert_eq!(
        e.model().table::<Medium>().get(&m).map(|x| x.name.clone()),
        Some(MlText::neutral("air 4 bar"))
    );
    e.execute(&DefineMedium {
        function: FN_A,
        idx: 0,
        medium: Some(m),
        also: Vec::new(),
    })
    .expect("defined");
    let gone = e
        .execute(&EditMedium {
            at: Vec::new(),
            medium: Some(m),
            set: None,
        })
        .expect("deleted");
    assert_eq!(
        gone.outcome
            .notices
            .iter()
            .map(ew_l10n::Text::english)
            .collect::<Vec<_>>(),
        ["deleted medium air 4 bar with 1 definition points"]
    );
    assert!(
        e.model().table::<MediumDef>().is_empty(),
        "the definition went with the medium"
    );
    let mut nameless = air();
    nameless.name = MlText::default();
    assert_eq!(
        refusal(e.execute(&EditMedium {
            at: Vec::new(),
            medium: None,
            set: Some(nameless)
        })),
        "enter a name for the medium"
    );
    let mut electrical = air();
    electrical.discipline = Discipline::Electrical;
    assert_eq!(
        refusal(e.execute(&EditMedium {
            at: Vec::new(),
            medium: None,
            set: Some(electrical)
        })),
        "a medium must be pneumatic, vacuum or hydraulic"
    );
}

/// FI-04: a definition point is a fluid port, at most one per port (a second replaces the first); without a medium the
/// definition goes.
#[test]
fn a_port_holds_one_medium_definition() {
    let mut e = engine(model());
    let m: Id<Medium> = e
        .execute(&EditMedium {
            at: Vec::new(),
            medium: None,
            set: Some(air()),
        })
        .unwrap()
        .outcome
        .primary
        .unwrap()
        .1
        .cast();
    let n: Id<Medium> = e
        .execute(&EditMedium {
            at: Vec::new(),
            medium: None,
            set: Some(air()),
        })
        .unwrap()
        .outcome
        .primary
        .unwrap()
        .1
        .cast();
    e.execute(&DefineMedium {
        function: FN_A,
        idx: 0,
        medium: Some(m),
        also: Vec::new(),
    })
    .unwrap();
    e.execute(&DefineMedium {
        function: FN_A,
        idx: 0,
        medium: Some(n),
        also: Vec::new(),
    })
    .unwrap();
    let defs: Vec<Id<Medium>> = e
        .model()
        .table::<MediumDef>()
        .iter()
        .map(|(_, d)| d.medium)
        .collect();
    assert_eq!(defs, [n]);
    e.execute(&DefineMedium {
        function: FN_A,
        idx: 0,
        medium: None,
        also: Vec::new(),
    })
    .unwrap();
    assert!(e.model().table::<MediumDef>().is_empty());
    assert_eq!(
        refusal(e.execute(&DefineMedium {
            function: FN_102G1,
            idx: 0,
            medium: Some(m),
            also: Vec::new(),
        })),
        "-102G1:L is not a fluid port"
    );
}

/// `fluid.tube.set` merges the values it sets into each line's overrides and resets the ones it names; FI-05 and a
/// wire are refused in words.
#[test]
fn tube_overrides_are_set_reset_and_checked() {
    let mut e = engine(model());
    let set = |spec: TubeSpec, reset: Vec<TubeField>| SetTube {
        lines: vec![LINE, LINE_2],
        set: spec,
        fitting_a: None,
        fitting_b: None,
        reset,
    };
    e.execute(&set(
        TubeSpec {
            od: Some(Nm(8_000_000)),
            material: Some(TubeMaterial::Pu),
            ..TubeSpec::default()
        },
        vec![],
    ))
    .expect("set");
    e.execute(&set(
        TubeSpec {
            id: Some(Nm(6_000_000)),
            ..TubeSpec::default()
        },
        vec![TubeField::Material],
    ))
    .expect("set and reset");
    let t = line(&e, LINE_2).tube;
    assert_eq!(
        (t.od, t.id, t.material),
        (Some(Nm(8_000_000)), Some(Nm(6_000_000)), None)
    );
    assert_eq!(
        refusal(e.execute(&set(
            TubeSpec {
                id: Some(Nm(9_000_000)),
                ..TubeSpec::default()
            },
            vec![]
        ))),
        "the outer diameter 8 mm must be larger than the inner diameter 9 mm"
    );
    let wire = e
        .model()
        .table::<Connection>()
        .iter()
        .find(|(_, c)| c.kind == ConnectionKind::Wire)
        .map(|(id, _)| *id)
        .expect("a wire");
    let r = e.execute(&SetTube {
        lines: vec![wire],
        set: TubeSpec::default(),
        fitting_a: None,
        fitting_b: None,
        reset: vec![],
    });
    assert!(refusal(r).ends_with("is not a tube"));
}

/// `fluid.length.set` sets a manual length or clears it; zero is refused in words.
#[test]
fn a_tube_length_is_manual_or_missing() {
    let mut e = engine(model());
    e.execute(&SetLength {
        lines: vec![LINE],
        length: Some(Nm(1_200_000_000)),
    })
    .unwrap();
    assert_eq!(line(&e, LINE).length, LengthSource::Manual(Nm(1_200_000_000)));
    e.execute(&SetLength {
        lines: vec![LINE],
        length: None,
    })
    .unwrap();
    assert_eq!(line(&e, LINE).length, LengthSource::Missing);
    assert_eq!(
        refusal(e.execute(&SetLength {
            lines: vec![LINE],
            length: Some(Nm(0))
        })),
        "a tube length must be larger than zero, not 0 mm"
    );
}

/// A fluid line drawn from `FN_A`'s connection point `a` to `FN_B`'s on page 102.
fn draw(e: &mut Engine, a: u16) -> Id<Connection> {
    let ends = |function| ew_commands::commands::EndpointParam::Cp { function, idx: a };
    let connect = ew_commands::commands::Connect {
        a: ends(FN_A),
        b: ends(FN_B),
        page: Some(PAGE_102),
        route: vec![],
        kind: ConnectionKind::Fluid(Box::default()),
        computed: false,
        dot: false,
        copies: Vec::new(),
    };
    e.execute(&connect)
        .expect("a line")
        .outcome
        .primary
        .unwrap()
        .1
        .cast()
}

/// The tag counter of line `c`.
fn counter(e: &Engine, c: Id<Connection>) -> Option<NumberSpec> {
    e.model().table::<Connection>().get(&c).map(|c| c.number.clone())
}

/// A project written before tubes were numbered (its fluid settings without `line_tags`) stays untagged (doc 11 §2.4
/// rule 4): a fluid line drawn in it gets no counter, and the lines it holds keep none.
#[test]
fn a_project_written_without_line_tags_keeps_its_fluid_lines_untagged() {
    let mut e = engine(model());
    assert_eq!(e.model().project().settings.fluid.line_tags, None);
    let new = draw(&mut e, 0);
    for c in [LINE, LINE_2, new] {
        assert_eq!(counter(&e, c), Some(NumberSpec::Unassigned), "{c:?}");
    }
}

/// The `fluid` settings take a default tube checked against FI-05. The step that turns the line-tag scheme
/// `page_counter` on numbers the lines drawn before, in ID order (doc 11 §2.4 rule 4); under it a new fluid line gets the
/// lowest counter free on its page (N-FL-5). `none` keeps the counters, and a new line has none; turned on again, only
/// the lines without one are numbered.
#[test]
fn the_line_tag_scheme_numbers_new_fluid_lines_per_page() {
    let mut e = engine(model());
    let settings = |v: serde_json::Value| SetProjectSettings {
        member: "fluid".into(),
        value: v,
        copies: Vec::new(),
    };
    assert_eq!(
        refusal(bulk(
            &mut e,
            &settings(json!({"default_tube": {"od": 4000000, "id": 6000000}}))
        )),
        "the outer diameter 4 mm must be larger than the inner diameter 6 mm"
    );
    bulk(
        &mut e,
        &settings(json!({"default_tube": {"od": 6000000, "id": 4000000, "material": "pu"}, "line_tags": "page_counter"})),
    )
    .expect("the fluid settings");
    assert_eq!(
        e.model().project().settings.fluid.default_tube.material,
        Some(TubeMaterial::Pu)
    );
    let new = draw(&mut e, 0);
    let n = |n: u32| Some(NumberSpec::Assigned(ew_schema::AssignedNumber::new(n)));
    assert_eq!(
        [LINE, LINE_2, new].map(|c| counter(&e, c)),
        [n(1), n(2), n(3)],
        "the lines drawn before numbered with the scheme"
    );
    bulk(&mut e, &settings(json!({"line_tags": "none"}))).unwrap();
    let plain = draw(&mut e, 1);
    assert_eq!(counter(&e, plain), Some(NumberSpec::Unassigned));
    assert_eq!(counter(&e, LINE), n(1), "none keeps the counters");
    bulk(&mut e, &settings(json!({"line_tags": "page_counter"}))).unwrap();
    assert_eq!(
        [LINE, LINE_2, new, plain].map(|c| counter(&e, c)),
        [n(1), n(2), n(3), n(4)]
    );
}

/// A refusal of `project.settings.set` at its place in the value, in English.
fn settings_refusal(r: Result<ew_commands::Receipt, CmdError>) -> (String, String) {
    match r {
        Err(CmdError::InvalidParams { path, text, .. }) => (path, text.english()),
        other => panic!("expected a refusal of the value, got {other:?}"),
    }
}

/// Fluid settings… refuses a cut allowance below 0, an estimate of 0 mm, and a pair of locations that has an estimate
/// already, in either order, naming the row that holds it; a pair of one location twice (Same location) and a removed
/// location stand.
#[test]
fn the_fluid_settings_refuse_a_negative_allowance_an_empty_estimate_and_a_pair_twice() {
    const FLD: Id<ew_schema::StructureNode> = id(0x7a70);
    let (p, mut records, _) = mini_project_parts();
    records.push(Record::StructureNode(structure_node(
        FLD,
        ew_rds::Aspect::Location,
        "FLD",
        None,
    )));
    let mut e = engine(Model::from_records(p, records, library()).expect("the model"));
    let set = |v: serde_json::Value| SetProjectSettings {
        member: "fluid".into(),
        value: v,
        copies: Vec::new(),
    };
    let estimate = |a: Id<ew_schema::StructureNode>, b: Id<ew_schema::StructureNode>, mm: i64| json!({"a": a.to_string(), "b": b.to_string(), "length": mm * 1_000_000});
    assert_eq!(
        settings_refusal(bulk(&mut e, &set(json!({"cut_allowance": -1})))),
        (
            "/value/cut_allowance".to_owned(),
            "The cut allowance must be 0 mm or more, such as 15.".to_owned()
        )
    );
    assert_eq!(
        settings_refusal(bulk(&mut e, &set(json!({"estimates": [estimate(LOC, FLD, 0)]})))),
        (
            "/value/estimates/0/length".to_owned(),
            "The estimate must be greater than 0 mm, such as 500.".to_owned()
        )
    );
    let twice =
        json!({"estimates": [estimate(LOC, FLD, 3000), estimate(LOC, LOC, 500), estimate(FLD, LOC, 400)]});
    assert_eq!(
        settings_refusal(bulk(&mut e, &set(twice))),
        (
            "/value/estimates/2".to_owned(),
            "+FLD and +J-E-2416 already have an estimate in row 1. Change that one.".to_owned()
        )
    );
    let removed: Id<ew_schema::StructureNode> = id(0x7a71);
    let good = json!({"cut_allowance": 15_000_000, "estimates": [estimate(LOC, FLD, 3000), estimate(LOC, LOC, 500), estimate(removed, FLD, 400)]});
    bulk(&mut e, &set(good)).expect("the settings");
    let fluid = &e.model().project().settings.fluid;
    assert_eq!(fluid.cut_allowance, Some(Nm(15_000_000)));
    assert_eq!(fluid.estimates.len(), 3);
}

/// A merge of locations moves the estimates that name the merged-away one onto the one that stays, in its own step:
/// +FLD into +CAB turns (+CAB, +FLD) into the length within +CAB and (+FLD, +UP) into (+CAB, +UP), the pair of row 3:
/// the first of the two stays, row 3 goes, and the merge says both. One undo gives the rows back.
#[test]
fn merging_locations_moves_the_estimates_and_keeps_a_pair_once() {
    let [cab, fld, up]: [Id<ew_schema::StructureNode>; 3] = [id(0x7a72), id(0x7a73), id(0x7a74)];
    let (p, mut records, _) = mini_project_parts();
    for (node, code) in [(cab, "CAB"), (fld, "FLD"), (up, "UP")] {
        records.push(Record::StructureNode(structure_node(
            node,
            ew_rds::Aspect::Location,
            code,
            None,
        )));
    }
    let mut e = engine(Model::from_records(p, records, library()).expect("the model"));
    let estimate = |a: Id<ew_schema::StructureNode>, b: Id<ew_schema::StructureNode>, mm: i64| json!({"a": a.to_string(), "b": b.to_string(), "length": mm * 1_000_000});
    let value =
        json!({"estimates": [estimate(cab, fld, 3000), estimate(fld, up, 2000), estimate(cab, up, 4000)]});
    let set = SetProjectSettings {
        member: "fluid".into(),
        value,
        copies: Vec::new(),
    };
    bulk(&mut e, &set).expect("the estimates");
    let rows = |e: &Engine| {
        let fluid = &e.model().project().settings.fluid;
        (fluid.estimates.iter())
            .map(|r| (r.a, r.b, r.length))
            .collect::<Vec<_>>()
    };
    let before = rows(&e);
    let merge = ew_commands::commands::MergeStructureNodes {
        from: fld,
        into: cab,
        keep_alias: true,
    };
    let merged = bulk(&mut e, &merge).expect("the merge");
    assert_eq!(
        rows(&e),
        [(cab, cab, Nm::from_mm(3000)), (cab, up, Nm::from_mm(2000))]
    );
    let said: Vec<String> = (merged.outcome.notices.iter()).map(|n| n.english()).collect();
    assert_eq!(
        said,
        [
            "the estimated lengths of +FLD now apply to +CAB",
            "estimated length row 3 is deleted because it now has the same pair as row 2"
        ]
    );
    e.undo(&ew_commands::Origin::Gui).expect("undo");
    assert_eq!(rows(&e), before, "one undo gives the rows back");
}

/// The tube table's Fitting at From and Fitting at To cells: `fields.set` of `fitting_a` and `fitting_b` on a fluid line sets the
/// fitting at that end, `null` takes it off; a part the project does not hold is not found, and a wire refuses both.
#[test]
fn a_lines_fittings_are_set_and_cleared_by_their_cells() {
    let fitting: Id<Part> = id(0x7a60);
    let mut e = engine(model_with(vec![LibDocument::Part(part(fitting, "FIT-G18-6"))]));
    let set = |path: &str, value: serde_json::Value| {
        set_fields(
            ew_commands::commands::KindName::Connection,
            LINE.cast(),
            path,
            value,
        )
    };
    e.execute(&set("fitting_a", json!({"copy": fitting.to_string()})))
        .expect("fitting a");
    e.execute(&set("fitting_b", json!({"copy": fitting.to_string()})))
        .expect("fitting b");
    let ends = |e: &Engine| {
        let l = line(e, LINE);
        (l.fitting_a.map(|p| p.copy), l.fitting_b.map(|p| p.copy))
    };
    assert_eq!(ends(&e), (Some(fitting), Some(fitting)));
    e.execute(&set("fitting_a", serde_json::Value::Null))
        .expect("fitting a cleared");
    assert_eq!(ends(&e), (None, Some(fitting)));
    not_found(e.execute(&set("fitting_a", json!({"copy": id::<Part>(0x7a61).to_string()}))));
    let wire = e
        .model()
        .table::<Connection>()
        .iter()
        .find(|(_, c)| matches!(c.kind, ConnectionKind::Wire))
        .map(|(id, _)| *id)
        .expect("a wire");
    let r = e.execute(&set_fields(
        ew_commands::commands::KindName::Connection,
        wire.cast(),
        "fitting_b",
        json!({"copy": fitting.to_string()}),
    ));
    assert!(refusal(r).ends_with("is not a tube"));
}

/// `connection.draw` embeds its `copies` first, in the same step: a tube drawn with a library's tube part brings the
/// part, and undo takes both away (doc 11 §2.4 rule 2).
#[test]
fn a_tube_drawn_with_a_library_part_embeds_it_in_its_step() {
    let tube = lib_part(0xf657_0000, 0x0001, "TUB-LIB-4");
    let copy = tube.id;
    let mut v = serde_json::to_value(LibDocument::Part(tube)).expect("a library document");
    let doc = LibDocument::from_value(v.clone()).expect("a library document");
    let hash = ew_format::library_copy_hash(&doc).expect("a known kind");
    v["sha256"] = json!(format!(
        "sha256:{}",
        hash.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ));
    let mut e = engine(model());
    let kind = ConnectionKind::Fluid(Box::new(FluidLine {
        tube: TubeSpec {
            part: Some(ew_schema::PartRef::new(copy)),
            ..TubeSpec::default()
        },
        ..FluidLine::default()
    }));
    let draw = ew_commands::commands::Connect {
        a: cp_param(FN_A, 0),
        b: cp_param(FN_B, 1),
        page: Some(PAGE_102),
        route: vec![],
        kind,
        computed: false,
        dot: false,
        copies: vec![v],
    };
    let new: Id<Connection> = made(e.execute(&draw).expect("the tube with its part"));
    assert_eq!(line(&e, new).tube.part.map(|p| p.copy), Some(copy));
    assert!(e.model().table::<ew_schema::LibCopy<Part>>().get(&copy).is_some());
    e.undo(&ew_commands::Origin::Gui).expect("undo");
    assert!(e.model().table::<ew_schema::LibCopy<Part>>().get(&copy).is_none());
}

/// `valve.add` refuses a part with a PLC section, which normaliser N0 would attach to a station.
#[test]
fn valve_add_refuses_a_plc_module_part() {
    let mut module_part = part(id(0x7a50), "MODULE-4");
    module_part.item.sections.plc =
        Some(serde_json::from_value(json!({"role": "module", "positions": {"count": 4}})).unwrap());
    let mut e = engine(model_with(vec![LibDocument::Part(module_part)]));
    let r = e.execute(&AddValve {
        module: DEV_A,
        position: None,
        part: PartUse {
            part: ew_schema::PartRef::new(id(0x7a50)),
            qty: Dec3::ONE,
            added: None,
            extra: Default::default(),
        },
        letter: None,
        fndef: None,
        structure: Default::default(),
    });
    assert_eq!(
        refusal(r),
        "part MODULE-4 is a PLC station or module, not a valve. Add it as a module of the valve terminal."
    );
}

/// On the other path that makes a valve: `valve.set_occupancy` refuses a PLC part for a new valve as `valve.add`
/// does, and makes nothing.
#[test]
fn valve_set_occupancy_refuses_a_plc_module_part() {
    let mut module_part = part(id(0x7a50), "MODULE-4");
    module_part.item.sections.plc =
        Some(serde_json::from_value(json!({"role": "module", "positions": {"count": 4}})).unwrap());
    let mut sub_base = part(id(0x7a51), "SUB-BASE-4");
    sub_base.item.sections.fluid = Some(serde_json::from_value(json!({"positions": 4})).unwrap());
    let mut e = engine(model_with(vec![
        LibDocument::Part(module_part),
        LibDocument::Part(sub_base),
    ]));
    e.execute(&ew_commands::commands::SetFields {
        kind: ew_commands::commands::KindName::Device,
        targets: vec![DEV_A.cast()],
        path: "parts".into(),
        value: json!([{"part": {"copy": id::<Part>(0x7a51)}, "qty": "1"}]),
        copies: Vec::new(),
    })
    .expect("DEV_A has four valve positions");
    let devices = e.model().table::<Device>().len();
    let r = e.execute(&ew_commands::commands::SetValveOccupancy {
        module: DEV_A,
        position: 1,
        occupancy: ew_commands::commands::OccupancyParam::Valve {
            state: ew_commands::commands::ValveStateParam::Used,
            part: Some(id(0x7a50)),
            part_variant: None,
        },
        copies: Vec::new(),
    });
    assert_eq!(
        refusal(r),
        "part MODULE-4 is a PLC station or module, not a valve. Add it as a module of the valve terminal."
    );
    assert_eq!(e.model().table::<Device>().len(), devices, "no valve is made");
}

/// EW-INV-025 (FI-06): a `drives` link to an ancestor of its device is refused on the edit path, here by a parent set
/// under an existing link.
#[test]
fn a_drives_link_to_an_ancestor_fails_ew_inv_025() {
    let mut e = engine(model());
    e.execute(&ew_commands::commands::LinkDevices {
        from: DEV_A,
        to: DEV_B,
        kind: ew_schema::DeviceLinkKind::Drives,
        at: None,
    })
    .expect("the link");
    let r = e.execute(&ew_commands::commands::AttachChildren {
        parent: DEV_B,
        children: vec![serde_json::from_value(json!({"device": DEV_A.to_string()})).expect("a child")],
        swap: false,
    });
    match r {
        Err(CmdError::Model(ew_model::ModelError::Invariant { id, .. }, _)) => assert_eq!(id, "EW-INV-025"),
        other => panic!("expected EW-INV-025, got {other:?}"),
    }
}
