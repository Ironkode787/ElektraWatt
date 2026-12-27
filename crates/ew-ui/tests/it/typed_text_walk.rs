// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The walk of doc 16 §4.9.6: a text typed in each kind of field the window has ([`FieldKind::ALL`]), its field on
//! screen or taken off it in every way its surface can be, then every way out of the project (the rows of the action
//! table that say so) and Save. The text is in its place, or it is still held; nothing closed without a question.
//! Escape and Undo put it away, and in the symbol editor Discard and Back.

use std::path::{Path, PathBuf};

use crate::support::{self, Tmp, dispatch, harness_with, on_sample, shard, shard_tests};

use egui::{Event, Key, Modifiers, MouseWheelUnit, Role, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT as _;
use ew_ui::app::App;
use ew_viewmodel::ew_api::parts::PartFound;
use ew_viewmodel::actions::{ACTIONS, ActionMeta, parse_signature};
use ew_viewmodel::navigators::NavKind;
use ew_viewmodel::shell::parts::dialogs::PartsDialog;
use ew_viewmodel::shell::typed::FieldKind;
use ew_viewmodel::shell::{ConfirmAnswer, Dialog, EplanStep, Mode, Outcome, ShellModel};
use serde_json::{Value, json};

type Window = Harness<'static, App>;

/// A window low enough that a list of the sample scrolls.
const LOW: Vec2 = Vec2::new(1920.0, 640.0);

/// Opens a field; `true` for the one of its kind that refuses.
type Opener = Box<dyn Fn(&mut Window, bool)>;

/// How the walk types in one kind of field.
struct Way {
    /// Opens the field, or brings what holds it on screen; `true` for the field of the kind that refuses
    /// [`Way::refused`].
    open: Opener,
    /// How the name of that field starts, where it does not take the keyboard as it opens.
    name: fn(bool) -> Option<&'static str>,
    /// Two texts it takes.
    good: [&'static str; 2],
    /// A text it refuses.
    refused: Option<&'static str>,
}

/// Where a kind of field stands, which says how it can leave the screen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum On {
    /// A list of the left column.
    List,
    /// Properties.
    Properties,
    /// The page view: a station's view, a tool's card, a card over the page.
    Page,
    /// A dialog, the wizard or Parts, which covers the project.
    Over,
}

/// The ways a field's surface can stop drawing it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Surface {
    Drawn,
    ScrolledAway,
    TabBehind,
    ColumnCollapsed,
    PartsOver,
    RowFilteredOut,
}

const SURFACES: [Surface; 6] = [
    Surface::Drawn,
    Surface::ScrolledAway,
    Surface::TabBehind,
    Surface::ColumnCollapsed,
    Surface::PartsOver,
    Surface::RowFilteredOut,
];

/// Whether the surface `on` can stop drawing a field as `surface` says.
fn can(on: On, surface: Surface) -> bool {
    match surface {
        Surface::Drawn | Surface::ScrolledAway => true,
        Surface::TabBehind | Surface::PartsOver => on != On::Over,
        Surface::ColumnCollapsed => matches!(on, On::List | On::Properties),
        Surface::RowFilteredOut => on == On::List,
    }
}

/// Takes the field off the screen as `surface` says, by what a person does; where the pointer turned the wheel.
fn hide(h: &mut Window, surface: Surface) -> Option<egui::Pos2> {
    let mut wheeled = None;
    let act = |h: &mut Window, action: &str, params: Value| {
        let _ = h.state_mut().shell_mut().dispatch(action, &params);
    };
    match surface {
        Surface::Drawn => {}
        Surface::ScrolledAway => {
            wheeled = focused(h).map(|(_, rect)| rect.center());
            if let Some(at) = wheeled {
                wheel(h, at, -4000.0);
            }
        }
        Surface::TabBehind => {
            let tab = support::view_tabs(h)
                .iter()
                .find(|n| n.accesskit_node().is_selected() == Some(false))
                .map(|n| n.rect().center());
            if let Some(at) = tab {
                click(h, at);
            }
        }
        Surface::ColumnCollapsed => {
            act(h, "rail.show", json!({"pane": "pages"}));
            act(h, "props.show", json!({"on": false}));
        }
        Surface::PartsOver => act(h, "parts.open", json!({})),
        Surface::RowFilteredOut => {
            for kind in ["pages", "devices"] {
                act(
                    h,
                    "navigator.filter",
                    json!({"kind": kind, "text": "no such row"}),
                );
            }
        }
    }
    h.run_ok();
    wheeled
}

/// Brings back what [`hide`] took away, with the wheel turned back at `wheeled`.
fn show(h: &mut Window, surface: Surface, wheeled: Option<egui::Pos2>) {
    let act = |h: &mut Window, action: &str, params: Value| {
        let _ = h.state_mut().shell_mut().dispatch(action, &params);
    };
    match surface {
        Surface::PartsOver => act(h, "parts.back", json!({})),
        Surface::RowFilteredOut => {
            for kind in ["pages", "devices"] {
                act(h, "navigator.filter", json!({"kind": kind, "text": ""}));
            }
        }
        Surface::Drawn | Surface::ScrolledAway | Surface::TabBehind | Surface::ColumnCollapsed => {}
    }
    h.run_ok();
    if let Some(at) = wheeled {
        wheel(h, at, 4000.0);
    }
}

pub(crate) fn click(h: &mut Harness<'_, App>, at: egui::Pos2) {
    h.input_mut().events.push(Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_ok();
}

/// The wheel turned by `by` points with the pointer at `at`.
pub(crate) fn wheel(h: &mut Harness<'_, App>, at: egui::Pos2, by: f32) {
    h.event(Event::PointerMoved(at));
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: Vec2::new(0.0, by),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    h.run_ok();
}

/// The text and the place of the text field with the keyboard.
pub(crate) fn focused(h: &Harness<'_, App>) -> Option<(String, egui::Rect)> {
    let field = |n: &egui_kittest::Node<'_>| {
        let role = n.accesskit_node().role();
        n.accesskit_node().is_focused() && matches!(role, Role::TextInput | Role::MultilineTextInput)
    };
    let node = h.root().children_recursive().find(field)?;
    Some((node.accesskit_node().value().unwrap_or_default(), node.rect()))
}

/// Replaces the text of the field with the keyboard by `text`.
pub(crate) fn retype(h: &mut Harness<'_, App>, text: &str) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_ok();
    h.event(Event::Text(text.to_owned()));
    h.run_ok();
}

/// Opens the field of `way` and gives it the keyboard; the text it shows.
fn enter(h: &mut Window, way: &Way, refuses: bool, at: &str) -> String {
    (way.open)(h, refuses);
    h.run_ok();
    if let Some(name) = (way.name)(refuses) {
        let field = h.root().children_recursive().find(|n| {
            let n = n.accesskit_node();
            n.label().is_some_and(|l| l.starts_with(name))
                && matches!(
                    n.role(),
                    Role::TextInput | Role::MultilineTextInput | Role::SpinButton
                )
        });
        field.unwrap_or_else(|| panic!("{at}: the field {name}")).focus();
        h.run_ok();
        h.run_ok();
    }
    let shell = h.state().shell();
    let state = || format!("{:?}, {:?}, {:?}", shell.typed(), shell.dialog(), shell.toast());
    focused(h)
        .unwrap_or_else(|| panic!("{at}: a field has the keyboard; {}", state()))
        .0
}

/// The text of a drawing's texts: what a text typed on the drawing makes has no field that shows it again.
fn drawn_texts(h: &Window) -> String {
    let editor = h.state().shell().symbol_editor().expect("the drawing");
    serde_json::to_string(&editor.draft.symbol.graphics).expect("its shapes")
}

/// The files the ways out open.
struct Files {
    other: PathBuf,
    ewz: PathBuf,
    qet: PathBuf,
    report: PathBuf,
    /// The preset that fits the report.
    preset: String,
    root: PathBuf,
}

impl Files {
    fn new(tmp: &Tmp) -> Files {
        let root = tmp.0.to_path_buf();
        let other = tmp.sample("other.ew");
        let ewz = root.join("other.ewz");
        let mut shell = ShellModel::new(Mode::Headless, tmp.config());
        support::done(&mut shell, "file.open", json!({ "dir": path(&other) }));
        support::done(&mut shell, "file.export_ewz", json!({ "path": path(&ewz) }));
        support::done(&mut shell, "file.close", json!({}));
        support::done(&mut shell, "templates.add", json!({ "dir": path(&other) }));
        shell.shutdown();
        let qet = root.join("plant.qet");
        std::fs::write(
            &qet,
            r#"<project version="0.100" title="Plant"><diagram title="Supply" folio="1" order="1" cols="17" colsize="60" rows="8" rowsize="80" height="640"/></project>"#,
        )
        .expect("a QElectroTech project");
        let report = root.join("terminals.csv");
        std::fs::write(&report, REPORT).expect("a report");
        let mut shell = ShellModel::new(Mode::Gui, tmp.config());
        support::done(&mut shell, "file.import_eplan", json!({ "file": path(&report) }));
        let Some(Dialog::ImportEplan {
            step: EplanStep::Report { fits, .. },
            ..
        }) = shell.dialog()
        else {
            panic!("the report's step: {:?}", shell.dialog())
        };
        let preset = fits[0].0.clone();
        shell.shutdown();
        Files {
            other,
            ewz,
            qet,
            report,
            preset,
            root,
        }
    }

    /// The `n`th call of the way out `a` that would leave the project at once, built from its signature.
    fn call(&self, a: &ActionMeta, n: usize) -> Value {
        let mut p = json!({});
        for param in parse_signature(a.params).expect("its signature") {
            let value = match (param.name.as_str(), a.id) {
                ("dir", "file.open") => json!(path(&self.other)),
                ("dir", _) => json!(path(&self.root.join(format!("{}.new-{n}.ew", a.id)))),
                ("path", _) => json!(path(&self.ewz)),
                ("file", "file.import_eplan") => json!(path(&self.report)),
                ("file", _) => json!(path(&self.qet)),
                ("how", "file.import_eplan") => json!("report"),
                ("how", _) => json!("read_only"),
                ("preset", _) => json!(self.preset),
                ("index", "file.open_recent") => json!(0),
                ("index", _) => json!(1),
                ("tutorial", _) => {
                    let first = ew_viewmodel::actions::tutorials().next().expect("a tutorial");
                    json!(first.0)
                }
                _ => continue,
            };
            p[param.name.as_str()] = value;
        }
        p
    }
}

const REPORT: &str = "Terminal strip,Terminal,Level,Part number\n-X1,1,1,\n-X1,2,1,\n";

fn path(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// Whether a way out asked its question or stopped at what is not saved.
fn asked(h: &Window, outcome: &Outcome) -> bool {
    let shell = h.state().shell();
    matches!(
        shell.dialog(),
        Some(Dialog::ConfirmDiscard { .. } | Dialog::Parts(PartsDialog::ConfirmLeavePart { .. }))
    ) || matches!(outcome, Outcome::Refused { .. })
}

/// Runs `action` and answers its question with Stay; panics where it closed the project or asked nothing.
fn run(h: &mut Window, action: &'static str, params: &Value, at: &str) -> Outcome {
    let epoch = h.state().shell().project_epoch();
    let outcome = h.state_mut().shell_mut().dispatch(action, params);
    h.run_ok();
    let shell = h.state().shell();
    assert_eq!(shell.project_epoch(), epoch, "{at}: nothing closed ({outcome:?})");
    assert!(!shell.should_quit(), "{at}: the program goes on");
    if action != "file.save" {
        // A practice project opens in a second window, and this one goes on.
        let beside = action == "help.tutorials" && outcome == Outcome::Done;
        assert!(
            beside || asked(h, &outcome),
            "{at}: it asked or stopped: {outcome:?}"
        );
    }
    if matches!(
        h.state().shell().dialog(),
        Some(Dialog::ConfirmDiscard { .. } | Dialog::Parts(PartsDialog::ConfirmLeavePart { .. }))
    ) {
        h.state_mut().shell_mut().answer_confirm(ConfirmAnswer::Cancel);
        h.run_ok();
    }
    outcome
}

/// Every way out of a project, then Save.
fn actions() -> impl Iterator<Item = &'static ActionMeta> {
    let save = ACTIONS.iter().filter(|a| a.id == "file.save");
    ACTIONS.iter().filter(|a| a.leaves_project).chain(save)
}

/// Changes the project, so that every way out has a question to ask, also of a text that is no part of it.
fn change(h: &mut Window) {
    static TITLES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = TITLES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let params = json!({"kind": "page", "targets": [{"ref": "folio:103"}], "path": "title",
        "value": format!("Changed {n}")});
    let set = json!({"cmd": "fields.set", "params": params});
    let _ = h.state_mut().shell_mut().dispatch("command.run", &set);
    h.run_ok();
}

/// A part typed in Parts, with a project open and over the start page, then every way out in turn (W1): each asks about
/// the part or is refused, and Stay keeps it.
#[test]
fn every_way_out_asks_about_a_part_typed() {
    let tmp = Tmp::new();
    let files = Files::new(&tmp);
    for (round, project) in [(1, true), (2, false)] {
        let mut shell = ShellModel::new(Mode::Gui, tmp.config());
        if project {
            support::done(
                &mut shell,
                "file.open",
                json!({ "dir": path(&tmp.sample("part.ew")) }),
            );
        }
        support::done(&mut shell, "parts.open", json!({}));
        support::done(&mut shell, "parts.new", json!({"start": "device"}));
        let number = json!({"field": "part_number", "value": "OWN-1"});
        support::done(&mut shell, "parts.field", number);
        let asks = |shell: &ShellModel| {
            matches!(
                shell.dialog(),
                Some(Dialog::Parts(PartsDialog::ConfirmLeavePart { .. }))
            )
        };
        let epoch = shell.project_epoch();
        let mut asked = Vec::new();
        for (n, meta) in ACTIONS.iter().filter(|a| a.leaves_project).enumerate() {
            let at = format!("{}, a project open: {project}", meta.id);
            let outcome = shell.dispatch(meta.id, &files.call(meta, round * 100 + n));
            assert_eq!(shell.project_epoch(), epoch, "{at}: nothing closed or opened");
            assert!(!shell.should_quit(), "{at}: the program goes on");
            if asks(&shell) {
                asked.push(meta.id);
                assert_eq!(shell.answer_confirm(ConfirmAnswer::Cancel), Outcome::Done, "{at}");
            } else {
                // A practice project opens in a second window beside an open one.
                let beside = project && meta.id == "help.tutorials";
                let refused = matches!(outcome, Outcome::Refused { .. });
                assert!(beside || refused, "{at}: {outcome:?}, {:?}", shell.dialog());
            }
        }
        assert!(
            asked.contains(&"file.open") && asked.contains(&"app.quit"),
            "{asked:?}"
        );
        assert_eq!(shell.dispatch("app.quit", &json!({})), Outcome::Done);
        assert!(asks(&shell), "the part is still typed");
        shell.shutdown();
    }
}

/// The walk of one kind of field.
fn walk(kind: FieldKind) {
    let tmp = Tmp::new();
    let files = Files::new(&tmp);
    let (mut h, on, way) = opener(&tmp, kind);
    if h.state().shell().settings().templates.is_empty() {
        // The company standard that `templates.edit` opens, in a window with settings of its own.
        support::done(
            h.state_mut().shell_mut(),
            "templates.add",
            json!({ "dir": path(&files.other) }),
        );
        let _ = h.state_mut().shell_mut().dispatch("ui.dismiss", &json!({}));
    }
    change(&mut h);

    let mut last: Option<&str> = None;
    let mut turn = 0;
    for surface in SURFACES.into_iter().filter(|s| can(on, *s)) {
        for meta in actions() {
            let action = meta.id;
            let at = format!("{kind:?} {surface:?} {action}");
            let shown = enter(&mut h, &way, false, &at);
            if let Some(last) = last {
                match kind {
                    FieldKind::DrawnText => assert!(drawn_texts(&h).contains(last), "{at}: {last}"),
                    _ => assert_eq!(shown, last, "before {at}: the field has the text again"),
                }
            }
            let text = way.good[turn % 2];
            turn += 1;
            retype(&mut h, text);
            let held = h
                .state()
                .shell()
                .typed()
                .map(|t| (t.field.kind(), t.text.clone()));
            assert_eq!(held, Some((kind, text.to_owned())), "{at}: the shell holds it");
            let wheeled = hide(&mut h, surface);
            let given = h.state().shell().typed().is_none();
            run(&mut h, action, &files.call(meta, turn), &at);
            show(&mut h, surface, wheeled);
            let shell = h.state_mut().shell_mut();
            if let Some(t) = shell.typed() {
                assert_eq!(
                    (t.text.as_str(), &t.refused),
                    (text, &None),
                    "{at}: what is still held is the text"
                );
                shell.give_typed();
            }
            assert_eq!(h.state().shell().typed(), None, "{at}: its place took it");
            if action == "file.save" {
                change(&mut h);
            }
            // A set saved is done: its name went with it.
            last = ((kind, action) != (FieldKind::SetSource, "file.save")).then_some(text);
            // What hid the field was an action or a press, which gave the text: one way out says what they all would.
            if given {
                break;
            }
        }
    }
    escape_discards(&mut h, kind, on, &way, last);
    undo_puts_away(&mut h, kind, &way, last);
    if let Some(refused) = way.refused {
        refused_stops_once(&mut h, kind, &way, refused, &files);
    }
    discard_and_back(&mut h, kind, &way);
    leaving_asks(&mut h, kind, &way, &tmp);
    h.state_mut().shell_mut().shutdown();
}

/// Escape discards the text, its field drawn or not (T4); the wizard's fields take theirs (doc 16 §6.3).
fn escape_discards(h: &mut Window, kind: FieldKind, on: On, way: &Way, last: Option<&str>) {
    for surface in [Surface::Drawn, Surface::ScrolledAway] {
        if !can(on, surface) {
            continue;
        }
        let at = format!("{kind:?} {surface:?} Escape");
        let before = enter(h, way, false, &at);
        let texts = (kind == FieldKind::DrawnText).then(|| drawn_texts(h));
        let other = way.good.iter().find(|g| Some(**g) != last).expect("another text");
        retype(h, other);
        let field = h.state().shell().typed().expect("held").field.clone();
        let wheeled = hide(h, surface);
        h.key_press(Key::Escape);
        h.run_ok();
        h.run_ok();
        assert_eq!(h.state().shell().typed(), None, "{at}: nothing is held");
        show(h, surface, wheeled);
        if field.takes_at_escape() {
            assert_eq!(enter(h, way, false, &at), *other, "{at}: taken");
            retype(h, &before);
            h.key_press(Key::Escape);
            h.run_ok();
            continue;
        }
        match texts {
            Some(texts) => assert_eq!(drawn_texts(h), texts, "{at}: no text is made"),
            None => assert_eq!(enter(h, way, false, &at), before, "{at}: the old value"),
        }
    }
}

/// Types `text` in the field of `way`, given to it where it is the one it refuses; what the field showed before.
fn hold(h: &mut Window, way: &Way, refuses: bool, text: &str, at: &str) -> String {
    let before = enter(h, way, refuses, at);
    retype(h, text);
    if refuses {
        h.state_mut().shell_mut().give_typed();
        h.run_ok();
    }
    before
}

/// Discard and Back of the symbol editor, for a field of Parts (T10): Discard drops its text, being typed or refused,
/// and answers Done; Back stops once at one refused; no text of Parts outlives either.
fn discard_and_back(h: &mut Window, kind: FieldKind, way: &Way) {
    if h.state().shell().symbol_editor().is_none() {
        return;
    }
    let at = format!("{kind:?} Discard and Back");
    let held = |h: &Window| h.state().shell().typed().map(|t| t.text.clone());
    for (refuses, text) in [(false, Some(way.good[0])), (true, way.refused)] {
        let Some(text) = text else { continue };
        hold(h, way, refuses, text, &at);
        dispatch(h, "parts.discard", json!({}));
        h.run_ok();
        assert_eq!(held(h), None, "{at}: Discard drops {text}");
        // A new symbol's drawing went back to how it was opened, its shapes with it: they are drawn again.
        let editor = h.state().shell().symbol_editor();
        if editor.is_some_and(|e| e.device_box().is_none()) {
            a_drawing(h);
        }
    }
    let (refuses, text) = way.refused.map_or((false, way.good[1]), |text| (true, text));
    hold(h, way, refuses, text, &at);
    if refuses {
        let out = h.state_mut().shell_mut().dispatch("parts.back", &json!({}));
        h.run_ok();
        assert!(
            matches!(out, Outcome::Refused { .. }),
            "{at}: Back stops: {out:?}"
        );
        assert_eq!(held(h).as_deref(), Some(text), "{at}: it stays");
    }
    dispatch(h, "parts.back", json!({}));
    h.run_ok();
    assert_eq!(held(h), None, "{at}: no text of Parts outlives it");
    if refuses {
        let toast = h.state().shell().toast().map(|t| t.text.clone());
        let toast = toast.unwrap_or_default();
        assert!(
            !toast.contains(text),
            "{at}: the stop's toast went with it: {toast}"
        );
    }
}

/// Every act that leaves a drawing or a box of Parts for another (T10): it stops once at a refused text of its fields
/// and, chosen again, goes on without it; Done, which saves the box, lets the text go with it.
fn leaving_asks(h: &mut Window, kind: FieldKind, way: &Way, tmp: &Tmp) {
    let refused = match kind {
        FieldKind::DrawingNumber => "1,500",
        FieldKind::PinPlace => "bad_place",
        _ => return,
    };
    let table = tmp.0.join("parts.csv");
    std::fs::write(&table, "Part number;Manufacturer\nX-1;Example\n").expect("the table");
    let held = |h: &Window| h.state().shell().typed().map(|t| t.text.clone());
    let new = ("parts.new", json!({"start": "device"}));
    let mut acts = vec![("parts.new_symbol", json!({})), new];
    let mut own = None;
    if kind == FieldKind::DrawingNumber {
        // A part with a piece of its own, to draw it and to open it.
        dispatch(h, "parts.new", json!({"start": "device"}));
        for (field, value) in [
            ("manufacturer", "Example"),
            ("part_number", "LEAVE-1"),
            ("pieces[0].what", "ew.fn.coil"),
            ("pieces[0].pins", "A1, A2"),
        ] {
            if field == "pieces[0].what" {
                dispatch(h, "parts.row", json!({"table": "pieces"}));
            }
            dispatch(h, "parts.field", json!({"field": field, "value": value}));
        }
        dispatch(h, "parts.save", json!({}));
        let shell = h.state().shell();
        let listed: Vec<String> = (shell.parts_place().expect("shown").found.iter())
            .take(2)
            .map(PartFound::param)
            .collect();
        let saved = shell.parts_place().and_then(|p| p.sheet.as_ref());
        own = saved.map(|o| json!({"part": format!("id:{}", o.sheet.copy)}));
        acts.extend([
            ("parts.draw", json!({"piece": 0, "from": "new"})),
            ("parts.open", json!({"symbol": "ew.iec.coil@qet10"})),
            ("parts.open", json!({"part": listed[0]})),
            ("parts.open", json!({"part": listed[1], "add": true})),
            ("parts.import", json!({"path": path(&table)})),
            ("parts.find", json!({"scope": "import"})),
        ]);
    }
    for (action, params) in acts {
        let at = format!("{kind:?} {action} {params}");
        match &own {
            Some(own) => {
                if action == "parts.draw" {
                    dispatch(h, "parts.open", own.clone());
                }
                a_drawing(h);
            }
            None => {
                // Out of Parts, the sheet of the last box dropped, and a box again.
                while h.state().shell().parts_place().is_some() {
                    dispatch(h, "parts.back", json!({"discard": true}));
                }
                a_box(h);
            }
        }
        hold(h, way, true, refused, &at);
        let out = h.state_mut().shell_mut().dispatch(action, &params);
        h.run_ok();
        assert!(matches!(out, Outcome::Refused { .. }), "{at}: it stops: {out:?}");
        assert_eq!(held(h).as_deref(), Some(refused), "{at}: it stays");
        let out = h.state_mut().shell_mut().dispatch(action, &params);
        h.run_ok();
        assert_eq!(held(h), None, "{at}: chosen again it goes without it: {out:?}");
        if h.state().shell().dialog().is_some() {
            h.state_mut().shell_mut().answer_confirm(ConfirmAnswer::Cancel);
            h.run_ok();
        }
    }
    if kind == FieldKind::PinPlace {
        hold(h, way, true, refused, "Done");
        dispatch(h, "parts.save", json!({}));
        h.run_ok();
        assert_eq!(held(h), None, "{kind:?} Done: the text goes with the box");
    }
}

/// Undo puts a held text away, being typed or refused, and steps no history (T9): neither the project's nor a
/// drawing's.
fn undo_puts_away(h: &mut Window, kind: FieldKind, way: &Way, last: Option<&str>) {
    let steps = |h: &Window| {
        let shell = h.state().shell();
        (shell.revision(), shell.symbol_editor().map(|_| drawn_texts(h)))
    };
    let other = way.good.iter().find(|g| Some(**g) != last).expect("another text");
    for (refuses, text) in [(false, Some(*other)), (true, way.refused)] {
        let Some(text) = text else { continue };
        let at = format!("{kind:?} Undo of {text}");
        let before = hold(h, way, refuses, text, &at);
        let was = steps(h);
        dispatch(h, "edit.undo", json!({}));
        h.run_ok();
        assert_eq!(h.state().shell().typed(), None, "{at}: put away");
        assert_eq!(steps(h), was, "{at}: no step");
        // A text made on the drawing has no field that shows it again: the drawing's texts stand above.
        if kind != FieldKind::DrawnText {
            assert_eq!(enter(h, way, refuses, &at), before, "{at}: the old value");
        }
    }
}

/// A text the field refuses stops every way out once (W4) and stays; the second go comes to the next question. Save
/// saves without it.
fn refused_stops_once(h: &mut Window, kind: FieldKind, way: &Way, refused: &str, files: &Files) {
    change(h);
    enter(h, way, true, &format!("{kind:?} refused"));
    retype(h, refused);
    let held = |h: &Window| {
        let typed = h.state().shell().typed();
        typed.map(|t| (t.text.clone(), t.refused.is_some()))
    };
    hide(h, Surface::ScrolledAway);
    for meta in actions() {
        let action = meta.id;
        let at = format!("{kind:?} refused {action}");
        for n in 1000..1002 {
            run(h, action, &files.call(meta, n), &at);
            assert_eq!(
                held(h),
                Some((refused.to_owned(), true)),
                "{at}: it stays, refused"
            );
        }
    }
}

/// The window on which `kind` is typed in, where it stands, and how it is opened.
fn opener(tmp: &Tmp, kind: FieldKind) -> (Window, On, Way) {
    let none: fn(bool) -> Option<&'static str> = |_| None;
    let settled = |mut h: Window| {
        h.set_size(LOW);
        change(&mut h);
        h
    };
    let sample = |folio: &str| settled(on_sample(tmp, folio));
    let run = |h: &mut Window, action: &str, params: Value| {
        dispatch(h, action, params);
        h.run_ok();
    };
    match kind {
        FieldKind::TableCell => {
            let h = sample("102");
            let open = move |h: &mut Window, refuses: bool| {
                let (kind, column) = match refuses {
                    true => ("plc", "target"),
                    false => ("pages", "title"),
                };
                run(h, "navigator.show", json!({ "kind": kind }));
                run(h, "navigator.table", json!({"kind": kind, "on": true}));
                let row = match refuses {
                    true => crate::cell_editor_text::channel(h).0,
                    false => row_key(h, NavKind::Pages, "101"),
                };
                run(
                    h,
                    "table.edit",
                    json!({"kind": kind, "row": row, "column": column}),
                );
            };
            let way = Way {
                open: Box::new(open),
                name: none,
                good: ["Hall 2", "Hall 3"],
                refused: Some("-Q99"),
            };
            (h, On::List, way)
        }
        FieldKind::Property => {
            let h = sample("102");
            let open = move |h: &mut Window, refuses: bool| {
                run(h, "select.set", json!({"refs": ["tag:-102F1"]}));
                run(h, "props.show", json!({"on": true}));
                run(h, "props.show_advanced", json!({ "on": refuses }));
                let row = if refuses {
                    "device/tag.counter"
                } else {
                    "device/function_text"
                };
                run(h, "props.edit", json!({ "row": row }));
            };
            let way = Way {
                open: Box::new(open),
                name: none,
                good: ["Start left", "Start right"],
                refused: Some("many"),
            };
            (h, On::Properties, way)
        }
        FieldKind::PropertyLanguage => {
            let h = sample("102");
            let open = move |h: &mut Window, _: bool| {
                run(h, "select.set", json!({"refs": ["tag:-102F1"]}));
                run(h, "props.show", json!({"on": true}));
                run(h, "props.mltext", json!({"row": "device/function_text"}));
            };
            let way = Way {
                open: Box::new(open),
                name: |_| Some("Neutral"),
                good: ["Start left", "Start right"],
                refused: None,
            };
            (h, On::Properties, way)
        }
        FieldKind::RowName => {
            let mut h = sample("102");
            run(&mut h, "navigator.show", json!({"kind": "devices"}));
            let row = row_key(&h, NavKind::Devices, "-102S1");
            let open = move |h: &mut Window, _: bool| {
                run(h, "navigator.show", json!({"kind": "devices"}));
                run(h, "navigator.row", json!({"kind": "devices", "key": row}));
                run(h, "navigator.rename", json!({"kind": "devices"}));
            };
            let way = Way {
                open: Box::new(open),
                name: none,
                good: ["-102S77", "-102S78"],
                refused: Some("-102S2"),
            };
            (h, On::List, way)
        }
        FieldKind::RackFact | FieldKind::RackPart | FieldKind::RackName => {
            let mut h = sample("201");
            run(&mut h, "plc.new_station", json!({}));
            run(&mut h, "plc.rack_set", json!({"head": "EW-GEN-VTM-2"}));
            run(
                &mut h,
                "plc.rack_fact",
                json!({"fact": "positions", "text": "24"}),
            );
            run(&mut h, "plc.rack_create", json!({}));
            let tab = h.state().shell().station_tab().expect("the terminal's view");
            let station = tab.station.expect("it is made").to_string();
            let open = move |h: &mut Window, refuses: bool| {
                run(h, "plc.rack_editor", json!({ "station": station }));
                match kind {
                    FieldKind::RackFact => {
                        let fact = if refuses { "positions" } else { "order_code_1" };
                        run(h, "plc.rack_fact", json!({ "fact": fact }));
                    }
                    FieldKind::RackPart => {
                        run(
                            h,
                            "plc.rack_select",
                            json!({"module": station, "position": 1, "to": false}),
                        );
                        run(h, "plc.rack_cell", json!({}));
                    }
                    _ => run(h, "plc.rack_rename", json!({ "device": station })),
                }
            };
            let (good, refused) = match kind {
                FieldKind::RackFact => (["OC-1", "OC-2"], "900"),
                FieldKind::RackPart => (["EW-GEN-VLV-3", "EW-GEN-VLV-53"], "NO-SUCH-PART"),
                _ => (["-201K77", "-201K78"], "-102F1"),
            };
            let way = Way {
                open: Box::new(open),
                name: none,
                good,
                refused: Some(refused),
            };
            (h, On::Page, way)
        }
        FieldKind::RackChannel => {
            let mut h = sample("102");
            run(&mut h, "navigator.show", json!({"kind": "plc"}));
            let (_, channel, module, station, _) = crate::cell_editor_text::channel(&h);
            let open = move |h: &mut Window, _: bool| {
                run(h, "plc.rack_editor", json!({ "station": station }));
                run(h, "plc.rack_select", json!({ "card": module }));
                run(
                    h,
                    "plc.rack_channel",
                    json!({ "channel": channel, "column": "function_text" }),
                );
            };
            let way = Way {
                open: Box::new(open),
                name: none,
                good: ["Start left", "Start right"],
                refused: None,
            };
            (h, On::Page, way)
        }
        FieldKind::MacroValue => {
            let h = settled(crate::macro_values::with_a_card(tmp));
            let way = Way {
                open: Box::new(|_, _| {}),
                name: |refuses| Some(if refuses { "n (" } else { "pt (" }),
                good: ["PSU-A", "PSU-B"],
                // The card keeps what it cannot use, its reason under the field.
                refused: None,
            };
            (h, On::Page, way)
        }
        FieldKind::DriveText => {
            let h = sample("201");
            let open = move |h: &mut Window, _: bool| {
                if h.state().shell().property_grid().card().is_none() {
                    run(h, "fluid.drive", json!({"terminal": "tag:-201K1", "position": 3}));
                }
            };
            let way = Way {
                open: Box::new(open),
                name: |_| Some("Function"),
                good: ["Clamp left", "Clamp right"],
                // The card previews what is typed, its reason under the field.
                refused: None,
            };
            (h, On::Page, way)
        }
        FieldKind::MapSource => {
            let h = sample("102");
            let report = tmp.0.join("klemmen.csv");
            std::fs::write(&report, REPORT).expect("a report");
            let open = move |h: &mut Window, _: bool| {
                if h.state().shell().parts_map().is_none() {
                    let file = path(&report);
                    run(h, "file.import_eplan", json!({ "file": file, "how": "map" }));
                    for (column, member) in [
                        ("Terminal strip", "strip"),
                        ("Terminal", "designation"),
                        ("Level", "level"),
                    ] {
                        run(h, "parts.map", json!({"column": column, "member": member}));
                    }
                }
            };
            let way = Way {
                open: Box::new(open),
                name: |_| Some("Source"),
                good: ["workshop", "warehouse"],
                refused: None,
            };
            (h, On::Over, way)
        }
        FieldKind::SetSource => {
            let h = sample("102");
            let parts = tmp.0.join("own.csv");
            let columns = "key,manufacturer,part_number,kind\nP-1,Example,P-1,device\n";
            std::fs::write(&parts, columns).expect("a parts table");
            let open = move |h: &mut Window, _: bool| {
                if h.state().shell().import_set().is_none() {
                    run(h, "parts.import", json!({ "path": path(&parts) }));
                }
            };
            let way = Way {
                open: Box::new(open),
                name: |_| Some("Saved as"),
                good: ["workshop", "warehouse"],
                refused: None,
            };
            (h, On::Over, way)
        }
        FieldKind::PinName => {
            let mut h = sample("102");
            a_box(&mut h);
            let way = Way {
                open: Box::new(|_, _| {}),
                name: |_| Some("Name of pin"),
                good: ["L1", "L2"],
                refused: None,
            };
            (h, On::Over, way)
        }
        FieldKind::PinGives => {
            let mut h = sample("102");
            a_box(&mut h);
            let way = Way {
                open: Box::new(|_, _| {}),
                name: |_| Some("Output voltage of pin"),
                good: ["24 V DC", "12 V DC"],
                // The sheet keeps a voltage the pin cannot give, its reason on the form's line.
                refused: None,
            };
            (h, On::Over, way)
        }
        FieldKind::PinPlace => {
            let mut h = sample("102");
            a_box(&mut h);
            let open = move |h: &mut Window, _: bool| {
                let editor = h.state().shell().symbol_editor();
                if editor.is_none_or(|e| e.device_box().is_none()) {
                    run(h, "parts.draw", json!({"what": "box"}));
                    run(h, "part.box_size", json!({"width": 40, "height": 20}));
                }
            };
            let way = Way {
                open: Box::new(open),
                name: |_| Some("Distance from the corner"),
                good: ["16 mm", "20 mm"],
                // Refused as a number of a drawing is: by the drawing, which keeps the pin where it stands.
                refused: None,
            };
            (h, On::Over, way)
        }
        FieldKind::DrawingText
        | FieldKind::DrawingLines
        | FieldKind::DrawingNumber
        | FieldKind::DrawnText => {
            let mut h = sample("102");
            a_drawing(&mut h);
            let items = match kind {
                FieldKind::DrawingLines => json!(["graphic:1"]),
                FieldKind::DrawingNumber => json!(["graphic:0"]),
                _ => json!([]),
            };
            let open = move |h: &mut Window, _: bool| {
                run(h, "symbol.select", json!({ "items": items }));
                if kind == FieldKind::DrawnText {
                    run(h, "symbol.tool", json!({"tool": "text"}));
                    let at = h.ctx.content_rect().center();
                    click(h, at);
                }
            };
            let (name, good): (fn(bool) -> _, _) = match kind {
                FieldKind::DrawingText => (|_| Some("Name of"), ["Window", "Door"]),
                FieldKind::DrawingLines => (|_| Some("Text of"), ["LEFT", "RIGHT"]),
                FieldKind::DrawingNumber => (|_| Some("Width (mm) of"), ["12", "16"]),
                _ => (none, ["START", "STOP"]),
            };
            let way = Way {
                open: Box::new(open),
                name,
                good,
                refused: (kind == FieldKind::DrawingNumber).then_some("1,500"),
            };
            (h, On::Over, way)
        }
        FieldKind::TemplateName => {
            let mut h = sample("102");
            let template = path(&tmp.sample("template.ew"));
            run(&mut h, "templates.add", json!({ "dir": template }));
            let open = move |h: &mut Window, _: bool| {
                run(h, "templates.open", json!({}));
                run(h, "templates.rename", json!({"index": 1}));
            };
            let way = Way {
                open: Box::new(open),
                name: none,
                good: ["Panels", "Cabinets"],
                refused: Some(" "),
            };
            (h, On::Over, way)
        }
        FieldKind::StyleHeight => {
            let h = sample("102");
            let way = Way {
                open: Box::new(move |h, _| run(h, "text_styles.open", json!({"style": "marker"}))),
                name: |_| Some("Height: "),
                good: ["4.5", "7.5"],
                refused: Some("tall"),
            };
            (h, On::Over, way)
        }
        FieldKind::MarkerField => {
            let h = sample("101");
            let way = Way {
                open: Box::new(move |h, _| arm(h, "marker", "tool.marker")),
                name: |_| Some("Cross-section"),
                good: ["2.5", "4"],
                refused: None,
            };
            (h, On::Page, way)
        }
        FieldKind::BoxField => {
            let h = sample("101");
            let way = Way {
                open: Box::new(move |h, _| arm(h, "structure_box", "tool.structure_box")),
                name: |_| Some("Caption"),
                good: ["Pump 1", "Pump 2"],
                refused: None,
            };
            (h, On::Page, way)
        }
        FieldKind::DrawSize => {
            let h = settled(crate::layout_setup_window::with_a_duct_without_a_size(tmp));
            let way = Way {
                open: Box::new(move |h, _| arm(h, "duct_draw", "tool.duct_draw")),
                name: |_| Some("Width (mm)"),
                good: ["40", "80"],
                refused: Some("wide"),
            };
            (h, On::Page, way)
        }
        FieldKind::LinkName => {
            let h = sample("101");
            let way = Way {
                open: Box::new(move |h, _| arm(h, "ip", "tool.ip")),
                name: |_| Some("Interruption point name"),
                good: ["W1", "W2"],
                refused: None,
            };
            (h, On::Page, way)
        }
        FieldKind::Positions => {
            let h = sample("201");
            let open = move |h: &mut Window, _: bool| {
                if h.state().shell().positions_card().is_none() {
                    run(h, "place.pick", json!({"part": "EW-GEN-VTM-2", "template": 0}));
                }
            };
            let way = Way {
                open: Box::new(open),
                name: |_| Some("Positions of the valve terminal"),
                good: ["8", "12"],
                refused: Some("30"),
            };
            (h, On::Page, way)
        }
        FieldKind::WizardText | FieldKind::WizardColour => {
            let mut shell = ShellModel::new(Mode::Gui, tmp.config_with_resources());
            let dir = path(&tmp.sample("s.ew"));
            support::done(&mut shell, "file.open", json!({ "dir": dir }));
            let mut h = settled(harness_with(shell, support::Scripted::default(), None));
            run(&mut h, "select.set", json!({"refs": ["tag:-102F1"]}));
            run(
                &mut h,
                "props.set",
                json!({"row": "device/function_text", "value": "Changed"}),
            );
            let colour = kind == FieldKind::WizardColour;
            let open = move |h: &mut Window, refuses: bool| {
                if h.state().shell().wizard().is_none() {
                    run(h, "tools.company_standard", json!({}));
                }
                if colour {
                    run(h, "wizard.set", json!({"field": "colour", "value": "custom"}));
                }
                let field = match (colour, refuses) {
                    (true, _) => "colour",
                    (false, true) => "csa_mains",
                    (false, false) => "company_name",
                };
                let step = ew_viewmodel::wizard::Step::ALL
                    .into_iter()
                    .find(|s| ew_viewmodel::wizard::fields_of(*s).any(|f| f.key == field))
                    .expect("the field's step");
                run(h, "wizard.goto", json!({ "step": step.index() }));
            };
            let name: fn(bool) -> _ = match colour {
                true => |_| Some("Colour code"),
                false => |refuses| Some(if refuses { "Mains circuits" } else { "Company name" }),
            };
            let way = Way {
                open: Box::new(open),
                name,
                good: if colour { ["RD", "BU"] } else { ["Acme", "Example"] },
                refused: Some(if colour { "no such colour" } else { "many" }),
            };
            (h, On::Over, way)
        }
    }
}

/// Arms the tool `name` by `action` unless it runs.
fn arm(h: &mut Window, name: &str, action: &str) {
    if h.state().shell().tool().name() != name {
        dispatch(h, action, json!({}));
        h.run_ok();
    }
}

/// The key of the row of `kind` whose name starts with `name`.
pub(crate) fn row_key(h: &Window, kind: NavKind, name: &str) -> String {
    let rows = h.state().shell().shown_rows(kind);
    let row = rows.iter().find(|r| r.name.starts_with(name));
    row.unwrap_or_else(|| panic!("the row {name}")).key.clone()
}

/// Parts on a new box with the pins L+ and M.
pub(crate) fn a_box(h: &mut Window) {
    dispatch(h, "parts.new", json!({"start": "box"}));
    for (field, value) in [("manufacturer", "Example"), ("part_number", "BOX-1")] {
        dispatch(h, "parts.field", json!({"field": field, "value": value}));
    }
    for name in ["L+", "M"] {
        dispatch(h, "part.pin", json!({"add": true, "name": name}));
    }
    h.run_ok();
}

/// Parts on the drawing of a new symbol: a rectangle and a text.
pub(crate) fn a_drawing(h: &mut Window) {
    dispatch(h, "parts.open", json!({}));
    dispatch(h, "parts.new_symbol", json!({"discard": true}));
    dispatch(h, "symbol.select", json!({"items": "all"}));
    dispatch(h, "symbol.delete", json!({}));
    for shape in [
        json!({"tool": "rectangle", "x": 0, "y": 0, "x2": 8, "y2": 8}),
        json!({"tool": "text", "x": 0, "y": 12, "text": "P"}),
    ] {
        dispatch(h, "symbol.draw", shape);
    }
    h.run_ok();
}

fn shard_of(k: usize, of: usize) {
    for kind in shard(FieldKind::ALL.iter().copied(), k, of) {
        walk(kind);
    }
}

shard_tests!(shard_of, 13:
    a_text_typed_reaches_its_place_or_a_question_shard_1 = 0,
    a_text_typed_reaches_its_place_or_a_question_shard_2 = 1,
    a_text_typed_reaches_its_place_or_a_question_shard_3 = 2,
    a_text_typed_reaches_its_place_or_a_question_shard_4 = 3,
    a_text_typed_reaches_its_place_or_a_question_shard_5 = 4,
    a_text_typed_reaches_its_place_or_a_question_shard_6 = 5,
    a_text_typed_reaches_its_place_or_a_question_shard_7 = 6,
    a_text_typed_reaches_its_place_or_a_question_shard_8 = 7,
    a_text_typed_reaches_its_place_or_a_question_shard_9 = 8,
    a_text_typed_reaches_its_place_or_a_question_shard_10 = 9,
    a_text_typed_reaches_its_place_or_a_question_shard_11 = 10,
    a_text_typed_reaches_its_place_or_a_question_shard_12 = 11,
    a_text_typed_reaches_its_place_or_a_question_shard_13 = 12,
);
