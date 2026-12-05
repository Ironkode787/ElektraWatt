// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `ew print`: the pages to a printer or a spool file.

use clap::{Args, ValueEnum};
use ew_api::output::print::Paper;

use super::*;

impl Leaf for PrintCli {
    const EXITS: &'static [Exit] = &[
        exit(0, "printed, opened in the viewer or written"),
        exit(
            2,
            "usage, open, I/O and writer errors, an unknown folio or section, a refusal of the adapter",
        ),
    ];
    const RESULT: Option<&'static str> = Some(results::PrintResult::SCHEMA);

    fn check(&self) -> Result<(), clap::Error> {
        self.selection()?;
        self.adapter().map(drop)
    }
}

/// `ew print`: the print set of the selection, written to `--out` or handed to the adapter.
pub(super) fn run_print(a: &PrintCli, io: &mut Io<'_>) -> i32 {
    use ew_api::output::print::{Fit, PrintOptions};
    let (pages, via) = match a.selection().and_then(|pages| Ok((pages, a.adapter()?))) {
        Ok(line) => line,
        Err(e) => return usage(&e, io),
    };
    let paper = a.paper.unwrap_or_default();
    let Some(dir) = reader_dir(a.project.as_ref(), io) else {
        return 2;
    };
    let date = match source_date(io.env) {
        Ok(d) => d,
        Err(e) => {
            io.error(e);
            return 2;
        }
    };
    let (session, _) = match open_reader(&dir, "print", io) {
        Ok(r) => r,
        Err(e) => {
            io.error(format_args!("{}: {e}", dir.display()));
            return 2;
        }
    };
    let options = PrintOptions {
        pages,
        paper,
        fit: if a.fit { Fit::ToPaper } else { Fit::Actual },
        monochrome: a.mono,
        date,
        parallelism: Parallelism::threads(
            std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get),
        ),
    };
    let set = match session.print_set(&options) {
        Ok(s) => s,
        Err(e) => {
            io.error(e);
            return 2;
        }
    };
    let folios: Vec<String> = set.pages.iter().map(|p| p.label.clone()).collect();
    let scale = (0..set.pages.len()).map(|i| set.percent(i)).min().unwrap_or(100);
    let notices: Vec<String> = set.notices.iter().map(ToString::to_string).collect();
    for n in &notices {
        io.notice(n);
    }
    let result = |adapter: &str, out: Option<String>| results::PrintResult {
        schema: results::PrintResult::SCHEMA.to_owned(),
        adapter: adapter.to_owned(),
        printer: a.printer.clone().unwrap_or_default(),
        pages: folios.clone(),
        paper: paper.name().to_owned(),
        scale,
        notices: notices.clone(),
        out,
    };
    if let Some(out) = &a.out {
        if let Err(e) = write_atomically(out, &set.pdf) {
            io.error(format_args!("{}: {e}", out.display()));
            return 2;
        }
        if a.json {
            out!(
                io,
                "{}",
                results::to_text(&result("file", Some(out.display().to_string())))
            );
        }
        return 0;
    }
    // The job's title and the viewer's file stem: the project directory's name without its extension.
    let title = dir
        .file_stem()
        .map_or_else(|| "project".to_owned(), |n| n.to_string_lossy().into_owned());
    let job = ew_print::PrintJob {
        title: title.clone(),
        pdf: set.pdf,
        pages: set.pages,
        fonts: ew_api::output::font_files(set.report.fonts.iter().copied()),
        printer: a.printer.clone(),
        monochrome: a.mono,
        cancel: ew_print::PrintCancel::default(),
    };
    let adapter: Box<dyn ew_print::PrintAdapter> = match via {
        PrintVia::Lp => Box::new(ew_print::Lp::new(std::env::temp_dir())),
        PrintVia::Viewer => Box::new(ew_print::Viewer::new(std::env::temp_dir(), &title)),
        // Ctrl+C aborts the document at the next band instead of ending the process mid-job.
        #[cfg(windows)]
        PrintVia::Windows => {
            ew_print::ctrl_c_cancels(&job.cancel);
            Box::new(ew_print::Windows::new())
        }
    };
    let outcome = match adapter.print(&job) {
        Ok(o) => o,
        Err(e) => {
            io.error(e);
            return 2;
        }
    };
    let file = match &outcome {
        ew_print::PrintOutcome::Opened { file } => Some(file.display().to_string()),
        ew_print::PrintOutcome::Spooled { .. } => None,
    };
    if a.json {
        out!(io, "{}", results::to_text(&result(adapter.name(), file)));
    } else {
        match &outcome {
            ew_print::PrintOutcome::Spooled { printer, message } => {
                outln!(
                    io,
                    "{}",
                    spooled_line(folios.len(), printer.as_deref(), adapter.name())
                );
                if !message.is_empty() {
                    outln!(io, "{message}");
                }
            }
            ew_print::PrintOutcome::Opened { file } => outln!(
                io,
                "{} pages opened in the PDF viewer from {}; print them from there",
                folios.len(),
                file.display()
            ),
        }
    }
    0
}

/// What `ew print` says when a spooler took `pages` pages: the printer (`None`: the default one) and the way, `lp` or
/// the Windows print spooler (`--via windows`).
pub(super) fn spooled_line(pages: usize, printer: Option<&str>, adapter: &str) -> String {
    let to = printer.map_or_else(|| "the default printer".to_owned(), |p| format!("printer {p}"));
    let through = if adapter == "lp" {
        "`lp`"
    } else {
        "the Windows print spooler"
    };
    format!("{pages} pages sent to {to} through {through}")
}

/// `ew print`.
#[derive(Args, Clone, PartialEq, Eq, Debug)]
pub(crate) struct PrintCli {
    /// The project directory: the positional one or `--project`.
    #[command(flatten)]
    pub project: ProjectArg,
    /// The folio labels and ranges, in page order (`101-106,901`; default: every page).
    #[arg(long, value_name = "folios", allow_hyphen_values = true, overrides_with = "pages", value_parser = pages)]
    pub(super) pages: Option<PageSelection>,
    /// The section numbers, each section's pages with its divider (`1,2`; instead of `--pages`).
    #[arg(long, value_name = "numbers", allow_hyphen_values = true, overrides_with = "sections", value_parser = sections)]
    pub(super) sections: Option<PageSelection>,
    /// The paper (sheet, A5, A4, A3, A2, A1, A0, Letter, Legal, Tabloid; default: each page's sheet).
    #[arg(long, value_name = "size", allow_hyphen_values = true, overrides_with = "paper", value_parser = paper)]
    pub(super) paper: Option<Paper>,
    /// Scale each page to the whole paper, up or down, and stamp a scaled page.
    #[arg(long, overrides_with = "fit")]
    pub(super) fit: bool,
    /// Print in black and grey.
    #[arg(long, overrides_with = "mono")]
    pub(super) mono: bool,
    /// The printer (with `--via lp` or `--via windows`; default: `lp`'s default printer, or the one chosen in the
    /// Windows print dialog).
    #[arg(
        long,
        value_name = "name",
        allow_hyphen_values = true,
        overrides_with = "printer",
        conflicts_with = "out"
    )]
    pub(super) printer: Option<String>,
    /// How the set reaches the printer (default: `lp` on Linux, `windows` on Windows, else `viewer`).
    #[arg(
        long,
        value_name = "adapter",
        allow_hyphen_values = true,
        overrides_with = "via",
        conflicts_with = "out"
    )]
    pub(super) via: Option<ViaArg>,
    /// Write the print set to this PDF file instead of printing it.
    #[arg(long, value_name = "file", allow_hyphen_values = true, overrides_with = "out")]
    pub(super) out: Option<PathBuf>,
    /// Print the result as JSON.
    #[arg(long, overrides_with = "json")]
    pub(super) json: bool,
}

impl PrintCli {
    /// The page selection: `--pages` or `--sections`, not both; neither is every page.
    pub(super) fn selection(&self) -> Result<PageSelection, clap::Error> {
        selection(&["print"], self.pages.clone(), self.sections.clone())
    }

    /// The adapter, its platform default resolved: `windows` prints on Windows only, and the viewer takes no
    /// `--printer`.
    pub(super) fn adapter(&self) -> Result<PrintVia, clap::Error> {
        let via = match self.via {
            Some(ViaArg::Lp) => PrintVia::Lp,
            Some(ViaArg::Viewer) => PrintVia::Viewer,
            #[cfg(windows)]
            Some(ViaArg::Windows) | None => PrintVia::Windows,
            #[cfg(not(windows))]
            Some(ViaArg::Windows) => {
                return Err(usage_error(&["print"], "`--via windows` prints on Windows only"));
            }
            #[cfg(not(windows))]
            None if cfg!(target_os = "linux") => PrintVia::Lp,
            #[cfg(not(windows))]
            None => PrintVia::Viewer,
        };
        if via == PrintVia::Viewer && self.printer.is_some() {
            return Err(usage_error(&["print"], ew_print::PrintError::PrinterWithViewer));
        }
        Ok(via)
    }
}

/// The adapter of `ew print --via`.
#[derive(ValueEnum, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ViaArg {
    /// The CUPS command `lp`.
    Lp,
    /// The default PDF application.
    Viewer,
    /// The Windows print dialog, or the printer `--printer` names (Windows only).
    Windows,
}
