// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts of a page stay where they stand while a person works on it (doc 06a §5.5), through the shell on a
//! temporary copy of the sample: a drag of a text moves no other, a text that steps aside for another symbol is said
//! in a toast and Put the text back gives it back, and an imported project holds its texts as any other.

use std::collections::BTreeMap;

use crate::common;

use common::{Tmp, at, done};
use ew_api::output::Uuid;
use ew_units::Rect;
use ew_viewmodel::command_bar::{MenuSpot, canvas_menu};
use ew_viewmodel::script;
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

const MM: i64 = 1_000_000;

/// The first cylinder of the sample's valve terminal with its sensors, and page 104 open.
const DRIVE: &str = r#"{"$schema":"ew.uiscript/1","label":"a cylinder with its sensors"}
{"action":"page.goto","params":{"folio":"201"}}
{"action":"select.set","params":{"refs":["tag:-201K1-Q3"]}}
{"action":"fluid.drive","params":{}}
{"action":"fluid.drive_set","params":{"sensors":"both","function":"Lift"}}
{"action":"preview.apply","params":{}}
{"action":"page.goto","params":{"folio":"104"}}
"#;

/// One sensor drawn on page 104 and wired through three new terminals, as a person who never saw the program did it.
const SENSOR: &str = r#"{"$schema":"ew.uiscript/1","label":"a sensor on a full page"}
{"action":"fluid.draw_sensor","params":{"sensors":["tag:-201B5"]}}
{"action":"cursor.set","params":{"x_mm":77.638,"y_mm":124.609}}
{"action":"canvas.activate","params":{}}
{"action":"ui.dismiss","params":{}}
{"action":"cursor.set","params":{"x_mm":72.419,"y_mm":116.781}}
{"action":"tool.place","params":{}}
{"action":"place.pick","params":{"designation":"9","strip":"-X1041","part":"EW-GEN-TRM-1"}}
{"action":"tool.rotate_ccw","params":{}}
{"action":"canvas.activate","params":{"alt":true}}
{"action":"ui.dismiss","params":{}}
{"action":"cursor.set","params":{"x_mm":77.638,"y_mm":148.095}}
{"action":"tool.place","params":{}}
{"action":"place.pick","params":{"designation":"10","strip":"-X1041","part":"EW-GEN-TRM-1"}}
{"action":"tool.mirror_y","params":{}}
{"action":"canvas.activate","params":{"alt":true}}
{"action":"ui.dismiss","params":{}}
{"action":"cursor.set","params":{"x_mm":88.076,"y_mm":119.39}}
{"action":"tool.place","params":{}}
{"action":"place.pick","params":{"designation":"11","strip":"-X1041","part":"EW-GEN-TRM-1"}}
{"action":"canvas.activate","params":{"alt":true}}
{"action":"ui.dismiss","params":{}}
{"action":"tool.wire","params":{}}
{"action":"cursor.set","params":{"pin":"-X1041:9/b"}}
{"action":"canvas.activate","params":{}}
{"action":"cursor.set","params":{"pin":"-201B5:BN"}}
{"action":"canvas.activate","params":{}}
{"action":"cursor.set","params":{"pin":"-X1041:9/a"}}
{"action":"canvas.activate","params":{}}
{"action":"cursor.set","params":{"x_mm":69.808,"y_mm":108.952}}
{"action":"canvas.activate","params":{}}
{"action":"cursor.set","params":{"pin":"-201B5:BU"}}
{"action":"canvas.activate","params":{}}
{"action":"cursor.set","params":{"pin":"-X1041:11/b"}}
{"action":"canvas.activate","params":{}}
{"action":"cursor.set","params":{"pin":"-X1041:11/a"}}
{"action":"canvas.activate","params":{}}
{"action":"cursor.set","params":{"x_mm":88.076,"y_mm":88.076}}
{"action":"canvas.activate","params":{}}
{"action":"ui.dismiss","params":{}}
"#;

type Boxes = BTreeMap<(Uuid, u16), Rect>;

/// Every symbol's text of the page shown, where it prints.
fn texts(shell: &ShellModel) -> Boxes {
    let page = shell.canvas().expect("a page").page();
    page.texts.iter().map(|t| ((t.rep, t.slot), t.rect)).collect()
}

fn moved(before: &Boxes, after: &Boxes) -> Vec<(Uuid, u16)> {
    (before.iter())
        .filter(|(id, r)| after.get(id) != Some(r))
        .map(|(id, _)| *id)
        .collect()
}

/// The interruption point `name` of the page shown.
fn point(shell: &ShellModel, name: &str) -> Uuid {
    let page = shell.canvas().expect("a page").page();
    (page.tables.reps.iter())
        .find(|r| r.ip.as_ref().is_some_and(|ip| ip.name == name))
        .expect("the interruption point")
        .id
}

/// Drags from the page point `from` by `by` with the pointer.
fn drag(shell: &mut ShellModel, from: (i64, i64), by: (i64, i64)) {
    let grab = shell.canvas().expect("a page").page().snapper.page_to_sheet(from);
    let to = (grab.0 + by.0, grab.1 + by.1);
    done(shell, "canvas.press", at(grab, json!({})));
    done(shell, "canvas.pointer", at(to, json!({})));
    done(shell, "canvas.release", at(to, json!({})));
}

fn middle(r: Rect) -> (i64, i64) {
    ((r.min().x.0 + r.max().x.0) / 2, (r.min().y.0 + r.max().y.0) / 2)
}

/// The toast about texts that stepped aside, where one shows.
fn said(shell: &ShellModel) -> Option<String> {
    (shell.notifications().visible().iter())
        .map(|n| n.text.clone())
        .find(|t| t.starts_with("Moved the texts of"))
}

/// Runs `script` in `shell`, every step done.
fn play(shell: &mut ShellModel, script: &str) {
    for step in script::parse(script).expect("the script parses") {
        done(shell, &step.action, step.params.clone());
    }
}

/// The symbol of the page shown whose device reads `tag`.
fn symbol(shell: &mut ShellModel, tag: &str) -> Uuid {
    done(shell, "select.set", json!({"refs": [format!("tag:{tag}")]}));
    let id = shell.selection().primary.expect("the symbol").0;
    done(shell, "select.set", json!({"ids": []}));
    let page = shell.canvas().expect("a page").page();
    (page.tables.reps.iter())
        .find(|r| r.device == Some(id) || r.id == id)
        .expect("on the page")
        .id
}

/// The case that asked for it: a sensor set down on a full page and wired through three new terminals moves no text that
/// stood there, step by step (rule 2), its own four included once it stands. The tag of the contact beside it stays too,
/// though the sensor covers it: the one place left for it is the cable's tag's (rule 5). Then each text of the sensor is
/// dragged up: it alone moves (rule 7).
#[test]
fn a_sensor_wired_on_a_full_page_moves_no_text() {
    let tmp = Tmp::new("kept-texts-sensor");
    let mut shell = tmp.sample_in(Mode::Headless, true, "201");
    play(&mut shell, DRIVE);
    let mut after = texts(&shell);
    for step in script::parse(SENSOR).expect("the script parses") {
        done(&mut shell, &step.action, step.params.clone());
        let now = texts(&shell);
        assert_eq!(moved(&after, &now), [], "{} {}", step.action, step.params);
        after = now;
    }
    let sensor = symbol(&mut shell, "-201B5");
    let page = shell.canvas().expect("a page").page().clone();
    let pin = |label: &str| {
        let cp = page.tables.cps.iter().find(|c| c.label.ends_with(label));
        cp.expect("the pin").clone()
    };
    let tag = after[&(pin("-104B1:13").rep, 0)];
    let (top, bottom) = (pin("-201B5:BN").at, pin("-201B5:BK").at);
    let (x, y) = (top.0, (top.1 + bottom.1) / 2);
    assert!(tag.min().x.0 < x && x < tag.max().x.0 && tag.min().y.0 < y && y < tag.max().y.0);
    let pins = |t: &(Uuid, u16)| (page.texts.iter()).any(|x| (x.rep, x.slot) == *t && x.pin);
    let own: Vec<_> = after
        .iter()
        .filter(|(id, _)| id.0 == sensor && !pins(id))
        .collect();
    let mut dragged = 0;
    for (id, rect) in own {
        let rev = shell.revision();
        drag(&mut shell, middle(*rect), (0, -25 * MM));
        let now = texts(&shell);
        // (A text under a wire's handle is not the one the pointer takes.)
        if now[id] != *rect {
            dragged += 1;
            assert_eq!(moved(&after, &now), [*id]);
        }
        if shell.revision() != rev {
            done(&mut shell, "edit.undo", json!({}));
        }
        assert_eq!(texts(&shell), after);
        done(&mut shell, "select.set", json!({"ids": []}));
    }
    assert!(dragged > 2, "{dragged}");
    shell.shutdown();
}

/// Rules 5, 7 and 9: a symbol moved up to another pushes that one's text to a free place, which a toast says; Put the
/// text back is offered for it, since the program keeps that place, and gives it back to the program.
#[test]
fn a_text_that_steps_aside_is_said_and_can_be_put_back() {
    let tmp = Tmp::new("kept-texts-said");
    let mut shell = tmp.sample_in(Mode::Headless, true, "101");
    let (moving, beside) = (point(&shell, "24V"), point(&shell, "0V"));
    let kept = |shell: &ShellModel| {
        (shell.canvas().expect("a page").page().texts.iter())
            .filter(|t| t.rep == beside && t.kept)
            .count()
    };
    let nudge = |rep: Uuid, steps: [i64; 2]| json!({"cmd": "rep.move", "params": {"reps": [rep.to_string()], "steps": steps}});
    // The other way round the texts are the edit's own: nothing is said.
    done(&mut shell, "command.run", nudge(beside, [0, 2]));
    assert_eq!(said(&shell), None);
    done(&mut shell, "edit.undo", json!({}));
    done(&mut shell, "command.run", nudge(moving, [0, -2]));
    assert_eq!(
        said(&shell).as_deref(),
        Some(
            "Moved the texts of interruption point 0V to a free place: something now stands where they stood."
        )
    );
    assert!(kept(&shell) > 0);
    done(&mut shell, "select.set", json!({"ids": [beside.to_string()]}));
    let page = shell.canvas().expect("a page").page().clone();
    let text = page
        .texts
        .iter()
        .find(|t| t.rep == beside && t.kept)
        .expect("a kept text");
    done(
        &mut shell,
        "canvas.pointer",
        at(page.snapper.page_to_sheet(middle(text.rect)), json!({})),
    );
    let back = (canvas_menu(&shell, MenuSpot::Object, None).into_iter())
        .find(|i| i.id == "rep.reset_texts")
        .expect("Put the text back");
    assert!(back.enabled, "{:?}", back.reason);
    done(&mut shell, "rep.reset_texts", json!({}));
    assert_eq!(kept(&shell), 0);
    shell.shutdown();
}
