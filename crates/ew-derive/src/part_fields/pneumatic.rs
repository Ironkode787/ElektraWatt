// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The kind a pneumatic part is (doc 07 §5.14 rule 3), read from the part and the function definitions of its pieces and
//! never stored, and which of its pins are ports and which clamps (§5.14.2): what the declaration's [`super::Has`] asks
//! of a pneumatic part.

use ew_ids::{Id, v5};
use ew_schema::{
    Actuator, ContactKind, CylinderActing, Discipline, FnDef, Part, PartKind, PiecePins, TemplateFn,
    listed_under,
};

/// The function definitions of a part's template entries, in the template's order, each where a library holds it
/// (`None` where it cannot be read: its library is missing): what the part's kind, its ports and its coils are read
/// from beside its own members (doc 07 §5.14). [`Pieces::default`] knows none: every pin is a clamp, and the kind is
/// what the part's own members say (its kind, its pneumatic section, its own Listed under).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Pieces(pub Vec<Option<FnDef>>);

/// A pneumatic part's kind (doc 07 §5.14): a card of What is it?'s group Pneumatics, in the cards' order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PneuKind {
    /// A valve on its own: its function, its coils, its ports.
    Valve,
    /// A valve of a valve terminal: its coils inside it.
    TerminalValve,
    /// A valve terminal: its positions.
    ValveTerminal,
    /// A cylinder: its piston and its stroke.
    Cylinder,
    /// A gripper or a rotary drive.
    Gripper,
    /// A sensor on a cylinder or in a line.
    Sensor,
    /// A filter, a regulator, a service unit.
    AirPreparation,
    /// A flow control or a check valve.
    Flow,
    /// A fitting a tube's end takes in a port.
    Fitting,
    /// A tube sold by the metre.
    Tube,
    /// Any other pneumatic device: a silencer, an ejector, a suction cup.
    Other,
}

impl PneuKind {
    /// The function categories the kind's card is for (doc 07 §5.14 rule 2), each a category (`AirPreparation`) or a
    /// category and its second level (`CylinderFluid.Gripper`): the one place that says which functions a card is for.
    /// What it is lists their pieces first, the kind of a part is read by them (rule 3) and Choose part…'s New part…
    /// finds its card by them (rule 11). Empty for a kind its part says itself (a valve terminal, a fitting, a tube) and
    /// for the fall-back, which is for every pneumatic function the others leave.
    pub fn categories(self) -> &'static [&'static str] {
        match self {
            PneuKind::Valve | PneuKind::TerminalValve => &["ValveDirectional"],
            PneuKind::Cylinder => &["CylinderFluid"],
            PneuKind::Gripper => &["CylinderFluid.Gripper", "CylinderFluid.SemiRotary"],
            PneuKind::Sensor => &["SensingPosition.CylinderSensor", "FluidSensor", "Vacuum.Switch"],
            PneuKind::AirPreparation => &["AirPreparation"],
            PneuKind::Flow => &["FlowControl", "FlowLogic"],
            PneuKind::ValveTerminal | PneuKind::Fitting | PneuKind::Tube | PneuKind::Other => &[],
        }
    }

    /// Whether the kind's card is for a function of category `first` and second level `second`: a category it names
    /// with its second level, or one it names alone.
    pub fn is_for(self, first: &str, second: &str) -> bool {
        self.categories().iter().any(|c| match c.split_once('.') {
            Some((a, b)) => a == first && b == second,
            None => *c == first,
        })
    }

    /// The kind whose card is for a function of category `first` and second level `second` (rule 3.5): the card that
    /// names the second level before the one that names the category alone, so a gripper is a gripper, not a cylinder;
    /// the valves' card is Valve. `None` for a function no card names.
    pub fn of_function(first: &str, second: &str) -> Option<PneuKind> {
        const ORDER: [PneuKind; 6] = [
            PneuKind::Valve,
            PneuKind::Cylinder,
            PneuKind::Gripper,
            PneuKind::Sensor,
            PneuKind::AirPreparation,
            PneuKind::Flow,
        ];
        let named = |k: &PneuKind| k.categories().iter().any(|c| *c == format!("{first}.{second}"));
        ORDER
            .iter()
            .find(|k| named(k))
            .or_else(|| ORDER.iter().find(|k| k.is_for(first, second)))
            .copied()
    }
}

/// Whether a connection point of discipline `d` takes a tube, not a wire: pneumatic, vacuum or hydraulic.
pub fn is_fluid(d: &Discipline) -> bool {
    matches!(
        d,
        Discipline::Pneumatic | Discipline::Vacuum | Discipline::Hydraulic
    )
}

impl Pieces {
    /// The pieces of part `p`, each read by `fndef`: what the caller finds for a template entry (a project's held copy,
    /// a library's, the starter's).
    pub fn read(p: &Part, fndef: impl Fn(&TemplateFn) -> Option<FnDef>) -> Pieces {
        Pieces(p.function_template.iter().map(fndef).collect())
    }

    /// The pieces of a part the project holds, each by the project's copy of its function definition.
    pub fn held(q: &crate::Q, p: &Part) -> Pieces {
        Pieces::read(p, |t| {
            let copy: Id<FnDef> = v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid());
            q.fndefs().get(copy).map(|c| c.item.clone())
        })
    }

    /// The template entries of `p` with their function definitions, as far as both reach.
    fn entries<'a>(&'a self, p: &'a Part) -> impl Iterator<Item = (&'a TemplateFn, Option<&'a FnDef>)> {
        p.function_template
            .iter()
            .enumerate()
            .map(|(k, t)| (t, self.0.get(k).and_then(Option::as_ref)))
    }

    /// The category part `p` is listed under, its first and its second level, by the one rule ([`listed_under`]): his
    /// own Listed under, else the main piece's function's.
    pub fn listed(&self, p: &Part) -> Option<(String, String)> {
        let (a, b, _) = listed_under(
            p.category.clone(),
            self.entries(p).map(|(t, d)| (t.main, d)),
            |d| d.map(|d| d.category.clone()),
        )?;
        Some((a.as_str().to_owned(), b.as_str().to_owned()))
    }

    /// Whether a piece of `p` has a pneumatic port: its function has a connection point of a fluid discipline.
    pub fn has_port(&self, p: &Part) -> bool {
        self.entries(p)
            .any(|(_, d)| d.is_some_and(|d| d.cps.iter().any(|c| is_fluid(&c.discipline))))
    }

    /// Whether a piece of `p` has an electrical point (a valve's coil, a sensor's contact), wired or inside the valve: what
    /// the technical data's electrical values of a pneumatic part are for (doc 07 §5.14 rule 8).
    pub fn has_electrical(&self, p: &Part) -> bool {
        self.entries(p)
            .any(|(_, d)| d.is_some_and(|d| d.cps.iter().any(|c| c.discipline == Discipline::Electrical)))
    }

    /// Whether a piece of `p` is a source's: its function has an output.
    pub(super) fn has_output(&self, p: &Part) -> bool {
        self.entries(p)
            .any(|(_, d)| d.is_some_and(|d| d.cps.iter().any(|c| c.source_output)))
    }

    /// Whether `p` has coil pieces, each inside its valve: a piece on a coil function whose connection points are all
    /// not physical, as the solenoid of a valve on a valve terminal (rule 3.4).
    fn coils_inside(&self, p: &Part) -> bool {
        let coils: Vec<&FnDef> = (self.entries(p))
            .filter_map(|(_, d)| d.filter(|d| d.contact_kind == ContactKind::Coil))
            .collect();
        !coils.is_empty() && coils.iter().all(|d| d.cps.iter().all(|c| !c.physical))
    }

    /// The names the functions of the pieces of `p` without named pins give their connection points, which the sheet
    /// shows greyed in the cells of Pins.
    pub(super) fn unnamed_pins<'a>(&'a self, p: &'a Part) -> impl Iterator<Item = &'a str> {
        self.entries(p)
            .filter(|(t, d)| t.pins(*d) == PiecePins::Points)
            .filter_map(|(_, d)| d)
            .flat_map(|d| d.cps.iter().map(|c| c.designation.as_str()))
    }

    /// Whether pin `idx` of `p` is a port (§5.14.2): the connection point it stands for, of its piece's function
    /// definition, has a fluid discipline. A pin of no piece, or of a piece whose function cannot be read, is a clamp.
    pub fn is_port(&self, p: &Part, idx: u16) -> bool {
        self.entries(p).any(|(t, d)| {
            let Some(k) = t.cps.iter().position(|c| *c == idx) else {
                return false;
            };
            d.and_then(|d| d.cps.as_slice().get(k))
                .is_some_and(|c| is_fluid(&c.discipline))
        })
    }

    /// Whether pin `idx` of `p` waits for a piece (doc 07 §5.14.5): the part has pieces and none has it
    /// ([`TemplateFn::pins`]: an imported sensor's wires beside its mark, a pin beside pieces that name none).
    pub fn waits(&self, p: &Part, idx: u16) -> bool {
        !p.function_template.is_empty() && !self.entries(p).any(|(t, d)| t.pins(d).has(idx))
    }

    /// Whether template entry `k` of `p` is a piece whose pins take wires: its function has a wired electrical point,
    /// or cannot be read, or is a box's (whose pins are the part's own); not a piece of ports alone, a coil inside a
    /// valve, or a mark, which takes no pin.
    pub fn wired_piece(&self, p: &Part, k: usize) -> bool {
        match self.0.get(k).and_then(Option::as_ref) {
            None => p.function_template.get(k).is_some(),
            Some(d) if d.cps.is_empty() => !d.is_mark(),
            Some(d) => d.cps.iter().any(|c| c.physical && !is_fluid(&c.discipline)),
        }
    }

    /// Whether `p` has a clamp: a pin that is no port and no wire of a cable moulded on it, or a piece whose pins take
    /// wires (named or not yet).
    pub fn has_clamp(&self, p: &Part) -> bool {
        p.cp_pattern
            .iter()
            .any(|c| !self.is_port(p, c.idx) && !crate::lead::moulded_pin(p, c))
            || (0..p.function_template.len()).any(|k| self.clamped_piece(p, k))
    }

    /// Whether template entry `k` of `p` is a piece a wire is landed on: its pins take wires ([`Self::wired_piece`]) and
    /// not each of them is a wire of the cable moulded on the part, as those of a piece without named pins are.
    pub(super) fn clamped_piece(&self, p: &Part, k: usize) -> bool {
        let def = self.0.get(k).and_then(Option::as_ref);
        let takes = |idx: u16| (p.function_template.get(k)).is_some_and(|t| t.pins(def).has(idx));
        let mut pins = p.cp_pattern.iter().filter(|c| takes(c.idx)).peekable();
        self.wired_piece(p, k)
            && match pins.peek() {
                None => !crate::lead::moulded_on(p),
                Some(_) => pins.any(|c| !crate::lead::moulded_pin(p, c)),
            }
    }
}

/// The mode of operation a cylinder's, a gripper's or a drive's piece of part `p` draws (doc 07 §5.14 rule 5): two
/// consumer ports (A and B) double-acting, one single-acting; `None` without such a piece.
pub fn acting_drawn(p: &Part, pieces: &Pieces) -> Option<CylinderActing> {
    let ports = (pieces.entries(p))
        .filter_map(|(_, d)| d)
        .filter(|d| d.category.0.as_str() == "CylinderFluid")
        .map(|d| crate::drive_column::actuator_ports(d).len())
        .sum::<usize>();
    match ports {
        0 => None,
        1 => Some(CylinderActing::Single),
        _ => Some(CylinderActing::Double),
    }
}

/// The solenoids valve function `d`'s switching model names (doc 07 §5.14 rule 4), each once in their order: 14 for a
/// monostable valve, 14 and 12 for a bistable one; none for a valve worked otherwise or a function of no valve.
pub fn solenoids_of(d: &FnDef) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let actuators = (d.valve_model.iter())
        .flat_map(|m| m.sections.iter())
        .flat_map(|s| s.actuation.iter());
    for a in actuators {
        if let Actuator::Solenoid { solenoid } = &a.actuator
            && !out.iter().any(|s| s == solenoid.as_str())
        {
            out.push(solenoid.as_str().to_owned());
        }
    }
    out
}

/// The pneumatic kind of part `p` (doc 07 §5.14 rule 3), the first of these that holds, never stored: a tube; a
/// fitting; a valve terminal; a valve for a terminal; the card whose categories hold its main function's (by Listed
/// under); any other part with a pneumatic section or a piece with a pneumatic port. `None`: no pneumatic part. A
/// fitting is an accessory with a pneumatic section as the Fitting card begins it, or a part with a fitting's data.
pub fn pneumatic_kind(p: &Part, pieces: &Pieces) -> Option<PneuKind> {
    let fluid = p.sections.fluid.as_ref();
    if p.kind == PartKind::Tube {
        return Some(PneuKind::Tube);
    }
    if fluid.is_some_and(|f| f.fitting.is_some()) || (p.kind == PartKind::Accessory && fluid.is_some()) {
        return Some(PneuKind::Fitting);
    }
    if fluid.is_some_and(|f| f.positions.is_some() || f.position_range.is_some() || !f.pins.is_empty()) {
        return Some(PneuKind::ValveTerminal);
    }
    let listed = pieces.listed(p);
    if let Some((first, second)) = &listed {
        if PneuKind::TerminalValve.is_for(first, second) && pieces.coils_inside(p) {
            return Some(PneuKind::TerminalValve);
        }
        if let Some(kind) = PneuKind::of_function(first, second) {
            return Some(kind);
        }
    }
    (fluid.is_some() || pieces.has_port(p)).then_some(PneuKind::Other)
}
