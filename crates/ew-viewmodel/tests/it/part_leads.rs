// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which copy of a part its sheet holds, and what Save and Keep in my parts write (doc 07 §5.8): a relay made in Parts
//! and placed, each row of the document's table reached as a person reaches it, and My parts, the project's copy and
//! the parts list read after the Save. My parts newer is `parts_placed_as_made`'s too, with its pieces.

use crate::common::{Tmp, copy_dir, done, toast};
use crate::parts_placed_as_made::{field, in_my_parts, place, project_in, sheet};
use ew_viewmodel::ew_api::output::{RowExport, row_export};
use ew_viewmodel::ew_api::parts::Lives;
use ew_viewmodel::ew_api::{self, library::LibraryTiers};
use ew_viewmodel::shell::parts::dialogs::{PartsDialog, save_part_lines};
use ew_viewmodel::shell::{Dialog, Mode, Outcome, ShellModel};
use serde_json::{Value, json};

const RL: &str = "WALK-RL";

/// The part `number` with one coil, made in Parts, its sheet open.
fn coil(s: &mut ShellModel, number: &str) {
    done(s, "parts.new", json!({"start": "device"}));
    field(s, "manufacturer", "Walk");
    field(s, "part_number", number);
    done(s, "parts.row", json!({"table": "pieces"}));
    field(s, "pieces[0].what", "ew.fn.coil");
    field(s, "pieces[0].pins", "A1, A2");
    done(s, "parts.save", json!({}));
}

/// A project with the relay [`RL`] made in Parts and its coil placed.
fn relay(tmp: &Tmp, mode: Mode) -> ShellModel {
    let mut s = project_in(tmp, mode);
    coil(&mut s, RL);
    done(&mut s, "parts.back", json!({}));
    place(&mut s, "the Place tool", RL, None, (20, 20), false).expect("its coil");
    s
}

/// The project of `tmp` opened by a person whose My parts stand under `mine`.
fn opened(tmp: &Tmp, mine: &std::path::Path, mode: Mode) -> ShellModel {
    let tiers = LibraryTiers::under(&mine.join("data"), &mine.join("cache"), Vec::new(), Vec::new());
    let mut s = ShellModel::new(mode, tmp.config().with_libraries(Some(tiers)));
    done(
        &mut s,
        "file.open",
        json!({"dir": tmp.0.join("p.ew").to_string_lossy()}),
    );
    s
}

/// Saves the project and closes the window.
fn closed(mut s: ShellModel) {
    done(&mut s, "file.save", json!({}));
    s.shutdown();
}

/// A maker's file that gives the relay the order number `order`, read into the list of Parts.
fn import(s: &mut ShellModel, tmp: &Tmp, order: &str) {
    let path = tmp.0.join("relay.xml");
    std::fs::write(
        &path,
        format!(
            r#"<partsmanagement><part P_ARTICLE_PARTNR="{RL}" P_ARTICLE_MANUFACTURER="Walk" P_ARTICLE_ORDERNR="{order}"><functiontemplate connectionDesignation="A1&#10;A2" functiondefinition="4.1.1"/></part></partsmanagement>"#
        ),
    )
    .unwrap();
    done(s, "parts.import", json!({"path": path.to_string_lossy()}));
    s.wait_jobs();
}

/// The file into the project alone: Import, Update them…, Apply, Back, whose question about My parts gets Discard.
fn update_the_project(s: &mut ShellModel, tmp: &Tmp, order: &str) {
    import(s, tmp, order);
    done(s, "parts.import", json!({"update": true}));
    done(s, "preview.apply", json!({}));
    done(s, "parts.back", json!({"discard": true}));
}

/// The relay's sheet open, `value` typed in `name`.
fn typed(s: &mut ShellModel, name: &str, value: &str) {
    done(s, "parts.open", json!({"part": RL}));
    field(s, name, value);
}

/// My parts under `mine` with the order number `order`, saved with no project open.
fn raised(mine: &Tmp, order: &str) {
    let tiers = LibraryTiers::under(
        &mine.0.join("data"),
        &mine.0.join("cache"),
        Vec::new(),
        Vec::new(),
    );
    let mut s = ShellModel::new(Mode::Gui, mine.config().with_libraries(Some(tiers)));
    typed(&mut s, "order_number", order);
    saved(&mut s);
    s.shutdown();
}

/// A Save that asks nothing.
fn saved(s: &mut ShellModel) {
    assert_eq!(s.dispatch("parts.save", &json!({})), Outcome::Done);
    assert!(s.dialog().is_none(), "{:?}", s.dialog());
}

/// The order number and the description of a part's JSON form.
fn said_of(p: &Value) -> (String, String) {
    let text = |v: &Value| match v {
        Value::Object(o) => o.values().find_map(Value::as_str).unwrap_or_default().to_owned(),
        v => v.as_str().unwrap_or_default().to_owned(),
    };
    (text(&p["order_number"]), text(&p["description"]))
}

/// The order number and description of the relay as My parts under `mine` has it; `None` where it has not.
fn mine(at: &std::path::Path) -> Option<(String, String)> {
    in_my_parts(at).get(RL).map(said_of)
}

/// The project as its file has it, and the copy its relay uses.
fn project_used(s: &mut ShellModel, tmp: &Tmp) -> (ew_api::Session, ew_api::output::Uuid) {
    done(s, "file.save", json!({}));
    let (session, _) = ew_api::Session::open_read_only(&tmp.0.join("p.ew"), "test").expect("the project");
    let copy = (session.query().devices().iter())
        .find_map(|(_, d)| d.parts.first().map(|u| u.part.copy.as_uuid()))
        .expect("the relay has its part");
    (session, copy)
}

/// The same of the copy the project's relay uses, which the parts list says too.
fn used(s: &mut ShellModel, tmp: &Tmp) -> (String, String) {
    let (session, copy) = project_used(s, tmp);
    let q = session.query();
    let copy = ew_api::output::Id::from_uuid(copy);
    let said = said_of(&serde_json::to_value(&q.parts().get(copy).expect("its copy").item).unwrap());
    let list = row_export(&q, &RowExport::Kind("parts_summary".to_owned()), None).expect("the parts list");
    let line = (list.csv.lines()).find(|l| l.contains(RL)).expect("its line");
    for text in [&said.0, &said.1] {
        assert!(line.contains(text.as_str()), "{text}: {line}");
    }
    said
}

fn both(order: &str, description: &str) -> (String, String) {
    (order.to_owned(), description.to_owned())
}

#[test]
fn a_part_only_in_my_parts_is_saved_there() {
    let tmp = Tmp::new("leads-only-mine");
    let mut s = project_in(&tmp, Mode::Gui);
    import(&mut s, &tmp, "O-1");
    done(&mut s, "parts.save", json!({}));
    typed(&mut s, "description", "A word of mine");
    saved(&mut s);
    assert_eq!(mine(&tmp.0), Some(both("O-1", "A word of mine")));
    assert!(toast(&s).ends_with("is saved in My parts."), "{}", toast(&s));
    s.shutdown();
}

/// The project of another computer, whose My parts this one does not have, and the project's own copy of it.
#[test]
fn a_part_only_in_the_project_is_saved_there_and_kept_as_saved() {
    let tmp = Tmp::new("leads-only-here");
    closed(relay(&tmp, Mode::Gui));
    let here = Tmp::new("leads-only-here-mine");
    let mut s = opened(&tmp, &here.0, Mode::Gui);
    typed(&mut s, "description", "A word of mine");
    saved(&mut s);
    assert_eq!(used(&mut s, &tmp), both("", "A word of mine"));
    assert_eq!(mine(&here.0), None, "nothing goes to My parts by itself");
    field(&mut s, "order_number", "O-1");
    saved(&mut s);
    assert_eq!(used(&mut s, &tmp), both("O-1", "A word of mine"));
    done(&mut s, "parts.keep", json!({}));
    assert_eq!(mine(&here.0), Some(both("O-1", "A word of mine")));
    assert_eq!(used(&mut s, &tmp), both("O-1", "A word of mine"));
    assert!(toast(&s).ends_with("is kept in My parts."), "{}", toast(&s));
    s.shutdown();
}

/// Keep in my parts, taken back by Undo together with the correction before it, and again after another correction here:
/// My parts' item is never written over by a copy that is no newer, and the toast says what the devices have now.
#[test]
fn a_keep_of_a_part_my_parts_has_already_says_what_differs() {
    let tmp = Tmp::new("leads-kept-before");
    closed(relay(&tmp, Mode::Gui));
    let here = Tmp::new("leads-kept-before-mine");
    let mut s = opened(&tmp, &here.0, Mode::Gui);
    typed(&mut s, "description", "First");
    saved(&mut s);
    done(&mut s, "parts.keep", json!({}));
    done(&mut s, "edit.undo", json!({}));
    done(&mut s, "edit.undo", json!({}));
    let (_, copy) = project_used(&mut s, &tmp);
    done(&mut s, "parts.open", json!({"part": format!("id:{copy}")}));
    field(&mut s, "description", "Second");
    saved(&mut s);
    assert_eq!(used(&mut s, &tmp), both("", "Second"));
    done(&mut s, "parts.keep", json!({}));
    assert_eq!(mine(&here.0), Some(both("", "First")), "not written over");
    assert_eq!(used(&mut s, &tmp), both("", "First"));
    assert_eq!(
        toast(&s),
        "WALK-RL was in My parts already, and this project now uses it as it is there: Description: Second → First."
    );
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(
        used(&mut s, &tmp),
        both("", "Second"),
        "Undo brings the project's back"
    );
    s.shutdown();
}

/// The sheet left open over a Keep taken back by Undo shows the copy the devices use, and a Save corrects that one; done
/// again by Redo, it shows My parts' item.
#[test]
fn an_open_sheet_follows_a_keep_taken_back() {
    let tmp = Tmp::new("leads-keep-undone");
    closed(relay(&tmp, Mode::Gui));
    let here = Tmp::new("leads-keep-undone-mine");
    let mut s = opened(&tmp, &here.0, Mode::Gui);
    let lives = |s: &ShellModel| {
        let open = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("a sheet");
        (open.lives.clone(), open.mine_too, open.used_by.len())
    };
    done(&mut s, "parts.open", json!({"part": RL}));
    done(&mut s, "parts.keep", json!({}));
    assert_eq!(lives(&s), (Lives::Mine, false, 1));
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(lives(&s), (Lives::OnlyHere, true, 1));
    done(&mut s, "edit.redo", json!({}));
    assert_eq!(lives(&s), (Lives::Mine, false, 1));
    done(&mut s, "edit.undo", json!({}));
    field(&mut s, "order_number", "O-1");
    saved(&mut s);
    assert_eq!(used(&mut s, &tmp), both("O-1", ""), "the parts list has it");
    assert_eq!(mine(&here.0), Some(both("", "")), "My parts as the Keep left it");
    s.shutdown();
}

/// The project a colleague saved again after the Keep: the newer copy is the one kept.
#[test]
fn a_keep_writes_the_projects_copy_where_that_is_the_newer_one() {
    let tmp = Tmp::new("leads-keep-newer");
    closed(relay(&tmp, Mode::Gui));
    let here = Tmp::new("leads-keep-newer-mine");
    let mut s = opened(&tmp, &here.0, Mode::Gui);
    done(&mut s, "parts.open", json!({"part": RL}));
    done(&mut s, "parts.keep", json!({}));
    done(&mut s, "edit.undo", json!({}));
    closed(s);
    let mut s = opened(&tmp, &tmp.0, Mode::Gui);
    typed(&mut s, "order_number", "O-2");
    saved(&mut s);
    closed(s);
    let mut s = opened(&tmp, &here.0, Mode::Gui);
    done(&mut s, "parts.open", json!({"part": RL}));
    done(&mut s, "parts.keep", json!({}));
    assert_eq!(mine(&here.0), Some(both("O-2", "")));
    assert_eq!(used(&mut s, &tmp), both("O-2", ""));
    assert!(toast(&s).ends_with("is kept in My parts."), "{}", toast(&s));
    s.shutdown();
}

/// A part taken out of My parts is only in this project: a Save corrects it there, and Keep in my parts brings it back
/// with that correction.
#[test]
fn a_part_taken_out_of_my_parts_comes_back_with_a_keep() {
    let tmp = Tmp::new("leads-taken-out");
    let mut s = relay(&tmp, Mode::Gui);
    typed(&mut s, "order_number", "O-1");
    saved(&mut s);
    done(&mut s, "parts.remove", json!({"confirm": true}));
    assert_eq!(mine(&tmp.0), None);
    typed(&mut s, "description", "A word of mine");
    saved(&mut s);
    assert_eq!(mine(&tmp.0), None);
    assert_eq!(used(&mut s, &tmp), both("O-1", "A word of mine"));
    done(&mut s, "parts.keep", json!({}));
    assert_eq!(mine(&tmp.0), Some(both("O-1", "A word of mine")));
    assert_eq!(used(&mut s, &tmp), both("O-1", "A word of mine"));
    s.shutdown();
}

/// My parts the newer: its values go to the project, and an older value of the project is replaced without a question.
/// So is one typed back to what the project has already.
#[test]
fn a_save_where_my_parts_is_newer_brings_the_project_to_it() {
    let tmp = Tmp::new("leads-mine-newer");
    let mut s = relay(&tmp, Mode::Gui);
    typed(&mut s, "order_number", "O-1");
    saved(&mut s);
    done(&mut s, "parts.back", json!({}));
    import(&mut s, &tmp, "O-2");
    done(&mut s, "parts.save", json!({}));
    assert_eq!(used(&mut s, &tmp).0, "O-1");
    done(&mut s, "parts.back", json!({}));
    done(&mut s, "parts.open", json!({"part": RL}));
    assert_eq!(sheet(&s).text("order_number"), "O-2");
    field(&mut s, "order_number", "O-1");
    saved(&mut s);
    assert_eq!(mine(&tmp.0).unwrap().0, "O-1");
    assert_eq!(used(&mut s, &tmp).0, "O-1");
    done(&mut s, "parts.back", json!({}));
    import(&mut s, &tmp, "O-3");
    done(&mut s, "parts.save", json!({}));
    done(&mut s, "parts.back", json!({}));
    typed(&mut s, "description", "A word of mine");
    saved(&mut s);
    assert_eq!(mine(&tmp.0), Some(both("O-3", "A word of mine")));
    assert_eq!(used(&mut s, &tmp), both("O-3", "A word of mine"));
    s.shutdown();
}

/// The project the newer, by Update them… and Back: a Save keeps the order number only it has, in both, unasked. The
/// sheet, with nothing typed on it, follows Undo and Redo.
#[test]
fn a_save_after_a_file_over_the_project_keeps_what_the_file_brought() {
    let tmp = Tmp::new("leads-project-newer");
    let mut s = relay(&tmp, Mode::Gui);
    update_the_project(&mut s, &tmp, "O-1");
    done(&mut s, "parts.open", json!({"part": RL}));
    let order = |s: &ShellModel| sheet(s).text("order_number").to_owned();
    assert_eq!(order(&s), "O-1");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(order(&s), "", "the sheet follows Undo");
    done(&mut s, "edit.redo", json!({}));
    assert_eq!(order(&s), "O-1");
    field(&mut s, "description", "A word of mine");
    saved(&mut s);
    assert_eq!(mine(&tmp.0), Some(both("O-1", "A word of mine")));
    assert_eq!(used(&mut s, &tmp), both("O-1", "A word of mine"));
    // The Save after it, on the sheet as the first one left it.
    field(&mut s, "description", "");
    field(&mut s, "order_number", "O-2");
    saved(&mut s);
    assert_eq!(mine(&tmp.0), Some(both("O-2", "")));
    assert_eq!(used(&mut s, &tmp), both("O-2", ""));
    s.shutdown();
}

/// The project the newer, on a second computer whose My parts is older.
#[test]
fn a_save_on_a_second_computer_keeps_what_the_first_one_saved() {
    let tmp = Tmp::new("leads-second-computer");
    let mut s = relay(&tmp, Mode::Gui);
    let second = Tmp::new("leads-second-computer-mine");
    copy_dir(&tmp.0.join("data"), &second.0.join("data"));
    typed(&mut s, "order_number", "O-1");
    saved(&mut s);
    closed(s);
    let mut s = opened(&tmp, &second.0, Mode::Gui);
    typed(&mut s, "description", "A word of mine");
    saved(&mut s);
    assert_eq!(mine(&second.0), Some(both("O-1", "A word of mine")));
    assert_eq!(used(&mut s, &tmp), both("O-1", "A word of mine"));
    s.shutdown();
}

/// One version raised apart, each side with an order number of its own: Save asks and names the one that goes, Cancel
/// writes nothing, and the Save after it asks nothing. A script is refused in words.
#[test]
fn a_save_of_two_copies_of_one_version_asks_before_it_replaces() {
    let tmp = Tmp::new("leads-apart");
    let mut s = relay(&tmp, Mode::Gui);
    let second = Tmp::new("leads-apart-mine");
    copy_dir(&tmp.0.join("data"), &second.0.join("data"));
    typed(&mut s, "order_number", "O-A");
    saved(&mut s);
    closed(s);
    raised(&second, "O-B");
    let line =
        "This project has this otherwise than the sheet, and Save replaces it: Order number: O-A → O-B";
    let mut s = opened(&tmp, &second.0, Mode::Headless);
    typed(&mut s, "description", "A word of mine");
    let Outcome::Refused { reason } = s.dispatch("parts.save", &json!({})) else {
        panic!("a script is told");
    };
    let said = ew_viewmodel::strings::render(&reason);
    assert!(
        said.starts_with("Save replaces values that the sheet does not show.") && said.contains(line),
        "{said}"
    );
    s.shutdown();
    let mut s = opened(&tmp, &second.0, Mode::Gui);
    typed(&mut s, "description", "A word of mine");
    assert_eq!(s.dispatch("parts.save", &json!({})), Outcome::Done);
    let Some(dialog @ Dialog::Parts(PartsDialog::SavePart(card))) = s.dialog() else {
        panic!("Save asks: {:?}", s.dialog());
    };
    let spec = ew_viewmodel::dialogs::spec(dialog, &s);
    assert_eq!(
        (spec.title.as_str(), spec.primary.label.as_str()),
        ("Save WALK-RL?", "Save")
    );
    let lines = save_part_lines(card).join("\n");
    assert_eq!(lines.matches("Order number: O-A").count(), 1, "{lines}");
    assert!(
        lines.contains(line) && lines.contains("A word of mine"),
        "{lines}"
    );
    done(&mut s, "ui.dismiss", json!({}));
    assert_eq!(mine(&second.0), Some(both("O-B", "")), "Cancel writes nothing");
    assert_eq!(used(&mut s, &tmp), both("O-A", ""));
    done(&mut s, "parts.save", json!({"confirm": true}));
    assert_eq!(mine(&second.0), Some(both("O-B", "A word of mine")));
    assert_eq!(used(&mut s, &tmp), both("O-B", "A word of mine"));
    field(&mut s, "description", "Another");
    saved(&mut s);
    assert_eq!(used(&mut s, &tmp), both("O-B", "Another"));
    s.shutdown();
}

/// My parts the newer, and what is typed brings the part back to what the project has: My parts takes it, and nothing
/// of the project is left to change.
#[test]
fn a_save_of_what_the_project_has_already_is_no_refusal() {
    let tmp = Tmp::new("leads-back-again");
    closed(relay(&tmp, Mode::Gui));
    // A copy of the project from before the part got its order number.
    let old = Tmp::new("leads-back-again-old");
    copy_dir(&tmp.0.join("p.ew"), &old.0.join("p.ew"));
    let mut s = opened(&tmp, &tmp.0, Mode::Gui);
    typed(&mut s, "order_number", "O-1");
    saved(&mut s);
    closed(s);
    let mut s = opened(&old, &tmp.0, Mode::Gui);
    typed(&mut s, "order_number", "");
    saved(&mut s);
    assert_eq!(mine(&tmp.0), Some(both("", "")));
    assert_eq!(used(&mut s, &old), both("", ""));
    s.shutdown();
}

/// A Keep of a newer copy that the project cannot take (it holds My parts' item at the version before) writes nothing:
/// My parts has its item as it was.
#[test]
fn a_keep_that_is_refused_leaves_my_parts_as_it_was() {
    let tmp = Tmp::new("leads-keep-refused");
    closed(relay(&tmp, Mode::Gui));
    let here = Tmp::new("leads-keep-refused-mine");
    let mut s = opened(&tmp, &here.0, Mode::Gui);
    done(&mut s, "parts.open", json!({"part": RL}));
    let theirs = format!("id:{}", sheet(&s).copy);
    done(&mut s, "parts.keep", json!({}));
    closed(s);
    let mut s = opened(&tmp, &tmp.0, Mode::Gui);
    done(&mut s, "parts.open", json!({"part": theirs}));
    field(&mut s, "order_number", "O-2");
    saved(&mut s);
    closed(s);
    let mut s = opened(&tmp, &here.0, Mode::Gui);
    done(&mut s, "parts.open", json!({"part": theirs}));
    let out = s.dispatch("parts.keep", &json!({}));
    assert!(matches!(out, Outcome::Failed { .. }), "{out:?}");
    assert_eq!(mine(&here.0), Some(both("", "")));
    s.shutdown();
}

/// Use it for every part with this piece… changes the symbol alone in each copy: an order number only the project has
/// stays there, and My parts keeps what it is.
#[test]
fn a_symbol_used_for_every_part_leaves_the_rest_of_each_copy() {
    let tmp = Tmp::new("leads-symbol");
    let mut s = relay(&tmp, Mode::Gui);
    update_the_project(&mut s, &tmp, "O-1");
    coil(&mut s, "WALK-R2");
    done(&mut s, "parts.draw", json!({"piece": 0, "from": "new"}));
    done(
        &mut s,
        "symbol.draw",
        json!({"tool": "rectangle", "x": -4, "y": 4, "x2": 12, "y2": 12}),
    );
    done(&mut s, "parts.use_for_all", json!({}));
    done(&mut s, "parts.use_for_all", json!({"apply": true}));
    done(&mut s, "parts.draw", json!({"done": true}));
    done(&mut s, "parts.back", json!({"discard": true}));
    assert_eq!(used(&mut s, &tmp), both("O-1", ""));
    assert_eq!(mine(&tmp.0), Some(both("", "")));
    let (session, copy) = project_used(&mut s, &tmp);
    let q = session.query();
    let held =
        serde_json::to_value(&q.parts().get(ew_api::output::Id::from_uuid(copy)).unwrap().item).unwrap();
    let symbol = |p: &Value| p["function_template"][0]["symbol"].clone();
    assert!(symbol(&held).is_object(), "{held}");
    assert_eq!(symbol(&held), symbol(&in_my_parts(&tmp.0)[RL]));
    s.shutdown();
}

#[test]
fn a_save_of_two_equal_copies_asks_nothing() {
    let tmp = Tmp::new("leads-equal");
    let mut s = relay(&tmp, Mode::Gui);
    for (order, description) in [("O-1", "First"), ("O-2", "Second")] {
        typed(&mut s, "order_number", order);
        field(&mut s, "description", description);
        saved(&mut s);
        assert_eq!(mine(&tmp.0), Some(both(order, description)));
        assert_eq!(used(&mut s, &tmp), both(order, description));
    }
    s.shutdown();
}
