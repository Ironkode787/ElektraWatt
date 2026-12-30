// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shell's jobs (doc 16 §8.3): the PDF export as a job of `ew_jobs`, its entries in the
//! Jobs pane, and the file rule.
//!
//! **The file rule.** The job's body runs the export ([`ew_api::output::ExportJob::run`]) and then writes the bytes to
//! the hidden sibling `.<file name>.ew-part` in the target's folder, syncs it and renames it over the target. A guard
//! removes the sibling on every other way out of the body, a cancel at the checkpoint before the rename, a failure,
//! a panic (the guard drops while the panic unwinds), so no partial file remains; after the rename the export is done.
//! The cause of a failure is a fixed English text by the I/O error's kind, never a path. A DXF set (doc 09 §4.9)
//! replaces its folder as a whole after the same checkpoint ([`ew_api::file::write_file_set`]).
//!
//! **Determinism.** Nothing here prints a progress number, an elapsed time or a path; the window keeps its own clock
//! for the elapsed time and the 200 ms rule. The entries are numbered from 1 per shell; the last [`MAX_JOBS`] are kept.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use ew_api::ew_jobs::{Gate, Job, JobCtl, JobEnd, JobError, JobOptions, Progress, Waker};
use ew_api::file::{FileSetError, Staged, write_file_set};
use ew_api::output::{
    CsvOptions, DXF_SET_EXTENSIONS, DxfExportJob, ExportJob, PageFinding, Table, WorkbookMeta,
};

use crate::key;
use crate::strings;
use crate::strings::Key;

/// The most entries the Jobs pane keeps (the oldest finished one goes first).
pub const MAX_JOBS: usize = 20;

/// The checkpoint of an export before it writes its file: a cancel there writes nothing, and a replay's hold keeps the
/// job there ([`JobsState::hold`]).
const RENAME: &str = "rename";

/// What a job does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobKind {
    /// The PDF export (`file.export_pdf`).
    Pdf,
    /// The print set of the print pre-dialog (`file.print`): it writes no file, and
    /// the dialog shows its progress in the preview's place rather than the Jobs pane.
    Print,
    /// A navigator's table as XLSX or CSV (`navigator.export_table`).
    Table,
    /// A drawing read, probed and converted for File ▸ Import… (`file.import_drawing`): it writes no file,
    /// and its end opens the dialog or makes the page or underlay.
    Import,
    /// The DXF set (`file.export_dxf`, doc 09 §4.9): a folder of page files and the pictures they name.
    Dxf,
    /// A file read for an import (an EDZ or a parts XML, a PLC exchange file, a report spreadsheet): it
    /// writes no file, and its end opens the import's dialog or card, or makes the project.
    Read,
    /// The package for the workshop (`package.export`, doc 13-package §8): one ZIP, a draft's or a release's; its end
    /// counts the files it holds.
    Package {
        /// Whether it is a draft.
        draft: bool,
    },
}

impl JobKind {
    /// The word in the describe text.
    pub fn word(self) -> &'static str {
        match self {
            JobKind::Pdf => "pdf",
            JobKind::Print => "print",
            JobKind::Table => "table",
            JobKind::Import => "import",
            JobKind::Dxf => "dxf",
            JobKind::Read => "read",
            JobKind::Package { .. } => "package",
        }
    }

    /// Whether it writes a file, under the file rule: an export, whose end the window takes from its thread in a frame
    /// of its own and a session record's replay holds until the record's wait line names it (doc 16 §3.11). A print, a
    /// drawing import and a read end in their own ways.
    pub fn writes_file(self) -> bool {
        match self {
            JobKind::Pdf | JobKind::Table | JobKind::Dxf | JobKind::Package { .. } => true,
            JobKind::Print | JobKind::Import | JobKind::Read => false,
        }
    }

    /// The key of the kind's label (`PDF export`) in [`crate::strings`].
    pub fn label_key(self) -> Key<'static> {
        match self {
            JobKind::Pdf => key!("job-kind-pdf"),
            JobKind::Print => key!("job-kind-print"),
            JobKind::Table => key!("job-kind-table"),
            JobKind::Import => key!("job-kind-import"),
            JobKind::Dxf => key!("job-kind-dxf"),
            JobKind::Read => key!("job-kind-read"),
            JobKind::Package { .. } => key!("job-kind-package"),
        }
    }
}

/// Where a job stands.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum JobStatus {
    /// Its thread runs.
    Running,
    /// The file is written.
    Done {
        /// The pages of the PDF; `None` for a table, which has none.
        pages: Option<usize>,
        /// Its size in KiB, rounded up.
        kib: usize,
        /// The model's revision when the end arrived, when it had moved from the job's (`now <m>`).
        now: Option<u64>,
    },
    /// It met its cancel flag; no file was written.
    Cancelled,
    /// It failed, with the cause (no path); a panic reads "an internal error".
    Failed(String),
}

/// What the export job's body hands back.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExportDone {
    /// The pages of the PDF.
    pub pages: usize,
    /// The drawing pages and the section divider pages among them.
    pub kinds: ew_api::output::PageKinds,
    /// The bytes written.
    pub bytes: usize,
    /// The folios of a DXF set's pages with shapes drawn whole ([`PageFinding::DrawnWhole`]).
    pub drawn_whole: Vec<String>,
}

/// One entry of the Jobs pane.
#[derive(Debug)]
pub struct JobEntry {
    /// Counted from 1 per shell.
    pub number: u64,
    /// What it does.
    pub kind: JobKind,
    /// The file's base name.
    pub name: String,
    /// The revision it runs on (`as of rev <r>`).
    pub rev: u64,
    /// Where it stands.
    pub status: JobStatus,
    /// The project session it was made in.
    pub(crate) epoch: u64,
    /// The target (never printed).
    pub(crate) path: PathBuf,
    /// Whether an earlier file, or an earlier DXF set, stood at the target when the job began.
    pub(crate) replaces: bool,
    /// The running job; `None` once its end has been taken, and for a print.
    pub(crate) handle: Option<Job<ExportDone>>,
    /// The cancel signal of a print the window hands to its platform: the entry's Cancel sets it;
    /// `None` for the other jobs.
    pub(crate) cancel: Option<Arc<AtomicBool>>,
    /// The notification text of a failed, cancelled or panicked end that no step waited for (a `wait: false` export
    /// whose end was taken by polling or at the end of a headless run); cleared when a waiting step takes the end.
    /// The headless runner reports these on stderr.
    pub(crate) unseen_failure: Option<String>,
    /// Whether a step waited for the job (a waiting `file.export_pdf` or `jobs.wait`), set for every outcome and
    /// never by a poll: `jobs.wait {}` picks the newest job no step waited for, so its choice does not depend on
    /// which poll took an end.
    pub(crate) waited: bool,
    /// A replay's hold on this job alone ([`JobsState::hold`]); `None` otherwise.
    pub(crate) held: Option<Gate>,
}

impl JobEntry {
    /// The last progress of a running job.
    pub fn progress(&self) -> Option<Progress> {
        self.handle.as_ref().map(Job::progress)
    }

    /// Whether it runs.
    pub fn is_running(&self) -> bool {
        self.status == JobStatus::Running
    }
}

/// The jobs of the shell.
#[derive(Default)]
pub struct JobsState {
    pub(crate) entries: VecDeque<JobEntry>,
    pub(crate) next: u64,
    /// The window's repaint request; `None` headless.
    pub(crate) waker: Option<Waker>,
    /// The test gate and fault of the jobs started from now on (empty in a release build).
    pub(crate) hooks: TestHooks,
    /// Whether a session record's replay holds the export jobs ([`JobsState::hold`]).
    holds: bool,
    /// The written file the window must hand to the system's file opener (Open PDF), taken once.
    pub(crate) open_request: Option<std::path::PathBuf>,
    /// The web address the window must hand to the system's browser (a part's document), taken once.
    pub(crate) address_request: Option<String>,
}

/// The test hooks of the export jobs (a debug build's): a gate and a fault. In a release build the struct is empty,
/// no job gets a gate and the body checks no fault, so neither is compiled into the product.
#[derive(Clone, Default)]
pub(crate) struct TestHooks {
    /// The test gate (`Frame::set_job_gate_for_tests`).
    #[cfg(debug_assertions)]
    pub(crate) gate: Option<Gate>,
    /// A test fault (`Frame::set_job_panic_for_tests`): the body panics at this step.
    #[cfg(debug_assertions)]
    pub(crate) panic_at: Option<&'static str>,
}

#[cfg(debug_assertions)]
impl TestHooks {
    /// The gate a new job gets.
    pub(crate) fn gate(&self) -> Option<Gate> {
        self.gate.clone()
    }

    /// Lets the gate go: it would hold a cancelled job at its checkpoint.
    fn release(&mut self) {
        self.gate = None;
    }

    /// Panics when the test asked for a fault at `step`.
    pub(crate) fn fault(&self, step: &'static str) {
        assert!(self.panic_at != Some(step), "a test fault at {step}");
    }
}

#[cfg(not(debug_assertions))]
impl TestHooks {
    /// No gate.
    pub(crate) fn gate(&self) -> Option<Gate> {
        None
    }

    /// Nothing to let go.
    fn release(&mut self) {}

    /// No fault.
    pub(crate) fn fault(&self, _step: &'static str) {}
}

impl std::fmt::Debug for JobsState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JobsState")
            .field("entries", &self.entries)
            .field("next", &self.next)
            .finish_non_exhaustive()
    }
}

impl JobsState {
    /// The entries, oldest first.
    pub fn entries(&self) -> impl Iterator<Item = &JobEntry> {
        self.entries.iter()
    }

    /// The entry numbered `number`.
    pub fn get(&self, number: u64) -> Option<&JobEntry> {
        self.entries.iter().find(|e| e.number == number)
    }

    pub(crate) fn get_mut(&mut self, number: u64) -> Option<&mut JobEntry> {
        self.entries.iter_mut().find(|e| e.number == number)
    }

    /// Holds each export job started from now on before it writes its file, as a session record's replay runs (doc 16
    /// §3.11), each on a gate of its own: a wait line that names the job lets it go ([`JobsState::let_go`]) and no
    /// other, so a job ends where the record says, never by how fast its thread ran, and a cancel before then is seen
    /// as the window saw it.
    pub(crate) fn hold(&mut self) {
        self.holds = true;
    }

    /// Whether the jobs are held ([`JobsState::hold`]).
    pub(crate) fn held(&self) -> bool {
        self.holds
    }

    /// Lets job `number` go on past its hold, for a wait that blocks on it.
    pub(crate) fn let_go(&self, number: u64) {
        if let Some(gate) = self.get(number).and_then(|e| e.held.as_ref()) {
            gate.open();
        }
    }

    /// Lets every held job go on: the end of a run, and of the shell.
    pub(crate) fn let_all_go(&self) {
        for gate in self.entries.iter().filter_map(|e| e.held.as_ref()) {
            gate.open();
        }
    }

    /// The number of running jobs.
    pub fn running(&self) -> usize {
        self.entries.iter().filter(|e| e.is_running()).count()
    }

    /// The newest running job.
    pub fn newest_running(&self) -> Option<&JobEntry> {
        self.entries.iter().rev().find(|e| e.is_running())
    }

    /// The numbers the pane holds, oldest first (the valid numbers of a refusal).
    pub(crate) fn numbers(&self) -> Vec<u64> {
        self.entries.iter().map(|e| e.number).collect()
    }

    /// Starts the export job `job` writing `target` (its base name `name`, revision `rev`, project session `epoch`);
    /// returns its number.
    pub(crate) fn start_export(
        &mut self,
        job: ExportJob,
        target: PathBuf,
        name: String,
        rev: u64,
        epoch: u64,
    ) -> std::io::Result<u64> {
        let produce = move |ctl: &JobCtl| match job.run_typed(ctl)? {
            Ok(e) => Ok((e.bytes, (e.pages, e.kinds))),
            Err(e) => Err(output_failed(&e)),
        };
        self.start(JobKind::Pdf, produce, target, name, rev, epoch)
    }

    /// Starts the table export job: `file` encoded on the job's thread and written to
    /// `target` by the same file rule; returns its number.
    pub(crate) fn start_table(
        &mut self,
        file: TableFile,
        target: PathBuf,
        name: String,
        rev: u64,
        epoch: u64,
    ) -> std::io::Result<u64> {
        let produce = move |_: &JobCtl| file.encode().map(|bytes| (bytes, (0, Default::default())));
        self.start(JobKind::Table, produce, target, name, rev, epoch)
    }

    /// Starts the package's job: the package made on the job's thread and written to `target` by the file rule; its
    /// end's "pages" are the files the package holds. Returns its number.
    pub(crate) fn start_package(
        &mut self,
        job: ew_api::PackageJob,
        target: PathBuf,
        name: String,
        rev: u64,
        epoch: u64,
        draft: bool,
    ) -> std::io::Result<u64> {
        let produce = move |ctl: &JobCtl| match job.run(Some(ctl)) {
            Ok(p) => Ok((p.bytes, (p.paths.len(), Default::default()))),
            Err(ew_api::PackageError::Cancelled) => Err(JobError::Cancelled),
            Err(e) => Err(JobError::Failed(e.words(strings::rule_language()))),
        };
        self.start(JobKind::Package { draft }, produce, target, name, rev, epoch)
    }

    /// Starts the DXF set's job: the set built on the job's thread and written into the folder `dir` as a whole
    /// ([`dxf_body`]); returns its number.
    pub(crate) fn start_dxf(
        &mut self,
        job: DxfExportJob,
        dir: PathBuf,
        name: String,
        rev: u64,
        epoch: u64,
    ) -> std::io::Result<u64> {
        let to = dir.clone();
        let body = move |ctl: &JobCtl, hooks: &TestHooks| dxf_body(job, ctl, &to, hooks);
        self.spawn(JobKind::Dxf, body, dir, name, rev, epoch)
    }

    /// Starts a job of `kind` whose body produces the bytes (and pages) with `produce`, then writes them to `target`.
    fn start(
        &mut self,
        kind: JobKind,
        produce: impl FnOnce(&JobCtl) -> Result<(Vec<u8>, PageCount), JobError> + Send + 'static,
        target: PathBuf,
        name: String,
        rev: u64,
        epoch: u64,
    ) -> std::io::Result<u64> {
        let sibling = sibling_of(&target, &name);
        let to = target.clone();
        let body = move |ctl: &JobCtl, hooks: &TestHooks| export_body(produce, ctl, &to, &sibling, hooks);
        self.spawn(kind, body, target, name, rev, epoch)
    }

    /// Spawns the job of `kind` that runs `body` (with the test hooks) and adds its running entry for `target`.
    fn spawn(
        &mut self,
        kind: JobKind,
        body: impl FnOnce(&JobCtl, &TestHooks) -> Result<ExportDone, JobError> + Send + 'static,
        target: PathBuf,
        name: String,
        rev: u64,
        epoch: u64,
    ) -> std::io::Result<u64> {
        let held = self.holds.then(|| {
            let gate = Gate::new();
            gate.hold(RENAME);
            gate
        });
        let options = JobOptions {
            name: kind.word().to_owned(),
            waker: self.waker.clone(),
            gate: self.hooks.gate().or_else(|| held.clone()),
        };
        let hooks = self.hooks.clone();
        let replaces = target.is_file()
            || std::fs::read_dir(&target).is_ok_and(|mut files| {
                files.any(|f| f.is_ok_and(|f| f.path().extension().is_some_and(|e| e == "dxf")))
            });
        let handle = Job::spawn(options, move |ctl| body(ctl, &hooks))?;
        self.next += 1;
        let number = self.next;
        self.entries.push_back(JobEntry {
            number,
            kind,
            name,
            rev,
            status: JobStatus::Running,
            epoch,
            path: target,
            replaces,
            handle: Some(handle),
            cancel: None,
            unseen_failure: None,
            waited: false,
            held,
        });
        self.trim();
        Ok(number)
    }

    /// Adds the running entry of a job of `kind` that writes no file (a print the window hands to its platform, a
    /// drawing import): `name` its title, `cancel` its signal, which the entry's Cancel sets. Its end removes it
    /// (`Whole::print_done`, the drawing import's end), and a toast or a dialog tells it. Returns
    /// its number.
    pub(crate) fn start_flagged(
        &mut self,
        kind: JobKind,
        name: String,
        rev: u64,
        epoch: u64,
        cancel: Arc<AtomicBool>,
    ) -> u64 {
        self.next += 1;
        let number = self.next;
        self.entries.push_back(JobEntry {
            number,
            kind,
            name,
            rev,
            status: JobStatus::Running,
            epoch,
            path: PathBuf::new(),
            replaces: false,
            handle: None,
            cancel: Some(cancel),
            unseen_failure: None,
            waited: false,
            held: None,
        });
        self.trim();
        number
    }

    /// The oldest finished entries go past [`MAX_JOBS`]; a running one stays.
    fn trim(&mut self) {
        while self.entries.len() > MAX_JOBS {
            match self.entries.iter().position(|e| !e.is_running()) {
                Some(i) => {
                    self.entries.remove(i);
                }
                None => break,
            }
        }
    }

    /// Cancels every running job and waits for each to end (the shell's end: no job outlives its window or run, so
    /// no sibling is left by a killed thread). Returns each job's real end, for the shell to record: a job that had
    /// already written its file is done, not cancelled.
    pub(crate) fn stop_all(&mut self) -> Vec<(u64, JobEnd<ExportDone>)> {
        // A test gate would hold a cancelled job at its checkpoint: it is let go, and so is a replay's hold.
        self.hooks.release();
        self.let_all_go();
        let handles: Vec<(u64, Job<ExportDone>)> = self
            .entries
            .iter_mut()
            .filter_map(|e| Some((e.number, e.handle.take()?)))
            .collect();
        for (_, h) in &handles {
            h.cancel();
        }
        handles
            .into_iter()
            .map(|(number, h)| (number, h.wait()))
            .collect()
    }
}

/// What a table export job encodes: the restricted table as a workbook with its
/// metadata, or as CSV in a preset.
pub(crate) enum TableFile {
    /// A workbook (`ew_api::output::xlsx`).
    Xlsx {
        /// The table.
        table: Table,
        /// The workbook's metadata, with the base digest of the table.
        meta: WorkbookMeta,
    },
    /// A CSV (`ew_api::output::table_csv`).
    Csv {
        /// The table.
        table: Table,
        /// The preset and its options.
        options: CsvOptions,
    },
}

impl TableFile {
    /// The file's bytes; a workbook the writer refuses fails with its words in the window's language.
    fn encode(self) -> Result<Vec<u8>, JobError> {
        match self {
            TableFile::Xlsx { table, meta } => ew_api::output::xlsx(std::slice::from_ref(&table), &meta)
                .map_err(|e| JobError::Failed(strings::render(&ew_api::output::xlsx_refusal(&e)))),
            TableFile::Csv { table, options } => Ok(ew_api::output::table_csv(&table, &options).into_bytes()),
        }
    }
}

/// The hidden sibling of `target` (whose base name is `name`): `.<name>.ew-part` in the same folder.
pub fn sibling_of(target: &Path, name: &str) -> PathBuf {
    target.with_file_name(format!(".{name}.ew-part"))
}

/// The cause text of an I/O error met reading a file the person named, in the window's language
/// ([`ew_api::output::read_cause`]).
pub(crate) fn read_cause(e: &std::io::Error) -> String {
    strings::render(&ew_api::output::read_cause(e))
}

/// The cause text of an I/O error in the window's language ([`ew_api::output::io_cause`]), never a path.
pub(crate) fn io_cause(e: &std::io::Error) -> String {
    strings::render(&ew_api::output::io_cause(e))
}

/// The pages a job's body produced, and their kinds.
type PageCount = (usize, ew_api::output::PageKinds);

/// The export job's body: the export (`produce`: the bytes and the pages), then the sibling written and
/// synced, the checkpoint `rename`, the rename over the target.
fn export_body(
    produce: impl FnOnce(&JobCtl) -> Result<(Vec<u8>, PageCount), JobError>,
    ctl: &JobCtl,
    target: &Path,
    sibling: &Path,
    hooks: &TestHooks,
) -> Result<ExportDone, JobError> {
    let (bytes, (pages, kinds)) = produce(ctl)?;
    let failed = |e: std::io::Error| write_failed(&e);
    // Dropped before its commit (a cancel, a failure, a panic's unwinding), the staged file removes the sibling.
    let staged = Staged::write(
        sibling.to_path_buf(),
        target,
        &bytes,
        &std::fs::OpenOptions::new(),
    )
    .map_err(failed)?;
    // A test fault (a debug build only): a panic with the sibling on disk.
    hooks.fault("sibling");
    ctl.checkpoint(RENAME)?;
    staged.commit().map_err(failed)?;
    Ok(ExportDone {
        pages,
        kinds,
        bytes: bytes.len(),
        drawn_whole: Vec::new(),
    })
}

/// The failure of an export job's write: why, in the window's language, and where the folder or another program may
/// be the cause (access denied, the file in use, a kind without words of its own) the hint to look at them. A missing
/// folder, a full disk and a file name the system refuses say their cause whole.
fn write_failed(e: &std::io::Error) -> JobError {
    use std::io::ErrorKind as K;
    let cause = io_cause(e);
    JobError::Failed(match e.kind() {
        K::NotFound | K::StorageFull | K::InvalidInput => cause,
        _ => strings::format(key!("job-cause-check-folder"), &[&cause]),
    })
}

/// The failure of an export job whose export refused: why, in the window's language.
fn output_failed(e: &ew_api::output::OutputError) -> JobError {
    JobError::Failed(strings::render(&ew_api::output::output_refusal(e)))
}

/// The DXF set's job body: the set built ([`DxfExportJob::run_typed`]), the checkpoint `rename`, then its pages and the
/// pictures they name written into `dir` as a whole; a cancel before it writes nothing, a failure leaves the folder as
/// it was.
fn dxf_body(job: DxfExportJob, ctl: &JobCtl, dir: &Path, hooks: &TestHooks) -> Result<ExportDone, JobError> {
    let set = job.run_typed(ctl)?.map_err(|e| output_failed(&e))?;
    let files: Vec<(&str, &[u8])> = set
        .files
        .iter()
        .map(|f| (f.name.as_str(), f.text.as_bytes()))
        .chain(set.pictures.iter().map(|p| (p.name.as_str(), &*p.bytes)))
        .collect();
    // A test fault (a debug build only): a panic before the folder is touched.
    hooks.fault("sibling");
    ctl.checkpoint(RENAME)?;
    write_file_set(dir, &DXF_SET_EXTENSIONS, &files).map_err(|e| match e {
        FileSetError::Foreign(name) => {
            JobError::Failed(strings::format(key!("reason-export-dxf-folder"), &[&name]))
        }
        FileSetError::Io { error, .. } => write_failed(&error),
    })?;
    Ok(ExportDone {
        pages: set.files.len(),
        kinds: set.kinds,
        bytes: files.iter().map(|(_, b)| b.len()).sum(),
        drawn_whole: (set.findings.iter())
            .filter(|f| f.finding == PageFinding::DrawnWhole)
            .map(|f| f.folio.clone())
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sibling_is_hidden_beside_the_target() {
        assert_eq!(
            sibling_of(Path::new("out/sample.pdf"), "sample.pdf"),
            Path::new("out/.sample.pdf.ew-part")
        );
        assert_eq!(
            sibling_of(Path::new("x.pdf"), "x.pdf"),
            Path::new(".x.pdf.ew-part")
        );
    }

    #[test]
    fn io_causes_name_no_path() {
        let e = std::io::Error::new(std::io::ErrorKind::NotFound, "C:\\secret\\x.pdf");
        assert_eq!(io_cause(&e), "the folder does not exist");
        let e = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "/home/x");
        assert_eq!(io_cause(&e), "access to the folder or the file was denied");
        let e = std::io::Error::other("/tmp/y");
        assert!(!io_cause(&e).contains('/'));
    }
}
