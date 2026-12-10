// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Page ▸ Copy pages… (`pages.copy`, doc 06 §3.6, "A copy of pages"): the marked pages copied for a second installation
//! by the rule of its form (a folio offset or the page after which the copies go, a structure node of the copy's own,
//! renamed titles, frozen tags and interruption-point names). `Session::copy_pages` composes the one `page.copy`; the
//! shell previews it on the `page-copy` card, which says what the copy leaves out, what continues outside it and which
//! titles change, and Apply commits it (one undo step) with a toast naming the new folios.

use super::dialogs::PagesCardOrigin;
use serde_json::{Map, Value};

use super::State;
use crate::key;
use crate::properties::Card;
use crate::shell::CardOrigin;
use crate::shell::forms::{COPY_PAGES, FormDialog, FormField, FormTable};
use crate::shell::whole::Area;
use crate::shell::{Dialog, Mode, Outcome, failed, string_param};
use crate::strings;
use ew_api::commands::{Command as _, CopyPages};

/// The `rename` parameter: an object of old and new texts (`{"6": "7"}`, a script), or the form table's rows
/// (`[{"name": old, "values": {<the column's words>: new}}]`); rows without an old text are skipped.
fn rename_param(p: &Map<String, Value>) -> Result<Vec<(String, String)>, Outcome> {
    let bad = || failed(key!("error-bad-param"), &["rename"]);
    match p.get("rename") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Object(m)) => m
            .iter()
            .map(|(from, to)| Ok((from.clone(), to.as_str().ok_or_else(bad)?.to_owned())))
            .collect(),
        Some(Value::Array(rows)) => {
            let mut out = Vec::new();
            for row in rows {
                let from = row.get("name").and_then(Value::as_str).ok_or_else(bad)?;
                if from.is_empty() {
                    continue;
                }
                // The table's one column, whatever its words in the window's language.
                let to = row
                    .get("values")
                    .and_then(Value::as_object)
                    .and_then(|m| m.values().next())
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                out.push((from.to_owned(), to.to_owned()));
            }
            Ok(out)
        }
        Some(_) => Err(bad()),
    }
}

/// A refusal of the copy says that it is the copy's ("Copy pages: …"), as a refusal of its parameters already does.
fn copy_refused(out: Outcome) -> Outcome {
    match out {
        Outcome::Failed { message } if !message.starts_with(strings::command_title(CopyPages::NAME)) => {
            Outcome::Failed {
                message: strings::format(key!("page-copy-refused"), &[&message]),
            }
        }
        other => other,
    }
}

impl Area<State> {
    /// The structure nodes the form offers to replace: those the copied `pages` and their devices stand in (their own or
    /// their section's, `Session::copied_page_nodes`), each by its ID and full designation (`=PLANT.P01`), in the one
    /// order of the structure, after "none: the copies keep their function and location".
    fn copy_node_options(&self, pages: &[ew_api::output::Uuid]) -> Vec<(String, String)> {
        let mut out = vec![(
            String::new(),
            strings::text(key!("form-page-copy-node-none")).to_owned(),
        )];
        if let Some(project) = &self.project {
            out.extend(
                project
                    .session
                    .copied_page_nodes(pages)
                    .into_iter()
                    .map(|(id, designation)| (id.to_string(), designation)),
            );
        }
        out
    }

    /// The node a `node` parameter names: its ID, or its designation with its aspect's sign (`+CAB`). Refused in words
    /// for text that is neither.
    fn copy_node(&self, text: &str) -> Result<ew_api::output::Uuid, Outcome> {
        let Some((_, aspect)) = crate::shell::creation::SIGNS
            .iter()
            .find(|(sign, _)| text.starts_with(sign))
        else {
            return text
                .parse()
                .map_err(|_| failed(key!("error-page-copy-node-unknown"), &[text]));
        };
        self.structure_node(aspect, text)
            .map(|id| id.as_uuid())
            .map_err(|message| Outcome::Failed { message })
    }

    /// `pages.copy {pages?, offset?, after?, node?, code?, rename?}` (Page ▸ Copy pages…, the page row's right-click
    /// menu): the pages `pages` (folios), else the marked pages (else the Pages cursor's page), copied by the rule:
    /// `offset` added to each folio number, else after the folio `after` (default the last copied page); the
    /// structure node `node` (an ID or a designation such as `+CAB`) replaced in the copy by the node of code `code`
    /// beside it; `rename` the old and new texts of page titles and descriptions, frozen tags and interruption-point
    /// names (`{"6": "7"}`). Without an offset or `after` the window opens the form (offset, after, node, code and the
    /// rename table, its first row empty); headless the copies go after the last copied page. It opens the `page-copy`
    /// card; Apply commits one `page.copy`.
    pub(crate) fn act_pages_copy(&mut self, p: &Map<String, Value>) -> Outcome {
        let submitted = self.in_form_of(COPY_PAGES);
        let out = self.pages_copy(p);
        // The form that just opened stays; a submitted one closes on its card or keeps its refusal.
        if !submitted && self.in_form_of(COPY_PAGES) {
            return out;
        }
        self.form_done(COPY_PAGES, out)
    }

    fn pages_copy(&mut self, p: &Map<String, Value>) -> Outcome {
        let pages = or_return!(self.macro_pages(p, false));
        // The refusals name the form's fields, which a script's parameters are named after, never the parameters.
        let offset = match crate::shell::bulk::uint_param(p, "offset") {
            Ok(offset) => offset,
            Err(_) => {
                let typed = match p.get("offset") {
                    Some(Value::String(s)) => s.trim().to_owned(),
                    Some(v) => v.to_string(),
                    None => String::new(),
                };
                return failed(key!("error-page-copy-offset"), &[&typed]);
            }
        };
        let text = |name: &str| -> Result<String, Outcome> {
            Ok(string_param(p, name)?
                .map(|s| s.trim().to_owned())
                .unwrap_or_default())
        };
        let (after, node, code) = match (text("after"), text("node"), text("code")) {
            (Ok(a), Ok(n), Ok(c)) => (a, n, c),
            (Err(e), ..) | (_, Err(e), _) | (.., Err(e)) => return e,
        };
        let rename = or_return!(rename_param(p));
        let last = self
            .page_rows()
            .iter()
            .find(|r| pages.last() == Some(&r.id))
            .map(|r| r.folio.clone())
            .unwrap_or_default();
        let rule = offset.is_some() || !after.is_empty() || p.contains_key("pages");
        if !rule && self.mode == Mode::Gui && !self.in_form_of(COPY_PAGES) {
            let field = |name: &'static str, label_key, value: String| FormField {
                label: None,
                name: name.into(),
                label_key,
                choices: &crate::shell::choices::NONE,
                options: Vec::new(),
                value,
            };
            let form = FormDialog {
                action: COPY_PAGES,
                title_key: key!("page-copy-title"),
                ok_key: key!("dialog-page-copy"),
                fields: vec![
                    field("offset", key!("form-page-copy-offset"), String::new()),
                    field("after", key!("form-page-copy-after"), last),
                    FormField {
                        options: self.copy_node_options(&pages),
                        ..field("node", key!("form-page-copy-node"), String::new())
                    },
                    field("code", key!("form-page-copy-code"), String::new()),
                ],
                error: None,
                table: Some(FormTable {
                    name: "rename",
                    heading_key: key!("form-page-copy-rename"),
                    fixed: false,
                    key_label: key!("form-page-copy-rename-old"),
                    add_key: key!("form-page-copy-rename-add"),
                    columns: vec![(
                        strings::text(key!("form-page-copy-rename-new")).to_owned(),
                        String::new(),
                    )],
                    // One empty row to fill, its hint in the field (an old text prefilled read as a label).
                    rows: vec![crate::shell::forms::FormRow {
                        key: String::new(),
                        cells: vec![String::new()],
                    }],
                }),
            };
            return self.open_dialog(Dialog::Form(form));
        }
        let folios = match offset {
            Some(n) => ew_api::CopyFolios::Offset(n),
            None => {
                let folio = if after.is_empty() { last } else { after };
                match ew_api::output::PageRow::by_folio(self.page_rows(), &folio) {
                    Some(r) if !r.generated => ew_api::CopyFolios::After(r.id),
                    Some(_) => return failed(key!("error-generated-page-order"), &[]),
                    None => return failed(key!("error-no-folio"), &[&folio]),
                }
            }
        };
        let structure = if node.is_empty() {
            if !code.is_empty() {
                return failed(key!("error-page-copy-node"), &[]);
            }
            Vec::new()
        } else {
            let id = or_return!(self.copy_node(&node));
            if code.is_empty() {
                return failed(key!("error-page-copy-code"), &[]);
            }
            vec![(id, code)]
        };
        let project = or_return!(crate::shell::gated(&self.project));
        let spec = ew_api::PageCopySpec {
            pages: pages.clone(),
            folios,
            structure,
            rename,
        };
        let plan = match project.session.copy_pages(&spec) {
            Ok(plan) => plan,
            Err(e) => return copy_refused(crate::shell::tools::command_failed(&e, &Value::Null)),
        };
        let mut rows = Vec::new();
        // Where copies keep a node their new section does not give, the node named by its aspect's own word.
        for k in &plan.kept {
            let aspect = strings::keyed(key!("structure-aspect"), vec![k.aspect.as_str().into()]);
            let mut args = vec![k.node.as_str().into(), k.section.as_str().into()];
            rows.push(match &k.given {
                Some(given) => {
                    args.extend([given.as_str().into(), aspect.into()]);
                    strings::counted(crate::count_key!("page-copy-kept"), k.copies, args)
                }
                None => {
                    args.push(aspect.into());
                    strings::counted(crate::count_key!("page-copy-kept-no-node"), k.copies, args)
                }
            });
        }
        // A list of names a row holds, joined by commas as it is: a name is no sentence.
        let names = |names: &[String]| vec![names.join(", ").into()];
        if !plan.drawn_elsewhere.is_empty() {
            rows.push(strings::keyed(
                key!("page-copy-drawn-elsewhere"),
                names(&plan.drawn_elsewhere),
            ));
        }
        if !plan.cleared_frozen.is_empty() {
            rows.push(strings::keyed(
                key!("page-copy-frozen-cleared"),
                names(&plan.cleared_frozen),
            ));
        }
        if !plan.continued.is_empty() {
            rows.push(strings::keyed(
                key!("page-copy-continued"),
                names(&plan.continued),
            ));
        }
        if plan.texts_named > 0 {
            rows.push(strings::counted(
                crate::count_key!("page-copy-texts"),
                plan.texts_named,
                Vec::new(),
            ));
        }
        if !plan.titles.is_empty() {
            let titles = plan
                .titles
                .iter()
                .map(|(old, new)| {
                    strings::keyed(key!("page-copy-title-renamed"), vec![old.into(), new.into()]).into()
                })
                .collect();
            rows.push(strings::keyed(
                key!("page-copy-titles"),
                vec![strings::joined(titles, "; ")],
            ));
        }
        if !plan.bus_devices.is_empty() {
            rows.push(strings::keyed(key!("page-copy-bus"), names(&plan.bus_devices)));
        }
        if !plan.texts_left.is_empty() {
            rows.push(strings::keyed(
                key!("page-copy-texts-left"),
                names(&plan.texts_left),
            ));
        }
        let folios: Vec<String> = pages
            .iter()
            .filter_map(|id| self.page_rows().iter().find(|r| r.id == *id))
            .map(|r| r.folio.clone())
            .collect();
        let lead = strings::counted(
            crate::count_key!("page-copy-lead"),
            folios.len(),
            vec![folios.join(", ").into()],
        );
        // The sections the copy makes for its folios are among the command's notices, which the card shows.
        copy_refused(self.preview_host_card_as(
            &plan.command,
            key!("reason-bulk"),
            CardOrigin::Pages(PagesCardOrigin::PageCopy {
                lead,
                rows,
                bus: plan.bus_devices,
            }),
        ))
    }

    /// The toast of a copy of pages' Apply, read from its card before the commit: the new pages' folios, and what the
    /// copies of bus devices still need (a bus line, an address); `None` for another card.
    pub(in crate::shell) fn page_copy_toast(&self, card: &Card) -> Option<String> {
        let CardOrigin::Pages(PagesCardOrigin::PageCopy { bus, .. }) = &card.origin else {
            return None;
        };
        let preview = card.preview.result.as_ref().ok()?;
        let rows = self.page_rows();
        let new: Vec<String> = self
            .project_session()?
            .preview_folios(preview)
            .into_iter()
            .filter(|(id, _)| !rows.iter().any(|r| r.id == *id))
            .map(|(_, folio)| folio)
            .collect();
        let copied = strings::format_counted(
            crate::count_key!("toast-pages-copied"),
            new.len(),
            &[&new.join(", ")],
        );
        Some(if bus.is_empty() {
            copied
        } else {
            format!(
                "{copied} {}",
                strings::format(key!("toast-pages-copied-bus"), &[&bus.join(", ")])
            )
        })
    }
}
