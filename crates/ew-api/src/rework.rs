// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rework list between a release and now (doc 13 §3.5): the as-built archive of a released revision, found by the
//! name and the SHA-256 its release record keeps in the project's archive root (doc 05 §14.2), or an archive file a
//! person chooses: a release's (`.ewarchive`) or the project's own, exported before a change (`.ewz`). It is opened
//! read-only ([`Session::open_archive`], [`Session::open_ewz`]) and compared with the project as it is
//! ([`ew_derive::rework`]). It reads a file outside the project, so it is made when asked for and never stored.

use std::fmt;
use std::path::{Path, PathBuf};

use ew_derive::{ReworkAction, ReworkItem};
use ew_ids::Id;
use ew_reports::RowSet;
use ew_schema::{Date, Revision, RevisionState};
use ew_store::ewz::{self, EwzError};
use ew_store::{OsVfs, archive};
use sha2::Digest as _;

use crate::output::PdfDate;
use crate::{ArchiveOpenError, OpenError, Session};

/// What a rework list compares with.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReworkBase {
    /// The archive of a released revision, found in the project's archive root.
    Release(Id<Revision>),
    /// An archive file a person chose: a release's, or a project archive (`.ewz`, [`ew_store::ewz::is_ewz`]).
    File(PathBuf),
}

/// A released revision whose as-built archive is found: what a rework list can compare with.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReworkRelease {
    /// The revision.
    pub revision: Id<Revision>,
    /// Its label (`V1.0`).
    pub label: String,
    /// Its release date.
    pub released_on: Option<Date>,
}

/// The rework list: its rows and the work they count.
#[derive(Clone, PartialEq, Debug)]
pub struct Rework {
    /// The rows (`ew_reports::kinds::rework_rows`).
    pub set: RowSet,
    /// [`Rework::set`] with a point where the project or the release writes a comma: the CSV's rows.
    program: Option<RowSet>,
    /// The pieces of work of each action, in the order of the rows: its rows, of Slide the rails; an action without a
    /// row is left out.
    pub counts: Vec<(ReworkAction, usize)>,
    /// The rows that are a thing to do.
    pub rows: usize,
    /// The markers the rework list writes anew on kept wires and tubes (from Re-mark rows as well as Move end,
    /// Re-make end and Check length rows above): a wire or a tube has one at each end.
    pub markers: usize,
    /// The labels to print for new, replaced or moved things whose rows stand in steps 1 to 4 (so they have no row of
    /// their own in step 5), counted as [`Session::label_files`] counts them.
    pub other_labels: usize,
    /// What the list does not compare, and what it leaves out because it is no work (doc 13 §3.5): said beside a list
    /// without rows too.
    pub not_listed: crate::Text,
}

impl Rework {
    /// The work counted by the steps of the order of work: each step with its number and name ("1. Drill and mount"),
    /// one without work too, and its pieces of work by action. Step 5 includes every changed marker from rows above
    /// (`markers`), even when no standalone Re-mark row exists.
    pub fn by_step(&self) -> Vec<(crate::Text, Vec<(ReworkAction, usize)>)> {
        (ew_derive::ReworkStep::ALL.into_iter())
            .map(|step| {
                let mut of: Vec<(ReworkAction, usize)> = self
                    .counts
                    .iter()
                    .filter(|(a, _)| a.step() == step)
                    .copied()
                    .collect();
                if step == ew_derive::ReworkStep::Mark && self.markers > 0 {
                    match of.iter_mut().find(|(a, _)| *a == ReworkAction::Remark) {
                        Some((_, n)) => *n = self.markers,
                        None => of.insert(0, (ReworkAction::Remark, self.markers)),
                    }
                }
                (ew_derive::text::rework_step_numbered(step), of)
            })
            .collect()
    }

    /// Whether row `i` of the list is a heading (the order of work, a step of it), not a thing to do.
    pub fn is_heading(&self, i: usize) -> bool {
        self.set
            .rows
            .get(i)
            .is_some_and(|r| r.kind == ew_reports::RowKind::Heading)
    }

    /// Whether row `i` of the list is the line of what the list does not compare ([`Rework::not_listed`](field@Rework::not_listed)), which a window
    /// shows under the rows.
    pub fn is_not_listed(&self, i: usize) -> bool {
        self.set.rows.get(i).is_some_and(
            |r| matches!(&r.id.0[..], [ew_reports::RowKey::Name(n)] if n == ew_reports::kinds::NOT_LISTED),
        )
    }
}

/// Why a rework list could not be made.
#[derive(Debug)]
pub enum ReworkError {
    /// The project has no released revision with an as-built archive.
    NoRelease,
    /// The revision is no release of this project with an archive (a historic release has none).
    NotReleased(Id<Revision>),
    /// The release record names its archive by something that is no plain file name (a path, a drive, `..`, a device
    /// name: [`ew_format::is_plain_file_name`]), so nothing is read: the release's label.
    NotAFileName {
        /// The release's label.
        label: String,
    },
    /// The release's archive is not in the archive root: its label, the archive's file name and the root.
    NoArchive {
        /// The release's label.
        label: String,
        /// The archive's file name.
        name: String,
        /// The archive root searched.
        root: PathBuf,
    },
    /// A file of the archive's name is there, but it is not the release's archive: its SHA-256 differs.
    OtherArchive {
        /// The release's label.
        label: String,
        /// The file.
        path: PathBuf,
    },
    /// The archive does not open.
    Open(ArchiveOpenError),
}

impl fmt::Display for ReworkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReworkError::NoRelease => f.write_str(
                "this project has no released revision yet: the rework list compares with a release; release it, or \
                 choose an archive file",
            ),
            ReworkError::NotReleased(_) => {
                f.write_str("that revision is no release of this project with an as-built archive")
            }
            ReworkError::NotAFileName { label } => write!(
                f,
                "the release record of {label} names its archive by a path, not by a file name, so it is not read: a \
                 release's archive is {} in the folder beside the project; choose the archive file",
                archive::file_name(label)
            ),
            ReworkError::NoArchive { label, name, root } => write!(
                f,
                "the archive of {label}, {name}, is not in {}; choose the archive file",
                root.display()
            ),
            ReworkError::OtherArchive { label, path } => write!(
                f,
                "{} is not the archive of {label}: its SHA-256 is not the one the release recorded",
                path.display()
            ),
            ReworkError::Open(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ReworkError {}

/// The as-built archive of `rev` in the default archive root beside the project directory `project`
/// ([`Session::release_archive`]).
pub(crate) fn archive_beside(project: &Path, rev: &Revision) -> Result<PathBuf, ReworkError> {
    let archive = (rev.release.as_ref())
        .filter(|_| rev.state == RevisionState::Released)
        .and_then(|r| r.archive.as_ref());
    let Some((archive, name)) = archive.and_then(|a| Some((a, a.name.clone()?))) else {
        return Err(ReworkError::NotReleased(rev.id));
    };
    let label = rev.label.as_str().to_owned();
    if !ew_format::is_plain_file_name(&name) {
        return Err(ReworkError::NotAFileName { label });
    }
    let root = archive::default_root(project).ok_or(ReworkError::NotReleased(rev.id))?;
    let path = root.join(&name);
    let bytes = match crate::release_run::read_archive_file(&path) {
        Ok(bytes) => bytes,
        Err(e @ ArchiveOpenError::TooLarge { .. }) => return Err(ReworkError::Open(e)),
        Err(_) => return Err(ReworkError::NoArchive { label, name, root }),
    };
    let sha = sha2::Sha256::digest(&bytes);
    match archive.sha256 {
        Some(recorded) if recorded.0[..] != sha[..] => Err(ReworkError::OtherArchive { label, path }),
        _ => Ok(path),
    }
}

impl Session {
    /// The released revisions whose as-built archive is found ([`Session::release_archive`]), newest first.
    pub fn rework_releases(&self) -> Vec<ReworkRelease> {
        self.released()
            .into_iter()
            .filter(|r| self.release_archive(r.revision).is_ok())
            .collect()
    }

    /// Why [`Session::rework_releases`] is empty: the newest released revision that records an archive and why its
    /// archive is not found ([`ReworkError::NoArchive`], [`ReworkError::NotAFileName`], ...); [`ReworkError::NoRelease`]
    /// when no revision records one.
    pub fn why_no_release(&self) -> ReworkError {
        self.released()
            .into_iter()
            .find_map(|r| match self.release_archive(r.revision) {
                Err(ReworkError::NotReleased(_)) | Ok(_) => None,
                Err(e) => Some(e),
            })
            .unwrap_or(ReworkError::NoRelease)
    }

    /// The released revisions, newest first in the project's revision order
    /// ([`ew_schema::LabelFormat::order_revisions`]).
    pub(crate) fn released(&self) -> Vec<ReworkRelease> {
        let q = self.query();
        let format = q.project().settings.revision_label_format();
        format
            .order_revisions(
                q.table::<Revision>()
                    .iter()
                    .map(|(_, r)| r.as_ref())
                    .filter(|r| r.state == RevisionState::Released),
            )
            .into_iter()
            .rev()
            .map(|r| ReworkRelease {
                revision: r.id,
                label: r.label.as_str().to_owned(),
                released_on: crate::release::release_day(r),
            })
            .collect()
    }

    /// The as-built archive of the released revision `revision` (doc 05 §14.2): the file its release record names in
    /// the project's default archive root beside the project directory, whose SHA-256 is the recorded one. The name is
    /// the project's, so it is read only as a plain file name ([`ew_format::is_plain_file_name`]), and the file only
    /// up to an archive's size ([`Session::open_archive`]'s bound).
    ///
    /// # Errors
    ///
    /// [`ReworkError::NotReleased`] for a revision without an archive record, [`ReworkError::NotAFileName`] for a name
    /// that is no plain file name (nothing is read), [`ReworkError::NoArchive`] when the file is not there,
    /// [`ReworkError::Open`] with [`ArchiveOpenError::TooLarge`] for a file larger than an archive may be (it is not
    /// read), [`ReworkError::OtherArchive`] when it is another file.
    pub fn release_archive(&self, revision: Id<Revision>) -> Result<PathBuf, ReworkError> {
        let q = self.query();
        match (q.table::<Revision>().get(revision), self.store()) {
            (Some(rev), Some(store)) => archive_beside(store.root(), rev),
            _ => Err(ReworkError::NotReleased(revision)),
        }
    }

    /// The rework list against `base` (doc 13 §3.5): the release's archive (or the file) opened read-only and compared
    /// with the project as it is now.
    ///
    /// # Errors
    ///
    /// [`ReworkError`]: the release has no archive found, or the archive does not open.
    pub fn rework(&self, base: &ReworkBase) -> Result<Rework, ReworkError> {
        let archived = self.archive_of(base)?;
        let (then, now) = (archived.query(), self.query());
        let items: Vec<ReworkItem> = ew_derive::rework(&then, &now);
        let mut counts: Vec<(ReworkAction, usize)> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            // Runs of one rail are one rail to slide on.
            let counted = |b: &ReworkItem| b.action == item.action && b.subject == item.subject;
            if item.action == ReworkAction::Slide && items[..i].iter().any(counted) {
                continue;
            }
            match counts.last_mut() {
                Some((action, n)) if *action == item.action => *n += 1,
                _ => counts.push((item.action, 1)),
            }
        }
        let point = (then.in_mark(false), now.in_mark(false));
        let program = (point.0.is_some() || point.1.is_some()).then(|| {
            let (then, now) = (
                point.0.as_ref().unwrap_or(&then),
                point.1.as_ref().unwrap_or(&now),
            );
            ew_reports::kinds::rework_rows(then, now, &items)
        });
        let markers = (items.iter())
            .filter(|i| {
                !matches!(
                    i.action,
                    ReworkAction::Replace | ReworkAction::ChangeCore | ReworkAction::ReplaceTube
                )
            })
            .map(|i| i.remarked.len())
            .sum();
        let other_labels = crate::labels::other_label_count(&now, &items);
        Ok(Rework {
            set: ew_reports::kinds::rework_rows(&then, &now, &items),
            program,
            counts,
            rows: items.len(),
            not_listed: ew_derive::text::rework_not_listed(&then, &now),
            markers,
            other_labels,
        })
    }

    /// The items of the rework list against `base`, as [`Session::rework`] makes them, with the label of the release it
    /// compares with: the last released revision of a release's archive ("V1.0"), else the archive file's name.
    ///
    /// # Errors
    ///
    /// As [`Session::rework`].
    pub(crate) fn rework_items(&self, base: &ReworkBase) -> Result<(Vec<ReworkItem>, String), ReworkError> {
        let archived = self.archive_of(base)?;
        let then = archived.query();
        // A project archive holds the project between two releases: the last one in it is not what it is.
        let released = match base {
            ReworkBase::File(path) if ewz::is_ewz(&OsVfs, path) => None,
            _ => ew_derive::last_released_revision(&then),
        };
        let label = match (released, base) {
            (Some(r), _) => r.label.as_str().to_owned(),
            (None, ReworkBase::File(path)) => path
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            (None, ReworkBase::Release(id)) => self
                .query()
                .table::<Revision>()
                .get(*id)
                .map(|r| r.label.as_str().to_owned())
                .unwrap_or_default(),
        };
        Ok((ew_derive::rework(&then, &self.query()), label))
    }

    /// The project in the archive `base` names, opened read-only.
    fn archive_of(&self, base: &ReworkBase) -> Result<Session, ReworkError> {
        let path = match base {
            ReworkBase::Release(id) => self.release_archive(*id)?,
            ReworkBase::File(path) if ewz::is_ewz(&OsVfs, path) => {
                return Session::open_ewz(path, env!("CARGO_PKG_VERSION"))
                    .map(|(session, _)| session)
                    .map_err(|e| {
                        ReworkError::Open(match e {
                            OpenError::Ewz(EwzError::Io(e)) => ArchiveOpenError::Io(e),
                            OpenError::Ewz(EwzError::TooLarge { len }) => ArchiveOpenError::TooLarge { len },
                            e => ArchiveOpenError::Open(e),
                        })
                    });
            }
            ReworkBase::File(path) => path.clone(),
        };
        Session::open_archive(&path, env!("CARGO_PKG_VERSION"))
            .map(|a| a.session)
            .map_err(ReworkError::Open)
    }

    /// The rework list's rows as CSV in the `ew` dialect: a header line, then every row's printed cells.
    pub fn rework_csv(&self, rework: &Rework) -> String {
        let q = self.query();
        let q = q
            .in_mark(ew_reports::csv::Preset::Ew.decimal_comma())
            .unwrap_or(q);
        ew_reports::csv::rows_csv(&q, rework.program.as_ref().unwrap_or(&rework.set))
    }

    /// The rework list as a plain XLSX workbook of one sheet `rework`: its headings, then its printed rows, in the
    /// project's language as a list's Excel file is (decision 26 of the M4 plan), set up to print as the dialog reads: the
    /// columns to Because, the wire's ends staying in the file ([`ew_reports::xlsx::printed_xlsx`]); dated `date`, else as the session's
    /// workbooks are ([`Session::workbook_meta`]).
    ///
    /// # Errors
    ///
    /// [`ew_reports::xlsx::XlsxError`] for more rows or columns than a sheet holds.
    pub fn rework_xlsx(
        &self,
        rework: &Rework,
        date: Option<PdfDate>,
    ) -> Result<Vec<u8>, ew_reports::xlsx::XlsxError> {
        let lang = ew_derive::print_language(&self.query()).map(|l| l.to_string());
        let (header, rows) = self.rework_texts(rework, lang.as_deref());
        let all: Vec<Vec<String>> = std::iter::once(header).chain(rows).collect();
        let last = (rework.set.columns.iter()).position(|c| c.key == ew_reports::kinds::LAST_PRINTED);
        let printed = last.map_or(usize::MAX, |i| i + 1);
        ew_reports::xlsx::printed_xlsx("rework", &all, printed, self.workbook_meta(date).date)
    }

    /// The rework list's headings and printed rows in the language `lang` (a BCP 47 tag; `None`: English), as a window
    /// shows them.
    pub fn rework_texts(&self, rework: &Rework, lang: Option<&str>) -> (Vec<String>, Vec<Vec<String>>) {
        let q = self.query();
        let lang = lang.and_then(|l| l.parse().ok());
        let options = ew_reports::render::RenderOptions {
            lang,
            ..ew_reports::render::RenderOptions::default()
        };
        let header = rework
            .set
            .columns
            .iter()
            .map(|c| ew_derive::text_in(&c.label, options.lang.as_ref()).to_owned())
            .collect();
        let rows = rework
            .set
            .rows
            .iter()
            .map(|r| {
                r.cells
                    .iter()
                    .map(|c| ew_reports::render::render(&q, c, &options))
                    .collect()
            })
            .collect();
        (header, rows)
    }
}
