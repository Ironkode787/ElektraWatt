// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The library reference form of the commands. The session resolves a [`LibRef`] with its
//! closure from [`Session::libraries`] and composes `library.embed`, `part.assign` and `library.update` with the
//! documents; the commands never read a library, so a command log replays on a machine with no library installed.
//! Also the library status of the held copies and the update plan the card shows.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_commands::commands::{
    AssignModeParam, AssignPart, ChangeClass, EmbedLibraryCopies, FieldChange, UpdateLibraryCopies,
    classify_update,
};
use ew_ids::{Id, Uuid};
use ew_schema::{
    Device, ItemStatus, Kind, LibCopy, LibDocument, LibRef, MacroDef, MacroInstance, Part, Representation,
    Sha256, semver_core,
};
use ew_units::Dec3;

use ew_derive::Q;

use crate::part_store::{Lines, Word};
use crate::{AnyCommand, CmdError, DerivedDiff, Session, library};

/// Why a library operation of the session could not compose its command.
#[derive(Clone, PartialEq, Debug)]
pub enum ApiError {
    /// A reference that no installed library resolves (with its closure).
    Library {
        /// The reference, as `library/item@version_req`.
        reference: String,
        /// The registry's error.
        error: library::LibraryError,
    },
    /// The project holds the item at another version (another hash): update from library first.
    OtherVersionHeld {
        /// The held copy ID.
        copy: Uuid,
        /// The held version.
        held: String,
        /// The library's version.
        library: String,
    },
    /// The project holds no library copy with this ID.
    NotHeld(Uuid),
    /// The resolved reference is not a part.
    NotAPart(Uuid),
    /// The resolved reference is not a macro.
    NotAMacro(Uuid),
    /// Nothing to do: the project holds every document already, or every copy is current.
    NothingToDo,
    /// An update changes nothing, as something is attached to every pin it would take away: each piece that stays, with
    /// what is attached (doc 14 §5.2.3 rule 8).
    InUse(Vec<ew_l10n::Text>),
    /// The command was refused (the update plan's preview).
    Cmd(CmdError),
    /// The strip cell's compile refused the chosen part ([`Session::part_pick_command`]).
    Strip(crate::output::StripEditError),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Library { reference, error } => write!(f, "{reference}: {error}"),
            ApiError::OtherVersionHeld { copy, held, library } => write!(
                f,
                "the project holds copy {copy} at version {held}, the library has {library}: update from library first"
            ),
            ApiError::NotHeld(c) => write!(f, "the project holds no library copy {c}"),
            ApiError::NotAPart(c) => write!(f, "{c} is not a part"),
            ApiError::NotAMacro(c) => write!(f, "{c} is not a macro"),
            ApiError::NothingToDo => {
                f.write_str("nothing to do: the project holds the documents as they are")
            }
            ApiError::InUse(lines) => {
                let lines: Vec<String> = lines
                    .iter()
                    .map(|l| crate::catalogue().text_for(l, None))
                    .collect();
                f.write_str(&lines.join("; "))
            }
            ApiError::Cmd(e) => write!(f, "{e}"),
            ApiError::Strip(crate::output::StripEditError::Refused(key)) => f.write_str(key),
            ApiError::Strip(crate::output::StripEditError::Invalid(m)) => write!(f, "{}", m.english()),
            ApiError::Strip(crate::output::StripEditError::Command(e)) => write!(f, "{e}"),
            ApiError::Strip(crate::output::StripEditError::Ambiguous(c)) => {
                write!(f, "{} parts fit; choose one", c.len())
            }
        }
    }
}

impl std::error::Error for ApiError {}

/// How [`Session::assign_part`] changes the devices' part uses (FR-PRT-023).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AssignMode {
    /// Adds a part use.
    Append,
    /// Replaces every part use by the one part use.
    ReplaceAll,
    /// Replaces one part use, named by its part and its number (a use of the Parts row, a placement's part).
    Replace {
        /// The copy ID of the part to replace.
        from: Uuid,
        /// The use's added-part number; `None`: the device's own use of `from`.
        added: Option<u16>,
    },
    /// Replaces every part use of the copy `from` (Replace in this project…, a placeholder replaced on every device).
    ReplaceEverywhere {
        /// The copy ID of the part to replace.
        from: Uuid,
    },
    /// Gives each device its own part (Choose part…, `part.assign` mode `replace` without `from`): its own part use
    /// replaced in its place, or one given to a device without one; its added parts stay.
    Own,
}

impl AssignMode {
    /// The part replaced, where the mode replaces a part: its copy ID.
    pub fn replaced(&self) -> Option<Uuid> {
        match self {
            AssignMode::Replace { from, .. } | AssignMode::ReplaceEverywhere { from } => Some(*from),
            _ => None,
        }
    }

    /// `part.assign`'s mode, `from` and `added` of this mode.
    pub(crate) fn params(self) -> (AssignModeParam, Option<Id<Part>>, Option<u16>) {
        match self {
            AssignMode::Append => (AssignModeParam::Append, None, None),
            AssignMode::ReplaceAll => (AssignModeParam::ReplaceAll, None, None),
            AssignMode::Replace { from, added } => {
                (AssignModeParam::Replace, Some(Id::from_uuid(from)), added)
            }
            AssignMode::ReplaceEverywhere { from } => (
                AssignModeParam::ReplaceEverywhere,
                Some(Id::from_uuid(from)),
                None,
            ),
            AssignMode::Own => (AssignModeParam::Replace, None, None),
        }
    }
}

/// A CP mapping of one copy for [`Session::update_from_library`]: pairs `(old_idx, new_idx)`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CpMap {
    /// The held copy ID.
    pub copy: Uuid,
    /// The pairs `(old_idx, new_idx)`.
    pub map: Vec<(u16, u16)>,
}

/// The library state of one held copy.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CopyState {
    /// The library's document has the held copy's hash (or a lower version).
    Current,
    /// The library has another version of the item; `class` is the classified change (doc 07 §4.5).
    UpdateAvailable {
        /// The library's version.
        version: String,
        /// The change class.
        class: ChangeClass,
    },
    /// The library's document is deprecated, with its successor if it names one (FR-PRT-034).
    Deprecated {
        /// The successor.
        successor: Option<LibRef>,
    },
    /// No installed library holds the item.
    SourceMissing,
    /// The copy is a local fork (`meta.source` names the item it was forked from).
    LocalFork,
}

/// One held library copy and its state ([`Session::library_status`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CopyStatus {
    /// The kind (part, symbol, fndef, form or manufacturer).
    pub kind: Kind,
    /// The copy ID.
    pub copy: Uuid,
    /// The library ID.
    pub library: Uuid,
    /// The item ID.
    pub item: Uuid,
    /// The held version.
    pub version: String,
    /// The state.
    pub state: CopyState,
    /// The devices that use the copy (where-used, in ID order).
    pub devices: Vec<Id<Device>>,
}

/// One copy of an update plan: the versions, the class and the field diff.
#[derive(Clone, PartialEq, Debug)]
pub struct CopyUpdate {
    /// The kind.
    pub kind: Kind,
    /// The copy ID.
    pub copy: Uuid,
    /// Its printed name: a part's `<part number> (<manufacturer>)`, else its key or name (the heading of its lines).
    pub title: String,
    /// The held version.
    pub from: String,
    /// The library's version.
    pub to: String,
    /// The class (doc 07 §4.5), whatever the declared versions say.
    pub class: ChangeClass,
    /// The members that differ.
    pub fields: Vec<FieldChange>,
    /// Why the change is major.
    pub major_reasons: Vec<String>,
    /// What changes in it, one line per thing: its pins by their names, its other members, why the change is major
    /// where no pin's line says it; then what became of its pieces, and what stays as it is ([`UpdatePlan::stays`]).
    pub summary: Vec<ew_l10n::Text>,
}

/// A copy of the project and the document it becomes.
struct Update {
    held: LibDocument,
    new: LibDocument,
    /// What a lay did and left, in words ([`Session::put_over`]).
    lines: Lines,
}

/// What [`Session::update_from_library`] would change (the card): the command to preview and commit, the copies with
/// their class and field diff, the devices and representations touched, the BOM rows that change and the derived
/// texts (device tags and cross-reference texts) that change.
#[derive(Clone, Debug)]
pub struct UpdatePlan {
    /// The `library.update` command with the library documents.
    pub command: AnyCommand,
    /// The copies that change, in the order asked.
    pub copies: Vec<CopyUpdate>,
    /// The devices that use a changed copy (in ID order).
    pub devices: Vec<Id<Device>>,
    /// The printed tags of those affected devices in natural order (e.g. `-X1011`).
    pub device_tags: Vec<String>,
    /// The representations of those devices' functions and of a changed symbol (in ID order).
    pub representations: Vec<Id<Representation>>,
    /// The component BOM's rows that go, each as its columns, in BOM order; empty when they pair with the rows that
    /// come (`bom_changed`).
    pub bom_removed: Vec<crate::Text>,
    /// The component BOM's rows that come, as `bom_removed`.
    pub bom_added: Vec<crate::Text>,
    /// As many rows go as come: each pair's columns that differ, in BOM order.
    pub bom_changed: Vec<crate::Text>,
    /// The sockets a bus line ends at that the update takes away (`-3K2:P8`).
    pub lost: Vec<String>,
    /// The drawn boxes the update draws anew.
    pub boxes: Vec<crate::RedrawnBox>,
    /// The devices whose boxes draw none of the pins the update gives them, with how many.
    pub undrawn: Vec<(Id<Device>, usize)>,
    /// The bus symbols whose sockets the update changes.
    pub symbols: Vec<crate::RedrawnSymbol>,
    /// The parts' own bus symbols the update leaves out of step with their network ports.
    pub own_symbols: Vec<crate::OwnSymbolGap>,
    /// The printed tags and cross-reference texts that change.
    pub derived: DerivedDiff,
    /// The devices the change draws otherwise, each with what it is drawn as now and then and whether the pages draw
    /// it so (doc 07 §5.11), read from the preview the command makes, in device order.
    pub drawn: Vec<(Id<Device>, crate::part_replace::DrawnChange)>,
    /// Why a device the part draws otherwise is still drawn as before (the command's notices).
    pub kept: Vec<crate::Text>,
    /// The added parts already on the devices that the part no longer names under Goes with it: they stay, and each
    /// sentence says so with how many devices carry it ([`crate::part_replace::added_kept`]).
    pub added_kept: Vec<crate::Text>,
    /// What stays of the project's parts where the new ones say otherwise, one sentence each (doc 14 §5.2.3 *Words*): a
    /// piece with something attached to a pin it would lose stays whole.
    pub stays: Vec<crate::Text>,
    /// The devices whose pins take other names on their pages, with the wires on them and the cross-references that
    /// follow, read from the preview the command makes, in device order.
    pub pins: Vec<(Id<Device>, crate::PinChange)>,
    /// What the change does in the cabinet where a device's size or mounting changes ([`crate::PartEditPlan::cabinet`]).
    pub cabinet: Vec<crate::Text>,
    /// Where the rail cannot make room ([`crate::PartEditPlan::rail`]).
    pub rail: Vec<crate::Text>,
    /// Whether something on the layout moves, leaves its place or does not fit.
    pub moves: bool,
    /// Whether a cabinet stays apart from its part's new section ([`crate::PartEditPlan::keeps`]).
    pub keeps: bool,
    /// Why the project refuses the change, found by the preview before anything is written (a pin that goes while a
    /// wire is on it and no pin takes its place); the lists read from the preview are then empty. Save's question
    /// shows it and stands greyed, a script's Save is refused in its words (doc 07 §5.4).
    pub refused: Option<ew_commands::CmdError>,
}

impl UpdatePlan {
    /// The plan, or [`ApiError::Cmd`] where the project refuses its change ([`UpdatePlan::refused`]).
    pub(crate) fn accepted(self) -> Result<UpdatePlan, ApiError> {
        match self.refused {
            Some(e) => Err(ApiError::Cmd(e)),
            None => Ok(self),
        }
    }

    /// Whether Save of a part of My parts asks first (doc 07 §5.4): the project's change to it alters what is drawn or
    /// connected ([`crate::part_editor::asks_first`]), or a cabinet keeps its sizes apart from its part.
    pub fn asks_first(&self) -> bool {
        self.keeps || !self.stays.is_empty() || self.changes_devices()
    }

    /// Whether Save asks only to say what stays: a cabinet its sizes, a piece in use its pins ([`crate::PartEditPlan::keeps_only`]).
    pub fn keeps_only(&self) -> bool {
        self.asks_first() && !self.changes_devices()
    }

    /// [`Self::asks_first`] but for a cabinet that keeps its sizes.
    fn changes_devices(&self) -> bool {
        let major = self
            .copies
            .iter()
            .any(|c| c.class == ew_commands::commands::ChangeClass::Major);
        self.refused.is_some()
            || crate::part_editor::asks_first(
                major && !self.devices.is_empty(),
                self.moves || !self.undrawn.is_empty(),
                (&self.boxes, &self.symbols, &self.own_symbols, &self.lost),
            )
    }
}

/// The library copies a preview of `library.update` updates: the copies the project held and the update changes. A copy
/// is what a person updates, the item of the card and of the sentence after Apply; the records under it (a part's
/// functions and representations), the documents the update brings along (`embed`, an added copy) and the copies that
/// do not change (the same hash) are not copies updated.
pub fn updated_copies(preview: &ew_commands::Preview) -> Vec<Uuid> {
    (preview.diff().changes.iter())
        .filter(|c| c.change == ew_commands::ChangeKind::Changed && c.key.0.is_library())
        .map(|c| c.key().1.as_uuid())
        .collect()
}

/// How many library copies a preview of `library.update` updates ([`updated_copies`]), as the sentence after Apply and
/// the card's counts say it. A function of the `Preview`, as [`crate::window::paste_counts`] is for a paste.
pub fn copies_updated(preview: &ew_commands::Preview) -> usize {
    updated_copies(preview).len()
}

/// One library copy a pasted fragment carries in another version than the project holds, as
/// the paste choice card lists it: "FX-MCB-1PN (Fixture): this project 1.1.0, pasted 1.0.0, patch".
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VersionConflict {
    /// The kind of the copy.
    pub kind: Kind,
    /// The copy ID (equal across versions).
    pub copy: Uuid,
    /// The copy's printed name: a part's `<part number> (<manufacturer>)`, else its key or name.
    pub title: String,
    /// The project's version.
    pub held: String,
    /// The fragment's version.
    pub pasted: String,
    /// The class of the change from the pasted version to the project's (doc 07 §4.5): what "Use the project's copy"
    /// does to the pasted records; `Major` (a CP they may name disappears) disables it.
    pub class: ChangeClass,
    /// Whether the pasted version is newer than the project's (semantic version core); "Update the project's copy" is
    /// offered only when every listed copy's is.
    pub newer: bool,
}

/// The FnDefs and the manufacturer a part names, the FnDef a symbol names, by (kind, copy ID).
fn named_items(doc: &LibDocument) -> Vec<Uuid> {
    // What its closure pulls in (its FnDefs, its accessories, a cabinet's plate, its maker, …), by the copy each has.
    library::closure_refs(doc)
        .into_iter()
        .map(|(l, i, _)| ew_ids::v5::lib_copy_id::<()>(l, i).as_uuid())
        .collect()
}

/// The symbol a command draws FnDef copy `def`, following `entry`, with as `kind` on a page of grid `grid`, of `symbols`
/// ([`Session::symbols_at_hand`]), where project `q` does not hold it: what the command brings, to then make the same
/// choice among the project's symbols ([`ew_derive::placed_symbol`]). `None` too where the piece's own symbol stands on
/// another grid: a command draws none there.
pub(crate) fn symbol_to_bring<'a>(
    q: &Q,
    symbols: &'a [Arc<LibCopy<ew_schema::SymbolDef>>],
    (entry, def): (Option<&ew_schema::TemplateFn>, Id<ew_schema::FnDef>),
    kind: &ew_schema::RepType,
    grid: ew_units::Grid,
) -> Option<&'a LibCopy<ew_schema::SymbolDef>> {
    let kinds = std::slice::from_ref(kind);
    let symbols = symbols.iter().map(AsRef::as_ref);
    ew_derive::placed_symbol(entry, def, Some(kinds), Some(grid), symbols)
        .filter(|s| s.item.grid == grid && !q.symbols().contains(s.id))
}

/// A library document's printed name for the paste choice card: a part's `<part number> (<manufacturer>)` (the
/// manufacturer as the project holds it, else as `docs` carry it, else left out), a function definition's name as its
/// symbol is named ("Power supply unit, AC to DC"), else the item's key or name, else its kind.
fn copy_title(q: &Q, doc: &LibDocument, docs: &[LibDocument]) -> String {
    if let LibDocument::Fndef(c) = doc
        && let Some(name) = crate::output::starter_function_name(c.id)
    {
        return ew_derive::text_in(&name, ew_derive::print_language(q).as_ref()).to_owned();
    }
    if let LibDocument::Part(c) = doc {
        let mut name = ew_derive::manufacturer_name(q, &c.item.manufacturer);
        if name.is_empty() {
            let id: Id<()> = ew_ids::v5::lib_copy_id(
                c.item.manufacturer.library.as_uuid(),
                c.item.manufacturer.item.as_uuid(),
            );
            name = docs
                .iter()
                .find_map(|d| match d {
                    LibDocument::Manufacturer(m) if m.id.as_uuid() == id.as_uuid() => {
                        Some(m.item.key.as_str().to_owned())
                    }
                    _ => None,
                })
                .unwrap_or_default();
        }
        let number = c.item.part_number.as_str();
        return if name.is_empty() {
            number.to_owned()
        } else {
            format!("{number} ({name})")
        };
    }
    let v = to_value(doc);
    ["key", "name"]
        .into_iter()
        .find_map(|m| match v.get(m) {
            Some(serde_json::Value::String(s)) => Some(s.clone()),
            Some(serde_json::Value::Object(o)) => o.values().find_map(|t| t.as_str().map(str::to_owned)),
            _ => None,
        })
        .unwrap_or_else(|| identity(doc).map(|i| i.0.to_string()).unwrap_or_default())
}

fn ref_text(r: &LibRef) -> String {
    format!("{}/{}@{}", r.library, r.item, r.version_req)
}

/// Kind, copy ID, library, item, version and hash of a library document.
fn identity(doc: &LibDocument) -> Option<(Kind, Uuid, Uuid, Uuid, String, Sha256)> {
    let c = doc.copy_meta()?;
    Some((
        doc.kind()?,
        c.id,
        c.library_id.as_uuid(),
        c.item_id.as_uuid(),
        c.version.to_owned(),
        c.sha256,
    ))
}

/// Why each address profile of `library` that does not render is left out of the profiles at hand (T2), in
/// item order: the notes `ew lib list` shows under the library.
pub fn unreadable_profiles(reg: &library::Registry, library: Uuid) -> Vec<crate::Text> {
    reg.documents(library, Kind::PlcProfile)
        .iter()
        .filter_map(|d| match d {
            LibDocument::PlcProfile(c) => ew_derive::unreadable_profile(&c.item),
            _ => None,
        })
        .collect()
}

/// The held copy of a kind and ID, as a document.
fn held(q: &Q, kind: Kind, copy: Uuid) -> Option<LibDocument> {
    match kind {
        Kind::Part => q
            .parts()
            .get(Id::from_uuid(copy))
            .map(|c| LibDocument::Part((**c).clone())),
        Kind::Symbol => q
            .symbols()
            .get(Id::from_uuid(copy))
            .map(|c| LibDocument::Symbol((**c).clone())),
        Kind::Fndef => q
            .fndefs()
            .get(Id::from_uuid(copy))
            .map(|c| LibDocument::Fndef((**c).clone())),
        Kind::Form => q
            .forms()
            .get(Id::from_uuid(copy))
            .map(|c| LibDocument::Form((**c).clone())),
        Kind::Manufacturer => q
            .manufacturers()
            .get(Id::from_uuid(copy))
            .map(|c| LibDocument::Manufacturer((**c).clone())),
        Kind::Macro => q
            .table::<LibCopy<MacroDef>>()
            .get(Id::from_uuid(copy))
            .map(|c| LibDocument::Macro((**c).clone())),
        Kind::PlcProfile => q
            .plc_profiles()
            .get(Id::from_uuid(copy))
            .map(|c| LibDocument::PlcProfile((**c).clone())),
        _ => None,
    }
}

/// The held copy with this ID, of any kind the session reads.
fn held_any(q: &Q, copy: Uuid) -> Option<LibDocument> {
    [
        Kind::Part,
        Kind::Symbol,
        Kind::Fndef,
        Kind::Form,
        Kind::Manufacturer,
        Kind::Macro,
        Kind::PlcProfile,
    ]
    .into_iter()
    .find_map(|k| held(q, k, copy))
}

/// Every held library copy the session reads (parts, symbols, FnDefs, forms, manufacturers, macros, address
/// profiles), in kind then ID order.
fn held_copies(q: &Q) -> Vec<LibDocument> {
    let mut out: Vec<LibDocument> = Vec::new();
    out.extend(q.parts().iter().map(|(_, c)| LibDocument::Part((**c).clone())));
    out.extend(
        q.symbols()
            .iter()
            .map(|(_, c)| LibDocument::Symbol((**c).clone())),
    );
    out.extend(q.fndefs().iter().map(|(_, c)| LibDocument::Fndef((**c).clone())));
    out.extend(q.forms().iter().map(|(_, c)| LibDocument::Form((**c).clone())));
    out.extend(
        q.manufacturers()
            .iter()
            .map(|(_, c)| LibDocument::Manufacturer((**c).clone())),
    );
    out.extend(
        q.table::<LibCopy<MacroDef>>()
            .iter()
            .map(|(_, c)| LibDocument::Macro((**c).clone())),
    );
    out.extend(
        q.plc_profiles()
            .iter()
            .map(|(_, c)| LibDocument::PlcProfile((**c).clone())),
    );
    out
}

fn to_value(doc: &LibDocument) -> serde_json::Value {
    serde_json::to_value(doc).expect("a library document has a JSON form")
}

/// The devices that use a copy: a part's devices, a FnDef's functions' devices, a symbol's representations' devices,
/// a manufacturer's parts' devices, a macro's devices that its placed instances created; in ID order.
pub(crate) fn where_used(q: &Q, doc: &LibDocument) -> (Vec<Id<Device>>, Vec<Id<Representation>>) {
    let mut devices = BTreeSet::new();
    let mut reps = BTreeSet::new();
    match doc {
        LibDocument::Part(c) => {
            for (id, d) in q.devices().iter() {
                if d.parts.iter().any(|u| u.part.copy == c.id)
                    || q.get::<ew_derive::DevicePartLines>(id)
                        .iter()
                        .any(|l| l.part == c.id)
                {
                    devices.insert(id);
                }
            }
        }
        LibDocument::Manufacturer(c) => {
            let parts: BTreeSet<Id<Part>> = q
                .parts()
                .iter()
                .filter(|(_, p)| {
                    p.item.manufacturer.item.as_uuid() == c.item_id.as_uuid()
                        && p.item.manufacturer.library.as_uuid() == c.library_id.as_uuid()
                })
                .map(|(id, _)| id)
                .collect();
            for (id, d) in q.devices().iter() {
                if d.parts.iter().any(|u| parts.contains(&u.part.copy)) {
                    devices.insert(id);
                }
            }
        }
        LibDocument::Fndef(c) => {
            for (_, f) in q.functions().iter() {
                if f.def == c.id {
                    devices.extend(f.device);
                }
            }
        }
        LibDocument::Symbol(c) => {
            for (id, r) in q.reps().iter() {
                if r.symbol == c.id {
                    reps.insert(id);
                    for f in &r.functions {
                        if let Some(func) = q.functions().get(*f) {
                            devices.extend(func.device);
                        }
                    }
                }
            }
        }
        LibDocument::Macro(c) => {
            for (_, inst) in q.table::<MacroInstance>().iter() {
                if inst.macro_copy == c.id {
                    for (_, made) in &inst.members {
                        let d: Id<Device> = Id::from_uuid(made.as_uuid());
                        if q.devices().get(d).is_some() {
                            devices.insert(d);
                        }
                    }
                }
            }
        }
        _ => {}
    }
    for (id, r) in q.reps().iter() {
        let drawn = r.functions.iter().any(|f| {
            q.functions()
                .get(*f)
                .and_then(|func| func.device)
                .is_some_and(|d| devices.contains(&d))
        });
        if drawn {
            reps.insert(id);
        }
    }
    (devices.into_iter().collect(), reps.into_iter().collect())
}

/// Whether a copy is a local fork: its `meta.source` (an untyped member until doc 07's `ForkOf` is typed) names the
/// item it was forked from (`{"fork_of": …}`).
fn is_fork(doc: &LibDocument) -> bool {
    fn meta<T>(c: &LibCopy<T>, m: impl Fn(&T) -> &ew_schema::ItemMeta) -> bool {
        m(&c.item).fork_of().is_some()
    }
    match doc {
        LibDocument::Part(c) => meta(c, |i| &i.meta),
        LibDocument::Symbol(c) => meta(c, |i| &i.meta),
        LibDocument::Fndef(c) => meta(c, |i| &i.meta),
        LibDocument::Form(c) => meta(c, |i| &i.meta),
        LibDocument::Manufacturer(c) => meta(c, |i| &i.meta),
        LibDocument::PlcProfile(c) => meta(c, |i| &i.meta),
        LibDocument::Macro(c) => meta(c, |i| &i.meta),
        _ => false,
    }
}

fn status_of(doc: &LibDocument) -> ItemStatus {
    match doc {
        LibDocument::Part(c) => c.item.meta.status.clone(),
        LibDocument::Symbol(c) => c.item.meta.status.clone(),
        LibDocument::Fndef(c) => c.item.meta.status.clone(),
        LibDocument::Form(c) => c.item.meta.status.clone(),
        LibDocument::Manufacturer(c) => c.item.meta.status.clone(),
        LibDocument::PlcProfile(c) => c.item.meta.status.clone(),
        LibDocument::Macro(c) => c.item.meta.status.clone(),
        LibDocument::Unknown(_) => ItemStatus::default(),
    }
}

impl Session {
    /// The documents of `refs` with their closures that the project does not hold yet: a held copy with
    /// the same hash is left out; one with another hash is [`ApiError::OtherVersionHeld`].
    pub(crate) fn closure_docs(&self, refs: &[LibRef]) -> Result<Vec<LibDocument>, ApiError> {
        let q = self.query();
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for r in refs {
            let docs = self.libraries().closure(r).map_err(|error| ApiError::Library {
                reference: ref_text(r),
                error,
            })?;
            for doc in docs {
                let Some((kind, copy, _, _, version, sha)) = identity(&doc) else {
                    continue;
                };
                if !seen.insert((kind, copy)) {
                    continue;
                }
                // a macro in a closure (a part's macro links) is carried as before: the command reuses a held copy
                if let Some(h) = held(&q, kind, copy).filter(|_| kind != Kind::Macro) {
                    let (_, _, _, _, held_version, held_sha) = identity(&h).expect("a held copy");
                    if held_sha != sha {
                        return Err(ApiError::OtherVersionHeld {
                            copy,
                            held: held_version,
                            library: version,
                        });
                    }
                    continue;
                }
                out.push(doc);
            }
        }
        Ok(out)
    }

    /// The `library.embed` that a `plc.set_profile` naming `profile` needs first: when no profile at hand
    /// has that name (`id@version` or the ID, without regard to ASCII case) and a library profile of the session's
    /// tiers that renders has, the command that embeds the first such in tier order, so that the command then pins
    /// it; `None` otherwise. A library profile that does not render is left out (T2).
    pub fn profile_embed(&self, profile: &str) -> Option<EmbedLibraryCopies> {
        let q = self.query();
        let copies = q.plc_profiles();
        let at_hand = ew_derive::profiles_at_hand(copies.iter().map(|(_, c)| &**c));
        if ew_derive::address_profile_named(&at_hand, profile).is_some() {
            return None;
        }
        let text = profile.trim();
        let reg = self.libraries();
        let doc = reg
            .libraries()
            .into_iter()
            .flat_map(|l| reg.documents(l.id, Kind::PlcProfile))
            .find(|d| match d {
                LibDocument::PlcProfile(c) => {
                    let pin = &c.item.profile;
                    ew_derive::unreadable_profile(&c.item).is_none()
                        && (format!("{}@{}", pin.id, pin.version).eq_ignore_ascii_case(text)
                            || pin.id.eq_ignore_ascii_case(text))
                }
                _ => false,
            })?;
        Some(EmbedLibraryCopies {
            copies: vec![to_value(&doc)],
        })
    }

    /// The parts of the libraries (the compiled-in generic starter parts, any installed system library, the company
    /// libraries and the person's own, My parts), as library documents with copy metadata, in library then item ID
    /// order. Every place that offers parts (the device browser, a station's catalogue, the Cable form's type list, the
    /// Parts row) lists those the project does not hold after its embedded copies: a part a person made in one project
    /// is offered in the next.
    pub fn library_parts(&self) -> Vec<LibCopy<Part>> {
        let reg = self.libraries();
        reg.libraries()
            .into_iter()
            .flat_map(|l| reg.documents(l.id, Kind::Part))
            .filter_map(|d| match d {
                LibDocument::Part(c) => Some(c),
                _ => None,
            })
            .collect()
    }

    /// The manufacturer a part names, as the picker and the Properties part cell show it, held or not: the
    /// held copy's name, else the library record's name (its key only when it has no name); empty when neither
    /// resolves. The name is the same text before and after the part is embedded, so that a maker group does not
    /// change on placing a part.
    pub fn library_manufacturer(&self, r: &LibRef) -> String {
        let held = ew_derive::manufacturer_name(&self.query(), r);
        if !held.is_empty() {
            return held;
        }
        match self.libraries().resolve(r) {
            Ok(LibDocument::Manufacturer(c)) => {
                let name = c.item.name.neutral_or_first().unwrap_or_default().to_owned();
                if name.is_empty() {
                    c.item.key.as_str().to_owned()
                } else {
                    name
                }
            }
            _ => String::new(),
        }
    }

    /// The reference to the library part whose copy would have ID `copy`, if a library holds one
    /// ([`Session::library_parts`]).
    pub fn library_part_ref(&self, copy: Uuid) -> Option<LibRef> {
        self.library_parts()
            .into_iter()
            .find(|c| c.id.as_uuid() == copy)
            .map(|c| LibRef {
                library: Id::from_uuid(c.library_id.as_uuid()),
                item: Id::from_uuid(c.item_id.as_uuid()),
                version_req: "*".to_owned(),
                extra: ew_schema::Extra::new(),
            })
    }

    /// `library.embed` by reference: resolves each reference with its closure from
    /// [`Session::libraries`] and builds the raw-document command; documents the project holds with the same hash are
    /// left out.
    ///
    /// # Errors
    ///
    /// [`ApiError::Library`] for a reference the libraries do not resolve; [`ApiError::OtherVersionHeld`] for an item
    /// held at another version; [`ApiError::NothingToDo`] when the project holds everything already.
    pub fn embed_command(&self, refs: &[LibRef]) -> Result<AnyCommand, ApiError> {
        let docs = self.closure_docs(refs)?;
        if docs.is_empty() {
            return Err(ApiError::NothingToDo);
        }
        let cmd = EmbedLibraryCopies {
            copies: docs.iter().map(to_value).collect(),
        };
        AnyCommand::of(&cmd).map_err(ApiError::Cmd)
    }

    /// The function definitions the entries of `part` name that the project does not hold and a library has: what a part
    /// the project holds, made in Parts, needs beside it to give a device its functions.
    pub(crate) fn function_docs(&self, part: &Part) -> Vec<LibDocument> {
        let q = self.query();
        let mut seen = BTreeSet::new();
        (part.function_template.iter().map(|t| &t.fndef))
            .filter(|r| {
                let copy: Id<ew_schema::FnDef> =
                    ew_ids::v5::lib_copy_id(r.library.as_uuid(), r.item.as_uuid());
                !q.fndefs().contains(copy) && seen.insert(copy)
            })
            .filter_map(|r| self.libraries().resolve(r).ok())
            .collect()
    }

    /// Every symbol a piece of a part can be drawn with ([`ew_derive::placed_symbol`]): the project's, then those of the
    /// installed libraries, the starter's among them, that it does not hold.
    pub(crate) fn symbols_at_hand(&self, q: &Q) -> Vec<Arc<LibCopy<ew_schema::SymbolDef>>> {
        let reg = self.libraries();
        let library = (reg.libraries().into_iter())
            .flat_map(|l| reg.documents(l.id, Kind::Symbol))
            .filter_map(|d| match d {
                LibDocument::Symbol(s) if !q.symbols().contains(s.id) => Some(Arc::new(s)),
                _ => None,
            });
        (q.symbols().iter())
            .map(|(_, s)| s.clone())
            .chain(library)
            .collect()
    }

    /// The symbols the normaliser `part_functions` draws the functions of `devices` with once their part draws as `part`
    /// does (doc 07 §5.11), where the project holds none: for each normal function, the entry of `part` it would follow
    /// (`ew_derive::part_lay::entry_after`; `of` is the copy `part` is a new version of, else its maker and number
    /// tell) where that entry names another FnDef; its own symbol where it names one
    /// and a library holds it, and for each representation of the function the symbol that draws the entry as its type
    /// on its page's grid ([`symbol_to_bring`]). A part's command carries them (`part.assign`, `library.update`,
    /// `part.edit_copy`).
    pub(crate) fn drawing_docs(&self, part: &Part, of: Option<Uuid>, devices: &[Uuid]) -> Vec<LibDocument> {
        let q = self.query();
        let symbols = self.symbols_at_hand(&q);
        let template = &part.function_template;
        let entry_def = |t: &ew_schema::TemplateFn| -> Id<ew_schema::FnDef> {
            ew_ids::v5::lib_copy_id(t.fndef.library.as_uuid(), t.fndef.item.as_uuid())
        };
        let mut out: Vec<LibDocument> = Vec::new();
        let mut seen: BTreeSet<Uuid> = BTreeSet::new();
        let mut take = |doc: LibDocument, out: &mut Vec<LibDocument>| {
            if let LibDocument::Symbol(s) = &doc
                && !q.symbols().contains(s.id)
                && seen.insert(s.id.as_uuid())
            {
                out.push(doc);
            }
        };
        let defs = |r: &LibRef| self.template_fndef(&q, r);
        for d in devices {
            let Some(device) = q.devices().get(Id::from_uuid(*d)) else {
                continue;
            };
            for f in q.idx().functions_of_device(Id::from_uuid(*d)) {
                let Some(func) = q.functions().get(f) else {
                    continue;
                };
                if func.kind != ew_schema::FunctionKind::Normal {
                    continue;
                }
                let uses = (device.parts.iter()).filter_map(|u| {
                    q.parts()
                        .get(u.part.copy)
                        .map(|p| (u.part.copy, u.added, &p.item))
                });
                let follows =
                    ew_schema::template_entry_of_function(uses, func.added, func.template_entry, |t| {
                        entry_def(t) == func.def
                    });
                let Some((copy, _, was)) = follows else { continue };
                let pairs = (q.parts().get(copy))
                    .filter(|c| of == Some(copy.as_uuid()) || ew_derive::part_lay::is_version_of(c, part))
                    .map(|c| ew_derive::part_lay::pairs(&c.item, part, &defs));
                // A function of another part whose FnDef the part still draws keeps its symbols.
                if pairs.is_none() && template.iter().any(|t| entry_def(t) == func.def) {
                    continue;
                }
                let main = func.role == ew_schema::FnRole::Main;
                let added = func
                    .added
                    .is_some_and(|n| device.parts.iter().any(|u| u.added == Some(n)));
                let Some(n) = ew_derive::part_lay::entry_after(template, pairs.as_deref(), was, main, added)
                    .filter(|n| entry_def(&template[*n]) != func.def)
                else {
                    continue;
                };
                let entry = &template[n];
                // Its own symbol goes along whatever grid it stands on, as in the closure of the part.
                if let Some(doc) = entry
                    .symbol
                    .as_ref()
                    .and_then(|r| self.libraries().resolve(r).ok())
                {
                    take(doc, &mut out);
                }
                let def = entry_def(entry);
                for r in q.idx().reps_of_function(f) {
                    let Some((rep, page)) = q.reps().get(r).and_then(|r| Some((r, q.pages().get(r.page)?)))
                    else {
                        continue;
                    };
                    if let Some(s) =
                        symbol_to_bring(&q, &symbols, (Some(entry), def), &rep.rep_type, page.grid)
                    {
                        take(LibDocument::Symbol(s.clone()), &mut out);
                    }
                }
            }
        }
        out
    }

    /// `part.assign` by reference: resolves the part with its closure (template FnDefs, manufacturer)
    /// and builds the command that embeds what the project lacks and sets the part uses of `devices` by `mode`, with
    /// the symbols that draw the part ([`Session::drawing_docs`]).
    ///
    /// # Errors
    ///
    /// [`ApiError::Library`], [`ApiError::OtherVersionHeld`] as [`Session::embed_command`]; [`ApiError::NotAPart`]
    /// when the reference resolves to another kind.
    pub fn assign_part(
        &self,
        devices: &[Uuid],
        part: &LibRef,
        mode: AssignMode,
        qty: Dec3,
    ) -> Result<AnyCommand, ApiError> {
        let copy: Id<Part> = ew_ids::v5::lib_copy_id(part.library.as_uuid(), part.item.as_uuid());
        let item = self
            .libraries()
            .resolve(part)
            .map_err(|error| ApiError::Library {
                reference: ref_text(part),
                error,
            })?;
        if !matches!(item, LibDocument::Part(_)) {
            return Err(ApiError::NotAPart(copy.as_uuid()));
        }
        let mut docs = self.closure_docs(std::slice::from_ref(part))?;
        // A part that takes another's place may draw its devices anew; one added draws nothing.
        if !matches!(mode, AssignMode::Append)
            && let LibDocument::Part(c) = &item
        {
            docs.extend(self.drawing_docs(&c.item, None, devices));
        }
        let (mode, from, added) = mode.params();
        let cmd = AssignPart {
            devices: devices.iter().map(|d| Id::from_uuid(*d)).collect(),
            part: copy,
            copies: docs.iter().map(to_value).collect(),
            mode,
            from,
            added,
            qty: (qty != Dec3::ONE).then_some(qty),
            variant: None,
            on_rail: Default::default(),
            take_off: Vec::new(),
        };
        AnyCommand::of(&cmd).map_err(ApiError::Cmd)
    }

    /// The library state of every held copy that came from a library, in kind then copy
    /// ID order: a local fork; else the item as [`Session::libraries`] holds it now: missing, deprecated (with its
    /// successor), the held hash (current), or another version (update available, with the class of the change; a
    /// lower library version counts as current). Project-local copies (the project's own items, `library_id` = the
    /// project ID) have no source library and are not listed.
    pub fn library_status(&self) -> Vec<CopyStatus> {
        let q = self.query();
        let project = q.project().id.as_uuid();
        let mut out = Vec::new();
        for doc in held_copies(&q) {
            let Some((kind, copy, library, item, version, sha)) = identity(&doc) else {
                continue;
            };
            let fork = is_fork(&doc);
            if library == project && !fork {
                continue;
            }
            let state = if fork {
                CopyState::LocalFork
            } else {
                let r = LibRef {
                    library: Id::from_uuid(library),
                    item: Id::from_uuid(item),
                    version_req: "*".to_owned(),
                    extra: ew_schema::Extra::new(),
                };
                match self.libraries().resolve(&r) {
                    Err(_) => CopyState::SourceMissing,
                    Ok(lib) => {
                        let (_, _, _, _, lib_version, lib_sha) = identity(&lib).expect("a typed document");
                        if let ItemStatus::Deprecated(d) = status_of(&lib) {
                            CopyState::Deprecated {
                                successor: d.successor,
                            }
                        } else if lib_sha == sha
                            || matches!((semver_core(lib_version.trim()), semver_core(version.trim())), (Some(l), Some(h)) if l < h)
                        {
                            CopyState::Current
                        } else {
                            CopyState::UpdateAvailable {
                                class: classify_update(&doc, &lib).class,
                                version: lib_version,
                            }
                        }
                    }
                }
            };
            let (devices, _) = where_used(&q, &doc);
            out.push(CopyStatus {
                kind,
                copy,
                library,
                item,
                version,
                state,
                devices,
            });
        }
        out
    }

    /// The library copies of a fragment that the project holds in another version, in
    /// fragment order: what makes `edit.paste` refuse without `adapt`. `fragment` is `edit.paste`'s `fragment`
    /// member (`ParsedFragment::params`); a copy that does not read as a library document is left out (the paste
    /// refuses it). Empty when the paste needs no choice.
    pub fn paste_versions(&self, fragment: &serde_json::Value) -> Vec<VersionConflict> {
        let q = self.query();
        let docs: Vec<LibDocument> = fragment
            .get("copies")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| LibDocument::from_value(v.clone()).ok())
            .collect();
        let mut out = Vec::new();
        for doc in &docs {
            let Some((kind, copy, _, _, pasted, sha)) = identity(doc) else {
                continue;
            };
            let Some(h) = held(&q, kind, copy) else {
                continue;
            };
            let (_, _, _, _, held_version, held_sha) = identity(&h).expect("a held copy");
            if held_sha == sha {
                continue;
            }
            let newer = matches!(
                (semver_core(pasted.trim()), semver_core(held_version.trim())),
                (Some(p), Some(h)) if p > h
            );
            out.push(VersionConflict {
                kind,
                copy,
                title: copy_title(&q, &h, &docs),
                held: held_version,
                pasted,
                class: classify_update(doc, &h).class,
                newer,
            });
        }
        out
    }

    /// The plan of "update from library" (doc 07 §4.5, FR-PRT-014): for each held copy, the item as
    /// [`Session::libraries`] holds it now; copies whose hash did not change are left out. The plan carries the
    /// `library.update` command (Bulk: preview and commit it), each copy's class and field diff, the devices and
    /// representations touched, the component BOM rows that change and the printed tags and cross-reference texts
    /// that change, read from a preview of the command on a fork of the current snapshot.
    ///
    /// # Errors
    ///
    /// [`ApiError::NotHeld`] for a copy ID the project does not hold; [`ApiError::Library`] when no library holds the
    /// item; [`ApiError::NothingToDo`] when every copy is current; [`ApiError::Cmd`] when the command is refused (a
    /// downgrade, a connected CP left unmapped).
    pub fn update_from_library(&self, copies: &[Uuid], cp_maps: &[CpMap]) -> Result<UpdatePlan, ApiError> {
        let q = self.query();
        let mut updates: Vec<Update> = Vec::new();
        let mut embed: Vec<LibDocument> = Vec::new();
        let mut embed_seen: BTreeSet<Uuid> = BTreeSet::new();
        for copy in copies {
            let held_doc = held_any(&q, *copy).ok_or(ApiError::NotHeld(*copy))?;
            let (_, _, library, item, _, sha) = identity(&held_doc).expect("a held copy");
            let r = LibRef {
                library: Id::from_uuid(library),
                item: Id::from_uuid(item),
                version_req: "*".to_owned(),
                extra: ew_schema::Extra::new(),
            };
            let lib = self.libraries().resolve(&r).map_err(|error| ApiError::Library {
                reference: ref_text(&r),
                error,
            })?;
            let (_, _, _, _, _, lib_sha) = identity(&lib).expect("a typed document");
            if lib_sha == sha {
                continue;
            }
            // The new version's closure that the project does not hold travels with the update.
            for d in self
                .libraries()
                .closure(&r)
                .unwrap_or_default()
                .into_iter()
                .skip(1)
            {
                let Some((kind, id, ..)) = identity(&d) else {
                    continue;
                };
                // a part's macro links are not what its update needs
                if kind != Kind::Macro && held_any(&q, id).is_none() && embed_seen.insert(id) {
                    embed.push(d);
                }
            }
            updates.push(self.laid_update(&q, held_doc, lib, cp_maps));
        }
        self.update_plan(&q, updates, &embed, (&[], Vec::new()), cp_maps)?
            .accepted()
    }

    /// The plan of "update the project's copy" from documents: as
    /// [`Session::update_from_library`], with the new versions taken from `docs` (a pasted fragment's copies) instead
    /// of the installed libraries. A document the project holds with another hash is updated to it; one it holds with
    /// the same hash is left out; one it does not hold travels in the command's `embed` when an updated document names
    /// it (its manufacturer or template FnDefs, a symbol's FnDef), else it is left for the paste to embed.
    ///
    /// # Errors
    ///
    /// [`ApiError::NothingToDo`] when the project holds no document of `docs` in another version; [`ApiError::Cmd`]
    /// when the command is refused (a downgrade, a connected CP left unmapped).
    pub fn update_from_documents(
        &self,
        docs: &[LibDocument],
        cp_maps: &[CpMap],
    ) -> Result<UpdatePlan, ApiError> {
        self.update_keeping((docs, &BTreeMap::new()), &[], &[], cp_maps)?
            .accepted()
    }

    /// [`Session::update_from_documents`] that also keeps parts in My parts (doc 07 §3.1): the copies `forced` (among
    /// `docs`, the parts kept) come into the project with what they name, and each of the project's copies `keep`
    /// names moves its uses to its kept copy in the same step. A change the project refuses is a plan with
    /// [`UpdatePlan::refused`], so that Save can say it before anything is written. `laid` is what the lay of a part of
    /// `docs` that was laid before says, by its copy.
    pub(crate) fn update_keeping(
        &self,
        (docs, laid): (&[LibDocument], &BTreeMap<Uuid, Lines>),
        forced: &[Uuid],
        keep: &[(Uuid, Uuid)],
        cp_maps: &[CpMap],
    ) -> Result<UpdatePlan, ApiError> {
        let q = self.query();
        let mut updates: Vec<Update> = Vec::new();
        let mut lacking: Vec<LibDocument> = Vec::new();
        for doc in docs {
            let Some((kind, copy, _, _, _, sha)) = identity(doc) else {
                continue;
            };
            match held(&q, kind, copy) {
                Some(h) if identity(&h).is_some_and(|i| i.5 != sha) => {
                    let mut update = self.laid_update(&q, h, doc.clone(), cp_maps);
                    if let Some(said) = laid.get(&copy) {
                        update.lines = said.clone();
                    }
                    updates.push(update);
                }
                Some(_) => {}
                None if kind != Kind::Macro => lacking.push(doc.clone()),
                None => {}
            }
        }
        // What the new versions name, and in turn what a lacking document they name names (an end plate's maker).
        let mut named: BTreeSet<Uuid> = updates.iter().flat_map(|u| named_items(&u.new)).collect();
        named.extend(forced.iter().copied());
        let is_named = |d: &LibDocument, named: &BTreeSet<Uuid>| {
            identity(d).is_some_and(|(_, c, ..)| named.contains(&c))
        };
        loop {
            let more: Vec<Uuid> = (lacking.iter())
                .filter(|d| is_named(d, &named))
                .flat_map(named_items)
                .filter(|c| !named.contains(c))
                .collect();
            if more.is_empty() {
                break;
            }
            named.extend(more);
        }
        let mut embed: Vec<LibDocument> = lacking.into_iter().filter(|d| is_named(d, &named)).collect();
        let kept = self.lay_kept(&mut embed, keep);
        self.update_plan(&q, updates, &embed, (keep, kept), cp_maps)
    }

    /// The copy `held` and the document `new` it becomes: a part laid over it as a person's word, whose pieces with
    /// something attached to a pin they would lose stay whole. A pin `cp_maps` gives another place is not lost.
    fn laid_update(&self, q: &Q, held: LibDocument, new: LibDocument, cp_maps: &[CpMap]) -> Update {
        let (LibDocument::Part(h), LibDocument::Part(n)) = (&held, &new) else {
            return Update {
                held,
                new,
                lines: Lines::default(),
            };
        };
        let mapped: Vec<u16> = (cp_maps.iter())
            .filter(|m| m.copy == h.id.as_uuid())
            .flat_map(|m| m.map.iter().map(|(old, _)| *old))
            .collect();
        let (item, lines) = self.put_over(q, h, &n.item, (Word::Person, &mapped));
        let new = if item == n.item {
            new
        } else {
            LibDocument::Part(crate::part_new::finish(
                LibCopy { item, ..n.clone() },
                LibDocument::Part,
            ))
        };
        Update { held, new, lines }
    }

    /// Lays each part of `docs` that takes the uses of a copy of the project (`keep`: the copy, the kept one) over that
    /// copy, as an update lays one, with what stays in words.
    pub(crate) fn lay_kept(&self, docs: &mut [LibDocument], keep: &[(Uuid, Uuid)]) -> Vec<ew_l10n::Text> {
        let q = self.query();
        let mut lines = Vec::new();
        for (from, to) in keep {
            let held = q.parts().get(Id::from_uuid(*from)).map(|c| (**c).clone());
            let doc = docs.iter_mut().find(|d| identity(d).is_some_and(|i| i.1 == *to));
            if let (Some(held), Some(doc)) = (held, doc) {
                let update = self.laid_update(&q, LibDocument::Part(held), doc.clone(), &[]);
                *doc = update.new;
                lines.extend(update.lines.stays);
            }
        }
        lines
    }

    /// [`Session::update_from_documents`] with the copies of a pasted fragment (`edit.paste`'s `fragment` member, as
    /// [`Session::paste_versions`] reads it): "Update the project's copy" for a front end that holds the
    /// fragment as JSON. A copy that does not read as a library document is left out.
    ///
    /// # Errors
    ///
    /// As [`Session::update_from_documents`].
    pub fn paste_update(&self, fragment: &serde_json::Value) -> Result<UpdatePlan, ApiError> {
        let docs: Vec<LibDocument> = fragment
            .get("copies")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| LibDocument::from_value(v.clone()).ok())
            .collect();
        self.update_from_documents(&docs, &[])
    }

    /// The update plan of the updates (held copy, new version) with the closure documents `embed`: the
    /// `library.update` command, each copy's class and field diff, and what a preview on a throwaway engine changes; a
    /// command the preview refuses gives the plan with [`UpdatePlan::refused`] and nothing read from a preview.
    fn update_plan(
        &self,
        q: &Q,
        updates: Vec<Update>,
        embed: &[LibDocument],
        (keep, mut stays): (&[(Uuid, Uuid)], Vec<ew_l10n::Text>),
        cp_maps: &[CpMap],
    ) -> Result<UpdatePlan, ApiError> {
        let mut docs = Vec::new();
        let mut plan_copies = Vec::new();
        let mut devices = BTreeSet::new();
        let mut reps = BTreeSet::new();
        let mut redraw = Vec::new();
        // The symbols a part that draws otherwise now draws its devices with, where the project lacks them.
        let mut embed: Vec<LibDocument> = embed.to_vec();
        for Update {
            held: held_doc,
            new: lib,
            lines,
        } in updates
        {
            // Nothing but what stays: the copy is as it was.
            if item_json(&held_doc) == item_json(&lib) {
                stays.extend(lines.stays);
                continue;
            }
            let (kind, copy, _, _, from, _) = identity(&held_doc).expect("a held copy");
            // A part whose box was arranged anew draws its boxes anew.
            if let (LibDocument::Part(before), LibDocument::Part(after)) = (&held_doc, &lib) {
                redraw.extend(self.box_redraws(copy, &before.item, &after.item));
            }
            let (_, _, _, _, to, _) = identity(&lib).expect("a typed document");
            let diff = classify_update(&held_doc, &lib);
            let (d, rp) = where_used(q, &held_doc);
            if let LibDocument::Part(after) = &lib {
                let users: Vec<Uuid> = d.iter().map(|d| d.as_uuid()).collect();
                for doc in self.drawing_docs(&after.item, Some(copy), &users) {
                    if !embed
                        .iter()
                        .any(|e| identity(e).map(|i| i.1) == identity(&doc).map(|i| i.1))
                    {
                        embed.push(doc);
                    }
                }
            }
            devices.extend(d);
            reps.extend(rp);
            let major_reasons: Vec<String> = diff.major_reasons.iter().map(crate::Text::english).collect();
            let mut summary = self.copy_changes(q, &held_doc, &lib, &diff, &lines);
            summary.extend(lines.laid);
            summary.extend(lines.stays.iter().cloned());
            stays.extend(lines.stays);
            plan_copies.push(CopyUpdate {
                kind,
                copy,
                title: copy_title(q, &held_doc, &[]),
                from,
                to,
                class: diff.class,
                fields: diff.fields,
                major_reasons,
                summary,
            });
            docs.push(lib);
        }
        if docs.is_empty() {
            return Err(if stays.is_empty() {
                ApiError::NothingToDo
            } else {
                ApiError::InUse(stays)
            });
        }
        let cmd = UpdateLibraryCopies {
            copies: docs.iter().map(to_value).collect(),
            cp_maps: cp_maps
                .iter()
                .map(|m| ew_commands::commands::CpMapParam {
                    copy: Id::from_uuid(m.copy),
                    map: m.map.iter().map(|(a, b)| [*a, *b]).collect(),
                })
                .collect(),
            embed: embed.iter().map(to_value).collect(),
            redraw,
            keep: keep
                .iter()
                .map(|(from, to)| ew_commands::commands::KeptCopy {
                    from: Id::from_uuid(*from),
                    to: Id::from_uuid(*to),
                })
                .collect(),
        };
        let command = AnyCommand::of(&cmd).map_err(ApiError::Cmd)?;
        // the preview on a throwaway engine over the current snapshot (the session's engine is not touched)
        let model = self.world().model.clone();
        let mut engine = ew_commands::Engine::new(
            model,
            ew_commands::EngineOptions {
                prevent: Some(Box::new(crate::ShippedPrevent)),
                ..ew_commands::EngineOptions::default()
            },
        );
        let preview = match engine.preview(&command) {
            Ok(preview) => preview,
            Err(e) => {
                let devices: Vec<Id<Device>> = devices.into_iter().collect();
                return Ok(UpdatePlan {
                    command,
                    copies: plan_copies,
                    device_tags: tags_of(q, &devices),
                    devices,
                    representations: reps.into_iter().collect(),
                    bom_removed: Vec::new(),
                    bom_added: Vec::new(),
                    bom_changed: Vec::new(),
                    lost: Vec::new(),
                    boxes: Vec::new(),
                    undrawn: Vec::new(),
                    symbols: Vec::new(),
                    own_symbols: Vec::new(),
                    derived: DerivedDiff::default(),
                    drawn: Vec::new(),
                    kept: Vec::new(),
                    added_kept: Vec::new(),
                    stays,
                    pins: Vec::new(),
                    cabinet: Vec::new(),
                    rail: Vec::new(),
                    moves: false,
                    keeps: false,
                    refused: Some(e),
                });
            }
        };
        let after = self.query_over(preview.candidate());
        let derived = ew_commands::derived_diff(q, &after);
        let (bom_removed, bom_added, bom_changed) = crate::part_editor::bom_changes(q, &after);
        let lost = crate::part_editor::lost_sockets(q, &after);
        let boxes = crate::part_editor::redrawn_boxes(q, &after);
        let symbols = crate::part_editor::redrawn_symbols(q, &after);
        let own_symbols = crate::part_editor::own_symbol_gaps(q, &after);
        let users: Vec<Id<Device>> = devices.iter().copied().collect();
        let undrawn = crate::part_editor::undrawn_pins(q, &after, &users);
        let (drawn, kept) = self.drawn_changes(q, &after, &preview, &users);
        let pins = crate::part_editor::pin_changes(q, &after, &users);
        let added_kept = crate::part_replace::added_kept(q, &after, &users);
        let (cabinet, rail, moves, keeps) =
            crate::part_replace::cabinet_changes(q, &after, &preview.outcome().notices, &users);
        let devices: Vec<Id<Device>> = devices.into_iter().collect();
        Ok(UpdatePlan {
            command,
            copies: plan_copies,
            device_tags: tags_of(q, &devices),
            devices,
            representations: reps.into_iter().collect(),
            bom_removed,
            bom_added,
            bom_changed,
            lost,
            boxes,
            undrawn,
            symbols,
            own_symbols,
            derived,
            drawn,
            kept,
            added_kept,
            stays,
            pins,
            cabinet,
            rail,
            moves,
            keeps,
            refused: None,
        })
    }
}

/// The printed tags of `devices` in natural order, each once (`-X1011`).
fn tags_of(q: &Q, devices: &[Id<Device>]) -> Vec<String> {
    let mut tags: Vec<String> = devices
        .iter()
        .filter_map(|&d| q.devices().get(d).map(|_| ew_derive::short_tag(q, d)))
        .filter(|t| !t.is_empty())
        .collect();
    tags.sort_by(|a, b| ew_mltext::natural_cmp(a, b));
    tags.dedup();
    tags
}

/// The item of a library document as JSON, as the field diff reads it (`classify_update`); null for a kind it does not
/// know.
fn item_json(doc: &LibDocument) -> serde_json::Value {
    let json = match doc {
        LibDocument::Part(c) => serde_json::to_value(&c.item),
        LibDocument::Symbol(c) => serde_json::to_value(&c.item),
        LibDocument::Fndef(c) => serde_json::to_value(&c.item),
        LibDocument::Form(c) => serde_json::to_value(&c.item),
        LibDocument::Macro(c) => serde_json::to_value(&c.item),
        LibDocument::Manufacturer(c) => serde_json::to_value(&c.item),
        LibDocument::PlcProfile(c) => serde_json::to_value(&c.item),
        LibDocument::Unknown(_) => Ok(serde_json::Value::Null),
    };
    json.unwrap_or(serde_json::Value::Null)
}

/// The value at `path` (members joined by `.`) of `v`; `None` where a member is absent or null.
pub(crate) fn at<'a>(v: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    path.split('.')
        .try_fold(v, |v, m| v.get(m))
        .filter(|v| !v.is_null())
}

/// `v` without the member at `path` (`mech.width`, `cp_pattern[].csa_min`: in every item of the list).
fn strip(v: &mut serde_json::Value, path: &str) {
    match path.split_once("[].") {
        Some((list, rest)) => {
            if let Some(serde_json::Value::Array(items)) = path_mut(v, list) {
                for item in items {
                    strip(item, rest);
                }
            }
        }
        None => {
            let (parent, last) = path.rsplit_once('.').map_or((None, path), |(p, l)| (Some(p), l));
            let target = match parent {
                Some(p) => path_mut(v, p),
                None => Some(v),
            };
            if let Some(serde_json::Value::Object(m)) = target {
                m.remove(last);
            }
        }
    }
}

/// The member at `path` of `v`, to change.
fn path_mut<'a>(v: &'a mut serde_json::Value, path: &str) -> Option<&'a mut serde_json::Value> {
    path.split('.').try_fold(v, |v, m| v.get_mut(m))
}

/// `v` with what holds nothing left out: a null, an empty object, and an empty object in a list, all the way down; what
/// is left of a member once its declared values are taken out is its other data.
fn bare(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(m) => {
            for x in m.values_mut() {
                bare(x);
            }
            m.retain(|_, x| !x.is_null() && !matches!(x, serde_json::Value::Object(o) if o.is_empty()));
        }
        serde_json::Value::Array(items) => {
            for x in items.iter_mut() {
                bare(x);
            }
            items.retain(|x| !matches!(x, serde_json::Value::Object(o) if o.is_empty()));
        }
        _ => {}
    }
}

/// A copy's pins by their place, each its item, where a person names them (a part's `cp_pattern`, a function
/// definition's `cps`), with the list's member; `None` for a kind whose pins have no names (a symbol's are its function
/// definition's places).
fn named_pins(
    doc: &LibDocument,
) -> Option<(&'static str, std::collections::BTreeMap<u64, serde_json::Value>)> {
    let (member, items) = match doc {
        LibDocument::Part(c) => ("cp_pattern", serde_json::to_value(&c.item.cp_pattern).ok()?),
        LibDocument::Fndef(c) => ("cps", serde_json::to_value(&c.item.cps).ok()?),
        _ => return None,
    };
    let pins = items
        .as_array()?
        .iter()
        .filter_map(|i| Some((i.get("idx")?.as_u64()?, i.clone())))
        .collect();
    Some((member, pins))
}

/// The pins of a function definition that it joins inside, as pairs of places; none for another kind.
fn joined_pins(doc: &LibDocument) -> BTreeSet<(u16, u16)> {
    let LibDocument::Fndef(c) = doc else {
        return BTreeSet::new();
    };
    let joins = c.item.internal.iter();
    joins
        .filter(|l| l.kind == ew_schema::InternalKind::Short)
        .map(|l| (l.a.min(l.b), l.a.max(l.b)))
        .collect()
}

/// A pin as a person named it: its designation, else its place ("3 (no name)").
fn pin_words(item: &serde_json::Value) -> ew_l10n::Text {
    match item
        .get("designation")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
    {
        Some(name) if !name.is_empty() => ew_l10n::Text::bare(name.to_owned()),
        _ => text!(
            "library-diff-pin-unnamed",
            item.get("idx").map(ToString::to_string).unwrap_or_default()
        ),
    }
}

/// The declared fields of a part (`ew_derive::part_fields`) that are one value each: no list's item member, no technical
/// value (those are said by their key), and none another declared field lies under.
fn part_value_fields() -> impl Iterator<Item = &'static ew_derive::part_fields::PartField> {
    use ew_derive::part_fields::PART_FIELDS;
    PART_FIELDS.iter().filter(|f| {
        !f.path.contains('[')
            && !f.path.starts_with("tech_data")
            && !PART_FIELDS.iter().any(|g| {
                g.path != f.path
                    && g.path
                        .strip_prefix(f.path)
                        .is_some_and(|rest| rest.starts_with('.') || rest.starts_with('['))
            })
    })
}

/// The places of the pins of a part in its `lib/` JSON form.
fn pin_places(part: &serde_json::Value) -> BTreeSet<u64> {
    let pins = part.get("cp_pattern").and_then(serde_json::Value::as_array);
    (pins.into_iter().flatten())
        .filter_map(|p| p["idx"].as_u64())
        .collect()
}

/// The declared columns of a part's lists (`accessories[].qty`) as (list, member, field), the pins' and the technical
/// values' aside, which are said by their pin and by their key.
fn part_list_fields() -> impl Iterator<
    Item = (
        &'static str,
        &'static str,
        &'static ew_derive::part_fields::PartField,
    ),
> {
    ew_derive::part_fields::PART_FIELDS.iter().filter_map(|f| {
        let (list, member) = f.path.split_once("[].")?;
        (list != "cp_pattern" && list != "tech_data" && !member.contains('[')).then_some((list, member, f))
    })
}

impl Session {
    /// The words of value `v` of the part member at `path` as the Parts form shows it ([`Session::member_text`]), in
    /// the window's language where it is a word: "not given" where there is none, "yes" and "no"; the maker by its name.
    fn value_words(&self, q: &Q, path: &str, v: Option<&serde_json::Value>) -> ew_l10n::Text {
        match v {
            None => text!("library-diff-value-none"),
            Some(serde_json::Value::Bool(true)) => text!("library-diff-value-yes"),
            Some(serde_json::Value::Bool(false)) => text!("library-diff-value-no"),
            Some(v) if path == "manufacturer" => serde_json::from_value::<ew_schema::LibRef>(v.clone())
                .map(|r| ew_derive::manufacturer_name(q, &r))
                .ok()
                .filter(|n| !n.is_empty())
                .map_or_else(|| text!("library-diff-value-none"), ew_l10n::Text::bare),
            Some(v) => match self.member_text(q, path, v) {
                t if t.is_empty() => text!("library-diff-value-none"),
                t => ew_l10n::Text::bare(t),
            },
        }
    }

    /// What changes in one copy, one line per thing, by one rule (doc 07 §4.5, the field diff per copy): each pin by its
    /// name ([`pin_words`]: added, gone, renamed, and each declared value of it that changes), each declared value of a
    /// part by its word in the part fields' declaration and its text as the Parts form shows it, a technical value by
    /// its word or its key, a list's row by its column's word and its place; the pins a function definition joins
    /// inside; then how many other values change ("2 other values change too"), never by a member's path: a value
    /// whose words stay the same while its file's differs is no change a person sees and is not listed, one that has
    /// no words before nor after is counted with them; then why the change is major, but for a pin renamed or gone, which its pin's line says already, and for
    /// a part's pieces, which their rows and the drawing's line say. What `lines` says already of a pin is not said twice.
    fn copy_changes(
        &self,
        q: &Q,
        held: &LibDocument,
        lib: &LibDocument,
        diff: &ew_commands::commands::CopyDiff,
        lines: &Lines,
    ) -> Vec<ew_l10n::Text> {
        use ew_derive::part_fields::{word, word_in};
        let (mut before, mut after) = (item_json(held), item_json(lib));
        let mut out = Vec::new();
        let mut said: Vec<String> = Vec::new();
        // The values that change without words for them, counted at the end.
        let mut unworded = 0usize;
        let none = text!("library-diff-value-none");
        // A change of `a` to `b` in words: none where the words stay the same, counted where there are none.
        let mut worded = |a: ew_l10n::Text, b: ew_l10n::Text| {
            if a != b {
                return Some((a, b));
            }
            if a == none {
                unworded += 1;
            }
            None
        };
        let said_by_a_lay = |pin: &serde_json::Value| {
            let name = pin.get("designation").and_then(serde_json::Value::as_str);
            name.is_some_and(|n| lines.pins.iter().any(|p| p == n))
        };
        // The pins, by their place.
        let pins = named_pins(held).zip(named_pins(lib));
        if let Some(((member, old), (_, new))) = &pins {
            let part = matches!(held, LibDocument::Part(_));
            for (idx, n) in new {
                let Some(o) = old.get(idx) else {
                    if said_by_a_lay(n) {
                        continue;
                    }
                    out.push(text!("library-diff-cp-added", pin_words(n)));
                    continue;
                };
                if o.get("designation") != n.get("designation") {
                    out.push(text!(
                        "library-diff-cp-designation",
                        pin_words(o),
                        n.get("designation")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or_default()
                            .to_owned()
                    ));
                }
                let columns = ew_derive::part_fields::PART_FIELDS
                    .iter()
                    .filter(|_| part)
                    .filter_map(|f| Some((f.path.strip_prefix("cp_pattern[].")?, f)))
                    .filter(|(m, _)| !matches!(*m, "idx" | "designation"));
                for (m, f) in columns {
                    let (a, b) = (at(o, m), at(n, m));
                    if a != b
                        && let Some((a, b)) =
                            worded(self.value_words(q, f.path, a), self.value_words(q, f.path, b))
                    {
                        out.push(text!(
                            "library-diff-pin-field",
                            pin_words(n),
                            word_in(f.word),
                            a,
                            b
                        ));
                    }
                }
            }
            for (idx, o) in old {
                if !new.contains_key(idx) && !said_by_a_lay(o) {
                    out.push(text!("library-diff-cp-removed", pin_words(o)));
                }
            }
            said.push(format!("{member}[].idx"));
            said.push(format!("{member}[].designation"));
            if part {
                said.extend(
                    ew_derive::part_fields::PART_FIELDS
                        .iter()
                        .filter(|f| f.path.starts_with("cp_pattern[]."))
                        .map(|f| f.path.to_owned()),
                );
            }
        }
        if let (LibDocument::Part(_), LibDocument::Part(_)) = (held, lib) {
            // Each declared value of the part.
            for f in part_value_fields() {
                let (a, b) = (at(&before, f.path), at(&after, f.path));
                if a != b
                    && let Some((a, b)) =
                        worded(self.value_words(q, f.path, a), self.value_words(q, f.path, b))
                {
                    out.push(text!("library-diff-field", word(f.word), a, b));
                }
                said.push(f.path.to_owned());
            }
            // What it is drawn as, whole: a piece by its name and the symbol chosen for it.
            if let (LibDocument::Part(o), LibDocument::Part(n)) = (held, lib)
                && !lines.say_the_pieces(&o.item, &n.item)
            {
                out.extend(crate::part_pieces::redrawn(Some(self), &o.item, &n.item));
            }
            said.extend(["fndef", "symbol", "cps"].map(|m| format!("function_template[].{m}")));
            // Where a part's data came from is nothing a person reads.
            said.push("meta".to_owned());
            if lines.described {
                said.push("cp_pattern".to_owned());
            }
            // Each declared column of a list, row by row.
            for (list, member, f) in part_list_fields() {
                if said.iter().any(|s| s == f.path) {
                    continue;
                }
                let rows = |v: &serde_json::Value| at(v, list).and_then(serde_json::Value::as_array).cloned();
                let (a, b) = (
                    rows(&before).unwrap_or_default(),
                    rows(&after).unwrap_or_default(),
                );
                for row in 0..a.len().max(b.len()) {
                    let (x, y) = (
                        a.get(row).and_then(|i| at(i, member)),
                        b.get(row).and_then(|i| at(i, member)),
                    );
                    if x != y
                        && let Some((x, y)) =
                            worded(self.value_words(q, f.path, x), self.value_words(q, f.path, y))
                    {
                        out.push(text!(
                            "library-diff-row-field",
                            word(f.word),
                            (row + 1).to_string(),
                            x,
                            y
                        ));
                    }
                }
                said.push(f.path.to_owned());
            }
            // The technical values, by their key, as the lists read them (a valve's coil voltage from its coil, not
            // said gone where a newer copy holds it there alone).
            if let (LibDocument::Part(o), LibDocument::Part(n)) = (held, lib) {
                let values = |p: &ew_schema::Part| -> std::collections::BTreeMap<String, String> {
                    ew_derive::part_values(p)
                        .iter()
                        .map(|(k, v)| (k.clone(), crate::part_editor::tech_text(v)))
                        .collect()
                };
                let (a, b) = (values(&o.item), values(&n.item));
                for key in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
                    let (x, y) = (a.get(key), b.get(key));
                    if x != y {
                        let named = ew_derive::part_fields::tech_word(key);
                        let words = |t: Option<&String>| {
                            t.filter(|t| !t.is_empty()).map_or_else(
                                || text!("library-diff-value-none"),
                                |t| ew_l10n::Text::bare(t.clone()),
                            )
                        };
                        out.push(text!("library-diff-field", named, words(x), words(y)));
                    }
                }
                said.push("tech_data".to_owned());
            }
        }
        // The pins a function definition joins inside, or joins no longer: what is wired to them is one point, or two.
        let (joined, joins) = (joined_pins(held), joined_pins(lib));
        for (one, new) in [(&joined, false), (&joins, true)] {
            for pair in one.iter().filter(|p| !(joined.contains(p) && joins.contains(p))) {
                let Some((_, pins)) = named_pins(if new { lib } else { held }) else {
                    continue;
                };
                let name = |i: u16| pins.get(&u64::from(i)).map(pin_words);
                if let (Some(a), Some(b)) = (name(pair.0), name(pair.1)) {
                    out.push(match (new, a == b) {
                        (true, true) => text!("library-diff-joined-alike", a),
                        (true, false) => text!("library-diff-joined", a, b),
                        (false, true) => text!("library-diff-parted-alike", a),
                        (false, false) => text!("library-diff-parted", a, b),
                    });
                }
            }
        }
        for v in [&mut before, &mut after] {
            if let Some(serde_json::Value::Array(links)) = v.get_mut("internal") {
                links.retain(|l| l.get("kind").and_then(serde_json::Value::as_str) != Some("short"));
                if links.is_empty() {
                    strip(v, "internal");
                }
            }
        }
        // A pin that comes or goes is said whole.
        let (a, b) = (pin_places(&before), pin_places(&after));
        for v in [&mut before, &mut after] {
            if let Some(serde_json::Value::Array(pins)) = v.get_mut("cp_pattern") {
                pins.retain(|p| {
                    p["idx"]
                        .as_u64()
                        .is_some_and(|i| a.contains(&i) && b.contains(&i))
                });
                if pins.is_empty() {
                    strip(v, "cp_pattern");
                }
            }
        }
        // What else changes, by its members.
        for path in &said {
            strip(&mut before, path);
            strip(&mut after, path);
        }
        bare(&mut before);
        bare(&mut after);
        let other = unworded
            + diff
                .fields
                .iter()
                .filter(|f| before.get(&f.member) != after.get(&f.member))
                .count();
        if other > 0 {
            out.push(crate::package::counted(key!("library-diff-other"), other));
        }
        // A pin's reason is said by the pin's line; a part's pieces by their rows and the drawing's line.
        let said_by_line = |r: &ew_l10n::Text| {
            pins.is_some() && matches!(r.key(), "refusal-major-cp-designation" | "refusal-major-cp-gone")
                || matches!(held, LibDocument::Part(_)) && r.key() == "refusal-major-template"
        };
        out.extend(diff.major_reasons.iter().filter(|r| !said_by_line(r)).cloned());
        out
    }
}
