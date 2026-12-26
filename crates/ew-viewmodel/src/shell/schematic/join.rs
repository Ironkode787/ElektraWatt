// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Joining an existing device from the window (FR-DEV-038, FR-DEV-005, FR-UI-017).
//!
//! **One command.** A join is always `device.place`: with `existing_function` while the device has an unplaced
//! function of the symbol's FnDef (a part's template slot), else with `join_device {device, role: aux}`. The Place
//! tool's [`PlaceTarget::Join`] carries the device and its unplaced slots; the host refreshes them after every commit,
//! so the target stays sticky: the next placement fills the next slot, then makes new auxiliary functions.
//!
//! **Before placing.** J (`place.join`) opens the chooser list of doc 16a §6.22 while the armed symbol's FnDef
//! can be an auxiliary function: "New device" first, then [`ew_api::Session::join_candidates`]' rows (the slots,
//! "slot 13-14", then every other device but a terminal, a strip or a cable). Enter (`chooser.choose`) arms the row's
//! target, the ghost label reads `join -K1`; "New device" restores the target before the join. A part's entry armed
//! onto a device without a free function of it adds the part to that device (`from_part` with `device`).
//!
//! **After placing (D3).** J (and Join device… in the page's right-click menu) with the Select tool and one placed
//! symbol selected opens the chooser of the devices it can join, its own left out; Enter is `rep.join_device`.
//! **From a part.** A part's function that a device of the part has unplaced arms the join of that device
//! (`template_slots`; with a variant chosen, a device of that variant); "New device" is the part's new device, which
//! also comes back once the device has no more of that function.
//!
//! **The text interface.** `place.pick device=<tag>` arms the join; `function=<tag>:<slot>` or
//! `function=<tag>` arms `existing_function` (a tag with one unplaced function of the armed FnDef resolves to it,
//! several are refused with their slots listed). A tag is read by the reference grammar (`Session::resolve_reference`: a
//! bare tag, `tag:`, `id:`); a UUID still works.

use std::sync::Arc;

use ew_api::commands::JoinDevice;
use ew_api::output::{Id, PlaceCatalogue, Uuid};
use serde_json::{Map, Value};

use ew_api::JoinWay;

use super::State;
use crate::key;
use crate::shell::whole::Area;
use crate::shell::{Outcome, failed};
use crate::strings;
use crate::tools::{
    Chooser, ChooserRow, ChooserValue, FreeFunction, FreeFunctions, PartChoice, PlaceTarget, PlaceTool,
    ToolOutput,
};

/// What `place.pick` arms for a join.
pub(in crate::shell::schematic) struct JoinPick {
    /// The device's ID text.
    pub device: String,
    /// Its tag as printed.
    pub tag: String,
    /// Its unplaced functions of the symbol's FnDef, in slot order.
    pub slots: Vec<String>,
}

impl Area<State> {
    /// The Join chooser, while open.
    pub fn chooser(&self) -> Option<&Chooser> {
        self.tools.chooser.as_ref()
    }

    /// The canvas object of the chooser's active row, which shows the hover outline while the row is active (doc 16a
    /// §6.22, §7.1): the row's device's first representation on the focused page (in the page table's order); none
    /// for "New device" or a device not drawn on this page.
    pub fn chooser_object(&self) -> Option<ew_dl::EntityRef> {
        let device = match &self.chooser()?.current()?.value {
            ChooserValue::Join { device, .. } => Uuid::parse_str(device).ok()?,
            ChooserValue::JoinRep { device, .. } => *device,
            _ => return None,
        };
        let page = self.canvas()?.page();
        page.tables
            .reps
            .iter()
            .find(|r| r.device == Some(device))
            .map(|r| ew_dl::EntityRef(r.id))
    }

    /// The active Place tool, if any.
    fn place_tool(&mut self) -> Option<&mut PlaceTool> {
        self.tools
            .tool
            .as_any_mut()
            .and_then(|a| a.downcast_mut::<PlaceTool>())
    }

    /// Whether the active Place tool offers the Join chooser (its symbol's FnDef can be an auxiliary function).
    pub(crate) fn place_joinable(&self) -> bool {
        self.tools.tool.name() == "place" && self.tool_ghost().is_some_and(|g| g.joinable())
    }

    /// The placed symbol J offers to join another device (J on a placed contact was refused as "not a
    /// contact"): with the Select tool active, the one representation selected on the page shown, which draws one
    /// function of a device; with that device and the function's FnDef.
    pub(crate) fn join_rep(&self) -> Option<(Uuid, Uuid, Uuid)> {
        if self.tools.tool.name() != "select" {
            return None;
        }
        let page = self.canvas()?.page();
        let mut reps = page
            .tables
            .reps
            .iter()
            .filter(|r| self.tools.selection.items.contains(&ew_dl::EntityRef(r.id)));
        let (Some(rep), None) = (reps.next(), reps.next()) else {
            return None;
        };
        let device = rep.device?;
        let [function] = rep.functions.as_slice() else {
            return None;
        };
        let q = self.project.as_ref()?.session.query();
        let fndef = q
            .functions()
            .get(function.to_string().parse().ok()?)?
            .def
            .as_uuid();
        Some((rep.id, device, fndef))
    }

    /// The device a join names: a device's UUID, or a reference (a bare tag such as `-101K1`,
    /// `tag:`, `id:`) that resolves to a device.
    pub(in crate::shell) fn join_device_ref(&self, text: &str) -> Result<Uuid, String> {
        let Some(project) = &self.project else {
            return Err(strings::text(key!("reason-no-project")).to_owned());
        };
        let id = match text.trim().parse::<Uuid>() {
            Ok(id) => id,
            Err(_) => project
                .session
                .resolve_reference(text.trim())
                .map_err(|why| crate::shell::tools::rejected_words(&why))?,
        };
        if project.session.device_tag(id).is_none() {
            return Err(strings::format(key!("error-join-not-device"), &[text]));
        }
        Ok(id)
    }

    /// The FnDef copy the catalogue's symbol row `i` draws; a starter symbol the project lacks is not embedded here: the
    /// placement carries it, so `place.pick device=` is one undo step.
    fn row_fndef(
        &mut self,
        cat: &PlaceCatalogue,
        i: usize,
    ) -> Result<(Arc<PlaceCatalogue>, usize, Uuid), Outcome> {
        let (row, _) = self.starter_row(&cat.symbols[i].key)?;
        let shape = self
            .row_shape(&row)
            .ok_or(Outcome::refused(key!("reason-unknown-symbol")))?;
        let cat = self
            .catalogue()
            .ok_or(Outcome::refused(key!("reason-no-catalogue")))?;
        Ok((cat, i, shape.fndef))
    }

    /// `place.pick device=<tag>`: the join target on the device for symbol row `i`. A device with no unplaced
    /// function of the symbol's FnDef takes it as a new auxiliary function: a contact, or a symbol of another kind that
    /// draws the device once more, which a terminal, a strip or a cable never takes.
    pub(super) fn pick_join_device(
        &mut self,
        cat: &PlaceCatalogue,
        i: usize,
        device: &str,
    ) -> Result<(Arc<PlaceCatalogue>, usize, JoinPick), Outcome> {
        let id = self
            .join_device_ref(device)
            .map_err(|reason| failed(key!("error-join-device"), &[device, &reason]))?;
        let (cat, i, fndef) = self.row_fndef(cat, i)?;
        let project = crate::shell::gated(&self.project)?;
        let slots: Vec<String> = project
            .session
            .unplaced_slots(id, fndef)
            .into_iter()
            .map(|(f, _)| f.to_string())
            .collect();
        if slots.is_empty() && !project.session.auxiliary_fndef(fndef) {
            return Err(Outcome::refused(key!("reason-join-not-auxiliary")));
        }
        // A symbol of another kind than a contact joins any device but a terminal or a strip.
        let q = project.session.query();
        let terminal = id
            .to_string()
            .parse()
            .ok()
            .and_then(|d| q.devices().get(d))
            .is_some_and(|d| {
                d.aspects.terminal.is_some() || d.aspects.strip.is_some() || d.aspects.cable.is_some()
            });
        if slots.is_empty() && terminal {
            return Err(Outcome::refused(key!("reason-join-terminal")));
        }
        let tag = project.session.device_tag(id).unwrap_or_default();
        Ok((
            cat,
            i,
            JoinPick {
                device: id.to_string(),
                tag,
                slots,
            },
        ))
    }

    /// `place.pick function=<tag>[:<slot>]`: the unplaced function of the symbol's FnDef that the text names. The
    /// whole text is read as a device first (a terminal's tag holds a `:`), else the part after the last `:` is the
    /// slot (the function's CP designations joined by `-`, `13-14`).
    pub(super) fn pick_function_tag(
        &mut self,
        cat: &PlaceCatalogue,
        i: usize,
        text: &str,
    ) -> Result<(Arc<PlaceCatalogue>, usize, String), Outcome> {
        let (device, slot) = match self.join_device_ref(text) {
            Ok(id) => (id, None),
            Err(whole) => match text.rsplit_once(':') {
                Some((tag, slot)) if !tag.is_empty() && !slot.is_empty() => match self.join_device_ref(tag) {
                    Ok(id) => (id, Some(slot.trim().to_owned())),
                    Err(_) => return Err(failed(key!("error-join-device"), &[text, &whole])),
                },
                _ => return Err(failed(key!("error-join-device"), &[text, &whole])),
            },
        };
        let (cat, i, fndef) = self.row_fndef(cat, i)?;
        let project = crate::shell::gated(&self.project)?;
        let tag = project.session.device_tag(device).unwrap_or_default();
        let slots = project.session.unplaced_slots(device, fndef);
        let function_key = cat.symbols[i].fndef_key.clone();
        let listed = || {
            slots
                .iter()
                .map(|(_, s)| format!("{tag}:{s}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let function = match (slot, slots.as_slice()) {
            (Some(slot), _) => match slots.iter().find(|(_, s)| *s == slot) {
                Some((f, _)) => *f,
                None => {
                    let list = if slots.is_empty() {
                        strings::text(key!("error-join-none")).to_owned()
                    } else {
                        listed()
                    };
                    return Err(failed(
                        key!("error-join-unknown-slot"),
                        &[&tag, &slot, &function_key, &list],
                    ));
                }
            },
            (None, []) => return Err(failed(key!("error-join-no-slot"), &[&tag, &function_key])),
            (None, [(f, _)]) => *f,
            (None, many) => {
                return Err(failed(
                    key!("error-join-slots"),
                    &[&tag, &many.len().to_string(), &function_key, &listed()],
                ));
            }
        };
        Ok((cat, i, function.to_string()))
    }

    // -----------------------------------------------------------------------------------------------------------
    // The Join chooser (D2)

    /// `place.join` (J): opens the Join chooser of the active Place tool: "New device", then the devices the symbol
    /// can join. The active row is the current target's.
    pub(crate) fn act_place_join(&mut self) -> Outcome {
        if let Some((rep, own, fndef)) = self.join_rep() {
            return self.open_rep_join(rep, own, fndef);
        }
        if !self.place_joinable() {
            return Outcome::refused(key!("reason-join-not-auxiliary"));
        }
        let Some((fndef, current)) = self.place_tool().map(|p| {
            let current = match p.target() {
                PlaceTarget::Join { device, slots, .. } => Some((device.clone(), slots.first().cloned())),
                _ => None,
            };
            (p.shape().fndef, current)
        }) else {
            return Outcome::refused(key!("reason-join-not-auxiliary"));
        };
        let project = or_return!(crate::shell::gated(&self.project));
        let candidates = project.session.join_candidates(fndef);
        let mut rows = vec![ChooserRow {
            name: strings::text(key!("chooser-new-device")).to_owned(),
            kind: String::new(),
            value: ChooserValue::NewDevice,
        }];
        rows.extend(candidates.rows.into_iter().map(|c| ChooserRow {
            name: c.tag.clone(),
            kind: if c.function.is_some() {
                strings::format(key!("chooser-kind-slot"), &[&c.slot])
            } else {
                self.device_row_what(c.device)
            },
            value: ChooserValue::Join {
                device: c.device.to_string(),
                tag: c.tag,
                function: c.function.map(|f| f.to_string()),
            },
        }));
        // The current target's row: its slot's row, else the device's first row.
        let row = current
            .and_then(|(device, slot)| {
                let on = |r: &ChooserRow, want: Option<&String>| {
                    matches!(&r.value, ChooserValue::Join { device: d, function, .. }
                        if *d == device && (want.is_none() || function.as_ref() == want))
                };
                rows.iter()
                    .position(|r| on(r, slot.as_ref()))
                    .or_else(|| rows.iter().position(|r| on(r, None)))
            })
            .unwrap_or(0);
        self.palette = None;
        self.tools.picker = None;
        self.tools.chooser = Some(Chooser::new(
            strings::text(key!("chooser-join-question")).to_owned(),
            rows,
            row,
        ));
        Outcome::Done
    }

    /// The devices the placed symbol `rep` (of device `own`, drawing a function of FnDef `fndef`) can join, one row per
    /// device (its first slot, else auxiliary), its own device left out: the rows of [`Self::open_rep_join`]'s chooser,
    /// and whether the canvas menu offers Join device….
    pub(in crate::shell) fn rep_join_rows(&self, rep: Uuid, own: Uuid, fndef: Uuid) -> Vec<ChooserRow> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        // A terminal joins another terminal of its strip as that one's next level (doc 08 §6.3): the strip's free
        // terminals (none that is a block of levels already), the nearest on the strip first, the one before it on a tie
        // (the second of a pair joins the first).
        let q = project.session.query();
        if let Some((strip, seq)) = own
            .to_string()
            .parse()
            .ok()
            .and_then(|id| q.devices().get(id))
            .and_then(|d| d.aspects.terminal.as_ref())
            .map(|t| (t.strip, t.seq))
        {
            let mut terminals: Vec<(u32, u32, Uuid)> = q
                .idx()
                .terminals_of_strip(strip)
                .filter_map(|t| {
                    let d = q.devices().get(t)?;
                    let term = d.aspects.terminal.as_ref()?;
                    (term.levels.len() < 2).then(|| (term.seq.abs_diff(seq), term.seq, t.as_uuid()))
                })
                .filter(|(.., t)| *t != own)
                .collect();
            terminals.sort_unstable();
            return terminals
                .into_iter()
                .map(|(.., t)| ChooserRow {
                    name: project.session.device_tag(t).unwrap_or_default(),
                    kind: strings::text(key!("chooser-kind-level")).to_owned(),
                    value: ChooserValue::JoinRep { rep, device: t },
                })
                .collect();
        }
        let mut rows: Vec<ChooserRow> = Vec::new();
        for c in project.session.join_candidates(fndef).rows {
            let device = c.device;
            let listed = rows
                .iter()
                .any(|r| matches!(&r.value, ChooserValue::JoinRep { device: d, .. } if *d == device));
            if c.device == own || listed {
                continue;
            }
            rows.push(ChooserRow {
                name: c.tag,
                kind: if c.function.is_some() {
                    strings::format(key!("chooser-kind-slot"), &[&c.slot])
                } else {
                    self.device_row_what(c.device)
                },
                value: ChooserValue::JoinRep { rep, device },
            });
        }
        rows
    }

    /// J with one placed symbol selected: the Join chooser of the devices it can join ([`Self::rep_join_rows`]);
    /// Enter joins it with `rep.join_device`, its wires kept.
    fn open_rep_join(&mut self, rep: Uuid, own: Uuid, fndef: Uuid) -> Outcome {
        if self.project.is_none() {
            return Outcome::refused(key!("reason-no-project"));
        }
        let rows = self.rep_join_rows(rep, own, fndef);
        if rows.is_empty() {
            return Outcome::refused(key!("reason-join-no-device"));
        }
        self.palette = None;
        self.tools.picker = None;
        let mut chooser = Chooser::new(
            strings::text(key!("chooser-rep-join-question")).to_owned(),
            rows,
            0,
        );
        chooser.note = self.join_note_words(rep).map(strings::Kept::said);
        self.tools.chooser = Some(chooser);
        Outcome::Done
    }

    /// What device `device` is, beside its tag in a chooser's row: its main symbol's name in the window's language
    /// ("Switch, 3 poles, manual actuator"); empty for a device not drawn.
    pub(in crate::shell) fn device_row_what(&self, device: Uuid) -> String {
        (self.project.as_ref())
            .and_then(|p| p.session.device_what(device))
            .map(|n| crate::shell::symbol_document::name_words(&n))
            .unwrap_or_default()
    }

    /// What goes along when the placed symbol `rep` joins another device, said in the Join chooser before it runs
    /// (doc 06 §3.3): "-S2 and its part AUX-N become part of the device you choose.", "Only this NO contact moves. -K2
    /// goes with its part LC1D09.", "-S2 becomes part of the device you choose.".
    fn join_note_words(&self, rep: Uuid) -> Option<String> {
        let note = self.project.as_ref()?.session.join_note(rep)?;
        let parts = strings::and_list(&note.parts);
        Some(match note.way {
            JoinWay::Whole if note.parts.len() > 1 => {
                strings::format(key!("chooser-note-whole-many"), &[&note.tag, &parts])
            }
            JoinWay::Whole => strings::format(key!("chooser-note-whole"), &[&note.tag, &parts]),
            JoinWay::Spare => strings::format(
                if note.parts.len() > 1 {
                    key!("chooser-note-spare-many")
                } else {
                    key!("chooser-note-spare")
                },
                &[
                    &strings::in_sentence(&strings::render(&note.kind)),
                    &note.tag,
                    &parts,
                ],
            ),
            JoinWay::Function => strings::format(key!("chooser-note-function"), &[&note.tag]),
        })
    }

    /// `chooser.row {step | to}`: Up and Down (`step` −1, 1, wrapping), Home (`to` 0), End (`to` −1).
    pub(crate) fn act_chooser_row(&mut self, p: &Map<String, Value>) -> Outcome {
        let step = p.get("step").and_then(Value::as_i64);
        let to = p.get("to").and_then(Value::as_i64);
        if step.is_none() && to.is_none() {
            return failed(key!("error-missing-param"), &["step"]);
        }
        let Some(c) = &mut self.tools.chooser else {
            return Outcome::refused(key!("reason-no-chooser"));
        };
        c.move_row(step, to);
        Outcome::Done
    }

    /// `chooser.type {text}`: type-ahead on the rows' names (doc 16a §6.22).
    pub(crate) fn act_chooser_type(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = match crate::shell::string_param(p, "text") {
            Ok(Some(t)) => t.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["text"]),
            Err(e) => return e,
        };
        let Some(c) = &mut self.tools.chooser else {
            return Outcome::refused(key!("reason-no-chooser"));
        };
        c.type_ahead(&text);
        Outcome::Done
    }

    /// `chooser.choose {row?}`: picks the active row (or row `row`) and closes the chooser. A device row arms the join
    /// (D2): the ghost label reads `join -K1`; "New device" restores the target before the join.
    pub(crate) fn act_chooser_choose(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(c) = &self.tools.chooser else {
            return Outcome::refused(key!("reason-no-chooser"));
        };
        let index = match p.get("row") {
            None => c.row,
            Some(v) => match v.as_u64().and_then(|i| usize::try_from(i).ok()) {
                Some(i) if i < c.rows.len() => i,
                _ => return failed(key!("error-bad-param"), &["row"]),
            },
        };
        let Some(row) = c.rows.get(index).cloned() else {
            return Outcome::refused(key!("reason-no-chooser"));
        };
        self.tools.chooser = None;
        let out = match row.value {
            ChooserValue::JoinRep { rep, device } => {
                let join = JoinDevice {
                    rep: Id::from_uuid(rep),
                    device: Id::from_uuid(device),
                };
                let (outcome, notices) = self.run_logged_or_commit(&join, None);
                if outcome == Outcome::Done
                    && let Some(toast) = self.joined_toast(rep, &notices)
                {
                    self.notify(toast, true);
                }
                return outcome;
            }
            ChooserValue::AddPart { device } => return self.add_open_part_to(&device),
            ChooserValue::NewDevice => self.with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<PlaceTool>())
                    .map(|p| p.unjoin(cx))
            }),
            ChooserValue::Join {
                device,
                tag,
                function,
            } => {
                let fndef = self.place_tool().map(|p| p.shape().fndef);
                let mut slots: Vec<String> = match (fndef, device.parse::<Uuid>(), &self.project) {
                    (Some(fndef), Ok(id), Some(project)) => project
                        .session
                        .unplaced_slots(id, fndef)
                        .into_iter()
                        .map(|(f, _)| f.to_string())
                        .collect(),
                    _ => Vec::new(),
                };
                // The chosen slot is filled first.
                if let Some(f) = function
                    && let Some(at) = slots.iter().position(|s| *s == f)
                {
                    let f = slots.remove(at);
                    slots.insert(0, f);
                }
                let target = PlaceTarget::Join { device, tag, slots };
                self.with_tool(|t, cx| {
                    t.as_any_mut()
                        .and_then(|a| a.downcast_mut::<PlaceTool>())
                        .map(|p| p.join(target, cx))
                })
            }
        };
        if let Some(Some(ToolOutput::Transient(o))) = out {
            self.tools.overlay = o;
        }
        self.tools.preview = None;
        self.announce_place();
        Outcome::Done
    }

    /// The unplaced template functions of the project's devices, by (part copy, template entry), in natural tag order:
    /// a placement of that entry of that part fills the first its choice takes ([`PartChoice::fills`]). A contact of
    /// -102K1's part picked in the device browser fills -102K1's free contact instead of making a second relay.
    pub(super) fn template_slots(&self) -> FreeFunctions {
        let mut out = FreeFunctions::new();
        let Some(project) = &self.project else {
            return out;
        };
        let session = &project.session;
        let q = session.query();
        let idx = q.idx();
        for (id, f) in q.functions().iter() {
            let (Some(device), Some(entry)) = (f.device, f.template_entry) else {
                continue;
            };
            if idx.reps_of_function(id).next().is_some() {
                continue;
            }
            // The part use the function follows: its added part's, else the device's own.
            let Some(part) = q.devices().get(device).and_then(|d| {
                (d.parts.iter())
                    .find(|u| f.added.is_some() && u.added == f.added)
                    .or_else(|| d.own_part())
            }) else {
                continue;
            };
            let (device, function) = (device.as_uuid(), id.as_uuid());
            // A slot as `device.place`'s `existing_function` takes it: a normal function (no black box).
            if !session
                .unplaced_slots(device, f.def.as_uuid())
                .iter()
                .any(|(s, _)| *s == function)
            {
                continue;
            }
            out.entry((part.part.copy.as_uuid(), entry))
                .or_default()
                .push(FreeFunction {
                    device: device.to_string(),
                    tag: session.device_tag(device).unwrap_or_default(),
                    function: function.to_string(),
                    variant: part.part.variant.as_ref().map(ToString::to_string),
                });
        }
        for free in out.values_mut() {
            free.sort_by(|a, b| {
                crate::shell::natural::natural_cmp(&a.tag, &b.tag).then_with(|| a.device.cmp(&b.device))
            });
        }
        out
    }

    /// A join target after a commit (sticky): its slots and tag as the project has them now. The slots it had
    /// that are still unplaced keep their order (a chosen slot stays first until it is filled); new ones follow. A
    /// join a part's placement made goes back to placing a new device of the part once the part's slots are filled:
    /// the part has no more of that function.
    pub(super) fn refresh_join_target(&mut self) {
        let Some((device, fndef, before)) = self.place_tool().and_then(|p| match p.target() {
            PlaceTarget::Join { device, slots, .. } => Some((device.clone(), p.shape().fndef, slots.clone())),
            _ => None,
        }) else {
            return;
        };
        let Ok(id) = device.parse::<Uuid>() else { return };
        let Some(project) = &self.project else { return };
        let now: Vec<String> = project
            .session
            .unplaced_slots(id, fndef)
            .into_iter()
            .map(|(f, _)| f.to_string())
            .collect();
        let filled = !before.is_empty() && now.is_empty();
        let mut slots: Vec<String> = before.into_iter().filter(|f| now.contains(f)).collect();
        slots.extend(now.into_iter().filter(|f| !slots.contains(f)).collect::<Vec<_>>());
        let tag = project.session.device_tag(id);
        if filled
            && self
                .place_tool()
                .is_some_and(|p| matches!(p.base(), Some(PlaceTarget::Part { .. })))
        {
            let out = self.with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<PlaceTool>())
                    .map(|p| p.unjoin(cx))
            });
            if let Some(Some(ToolOutput::Transient(o))) = out {
                self.tools.overlay = o;
            }
            return;
        }
        if let Some(p) = self.place_tool() {
            p.set_join_state(slots, tag);
        }
    }

    /// After the armed Place tool got another variant (`place.variant`): a part's entry fills a free function of a
    /// device of the variant now chosen, else makes a new device, as if it was armed with that variant. A device the
    /// person chose to add the part to (J) stays.
    pub(super) fn rejoin_template_slot(&mut self) {
        let Some(place) = self.place_tool() else { return };
        let filling = matches!(place.target(), PlaceTarget::Join { slots, .. } if !slots.is_empty());
        let target = if filling {
            place.base()
        } else {
            Some(place.target())
        };
        let Some(PlaceTarget::Part { choice, template, .. }) = target else {
            return;
        };
        let (choice, template) = (choice.clone(), *template);
        if filling {
            let _ = self.with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<PlaceTool>())
                    .map(|p| p.unjoin(cx))
            });
        }
        self.join_template_slot(&choice, template);
    }

    /// Arms the active Place tool, just armed for the template entry `template` of the part `choice`, with the
    /// join of the device that has that entry unplaced ([`Self::template_slots`]); the part's placement stays its
    /// "New device" (J). Nothing changes when no device has it.
    pub(super) fn join_template_slot(&mut self, choice: &PartChoice, template: u16) {
        let free = self
            .template_slots()
            .remove(&(choice.copy(), template))
            .unwrap_or_default();
        let Some(FreeFunction {
            device,
            tag,
            function,
            ..
        }) = choice.fills(&free).cloned()
        else {
            return;
        };
        let fndef = self.place_tool().map(|p| p.shape().fndef);
        let mut slots: Vec<String> = match (fndef, device.parse::<Uuid>(), &self.project) {
            (Some(fndef), Ok(id), Some(project)) => project
                .session
                .unplaced_slots(id, fndef)
                .into_iter()
                .map(|(f, _)| f.to_string())
                .filter(|f| *f != function)
                .collect(),
            _ => Vec::new(),
        };
        slots.insert(0, function);
        let target = PlaceTarget::Join { device, tag, slots };
        let out = self.with_tool(|t, cx| {
            t.as_any_mut()
                .and_then(|a| a.downcast_mut::<PlaceTool>())
                .map(|p| p.join(target, cx))
        });
        if let Some(Some(ToolOutput::Transient(o))) = out {
            self.tools.overlay = o;
        }
    }
}
