// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the supply comes in, as the form What comes in here reads it (doc 08 §14.2): a potential with what it is given
//! already, the conductor a name tells, where a set of points comes from and a mark's group; and the devices no supply
//! reaches with the terminals it would come in at (§14.5).
//!
//! Not here: the place catalogue (`catalogue.rs`); the page tables' interruption points (`tables.rs`).

use std::collections::BTreeSet;

use ew_derive::{
    DrawnPageOrder, PageRef, PotentialId, PotentialPartition, UnfedDevices, potential_id_at, supply_marks,
};
use ew_ids::{Id, Uuid};
use ew_model::EndpointKey;
use ew_schema::{ConnectionKind, Device, Function};

use crate::Session;
use crate::output::TableEnd;
use crate::output::potential_edit::{potential_of_id, voltage_text};
use crate::output::properties::device_tag_text;

/// A potential the supply comes in on, at one of its points: see [`Session::supply_point`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SupplyPoint {
    /// Its ID, the same at every point of it.
    pub potential: Uuid,
    /// The supply mark on it (its interruption point's function), which is changed: a second is never placed.
    pub mark: Option<Uuid>,
    /// The name a person gave it: its definition's, else its interruption point's. `None` where its name is made from a
    /// pin.
    pub name: Option<String>,
    /// Whether it has a definition.
    pub defined: bool,
    /// That definition's type as its stored word (`l1`, `l_plus`); empty for none.
    pub kind: String,
    /// That definition's voltage as typed (`230 V AC`, `24 V`); empty for none.
    pub voltage: String,
}

/// The conductor the word `name` says, as a type's stored word, and the voltage the word itself states: the part before
/// a dash (`L1-EXT` is `L1`) read as `L1`, `L2`, `L3`, `L`, `N`, `PE`, `PEN`, `FE`, `L+`, `L-`, `M`, `0V` or `0VDC` (the
/// 0 V), or `<n>V` (`24V`: a plus of that voltage, DC; `<n>VAC`: a phase of it). `None` for any other name.
pub fn conductor_of_name(name: &str) -> Option<(&'static str, Option<String>)> {
    let upper = name.trim().to_uppercase().replace('\u{2212}', "-");
    // The part before a dash that has something after it ("L-" is the minus itself).
    let head = match upper.find('-') {
        Some(i) if i > 0 && i + 1 < upper.len() => &upper[..i],
        _ => upper.as_str(),
    };
    let kind = match head {
        "L1" => "l1",
        "L2" => "l2",
        "L3" => "l3",
        "L" => "l",
        "N" => "n",
        "PE" => "pe",
        "PEN" => "pen",
        "FE" => "fe",
        "L+" => "l_plus",
        "L-" => "l_minus",
        // A 0 V of a DC supply is its M, not a plus of 0 V (`0VDC-6`).
        "M" | "0V" | "0VDC" => "m",
        other => {
            let digits: String = other
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            digits.parse::<f64>().ok()?;
            return match &other[digits.len()..] {
                "V" | "VDC" => Some(("l_plus", Some(format!("{digits} V DC")))),
                "VAC" => Some(("l", Some(format!("{digits} V AC")))),
                _ => None,
            };
        }
    };
    Some((kind, None))
}

impl Session {
    /// The potential at the connection point `idx` of `function` as the supply form shows it; `None` where there is
    /// none (no such point, a fluid port).
    pub fn supply_point(&self, function: Uuid, idx: u16) -> Option<SupplyPoint> {
        let q = self.query();
        let potential = self.potential_at_end(TableEnd::Cp { function, idx })?;
        let id = potential_of_id(&q, potential)?;
        let own = Id::<Function>::from_uuid(function);
        // A lone point has no potential yet: the mark on it is the point itself.
        let marks = match q.get::<PotentialPartition>(()).get(id) {
            Some(_) => supply_marks(&q, id),
            None => Vec::new(),
        };
        let mark = marks.iter().find(|m| **m == own).or(marks.first()).copied();
        let def = match id {
            PotentialId::Def(d) => q.potential_defs().get(d).cloned(),
            PotentialId::Cp(_) => None,
        };
        let point = |f: Id<Function>| match &q.functions().get(f)?.kind {
            ew_schema::FunctionKind::Ip(ip) => Some(ip.name.to_string()),
            _ => None,
        };
        Some(SupplyPoint {
            potential: crate::output::potential_edit::id_of_potential(id),
            mark: mark.map(|m| m.as_uuid()),
            name: match &def {
                Some(d) => Some(d.name.to_string()),
                None => point(own).or_else(|| mark.and_then(point)),
            },
            defined: def.is_some(),
            kind: def
                .as_ref()
                .and_then(|d| {
                    serde_json::to_value(d.ptype.as_ref()?)
                        .ok()?
                        .as_str()
                        .map(str::to_owned)
                })
                .unwrap_or_default(),
            voltage: def
                .as_ref()
                .and_then(|d| Some(voltage_text(d.voltage?, Some(&d.env))))
                .unwrap_or_default(),
        })
    }

    /// Whether a wire or a core ends at the connection point `idx` of `function`, on any page.
    pub fn wire_ends_at(&self, function: Uuid, idx: u16) -> bool {
        let q = self.query();
        q.idx().connections_at_cp(Id::from_uuid(function), idx).any(|c| {
            q.connections()
                .get(c)
                .is_some_and(|c| matches!(c.kind, ConnectionKind::Wire | ConnectionKind::Core(_)))
        })
    }

    /// The first device no supply reaches, by its tag, and how many more there are, while the project has no supply mark
    /// yet and one of them protects its wires (doc 08 §14.5 rule 2: what the window says unasked); `None` otherwise.
    pub fn supply_missing(&self) -> Option<(String, usize)> {
        let q = self.query();
        let marked =
            |f: &Function| matches!(&f.kind, ew_schema::FunctionKind::Ip(ip) if ip.external.is_some());
        if q.functions().iter().any(|(_, f)| marked(f)) {
            return None;
        }
        let unfed = q.get::<UnfedDevices>(());
        let first = unfed.first().filter(|_| unfed.iter().any(|u| u.protects))?;
        Some((device_tag_text(&q, first.device), unfed.len() - 1))
    }

    /// The terminals the missing supply would come in at (doc 08 §14.5 rule 3): the page and the terminals' functions.
    /// They are the terminals of the potential `potential`, or of every device no supply reaches, on the first strip in
    /// drawing order, with the terminals of that strip and page whose designation is a conductor's word; each has a
    /// side without a wire. `None` where there is no such terminal.
    pub fn unfed_terminals(&self, potential: Option<Uuid>) -> Option<(Uuid, Vec<Uuid>)> {
        let q = self.query();
        let part = q.get::<PotentialPartition>(());
        let wanted: BTreeSet<PotentialId> = match potential {
            Some(id) => potential_of_id(&q, id).into_iter().collect(),
            None => {
                let unfed = q.get::<UnfedDevices>(());
                unfed.iter().flat_map(|u| u.inputs.iter().copied()).collect()
            }
        };
        let strip_of = |f: Id<Function>| {
            let device: Id<Device> = q.functions().get(f)?.device?;
            let terminal = q.devices().get(device)?.aspects.terminal.clone()?;
            Some((terminal.strip, terminal.designation.to_string()))
        };
        let free = |f: Id<Function>| {
            q.get::<ew_derive::FunctionCps>(f)
                .iter()
                .any(|cp| cp.physical && !self.wire_ends_at(f.as_uuid(), cp.idx))
        };
        // Where a terminal is drawn first: the page's place, the page, then down and across it.
        let order = q.get::<DrawnPageOrder>(());
        let drawn = |f: Id<Function>| {
            q.idx()
                .reps_of_function(f)
                .filter_map(|r| {
                    let r = q.reps().get(r)?;
                    let page = order.position(PageRef::Drawn(r.page))?;
                    Some((page, r.page, r.pos.y, r.pos.x))
                })
                .min()
        };
        let (at, strip) = wanted
            .iter()
            .filter_map(|p| part.get(*p))
            .flat_map(|p| p.cps.iter().map(|cp| cp.function))
            .filter_map(|f| Some((drawn(f)?, strip_of(f)?.0, f)))
            .filter(|(_, _, f)| free(*f))
            .min_by_key(|(at, _, f)| (*at, *f))
            .map(|(at, strip, _)| (at, strip))?;
        let on_wanted = |f: Id<Function>| {
            q.get::<ew_derive::FunctionCps>(f).iter().any(|cp| {
                potential_id_at(&q, EndpointKey::Cp(f, cp.idx)).is_some_and(|p| wanted.contains(&p))
            })
        };
        let mut terminals: Vec<_> = q
            .idx()
            .reps_by_page(at.1)
            .filter_map(|r| q.reps().get(r)?.functions.first().copied())
            .filter(|f| {
                strip_of(*f).is_some_and(|(s, designation)| {
                    s == strip && (on_wanted(*f) || conductor_of_name(&designation).is_some())
                }) && free(*f)
            })
            .filter_map(|f| Some((drawn(f)?, f)))
            .collect();
        terminals.sort();
        terminals.dedup();
        Some((
            at.1.as_uuid(),
            terminals.into_iter().map(|(_, f)| f.as_uuid()).collect(),
        ))
    }

    /// What the project's supply brings as the form's choice words it (`supply_3p`, `supply_3p_no_n`, `supply_1p`,
    /// `supply_dc`) and its voltage as typed (`400 V AC`, `24 V DC`); `None` without supply settings.
    pub fn project_supply(&self) -> Option<(&'static str, String)> {
        let q = self.query();
        let s = q.project().supply.clone()?;
        let dc = s.frequency == ew_units::Dec3::ZERO;
        let system = match (dc, s.phases, s.neutral) {
            (true, ..) => "supply_dc",
            (_, 1, _) => "supply_1p",
            (_, _, true) => "supply_3p",
            (_, _, false) => "supply_3p_no_n",
        };
        Some((system, format!("{} V {}", s.u_nom, if dc { "DC" } else { "AC" })))
    }

    /// The cable device UUID of a connection `conn` (whether `Core` or `Bus` carrying a cable), if any.
    pub fn connection_cable(&self, conn: Uuid) -> Option<Uuid> {
        let q = self.query();
        let c = q.connections().get(Id::from_uuid(conn))?;
        match &c.kind {
            ew_schema::ConnectionKind::Core(cond) => q.conductors().get(*cond).map(|k| k.cable.as_uuid()),
            ew_schema::ConnectionKind::Bus(b) => b.cable.map(|id| id.as_uuid()),
            _ => None,
        }
    }

    /// Where the interruption points `points` (their functions) come from when every one names the same external
    /// reference: its location's code and the device there (`+Supply`, `-X0`), each empty where the reference holds
    /// none; `None` otherwise (the form shows it, to change it).
    pub fn supply_source(&self, points: &[Uuid]) -> Option<(String, String)> {
        let q = self.query();
        let mut shared = None;
        for f in points {
            let ew_schema::FunctionKind::Ip(ip) = &q.functions().get(Id::from_uuid(*f))?.kind else {
                return None;
            };
            let x = ip.external?;
            if *shared.get_or_insert(x) != x {
                return None;
            }
        }
        let x = q.external_refs().get(shared?).cloned()?;
        let location = match x.location {
            Some(l) => q.structure_nodes().get(l)?.code.as_str().to_owned(),
            None => String::new(),
        };
        Some((
            location,
            x.device
                .as_ref()
                .map(|d| d.as_str().to_owned())
                .unwrap_or_default(),
        ))
    }

    /// The other points of the group of the marked supply point `point` (`IpSpec::group`): the points of its
    /// place with its group, in ID order; empty for a point in no group.
    pub fn supply_group(&self, point: Uuid) -> Vec<Uuid> {
        let q = self.query();
        let spec = |f: &ew_schema::Function| match &f.kind {
            ew_schema::FunctionKind::Ip(ip) => ip.external.zip(ip.group),
            _ => None,
        };
        let Some(mine) = q.functions().get(Id::from_uuid(point)).and_then(|f| spec(f)) else {
            return Vec::new();
        };
        q.functions()
            .iter()
            .filter(|(id, f)| id.as_uuid() != point && spec(f) == Some(mine))
            .map(|(id, _)| id.as_uuid())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::conductor_of_name;

    #[test]
    fn a_name_tells_its_conductor() {
        for (name, kind, voltage) in [
            ("L1", "l1", None),
            ("L2-EXT", "l2", None),
            ("L-EXT", "l", None),
            ("N", "n", None),
            ("PE-EXT", "pe", None),
            ("24V", "l_plus", Some("24 V DC")),
            ("0V", "m", None),
            ("0VDC-6", "m", None),
            ("M", "m", None),
            ("L-", "l_minus", None),
            ("230VAC", "l", Some("230 V AC")),
        ] {
            let told = conductor_of_name(name);
            assert_eq!(told, Some((kind, voltage.map(str::to_owned))), "{name}");
        }
        for name in ["Feed", "1", "", "V", "24X"] {
            assert_eq!(conductor_of_name(name), None, "{name}");
        }
    }
}
