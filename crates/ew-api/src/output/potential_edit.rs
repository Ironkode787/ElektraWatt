// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A potential changed by what a person types of it (doc 08 §14.4): its name, its type or its voltage, in Properties,
//! in the Potentials table, in the form Incoming supply and on the card that offers a name. One function defines
//! the potential where no definition names it and changes its definitions where some do, so no place asks a person
//! which of the two is the case.
//!
//! Not here: what a potential's sheet shows (`properties/potential_rows.rs`); how the cells of one gesture are
//! gathered (`table_edit.rs`); the reasoning of an offered name (`potential_offer.rs`).

use ew_derive::{
    CpRef, FunctionCps, FunctionLinksOf, NameSource, PotentialFlow, PotentialId, PotentialNameOf,
    PotentialPartition, Q, is_fluid, name_of_conductor,
};
use ew_ids::{Id, Uuid};
use ew_model::EndpointKey;
use ew_schema::{AcDc, FunctionKind, PotentialDef, PotentialType};
use ew_units::Dec3;
use serde_json::{Value, json};

use super::TableEnd;
use super::fields::InputError;
use super::potential_offer::free_name;
use super::table_edit::potential_input;
use crate::commands::{DefinePotential, SetFields, SetManyFields};
use crate::{AnyCommand, Session};

/// Where a potential without a definition is defined: at the connection point it was picked by, else its lowest.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DefineAt {
    /// The function of the point.
    pub function: Uuid,
    /// The point's index.
    pub idx: u16,
    /// The name the potential prints, where a person gave it (an interruption point's): what a type or a voltage typed
    /// alone defines it by. `None` where the name is made from a pin or a device.
    pub given: Option<String>,
}

impl DefineAt {
    /// Where the potential `id`, picked by the ID `picked`, is defined; `None` for one that has a definition.
    pub(crate) fn of(q: &Q, id: PotentialId, picked: Uuid) -> Option<DefineAt> {
        let PotentialId::Cp(lowest) = id else {
            return None;
        };
        let part = q.get::<PotentialPartition>(());
        let Some(potential) = part.get(id) else {
            let cp = lone_point(q, picked)?;
            return Some(DefineAt {
                function: cp.function.as_uuid(),
                idx: cp.idx,
                given: point_name(q, cp),
            });
        };
        let cps = &potential.cps;
        let cp = cps
            .iter()
            .find(|c| c.id().as_uuid() == picked)
            .or_else(|| cps.iter().find(|c| c.id() == lowest))?;
        let name = q.get::<PotentialNameOf>(id).name.clone();
        Some(DefineAt {
            function: cp.function.as_uuid(),
            idx: cp.idx,
            given: matches!(name.source, NameSource::SourceIp(_)).then_some(name.text),
        })
    }

    /// Whether `values`, typed on this potential, say its name: a name typed, the one a person gave it, or a type, which
    /// names it by its word or, where it has none (Signal), by the name it prints.
    pub(crate) fn is_named_by(&self, values: &[(String, Value)]) -> bool {
        self.given.is_some() || typed_name(values).is_some() || typed_type(values).is_some()
    }

    /// The `potential.define` of `values` here (doc 08 §14.4 rule 4): under the name typed, else the one a person gave
    /// it, else the one the program makes of the type typed and the voltage typed or that the potential has, with `-2`…
    /// where another potential bears it; a type without a word (Signal) leaves the name it prints. `None` where nothing
    /// names it or nothing is set.
    pub(crate) fn command(&self, q: &Q, values: &[(String, Value)]) -> Option<AnyCommand> {
        if values.iter().all(|(_, v)| v.is_null()) {
            return None;
        }
        let name = typed_name(values)
            .map(str::to_owned)
            .or_else(|| self.given.clone())
            .or_else(|| {
                let voltage = match values.iter().find(|(p, _)| p == "voltage") {
                    Some((_, v)) => serde_json::from_value(v.clone()).ok(),
                    None => self.said(q).voltage,
                };
                match name_of_conductor(&typed_type(values)?, voltage) {
                    Some(word) => Some(free_name(q, &word)),
                    None => potential_title(q, self.cp().id().as_uuid()),
                }
            })?;
        let mut params = json!({
            "at": {"cp": {"function": self.function.to_string(), "idx": self.idx}},
            "name": name,
        });
        for (path, v) in values.iter().filter(|(_, v)| !v.is_null()) {
            match path.split_once('.') {
                Some((member, leaf)) => params[member][leaf] = v.clone(),
                None if path != "name" => params[path.as_str()] = v.clone(),
                None => {}
            }
        }
        Some(AnyCommand::named::<DefinePotential>(params))
    }

    /// The point itself.
    fn cp(&self) -> CpRef {
        CpRef::new(Id::from_uuid(self.function), self.idx)
    }

    /// What the potential here has without a definition.
    fn said(&self, q: &Q) -> Said {
        let cp = self.cp();
        let part = q.get::<PotentialPartition>(());
        let id = part
            .potential_at(cp.key())
            .map_or(PotentialId::Cp(cp.id()), |p| p.id);
        said_at(q, id, cp)
    }
}

/// The name among `values`.
fn typed_name(values: &[(String, Value)]) -> Option<&str> {
    let (_, name) = values.iter().find(|(p, _)| p == "name")?;
    name.as_str().map(str::trim).filter(|n| !n.is_empty())
}

/// The type among `values`.
fn typed_type(values: &[(String, Value)]) -> Option<PotentialType> {
    let (_, ptype) = values.iter().find(|(p, _)| p == "ptype")?;
    serde_json::from_value(ptype.clone()).ok()
}

/// The electrical connection point of the ID `id` that no wire reaches yet: it has no potential until one is defined
/// there.
pub(crate) fn lone_point(q: &Q, id: Uuid) -> Option<CpRef> {
    q.functions().iter().find_map(|(function, _)| {
        let cps = q.get::<FunctionCps>(function);
        let of = |idx| CpRef { function, idx };
        let cp = cps.iter().find(|c| of(c.idx).id().as_uuid() == id)?;
        (!is_fluid(&cp.discipline)).then(|| of(cp.idx))
    })
}

/// The point the potential of `cp` is read at: `cp` itself, or, where nothing reaches it, the point its function makes
/// one with it that something does reach (a terminal wired on its other clamp). `None` where nothing reaches any.
pub(crate) fn reached_point(q: &Q, cp: CpRef) -> Option<CpRef> {
    let part = q.get::<PotentialPartition>(());
    let on = |c: &CpRef| part.potential_at(c.key()).is_some();
    if on(&cp) {
        return Some(cp);
    }
    ew_derive::joined_points(q, cp).into_iter().find(on)
}

/// What the point `cp` is on, the same for every point that is one with it: its potential's ID, else, where nothing
/// reaches it, the first of the points its function makes one with it.
pub(crate) fn node_of(q: &Q, cp: CpRef) -> Uuid {
    let part = q.get::<PotentialPartition>(());
    match reached_point(q, cp).and_then(|c| part.potential_at(c.key())) {
        Some(p) => id_of_potential(p.id),
        None => {
            let joined = ew_derive::joined_points(q, cp);
            joined.first().unwrap_or(&cp).id().as_uuid()
        }
    }
}

/// The name a person gave the interruption point `cp` is of.
pub(crate) fn point_name(q: &Q, cp: CpRef) -> Option<String> {
    match &q.functions().get(cp.function)?.kind {
        FunctionKind::Ip(ip) => Some(ip.name.to_string()).filter(|n| !n.is_empty()),
        _ => None,
    }
}

/// The potential the ID `id` names: a definition's, or a connection point's that lies on it. A potential picked while
/// it had no definition is found by the same ID after it got one; a point no wire reaches yet is a potential to be.
pub(crate) fn potential_of_id(q: &Q, id: Uuid) -> Option<PotentialId> {
    let part = q.get::<PotentialPartition>(());
    if let Some(def) = q.potential_defs().get(Id::from_uuid(id)) {
        return part.potential_at(EndpointKey::of(&def.at)?).map(|p| p.id);
    }
    let lowest = PotentialId::Cp(Id::from_uuid(id));
    if part.get(lowest).is_some() {
        return Some(lowest);
    }
    part.potentials()
        .find(|p| p.cps.iter().any(|c| c.id().as_uuid() == id))
        .map(|p| p.id)
        .or_else(|| {
            let reached = reached_point(q, lone_point(q, id)?);
            Some(
                reached
                    .and_then(|c| part.potential_at(c.key()))
                    .map_or(lowest, |p| p.id),
            )
        })
}

/// The ID the potential at `end` is picked by: its definition's, else the connection point's itself, so that a
/// definition typed there stands where the person pointed (at a terminal's bare clamp, that of the clamp that is reached:
/// [`reached_point`]); at a junction the potential's lowest connection point's.
pub(crate) fn potential_at(q: &Q, end: EndpointKey) -> Option<Uuid> {
    let part = q.get::<PotentialPartition>(());
    let end = match end {
        EndpointKey::Cp(function, idx) => reached_point(q, CpRef { function, idx }).map_or(end, |c| c.key()),
        EndpointKey::Junction(_) => end,
    };
    let Some(p) = part.potential_at(end) else {
        let EndpointKey::Cp(function, idx) = end else {
            return None;
        };
        let id = CpRef { function, idx }.id().as_uuid();
        return lone_point(q, id).map(|_| id);
    };
    let own = match (p.id, end) {
        (PotentialId::Cp(_), EndpointKey::Cp(function, idx)) => p
            .cps
            .iter()
            .find(|c| c.function == function && c.idx == idx)
            .map(|c| c.id().as_uuid()),
        _ => None,
    };
    Some(own.unwrap_or_else(|| id_of_potential(p.id)))
}

/// The ID the potential `id` is picked by.
pub(crate) fn id_of_potential(id: PotentialId) -> Uuid {
    match id {
        PotentialId::Def(d) => d.as_uuid(),
        PotentialId::Cp(c) => c.as_uuid(),
    }
}

/// The name the potential picked by `id` prints; of a point no wire reaches yet the name a person gave it, else its own.
pub(crate) fn potential_title(q: &Q, id: Uuid) -> Option<String> {
    let potential = potential_of_id(q, id)?;
    if q.get::<PotentialPartition>(()).get(potential).is_none() {
        let cp = lone_point(q, id)?;
        return Some(point_name(q, cp).unwrap_or_else(|| ew_derive::cp_label(q, cp)));
    }
    Some(q.get::<PotentialNameOf>(potential).name.text.clone())
}

/// What a potential has, by whatever source.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Said {
    /// Its type.
    pub ptype: Option<PotentialType>,
    /// Its voltage in V.
    pub voltage: Option<Dec3>,
    /// AC or DC.
    pub ac_dc: Option<AcDc>,
}

/// What the potential `id` at the point `cp` has, by a definition, a pin or the flow; at a point no wire reaches yet, what
/// the pins that are one with it say, else what is on the other side of a breaker or a contact, as a wire there will have
/// it.
pub(crate) fn said_at(q: &Q, id: PotentialId, cp: CpRef) -> Said {
    let flow = |id| {
        let flow = q.get::<PotentialFlow>(id);
        flow.as_ref().as_ref().map(|e| Said {
            ptype: e.ptype.as_ref().map(|a| a.value.clone()),
            voltage: e.voltage.as_ref().map(|a| a.value),
            ac_dc: e.env.as_ref().and_then(|a| a.value.ac_dc.clone()),
        })
    };
    if let Some(said) = flow(id) {
        return said;
    }
    let points = ew_derive::joined_points(q, cp);
    let role = |cp: &CpRef| {
        let cps = q.get::<FunctionCps>(cp.function);
        cps.iter().find(|c| c.idx == cp.idx)?.potential_role.clone()
    };
    let beyond = passed_to(q, &points)
        .into_iter()
        .find_map(flow)
        .unwrap_or_default();
    let ptype = points.iter().find_map(role).or(beyond.ptype);
    match given_at(q, &points) {
        Some(given) => Said {
            ptype,
            voltage: Some(given.voltage),
            ac_dc: given.ac_dc,
        },
        None => Said { ptype, ..beyond },
    }
}

/// What the first of `points` that is a source's output gives.
pub(crate) fn given_at(q: &Q, points: &[CpRef]) -> Option<ew_derive::OutputVoltage> {
    points.iter().find_map(|cp| {
        let cps = q.get::<FunctionCps>(cp.function);
        cps.iter().find(|c| c.idx == cp.idx && c.source_output)?;
        ew_derive::output_at(q, *cp)
    })
}

/// The potentials on the other side of each breaker, fuse or contact that passes one of `points` on, each once.
pub(crate) fn passed_to(q: &Q, points: &[CpRef]) -> Vec<PotentialId> {
    let part = q.get::<PotentialPartition>(());
    let mut out = Vec::new();
    for cp in points {
        for (a, b) in &q.get::<FunctionLinksOf>(cp.function).passes {
            let other = match cp.idx {
                i if i == *a => *b,
                i if i == *b => *a,
                _ => continue,
            };
            if let Some(p) = part.potential_at(CpRef::new(cp.function, other).key())
                && !out.contains(&p.id)
            {
                out.push(p.id);
            }
        }
    }
    out
}

/// The change of the definitions `defs` to `values`: one `fields.set`, or one `fields.set_many`.
fn change(q: &Q, defs: &[Id<PotentialDef>], values: &[(String, Value)]) -> AnyCommand {
    let targets: Vec<String> = defs.iter().map(ToString::to_string).collect();
    let mut edits = Vec::new();
    for (path, value) in values {
        if path != "env.ac_dc" {
            edits.push(json!({"kind": "potential_def", "targets": targets, "path": path, "value": value}));
            continue;
        }
        // AC or DC is a leaf of the definition's environment: the frequency and the earthing stay.
        for def in defs {
            let Some(stored) = q.potential_defs().get(*def).map(|d| json!(d.env)) else {
                continue;
            };
            let mut env = stored.clone();
            match (env.as_object_mut(), value) {
                (Some(env), Value::Null) => {
                    env.remove("ac_dc");
                }
                (Some(env), v) => {
                    env.insert("ac_dc".to_owned(), v.clone());
                }
                (None, _) => {}
            }
            if env != stored {
                edits.push(json!({
                    "kind": "potential_def", "targets": [def.to_string()], "path": "env", "value": env,
                }));
            }
        }
    }
    match edits.as_mut_slice() {
        [one] => AnyCommand::named::<SetFields>(one.take()),
        _ => AnyCommand::named::<SetManyFields>(json!({ "edits": edits })),
    }
}

/// What the workshop sees of a wire that its potential gives: its size and its colour, as the lists print them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WireLook {
    /// The wire.
    pub wire: Uuid,
    /// Its cross-section, `1.5 mm²`.
    pub csa: Option<String>,
    /// Its colour, `BN`.
    pub colour: Option<String>,
    /// Whether it is a cable's core, whose size and colour are its cable's.
    pub core: bool,
}

impl Session {
    /// The size and colour of every wire of the project.
    pub fn wire_looks(&self) -> Vec<WireLook> {
        let q = self.query();
        q.get::<ew_derive::WireRecordSet>(())
            .iter()
            .map(|r| WireLook {
                wire: r.wire.id.as_uuid(),
                csa: r.csa.as_ref().and_then(|c| ew_derive::csa_with_unit(&c.value)),
                colour: r.colour.as_ref().map(|c| ew_derive::colour_text(&c.value)),
                core: r.wire.core.is_some(),
            })
            .collect()
    }

    /// The name the potential `id` names prints.
    pub fn potential_name(&self, id: Uuid) -> Option<String> {
        let q = self.query();
        potential_title(&q, id)
    }

    /// Whether `id` can stay picked: a record of the project, or a potential, which has a record only once it is
    /// defined.
    pub fn can_be_picked(&self, id: Uuid) -> bool {
        self.record_exists(id) || self.is_potential(id)
    }

    /// The ID the potential at `end` is picked by: its definition's, else that connection point's.
    pub fn potential_at_end(&self, end: TableEnd) -> Option<Uuid> {
        let at = match end {
            TableEnd::Cp { function, idx } => EndpointKey::Cp(Id::from_uuid(function), idx),
            TableEnd::Junction { id } => EndpointKey::Junction(Id::from_uuid(id)),
        };
        potential_at(&self.query(), at)
    }

    /// Whether `id` names a potential.
    pub fn is_potential(&self, id: Uuid) -> bool {
        let q = self.query();
        // Another record is no connection point: most of what is picked ends here.
        q.potential_defs().get(Id::from_uuid(id)).is_some()
            || (!self.record_exists(id) && potential_of_id(&q, id).is_some())
    }

    /// The command that defines the potential at `at` by `values` ([`DefineAt`]); `None` where nothing names it.
    pub fn define_potential(&self, at: &DefineAt, values: &[(String, Value)]) -> Option<AnyCommand> {
        at.command(&self.query(), values)
    }

    /// What `text`, typed as a potential's `path` (a member of its definition), sets: each member with its value,
    /// null where the text clears it. A voltage is typed with its unit and its current (`230 V AC`, `24VDC`, `24`) and
    /// says both: without AC or DC the potential's own is cleared.
    ///
    /// # Errors
    ///
    /// Why the text does not read: a voltage in words of its own, the others as their fields' types say it.
    pub fn potential_values(&self, path: &str, text: &str) -> Result<Vec<(String, Value)>, InputError> {
        self.potential_values_of(path, text, self.decimal_comma())
    }

    /// [`Session::potential_values`] as a writer of the mark `comma` reads the text.
    pub(crate) fn potential_values_of(
        &self,
        path: &str,
        text: &str,
        comma: bool,
    ) -> Result<Vec<(String, Value)>, InputError> {
        let (input, current) = potential_input("potential_def", path, text);
        let parsed = self.parse_field("potential_def", path, &input, Some(comma));
        if path != "voltage" {
            return Ok(vec![(path.to_owned(), parsed?.value)]);
        }
        let voltage = parsed
            .map_err(|why| {
                InputError::Invalid(match why {
                    InputError::Ambiguous {
                        words: Some(words), ..
                    } => words,
                    _ => text!("refusal-potential-voltage", text.trim()),
                })
            })?
            .value;
        let current = current.map_or(Value::Null, |(_, v)| v);
        Ok(vec![
            (path.to_owned(), voltage),
            ("env.ac_dc".to_owned(), current),
        ])
    }

    /// The one command that gives the potential `potential` (its ID, [`Session::potential_at_end`]) the values `values`
    /// ([`Session::potential_values`]): its definitions changed, or the potential defined where it has none.
    ///
    /// # Errors
    ///
    /// In words, where a voltage alone is typed on a potential nobody named, or the potential is no longer there.
    pub fn potential_command(
        &self,
        potential: Uuid,
        values: &[(String, Value)],
    ) -> Result<AnyCommand, crate::Text> {
        self.potentials_command(&[potential], values)
    }

    /// What an edit of the potential `potential` names changes: every definition it has, on whatever page it stands,
    /// else `potential` itself (one nobody defined).
    pub fn potential_definitions(&self, potential: Uuid) -> Vec<Uuid> {
        let q = self.query();
        let part = q.get::<PotentialPartition>(());
        let own = potential_of_id(&q, potential).and_then(|id| part.get(id));
        match own.map(|p| p.defs.as_slice()).unwrap_or_default() {
            [] => vec![potential],
            defs => defs.iter().map(|d| d.as_uuid()).collect(),
        }
    }

    /// [`Session::potential_command`] of several potentials: every one of them has a definition, or there is only one.
    pub(crate) fn potentials_command(
        &self,
        potentials: &[Uuid],
        values: &[(String, Value)],
    ) -> Result<AnyCommand, crate::Text> {
        let q = self.query();
        let part = q.get::<PotentialPartition>(());
        let mut defs = Vec::new();
        let mut open = Vec::new();
        for picked in potentials {
            let id = potential_of_id(&q, *picked).ok_or_else(|| text!("table-no-record"))?;
            match part.get(id).map(|p| p.defs.as_slice()).unwrap_or_default() {
                [] if open.iter().all(|(o, _)| *o != id) => open.push((id, *picked)),
                [] => {}
                own => defs.extend(own.iter().copied()),
            }
        }
        defs.sort_unstable();
        defs.dedup();
        match (defs.is_empty(), open.as_slice()) {
            (false, []) => Ok(change(&q, &defs, values)),
            (true, [(one, picked)]) => DefineAt::of(&q, *one, *picked)
                .and_then(|at| at.command(&q, values))
                .ok_or_else(|| text!("refusal-potential-unnamed")),
            _ => Err(text!("narrowed-potentials")),
        }
    }
}
