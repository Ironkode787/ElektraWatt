// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! properties' section of the describe text (ADR-0035 amendment 5, decision 5): the property grid's lines, a read
//! of properties' lens that `describe` calls where the section stood, so the order of the text cannot change.

use super::State;
use crate::describe::user;
use crate::properties::{Provenance, RowValue};
use crate::shell::whole::Area;
use crate::strings;

impl Area<State> {
    /// The property grid's lines, after the navigator's; none while the pane is closed.
    pub(crate) fn properties_lines(&self, lines: &mut Vec<String>) {
        let props = self.property_grid();
        let (true, Some(sheet)) = (self.properties_shown(), props.sheet()) else {
            return;
        };
        let kinds: Vec<String> = sheet
            .header
            .kinds
            .iter()
            .map(|(k, n)| format!("{k} {n}"))
            .collect();
        let kinds = if kinds.is_empty() {
            String::new()
        } else {
            format!(" kinds {}", kinds.join(" "))
        };
        lines.push(format!(
            "properties \"{}\" items {}{kinds}",
            user(&sheet.header.title),
            sheet.header.items
        ));
        // The fact line under the title, as the window draws it.
        let facts: Vec<String> = crate::properties::fact_line(sheet, crate::properties::face_of(sheet))
            .into_iter()
            .map(|f| f.text)
            .collect();
        if !facts.is_empty() {
            lines.push(format!("properties facts \"{}\"", user(&facts.join(" \u{b7} "))));
        }
        for f in &sheet.header.findings {
            lines.push(format!(
                "properties finding {} \"{}\" \"{}\"",
                f.severity,
                user(&f.rule),
                user(&f.message)
            ));
        }
        if let Some(r) = &sheet.read_only {
            lines.push(format!("properties read-only \"{}\"", user(r)));
        }
        if sheet.missing > 0 {
            lines.push(format!("properties missing {}", sheet.missing));
        }
        if sheet.sections.is_empty() {
            let reason = crate::properties::empty_sheet_text(sheet);
            lines.push(format!("properties none \"{}\"", user(&reason)));
        }
        // The sheet as its face lays it out (doc 16 §6.1): the Key rows, each topic's line (a closed one with its summary)
        // and its rows while it is open, More, the Advanced rows only while they are shown; under a filter the rows found,
        // each topic's under its caption.
        lines.push(format!("  face {}", crate::properties::face_of(sheet).id));
        for block in self.properties_layout() {
            match block {
                crate::properties::Block::Divider(title) => {
                    lines.push(format!("  section \"{}\"", user(&title)));
                }
                crate::properties::Block::Topic(t) if t.open => {
                    lines.push(format!("  topic \"{}\" open", user(&t.title)));
                }
                crate::properties::Block::Topic(t) => lines.push(format!(
                    "  topic \"{}\" closed \"{}\"",
                    user(&t.title),
                    user(&t.summary)
                )),
                crate::properties::Block::Caption(title) => {
                    lines.push(format!("  caption \"{}\"", user(&title)));
                }
                crate::properties::Block::Rows { rows, .. } => {
                    for v in rows {
                        lines.push(row_line(sheet, v.section, v.row));
                    }
                }
            }
        }
        let advanced = crate::properties::advanced_count(sheet, self.properties_filter());
        if advanced > 0 {
            let state = if self.properties_show_advanced() {
                "shown"
            } else {
                "hidden"
            };
            lines.push(format!("  advanced {advanced} {state}"));
        }
        if let Some(row) = self.properties_row() {
            lines.push(format!("  focus row \"{}\"", user(&row)));
        }
        if let Some(e) = props.edit() {
            lines.push(format!(
                "  editing \"{}\" buffer \"{}\"",
                user(&e.row),
                user(&e.buffer)
            ));
        }
        if let Some((row, message)) = props.error() {
            lines.push(format!("  error \"{}\" \"{}\"", user(row), user(&message)));
        }
        if let Some(c) = props.choices() {
            let texts: Vec<String> = c.items.iter().map(|(t, _)| format!("\"{}\"", user(t))).collect();
            // The highlighted choice (Up, Down) by its index: `selected <i>`.
            let highlight = c.index.map_or_else(String::new, |i| format!(" selected {i}"));
            lines.push(format!(
                "  choices \"{}\" {} {}{highlight}",
                user(&c.row),
                c.items.len(),
                texts.join(" ")
            ));
        }
        if let Some(p) = props.popup() {
            lines.push(format!("  popup {} \"{}\"", p.word(), user(p.row())));
        }
    }
}

/// One row's line: key, label, value, provenance, read-only reason, actions.
fn row_line(
    sheet: &crate::properties::PropertySheet,
    section: &crate::properties::SheetSection,
    row: &crate::properties::PropRow,
) -> String {
    let label = crate::properties::row_label(section, row);
    let mut line = format!("    row \"{}\" \"{}\"", user(&row.key), user(&label));
    if crate::properties::is_header(section, row) {
        line.push_str(" group");
        return line;
    }
    match &row.value {
        RowValue::One { text, .. } => line.push_str(&format!(" \"{}\"", user(text))),
        RowValue::Varies { count, texts } => {
            line.push_str(&format!(" varies {count}"));
            for t in texts {
                line.push_str(&format!(" \"{}\"", user(t)));
            }
        }
        RowValue::Absent => line.push_str(" none"),
    }
    let prov = provenance_words(&row.provenance);
    if !prov.is_empty() {
        line.push(' ');
        line.push_str(&prov);
    }
    if let Some(reason) = crate::properties::read_only_reason(sheet, section, row) {
        line.push_str(&format!(" read-only \"{}\"", user(&reason)));
    }
    if !row.actions.is_empty() {
        let words: Vec<&str> = row.actions.iter().map(|a| a.word()).collect();
        line.push_str(&format!(" actions {}", words.join(" ")));
    }
    line
}

/// The provenance of a row in the describe text: its word and quoted chip text (UUIDs left out).
fn provenance_words(p: &Provenance) -> String {
    match p {
        Provenance::Authored => "authored".to_owned(),
        Provenance::Inherited { from } => format!("inherited \"{}\"", user(&strings::render(from))),
        Provenance::Derived { via } => format!("derived \"{}\"", user(&strings::render(via))),
        Provenance::Overridden { note } => format!("overridden \"{}\"", user(&strings::render(note))),
        Provenance::Frozen { note } => format!("frozen \"{}\"", user(&strings::render(note))),
        Provenance::Library { item } => format!("library \"{}\"", user(&strings::render(item))),
        Provenance::Generated { block } => format!("generated \"{}\"", user(&strings::render(block))),
        Provenance::Varies { .. } => String::new(),
    }
}
