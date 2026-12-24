// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! New project, the templates and the check level (FR-PRJ-009, FR-PRJ-010, FR-MAC-011; doc 16 §3.7, §9.2).
//!
//! **New project** (`file.new` in the window) is one dialog that says what the project starts with: its name, the
//! folder it is made in, and under Start from the empty project, each template of the list and Another project…, each
//! line with what it brings in words. The pages of a template or a project, and the devices on them, come along only
//! when Also copy its pages is ticked; otherwise the project starts with one empty page. The template marked for new
//! projects is the line chosen when the dialog opens, else the empty project.
//!
//! **Templates** (`templates.open`): the template folders the user keeps (`Settings::templates`) with what each holds,
//! as the choice of what new projects start from (a radio row per template and a last row for none); per row Edit and
//! a menu of Rename, Show in folder and Remove from the list (the folder stays on the disk); New template… (the
//! wizard) and Add from a folder…. **Save as template…** (`project.save_as_template`)
//! makes a template of the open project: its settings, frames, text styles, sections and structure always, its pages
//! and their devices only when asked. An open template says so in a band across the window
//! ([`Area::editing_template`]) and in the title bar, and it is no recent project.
//!
//! **Check level…** (`project.check_level`) sets how strictly the drawings are checked before they go out, in the
//! words of the wizard's step. Its command is `HumanOnly`: the window sets it, a script is refused.

use std::path::{Path, PathBuf};

use ew_api::symbols::{Ident, MlText};
use ew_api::{AnyCommand, NewJob, TemplateSummary, template_summary};
use serde_json::{Map, Value, json};

use super::State;
use super::dialogs::StartDialog;
use crate::key;
use crate::notifications::NoteTone;
use crate::settings::TemplateEntry;
use crate::shell::forms::{FormDialog, FormField};
use crate::shell::whole::Area;
use crate::shell::{Dialog, Mode, Outcome, Prompt, dir_name, failed, flag, open_error_text, string_param};
use crate::strings;
use crate::strings::Key;
use crate::wizard::CHECK_LEVELS;
use ew_api::commands::SetCheckSchemes;

/// The check level drawings are checked at before they go out when the project names none.
pub const DEFAULT_CHECK_LEVEL: &str = "pre-delivery";

/// The offered level ([`CHECK_LEVELS`]) a project's level shows as: itself, else the offered level whose scheme
/// switches off the same rules (an older project's `drafting` shows as `full`), else the default.
fn offered_level(level: &str) -> &'static str {
    let off = |name: &str| ew_api::checks::scheme(name).map(|s| s.off);
    CHECK_LEVELS
        .iter()
        .find(|l| **l == level || off(level).is_some_and(|o| off(l) == Some(o)))
        .copied()
        .unwrap_or(DEFAULT_CHECK_LEVEL)
}

/// What a template or a project brings to a new project, in words: its frames, its check level, its text styles, its
/// sections and its pages.
pub fn brings(s: &TemplateSummary) -> String {
    let mut parts = vec![
        strings::text(if s.own_frames {
            key!("template-own-frames")
        } else {
            key!("template-program-frames")
        })
        .to_owned(),
        strings::format(
            key!("template-check-level"),
            &[strings::scheme_words(
                s.check_level.as_deref().unwrap_or(DEFAULT_CHECK_LEVEL),
            )],
        ),
    ];
    if s.text_styles {
        parts.push(strings::text(key!("template-text-styles")).to_owned());
    }
    if s.sections > 0 {
        parts.push(strings::format_count(
            crate::count_key!("template-sections"),
            s.sections,
        ));
    }
    parts.push(if s.pages == 0 {
        strings::text(key!("template-no-pages")).to_owned()
    } else {
        strings::format_count(crate::count_key!("template-pages"), s.pages)
    });
    // The line starts as a sentence does.
    let line = parts.join(" · ");
    let mut chars = line.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// One line of New project's Start from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StartLine {
    /// The template or project folder; `None` for the empty project, and for Another project… before one is chosen.
    pub dir: Option<PathBuf>,
    /// Its name: Empty project, the template's name, Another project… or the chosen project's folder name.
    pub name: String,
    /// What it brings, in words, or why it cannot be read.
    pub what: String,
    /// The pages with something on them: Also copy its pages is offered for a line that has some.
    pub pages: usize,
    /// Whether its pages print wire numbers, which a project made with its pages keeps.
    pub wire_numbers: bool,
    /// Whether it is the template new projects start from.
    pub star: bool,
    /// Whether it is the line Another project….
    pub other: bool,
    /// Whether it can be read (a template folder that is gone cannot).
    pub ok: bool,
}

/// The New project dialog.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NewProjectDialog {
    /// The project's name, its folder's name.
    pub name: String,
    /// The folder the project's folder is made in.
    pub folder: String,
    /// The job: its number as typed (`project.reference`).
    pub reference: String,
    /// The drawing number as typed; empty, it follows the job number ([`NewProjectDialog::drawing_id`]).
    pub drawing_id: String,
    /// The customer's name as typed.
    pub customer: String,
    /// The end user's name as typed; empty, it follows the customer ([`NewProjectDialog::end_user`]).
    pub end_user: String,
    /// The lines of Start from: the empty project, the templates, Another project….
    pub starts: Vec<StartLine>,
    /// The chosen line.
    pub chosen: usize,
    /// Whether Also copy its pages is ticked.
    pub pages: bool,
    /// Wire numbers under On the pages, as ticked or cleared; `None` while untouched: unticked, or as the copied
    /// project has it ([`NewProjectDialog::wire_numbers`])
    wire_numbers_set: Option<bool>,
    /// The user's projects folder: a folder typed without its whole path is read from it, and it need not be there
    /// yet (Create makes it).
    projects: Option<PathBuf>,
    /// Why the last Create failed.
    pub error: Option<strings::Kept>,
    /// What [`NewProjectDialog::problem`] and [`NewProjectDialog::note`] found for the fields as they stand.
    checked: Checked,
}

/// The file system read for the New project dialog's fields (name, folder, chosen line and its folder): what Create cannot do, and
/// what it does besides, in words. The dialog asks every frame; the folders are read again only when a field changes,
/// when the window regains the focus and once a second ([`Area::recheck_new_project`]; a frame must not read a
/// folder four times). Not part of the dialog's state: a copy starts empty, and two dialogs
/// are equal whatever each read.
#[derive(Default, Debug)]
struct Checked(std::cell::RefCell<Option<CheckFound>>);

/// What [`Checked`] found for its fields: the fields, why Create waits, what it does besides.
type CheckFound = (CheckKey, Option<String>, Option<String>);

/// The fields [`Checked`] read for: the name, the folder, the chosen line and the folder it starts from.
type CheckKey = (String, String, usize, Option<PathBuf>);

impl Clone for Checked {
    fn clone(&self) -> Checked {
        Checked::default()
    }
}

impl PartialEq for Checked {
    fn eq(&self, _: &Checked) -> bool {
        true
    }
}

impl Eq for Checked {}

/// Whether `name` can be a folder's name on every system the program runs on: not empty, none of `\ / : * ? " < > |`
/// or a control character, not `.` or `..`, and no point or space at its end.
pub(in crate::shell::start) fn folder_name_ok(name: &str) -> bool {
    !name.is_empty() && name.chars().all(folder_char_ok) && !name.ends_with(['.', ' '])
}

/// Whether a folder's name may hold `c`: none of `\ / : * ? " < > |` and no control character.
pub(in crate::shell::start) fn folder_char_ok(c: char) -> bool {
    !c.is_control() && !r#"\/:*?"<>|"#.contains(c)
}

/// Whether `dir` holds anything (a folder of that name is there and not empty, or a file is).
pub(in crate::shell::start) fn taken(dir: &Path) -> bool {
    match std::fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_some(),
        Err(_) => dir.exists(),
    }
}

/// Why `folder` (a whole path) cannot hold a project, as a text key: a file of that name on its way, or nothing of it
/// there at all (a drive this computer does not have); `None` when it is a folder or Create can make it one.
fn folder_refusal(folder: &Path) -> Option<Key<'static>> {
    match folder.ancestors().find(|a| a.exists()) {
        None => Some(key!("new-project-folder-no-drive")),
        Some(there) if !there.is_dir() => Some(key!("new-project-folder-file")),
        Some(_) => None,
    }
}

impl NewProjectDialog {
    /// The chosen line.
    pub fn start(&self) -> &StartLine {
        &self.starts[self.chosen.min(self.starts.len() - 1)]
    }

    /// The folder typed, read from the projects folder when it is not a whole path; `None` when it is not whole and
    /// there is no projects folder.
    fn folder_path(&self) -> Option<PathBuf> {
        let folder = Path::new(self.folder.trim());
        if folder.is_absolute() {
            Some(folder.to_path_buf())
        } else {
            self.projects.as_ref().map(|p| p.join(folder))
        }
    }

    /// The folder the project is made in: the folder and the name.
    pub fn target(&self) -> PathBuf {
        self.folder_path()
            .unwrap_or_else(|| PathBuf::from(self.folder.trim()))
            .join(self.name.trim())
    }

    /// Whether the chosen line has pages to copy and Also copy its pages is ticked.
    pub fn copies_pages(&self) -> bool {
        self.pages && self.start().pages > 0
    }

    /// Why Create cannot run now, in words; `None` when it can.
    pub fn problem(&self) -> Option<String> {
        self.checked()
            .0
            .or_else(|| self.job_problem().map(|(_, why)| why))
    }

    /// What Create does beyond the project when it can run: the folder typed is not there yet and is made (as programs
    /// do); `None` otherwise.
    pub fn note(&self) -> Option<String> {
        self.checked().1
    }

    /// [`NewProjectDialog::problem`] and [`NewProjectDialog::note`], read from the file system once per change of the
    /// fields.
    fn checked(&self) -> (Option<String>, Option<String>) {
        let key = (
            self.name.clone(),
            self.folder.clone(),
            self.chosen,
            self.start().dir.clone(),
        );
        if let Some((k, problem, note)) = &*self.checked.0.borrow()
            && *k == key
        {
            return (problem.clone(), note.clone());
        }
        let problem = self.read_problem();
        let missing = problem.is_none() && self.folder_path().is_some_and(|f| !f.exists());
        let note = missing.then(|| strings::text(key!("new-project-folder-new")).to_owned());
        *self.checked.0.borrow_mut() = Some((key, problem.clone(), note.clone()));
        (problem, note)
    }

    /// Why Create cannot run with the fields as they stand, read from the file system.
    fn read_problem(&self) -> Option<String> {
        let name = self.name.trim();
        let folder = self.folder.trim();
        let key = if name.is_empty() {
            key!("new-project-need-name")
        } else if !folder_name_ok(name) {
            key!("new-project-bad-name")
        } else if folder.is_empty() {
            key!("new-project-need-folder")
        } else if self.folder_path().is_none() {
            key!("new-project-folder-whole")
        } else if let Some(why) = self.folder_path().and_then(|f| folder_refusal(&f)) {
            why
        } else if self.start().other && self.start().dir.is_none() {
            key!("new-project-need-other")
        } else if !self.start().ok {
            // Its line says why in the words the Company standards dialog and the start page use.
            return Some(self.start().what.clone());
        } else if taken(&self.target()) {
            key!("new-project-taken")
        } else {
            return None;
        };
        Some(strings::text(key).to_owned())
    }

    /// Whether the tick Wire numbers is on: as ticked or cleared, else as the project whose pages are copied has it,
    /// else off (never from the company standard, doc 03 §5.1).
    pub fn wire_numbers(&self) -> bool {
        self.wire_numbers_set
            .unwrap_or_else(|| self.copies_pages() && self.start().wire_numbers)
    }

    /// Whether the drawing number follows the job number: nothing is typed in it, so its field shows the job number in
    /// grey and Create writes that.
    pub fn drawing_id_follows(&self) -> bool {
        self.drawing_id.trim().is_empty()
    }

    /// Whether the end user follows the customer, as [`NewProjectDialog::drawing_id_follows`].
    pub fn end_user_follows(&self) -> bool {
        self.end_user.trim().is_empty()
    }

    /// The drawing number Create writes: as typed, else the job number.
    pub fn drawing_id(&self) -> &str {
        if self.drawing_id_follows() {
            &self.reference
        } else {
            &self.drawing_id
        }
    }

    /// The end user Create writes: as typed, else the customer.
    pub fn end_user(&self) -> &str {
        if self.end_user_follows() {
            &self.customer
        } else {
            &self.end_user
        }
    }

    /// The field of the job whose value the frame cannot print, as its `new_project.set` member, and why in words;
    /// Create waits while there is one.
    pub fn job_problem(&self) -> Option<(&'static str, String)> {
        [
            (
                "reference",
                self.reference.as_str(),
                key!("new-project-job-number-line"),
            ),
            (
                "drawing_id",
                self.drawing_id(),
                key!("new-project-drawing-number-line"),
            ),
        ]
        .into_iter()
        .find_map(|(field, text, why)| {
            job_ident(text, why)
                .err()
                .map(|k| (field, strings::text(k).to_owned()))
        })
    }

    /// The parameters of `file.new` that Create dispatches; the built-in template, which has no folder, as an empty
    /// `template` (every value of a path parameter is a path, which a session record writes as its last part). The
    /// name is the name on the drawings too; a field of the job left empty is left out, so the standard's value stays.
    pub fn create_params(&self) -> Value {
        let template = self
            .start()
            .dir
            .as_ref()
            .map_or_else(String::new, |d| d.to_string_lossy().into_owned());
        let mut params = json!({
            "dir": self.target().to_string_lossy(),
            "template": template,
            "pages": self.copies_pages(),
            "wire_numbers": self.wire_numbers(),
            "discard": true,
        });
        for (member, value) in [
            ("object", self.name.as_str()),
            ("reference", &self.reference),
            ("drawing_id", self.drawing_id()),
            ("customer", &self.customer),
            ("end_user", self.end_user()),
        ] {
            if !value.trim().is_empty() {
                params[member] = json!(value.trim());
            }
        }
        params
    }
}

/// A job number, drawing number or name on the drawings as typed, as the identifier the title block prints: `None`
/// when empty; `why` when the frame cannot print it (a line break or another control character, which an identifier
/// never holds).
pub(in crate::shell) fn job_ident(text: &str, why: Key<'static>) -> Result<Option<Ident>, Key<'static>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    Ident::from_input(text).map(Some).map_err(|_| why)
}

/// The job's members of `file.new` (doc 07 §2.8): each absent or empty one `None`, so the template's value stays; a
/// number or a name on the drawings that the frame cannot print is refused in the words its field says.
pub(in crate::shell) fn job_param(p: &Map<String, Value>) -> Result<NewJob, Outcome> {
    let text = |name: &str| string_param(p, name).map(|t| t.unwrap_or_default().trim().to_owned());
    let ident = |name: &str, why: Key<'static>| job_ident(&text(name)?, why).map_err(Outcome::refused);
    let party = |name: &str| text(name).map(|t| (!t.is_empty()).then(|| MlText::neutral(&t)));
    Ok(NewJob {
        object: ident("object", key!("new-project-object-line"))?,
        reference: ident("reference", key!("new-project-job-number-line"))?,
        drawing_id: ident("drawing_id", key!("new-project-drawing-number-line"))?,
        customer: party("customer")?,
        end_user: party("end_user")?,
    })
}

/// One template of the Templates dialog.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TemplateRow {
    /// Its name.
    pub name: String,
    /// Its folder.
    pub dir: String,
    /// What it holds, in words, or why it cannot be read.
    pub what: String,
    /// Whether its folder holds a project that opens (else Edit is greyed with `what`).
    pub opens: bool,
    /// Whether new projects start from it (its radio is on).
    pub star: bool,
}

/// The Templates dialog: its list is the choice of what new projects start from, a radio row per template and a last
/// row for none (doc 16 §3.7).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TemplatesDialog {
    /// The templates of the list, in its order.
    pub rows: Vec<TemplateRow>,
    /// The row whose name is being changed.
    pub renaming: Option<usize>,
    /// The line under the list after an action: what changed, or why it did not.
    pub note: Option<strings::Kept>,
}

/// What a folder holds as a template, in words, or why it cannot be used; with its pages. A folder that is gone reads
/// as the start page's card says it ("its folder was not found"), a folder that holds no project says so.
fn summary_words(dir: &Path) -> (String, usize, bool, bool) {
    if !dir.is_dir() {
        return (
            strings::text(key!("template-folder-missing")).to_owned(),
            0,
            false,
            false,
        );
    }
    match template_summary(dir) {
        Ok(s) => (brings(&s), s.pages, true, s.wire_numbers),
        // A project record that is there but damaged is no empty folder: it reads as unreadable, with its line.
        Err(ref e @ ew_api::OpenError::NoProject(_)) if e.damaged_project().is_none() => (
            strings::text(key!("template-no-project")).to_owned(),
            0,
            false,
            false,
        ),
        Err(e) => (
            strings::format(key!("template-unreadable"), &[&open_error_text(&e)]),
            0,
            false,
            false,
        ),
    }
}

/// The 1-based parameter `name` of a list of `len` rows as a 0-based index.
fn index_param(p: &Map<String, Value>, name: &str, len: usize) -> Result<usize, Outcome> {
    match p.get(name).map(Value::as_u64) {
        None => Err(failed(key!("error-missing-param"), &[name])),
        Some(Some(i)) => match usize::try_from(i) {
            Ok(i) if (1..=len).contains(&i) => Ok(i - 1),
            _ => Err(failed(key!("error-bad-param"), &[name])),
        },
        Some(None) => Err(failed(key!("error-bad-param"), &[name])),
    }
}

/// A yes-or-no parameter that a form sends as its text (`"true"`) or a script as a boolean; absent is `default`.
fn yes_no(p: &Map<String, Value>, name: &str, default: bool) -> Result<bool, Outcome> {
    match p.get(name) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(Value::String(s)) if s == "true" => Ok(true),
        Some(Value::String(s)) if s == "false" => Ok(false),
        Some(_) => Err(failed(key!("error-bad-param"), &[name])),
    }
}

/// The action of Save as template…'s form.
const SAVE_AS_TEMPLATE: &str = "project.save_as_template";

/// The action of Check level…'s form.
const CHECK_LEVEL: &str = "project.check_level";

impl Area<State> {
    /// The user's templates folder, `Templates` in the projects folder: where Save as template… and the wizard make
    /// a template's folder unless the person chooses another.
    pub(in crate::shell) fn templates_dir(&self) -> Option<PathBuf> {
        self.config.projects_dir.as_ref().map(|d| d.join("Templates"))
    }

    // -----------------------------------------------------------------------------------------------------------
    // New project

    /// The lines of New project's Start from: the empty project, each template of the list, Another project….
    fn start_lines(&self) -> Vec<StartLine> {
        let mut lines = vec![StartLine {
            dir: None,
            name: strings::text(key!("new-project-empty")).to_owned(),
            what: strings::text(key!("new-project-empty-what")).to_owned(),
            pages: 0,
            wire_numbers: false,
            star: false,
            other: false,
            ok: true,
        }];
        for t in &self.settings.templates {
            let dir = PathBuf::from(&t.dir);
            let (what, pages, ok, wire_numbers) = summary_words(&dir);
            lines.push(StartLine {
                star: self.settings.basic_project.as_deref() == Some(t.dir.as_str()),
                dir: Some(dir),
                name: t.name.clone(),
                what,
                pages,
                wire_numbers,
                other: false,
                ok,
            });
        }
        lines.push(StartLine {
            dir: None,
            name: strings::text(key!("new-project-other")).to_owned(),
            what: strings::text(key!("new-project-other-what")).to_owned(),
            pages: 0,
            wire_numbers: false,
            star: false,
            other: true,
            ok: true,
        });
        lines
    }

    /// Opens the New project dialog: the template for new projects chosen (else the empty project), the person's
    /// projects folder whatever was open last (a tutorial's practice project lies under `Tutorials`, where a new
    /// project was proposed after one), else the folder of the last project, and a name no folder there has.
    pub(in crate::shell) fn open_new_project(&mut self) -> Outcome {
        let starts = self.start_lines();
        let chosen = starts.iter().position(|l| l.star && l.ok).unwrap_or(0);
        let folder = self
            .config
            .projects_dir
            .clone()
            .or_else(|| {
                (self.settings.recent.first())
                    .and_then(|r| Path::new(&r.path).parent().map(Path::to_path_buf))
            })
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default();
        let base = strings::text(key!("new-project-default-name"));
        let name = (1..100)
            .map(|n| {
                if n == 1 {
                    base.to_owned()
                } else {
                    format!("{base} {n}")
                }
            })
            .find(|n| folder.is_empty() || !taken(&Path::new(&folder).join(n)))
            .unwrap_or_else(|| base.to_owned());
        let projects = self.config.projects_dir.clone();
        self.open_dialog(Dialog::Start(StartDialog::NewProject(Box::new(
            NewProjectDialog {
                name,
                folder,
                reference: String::new(),
                drawing_id: String::new(),
                customer: String::new(),
                end_user: String::new(),
                starts,
                chosen,
                pages: false,
                wire_numbers_set: None,
                projects,
                error: None,
                checked: Checked::default(),
            },
        ))))
    }

    /// The New project dialog's folders read again on its next frame: the window calls it when it regains the
    /// focus and once a second while the dialog is open, so that a folder made or taken away outside the program
    /// meanwhile is seen without a field being typed. Nothing while the dialog is closed.
    pub fn recheck_new_project(&mut self) {
        if let Some(Dialog::Start(StartDialog::NewProject(d))) = &mut self.dialog {
            d.checked = Checked::default();
        }
    }

    /// The open New project dialog, to change: its folders are read again after the change, also for a field typed
    /// as it was (a file put in the folder's way meanwhile).
    fn new_project_dialog(&mut self) -> Result<&mut NewProjectDialog, Outcome> {
        match &mut self.dialog {
            Some(Dialog::Start(StartDialog::NewProject(d))) => {
                d.checked = Checked::default();
                Ok(d)
            }
            _ => Err(Outcome::refused(key!("reason-no-new-project"))),
        }
    }

    /// `new_project.set {name?, folder?, reference?, drawing_id?, customer?, end_user?, start?, pages?, wire_numbers?}`:
    /// a field of the New project dialog. `start` is the line of Start from (1-based); Another project… without a
    /// project asks for one.
    pub(crate) fn act_new_project_set(&mut self, p: &Map<String, Value>) -> Outcome {
        let name = or_return!(string_param(p, "name")).map(str::to_owned);
        let folder = or_return!(string_param(p, "folder")).map(str::to_owned);
        let reference = or_return!(string_param(p, "reference")).map(str::to_owned);
        let drawing_id = or_return!(string_param(p, "drawing_id")).map(str::to_owned);
        let customer = or_return!(string_param(p, "customer")).map(str::to_owned);
        let end_user = or_return!(string_param(p, "end_user")).map(str::to_owned);
        let pages = match p.get("pages") {
            None => None,
            Some(_) => Some(or_return!(yes_no(p, "pages", false))),
        };
        let wire_numbers = match p.get("wire_numbers") {
            None => None,
            Some(_) => Some(or_return!(yes_no(p, "wire_numbers", false))),
        };
        let d = or_return!(self.new_project_dialog());
        let start = match p.contains_key("start") {
            true => Some(or_return!(index_param(p, "start", d.starts.len()))),
            false => None,
        };
        if let Some(n) = name {
            d.name = n;
        }
        if let Some(f) = folder {
            d.folder = f;
        }
        for (field, typed) in [
            (&mut d.reference, reference),
            (&mut d.drawing_id, drawing_id),
            (&mut d.customer, customer),
            (&mut d.end_user, end_user),
        ] {
            if let Some(text) = typed {
                *field = text;
            }
        }
        if let Some(on) = pages {
            d.pages = on;
        }
        if wire_numbers.is_some() {
            d.wire_numbers_set = wire_numbers;
        }
        d.error = None;
        if let Some(i) = start {
            d.chosen = i;
            if d.starts[i].other && d.starts[i].dir.is_none() {
                return self.need_path("new_project.other", Prompt::OpenFolder, "dir", &Map::new());
            }
        }
        Outcome::Done
    }

    /// `new_project.browse {folder?}`: Browse… beside the folder; without `folder` the window asks for one.
    pub(crate) fn act_new_project_browse(&mut self, p: &Map<String, Value>) -> Outcome {
        or_return!(self.new_project_dialog());
        match or_return!(string_param(p, "folder")) {
            None => self.need_path("new_project.browse", Prompt::Folder, "folder", p),
            Some(folder) => {
                let folder = folder.trim().to_owned();
                let d = or_return!(self.new_project_dialog());
                // A chooser that comes back with nothing leaves the field as it was, what was typed too.
                if !folder.is_empty() {
                    d.folder = folder;
                    d.error = None;
                }
                Outcome::Done
            }
        }
    }

    /// `new_project.other {dir?}`: Another project…, the project to start from; without `dir` the window asks for
    /// one. A folder that holds no readable project is refused in words.
    pub(crate) fn act_new_project_other(&mut self, p: &Map<String, Value>) -> Outcome {
        or_return!(self.new_project_dialog());
        let Some(dir) = or_return!(string_param(p, "dir")).map(PathBuf::from) else {
            return self.need_path("new_project.other", Prompt::OpenFolder, "dir", p);
        };
        let summary = template_summary(&dir);
        let d = or_return!(self.new_project_dialog());
        let Some(i) = d.starts.iter().position(|l| l.other) else {
            return Outcome::Done;
        };
        match summary {
            Ok(s) => {
                d.starts[i] = StartLine {
                    name: dir_name(&dir),
                    what: brings(&s),
                    pages: s.pages,
                    wire_numbers: s.wire_numbers,
                    dir: Some(dir),
                    star: false,
                    other: true,
                    ok: true,
                };
                d.chosen = i;
                d.error = None;
                Outcome::Done
            }
            Err(e) => {
                let message = strings::format(key!("templates-add-unreadable"), &[&open_error_text(&e)]);
                d.error = Some(strings::Kept::said(message.clone()));
                Outcome::Failed { message }
            }
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // Templates

    /// The Templates dialog of the settings' list, with `note` under the list.
    fn templates_dialog(&self, note: Option<strings::Kept>) -> TemplatesDialog {
        let rows: Vec<TemplateRow> = self
            .settings
            .templates
            .iter()
            .map(|t| {
                let (what, _, opens, _) = summary_words(Path::new(&t.dir));
                TemplateRow {
                    what,
                    opens,
                    star: self.settings.basic_project.as_deref() == Some(t.dir.as_str()),
                    name: t.name.clone(),
                    dir: t.dir.clone(),
                }
            })
            .collect();
        TemplatesDialog {
            rows,
            renaming: None,
            note,
        }
    }

    /// Shows the Templates dialog again after a change of the list, `note` under the list.
    fn show_templates(&mut self, note: Option<strings::Kept>) -> Outcome {
        let dialog = self.templates_dialog(note);
        if let Some(Dialog::Start(StartDialog::Templates(d))) = &mut self.dialog {
            **d = dialog;
            Outcome::Done
        } else {
            self.open_dialog(Dialog::Start(StartDialog::Templates(Box::new(dialog))))
        }
    }

    /// `templates.open` (Templates… on the start page and the Project tab).
    pub(crate) fn act_templates_open(&mut self) -> Outcome {
        let dialog = self.templates_dialog(None);
        self.open_dialog(Dialog::Start(StartDialog::Templates(Box::new(dialog))))
    }

    /// The template of a 1-based `index` parameter: its 0-based index and entry.
    fn template_param(&self, p: &Map<String, Value>) -> Result<(usize, TemplateEntry), Outcome> {
        let i = index_param(p, "index", self.settings.templates.len())?;
        Ok((i, self.settings.templates[i].clone()))
    }

    /// `templates.use {index, on?}`: new projects start from the template (`on`, the default), or no longer do (the
    /// dialog's last row, No template).
    pub(crate) fn act_templates_use(&mut self, p: &Map<String, Value>) -> Outcome {
        let (_, t) = or_return!(self.template_param(p));
        let on = or_return!(yes_no(p, "on", true));
        let note = if on {
            self.settings.basic_project = Some(t.dir.clone());
            strings::keyed(key!("templates-note-used"), vec![t.name.clone().into()])
        } else {
            if self.settings.basic_project.as_deref() == Some(t.dir.as_str()) {
                self.settings.basic_project = None;
            }
            strings::keyed(key!("templates-note-not-used"), vec![t.name.clone().into()])
        };
        self.save_settings();
        self.show_templates(Some(note.into()))
    }

    /// `templates.edit {index}`: opens the template to change it; the band across the window says it is a template.
    pub(crate) fn act_templates_edit(&mut self, p: &Map<String, Value>) -> Outcome {
        let (_, t) = or_return!(self.template_param(p));
        let leave = or_return!(self.leave_project("templates.edit", p));
        self.dialog = None;
        self.open_dir(&leave, Path::new(&t.dir), false)
    }

    /// `templates.rename {index, name?, cancel?}`: without `name` the row's name becomes a field; with it, the list shows
    /// the template by that name (its folder keeps its own); `cancel` closes the field.
    pub(crate) fn act_templates_rename(&mut self, p: &Map<String, Value>) -> Outcome {
        let (i, t) = or_return!(self.template_param(p));
        if flag(p, "cancel") {
            if let Some(Dialog::Start(StartDialog::Templates(d))) = &mut self.dialog {
                d.renaming = None;
                d.note = None;
            }
            return Outcome::Done;
        }
        let Some(name) = or_return!(string_param(p, "name")).map(str::trim) else {
            if let Some(Dialog::Start(StartDialog::Templates(d))) = &mut self.dialog {
                d.renaming = Some(i);
                d.note = None;
            }
            return Outcome::Done;
        };
        // The name unchanged: the field closes, nothing to say.
        if name == t.name {
            if let Some(Dialog::Start(StartDialog::Templates(d))) = &mut self.dialog {
                d.renaming = None;
            }
            return Outcome::Done;
        }
        // Two templates of one name could not be told apart in New project's list.
        let why = if name.is_empty() {
            Some(strings::text(key!("templates-need-name")).to_owned())
        } else if self.settings.templates.iter().any(|o| o.name.trim() == name) {
            Some(strings::format(key!("templates-name-taken"), &[name]))
        } else {
            None
        };
        if let Some(message) = why {
            if let Some(Dialog::Start(StartDialog::Templates(d))) = &mut self.dialog {
                d.note = Some(strings::Kept::said(message.clone()));
            }
            return Outcome::Failed { message };
        }
        let name = name.to_owned();
        self.settings.templates[i].name.clone_from(&name);
        self.save_settings();
        self.show_templates(Some(
            strings::keyed(
                key!("templates-note-renamed"),
                vec![t.name.clone().into(), name.into()],
            )
            .into(),
        ))
    }

    /// `templates.remove {index}`: takes the template out of the list; its folder stays on the disk, and the dialog
    /// says so.
    pub(crate) fn act_templates_remove(&mut self, p: &Map<String, Value>) -> Outcome {
        let (i, t) = or_return!(self.template_param(p));
        self.settings.remove_template(i);
        self.save_settings();
        self.show_templates(Some(
            strings::keyed(key!("templates-note-removed"), vec![t.name.clone().into()]).into(),
        ))
    }

    /// `templates.show {index}`: Show in folder, the folder the template lies in, in the system's file manager (as a
    /// recent project's Show in folder).
    pub(crate) fn act_templates_show(&mut self, p: &Map<String, Value>) -> Outcome {
        let (_, t) = or_return!(self.template_param(p));
        let dir = PathBuf::from(&t.dir);
        let folder = dir.parent().map_or_else(|| dir.clone(), Path::to_path_buf);
        self.open_with_system(folder)
    }

    /// `templates.add {dir?}`: Add from a folder…, a template somebody gave; without `dir` the window asks for it. A folder
    /// that holds no readable project is refused in words.
    pub(crate) fn act_templates_add(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(dir) = or_return!(string_param(p, "dir")).map(str::to_owned) else {
            return self.need_path("templates.add", Prompt::OpenFolder, "dir", p);
        };
        if let Err(e) = template_summary(Path::new(&dir)) {
            let message = strings::format(key!("templates-add-unreadable"), &[&open_error_text(&e)]);
            if let Some(Dialog::Start(StartDialog::Templates(d))) = &mut self.dialog {
                d.note = Some(strings::Kept::said(message.clone()));
            }
            return Outcome::Failed { message };
        }
        let i = self.settings.add_template(&dir, None);
        self.save_settings();
        let name = self.settings.templates[i].name.clone();
        self.show_templates(Some(
            strings::keyed(key!("templates-note-added"), vec![name.clone().into()]).into(),
        ))
    }

    /// The name of the open project when it is a template (a folder of the list, or a project of kind template), for
    /// the band across the window and the title bar.
    pub fn editing_template(&self) -> Option<String> {
        let p = self.project.as_ref()?;
        let dir = p.dir.to_string_lossy();
        if let Some(t) = self.settings.templates.iter().find(|t| t.dir == dir) {
            return Some(t.name.clone());
        }
        (p.session.query().project().kind == ew_api::ProjectKind::Basic).then(|| p.name.clone())
    }

    // -----------------------------------------------------------------------------------------------------------
    // Save as template

    /// `project.save_as_template {name?, folder?, pages?, use?}` (Project ▸ Save as template…): writes the open project
    /// as a template into `<folder>/<name>`: its settings, frames, text styles, sections and structure always, its pages
    /// and their devices only with `pages`; the template is added to the list, and new projects start from it with
    /// `use` (on unless it is off). Without `name` the window opens its form; `folder` absent is `Templates` in the
    /// projects folder.
    pub(crate) fn act_save_as_template(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(project_name) = self.project_name().map(str::to_owned) else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let default_folder = self
            .templates_dir()
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default();
        let in_form = self.in_form_of(SAVE_AS_TEMPLATE);
        let name = or_return!(string_param(p, "name")).map(str::trim).unwrap_or("");
        if name.is_empty() && !in_form {
            if self.mode == Mode::Headless {
                return failed(key!("error-missing-param"), &["name"]);
            }
            let field = |name: &'static str, label_key, choices, value: String| FormField {
                label: None,
                name: name.into(),
                label_key,
                choices,
                options: Vec::new(),
                value,
            };
            let none = &crate::shell::choices::NONE;
            let yes_no_field = &crate::shell::choices::BOOL;
            return self.open_dialog(Dialog::Form(FormDialog {
                action: SAVE_AS_TEMPLATE,
                title_key: key!("save-template-title"),
                ok_key: key!("save-template-ok"),
                fields: vec![
                    field(
                        "name",
                        key!("form-name"),
                        none,
                        strings::format(key!("save-template-default-name"), &[&project_name]),
                    ),
                    field("folder", key!("form-template-folder"), none, default_folder),
                    field(
                        "pages",
                        key!("form-template-pages"),
                        yes_no_field,
                        "false".to_owned(),
                    ),
                    field("use", key!("form-template-use"), yes_no_field, "true".to_owned()),
                ],
                error: None,
                table: None,
            }));
        }
        let name = name.to_owned();
        let pages = or_return!(yes_no(p, "pages", false));
        let use_it = or_return!(yes_no(p, "use", true));
        let folder = or_return!(string_param(p, "folder"))
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .map_or(default_folder, str::to_owned);
        let why = if name.is_empty() {
            Some(key!("new-project-need-name"))
        } else if !folder_name_ok(&name) {
            Some(key!("new-project-bad-name"))
        } else if folder.is_empty() {
            Some(key!("new-project-need-folder"))
        } else if !Path::new(&folder).is_absolute() {
            Some(key!("new-project-folder-whole"))
        } else {
            None
        };
        if let Some(why) = why {
            return self.form_failed(SAVE_AS_TEMPLATE, strings::text(why).to_owned());
        }
        let dir = Path::new(&folder).join(&name);
        if taken(&dir) {
            return self.form_failed(
                SAVE_AS_TEMPLATE,
                strings::text(key!("new-project-taken")).to_owned(),
            );
        }
        let store = self.store_options();
        let project = or_return!(crate::shell::gated(&self.project));
        let written = project
            .session
            .save_as_basic(&dir, !pages, !pages, store)
            .map_err(|e| match e {
                ew_api::SaveAsBasicError::Omit(e) => crate::shell::tools::command_error_words(&e),
                ew_api::SaveAsBasicError::Write(e) => open_error_text(&e),
            });
        if let Err(why) = written {
            return self.form_failed(
                SAVE_AS_TEMPLATE,
                strings::format(key!("save-template-failed"), &[&why]),
            );
        }
        let dir_text = dir.to_string_lossy().into_owned();
        self.settings.add_template(&dir_text, Some(name.clone()));
        if use_it {
            self.settings.basic_project = Some(dir_text);
        }
        self.save_settings();
        // A success carries the success mark of a toast, not the banner's warning triangle.
        self.notify_toned(
            strings::format(
                if use_it {
                    key!("banner-template-saved-used")
                } else {
                    key!("banner-template-saved")
                },
                &[&name],
            ),
            NoteTone::Success,
        );
        self.form_done(SAVE_AS_TEMPLATE, Outcome::Done)
    }

    // -----------------------------------------------------------------------------------------------------------
    // Check level

    /// The open project's check level before drawings go out, when it names one, and its online scheme.
    fn project_levels(&self) -> (Option<String>, Option<String>) {
        let Some(p) = &self.project else {
            return (None, None);
        };
        let q = p.session.query();
        let checks = q.project().settings.extra.get(ew_api::checks::CHECKS_MEMBER);
        let member = |m: &str| {
            checks
                .and_then(|c| c.get(m))
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        (member("release_scheme"), member("active_scheme"))
    }

    /// `project.check_level {level?}` (Project ▸ Check level…): how strictly the drawings are checked before they go
    /// out, one of [`CHECK_LEVELS`]; without `level` the window opens its form, in the words of the wizard's step. Its
    /// command `project.checks.set` is `HumanOnly`: a script is refused, as the command refuses it.
    pub(crate) fn act_check_level(&mut self, p: &Map<String, Value>) -> Outcome {
        if !self.has_project() {
            return Outcome::refused(key!("reason-no-project"));
        }
        let (release, active) = self.project_levels();
        let level = match or_return!(string_param(p, "level")) {
            Some(l) if CHECK_LEVELS.contains(&l) => l.to_owned(),
            Some(_) => return failed(key!("error-bad-param"), &["level"]),
            None if self.mode == Mode::Gui && !self.in_form_of(CHECK_LEVEL) => {
                return self.open_dialog(Dialog::Form(FormDialog {
                    action: CHECK_LEVEL,
                    title_key: key!("check-level-title"),
                    ok_key: key!("dialog-apply"),
                    fields: vec![FormField {
                        label: None,
                        name: "level".into(),
                        label_key: key!("wizard-field-check-scheme"),
                        choices: &crate::shell::choices::NONE,
                        options: CHECK_LEVELS
                            .iter()
                            .map(|l| ((*l).to_owned(), strings::scheme_words(l).to_owned()))
                            .collect(),
                        value: offered_level(release.as_deref().unwrap_or(DEFAULT_CHECK_LEVEL)).to_owned(),
                    }],
                    error: None,
                    table: None,
                }));
            }
            None => return failed(key!("error-missing-param"), &["level"]),
        };
        let mut params = json!({ "release_scheme": level });
        if let Some(active) = active {
            params["active_scheme"] = Value::String(active);
        }
        let cmd = AnyCommand::named::<SetCheckSchemes>(params);
        let out = self.run_commit(&cmd);
        if out == Outcome::Done {
            self.notify_toned(
                strings::format(key!("banner-check-level-set"), &[strings::scheme_words(&level)]),
                NoteTone::Success,
            );
        }
        self.form_done(CHECK_LEVEL, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every level the window offers checks differently from the others (Drafting and Full checked the same), and a
    /// project that names a level no longer offered shows as the one that checks as it does.
    #[test]
    fn the_offered_check_levels_check_differently() {
        let off: Vec<_> = CHECK_LEVELS
            .iter()
            .map(|l| ew_api::checks::scheme(l).expect("a shipped scheme").off)
            .collect();
        for (i, a) in off.iter().enumerate() {
            for (b, level) in off.iter().zip(CHECK_LEVELS).skip(i + 1) {
                assert_ne!(a, b, "{} and {level} check the same", CHECK_LEVELS[i]);
            }
        }
        assert_eq!(offered_level("drafting"), "full");
        assert_eq!(offered_level("pre-delivery"), "pre-delivery");
        assert_eq!(offered_level("strict-2031"), DEFAULT_CHECK_LEVEL);
    }
}
