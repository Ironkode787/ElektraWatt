// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A preview says what its command then does. Every command that states what will follow before it runs (the part
//! dialog's "what follows", Save of a part a project uses, Update library, Renumber wires, renumbering devices and
//! pages, a paste, the Fix of a finding, the copy of pages) is taken here as it is shown: its preview's statements as
//! data, then its command, and each statement compared with the difference between the project before and after (its
//! records, its derived lists, its checks' findings). A statement the harness cannot compare is named in the test's
//! output, never skipped in silence. Each preview is taken in its plain case, a case where nothing follows, and the
//! case of its kind most likely wrong, on the sample and on a small project made here with parts of its own.
//!
//! The previews not run here, each with why:
//!
//! - Release's plan (the archive and the tag it writes, `Session::release_plan`): a release writes a saved project, an
//!   archive and a git tag; `release.rs` and `release_gate.rs` compare them with the plan on a project of their own.
//! - Purge unused images (`Session::purge_preview`): it removes files of a saved project; `preview_history.rs` and the
//!   purge tests compare the files listed with those removed.
//! - The re-import of a QET file (`Session::plan_qet_reimport`): its rows are classed against an earlier run; the
//!   commit is the preview's own candidate (`Session::apply_reimport`), compared in `reimport.rs`.
//! - Arrange and route (`Session::route_plan`, `Session::arrange_plan`): the plan is the command's parameters
//!   (`Session::plan_params`): what it shows is what it sends.
//! - The package (`Session::package_plan`): it writes files outside the project and changes no record.
//! - Save of a part of My parts (the update plan of `Session::own_parts_save`): it writes the part's next version into
//!   My parts first; its plan is Update library's (`UpdatePlan`), run here on the project's side.
//! - Fix all's count (the findings whose fix previews): it joins the fixes run one by one here into one
//!   `check.fix_all`; its toast counts them.
//! - The PLC import's preview (`PlcDialog::PlcImport`, `plc_import_card` in the shell): its tabs class the file's fields
//!   against the last exchange (`PlcImport::plan`), three states that no difference holds, and its Apply commits the
//!   plan's command afresh; `plc_exchange.rs` merges a returned file three ways and compares the result.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use ew_api::{AnyCommand, AssignMode, PartPick, PartTarget, Session};

use ew_ids::{Id, Uuid};
use ew_schema::{Connection, Device, FnDef, FnRole, LibCopy, Placement, Representation, SymbolDef};
use serde_json::{Value, json};

use crate::common;

// -----------------------------------------------------------------------------------------------------------------
// The audit: statements compared, the ones that cannot be, and what was wrong.

/// The statements of one preview in one case: those that do not hold, and those the harness cannot compare.
struct Audit {
    what: String,
    compared: usize,
    wrong: Vec<String>,
    unchecked: Vec<String>,
    /// What the command moved on the layout ([`Seen::moved`]), for a case that expects who moves and who only grows.
    moved: Vec<(String, i128)>,
    /// The overlaps and the things past their rail's end the preview said, in English, for a case that expects them.
    faults: Vec<String>,
}

impl Audit {
    fn new(preview: &str, case: &str) -> Audit {
        Audit {
            what: format!("{preview} ({case})"),
            compared: 0,
            wrong: Vec::new(),
            unchecked: Vec::new(),
            moved: Vec::new(),
            faults: Vec::new(),
        }
    }

    /// The overlaps and the things past their rail's end among `rail` (the lines that are not the command's notices
    /// of why a rail cannot make room) are those the check finds after the command and did not before: the devices
    /// of each new finding of [`FAULT_RULES`] are named by a line, each line names the devices of one, and there is
    /// no line where the check finds nothing new. Whether the check found any.
    fn says_what_the_check_finds(&mut self, rail: &[ew_api::Text], before: &Seen, after: &Seen) -> bool {
        let said: Vec<String> = (rail.iter())
            .filter(|t| !t.key().starts_with("notice-part-rail-"))
            .map(ew_api::Text::english)
            .collect();
        let found: Vec<&Vec<String>> = (after.faults.difference(&before.faults))
            .map(|(_, _, devices)| devices)
            .collect();
        let names = |line: &String, devices: &Vec<String>| {
            !devices.is_empty() && devices.iter().all(|tag| line.contains(tag.as_str()))
        };
        self.says(
            format!("what the layout check then finds: {said:?}"),
            found.is_empty() == said.is_empty()
                && found.iter().all(|f| said.iter().any(|line| names(line, f)))
                && said.iter().all(|line| found.iter().any(|f| names(line, f))),
            after.faults.difference(&before.faults).collect::<Vec<_>>(),
        );
        self.faults = said;
        !found.is_empty()
    }

    /// How far the command moved `tag`'s placement (its first that moved); `None` where it stands as it stood.
    fn moved_by(&self, tag: &str) -> Option<i128> {
        self.moved.iter().find(|(t, _)| t == tag).map(|(_, by)| *by)
    }

    /// The sentence of what moves among `layout` ("-X1021, -102Q1 move up to 18 mm along their rail, to make room")
    /// names the items the command moved (`moved`, kept for the case), each once however many placements of its own
    /// moved, and its distance is the largest of their moves; no such sentence where none moved.
    fn says_who_moves(&mut self, layout: &[ew_api::Text], moved: Vec<(String, i128)>) {
        let arg = |t: &ew_api::Text, i: usize| match t.args().get(i) {
            Some(ew_api::TextArg::Plain(p)) => p.clone(),
            other => format!("{other:?}"),
        };
        let said = (layout.iter())
            .find(|t| t.key() == "replace-moves")
            .map(|t| (arg(t, 0), arg(t, 1)));
        let did = (!moved.is_empty()).then(|| {
            let far = moved.iter().map(|(_, b)| b.abs()).max().unwrap_or(0);
            // `moved` is in the order of the tags: a device's placements stand together.
            let mut tags: Vec<String> = moved.iter().map(|(t, _)| t.clone()).collect();
            tags.dedup();
            (tags, ew_derive::mm_exact(far))
        });
        // The distance is written in millimetres with the project's decimal mark.
        let read = said.as_ref().map(|(tags, by)| {
            let mut tags: Vec<String> = tags.split(", ").map(str::to_owned).collect();
            tags.sort();
            (tags, by.trim_end_matches(" mm").replace(',', "."))
        });
        self.says(format!("the sentence of what moves: {said:?}"), read == did, &did);
        self.moved = moved;
    }

    /// The statement `says` holds when `holds`; else it is wrong, with what the command did (`did`).
    fn says(&mut self, says: impl AsRef<str>, holds: bool, did: impl Debug) {
        self.compared += 1;
        if !holds {
            self.wrong.push(format!(
                "{}: says {}; the command did {did:?}",
                self.what,
                says.as_ref()
            ));
        }
    }

    /// A statement the harness cannot compare, with why: named in the test's output.
    fn cannot(&mut self, says: &str, why: &str) {
        self.unchecked
            .push(format!("{}: {says} is not compared: {why}", self.what));
    }
}

/// Every audit's uncompared statements printed, then the wrong ones failed together, each by its preview and case.
fn verdict(audits: Vec<Audit>) {
    for a in &audits {
        println!("{}: {} statements compared", a.what, a.compared);
        for u in &a.unchecked {
            println!("{u}");
        }
    }
    let wrong: Vec<String> = audits.into_iter().flat_map(|a| a.wrong).collect();
    assert!(
        wrong.is_empty(),
        "previews that say what their command does not do:\n{}",
        wrong.join("\n")
    );
}

// -----------------------------------------------------------------------------------------------------------------
// What a project shows, read the same way before and after.

/// A device's main function's FnDef and the FnDefs its representations' symbols draw.
type Drawn = (Id<FnDef>, Vec<Id<FnDef>>);

/// What a project shows that a preview speaks of.
#[derive(Clone, Debug)]
struct Seen {
    /// Each placement: its device's tag, its carrier and where it stands (`t`).
    places: BTreeMap<Id<Placement>, (String, String, [i64; 3])>,
    /// Each placement on a rail: where it stands along it. Upright, where what it takes of the rail starts (a device
    /// that grows there has not moved, though its clip point has); turned, where it is clipped on.
    stands: BTreeMap<Id<Placement>, i128>,
    /// Each device's main function: its FnDef and the FnDefs its representations' symbols draw.
    drawn: BTreeMap<Id<Device>, Drawn>,
    /// Each wire's two ends, as device tag and pin.
    ends: BTreeMap<Id<Connection>, Vec<String>>,
    /// The wires whose stored way no longer holds.
    stale: BTreeSet<Id<Connection>>,
    /// Each wire's size and colour.
    looks: BTreeMap<Id<Connection>, String>,
    /// Each wire's number.
    numbers: BTreeMap<Id<Connection>, String>,
    /// Each wire end's marker.
    markers: BTreeMap<(Id<Connection>, usize), String>,
    /// The component parts list's data rows, without their position.
    parts_list: Vec<String>,
    /// Each device's printed tag.
    tags: BTreeMap<Id<Device>, String>,
    /// Each representation: its first function's device, its symbol, its box and where it stands.
    reps: BTreeMap<Id<Representation>, (Option<Id<Device>>, String)>,
    /// Each representation's cross-reference text.
    xrefs: BTreeMap<Id<Representation>, String>,
    /// The layout check's open findings (rule, subject).
    layout_findings: BTreeSet<(String, String)>,
    /// The layout check's open findings of an overlap or of a thing its carrier does not hold ([`FAULT_RULES`]): the
    /// rule, the message and the tags of the devices it is about.
    faults: BTreeSet<(&'static str, String, Vec<String>)>,
}

/// The layout check's rules of what a part that grows leaves wrong: an overlap (EW-LAY-006) and a thing past its
/// rail's end or outside its surface (EW-LAY-010).
const FAULT_RULES: [&str; 2] = ["EW-LAY-006", "EW-LAY-010"];

impl Seen {
    fn of(s: &Session) -> Seen {
        let q = s.query();
        let places = q
            .table::<Placement>()
            .iter()
            .map(|(id, p)| {
                let t = [p.pose.t[0].0, p.pose.t[1].0, p.pose.t[2].0];
                (
                    id,
                    (ew_derive::short_tag(&q, p.device), format!("{:?}", p.carrier), t),
                )
            })
            .collect();
        let stands = q
            .table::<Placement>()
            .iter()
            .filter_map(|(id, p)| {
                let ew_schema::CarrierRef::Carrier(c) = p.carrier else {
                    return None;
                };
                let upright =
                    ew_derive::layout::Quarter::of(p.pose.q) == Some(ew_derive::layout::Quarter::NONE);
                let starts = (ew_derive::layout::rail_items(&q, c).into_iter())
                    .find(|i| i.placement == Some(id))
                    .map(|i| i.s0);
                Some((
                    id,
                    starts.filter(|_| upright).unwrap_or(i128::from(p.pose.t[0].0)),
                ))
            })
            .collect();
        let mut drawn = BTreeMap::new();
        for (d, _) in q.devices().iter() {
            let Some(f) = (q.idx().functions_of_device(d))
                .filter_map(|f| q.functions().get(f))
                .find(|f| f.role == FnRole::Main)
            else {
                continue;
            };
            let symbols = (q.idx().reps_of_function(f.id))
                .filter_map(|r| q.reps().get(r))
                .filter_map(|r| q.table::<LibCopy<SymbolDef>>().get(r.symbol))
                .map(|c| ew_ids::v5::lib_copy_id(c.item.fndef.library.as_uuid(), c.item.fndef.item.as_uuid()))
                .collect();
            drawn.insert(d, (f.def, symbols));
        }
        let pin = |e: &ew_schema::Endpoint| -> String {
            match e {
                ew_schema::Endpoint::Cp(f, idx) => ew_derive::cp_label(&q, ew_derive::CpRef::new(*f, *idx)),
                other => format!("{other:?}"),
            }
        };
        let ends = q
            .connections()
            .iter()
            .map(|(id, c)| (id, vec![pin(&c.a), pin(&c.b)]))
            .collect();
        let stale = q
            .table::<ew_schema::LayoutSpace>()
            .iter()
            .flat_map(|(space, _)| ew_derive::layout::cabinet_wires(&q, space))
            .filter(|(r, kind)| {
                *kind == ew_derive::layout::CabinetWire::Routed
                    && matches!(
                        ew_derive::layout::route_status(&q, &r.wire),
                        ew_derive::layout::RouteStatus::Stale { .. }
                    )
            })
            .map(|(r, _)| r.wire.id)
            .collect();
        let mut looks = BTreeMap::new();
        for c in q.connections().ids() {
            for (wire, props) in q.get::<ew_derive::ConnWireProps>(c).iter() {
                looks.entry(*wire).or_insert_with(|| {
                    let csa = (props.csa.as_ref()).and_then(|c| ew_derive::text::csa_with_unit(&c.value));
                    let colour = (props.colour.as_ref()).map(|c| ew_derive::text::colour_text(&c.value));
                    [csa, colour].into_iter().flatten().collect::<Vec<_>>().join(" ")
                });
            }
        }
        let numbers = q
            .get::<ew_derive::WireNumbers>(())
            .wires
            .iter()
            .filter_map(|w| Some((w.wire, w.number.as_ref()?.label.clone())))
            .collect();
        let mut markers = BTreeMap::new();
        for r in q.get::<ew_derive::WireRecordSet>(()).iter() {
            for (i, end) in r.ends.iter().enumerate() {
                markers.insert((r.wire.id, i), format!("{:?}", end.marker));
            }
        }
        let csv = ew_api::output::row_export(
            &q,
            &ew_api::output::RowExport::Bom(ew_api::BomMode::Component),
            None,
        )
        .map(|r| r.csv)
        .unwrap_or_default();
        let parts_list = csv
            .lines()
            .filter_map(|l| l.strip_prefix("data,"))
            .map(|l| l.split_once(',').map_or(l, |(_, rest)| rest).to_owned())
            .collect();
        let tags: BTreeMap<Id<Device>, String> = q
            .devices()
            .iter()
            .map(|(d, _)| (d, ew_derive::short_tag(&q, d)))
            .collect();
        let mut reps = BTreeMap::new();
        let mut xrefs = BTreeMap::new();
        for (id, r) in q.reps().iter() {
            let device = r
                .functions
                .first()
                .and_then(|f| q.functions().get(*f))
                .and_then(|f| f.device);
            reps.insert(
                id,
                (
                    device,
                    format!("{:?} {:?} {:?} {:?}", r.symbol, r.box_, r.pos, r.pin_map),
                ),
            );
            xrefs.insert(id, q.get::<ew_derive::XrefTextOf>(id).text.clone());
        }
        drop(q);
        let report = s.check(&ew_api::checks::FULL, ew_api::checks::CheckMode::Online);
        let layout_findings = (report.findings.iter())
            .filter(|f| f.is_open() && f.rule.starts_with("EW-LAY"))
            .map(|f| (f.rule.to_owned(), f.subject_english().clone()))
            .collect();
        let faults = (report.findings.iter())
            .filter(|f| f.is_open() && FAULT_RULES.contains(&f.rule))
            .map(|f| {
                let devices = (f.targets.iter())
                    .filter(|t| t.kind == ew_schema::Kind::Device)
                    .filter_map(|t| tags.get(&t.id.cast()).cloned())
                    .collect();
                (f.rule, f.message(), devices)
            })
            .collect();
        Seen {
            places,
            stands,
            drawn,
            ends,
            stale,
            looks,
            numbers,
            markers,
            parts_list,
            tags,
            reps,
            xrefs,
            layout_findings,
            faults,
        }
    }

    /// The placements that stand elsewhere in `after`, each by its device's tag and how far it moved along its rail,
    /// in the order of the tags (a device once for each placement of its own that moved): what "moves" on the layout.
    /// A placement that only grew or shrank where it stands is none of them.
    fn moved(&self, after: &Seen) -> Vec<(String, i128)> {
        let mut moved = Vec::new();
        for (id, (tag, carrier, t)) in &self.places {
            let Some((_, c, n)) = after.places.get(id) else {
                continue;
            };
            let by = match (self.stands.get(id), after.stands.get(id)) {
                (Some(was), Some(now)) => now - was,
                _ => i128::from(n[0]) - i128::from(t[0]),
            };
            if c != carrier || n[1..] != t[1..] || by != 0 {
                moved.push((tag.clone(), by));
            }
        }
        moved.sort();
        moved
    }

    /// The rows of the parts list that went and came, each once.
    fn list_rows(&self, after: &Seen) -> (Vec<String>, Vec<String>) {
        let gone = (self.parts_list.iter())
            .filter(|r| !after.parts_list.contains(r))
            .cloned()
            .collect();
        let come = (after.parts_list.iter())
            .filter(|r| !self.parts_list.contains(r))
            .cloned()
            .collect();
        (gone, come)
    }
}

/// The rows of the parts list a preview says go, come and change, counted as the part card pairs them: as many going
/// as coming are that many changed.
fn list_counts(gone: usize, come: usize) -> (usize, usize, usize) {
    if gone == come {
        (0, 0, gone)
    } else {
        (gone, come, 0)
    }
}

// -----------------------------------------------------------------------------------------------------------------
// Replacing a part (the part dialog's "what follows", `Session::replace_plan`).

/// The part dialog's "what follows" for `pick` on `devices` (their part `from` replaced), compared with what its
/// command does: what moves on the layout and by how much, what leaves its rail, what the device is drawn as and
/// whether its wires stay on their pins, the wires that take another size or colour, the ways that no longer hold,
/// the parts list's rows, the values now and then, and the layout check's findings it does not name.
fn audit_replace(
    s: &mut Session,
    case: &str,
    devices: &[Uuid],
    from: Uuid,
    pick: &PartPick,
    unplace: bool,
) -> Audit {
    let mut a = Audit::new("Replace part", case);
    let target = PartTarget::Devices {
        devices: devices.to_vec(),
        mode: AssignMode::Replace { from, added: None },
    };
    let Some(plan) = s.replace_plan(&target, pick, unplace) else {
        // A choice that cannot be planned is one the command refuses.
        let mut cmd = s.part_pick_command(&target, pick).expect("a command");
        if unplace {
            cmd.params["on_rail"] = json!("unplace");
        }
        let done = s.execute(&cmd).map(|r| r.outcome.notices.len());
        a.says("it cannot be planned", done.is_err(), done);
        return a;
    };
    let before = Seen::of(s);
    let first_device: Id<Device> = Id::from_uuid(devices[0]);
    let rail_before = on_rail(s, first_device);
    // The devices' added parts, each as (device, its use).
    let added = |s: &Session| -> BTreeSet<(Uuid, String)> {
        let q = s.query();
        (devices.iter())
            .flat_map(|d| {
                let uses = q
                    .devices()
                    .get(Id::from_uuid(*d))
                    .map(|x| x.parts.clone())
                    .unwrap_or_default();
                uses.into_iter()
                    .filter(|u| u.added.is_some())
                    .map(move |u| (*d, format!("{:?}", (u.part.copy, u.added))))
            })
            .collect()
    };
    let added_before = added(s);
    s.execute(&plan.command)
        .expect("the command the dialog sends commits");
    let after = Seen::of(s);
    let ours: BTreeSet<Id<Device>> = devices.iter().map(|d| Id::from_uuid(*d)).collect();
    let stayed = added_before.intersection(&added(s)).count();
    a.says(
        format!(
            "the added parts that stay: {:?}",
            plan.added.iter().map(|t| t.english()).collect::<Vec<_>>()
        ),
        plan.added.len() == stayed,
        stayed,
    );

    // On the layout: what moves, ours too where they are pushed and not where they only grow, and by how much; ours
    // that leave.
    let moved = before.moved(&after);
    let left: BTreeSet<String> = (before.places.iter())
        .filter(|(id, _)| !after.places.contains_key(*id))
        .map(|(_, (tag, ..))| tag.clone())
        .collect();
    let ours_tags: BTreeSet<String> = ours.iter().map(|d| before.tags[d].clone()).collect();
    let moved_others: Vec<(String, i128)> = (moved.iter())
        .filter(|(t, _)| !ours_tags.contains(t))
        .cloned()
        .collect();
    let mut said_moves: Vec<(String, i128)> = (plan.moves.iter())
        .map(|(d, by)| (before.tags[d].clone(), *by))
        .collect();
    said_moves.sort();
    a.says(format!("what moves: {said_moves:?}"), said_moves == moved, &moved);
    a.says_who_moves(&plan.layout, moved);
    let said_leave: BTreeSet<String> = plan.leaving.iter().map(|d| before.tags[d].clone()).collect();
    a.says(
        format!("what leaves its place: {said_leave:?}"),
        said_leave == left,
        &left,
    );
    // Taking the device off its rail instead is offered where the others move and the device is placed itself (a terminal
    // stands on the plate through its strip, whose growth pushes whatever is chosen).
    let placed_itself = (before.places.values()).any(|(tag, _, _)| ours_tags.contains(tag));
    a.says(
        format!("others move: {}", plan.crowded),
        plan.crowded == (placed_itself && !moved_others.is_empty()),
        &moved_others,
    );
    // Where the rail cannot make room: by how much the part is wider, and what the rail has free after it (its last
    // items then stand past its end by the rest) or the locked item in the way (which stays where it is).
    let rail_said: Vec<&ew_api::Text> = (plan.rail.iter())
        .filter(|t| t.key().starts_with("notice-part-rail-"))
        .collect();
    for t in &rail_said {
        let arg = |i: usize| match t.args().get(i) {
            Some(ew_api::TextArg::Plain(p)) => p.clone(),
            other => format!("{other:?}"),
        };
        let (Some((was, ..)), Some((now, length, end))) = (rail_before, on_rail(s, first_device)) else {
            a.says(
                format!("{t}: the device stays on its rail", t = t.english()),
                false,
                "",
            );
            continue;
        };
        let wider = now.width() - was.width();
        a.says(
            format!("{t}: wider by {} mm", arg(1), t = t.english()),
            arg(1) == ew_derive::mm_exact(wider),
            ew_derive::mm_exact(wider),
        );
        if t.key() == "notice-part-rail-short" {
            // What the rail had free after it is what the push took before the last items passed the rail's end.
            let free = ew_derive::mm_exact((wider - (end - length)).max(0));
            a.says(
                format!("{t}: its last items stand past the rail's end", t = t.english()),
                end > length && arg(3) == free,
                (end - length, free),
            );
        } else {
            let locked = arg(2);
            let stays = (before.places.iter())
                .filter(|(_, (tag, _, _))| *tag == locked)
                .all(|(id, place)| after.places.get(id) == Some(place));
            a.says(
                format!("{t}: the locked item stays", t = t.english()),
                stays,
                &locked,
            );
        }
    }
    // The overlaps and the things past their rail's end are said one by one, whatever grew and however it stands.
    a.says_what_the_check_finds(&plan.rail, &before, &after);
    // A layout finding the change brings that none of the above says: the ways it says no longer hold (EW-LAY-011)
    // and the devices it says leave their place (Unplaced, EW-LAY-001) are said.
    let new_findings: Vec<_> = (after.layout_findings.difference(&before.layout_findings))
        .filter(|(rule, subject)| {
            !(rule == "EW-LAY-011" && !plan.stale.is_empty()
                || FAULT_RULES.contains(&rule.as_str())
                || rule == "EW-LAY-001" && said_leave.iter().any(|t| subject.ends_with(t.as_str())))
        })
        .collect();
    a.says(
        "nothing else on the layout",
        new_findings.is_empty(),
        &new_findings,
    );

    // The drawing: anew where it says so, and every wire of ours on the pin of the same name.
    for d in &ours {
        let (was, _) = &before.drawn[d];
        let (is, symbols) = &after.drawn[d];
        let anew = plan.drawn.as_ref().is_some_and(|c| c.anew);
        a.says(
            format!("{} drawn anew: {anew}", before.tags[d]),
            anew == (was != is),
            (was, is),
        );
        a.says(
            format!("{} drawn by symbols of its function", before.tags[d]),
            symbols.iter().all(|s| s == is),
            symbols,
        );
    }
    let tag_of = |end: &str| end.split(':').next().unwrap_or_default().to_owned();
    for (w, ends) in &before.ends {
        if !ends.iter().any(|e| ours_tags.contains(&tag_of(e))) {
            continue;
        }
        let now = after.ends.get(w);
        a.says(
            format!(
                "wire {} stays on {ends:?}",
                before.numbers.get(w).cloned().unwrap_or_default()
            ),
            now == Some(ends),
            now,
        );
    }

    // The wires: each that takes another size or colour named, the ways that no longer hold counted.
    let restyled: Vec<String> = (before.looks.iter())
        .filter(|(w, l)| {
            after
                .looks
                .get(*w)
                .is_some_and(|n| n != *l && !l.is_empty() && !n.is_empty())
        })
        .filter_map(|(w, _)| before.numbers.get(w).cloned())
        .collect();
    let notices: String = plan
        .wires
        .iter()
        .map(ew_api::Text::english)
        .collect::<Vec<_>>()
        .join(" | ");
    for n in &restyled {
        a.says(
            format!("the wires that take another size or colour: {notices}"),
            notices.contains(n.as_str()) || notices.contains("more"),
            n,
        );
    }
    let stale: BTreeSet<Id<Connection>> = after.stale.difference(&before.stale).copied().collect();
    let said_stale: BTreeSet<Id<Connection>> = plan.stale.iter().copied().collect();
    a.says(
        format!("ways that no longer hold: {}", said_stale.len()),
        said_stale == stale,
        stale.len(),
    );
    a.says(
        format!("metres approximate: {}", plan.lengths.is_some()),
        plan.lengths.is_some() == !stale.is_empty(),
        stale.len(),
    );

    // The lists.
    let (gone, come) = before.list_rows(&after);
    let said = (plan.bom.0.len(), plan.bom.1.len(), plan.bom.2.len());
    a.says(
        format!("parts list rows (gone, come, changed) {said:?}: {:?}", plan.bom),
        said == list_counts(gone.len(), come.len()),
        (&gone, &come, &after.parts_list),
    );

    // The values now and then: the part the first device has after.
    let q = s.query();
    let part = ew_derive::main_part(&q, first_device).map(|p| p.item.clone());
    for v in &plan.values {
        let is = match (v.field, &part) {
            ("data", Some(p)) => ew_derive::part_data_text(p),
            ("mech.width", Some(p)) => (p.mech.as_ref())
                .and_then(|m| m.width)
                .map(|w| ew_derive::text::mm_with_unit(i128::from(w.0), false))
                .unwrap_or_default(),
            (_, Some(p)) => (p.mech.as_ref())
                .and_then(|m| m.mount_kind.as_ref())
                .and_then(|k| serde_json::to_value(k).ok())
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default(),
            (_, None) => String::new(),
        };
        a.says(format!("{} becomes {}", v.field, v.then), is == v.then, &is);
    }
    a
}

/// `device`'s placement on a rail as the rail's items take it, the rail's length and where its items end (each one's end
/// with its end gap, the furthest); `None` for a device on no rail.
fn on_rail(s: &Session, device: Id<Device>) -> Option<(ew_derive::layout::RailItem, i128, i128)> {
    let q = s.query();
    let (mine, c, items) = rail_items_of(&q, device)?;
    let length = ew_derive::layout::RailAxis::of(&q.table::<ew_schema::Carrier>().get(c)?.path)?.length;
    let end = (items.iter())
        .map(|i| i.s1 + ew_derive::layout::end_gap(i))
        .max()?;
    Some((mine, length, end))
}

/// `device`'s item on its rail, the rail and every item of it.
fn rail_items_of(
    q: &ew_derive::Q,
    device: Id<Device>,
) -> Option<(
    ew_derive::layout::RailItem,
    Id<ew_schema::Carrier>,
    Vec<ew_derive::layout::RailItem>,
)> {
    let (p, c) = q
        .table::<Placement>()
        .iter()
        .find_map(|(id, p)| match p.carrier {
            ew_schema::CarrierRef::Carrier(c) if p.device == device => Some((id, c)),
            _ => None,
        })?;
    let items = ew_derive::layout::rail_items(q, c);
    let mine = *items.iter().find(|i| i.placement == Some(p))?;
    Some((mine, c, items))
}

/// Locks the item that stands next after `device` on its rail (`layout.lock`).
fn lock_next(s: &mut Session, device: Uuid) {
    let next = {
        let q = s.query();
        let (mine, _, items) = rail_items_of(&q, Id::from_uuid(device)).expect("on a rail");
        (items.iter())
            .filter(|i| i.s0 >= mine.s1)
            .min_by_key(|i| i.s0)
            .and_then(|i| i.placement)
            .expect("an item after it")
    };
    common::run_cmd(
        s,
        "layout.lock",
        json!({"placement": next.to_string(), "locked": true}),
    );
}

/// The device tagged `tag`.
fn device(s: &Session, tag: &str) -> Uuid {
    s.resolve_reference(&format!("tag:{tag}")).expect(tag)
}

/// The copy of the held part numbered `number`.
fn held(s: &Session, number: &str) -> Uuid {
    s.query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(id, _)| id.as_uuid())
        .unwrap_or_else(|| panic!("{number} is held"))
}

/// A part of the person's own made from the library part `number`: numbered `own`, its document edited by `edit`, in
/// a library of his own; its copy ID and document, which `fields.set` and `library.embed` take.
fn own_part(s: &Session, number: &str, own: &str, edit: impl FnOnce(&mut Value)) -> (Uuid, Value) {
    let library = Uuid::from_u128(0x5e47_0000_0000_4000_8000_0000_0000_0c01);
    let n = own
        .bytes()
        .fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b)));
    let item = ew_ids::v5::fork_item_id(library, Some(n));
    let held = s
        .query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(_, c)| (**c).clone());
    let copy = held.unwrap_or_else(|| {
        s.library_parts()
            .into_iter()
            .find(|c| c.item.part_number.as_str() == number)
            .unwrap_or_else(|| panic!("{number} in the libraries"))
    });
    let mut doc = serde_json::to_value(ew_schema::LibDocument::Part(copy)).expect("JSON");
    let id: Id<ew_schema::Part> = ew_ids::v5::lib_copy_id(library, item);
    doc["id"] = json!(id.to_string());
    doc["library_id"] = json!(library.to_string());
    doc["item_id"] = json!(item.to_string());
    doc["part_number"] = json!(own);
    doc["meta"]["key"] = json!(own);
    edit(&mut doc);
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    (id.as_uuid(), doc)
}

/// Where the devices that use the held part `number` stand, by tag: themselves, a terminal through its strip.
fn homes(s: &Session, number: &str) -> BTreeSet<String> {
    let q = s.query();
    (s.part_users(held(s, number)).into_iter())
        .map(|(d, _)| {
            let d = Id::<Device>::from_uuid(d);
            let strip = (q.devices().get(d)).and_then(|x| x.aspects.terminal.as_ref().map(|t| t.strip));
            ew_derive::short_tag(&q, strip.unwrap_or(d))
        })
        .collect()
}

/// A part made wider in the audited case `a`: the items after its devices (`homes`) make room, and a device or a
/// strip that grew where it stands (its edge towards the rail's start stays) is not among those that move.
fn grows_in_place(a: &Audit, homes: &BTreeSet<String>) {
    assert!(
        !a.moved.is_empty() && homes.iter().any(|t| a.moved_by(t).is_none()),
        "{}: of {homes:?}, one that only grew is not said to move: {:?}",
        a.what,
        a.moved
    );
}

/// Embeds library documents into the project.
fn embed(s: &mut Session, docs: Vec<Value>) {
    common::run_cmd(s, "library.embed", json!({ "copies": docs }));
}

/// The sample's breaker -102F1 replaced: by a part of his own of another rating (its wires take another size; with an
/// added part, which stays and is said to), by one twice as wide (it grows where it stands: the items after it are
/// said to move, by what it grew, and it is not), by
/// one that differs in its number alone (nothing else follows), by the held 3-pole breaker drawn otherwise and wider
/// on its full rail with routed ways (it moves the others, leaves their ways stale, and is drawn anew with its wires on
/// pins 1 and 2), and the same taken off its rail instead; then a part of his own with no pin 2, where a wire is (the
/// pages still draw it as before, and say so); and where the rail cannot make room, a part of his own wider than the
/// rail has free after it and the 3-pole breaker with a locked item after it (the line says by how much and why).
#[test]
fn the_part_dialog_says_what_replacing_a_part_does() {
    let mut audits = Vec::new();
    let fresh = || {
        let mut s = common::sample();
        let own: Vec<Value> = [
            own_part(&s, "EW-GEN-MCB-1", "OWN-C10", |d| {
                d["tech_data"] = json!([{"key": "characteristic", "value": "C"},
                    {"key": "rated_current", "value": {"value": "10", "unit": "A"}}]);
            }),
            own_part(&s, "EW-GEN-MCB-1", "OWN-C16", |_| {}),
            own_part(&s, "EW-GEN-MCB-1", "OWN-ONE-PIN", |d| {
                let pattern = d["cp_pattern"].as_array_mut().expect("pins");
                pattern.truncate(1);
                d["function_template"][0]["cps"] = json!([0]);
            }),
            own_part(&s, "EW-GEN-MCB-1", "OWN-WIDE", |d| {
                d["mech"]["width"] = json!(300_000_000);
            }),
            own_part(&s, "EW-GEN-MCB-1", "OWN-DOUBLE", |d| {
                d["mech"]["width"] = json!(36_000_000);
            }),
        ]
        .into_iter()
        .map(|(_, d)| d)
        .collect();
        embed(&mut s, own);
        s
    };
    let cases: [(&str, &str, &str, &str, bool); 10] = [
        ("another rating", "-102F1", "EW-GEN-MCB-1", "OWN-C10", false),
        (
            "twice as wide, it grows where it stands",
            "-102F1",
            "EW-GEN-MCB-1",
            "OWN-DOUBLE",
            false,
        ),
        (
            "with an added part, which stays",
            "-102F1",
            "EW-GEN-MCB-1",
            "OWN-C10",
            false,
        ),
        (
            "wider than its rail has room for",
            "-102F1",
            "EW-GEN-MCB-1",
            "OWN-WIDE",
            false,
        ),
        (
            "wider, a locked item after it",
            "-102F1",
            "EW-GEN-MCB-1",
            "EW-GEN-MCB-3",
            false,
        ),
        ("nothing follows", "-102F1", "EW-GEN-MCB-1", "OWN-C16", false),
        (
            "drawn otherwise and wider on a full rail",
            "-102F1",
            "EW-GEN-MCB-1",
            "EW-GEN-MCB-3",
            false,
        ),
        (
            "taken off its rail instead",
            "-102F1",
            "EW-GEN-MCB-1",
            "EW-GEN-MCB-3",
            true,
        ),
        (
            "a wired pin the new part lacks",
            "-102F1",
            "EW-GEN-MCB-1",
            "OWN-ONE-PIN",
            false,
        ),
        (
            "drawn otherwise, lacking a wired pin",
            "-101F1",
            "EW-GEN-MCB-4",
            "EW-GEN-MCB-2",
            false,
        ),
    ];
    for (case, tag, from, number, unplace) in cases {
        let mut s = fresh();
        let d = device(&s, tag);
        if case.contains("locked") {
            lock_next(&mut s, d);
        }
        if case.contains("added part") {
            let mut uses = serde_json::to_value(&s.query().devices().get(Id::from_uuid(d)).expect(tag).parts)
                .expect("its uses");
            uses.as_array_mut()
                .expect("a list")
                .push(json!({"part": {"copy": held(&s, "OWN-C16").to_string()}, "qty": "1", "added": 1}));
            s.execute(&AnyCommand {
                name: "fields.set".into(),
                params: json!({"kind": "device", "targets": [d.to_string()], "path": "parts", "value": uses}),
            })
            .expect("an added part");
        }
        let from = held(&s, from);
        let pick = match s
            .query()
            .parts()
            .iter()
            .find(|(_, c)| c.item.part_number.as_str() == number)
        {
            Some((id, _)) => PartPick::Held(id.as_uuid()),
            None => {
                let c = s
                    .library_parts()
                    .into_iter()
                    .find(|c| c.item.part_number.as_str() == number)
                    .expect(number);
                PartPick::Library {
                    library: c.library_id.as_uuid(),
                    item: c.item_id.as_uuid(),
                }
            }
        };
        let a = audit_replace(&mut s, case, &[d], from, &pick, unplace);
        if case.contains("grows where it stands") {
            // Its edge towards the rail's start stays (its clip point, at its middle, moved by 9 mm): the items after
            // it make room by the 18 mm it grew, and it is none of them.
            assert!(
                a.moved_by(tag).is_none() && a.moved.iter().map(|(_, by)| *by).max() == Some(18_000_000),
                "{tag} only grows, the others move up to 18 mm: {:?}",
                a.moved
            );
        }
        audits.push(a);
    }
    audits.push(two_on_one_rail(&fresh, false));
    audits.push(two_on_one_rail(&fresh, true));
    verdict(audits);
}

/// Replace in this project on the starter terminal: every device that uses it (its blue variant's terminal too) by a part
/// of his own, wider (6.2 mm for 5.2), and one that brings no end plate. A terminal stands on the plate through its
/// strip, so what the preview says of the layout is read at the strips' placements: the others on their rails move when
/// a strip grows (the dialog said "Nothing on the layout moves" and then the whole rail was packed anew), and the
/// parts list rows that change say the end plates that come or go.
#[test]
fn the_part_dialog_says_what_replacing_every_terminal_does() {
    let mut audits = Vec::new();
    for (case, own, edit) in [
        (
            "wider",
            "OWN-TRM-6.2",
            (|d: &mut Value| d["mech"]["width"] = json!(6_200_000)) as fn(&mut Value),
        ),
        ("no end plate comes with it", "OWN-TRM-BARE", |d: &mut Value| {
            d["accessories"] = json!([]);
        }),
    ] {
        let mut s = common::sample();
        let (_, doc) = own_part(&s, "EW-GEN-TRM-1", own, edit);
        embed(&mut s, vec![doc]);
        let from = held(&s, "EW-GEN-TRM-1");
        let devices: Vec<Uuid> = s.part_users(from).into_iter().map(|(d, _)| d).collect();
        assert!(devices.len() > 1, "the sample's terminals use it");
        let strips = homes(&s, "EW-GEN-TRM-1");
        let pick = PartPick::Held(held(&s, own));
        let a = audit_replace(&mut s, case, &devices, from, &pick, false);
        if case == "wider" {
            grows_in_place(&a, &strips);
        }
        audits.push(a);
    }
    verdict(audits);
}

/// The Replace preview and the bar of the cabinet's page count the same wires, the ways that no longer hold: a wire
/// whose length a person typed keeps that length and its way is still laid again, so the bar counts it as the preview
/// and the rule (EW-LAY-011) do. The sample's cabinet has such a wire.
#[test]
fn the_page_bar_counts_the_ways_the_replace_preview_counted() {
    let mut s = common::sample();
    let (_, doc) = own_part(&s, "EW-GEN-TRM-1", "OWN-TRM-6.2", |d| {
        d["mech"]["width"] = json!(6_200_000)
    });
    embed(&mut s, vec![doc]);
    let from = held(&s, "EW-GEN-TRM-1");
    let devices: Vec<Uuid> = s.part_users(from).into_iter().map(|(d, _)| d).collect();
    let target = PartTarget::Devices {
        devices,
        mode: AssignMode::Replace { from, added: None },
    };
    let plan = s
        .replace_plan(&target, &PartPick::Held(held(&s, "OWN-TRM-6.2")), false)
        .unwrap();
    s.execute(&plan.command).unwrap();
    let (_, bar) = s.cabinet_due("902").expect("the sample's cabinet page");
    let (said, typed) = {
        let q = s.query();
        let space = Id::<ew_schema::LayoutSpace>::from_uuid(s.cabinet_of_folio("902").unwrap());
        let typed = ew_derive::layout::cabinet_wires(&q, space)
            .iter()
            .filter(|(r, _)| matches!(r.length, ew_derive::WireLength::Typed(_)))
            .filter(|(r, _)| {
                matches!(
                    ew_derive::layout::route_status(&q, &r.wire),
                    ew_derive::layout::RouteStatus::Stale { .. }
                )
            })
            .count();
        (plan.stale.len(), typed)
    };
    assert!(typed > 0, "a wire of a typed length with a stale way");
    assert_eq!(bar, said, "the bar and the preview count the same ways");
}

/// Every starter terminal made wider moves items of more than one rail (the sample's -101Q1 on rail 1, -201K1 on
/// another): the layout line moves each along its own rail, "along their rail", where it said "along the rail" as if
/// they stood on one.
#[test]
fn the_items_that_make_room_move_along_their_own_rail() {
    let mut s = common::sample();
    let (_, doc) = own_part(&s, "EW-GEN-TRM-1", "OWN-TRM-6.2", |d| {
        d["mech"]["width"] = json!(6_200_000)
    });
    embed(&mut s, vec![doc]);
    let from = held(&s, "EW-GEN-TRM-1");
    let devices: Vec<Uuid> = s.part_users(from).into_iter().map(|(d, _)| d).collect();
    let target = PartTarget::Devices {
        devices,
        mode: AssignMode::Replace { from, added: None },
    };
    let plan = s
        .replace_plan(&target, &PartPick::Held(held(&s, "OWN-TRM-6.2")), false)
        .unwrap();
    let said: Vec<String> = plan.layout.iter().map(ew_api::Text::english).collect();
    assert!(
        said.iter().any(|l| l.contains("-101Q1")
            && l.contains("-201K1")
            && l.ends_with("along their rail, to make room.")),
        "{said:?}"
    );
}

/// Two breakers on -102F1's rail, side by side or with an item between that keeps its part (`apart`), both given
/// -102F1's part (EW-GEN-MCB-1): the one nearer the rail's start, then the other.
fn two_breakers(s: &mut Session, apart: bool) -> (Id<Device>, Id<Device>) {
    let mcb1 = held(s, "EW-GEN-MCB-1");
    let (f1, next) = {
        let q = s.query();
        let mount = |d: Id<Device>| {
            ew_derive::main_part(&q, d).and_then(|p| p.item.mech.as_ref().and_then(|m| m.mount_kind.clone()))
        };
        let f1 = Id::<Device>::from_uuid(device(s, "-102F1"));
        let (_, _, mut items) = rail_items_of(&q, f1).expect("on a rail");
        items.sort_by_key(|i| i.s0);
        let devices: Vec<Id<Device>> = (items.iter())
            .filter_map(|i| i.placement)
            .filter_map(|p| q.table::<Placement>().get(p).map(|p| p.device))
            .collect();
        let breaker = |d: &Id<Device>| mount(*d).is_some() && mount(*d) == mount(f1);
        if apart {
            // -102F1 and the first breaker after it with an item between.
            let i = devices.iter().position(|d| *d == f1).expect("-102F1 on its rail");
            let next = devices[i + 2..]
                .iter()
                .find(|d| breaker(d))
                .expect("a breaker further on");
            (f1, *next)
        } else {
            // Two that stand next to each other and mount as a breaker does.
            (devices.windows(2))
                .find(|w| breaker(&w[0]) && breaker(&w[1]))
                .map(|w| (w[0], w[1]))
                .expect("two breakers side by side")
        }
    };
    for d in [f1, next] {
        let uses = s
            .query()
            .devices()
            .get(d)
            .map(|d| d.parts.iter().map(|u| u.part.copy.as_uuid()).collect::<Vec<_>>());
        if uses == Some(vec![mcb1]) {
            continue;
        }
        common::run_cmd(
            s,
            "fields.set",
            json!({"kind": "device", "targets": [d.to_string()], "path": "parts",
                "value": [{"part": {"copy": mcb1.to_string()}, "qty": "1"}]}),
        );
    }
    (f1, next)
}

/// Two breakers of one rail ([`two_breakers`]), both replaced by a wider part of his own, which the rail has room for
/// on either alone and not on both: where the rail cannot make room is said for the two together, and what stands
/// after names no layout finding the dialog did not say (no overlap where the item between is pushed). The first
/// grows where it stands and is not said to move; the second, which it pushes, is, by how far its place moved.
fn two_on_one_rail(fresh: &dyn Fn() -> Session, apart: bool) -> Audit {
    let mut s = fresh();
    let mcb1 = held(&s, "EW-GEN-MCB-1");
    let (f1, next) = two_breakers(&mut s, apart);
    let (first, second) = {
        let q = s.query();
        (ew_derive::short_tag(&q, f1), ew_derive::short_tag(&q, next))
    };
    // The growth each takes alone and the two do not: laid as the push lays it, the first then the second.
    let g = {
        let q = s.query();
        let (one, c, items) = rail_items_of(&q, f1).expect("on a rail");
        let (two, ..) = rail_items_of(&q, next).expect("on the rail");
        let length =
            ew_derive::layout::RailAxis::of(&q.table::<ew_schema::Carrier>().get(c).expect("its rail").path)
                .expect("an axis")
                .length;
        let grow =
            |items: &[ew_derive::layout::RailItem], it: ew_derive::layout::RailItem, g: i128, limit: i128| {
                let mine = *items
                    .iter()
                    .find(|i| i.placement == it.placement)
                    .expect("on the rail");
                let grown = ew_derive::layout::RailItem {
                    s1: mine.s1 + g,
                    ..mine
                };
                let mut rest: Vec<_> = (items.iter())
                    .filter(|i| i.placement != it.placement && i.s0 >= mine.s0)
                    .copied()
                    .collect();
                rest.sort_by_key(|i| (i.s0, i.s1, i.placement));
                ew_derive::layout::cascade(grown, &rest, limit, true).map(|moves| {
                    let mut now = items.to_vec();
                    for i in &mut now {
                        if i.placement == it.placement {
                            *i = grown;
                        } else if let Some((_, s0)) = moves.iter().find(|(p, _)| Some(*p) == i.placement) {
                            i.s1 += s0 - i.s0;
                            i.s0 = *s0;
                        }
                    }
                    now
                })
            };
        (1..=length / 500_000)
            .map(|k| k * 500_000)
            .find(|g| {
                let alone = grow(&items, one, *g, length).is_ok() && grow(&items, two, *g, length).is_ok();
                let pushed = grow(&items, one, *g, i128::MAX).expect("pushed");
                alone && grow(&pushed, two, *g, length).is_err()
            })
            .expect("a growth the rail has room for once and not twice")
    };
    let width = (s.query().parts().get(Id::from_uuid(mcb1)))
        .and_then(|c| c.item.mech.as_ref().and_then(|m| m.width))
        .expect("the breaker's width")
        .0;
    let (_, doc) = own_part(&s, "EW-GEN-MCB-1", "OWN-GROW", |d| {
        d["mech"]["width"] = json!(i128::from(width) + g);
    });
    embed(&mut s, vec![doc]);
    let pick = PartPick::Held(held(&s, "OWN-GROW"));
    let devices = [f1.as_uuid(), next.as_uuid()];
    let mut a = audit_replace(
        &mut s,
        if apart {
            "two on one rail with an item between, room for one"
        } else {
            "two on one rail, room for one"
        },
        &devices,
        mcb1,
        &pick,
        false,
    );
    let past = on_rail(&s, f1).is_some_and(|(_, length, end)| end > length);
    a.says("the two pass the rail's end", past, past);
    // The second's clip point moved further, by half of what it grew itself: that is not how far it moved.
    assert!(
        a.moved_by(&first).is_none() && a.moved_by(&second).is_some_and(|by| (1..=g).contains(&by)),
        "{first} grows where it stands, {second} is pushed by at most {g}: {:?}",
        a.moved
    );
    a
}

// -----------------------------------------------------------------------------------------------------------------
// What every card says alike: the derived values and the records it changes.

/// The derived values a preview says change (`DerivedDiff`: the printed tags, the cross-references, the wire numbers),
/// compared with those that changed.
fn derived_holds(a: &mut Audit, said: &ew_commands::DerivedDiff, before: &Seen, after: &Seen) {
    fn changed<K: Ord + Copy>(
        b: &BTreeMap<K, String>,
        a: &BTreeMap<K, String>,
    ) -> BTreeMap<K, (String, String)> {
        b.keys()
            .chain(a.keys())
            .filter_map(|k| {
                let (x, y) = (
                    b.get(k).cloned().unwrap_or_default(),
                    a.get(k).cloned().unwrap_or_default(),
                );
                (x != y).then_some((*k, (x, y)))
            })
            .collect()
    }
    fn pairs<K: Ord + Copy>(v: &[ew_commands::DerivedChange<K>]) -> BTreeMap<K, (String, String)> {
        v.iter()
            .map(|c| (c.key, (c.before.clone(), c.after.clone())))
            .collect()
    }
    let tags = changed(&before.tags, &after.tags);
    a.says("the tags that change", pairs(&said.tags) == tags, &tags);
    let xrefs = changed(&before.xrefs, &after.xrefs);
    a.says(
        "the cross-references that change",
        pairs(&said.xrefs) == xrefs,
        &xrefs,
    );
    let numbers: BTreeMap<_, _> = changed(&before.numbers, &after.numbers)
        .into_iter()
        .filter(|(_, (b, a))| !b.is_empty() && !a.is_empty())
        .collect();
    let said_numbers: BTreeMap<_, _> = pairs(&said.wires)
        .into_iter()
        .filter(|(_, (b, a))| !b.is_empty() && !a.is_empty())
        .collect();
    a.says("the wire numbers that change", said_numbers == numbers, &numbers);
}

/// The records a card lists (`Session::preview_entities`), compared with the records the command changed.
fn entities_hold(
    a: &mut Audit,
    said: &[ew_api::output::PreviewEntity],
    before: &ew_model::Model,
    after: &ew_model::Model,
) {
    let diff = ew_commands::diff_model(before, after).expect("the two models compare");
    let did: BTreeSet<(String, Uuid)> = diff
        .changes
        .iter()
        .map(|c| {
            let word = match c.change {
                ew_commands::ChangeKind::Added => "added",
                ew_commands::ChangeKind::Changed => "changed",
                ew_commands::ChangeKind::Removed => "removed",
            };
            (word.to_owned(), c.key().1.as_uuid())
        })
        .collect();
    let says: BTreeSet<(String, Uuid)> = said.iter().map(|e| (e.change.to_owned(), e.id)).collect();
    a.says(format!("{} records change", says.len()), says == did, did.len());
}

// -----------------------------------------------------------------------------------------------------------------
// A part's change for the project: Update library, Save of a part a project uses (`UpdatePlan`, `PartEditPlan`).

/// What Save's question and the update card say, as one shape: the plan of `library.update` or `part.edit_copy`.
struct PartChange {
    command: AnyCommand,
    devices: Vec<Id<Device>>,
    rows: (usize, usize, usize),
    boxes: Vec<Id<Device>>,
    symbols: usize,
    own_symbols: usize,
    lost: Vec<String>,
    asks_first: bool,
    refused: bool,
    derived: Option<ew_commands::DerivedDiff>,
    /// The devices it says are drawn otherwise, and whether anew (else still as before).
    drawn: Vec<(Id<Device>, bool)>,
    /// The devices whose pins it says take other names, with the wires on them and the pages of the cross-references
    /// that follow.
    pins: Vec<(Id<Device>, ew_api::PinChange)>,
    /// What it says on the layout, then where the rail cannot make room; and whether something there moves.
    layout: Vec<String>,
    moves: bool,
    /// What it says on the layout, as the texts it shows; and, marked, what it says is then wrong there.
    cabinet: Vec<ew_api::Text>,
    rail: Vec<ew_api::Text>,
}

/// The [`PartChange`] of an update plan or a correction's plan (`UpdatePlan`, `PartEditPlan`: the same members),
/// with the derived values it says where it says them.
macro_rules! part_change {
    ($p:expr, $derived:expr) => {{
        let p = &$p;
        PartChange {
            command: p.command.clone(),
            devices: p.devices.clone(),
            rows: (p.bom_removed.len(), p.bom_added.len(), p.bom_changed.len()),
            boxes: p.boxes.iter().map(|b| b.device).collect(),
            symbols: p.symbols.len(),
            own_symbols: p.own_symbols.len(),
            lost: p.lost.clone(),
            asks_first: p.asks_first(),
            refused: p.refused.is_some(),
            derived: $derived,
            drawn: p.drawn.iter().map(|(d, c)| (*d, c.anew)).collect(),
            pins: p.pins.clone(),
            layout: (p.cabinet.iter().chain(&p.rail)).map(|t| t.english()).collect(),
            moves: p.moves,
            cabinet: p.cabinet.clone(),
            rail: p.rail.clone(),
        }
    }};
}

/// A part's change for the project compared with what its command does: whether it is refused; the devices that use
/// the part (the toast names them) and that nothing else is touched; the boxes it draws anew; the sockets that lose a
/// line; the parts list's rows; the derived values; and, where Save does not ask first, that nothing drawn or connected
/// changes.
fn audit_part_change(s: &mut Session, preview: &str, case: &str, plan: &PartChange) -> Audit {
    let mut a = Audit::new(preview, case);
    let before = Seen::of(s);
    let done = match s.execute(&plan.command) {
        Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&plan.command).and_then(|p| s.commit(p)),
        other => other,
    };
    a.says(
        format!("refused: {}", plan.refused),
        plan.refused == done.is_err(),
        done.as_ref().err(),
    );
    if done.is_err() {
        return a;
    }
    let after = Seen::of(s);
    // The devices whose drawing, wires or tag changed are among those it names.
    let ours: BTreeSet<Id<Device>> = plan.devices.iter().copied().collect();
    let mut touched: BTreeSet<Id<Device>> = BTreeSet::new();
    for (id, (d, look)) in &before.reps {
        if after.reps.get(id).map(|(_, l)| l) != Some(look) {
            touched.extend(*d);
        }
    }
    for (d, drawn) in &before.drawn {
        if after.drawn.get(d) != Some(drawn) {
            touched.insert(*d);
        }
    }
    let others: Vec<String> = touched
        .difference(&ours)
        .map(|d| before.tags[d].clone())
        .collect();
    a.says(
        "only the devices it names are drawn anew",
        others.is_empty(),
        &others,
    );
    // The devices it draws anew, by the definition their main function takes and the symbols that draw it.
    for (d, (was, _)) in &before.drawn {
        let Some((is, symbols)) = after.drawn.get(d) else {
            continue;
        };
        let said = plan.drawn.iter().find(|(x, _)| x == d).map(|(_, anew)| *anew);
        a.says(
            format!("{} drawn anew: {said:?}", before.tags[d]),
            (was != is) == (said == Some(true)) && (was == is || symbols.iter().all(|s| s == is)),
            (was != is, symbols.len()),
        );
    }
    // The boxes it draws anew.
    let boxed: BTreeSet<Id<Device>> = (before.reps.iter())
        .filter(|(id, (_, look))| {
            after
                .reps
                .get(*id)
                .is_some_and(|(_, l)| l != look && l.contains("Some("))
        })
        .filter_map(|(_, (d, _))| *d)
        .collect();
    let said_boxes: BTreeSet<Id<Device>> = plan.boxes.iter().copied().collect();
    a.says(
        "the boxes drawn anew",
        said_boxes.is_subset(&touched) && boxed.is_subset(&touched),
        (&said_boxes, &boxed),
    );
    // A bus symbol is drawn from its device's part, not stored: no record tells it drew anew.
    a.cannot(
        &format!("the bus symbols drawn anew ({}) and those left out of step ({})", plan.symbols, plan.own_symbols),
        "a bus symbol is drawn from its part, so no record before and after differs; they are read from the command's own preview",
    );
    // The sockets that lose a line: an end that named a pin and names none after.
    let lost: Vec<String> = (before.ends.iter())
        .flat_map(|(w, ends)| ends.iter().enumerate().map(move |(i, e)| (w, i, e)))
        .filter(|(w, i, e)| e.contains(':') && after.ends.get(*w).is_some_and(|n| !n[*i].contains(':')))
        .map(|(_, _, e)| e.clone())
        .collect();
    let mut said_lost = plan.lost.clone();
    said_lost.sort();
    let mut lost_sorted = lost.clone();
    lost_sorted.sort();
    lost_sorted.dedup();
    a.says(
        format!("the sockets that lose a line: {said_lost:?}"),
        said_lost == lost_sorted,
        &lost_sorted,
    );
    // The pins that take other names on the pages: each wire end that names another pin of its device after, as the
    // pin's names before and after and the wire, which stays connected; and the cross-references that follow.
    /// A device's pins by their names before and after, the numbers of the wires on them, and every wire on them.
    type Renamed = (BTreeSet<(String, String)>, BTreeSet<String>, BTreeSet<String>);
    let mut renamed: BTreeMap<Id<Device>, Renamed> = BTreeMap::new();
    for (w, ends) in &before.ends {
        let Some(now) = after.ends.get(w) else {
            continue;
        };
        for (was, is) in ends.iter().zip(now) {
            let (Some((tag, old)), Some((tag_now, new))) = (was.split_once(':'), is.split_once(':')) else {
                continue;
            };
            let Some(d) = before.tags.iter().find(|(_, t)| *t == tag).map(|(d, _)| *d) else {
                continue;
            };
            if tag == tag_now && old != new {
                let entry = renamed.entry(d).or_default();
                entry.0.insert((old.to_owned(), new.to_owned()));
                entry.1.extend(after.numbers.get(w).cloned());
                entry.2.insert(format!("{w:?}"));
            }
        }
    }
    let said_devices: BTreeSet<Id<Device>> = plan.pins.iter().map(|(d, _)| *d).collect();
    let did_devices: BTreeSet<Id<Device>> = renamed.keys().copied().collect();
    a.says(
        format!("the devices whose pins take other names: {said_devices:?}"),
        did_devices.is_subset(&said_devices),
        &did_devices,
    );
    for (d, said) in &plan.pins {
        let tag = &before.tags[d];
        let (pins, wires, every) = renamed.get(d).cloned().unwrap_or_default();
        let said_pins: BTreeSet<(String, String)> = said.renamed.iter().cloned().collect();
        a.says(
            format!("{tag}: the wired pins {:?} take other names", said.renamed),
            pins.is_subset(&said_pins),
            &pins,
        );
        let said_wires: BTreeSet<String> = said.wires.iter().cloned().collect();
        a.says(
            format!("{tag}: the wires {:?} on them stay connected", said.wires),
            said_wires == wires,
            &wires,
        );
        a.says(
            format!(
                "{tag}: {} wires on them, {} without a number",
                said.wires.len() + said.unnumbered,
                said.unnumbered
            ),
            said.wires.len() + said.unnumbered == every.len(),
            every.len(),
        );
        let followed = (before.xrefs.iter())
            .any(|(r, x)| before.reps[r].0 == Some(*d) && after.xrefs.get(r).is_some_and(|y| y != x));
        a.says(
            format!("{tag}: its cross-references follow on {:?}", said.xrefs),
            followed == !said.xrefs.is_empty(),
            followed,
        );
    }
    // The rows of the parts list.
    let (gone, come) = before.list_rows(&after);
    a.says(
        format!("parts list rows (gone, come, changed) {:?}", plan.rows),
        plan.rows == list_counts(gone.len(), come.len()),
        (&gone, &come),
    );
    if let Some(d) = &plan.derived {
        derived_holds(&mut a, d, &before, &after);
    }
    // The items of the layout that move or leave, and a cabinet that stays apart from its part's new section: said,
    // and Save asks first.
    let moved = before.moved(&after);
    let left: Vec<&String> = (before.places.iter())
        .filter(|(p, _)| !after.places.contains_key(*p))
        .map(|(_, (tag, ..))| tag)
        .collect();
    let keeps = plan.layout.iter().any(|t| t.contains("Change its cabinet…"));
    // An overlap or a thing past its rail's end that the change leaves, though nothing moves: said, and Save asks.
    let faults = a.says_what_the_check_finds(&plan.rail, &before, &after);
    a.says(
        format!("on the layout {:?} (moves: {})", plan.layout, plan.moves),
        (!moved.is_empty() || !left.is_empty() || keeps || faults) == plan.moves
            && (!plan.moves || !plan.layout.is_empty()),
        (&moved, &left, faults),
    );
    a.says_who_moves(&plan.cabinet, moved);
    // Save that does not ask first changes nothing drawn or connected.
    if !plan.asks_first {
        let ends: Vec<_> = (before.ends.iter())
            .filter(|(w, e)| after.ends.get(*w) != Some(*e))
            .map(|(_, e)| e.clone())
            .collect();
        a.says(
            "nothing drawn or connected changes (Save does it at once)",
            touched.is_empty() && ends.is_empty(),
            (&touched, &ends),
        );
    }
    a
}

/// The library document of the held part `number`, edited by `edit`, its hash made anew: the next version.
fn next_version(s: &Session, number: &str, edit: impl FnOnce(&mut Value)) -> ew_schema::LibDocument {
    let held = s
        .query()
        .parts()
        .iter()
        .find(|(_, c)| c.item.part_number.as_str() == number)
        .map(|(_, c)| ew_schema::LibDocument::Part((**c).clone()))
        .unwrap_or_else(|| panic!("{number} is held"));
    let mut doc = serde_json::to_value(held).expect("JSON");
    doc["version"] = json!("9.0.0");
    edit(&mut doc);
    let parsed = ew_schema::LibDocument::from_value(doc.clone()).expect("a part document");
    doc["sha256"] = json!(ew_schema::Sha256(ew_format::library_copy_hash(&parsed).unwrap()).to_string());
    ew_schema::LibDocument::from_value(doc).expect("a part document")
}

/// The function template and the pins of the starter's 3-pole breaker EW-GEN-MCB-3: what a part takes to be drawn as it
/// is.
fn mcb3_pieces(s: &Session) -> (Value, Value) {
    let q = s.query();
    let c = (q.parts().iter())
        .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-MCB-3")
        .map(|(_, c)| c.item.clone())
        .expect("MCB-3");
    (
        serde_json::to_value(&c.function_template).unwrap(),
        serde_json::to_value(&c.cp_pattern).unwrap(),
    )
}

/// Update library on the sample's breaker EW-GEN-MCB-1 (used by -102F1): another rating (its wires and the parts
/// list follow), another description of an unused part (nothing follows), its pins renamed while wires are on them
/// (taken by their place), a wired pin taken away (refused), and drawn otherwise (the 3-pole definition); wider, and
/// a terminal of the sample's strips wider, whose rails' items are pushed and said. Save of a part only in this
/// project (`part.edit_copy`), on a colleague's copy: wider, a terminal wider, another rating, and its pin 2 renamed
/// while a wire is on it. By both, two breakers of one rail that use the part made wider. What grows where it stands
/// (a device, a strip) is never said to move; what it pushes is, a device that grew too among them.
#[test]
fn saving_or_updating_a_part_says_what_follows() {
    let mut audits = Vec::new();
    let rating = |d: &mut Value| {
        d["tech_data"] = json!([{"key": "characteristic", "value": "C"},
            {"key": "rated_current", "value": {"value": "10", "unit": "A"}}]);
    };
    let renamed = |d: &mut Value| d["cp_pattern"][1]["designation"] = json!("N");
    let taken = |d: &mut Value| {
        d["cp_pattern"].as_array_mut().expect("pins").truncate(1);
        d["function_template"][0]["cps"] = json!([0]);
    };
    let mcb3 = mcb3_pieces(&common::sample());
    let drawn = |d: &mut Value| {
        d["function_template"] = mcb3.0.clone();
        d["cp_pattern"] = mcb3.1.clone();
    };
    // Drawn otherwise, its pins named anew: pins 1 and 2, where the wires are, are no more.
    let drawn_renamed = |d: &mut Value| {
        drawn(d);
        for (i, cp) in d["cp_pattern"]
            .as_array_mut()
            .expect("pins")
            .iter_mut()
            .enumerate()
        {
            cp["designation"] = json!(format!("L{}", i + 1));
        }
    };
    // Three times as wide (18 to 54 mm): the items after it on its rail are pushed; a terminal of 10 mm: its strip grows.
    let wider = |d: &mut Value| d["mech"]["width"] = json!(54_000_000);
    let terminal_wider = |d: &mut Value| d["mech"]["width"] = json!(10_000_000);
    type Edit<'a> = (&'a str, &'a str, &'a dyn Fn(&mut Value));
    let updates: [Edit<'_>; 7] = [
        ("wider, its rail's items pushed", "EW-GEN-MCB-1", &wider),
        (
            "a terminal wider, its strip grows",
            "EW-GEN-TRM-1",
            &terminal_wider,
        ),
        ("another rating", "EW-GEN-MCB-1", &rating),
        ("pins renamed under wires", "EW-GEN-MCB-1", &renamed),
        ("a wired pin taken away", "EW-GEN-MCB-1", &taken),
        ("drawn otherwise, wired on pins it has", "EW-GEN-MCB-1", &drawn),
        (
            "drawn otherwise, wired on pins it lacks",
            "EW-GEN-MCB-1",
            &drawn_renamed,
        ),
    ];
    for (case, number, edit) in updates {
        let mut s = common::sample();
        let homes = homes(&s, number);
        let doc = next_version(&s, number, |d| edit(d));
        let plan = match s.update_from_documents(std::slice::from_ref(&doc), &[]) {
            Ok(plan) => {
                if case.starts_with("drawn otherwise") {
                    assert!(plan.drawn.iter().any(|(_, c)| c.anew), "{case}: {:?}", plan.drawn);
                }
                if case.contains("wider") {
                    assert!(plan.moves && plan.asks_first(), "{case}: {:?}", plan.cabinet);
                }
                part_change!(plan, Some(plan.derived.clone()))
            }
            // A refused update has no plan: the card says why, and the command is refused too.
            Err(ew_api::ApiError::Cmd(_)) => {
                let mut a = Audit::new("Update library", case);
                let cmd = AnyCommand {
                    name: "library.update".into(),
                    params: json!({"copies": [doc]}),
                };
                let done = s.preview(&cmd).and_then(|p| s.commit(p));
                a.says("refused", done.is_err(), done.map(|r| r.outcome.notices.len()));
                audits.push(a);
                continue;
            }
            Err(e) => panic!("{case}: {e}"),
        };
        let a = audit_part_change(&mut s, "Update library", case, &plan);
        if case.contains("wider") {
            grows_in_place(&a, &homes);
        }
        audits.push(a);
    }
    // An unused part: nothing follows.
    {
        let mut s = common::sample();
        let (_, own) = own_part(&s, "EW-GEN-MCB-1", "OWN-UNUSED", |_| {});
        embed(&mut s, vec![own]);
        let doc = next_version(&s, "OWN-UNUSED", |d| {
            d["description"] = json!({"en": "Unused breaker"})
        });
        let plan = s.update_from_documents(&[doc], &[]).expect("a plan");
        audits.push(audit_part_change(
            &mut s,
            "Update library",
            "a part no device uses",
            &part_change!(plan, Some(plan.derived.clone())),
        ));
    }
    // Save of a part only in this project.
    let saves: [(&str, &str, &str, &str); 4] = [
        (
            "wider, its rail's items pushed",
            "EW-GEN-MCB-1",
            "mech.width",
            "54",
        ),
        (
            "a terminal wider, its strip grows",
            "EW-GEN-TRM-1",
            "mech.width",
            "10",
        ),
        ("another rating", "EW-GEN-MCB-1", "tech:rated_current", "10 A"),
        (
            "pin 2 renamed under its wire",
            "EW-GEN-MCB-1",
            "pieces[0].pins[1]",
            "N",
        ),
    ];
    for (case, number, field, value) in saves {
        let mut s = common::colleague_sample();
        let homes = homes(&s, number);
        let mut sheet = s.part_draft(held(&s, number)).expect("its sheet");
        s.set_draft_field(&mut sheet, field, value)
            .unwrap_or_else(|e| panic!("{field}: {e:?}"));
        let plan = s.part_edit_plan(&sheet).expect("a plan");
        if case.contains("wider") {
            assert!(plan.moves && plan.asks_first(), "{case}: {:?}", plan.cabinet);
        }
        let a = audit_part_change(&mut s, "Save of a part", case, &part_change!(plan, None));
        if case.contains("wider") {
            grows_in_place(&a, &homes);
        }
        audits.push(a);
    }
    // Two breakers side by side on one rail that use the part, made five times as wide (18 to 90 mm: more than the
    // room the first has after it since it took this part) by Update library and by Save: the first grows where it
    // stands, the second is pushed by it and is said to move, by how far its place moved (its clip point moved
    // further, by half of what it grew itself).
    for save in [false, true] {
        let mut s = if save {
            common::colleague_sample()
        } else {
            common::sample()
        };
        let (first, second) = two_breakers(&mut s, false);
        let (first, second) = {
            let q = s.query();
            (ew_derive::short_tag(&q, first), ew_derive::short_tag(&q, second))
        };
        let case = "two on one rail wider, the second pushed";
        let a = if save {
            let mut sheet = s.part_draft(held(&s, "EW-GEN-MCB-1")).expect("its sheet");
            s.set_draft_field(&mut sheet, "mech.width", "90")
                .expect("a width");
            let plan = s.part_edit_plan(&sheet).expect("a plan");
            audit_part_change(&mut s, "Save of a part", case, &part_change!(plan, None))
        } else {
            let doc = next_version(&s, "EW-GEN-MCB-1", |d| d["mech"]["width"] = json!(90_000_000));
            let plan = s.update_from_documents(&[doc], &[]).expect("a plan");
            let plan = part_change!(plan, Some(plan.derived.clone()));
            audit_part_change(&mut s, "Update library", case, &plan)
        };
        assert!(
            a.moved_by(&first).is_none()
                && a.moved_by(&second)
                    .is_some_and(|by| (1..=72_000_000).contains(&by)),
            "{first} grows where it stands, {second} is pushed by at most the 72 mm it grew: {:?}",
            a.moved
        );
        audits.push(a);
    }
    verdict(audits);
}

/// The sample with a part of his own (a copy of the breaker) added to -102F1 and placed by itself on -102F1's rail:
/// the session and the copy's number. No device uses it as its main part.
fn sample_with_an_added_part_on_a_rail() -> (Session, &'static str) {
    let mut s = common::sample();
    let (own, doc) = own_part(&s, "EW-GEN-MCB-1", "OWN-ADDED", |_| {});
    embed(&mut s, vec![doc]);
    let f1 = device(&s, "-102F1");
    let rail = {
        let q = s.query();
        rail_items_of(&q, Id::from_uuid(f1)).expect("on a rail").1
    };
    let mut uses = serde_json::to_value(&s.query().devices().get(Id::from_uuid(f1)).expect("-102F1").parts)
        .expect("its uses");
    uses.as_array_mut()
        .expect("a list")
        .push(json!({"part": {"copy": own.to_string()}, "qty": "1", "added": 1}));
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1.to_string()], "path": "parts", "value": uses}),
    );
    common::run_cmd(
        &mut s,
        "layout.place",
        json!({"device": f1.to_string(), "part": own.to_string(), "added": 1,
            "carrier": {"carrier": rail.as_uuid().to_string()}, "pose": common::rail_at(100), "mode": "free"}),
    );
    (s, "OWN-ADDED")
}

/// A part a device uses as an added part, placed by itself on a rail, made three times as wide (18 to 54 mm) by
/// Update library and by Save: the items after it on its rail are pushed, and both say so and ask first. Its main
/// part keeps its size, which alone was read.
#[test]
fn an_added_part_made_wider_says_what_moves_on_its_rail() {
    let mut audits = Vec::new();
    {
        let (mut s, number) = sample_with_an_added_part_on_a_rail();
        let doc = next_version(&s, number, |d| d["mech"]["width"] = json!(54_000_000));
        let plan = s.update_from_documents(&[doc], &[]).expect("a plan");
        assert!(plan.moves && plan.asks_first(), "{:?}", plan.cabinet);
        audits.push(audit_part_change(
            &mut s,
            "Update library",
            "an added part wider, its rail's items pushed",
            &part_change!(plan, Some(plan.derived.clone())),
        ));
    }
    {
        let (mut s, number) = sample_with_an_added_part_on_a_rail();
        let mut sheet = s.part_draft(held(&s, number)).expect("its sheet");
        s.set_draft_field(&mut sheet, "mech.width", "54")
            .expect("a width");
        let plan = s.part_edit_plan(&sheet).expect("a plan");
        assert!(plan.moves && plan.asks_first(), "{:?}", plan.cabinet);
        audits.push(audit_part_change(
            &mut s,
            "Save of a part",
            "an added part wider, its rail's items pushed",
            &part_change!(plan, None),
        ));
    }
    verdict(audits);
}

/// The test rail's three strips ([`common::strips_on_a_test_rail`]) with -102F1 after them, at 170 mm (its footprint
/// 161 to 179 mm), and a part added to it (a copy of its breaker) placed by itself beside it, at 190 mm; then the
/// terminals made wider by Update library (10 mm): the strips grow and push both of -102F1's placements, and the
/// sentence of what moves names -102F1 once. It named it once for each placement.
#[test]
fn a_device_pushed_with_its_added_part_is_named_once() {
    let (mut s, rail) = common::strips_on_a_test_rail();
    let (own, doc) = own_part(&s, "EW-GEN-MCB-1", "OWN-ADDED", |_| {});
    embed(&mut s, vec![doc]);
    let f1 = device(&s, "-102F1");
    let placement = common::placement_of(&s, "-102F1");
    common::run_cmd(
        &mut s,
        "layout.move",
        json!({"placement": placement, "carrier": {"carrier": rail}, "pose": common::rail_at(1700)}),
    );
    let mut uses = serde_json::to_value(&s.query().devices().get(Id::from_uuid(f1)).expect("-102F1").parts)
        .expect("its uses");
    uses.as_array_mut()
        .expect("a list")
        .push(json!({"part": {"copy": own.to_string()}, "qty": "1", "added": 1}));
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1.to_string()], "path": "parts", "value": uses}),
    );
    common::run_cmd(
        &mut s,
        "layout.place",
        json!({"device": f1.to_string(), "part": own.to_string(), "added": 1,
            "carrier": {"carrier": rail.as_uuid().to_string()}, "pose": common::rail_at(1900), "mode": "free"}),
    );
    let doc = next_version(&s, "EW-GEN-TRM-1", |d| d["mech"]["width"] = json!(10_000_000));
    let plan = s.update_from_documents(&[doc], &[]).expect("a plan");
    let said: Vec<String> = (plan.cabinet.iter())
        .filter(|t| t.key() == "replace-moves")
        .map(|t| t.english())
        .collect();
    let a = audit_part_change(
        &mut s,
        "Update library",
        "terminals wider, a device and its added part pushed",
        &part_change!(plan, Some(plan.derived.clone())),
    );
    assert!(
        a.moved.iter().filter(|(t, _)| t == "-102F1").count() == 2
            && said.iter().all(|t| t.matches("-102F1").count() == 1),
        "{said:?}: {:?}",
        a.moved
    );
    verdict(vec![a]);
}

/// -102F1 alone on the test rail ([`common::strips_on_a_test_rail`], at 300 mm, nothing near it), with a part of his
/// own made three times as wide by Save (18 to 54 mm), where its place on the rail is the point it is clipped on:
/// turned 180° on the rail, where it keeps that point and grows to both sides, and of a size not known before (its part
/// without a width), where it takes one around that point. Its edge towards the rail's start goes back, but it stands
/// where it stood and is not said to move.
#[test]
fn a_device_that_keeps_its_clip_point_is_not_said_to_move() {
    let turned = json!({"t": [300_000_000, 0, 0], "q": [0, 0, 0, 1_000_000_000]});
    // Each case: its pose on the rail, and whether its part has no width.
    for (case, pose, no_width) in [
        ("turned 180°", turned, false),
        ("of a size not known before", common::rail_at(3000), true),
    ] {
        let (mut s, rail) = common::strips_on_a_test_rail();
        let (own, doc) = own_part(&s, "EW-GEN-MCB-1", "OWN-MCB", |d| {
            if no_width {
                d["mech"].as_object_mut().expect("its sizes").remove("width");
            }
        });
        embed(&mut s, vec![doc]);
        let f1 = device(&s, "-102F1");
        common::run_cmd(
            &mut s,
            "fields.set",
            json!({"kind": "device", "targets": [f1.to_string()], "path": "parts",
                "value": [{"part": {"copy": own.to_string()}, "qty": "1"}]}),
        );
        let placement = common::placement_of(&s, "-102F1");
        common::run_cmd(
            &mut s,
            "layout.move",
            json!({"placement": placement, "carrier": {"carrier": rail}, "pose": pose}),
        );
        let stands = |s: &Session| {
            let q = s.query();
            let edge = rail_items_of(&q, Id::from_uuid(f1)).expect("on the rail").0.s0;
            (
                q.table::<Placement>().get(placement).expect("placed").pose.t,
                edge,
            )
        };
        let was = stands(&s);
        let mut sheet = s.part_draft(held(&s, "OWN-MCB")).expect("its sheet");
        s.set_draft_field(&mut sheet, "mech.width", "54")
            .expect("a width");
        let plan = s.part_edit_plan(&sheet).expect("a plan");
        let said: Vec<String> = plan.cabinet.iter().map(|t| t.english()).collect();
        let done = match s.execute(&plan.command) {
            Err(ew_api::CmdError::NeedsPreview { .. }) => s.preview(&plan.command).and_then(|p| s.commit(p)),
            other => other,
        };
        done.unwrap_or_else(|e| panic!("{case}: {e}"));
        let now = stands(&s);
        assert!(
            now.0 == was.0 && now.1 < was.1 && !plan.cabinet.iter().any(|t| t.key() == "replace-moves"),
            "{case}: {was:?} -> {now:?}, {said:?}"
        );
    }
}

/// The test rail's strips ([`common::strips_on_a_test_rail`]) with -102F1 after them, turned 180° on the rail and
/// clipped on at 165 mm (its 18 mm from 156 to 174 mm, clear of -X1031's end bracket, which ends at 153.6 mm), with a
/// part of his own, a copy of its breaker. Three times as wide (54 mm), it grows to both sides of that point where it
/// stands: over the bracket and over -X1031, which ends at 143.6 mm. The session, the part's number and -102F1.
fn turned_beside_a_strip() -> (Session, &'static str, Vec<Uuid>) {
    let (mut s, rail) = common::strips_on_a_test_rail();
    let (own, doc) = own_part(&s, "EW-GEN-MCB-1", "OWN-MCB", |_| {});
    embed(&mut s, vec![doc]);
    let f1 = device(&s, "-102F1");
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1.to_string()], "path": "parts",
            "value": [{"part": {"copy": own.to_string()}, "qty": "1"}]}),
    );
    let placement = common::placement_of(&s, "-102F1");
    common::run_cmd(
        &mut s,
        "layout.move",
        json!({"placement": placement, "carrier": {"carrier": rail},
            "pose": {"t": [165_000_000, 0, 0], "q": [0, 0, 0, 1_000_000_000]}}),
    );
    (s, "OWN-MCB", vec![f1])
}

/// The test rail's -X1031 moved to the rail's end (at 432 mm: its 26 mm and its end bracket end at 468 mm of the
/// rail's 470), its terminals of the starter part given a part of his own, a copy of it. Made wider, they take the
/// strip past the rail's end, and it pushes nothing. The session, the part's number and those terminals.
fn a_strip_at_its_rails_end() -> (Session, &'static str, Vec<Uuid>) {
    let (mut s, rail) = common::strips_on_a_test_rail();
    let placement = common::placement_of(&s, "-X1031");
    common::run_cmd(
        &mut s,
        "layout.move",
        json!({"placement": placement, "carrier": {"carrier": rail}, "pose": common::rail_at(4320)}),
    );
    let (own, doc) = own_part(&s, "EW-GEN-TRM-1", "OWN-TRM", |_| {});
    embed(&mut s, vec![doc]);
    let strip = device(&s, "-X1031");
    let from = held(&s, "EW-GEN-TRM-1");
    let terminals: Vec<Uuid> = {
        let q = s.query();
        (s.part_users(from).into_iter())
            .map(|(d, _)| d)
            .filter(|d| {
                let terminal = q.devices().get(Id::from_uuid(*d));
                terminal.and_then(|x| x.aspects.terminal.as_ref().map(|t| t.strip.as_uuid())) == Some(strip)
            })
            .collect()
    };
    assert!(!terminals.is_empty(), "-X1031 has terminals of the starter part");
    let target = PartTarget::Devices {
        devices: terminals.clone(),
        mode: AssignMode::Replace { from, added: None },
    };
    let plan = s
        .replace_plan(&target, &PartPick::Held(own), false)
        .expect("a plan");
    s.execute(&plan.command).expect("its terminals take the part");
    (s, "OWN-TRM", terminals)
}

/// A part that grows where its device stands and leaves the layout wrong, though nothing moves: a device turned 180°
/// on its rail, which is not pushed and grows over the strip beside it (the next check reports EW-LAY-006), and a
/// strip at its rail's end whose terminals get wider (EW-LAY-010). By Save, by Update library and by Replace, the
/// preview names the overlap or the thing past the rail's end, never that nothing on the layout moves, Save and
/// Update ask first, and what is said is what the check then finds. It said "Nothing on the layout moves" and Save
/// did not ask.
#[test]
fn a_part_that_grows_into_a_fault_says_so_and_asks() {
    type Setup = fn() -> (Session, &'static str, Vec<Uuid>);
    // Each case: its set-up, the width in millimetres its part gets, and how the sentence that names the fault begins.
    let cases: [(&str, Setup, i64, &str); 2] = [
        (
            "a device turned 180° grows over the strip beside it",
            turned_beside_a_strip,
            54,
            "-102F1 overlaps -X1031.",
        ),
        (
            "a strip at its rail's end grows past it",
            a_strip_at_its_rails_end,
            20,
            "-X1031 stands past the end of ",
        ),
    ];
    let mut audits = Vec::new();
    for (case, setup, width, names) in cases {
        for way in ["Save of a part", "Update library", "Replace part"] {
            let (mut s, number, devices) = setup();
            let wider = |d: &mut Value| d["mech"]["width"] = json!(width * 1_000_000);
            // Whether Save or Update asks first, and no line says that nothing moves.
            let asks = |asks_first: bool, layout: &[ew_api::Text]| {
                asks_first && layout.iter().all(|t| t.key() != "replace-layout-same")
            };
            let (asked, mut a) = match way {
                "Save of a part" => {
                    let mut sheet = s.part_draft(held(&s, number)).expect("its sheet");
                    s.set_draft_field(&mut sheet, "mech.width", &width.to_string())
                        .expect("a width");
                    let plan = s.part_edit_plan(&sheet).expect("a plan");
                    let asked = asks(plan.moves && plan.asks_first(), &plan.cabinet);
                    (
                        asked,
                        audit_part_change(&mut s, way, case, &part_change!(plan, None)),
                    )
                }
                "Update library" => {
                    let doc = next_version(&s, number, wider);
                    let plan = s.update_from_documents(&[doc], &[]).expect("a plan");
                    let asked = asks(plan.moves && plan.asks_first(), &plan.cabinet);
                    let plan = part_change!(plan, Some(plan.derived.clone()));
                    (asked, audit_part_change(&mut s, way, case, &plan))
                }
                _ => {
                    let from = held(&s, number);
                    let (grown, doc) = own_part(&s, number, "OWN-GROWN", wider);
                    embed(&mut s, vec![doc]);
                    let target = PartTarget::Devices {
                        devices: devices.clone(),
                        mode: AssignMode::Replace { from, added: None },
                    };
                    let plan = s
                        .replace_plan(&target, &PartPick::Held(grown), false)
                        .expect("a plan");
                    let asked = asks(true, &plan.layout);
                    (
                        asked,
                        audit_replace(&mut s, case, &devices, from, &PartPick::Held(grown), false),
                    )
                }
            };
            a.says(
                "it asks first where it is a question, and no line says that nothing moves",
                asked,
                asked,
            );
            let named = a.faults.iter().any(|line| line.starts_with(names));
            a.says(format!("a line begins: {names}"), named, a.faults.clone());
            audits.push(a);
        }
    }
    verdict(audits);
}

/// The sizes of the sample's cabinet -UC1's surfaces, by kind, as they are stored.
fn cabinet_sizes(s: &Session) -> Vec<String> {
    let q = s.query();
    let mut out: Vec<String> = (q.table::<ew_schema::MountingSurface>().iter())
        .map(|(_, m)| format!("{:?} {:?}", m.kind, ew_derive::layout::sheet_size(m)))
        .collect();
    out.sort();
    out
}

/// The outlines folio 902 draws (the plate's page of -UC1), each as its bounds on the page.
fn outlines_902(s: &Session) -> Vec<ew_units::Rect> {
    let q = s.query();
    let page = (q.get::<ew_derive::PageOrder>(()).entries.iter())
        .find(|e| e.folio == "902")
        .map(|e| e.page)
        .expect("folio 902");
    let list = std::sync::Arc::clone(&ew_api::output::page_layer(&q, page, ew_dl::Layer::Surface).list);
    (list.items.iter())
        .filter_map(|i| {
            ew_dl::DisplayList {
                items: vec![i.clone()],
            }
            .bounds()
        })
        .collect()
}

/// The rectangle (0, 0)–(`w`, `h`) mm of the plate's frame as folio 902 draws it.
fn on_902(s: &Session, (w, h): (i64, i64)) -> ew_units::Rect {
    let mm = |v: i64| ew_units::Nm(v * 1_000_000);
    let r = ew_units::Rect::from_points(ew_units::Pt2::ORIGIN, ew_units::Pt2::new(mm(w), mm(h)));
    (s.panel_tables("902").expect("902's view").projection)
        .rect(r)
        .expect("in range")
}

/// The sample's cabinet -UC1 given a cabinet of his own (800 × 1000 mm, its plate 760 × 960 mm), then the plate's part
/// and the cabinet's part saved smaller: each Save says what follows the part and asks first (of the plate's part, that
/// the cabinet stays as it is; of the cabinet's, that its outline and what is measured by it follow the part while
/// its plate, doors and walls keep their sizes), the stored surfaces keep their sizes and the plate's page still draws
/// the plate the cabinet has (760 × 960 mm, not the part's 360 × 460); Change its cabinet… then gives the cabinet the
/// part's new sizes, as it gives any cabinet.
#[test]
fn a_cabinet_part_saved_with_other_sizes_leaves_the_cabinet_and_says_so() {
    let mut audits = Vec::new();
    let mut s = common::sample();
    let larger = crate::enclosure_set_part::cabinet(&mut s, "OWN-CAB-L", (800, 1000, 300), (760, 960));
    audits.push(audit_enclosure(&mut s, "a larger cabinet of his own", larger));
    let set = cabinet_sizes(&s);
    assert!(
        outlines_902(&s).contains(&on_902(&s, (760, 960))),
        "the plate as set"
    );
    for (case, number, sizes, says) in [
        (
            "its plate's part smaller",
            "OWN-CAB-L-MP",
            [
                ("sections.mounting_plate.width", "360"),
                ("sections.mounting_plate.height", "460"),
            ],
            "-UC1 stays as it is",
        ),
        (
            "its cabinet's part smaller",
            "OWN-CAB-L",
            [
                ("sections.enclosure.width", "400"),
                ("sections.enclosure.height", "500"),
            ],
            "The outline of -UC1 and what is measured by it",
        ),
    ] {
        let mut sheet = s.part_draft(held(&s, number)).expect("its sheet");
        for (field, value) in sizes {
            s.set_draft_field(&mut sheet, field, value)
                .unwrap_or_else(|e| panic!("{field}: {e:?}"));
        }
        let plan = s.part_edit_plan(&sheet).expect("a plan");
        let said: Vec<String> = plan.cabinet.iter().map(|t| t.english()).collect();
        assert!(
            said.iter().any(|t| t.starts_with(says))
                && said.iter().any(|t| t.contains("Change its cabinet…"))
                && plan.asks_first(),
            "{case}: {said:?}"
        );
        audits.push(audit_part_change(
            &mut s,
            "Save of a part",
            case,
            &part_change!(plan, None),
        ));
        assert_eq!(cabinet_sizes(&s), set, "{case}: the surfaces keep their sizes");
        let drawn = outlines_902(&s);
        assert!(
            drawn.contains(&on_902(&s, (760, 960))) && !drawn.contains(&on_902(&s, (360, 460))),
            "{case}: the plate's page draws the plate it has"
        );
    }
    audits.push(audit_enclosure(
        &mut s,
        "the same cabinet, its sizes changed",
        larger,
    ));
    assert_ne!(
        cabinet_sizes(&s),
        set,
        "Change its cabinet… gives it the new sizes"
    );
    assert!(
        outlines_902(&s).contains(&on_902(&s, (360, 460))),
        "the plate as set now"
    );
    verdict(audits);
}

/// The update card of a part of his own made 3-pole says each change in words a person reads: no line whose value
/// reads the same before and after ("not given → not given"), no member's path ("function_template"), no reason the
/// pieces' lines and the drawing's line say already; what the pages draw anew is the drawing's line.
#[test]
fn the_update_card_of_a_part_of_his_own_made_3_pole_says_no_path_and_no_same_value() {
    let mut s = common::sample();
    let (own, doc) = own_part(&s, "EW-GEN-MCB-1", "OWN-MCB-UPD", |_| {});
    embed(&mut s, vec![doc]);
    let target = PartTarget::Devices {
        devices: vec![device(&s, "-102F1")],
        mode: AssignMode::Replace {
            from: held(&s, "EW-GEN-MCB-1"),
            added: None,
        },
    };
    let cmd = s
        .part_pick_command(&target, &PartPick::Held(own))
        .expect("a command");
    s.execute(&cmd).expect("replaced");
    let mcb3 = mcb3_pieces(&s);
    let doc = next_version(&s, "OWN-MCB-UPD", |d| {
        d["function_template"] = mcb3.0.clone();
        d["cp_pattern"] = mcb3.1.clone();
    });
    let plan = s.update_from_documents(&[doc], &[]).expect("a plan");
    assert!(plan.drawn.iter().any(|(_, c)| c.anew), "{:?}", plan.drawn);
    let lines: Vec<String> = (plan.copies.iter())
        .flat_map(|c| &c.summary)
        .map(ew_api::Text::english)
        .collect();
    for l in &lines {
        let same = l
            .split_once(" → ")
            .is_some_and(|(was, is)| was.ends_with(&format!(": {is}")));
        assert!(!same, "a value that reads the same: {l}");
        assert!(
            !l.contains('_') && !l.contains("template"),
            "a member's path or name: {l}"
        );
    }
}

// -----------------------------------------------------------------------------------------------------------------
// The counts the shell words from a preview: Update library's sentence after Apply, the Find card's records.

/// The hash of every held part copy, by copy ID.
fn part_hashes(s: &Session) -> BTreeMap<Uuid, String> {
    (s.query().parts().iter())
        .map(|(id, c)| (id.as_uuid(), c.sha256.to_string()))
        .collect()
}

/// A preview of `library.update` compared with its commit: the library copies the sentence after Apply says it updated
/// ([`ew_api::copies_updated`]) against the held part copies whose hash is another after it. Also the records the
/// difference holds, which the sentence once counted instead.
fn audit_updated_copies(s: &mut Session, case: &str, cmd: &AnyCommand) -> (Audit, usize) {
    let mut a = Audit::new("Update library's sentence", case);
    let p = s.preview(cmd).unwrap_or_else(|e| panic!("{case}: {e}"));
    let (said, records) = (ew_api::copies_updated(&p), p.diff().len());
    // The copies the card's Changes list holds, one line each: the records of those copies, no record under one.
    let mut listed = ew_api::updated_copies(&p);
    listed.sort();
    let lines = s
        .preview_entities(&p)
        .iter()
        .filter(|e| listed.contains(&e.id))
        .count();
    let before = part_hashes(s);
    if records > 0 {
        s.commit(p).expect("the update commits");
    }
    let after = part_hashes(s);
    let mut did: Vec<Uuid> = (before.iter())
        .filter(|(id, hash)| after.get(*id) != Some(*hash))
        .map(|(id, _)| *id)
        .collect();
    did.sort();
    a.says(
        format!("{said} library copies updated"),
        said == did.len(),
        did.len(),
    );
    a.says(
        format!("the copies {listed:?}"),
        listed == did && lines == did.len(),
        &did,
    );
    (a, records)
}

/// Update library's sentence counts the library copies the update changed, as a person updates them: not the records
/// under a copy (a part drawn otherwise changes its functions and representations too) and not a copy the update left
/// as it is.
#[test]
fn a_library_update_says_the_copies_it_changed() {
    let mut audits = Vec::new();
    let new_rating = |d: &mut Value| {
        d["tech_data"] = json!([{"key": "characteristic", "value": "C"},
            {"key": "rated_current", "value": {"value": "10", "unit": "A"}}]);
    };
    // One copy whose update changes only the copy; the same copy drawn otherwise, which changes records under it.
    let mut counted = Vec::new();
    for (case, other_symbol) in [("another rating", false), ("drawn otherwise", true)] {
        let mut s = common::sample();
        let mcb3 = mcb3_pieces(&s);
        let doc = next_version(&s, "EW-GEN-MCB-1", |d| {
            if other_symbol {
                d["function_template"] = mcb3.0.clone();
                d["cp_pattern"] = mcb3.1.clone();
            } else {
                new_rating(d);
            }
        });
        let plan = s
            .update_from_documents(&[doc], &[])
            .unwrap_or_else(|e| panic!("{case}: {e}"));
        let (a, records) = audit_updated_copies(&mut s, case, &plan.command);
        counted.push((case, records, plan.copies.len()));
        audits.push(a);
    }
    // The count is the copies of the plan, and the drawn-otherwise case is one where the records are more than the copy.
    assert_eq!(counted[0].2, 1, "{counted:?}");
    assert!(
        counted[1].1 > counted[1].2,
        "a part drawn otherwise changes records beyond its copy: {counted:?}"
    );
    // A copy updated to itself changes nothing: the sentence says none, not one.
    let mut s = common::sample();
    let doc = {
        let q = s.query();
        let c = (q.parts().iter())
            .find(|(_, c)| c.item.part_number.as_str() == "EW-GEN-MCB-1")
            .map(|(_, c)| ew_schema::LibDocument::Part((**c).clone()))
            .expect("EW-GEN-MCB-1 is held");
        serde_json::to_value(c).expect("JSON")
    };
    let cmd = AnyCommand {
        name: "library.update".into(),
        params: json!({"copies": [doc]}),
    };
    let (a, records) = audit_updated_copies(&mut s, "a copy updated to itself", &cmd);
    assert_eq!(records, 0, "nothing changes");
    audits.push(a);
    verdict(audits);
}

// -----------------------------------------------------------------------------------------------------------------
// The cards of a bulk command: Renumber wires, renumbering devices and pages, the Fix of a finding.

/// A bulk card's preview (`Session::preview`) compared with its commit: the records it lists
/// (`Session::preview_entities`), the derived values it says change (`Session::derived_diff`), each wire whose number
/// changes by its two ends (`Session::preview_wire_ends`) and, for Renumber wires, its lead's counts
/// (`Session::renumber_wires_counts`: the numbers that change and the wire markers with them).
fn audit_card(s: &mut Session, preview: &str, case: &str, cmd: &AnyCommand) -> Audit {
    let mut a = Audit::new(preview, case);
    let p = s
        .preview(cmd)
        .unwrap_or_else(|e| panic!("{preview} ({case}): {e}"));
    let entities = s.preview_entities(&p);
    let derived = s.derived_diff(&p);
    let counts = s.renumber_wires_counts(&p);
    let folios = s.preview_folios(&p);
    // Each wire whose number changes, by its two ends (`Session::preview_wire_ends`, the Renumber wires card's rows).
    let wires: Vec<Uuid> = derived.wires.iter().map(|w| w.key.as_uuid()).collect();
    let ends = s.preview_wire_ends(&p, &wires);
    let (before, model) = (Seen::of(s), s.world().model.clone());
    s.commit(p).expect("the card's Apply commits");
    let after = Seen::of(s);
    entities_hold(&mut a, &entities, &model, &s.world().model);
    derived_holds(&mut a, &derived, &before, &after);
    let q = s.query();
    let set = q.get::<ew_derive::WireRecordSet>(());
    for (w, said) in derived.wires.iter().zip(&ends) {
        let did = (set.iter().find(|r| r.wire.id == w.key))
            .map(|r| [0, 1].map(|i| ew_derive::end_label(&q, r, r.wire.ends[i].cp)));
        a.says(
            format!("wire {} runs {said:?}", w.after),
            said.is_some() && *said == did,
            &did,
        );
    }
    if let Some((in_scope, changed, markers)) = counts {
        let numbers: BTreeSet<Id<Connection>> = (before.numbers.iter())
            .filter(|(w, n)| after.numbers.get(*w).is_some_and(|m| m != *n))
            .map(|(w, _)| *w)
            .collect();
        a.says(
            format!("{changed} numbers change"),
            changed == numbers.len(),
            numbers.len(),
        );
        let marked = (before.markers.iter())
            .filter(|(k, m)| numbers.contains(&k.0) && after.markers.get(*k).is_some_and(|n| n != *m))
            .count();
        a.says(
            format!("{markers} wire markers change"),
            markers == marked,
            marked,
        );
        a.says(
            format!("{} keep their number", in_scope.saturating_sub(changed)),
            in_scope >= changed,
            in_scope,
        );
    }
    // The folios the card names for each page.
    let q = s.query();
    let now: Vec<(Uuid, String)> = (q.get::<ew_derive::PageOrder>(()).entries.iter())
        .filter_map(|e| match e.page {
            ew_derive::PageRef::Drawn(p) => Some((p.as_uuid(), e.folio.clone())),
            _ => None,
        })
        .collect();
    a.says("the folios of the pages", folios == now, &now);
    a
}

/// The carrier of the sample's wire printed `number`.
fn wire(s: &Session, number: &str) -> Uuid {
    s.wire_numbers()
        .into_iter()
        .find(|(_, n)| n == number)
        .map(|(w, _)| w)
        .unwrap_or_else(|| panic!("no wire {number}"))
}

/// Renumber wires on page 102 of the sample: as drawn (nothing follows), after a wire before others is deleted (those
/// after it close the gap), with a number typed by hand inside the page's range, left as it is and taken with the
/// others; Renumber devices of the project with a tag typed by hand; Renumber pages of section 1 with a gap.
#[test]
fn the_bulk_cards_say_what_their_apply_does() {
    let mut audits = Vec::new();
    let page = |s: &Session, folio: &str| s.page_tables(folio).expect("a drawn page").page.to_string();
    let renumber = |s: &Session, frozen: bool| AnyCommand {
        name: "numbering.renumber_wires".into(),
        params: json!({"scope": {"pages": [page(s, "102")]}, "include_frozen": frozen}),
    };
    // As drawn: nothing follows.
    let mut s = common::sample();
    let cmd = renumber(&s, false);
    audits.push(audit_card(&mut s, "Renumber wires", "nothing follows", &cmd));
    // A wire before the others deleted.
    let mut s = common::sample();
    let gone = wire(&s, "102.2");
    common::run_cmd(
        &mut s,
        "edit.delete",
        json!({"targets": [{"kind": "connection", "id": gone.to_string()}]}),
    );
    let cmd = renumber(&s, false);
    audits.push(audit_card(&mut s, "Renumber wires", "a gap closed", &cmd));
    // A number typed by hand inside the range: left, then taken.
    for (case, frozen) in [
        ("a number typed by hand, left", false),
        ("a number typed by hand, taken", true),
    ] {
        // 102.4 deleted, its number typed on 102.8: a number by hand inside the range the others take.
        let mut s = common::sample();
        let gone = wire(&s, "102.4");
        common::run_cmd(
            &mut s,
            "edit.delete",
            json!({"targets": [{"kind": "connection", "id": gone.to_string()}]}),
        );
        let typed = wire(&s, "102.8");
        common::run_cmd(
            &mut s,
            "fields.set",
            json!({"kind": "connection", "targets": [typed.to_string()], "path": "number", "value": {"frozen": "102.4"}}),
        );
        let cmd = renumber(&s, frozen);
        audits.push(audit_card(&mut s, "Renumber wires", case, &cmd));
    }
    // Renumber devices of the project, one tag typed by hand.
    let mut s = common::sample();
    let f1 = device(&s, "-102F1");
    common::run_cmd(
        &mut s,
        "fields.set",
        json!({"kind": "device", "targets": [f1.to_string()], "path": "tag.counter", "value": 7}),
    );
    let cmd = AnyCommand {
        name: "numbering.renumber".into(),
        params: json!({"scope": "project", "options": {"only_nonconforming": false}}),
    };
    audits.push(audit_card(
        &mut s,
        "Renumber devices",
        "a counter typed by hand",
        &cmd,
    ));
    // Renumber pages of section 1 from 110 in steps of 3.
    let mut s = common::sample();
    let section = s
        .query()
        .sections()
        .iter()
        .find(|(_, x)| x.number == 1)
        .map(|(id, _)| id.as_uuid())
        .expect("section 1");
    let cmd = AnyCommand {
        name: "page.renumber".into(),
        params: json!({"scope": {"section": section.to_string()}, "start": 110, "step": 3}),
    };
    audits.push(audit_card(
        &mut s,
        "Renumber pages",
        "a section from 110 in steps of 3",
        &cmd,
    ));
    verdict(audits);
}

// -----------------------------------------------------------------------------------------------------------------
// A paste (the paste tool's label after its preview).

/// The paste tool's label for `fragment` put down on `folio` at `at` once previewed, compared with the `edit.paste` it
/// commits: the symbols, wires and other items it says it puts on the page (`window::paste_counts`), the tags it
/// predicts (the preview's derived tags of the devices it makes) and the notices it shows. Before its first preview
/// the label counts the fragment's records (`ParsedFragment::counts`): named, not compared.
fn audit_paste(s: &mut Session, case: &str, text: &str, folio: &str, at: [i64; 2]) -> Audit {
    let mut a = Audit::new("Paste", case);
    let parsed = ew_api::window::parse_fragment(text).expect("the copy reads");
    a.cannot(
        &format!("the label before its first preview, {:?}", parsed.counts()),
        "it counts what the fragment carries until the paste's preview says what it puts down",
    );
    let cmd = AnyCommand {
        name: "edit.paste".into(),
        params: json!({"page": s.page_tables(folio).expect("a drawn page").page.to_string(), "at": at,
            "fragment": parsed.params}),
    };
    let p = s.preview(&cmd).expect("the paste previews");
    let (symbols, wires, other) = ew_api::window::paste_counts(&p);
    let predicted: BTreeSet<String> = s
        .derived_diff(&p)
        .tags
        .iter()
        .filter(|t| t.before.is_empty())
        .map(|t| t.after.clone())
        .collect();
    let notices = p.outcome().notices.len();
    let before = Seen::of(s);
    let receipt = s.commit(p).expect("the paste commits");
    let after = Seen::of(s);
    let made = |kind: ew_schema::Kind| receipt.created.iter().filter(|k| k.0 == kind).count();
    a.says(
        format!("{symbols} symbols"),
        made(ew_schema::Kind::Representation) == symbols,
        made(ew_schema::Kind::Representation),
    );
    // The wires it puts down end at what it puts down; a wire of the page that a pasted symbol cuts is not one of them.
    let laid = {
        let q = s.query();
        let created: BTreeSet<_> = receipt.created.iter().copied().collect();
        let ours = |e: &ew_schema::Endpoint| match e {
            ew_schema::Endpoint::Cp(f, _) => created.contains(&(ew_schema::Kind::Function, f.cast())),
            ew_schema::Endpoint::Junction(j) => created.contains(&(ew_schema::Kind::Junction, j.cast())),
            ew_schema::Endpoint::Unknown(_) => false,
        };
        (receipt.created.iter())
            .filter(|k| k.0 == ew_schema::Kind::Connection)
            .filter(|k| {
                q.connections()
                    .get(k.1.cast())
                    .is_some_and(|c| ours(&c.a) && ours(&c.b))
            })
            .count()
    };
    a.says(format!("{wires} wires"), laid == wires, laid);
    let items = made(ew_schema::Kind::PageItem) + made(ew_schema::Kind::StructureBox);
    a.says(format!("{other} other items"), items == other, items);
    let tags: BTreeSet<String> = (after.tags.iter())
        .filter(|(d, _)| !before.tags.contains_key(*d))
        .map(|(_, t)| t.clone())
        .filter(|t| !t.is_empty())
        .collect();
    a.says(format!("the tags {predicted:?}"), predicted == tags, &tags);
    a.says(
        format!("{notices} notices"),
        receipt.outcome.notices.len() == notices,
        receipt.outcome.notices.len(),
    );
    a
}

/// -102F1 and -102Q1 of the sample copied: pasted on page 103 (they take its tags), and on page 102 itself, which
/// already holds their tags; a copy of the small project's breaker pasted beside it.
#[test]
fn a_paste_says_what_it_puts_down() {
    let mut audits = Vec::new();
    let reps = |s: &Session, tags: &[&str]| -> Vec<Uuid> {
        let devices: Vec<Uuid> = tags.iter().map(|t| device(s, t)).collect();
        (s.page_tables("102").expect("102").reps.iter())
            .filter(|r| r.device.is_some_and(|d| devices.contains(&d)))
            .map(|r| r.id)
            .collect()
    };
    let at = |text: &str, steps: i64| {
        let f = ew_api::window::parse_fragment(text).expect("reads").params;
        let x = f["anchor"][0].as_i64().unwrap() + steps * 7_937_500;
        [x, f["anchor"][1].as_i64().unwrap()]
    };
    for (case, folio, steps) in [
        ("onto another page", "103", 0),
        ("onto the page that holds its tags", "102", 8),
    ] {
        let mut s = common::sample();
        let text = s
            .copy_fragment(&reps(&s, &["-102F1", "-102Q1"]))
            .expect("copied")
            .text;
        audits.push(audit_paste(&mut s, case, &text, folio, at(&text, steps)));
    }
    let (mut s, f1) = own_project();
    let text = s.copy_fragment(&reps_on_first_page(&s, f1)).expect("copied").text;
    let folio = s.page_labels().first().cloned().expect("a page");
    audits.push(audit_paste(
        &mut s,
        "a part of his own beside itself",
        &text,
        &folio,
        at(&text, 6),
    ));
    // His breaker pasted onto a straight wire of the page between two push buttons: the wire is cut at its pins
    // (`connection_split` adds a connection), which the paste does not put down.
    let (mut s, f1) = own_project();
    let page = common::first_page(&s);
    let button = |s: &mut Session, y: i64| -> Uuid {
        let library = common::library_part(s, "EW-GEN-PB-1");
        let symbol = s
            .starter_symbol_copy("ew.iec.pushbutton-no@qet10")
            .expect("a starter symbol");
        let r = common::run_cmd(
            s,
            "device.place",
            json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [40 * STEP, y * STEP],
                "target": {"from_part": {"part": library.to_string(), "template": 0, "letter": "S"}}}),
        );
        let rep: Id<Representation> = r.outcome.primary.expect("the representation").1.cast();
        s.query().reps().get(rep).expect("placed").functions[0].as_uuid()
    };
    let (top, bottom) = (button(&mut s, 10), button(&mut s, 50));
    common::run_cmd(
        &mut s,
        "connection.draw",
        json!({"a": {"cp": {"function": top.to_string(), "idx": 1}},
            "b": {"cp": {"function": bottom.to_string(), "idx": 0}}, "page": page.to_string(),
            "route": [[40 * STEP, 11 * STEP], [40 * STEP, 50 * STEP]]}),
    );
    let text = s.copy_fragment(&reps_on_first_page(&s, f1)).expect("copied").text;
    let breaker_at = {
        let q = s.query();
        let r = reps_on_first_page(&s, f1)[0];
        let rep = q.reps().get(Id::from_uuid(r)).expect("the breaker's symbol");
        [rep.pos.x.0, rep.pos.y.0]
    };
    let anchor = ew_api::window::parse_fragment(&text).expect("reads").params["anchor"].clone();
    let onto = [
        anchor[0].as_i64().unwrap() + 40 * STEP - breaker_at[0],
        anchor[1].as_i64().unwrap() + 20 * STEP - breaker_at[1],
    ];
    let wires_before = s.query().connections().len();
    let mut a = audit_paste(
        &mut s,
        "a part of his own onto a wire of the page",
        &text,
        &folio,
        onto,
    );
    let cut = s.query().connections().len() - wires_before;
    a.says("the wire it lands on is cut at its pins", cut == 1, cut);
    audits.push(a);
    verdict(audits);
}

// -----------------------------------------------------------------------------------------------------------------
// The Fix of a finding.

/// Each finding of `s` with a fix that is a command, fixed on its own copy of the set-up (`fresh`): the card's records
/// and derived values compared with the commit, and the finding no longer asks for anything after it (it is gone, or
/// stays as an info without a fix). A fix that opens a place of the window, not a command, is named.
fn audit_fixes(fresh: &dyn Fn() -> Session, setup: &str) -> Vec<Audit> {
    let findings: Vec<ew_api::checks::Finding> = fresh()
        .check(&ew_api::checks::FULL, ew_api::checks::CheckMode::Online)
        .findings
        .into_iter()
        .filter(|f| f.is_open() && f.fix.is_some())
        .collect();
    assert!(!findings.is_empty(), "{setup}: a finding with a fix");
    let mut out = Vec::new();
    for f in findings {
        let fix = f.fix.clone().expect("a fix");
        let case = format!("{setup}, {} {}", f.rule, fix.label.english());
        let mut s = fresh();
        let cmd = AnyCommand {
            name: fix.command.clone(),
            params: fix.params.clone(),
        };
        if let Err(ew_api::CmdError::UnknownCommand { .. }) = s.preview(&cmd) {
            let mut a = Audit::new("Fix", &case);
            a.cannot(
                &format!("{} {}", fix.command, fix.label.english()),
                "it opens a place of the window and changes nothing",
            );
            out.push(a);
            continue;
        }
        let mut a = audit_card(&mut s, "Fix", &case, &cmd);
        let still = s
            .check(&ew_api::checks::FULL, ew_api::checks::CheckMode::Online)
            .findings
            .into_iter()
            .find(|g| g.fingerprint == f.fingerprint && g.is_open() && g.fix.is_some());
        a.says(
            format!("{} is fixed", f.subject_english()),
            still.is_none(),
            still.map(|g| g.rule),
        );
        out.push(a);
    }
    out
}

/// The fixes of the sample without its bond B1 (EW-POT-001) and without the door lamp's 0 V wire (EW-POT-009).
#[test]
fn a_fix_does_what_its_finding_says() {
    let without = |keep: &'static dyn Fn(&ew_schema::Record) -> bool| {
        move || {
            let (project, mut records, lib) = common::sample_records();
            records.retain(|r| keep(r));
            common::session_of(project, records, lib)
        }
    };
    let lamp = wire(&common::sample(), "102.9");
    let lamp: &'static Uuid = Box::leak(Box::new(lamp));
    let mut audits = audit_fixes(
        &without(&|r| !matches!(r, ew_schema::Record::Bond(_))),
        "no bond B1",
    );
    let keep: &'static dyn Fn(&ew_schema::Record) -> bool = Box::leak(Box::new(
        move |r: &ew_schema::Record| !matches!(r, ew_schema::Record::Connection(c) if c.id.as_uuid() == *lamp),
    ));
    audits.extend(audit_fixes(&without(keep), "no wire 102.9"));
    verdict(audits);
}

// -----------------------------------------------------------------------------------------------------------------
// A small project with parts of its own.

/// Three steps of the page's connection grid.
const STEP: i64 = 7_937_500;

/// A new project with a breaker of his own (OWN-MCB-1P, made from the starter's 1-pole breaker) drawn on its first
/// page and wired at both pins to a push button each, and his own 3-pole breaker (OWN-MCB-3P) held: the session and
/// the breaker.
fn own_project() -> (Session, Uuid) {
    own_project_with(false)
}

/// [`own_project`], its 1-pole breaker made in Parts for this project alone where `made_here` (`new_part_command`,
/// a part of his own the sheet saves in place, `part.edit_copy`), else a copy of a library of his own.
fn own_project_with(made_here: bool) -> (Session, Uuid) {
    let mut s = common::new_project(4501);
    let page = common::first_page(&s);
    let (one_library, one_doc) = own_part(&s, "EW-GEN-MCB-1", "OWN-MCB-1P", |_| {});
    let (_, three_doc) = own_part(&s, "EW-GEN-MCB-3", "OWN-MCB-3P", |_| {});
    let place = |s: &mut Session, starter: &str, key: &str, part: Option<Uuid>, x: i64| -> Uuid {
        let library = common::library_part(s, starter);
        let copies = s
            .starter_embed_part(library, key)
            .expect("the closure resolves")
            .map_or_else(Vec::new, |e| e.copies);
        let symbol = s.starter_symbol_copy(key).expect("a starter symbol");
        let part = part.unwrap_or(library);
        let before: BTreeSet<Uuid> = s.query().devices().iter().map(|(d, _)| d.as_uuid()).collect();
        common::run_cmd(
            s,
            "device.place",
            json!({"page": page.to_string(), "symbol": symbol.to_string(), "pos": [x, 30 * STEP],
                "target": {"from_part": {"part": part.to_string(), "template": 0, "letter": "F"}},
                "copies": copies}),
        );
        let after: BTreeSet<Uuid> = s.query().devices().iter().map(|(d, _)| d.as_uuid()).collect();
        *after.difference(&before).next().expect("a new device")
    };
    // The starter's breaker's closure first, so that his own, which names its definition, embeds.
    let library = common::library_part(&s, "EW-GEN-MCB-1");
    let closure = s
        .starter_embed_part(library, "ew.iec.mcb-1p@qet10")
        .expect("resolves");
    if let Some(c) = closure {
        let docs: Vec<Value> = c.copies;
        let fndefs: Vec<Value> = docs.into_iter().filter(|d| d["$k"] != "part").collect();
        embed(&mut s, fndefs);
    }
    let one = if made_here {
        let mut d = s.new_part_draft().expect("a new part");
        d.to_library = false;
        for (f, v) in [("part_number", "OWN-MCB-1P"), ("manufacturer", "Acme")] {
            s.set_draft_field(&mut d, f, v)
                .unwrap_or_else(|e| panic!("{f}: {e:?}"));
        }
        if d.pieces.is_empty() {
            d.add_piece();
        }
        for (f, v) in [("pieces[0].what", "ew.fn.mcb-1p"), ("pieces[0].pins", "1,2")] {
            s.set_draft_field(&mut d, f, v)
                .unwrap_or_else(|e| panic!("{f}: {e:?}"));
        }
        let made = s.new_part_command(&d).expect("the new part's command");
        common::run_cmd(&mut s, &made.command.name, made.command.params.clone());
        held(&s, "OWN-MCB-1P")
    } else {
        embed(&mut s, vec![one_doc]);
        one_library
    };
    let breaker = place(
        &mut s,
        "EW-GEN-MCB-1",
        "ew.iec.mcb-1p@qet10",
        Some(one),
        10 * STEP,
    );
    let q = s.query();
    let f = |d: Uuid| {
        q.idx()
            .functions_of_device(Id::from_uuid(d))
            .next()
            .expect("a function")
            .as_uuid()
    };
    let breaker_fn = f(breaker);
    drop(q);
    for (pin, x) in [(0u16, 20), (1, 30)] {
        let button = place(
            &mut s,
            "EW-GEN-PB-1",
            "ew.iec.pushbutton-no@qet10",
            None,
            x * STEP,
        );
        let button_fn = s
            .query()
            .idx()
            .functions_of_device(Id::from_uuid(button))
            .next()
            .expect("a function")
            .as_uuid();
        common::run_cmd(
            &mut s,
            "connection.draw",
            json!({"a": {"cp": {"function": breaker_fn.to_string(), "idx": pin}},
                "b": {"cp": {"function": button_fn.to_string(), "idx": 0}}, "page": page.to_string()}),
        );
    }
    let mcb3_fndefs: Vec<Value> = {
        let library = common::library_part(&s, "EW-GEN-MCB-3");
        s.starter_embed_part(library, "ew.iec.mcb-3p@qet10")
            .expect("resolves")
            .map(|c| c.copies)
            .unwrap_or_default()
            .into_iter()
            .filter(|d| d["$k"] == "fndef")
            .collect()
    };
    if !mcb3_fndefs.is_empty() {
        embed(&mut s, mcb3_fndefs);
    }
    embed(&mut s, vec![three_doc]);
    (s, breaker)
}

/// The representations of device `d`.
fn reps_on_first_page(s: &Session, d: Uuid) -> Vec<Uuid> {
    let q = s.query();
    q.idx()
        .functions_of_device(Id::from_uuid(d))
        .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
        .map(|r| r.as_uuid())
        .collect()
}

/// In the small project, his 1-pole breaker replaced by his 3-pole one, drawn otherwise: the dialog says it is drawn
/// anew, and it is, its two wires on pins 1 and 2.
#[test]
fn the_part_dialog_says_what_replacing_a_part_of_his_own_does() {
    let (mut s, breaker) = own_project();
    let (from, to) = (held(&s, "OWN-MCB-1P"), held(&s, "OWN-MCB-3P"));
    let target = PartTarget::Devices {
        devices: vec![breaker],
        mode: AssignMode::Replace { from, added: None },
    };
    let plan = s
        .replace_plan(&target, &PartPick::Held(to), false)
        .expect("a plan");
    assert!(plan.drawn.as_ref().is_some_and(|d| d.anew), "{:?}", plan.drawn);
    let a = audit_replace(
        &mut s,
        "his own, drawn otherwise",
        &[breaker],
        from,
        &PartPick::Held(to),
        false,
    );
    verdict(vec![a]);
}

// -----------------------------------------------------------------------------------------------------------------
// A copy of pages, another cabinet for an enclosure.

/// The card of a copy of pages (`Session::copy_pages`) compared with its `page.copy`: the page titles the rename
/// changes, and the devices also drawn on pages not copied (their copies draw only what the copied pages draw). Its
/// other lines are named.
fn audit_page_copy(s: &mut Session, case: &str, spec: &ew_api::PageCopySpec) -> Audit {
    let mut a = Audit::new("Copy of pages", case);
    let plan = s.copy_pages(spec).expect("the copy composes");
    let titles_before: BTreeSet<String> = s
        .query()
        .pages()
        .iter()
        .map(|(_, p)| format!("{:?}", p.title))
        .collect();
    let copied: BTreeSet<Uuid> = spec.pages.iter().copied().collect();
    let q = s.query();
    let mut elsewhere: Vec<String> = q
        .devices()
        .iter()
        .filter(|(d, _)| {
            let pages: BTreeSet<Uuid> = (q.idx().functions_of_device(*d))
                .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
                .filter_map(|r| q.reps().get(r).map(|r| r.page.as_uuid()))
                .collect();
            pages.iter().any(|p| copied.contains(p)) && pages.iter().any(|p| !copied.contains(p))
        })
        .map(|(d, _)| ew_derive::short_tag(&q, d))
        .collect();
    drop(q);
    elsewhere.sort_by(|x, y| ew_mltext::natural_cmp(x, y));
    // The copy names the copies of these (`page.copy`'s notice), so it says one where there are any.
    let said = s.preview(&plan.command).is_ok_and(|p| {
        p.outcome()
            .notices
            .iter()
            .any(|n| n.key() == "notice-page-copy-drawn-elsewhere")
    });
    a.says(
        format!("drawn also elsewhere: {said}"),
        said == !elsewhere.is_empty(),
        &elsewhere,
    );
    common::run_cmd(s, &plan.command.name, plan.command.params.clone());
    let titles_after: BTreeSet<String> = s
        .query()
        .pages()
        .iter()
        .map(|(_, p)| format!("{:?}", p.title))
        .collect();
    for (old, new) in &plan.titles {
        let made = titles_after.iter().any(|t| t.contains(new.as_str()))
            && titles_before.iter().any(|t| t.contains(old.as_str()));
        a.says(format!("title {old} becomes {new}"), made, &titles_after);
    }
    a.cannot(
        &format!(
            "the points it continues ({}), the texts it names ({}) and leaves ({})",
            plan.continued.len(),
            plan.texts_named,
            plan.texts_left.len(),
        ),
        "the copy's records do not name their originals; page_copy.rs tests them on the sample by place",
    );
    a
}

/// The card of another cabinet for the sample's enclosure -UC1 (`Session::enclosure_part_plan`) compared with its
/// `layout.enclosure.set_part`: the surfaces whose size changes and their sizes after, and what no longer lies inside
/// its surface (EW-LAY-010).
fn audit_enclosure(s: &mut Session, case: &str, cabinet: Uuid) -> Audit {
    let mut a = Audit::new("Another cabinet", case);
    let enclosure = device(s, "-UC1");
    let plan = s
        .enclosure_part_plan(enclosure, &PartPick::Held(cabinet))
        .expect("a cabinet for an enclosure's device")
        .expect("its plan");
    let outside = |s: &Session| -> BTreeSet<String> {
        s.check(&ew_api::checks::FULL, ew_api::checks::CheckMode::Online)
            .findings
            .iter()
            .filter(|f| f.is_open() && f.rule == "EW-LAY-010")
            .map(|f| format!("{} {:?}", f.subject_english(), f.targets))
            .collect()
    };
    let before = outside(s);
    common::run_cmd(s, &plan.command.name, plan.command.params.clone());
    let new: Vec<String> = outside(s).difference(&before).cloned().collect();
    a.says(
        format!("{} no longer inside", plan.outside.len()),
        plan.outside.len() == new.len(),
        &new,
    );
    let q = s.query();
    let id = q
        .table::<ew_schema::Enclosure>()
        .iter()
        .find(|(_, e)| e.device.as_uuid() == enclosure)
        .map(|(id, _)| id)
        .expect("-UC1");
    let sizes: Vec<String> = ew_derive::layout::surfaces(&q, id)
        .into_iter()
        .filter_map(|f| f.size)
        .map(|(w, h)| format!("{} \u{d7} {} mm", w.0 / 1_000_000, h.0 / 1_000_000))
        .collect();
    for (what, _, then) in &plan.sizes {
        a.says(
            format!("{what} becomes {then}", what = what.english()),
            sizes.iter().any(|s| s == then),
            &sizes,
        );
    }
    a.cannot(
        &format!(
            "the datum corner ({:?}) and the plate kept ({})",
            plan.datum.as_ref().map(ew_api::Text::english),
            plan.plate_kept
        ),
        "enclosure_set_part.rs measures every place from its datum before and after",
    );
    a
}

/// A copy of the sample's pages 101 to 103 renamed (the supply points pair among themselves) and of 104 and 201;
/// -UC1 given a larger cabinet of his own, the same one again (nothing follows), and a smaller one (what lies outside).
#[test]
fn the_copy_and_cabinet_cards_say_what_follows() {
    let mut audits = Vec::new();
    let page = |s: &Session, folio: &str| s.page_tables(folio).expect("a drawn page").page;
    let rename: Vec<(String, String)> = [("1L", "2L"), ("24V", "24V.2"), ("0V", "0V.2"), ("PE", "PE.2")]
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect();
    for (case, folios, rename) in [
        ("three pages renamed", vec!["101", "102", "103"], rename),
        (
            "a page and a page of another kind",
            vec!["104", "201"],
            Vec::new(),
        ),
    ] {
        let (project, records, lib) = common::sample_records();
        let mut s = common::session_of(project, records, lib);
        let spec = ew_api::PageCopySpec {
            pages: folios.iter().map(|f| page(&s, f)).collect(),
            folios: ew_api::CopyFolios::Offset(10),
            structure: Vec::new(),
            rename,
        };
        audits.push(audit_page_copy(&mut s, case, &spec));
    }
    let mut s = common::sample();
    let larger = crate::enclosure_set_part::cabinet(&mut s, "OWN-CAB-L", (800, 1000, 300), (760, 960));
    let smaller = crate::enclosure_set_part::cabinet(&mut s, "OWN-CAB-S", (400, 500, 200), (360, 460));
    audits.push(audit_enclosure(&mut s, "a larger cabinet of his own", larger));
    audits.push(audit_enclosure(&mut s, "the same cabinet again", larger));
    audits.push(audit_enclosure(&mut s, "a smaller cabinet of his own", smaller));
    verdict(audits);
}

/// The part a device of the small project uses drawn otherwise: Update library of his own 1-pole breaker to a version
/// drawn as a 3-pole one, its wires on pins 1 and 2 (it follows), without them (it follows), its pins named anew under
/// the wires (refused); and Save in Parts of the breaker made in this project, its piece made a 3-pole one (it
/// follows).
#[test]
fn a_part_of_his_own_drawn_otherwise_says_what_follows() {
    let mut audits = Vec::new();
    let three = |s: &Session| {
        let q = s.query();
        let c = (q.parts().iter())
            .find(|(_, c)| c.item.part_number.as_str() == "OWN-MCB-3P")
            .map(|(_, c)| c.item.clone())
            .expect("OWN-MCB-3P");
        (
            serde_json::to_value(&c.function_template).unwrap(),
            serde_json::to_value(&c.cp_pattern).unwrap(),
        )
    };
    for (case, unwired, renamed) in [
        ("wired on pins it has", false, false),
        ("unwired", true, false),
        ("wired on pins it lacks", false, true),
    ] {
        let (mut s, breaker) = own_project();
        if unwired {
            let q = s.query();
            let fs: Vec<_> = q.idx().functions_of_device(Id::from_uuid(breaker)).collect();
            let wires: Vec<Value> = (q.connections().iter())
                .filter(|(_, c)| {
                    [&c.a, &c.b]
                        .iter()
                        .any(|e| e.function().is_some_and(|f| fs.contains(&f)))
                })
                .map(|(id, _)| json!({"kind": "connection", "id": id.to_string()}))
                .collect();
            drop(q);
            common::run_cmd(&mut s, "edit.delete", json!({ "targets": wires }));
        }
        let (template, pattern) = three(&s);
        let doc = next_version(&s, "OWN-MCB-1P", |d| {
            d["function_template"] = template.clone();
            d["cp_pattern"] = pattern.clone();
            if renamed {
                for (i, cp) in d["cp_pattern"]
                    .as_array_mut()
                    .expect("pins")
                    .iter_mut()
                    .enumerate()
                {
                    cp["designation"] = json!(format!("L{}", i + 1));
                }
            }
        });
        match s.update_from_documents(std::slice::from_ref(&doc), &[]) {
            Ok(plan) => {
                assert!(!renamed, "{case}: refused before anything is written");
                assert!(
                    plan.drawn.iter().all(|(_, c)| c.anew) && !plan.drawn.is_empty(),
                    "{case}: {:?}",
                    plan.drawn
                );
                audits.push(audit_part_change(
                    &mut s,
                    "Update library",
                    case,
                    &part_change!(plan, Some(plan.derived.clone())),
                ));
            }
            Err(ew_api::ApiError::Cmd(e)) => {
                let mut a = Audit::new("Update library", case);
                a.says("refused", renamed, e.to_string());
                audits.push(a);
            }
            Err(e) => panic!("{case}: {e}"),
        }
    }
    let (mut s, _) = own_project_with(true);
    let copy = held(&s, "OWN-MCB-1P");
    let mut sheet = s.part_draft(copy).expect("its sheet");
    for (f, v) in [
        ("pieces[0].what", "ew.fn.mcb-3p"),
        ("pieces[0].pins", "1,2,3,4,5,6"),
    ] {
        s.set_draft_field(&mut sheet, f, v)
            .unwrap_or_else(|e| panic!("{f}: {e:?}"));
    }
    let plan = s.part_edit_plan(&sheet).expect("a plan");
    assert!(
        plan.drawn.iter().all(|(_, c)| c.anew) && !plan.drawn.is_empty(),
        "{:?} {:?}",
        plan.drawn,
        plan.refused
    );
    audits.push(audit_part_change(
        &mut s,
        "Save of a part",
        "made here, its piece made 3-pole",
        &part_change!(plan, None),
    ));
    verdict(audits);
}
