// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The devices a placed symbol can join (FR-DEV-038): the read behind the Place tool's
//! Join chooser and `place.pick`'s printed tags. A tool never calls the `Session`: the shell's tool host fetches
//! this once per (revision, FnDef) and hands the rows to the chooser.
//!
//! **Joining** is `device.place` with `existing_function` when the device has an unplaced function of the symbol's
//! FnDef (a part's template slot, FR-UI-017), else with `join_device {device, role: aux}`: a slot is filled
//! before a new auxiliary function is made.

use std::cmp::Ordering;

use ew_commands::commands::{JoinClass, fndef_takes_auxiliary};
use ew_derive::{FunctionCps, PageOrder, PageRef, Q, RepAnchorCell, short_tag};
use ew_ids::{Id, Uuid, v5};
use ew_schema::{ContactKind, Device, FnDef, FnRole, Function, FunctionKind, LibRef, Representation};

use crate::Session;

/// Why a typed tag joins nothing ([`Session::join_misfit`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JoinMisfit {
    /// The named device's tag.
    pub tag: String,
    /// Its unplaced functions in words (`solenoid 14`, `NO contact 13-14`); empty when it has none.
    pub free: Vec<String>,
    /// What the symbol's function is, in the same words.
    pub this: String,
}

/// What a symbol drawing one FnDef can join.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct JoinCandidates {
    /// Whether the FnDef can be an auxiliary function: a contact (contact kind NO, NC or change-over), or a function a
    /// device takes as its own whatever its family. The chooser is offered only then.
    pub auxiliary: bool,
    /// The rows: every unplaced function of the FnDef (a slot), by its device's tag in natural order and then by
    /// its slot; then every other device whose family takes auxiliary functions of it (for a function of the second
    /// kind, every device but terminals and strips), in natural tag order.
    pub rows: Vec<JoinCandidate>,
}

/// One device a symbol can join.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JoinCandidate {
    /// The device.
    pub device: Uuid,
    /// The device's tag as a report prints it (`-101K1`; `Tag::short`).
    pub tag: String,
    /// The unplaced function of the FnDef the placement fills; `None` for a new auxiliary function.
    pub function: Option<Uuid>,
    /// The slot's CP designations joined by `-` (`13-14`); empty for a new auxiliary function.
    pub slot: String,
}

/// The join the Properties Tag field proposes: typing `tag`, an existing device's, into the Tag field of
/// a device whose one representation can join it; accepting it is `rep.join_device {rep, device}`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JoinProposal {
    /// The representation that joins.
    pub rep: Uuid,
    /// The device it joins.
    pub device: Uuid,
    /// That device's tag as a report prints it (`-K1`).
    pub tag: String,
    /// The unplaced function the symbol becomes, in words (`solenoid 14`); `None` for a new auxiliary contact.
    pub slot: Option<String>,
}

/// What the toast of a join says ("Joined -K1 (NO contact 13-14) at 102-C4").
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JoinedText {
    /// The device's tag as a report prints it.
    pub tag: String,
    /// The function's kind in words (`NO contact 13-14`), in every language of the session's texts.
    pub kind: crate::Text,
    /// `<folio>-<cell>` of the representation, the folio alone without a cell.
    pub place: String,
}

/// The natural order of two tags: runs of decimal digits compare by their value, other runs by their text.
pub(crate) fn natural_cmp(a: &str, b: &str) -> Ordering {
    fn runs(s: &str) -> Vec<(bool, &str)> {
        let mut out = Vec::new();
        let mut start = 0;
        let bytes = s.as_bytes();
        for i in 1..=bytes.len() {
            if i == bytes.len() || bytes[i].is_ascii_digit() != bytes[start].is_ascii_digit() {
                out.push((bytes[start].is_ascii_digit(), &s[start..i]));
                start = i;
            }
        }
        out
    }
    if a.is_empty() || b.is_empty() {
        return a.cmp(b);
    }
    for (x, y) in runs(a).into_iter().zip(runs(b)) {
        let o = match (x, y) {
            ((true, x), (true, y)) => {
                let (tx, ty) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                tx.len().cmp(&ty.len()).then_with(|| tx.cmp(ty))
            }
            ((_, x), (_, y)) => x.cmp(y),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    a.cmp(b)
}

/// The FnDef copy ID a library reference names: `v5(NS_LIBCOPY, library ‖ item)`.
pub(super) fn fndef_copy(r: &LibRef) -> Id<FnDef> {
    v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid())
}

/// The slot of `function`: its CP designations in index order, joined by `-`.
pub(crate) fn slot_of(q: &Q, function: Id<Function>) -> String {
    q.get::<FunctionCps>(function)
        .iter()
        .map(|c| c.designation.as_str())
        .collect::<Vec<_>>()
        .join("-")
}

/// The FnDef copy `def`: the embedded one, else the starter's the placement embeds with its symbol.
fn held_or_starter(q: &Q, def: Id<FnDef>) -> Option<FnDef> {
    q.fndefs()
        .get(def)
        .map(|c| c.item.clone())
        .or_else(|| super::editing::starter_fndef(def).map(|c| c.item.clone()))
}

/// Whether `device` is a pure contact device (its main function is NO/NC/CO and it hosts no aux).
fn is_pure_contact(q: &Q, id: Id<Device>) -> bool {
    let mut has_contact_main = false;
    for f in q.idx().functions_of_device(id) {
        let Some(f) = q.functions().get(f) else {
            continue;
        };
        if f.role == FnRole::Main
            && let Some(d) = q.fndefs().get(f.def)
        {
            if fndef_takes_auxiliary(&d.item) {
                return false;
            }
            if matches!(
                d.item.contact_kind,
                ContactKind::No | ContactKind::Nc | ContactKind::Co
            ) {
                has_contact_main = true;
            }
        }
    }
    has_contact_main
}

/// Whether `device`'s family takes auxiliary functions of FnDef `def` (D2): its main function hosts auxiliaries
/// (coils, main switches, disconnectors, MCBs, RCDs, switchgear, PLCs, PSUs; never terminals, strips, cables,
/// graphics, indicator lamps, or pure contacts), or one of its parts' templates has an entry of `def`; a function
/// of the join class `Own` (`ew_commands::commands::JoinClass`) any non-terminal, non-pure-contact device does.
fn takes_auxiliary(q: &Q, id: Id<Device>, device: &Device, def: Id<FnDef>) -> bool {
    if device.aspects.terminal.is_some() || device.aspects.strip.is_some() {
        return false;
    }
    if held_or_starter(q, def).is_some_and(|d| JoinClass::of(&d) == JoinClass::Own) {
        return !is_pure_contact(q, id);
    }
    if device.aspects.cable.is_some() {
        return false;
    }
    let hosts_aux = q.idx().functions_of_device(id).any(|f| {
        q.functions().get(f).is_some_and(|f| {
            f.role == FnRole::Main
                && q.fndefs()
                    .get(f.def)
                    .is_some_and(|d| fndef_takes_auxiliary(&d.item))
        })
    });
    hosts_aux
        || device.parts.iter().any(|u| {
            q.parts().get(u.part.copy).is_some_and(|p| {
                p.item
                    .function_template
                    .iter()
                    .any(|t| fndef_copy(&t.fndef) == def)
            })
        })
}

/// The one representation of `device` when D3 lets it join another device: exactly one function of the device is
/// drawn, a normal one, by that one representation, which draws only it; the device's other functions (of its part)
/// are neither drawn nor wired, so the join empties the device, which goes with them; terminals and strips
/// never.
fn joinable_rep(q: &Q, device: Id<Device>) -> Option<(Id<Representation>, Id<Function>)> {
    let d = q.devices().get(device)?;
    if d.aspects.terminal.is_some() || d.aspects.strip.is_some() {
        return None;
    }
    let idx = q.idx();
    let functions: Vec<Id<Function>> = idx.functions_of_device(device).collect();
    let mut drawn = functions
        .iter()
        .filter(|f| idx.reps_of_function(**f).next().is_some());
    let (Some(&f), None) = (drawn.next(), drawn.next()) else {
        return None;
    };
    let wired = |g: Id<Function>| {
        q.connections()
            .iter()
            .any(|(_, c)| c.a.function() == Some(g) || c.b.function() == Some(g))
    };
    if functions.iter().any(|g| *g != f && wired(*g)) {
        return None;
    }
    if q.functions().get(f)?.kind != FunctionKind::Normal {
        return None;
    }
    let mut reps = idx.reps_of_function(f);
    let (r, None) = (reps.next()?, reps.next()) else {
        return None;
    };
    (q.reps().get(r)?.functions.as_slice() == [f]).then_some((r, f))
}

impl Session {
    /// Why typing `text` into the Tag field of `device` joins nothing although `text` names another device whose
    /// placed symbol could join one: that device's tag, its free (unplaced) functions in words and what the
    /// symbol is. `None` when `text` names no other device, `device` has no symbol that could join, or the join is
    /// proposed ([`Self::join_proposal`]).
    pub fn join_misfit(&self, device: Uuid, text: &str) -> Option<JoinMisfit> {
        if self.join_proposal(device, text).is_some() {
            return None;
        }
        let target = self.resolve_reference(text.trim()).ok()?;
        if target == device {
            return None;
        }
        let q = self.query();
        let target_id: Id<Device> = Id::from_uuid(target);
        q.devices().get(target_id)?;
        let (_, f) = joinable_rep(&q, Id::from_uuid(device))?;
        let function = q.functions().get(f)?;
        let idx = q.idx();
        let mut free: Vec<Id<Function>> = idx
            .functions_of_device(target_id)
            .filter(|g| idx.reps_of_function(*g).next().is_none())
            .collect();
        free.sort();
        Some(JoinMisfit {
            tag: short_tag(&q, target_id),
            free: free
                .into_iter()
                .filter_map(|g| {
                    q.functions()
                        .get(g)
                        .map(|g| super::navigators::function_kind_text(&q, g).to_string())
                })
                .collect(),
            this: super::navigators::function_kind_text(&q, function).to_string(),
        })
    }

    /// The join that typing `text` into the Tag field of `device` proposes: `text` names another
    /// existing device (the reference grammar: a bare tag such as `-K1`, `tag:`, `id:`), `device` has one drawn
    /// function in one representation and nothing else drawn or wired ([`joinable_rep`]), and the named device takes
    /// the function's FnDef by D2's rule (an unplaced function of it, else a contact joining a device whose family
    /// takes auxiliary functions; a function of another kind joins by J or `rep.join_device`, never by typing). `None`
    /// otherwise: the Tag field then keeps its other behaviour.
    pub fn join_proposal(&self, device: Uuid, text: &str) -> Option<JoinProposal> {
        let target = self.resolve_reference(text.trim()).ok()?;
        let q = self.query();
        let target_id: Id<Device> = Id::from_uuid(target);
        let target_device = q.devices().get(target_id)?;
        if target == device {
            return None;
        }
        let (rep, f) = joinable_rep(&q, Id::from_uuid(device))?;
        let def = q.functions().get(f)?.def;
        let fndef = def.as_uuid();
        // The slot the command fills first (its lowest template entry), in words.
        let slot = self.unplaced_slots(target, fndef).into_iter().find_map(|(s, _)| {
            q.functions()
                .get(Id::from_uuid(s))
                .map(|s| super::navigators::function_kind_text(&q, s).to_string())
        });
        // Typing a tag proposes a contact's join only: a symbol of another kind takes a device's tag in this row for
        // what it means there (a valve's solenoid, a taken tag refused), and joins by J or `rep.join_device`.
        let contact = held_or_starter(&q, def)
            .is_some_and(|d| matches!(JoinClass::of(&d), JoinClass::Contact | JoinClass::BusPort));
        let joins = slot.is_some() || (contact && takes_auxiliary(&q, target_id, target_device, def));
        joins.then(|| JoinProposal {
            rep: rep.as_uuid(),
            device: target,
            tag: short_tag(&q, target_id),
            slot,
        })
    }

    /// The words of the toast after `rep` joined a device: the device's tag, the kind of the function
    /// the representation draws (its FnDef's last category entries and CP designations, `NO contact 13-14`) and the
    /// representation's place (`102-C4`). `None` for a representation that draws no function of a device.
    pub fn joined_text(&self, rep: Uuid) -> Option<JoinedText> {
        let q = self.query();
        let r = q.reps().get(Id::from_uuid(rep))?;
        let f = q.functions().get(*r.functions.first()?)?;
        let device = f.device?;
        let folio = q
            .get::<PageOrder>(())
            .entries
            .iter()
            .find(|e| e.page == PageRef::Drawn(r.page))
            .map(|e| e.folio.clone())?;
        let place = match q.get::<RepAnchorCell>(Id::from_uuid(rep)).as_ref() {
            Some(cell) => format!("{folio}-{cell}"),
            None => folio,
        };
        Some(JoinedText {
            tag: short_tag(&q, device),
            kind: super::navigators::function_kind_text(&q, f),
            place,
        })
    }

    /// Whether the FnDef copy `fndef` can be an auxiliary function: an embedded contact (contact kind
    /// NO, NC or change-over) or bus port (a device's port, which normaliser N5 types from its part), a function a
    /// device takes as its own whatever its family (a second symbol of the device): every join class but `None`
    /// (`ew_commands::commands::JoinClass`), or a starter one of these the project does not embed yet.
    pub fn auxiliary_fndef(&self, fndef: Uuid) -> bool {
        held_or_starter(&self.query(), Id::from_uuid(fndef))
            .is_some_and(|d| JoinClass::of(&d) != JoinClass::None)
    }

    /// The tag a report prints for `device` (`-101K1`; `Tag::short`); `None` for a missing device.
    pub fn device_tag(&self, device: Uuid) -> Option<String> {
        let q = self.query();
        let id: Id<Device> = Id::from_uuid(device);
        q.devices().contains(id).then(|| short_tag(&q, id))
    }

    /// The numbering format a new device with the aspect `aspect` (`strip`, `cable`) and the letter `letter` takes
    /// (`{page}{letter}{counter}`; `ew_derive::numbering_format`).
    pub fn numbering_format(&self, aspect: &str, letter: &str) -> String {
        ew_derive::numbering_format(&self.query(), aspect, letter)
    }

    /// What a symbol drawing the FnDef copy `fndef` can join: whether the FnDef can be an auxiliary
    /// function, and the rows of the Join chooser. A slot is an unplaced normal function of the FnDef (no
    /// representation draws it) on a device; its row comes first, so that a slot is filled before a new auxiliary
    /// function is made. The second group is every other device whose main function is a coil, or one of
    /// whose parts' templates has an entry of the FnDef, and for a function a device takes as its own whatever its family
    /// every other device; terminals and strips are never listed. An FnDef neither
    /// embedded nor a starter FnDef (which a placement embeds with its symbol) is not auxiliary and lists
    /// nothing.
    pub fn join_candidates(&self, fndef: Uuid) -> JoinCandidates {
        let q = self.query();
        let def: Id<FnDef> = Id::from_uuid(fndef);
        // A starter FnDef the placement embeds with its symbol counts as held.
        let Some(item) = held_or_starter(&q, def) else {
            return JoinCandidates::default();
        };
        let auxiliary = matches!(JoinClass::of(&item), JoinClass::Contact | JoinClass::Own);
        let idx = q.idx();
        let mut slots: Vec<JoinCandidate> = Vec::new();
        for (id, f) in q.functions().iter() {
            let Some(device) = f.device else { continue };
            if f.def != def || f.kind != FunctionKind::Normal || idx.reps_of_function(id).next().is_some() {
                continue;
            }
            slots.push(JoinCandidate {
                device: device.as_uuid(),
                tag: short_tag(&q, device),
                function: Some(id.as_uuid()),
                slot: slot_of(&q, id),
            });
        }
        slots.sort_by(|a, b| {
            natural_cmp(&a.tag, &b.tag)
                .then_with(|| a.device.cmp(&b.device))
                .then_with(|| natural_cmp(&a.slot, &b.slot))
                .then_with(|| a.function.cmp(&b.function))
        });
        let mut devices: Vec<JoinCandidate> = Vec::new();
        if auxiliary {
            for (id, d) in q.devices().iter() {
                if slots.iter().any(|s| s.device == id.as_uuid()) || !takes_auxiliary(&q, id, d, def) {
                    continue;
                }
                devices.push(JoinCandidate {
                    device: id.as_uuid(),
                    tag: short_tag(&q, id),
                    function: None,
                    slot: String::new(),
                });
            }
        }
        devices.sort_by(|a, b| natural_cmp(&a.tag, &b.tag).then_with(|| a.device.cmp(&b.device)));
        slots.extend(devices);
        JoinCandidates {
            auxiliary,
            rows: slots,
        }
    }

    /// The unplaced functions of FnDef copy `fndef` on `device` as `(function, slot)`, in slot
    /// order: what `device.place`'s `existing_function` fills before `join_device` makes a new auxiliary function.
    pub fn unplaced_slots(&self, device: Uuid, fndef: Uuid) -> Vec<(Uuid, String)> {
        let q = self.query();
        let def: Id<FnDef> = Id::from_uuid(fndef);
        let idx = q.idx();
        let mut out: Vec<(Uuid, String)> = idx
            .functions_of_device(Id::from_uuid(device))
            .filter(|f| {
                q.functions()
                    .get(*f)
                    .is_some_and(|r| r.def == def && r.kind == FunctionKind::Normal)
                    && idx.reps_of_function(*f).next().is_none()
            })
            .map(|f| (f.as_uuid(), slot_of(&q, f)))
            .collect();
        out.sort_by(|a, b| natural_cmp(&a.1, &b.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// Whether `function` is a coil (`Some(true)`) or a contact, NO, NC or change-over (`Some(false)`), by its FnDef's
    /// contact kind; `None` for anything else or a missing function (the canvas menu's Add contact and Go to coil).
    pub fn coil_or_contact(&self, function: Uuid) -> Option<bool> {
        let q = self.query();
        let def = q.functions().get(Id::<Function>::from_uuid(function))?.def;
        match q.fndefs().get(def)?.item.contact_kind {
            ContactKind::Coil => Some(true),
            ContactKind::No | ContactKind::Nc | ContactKind::Co => Some(false),
            _ => None,
        }
    }

    /// The unplaced contacts of `device` as `(function, slot)`, in slot order: its normal functions without a
    /// representation whose FnDef is a NO, NC or change-over contact (a relay's free contacts).
    pub fn unplaced_contacts(&self, device: Uuid) -> Vec<(Uuid, String)> {
        let q = self.query();
        let idx = q.idx();
        let mut out: Vec<(Uuid, String)> = idx
            .functions_of_device(Id::from_uuid(device))
            .filter(|f| {
                q.functions().get(*f).is_some_and(|r| {
                    r.kind == FunctionKind::Normal
                        && q.fndefs().get(r.def).is_some_and(|d| {
                            matches!(
                                d.item.contact_kind,
                                ContactKind::No | ContactKind::Nc | ContactKind::Co
                            )
                        })
                }) && idx.reps_of_function(*f).next().is_none()
            })
            .map(|f| (f.as_uuid(), slot_of(&q, f)))
            .collect();
        out.sort_by(|a, b| natural_cmp(&a.1, &b.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// Whether `device` has a part assigned, and whether its main function can host auxiliary parts/contacts
    /// (`(has_part, hosts_aux)`).
    pub fn device_can_attach_aux(&self, device: Uuid) -> (bool, bool) {
        let q = self.query();
        let id: Id<Device> = Id::from_uuid(device);
        let Some(d) = q.devices().get(id) else {
            return (false, false);
        };
        let has_part = !d.parts.is_empty();
        if d.aspects.terminal.is_some() || d.aspects.strip.is_some() || d.aspects.cable.is_some() {
            return (has_part, false);
        }
        let hosts_aux = q.idx().functions_of_device(id).any(|f| {
            q.functions().get(f).is_some_and(|f| {
                f.role == FnRole::Main
                    && q.fndefs()
                        .get(f.def)
                        .is_some_and(|def| fndef_takes_auxiliary(&def.item))
            })
        });
        (has_part, hosts_aux)
    }
}

#[cfg(test)]
mod tests {
    use super::natural_cmp;
    use std::cmp::Ordering;

    #[test]
    fn tags_sort_naturally() {
        assert_eq!(natural_cmp("-101K2", "-101K10"), Ordering::Less);
        assert_eq!(natural_cmp("-101K1", "-102K1"), Ordering::Less);
        assert_eq!(natural_cmp("13-14", "23-24"), Ordering::Less);
        assert_eq!(natural_cmp("", "-K1"), Ordering::Less);
    }
}
