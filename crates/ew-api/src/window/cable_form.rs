// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Cable form below the shell: the selected wires as a cable's cores, in one step.
//!
//! - **The type** is what a person writes: `3G1.5` (three cores, the last green-yellow), `4x0.75` (no green-yellow),
//!   `2 x 1,5 mm²`, `2X AWG20`, `4G 250 kcmil` (the cross-section read as Properties reads one), or a cable part's
//!   number ([`Session::layout_part_offers`]). The form shows a cable's type in the one wording of
//!   [`ew_derive::cable_type_text`], and reads it back as the cable's own cores. A written type's cores follow the
//!   harmonised colours of HD 308 S2 up to five cores (`2x`: BN BU; `3x`: BN BK GY; `4x`: BU BN BK GY; `2G`: BN
//!   GNYE; `3G`: BN BU GNYE; `4G`: BN BK GY GNYE; `5G`: BN BK GY BU GNYE), and are numbered black cores beyond, the
//!   green-yellow last; each core takes the written cross-section. A part's cores are the part's, as New cable…
//!   makes them, a cross-section in AWG or kcmil and a colour code outside the project's colour table kept; Apply
//!   refuses a code the colour profile does not know (a foreign `BR`) in words, as the engine does anywhere.
//! - **The rows** are the wires with the core each gets ([`Session::cable_form`]): the cores of the cable one of the
//!   wires already belongs to, then the other wires; a wire keeps its core. A new one takes a core by what its
//!   potential says it is ([`Session::assign_cores`]: its type, or without one a name that is a type's own word, `N`,
//!   `PE`, `L1`…): an N the blue core, a PE the green-yellow one, and the others, in the rows' order, the type's next
//!   free core that is not green-yellow (HD 308 S2). A row whose core is emptied leaves the cable.
//! - **A device's lead** (doc 08 §7.2): where every wire ends on one device that is no terminal, at a pin named by a
//!   conductor's colour (a sensor's BN, BK and BU), each wire takes the core of its pin's colour, a written type of as
//!   many cores has the pins' colours, and a new cable is proposed the type of the last cable at another device of the
//!   same part (a pre-assembled one its length too), else the cable among the accessories of the device's part, else the
//!   type of the lead made last whose cores have these colours, else the cable part that fits best of those whose cores
//!   have them.
//! - **The tick Pre-assembled** of a new cable is what the data say of its type ([`Session::maker_made`]): off for a cable
//!   sold by the metre, on where a part says that its maker made the ends.
//! - **Apply** ([`Session::cable_apply`]) is one `cable.apply`: one transaction, one undo step, whole or not at all. A
//!   new cable is made as `cable.create` makes it, its conductors listing their wires; an existing cable gets the
//!   cores it does not have yet with their wires (a core no wire takes, a shield, with none), its fields set (its tag,
//!   its cores' cross-section and colour where the type changes them, the wires that change core or leave), and the
//!   cores the type does not name deleted after the wires left them, so the cable reads as its type, as a cable
//!   part's cores replace a cable's; one that would keep a wire is refused in words, naming the type's cores. A type
//!   that is a cable part's number gives the cable that part. The length typed and the tick Pre-assembled are set in
//!   the same step.

use std::collections::{BTreeMap, BTreeSet};

use ew_commands::commands::{
    ApplyCable, AssignModeParam, AssignPart, ConductorSpec, KindName, SetFields, TargetRef,
};
use ew_derive::{PotentialPartition, core_colour};
use ew_ids::Id;
use ew_model::EndpointKey;
use ew_schema::{
    ColourCode, ColourSpec, Conductor, Connection, ConnectionKind, Csa, Device, IecColour, PotentialType,
};
use ew_units::Dec3;
use serde_json::{Value, json};

use crate::output::Uuid;
use crate::{AnyCommand, Session};

/// One core of a cable type: its identification, its colour and its cross-section, as a cable part stores them (an AWG
/// cross-section and a foreign colour code kept).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TypeCore {
    /// The core's identification (`BN`, `1`).
    pub core: String,
    /// Its colour, when the type gives one.
    pub colour: Option<ColourSpec>,
    /// Its cross-section, when the type gives one.
    pub csa: Option<Csa>,
    /// Whether this conductor is a cable shield.
    pub shield: bool,
    /// Optional twisted-pair index.
    pub pair: Option<u8>,
}

impl TypeCore {
    /// Whether the core is the single colour `code`.
    fn is(&self, code: IecColour) -> bool {
        self.colour == Some(ColourSpec::one(ColourCode::Iec(code)))
    }

    /// Whether the core is green-yellow, the protective conductor's colour.
    pub fn green_yellow(&self) -> bool {
        self.colour
            == Some(ColourSpec::two(
                ColourCode::Iec(IecColour::Gn),
                ColourCode::Iec(IecColour::Ye),
            ))
    }
}

/// What the Cable form shows for a selection ([`Session::cable_form`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CableForm {
    /// The cable one of the wires is a core of, if any (the form then edits it).
    pub cable: Option<Uuid>,
    /// That cable's tag as printed, else empty.
    pub tag: String,
    /// That cable's type in writing (`3G1.5`), else the proposed part's number (`EW-GEN-CBL-16`), else empty when no
    /// part fits (or the written size in the pins' colours for a lead when nothing is known).
    pub type_text: String,
    /// The written type of rule 1's size (`3X16`, `4G2.5`) when no cable part fits a new cable (rule 5's line); empty
    /// otherwise.
    pub written_size: String,
    /// The thickest wire among the selected wires (rule 1), whose cross-section source the note under Type explains.
    pub size_wire: Option<Uuid>,
    /// The wires and the core each has or gets, in order.
    pub rows: Vec<(Uuid, String)>,
    /// That cable's length in metres as typed (`25`), for a new lead the length proposed (`2`, or the words of a length
    /// from the part), else empty (the form asks for it, as a bus line's does).
    pub length: String,
    /// The tick Pre-assembled: as the cable has it, for a new cable what its parts say ([`Session::maker_made`]).
    pub pre_assembled: bool,
    /// Whether the wires are a device's lead: no power or control cable is proposed for it, whose cores have other
    /// colours than its pins.
    pub lead: bool,
}

/// How a cable part suits the wires, best first: the list's order (doc 08 §7.2.1). Only `Fits` is ever proposed for
/// non-lead wires (or for a lead whose wires carry a size set by hand).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CableFit {
    /// Has a core for every wire and every non-shield core is at least as thick as the wires.
    Fits,
    /// Has a core for every wire, every core states a cross-section, and at least one is thinner than the wires.
    Thinner,
    /// Has a core for every wire, and at least one core states no cross-section.
    NoSize,
    /// Cannot take the wires (greyed in the list and refused by Apply with the same sentence).
    Skip(CableSkip),
}

/// Why a cable part in the Cable form cannot take the selected wires: shared by the list, typing, proposals and Apply.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CableSkip {
    /// It has no green-yellow core while a selected wire's potential says PE.
    NoPe,
    /// It has fewer non-PE cores than the selected non-PE wires.
    TooFewCores {
        /// Available non-PE cores on the cable part.
        have: usize,
        /// Selected non-PE wires that need a core.
        need: usize,
    },
}

impl CableSkip {
    /// The refusal text (key and arguments) for this reason, shared by the list's greyed rows, live typing and Apply.
    pub fn refused(&self) -> CableRefused {
        match *self {
            Self::NoPe => CableRefused {
                key: key!("form-cable-skip-no-pe"),
                args: Vec::new(),
            },
            Self::TooFewCores { have, need } => CableRefused {
                key: key!("form-cable-skip-few-cores"),
                args: vec![have.to_string(), need.to_string()],
            },
        }
    }
}

/// One cable part in the Cable form's type list ([`Session::cable_type_offers`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CableTypeOffer {
    /// Its part number.
    pub number: String,
    /// Its summary (`number · 7G0.75 · 1 2 3 4 5 6 GNYE`), without the shielded, thinner or no cross-section words.
    pub words: String,
    /// Whether the cable part has a shield conductor.
    pub shielded: bool,
    /// Its non-shield cores' colours, in core order.
    pub colours: Vec<Option<ColourSpec>>,
    /// How well this cable part suits the selected wires (doc 08 §7.2.1).
    pub fit: CableFit,
}

/// The one rule for how a cable part's non-shield cores suit `pe_wires` PE wires, `non_pe_wires` other wires and the
/// wires' size `wire_area` (doc 08 §7.2.1 rule 2): asks [`cores_skip`] first, then checks for missing cross-section,
/// then checks whether any non-shield core is thinner than `wire_area`.
fn cable_fit<'a>(
    cores: impl IntoIterator<Item = (Option<&'a ColourSpec>, Option<&'a Csa>)>,
    pe_wires: usize,
    non_pe_wires: usize,
    wire_area: Dec3,
) -> CableFit {
    let cores: Vec<(Option<&'a ColourSpec>, Option<&'a Csa>)> = cores.into_iter().collect();
    if let Some(skip) = cores_skip(cores.iter().map(|(c, _)| c.cloned()), pe_wires, non_pe_wires) {
        return CableFit::Skip(skip);
    }
    let mut areas = Vec::with_capacity(cores.len());
    for (_, csa) in &cores {
        let Some(area) = csa.and_then(|c| c.area_mm2()) else {
            return CableFit::NoSize;
        };
        areas.push(area);
    }
    if areas.is_empty() {
        return CableFit::NoSize;
    }
    if areas
        .iter()
        .any(|area| *area < wire_area && !Csa::same_area(*area, wire_area))
    {
        return CableFit::Thinner;
    }
    CableFit::Fits
}

/// The one rule for whether a cable part's non-shield cores can take `pe_wires` PE wires and `non_pe_wires` other
/// wires: `None` when it fits, else the reason it cannot be chosen or applied.
fn cores_skip(
    cores: impl Iterator<Item = Option<ColourSpec>>,
    pe_wires: usize,
    non_pe_wires: usize,
) -> Option<CableSkip> {
    let gnye = ColourSpec::two(ColourCode::Iec(IecColour::Gn), ColourCode::Iec(IecColour::Ye));
    let mut green_yellow_cores = 0usize;
    let mut total_cores = 0usize;
    for colour in cores {
        total_cores += 1;
        if colour.as_ref() == Some(&gnye) {
            green_yellow_cores += 1;
        }
    }
    let non_pe_cores = total_cores.saturating_sub(green_yellow_cores);
    if green_yellow_cores < pe_wires {
        Some(CableSkip::NoPe)
    } else if non_pe_cores < non_pe_wires {
        Some(CableSkip::TooFewCores {
            have: non_pe_cores,
            need: non_pe_wires,
        })
    } else {
        None
    }
}

/// The wires of a device's lead (module documentation).
struct Lead {
    /// The device.
    device: Id<Device>,
    /// The pins the wires end at, in the device's order: the wire, the pin's name and its colour.
    pins: Vec<(Uuid, String, ColourSpec)>,
}

impl Lead {
    /// Whether the cores coloured `cores` are the pins' colours, one core for each pin.
    fn has_the_colours<'c>(&self, cores: impl Iterator<Item = Option<&'c ColourSpec>>) -> bool {
        let mut left: Vec<&ColourSpec> = self.pins.iter().map(|(_, _, colour)| colour).collect();
        for core in cores {
            let Some(i) = left.iter().position(|c| Some(*c) == core) else {
                return false;
            };
            left.swap_remove(i);
        }
        left.is_empty()
    }

    /// The cores of a written type of `count` cores, green-yellow among them with `pe`, for this lead: the pins'
    /// colours; `None` where the type is another than the pins make.
    fn written_cores(&self, count: usize, pe: bool, csa: &Csa) -> Option<Vec<TypeCore>> {
        let green_yellow = self.pins.iter().any(|(_, name, _)| name == "GNYE");
        (self.pins.len() == count && green_yellow == pe).then(|| {
            (self.pins.iter())
                .map(|(_, name, colour)| TypeCore {
                    core: name.clone(),
                    colour: Some(colour.clone()),
                    csa: Some(csa.clone()),
                    shield: false,
                    pair: None,
                })
                .collect()
        })
    }
}

/// Why [`Session::cable_apply`] compiles no command: a text key and the texts it names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CableRefused {
    /// `error-cable-type` or `refusal-input-ambiguous` (the typed type), `error-cable-core-unknown` (the core, the
    /// type's cores) or `error-cable-core-twice` (the core).
    pub key: &'static str,
    /// The texts the key's pattern takes, in order.
    pub args: Vec<String>,
}

/// The written type `text` (module documentation): its core count, whether it has a green-yellow core and its
/// cross-section, read as Properties reads one (`1,5`, `1.5 mm²`, `AWG20`, `250 kcmil`); `None` when it is not a type.
/// It reads back every type [`ew_derive::cable_type_text`] writes with a cross-section (`3G1.5`, `2X AWG20`).
fn written_type(text: &str) -> Option<(usize, bool, Csa)> {
    let (count, pe, size) = written_parts(text)?;
    let csa = crate::output::given_csa(size)?;
    ((1..=99).contains(&count) && (count > 1 || !pe)).then_some((count, pe, csa))
}

/// A written type's core count, whether it has a green-yellow core, and its cross-section as typed: `3G1,5` is
/// (3, true, `1,5`).
fn written_parts(text: &str) -> Option<(usize, bool, &str)> {
    let t = text.trim();
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    let count: usize = t.get(..digits)?.parse().ok()?;
    let rest = t[digits..].trim_start();
    let sign = rest.chars().next()?;
    let pe = match sign.to_ascii_lowercase() {
        'g' => true,
        'x' | '×' => false,
        _ => return None,
    };
    Some((count, pe, &rest[sign.len_utf8()..]))
}

/// A length typed in metres as the form shows it (`25`), else empty.
fn length_metres(length: &ew_schema::LengthSource) -> String {
    match length {
        ew_schema::LengthSource::Manual(nm) => ew_derive::mm_exact(i128::from(nm.0) / 1000),
        _ => String::new(),
    }
}

/// The cores of a written type (module documentation).
pub(crate) fn written_cores(count: usize, pe: bool, csa: Csa) -> Vec<TypeCore> {
    let coloured: &[&str] = match (count, pe) {
        (2, false) => &["BN", "BU"],
        (3, false) => &["BN", "BK", "GY"],
        (4, false) => &["BU", "BN", "BK", "GY"],
        (2, true) => &["BN", "GNYE"],
        (3, true) => &["BN", "BU", "GNYE"],
        (4, true) => &["BN", "BK", "GY", "GNYE"],
        (5, true) => &["BN", "BK", "GY", "BU", "GNYE"],
        _ => &[],
    };
    if coloured.is_empty() {
        return numbered_cores(count, pe, csa);
    }
    coloured
        .iter()
        .map(|c| TypeCore {
            core: (*c).to_owned(),
            colour: core_colour(c),
            csa: Some(csa.clone()),
            shield: false,
            pair: None,
        })
        .collect()
}

/// `count` numbered black cores, the last green-yellow with a protective conductor (`pe`), each of cross-section
/// `csa`: a control cable's cores, and a written type's beyond five.
pub(crate) fn numbered_cores(count: usize, pe: bool, csa: Csa) -> Vec<TypeCore> {
    let csa = Some(csa);
    let numbered = count.saturating_sub(usize::from(pe));
    let mut cores: Vec<TypeCore> = (1..=numbered)
        .map(|n| TypeCore {
            core: n.to_string(),
            colour: core_colour("BK"),
            csa: csa.clone(),
            shield: false,
            pair: None,
        })
        .collect();
    if pe {
        cores.push(TypeCore {
            core: "GNYE".to_owned(),
            colour: core_colour("GNYE"),
            csa,
            shield: false,
            pair: None,
        });
    }
    cores
}

impl Session {
    /// The page the connection `wire` is drawn on, if any.
    pub fn wire_page(&self, wire: Uuid) -> Option<Uuid> {
        let page = self
            .query()
            .connections()
            .get(Id::<Connection>::from_uuid(wire))?
            .page?;
        Some(page.as_uuid())
    }

    /// The cable whose core the connection `wire` is, if any.
    pub fn cable_of_wire(&self, wire: Uuid) -> Option<Uuid> {
        let q = self.query();
        let ConnectionKind::Core(core) = q.connections().get(Id::from_uuid(wire))?.kind else {
            return None;
        };
        q.conductors().get(core).map(|c| c.cable.as_uuid())
    }

    /// The lead the wires `wires` are (module documentation): the one device, no terminal, at which every one of them
    /// ends, each at its own pin named by a colour. `None` without a wire, and where two devices are one.
    fn lead_of(&self, wires: &[Uuid]) -> Option<Lead> {
        /// A pin's index, the wire at it, its name and the colour it names.
        type Pin = (u16, Uuid, String, ColourSpec);
        let q = self.query();
        let mut at: BTreeMap<Id<Device>, Vec<Pin>> = BTreeMap::new();
        for w in wires {
            let c = q.connections().get(Id::<Connection>::from_uuid(*w))?;
            for end in [&c.a, &c.b] {
                let ew_schema::Endpoint::Cp(f, idx) = end else {
                    continue;
                };
                let Some(device) = q.functions().get(*f).and_then(|f| f.device) else {
                    continue;
                };
                if q.devices()
                    .get(device)
                    .is_none_or(|d| d.aspects.terminal.is_some())
                {
                    continue;
                }
                let cps = q.get::<ew_derive::FunctionCps>(*f);
                let Some(pin) = cps.iter().find(|cp| cp.idx == *idx) else {
                    continue;
                };
                if let Some(colour) = core_colour(&pin.designation) {
                    let pins = at.entry(device).or_default();
                    pins.push((*idx, *w, pin.designation.clone(), colour));
                }
            }
        }
        let mut leads = at.into_iter().filter(|(_, pins)| {
            let of: BTreeSet<Uuid> = pins.iter().map(|p| p.1).collect();
            let names: BTreeSet<&str> = pins.iter().map(|p| p.2.as_str()).collect();
            of.len() == wires.len() && names.len() == pins.len() && pins.len() == wires.len()
        });
        let (device, mut pins) = leads.next()?;
        if leads.next().is_some() {
            return None;
        }
        pins.sort_by_key(|p| p.0);
        Some(Lead {
            device,
            pins: pins.into_iter().map(|(_, w, name, c)| (w, name, c)).collect(),
        })
    }

    /// The type and the length proposed for the new lead `lead` on `wires`, using the ranked `offers` (doc 08 §7.2.1
    /// rule 7); `None` where no cable, no part the device brings one with and no cable part has cores of the pins'
    /// colours.
    fn lead_proposal(
        &self,
        lead: &Lead,
        wires: &[Uuid],
        offers: &[CableTypeOffer],
    ) -> Option<(String, String)> {
        let q = self.query();
        let device = lead.device;
        let number = |copy| Some(q.parts().get(copy)?.item.part_number.as_str().to_owned());
        let type_of = |cable: Id<Device>| {
            (q.devices().get(cable))
                .and_then(|d| number(d.own_part()?.part.copy))
                .unwrap_or_else(|| self.cable_type_text(cable.as_uuid()))
        };
        if let Some(cable) =
            ew_derive::last_lead(&q, device).or_else(|| ew_derive::last_wired_alike(&q, device))
        {
            let type_text = type_of(cable);
            if self.cable_part_skip(wires, &type_text).is_none() {
                // One cut from the reel is as long as its own way.
                let own = q.devices().get(cable)?.aspects.cable.as_ref();
                let length = match own.filter(|c| c.pre_assembled).map(|c| &c.length) {
                    Some(ew_schema::LengthSource::FromPart) => {
                        crate::output::properties::cable_length_text(&q, &ew_schema::LengthSource::FromPart)
                    }
                    Some(length) => length_metres(length),
                    None => String::new(),
                };
                return Some((type_text, length));
            }
        }
        let brought = (q.get::<ew_derive::PartAccessories>(device).iter())
            .find(|a| {
                q.parts()
                    .get(a.part.copy)
                    .is_some_and(|p| p.item.kind == ew_schema::PartKind::Cable)
            })
            .and_then(|a| number(a.part.copy))
            .filter(|t| self.cable_part_skip(wires, t).is_none());
        // The cable made last whose cores have the pins' colours (record IDs follow the time they were made in).
        let last = || {
            (q.get::<ew_derive::LeadDevices>(()).keys().rev())
                .find(|c| {
                    let cores = self.conductors_of(c.as_uuid());
                    let plain = cores.iter().filter(|c| !c.shield).map(|c| c.colour.as_ref());
                    lead.has_the_colours(plain)
                })
                .map(|c| type_of(*c))
                .filter(|t| self.cable_part_skip(wires, t).is_none())
        };
        let fits = || {
            offers
                .iter()
                .find(|o| {
                    matches!(o.fit, CableFit::Fits | CableFit::Thinner)
                        && lead.has_the_colours(o.colours.iter().map(Option::as_ref))
                })
                .map(|o| o.number.clone())
        };
        let type_text = brought.or_else(last).or_else(fits)?;
        Some((type_text, String::new()))
    }

    /// The tick Pre-assembled the data say for a new cable of the type `text`, a written one or a cable part's number, on
    /// the wires `wires` ([`ew_derive::maker_made`]).
    pub fn maker_made(&self, wires: &[Uuid], text: &str) -> bool {
        let q = self.query();
        let of = (self.cable_type(None, wires, text))
            .and_then(|(_, part)| part)
            .map(Id::from_uuid);
        let device = self.lead_of(wires).map(|l| l.device);
        match of {
            None => ew_derive::maker_made(&q, device, None),
            Some(id) => match q.parts().get(id) {
                Some(held) => ew_derive::maker_made(&q, device, Some(held)),
                None => (self.library_parts().iter().find(|c| c.id == id))
                    .is_some_and(|c| ew_derive::maker_made(&q, device, Some(c))),
            },
        }
    }

    /// The cable parts that lack what the choice of a gland reads (an outer diameter), by their number and by their ID,
    /// each with the sentence Parts says it in: what a Cable form says of the part chosen, before the cable is made.
    pub fn cables_without_gland(&self) -> BTreeMap<String, crate::Text> {
        let q = self.query();
        let mut out = BTreeMap::new();
        let held = q.parts();
        for c in (held.iter().map(|(_, c)| c.as_ref().clone())).chain(self.library_parts()) {
            if c.item.kind != ew_schema::PartKind::Cable {
                continue;
            }
            let lack = ew_derive::part_fields::lacks(&c.item, &Default::default())
                .into_iter()
                .find(|l| l.feature == ew_derive::part_fields::Feature::GlandChoice);
            if let Some(lack) = lack {
                out.insert(c.item.part_number.as_str().to_owned(), lack.text());
                out.insert(c.id.to_string(), lack.text());
            }
        }
        out
    }

    /// The cores of the cable type `text` (module documentation) for the cable `cable` (none: a new one) and the wires
    /// `wires`, with the part's copy ID when `text` names a cable part; `None` when it is neither a written type nor a
    /// cable part's number. The cable's own type as the form shows it ([`Session::cable_type_text`]) is its own cores, each value
    /// kept (a foreign colour, a shield, numbered cores, mixed cross-sections).
    pub fn cable_type(
        &self,
        cable: Option<Uuid>,
        wires: &[Uuid],
        text: &str,
    ) -> Option<(Vec<TypeCore>, Option<Uuid>)> {
        if let Some(cable) = cable
            && !text.trim().is_empty()
            && text.trim() == self.cable_type_text(cable)
        {
            let cores = (self.conductors_of(cable).into_iter())
                .map(|c| TypeCore {
                    core: c.core.as_str().to_owned(),
                    colour: c.colour,
                    csa: c.csa,
                    shield: c.shield,
                    pair: c.pair,
                })
                .collect();
            return Some((cores, None));
        }
        if let Some((count, pe, csa)) = written_type(text) {
            let lead = (self.lead_of(wires)).and_then(|l| l.written_cores(count, pe, &csa));
            return Some((lead.unwrap_or_else(|| written_cores(count, pe, csa)), None));
        }
        let offer = self
            .layout_part_offers("cable")
            .into_iter()
            .find(|o| o.number.eq_ignore_ascii_case(text.trim()))?;
        let part = offer.part;
        let cores = super::cable_edit::cable_command(offer)
            .conductors
            .into_iter()
            // The part's cores as it stores them: a cross-section in AWG or kcmil and a foreign colour code too.
            .map(|c| TypeCore {
                core: c.core.as_str().to_owned(),
                colour: c.colour,
                csa: c.csa,
                shield: c.shield,
                pair: c.pair,
            })
            .collect();
        Some((cores, Some(part)))
    }

    /// The conductors of `cable` in core order (natural order of the core).
    fn conductors_of(&self, cable: Uuid) -> Vec<Conductor> {
        let q = self.query();
        let id: Id<Device> = Id::from_uuid(cable);
        let mut out: Vec<Conductor> = q
            .conductors()
            .iter()
            .filter(|(_, c)| c.cable == id)
            .map(|(_, c)| c.as_ref().clone())
            .collect();
        out.sort_by(|a, b| a.core.natural_cmp(&b.core));
        out
    }

    /// The type of `cable` in writing ([`ew_derive::cable_type`]: `3G1.5`; its part's name where its cores share no
    /// cross-section).
    pub fn cable_type_text(&self, cable: Uuid) -> String {
        ew_derive::cable_type(&self.query(), Id::from_uuid(cable))
    }

    /// The wires that are cores of `cable`, each with its core, in core order (a core's wires by ID); empty for a
    /// cable without one or a record that is no cable.
    pub fn cable_wires(&self, cable: Uuid) -> Vec<(Uuid, String)> {
        let q = self.query();
        let mut rows: Vec<(Uuid, String)> = Vec::new();
        for conductor in self.conductors_of(cable) {
            let mut on: Vec<Uuid> = q
                .connections()
                .iter()
                .filter(|(_, x)| x.kind == ConnectionKind::Core(conductor.id))
                .map(|(id, _)| id.as_uuid())
                .collect();
            on.sort();
            rows.extend(on.into_iter().map(|w| (w, conductor.core.as_str().to_owned())));
        }
        rows
    }

    /// `(pe_wires, non_pe_wires)` among `wires`.
    fn wire_pe_counts(&self, wires: &[Uuid]) -> (usize, usize) {
        let pe = wires
            .iter()
            .filter(|w| self.wires_say_pe(std::slice::from_ref(*w)))
            .count();
        (pe, wires.len().saturating_sub(pe))
    }

    /// The wires' size (doc 08 §7.2.1 rule 1): the thickest wire among `wires`, its [`Csa`], its area in mm² (1.5 mm²
    /// where none has one), and whether any wire carries a cross-section set by hand (level 7 override).
    fn thickest_wire(&self, wires: &[Uuid]) -> (Option<Uuid>, Csa, Dec3, bool) {
        let q = self.query();
        let mut thickest: Option<(Uuid, Csa, Dec3)> = None;
        let mut any_hand = false;
        for w in wires {
            let props = q.get::<ew_derive::ConnWireProps>(Id::from_uuid(*w));
            let Some(prov) = props.first().and_then(|(_, e)| e.csa.as_ref()) else {
                continue;
            };
            if matches!(prov.source, ew_derive::PropSource::Override(_)) {
                any_hand = true;
            }
            let Some(area) = prov.value.area_mm2() else {
                continue;
            };
            if thickest.as_ref().is_none_or(|(_, _, best)| area > *best) {
                thickest = Some((*w, prov.value.clone(), area));
            }
        }
        match thickest {
            Some((w, csa, area)) => (Some(w), csa, area, any_hand),
            None => (None, Csa::Mm2(Dec3(1_500)), Dec3(1_500), any_hand),
        }
    }

    /// Whether the cable part named by `text` cannot take `wires`, and why (asks [`cable_fit`] and refuses on
    /// [`CableFit::Skip`] alone): `None` when it can be chosen or when `text` is not a cable part's number.
    pub fn cable_part_skip(&self, wires: &[Uuid], text: &str) -> Option<CableSkip> {
        let (cores, part) = self.cable_type(None, wires, text)?;
        part?;
        let (pe_wires, non_pe_wires) = self.wire_pe_counts(wires);
        let (_, _, wire_area, _) = self.thickest_wire(wires);
        match cable_fit(
            cores
                .iter()
                .filter(|c| !c.shield)
                .map(|c| (c.colour.as_ref(), c.csa.as_ref())),
            pe_wires,
            non_pe_wires,
            wire_area,
        ) {
            CableFit::Skip(skip) => Some(skip),
            CableFit::Fits | CableFit::Thinner | CableFit::NoSize => None,
        }
    }

    /// Every cable part of the project and libraries for the Cable form's type list, read once, in the order of doc 08
    /// §7.2.1 rules 1 to 3: `Fits` first, then `Thinner`, then `NoSize` (each by size nearest to the wires', exact
    /// size first, then fewest spare cores, then made last, unshielded, number), then `Skip` by reason and number.
    pub fn cable_type_offers(&self, wires: &[Uuid]) -> Vec<CableTypeOffer> {
        let (pe_wires, non_pe_wires) = self.wire_pe_counts(wires);
        let (_, _, wire_area, _) = self.thickest_wire(wires);
        // The parts of the project's cables, the one made last first (record IDs follow the time they were made in).
        let q = self.query();
        let mut used: Vec<Uuid> = Vec::new();
        for (_, d) in q.devices().iter().collect::<Vec<_>>().into_iter().rev() {
            if d.aspects.cable.is_some()
                && let Some(own) = d.own_part()
                && !used.contains(&own.part.copy.as_uuid())
            {
                used.push(own.part.copy.as_uuid());
            }
        }
        // Sort key: (fit_rank, not_exact_size, size_distance, spare_cores, since, shielded, number, words).
        type OfferKey = (u8, bool, u64, usize, usize, bool);
        let mut ranked: Vec<(OfferKey, CableTypeOffer)> = Vec::new();
        // One read of the offers; each makes its command from itself (each offer read every library again).
        for offer in self.layout_part_offers("cable") {
            let number = offer.number.clone();
            let name = offer.type_designation.clone();
            let since = used.iter().position(|p| *p == offer.part).unwrap_or(used.len());
            let all = super::cable_edit::cable_command(offer).conductors;
            let shielded = all.iter().any(|c| c.shield);
            let cores: Vec<&ConductorSpec> = all.iter().filter(|c| !c.shield).collect();
            let colours: Vec<Option<ColourSpec>> = cores.iter().map(|c| c.colour.clone()).collect();
            // The type as the cable will read it (`3G1.5`, `3G AWG18`, or its part/type name without sizes).
            let kind = ew_derive::cable_type_text(
                cores.iter().map(|c| (c.colour.as_ref(), c.csa.as_ref())),
                Some(name.as_deref().unwrap_or(&number)),
            );
            let names: Vec<&str> = cores.iter().map(|c| c.core.as_str()).collect();
            let mut said = vec![number.clone(), kind, names.join(" ")];
            said.retain(|s| !s.is_empty());
            said.dedup();
            let words = said.join(" \u{b7} ");
            let fit = cable_fit(
                cores.iter().map(|c| (c.colour.as_ref(), c.csa.as_ref())),
                pe_wires,
                non_pe_wires,
                wire_area,
            );
            let key: OfferKey = match &fit {
                CableFit::Fits | CableFit::Thinner => {
                    let rank = if matches!(fit, CableFit::Fits) { 0u8 } else { 1u8 };
                    let cable_area = cores
                        .iter()
                        .filter_map(|c| c.csa.as_ref().and_then(Csa::area_mm2))
                        .min()
                        .unwrap_or(wire_area);
                    let (not_same, diff) = if Csa::same_area(cable_area, wire_area) {
                        (false, 0)
                    } else {
                        (true, cable_area.0.abs_diff(wire_area.0))
                    };
                    let spare = cores.len().saturating_sub(wires.len());
                    (rank, not_same, diff, spare, since, shielded)
                }
                CableFit::NoSize => {
                    let spare = cores.len().saturating_sub(wires.len());
                    (2u8, true, u64::MAX, spare, since, shielded)
                }
                CableFit::Skip(reason) => {
                    let rank = match reason {
                        CableSkip::NoPe => 3u8,
                        CableSkip::TooFewCores { .. } => 4u8,
                    };
                    (rank, false, 0, 0, 0, false)
                }
            };
            ranked.push((
                key,
                CableTypeOffer {
                    number,
                    words,
                    shielded,
                    colours,
                    fit,
                },
            ));
        }
        ranked.sort_by(|(ka, oa), (kb, ob)| {
            ka.cmp(kb)
                .then_with(|| (&oa.number, &oa.words).cmp(&(&ob.number, &ob.words)))
        });
        ranked.into_iter().map(|(_, o)| o).collect()
    }

    /// Why `part` does not fit the cable `cable` (the cable's part dialog shows it greyed with this):
    /// fewer cores than the cable has wires on cores (`part-misfit-cores`: the part's cores, the wires), a shield being
    /// no core on either side; fewer shields than it has wires on shields (`part-misfit-shield`); or no green-yellow
    /// core where a wire's potential says PE (`part-misfit-pe`); `None` when it fits, for a part that is no cable part
    /// with cores, and for a record that is no cable. The counts are those `part.assign` refuses by
    /// ([`ew_derive::cable_room`]).
    pub(crate) fn cable_part_misfit(&self, cable: Uuid, part: &ew_schema::Part) -> Option<crate::Text> {
        let cores: Vec<_> = part.sections.cable_cores.iter().filter(|c| !c.shield).collect();
        let is_cable =
            (self.query().devices().get(Id::from_uuid(cable))).is_some_and(|d| d.aspects.cable.is_some());
        if cores.is_empty() || !is_cable {
            return None;
        }
        let used: Vec<(String, bool)> = {
            let q = self.query();
            let on: BTreeSet<Id<Conductor>> = (q.connections().iter())
                .filter_map(|(_, w)| match w.kind {
                    ConnectionKind::Core(c) => Some(c),
                    _ => None,
                })
                .collect();
            (self.conductors_of(cable).into_iter())
                .filter(|c| on.contains(&c.id))
                .map(|c| (c.core.as_str().to_owned(), c.shield))
                .collect()
        };
        let used: Vec<(&str, bool)> = used.iter().map(|(c, shield)| (c.as_str(), *shield)).collect();
        let room = ew_derive::cable_room(&part.sections.cable_cores, &used);
        if room.cores.0 > room.cores.1 {
            return Some(text!(
                "part-misfit-cores",
                room.cores.1.to_string(),
                room.cores.0.to_string()
            ));
        }
        if room.shields.0 > room.shields.1 {
            return Some(text!("part-misfit-shield"));
        }
        let wires: Vec<Uuid> = self.cable_wires(cable).into_iter().map(|(w, _)| w).collect();
        let green_yellow = cores
            .iter()
            .any(|c| serde_json::to_value(&c.colour).ok() == Some(json!(["GN", "YE"])));
        (!green_yellow && self.wires_say_pe(&wires)).then(|| text!("part-misfit-pe"))
    }

    /// Whether the potential of one of the wires `wires` says PE.
    fn wires_say_pe(&self, wires: &[Uuid]) -> bool {
        let q = self.query();
        let partition = q.get::<PotentialPartition>(());
        wires.iter().any(|w| {
            q.connections()
                .get(Id::<Connection>::from_uuid(*w))
                .and_then(|wire| partition.potential_at(EndpointKey::of(&wire.a)?))
                .and_then(|p| crate::output::said_type(&q, p.id))
                == Some(PotentialType::Pe)
        })
    }

    /// The Cable form of the wires `wires` (doc 08 §7.2, §7.2.1): without a cable among them, proposes the first
    /// `CableFit::Fits` offer of [`Self::cable_type_offers`], or empty with `written_size` set to the written type of
    /// rule 1's thickest wire when no part fits (rule 5); for a device's lead without a hand-set wire cross-section,
    /// [`Self::lead_proposal`] (rule 7), else the written size in the pins' colours.
    pub fn cable_form(&self, wires: &[Uuid]) -> CableForm {
        let q = self.query();
        let cable = wires.iter().find_map(|w| self.cable_of_wire(*w));
        let lead = match cable {
            Some(_) => None,
            None => self.lead_of(wires),
        };
        let mut length = String::new();
        let mut written_size = String::new();
        let mut size_wire = None;
        let (tag, type_text, mut rows) = match cable {
            Some(c) => (
                self.device_tag(c).unwrap_or_default(),
                self.cable_type_text(c),
                self.cable_wires(c),
            ),
            None => {
                let (thickest, csa, _, any_hand) = self.thickest_wire(wires);
                size_wire = thickest;
                // With a protective conductor among the wires the type has its green-yellow core (`3G2.5`), or the
                // PE wire would get no core.
                let pe = self.wires_say_pe(wires);
                let green_yellow = |l: &Lead| l.pins.iter().any(|(_, name, _)| name == "GNYE");
                let pe = lead.as_ref().map_or(pe, green_yellow);
                let cores = written_cores(wires.len(), pe, csa);
                let size = ew_derive::cable_type_text(
                    cores.iter().map(|c| (c.colour.as_ref(), c.csa.as_ref())),
                    None,
                );
                let offers = self.cable_type_offers(wires);
                let text = if let Some(l) = lead.as_ref().filter(|_| !any_hand) {
                    match self.lead_proposal(l, wires, &offers) {
                        Some((text, known)) => {
                            length = known;
                            text
                        }
                        None => size,
                    }
                } else {
                    match offers.first().filter(|o| o.fit == CableFit::Fits) {
                        Some(best) => best.number.clone(),
                        None => {
                            written_size = size;
                            String::new()
                        }
                    }
                };
                (String::new(), text, Vec::new())
            }
        };
        for w in wires {
            if !rows.iter().any(|(r, _)| r == w) {
                rows.push((*w, String::new()));
            }
        }
        let of_rows: Vec<Uuid> = rows.iter().map(|(w, _)| *w).collect();
        let cores = (self.cable_type(cable, &of_rows, &type_text))
            .map(|(c, _)| c)
            .unwrap_or_default();
        let held = cable.and_then(|c| q.devices().get(Id::from_uuid(c))?.aspects.cable.clone());
        if let Some(held) = &held {
            length = length_metres(&held.length);
        }
        CableForm {
            cable,
            tag,
            rows: self.assign_cores(&cores, &rows),
            length,
            pre_assembled: held.map_or_else(|| self.maker_made(wires, &type_text), |c| c.pre_assembled),
            type_text,
            written_size,
            size_wire,
            lead: lead.is_some(),
        }
    }

    /// The rows with their cores (module documentation): a row keeps a core of `cores` it has; of a device's lead a row
    /// without one takes the core of its pin's colour; then a row without one whose wire's potential says N takes the blue core, one that says PE the green-yellow core, and every other row, in
    /// order, the next core of `cores` no row has that is not green-yellow; with none left a row stays without, and a PE
    /// row without a free green-yellow core stays without.
    pub fn assign_cores(&self, cores: &[TypeCore], rows: &[(Uuid, String)]) -> Vec<(Uuid, String)> {
        let q = self.query();
        let partition = q.get::<PotentialPartition>(());
        let said: Vec<Option<PotentialType>> = rows
            .iter()
            .map(|(w, _)| {
                let wire = q.connections().get(Id::<Connection>::from_uuid(*w))?;
                let p = partition.potential_at(EndpointKey::of(&wire.a)?)?;
                crate::output::said_type(&q, p.id)
            })
            .collect();
        let wires: Vec<Uuid> = rows.iter().map(|(w, _)| *w).collect();
        let mut rows = rows.to_vec();
        for (wire, name, colour) in self.lead_of(&wires).map(|l| l.pins).unwrap_or_default() {
            let free = |core: &str| !rows.iter().any(|(_, c)| c == core);
            let of_colour = (cores.iter())
                .find(|t| t.colour.as_ref().map_or(t.core == name, |c| *c == colour) && free(&t.core));
            if let Some(t) = of_colour
                && let Some(row) = rows
                    .iter_mut()
                    .find(|(w, c)| *w == wire && !cores.iter().any(|t| t.core == *c))
            {
                row.1.clone_from(&t.core);
            }
        }
        assign_cores(cores, &rows, &said)
    }

    /// The one `cable.apply` of the Cable form (module documentation): the cable `cable` (none: a new one), the tag
    /// typed when it is to be frozen (its parsed `tag.frozen` value), the type `type_text`, the rows (a wire and its
    /// core; an empty core leaves the cable), the length typed (`cable.length`'s value) and the tick Pre-assembled
    /// (`None`: as it is). Nothing to change gives no command.
    ///
    /// # Errors
    ///
    /// [`CableRefused`] for a type that is neither written nor a cable part's number, a core that is neither the
    /// type's nor the cable's, one core given to two wires, or a core of the cable the type does not name left with a
    /// wire.
    pub fn cable_apply(
        &self,
        cable: Option<Uuid>,
        frozen_tag: Option<Value>,
        type_text: &str,
        rows: &[(Uuid, String)],
        length: Option<Value>,
        pre_assembled: Option<bool>,
    ) -> Result<Option<AnyCommand>, CableRefused> {
        let refused = |key: &'static str, args: Vec<String>| CableRefused { key, args };
        let wires: Vec<Uuid> = rows.iter().map(|(w, _)| *w).collect();
        // The tick where it differs from the cable's.
        let ticked = |c: Uuid| {
            (self.query().devices().get(Id::from_uuid(c)))
                .and_then(|d| Some(d.aspects.cable.as_ref()?.pre_assembled))
        };
        let pre_assembled = pre_assembled.filter(|p| *p != cable.and_then(ticked).unwrap_or_default());
        let Some((cores, part)) = self.cable_type(cable, &wires, type_text) else {
            // A type whose cross-section reads two ways (`2X1,500`) is said to (doc 16 §6.3).
            let two_ways =
                written_parts(type_text).is_some_and(|(_, _, size)| crate::output::csa_reads_two_ways(size));
            let key = if two_ways {
                key!("refusal-input-ambiguous")
            } else {
                key!("error-cable-type")
            };
            return Err(refused(key, vec![type_text.trim().to_owned()]));
        };
        if cable.is_none()
            && part.is_some()
            && !wires.is_empty()
            && let Some(skip) = self.cable_part_skip(&wires, type_text)
        {
            return Err(skip.refused());
        }
        let existing: Vec<Conductor> = cable.map(|c| self.conductors_of(c)).unwrap_or_default();
        let known = |core: &str| {
            cores.iter().any(|c| c.core == core) || existing.iter().any(|c| c.core.as_str() == core)
        };
        let mut seen = BTreeSet::new();
        for (_, core) in rows.iter().filter(|(_, core)| !core.is_empty()) {
            if !known(core) {
                let all: Vec<&str> = cores.iter().map(|c| c.core.as_str()).collect();
                return Err(refused(
                    key!("error-cable-core-unknown"),
                    vec![core.clone(), all.join(", ")],
                ));
            }
            if !seen.insert(core.clone()) {
                return Err(refused(key!("error-cable-core-twice"), vec![core.clone()]));
            }
        }
        let wires_of = |core: &str| -> Vec<String> {
            rows.iter()
                .filter(|(_, c)| c == core)
                .map(|(w, _)| w.to_string())
                .collect()
        };
        let spec = |c: &TypeCore| {
            let mut s = json!({ "core": c.core, "wires": wires_of(&c.core) });
            if let Some(colour) = &c.colour {
                s["colour"] = json!(colour);
            }
            if let Some(csa) = &c.csa {
                s["csa"] = json!(csa);
            }
            if c.shield {
                s["shield"] = json!(true);
            }
            if let Some(pair) = c.pair {
                s["pair"] = json!(pair);
            }
            s
        };
        // The one command, read by the engine: the cores and the tag are what a person typed, and the engine refuses one
        // that does not read in words, naming the field.
        let apply = |cable: Value,
                     add: Vec<Value>,
                     edits: Vec<SetFields>,
                     delete: Vec<TargetRef>,
                     part: Option<AssignPart>| {
            let mut params = json!({ "cable": cable });
            if let Some(part) = &part {
                params["part"] = serde_json::to_value(part).expect("a command has a JSON form");
            }
            if !add.is_empty() {
                params["add"] = Value::Array(add);
            }
            if !edits.is_empty() {
                params["edits"] = serde_json::to_value(&edits).expect("a command has a JSON form");
            }
            if !delete.is_empty() {
                params["delete"] = serde_json::to_value(&delete).expect("a command has a JSON form");
            }
            if let Some(length) = &length {
                params["length"] = length.clone();
            }
            if let Some(tick) = pre_assembled {
                params["pre_assembled"] = json!(tick);
            }
            AnyCommand::named::<ApplyCable>(params)
        };
        let Some(cable) = cable else {
            let mut params = match part.and_then(|p| self.create_cable(p)) {
                Some(create) => serde_json::to_value(&create).expect("a command has a JSON form"),
                None => json!({}),
            };
            // The type's cores are the part's command's conductors, its shields among them ([`Session::cable_type`]).
            params["conductors"] = Value::Array(cores.iter().map(spec).collect());
            if let Some(tag) = frozen_tag {
                params["frozen_tag"] = tag;
            }
            return Ok(Some(apply(
                json!({ "new": params }),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                None,
            )));
        };
        let q = self.query();
        // The cores the type does not name: one left with a wire is refused in words, the others go, as a cable part's
        // cores replace a cable's (`part.assign`).
        let mut gone: Vec<TargetRef> = Vec::new();
        for c in existing
            .iter()
            .filter(|c| !cores.iter().any(|t| t.core == c.core.as_str()))
        {
            let by_row = rows.iter().any(|(_, core)| core == c.core.as_str());
            let elsewhere = q.connections().iter().any(|(id, w)| {
                matches!(w.kind, ConnectionKind::Core(x) if x == c.id)
                    && !rows.iter().any(|(r, _)| *r == id.as_uuid())
            });
            if by_row || elsewhere {
                let all: Vec<&str> = cores.iter().map(|t| t.core.as_str()).collect();
                return Err(refused(
                    key!("error-cable-core-not-in-type"),
                    vec![c.core.to_string(), type_text.trim().to_owned(), all.join(", ")],
                ));
            }
            gone.push(TargetRef {
                kind: KindName::Conductor,
                id: c.id.cast(),
            });
        }
        let mut edits: Vec<SetFields> = Vec::new();
        let edit = |kind: KindName, target: Id<()>, path: &str, value: Value| SetFields {
            kind,
            targets: vec![target],
            path: path.to_owned(),
            value,
            copies: Vec::new(),
        };
        if let Some(tag) = frozen_tag {
            edits.push(edit(KindName::Device, Id::from_uuid(cable), "tag.frozen", tag));
        }
        // The type's cross-section and colour on the cores the cable has.
        for c in &existing {
            let Some(t) = cores.iter().find(|t| t.core == c.core.as_str()) else {
                continue;
            };
            if t.csa.is_some() && t.csa != c.csa {
                edits.push(edit(KindName::Conductor, c.id.cast(), "csa", json!(t.csa)));
            }
            if c.colour.is_none()
                && let Some(colour) = &t.colour
            {
                edits.push(edit(KindName::Conductor, c.id.cast(), "colour", json!(colour)));
            }
        }
        // The wires that change core or leave the cable.
        let mut added: Vec<Value> = Vec::new();
        for (wire, core) in rows {
            let now = q
                .connections()
                .get(Id::<Connection>::from_uuid(*wire))
                .map(|c| c.kind.clone());
            let target = if core.is_empty() {
                match now {
                    Some(ConnectionKind::Core(x)) if existing.iter().any(|c| c.id == x) => {
                        ConnectionKind::Wire
                    }
                    _ => continue,
                }
            } else if let Some(c) = existing.iter().find(|c| c.core.as_str() == core) {
                ConnectionKind::Core(c.id)
            } else {
                // A core the cable does not have yet: added below with its wire.
                continue;
            };
            if now.as_ref() != Some(&target) {
                edits.push(edit(
                    KindName::Connection,
                    Id::from_uuid(*wire),
                    "kind",
                    json!(target),
                ));
            }
        }
        // Every core of the type the cable does not have yet, with the wires given it (none for a spare core or a
        // shield), so the cable reads as its type, as a new cable or a cable part's cores make it.
        for t in &cores {
            if !existing.iter().any(|c| c.core.as_str() == t.core) {
                added.push(spec(t));
            }
        }
        // The part whose number the type is, where the cable has another one or none: its own part, replaced.
        let own =
            (q.devices().get(Id::from_uuid(cable))).and_then(|d| Some(d.own_part()?.part.copy.as_uuid()));
        let assign = part
            .filter(|p| own != Some(*p))
            .and_then(|p| Some((p, self.create_cable(p)?.copies)))
            .map(|(p, copies)| AssignPart {
                devices: vec![Id::from_uuid(cable)],
                part: Id::from_uuid(p),
                copies,
                mode: AssignModeParam::Replace,
                from: None,
                added: None,
                qty: None,
                variant: None,
                on_rail: Default::default(),
                take_off: Vec::new(),
            });
        if added.is_empty()
            && edits.is_empty()
            && gone.is_empty()
            && assign.is_none()
            && length.is_none()
            && pre_assembled.is_none()
        {
            return Ok(None);
        }
        // The cores the cable lacks added, its fields set, then the cores the type does not name deleted after the
        // wires left them, then its part: `cable.apply`'s order.
        Ok(Some(apply(
            json!({ "existing": cable.to_string() }),
            added,
            edits,
            gone,
            assign,
        )))
    }
}

/// [`Session::assign_cores`] with the type each row's potential says, `said`, in the rows' order.
fn assign_cores(
    cores: &[TypeCore],
    rows: &[(Uuid, String)],
    said: &[Option<PotentialType>],
) -> Vec<(Uuid, String)> {
    let mut out: Vec<(Uuid, String)> = rows.to_vec();
    let mut taken: BTreeSet<String> = rows
        .iter()
        .filter(|(_, c)| cores.iter().any(|t| t.core == *c))
        .map(|(_, c)| c.clone())
        .collect();
    // The N and PE rows first, on their own cores; then the others in order on what is left.
    let mut others: Vec<usize> = Vec::new();
    for (i, (_, c)) in rows.iter().enumerate() {
        if taken.contains(c) {
            continue;
        }
        out[i].1 = String::new();
        let said = said.get(i).cloned().flatten();
        let own = match said {
            Some(PotentialType::N) => cores
                .iter()
                .find(|t| t.is(IecColour::Bu) && !taken.contains(&t.core)),
            Some(PotentialType::Pe) => cores
                .iter()
                .find(|t| t.green_yellow() && !taken.contains(&t.core)),
            _ => None,
        };
        match own {
            Some(t) => {
                taken.insert(t.core.clone());
                out[i].1 = t.core.clone();
            }
            // A PE is never put on another core's colour.
            None if said == Some(PotentialType::Pe) => {}
            None => others.push(i),
        }
    }
    for i in others {
        if let Some(t) = cores
            .iter()
            .find(|t| !t.shield && !t.green_yellow() && !taken.contains(&t.core))
        {
            taken.insert(t.core.clone());
            out[i].1 = t.core.clone();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cores(text: &str) -> Vec<String> {
        let (n, pe, csa) = written_type(text).unwrap();
        written_cores(n, pe, csa).into_iter().map(|c| c.core).collect()
    }

    #[test]
    fn a_written_type_gives_the_harmonised_cores() {
        assert_eq!(cores("3G1.5"), ["BN", "BU", "GNYE"]);
        assert_eq!(cores("2 x 1,5 mm²"), ["BN", "BU"]);
        assert_eq!(cores("2g1.5"), ["BN", "GNYE"]);
        assert_eq!(cores("4x0.75"), ["BU", "BN", "BK", "GY"]);
        assert_eq!(cores("7G1.5"), ["1", "2", "3", "4", "5", "6", "GNYE"]);
        assert_eq!(written_type("3G1.5").map(|t| t.2), Some(Csa::Mm2(Dec3(1_500))));
        assert_eq!(written_type("2x awg 20").map(|t| t.2), Some(Csa::Awg(20)));
        for not in ["", "G1.5", "3G", "3Y1.5", "0x1.5", "1G1.5", "3x0", "2X AWG50"] {
            assert_eq!(written_type(not), None, "{not}");
        }
    }

    #[test]
    fn rows_keep_their_core_and_new_ones_take_the_next_free() {
        let t: Vec<TypeCore> = written_cores(3, true, Csa::Mm2(Dec3(1_500)));
        let (a, b, c) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let rows = vec![(a, "BU".to_owned()), (b, String::new()), (c, String::new())];
        assert_eq!(
            assign_cores(&t, &rows, &[None, None, Some(PotentialType::Pe)]),
            [(a, "BU".to_owned()), (b, "BN".to_owned()), (c, "GNYE".to_owned())]
        );
    }

    /// HD 308 S2: an N takes the blue core and a PE the green-yellow one, wherever they stand in the rows; the others
    /// take what is left in order, never the green-yellow core.
    #[test]
    fn n_takes_blue_pe_green_yellow_and_the_others_what_is_left() {
        use PotentialType::{L1, N, Pe};
        let (a, b, c) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let empty = |ws: &[Uuid]| ws.iter().map(|w| (*w, String::new())).collect::<Vec<_>>();
        let cores = |rows: Vec<(Uuid, String)>| rows.into_iter().map(|r| r.1).collect::<Vec<_>>();
        let three = written_cores(3, true, Csa::Mm2(Dec3(1_500)));
        assert_eq!(
            cores(assign_cores(
                &three,
                &empty(&[a, b, c]),
                &[Some(N), Some(Pe), Some(L1)]
            )),
            ["BU", "GNYE", "BN"]
        );
        let two = written_cores(2, false, Csa::Mm2(Dec3(1_500)));
        assert_eq!(
            cores(assign_cores(&two, &empty(&[a, b]), &[None, Some(N)])),
            ["BN", "BU"]
        );
        assert_eq!(
            cores(assign_cores(&two, &empty(&[a, b]), &[Some(N), None])),
            ["BU", "BN"]
        );
        // A wire of no known type never takes the green-yellow core.
        let pe = written_cores(2, true, Csa::Mm2(Dec3(1_500)));
        assert_eq!(
            cores(assign_cores(&pe, &empty(&[a, b]), &[None, None])),
            ["BN", ""]
        );
    }
}
