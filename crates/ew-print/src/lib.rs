// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! OS print adapters with per-OS features (ADR-0015 amendment 1).
//!
//! `ew-api` builds the print set (the PDF is the print master); the binaries hand its fields to an adapter here as a
//! [`PrintJob`], and the adapter hands it to the OS through [`PrintAdapter::print`]. Part 2's adapters are processes,
//! spawned with arguments and never through a shell:
//!
//! - [`Lp`] (Linux, CUPS): `lp [-d <printer>] -t <title> <file>`, the set written to a fresh file in the temporary
//!   directory first and removed after `lp` returns, whatever it returns;
//! - [`Viewer`] (every platform): the set written to a fresh file `<dir>/<project>-print-<process>-<n>.pdf` and opened
//!   with the default PDF application ([`open_with_system`]), so the person prints from it; it chooses no printer, and
//!   the file stays for the viewer to read (the system's temporary-file clean-up removes it).
//!
//! Both write their file only as a new one (`create_new`, mode `0o600` on Unix), never through a name already taken.
//!
//! The crate also has the Linux portal adapter (`Portal`: xdg-desktop-portal Print through `ashpd`, Linux
//! only) and the [`Chain`] the window prints through: the adapters tried in order, a failure giving way to
//! the next with one [`Fallback`] notice; on Linux the portal, `lp`, then the viewer; on Windows the Windows
//! adapter, then the viewer; elsewhere the viewer.
//!
//! The crate also has the Windows adapter (`Windows`, Windows only): the Windows print dialog, or
//! the printer [`PrintJob::printer`] names, then each placed page rendered in bands and sent through GDI. Its module
//! is the product's one place of `unsafe` (doc 18 §11.2): the crate denies `unsafe_code` and that module alone allows
//! it, clippy's `undocumented_unsafe_blocks` asks each block for its `SAFETY:` comment, and each new block has the
//! second review NFR-SEC-04 asks for; no rule of `cargo xtask rules` checks where the keyword stands.
//!
//! Each adapter takes the program it runs as a [`Program`], so a test runs a stand-in that records its arguments.

#![deny(unsafe_code)]

mod lp;
#[cfg(target_os = "linux")]
mod portal;
mod viewer;
#[cfg(windows)]
mod windows;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

#[cfg(windows)]
pub use crate::windows::{Windows, attach_parent_console, ctrl_c_cancels};
use ew_dl::FontKey;
use ew_export::PdfPage;
use ew_render_cpu::FontBytes;
pub use lp::Lp;
#[cfg(target_os = "linux")]
pub use portal::Portal;
pub use viewer::Viewer;

/// What an adapter prints: a print set's fields (`ew_api::output::print::PrintSet`), built by the binaries.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PrintJob {
    /// The job's title in the spooler (the project's name).
    pub title: String,
    /// The print set's PDF.
    pub pdf: Vec<u8>,
    /// The print set's pages (each with its placement), for the adapters that render.
    pub pages: Vec<PdfPage>,
    /// The font files of the pages' glyph runs, for the adapters that render (the binaries fill
    /// it with `ew_api::output::font_files` of the faces the set's PDF embedded).
    pub fonts: BTreeMap<FontKey, FontBytes>,
    /// The printer; `None`: the default printer, or the one the dialog or viewer asks for.
    pub printer: Option<String>,
    /// Whether the set is drawn in black and grey.
    pub monochrome: bool,
    /// The job's cancel signal: the window's job Cancel and `ew print`'s Ctrl+C set it.
    pub cancel: PrintCancel,
}

/// The cancel signal of a [`PrintJob`], shared by its clones. An adapter that renders (the Windows
/// adapter) reads it before each band and aborts the document once it is set; the adapters that hand a file over
/// cannot take it back. Two signals are equal when they are one.
#[derive(Clone, Debug, Default)]
pub struct PrintCancel(Arc<AtomicBool>);

impl PrintCancel {
    /// A signal over `flag`, which the caller sets.
    pub fn of(flag: Arc<AtomicBool>) -> PrintCancel {
        PrintCancel(flag)
    }

    /// Sets the signal.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether the signal is set.
    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl PartialEq for PrintCancel {
    fn eq(&self, other: &PrintCancel) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for PrintCancel {}

/// What an adapter did with a job.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PrintOutcome {
    /// Handed to the spooler.
    Spooled {
        /// The printer named, `None` for the default.
        printer: Option<String>,
        /// What the spooler said on its standard output ("request id is office-42 (1 file(s))"), trimmed.
        message: String,
    },
    /// Written to `file` and opened in the default PDF application.
    Opened {
        /// The file.
        file: PathBuf,
    },
}

/// Why a job was not printed, typed: the window words each kind (`print_failure` of the window program); the
/// `Display` texts are the CLI's refusals and the log's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PrintError {
    /// The CUPS command `lp` is not installed.
    LpMissing,
    /// A printer was named for the viewer, which asks for one itself.
    PrinterWithViewer,
    /// The program could not be started.
    Spawn {
        /// The program.
        program: String,
        /// The system's reason.
        cause: OsCause,
    },
    /// The adapter stopped unexpectedly (it panicked; the chain caught it).
    Stopped {
        /// The adapter's name.
        adapter: &'static str,
    },
    /// The system's open call (`ShellExecuteW`, Windows) answered that it opened nothing, with this code.
    NotOpened {
        /// The open call's answer (32 or less).
        code: usize,
    },
    /// The program ran and failed.
    Failed {
        /// The program.
        program: String,
        /// Its exit code; `None` when it has none (the system ended it).
        status: Option<i32>,
        /// What it wrote on its error output, trimmed and at most [`MAX_MESSAGE`] characters.
        message: String,
    },
    /// The print file could not be written.
    Io {
        /// The file.
        path: PathBuf,
        /// The system's reason.
        cause: OsCause,
    },
    /// The person cancelled the system's print dialog (the portal or the Windows print dialog); nothing was printed
    /// and no other adapter is tried.
    Cancelled,
    /// The system's print dialog (the portal) could not be used.
    Portal {
        /// The portal's reason, its own English (for the log).
        reason: String,
    },
    /// Printing through Windows failed (the Windows adapter).
    Windows {
        /// What failed.
        step: PrintStep,
        /// The system's reason; `None` when it gave none.
        cause: Option<OsCause>,
    },
    /// The system has no program that opens a file of this kind ([`open_with_system`] on Windows).
    NoProgram,
}

/// A step of a print through Windows that failed ([`PrintError::Windows`]); a page by its label.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PrintStep {
    /// The print dialog.
    Dialog,
    /// The print dialog answered Print but gave no printer or no settings.
    NoPrinter,
    /// Opening the named printer.
    Open(String),
    /// `StartDocW`.
    StartDoc,
    /// `ResetDCW` with the page's paper.
    Paper(String),
    /// The device's resolution.
    Resolution,
    /// `StartPage`.
    StartPage(String),
    /// Rendering a band of the page: the renderer refused its size in pixels at the printer's resolution
    /// (`ew_render_cpu::RenderError::Size`).
    Render {
        /// The page's label.
        page: String,
        /// The width in pixels.
        width: u64,
        /// The height in pixels.
        height: u64,
    },
    /// `StretchDIBits` with a band of the page.
    Band(String),
    /// `EndPage`.
    EndPage(String),
    /// `EndDoc`.
    EndDoc,
}

impl fmt::Display for PrintStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PrintStep::Dialog => write!(f, "the Windows print dialog could not be shown"),
            PrintStep::NoPrinter => write!(
                f,
                "the Windows print dialog could not be shown: it gave no printer"
            ),
            PrintStep::Open(printer) => write!(f, "the printer `{printer}` could not be opened"),
            PrintStep::StartDoc => write!(f, "the printer did not start the document"),
            PrintStep::Paper(page) => write!(f, "the printer did not take the paper of page {page}"),
            PrintStep::Resolution => write!(f, "the printer reports no resolution"),
            PrintStep::StartPage(page) => write!(f, "the printer did not start page {page}"),
            PrintStep::Render { page, width, height } => write!(
                f,
                "page {page} could not be rendered: {}",
                ew_render_cpu::RenderError::Size {
                    width: *width,
                    height: *height,
                }
            ),
            PrintStep::Band(page) => write!(f, "the printer did not take page {page}"),
            PrintStep::EndPage(page) => write!(f, "the printer did not finish page {page}"),
            PrintStep::EndDoc => write!(f, "the printer did not finish the document"),
        }
    }
}

/// A system error as its kind and its code, which compare and clone (an `std::io::Error` does neither): the window's
/// words come from [`OsCause::error`], the log's from the system.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OsCause {
    /// The error's kind.
    pub kind: std::io::ErrorKind,
    /// The system's error code, when the system gave one.
    pub code: Option<i32>,
}

impl OsCause {
    /// The error again: the system's own by its code, else one of its kind.
    pub fn error(&self) -> std::io::Error {
        self.code
            .map_or_else(|| self.kind.into(), std::io::Error::from_raw_os_error)
    }
}

impl From<&std::io::Error> for OsCause {
    fn from(e: &std::io::Error) -> OsCause {
        OsCause {
            kind: e.kind(),
            code: e.raw_os_error(),
        }
    }
}

impl fmt::Display for OsCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error().fmt(f)
    }
}

/// The most characters of a program's error output a [`PrintError::Failed`] keeps.
pub const MAX_MESSAGE: usize = 2000;

impl fmt::Display for PrintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PrintError::LpMissing => write!(
                f,
                "printing needs the CUPS command `lp`; install cups-client or print from the window"
            ),
            PrintError::PrinterWithViewer => write!(
                f,
                "`--printer` needs `--via lp` or `--via windows`; with the viewer, choose the printer in its print \
                 dialog"
            ),
            PrintError::Spawn { program, cause } => write!(f, "`{program}` could not be started: {cause}"),
            PrintError::Stopped { adapter } => {
                write!(f, "`{adapter}` could not be started: it stopped unexpectedly")
            }
            PrintError::NotOpened { code } => {
                write!(
                    f,
                    "`ShellExecuteW` could not be started: ShellExecuteW answered {code}"
                )
            }
            PrintError::Failed {
                program,
                status,
                message,
            } => {
                write!(f, "`{program}` failed with ")?;
                match status {
                    Some(c) => write!(f, "exit code {c}")?,
                    None => write!(f, "no exit code")?,
                }
                if message.is_empty() {
                    Ok(())
                } else {
                    write!(f, ": {message}")
                }
            }
            PrintError::Io { path, cause } => write!(f, "{}: {cause}", path.display()),
            PrintError::Cancelled => write!(f, "printing was cancelled"),
            PrintError::Portal { reason } => write!(f, "the system print dialog could not be used: {reason}"),
            PrintError::Windows { step, cause: None } => write!(f, "{step}"),
            PrintError::Windows {
                step,
                cause: Some(cause),
            } => write!(f, "{step}: {cause}"),
            PrintError::NoProgram => write!(f, "no program on this system opens a file of this kind"),
        }
    }
}

impl std::error::Error for PrintError {}

/// One way to print: the OS's spooler, its PDF viewer, or a dialog.
pub trait PrintAdapter {
    /// The adapter's name as `--via` takes it (`lp`, `viewer`, `windows`).
    fn name(&self) -> &'static str;

    /// Hands `job` to the OS.
    ///
    /// # Errors
    ///
    /// [`PrintError`] when the job cannot be handed over.
    fn print(&self, job: &PrintJob) -> Result<PrintOutcome, PrintError>;
}

/// The adapters tried one after the other: the window's way to print. A failure
/// gives way to the next adapter, and the job that prints after a failure carries one [`Fallback`] notice; the
/// person's cancel of a print dialog ([`PrintError::Cancelled`]) ends the chain, so nothing prints. A panic in an
/// adapter is a failure like any other.
pub struct Chain {
    adapters: Vec<Box<dyn PrintAdapter + Send>>,
}

/// The one notice of a job that printed after a failure: which adapters failed and why, in order, and the one that
/// printed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fallback {
    /// The adapters that failed before, with their errors.
    pub failed: Vec<(&'static str, PrintError)>,
    /// The adapter that printed.
    pub used: &'static str,
}

/// What a [`Chain`] did with a job.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Printed {
    /// The adapter that printed.
    pub adapter: &'static str,
    /// What it did.
    pub outcome: PrintOutcome,
    /// The notice when an adapter before it failed.
    pub fallback: Option<Fallback>,
}

impl Chain {
    /// The chain of `adapters`, tried in their order.
    pub fn new(adapters: Vec<Box<dyn PrintAdapter + Send>>) -> Chain {
        Chain { adapters }
    }

    /// The window's Print… on this system: on Linux the portal, then `lp`,
    /// then the viewer; on Windows the Windows adapter (its print dialog), then the viewer; on other systems the
    /// viewer. Print files go to `temp_dir`; `project` names the viewer's file.
    pub fn system(temp_dir: PathBuf, project: &str) -> Chain {
        #[cfg(target_os = "linux")]
        let adapters: Vec<Box<dyn PrintAdapter + Send>> = vec![
            Box::new(Portal::new(temp_dir.clone())),
            Box::new(Lp::new(temp_dir.clone())),
            Box::new(Viewer::new(temp_dir, project)),
        ];
        #[cfg(windows)]
        let adapters: Vec<Box<dyn PrintAdapter + Send>> =
            vec![Box::new(Windows::new()), Box::new(Viewer::new(temp_dir, project))];
        #[cfg(not(any(target_os = "linux", windows)))]
        let adapters: Vec<Box<dyn PrintAdapter + Send>> = vec![Box::new(Viewer::new(temp_dir, project))];
        Chain::new(adapters)
    }

    /// The window's Open in PDF viewer: the viewer alone.
    pub fn viewer(temp_dir: PathBuf, project: &str) -> Chain {
        Chain::new(vec![Box::new(Viewer::new(temp_dir, project))])
    }

    /// The adapters' names, in order.
    pub fn names(&self) -> Vec<&'static str> {
        self.adapters.iter().map(|a| a.name()).collect()
    }

    /// Tries each adapter in turn until one prints `job`. Once the job's cancel signal is set, no further adapter is
    /// asked: the adapter that would have been is listed with [`PrintError::Cancelled`].
    ///
    /// # Errors
    ///
    /// The adapters' failures in order when none printed (an empty chain gives an empty list); a cancel ends the list
    /// with [`PrintError::Cancelled`].
    pub fn print(&self, job: &PrintJob) -> Result<Printed, Vec<(&'static str, PrintError)>> {
        let mut failed: Vec<(&'static str, PrintError)> = Vec::new();
        for adapter in &self.adapters {
            let name = adapter.name();
            // A job cancelled while an earlier way ran asks no further way, whatever that way's
            // error, so the viewer never opens a print the person cancelled.
            if job.cancel.is_set() {
                failed.push((name, PrintError::Cancelled));
                return Err(failed);
            }
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| adapter.print(job)))
                .unwrap_or(Err(PrintError::Stopped { adapter: name }));
            match result {
                Ok(outcome) => {
                    let fallback = (!failed.is_empty()).then(|| Fallback {
                        failed: std::mem::take(&mut failed),
                        used: name,
                    });
                    return Ok(Printed {
                        adapter: name,
                        outcome,
                        fallback,
                    });
                }
                Err(PrintError::Cancelled) => {
                    failed.push((name, PrintError::Cancelled));
                    return Err(failed);
                }
                Err(e) => failed.push((name, e)),
            }
        }
        Err(failed)
    }
}

impl fmt::Debug for Chain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Chain").field("adapters", &self.names()).finish()
    }
}

/// Opens `target`, a file's path or an address (the guide's `file://` URL with its anchor), in its default
/// application: the system's one opener for both. On Windows the system's wide open call (`ShellExecuteW`), which
/// takes every character of a path, outside the code page too, and keeps an address's anchor; elsewhere `xdg-open`,
/// started and not waited on ([`Program::launch`]), so the application it opens never holds the caller. No shell.
///
/// # Errors
///
/// [`PrintError::NoProgram`] where (on Windows) no program opens a file of its kind; else the opener could not be
/// started, or (on Windows) it answered that it opened nothing, in words.
pub fn open_with_system(target: &std::ffi::OsStr) -> Result<(), PrintError> {
    #[cfg(windows)]
    {
        windows::shell_open(target).map_err(|code| match code {
            // SE_ERR_NOASSOC and SE_ERR_ASSOCINCOMPLETE: no program is set for the file's kind.
            27 | 31 => PrintError::NoProgram,
            _ => PrintError::NotOpened { code },
        })
    }
    #[cfg(not(windows))]
    {
        let (program, args) = system_opener(target);
        program.launch(&args)
    }
}

/// Off Windows, the program [`open_with_system`] starts on `target` and its arguments: `xdg-open` with the target
/// alone, no shell.
#[cfg(not(windows))]
fn system_opener(target: &std::ffi::OsStr) -> (Program, Vec<OsString>) {
    (Program::named("xdg-open"), vec![target.to_os_string()])
}

/// A program an adapter runs: its path and the arguments that come before the adapter's own.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Program {
    /// The program, a name looked up on the `PATH` or a path.
    pub path: PathBuf,
    /// Arguments before the adapter's.
    pub leading: Vec<OsString>,
}

impl Program {
    /// The program `name` with no leading argument.
    pub fn named(name: &str) -> Program {
        Program {
            path: PathBuf::from(name),
            leading: Vec::new(),
        }
    }

    /// The program's name for a message: its path as given.
    fn label(&self) -> String {
        self.path.display().to_string()
    }

    /// Runs the program with its leading arguments and `args`, no shell, no standard input; returns its standard
    /// output, or the error in words.
    fn run(&self, args: &[OsString], missing: Option<PrintError>) -> Result<String, PrintError> {
        let out = std::process::Command::new(&self.path)
            .args(&self.leading)
            .args(args)
            .stdin(std::process::Stdio::null())
            .output();
        let out = match out {
            Ok(o) => o,
            Err(e) => {
                return Err(match missing {
                    Some(m) if e.kind() == std::io::ErrorKind::NotFound => m,
                    _ => PrintError::Spawn {
                        program: self.label(),
                        cause: OsCause::from(&e),
                    },
                });
            }
        };
        if !out.status.success() {
            return Err(PrintError::Failed {
                program: self.label(),
                status: out.status.code(),
                message: bounded(&out.stderr),
            });
        }
        Ok(bounded(&out.stdout))
    }

    /// Starts the program with its leading arguments and `args`, no shell, its standard streams null, and returns at
    /// once: the caller never waits on it, nor on what it starts in turn (a browser or a viewer holds no pipe of
    /// ours). A thread of its own collects its exit, so no finished process is left behind. The error says why it did
    /// not start, in words.
    #[cfg(any(not(windows), test))]
    fn launch(&self, args: &[OsString]) -> Result<(), PrintError> {
        let mut child = std::process::Command::new(&self.path)
            .args(&self.leading)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| PrintError::Spawn {
                program: self.label(),
                cause: OsCause::from(&e),
            })?;
        let _ = std::thread::Builder::new()
            .name("ew-print-opener".to_owned())
            .spawn(move || child.wait());
        Ok(())
    }
}

/// A program's output as text: lossy UTF-8, trimmed, at most [`MAX_MESSAGE`] characters.
fn bounded(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim()
        .chars()
        .take(MAX_MESSAGE)
        .collect()
}

/// The most attempts at a fresh print-file name before giving up.
const NAME_ATTEMPTS: u32 = 64;

/// A fresh file `<stem>-<process>-<n>.pdf` in `dir` holding `bytes`: created only if nothing is at
/// that name, so no other file or link is ever written through, with mode `0o600` on Unix; removed again when the
/// write fails. A name taken already moves on to the next `n`, at most [`NAME_ATTEMPTS`] times.
fn fresh_file(dir: &Path, stem: &str, bytes: &[u8]) -> Result<PathBuf, PrintError> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let mut last = None;
    for _ in 0..NAME_ATTEMPTS {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("{stem}-{}-{n}.pdf", std::process::id()));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        match options.open(&path) {
            Ok(mut f) => {
                return f
                    .write_all(bytes)
                    .and_then(|()| f.sync_all())
                    .map(|()| path.clone())
                    .map_err(|e| {
                        let _ = std::fs::remove_file(&path);
                        PrintError::Io {
                            path,
                            cause: OsCause::from(&e),
                        }
                    });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some((path, e)),
            Err(e) => {
                return Err(PrintError::Io {
                    path,
                    cause: OsCause::from(&e),
                });
            }
        }
    }
    let (path, e) = last.unwrap_or_else(|| (dir.to_path_buf(), std::io::Error::other("no free file name")));
    Err(PrintError::Io {
        path,
        cause: OsCause::from(&e),
    })
}

#[cfg(test)]
mod tests;
