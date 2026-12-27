// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! properties' entries of the context menu (ADR-0035 amendment 5, decision 5): the builders whose entries are all
//! properties' handlers, the connection point's menu the window asks for (`Whole::cp_menu`) and the entries
//! through a Properties row that the whole's assembler (`shell/context_menu.rs`) calls through properties' lens
//! where they stood.

use serde_json::json;

use crate::actions::ActionItem;
use crate::key;
use crate::shell::properties::State;
use crate::shell::whole::Area;
use crate::strings;

impl Area<State> {
    /// The canvas context menu's entries for the connection point `cp` (its ID) under the pointer: "Rename pin
    /// <label>…" (`cp.rename`) and "Mark -102F2:13 not used" / "Mark -102F2:13 used" (`cp.unused`), disabled with their
    /// reason in a read-only project; empty for a point the page on show does not draw.
    pub fn cp_menu(&self, cp: ew_api::output::Uuid) -> Vec<ActionItem> {
        let Some(point) = self
            .canvas()
            .and_then(|c| c.page().tables.cps.iter().find(|c| c.id == cp))
            .cloned()
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if let Some(mut item) = self.menu_item("cp.rename") {
            item.params = serde_json::json!({
                "function": point.function.to_string(),
                "idx": point.idx,
            });
            item.label = strings::format(key!("canvas-cp-rename"), &[&point.label]);
            out.push(item);
        }
        if let Some(mut item) = self.menu_item("cp.unused") {
            let unused = self.cp_unused(point.function, point.idx);
            item.params = serde_json::json!({
                "function": point.function.to_string(),
                "idx": point.idx,
                "on": !unused,
            });
            let label = if unused {
                key!("canvas-cp-used")
            } else {
                key!("canvas-cp-unused")
            };
            item.label = strings::format(label, &[&point.label]);
            out.push(item);
        }
        out
    }

    /// A fluid line's line kinds (the line-kind picker), each as Line: `<kind>`, checked for its own, through
    /// the Properties row `connection/line_kind`.
    pub(in crate::shell) fn line_kind_entries(&self, current: Option<&str>, out: &mut Vec<ActionItem>) {
        for &word in strings::LINE_KINDS {
            let kind = strings::lookup(&format!("choice-{word}")).unwrap_or(word);
            let label = strings::format(key!("canvas-line-kind"), &[kind]);
            let params = json!({"row": "connection/line_kind", "value": word});
            out.extend(self.aimed("props.set", params, label).map(|mut i| {
                i.checked = current == Some(word);
                i
            }));
        }
    }

    /// In a project without a medium, the usual media of New medium…: Medium: Compressed air, 6 bar…, each made
    /// and set through the Properties row `row` of the thing under the pointer in one step.
    pub(in crate::shell) fn usual_medium_entries(
        &self,
        row: &str,
        session: &ew_api::Session,
        out: &mut Vec<ActionItem>,
    ) {
        if !session.media().is_empty() {
            return;
        }
        let of = strings::LengthOf::project(Some(session));
        for (words, value) in crate::shell::creation::medium_preset_choices(of) {
            let label = strings::format(key!("canvas-line-medium"), &[&words]);
            out.extend(self.aimed("props.set", json!({ "row": row, "value": value }), label));
        }
    }
}
