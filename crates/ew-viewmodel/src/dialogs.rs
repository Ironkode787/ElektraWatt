// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts and buttons of every modal dialog of the shell (doc 16a §6.12): one
//! [`DialogSpec`] per [`Dialog`], so the window's dialog frame and `ui.describe` show the same title, body and buttons,
//! and the rules of the design language are tested headless (CP1).
//!
//! **Rules** (doc 16a §6.2, §6.12, §8 item 9). Exactly one Primary, the button Enter presses; the Primary is never
//! destructive: in the confirmation of a destructive step (Purge, Discard) the Primary is Cancel and the destructive
//! step is the [`DialogSpec::danger`] button, apart at the left. A dialog that asks a question
//! ([`DialogSpec::asks`]) has a title that ends with "?"; a task dialog ("Go to page or cell") does not. Escape
//! cancels every dialog through `ui.dismiss`.

use serde_json::{Value, json};

use crate::key;
use crate::shell::cabinet;
use crate::shell::pages;
use crate::shell::parts;
use crate::shell::properties;
use crate::shell::schematic;
use crate::shell::{ConfirmAnswer, Dialog, Frame, PURGE_LISTED, Whole};
use crate::strings;
use crate::strings::Key;

/// What a dialog button does.
#[derive(Clone, PartialEq, Debug)]
pub enum DialogAnswer {
    /// Dispatches a registry action with its parameters.
    Action(&'static str, Value),
    /// Answers the unsaved-changes or the journal-discard question.
    Confirm(ConfirmAnswer),
    /// Closes the dialog (`ui.dismiss`).
    Dismiss,
    /// Submits the dialog's field or fields (Go, Save layout, a form's Create or Renumber): the window supplies what
    /// is typed.
    Submit,
    /// Opens the privacy statement in the browser (a window-only step of About).
    OpenPrivacy,
}

/// One button of a dialog.
#[derive(Clone, PartialEq, Debug)]
pub struct DialogButton {
    /// Its label, a verb (doc 16a §8 item 9).
    pub label: String,
    /// What it does.
    pub answer: DialogAnswer,
    /// Why it is disabled (the window draws it disabled with this text on hover); `None` while it can be pressed.
    pub disabled: Option<String>,
    /// What it does, said on hover where its verb does not say it all; `None` without one.
    pub tip: Option<String>,
    /// The icon drawn before its label (an icon key of the window's set), where the design gives it one: a footer's
    /// New company standard… and Add from a folder…, the entries of a company standard's More menu.
    pub icon: Option<&'static str>,
    /// Whether its action works inside the dialog, which stays open when it is done (Generic columns fills the Label
    /// file form); every other action button answers a dialog whose Primary answers it ([`DialogSpec::answered_by`]).
    pub stays: bool,
}

impl DialogButton {
    pub(crate) fn new(key: Key<'_>, answer: DialogAnswer) -> DialogButton {
        DialogButton {
            label: strings::text(key).to_owned(),
            answer,
            disabled: None,
            tip: None,
            icon: None,
            stays: false,
        }
    }

    /// The same button with `label` (a label with its arguments).
    pub(crate) fn with_label(self, label: String) -> DialogButton {
        DialogButton { label, ..self }
    }

    /// The same button with the icon `icon` before its label.
    pub(crate) fn with_icon(self, icon: &'static str) -> DialogButton {
        DialogButton {
            icon: Some(icon),
            ..self
        }
    }

    /// Whether the button closes the dialog without acting (Cancel, Close, Open read-only).
    pub fn cancels(&self) -> bool {
        matches!(
            self.answer,
            DialogAnswer::Dismiss | DialogAnswer::Confirm(ConfirmAnswer::Cancel)
        ) || matches!(self.answer, DialogAnswer::Action("journal.keep", _))
    }
}

/// The texts and buttons of one dialog.
#[derive(Clone, PartialEq, Debug)]
pub struct DialogSpec {
    /// The title: the question or the task.
    pub title: String,
    /// The body's paragraphs in `type.body`, at most three short ones (lists and fields are the dialog's own).
    pub body: Vec<String>,
    /// The one recommended action; Enter presses it; never destructive.
    pub primary: DialogButton,
    /// The other actions, in their order after the Primary.
    pub secondary: Vec<DialogButton>,
    /// The destructive action, left-aligned and apart (Don't save, Discard…, Purge).
    pub danger: Option<DialogButton>,
    /// The actions at the footer's left that are no answer to the dialog, the last drawn as a Subtle and those before
    /// it as Secondary (Templates…'s New template… and Add from a folder…).
    pub start: Vec<DialogButton>,
    /// Whether the title asks a question (it then ends with "?").
    pub asks: bool,
    /// Whether the dialog is a form (640 px wide) rather than a small dialog (440 px).
    pub form: bool,
    /// Whether it says only what to look for or to print: a way out does not stop at it (doc 16 §4.9.2).
    pub view: bool,
}

impl DialogSpec {
    /// Every button in the order `ui.describe` lists them: the Primary, the others, the destructive one, the ones at
    /// the footer's left.
    pub fn buttons(&self) -> Vec<&DialogButton> {
        let mut all = vec![&self.primary];
        all.extend(&self.secondary);
        all.extend(&self.danger);
        all.extend(&self.start);
        all
    }

    /// Whether the dialog confirms a destructive step: its Primary cancels, its danger button is the step, drawn as
    /// a Primary in `color.error` (doc 16a §6.2).
    pub fn confirms_destruction(&self) -> bool {
        self.danger.is_some() && self.primary.cancels()
    }

    /// Whether a button of the dialog answers it with `action`, so that the dialog closes when the action is done
    /// (doc 16a §6.12): the destructive step of a confirmation, and every action button of a dialog whose Primary
    /// answers it (a station of the station chooser). A dialog whose Primary is Close is a place to work in (Shortcuts'
    /// Import and Export, Text styles' Standard sizes, About's Documentation): its actions leave it open, as does a
    /// button that [`DialogButton::stays`]. The buttons at the footer's left answer nothing.
    pub(crate) fn answered_by(&self, action: &str) -> bool {
        let runs =
            |b: &DialogButton| !b.stays && matches!(b.answer, DialogAnswer::Action(a, _) if a == action);
        self.danger.as_ref().is_some_and(runs)
            || ((!self.primary.cancels() || self.asks)
                && std::iter::once(&self.primary).chain(&self.secondary).any(runs))
    }
}

/// The most pages the import card lists, and the most rows the re-import card lists, before its "and N more" line.
pub const IMPORT_PAGES_LISTED: usize = 12;

/// The kinds of findings the import card lists per group; the rest is counted in one line ([`import_more_kinds`]).
pub const IMPORT_KINDS_LISTED: usize = 5;

/// The line that counts the kinds of a group beyond [`IMPORT_KINDS_LISTED`]; `None` when all are listed.
pub fn import_more_kinds(group: &crate::shell::ImportGroup) -> Option<String> {
    let more = group
        .kinds
        .len()
        .checked_sub(IMPORT_KINDS_LISTED)
        .filter(|n| *n > 0)?;
    Some(strings::format_count(
        crate::count_key!("import-card-more-kinds"),
        more,
    ))
}

pub(crate) fn close() -> DialogButton {
    DialogButton::new(key!("dialog-close"), DialogAnswer::Dismiss)
}

pub(crate) fn cancel() -> DialogButton {
    DialogButton::new(key!("dialog-cancel"), DialogAnswer::Dismiss)
}

/// A small dialog (440 px) with `title`, `body` and `primary` alone, which a dialog's other buttons extend.
pub(crate) fn small(title: String, body: Vec<String>, primary: DialogButton) -> DialogSpec {
    DialogSpec {
        title,
        body,
        primary,
        secondary: Vec::new(),
        danger: None,
        start: Vec::new(),
        asks: false,
        form: false,
        view: false,
    }
}

/// The specification of `dialog` in the state of `model`.
pub fn spec(dialog: &Dialog, model: &Whole) -> DialogSpec {
    match dialog {
        Dialog::About => about_spec(model),
        Dialog::Notices => DialogSpec {
            form: true,
            ..small(
                strings::text(key!("notices-title")).to_owned(),
                Vec::new(),
                close(),
            )
        },
        // The keymap editor; import and export a keymap file beside Close.
        Dialog::Shortcuts => shortcuts_spec(),
        // Quitting with an unsaved symbol draft asks Save symbol, Discard or Cancel; so does an editor
        // action that drops the draft, in words of its own.
        Dialog::ConfirmDiscard {
            symbol: true,
            pending,
        } => symbol_discard_spec(pending, model),
        // The quit and close prompt (doc 16a §6.12): Save, Cancel, and Don't save apart.
        Dialog::ConfirmDiscard { .. } => discard_spec(model),
        // A dialog of start's: its own read.
        Dialog::Start(d) => model.lens::<crate::shell::start::State>().dialog_spec(d),
        // A dialog of pages': its own read.
        Dialog::Pages(d) => model.lens::<pages::State>().dialog_spec(d),
        // A dialog of outputs': its own read.
        Dialog::Outputs(d) => model.lens::<crate::shell::outputs::State>().dialog_spec(d),
        Dialog::ConfirmPurge { files, .. } => purge_spec(files),
        // A dialog of parts': its own read.
        Dialog::Parts(d) => model.lens::<crate::shell::parts::State>().dialog_spec(d),
        Dialog::ConfirmReplaceDxf { dir, folder, files } => replace_dxf_spec(dir, folder, *files),
        Dialog::ImportEplan {
            path,
            also,
            name,
            step,
        } => import_eplan_spec(path, also, name, step),
        // A dialog of schematic's: its own read.
        Dialog::Schematic(d) => model.lens::<schematic::State>().dialog_spec(d),
        // Closing the view of a station not made yet asks: Close without making it is the danger button, Cancel the
        // primary.
        Dialog::DiscardStation => DialogSpec {
            danger: Some(DialogButton::new(
                key!("station-discard-close"),
                DialogAnswer::Action("tab.close", json!({ "confirm": true })),
            )),
            asks: true,
            ..small(
                strings::text(key!("station-discard-title")).to_owned(),
                vec![strings::text(key!("station-discard-text")).to_owned()],
                cancel(),
            )
        },
        // A dialog of plc's: its own read.
        Dialog::Plc(d) => model.lens::<crate::shell::plc::State>().dialog_spec(d),
        // A dialog of fluid's: its own read.
        Dialog::Fluid(d) => model.lens::<crate::shell::fluid::State>().dialog_spec(d),
        // Recover, Open read-only (also Escape), Discard… apart; after a failed recovery Open read-only leads.
        Dialog::Recovery {
            name,
            transactions,
            base_matches,
            failed,
            ..
        } => recovery_spec(name, *transactions, *base_matches, failed.as_ref()),
        Dialog::GotoPage { .. } => DialogSpec {
            view: true,
            secondary: vec![cancel()],
            ..small(
                strings::text(key!("goto-title")).to_owned(),
                Vec::new(),
                DialogButton::new(key!("dialog-go"), DialogAnswer::Submit),
            )
        },
        Dialog::SaveWorkspace { .. } => DialogSpec {
            secondary: vec![cancel()],
            ..small(
                strings::text(key!("save-workspace-title")).to_owned(),
                Vec::new(),
                DialogButton::new(key!("dialog-save-workspace"), DialogAnswer::Submit),
            )
        },
        Dialog::Form(form) if form.action.starts_with("revision.") => revision_spec(form, model),
        Dialog::Form(form) => form_spec(form, model),
    }
}

/// About: the program's lines, Close, and the privacy statement, the notices and the documentation beside it.
fn about_spec(model: &Frame) -> DialogSpec {
    DialogSpec {
        secondary: vec![
            DialogButton::new(key!("about-privacy-button"), DialogAnswer::OpenPrivacy),
            DialogButton::new(
                key!("about-notices-button"),
                DialogAnswer::Action("help.notices", Value::Null),
            ),
            DialogButton::new(
                key!("about-docs-button"),
                DialogAnswer::Action("help.documentation", json!({ "topic": "about" })),
            ),
        ],
        ..small(
            strings::text(key!("about-title")).to_owned(),
            crate::about::about_lines(model),
            close(),
        )
    }
}

/// Keyboard shortcuts: a form with Close, Import and Export.
fn shortcuts_spec() -> DialogSpec {
    DialogSpec {
        form: true,
        secondary: vec![
            DialogButton::new(
                key!("action-keymap-import"),
                DialogAnswer::Action("keymap.import", Value::Null),
            ),
            DialogButton::new(
                key!("action-keymap-export"),
                DialogAnswer::Action("keymap.export", Value::Null),
            ),
        ],
        ..small(
            strings::text(key!("shortcuts-title")).to_owned(),
            Vec::new(),
            close(),
        )
    }
}

/// The drawing's unsaved changes, a part's box or a symbol: Save, Cancel, and Discard apart, in the words of leaving the
/// project or of the editor action `pending`.
fn symbol_discard_spec(pending: &crate::shell::Pending, model: &Whole) -> DialogSpec {
    let editor = model.lens::<parts::State>().kept_symbol_editor();
    let boxed = editor.and_then(|e| e.device_box()).filter(|b| b.dirty());
    let leaves = crate::actions::find(pending.action).is_some_and(|a| a.leaves_project);
    let (title, body, save) = match boxed {
        Some(b) => (
            strings::format(key!("box-confirm-title"), &[&b.title()]),
            key!("box-confirm-text"),
            key!("dialog-save"),
        ),
        None => (
            strings::format(
                key!("symbol-confirm-title"),
                &[&editor
                    .map(|e| crate::shell::symbol_document::name_words(&e.draft.symbol.name))
                    .unwrap_or_default()],
            ),
            if leaves {
                key!("symbol-confirm-text")
            } else {
                key!("symbol-confirm-replace")
            },
            key!("symbol-save-symbol"),
        ),
    };
    DialogSpec {
        title,
        body: vec![strings::text(body).to_owned()],
        primary: DialogButton::new(save, DialogAnswer::Confirm(ConfirmAnswer::Save)),
        secondary: vec![DialogButton::new(
            key!("dialog-cancel"),
            DialogAnswer::Confirm(ConfirmAnswer::Cancel),
        )],
        danger: Some(DialogButton::new(
            key!("symbol-discard"),
            DialogAnswer::Confirm(ConfirmAnswer::Discard),
        )),
        start: Vec::new(),
        asks: true,
        form: false,
        view: false,
    }
}

/// The project's unsaved changes: Save, Cancel, and Don't save apart.
fn discard_spec(model: &Frame) -> DialogSpec {
    DialogSpec {
        title: strings::format(key!("confirm-title"), &[model.project_name().unwrap_or("")]),
        body: vec![strings::text(key!("confirm-text")).to_owned()],
        primary: DialogButton::new(key!("dialog-save"), DialogAnswer::Confirm(ConfirmAnswer::Save)),
        secondary: vec![DialogButton::new(
            key!("dialog-cancel"),
            DialogAnswer::Confirm(ConfirmAnswer::Cancel),
        )],
        danger: Some(DialogButton::new(
            key!("dialog-dont-save"),
            DialogAnswer::Confirm(ConfirmAnswer::Discard),
        )),
        start: Vec::new(),
        asks: true,
        form: false,
        view: false,
    }
}

/// The actions of the Templates dialog's row `row` of the template at `index` (1-based): Edit, greyed with the row's
/// words when its folder is gone or holds no project, and the menu of its More button, Rename, Show in folder and
/// Remove from the list (its folder stays on the disk).
pub fn template_row_actions(
    index: usize,
    row: &crate::shell::TemplateRow,
) -> (DialogButton, Vec<DialogButton>) {
    let act = |key: Key<'_>, action: &'static str| {
        DialogButton::new(key, DialogAnswer::Action(action, json!({ "index": index })))
    };
    (
        DialogButton {
            disabled: (!row.opens).then(|| row.what.clone()),
            ..act(key!("templates-edit"), "templates.edit")
        },
        vec![
            act(key!("templates-rename"), "templates.rename").with_icon("abc"),
            act(key!("toast-show-folder"), "templates.show").with_icon("folder"),
            DialogButton {
                tip: Some(strings::text(key!("templates-remove-tip")).to_owned()),
                ..act(key!("templates-remove"), "templates.remove").with_icon("x")
            },
        ],
    )
}

/// The answer of the Templates dialog's last row, No template: the template in use no longer used for new projects;
/// `None` while none is in use, when that row is the one chosen.
pub fn templates_none_answer(d: &crate::shell::TemplatesDialog) -> Option<DialogAnswer> {
    let i = d.rows.iter().position(|r| r.star)?;
    Some(DialogAnswer::Action(
        "templates.use",
        json!({ "index": i + 1, "on": false }),
    ))
}

/// Purging the unused image `files`: Cancel the Primary, Purge apart, the files past the listed ones counted.
fn purge_spec(files: &[String]) -> DialogSpec {
    let mut body = vec![strings::text(key!("confirm-purge-text")).to_owned()];
    if files.len() > PURGE_LISTED {
        let more = (files.len() - PURGE_LISTED).to_string();
        body.push(strings::format(key!("confirm-purge-more"), &[&more]));
    }
    DialogSpec {
        danger: Some(DialogButton::new(
            key!("dialog-purge"),
            DialogAnswer::Action("project.purge_assets", json!({ "confirm": true })),
        )),
        asks: true,
        ..small(
            strings::text(key!("confirm-purge-title")).to_owned(),
            body,
            cancel(),
        )
    }
}

/// Replacing the earlier DXF set of the folder `folder` (`dir` as `file.export_dxf` takes it), `files` files: Cancel
/// the Primary, Replace apart; what goes in one sentence.
fn replace_dxf_spec(dir: &str, folder: &str, files: usize) -> DialogSpec {
    DialogSpec {
        danger: Some(DialogButton::new(
            key!("dialog-replace"),
            DialogAnswer::Action("file.export_dxf", json!({ "dir": dir, "confirm": true })),
        )),
        asks: true,
        ..small(
            strings::format(key!("confirm-export-dxf-replace-title"), &[folder]),
            vec![strings::format_count(
                crate::count_key!("confirm-export-dxf-replace-text"),
                files,
            )],
            cancel(),
        )
    }
}

/// Importing EPLAN data from `path`: the terms notice with Continue (the file then goes on to Parts, with `also`, the
/// files chosen with it); a report with a button for each mapping that fits, its column mapper and Parts for a parts
/// table.
fn import_eplan_spec(path: &str, also: &[String], name: &str, step: &crate::shell::EplanStep) -> DialogSpec {
    use crate::shell::EplanStep;
    use ew_api::eplan::ReportTarget;
    let action = |extra: Value| {
        let mut params = json!({ "file": path });
        if let (Some(p), Value::Object(e)) = (params.as_object_mut(), extra) {
            p.extend(e);
        }
        DialogAnswer::Action("file.import_eplan", params)
    };
    let title = strings::format(key!("eplan-title"), &[name]);
    match step {
        EplanStep::Terms => DialogSpec {
            secondary: vec![cancel()],
            ..small(
                strings::text(key!("eplan-terms-title")).to_owned(),
                vec![
                    strings::text(key!("eplan-terms-text")).to_owned(),
                    strings::text(key!("eplan-terms-local")).to_owned(),
                ],
                DialogButton::new(
                    key!("eplan-continue"),
                    if also.is_empty() {
                        action(json!({ "terms": true }))
                    } else {
                        let paths: Vec<&str> = std::iter::once(path)
                            .chain(also.iter().map(String::as_str))
                            .collect();
                        DialogAnswer::Action("parts.import", json!({ "paths": paths, "terms": true }))
                    },
                ),
            )
        },
        EplanStep::Report { fits, saved } => {
            let mut buttons: Vec<DialogButton> = fits
                .iter()
                .enumerate()
                .map(|(i, (preset, target))| {
                    let label_key = match target {
                        ReportTarget::Devices => key!("eplan-report-devices"),
                        ReportTarget::Terminals => key!("eplan-report-terminals"),
                        ReportTarget::Connections => key!("eplan-report-connections"),
                    };
                    let mut b =
                        DialogButton::new(label_key, action(json!({ "how": "report", "preset": preset })));
                    if *saved && i == 0 {
                        b.label = strings::format(key!("eplan-report-saved"), &[strings::text(label_key)]);
                    }
                    b
                })
                .collect();
            let body = if buttons.is_empty() {
                vec![
                    strings::format(key!("eplan-report-text"), &[name]),
                    strings::text(key!("eplan-report-none")).to_owned(),
                ]
            } else {
                vec![strings::format(key!("eplan-report-text"), &[name])]
            };
            // The column mapper, and the other reading of a table: a parts table.
            buttons.push(DialogButton::new(
                key!("eplan-report-map"),
                action(json!({ "how": "map" })),
            ));
            buttons.push(DialogButton::new(
                key!("eplan-report-parts"),
                action(json!({ "how": "parts" })),
            ));
            let primary = buttons.remove(0);
            let mut secondary = buttons;
            secondary.push(cancel());
            DialogSpec {
                secondary,
                ..small(title, body, primary)
            }
        }
    }
}

/// Recovering the journal of project `name`: its unsaved `transactions` counted, a moved project said; Recover,
/// Open read-only, Discard… apart.
fn recovery_spec(
    name: &str,
    transactions: usize,
    base_matches: bool,
    failed: Option<&Key<'static>>,
) -> DialogSpec {
    let mut body = vec![
        strings::format(key!("recovery-text"), &[name]),
        strings::format(key!("recovery-count"), &[&transactions.to_string()]),
    ];
    if !base_matches {
        body.push(strings::text(key!("recovery-moved")).to_owned());
    }
    let keep = DialogButton::new(
        key!("action-journal-keep"),
        DialogAnswer::Action("journal.keep", Value::Null),
    );
    let (primary, secondary) = if failed.is_none() {
        (
            DialogButton::new(
                key!("action-journal-recover"),
                DialogAnswer::Action("journal.recover", Value::Null),
            ),
            vec![keep],
        )
    } else {
        (keep, Vec::new())
    };
    DialogSpec {
        title: strings::text(key!("recovery-title")).to_owned(),
        body,
        primary,
        secondary,
        danger: Some(DialogButton::new(
            key!("recovery-discard"),
            DialogAnswer::Action("file.discard_journal", Value::Null),
        )),
        start: Vec::new(),
        asks: true,
        form: false,
        view: false,
    }
}

/// A form of an action's fields: its OK button submits them, beside Cancel.
fn form_spec(form: &crate::shell::FormDialog, model: &Whole) -> DialogSpec {
    let mut secondary = vec![cancel()];
    // Label file… fills itself with the generic profile (doc 13-package §7.3).
    if form.action == "labels.columns" {
        secondary.insert(
            0,
            DialogButton {
                stays: true,
                ..DialogButton::new(
                    key!("labels-generic"),
                    DialogAnswer::Action("labels.columns", json!({ "generic": true })),
                )
            },
        );
    }
    // Create enclosure draws an enclosure the location has, and off a panel layout page makes the page.
    let choice = model.lens::<cabinet::State>().enclosure_choice();
    // On a location that has its enclosure, Change its cabinet… opens the choice of another cabinet for it.
    let location = (form.fields.iter())
        .find(|f| f.name == "location")
        .map(|f| f.value.clone())
        .unwrap_or_default();
    if form.action == "layout.enclosure_new"
        && model.lens::<cabinet::State>().location_has_enclosure(&location)
    {
        secondary.insert(
            0,
            DialogButton::new(
                key!("enclosure-change-part"),
                DialogAnswer::Action(
                    "layout.enclosure_new",
                    json!({ "change_part": true, "location": location }),
                ),
            ),
        );
    }
    if let Some((_, _, true, _)) = &choice {
        secondary.insert(
            0,
            DialogButton {
                disabled: model.lens::<cabinet::State>().enclosure_create_reason(),
                ..DialogButton::new(key!("enclosure-create-only"), DialogAnswer::Submit)
            },
        );
    }
    let mut primary = DialogButton {
        // Create enclosure's Create is disabled while its location or part is empty, Auto-fill rail's Fill while it
        // offers no device.
        disabled: match form.action {
            "layout.enclosure_new" => model.lens::<cabinet::State>().enclosure_create_reason(),
            // Nothing is offered: the Fill that nothing could be ticked for.
            "layout.auto_fill_rail" => model.lens::<cabinet::State>().fill_cause(),
            _ => None,
        },
        ..DialogButton::new(form.ok_key, DialogAnswer::Submit)
    };
    // Surface…'s Primary names the act: Go to page 902 for a face a page shows.
    if let Some((Some(label), _)) = model.lens::<cabinet::State>().surface_choice() {
        primary.label = label;
    }
    if let Some((label, new_page, _, _)) = choice {
        primary.label = label;
        if new_page {
            let mut params: serde_json::Map<String, Value> = form
                .fields
                .iter()
                .map(|f| (f.name.to_string(), Value::String(f.value.clone())))
                .collect();
            params.insert("new_page".to_owned(), Value::Bool(true));
            primary.answer = DialogAnswer::Action(form.action, Value::Object(params));
        }
    }
    DialogSpec {
        secondary,
        form: true,
        // Surface… asks which face.
        asks: form.action == "layout.surface_page",
        ..small(
            match form.action {
                "layout.surface_page" => model.lens::<cabinet::State>().surface_chooser_title(),
                "layout.feature_add" => model.lens::<cabinet::State>().feature_form_title(),
                "cp.rename" => model.lens::<properties::State>().cp_rename_title(),
                _ => strings::text(form.title_key).to_owned(),
            },
            // The Auto-fill rail dialog says which devices it fills with, and why there are none.
            match form.action {
                // With nothing to offer, the reason alone: the line on the ticks speaks of a table that is not there.
                "layout.auto_fill_rail" => vec![
                    (model.lens::<cabinet::State>().fill_cause())
                        .unwrap_or_else(|| model.lens::<cabinet::State>().fill_devices_text()),
                ],
                "layout.enclosure_new" => model.lens::<cabinet::State>().enclosure_form_notes(),
                "layout.surface_page" => {
                    std::iter::once(strings::text(key!("surface-chooser-text")).to_owned())
                        .chain(
                            model
                                .lens::<cabinet::State>()
                                .surface_choice()
                                .map(|(_, line)| line),
                        )
                        .collect()
                }
                "page.title_block" => model.lens::<pages::State>().title_block_notes(),
                "project.check_level" => vec![strings::text(key!("check-level-purpose")).to_owned()],
                "project.save_as_template" => vec![strings::text(key!("save-template-text")).to_owned()],
                _ => Vec::new(),
            },
            primary,
        )
    }
}

/// The revision dialogs (forms, 0.45 of the window). Approve, Withdraw and Set author: the step is the
/// Primary, then Cancel. Release (destructive: it cannot be undone): Cancel is the Primary and Release the danger
/// button. The incomplete-release offer asks a question: Not now is the Primary, Complete release the other button
/// and Discard archive the danger one, each only where the release allows it, and each opens its confirmation (Cancel
/// the Primary, the act the danger button). A dialog whose gate blocks shows Close only. Each confirming button is its
/// action with `confirm` (the window adds the date it reads).
fn revision_spec(form: &crate::shell::FormDialog, model: &Whole) -> DialogSpec {
    let (body, label, can_confirm) = model
        .lens::<pages::State>()
        .revision_dialog()
        .map_or((Vec::new(), String::new(), false), |(b, l, c)| {
            (b.to_vec(), l.to_owned(), c)
        });
    let title = strings::format(form.title_key, &[&label]);
    let confirm =
        |key: Key<'_>| DialogButton::new(key, DialogAnswer::Action(form.action, json!({ "confirm": true })));
    let base = DialogSpec {
        asks: title.ends_with('?'),
        title,
        body,
        primary: close(),
        secondary: Vec::new(),
        danger: None,
        start: Vec::new(),
        form: true,
        view: false,
    };
    if form.action == "revision.incomplete" {
        // Completing an incomplete release asks, like a release: the confirmation of
        // Complete release or Discard archive has Cancel as the Primary and its act as the danger button.
        if let Some(how) = model.lens::<pages::State>().settle_stage() {
            return DialogSpec {
                primary: cancel(),
                danger: Some(DialogButton::new(
                    form.ok_key,
                    DialogAnswer::Action(form.action, json!({ "how": how, "confirm": true })),
                )),
                ..base
            };
        }
        let (complete, discard) = model.lens::<pages::State>().incomplete_choices();
        let mut secondary = Vec::new();
        if complete {
            secondary.push(DialogButton::new(
                key!("dialog-complete-release"),
                DialogAnswer::Action(form.action, json!({ "how": "complete" })),
            ));
        }
        return DialogSpec {
            primary: DialogButton::new(key!("dialog-not-now"), DialogAnswer::Dismiss),
            secondary,
            danger: discard.then(|| {
                DialogButton::new(
                    key!("dialog-discard-archive"),
                    DialogAnswer::Action(form.action, json!({ "how": "discard" })),
                )
            }),
            ..base
        };
    }
    if !can_confirm {
        // A dialog that names its step offers it: Save and continue, Set revision author….
        return match model.lens::<pages::State>().revision_step() {
            Some(crate::shell::RevisionStep::Save) => DialogSpec {
                primary: DialogButton::new(
                    key!("dialog-save-go-on"),
                    DialogAnswer::Action(form.action, json!({ "save": true })),
                ),
                secondary: vec![close()],
                ..base
            },
            Some(crate::shell::RevisionStep::SetAuthor) => DialogSpec {
                primary: DialogButton::new(
                    key!("action-revision-set-author"),
                    DialogAnswer::Action("revision.set_author", json!({})),
                ),
                secondary: vec![close()],
                ..base
            },
            None => base,
        };
    }
    if form.action == "revision.release" {
        return DialogSpec {
            primary: cancel(),
            danger: Some(confirm(form.ok_key)),
            ..base
        };
    }
    DialogSpec {
        primary: confirm(form.ok_key),
        secondary: vec![cancel()],
        ..base
    }
}
