// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! start's dialogs (ADR-0035 amendment 5, decision 4): the dialogs start alone opens, held by `Dialog::Start`, with what
//! the whole's matches read of each: its specification (`dialogs::spec`), its describe lines and its help topic.

use serde_json::{Value, json};

use super::State;
use super::external::{CollisionRow, collision_count};
use super::templates::{NewProjectDialog, TemplatesDialog};
use crate::describe::user;
use crate::dialogs::{DialogAnswer, DialogButton, DialogSpec, IMPORT_PAGES_LISTED, cancel, close, small};
use crate::key;
use crate::shell::whole::Area;
use crate::shell::{ConfirmAnswer, DrawingKind, ImportGroup};
use crate::strings;

/// A dialog that start alone opens.
#[derive(Clone, PartialEq, Debug)]
pub enum StartDialog {
    /// Discard the journal of an earlier session that ended with unsaved changes: the
    /// changes in it are lost.
    ConfirmJournalDiscard,
    /// An unsure lock: ask whether to take the project over for editing here, or keep it read-only.
    EditHere {
        /// The project directory (never printed).
        dir: String,
        /// The project folder's name.
        name: String,
        /// The last holder's OS user, if recorded.
        user: Option<String>,
        /// The last holder's host, if recorded.
        host: Option<String>,
        /// The lock file's last modification time in epoch ms, if available.
        last_seen_ms: Option<u64>,
    },
    /// New project (`file.new` in the window): the name, the folder, what the project starts from and whether its
    /// pages come along; Create or Cancel.
    NewProject(Box<NewProjectDialog>),
    /// Templates… (`templates.open`): the templates of the list with what each holds and the actions of the selected
    /// one; Close.
    Templates(Box<TemplatesDialog>),
    /// The project changed on disk and the change collides with unsaved edits: each colliding field with its record
    /// in words, its base, mine and theirs, and the side chosen; Apply (the choices), All mine, All theirs, and Decide
    /// later (Escape: saves stay held, the banner says why).
    ExternalChange {
        /// The colliding fields.
        rows: Vec<CollisionRow>,
    },
    /// The first save of a project of an older format converts it: Upgrade and save writes the backup first, or
    /// Cancel.
    ConfirmUpgrade {
        /// The older format.
        from: String,
    },
    /// Project ▸ Import ▸ QElectroTech project: the import card. It says what Create project makes, gives a verdict
    /// and lists the kinds of findings by what they ask of the reader; Create project or Cancel, which writes
    /// nothing. (The card gives a conclusion, not only counts
    /// and page numbers, and its button is not "Apply".)
    ImportQet {
        /// The source's file name.
        file: String,
        /// What the import makes: the folder and the counts of pages, devices and wires, worded when the card is drawn.
        summary: ew_api::Text,
        /// The verdict, worded when the card is drawn.
        verdict: ew_api::Text,
        /// The notes the reader needs before creating the project (the starter library was not found, a symbol map
        /// read), each a line of its own, worded when the card is drawn.
        notes: Vec<ew_api::Text>,
        /// The kinds of findings, grouped by what they ask of the reader.
        groups: Vec<ImportGroup>,
    },
    /// Project ▸ Import ▸ Re-import QElectroTech project: a file matched to an earlier import by its
    /// items (T6): Re-import or Cancel.
    ReimportMatch {
        /// The file (never printed).
        path: String,
        /// Its file name.
        file: String,
        /// The source name of the earlier import.
        source: String,
        /// The share of the file's items the earlier import holds, in per cent.
        percent: u32,
    },
    /// The re-import card: T8 and the rows of the records added, changed in the source, changed on
    /// both sides and removed in the source; Apply (one undo step) or Cancel (nothing changes).
    Reimport {
        /// The file's name.
        file: String,
        /// The summary (T8), or that there is nothing to re-import, worded where it is shown.
        summary: ew_api::Text,
        /// The rows, worded where they are shown.
        rows: Vec<ew_api::Text>,
        /// Whether the re-import writes nothing (W52 F8): Apply is disabled.
        nothing: bool,
    },
    /// File ▸ Import… of a drawing: a new page, an underlay of the shown page, embedded or not, or Cancel.
    ImportDrawing {
        /// The file (never printed).
        path: String,
        /// Its file name.
        name: String,
        /// What it is.
        kind: DrawingKind,
        /// The shown page, which an underlay lies on; `None` without one.
        folio: Option<String>,
        /// The drawing names no unit: it is read in millimetres.
        unitless: bool,
        /// A DWG and no converter chosen yet: the dialog says what it needs.
        converter: bool,
    },
    /// File ▸ Open .ewz…: Extract and open (into a new folder beside it), Open read-only, or Cancel.
    OpenEwz {
        /// The `.ewz` (never printed).
        path: String,
        /// Its file name.
        name: String,
    },
    /// Set up merge driver: the repository's git configuration and the project's managed blocks, after the consent;
    /// Set up or Cancel.
    ConfirmGitSetup {
        /// The project folder's name, which the question names.
        folder: String,
    },
}

impl StartDialog {
    /// The help topic of the dialog (`help::dialog_topic`).
    pub(crate) fn help_topic(&self) -> &'static str {
        match self {
            StartDialog::ConfirmJournalDiscard | StartDialog::EditHere { .. } => "recovery",
            StartDialog::NewProject(_) => "new-project",
            StartDialog::Templates(_) => "templates",
            StartDialog::ExternalChange { .. } => "dialog-external-change",
            StartDialog::ConfirmUpgrade { .. } => "dialog-upgrade",
            StartDialog::ImportQet { .. } => "import-qet",
            StartDialog::ReimportMatch { .. } => "dialog-reimport-match",
            StartDialog::Reimport { .. } => "dialog-reimport",
            StartDialog::OpenEwz { .. } => "dialog-open-ewz",
            StartDialog::ImportDrawing { .. } => "dialog-import-drawing",
            StartDialog::ConfirmGitSetup { .. } => "dialog-git-setup",
        }
    }
}

impl Area<State> {
    /// The specification of start's dialog `dialog` (`dialogs::spec`).
    pub(crate) fn dialog_spec(&self, dialog: &StartDialog) -> DialogSpec {
        match dialog {
            StartDialog::NewProject(d) => new_project_spec(d),
            StartDialog::Templates(d) => templates_spec(d),
            StartDialog::ConfirmJournalDiscard => journal_discard_spec(),
            StartDialog::EditHere { dir, name, .. } => edit_here_spec(dir, name),
            // Apply (the choices, Enter), All mine, All theirs, Decide later (Escape); the list of
            // fields with base, mine and theirs is the dialog's.
            StartDialog::ExternalChange { rows } => external_change_spec(rows.len(), &collision_count(rows)),
            // Upgrade and save (Enter) or Cancel.
            StartDialog::ConfirmUpgrade { from } => upgrade_spec(from),
            // The import card (Create project, Cancel): what is made, the verdict, a note; its groups of findings are
            // listed by the dialog.
            StartDialog::ImportQet {
                file,
                summary,
                verdict,
                notes,
                groups,
            } => import_card_spec(file, summary, verdict, notes, !groups.is_empty()),
            // The proposal T6 (Re-import, Cancel).
            StartDialog::ReimportMatch {
                path,
                file,
                source,
                percent,
            } => reimport_match_spec(path, file, source, *percent),
            // The re-import card (Apply, Cancel) with T8, its rows listed by the dialog.
            StartDialog::Reimport {
                file,
                summary,
                rows,
                nothing,
            } => reimport_spec(file, summary, rows, *nothing),
            // Extract and open (Enter), Open read-only, Cancel.
            StartDialog::OpenEwz { path, name } => open_ewz_spec(path, name),
            StartDialog::ImportDrawing {
                path,
                name,
                kind,
                folio,
                unitless,
                converter,
            } => import_drawing_spec(path, name, *kind, folio.as_deref(), *unitless, *converter),
            // Set up (Enter) or Cancel.
            StartDialog::ConfirmGitSetup { folder } => git_setup_spec(folder),
        }
    }

    /// The describe text's lines of start's dialog `dialog` after its title, its specification `spec`.
    pub(crate) fn dialog_lines(&self, dialog: &StartDialog, spec: &DialogSpec, lines: &mut Vec<String>) {
        match dialog {
            StartDialog::ConfirmJournalDiscard => {
                for line in &spec.body {
                    lines.push(format!("  label \"{line}\""));
                }
            }
            // The paragraphs; the collision dialog's rows with base, mine, theirs and the side chosen.
            StartDialog::EditHere { .. }
            | StartDialog::ConfirmUpgrade { .. }
            | StartDialog::OpenEwz { .. }
            | StartDialog::ImportDrawing { .. }
            | StartDialog::ConfirmGitSetup { .. } => {
                for line in &spec.body {
                    lines.push(format!("  label \"{}\"", user(line)));
                }
            }
            // The import card's paragraphs, then its groups of findings as the dialog lists them.
            StartDialog::ImportQet { groups, .. } => import_qet_dialog_lines(groups, spec, lines),
            // The proposal's paragraph; the re-import card's summary and its listed rows.
            StartDialog::ReimportMatch { .. } => {
                for line in &spec.body {
                    lines.push(format!("  label \"{}\"", user(line)));
                }
            }
            StartDialog::Reimport { rows, .. } => {
                for line in &spec.body {
                    lines.push(format!("  label \"{}\"", user(line)));
                }
                for row in rows.iter().take(IMPORT_PAGES_LISTED) {
                    lines.push(format!("  row \"{}\"", user(&crate::shell::text_words(row))));
                }
            }
            StartDialog::ExternalChange { rows } => {
                for line in &spec.body {
                    lines.push(format!("  label \"{}\"", user(line)));
                }
                for (i, r) in rows.iter().enumerate() {
                    let take = match r.take {
                        ew_api::external::Take::Mine => "mine",
                        ew_api::external::Take::Theirs => "theirs",
                    };
                    lines.push(format!(
                        "  row {} \"{} · {}\" base \"{}\" mine \"{}\" theirs \"{}\" chosen {take}",
                        i + 1,
                        user(&r.record),
                        user(&r.field),
                        user(&r.base),
                        user(&r.mine),
                        user(&r.theirs),
                    ));
                }
            }
            // New project: the name, the folder, the lines of Start from with what each brings, the pages box where the
            // chosen line has pages, and why Create cannot run.
            StartDialog::NewProject(d) => new_project_dialog_lines(d, lines),
            // Templates: each template with what it holds and whether new projects start from it, the selected one, and
            // the line under the list.
            StartDialog::Templates(d) => templates_dialog_lines(d, lines),
        }
    }
}

/// New project: Create (the `file.new` of what the dialog holds; disabled with the reason while it cannot run) and
/// Cancel.
fn new_project_spec(d: &crate::shell::NewProjectDialog) -> DialogSpec {
    DialogSpec {
        secondary: vec![cancel()],
        form: true,
        ..small(
            strings::text(key!("new-project-title")).to_owned(),
            Vec::new(),
            DialogButton {
                disabled: d.problem(),
                ..DialogButton::new(
                    key!("dialog-create"),
                    DialogAnswer::Action("file.new", d.create_params()),
                )
            },
        )
    }
}

/// Templates (doc 16 §3.7): Close the Primary, New template… and Add from a folder… at the footer's left; with no
/// template the empty state, whose New template… is the Primary and Close a Secondary. The list and its rows' actions
/// are the dialog's own ([`crate::dialogs::template_row_actions`]).
fn templates_spec(d: &crate::shell::TemplatesDialog) -> DialogSpec {
    let new = DialogButton::new(
        key!("templates-new"),
        DialogAnswer::Action("tools.company_standard", Value::Null),
    )
    .with_icon("plus");
    let add = DialogButton::new(
        key!("templates-add"),
        DialogAnswer::Action("templates.add", Value::Null),
    )
    .with_icon("folder-plus");
    let title = strings::text(key!("templates-title")).to_owned();
    if d.rows.is_empty() {
        return DialogSpec {
            form: true,
            secondary: vec![close()],
            start: vec![add],
            ..small(title, Vec::new(), new)
        };
    }
    DialogSpec {
        form: true,
        start: vec![new, add],
        ..small(
            title,
            vec![strings::text(key!("templates-text")).to_owned()],
            close(),
        )
    }
}

/// Discarding the journal: Cancel the Primary, Discard apart.
fn journal_discard_spec() -> DialogSpec {
    DialogSpec {
        danger: Some(DialogButton::new(
            key!("dialog-discard"),
            DialogAnswer::Confirm(ConfirmAnswer::Discard),
        )),
        asks: true,
        ..small(
            strings::text(key!("confirm-journal-title")).to_owned(),
            vec![strings::text(key!("confirm-journal-text")).to_owned()],
            DialogButton::new(
                key!("dialog-cancel"),
                DialogAnswer::Confirm(ConfirmAnswer::Cancel),
            ),
        )
    }
}

/// An unsure lock on `name` at `dir`: Open read-only leads (and is Escape), Edit here opens with `take_over`.
fn edit_here_spec(dir: &str, name: &str) -> DialogSpec {
    DialogSpec {
        secondary: vec![DialogButton::new(
            key!("edit-here-button"),
            DialogAnswer::Action("file.open", json!({ "dir": dir, "take_over": true })),
        )],
        asks: true,
        ..small(
            strings::text(key!("edit-here-title")).to_owned(),
            vec![strings::format(key!("edit-here-text"), &[name])],
            DialogButton::new(key!("action-journal-keep"), DialogAnswer::Dismiss),
        )
    }
}

/// The external change colliding with unsaved edits in `rows` fields, `count` in words: a form with Apply, All mine,
/// All theirs and Decide later.
fn external_change_spec(rows: usize, count: &str) -> DialogSpec {
    DialogSpec {
        secondary: vec![
            DialogButton::new(
                key!("external-all-mine"),
                DialogAnswer::Action("external.apply", json!({ "take": "mine" })),
            ),
            DialogButton::new(
                key!("external-all-theirs"),
                DialogAnswer::Action("external.apply", json!({ "take": "theirs" })),
            ),
            DialogButton::new(key!("external-later"), DialogAnswer::Dismiss),
        ],
        asks: true,
        form: true,
        ..small(
            strings::text(key!("external-title")).to_owned(),
            vec![strings::format_counted(
                crate::count_key!("external-text"),
                rows,
                &[count],
            )],
            DialogButton::new(
                key!("external-apply"),
                DialogAnswer::Action("external.apply", Value::Null),
            ),
        )
    }
}

/// The upgrade of a project of format `from`: Upgrade and save or Cancel.
fn upgrade_spec(from: &str) -> DialogSpec {
    DialogSpec {
        secondary: vec![cancel()],
        asks: true,
        ..small(
            strings::text(key!("upgrade-title")).to_owned(),
            vec![
                strings::format(key!("upgrade-text"), &[from, ew_api::FORMAT]),
                strings::text(key!("upgrade-backup")).to_owned(),
            ],
            DialogButton::new(
                key!("upgrade-button"),
                DialogAnswer::Action("file.upgrade", Value::Null),
            ),
        )
    }
}

/// The import card of `file`: a form with its summary, the pages past the listed ones counted, Apply and Cancel.
fn import_card_spec(
    file: &str,
    summary: &ew_api::Text,
    verdict: &ew_api::Text,
    notes: &[ew_api::Text],
    findings: bool,
) -> DialogSpec {
    let mut body = vec![strings::render(summary), strings::render(verdict)];
    body.extend(notes.iter().map(strings::render));
    // Where the findings are read in full, once the project exists.
    if findings {
        body.push(strings::text(key!("import-card-where")).to_owned());
    }
    DialogSpec {
        secondary: vec![cancel()],
        form: true,
        ..small(
            strings::format(key!("import-card-title"), &[file]),
            body,
            DialogButton::new(
                key!("import-confirm-create"),
                DialogAnswer::Action("file.import_qet_apply", json!({ "confirm": true })),
            ),
        )
    }
}

/// The file at `path` matched to an earlier import: Re-import or Cancel.
fn reimport_match_spec(path: &str, file: &str, source: &str, percent: u32) -> DialogSpec {
    DialogSpec {
        secondary: vec![cancel()],
        asks: true,
        ..small(
            strings::text(key!("reimport-match-title")).to_owned(),
            vec![strings::format(
                key!("reimport-match-text"),
                &[file, source, &percent.to_string()],
            )],
            DialogButton::new(
                key!("reimport-match-accept"),
                DialogAnswer::Action("file.reimport_qet", json!({ "file": path, "accept": true })),
            ),
        )
    }
}

/// The re-import card of `file`: a form with its summary, the rows past the listed ones counted, Apply and Cancel.
fn reimport_spec(file: &str, summary: &ew_api::Text, rows: &[ew_api::Text], nothing: bool) -> DialogSpec {
    let mut body = vec![crate::shell::text_words(summary)];
    if rows.len() > IMPORT_PAGES_LISTED {
        let more = (rows.len() - IMPORT_PAGES_LISTED).to_string();
        body.push(strings::format(key!("reimport-card-more"), &[&more]));
    }
    let mut apply = DialogButton::new(
        key!("reimport-card-apply"),
        DialogAnswer::Action("file.reimport_qet_apply", Value::Null),
    );
    // Nothing to re-import, Apply disabled with its reason (as a table import's).
    if nothing {
        apply.disabled = Some(strings::text(key!("reason-table-import-nothing")).to_owned());
    }
    DialogSpec {
        secondary: vec![cancel()],
        form: true,
        ..small(strings::format(key!("reimport-card-title"), &[file]), body, apply)
    }
}

/// Opening the `.ewz` at `path`: Extract and open, Open read-only or Cancel.
fn open_ewz_spec(path: &str, name: &str) -> DialogSpec {
    DialogSpec {
        secondary: vec![
            DialogButton::new(
                key!("ewz-read-only"),
                DialogAnswer::Action("file.open_ewz", json!({ "path": path, "how": "read_only" })),
            ),
            cancel(),
        ],
        asks: true,
        ..small(
            strings::text(key!("ewz-title")).to_owned(),
            vec![strings::format(key!("ewz-text"), &[name])],
            DialogButton::new(
                key!("ewz-extract"),
                DialogAnswer::Action("file.open_ewz", json!({ "path": path, "how": "extract" })),
            ),
        )
    }
}

/// Importing the drawing `name`: Add as page (a DXF or DWG), Place under page <folio> (embedded or not),
/// Cancel. The body says what the file is, an assumed unit, a DWG's converter, and the confidentiality of an underlay.
fn import_drawing_spec(
    path: &str,
    name: &str,
    kind: crate::shell::DrawingKind,
    folio: Option<&str>,
    unitless: bool,
    converter: bool,
) -> DialogSpec {
    use crate::shell::DrawingKind;
    let action = |target: &str, embed: bool| {
        let mut params = json!({ "file": path, "as": target, "embed": embed });
        if unitless {
            // What the body says: a drawing without a unit is read in millimetres.
            params["units"] = json!("mm");
        }
        DialogAnswer::Action("file.import_drawing", params)
    };
    let mut body = vec![strings::format(
        match kind {
            DrawingKind::Dxf => key!("drawing-dxf-text"),
            DrawingKind::Dwg => key!("drawing-dwg-text"),
            DrawingKind::Pdf => key!("drawing-pdf-text"),
        },
        &[name],
    )];
    if unitless {
        body.push(strings::text(key!("drawing-unitless")).to_owned());
    }
    if converter {
        body.push(strings::text(key!("drawing-converter")).to_owned());
    }
    body.push(strings::text(key!("drawing-underlay-text")).to_owned());
    let folio_text = folio.unwrap_or("");
    let mut under = DialogButton::new(key!("drawing-underlay"), action("underlay", false));
    under.label = strings::format(key!("drawing-underlay"), &[folio_text]);
    let mut embed = DialogButton::new(key!("drawing-embed"), action("underlay", true));
    if folio.is_none() {
        let why = strings::text(key!("reason-no-page")).to_owned();
        under.disabled = Some(why.clone());
        embed.disabled = Some(why);
    }
    let (primary, mut secondary) = match kind {
        DrawingKind::Pdf => (under, vec![embed]),
        DrawingKind::Dxf | DrawingKind::Dwg => (
            DialogButton::new(key!("drawing-page"), action("page", false)),
            vec![under, embed],
        ),
    };
    secondary.push(cancel());
    DialogSpec {
        secondary,
        ..small(strings::format(key!("drawing-title"), &[name]), body, primary)
    }
}

/// Setting up the merge driver in `folder`: Set up or Cancel.
fn git_setup_spec(folder: &str) -> DialogSpec {
    DialogSpec {
        secondary: vec![cancel()],
        asks: true,
        ..small(
            strings::text(key!("git-setup-title")).to_owned(),
            vec![strings::format(key!("git-setup-text"), &[folder])],
            DialogButton::new(
                key!("git-setup-button"),
                DialogAnswer::Action("git.setup", json!({ "confirm": true })),
            ),
        )
    }
}

/// The lines of the QET import's card.
fn import_qet_dialog_lines(
    groups: &[crate::shell::ImportGroup],
    spec: &crate::dialogs::DialogSpec,
    lines: &mut Vec<String>,
) {
    for line in &spec.body {
        lines.push(format!("  label \"{}\"", user(line)));
    }
    for group in groups {
        lines.push(format!("  group \"{}\"", user(group.heading())));
        for row in group.rows().iter().take(crate::dialogs::IMPORT_KINDS_LISTED) {
            lines.push(format!("    kind \"{}\"", user(row)));
        }
        if let Some(more) = crate::dialogs::import_more_kinds(group) {
            lines.push(format!("    more \"{}\"", user(&more)));
        }
    }
}

/// The lines of the New project dialog.
fn new_project_dialog_lines(d: &crate::shell::NewProjectDialog, lines: &mut Vec<String>) {
    lines.push(format!(
        "  field \"{}\": \"{}\"",
        strings::text(key!("new-project-name")),
        user(&d.name)
    ));
    lines.push(format!(
        "  field \"{}\": \"{}\"",
        strings::text(key!("new-project-folder")),
        user(&d.folder)
    ));
    // The job; a follower shows the value it follows, and whose it is.
    lines.push(format!("  label \"{}\"", strings::text(key!("new-project-job"))));
    for (word, typed, follows) in [
        (key!("field-word-project-ref"), &d.reference, None),
        (
            key!("field-word-drawing-id"),
            &d.drawing_id,
            d.drawing_id_follows()
                .then_some((&d.reference, key!("new-project-as-job-number"))),
        ),
        (key!("choice-customer"), &d.customer, None),
        (
            key!("choice-end-user"),
            &d.end_user,
            d.end_user_follows()
                .then_some((&d.customer, key!("new-project-as-customer"))),
        ),
    ] {
        let shown = match follows {
            Some((followed, whose)) => format!("\"{}\" ({})", user(followed), strings::text(whose)),
            None => format!("\"{}\"", user(typed)),
        };
        lines.push(format!("  field \"{}\": {shown}", strings::text(word)));
    }
    for (i, line) in d.starts.iter().enumerate() {
        lines.push(format!(
            "  start {}{}{} \"{}\": \"{}\"",
            i + 1,
            if i == d.chosen { " (chosen)" } else { "" },
            if line.star { " (for new projects)" } else { "" },
            user(&line.name),
            user(&line.what)
        ));
    }
    if d.start().pages > 0 {
        lines.push(format!(
            "  check \"{}\": {}",
            user(&strings::format_count(
                crate::count_key!("new-project-copy-pages"),
                d.start().pages
            )),
            if d.pages { "on" } else { "off" }
        ));
    }
    for e in d
        .problem()
        .into_iter()
        .chain(d.error.as_ref().and_then(strings::Kept::words))
    {
        lines.push(format!("  error: {e}"));
    }
    if let Some(note) = d.note().filter(|_| d.error.is_none()) {
        lines.push(format!("  note: {note}"));
    }
}

/// The lines of the Templates dialog.
fn templates_dialog_lines(d: &crate::shell::TemplatesDialog, lines: &mut Vec<String>) {
    if d.rows.is_empty() {
        lines.push(format!("  label \"{}\"", strings::text(key!("templates-none"))));
    } else {
        lines.push(format!(
            "  label \"{}\"",
            strings::text(key!("start-starts-from"))
        ));
    }
    for (i, row) in d.rows.iter().enumerate() {
        lines.push(format!(
            "  template {}{} \"{}\": \"{}\"",
            i + 1,
            if row.star { " (for new projects)" } else { "" },
            user(&row.name),
            user(&row.what)
        ));
    }
    if !d.rows.is_empty() {
        lines.push(format!(
            "  template none{} \"{}\": \"{}\"",
            if d.rows.iter().any(|r| r.star) {
                ""
            } else {
                " (for new projects)"
            },
            strings::text(key!("templates-none-row")),
            strings::text(key!("templates-none-row-what"))
        ));
        // Every row has the same actions: Edit, and its More menu (a row that cannot be opened greys Edit with the words
        // its line above says).
        let (edit, menu) = crate::dialogs::template_row_actions(1, &d.rows[0]);
        for b in std::iter::once(&edit).chain(&menu) {
            lines.push(format!("  row button \"{}\"", user(&b.label)));
        }
    }
    if let Some(note) = d.note.as_ref().and_then(strings::Kept::words) {
        lines.push(format!("  note \"{}\"", user(&note)));
    }
}
