// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The actions of the symbol editor's Properties: `parts.field` on a row of the symbol's short sheet and `symbol.prop`,
//! which sets a row for every selected thing that has it ([`crate::shell::symbol_document::Sheet`]).

use crate::key;
use crate::shell::parts::State;
use crate::shell::symbol_document::{Item, Sheet, Why, as_it_reads, cp_texts_follow, value_of, why};
use crate::shell::whole::Area;
use serde_json::{Map, Value, json};

impl Area<State> {
    /// The editor's Properties (`None` while the editor does not show).
    pub fn symbol_sheet(&self) -> Option<Sheet> {
        let editor = self.symbol_editor()?;
        Some(editor.sheet(&self.symbol_text_styles()))
    }

    /// `parts.field {field: symbol.<key>, value}` on the drawing: sets a field of the symbol's short sheet (`name`,
    /// `what`; `reviewed`, an import's review); one undo step. A value it does not take is refused in words.
    pub(in crate::shell::parts) fn set_symbol_field(&mut self, key: &str, value: &str) -> Result<(), Why> {
        let editor = self
            .symbol_editor
            .as_mut()
            .ok_or_else(|| why(key!("symbol-not-open"), &[]))?;
        if let Some(why) = &editor.locked {
            return Err(why.clone());
        }
        let value = match key {
            "reviewed" => Value::Bool(value == "true"),
            _ => Value::String(value.to_owned()),
        };
        let mut doc = serde_json::to_value(&editor.draft).map_err(as_it_reads)?;
        if !editor.set_symbol(&mut doc, key, &value) {
            return Err(why(key!("symbol-prop-invalid"), &[]));
        }
        if key == "what" {
            editor.kept_what = false;
        }
        if key == "name" {
            editor.unnamed = false;
        }
        editor.take(&doc)
    }

    /// `symbol.prop {key, value}`: sets a row of the drawing's Properties for every selected thing that has it; one
    /// undo step. A value the row does not take, or nothing selected, is refused in words.
    pub(in crate::shell::parts) fn symbol_prop(&mut self, p: &Map<String, Value>) -> Result<(), Why> {
        let key = super::text(p, "key");
        let value = p.get("value").cloned().unwrap_or(Value::Null);
        let refused = || why(key!("symbol-prop-invalid"), &[]);
        let value = match self.symbol_sheet() {
            Some(sheet) => sheet.typed(key, value).ok_or_else(refused)?,
            None => value,
        };
        let editor = self
            .symbol_editor
            .as_ref()
            .ok_or_else(|| why(key!("symbol-not-open"), &[]))?;
        let selection = editor.selection.clone();
        // A part's piece: a connection point's Name is the part's pin, the same value as Pins on the Part tab
        // (`parts.field pieces[i].pins`, doc 07 §5.6); the drawing's function stays as it is.
        if let (super::Drawing::Piece(piece), "name", [Item::Cp(i)]) =
            (&editor.purpose, key, selection.as_slice())
        {
            let name = value
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(refused)?;
            let fn_cp = (editor.draft.symbol.cps.as_slice().get(*i))
                .map(|c| c.fn_cp)
                .ok_or_else(refused)?;
            let at = (editor.draft.function.cps.iter())
                .position(|c| c.idx == fn_cp)
                .filter(|k| *k < piece.pins.len())
                .ok_or_else(refused)?;
            let mut pins = piece.pins.clone();
            pins[at] = name.to_owned();
            let field = format!("pieces[{}].pins", piece.index);
            return match self.dispatch("parts.field", &json!({"field": field, "value": pins.join(", ")})) {
                crate::shell::Outcome::Done => {
                    if let Some(super::Drawing::Piece(p)) =
                        self.symbol_editor.as_mut().map(|e| &mut e.purpose)
                    {
                        p.pins = pins;
                    }
                    Ok(())
                }
                crate::shell::Outcome::Failed { message } => Err(as_it_reads(message)),
                _ => Err(refused()),
            };
        }
        let param = |pairs: Value| pairs.as_object().cloned().unwrap_or_default();
        // The rows other operations set: a connection point's discipline and function pin.
        match (key, selection.as_slice()) {
            ("discipline" | "pin", items) if !items.is_empty() => {
                let (original, history) = (editor.draft.clone(), editor.undo.clone());
                for item in items {
                    let Item::Cp(i) = item else { return Err(refused()) };
                    let editor = self.symbol_editor.as_ref().ok_or_else(refused)?;
                    let idx = editor
                        .draft
                        .symbol
                        .cps
                        .iter()
                        .as_slice()
                        .get(*i)
                        .ok_or_else(refused)?
                        .idx;
                    let params = if key == "pin" {
                        let pin = value.as_str().and_then(|s| s.parse::<u16>().ok());
                        json!({ "cp": idx, "fn_cp": pin.ok_or_else(refused)? })
                    } else {
                        json!({ "cp": idx, "discipline": value })
                    };
                    self.symbol_operation(
                        if key == "pin" { "map_cp" } else { "discipline" },
                        &param(params),
                    )?;
                }
                // Several points changed are one step of the history.
                if let Some(editor) = &mut self.symbol_editor {
                    editor.undo = history;
                    if editor.draft != original {
                        let changed = std::mem::replace(&mut editor.draft, original);
                        editor.replace(changed);
                    }
                }
                return Ok(());
            }
            _ => {}
        }
        let editor = self
            .symbol_editor
            .as_mut()
            .ok_or_else(|| why(key!("symbol-not-open"), &[]))?;
        let mut doc = serde_json::to_value(&editor.draft).map_err(as_it_reads)?;
        if selection.is_empty() {
            return Err(refused());
        } else {
            let mut any = false;
            for item in &selection {
                // A point moved or given another edge takes the text that writes its number with it.
                let before = matches!(item, Item::Cp(_))
                    .then(|| value_of(&doc, *item).cloned())
                    .flatten();
                let done = editor.set_item(&mut doc, *item, key, &value);
                if let (true, Some(before), "x" | "y" | "dir") = (done, &before, key) {
                    cp_texts_follow(&mut doc, before, &selection);
                }
                any |= done;
            }
            if !any {
                return Err(refused());
            }
        }
        editor.take(&doc)?;
        // The style chosen for a text is the one the next text takes.
        if key == "style"
            && let Some(style) = value.as_str().filter(|s| !s.is_empty())
        {
            editor.text_style = Some(style.to_owned());
        }
        Ok(())
    }
}
