// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Parameter types shared by several commands.

use ew_ids::Id;
use ew_model::AnyKey;
use ew_schema::{AnyId, Connection, Endpoint, Function, Junction, Kind};
use ew_units::Pt2;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::CmdError;
use crate::proxy::{Pt2S, UuidS};
use crate::tx::TxBuilder;

/// An endpoint named in command parameters: a function CP, a junction, or a point on an existing
/// connection (which splits it and creates a junction there, doc 06 §3.5).
///
/// JSON: `{"cp": {"function": "…", "idx": 1}}`, `{"junction": {"junction": "…"}}`,
/// `{"on_connection": {"connection": "…", "at": [x, y]}}`.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum EndpointParam {
    /// Connection point `idx` of a function.
    Cp {
        /// The function.
        #[schemars(with = "UuidS")]
        function: Id<Function>,
        /// The CP index.
        idx: u16,
    },
    /// A junction.
    Junction {
        /// The junction.
        #[schemars(with = "UuidS")]
        junction: Id<Junction>,
    },
    /// A point on an existing connection's route.
    OnConnection {
        /// The connection to split.
        #[schemars(with = "UuidS")]
        connection: Id<Connection>,
        /// The point (on the route, if the connection has one).
        #[schemars(with = "Pt2S")]
        at: Pt2,
    },
}

impl EndpointParam {
    /// The record endpoint of a CP or junction parameter; `None` for a point on a connection.
    pub fn endpoint(&self) -> Option<Endpoint> {
        match self {
            EndpointParam::Cp { function, idx } => Some(Endpoint::Cp(*function, *idx)),
            EndpointParam::Junction { junction } => Some(Endpoint::Junction(*junction)),
            EndpointParam::OnConnection { .. } => None,
        }
    }

    /// Checks that the named function, junction or connection exists.
    pub fn check(&self, tx: &TxBuilder<'_>) -> Result<(), CmdError> {
        match self {
            EndpointParam::Cp { function, .. } => tx.require::<Function>(*function).map(|_| ()),
            EndpointParam::Junction { junction } => tx.require::<Junction>(*junction).map(|_| ()),
            EndpointParam::OnConnection { connection, .. } => {
                tx.require::<Connection>(*connection).map(|_| ())
            }
        }
    }
}

/// The record kinds a command may name generically (`edit.delete`, `fields.set`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KindName {
    /// `structure_node`.
    StructureNode,
    /// `section`.
    Section,
    /// `external_ref`.
    ExternalRef,
    /// `page`.
    Page,
    /// `device`.
    Device,
    /// `function`.
    Function,
    /// `representation`.
    Representation,
    /// `connection`.
    Connection,
    /// `junction`.
    Junction,
    /// `conductor`.
    Conductor,
    /// `potential_def`.
    PotentialDef,
    /// `bond`.
    Bond,
    /// `report_block`.
    ReportBlock,
    /// `revision`.
    Revision,
    /// `page_item`.
    PageItem,
    /// `structure_box`.
    StructureBox,
    /// `project`: the single project row; `fields.set` only, `edit.delete` refuses it.
    Project,
    /// `plc_config_project`.
    PlcConfigProject,
    /// `channel`.
    Channel,
    /// `device_link`.
    DeviceLink,
    /// `logical_net`.
    LogicalNet,
    /// `physical_net`.
    PhysicalNet,
    /// `medium`.
    Medium,
    /// `layout_space`: `edit.delete` only.
    LayoutSpace,
    /// `enclosure`: `edit.delete` only.
    Enclosure,
    /// `mounting_surface`: `edit.delete` only.
    MountingSurface,
    /// `carrier`: `edit.delete` only.
    Carrier,
    /// `placement`: `edit.delete` only.
    Placement,
    /// `surface_feature`, a hole by hand: `edit.delete` only.
    SurfaceFeature,
}

impl KindName {
    /// The record kind.
    pub fn kind(self) -> Kind {
        match self {
            KindName::StructureNode => Kind::StructureNode,
            KindName::Section => Kind::Section,
            KindName::ExternalRef => Kind::ExternalRef,
            KindName::Page => Kind::Page,
            KindName::Device => Kind::Device,
            KindName::Function => Kind::Function,
            KindName::Representation => Kind::Representation,
            KindName::Connection => Kind::Connection,
            KindName::Junction => Kind::Junction,
            KindName::Conductor => Kind::Conductor,
            KindName::PotentialDef => Kind::PotentialDef,
            KindName::Bond => Kind::Bond,
            KindName::ReportBlock => Kind::ReportBlock,
            KindName::Revision => Kind::Revision,
            KindName::PageItem => Kind::PageItem,
            KindName::StructureBox => Kind::StructureBox,
            KindName::Project => Kind::Project,
            KindName::PlcConfigProject => Kind::PlcConfigProject,
            KindName::Channel => Kind::Channel,
            KindName::DeviceLink => Kind::DeviceLink,
            KindName::LogicalNet => Kind::LogicalNet,
            KindName::PhysicalNet => Kind::PhysicalNet,
            KindName::Medium => Kind::Medium,
            KindName::LayoutSpace => Kind::LayoutSpace,
            KindName::Enclosure => Kind::Enclosure,
            KindName::MountingSurface => Kind::MountingSurface,
            KindName::Carrier => Kind::Carrier,
            KindName::Placement => Kind::Placement,
            KindName::SurfaceFeature => Kind::SurfaceFeature,
        }
    }
}

/// A record named by kind and ID.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TargetRef {
    /// The kind.
    pub kind: KindName,
    /// The ID.
    #[schemars(with = "UuidS")]
    pub id: AnyId,
}

impl TargetRef {
    /// The op-layer key.
    pub fn key(self) -> AnyKey {
        (self.kind.kind(), self.id)
    }
}

/// Serde default helper: `1`.
pub(crate) fn one() -> u32 {
    1
}

/// The CP indices `func` has on `device` by the rule `ew_derive::FunctionCps` derives (doc 03 §7): the sockets
/// `0 … n − 1` of a bus port whose interface a part of the device declares with `n` ports (doc 10 §2.7, when its FnDef
/// has a CP); else a template-origin function's from its part's pattern (`ew_schema::template_entry_of`,
/// `TemplateFn::function_cps`, which yields pattern entries only, so no filter follows); else, for a black box, the CP
/// pattern of the device's first part use that has one (the generic black-box FnDef defines no CPs, the card's part
/// does); else its FnDef copy's; then, for a terminal, the copies its listed levels add (`Terminal::level_copies`,
/// doc 08 §6.3). The one accessor the commands use (join, `plc.bind_channel`, the boxes that follow a corrected part),
/// so their CP checks agree with the CPs the pages draw; the join refuses a black box before it reads CPs, so only
/// `plc.bind_channel` reaches the black-box branch.
pub(crate) fn function_cp_indices(
    tx: &TxBuilder<'_>,
    func: &Function,
    device: &ew_schema::Device,
) -> std::collections::BTreeSet<u16> {
    function_cp_levels(tx, func, device)
        .into_iter()
        .map(|(i, _)| i)
        .collect()
}

/// [`function_cp_indices`] with the terminal level of each CP (the pattern entry's, else its FnDef CP's, as
/// `ew_derive::FunctionCps` takes it), in index order.
pub(crate) fn function_cp_levels(
    tx: &TxBuilder<'_>,
    func: &Function,
    device: &ew_schema::Device,
) -> Vec<(u16, Option<u8>)> {
    function_cp_sides(tx, func, device)
        .into_iter()
        .map(|(i, l, _)| (i, l))
        .collect()
}

/// [`function_cp_levels`] with the terminal side of each CP (the pattern entry's, else its FnDef CP's, as
/// `ew_derive::FunctionCps` takes it; a level copy has the side of the CP it copies), in index order.
pub(crate) fn function_cp_sides(
    tx: &TxBuilder<'_>,
    func: &Function,
    device: &ew_schema::Device,
) -> Vec<(u16, Option<u8>, Option<ew_schema::Side>)> {
    let mut cps = own_cps(tx, func, device);
    if let Some(t) = &device.aspects.terminal {
        let levels: Vec<(u16, Option<u8>)> = cps.iter().map(|(i, l, _)| (*i, *l)).collect();
        for (i, of, l) in t.level_copies(&levels) {
            let side = cps.iter().find(|c| c.0 == of).and_then(|c| c.2.clone());
            cps.push((i, Some(l), side));
        }
    }
    cps.sort_by_key(|(i, l, _)| (*i, *l));
    cps.dedup_by_key(|(i, _, _)| *i);
    cps
}

/// The CPs of [`function_cp_sides`] before the level copies.
fn own_cps(
    tx: &TxBuilder<'_>,
    func: &Function,
    device: &ew_schema::Device,
) -> Vec<(u16, Option<u8>, Option<ew_schema::Side>)> {
    use ew_schema::{FnDef, FunctionKind, LibCopy, Part, TemplateFn, template_entry_of_function};
    let def_copy = tx.get::<LibCopy<FnDef>>(func.def);
    let def_cps: Vec<(u16, Option<u8>, Option<ew_schema::Side>)> = def_copy
        .as_ref()
        .map(|c| {
            c.item
                .cps
                .iter()
                .map(|d| (d.idx, d.level, d.side.clone()))
                .collect()
        })
        .unwrap_or_default();
    let def: Vec<u16> = def_cps.iter().map(|(i, _, _)| *i).collect();
    // Each part use: its copy's ID, its added-part number and the copy.
    type Use = (Id<Part>, Option<u16>, std::sync::Arc<LibCopy<Part>>);
    let parts: Vec<Use> = device
        .parts
        .iter()
        .filter_map(|u| {
            tx.get::<LibCopy<Part>>(u.part.copy)
                .map(|c| (u.part.copy, u.added, c))
        })
        .collect();
    if let Some(port) = &func.bus_port
        && !def.is_empty()
        && let Some(n) = parts.iter().find_map(|(_, _, c)| {
            let bus = c.item.sections.bus.as_ref()?;
            bus.ports
                .iter()
                .find(|p| p.interface == port.interface && p.port_label == port.port_label)?
                .ports
                .filter(|n| *n > 0)
        })
    {
        let side = |i: u16| {
            let own = def_cps.iter().find(|c| c.0 == i).or_else(|| def_cps.first());
            own.and_then(|c| c.2.clone())
        };
        return (0..n).map(|i| (i, None, side(i))).collect();
    }
    let names_def = |t: &TemplateFn| {
        let copy: Id<FnDef> = ew_ids::v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid());
        copy == func.def
    };
    let template = template_entry_of_function(
        parts.iter().map(|(id, added, c)| (*id, *added, &c.item)),
        func.added,
        func.template_entry,
        names_def,
    );
    if let Some((_, part, n)) = template {
        let pattern: Vec<u16> = part.cp_pattern.iter().map(|c| c.idx).collect();
        let cps: Vec<(u16, Option<u8>, Option<ew_schema::Side>)> = part.function_template[n]
            .function_cps(&pattern, def_copy.as_ref().map(|c| &c.item))
            .into_iter()
            .map(|t| {
                let own = part.cp_pattern.iter().find(|c| c.idx == t.pattern);
                let of_def = t.def.and_then(|d| def_cps.iter().find(|(i, _, _)| *i == d));
                let level = own.and_then(|c| c.level).or(of_def.and_then(|(_, l, _)| *l));
                let side = own
                    .and_then(|c| c.side.clone())
                    .or_else(|| of_def.and_then(|(_, _, s)| s.clone()));
                (t.idx, level, side)
            })
            .collect();
        if !cps.is_empty() {
            return cps;
        }
    }
    if matches!(func.kind, FunctionKind::BlackBox) {
        // A box takes its pins from its own part-use group (the device's own parts, or its added part).
        let group = func
            .added
            .filter(|n| parts.iter().any(|(_, added, _)| *added == Some(*n)));
        if let Some((_, _, part)) = parts
            .iter()
            .find(|(_, added, p)| *added == group && !p.item.cp_pattern.is_empty())
        {
            return part
                .item
                .cp_pattern
                .iter()
                .map(|c| (c.idx, c.level, c.side.clone()))
                .collect();
        }
    }
    def_cps
}
