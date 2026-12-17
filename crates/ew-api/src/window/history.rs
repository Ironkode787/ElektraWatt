// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The history panel's rows (doc 16 §8.1): every entry of the undo stack with its label, its origin as
//! the panel prints it, whether it is an undo step or a marker line, its revision and the folios of
//! the pages its changes touch in the current model.
//!
//! **Pages.** The pages a commit's change feed names for the step's ops (`HistoryEntry::touched_pages`,
//! `ew_commands::affected_pages`: a panel layout page for its plate, rails, ducts and placements too), drawn pages
//! only, in page order, every one (a view shortens the list where it has no room). **Origin.** `GUI`,
//! `script <base name>` for a replayed command log, `external change`, `import`, else `Origin::label`. The shell's own
//! annotations (`quick fix <rule>`) are view state and stay in the shell.

use ew_commands::{Command, History, HistoryEntry, Origin};
use ew_derive::{PageOrder, PageRef, Q};
use ew_ids::Id;
use ew_model::Model;
use ew_schema::Page;

use crate::Session;
use crate::commands::{ApplyLayout, SetFields, SetProjectSettings};

/// The label of a `layout.apply` step that moves symbols: Arrange and route's (docs/design/06a-drafting.md §7.3). One
/// that moves none keeps its command's, Route's.
pub const ARRANGE_STEP: &str = "layout.arrange";

/// The label of a `project.settings.set` step: this prefix and the member it sets (`project.settings.set.frames`;
/// `supply` for every member of the supply), so that its Undo names what it changed. An old command log's alias
/// (`project.frames.set`) is recorded as the command with that member and reads the same.
pub const SETTINGS_STEP: &str = "project.settings.set.";

/// The label of a `project.settings.set` step that changes one drawing setting: this prefix and the setting
/// (`project.settings.set.drawing.wire_numbers`).
pub const DRAWING_STEP: &str = "project.settings.set.drawing.";

/// The label of a `fields.set` step: this prefix, the kind and the field's path (`fields.set.device/duty.cycles`), so
/// that its Undo names the field it set.
pub const FIELD_STEP: &str = "fields.set.";

/// One entry of the history.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HistoryRow {
    /// The entry's index in the stack (0 the oldest kept).
    pub index: usize,
    /// The label: the command's, or [`ARRANGE_STEP`] for a `layout.apply` that moves symbols, or for a
    /// `project.settings.set` [`DRAWING_STEP`] and the setting of one drawing setting, else [`SETTINGS_STEP`] and the
    /// member, or for a `fields.set` [`FIELD_STEP`], the kind and the path.
    pub label: String,
    /// The origin as the panel prints it.
    pub origin: String,
    /// Whether it is an undo step.
    pub step: bool,
    /// Whether it is a marker line that changed the model (undo cannot pass it).
    pub barrier: bool,
    /// The revision that committed it.
    pub rev: u64,
    /// The folios of the pages its changes touch, in page order, every one.
    pub pages: Vec<String>,
}

/// The history as the panel shows it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct HistoryView {
    /// Every entry, oldest first.
    pub rows: Vec<HistoryRow>,
    /// The number of applied entries: the entries at and above it are the redo branch.
    pub cursor: usize,
    /// The size of what the history keeps, its rows as compact JSON.
    pub bytes: usize,
    /// Its bound in bytes.
    pub max_bytes: usize,
    /// Its bound in steps.
    pub max_steps: usize,
}

/// The origin text of the panel: `GUI`, `script <base name>`, `external change`, `import`, else the label.
fn origin_text(origin: &Origin) -> String {
    match origin {
        Origin::Gui => "GUI".to_owned(),
        Origin::CmdLog { file } => {
            let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
            format!("script {base}")
        }
        Origin::External => "external change".to_owned(),
        Origin::Import { .. } => "import".to_owned(),
        other => other.label(),
    }
}

/// The label of a `project.settings.set` step that sets `set` (see [`HistoryRow::label`]).
fn settings_step(set: &SetProjectSettings) -> String {
    let member = set.member.as_str();
    let one_setting = set
        .value
        .as_object()
        .filter(|m| m.len() == 1)
        .and_then(|m| m.keys().next());
    match (member, one_setting) {
        ("drawing", Some(setting)) => format!("{DRAWING_STEP}{setting}"),
        (m, _) if m.starts_with("supply.") => format!("{SETTINGS_STEP}supply"),
        (m, _) => format!("{SETTINGS_STEP}{m}"),
    }
}

/// The label of the history entry `e` (see [`HistoryRow::label`]): the engine kept its command, so it reads as its struct.
fn label_of(e: &HistoryEntry) -> String {
    let command = e.command();
    if let Ok(Some(apply)) = command.parse::<ApplyLayout>()
        && !apply.parts.is_empty()
    {
        return ARRANGE_STEP.to_owned();
    }
    if let Ok(Some(set)) = command.parse::<SetProjectSettings>() {
        return settings_step(&set);
    }
    // A step the window named by the menu entry the person used keeps that name (`Session::label_last_step`).
    if e.label() == SetFields::NAME
        && let Ok(Some(set)) = command.parse::<SetFields>()
        && let Ok(serde_json::Value::String(kind)) = serde_json::to_value(set.kind)
    {
        return format!("{FIELD_STEP}{kind}/{}", set.path);
    }
    e.label().to_owned()
}

/// The folios of `pages` in page order, every one: a view that has no room for all of them shortens the list itself.
fn folios(q: &Q, pages: &[Id<Page>]) -> Vec<String> {
    q.get::<PageOrder>(())
        .entries
        .iter()
        .filter(|e| matches!(e.page, PageRef::Drawn(p) if pages.contains(&p)))
        .map(|e| e.folio.clone())
        .collect()
}

/// The rows of `history` over the current model `model`, read through `q`.
pub(super) fn view_of(history: &History, model: &Model, q: &Q) -> HistoryView {
    let limits = history.limits();
    let rows = history
        .entries()
        .iter()
        .enumerate()
        .map(|(index, e)| HistoryRow {
            index,
            label: label_of(e),
            origin: origin_text(e.origin()),
            step: e.is_step(),
            barrier: e.is_barrier(),
            rev: e.rev().0,
            pages: folios(q, &e.touched_pages(model)),
        })
        .collect();
    HistoryView {
        rows,
        cursor: history.cursor(),
        bytes: history.bytes(),
        max_bytes: limits.max_bytes,
        max_steps: limits.max_steps,
    }
}

impl Session {
    /// The history panel's view of the undo stack: every entry, oldest first, with its label, its
    /// origin text, its step and barrier flags, its revision and the folios of the pages its changes
    /// touch in the current model; the cursor and the bounds. One call per revision while the panel is open.
    pub fn history_view(&self) -> HistoryView {
        view_of(self.history(), self.engine.model(), &self.query())
    }

    /// The records the history entry `index` changes, labelled as [`Session::preview_entities`] labels them, from the
    /// current model (Show changes); empty for an index out of range.
    pub fn history_entities(&self, index: usize) -> Vec<crate::output::PreviewEntity> {
        let Some(entry) = self.history().entry(index) else {
            return Vec::new();
        };
        let Ok(diff) = entry.changes() else {
            return Vec::new();
        };
        crate::output::preview::entities_of(&diff, &self.query(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_texts() {
        assert_eq!(origin_text(&Origin::Gui), "GUI");
        assert_eq!(
            origin_text(&Origin::CmdLog {
                file: "scripts/b2.ewui".into()
            }),
            "script b2.ewui"
        );
        assert_eq!(origin_text(&Origin::External), "external change");
        assert_eq!(origin_text(&Origin::Import { lineage: "x".into() }), "import");
        assert_eq!(origin_text(&Origin::Merge), "merge");
    }
}
