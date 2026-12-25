// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `symbol.set_function` (`SetSymbolFunction`): What it is…, which function an element imported from another drawing
//! program is, where the import could not tell (doc 14 §4.18).

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_schema::{Discipline, FnDef, LibCopy, LibDocument, Sha256, starter};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::join::JoinClass;
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;

/// `symbol.set_function` (`SetSymbolFunction`): says what an imported element is (doc 14 §4.18). Its function
/// definition, one for every element drawn with its symbol, is written as the starter function `function` by the
/// importer's own filling ([`ew_schema::starter::filled`]): that function's category, contact kind and inner links, and
/// each point what its pin is. The points keep their indices, so no wire moves and no drawing changes. One undo step;
/// a re-import keeps the definition the project holds, and so what was said.
///
/// Rejected: a definition no import made; a terminal made something else and something else made a terminal, which
/// stands on a strip (the symbol map of the import binds it); a pin given to two points. Invalid: a `function` that is no
/// function definition; `pins` of another length than the definition's points, or a pin the function does not have.
/// Outcome: the definition.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SetSymbolFunction {
    /// The imported function definition the project holds.
    #[schemars(with = "UuidS")]
    pub definition: Id<FnDef>,
    /// The function it is: a library document (`lib/` JSON form) of the kind `fndef`.
    pub function: Value,
    /// The pin of each point, in the order of the definition's points: its index in `function`, or null for a point that
    /// is none of its pins.
    pub pins: Vec<Option<u16>>,
}

impl Command for SetSymbolFunction {
    const NAME: &'static str = "symbol.set_function";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let held = tx.require::<LibCopy<FnDef>>(self.definition)?;
        if held.library_id.as_uuid() != tx.project().id.as_uuid() || !starter::imported(&held.item) {
            return tx.reject(text!("refusal-symbol-function-not-imported"));
        }
        let at = "/function";
        let (doc, _) = crate::commands::library::read_copy(Self::NAME, at, &self.function)?;
        let LibDocument::Fndef(function) = doc else {
            return Err(CmdError::invalid_params(
                Self::NAME,
                at,
                text!("refusal-library-embed-kind"),
            ));
        };
        let stands_on_a_strip = |def: &FnDef| JoinClass::of(def) == JoinClass::None;
        if stands_on_a_strip(&held.item) || stands_on_a_strip(&function.item) {
            return tx.reject(text!("refusal-symbol-function-terminal"));
        }
        let mut given = BTreeSet::new();
        for (i, pin) in self.pins.iter().enumerate() {
            let Some(pin) = pin else { continue };
            let of_it = (function.item.cps.iter())
                .find(|c| c.idx == *pin && matches!(c.discipline, Discipline::Electrical));
            let Some(cp) = of_it else {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    format!("/pins/{i}"),
                    text!("refusal-symbol-function-pins"),
                ));
            };
            if !given.insert(*pin) {
                return tx.reject(text!(
                    "refusal-symbol-function-pin-twice",
                    cp.designation.as_str()
                ));
            }
        }
        if self.pins.len() != held.item.cps.len() {
            return Err(CmdError::invalid_params(
                Self::NAME,
                "/pins",
                text!("refusal-symbol-function-pins"),
            ));
        }
        let mut after = (*held).clone();
        after.item = starter::filled(&held.item, &function.item, Some(&self.pins));
        if let Some(hash) = ew_format::library_copy_hash(&LibDocument::Fndef(after.clone())) {
            after.sha256 = Sha256(hash);
        }
        tx.update::<LibCopy<FnDef>>(self.definition, |c| *c = after)?;
        Ok(Outcome::primary((ew_schema::Kind::Fndef, self.definition.cast())))
    }
}
