// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command registry (doc 17 §2.1): the single list of commands with their metadata and parameter
//! schemas, and the untyped [`AnyCommand`] of scripts, plugins and MCP.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use schemars::generate::SchemaSettings;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::command::{Command, DynCommand, Outcome};
use crate::error::CmdError;
use crate::meta::{CommandMeta, Cost};
use crate::tx::TxBuilder;

type ParseFn = fn(Value) -> Result<Box<dyn DynCommand>, ew_schema::SchemaError>;

/// One registered command type.
#[derive(Clone)]
pub struct RegisteredCommand {
    meta: CommandMeta,
    schema: Value,
    parse: ParseFn,
    /// [`Command::alias_params`] of the type.
    alias_params: fn(&str, Value) -> Value,
}

impl RegisteredCommand {
    /// The metadata.
    pub fn meta(&self) -> &CommandMeta {
        &self.meta
    }

    /// The parameter schema (JSON Schema 2020-12, titled with the command name).
    pub fn schema(&self) -> &Value {
        &self.schema
    }
}

impl std::fmt::Debug for RegisteredCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegisteredCommand")
            .field("meta", &self.meta)
            .finish_non_exhaustive()
    }
}

/// The registry of command types, keyed by canonical name, with aliases.
#[derive(Clone, Debug, Default)]
pub struct CommandRegistry {
    entries: BTreeMap<&'static str, RegisteredCommand>,
    aliases: BTreeMap<&'static str, &'static str>,
}

/// Whether a name has the form `[a-z_]+ "." [a-z_.]+` (doc 17 §2.1).
fn valid_name(name: &str) -> bool {
    let Some((head, tail)) = name.split_once('.') else {
        return false;
    };
    !head.is_empty()
        && head.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        && !tail.is_empty()
        && tail
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'.')
}

/// The parameter schema of a command type.
fn params_schema<C: Command>() -> Value {
    let generator = SchemaSettings::draft2020_12().into_generator();
    let mut schema = generator.into_root_schema_for::<C>().to_value();
    if let Value::Object(map) = &mut schema {
        map.insert("title".into(), Value::String(C::NAME.into()));
    }
    schema
}

/// `params`, the parameters of a command from outside the program's types (a person's text through
/// [`AnyCommand::named`], a script's line, `ew apply`), with every text in Unicode Normalization Form C (FT-2543): an
/// accent typed or pasted as a character of its own is the same text as the composed one, so it is taken as the formats
/// store it, never refused for its form (doc 05 §3.1). The one door of a person's text into a command. An ID, a hash,
/// base64 bytes and a number are ASCII, which the form leaves as it is, and no command names a file on disk, so only
/// text changes.
fn composed(mut params: Value) -> Value {
    ew_schema::normalize_nfc(&mut params);
    params
}

fn parse<C: Command>(params: Value) -> Result<Box<dyn DynCommand>, ew_schema::SchemaError> {
    let cmd: C = ew_schema::from_value_tracked(&params)?;
    Ok(Box::new(cmd))
}

impl CommandRegistry {
    /// An empty registry.
    pub fn new() -> CommandRegistry {
        CommandRegistry::default()
    }

    /// The registry of every built-in command ([`crate::commands::register_all`]).
    pub fn builtin() -> &'static CommandRegistry {
        static BUILTIN: OnceLock<CommandRegistry> = OnceLock::new();
        BUILTIN.get_or_init(|| {
            let mut r = CommandRegistry::new();
            crate::commands::register_all(&mut r);
            r
        })
    }

    /// Registers a command type.
    ///
    /// # Panics
    ///
    /// If `C::meta().name` differs from `C::NAME`, a name or alias is malformed, or a name or alias is
    /// taken: a registry is built once from code, so these are programming errors.
    pub fn register<C: Command>(&mut self) {
        let meta = C::meta();
        assert_eq!(meta.name, C::NAME, "CommandMeta.name must equal Command::NAME");
        for name in std::iter::once(&meta.name).chain(meta.aliases) {
            assert!(valid_name(name), "malformed command name `{name}`");
            assert!(
                !self.entries.contains_key(name) && !self.aliases.contains_key(name),
                "command name `{name}` registered twice"
            );
        }
        for alias in meta.aliases {
            self.aliases.insert(alias, meta.name);
        }
        self.entries.insert(
            meta.name,
            RegisteredCommand {
                meta,
                schema: params_schema::<C>(),
                parse: parse::<C>,
                alias_params: C::alias_params,
            },
        );
    }

    /// The command registered under a canonical name or an alias.
    pub fn get(&self, name: &str) -> Option<&RegisteredCommand> {
        let canonical = self.aliases.get(name).copied().unwrap_or(name);
        self.entries.get(canonical)
    }

    /// The command of `cmd`'s name and its parameters in the command's own form ([`Command::alias_params`] for a name
    /// that is an alias); [`CmdError::UnknownCommand`] for an unknown name.
    fn entry_and_params(&self, cmd: &AnyCommand) -> Result<(&RegisteredCommand, Value), CmdError> {
        let entry = self.get(&cmd.name).ok_or_else(|| CmdError::UnknownCommand {
            name: cmd.name.clone(),
        })?;
        let params = if cmd.name == entry.meta.name {
            cmd.params.clone()
        } else {
            (entry.alias_params)(&cmd.name, cmd.params.clone())
        };
        Ok((entry, params))
    }

    /// Every registered command in name order.
    pub fn commands(&self) -> impl Iterator<Item = &RegisteredCommand> + '_ {
        self.entries.values()
    }

    /// Every canonical name in order.
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.entries.keys().copied()
    }

    /// Deserialises an untyped command into the typed command. The name is looked up first (an unknown name is
    /// [`CmdError::UnknownCommand`] whatever the parameters are), then every text of the parameters is brought into
    /// the composed form ([`composed`]), then the size limits of [`crate::check_limits`] are applied to the parameter
    /// document (a text's length measured composed), then it is read into the command struct, which refuses a wrong
    /// parameter at the JSON Pointer of the offending value ([`crate::error::params_error`]).
    pub fn resolve(&self, cmd: &AnyCommand) -> Result<Box<dyn DynCommand>, CmdError> {
        let (entry, params) = self.entry_and_params(cmd)?;
        let name = entry.meta.name;
        let params = composed(params);
        crate::limits::refuse_over_limits(name, &params)?;
        (entry.parse)(params).map_err(|e| crate::error::params_error(name, "", &e))
    }

    /// Deserialises an untyped command that this registry's own typed command produced
    /// ([`AnyCommand::of`] in a [`crate::Preview`] or a history step) without checking its size limits again: the
    /// re-run path of [`crate::Engine::commit`].
    pub(crate) fn parse_trusted(&self, cmd: &AnyCommand) -> Result<Box<dyn DynCommand>, CmdError> {
        let (entry, params) = self.entry_and_params(cmd)?;
        let name = entry.meta.name;
        (entry.parse)(params).map_err(|e| crate::error::params_error(name, "", &e))
    }

    /// The snapshot files of `crates/ew-commands/schemas/`: one `<name>.schema.json` per command and an
    /// `index.json` catalogue, as `(file name, contents)` sorted by name. Canonical text: two-space
    /// indentation, keys sorted, LF and a final newline.
    pub fn schema_files(&self) -> Vec<(String, String)> {
        fn render(value: &Value) -> String {
            let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
            text.push('\n');
            text
        }
        let mut files: Vec<(String, String)> = self
            .entries
            .values()
            .map(|e| (format!("{}.schema.json", e.meta.name), render(&e.schema)))
            .collect();
        let catalogue: Vec<Value> = self
            .entries
            .values()
            .map(|e| {
                let m = &e.meta;
                json!({
                    "name": m.name,
                    "cost": m.cost,
                    "undoable": m.undoable,
                    "exposure": m.exposure,
                    "aliases": m.aliases,
                    "confirmation": m.confirmation,
                    "schema": format!("{}.schema.json", m.name),
                })
            })
            .collect();
        files.push(("index.json".into(), render(&json!({ "commands": catalogue }))));
        files.sort();
        files
    }
}

/// An untyped command: a name (or alias) and its parameters as JSON, from scripts, plugins, MCP and
/// command logs (doc 17 §2.1).
///
/// An [`crate::Engine`] resolves an `AnyCommand` once against its own registry (it finds the value through
/// [`DynCommand::as_any_command`]) and never validates it again. The [`DynCommand`] impl below is a
/// convenience for code outside an engine: it resolves through the built-in registry, which applies the size
/// limits and validates the parameters against the command's JSON Schema, once per [`DynCommand::cost`] and
/// once per [`DynCommand::run`] call.
///
/// It has no default: a command is made from its struct (`AnyCommand::of`) or named by its type
/// (`AnyCommand::named`), never from an empty name and members assigned after.
///
/// ```compile_fail
/// let _ = ew_commands::AnyCommand::default();
/// ```
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct AnyCommand {
    /// The command name or alias.
    pub name: String,
    /// The parameters.
    pub params: Value,
}

impl AnyCommand {
    /// The JSON form of a typed command (the journal records the canonical name).
    pub fn of(cmd: &dyn DynCommand) -> Result<AnyCommand, CmdError> {
        Ok(AnyCommand {
            name: cmd.name().into(),
            params: cmd.to_json()?,
        })
    }

    /// The command `C` with `members` as its parameters, handed on unread: the one way to make a command of the text a
    /// person typed (a form's field, a wizard's answer, a cable's type) without a struct. The command is named by its
    /// type (a reference search for `C` finds the site, and a misspelt name does not compile); the members are read
    /// and refused only by the engine, on the route of the form that sent them, in its words and at the field. A
    /// site whose values the program holds in their types writes the struct and [`AnyCommand::of`] instead.
    pub fn named<C: Command>(members: Value) -> AnyCommand {
        AnyCommand {
            name: C::NAME.to_owned(),
            params: members,
        }
    }

    /// The typed command `C` read back from a command held as an `AnyCommand` (a preview's, a pending edit's, a history
    /// step's), read as the registry reads it: `Ok(None)` when this is another command; under `C`'s name or an alias
    /// (the parameters as [`Command::alias_params`] gives them) `Ok(Some(_))`, or the refusal
    /// [`CommandRegistry::resolve`] gives parameters `C` does not read.
    ///
    /// An `AnyCommand` is the untyped command: it is validated when an engine admits it, and the type does not say
    /// whether that happened. A command the engine kept (a preview's, a history step's) was read; one the shell built
    /// and has not committed yet may carry a person's input the reader refuses. The caller decides what a misread
    /// means at its place: `let Ok(Some(x)) = kept.parse::<C>() else { … }` for a kept command.
    pub fn parse<C: Command>(&self) -> Result<Option<C>, CmdError> {
        let params = if self.name == C::NAME {
            self.params.clone()
        } else if C::meta().aliases.contains(&self.name.as_str()) {
            C::alias_params(&self.name, self.params.clone())
        } else {
            return Ok(None);
        };
        ew_schema::from_value_tracked(&composed(params))
            .map(Some)
            .map_err(|e| crate::error::params_error(C::NAME, "", &e))
    }

    fn resolved(&self) -> Result<Box<dyn DynCommand>, CmdError> {
        CommandRegistry::builtin().resolve(self)
    }
}

/// The name reported for an [`AnyCommand`] whose name is not registered.
const UNKNOWN: &str = "unknown.command";

impl DynCommand for AnyCommand {
    fn name(&self) -> &'static str {
        CommandRegistry::builtin()
            .get(&self.name)
            .map_or(UNKNOWN, |e| e.meta.name)
    }

    fn meta(&self) -> CommandMeta {
        CommandRegistry::builtin()
            .get(&self.name)
            .map_or(CommandMeta::edit(UNKNOWN), |e| e.meta)
    }

    fn cost(&self, model: &ew_model::Model) -> Cost {
        self.resolved().map_or(Cost::Interactive, |c| c.cost(model))
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        self.resolved()?.run(tx)
    }

    fn to_json(&self) -> Result<Value, CmdError> {
        Ok(self.params.clone())
    }

    fn as_any_command(&self) -> Option<&AnyCommand> {
        Some(self)
    }
}
