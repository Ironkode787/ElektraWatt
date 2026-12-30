// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parts, the one place for parts (doc 07 §5): where a part lives (doc 07 §5.8), what the list finds and that its row
//! lacks something, and Keep in my parts, on a project with a user folder and parts made from nothing.

use crate::common;

use ew_api::parts::{Lives, PartScope};
use ew_api::{AnyCommand, PartDraftError, Session, SessionOptions};
use ew_ids::Uuid;

pub(crate) fn run(s: &mut Session, cmd: &AnyCommand) {
    match s.execute(cmd) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => {
            let p = s.preview(cmd).expect("a preview");
            s.commit(p).expect("committed");
        }
        other => {
            other.expect("committed");
        }
    }
}

/// A new project whose person has a user folder under `root`.
fn project(root: &std::path::Path) -> Session {
    Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Schematic,
        SessionOptions {
            libraries: Some(common::tiers(root)),
            ..SessionOptions::default()
        },
    )
    .expect("a new project")
}

/// The copy the project holds of the part numbered `number`.
fn copy_of(s: &Session, number: &str) -> Uuid {
    s.query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .unwrap_or_else(|| panic!("the project holds {number}"))
}

/// A terminal made from nothing (no starter part copied) with its maker and number only, kept to the project
/// (`to_library` off) or saved to My parts.
fn terminal(s: &mut Session, number: &str, to_library: bool) {
    let mut sheet = s.new_part_draft().expect("a new part");
    sheet.to_library = to_library;
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", number),
        ("kind", "terminal"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    assert_eq!(s.sheet_lives(&sheet), Lives::New);
    let made = s.new_part_command(&sheet).expect("the new part's command");
    run(s, &made.command);
}

#[test]
fn a_part_lives_in_my_parts_in_the_project_alone_or_in_the_starter() {
    let tmp = ew_testdir::Tmp::new("parts-place-lives");
    let mut s = project(&tmp.0);
    terminal(&mut s, "FT-4", true);
    terminal(&mut s, "DL-2.5", false);
    let mine = s.part_draft(copy_of(&s, "FT-4")).expect("its sheet");
    assert_eq!(s.sheet_lives(&mine), Lives::Mine);
    let here = s.part_draft(copy_of(&s, "DL-2.5")).expect("its sheet");
    assert_eq!(s.sheet_lives(&here), Lives::OnlyHere);
    // The list finds both in the project, the one of My parts under My parts, and a starter part as not his.
    let numbers = |scope| -> Vec<String> {
        s.parts_find(
            "",
            scope,
            Some("terminal"),
            ew_api::parts::Lacking::Off,
            None,
            500,
        )
        .into_iter()
        .map(|f| f.offer.part_number)
        .collect()
    };
    let project_parts = numbers(PartScope::Project);
    assert!(project_parts.contains(&"FT-4".to_owned()) && project_parts.contains(&"DL-2.5".to_owned()));
    let my_parts = numbers(PartScope::Mine);
    assert!(my_parts.contains(&"FT-4".to_owned()), "{my_parts:?}");
    assert!(!my_parts.contains(&"DL-2.5".to_owned()), "{my_parts:?}");
    let starter = s
        .parts_find(
            "EW-GEN-TRM-1",
            PartScope::All,
            None,
            ew_api::parts::Lacking::Off,
            None,
            50,
        )
        .into_iter()
        .find(|f| f.offer.part_number == "EW-GEN-TRM-1")
        .expect("the starter terminal");
    assert!(
        matches!(starter.lives, Lives::NotMine { starter: true, .. }),
        "{:?}",
        starter.lives
    );
    // A terminal of a maker and a number alone lacks its size, its clamps and how it mounts: its row says so.
    let ft4 = s
        .parts_find(
            "FT-4",
            PartScope::Mine,
            None,
            ew_api::parts::Lacking::Something,
            None,
            50,
        )
        .into_iter()
        .find(|f| f.offer.part_number == "FT-4")
        .expect("found among the parts that lack something");
    assert!(ft4.lacks_something());
}

/// Keep in my parts (doc 07 §5.8): a part only in this project is written into My parts and the project's devices are
/// given that copy; with none using it, the project takes the copy by `library.embed`, and it lives in My parts.
#[test]
fn a_part_only_in_this_project_is_kept_in_my_parts() {
    let tmp = ew_testdir::Tmp::new("parts-place-keep");
    let mut s = project(&tmp.0);
    terminal(&mut s, "DL-2.5", false);
    let here = copy_of(&s, "DL-2.5");
    let keep = s
        .keep_in_my_parts(&[here])
        .expect("kept")
        .command
        .expect("a step");
    assert_eq!(keep.name, "part.keep");
    run(&mut s, &keep);
    let kept: Vec<Uuid> = s
        .query()
        .parts()
        .iter()
        .filter(|(_, c)| c.item.part_number.as_str() == "DL-2.5")
        .map(|(id, _)| id.as_uuid())
        .collect();
    assert_eq!(kept.len(), 2, "the project's own copy stays beside the kept one");
    let lives: Vec<Lives> = kept
        .iter()
        .map(|c| s.sheet_lives(&s.part_draft(*c).expect("a sheet")))
        .collect();
    assert!(
        lives.contains(&Lives::Mine) && lives.contains(&Lives::OnlyHere),
        "{lives:?}"
    );
    // Kept again (as after an Undo of the project's step): not refused, the project takes My parts' copy.
    let again = s
        .keep_in_my_parts(&[here])
        .expect("kept again")
        .command
        .expect("a step");
    run(&mut s, &again);
}

/// Part numbers that differ in capitals, spaces and dashes alone name one part of their maker (doc 07 §4.3), as the
/// imports read them: New part, saving into My parts and Keep in my parts refuse the second and name the first.
#[test]
fn a_number_written_another_way_is_the_same_part() {
    let tmp = ew_testdir::Tmp::new("parts-place-same");
    let mut s = project(&tmp.0);
    terminal(&mut s, "AB 4", false);
    let sheet = |s: &mut Session, maker: &str, number: &str| {
        let mut d = s.new_part_draft().expect("a new part");
        for (f, v) in [
            ("manufacturer", maker),
            ("part_number", number),
            ("kind", "terminal"),
        ] {
            s.set_draft_field(&mut d, f, v).expect(f);
        }
        d
    };
    let refused = |made: Result<(), PartDraftError>, number: &str, there: &str| {
        let Err(PartDraftError::Field(m)) = made else {
            panic!("{number} is a second part beside {there}")
        };
        let said: Vec<String> = m.text.args().iter().map(ew_api::TextArg::english).collect();
        assert_eq!(
            (m.text.key(), said),
            ("error-part-exists", vec![there.to_owned(), "Example".to_owned()]),
            "{number}"
        );
    };
    for number in ["AB4", "ab 4", "Ab-4", "a.b 4"] {
        let d = sheet(&mut s, "Example", number);
        refused(s.new_part_command(&d).map(drop), number, "AB 4");
    }
    for (maker, number) in [("Example", "AB 40"), ("Acme", "AB-4")] {
        let d = sheet(&mut s, maker, number);
        assert!(
            s.new_part_command(&d).is_ok(),
            "{maker} {number} is a part of its own"
        );
    }
    // My parts takes the number for the first time, written another way, and holds it from then on.
    let mine = sheet(&mut s, "Example", "ab-4");
    s.new_part_in_my_parts(&mine).expect("into My parts");
    let again = sheet(&mut s, "Example", "AB4");
    refused(s.new_part_in_my_parts(&again).map(drop), "AB4", "ab-4");
    let here = copy_of(&s, "AB 4");
    refused(s.keep_in_my_parts(&[here]).map(drop), "AB 4", "ab-4");
}

/// A dot or a slash between two digits is part of a number: New part makes `TB 25` beside `TB 2.5` and `QX-12-8` beside
/// `QX-1/2-8`, and Keep in my parts keeps both of a pair.
#[test]
fn a_dot_or_a_slash_between_digits_tells_two_parts_apart() {
    let tmp = ew_testdir::Tmp::new("parts-place-digits");
    let mut s = project(&tmp.0);
    for numbers in [["TB 2.5", "TB 25"], ["QX-1/2-8", "QX-12-8"]] {
        for number in numbers {
            terminal(&mut s, number, false);
        }
        let copies = numbers.map(|n| copy_of(&s, n));
        s.keep_in_my_parts(&copies)
            .unwrap_or_else(|e| panic!("{numbers:?} are both kept: {e:?}"));
    }
}

/// Make my own from a starter part (and so Another like it): the new part keeps where its data came from and its licence,
/// takes its own number as its key, and starts with the status of a new part; nothing else of the starter part's
/// facts (its confidence) is carried.
#[test]
fn a_part_made_from_another_keeps_its_sources_and_licence() {
    let tmp = ew_testdir::Tmp::new("parts-place-own-meta");
    let mut s = project(&tmp.0);
    let starter = s
        .library_parts()
        .into_iter()
        .find(|c| c.item.part_number.as_str() == "EW-GEN-TRM-1")
        .expect("the starter terminal");
    assert!(
        starter.item.meta.licence.is_some() && !starter.item.meta.sources.is_empty(),
        "the starter terminal says where it came from: {:?}",
        starter.item.meta
    );
    let sheet = s
        .library_part_draft(starter.library_id.as_uuid(), starter.item_id.as_uuid())
        .expect("its sheet");
    let mut own = s.new_part_draft_copying(&sheet).expect("a part of one's own");
    for (f, v) in [("manufacturer", "Example"), ("part_number", "MY-TRM")] {
        s.set_draft_field(&mut own, f, v).expect(f);
    }
    let made = s.new_part_command(&own).expect("the new part's command");
    run(&mut s, &made.command);
    let q = s.query();
    let (_, copy) = q
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == "MY-TRM")
        .expect("the project holds MY-TRM");
    let meta = &copy.item.meta;
    assert_eq!(meta.licence, starter.item.meta.licence);
    assert_eq!(meta.sources, starter.item.meta.sources);
    assert_eq!(meta.key.as_ref().map(|k| k.as_str()), Some("MY-TRM"));
    assert_eq!(meta.status, ew_schema::ItemStatus::default());
    assert!(meta.confidence.is_empty(), "{meta:?}");
}

/// Make my own carries everything the part has (doc 07 §5.4): of every part of the starter content (each kind, with
/// its functions, pins, technical data, accessories and symbols), the part its copy saves is the starter part as
/// stored, member by member, but for who it is (its number and maker, the numbers that order it or a variant of it, and
/// a variant's description: a list ordered the starter's blue terminal for his) and its facts (`meta`, whose key and status are a new part's,
/// a_part_made_from_another_keeps_its_sources_and_licence).
#[test]
fn make_my_own_carries_everything_the_part_has() {
    let tmp = ew_testdir::Tmp::new("parts-place-own-all");
    let mut s = project(&tmp.0);
    let starters = s.library_parts();
    let stored = |p: &ew_schema::Part| {
        let mut v = serde_json::to_value(p).expect("a part has a JSON form");
        let m = v.as_object_mut().expect("a part is an object");
        for identity in ["part_number", "manufacturer", "meta", "order_number", "gtin"] {
            m.remove(identity);
        }
        v
    };
    // The starter part as his own holds it: its variants without a number or a description.
    let as_his = |p: &ew_schema::Part| {
        let mut v = stored(p);
        let variants = v.get_mut("variants").and_then(serde_json::Value::as_array_mut);
        for variant in variants.into_iter().flatten() {
            let variant = variant.as_object_mut().expect("a variant is an object");
            for his in ["part_number", "order_number", "gtin", "description"] {
                variant.remove(his);
            }
        }
        v
    };
    for (n, starter) in starters.iter().enumerate() {
        let what = starter.item.part_number.as_str();
        let sheet = s
            .library_part_draft(starter.library_id.as_uuid(), starter.item_id.as_uuid())
            .expect("its sheet");
        let mut own = s.new_part_draft_copying(&sheet).expect("Make my own");
        let number = format!("MY-{n}");
        for (f, v) in [("manufacturer", "Example"), ("part_number", number.as_str())] {
            s.set_draft_field(&mut own, f, v).expect(f);
        }
        let made = s.new_part_command(&own).expect("its command");
        run(&mut s, &made.command);
        assert_eq!(
            stored(&held(&s, &number)),
            as_his(&starter.item),
            "Make my own of {what}"
        );
    }
}

/// Ready for says what a part lacks only for a feature that reads parts of its kind (doc 07 §5.7), asked of every part
/// of the starter content: the output load of a PLC module or station alone, the coil of a valve with solenoids alone,
/// no footprint or rail of an accessory (a plug, a bridge), and no pins of a piece that has none (an air service unit).
#[test]
fn a_starter_part_lacks_nothing_for_a_feature_that_does_not_read_its_kind() {
    use ew_api::part_fields::{Feature, lacks};
    let s = common::new_project(1);
    for c in s.library_parts() {
        let p = &c.item;
        let number = p.part_number.as_str();
        for l in lacks(p, &s.part_fndefs(&s.query(), p)) {
            let fields: Vec<&str> = l.fields.iter().map(|f| f.path).collect();
            match l.feature {
                Feature::OutputLoad => assert!(p.sections.plc.is_some(), "{number}: {fields:?}"),
                Feature::CoilCheck => assert!(
                    p.sections.fluid.as_ref().is_some_and(|f| !f.solenoids.is_empty()),
                    "{number}: {fields:?}"
                ),
                Feature::Footprint | Feature::RailFit => {
                    assert_ne!(p.kind, ew_schema::PartKind::Accessory, "{number}: {fields:?}");
                }
                Feature::Placing => {
                    assert!(
                        !fields.contains(&"function_template[].cps[]"),
                        "{number}: {fields:?}"
                    );
                }
                _ => {}
            }
        }
    }
}

/// A writable session on a copy of the sample whose person has a user folder under `tmp`.
pub(crate) fn sample_with_my_parts(tmp: &ew_testdir::Tmp) -> Session {
    let dir = tmp.sample("sample.ew");
    let mut store = ew_api::StoreOptions::new("0.0.0-test");
    store.state_dir = Some(tmp.0.join("state"));
    let options = SessionOptions {
        libraries: Some(common::tiers(&tmp.0)),
        ..SessionOptions::default()
    };
    Session::open(&dir, store, options, ew_api::Recovery::Keep)
        .expect("the copy opens")
        .0
}

/// Keep in my parts moves every use of the project's copy to the kept one with what it chose, in one undo step: -102F1
/// uses a part only in this project in its variant "B"; kept, it uses the kept copy in the same variant; undone, the
/// project's copy again.
#[test]
fn a_kept_part_keeps_its_devices_and_their_variants_and_undo_brings_them_back() {
    let tmp = ew_testdir::Tmp::new("parts-place-keep-used");
    let mut s = sample_with_my_parts(&tmp);
    let mut sheet = s.new_part_draft().expect("a new part");
    sheet.to_library = false;
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "MCB-HERE"),
        ("kind", "device"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    assert!(sheet.add_table_row("variants"));
    s.set_draft_field(&mut sheet, "variants[0].key", "B")
        .expect("its key");
    s.set_draft_field(&mut sheet, "variants[0].name", "B")
        .expect("its name");
    s.set_draft_field(&mut sheet, "variants[0].part_number", "MCB-HERE-B")
        .expect("its number");
    let made = s.new_part_command(&sheet).expect("the new part's command");
    run(&mut s, &made.command);
    let here = copy_of(&s, "MCB-HERE");
    let device = s.resolve_reference("tag:-102F1").expect("-102F1");
    let starter = {
        let q = s.query();
        q.devices()
            .get(ew_ids::Id::from_uuid(device))
            .and_then(|d| d.parts.first().map(|u| u.part.copy.as_uuid()))
            .expect("-102F1's part")
    };
    run(
        &mut s,
        &AnyCommand {
            name: "part.assign".into(),
            params: serde_json::json!({
                "devices": [device], "part": here, "mode": "replace", "from": starter, "variant": "B",
            }),
        },
    );
    let use_of = |s: &Session| {
        let q = s.query();
        let d = q
            .devices()
            .get(ew_ids::Id::from_uuid(device))
            .expect("the device")
            .clone();
        d.parts
            .iter()
            .map(|u| {
                (
                    u.part.copy.as_uuid(),
                    u.part.variant.as_ref().map(|v| v.as_str().to_owned()),
                )
            })
            .next()
            .expect("a part use")
    };
    assert_eq!(use_of(&s), (here, Some("B".to_owned())));
    let keep = s
        .keep_in_my_parts(&[here])
        .expect("kept")
        .command
        .expect("a step");
    assert_eq!(keep.name, "part.keep");
    run(&mut s, &keep);
    let kept = keep.params["to"]
        .as_str()
        .expect("the kept copy")
        .parse::<Uuid>()
        .expect("an ID");
    assert_ne!(kept, here);
    assert_eq!(
        use_of(&s),
        (kept, Some("B".to_owned())),
        "the device keeps its variant"
    );
    let lives = s.sheet_lives(&s.part_draft(kept).expect("its sheet"));
    assert_eq!(lives, Lives::Mine);
    s.undo(&ew_api::Origin::Gui).expect("undo");
    assert_eq!(use_of(&s), (here, Some("B".to_owned())), "one undo step");
}

/// A part of a library that is not installed (a colleague's parts, a library removed) is only in this project: his to
/// change and to keep (doc 07 §5.8). The sample's EW-GEN-MCB-1 is read as a copy of a library nobody has.
#[test]
fn a_part_of_a_library_that_is_not_installed_is_only_in_this_project() {
    let (project, records, mut lib) = common::sample_records();
    let gone = ew_ids::Uuid::from_u128(0x5eed_0000_0000_0000_0000_0000_0000_0001);
    let mut copy_id = None;
    for doc in &mut lib {
        if let ew_schema::LibDocument::Part(c) = doc
            && c.item.part_number.as_str() == "EW-GEN-MCB-1"
        {
            c.library_id = ew_ids::Id::from_uuid(gone);
            copy_id = Some(c.id.as_uuid());
        }
    }
    let s = common::session_of(project, records, lib);
    let sheet = s
        .part_draft(copy_id.expect("the sample holds EW-GEN-MCB-1"))
        .expect("its sheet");
    assert_eq!(s.sheet_lives(&sheet), Lives::OnlyHere);
    assert!(sheet.own, "his to change");
}

/// What a piece is reads as a person calls it, in both languages: the name of the starter symbol that draws its
/// function, without pins (a piece of the schematic table has its own pins, so never "Coil A1-A2" beside the pins 1
/// and 2), never the category's own entries ("A1A2 coil", "Standard check"; doc 07 §5.4).
#[test]
fn a_piece_kind_reads_without_its_functions_pins() {
    let say = |t: &ew_l10n::Text, lang| ew_api::catalogue().text_or_english(t, lang);
    let kinds = ew_api::part_pieces::piece_kinds();
    for (key, en, nl) in [
        ("ew.fn.coil", "Coil, rectangular", "Spoel, rechthoekig"),
        ("ew.fn.contact-co", "Contact, changeover", "Wisselcontact"),
        ("ew.fn.check-valve", "Check valve", "Terugslagklep"),
        (
            "ew.fn.valve-solenoid",
            "Solenoid of a valve, internal coil",
            "Magneetspoel van een ventiel, interne spoel",
        ),
    ] {
        let kind = kinds.iter().find(|k| k.key == key).expect("a piece");
        assert_eq!(say(&kind.words, "en-GB"), en);
        assert_eq!(say(&kind.words, "nl-NL"), nl);
    }
}

/// The sheet and its contents list the groups the start asked for or that hold a value (doc 07 §5.5): a contactor made
/// as a device lists no network ports and no PLC section, new or saved and opened again; a module lists both.
#[test]
fn a_device_lists_no_network_ports_or_plc_and_a_module_does() {
    use ew_api::part_fields::Group;
    let tmp = ew_testdir::Tmp::new("parts-place-groups");
    let mut s = project(&tmp.0);
    let start = |name| ew_api::parts::start_named(name).expect(name);
    let mut sheet = s.start_sheet(start("device")).expect("a device");
    for (f, v) in [("manufacturer", "Example"), ("part_number", "K-1")] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    let none = |groups: Vec<Group>| !groups.contains(&Group::Ports) && !groups.contains(&Group::Plc);
    assert!(none(sheet.sections()), "{:?}", sheet.sections());
    let made = s.new_part_command(&sheet).expect("the new part's command");
    run(&mut s, &made.command);
    let again = s.part_draft(copy_of(&s, "K-1")).expect("its sheet");
    assert!(again.own, "his own");
    assert!(none(again.sections()), "{:?}", again.sections());
    let module = s.start_sheet(start("module")).expect("a module").sections();
    assert!(
        module.contains(&Group::Ports) && module.contains(&Group::Plc),
        "{module:?}"
    );
}

/// A fitting is neither drawn nor mounted in a cabinet (doc 07, pneumatic parts, rule 8): its start's sheet opens on
/// Identity, its documents and Pneumatics, which asks its thread, its tube and its form, without pins and without a
/// width to lack, as it opens, before a maker and a number are typed.
#[test]
fn the_fitting_start_opens_on_its_pneumatics() {
    use ew_api::part_fields::Group;
    let tmp = ew_testdir::Tmp::new("parts-place-fitting");
    let s = project(&tmp.0);
    let fitting = ew_api::parts::start_named("fitting").expect("fitting");
    let groups = s.start_sheet(fitting).expect("a fitting").sections();
    assert_eq!(
        groups.get(..3),
        Some(&[Group::Identity, Group::Documents, Group::Valve][..]),
        "{groups:?}"
    );
    for left_out in [Group::Schematic, Group::Connections, Group::Cabinet] {
        assert!(!groups.contains(&left_out), "{groups:?}");
    }
}

/// The Cylinder group is a cylinder's alone (doc 07 §5.14 rule 8): a tube of one's own, with its pneumatic data typed,
/// neither shows it nor offers to add it, nor any group of a pneumatic part; a valve neither shows nor offers it; a
/// cylinder shows it.
#[test]
fn the_cylinder_group_is_a_cylinders_alone() {
    use ew_api::part_fields::Group;
    let tmp = ew_testdir::Tmp::new("parts-place-cylinder");
    let s = project(&tmp.0);
    let start = |name| ew_api::parts::start_named(name).expect(name);
    let mut tube = s.start_sheet(start("tube")).expect("a tube");
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "T-4"),
        ("sections.fluid.tube.od", "4"),
        ("sections.fluid.tube.id", "2.5"),
    ] {
        s.set_draft_field(&mut tube, f, v).expect(f);
    }
    s.reread(&mut tube);
    assert!(tube.read().sections.fluid.is_some(), "the tube's pneumatic data");
    let groups =
        |d: &ew_api::PartSheet| -> Vec<Group> { d.sections().into_iter().chain(d.groups_to_add()).collect() };
    for g in [Group::Cylinder, Group::Valve, Group::Schematic] {
        assert!(!groups(&tube).contains(&g), "{g:?}: {:?}", groups(&tube));
    }
    let valve = s.start_sheet(start("valve")).expect("a valve");
    assert!(!groups(&valve).contains(&Group::Cylinder), "{:?}", groups(&valve));
    let cylinder = s.start_sheet(start("cylinder")).expect("a cylinder");
    assert!(
        cylinder.sections().contains(&Group::Cylinder),
        "{:?}",
        groups(&cylinder)
    );
}

/// Writes `id` at the dotted `path` of `v` (a link's field of the link table), making each member on the way and one
/// entry of an empty list; `false` where a member on the way is no object (a variant spelt as a word).
fn write_at(v: &mut serde_json::Value, path: &[&str], id: &str) -> bool {
    use serde_json::{Value, json};
    let Some((head, rest)) = path.split_first() else {
        *v = Value::String(id.to_owned());
        return true;
    };
    let (name, each) = head.strip_suffix("[]").map_or((*head, false), |n| (n, true));
    let Some(object) = v.as_object_mut() else {
        return false;
    };
    let member = object.entry(name).or_insert(Value::Null);
    if member.is_null() {
        *member = if each { json!([]) } else { json!({}) };
    }
    if !each {
        return write_at(member, rest, id);
    }
    let Some(items) = member.as_array_mut() else {
        return false;
    };
    if items.is_empty() {
        items.push(json!({}));
    }
    write_at(&mut items[0], rest, id)
}

/// How many members of the dotted `path` `v` holds already: the record that is most like a referrer of the link.
fn depth_at(v: &serde_json::Value, path: &[&str]) -> usize {
    let Some((head, rest)) = path.split_first() else {
        return 0;
    };
    let name = head.strip_suffix("[]").unwrap_or(head);
    match v.get(name) {
        Some(serde_json::Value::Array(items)) => 1 + items.first().map_or(0, |i| depth_at(i, rest)),
        Some(m) if !m.is_null() => 1 + depth_at(m, rest),
        _ => 0,
    }
}

/// `v` read as a record, each member it lacks (serde names it and where) given the first of a few plain values that
/// reads: an entry made for a link has what its record needs beside the part.
fn as_record(mut v: serde_json::Value) -> Result<ew_schema::Record, String> {
    use serde_json::json;
    let read = |v: &serde_json::Value| {
        serde_json::from_value::<ew_schema::Record>(v.clone()).map_err(|e| e.to_string())
    };
    for _ in 0..32 {
        let e = match read(&v) {
            Ok(r) => return Ok(r),
            Err(e) => e,
        };
        let lacks = e
            .split_once("missing field `")
            .and_then(|(_, rest)| rest.split_once('`'))
            .map(|(field, rest)| {
                let at = rest
                    .split_once("at \"")
                    .and_then(|(_, r)| r.split_once('"'))
                    .map_or("", |(a, _)| a);
                (field.to_owned(), at.to_owned())
            });
        let Some((field, at)) = lacks else {
            return Err(e);
        };
        let given = [
            json!(0),
            json!("0"),
            json!(Uuid::nil()),
            json!("x"),
            json!({}),
            json!([]),
        ]
        .into_iter()
        .find_map(|value| {
            let mut t = v.clone();
            t.pointer_mut(&at)?.as_object_mut()?.insert(field.clone(), value);
            let still = read(&t).err().is_some_and(|m| {
                m.contains(&format!("{at}/{field}")) || (m.contains(&format!("`{field}`")) && m.contains(&at))
            });
            (!still).then_some(t)
        });
        match given {
            Some(t) => v = t,
            None => return Err(e),
        }
    }
    Err("too many members lacking".to_owned())
}

/// The link paths through which the project names part copy `copy`, as the model's typed readers see them.
#[allow(clippy::disallowed_methods)]
fn naming(s: &Session, copy: Uuid) -> std::collections::BTreeSet<String> {
    let key = (ew_schema::Kind::Part, ew_ids::Id::from_uuid(copy));
    s.world()
        .model
        .referrers(&key)
        .into_iter()
        .map(|(link, _)| link.path())
        .collect()
}

/// Keep in my parts moves every use of a part copy (doc 07 §5.8): a project in which every part-copy link of
/// the link table names one copy (each written at the link's own path into the record most like its referrer, so a
/// path that does not match the record's form names nothing), kept, names the kept copy through every link and the old
/// one through none.
#[test]
fn keep_moves_every_use_the_link_table_holds() {
    let tmp = ew_testdir::Tmp::new("parts-place-every-link");
    let (mut project, mut records, mut lib) = common::sample_records();
    // EW-GEN-MCB-1 read as a copy of a library nobody has: only in this project, his to keep.
    let gone = Uuid::from_u128(0x5eed_0000_0000_0000_0000_0000_0000_0002);
    let mut old = None;
    for doc in &mut lib {
        if let ew_schema::LibDocument::Part(c) = doc
            && c.item.part_number.as_str() == "EW-GEN-MCB-1"
        {
            c.library_id = ew_ids::Id::from_uuid(gone);
            old = Some(c.id.as_uuid());
        }
    }
    let old = old.expect("the sample holds EW-GEN-MCB-1");
    let links: std::collections::BTreeSet<String> = ew_model::LINKS
        .iter()
        .filter(|l| l.to == ew_schema::Kind::Part && !l.lib_ref)
        .map(ew_model::LinkDecl::path)
        .collect();
    let mut missing = Vec::new();
    for link in ew_model::LINKS
        .iter()
        .filter(|l| l.to == ew_schema::Kind::Part && !l.lib_ref)
    {
        let path: Vec<&str> = link.field.split('.').collect();
        if link.from == ew_schema::Kind::Project {
            let mut v = serde_json::to_value(&project).expect("the project");
            assert!(write_at(&mut v, &path, &old.to_string()), "{}", link.path());
            project = serde_json::from_value(v).unwrap_or_else(|e| panic!("{}: {e}", link.path()));
            continue;
        }
        let mut candidates: Vec<(usize, usize)> = (records.iter().enumerate())
            .filter(|(_, r)| r.kind() == Some(link.from))
            .map(|(i, r)| (depth_at(&serde_json::to_value(r).expect("a record"), &path), i))
            .collect();
        candidates.sort_by_key(|(d, i)| (std::cmp::Reverse(*d), *i));
        let mut why = String::new();
        let written = candidates.into_iter().find_map(|(_, i)| {
            let mut v = serde_json::to_value(&records[i]).ok()?;
            write_at(&mut v, &path, &old.to_string()).then_some(())?;
            as_record(v).map(|r| (i, r)).map_err(|e| why = e).ok()
        });
        match written {
            Some((i, record)) => records[i] = record,
            // No record of the kind in the sample: a new one, its other members as little as reads.
            None if !records.iter().any(|r| r.kind() == Some(link.from)) => {
                let id = Uuid::from_u128(0x5eed_0000_0000_0000_0000_0000_0001_0000 + records.len() as u128);
                let mut v = serde_json::json!({"$k": link.from.name(), "id": id});
                assert!(write_at(&mut v, &path, &old.to_string()), "{}", link.path());
                match as_record(v) {
                    Ok(r) => records.push(r),
                    Err(e) => missing.push(format!("{}: {e}", link.path())),
                }
            }
            None => missing.push(format!("{}: {why}", link.path())),
        }
    }
    assert_eq!(
        missing,
        Vec::<String>::new(),
        "a record names a copy at every link"
    );
    let options = SessionOptions {
        libraries: Some(common::tiers(&tmp.0)),
        ..SessionOptions::default()
    };
    let mut s = Session::from_records(project, records, lib, options).expect("the records form a model");
    assert_eq!(naming(&s, old), links, "every link names the copy");
    let keep = s.keep_in_my_parts(&[old]).expect("kept").command.expect("a step");
    run(&mut s, &keep);
    let kept: Uuid = keep.params["to"]
        .as_str()
        .and_then(|t| t.parse().ok())
        .expect("the kept copy");
    // Every link names the kept copy, but an accessory choice: the transaction's stale-choice rule drops a choice whose
    // accessory no part of its device names, and the choice made here names none (its `of` is made up).
    let new = naming(&s, kept);
    let lost: Vec<&String> = links.difference(&new).collect();
    assert!(
        lost.iter().all(|l| l.contains("accessory_choices")),
        "{lost:?} name it no more"
    );
    assert!(naming(&s, old).is_empty(), "no link names the old copy");
}

/// Nothing of a part is lost by changing another piece of it (doc 07 §5.6): a part only in this project whose first
/// piece names a symbol only the project holds (its library is not installed) keeps that symbol when its second
/// piece's pins change.
#[test]
fn changing_one_piece_keeps_another_piece_s_symbol_the_project_alone_holds() {
    let (project, records, mut lib) = common::sample_records();
    let gone = ew_ids::Uuid::from_u128(0x5eed_0000_0000_0000_0000_0000_0000_0002);
    let symbol: ew_schema::LibRef = serde_json::from_value(serde_json::json!({
        "library": gone, "item": ew_ids::Uuid::from_u128(0x5eed_0000_0000_0000_0000_0000_0000_0003), "version_req": "*"
    }))
    .expect("a reference");
    let mut copy_id = None;
    for doc in &mut lib {
        if let ew_schema::LibDocument::Part(c) = doc
            && copy_id.is_none()
            && c.item.function_template.len() >= 2
            && c.item
                .function_template
                .iter()
                .all(|t| t.fndef.extra.contains_key("key"))
        {
            c.library_id = ew_ids::Id::from_uuid(gone);
            c.item.function_template[0].symbol = Some(symbol.clone());
            copy_id = Some(c.id.as_uuid());
        }
    }
    let s = common::session_of(project, records, lib);
    let mut sheet = s
        .part_draft(copy_id.expect("a part of two pieces"))
        .expect("its sheet");
    assert!(sheet.pieces.len() >= 2, "{:?}", sheet.pieces);
    // Its second piece's last pin renamed (a piece keeps every pin of its function named).
    let last = sheet.pieces[1].pins.len() - 1;
    s.set_draft_field(&mut sheet, &format!("pieces[1].pins[{last}]"), "X99")
        .expect("its second piece's pins");
    let cmd = s.part_edit_plan(&sheet).expect("the change").command;
    let part: ew_schema::Part = serde_json::from_value(cmd.params["part"].clone()).expect("the part");
    let renamed = part
        .cp_pattern
        .iter()
        .find(|c| c.designation.as_str() == "X99")
        .map(|c| c.idx);
    assert!(
        renamed.is_some_and(|i| part.function_template[1].cps.contains(&i)),
        "its second piece changed"
    );
    assert_eq!(
        part.function_template[0].symbol,
        Some(symbol),
        "the first piece keeps its symbol"
    );
}

/// The sample's first part of several pieces (EW-GEN-CON-1), as a part only in this project (its library not
/// installed), its template changed by `change` first: the session and its copy.
fn pieces_part(change: impl FnOnce(&mut ew_schema::Part)) -> (Session, Uuid) {
    let (project, records, mut lib) = common::sample_records();
    let gone = ew_ids::Uuid::from_u128(0x5eed_0000_0000_0000_0000_0000_0000_0004);
    let mut change = Some(change);
    let mut copy_id = None;
    for doc in &mut lib {
        if let ew_schema::LibDocument::Part(c) = doc
            && copy_id.is_none()
            && c.item.function_template.len() >= 3
            && c.item
                .function_template
                .iter()
                .all(|t| t.fndef.extra.contains_key("key"))
        {
            c.library_id = ew_ids::Id::from_uuid(gone);
            if let Some(change) = change.take() {
                change(&mut c.item);
            }
            copy_id = Some(c.id.as_uuid());
        }
    }
    (
        common::session_of(project, records, lib),
        copy_id.expect("a part of three pieces"),
    )
}

/// A symbol only the project holds, by a library nobody has.
fn project_only_symbol(n: u128) -> ew_schema::LibRef {
    serde_json::from_value(serde_json::json!({
        "library": ew_ids::Uuid::from_u128(0x5eed_0000_0000_0000_0000_0000_0000_0005), "item": ew_ids::Uuid::from_u128(n),
        "version_req": "*"
    }))
    .expect("a reference")
}

/// A piece is matched by what it is in the stored template, not by where its row stands: the first row of three
/// removed, the third keeps the symbol only the project holds.
#[test]
fn removing_a_piece_keeps_a_later_piece_s_symbol() {
    let symbol = project_only_symbol(6);
    let (s, copy) = pieces_part(|p| p.function_template[2].symbol = Some(symbol.clone()));
    let mut sheet = s.part_draft(copy).expect("its sheet");
    let third = sheet.pieces[2].clone();
    assert!(sheet.remove_piece(0), "the first row removed");
    let part: ew_schema::Part =
        serde_json::from_value(s.part_edit_plan(&sheet).expect("the change").command.params["part"].clone())
            .expect("the part");
    let kept = part.function_template.iter().find(|t| {
        t.fndef.extra.get("key").and_then(|k| k.as_str()) == Some(third.what.as_str()) && t.symbol.is_some()
    });
    assert_eq!(
        kept.and_then(|t| t.symbol.clone()),
        Some(symbol),
        "{:?}",
        part.function_template
    );
}

/// What the pieces table does not show (the box entry, an entry without a key) is written back as it was when a piece
/// changes.
#[test]
fn changing_a_piece_keeps_the_entries_the_table_does_not_show() {
    let mut extra: Vec<ew_schema::TemplateFn> = Vec::new();
    let (s, copy) = pieces_part(|p| {
        let mut boxed = p.function_template[0].clone();
        boxed
            .fndef
            .extra
            .insert("key".into(), serde_json::json!(ew_schema::starter::FN_BLACKBOX));
        boxed.main = false;
        boxed.symbol = None;
        let mut unkeyed = p.function_template[1].clone();
        unkeyed.fndef.extra.remove("key");
        unkeyed.main = false;
        p.function_template.insert(1, unkeyed);
        p.function_template.push(boxed);
    });
    {
        let q = s.query();
        let c = q
            .parts()
            .get(ew_ids::Id::from_uuid(copy))
            .expect("the copy")
            .clone();
        let shown = |t: &ew_schema::TemplateFn| {
            t.fndef
                .extra
                .get("key")
                .and_then(|k| k.as_str())
                .is_some_and(|k| k != ew_schema::starter::FN_BLACKBOX)
        };
        extra.extend(c.item.function_template.iter().filter(|t| !shown(t)).cloned());
    }
    assert_eq!(extra.len(), 2, "a box entry and one without a key");
    let mut sheet = s.part_draft(copy).expect("its sheet");
    let last = sheet.pieces[1].pins.len() - 1;
    s.set_draft_field(&mut sheet, &format!("pieces[1].pins[{last}]"), "X99")
        .expect("a piece changed");
    let part: ew_schema::Part =
        serde_json::from_value(s.part_edit_plan(&sheet).expect("the change").command.params["part"].clone())
            .expect("the part");
    for e in &extra {
        assert!(part.function_template.contains(e), "kept as it was: {e:?}");
    }
}

/// A new part of My parts that comes with a part the project holds at another version than My parts does: the Save
/// is refused in words that name that part by its maker and number with the way on, never by its copy's identifier.
#[test]
fn a_save_that_meets_another_version_names_the_part() {
    let tmp = ew_testdir::Tmp::new("parts-place-other-version");
    let mut s = project(&tmp.0);
    terminal(&mut s, "EP-1", true);
    // My parts' EP-1 changes; the project keeps the copy it took.
    let mut sheet = s.part_draft(copy_of(&s, "EP-1")).expect("its sheet");
    s.set_draft_field(&mut sheet, "description", "changed in My parts")
        .expect("a description");
    let save = s.own_parts_save(&[&sheet]).expect("planned");
    s.write_own_save(&save).expect("written, the card not applied");
    let mut new = s.new_part_draft().expect("a new part");
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "TB-1"),
        ("kind", "terminal"),
    ] {
        s.set_draft_field(&mut new, f, v).expect(f);
    }
    assert!(new.add_table_row("accessories"));
    for (f, v) in [("part", "EP-1"), ("qty", "1"), ("per", "strip")] {
        s.set_draft_field(&mut new, &format!("accessories[0].{f}"), v)
            .expect(f);
    }
    let Err(ew_api::PartDraftError::Field(m)) = s.new_part_command(&new) else {
        panic!("refused")
    };
    assert_eq!(m.text.key(), "error-part-other-version-held", "{m:?}");
    assert_eq!(m.text.args()[0].english(), "Example EP-1", "{m:?}");
    assert!(
        !m.text
            .args()
            .iter()
            .map(ew_api::TextArg::english)
            .any(|a| a.parse::<Uuid>().is_ok() || a.contains('-') && a.len() > 30),
        "{m:?}"
    );
}

/// Keep in my parts where the user folder exists in the settings but My parts cannot be made there (here a file stands
/// where its folder would be, as a drive that is not there or a folder that cannot be written does): refused with
/// that folder and the reason, not as a window that has no folder of its own.
#[test]
fn keep_where_my_parts_cannot_be_made_says_where_and_why() {
    let tmp = ew_testdir::Tmp::new("parts-place-keep-not-made");
    let blocked = tmp.0.join("blocked");
    std::fs::write(&blocked, b"not a folder").expect("a file");
    let mut tiers = common::tiers(&tmp.0);
    tiers.user = blocked.join("libraries");
    let mut s = Session::new_project(
        ew_api::ProjectTemplate::Builtin,
        ew_api::NewProjectKind::Schematic,
        SessionOptions {
            libraries: Some(tiers),
            ..SessionOptions::default()
        },
    )
    .expect("a new project");
    terminal(&mut s, "DL-2.5", false);
    let Err(ew_api::PartDraftError::Field(m)) = s.keep_in_my_parts(&[copy_of(&s, "DL-2.5")]) else {
        panic!("refused")
    };
    assert_eq!(m.text.key(), "error-part-keep-not-made", "{m:?}");
    assert!(m.text.args()[0].english().contains("blocked"), "{m:?}");
}

/// FT-2370: a refused Save when the target library is missing from the registry's list names the library instead of
/// leaving `{ $p0 }` empty (which printed `" could not be written: …"`).
#[test]
fn unwritable_unnamed_library_names_itself_on_save() {
    let tmp = ew_testdir::Tmp::new("parts-place-unnamed-lib");
    let mut s = project(&tmp.0);
    terminal(&mut s, "TB-OWN-RO", true);
    let mut sheet = s
        .part_draft(copy_of(&s, "TB-OWN-RO"))
        .expect("project draft of My parts copy");
    s.set_draft_field(&mut sheet, "description", "edited")
        .expect("description");
    let save = s.own_parts_save(&[&sheet]).expect("planned");
    // Drop the writable library from the registry before write_own_save runs, simulating an unmounted/gone target.
    let gone = ew_api::library::LibraryTiers::under(
        &tmp.0.join("gone_user"),
        &tmp.0.join("gone_cache"),
        vec![],
        vec![],
    );
    *s.libraries_mut() = ew_api::library::Registry::open(&gone).unwrap();
    let Err(ew_api::PartDraftError::Field(m)) = s.write_own_save(&save) else {
        panic!("expected write error");
    };
    assert_eq!(m.text.key(), "error-part-library", "{m:?}");
    assert_eq!(m.text.args()[0].english(), "My parts", "{m:?}");
}

/// The part the project holds numbered `number`.
fn held(s: &Session, number: &str) -> ew_schema::Part {
    s.query()
        .parts()
        .get(ew_ids::Id::from_uuid(copy_of(s, number)))
        .map(|c| c.item.clone())
        .expect("held")
}

/// What a terminal part's template and pins hold, to compare two parts: each template entry's function and pins, each
/// pin's designation, level, side and clamp.
fn terminal_shape(p: &ew_schema::Part) -> (Vec<(String, Vec<u16>)>, Vec<String>) {
    let template = p
        .function_template
        .iter()
        .map(|t| {
            (
                format!("{}:{}", t.fndef.library.as_uuid(), t.fndef.item.as_uuid()),
                t.cps.clone(),
            )
        })
        .collect();
    let mut pins: Vec<String> = p
        .cp_pattern
        .iter()
        .map(|c| {
            format!(
                "{} {:?} {:?} {:?}",
                c.designation.as_str(),
                c.level,
                c.side,
                c.clamp
            )
        })
        .collect();
    pins.sort();
    (template, pins)
}

/// A terminal part made from another keeps what the other holds (doc 07 §5.4): Make my own of every terminal part of
/// the starter content, saved and opened again, and New part like this of that one, hold the starter part's functions
/// (a protective earth terminal's own), pins, levels, sides and clamps (its rail foot, a twin's third clamp); a change
/// of the levels makes the template anew, a new pin taking the next free clamp.
#[test]
fn a_terminal_made_from_another_keeps_its_functions_and_clamps() {
    let tmp = ew_testdir::Tmp::new("parts-place-own-terminal");
    let mut s = project(&tmp.0);
    let terminals: Vec<_> = s
        .library_parts()
        .into_iter()
        .filter(|c| c.item.kind == ew_schema::PartKind::Terminal)
        .collect();
    assert!(!terminals.is_empty(), "the starter content has terminal parts");
    for (n, starter) in terminals.iter().enumerate() {
        let want = terminal_shape(&starter.item);
        let what = starter.item.part_number.as_str().to_owned();
        let sheet = s
            .library_part_draft(starter.library_id.as_uuid(), starter.item_id.as_uuid())
            .expect("its sheet");
        let mut own = s.new_part_draft_copying(&sheet).expect("Make my own");
        let number = format!("MY-T{n}");
        for (f, v) in [("manufacturer", "Example"), ("part_number", number.as_str())] {
            s.set_draft_field(&mut own, f, v).expect(f);
        }
        let made = s.new_part_command(&own).expect("its command");
        run(&mut s, &made.command);
        let copy = copy_of(&s, &number);
        assert_eq!(terminal_shape(&held(&s, &number)), want, "Make my own of {what}");
        let reopened = s.part_draft(copy).expect("opened again");
        let mut like = s.new_part_draft_copying(&reopened).expect("New part like this");
        let again = format!("{number}-2");
        s.set_draft_field(&mut like, "part_number", &again)
            .expect("part_number");
        let made = s.new_part_command(&like).expect("its command");
        run(&mut s, &made.command);
        assert_eq!(
            terminal_shape(&held(&s, &again)),
            want,
            "New part like this of {what}"
        );
    }
    // A change of the levels makes the template anew: a second level of EW-GEN-TRM-1 takes the next free pins, its
    // clamp a on side 1 and b on side 2 (doc 08 §6.3); a level's clamps are not typed.
    let starter = terminals
        .iter()
        .find(|c| c.item.part_number.as_str() == "EW-GEN-TRM-1")
        .expect("the starter terminal");
    let sheet = s
        .library_part_draft(starter.library_id.as_uuid(), starter.item_id.as_uuid())
        .expect("its sheet");
    let mut own = s.new_part_draft_copying(&sheet).expect("Make my own");
    assert!(matches!(
        s.set_draft_field(&mut own, "levels[0].right", "2, 3"),
        Err(PartDraftError::Refused("error-part-level-clamp"))
    ));
    let added_level = own.levels.len() + 1;
    s.set_draft_field(&mut own, "levels", &added_level.to_string())
        .expect("one level more");
    for (f, v) in [("manufacturer", "Example"), ("part_number", "MY-T2L")] {
        s.set_draft_field(&mut own, f, v).expect(f);
    }
    let made = s.new_part_command(&own).expect("its command");
    run(&mut s, &made.command);
    let item = held(&s, "MY-T2L");
    let level = u8::try_from(added_level).expect("a level");
    let mut added: Vec<_> = item
        .cp_pattern
        .iter()
        .filter(|c| c.level == Some(level))
        .map(|c| (c.side.clone(), c.clamp.clone()))
        .collect();
    added.sort_by_key(|(side, _)| format!("{side:?}"));
    assert_eq!(
        added,
        [
            (
                Some(ew_schema::Side::Side1),
                Some(ew_schema::ClampKey::Clamp('a'))
            ),
            (
                Some(ew_schema::Side::Side2),
                Some(ew_schema::ClampKey::Clamp('b'))
            )
        ]
    );
}

/// A piece changed from a normally open to a normally closed contact brings the NC contact's definition along on Save,
/// even where another item the part names is in no library any more (here its maker, taken out of My parts after the
/// part was made): each item's closure comes on its own.
#[test]
fn changing_a_piece_from_contact_no_to_contact_nc_embeds_contact_nc_on_save() {
    let tmp = ew_testdir::Tmp::new("parts-place-no-to-nc");
    let mut s = project(&tmp.0);
    let mut sheet = s.new_part_draft().expect("a new part");
    sheet.to_library = true;
    for (f, v) in [
        ("manufacturer", "Example"),
        ("part_number", "AUX-NO-TO-NC"),
        ("kind", "device"),
    ] {
        s.set_draft_field(&mut sheet, f, v).expect(f);
    }
    sheet.add_piece();
    s.set_draft_field(&mut sheet, "pieces[0].what", "ew.fn.contact-no")
        .expect("contact-no");
    s.set_draft_field(&mut sheet, "pieces[0].pins", "13, 14")
        .expect("pins");
    let made = s.new_part_command(&sheet).expect("the new part's command");
    run(&mut s, &made.command);
    let has_nc = |s: &Session| {
        s.query().fndefs().iter().any(|(_, c)| {
            c.item
                .meta
                .key
                .as_ref()
                .is_some_and(|k| k.as_str() == "ew.fn.contact-nc")
        })
    };
    assert!(!has_nc(&s), "project starts without ew.fn.contact-nc");
    let maker = held(&s, "AUX-NO-TO-NC").manufacturer;
    s.libraries_mut()
        .remove(
            maker.library.as_uuid(),
            ew_schema::Kind::Manufacturer,
            &[maker.item.as_uuid()],
        )
        .expect("the maker taken out of My parts");

    let copy = copy_of(&s, "AUX-NO-TO-NC");
    let mut edit = s.part_draft(copy).expect("project draft");
    s.set_draft_field(&mut edit, "pieces[0].what", "ew.fn.contact-nc")
        .expect("change to contact-nc");
    let save = s.own_parts_save(&[&edit]).expect("save plans cleanly");
    let plan = save.plan.as_ref().expect("update plan");
    assert!(plan.refused.is_none(), "not refused: {:?}", plan.refused);
    s.write_own_save(&save).expect("write My parts");
    run(&mut s, &plan.command);
    assert!(has_nc(&s), "ew.fn.contact-nc embedded with the update");
    let updated = held(&s, "AUX-NO-TO-NC");
    let q = s.query();
    let fndef = q
        .fndefs()
        .get(ew_ids::v5::lib_copy_id(
            updated.function_template[0].fndef.library.as_uuid(),
            updated.function_template[0].fndef.item.as_uuid(),
        ))
        .expect("embedded fndef");
    assert_eq!(
        fndef.item.meta.key.as_ref().map(|k| k.as_str()),
        Some("ew.fn.contact-nc")
    );
}
