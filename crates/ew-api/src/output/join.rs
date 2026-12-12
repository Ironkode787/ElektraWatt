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

use ew_commands::commands::{JoinClass, JoinWay, slot_order, takes_no_function};
use ew_derive::{FunctionCps, MainRep, PageOrder, PageRef, Q, RepAnchorCell, short_tag};
use ew_ids::{Id, Uuid, v5};
use ew_schema::{ContactKind, Device, FnDef, Function, FunctionKind, LibRef, Representation};

use crate::Session;

/// Why a typed tag joins nothing ([`Session::join_misfit`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JoinMisfit {
    /// The named device's tag.
    pub tag: String,
    /// Its unplaced functions in words (`solenoid 14`, `NO contact 13-14`), texts the window words in its language;
    /// empty when it has none.
    pub free: Vec<crate::Text>,
    /// What the symbol's function is, in the same words.
    pub this: crate::Text,
}

/// What a symbol drawing one FnDef can join.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct JoinCandidates {
    /// Whether the FnDef can be an auxiliary function: a contact (contact kind NO, NC or change-over), or a function a
    /// device takes as its own whatever its family. The chooser is offered only then.
    pub auxiliary: bool,
    /// The rows: every unplaced function of the FnDef (a slot), by its device's tag in natural order and then in the
    /// order the join fills a device's slots (`ew_commands::commands::slot_order`); then every other device that takes a further function (every device but terminals, strips and
    /// cables), in natural tag order.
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
                        .map(|g| super::navigators::function_kind_text(&q, g))
                })
                .collect(),
            this: super::navigators::function_kind_text(&q, function),
        })
    }

    /// The join that typing `text` into the Tag field of `device` proposes: `text` names another
    /// existing device (the reference grammar: a bare tag such as `-K1`, `tag:`, `id:`), `device` has one drawn
    /// function in one representation and nothing else drawn or wired ([`joinable_rep`]), and the named device takes
    /// the function's FnDef (an unplaced function of it, else a contact joining any device but a terminal, a strip or a
    /// cable; a function of another kind joins by J or `rep.join_device`, never by typing). A device that would join
    /// whole, its part with it ([`JoinWay::Whole`]), joins by J, whose note says that beforehand (doc 06 §3.3), never by
    /// typing a tag. `None` otherwise: the Tag field then keeps its other behaviour.
    pub fn join_proposal(&self, device: Uuid, text: &str) -> Option<JoinProposal> {
        let target = self.resolve_reference(text.trim()).ok()?;
        let q = self.query();
        let target_id: Id<Device> = Id::from_uuid(target);
        let target_device = q.devices().get(target_id)?;
        if target == device {
            return None;
        }
        let (rep, f) = joinable_rep(&q, Id::from_uuid(device))?;
        if self.join_note(rep.as_uuid())?.way == JoinWay::Whole {
            return None;
        }
        let def = q.functions().get(f)?.def;
        let fndef = def.as_uuid();
        // The slot the command fills first ([`slot_order`]), in words.
        let slot = self.unplaced_slots(target, fndef).into_iter().find_map(|(s, _)| {
            q.functions()
                .get(Id::from_uuid(s))
                .map(|s| super::navigators::function_kind_text(&q, s).english())
        });
        // Typing a tag proposes a contact's join only: a symbol of another kind takes a device's tag in this row for
        // what it means there (a valve's solenoid, a taken tag refused), and joins by J or `rep.join_device`.
        let contact = held_or_starter(&q, def).is_some_and(|d| JoinClass::of(&d) == JoinClass::Contact);
        let joins = slot.is_some() || (contact && !takes_no_function(target_device));
        joins.then(|| JoinProposal {
            rep: rep.as_uuid(),
            device: target,
            tag: short_tag(&q, target_id),
            slot,
        })
    }

    /// The words of the toast after `rep` joined a device: the device's tag, the kind of the function
    /// the representation draws with its pins as the page prints them (`NO contact 1.1-1.2`, the names the join gave
    /// them) and the representation's place (`102-C4`). `None` for a representation that draws no function of a
    /// device.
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
            kind: super::navigators::function_kind_printed(&q, f),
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

    /// Whether `device` takes a further function or an added part: every device but a terminal, a strip or a cable
    /// (`ew_commands::commands::takes_no_function`, the join's target rule), which Add part… and Add to a device…
    /// offer by too. `false` for a missing device.
    pub fn takes_added_part(&self, device: Uuid) -> bool {
        self.query()
            .devices()
            .get(Id::from_uuid(device))
            .is_some_and(|d| !takes_no_function(d))
    }

    /// What `device` is, in the words a chooser's row shows beside its tag: the name of its main representation's symbol
    /// in every language it has ("Switch, 3 poles, manual actuator"); `None` for a device not drawn.
    pub fn device_what(&self, device: Uuid) -> Option<ew_mltext::MlText> {
        let q = self.query();
        (*q.get::<MainRep>(Id::from_uuid(device)))
            .and_then(|r| q.reps().get(r))
            .and_then(|r| q.symbols().get(r.symbol))
            .map(|c| c.item.name.clone())
            .filter(|n| !n.is_empty())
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
    /// function is made. The second group is every other device that takes a further function: every device but
    /// terminals, strips and cables (doc 06 §3.3). An FnDef neither embedded nor a starter FnDef (which a placement
    /// embeds with its symbol) is not auxiliary and lists nothing.
    pub fn join_candidates(&self, fndef: Uuid) -> JoinCandidates {
        let q = self.query();
        let def: Id<FnDef> = Id::from_uuid(fndef);
        // A starter FnDef the placement embeds with its symbol counts as held.
        let Some(item) = held_or_starter(&q, def) else {
            return JoinCandidates::default();
        };
        let auxiliary = matches!(JoinClass::of(&item), JoinClass::Contact | JoinClass::Own);
        let idx = q.idx();
        // Each slot with its place in the order the join fills a device's slots in ([`slot_order`]).
        let mut keyed: Vec<(_, JoinCandidate)> = Vec::new();
        for (id, f) in q.functions().iter() {
            let Some(device) = f.device else { continue };
            if f.def != def || f.kind != FunctionKind::Normal || idx.reps_of_function(id).next().is_some() {
                continue;
            }
            keyed.push((
                slot_order(f),
                JoinCandidate {
                    device: device.as_uuid(),
                    tag: short_tag(&q, device),
                    function: Some(id.as_uuid()),
                    slot: slot_of(&q, id),
                },
            ));
        }
        keyed.sort_by(|(ka, a), (kb, b)| {
            natural_cmp(&a.tag, &b.tag)
                .then_with(|| a.device.cmp(&b.device))
                .then_with(|| ka.cmp(kb))
        });
        let mut slots: Vec<JoinCandidate> = keyed.into_iter().map(|(_, c)| c).collect();
        let mut devices: Vec<JoinCandidate> = Vec::new();
        if auxiliary {
            for (id, d) in q.devices().iter() {
                if slots.iter().any(|s| s.device == id.as_uuid()) || takes_no_function(d) {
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

    /// The unplaced functions of FnDef copy `fndef` on `device` as `(function, slot)`, in the order the join fills them
    /// ([`slot_order`]): what `device.place`'s `existing_function` fills before `join_device` makes a new auxiliary
    /// function.
    pub fn unplaced_slots(&self, device: Uuid, fndef: Uuid) -> Vec<(Uuid, String)> {
        let q = self.query();
        let def: Id<FnDef> = Id::from_uuid(fndef);
        let idx = q.idx();
        let mut out: Vec<_> = idx
            .functions_of_device(Id::from_uuid(device))
            .filter_map(|f| q.functions().get(f))
            .filter(|r| {
                r.def == def && r.kind == FunctionKind::Normal && idx.reps_of_function(r.id).next().is_none()
            })
            .map(|r| (slot_order(r), (r.id.as_uuid(), slot_of(&q, r.id))))
            .collect();
        out.sort_by_key(|a| a.0);
        out.into_iter().map(|(_, s)| s).collect()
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

    /// The unplaced contacts of `device` as `(function, slot)`, in the order the join fills slots ([`slot_order`]): its
    /// normal functions without a representation whose FnDef is a NO, NC or change-over contact (a relay's free
    /// contacts).
    pub fn unplaced_contacts(&self, device: Uuid) -> Vec<(Uuid, String)> {
        let q = self.query();
        let idx = q.idx();
        let mut out: Vec<_> = idx
            .functions_of_device(Id::from_uuid(device))
            .filter_map(|f| q.functions().get(f))
            .filter(|r| {
                r.kind == FunctionKind::Normal
                    && q.fndefs().get(r.def).is_some_and(|d| {
                        matches!(
                            d.item.contact_kind,
                            ContactKind::No | ContactKind::Nc | ContactKind::Co
                        )
                    })
                    && idx.reps_of_function(r.id).next().is_none()
            })
            .map(|r| (slot_order(r), (r.id.as_uuid(), slot_of(&q, r.id))))
            .collect();
        out.sort_by_key(|a| a.0);
        out.into_iter().map(|(_, s)| s).collect()
    }

    /// What goes along when the placed symbol `rep` joins another device, said before it runs (the Join chooser's
    /// note, doc 06 §3.3): how its device goes ([`JoinWay`]), the device's tag, its parts by their numbers and the
    /// kind of the function the symbol draws. `None` for a symbol that draws no one function of a device.
    pub fn join_note(&self, rep: Uuid) -> Option<JoinNote> {
        let q = self.query();
        let r = q.reps().get(Id::from_uuid(rep))?;
        let [f] = r.functions.as_slice() else {
            return None;
        };
        let function = q.functions().get(*f)?;
        let device = q.devices().get(function.device?)?;
        let all: Vec<&Function> = (q.idx().functions_of_device(device.id))
            .filter_map(|g| q.functions().get(g).map(AsRef::as_ref))
            .collect();
        let way = JoinWay::of(device, function, all, |d| held_or_starter(&q, d));
        let parts = (device.parts.iter())
            .filter_map(|u| {
                q.parts()
                    .get(u.part.copy)
                    .map(|c| c.item.part_number.as_str().to_owned())
            })
            .collect();
        Some(JoinNote {
            way,
            tag: short_tag(&q, device.id),
            parts,
            kind: super::navigators::function_kind_short(&q, function)
                .unwrap_or_else(|| super::navigators::function_kind_text(&q, function)),
        })
    }
}

/// What goes along when a placed symbol joins another device ([`Session::join_note`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JoinNote {
    /// How the symbol's device goes along.
    pub way: JoinWay,
    /// The device's tag as a report prints it (`-S2`).
    pub tag: String,
    /// Its parts by their numbers, in their order (`AUX-N`).
    pub parts: Vec<String>,
    /// The kind of the function the symbol draws (`NO contact`).
    pub kind: crate::Text,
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
