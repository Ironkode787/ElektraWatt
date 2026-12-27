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

use ew_commands::commands::{ApplyCable, AssignModeParam, AssignPart, KindName, SetFields, TargetRef};
use ew_derive::{CableShort, CoreNeed, CorePlace, PotentialPartition, cable_room, core_colour, core_needs};
use ew_ids::Id;
use ew_mltext::Ident;
use ew_model::EndpointKey;
use ew_schema::{
    CableCore, ColourCode, ColourSpec, Conductor, Connection, ConnectionKind, Csa, Device, IecColour,
    PotentialType,
};
use ew_units::Dec3;
use serde_json::{Value, json};

use crate::output::{LayoutPartOffer, Uuid};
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
        !self.shield && ew_derive::is_green_yellow(self.colour.as_ref())
    }

    /// This core as a [`CableCore`] for [`ew_derive::cable_room`].
    fn as_cable_core(&self) -> CableCore {
        CableCore {
            core: Ident::from_input(&self.core).unwrap_or_else(|_| Ident::from_checked_literal("1")),
            colour: self.colour.clone(),
            csa: self.csa.clone(),
            shield: self.shield,
            pair: self.pair,
            extra: Default::default(),
        }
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
    /// The selected non-shield wire that sets the wires' size (rule 1), whose cross-section source the note under Type
    /// explains.
    pub size_wire: Option<Uuid>,
    /// The thickest selected non-shield wire without an own cross-section whose drawn size exceeds the wires' size
    /// (doc 08 §7.2.1 rule 1): named in the note under Type when the form goes under a drawn size.
    pub under_drawn_wire: Option<Uuid>,
    /// The wires and the core each has or gets, in order.
    pub rows: Vec<(Uuid, String)>,
    /// Per row, the pin or terminal of its wire named `SH` that is on no PE ([`ew_derive::shield_end_off_earth`]).
    pub shield_ends: Vec<Option<String>>,
    /// That cable's length in metres as typed (`25`), for a new lead the length proposed (`2`, or the words of a length
    /// from the part), else empty (the form asks for it, as a bus line's does).
    pub length: String,
    /// The tick Pre-assembled: as the cable has it, for a new cable what its parts say ([`Session::maker_made`]).
    pub pre_assembled: bool,
    /// Whether the wires are a device's lead: no power or control cable is proposed for it, whose cores have other
    /// colours than its pins.
    pub lead: bool,
}

/// Result of rule 1 (`Session::wires_size`): the chosen cross-section, which wire sets it, whether any wire's size
/// was typed by hand, and the thickest non-shield wire without an own size drawn thicker in the cabinet.
struct WiresSize {
    wire: Option<Uuid>,
    csa: Csa,
    area: Dec3,
    any_hand: bool,
    under_drawn: Option<Uuid>,
}

/// How a cable part suits the wires, best first: the list's order (doc 08 §7.2.1). Only `Fits` and `ShieldFree`
/// are ever proposed for non-lead wires (or for a lead whose wires carry a size set by hand).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CableFit {
    /// Has a place for every wire and every non-shield core is at least as thick as the wires.
    Fits,
    /// One or more wires are left without a place, the part has at least as many shields free, and every non-shield
    /// core is at least as thick as the wires.
    ShieldFree,
    /// Has a place for every wire (or a shield free for what is left), every non-shield core states a cross-section,
    /// and at least one is thinner than the wires.
    Thinner,
    /// Has a place for every wire (or a shield free for what is left), and at least one non-shield core states no
    /// cross-section.
    NoSize,
    /// Cannot take the wires (greyed in the list with its [`CableShort::text`]).
    Skip(CableShort),
}

/// One cable part in the Cable form's type list ([`Session::cable_type_offers`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CableTypeOffer {
    /// Its copy ID.
    pub part: Uuid,
    /// Its part number, with its maker before it where several makers have it ([`LayoutPartOffer::name`]).
    pub number: String,
    /// Its summary (`number · 7G0.75 · 1 2 3 4 5 6 GNYE`), without the shielded, thinner, shield-free or no
    /// cross-section words.
    pub words: String,
    /// Whether the cable part has a shield conductor.
    pub shielded: bool,
    /// Its non-shield cores' colours, in core order.
    pub colours: Vec<Option<ColourSpec>>,
    /// How well this cable part suits the selected wires (doc 08 §7.2.1).
    pub fit: CableFit,
}

/// The one rule for how a cable part's cores suit `needs` and the wires' size `wire_area` (doc 08 §7.2.1 rule 2):
/// asks [`cable_room`] first; `Skip` where a wire has no place and no shield is free for it; `NoSize` where a
/// non-shield core states no cross-section; `Thinner` where a non-shield core is thinner than `wire_area`;
/// `ShieldFree`; else `Fits`.
fn cable_fit(cores: &[CableCore], needs: &[CoreNeed<'_>], wire_area: Dec3) -> CableFit {
    let room = cable_room(cores, needs);
    let shield_free = match room.short {
        None => false,
        Some(CableShort::ShieldFree) => true,
        Some(short) => return CableFit::Skip(short),
    };
    let mut areas = Vec::new();
    for core in cores.iter().filter(|c| !c.shield) {
        let Some(area) = core.csa.as_ref().and_then(Csa::area_mm2) else {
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
    if shield_free {
        CableFit::ShieldFree
    } else {
        CableFit::Fits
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
/// `comma` is the mark of who typed it, `None` where nobody did.
/// It reads back every type [`ew_derive::cable_type_text`] writes with a cross-section (`3G1.5`, `2X AWG20`).
fn written_type(text: &str, comma: Option<bool>) -> Option<(usize, bool, Csa)> {
    let (count, pe, size) = written_parts(text)?;
    let csa = crate::output::given_csa(size, comma)?;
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

/// A length typed in metres as the Cable forms show it (`25`), else empty; with the project's decimal mark (`comma`),
/// since OK reads it again.
pub(super) fn length_metres(length: &ew_schema::LengthSource, comma: bool) -> String {
    match length {
        ew_schema::LengthSource::Manual(nm) => ew_derive::text::mm_words(i128::from(nm.0) / 1000, comma),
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

    /// The type and the length proposed for the new lead `lead` on `wires`, using `needs` and the ranked `offers`
    /// (doc 08 §7.2.1 rule 9); `None` where no cable, no part the device brings one with and no cable part has cores
    /// of the pins' colours.
    fn lead_proposal(
        &self,
        lead: &Lead,
        wires: &[Uuid],
        needs: &[CoreNeed<'_>],
        offers: &[CableTypeOffer],
    ) -> Option<(String, String)> {
        let q = self.query();
        let device = lead.device;
        let number = |copy: Id<ew_schema::Part>| {
            let offered = offers.iter().find(|o| o.part == copy.as_uuid());
            (offered.map(|o| o.number.clone()))
                .or_else(|| Some(q.parts().get(copy)?.item.part_number.as_str().to_owned()))
        };
        let type_of = |cable: Id<Device>| {
            (q.devices().get(cable))
                .and_then(|d| number(d.own_part()?.part.copy))
                .unwrap_or_else(|| self.cable_type_text(cable.as_uuid()))
        };
        let has_room = |text: &str| {
            let Some((cores, _)) = self.cable_type(None, wires, text) else {
                return false;
            };
            let cc: Vec<CableCore> = cores.iter().map(TypeCore::as_cable_core).collect();
            cable_room(&cc, needs).short.is_none()
        };
        if let Some(cable) =
            ew_derive::last_lead(&q, device).or_else(|| ew_derive::last_wired_alike(&q, device))
        {
            let type_text = type_of(cable);
            if has_room(&type_text) {
                // One cut from the reel is as long as its own way.
                let own = q.devices().get(cable)?.aspects.cable.as_ref();
                let length = match own.filter(|c| c.pre_assembled).map(|c| &c.length) {
                    Some(ew_schema::LengthSource::FromPart) => {
                        crate::output::properties::cable_length_text(&q, &ew_schema::LengthSource::FromPart)
                    }
                    Some(length) => length_metres(length, self.decimal_comma()),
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
            .filter(|t| has_room(t));
        // The cable made last whose cores have the pins' colours (record IDs follow the time they were made in).
        let last = || {
            (q.get::<ew_derive::LeadDevices>(()).keys().rev())
                .find(|c| {
                    let cores = self.conductors_of(c.as_uuid());
                    let plain = cores.iter().filter(|c| !c.shield).map(|c| c.colour.as_ref());
                    lead.has_the_colours(plain)
                })
                .map(|c| type_of(*c))
                .filter(|t| has_room(t))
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

    /// The cable part `text` names, as [`Session::layout_part_offers`] offers them: by its copy ID, its name or its
    /// maker and number; `None` where no cable part is called so.
    ///
    /// # Errors
    ///
    /// Several makers have the number `text`: who they are and how to name the one meant.
    pub fn cable_part_named(&self, text: &str) -> Result<Option<LayoutPartOffer>, CableRefused> {
        let text = text.trim();
        let mut offers = self.layout_part_offers("cable");
        let by_name = |o: &LayoutPartOffer| o.name.eq_ignore_ascii_case(text) || o.part.to_string() == text;
        // Its maker before the number also where one maker has the number, as `part_named` takes it.
        let by_maker = |o: &LayoutPartOffer| {
            (text.char_indices().filter(|(_, c)| c.is_whitespace())).any(|(at, _)| {
                o.number.eq_ignore_ascii_case(text[at..].trim())
                    && self.names_maker(&o.maker, text[..at].trim())
            })
        };
        let found = offers.iter().position(by_name);
        if let Some(at) = found.or_else(|| offers.iter().position(by_maker)) {
            return Ok(Some(offers.swap_remove(at)));
        }
        offers.retain(|o| o.number.eq_ignore_ascii_case(text));
        if offers.is_empty() {
            return Ok(None);
        }
        let makers = self.makers_of(offers.iter().map(|o| &o.maker));
        let such_as = format!("{} {text}", makers[0]);
        Err(CableRefused {
            key: "error-part-several-makers",
            args: vec![text.to_owned(), makers.join(", "), such_as],
        })
    }

    /// The cable parts that lack what the choice of a gland reads (an outer diameter), by their name and by their ID,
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
        // A number several makers have is chosen with its maker.
        for o in self.layout_part_offers("cable") {
            if let Some(said) = out.get(&o.part.to_string()).cloned() {
                out.insert(o.name, said);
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
        if let Some((count, pe, csa)) = written_type(text, Some(self.decimal_comma())) {
            let lead = (self.lead_of(wires)).and_then(|l| l.written_cores(count, pe, &csa));
            return Some((lead.unwrap_or_else(|| written_cores(count, pe, csa)), None));
        }
        let offer = self.cable_part_named(text).ok().flatten()?;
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

    /// The [`CorePlace`] of each wire in `wires`, from the one answer [`ew_derive::core_needs`] (doc 08 §7.2.1
    /// rule 8).
    pub fn core_places(&self, wires: &[Uuid]) -> Vec<CorePlace> {
        let q = self.query();
        let ids: Vec<[Id<Connection>; 1]> = wires.iter().map(|w| [Id::from_uuid(*w)]).collect();
        let entries: Vec<(&[Id<Connection>], Option<&str>)> =
            ids.iter().map(|w| (w.as_slice(), None)).collect();
        core_needs(&q, &entries).into_iter().map(|n| n.place).collect()
    }

    /// The wires' size (doc 08 §7.2.1 rule 1): the largest cross-section among the selected non-shield wires that have
    /// one of their own ([`ew_derive::own_csa`]); where none has one of its own, the largest cross-section they are
    /// drawn with (`ConnWireProps`), else 1.5 mm². Also reports whether any non-shield wire carries a cross-section
    /// set by hand (level 7 override), and the thickest wire without an own cross-section whose drawn size exceeds the
    /// chosen size. The shield's wire is not asked.
    fn wires_size(&self, wires: &[Uuid], needs: &[CoreNeed<'_>]) -> WiresSize {
        let q = self.query();
        let mut best_own: Option<(Uuid, Csa, Dec3)> = None;
        let mut best_drawn: Option<(Uuid, Csa, Dec3)> = None;
        let mut best_without_own: Option<(Uuid, Dec3)> = None;
        let mut any_hand = false;
        for (w, need) in wires.iter().zip(needs) {
            if need.place == CorePlace::Shield {
                continue;
            }
            let id = Id::from_uuid(*w);
            if let Some(prov) = ew_derive::own_csa(&q, id) {
                if matches!(prov.source, ew_derive::PropSource::Override(_)) {
                    any_hand = true;
                }
                if let Some(area) = prov.value.area_mm2()
                    && best_own.as_ref().is_none_or(|(_, _, best)| area > *best)
                {
                    best_own = Some((*w, prov.value, area));
                }
            } else if let Some(prov) = q
                .get::<ew_derive::ConnWireProps>(id)
                .first()
                .and_then(|(_, e)| e.csa.as_ref())
                && let Some(area) = prov.value.area_mm2()
            {
                if best_without_own.as_ref().is_none_or(|(_, best)| area > *best) {
                    best_without_own = Some((*w, area));
                }
                if best_drawn.as_ref().is_none_or(|(_, _, best)| area > *best) {
                    best_drawn = Some((*w, prov.value.clone(), area));
                }
            }
        }
        match best_own {
            Some((w, csa, area)) => {
                let under_drawn = best_without_own
                    .filter(|(_, drawn)| *drawn > area && !Csa::same_area(*drawn, area))
                    .map(|(uw, _)| uw);
                WiresSize {
                    wire: Some(w),
                    csa,
                    area,
                    any_hand,
                    under_drawn,
                }
            }
            None => match best_drawn {
                Some((w, csa, area)) => WiresSize {
                    wire: Some(w),
                    csa,
                    area,
                    any_hand,
                    under_drawn: None,
                },
                None => WiresSize {
                    wire: None,
                    csa: Csa::Mm2(Dec3(1_500)),
                    area: Dec3(1_500),
                    any_hand,
                    under_drawn: None,
                },
            },
        }
    }

    /// Every cable part of the project and libraries for the Cable form's type list, read once, in the order of doc 08
    /// §7.2.1 rules 1 to 3: `Fits`, `ShieldFree`, `Thinner`, `NoSize` (each by size nearest to the wires', exact size
    /// first, then fewest spare cores, then made last, unshielded, number), then `Skip` by reason and number.
    pub fn cable_type_offers(&self, wires: &[Uuid]) -> Vec<CableTypeOffer> {
        let q = self.query();
        let ids: Vec<[Id<Connection>; 1]> = wires.iter().map(|w| [Id::from_uuid(*w)]).collect();
        let entries: Vec<(&[Id<Connection>], Option<&str>)> =
            ids.iter().map(|w| (w.as_slice(), None)).collect();
        let needs = core_needs(&q, &entries);
        let wire_area = self.wires_size(wires, &needs).area;
        let non_shield_wires = needs.iter().filter(|n| n.place != CorePlace::Shield).count();
        // The parts of the project's cables, the one made last first (record IDs follow the time they were made in).
        let mut used: Vec<Uuid> = Vec::new();
        for (_, d) in q.devices().iter().collect::<Vec<_>>().into_iter().rev() {
            if d.aspects.cable.is_some()
                && let Some(own) = d.own_part()
                && !used.contains(&own.part.copy.as_uuid())
            {
                used.push(own.part.copy.as_uuid());
            }
        }
        // Sort key: (fit_rank, not_exact_size, size_distance, spare_cores, since, shielded).
        type OfferKey = (u8, bool, u64, usize, usize, bool);
        let mut ranked: Vec<(OfferKey, CableTypeOffer)> = Vec::new();
        // One read of the offers; each reads its own `sections.cable_cores` directly.
        for offer in self.layout_part_offers("cable") {
            let number = offer.name.clone();
            let name = offer.type_designation.clone();
            let since = used.iter().position(|p| *p == offer.part).unwrap_or(used.len());
            let all = &offer.sections.cable_cores;
            let shielded = all.iter().any(|c| c.shield);
            let cores: Vec<&CableCore> = all.iter().filter(|c| !c.shield).collect();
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
            let fit = cable_fit(all, &needs, wire_area);
            let key: OfferKey = match &fit {
                CableFit::Fits | CableFit::ShieldFree | CableFit::Thinner => {
                    let rank = match fit {
                        CableFit::Fits => 0u8,
                        CableFit::ShieldFree => 1u8,
                        CableFit::Thinner => 2u8,
                        _ => unreachable!(),
                    };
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
                    let spare = cores.len().saturating_sub(non_shield_wires);
                    (rank, not_same, diff, spare, since, shielded)
                }
                CableFit::NoSize => {
                    let spare = cores.len().saturating_sub(non_shield_wires);
                    (3u8, true, u64::MAX, spare, since, shielded)
                }
                CableFit::Skip(reason) => {
                    let rank = match reason {
                        CableShort::Shields => 4u8,
                        CableShort::GreenYellow => 5u8,
                        CableShort::Cores { .. } => 6u8,
                        CableShort::ShieldFree => 7u8,
                    };
                    (rank, false, 0, 0, 0, false)
                }
            };
            ranked.push((
                key,
                CableTypeOffer {
                    part: offer.part,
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

    /// Why `part` does not fit the cable `cable` (the cable's part dialog and Save and use for show it greyed with
    /// this): the same [`ew_derive::core_needs`] and [`ew_derive::cable_room`] count `part.assign` refuses by, with
    /// the one [`CableShort::text`] shared by both dialogs; `None` when it fits, for a part that is no cable part
    /// with cores, and for a record that is no cable.
    pub(crate) fn cable_part_misfit(&self, cable: Uuid, part: &ew_schema::Part) -> Option<crate::Text> {
        let q = self.query();
        let is_cable = q
            .devices()
            .get(Id::from_uuid(cable))
            .is_some_and(|d| d.aspects.cable.is_some());
        if !ew_derive::counts_cores(part) || !is_cable {
            return None;
        }
        let mut wired_by_cond: BTreeMap<Id<Conductor>, Vec<Id<Connection>>> = BTreeMap::new();
        for (id, w) in q.connections().iter() {
            if let ConnectionKind::Core(c) = w.kind {
                wired_by_cond.entry(c).or_default().push(id);
            }
        }
        let conductors: Vec<Conductor> = self
            .conductors_of(cable)
            .into_iter()
            .filter(|c| wired_by_cond.contains_key(&c.id))
            .collect();
        let entries: Vec<(&[Id<Connection>], Option<&str>)> = conductors
            .iter()
            .map(|c| (wired_by_cond[&c.id].as_slice(), Some(c.core.as_str())))
            .collect();
        let needs = core_needs(&q, &entries);
        let room = cable_room(&part.sections.cable_cores, &needs);
        room.short.map(|s| s.text())
    }

    /// The Cable form of the wires `wires` (doc 08 §7.2, §7.2.1): without a cable among them, proposes the first
    /// `CableFit::Fits` or `CableFit::ShieldFree` offer of [`Self::cable_type_offers`], or empty with `written_size`
    /// set to the written type of rule 1's thickest wire when it has a place for every wire (rule 5); for a device's
    /// lead without a hand-set wire cross-section, [`Self::lead_proposal`] (rule 9), else the written size in the
    /// pins' colours.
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
        let mut under_drawn_wire = None;
        let (tag, type_text, mut rows) = match cable {
            Some(c) => (
                self.device_tag(c).unwrap_or_default(),
                self.cable_type_text(c),
                self.cable_wires(c),
            ),
            None => {
                let ids: Vec<[Id<Connection>; 1]> = wires.iter().map(|w| [Id::from_uuid(*w)]).collect();
                let entries: Vec<(&[Id<Connection>], Option<&str>)> =
                    ids.iter().map(|w| (w.as_slice(), None)).collect();
                let needs = core_needs(&q, &entries);
                let sized = self.wires_size(wires, &needs);
                size_wire = sized.wire;
                under_drawn_wire = sized.under_drawn;
                let (csa, any_hand) = (sized.csa, sized.any_hand);
                let non_shield = needs.iter().filter(|n| n.place != CorePlace::Shield).count();
                let pe = needs.iter().any(|n| n.place == CorePlace::GreenYellow);
                let green_yellow = |l: &Lead| l.pins.iter().any(|(_, name, _)| name == "GNYE");
                let pe = lead.as_ref().map_or(pe, green_yellow);
                let written = if non_shield > 0 && (non_shield > 1 || !pe) {
                    let cores = written_cores(non_shield, pe, csa);
                    let cc: Vec<CableCore> = cores.iter().map(TypeCore::as_cable_core).collect();
                    let size = ew_derive::cable_type_text(
                        cores.iter().map(|c| (c.colour.as_ref(), c.csa.as_ref())),
                        None,
                    );
                    (size, cable_room(&cc, &needs).short.is_none())
                } else {
                    (String::new(), false)
                };
                let offers = self.cable_type_offers(wires);
                let text = if let Some(l) = lead.as_ref().filter(|_| !any_hand) {
                    match self.lead_proposal(l, wires, &needs, &offers) {
                        Some((text, known)) => {
                            length = known;
                            text
                        }
                        None if written.1 => written.0,
                        None => String::new(),
                    }
                } else {
                    match offers
                        .first()
                        .filter(|o| matches!(o.fit, CableFit::Fits | CableFit::ShieldFree))
                    {
                        Some(best) => best.number.clone(),
                        None => {
                            if written.1 {
                                written_size = written.0;
                            }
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
            length = length_metres(&held.length, self.decimal_comma());
        }
        CableForm {
            cable,
            tag,
            rows: self.assign_cores(&cores, &rows),
            shield_ends: (of_rows.iter())
                .map(|w| ew_derive::shield_end_off_earth(&q, Id::from_uuid(*w)))
                .collect(),
            length,
            pre_assembled: held.map_or_else(|| self.maker_made(wires, &type_text), |c| c.pre_assembled),
            type_text,
            written_size,
            size_wire,
            under_drawn_wire,
            lead: lead.is_some(),
        }
    }

    /// The rows with their cores (doc 08 §7.2.1 rules 7 and 8): a row keeps a core of `cores` it has; of a device's
    /// lead a row without one takes the core of its pin's colour; then [`core_needs`] gives the shield's wire a free
    /// shield, an N wire the blue core, a PE wire the green-yellow core (none of them where more wires say PE than
    /// free green-yellow cores and a shield is free), and every other row the next free core that is neither a shield
    /// nor green-yellow.
    pub fn assign_cores(&self, cores: &[TypeCore], rows: &[(Uuid, String)]) -> Vec<(Uuid, String)> {
        let q = self.query();
        let partition = q.get::<PotentialPartition>(());
        let ids: Vec<[Id<Connection>; 1]> = rows.iter().map(|(w, _)| [Id::from_uuid(*w)]).collect();
        let entries: Vec<(&[Id<Connection>], Option<&str>)> = ids
            .iter()
            .zip(rows)
            .map(|(w, (_, c))| (w.as_slice(), (!c.is_empty()).then_some(c.as_str())))
            .collect();
        let places: Vec<CorePlace> = core_needs(&q, &entries).into_iter().map(|n| n.place).collect();
        let said: Vec<Option<PotentialType>> = rows
            .iter()
            .map(|(w, _)| {
                let wire = q.connections().get(Id::<Connection>::from_uuid(*w))?;
                let p =
                    partition.potential_at(EndpointKey::of(&wire.a).or_else(|| EndpointKey::of(&wire.b))?)?;
                ew_derive::said_type(&q, p.id)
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
        assign_cores(cores, &rows, &places, &said)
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
            // A number several makers have names no one part.
            self.cable_part_named(type_text)?;
            // A type whose cross-section reads two ways (`2X1,500`) is said to (doc 16 §6.3).
            let two_ways = written_parts(type_text)
                .and_then(|(_, _, size)| crate::output::csa_reads_two_ways(size, Some(self.decimal_comma())));
            if let Some(why) = two_ways {
                let args = why.args().iter().filter_map(|a| match a {
                    ew_l10n::TextArg::Plain(s) => Some(s.clone()),
                    _ => None,
                });
                return Err(refused(why.key(), args.collect()));
            }
            return Err(refused(
                key!("error-cable-type"),
                vec![type_text.trim().to_owned()],
            ));
        };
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

/// [`Session::assign_cores`] with each row's [`CorePlace`] (from [`core_needs`]) and its potential's type `said`,
/// in the rows' order (doc 08 §7.2.1 rules 7 and 8).
fn assign_cores(
    cores: &[TypeCore],
    rows: &[(Uuid, String)],
    places: &[CorePlace],
    said: &[Option<PotentialType>],
) -> Vec<(Uuid, String)> {
    let mut out: Vec<(Uuid, String)> = rows.to_vec();
    let mut taken: BTreeSet<String> = rows
        .iter()
        .filter(|(_, c)| cores.iter().any(|t| t.core == *c))
        .map(|(_, c)| c.clone())
        .collect();
    let mut unassigned: Vec<usize> = Vec::new();
    for (i, (_, c)) in rows.iter().enumerate() {
        if !taken.contains(c) {
            out[i].1 = String::new();
            unassigned.push(i);
        }
    }
    // 1. Shield's wires take free shields first.
    for &i in &unassigned {
        if places.get(i).copied() == Some(CorePlace::Shield)
            && let Some(t) = cores.iter().find(|t| t.shield && !taken.contains(&t.core))
        {
            taken.insert(t.core.clone());
            out[i].1 = t.core.clone();
        }
    }
    // 2. N wires take the blue core.
    for &i in &unassigned {
        if !out[i].1.is_empty() || places.get(i).copied() != Some(CorePlace::Core) {
            continue;
        }
        if said.get(i).cloned().flatten() == Some(PotentialType::N)
            && let Some(t) = cores
                .iter()
                .find(|t| !t.shield && t.is(IecColour::Bu) && !taken.contains(&t.core))
        {
            taken.insert(t.core.clone());
            out[i].1 = t.core.clone();
        }
    }
    // 3. PE wires take green-yellow cores — unless more wires say PE than free green-yellow cores and a shield is
    // free (rule 7: which one is the shield's is not known).
    let pe_rows: Vec<usize> = unassigned
        .iter()
        .copied()
        .filter(|&i| out[i].1.is_empty() && places.get(i).copied() == Some(CorePlace::GreenYellow))
        .collect();
    let free_gnye = cores
        .iter()
        .filter(|t| t.green_yellow() && !taken.contains(&t.core))
        .count();
    let free_shields = cores
        .iter()
        .filter(|t| t.shield && !taken.contains(&t.core))
        .count();
    if !(pe_rows.len() > free_gnye && free_shields > 0) {
        for i in pe_rows {
            if let Some(t) = cores
                .iter()
                .find(|t| t.green_yellow() && !taken.contains(&t.core))
            {
                taken.insert(t.core.clone());
                out[i].1 = t.core.clone();
            }
        }
    }
    // 4. Every other non-shield, non-PE wire takes the next free core that is neither a shield nor green-yellow.
    for &i in &unassigned {
        if !out[i].1.is_empty() || places.get(i).copied() != Some(CorePlace::Core) {
            continue;
        }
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
        let (n, pe, csa) = written_type(text, None).unwrap();
        written_cores(n, pe, csa).into_iter().map(|c| c.core).collect()
    }

    #[test]
    fn a_written_type_gives_the_harmonised_cores() {
        assert_eq!(cores("3G1.5"), ["BN", "BU", "GNYE"]);
        assert_eq!(cores("2 x 1,5 mm²"), ["BN", "BU"]);
        assert_eq!(cores("2g1.5"), ["BN", "GNYE"]);
        assert_eq!(cores("4x0.75"), ["BU", "BN", "BK", "GY"]);
        assert_eq!(cores("7G1.5"), ["1", "2", "3", "4", "5", "6", "GNYE"]);
        assert_eq!(
            written_type("3G1.5", None).map(|t| t.2),
            Some(Csa::Mm2(Dec3(1_500)))
        );
        assert_eq!(written_type("2x awg 20", None).map(|t| t.2), Some(Csa::Awg(20)));
        for not in ["", "G1.5", "3G", "3Y1.5", "0x1.5", "1G1.5", "3x0", "2X AWG50"] {
            assert_eq!(written_type(not, None), None, "{not}");
        }
    }

    #[test]
    fn rows_keep_their_core_and_new_ones_take_the_next_free() {
        let t: Vec<TypeCore> = written_cores(3, true, Csa::Mm2(Dec3(1_500)));
        let (a, b, c) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let rows = vec![(a, "BU".to_owned()), (b, String::new()), (c, String::new())];
        assert_eq!(
            assign_cores(
                &t,
                &rows,
                &[CorePlace::Core, CorePlace::Core, CorePlace::GreenYellow],
                &[None, None, Some(PotentialType::Pe)]
            ),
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
                &[CorePlace::Core, CorePlace::GreenYellow, CorePlace::Core],
                &[Some(N), Some(Pe), Some(L1)]
            )),
            ["BU", "GNYE", "BN"]
        );
        let two = written_cores(2, false, Csa::Mm2(Dec3(1_500)));
        assert_eq!(
            cores(assign_cores(
                &two,
                &empty(&[a, b]),
                &[CorePlace::Core, CorePlace::Core],
                &[None, Some(N)]
            )),
            ["BN", "BU"]
        );
        assert_eq!(
            cores(assign_cores(
                &two,
                &empty(&[a, b]),
                &[CorePlace::Core, CorePlace::Core],
                &[Some(N), None]
            )),
            ["BU", "BN"]
        );
        // A wire of no known type never takes the green-yellow core.
        let pe = written_cores(2, true, Csa::Mm2(Dec3(1_500)));
        assert_eq!(
            cores(assign_cores(
                &pe,
                &empty(&[a, b]),
                &[CorePlace::Core, CorePlace::Core],
                &[None, None]
            )),
            ["BN", ""]
        );
    }
}
