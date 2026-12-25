// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A part that only the project has is corrected in place (doc 07 §5.8, row "only in this project"): parts made in Parts
//! on one computer and used in a project, which a second computer opens without their library. After each correction the
//! project holds one copy, the same one, a version higher, Parts lists the part once, and everything that names it has
//! the values: a device its own part, a terminal its end plate, a device what goes with its part, a cabinet its
//! mounting plate.

use crate::common::{Tmp, done, form, toast};
use crate::parts_placed_as_made::{Parts, field, in_my_parts, place, project_in, sheet};
use ew_viewmodel::ew_api::output::{RowExport, row_export};
use ew_viewmodel::ew_api::{self, library::LibraryTiers, parts::Lives};
use ew_viewmodel::shell::{Mode, Outcome, ShellModel};
use serde_json::{Value, json};
use std::path::Path;

/// The part `number` of start `start` with `fields`, made in Parts: `+<table>` adds a row of that table.
pub(crate) fn made(s: &mut ShellModel, start: &str, number: &str, fields: &[(&str, &str)]) {
    done(s, "parts.new", json!({"start": start}));
    field(s, "manufacturer", "Walk");
    field(s, "part_number", number);
    typed(s, fields);
    done(s, "parts.save", json!({}));
}

fn typed(s: &mut ShellModel, fields: &[(&str, &str)]) {
    for (name, value) in fields {
        match name.strip_prefix('+') {
            Some(table) => done(s, "parts.row", json!({ "table": table })),
            None => field(s, name, value),
        }
    }
}

/// What goes with a part: one of `number`, `per` what, of the accessory kind `kind`.
pub(crate) fn goes_with<'a>(number: &'a str, per: &'a str, kind: &'a str) -> [(&'a str, &'a str); 5] {
    [
        ("+accessories", ""),
        ("accessories[0].part", number),
        ("accessories[0].qty", "1"),
        ("accessories[0].per", per),
        ("accessories[0].kind", kind),
    ]
}

/// The libraries of a person whose My parts stand under `mine`, with the company libraries `company`.
fn tiers(mine: &Path, company: &[&Path]) -> LibraryTiers {
    let company = company.iter().map(|p| p.to_path_buf()).collect();
    LibraryTiers::under(&mine.join("data"), &mine.join("cache"), Vec::new(), company)
}

/// The project of `tmp` in the window of a person with the libraries `libraries`.
fn opened(tmp: &Tmp, libraries: LibraryTiers) -> ShellModel {
    let mut s = ShellModel::new(Mode::Gui, tmp.config().with_libraries(Some(libraries)));
    done(&mut s, "file.open", json!({"dir": tmp.0.join("p.ew")}));
    s
}

fn closed(mut s: ShellModel) {
    done(&mut s, "file.save", json!({}));
    s.shutdown();
}

/// A project made on another computer, saved: a relay that comes with a holder, a terminal that comes with an end plate,
/// both placed, and a cabinet with its mounting plate that no device uses; an enclosure on a layout page; and what `more`
/// does there.
fn project(tmp: &Tmp, more: impl Fn(&mut ShellModel)) {
    let mut s = project_in(tmp, Mode::Gui);
    made(&mut s, "accessory", "WALK-EP", &[]);
    made(&mut s, "accessory", "WALK-EP2", &[]);
    made(&mut s, "accessory", "WALK-AX", &[]);
    let coil = [
        ("+pieces", ""),
        ("pieces[0].what", "ew.fn.coil"),
        ("pieces[0].pins", "A1, A2"),
    ];
    made(
        &mut s,
        "device",
        "WALK-RL",
        &[&coil[..], &goes_with("WALK-AX", "unit", "cover")].concat(),
    );
    made(
        &mut s,
        "terminal",
        "WALK-TB",
        &goes_with("WALK-EP", "strip", "end_plate"),
    );
    made(&mut s, "plate", "WALK-MP", &PLATE);
    made(&mut s, "enclosure", "WALK-CAB", &CABINET);
    done(&mut s, "parts.back", json!({}));
    place(&mut s, "the Place tool", "WALK-RL", None, (20, 20), false).expect("its coil");
    place(&mut s, "Terminal\u{2026}", "WALK-TB", None, (40, 20), true).expect("its terminal");
    done(
        &mut s,
        "page.new",
        json!({"folio": "301", "type": "panel_layout", "title": "Layout"}),
    );
    done(&mut s, "page.goto", json!({"folio": "301"}));
    done(&mut s, "layout.enclosure_new", json!({}));
    let starter = (form(&s).fields.iter())
        .find(|f| f.name == "part")
        .and_then(|f| f.options.iter().find(|(_, w)| !w.starts_with("WALK-")))
        .map(|(v, _)| v.clone())
        .expect("a starter cabinet");
    s.set_form_field("part", &starter);
    assert_eq!(s.submit_form(), Outcome::Done, "{}", toast(&s));
    more(&mut s);
    closed(s);
}

const PLATE: [(&str, &str); 2] = [
    ("sections.mounting_plate.width", "760"),
    ("sections.mounting_plate.height", "960"),
];
const CABINET: [(&str, &str); 4] = [
    ("sections.enclosure.width", "800"),
    ("sections.enclosure.height", "1000"),
    ("sections.enclosure.depth", "300"),
    ("sections.enclosure.plate", "WALK-MP"),
];

/// A project of another computer in the window of one that has none of its libraries.
pub(crate) struct Second {
    pub(crate) tmp: Tmp,
    pub(crate) here: Tmp,
    pub(crate) s: ShellModel,
}

/// The project's copies of one part: each its ID, its version and its item.
pub(crate) type Copies = Vec<(String, String, Value)>;

impl Second {
    pub(crate) fn new(tag: &str) -> Second {
        Second::with(tag, |_| {})
    }

    /// [`Second::new`] of the project with what `more` made in it on the other computer.
    pub(crate) fn with(tag: &str, more: impl Fn(&mut ShellModel)) -> Second {
        let (tmp, here) = (Tmp::new(tag), Tmp::new(&format!("{tag}-here")));
        project(&tmp, more);
        let s = opened(&tmp, tiers(&here.0, &[]));
        Second { tmp, here, s }
    }

    /// Another project of the second person's, in which `more` is done, and this one open again after it.
    pub(crate) fn elsewhere(&mut self, more: impl Fn(&mut ShellModel)) {
        let libraries = || tiers(&self.here.0, &[]);
        done(&mut self.s, "file.save", json!({}));
        self.s.shutdown();
        let other = Tmp::new("elsewhere");
        closed(project_in(&other, Mode::Gui));
        let mut s = opened(&other, libraries());
        more(&mut s);
        closed(s);
        self.s = opened(&self.tmp, libraries());
    }

    /// The project as its file has it now.
    pub(crate) fn saved(&mut self) -> ew_api::Session {
        done(&mut self.s, "file.save", json!({}));
        let (session, _) =
            ew_api::Session::open_read_only(&self.tmp.0.join("p.ew"), "test").expect("the project");
        session
    }

    pub(crate) fn copies(&mut self, number: &str) -> Copies {
        (self.saved().query().parts().iter())
            .filter(|(_, c)| c.item.part_number.as_str() == number)
            .map(|(id, c)| {
                let item = serde_json::to_value(&c.item).unwrap();
                (id.to_string(), c.version.clone(), item)
            })
            .collect()
    }

    /// The line of the parts list that names `number`.
    pub(crate) fn listed(&mut self, number: &str) -> String {
        let kind = RowExport::Kind("parts_summary".to_owned());
        let list = row_export(&self.saved().query(), &kind, None).expect("the parts list");
        let lines: Vec<&str> = (list.csv.lines())
            .filter(|l| l.split(',').any(|c| c == number))
            .collect();
        assert_eq!(lines.len(), 1, "{number}: {lines:?}");
        lines[0].to_owned()
    }

    /// The order number `order` typed in the sheet of part `number`, and Save, which asks nothing.
    pub(crate) fn correct(&mut self, number: &str, order: &str) {
        done(&mut self.s, "parts.open", json!({ "part": number }));
        field(&mut self.s, "order_number", order);
        assert_eq!(self.s.dispatch("parts.save", &json!({})), Outcome::Done);
        assert!(self.s.dialog().is_none(), "{:?}", self.s.dialog());
    }

    /// Two corrections of part `number`, its sheet closed between them, `after` holding with the last order number each
    /// time: one copy, the one the project came with, a version higher, and one row in Parts. Undo then takes one step
    /// back each, the copy as it came at the last, and Redo brings both again.
    fn corrected_twice(&mut self, number: &str, mut after: impl FnMut(&mut Second, &str)) {
        let came = self.copies(number);
        let [(id, version, _)] = &came[..] else {
            panic!("one copy: {came:?}");
        };
        let mut states = vec![came.clone()];
        let mut version = version.clone();
        for order in ["O-1", "O-2"] {
            self.correct(number, order);
            done(&mut self.s, "parts.back", json!({}));
            version = raised(&version);
            let now = self.copies(number);
            let [(same, higher, item)] = &now[..] else {
                panic!("one copy after {order}: {now:?}");
            };
            assert_eq!((same, higher), (id, &version), "{order}");
            assert_eq!(item["order_number"], order);
            done(&mut self.s, "parts.open", json!({}));
            for scope in ["all", "project"] {
                done(&mut self.s, "parts.find", json!({"text": number, "scope": scope}));
                let rows: Vec<Lives> = (self.s.parts_place().expect("Parts").found.iter())
                    .filter(|f| f.offer.part_number == number)
                    .map(|f| f.lives.clone())
                    .collect();
                assert_eq!(rows, [Lives::OnlyHere], "{order} in {scope}");
            }
            done(&mut self.s, "parts.find", json!({"text": "", "scope": "all"}));
            done(&mut self.s, "parts.back", json!({}));
            after(self, order);
            states.push(now);
        }
        for state in states.iter().rev().skip(1) {
            done(&mut self.s, "edit.undo", json!({}));
            assert_eq!(&self.copies(number), state);
        }
        for state in &states[1..] {
            done(&mut self.s, "edit.redo", json!({}));
            assert_eq!(&self.copies(number), state);
        }
    }

    /// The enclosure of folio 301 gets the cabinet WALK-CAB: Change its cabinet… and Replace.
    pub(crate) fn cabinet_replaced(&mut self) {
        done(&mut self.s, "page.goto", json!({"folio": "301"}));
        let code = self.s.panel_tables().expect("the plate").location.clone();
        crate::common::enclosure_at(&mut self.s, &code);
        let dialog = ew_viewmodel::dialogs::spec(self.s.dialog().expect("the form"), &self.s);
        let change = (dialog.secondary.iter())
            .find(|b| b.label == "Change its cabinet\u{2026}")
            .expect("Change its cabinet…");
        let ew_viewmodel::dialogs::DialogAnswer::Action(action, params) = change.answer.clone() else {
            panic!("an action")
        };
        done(&mut self.s, action, params);
        done(&mut self.s, "part.pick", json!({"part": "WALK-CAB"}));
        assert!(self.s.property_grid().card().is_some(), "{}", toast(&self.s));
        done(&mut self.s, "preview.apply", json!({}));
    }

    /// Keep in my parts on part `number`: My parts afterwards, and the parts lists as they were.
    fn kept(&mut self, number: &str, lists: &[&str]) -> Parts {
        let before: Vec<String> = lists.iter().map(|n| self.listed(n)).collect();
        done(&mut self.s, "parts.open", json!({ "part": number }));
        done(&mut self.s, "parts.keep", json!({}));
        assert!(
            toast(&self.s).starts_with(&format!("{number} is kept in My parts")),
            "{}",
            toast(&self.s)
        );
        done(&mut self.s, "parts.back", json!({}));
        let after: Vec<String> = lists.iter().map(|n| self.listed(n)).collect();
        assert_eq!(before, after, "the project's lists");
        in_my_parts(&self.here.0)
    }
}

/// The version `v` one patch higher.
fn raised(v: &str) -> String {
    let (head, patch) = v.rsplit_once('.').expect("a version");
    format!("{head}.{}", patch.parse::<u64>().expect("a patch") + 1)
}

pub(crate) fn has(line: &str, value: &str) {
    assert!(line.split(',').any(|c| c == value), "{value}: {line}");
}

/// Both corrections in one sitting: the sheet goes on with what it saved, and the toast names the device each time.
#[test]
fn a_devices_own_part_is_corrected_twice_in_one_sitting() {
    let mut p = Second::new("in-place-sitting");
    let came = p.copies("WALK-RL");
    p.correct("WALK-RL", "O-1");
    assert!(toast(&p.s).ends_with("-1K1 uses it."), "{}", toast(&p.s));
    has(&p.listed("WALK-RL"), "O-1");
    field(&mut p.s, "type_designation", "T-2");
    assert_eq!(p.s.dispatch("parts.save", &json!({})), Outcome::Done);
    assert!(toast(&p.s).contains("-1K1 uses it."), "{}", toast(&p.s));
    let now = p.copies("WALK-RL");
    assert_eq!(now.len(), 1, "{now:?}");
    assert_eq!(now[0].0, came[0].0, "the same copy");
    assert_eq!(now[0].1, raised(&raised(&came[0].1)));
    assert_eq!(sheet(&p.s).version, now[0].1, "the sheet shows it");
    let line = p.listed("WALK-RL");
    has(&line, "O-1");
    has(&line, "T-2");
    p.s.shutdown();
}

#[test]
fn a_devices_own_part_is_corrected_in_place() {
    let mut p = Second::new("in-place-own");
    p.corrected_twice("WALK-RL", |p, order| has(&p.listed("WALK-RL"), order));
    p.s.shutdown();
}

#[test]
fn a_terminals_end_plate_is_corrected_in_place() {
    let mut p = Second::new("in-place-plate");
    p.corrected_twice("WALK-EP", |p, order| has(&p.listed("WALK-EP"), order));
    p.s.shutdown();
}

#[test]
fn what_goes_with_a_devices_part_is_corrected_in_place() {
    let mut p = Second::new("in-place-accessory");
    p.corrected_twice("WALK-AX", |p, order| has(&p.listed("WALK-AX"), order));
    p.s.shutdown();
}

/// The strip takes another end plate than its terminal's part names: both parts are corrected, and it still does.
#[test]
fn an_accessory_a_device_chose_otherwise_is_corrected_in_place() {
    let mut p = Second::new("in-place-choice");
    let (of, other) = (
        p.copies("WALK-EP")[0].0.clone(),
        p.copies("WALK-EP2")[0].0.clone(),
    );
    let strip = (p.saved().query().devices().iter())
        .find(|(_, d)| d.aspects.strip.is_some())
        .map(|(id, _)| id.to_string())
        .expect("the terminal's strip");
    done(
        &mut p.s,
        "command.run",
        json!({"cmd": "fields.set", "params": {"kind": "device", "targets": [strip], "path": "accessory_choices",
               "value": [{"of": of, "part": {"copy": other}}]}}),
    );
    has(&p.listed("WALK-EP2"), "WALK-EP2");
    p.corrected_twice("WALK-EP2", |p, order| has(&p.listed("WALK-EP2"), order));
    p.corrected_twice("WALK-EP", |p, _| has(&p.listed("WALK-EP2"), "O-2"));
    let kind = RowExport::Kind("parts_summary".to_owned());
    let list = row_export(&p.saved().query(), &kind, None)
        .expect("the parts list")
        .csv;
    assert!(!list.contains("WALK-EP,"), "the choice holds: {list}");
    p.s.shutdown();
}

/// No device uses the plate: the cabinet's part still names it, and Change its cabinet… and Replace gives its card.
#[test]
fn a_cabinets_mounting_plate_is_corrected_in_place() {
    let mut p = Second::new("in-place-cabinet");
    p.corrected_twice("WALK-MP", |p, _| {
        done(&mut p.s, "parts.open", json!({"part": "WALK-CAB"}));
        assert!(
            sheet(&p.s).text("sections.enclosure.plate").contains("WALK-MP"),
            "{}",
            sheet(&p.s).text("sections.enclosure.plate")
        );
        let lacks = p.s.describe();
        assert!(
            !lacks.lines().any(|l| l.trim_start().starts_with("missing ")),
            "{lacks}"
        );
        done(&mut p.s, "parts.back", json!({}));
    });
    p.cabinet_replaced();
    has(&p.listed("WALK-MP"), "O-2");
    p.s.shutdown();
}

/// Keep in my parts after the corrections, on the part, on the terminal and on the cabinet: My parts has each as
/// corrected, with what it names.
#[test]
fn a_part_is_kept_as_corrected_with_what_it_names() {
    let mut p = Second::new("in-place-keep");
    for number in ["WALK-RL", "WALK-AX", "WALK-EP", "WALK-MP"] {
        p.correct(number, "O-1");
        done(&mut p.s, "parts.back", json!({}));
        p.correct(number, "O-2");
        done(&mut p.s, "parts.back", json!({}));
    }
    p.kept("WALK-RL", &["WALK-RL", "WALK-AX", "WALK-EP"]);
    p.kept("WALK-TB", &["WALK-TB", "WALK-EP"]);
    let mine = p.kept("WALK-CAB", &["WALK-EP"]);
    for number in ["WALK-RL", "WALK-AX", "WALK-EP", "WALK-MP"] {
        assert_eq!(mine[number]["order_number"], "O-2", "{number}");
    }
    assert!(mine.contains_key("WALK-TB") && mine.contains_key("WALK-CAB"));
    p.s.shutdown();
}

/// What a wire, a ferrule and a marker are is the person's to correct on such a part too.
#[test]
fn a_wires_own_data_is_corrected_in_place() {
    let tmp = Tmp::new("in-place-wire");
    let mut s = project_in(&tmp, Mode::Gui);
    made(&mut s, "wire", "WALK-W", &[]);
    done(&mut s, "parts.back", json!({}));
    closed(s);
    let here = Tmp::new("in-place-wire-here");
    let s = opened(&tmp, tiers(&here.0, &[]));
    let mut p = Second { tmp, here, s };
    done(&mut p.s, "parts.open", json!({"part": "WALK-W"}));
    field(&mut p.s, "sections.wire.outer_diameter", "2.9");
    let Outcome::Failed { message } = p.s.dispatch("parts.save", &json!({})) else {
        panic!("a wire's data go with its cross-section")
    };
    assert!(message.contains("cross-section"), "{message}");
    field(&mut p.s, "sections.wire.csa", "1.5");
    assert_eq!(p.s.dispatch("parts.save", &json!({})), Outcome::Done);
    let now = p.copies("WALK-W");
    assert_eq!(now.len(), 1, "{now:?}");
    assert_eq!(now[0].2["sections"]["wire"]["outer_diameter"], 2_900_000);
    p.s.shutdown();
}

/// The part's library, installed after two corrections as a company library, with the part at a lower, the same and a
/// higher version than the project's: no Update… at the lower one, and Update… at the others. The part is locked then,
/// and the project keeps its copy as corrected.
#[test]
fn a_library_installed_after_the_corrections_offers_its_part_only_where_it_is_no_older() {
    for (saves, update) in [(0, false), (2, true), (3, true)] {
        let mut p = Second::new(&format!("in-place-library-{saves}"));
        p.correct("WALK-RL", "O-1");
        done(&mut p.s, "parts.back", json!({}));
        p.correct("WALK-RL", "O-2");
        done(&mut p.s, "parts.back", json!({}));
        let held = p.copies("WALK-RL");
        // The other computer goes on with its own part meanwhile, with no project open.
        let theirs = tiers(&p.tmp.0, &[]);
        let mut other = ShellModel::new(Mode::Gui, p.tmp.config().with_libraries(Some(theirs)));
        for n in 0..saves {
            done(&mut other, "parts.open", json!({"part": "WALK-RL"}));
            field(&mut other, "order_number", &format!("L-{n}"));
            assert_eq!(other.dispatch("parts.save", &json!({})), Outcome::Done);
        }
        other.shutdown();
        done(&mut p.s, "file.save", json!({}));
        p.s.shutdown();
        let company = p.tmp.0.join("data").join("libraries");
        // A company library of another name than My parts.
        let manifest = company.join("user-parts.ewlib").join("library.json");
        let named = std::fs::read_to_string(&manifest).expect("its manifest");
        assert!(named.contains("\"user-parts\""), "{named}");
        std::fs::write(&manifest, named.replace("\"user-parts\"", "\"walk\"")).expect("written");
        p.s = opened(&p.tmp, tiers(&p.here.0, &[&company]));
        let options = ew_api::SessionOptions {
            libraries: Some(tiers(&p.here.0, &[&company])),
            ..Default::default()
        };
        let mut store = ew_api::StoreOptions::new("test");
        store.mode = ew_api::OpenMode::ReadOnly;
        store.state_dir = None;
        let dir = p.tmp.0.join("p.ew");
        let (session, _) =
            ew_api::Session::open(&dir, store, options, ew_api::Recovery::Keep).expect("the project");
        let status = session.library_status();
        let row = (status.iter())
            .find(|r| r.copy.to_string() == held[0].0)
            .expect("its row");
        let offered = matches!(row.state, ew_api::CopyState::UpdateAvailable { .. });
        assert_eq!(offered, update, "{saves} saves: {:?}", row.state);
        done(&mut p.s, "parts.open", json!({"part": "WALK-RL"}));
        assert!(!p.s.parts_place().unwrap().sheet.as_ref().unwrap().editable());
        assert_eq!(sheet(&p.s).text("order_number"), "O-2", "the project's copy");
        assert_eq!(p.copies("WALK-RL"), held);
        p.s.shutdown();
    }
}

/// Close project with Parts open on a part that only the project has: its sheet goes with the project.
#[test]
fn a_part_of_the_project_alone_closes_with_the_project() {
    let mut p = Second::new("in-place-closed");
    done(&mut p.s, "parts.open", json!({"part": "WALK-RL"}));
    done(&mut p.s, "file.close", json!({}));
    assert!(!p.s.has_project());
    if let Some(place) = p.s.parts_place() {
        assert!(
            place.sheet.is_none(),
            "{:?}",
            place.sheet.as_ref().map(|o| o.title())
        );
    }
    p.s.shutdown();
}
