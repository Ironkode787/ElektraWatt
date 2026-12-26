// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A cabinet's own size (doc 12 §2.8, `Enclosure.section`): written when the cabinet is set and only then, read by
//! everything that draws or judges its body; a project of an earlier version takes it on open from the part copy it
//! drew with (the step on open), so it opens and draws as before; Change its cabinet… frames each door by the door it
//! is, and its card and the Cabinet row in Properties say the sizes.

use crate::common;
use crate::enclosure_set_part::{cabinet, cabinet_with_doors};

use ew_api::output::{PropRow, RowValue};
use ew_api::{AnyCommand, PartPick, Recovery, Session, SessionOptions, StoreOptions};
use ew_ids::{Id, Uuid};
use ew_model::{AnyRow, Op};
use ew_schema::{Device, Enclosure, EnclosureSection, Hinge, MountingSurface, Record, SurfaceKind};
use ew_testdir::Tmp;
use serde_json::json;

const MM: i64 = 1_000_000;

/// The project's first enclosure (-UC1).
fn enclosure(s: &Session) -> Id<Enclosure> {
    (s.query().table::<Enclosure>().ids().next()).expect("an enclosure")
}

/// -UC1's own section.
fn own(s: &Session) -> Option<EnclosureSection> {
    let q = s.query();
    q.table::<Enclosure>()
        .get(enclosure(s))
        .and_then(|e| e.section.clone())
}

/// The project of `s` as a build before the cabinet's own size wrote it (every enclosure without its section), opened.
fn as_older(s: &Session) -> Session {
    let model = s.world().model.clone();
    let q = ew_derive::Q::new(&model);
    let ops: Vec<Op> = (q.table::<Enclosure>().iter())
        .filter(|(_, e)| e.section.is_some())
        .map(|(_, e)| {
            let after = Enclosure {
                section: None,
                ..Enclosure::clone(e)
            };
            Op::update(AnyRow::of(Enclosure::clone(e)), AnyRow::of(after))
        })
        .collect();
    assert!(!ops.is_empty(), "a cabinet with its own size");
    let older = model
        .apply_history(&ops, model.rev().next())
        .expect("the older form");
    Session::new(older, SessionOptions::default())
}

/// Every page as the window and the exports draw it, in page order.
fn scenes(s: &Session) -> Vec<ew_scene::page::PageScene> {
    let q = s.query();
    let order = q.get::<ew_derive::PageOrder>(());
    (order.entries.iter())
        .map(|e| ew_api::output::page_scene(&q, e))
        .collect()
}

/// The faces of -UC1 as Surface… lists them: kind, place among the doors, size and whether made.
fn faces(s: &Session) -> Vec<String> {
    let q = s.query();
    (ew_derive::layout::surfaces(&q, enclosure(s)).into_iter())
        .map(|f| {
            format!(
                "{:?} {:?} {:?} {:?} {}",
                f.kind,
                f.door,
                f.doors,
                f.size,
                f.record.is_some()
            )
        })
        .collect()
}

/// -UC1's door records, left to right: each one's left edge and width in mm.
fn doors(s: &Session) -> Vec<(i64, i64)> {
    let q = s.query();
    let mut out: Vec<(i64, i64)> = (q.table::<MountingSurface>().iter())
        .filter(|(_, m)| m.kind == SurfaceKind::Door)
        .map(|(_, m)| {
            let (w, _) = ew_derive::layout::sheet_size(m).expect("a sheet");
            (m.frame.t[0].0 / MM, w.0 / MM)
        })
        .collect();
    out.sort_unstable();
    out
}

/// -UC1's device.
fn uc1(s: &Session) -> Uuid {
    s.resolve_reference("tag:-UC1").expect("-UC1")
}

/// The Cabinet row of -UC1's Properties.
fn cabinet_row(s: &Session) -> PropRow {
    (s.property_sheet(&[uc1(s)]).sections.into_iter())
        .flat_map(|sec| sec.rows)
        .find(|r| r.key == "device/derived.cabinet")
        .expect("the Cabinet row")
}

/// The row's value as it is worded, in English.
fn said(row: &PropRow) -> String {
    match (&row.words[..], &row.value) {
        ([one], _) => one.english(),
        (_, RowValue::One { text, .. }) => text.clone(),
        (_, other) => format!("{other:?}"),
    }
}

/// `text` in Dutch.
fn dutch(text: &ew_api::Text) -> String {
    ew_api::catalogue().text_or_english(text, "nl-NL")
}

/// Runs `name` with `params`; its refusal's text where it is refused.
fn refusal(s: &mut Session, name: &str, params: serde_json::Value) -> ew_api::Text {
    let cmd = AnyCommand {
        name: name.into(),
        params,
    };
    match s.execute(&cmd) {
        Err(ew_api::CmdError::Rejected { text, .. }) => *text,
        other => panic!("{name}: not refused in words: {other:?}"),
    }
}

/// A face of -UC1 made by `layout.surface.add`.
fn add_face(s: &mut Session, kind: &str, door: Option<u16>) {
    let mut params = json!({"enclosure": enclosure(s).to_string(), "kind": kind});
    if let Some(i) = door {
        params["door"] = json!(i);
    }
    common::run_cmd(s, "layout.surface.add", params);
}

/// Gives -UC1 the cabinet `copy` as Change its cabinet… does: the card's plan, then Apply.
fn give(s: &mut Session, copy: Uuid) -> ew_api::output::EnclosurePartPlan {
    let plan = s
        .enclosure_part_plan(uc1(s), &PartPick::Held(copy))
        .expect("a cabinet for an enclosure's device")
        .expect("its plan");
    common::run_cmd(s, &plan.command.name, plan.command.params.clone());
    plan
}

/// The sample, and -UC1 given a cabinet of his own with two doors (600 × 800 × 250 mm) and both its doors made.
fn two_doors() -> (Session, Uuid) {
    let mut s = common::sample();
    let two = cabinet_with_doors(&mut s, "OWN-CAB-2", (600, 800, 250), (560, 760), 2);
    give(&mut s, two);
    add_face(&mut s, "door", Some(1));
    assert_eq!(doors(&s), [(0, 300), (300, 300)], "both doors made");
    (s, two)
}

/// A project an earlier version saved holds no cabinet size: opened, each cabinet takes the one its part copy gives
/// (the sample's starter cabinet: 600 × 800 × 250 mm, one door on the left, a margin of 30 mm, 200 mm to its door; no
/// plate), with no undo step and nothing marked changed, and every page draws as it did, for the starter's cabinet of
/// one door and for a cabinet of his own with two doors.
#[test]
fn an_older_project_opens_with_its_cabinets_size_and_draws_as_before() {
    let s = common::sample();
    let older = as_older(&s);
    let section = own(&older).expect("the size its part gives");
    assert_eq!(
        (section.width, section.height, section.depth),
        (
            Some(ew_units::Nm(600 * MM)),
            Some(ew_units::Nm(800 * MM)),
            Some(ew_units::Nm(250 * MM))
        )
    );
    assert_eq!(
        (
            section.doors.iter().map(|d| d.hinge.clone()).collect::<Vec<_>>(),
            section.edge_margin,
            section.usable_depth
        ),
        (
            vec![Hinge::Left],
            Some(ew_units::Nm(30 * MM)),
            Some(ew_units::Nm(200 * MM))
        )
    );
    assert!(section.plate.is_none(), "the plate's device holds the plate");
    assert_eq!(own(&older), own(&s));
    assert!(!older.is_dirty(), "the step is no edit");
    assert!(!older.history().can_undo(), "and no undo step");
    assert!(scenes(&older) == scenes(&s), "every page draws as it did");

    let (two, _) = two_doors();
    let older = as_older(&two);
    assert_eq!(own(&older), own(&two));
    assert_eq!(faces(&older), faces(&two), "Surface… lists the same doors");
    assert!(scenes(&older) == scenes(&two), "every page draws as it did");
}

/// An enclosure whose device uses no part with a cabinet section opens without a size: nothing refused on open, no
/// outline of the cabinet on its plate's page, its Cabinet row "Not known"; a face then asks for its size in words.
#[test]
fn a_cabinet_without_a_part_opens_without_a_size() {
    let (project, mut records, lib) = common::sample_records();
    let device = (records.iter())
        .find_map(|r| match r {
            Record::Enclosure(e) => Some(e.device),
            _ => None,
        })
        .expect("-UC1's enclosure");
    for r in &mut records {
        match r {
            Record::Enclosure(e) => e.section = None,
            Record::Device(d) if d.id == device => d.parts.clear(),
            _ => {}
        }
    }
    let mut s = common::session_of(project, records, lib);
    assert_eq!(own(&s), None);
    assert!(!s.is_dirty());
    let with = common::sample();
    let outline = |s: &Session| {
        let q = s.query();
        let page = (q.get::<ew_derive::PageOrder>(()).entries.iter())
            .find(|e| e.folio == "902")
            .map(|e| e.page)
            .expect("folio 902");
        let list = std::sync::Arc::clone(&ew_api::output::page_layer(&q, page, ew_dl::Layer::Surface).list);
        list.items.len()
    };
    assert_eq!(outline(&s) + 1, outline(&with), "all but the cabinet's outline");
    assert_eq!(said(&cabinet_row(&s)), "Not known");
    assert_eq!(dutch(&cabinet_row(&s).words[0]), "Niet bekend");
    assert!(cabinet_row(&s).note.is_none(), "no part to give it sizes");
    let refused = refusal(
        &mut s,
        "layout.surface.add",
        json!({"enclosure": enclosure(&with).to_string(), "kind": "left"}),
    );
    assert_eq!(
        refused.english(),
        "-UC1 was set without a size for its Left side: type its width and height, or give its part the size and \
         Change its cabinet…"
    );
    assert_eq!(
        dutch(&refused),
        "-UC1 is ingesteld zonder maat voor de Linkerzijwand: typ de breedte en hoogte, of geef zijn artikel de maat \
         en kies Kast wijzigen…"
    );
}

/// The format's first version (`fixtures/format/0.1`) holds no cabinet size: it opens with its part's (750 × 1000 ×
/// 420 mm, no plate), not marked changed and with no undo step; a save without an edit writes nothing, the first save
/// of an edit writes it, and a reopen changes nothing.
#[test]
fn an_older_projects_cabinet_size_goes_to_disk_with_the_first_saved_edit() {
    let tmp = Tmp::new("cabinet-size-open");
    let dir = tmp.path("J-E-2416.ew");
    ew_testdir::copy_dir(&common::repo().join("fixtures/format/0.1/J-E-2416.ew"), &dir);
    let store = || {
        let mut o = StoreOptions::new("0.0.0-test");
        o.state_dir = Some(tmp.path("state"));
        o
    };
    let written = |dir: &std::path::Path| -> usize {
        (std::fs::read_dir(dir.join("layout"))
            .into_iter()
            .flatten()
            .flatten())
        .map(|e| {
            std::fs::read_to_string(e.path())
                .unwrap_or_default()
                .matches("\"section\"")
                .count()
        })
        .sum()
    };
    assert_eq!(written(&dir), 0, "the fixture holds no cabinet size");
    let (mut s, _) =
        Session::open(&dir, store(), SessionOptions::default(), Recovery::Keep).expect("it opens");
    let section = own(&s).expect("its part's size");
    assert_eq!(
        (
            section.width,
            section.height,
            section.depth,
            section.plate.is_none()
        ),
        (
            Some(ew_units::Nm(750 * MM)),
            Some(ew_units::Nm(1000 * MM)),
            Some(ew_units::Nm(420 * MM)),
            true
        )
    );
    assert!(!s.is_dirty() && !s.history().can_undo());
    s.save().expect("a save without an edit");
    assert_eq!(written(&dir), 0, "nothing was written");
    let cmd = AnyCommand {
        name: "project.settings.set".into(),
        params: json!({ "member": "drawing", "value": { "wire_numbers": true } }),
    };
    s.execute(&cmd).expect("an edit");
    s.save().expect("the save of the edit");
    assert_eq!(written(&dir), 1, "the cabinet's size is on disk");
    drop(s);
    let (again, _) =
        Session::open(&dir, store(), SessionOptions::default(), Recovery::Keep).expect("it opens again");
    assert_eq!(own(&again), Some(section));
    let (_, stepped) =
        ew_commands::normalise::steps_on_open(again.world().model.clone(), &|_, _| None, &|_| None);
    assert!(
        !stepped.iter().any(|k| k.0 == ew_schema::Kind::Enclosure),
        "the step has nothing to do"
    );
}

/// Change its cabinet… and Create enclosure from a part each write the cabinet's own size, without the plate, in their
/// own step: one Undo gives the cabinet back what it had.
#[test]
fn setting_a_cabinet_writes_its_size_in_one_step() {
    let mut s = common::sample();
    let before = own(&s);
    let two = cabinet_with_doors(&mut s, "OWN-CAB-2", (800, 800, 250), (760, 760), 2);
    let part = (s.query().parts().get(Id::from_uuid(two)))
        .and_then(|c| c.item.sections.enclosure.clone())
        .expect("its cabinet section");
    assert!(part.plate.is_some(), "the part names its plate");
    give(&mut s, two);
    assert_eq!(own(&s), Some(EnclosureSection { plate: None, ..part }));
    s.undo(&ew_api::Origin::Gui).expect("Undo");
    assert_eq!(own(&s), before, "one Undo");

    let field = (s.query().structure_nodes().iter())
        .find(|(_, n)| n.code.as_str() == "FLD")
        .map(|(id, _)| id.as_uuid())
        .expect("the location +FLD");
    let starter = {
        let q = s.query();
        let device: Id<Device> = Id::from_uuid(uc1(&s));
        q.devices()
            .get(device)
            .map(|d| d.parts[0].part.copy)
            .expect("the starter cabinet")
    };
    let count = |s: &Session| s.query().table::<Enclosure>().ids().count();
    let had = count(&s);
    common::run_cmd(
        &mut s,
        "layout.enclosure.create_from_part",
        json!({"location": field.to_string(), "part": starter.to_string()}),
    );
    let made = (s.query().table::<Enclosure>().iter())
        .find(|(_, e)| e.device.as_uuid() != uc1(&s))
        .map(|(_, e)| e.section.clone())
        .expect("the new cabinet");
    assert_eq!(made, before, "the starter cabinet's size, without the plate");
    s.undo(&ew_api::Origin::Gui).expect("Undo");
    assert_eq!(count(&s), had, "one Undo");
}

/// His cabinet of two doors saved 800 mm wide and 300 deep: Save says -UC1 stays as it is, its doors and the side it
/// makes then keep the cabinet's own size, and its Cabinet row says that its part gives other sizes now, with Change
/// its cabinet…. Change its cabinet… with that part: the card's first row is the cabinet's size, and both doors take
/// 400 mm, at 0 and at 400 mm. A cabinet of one door then: the right door keeps its size and place, and the card says
/// so in both languages; a door the cabinet does not have is refused in words.
#[test]
fn change_its_cabinet_frames_each_door_by_the_door_it_is() {
    let (mut s, two) = two_doors();
    let row = cabinet_row(&s);
    assert_eq!(said(&row), "600 \u{d7} 800 \u{d7} 250 mm");
    assert!(
        row.note.is_none() && row.link.is_none(),
        "its part gives these sizes"
    );
    let params = json!({"enclosure": enclosure(&s).to_string(), "kind": "door", "door": 2});
    let refused = refusal(&mut s, "layout.surface.add", params);
    assert_eq!(refused.english(), "-UC1 has 2 door(s); choose one of them");
    assert_eq!(dutch(&refused), "-UC1 heeft 2 deur(en); kies daaruit");

    let mut sheet = s.part_draft(two).expect("its sheet");
    for (field, value) in [
        ("sections.enclosure.width", "800"),
        ("sections.enclosure.depth", "300"),
    ] {
        s.set_draft_field(&mut sheet, field, value)
            .unwrap_or_else(|e| panic!("{field}: {e:?}"));
    }
    let plan = s.part_edit_plan(&sheet).expect("a plan");
    let keys: Vec<&str> = plan.cabinet.iter().map(|t| t.key()).collect();
    assert_eq!(keys, ["part-cabinet-keeps"]);
    common::run_cmd(&mut s, &plan.command.name, plan.command.params.clone());
    assert_eq!(
        doors(&s),
        [(0, 300), (300, 300)],
        "the doors keep the cabinet's size"
    );
    let row = cabinet_row(&s);
    assert_eq!(said(&row), "600 \u{d7} 800 \u{d7} 250 mm");
    assert_eq!(
        row.note.as_ref().map(ew_api::Text::english).as_deref(),
        Some("Its part gives other sizes now: Change its cabinet… gives it those.")
    );
    assert_eq!(
        row.note.as_ref().map(dutch).as_deref(),
        Some("Zijn artikel geeft nu andere maten: Kast wijzigen… geeft hem die.")
    );
    let link = row.link.expect("Change its cabinet…");
    assert_eq!(link.actions.last().map(|a| a.0), Some("part.choose"));
    // The link is named as the command it runs.
    assert_eq!(
        (link.label.english(), dutch(&link.label)),
        ("Change its cabinet…".to_owned(), "Kast wijzigen…".to_owned())
    );
    add_face(&mut s, "left", None);
    assert!(
        faces(&s).contains(&format!(
            "Left None 2 Some(({:?}, {:?})) true",
            ew_units::Nm(250 * MM),
            ew_units::Nm(800 * MM)
        )),
        "the side of the cabinet's own depth: {:?}",
        faces(&s)
    );

    let plan = give(&mut s, two);
    let (word, old, new) = plan.cabinet.clone().expect("the cabinet's row");
    assert_eq!(
        (word.english(), old.english(), new.english()),
        (
            "Cabinet".to_owned(),
            "600 \u{d7} 800 \u{d7} 250 mm".to_owned(),
            "800 \u{d7} 800 \u{d7} 300 mm".to_owned()
        )
    );
    assert!(plan.doors_kept.is_empty());
    assert_eq!(doors(&s), [(0, 400), (400, 400)], "each door by the door it is");
    assert!(
        cabinet_row(&s).note.is_none(),
        "the cabinet has its part's sizes now"
    );

    let one = cabinet(&mut s, "OWN-CAB-1", (600, 800, 250), (560, 760));
    let plan = give(&mut s, one);
    let kept: Vec<(String, String)> = (plan.doors_kept.iter())
        .map(|t| (ew_api::catalogue().text_or_english(t, "en-GB"), dutch(t)))
        .collect();
    assert_eq!(
        kept,
        [(
            "Right door keeps its size and place: the new cabinet has 1 door.".to_owned(),
            "Rechterdeur houdt zijn maat en plaats: de nieuwe kast heeft 1 deur.".to_owned()
        )]
    );
    assert_eq!(doors(&s), [(0, 600), (400, 400)], "the right door as it was");
}

/// Change its cabinet… says under What follows which sizes change, before the card does and in its words, never that
/// nothing on the layout moves: for another cabinet, and for the part in use of a cabinet that stands apart from it. A
/// cabinet of the same sizes still moves nothing. Before, the picker said "Nothing on the layout moves." over a cabinet
/// 200 mm wider.
#[test]
fn what_follows_a_cabinet_names_the_sizes_that_change() {
    let (mut s, two) = two_doors();
    let twin = cabinet_with_doors(&mut s, "OWN-CAB-3", (600, 800, 250), (560, 760), 2);
    let wide = cabinet_with_doors(&mut s, "OWN-CAB-4", (800, 800, 300), (760, 760), 2);
    let target = ew_api::PartTarget::Devices {
        devices: vec![uc1(&s)],
        mode: ew_api::AssignMode::Replace {
            from: two,
            added: None,
        },
    };
    let layout = |s: &Session, copy: Uuid| {
        let plan = s
            .replace_plan(&target, &PartPick::Held(copy), false, &Default::default())
            .expect("a plan");
        let lead: Vec<String> = (plan.lead.iter())
            .map(|c| ew_api::catalogue().text_or_english(&c.words, "en-GB"))
            .collect();
        let lines: Vec<String> = plan.layout.iter().map(ew_api::Text::english).collect();
        (lead, lines)
    };
    let same = "Nothing on the layout moves.".to_owned();
    assert_eq!(layout(&s, twin).1, std::slice::from_ref(&same));

    let sizes = "Cabinet: 600 \u{d7} 800 \u{d7} 250 mm \u{2192} 800 \u{d7} 800 \u{d7} 300 mm".to_owned();
    let (lead, lines) = layout(&s, wide);
    assert!(lines.contains(&sizes) && !lines.contains(&same), "{lines:?}");
    let clause = format!("{} sizes of the cabinet change", lines.len());
    assert!(lead.contains(&clause), "{lead:?} for {lines:?}");

    // The part in use, saved with other sizes since.
    let mut sheet = s.part_draft(two).expect("its sheet");
    for (field, value) in [
        ("sections.enclosure.width", "800"),
        ("sections.enclosure.depth", "300"),
    ] {
        s.set_draft_field(&mut sheet, field, value)
            .unwrap_or_else(|e| panic!("{field}: {e:?}"));
    }
    let plan = s.part_edit_plan(&sheet).expect("a plan");
    common::run_cmd(&mut s, &plan.command.name, plan.command.params.clone());
    let (_, lines) = layout(&s, two);
    assert!(lines.contains(&sizes) && !lines.contains(&same), "{lines:?}");
}

/// A cabinet moved to another location (Move layout to another location…) or whose location is merged into another
/// (Merge into…) keeps its own size: the cabinet of his own with two doors, saved since with other sizes, keeps the
/// size it was set with.
#[test]
fn a_cabinet_moved_or_merged_keeps_its_own_size() {
    let location = |s: &Session, code: &str| {
        (s.query().structure_nodes().iter())
            .find(|(_, n)| n.code.as_str() == code)
            .map(|(id, _)| id.as_uuid())
            .unwrap_or_else(|| panic!("the location {code}"))
    };
    let (mut s, two) = two_doors();
    let mut sheet = s.part_draft(two).expect("its sheet");
    s.set_draft_field(&mut sheet, "sections.enclosure.width", "900")
        .expect("width");
    let plan = s.part_edit_plan(&sheet).expect("a plan");
    common::run_cmd(&mut s, &plan.command.name, plan.command.params.clone());
    let set = own(&s);
    assert_eq!(set.as_ref().and_then(|o| o.width), Some(ew_units::Nm(600 * MM)));
    let space = (s.query().table::<ew_schema::LayoutSpace>().ids().next()).expect("the layout space");
    let (field, cabinet) = (location(&s, "FLD"), location(&s, "CAB"));
    common::run_cmd(
        &mut s,
        "layout.space.move",
        json!({"space": space.to_string(), "location": field.to_string()}),
    );
    assert_eq!(own(&s), set, "moved");
    assert_eq!(doors(&s), [(0, 300), (300, 300)]);
    common::run_cmd(
        &mut s,
        "structure.merge_nodes",
        json!({"from": field.to_string(), "into": cabinet.to_string()}),
    );
    assert_eq!(own(&s), set, "merged");
    assert_eq!(doors(&s), [(0, 300), (300, 300)]);
}
