// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fixing holes of a duct that a person moved or left out (doc 12 §10.3), in the window on a copy of the sample:
//! whatever he does to a duct with the mouse, the arrows, Delete, Draw duct or Properties, they stay while the duct is
//! cut to the same pieces, and where it is not they go with a toast that says so, with Undo.

use crate::common;

use common::{Tmp, at, done};
use ew_api::output::{RowAction, Uuid};
use ew_viewmodel::shell::{Mode, ShellModel};
use serde_json::json;

const MM: i64 = 1_000_000;

/// The sample's 902 with a hole of its Duct 1 (from u = 25 to 495 mm at v = 440 mm) moved and another left out, and with
/// `other` a second duct, 40 mm wide, along that path in millimetres.
struct Plate {
    shell: ShellModel,
    duct: Uuid,
    other: Option<Uuid>,
}

impl Plate {
    fn new(tmp: &Tmp, other: Option<[[i64; 2]; 2]>) -> Plate {
        let mut shell = tmp.sample_in(Mode::Headless, true, "902");
        let duct = ducts(&shell)[0];
        let other = other.map(|path| {
            let surface = shell.panel_tables().expect("902's tables").surface.to_string();
            let path = path.map(|p| p.map(|x| x * MM));
            let params = json!({"surface": surface, "kind": "duct", "path": path,
                                "params": {"duct": {"width": 40 * MM, "height": 60 * MM}}});
            let cmd = json!({"cmd": "layout.carrier.add", "params": params});
            done(&mut shell, "command.run", cmd);
            (ducts(&shell).into_iter().find(|d| *d != duct)).expect("the second duct")
        });
        for choice in [
            json!({"index": 0, "offset": [5 * MM, 0]}),
            json!({"index": 1, "omit": true}),
        ] {
            let mut params = choice;
            params["carrier"] = json!(duct.to_string());
            let cmd = json!({"cmd": "layout.hole_choice", "params": params});
            done(&mut shell, "command.run", cmd);
        }
        let mut plate = Plate { shell, duct, other };
        assert_eq!(plate.choices(), 2);
        plate
    }

    /// How many holes of Duct 1 its Properties show as moved or left out.
    fn choices(&mut self) -> usize {
        self.select(self.duct);
        let sheet = self.shell.property_grid().sheet().expect("Duct 1's Properties");
        (sheet.sections.iter().flat_map(|s| &s.rows))
            .filter(|r| r.key.starts_with("carrier/derived.holes[") && r.key.ends_with(']'))
            .filter(|r| r.actions.contains(&RowAction::Reset))
            .count()
    }

    /// The toasts that say that choices are reset, each with whether it offers Undo.
    fn said(&self) -> Vec<(String, bool)> {
        let notes = self.shell.notifications().visible();
        (notes.iter())
            .filter(|n| n.text.contains("moved or omitted"))
            .map(|n| (n.text.clone(), !n.label("undo").is_empty()))
            .collect()
    }

    fn select(&mut self, id: Uuid) {
        done(&mut self.shell, "select.set", json!({"ids": [id.to_string()]}));
    }

    /// The point `(u, v)` of the plate, in millimetres, on the sheet.
    fn sheet(&self, [u, v]: [i64; 2]) -> (i64, i64) {
        let t = self.shell.panel_tables().expect("902's tables");
        let p = t.to_page((i128::from(u * MM), i128::from(v * MM)));
        self.shell.canvas().unwrap().page().snapper.page_to_sheet(p)
    }

    fn drag(&mut self, from: [i64; 2], to: [i64; 2]) {
        let (from, to) = (self.sheet(from), self.sheet(to));
        done(&mut self.shell, "canvas.press", at(from, json!({})));
        done(&mut self.shell, "canvas.pointer", at(to, json!({})));
        done(&mut self.shell, "canvas.release", at(to, json!({})));
    }

    /// `id` selected and the arrow of `cursor` pressed, as the keymap sends it.
    fn arrow(&mut self, id: Uuid, cursor: &'static str) {
        self.select(id);
        let (action, params) = self.shell.shortcut_action(cursor);
        let params = if params.is_null() { json!({}) } else { params };
        done(&mut self.shell, action, params);
    }

    fn draw(&mut self, path: [[i64; 2]; 2]) {
        done(&mut self.shell, "tool.duct_draw", json!({}));
        for p in path {
            let p = self.sheet(p);
            done(&mut self.shell, "canvas.pointer", at(p, json!({})));
            common::click(&mut self.shell, p, json!({}));
        }
        done(&mut self.shell, "tool.finish", json!({}));
    }

    fn paths(&self) -> Vec<Vec<(i64, i64)>> {
        let t = self.shell.panel_tables().expect("902's tables");
        t.carriers.iter().map(|c| c.path.clone()).collect()
    }
}

/// The ducts of the page shown.
fn ducts(shell: &ShellModel) -> Vec<Uuid> {
    let t = shell.panel_tables().expect("902's tables");
    (t.carriers.iter())
        .filter(|c| c.label.english().starts_with("Duct "))
        .map(|c| c.id)
        .collect()
}

/// An upright duct over the right end of Duct 1, which it cuts short.
const ACROSS_THE_END: [[i64; 2]; 2] = [[495, 300], [495, 540]];

/// An upright duct that meets no other.
const APART: [[i64; 2]; 2] = [[250, 20], [250, 120]];

/// What a person does, the second duct there is before it, and how he does it.
type Case = (&'static str, Option<[[i64; 2]; 2]>, fn(&mut Plate));

/// A case's name, the toasts that say that choices are reset (each with whether it offers Undo) and the choices left.
type Told = (&'static str, Vec<(String, bool)>, usize);

/// Per case what the window says of the holes and how many choices are left, each on a plate of its own; a case that
/// changed no duct fails, and so does one whose Undo leaves not both choices.
fn outcomes(name: &str, cases: &[Case]) -> Vec<Told> {
    let mut out = Vec::new();
    for (i, (how, other, act)) in cases.iter().enumerate() {
        let tmp = Tmp::new(&format!("{name}-{i}"));
        let mut p = Plate::new(&tmp, *other);
        let was = p.paths();
        act(&mut p);
        assert_ne!(p.paths(), was, "{how}: a duct changed");
        let said = p.said();
        out.push((*how, said, p.choices()));
        done(&mut p.shell, "edit.undo", json!({}));
        assert_eq!(p.choices(), 2, "{how}, undone");
        p.shell.shutdown();
    }
    out
}

fn delete_the_other(p: &mut Plate) {
    p.select(p.other.expect("the other duct"));
    done(&mut p.shell, "edit.delete_selection", json!({}));
}

/// Where Duct 1 is cut to another length, its holes are reset and one toast with Undo says so: by the other duct
/// dragged away, moved by an arrow, deleted or drawn, by Duct 1 itself moved along its length under the other, and by a
/// typed length. Undo brings the choices back.
#[test]
fn holes_moved_by_hand_are_reset_with_a_word_where_the_duct_is_cut_anew() {
    let cases: [Case; 6] = [
        ("the other duct dragged away", Some(ACROSS_THE_END), |p| {
            p.drag([495, 330], [560, 330]);
        }),
        ("the other duct moved by an arrow", Some(ACROSS_THE_END), |p| {
            p.arrow(p.other.expect("the other duct"), "cursor.left");
        }),
        ("the other duct deleted", Some(ACROSS_THE_END), delete_the_other),
        ("a duct drawn across the end", None, |p| p.draw(ACROSS_THE_END)),
        (
            "the duct itself moved under the other",
            Some(ACROSS_THE_END),
            |p| {
                p.arrow(p.duct, "cursor.left");
            },
        ),
        ("a length typed in Properties", None, |p| {
            p.select(p.duct);
            let length = json!({"row": "carrier/derived.length", "value": "400"});
            done(&mut p.shell, "props.set", length);
        }),
    ];
    let mut wrong = outcomes("vm-duct-holes-reset", &cases);
    wrong.retain(|(_, said, left)| {
        !(*left == 0
            && matches!(&said[..], [(t, true)] if t.starts_with("2 moved or omitted holes on duct ")
                && t.ends_with(" are reset because the positions of the fixing holes have changed.")))
    });
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// While Duct 1 is cut to the same pieces its holes stay and nothing is said: another duct moved along itself, dragged,
/// drawn or deleted where it cuts nothing off, and Duct 1 itself dragged, or moved by an arrow.
#[test]
fn holes_moved_by_hand_stay_while_the_duct_is_cut_to_the_same_pieces() {
    let cases: [Case; 7] = [
        ("the other duct moved along itself", Some(ACROSS_THE_END), |p| {
            p.arrow(p.other.expect("the other duct"), "cursor.up");
        }),
        ("the other duct dragged along itself", Some(ACROSS_THE_END), |p| {
            p.drag([495, 330], [495, 350]);
        }),
        ("a duct apart deleted", Some(APART), delete_the_other),
        ("a duct apart drawn", None, |p| p.draw(APART)),
        ("the duct itself moved along its length", None, |p| {
            p.arrow(p.duct, "cursor.left");
        }),
        ("the duct itself dragged", None, |p| {
            p.drag([300, 440], [300, 460])
        }),
        (
            "the duct itself moved across, its end cut as before",
            Some(ACROSS_THE_END),
            |p| {
                p.arrow(p.duct, "cursor.up");
            },
        ),
    ];
    let mut wrong = outcomes("vm-duct-holes-kept", &cases);
    wrong.retain(|(_, said, left)| !(*left == 2 && said.is_empty()));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The sentence of a refused workshop value writes it with the project's decimal mark, as the fields do, whatever the
/// window's language: a point in a Dutch window over a project that writes one, a comma in an English window over a
/// project that writes a comma.
#[test]
fn a_refused_workshop_value_reads_in_the_project_s_decimal_mark() {
    let tmp = Tmp::new("duct-refusal");
    let mut shell = tmp.sample_in(Mode::Headless, true, "902");
    let cmd = json!({"cmd": "project.settings.set",
                     "params": {"member": "workshop.min_web", "value": -1_500_000}});
    done(&mut shell, "view.language", json!({"value": "nl"}));
    let said = common::failed(&mut shell, "command.run", cmd.clone());
    assert!(said.contains("-1.5 mm"), "{said}");
    done(&mut shell, "view.language", json!({"value": "en"}));
    let comma = json!({"cmd": "project.settings.set", "params": {"member": "languages",
                       "value": {"source": "en-GB", "decimal_separator": "comma"}}});
    done(&mut shell, "command.run", comma);
    let said = common::failed(&mut shell, "command.run", cmd);
    assert!(said.contains("-1,5 mm"), "{said}");
}
