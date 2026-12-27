// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! An imported QElectroTech element in the window (doc 14 §4.18): What it is… says what an element the import does not
//! know is, from Properties and from the part dialog, and an imported terminal is a terminal.

use crate::common::{Tmp, done, form, refused, select_ids, state, tables};
use ew_viewmodel::shell::parts::dialogs::PartsDialog;
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use serde_json::json;

const SUPPLY: &str = "ew.fn.psu-ac-dc";
const SAY: &str = "symbol.set_function";

/// An element definition `name` with a point per entry of `points` (x, whether it is at the top, its name).
fn definition(name: &str, link: &str, n: usize, points: &[(i32, bool, &str)]) -> String {
    let points: String = (points.iter().enumerate())
        .map(|(i, (x, top, name))| {
            let (y, o) = if *top { (-10, "n") } else { (10, "s") };
            format!(r#"<terminal x="{x}" y="{y}" orientation="{o}" name="{name}" uuid="{{00000000-0000-4000-9000-0000000{n}000{i}}}"/>"#)
        })
        .collect();
    format!(
        r#"<element name="{name}.elmt"><definition type="element" version="0.80" link_type="{link}" width="60" height="20" hotspot_x="30" hotspot_y="10"><uuid uuid="{{00000000-0000-4000-8000-00000000000{n}}}"/><names><name lang="en">{name}</name></names><kindInformations/><description><rect x="-25" y="-5" width="50" height="10" rx="0" ry="0" style="line-style:normal;line-weight:normal;filling:none;color:black" antialias="false"/>{points}</description></definition></element>"#
    )
}

/// The element `name` placed at `x` with the label `label`.
fn placed(name: &str, id: usize, x: u32, label: &str) -> String {
    format!(
        r#"<element type="embed://import/{name}.elmt" uuid="{{00000000-0000-4000-a000-00000000000{id}}}" x="{x}" y="200" orientation="0"><terminals/><elementInformations><elementInformation name="label">{label}</elementInformation></elementInformations><dynamic_texts/><links_uuids/></element>"#
    )
}

/// The window on a file with three elements of one symbol no one knows, with five points, and two terminals.
fn window(tmp: &Tmp) -> ShellModel {
    let mut s = card(tmp, "", "");
    done(&mut s, "file.import_qet_apply", json!({ "confirm": true }));
    assert!(s.wait_jobs().is_empty());
    done(&mut s, "page.goto", json!({ "folio": "1" }));
    s
}

/// A wire numbered 1 from the first point of the unknown element `a` to that of the next one.
fn wire(a: usize) -> String {
    let element = |i: usize| format!("{{00000000-0000-4000-a000-00000000000{i}}}");
    let point = "{00000000-0000-4000-9000-000000010000}";
    format!(
        r#"<conductor element1="{}" terminal1="{point}" element2="{}" terminal2="{point}" num="1" type="multi"/>"#,
        element(a),
        element(a + 1)
    )
}

/// The import card of that file, with `more` among its elements and the wires `wires`.
fn card(tmp: &Tmp, more: &str, wires: &str) -> ShellModel {
    let things: String = (1..=3)
        .map(|i| placed("thing", i, 100 * i as u32, &format!("-G{i}")))
        .collect();
    let terminals: String = (1..=2)
        .map(|i| placed("terminal", 3 + i, 500 + 50 * i as u32, &format!("X1:{i}")))
        .collect();
    let points = [
        (-20, true, "1"),
        (-10, true, "2"),
        (0, true, "3"),
        (-10, false, "4"),
        (10, false, "5"),
    ];
    let known = definition("thing", "simple", 1, &points)
        + &definition("terminal", "terminal", 2, &[(0, true, ""), (0, false, "")]);
    let file = format!(
        r#"<project version="0.80" title="Unknown"><diagram order="1" folio="1" title="Supply" cols="17" colsize="60" rows="8" rowsize="80" height="660" displaycols="true" displayrows="true"><elements>{things}{terminals}{more}</elements><conductors>{wires}</conductors></diagram><collection><category name="import">{known}</category></collection></project>"#
    );
    let qet = tmp.0.join("drawn.qet");
    std::fs::write(&qet, file).expect("the file");
    let dir = tmp.0.join("imported.ew");
    let text = |p: &std::path::Path| p.to_string_lossy().into_owned();
    let mut s = tmp.empty_shell(Mode::Gui);
    done(
        &mut s,
        "file.import_qet",
        json!({ "file": text(&qet), "dir": text(&dir) }),
    );
    assert!(s.wait_jobs().is_empty());
    s
}

/// The symbols of the page that are terminals, or that are not.
fn symbols(s: &ShellModel, terminal: bool) -> Vec<String> {
    (tables(s).reps.iter())
        .filter(|r| r.terminal == terminal && !r.functions.is_empty())
        .map(|r| r.id.to_string())
        .collect()
}

/// The pin of each point of the open form, in the words of its list.
fn pins(s: &ShellModel) -> Vec<String> {
    let table = form(s).table.expect("the points");
    let words = |v: &String| table.lists[1].iter().find(|(value, _)| value == v);
    (table.rows.iter())
        .map(|r| words(&r.cells[0]).expect("a pin of the list").1.clone())
        .collect()
}

/// Chooses the pin `pin`, by its words, for point `row` of the open form.
fn give(s: &mut ShellModel, row: usize, pin: &str) {
    let list = form(s).table.expect("the points").lists[1].clone();
    let (value, _) = list.iter().find(|(_, w)| w == pin).expect("a pin of the list");
    s.set_form_table_cell(row, Some(0), value);
}

/// The labels the page prints at the points of the symbol `rep`, in their order.
fn printed(s: &ShellModel, rep: &str) -> Vec<String> {
    let all = tables(s);
    let mut points: Vec<_> = (all.cps.iter()).filter(|c| c.rep.to_string() == rep).collect();
    points.sort_by_key(|c| c.idx);
    (points.iter())
        .map(|c| c.label.rsplit(':').next().unwrap_or_default().to_owned())
        .collect()
}

/// Whether a supply part can stand in the open part dialog.
fn supply_stands(s: &mut ShellModel) -> bool {
    done(s, "part.search", json!({ "text": "EW-GEN-PSU-1" }));
    match s.dialog() {
        Some(Dialog::Parts(PartsDialog::PartChoose(c))) => c.standing > 0,
        other => panic!("no part dialog: {other:?}"),
    }
}

/// A person selects an element the import took for a box and says in Properties what it is: the form proposes the pins,
/// follows the function, says for how many elements it is, and refuses a pin given twice in words. All three elements
/// follow, in one step that Undo takes back.
#[test]
fn what_it_is_is_said_in_properties_for_every_element_of_the_symbol() {
    let tmp = Tmp::new("qet-what-it-is");
    let mut s = window(&tmp);
    let things = symbols(&s, false);
    assert_eq!(things.len(), 3);
    assert!(s.element_link().is_none(), "nothing is selected");
    select_ids(&mut s, &things[..1]);
    let link = s.element_link().expect("the link in Properties");
    assert!(link.enabled);
    done(&mut s, link.id, link.params);

    let open = form(&s);
    assert!(open.table.is_none(), "a box has points of its own");
    let applies = open
        .fields
        .iter()
        .find(|f| f.name == "element")
        .expect("the line");
    assert!(applies.fixed().expect("a line").contains('3'));

    s.set_form_field("function", SUPPLY);
    assert_eq!(
        pins(&s),
        ["L", "N", "PE", "+ (1)", "+ (2)"],
        "as the function has them"
    );
    give(&mut s, 4, "- (1)");
    give(&mut s, 0, "N");
    let _ = s.submit_form();
    let why = form(&s).error.expect("refused in the form");
    assert!(format!("{why:?}").contains('N'), "{why:?}");
    give(&mut s, 1, "L");
    assert_eq!(s.submit_form(), Outcome::Done);
    assert!(s.dialog().is_none(), "the form closes");
    for thing in &things {
        assert_eq!(printed(&s, thing), ["N", "L", "PE", "+", "-"]);
    }
    // It opens again on what was said.
    done(&mut s, SAY, json!({}));
    assert_eq!(pins(&s), ["N", "L", "PE", "+ (1)", "- (1)"]);
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(printed(&s, &things[2]), ["1", "2", "3", "4", "5"]);
}

/// The part dialog of a box offers no part of its kind and has the link to What it is…; what is said there lets a
/// supply stand.
#[test]
fn the_part_dialog_leads_to_what_it_is_where_no_part_of_its_kind_stands() {
    let tmp = Tmp::new("qet-what-in-parts");
    let mut s = window(&tmp);
    let things = symbols(&s, false);
    select_ids(&mut s, &things[..1]);
    done(&mut s, "part.choose", json!({}));
    assert!(!supply_stands(&mut s), "a box is no supply");
    let link = s.part_element_link().expect("the link in the part dialog");
    done(&mut s, link.id, link.params);
    s.set_form_field("function", SUPPLY);
    assert_eq!(s.submit_form(), Outcome::Done);
    done(&mut s, "part.choose", json!({}));
    assert!(supply_stands(&mut s));
    done(&mut s, "part.search", json!({ "text": "" }));
    assert!(s.part_element_link().is_none(), "supplies are of its kind");
}

/// A supply part stands at an imported supply that is wired at its +, which the part, with two of them, names +1 and
/// the lists print so; the part chosen, another can stand there still.
#[test]
fn a_supply_part_stands_at_an_imported_supply_with_wires_on_it() {
    let tmp = Tmp::new("qet-wired-supply");
    let mut s = card(&tmp, "", &wire(1));
    done(&mut s, "file.import_qet_apply", json!({ "confirm": true }));
    assert!(s.wait_jobs().is_empty());
    done(&mut s, "page.goto", json!({ "folio": "1" }));
    let things = symbols(&s, false);
    select_ids(&mut s, &things[..1]);
    done(&mut s, SAY, json!({}));
    s.set_form_field("function", SUPPLY);
    give(&mut s, 4, "- (1)");
    give(&mut s, 3, "L");
    give(&mut s, 0, "+ (1)");
    assert_eq!(s.submit_form(), Outcome::Done);
    for thing in &things {
        select_ids(&mut s, std::slice::from_ref(thing));
        done(&mut s, "part.choose", json!({}));
        assert!(supply_stands(&mut s));
        // What follows and the toast say that the drawing stays, and what the lists print of its points.
        let at = match s.dialog() {
            Some(Dialog::Parts(PartsDialog::PartChoose(c))) => {
                let is = |o: &ew_api::PartOffer| o.part_number == "EW-GEN-PSU-1";
                c.offers.iter().position(is).expect("the supply")
            }
            other => panic!("no part dialog: {other:?}"),
        };
        done(&mut s, "part.search", json!({ "row": at + 1 }));
        let words = s.part_replace_words(at).expect("preview the changes");
        let says = "keeps its original drawing. In the lists";
        assert!(
            words.drawing.as_ref().is_some_and(|d| d.contains(says)),
            "{words:?}"
        );
        done(&mut s, "part.pick", json!({ "part": "EW-GEN-PSU-1" }));
        let toast = state(&s)["toast"]["text"].as_str().unwrap_or_default().to_owned();
        assert!(toast.contains(says) && toast.contains("+1"), "{toast}");
        assert!(printed(&s, thing).contains(&"+1".to_owned()));
        done(&mut s, "part.choose", json!({}));
        assert!(supply_stands(&mut s));
        done(&mut s, "ui.dismiss", json!({}));
    }
}

/// Imported terminals are terminals: Mark incoming supply… opens on them, they take a terminal's part and keep their
/// numbers. What it is… is not theirs.
#[test]
fn a_supply_comes_in_at_imported_terminals() {
    let tmp = Tmp::new("qet-terminals");
    let mut s = window(&tmp);
    let terminals = symbols(&s, true);
    assert_eq!(terminals.len(), 2);
    select_ids(&mut s, &terminals);
    assert!(s.element_link().is_none());
    refused(&mut s, SAY, json!({}));
    let numbers = |s: &ShellModel| -> Vec<Vec<String>> { terminals.iter().map(|t| printed(s, t)).collect() };
    let before = numbers(&s);
    done(&mut s, "part.choose", json!({}));
    done(&mut s, "part.pick", json!({ "part": "EW-GEN-TRM-1" }));
    assert!(s.dialog().is_none(), "the part is chosen");
    assert_eq!(numbers(&s), before);
    done(&mut s, "ip.supply_in", json!({}));
    assert_eq!(form(&s).action, "ip.supply_in");
    done(&mut s, "ui.dismiss", json!({}));
    done(&mut s, "ip.supply_in", json!({ "names": "L1, N" }));
    let marks = (tables(&s).reps.iter())
        .filter(|r| r.ip.as_ref().is_some_and(|ip| ip.external))
        .count();
    assert_eq!(marks, 2, "a mark at each terminal");
}

/// The card says of one point that it needs a fix, of more that they need one.
#[test]
fn the_card_counts_one_point_as_one() {
    use ew_viewmodel::shell::start::dialogs::StartDialog;
    for (gone, says) in [
        (1, "1 point must be corrected"),
        (2, "2 points must be corrected"),
    ] {
        let tmp = Tmp::new("qet-one-point");
        let more: String = (0..gone).map(|i| placed("gone", 6 + i, 700, "-U1")).collect();
        let s = card(&tmp, &more, "");
        let Some(Dialog::Start(StartDialog::ImportQet { verdict, .. })) = s.dialog() else {
            panic!("the import card");
        };
        let verdict = ew_viewmodel::strings::render(verdict);
        assert!(verdict.contains(says), "{verdict}");
    }
}

/// Create project proposes Number wires by potential for a file whose wires of one potential share its number: one click
/// and the numbers stay. A file whose wires do not is not asked.
#[test]
fn the_import_proposes_to_number_wires_by_potential() {
    let tmp = Tmp::new("qet-numbers");
    let mut s = card(&tmp, "", &(wire(1) + &wire(2)));
    done(&mut s, "file.import_qet_apply", json!({ "confirm": true }));
    let offer = |s: &ShellModel| {
        (s.notifications().entries())
            .find(|n| n.actions().contains(&"number_by_potential"))
            .map(|n| n.serial)
    };
    let entry = offer(&s).expect("the proposal");
    assert!(!s.wire_numbering_per_potential());
    let run = json!({ "entry": entry, "action": "number_by_potential" });
    done(&mut s, "notifications.run", run);
    assert!(s.wire_numbering_per_potential());

    let tmp = Tmp::new("qet-no-numbers");
    assert!(offer(&window(&tmp)).is_none());
}
