// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sheet's sections and declared rows (doc 07 §5, picture A): a terminal lists its accessories and
//! variants, not a ferrule's or a wire's section; a row's text is checked by its schema type (a new part's size above zero, a
//! part number a part has, no ferrule as an accessory); a draft left as opened saves nothing; a changed cell writes
//! only its member; `part.delete` deletes a part of the project's own and refuses a library's; Front view and holes
//! reads a hole as its kind and size, checks it in words and saves it, with the front's imported outline.

use crate::common;

use ew_api::{AnyCommand, PartDraftError, Session};
use ew_ids::Uuid;
use serde_json::{Value, json};

fn run(s: &mut Session, cmd: &AnyCommand) -> Result<ew_api::Receipt, ew_api::CmdError> {
    match s.execute(cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(cmd).and_then(|p| s.commit(p)),
        other => other,
    }
}

/// The held copy numbered `number`.
fn copy_of(s: &Session, number: &str) -> Uuid {
    s.query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .unwrap_or_else(|| panic!("the sample holds {number}"))
}

fn field_key(r: Result<(), PartDraftError>) -> &'static str {
    match r {
        Err(PartDraftError::Field(m)) => m.text.key(),
        other => panic!("a field's message: {other:?}"),
    }
}

#[test]
fn a_terminals_sections_rows_and_tables_are_read_checked_and_saved() {
    let s = common::sample();
    let copy = copy_of(&s, "EW-GEN-TRM-1");
    let mut d = s.part_draft(copy).expect("the terminal's draft");
    let words: Vec<&str> = d.sections().iter().map(|x| x.name()).collect();
    for w in ["identity", "schematic", "cabinet", "connections", "goes_with"] {
        assert!(words.contains(&w), "{words:?}");
    }
    for w in ["wire", "ferrule", "marker"] {
        assert!(!words.contains(&w), "{words:?}");
    }
    // A ferrule lists its own section and none of a mounted part's.
    let ferrule = copy_of(&s, "EW-GEN-FER-1.5");
    let ferrule = s.part_draft(ferrule).expect("the ferrule's draft");
    let theirs: Vec<&str> = ferrule.sections().iter().map(|x| x.name()).collect();
    assert!(theirs.contains(&"ferrule"), "{theirs:?}");
    for w in [
        "schematic",
        "cabinet",
        "connections",
        "goes_with",
        "wire",
        "marker",
    ] {
        assert!(!theirs.contains(&w), "{theirs:?}");
    }
    // The accessories read as part numbers and words.
    let acc = d.table("accessories").expect("the accessories' table").clone();
    let col = |m: &str| acc.columns.iter().position(|(c, _)| *c == m).expect(m);
    let plate = acc
        .rows
        .iter()
        .position(|r| r[col("part")] == "EW-GEN-EP-1")
        .expect("the end plate row");
    assert_eq!(acc.rows[plate][col("per")], "strip");
    // A starter part is never changed: its sheet refuses Save in words that say what to do instead.
    assert!(matches!(
        s.part_edit_plan(&d),
        Err(PartDraftError::Refused(k)) if k == "reason-part-edit-not-yours"
    ));
    // A size of zero, a number no part has, a ferrule as an accessory: each refused in words under its field.
    // A starter part's rows are not typed into.
    assert!(matches!(
        s.set_draft_field(&mut d, "mech.width", "9"),
        Err(PartDraftError::Refused(_))
    ));
    // The same part of a colleague's library is his: Save corrects it in the project. A new part's size of zero is
    // refused in words.
    let mut s = common::colleague_sample();
    let copy = copy_of(&s, "EW-GEN-TRM-1");
    let mut d = s.part_draft(copy).expect("its sheet");
    let mut new = s.new_part_draft().expect("a new part");
    assert_eq!(
        field_key(s.set_draft_field(&mut new, "mech.width", "0")),
        "error-part-above-zero"
    );
    assert_eq!(
        field_key(s.set_draft_field(&mut d, &format!("accessories[{plate}].part"), "NO-SUCH-PART")),
        "error-part-accessory"
    );
    assert_eq!(
        field_key(s.set_draft_field(&mut d, &format!("accessories[{plate}].part"), "EW-GEN-FER-1.5")),
        "error-part-accessory-kind"
    );
    s.set_draft_field(&mut d, &format!("accessories[{plate}].part"), "EW-GEN-EP-1")
        .expect("the end plate again");
    // Two end plates per strip: the part carries the changed member, the other members and rows stay.
    s.set_draft_field(&mut d, &format!("accessories[{plate}].qty"), "2")
        .expect("a quantity");
    let held = s
        .query()
        .parts()
        .iter()
        .find(|(id, _)| id.as_uuid() == copy)
        .map(|(_, c)| c.item.clone())
        .unwrap();
    let cmd = s.part_edit_plan(&d).expect("the change").command;
    run(&mut s, &cmd).expect("saved");
    let q = s.query();
    let saved = &q.parts().get(ew_ids::Id::from_uuid(copy)).expect("held").item;
    assert_eq!(saved.accessories.len(), held.accessories.len());
    assert_eq!(saved.accessories[plate].qty.to_string(), "2");
    assert_eq!(saved.accessories[plate].per, held.accessories[plate].per);
    assert_eq!(saved.variants, held.variants);
    assert_eq!(saved.mech, held.mech);
}

#[test]
fn delete_part_deletes_a_copy_nothing_names_whosever_part_it_is() {
    let mut s = common::sample();
    let delete = |copy: Uuid| AnyCommand {
        name: "part.delete".into(),
        params: json!({ "copy": copy.to_string() }),
    };
    // A library's part that terminals use stays; one that was only looked at goes.
    let used = copy_of(&s, "EW-GEN-TRM-1");
    run(&mut s, &delete(used)).expect_err("the terminals use it");
    let spare = (s.library_parts().into_iter())
        .find(|c| s.query().parts().get(c.id).is_none())
        .expect("a library's part the project does not hold");
    let number = spare.item.part_number.as_str().to_owned();
    let embed = s
        .starter_embed_part(spare.id.as_uuid(), "ew.gen.blackbox")
        .expect("its closure")
        .expect("copies to take in");
    run(
        &mut s,
        &AnyCommand {
            name: "library.embed".into(),
            params: json!(embed),
        },
    )
    .expect("taken into the project");
    let copy = copy_of(&s, &number);
    run(&mut s, &delete(copy)).expect("nothing names it");
    assert!(s.query().parts().get(spare.id).is_none(), "{number} is gone");
    let mut d = s.new_part_draft().expect("a new part");
    d.to_library = false;
    s.set_draft_field(&mut d, "manufacturer", "Acme")
        .expect("a maker");
    s.set_draft_field(&mut d, "part_number", "OWN-1")
        .expect("a number");
    let made = s.new_part_command(&d).expect("the new part's command");
    run(&mut s, &made.command).expect("the part is made");
    let own = copy_of(&s, "OWN-1");
    run(
        &mut s,
        &AnyCommand {
            name: "part.delete".into(),
            params: json!({ "copy": own.to_string() }),
        },
    )
    .expect("deleted");
    assert!(s.query().parts().iter().all(|(id, _)| id.as_uuid() != own));
}

/// A new part of the project's own, `number`, with the accessory `accessory` when given.
fn own_part(s: &mut Session, number: &str, accessory: Option<&str>) {
    let mut d = s.new_part_draft().expect("a new part");
    d.to_library = false;
    s.set_draft_field(&mut d, "manufacturer", "Acme")
        .expect("a maker");
    s.set_draft_field(&mut d, "part_number", number)
        .expect("a number");
    if let Some(a) = accessory {
        assert!(d.add_table_row("accessories"));
        s.set_draft_field(&mut d, "accessories[0].part", a)
            .expect("its accessory");
        s.set_draft_field(&mut d, "accessories[0].qty", "1").expect("one");
        s.set_draft_field(&mut d, "accessories[0].per", "strip")
            .expect("per strip");
    }
    let made = s.new_part_command(&d).expect("the new part's command");
    run(s, &made.command).expect("the part is made");
}

/// A number that two makers have is no part's name: as an accessory it is refused in words that name both and say how
/// to choose, in either language, and with its maker before it the accessory is that maker's part.
#[test]
fn an_accessory_two_makers_number_alike_is_named_with_its_maker() {
    let tmp = ew_testdir::Tmp::new("ew-part-rows-two-makers");
    let mut s = crate::parts_place::sample_with_my_parts(&tmp);
    let [acme, borealis] = ["Acme", "Borealis"].map(|maker| {
        let mut d = s.new_part_draft().expect("a new part");
        for (f, v) in [("manufacturer", maker), ("part_number", "FT 4")] {
            s.set_draft_field(&mut d, f, v).expect(f);
        }
        s.new_part_in_my_parts(&d).expect("in My parts");
        d.copy
    });
    let mut d = s.new_part_draft().expect("a new part");
    assert!(d.add_table_row("accessories"));
    let field = "accessories[0].part";
    let Err(PartDraftError::Field(m)) = s.set_draft_field(&mut d, field, "ft 4") else {
        panic!(
            "a number of two makers takes one of them: {:?}",
            d.table("accessories")
        );
    };
    let words = ew_reports::words::in_languages(&m.text);
    let said = |lang: &str| ew_derive::text_in(&words, lang.parse().ok().as_ref()).to_owned();
    assert_eq!(
        said("en-GB"),
        "Several manufacturers have the number ft 4: Acme, Borealis. Write the manufacturer before the number: Acme ft 4."
    );
    assert_eq!(
        said("nl-NL"),
        "Meer fabrikanten hebben het nummer ft 4: Acme, Borealis. Schrijf de fabrikant voor het nummer: Acme ft 4."
    );
    for (number, typed, shown, item) in [
        ("OWN-TRM-A", "Acme FT 4", "Acme FT 4", acme),
        ("OWN-TRM-B", "borealis ft 4", "Borealis FT 4", borealis),
    ] {
        own_part(&mut s, number, Some(typed));
        {
            let q = s.query();
            let (_, part) = (q.parts().iter())
                .find(|(_, c)| c.item.part_number.as_str() == number)
                .expect("the terminal's part");
            assert_eq!(part.item.accessories[0].part.item.as_uuid(), item, "{typed}");
        }
        // Reopening the part keeps the maker beside the shared number and reads back without ambiguity.
        let mut reopened = s.part_draft(copy_of(&s, number)).expect("reopened");
        let cell = reopened.table("accessories").expect("accessories").rows[0][0].clone();
        assert_eq!(cell, shown, "{number}");
        s.set_draft_field(&mut reopened, "accessories[0].part", &cell)
            .expect("the reopened cell reads back");
        s.set_draft_field(&mut reopened, "accessories[0].qty", "2")
            .expect("a second piece");
        s.part_edit_plan(&reopened).expect("the reopened part saves");
    }
}

/// Goes with it takes two numbers for one as New part does: `ep-9` names `EP 9`, and `TB 25` does not name `TB 2.5`.
#[test]
fn an_accessory_is_named_by_its_number_however_it_is_written() {
    let mut s = common::sample();
    own_part(&mut s, "EP 9", None);
    own_part(&mut s, "TB 2.5", None);
    own_part(&mut s, "OWN-TRM-C", Some("ep-9"));
    {
        let q = s.query();
        let numbered = |number: &str| {
            (q.parts().iter())
                .find(|(_, c)| c.item.part_number.as_str() == number)
                .map(|(_, c)| c)
                .expect(number)
        };
        let goes_with = &numbered("OWN-TRM-C").item.accessories[0].part;
        assert_eq!(goes_with.item, numbered("EP 9").item_id);
    }
    let mut d = s.new_part_draft().expect("a new part");
    assert!(d.add_table_row("accessories"));
    assert_eq!(
        field_key(s.set_draft_field(&mut d, "accessories[0].part", "TB 25")),
        "error-part-accessory"
    );
}

/// Delete part… asks who names the copy: a part of one's own that another part names as its accessory is refused in
/// words that name that part, and goes once nothing names it.
#[test]
fn delete_part_refuses_a_part_another_part_names_as_its_accessory() {
    let mut s = common::sample();
    own_part(&mut s, "OWN-EP", None);
    own_part(&mut s, "OWN-TRM", Some("OWN-EP"));
    let plate = copy_of(&s, "OWN-EP");
    let delete = |copy: Uuid| AnyCommand {
        name: "part.delete".into(),
        params: json!({ "copy": copy.to_string() }),
    };
    let refused = match run(&mut s, &delete(plate)).unwrap_err() {
        ew_api::CmdError::Model(_, Some(words)) => words.english(),
        other => panic!("refused in words: {other}"),
    };
    assert_eq!(
        refused,
        "part OWN-EP cannot be removed because part OWN-TRM still refers to it"
    );
    assert!(s.query().parts().iter().any(|(id, _)| id.as_uuid() == plate));
    let terminal = copy_of(&s, "OWN-TRM");
    run(&mut s, &delete(terminal)).expect("the terminal's part goes");
    run(&mut s, &delete(plate)).expect("then the end plate's");
}

/// A closed 30 × 30 square in a DXF drawing that names no unit.
const SQUARE_DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n0\n20\n0\n10\n30\n20\n0\n10\n30\n20\n30\n10\n0\n20\n30\n0\nENDSEC\n0\nEOF\n";

/// Front view and holes (doc 07 §5): on a new part a hole is a Kind and a Size read together, a size that does not
/// read for its kind is refused in words under it, a row without its size, a hole off the front and a round front of
/// unequal sides refuse Save in words; the preview draws the front and its holes; Save writes the shape, the holes and
/// an imported outline into `mech`. The project's own part opens with its holes as kind and size and changes them;
/// a starter part keeps them. (A part of My parts changes them: `ew-viewmodel`'s `part_front.rs`.)
#[test]
fn a_parts_front_view_and_holes_are_read_checked_and_saved() {
    let mut s = common::sample();
    let mut d = s.new_part_draft().expect("a new part");
    d.to_library = false;
    assert!(d.sections().iter().any(|x| x.name() == "cabinet"));
    for (f, v) in [
        ("manufacturer", "Acme"),
        ("part_number", "OWN-LAMP"),
        ("mech.width", "30"),
        ("mech.height", "30"),
        ("mech.mount_kind", "door_cutout"),
        ("mech.front_shape", "round"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    assert!(d.add_table_row("mech.holes"));
    for (f, v) in [
        ("mech.holes[0].x", "15"),
        ("mech.holes[0].y", "15"),
        ("mech.holes[0].hole.kind", "fixing"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    // 22 mm is no screw, but it is a cut-out: the kind's change takes the size's message away.
    assert_eq!(
        field_key(s.set_draft_field(&mut d, "mech.holes[0].hole.size", "22 mm")),
        "hole-error-not-a-screw"
    );
    s.set_draft_field(&mut d, "mech.holes[0].hole.kind", "cutout")
        .expect("22 mm is a cut-out");
    assert!(d.messages.is_empty(), "{:?}", d.messages);
    // A second row without its size, then off the 30 mm front.
    assert!(d.add_table_row("mech.holes"));
    for (f, v) in [
        ("mech.holes[1].x", "40"),
        ("mech.holes[1].y", "15"),
        ("mech.holes[1].hole.kind", "fixing"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    let refused = |s: &mut Session, d: &ew_api::PartSheet| match s.new_part_command(d) {
        Err(PartDraftError::Field(m)) => (m.text.key(), m.field),
        other => panic!("refused in words: {:?}", other.map(|_| ())),
    };
    assert_eq!(
        refused(&mut s, &d),
        ("error-part-hole-incomplete", "mech.holes[1].hole.size".to_owned())
    );
    s.set_draft_field(&mut d, "mech.holes[1].hole.size", "M3")
        .expect("a screw");
    assert_eq!(
        refused(&mut s, &d),
        ("error-part-hole-off", "mech.holes[1].x".to_owned())
    );
    s.set_draft_field(&mut d, "mech.holes[1].x", "5")
        .expect("on the front");
    s.set_draft_field(&mut d, "mech.height", "31").expect("a height");
    assert_eq!(
        refused(&mut s, &d),
        ("error-part-front-round", "mech.front_shape".to_owned())
    );
    s.set_draft_field(&mut d, "mech.height", "30")
        .expect("square again");
    // The preview: the round front and its two holes.
    let (list, sheet) = d.front_preview().expect("a front to preview");
    assert_eq!(list.items.len(), 3);
    assert_eq!(sheet.0, sheet.1);
    // An outline of a drawing without a unit, read in millimetres, which the import says.
    let tmp = ew_testdir::Tmp::new("ew-api-part-outline");
    let dxf = tmp.path("front.dxf");
    std::fs::write(&dxf, SQUARE_DXF).unwrap();
    let noticed = s.draft_outline_import(&mut d, &dxf).expect("an outline");
    let codes: Vec<String> = noticed.iter().map(|e| e.code.to_string()).collect();
    assert_eq!(codes, ["EW-IMP-251"]);
    let made = s.new_part_command(&d).expect("the new part's command");
    run(&mut s, &made.command).expect("the part is made");
    let copy = copy_of(&s, "OWN-LAMP");
    let held = |s: &Session| {
        s.query()
            .parts()
            .iter()
            .find(|(id, _)| id.as_uuid() == copy)
            .and_then(|(_, c)| c.item.mech.clone())
            .expect("its mechanical data")
    };
    let mech = held(&s);
    assert_eq!(mech.front_shape, Some(ew_schema::FrontShape::Round));
    let mm = |n: i64| ew_units::Nm::from_mm(n);
    let holes: Vec<_> = mech.holes.iter().map(|h| (h.x, h.y, h.hole.clone())).collect();
    assert_eq!(
        holes,
        [
            (mm(15), mm(15), ew_schema::Hole::Cutout(ew_schema::Cutout::D22)),
            (mm(5), mm(15), ew_schema::Hole::Fixing(ew_schema::Screw::M3)),
        ]
    );
    assert_eq!(mech.front_2d.len(), 1);
    assert!(mech.front_2d[0].contains(&ew_units::Pt2::new(mm(30), mm(30))));
    // The project's own part opens with its holes; its second fixing becomes M4, and Remove takes the outline away.
    let mut own = s.part_draft(copy).expect("its draft");
    assert!(own.section_editable(ew_derive::part_fields::Group::Cabinet));
    let t = own.table("mech.holes").expect("the holes");
    let at = |m: &str| t.columns.iter().position(|(c, _)| *c == m).expect(m);
    assert_eq!(
        (
            t.rows[0][at(ew_api::HOLE_KIND)].as_str(),
            t.rows[0][at(ew_api::HOLE_SIZE)].as_str()
        ),
        ("cutout", "22 mm")
    );
    s.set_draft_field(&mut own, "mech.holes[1].hole.size", "M4")
        .expect("a bigger screw");
    assert!(own.remove_outline());
    let cmd = s.part_edit_plan(&own).expect("the change").command;
    run(&mut s, &cmd).expect("saved");
    let mech = held(&s);
    assert_eq!(mech.holes[1].hole, ew_schema::Hole::Fixing(ew_schema::Screw::M4));
    assert!(mech.front_2d.is_empty());
    // A starter part keeps its front view: its cut-out reads, its rows and its outline are refused.
    let pb = copy_of(&s, "EW-GEN-PB-1");
    let mut lib = s.part_draft(pb).expect("the pushbutton's draft");
    let t = lib.table("mech.holes").expect("the holes");
    assert_eq!(t.rows.len(), 1);
    assert!(matches!(
        s.set_draft_field(&mut lib, "mech.front_shape", "rectangle"),
        Err(PartDraftError::Refused(_))
    ));
    assert!(s.draft_outline_import(&mut lib, &dxf).is_err());
    assert!(!lib.remove_outline());
}

/// The held copy numbered `number` in `s`.
fn held(s: &Session, number: &str) -> ew_schema::Part {
    let q = s.query();
    q.parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(_, c)| c.item.clone())
        .unwrap_or_else(|| panic!("{number} is held"))
}

/// A gland of one's own made in Parts (its Gland section's rows), put first in the workshop stock, is the
/// gland the program proposes for the sample's -101W1 (10.5 mm); a clamping range the wrong way round is refused in
/// words.
#[test]
fn a_gland_of_ones_own_is_made_in_the_editor_and_proposed_for_a_cable() {
    let mut s = common::sample();
    let mut d = s.new_part_draft().expect("a new part");
    d.to_library = false;
    for (f, v) in [
        ("manufacturer", "Acme"),
        ("part_number", "OWN-GLD"),
        ("kind", "gland"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    assert!(d.sections().iter().any(|x| x.name() == "gland"));
    for (f, v) in [
        ("sections.gland.thread", "m20"),
        ("sections.gland.clamp_min", "10"),
        ("sections.gland.clamp_max", "9"),
        ("sections.gland.nut", "26"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    match s.new_part_command(&d) {
        Err(PartDraftError::Field(m)) => assert_eq!(m.text.key(), "error-part-gland-range"),
        other => panic!("refused in words: {:?}", other.map(|_| ())),
    }
    s.set_draft_field(&mut d, "sections.gland.clamp_max", "11")
        .expect("a range");
    let made = s.new_part_command(&d).expect("the new part's command");
    run(&mut s, &made.command).expect("the part is made");
    let own = copy_of(&s, "OWN-GLD");
    let q = s.query();
    let stock: Vec<Value> = std::iter::once(json!({"copy": own.to_string()}))
        .chain(
            q.project()
                .settings
                .workshop
                .stock
                .iter()
                .map(|r| json!({"copy": r.copy.to_string()})),
        )
        .collect();
    drop(q);
    run(
        &mut s,
        &AnyCommand {
            name: "workshop.stock".into(),
            params: json!({"stock": stock}),
        },
    )
    .expect("the stock");
    let q = s.query();
    let space = q
        .table::<ew_schema::LayoutSpace>()
        .ids()
        .next()
        .expect("the sample's space");
    let cable = q
        .devices()
        .iter()
        .find(|(id, _)| ew_derive::short_tag(&q, *id) == "-101W1")
        .map(|(id, _)| id)
        .expect("-101W1");
    let glands = q.get::<ew_derive::layout::CableGlands>(space);
    let g = glands
        .iter()
        .find(|g| g.cable == cable)
        .expect("-101W1 leaves the cabinet");
    assert_eq!(g.part.as_ref().map(|p| p.copy.as_uuid()), Ok(own));
}

/// A cable type of one's own: the cable form's Diameter writes `sections.cable.outer_diameter`, which the one reader
/// gives back, and no technical value; a diameter that is no length is refused in words.
#[test]
fn a_cables_outer_diameter_is_kept_in_its_cable_section() {
    let mut s = common::sample();
    let mut d = s.new_part_draft().expect("a new part");
    d.to_library = false;
    for (f, v) in [
        ("manufacturer", "Acme"),
        ("part_number", "OWN-CBL"),
        ("kind", "cable"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    assert_eq!(
        field_key(s.set_draft_field(&mut d, "cable.diameter", "thick")),
        "error-part-length"
    );
    s.set_draft_field(&mut d, "cable.diameter", "14")
        .expect("a diameter");
    let made = s.new_part_command(&d).expect("the new part's command");
    run(&mut s, &made.command).expect("the part is made");
    let part = held(&s, "OWN-CBL");
    let fourteen = ew_units::Nm::from_mm(14);
    assert_eq!(
        part.sections.cable.as_ref().and_then(|c| c.outer_diameter),
        Some(fourteen)
    );
    assert!(part.tech_data.iter().all(|t| t.key.as_str() != "outer_diameter"));
    assert_eq!(ew_derive::layout::cable_outer_diameter(&part), Some(fourteen));
    // The editor opens it with its diameter.
    let draft = s.part_draft(copy_of(&s, "OWN-CBL")).expect("its draft");
    assert_eq!(draft.text("cable.diameter"), "14");
}

/// An enclosure of one's own is made in the editor from its declared rows (the cabinet surfaces' data had no place in
/// the window): its outer size, its door and its edge margin are saved into its enclosure section, Enclosure… offers
/// it, and it lacks nothing a cabinet's layout reads but its plate.
#[test]
fn an_enclosure_of_ones_own_takes_its_size_and_door_in_the_editor() {
    use ew_api::part_fields::{Feature, Group, lacking};
    let mut s = common::sample();
    let mut d = s.new_part_draft().expect("a new part");
    d.to_library = false;
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "ENC-8-10-3"),
        ("kind", "enclosure"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    assert!(d.sections().contains(&Group::Enclosure), "{:?}", d.sections());
    assert!(
        !d.sections().contains(&Group::Cabinet),
        "a cabinet's size is its own"
    );
    for (f, v) in [
        ("sections.enclosure.width", "800"),
        ("sections.enclosure.height", "1000"),
        ("sections.enclosure.depth", "300"),
        ("sections.enclosure.edge_margin", "30"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    assert!(d.add_table_row("sections.enclosure.doors"));
    s.set_draft_field(&mut d, "sections.enclosure.doors[0].hinge", "left")
        .expect("a hinge");
    let made = s.new_part_command(&d).expect("the new part's command");
    run(&mut s, &made.command).expect("the part is made");
    let own = copy_of(&s, "ENC-8-10-3");
    let q = s.query();
    let part = &q.parts().get(ew_ids::Id::from_uuid(own)).expect("held").item;
    let section = part.sections.enclosure.as_ref().expect("its enclosure section");
    assert_eq!(section.width, Some(ew_units::Nm(800_000_000)));
    assert_eq!(section.height, Some(ew_units::Nm(1_000_000_000)));
    assert_eq!(section.edge_margin, Some(ew_units::Nm(30_000_000)));
    assert_eq!(section.doors.len(), 1);
    assert!(lacking(part, &Default::default(), Feature::Cabinet).is_empty());
    assert_eq!(
        lacking(part, &Default::default(), Feature::PlateFrame)
            .iter()
            .map(|f| f.path)
            .collect::<Vec<_>>(),
        ["sections.enclosure.plate"]
    );
    drop(q);
    assert!(
        s.layout_part_offers("enclosure")
            .iter()
            .any(|o| o.number == "ENC-8-10-3"),
        "Enclosure… offers it"
    );
}

/// The GTIN is a field of Identity (doc 07 §2.5): typed and checked in the sheet, saved with the part, and the part is
/// found by it in Parts' list.
#[test]
fn a_gtin_is_typed_saved_and_finds_the_part() {
    let mut s = common::colleague_sample();
    let copy = copy_of(&s, "EW-GEN-TRM-1");
    let mut d = s.part_draft(copy).expect("its draft");
    assert_eq!(d.text("gtin"), "", "no GTIN yet");
    s.set_draft_field(&mut d, "gtin", "4011111222233")
        .expect("a GTIN");
    let cmd = s.part_edit_plan(&d).expect("Save").command;
    run(&mut s, &cmd).expect("saved");
    let found: Vec<String> = s
        .parts_find(
            "4011111222233",
            ew_api::parts::PartScope::Project,
            None,
            ew_api::parts::Lacking::Off,
            None,
            50,
        )
        .into_iter()
        .map(|f| f.offer.part_number)
        .collect();
    assert_eq!(found, ["EW-GEN-TRM-1"], "found by its GTIN");
    let saved = s
        .query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.gtin.as_ref().map(|g| g.as_str()) == Some("4011111222233"))
        .map(|(id, _)| id.as_uuid())
        .expect("the saved part has its GTIN");
    assert_eq!(
        s.part_draft(saved).expect("its draft").text("gtin"),
        "4011111222233"
    );
}

/// A member that is no field (a maker's free property) is shown under Also stored and written back unchanged when the
/// part is saved.
#[test]
fn a_member_that_is_no_field_is_shown_and_kept_when_the_part_is_saved() {
    let mut s = common::colleague_sample();
    let copy = copy_of(&s, "EW-GEN-TRM-1");
    let mut item = serde_json::to_value(
        &s.query()
            .parts()
            .get(ew_ids::Id::from_uuid(copy))
            .expect("held")
            .item,
    )
    .unwrap();
    item["free_props"] = json!([{"key": "housing", "value": "polyamide"}]);
    let edit = AnyCommand {
        name: "part.edit_copy".into(),
        params: json!({"copy": copy.to_string(), "part": item}),
    };
    run(&mut s, &edit).expect("the part takes a free property");
    let with_prop = |s: &Session, description: Option<&str>| {
        s.query()
            .parts()
            .iter()
            .find(|(_, c)| {
                c.item.free_props.iter().any(|p| p.key.as_str() == "housing")
                    && description.is_none_or(|d| c.item.description.neutral_or_first() == Some(d))
            })
            .map(|(id, _)| id.as_uuid())
    };
    let held = with_prop(&s, None).expect("the part with its free property");
    let mut d = s.part_draft(held).expect("its draft");
    assert!(
        d.also_stored().iter().any(|(_, v)| v.contains("polyamide")),
        "{:?}",
        d.also_stored()
    );
    s.set_draft_field(&mut d, "description", "Feed-through terminal, grey")
        .expect("a description");
    let cmd = s.part_edit_plan(&d).expect("Save").command;
    run(&mut s, &cmd).expect("saved");
    assert!(
        with_prop(&s, Some("Feed-through terminal, grey")).is_some(),
        "the saved part keeps its free property"
    );
}

/// Parts' list finds a part of the project by its order number and by a property of its own, as the libraries' search
/// finds a library part by them (one list of a part's search words).
#[test]
fn a_held_part_is_found_by_its_order_number_and_a_property_of_its_own() {
    let mut s = common::colleague_sample();
    let copy = copy_of(&s, "EW-GEN-TRM-1");
    let mut item = serde_json::to_value(
        &s.query()
            .parts()
            .get(ew_ids::Id::from_uuid(copy))
            .expect("held")
            .item,
    )
    .unwrap();
    item["order_number"] = json!("ORD-778899");
    item["free_props"] = json!([{"key": "housing", "value": "grey-hx17"}]);
    let edit = AnyCommand {
        name: "part.edit_copy".into(),
        params: json!({"copy": copy.to_string(), "part": item}),
    };
    run(&mut s, &edit).expect("the part takes its order number and its property");
    let found = |s: &Session, text: &str| -> Vec<String> {
        s.parts_find(
            text,
            ew_api::parts::PartScope::Project,
            None,
            ew_api::parts::Lacking::Off,
            None,
            50,
        )
        .into_iter()
        .map(|f| f.offer.part_number)
        .collect()
    };
    assert_eq!(found(&s, "ORD-778899"), ["EW-GEN-TRM-1"], "by its order number");
    assert_eq!(found(&s, "grey-hx17"), ["EW-GEN-TRM-1"], "by its own property");
}

/// Viewing shows the whole part (doc 07 §5.1): a starter PLC card, which is not the person's own, lists its PLC group
/// with its channels; a starter device without a PLC section does not.
#[test]
fn a_starter_plc_card_shows_its_plc_group() {
    use ew_api::part_fields::Group;
    let s = common::new_project(1);
    let sheet = |number: &str| {
        let c = s
            .library_parts()
            .into_iter()
            .find(|c| c.item.part_number.as_str() == number)
            .unwrap_or_else(|| panic!("the starter part {number}"));
        s.library_part_draft(c.library_id.as_uuid(), c.item_id.as_uuid())
            .expect("its sheet")
    };
    let card = sheet("EW-GEN-DI-1");
    assert!(!card.own && !card.new, "a starter part");
    assert!(card.sections().contains(&Group::Plc), "{:?}", card.sections());
    assert!(
        !card.plc.role.trim().is_empty(),
        "its PLC data is read: {:?}",
        card.plc
    );
    let breaker = sheet("EW-GEN-MCB-1");
    assert!(
        !breaker.sections().contains(&Group::Plc),
        "{:?}",
        breaker.sections()
    );
}

/// FT-2255: a variant row left without its name is refused at that value, in words that name the row.
#[test]
fn a_variant_row_without_its_name_is_refused_at_that_value() {
    let tmp = ew_testdir::Tmp::new("parts-row-needs");
    let mut s = Session::libraries_only(
        ew_api::SessionOptions {
            libraries: Some(common::tiers(&tmp.0)),
            ..ew_api::SessionOptions::default()
        },
        None,
    );
    let mut sheet = s.new_part_draft().expect("a new part");
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "FT-4"),
        ("kind", "terminal"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    assert!(sheet.add_table_row("variants"));
    s.set_draft_field(&mut sheet, "variants[0].key", "blue")
        .expect("the variant's key");
    match s.new_part_in_my_parts(&sheet) {
        Err(PartDraftError::Field(m)) => {
            assert_eq!(m.text.key(), "error-part-cell-needed");
            assert_eq!(m.field, "variants[0].name");
            assert_eq!(m.text.args(), [ew_api::TextArg::from("1")]);
        }
        other => panic!("{other:?}"),
    }
}

/// Technical data stands where it has a row: a ferrule's kind names no technical value and the sample's ferrule holds
/// none, so its sheet has no such group; a terminal's sheet offers the named value its kind has (its colour) to type,
/// whether it holds one or not.
#[test]
fn technical_data_stands_where_the_kind_names_a_value_or_the_part_holds_one() {
    let s = common::sample();
    let ferrule = s
        .part_draft(copy_of(&s, "EW-GEN-FER-1.5"))
        .expect("the ferrule's draft");
    assert!(ferrule.tech_rows().is_empty(), "{:?}", ferrule.tech_rows());
    assert!(
        !ferrule
            .sections()
            .contains(&ew_api::part_fields::Group::Technical)
    );
    let terminal = s
        .part_draft(copy_of(&s, "EW-GEN-TRM-1"))
        .expect("the terminal's draft");
    assert!(
        terminal.tech_rows().iter().any(|(k, _)| k == "colour"),
        "{:?}",
        terminal.tech_rows()
    );
    assert!(
        terminal
            .sections()
            .contains(&ew_api::part_fields::Group::Technical)
    );
}

/// A gland of one's own names the locknut of one's own it comes with in Goes with it (a gland had no rows for it, while
/// the starter glands hold their locknuts), and the parts list counts the locknut with the gland given to -101W1.
#[test]
fn a_gland_of_ones_own_names_its_locknut_and_the_parts_list_counts_it() {
    let mut s = common::sample();
    let made = |s: &mut Session, fields: &[(&str, &str)], rows: &[(&str, &str)]| {
        let mut d = s.new_part_draft().expect("a new part");
        d.to_library = false;
        for (f, v) in fields {
            s.set_draft_field(&mut d, f, v).expect(f);
        }
        if !rows.is_empty() {
            assert!(d.shows("accessories"), "Related parts has its rows");
            assert!(d.add_table_row("accessories"), "a row is added");
        }
        for (f, v) in rows {
            s.set_draft_field(&mut d, f, v).expect(f);
        }
        let cmd = s.new_part_command(&d).expect("the new part's command");
        run(s, &cmd.command).expect("the part is made");
    };
    made(
        &mut s,
        &[
            ("manufacturer", "Acme"),
            ("part_number", "OWN-LKN-20"),
            ("kind", "accessory"),
        ],
        &[],
    );
    made(
        &mut s,
        &[
            ("manufacturer", "Acme"),
            ("part_number", "OWN-GLD-20"),
            ("kind", "gland"),
            ("sections.gland.thread", "m20"),
            ("sections.gland.clamp_min", "10"),
            ("sections.gland.clamp_max", "11"),
            ("sections.gland.nut", "26"),
        ],
        &[
            ("accessories[0].part", "OWN-LKN-20"),
            ("accessories[0].qty", "1"),
            ("accessories[0].per", "unit"),
        ],
    );
    let gland = copy_of(&s, "OWN-GLD-20");
    let cable = s.resolve_reference("tag:-101W1").expect("-101W1");
    let set = AnyCommand {
        name: "fields.set".into(),
        params: json!({"kind": "device", "targets": [cable.to_string()], "path": "gland",
            "value": {"copy": gland.to_string()}}),
    };
    run(&mut s, &set).expect("the cable takes the gland");
    let q = s.query();
    let out = ew_api::output::row_export(
        &q,
        &ew_api::output::RowExport::Kind("parts_list".to_owned()),
        None,
    )
    .expect("the parts list");
    assert!(
        out.csv.lines().any(|l| l.contains(",OWN-LKN-20,")),
        "the locknut is on the parts list:\n{}",
        out.csv
    );
}

/// A field says its unit and reads a value typed with it, where it stands (doc 07 §5.4): a technical value typed one
/// key at a time as "7.5 kW" stays as typed and is 7500 W, a voltage "24 V" is 24 V, a bare number is in the field's
/// unit, and a value of another unit is refused at its field in words that name the unit; a length typed with "mm" and
/// a cross-section with "mm²" read as their numbers. Every declared measure of the sheet names its unit.
#[test]
fn a_field_says_its_unit_and_reads_a_value_typed_with_it() {
    use ew_api::part_fields::{Entry, PART_FIELDS};
    let mut s = common::sample();
    let mut d = s.new_part_draft().expect("a new part");
    d.to_library = false;
    for (f, v) in [("manufacturer", "Acme"), ("part_number", "OWN-K-7")] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    let mut typed = String::new();
    for c in "7.5 kW".chars() {
        typed.push(c);
        let _ = s.set_draft_field(&mut d, "tech:power", &typed);
        typed = d
            .tech_rows()
            .into_iter()
            .find(|(k, _)| k == "power")
            .map(|(_, v)| v)
            .unwrap_or_default();
    }
    assert_eq!(typed, "7.5 kW", "the text stays as typed");
    assert!(d.message("tech:power").is_none(), "7.5 kW reads");
    for (key, text) in [("voltage", "24 V"), ("i_load", "500 mA"), ("rated_current", "16")] {
        s.set_draft_field(&mut d, &format!("tech:{key}"), text)
            .expect(key);
    }
    assert_eq!(
        field_key(s.set_draft_field(&mut d, "tech:rated_current", "7.5 kg")),
        "error-part-tech-unit"
    );
    assert!(d.message("tech:rated_current").is_some(), "refused at its field");
    s.set_draft_field(&mut d, "tech:rated_current", "16 A")
        .expect("16 A");
    s.set_draft_field(&mut d, "mech.width", "45 mm").expect("45 mm");
    let made = s.new_part_command(&d).expect("the part saves");
    run(&mut s, &made.command).expect("the part is made");
    let q = s.query();
    let held = q
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == "OWN-K-7")
        .map(|(_, c)| serde_json::to_value(&c.item).expect("JSON"))
        .expect("the part");
    let tech = |key: &str| {
        held["tech_data"]
            .as_array()
            .and_then(|a| a.iter().find(|t| t["key"] == key))
            .map(|t| t["value"].clone())
            .unwrap_or(Value::Null)
    };
    assert_eq!(tech("power"), json!({"value": "7500", "unit": "W"}));
    assert_eq!(tech("voltage"), json!({"value": "24", "unit": "V"}));
    assert_eq!(tech("i_load"), json!({"value": "0.5", "unit": "A"}));
    assert_eq!(tech("rated_current"), json!({"value": "16", "unit": "A"}));
    assert_eq!(held["mech"]["width"], json!(45_000_000));
    // Every measure the sheet asks for names its unit: a length, a cross-section, a decimal, a named technical value;
    // a quantity of what a part comes with is counted in that part's own order unit.
    for f in PART_FIELDS
        .iter()
        .filter(|f| !matches!(f.entry, Entry::Stored(_)) && !f.path.ends_with(".qty"))
    {
        let measure = f.path.starts_with("tech_data.") && f.path != "tech_data.colour"
            || s.part_value_text(f.path, &json!(1)).is_some_and(|(_, ty)| {
                matches!(
                    ty.inner(),
                    ew_api::output::FieldType::Nm
                        | ew_api::output::FieldType::Csa
                        | ew_api::output::FieldType::Dec3
                )
            });
        assert!(
            !measure || ew_api::unit_of(f.path).is_some(),
            "{} names its unit",
            f.path
        );
    }
}

/// Listed under is the person's (doc 07 §5.4): a part saved with it empty, drawn as pieces or as a box with its pins,
/// is listed under nothing of its own; Listed under proposes its main function's category while it is empty, and the
/// part dialog's category still finds the part there. What he types is what Save writes.
/// A size that must be above zero (doc 11 §2.6 rule 2) is told so in words of its own that name the field where 0 or
/// less is typed, in either language: a cylinder's piston and stroke, a cable's outer diameter. A text that is no length
/// is still no length, and a rodless cylinder's rod of 0 is a size. A list of sizes is asked which number is meant as
/// one size is.
#[test]
fn a_size_of_zero_or_less_is_told_it_is_a_length_larger_than_zero() {
    let s = common::new_project(7);
    let said = |r: Result<(), PartDraftError>| match r {
        Err(PartDraftError::Field(m)) => {
            ["en-GB", "nl-NL"].map(|l| ew_api::catalogue().text_or_english(&m.text, l))
        }
        other => panic!("{other:?}"),
    };
    let mut d = s
        .start_sheet(ew_api::parts::start_named("fluid").expect("fluid"))
        .expect("a sheet");
    assert_eq!(
        said(s.set_draft_field(&mut d, "sections.fluid.cylinder.piston", "0")),
        [
            "For piston diameter, enter a length larger than 0 mm, such as 32.",
            "Vul bij zuigerdiameter een lengte groter dan 0 mm in, zoals 32.",
        ]
    );
    assert_eq!(
        said(s.set_draft_field(&mut d, "sections.fluid.cylinder.stroke", "-50"))[0],
        "For stroke, enter a length larger than 0 mm, such as 32."
    );
    assert_eq!(
        field_key(s.set_draft_field(&mut d, "sections.fluid.cylinder.piston", "wide")),
        "error-part-length"
    );
    s.set_draft_field(&mut d, "sections.fluid.cylinder.rod", "0")
        .expect("a rodless cylinder's rod");
    d.comma = Some(true);
    assert_eq!(
        field_key(s.set_draft_field(&mut d, "sections.fluid.fitting.further_tubes", "6 1.000")),
        "refusal-input-two-readings"
    );
    let mut cable = s.new_part_draft().expect("a new part");
    s.set_draft_field(&mut cable, "kind", "cable").expect("a cable");
    assert_eq!(
        said(s.set_draft_field(&mut cable, "cable.diameter", "0"))[0],
        "For outer diameter, enter a length larger than 0 mm, such as 32."
    );
}

#[test]
fn listed_under_is_written_only_as_the_person_names_it() {
    use ew_api::PartOfferQuery;
    let mut s = common::sample();
    let made = |s: &mut Session, number: &str, fields: &[(&str, &str)], pieces: bool| {
        let mut d = s.new_part_draft().expect("a new part");
        d.to_library = false;
        for (f, v) in [("manufacturer", "Acme"), ("part_number", number)]
            .iter()
            .chain(fields)
        {
            s.set_draft_field(&mut d, f, v).expect(f);
        }
        if pieces {
            d.add_piece();
            for (f, v) in [("pieces[0].what", "ew.fn.coil"), ("pieces[0].pins", "A1, A2")] {
                s.set_draft_field(&mut d, f, v).expect(f);
            }
        } else {
            for name in ["L+", "M"] {
                d.add_pin(Some(name));
            }
        }
        let cmd = s.new_part_command(&d).expect("the new part's command");
        run(s, &cmd.command).expect("the part is made");
        let copy = copy_of(s, number);
        let opened = s.part_draft(copy).expect("its sheet");
        (
            copy,
            opened.text("category").to_owned(),
            s.proposed_category(&opened),
        )
    };
    let (coil, listed, proposed) = made(&mut s, "OWN-K-1", &[], true);
    assert_eq!(listed, "", "nothing written of its own");
    let proposed = proposed.expect("its coil's category proposed");
    let (_, listed, boxed) = made(&mut s, "OWN-BOX-1", &[], false);
    assert_eq!(listed, "");
    assert!(boxed.is_some(), "a box proposes its black box's category");
    // The part dialog lists the contactor under its coil's category.
    let first = proposed.split('/').next().expect("a first level").to_owned();
    let offers = s.part_offers(&PartOfferQuery {
        category: vec![first],
        ..PartOfferQuery::default()
    });
    assert!(
        offers.iter().any(|o| o.part_number == "OWN-K-1"),
        "found under {proposed}"
    );
    // A category typed is written as typed, and no proposal stands beside it.
    let mut d = s.part_draft(coil).expect("its sheet");
    s.set_draft_field(&mut d, "category", "Contactor/Power/Main")
        .expect("a category");
    assert_eq!(s.proposed_category(&d), None);
    let cmd = s.part_edit_plan(&d).expect("the edit").command;
    run(&mut s, &cmd).expect("saved");
    let d = s.part_draft(copy_of(&s, "OWN-K-1")).expect("its sheet");
    assert_eq!(d.text("category"), "Contactor/Power/Main");
}

/// A hole's row that lacks cells is refused in words that name only the cells it lacks, in each language: the kind and
/// the size where the place was typed, the size alone once the kind is, the place and the kind where only a size was.
#[test]
fn a_hole_row_names_only_the_cells_it_lacks() {
    let mut s = common::sample();
    let mut d = s.new_part_draft().expect("a new part");
    d.to_library = false;
    for (f, v) in [
        ("manufacturer", "Acme"),
        ("part_number", "OWN-HOLES"),
        ("mech.width", "100"),
        ("mech.height", "100"),
        ("mech.mount_kind", "door_cutout"),
    ] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    assert!(d.add_table_row("mech.holes"));
    let said = |s: &mut Session, d: &ew_api::PartSheet| match s.new_part_command(d) {
        Err(PartDraftError::Field(m)) => {
            ["en-GB", "nl-NL"].map(|lang| ew_api::catalogue().text_or_english(&m.text, lang))
        }
        other => panic!("refused in words: {:?}", other.map(|_| ())),
    };
    for (f, v) in [("mech.holes[0].x", "20"), ("mech.holes[0].y", "20")] {
        s.set_draft_field(&mut d, f, v).expect(f);
    }
    assert_eq!(
        said(&mut s, &d),
        [
            "Hole 1 needs a kind and a size.",
            "Gat 1 heeft een soort en een maat nodig."
        ]
    );
    s.set_draft_field(&mut d, "mech.holes[0].hole.kind", "fixing")
        .expect("a kind");
    assert_eq!(
        said(&mut s, &d),
        ["Hole 1 needs a size.", "Gat 1 heeft een maat nodig."]
    );
    s.set_draft_field(&mut d, "mech.holes[0].hole.size", "M3")
        .expect("a screw");
    assert!(d.add_table_row("mech.holes"));
    s.set_draft_field(&mut d, "mech.holes[1].hole.size", "M3")
        .expect("a size typed first");
    assert_eq!(
        said(&mut s, &d),
        [
            "Hole 2 needs an X, a Y and a kind.",
            "Gat 2 heeft een X, een Y en een soort nodig."
        ]
    );
}

/// A pin's potential that is none of the list is refused with `error-part-pin-role` in both languages (a duplicate
/// key in `session.ftl` previously masked this wording).
#[test]
fn an_unknown_pin_potential_is_refused_in_words() {
    let s = common::new_project(7);
    let mut d = s.new_part_draft().expect("a new part");
    let pin = d.add_pin(Some("1"));
    let Err(PartDraftError::Field(m)) = d.set_pin(pin, None, Some("bogus"), None) else {
        panic!("unknown potential role must be refused");
    };
    assert_eq!(m.text.key(), "error-part-pin-role");
    assert_eq!(
        ["en-GB", "nl-NL"].map(|l| ew_api::catalogue().text_or_english(&m.text, l)),
        [
            "bogus is not a potential a pin can carry",
            "bogus is geen potentiaal die een aansluiting kan voeren",
        ]
    );
}

/// Every table of the sheet takes its rows in the order a person types them (FT-2815): saved and opened again, the sheet
/// shows them all, those of a list that has a key in the order of its keys and those of any other list as typed.
#[test]
fn a_table_is_saved_whatever_order_its_rows_are_typed_in() {
    type Cells = &'static [(&'static str, &'static str)];
    /// A table by its path, the card its sheet starts from, what is typed beside it, its rows, and whether they have a key.
    type Case = (&'static str, &'static str, Cells, [Cells; 2], bool);
    let cases: [Case; 7] = [
        (
            "variants",
            "terminal",
            &[],
            [
                &[("key", "24v"), ("name", "24 V")],
                &[("key", "230v"), ("name", "230 V")],
            ],
            true,
        ),
        (
            "cp_pattern",
            "device",
            // The second piece's pins are named first, so the first piece's stand after them.
            &[
                ("pieces[1].what", "ew.fn.contact-no"),
                ("pieces[1].pins", "13, 14"),
                ("pieces[0].what", "ew.fn.coil"),
                ("pieces[0].pins", "A1, A2"),
            ],
            [&[("csa_max", "2.5")], &[("csa_max", "4")]],
            true,
        ),
        (
            "accessories",
            "terminal",
            &[],
            [
                &[("part", "EW-GEN-EP-1"), ("qty", "2"), ("per", "strip")],
                &[("part", "EW-GEN-EB-1"), ("qty", "1"), ("per", "rail_group")],
            ],
            false,
        ),
        (
            "configured.components",
            "device",
            &[("kind", "configured"), ("configured.order_code", "CFG-1")],
            [
                &[("part", "EW-GEN-TRM-1"), ("qty", "2")],
                &[("part", "EW-GEN-MCB-1"), ("qty", "1")],
            ],
            false,
        ),
        (
            "sections.enclosure.doors",
            "enclosure",
            &[],
            [
                &[("hinge", "right"), ("width", "600")],
                &[("hinge", "left"), ("width", "400")],
            ],
            false,
        ),
        (
            "sections.fluid.ports",
            "flow",
            &[],
            [
                &[("designation", "2"), ("push_in_od", "8")],
                &[("designation", "1"), ("push_in_od", "6")],
            ],
            false,
        ),
        (
            "mech.holes",
            "device",
            &[
                ("mech.width", "60"),
                ("mech.height", "60"),
                ("mech.mount_kind", "screw"),
            ],
            [
                &[
                    ("x", "50"),
                    ("y", "50"),
                    ("hole.kind", "fixing"),
                    ("hole.size", "M4"),
                ],
                &[
                    ("x", "10"),
                    ("y", "10"),
                    ("hole.kind", "fixing"),
                    ("hole.size", "M3"),
                ],
            ],
            false,
        ),
    ];
    let tables: Vec<&str> = cases.iter().map(|c| c.0).collect();
    for f in ew_api::part_fields::PART_FIELDS {
        if let ew_api::part_fields::Entry::Column(table) = f.entry {
            assert!(tables.contains(&table), "a case for the table {table}");
        }
    }
    let mut s = common::sample();
    for (n, (path, start, fields, rows, keyed)) in cases.into_iter().enumerate() {
        let start = ew_api::parts::start_named(start).expect(start);
        let mut d = s.start_sheet(start).expect("its sheet");
        d.to_library = false;
        let number = format!("OWN-{n}");
        while path == "cp_pattern" && d.pieces.len() < 2 {
            d.add_piece();
        }
        let set = |d: &mut ew_api::PartSheet, field: &str, value: &str| {
            s.set_draft_field(d, field, value)
                .unwrap_or_else(|e| panic!("{field} = {value}: {e:?}"));
            s.reread(d);
        };
        for (f, v) in [("manufacturer", "Example"), ("part_number", number.as_str())]
            .iter()
            .chain(fields)
        {
            set(&mut d, f, v);
        }
        for (i, cells) in rows.iter().enumerate() {
            if d.table(path).is_none_or(|t| t.rows.len() <= i) {
                assert!(d.add_table_row(path), "{path}: a row is added");
            }
            for (member, value) in *cells {
                set(&mut d, &format!("{path}[{i}].{member}"), value);
            }
        }
        let shown = |d: &ew_api::PartSheet| {
            let t = d.table(path).expect("the table");
            let mut rows: Vec<(Option<String>, Vec<String>)> = (t.rows.iter().enumerate())
                .map(|(i, r)| (t.keys.get(i).cloned(), r.clone()))
                .collect();
            if keyed {
                rows.sort();
            }
            rows
        };
        let typed = shown(&d);
        // A row added and left empty is none; the pins' rows are the pins.
        assert_eq!(d.add_table_row(path), path != "cp_pattern", "{path}");
        let made = s
            .new_part_command(&d)
            .unwrap_or_else(|e| panic!("{path} is saved: {e:?}"));
        run(&mut s, &made.command).expect("the part is made");
        let again = s.part_draft(copy_of(&s, &number)).expect("opened again");
        assert_eq!(shown(&again), typed, "{path}");
        // One cell typed makes it a row, refused by its number for what it lacks (a door and a port lack nothing).
        if !matches!(
            path,
            "cp_pattern" | "sections.enclosure.doors" | "sections.fluid.ports"
        ) {
            let (member, value) = rows[0][0];
            d.add_table_row(path);
            s.set_draft_field(&mut d, &format!("{path}[3].{member}"), value)
                .expect("its first cell");
            let why = format!("{:?}", s.new_part_command(&d).expect_err("half filled in"));
            assert!(why.contains(&format!("{path}[3].")), "{path}: {why}");
        }
    }
}
