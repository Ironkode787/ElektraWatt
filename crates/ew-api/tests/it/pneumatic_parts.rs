// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pneumatic parts by kind (doc 07 §5.14), made in Parts with made-up makers and numbers: a cylinder's sizes read from
//! its type, a valve's coils following its function, the sheet a device's function opens, and what a valve of one's
//! own writes and keeps where it replaces the sample's valve.

use crate::parts_place::{run, sample_with_my_parts};

use ew_api::{AssignMode, Session};
use ew_ids::{Id, Uuid};
use ew_schema::{ContactKind, Endpoint, FnDef, Function, LibRef};

/// The device tagged `tag`.
fn device(s: &Session, tag: &str) -> Id<ew_schema::Device> {
    Id::from_uuid(
        s.resolve_reference(tag)
            .unwrap_or_else(|_| panic!("no device {tag}")),
    )
}

/// The functions of `device` whose definition is of contact kind `kind`, by ID.
fn functions(s: &Session, device: Id<ew_schema::Device>, kind: &ContactKind) -> Vec<Id<Function>> {
    let q = s.query();
    let mut out: Vec<Id<Function>> = (q.idx().functions_of_device(device))
        .filter(|f| {
            (q.functions().get(*f))
                .and_then(|f| q.fndefs().get(f.def))
                .is_some_and(|d| d.item.contact_kind == *kind)
        })
        .collect();
    out.sort();
    out
}

/// The connections at the port `port` of function `f`, each with its other end.
fn tubes_at(s: &Session, f: Id<Function>, port: &str) -> Vec<(Uuid, Endpoint)> {
    let q = s.query();
    let func = q.functions().get(f).expect("the function");
    let def = q.fndefs().get(func.def).expect("its definition");
    let idx = (def.item.cps.iter())
        .find(|c| c.designation.as_str() == port)
        .map(|c| c.idx)
        .unwrap_or_else(|| panic!("no port {port}"));
    let here = Endpoint::Cp(f, idx);
    (q.connections().iter())
        .filter_map(|(id, c)| match (&c.a, &c.b) {
            (a, b) if *a == here => Some((id.as_uuid(), b.clone())),
            (a, b) if *b == here => Some((id.as_uuid(), a.clone())),
            _ => None,
        })
        .collect()
}

/// Proofs 4 and 5 of doc 07 §5.14: a 5/2 valve for a terminal with two solenoids, made from its card, is saved with its
/// solenoids 14 and 12; the sample's valve replaced by it everywhere (§5.14.4), -201K1-Q1 keeps its ID, its position
/// on the terminal, its symbol's place on 201 and its tubes at ports 2 and 4, is drawn with the new valve's symbol in
/// that place and has both coils (N-FL-1).
#[test]
fn a_valve_replaced_by_another_valve_function_keeps_its_place_and_its_tubes() {
    let tmp = ew_testdir::Tmp::new("pneumatic-replace");
    let mut s = sample_with_my_parts(&tmp);
    let start = ew_api::parts::start_named("terminal_valve").expect("its card");
    let mut sheet = s.start_sheet(start).expect("a valve for a terminal");
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "VX-52-2"),
        ("pieces[0].what", "ew.fn.valve-5-2-sol-sol"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    let made = s.new_part_command(&sheet).expect("its command");
    run(&mut s, &made.command);
    let (copy, new_ref) = {
        let q = s.query();
        let (id, c) = (q.parts().iter())
            .find(|(_, c)| c.item.part_number.as_str() == "VX-52-2")
            .expect("the project holds it");
        let solenoids: Vec<&str> = (c.item.sections.fluid.as_ref())
            .map(|f| f.solenoids.iter().map(|s| s.as_str()).collect())
            .unwrap_or_default();
        assert_eq!(solenoids, ["14", "12"], "Save writes its solenoids");
        let r: LibRef = serde_json::from_value(serde_json::json!({
            "library": c.library_id.as_uuid().to_string(),
            "item": c.item_id.as_uuid().to_string(),
            "version_req": "*",
        }))
        .unwrap();
        (id.as_uuid(), r)
    };

    let q1 = device(&s, "-201K1-Q1");
    let [valve] = functions(&s, q1, &ContactKind::Valve)[..] else {
        panic!("one valve function")
    };
    let (position, from, rep_before, tubes) = {
        let q = s.query();
        let d = q.devices().get(q1).expect("the valve");
        let [rep] = q.idx().reps_of_function(valve).collect::<Vec<_>>()[..] else {
            panic!("the valve drawn once")
        };
        let r = q.reps().get(rep).expect("its representation").clone();
        let tubes = [tubes_at(&s, valve, "2"), tubes_at(&s, valve, "4")];
        (d.position, d.parts[0].part.copy.as_uuid(), r, tubes)
    };
    assert!(tubes.iter().all(|t| t.len() == 1), "{tubes:?}");
    let users: Vec<Uuid> = (s.query().devices().iter())
        .filter(|(_, d)| d.parts.iter().any(|u| u.part.copy.as_uuid() == from))
        .map(|(id, _)| id.as_uuid())
        .collect();
    let cmd = s
        .assign_part(
            &users,
            &new_ref,
            AssignMode::ReplaceEverywhere { from },
            ew_units::Dec3::ONE,
        )
        .expect("Replace in this project");
    run(&mut s, &cmd);

    let q = s.query();
    let d = q.devices().get(q1).expect("the valve keeps its ID");
    assert_eq!(d.parts[0].part.copy.as_uuid(), copy);
    assert_eq!(d.position, position, "its position on the terminal");
    assert_eq!(
        functions(&s, q1, &ContactKind::Valve),
        [valve],
        "its valve function"
    );
    let new_def: Id<FnDef> = q.functions().get(valve).expect("the valve function").def;
    assert_eq!(
        q.fndefs()
            .get(new_def)
            .and_then(|d| d.item.meta.key.as_ref().map(|k| k.as_str().to_owned()))
            .as_deref(),
        Some("ew.fn.valve-5-2-sol-sol")
    );
    let rep = q.reps().get(rep_before.id).expect("its representation");
    assert_eq!(rep.pos, rep_before.pos, "its symbol's place");
    assert_eq!(rep.page, rep_before.page);
    let symbol = q.symbols().get(rep.symbol).expect("its symbol, held");
    let draws: Id<FnDef> = ew_ids::v5::lib_copy_id(
        symbol.item.fndef.library.as_uuid(),
        symbol.item.fndef.item.as_uuid(),
    );
    assert_eq!(draws, new_def, "drawn with the new valve's symbol");
    assert_eq!(
        [tubes_at(&s, valve, "2"), tubes_at(&s, valve, "4")],
        tubes,
        "its tubes at 2 and 4"
    );
    assert_eq!(functions(&s, q1, &ContactKind::Coil).len(), 2, "both coils");
}

/// The paths of a cylinder's piston and stroke on the sheet.
const PISTON: &str = "sections.fluid.cylinder.piston";
const STROKE: &str = "sections.fluid.cylinder.stroke";

/// Rule 4 of doc 07 §5.14.3: a type that reads nothing empties the sizes the type before it read, so none stands
/// unmarked; a size typed otherwise stays.
#[test]
fn a_type_that_reads_nothing_empties_what_the_type_before_it_read() {
    let s = crate::common::new_project(11);
    let start = ew_api::parts::start_named("cylinder").expect("cylinder");
    let sizes = |d: &ew_api::PartSheet| (d.text(PISTON).to_owned(), d.text(STROKE).to_owned());
    let mut c = s.start_sheet(start).expect("a cylinder");
    s.set_draft_field(&mut c, "type_designation", "CY-40-250-X")
        .unwrap();
    s.set_draft_field(&mut c, PISTON, "45").unwrap();
    s.set_draft_field(&mut c, "type_designation", "AB40-250").unwrap();
    assert_eq!(sizes(&c), ("45".to_owned(), String::new()));
}

/// Proof 1 of doc 07 §5.14.3: a cylinder typed CY-40-250-X reads piston 40 and stroke 250, each marked as read; another
/// type, CY-50-80-X, is followed; a piston typed 45 stays under another type, marked with what the type reads;
/// AB40-250 reads nothing and says how a type is read; a gripper reads nothing.
#[test]
fn a_cylinder_reads_its_piston_and_stroke_from_its_type() {
    let s = crate::common::new_project(11);
    let start = |name| ew_api::parts::start_named(name).expect(name);
    let sizes = |d: &ew_api::PartSheet| (d.text(PISTON).to_owned(), d.text(STROKE).to_owned());
    let says = |d: &ew_api::PartSheet, path| d.type_says(path).map(|t| t.english());
    let mut c = s.start_sheet(start("cylinder")).expect("a cylinder");
    s.set_draft_field(&mut c, "type_designation", "CY-40-250-X")
        .unwrap();
    assert_eq!(sizes(&c), ("40".to_owned(), "250".to_owned()));
    assert_eq!(
        says(&c, PISTON).as_deref(),
        Some("Its type CY-40-250-X reads the same.")
    );
    s.set_draft_field(&mut c, "type_designation", "CY-50-80-X")
        .unwrap();
    assert_eq!(sizes(&c), ("50".to_owned(), "80".to_owned()));
    s.set_draft_field(&mut c, PISTON, "45").unwrap();
    s.set_draft_field(&mut c, "type_designation", "CY-63-100-X")
        .unwrap();
    assert_eq!(sizes(&c), ("45".to_owned(), "100".to_owned()));
    assert_eq!(
        says(&c, PISTON).as_deref(),
        Some("The type CY-63-100-X is read as 63 mm.")
    );
    let mut none = s.start_sheet(start("cylinder")).expect("a cylinder");
    s.set_draft_field(&mut none, "type_designation", "AB40-250")
        .unwrap();
    assert_eq!(sizes(&none), (String::new(), String::new()));
    assert!(says(&none, PISTON).is_some_and(|t| t.contains("series-piston-stroke")));
    let mut gripper = s.start_sheet(start("gripper")).expect("a gripper");
    s.set_draft_field(&mut gripper, "type_designation", "CY-40-250-X")
        .unwrap();
    assert!(gripper.text(PISTON).is_empty() && gripper.type_reading().is_none());
}

/// R2-24 and doc 07 §5.14.3 rules 5-6: a copied or reopened cylinder follows a new type while its sizes hold what
/// the previous type read, keeps a value typed by hand, and marks matching sizes with "Its type … reads the same."
/// (true whether the value was filled from the type or copied/opened).
#[test]
fn a_copied_or_reopened_cylinder_follows_its_new_type_and_says_reads_the_same() {
    let mut s = crate::common::new_project(11);
    let start = ew_api::parts::start_named("cylinder").expect("cylinder");
    let sizes = |d: &ew_api::PartSheet| (d.text(PISTON).to_owned(), d.text(STROKE).to_owned());
    let says = |d: &ew_api::PartSheet, path| d.type_says(path).map(|t| t.english());

    // Make and save an own cylinder CY-32-100-X.
    let mut own = s.start_sheet(start).expect("cylinder sheet");
    s.set_draft_field(&mut own, "manufacturer", "Example").unwrap();
    s.set_draft_field(&mut own, "part_number", "EX-CYL-32-100")
        .unwrap();
    s.set_draft_field(&mut own, "type_designation", "CY-32-100-X")
        .unwrap();
    assert_eq!(sizes(&own), ("32".to_owned(), "100".to_owned()));
    assert_eq!(
        says(&own, PISTON).as_deref(),
        Some("Its type CY-32-100-X reads the same.")
    );
    let made = s.new_part_command(&own).expect("save own cylinder");
    run(&mut s, &made.command);
    let saved_id = s
        .query()
        .parts()
        .iter()
        .find(|(_, p)| p.item.part_number.as_str() == "EX-CYL-32-100")
        .map(|(id, _)| id.as_uuid())
        .expect("saved own cylinder");

    // Another like it: changing Type to CY-50-80-X updates both sizes.
    let saved_sheet = s.part_draft(saved_id).expect("reopen saved cylinder");
    let mut copied = s.new_part_draft_copying(&saved_sheet).expect("copy cylinder");
    assert_eq!(sizes(&copied), ("32".to_owned(), "100".to_owned()));
    s.set_draft_field(&mut copied, "type_designation", "CY-50-80-X")
        .unwrap();
    assert_eq!(sizes(&copied), ("50".to_owned(), "80".to_owned()));
    assert_eq!(
        says(&copied, PISTON).as_deref(),
        Some("Its type CY-50-80-X reads the same.")
    );
    assert_eq!(
        says(&copied, STROKE).as_deref(),
        Some("Its type CY-50-80-X reads the same.")
    );

    // Reopening the part's own sheet and giving it CY-63-250-X follows the new type too.
    let mut reopened = s.part_draft(saved_id).expect("reopen own cylinder");
    assert_eq!(
        says(&reopened, PISTON).as_deref(),
        Some("Its type CY-32-100-X reads the same.")
    );
    s.set_draft_field(&mut reopened, "type_designation", "CY-63-250-X")
        .unwrap();
    assert_eq!(sizes(&reopened), ("63".to_owned(), "250".to_owned()));

    // A value typed by hand is kept when Type changes again, while the untouched size follows.
    s.set_draft_field(&mut reopened, PISTON, "45").unwrap();
    s.set_draft_field(&mut reopened, "type_designation", "CY-80-120-X")
        .unwrap();
    assert_eq!(sizes(&reopened), ("45".to_owned(), "120".to_owned()));
    assert_eq!(
        says(&reopened, PISTON).as_deref(),
        Some("The type CY-80-120-X is read as 80 mm.")
    );
    assert_eq!(
        says(&reopened, STROKE).as_deref(),
        Some("Its type CY-80-120-X reads the same.")
    );

    // Cloned from EW-GEN-CYL-3 (sizes 32 and 100, type reads nothing): typing EX-CLAMP-32-100 marks the matching
    // sizes truthfully ("reads the same") and a subsequent EX-CLAMP-50-80 follows to 50 and 80.
    let sample = crate::common::sample();
    let cyl_id = sample
        .query()
        .parts()
        .iter()
        .find(|(_, p)| p.item.part_number.as_str() == "EW-GEN-CYL-3")
        .map(|(id, _)| id.as_uuid())
        .expect("EW-GEN-CYL-3");
    let origin = sample.part_draft(cyl_id).expect("EW-GEN-CYL-3 draft");
    let mut cloned = sample
        .new_part_draft_copying(&origin)
        .expect("clone starter cylinder");
    sample
        .set_draft_field(&mut cloned, "part_number", "EX-CLAMP-32-100")
        .unwrap();
    assert_eq!(
        says(&cloned, PISTON).as_deref(),
        Some("Its type EX-CLAMP-32-100 reads the same.")
    );
    sample
        .set_draft_field(&mut cloned, "part_number", "EX-CLAMP-50-80")
        .unwrap();
    assert_eq!(sizes(&cloned), ("50".to_owned(), "80".to_owned()));
}

/// Rule 4: a stand-alone valve's coil pieces follow its function: a 5/2 valve with two solenoids has two coils and
/// shows Solenoids 14, 12; back to one solenoid, one coil and 14.
#[test]
fn a_valve_s_coils_follow_its_function() {
    let s = crate::common::new_project(12);
    let mut v = s
        .start_sheet(ew_api::parts::start_named("valve").expect("valve"))
        .expect("a valve");
    let coils = |d: &ew_api::PartSheet| {
        (d.pieces.iter())
            .filter(|p| p.what == ew_schema::starter::FN_VALVE_COIL)
            .count()
    };
    assert_eq!(coils(&v), 1);
    s.set_draft_field(&mut v, "pieces[0].what", "ew.fn.valve-5-2-sol-sol")
        .unwrap();
    assert_eq!((coils(&v), v.solenoids_shown().as_deref()), (2, Some("14, 12")));
    s.set_draft_field(&mut v, "pieces[0].what", "ew.fn.valve-5-2-sol-spring")
        .unwrap();
    assert_eq!((coils(&v), v.solenoids_shown().as_deref()), (1, Some("14")));
}

/// Rule 11: Choose part…'s New part… on a device of a pneumatic function opens its card's sheet with the device's
/// function and symbol as the first piece: the sample's cylinder -201M1 a cylinder, its valve -201K1-Q1 on the
/// terminal a valve for a terminal; on a circuit breaker it opens nothing of its own.
#[test]
fn a_part_for_a_device_starts_from_its_function() {
    use ew_derive::part_fields::PneuKind;
    let s = crate::common::sample();
    let main = |tag: &str| -> Uuid {
        let q = s.query();
        let d = device(&s, tag);
        let f = (q.idx().functions_of_device(d).into_iter())
            .find(|f| {
                q.functions()
                    .get(*f)
                    .is_some_and(|f| f.role == ew_schema::FnRole::Main)
            })
            .expect("its main function");
        f.as_uuid()
    };
    let cylinder = s
        .new_part_for_function(main("-201M1"))
        .expect("a pneumatic function")
        .expect("its sheet");
    assert_eq!(cylinder.pneumatic_kind(), Some(PneuKind::Cylinder));
    // Its function, drawn with the starter's symbol, which the empty address names.
    let key = {
        let q = s.query();
        let f = q
            .functions()
            .get(Id::from_uuid(main("-201M1")))
            .expect("its function");
        let d = q.fndefs().get(f.def).expect("its definition");
        d.item.meta.key.as_ref().map(|k| k.as_str().to_owned())
    };
    assert_eq!(Some(cylinder.pieces[0].what.clone()), key);
    assert_eq!(
        cylinder.pieces[0].symbol, "",
        "the device's symbol, the starter's"
    );
    let valve = s
        .new_part_for_function(main("-201K1-Q1"))
        .expect("a pneumatic function")
        .expect("its sheet");
    assert_eq!(valve.pneumatic_kind(), Some(PneuKind::TerminalValve));
    assert!(s.new_part_for_function(main("-101F1")).is_none());
}

/// §5.14.1: the table Ports' columns follow the kind: a cylinder's are its port, what it is, its push-in size and its
/// thread; a valve's add the standard nominal flow rate; a valve terminal's the position, and no flow. Rule 6: the
/// sheet's picture and What it is draw a pneumatic piece by its fluid symbol.
#[test]
fn the_ports_columns_follow_the_kind_and_a_cylinder_is_pictured() {
    const PORTS: &str = "sections.fluid.ports";
    let s = crate::common::new_project(13);
    let columns = |start: &str| -> Vec<&'static str> {
        let d = s
            .start_sheet(ew_api::parts::start_named(start).expect(start))
            .expect("its sheet");
        let table = d.tables.iter().find(|t| t.path == PORTS).expect("Ports");
        (table.columns.iter())
            .map(|(m, _)| *m)
            .filter(|m| d.shows_column(PORTS, m))
            .collect()
    };
    assert_eq!(
        columns("cylinder"),
        ["designation", "connection", "push_in_od", "thread"]
    );
    assert_eq!(
        columns("valve"),
        ["designation", "connection", "push_in_od", "qn", "thread"]
    );
    assert_eq!(
        columns("valve_terminal"),
        ["designation", "position", "connection", "push_in_od", "thread"]
    );
    let cylinder = s
        .start_sheet(ew_api::parts::start_named("cylinder").expect("cylinder"))
        .expect("its sheet");
    assert!(s.part_schematic(&s.sheet_part(&cylinder), None).is_some());
    // What it is draws a pneumatic piece beside its words by its fluid symbol, an electrical piece by none.
    let shape = ew_api::output::pneumatic_piece_shape;
    assert!(shape("ew.fn.valve-5-2-sol-spring").is_some() && shape("ew.fn.cylinder-double-acting").is_some());
    assert!(shape("ew.fn.coil").is_none());
}

/// Doc 11 §2.8 rules 25 to 27, on a flow control of one's own typed port by port: Connection reads what the sizes say
/// until it is chosen; a size another word reads does not apply and keeps what it holds; the line under the table names
/// the port that goes in; a word without its size is what the part lacks; the barb's size has its column once a port is
/// one; and the part written holds what was typed alone.
#[test]
fn a_flow_control_of_ones_own_says_port_by_port_what_it_is() {
    const PORTS: &str = "sections.fluid.ports";
    let s = crate::common::new_project(15);
    let mut d = s
        .start_sheet(ew_api::parts::start_named("flow").expect("flow"))
        .expect("its sheet");
    let set = |d: &mut ew_api::PartSheet, field: &str, value: &str| {
        s.set_draft_field(d, field, value)
            .unwrap_or_else(|e| panic!("{field}: {e:?}"));
        s.reread(d);
    };
    set(&mut d, "part_number", "OWN-FCV-7");
    set(&mut d, "pieces[0].what", "ew.fn.flow-control-one-way");
    let cell = |row: usize, member: &str| format!("{PORTS}[{row}].{member}");
    assert_eq!(d.port_read_as(0), None, "nothing tells it");
    set(&mut d, &cell(0, "push_in_od"), "6");
    set(&mut d, &cell(1, "thread"), "G1/8");
    assert_eq!(d.port_read_as(0).as_deref(), Some("push_in"));
    assert_eq!(d.port_read_as(1).as_deref(), Some("internal_thread"));
    assert!(
        d.port_cell_applies(0, "thread"),
        "a row that says nothing takes any size"
    );
    assert_eq!(d.ports_that_go_in(), []);

    set(&mut d, &cell(1, "connection"), "external_thread");
    assert_eq!(d.port_read_as(1), None);
    assert!(d.port_cell_applies(1, "thread") && !d.port_cell_applies(1, "push_in_od"));
    let lines: Vec<String> = d.ports_that_go_in().iter().map(ew_api::Text::english).collect();
    assert_eq!(
        lines,
        ["Port 2 screws directly into the port of another part. No tube or fitting is listed for it."]
    );
    let part = s.sheet_part(&d);
    let ports = &part.sections.fluid.as_ref().expect("its ports").ports;
    assert_eq!(ports[0].connection, None, "the greyed reading is not written");
    assert_eq!(
        ports[1].connection,
        Some(ew_schema::PortConnection::ExternalThread)
    );

    let lacks = |d: &ew_api::PartSheet| -> Vec<String> {
        ew_derive::part_fields::lacks(&s.sheet_part(d), &ew_derive::part_fields::Pieces::default())
            .iter()
            .filter(|l| l.port.is_some())
            .map(|l| l.text().english())
            .collect()
    };
    assert_eq!(lacks(&d), Vec::<String>::new());
    set(&mut d, &cell(1, "thread"), "");
    assert_eq!(
        lacks(&d),
        ["Port 2 has an external thread and its Port thread is empty."]
    );
    assert!(!d.shows_column(PORTS, "barb_id"));
    set(&mut d, &cell(0, "connection"), "barb");
    assert!(d.shows_column(PORTS, "barb_id") && !d.port_cell_applies(0, "push_in_od"));
    let ports = d.table(PORTS).expect("Ports");
    let push_in = ports.columns.iter().position(|(m, _)| *m == "push_in_od");
    assert_eq!(
        ports.rows[0][push_in.expect("the column")],
        "6",
        "kept, though it is not read"
    );
    assert_eq!(
        lacks(&d),
        [
            "Port 1 is a barb for a tube and has no size under Barb for a tube of (inside).",
            "Port 2 has an external thread and its Port thread is empty.",
        ]
    );
}

/// Doc 11 §2.8 rules 21 and 28, on fittings of one's own: a union and a T are typed by their further tubes, with a
/// space or a comma and a space between two sizes, and lack no thread; a comma alone could be one size or two and is
/// refused in words, as is a size of zero; a stem has a diameter of its own and no thread to lack.
#[test]
fn a_union_and_a_t_lack_no_thread() {
    const FITTING: &str = "sections.fluid.fitting";
    let s = crate::common::new_project(16);
    let start = || {
        s.start_sheet(ew_api::parts::start_named("fitting").expect("fitting"))
            .expect("its sheet")
    };
    let set = |d: &mut ew_api::PartSheet, field: &str, value: &str| {
        let done = s.set_draft_field(d, &format!("{FITTING}.{field}"), value);
        s.reread(d);
        done
    };
    let lacks = |d: &ew_api::PartSheet| -> Vec<&'static str> {
        (ew_derive::part_fields::lacks(&s.sheet_part(d), &ew_derive::part_fields::Pieces::default()).iter())
            .filter(|l| l.feature == ew_derive::part_fields::Feature::TubeFit)
            .flat_map(|l| l.fields.iter().map(|f| f.path))
            .collect()
    };
    let thread = "sections.fluid.fitting.port_thread";
    let mut d = start();
    set(&mut d, "tube_od", "6").unwrap();
    assert_eq!(lacks(&d), [thread]);
    for (typed, sizes) in [
        ("6", vec![6]),
        ("6 8", vec![6, 8]),
        ("6, 8 mm", vec![6, 8]),
        ("6 mm, 8 mm", vec![6, 8]),
    ] {
        set(&mut d, "further_tubes", typed).unwrap_or_else(|e| panic!("{typed}: {e:?}"));
        let part = s.sheet_part(&d);
        let fitting = part
            .sections
            .fluid
            .as_ref()
            .and_then(|f| f.fitting.clone())
            .expect("its data");
        let got: Vec<i64> = fitting.further_tubes.iter().map(|n| n.0 / 1_000_000).collect();
        assert_eq!(got, sizes, "{typed}");
        assert_eq!(lacks(&d), Vec::<&str>::new());
    }
    for (typed, why) in [
        ("6,8", "one size or as two"),
        ("6 0", "larger than 0"),
        ("6 x", "x"),
    ] {
        let said = match set(&mut d, "further_tubes", typed) {
            Err(ew_api::PartDraftError::Field(m)) => m.text.english(),
            other => panic!("{typed}: {other:?}"),
        };
        assert!(said.contains(why), "{typed}: {said}");
    }
    let mut d = start();
    set(&mut d, "tube_od", "6").unwrap();
    assert!(!d.shows(&format!("{FITTING}.stem_od")));
    set(&mut d, "connection", "stem").unwrap();
    // A stem has a diameter and no thread to ask for: one typed before stays in sight.
    assert!(d.shows(&format!("{FITTING}.stem_od")) && !d.shows(thread));
    assert_eq!(lacks(&d), ["sections.fluid.fitting.stem_od"]);
    set(&mut d, "stem_od", "6").unwrap();
    assert_eq!(lacks(&d), Vec::<&str>::new());
    set(&mut d, "connection", "external_thread").unwrap();
    set(&mut d, "port_thread", "G1/8").unwrap();
    set(&mut d, "connection", "stem").unwrap();
    assert!(d.shows(thread), "a value held is not hidden");
}

/// Rule 5: while Mode of operation is empty a cylinder shows, greyed, what its piece draws: ports A and B double-acting,
/// port A alone single-acting; a value typed wins, and nothing is written for the greyed value.
#[test]
fn a_cylinder_s_mode_of_operation_follows_its_piece() {
    const ACTING: &str = "sections.fluid.cylinder.acting";
    let s = crate::common::new_project(14);
    let mut c = s
        .start_sheet(ew_api::parts::start_named("cylinder").expect("cylinder"))
        .expect("its sheet");
    assert_eq!(c.acting_drawn(), Some("double"));
    // As the sheet does after each field: its part read anew from its texts.
    s.set_draft_field(&mut c, "pieces[0].what", "ew.fn.cylinder-single-acting")
        .unwrap();
    s.reread(&mut c);
    assert_eq!(c.acting_drawn(), Some("single"));
    let part = s.sheet_part(&c);
    let held = part.sections.fluid.as_ref().and_then(|f| f.cylinder.as_ref());
    assert!(held.is_none_or(|c| c.acting.is_none()), "{held:?}");
    s.set_draft_field(&mut c, ACTING, "double").unwrap();
    assert_eq!(c.acting_drawn(), None);
}

/// The Symbol cell of every piece Parts offers names the symbol the program draws it with, in both languages, a
/// pneumatic piece's fluid symbol as well as a schematic one (doc 07 §5.6, §5.14 rule 6), and the pneumatic pieces have
/// one to copy (Change it for this part…).
#[test]
fn every_piece_names_the_symbol_that_draws_it() {
    let tmp = ew_testdir::Tmp::new("piece-symbol-names");
    let s = sample_with_my_parts(&tmp);
    for kind in ew_api::part_pieces::piece_kinds_ref() {
        for lang in ["en", "nl"] {
            let symbols = s.piece_symbols(kind.key, lang);
            let name = symbols.first().map(|(_, name)| name.as_str());
            assert!(
                name.is_some_and(|n| !n.is_empty()),
                "{} in {lang}: {symbols:?}",
                kind.key
            );
        }
    }
    let names = |key: &str, lang: &str| s.piece_symbols(key, lang).swap_remove(0).1;
    assert_eq!(
        names("ew.fn.cylinder-double-acting", "en"),
        "Cylinder, double-acting"
    );
    assert_eq!(
        names("ew.fn.cylinder-double-acting", "nl"),
        "Cilinder, dubbelwerkend"
    );
    for key in [
        "ew.fn.cylinder-double-acting",
        "ew.fn.valve-5-2-sol-spring",
        "ew.fn.regulator",
    ] {
        assert!(
            ew_api::output::starter_piece_symbol(key).is_some(),
            "{key} has a symbol to copy"
        );
    }
}

/// Editing a port's Designation in the table Ports must not re-insert a bare row for the piece's original port name
/// at index 0 and shift the row being edited down.
#[test]
fn editing_port_designation_does_not_reinsert_original_port() {
    const PORTS: &str = "sections.fluid.ports";
    let s = crate::common::new_project(16);
    let mut d = s
        .start_sheet(ew_api::parts::start_named("flow").expect("flow"))
        .expect("its sheet");
    let names = |d: &ew_api::PartSheet| -> Vec<String> {
        let t = d.tables.iter().find(|t| t.path == PORTS).expect("Ports");
        let c = t
            .columns
            .iter()
            .position(|(m, _)| *m == "designation")
            .expect("designation");
        t.rows.iter().map(|r| r[c].clone()).collect()
    };
    assert_eq!(names(&d), ["1", "2"]);
    s.set_draft_field(&mut d, &format!("{PORTS}[0].designation"), "P")
        .expect("renamed");
    assert_eq!(names(&d), ["P", "2"]);
}

/// A cylinder sensor started from the fluid Sensor card with only a moulded lead and no fluid data must not save an
/// empty `sections.fluid: {}` object.
#[test]
fn moulded_sensor_omits_empty_fluid_section() {
    let tmp = ew_testdir::Tmp::new("sensor-empty-fluid");
    let mut s = sample_with_my_parts(&tmp);
    let mut d = s
        .start_sheet(ew_api::parts::start_named("sensor").expect("sensor"))
        .expect("its sheet");
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "OWN-SENS-MLD"),
        ("sections.lead.moulded", "true"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    let made = s.new_part_command(&d).expect("its command");
    run(&mut s, &made.command);
    let q = s.query();
    let (_, c) = (q.parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == "OWN-SENS-MLD")
        .expect("saved");
    assert!(
        c.item.sections.fluid.is_none(),
        "empty fluid section must be omitted: {:?}",
        c.item.sections.fluid
    );
    assert!(c.item.sections.lead.as_ref().is_some_and(|l| l.moulded));
}
