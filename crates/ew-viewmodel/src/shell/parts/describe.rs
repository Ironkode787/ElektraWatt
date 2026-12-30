// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! parts' sections of the describe text (ADR-0035 amendment 5, decision 5): the column mapping step, the lines of Parts
//! with its stock place, and the lines of its drawing, each a read of parts' lens that `describe` calls where the
//! section stood, so the order of the text cannot change.

use super::State;
use crate::describe::user;
use crate::key;
use crate::shell::whole::Area;
use crate::strings;
use crate::strings::Key;

impl Area<State> {
    /// Parts' list and the open part (`parts_lines`), then where the open part stands in the project's workshop stock.
    pub(crate) fn place_lines(
        &self,
        place: &crate::shell::parts_place_state::PartsPlace,
        lines: &mut Vec<String>,
    ) {
        parts_lines(place, lines);
        // Where the open part stands in the project's workshop stock.
        match self.open_stock_place() {
            Some(crate::shell::parts::stock::StockPlace::In { place, of }) => {
                lines.push(format!("  stock {place} of {of}"))
            }
            Some(crate::shell::parts::stock::StockPlace::Out { .. }) => lines.push("  stock out".to_owned()),
            None => {}
        }
    }

    /// The drawing in Parts: its strip, its name and what keeps it from being saved.
    pub(crate) fn editor_lines(
        &self,
        editor: &crate::shell::symbol_document::SymbolEditor,
        lines: &mut Vec<String>,
    ) {
        lines.push(format!("drawing \"{}\"", editor.strip().unwrap_or_default()));
        lines.push(format!(
            "  field \"{}\": \"{}\"",
            strings::text(key!("symbol-name")),
            crate::shell::symbol_document::display_name(&editor.draft)
        ));
        for issue in editor.draft.validate() {
            lines.push(format!(
                "  error \"{}\"",
                strings::format(Key::run_time(issue.code), &[&issue.detail])
            ));
        }
    }

    /// The column mapping step while open: `card mapping "list.csv" source "list" saved`, one `column` line per
    /// column with its sample and member (`none`: not imported), and the importer's refusal of the map as `error`.
    pub(crate) fn parts_map_lines(&self, lines: &mut Vec<String>) {
        let Some(map) = self.parts_map() else {
            return;
        };
        let mut head = format!(
            "card mapping \"{}\" source \"{}\"",
            user(&map.file),
            user(&map.source)
        );
        if map.saved {
            head.push_str(" saved");
        }
        if let crate::shell::parts_map::MapKind::Report(target) = map.kind {
            head.push_str(match target {
                ew_api::eplan::ReportTarget::Devices => " report devices",
                ew_api::eplan::ReportTarget::Terminals => " report terminals",
                ew_api::eplan::ReportTarget::Connections => " report connections",
            });
        }
        lines.push(head);
        for c in &map.columns {
            let member = c
                .member
                .as_deref()
                .map_or_else(|| "none".to_owned(), |m| format!("\"{}\"", user(m)));
            lines.push(format!(
                "  column \"{}\" sample \"{}\" member {member}",
                user(&c.header),
                user(&c.sample)
            ));
        }
        if let Some(e) = &map.error {
            lines.push(format!(
                "  error \"{}\"",
                user(&crate::shell::tools::rejected_words(e))
            ));
        }
    }
}

/// The lines of Parts: its list's query and rows, then the open part's where it lives, its fields, its tables and
/// forms.
fn parts_lines(place: &crate::shell::parts_place_state::PartsPlace, lines: &mut Vec<String>) {
    lines.push(format!(
        "parts \"{}\" scope {}",
        user(&place.query),
        place.scope.word()
    ));
    if let Some(strip) = place.strip() {
        lines.push(format!("  strip \"{}\"", user(&strip)));
    }
    for row in &place.found {
        lines.push(format!(
            "  row \"{}\" \"{}\" {}{}",
            user(&row.offer.part_number),
            user(&row.offer.manufacturer),
            user(&crate::shell::parts::parts_place::lives_words(
                &row.lives,
                row.mine_too
            )),
            if row.lacks_something() { " lacks" } else { "" }
        ));
    }
    if let Some(shown) = place.set.as_deref() {
        set_lines(shown, place.set_shown(), lines);
    }
    // Several parts selected: each by its number, the fields they share with the value or `mixed`.
    if let Some(many) = place.many.as_deref() {
        let numbers: Vec<String> = many
            .numbers()
            .into_iter()
            .map(|(n, _)| format!("\"{}\"", user(&n)))
            .collect();
        lines.push(format!(
            "  many {}{}",
            numbers.join(" "),
            if many.changed { " changed" } else { "" }
        ));
        for (field, text) in &many.fields {
            match text {
                Some(t) => lines.push(format!("    field {field} \"{}\"", user(t))),
                None => lines.push(format!("    field {field} mixed")),
            }
        }
        if let Some(e) = many.error_words() {
            lines.push(format!("    error \"{}\"", user(&e)));
        }
    }
    let Some(open) = &place.sheet else {
        // New part…'s question: each card by its start's name and title, or the part to start from.
        match place.asking {
            Some(crate::shell::parts_place_state::Asking::WhatIsIt) => {
                for s in ew_api::parts::STARTS {
                    if let Some(card) = s.card {
                        lines.push(format!(
                            "  start {} \"{}\"",
                            s.name,
                            strings::text(strings::Key::run_time(card.word))
                        ));
                    }
                }
            }
            Some(crate::shell::parts_place_state::Asking::LikeWhich) => {
                lines.push(format!("  asks \"{}\"", strings::text(key!("parts-like-which"))));
            }
            None => {}
        }
        return;
    };
    lines.push(format!(
        "  open \"{}\" {}{}",
        user(&open.title()),
        user(&crate::shell::parts::parts_place::lives_words(
            &open.lives,
            open.mine_too
        )),
        if open.changed { " changed" } else { "" }
    ));
    for lack in &open.lacks {
        lines.push(format!("  lacks \"{}\"", user(&strings::render(&lack.text()))));
    }
    if let Some(m) = &open.missing {
        lines.push(format!("  missing \"{}\"", user(m)));
    }
    let d = &open.sheet;
    for f in ew_api::identity_fields() {
        lines.push(format!(
            "  field \"{}\" \"{}\"",
            crate::shell::parts_place_state::field_label(f),
            user(d.text(f))
        ));
    }
    // The groups the sheet lists, then the declared rows and tables of the listed groups.
    let words: Vec<&str> = d.sections().iter().map(|s| s.name()).collect();
    lines.push(format!("  groups {}", words.join(" ")));
    let listed = d.sections();
    for (i, document) in d.documents.iter().enumerate() {
        lines.push(format!(
            "  document {} \"{}\" \"{}\" \"{}\"",
            i + 1,
            user(&document.title),
            user(&super::documents::kind_word(&document.kind_word())),
            user(&super::documents::source_words(document))
        ));
    }
    for row in d.rows.iter().filter(|r| listed.contains(&r.group)) {
        lines.push(format!(
            "  field \"{}\" \"{}\"",
            crate::shell::parts_place_state::field_label(row.path),
            user(&row.text)
        ));
    }
    for table in d.tables.iter().filter(|t| listed.contains(&t.group)) {
        for (i, cells) in table.rows.iter().enumerate() {
            let cells: Vec<String> = table
                .columns
                .iter()
                .zip(cells)
                .map(|((m, _), text)| format!("{m} \"{}\"", user(text)))
                .collect();
            let key = table
                .keys
                .get(i)
                .map(|k| format!(" \"{}\"", user(k)))
                .unwrap_or_default();
            lines.push(format!("  {} {}{key} {}", table.path, i + 1, cells.join(" ")));
        }
    }
    for (k, v) in &d.tech {
        lines.push(format!("  tech \"{}\" \"{}\"", user(k), user(v)));
    }
    for (i, r) in d.bus.iter().enumerate() {
        let cells: Vec<String> = ew_api::bus_members()
            .map(|m| format!("{m} \"{}\"", user(r.text(m))))
            .collect();
        lines.push(format!("  bus {} {}", i + 1, cells.join(" ")));
    }
    if !d.plc.role.trim().is_empty() {
        let cells: Vec<String> = ew_api::PLC_MEMBERS
            .iter()
            .map(|m| format!("{m} \"{}\"", user(d.plc.text(m))))
            .collect();
        lines.push(format!("  plc {}", cells.join(" ")));
    }
    if d.text("kind") == "cable" {
        let cells: Vec<String> = ew_api::CABLE_MEMBERS
            .iter()
            .map(|m| format!("{m} \"{}\"", user(d.text(&format!("cable.{m}")))))
            .collect();
        lines.push(format!("  cable {}", cells.join(" ")));
        for r in &d.cable.table {
            lines.push(format!("  core \"{}\" \"{}\"", user(&r.core), user(&r.colour)));
        }
        if let Some(reads) = d.cable.preview(strings::LengthOf::Library.comma(), d.name()) {
            lines.push(format!("  reads \"{}\"", user(&reads)));
        }
        if let Some(says) = crate::shell::parts_place_state::tick_and_unit_says(d) {
            lines.push(format!("  says \"{}\"", user(&says.line)));
        }
    }
    let none = || strings::text(key!("part-none")).to_owned();
    let functions = if d.functions.is_empty() {
        none()
    } else {
        d.functions
            .iter()
            .map(strings::render)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let cps = if d.pins.is_empty() {
        none()
    } else {
        d.pins
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    lines.push(format!(
        "  read-only \"{}\" \"{}\"",
        strings::text(key!("part-field-functions")),
        user(&functions)
    ));
    lines.push(format!(
        "  read-only \"{}\" \"{}\"",
        strings::text(key!("part-field-cps")),
        user(&cps)
    ));
    for (word, value) in d.also_stored() {
        lines.push(format!(
            "  read-only \"{}\" \"{}\"",
            strings::text(Key::run_time(word)),
            user(&value)
        ));
    }
    let source = match &d.library {
        Some(name) => format!("library \"{}\"", user(&strings::render(name))),
        None => "project".to_owned(),
    };
    lines.push(format!("  source {source} version \"{}\"", user(&d.version)));
    for m in &d.messages {
        let label = crate::shell::parts_place_state::field_label(&m.field);
        lines.push(format!(
            "  invalid \"{}\" \"{}\"",
            user(&label),
            user(&crate::strings::render(&m.text))
        ));
    }
    if let Some(err) = open
        .error
        .as_ref()
        .map(|e| e.words(crate::shell::parts_place_state::field_label))
    {
        lines.push(format!("  error: {err}"));
    }
}

/// The lines of an import's set in Parts: the file and its counts; while it shows, a table's mapping (each column, its
/// first value and the field it goes to, the map's refusal), each row with its chip and the sentence of What was read,
/// and the shown row's fields.
fn set_lines(shown: &crate::shell::parts_place_state::ImportSet, middle: bool, lines: &mut Vec<String>) {
    let (new, changed, same, refused) = shown.set.as_ref().map_or((0, 0, 0, 0), |s| s.counts());
    lines.push(format!(
        "  set \"{}\" new {new} changed {changed} same {same} refused {refused}",
        user(&shown.file)
    ));
    if !middle {
        return;
    }
    if let Some(s) = (shown.set.as_ref()).and_then(|s| s.above_said(strings::rule_language())) {
        lines.push(format!("  \"{}\"", user(&s)));
    }
    if let Some(map) = &shown.map {
        lines.push(format!(
            "  map source \"{}\"{}",
            user(&map.source),
            if map.saved { " saved" } else { "" }
        ));
        for c in &map.columns {
            lines.push(format!(
                "    column \"{}\" \"{}\" {}",
                user(&c.header),
                user(&c.sample),
                c.member.as_deref().unwrap_or("-")
            ));
        }
        if let Some(e) = map.error_text() {
            lines.push(format!("    refused \"{}\"", user(&e)));
        }
    }
    for s in crate::shell::parts::project_stays(shown) {
        lines.push(format!("  \"{}\"", user(&s)));
    }
    for (i, r) in shown.set.iter().flat_map(|s| &s.rows).enumerate() {
        lines.push(format!(
            "  set-row \"{}\" \"{}\" {}{}{}",
            user(&r.number),
            user(&r.maker),
            user(crate::shell::parts::row_chip(&r.status)),
            if r.lacks() { " lacks" } else { "" },
            if shown.row == Some(i) { " shown" } else { "" }
        ));
        if let Some(s) = crate::shell::parts::row_sentence(r) {
            lines.push(format!("    \"{}\"", user(&s)));
        }
    }
    for s in crate::shell::parts::file_lines(shown) {
        lines.push(format!("  \"{}\"", user(&s)));
    }
    let not_listed = (shown.set.as_ref()).and_then(|s| s.not_listed_said(strings::rule_language()));
    if let Some(s) = not_listed {
        lines.push(format!("  \"{}\"", user(&s)));
    }
    for (path, text) in &shown.texts {
        lines.push(format!("  as-it-will-be {path} \"{}\"", user(text)));
    }
}
