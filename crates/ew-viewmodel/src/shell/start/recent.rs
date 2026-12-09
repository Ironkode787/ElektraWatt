// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The start page's model (doc 16 §3.7): the recent projects with the day each was last opened, the ones whose folder
//! was not found, and the template new projects start from; the worker that looks for their folders; the actions of a
//! recent project's row and of the Not found line.
//!
//! The page shows only what the settings hold: nothing on it opens a project. Its first frame comes from the settings;
//! the look for the folders runs on a job ([`ShellModel::look_for_recent`]), and until it answers every row stands as
//! kept, so a drive that answers slowly holds nothing up. A project whose folder was not found leaves the list and is
//! named in the Not found line; it stays kept until it is taken out (`file.recent_forget`), so a project on a drive that
//! is not connected comes back with the drive.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ew_api::catalog::Date;
use ew_api::ew_jobs::{Job, JobEnd, JobOptions};
use serde_json::{Map, Value};

use crate::key;
use crate::shell::{Mode, Outcome, ShellModel, dir_name, failed};
use crate::strings;

/// What the start page shows ([`ShellModel::start_page`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StartPage {
    /// The recent projects whose folder was found (every one until the look answered), most recent first.
    pub recent: Vec<RecentRow>,
    /// The paths of the recent projects whose folder was not found, most recent first: the page names each by its
    /// folder's name and holds the whole path for its tooltip (never in a transcript), so two projects of one name on
    /// two drives can be told apart.
    pub missing: Vec<PathBuf>,
    /// What new projects start from.
    pub starts_from: StartsFrom,
}

impl StartPage {
    /// The names of the projects not found, most recent first: each its folder's name, as the title bar has it.
    pub fn missing_names(&self) -> Vec<String> {
        self.missing.iter().map(|p| dir_name(p)).collect()
    }

    /// The Not found line, "Not found: Cold store doors, Mixer 7 retrofit": the names joined by the list form of the
    /// reader's language (architecture §18); `None` when every folder was found.
    pub fn missing_line(&self) -> Option<String> {
        let names = names_list(self.missing_names().into_iter())?;
        Some(strings::format(key!("start-missing"), &[&names]))
    }

    /// The Not found line's tooltip: the whole path of each project not found, one per line, most recent first;
    /// `None` when every folder was found.
    pub fn missing_tip(&self) -> Option<String> {
        if self.missing.is_empty() {
            return None;
        }
        let paths: Vec<String> = self.missing.iter().map(|p| p.display().to_string()).collect();
        Some(paths.join("\n"))
    }
}

/// Project names joined by the list form of the reader's language; `None` for none.
fn names_list(names: impl Iterator<Item = String>) -> Option<String> {
    let list = ew_api::comma_joined(names.map(ew_api::Text::bare).collect())?;
    Some(strings::render(&list))
}

/// One recent project of the start page.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecentRow {
    /// Its index in the kept list, which `file.open_recent`, `file.recent_remove` and `file.recent_show` take: a project
    /// left out of the page shifts no other.
    pub index: usize,
    /// Its name: the name of its folder, as the title bar has it.
    pub name: String,
    /// The folder it lies in (for the row and its tooltip; never in a transcript).
    pub folder: String,
    /// When it was last opened.
    pub opened: LastOpened,
    /// Its whole path (for the tooltip; never in a transcript).
    pub path: String,
}

/// When a recent project was last opened in this program, as the page says it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LastOpened {
    /// Today.
    Today,
    /// Yesterday.
    Yesterday,
    /// Another day.
    Day(Date),
    /// Before the program kept the time, or with no date of today (headless).
    Unknown,
}

impl LastOpened {
    /// The day in words, "Today", "Yesterday", else the day in the program's own date form (dd-mm-yyyy, the form of a
    /// project that names none); `None` when it is not known.
    pub fn words(self) -> Option<String> {
        match self {
            LastOpened::Today => Some(strings::text(key!("start-opened-today")).to_owned()),
            LastOpened::Yesterday => Some(strings::text(key!("start-opened-yesterday")).to_owned()),
            LastOpened::Day(d) => Some(ew_api::catalog::DateFormat::DdMmYyyy.format(d)),
            LastOpened::Unknown => None,
        }
    }
}

/// What new projects start from, as the start page's card says it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StartsFrom {
    /// The template of the list at `index` (1-based, as `templates.*` take it), by its name.
    Template {
        /// Its 1-based index in the templates list.
        index: usize,
        /// Its name in the list.
        name: String,
    },
    /// The chosen template, whose folder the look did not find, by its name: New project starts empty.
    Missing {
        /// Its name in the list.
        name: String,
    },
    /// Templates in the list, none chosen.
    NoneChosen,
    /// No template in the list.
    NoneYet,
}

/// The look for the folders of the recent projects and the template for new projects: the running job, and what the
/// last answer found by path (empty until the first answer: every row is listed).
#[derive(Default)]
pub(in crate::shell) struct RecentLook {
    job: Option<Job<Vec<(String, bool)>>>,
    found: BTreeMap<String, bool>,
}

/// A day's number since 1970-01-01 of the window's date of today (`YYYY-MM-DD`).
fn day_number(today: &str) -> Option<i64> {
    let d: Date = today.parse().ok()?;
    Some(ew_api::clock::days_from_civil(
        i64::from(d.year()),
        i64::from(d.month()),
        i64::from(d.day()),
    ))
}

/// Milliseconds in a day.
const DAY_MS: u64 = 86_400_000;

impl ShellModel {
    /// The start page: the recent projects found (all until the look answered), the names of those not found, and what
    /// new projects start from. Reads the settings and the look's last answer only.
    pub fn start_page(&self) -> StartPage {
        let found = |path: &str| {
            self.areas
                .start
                .recent_look
                .found
                .get(path)
                .copied()
                .unwrap_or(true)
        };
        let today = self.today.as_deref().and_then(day_number);
        let mut recent = Vec::new();
        let mut missing = Vec::new();
        for (index, entry) in self.settings.recent.iter().enumerate() {
            let path = Path::new(&entry.path);
            if !found(&entry.path) {
                missing.push(path.to_path_buf());
                continue;
            }
            let name = dir_name(path);
            let opened = match (entry.opened_ms.map(|ms| i64::try_from(ms / DAY_MS)), today) {
                (Some(Ok(day)), Some(t)) if day == t => LastOpened::Today,
                (Some(Ok(day)), Some(t)) if day + 1 == t => LastOpened::Yesterday,
                (Some(Ok(day)), Some(_)) => {
                    let (y, m, d) = ew_api::clock::civil_from_days(day);
                    match (u16::try_from(y), u8::try_from(m), u8::try_from(d)) {
                        (Ok(y), Ok(m), Ok(d)) => {
                            Date::new(y, m, d).map_or(LastOpened::Unknown, LastOpened::Day)
                        }
                        _ => LastOpened::Unknown,
                    }
                }
                _ => LastOpened::Unknown,
            };
            recent.push(RecentRow {
                index,
                name,
                folder: path
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                opened,
                path: entry.path.clone(),
            });
        }
        let templates = &self.settings.templates;
        let chosen = (self.settings.basic_project.as_deref())
            .and_then(|dir| templates.iter().position(|t| t.dir == dir));
        let starts_from = match chosen {
            Some(i) if found(&templates[i].dir) => StartsFrom::Template {
                index: i + 1,
                name: templates[i].name.clone(),
            },
            Some(i) => StartsFrom::Missing {
                name: templates[i].name.clone(),
            },
            None if templates.is_empty() => StartsFrom::NoneYet,
            None => StartsFrom::NoneChosen,
        };
        StartPage {
            recent,
            missing,
            starts_from,
        }
    }

    /// The window's date of today (the person's local date) as the milliseconds since the epoch of its midnight UTC,
    /// so that a day stored and today compare as dates; `None` headless.
    pub(in crate::shell) fn today_ms(&self) -> Option<u64> {
        let day = self.today.as_deref().and_then(day_number)?;
        u64::try_from(day).ok()?.checked_mul(DAY_MS)
    }

    /// Looks for the folder of every recent project and of the template for new projects, on a job: the window calls
    /// it when the start page shows and when it regains the focus while the page shows. A look that runs is not
    /// started twice; headless and in a scripted window the look is awaited at once, as a script waits for a job.
    pub fn look_for_recent(&mut self) {
        if self.areas.start.recent_look.job.is_some() {
            return;
        }
        let mut paths: Vec<String> = self.settings.recent.iter().map(|r| r.path.clone()).collect();
        paths.extend(self.settings.basic_project.clone());
        let options = JobOptions {
            name: "recent".to_owned(),
            waker: self.jobs.waker.clone(),
            gate: self.jobs.hooks.gate(),
        };
        let body = move |_: &ew_api::ew_jobs::JobCtl| {
            Ok(paths
                .into_iter()
                .map(|p| {
                    let there = Path::new(&p).is_dir();
                    (p, there)
                })
                .collect())
        };
        // A job that cannot start leaves every row listed.
        let Ok(job) = Job::spawn(options, body) else {
            return;
        };
        if self.mode == Mode::Headless || !self.is_person() {
            self.take_look(job.wait());
        } else {
            self.areas.start.recent_look.job = Some(job);
        }
    }

    /// Takes the answer of a look that ended (the window every frame, through `poll_jobs`).
    pub(in crate::shell) fn poll_recent_look(&mut self) {
        let ended = self.areas.start.recent_look.job.as_mut().and_then(Job::try_end);
        if let Some(end) = ended {
            self.areas.start.recent_look.job = None;
            self.take_look(end);
        }
    }

    /// Waits for a running look and takes its answer (a script's settle, the end of a headless run).
    pub(in crate::shell) fn wait_recent_look(&mut self) {
        if let Some(job) = self.areas.start.recent_look.job.take() {
            self.take_look(job.wait());
        }
    }

    /// What a look found replaces the last answer; a look that did not end keeps it.
    fn take_look(&mut self, end: JobEnd<Vec<(String, bool)>>) {
        if let JobEnd::Done(found) = end {
            self.areas.start.recent_look.found = found.into_iter().collect();
        }
    }

    /// The recent project of the `index` parameter (0-based in the kept list): its index and path.
    fn recent_param(&self, p: &Map<String, Value>) -> Result<(usize, String), Outcome> {
        let Some(index) = p.get("index").and_then(Value::as_u64) else {
            return Err(failed(key!("error-missing-param"), &["index"]));
        };
        usize::try_from(index)
            .ok()
            .and_then(|i| Some((i, self.settings.recent.get(i)?.path.clone())))
            .ok_or_else(|| failed(key!("error-bad-param"), &["index"]))
    }

    /// `file.recent_remove {index}`: takes the recent project out of the list; its folder stays on the disk, and a toast
    /// says so.
    pub(crate) fn act_recent_remove(&mut self, p: &Map<String, Value>) -> Outcome {
        let (_, path) = or_return!(self.recent_param(p));
        self.settings.remove_recent(&path);
        self.save_settings();
        self.notify(
            strings::format(key!("start-recent-removed"), &[&dir_name(Path::new(&path))]),
            false,
        );
        Outcome::Done
    }

    /// `file.recent_show {index}`: the folder the recent project lies in, in the system's file manager.
    pub(crate) fn act_recent_show(&mut self, p: &Map<String, Value>) -> Outcome {
        let (_, path) = or_return!(self.recent_param(p));
        let folder = Path::new(&path)
            .parent()
            .map_or_else(|| PathBuf::from(&path), Path::to_path_buf);
        self.open_with_system(folder)
    }

    /// `file.recent_forget`: takes the recent projects whose folder the last look did not find out of the list, and
    /// only those.
    pub(crate) fn act_recent_forget(&mut self) -> Outcome {
        let gone: Vec<String> = (self.settings.recent.iter())
            .filter(|r| self.areas.start.recent_look.found.get(&r.path) == Some(&false))
            .map(|r| r.path.clone())
            .collect();
        if gone.is_empty() {
            return Outcome::refused(key!("reason-no-missing-recent"));
        }
        for path in &gone {
            self.settings.remove_recent(path);
        }
        self.save_settings();
        // The toast names them and says what brings one back, as a row's Remove from the list does.
        if let Some(names) = names_list(gone.iter().map(|p| dir_name(Path::new(p)))) {
            self.notify(strings::format(key!("start-recent-forgotten"), &[&names]), false);
        }
        Outcome::Done
    }

    /// Whether a recent project's folder was not found by the last look (`file.recent_forget` is enabled).
    pub(crate) fn has_missing_recent(&self) -> bool {
        (self.settings.recent.iter()).any(|r| self.areas.start.recent_look.found.get(&r.path) == Some(&false))
    }
}
