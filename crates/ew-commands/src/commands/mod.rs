// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The v0 editor commands (doc 06 §3.1, within the v0 record set). Every command struct is its own
//! parameter struct, with serde, a JSON Schema and `deny_unknown_fields`.
//!
//! The commands are listed once, in the `commands!` invocation below; [`CommandRegistry::builtin`] holds every one by
//! name. The book's command table (`docs/book/src/reference/commands/index.md`) is generated from their schemas.
//!
//! Every command is undoable except `project.assets.purge`, a marker line whose file side
//! (deleting asset files nothing names) runs in the session (ADR-0008 amendment 1), and `revision.release`,
//! the release's stamp, which a released revision's immutability makes a barrier (FR-REV-009); every one is of exposure
//! class `Edit` except `project.checks.set`, `check.waive` and `check.unwaive`, which are `HumanOnly` (ADR-0008 amendment
//! 3: they decide a check outcome), `revision.set_author`, `revision.withdraw`, `revision.approve` and
//! `revision.release`, which are `HumanOnly` because they decide the four-eyes sign-off and the release history,
//! and `project.assets.purge`, which is `HumanOnly` because deleted files do not come back.
//! `external.apply` is of exposure class `Internal`: only the session's external-change apply submits it, from the
//! origin `external`, and it is not in [`outside`], the commands a caller outside the session may build.

pub(crate) mod added_part;
pub(crate) mod assembly;
mod assets;
pub(crate) mod assign;
pub(crate) mod box_follow;
mod box_reshape;
mod bus;
mod cable_apply;
pub(crate) mod cable_mark;
mod card_move;
mod checks;
pub mod common;
mod company;
pub(crate) mod connection;
mod device;
mod drafting;
mod drawing;
mod drive;
mod duty;
mod edit;
mod exchange;
mod external;
mod face_card;
mod fields;
pub(crate) mod fluid;
mod form_edit;
mod frames;
mod frames_adopt;
mod import;
pub(crate) mod items;
mod join;
mod join_level;
mod junction_order;
mod languages;
pub(crate) mod layout;
pub(crate) mod library;
pub(crate) mod library_update;
mod macro_insert;
mod merge;
pub(crate) mod move_keep;
mod move_places;
mod overview;
mod page;
mod page_copy;
mod part_delete;
mod part_edit;
mod part_keep;
mod parts;
mod paste;
mod placeholder;
mod plc;
mod plc_exchange;
mod port_ends;
mod renumber;
mod revision;
mod section_order;
pub(crate) mod sensor;
mod settings;
mod structure;
pub(crate) mod structure_box;
mod supply;
mod swap_sides;
mod symbol_function;
pub(crate) mod terminal;
mod terminal_parts;
mod typeface;
mod undrawn;
mod user_prop;
pub(crate) mod valve_terminal;
mod workshop;

pub use added_part::{HeldBy, Hold, holding};
pub use cable_mark::annotation_follows;
pub use connection::next_in_series;
pub use device::allowed_rep_types;
pub use drive::{drive_blocker, throttles_blocker};
pub use duty::{DUTY, duty_refusal, duty_value, takes_duty};
pub use edit::BULK_ABOVE;
pub use exchange::derive_pin_map;
pub use fields::{ASPECTS, SET_MANY_MAX_EDITS, SETTABLE};
pub use form_edit::{MAX_AXIS, MAX_FIRST, MIN_CELL, forked_copies};
pub use frames::FRAMES_MEMBER;
pub use import::{
    ApplyImport, MemberChange, ReimportClass, ReimportPlan, ReimportRow, lineage_keys, member_text,
    name_rows, plan_reimport,
};
pub use join::{JoinClass, JoinWay, slot_order, takes_no_function};
pub use library_update::{ChangeClass, CopyDiff, FieldChange, attached_to, classify_update};
pub use macro_insert::{binding_field_ok, coerce_value, instantiate};
#[cfg(debug_assertions)]
pub use merge::record_file_of;
pub use move_keep::left_worse;
pub use page_copy::{
    PAGE_COPY_KINDS, REPRODUCED, TextNames, designation_moves, names_tag, renamed, renamed_mltext, text_names,
};
pub use part_edit::{each_lib_ref, part_copy_named, part_copy_uses};
pub use paste::{PASTE_KINDS, PASTE_MAX_RECORDS, lost_work, named_copies, named_outside};
pub use plc::is_on_module;
pub use plc_exchange::{field_text, object_text};
pub use revision::LABEL_ORDER_RULE;
pub use settings::{FluidRefusal, SETTABLE_SETTINGS, check_fluid};
pub use supply::SETTABLE_SUPPLY;
pub use terminal::numbers_there;
pub use terminal_parts::no_room as parts_no_room;
pub use undrawn::{LeftUndrawn, left_undrawn};
pub use user_prop::user_prop_path;
pub use workshop::{SETTABLE_WORKSHOP, WORKSHOP_PREFIX};

use crate::registry::CommandRegistry;

/// Declares the built-in commands once. Every entry becomes a `pub use` here and one `register` call in
/// [`register_all`]; a command and a parameter type outside `internal` is also in [`outside`], the commands a caller
/// outside the session may build. `internal` holds the commands of exposure `Internal`, which only the session
/// submits.
macro_rules! commands {
    (
        commands { $($module:ident::$ty:ident),* $(,)? }
        internal { $($imodule:ident::$ity:ident),* $(,)? }
        parameters { $($pmodule:ident::{ $($pty:ident),* $(,)? }),* $(,)? }
    ) => {
        $(pub use $module::$ty;)*
        $(pub use $imodule::$ity;)*
        $($(pub use $pmodule::$pty;)*)*

        /// Registers every built-in command: the single list of commands.
        pub fn register_all(r: &mut CommandRegistry) {
            $(r.register::<$ty>();)*
            $(r.register::<$ity>();)*
        }

        /// The names of the commands the list declares `internal`, for the test that they are the ones of exposure
        /// `Internal`.
        #[cfg(test)]
        const INTERNAL: &[&str] = &[$(<$ity as crate::Command>::NAME),*];

        /// The commands a caller outside the session may build (every listed one but the `Internal` ones), their
        /// parameter types and the [`Command`](crate::Command) trait, whose `NAME` names one.
        pub mod outside {
            pub use crate::Command;
            $(pub use super::$ty;)*
            $($(pub use super::$pty;)*)*
        }
    };
}

commands! {
    commands {
    page::CreatePage,
    page::DeletePages,
    page::RenumberPages,
    page::ReorderPages,
    page::SetSurfaceView,
    page::SetPageGrid,
    // A copy of pages for a second installation
    page_copy::CopyPages,
    structure::CreateStructureNode,
    structure::MoveStructureNode,
    structure::MergeStructureNodes,
    structure::DeleteStructureNode,
    structure::CreateSection,
    section_order::ReorderSections,
    structure::CreateReportBlock,
    structure::CreateExternalRef,
    structure::MarkSupplyIn,
    device::CreateDevice,
    device::PlaceSymbol,
    device::MoveReps,
    device::MoveRepsToNewPage,
    card_move::MoveShares,
    device::TransformReps,
    device::SetAnchorPolicy,
    device::SetRepText,
    device::ResetRepTexts,
    device::PlaceBlackBox,
    device::PlaceBusSymbol,
    device::PlaceBusSymbols,
    connection::Connect,
    connection::RouteConnection,
    connection::DeleteConnections,
    connection::EditJunction,
    connection::PlaceIp,
    connection::ContinueIp,
    connection::DefinePotential,
    connection::CreateBond,
    connection::DrawToIp,
    connection::ArrangeIps,
    // The chain of bridges of Edit ▸ Bridge terminals
    connection::ConnectMany,
    // The plan of Route in one step
    drafting::ApplyLayout,
    terminal::AddTerminals,
    terminal::DesignateTerminals,
    terminal::CreateCable,
    terminal::DeleteCable,
    terminal::AddConductors,
    // The Cable form's Apply, one step
    cable_apply::ApplyCable,
    // The strip editor's insert and move
    terminal::InsertTerminals,
    terminal::MoveTerminals,
    // The wire to a card on the terminal's pin that faces it
    face_card::FaceCard,
    fields::SetFields,
    fields::SetManyFields,
    edit::DeleteSelection,
    renumber::RenumberDevices,
    renumber::RenumberWires,
    swap_sides::SwapTerminalSides,
    settings::SetProjectSettings,
    assembly::AttachChildren,
    assembly::AddValve,
    assembly::LinkDevices,
    // A valve terminal's free box redrawn as its positions
    assembly::DrawSlots,
    // Draw its valves in the terminal
    assembly::DrawValves,
    fluid::SetValveOccupancy,
    // Several positions of a valve terminal in one step, and its own count of positions
    valve_terminal::SetPositions,
    valve_terminal::SetCount,
    // A valve terminal drawn in parts over several fluid pages
    terminal_parts::DrawParts,
    fluid::ClosePort,
    fluid::EditMedium,
    fluid::DefineMedium,
    fluid::SetTube,
    fluid::SetLength,
    // An end that goes into another part's port (doc 11 §2.8)
    port_ends::ScrewIn,
    port_ends::TurnRound,
    // Cylinder sensors on their actuators (doc 11 §3.4)
    sensor::AddSensors,
    sensor::ConnectSensors,
    // A movement drawn above its valve in one step (doc 11 §7.1)
    drive::DriveValve,
    overview::GenerateOverview,
    plc::CreatePlcConfigProject,
    plc::BindChannel,
    plc::SetModulePart,
    plc::SetStart,
    plc::SetProfile,
    plc::FreezeAddresses,
    plc::Readdress,
    plc::ConvertManualToAuto,
    // The rack and slot editor (FR-PLC-028)
    plc::AddModule,
    plc::RemoveFromRack,
    plc::BindPins,
    plc::AddStation,
    plc::DrawStation,
    plc_exchange::RecordExchange,
    plc_exchange::ApplyExchange,
    plc_exchange::Unlock,
    plc_exchange::ApplyInstrumentList,
    bus::CreateLogicalNet,
    bus::CreatePhysicalNet,
    bus::SetBusCable,
    library::EmbedLibraryCopies,
    // What it is…: the function an imported element is (doc 14 §4.18)
    symbol_function::SetSymbolFunction,
    revision::CreateRevision,
    revision::SetRevisionAuthor,
    revision::WithdrawRevision,
    // The sign-off
    revision::ApproveRevision,
    // The release's stamp
    revision::ReleaseRevision,
    company::SetCompany,
    typeface::SetTypeface,
    checks::SetCheckSchemes,
    // Waiver recording
    checks::WaiveFinding,
    checks::FixAll,
    checks::UnwaiveFinding,
    // Conflict records
    merge::ResolveConflicts,
    assets::PurgeAssets,
    exchange::ExchangeSymbol,
    paste::PasteFragment,
    box_reshape::ReshapeBox,
    structure_box::CreateStructureBox,
    items::PlaceItem,
    items::PlaceMarker,
    parts::ImportParts,
    assign::AssignPart,
    // A part whose type is not known yet
    placeholder::AssignPlaceholder,
    library_update::UpdateLibraryCopies,
    macro_insert::InsertMacro,
    join::JoinDevice,
    part_edit::EditPartCopy,
    part_keep::KeepPart,
    part_delete::DeletePartCopy,
    // A frame or title block changed on the page
    form_edit::EditForm,
    // The columns and rows of a frame
    form_edit::SetFrameGrid,
    // A frame of a page's own, a title block of a frame's own
    form_edit::MakeFormOwn,
    // The frames of a template taken
    frames_adopt::AdoptFrames,
    workshop::SetWorkshopStock,
    // The fields of the project's own
    user_prop::DefineUserProp,
    user_prop::RenameUserProp,
    user_prop::RemoveUserProp,
    layout::CreateLayoutSpace,
    layout::DeleteLayoutSpace,
    layout::CreateEnclosure,
    layout::DeleteEnclosure,
    layout::AddCarrier,
    layout::EditCarrier,
    layout::DeleteCarrier,
    layout::PlaceDevice,
    layout::MovePlacement,
    layout::RemovePlacement,
    layout::LockPlacement,
    layout::MoveLayoutLabel,
    layout::ResetLayoutLabels,
    layout::PlaceAssembly,
    layout::AutoFill,
    layout::CreateEnclosureFromPart,
    layout::SetEnclosurePart,
    layout::EditLayoutSpace,
    layout::MoveLayoutSpace,
    layout::EditEnclosure,
    layout::AddSurface,
    layout::EditSurface,
    layout::AddFeature,
    layout::EditFeature,
    layout::HoleChoiceEdit,
    layout::PlaceGlands,
    // The things on a face moved and measured together
    layout::ShiftThings,
    layout::CentreThings,
    // Route on a panel page: the ways of a cabinet's wires
    layout::LayoutRoute,
    }
    internal {
    // An external change
    external::ApplyExternal,
    }
    parameters {
    assembly::{ChildSpec},
    assign::{AssignModeParam, OnRail, TakeOff},
    bus::{BusLineField, PlugParam},
    cable_apply::{CableApplied},
    card_move::{ShareTo},
    checks::{FixCommand},
    common::{EndpointParam, KindName, TargetRef},
    connection::{IpAtEnd, WiringChoice},
    device::{BusSymbolAt, ConnectHint, HintCp, MoveHint, PlaceTarget, PortsTarget},
    drafting::{JunctionPlace, MarkerPlace, PartMove},
    drive::{ExtendsParam, SpeedParam},
    exchange::{ExchangePin},
    fluid::{ClosureKindParam, ClosureParam, MediumParam, OccupancyParam, TubeField, ValveStateParam},
    form_edit::{FieldFromCell, GridAxis, PictureInCell},
    items::{
        AlignParam, AnchorParam, DashParam, FreeTextParam, GraphicParam, ImageParam, ItemKindParam, ShapeParam,
        StrokeParam,
    },
    layout::{CarrierKindParam, CarrierParamsParam, CarrierThen, FaceParam, FillOrder, PlaceMode, PlaceOnParam},
    library_update::{CpMapParam},
    merge::{ConflictChoice, Take},
    move_keep::{KeepAsIps},
    page::{LabelModeParam, LabelsParam, PageScope},
    page_copy::{NodeSwap, Rename},
    part_keep::{KeptCopy},
    paste::{Fragment, FragmentName, FragmentNode, StripGoesOn},
    plc::{StartDir, StationBox, StationModule},
    plc_exchange::{Resolution},
    renumber::{DeviceScope, NumberingScheme, RenumberOptions, WireScope},
    revision::{ApprovedPack, NewRevisionState, ReleasedArchive, RevisionPageNote},
    sensor::{SensorPlug},
    structure::{DeleteNodeMode},
    structure_box::{BoxStyleParam},
    terminal::{ConductorSpec, TerminalDesignation, TerminalSpec},
    terminal_parts::{PartAt},
    valve_terminal::{NewPartPage, PositionRow},
    }
}

#[cfg(test)]
mod tests {
    use crate::meta::Exposure;
    use crate::registry::CommandRegistry;

    /// The list's `internal` section, which keeps a command out of [`super::outside`], is exactly the commands of
    /// exposure `Internal`: a new `Internal` command listed among the others fails here.
    #[test]
    fn the_internal_section_holds_the_internal_commands() {
        let registry = CommandRegistry::builtin();
        let internal: Vec<&str> = registry
            .commands()
            .filter(|c| c.meta().exposure == Exposure::Internal)
            .map(|c| c.meta().name)
            .collect();
        let mut listed = super::INTERNAL.to_vec();
        listed.sort_unstable();
        assert_eq!(internal, listed);
    }
}
