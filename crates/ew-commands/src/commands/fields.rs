// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `fields.set` (`SetFields`): the property grid's command, also over a multi-selection (doc 06 §3.1, §3.7); and
//! `fields.set_many` (`SetManyFields`): one value per target set, the command of find and replace and
//! of "freeze" on several devices, one transaction of `fields.set` steps.

use std::collections::BTreeSet;

use ew_model::Entity;
use ew_schema::{
    AddrSpec, AddrValue, AnyId, BusMedium, BusSystem, Channel, ChannelState, Conductor, Connection, Device,
    DeviceLink, DeviceLinkKind, Endpoint, ExternalRef, FormDef, Function, FunctionKind, IpDirection, Kind,
    LibCopy, LogicalNet, Medium, NetAddress, OnOff, Page, PageItem, PageItemKind, PageType, PhysicalNet,
    PlcArea, PlcConfigProject, PlcSize, PortRole, PotentialDef, ReportBlock, Representation, Revision,
    Section, StructureBox, StructureNode,
};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::command::{Command, Outcome};
use crate::commands::common::KindName;
use crate::error::CmdError;
use crate::meta::{CommandMeta, Cost};
use crate::proxy::UuidS;
use crate::tx::TxBuilder;
use ew_l10n::{Text, TextArg};

/// The settable field paths per kind: dotted JSON member paths of the record's serde form (device aspects
/// are flattened, so `strip.label_mode` is the strip aspect's member). Identity, links that commands own
/// (`device`, `page`, `functions`, endpoints, `sequence`, `cable`, `strip`), positions and
/// `source_ref`/`extra` are not settable here; they have their own commands (`assembly.attach` sets
/// `parent` and `position`).
///
/// The device aspects `assembly`, `plc_station` and `plc_module` are set as a whole (a JSON object adds
/// or replaces the aspect, `null` removes it) or member by member once they exist.
/// Adding a `plc_module` (or changing the module's parts) instantiates its channels from the part data
/// (normaliser N1, `channel_instantiation`). An assembly configuration's `covers` names the assembly
/// device itself or its descendants only (doc 03 §7); any other device is rejected.
///
/// A page item's members are settable within its own variant only (`kind.free_text.text` on a
/// free text, refused at `/path` on a graphic), never `kind` as a whole or a wire marker's `connections` (a group is
/// changed by deleting and placing it); after the value is read back, the checks of `item.place`, `marker.place` and
/// `box.structure` apply (degenerate shapes, an unknown `bind`, an empty text without `bind`, the angles, fewer than
/// three outline vertices, a node of the wrong aspect, a missing external reference), refused at `/value`. An edit of
/// a wire marker writes a clean list: entries naming a connection that does not exist or is not on its page (a file
/// of an older build) are dropped.
///
/// A revision's members are settable while it is open; a released or withdrawn revision is immutable
/// (FR-REV-009) and refused at `/targets/<i>`. Its `state` is not settable (Open → Released is
/// `revision.release`), nor are its roles: `author` and `checker` are refused at `/path` from
/// every origin, because the author is set by `revision.set_author` and the checker by approval. A `page_notes`
/// value names existing pages, one note per page (EW-INV-019), and its notes take no member other than `page` and
/// `description`. A `label` runs EW-REL-004's prevent half as `revision.create` does for an open revision
/// (`CmdError::Prevented`): it is in the project's label format and follows every other revision's label.
///
/// An interruption point's `name`, `direction`, `sort` and `star_source` are settable on its function as
/// `kind.ip.<member>` (renaming an interruption point from the grid); on any other function they are refused
/// at `/path`. Its `external` keeps `ip.place`'s route. A star source is a source point and an external point takes no
/// star: judged on each point whose direction or star the call sets, after all of the call's changes (so a
/// `fields.set_many` that clears the star and sets the direction to target passes), a starred point with another
/// direction or a starred external point refuses the whole call, naming the first such point.
///
/// The project row (kind `project`, its one ID as the target) takes its master data (`master.description`, the project
/// description that title blocks and bound free texts print, FR-SYM-024; the long description, the document title, the
/// project reference, the drawing ID, the object ID, the manufacturing year, the created and edited dates) and its
/// `parties` as a whole, every one a title block prints, and its `control_voltage` (in V) and
/// `rated_consumption` (in A), another unit refused at `/value`, and the values of its fields of its own (`user_props`,
/// the list whole; a page's too), each of a key the project defines for that record's kind, once, refused at
/// `/value/<i>`; the other project members keep their own commands.
///
/// The PLC kinds: a channel's `designation`, `address`, `state`, `symbol`, `comment`,
/// `target`, `data_type`, `signal_range`, `mode` (a multi-function port's) and `safety` (its pair a channel, its test
/// pulse a CP); a module's `plc_module.safety`; a configuration project's `name` (unique, as
/// `plc.config_project.create` requires; its profile changes only through its own command), `symbols` (a template
/// of doc 10 §3.4's tokens, else refused at `/value` with the reason) and the owners `ownership.module_starts` and
/// `ownership.symbols` (`ecad`, `plc` or `shared`, doc 10 §2.2); a station's `plc_station.firmware` and a module's
/// `plc_module.type_ident`; a device link's `kind` (its devices are chosen by `device.link`). A field the PLC owns
/// since an import (a module's start, a station's firmware, a bus port's address) is refused until `plc.unlock`
/// lifts the protection (doc 10 §3.9). A
/// channel's `address` takes `auto`, `excluded`, `tbd` or an address text in the notation of the channel's
/// configuration project's profile (the shipped default profile while the module has no station), stored as a
/// `manual` address: `"I4.0"`; a text that does not parse is refused at `/value` with the profile's example
/// in the channel's own area (`type one such as I0.1`). The stored JSON form is accepted as well. A value of a newer format
/// (an unknown state, area, size or link kind) is refused at `/value`: an edit writes only what this build knows.
///
/// The bus model: a function's `bus_port` is set as a whole (a JSON object adds or replaces the
/// port, `null` removes it) or member by member once it exists (a member of a function without a port is refused
/// at `/path`); a logical net's `name`, `bus`, `master` and `rate`; a physical net's `name`, `medium` and
/// `order_hint`. Net names are unique per kind, as `bus.logical_net.create` and `bus.physical_net.create` require.
/// The nets a port names, a master's function and the functions of an `order_hint` must exist; a master is a CP. A
/// value of a newer format (a bus system, role, address form, termination or medium this build does not know) is
/// refused at `/value`.
///
/// A project medium's `name`, `p_nom` (bar, gauge), `discipline` (pneumatic, vacuum or hydraulic), `code`, `quality` and
/// `colour`, checked as `fluid.medium.edit` checks them; and `tube_part`, its default tube as a tube part the project holds
/// (`{"copy"}`; `null` for none), in place of the default tube it had.
pub const SETTABLE: &[(KindName, &[&str])] = &[
    (
        KindName::Device,
        &[
            "tag.letter",
            "tag.counter",
            "tag.frozen",
            "tag.scheme",
            "kind",
            "parts",
            "function_text",
            "process_tag",
            "tech_data",
            // What the device's parts bring with it: an accessory left off, or taken as another part.
            "accessory_choices",
            // A cable's chosen gland (doc 12 §3.9).
            "gland",
            // The part of the sensors mounted on an actuator, the Actuator table's cell (doc 11 §3.4).
            "sensor_part",
            // An actuator's duty, the Actuator table's and the Duty group's typed values (doc 11 §5.7).
            "duty.cycles",
            "duty.load",
            "duty.speed",
            // A pressure regulator's set pressure (doc 11 §2.5).
            "duty.set_pressure",
            "state",
            "structure",
            "structure.functional_assignment",
            "structure.function",
            "structure.installation_site",
            "structure.location",
            "structure.user_defined",
            "structure.type",
            "strip.label_mode",
            "strip.designation_scheme",
            "strip.accessories",
            "strip.tag_print",
            "strip.groups",
            "strip.field_side",
            "terminal.seq",
            "terminal.designation",
            "terminal.levels",
            "terminal.rail_bonded",
            "cable.length",
            "cable.core_id_mode",
            "cable.pre_assembled",
            "assembly",
            "assembly.configs",
            "assembly.bom_basis",
            "plc_station",
            "plc_station.config_project",
            "plc_station.role",
            "plc_station.order",
            "plc_station.firmware",
            "plc_module",
            "plc_module.slot",
            "plc_module.start",
            "plc_module.part_use",
            "plc_module.safety",
            "plc_module.type_ident",
        ],
    ),
    (
        KindName::Function,
        &[
            "cp_overrides",
            "kind.ip.name",
            "kind.ip.direction",
            "kind.ip.sort",
            "kind.ip.star_source",
            "bus_port",
            "bus_port.interface",
            "bus_port.port_label",
            "bus_port.bus",
            "bus_port.role",
            "bus_port.address",
            "bus_port.termination",
            "bus_port.logical_net",
            "bus_port.physical_net",
            "bus_port.mrp",
        ],
    ),
    (
        KindName::Page,
        &[
            "title",
            "description_override",
            "structure",
            "structure.functional_assignment",
            "structure.function",
            "structure.installation_site",
            "structure.location",
            "structure.document_kind",
            "structure.user_defined",
            "structure.type",
            "form",
            "scale",
            "grid",
            "kind",
            // The page's values of the fields of the project's own, the list whole (doc 09 §2.10).
            "user_props",
        ],
    ),
    (KindName::Representation, &["text_slots", "arrangement", "locked"]),
    (
        KindName::Connection,
        &[
            "kind",
            // The line kind of a fluid line (`kind.fluid.line_kind`), refused on another connection.
            "line_kind",
            // A fluid line's tube part override (`kind.fluid.tube.part`), manual length (`kind.fluid.length`) and the
            // fittings at its ends (`kind.fluid.fitting_a`, `fitting_b`), the tube table's cells; refused on another
            // connection.
            "tube_part",
            "tube_length",
            "fitting_a",
            "fitting_b",
            "number",
            "overrides.csa",
            "overrides.colour",
            "overrides.wire_part",
            "overrides.insulation",
            "overrides.function",
            "overrides.flags",
            "overrides.show_marker",
            "overrides.length",
            // A wire's end set by hand at the connection's endpoint a or b (doc 13 §4.5).
            "overrides.end_a",
            "overrides.end_b",
        ],
    ),
    // The part of a tee, a junction of fluid lines (doc 11 §2.8 rule 21); refused on another junction.
    (KindName::Junction, &["fitting"]),
    (KindName::Conductor, &["core", "colour", "csa", "shield", "pair"]),
    (
        KindName::PotentialDef,
        &["name", "ptype", "voltage", "env", "circuit_class", "props"],
    ),
    (
        KindName::StructureNode,
        &["code", "aliases", "description", "order"],
    ),
    (
        KindName::Section,
        &[
            "title",
            "divider",
            "folio_range",
            "structure",
            "structure.functional_assignment",
            "structure.function",
            "structure.installation_site",
            "structure.location",
            "structure.document_kind",
            "structure.user_defined",
            "structure.type",
        ],
    ),
    (
        KindName::Project,
        &[
            "master.description",
            "master.long_description",
            "master.document_title",
            "master.project_ref",
            "master.drawing_id",
            "master.object_id",
            "master.manufacturing_year",
            "master.created",
            "master.edited",
            "parties",
            "control_voltage",
            "rated_consumption",
            // The project's values of its fields of its own, the list whole (doc 09 §2.10).
            "user_props",
        ],
    ),
    (
        KindName::ReportBlock,
        &[
            "title",
            "first_folio",
            "sort",
            "group",
            "continuation",
            "empty",
            "manual",
            // The form its pages print on, one the project holds.
            "form",
            // An embedded block's rectangle: a legend moved or resized on its layout page.
            "embedded.rect",
            // What its pages print (doc 09 §3.8): its columns with their widths and headings, the line above and
            // the line under the table, and the rows the model does not hold.
            "columns",
            "caption",
            "legend",
            "added_rows",
        ],
    ),
    (KindName::ExternalRef, &["project", "device", "connection"]),
    (
        KindName::Revision,
        &["label", "date", "description", "page_notes"],
    ),
    (
        KindName::PageItem,
        &[
            "layer",
            "kind.graphic.shape",
            "kind.graphic.stroke",
            "kind.graphic.dash",
            "kind.graphic.fill",
            "kind.free_text.text",
            "kind.free_text.bind",
            "kind.free_text.at",
            "kind.free_text.angle",
            "kind.free_text.style",
            "kind.free_text.align",
            "kind.wire_marker.at",
            "kind.wire_marker.angle",
            "kind.wire_marker.tag_at",
        ],
    ),
    (
        KindName::StructureBox,
        &["outline", "style", "caption", "assigns", "external"],
    ),
    (
        KindName::Channel,
        &[
            "designation",
            "address",
            "state",
            "symbol",
            "comment",
            "target",
            "data_type",
            "signal_range",
            "mode",
            "safety",
        ],
    ),
    (
        KindName::PlcConfigProject,
        &["name", "symbols", "ownership.module_starts", "ownership.symbols"],
    ),
    (KindName::DeviceLink, &["kind"]),
    (KindName::LogicalNet, &["name", "bus", "master", "rate"]),
    (KindName::PhysicalNet, &["name", "medium", "order_hint"]),
    // A project medium, the Medium table's cells and the rows of the supply that gives it (doc 11 §7).
    (
        KindName::Medium,
        &[
            "name",
            "p_nom",
            "discipline",
            "code",
            "quality",
            "colour",
            // The default tube of its lines (`default_tube.part`), the Medium table's cell.
            "tube_part",
        ],
    ),
];

/// The aspect members of a device: a path below one of them needs the aspect to exist.
pub const ASPECTS: &[&str] = &[
    "strip",
    "terminal",
    "cable",
    "assembly",
    "plc_station",
    "plc_module",
];

/// `fields.set` (`SetFields`): sets one field on one or more records of one kind.
///
/// For each target in order: the record's serde JSON form gets `value` at `path` (a JSON `null` removes the
/// member, which resets it to its default); intermediate objects are created, except that a path below a
/// device aspect ([`ASPECTS`]) requires the aspect to exist; the JSON is read back into the record type
/// and put. Rejected with [`CmdError::InvalidParams`] at `/path`: a path not in [`SETTABLE`] for the kind;
/// at `/value`: a value the record type does not accept (the deserialisation error as message), and a
/// connection's `overrides.colour` or a conductor's `colour` with a code that is neither IEC 60757 nor a company
/// code of the project's colour profile (FR-CON-019, `marker.place`'s check and text). Targets
/// must exist and be distinct; there is at least one. Invariants and prevent rules apply at the end of the
/// transaction, so a swap of two terminal designations over two commands is not possible here, but one
/// `fields.set` that leaves a duplicate is caught later by prevent rules (ADR-0009). Outcome: none.
/// Coalesce typing in one cell with a key (FR-UI-009). A page whose kind moves away from `panel_layout` loses its
/// surface views in the same transaction (`fields.set_many` judges the page's final kind). Making an interruption point
/// a source makes the other sources of its name targets in the same transaction ([`swap_sources`], both commands).
///
/// `copies` (as `device.place`): library documents (`lib/` JSON form) that the value names
/// and the project lacks (a catalogue part chosen for a strip's bridge or accessory), embedded first, in the same
/// transaction, as `part.assign` embeds its closure: each is checked as `library.embed` checks it, at `/copies/i`; a
/// copy the project holds with the same hash is reused, one it holds with another hash (another version of the item)
/// is refused ("update from library first").
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetFields {
    /// The kind of every target.
    pub kind: KindName,
    /// The records.
    #[schemars(with = "Vec<UuidS>")]
    pub targets: Vec<AnyId>,
    /// The dotted field path.
    pub path: String,
    /// The new value in the field's JSON encoding; `null` resets it.
    pub value: Value,
    /// The library documents to embed first (`lib/` JSON form): what the value names that the project lacks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
}

impl SetFields {
    /// `fields.set` of `path` on `targets` of `kind` with `value`, a typed value this writes in the field's JSON
    /// encoding. An internal error when the value has no JSON form.
    pub fn of<T: Serialize>(
        kind: KindName,
        targets: Vec<AnyId>,
        path: impl Into<String>,
        value: &T,
    ) -> Result<SetFields, CmdError> {
        let value = serde_json::to_value(value).map_err(|e| CmdError::internal(e.to_string()))?;
        Ok(SetFields {
            kind,
            targets,
            path: path.into(),
            value,
            copies: Vec::new(),
        })
    }
}

impl Command for SetFields {
    const NAME: &'static str = "fields.set";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        crate::commands::assign::embed_closure(Self::NAME, tx, &self.copies)?;
        self.apply(tx, std::slice::from_ref(self))?;
        swap_sources(tx, std::slice::from_ref(self))?;
        refuse_bad_stars(tx, std::slice::from_ref(self))?;
        if self.kind == KindName::Page {
            drop_left_surface_views(tx, &self.targets)?;
        }
        follow_cable_marks(tx, std::slice::from_ref(self))?;
        cores_follow_parts(tx, std::slice::from_ref(self))?;
        let mut out = Outcome::default();
        if let Some(by_part) = restyles(std::slice::from_ref(self)) {
            out.notices = crate::commands::assign::restyled_wires(tx, by_part)?;
        }
        Ok(out)
    }
}

/// Whether the edit sets a device's parts (its part uses, or the part of one).
fn sets_parts(e: &SetFields) -> bool {
    e.kind == KindName::Device
        && (e.path == "parts" || (e.path.starts_with("parts[") && e.path.ends_with("].part")))
}

/// Whether `edits` can restyle wires, and if so whether by a part (else by a technical value): a device's parts or its
/// own technical data set, whose rating sizes the wires it protects (doc 08 §4.2).
fn restyles(edits: &[SetFields]) -> Option<bool> {
    if edits.iter().any(sets_parts) {
        return Some(true);
    }
    edits
        .iter()
        .any(|e| e.kind == KindName::Device && e.path.starts_with("tech_data"))
        .then_some(false)
}

/// A page of `targets` whose kind this command moves away from `panel_layout` (judged on the
/// page's kind at the end of the command against the base) loses its surface views in the same transaction, so the
/// preview lists them and one undo restores them. A page without a view, or one that ends as a panel layout, keeps
/// everything.
fn drop_left_surface_views(tx: &mut TxBuilder<'_>, targets: &[AnyId]) -> Result<(), CmdError> {
    let mut views = Vec::new();
    for t in targets {
        let page: ew_ids::Id<Page> = t.cast();
        let was_layout = tx
            .base_row(&(Kind::Page, *t))
            .and_then(|r| r.get::<Page>().map(|p| p.kind == PageType::PanelLayout))
            .unwrap_or(false);
        let is_layout = tx
            .get::<Page>(page)
            .is_some_and(|p| p.kind == PageType::PanelLayout);
        if !was_layout || is_layout {
            continue;
        }
        for id in tx.page_items_on_page(page) {
            if tx
                .get::<PageItem>(id)
                .is_some_and(|i| matches!(i.kind, PageItemKind::SurfaceView(_)))
            {
                views.push((Kind::PageItem, id.cast()));
            }
        }
    }
    tx.delete_many(&views)
}

impl SetFields {
    /// The edit of [`SetFields`] on `tx`, with `fields.set`'s pointers (`fields.set_many` prefixes them); `step` the
    /// edits of the one step it is of.
    fn apply(&self, tx: &mut TxBuilder<'_>, step: &[SetFields]) -> Result<(), CmdError> {
        self.check_params(tx)?;
        let (path, value) = (self.path.as_str(), &self.value);
        for t in &self.targets {
            if !self.follows_actuator(tx, *t, step)? {
                self.set_target(tx, *t, path, value)?;
            }
        }
        if self.kind == KindName::Device && (path == "assembly" || path.starts_with("assembly.")) {
            for t in &self.targets {
                refuse_foreign_covers(tx, t.cast())?;
            }
        }
        if matches!(
            self.kind,
            KindName::Device | KindName::Function | KindName::Channel
        ) {
            crate::commands::plc_exchange::refuse_owned_edits(tx)?;
        }
        Ok(())
    }

    /// Whether the target is a mounted sensor that a structure edit leaves out, because the step sets the same field on
    /// its actuator, which carries it (doc 11 §3.4 rule 14); refused in words where the step does not, since the sensor
    /// stands where its actuator stands and holds no structure of its own.
    fn follows_actuator(&self, tx: &TxBuilder<'_>, t: AnyId, step: &[SetFields]) -> Result<bool, CmdError> {
        let of_device = |e: &SetFields| e.kind == KindName::Device && e.path == self.path;
        let Some(aspect) = (self.path.strip_prefix("structure")).filter(|_| of_device(self)) else {
            return Ok(false);
        };
        let Some(actuator) = crate::commands::sensor::mounted_on(tx, t.cast()) else {
            return Ok(false);
        };
        if step
            .iter()
            .any(|e| of_device(e) && e.targets.contains(&actuator.cast()))
        {
            return Ok(true);
        }
        let aspect = match aspect.trim_start_matches('.') {
            "functional_assignment" => text!("refusal-words-aspect-functional-assignment"),
            "function" => text!("refusal-words-aspect-function"),
            "installation_site" => text!("refusal-words-aspect-site"),
            "location" => text!("refusal-words-aspect-location"),
            "type" => text!("refusal-words-aspect-type"),
            _ => text!("refusal-words-aspect-any"),
        };
        tx.reject(text!(
            "refusal-sensor-structure",
            crate::words::device(tx, t.cast()),
            crate::words::device(tx, actuator),
            aspect
        ))
    }

    /// The parameters before any edit: at least one target and each once, a path the kind can set (a revision's
    /// author and checker never), and no target that is a closed revision.
    fn check_params(&self, tx: &TxBuilder<'_>) -> Result<(), CmdError> {
        if self.targets.is_empty() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/targets",
                text!("refusal-params-no-target"),
            ));
        }
        let mut seen = BTreeSet::new();
        for (i, t) in self.targets.iter().enumerate() {
            if !seen.insert(*t) {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    format!("/targets/{i}"),
                    text!("refusal-params-target-twice"),
                ));
            }
        }
        if self.kind == KindName::Revision && matches!(self.path.as_str(), "author" | "checker") {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/path",
                text!("refusal-fields-revision-party", self.path.to_string()),
            ));
        }
        let allowed = SETTABLE
            .iter()
            .find(|(k, _)| *k == self.kind)
            .map_or(&[][..], |(_, paths)| *paths);
        if !allowed.contains(&self.path.as_str()) {
            // The kind by its name and the settable fields by their labels, as the window words them.
            let kind = self.kind.kind();
            let message = if allowed.is_empty() {
                text!(
                    "refusal-fields-not-settable-kind",
                    self.path.clone(),
                    ew_derive::text::record(kind)
                )
            } else {
                let fields = allowed
                    .iter()
                    .map(|p| text!("refusal-words-field", kind.to_string(), *p).into())
                    .collect();
                text!(
                    "refusal-fields-not-settable",
                    self.path.clone(),
                    ew_derive::text::record(kind),
                    ew_l10n::TextArg::List(ew_l10n::List::new(
                        fields,
                        text!("refusal-join-comma"),
                        text!("refusal-join-and"),
                    ))
                )
            };
            return Err(CmdError::invalid_params(Self::NAME, "/path", message));
        }
        if self.kind == KindName::Revision {
            for (i, t) in self.targets.iter().enumerate() {
                crate::commands::revision::refuse_closed_revision(
                    tx,
                    Self::NAME,
                    &format!("/targets/{i}"),
                    t.cast(),
                )?;
            }
        }
        Ok(())
    }

    /// The field set on one target of the kind, with the checks of what it may become.
    fn set_target(
        &self,
        tx: &mut TxBuilder<'_>,
        t: AnyId,
        path: &str,
        value: &Value,
    ) -> Result<(), CmdError> {
        match self.kind {
            KindName::Device if path == "sensor_part" => {
                crate::commands::sensor::set_sensor_part(tx, t.cast(), value)?;
            }
            KindName::Device if let Some(member) = path.strip_prefix("duty.") => {
                crate::commands::duty::set_duty(tx, t, member, value)?;
            }
            KindName::Device => {
                // A terminal is named by its strip and its number (doc 08 §6.11); clearing an older project's tag is
                // no name.
                if path == "tag.frozen"
                    && !value.is_null()
                    && tx.require::<Device>(t.cast())?.aspects.terminal.is_some()
                {
                    return tx.reject(text!("refusal-terminal-named-by-strip"));
                }
                set_one::<Device>(tx, t, path, value)?;
                if path == "structure" || path.starts_with("structure.") {
                    let d = tx.require::<Device>(t.cast())?;
                    check_structure_fields(tx, &d.structure)?;
                }
            }
            KindName::Function => set_function(tx, t, path, value)?,
            KindName::Page => {
                let grid = tx.require::<Page>(t.cast())?.grid;
                set_one::<Page>(tx, t, path, value)?;
                if path == "structure" || path.starts_with("structure.") {
                    let p = tx.require::<Page>(t.cast())?;
                    check_structure_fields(tx, &p.structure)?;
                }
                if path == "scale" {
                    refuse_bad_scale(tx, t)?;
                }
                if path == "grid" {
                    refuse_grid_under_items(tx, t, grid)?;
                }
                if path == "user_props" {
                    let values = tx.require::<Page>(t.cast())?.user_props.clone();
                    refuse_bad_user_props(tx, &values, &ew_schema::UserPropScope::Page)?;
                }
            }
            KindName::Representation => set_one::<Representation>(tx, t, path, value)?,
            KindName::Connection if path == "line_kind" => set_line_kind(tx, t.cast(), value)?,
            KindName::Connection
                if matches!(path, "tube_part" | "tube_length" | "fitting_a" | "fitting_b") =>
            {
                set_tube_cell(tx, t.cast(), path, value)?;
            }
            KindName::Connection if path == "number" => set_wire_number(tx, t.cast(), value)?,
            KindName::Connection => {
                // An end with nothing set by hand is no end set by hand: `{}` clears it (Reset of its last member).
                let cleared = matches!(path, "overrides.end_a" | "overrides.end_b")
                    && value.as_object().is_some_and(|o| {
                        o.iter()
                            .all(|(k, v)| v.is_null() || (k == "marker" && v == &serde_json::json!({})))
                    });
                set_one::<Connection>(tx, t, path, if cleared { &Value::Null } else { value })?;
                if path == "overrides.colour" {
                    refuse_unknown_colour(tx, t.cast())?;
                }
                if matches!(path, "overrides.end_a" | "overrides.end_b") {
                    refuse_end_part_not_held(tx, t.cast())?;
                }
            }
            KindName::Conductor => {
                set_one::<Conductor>(tx, t, path, value)?;
                if path == "colour" {
                    refuse_unknown_conductor_colour(tx, t.cast())?;
                }
            }
            KindName::PotentialDef => set_one::<PotentialDef>(tx, t, path, value)?,
            KindName::StructureNode => {
                set_one::<StructureNode>(tx, t, path, value)?;
                if path == "code" {
                    let n = tx.require::<StructureNode>(t.cast())?;
                    let clash = tx.iter::<StructureNode>().iter().any(|o| {
                        o.id != n.id && o.aspect == n.aspect && o.parent == n.parent && o.code == n.code
                    });
                    if clash {
                        return tx.reject(text!("refusal-structure-code-used", n.code.as_str()));
                    }
                }
            }
            KindName::Section => {
                set_one::<Section>(tx, t, path, value)?;
                if path == "structure" || path.starts_with("structure.") {
                    let s = tx.require::<Section>(t.cast())?;
                    check_structure_fields(tx, &s.structure)?;
                }
                // A divider onto a folio a page or a page-oriented report block of the
                // section holds is refused, as `page.create` and `report_block.create` keep the divider's free.
                if path == "divider" || path == "folio_range" {
                    refuse_held_divider(tx, t.cast())?;
                }
                // A range is refused as `section.create` refuses it, and where it leaves a page of the section outside.
                if path == "folio_range" {
                    let s = tx.require::<Section>(t.cast())?;
                    crate::commands::structure::refuse_section_range(
                        tx,
                        Some(s.id),
                        s.number,
                        s.folio_range,
                    )?;
                }
            }
            KindName::ReportBlock => set_report_block(tx, t, path, value)?,
            KindName::ExternalRef => set_one::<ExternalRef>(tx, t, path, value)?,
            KindName::Revision => {
                if path == "page_notes" {
                    crate::commands::revision::refuse_open_page_notes(Self::NAME, value)?;
                }
                if path == "label" {
                    crate::commands::revision::refuse_label_edit_out_of_order(tx, t.cast(), value)?;
                }
                set_one::<Revision>(tx, t, path, value)?;
                if path == "page_notes" {
                    let notes = tx.require::<Revision>(t.cast())?.page_notes.clone();
                    crate::commands::revision::check_page_notes(tx, Self::NAME, "/value", &notes)?;
                }
            }
            KindName::PageItem => set_page_item(tx, t, path, value)?,
            KindName::StructureBox => {
                set_one::<StructureBox>(tx, t, path, value)?;
                let b = tx.require::<StructureBox>(t.cast())?;
                crate::commands::structure_box::check_box(tx, Self::NAME, "", &b).map_err(|e| match e {
                    CmdError::InvalidParams { text, .. } => {
                        CmdError::invalid_params(Self::NAME, "/value", *text)
                    }
                    other => other,
                })?;
            }
            KindName::Project => set_project_member(tx, t, path, value)?,
            KindName::Channel => {
                let value = if path == "address" {
                    channel_address_value(tx, t.cast(), value)?
                } else {
                    value.clone()
                };
                set_one::<Channel>(tx, t, path, &value)?;
                refuse_unknown_channel_member(tx, t.cast())?;
            }
            KindName::PlcConfigProject => {
                set_one::<PlcConfigProject>(tx, t, path, value)?;
                refuse_duplicate_config_name(tx, t.cast())?;
                refuse_bad_symbol_template(tx, t.cast())?;
                refuse_unknown_owner(tx, t.cast())?;
            }
            KindName::DeviceLink => {
                set_one::<DeviceLink>(tx, t, path, value)?;
                let l = tx.require::<DeviceLink>(t.cast())?;
                if let DeviceLinkKind::Unknown(v) = &l.kind {
                    return Err(CmdError::invalid_params(
                        Self::NAME,
                        "/value",
                        text!("refusal-fields-link-kind-unknown", v.to_string()),
                    ));
                }
                crate::commands::sensor::check_link_position(tx, &l)?;
            }
            KindName::LogicalNet => {
                set_one::<LogicalNet>(tx, t, path, value)?;
                check_logical_net(tx, t.cast())?;
            }
            KindName::PhysicalNet => {
                set_one::<PhysicalNet>(tx, t, path, value)?;
                check_physical_net(tx, t.cast())?;
            }
            KindName::Medium if path == "tube_part" => {
                let part = tube_cell_part(tx, value)?;
                let tube = ew_schema::TubeSpec {
                    part,
                    ..Default::default()
                };
                super::fluid::check_tube(tx, &tube)?;
                tx.update::<Medium>(t.cast(), |m| m.default_tube = tube)?;
            }
            KindName::Medium => {
                set_one::<Medium>(tx, t, path, value)?;
                let medium = tx.require::<Medium>(t.cast())?;
                crate::commands::fluid::check_medium(tx, &medium.name, &medium.discipline)?;
            }
            KindName::Junction => {
                let fitting = tube_cell_part(tx, value)?;
                let fluid = (tx
                    .connections_at(ew_model::EndpointKey::Junction(t.cast()))
                    .into_iter())
                .any(|c| {
                    tx.get::<Connection>(c)
                        .is_some_and(|c| matches!(c.kind, ew_schema::ConnectionKind::Fluid(_)))
                });
                if !fluid {
                    return tx.reject(text!("refusal-fields-not-tee"));
                }
                tx.update::<ew_schema::Junction>(t.cast(), |j| j.fitting = fitting)?;
            }
            // Bonds and the layout kinds have no settable fields: rejected above.
            KindName::Bond
            | KindName::LayoutSpace
            | KindName::Enclosure
            | KindName::MountingSurface
            | KindName::Carrier
            | KindName::Placement
            | KindName::SurfaceFeature => {
                return Err(CmdError::internal("fields.set: kind without settable fields"));
            }
        }
        Ok(())
    }
}

/// Validates `StructureAssignment` edits in `fields.set` at `/value`.
fn check_structure_fields(tx: &TxBuilder<'_>, a: &ew_schema::StructureAssignment) -> Result<(), CmdError> {
    crate::commands::structure_box::check_structure_assignment(tx, SetFields::NAME, "", a).map_err(
        |e| match e {
            CmdError::InvalidParams { text, .. } => {
                CmdError::invalid_params(SetFields::NAME, "/value", *text)
            }
            other => other,
        },
    )
}

/// The field set on a function: an interruption point's and a bus port's members only on such a function, a bus port
/// checked against its part, an address in its form, and a known direction.
fn set_function(tx: &mut TxBuilder<'_>, t: AnyId, path: &str, value: &Value) -> Result<(), CmdError> {
    refuse_not_ip(tx, t, path)?;
    refuse_no_port(tx, t, path)?;
    set_one::<Function>(tx, t, path, value)?;
    if path == "bus_port" || path.starts_with("bus_port.") {
        check_port(tx, t.cast())?;
    }
    if path == "bus_port.address" {
        check_address_form(tx, t.cast())?;
    }
    if path == "kind.ip.direction" {
        refuse_unknown_direction(tx, t)?;
    }
    Ok(())
}

/// The field set on a report block, refused as `report_block.create` refuses it.
fn set_report_block(tx: &mut TxBuilder<'_>, t: AnyId, path: &str, value: &Value) -> Result<(), CmdError> {
    set_one::<ReportBlock>(tx, t, path, value)?;
    // A legend list's pages are numbered after its layout page: it holds no first folio (doc 09 §2.2).
    if path == "first_folio" {
        let b = tx.require::<ReportBlock>(t.cast())?;
        if b.layout_page.is_some() && b.first_folio.is_some() {
            return tx.reject(text!("refusal-report-block-legend-folio"));
        }
    }
    // A block's form is one the project holds, as `report_block.create` asks.
    if path == "form" {
        let form = tx.require::<ReportBlock>(t.cast())?.form;
        tx.require::<LibCopy<FormDef>>(form)?;
    }
    // A first folio or a continuation whose generated pages a page of the section
    // already holds is refused, as `report_block.create` refuses it.
    if path == "first_folio" || path == "continuation" {
        let b = tx.require::<ReportBlock>(t.cast())?;
        if let (None, Some(first)) = (&b.embedded, b.first_folio) {
            let held =
                crate::commands::structure::held_folio(tx, b.section, first, &b.continuation, Some(b.id));
            if let Some(held) = held {
                return tx.reject(text!("refusal-page-create-exists", held));
            }
        }
    }
    Ok(())
}

/// The field set on a page item, refused as `item.place` refuses what it would become, its marker cleaned.
fn set_page_item(tx: &mut TxBuilder<'_>, t: AnyId, path: &str, value: &Value) -> Result<(), CmdError> {
    refuse_other_variant(tx, t, path)?;
    set_one::<PageItem>(tx, t, path, value)?;
    let mut item = (*tx.require::<PageItem>(t.cast())?).clone();
    if let Some(p) = crate::commands::items::item_problem(&item) {
        return Err(CmdError::invalid_params(SetFields::NAME, "/value", p));
    }
    // A symbol's name the symbol cannot print, refused as `item.place` refuses it.
    if let PageItemKind::FreeText(free) = &item.kind
        && let Some(p) = crate::commands::items::bind_problem(tx, free)
    {
        return Err(CmdError::invalid_params(SetFields::NAME, "/value", p));
    }
    let before = item.clone();
    crate::commands::items::clean_marker(tx, &mut item);
    if item != before {
        tx.put(item);
    }
    Ok(())
}

/// [`set_one`] for the project row, which is not a table entity: the one target must be the project's ID (else not
/// found); the member is set on the record's JSON form and read back, refused at `/value` as [`set_one`] refuses.
fn set_project_member(
    tx: &mut TxBuilder<'_>,
    target: AnyId,
    path: &str,
    value: &Value,
) -> Result<(), CmdError> {
    let project = tx.project();
    if project.id.cast::<()>() != target {
        return Err(CmdError::NotFound {
            key: (Kind::Project, target),
        });
    }
    let mut json = serde_json::to_value(&*project)
        .map_err(|e| CmdError::internal(format!("fields.set: cannot serialise the project ({e})")))?;
    let segments: Vec<&str> = path.split('.').collect();
    if !set_member(&mut json, &segments, value) {
        return Err(CmdError::invalid_params(
            SetFields::NAME,
            "/path",
            text!("refusal-fields-below-non-object", path.to_string()),
        ));
    }
    let next: ew_schema::Project = serde_json::from_value(json).map_err(|e| {
        CmdError::invalid_params(
            SetFields::NAME,
            "/value",
            text!("refusal-params-detail", crate::error::serde_error_text(&e)),
        )
    })?;
    // The control voltage is a voltage and the rated consumption a current (doc 03 §5): another unit is refused.
    let unit_refusal = match path {
        "control_voltage" => next
            .control_voltage
            .as_ref()
            .filter(|q| q.unit != ew_schema::Unit::V)
            .map(|_| text!("refusal-fields-control-voltage-unit")),
        "rated_consumption" => next
            .rated_consumption
            .as_ref()
            .filter(|q| q.unit != ew_schema::Unit::A)
            .map(|_| text!("refusal-fields-rated-consumption-unit")),
        _ => None,
    };
    if let Some(text) = unit_refusal {
        return Err(CmdError::invalid_params(SetFields::NAME, "/value", text));
    }
    if path == "user_props" {
        refuse_bad_user_props(tx, &next.user_props, &ew_schema::UserPropScope::Project)?;
    }
    tx.set_project(next)
}

/// The values of the fields of the project's own on a record of `scope` (doc 09 §2.10), refused at `/value/<i>`: a
/// key the project does not define with that scope, and a key given twice.
fn refuse_bad_user_props(
    tx: &TxBuilder<'_>,
    values: &[ew_schema::UserPropValue],
    scope: &ew_schema::UserPropScope,
) -> Result<(), CmdError> {
    let project = tx.project();
    let mut seen = BTreeSet::new();
    for (i, v) in values.iter().enumerate() {
        let defined = project
            .user_prop_defs
            .iter()
            .any(|d| d.key == v.key && d.scope.contains(scope));
        let message = if !defined {
            text!("refusal-fields-user-prop-undefined")
        } else if !seen.insert(&v.key) {
            text!("refusal-fields-user-prop-twice")
        } else {
            continue;
        };
        return Err(CmdError::invalid_params(
            SetFields::NAME,
            format!("/value/{i}"),
            message,
        ));
    }
    Ok(())
}

/// FR-CON-019 for `fields.set` on a connection's `overrides.colour`: the colour as read back must be IEC
/// 60757 codes or company codes of the project's colour profile, the same check and text as `marker.place`'s;
/// refused at `/value`. A removed colour (`null`) passes.
fn refuse_unknown_colour(tx: &TxBuilder<'_>, conn: ew_ids::Id<Connection>) -> Result<(), CmdError> {
    let c = tx.require::<Connection>(conn)?;
    if let Some(colour) = &c.overrides.colour {
        let company = crate::commands::items::company_codes(tx);
        if let Some(p) = crate::commands::items::colour_problem(&company, colour) {
            return Err(CmdError::invalid_params(SetFields::NAME, "/value", p));
        }
    }
    Ok(())
}

/// `fields.set` of an end set by hand (`overrides.end_a`, `end_b`, doc 13 §4.5): its part must be one the project holds.
fn refuse_end_part_not_held(tx: &TxBuilder<'_>, conn: ew_ids::Id<Connection>) -> Result<(), CmdError> {
    let c = tx.require::<Connection>(conn)?;
    for end in [&c.overrides.end_a, &c.overrides.end_b].into_iter().flatten() {
        if let Some(part) = &end.part
            && tx.get::<ew_schema::LibCopy<ew_schema::Part>>(part.copy).is_none()
        {
            return Err(CmdError::invalid_params(
                SetFields::NAME,
                "/value/part",
                text!("refusal-part-edit-copy-missing", part.copy.to_string()),
            ));
        }
    }
    Ok(())
}

/// `fields.set` on a section's `divider` or `folio_range`: with a divider, the range's first
/// folio, which the divider page prints, may not be printed by a page of the section or be the first folio of one of
/// its page-oriented report blocks.
fn refuse_held_divider(tx: &TxBuilder<'_>, section: ew_ids::Id<Section>) -> Result<(), CmdError> {
    let s = tx.require::<Section>(section)?;
    if !s.divider {
        return Ok(());
    }
    let first = s.folio_range.0;
    let head = first.to_string();
    let page = crate::commands::page::section_pages(tx, Some(s.id))
        .into_iter()
        .any(|(_, f)| crate::commands::page::printed_folio(f.number, f.label.as_ref()) == head);
    if page {
        return tx.reject(text!(
            "refusal-fields-section-divider-page",
            head,
            s.number.to_string()
        ));
    }
    let report = tx
        .iter::<ReportBlock>()
        .iter()
        .any(|b| b.section == Some(s.id) && b.embedded.is_none() && b.first_folio == Some(first));
    if report {
        return tx.reject(text!(
            "refusal-fields-section-divider-report",
            head,
            s.number.to_string()
        ));
    }
    Ok(())
}

/// `fields.set` on a page's `scale`: the scale as read back must be one `page.surface_view.set` takes, with
/// its text ([`crate::commands::page::scale_problem`]); refused at `/value`.
fn refuse_bad_scale(tx: &TxBuilder<'_>, page: AnyId) -> Result<(), CmdError> {
    let p = tx.require::<Page>(page.cast())?;
    match crate::commands::page::scale_problem(&p.scale) {
        Some(problem) => Err(CmdError::invalid_params(SetFields::NAME, "/value", problem)),
        None => Ok(()),
    }
}

/// A page's connection grid changes only while the page holds no item, since the items keep their
/// positions and would stand off the new grid; refused at `/value` in words, the page by its printed folio.
fn refuse_grid_under_items(tx: &TxBuilder<'_>, page: AnyId, before: ew_units::Grid) -> Result<(), CmdError> {
    let id: ew_ids::Id<Page> = page.cast();
    let p = tx.require::<Page>(id)?;
    let holds = !tx.reps_on_page(id).is_empty()
        || !tx.connections_on_page(id).is_empty()
        || !tx.junctions_on_page(id).is_empty()
        || !tx.page_items_on_page(id).is_empty()
        || !tx.structure_boxes_on_page(id).is_empty();
    if p.grid == before || !holds {
        return Ok(());
    }
    let folio = crate::commands::page::printed_folio(p.folio.number, p.folio.label.as_ref());
    Err(CmdError::invalid_params(
        SetFields::NAME,
        "/value",
        text!("refusal-page-grid-not-empty", folio),
    ))
}

/// [`refuse_unknown_colour`] for a conductor's `colour`: the same check and text, refused at `/value`.
fn refuse_unknown_conductor_colour(
    tx: &TxBuilder<'_>,
    conductor: ew_ids::Id<Conductor>,
) -> Result<(), CmdError> {
    let c = tx.require::<Conductor>(conductor)?;
    if let Some(colour) = &c.colour {
        let company = crate::commands::items::company_codes(tx);
        if let Some(p) = crate::commands::items::colour_problem(&company, colour) {
            return Err(CmdError::invalid_params(SetFields::NAME, "/value", p));
        }
    }
    Ok(())
}

// The PLC kinds ------------------------------------------------------------------------------------

/// The value `fields.set` writes for a channel's `address`: the words `auto`, `excluded` and `tbd` (in any ASCII
/// case, trimmed) as they are; any other text parsed by the profile of the channel's configuration project into a
/// `manual` address, refused at `/value` with the profile's example when it does not parse; a JSON value other
/// than a string unchanged (the stored form, or `null` for `auto`).
fn channel_address_value(
    tx: &TxBuilder<'_>,
    channel: ew_ids::Id<Channel>,
    value: &Value,
) -> Result<Value, CmdError> {
    let Value::String(text) = value else {
        return Ok(value.clone());
    };
    let word = text.trim().to_ascii_lowercase();
    if matches!(word.as_str(), "auto" | "excluded" | "tbd") {
        return Ok(Value::String(word));
    }
    let c = tx.require::<Channel>(channel)?;
    let profile = channel_profile(tx, c.module);
    let at_hand = profiles_in(tx);
    // The parser's refusal by key, its example in the channel's own area.
    let area = ew_derive::channel_area(&c.kind);
    let address = ew_derive::parse_plc_address(&at_hand, &profile, area, text).map_err(|_| {
        let why = crate::error::plc_text_refusal(&at_hand, &profile, text, (false, area));
        CmdError::invalid_params(SetFields::NAME, "/value", text!("refusal-params-detail", why))
    })?;
    serde_json::to_value(AddrSpec::Manual(address))
        .map_err(|e| CmdError::internal(format!("fields.set: cannot serialise an address ({e})")))
}

/// The address profiles at hand in the transaction's model: the built-ins, then the project's copies.
pub(crate) fn profiles_in(tx: &TxBuilder<'_>) -> Vec<std::sync::Arc<ew_plcaddr::AddressProfile>> {
    let copies = tx.iter::<ew_schema::LibCopy<ew_schema::PlcProfileDef>>();
    ew_derive::profiles_at_hand(copies.iter().map(|c| &**c))
}

/// The profile reference that reads a channel's address texts: the profile of the configuration project of the
/// module's station (the module device itself or its nearest ancestor with `plc_station`), else the shipped
/// default profile (a module without a station, or a station whose configuration project is gone).
pub(crate) fn channel_profile(tx: &TxBuilder<'_>, module: ew_ids::Id<Device>) -> String {
    let mut at = Some(module);
    let mut steps = 0usize;
    while let Some(d) = at.and_then(|d| tx.get::<Device>(d)) {
        if let Some(station) = &d.aspects.plc_station {
            return tx
                .get::<PlcConfigProject>(station.config_project)
                .map_or_else(ew_derive::default_profile, |c| c.profile.to_string());
        }
        steps += 1;
        if steps > 4096 {
            break; // a parent cycle that the invariants report (EW-INV-009)
        }
        at = d.parent;
    }
    ew_derive::default_profile()
}

/// A channel member of a newer format as read back (an unknown state, an address form, area or size this build
/// does not know): refused at `/value`, since an edit writes only what this build can judge.
fn refuse_unknown_channel_member(tx: &TxBuilder<'_>, channel: ew_ids::Id<Channel>) -> Result<(), CmdError> {
    let c = tx.require::<Channel>(channel)?;
    let unknown_address = match &c.address {
        AddrSpec::Unknown(_) => true,
        AddrSpec::Manual(a) => matches!(a.area, PlcArea::Unknown(_)) || matches!(a.size, PlcSize::Unknown(_)),
        AddrSpec::Auto | AddrSpec::Excluded | AddrSpec::Tbd => false,
    };
    if unknown_address {
        return Err(CmdError::invalid_params(
            SetFields::NAME,
            "/value",
            text!("refusal-fields-address-unknown"),
        ));
    }
    if let Some(ChannelState::Unknown(v)) = &c.state {
        return Err(CmdError::invalid_params(
            SetFields::NAME,
            "/value",
            text!("refusal-fields-channel-state-unknown", v.to_string()),
        ));
    }
    if let Some(ew_schema::PortMode::Unknown(v)) = &c.mode {
        return Err(newer(text!("refusal-fields-port-mode-unknown", v.to_string())));
    }
    if let Some(s) = &c.safety {
        if let ew_schema::Evaluation::Unknown(v) = &s.evaluation {
            return Err(newer(text!("refusal-fields-evaluation-unknown", v.to_string())));
        }
        if let Some(pair) = s.pair {
            tx.require::<Channel>(pair)?;
        }
        match &s.test_pulse {
            None => {}
            Some(Endpoint::Cp(f, _)) => {
                tx.require::<Function>(*f)?;
            }
            Some(_) => return Err(newer(text!("refusal-fields-test-pulse-cp"))),
        }
    }
    Ok(())
}

/// A configuration project's symbol template as read back: one that expands (doc 10 §3.4), else refused at `/value`
/// with the reason.
fn refuse_bad_symbol_template(tx: &TxBuilder<'_>, cfg: ew_ids::Id<PlcConfigProject>) -> Result<(), CmdError> {
    let c = tx.require::<PlcConfigProject>(cfg)?;
    let Some(template) = c.symbols.as_ref().and_then(|s| s.template.clone()) else {
        return Ok(());
    };
    match ew_derive::symbol_template_error(&template) {
        None => Ok(()),
        Some(why) => Err(newer(text!("refusal-plc-symbol-template", template, why))),
    }
}

/// A configuration project's owners as read back: `ecad`, `plc` or `shared`; a value of a newer format is refused
/// at `/value`.
fn refuse_unknown_owner(tx: &TxBuilder<'_>, cfg: ew_ids::Id<PlcConfigProject>) -> Result<(), CmdError> {
    let c = tx.require::<PlcConfigProject>(cfg)?;
    let owners = c.ownership.iter().flat_map(|o| [&o.module_starts, &o.symbols]);
    for owner in owners.flatten() {
        if let ew_schema::Owner::Unknown(v) = owner {
            return Err(newer(text!("refusal-fields-owner-unknown", v.to_string())));
        }
    }
    Ok(())
}

/// A configuration project's name as `plc.config_project.create` keeps it: unique among the configuration
/// projects (compared exactly), else rejected.
fn refuse_duplicate_config_name(
    tx: &TxBuilder<'_>,
    cfg: ew_ids::Id<PlcConfigProject>,
) -> Result<(), CmdError> {
    let c = tx.require::<PlcConfigProject>(cfg)?;
    if tx
        .iter::<PlcConfigProject>()
        .into_iter()
        .any(|o| o.id != cfg && o.name == c.name)
    {
        return tx.reject(text!("refusal-plc-project-exists", c.name.to_string()));
    }
    Ok(())
}

// The limits of `fields.set_many`

/// The most entries one `fields.set_many` takes.
pub const SET_MANY_MAX_EDITS: usize = 10_000;

/// `fields.set_many` (`SetManyFields`, FR-DEV-032, FR-UI-020): sets one value per (kind, targets,
/// path) entry, the entries in the given order, in **one** transaction (one undo step).
///
/// Each entry is applied exactly as `fields.set` with those parameters would be: the same [`SETTABLE`] paths, the same
/// per-kind checks (closed revisions, aspects, assembly covers, the tag-collision refusal) and the same rejections,
/// their JSON Pointer prefixed by `/edits/<i>`. The caller computes every value (find and replace computes the
/// replaced texts, "freeze" each device's own product designation): the command searches nothing and reads no derived
/// value but the base's interruption-point pairing ([`swap_sources`]), so a command log replays it exactly. Rejected with [`CmdError::InvalidParams`] at `/edits`: no entry, or
/// more than 10,000 entries; at `/edits/<j>/targets/<k>`: a (target, path) pair that an earlier entry already names.
/// Cost: `Bulk` when the entries name more than 500 targets in total (`BULK_ABOVE`, as `edit.delete`),
/// else interactive. Outcome: none.
///
/// `copies`: library documents the values name that the project lacks, embedded first as
/// `fields.set`'s `copies` (refused at `/copies/i`); an entry carries none of its own (refused at `/edits/<i>/copies`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetManyFields {
    /// The entries, each the parameters of one `fields.set` (1 to 10,000), without `copies`.
    pub edits: Vec<SetFields>,
    /// The library documents to embed first (`lib/` JSON form): what the values name that the project lacks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<Value>,
}

impl Command for SetManyFields {
    const NAME: &'static str = "fields.set_many";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn cost(&self, _model: &ew_model::Model) -> Cost {
        let targets: usize = self.edits.iter().map(|e| e.targets.len()).sum();
        if targets > crate::commands::BULK_ABOVE {
            Cost::Bulk
        } else {
            Cost::Interactive
        }
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        if self.edits.is_empty() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/edits",
                text!("refusal-params-no-entry"),
            ));
        }
        if self.edits.len() > SET_MANY_MAX_EDITS {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/edits",
                text!(
                    "refusal-entries-too-many",
                    self.edits.len().to_string(),
                    SET_MANY_MAX_EDITS.to_string()
                ),
            ));
        }
        // One (target, path) pair per command: a later entry naming it again is refused before anything is applied.
        let mut pairs: BTreeSet<(AnyId, &str)> = BTreeSet::new();
        for (j, e) in self.edits.iter().enumerate() {
            let mut own = BTreeSet::new();
            for (k, t) in e.targets.iter().enumerate() {
                // A target twice within one entry is `fields.set`'s own refusal, at its own pointer below.
                if own.insert(*t) && !pairs.insert((*t, e.path.as_str())) {
                    return Err(CmdError::invalid_params(
                        Self::NAME,
                        format!("/edits/{j}/targets/{k}"),
                        text!("refusal-fields-set-many-pair-twice", e.path.to_string()),
                    ));
                }
            }
        }
        if let Some(i) = self.edits.iter().position(|e| !e.copies.is_empty()) {
            return Err(CmdError::invalid_params(
                Self::NAME,
                format!("/edits/{i}/copies"),
                text!("refusal-fields-copies-in-entry"),
            ));
        }
        crate::commands::assign::embed_closure(Self::NAME, tx, &self.copies)?;
        for (i, e) in self.edits.iter().enumerate() {
            e.apply(tx, &self.edits).map_err(|err| match err {
                CmdError::InvalidParams { path, text, .. } => {
                    CmdError::invalid_params(Self::NAME, format!("/edits/{i}{path}"), *text)
                }
                other => other,
            })?;
        }
        swap_sources(tx, &self.edits)?;
        refuse_bad_stars(tx, &self.edits)?;
        // Judged on each page's final kind; a batch that sets the kind away and back is refused (one entry per
        // target and path), so the view stays.
        let pages: BTreeSet<AnyId> = self
            .edits
            .iter()
            .filter(|e| e.kind == KindName::Page)
            .flat_map(|e| e.targets.iter().copied())
            .collect();
        drop_left_surface_views(tx, &pages.into_iter().collect::<Vec<_>>())?;
        follow_cable_marks(tx, &self.edits)?;
        cores_follow_parts(tx, &self.edits)?;
        let mut out = Outcome::default();
        if let Some(by_part) = restyles(&self.edits) {
            out.notices = crate::commands::assign::restyled_wires(tx, by_part)?;
        }
        Ok(out)
    }
}

/// The cable marks follow the connections whose kind `edits` set (a wire made a core or taken out of a cable:
/// [`crate::commands::cable_mark::follow_kinds`]).
fn follow_cable_marks(tx: &mut TxBuilder<'_>, edits: &[SetFields]) -> Result<(), CmdError> {
    let connections: Vec<ew_ids::Id<Connection>> = edits
        .iter()
        .filter(|e| e.kind == KindName::Connection && e.path.as_str() == "kind")
        .flat_map(|e| e.targets.iter().map(|t| t.cast()))
        .collect();
    if connections.is_empty() {
        return Ok(());
    }
    crate::commands::cable_mark::follow_kinds(tx, &connections)
}

/// A cable whose own part `edits` changed (its part uses, or the part of one) takes its cores from that part
/// (`Device::own_part`), as `part.assign` gives them (a part swapped at the Part row would leave the old cores, and the
/// cable's mark would read both types): [`crate::commands::terminal::cores_from_part`], which refuses a part with fewer
/// cores than the cable has wires. An added part never gives a cable its cores.
fn cores_follow_parts(tx: &mut TxBuilder<'_>, edits: &[SetFields]) -> Result<(), CmdError> {
    let cables: BTreeSet<ew_ids::Id<Device>> = edits
        .iter()
        .filter(|e| sets_parts(e))
        .flat_map(|e| e.targets.iter().map(|t| t.cast()))
        .collect();
    let base = ew_derive::Q::new(tx.base_model());
    for cable in cables {
        let Some(device) = tx.get::<Device>(cable) else {
            continue;
        };
        let own = device.own_part().map(|u| u.part.copy);
        let before = base
            .devices()
            .get(cable)
            .and_then(|d| d.own_part().map(|u| u.part.copy));
        if let Some(part) = own.filter(|p| Some(*p) != before) {
            crate::commands::terminal::cores_from_part(tx, cable, part)?;
        }
    }
    Ok(())
}

/// Doc 03 §7: an assembly configuration covers the assembly device itself or its descendants, each named
/// explicitly. A covered device outside that subtree that **this edit adds** (absent from every
/// configuration of the base row) is refused at `/value`; a cover that was out of scope already (a child
/// moved away by `assembly.attach`) is a check finding, never a refusal, so an
/// unrelated assembly edit such as `assembly.bom_basis` still commits.
fn refuse_foreign_covers(tx: &TxBuilder<'_>, device: ew_ids::Id<Device>) -> Result<(), CmdError> {
    let Some(dev) = tx.get::<Device>(device) else {
        return Ok(());
    };
    let Some(assembly) = &dev.aspects.assembly else {
        return Ok(());
    };
    let before: std::collections::BTreeSet<ew_ids::Id<Device>> = tx
        .base_row(&(Kind::Device, device.cast()))
        .and_then(|r| r.get::<Device>().cloned())
        .and_then(|d| d.aspects.assembly.clone())
        .map(|a| a.configs.iter().flat_map(|c| c.covers.iter().copied()).collect())
        .unwrap_or_default();
    for config in &assembly.configs {
        for covered in config.covers.iter().filter(|c| !before.contains(*c)) {
            // walk up from the covered device; the chain is acyclic (EW-INV-009), bounded anyway
            let mut at = Some(*covered);
            let mut steps = 0usize;
            let inside = loop {
                match at {
                    Some(d) if d == device => break true,
                    Some(d) if steps <= 4096 => {
                        at = tx.get::<Device>(d).and_then(|x| x.parent);
                        steps += 1;
                    }
                    _ => break false,
                }
            };
            if !inside {
                return Err(CmdError::invalid_params(
                    SetFields::NAME,
                    "/value",
                    text!(
                        "refusal-fields-config-covers-other",
                        config.order_code.to_string(),
                        crate::words::device(tx, *covered),
                        crate::words::device(tx, device)
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// A page-item path names a variant (`kind.<variant>.<member>`): it must be the record's own.
fn refuse_other_variant(tx: &TxBuilder<'_>, target: AnyId, path: &str) -> Result<(), CmdError> {
    let Some(variant) = path.strip_prefix("kind.").and_then(|r| r.split('.').next()) else {
        return Ok(());
    };
    let item = tx.require::<PageItem>(target.cast())?;
    let own = item.kind.name().unwrap_or("");
    if own != variant {
        return Err(CmdError::invalid_params(
            SetFields::NAME,
            "/path",
            text!(
                "refusal-fields-item-variant",
                own.to_string(),
                variant.to_string(),
                path.to_string()
            ),
        ));
    }
    Ok(())
}

/// An interruption point's members (`kind.ip.*`) on a function that is not one: refused at `/path`.
fn refuse_not_ip(tx: &TxBuilder<'_>, target: AnyId, path: &str) -> Result<(), CmdError> {
    if !path.starts_with("kind.ip.") {
        return Ok(());
    }
    let f = tx.require::<Function>(target.cast())?;
    if !matches!(f.kind, FunctionKind::Ip(_)) {
        return Err(CmdError::invalid_params(
            SetFields::NAME,
            "/path",
            text!(
                "refusal-fields-not-ip",
                crate::words::function(tx, target.cast()),
                path.to_string()
            ),
        ));
    }
    Ok(())
}

// The bus kinds ------------------------------------------------------------------------------------

/// A member of a function's `bus_port` needs the port to exist (as a device aspect's members do): refused at `/path`.
fn refuse_no_port(tx: &TxBuilder<'_>, target: AnyId, path: &str) -> Result<(), CmdError> {
    if !path.starts_with("bus_port.") {
        return Ok(());
    }
    let f = tx.require::<Function>(target.cast())?;
    if f.bus_port.is_none() {
        // "function -Q1 has no …", or "a function without a device has no …": the fallback is its own subject.
        let subject = match crate::words::function(tx, target.cast()) {
            TextArg::Plain(tag) => text!("refusal-fields-function-named", tag).into(),
            other => other,
        };
        return Err(CmdError::invalid_params(
            SetFields::NAME,
            "/path",
            text!("refusal-fields-no-port", subject),
        ));
    }
    Ok(())
}

/// The refusal of a value of a newer format at `/value`: an edit writes only what this build knows.
fn newer(text: Text) -> CmdError {
    CmdError::invalid_params(SetFields::NAME, "/value", text)
}

/// A function's bus port as read back: every enum value known to this build, and the nets it names exist.
fn check_port(tx: &TxBuilder<'_>, function: ew_ids::Id<Function>) -> Result<(), CmdError> {
    let f = tx.require::<Function>(function)?;
    let Some(port) = &f.bus_port else {
        return Ok(());
    };
    if let BusSystem::Unknown(v) = &port.bus {
        return Err(crate::commands::bus::unknown_bus(SetFields::NAME, "/value", v));
    }
    if let PortRole::Unknown(v) = &port.role {
        return Err(newer(text!("refusal-fields-port-role-unknown", v.to_string())));
    }
    if let AddrValue::Unknown(v) | AddrValue::Value(NetAddress::Unknown(v)) = &port.address {
        return Err(newer(text!("refusal-fields-bus-address-unknown", v.to_string())));
    }
    if let Some(OnOff::Unknown(v)) = &port.termination {
        return Err(newer(text!("refusal-fields-termination-unknown", v.to_string())));
    }
    if let Some(ew_schema::MrpRole::Unknown(v)) = &port.mrp {
        return Err(newer(text!("refusal-fields-mrp-unknown", v.to_string())));
    }
    if let Some(n) = port.logical_net {
        tx.require::<LogicalNet>(n)?;
    }
    if let Some(n) = port.physical_net {
        tx.require::<PhysicalNet>(n)?;
    }
    Ok(())
}

/// An address set on a port has the form of the port's bus system: a PROFINET name typed on a PROFIBUS DP port would be
/// stored, and the port then had no station address ("2" typed behind "TBD"). The buses
/// without a typed address form take any.
fn check_address_form(tx: &TxBuilder<'_>, function: ew_ids::Id<Function>) -> Result<(), CmdError> {
    let f = tx.require::<Function>(function)?;
    let Some(port) = &f.bus_port else {
        return Ok(());
    };
    let AddrValue::Value(address) = &port.address else {
        return Ok(());
    };
    let wrong = match (&port.bus, address) {
        (BusSystem::ProfibusDp, NetAddress::Profibus(_))
        | (BusSystem::Profinet, NetAddress::Profinet(_))
        | (BusSystem::EtherCat, NetAddress::EtherCat(_))
        | (BusSystem::IoLink, NetAddress::IoLinkPort(_)) => None,
        (BusSystem::ProfibusDp, _) => Some(text!("refusal-fields-address-profibus")),
        (BusSystem::Profinet, _) => Some(text!("refusal-fields-address-profinet")),
        (BusSystem::EtherCat, _) => Some(text!("refusal-fields-address-ethercat")),
        (BusSystem::IoLink, _) => Some(text!("refusal-fields-address-iolink")),
        _ => None,
    };
    match wrong {
        Some(text) => Err(CmdError::invalid_params(SetFields::NAME, "/value", text)),
        None => Ok(()),
    }
}

/// A logical net as read back: a bus system this build knows, a unique name, a rate above 0, and a master that is
/// the CP of an existing function.
fn check_logical_net(tx: &TxBuilder<'_>, net: ew_ids::Id<LogicalNet>) -> Result<(), CmdError> {
    let n = tx.require::<LogicalNet>(net)?;
    if let BusSystem::Unknown(v) = &n.bus {
        return Err(crate::commands::bus::unknown_bus(SetFields::NAME, "/value", v));
    }
    if n.rate == Some(ew_schema::BusRate(0)) {
        return Err(CmdError::invalid_params(
            SetFields::NAME,
            "/value",
            text!("refusal-fields-zero-rate"),
        ));
    }
    match &n.master {
        None => {}
        Some(Endpoint::Cp(f, _)) => {
            tx.require::<Function>(*f)?;
        }
        Some(_) => {
            return Err(CmdError::invalid_params(
                SetFields::NAME,
                "/value",
                text!("refusal-fields-master-cp"),
            ));
        }
    }
    crate::commands::bus::refuse_duplicate_logical_name(tx, Some(net), &n.name)
}

/// A physical net as read back: a medium this build knows, a unique name, and an `order_hint` of existing
/// functions.
fn check_physical_net(tx: &TxBuilder<'_>, net: ew_ids::Id<PhysicalNet>) -> Result<(), CmdError> {
    let n = tx.require::<PhysicalNet>(net)?;
    if let BusMedium::Unknown(v) = &n.medium {
        return Err(newer(text!("refusal-bus-medium-unknown", v.to_string())));
    }
    for f in &n.order_hint {
        tx.require::<Function>(*f)?;
    }
    crate::commands::bus::refuse_duplicate_physical_name(tx, Some(net), &n.name)
}

/// An interruption point's direction as read back must be one this build knows (`IpDirection` keeps a newer word
/// verbatim for files, never for an edit): refused at `/value`.
fn refuse_unknown_direction(tx: &TxBuilder<'_>, target: AnyId) -> Result<(), CmdError> {
    let f = tx.require::<Function>(target.cast())?;
    if let FunctionKind::Ip(ip) = &f.kind
        && let IpDirection::Unknown(v) = &ip.direction
    {
        return Err(CmdError::invalid_params(
            SetFields::NAME,
            "/value",
            text!("refusal-fields-direction-unknown", v.to_string()),
        ));
    }
    Ok(())
}

/// One source per name, in one step: an entry that makes an interruption point a source makes every other source of
/// its star-mode pairing group (same name and scope, as the base pairs them) a target, unless the group has a star
/// source or an entry of the call sets that point's direction too. Without it a second source was refused (EW-CORE-052)
/// until the first was changed by hand.
fn swap_sources(tx: &mut TxBuilder<'_>, edits: &[SetFields]) -> Result<(), CmdError> {
    let directed: Vec<&SetFields> = edits
        .iter()
        .filter(|e| e.kind == KindName::Function && e.path == "kind.ip.direction")
        .collect();
    let named: BTreeSet<AnyId> = directed.iter().flat_map(|e| e.targets.iter().copied()).collect();
    let made_sources: Vec<AnyId> = directed
        .iter()
        .filter(|e| e.value == "source")
        .flat_map(|e| e.targets.iter().copied())
        .collect();
    if made_sources.is_empty() {
        return Ok(());
    }
    let q = ew_derive::Q::new(tx.base_model());
    let pairing = q.get::<ew_derive::IpPairingQ>(());
    for t in made_sources {
        let Some(g) = pairing
            .groups
            .iter()
            .find(|g| g.mode == ew_derive::PairMode::Star && g.members.contains(&t.cast()))
        else {
            continue;
        };
        if g.members
            .iter()
            .any(|m| pairing.ips.get(m).is_some_and(|i| i.star_source))
        {
            continue;
        }
        for m in &g.members {
            if named.contains(&m.cast()) {
                continue;
            }
            let is_source = tx.get::<Function>(*m).is_some_and(
                |f| matches!(&f.kind, FunctionKind::Ip(ip) if ip.direction == IpDirection::Source),
            );
            if is_source {
                tx.update::<Function>(*m, |f| {
                    if let FunctionKind::Ip(ip) = &mut f.kind {
                        ip.direction = IpDirection::Target;
                    }
                })?;
            }
        }
    }
    Ok(())
}

/// After all of a call's entries, each interruption point whose direction or star an entry sets must be an
/// unstarred point or a starred source that is not external; the first that is not, in entry and target order,
/// refuses the whole call, named in words ("interruption point L-1: a star source is a source point; …").
fn refuse_bad_stars(tx: &TxBuilder<'_>, edits: &[SetFields]) -> Result<(), CmdError> {
    for e in edits {
        if e.kind != KindName::Function
            || !matches!(e.path.as_str(), "kind.ip.direction" | "kind.ip.star_source")
        {
            continue;
        }
        for t in &e.targets {
            let f = tx.require::<Function>(t.cast())?;
            if let FunctionKind::Ip(ip) = &f.kind
                && let Some(problem) = crate::commands::connection::star_problem(
                    &ip.direction,
                    ip.star_source,
                    ip.external.is_some(),
                )
            {
                return tx.reject(text!(
                    "refusal-fields-ip-star",
                    crate::words::interruption_point(tx, t.cast()),
                    problem
                ));
            }
        }
    }
    Ok(())
}

/// Sets `value` at the dotted `path` of one record: serialise, edit the JSON, read it back, put.
/// `fields.set` path `line_kind` of a connection: the line kind of a fluid line, one of `working`,
/// `pilot`, `exhaust`, `drain` and `flexible`. Refused on a connection that is no fluid line.
fn set_line_kind(tx: &mut TxBuilder<'_>, id: ew_ids::Id<Connection>, value: &Value) -> Result<(), CmdError> {
    let c = tx.require::<Connection>(id)?;
    if !matches!(c.kind, ew_schema::ConnectionKind::Fluid(_)) {
        return tx.reject(text!("refusal-fields-not-fluid-line", crate::words::wire(tx, id)));
    }
    let kind = match serde_json::from_value::<ew_schema::LineKind>(value.clone()) {
        Ok(ew_schema::LineKind::Unknown(_)) | Err(_) => {
            return Err(CmdError::invalid_params(
                SetFields::NAME,
                "/value",
                text!("refusal-fields-line-kind"),
            ));
        }
        Ok(kind) => kind,
    };
    tx.update::<Connection>(id, |c| {
        if let ew_schema::ConnectionKind::Fluid(f) = &mut c.kind {
            f.line_kind = kind;
        }
    })
}

/// A fluid line's `tube_part` (a part reference `{"copy"}`, or `null` for the derived part), `tube_length` (a
/// length in nanometres, or `null`: missing) or `fitting_a` and `fitting_b` (the fitting at that end, a part reference
/// or `null` for none), as `fluid.tube.set` and `fluid.length.set` set them: a part must be a copy the project holds,
/// the length larger than zero, the tube still valid by FI-05. Whether a fitting fits its port is EW-FL-006's.
fn set_tube_cell(
    tx: &mut TxBuilder<'_>,
    id: ew_ids::Id<Connection>,
    path: &str,
    value: &Value,
) -> Result<(), CmdError> {
    let c = tx.require::<Connection>(id)?;
    let ew_schema::ConnectionKind::Fluid(mut line) = c.kind.clone() else {
        return tx.reject(text!("refusal-fields-not-fluid-line", crate::words::wire(tx, id)));
    };
    if path == "tube_part" {
        line.tube.part = tube_cell_part(tx, value)?;
        super::fluid::check_tube(tx, &line.tube)?;
    } else if path == "fitting_a" {
        line.fitting_a = tube_cell_part(tx, value)?;
    } else if path == "fitting_b" {
        line.fitting_b = tube_cell_part(tx, value)?;
    } else {
        line.length = match value {
            Value::Null => ew_schema::LengthSource::Missing,
            v => match v.as_i64() {
                Some(n) if n > 0 => ew_schema::LengthSource::Manual(ew_units::Nm(n)),
                _ => return Err(bad_tube_value()),
            },
        };
    }
    tx.update::<Connection>(id, |c| c.kind = ew_schema::ConnectionKind::Fluid(line))
}

fn bad_tube_value() -> CmdError {
    CmdError::invalid_params(SetFields::NAME, "/value", text!("refusal-fields-tube-value"))
}

/// The part a tube's or a medium's part cell takes: a reference to a copy the project holds, `None` for `null`.
fn tube_cell_part(tx: &TxBuilder<'_>, value: &Value) -> Result<Option<ew_schema::PartRef>, CmdError> {
    if value.is_null() {
        return Ok(None);
    }
    let part: ew_schema::PartRef = serde_json::from_value(value.clone()).map_err(|_| bad_tube_value())?;
    tx.require::<ew_schema::LibCopy<ew_schema::Part>>(part.copy)?;
    Ok(Some(part))
}

fn set_one<T: Entity + Serialize + DeserializeOwned>(
    tx: &mut TxBuilder<'_>,
    target: AnyId,
    path: &str,
    value: &Value,
) -> Result<(), CmdError> {
    let id = target.cast::<<T as Entity>::Marker>();
    let record = tx.require::<T>(id)?;
    let mut json = serde_json::to_value(&*record)
        .map_err(|e| CmdError::internal(format!("fields.set: cannot serialise the record ({e})")))?;
    let segments: Vec<&str> = path.split('.').collect();
    if T::KIND == Kind::Device
        && segments.len() > 1
        && ASPECTS.contains(&segments[0])
        && !json.get(segments[0]).is_some_and(Value::is_object)
    {
        return Err(CmdError::invalid_params(
            SetFields::NAME,
            "/path",
            text!(
                "refusal-fields-no-aspect",
                segments[0].to_string(),
                path.to_string()
            ),
        ));
    }
    if !set_member(&mut json, &segments, value) {
        return Err(CmdError::invalid_params(
            SetFields::NAME,
            "/path",
            text!("refusal-fields-below-non-object", path.to_string()),
        ));
    }
    let next: T = serde_json::from_value(json).map_err(|e| {
        CmdError::invalid_params(
            SetFields::NAME,
            "/value",
            text!("refusal-params-detail", crate::error::serde_error_text(&e)),
        )
    })?;
    tx.update::<T>(id, |r| *r = next)?;
    if T::KIND == Kind::Device && matches!(path, "tag.counter" | "tag.letter" | "tag.scheme") {
        refuse_tag_collision(tx, target.cast())?;
    }
    Ok(())
}

/// A wire's number typed over the one it has (doc 08 §5.5), on the carrier of the wire that `id` is a stretch of:
/// nothing (`null`, `unassigned`) gives the wire the next free number of its page; a text in the page's own form
/// whose counter is free (`102.20` on page 102) is that counter; any other text is the wire's own number. A number
/// another wire of the page holds or prints is refused with the next free number named. A connection of no wire on a
/// page (a fluid line, a bridge, a core, a wire on no page) takes the value as written.
fn set_wire_number(
    tx: &mut TxBuilder<'_>,
    id: ew_ids::Id<Connection>,
    value: &Value,
) -> Result<(), CmdError> {
    use ew_schema::{AssignedNumber, NumberSpec};
    // The value as written, read back through the record (what it may become is `set_one`'s).
    set_one::<Connection>(tx, id.cast(), "number", value)?;
    let typed = tx.require::<Connection>(id)?.number.clone();
    let model = tx.planning_model()?.clone();
    let q = ew_derive::Q::new(&model);
    let Some(conn) = q
        .connections()
        .get(id)
        .filter(|c| matches!(c.kind, ew_schema::ConnectionKind::Wire))
    else {
        return Ok(());
    };
    let partition = q.get::<ew_derive::PotentialPartition>(());
    let Some((carrier, page)) = [&conn.a, &conn.b]
        .into_iter()
        .filter_map(ew_model::EndpointKey::of)
        .find_map(|at| partition.potential_at(at))
        .and_then(|p| {
            let wires = q.get::<ew_derive::PhysicalWiresOf>(p.id);
            let w = wires.wires.iter().find(|w| w.constituents.contains(&id))?;
            Some((w.id, ew_derive::wire_page(&q, w)?))
        })
    else {
        return Ok(());
    };
    let in_use: std::collections::BTreeSet<u32> = ew_derive::counters_on_page(&q, page)
        .into_iter()
        .filter(|(other, _)| *other != carrier)
        .map(|(_, c)| c)
        .collect();
    let next = in_use.last().map_or(1, |c| c.saturating_add(1));
    let label = |n: u32| ew_derive::counter_label(&q, page, n);
    let counter = match &typed {
        NumberSpec::Unassigned => Some(next),
        NumberSpec::Assigned(a) => Some(a.counter),
        NumberSpec::Frozen(t) => ew_derive::page_counter(&q, page, t.as_str()),
        NumberSpec::Unknown(_) => None,
    };
    let number = match (counter, &typed) {
        (Some(n), _) if in_use.contains(&n) => {
            return tx.reject(text!("refusal-fields-wire-number-used", label(n), label(next)));
        }
        (Some(n), _) => NumberSpec::Assigned(AssignedNumber::new(n)),
        (None, NumberSpec::Frozen(t))
            if q.get::<ew_derive::WireNumbers>(())
                .wires
                .iter()
                .any(|o| o.wire != carrier && o.number.as_ref().is_some_and(|n| n.label == t.as_str())) =>
        {
            return tx.reject(text!(
                "refusal-fields-wire-number-used",
                t.to_string(),
                label(next)
            ));
        }
        (None, other) => other.clone(),
    };
    // The number is the wire's, on its carrier: a stretch that is not the carrier holds none.
    if carrier != id {
        tx.update::<Connection>(id, |c| c.number = NumberSpec::Unassigned)?;
    }
    tx.update::<Connection>(carrier, |c| c.number = number)?;
    Ok(())
}

/// A counter or letter set through `fields.set` that makes the device's page-based tag collide on its
/// page is refused with the next free counter as the remedy, never replaced silently (automatic
/// renumbering, FR-NUM-029, applies only to new devices, moves and page changes). A cable on no page is checked in
/// the project's scope, in words that name no page. A tag that the edit leaves unchanged, another
/// unplaced device and a device outside page-based numbering are not checked.
fn refuse_tag_collision(tx: &TxBuilder<'_>, device: ew_ids::Id<Device>) -> Result<(), CmdError> {
    use crate::numbering::{CounterScope, devices_in_scope, main_page, next_free_counter, numbered};
    let Some(dev) = tx.get::<Device>(device) else {
        return Ok(());
    };
    let unchanged = tx
        .base_row(&(Kind::Device, device.cast()))
        .and_then(|r| r.get::<Device>().map(|b| b.tag == dev.tag))
        .unwrap_or(false);
    let Some(counter) = dev.tag.counter else {
        return Ok(());
    };
    if unchanged || !numbered(&dev) {
        return Ok(());
    }
    let page = main_page(tx, device);
    let scope = match page {
        Some(page) => CounterScope::Page(page),
        None if dev.aspects.cable.is_some() => CounterScope::Project,
        None => return Ok(()),
    };
    let taken = devices_in_scope(tx, &dev.tag.letter, scope)
        .into_iter()
        .any(|(other, c)| other != device && c == Some(counter));
    if !taken {
        return Ok(());
    }
    let free = next_free_counter(tx, &dev.tag.letter, scope, Some(device));
    let Some(page) = page else {
        return tx.reject(text!(
            "refusal-fields-counter-used-project",
            counter.to_string(),
            dev.tag.letter.to_string(),
            free.to_string()
        ));
    };
    tx.reject(text!(
        "refusal-fields-counter-used",
        counter.to_string(),
        dev.tag.letter.to_string(),
        crate::words::page(tx, page),
        free.to_string()
    ))
}

/// Sets (or, for `null`, removes) the member at `segments` below `root`, creating intermediate objects
/// when setting. `false` if an intermediate value exists and is not an object.
pub(crate) fn set_member(root: &mut Value, segments: &[&str], value: &Value) -> bool {
    let Some((last, parents)) = segments.split_last() else {
        return false;
    };
    let remove = value.is_null();
    let mut cur = root;
    for seg in parents {
        let Some(obj) = cur.as_object_mut() else {
            return false;
        };
        if remove && !obj.contains_key(*seg) {
            return true;
        }
        cur = obj
            .entry((*seg).to_string())
            .or_insert_with(|| Value::Object(Map::new()));
    }
    let Some(obj) = cur.as_object_mut() else {
        return false;
    };
    if remove {
        obj.remove(*last);
    } else {
        obj.insert((*last).to_string(), value.clone());
    }
    true
}
