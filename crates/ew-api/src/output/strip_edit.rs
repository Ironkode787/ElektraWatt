// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The strip editor's door below the shell: [`Session::strip_edit`]
//! compiles one strip gesture into one command, and [`Session::strip_edits`] several cell gestures into one.
//!
//! - **Group labels**: setting the label L on terminals E of a strip rewrites `strip.groups`: every group that
//!   covers a member of E splits into the parts of its range without E's sequence numbers (each keeps its label and
//!   unknown members; a part covering no terminal is dropped); the other groups stay verbatim; for a non-empty L, each
//!   run of E consecutive in the strip's terminal order becomes a group L, merged with a directly adjacent part
//!   labelled L that has no unknown members; the list is sorted by `from_seq` (stable). An empty L only removes.
//! - **Bridge parts**: the part of the bridge group of each terminal at its level is set on the group's carrier
//!   (`overrides.wire_part`), the part text resolved among the `accessory` parts; an empty text clears it.
//! - **Accessories**: one `fields.set` of `strip.accessories` per strip, kept sorted by `after_seq` (stable);
//!   an accessory's part text is resolved among the part kinds of its kind ([`accessory_part_kinds`]), and offered
//!   by what the part says it is ([`said_as`]). A person adds the four kinds of a piece at its place
//!   ([`ACCESSORY_KINDS`]); the end brackets are the rail's, and the strip only
//!   chooses their part (doc 12 §3.4): a choice where its terminals declare a bracket, else its one bracket entry.
//! - **Insert and move**: one `terminal.insert` (the reference terminal's function definition and part uses,
//!   the next free whole-number designations, a block of its part's levels each with the next number) or one
//!   `terminal.move`.
//!
//! Several field edits are applied in order to working copies of the values they touch and compile to one
//! `fields.set` when every target gets the same (kind, path, value), else one `fields.set_many` with one entry per
//! (kind, path, value) in the order of first appearance. Every order is named (NFR-REL-07).

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{MainFunction, Q, short_tag};
use ew_ids::Id;
use ew_mltext::MlText;
use ew_schema::{AccessoryKind, AnyId, Device, FnDef, LibDocument, Part, PartKind, Terminal, TerminalGroup};
use serde_json::{Value, json};

use super::fields::{FieldChoice, ParseCx, PartCopyText, PartMiss, find_part, part_order};
use super::navigators::Uuid;
use super::properties::SheetCx;
use crate::commands::{
    DesignateTerminals, InsertTerminals, KindName, MoveTerminals, SetFields, SetManyFields,
    TerminalDesignation,
};
use crate::{AnyCommand, CmdError, DynCommand, Session};
use ew_commands::commands::numbers_there;

/// The strip-editor columns whose cells compile through [`Session::strip_edit`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum StripCell {
    /// A terminal's group label.
    Group,
    /// A terminal's bridge part.
    BridgePart,
    /// An accessory's part; a terminal's variant (its part's own number or a variant's).
    AccessoryPart,
}

/// The strips a pasted copy's terminals can go on with ([`Session::strips_to_go_on`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GoesOn {
    /// The strips, each the fragment's and the project's.
    pub strips: Vec<Uuid>,
    /// Whether they have a terminal on the page, so that a paste proposes them.
    pub here: bool,
    /// What the copied terminals are called there (`-X1021:4`).
    pub terminals: Vec<String>,
    /// The same with each strip named once: `-X1021:4, 5, 6`.
    pub words: String,
}

/// One strip gesture.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StripEdit {
    /// The group label `label` on `terminals`; `""` removes them from every group.
    GroupLabel {
        /// The terminal devices.
        terminals: Vec<Uuid>,
        /// The label.
        label: String,
    },
    /// The part of the bridges of `terminals`; `""` clears it.
    BridgePart {
        /// The terminal devices, each with the level whose bridge is meant (1 for a terminal of one level).
        terminals: Vec<(Uuid, u8)>,
        /// The part text.
        part: String,
    },
    /// The part of accessory `index` of `strip`.
    AccessoryPart {
        /// The strip device.
        strip: Uuid,
        /// The index in `Strip.accessories`.
        index: u32,
        /// The part text.
        part: String,
    },
    /// A new accessory of `kind` after terminal sequence `after_seq` (after the accessories already there). An end
    /// bracket is refused: a strip's brackets come from its rail (doc 12 §3.4), their part chosen on an End bracket
    /// row ([`StripEdit::Choice`]).
    AddAccessory {
        /// The strip device.
        strip: Uuid,
        /// The sequence number it follows.
        after_seq: u32,
        /// The kind's word ([`ACCESSORY_KINDS`]).
        kind: String,
        /// The part text; `None`: the one project part copy of the kind's part kinds.
        part: Option<String>,
    },
    /// The variant of the part of `terminal`: a variant's words or key; the part's own number or `""` clears it.
    Variant {
        /// The terminal device.
        terminal: Uuid,
        /// The text.
        text: String,
    },
    /// The strip's choice of the accessory `of` its terminals' parts bring: `None` leaves it off the strip, a part
    /// text takes that part instead. Its end brackets where its terminals declare none (`of` the bracket part counted,
    /// or nil where none is): a part text is the strip's one bracket entry (`strip.accessories`, kind `end_clamp`),
    /// `None` leaves the bracket off (an empty choice of that part, the entry kept).
    Choice {
        /// The strip device.
        strip: Uuid,
        /// The accessory copy the declaration names.
        of: Uuid,
        /// The part text; `None`: left off.
        part: Option<String>,
    },
    /// Takes the accessory `of` again: the strip's choice of it goes, so its terminals' parts (or its own bracket
    /// entry) decide again.
    TakeAgain {
        /// The strip device.
        strip: Uuid,
        /// The accessory copy the choice is keyed by.
        of: Uuid,
    },
    /// Removes accessories `indexes` of `strip`.
    RemoveAccessories {
        /// The strip device.
        strip: Uuid,
        /// The indexes in `Strip.accessories`.
        indexes: Vec<u32>,
    },
    /// Moves accessory `index` of `strip` to stand after terminal sequence `after_seq`: first among the accessories
    /// there with `first`, else last.
    MoveAccessory {
        /// The strip device.
        strip: Uuid,
        /// The index in `Strip.accessories`.
        index: u32,
        /// The sequence number it follows now.
        after_seq: u32,
        /// Before the accessories already there.
        first: bool,
    },
    /// `count` new terminals before `before` (absent: at the end), copying the reference terminal.
    Insert {
        /// The strip device.
        strip: Uuid,
        /// The terminal to insert before.
        before: Option<Uuid>,
        /// How many terminals.
        count: u32,
        /// The designation (count 1 only).
        designation: Option<String>,
    },
    /// Moves `terminals` before `before` (absent: to the end) of the strip `to`.
    Move {
        /// The terminal devices.
        terminals: Vec<Uuid>,
        /// The terminal to move before.
        before: Option<Uuid>,
        /// The strip they go to.
        to: StripTarget,
    },
}

/// The strip a move's terminals go to (doc 08 §6.11).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StripTarget {
    /// The one they are on.
    Own,
    /// This strip of the project.
    Strip(Uuid),
    /// A new strip.
    New,
}

/// The value of New strip where a strip is chosen from a list, beside the strips' IDs.
pub const NEW_STRIP: &str = "new";

/// Why a strip gesture does not compile.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StripEditError {
    /// A reason key (`reason-no-accessory-part`, `table-no-bridge`).
    Refused(&'static str),
    /// A sentence by key, for the error line or the card, in the window's language.
    Invalid(crate::Text),
    /// Several part copies fit: every one as a choice, its value the text `id:<uuid>` that resolves to it.
    Ambiguous(Vec<FieldChoice>),
    /// The command the gesture compiles to cannot be kept: the refusal of the command, which the window words as it
    /// words every refused command.
    Command(CmdError),
}

/// The words an accessory row shows for the kind's parameter word (`end_clamp` → `End bracket`), for the shell, which
/// names no schema type; a word this version does not know is "Accessory".
pub fn accessory_kind_word(kind: &str) -> crate::Text {
    ew_derive::text::accessory_kind(&kind_of(kind))
}

/// [`accessory_kind_word`] in the plural (`end_clamp` → `End brackets`).
pub fn accessory_kind_words(kind: &str) -> crate::Text {
    ew_derive::text::accessory_kinds(&kind_of(kind))
}

/// The accessory kind of its parameter word; a word this version does not know is a kind of a newer format.
fn kind_of(kind: &str) -> AccessoryKind {
    serde_json::from_value(serde_json::Value::String(kind.to_owned()))
        .unwrap_or(AccessoryKind::Unknown(serde_json::Value::Null))
}

/// The accessory kinds a person adds to a strip at a place of its own, in the order Add accessory offers them (doc 07
/// "Accessories"): an end bracket is none of them, its brackets come from the rail.
pub const ACCESSORY_KINDS: [&str; 4] = ["end_plate", "partition", "cover", "marker"];

/// The word of an end bracket's kind, which Add accessory refuses.
const END_BRACKET: &str = "end_clamp";

/// The part kinds an accessory of kind `word` takes: an end bracket `end_bracket`; every other accessory (and a
/// bridge) `accessory`, which says what strip accessory it is in its accessory kind ([`said_as`]).
pub fn accessory_part_kinds(word: &str) -> &'static [&'static str] {
    match word {
        END_BRACKET => &["end_bracket"],
        _ => &["accessory"],
    }
}

/// How a part stands among the parts offered for a strip accessory of kind `word` (doc 08 §4): `Some(true)` a part
/// said to be that kind (an accessory part whose `accessory_kind` is it; an end bracket, for an end bracket), offered
/// first; `Some(false)` an accessory part that says no kind, offered after them under "Kind not given" and never taken
/// by itself; `None` a part that says another kind, or of a part kind the accessory does not take: never offered.
pub(crate) fn said_as(part: &Part, word: &str) -> Option<bool> {
    match part.kind {
        PartKind::EndBracket => (word == END_BRACKET).then_some(true),
        PartKind::Accessory if word != END_BRACKET => match &part.accessory_kind {
            None => Some(false),
            Some(kind) => (*kind == kind_of(word)).then_some(true),
        },
        _ => None,
    }
}

/// Why Add accessory of kind `word` takes no part by itself: no part in Parts says it is that kind (doc 08 §4). The
/// form says it under its Part (`form`), `strip.add_accessory` without a part is refused with it. Where accessory
/// parts that say no kind are in Parts (`unsaid`) it never denies them: the form points to them under Kind not given,
/// the command asks for a part by name; either says where a kind is set. Else it says where to make one.
pub fn accessory_none_text(word: &str, unsaid: bool, form: bool) -> crate::Text {
    use AccessoryKind as K;
    match (kind_of(word), unsaid, form) {
        (K::EndPlate, false, _) => text!("refusal-accessory-none-end-plate"),
        (K::Partition, false, _) => text!("refusal-accessory-none-partition"),
        (K::Cover, false, _) => text!("refusal-accessory-none-cover"),
        (K::Marker, false, _) => text!("refusal-accessory-none-marker"),
        (K::EndPlate, true, true) => text!("note-accessory-unsaid-end-plate"),
        (K::Partition, true, true) => text!("note-accessory-unsaid-partition"),
        (K::Cover, true, true) => text!("note-accessory-unsaid-cover"),
        (K::Marker, true, true) => text!("note-accessory-unsaid-marker"),
        (K::EndPlate, true, false) => text!("refusal-accessory-unsaid-end-plate"),
        (K::Partition, true, false) => text!("refusal-accessory-unsaid-partition"),
        (K::Cover, true, false) => text!("refusal-accessory-unsaid-cover"),
        (K::Marker, true, false) => text!("refusal-accessory-unsaid-marker"),
        // Add accessory refuses these before it looks for a part.
        (K::EndClamp | K::Unknown(_), ..) => text!("reason-no-accessory-part"),
    }
}

/// A strip accessory's kind in a sentence, with its article ("a cover"); `None` for one Add accessory does not take.
fn kind_in_sentence(kind: &AccessoryKind) -> Option<crate::Text> {
    match kind {
        AccessoryKind::EndPlate => Some(text!("accessory-kind-a-end-plate")),
        AccessoryKind::Partition => Some(text!("accessory-kind-a-partition")),
        AccessoryKind::Cover => Some(text!("accessory-kind-a-cover")),
        AccessoryKind::Marker => Some(text!("accessory-kind-a-marker")),
        AccessoryKind::EndClamp | AccessoryKind::Unknown(_) => None,
    }
}

/// A part named outright for a strip accessory of kind `word` (Add accessory's part, an accessory row's Part cell,
/// Replace part… by number): refused when it says another kind ("RV-CV-2 is a cover, not an end plate."), the rule
/// of the chooser ([`said_as`]); a part that says no kind is taken, and one the project does not hold yet (a
/// catalogue part the part dialog offered for the kind) is not asked.
fn named_for(q: &Q, copy: &str, word: &str) -> Result<(), StripEditError> {
    let Some(part) = (Uuid::parse_str(copy).ok()).and_then(|u| q.parts().get(Id::from_uuid(u))) else {
        return Ok(());
    };
    if part.item.kind != PartKind::Accessory || said_as(&part.item, word).is_some() {
        return Ok(());
    }
    match (
        part.item.accessory_kind.as_ref().and_then(kind_in_sentence),
        kind_in_sentence(&kind_of(word)),
    ) {
        (Some(says), Some(wanted)) => Err(StripEditError::Invalid(text!(
            "refusal-accessory-other-kind",
            part.item.part_number.as_str(),
            says,
            wanted
        ))),
        _ => Ok(()),
    }
}

/// One part Add accessory's Part offers ([`Session::accessory_part_choices`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AccessoryPartChoice {
    /// `id:<copy>`, the text the part of [`StripEdit::AddAccessory`] resolves.
    pub value: String,
    /// Its long form: number, maker and description.
    pub words: String,
    /// Whether the part says it is that kind; `false`: an accessory part that says no kind, listed under Kind not given.
    pub said: bool,
}

/// The part kinds of a bridge's part.
const BRIDGE_PART_KINDS: &[&str] = &["accessory"];

/// The edits of field values on their way to one command.
#[derive(Default)]
struct Work {
    /// Working copies of `strip.groups`, by strip, in first-touch order.
    groups: Vec<(Id<Device>, Vec<TerminalGroup>)>,
    /// Working copies of `strip.accessories` (JSON), by strip, in first-touch order.
    accessories: Vec<(Id<Device>, Vec<Value>)>,
    /// Carrier connection → its new `overrides.wire_part`, in first-touch order.
    carriers: Vec<(Uuid, Value)>,
    /// A device's member (`parts`, `accessory_choices`) → its new value, in first-touch order.
    members: Vec<(Uuid, &'static str, Value)>,
    /// The order the touched values print in: (0 groups, 1 accessories, 2 carriers, 3 members, index).
    order: Vec<(u8, usize)>,
}

/// One bridge group as the page description lists it: its label `BR<n>` and its terminals in (`seq`, ID)
/// order, each as its device, the level the bridge is at on it and its printed name `<strip>:<designation>`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BridgeRow {
    /// `BR<n>`, numbered as the terminal diagrams and the strip editor number them.
    pub label: String,
    /// The strip device.
    pub strip: Uuid,
    /// The terminals: (device, level, `-X1031:1`).
    pub terminals: Vec<(Uuid, u8, String)>,
    /// The bridge connections of the group.
    pub connections: Vec<Uuid>,
    /// Whether the group has its part (a bridge without one goes to the workshop as TBD).
    pub has_part: bool,
    /// The strip's tag (`-X1022`).
    pub strip_tag: String,
    /// The designations it joins but the last, the last, and those it passes (`BridgeGroup::designations`;
    /// the last empty for a bridge over neighbours).
    pub designations: (String, String, String),
}

impl BridgeRow {
    /// Whether the bridge joins the terminal device `terminal` at `level` ([`ew_derive::BridgeGroup::joins`]).
    pub fn joins(&self, terminal: Uuid, level: u8) -> bool {
        self.terminals
            .iter()
            .any(|(t, l, _)| *t == terminal && *l == level)
    }

    /// Whether the bridge joins the terminal device `terminal` at one of the levels a selection names of it
    /// ([`Session::selected_decks`], [`ew_derive::BridgeGroup::joins_any`]).
    pub fn joins_any(&self, terminal: Uuid, levels: &BTreeSet<u8>) -> bool {
        (self.terminals.iter()).any(|(t, l, _)| *t == terminal && (levels.is_empty() || levels.contains(l)))
    }

    /// The terminals it joins, the strip named once: `-X1021:1, 2, 3`.
    pub fn words(&self) -> String {
        let (head, last, _) = &self.designations;
        let sep = if head.is_empty() { "" } else { ", " };
        format!("{}:{head}{sep}{last}", self.strip_tag)
    }
}

impl Session {
    /// The connection point a bridge ends on at the terminal of function `function` (doc 08 §6.5), as the terminal's own
    /// part names its clamps ([`ew_derive::FunctionCps`]), wherever its symbols are drawn: on the level `level`
    /// (doc 08 §6.3), without one on its lowest level, the bridge shaft, else the first clamp of side 1; `None` for a
    /// terminal with neither.
    pub fn bridge_end(&self, function: Uuid, level: Option<u8>) -> Option<u16> {
        let q = self.query();
        let function: Id<ew_schema::Function> = Id::from_uuid(function);
        let cps = q.get::<ew_derive::FunctionCps>(function);
        let ends = cps.iter().filter_map(|c| {
            let shaft = match c.clamp {
                Some(ew_schema::ClampKey::Shaft(n)) => Some(n),
                _ => None,
            };
            let at = c.level.unwrap_or(1);
            ((shaft.is_some() || c.side == Some(ew_schema::Side::Side1)) && level.is_none_or(|l| l == at))
                .then_some((at, shaft.is_none(), shaft, c.idx))
        });
        ends.min().map(|(.., idx)| idx)
    }

    /// The levels that the selected records `ids` name of each terminal block, with any explicit row levels `decks`,
    /// none for a block selected whole ([`ew_derive::selected_decks`]).
    pub fn selected_decks(
        &self,
        ids: impl IntoIterator<Item = Uuid>,
        decks: &BTreeMap<Uuid, BTreeSet<u8>>,
    ) -> BTreeMap<Uuid, BTreeSet<u8>> {
        let decks = ew_derive::selected_decks(&self.query(), ids, decks);
        decks.into_iter().map(|(d, l)| (d.as_uuid(), l)).collect()
    }

    /// The level of a terminal (doc 08 §6.3) that connection point `idx` of its function `function` is on, as its part
    /// names it; 1 for one without a level.
    pub fn cp_level(&self, function: Uuid, idx: u16) -> u8 {
        ew_derive::cp_level(&self.query(), Id::from_uuid(function), idx)
    }

    /// Every bridge group of the project, in `BR<n>` order (`bridge_groups`).
    pub fn bridges(&self) -> Vec<BridgeRow> {
        let q = self.query();
        let tag = |d: Id<Device>| short_tag(&q, d);
        ew_derive::bridge_groups(&q)
            .into_iter()
            .map(|(label, strip, g)| {
                let strip_tag = tag(strip);
                let terminals = g
                    .terminals
                    .iter()
                    .map(|t| {
                        let level = g.levels.get(t).copied().unwrap_or(1);
                        (
                            t.as_uuid(),
                            level,
                            format!("{strip_tag}:{}", g.designation(&q, *t)),
                        )
                    })
                    .collect();
                BridgeRow {
                    label,
                    strip: strip.as_uuid(),
                    terminals,
                    connections: g.connections.iter().map(|c| c.as_uuid()).collect(),
                    has_part: g.part.is_some(),
                    designations: g.designations(&q),
                    strip_tag,
                }
            })
            .collect()
    }

    /// What a bridge over the terminals `at`, each at a level, would join and pass ([`BridgeRow::designations`]); `None`
    /// where they are not terminals of one strip.
    pub fn bridge_over(&self, at: &[(Uuid, u8)]) -> Option<(String, String, String)> {
        let at = at.iter().map(|(t, level)| (Id::from_uuid(*t), *level)).collect();
        ew_derive::bridge_over(&self.query(), &at)
    }

    /// The strips a terminal can go to, each with its tag, in natural tag order (Properties ▸ Terminal strip and Move
    /// to strip…).
    pub fn strip_choices(&self) -> Vec<(Uuid, String)> {
        let q = self.query();
        (super::navigators::strips(&q).into_iter())
            .map(|d| (d.as_uuid(), short_tag(&q, d)))
            .collect()
    }

    /// The strip a person means by `text`, a choice's value or a strip's tag as typed (the sign may be left out).
    pub fn strip_of_text(&self, text: &str) -> Option<StripTarget> {
        let text = text.trim();
        if text == NEW_STRIP {
            return Some(StripTarget::New);
        }
        let bare = |t: &str| t.trim_start_matches('-').to_lowercase();
        (self.strip_choices().into_iter())
            .find(|(id, tag)| id.to_string() == text || (!text.is_empty() && bare(tag) == bare(text)))
            .map(|(id, _)| StripTarget::Strip(id))
    }

    /// Terminals by strip and number in the order of their strips, a strip named once: `-X1021:4, 5, 6`.
    pub fn terminals_in_words(&self, terminals: &[Uuid]) -> String {
        let q = self.query();
        let mut found: Vec<(Id<Device>, u32, String)> = (terminals.iter())
            .filter_map(|t| {
                let a = q.devices().get(Id::from_uuid(*t))?.aspects.terminal.clone()?;
                Some((a.strip, a.seq, a.designation.as_str().to_owned()))
            })
            .collect();
        found.sort();
        let strips: BTreeSet<Id<Device>> = found.iter().map(|(s, ..)| *s).collect();
        let of = |strip: Id<Device>| {
            let numbers: Vec<&str> = (found.iter().filter(|(s, ..)| *s == strip))
                .map(|(.., n)| n.as_str())
                .collect();
            format!("{}:{}", short_tag(&q, strip), numbers.join(", "))
        };
        strips.into_iter().map(of).collect::<Vec<_>>().join(", ")
    }

    /// The strips of `fragment` (`ParsedFragment::params`) that its copied terminals can go on with when it is pasted
    /// on `page` (doc 08 §6.11): those the project still has, unless the copy holds the strip's segment, which makes a
    /// new strip, or draws only what a cut took away, which comes back itself. Those with a terminal drawn on `page`
    /// alone where there are any ([`GoesOn::here`]), else every one; `None` for none.
    pub fn strips_to_go_on(&self, fragment: &Value, page: Uuid) -> Option<GoesOn> {
        let q = self.query();
        if fragment["project"] != q.project().id.to_string() {
            return None;
        }
        let records = fragment["records"].as_array()?;
        let of_kind = |kind: &'static str| records.iter().filter(move |r| r["$k"] == kind);
        let drawn_on = |d: Id<Device>| -> Vec<Uuid> {
            (q.idx().functions_of_device(d))
                .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
                .filter_map(|r| Some(q.reps().get(r)?.page.as_uuid()))
                .collect()
        };
        let mut copied: BTreeMap<Id<Device>, Vec<(Id<Device>, Terminal)>> = BTreeMap::new();
        for r in of_kind("device") {
            let id = r["id"].as_str().and_then(|i| i.parse::<Id<Device>>().ok());
            let terminal = serde_json::from_value::<Terminal>(r["terminal"].clone()).ok();
            if let (Some(id), Some(t)) = (id, terminal) {
                copied.entry(t.strip).or_default().push((id, t));
            }
        }
        copied.retain(|strip, terminals| {
            q.devices().get(*strip).is_some_and(|d| d.aspects.strip.is_some())
                && !of_kind("function").any(|f| f["device"] == strip.to_string())
                && terminals.iter().any(|(t, _)| !drawn_on(*t).is_empty())
        });
        let is_here =
            |strip: Id<Device>| (q.idx().terminals_of_strip(strip)).any(|t| drawn_on(t).contains(&page));
        let here = copied.keys().any(|s| is_here(*s));
        let mut out = GoesOn {
            strips: Vec::new(),
            here,
            terminals: Vec::new(),
            words: String::new(),
        };
        let mut words = Vec::new();
        for (strip, mut terminals) in copied.into_iter().filter(|(s, _)| !here || is_here(*s)) {
            let used: Vec<String> = (q.idx().terminals_of_strip(strip))
                .filter_map(|t| q.devices().get(t)?.aspects.terminal.clone())
                .flat_map(|t| {
                    t.designations()
                        .map(|d| d.as_str().to_owned())
                        .collect::<Vec<_>>()
                })
                .collect();
            terminals.sort_by_key(|(id, t)| (t.seq, *id));
            let mut coming: Vec<Terminal> = terminals.into_iter().map(|(_, t)| t).collect();
            numbers_there(&used, &mut coming, true);
            let tag = short_tag(&q, strip);
            let numbers: Vec<&str> = coming.iter().map(|t| t.designation.as_str()).collect();
            words.push(format!("{tag}:{}", numbers.join(", ")));
            out.terminals.extend(numbers.iter().map(|n| format!("{tag}:{n}")));
            out.strips.push(strip.as_uuid());
        }
        out.words = words.join(", ");
        (!out.strips.is_empty()).then_some(out)
    }

    /// The command of a terminal's tag typed as its strip and its number (`-X1021:4`, doc 08 §6.11): it goes to that
    /// strip under that number, or has that number on its own; refused in words for any other text.
    pub(super) fn terminal_named(&self, terminal: Uuid, text: &str) -> Result<AnyCommand, crate::Text> {
        let refused = || ew_commands::text!("refusal-terminal-named-by-strip");
        let (strip, number) = text.trim().rsplit_once(':').ok_or_else(refused)?;
        let Some(StripTarget::Strip(strip)) = self.strip_of_text(strip) else {
            return Err(refused());
        };
        let designation = ew_mltext::Ident::from_input(number.trim()).map_err(|_| refused())?;
        let id: Id<Device> = Id::from_uuid(terminal);
        let own =
            (self.query().devices().get(id)).and_then(|d| Some(d.aspects.terminal.as_ref()?.strip.as_uuid()));
        let command = if own == Some(strip) {
            AnyCommand::of(&DesignateTerminals {
                assignments: vec![TerminalDesignation {
                    terminal: id,
                    designation,
                }],
            })
        } else {
            AnyCommand::of(&MoveTerminals {
                terminals: vec![id],
                strip: Some(Id::from_uuid(strip)),
                designations: vec![designation],
                ..MoveTerminals::default()
            })
        };
        command.map_err(|_| refused())
    }

    /// The main function of the device `record` and the key of its function definition (an unplaced
    /// terminal row places its terminal's main function); `None` when `record` is no device or the device has no
    /// function. The key is empty for a definition without one.
    pub fn main_function(&self, record: Uuid) -> Option<(Uuid, String)> {
        let q = self.query();
        let device: Id<Device> = Id::from_uuid(record);
        q.devices().get(device)?;
        let main = (*q.get::<MainFunction>(device))?;
        let key = q
            .functions()
            .get(main)
            .and_then(|f| q.fndefs().get(f.def).cloned())
            .and_then(|d| d.item.meta.key.as_ref().map(|k| k.as_str().to_owned()))
            .unwrap_or_default();
        Some((main.as_uuid(), key))
    }

    /// The parts Add accessory's Part offers for an accessory of kind `word` (doc 08 §4, doc 16 §5.2): the project's
    /// copies that say they are that kind ([`said_as`]), the person's own before the starter's (those of a system or a
    /// community library); then the accessory parts that say no kind; each in [`part_order`]. A part that says another
    /// kind is not among them. The first that says it is that kind is the default; there is none without one.
    pub fn accessory_part_choices(&self, word: &str) -> Vec<AccessoryPartChoice> {
        let q = self.query();
        let cx = SheetCx::new(&q, self);
        let starter: Vec<Uuid> = (self.libraries().libraries().iter())
            .filter(|l| !l.tier.writable())
            .map(|l| l.id)
            .collect();
        let mut list: Vec<(bool, bool, PartCopyText)> = (cx.part_copies().into_iter())
            .filter_map(|c| {
                let copy = q.parts().get(Id::from_uuid(Uuid::parse_str(&c.id).ok()?))?;
                let said = said_as(&copy.item, word)?;
                Some((!said, starter.contains(&copy.library_id.as_uuid()), c))
            })
            .collect();
        list.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then_with(|| part_order(&a.2, &b.2)));
        (list.into_iter())
            .map(|(unsaid, _, c)| AccessoryPartChoice {
                value: format!("id:{}", c.id),
                words: c.long(),
                said: !unsaid,
            })
            .collect()
    }

    /// The strips that carry the accessory part copy `copy` (its end brackets, an accessory its terminals' parts bring,
    /// or one added at a place of its own), each with its tag, in tag order (Parts' Replace in this project…, doc 16
    /// §5.2).
    pub fn accessory_strips(&self, copy: Uuid) -> Vec<(Uuid, String)> {
        let q = self.query();
        let mut out: Vec<(Uuid, String)> = (accessory_carriers(&q, copy).into_iter())
            .map(|(strip, _)| (strip, short_tag(&q, Id::from_uuid(strip))))
            .collect();
        out.sort_by(|a, b| ew_mltext::natural_cmp(&a.1, &b.1));
        out
    }

    /// The held copy of part number `number` that a strip carries as an accessory ([`Session::accessory_strips`]), as
    /// Parts' row names it; `None` where no strip carries one.
    pub fn accessory_copy_numbered(&self, number: &str) -> Option<Uuid> {
        let q = self.query();
        (q.parts().iter())
            .filter(|(_, c)| c.item.part_number.as_str() == number)
            .map(|(id, _)| id.as_uuid())
            .find(|copy| !accessory_carriers(&q, *copy).is_empty())
    }

    /// The one command of a strip gesture: the door through which the view model compiles every strip gesture.
    ///
    /// # Errors
    ///
    /// [`StripEditError`] when the gesture cannot apply.
    pub fn strip_edit(&self, edit: &StripEdit) -> Result<AnyCommand, StripEditError> {
        self.strip_edits(std::slice::from_ref(edit))
    }

    /// The one command of several cell gestures: field edits applied in order, one `fields.set` or one
    /// `fields.set_many`. An `Insert` or a `Move` stands alone.
    ///
    /// # Errors
    ///
    /// [`StripEditError`] of the first edit that cannot apply; `Invalid` for no edit, or an `Insert` or `Move` among
    /// others.
    pub fn strip_edits(&self, edits: &[StripEdit]) -> Result<AnyCommand, StripEditError> {
        self.strip_edits_with(edits, Vec::new())
    }

    /// [`Session::strip_edits`] with parts the project does not hold yet resolving beside its copies (a
    /// catalogue part the part dialog chose, whose closure the command carries in `copies`): each `[copy ID, part
    /// number, manufacturer, kind word, description]`.
    pub(crate) fn strip_edits_with(
        &self,
        edits: &[StripEdit],
        pending: Vec<[String; 5]>,
    ) -> Result<AnyCommand, StripEditError> {
        let q = self.query();
        match edits {
            [
                StripEdit::Insert {
                    strip,
                    before,
                    count,
                    designation,
                },
            ] => return insert(&q, *strip, *before, *count, designation.as_deref()),
            [
                StripEdit::Move {
                    terminals,
                    before,
                    to,
                },
            ] => {
                return AnyCommand::of(&MoveTerminals {
                    terminals: terminals.iter().copied().map(Id::from_uuid).collect(),
                    before: before.map(Id::from_uuid),
                    strip: match to {
                        StripTarget::Strip(strip) => Some(Id::from_uuid(*strip)),
                        StripTarget::Own | StripTarget::New => None,
                    },
                    new_strip: *to == StripTarget::New,
                    ..MoveTerminals::default()
                })
                .map_err(StripEditError::Command);
            }
            [] => return Err(StripEditError::Invalid(text!("refusal-strip-nothing"))),
            _ => {}
        }
        let sheet = SheetCx::new(&q, self);
        let cx = WithPending {
            inner: &sheet,
            pending: pending
                .into_iter()
                .map(|[id, number, manufacturer, kind, description]| PartCopyText {
                    id,
                    number,
                    manufacturer,
                    kind,
                    description,
                })
                .collect(),
        };
        let mut work = Work::default();
        for edit in edits {
            match edit {
                StripEdit::GroupLabel { terminals, label } => group_label(&q, &mut work, terminals, label)?,
                StripEdit::BridgePart { terminals, part } => {
                    bridge_part(&q, &cx, &mut work, terminals, part)?
                }
                StripEdit::AccessoryPart { strip, index, part } => {
                    let list = accessories_of(&q, &mut work, *strip)?;
                    let entry = list.get_mut(*index as usize).ok_or_else(|| {
                        StripEditError::Invalid(text!("refusal-strip-no-accessory", index.to_string()))
                    })?;
                    let kind = entry
                        .get("kind")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    if part.trim().is_empty() {
                        return Err(StripEditError::Invalid(text!("refusal-strip-accessory-part")));
                    }
                    let copy = resolve(&cx, part, accessory_part_kinds(&kind))?;
                    named_for(&q, &copy, &kind)?;
                    entry["part"] = json!({ "copy": copy });
                }
                StripEdit::AddAccessory {
                    strip,
                    after_seq,
                    kind,
                    part,
                } => {
                    if kind == END_BRACKET {
                        let tag = short_tag(&q, Id::from_uuid(*strip));
                        return Err(StripEditError::Invalid(text!("refusal-strip-end-bracket", tag)));
                    }
                    if !ACCESSORY_KINDS.contains(&kind.as_str()) {
                        return Err(StripEditError::Invalid(text!(
                            "refusal-strip-accessory-kind",
                            kind,
                            ACCESSORY_KINDS.join(", ")
                        )));
                    }
                    let kinds = accessory_part_kinds(kind);
                    let copy = match part {
                        Some(text) => {
                            let copy = resolve(&cx, text, kinds)?;
                            named_for(&q, &copy, kind)?;
                            copy
                        }
                        // The first part that says it is that kind; none: no part is taken by itself.
                        None => {
                            let choices = self.accessory_part_choices(kind);
                            match choices.iter().find(|c| c.said) {
                                Some(c) => c.value.trim_start_matches("id:").to_owned(),
                                None => {
                                    let text = accessory_none_text(kind, !choices.is_empty(), false);
                                    return Err(StripEditError::Invalid(text));
                                }
                            }
                        }
                    };
                    let list = accessories_of(&q, &mut work, *strip)?;
                    let at = list
                        .iter()
                        .rposition(|a| {
                            a.get("after_seq").and_then(Value::as_u64).unwrap_or(0) <= u64::from(*after_seq)
                        })
                        .map_or(0, |i| i + 1);
                    list.insert(
                        at,
                        json!({"after_seq": after_seq, "kind": kind, "part": {"copy": copy}}),
                    );
                }
                StripEdit::Variant { terminal, text } => {
                    let value = super::properties::variant_parts(&q, Id::from_uuid(*terminal), text.trim())
                        .map_err(StripEditError::Invalid)?;
                    work.member(*terminal, "parts", value);
                }
                StripEdit::Choice { strip, of, part } => {
                    let device = q
                        .devices()
                        .get(Id::from_uuid(*strip))
                        .ok_or_else(|| StripEditError::Invalid(text!("refusal-strip-not-strip")))?;
                    // The end brackets of a strip whose terminals declare none: its own bracket entry.
                    if !declares(&q, device, *of) && is_bracket(&q, *of) {
                        bracket_choice(&q, &cx, &mut work, device, *of, part.as_deref())?;
                        continue;
                    }
                    let mut list = choices_without(&work, device, *of);
                    let mut entry = json!({ "of": of.to_string() });
                    if let Some(text) = part {
                        let kind = q
                            .parts()
                            .get(Id::from_uuid(*of))
                            .map(|c| crate::part_offers::kind_word(&c.item.kind))
                            .unwrap_or_default();
                        let copy = resolve(&cx, text, &[kind.as_str()])?;
                        // The kind the row's part says is the row's kind.
                        let said = (q.parts().get(Id::from_uuid(*of)))
                            .and_then(|c| c.item.accessory_kind.clone())
                            .and_then(|k| ACCESSORY_KINDS.iter().find(|w| kind_of(w) == k));
                        if let Some(word) = said {
                            named_for(&q, &copy, word)?;
                        }
                        entry["part"] = json!({ "copy": copy });
                    }
                    list.push(entry);
                    work.member(*strip, "accessory_choices", Value::Array(list));
                }
                StripEdit::TakeAgain { strip, of } => {
                    let device = q
                        .devices()
                        .get(Id::from_uuid(*strip))
                        .ok_or_else(|| StripEditError::Invalid(text!("refusal-strip-not-strip")))?;
                    let list = choices_without(&work, device, *of);
                    work.member(*strip, "accessory_choices", choices_value(list));
                }
                StripEdit::MoveAccessory {
                    strip,
                    index,
                    after_seq,
                    first,
                } => {
                    let list = accessories_of(&q, &mut work, *strip)?;
                    let i = *index as usize;
                    if i >= list.len() {
                        return Err(StripEditError::Invalid(text!(
                            "refusal-strip-no-accessory",
                            index.to_string()
                        )));
                    }
                    let mut entry = list.remove(i);
                    entry["after_seq"] = json!(after_seq);
                    let seq_of = |a: &Value| a.get("after_seq").and_then(Value::as_u64).unwrap_or(0);
                    let at = if *first {
                        list.iter()
                            .position(|a| seq_of(a) >= u64::from(*after_seq))
                            .unwrap_or(list.len())
                    } else {
                        list.iter()
                            .rposition(|a| seq_of(a) <= u64::from(*after_seq))
                            .map_or(0, |i| i + 1)
                    };
                    list.insert(at, entry);
                }
                StripEdit::RemoveAccessories { strip, indexes } => {
                    let list = accessories_of(&q, &mut work, *strip)?;
                    let n = list.len();
                    if let Some(bad) = indexes.iter().find(|i| **i as usize >= n) {
                        return Err(StripEditError::Invalid(text!(
                            "refusal-strip-no-accessory",
                            bad.to_string()
                        )));
                    }
                    let keep: Vec<Value> = list
                        .drain(..)
                        .enumerate()
                        .filter(|(i, _)| !indexes.iter().any(|x| *x as usize == *i))
                        .map(|(_, v)| v)
                        .collect();
                    *list = keep;
                }
                StripEdit::Insert { .. } | StripEdit::Move { .. } => {
                    return Err(StripEditError::Invalid(text!("refusal-strip-gesture-alone")));
                }
            }
        }
        AnyCommand::of(&*work.command()).map_err(StripEditError::Command)
    }
}

/// A parse context with parts the project does not hold yet among its copies.
struct WithPending<'a> {
    inner: &'a dyn ParseCx,
    pending: Vec<PartCopyText>,
}

impl ParseCx for WithPending<'_> {
    fn company_codes(&self) -> Vec<(String, String)> {
        self.inner.company_codes()
    }

    fn colour_profile(&self) -> Option<Value> {
        self.inner.colour_profile()
    }

    fn typed_comma(&self) -> Option<bool> {
        self.inner.typed_comma()
    }

    fn part_copies(&self) -> Vec<PartCopyText> {
        let mut out = self.inner.part_copies();
        out.extend(self.pending.iter().cloned());
        out
    }

    fn library_parts(&self) -> Vec<PartCopyText> {
        self.inner.library_parts()
    }

    fn slot_nodes(&self, member: &str) -> Vec<(String, String, Vec<String>)> {
        self.inner.slot_nodes(member)
    }

    fn date_format(&self) -> ew_schema::DateFormat {
        self.inner.date_format()
    }
}

/// The copy of a part text among `kinds`.
fn resolve(cx: &dyn ParseCx, text: &str, kinds: &[&str]) -> Result<String, StripEditError> {
    match find_part(cx, text, Some(kinds)) {
        Ok(id) => Ok(id),
        Err(PartMiss::Unknown(t)) => {
            // A part kind by its own key, so the window names it in words.
            let kind = |k: &str| text!("refusal-words-part-kind", k);
            Err(StripEditError::Invalid(match kinds {
                [a, b] => text!("refusal-strip-no-part-either", t, kind(a), kind(b)),
                _ => text!("refusal-strip-no-part", t, kind(&kinds.join(", "))),
            }))
        }
        Err(PartMiss::Invalid(m)) => Err(StripEditError::Invalid(m)),
        Err(PartMiss::Ambiguous(hits)) => Err(StripEditError::Ambiguous(choices(hits))),
    }
}

/// The choices of an ambiguous part: the long display form, the value `id:<uuid>`.
fn choices(hits: Vec<PartCopyText>) -> Vec<FieldChoice> {
    hits.into_iter()
        .map(|c| FieldChoice {
            text: crate::Text::bare(c.long()),
            value: Value::String(format!("id:{}", c.id)),
            note: None,
        })
        .collect()
}

/// The terminal aspect's strip and seq of a device.
fn terminal_of(q: &Q, t: Uuid) -> Option<(Id<Device>, u32)> {
    let d = q.devices().get(Id::from_uuid(t))?;
    let a = d.aspects.terminal.as_ref()?;
    Some((a.strip, a.seq))
}

/// The terminals of a strip in (seq, ID) order.
fn strip_terminals(q: &Q, strip: Id<Device>) -> Vec<(u32, Id<Device>)> {
    let mut v: Vec<(u32, Id<Device>)> = q
        .idx()
        .terminals_of_strip(strip)
        .filter_map(|t| Some((q.devices().get(t)?.aspects.terminal.as_ref()?.seq, t)))
        .collect();
    v.sort_unstable();
    v
}

/// Whether the terminals of `strip` declare the accessory `of` (their parts name it).
fn declares(q: &Q, strip: &Device, of: Uuid) -> bool {
    strip_terminals(q, strip.id).into_iter().any(|(_, t)| {
        q.devices().get(t).is_some_and(|d| {
            d.parts.iter().any(|u| {
                q.parts().get(u.part.copy).is_some_and(|c| {
                    c.item
                        .accessories
                        .iter()
                        .any(|a| ew_derive::accessory_copy(a).as_uuid() == of)
                })
            })
        })
    })
}

/// Whether `of` names an end bracket part, or none (nil: a strip whose brackets have no part yet).
fn is_bracket(q: &Q, of: Uuid) -> bool {
    of.is_nil()
        || q.parts()
            .get(Id::from_uuid(of))
            .is_some_and(|c| c.item.kind == ew_schema::PartKind::EndBracket)
}

/// The strips that carry the accessory part copy `copy` and the edit of each place it stands, with the part text
/// still to come: an accessory of its own by its index; one its terminals' parts bring, or its end brackets, by the
/// choice that takes another part for it (rule 1 of doc 12 §3.4: the declaration's choice, else the strip's bracket
/// entry). An older part use's bracket is the device's part and is not here.
pub(crate) fn accessory_carriers(q: &Q, copy: Uuid) -> Vec<(Uuid, Vec<StripEdit>)> {
    let id: Id<ew_schema::Part> = Id::from_uuid(copy);
    let mut out = Vec::new();
    for (strip_id, device) in q.devices().iter() {
        let Some(aspect) = &device.aspects.strip else {
            continue;
        };
        let strip = strip_id.as_uuid();
        let mut edits = Vec::new();
        for (i, a) in aspect.accessories.iter().enumerate() {
            if a.part.copy == id && !ew_derive::is_strip_end_bracket_accessory(q, a) {
                edits.push(StripEdit::AccessoryPart {
                    strip,
                    index: u32::try_from(i).unwrap_or(u32::MAX),
                    part: String::new(),
                });
            }
        }
        for a in ew_derive::strip_accessories(q, device) {
            if a.part.copy == id {
                edits.push(StripEdit::Choice {
                    strip,
                    of: a.of.as_uuid(),
                    part: None,
                });
            }
        }
        if let Some(b) = ew_derive::strip_bracket(q, device)
            && b.part.copy == id
            && !matches!(b.from, ew_derive::BracketFrom::PartUse(_))
        {
            let of = ew_derive::declared_bracket(q, device).map_or(copy, |d| d.of.as_uuid());
            edits.push(StripEdit::Choice {
                strip,
                of,
                part: None,
            });
        }
        if !edits.is_empty() {
            out.push((strip, edits));
        }
    }
    out
}

/// The working copy of `strip`'s choices without the one of `of`.
fn choices_without(work: &Work, strip: &Device, of: Uuid) -> Vec<Value> {
    let mut choices = work
        .member_value(strip.id.as_uuid(), "accessory_choices")
        .unwrap_or_else(|| serde_json::to_value(&strip.accessory_choices).unwrap_or(Value::Null));
    let list = choices.as_array_mut().map(std::mem::take).unwrap_or_default();
    list.into_iter()
        .filter(|c| c.get("of").and_then(Value::as_str) != Some(of.to_string().as_str()))
        .collect()
}

/// A list of choices as the member's value: absent when empty.
fn choices_value(list: Vec<Value>) -> Value {
    if list.is_empty() {
        Value::Null
    } else {
        Value::Array(list)
    }
}

/// The part of the end brackets of a strip whose terminals declare none (doc 12 §3.4, step 4): a part text is the
/// strip's one bracket entry (any other bracket entry goes, and so does a choice that left its brackets off); `None`
/// leaves the brackets off by an empty choice of the bracket part `of`, the entry kept for Take again.
fn bracket_choice(
    q: &Q,
    cx: &dyn ParseCx,
    work: &mut Work,
    strip: &Device,
    of: Uuid,
    part: Option<&str>,
) -> Result<(), StripEditError> {
    let id = strip.id.as_uuid();
    let Some(text) = part else {
        if of.is_nil() {
            return Err(StripEditError::Invalid(text!(
                "refusal-strip-no-bracket",
                short_tag(q, strip.id)
            )));
        }
        let mut list = choices_without(work, strip, of);
        list.push(json!({ "of": of.to_string() }));
        work.member(id, "accessory_choices", Value::Array(list));
        return Ok(());
    };
    let copy = resolve(cx, text, accessory_part_kinds(END_BRACKET))?;
    let bracket = |a: &Value| {
        a.get("kind").and_then(Value::as_str) == Some(END_BRACKET)
            || (a.get("part").and_then(|p| p.get("copy")).and_then(Value::as_str))
                .and_then(|c| c.parse().ok())
                .is_some_and(|c: Uuid| is_bracket(q, c) && !c.is_nil())
    };
    let list = accessories_of(q, work, id)?;
    list.retain(|a| !bracket(a));
    list.insert(
        0,
        json!({"after_seq": 0, "kind": END_BRACKET, "part": {"copy": copy}}),
    );
    // A choice that left the brackets off goes with the part chosen.
    let left_off = |c: &Value| {
        c.get("part").is_none()
            && (c.get("of").and_then(Value::as_str))
                .and_then(|o| o.parse().ok())
                .is_some_and(|o: Uuid| is_bracket(q, o) && !o.is_nil())
    };
    let choices = choices_without(work, strip, Uuid::nil());
    if choices.iter().any(left_off) {
        let kept: Vec<Value> = choices.into_iter().filter(|c| !left_off(c)).collect();
        work.member(id, "accessory_choices", choices_value(kept));
    }
    Ok(())
}

/// The working copy of a strip's accessories (JSON), created from the stored list on first touch.
fn accessories_of<'w>(q: &Q, work: &'w mut Work, strip: Uuid) -> Result<&'w mut Vec<Value>, StripEditError> {
    let id: Id<Device> = Id::from_uuid(strip);
    if let Some(i) = work.accessories.iter().position(|(s, _)| *s == id) {
        return Ok(&mut work.accessories[i].1);
    }
    let aspect = q
        .devices()
        .get(id)
        .and_then(|d| d.aspects.strip.clone())
        .ok_or_else(|| StripEditError::Invalid(text!("refusal-strip-not-strip")))?;
    let list: Vec<Value> = aspect
        .accessories
        .iter()
        .filter_map(|a| serde_json::to_value(a).ok())
        .collect();
    work.order.push((1, work.accessories.len()));
    work.accessories.push((id, list));
    let last = work.accessories.len() - 1;
    Ok(&mut work.accessories[last].1)
}

/// On the working copies: the label on the terminals, strip by strip in first-appearance order.
fn group_label(q: &Q, work: &mut Work, terminals: &[Uuid], label: &str) -> Result<(), StripEditError> {
    let mut by_strip: Vec<(Id<Device>, Vec<u32>)> = Vec::new();
    for t in terminals {
        let (strip, seq) =
            terminal_of(q, *t).ok_or_else(|| StripEditError::Invalid(text!("refusal-strip-not-terminal")))?;
        match by_strip.iter_mut().find(|(s, _)| *s == strip) {
            Some((_, seqs)) => seqs.push(seq),
            None => by_strip.push((strip, vec![seq])),
        }
    }
    for (strip, mut set) in by_strip {
        set.sort_unstable();
        set.dedup();
        let at = match work.groups.iter().position(|(s, _)| *s == strip) {
            Some(i) => i,
            None => {
                let groups = q
                    .devices()
                    .get(strip)
                    .and_then(|d| d.aspects.strip.as_ref().map(|a| a.groups.clone()))
                    .ok_or_else(|| StripEditError::Invalid(text!("refusal-strip-terminal-strip")))?;
                work.order.push((0, work.groups.len()));
                work.groups.push((strip, groups));
                work.groups.len() - 1
            }
        };
        let order: Vec<u32> = strip_terminals(q, strip).into_iter().map(|(s, _)| s).collect();
        let groups = std::mem::take(&mut work.groups[at].1);
        work.groups[at].1 = relabel(groups, &order, &set, label);
    }
    Ok(())
}

/// On one strip's groups: `order` the strip's terminal seqs in order, `set` the edited seqs (sorted).
pub(crate) fn relabel(
    groups: Vec<TerminalGroup>,
    order: &[u32],
    set: &[u32],
    label: &str,
) -> Vec<TerminalGroup> {
    let covers_terminal = |from: u32, to: u32| order.iter().any(|s| from <= *s && *s <= to);
    let mut out: Vec<TerminalGroup> = Vec::new();
    for g in groups {
        let hit: Vec<u32> = set
            .iter()
            .copied()
            .filter(|s| g.from_seq <= *s && *s <= g.to_seq)
            .collect();
        if hit.is_empty() {
            out.push(g);
            continue;
        }
        // The parts of [from, to] without the edited seqs.
        let mut start = g.from_seq;
        for s in hit.iter().copied().chain(std::iter::once(u32::MAX)) {
            let end = if s == u32::MAX {
                Some(g.to_seq)
            } else {
                s.checked_sub(1)
            };
            if let Some(end) = end
                && start <= end
                && end <= g.to_seq
                && (s != u32::MAX || start <= g.to_seq)
                && covers_terminal(start, end)
            {
                out.push(TerminalGroup {
                    from_seq: start,
                    to_seq: end,
                    label: g.label.clone(),
                    extra: g.extra.clone(),
                });
            }
            if s == u32::MAX {
                break;
            }
            match s.checked_add(1) {
                Some(n) => start = n,
                None => break,
            }
        }
    }
    if !label.is_empty() {
        // Runs of the edited terminals, consecutive in the strip's terminal order.
        let positions: Vec<usize> = set
            .iter()
            .filter_map(|s| order.iter().position(|x| x == s))
            .collect();
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for p in positions {
            match runs.last_mut() {
                Some((_, end)) if *end + 1 == p => *end = p,
                _ => runs.push((p, p)),
            }
        }
        let is_l = |g: &TerminalGroup| g.label.as_neutral() == Some(label) && g.extra.is_empty();
        for (a, z) in runs {
            let mut from = order[a];
            let mut to = order[z];
            if a > 0 {
                let prev = order[a - 1];
                if let Some(i) = out.iter().position(|g| g.to_seq == prev && is_l(g)) {
                    from = out[i].from_seq;
                    out.remove(i);
                }
            }
            if let Some(next) = order.get(z + 1).copied()
                && let Some(i) = out.iter().position(|g| g.from_seq == next && is_l(g))
            {
                to = out[i].to_seq;
                out.remove(i);
            }
            out.push(TerminalGroup {
                from_seq: from,
                to_seq: to,
                label: MlText::neutral(label),
                extra: Default::default(),
            });
        }
    }
    out.sort_by_key(|g| g.from_seq);
    out
}

/// On the working copies: the part of the bridge group of every terminal at its level, on the group's carrier.
fn bridge_part(
    q: &Q,
    cx: &dyn ParseCx,
    work: &mut Work,
    terminals: &[(Uuid, u8)],
    part: &str,
) -> Result<(), StripEditError> {
    let value = if part.trim().is_empty() {
        Value::Null
    } else {
        json!({ "copy": resolve(cx, part, BRIDGE_PART_KINDS)? })
    };
    let groups = ew_derive::bridge_groups(q);
    for (t, level) in terminals {
        let id: Id<Device> = Id::from_uuid(*t);
        let Some((_, _, g)) = groups.iter().find(|(_, _, g)| g.joins(id, *level)) else {
            return Err(StripEditError::Refused(key!("table-no-bridge")));
        };
        let carrier = g.carrier.as_uuid();
        match work.carriers.iter_mut().find(|(c, _)| *c == carrier) {
            Some((_, v)) => *v = value.clone(),
            None => {
                work.order.push((2, work.carriers.len()));
                work.carriers.push((carrier, value.clone()));
            }
        }
    }
    Ok(())
}

impl Work {
    /// Sets the device member `path` of `device` to `value` (the last gesture on it wins).
    fn member(&mut self, device: Uuid, path: &'static str, value: Value) {
        match self
            .members
            .iter()
            .position(|(d, p, _)| *d == device && *p == path)
        {
            Some(i) => self.members[i].2 = value,
            None => {
                self.order.push((3, self.members.len()));
                self.members.push((device, path, value));
            }
        }
    }

    /// The value a gesture before gave the device member `path` of `device`.
    fn member_value(&self, device: Uuid, path: &str) -> Option<Value> {
        self.members
            .iter()
            .find(|(d, p, _)| *d == device && *p == path)
            .map(|(_, _, v)| v.clone())
    }

    /// One `fields.set` when every target gets the same (kind, path, value), else one `fields.set_many`.
    fn command(self) -> Box<dyn DynCommand> {
        // (kind, path, value, target) in print order.
        let mut entries: Vec<(KindName, &str, Value, AnyId)> = Vec::new();
        for (what, i) in &self.order {
            match what {
                0 => {
                    let (strip, groups) = &self.groups[*i];
                    let value = serde_json::to_value(groups).unwrap_or(Value::Null);
                    let value = if value.as_array().is_some_and(Vec::is_empty) {
                        Value::Null
                    } else {
                        value
                    };
                    entries.push((KindName::Device, "strip.groups", value, strip.cast()));
                }
                1 => {
                    let (strip, list) = &self.accessories[*i];
                    let mut list = list.clone();
                    // Kept sorted by `after_seq` (stable).
                    list.sort_by_key(|a| a.get("after_seq").and_then(Value::as_u64).unwrap_or(0));
                    let value = if list.is_empty() {
                        Value::Null
                    } else {
                        Value::Array(list)
                    };
                    entries.push((KindName::Device, "strip.accessories", value, strip.cast()));
                }
                3 => {
                    let (device, path, value) = &self.members[*i];
                    entries.push((KindName::Device, path, value.clone(), Id::from_uuid(*device)));
                }
                _ => {
                    let (carrier, value) = &self.carriers[*i];
                    entries.push((
                        KindName::Connection,
                        "overrides.wire_part",
                        value.clone(),
                        Id::from_uuid(*carrier),
                    ));
                }
            }
        }
        let same = entries
            .windows(2)
            .all(|w| w[0].0 == w[1].0 && w[0].1 == w[1].1 && w[0].2 == w[1].2);
        if same && let Some((kind, path, value, _)) = entries.first() {
            return Box::new(SetFields {
                kind: *kind,
                targets: entries.iter().map(|e| e.3).collect(),
                path: (*path).to_owned(),
                value: value.clone(),
                copies: Vec::new(),
            });
        }
        let mut edits: Vec<SetFields> = Vec::new();
        for (kind, path, value, target) in entries {
            match edits
                .iter_mut()
                .find(|e| e.kind == kind && e.path == path && e.value == value)
            {
                Some(e) => e.targets.push(target),
                None => edits.push(SetFields {
                    kind,
                    targets: vec![target],
                    path: path.to_owned(),
                    value,
                    copies: Vec::new(),
                }),
            }
        }
        Box::new(SetManyFields {
            edits,
            copies: Vec::new(),
        })
    }
}

/// `terminal.insert` before `before` (absent: at the end) with `count` terminals copying the reference terminal
/// (`before`, else the strip's last terminal): of a terminal part of several levels, each a block of its levels.
fn insert(
    q: &Q,
    strip: Uuid,
    before: Option<Uuid>,
    count: u32,
    designation: Option<&str>,
) -> Result<AnyCommand, StripEditError> {
    let strip_id: Id<Device> = Id::from_uuid(strip);
    if !q
        .devices()
        .get(strip_id)
        .is_some_and(|d| d.aspects.strip.is_some())
    {
        return Err(StripEditError::Invalid(text!("refusal-strip-not-strip")));
    }
    if count == 0 {
        return Err(StripEditError::Invalid(text!("refusal-strip-insert-count")));
    }
    if designation.is_some() && count != 1 {
        return Err(StripEditError::Invalid(text!("refusal-strip-designation-one")));
    }
    let terminals = strip_terminals(q, strip_id);
    let reference = before
        .map(Id::<Device>::from_uuid)
        .or_else(|| terminals.last().map(|(_, t)| *t));
    let fndef: Option<Id<FnDef>> = reference
        .and_then(|r| *q.get::<MainFunction>(r))
        .and_then(|f| q.functions().get(f).map(|f| f.def))
        .or_else(|| starter_terminal_def(q));
    let Some(fndef) = fndef else {
        return Err(StripEditError::Refused(key!("reason-no-terminal-def")));
    };
    let parts: Vec<Value> = reference
        .and_then(|r| q.devices().get(r))
        .map(|d| {
            d.parts
                .iter()
                .filter_map(|u| serde_json::to_value(u).ok())
                .collect()
        })
        .unwrap_or_default();
    // A terminal of a part of several levels is a block of them (doc 08 §6.3), as Terminal… and the Device browser
    // place it: its first level is its own number, each further level numbered on by the one rule of a block's levels
    // (`number_levels`, which a terminal whose part gains levels is numbered by too).
    let levels = reference
        .and_then(|r| q.devices().get(r))
        .map(|d| {
            (d.parts.iter())
                .filter_map(|u| q.parts().get(u.part.copy))
                .map(|c| ew_derive::part_levels(&c.item))
                .max()
                .unwrap_or(1)
        })
        .unwrap_or(1);
    // The designations the strip's terminals and their levels use, and those each new block takes.
    let mut used: Vec<String> = terminals
        .iter()
        .filter_map(|(_, t)| q.devices().get(*t)?.aspects.terminal.clone())
        .flat_map(|a| {
            let levels = a.levels.iter().filter_map(|l| l.designation.clone());
            std::iter::once(a.designation).chain(levels).collect::<Vec<_>>()
        })
        .map(|d| d.as_str().to_owned())
        .collect();
    let mut terminals: Vec<Value> = Vec::new();
    for _ in 0..count {
        // A typed designation is the one block's own; else the strip's next number.
        let d = designation.map_or_else(
            || ew_schema::next_terminal_number(used.iter().map(String::as_str)),
            str::to_owned,
        );
        used.push(d.clone());
        let numbered = ew_commands::normalise::number_levels(used.iter().map(String::as_str), &[], levels);
        used.extend(
            numbered
                .iter()
                .filter_map(|l| Some(l.designation.as_ref()?.as_str().to_owned())),
        );
        terminals.push(match numbered.is_empty() {
            true => json!({ "designation": d }),
            false => json!({ "designation": d, "levels": numbered }),
        });
    }
    let mut params = json!({
        "strip": strip.to_string(),
        "fndef": fndef.as_uuid().to_string(),
        "terminals": terminals,
    });
    if let Some(b) = before {
        params["before"] = Value::String(b.to_string());
    }
    if !parts.is_empty() {
        params["parts"] = Value::Array(parts);
    }
    // The designation is the text typed: the engine reads and refuses it (a form's text).
    Ok(AnyCommand::named::<InsertTerminals>(params))
}

/// The project's held copy of the starter `ew.fn.terminal`, if it embeds it.
fn starter_terminal_def(q: &Q) -> Option<Id<FnDef>> {
    let item = ew_library::starter::item(ew_schema::starter::FN_TERMINAL)?;
    match LibDocument::from_json(item.json).ok()? {
        LibDocument::Fndef(c) if q.fndefs().contains(c.id) => Some(c.id),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(from: u32, to: u32, label: &str) -> TerminalGroup {
        TerminalGroup {
            from_seq: from,
            to_seq: to,
            label: MlText::neutral(label),
            extra: Default::default(),
        }
    }

    fn show(groups: &[TerminalGroup]) -> Vec<(u32, u32, String)> {
        groups
            .iter()
            .map(|g| {
                (
                    g.from_seq,
                    g.to_seq,
                    g.label.as_neutral().unwrap_or_default().to_owned(),
                )
            })
            .collect()
    }

    fn strip_groups() -> Vec<TerminalGroup> {
        vec![
            g(1, 4, "Pneumatics"),
            g(5, 10, "Spare"),
            g(11, 14, "Pneumatics"),
            g(15, 20, "Spare"),
        ]
    }

    fn order() -> Vec<u32> {
        (1..=20).collect()
    }

    fn row(from: u32, to: u32, l: &str) -> (u32, u32, String) {
        (from, to, l.to_owned())
    }

    /// SE8: the three examples on -X1031's groups.
    #[test]
    fn relabel_splits_merges_and_clears() {
        let out = relabel(strip_groups(), &order(), &[7, 8], "Reserve");
        assert_eq!(
            show(&out),
            [
                row(1, 4, "Pneumatics"),
                row(5, 6, "Spare"),
                row(7, 8, "Reserve"),
                row(9, 10, "Spare"),
                row(11, 14, "Pneumatics"),
                row(15, 20, "Spare"),
            ]
        );
        let out = relabel(strip_groups(), &order(), &[5, 6, 7, 8, 9, 10], "Pneumatics");
        assert_eq!(show(&out), [row(1, 14, "Pneumatics"), row(15, 20, "Spare")]);
        let out = relabel(strip_groups(), &order(), &[5, 6, 7, 8, 9, 10], "");
        assert_eq!(
            show(&out),
            [
                row(1, 4, "Pneumatics"),
                row(11, 14, "Pneumatics"),
                row(15, 20, "Spare")
            ]
        );
    }

    /// SE8: a group with an unknown member keeps it on each piece and is never absorbed.
    #[test]
    fn unknown_members_survive_on_each_piece() {
        let mut groups = strip_groups();
        groups[1].extra.insert("x-note".into(), json!(1));
        let out = relabel(groups.clone(), &order(), &[7, 8], "Reserve");
        assert!(out[1].extra.contains_key("x-note") && out[3].extra.contains_key("x-note"));
        assert_eq!(
            (out[1].from_seq, out[1].to_seq, out[3].from_seq, out[3].to_seq),
            (5, 6, 9, 10)
        );
        // "Spare" on 11..14 next to the 5..10 piece with an unknown member: not absorbed into the new group.
        let out = relabel(groups, &order(), &[11, 12, 13, 14], "Spare");
        assert_eq!(
            show(&out),
            [row(1, 4, "Pneumatics"), row(5, 10, "Spare"), row(11, 20, "Spare")]
        );
        assert!(out[1].extra.contains_key("x-note"));
    }

    /// A piece without terminals is dropped; groups the edit does not touch stay verbatim.
    #[test]
    fn empty_pieces_drop_and_untouched_groups_stay() {
        let order = [1, 2, 3, 5];
        let out = relabel(vec![g(1, 5, "A"), g(7, 9, "B")], &order, &[3, 5], "");
        assert_eq!(show(&out), [row(1, 2, "A"), row(7, 9, "B")]);
    }
}
