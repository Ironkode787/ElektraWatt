// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The reader (doc 07 §5.15): a document of a part read in the program, beside its sheet in Parts and over the window
//! elsewhere. Its pages are measured and drawn in jobs, one at a time, so the window never waits for a page; at most
//! [`KEPT`] drawn pages are kept. A file or a page that cannot be drawn says so and nothing else.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ew_api::ew_jobs::{Job, JobCtl, JobEnd, JobOptions, Waker};
use ew_api::{AssetFormat, PagePixels};
use serde_json::{Map, Value};

use super::State;
use crate::key;
use crate::shell::whole::Area;
use crate::shell::{Mode, Outcome, Screen, failed, string_param};

/// The most drawn pages kept.
pub const KEPT: usize = 8;
/// The zoom steps of − and +, in per cent of the size on paper.
const STEPS: [u16; 15] = [
    25, 33, 50, 67, 75, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400,
];

/// The openings so far. The window knows a new one by its number ([`Reader::opening`]) and keeps what it remembers of a
/// document under it, so no number comes twice, closed in between or not.
static OPENINGS: AtomicU64 = AtomicU64::new(0);

/// How large the pages show.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Zoom {
    /// As wide as the reader, at most 1200 points.
    #[default]
    Width,
    /// A whole page in the reader.
    Page,
    /// Per cent of the page's size on paper.
    Percent(u16),
}

/// The pages of the document.
#[derive(Clone, PartialEq, Debug)]
pub enum Pages {
    /// Being measured.
    Reading,
    /// Their sizes in points.
    Read(Arc<[(f32, f32)]>),
    /// The file cannot be read.
    Unreadable,
}

/// A page drawn `width` pixels wide; no pixels where it cannot be shown.
#[derive(Clone, PartialEq, Debug)]
pub struct Drawn {
    /// The page (0-based).
    pub page: usize,
    /// The width it was asked at.
    pub width: u32,
    /// Its pixels.
    pub pixels: Option<Arc<PagePixels>>,
}

/// What a job of the reader does.
#[derive(Clone, Copy)]
enum Task {
    Measure,
    Draw(usize, u32),
}

enum Done {
    Measured(Option<Vec<(f32, f32)>>),
    Drawn(Option<PagePixels>),
}

/// What stood under a document as it was opened. What comes to stand over the window later closes the document, which
/// would hide it.
#[derive(Clone, Copy)]
struct Beneath {
    screen: Screen,
    /// The number of the dialog.
    dialog: Option<u64>,
    /// The device browser.
    picker: bool,
    /// The command search.
    palette: bool,
    /// The symbol editor inside Parts.
    symbol_editor: bool,
    /// An open part sheet inside Parts.
    sheet: bool,
}

impl Beneath {
    /// Whether `now` shows something this one did not, or leaves the sheet or drawing tab it stood beside.
    fn hidden(self, now: Beneath) -> bool {
        now.screen != self.screen
            || (now.dialog.is_some() && now.dialog != self.dialog)
            || (now.picker && !self.picker)
            || (now.palette && !self.palette)
            || now.symbol_editor != self.symbol_editor
            || (self.sheet && !now.sheet)
    }
}

/// The open document.
pub struct Reader {
    /// Its title.
    pub title: String,
    /// Its kind, as the file spells it.
    pub kind: String,
    /// Its format.
    pub format: AssetFormat,
    bytes: Arc<[u8]>,
    /// Its pages.
    pub pages: Pages,
    /// How large they show.
    pub zoom: Zoom,
    /// The page at the top of what is shown (0-based).
    pub page: usize,
    /// The per cent the window shows them at, which − and + step from.
    pub percent: u16,
    /// The largest per cent the page on top can be drawn at, where + stops.
    pub most: u16,
    /// The smallest per cent, where − stops: the first step, or less where a whole page needs less.
    pub least: u16,
    /// The window's largest texture, which no page's picture may be larger than.
    max_side: usize,
    /// The number of the last ask to scroll to a page, and the page.
    pub jump: (u64, usize),
    /// Tells one opening from another.
    pub opening: u64,
    beneath: Beneath,
    drawn: Vec<Drawn>,
    wanted: Vec<(usize, u32)>,
    job: Option<(Task, Job<Done>)>,
}

impl Reader {
    /// The drawn page `page` at `width`, else the same page at another width.
    pub fn drawn(&self, page: usize, width: u32) -> Option<&Drawn> {
        (self.drawn.iter())
            .find(|d| d.page == page && d.width == width)
            .or_else(|| self.drawn.iter().find(|d| d.page == page))
    }

    /// The number of pages, once measured.
    pub fn count(&self) -> Option<usize> {
        match &self.pages {
            Pages::Read(sizes) => Some(sizes.len()),
            _ => None,
        }
    }

    /// The reader as the describe text says it.
    pub(crate) fn describe(&self) -> String {
        let pages = match &self.pages {
            Pages::Reading => String::new(),
            Pages::Read(sizes) => format!(" page {} of {}", self.page + 1, sizes.len()),
            Pages::Unreadable => format!(" \"{}\"", crate::strings::text(key!("reader-page-unreadable"))),
        };
        format!("reader \"{}\"{pages}", crate::describe::user(&self.title))
    }

    fn next(&self) -> Option<Task> {
        match &self.pages {
            Pages::Reading => Some(Task::Measure),
            Pages::Unreadable => None,
            Pages::Read(_) => (self.wanted.iter().take(KEPT))
                .find(|(page, width)| !self.drawn.iter().any(|d| d.page == *page && d.width == *width))
                .map(|&(page, width)| Task::Draw(page, width)),
        }
    }

    fn take(&mut self, task: Task, end: JobEnd<Done>) {
        match (task, end) {
            (Task::Measure, JobEnd::Done(Done::Measured(Some(sizes)))) => {
                self.pages = Pages::Read(sizes.into());
            }
            (Task::Measure, _) => self.pages = Pages::Unreadable,
            (Task::Draw(page, width), end) => {
                let pixels = match end {
                    JobEnd::Done(Done::Drawn(pixels)) => pixels.map(Arc::new),
                    _ => None,
                };
                self.drawn.retain(|d| d.page != page);
                self.keep(Drawn { page, width, pixels });
            }
        }
    }

    /// Keeps `page`, letting the ones no longer wanted go first.
    fn keep(&mut self, page: Drawn) {
        while self.drawn.len() >= KEPT {
            let gone = (self.drawn.iter())
                .position(|d| !self.wanted.iter().any(|&(p, _)| p == d.page))
                .unwrap_or(0);
            self.drawn.remove(gone);
        }
        self.drawn.push(page);
    }

    /// Starts the next job the reader needs; with `now` it runs them all before it returns.
    fn drive(&mut self, waker: Option<&Waker>, now: bool) {
        while self.job.is_none() {
            let Some(task) = self.next() else {
                return;
            };
            let options = JobOptions {
                name: "document-page".to_owned(),
                waker: waker.cloned(),
                gate: None,
            };
            let (bytes, format, max_side) = (self.bytes.clone(), self.format, self.max_side);
            let body = move |_: &JobCtl| {
                Ok(match task {
                    Task::Measure => Done::Measured(ew_api::document_pages(format, &bytes)),
                    Task::Draw(page, width) => {
                        Done::Drawn(ew_api::document_page(format, &bytes, page, width, max_side))
                    }
                })
            };
            match Job::spawn(options, body) {
                Ok(job) if now => {
                    let end = job.wait();
                    self.take(task, end);
                }
                Ok(job) => self.job = Some((task, job)),
                Err(_) => self.take(task, JobEnd::Panicked),
            }
        }
    }

    /// Takes the end of the running job if it has one (`wait`: waits for it).
    fn collect(&mut self, wait: bool) {
        let Some((task, mut job)) = self.job.take() else {
            return;
        };
        if wait {
            let end = job.wait();
            self.take(task, end);
        } else if let Some(end) = job.try_end() {
            self.take(task, end);
        } else {
            self.job = Some((task, job));
        }
    }
}

/// What the window shows of the reader, told after it is painted.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Seen {
    /// The page at the top (0-based).
    pub page: usize,
    /// The per cent of the size on paper the pages show at.
    pub percent: u16,
    /// The largest per cent the page on top can be drawn at.
    pub most: u16,
    /// The per cent at which the page on top is whole in the reader.
    pub whole: u16,
    /// The window's largest texture, in pixels a side.
    pub max_side: usize,
    /// The pages on screen, and the width in pixels each is to be drawn at, in the order they are needed.
    pub wanted: Vec<(usize, u32)>,
}

impl Area<State> {
    /// The open document.
    pub fn reader(&self) -> Option<&Reader> {
        self.state().reader.as_deref()
    }

    /// Whether the open document covers the window: opened outside Parts, or over its drawing; else it stands beside
    /// the sheet.
    pub fn reader_over_window(&self) -> bool {
        self.reader().is_some() && (self.screen() != Screen::Parts || self.symbol_editor().is_some())
    }

    /// Opens a document in the reader, in place of one already open.
    pub(super) fn open_reader(&mut self, title: String, kind: String, format: AssetFormat, bytes: Arc<[u8]>) {
        // From 1: the view starts at 0, which is no opening.
        let opening = OPENINGS.fetch_add(1, Ordering::Relaxed) + 1;
        let beneath = self.beneath();
        self.state_mut().reader = Some(Box::new(Reader {
            title,
            kind,
            format,
            bytes,
            pages: Pages::Reading,
            zoom: Zoom::Width,
            page: 0,
            percent: 100,
            most: STEPS[STEPS.len() - 1],
            least: STEPS[0],
            // Told by the window before the first page is drawn.
            max_side: 0,
            jump: (0, 0),
            opening,
            beneath,
            drawn: Vec::new(),
            wanted: Vec::new(),
            job: None,
        }));
        self.run_reader(false);
    }

    /// The reader's jobs carried on: a finished one taken, the next started. A headless or scripted run waits for them.
    pub(in crate::shell) fn run_reader(&mut self, wait: bool) {
        // A job that ended may have opened its dialog.
        self.sync_reader();
        let now = wait || self.mode == Mode::Headless || !self.is_person();
        let waker = self.jobs.waker.clone();
        let Some(reader) = self.state_mut().reader.as_deref_mut() else {
            return;
        };
        reader.collect(now);
        reader.drive(waker.as_ref(), now);
    }

    fn beneath(&self) -> Beneath {
        Beneath {
            screen: self.screen(),
            dialog: self.dialog().map(|_| self.dialog_generation()),
            picker: self.picker().is_some(),
            palette: self.palette().is_some(),
            symbol_editor: self.symbol_editor().is_some(),
            sheet: self.parts_place().is_some_and(|p| p.sheet.is_some()),
        }
    }

    /// The reader closed once the screen it was opened on is left, or something new opens over the window.
    pub(in crate::shell) fn sync_reader(&mut self) {
        let now = self.beneath();
        if self.reader().is_some_and(|r| r.beneath.hidden(now)) {
            self.state_mut().reader = None;
        }
    }

    /// What the window shows: the page, the zoom and the pages it needs drawn.
    pub fn reader_seen(&mut self, seen: Seen) {
        let Some(reader) = self.state_mut().reader.as_deref_mut() else {
            return;
        };
        reader.page = seen.page;
        reader.percent = seen.percent;
        reader.most = seen.most.min(STEPS[STEPS.len() - 1]);
        reader.least = seen.whole.min(STEPS[0]);
        reader.max_side = seen.max_side;
        reader.wanted = seen.wanted;
        self.run_reader(false);
    }

    /// `document.close`.
    pub(crate) fn act_document_close(&mut self) -> Outcome {
        self.state_mut().reader = None;
        Outcome::Done
    }

    /// `document.page {page?, to?}`: scrolls to page `page` (from 1), or to the next or the previous one.
    pub(crate) fn act_document_page(&mut self, p: &Map<String, Value>) -> Outcome {
        let page = match crate::shell::bulk::uint_param(p, "page") {
            Ok(page) => page,
            Err(e) => return e,
        };
        let to = match string_param(p, "to") {
            Ok(to) => to,
            Err(e) => return e,
        };
        let Some(reader) = self.state_mut().reader.as_deref_mut() else {
            return Outcome::refused(key!("reason-no-document"));
        };
        let last = reader.count().map_or(0, |n| n.saturating_sub(1));
        let target = match (page, to) {
            (Some(n), None) if n >= 1 => usize::try_from(n - 1).unwrap_or(last),
            (None, Some("next")) => reader.page.saturating_add(1),
            (None, Some("previous")) => reader.page.saturating_sub(1),
            _ => return failed(key!("error-bad-param"), &["page"]),
        }
        .min(last);
        reader.page = target;
        reader.jump = (reader.jump.0 + 1, target);
        Outcome::Done
    }

    /// `document.zoom {percent?, to?}`: the pages at `percent` of their size on paper, a step larger (`in`) or smaller
    /// (`out`), as wide as the reader (`width`) or a whole page (`page`). No smaller than the first step, or than a whole
    /// page where that is less.
    pub(crate) fn act_document_zoom(&mut self, p: &Map<String, Value>) -> Outcome {
        let percent = match crate::shell::bulk::uint_param(p, "percent") {
            Ok(percent) => percent,
            Err(e) => return e,
        };
        let to = match string_param(p, "to") {
            Ok(to) => to,
            Err(e) => return e,
        };
        let Some(reader) = self.state_mut().reader.as_deref_mut() else {
            return Outcome::refused(key!("reason-no-document"));
        };
        let (least, last) = (reader.least, STEPS[STEPS.len() - 1]);
        reader.zoom = match (percent, to) {
            (Some(0), None) => return failed(key!("error-bad-param"), &["percent"]),
            (Some(n), None) => Zoom::Percent(u16::try_from(n).unwrap_or(last).clamp(least, last)),
            (None, Some("width")) => Zoom::Width,
            (None, Some("page")) => Zoom::Page,
            (None, Some("in")) => {
                if reader.percent >= reader.most {
                    return Outcome::Done;
                }
                Zoom::Percent(STEPS.into_iter().find(|s| *s > reader.percent).unwrap_or(last))
            }
            (None, Some("out")) => {
                if reader.percent <= least {
                    return Outcome::Done;
                }
                let step = STEPS.into_iter().rev().find(|s| *s < reader.percent);
                Zoom::Percent(step.map_or(least, |s| s.max(least)))
            }
            _ => return failed(key!("error-bad-param"), &["to"]),
        };
        if let Zoom::Percent(n) = reader.zoom {
            // No further than the page on top can be drawn.
            reader.percent = n.min(reader.most);
            reader.zoom = Zoom::Percent(reader.percent);
        }
        Outcome::Done
    }

    /// `document.external`: the open document in the system's program, as a read-only copy.
    pub(crate) fn act_document_external(&mut self) -> Outcome {
        let Some(reader) = self.reader() else {
            return Outcome::refused(key!("reason-no-document"));
        };
        let Some(session) = self.parts_session() else {
            return Outcome::refused(key!("reason-no-document"));
        };
        match session.document_copy(&reader.title, reader.format, &reader.bytes) {
            Ok(copy) => self.open_with_system(copy),
            Err(e) => failed(key!("error-document-copy"), &[&e.to_string()]),
        }
    }
}
