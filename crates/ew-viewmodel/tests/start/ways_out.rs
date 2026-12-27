// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways out of a project and what is typed or chosen and in no project (doc 16 §4.9): each way out asks one function
//! about every [`Holder`], one thing at a time and in order (W2), does what each answer says (W3), stops once at what has
//! a button of its own (W4), refuses a script (W5), and an end nobody can answer keeps the project's changes (W6).

use std::path::Path;

use ew_viewmodel::ew_api::Session;
use ew_viewmodel::navigators::{NavKind, NavRole};
use ew_viewmodel::shell::leave::Holder;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;
use ew_viewmodel::shell::typed::Field;
use ew_viewmodel::shell::{ConfirmAnswer, Dialog, Mode, Outcome, ShellModel};
use serde_json::{Value, json};

use crate::common::{Tmp, done, failed, refused, row_key, toast};

/// The function text [`Holder::Project`] is.
const CHANGED: &str = "Changed by the test";

/// An EPLAN terminal report whose columns a person maps.
const REPORT: &str = "Terminal strip,Terminal,Level,Part number\n-X1,1,1,\n-X1,2,1,\n";

/// The field of the name of -102F1 in the device list.
fn name_of_f1(s: &mut ShellModel) -> Field {
    done(s, "navigator.show", json!({"kind": "devices"}));
    Field::RowName {
        kind: NavKind::Devices,
        row: row_key(s, NavKind::Devices, NavRole::Device, "-102F1"),
    }
}

/// The window on a copy of the sample that holds something at each of `held`.
fn holding(tmp: &Tmp, held: &[Holder]) -> ShellModel {
    let mut s = tmp.sample_in(Mode::Gui, true, "102");
    let has = |h: Holder| held.contains(&h);
    let row = page_table(&mut s);
    if has(Holder::Map) {
        let file = tmp.path("report.csv");
        std::fs::write(&file, REPORT).expect("the report");
        let file = file.to_string_lossy().into_owned();
        done(&mut s, "file.import_eplan", json!({"file": file, "how": "map"}));
        let strip = json!({"column": "Terminal strip", "member": "strip"});
        done(&mut s, "parts.map", strip);
    }
    if has(Holder::Project) {
        done(&mut s, "select.set", json!({"refs": ["tag:-102F1"]}));
        let text = json!({"row": "device/function_text", "value": CHANGED});
        done(&mut s, "props.set", text);
    }
    if has(Holder::Station) {
        done(&mut s, "plc.new_station", json!({}));
        done(&mut s, "plc.rack_set", json!({"head": "EW-GEN-CPU-1"}));
        done(&mut s, "tab.activate", json!({"group": 0, "index": 0}));
    }
    if has(Holder::Tool) {
        done(&mut s, "tool.text", json!({}));
        let at = json!({"x_mm": 50.0, "y_mm": 50.0});
        done(&mut s, "canvas.press", at.clone());
        done(&mut s, "canvas.release", at);
        done(&mut s, "text.input", json!({"text": "Typed on the page"}));
    }
    if has(Holder::Card) {
        let both = json!({"refs": ["tag:-101F1", "tag:-102F1"]});
        done(&mut s, "select.set", both);
        let letter = json!({"row": "device/tag.letter", "value": "XF"});
        done(&mut s, "props.set", letter);
    }
    if has(Holder::Parts) {
        done(&mut s, "parts.new", json!({"start": "box"}));
        for (field, value) in [("manufacturer", "Example"), ("part_number", "OWN-1")] {
            done(&mut s, "parts.field", json!({"field": field, "value": value}));
        }
        done(&mut s, "part.pin", json!({"add": true, "name": "L+"}));
    }
    if has(Holder::Drawing) {
        if has(Holder::Parts) {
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
    if has(Holder::Text) {
        let column = "type".to_owned();
        let kind = NavKind::Pages;
        s.type_text(Field::TableCell { kind, row, column }, "nonsense", "Type");
        s.give_typed();
    }
    if has(Holder::Form) {
        done(&mut s, "page.title_block", json!({}));
        let Some(Dialog::Form(form)) = s.dialog() else {
            panic!("{:?}", s.dialog());
        };
        let field = form.fields[0].name.clone();
        s.set_form_field(&field, FORM_TEXT);
    }
    for holder in Holder::ALL {
        assert_eq!(s.held(*holder).is_some(), has(*holder), "{held:?}: {holder:?}");
    }
    s
}

/// The text typed in the form of [`Holder::Form`].
const FORM_TEXT: &str = "Typed in a form";

/// Whether the open form has the text typed in it.
fn form_typed(s: &ShellModel) -> bool {
    matches!(s.dialog(), Some(Dialog::Form(f)) if f.fields.iter().any(|f| f.value == FORM_TEXT))
}

/// Whether `held` is asked about: the others have a button of their own, and a way out stops at them once.
fn is_asked(held: Holder) -> bool {
    matches!(held, Holder::Drawing | Holder::Parts | Holder::Project)
}

/// Whether the shell asks the question about `held`.
fn asks(s: &ShellModel, held: Holder) -> bool {
    match (held, s.dialog()) {
        (Holder::Drawing, Some(Dialog::ConfirmDiscard { symbol, .. })) => *symbol,
        (Holder::Project, Some(Dialog::ConfirmDiscard { symbol, .. })) => !symbol,
        (Holder::Parts, Some(Dialog::Parts(PartsDialog::ConfirmLeavePart { .. }))) => true,
        _ => false,
    }
}

/// What a stop says now: beside the buttons of the open form, else in the toast.
fn stop_words(s: &ShellModel) -> String {
    s.dialog_refusal().unwrap_or_else(|| toast(s))
}

/// A way out: its action and what it is called with.
type Way = (&'static str, Value);

/// Whether the way out `way` went through: the program ends, or the project is another one or none.
fn went(s: &ShellModel, way: &Way) -> bool {
    match way.0 {
        "app.quit" => s.should_quit(),
        _ => s.project_name() != Some("sample.ew"),
    }
}

/// Runs the way out `way` on a shell that holds `held`, answering each question with `answer`: it comes to each once, in
/// order, and nothing closed before the last. A part saved is a change of the project it is saved in.
fn leaves(tmp: &Tmp, held: &[Holder], way: &Way, answer: ConfirmAnswer) -> ShellModel {
    let mut s = holding(tmp, held);
    let mut held = held.to_vec();
    let saves = answer == ConfirmAnswer::Save && held.contains(&Holder::Parts);
    if saves && !held.contains(&Holder::Project) {
        held.push(Holder::Project);
    }
    let label = ew_viewmodel::actions::find(way.0).expect("an action").label();
    let mut out = s.dispatch(way.0, &way.1);
    for (i, what) in held.iter().enumerate() {
        let at = format!("{held:?}, {way:?}, {answer:?}, at {what:?}");
        assert!(!went(&s, way), "{at}: nothing closed");
        if !is_asked(*what) {
            assert!(matches!(out, Outcome::Refused { .. }), "{at}: {out:?}");
            let words = stop_words(&s);
            assert!(words.contains(&format!("Choose {label} again")), "{at}: {words}");
            out = s.dispatch(way.0, &way.1);
            continue;
        }
        assert!(asks(&s, *what), "{at}: {:?}, {out:?}", s.dialog());
        if answer == ConfirmAnswer::Cancel {
            assert_eq!(s.answer_confirm(answer), Outcome::Done, "{at}");
            assert_eq!(
                form_typed(&s),
                held.contains(&Holder::Form),
                "{at}: what lay under it is back"
            );
            assert!(!went(&s, way), "{at}: Stay does nothing more");
            for held in &held[i..] {
                assert!(s.held(*held).is_some(), "{at}: {held:?} is still there");
            }
            // The same way out comes to it again, past what it stopped at.
            out = s.dispatch(way.0, &way.1);
            for _ in held[..i].iter().filter(|h| !is_asked(**h)) {
                if !asks(&s, *what) {
                    out = s.dispatch(way.0, &way.1);
                }
            }
            assert!(asks(&s, *what), "{at}: it is asked again, {out:?}");
            out = s.answer_confirm(ConfirmAnswer::Discard);
        } else {
            out = s.answer_confirm(answer);
        }
    }
    assert!(
        went(&s, way),
        "{held:?}, {way:?}, {answer:?}: it goes through, {out:?}"
    );
    s
}

/// Every holder on a project with nothing to save and on one with changes, with each answer where a question is asked.
fn walk(way: impl Fn(&Tmp) -> Way) {
    for holder in Holder::ALL {
        for changed in [false, true] {
            let mut held = vec![*holder];
            if changed && *holder != Holder::Project {
                held.push(Holder::Project);
            }
            let answers: &[ConfirmAnswer] = match held.iter().any(|h| is_asked(*h)) {
                true => &[ConfirmAnswer::Save, ConfirmAnswer::Discard, ConfirmAnswer::Cancel],
                false => &[ConfirmAnswer::Discard],
            };
            for answer in answers {
                let tmp = Tmp::new("ways-out-walk");
                leaves(&tmp, &held, &way(&tmp), *answer).shutdown();
            }
        }
    }
}

/// Quit comes to everything that is in no project.
#[test]
fn quit_comes_to_every_holder() {
    walk(|_| ("app.quit", json!({})));
}

/// Close project comes to everything that is in no project.
#[test]
fn close_project_comes_to_every_holder() {
    walk(|_| ("file.close", json!({})));
}

/// Another project opened comes to everything that is in no project.
#[test]
fn another_project_opened_comes_to_every_holder() {
    walk(|tmp| {
        let other = tmp.path("other.ew");
        if !other.exists() {
            ew_testdir::copy_dir(Path::new(ew_testdir::SAMPLE), &other);
        }
        ("file.open", json!({ "dir": other.to_string_lossy() }))
    });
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

/// Everything at once but a form, which opens on no drawing: each is come to in order, Save saves the box, the part and
/// the project, one into the next, Discard drops each, and Stay leaves each as it was.
#[test]
fn everything_at_once_is_come_to_in_order() {
    let quit = ("app.quit", json!({}));
    let mut all = Holder::ALL.to_vec();
    all.retain(|h| *h != Holder::Form);
    for answer in [ConfirmAnswer::Save, ConfirmAnswer::Discard, ConfirmAnswer::Cancel] {
        let tmp = Tmp::new("ways-out-all");
        leaves(&tmp, &all, &quit, answer).shutdown();
        let keeps = answer == ConfirmAnswer::Save;
        assert_eq!(saved(&tmp.sample_copy()), keeps, "{answer:?}: the project");
        let mut again = tmp.sample_in(Mode::Gui, true, "102");
        let own = again.dispatch("parts.open", &json!({"part": "OWN-1"}));
        assert_eq!(own == Outcome::Done, keeps, "{answer:?}: {own:?}");
        again.shutdown();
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
    assert!(asks(&s, Holder::Parts));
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
    let mut s = holding(&tmp, &[Holder::Parts]);
    done(&mut s, "file.close", json!({}));
    assert!(asks(&s, Holder::Parts));
    assert_eq!(s.answer_confirm(ConfirmAnswer::Save), Outcome::Done);
    assert!(asks(&s, Holder::Project), "{:?}", s.dialog());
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
    let mut s = holding(&tmp, &[Holder::Card]);
    let stops = |s: &mut ShellModel, action: &str| refused(s, action, json!({}));
    assert_eq!(stops(&mut s, "app.quit"), "leave-again");
    done(&mut s, "page.goto", json!({"folio": "101"}));
    assert_eq!(stops(&mut s, "app.quit"), "leave-again", "a page shown between");
    assert_eq!(stops(&mut s, "file.close"), "leave-again", "another way out");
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
    let mut s = holding(&tmp, &[Holder::Drawing, Holder::Parts]);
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
    assert_eq!(refused(&mut s, "app.quit", json!({})), "leave-unfinished-script");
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
        toast(&s).contains("Title: “Hall 2” was not accepted."),
        "{}",
        toast(&s)
    );
    s.shutdown();
}

/// Undo with a text held, being typed or refused, puts that text away and steps no history (doc 16 §4.9.1, T9): the
/// step before it stands. A command chosen twice finds nothing held the second time.
#[test]
fn undo_with_a_text_held_puts_it_away_and_steps_nothing() {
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
    s.type_text(field.clone(), "Hall 2", "Title");
    s.give_typed();
    let name = name_of_f1(&mut s);
    s.type_text(name, "-102S1", "Name");
    s.give_typed();
    assert!(s.typed().is_some_and(|t| t.refused.is_some()), "a name taken");
    done(&mut s, "edit.undo", json!({}));
    assert_eq!(s.typed(), None, "the refused text is put away");
    assert_eq!(title_of_101(&s), "Hall 2", "and the step before it stands");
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
