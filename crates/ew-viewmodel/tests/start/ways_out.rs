// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways out of a project and the text being typed (doc 16 §4.9): what a way out asks about, one thing at a time and
//! in which order (W2), what each answer does (W3), the two things it stops at once (W4), a script's refusals (W5), an
//! end nobody can answer (W6), and a held text whose row is gone (T6).

use std::path::Path;

use ew_viewmodel::ew_api::Session;
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::parts::dialogs::PartsDialog;
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::shell::{ConfirmAnswer, Dialog, Mode, Outcome, ShellModel};
use serde_json::{Value, json};

use crate::common::{Tmp, done, failed, refused, row_key, toast};

/// What can hold something not saved, in the order in which a way out comes to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Held {
    /// A page type its cell refuses.
    Text,
    /// The box of the part in Parts, or a symbol where no part is typed.
    Drawing,
    /// A part typed in Parts.
    Part,
    /// A tag change of two devices in its card.
    Card,
    /// A function text of the project.
    Project,
}

const ORDER: [Held; 5] = [Held::Text, Held::Drawing, Held::Part, Held::Card, Held::Project];

/// The function text [`Held::Project`] is.
const CHANGED: &str = "Changed by the test";

/// The field of the name of -102F1 in the device list.
fn name_of_f1(s: &mut ShellModel) -> Field {
    done(s, "navigator.show", json!({"kind": "devices"}));
    Field::RowName {
        kind: NavKind::Devices,
        row: row_key(s, NavKind::Devices, NavRole::Device, "-102F1"),
    }
}

/// The window on a copy of the sample that holds each of `held`.
fn holding(tmp: &Tmp, held: &[Held]) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    let has = |h: Held| held.contains(&h);
    let row = page_table(&mut s);
    if has(Held::Project) {
        done(&mut s, "select.set", json!({"refs": ["tag:-102F1"]}));
        let text = json!({"row": "device/function_text", "value": CHANGED});
        done(&mut s, "props.set", text);
    }
    if has(Held::Card) {
        done(
            &mut s,
            "select.set",
            json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
        );
        done(
            &mut s,
            "props.set",
            json!({"row": "device/tag.letter", "value": "XF"}),
        );
        assert!(s.property_grid().card().is_some(), "the change waits in its card");
    }
    if has(Held::Part) {
        done(&mut s, "parts.new", json!({"start": "box"}));
        for (field, value) in [("manufacturer", "Example"), ("part_number", "OWN-1")] {
            done(&mut s, "parts.field", json!({"field": field, "value": value}));
        }
        done(&mut s, "part.pin", json!({"add": true, "name": "L+"}));
    }
    if has(Held::Drawing) {
        if has(Held::Part) {
            done(&mut s, "parts.draw", json!({"what": "box"}));
            done(&mut s, "part.box_size", json!({"width": 28, "height": 16}));
        } else {
            done(&mut s, "parts.new_symbol", json!({}));
            let name = json!({"field": "symbol.name", "value": "Window"});
            done(&mut s, "parts.field", name);
            let square = json!({"tool": "rectangle", "x": 0, "y": 0, "x2": 8, "y2": 8});
            done(&mut s, "symbol.draw", square);
        }
    }
    if has(Held::Text) {
        let column = "type".to_owned();
        let kind = NavKind::Pages;
        s.type_text(Field::TableCell { kind, row, column }, "nonsense", "Type");
        s.give_typed();
        let typed = s.typed().expect("it is still held");
        assert!(typed.refused.is_some(), "refused: {typed:?}");
    }
    assert_eq!(
        s.is_dirty(),
        has(Held::Project),
        "{held:?}: only what is asked for"
    );
    s
}

/// Whether the shell asks the question about `held`.
fn asks(s: &ShellModel, held: Held) -> bool {
    match held {
        Held::Text | Held::Card => false,
        Held::Drawing => matches!(s.dialog(), Some(Dialog::ConfirmDiscard { symbol: true, .. })),
        Held::Part => matches!(
            s.dialog(),
            Some(Dialog::Parts(PartsDialog::ConfirmLeavePart { .. }))
        ),
        Held::Project => matches!(s.dialog(), Some(Dialog::ConfirmDiscard { symbol: false, .. })),
    }
}

/// Runs `app.quit` on a shell that holds `held`, answering each question with `answer`: each is asked about once, in
/// order, and nothing closed before the last. A part saved is a change of the project it is saved in.
fn quits(tmp: &Tmp, held: &[Held], answer: ConfirmAnswer) -> ShellModel {
    let mut s = holding(tmp, held);
    let mut held = held.to_vec();
    let saves = answer == ConfirmAnswer::Save && held.contains(&Held::Part);
    if saves && !held.contains(&Held::Project) {
        held.push(Held::Project);
    }
    let mut out = s.dispatch("app.quit", &json!({}));
    for (i, what) in held.iter().enumerate() {
        let at = format!("{held:?}, {answer:?}, at {what:?}");
        assert!(!s.should_quit(), "{at}: nothing closed");
        match what {
            Held::Text | Held::Card => {
                assert!(matches!(out, Outcome::Refused { .. }), "{at}: {out:?}");
                assert_eq!(s.dialog(), None, "{at}: it asks nothing");
                assert!(toast(&s).contains("Choose Quit again"), "{at}: {}", toast(&s));
                out = s.dispatch("app.quit", &json!({}));
            }
            Held::Drawing | Held::Part | Held::Project => {
                assert!(asks(&s, *what), "{at}: {:?}, {out:?}", s.dialog());
                if answer == ConfirmAnswer::Cancel {
                    assert_eq!(s.answer_confirm(answer), Outcome::Done, "{at}");
                    assert_eq!(s.dialog(), None, "{at}: Stay does nothing more");
                    assert!(!s.should_quit(), "{at}");
                    done(&mut s, "app.quit", json!({}));
                    assert!(asks(&s, *what), "{at}: it is still there");
                    out = s.answer_confirm(ConfirmAnswer::Discard);
                } else {
                    out = s.answer_confirm(answer);
                }
                let stops = held.get(i + 1) == Some(&Held::Card);
                assert_eq!(matches!(out, Outcome::Refused { .. }), stops, "{at}: {out:?}");
            }
        }
    }
    assert!(s.should_quit(), "{held:?}, {answer:?}: it quits");
    s
}

/// The project's folder as it was saved: whether it has the changed function text.
fn saved(dir: &Path) -> bool {
    let (session, _) = Session::open_read_only(dir, "ElektraWatt test").expect("the project");
    let q = session.query();
    q.devices().iter().any(|(_, d)| {
        let text = serde_json::to_value(&d.function_text).unwrap_or_default();
        text.to_string().contains(CHANGED)
    })
}

/// Everything a way out can come to, at once and each two of them.
fn sets() -> Vec<Vec<Held>> {
    let mut out = vec![ORDER.to_vec()];
    for (i, a) in ORDER.iter().enumerate() {
        out.extend(ORDER[i + 1..].iter().map(|b| vec![*a, *b]));
    }
    out
}

/// Save at each question: the box, the part and the project are saved, in the order in which one is saved into the
/// next, and the program ends.
#[test]
fn save_at_every_question_saves_each_and_quits() {
    for held in sets() {
        let tmp = Tmp::new("ways-out-save");
        let mut s = quits(&tmp, &held, ConfirmAnswer::Save);
        s.shutdown();
        if held.contains(&Held::Project) {
            assert!(saved(&tmp.sample_copy()), "{held:?}: the project");
        }
        let mut again = tmp.sample_in(Mode::Gui, true, "102");
        let own = again.dispatch("parts.open", &json!({"part": "OWN-1"}));
        assert_eq!(
            own == Outcome::Done,
            held.contains(&Held::Part),
            "{held:?}: {own:?}"
        );
        again.shutdown();
    }
}

/// Discard at each question drops that thing alone, and the project closes without its changes.
#[test]
fn discard_at_every_question_drops_each_and_quits() {
    for held in sets() {
        let tmp = Tmp::new("ways-out-discard");
        let mut s = quits(&tmp, &held, ConfirmAnswer::Discard);
        s.shutdown();
        assert!(!saved(&tmp.sample_copy()), "{held:?}: the project");
        let mut again = tmp.sample_in(Mode::Gui, true, "102");
        let own = again.dispatch("parts.open", &json!({"part": "OWN-1"}));
        assert_ne!(own, Outcome::Done, "{held:?}: the part");
        again.shutdown();
    }
}

/// Stay at each question leaves everything as it was, and the same question comes again.
#[test]
fn stay_at_every_question_changes_nothing() {
    for held in sets() {
        let tmp = Tmp::new("ways-out-stay");
        quits(&tmp, &held, ConfirmAnswer::Cancel).shutdown();
    }
}

/// A Save that is refused ends the way out, its reason on the part's sheet (W3).
#[test]
fn a_save_that_is_refused_ends_the_way_out_with_its_reason() {
    let tmp = Tmp::new("ways-out-save-refused");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    done(&mut s, "parts.new", json!({"start": "device"}));
    done(
        &mut s,
        "parts.field",
        json!({"field": "manufacturer", "value": "Example"}),
    );
    done(&mut s, "file.close", json!({}));
    assert!(asks(&s, Held::Part));
    let out = s.answer_confirm(ConfirmAnswer::Save);
    assert_ne!(out, Outcome::Done, "a part without a number is not saved");
    assert_eq!(s.dialog(), None);
    assert_eq!(s.project_name(), Some("sample.ew"), "nothing closed");
    let sheet = s.parts_place().and_then(|p| p.sheet.as_ref()).expect("its sheet");
    assert!(sheet.error.is_some(), "the reason stands on it");
    s.shutdown();
}

/// Close project with a part typed in Parts, which was opened over the project: Save saves it to My parts and to the
/// project, whose own question comes then; with both saved the project closes, and Parts stays (W3).
#[test]
fn close_project_saves_the_part_and_leaves_parts_open() {
    let tmp = Tmp::new("ways-out-close");
    let mut s = holding(&tmp, &[Held::Part]);
    done(&mut s, "file.close", json!({}));
    assert!(asks(&s, Held::Part));
    assert_eq!(s.answer_confirm(ConfirmAnswer::Save), Outcome::Done);
    assert!(asks(&s, Held::Project), "{:?}", s.dialog());
    assert_eq!(s.answer_confirm(ConfirmAnswer::Save), Outcome::Done);
    assert_eq!(s.project_name(), None, "closed");
    let place = s.parts_place().expect("Parts stays open");
    assert!(place.sheet.as_ref().is_none_or(|o| !o.changed), "{place:?}");
    s.shutdown();
}

/// A way out stops once at a waiting card (W4): the card stands in front, and the same way out again goes on. Anything
/// done between, or another way out, starts over.
#[test]
fn a_way_out_stops_again_after_anything_done_between() {
    let tmp = Tmp::new("ways-out-between");
    let mut s = holding(&tmp, &[Held::Card]);
    let stops = |s: &mut ShellModel, action: &str| refused(s, action, json!({}));
    assert_eq!(stops(&mut s, "app.quit"), "leave-card");
    done(&mut s, "page.goto", json!({"folio": "101"}));
    assert_eq!(stops(&mut s, "app.quit"), "leave-card", "a page shown between");
    assert_eq!(stops(&mut s, "file.close"), "leave-card", "another way out");
    // What the window sends without a press leaves it stopped.
    done(&mut s, "canvas.dwell", json!({"ms": 80}));
    assert!(s.property_grid().card().is_some(), "the card still waits");
    done(&mut s, "file.close", json!({}));
    assert_eq!(s.project_name(), None, "the second goes on without it");
    s.shutdown();
}

/// The questions and the toast in words: a box's names its part (W2, §4.9.5).
#[test]
fn a_box_s_question_names_its_part() {
    let tmp = Tmp::new("ways-out-box");
    let mut s = holding(&tmp, &[Held::Drawing, Held::Part]);
    done(&mut s, "file.close", json!({}));
    let spec = ew_viewmodel::dialogs::spec(s.dialog().expect("the question"), &s);
    assert_eq!(spec.title, "Save the box of OWN-1?");
    assert!(s.symbol_editor().is_some(), "the box shows behind its question");
    s.shutdown();
}

/// The title of page 101 as the page list has it.
fn title_of_101(s: &ShellModel) -> String {
    let pages = s.nav(NavKind::Pages).and_then(|n| n.table()).expect("the pages");
    let at = pages.columns.iter().position(|c| c.key == "title");
    let node = pages.nodes.iter().find(|n| n.label.starts_with("101"));
    node.expect("page 101").cells[at.expect("Title")].clone()
}

/// The key of page 101's row, with the page table open.
fn page_table(s: &mut ShellModel) -> String {
    done(s, "navigator.show", json!({"kind": "pages"}));
    done(s, "navigator.table", json!({"kind": "pages", "on": true}));
    let pages = s.nav(NavKind::Pages).and_then(|n| n.table()).expect("the pages");
    let node = pages.nodes.iter().find(|n| n.label.starts_with("101"));
    node.expect("page 101").key.clone()
}

/// A script's `table.input`, then `app.quit`: the text is given first, and the project is refused as not saved (W5).
#[test]
fn a_script_s_quit_gives_the_text_and_is_refused_as_not_saved() {
    let tmp = Tmp::new("ways-out-script");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    let row = page_table(&mut s);
    done(
        &mut s,
        "table.edit",
        json!({"kind": "pages", "row": row, "column": "title"}),
    );
    done(&mut s, "table.input", json!({"kind": "pages", "text": "Hall 2"}));
    let words = failed(&mut s, "app.quit", json!({}));
    assert_eq!(
        words,
        ew_viewmodel::strings::text(ew_viewmodel::key!("error-unsaved"))
    );
    assert_eq!(title_of_101(&s), "Hall 2", "the text is in the project");
    assert!(!s.should_quit());
    done(&mut s, "app.quit", json!({"discard": true}));
    assert!(s.should_quit());
    s.shutdown();
}

/// A script's `app.quit` with a card open is refused once in words that name `discard`; the same line again passes, and
/// `discard` passes at once (W5).
#[test]
fn a_script_s_quit_is_refused_once_at_a_waiting_card() {
    let with_card = |tmp: &Tmp| {
        let mut s = tmp.sample_in(Mode::Headless, true, "102");
        done(
            &mut s,
            "select.set",
            json!({"refs": ["tag:-101F1", "tag:-102F1"]}),
        );
        let letter = json!({"row": "device/tag.letter", "value": "XF"});
        done(&mut s, "props.set", letter);
        assert!(s.property_grid().card().is_some());
        s
    };
    let tmp = Tmp::new("ways-out-script-card");
    let mut s = with_card(&tmp);
    assert_eq!(refused(&mut s, "app.quit", json!({})), "leave-card-script");
    assert!(!s.should_quit());
    done(&mut s, "app.quit", json!({}));
    assert!(s.should_quit(), "the same line again passes");
    s.shutdown();
    let tmp = Tmp::new("ways-out-script-card-discard");
    let mut s = with_card(&tmp);
    done(&mut s, "app.quit", json!({"discard": true}));
    assert!(s.should_quit());
    s.shutdown();
}

/// The window destroyed with a title typed and its field never left: the next start's recovery has it (W6).
#[test]
fn an_end_nobody_can_answer_leaves_the_text_in_the_recovery() {
    let tmp = Tmp::new("ways-out-destroyed");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    let field = Field::TableCell {
        kind: NavKind::Pages,
        row: page_table(&mut s),
        column: "title".to_owned(),
    };
    s.type_text(field, "Hall 2", "Title");
    s.shutdown();
    let mut next = tmp.empty_shell(Mode::Gui);
    let dir = tmp.sample_copy().to_string_lossy().into_owned();
    done(&mut next, "file.open", json!({ "dir": dir }));
    done(&mut next, "journal.recover", json!({}));
    page_table(&mut next);
    assert_eq!(title_of_101(&next), "Hall 2");
    next.shutdown();
}

/// A text held for a row that is no longer there is refused in words and stays; what comes next runs (T6, T5).
#[test]
fn a_text_whose_row_is_gone_is_refused_in_words_and_stays() {
    let tmp = Tmp::new("ways-out-row-gone");
    let mut s = tmp.sample_in(Mode::Headless, true, "102");
    done(
        &mut s,
        "page.new",
        json!({"folio": "996", "type": "multi_line", "title": "Gone"}),
    );
    page_table(&mut s);
    let pages = s.nav(NavKind::Pages).and_then(|n| n.table()).expect("the pages");
    let node = pages.nodes.iter().find(|n| n.label.starts_with("996"));
    let row = node.expect("the new page").key.clone();
    done(&mut s, "edit.undo", json!({}));
    let field = Field::TableCell {
        kind: NavKind::Pages,
        row,
        column: "title".to_owned(),
    };
    s.type_text(field, "Hall 2", "Title");
    done(&mut s, "file.save", json!({}));
    let typed = s.typed().expect("the text is still held");
    let why = typed.refused.clone().expect("refused");
    assert_eq!(typed.text, "Hall 2");
    assert!(
        why.ends_with('.') && !why.contains("page:"),
        "in words, no key of a row: {why}"
    );
    assert!(
        toast(&s).contains("Title: “Hall 2” was not taken."),
        "{}",
        toast(&s)
    );
    s.shutdown();
}

/// Undo with a text held gives it and takes it back: one step, the project as before the typing, and Redo brings the
/// text (doc 16 §4.9.4). A command chosen twice finds nothing held the second time.
#[test]
fn undo_after_typing_is_one_step_and_redo_brings_the_text() {
    let tmp = Tmp::new("ways-out-undo");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    let field = Field::TableCell {
        kind: NavKind::Pages,
        row: page_table(&mut s),
        column: "title".to_owned(),
    };
    let before = title_of_101(&s);
    s.type_text(field.clone(), "Hall 2", "Title");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(title_of_101(&s), before);
    assert!(!s.is_dirty(), "as before the typing");
    assert_eq!(s.typed(), None);
    done(&mut s, "edit.redo", json!({}));
    assert_eq!(title_of_101(&s), "Hall 2");
    s.type_text(field, "Hall 3", "Title");
    let steps = s.recorded_commands().len();
    for _ in 0..2 {
        done(&mut s, "file.save", json!({}));
    }
    assert_eq!(title_of_101(&s), "Hall 3");
    assert_eq!(s.recorded_commands().len(), steps + 1, "given once");
    s.shutdown();
}

/// What the window sends without a press or a key leaves the text held (T2): the pointer's move and rest and the wheel
/// over a page, the canvas's size, the pane that egui's focus came to, the command search opening.
#[test]
fn what_the_window_sends_by_itself_gives_nothing() {
    let tmp = Tmp::new("ways-out-by-itself");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    let field = Field::TableCell {
        kind: NavKind::Pages,
        row: page_table(&mut s),
        column: "title".to_owned(),
    };
    s.type_text(field, "Hall 2", "Title");
    let sent: [(&str, Value); 5] = [
        ("canvas.pointer", json!({"group": 0, "x_mm": 50.0, "y_mm": 50.0})),
        ("canvas.dwell", json!({"ms": 80})),
        (
            "view.canvas_resize",
            json!({"group": 0, "width": 800.0, "height": 600.0, "ppp": 1.0}),
        ),
        ("ui.focus", json!({"area": "canvas", "group": 0})),
        ("tools.palette", json!({})),
    ];
    for (action, params) in sent {
        let _ = s.dispatch(action, &params);
        let held = s.typed().map(|t| (t.text.as_str(), t.refused.is_some()));
        assert_eq!(held, Some(("Hall 2", false)), "{action}");
    }
    s.shutdown();
}

/// A text typed in one field, then another field typed in with no action between: the first gives its text (T7).
#[test]
fn a_text_typed_in_another_field_gives_the_first() {
    let tmp = Tmp::new("ways-out-two-fields");
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    let row = page_table(&mut s);
    let cell = |column: &str| Field::TableCell {
        kind: NavKind::Pages,
        row: row.clone(),
        column: column.to_owned(),
    };
    s.type_text(cell("title"), "Hall 2", "Title");
    let name = name_of_f1(&mut s);
    assert_eq!(title_of_101(&s), "Hall 2", "another list shown gave it");
    s.type_text(cell("title"), "Hall 3", "Title");
    s.type_text(name, "-102F77", "Name");
    assert_eq!(title_of_101(&s), "Hall 3");
    assert_eq!(s.typed().map(|t| t.text.as_str()), Some("-102F77"));
    s.shutdown();
}
