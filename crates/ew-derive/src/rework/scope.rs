// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the rework list compares, kind of record by kind of record (doc 13 §3.5, "What it compares"): a fitter trusts
//! the list, so each kind either gives a row, or is named on the list as not compared, or shows nowhere in the cabinet
//! or on the machine. A kind added to the format is undecided here until someone decides it, and the test that walks the
//! kinds fails until then.

use ew_l10n::Text;
use ew_schema::Kind;

use super::ReworkAction;

/// Work the list does not name, in the order its line says it ([`crate::text::rework_not_listed`]).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum NotListed {
    /// Where an end plate or a partition stands in its strip.
    StripParts,
    /// The side a door hinges on.
    Hinge,
    /// The earth bond of a rail or a plate.
    EarthBond,
    /// What has a length and no stored way (a cable, a tube, a wire that Route has not laid), in a duct that moved or went:
    /// no record says that it lies there (doc 13-rework-cabinet §3.5.9, rule 10).
    NoWay,
    /// A tube or a bus cable that stays on a device that is replaced: it comes off and goes back on, as a wire does,
    /// whose ends have their rows.
    Staying,
    /// A PLC address: no work in the cabinet.
    PlcAddress,
    /// The part of a wire or a tube that has one now and had none, in the size and colour it had: the thing in the
    /// cabinet is the same.
    PartNamed,
}

impl NotListed {
    /// Every exception, in the line's order.
    pub const ALL: [NotListed; 7] = [
        NotListed::StripParts,
        NotListed::Hinge,
        NotListed::EarthBond,
        NotListed::NoWay,
        NotListed::Staying,
        NotListed::PlcAddress,
        NotListed::PartNamed,
    ];

    /// Whether it is no work in the cabinet; else the drawings show it.
    pub fn is_no_work(self) -> bool {
        matches!(self, NotListed::PlcAddress | NotListed::PartNamed)
    }

    /// The exception in words.
    pub fn words(self) -> Text {
        match self {
            NotListed::StripParts => text!("rework-not-listed-strip-parts"),
            NotListed::Hinge => text!("rework-not-listed-hinge"),
            NotListed::EarthBond => text!("rework-not-listed-earth-bond"),
            NotListed::NoWay => text!("rework-not-listed-no-way"),
            NotListed::Staying => text!("rework-not-listed-staying"),
            NotListed::PlcAddress => text!("rework-not-listed-plc-address"),
            NotListed::PartNamed => text!("rework-not-listed-part-named"),
        }
    }
}

/// The decision on one kind of record. Without a row and without an exception a change of it shows nowhere in the
/// cabinet or on the machine but through a label or a marker, whose text is compared whatever changed it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ReworkScope {
    /// The actions a change of such a record gives a row of.
    pub rows: &'static [ReworkAction],
    /// What of it the list's line names as not compared.
    pub not_listed: &'static [NotListed],
}

/// The decision on `kind` (see the module documentation); `None` for one nobody has decided yet.
pub fn rework_scope(kind: Kind) -> Option<ReworkScope> {
    use NotListed as N;
    use ReworkAction as A;
    let (rows, not_listed): (&'static [A], &'static [N]) = match kind {
        // What a fitter takes in his hands.
        Kind::Device => (
            &[
                A::RemoveDevice,
                A::RemoveTerminal,
                A::RemoveCable,
                A::ReplaceDevice,
                A::ReplaceTerminal,
                A::ReplaceCable,
                A::MoveDevice,
                A::MoveTerminal,
                A::ChangeParts,
                A::CheckLength,
                A::Relabel,
                A::MountDevice,
                A::AddTerminal,
                A::AddCable,
                A::CheckSetting,
            ],
            &[N::StripParts],
        ),
        // A port's closure; a bus port's address and termination are settings.
        Kind::Function => (&[A::ChangeParts, A::CheckSetting], &[]),
        // A wire, a core, a bridge, a bus cable, a tube.
        Kind::Connection => (
            &[
                A::Pull,
                A::Reconnect,
                A::PullBus,
                A::PullTube,
                A::ChangeParts,
                A::ChangeCore,
                A::Replace,
                A::ReplaceTube,
                A::MoveEnd,
                A::RemakeEnd,
                A::CheckLength,
                A::Remark,
                A::Add,
                A::AddBus,
                A::AddTube,
                A::CheckSetting,
            ],
            &[N::Staying, N::PartNamed],
        ),
        // Which wires it makes of its connections; a tee's part.
        Kind::Junction => (&[A::RemakeEnd, A::MoveEnd], &[]),
        Kind::Conductor => (&[A::ChangeCore, A::Replace], &[]),
        Kind::Channel => (
            &[A::Unplug, A::MovePlug, A::CheckLength, A::PlugIn],
            &[N::PlcAddress],
        ),
        Kind::DeviceLink => (&[A::MoveDevice], &[]),
        // The part a device, a wire's end or a tube names, by what it prints.
        Kind::Part => (
            &[
                A::ReplaceDevice,
                A::Reconnect,
                A::ChangeParts,
                A::Replace,
                A::ReplaceTube,
                A::RemakeEnd,
            ],
            &[],
        ),
        // A maker's name: which maker a part is of is the part's.
        Kind::Manufacturer => (&[], &[]),
        // The values a wire or a tube takes from elsewhere.
        Kind::Project => (
            &[A::Replace, A::RemakeEnd, A::CheckLength, A::Remark, A::Relabel],
            &[],
        ),
        Kind::PotentialDef => (&[A::Replace], &[]),
        Kind::Medium | Kind::MediumDef => (&[A::ReplaceTube], &[]),
        Kind::CommittedRoute => (&[A::CheckLength, A::Replace], &[]),
        // Where a device belongs, and the numbers its page gives.
        Kind::StructureNode | Kind::Section | Kind::StructureBox | Kind::Representation => {
            (&[A::MoveDevice, A::Relabel], &[])
        }
        Kind::Page => (&[A::MoveDevice, A::Relabel, A::Remark], &[]),
        // The cabinet's build.
        Kind::Enclosure => (
            &[A::MakeHoles, A::MountDevice, A::RemoveDevice, A::ReplaceDevice],
            &[],
        ),
        Kind::MountingSurface => (
            &[A::MakeHoles, A::MountDevice, A::RemoveDevice, A::ReplaceDevice],
            &[N::Hinge, N::EarthBond],
        ),
        Kind::Carrier => (
            &[
                A::MakeHoles,
                A::Mount,
                A::MoveCarrier,
                A::TakeOut,
                A::ReplaceCarrier,
                A::CloseHole,
                A::CheckLength,
                A::Replace,
            ],
            &[N::EarthBond, N::NoWay],
        ),
        Kind::SurfaceFeature => (&[A::MakeHoles, A::CloseHole], &[]),
        Kind::Placement => (
            &[
                A::MakeHoles,
                A::Slide,
                A::MoveDevice,
                A::MountDevice,
                A::RemoveDevice,
                A::CloseHole,
            ],
            &[],
        ),
        // A cabinet's name.
        Kind::LayoutSpace => (&[], &[]),
        // Addresses of the control and its networks.
        Kind::PlcConfigProject | Kind::PlcProfile | Kind::LogicalNet | Kind::PhysicalNet => {
            (&[], &[N::PlcAddress])
        }
        // The drawing and its records: nothing of them is in the cabinet.
        Kind::ExternalRef
        | Kind::Bond
        | Kind::PageItem
        | Kind::ReportBlock
        | Kind::MacroInstance
        | Kind::Revision
        | Kind::Waiver
        | Kind::ImportLineage
        | Kind::ExchangeRecord
        | Kind::ForeignId
        | Kind::ImportRun
        | Kind::Conflict
        | Kind::Symbol
        | Kind::Fndef
        | Kind::Form
        | Kind::Macro => (&[], &[]),
        // Reserved: no project holds one yet.
        Kind::NetDef
        | Kind::PlaceholderGroup
        | Kind::RouteOverride
        | Kind::RoutingPath
        | Kind::Comment
        | Kind::Transmittal
        | Kind::MachineProfile
        | Kind::LabelProfile => (&[], &[]),
        _ => return None,
    };
    Some(ReworkScope { rows, not_listed })
}
