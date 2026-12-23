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
    /// A device moved on its plate, rail or door, or a terminal on its strip.
    Placed,
    /// The size and the place of an enclosure; another part of it is a row of its device.
    Enclosure,
    /// Mounting plates, rails, ducts and holes.
    Panel,
    /// A setting, an address or a termination switch.
    Setting,
    /// A new or removed device without a part: it has no label, and nothing says what to mount.
    WithoutPart,
}

impl NotListed {
    /// Every exception, in the line's order.
    pub const ALL: [NotListed; 5] = [
        NotListed::Placed,
        NotListed::Enclosure,
        NotListed::Panel,
        NotListed::Setting,
        NotListed::WithoutPart,
    ];

    /// The exception in words.
    pub fn words(self) -> Text {
        match self {
            NotListed::Placed => text!("rework-not-listed-placed"),
            NotListed::Enclosure => text!("rework-not-listed-enclosure"),
            NotListed::Panel => text!("rework-not-listed-panel"),
            NotListed::Setting => text!("rework-not-listed-setting"),
            NotListed::WithoutPart => text!("rework-not-listed-without-part"),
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
            ],
            &[N::Placed, N::Setting, N::WithoutPart],
        ),
        // A port's closure; a bus port's address and termination are settings.
        Kind::Function => (&[A::ChangeParts], &[N::Setting]),
        // A wire, a core, a bridge, a bus cable, a tube.
        Kind::Connection => (
            &[
                A::Pull,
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
            ],
            &[N::Setting],
        ),
        // Which wires it makes of its connections; a tee's part.
        Kind::Junction => (&[A::RemakeEnd, A::MoveEnd], &[]),
        Kind::Conductor => (&[A::ChangeCore, A::Replace], &[]),
        Kind::Channel => (&[A::Unplug, A::MovePlug, A::PlugIn], &[N::Setting]),
        Kind::DeviceLink => (&[A::MoveDevice], &[]),
        // The part a device, a wire's end or a tube names, by what it prints.
        Kind::Part => (
            &[
                A::ReplaceDevice,
                A::ChangeParts,
                A::Replace,
                A::ReplaceTube,
                A::RemakeEnd,
            ],
            &[],
        ),
        // A part of the same number from another maker is another part.
        Kind::Manufacturer => (&[A::ReplaceDevice], &[]),
        // The values a wire or a tube takes from elsewhere.
        Kind::Project => (
            &[A::Replace, A::RemakeEnd, A::CheckLength, A::Remark, A::Relabel],
            &[],
        ),
        Kind::PotentialDef => (&[A::Replace], &[]),
        Kind::Medium | Kind::MediumDef => (&[A::ReplaceTube], &[]),
        Kind::CommittedRoute => (&[A::CheckLength], &[]),
        // Where a device belongs, and the numbers its page gives.
        Kind::StructureNode | Kind::Section | Kind::StructureBox | Kind::Representation => {
            (&[A::MoveDevice, A::Relabel], &[])
        }
        Kind::Page => (&[A::MoveDevice, A::Relabel, A::Remark], &[]),
        // The cabinet's build.
        Kind::Enclosure => (&[], &[N::Enclosure]),
        Kind::LayoutSpace | Kind::MountingSurface | Kind::Carrier | Kind::SurfaceFeature => {
            (&[], &[N::Panel])
        }
        Kind::Placement => (&[], &[N::Placed, N::Panel]),
        // Addresses and settings of the control and its networks.
        Kind::PlcConfigProject | Kind::PlcProfile | Kind::LogicalNet | Kind::PhysicalNet => {
            (&[], &[N::Setting])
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
