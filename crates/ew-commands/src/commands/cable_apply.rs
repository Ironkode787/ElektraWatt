// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `cable.apply`: what the Cable form applies, in one transaction (doc 08 §7.2, the Cable form).

use ew_ids::Id;
use ew_schema::{Device, Kind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{Command, Outcome};
use crate::commands::common::{KindName, TargetRef};
use crate::commands::{
    AddConductors, AssignPart, ConductorSpec, CreateCable, DeleteSelection, SetFields, SetManyFields,
};
use crate::error::CmdError;
use crate::meta::CommandMeta;
use crate::proxy::UuidS;
use crate::tx::TxBuilder;

/// The cable `cable.apply` changes (`{"existing": id}`), or the one it makes (`{"new": cable.create's parameters}`).
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum CableApplied {
    /// An existing cable.
    Existing(#[schemars(with = "UuidS")] Id<Device>),
    /// A new cable, made as `cable.create` makes it.
    New(Box<CreateCable>),
}

/// `cable.apply`: the Cable form's Apply (doc 08 §7.2) as **one** transaction and one undo step: the cable made
/// (`new`, as `cable.create`) or the `existing` cable's cores the type does not have yet added with their wires (as
/// `conductor.add`), its fields set (its tag, its cores' cross-section and colour, the wires that change core or leave,
/// as `fields.set_many`), the cores the type does not name deleted after their wires left them (as `edit.delete`), the
/// part whose number the type is given to it (`part`, as `part.assign`, which finds the part's cores there), then
/// its length and its tick Pre-assembled set (`cable.length`, `cable.pre_assembled`, as `fields.set`). Each step is the named command's, with its refusals in words;
/// a refusal at any step leaves the project as it was. Outcome: the cable (none when the deleted targets took it),
/// with every step's notices.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ApplyCable {
    /// The cable changed, or the one made.
    pub cable: CableApplied,
    /// The cores the cable does not have yet, with their wires.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub add: Vec<ConductorSpec>,
    /// The fields set, each the parameters of one `fields.set` without `copies`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<SetFields>,
    /// The cores deleted, after the wires left them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub delete: Vec<TargetRef>,
    /// The part the cable gets, the parameters of the `part.assign` for it; absent: its part stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Box<AssignPart>>,
    /// The cable's length as `fields.set` takes `cable.length`; absent: as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<Value>,
    /// Whether the cable is pre-assembled (doc 08 §7.3); absent: as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_assembled: Option<bool>,
}

impl Command for ApplyCable {
    const NAME: &'static str = "cable.apply";

    fn meta() -> CommandMeta {
        CommandMeta::edit(Self::NAME)
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<Outcome, CmdError> {
        let mut notices = Vec::new();
        let mut step = |out: Outcome| notices.extend(out.notices);
        let cable = match &self.cable {
            CableApplied::New(create) => {
                let out = create.run(tx)?;
                let made = out.primary.map(|(_, id)| id.cast::<Device>());
                step(out);
                made.ok_or_else(|| CmdError::internal("cable.create makes a cable"))?
            }
            CableApplied::Existing(id) => {
                if tx.require::<Device>(*id)?.aspects.cable.is_none() {
                    return tx.reject(text!("refusal-conductor-not-cable"));
                }
                *id
            }
        };
        if !self.add.is_empty() {
            step(
                AddConductors {
                    cable,
                    conductors: self.add.clone(),
                }
                .run(tx)?,
            );
        }
        if !self.edits.is_empty() {
            step(
                SetManyFields {
                    edits: self.edits.clone(),
                    copies: Vec::new(),
                }
                .run(tx)?,
            );
        }
        if !self.delete.is_empty() {
            step(
                DeleteSelection {
                    targets: self.delete.clone(),
                }
                .run(tx)?,
            );
        }
        if let Some(assign) = &self.part {
            if assign.devices != [cable] {
                return Err(CmdError::invalid_params(
                    Self::NAME,
                    "/part/devices",
                    text!("refusal-params-device-gone"),
                ));
            }
            step(assign.run(tx)?);
        }
        let fields = [
            ("cable.length", self.length.clone()),
            ("cable.pre_assembled", self.pre_assembled.map(Value::Bool)),
        ];
        for (path, value) in fields {
            let Some(value) = value else { continue };
            step(
                SetFields {
                    kind: KindName::Device,
                    targets: vec![cable.cast()],
                    path: path.to_owned(),
                    value,
                    copies: Vec::new(),
                }
                .run(tx)?,
            );
        }
        Ok(Outcome {
            // None when the deleted targets took the cable itself.
            primary: tx.exists::<Device>(cable).then(|| (Kind::Device, cable.cast())),
            counts: None,
            notices,
        })
    }
}
