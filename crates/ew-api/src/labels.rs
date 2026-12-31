// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The label files (doc 13 §5.4): one file per label set and marker part, in the columns of the project's export
//! profile, as CSV or XLSX, named by the drawing's number, the set in the project's language and the marker part's
//! number; every label, or only those the rework list against a release names (Labels for these changes…). Each file
//! is written whole or not at all.

use std::fmt;
use std::io;
use std::path::Path;

use ew_derive::{LabelRecord, LabelSet, LabelTarget, ReworkAction, ReworkChange, ReworkItem, ReworkSubject};
use ew_format::sanitise;
use ew_schema::{Delimiter, DeviceLabels, FileForm};

use crate::output::PdfDate;
use crate::{ReworkBase, ReworkError, Session};

/// Which labels the files hold.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LabelScope {
    /// Every label of the project.
    All,
    /// The labels of the change since this base ([`LabelWhy`]): of what the rework list against it adds or mounts
    /// (a new strip's marker with its terminals'), of what it replaces, and every label whose text is new. A wire
    /// end only re-made or moved keeps its marker. Of a device that moved, the label the shop sets beside it.
    Changes(ReworkBase),
}

/// Why a label belongs to the change (doc 13 §5.4), in the order the Labels… dialog groups them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum LabelWhy {
    /// What it marks is new: a wire or tube added, a device mounted, a terminal, strip or cable added.
    New,
    /// What it marks is replaced: a wire or tube laid anew in place of the old one, a device, terminal or cable
    /// exchanged for another part.
    Replaced,
    /// Its text is new: the marker of a kept wire's or tube's end, a device's, terminal's, strip's or cable's label, a
    /// plate.
    Text,
    /// What it marks moved, and the label beside it stays behind.
    Moved,
}

impl LabelWhy {
    /// The words the Labels… dialog heads its group with ("Text changed").
    pub fn words(self) -> crate::Text {
        match self {
            LabelWhy::New => text!("label-why-new"),
            LabelWhy::Replaced => text!("label-why-replaced"),
            LabelWhy::Text => text!("label-why-text"),
            LabelWhy::Moved => text!("label-why-moved"),
        }
    }
}

/// One label file, made and not yet written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LabelFile {
    /// The file's name, the revision with it (`SAMPLE-E V1.0 Wire markers EW-GEN-MRK-1.csv`).
    pub name: String,
    /// The label set.
    pub set: LabelSet,
    /// The marker part's number; `None`: the stock has no marker for the set.
    pub marker_part: Option<String>,
    /// The number of labels to print: each row's Copies summed, as the consumables count them.
    pub count: usize,
    /// The labels that do not fit the marker part, each in words with what the marker holds and what the label needs
    /// ("Strip markers on EW-GEN-MRK-2, 1 line of 4 characters: -X1011 needs 5 characters"), in the file's order.
    pub misfits: Vec<crate::Text>,
    /// Each label the file holds, in its order and in every language: what it is for and what it says ("101.1 at
    /// -X1011:L1 · -101Q1:1"), which `ew export labels --since` prints and Labels… can list before a person prints.
    pub named: Vec<ew_mltext::MlText>,
    /// Why each label of [`LabelFile::named`] belongs to the change, in the same order; empty for every label.
    pub why: Vec<LabelWhy>,
    /// The file's bytes.
    pub bytes: Vec<u8>,
}

impl LabelFile {
    /// [`LabelFile::named`] in the language `lang` (a BCP 47 tag; `None`: English): one line per label, in the file's
    /// order.
    pub fn names(&self, lang: Option<&str>) -> Vec<String> {
        let lang: Option<ew_mltext::LangTag> = lang.and_then(|l| l.parse().ok());
        self.named
            .iter()
            .map(|m| ew_derive::text_in(m, lang.as_ref()).to_owned())
            .collect()
    }
}

/// Why the label files could not be made.
#[derive(Debug)]
pub enum LabelError {
    /// The rework list they follow could not be made.
    Rework(ReworkError),
    /// A file holds more rows or columns than a sheet does.
    Xlsx(ew_reports::xlsx::XlsxError),
}

impl fmt::Display for LabelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LabelError::Rework(e) => e.fmt(f),
            LabelError::Xlsx(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for LabelError {}

/// A label that does not fit its marker part, in words ([`LabelFile::misfits`]).
fn misfit_words(q: &ew_derive::Q, l: &LabelRecord) -> Option<crate::Text> {
    let part = q.parts().get(l.marker_part?)?;
    let marker = part.item.sections.marker.as_ref()?;
    let (form, needs) = match ew_derive::chars_needed(&l.lines, l.tag, marker.lines) {
        Some(chars) => ("chars", chars),
        None => ("lines", l.lines.len()),
    };
    let number = |n: Option<u8>| ew_l10n::TextArg::Number(i64::from(n.unwrap_or(0)));
    Some(
        crate::package::counted(key!("label-misfit"), needs)
            .with("set", label_set_text(l.set))
            .with("part", part.item.part_number.as_str().to_owned())
            .with("lines", number(marker.lines))
            .with("chars", number(marker.chars))
            .with("text", l.lines.join(" / "))
            .with("form", form),
    )
}

/// Why the label `l` belongs to the change the rework list's `items` give ([`LabelWhy`]), `None` where it does not: a
/// label of what the list adds, mounts or replaces, both markers of a wire that takes another core, a marker whose
/// end's text changed ([`ReworkItem::remarked`]), a label the list re-labels, the label of a device that gets its first
/// part, the plate of a device the list mounts, the markers of a strip the list mounts and of the terminals that go in
/// with it, and the label of a device that moved where the shop sets one beside each device too. A label with several
/// reasons goes by the first.
fn why_of(q: &ew_derive::Q, items: &[ReworkItem], l: &LabelRecord) -> Option<LabelWhy> {
    if l.set == LabelSet::TerminalMarkers
        && let Some(t) = l.target.device()
    {
        let of =
            |d, action| (items.iter()).any(|i| i.action == action && i.subject == ReworkSubject::Device(d));
        let strip = (q.devices().get(t)).and_then(|d| Some(d.aspects.terminal.as_ref()?.strip));
        // A terminal of another strip that goes to the new one keeps its marker.
        if strip.is_some_and(|s| of(s, ReworkAction::MountDevice)) && !of(t, ReworkAction::MoveTerminal) {
            return Some(LabelWhy::New);
        }
    }
    let why = items.iter().filter_map(|item| match (&item.subject, &l.target) {
        (ReworkSubject::Wire(r), LabelTarget::WireEnd(wire, end)) if r.wire.id == *wire => {
            match item.action {
                ReworkAction::Add => Some(LabelWhy::New),
                ReworkAction::ChangeCore | ReworkAction::Replace => Some(LabelWhy::Replaced),
                _ => item.remarked.contains(end).then_some(LabelWhy::Text),
            }
        }
        (ReworkSubject::Tube(t), LabelTarget::TubeEnd(tube, end)) if t.id == *tube => match item.action {
            ReworkAction::AddTube => Some(LabelWhy::New),
            ReworkAction::ReplaceTube => Some(LabelWhy::Replaced),
            _ => item.remarked.contains(end).then_some(LabelWhy::Text),
        },
        // Its plate stays in the door where only the device is replaced.
        (ReworkSubject::Device(d), target) if target.device() == Some(*d) => match item.action {
            ReworkAction::MountDevice | ReworkAction::AddTerminal | ReworkAction::AddCable => {
                Some(LabelWhy::New)
            }
            ReworkAction::ReplaceDevice | ReworkAction::ReplaceTerminal | ReworkAction::ReplaceCable
                if l.set != LabelSet::Plates =>
            {
                Some(LabelWhy::Replaced)
            }
            // The label comes with the first part of a device that had none.
            _ if l.set == LabelSet::DeviceLabels
                && (item.changes.iter()).any(|c| matches!(c, ReworkChange::Part(None, Some(_)))) =>
            {
                Some(LabelWhy::New)
            }
            ReworkAction::MoveDevice
                if l.set == LabelSet::DeviceLabels
                    && q.project().settings.workshop.device_labels == DeviceLabels::OnDeviceAndBeside =>
            {
                Some(LabelWhy::Moved)
            }
            _ => None,
        },
        (ReworkSubject::Label(LabelSet::DeviceLabels, target), _)
            if l.set == LabelSet::Plates
                && *target == l.target
                && item.action == ReworkAction::MountDevice =>
        {
            Some(LabelWhy::New)
        }
        (ReworkSubject::Label(set, target), _) if *set == l.set && *target == l.target => match item.action {
            ReworkAction::MountDevice | ReworkAction::AddTerminal | ReworkAction::AddCable => {
                Some(LabelWhy::New)
            }
            ReworkAction::Relabel => Some(LabelWhy::Text),
            _ => None,
        },
        _ => None,
    });
    why.min()
}

/// The labels of the change as step 5 of the rework list counts them, as [`Session::label_files`] prints them
/// (`why_of`): the markers of kept wires and tubes that say another text, and the labels of what steps 1 to 4 add,
/// mount, replace or move, which has no row of its own in step 5. A label that a Re-label row names is in neither.
pub(crate) fn step_5_counts(q: &ew_derive::Q, items: &[ReworkItem]) -> (usize, usize) {
    let (mut markers, mut others) = (0, 0);
    for l in q.get::<ew_derive::LabelRows>(()).iter() {
        match why_of(q, items, l) {
            Some(LabelWhy::New | LabelWhy::Replaced) => others += usize::from(l.copies),
            Some(LabelWhy::Moved) => others += 1,
            Some(LabelWhy::Text)
                if matches!(l.target, LabelTarget::WireEnd(..) | LabelTarget::TubeEnd(..)) =>
            {
                markers += usize::from(l.copies);
            }
            Some(LabelWhy::Text) | None => {}
        }
    }
    (markers, others)
}

/// The drawing's name a file for the workshop starts with: the drawing number, else the object's, else `project`.
pub(crate) fn drawing_stem(q: &ew_derive::Q) -> String {
    q.project()
        .master
        .drawing_id
        .as_ref()
        .or(q.project().master.object_id.as_ref())
        .map_or_else(|| "project".to_owned(), |d| d.as_str().to_owned())
}

/// A label set in words (`Wire markers`), for the window's language.
pub fn label_set_text(set: LabelSet) -> crate::Text {
    ew_derive::text::label_set(set)
}

/// The labels list's column `c` headed in the language `lang` (a BCP 47 tag; `None`: English), as a form names it.
pub fn label_column_words(c: ew_derive::LabelColumn, lang: Option<&str>) -> String {
    let lang = lang.and_then(|l| l.parse().ok());
    ew_reports::kinds::label_column_words(c, lang.as_ref())
}

/// The stored name of a delimiter or a file form (`comma`, `xlsx`), one of its `NAMES` or a newer format's.
fn stored_name(d: &impl serde::Serialize) -> String {
    serde_json::to_value(d)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Whether `columns` (key, heading) with the delimiter named `delimiter` and the form named `file` are the generic
/// export profile, which a project need not keep.
fn is_generic_label_profile(columns: &[(String, String)], delimiter: &str, file: &str) -> bool {
    let generic = LabelProfile::generic();
    generic.columns == columns && generic.delimiter == delimiter && generic.file == file
}

/// The label file's export profile as the window shows and changes it (doc 13-package §7.3).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LabelProfile {
    /// The columns as (key, heading), in file order.
    pub columns: Vec<(String, String)>,
    /// The delimiter's stored name (one of [`Delimiter::NAMES`], or a newer format's).
    pub delimiter: String,
    /// The file form's stored name (one of [`FileForm::NAMES`], or a newer format's); absent: `xlsx`.
    pub file: String,
}

impl LabelProfile {
    /// The export profile of the project `q` (its own, else the generic one).
    pub(crate) fn of(q: &ew_derive::Q) -> LabelProfile {
        let profile = ew_derive::label_profile(q);
        LabelProfile {
            columns: profile.columns.into_iter().map(|c| (c.key, c.heading)).collect(),
            delimiter: stored_name(&profile.delimiter),
            file: stored_name(&profile.file.unwrap_or_default()),
        }
    }

    /// The generic profile (doc 13 §5.4), which Generic columns fills Label file… with.
    pub fn generic() -> LabelProfile {
        LabelProfile {
            columns: ew_derive::GENERIC_PROFILE
                .iter()
                .map(|(c, heading)| (c.key().to_owned(), (*heading).to_owned()))
                .collect(),
            delimiter: stored_name(&Delimiter::default()),
            file: stored_name(&FileForm::default()),
        }
    }

    /// The profile in a line, as Labels…, the package and Project properties ▸ Workshop show it: its form, then its
    /// headings in file order ("Excel · Text 1, Text 2, Text 3, Copies, For"); a form or a delimiter of a newer format
    /// by its stored name.
    pub fn summary(&self) -> crate::Text {
        let form = match (self.file.as_str(), self.delimiter.as_str()) {
            ("xlsx", _) => text!("label-file-xlsx"),
            ("csv", "comma") => text!("label-file-csv-comma"),
            ("csv", "semicolon") => text!("label-file-csv-semicolon"),
            ("csv", other) => text!("label-file-csv-other", other),
            (other, _) => crate::Text::bare(other),
        };
        let headings: Vec<&str> = self.columns.iter().map(|(_, h)| h.as_str()).collect();
        text!("label-file-summary", form, headings.join(", "))
    }
}

impl Session {
    /// The project's export profile (its own, else the generic one).
    pub fn label_profile(&self) -> LabelProfile {
        LabelProfile::of(&self.query())
    }

    /// The value `workshop.label_profile` takes for the export profile of `columns` (key, heading, in file order), the
    /// delimiter named `delimiter` (one of [`Delimiter::NAMES`]; `None`: the one it has) and the form named `file` (one
    /// of [`FileForm::NAMES`]; `None`: the one it has), made on the project's profile so that what this build does not
    /// know of it stays: a delimiter or a form of a newer format left as it is, the profile's unknown members and those
    /// of each column it keeps. `Null` for the generic profile with nothing more.
    ///
    /// # Errors
    ///
    /// A delimiter or a form name this build does not know.
    pub fn label_profile_value(
        &self,
        columns: &[(String, String)],
        delimiter: Option<&str>,
        file: Option<&str>,
    ) -> Result<serde_json::Value, serde_json::Error> {
        let mut profile = ew_derive::label_profile(&self.query());
        if let Some(name) = delimiter {
            profile.delimiter = serde_json::from_value(serde_json::Value::String(name.to_owned()))?;
        }
        if let Some(name) = file {
            profile.file = Some(serde_json::from_value(serde_json::Value::String(
                name.to_owned(),
            ))?);
        }
        let kept = std::mem::take(&mut profile.columns);
        profile.columns = columns
            .iter()
            .map(|(key, heading)| ew_schema::ProfileColumn {
                key: key.clone(),
                heading: heading.clone(),
                extra: kept
                    .iter()
                    .find(|c| c.key == *key)
                    .map(|c| c.extra.clone())
                    .unwrap_or_default(),
            })
            .collect();
        let plain = profile.extra.is_empty() && profile.columns.iter().all(|c| c.extra.is_empty());
        let file = stored_name(&profile.file.clone().unwrap_or_default());
        if plain && is_generic_label_profile(columns, &stored_name(&profile.delimiter), &file) {
            return Ok(serde_json::Value::Null);
        }
        serde_json::to_value(&profile)
    }

    /// The label files of `scope` (doc 13 §5.4), one per label set and marker part that has labels, in the order of
    /// their first label, in the form `form`, else the export profile's (absent, or of a newer format: Excel); an
    /// Excel file is dated `date`, else as the session's workbooks are.
    ///
    /// # Errors
    ///
    /// [`LabelError::Rework`] when the rework list of [`LabelScope::Changes`] cannot be made; [`LabelError::Xlsx`] for
    /// more labels than a sheet holds.
    pub fn label_files(
        &self,
        scope: &LabelScope,
        form: Option<FileForm>,
        date: Option<PdfDate>,
    ) -> Result<Vec<LabelFile>, LabelError> {
        let (items, since) = match scope {
            LabelScope::All => (None, None),
            LabelScope::Changes(base) => {
                let (items, label) = self.rework_items(base).map_err(LabelError::Rework)?;
                (Some(items), Some(label))
            }
        };
        let q = self.query();
        let profile = ew_derive::label_profile(&q);
        let csv = form.or_else(|| profile.file.clone()) == Some(FileForm::Csv);
        let lang = ew_derive::print_language(&q);
        let drawing = self.file_stem(&q);
        // How many of each label the files hold; the label on a device that moved goes along with it.
        let copies = |l: &LabelRecord| match &items {
            None => Some(l.copies),
            Some(items) => why_of(&q, items, l).map(|why| match why {
                LabelWhy::Moved => 1,
                _ => l.copies,
            }),
        };
        // The files of a change are named so ("… changed since V1.0"), so that none is taken for a file of every label.
        let since_words = since.map(|label| {
            crate::output::print::in_print_language(&text!("label-file-changed-since", label), lang.as_ref())
        });
        let labels = q.get::<ew_derive::LabelRows>(());
        let mut out = Vec::new();
        for file in ew_reports::kinds::label_files(&q, &profile, copies) {
            // The set's name in the project's language, from its one home (doc 13-package §8.2).
            let set_words =
                crate::output::print::in_print_language(&ew_derive::text::label_set(file.set), lang.as_ref());
            let number = file
                .marker_part
                .and_then(|p| q.parts().get(p))
                .map(|p| p.item.part_number.as_str().to_owned());
            let stem: Vec<String> = (drawing.split(' '))
                .chain(set_words.split(' '))
                .chain(number.as_deref())
                .chain(since_words.iter().flat_map(|w| w.split(' ')))
                .map(sanitise)
                .collect();
            let of_file = || {
                labels
                    .iter()
                    .filter(|l| l.set == file.set && l.marker_part == file.marker_part && copies(l).is_some())
            };
            let misfits = of_file()
                .filter(|l| !l.fits)
                .filter_map(|l| misfit_words(&q, l))
                .collect();
            // The labels to print: each row as many times as its Copies, as the consumables order them.
            let count = of_file().filter_map(copies).map(usize::from).sum();
            let why = match &items {
                Some(items) => of_file().filter_map(|l| why_of(&q, items, l)).collect(),
                None => Vec::new(),
            };
            let all: Vec<Vec<String>> = std::iter::once(file.header.clone())
                .chain(file.rows.clone())
                .collect();
            let (extension, bytes) = if csv {
                let delimiter = if profile.delimiter == Delimiter::Semicolon {
                    ';'
                } else {
                    ','
                };
                ("csv", ew_reports::csv::label_csv(&all, delimiter).into_bytes())
            } else {
                (
                    "xlsx",
                    ew_reports::xlsx::plain_xlsx(&set_words, &all, usize::MAX, self.workbook_meta(date).date)
                        .map_err(LabelError::Xlsx)?,
                )
            };
            out.push(LabelFile {
                name: format!("{}.{extension}", stem.join(" ")),
                set: file.set,
                marker_part: number,
                count,
                misfits,
                named: file.named.clone(),
                why,
                bytes,
            });
        }
        Ok(out)
    }

    /// Writes `files` into the folder `dir`, made where it is missing, each file whole or not at all and never outside
    /// `dir` ([`ew_store::file::write_in`]).
    ///
    /// # Errors
    ///
    /// The I/O error of the folder or of the first file that could not be written (a name that is no plain file name:
    /// `InvalidInput`); the files before it are written.
    pub fn write_label_files(dir: &Path, files: &[LabelFile]) -> io::Result<()> {
        std::fs::create_dir_all(dir)?;
        for f in files {
            ew_store::file::write_in(dir, &f.name, &f.bytes)?;
        }
        Ok(())
    }
}
