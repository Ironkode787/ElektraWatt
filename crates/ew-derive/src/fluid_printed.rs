// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a pneumatics page and its lists print of a fluid device (doc 11 §8.4): its **value** ([`fluid_value`]), its
//! **closed ports** ([`closed_ports`]) with the plug that fits one ([`plug_size`], [`port_size`]), and the lines that
//! name a valve terminal's modules ([`module_lines`]).

use ew_ids::Id;
use ew_mltext::{MlText, natural_key};
use ew_model::EndpointKey;
use ew_schema::{
    Channel, ChannelKind, ClosureKind, ConnectionKind, Device, FnDef, Function, LibRef, Part, PartRef,
    Representation, SlotKind, SymbolDef,
};
use ew_units::Nm;

use crate::fluid::is_fluid;
use crate::port_ends::{PortEnd, port_end};
use crate::{ChannelAddr, ChannelAddresses, CpRef, FunctionCps, MediumTransform, Q, cp_label, short_tag};

/// The value of a fluid device, in every language of the program (doc 11 §8.4 rules 1 and 2): of a source (a function
/// of the category group `Source`) the medium that stands at its port with its pressure; of a pressure regulator or a
/// service unit the pressure it is set to; of a device whose part has a cylinder's data its sizes ([`cylinder_sizes`]).
/// Empty for every other device, and while the value is not known. The page and the device list print it from here alone
/// ([`crate::tech_data_with_value`]).
pub fn fluid_value(q: &Q, device: Id<Device>) -> MlText {
    let source = |f: Id<Function>| {
        let def = q.fndefs().get(q.functions().get(f)?.def)?;
        if def.item.category.1.as_str() != "Source" {
            return None;
        }
        let cps = q.get::<FunctionCps>(f);
        let port = cps.iter().find(|c| is_fluid(&c.discipline))?.idx;
        let net = crate::node_net(q, EndpointKey::Cp(f, port));
        Some(crate::medium_text(q, net)).filter(|t| !t.is_empty())
    };
    let set = |f: Id<Function>| match crate::transform_of(q, f)? {
        MediumTransform::Regulator { set: Some(p), .. } => {
            Some(crate::text::in_languages_of_quantity(q, p, |p| {
                text!("fluid-value-set", p)
            }))
        }
        _ => None,
    };
    let mut functions: Vec<Id<Function>> = q.idx().functions_of_device(device).collect();
    functions.sort();
    functions
        .into_iter()
        .find_map(|f| source(f).or_else(|| set(f)))
        .or_else(|| {
            let part = q.devices().get(device)?.own_part()?.part.copy;
            let part = q.parts().get(part)?;
            let c = part.item.sections.fluid.as_ref()?.cylinder.as_ref()?;
            let sizes = cylinder_sizes(c.piston, c.rod, c.stroke)?;
            Some(crate::text::in_languages_with_quantities(
                q,
                &format!("{sizes} mm"),
            ))
        })
        .unwrap_or_default()
}

/// What a text field of a symbol prints.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FieldText {
    /// The text, line by line.
    pub text: String,
    /// Whether its last line is the device's value, which the program adds.
    pub value: bool,
}

/// What the function-text field of symbol `rep` of `device`, drawn with `symbol`, prints where its text is `text` (doc 11
/// §8.4 rule 3): a fluid symbol without a technical-data field prints the device's value ([`fluid_value`]) on a line of
/// its own under it, alone where the text is empty; every other symbol the text. The page and what measures the page's
/// texts read it; which way the added line grows is [`crate::field_fit`]'s.
pub fn text_with_value(
    q: &Q,
    rep: &Representation,
    symbol: &SymbolDef,
    device: Id<Device>,
    text: &str,
) -> FieldText {
    let typed = || FieldText {
        text: text.to_owned(),
        value: false,
    };
    let fluid = |f: &Id<Function>| q.get::<FunctionCps>(*f).iter().any(|c| is_fluid(&c.discipline));
    let own_field = symbol.text_slots.iter().any(|s| s.kind == SlotKind::TechData);
    if own_field || !rep.functions.iter().any(fluid) {
        return typed();
    }
    let value = fluid_value(q, device);
    let with = |text: String| FieldText { text, value: true };
    match (text, crate::printed_text(q, &value)) {
        (_, "") => typed(),
        ("", value) => with(value.to_owned()),
        (text, value) => with(format!("{text}\n{value}")),
    }
}

/// A cylinder's sizes as every place prints them, in millimetres without the unit ("32/12 × 100": piston, rod and
/// stroke; "32 × 100" without a rod diameter); `None` without a piston and a stroke.
pub fn cylinder_sizes(piston: Option<Nm>, rod: Option<Nm>, stroke: Option<Nm>) -> Option<String> {
    let mm = crate::mm_micro;
    let (piston, stroke) = (piston.filter(|n| n.0 > 0)?, stroke.filter(|n| n.0 > 0)?);
    Some(match rod.filter(|n| n.0 > 0) {
        Some(rod) => format!("{}/{} × {}", mm(piston), mm(rod), mm(stroke)),
        None => format!("{} × {}", mm(piston), mm(stroke)),
    })
}

/// One closed port of a device (doc 11 §8.4 rule 6).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClosedPort {
    /// Its device; `None` for a function without one.
    pub device: Option<Id<Device>>,
    /// Its function.
    pub function: Id<Function>,
    /// The port's index in the function.
    pub idx: u16,
    /// The port's name ("2").
    pub port: String,
    /// The port as `DT:port`.
    pub text: String,
    /// What closes it.
    pub kind: ClosureKind,
    /// The part that closes it, if any.
    pub part: Option<PartRef>,
}

/// The closed ports of function `f` in port order. A port that carries a closure and a fluid line, as a file written
/// before a line opened its port may hold, is no closed port: the line stands there.
pub fn closed_ports(q: &Q, f: Id<Function>) -> Vec<ClosedPort> {
    let Some(function) = q.functions().get(f) else {
        return Vec::new();
    };
    if function.cp_overrides.iter().all(|o| o.closure.is_none()) {
        return Vec::new();
    }
    let lined = |idx: u16| {
        q.idx()
            .connections_at_cp(f, idx)
            .any(|c| (q.connections().get(c)).is_some_and(|c| matches!(c.kind, ConnectionKind::Fluid(_))))
    };
    q.get::<FunctionCps>(f)
        .iter()
        .filter_map(|cp| {
            let closure = function.cp_overrides.get(&cp.idx)?.closure.clone()?;
            (!lined(cp.idx)).then(|| ClosedPort {
                device: function.device,
                function: f,
                idx: cp.idx,
                port: cp.designation.clone(),
                text: cp_label(q, CpRef::new(f, cp.idx)),
                kind: closure.kind,
                part: closure.part,
            })
        })
        .collect()
}

/// Every closed port of the project, in the natural order of their names.
pub fn all_closed_ports(q: &Q) -> Vec<ClosedPort> {
    let mut out: Vec<ClosedPort> = q.functions().ids().flat_map(|f| closed_ports(q, f)).collect();
    out.sort_by_cached_key(|p| (natural_key(&p.text), p.function, p.idx));
    out
}

/// What a port is and its size (doc 11 §2.8 rule 1), as its data names them.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum PortSize {
    /// An internal thread, in capitals ("G1/8").
    Thread(String),
    /// A push-in port for a tube of this outer diameter.
    PushIn(Nm),
    /// An external thread, in capitals.
    ExternalThread(String),
    /// A stem of this diameter.
    Stem(Nm),
    /// A barb for a tube of this inner diameter.
    Barb(Nm),
}

impl PortSize {
    /// What goes together with it: the external thread a threaded port takes and the port an external thread goes
    /// into, the stem a push-in port takes and the port a stem goes into; `None` for a barb, which takes a tube alone.
    pub fn counterpart(self) -> Option<PortSize> {
        match self {
            PortSize::Thread(t) => Some(PortSize::ExternalThread(t)),
            PortSize::ExternalThread(t) => Some(PortSize::Thread(t)),
            PortSize::PushIn(od) => Some(PortSize::Stem(od)),
            PortSize::Stem(od) => Some(PortSize::PushIn(od)),
            PortSize::Barb(_) => None,
        }
    }

    /// Its size alone: the thread, or the diameter in mm.
    pub fn measure(&self) -> ew_l10n::TextArg {
        match self {
            PortSize::Thread(t) | PortSize::ExternalThread(t) => t.into(),
            PortSize::PushIn(d) | PortSize::Stem(d) | PortSize::Barb(d) => crate::mm_micro(*d).into(),
        }
    }

    /// It in words: "a push-in port of 6 mm", "port thread G1/8", "external thread G1/8".
    pub fn words(&self) -> ew_l10n::Text {
        match self {
            PortSize::Thread(t) => text!("port-size-thread", t.clone()),
            PortSize::PushIn(od) => text!(
                "port-size-push-in",
                ew_l10n::TextArg::Measured(crate::mm_micro(*od))
            ),
            PortSize::ExternalThread(t) => text!("port-size-external", t.clone()),
            PortSize::Stem(od) => text!("port-size-stem", ew_l10n::TextArg::Measured(crate::mm_micro(*od))),
            PortSize::Barb(id) => text!("port-size-barb", ew_l10n::TextArg::Measured(crate::mm_micro(*id))),
        }
    }
}

/// The size of the port `port` of function `f`, by its own part's data and its module's ([`crate::port_data`]).
pub fn port_size(q: &Q, f: Id<Function>, port: &str) -> Option<PortSize> {
    port_end(q, f, port).size()
}

/// Whether the FnDef `def` is a plug: a fluid fitting of the category group `Plug`.
pub fn is_plug_def(def: &FnDef) -> bool {
    def.category.0.as_str() == "FluidFitting" && def.category.1.as_str() == "Plug"
}

/// Whether `part` is a plug: its main function is one, as `is_plug` tells of the entry's FnDef (the caller reads it
/// where it holds the definitions: a project, a library).
pub fn is_plug_part(part: &Part, is_plug: impl Fn(&LibRef) -> bool) -> bool {
    (part.function_template.iter())
        .find(|e| e.main)
        .is_some_and(|e| is_plug(&e.fndef))
}

/// The port a plug part of the sections `sections` closes: what its one port goes together with
/// ([`PortSize::counterpart`]); `None` for a part whose data name no size, or more than one port.
pub fn plug_size(sections: &ew_schema::PartSections) -> Option<PortSize> {
    match sections.fluid.as_ref()?.ports.as_slice() {
        [one] => PortEnd::read(Some(one), true).size()?.counterpart(),
        _ => None,
    }
}

/// The lines that name a valve terminal's modules without valve positions (doc 11 §8.4 rule 15), in the order of the
/// terminal: each module's tag with the addresses of its channels, of each kind the first and the last ("-201K1-K1: I0.0
/// … I0.7"), its inputs before its outputs; its part number for a module without addresses. None for a multipin
/// terminal, which has no modules.
pub fn module_lines(q: &Q, terminal: Id<Device>) -> Vec<String> {
    if !crate::is_valve_terminal(q, terminal) {
        return Vec::new();
    }
    let devices = q.devices();
    crate::fluid::ordered_children(q, terminal)
        .into_iter()
        .filter(|c| devices.get(*c).is_some_and(|d| crate::in_module_row(d)))
        .filter(|c| crate::valve_positions(q, *c).is_none())
        .map(|c| {
            let ranges = address_ranges(q, c);
            let says = if ranges.is_empty() {
                crate::part_number(q, c)
            } else {
                ranges.join(", ")
            };
            let tag = short_tag(q, c);
            if says.is_empty() {
                tag
            } else {
                format!("{tag}: {says}")
            }
        })
        .collect()
}

/// The addresses of a module's channels by kind, the first and the last of each ("I2.0 … I2.7"), the inputs first.
fn address_ranges(q: &Q, module: Id<Device>) -> Vec<String> {
    let channels = q.table::<Channel>();
    let mut kinds: Vec<(ChannelKind, String, String)> = Vec::new();
    for e in q.get::<ChannelAddresses>(module).iter() {
        let (ChannelAddr::At { text, .. }, Some(c)) = (&e.address, channels.get(e.channel)) else {
            continue;
        };
        match kinds.iter_mut().find(|(k, ..)| *k == c.kind) {
            Some((_, _, last)) => last.clone_from(text),
            None => kinds.push((c.kind.clone(), text.clone(), text.clone())),
        }
    }
    kinds.sort_by_key(|(k, ..)| matches!(k, ChannelKind::Do | ChannelKind::Ao));
    kinds
        .into_iter()
        .map(|(_, first, last)| {
            if first == last {
                first
            } else {
                format!("{first} … {last}")
            }
        })
        .collect()
}

/// Whether the port `idx` of function `f` is joined to another by a gallery of its valve terminal (doc 11 §5.2): it is no
/// open end, whatever line it lacks.
pub fn gallery_joined(q: &Q, f: Id<Function>, idx: u16) -> bool {
    let Some(device) = q.functions().get(f).and_then(|f| f.device) else {
        return false;
    };
    let at = EndpointKey::Cp(f, idx);
    let joins = |t: Id<Device>| {
        let segments = q.get::<crate::Galleries>(t);
        segments
            .iter()
            .any(|s| s.members.len() > 1 && s.members.contains(&at))
    };
    crate::parent_chain(q, device).into_iter().any(joins)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MM: i64 = 1_000_000;

    #[test]
    fn cylinder_sizes_omits_zero_rod() {
        assert_eq!(
            cylinder_sizes(Some(Nm(25 * MM)), Some(Nm(0)), Some(Nm(300 * MM))).as_deref(),
            Some("25 × 300")
        );
        assert_eq!(
            cylinder_sizes(Some(Nm(25 * MM)), Some(Nm(10 * MM)), Some(Nm(300 * MM))).as_deref(),
            Some("25/10 × 300")
        );
        assert_eq!(
            cylinder_sizes(Some(Nm(25 * MM)), None, Some(Nm(300 * MM))).as_deref(),
            Some("25 × 300")
        );
    }
}
