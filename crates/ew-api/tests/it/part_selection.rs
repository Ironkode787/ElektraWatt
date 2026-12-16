// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Below the shell: the part selection dialog's offers, the command a choice
//! compiles to and the sheet's draft, refusals, in-place edit and fork, over
//! The sample and a project made by the wizard, with the fixture catalogue "Fixture parts" written into a temporary user
//! tier. No test pins the number of offers or of starter parts: they assert named rows and their order.

use crate::common::{Dir, tiers};

use std::path::Path;

use ew_api::library::{LibraryTiers, Registry, starter};
use ew_api::output::{NavKind, NavRole};
use ew_api::{
    AnyCommand, ApiError, AssignMode, CopyState, Fit, NewProjectKind, OfferView, PartDraftError, PartOffer,
    PartOfferQuery, PartPick, PartTarget, ProjectTemplate, Session, SessionOptions,
};
use ew_ids::{Id, Uuid, v5};
use ew_schema::{Device, LibDocument, Part};
use serde_json::{Value, json};

const ZERO: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";

/// The reference to a starter FnDef.
fn fndef(key: &str) -> Value {
    let LibDocument::Fndef(c) = LibDocument::from_json(starter::item(key).unwrap().json).unwrap() else {
        panic!("{key} is not a FnDef")
    };
    json!({"library": ew_schema::starter::LIBRARY.to_string(), "item": c.item_id.as_uuid().to_string(), "version_req": "^0.1"})
}

fn fndef_category(key: &str) -> Value {
    let LibDocument::Fndef(c) = LibDocument::from_json(starter::item(key).unwrap().json).unwrap() else {
        panic!("{key} is not a FnDef")
    };
    serde_json::to_value(&c.item.category).unwrap()
}

fn item(lib: Uuid, number: &str) -> Uuid {
    Uuid::new_v5(&lib, number.as_bytes())
}

/// A fixture part: number, kind, description, template FnDef, CP designations.
type FixturePart = (
    &'static str,
    Option<&'static str>,
    &'static str,
    Option<&'static str>,
    &'static [&'static str],
);

/// The fixture catalogue: the manufacturer "Fixture" and six parts.
fn fixture_docs(lib: Uuid) -> Vec<LibDocument> {
    let mfr = item(lib, "manufacturer:Fixture");
    let mut docs = vec![
        LibDocument::from_value(json!({
            "$k": "manufacturer", "id": mfr.to_string(), "library_id": lib.to_string(),
            "item_id": mfr.to_string(), "version": "1.0.0", "sha256": ZERO,
            "key": "Fixture", "name": {"en": "Fixture"},
        }))
        .unwrap(),
    ];
    // (number, kind, description, template FnDef, CP designations)
    let parts: [FixturePart; 6] = [
        (
            "FX-MCB-1PN",
            None,
            "MCB 1P+N C10",
            Some("ew.fn.mcb-1pn"),
            &["1", "2", "N", "N"],
        ),
        ("FX-MCB-1P", None, "MCB 1P C10", Some("ew.fn.mcb-1p"), &["1", "2"]),
        (
            "FX-CON-1",
            None,
            "Contactor 9 A",
            Some("ew.fn.coil"),
            &["A1", "A2"],
        ),
        ("FX-ENDB-1", Some("end_bracket"), "End bracket", None, &[]),
        ("FX-BRG-1", Some("accessory"), "Plug-in bridge 2-pole", None, &[]),
        (
            "FX-MCB-OLD",
            None,
            "MCB 1P+N C10 old",
            Some("ew.fn.mcb-1pn"),
            &["1", "2", "N", "N"],
        ),
    ];
    for (number, kind, description, template, cps) in parts {
        let it = item(lib, number);
        let mut v = json!({
            "$k": "part", "id": it.to_string(), "library_id": lib.to_string(),
            "item_id": it.to_string(), "version": "1.0.0", "sha256": ZERO,
            "meta": {"key": number},
            "manufacturer": {"library": lib.to_string(), "item": mfr.to_string(), "version_req": "^1"},
            "part_number": number,
            "description": {"en": description},
            "cp_pattern": cps.iter().enumerate().map(|(i, d)| json!({"idx": i, "designation": d})).collect::<Vec<_>>(),
            "tech_data": [{"key": "rated_current", "value": {"value": "10", "unit": "A"}}],
        });
        if let Some(k) = kind {
            v["kind"] = json!(k);
        }
        if let Some(t) = template {
            v["category"] = fndef_category(t);
            v["function_template"] =
                json!([{"fndef": fndef(t), "main": true, "cps": (0..cps.len()).collect::<Vec<_>>()}]);
        }
        if number == "FX-MCB-OLD" {
            v["meta"]["status"] = json!({"deprecated": {"successor": {
                "library": lib.to_string(), "item": item(lib, "FX-MCB-1PN").to_string(), "version_req": "^1"}}});
        }
        docs.push(LibDocument::from_value(v).unwrap_or_else(|e| panic!("{number}: {e}")));
    }
    docs
}

/// A temporary user tier holding the fixture catalogue.
pub(crate) fn fixture(name: &str) -> (Dir, LibraryTiers, Uuid) {
    let root = Dir(ew_testdir::fresh_dir(name));
    let t = tiers(&root.0);
    let mut reg = Registry::open(&t).unwrap();
    let lib = reg
        .create(
            &root.0.join("data").join("libraries").join("fixture.ewlib"),
            "fixture",
            "Fixture parts",
            "CC0-1.0",
        )
        .unwrap();
    reg.write(lib, &fixture_docs(lib)).unwrap();
    (root, t, lib)
}

fn options(libraries: Option<LibraryTiers>) -> SessionOptions {
    SessionOptions {
        libraries,
        ..SessionOptions::default()
    }
}

/// The sample with the libraries of `tiers`.
pub(crate) fn sample(tiers: Option<LibraryTiers>) -> Session {
    let (project, records, lib) = crate::common::sample_records();
    Session::from_records(project, records, lib, options(tiers)).unwrap()
}

/// The sample whose parts are copies of a colleague's library that is not installed: his to change, so an edit forks
/// them (a starter part is never changed).
fn colleague_sample() -> Session {
    let (project, records, mut lib) = crate::common::sample_records();
    crate::common::as_colleagues(&mut lib);
    Session::from_records(project, records, lib, options(None)).unwrap()
}

fn device(s: &Session, tag: &str) -> Uuid {
    s.resolve_reference(&format!("tag:{tag}"))
        .unwrap_or_else(|e| panic!("no device {tag}: {e:?}"))
}

fn copy_of(s: &Session, number: &str) -> Uuid {
    s.query()
        .parts()
        .iter()
        .find(|(_, p)| p.item.part_number.as_str() == number)
        .unwrap_or_else(|| panic!("no copy {number}"))
        .0
        .as_uuid()
}

fn numbers(offers: &[PartOffer]) -> Vec<&str> {
    offers.iter().map(|o| o.part_number.as_str()).collect()
}

fn offer<'o>(offers: &'o [PartOffer], number: &str) -> &'o PartOffer {
    offers
        .iter()
        .find(|o| o.part_number == number)
        .unwrap_or_else(|| panic!("no offer {number}: {:?}", numbers(offers)))
}

fn lines(s: &Session) -> Vec<String> {
    ew_commands::rows::model_lines(&s.world().model)
        .unwrap()
        .into_iter()
        .map(|(_, l)| l)
        .collect()
}

fn commit(s: &mut Session, cmd: &AnyCommand) {
    let preview = s.preview(cmd).unwrap();
    s.commit(preview).unwrap();
}

fn part_uses(s: &Session, d: Uuid) -> Vec<Uuid> {
    s.query()
        .devices()
        .get(Id::<Device>::from_uuid(d))
        .unwrap()
        .parts
        .iter()
        .map(|u| u.part.copy.as_uuid())
        .collect()
}

/// The 1-pole breaker -102F1's main function, whose FnDef is the starter's ew.fn.mcb-1p.
fn f55_function(s: &Session) -> Uuid {
    let (function, key) = s.main_function(device(s, "-102F1")).unwrap();
    assert_eq!(key, "ew.fn.mcb-1p", "-102F1's FnDef");
    function
}

/// PS1: -102F1's offers: the 1P parts (same FnDef), then the other breakers (same category), then every other part,
/// held copies first; the deprecated part is absent; the sample's copies with a template (terminals, black boxes) rank
/// `other`.
#[test]
fn f55_offers_the_same_function_first() {
    let (_dir, t, _) = fixture("ew-api-ps1");
    let s = sample(Some(t));
    let q = PartOfferQuery {
        function: Some(f55_function(&s)),
        ..PartOfferQuery::default()
    };
    let offers = s.part_offers(&q);
    let head: Vec<(&str, Fit)> = offers[..6]
        .iter()
        .map(|o| (o.part_number.as_str(), o.fit))
        .collect();
    assert_eq!(
        head,
        [
            ("EW-GEN-MCB-1", Fit::SameFnDef),
            ("FX-MCB-1P", Fit::SameFnDef),
            // held copies first: the sample holds the 3- and the 2-pole breaker
            ("EW-GEN-MCB-3", Fit::SameCategory),
            ("EW-GEN-MCB-4", Fit::SameCategory),
            ("EW-GEN-MCB-2", Fit::SameCategory),
            ("FX-MCB-1PN", Fit::SameCategory),
        ]
    );
    let rest = &offers[6..];
    assert!(rest.iter().all(|o| o.fit == Fit::Other), "{:?}", numbers(rest));
    let first_not_held = rest.iter().position(|o| !o.held).unwrap();
    assert!(
        rest[first_not_held..].iter().all(|o| !o.held),
        "held copies first"
    );
    assert!(!numbers(&offers).contains(&"FX-MCB-OLD"));
    for number in ["EW-GEN-TRM-1", "EW-GEN-TRM-2"] {
        let o = offer(&offers, number);
        assert_eq!((o.held, o.fit), (true, Fit::Other), "{number}");
    }
    // EW-GEN-MCB-1, -102F1's part, is a held copy of the starter library.
    let mcb = offer(&offers, "EW-GEN-MCB-1");
    assert_eq!((mcb.held, mcb.fit), (true, Fit::SameFnDef));
    assert!(mcb.library.is_some(), "{:?}", mcb.library);
    // The catalogue part names its library.
    let fx = offer(&offers, "FX-MCB-1PN");
    assert_eq!(
        fx.library.as_ref().map(|l| l.1.english()),
        Some("Fixture parts".to_owned())
    );
    // Only parts that fit hides `other`.
    let fits = s.part_offers(&PartOfferQuery {
        fits_only: true,
        ..q.clone()
    });
    assert_eq!(numbers(&fits), numbers(&offers[..6]));
    // Without a function every row is `other`, in rank, held and part-number order.
    let plain = s.part_offers(&PartOfferQuery::default());
    assert!(plain.iter().all(|o| o.fit == Fit::Other));
    assert!(plain[0].held);
}

/// PS2: the text, the kind, the category, the deprecated parts, the views; a held library item is listed once.
#[test]
fn search_and_filters() {
    let (_dir, t, lib) = fixture("ew-api-ps2");
    let mut s = Session::new_project(
        ProjectTemplate::Builtin,
        NewProjectKind::Schematic,
        options(Some(t)),
    )
    .unwrap();
    let embed = s
        .embed_command(&[serde_json::from_value(json!({
            "library": lib.to_string(), "item": item(lib, "FX-MCB-1PN").to_string(), "version_req": "^1"}))
        .unwrap()])
        .unwrap();
    s.execute(&embed).unwrap();
    let find = |q: PartOfferQuery| s.part_offers(&q);
    let text = |t: &str| PartOfferQuery {
        text: t.into(),
        ..PartOfferQuery::default()
    };
    let exact = find(text("FX-MCB-1P"));
    assert_eq!(
        numbers(&exact)[..2],
        ["FX-MCB-1P", "FX-MCB-1PN"],
        "exact before prefix"
    );
    let words = find(PartOfferQuery {
        include_inactive: true,
        ..text("mcb 1p+n")
    });
    for n in ["FX-MCB-1PN", "FX-MCB-OLD"] {
        assert!(numbers(&words).contains(&n), "{n}: {:?}", numbers(&words));
    }
    let brackets = find(PartOfferQuery {
        kinds: vec!["end_bracket".into()],
        ..PartOfferQuery::default()
    });
    assert!(numbers(&brackets).contains(&"FX-ENDB-1"));
    assert!(
        brackets.iter().all(|o| o.kind == "end_bracket"),
        "{:?}",
        numbers(&brackets)
    );
    let mcbs = find(PartOfferQuery {
        category: vec!["ProtectionOvercurrent".into(), "MCB".into()],
        ..PartOfferQuery::default()
    });
    assert!(numbers(&mcbs).contains(&"FX-MCB-1P"));
    assert!(
        mcbs.iter().all(|o| o.part_number.contains("MCB")),
        "{:?}",
        numbers(&mcbs)
    );
    let plain = find(PartOfferQuery::default());
    assert!(!numbers(&plain).contains(&"FX-MCB-OLD"));
    let all = find(PartOfferQuery {
        include_inactive: true,
        ..PartOfferQuery::default()
    });
    let old = offer(&all, "FX-MCB-OLD");
    assert_eq!(
        (old.status.as_str(), old.successor.as_deref()),
        ("deprecated", Some("FX-MCB-1PN"))
    );
    let held = find(PartOfferQuery {
        view: OfferView::Project,
        ..PartOfferQuery::default()
    });
    assert!(!held.is_empty() && held.iter().all(|o| o.held));
    let once: Vec<&PartOffer> = plain.iter().filter(|o| o.part_number == "FX-MCB-1PN").collect();
    assert_eq!(once.len(), 1, "a held library item is listed once");
    assert!(once[0].held && matches!(once[0].pick, PartPick::Held(_)));
    // Favourites and recently used parts: listed by their views, and boosted in All among the not-held offers.
    let fav = (lib, item(lib, "FX-MCB-1P"));
    let recent = vec![(lib, item(lib, "FX-CON-1")), (lib, item(lib, "FX-ENDB-1"))];
    let q = PartOfferQuery {
        favourites: vec![fav],
        recent: recent.clone(),
        ..PartOfferQuery::default()
    };
    let boosted = find(q.clone());
    let first_catalogue = boosted.iter().position(|o| !o.held).unwrap();
    assert_eq!(
        boosted[first_catalogue].part_number, "FX-MCB-1P",
        "the favourite leads the catalogue"
    );
    assert!(boosted[first_catalogue].favourite);
    assert_eq!(
        numbers(&find(PartOfferQuery {
            view: OfferView::Favourites,
            ..q.clone()
        })),
        ["FX-MCB-1P"]
    );
    assert_eq!(
        numbers(&find(PartOfferQuery {
            view: OfferView::Recent,
            ..q
        })),
        ["FX-CON-1", "FX-ENDB-1"],
        "most recent first"
    );
}

/// PS4: a choice compiles to one command: `part.assign` (replace, append, a held copy without `copies`) and the bridge
/// part's `fields.set` with `copies`; each is one undo step.
#[test]
fn choosing_commits_one_command() {
    let (_dir, t, lib) = fixture("ew-api-ps4");
    let mut s = sample(Some(t));
    let f55 = device(&s, "-102F1");
    let mcb = copy_of(&s, "EW-GEN-MCB-1");
    let offers = s.part_offers(&PartOfferQuery {
        function: Some(f55_function(&s)),
        ..PartOfferQuery::default()
    });
    let generic = offer(&offers, "EW-GEN-MCB-2").pick.clone();
    let replace = PartTarget::Devices {
        devices: vec![f55],
        mode: AssignMode::Replace {
            from: mcb,
            added: None,
        },
    };
    let cmd = s.part_pick_command(&replace, &generic).unwrap();
    assert_eq!(cmd.name, "part.assign");
    assert_eq!(
        (&cmd.params["mode"], &cmd.params["from"]),
        (&json!("replace"), &json!(mcb.to_string()))
    );
    let copies = cmd.params["copies"].as_array().unwrap();
    let kinds: Vec<&str> = copies.iter().map(|c| c["$k"].as_str().unwrap()).collect();
    // The part and its FnDef travel, with the symbol that draws -102F1 anew as it (doc 07 §5.11); the manufacturer
    // Generic is held already.
    assert_eq!(kinds, ["part", "fndef", "symbol"]);
    let before = lines(&s);
    s.execute(&cmd).unwrap();
    let PartPick::Library { library, item: it } = generic else {
        panic!("a catalogue pick")
    };
    let new_copy = v5::lib_copy_id::<Part>(library, it).as_uuid();
    assert_eq!(part_uses(&s, f55), [new_copy]);
    s.undo(&ew_api::Origin::Gui).unwrap();
    assert_eq!(lines(&s), before, "one undo step back");
    // Add part… appends; a held copy travels without `copies`.
    let append = PartTarget::Devices {
        devices: vec![f55],
        mode: AssignMode::Append,
    };
    let appended = s.part_pick_command(&append, &generic).unwrap();
    assert!(
        appended.params.get("mode").is_none_or(|m| m == "append"),
        "{appended:?}"
    );
    let held = s.part_pick_command(&append, &PartPick::Held(mcb)).unwrap();
    assert_eq!(held.name, "part.assign");
    assert!(
        held.params
            .get("copies")
            .is_none_or(|c| c.as_array().is_some_and(Vec::is_empty))
    );
    assert!(matches!(
        s.part_pick_command(&append, &PartPick::Held(Uuid::nil())),
        Err(ApiError::NotHeld(_))
    ));
    // BR1's bridge part from the catalogue: one `fields.set` with `copies`, one undo step.
    let t1 = strip_terminal(&s, "-X1021", "1");
    let bridge = PartPick::Library {
        library: lib,
        item: item(lib, "FX-BRG-1"),
    };
    let cmd = s
        .part_pick_command(&PartTarget::BridgePart { terminals: vec![t1] }, &bridge)
        .unwrap();
    assert_eq!(
        (cmd.name.as_str(), &cmd.params["path"]),
        ("fields.set", &json!("overrides.wire_part"))
    );
    let embedded: Vec<&str> = cmd.params["copies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["$k"].as_str().unwrap())
        .collect();
    assert_eq!(embedded, ["part", "manufacturer"]);
    let before = lines(&s);
    s.execute(&cmd).unwrap();
    assert!(
        s.query()
            .parts()
            .iter()
            .any(|(_, p)| p.item.part_number.as_str() == "FX-BRG-1")
    );
    s.undo(&ew_api::Origin::Gui).unwrap();
    assert_eq!(lines(&s), before);
    // An MCB is not a bridge part.
    let wrong = PartPick::Library {
        library: lib,
        item: item(lib, "FX-MCB-1P"),
    };
    assert!(matches!(
        s.part_pick_command(&PartTarget::BridgePart { terminals: vec![t1] }, &wrong),
        Err(ApiError::Strip(_))
    ));
}

/// Another part for a placed device is planned before it is chosen (doc 07 §5.11): the sample's 1-pole breaker -102F1
/// swapped for the held 3-pole one names its width now and then, the items after it on the rail that move and by how
/// much (so the dialog offers to take it off its rail instead), and only the parts list's rows of the two parts (not
/// every row whose position number follows); taken off its rail instead, it leaves the rail and nothing moves; the
/// project is unchanged.
#[test]
fn another_part_is_planned_before_it_is_chosen() {
    let s = sample(None);
    let f55 = device(&s, "-102F1");
    let target = PartTarget::Devices {
        devices: vec![f55],
        mode: AssignMode::Replace {
            from: copy_of(&s, "EW-GEN-MCB-1"),
            added: None,
        },
    };
    let pick = PartPick::Held(copy_of(&s, "EW-GEN-MCB-3"));
    let before = lines(&s);
    let plan = s
        .replace_plan(&target, &pick, false, &Default::default())
        .expect("a plan");
    let width = plan
        .values
        .iter()
        .find(|v| v.field == "mech.width")
        .expect("the width");
    assert_eq!((width.now.as_str(), width.then.as_str()), ("18 mm", "54 mm"));
    let layout: Vec<String> = plan.layout.iter().map(ew_api::Text::english).collect();
    assert!(
        layout.iter().any(|l| l.contains("-102Q1") && l.contains("36 mm")),
        "{layout:?}"
    );
    assert!(plan.crowded, "others move: {layout:?}");
    // What moves leaves the ways of its wires stale, and the wire metres approximate, until Route: said before.
    let wires: Vec<&str> = plan.wires.iter().map(|t| t.key()).collect();
    assert!(wires.contains(&"replace-ways-stale"), "{wires:?}");
    assert!(plan.lengths.is_some(), "the wire metres are approximate");
    let (gone, come, changed) = &plan.bom;
    let all: Vec<String> = gone
        .iter()
        .chain(come)
        .chain(changed)
        .map(ew_api::Text::english)
        .collect();
    assert!(all.iter().any(|l| l.contains("EW-GEN-MCB-1")), "{all:?}");
    assert!(
        all.iter().all(|l| l.contains("EW-GEN-MCB-")),
        "only the two parts' rows: {all:?}"
    );
    let off = s
        .replace_plan(&target, &pick, true, &Default::default())
        .expect("a plan");
    let layout: Vec<String> = off.layout.iter().map(ew_api::Text::english).collect();
    assert!(
        !off.crowded && layout.iter().all(|l| l.contains("-102F1")),
        "{layout:?}"
    );
    assert_eq!(off.command.params["on_rail"], "unplace");
    assert_eq!(lines(&s), before, "planning changes nothing");
}

fn strip_terminal(s: &Session, strip: &str, designation: &str) -> Uuid {
    let t = s.navigator_table(NavKind::Strips);
    let at = t
        .nodes
        .iter()
        .position(|n| n.role == NavRole::Strip && n.label == strip)
        .unwrap();
    t.nodes
        .iter()
        .find(|n| {
            n.parent == Some(u32::try_from(at).unwrap())
                && n.role == NavRole::Terminal
                && n.label == designation
        })
        .unwrap()
        .records[0]
}

/// A project made by the wizard with the test tables' parts table imported (project-local copies).
fn wizard_with_parts() -> Session {
    let mut s =
        Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options(None)).unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tables/parts.csv");
    let parts = ew_api::import::read_parts_tables(&path, &s).unwrap();
    commit(&mut s, &AnyCommand::of(&parts.params()).unwrap());
    s
}

fn field_error(e: PartDraftError) -> (String, &'static str, Vec<String>) {
    match e {
        PartDraftError::Field(m) => (
            m.field,
            m.text.key(),
            m.text.args().iter().map(ew_api::TextArg::english).collect(),
        ),
        other => panic!("expected a field message, got {other:?}"),
    }
}

/// PS5: the draft refuses each case under its field and as the save's refusal; the history is unchanged.
#[test]
fn the_part_editor_refuses_with_a_message() {
    let s = wizard_with_parts();
    let copy = copy_of(&s, "5SY4204-7");
    let history = s.history().entries().len();
    let refused = |field: &str, text: &str| {
        let mut d = s.part_draft(copy).unwrap();
        let typed = s.set_draft_field(&mut d, field, text).unwrap_err();
        assert_eq!(d.text(field), text, "the text is kept");
        assert_eq!(
            d.message(field).cloned(),
            Some(match &typed {
                PartDraftError::Field(m) => m.clone(),
                PartDraftError::Refused(_) | PartDraftError::Command(_) => panic!("a field"),
            })
        );
        let saved = s.part_edit_command(&d).unwrap_err();
        assert_eq!(saved, typed, "Save refuses with the field's message");
        field_error(typed)
    };
    assert_eq!(refused("manufacturer", "").1, "reason-part-no-manufacturer");
    assert_eq!(refused("manufacturer", "Nobody").1, "error-part-manufacturer");
    assert_eq!(refused("part_number", "  ").1, "reason-part-no-number");
    assert_eq!(refused("unit", "pcs").1, "reason-part-unit");
    let (field, key, args) = refused("tech:rated_current", "4 Amp");
    assert_eq!(
        (field.as_str(), key),
        ("tech:rated_current", "error-part-tech-unit")
    );
    assert_eq!(args, ["4 Amp", "A"], "the value and the field's unit");
    // A key given twice (up to case).
    let mut d = s.part_draft(copy).unwrap();
    s.set_draft_field(&mut d, "tech:rated_current", "4 A").unwrap();
    let (_, key, _) = field_error(
        s.set_draft_field(&mut d, "tech:Rated_Current", "6 A")
            .unwrap_err(),
    );
    assert_eq!(key, "error-part-tech-twice");
    // Unchanged.
    let d = s.part_draft(copy).unwrap();
    assert_eq!(
        s.part_edit_command(&d).unwrap_err(),
        PartDraftError::Refused("reason-part-unchanged")
    );
    assert_eq!(s.history().entries().len(), history, "nothing committed");
    // A project-local copy is edited in place: no fork.
    assert!(!d.fork && d.library.is_none());
}

/// PS6: an edit in place: the plan's field diff, devices and BOM rows; one undo step; the copy ID, item ID and version
/// unchanged and the hash recomputed.
#[test]
fn an_edit_in_place_is_previewed() {
    let mut s = colleague_sample();
    let f55 = device(&s, "-102F1");
    // The sample holds library copies only: -102F1's is forked first (PS7), and the fork is edited in place.
    let library_copy = copy_of(&s, "EW-GEN-MCB-1");
    let mut fork = s.part_draft(library_copy).unwrap();
    s.set_draft_field(&mut fork, "description", "MCB 1P C16").unwrap();
    let plan = s.part_edit_plan(&fork).unwrap();
    commit(&mut s, &plan.command);
    let copy = part_uses(&s, f55)[0];
    let held = s
        .query()
        .parts()
        .get(Id::from_uuid(copy))
        .map(|c| (**c).clone())
        .unwrap();
    let mut d = s.part_draft(copy).unwrap();
    assert_eq!(d.text("part_number"), "EW-GEN-MCB-1");
    assert!(!d.fork, "a fork is the project's own copy");
    s.set_draft_field(&mut d, "description", "MCB 1P+N C4").unwrap();
    let plan = s.part_edit_plan(&d).unwrap();
    assert_eq!(plan.command.name, "part.edit_copy");
    assert_eq!(plan.fork, None);
    assert_eq!(
        plan.fields.iter().map(|f| f.member.as_str()).collect::<Vec<_>>(),
        ["description"]
    );
    assert!(plan.devices.iter().any(|x| x.as_uuid() == f55));
    // The BOM rows that change are the fork's, where they print its description: each as the column that differs,
    // in words, never a CSV line.
    assert!(plan.bom_added.is_empty() && plan.bom_removed.is_empty());
    assert!(!plan.bom_changed.is_empty());
    assert!(
        plan.bom_changed
            .iter()
            .all(|r| r.english().contains("→ MCB 1P+N C4") && !r.english().contains(",data")),
        "{:?}",
        plan.bom_changed
    );
    let before = lines(&s);
    commit(&mut s, &plan.command);
    let after = s
        .query()
        .parts()
        .get(Id::from_uuid(copy))
        .map(|c| (**c).clone())
        .unwrap();
    assert_eq!(
        (after.id, after.item_id, &after.version),
        (held.id, held.item_id, &held.version)
    );
    assert_ne!(after.sha256, held.sha256);
    assert_eq!(
        Some(after.sha256.0),
        ew_format::library_copy_hash(&LibDocument::Part(after.clone()))
    );
    s.undo(&ew_api::Origin::Gui).unwrap();
    assert_eq!(lines(&s), before, "undo restores the copy");
}

/// PS7: a copy from a library forks: the fork carries `fork_of`, -102F1's part use names it, the original stays, the
/// Libraries status says Local fork; undo restores; a second edit of the fork is in place.
#[test]
fn a_library_copy_forks() {
    let mut s = colleague_sample();
    let f55 = device(&s, "-102F1");
    // -102F1's part is a copy of a colleague's library: his to change, so an edit forks it.
    let original = copy_of(&s, "EW-GEN-MCB-1");
    let held = s
        .query()
        .parts()
        .get(Id::from_uuid(original))
        .map(|c| (**c).clone())
        .unwrap();
    let mut d = s.part_draft(original).unwrap();
    assert!(d.fork && d.library.is_some());
    s.set_draft_field(&mut d, "description", "MCB 1P+N C4").unwrap();
    let plan = s.part_edit_plan(&d).unwrap();
    let fork_item = s.next_fork_item(original);
    assert_eq!(plan.fork, Some(fork_item));
    let before = lines(&s);
    commit(&mut s, &plan.command);
    let project = s.query().project().id.as_uuid();
    let fork_copy = v5::lib_copy_id::<Part>(project, fork_item).as_uuid();
    let fork = s
        .query()
        .parts()
        .get(Id::from_uuid(fork_copy))
        .map(|c| (**c).clone())
        .unwrap();
    assert_eq!(fork.library_id.as_uuid(), project);
    assert_eq!(fork.version, held.version);
    assert_eq!(
        fork.item.meta.extra["source"]["fork_of"],
        json!({"library": held.library_id.as_uuid().to_string(), "item": held.item_id.as_uuid().to_string(),
               "version": held.version})
    );
    assert_eq!(
        part_uses(&s, f55),
        [fork_copy],
        "-102F1's part use names the fork"
    );
    let still = s
        .query()
        .parts()
        .get(Id::from_uuid(original))
        .map(|c| (**c).clone())
        .unwrap();
    assert_eq!(still, held, "the original copy is unchanged");
    let status = s.library_status();
    let row = status
        .iter()
        .find(|r| r.copy == fork_copy)
        .expect("the fork is listed");
    assert_eq!(row.state, CopyState::LocalFork);
    // A second edit of the fork is in place.
    let mut d2 = s.part_draft(fork_copy).unwrap();
    assert!(!d2.fork);
    s.set_draft_field(&mut d2, "description", "MCB 1P+N C6").unwrap();
    let plan2 = s.part_edit_plan(&d2).unwrap();
    assert_eq!(plan2.fork, None);
    commit(&mut s, &plan2.command);
    assert_eq!(part_uses(&s, f55), [fork_copy]);
    s.undo(&ew_api::Origin::Gui).unwrap();
    s.undo(&ew_api::Origin::Gui).unwrap();
    assert_eq!(lines(&s), before, "undo restores");
    // The next fork skips a held fork item.
    commit(&mut s, &plan.command);
    assert_ne!(s.next_fork_item(original), fork_item);
}

/// FX-MCB-1PN of the fixture catalogue at `version`, its description `description` and its CP designations `cps`.
fn mcb_version(lib: Uuid, version: &str, description: &str, cps: &[&str]) -> LibDocument {
    let doc = fixture_docs(lib)
        .into_iter()
        .find(|d| matches!(d, LibDocument::Part(c) if c.item.part_number.as_str() == "FX-MCB-1PN"))
        .unwrap();
    let mut v = serde_json::to_value(&doc).unwrap();
    v["version"] = json!(version);
    v["description"] = json!({"en": description});
    v["cp_pattern"] = json!(
        cps.iter()
            .enumerate()
            .map(|(i, d)| json!({"idx": i, "designation": d}))
            .collect::<Vec<_>>()
    );
    v["function_template"][0]["cps"] = json!((0..cps.len()).collect::<Vec<_>>());
    LibDocument::from_value(v).unwrap()
}

/// Writes `doc` into the fixture library (the next version of its item).
fn publish(t: &LibraryTiers, lib: Uuid, doc: LibDocument) {
    let mut reg = Registry::open(t).unwrap();
    reg.write(lib, &[doc]).unwrap();
}

/// The sample whose -102F1 uses FX-MCB-1PN as the fixture library holds it now (its first use replaced).
fn holding_mcb(t: &LibraryTiers, lib: Uuid) -> Session {
    let mut s = sample(Some(t.clone()));
    let f55 = device(&s, "-102F1");
    let from = copy_of(&s, "EW-GEN-MCB-1");
    let cmd = s
        .part_pick_command(
            &PartTarget::Devices {
                devices: vec![f55],
                mode: AssignMode::Replace { from, added: None },
            },
            &PartPick::Library {
                library: lib,
                item: item(lib, "FX-MCB-1PN"),
            },
        )
        .unwrap();
    s.execute(&cmd).unwrap();
    s
}

/// -102F1's representations on folio 102 as a fragment (`edit.paste`'s `fragment` member).
fn f55_fragment(s: &Session) -> Value {
    let f55 = device(s, "-102F1");
    let reps: Vec<Uuid> = s
        .page_tables("102")
        .unwrap()
        .reps
        .iter()
        .filter(|r| r.device == Some(f55))
        .map(|r| r.id)
        .collect();
    assert!(!reps.is_empty(), "-102F1 is drawn on 102");
    let copied = s.copy_fragment(&reps).unwrap();
    ew_api::window::parse_fragment(&copied.text).unwrap().params
}

/// `edit.paste` of `fragment` on folio 101 at its own anchor, with `adapt`.
fn paste_cmd(s: &Session, fragment: &Value, adapt: &[Uuid]) -> AnyCommand {
    let page = s.page_tables("101").unwrap().page;
    let mut params = json!({"page": page.to_string(), "at": fragment["anchor"], "fragment": fragment});
    if !adapt.is_empty() {
        params["adapt"] = json!(adapt.iter().map(ToString::to_string).collect::<Vec<_>>());
    }
    AnyCommand {
        name: "edit.paste".into(),
        params,
    }
}

fn the_copy(s: &Session, copy: Uuid) -> (String, String) {
    let q = s.query();
    let c = q.parts().get(Id::<Part>::from_uuid(copy)).unwrap();
    (
        c.version.clone(),
        serde_json::to_value(&c.item.description).unwrap().to_string(),
    )
}

/// PS8 below the shell: P1 holds FX-MCB-1PN 1.0.0 on -102F1, P2 holds 1.1.0 (a description change, a
/// patch). -102F1 copied in P1 and pasted in P2: `paste_versions` lists the copy as a patch, not newer; `edit.paste`
/// refuses without `adapt` and with it reuses P2's copy (one undo step). Pasted the other way the pasted version is
/// newer: `paste_update` plans `library.update` from the fragment's document, and after it the paste needs no choice
/// (two commands, two undo steps; P1 holds 1.1.0). A version that drops a CP makes "Use the project's copy" major,
/// and `edit.paste` refuses that `adapt` at `/adapt/0`.
#[test]
fn the_paste_choice_below_the_shell() {
    let (_dir, t, lib) = fixture("ew-api-ps8");
    let copy = v5::lib_copy_id::<Part>(lib, item(lib, "FX-MCB-1PN")).as_uuid();
    let mut p1 = holding_mcb(&t, lib);
    publish(
        &t,
        lib,
        mcb_version(lib, "1.1.0", "MCB 1P+N C10, new text", &["1", "2", "N", "N"]),
    );
    let mut p2 = holding_mcb(&t, lib);
    assert_eq!(the_copy(&p1, copy).0, "1.0.0");
    assert_eq!(the_copy(&p2, copy).0, "1.1.0");

    // P1 → P2: the pasted version is older.
    let from_p1 = f55_fragment(&p1);
    let conflicts = p2.paste_versions(&from_p1);
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    let c = &conflicts[0];
    assert_eq!(c.copy, copy);
    assert_eq!(c.title, "FX-MCB-1PN (Fixture)");
    assert_eq!((c.held.as_str(), c.pasted.as_str()), ("1.1.0", "1.0.0"));
    assert_eq!(c.class, ew_api::ChangeClass::Patch);
    assert!(!c.newer);
    assert!(
        p1.paste_versions(&from_p1).is_empty(),
        "no choice in the source project"
    );
    let cmd = paste_cmd(&p2, &from_p1, &[]);
    let refused = p2.preview(&cmd);
    assert!(
        refused.is_err_and(|e| e.to_string().contains("update from library first")),
        "the plain paste is refused"
    );
    let before = lines(&p2);
    let devices = p2.query().devices().len();
    let cmd = paste_cmd(&p2, &from_p1, &[copy]);
    commit(&mut p2, &cmd);
    let pasted: Vec<Uuid> = {
        let q = p2.query();
        q.devices()
            .iter()
            .filter(|(_, d)| d.parts.iter().any(|u| u.part.copy.as_uuid() == copy))
            .map(|(id, _)| id.as_uuid())
            .collect()
    };
    assert_eq!(p2.query().devices().len(), devices + 1);
    assert_eq!(pasted.len(), 2, "-102F1 and the pasted device use P2's copy");
    assert_eq!(the_copy(&p2, copy).0, "1.1.0", "the project's copy stays");
    p2.undo(&ew_api::Origin::Gui).unwrap();
    assert_eq!(lines(&p2), before, "one undo step");

    // P2 → P1: the pasted version is newer; Update the project's copy, then paste.
    let from_p2 = f55_fragment(&p2);
    let conflicts = p1.paste_versions(&from_p2);
    assert_eq!(conflicts.len(), 1);
    assert!(conflicts[0].newer);
    let before = lines(&p1);
    let plan = p1.paste_update(&from_p2).unwrap();
    assert_eq!(plan.command.name, "library.update");
    assert_eq!(plan.copies.len(), 1);
    assert_eq!(
        (plan.copies[0].from.as_str(), plan.copies[0].to.as_str()),
        ("1.0.0", "1.1.0")
    );
    commit(&mut p1, &plan.command);
    assert_eq!(the_copy(&p1, copy).0, "1.1.0");
    assert!(
        p1.paste_versions(&from_p2).is_empty(),
        "the paste needs no choice now"
    );
    let cmd = paste_cmd(&p1, &from_p2, &[]);
    commit(&mut p1, &cmd);
    p1.undo(&ew_api::Origin::Gui).unwrap();
    assert_eq!(the_copy(&p1, copy).0, "1.1.0", "the paste is its own undo step");
    p1.undo(&ew_api::Origin::Gui).unwrap();
    assert_eq!(lines(&p1), before, "two undo steps");
    // Nothing to update in a project that holds the pasted version.
    assert!(matches!(p2.paste_update(&from_p2), Err(ApiError::NothingToDo)));

    // A version that drops a CP: adapting P1's fragment to it is major.
    publish(&t, lib, mcb_version(lib, "1.2.0", "MCB 1P C10", &["1", "2"]));
    let mut p3 = holding_mcb(&t, lib);
    let conflicts = p3.paste_versions(&from_p1);
    assert_eq!(conflicts[0].class, ew_api::ChangeClass::Major, "{conflicts:?}");
    let cmd = paste_cmd(&p3, &from_p1, &[copy]);
    match p3.preview(&cmd) {
        Err(e) => assert!(e.to_string().contains("/adapt/0"), "{e}"),
        Ok(_) => panic!("a major adapt is refused"),
    }
}

/// The golden builder DSL's sink over a session: every command runs directly.
struct Sink<'s>(&'s mut Session);

impl ew_testkit::dsl::CommandSink for Sink<'_> {
    fn run(&mut self, name: &str, params: Value) -> Result<ew_testkit::dsl::Done, String> {
        self.0
            .execute(&AnyCommand {
                name: name.to_owned(),
                params,
            })
            .map(|r| ew_testkit::dsl::Done {
                primary: r.outcome.primary,
                created: r.created,
            })
            .map_err(|e| format!("{e:?}"))
    }
}

/// "a strip device without terminals in the golden builder, whose chooser offers the end bracket
/// ". A strip made by the builder's `device` verb, with the strip aspect of -X1011 and a main function of the built-in
/// strip-segment FnDef (the sample's strips have no function of their own; the set-up embeds the FnDef) and no
/// `terminals` step, is offered no layout kind: its end brackets come with its terminals' parts (doc 07 §2.5), so its
/// part dialog's offers, kept as the shell keeps them, do not list EW-GEN-EB-1.
#[test]
fn a_strip_is_offered_no_end_bracket() {
    let mut s = sample(None);
    let template = device(&s, "-X1011");
    let mut strip = s
        .query()
        .devices()
        .get(Id::<Device>::from_uuid(template))
        .map(|d| Device::clone(d))
        .unwrap();
    assert!(strip.aspects.strip.is_some(), "-X1011 is a strip");
    let fndef: Value = serde_json::from_str(
        &std::fs::read_to_string(crate::view::repo().join("content/fndefs/ew.fn.strip-segment.json"))
            .expect("the strip-segment FnDef"),
    )
    .expect("JSON");
    let def = fndef["id"].as_str().expect("its copy ID").to_owned();
    s.execute(&AnyCommand {
        name: "library.embed".into(),
        params: json!({"copies": [fndef]}),
    })
    .expect("library.embed");
    let main: ew_schema::Function = serde_json::from_value(json!({
        "id": "5e900000-0000-7000-8000-000000000001", "device": strip.id.to_string(), "def": def
    }))
    .expect("a strip function");
    strip.tag.counter = Some(99);
    strip.parts.clear();
    let made = {
        let mut sink = Sink(&mut s);
        let mut b = ew_testkit::dsl::Builder::new(&mut sink);
        b.device(&strip, Some(&main)).unwrap().0
    };
    {
        let q = s.query();
        let made_strip = q.devices().get(made).cloned().unwrap();
        assert!(made_strip.aspects.strip.is_some(), "the made device is a strip");
        assert!(
            q.devices()
                .iter()
                .all(|(_, d)| d.aspects.terminal.as_ref().is_none_or(|t| t.strip != made)),
            "the made strip has no terminals"
        );
    }
    let devices = [made.as_uuid()];
    for kind in ["end_bracket", "enclosure", "mounting_plate", "rail", "duct"] {
        assert!(!s.chooser_takes_kind(&devices, kind), "{kind}");
    }
    let mut offers = s.part_offers(&PartOfferQuery {
        text: "EW-GEN-EB-1".into(),
        ..PartOfferQuery::default()
    });
    offers.retain(|o| s.chooser_takes_kind(&devices, &o.kind));
    assert!(
        !numbers(&offers).contains(&"EW-GEN-EB-1"),
        "{:?}",
        numbers(&offers)
    );
}

/// A new part made without a user library is a project-local part with its bus section, drawn by its first
/// interface's port function; a second new part of the same number and manufacturer is refused at the part number
/// (a new part never overwrites another), and so is a port count of 0.
#[test]
fn a_new_part_is_made_once_and_never_overwrites_another() {
    let mut s =
        Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options(None)).unwrap();
    let typed = |s: &Session, ports: &str| {
        let mut d = s.new_part_draft().unwrap();
        s.set_draft_field(&mut d, "manufacturer", "Acme").unwrap();
        s.set_draft_field(&mut d, "part_number", "PN-DEV-2").unwrap();
        d.add_bus_row();
        let set = s.set_draft_field(&mut d, "bus.0.ports", ports);
        (d, set)
    };
    let (_, refused) = typed(&s, "0");
    assert_eq!(field_error(refused.unwrap_err()).1, "error-part-bus-ports");
    let (d, set) = typed(&s, "2");
    set.unwrap();
    let made = s.new_part_command(&d).unwrap();
    assert_eq!(
        made.library, None,
        "without a user library the part is the project's"
    );
    commit(&mut s, &made.command);
    let q = s.query();
    let part = q
        .parts()
        .iter()
        .map(|(_, c)| c.item.clone())
        .find(|p| p.part_number.as_str() == "PN-DEV-2")
        .expect("the new part");
    let port = &part.sections.bus.as_ref().unwrap().ports[0];
    assert_eq!((port.interface.as_str(), port.ports), ("X1", Some(2)));
    let [entry] = part.function_template.as_slice() else {
        panic!("one template entry: {:?}", part.function_template)
    };
    assert!(entry.main);
    assert_eq!(entry.fndef.extra.get("key"), Some(&json!("ew.fn.pn-port")));
    drop(q);
    let (again, _) = typed(&s, "2");
    let (field, key, _) = field_error(s.new_part_command(&again).unwrap_err());
    assert_eq!((field.as_str(), key), ("part_number", "error-part-exists"));
}

/// A proposed interface name follows the bus system chosen for its row (`DP` on PROFIBUS DP, `X<n>` on the others);
/// a name the person typed stays.
#[test]
fn a_proposed_interface_name_follows_its_bus() {
    let s = Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options(None)).unwrap();
    let mut d = s.new_part_draft().unwrap();
    d.add_bus_row();
    d.add_bus_row();
    assert_eq!(
        (d.text("bus.0.interface"), d.text("bus.1.interface")),
        ("X1", "X2")
    );
    s.set_draft_field(&mut d, "bus.1.bus", "profibus_dp").unwrap();
    assert_eq!(d.text("bus.1.interface"), "DP");
    s.set_draft_field(&mut d, "bus.1.bus", "profinet").unwrap();
    assert_eq!(d.text("bus.1.interface"), "X2", "back to the next free X");
    s.set_draft_field(&mut d, "bus.0.interface", "ETH").unwrap();
    s.set_draft_field(&mut d, "bus.0.bus", "profibus_dp").unwrap();
    assert_eq!(d.text("bus.0.interface"), "ETH", "a typed name stays");
}

/// The PLC form of a new part refuses a pin pattern that gives no pin, at the field, and makes a card's PLC
/// section, its pins as the CP pattern (channel pins, then the supply's L+ and M) and a black-box main function over
/// them, as the starter cards carry.
#[test]
fn a_new_card_gets_its_plc_section_and_its_pins() {
    let mut s =
        Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options(None)).unwrap();
    let mut d = s.new_part_draft().unwrap();
    s.set_draft_field(&mut d, "manufacturer", "Acme").unwrap();
    s.set_draft_field(&mut d, "part_number", "DO4").unwrap();
    for (f, v) in [("plc.role", "module"), ("plc.kind", "do"), ("plc.count", "4")] {
        s.set_draft_field(&mut d, f, v).unwrap();
    }
    let (field, key, _) = field_error(s.set_draft_field(&mut d, "plc.pin_of", "X2:{n").unwrap_err());
    assert_eq!((field.as_str(), key), ("plc.pin_of", "error-part-plc-pin"));
    for (f, v) in [
        ("plc.pin_of", "X2:{n+1}"),
        ("plc.l_plus", "L+"),
        ("plc.m", "M"),
        ("plc.slots", "1-4"),
    ] {
        s.set_draft_field(&mut d, f, v).unwrap();
    }
    assert_eq!(d.plc.pins().unwrap().last().unwrap().1, "X2:4");
    let made = s.new_part_command(&d).unwrap();
    commit(&mut s, &made.command);
    let q = s.query();
    let part = q
        .parts()
        .iter()
        .map(|(_, c)| c.item.clone())
        .find(|p| p.part_number.as_str() == "DO4")
        .expect("the new card");
    let pins: Vec<&str> = part.cp_pattern.iter().map(|c| c.designation.as_str()).collect();
    assert_eq!(pins, ["X2:1", "X2:2", "X2:3", "X2:4", "L+", "M"]);
    let plc = part.sections.plc.as_ref().unwrap();
    assert_eq!(plc.channels.as_ref().map(|c| c.count), Some(4));
    assert_eq!(plc.allowed_slots, vec![1, 2, 3, 4]);
    assert_eq!(plc.io.iter().map(|r| r.bits).collect::<Vec<_>>(), [4]);
    let [entry] = part.function_template.as_slice() else {
        panic!("one template entry")
    };
    assert_eq!(entry.fndef.extra.get("key"), Some(&json!("ew.fn.blackbox")));
    assert_eq!(entry.cps.len(), 6);
}
