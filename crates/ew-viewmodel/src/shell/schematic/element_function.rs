// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What it is… (`symbol.set_function`, doc 14 §4.18): which function an element imported from another drawing program is,
//! where the import could not tell. The form asks what it is and which pin each of its points is, both proposed; it is
//! about the elements selected, or about the devices of the part dialog it is opened from.

use ew_api::element_function::{BOX, ImportedElement, element_kinds, element_pins};
use ew_api::output::Uuid;
use serde_json::{Map, Value};

use super::State;
use crate::actions::ActionItem;
use crate::shell::parts::dialogs::PartsDialog;
use crate::shell::whole::Area;
use crate::shell::{Dialog, FormDialog, FormField, FormRow, FormTable, Mode, Outcome, failed, string_param};
use crate::strings;
use crate::{count_key, key};

/// The action, its command's name.
pub(in crate::shell) const SET_FUNCTION: &str = "symbol.set_function";

/// What an element may be, the box first, then by the words of the window's language.
fn functions() -> Vec<(String, String)> {
    let mut kinds: Vec<(String, String)> = element_kinds()
        .map(|k| (k.key.to_owned(), strings::render(&k.words)))
        .collect();
    kinds.sort_by(|a, b| a.1.cmp(&b.1));
    let unsaid = (BOX.to_owned(), strings::text(key!("symbol-what-box")).to_owned());
    std::iter::once(unsaid).chain(kinds).collect()
}

/// The pins a point may be of function `key`, each its index and its name, none of them first; one of several pins of one
/// name (a supply's two +) says which it is. An empty list for the box, whose points are all its own.
fn pin_choices(key: &str) -> Vec<(String, String)> {
    let pins = element_pins(key);
    if pins.is_empty() {
        return Vec::new();
    }
    let none = (
        String::new(),
        strings::text(key!("form-element-no-pin")).to_owned(),
    );
    let named = |name: &str, to: usize| pins[..to].iter().filter(|(_, n)| n == name).count();
    let choice = |(at, (idx, name)): (usize, &(u16, String))| {
        let words = match named(name, pins.len()) {
            1 => name.clone(),
            _ => format!("{name} ({})", named(name, at) + 1),
        };
        (idx.to_string(), words)
    };
    (std::iter::once(none))
        .chain(pins.iter().enumerate().map(choice))
        .collect()
}

impl Area<State> {
    /// The element What it is… is about, with a function drawn so: that of the devices of the open part dialog, else of
    /// the selection.
    fn element_asked(&self) -> Option<(Uuid, ImportedElement)> {
        let session = self.project_session()?;
        let records: Vec<Uuid> = match &self.dialog {
            Some(Dialog::Parts(PartsDialog::PartChoose(c))) => match &c.target {
                ew_api::PartTarget::Devices { devices, .. } => devices.clone(),
                _ => return None,
            },
            Some(Dialog::Form(f)) if f.action == SET_FUNCTION => {
                let said = f.fields.iter().find(|f| f.name == "element")?;
                vec![said.value.parse().ok()?]
            }
            _ => (self.tools.selection.items.iter())
                .map(|e| e.0.to_string().parse().ok())
                .collect::<Option<_>>()?,
        };
        session.imported_element_of(&records)
    }

    /// Whether What it is… has an element to ask about.
    pub(crate) fn element_to_say(&self) -> bool {
        self.element_asked().is_some()
    }

    /// What it is… for the element selected or the devices of the open part dialog (the head of Properties, the
    /// right-click menu); `None` for anything that no import made.
    pub fn element_link(&self) -> Option<ActionItem> {
        self.element_asked()?;
        self.menu_item(SET_FUNCTION)
    }

    /// [`Self::element_link`] in the part dialog, where no part of the element's kind can stand there: another kind may
    /// be what it is.
    pub fn part_element_link(&self) -> Option<ActionItem> {
        let Some(Dialog::Parts(PartsDialog::PartChoose(c))) = &self.dialog else {
            return None;
        };
        let of_its_kind = (c.offers.iter().enumerate())
            .any(|(i, o)| o.fit != ew_api::Fit::Other && c.cannot_stand(i).is_none());
        if of_its_kind { None } else { self.element_link() }
    }

    /// The form's table for function `key`: the element's points, each with the pin it is proposed as.
    fn points_table(&self, element: &ImportedElement, key: &str) -> Option<FormTable> {
        let lists = pin_choices(key);
        if lists.is_empty() {
            return None;
        }
        let pins = (self.project_session())
            .map(|s| s.proposed_element_pins(element, key))
            .unwrap_or_default();
        let rows = (element.points.iter().zip(pins).enumerate())
            .map(|(i, (point, pin))| FormRow {
                // A point the drawing gave no name is told by its place.
                key: if point.is_empty() {
                    strings::format(key!("form-element-point-unnamed"), &[&(i + 1).to_string()])
                } else {
                    point.clone()
                },
                cells: vec![pin.map(|idx| idx.to_string()).unwrap_or_default()],
            })
            .collect();
        Some(FormTable {
            name: "points",
            heading_key: key!("form-element-points"),
            fixed: true,
            key_label: key!("form-element-point"),
            add_key: key!("form-element-points"),
            columns: vec![(
                strings::text(key!("form-element-pin")).to_owned(),
                String::new(),
            )],
            rows,
            lists: vec![Vec::new(), lists],
            supply: Default::default(),
        })
    }

    /// The form after its What it is changed: that function's pins, proposed anew.
    pub(in crate::shell) fn element_form_follow(&mut self, changed: &str) {
        if changed != "function" {
            return;
        }
        let Some((_, element)) = self.element_asked() else {
            return;
        };
        let Some(Dialog::Form(form)) = &self.dialog else {
            return;
        };
        let key = (form.fields.iter())
            .find(|f| f.name == "function")
            .map(|f| f.value.clone())
            .unwrap_or_default();
        let table = self.points_table(&element, &key);
        if let Some(Dialog::Form(form)) = &mut self.dialog {
            form.table = table;
        }
    }

    /// `symbol.set_function {function?, points?, element?}` (What it is…): says the imported element is the starter
    /// function `function`, each of its points, in their order, the pin whose index its row of `points` gives; without
    /// `points` they are proposed by their names, else in order. `element` is a function drawn with the symbol, else the selection. In the
    /// window without `function` the form opens.
    pub(crate) fn act_set_element_function(&mut self, p: &Map<String, Value>) -> Outcome {
        let asked = match or_return!(string_param(p, "element")) {
            Some(id) => {
                let found = id.parse().ok().and_then(|id| {
                    self.project_session()?.imported_element_of(&[id])
                });
                match found {
                    Some(found) => Some(found),
                    None => return failed(key!("error-bad-param"), &["element"]),
                }
            }
            None => self.element_asked(),
        };
        let Some((id, element)) = asked else {
            return Outcome::refused(key!("reason-element-select"));
        };
        let Some(function) = or_return!(string_param(p, "function")).map(str::to_owned) else {
            return if self.mode == Mode::Gui {
                self.open_element_form(id, &element)
            } else {
                failed(key!("error-missing-param"), &["function"])
            };
        };
        // A row's one value is the index of its pin; a row without it is a point that is none of them.
        let pin = |row: &Value| match row.get("values").and_then(Value::as_object)?.values().next() {
            None => Some(None),
            Some(idx) => idx.as_str()?.parse().ok().map(Some),
        };
        let given = match p.get("points") {
            None => (self.project_session()).map(|s| s.proposed_element_pins(&element, &function)),
            Some(Value::Array(rows)) => rows.iter().map(pin).collect(),
            Some(_) => None,
        };
        let Some(given) = given.filter(|g| g.len() == element.points.len()) else {
            return failed(key!("error-bad-param"), &["points"]);
        };
        let cmd = (self.project_session())
            .and_then(|s| s.set_element_function(element.definition, &function, given));
        let Some(cmd) = cmd else {
            return failed(key!("error-bad-param"), &["function"]);
        };
        let out = self.commit_from_host(&cmd);
        self.form_done(SET_FUNCTION, out)
    }

    /// The form What it is… for `element`, drawn as function `id` is: what it is now, its points' pins, and how many
    /// elements the answer is for.
    fn open_element_form(&mut self, id: Uuid, element: &ImportedElement) -> Outcome {
        let field = |name: &'static str, label_key, options: Vec<(String, String)>, value: String| FormField {
            name: name.into(),
            label: None,
            label_key,
            choices: &crate::shell::choices::NONE,
            options,
            value,
        };
        let all = strings::format_count(count_key!("form-element-all"), element.drawn);
        let form = FormDialog {
            action: SET_FUNCTION,
            title_key: key!("action-symbol-set-function"),
            ok_key: key!("dialog-apply"),
            fields: vec![
                field(
                    "function",
                    key!("form-element-what"),
                    functions(),
                    element.function.to_owned(),
                ),
                field(
                    "element",
                    key!("form-element-applies"),
                    vec![(id.to_string(), all)],
                    id.to_string(),
                ),
            ],
            error: None,
            table: self.points_table(element, element.function),
        };
        self.open_dialog(Dialog::Form(form))
    }
}
