// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The declaration of a part's fields (doc 07 §2.5, §5.4, §5.7): every member of a part, with its word, the group of
//! the part's sheet it stands in, which parts have it, how a person meets it, and what reads it and does without it.
//! It is the one list of a part's members: the place for parts shows the fields of [`fields_of`], says what a part
//! lacks by [`lacks`], and a feature asks [`lacking`] instead of testing members itself. A field's kind of value is the
//! part schema's; a member added to the schema fails the guard's test in `ew-api` until it has its row here.
//!
//! A path names a member as the part's JSON form does: `mech.width`, a list's item member `cp_pattern[].csa_min`, a
//! list of values `meta.sources[]`. A reference to another part (`sections.enclosure.plate`) is one field. A named
//! technical value is `tech_data.<key>`: a key of the part's technical data that the program computes with.

use ew_l10n::{Text, TextArg};
use ew_schema::{FittingSide, MountKind, Part, PartKind, PortConnection};
use serde_json::Value;

mod declared;
mod member;
mod pneumatic;

pub use declared::PART_FIELDS;
pub use member::{cable_word, member_text, report_member_text};
pub use pneumatic::{Pieces, PneuKind, acting_drawn, is_fluid, pneumatic_kind, solenoids_of};

/// The group of a part's sheet a field stands in, in the sheet's order (doc 07 §5.4): Connections follows On the
/// schematic, where the pins it lists are named; the kinds' own groups stand between In the cabinet and Technical data.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Group {
    /// The maker, the number, the kind, the description.
    Identity,
    /// Datasheets, manuals, drawings and web addresses of the part.
    Documents,
    /// How it is drawn on a schematic page: its pieces, its pins, its box.
    Schematic,
    /// The clamps of its pins.
    Connections,
    /// Its size, how it mounts, its front and its holes.
    Cabinet,
    /// A cabinet's own data.
    Enclosure,
    /// A mounting plate's own data.
    Plate,
    /// A rail's own data.
    Rail,
    /// A wiring duct's own data.
    Duct,
    /// A cable's cores and size.
    Cable,
    /// A wire's own data.
    Wire,
    /// A ferrule's or a lug's own data.
    Ferrule,
    /// A marker's own data.
    Marker,
    /// A cable gland's own data.
    Gland,
    /// A valve's coil and ports.
    Valve,
    /// A cylinder's sizes and how it is driven (doc 11 §2.6).
    Cylinder,
    /// A tube's own data.
    Tube,
    /// What the part is in the PLC.
    Plc,
    /// Its network ports.
    Ports,
    /// The values the program computes with, and free rows.
    Technical,
    /// What it brings and the forms it is also sold in.
    GoesWith,
    /// Where it came from.
    About,
}

impl Group {
    /// The group's word.
    pub fn word(self) -> &'static str {
        match self {
            Group::Identity => key!("part-group-identity"),
            Group::Documents => key!("part-group-documents"),
            Group::Schematic => key!("part-group-schematic"),
            Group::Cabinet => key!("part-group-cabinet"),
            Group::Connections => key!("part-group-connections"),
            Group::Enclosure => key!("part-group-enclosure"),
            Group::Plate => key!("part-group-plate"),
            Group::Rail => key!("part-group-rail"),
            Group::Duct => key!("part-group-duct"),
            Group::Cable => key!("part-group-cable"),
            Group::Wire => key!("part-group-wire"),
            Group::Ferrule => key!("part-group-ferrule"),
            Group::Marker => key!("part-group-marker"),
            Group::Gland => key!("part-group-gland"),
            Group::Valve => key!("part-group-valve"),
            Group::Cylinder => key!("part-group-cylinder"),
            Group::Tube => key!("part-group-tube"),
            Group::Plc => key!("part-group-plc"),
            Group::Ports => key!("part-group-ports"),
            Group::Technical => key!("part-group-technical"),
            Group::GoesWith => key!("part-group-goes-with"),
            Group::About => key!("part-group-about"),
        }
    }

    /// The group's name in a command or a script (`cabinet`, `goes_with`).
    pub fn name(self) -> &'static str {
        match self {
            Group::Identity => "identity",
            Group::Documents => "documents",
            Group::Schematic => "schematic",
            Group::Cabinet => "cabinet",
            Group::Connections => "connections",
            Group::Enclosure => "enclosure",
            Group::Plate => "plate",
            Group::Rail => "rail",
            Group::Duct => "duct",
            Group::Cable => "cable",
            Group::Wire => "wire",
            Group::Ferrule => "ferrule",
            Group::Marker => "marker",
            Group::Gland => "gland",
            Group::Valve => "valve",
            Group::Cylinder => "cylinder",
            Group::Tube => "tube",
            Group::Plc => "plc",
            Group::Ports => "ports",
            Group::Technical => "technical",
            Group::GoesWith => "goes_with",
            Group::About => "about",
        }
    }

    /// The group named `name` ([`Group::name`]) among those a field stands in.
    pub fn named(name: &str) -> Option<Group> {
        PART_FIELDS.iter().map(|f| f.group).find(|g| g.name() == name)
    }

    /// The group the field at `path` stands in: what a check's Edit part… names to open the sheet where the person
    /// enters what it lacks.
    pub fn of(path: &str) -> Option<Group> {
        PART_FIELDS.iter().find(|f| f.path == path).map(|f| f.group)
    }
}

/// Which parts have a field, or which parts a reader reads it of: a predicate over the part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Has {
    /// Every part.
    Every,
    /// The parts of these kinds.
    Kinds(&'static [PartKind]),
    /// An accessory a terminal strip may take (an end plate, a cover, a marker): an accessory part that is no fitting.
    StripAccessory,
    /// A part that stands in a cabinet with a size of its own: every kind but those a wire consumes, a cable, a tube,
    /// a cabinet, a plate, a rail and a gland, whose sizes are their own groups'.
    Mounted,
    /// A mounted part that is placed on a rail or a surface by itself: a mounted part but a duct and an accessory.
    Placed,
    /// A placed part that is not said to be Not mounted, nor to stand on its parent: one that takes room in the cabinet.
    Stands,
    /// A placed part that is not said to be Not mounted: one that stands in the cabinet, or on its parent there, where
    /// its depth reaches behind a door ([`crate::behind_door`]).
    Reaches,
    /// A mounted part that takes room in the cabinet and that the assembly list prints: every one but a duct.
    Listed,
    /// A part that needs holes made for it: it mounts in a cut-out of a door or a wall, or is screwed on.
    Cutout,
    /// A placed part that stands behind a door, not in its cut-out: the closed door must clear what is in front of it.
    Behind,
    /// A part whose accessories the lists count (doc 07 §2.5): a part a device holds, a carrier's (a rail, a duct) and a
    /// cable's gland; not a part a wire consumes, counted from the wires, nor a tube, counted by its length.
    Brings,
    /// A part whose devices have pins: a device, a terminal, a busbar, an accessory, a configured product.
    Pinned,
    /// A part with a clamp now: a pin that is no port (doc 07 §5.14.2), which a wire lands on. A reader of the pins'
    /// clamps on it reads those pins alone.
    Clamps,
    /// A device with a pin named by a conductor's colour (a sensor's BN, BK and BU), or with a piece drawn with such pins
    /// that are not named yet: the parts a cable can be moulded on.
    Coloured,
    /// A part that is drawn on a schematic page: a device, a terminal, a configured product.
    Drawn,
    /// A part drawn with pieces whose wires land on clamps: drawn, with a piece whose pins take wires (not a piece of
    /// ports alone, whose ports take tubes, §5.14.2). A reader of the pieces' pins on it reads those pieces alone.
    Wired,
    /// A part whose wires a person lands: no pin of it is a wire of a cable moulded on it. Why the readers of the clamps
    /// read nothing of the others ([`ready_for`]).
    Landed,
    /// A part with a pneumatic section (a valve, a valve terminal, a regulator).
    Fluid,
    /// A pneumatic part of one of these kinds (doc 07 §5.14 rule 3); a sensor only where a piece has a pneumatic port (a
    /// pressure switch), as the table Ports asks of it. A field of such a part is also shown where the part holds a
    /// value in it (rule 7).
    Pneumatic(&'static [PneuKind]),
    /// A part with a port that is a barb for a tube, whose size is the tube's inner diameter (doc 11 §2.8 rule 1).
    Barbed,
    /// A fitting with a thread: neither one for further tubes, a union or a T, nor one with a stem (doc 11 §2.8 rule
    /// 21).
    ThreadedFitting,
    /// A fitting with a stem for a push-in port.
    StemFitting,
    /// Any other fitting: one that can have a thread.
    StemlessFitting,
    /// A part with solenoids in its pneumatic section: a solenoid valve.
    Solenoids,
    /// A device, whose electrical values a feature reads: a pneumatic one only where a piece has an electrical point (a
    /// valve's coil, a sensor; doc 07 §5.14 rule 8).
    Electric,
    /// An [`Has::Electric`] device whose supply voltage a feature reads, but not a solenoid valve: its voltage is its
    /// coil's, asked once, as Coil voltage (doc 07 §5.14, `fluid.coil`).
    Supply,
    /// An [`Has::Electric`] device with a pin that gives a voltage, by itself or by its piece: a power supply, a battery, a
    /// transformer. Not a PLC module, whose outputs switch a supply that is another one.
    Gives,
    /// A part with a PLC section: a module or a station.
    Plc,
    /// A part that holds cylinder data: a cylinder, a gripper, a rotary drive (doc 11 §2.6).
    Cylinder,
    /// A part that holds cylinder data not said to be single-acting: its retracting stroke reads the rod.
    DoubleActing,
    /// A cable part with cores (other than a shield) that is not for a bus (`sections.bus.cable_for`).
    NonBusCores,
}

impl Has {
    /// Whether part `p`, of the pieces `pieces`, has it.
    pub fn holds(self, p: &Part, pieces: &Pieces) -> bool {
        use PartKind as K;
        match self {
            Has::Every => true,
            Has::Kinds(kinds) => kinds.contains(&p.kind),
            Has::StripAccessory => {
                p.kind == K::Accessory && pneumatic_kind(p, pieces) != Some(PneuKind::Fitting)
            }
            Has::Mounted => !matches!(
                p.kind,
                K::Wire
                    | K::Ferrule
                    | K::Marker
                    | K::Cable
                    | K::Tube
                    | K::Enclosure
                    | K::MountingPlate
                    | K::Rail
                    | K::Gland
            ),
            // An accessory (a plug, a bridge, an end plate) is placed with what it goes with, never on its own.
            Has::Placed => Has::Mounted.holds(p, pieces) && !matches!(p.kind, K::Duct | K::Accessory),
            Has::Stands => Has::Placed.holds(p, pieces) && Has::Listed.holds(p, pieces),
            Has::Reaches => {
                Has::Placed.holds(p, pieces)
                    && p.mech.as_ref().and_then(|m| m.mount_kind.as_ref()) != Some(&MountKind::None)
            }
            Has::Listed => {
                Has::Mounted.holds(p, pieces)
                    && p.kind != K::Duct
                    && (p.mech.as_ref().and_then(|m| m.mount_kind.as_ref())).is_none_or(MountKind::mounts)
            }
            Has::Cutout => matches!(
                p.mech.as_ref().and_then(|m| m.mount_kind.as_ref()),
                Some(MountKind::DoorCutout | MountKind::Screw)
            ),
            Has::Behind => {
                Has::Placed.holds(p, pieces)
                    && !matches!(
                        p.mech.as_ref().and_then(|m| m.mount_kind.as_ref()),
                        Some(MountKind::DoorCutout)
                    )
            }
            Has::Brings => !p.kind.is_consumable() && p.kind != K::Tube,
            Has::Pinned => matches!(
                p.kind,
                K::Device | K::Terminal | K::Busbar | K::Accessory | K::Configured
            ),
            // A pin that waits for its piece is not named on one yet (doc 07 §5.14.2 rule 1).
            Has::Clamps => p.cp_pattern.iter().any(|c| {
                !pieces.is_port(p, c.idx) && !pieces.waits(p, c.idx) && !crate::lead::moulded_pin(p, c)
            }),
            Has::Landed => {
                !crate::lead::moulded_on(p)
                    || !p.cp_pattern.is_empty()
                        && !p.cp_pattern.iter().any(|c| crate::lead::moulded_pin(p, c))
            }
            Has::Coloured => {
                p.kind == K::Device
                    && (p.cp_pattern.iter())
                        .map(|c| c.designation.as_str())
                        .chain(pieces.unnamed_pins(p))
                        .any(|d| crate::lead::core_colour(d).is_some())
            }
            Has::Drawn => matches!(p.kind, K::Device | K::Terminal | K::Configured),
            Has::Wired => {
                Has::Drawn.holds(p, pieces)
                    && (0..p.function_template.len()).any(|k| pieces.clamped_piece(p, k))
            }
            Has::Fluid => p.sections.fluid.is_some(),
            Has::Pneumatic(kinds) => pneumatic_kind(p, pieces)
                .is_some_and(|k| kinds.contains(&k) && (k != PneuKind::Sensor || pieces.has_port(p))),
            Has::Barbed => (p.sections.fluid.iter())
                .flat_map(|f| f.ports.iter())
                .any(|port| port.connection == Some(PortConnection::Barb)),
            Has::ThreadedFitting => {
                let fitting = p.sections.fluid.as_ref().and_then(|f| f.fitting.as_ref());
                fitting.is_none_or(|f| f.further_tubes.is_empty() && f.connection != Some(FittingSide::Stem))
            }
            Has::StemFitting => (p.sections.fluid.as_ref())
                .and_then(|f| f.fitting.as_ref())
                .is_some_and(|f| f.connection == Some(FittingSide::Stem)),
            Has::StemlessFitting => {
                pneumatic_kind(p, pieces) == Some(PneuKind::Fitting) && !Has::StemFitting.holds(p, pieces)
            }
            Has::Solenoids => p.sections.fluid.as_ref().is_some_and(|f| !f.solenoids.is_empty()),
            Has::Electric => {
                p.kind == K::Device && (pneumatic_kind(p, pieces).is_none() || pieces.has_electrical(p))
            }
            Has::Supply => {
                Has::Electric.holds(p, pieces)
                    && !matches!(
                        pneumatic_kind(p, pieces),
                        Some(PneuKind::Valve | PneuKind::TerminalValve)
                    )
            }
            Has::Gives => {
                let gives = |c: &ew_schema::CpData| {
                    (c.output.as_ref()).is_some_and(|o| o.voltage > ew_units::Dec3::ZERO)
                };
                Has::Electric.holds(p, pieces)
                    && !Has::Plc.holds(p, pieces)
                    && (p.cp_pattern.iter().any(gives) || pieces.has_output(p))
            }
            Has::Plc => p.sections.plc.is_some(),
            Has::Cylinder => p.sections.fluid.as_ref().is_some_and(|f| f.cylinder.is_some()),
            Has::DoubleActing => p
                .sections
                .fluid
                .as_ref()
                .and_then(|f| f.cylinder.as_ref())
                .is_some_and(|c| c.acting != Some(ew_schema::CylinderActing::Single)),
            Has::NonBusCores => {
                p.kind == K::Cable
                    && p.sections.cable_cores.iter().any(|c| !c.shield)
                    && p.sections.bus.as_ref().is_none_or(|b| b.cable_for.is_empty())
            }
        }
    }
}

/// Whether no layout places a device or a part of pneumatic kind `kind`: it sits on the machine or in its lines. The one
/// declaration of these kinds (doc 07 §5.14 rule 8, doc 12 §2.7 rule 6).
pub(crate) fn no_layout_places(kind: PneuKind) -> bool {
    use PneuKind as K;
    matches!(kind, K::Cylinder | K::Gripper | K::Sensor | K::Flow | K::Fitting)
}

/// Whether a part leaves the fields of `group` out. A part of pneumatic kind `kind` (doc 07 §5.14 rule 8): In the cabinet
/// for the kinds no layout places ([`no_layout_places`]); On the schematic for a fitting and a tube, which are never
/// drawn. It and a part with a cable moulded on it: Connection points where no pin is a clamp (§5.14.2).
fn leaves_out(kind: Option<PneuKind>, group: Group, p: &Part, pieces: &Pieces) -> bool {
    use PneuKind as K;
    match group {
        Group::Cabinet => kind.is_some_and(no_layout_places),
        Group::Schematic => matches!(kind, Some(K::Fitting | K::Tube)),
        Group::Connections => (kind.is_some() || !Has::Landed.holds(p, pieces)) && !pieces.has_clamp(p),
        _ => false,
    }
}

/// A form of the sheet that writes a member together with others: a table or a drawing of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    /// The maker, typed by name and offered from the makers known.
    Maker,
    /// The part's documents (files and web addresses).
    Documents,
    /// Drawn as: the pieces with their pins and symbols.
    Pieces,
    /// The pins, and a terminal's levels and clamps.
    PinGrid,
    /// The device box.
    Box,
    /// A cable's cores.
    Cores,
    /// The network ports.
    Ports,
    /// The PLC channels.
    Channels,
    /// The holes of the front.
    Holes,
    /// The free rows of technical data.
    Technical,
}

/// How a person meets a field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Entry {
    /// One value typed or chosen; its kind of value is the schema's.
    Field,
    /// A column of the table over the list member named.
    Column(&'static str),
    /// A member that a form writes.
    Form(Form),
    /// Derived or brought, shown and not typed.
    Shown,
    /// Nothing reads it: not asked for, shown under Also stored when it has a value; why, by key.
    Stored(&'static str),
}

/// What a value must be beyond what the schema's type says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Limit {
    /// Nothing more.
    None,
    /// A length above zero (a size; a clearance may be zero).
    AboveZero,
}

/// What a feature does without a field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Without {
    /// It cannot use the part.
    Refused,
    /// A check passes the part by, or a list leaves a cell empty.
    Skipped,
    /// A default is taken, and the sentence names it.
    Assumed,
    /// It is only printed or shown; nothing is said while it is empty, and the sentence says what it is for.
    Printed,
}

/// A feature of the program that reads a part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feature {
    /// The parts list.
    PartsList,
    /// Choosing a part for a device.
    PartChoice,
    /// Finding a part.
    Search,
    /// Where a part came from.
    About,
    /// Placing its pieces on a schematic page.
    Placing,
    /// The potentials its pins carry.
    Potentials,
    /// The terminal diagram's levels.
    Terminals,
    /// Its footprint on the cabinet layout.
    Footprint,
    /// Whether it fits a rail.
    RailFit,
    /// What is kept free round it.
    Clearance,
    /// The doors and walls it stands in.
    Surfaces,
    /// What it takes behind a door.
    DoorReach,
    /// The hole table and the drawings for drilling.
    HoleTable,
    /// The part card.
    PartCard,
    /// The cabinet's outline and its faces.
    Cabinet,
    /// The cabinet's plate.
    PlateFrame,
    /// Drawing a duct.
    DuctSize,
    /// The treatment of the wire ends.
    WireEnds,
    /// The check that a wire fits its clamp.
    ClampFit,
    /// The ferrule a wire end gets.
    FerruleChoice,
    /// The labels a marker takes.
    MarkerFit,
    /// The wire part a wire matches.
    StockMatch,
    /// Drawing a cable with its cores.
    CableCores,
    /// The gland a cable gets.
    GlandChoice,
    /// The network pages.
    Bus,
    /// The PLC configuration.
    Plc,
    /// The load on a PLC module's outputs.
    OutputLoad,
    /// Sizing the wires a protective device protects.
    WireSizing,
    /// The load a PLC output drives.
    SupplyLoad,
    /// The assembly list.
    AssemblyList,
    /// What a part brings with it.
    Accessories,
    /// The pneumatic pages.
    Fluid,
    /// The check of a tube against its ports and its pressure.
    TubeFit,
    /// A cylinder's air consumption and force, and the flow of the valves and units that feed it (doc 11 §5.7).
    AirForce,
    /// The check of a coil against its output.
    CoilCheck,
    /// How full a wiring duct is (EW-LAY-007).
    DuctFill,
    /// The way of a wire from a pin (which edge it leaves by).
    WireWay,
}

impl Feature {
    /// The feature's word (Ready for's row).
    pub fn word(self) -> &'static str {
        match self {
            Feature::PartsList => key!("part-feature-parts-list"),
            Feature::PartChoice => key!("part-feature-part-choice"),
            Feature::Search => key!("part-feature-search"),
            Feature::About => key!("part-feature-about"),
            Feature::Placing => key!("part-feature-placing"),
            Feature::Potentials => key!("part-feature-potentials"),
            Feature::Terminals => key!("part-feature-terminals"),
            Feature::Footprint => key!("part-feature-footprint"),
            Feature::RailFit => key!("part-feature-rail-fit"),
            Feature::Clearance => key!("part-feature-clearance"),
            Feature::Surfaces => key!("part-feature-surfaces"),
            Feature::DoorReach => key!("part-feature-door-reach"),
            Feature::HoleTable => key!("part-feature-hole-table"),
            Feature::PartCard => key!("part-feature-part-card"),
            Feature::Cabinet => key!("part-feature-cabinet"),
            Feature::PlateFrame => key!("part-feature-plate-frame"),
            Feature::DuctSize => key!("part-feature-duct-size"),
            Feature::WireEnds => key!("part-feature-wire-ends"),
            Feature::ClampFit => key!("part-feature-clamp-fit"),
            Feature::FerruleChoice => key!("part-feature-ferrule-choice"),
            Feature::MarkerFit => key!("part-feature-marker-fit"),
            Feature::StockMatch => key!("part-feature-stock-match"),
            Feature::CableCores => key!("part-feature-cable-cores"),
            Feature::GlandChoice => key!("part-feature-gland-choice"),
            Feature::Bus => key!("part-feature-bus"),
            Feature::Plc => key!("part-feature-plc"),
            Feature::OutputLoad => key!("part-feature-output-load"),
            Feature::WireSizing => key!("part-feature-wire-sizing"),
            Feature::SupplyLoad => key!("part-feature-supply-load"),
            Feature::AssemblyList => key!("part-feature-assembly-list"),
            Feature::Accessories => key!("part-feature-accessories"),
            Feature::Fluid => key!("part-feature-fluid"),
            Feature::TubeFit => key!("part-feature-tube-fit"),
            Feature::AirForce => key!("part-feature-air-force"),
            Feature::CoilCheck => key!("part-feature-coil-check"),
            Feature::DuctFill => key!("part-feature-duct-fill"),
            Feature::WireWay => key!("part-feature-wire-way"),
        }
    }
}

/// A feature that reads a field: what it does without it and the sentence that says so (or, for [`Without::Printed`],
/// what the field is for), and which parts it reads it of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reader {
    /// The feature.
    pub feature: Feature,
    /// What it does without the field.
    pub without: Without,
    /// Its sentence, by key; `{ $p0 }`, where the sentence has it, names the fields lacking.
    pub says: &'static str,
    /// The parts it reads the field of (beside the field's own [`PartField::has`]).
    pub on: Has,
}

/// One field of a part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PartField {
    /// The member's path.
    pub path: &'static str,
    /// Its word, by key.
    pub word: &'static str,
    /// The group of the sheet it stands in.
    pub group: Group,
    /// Which parts have it.
    pub has: Has,
    /// How a person meets it.
    pub entry: Entry,
    /// What its value must be beyond its type.
    pub limit: Limit,
    /// What reads it; empty only for [`Entry::Stored`].
    pub readers: &'static [Reader],
    /// The unit its number is given in, as printed (`mm²`, `V`), where its type does not say it (a length is in mm, a
    /// cross-section in mm²); `None` for a field that is no measure.
    pub unit: Option<&'static str>,
    /// The sentence, by key, that refuses a value [`Limit::AboveZero`] does not allow, where the field has one of its
    /// own (a tube's order increment, doc 11 §2.4); `None`: the one every size is refused with.
    pub refusal: Option<&'static str>,
    /// The words makers' data sheets have for it where they are others than its own, by key, joined by ", ": its label
    /// says them under the pointer, and a table's column with one of them as its header is the field's.
    pub sheet_words: Option<&'static str>,
}

impl PartField {
    /// The field, its number given in `unit` ([`PartField::unit`]).
    const fn unit(self, unit: &'static str) -> PartField {
        PartField {
            unit: Some(unit),
            ..self
        }
    }

    /// The field, a value it does not allow refused with the sentence `key` ([`PartField::refusal`]).
    const fn refused(self, key: &'static str) -> PartField {
        PartField {
            refusal: Some(key),
            ..self
        }
    }

    /// The field, which data sheets call by the words `key` ([`PartField::sheet_words`]).
    const fn called(self, key: &'static str) -> PartField {
        PartField {
            sheet_words: Some(key),
            ..self
        }
    }
}

/// What a part lacks for one feature: the reader's sentence and the fields it lacks, in the declaration's order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Lack {
    /// The feature.
    pub feature: Feature,
    /// What it does without them.
    pub without: Without,
    /// Its sentence, by key.
    pub says: &'static str,
    /// The fields lacking.
    pub fields: Vec<&'static PartField>,
    /// The port whose size lacks, which the sentence names ("Port 2 has an external thread and its Port thread is
    /// empty.", doc 11 §2.8 rule 27); `None` for a lack of the whole part.
    pub port: Option<String>,
}

impl Lack {
    /// Whether it is a warning (doc 07 §5.7): the feature cannot use the part, or passes it by. A lack whose feature
    /// takes a default is a note: it marks no part as lacking (no dot, not under Incomplete).
    pub fn is_warning(&self) -> bool {
        matches!(self.without, Without::Refused | Without::Skipped)
    }

    /// The sentence, the fields lacking joined in the reader's language where it names them.
    pub fn text(&self) -> Text {
        if let (Some(port), [field]) = (&self.port, &self.fields[..]) {
            return Text::checked_by_macro(
                self.says,
                crate::text_english(self.says).unwrap_or("?"),
                Some(crate::catalogue),
                vec![TextArg::Text(word(field.word)), port.into()],
            );
        }
        let words = TextArg::List(ew_l10n::List::new(
            self.fields
                .iter()
                .map(|f| TextArg::Text(word_in(f.word)))
                .collect(),
            text!("part-fields-between"),
            text!("part-fields-and"),
        ));
        sentence(self.says, words)
    }
}

/// The words of the declared fields at `paths` as a sentence names them, joined in the reader's language ("piston
/// diameter and stroke"): the sizes a not-sized actuator lacks (doc 11 §5.7 rule 11).
pub fn fields_arg(paths: &[&str]) -> TextArg {
    TextArg::List(ew_l10n::List::new(
        paths
            .iter()
            .filter_map(|p| field(p))
            .map(|f| TextArg::Text(word_in(f.word)))
            .collect(),
        text!("part-fields-between"),
        text!("part-fields-and"),
    ))
}

/// The text of a declared key (a word, a group's, a feature's): checked when the declaration was built.
pub fn word(key: &'static str) -> Text {
    Text::checked_by_macro(
        key,
        crate::text_english(key).unwrap_or("?"),
        Some(crate::catalogue),
        Vec::new(),
    )
}

/// The word of a field as a sentence takes it (`width`, not `Width`): its key's `-in` form, which the text files give
/// beside every field's label, else the label.
pub fn word_in(key: &'static str) -> Text {
    let wanted = format!("{key}-in");
    match crate::KEYS.iter().find(|k| **k == wanted) {
        Some(k) => word(k),
        None => word(key),
    }
}

/// The name of the technical value `key`, the one rule every view names a technical value by (the sheet of Parts, a
/// device's properties, a part's card, what a library update changes): a declared field's word (`rated_current` is
/// "Rated current"), else the word the text files give a key the program knows (`part-tech-<key>`, `_` as `-`:
/// `rated_voltage` is "Rated voltage", "Nominale spanning"), else the key as the person wrote it; one written as a key
/// (`trip_current`, from an import) reads as the words it is made of, "Trip current".
pub fn tech_word(key: &str) -> Text {
    if let Some(f) = field(&format!("tech_data.{key}")) {
        return word(f.word);
    }
    let known = format!("part-tech-{}", key.replace('_', "-"));
    match crate::KEYS.iter().find(|k| **k == known) {
        Some(k) => word(k),
        None if key.contains('_') => {
            let words = key.replace('_', " ");
            let words = words.trim();
            let mut rest = words.chars();
            let first = rest.next().map(char::to_uppercase);
            Text::bare(first.into_iter().flatten().chain(rest).collect::<String>())
        }
        None => Text::bare(key.to_owned()),
    }
}

/// The sentence `says` of a reader, `fields` its argument where its English takes one.
fn sentence(says: &'static str, fields: TextArg) -> Text {
    let english = crate::text_english(says).unwrap_or("?");
    let args = if ew_l10n::arity(english) > 0 {
        vec![fields]
    } else {
        Vec::new()
    };
    Text::checked_by_macro(says, english, Some(crate::catalogue), args)
}

/// A reader of `feature` that does `without` and says `says`, of every part that has the field.
const fn r(feature: Feature, without: Without, says: &'static str) -> Reader {
    Reader {
        feature,
        without,
        says,
        on: Has::Every,
    }
}

/// A reader as [`r`], of the parts `on` only.
const fn r_on(feature: Feature, without: Without, says: &'static str, on: Has) -> Reader {
    Reader {
        feature,
        without,
        says,
        on,
    }
}

/// A field.
const fn f(
    path: &'static str,
    word: &'static str,
    group: Group,
    has: Has,
    entry: Entry,
    readers: &'static [Reader],
) -> PartField {
    PartField {
        path,
        word,
        group,
        has,
        entry,
        limit: Limit::None,
        readers,
        unit: None,
        refusal: None,
        sheet_words: None,
    }
}

/// A length that must be above zero.
const fn size(
    path: &'static str,
    word: &'static str,
    group: Group,
    has: Has,
    readers: &'static [Reader],
) -> PartField {
    PartField {
        path,
        word,
        group,
        has,
        entry: Entry::Field,
        limit: Limit::AboveZero,
        readers,
        unit: None,
        refusal: None,
        sheet_words: None,
    }
}

/// A member nothing reads: not asked for.
const fn stored(
    path: &'static str,
    word: &'static str,
    group: Group,
    has: Has,
    why: &'static str,
) -> PartField {
    PartField {
        path,
        word,
        group,
        has,
        entry: Entry::Stored(why),
        limit: Limit::None,
        readers: &[],
        unit: None,
        refusal: None,
        sheet_words: None,
    }
}

/// The field at `path` (a list's item member as `[]`: `cp_pattern[].csa_min`; an item's index, as a sheet's cell names
/// it, `accessories[2].part`, reads as `[]`), if one is declared.
pub fn field(path: &str) -> Option<&'static PartField> {
    let mut declared = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(open) = rest.find('[') {
        declared.push_str(&rest[..=open]);
        rest = &rest[open + 1..];
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        rest = &rest[digits..];
    }
    declared.push_str(rest);
    PART_FIELDS.iter().find(|f| f.path == declared)
}

/// The fields part `p`, of the pieces `pieces`, has, in the sheet's order: group by group, each group's in the
/// declaration's order.
pub fn fields_of(p: &Part, pieces: &Pieces) -> Vec<&'static PartField> {
    fields_shown(p, pieces, p)
}

/// [`fields_of`] as a sheet shows them while the part is open (doc 07 §5.14 rule 7): a field a pneumatic part's kind does
/// not show, or a group it leaves out (rule 8), is shown where `p` or `opened` (the part as its sheet opened it) holds a
/// value in it, so nothing held is hidden and a value emptied keeps its field while the part is open.
pub fn fields_shown(p: &Part, pieces: &Pieces, opened: &Part) -> Vec<&'static PartField> {
    let kind = pneumatic_kind(p, pieces);
    let jsons = [p, opened].map(|x| serde_json::to_value(x).unwrap_or(Value::Null));
    let held = |f: &PartField| jsons.iter().any(|j| held_in(j, f.path));
    let mut out: Vec<&'static PartField> = PART_FIELDS
        .iter()
        .filter(|f| {
            let out = leaves_out(kind, f.group, p, pieces);
            (f.has.holds(p, pieces) && !out) || ((kind.is_some() || out) && held(f))
        })
        .collect();
    out.sort_by_key(|f| f.group);
    out
}

/// What part `p`, of the pieces `pieces`, lacks: every reader that is not only printed, of a field the part has and
/// lacks, the fields merged per reader's sentence, in the order of the sheet.
pub fn lacks(p: &Part, pieces: &Pieces) -> Vec<Lack> {
    lacks_with_empty(p, pieces, &[])
}

/// [`lacks`], the fields at the paths `empty` lacking whatever the part gives: the identity fields a sheet holds empty,
/// which a part cannot (a part number, a maker), its other fields read over those it was opened with.
pub fn lacks_with_empty(p: &Part, pieces: &Pieces, empty: &[&str]) -> Vec<Lack> {
    let json = Read::of(p, pieces);
    let mut out: Vec<Lack> = Vec::new();
    for field in fields_of(p, pieces) {
        if matches!(field.entry, Entry::Stored(_)) {
            continue;
        }
        for reader in field.readers {
            if reader.without == Without::Printed
                || !reader.on.holds(p, pieces)
                || (json.present(reader.on, field.path) && !empty.contains(&field.path))
            {
                continue;
            }
            match out
                .iter_mut()
                .find(|l| l.feature == reader.feature && l.says == reader.says)
            {
                Some(l) => l.fields.push(field),
                None => out.push(Lack {
                    feature: reader.feature,
                    without: reader.without,
                    says: reader.says,
                    fields: vec![field],
                    port: None,
                }),
            }
        }
    }
    out.extend(port_sizes_lacking(p));
    // A sensor whose wires wait for its electrical piece is plugged only: no wire is drawn to it (doc 07 §5.14.5 rule
    // 3); one that has the piece is wired, though a pin more may wait.
    if pneumatic_kind(p, pieces) == Some(PneuKind::Sensor)
        && !(0..p.function_template.len()).any(|k| pieces.wired_piece(p, k))
        && p.cp_pattern.iter().any(|c| pieces.waits(p, c.idx))
    {
        out.push(Lack {
            feature: Feature::Placing,
            without: Without::Skipped,
            says: key!("part-says-sensor-plugged-only"),
            fields: Vec::new(),
            port: None,
        });
    }
    out
}

/// The size each port of `p` lacks that the word its part says of it needs (doc 11 §2.8 rule 27): the thread of a
/// thread, the diameter of a push-in, a stem or a barb. A port of no word lacks none.
fn port_sizes_lacking(p: &Part) -> Vec<Lack> {
    let ports = p.sections.fluid.iter().flat_map(|f| f.ports.iter());
    ports
        .filter_map(|port| {
            let what = port.connection.as_ref()?;
            let says = match what {
                PortConnection::InternalThread => key!("part-says-port-internal"),
                PortConnection::ExternalThread => key!("part-says-port-external"),
                PortConnection::PushIn => key!("part-says-port-push-in"),
                PortConnection::Stem => key!("part-says-port-stem"),
                PortConnection::Barb => key!("part-says-port-barb"),
                PortConnection::Unknown(_) => return None,
            };
            let end = crate::PortEnd::read(Some(port), false);
            if end.size().is_some() {
                return None;
            }
            Some(Lack {
                feature: Feature::Fluid,
                without: Without::Skipped,
                says,
                fields: field(&format!(
                    "sections.fluid.ports[].{}",
                    crate::port_size_member(what)?
                ))
                .into_iter()
                .collect(),
                port: Some(port.designation.as_str().to_owned()),
            })
        })
        .collect()
}

/// Whether part `p`, of the pieces `pieces`, has the declared field `field` and lacks its value, whatever reads it: what
/// Parts' Incomplete narrowed to one field looks for (the order list's toast: the order number). A clamp's field
/// is read of the clamps alone (§5.14.2).
pub fn lacks_field(p: &Part, pieces: &Pieces, field: &PartField) -> bool {
    let clamps = field.readers.iter().any(|r| r.on.reads_clamps());
    let on = if clamps { Has::Clamps } else { Has::Every };
    field.has.holds(p, pieces)
        && (!clamps || pieces.has_clamp(p))
        && !Read::of(p, pieces).present(on, field.path)
}

/// The fields part `p`, of the pieces `pieces`, lacks that `feature` reads: the gate a query, a rule or a command asks.
pub fn lacking(p: &Part, pieces: &Pieces, feature: Feature) -> Vec<&'static PartField> {
    lacks(p, pieces)
        .into_iter()
        .filter(|l| l.feature == feature)
        .flat_map(|l| l.fields)
        .collect()
}

/// A part's JSON form as its readers read it ([`present`]): whole, and as a reader of the clamps reads it (§5.14.2),
/// with only the pins that are clamps (no ports, no wires of a cable moulded on) and only the pieces that have some.
struct Read {
    /// The part whole.
    whole: Value,
    /// The part as a reader of its clamps sees it.
    clamps: Value,
}

impl Read {
    fn of(p: &Part, pieces: &Pieces) -> Read {
        let mut whole = serde_json::to_value(p).unwrap_or(Value::Null);
        // A shield has no cross-section (or colour of a core): leave shields out before checking what is present.
        if let Some(cores) = whole
            .pointer_mut("/sections/cable_cores")
            .and_then(Value::as_array_mut)
        {
            cores.retain(|c| !c.get("shield").and_then(Value::as_bool).unwrap_or(false));
        }
        let mut clamps = whole.clone();
        if let Some(pins) = clamps.get_mut("cp_pattern").and_then(Value::as_array_mut) {
            pins.retain(|c| {
                let idx = c
                    .get("idx")
                    .and_then(Value::as_u64)
                    .and_then(|i| u16::try_from(i).ok());
                let moulded = |i| (p.cp_pattern.iter()).any(|c| c.idx == i && crate::lead::moulded_pin(p, c));
                idx.is_none_or(|i| !pieces.is_port(p, i) && !moulded(i))
            });
        }
        if let Some(entries) = clamps.get_mut("function_template").and_then(Value::as_array_mut) {
            let mut k = 0;
            entries.retain(|_| {
                k += 1;
                pieces.clamped_piece(p, k - 1)
            });
        }
        Read { whole, clamps }
    }

    /// Whether the member at `path` has a value as a reader on `on` reads the part.
    fn present(&self, on: Has, path: &str) -> bool {
        present(
            if on.reads_clamps() {
                &self.clamps
            } else {
                &self.whole
            },
            path,
        )
    }
}

impl Has {
    /// Whether a reader of the parts it names reads their clamps alone: a pin that is a port takes no wire (§5.14.2).
    fn reads_clamps(self) -> bool {
        matches!(self, Has::Clamps | Has::Wired)
    }
}

/// What the ferrule choice ([`Feature::FerruleChoice`]) does where the workshop stock holds no part of `form` for the
/// sizes `sizes` ("1.5 mm², 2.5 mm²"): those ends are listed without a part (doc 13 §4.4).
pub fn no_stock_end(form: crate::EndForm, sizes: &str) -> Text {
    let sizes = ew_l10n::TextArg::Measured(sizes.to_owned());
    match form {
        crate::EndForm::Ferrule => text!("part-stock-no-ferrule", sizes),
        crate::EndForm::TwinFerrule => text!("part-stock-no-twin-ferrule", sizes),
        crate::EndForm::RingLug => text!("part-stock-no-ring-lug", sizes),
    }
}

/// What the match of a wire with the stock ([`Feature::StockMatch`]) does where no wire part of the workshop stock
/// matches the wires of `kinds` ("1.5 mm² BK, 2.5 mm² GNYE"): the lists name no part for them.
pub fn no_stock_wire(kinds: &str) -> Text {
    text!("part-stock-no-wire", ew_l10n::TextArg::Measured(kinds.to_owned()))
}

/// A part's missing datum that an outcome comes from (doc 07 §5.7): a finding or a refusal carries it, and the window
/// offers Edit part… for it, which opens Parts on the part at the field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PartLack {
    /// The part's copy in the project.
    pub copy: ew_ids::Id<Part>,
    /// The field it lacks first.
    pub field: &'static str,
}

impl PartLack {
    /// What part `p` (the project's copy `copy`) lacks first that `feature` reads; `None` where it lacks nothing. The
    /// part is read alone ([`Pieces::default`]): the features a check or a command asks it of are no pneumatic part's.
    pub fn of(copy: ew_ids::Id<Part>, p: &Part, feature: Feature) -> Option<PartLack> {
        let field = lacking(p, &Pieces::default(), feature).first()?.path;
        Some(PartLack { copy, field })
    }
}

/// How one feature stands for a part (Ready for, doc 07 §5.7).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Readiness {
    /// Nothing it reads is missing: the fields it reads that the part gives, in the sheet's order.
    Ready(Vec<&'static PartField>),
    /// What it lacks, one entry per reader's sentence.
    Lacks(Vec<Lack>),
    /// It reads fields of this kind of part, but none of this part: why, as the readers' [`Reader::on`].
    NotHere(Has),
}

/// A feature and how it stands for a part.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ready {
    /// The feature.
    pub feature: Feature,
    /// How it stands.
    pub state: Readiness,
}

impl Ready {
    /// Its line under the feature: what it reads that is given, why it does not apply, or each lack's sentence.
    pub fn lines(&self) -> Vec<Text> {
        match &self.state {
            Readiness::Ready(given) if given.is_empty() => vec![text!("part-ready-nothing")],
            Readiness::Ready(given) => {
                // Documents are listed as one thing ("documents"), not their subfields ("title and kind", "file hash").
                let mut documents = false;
                let items = given
                    .iter()
                    .filter_map(|f| {
                        if f.group == Group::Documents {
                            if documents {
                                return None;
                            }
                            documents = true;
                            return Some(TextArg::Text(word(key!("part-group-documents-in"))));
                        }
                        Some(TextArg::Text(word_in(f.word)))
                    })
                    .collect();
                vec![Text::checked_by_macro(
                    key!("part-ready-given"),
                    crate::text_english("part-ready-given").unwrap_or("?"),
                    Some(crate::catalogue),
                    vec![TextArg::List(ew_l10n::List::new(
                        items,
                        text!("part-fields-between"),
                        text!("part-fields-and"),
                    ))],
                )]
            }
            Readiness::Lacks(lacks) => lacks.iter().map(Lack::text).collect(),
            Readiness::NotHere(has) => vec![word(has.not_here())],
        }
    }
}

impl Has {
    /// The sentence that says a reader does not read this part: it is not of the parts the predicate names.
    pub fn not_here(self) -> &'static str {
        match self {
            Has::Every
            | Has::Kinds(_)
            | Has::StripAccessory
            | Has::Pneumatic(_)
            | Has::Barbed
            | Has::ThreadedFitting
            | Has::StemFitting
            | Has::StemlessFitting
            | Has::Electric
            | Has::Supply
            | Has::Gives
            | Has::NonBusCores => key!("part-not-here-kind"),
            Has::Mounted => key!("part-not-here-mounted"),
            Has::Brings => key!("part-not-here-brings"),
            Has::Placed => key!("part-not-here-placed"),
            Has::Stands | Has::Reaches | Has::Listed => key!("part-not-here-stands"),
            Has::Cutout => key!("part-not-here-cutout"),
            Has::Behind => key!("part-not-here-behind"),
            Has::Pinned => key!("part-not-here-pins"),
            // No pin named that takes a wire: a piece's pins not yet named, or ports alone (doc 07 §5.14.2).
            Has::Clamps => key!("part-not-here-named-clamps"),
            // No piece whose pins take wires: ports alone, a coil inside its valve, a mark.
            Has::Wired => key!("part-not-here-clamps"),
            Has::Landed => key!("part-not-here-moulded"),
            Has::Coloured => key!("part-not-here-coloured"),
            Has::Drawn => key!("part-not-here-drawn"),
            Has::Fluid => key!("part-not-here-fluid"),
            Has::Solenoids => key!("part-not-here-solenoids"),
            Has::Plc => key!("part-not-here-plc"),
            Has::Cylinder => key!("part-not-here-cylinder"),
            Has::DoubleActing => key!("part-not-here-double-acting"),
        }
    }
}

/// Every feature that reads a field part `p`, of the pieces `pieces`, has, in the order of the sheet, one entry each:
/// what it lacks, else what it reads that is given, else why it reads nothing of this part.
pub fn ready_for(p: &Part, pieces: &Pieces) -> Vec<Ready> {
    ready_for_with_empty(p, pieces, &[])
}

/// [`ready_for`], the fields at the paths `empty` lacking ([`lacks_with_empty`]).
pub fn ready_for_with_empty(p: &Part, pieces: &Pieces, empty: &[&str]) -> Vec<Ready> {
    let json = Read::of(p, pieces);
    let mut out: Vec<Ready> = Vec::new();
    for field in fields_of(p, pieces) {
        if matches!(field.entry, Entry::Stored(_)) {
            continue;
        }
        for reader in field.readers {
            let given = json.present(reader.on, field.path) && !empty.contains(&field.path);
            let at = match out.iter().position(|r| r.feature == reader.feature) {
                Some(i) => i,
                None => {
                    out.push(Ready {
                        feature: reader.feature,
                        state: Readiness::NotHere(reader.on),
                    });
                    out.len() - 1
                }
            };
            if !reader.on.holds(p, pieces) {
                continue;
            }
            let state = &mut out[at].state;
            if matches!(state, Readiness::NotHere(_)) {
                *state = Readiness::Ready(Vec::new());
            }
            if let Readiness::Ready(fields) = state
                && given
                && !fields.contains(&field)
            {
                fields.push(field);
            }
        }
    }
    // A part whose wires wait for their piece has no pin named that takes a wire yet: that, not that it does not
    // apply (doc 07 §5.14.2 rule 1).
    if p.cp_pattern.iter().any(|c| pieces.waits(p, c.idx)) {
        for r in &mut out {
            if r.state == Readiness::NotHere(Has::Wired) {
                r.state = Readiness::NotHere(Has::Clamps);
            }
        }
    }
    // A part whose cable is moulded on has pins that carry a wire, but none a person lands: that is why.
    if !Has::Landed.holds(p, pieces) {
        for r in &mut out {
            if matches!(r.state, Readiness::NotHere(Has::Clamps | Has::Wired)) {
                r.state = Readiness::NotHere(Has::Landed);
            }
        }
    }
    for lack in lacks_with_empty(p, pieces, empty) {
        if let Some(r) = out.iter_mut().find(|r| r.feature == lack.feature) {
            match &mut r.state {
                Readiness::Lacks(l) => l.push(lack),
                state => *state = Readiness::Lacks(vec![lack]),
            }
        }
    }
    out
}

/// Whether part `json` holds a value at `path` for a sheet to show (doc 07 §5.14 rule 7): [`present`], or, for a list
/// item's member, some item has it.
fn held_in(json: &Value, path: &str) -> bool {
    present(json, path)
        || path.split_once("[]").is_some_and(|(list, rest)| {
            let items = json.pointer(&format!("/{}", list.replace('.', "/")));
            items.and_then(Value::as_array).is_some_and(|a| {
                a.iter()
                    .any(|i| rest.strip_prefix('.').is_none_or(|member| present(i, member)))
            })
        })
}

/// Whether the member at `path` has a value in `json`: a list's item member in every item of a list that has items, a
/// list of values when it has one, a named technical value when the technical data has its key.
fn present(json: &Value, path: &str) -> bool {
    if let Some(key) = path.strip_prefix("tech_data.") {
        return json.get("tech_data").and_then(Value::as_array).is_some_and(|a| {
            a.iter()
                .any(|t| t.get("key").and_then(Value::as_str) == Some(key))
        });
    }
    fn at(v: &Value, members: &[&str]) -> bool {
        let Some((first, rest)) = members.split_first() else {
            return !v.is_null();
        };
        match first.strip_suffix("[]") {
            Some(list) => {
                let items = if list.is_empty() {
                    v.as_array()
                } else {
                    v.get(list).and_then(Value::as_array)
                };
                items.is_some_and(|a| !a.is_empty() && a.iter().all(|i| at(i, rest)))
            }
            None => v.get(*first).is_some_and(|v| at(v, rest)),
        }
    }
    // `a[][]` is the list `a`, each item a list: its segments `a[]` and `[]`.
    let mut segments: Vec<String> = Vec::new();
    for s in path.split('.') {
        let name = s.trim_end_matches("[]");
        match s.matches("[]").count() {
            0 => segments.push(name.to_owned()),
            n => {
                segments.push(format!("{name}[]"));
                segments.extend((1..n).map(|_| "[]".to_owned()));
            }
        }
    }
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    at(json, &segments)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part of kind `kind` read from its JSON form with the members `more`.
    fn part(kind: &str, more: Value) -> Part {
        let mut v = serde_json::json!({
            "kind": kind,
            "manufacturer": {"library": "00000000-0000-0000-0000-000000000001", "item": "00000000-0000-0000-0000-000000000002", "version_req": "*"},
            "part_number": "P-1",
        });
        if let (Some(o), Value::Object(m)) = (v.as_object_mut(), more) {
            o.extend(m);
        }
        serde_json::from_value(v).expect("a part")
    }

    /// Every kind whose accessories a list counts (`PartAccessories`: the parts a device holds, a carrier's, a cable's
    /// gland) has the rows of Goes with it, so that what a list counts can be entered for a part of one's own; a part a
    /// wire uses up and a tube, which no reader asks what it brings, have none. The match names every kind, so a new
    /// one is decided here.
    #[test]
    fn every_kind_whose_accessories_a_list_counts_can_name_them() {
        use PartKind as K;
        let kinds = [
            K::Device,
            K::Terminal,
            K::Cable,
            K::Wire,
            K::Ferrule,
            K::Marker,
            K::Duct,
            K::Rail,
            K::Busbar,
            K::EndBracket,
            K::Enclosure,
            K::MountingPlate,
            K::Tube,
            K::Accessory,
            K::Configured,
            K::Gland,
        ];
        for kind in kinds {
            let counted = match kind {
                // A device's part use, a cable's length, a carrier's length, a cable's gland.
                K::Device
                | K::Terminal
                | K::Cable
                | K::Duct
                | K::Rail
                | K::Busbar
                | K::EndBracket
                | K::Enclosure
                | K::MountingPlate
                | K::Accessory
                | K::Configured
                | K::Gland => true,
                K::Wire | K::Ferrule | K::Marker | K::Tube | K::Unknown(_) => false,
            };
            let word = serde_json::to_value(&kind).expect("a kind word");
            let p = part(word.as_str().expect("a word"), Value::Null);
            let rows: Vec<&str> = fields_of(&p, &Pieces::default())
                .into_iter()
                .filter(|f| f.path.starts_with("accessories[]."))
                .map(|f| f.path)
                .collect();
            assert_eq!(!rows.is_empty(), counted, "{word}: {rows:?}");
        }
    }

    /// A field a person meets names what reads it, and a field nothing reads is stored and names no reader: a member
    /// added to the declaration says where it is used or why it is not asked for.
    #[test]
    fn every_field_a_person_enters_names_a_reader() {
        for f in PART_FIELDS {
            let stored = matches!(f.entry, Entry::Stored(_));
            assert_eq!(f.readers.is_empty(), stored, "{}", f.path);
        }
    }

    /// The reference page Parts ▸ Fields (NFR-DOC-06): the declaration in English, group by group, written where
    /// `EW_REFERENCE_DIR` asks for the reference, for `cargo xtask docs-gen`'s `reference/part-fields.md`.
    // The variable only chooses whether the generated file is also written out.
    #[allow(clippy::disallowed_methods)]
    #[test]
    fn the_part_fields_reference() {
        let mut groups: Vec<Group> = PART_FIELDS.iter().map(|f| f.group).collect();
        groups.sort();
        groups.dedup();
        let entry = |e: Entry| match e {
            Entry::Field => "typed".to_owned(),
            Entry::Column(list) => format!("a column of {list}"),
            Entry::Form(form) => format!("{form:?}").to_lowercase(),
            Entry::Shown => "shown".to_owned(),
            Entry::Stored(why) => format!("not asked: {}", word(why).english()),
        };
        let groups: Vec<Value> = groups
            .into_iter()
            .map(|g| {
                let fields: Vec<Value> = PART_FIELDS
                    .iter()
                    .filter(|f| f.group == g)
                    .map(|f| {
                        let readers: Vec<Value> = f
                            .readers
                            .iter()
                            .map(|r| {
                                serde_json::json!({
                                    "feature": word(r.feature.word()).english(),
                                    "without": format!("{:?}", r.without).to_lowercase(),
                                    "says": sentence(r.says, TextArg::Text(word(f.word))).english(),
                                })
                            })
                            .collect();
                        serde_json::json!({
                            "path": f.path,
                            "word": word(f.word).english(),
                            "sheet_words": f.sheet_words.map(|k| word(k).english()),
                            "entry": entry(f.entry),
                            "above_zero": f.limit == Limit::AboveZero,
                            "readers": readers,
                        })
                    })
                    .collect();
                serde_json::json!({"group": word(g.word()).english(), "fields": fields})
            })
            .collect();
        let text = serde_json::to_string_pretty(&serde_json::json!({ "groups": groups })).expect("JSON");
        if let Some(dir) = std::env::var_os("EW_REFERENCE_DIR").map(std::path::PathBuf::from) {
            std::fs::create_dir_all(&dir).expect("the reference folder");
            std::fs::write(dir.join("part-fields.json"), &text).expect("part-fields.json");
        }
        assert!(text.contains("\"Mounting plate\""), "{text}");
    }

    /// A part that is not mounted takes no room in the cabinet: no size is asked of it, and its fields stay to be typed.
    #[test]
    fn a_part_that_is_not_mounted_lacks_no_size() {
        const SIZES: [&str; 3] = ["mech.width", "mech.height", "mech.depth"];
        let sizes = |mount: Option<&str>| {
            let p = part("device", serde_json::json!({"mech": {"mount_kind": mount}}));
            let lacks = lacks(&p, &Pieces::default());
            let lacks = |path: &&str| (lacks.iter().flat_map(|l| &l.fields)).any(|f| f.path == *path);
            let asked: Vec<&str> = SIZES.into_iter().filter(lacks).collect();
            let shown = fields_of(&p, &Pieces::default())
                .iter()
                .any(|f| f.path == "mech.width");
            (asked, shown)
        };
        assert_eq!(sizes(Some("ts35x7_5")), (SIZES.to_vec(), true));
        assert_eq!(
            sizes(None),
            (SIZES.to_vec(), true),
            "nobody has said how it mounts"
        );
        assert_eq!(sizes(Some("none")), (vec![], true));
        // A contact block takes no place of its own; the closed door has to clear it behind its operator.
        assert_eq!(sizes(Some("on_parent")), (vec!["mech.depth"], true));
    }

    #[test]
    fn a_cabinet_without_its_size_says_the_sentence_once_with_both_fields() {
        let cabinet = part(
            "enclosure",
            serde_json::json!({"sections": {"enclosure": {"depth": 300_000_000}}}),
        );
        let lacks = lacks(&cabinet, &Pieces::default());
        let cabinet: Vec<&Lack> = lacks.iter().filter(|l| l.feature == Feature::Cabinet).collect();
        assert_eq!(cabinet.len(), 1, "{lacks:?}");
        let paths: Vec<&str> = cabinet[0].fields.iter().map(|f| f.path).collect();
        assert_eq!(paths, ["sections.enclosure.width", "sections.enclosure.height"]);
        assert_eq!(
            cabinet[0].text().english(),
            "Without width and height, the outline, doors and walls of the cabinet have no size in the layout."
        );
    }

    #[test]
    fn a_rail_without_a_profile_lacks_it_for_the_rail_fit() {
        let rail = part("rail", serde_json::json!({}));
        let lacking: Vec<&str> = lacking(&rail, &Pieces::default(), Feature::RailFit)
            .iter()
            .map(|f| f.path)
            .collect();
        assert_eq!(lacking, ["sections.rail.profile"]);
        let given = part(
            "rail",
            serde_json::json!({"sections": {"rail": {"profile": "ts35x7_5"}}}),
        );
        assert!(lacking_is_empty(&given, Feature::RailFit));
    }

    /// The room kept free in front is what the closed door must clear of a part behind it; a part in the door's cut-out
    /// has no such field and is not warned about it (it was, and the form had no input for it).
    #[test]
    fn only_a_part_behind_the_door_keeps_room_in_front() {
        let front = |p: &Part| {
            fields_of(p, &Pieces::default())
                .iter()
                .any(|f| f.path == "mech.clearance.front")
        };
        let behind = part(
            "device",
            serde_json::json!({"mech": {"mount_kind": "ts35x7_5", "depth": 70_000_000}}),
        );
        assert!(front(&behind));
        let reach: Vec<&str> = lacking(&behind, &Pieces::default(), Feature::DoorReach)
            .iter()
            .map(|f| f.path)
            .collect();
        assert_eq!(reach, ["mech.clearance.front"]);
        let in_door = part(
            "device",
            serde_json::json!({"mech": {"mount_kind": "door_cutout", "depth": 70_000_000}}),
        );
        assert!(!front(&in_door));
        assert!(lacking_is_empty(&in_door, Feature::DoorReach));
    }

    /// A default a feature takes is a note, which marks no part as lacking; a size missing is a warning, as the layout
    /// stands the part as a stand-in marked "unknown size" (doc 07 §5.7).
    #[test]
    fn a_default_is_a_note_and_a_missing_height_a_warning() {
        let behind = part(
            "device",
            serde_json::json!({"mech": {"mount_kind": "ts35x7_5", "depth": 70_000_000, "width": 45_000_000}}),
        );
        let lacks = lacks(&behind, &Pieces::default());
        let of = |path: &str| -> Vec<&Lack> {
            lacks
                .iter()
                .filter(|l| l.fields.iter().any(|f| f.path == path))
                .collect()
        };
        let front = of("mech.clearance.front");
        assert!(
            !front.is_empty() && front.iter().all(|l| !l.is_warning()),
            "{front:?}"
        );
        let height = of("mech.height");
        assert!(height.iter().any(|l| l.is_warning()), "{height:?}");
    }

    fn lacking_is_empty(p: &Part, feature: Feature) -> bool {
        lacking(p, &Pieces::default(), feature).is_empty()
    }

    /// The order number is printed in the order list beside the maker's part number and is no lack (design 9c): a part
    /// without one lacks nothing for it. Its reader said the parts list's general sentence.
    #[test]
    fn the_order_number_says_what_it_is_for_and_is_no_lack() {
        let readers = field("order_number").map(|f| f.readers).unwrap_or_default();
        assert_eq!(
            readers.iter().map(|r| (r.without, r.says)).collect::<Vec<_>>(),
            [(Without::Printed, "part-says-order-number")]
        );
        let without = part("device", serde_json::json!({}));
        assert!(
            lacks(&without, &Pieces::default())
                .iter()
                .all(|l| l.fields.iter().all(|f| f.path != "order_number")),
            "{:?}",
            lacks(&without, &Pieces::default())
        );
    }

    #[test]
    fn a_ferrule_has_no_field_in_the_cabinet() {
        let ferrule = part("ferrule", serde_json::json!({}));
        let fields = fields_of(&ferrule, &Pieces::default());
        assert!(fields.iter().all(|f| f.group != Group::Cabinet), "{fields:?}");
        assert!(fields.iter().any(|f| f.group == Group::Ferrule));
    }

    #[test]
    fn a_list_member_is_present_when_every_item_has_it() {
        let json = serde_json::json!({"cp_pattern": [{"csa_min": "1"}, {}], "meta": {"sources": ["x"]}});
        assert!(!present(&json, "cp_pattern[].csa_min"));
        assert!(present(&json, "meta.sources[]"));
        assert!(
            !present(&json, "mech.holes[].x"),
            "an empty list lacks its members"
        );
        let outline = serde_json::json!({"mech": {"front_2d": [[{"x": 0, "y": 0}]]}});
        assert!(present(&outline, "mech.front_2d[][]"));
    }

    #[test]
    fn a_non_bus_cable_without_core_sizes_lacks_csa_ignoring_shields() {
        let cases = [
            (
                "no size",
                serde_json::json!({"sections": {"cable_cores": [{"core": "1"}, {"core": "2"}]}}),
                true,
            ),
            (
                "one core without",
                serde_json::json!({"sections": {"cable_cores": [{"core": "1", "csa": "1.5"}, {"core": "2"}]}}),
                true,
            ),
            (
                "shielded and sized",
                serde_json::json!({"sections": {"cable_cores": [{"core": "1", "csa": "1.5"}, {"core": "2", "csa": "1.5"}, {"core": "SH", "shield": true}]}}),
                false,
            ),
            (
                "bus cable",
                serde_json::json!({"sections": {"cable_cores": [{"core": "A"}, {"core": "B"}], "bus": {"cable_for": ["profibus_dp"]}}}),
                false,
            ),
            (
                "bus cable with a shield",
                serde_json::json!({"sections": {"cable_cores": [{"core": "A"}, {"core": "B"}, {"core": "SH", "shield": true}], "bus": {"cable_for": ["profibus_dp"]}}}),
                false,
            ),
        ];
        for (name, more, expects_lack) in cases {
            let p = part("cable", more);
            let lacked: Vec<&str> = lacking(&p, &Pieces::default(), Feature::CableCores)
                .into_iter()
                .map(|f| f.path)
                .collect();
            let has_csa = lacked.contains(&"sections.cable_cores[].csa");
            assert_eq!(has_csa, expects_lack, "{name}: {lacked:?}");
        }
    }

    /// Ready for's Part card names "documents" once rather than listing document subfields such as "title and kind" or
    /// "file hash and file format".
    #[test]
    fn part_card_readiness_names_documents_not_their_subfields() {
        let card_line = |more: Value| -> String {
            let p = part("terminal", more);
            let card = ready_for(&p, &Pieces::default())
                .into_iter()
                .find(|r| r.feature == Feature::PartCard)
                .expect("Part card row");
            card.lines()
                .into_iter()
                .map(|t| t.english())
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(card_line(serde_json::json!({})), "Nothing is missing.");
        let sha = format!("sha256:{}", "a".repeat(64));
        assert_eq!(
            card_line(serde_json::json!({
                "documents": [{"title": "Datasheet", "kind": "datasheet", "file": {"sha256": sha, "format": "pdf"}}]
            })),
            "Filled in: documents."
        );
        assert_eq!(
            card_line(serde_json::json!({
                "documents": [
                    {"title": "Datasheet", "kind": "datasheet", "file": {"sha256": sha, "format": "pdf"}},
                    {"title": "Manual", "url": "https://example.invalid/manual.pdf"}
                ]
            })),
            "Filled in: documents."
        );
        assert_eq!(
            card_line(serde_json::json!({
                "mech": {"mass": 12},
                "documents": [{"title": "Manual", "url": "https://example.invalid/manual.pdf"}]
            })),
            "Filled in: documents and mass."
        );
    }
}
