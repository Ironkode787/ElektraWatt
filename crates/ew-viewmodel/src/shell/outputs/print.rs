// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The print pre-dialog and its print job.
//!
//! **The dialog.** `file.print` (Output ▸ Print…, Ctrl+P) opens [`OutputsDialog::Print`] with its options, which its own
//! parameters may set at once: the Range ([`PageChoice`]: All, Current page, the pages selected in the Pages
//! navigator, Sections with their check list, Pages with a text field), the Paper (Sheet or a size), Scale to fit and
//! Monochrome. Export PDF asks the same Range ([`OutputsDialog::ExportPdf`], `export_pdf.set`). `print.set` changes options, `print.page` moves the
//! preview, and `print.send` hands the built set to the window (`Whole::take_print_request`): Print… through
//! the system's way to print, Open in PDF viewer through the viewer. Escape and Cancel cancel a running build and
//! close the dialog, printing nothing.
//!
//! **The job.** Each option change cancels the running build and starts one for the new options: the print set of
//! the current snapshot ([`ew_api::Session::print_set_job`], [`crate::jobs::JobKind::Print`]) on its own thread, so
//! the window never waits on it and an edit made meanwhile is applied at once; the set prints the revision it was
//! built at. The window polls it as it polls the export jobs (`Whole::poll_jobs`); the headless
//! mode waits for it unless a step says `wait: false`. With no page chosen (no section ticked, an empty Pages field)
//! no job runs: the preview shows the empty state. The build writes no file, so a cancel leaves none.
//!
//! **Printing.** The window hands the request to its platform, which prints on a worker thread and reports a
//! [`PrintEnd`]; `Whole::print_done` shows its one toast (printed, the fallback notice, or the failure).

use std::path::PathBuf;
use std::sync::Arc;

use ew_api::ew_jobs::{Job, JobEnd, JobOptions, Progress};
use ew_api::output::print::{Fit, Paper, PrintOptions, PrintSet};
use ew_api::output::{ExportOptions, OutputError, PageRow, PageSelection};
use serde_json::{Map, Value};

use super::State;
use super::dialogs::OutputsDialog;
use crate::jobs::JobKind;
use crate::key;
use crate::shell::jobs::{absolute_target, bool_param, inside};
use crate::shell::said::Banner;
use crate::shell::whole::Area;
use crate::shell::{Dialog, Mode, Outcome, Prompt, failed, string_param};
use crate::strings;
use crate::strings::Key;

/// The Range of a print or an export ([`PageChoice`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PrintRange {
    /// Every page.
    All,
    /// The current page (`PageSelection::Folios` of its folio).
    Current,
    /// The pages selected (marked) in the Pages navigator, offered while some are.
    Selected,
    /// The ticked sections, each with its divider.
    Sections,
    /// The pages typed in the field, as `--pages` takes them.
    Pages,
}

impl PrintRange {
    /// Every range, in the radio group's order.
    pub const ALL: [PrintRange; 5] = [
        PrintRange::All,
        PrintRange::Current,
        PrintRange::Selected,
        PrintRange::Sections,
        PrintRange::Pages,
    ];

    /// The word `print.set {range}` and `export_pdf.set {range}` take and the describe text prints.
    pub fn word(self) -> &'static str {
        match self {
            PrintRange::All => "all",
            PrintRange::Current => "current",
            PrintRange::Selected => "selected",
            PrintRange::Sections => "sections",
            PrintRange::Pages => "pages",
        }
    }

    /// The radio button's label.
    pub fn label_key(self) -> Key<'static> {
        match self {
            PrintRange::All => key!("print-range-all"),
            PrintRange::Current => key!("print-range-current"),
            PrintRange::Selected => key!("print-range-selected"),
            PrintRange::Sections => key!("print-range-sections"),
            PrintRange::Pages => key!("print-range-pages"),
        }
    }

    fn parse(word: &str) -> Option<PrintRange> {
        PrintRange::ALL.into_iter().find(|r| r.word() == word)
    }
}

/// One row of the Sections check list.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PrintSection {
    /// The section's number (`1`).
    pub number: u16,
    /// Its title.
    pub title: String,
    /// Whether it is ticked.
    pub ticked: bool,
}

impl PrintSection {
    /// The row's label: "Section 1: Wiring Definition".
    pub fn label(&self) -> String {
        strings::format(
            key!("print-section-row"),
            &[&self.number.to_string(), &self.title],
        )
    }
}

/// The pages a print or an export takes: the one Range of Print… and Export PDF (doc 09 §4.1, FR-OUT-001), the
/// whole project unless a person chooses less.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PageChoice {
    /// The Range.
    pub range: PrintRange,
    /// The project's sections, by number, with their ticks.
    pub sections: Vec<PrintSection>,
    /// The Pages field's text.
    pub pages: String,
    /// The refusal of the Pages field's text, shown under the field.
    pub pages_error: Option<strings::Kept>,
    /// The current page's folio when the dialog opened.
    pub current: Option<String>,
    /// The folios of the pages selected in the Pages navigator when the dialog opened, in page order.
    pub selected: Vec<String>,
    /// The folios of the places the window shows and nothing prints: each with the number of the section whose divider
    /// it is (a section that holds no page that prints), `None` for a report block's without rows.
    pub places: Vec<(String, Option<u32>)>,
}

impl PageChoice {
    /// The ranges the radio group offers: the current page only while a page that prints is on show, the selected
    /// pages only while some are.
    pub fn ranges(&self) -> Vec<PrintRange> {
        PrintRange::ALL
            .into_iter()
            .filter(|r| *r != PrintRange::Current || self.current.is_some())
            .filter(|r| *r != PrintRange::Selected || !self.selected.is_empty())
            .collect()
    }

    /// The first place the Pages text names, which prints nothing.
    fn place_named(&self) -> Option<&(String, Option<u32>)> {
        self.pages
            .split(',')
            .map(str::trim)
            .find_map(|item| self.places.iter().find(|(p, _)| p == item))
    }

    /// Why the sections' ticks are greyed: the Range is not Sections; `None` while it is.
    pub fn sections_reason(&self) -> Option<Key<'static>> {
        (self.range != PrintRange::Sections).then_some(key!("reason-print-sections"))
    }

    /// Why the Pages field is greyed: the Range is not Pages; `None` while it is.
    pub fn pages_reason(&self) -> Option<Key<'static>> {
        (self.range != PrintRange::Pages).then_some(key!("reason-print-pages"))
    }

    /// The pages chosen; `None` when none is (no section ticked, an empty or unreadable Pages field).
    pub fn selection(&self) -> Option<PageSelection> {
        match self.range {
            PrintRange::All => Some(PageSelection::All),
            PrintRange::Current => self
                .current
                .as_ref()
                .map(|f| PageSelection::Folios(vec![f.clone()])),
            PrintRange::Selected => {
                (!self.selected.is_empty()).then(|| PageSelection::Folios(self.selected.clone()))
            }
            PrintRange::Sections => {
                let ticked: Vec<String> = self
                    .sections
                    .iter()
                    .filter(|s| s.ticked)
                    .map(|s| s.number.to_string())
                    .collect();
                (!ticked.is_empty()).then_some(PageSelection::Sections(ticked))
            }
            PrintRange::Pages if self.pages.trim().is_empty() || self.place_named().is_some() => None,
            PrintRange::Pages => PageSelection::parse(&self.pages).ok(),
        }
    }

    /// The refusal of a Pages text in words: one that does not read, one that names a place (a report block's without
    /// rows, a divider's whose section holds no page that prints), which prints nothing; `None` for any other.
    fn parse_error(&self) -> Option<strings::Kept> {
        if self.range != PrintRange::Pages || self.pages.trim().is_empty() {
            return None;
        }
        if PageSelection::parse(&self.pages).is_err() {
            return Some(strings::keyed(key!("print-pages-error"), Vec::new()).into());
        }
        self.place_named().map(|(folio, section)| {
            match section {
                Some(n) => strings::keyed(
                    key!("print-pages-divider-place"),
                    vec![folio.clone().into(), n.to_string().into()],
                ),
                None => strings::keyed(key!("print-pages-place"), vec![folio.clone().into()]),
            }
            .into()
        })
    }

    /// The parameters that give this choice to `file.export_pdf` (`range`, `sections`, `pages`): the selected pages
    /// by their folios, so that the step names the pages it was given whatever the navigator marks later.
    pub fn params(&self) -> Value {
        let ticked: Vec<String> = self
            .sections
            .iter()
            .filter(|s| s.ticked)
            .map(|s| s.number.to_string())
            .collect();
        let (range, pages) = match self.range {
            PrintRange::Selected => (PrintRange::Pages, self.selected.join(",")),
            other => (other, self.pages.clone()),
        };
        serde_json::json!({
            "range": range.word(),
            "sections": ticked.join(","),
            "pages": pages,
        })
    }

    /// Takes `range`, `sections` (the ticked numbers separated by `,`, an empty text ticks none) and `pages` of `p`;
    /// refused in words: an unknown range, the current page while no page that prints is on show, a range of selected
    /// pages while none is selected, an unknown section.
    fn set(&mut self, p: &Map<String, Value>) -> Result<(), Outcome> {
        let range = match string_param(p, "range")? {
            None => None,
            Some(w) => match PrintRange::parse(w) {
                Some(PrintRange::Current) if self.current.is_none() => {
                    return Err(Outcome::refused(key!("reason-print-no-current")));
                }
                Some(PrintRange::Selected) if self.selected.is_empty() => {
                    return Err(Outcome::refused(key!("reason-no-pages-marked")));
                }
                Some(r) => Some(r),
                None => return Err(failed(key!("error-bad-param"), &["range"])),
            },
        };
        let sections = string_param(p, "sections")?.map(str::to_owned);
        let pages = string_param(p, "pages")?.map(str::to_owned);
        if let Some(numbers) = &sections {
            let wanted: Vec<&str> = numbers
                .split(',')
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .collect();
            let known: Vec<String> = self.sections.iter().map(|s| s.number.to_string()).collect();
            if let Some(unknown) = wanted.iter().find(|n| !known.iter().any(|k| k == *n)) {
                return Err(Outcome::Failed {
                    message: if known.is_empty() {
                        format!("no section `{unknown}` (the project has no sections)")
                    } else {
                        format!("no section `{unknown}` (the sections are {})", known.join(", "))
                    },
                });
            }
            for s in &mut self.sections {
                s.ticked = wanted.contains(&s.number.to_string().as_str());
            }
        }
        if let Some(r) = range {
            self.range = r;
        }
        if let Some(text) = pages {
            self.pages = text;
        }
        self.pages_error = self.parse_error();
        Ok(())
    }
}

/// Where the pre-dialog's print set stands.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PrintBuild {
    /// Its job runs (`Whole::print_progress`).
    Building,
    /// It is built (`Whole::print_set`).
    Built {
        /// Its pages.
        pages: usize,
    },
    /// No page is chosen: doc 16a §6.17's empty state.
    Empty,
    /// The build failed, with the cause by key (no path), which the dialog says in the window's language.
    Failed(ew_api::Text),
}

/// The print pre-dialog's state.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PrintDialog {
    /// The pages it prints.
    pub choice: PageChoice,
    /// The Paper.
    pub paper: Paper,
    /// Scale to fit.
    pub fit: bool,
    /// Monochrome.
    pub monochrome: bool,
    /// The preview's page (0-based) in the built set.
    pub page: usize,
    /// Where the set stands.
    pub build: PrintBuild,
    /// The number of the build the state shows; the window's preview image is tagged with it.
    pub generation: u64,
}

impl PrintDialog {
    /// The print options of the dialog for `selection`.
    fn options(&self, selection: PageSelection) -> PrintOptions {
        PrintOptions {
            pages: selection,
            paper: self.paper,
            fit: if self.fit { Fit::ToPaper } else { Fit::Actual },
            monochrome: self.monochrome,
            ..PrintOptions::default()
        }
    }

    /// The Paper choice's words: "Sheet size" or the paper's name.
    pub fn paper_text(paper: Paper) -> String {
        match paper {
            Paper::Sheet => strings::text(key!("print-paper-sheet")).to_owned(),
            other => other.name().to_owned(),
        }
    }
}

/// How the window is to print a built set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PrintVia {
    /// Print…: the system's way to print (on Linux the portal, then `lp`, then the viewer).
    Printer,
    /// Open in PDF viewer.
    Viewer,
}

/// A built print set for the window to print, taken once.
#[derive(Clone, Debug)]
pub struct PrintRequest {
    /// The set: its PDF and its placed pages.
    pub set: Arc<PrintSet>,
    /// The job's title in the spooler and the viewer's file stem: the project's name.
    pub title: String,
    /// Print… or Open in PDF viewer.
    pub via: PrintVia,
    /// Whether the set is drawn in black and grey.
    pub monochrome: bool,
    /// The print's cancel signal: the Cancel of its entry in the Jobs pane sets it, and the platform
    /// hands it to the print job.
    pub cancel: Arc<std::sync::atomic::AtomicBool>,
}

/// How a print the window started ended (the platform's report).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PrintEnd {
    /// Sent to a printer (the system's print dialog, or `lp`).
    Printed,
    /// Opened in the PDF viewer.
    Opened,
    /// Sent to the default printer through `lp` after the system's print dialog failed (the notice).
    FellBackToPrinter,
    /// Opened in the PDF viewer after the ways to print before it failed (the notice).
    FellBackToViewer,
    /// The person cancelled the system's print dialog: no toast.
    Cancelled,
    /// Every way failed; the last cause in words.
    Failed(String),
    /// The window has no way to print (the platform's default).
    Unavailable,
}

/// The print job and what it built (the dialog's state is [`OutputsDialog::Print`]).
#[derive(Default)]
pub(crate) struct PrintState {
    /// The running build: its generation and its job.
    job: Option<(u64, Job<Result<PrintSet, OutputError>>)>,
    /// The built set of a generation.
    set: Option<(u64, Arc<PrintSet>)>,
    /// The last generation started.
    generation: u64,
    /// The request the window takes.
    request: Option<PrintRequest>,
    /// The title of the print the window runs, for its toast.
    printing: Option<String>,
}

impl std::fmt::Debug for PrintState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PrintState")
            .field("generation", &self.generation)
            .field("building", &self.job.is_some())
            .field("built", &self.set.as_ref().map(|(g, _)| *g))
            .finish_non_exhaustive()
    }
}

/// A `print.page {to}` step.
fn page_step(p: &Map<String, Value>) -> Result<Option<i64>, Outcome> {
    match string_param(p, "to")? {
        None => Ok(None),
        Some("next") => Ok(Some(1)),
        Some("previous") => Ok(Some(-1)),
        Some(_) => Err(failed(key!("error-bad-param"), &["to"])),
    }
}

impl Area<State> {
    /// The print pre-dialog, when it is open.
    fn print_dialog_mut(&mut self) -> Option<&mut PrintDialog> {
        match &mut self.dialog {
            Some(Dialog::Outputs(OutputsDialog::Print(d))) => Some(d),
            _ => None,
        }
    }

    /// The print pre-dialog's state, when it is open.
    pub fn print_dialog(&self) -> Option<&PrintDialog> {
        match &self.dialog {
            Some(Dialog::Outputs(OutputsDialog::Print(d))) => Some(d),
            _ => None,
        }
    }

    /// The built print set the dialog shows, when it is built.
    pub fn print_set(&self) -> Option<&Arc<PrintSet>> {
        let d = self.print_dialog()?;
        self.state()
            .print
            .set
            .as_ref()
            .filter(|(g, _)| *g == d.generation)
            .map(|(_, s)| s)
    }

    /// The progress of the running build, when one runs.
    pub fn print_progress(&self) -> Option<Progress> {
        self.state().print.job.as_ref().map(|(_, j)| j.progress())
    }

    /// Whether the window must wait for the print build (a visual run): one runs and no test gate holds it.
    pub fn print_waits(&self) -> bool {
        self.state().print.job.is_some() && self.jobs.hooks.gate().is_none()
    }

    /// The print request the window hands to its platform, taken once.
    pub fn take_print_request(&mut self) -> Option<PrintRequest> {
        let request = self.state_mut().print.request.take()?;
        self.state_mut().print.printing = Some(request.title.clone());
        // The print shows in the Jobs pane while the platform runs it, with its Cancel.
        let (rev, epoch) = self
            .project
            .as_ref()
            .map_or((0, 0), |p| (p.session.world().rev.0, p.epoch));
        self.jobs.start_flagged(
            JobKind::Print,
            request.title.clone(),
            rev,
            epoch,
            Arc::clone(&request.cancel),
        );
        Some(request)
    }

    /// The end of the print the window ran: its one toast (none for a cancel).
    pub fn print_done(&mut self, end: PrintEnd) {
        let title = self.state_mut().print.printing.take().unwrap_or_default();
        // The print's entry in the Jobs pane goes; the toast tells its end.
        let mut cancelled = false;
        if let Some(i) = self
            .jobs
            .entries
            .iter()
            .position(|e| e.kind == JobKind::Print && e.is_running())
        {
            cancelled = self.jobs.entries[i]
                .cancel
                .as_ref()
                .is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed));
            self.jobs.entries.remove(i);
        }
        let failed = matches!(end, PrintEnd::Failed(_));
        let text = match end {
            // A way that hands a file over cannot take it back; a Cancel that came too late says
            // where the print went instead of telling it as done.
            PrintEnd::Printed | PrintEnd::FellBackToPrinter if cancelled => {
                strings::format(key!("toast-print-cancel-late-printer"), &[&title])
            }
            PrintEnd::Opened | PrintEnd::FellBackToViewer if cancelled => {
                strings::format(key!("toast-print-cancel-late-viewer"), &[&title])
            }
            PrintEnd::Printed => strings::format(key!("toast-print-printed"), &[&title]),
            PrintEnd::Opened => strings::format(key!("toast-print-opened"), &[&title]),
            PrintEnd::FellBackToPrinter => strings::format(key!("toast-print-fallback-printer"), &[&title]),
            PrintEnd::FellBackToViewer => strings::format(key!("toast-print-fallback-viewer"), &[&title]),
            PrintEnd::Cancelled => return,
            PrintEnd::Failed(cause) => {
                // The text ends its own sentence: a cause's closing full stop would double it.
                strings::format(
                    key!("toast-print-failed"),
                    &[cause.strip_suffix('.').unwrap_or(&cause)],
                )
            }
            PrintEnd::Unavailable => strings::text(key!("print-unavailable")).to_owned(),
        };
        let note = crate::notifications::Note::new("print", text);
        // A failure shows in the failure's tone, as a failed export does.
        self.notes.push(if failed {
            note.toned(crate::notifications::NoteTone::Error)
        } else {
            note
        });
    }

    /// Cancels the running build and forgets the built set (the dialog closes).
    pub(in crate::shell) fn drop_print(&mut self) {
        if let Some((_, job)) = self.state_mut().print.job.take() {
            job.cancel();
        }
        self.state_mut().print.set = None;
    }

    /// Cancels the running build and waits for its end (the shell's end: no thread outlives it).
    pub(in crate::shell) fn stop_print(&mut self) {
        if let Some((_, job)) = self.state_mut().print.job.take() {
            job.cancel();
            let _ = job.wait();
        }
        self.state_mut().print.set = None;
    }

    /// A new choice of pages: the whole project, the project's sections unticked, the current page and the pages
    /// selected in the Pages navigator as they stand; `None` without a project.
    fn page_choice(&self) -> Option<PageChoice> {
        let project = crate::shell::gated(&self.project).ok()?;
        let sections = ew_api::output::print::sections(&project.session.query())
            .into_iter()
            .map(|(number, title)| PrintSection {
                number,
                title,
                ticked: false,
            })
            .collect();
        // The marked rows of the Pages navigator, in page order; a report block's place prints nothing.
        let rows = self.page_rows();
        let mut marked: Vec<usize> = self
            .navigator
            .marked
            .iter()
            .filter_map(|k| crate::navigator::PageNavigator::page_of(k, rows))
            .filter(|i| rows[*i].printed)
            .collect();
        marked.sort_unstable();
        marked.dedup();
        let current = self
            .current_folio()
            .filter(|f| PageRow::by_folio(rows, f).is_none_or(|r| r.printed))
            .map(str::to_owned);
        let mut selected: Vec<String> = marked.into_iter().map(|i| rows[i].folio.clone()).collect();
        // The page on show alone, marked as the list keeps its row, is the Current page's choice, not a second one.
        if selected.len() == 1 && selected.first() == current.as_ref() {
            selected.clear();
        }
        // The folios only a place holds (a report block's, a divider's), which the Pages text may name and nothing
        // prints.
        let places = rows
            .iter()
            .filter(|r| !r.printed && !rows.iter().any(|o| o.printed && o.folio == r.folio))
            .map(|r| {
                let divider = (!r.generated)
                    .then(|| r.section.as_ref().map(|(n, _)| *n))
                    .flatten();
                (r.folio.clone(), divider)
            })
            .collect();
        Some(PageChoice {
            range: PrintRange::All,
            sections,
            pages: String::new(),
            pages_error: None,
            current,
            selected,
            places,
        })
    }

    /// `file.export_pdf {path?, range?, sections?, pages?, replace?, wait?}`: the export as a job writing `path` through
    /// its hidden sibling, of the pages the range chooses (Print…'s Range, [`PageChoice`];
    /// absent: the whole project). In the window, without a path and a range, it asks which pages first
    /// ([`OutputsDialog::ExportPdf`]), whose Export… asks for the file. Refused in words: no page chosen.
    pub(crate) fn act_export_pdf(&mut self, p: &Map<String, Value>) -> Outcome {
        // The pages: the open dialog's choice, else a new one, with what the step says of them.
        let from_dialog = matches!(self.dialog, Some(Dialog::Outputs(OutputsDialog::ExportPdf(_))));
        let choice = match &self.dialog {
            Some(Dialog::Outputs(OutputsDialog::ExportPdf(c))) => Some((**c).clone()),
            _ => self.page_choice(),
        };
        let Some(mut choice) = choice else {
            return Outcome::refused(key!("reason-no-project"));
        };
        if let Err(out) = choice.set(p) {
            return out;
        }
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => absolute_target(PathBuf::from(path)),
            // The window asks which pages first, then for the file.
            Ok(None) if self.mode == Mode::Gui && !from_dialog && !p.contains_key("range") => {
                return self.open_dialog(Dialog::Outputs(OutputsDialog::ExportPdf(Box::new(choice))));
            }
            // The native save dialog asks about an existing file itself, so its answer carries `replace`.
            Ok(None) => {
                let Some(pages) = choice.selection() else {
                    return Outcome::refused(key!("reason-print-no-pages"));
                };
                let mut rest = p.clone();
                if let Value::Object(pages) = choice.params() {
                    rest.extend(pages);
                }
                rest.insert("replace".to_owned(), Value::Bool(true));
                if from_dialog {
                    self.dialog = None;
                }
                let name = self.project_session().map(|s| s.drawings_file_name(&pages));
                return match name {
                    Some(name) => self.need_path_named("file.export_pdf", Prompt::SavePdf, &rest, name),
                    None => self.need_path("file.export_pdf", Prompt::SavePdf, "path", &rest),
                };
            }
        };
        let (replace, wait) = match (bool_param(p, "replace", false), bool_param(p, "wait", true)) {
            (Ok(r), Ok(w)) => (r, w),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let project = or_return!(crate::shell::gated(&self.project));
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            return failed(key!("error-bad-param"), &["path"]);
        };
        // A print being spooled and a drawing import write no file and run beside the export.
        if self
            .jobs
            .entries()
            .any(|e| e.is_running() && matches!(e.kind, JobKind::Pdf | JobKind::Table))
        {
            return Outcome::refused(key!("reason-export-running"));
        }
        // A PDF renamed over a file of the open project would damage it.
        if inside(&project.dir, &path) {
            return Outcome::refused(key!("reason-export-into-project"));
        }
        if path.exists() && !replace {
            return Outcome::refused(key!("reason-file-exists"));
        }
        let Some(pages) = choice.selection() else {
            return Outcome::refused(key!("reason-print-no-pages"));
        };
        let rev = project.session.world().rev.0;
        let epoch = project.epoch;
        let job = project.session.export_job(&ExportOptions {
            pages,
            ..ExportOptions::default()
        });
        self.count(|c| c.export_job += 1);
        let number = match self.jobs.start_export(job, path, name, rev, epoch) {
            Ok(n) => n,
            Err(_) => {
                return self.fail_banner(Banner::of(
                    key!("error-export"),
                    &[strings::text(key!("error-no-thread"))],
                ));
            }
        };
        // Headless the step waits for its job (deterministic transcripts) unless `wait: false`; the window never waits.
        if self.mode == Mode::Headless && wait {
            return self.wait_job(number);
        }
        Outcome::Done
    }

    /// `export_pdf.set {range?, sections?, pages?}`: changes Export PDF's choice of pages while its dialog is open.
    pub(crate) fn act_export_pdf_set(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(Dialog::Outputs(OutputsDialog::ExportPdf(choice))) = &mut self.dialog else {
            return Outcome::refused(key!("reason-no-export-pdf-dialog"));
        };
        match choice.set(p) {
            Ok(()) => Outcome::Done,
            Err(out) => out,
        }
    }

    /// `file.print {range?, sections?, pages?, paper?, fit?, mono?, wait?}` (Output ▸ Print…, Ctrl+P): opens the
    /// print pre-dialog with these options and starts its build.
    pub(crate) fn act_file_print(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(choice) = self.page_choice() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        self.drop_print();
        self.open_dialog(Dialog::Outputs(OutputsDialog::Print(Box::new(PrintDialog {
            choice,
            paper: Paper::Sheet,
            fit: false,
            monochrome: false,
            page: 0,
            build: PrintBuild::Empty,
            generation: 0,
        }))));
        self.act_print_set(p)
    }

    /// `print.set {range?, sections?, pages?, paper?, fit?, mono?, wait?}`: changes the pre-dialog's options; the
    /// running build is cancelled and one starts for the new options. `sections` is the ticked numbers separated by
    /// `,` (an empty text ticks none).
    pub(crate) fn act_print_set(&mut self, p: &Map<String, Value>) -> Outcome {
        let paper = match string_param(p, "paper") {
            Err(e) => return e,
            Ok(None) => None,
            Ok(Some(name)) => match Paper::parse(name) {
                Ok(paper) => Some(paper),
                Err(ew_api::output::print::PrintError::UnknownPaper(name)) => {
                    let names: Vec<&str> = Paper::ALL.iter().map(|p| p.name()).collect();
                    return failed(key!("error-unknown-paper"), &[&name, &names.join(", ")]);
                }
            },
        };
        let wait = or_return!(bool_param(p, "wait", true));
        let Some(d) = self.print_dialog_mut() else {
            return Outcome::refused(key!("reason-no-print-dialog"));
        };
        let flags = [("fit", d.fit), ("mono", d.monochrome)].map(|(name, now)| bool_param(p, name, now));
        let [fit, mono] = match flags {
            [Ok(f), Ok(m)] => [f, m],
            [Err(e), _] | [_, Err(e)] => return e,
        };
        if let Err(out) = d.choice.set(p) {
            return out;
        }
        if let Some(paper) = paper {
            d.paper = paper;
        }
        d.fit = fit;
        d.monochrome = mono;
        self.start_print_build();
        if self.mode == Mode::Headless && wait {
            self.wait_print();
        }
        Outcome::Done
    }

    /// `print.page {to?: next|previous, page?}`: the preview's page, `page` counted from 1, clamped to the set.
    pub(crate) fn act_print_page(&mut self, p: &Map<String, Value>) -> Outcome {
        let step = or_return!(page_step(p));
        let page = match p.get("page") {
            None => None,
            Some(v) => match v.as_u64().filter(|n| *n >= 1) {
                Some(n) => Some(usize::try_from(n - 1).unwrap_or(usize::MAX)),
                None => return failed(key!("error-bad-param"), &["page"]),
            },
        };
        let pages = self.print_set().map_or(0, |s| s.pages.len());
        let Some(d) = self.print_dialog_mut() else {
            return Outcome::refused(key!("reason-no-print-dialog"));
        };
        let last = pages.saturating_sub(1);
        let mut at = page.unwrap_or(d.page);
        match step {
            Some(1) => at = at.saturating_add(1),
            Some(_) => at = at.saturating_sub(1),
            None => {}
        }
        d.page = at.min(last);
        Outcome::Done
    }

    /// `print.send {via?: printer|viewer}`: hands the built set to the window (Print… or Open in PDF viewer) and
    /// closes the dialog.
    pub(crate) fn act_print_send(&mut self, p: &Map<String, Value>) -> Outcome {
        let via = match string_param(p, "via") {
            Err(e) => return e,
            Ok(None | Some("printer")) => PrintVia::Printer,
            Ok(Some("viewer")) => PrintVia::Viewer,
            Ok(Some(_)) => return failed(key!("error-bad-param"), &["via"]),
        };
        let Some(set) = self.print_set().cloned() else {
            return Outcome::refused(key!("reason-print-not-built"));
        };
        let monochrome = self.print_dialog().is_some_and(|d| d.monochrome);
        // As `ew print`: the project directory's name without its extension.
        let name = self.project_name().unwrap_or("project");
        let title = std::path::Path::new(name)
            .file_stem()
            .map_or_else(|| name.to_owned(), |s| s.to_string_lossy().into_owned());
        self.state_mut().print.request = Some(PrintRequest {
            set,
            title,
            via,
            monochrome,
            cancel: Arc::default(),
        });
        self.drop_print();
        self.dialog = None;
        Outcome::Done
    }

    /// Cancels the running build and starts one for the dialog's options (none when no page is chosen).
    fn start_print_build(&mut self) {
        if let Some((_, job)) = self.state_mut().print.job.take() {
            job.cancel();
        }
        self.state_mut().print.set = None;
        self.state_mut().print.generation += 1;
        let generation = self.state().print.generation;
        let options = JobOptions {
            name: JobKind::Print.word().to_owned(),
            waker: self.jobs.waker.clone(),
            gate: self.jobs.hooks.gate(),
        };
        let Some(d) = self.print_dialog() else { return };
        let selection = d.choice.selection();
        let job = match (&self.project, selection) {
            (Some(project), Some(selection)) => {
                let job = project.session.print_set_job(&d.options(selection));
                Some(Job::spawn(options, move |ctl| job.run_typed(ctl)))
            }
            _ => None,
        };
        let build = match job {
            Some(Ok(job)) => {
                self.state_mut().print.job = Some((generation, job));
                PrintBuild::Building
            }
            Some(Err(_)) => PrintBuild::Failed(strings::keyed(key!("error-no-thread"), Vec::new())),
            None => PrintBuild::Empty,
        };
        if let Some(d) = self.print_dialog_mut() {
            d.generation = generation;
            d.page = 0;
            d.build = build;
        }
    }

    /// Waits for the running build and takes its end.
    pub fn wait_print(&mut self) {
        if let Some((generation, job)) = self.state_mut().print.job.take() {
            let end = job.wait();
            self.finish_print(generation, end);
        }
    }

    /// Waits for build `generation` and takes its end, as a session record's wait line that names it does (doc 16
    /// §3.11); `false` when no build of that generation runs here.
    pub fn take_print_end(&mut self, generation: u64) -> bool {
        let running = self
            .state()
            .print
            .job
            .as_ref()
            .is_some_and(|(g, _)| *g == generation);
        if running {
            self.wait_print();
        }
        running
    }

    /// Takes the end of a finished build (the window every frame, the script runner before every step); a build
    /// whose dialog has closed is cancelled.
    pub(in crate::shell) fn poll_print(&mut self) {
        if self.print_dialog().is_none() {
            self.drop_print();
            return;
        }
        // A replay's build ends at its wait line (`Frame::hold_jobs`).
        if self.jobs.held() {
            return;
        }
        let ended = match &mut self.state_mut().print.job {
            Some((generation, job)) => job.try_end().map(|end| (*generation, end)),
            None => None,
        };
        if let Some((generation, end)) = ended {
            self.state_mut().print.job = None;
            self.finish_print(generation, end);
        }
    }

    /// The end of build `generation`: the dialog's state, when it still shows that build.
    fn finish_print(&mut self, generation: u64, end: JobEnd<Result<PrintSet, OutputError>>) {
        // A selection the page order refuses is the Pages text's refusal, shown once under the field
        // in words while the preview shows the empty state; any other failure shows in the preview only. The
        // refusal is told by its kind, `OutputError::Selection`, never by its text.
        let pages = self
            .print_dialog()
            .is_some_and(|d| d.choice.range == PrintRange::Pages);
        let (build, set, field_error) = match end {
            JobEnd::Done(Ok(set)) => (
                PrintBuild::Built {
                    pages: set.pages.len(),
                },
                Some(Arc::new(set)),
                None,
            ),
            JobEnd::Cancelled => (PrintBuild::Empty, None, None),
            JobEnd::Done(Err(OutputError::Selection(_))) if pages => (
                PrintBuild::Empty,
                None,
                Some(strings::keyed(key!("print-pages-error"), Vec::new()).into()),
            ),
            JobEnd::Done(Err(e)) => (PrintBuild::Failed(ew_api::output::output_refusal(&e)), None, None),
            // The build's own failures are its `OutputError`s above; a failure of the job itself comes worded.
            JobEnd::Failed(cause) => (PrintBuild::Failed(ew_api::Text::bare(cause)), None, None),
            JobEnd::Panicked => (
                PrintBuild::Failed(strings::keyed(key!("job-cause-internal"), Vec::new())),
                None,
                None,
            ),
        };
        let Some(d) = self.print_dialog_mut() else { return };
        if d.generation != generation {
            return;
        }
        // A Pages text the page order refuses shows its refusal under the field.
        if d.choice.range == PrintRange::Pages {
            d.choice.pages_error = field_error;
        }
        d.build = build;
        d.page = 0;
        self.state_mut().print.set = set.map(|s| (generation, s));
    }

    /// The preview's caption: "1 of 5".
    pub fn print_page_text(&self) -> Option<String> {
        let d = self.print_dialog()?;
        let set = self.print_set()?;
        Some(strings::format(
            key!("print-page-of"),
            &[&(d.page + 1).to_string(), &set.pages.len().to_string()],
        ))
    }

    /// The progress line of a running build (doc 16a §6.19): "Building the print set… 40 %", or the writing phase's line.
    pub fn print_progress_text(&self) -> Option<String> {
        let p = self.print_progress()?;
        Some(if p.total == 0 && p.phase == "writing" {
            strings::text(key!("print-writing")).to_owned()
        } else {
            let percent = (u64::from(p.done) * 100)
                .checked_div(u64::from(p.total))
                .unwrap_or(0);
            strings::format(key!("print-building"), &[&percent.to_string()])
        })
    }

    /// Why Print… and Open in PDF viewer are disabled now; `None` once the set is built.
    pub fn print_disabled_reason(&self) -> Option<String> {
        let d = self.print_dialog()?;
        match &d.build {
            PrintBuild::Built { .. } if self.print_set().is_some() => None,
            // A refused Pages text says why in words.
            PrintBuild::Empty if d.choice.range == PrintRange::Pages && d.choice.pages_error.is_some() => {
                Some(strings::format(
                    key!("reason-print-not-a-range"),
                    &[d.choice.pages.trim()],
                ))
            }
            PrintBuild::Empty => Some(strings::text(key!("reason-print-no-pages")).to_owned()),
            PrintBuild::Failed(_) => Some(strings::text(key!("reason-print-failed")).to_owned()),
            _ => Some(strings::text(key!("reason-print-not-built")).to_owned()),
        }
    }
}
