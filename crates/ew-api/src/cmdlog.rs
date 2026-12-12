// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Command logs (`.ewcmd`, doc 17 §3.5): JSON Lines, one header, then one command per line, replayed by
//! [`Session::run_script`].
//!
//! ```text
//! {"$schema":"ew.cmdlog/1","label":"Renumber section 1"}
//! {"cmd":"page.renumber","params":{"scope":{"section":{"ref":"section:1"}},"start":101,"step":1}}
//! ```
//!
//! **Header.** The first non-empty line is an object whose `$schema` is [`SCHEMA`]; `label` is a free text;
//! `base` and any other member are advisory and ignored.
//!
//! **Lines.** An object with `cmd` (a command name or alias of the registry) and `params` (an object; empty
//! when absent). No other member is allowed.
//!
//! **References.** Any JSON object `{"ref": "<kind>:<value>"}` inside `params` is replaced, immediately
//! before its line runs, by the value it names in the then-current model. v0 resolves `section:<number>` (the
//! section's ID), `id:<uuid>` (the text itself, once a record with that ID exists), `tag:<tag>` (the one
//! device whose derived tag prints `<tag>`, short form such as `-X1031` or `S51`, or full designation) and
//! `folio:<label>` (the one drawn page whose printed folio label is `<label>`, in `page_order`); any other text
//! is a bare tag, read as `tag:<text>` (`-101Q1`, a terminal as `-X1031:5`). Tag and
//! folio references match exactly, against the derived values of the then-current model; until the `find`
//! surface of doc 17 §3.5 exists they do not search patterns. A reference that names nothing, or more than
//! one device or page (an unnumbered `-101A?`, a duplicate terminal designation), cannot be resolved: it
//! stops the replay with [`CmdLogError::Reference`] (exit code 2, [`CmdLogError::exit_code`]), never as a
//! failing command; such targets need `id:<uuid>`, and an ambiguous tag's message names every candidate.
//!
//! **Tag forms of `plc.bind_channel`**. Beside the IDs, a line of `plc.bind_channel` may name its channel
//! as `<module tag>#<number>` (`-201U5#3`) or `<module tag>:<designation>` (the channel's determined designation: the
//! manual one, else the part's pattern), and the CP's function as `<device tag>` or `<device tag>:<slot>` (the slot is
//! the function's CP designations joined by `-`, as `place.pick` prints it), with the CP by `designation` (`"14"`) in
//! place of `idx`: `{"channel": "-201U5#3", "endpoint": {"cp": {"function": "-201Y3", "designation": "14"}}}`. A
//! device tag without a slot names the device's one function that has a CP of that designation. The forms resolve
//! against the then-current model before the line runs, into the ID form; a name that matches nothing, or more than
//! one channel, function or CP, stops the replay as a reference error that lists up to five candidates.
//!
//! **Semantics.** Each line commits as its own transaction with origin [`Origin::CmdLog`]: an interactive
//! command through `execute`, a command that is bulk by its cost for these parameters (a command whose registry
//! cost is `Bulk`, or one that `execute` refuses as needing a preview, such as `edit.delete` or `fields.set_many`
//! above 500 targets) as `preview` and `commit`, so every line is one undo step. Before the
//! first line runs, every command is looked up and checked against its exposure class (a `HumanOnly` command
//! anywhere refuses the whole log). A failing line stops the replay and leaves the earlier lines committed.

use std::fmt;

use ew_commands::Command as _;
use ew_commands::Cost;
use ew_commands::commands::{BindChannel, SetProfile};
use serde_json::{Map, Value};

use ew_derive::{ChannelTexts, DeviceTag, FunctionCps, ModuleChannelIds, PageOrder, PageRef, Q};
use ew_ids::Id;
use ew_schema::AnyId;
use ew_schema::{Channel, Device, Function};

use crate::{AnyCommand, CmdError, DerivedDiff, ModelDiff, Origin, Receipt, Session, Submit, World};

/// The `$schema` of a command log header.
pub const SCHEMA: &str = "ew.cmdlog/1";

/// A parsed command log.
#[derive(Clone, PartialEq, Debug)]
pub struct CmdLog {
    label: Option<String>,
    /// The commands with the 1-based line of the file they came from.
    lines: Vec<(usize, AnyCommand)>,
}

/// Why a command log could not be read or replayed. Line numbers are 1-based lines of the file.
#[derive(Debug)]
pub enum CmdLogError {
    /// The text is not a command log: a line that is not JSON, a missing or foreign header, a member that
    /// a line may not have.
    Malformed {
        /// The line.
        line: usize,
        /// What is wrong.
        message: String,
    },
    /// A `{"ref": …}` that cannot be resolved against the then-current model (unknown kind, no such
    /// section, no record with that ID); its line did not run, the lines before it are committed.
    Reference {
        /// The line.
        line: usize,
        /// What is wrong.
        message: String,
        /// What is wrong by key, for the window's language; `None` for a tag form of `plc.bind_channel`, which
        /// only a script writes.
        text: Option<Box<crate::Text>>,
        /// How many lines were committed before it.
        committed: usize,
    },
    /// A line's command is unknown or its exposure class refuses command logs; nothing ran.
    Refused {
        /// The line.
        line: usize,
        /// The command pipeline's error.
        error: CmdError,
    },
    /// A line's command failed; the lines before it are committed.
    Failed {
        /// The line.
        line: usize,
        /// The command pipeline's error.
        error: CmdError,
        /// How many lines were committed before it.
        committed: usize,
    },
}

impl fmt::Display for CmdLogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CmdLogError::Malformed { line, message } => write!(f, "command log, line {line}: {message}"),
            CmdLogError::Reference {
                line,
                message,
                committed,
                ..
            } => write!(
                f,
                "command log, line {line}: reference: {message} ({committed} earlier lines committed)"
            ),
            CmdLogError::Refused { line, error } => {
                write!(f, "command log, line {line}: not run: {error}")
            }
            CmdLogError::Failed {
                line,
                error,
                committed,
            } => write!(
                f,
                "command log, line {line}: {error} ({committed} earlier lines committed)"
            ),
        }
    }
}

impl std::error::Error for CmdLogError {}

impl CmdLogError {
    /// The process exit code of `ew apply` for this error (doc 17 §3.2, §3.5): 1 for a domain failure, a
    /// line that a prevent rule or the command's own domain rule refused ([`CmdError::Prevented`],
    /// [`CmdError::Rejected`]); 2 for everything that could not complete: a malformed log, an unresolvable
    /// reference, a refused command (unknown, exposure), and a failing line whose error is a usage error
    /// (invalid parameters, a missing record) or an internal error. A line that is bulk by its cost for its
    /// parameters is no usage error: it runs as preview then commit (one undo step), never refused for lack of a
    /// preview.
    pub fn exit_code(&self) -> u8 {
        match self {
            CmdLogError::Failed {
                error: CmdError::Prevented { .. } | CmdError::Rejected { .. },
                ..
            } => 1,
            CmdLogError::Malformed { .. }
            | CmdLogError::Reference { .. }
            | CmdLogError::Refused { .. }
            | CmdLogError::Failed { .. } => 2,
        }
    }

    /// How many lines were committed before the replay stopped (0 when nothing ran).
    pub fn committed(&self) -> usize {
        match self {
            CmdLogError::Malformed { .. } | CmdLogError::Refused { .. } => 0,
            CmdLogError::Reference { committed, .. } | CmdLogError::Failed { committed, .. } => *committed,
        }
    }
}

fn malformed(line: usize, message: impl Into<String>) -> CmdLogError {
    CmdLogError::Malformed {
        line,
        message: message.into(),
    }
}

impl CmdLog {
    /// Parses a command log.
    ///
    /// # Errors
    ///
    /// [`CmdLogError::Malformed`] for the first line that is not valid.
    pub fn parse(text: &str) -> Result<CmdLog, CmdLogError> {
        let mut label = None;
        let mut header_seen = false;
        let mut lines = Vec::new();
        for (index, raw) in text.lines().enumerate() {
            let line = index + 1;
            if raw.trim().is_empty() {
                continue;
            }
            let mut value: Value =
                serde_json::from_str(raw).map_err(|e| malformed(line, format!("not JSON: {e}")))?;
            // A script is a person's text (FT-2543): its references and tag forms are matched, and its commands read,
            // composed, as the engine reads a command (`CommandRegistry::resolve`).
            ew_schema::normalize_nfc(&mut value);
            let Value::Object(mut object) = value else {
                return Err(malformed(line, "a line is a JSON object"));
            };
            if !header_seen {
                header_seen = true;
                match object.get("$schema").and_then(Value::as_str) {
                    Some(SCHEMA) => {}
                    other => {
                        return Err(malformed(
                            line,
                            format!(
                                "the first line is the header with \"$schema\": \"{SCHEMA}\", found {other:?}"
                            ),
                        ));
                    }
                }
                label = object.get("label").and_then(Value::as_str).map(str::to_owned);
                continue;
            }
            let name = match object.remove("cmd") {
                Some(Value::String(name)) => name,
                _ => return Err(malformed(line, "`cmd` is a command name")),
            };
            let params = match object.remove("params") {
                None => Value::Object(Map::new()),
                Some(params @ Value::Object(_)) => params,
                Some(_) => return Err(malformed(line, "`params` is an object")),
            };
            if let Some(extra) = object.keys().next() {
                return Err(malformed(
                    line,
                    format!("unknown member `{extra}` (a line has `cmd` and `params`)"),
                ));
            }
            lines.push((line, AnyCommand { name, params }));
        }
        if !header_seen {
            return Err(malformed(1, "empty command log: the header line is missing"));
        }
        Ok(CmdLog { label, lines })
    }

    /// The header's `label`.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// The commands in order, as written (references unresolved).
    pub fn commands(&self) -> impl Iterator<Item = &AnyCommand> + '_ {
        self.lines.iter().map(|(_, c)| c)
    }

    /// The number of commands.
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Whether the log has no command.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

/// What the session's model and derived values changed since a snapshot (`ew apply --preview`, doc 17 §3.5): the
/// `diff_model` summary (entity and field changes, never values) and the v0 `diff_query` (printed tags and
/// cross-reference texts).
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ScriptDiff {
    /// The entity and field changes, in key order.
    pub model: ModelDiff,
    /// The printed tags and cross-reference texts that differ.
    pub derived: DerivedDiff,
}

impl Session {
    /// The changes from `before` (a snapshot of this session taken earlier, [`Session::world`]) to the current
    /// snapshot: what a replay did (see [`ScriptDiff`]). O(model).
    ///
    /// # Errors
    ///
    /// [`CmdError`] when a record does not serialise (an internal error).
    pub fn diff_from(&self, before: &World) -> Result<ScriptDiff, CmdError> {
        let model = ew_commands::diff_model(&before.model, &self.world().model)?;
        let derived = ew_commands::derived_diff(&self.query_over(&before.model), &self.query());
        Ok(ScriptDiff { model, derived })
    }

    /// Replays a command log (doc 17 §3.5; see the module documentation): every line is one transaction
    /// with origin [`Origin::CmdLog`] named `file`, so one [`Session::undo`] takes back one line. Returns the
    /// receipts in order.
    ///
    /// # Errors
    ///
    /// [`CmdLogError::Refused`] before anything ran (unknown command, exposure), [`CmdLogError::Reference`]
    /// or [`CmdLogError::Failed`] at a line; the earlier lines stay committed.
    pub fn run_script(&mut self, log: &CmdLog, file: &str) -> Result<Vec<Receipt>, CmdLogError> {
        let origin = Origin::CmdLog { file: file.into() };
        for (line, cmd) in &log.lines {
            let refused = |error| CmdLogError::Refused { line: *line, error };
            let Some(entry) = self.registry().get(&cmd.name) else {
                return Err(refused(CmdError::UnknownCommand {
                    name: cmd.name.clone(),
                }));
            };
            let meta = entry.meta();
            if !meta.exposure.allows(&origin) {
                return Err(refused(CmdError::Exposure {
                    command: meta.name.to_owned(),
                    exposure: meta.exposure,
                    origin: origin.clone(),
                }));
            }
        }
        let mut receipts = Vec::with_capacity(log.lines.len());
        for (line, cmd) in &log.lines {
            self.heartbeat_if_due();
            let name = self
                .registry()
                .get(&cmd.name)
                .map_or(cmd.name.as_str(), |e| e.meta().name);
            let params = self
                .resolve_refs(&cmd.params)
                .map_err(|t| (t.english(), Some(t)))
                .and_then(|p| self.tag_forms(name, p).map_err(|m| (m, None)))
                .map_err(|(message, text)| CmdLogError::Reference {
                    line: *line,
                    message,
                    text: text.map(Box::new),
                    committed: receipts.len(),
                })?;
            let cmd = AnyCommand {
                name: cmd.name.clone(),
                params,
            };
            // A profile of a library is embedded first, so that `plc.set_profile` pins a copy the
            // project holds (the command stays pure over the model; the embedding is an undo step of its own, and
            // the line's receipt is the command's).
            // The line is a log's, not yet read by the registry: its member is looked up as the person wrote it.
            if name == SetProfile::NAME
                && let Some(embed) = cmd
                    .params
                    .get("profile")
                    .and_then(serde_json::Value::as_str)
                    .and_then(|p| self.profile_embed(p))
            {
                match self.execute_with(&embed, Submit::from(origin.clone())) {
                    Ok(_) => {}
                    Err(error) => {
                        return Err(CmdLogError::Failed {
                            line: *line,
                            error,
                            committed: receipts.len(),
                        });
                    }
                }
            }
            let submit = Submit::from(origin.clone());
            let bulk = self
                .registry()
                .get(&cmd.name)
                .is_some_and(|e| e.meta().cost == Cost::Bulk);
            let result = if bulk {
                self.preview_with(&cmd, submit.clone())
                    .and_then(|preview| self.commit(preview))
            } else {
                // A command whose cost depends on its parameters (`edit.delete`, `fields.set_many` above 500
                // targets) is refused by `execute` as `NeedsPreview`: it runs as preview and commit too, so a
                // line is one undo step either way.
                match self.execute_with(&cmd, submit.clone()) {
                    Err(CmdError::NeedsPreview { .. }) => self
                        .preview_with(&cmd, submit)
                        .and_then(|preview| self.commit(preview)),
                    other => other,
                }
            };
            match result {
                Ok(receipt) => receipts.push(receipt),
                Err(error) => {
                    return Err(CmdLogError::Failed {
                        line: *line,
                        error,
                        committed: receipts.len(),
                    });
                }
            }
        }
        Ok(receipts)
    }

    /// The record a command-log reference names in the current model (`id:<uuid>`, `section:<number>`, `tag:<tag>`,
    /// `folio:<label>`; see the module documentation), with the messages of a replay that cannot resolve it. The
    /// resolver of [`Session::run_script`], shared with the property grid's `select.set`.
    ///
    /// # Errors
    ///
    /// The reason the reference names no record, or more than one, by key (its English the command log's message).
    pub fn resolve_reference(&self, text: &str) -> Result<ew_ids::Uuid, crate::Text> {
        // A tag typed in the window matches as the pages print it, composed (FT-2543).
        self.reference_target(&ew_mltext::to_nfc(text))
            .map(|id| id.as_uuid())
    }

    /// [`Session::resolve_reference`] as the record's ID.
    fn reference_target(&self, text: &str) -> Result<AnyId, crate::Text> {
        match text.split_once(':') {
            Some(("id", uuid)) => {
                let id: AnyId = serde_json::from_value(Value::String(uuid.to_owned()))
                    .map_err(|_| text!("refusal-ref-not-uuid", text))?;
                if !ew_commands::holds_record(&self.world().model, id) {
                    return Err(text!("refusal-ref-no-record", text));
                }
                Ok(id)
            }
            Some(("section", number)) => {
                let number: u16 = number
                    .parse()
                    .map_err(|_| text!("refusal-ref-section-number", text))?;
                let q = self.query();
                q.sections()
                    .iter()
                    .find(|(_, s)| s.number == number)
                    .map(|(id, _)| id.cast())
                    .ok_or_else(|| text!("refusal-ref-no-section", text, number.to_string()))
            }
            Some(("tag", tag)) => self.tag_target(tag, text),
            Some(("folio", label)) => {
                let q = self.query();
                let order = q.get::<PageOrder>(());
                let mut pages = order.entries.iter().filter_map(|e| match e.page {
                    PageRef::Drawn(id) if e.folio == label => Some(id),
                    _ => None,
                });
                let Some(first) = pages.next() else {
                    return Err(text!("refusal-ref-no-folio", text));
                };
                match pages.count() {
                    0 => Ok(first.cast()),
                    more => Err(text!("refusal-ref-folio-many", text, (more + 1).to_string())),
                }
            }
            // A bare tag (`-101Q1`, a CP as `-X1031:5`) stands for `tag:<tag>` when one device prints it.
            _ => self.tag_target(text, text).map_err(|reason| {
                if reason.key() == "refusal-ref-no-tag" {
                    text!("refusal-ref-no-tag-forms", text)
                } else {
                    reason
                }
            }),
        }
    }

    /// The one device whose derived tag prints `tag` (short form or full designation). When several do, the
    /// error names their full designations, so the caller can pick one; it never guesses.
    fn tag_target(&self, tag: &str, text: &str) -> Result<AnyId, crate::Text> {
        let q = self.query();
        let mut matches: Vec<(AnyId, String)> = q
            .devices()
            .ids()
            .filter_map(|id| {
                let t = q.get::<DeviceTag>(id);
                let t = t.as_ref().as_ref()?;
                (t.full == tag || t.short() == tag).then(|| (id.cast(), t.full.to_string()))
            })
            .collect();
        match matches.len() {
            0 => Err(text!("refusal-ref-no-tag", text)),
            1 => Ok(matches.remove(0).0),
            n => {
                // Each candidate by its full designation and its ID, so a duplicate designation still names
                // which record is meant.
                matches.sort_by(|a, b| (&a.1, a.0.as_uuid()).cmp(&(&b.1, b.0.as_uuid())));
                let names = matches
                    .into_iter()
                    .map(|(id, full)| text!("refusal-ref-candidate", full, id.as_uuid().to_string()))
                    .collect();
                Err(text!(
                    "refusal-ref-ambiguous",
                    text,
                    n.to_string(),
                    ew_commands::comma_joined(names).unwrap_or_else(|| crate::Text::bare(""))
                ))
            }
        }
    }

    /// The connection point that `text` names, as an endpoint's JSON (`{"cp": [function, idx]}`): its device's tag
    /// (the resolver of [`Session::resolve_reference`]) and the point's designation, as the pages print it
    /// (`-104A1:A`, a terminal's `-X1011:L1/a`). The grid's endpoint rows are typed so.
    ///
    /// # Errors
    ///
    /// The reason, by key: no device prints the tag, the device has no such point or several, or the text is no pin.
    pub(crate) fn endpoint_by_text(&self, text: &str) -> Result<Value, crate::Text> {
        let t = text.trim();
        let q = self.query();
        let mut refusal = None;
        // The designation is what follows the last `/` or `:`; a terminal's tag holds a `:` itself (`-X1011:L1/a`).
        for (at, _) in t.rmatch_indices(['/', ':']) {
            let (tag, designation) = (&t[..at], &t[at + 1..]);
            if tag.is_empty() || designation.is_empty() {
                continue;
            }
            let device: Id<Device> = match self.tag_target(tag, t) {
                Ok(id) => id.cast(),
                Err(why) => {
                    refusal = refusal.or(Some(why));
                    continue;
                }
            };
            let found: Vec<(Id<Function>, u16)> = q
                .idx()
                .functions_of_device(device)
                .flat_map(|f| {
                    q.get::<FunctionCps>(f)
                        .iter()
                        // A terminal's point is printed by its level's clamp, a repeated designation with its `#n`.
                        .filter(|c| {
                            c.designation == designation
                                || ew_derive::cp_label(&q, ew_derive::CpRef::new(f, c.idx)) == t
                        })
                        .map(|c| (f, c.idx))
                        .collect::<Vec<_>>()
                })
                .collect();
            match found.as_slice() {
                [(function, idx)] => {
                    return Ok(serde_json::json!({ "cp": [function.as_uuid().to_string(), idx] }));
                }
                [] => {
                    let mut points: Vec<String> = q
                        .idx()
                        .functions_of_device(device)
                        .flat_map(|f| {
                            q.get::<FunctionCps>(f)
                                .iter()
                                .map(|c| c.designation.clone())
                                .collect::<Vec<_>>()
                        })
                        .collect();
                    points.sort();
                    points.dedup();
                    // A device without points (a terminal strip, `-X1011` of `-X1011:L1`) is not the one meant.
                    if !points.is_empty() {
                        return Err(text!(
                            "refusal-input-pin-none",
                            tag,
                            designation,
                            points.join(", ")
                        ));
                    }
                }
                _ => return Err(text!("refusal-input-pin-many", tag, designation)),
            }
        }
        Err(refusal.unwrap_or_else(|| text!("refusal-input-pin-form", t)))
    }

    /// `params` with every `{"ref": …}` replaced by what it names in the current model; `Err` with the
    /// reason a reference cannot be resolved.
    fn resolve_refs(&self, params: &Value) -> Result<Value, crate::Text> {
        match params {
            Value::Object(map) if map.len() == 1 && map.contains_key("ref") => {
                let Some(text) = map["ref"].as_str() else {
                    return Err(text!("refusal-ref-not-text"));
                };
                let id = self.reference_target(text)?;
                match text.split_once(':') {
                    // An `id:` reference stands for its own text, as written.
                    Some(("id", uuid)) => Ok(Value::String(uuid.to_owned())),
                    _ => serde_json::to_value(id).map_err(|e| crate::Text::bare(e.to_string())),
                }
            }
            Value::Object(map) => map
                .iter()
                .map(|(k, v)| Ok((k.clone(), self.resolve_refs(v)?)))
                .collect::<Result<Map<_, _>, _>>()
                .map(Value::Object),
            Value::Array(items) => items
                .iter()
                .map(|v| self.resolve_refs(v))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::Array),
            other => Ok(other.clone()),
        }
    }
}

impl Session {
    /// `params` of `command` with the tag forms of `plc.bind_channel` (see the module documentation) replaced
    /// by IDs; other commands' parameters unchanged.
    fn tag_forms(&self, command: &str, params: Value) -> Result<Value, String> {
        if command != BindChannel::NAME {
            return Ok(params);
        }
        let Value::Object(mut map) = params else {
            return Ok(params);
        };
        let q = self.query();
        if let Some(text) = map.get("channel").and_then(Value::as_str).filter(|t| !is_uuid(t)) {
            let id = self.channel_by_name(&q, text)?;
            map.insert("channel".into(), Value::String(id.as_uuid().to_string()));
        }
        if let Some(Value::Object(cp)) = map.get_mut("endpoint").and_then(|e| e.get_mut("cp")) {
            let designation = match cp.remove("designation") {
                None => None,
                Some(Value::String(d)) => Some(d),
                Some(_) => return Err("`designation` names a CP by its printed designation, a text".into()),
            };
            let function: Id<Function> = match cp.get("function").and_then(Value::as_str) {
                Some(text) if !is_uuid(text) => self.function_by_name(&q, text, designation.as_deref())?,
                Some(text) => serde_json::from_value(Value::String(text.trim().to_owned()))
                    .map_err(|_| format!("`{text}`: not a UUID"))?,
                None => return Ok(Value::Object(map)),
            };
            cp.insert("function".into(), Value::String(function.as_uuid().to_string()));
            if let Some(d) = designation {
                let idx = cp_by_designation(&q, function, &d)?;
                cp.insert("idx".into(), Value::from(idx));
            }
        }
        Ok(Value::Object(map))
    }

    /// The channel `<module tag>#<number>` or `<module tag>:<designation>` names.
    fn channel_by_name(&self, q: &Q, text: &str) -> Result<Id<Channel>, String> {
        let module_of = |tag: &str| -> Result<Id<Device>, String> {
            let id: Id<Device> = self.tag_target(tag, text).map_err(|t| t.english())?.cast();
            if q.devices()
                .get(id)
                .is_some_and(|d| d.aspects.plc_module.is_some())
            {
                Ok(id)
            } else {
                Err(format!("`{text}`: {tag} is not a PLC module"))
            }
        };
        if let Some((tag, number)) = text.rsplit_once('#') {
            let module = module_of(tag)?;
            let channels = q.get::<ModuleChannelIds>(module);
            let n: Option<u16> = number.trim().parse().ok();
            return match channels.iter().find(|(c, _)| Some(*c) == n) {
                Some((_, id)) => Ok(*id),
                None => Err(format!(
                    "`{text}`: {tag} has no channel {number}; its channels are {}",
                    candidates(channels.iter().map(|(c, _)| format!("{tag}#{c}")))
                )),
            };
        }
        let Some((tag, designation)) = text.rsplit_once(':') else {
            return Err(format!(
                "`{text}`: a channel is `<module tag>#<number>`, `<module tag>:<designation>` or an ID"
            ));
        };
        let module = module_of(tag)?;
        let texts = q.get::<ChannelTexts>(module);
        let named = |id: &Id<Channel>| -> String {
            texts
                .iter()
                .find(|(c, _)| c == id)
                .and_then(|(_, t)| t.designation.clone())
                .unwrap_or_default()
        };
        let channels = q.get::<ModuleChannelIds>(module);
        let matches: Vec<(u16, Id<Channel>)> = channels
            .iter()
            .filter(|(_, id)| named(id) == designation)
            .copied()
            .collect();
        match matches.as_slice() {
            [(_, id)] => Ok(*id),
            [] => Err(format!(
                "`{text}`: no channel of {tag} is designated `{designation}`; its channels are {}",
                candidates(channels.iter().map(|(_, id)| format!("{tag}:{}", named(id))))
            )),
            many => Err(format!(
                "`{text}` is ambiguous: {} channels of {tag} are designated `{designation}` ({}); name one by its \
                 number",
                many.len(),
                candidates(many.iter().map(|(n, _)| format!("{tag}#{n}")))
            )),
        }
    }

    /// The function `<device tag>` or `<device tag>:<slot>` names; a device tag alone names the device's one function,
    /// or its one function with a CP designated `designation`.
    fn function_by_name(&self, q: &Q, text: &str, designation: Option<&str>) -> Result<Id<Function>, String> {
        let (device, tag, slot): (Id<Device>, &str, Option<&str>) = match self.tag_target(text, text) {
            Ok(id) => (id.cast(), text, None),
            Err(whole) => match (whole.english(), text.rsplit_once(':')) {
                (whole, Some((tag, slot))) if !tag.is_empty() && !slot.is_empty() => (
                    self.tag_target(tag, text).map_err(|_| whole)?.cast(),
                    tag,
                    Some(slot),
                ),
                (whole, _) => return Err(whole),
            },
        };
        let mut functions: Vec<(String, Id<Function>)> = q
            .idx()
            .functions_of_device(device)
            .map(|f| (crate::output::join::slot_of(q, f), f))
            .collect();
        functions.sort();
        let listed = |fs: &[(String, Id<Function>)]| candidates(fs.iter().map(|(s, _)| format!("{tag}:{s}")));
        let has_cp = |f: Id<Function>| {
            designation.is_none_or(|d| q.get::<FunctionCps>(f).iter().any(|c| c.designation == d))
        };
        let matches: Vec<(String, Id<Function>)> = functions
            .iter()
            .filter(|(s, f)| slot.is_none_or(|slot| s == slot) && has_cp(*f))
            .cloned()
            .collect();
        match matches.as_slice() {
            [(_, f)] => Ok(*f),
            [] if functions.is_empty() => Err(format!("`{text}`: {tag} has no function")),
            [] => Err(format!(
                "`{text}`: no function of {tag} matches{}; its functions are {}",
                designation.map_or_else(String::new, |d| format!(" with a CP `{d}`")),
                listed(&functions)
            )),
            many => Err(format!(
                "`{text}` is ambiguous: {} functions of {tag} match ({}); name one as `<tag>:<slot>`",
                many.len(),
                listed(many)
            )),
        }
    }
}

/// The index of `function`'s one CP designated `designation`.
fn cp_by_designation(q: &Q, function: Id<Function>, designation: &str) -> Result<u16, String> {
    let cps = q.get::<FunctionCps>(function);
    let found: Vec<u16> = cps
        .iter()
        .filter(|c| c.designation == designation)
        .map(|c| c.idx)
        .collect();
    match found.as_slice() {
        [idx] => Ok(*idx),
        [] => Err(format!(
            "the function has no CP designated `{designation}`; its CPs are {}",
            candidates(cps.iter().map(|c| c.designation.clone()))
        )),
        many => Err(format!(
            "{} CPs of the function are designated `{designation}`; name one by `idx` ({})",
            many.len(),
            candidates(many.iter().map(u16::to_string))
        )),
    }
}

/// Up to five candidates, joined, with the count of the rest (`a, b, c, d, e and 3 more`); `none` for none.
fn candidates(items: impl Iterator<Item = String>) -> String {
    let all: Vec<String> = items.collect();
    if all.is_empty() {
        return "none".to_owned();
    }
    let shown = all.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
    match all.len().saturating_sub(5) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// Whether `text` is a UUID (the ID form of a parameter).
fn is_uuid(text: &str) -> bool {
    ew_ids::Uuid::parse_str(text.trim()).is_ok()
}
