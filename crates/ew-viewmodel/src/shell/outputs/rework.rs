// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Output ▸ Workshop ▸ Rework list… (doc 13 §3.5, §12): what the fitter changes in a built cabinet since a release.
//! The dialog compares the project as it is with a released revision whose archive is found (newest first) or with an
//! archive file a person chooses, counts the work in one line, lists the rows and exports them as XLSX or CSV. Without a
//! release it says how to get one. Nothing is committed: the list reads a file outside the project.

use std::path::PathBuf;

use ew_api::{ReworkAction, ReworkBase, ReworkError, ReworkRelease};
use serde_json::{Map, Value};

use super::State;
use super::dialogs::OutputsDialog;
use crate::key;
use crate::shell::jobs::said_replaced;
use crate::shell::whole::Area;
use crate::shell::{Dialog, Outcome, Prompt, failed, string_param};
use crate::strings;

/// The Rework list… dialog.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReworkDialog {
    /// The releases whose archive is found, newest first, each with its words ("V1.0, released 20-11-2026").
    pub releases: Vec<(ReworkRelease, String)>,
    /// What the list compares with.
    pub against: Against,
    /// The list, or why there is none, in words.
    pub list: Result<ReworkList, String>,
}

/// What a rework list compares with.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Against {
    /// Nothing: the project has no release whose archive is found.
    Nothing,
    /// The release at this index of [`ReworkDialog::releases`].
    Release(usize),
    /// An archive file.
    File(PathBuf),
}

/// A rework list as the dialog shows it, in the window's language: what each row is about ([`SHOWN`]) and what changes,
/// the Change column taking the rest of the dialog's width, and why under it; the ends' treatments, parts, strip lengths
/// and markers are the export's, and the change names those that change.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReworkList {
    /// The work at a glance: each step in the order a fitter does it with what it counts ("2. Pull, take out and
    /// exchange", "3 wires to pull · 1 hole to close"), one without work too; empty without rows.
    pub work: Vec<(String, String)>,
    /// The column headings, Change last.
    pub header: Vec<String>,
    /// The rows.
    pub rows: Vec<ReworkRow>,
    /// That the list has no work; empty for a list with rows.
    pub nothing: String,
    /// What the list does not compare, and what it leaves out because it is no work: read on a list without rows too.
    pub not_listed: String,
}

/// One row of the Rework list… dialog.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReworkRow {
    /// Its cells under [`ReworkList::header`], the change last; a heading's words alone.
    pub cells: Vec<String>,
    /// Why the row is there where nobody changed its wire by name; empty for every other row.
    pub because: String,
    /// Whether it is a heading: a step of the work with its count ("1. Drill and mount (1)").
    pub heading: bool,
}

/// The columns of the rework list the dialog shows, by key, in their order: the action and the wire, then the change.
const SHOWN: [&str; 10] = [
    "action",
    "no",
    "from",
    "from_cp",
    "to",
    "to_cp",
    "colour",
    "cross_section",
    "length",
    "change",
];

/// The dialog's rows of `rework` in the window's language ([`ReworkList`]).
fn dialog_rows(session: &ew_api::Session, rework: &ew_api::Rework) -> (Vec<String>, Vec<ReworkRow>) {
    let (header, rows) = session.rework_texts(rework, Some(strings::locale()));
    let at = |key: &str| rework.set.columns.iter().position(|c| c.key == key);
    let shown: Vec<usize> = SHOWN.iter().filter_map(|k| at(k)).collect();
    let because = at("reason");
    let pick = |cells: &[String]| {
        shown
            .iter()
            .map(|i| cells.get(*i).cloned().unwrap_or_default())
            .collect()
    };
    let rows = rows
        .iter()
        .enumerate()
        // The order of work, the first row, is what [`ReworkList::work`] says; what the list does not compare stands under
        // the rows, with or without them ([`ReworkList::not_listed`]).
        .filter(|(i, _)| *i > 0 && !rework.is_not_listed(*i))
        .map(|(i, r)| {
            if rework.is_heading(i) {
                ReworkRow {
                    cells: r.first().cloned().into_iter().collect(),
                    because: String::new(),
                    heading: true,
                }
            } else {
                ReworkRow {
                    cells: pick(r),
                    because: because.and_then(|i| r.get(i)).cloned().unwrap_or_default(),
                    heading: false,
                }
            }
        })
        .collect();
    (pick(&header), rows)
}

impl ReworkDialog {
    /// What the list compares with, for the session; `None` for nothing.
    fn base(&self) -> Option<ReworkBase> {
        match &self.against {
            Against::Nothing => None,
            Against::Release(i) => self
                .releases
                .get(*i)
                .map(|(r, _)| ReworkBase::Release(r.revision)),
            Against::File(path) => Some(ReworkBase::File(path.clone())),
        }
    }
}

/// The work of one action counted, in the window's language ("3 wires to pull").
fn counted(action: ReworkAction, n: usize) -> String {
    use ReworkAction as A;
    let key = match action {
        A::MakeHoles => crate::count_key!("rework-count-make-holes"),
        A::Mount => crate::count_key!("rework-count-mount"),
        A::MoveCarrier => crate::count_key!("rework-count-move"),
        A::Slide => crate::count_key!("rework-count-slide"),
        A::TakeOut => crate::count_key!("rework-count-take-out"),
        A::ReplaceCarrier => crate::count_key!("rework-count-replace-carrier"),
        A::CloseHole => crate::count_key!("rework-count-close-hole"),
        A::CheckSetting => crate::count_key!("rework-count-check-setting"),
        A::Reconnect => crate::count_key!("rework-count-reconnect"),
        A::RemoveDevice => crate::count_key!("rework-count-remove-device"),
        A::RemoveTerminal => crate::count_key!("rework-count-remove-terminal"),
        A::RemoveCable => crate::count_key!("rework-count-remove-cable"),
        A::ReplaceDevice => crate::count_key!("rework-count-replace-device"),
        A::ReplaceTerminal => crate::count_key!("rework-count-replace-terminal"),
        A::ReplaceCable => crate::count_key!("rework-count-replace-cable"),
        A::MoveDevice => crate::count_key!("rework-count-move-device"),
        A::MoveTerminal => crate::count_key!("rework-count-move-terminal"),
        A::ChangeParts => crate::count_key!("rework-count-change-parts"),
        A::Unplug => crate::count_key!("rework-count-unplug"),
        A::Pull => crate::count_key!("rework-count-pull"),
        A::PullBus => crate::count_key!("rework-count-pull-bus"),
        A::PullTube => crate::count_key!("rework-count-pull-tube"),
        A::ChangeCore => crate::count_key!("rework-count-change-core"),
        A::Replace => crate::count_key!("rework-count-replace"),
        A::ReplaceTube => crate::count_key!("rework-count-replace-tube"),
        A::MoveEnd => crate::count_key!("rework-count-move-end"),
        A::MovePlug => crate::count_key!("rework-count-move-plug"),
        A::RemakeEnd => crate::count_key!("rework-count-remake-end"),
        A::CheckLength => crate::count_key!("rework-count-check-length"),
        A::Remark => crate::count_key!("rework-count-remark"),
        A::Relabel => crate::count_key!("rework-count-relabel"),
        A::MountDevice => crate::count_key!("rework-count-mount-device"),
        A::AddTerminal => crate::count_key!("rework-count-add-terminal"),
        A::AddCable => crate::count_key!("rework-count-add-cable"),
        A::Add => crate::count_key!("rework-count-add"),
        A::AddBus => crate::count_key!("rework-count-add-bus"),
        A::AddTube => crate::count_key!("rework-count-add-tube"),
        A::PlugIn => crate::count_key!("rework-count-plug-in"),
    };
    strings::format_count(key, n)
}

/// Why a rework list could not be made, in the window's language ([`ew_api::output::rework_refusal`]).
pub(in crate::shell) fn reason(e: &ReworkError) -> String {
    strings::render(&ew_api::output::rework_refusal(e))
}

impl Area<State> {
    /// `rework.show {revision?}` (Output ▸ Workshop ▸ Rework list…): opens the dialog comparing with the release
    /// labelled `revision`, else the newest release whose archive is found; the open dialog changes what it compares
    /// with. Without such a release the dialog says how to get one.
    pub(crate) fn act_rework_show(&mut self, p: &Map<String, Value>) -> Outcome {
        let label = match string_param(p, "revision") {
            Err(e) => return e,
            Ok(l) => l.map(str::to_owned),
        };
        let releases = self.rework_releases();
        let against = match &label {
            Some(l) => match releases.iter().position(|(r, _)| r.label == *l) {
                Some(i) => Against::Release(i),
                None => return failed(key!("error-rework-release"), &[l]),
            },
            None if releases.is_empty() => Against::Nothing,
            None => Against::Release(0),
        };
        self.show_rework(releases, against)
    }

    /// `rework.archive {path?}` (the dialog's Archive file…): compares with the archive file `path`; without one the
    /// window asks for it.
    pub(crate) fn act_rework_archive(&mut self, p: &Map<String, Value>) -> Outcome {
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => PathBuf::from(path),
            Ok(None) => return self.need_path("rework.archive", Prompt::OpenArchive, "path", p),
        };
        let releases = self.rework_releases();
        self.show_rework(releases, Against::File(path))
    }

    /// `rework.export {path?}` (the dialog's Export…): writes the list on show to `path`, CSV for a `.csv` name, else
    /// XLSX, all or nothing; without a path the window asks for one. A toast names the file.
    pub(crate) fn act_rework_export(&mut self, p: &Map<String, Value>) -> Outcome {
        let Some(Dialog::Outputs(OutputsDialog::Rework(d))) = &self.dialog else {
            return Outcome::refused(key!("reason-rework-closed"));
        };
        let Some(base) = d.base() else {
            return match &self.project {
                Some(project) => Outcome::Failed {
                    message: reason(&project.session.why_no_release()),
                },
                None => Outcome::Refused {
                    reason: ew_api::output::rework_refusal(&ReworkError::NoRelease),
                },
            };
        };
        let path = match string_param(p, "path") {
            Err(e) => return e,
            Ok(Some(path)) => PathBuf::from(path),
            Ok(None) => return self.need_path("rework.export", Prompt::SaveRework, "path", p),
        };
        let project = or_return!(crate::shell::gated(&self.project));
        let rework = match project.session.rework(&base) {
            Ok(r) => r,
            Err(e) => return Outcome::Failed { message: reason(&e) },
        };
        let csv = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv"));
        let bytes = if csv {
            project.session.rework_csv(&rework).into_bytes()
        } else {
            match project.session.rework_xlsx(&rework, None) {
                Ok(b) => b,
                Err(e) => {
                    return failed(
                        key!("error-export"),
                        &[&strings::render(&ew_api::output::xlsx_refusal(&e))],
                    );
                }
            }
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let replaced = path.is_file();
        if let Err(e) = ew_api::file::write_replacing(&path, &bytes) {
            return failed(key!("error-export"), &[&crate::jobs::io_cause(&e)]);
        }
        let folder = path
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        self.notify_written(
            said_replaced(
                strings::format(key!("toast-rework-written"), &[&name]),
                1,
                replaced,
            ),
            "edit",
            (path, 1),
            folder,
        );
        Outcome::Done
    }

    /// The releases whose archive is found, newest first, each with its words.
    pub(in crate::shell) fn rework_releases(&self) -> Vec<(ReworkRelease, String)> {
        let Some(project) = &self.project else {
            return Vec::new();
        };
        let q = project.session.query();
        let dates = q.project().settings.formatting.date_format();
        project
            .session
            .rework_releases()
            .into_iter()
            .map(|r| {
                let words = match r.released_on {
                    Some(d) => strings::format(key!("rework-release"), &[&r.label, &dates.format(d)]),
                    None => r.label.clone(),
                };
                (r, words)
            })
            .collect()
    }

    /// Opens (or refreshes) the dialog comparing with `against`.
    fn show_rework(&mut self, releases: Vec<(ReworkRelease, String)>, against: Against) -> Outcome {
        let mut d = ReworkDialog {
            releases,
            against,
            list: Err(reason(&ReworkError::NoRelease)),
        };
        if let Some(project) = &self.project {
            d.list = match d.base() {
                // Without a release whose archive is found: what is (a release whose archive is missing).
                None => Err(reason(&project.session.why_no_release())),
                Some(base) => match project.session.rework(&base) {
                    Ok(rework) => {
                        let (header, rows) = dialog_rows(&project.session, &rework);
                        let nothing = rework.counts.is_empty();
                        let steps = if nothing { Vec::new() } else { rework.by_step() };
                        let last = steps.len().saturating_sub(1);
                        let counts = |i: usize, of: Vec<(ReworkAction, usize)>| {
                            let mut parts: Vec<String> = (of.into_iter())
                                // What a fitter writes anew is markers, one or two to a row.
                                .map(|(a, n)| match a {
                                    ReworkAction::Remark => counted(a, rework.markers),
                                    _ => counted(a, n),
                                })
                                .collect();
                            if i == last && rework.other_labels > 0 {
                                parts.push(strings::format_count(
                                    crate::count_key!("rework-count-other-labels"),
                                    rework.other_labels,
                                ));
                            }
                            if parts.is_empty() {
                                strings::text(key!("rework-step-nothing")).to_owned()
                            } else {
                                parts.join(" · ")
                            }
                        };
                        Ok(ReworkList {
                            work: (steps.into_iter().enumerate())
                                .map(|(i, (step, of))| (strings::render(&step), counts(i, of)))
                                .collect(),
                            nothing: if nothing {
                                strings::text(key!("rework-nothing")).to_owned()
                            } else {
                                String::new()
                            },
                            header,
                            rows,
                            not_listed: strings::render(&rework.not_listed),
                        })
                    }
                    Err(e) => Err(reason(&e)),
                },
            };
        }
        // A choice in the open dialog keeps it open; the focus stays where it is.
        if matches!(self.dialog, Some(Dialog::Outputs(OutputsDialog::Rework(_)))) {
            self.dialog = Some(Dialog::Outputs(OutputsDialog::Rework(Box::new(d))));
            return Outcome::Done;
        }
        self.open_dialog(Dialog::Outputs(OutputsDialog::Rework(Box::new(d))))
    }
}
