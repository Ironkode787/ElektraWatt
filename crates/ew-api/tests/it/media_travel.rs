// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A medium definition goes along with the port it stands at, as a potential definition does (doc 11 §2.5): the
//! sample's air supply -201X1, whose port gives "Compressed air" at 6 bar, copied and pasted, pasted into a project
//! without that medium, cut and pasted, copied with its page and inserted from a macro, gives its medium each time.

use crate::common::{self, Dir, tiers};

use ew_api::library::Registry;
use ew_api::window::parse_fragment;
use ew_api::{
    AnyCommand, CopyFolios, InsertAt, MacroScope, MacroSpec, MacroValues, NewProjectKind, PageCopySpec,
    ProjectTemplate, Session, SessionOptions,
};
use ew_ids::Uuid;
use ew_mltext::MlText;
use ew_schema::{Endpoint, Medium, MediumDef};
use ew_units::{Orient2, Pt2};
use serde_json::{Value, json};

fn run(s: &mut Session, name: &str, params: Value) {
    commit(
        s,
        &AnyCommand {
            name: name.into(),
            params,
        },
    );
}

fn commit(s: &mut Session, cmd: &AnyCommand) {
    let preview = s.preview(cmd).unwrap_or_else(|e| panic!("{}: {e}", cmd.name));
    s.commit(preview).unwrap();
}

fn page_of(s: &Session, folio: &str) -> Uuid {
    s.page_tables(folio).expect("a drawn page").page
}

/// The representations of the device `tag` on the page `folio`.
fn drawn(s: &Session, folio: &str, tag: &str) -> Vec<Uuid> {
    let device = s.resolve_reference(&format!("tag:{tag}")).expect(tag);
    let tables = s.page_tables(folio).expect("a drawn page");
    let of = tables.reps.iter().filter(|r| r.device == Some(device));
    of.map(|r| r.id).collect()
}

/// The representations of the air supply -201X1.
fn supply(s: &Session) -> Vec<Uuid> {
    drawn(s, "201", "-201X1")
}

/// A new, empty fluid page 202.
fn fluid_page(s: &mut Session) -> Uuid {
    run(s, "page.create", json!({"kind": "fluid", "number": 202}));
    page_of(s, "202")
}

/// Each medium definition of the project: its port's device, and its medium's name and pressure.
fn definitions(s: &Session) -> Vec<(Option<Uuid>, String, String)> {
    let q = s.query();
    let mut out: Vec<_> = (q.table::<MediumDef>().iter())
        .map(|(_, d)| {
            let device = match d.at {
                Endpoint::Cp(f, _) => q.functions().get(f).and_then(|f| f.device),
                _ => None,
            };
            let m = q.table::<Medium>().get(d.medium).expect("its medium");
            let name = m.name.neutral_or_first().unwrap_or_default().to_owned();
            (device.map(|d| d.as_uuid()), name, m.p_nom.to_string())
        })
        .collect();
    out.sort();
    out
}

fn media(s: &Session) -> usize {
    s.query().table::<Medium>().iter().count()
}

/// The air supply copied, as clipboard text reads back.
fn copied(s: &Session) -> Value {
    fragment(s, &supply(s))
}

fn fragment(s: &Session, reps: &[Uuid]) -> Value {
    parse_fragment(&s.copy_fragment(reps).expect("copied").text)
        .expect("the copy reads")
        .params
}

/// Removes the symbols `reps` as Cut does.
fn cut(s: &mut Session, reps: &[Uuid]) {
    let targets: Vec<Value> = (reps.iter())
        .map(|r| json!({"kind": "representation", "id": r.to_string()}))
        .collect();
    run(s, "edit.delete", json!({ "targets": targets }));
}

fn paste(s: &mut Session, page: Uuid, fragment: &Value) {
    let params = json!({"page": page.to_string(), "at": fragment["anchor"], "fragment": fragment});
    run(s, "edit.paste", params);
}

#[test]
fn a_pasted_supply_gives_the_medium_it_was_copied_with() {
    let mut s = common::sample();
    let fragment = copied(&s);
    let (before, held) = (definitions(&s), media(&s));
    let page = fluid_page(&mut s);
    paste(&mut s, page, &fragment);
    let after = definitions(&s);
    assert_eq!(after.len(), before.len() + 1, "{after:?}");
    let copy = s.resolve_reference("tag:-202X1").expect("the copy");
    let (_, name, bar) = (after.iter().find(|d| d.0 == Some(copy))).expect("the copy's definition");
    assert_eq!((name.as_str(), bar.as_str()), ("Compressed air", "6"));
    // The project's own medium serves it: no second one of the same.
    assert_eq!(media(&s), held);
}

/// Into another project the medium itself comes along. A second paste, and one into a project that has a medium of the
/// same name, kind and pressure, use the one that is there; one of another pressure is another medium.
#[test]
fn a_supply_pasted_into_another_project_brings_its_medium_once() {
    let fragment = copied(&common::sample());
    let new_project = || {
        let mut s = Session::new_project(
            ProjectTemplate::Builtin,
            NewProjectKind::Schematic,
            SessionOptions::default(),
        )
        .expect("a new project");
        let page = fluid_page(&mut s);
        (s, page)
    };
    let (mut s, page) = new_project();
    paste(&mut s, page, &fragment);
    paste(&mut s, page, &fragment);
    let defs = definitions(&s);
    assert_eq!(defs.len(), 2, "{defs:?}");
    assert!(
        defs.iter().all(|d| d.1 == "Compressed air" && d.2 == "6"),
        "{defs:?}"
    );
    assert_eq!(media(&s), 1);

    for (bar, held) in [("6", 1), ("5", 2)] {
        let (mut s, page) = new_project();
        let set = json!({"name": "Compressed air", "p_nom": bar});
        run(&mut s, "fluid.medium.edit", json!({ "set": set }));
        paste(&mut s, page, &fragment);
        let defs = definitions(&s);
        assert_eq!((defs.len(), defs[0].2.as_str()), (1, "6"));
        assert_eq!(media(&s), held, "a medium of {bar} bar was there");
    }
}

/// A medium renamed in one language keeps its old word in the other, so it is not the project's medium of that word: it
/// comes along as a second one. A medium whose every shared language reads alike is the project's own, as is one of an
/// older project, which holds one language alone or a name without any.
#[test]
fn a_renamed_medium_is_not_taken_for_the_one_it_was() {
    let en_nl = |en: &str| json!({"en-GB": en, "nl-NL": "Perslucht"});
    let media_after = |here: Value, there: Value| {
        let mut from = common::sample();
        let medium = from.query().table::<Medium>().ids().next().expect("a medium");
        let edit = |s: &mut Session, target: Option<String>, name: &Value| {
            let set = json!({"name": name, "p_nom": "6"});
            let params = match target {
                Some(t) => json!({"medium": t, "set": set}),
                None => json!({ "set": set }),
            };
            run(s, "fluid.medium.edit", params);
        };
        edit(&mut from, Some(medium.to_string()), &there);
        let fragment = copied(&from);
        let mut to = common::new_project(1);
        let page = fluid_page(&mut to);
        edit(&mut to, None, &here);
        paste(&mut to, page, &fragment);
        media(&to)
    };
    let (air, dry) = (en_nl("Compressed air"), en_nl("Dry instrument air"));
    assert_eq!(media_after(air.clone(), dry.clone()), 2, "renamed");
    assert_eq!(media_after(dry, air.clone()), 2, "renamed here");
    assert_eq!(media_after(air.clone(), air.clone()), 1);
    for older in [json!("Compressed air"), json!({"en-GB": "Compressed air"})] {
        assert_eq!(media_after(older.clone(), air.clone()), 1, "{older}");
        assert_eq!(media_after(air.clone(), older.clone()), 1, "{older}");
    }
    // No language in common: nothing says that they are one.
    assert_eq!(
        media_after(json!({"nl-NL": "Perslucht"}), json!({"en-GB": "Compressed air"})),
        2
    );
}

/// A cut and its paste move the supply: it keeps its one definition, never two at its port (FI-04).
#[test]
fn a_supply_cut_and_pasted_keeps_one_definition() {
    let mut s = common::sample();
    let (fragment, before) = (copied(&s), definitions(&s));
    let page = fluid_page(&mut s);
    let symbols = supply(&s);
    cut(&mut s, &symbols);
    paste(&mut s, page, &fragment);
    assert_eq!(definitions(&s), before);
}

/// The potentials 24V and 0V at the supply -101G1 stay its two when it is cut and pasted.
#[test]
fn a_power_supply_cut_and_pasted_keeps_its_potentials_once() {
    let mut s = common::sample();
    let names = |s: &Session| {
        let q = s.query();
        let mut names: Vec<String> = (q.potential_defs().iter())
            .map(|(_, p)| p.name.to_string())
            .collect();
        names.sort();
        names
    };
    let symbols = drawn(&s, "101", "-101G1");
    let (fragment, before) = (fragment(&s, &symbols), names(&s));
    run(&mut s, "page.create", json!({"number": 109}));
    let page = page_of(&s, "109");
    cut(&mut s, &symbols);
    paste(&mut s, page, &fragment);
    assert_eq!(names(&s), before);
}

#[test]
fn a_copied_page_gives_its_supply_its_medium() {
    let mut s = common::sample();
    let (before, held) = (definitions(&s).len(), media(&s));
    let spec = PageCopySpec {
        pages: vec![page_of(&s, "201")],
        folios: CopyFolios::After(page_of(&s, "201")),
        structure: Vec::new(),
        rename: Vec::new(),
    };
    let plan = s.copy_pages(&spec).unwrap_or_else(|e| panic!("{e}"));
    commit(&mut s, &plan.command);
    assert_eq!((definitions(&s).len(), media(&s)), (2 * before, held));
}

/// A macro of the supply holds its medium: inserted into a project that has none, the supply gives it.
#[test]
fn an_inserted_macro_gives_its_supply_its_medium() {
    let root = Dir(ew_testdir::fresh_dir("ew-api-media-travel"));
    let tiers = tiers(&root.0);
    let library = Registry::open(&tiers)
        .unwrap()
        .create(&tiers.user.join("mine.ewlib"), "mine", "Mine", "CC0-1.0")
        .unwrap();
    let options = || SessionOptions {
        libraries: Some(tiers.clone()),
        ..SessionOptions::default()
    };
    let (project, records, lib) = common::sample_records();
    let mut source = Session::from_records(project, records, lib, options()).unwrap();
    let spec = MacroSpec {
        key: "air-supply".into(),
        name: MlText::neutral("Air supply"),
        description: MlText::neutral("An air supply with its medium"),
        scope: MacroScope::Window(supply(&source)),
        origin: None,
        keep_tags: Vec::new(),
        variables: Vec::new(),
        groups: Vec::new(),
        value_sets: Vec::new(),
    };
    let saved = source
        .save_macro(library, &spec)
        .unwrap_or_else(|e| panic!("{e}"));

    let mut s = Session::new_project(ProjectTemplate::Builtin, NewProjectKind::Schematic, options())
        .expect("a new project");
    let page = fluid_page(&mut s);
    let g = ew_units::Grid::QET_10PX;
    let at = InsertAt {
        page,
        at: Some(Pt2::new(g.at(60).unwrap(), g.at(40).unwrap())),
        orient: Orient2::R0,
    };
    let cmd = s
        .insert_macro(&saved.reference, &at, &MacroValues::default(), Uuid::from_u128(5))
        .unwrap_or_else(|e| panic!("{e}"));
    commit(&mut s, &cmd);
    let defs = definitions(&s);
    assert_eq!(defs.len(), 1, "{defs:?}");
    assert_eq!((defs[0].1.as_str(), defs[0].2.as_str()), ("Compressed air", "6"));
    assert_eq!(media(&s), 1);
}
