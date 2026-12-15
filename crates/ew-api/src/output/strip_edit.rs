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
//! - **Bridge parts**: the part of the bridge group of each terminal is set on the group's carrier
//!   (`overrides.wire_part`), the part text resolved among the `accessory` parts; an empty text clears it.
//! - **Accessories**: one `fields.set` of `strip.accessories` per strip, kept sorted by `after_seq` (stable);
//!   an accessory's part text is resolved among the part kinds of its kind ([`accessory_part_kinds`]). A person adds
//!   the four kinds of a piece at its place ([`ACCESSORY_KINDS`]); the end brackets are the rail's, and the strip only
//!   chooses their part (doc 12 §3.4): a choice where its terminals declare a bracket, else its one bracket entry.
//! - **Insert and move**: one `terminal.insert` (the reference terminal's function definition and part uses,
//!   the next free whole-number designations, a block of its part's levels each with the next number) or one
//!   `terminal.move`.
//!
//! Several field edits are applied in order to working copies of the values they touch and compile to one
//! `fields.set` when every target gets the same (kind, path, value), else one `fields.set_many` with one entry per
//! (kind, path, value) in the order of first appearance. Every order is named (NFR-REL-07).

use ew_derive::{MainFunction, Q, short_tag};
use ew_ids::Id;
use ew_mltext::MlText;
use ew_schema::{AccessoryKind, AnyId, Device, FnDef, LibDocument, TerminalGroup};
use serde_json::{Value, json};

use super::fields::{FieldChoice, ParseCx, PartCopyText, PartMiss, find_part, part_order};
use super::navigators::Uuid;
use super::properties::SheetCx;
use crate::commands::{InsertTerminals, KindName, MoveTerminals, SetFields, SetManyFields};
use crate::{AnyCommand, CmdError, DynCommand, Session};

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
        /// The terminal devices.
        terminals: Vec<Uuid>,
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
    /// Moves `terminals` before `before` (absent: to the end).
    Move {
        /// The terminal devices.
        terminals: Vec<Uuid>,
        /// The terminal to move before.
        before: Option<Uuid>,
    },
}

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

/// The part kinds an accessory of kind `word` takes: an end bracket `end_bracket`; a marker carrier `marker` and
/// `accessory`; every other accessory (and a bridge) `accessory`.
pub fn accessory_part_kinds(word: &str) -> &'static [&'static str] {
    match word {
        "end_clamp" => &["end_bracket"],
        "marker" => &["marker", "accessory"],
        _ => &["accessory"],
    }
}

/// The copy IDs the project knows as accessories of kind `word`: those a part's declaration names with that kind, and
/// those a strip carries at a place of its own as that kind. A part kind says no more than "accessory" (an end plate,
/// a cover and a bridge are all one), so these narrow Add accessory's Part to the kind.
fn known_as(q: &Q, word: &str) -> Vec<String> {
    let kind = kind_of(word);
    let mut out: Vec<String> = Vec::new();
    let declared = (q.parts().iter())
        .flat_map(|(_, c)| c.item.accessories.clone())
        .filter(|a| a.kind.as_ref() == Some(&kind))
        .map(|a| ew_derive::accessory_copy(&a));
    let carried = (q.devices().iter())
        .filter_map(|(_, d)| d.aspects.strip.clone())
        .flat_map(|s| s.accessories)
        .filter(|a| a.kind == kind)
        .map(|a| a.part.copy);
    for id in declared.chain(carried) {
        let id = id.as_uuid().hyphenated().to_string();
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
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
/// order, each as its device and its printed name `<strip>:<designation>`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BridgeRow {
    /// `BR<n>`, numbered as the terminal diagrams and the strip editor number them.
    pub label: String,
    /// The strip device.
    pub strip: Uuid,
    /// The terminals: (device, `-X1031:1`).
    pub terminals: Vec<(Uuid, String)>,
    /// Whether the group has its part (a bridge without one goes to the workshop as TBD).
    pub has_part: bool,
    /// The strip's tag (`-X1022`).
    pub strip_tag: String,
    /// The designations it joins but the last, the last, and those it passes (`ew_derive::bridge_designations`;
    /// the last empty for a bridge over neighbours).
    pub designations: (String, String, String),
}

impl Session {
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
                        let designation = q
                            .devices()
                            .get(*t)
                            .and_then(|d| d.aspects.terminal.as_ref())
                            .map(|a| a.designation.as_str().to_owned())
                            .unwrap_or_default();
                        (t.as_uuid(), format!("{strip_tag}:{designation}"))
                    })
                    .collect();
                BridgeRow {
                    label,
                    strip: strip.as_uuid(),
                    terminals,
                    has_part: g.part.is_some(),
                    designations: ew_derive::bridge_designations(&q, &g.terminals, &g.passed),
                    strip_tag,
                }
            })
            .collect()
    }

    /// The key of the function definition of the function `record` (the drop of an unplaced function
    /// row arms the Place tool with a symbol drawing that definition; the row names the function in words since cycle
    /// 37), else the definition's ID text; `None` when `record` is no function.
    pub fn function_fndef_key(&self, record: Uuid) -> Option<String> {
        let q = self.query();
        let f = q.functions().get(Id::from_uuid(record))?;
        Some(super::navigators::fndef_name(&q, f))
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

    /// The parts Add accessory's Part offers for an accessory of kind `word` (doc 16 §5.2): the project's copies of
    /// its part kinds first, then the libraries' parts it does not hold; in each, those known as that kind first
    /// (`known_as`: a part kind says only "accessory"), each in [`part_order`] as `(value, words)`, the value
    /// `id:<id>` that the part text of [`StripEdit::AddAccessory`] resolves, the words its long form.
    pub fn accessory_part_choices(&self, word: &str) -> Vec<(String, String)> {
        let q = self.query();
        let cx = SheetCx::new(&q, self);
        let kinds = accessory_part_kinds(word);
        let known = known_as(&q, word);
        let of_kind = |list: Vec<PartCopyText>| {
            let mut list: Vec<PartCopyText> = (list.into_iter())
                .filter(|c| kinds.contains(&c.kind.as_str()))
                .collect();
            list.sort_by(|a, b| {
                (!known.contains(&a.id))
                    .cmp(&!known.contains(&b.id))
                    .then_with(|| part_order(a, b))
            });
            list
        };
        let held = of_kind(cx.part_copies());
        let more: Vec<PartCopyText> = (of_kind(cx.library_parts()).into_iter())
            .filter(|l| !held.iter().any(|c| c.short() == l.short()))
            .collect();
        (held.into_iter().chain(more))
            .map(|c| (format!("id:{}", c.id), c.long()))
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
            [StripEdit::Move { terminals, before }] => {
                return AnyCommand::of(&MoveTerminals {
                    terminals: terminals.iter().copied().map(Id::from_uuid).collect(),
                    before: before.map(Id::from_uuid),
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
                        Some(text) => resolve(&cx, text, kinds)?,
                        None => only_part(&cx, kinds, &known_as(&q, kind))?,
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
                    if !declares(&q, &device, *of) && is_bracket(&q, *of) {
                        bracket_choice(&q, &cx, &mut work, &device, *of, part.as_deref())?;
                        continue;
                    }
                    let mut list = choices_without(&work, &device, *of);
                    let mut entry = json!({ "of": of.to_string() });
                    if let Some(text) = part {
                        let kind = q
                            .parts()
                            .get(Id::from_uuid(*of))
                            .map(|c| crate::part_offers::kind_word(&c.item.kind))
                            .unwrap_or_default();
                        entry["part"] = json!({ "copy": resolve(&cx, text, &[kind.as_str()])? });
                    }
                    list.push(entry);
                    work.member(*strip, "accessory_choices", Value::Array(list));
                }
                StripEdit::TakeAgain { strip, of } => {
                    let device = q
                        .devices()
                        .get(Id::from_uuid(*strip))
                        .ok_or_else(|| StripEditError::Invalid(text!("refusal-strip-not-strip")))?;
                    let list = choices_without(&work, &device, *of);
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

/// The one project part copy of `kinds`, among those `known` as the accessory's kind where any is: none refuses
/// `reason-no-accessory-part`, several are ambiguous.
fn only_part(cx: &dyn ParseCx, kinds: &[&str], known: &[String]) -> Result<String, StripEditError> {
    let mut fits: Vec<PartCopyText> = cx
        .part_copies()
        .into_iter()
        .filter(|c| kinds.contains(&c.kind.as_str()))
        .collect();
    if fits.iter().any(|c| known.contains(&c.id)) {
        fits.retain(|c| known.contains(&c.id));
    }
    fits.sort_by(part_order);
    match fits.len() {
        0 => Err(StripEditError::Refused(key!("reason-no-accessory-part"))),
        1 => Ok(fits.remove(0).id),
        _ => Err(StripEditError::Ambiguous(choices(fits))),
    }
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

/// On the working copies: the part of the bridge group of every terminal, on its carrier.
fn bridge_part(
    q: &Q,
    cx: &dyn ParseCx,
    work: &mut Work,
    terminals: &[Uuid],
    part: &str,
) -> Result<(), StripEditError> {
    let value = if part.trim().is_empty() {
        Value::Null
    } else {
        json!({ "copy": resolve(cx, part, BRIDGE_PART_KINDS)? })
    };
    let groups = ew_derive::bridge_groups(q);
    for t in terminals {
        let id: Id<Device> = Id::from_uuid(*t);
        let Some((_, _, g)) = groups.iter().find(|(_, _, g)| g.terminals.contains(&id)) else {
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
    // place it: its first level is its own number, each further level the next number.
    let levels = reference
        .and_then(|r| q.devices().get(r))
        .map(|d| {
            (d.parts.iter())
                .filter_map(|u| q.parts().get(u.part.copy))
                .map(|c| super::editing::part_levels(&c.item))
                .max()
                .unwrap_or(1)
        })
        .unwrap_or(1);
    // The whole-number designations the strip's terminals and their levels use.
    let whole =
        |d: &str| (!d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).then(|| d.parse::<u64>().ok())?;
    let highest = terminals
        .iter()
        .filter_map(|(_, t)| q.devices().get(*t)?.aspects.terminal.clone())
        .flat_map(|a| {
            let levels = a.levels.iter().filter_map(|l| l.designation.clone());
            std::iter::once(a.designation).chain(levels).collect::<Vec<_>>()
        })
        .filter_map(|d| whole(d.as_str()))
        .chain(designation.and_then(whole))
        .max()
        .unwrap_or(0);
    let per = u64::from(levels);
    // Saturating: a designation near the largest number gives the same number twice, never an overflow.
    let names: Vec<String> = match designation {
        Some(d) => vec![d.to_owned()],
        None => (0..u64::from(count))
            .map(|k| {
                highest
                    .saturating_add(1)
                    .saturating_add(k.saturating_mul(per))
                    .to_string()
            })
            .collect(),
    };
    // The further levels of each block numbered on from its own number, else above the highest number in use.
    let terminals: Vec<Value> = (0u64..)
        .zip(&names)
        .map(|(k, d)| {
            let first = whole(d)
                .filter(|_| designation.is_none())
                .unwrap_or(highest.saturating_add(k.saturating_mul(per)));
            let levels: Vec<Value> = (1..=levels)
                .map(|l| match l {
                    1 => json!({ "level": 1 }),
                    _ => json!({ "level": l, "designation": first.saturating_add(u64::from(l) - 1).to_string() }),
                })
                .collect();
            match levels.len() {
                1 => json!({ "designation": d }),
                _ => json!({ "designation": d, "levels": levels }),
            }
        })
        .collect();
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
