// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The package for the workshop (doc 13-package §8): one ZIP with the drawings as one PDF, the workshop lists, the label
//! files and the drawings for drilling, each written by the export that exists for it, a `Contents.txt` that says what
//! is in it and a `manifest.json` for a program. [`Session::package_plan`] says what a package of the project would
//! hold and what stands in its way (the release check, doc 13-package §8.6); the dialog and `ew export package` read
//! only it. [`PackageJob`] makes the package on a copy of the snapshot, on another thread; nothing of the session
//! changes, and the copy, Without personal data, is never saved.
//!
//! **The same bytes.** The entries stand in byte order of their paths, each deflated at `ew-zip`'s fixed level with its
//! fixed date; every member is dated by the package's date (the release's for a release package, else the caller's
//! `SOURCE_DATE_EPOCH`, else the model's edited date), never the clock; nothing names a path of the user's disk.

use std::path::Path;

use ew_derive::part_fields::{self, Feature as PartFeature, PartLack};
use ew_derive::{LabelSet, Q, WireLength, WireRecordSet, print_language};
use ew_l10n::Text;
use ew_mltext::LangTag;
use serde::Serialize;

use crate::labels::drawing_stem;
use crate::output::print::{PrintOptions, in_print_language, print_set_hooked};
use crate::output::{
    DrillingAsk, DrillingSurface, ListFormat, PageSelection, PdfDate, RowExport, RowsOutput, list_output,
};
use crate::{LabelScope, Session, checks};

/// One member of the package (doc 13-package §8.2), declared once: the dialog's rows, the manifest's kinds, the lines
/// of Contents and `ew export package --leave-out` read [`PackageMember::all`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PackageMember {
    /// `Contents.txt`: what the package is for and what is in it. Always written.
    Contents,
    /// The drawings: every page in page order as one PDF, as Export PDF writes them.
    Pages,
    /// A workshop list (`ReportKindDef::workshop`) as its Excel export, by its kind's name.
    List(&'static str),
    /// The label files, in the form of the label file's profile.
    Labels,
    /// The drawings for drilling: per surface with holes its template and its DXF.
    Drilling,
    /// The rework list since the release behind the project, as its Excel export, with the label files of its change
    /// (doc 13-package §8.2): offered only where a release is behind the project.
    Rework,
}

impl PackageMember {
    /// Every member, in the order the dialog and Contents list them: Contents, the drawings, the workshop lists in the
    /// order their kinds are declared, the label files, the drawings for drilling, the rework list.
    pub fn all() -> Vec<PackageMember> {
        let lists = ew_reports::kinds::workshop().into_iter().map(PackageMember::List);
        std::iter::once(PackageMember::Contents)
            .chain(std::iter::once(PackageMember::Pages))
            .chain(lists)
            .chain([
                PackageMember::Labels,
                PackageMember::Drilling,
                PackageMember::Rework,
            ])
            .collect()
    }

    /// Its kind: the manifest's `kind` and the word `--leave-out` takes (`pages`, `wire_list`, `labels`).
    pub fn key(self) -> &'static str {
        match self {
            PackageMember::Contents => "contents",
            PackageMember::Pages => "pages",
            PackageMember::List(kind) => kind,
            PackageMember::Labels => "labels",
            PackageMember::Drilling => "drilling",
            PackageMember::Rework => "rework",
        }
    }

    /// The member of kind `key`, if there is one.
    pub fn parse(key: &str) -> Option<PackageMember> {
        PackageMember::all().into_iter().find(|m| m.key() == key)
    }

    /// Whether a person may leave it out: every member but Contents.
    pub fn optional(self) -> bool {
        self != PackageMember::Contents
    }

    /// Its words ("Wire list", "Label files") in the language `tag` (`nl-NL`; en-GB where it has none): a list by its
    /// kind's name, as Report block… names it.
    pub fn words(self, tag: &str) -> String {
        let t = match self {
            PackageMember::Contents => text!("package-member-contents"),
            PackageMember::Pages => text!("package-member-pages"),
            PackageMember::List(kind) => {
                return ew_reports::words::kind_name(kind, tag).unwrap_or_else(|| kind.to_owned());
            }
            PackageMember::Labels => text!("package-member-labels"),
            PackageMember::Drilling => text!("package-member-drilling"),
            PackageMember::Rework => text!("package-member-rework"),
        };
        crate::catalogue().text_or_english(&t, tag)
    }

    /// Its form ("PDF", "Excel", "PDF, DXF"); the label files' is the profile's ([`crate::LabelProfile::summary`]).
    fn form(self, q: &Q) -> Text {
        match self {
            PackageMember::Contents => text!("package-form-text"),
            PackageMember::Pages => text!("package-form-pdf"),
            PackageMember::List(_) => text!("label-file-xlsx"),
            PackageMember::Labels => crate::labels::LabelProfile::of(q).summary(),
            PackageMember::Drilling => text!("package-form-drilling"),
            PackageMember::Rework => text!("package-form-rework"),
        }
    }

    /// The folder its files stand in, in the project's language (`Lists`); `None` for a file at the top. The rework
    /// list stands with the lists, the label files of its change with the label files.
    fn folder(self, lang: Option<&LangTag>) -> Option<String> {
        let t = match self {
            PackageMember::Contents | PackageMember::Pages => return None,
            PackageMember::List(_) | PackageMember::Rework => text!("package-folder-lists"),
            PackageMember::Labels => text!("package-folder-labels"),
            PackageMember::Drilling => crate::output::drilling_folder(),
        };
        Some(in_print_language(&t, lang))
    }
}

/// What a package is asked to be.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct PackageAsk {
    /// The members left out (the dialog's unticked rows, `--leave-out`); Contents never is.
    pub leave_out: Vec<PackageMember>,
    /// Without personal data (doc 13-package §8.7): the name and the address of each party marked as personal data
    /// are left out of every member.
    pub omit_personal: bool,
    /// The date of a draft's members (`SOURCE_DATE_EPOCH`); `None`: the model's edited date. A release package is
    /// dated by its release.
    pub date: Option<PdfDate>,
    /// The integrity findings of opening the project, which the release check joins as the release gate does.
    pub integrity: Vec<checks::IntegrityItem>,
}

/// Why wires have no length, as Contents and the dialog say it (doc 13-package §8.6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoLengthWhy {
    /// An end of each is made on site: the fitter measures it there.
    Site,
    /// Route has laid no way for them yet, and none is typed: wires of the cabinet [`NoLength::cabinet`] names, or of
    /// no cabinet (an end in another location) without one.
    NotLaid,
    /// The project has no panel layout, so Route lays none of them, and none is typed.
    NoLayout,
    /// An end of each is on a device without a location, so Route lays no way for it (doc 13 §3.2): wires of the
    /// cabinet [`NoLength::cabinet`] names.
    NoLocation,
    /// The way Route laid no longer holds: their length is printed after "≈".
    Stale,
}

/// Wires without a length that holds, by why.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NoLength {
    /// Why.
    pub why: NoLengthWhy,
    /// The cabinet whose Route lays them ("+CAB"), for wires not laid yet; `None` for every other reason.
    pub cabinet: Option<String>,
    /// Their numbers, in the wire list's order (a wire drawn on no page has none and is counted only).
    pub numbers: Vec<String>,
    /// How many.
    pub count: usize,
}

impl NoLength {
    /// The reason in a sentence without its wires, for the designer, as the dialog shows it ("4 wires of +CAB have no
    /// length yet: Route gives them one, or type it").
    pub fn sentence(&self) -> Text {
        let key = match (self.why, &self.cabinet) {
            (NoLengthWhy::Site, _) => key!("package-no-length-site"),
            (NoLengthWhy::NotLaid, Some(_)) => key!("package-no-length-not-laid-in"),
            (NoLengthWhy::NotLaid, None) => key!("package-no-length-not-laid"),
            (NoLengthWhy::NoLayout, _) => key!("package-no-length-no-layout"),
            (NoLengthWhy::NoLocation, _) => key!("package-no-length-no-location"),
            (NoLengthWhy::Stale, _) => key!("package-no-length-stale"),
        };
        counted(key, self.count).with("cabinet", self.cabinet.clone().unwrap_or_default())
    }

    /// The reason as the fitter reads it in Contents, without its wires: what he does about it, never what the designer
    /// does at the window ("4 wires of +CAB have no length yet and must be measured by the fitter"; "3 wires have no length: one
    /// end of each is made on site"); a wire of no cabinet the package builds (both ends in another location, or an end
    /// not connected) is not his to measure, and the line says where it lies.
    fn for_fitter(&self) -> Text {
        let key = match (self.why, &self.cabinet) {
            (NoLengthWhy::Site, _) => key!("package-no-length-site"),
            (NoLengthWhy::NotLaid, Some(_)) => key!("package-no-length-measure-in"),
            (NoLengthWhy::NotLaid, None) => key!("package-no-length-elsewhere"),
            (NoLengthWhy::NoLayout, _) => key!("package-no-length-measure"),
            (NoLengthWhy::NoLocation, _) => key!("package-no-length-measure-no-location"),
            (NoLengthWhy::Stale, _) => key!("package-no-length-stale-check"),
        };
        counted(key, self.count).with("cabinet", self.cabinet.clone().unwrap_or_default())
    }

    /// The reason as the dialog says it under the check's findings, without its wires: the sentence with its full stop.
    pub fn line(&self) -> Text {
        text!("package-no-length-line", self.sentence())
    }

    /// Whether a finding of the release check names these wires already: EW-MFG-001 a cabinet's wires not laid yet,
    /// EW-LAY-011 those whose way no longer holds. The dialog says the other reasons in a line of their own.
    pub fn in_a_finding(&self) -> bool {
        matches!(
            (self.why, &self.cabinet),
            (NoLengthWhy::NotLaid, Some(_)) | (NoLengthWhy::Stale, _)
        )
    }
}

/// One member as the package of the project would hold it.
#[derive(Clone, PartialEq, Debug)]
pub struct PlannedMember {
    /// The member.
    pub member: PackageMember,
    /// What it holds ("54 wires, 2 bridges"); `None` for a member without content, which is not written.
    pub holds: Option<Text>,
    /// Why it is not written, for a member without content ("No surface of this project has holes yet").
    pub why_not: Option<Text>,
    /// Its form ("Excel"; the label files' profile in a line).
    pub form: Text,
    /// What it lacks of part data, each with the way to it: a label set without a marker part in the stock.
    pub lacks: Vec<PackageLack>,
}

/// One thing a member lacks of part data (doc 13-package §8.5), with the way to it.
#[derive(Clone, PartialEq, Debug)]
pub struct PackageLack {
    /// Its sentence ("MY-FER-075: Without a sleeve length, no strip length is printed in the wire list.").
    pub text: Text,
    /// The part's missing field it names, which Edit part… opens Parts at; `None` for a line about the workshop stock
    /// (no ferrule or ring lug that takes a size, no wire part that matches, no marker part for a set), which
    /// Workshop stock… opens.
    pub part: Option<PartLack>,
}

impl PackageLack {
    /// A line about the workshop stock.
    fn stock(text: Text) -> PackageLack {
        PackageLack { text, part: None }
    }
}

/// What the package of the project would hold and what stands in its way (doc 13-package §8.5).
#[derive(Clone, PartialEq, Debug)]
pub struct PackagePlan {
    /// The revision's label: the open one's for a draft, the released one's for a release package; `None` without a
    /// revision.
    pub revision: Option<String>,
    /// Whether the package is the release's: the current revision is released and none is open
    /// ([`crate::RevisionStanding::Released`]); else it is a draft.
    pub release: bool,
    /// For a release package, its release day as the project writes a date ("28-11-2026"); `None` for a draft and for a
    /// release whose revision records no day.
    pub released_on: Option<String>,
    /// The release check (doc 13-package §8.6): what stood, errors first.
    pub check: checks::CheckReport,
    /// Every member that may go in, in [`PackageMember::all`]'s order, Contents not among them; the rework list only
    /// where a release is behind the project.
    pub members: Vec<PlannedMember>,
    /// The archive of the release the rework list compares with and that release's label ("V1.0"): the newest release
    /// whose archive is found beside the project, other than the package's own; `None` where there is none.
    pub rework: Option<(std::path::PathBuf, String)>,
    /// The wires without a length that holds, by why.
    pub without_length: Vec<NoLength>,
    /// The names of the parties marked as personal data, in the project's language.
    pub personal: Vec<String>,
    /// The file's name ("SAMPLE-E V1.0 2026-11-27 draft package.zip").
    pub file_name: String,
    /// The members' date.
    pub date: PdfDate,
    /// Whether that date is the fixed 1980-01-01 of a draft whose project carries no date (no edited or created date
    /// and none given by the caller): Contents then says so instead of naming the day.
    pub undated: bool,
}

impl PackagePlan {
    /// Whether the package is a draft: a revision is open, or there is none.
    pub fn draft(&self) -> bool {
        !self.release
    }

    /// The open errors of the release check: each stops a release package.
    pub fn errors(&self) -> Vec<&checks::Finding> {
        checks::blockers(&self.check)
    }

    /// Whether the package is refused: a release package with an open error of the release check (a draft is written
    /// whatever stood).
    pub fn refused(&self) -> bool {
        !self.draft() && !self.errors().is_empty()
    }

    /// The open findings of the release check, errors first.
    pub fn findings(&self) -> Vec<&checks::Finding> {
        let mut open: Vec<&checks::Finding> = self.check.findings.iter().filter(|f| f.is_open()).collect();
        open.sort_by_key(|f| std::cmp::Reverse(f.severity));
        open
    }
}

/// The package written: its bytes and what it holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Package {
    /// The ZIP's bytes.
    pub bytes: Vec<u8>,
    /// The paths of its entries, in the ZIP's order.
    pub paths: Vec<String>,
}

/// Why no package was made.
#[derive(Debug)]
pub enum PackageError {
    /// A release package with open errors of the release check: those findings, which a window says in its language
    /// ([`PackageError::words`]).
    Refused(Vec<checks::Finding>),
    /// A member's export failed: why, in words a window says in its language ([`PackageError::words`]), and the
    /// export's own English, which the command line says.
    Member {
        /// Why, by key.
        why: Text,
        /// The export's English (its error's `Display`).
        english: String,
    },
    /// The job was cancelled.
    Cancelled,
}

impl PackageError {
    /// Why no package was made, in the language `lang` (a BCP 47 tag), as a window says it: a refusal's count and its
    /// findings' messages in that language; a member's failure in that language too. [`Display`](std::fmt::Display)
    /// is the command line's English: a member's failure in its export's English.
    pub fn words(&self, lang: &str) -> String {
        let tag: Option<LangTag> = lang.parse().ok();
        match self {
            PackageError::Refused(errors) => {
                let head = in_print_language(&counted(key!("package-refused"), errors.len()), tag.as_ref());
                let messages: Vec<String> = errors.iter().map(|f| checks::render(f, lang)).collect();
                format!("{head}: {}", ew_l10n::listed(&messages))
            }
            PackageError::Member { why, .. } => in_print_language(why, tag.as_ref()),
            PackageError::Cancelled => "cancelled".to_owned(),
        }
    }

    /// A member's failure: why in words, and the export's English, `e`.
    fn member(why: Text, e: &dyn std::fmt::Display) -> PackageError {
        PackageError::Member {
            why,
            english: e.to_string(),
        }
    }

    /// A member's failure whose export has no words of its own: its English, `e`, in every language.
    fn unworded(e: &dyn std::fmt::Display) -> PackageError {
        PackageError::member(Text::bare(e.to_string()), e)
    }
}

impl std::fmt::Display for PackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PackageError::Member { english, .. } => f.write_str(english),
            _ => f.write_str(&self.words(checks::messages::DEFAULT_LANGUAGE)),
        }
    }
}

impl std::error::Error for PackageError {}

/// The text of the key `key` with the count `n`: its `$n`, and `$count` `one` or `many`, which its pattern selects on.
pub(crate) fn counted(key: &'static str, n: usize) -> Text {
    Text::checked_by_macro(
        key,
        crate::text_english(key).unwrap_or(key),
        Some(crate::catalogue),
        Vec::new(),
    )
    .with("count", if n == 1 { "one" } else { "many" })
    .with("n", n.to_string())
}

/// The text of the key `key` with two counts: `$n` and `$count` of the first, `$m` and `$count2` of the second.
fn counted2(key: &'static str, n: usize, m: usize) -> Text {
    counted(key, n)
        .with("count2", if m == 1 { "one" } else { "many" })
        .with("m", m.to_string())
}

/// What the wire list needs of the workshop stock and does not find (doc 13-package §8.5), each in the words
/// `ew_derive::part_fields` declares for it: an end the stock has no ferrule or ring lug for, the wires no wire part of
/// the stock matches, a field that a ferrule, a ring lug or a wire part on the list lacks, and a part of the stock
/// that the choice cannot take for a field it lacks.
fn wire_list_lacks(q: &Q) -> Vec<PackageLack> {
    let c = ew_derive::consumable_rows(q);
    let mut out: Vec<PackageLack> = c
        .ends
        .iter()
        .filter(|e| e.part.is_none() && !e.sizes.is_empty())
        .map(|e| {
            let sizes: Vec<String> = e
                .sizes
                .iter()
                .filter_map(ew_derive::text::csa_with_unit)
                .collect();
            PackageLack::stock(part_fields::no_stock_end(e.form, &sizes.join(", ")))
        })
        .collect();
    let kinds: Vec<String> = (c.wires.iter().filter(|w| w.part.is_none()))
        .map(|w| {
            let size = w.csa.as_ref().and_then(ew_derive::text::csa_with_unit);
            let colour = w.colour.as_ref().map(ew_derive::text::colour_text);
            [size, colour].into_iter().flatten().collect::<Vec<_>>().join(" ")
        })
        .filter(|k| !k.is_empty())
        .collect();
    if !kinds.is_empty() {
        out.push(PackageLack::stock(part_fields::no_stock_wire(&kinds.join(", "))));
    }
    let parts = (c.ends.iter().filter_map(|e| e.part))
        .chain(c.wires.iter().filter_map(|w| w.part.as_ref().map(|p| p.copy)));
    out.extend(part_lacks(
        q,
        parts,
        &[PartFeature::WireEnds, PartFeature::StockMatch],
    ));
    // A part of the stock that the choice cannot take for a datum it lacks (a ferrule without the cross-sections it
    // takes, a wire without its size): the list prints the next part of the stock, or none, and says nothing of it.
    let stock = (q.project().settings.workshop.stock.iter()).map(|r| r.copy);
    out.extend(part_lacks(
        q,
        stock,
        &[PartFeature::FerruleChoice, PartFeature::StockMatch],
    ));
    let unsized_cables: Vec<_> = q
        .get::<WireRecordSet>(())
        .iter()
        .filter_map(|r| {
            if !r.laid() || r.csa.is_some() {
                return None;
            }
            let core = q.conductors().get(r.wire.core?)?;
            if core.shield {
                return None;
            }
            Some(q.devices().get(core.cable)?.own_part()?.part.copy)
        })
        .collect();
    out.extend(part_lacks(
        q,
        unsized_cables.into_iter(),
        &[PartFeature::CableCores],
    ));
    out
}

/// What the parts `parts` (the project's copies; each once) lack that `features` read, as the package names it: the
/// part's number and the reader's sentence ("EW-OWN-FER-1: Without a sleeve length the wire list prints no strip
/// length."), each with the part and the first field the sentence is about, which Edit part… opens.
fn part_lacks(
    q: &Q,
    parts: impl Iterator<Item = ew_ids::Id<ew_schema::Part>>,
    features: &[PartFeature],
) -> Vec<PackageLack> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for id in parts {
        if !seen.insert(id) {
            continue;
        }
        let Some(copy) = q.parts().get(id) else {
            continue;
        };
        for lack in part_fields::lacks(&copy.item, &part_fields::Pieces::held(q, &copy.item))
            .iter()
            .filter(|l| features.contains(&l.feature))
        {
            out.push(PackageLack {
                text: text!("package-lacks-part", copy.item.part_number.as_str(), lack.text()),
                part: lack.fields.first().map(|f| PartLack {
                    copy: id,
                    field: f.path,
                }),
            });
        }
    }
    out
}

/// `d` as ISO `2026-11-27`.
fn iso(d: PdfDate) -> String {
    format!("{:04}-{:02}-{:02}", d.year, d.month, d.day)
}

/// The wires without a length that holds, by why: an end made on site; not laid yet, per cabinet as EW-MFG-001 counts
/// them (the cabinet's wires that Route lays), and per cabinet those with an end on a device without a location, then
/// those of no cabinet; every one in a project without a panel layout; a way that no longer holds.
fn without_length(q: &Q) -> Vec<NoLength> {
    use ew_derive::layout::{CabinetWire, NoWay, cabinet_name, cabinet_wires};
    let records = q.get::<WireRecordSet>(());
    let missing = |r: &&ew_derive::WireRecord| r.length == WireLength::Missing && !r.flags.field;
    let group = |why, cabinet, wires: Vec<&ew_derive::WireRecord>| {
        (!wires.is_empty()).then(|| NoLength {
            why,
            cabinet,
            numbers: wires.iter().filter_map(|r| r.number.clone()).collect(),
            count: wires.len(),
        })
    };
    let mut out: Vec<NoLength> = Vec::new();
    let site = records
        .iter()
        .filter(|r| r.length == WireLength::Missing && r.flags.field)
        .collect();
    out.extend(group(NoLengthWhy::Site, None, site));
    let spaces: Vec<_> = q.table::<ew_schema::LayoutSpace>().ids().collect();
    if spaces.is_empty() {
        out.extend(group(
            NoLengthWhy::NoLayout,
            None,
            records.iter().filter(missing).collect(),
        ));
    } else {
        let mut laid_by_route = std::collections::BTreeSet::new();
        for space in spaces {
            let of_cabinet = cabinet_wires(q, space);
            // The cabinet's wires without a length that Route lays, and those it cannot as an end's device has no
            // location (the cut list names the device).
            let of_why = |why: NoLengthWhy, k: &CabinetWire| match why {
                NoLengthWhy::NoLocation => matches!(k, CabinetWire::Unfinished(NoWay::NoLocation(_))),
                _ => *k == CabinetWire::Routed,
            };
            for why in [NoLengthWhy::NotLaid, NoLengthWhy::NoLocation] {
                let wires: std::collections::BTreeSet<_> = of_cabinet
                    .iter()
                    .filter(|(r, k)| of_why(why, k) && r.length == WireLength::Missing)
                    .map(|(r, _)| r.wire.id)
                    .collect();
                let these = records.iter().filter(|r| wires.contains(&r.wire.id)).collect();
                laid_by_route.extend(wires);
                out.extend(group(why, Some(cabinet_name(q, space)), these));
            }
        }
        let rest = records
            .iter()
            .filter(missing)
            .filter(|r| !laid_by_route.contains(&r.wire.id))
            .collect();
        out.extend(group(NoLengthWhy::NotLaid, None, rest));
    }
    let stale = records
        .iter()
        .filter(|r| matches!(r.length, WireLength::Stale { .. }))
        .collect();
    out.extend(group(NoLengthWhy::Stale, None, stale));
    out
}

/// `name` as a file's name: each of its words made safe for a file system ([`ew_format::sanitise`]), the
/// spaces between them kept, as the label files are named.
fn file_words(name: &str) -> String {
    name.split(' ')
        .map(ew_format::sanitise)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The file of the drawings of the project named `stem` (`SAMPLE-E V1.0`), in its language: "SAMPLE-E V1.0
/// drawings.pdf". The package's drawings and, of the whole set, Export PDF's proposed name.
fn drawings_file(q: &Q, stem: &str) -> String {
    in_file_words(q, &text!("package-drawings-file", stem.to_owned()))
}

/// The words `name` in the project's language, as a file's name.
fn in_file_words(q: &Q, name: &Text) -> String {
    file_words(&in_print_language(name, print_language(q).as_ref()))
}

/// The longest list of pages a file is named by; a longer one is named by its count, its first and its last page.
const PAGES_IN_NAME: usize = 40;

/// The file of the list of `kind` of the project named `stem` without its folder, in the project's language (`tag`):
/// "SAMPLE-E V1.0 Parts list.xlsx". The package's lists and Export list…'s proposed name.
fn list_file(stem: &str, kind: &str, tag: &str) -> String {
    let words = ew_reports::words::kind_name(kind, tag).unwrap_or_else(|| kind.to_owned());
    format!("{}.xlsx", file_words(&format!("{stem} {words}")))
}

/// The project's language as a tag of the text files (`nl-NL`), which names a list's file.
fn file_tag(q: &Q) -> String {
    ew_l10n::render::language_for(print_language(q).as_ref(), &crate::catalogue().tags()).to_owned()
}

impl Session {
    /// The project as its files name it, its revision with it: the drawings of two revisions never land on one name.
    pub(crate) fn file_stem(&self, q: &Q) -> String {
        let standing = self.revision_standing();
        drawing_and_revision(q, standing.as_ref().map(crate::RevisionStanding::label))
    }

    /// The file name Export PDF proposes for `pages`: the whole set as the package names it, "SAMPLE-E V1.0
    /// drawings.pdf", a part of it by its pages, "SAMPLE-E V1.0 pages 101-103 201.pdf".
    pub fn drawings_file_name(&self, pages: &PageSelection) -> String {
        let q = self.query();
        let stem = self.file_stem(&q);
        let order = q.get::<ew_derive::PageOrder>(());
        let picked = match pages.resolve(&order, q.sections()) {
            Ok(picked) if !picked.is_empty() && picked.len() < order.entries.len() => picked,
            _ => return drawings_file(&q, &stem),
        };
        let folio = |i: usize| order.entries[i].folio.clone();
        let runs: Vec<String> = picked
            .chunk_by(|a, b| a + 1 == *b)
            .map(|run| match run {
                [one] => folio(*one),
                _ => format!("{}-{}", folio(run[0]), folio(run[run.len() - 1])),
            })
            .collect();
        // A file's name takes no comma.
        let runs = runs.join(" ");
        let name = if picked.len() == 1 {
            text!("package-drawings-page", stem, runs)
        } else if runs.len() <= PAGES_IN_NAME {
            text!("package-drawings-pages", stem, runs)
        } else {
            let (first, last) = (folio(picked[0]), folio(picked[picked.len() - 1]));
            text!(
                "package-drawings-some",
                stem,
                picked.len().to_string(),
                first,
                last
            )
        };
        in_file_words(&q, &name)
    }

    /// The file name Export list… proposes for the list of the report block `block`: as the package names it,
    /// "SAMPLE-E V1.0 Parts list.xlsx", so that two lists never land on one name. `None` for a block without a report kind.
    pub fn list_file_name(&self, block: ew_ids::Uuid) -> Option<String> {
        let q = self.query();
        let ew_schema::ReportSource::Kind(kind) =
            &q.report_blocks().get(ew_ids::Id::from_uuid(block))?.source
        else {
            return None;
        };
        Some(list_file(&self.file_stem(&q), kind.name()?, &file_tag(&q)))
    }
}

/// `words` as a sentence: its first letter upper-case, a full stop at its end.
fn sentence(words: &str) -> String {
    let mut chars = words.chars();
    let first = chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default();
    format!("{first}{}.", chars.as_str())
}

/// The project as the package names it: the drawing's name with the revision's label (`SAMPLE-E V1.0`).
fn drawing_and_revision(q: &Q, revision: Option<&str>) -> String {
    match revision {
        Some(label) => format!("{} {label}", drawing_stem(q)),
        None => drawing_stem(q),
    }
}

impl Session {
    /// What the package of the project would hold and what stands in its way (doc 13-package §8.5): the revision, the
    /// release check's findings, per member what it holds or why it is not written and what it lacks, the wires without
    /// a length by why, the parties marked as personal data and the file's name. The dialog and `ew export package`
    /// read only this.
    pub fn package_plan(&self, ask: &PackageAsk) -> PackagePlan {
        let q = self.query();
        let lang = print_language(&q);
        // The revision as the status bar names it (`Session::revision_standing`): a release package carries its
        // release day where the revision has one; a package of an undated release is dated as a draft is.
        let standing = self.revision_standing();
        let revision = standing.as_ref().map(|s| s.label().to_owned());
        let (release, released) = match standing {
            Some(crate::RevisionStanding::Released { on, .. }) => (true, on),
            _ => (false, None),
        };
        let date = released.map_or_else(
            || ask.date.unwrap_or_else(|| crate::output::model_date(&q)),
            |d| PdfDate::ymd(d.year(), d.month(), d.day()),
        );
        let check = self.release_check(&q, &ask.integrity);
        // The release behind the project the rework list compares with: a release package's own revision is no change.
        let behind = self.rework_behind(revision.as_deref().filter(|_| release));
        let rework = behind.clone().flatten();
        let drilling_surfaces: std::cell::OnceCell<Vec<DrillingSurface>> = std::cell::OnceCell::new();
        let members = PackageMember::all()
            .into_iter()
            .filter(|m| m.optional())
            .filter(|m| *m != PackageMember::Rework || behind.is_some())
            .map(|m| {
                self.planned(&q, m, rework.as_ref(), &|| {
                    drilling_surfaces.get_or_init(|| self.drilling_surfaces(ew_derive::layout::Paper::A4))
                })
            })
            .collect();
        let personal = q
            .project()
            .parties
            .iter()
            .filter(|p| p.personal_data)
            .map(|p| ew_derive::text_in(&p.name, lang.as_ref()).to_owned())
            .collect();
        let name = drawing_and_revision(&q, revision.as_deref());
        let file = if release {
            text!("package-file-name", name, iso(date))
        } else {
            text!("package-file-name-draft", name, iso(date))
        };
        PackagePlan {
            release,
            released_on: released.map(|d| q.project().settings.formatting.date_format().format(d)),
            revision,
            check,
            members,
            rework,
            without_length: without_length(&q),
            personal,
            file_name: file_words(&in_print_language(&file, lang.as_ref())),
            date,
            undated: released.is_none() && ask.date.is_none() && {
                let m = &q.project().master;
                m.edited.or(m.created).is_none()
            },
        }
    }

    /// The release check of the snapshot `q` (doc 13-package §8.6): the project's release scheme in release mode with
    /// the evidence the release gate hands it, `integrity` among it.
    pub(crate) fn release_check(&self, q: &Q, integrity: &[checks::IntegrityItem]) -> checks::CheckReport {
        let scheme = checks::release_scheme_of(q);
        let evidence = checks::Evidence {
            integrity: integrity.to_vec(),
            merged: self.merge_evidence(),
            layout: self.layout_evidence(q, scheme, checks::CheckMode::Release),
        };
        checks::release_check(q, scheme, evidence)
    }

    /// The release behind the project that the package's rework list compares with (decision 31 of the M4 plan): the
    /// newest release whose archive is found beside the project other than `own` (a release package's own revision),
    /// as its archive and its label; `Some(None)` where a release is behind the project but its archive is not found;
    /// `None` without a release behind it, where the package is as it was before the member was offered. The releases
    /// are those the rework list reads ([`Session::rework_releases`], [`Session::why_no_release`]), `own` left out of
    /// both: the first release's own package has none behind it, whether its archive is there or not.
    fn rework_behind(&self, own: Option<&str>) -> Option<Option<(std::path::PathBuf, String)>> {
        let mut missing = false;
        for r in self
            .released()
            .into_iter()
            .filter(|r| Some(r.label.as_str()) != own)
        {
            match self.release_archive(r.revision) {
                Ok(archive) => return Some(Some((archive, r.label))),
                Err(crate::ReworkError::NotReleased(_)) => {}
                Err(_) => missing = true,
            }
        }
        missing.then_some(None)
    }

    /// The member `m` as the package would hold it; the rework list against `rework` ([`PackagePlan::rework`]).
    fn planned<'a>(
        &self,
        q: &Q,
        m: PackageMember,
        rework: Option<&(std::path::PathBuf, String)>,
        surfaces: &dyn Fn() -> &'a [DrillingSurface],
    ) -> PlannedMember {
        let mut lacks = Vec::new();
        let (holds, why_not) = match m {
            PackageMember::Contents | PackageMember::Pages => (Some(text!("package-holds-pages")), None),
            PackageMember::List(kind) => match self.list_holds(q, kind, surfaces) {
                Ok(holds) => {
                    if kind == "wire_list" {
                        lacks = wire_list_lacks(q);
                    }
                    (Some(holds), None)
                }
                Err(why) => (None, Some(why)),
            },
            PackageMember::Labels => match self.label_files(&LabelScope::All, None, None) {
                Ok(files) if !files.is_empty() => {
                    let labels: usize = files.iter().map(|f| f.count).sum();
                    for f in files.iter().filter(|f| f.marker_part.is_none()) {
                        lacks.push(PackageLack::stock(text!(
                            "package-lacks-marker",
                            crate::label_set_text(f.set),
                            marks_words(f.set)
                        )));
                    }
                    let markers = ew_derive::consumable_rows(q)
                        .markers
                        .iter()
                        .filter_map(|m| m.part)
                        .collect::<Vec<_>>();
                    lacks.extend(part_lacks(q, markers.into_iter(), &[PartFeature::MarkerFit]));
                    (
                        Some(counted2(key!("package-holds-labels"), files.len(), labels)),
                        None,
                    )
                }
                Ok(_) => (None, Some(text!("package-no-labels"))),
                Err(e) => (None, Some(label_refusal(&e))),
            },
            PackageMember::Drilling => {
                let surfaces = surfaces();
                if surfaces.is_empty() {
                    (None, Some(text!("package-no-holes")))
                } else {
                    (
                        Some(counted(key!("package-holds-drilling"), surfaces.len())),
                        None,
                    )
                }
            }
            // The work since the release behind the project and the labels of its change.
            PackageMember::Rework => match rework {
                None => (None, Some(text!("package-no-rework"))),
                Some((archive, since)) => {
                    let base = crate::ReworkBase::File(archive.clone());
                    let rows = self
                        .rework(&base)
                        .map(|r| r.counts.iter().map(|(_, n)| n).sum::<usize>());
                    let labels = self.label_files(&LabelScope::Changes(base), None, None);
                    match (rows, labels) {
                        (Ok(0), Ok(_)) => (None, Some(text!("package-rework-nothing", since.clone()))),
                        (Ok(rows), Ok(files)) => {
                            let labels = files.iter().map(|f| f.count).sum();
                            let holds = counted2(key!("package-holds-rework"), rows, labels);
                            (Some(holds.with("since", since.clone())), None)
                        }
                        _ => (None, Some(text!("package-no-rework"))),
                    }
                }
            },
        };
        PlannedMember {
            member: m,
            holds,
            why_not,
            form: m.form(q),
            lacks,
        }
    }

    /// What the workshop list `kind` holds, in words ("54 wires, 2 bridges"; "3 strips"; "3 surfaces, 20 holes"), else
    /// its rows; `Err` with why it is not written, for a list without rows.
    fn list_holds<'a>(
        &self,
        q: &Q,
        kind: &str,
        surfaces: &dyn Fn() -> &'a [DrillingSurface],
    ) -> Result<Text, Text> {
        use ew_schema::ReportKind as K;
        let kind = K::from_name(kind);
        let set = kind.as_ref().and_then(|k| crate::output::rows::file_rows(q, k));
        let rows = set.as_ref().map_or(0, |set| set.rows.len());
        if rows == 0 {
            return Err(if kind == Some(K::HoleTable) {
                text!("package-no-holes")
            } else {
                text!("package-no-rows")
            });
        }
        // A list with typed rows, or without some that a person left out, counts the rows it holds.
        let rows = set.as_ref().map_or(0, ew_reports::RowSet::data_rows);
        let made = kind.filter(|k| ew_reports::project_rows(q, k, None) == set);
        Ok(match made {
            Some(K::WireList) => counted2(
                key!("package-holds-wire-list"),
                q.get::<WireRecordSet>(()).iter().filter(|r| r.laid()).count(),
                ew_reports::kinds::bridge_count(q),
            ),
            Some(K::AssemblyList) => {
                // Where each device goes, by its rails' blocks (doc 13 §6.1), and the strips; a project without a
                // layout has no rail, and the list holds its strips alone.
                let strips = q
                    .devices()
                    .iter()
                    .filter(|(id, d)| d.aspects.strip.is_some() && ew_derive::is_fitted(q, *id))
                    .count();
                let rails = q
                    .table::<ew_schema::Carrier>()
                    .iter()
                    .filter(|(_, c)| c.kind == ew_schema::CarrierKind::Rail)
                    .count();
                if rails == 0 {
                    counted(key!("package-holds-assembly-list"), strips)
                } else {
                    counted2(key!("package-holds-assembly-rails"), rails, strips)
                }
            }
            Some(K::HoleTable) => {
                let surfaces = surfaces();
                let holes: usize = surfaces.iter().map(|s| s.holes).sum();
                counted2(key!("package-holds-hole-table"), surfaces.len(), holes)
            }
            Some(K::CutList) => text!("package-holds-cut-list"),
            Some(K::Consumables) => text!("package-holds-consumables"),
            _ => counted(key!("package-holds-rows"), rows),
        })
    }

    /// The package of the current snapshot as a job using an already-computed [`PackagePlan`] (avoids
    /// computing `package_plan` twice when the caller already planned it).
    ///
    /// # Errors
    ///
    /// [`PackageError::Refused`] with the errors.
    pub fn package_job_with_plan(
        &self,
        ask: &PackageAsk,
        plan: PackagePlan,
    ) -> Result<PackageJob, PackageError> {
        if plan.refused() {
            return Err(PackageError::Refused(
                plan.errors().into_iter().cloned().collect(),
            ));
        }
        Ok(PackageJob {
            model: self.world().model,
            ask: ask.clone(),
            plan,
        })
    }

    /// The package of the current snapshot as a job (doc 13-package §8.4): the snapshot and its assets cross to the
    /// job's thread, where [`PackageJob::run`] makes it. A release package with an open error of the release check is
    /// refused before anything is made.
    ///
    /// # Errors
    ///
    /// [`PackageError::Refused`] with the errors.
    pub fn package_job(&self, ask: &PackageAsk) -> Result<PackageJob, PackageError> {
        let plan = self.package_plan(ask);
        self.package_job_with_plan(ask, plan)
    }
}

/// What a label set marks, in words ("cables"), for the line that says its stock has no marker part for it.
fn marks_words(set: LabelSet) -> Text {
    match set {
        LabelSet::WireMarkers => text!("package-marks-wires"),
        LabelSet::TerminalMarkers => text!("package-marks-terminals"),
        LabelSet::StripMarkers => text!("package-marks-strips"),
        LabelSet::CableMarkers => text!("package-marks-cables"),
        LabelSet::DeviceLabels => text!("package-marks-devices"),
        LabelSet::TubeMarkers => text!("package-marks-tubes"),
        LabelSet::Plates => text!("package-marks-plates"),
    }
}

/// The package of a snapshot, made on another thread ([`Session::package_job`]): the model with its assets, what was
/// asked and the plan it was asked on. It is `Send`; the `Session` is not.
pub struct PackageJob {
    model: ew_model::Model,
    ask: PackageAsk,
    plan: PackagePlan,
}

/// The package job crosses to its thread: checked at compile time.
const _: () = {
    const fn send<T: Send>() {}
    send::<PackageJob>();
};

impl std::fmt::Debug for PackageJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PackageJob")
            .field("ask", &self.ask)
            .field("file_name", &self.plan.file_name)
            .finish_non_exhaustive()
    }
}

/// One entry of the package before it is written.
struct Entry {
    path: String,
    kind: &'static str,
    bytes: Vec<u8>,
    /// What it is for, as Contents says it.
    about: String,
}

impl PackageJob {
    /// The plan the job was made on.
    pub fn plan(&self) -> &PackagePlan {
        &self.plan
    }

    /// Makes the package on the calling thread (the job's): a scratch session over the snapshot (Without personal data:
    /// with the personal parties' names and addresses emptied, never saved), then each member from the export that
    /// exists for it, Contents and the manifest from the one list of written members, and the ZIP of them in byte order
    /// of their paths. Writes no file.
    ///
    /// # Errors
    ///
    /// [`PackageError::Member`] when an export fails; [`PackageError::Cancelled`] at a checkpoint after a cancel.
    pub fn run(self, ctl: Option<&ew_jobs::JobCtl>) -> Result<Package, PackageError> {
        let model = if self.ask.omit_personal {
            without_personal(self.model)?
        } else {
            self.model
        };
        let s = Session::new(model, crate::SessionOptions::default());
        let checkpoint = |what: &'static str| -> Result<(), PackageError> {
            match ctl {
                Some(ctl) => ctl.checkpoint(what).map_err(|_| PackageError::Cancelled),
                None => Ok(()),
            }
        };
        let plan = &self.plan;
        let q = s.query();
        let lang = print_language(&q);
        let words = |t: &Text| in_print_language(t, lang.as_ref());
        // The project's language as a tag of the text files, which names a list's file.
        let tag = file_tag(&q);
        let left_out = |m: PackageMember| self.ask.leave_out.contains(&m);
        let mut entries: Vec<Entry> = Vec::new();
        // The labels the label files hold, which Contents counts.
        let mut labels = 0;
        let stem = drawing_and_revision(&q, plan.revision.as_deref());
        // The drawings: the print set of every page at 100 % on its own sheet, a draft's pages with the mark.
        if !left_out(PackageMember::Pages) {
            let mark = plan.draft().then(|| {
                words(&match &plan.revision {
                    Some(label) => text!("package-draft-mark", label.clone()),
                    None => text!("package-draft-mark-none"),
                })
            });
            let options = PrintOptions {
                date: Some(plan.date),
                ..PrintOptions::default()
            };
            let set = print_set_hooked(&q, &options, &s.export_assets(), ctl, mark.as_deref()).map_err(
                |h| match h {
                    crate::output::Halt::Cancelled => PackageError::Cancelled,
                    crate::output::Halt::Output(e) => {
                        PackageError::member(crate::output::output_refusal(&e), &e)
                    }
                },
            )?;
            entries.push(Entry {
                path: drawings_file(&q, &stem),
                kind: PackageMember::Pages.key(),
                bytes: set.pdf,
                about: words(&text!("package-about-pages")),
            });
        }
        // The workshop lists, each as Export list… writes it: the columns its page prints, for people.
        let date = s.workbook_meta(Some(plan.date)).date;
        for m in &plan.members {
            let PackageMember::List(kind) = m.member else {
                continue;
            };
            if left_out(m.member) || m.holds.is_none() {
                continue;
            }
            checkpoint("list")?;
            let file = list_output(
                &q,
                &RowExport::Kind(kind.to_owned()),
                None,
                &ListFormat::Xlsx(date),
            )
            .map_err(|e| PackageError::member(crate::output::rows_refusal(&e), &e))?;
            let RowsOutput::Xlsx(bytes) = file.output else {
                continue;
            };
            let folder = m.member.folder(lang.as_ref()).unwrap_or_default();
            entries.push(Entry {
                path: format!("{folder}/{}", list_file(&stem, kind, &tag)),
                kind: m.member.key(),
                bytes,
                about: sentence(&m.holds.as_ref().map_or_else(|| m.member.words(&tag), words)),
            });
        }
        // The label files, in the form of the label file's profile.
        if !left_out(PackageMember::Labels) {
            checkpoint("labels")?;
            let files = s
                .label_files(&LabelScope::All, None, Some(plan.date))
                .map_err(|e| label_failure(&e))?;
            let folder = PackageMember::Labels.folder(lang.as_ref()).unwrap_or_default();
            labels = files.iter().map(|f| f.count).sum();
            for f in files {
                let about = label_file_about(&q, &f, lang.as_ref());
                entries.push(Entry {
                    path: format!("{folder}/{}", f.name),
                    kind: PackageMember::Labels.key(),
                    bytes: f.bytes,
                    about: words(&about),
                });
            }
        }
        // The drawings for drilling: per surface with holes its template on A4 and its DXF.
        if !left_out(PackageMember::Drilling) {
            checkpoint("drilling")?;
            let paper = ew_derive::layout::Paper::A4;
            let surfaces = s.drilling_surfaces(paper);
            let ask = DrillingAsk {
                surfaces: surfaces.iter().map(|d| d.surface).collect(),
                paper,
                template: true,
                dxf: true,
                date: Some(plan.date),
            };
            let files = (s.drilling_files(&ask))
                .map_err(|e| PackageError::member(crate::output::pdf_refusal(&e), &e))?;
            let folder = PackageMember::Drilling.folder(lang.as_ref()).unwrap_or_default();
            // Per surface its DXF, then its template, in the surfaces' order.
            for (f, d) in files.into_iter().zip(surfaces.iter().flat_map(|d| [d, d])) {
                let about = if f.name.ends_with(".dxf") {
                    counted(key!("package-about-dxf"), d.holes)
                } else {
                    counted2(key!("package-about-template"), d.holes, d.sheets)
                };
                entries.push(Entry {
                    path: format!("{folder}/{}", f.name),
                    kind: PackageMember::Drilling.key(),
                    bytes: f.bytes,
                    about: words(&about),
                });
            }
        }
        // The rework list since the release behind the project, with the lists, and the label files of its change, with
        // the label files: each named for the change (doc 13-package §8.2).
        let offered = plan
            .members
            .iter()
            .any(|m| m.member == PackageMember::Rework && m.holds.is_some());
        // The release it compares with and the rework list's path, which Contents names first.
        let mut built: Option<(String, String)> = None;
        // The labels the label files of the change hold, which Contents counts apart from the whole files'.
        let mut changed = 0;
        if let (Some((archive, since)), true, false) =
            (&plan.rework, offered, left_out(PackageMember::Rework))
        {
            checkpoint("rework")?;
            let base = crate::ReworkBase::File(archive.clone());
            let rework = s
                .rework(&base)
                .map_err(|e| PackageError::member(text!("package-rework-failed"), &e))?;
            let rows: usize = rework.counts.iter().map(|(_, n)| n).sum();
            let folder = PackageMember::Rework.folder(lang.as_ref()).unwrap_or_default();
            let name = words(&text!("package-rework-file", drawing_stem(&q), since.clone()));
            let path = format!("{folder}/{}.xlsx", file_words(&name));
            built = Some((since.clone(), path.clone()));
            entries.push(Entry {
                path,
                kind: PackageMember::Rework.key(),
                bytes: s
                    .rework_xlsx(&rework, Some(plan.date))
                    .map_err(|e| PackageError::member(crate::output::xlsx_refusal(&e), &e))?,
                about: words(&counted(key!("package-about-rework"), rows).with("since", since.clone())),
            });
            let files = s
                .label_files(&LabelScope::Changes(base), None, Some(plan.date))
                .map_err(|e| label_failure(&e))?;
            let folder = PackageMember::Labels.folder(lang.as_ref()).unwrap_or_default();
            for f in files {
                changed += f.count;
                let about =
                    counted(key!("package-about-rework-labels"), f.count).with("since", since.clone());
                entries.push(Entry {
                    path: format!("{folder}/{}", f.name),
                    kind: PackageMember::Rework.key(),
                    bytes: f.bytes,
                    about: words(&about),
                });
            }
        }
        checkpoint("written")?;
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        let contents = Entry {
            path: words(&text!("package-contents-file")),
            kind: PackageMember::Contents.key(),
            bytes: contents_txt(
                &q,
                plan,
                &entries,
                (labels, changed),
                built.as_ref(),
                lang.as_ref(),
            )
            .into_bytes(),
            about: String::new(),
        };
        let mut members: Vec<&Entry> = entries.iter().chain(std::iter::once(&contents)).collect();
        members.sort_by(|a, b| a.path.cmp(&b.path));
        let manifest = manifest_json(&q, plan, &members, self.ask.omit_personal, lang.as_ref());
        let mut zip: Vec<(&str, ew_zip::Method, &[u8])> = members
            .iter()
            .map(|e| (e.path.as_str(), ew_zip::Method::Deflated, e.bytes.as_slice()))
            .collect();
        zip.push(("manifest.json", ew_zip::Method::Deflated, manifest.as_bytes()));
        zip.sort_by(|a, b| a.0.cmp(b.0));
        let bytes =
            ew_zip::write(&zip).map_err(|e| PackageError::member(crate::output::zip_refusal(&e), &e))?;
        Ok(Package {
            paths: zip.iter().map(|(p, _, _)| (*p).to_owned()).collect(),
            bytes,
        })
    }
}

/// The label files' failure as a member's failure ([`label_refusal`]).
fn label_failure(e: &crate::LabelError) -> PackageError {
    PackageError::member(label_refusal(e), e)
}

/// The label files' failure in words: a workbook the writer refuses, or a rework list that could not be made. The
/// rework list's own sentences point at its Archive file… button, which the package has not: the package says the
/// archive does not read and where the reason stands.
fn label_refusal(e: &crate::LabelError) -> Text {
    match e {
        crate::LabelError::Xlsx(x) => crate::output::xlsx_refusal(x),
        crate::LabelError::Rework(_) => text!("package-rework-failed"),
    }
}

/// The model `m` with the personal data of each party marked as personal data left out (doc 13-package §8.7): every
/// member of the project's record that [`ew_schema::PERSONAL_DATA_FIELDS`] names, removed where the array element on
/// its path is marked (`personal_data`). It is no edit of the project: the project's row is replaced in the copy alone,
/// with no command, so no normaliser runs (no revision opens, no date is stamped) and nothing is saved.
///
/// # Errors
///
/// [`PackageError::Member`] when the record without them does not read back or the model refuses the row.
fn without_personal(m: ew_model::Model) -> Result<ew_model::Model, PackageError> {
    let failed = |e: &dyn std::fmt::Display| PackageError::unworded(e);
    let before = std::sync::Arc::clone(Q::new(&m).project());
    let mut value = serde_json::to_value(&*before).map_err(|e| failed(&e))?;
    let mut changed = false;
    for (kind, path) in ew_schema::PERSONAL_DATA_FIELDS {
        if *kind == ew_schema::Kind::Project {
            changed |= leave_out(&mut value, &path.split('.').collect::<Vec<_>>());
        }
    }
    if !changed {
        return Ok(m);
    }
    let after: ew_schema::Project =
        serde_json::from_value(value).map_err(|e| failed(&crate::serde_error_text(&e).english()))?;
    let op = ew_model::Op::update(
        ew_model::AnyRow::Project(before),
        ew_model::AnyRow::Project(std::sync::Arc::new(after)),
    );
    let rev = ew_model::Rev(m.rev().0 + 1);
    m.apply_with(&[op], rev, &ew_model::ApplyOptions::default())
        .map_err(|e| failed(&e))
}

/// Removes the member at `path` (`parties[]`, `name`) of `value`, walking into the elements of an array (`a[]`) that are
/// marked as personal data; whether it removed one.
fn leave_out(value: &mut serde_json::Value, path: &[&str]) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return false;
    };
    let Some(o) = value.as_object_mut() else {
        return false;
    };
    match (first.strip_suffix("[]"), rest.is_empty()) {
        (Some(array), _) => o
            .get_mut(array)
            .and_then(serde_json::Value::as_array_mut)
            .is_some_and(|items| {
                items
                    .iter_mut()
                    .filter(|e| e.get("personal_data").and_then(serde_json::Value::as_bool) == Some(true))
                    .fold(false, |done, e| leave_out(e, rest) | done)
            }),
        (None, true) => o.remove(*first).is_some(),
        (None, false) => o.get_mut(*first).is_some_and(|v| leave_out(v, rest)),
    }
}

/// What a label file holds, as Contents says it (doc 13-package §8.2): its labels, the marker they are printed on with
/// the marker part's own description and the lines and characters its marker section gives ("84 labels on
/// EW-GEN-MRK-1, Wire marker, 2 lines of 12 characters"; "on EW-GEN-MRK-2, Terminal marker for 5.2 mm terminals, 1 line
/// of 4 characters"), where a label of its set goes (`ew_derive::text::label_goes`), and how many of its texts do not
/// fit the marker part where any do (the labels' own `fits`, which the labels list's Note reads).
fn label_file_about(q: &Q, f: &crate::labels::LabelFile, lang: Option<&LangTag>) -> Text {
    let tag = ew_l10n::render::language_for(lang, &crate::catalogue().tags()).to_owned();
    let part = f.marker_part.as_ref().and_then(|number| {
        let (_, c) = q
            .parts()
            .iter()
            .find(|(_, c)| c.item.part_number.as_str() == number)?;
        let description = ew_derive::text_in(&c.item.description, lang).to_owned();
        let size = c
            .item
            .sections
            .marker
            .as_ref()
            .and_then(|m| Some((m.lines?, m.chars?)))
            .map(|(lines, chars)| {
                counted(key!("package-marker-size"), usize::from(lines))
                    .with("chars", if chars == 1 { "one" } else { "many" })
                    .with("c", chars.to_string())
            })
            // The starter markers' descriptions say their size in the same words: said once.
            .filter(|size| !description.contains(&crate::catalogue().text_or_english(size, &tag)));
        let what: Vec<ew_l10n::TextArg> = (!description.is_empty())
            .then(|| description.into())
            .into_iter()
            .chain(size.map(Into::into))
            .collect();
        Some(what)
    });
    let comma = || Text::bare(ew_l10n::TextArg::Plain(", ".to_owned()));
    let held = match (&f.marker_part, part) {
        (Some(number), Some(what)) if what.is_empty() => {
            counted(key!("package-about-labels-on-bare"), f.count).with("part", number.clone())
        }
        (Some(number), Some(what)) => counted(key!("package-about-labels-on"), f.count)
            .with("part", number.clone())
            .with("what", Text::bare(ew_l10n::List::new(what, comma(), comma()))),
        (Some(_), None) => counted(key!("package-about-labels"), f.count),
        (None, _) => counted(key!("package-about-labels-no-part"), f.count),
    };
    let goes = ew_derive::text::label_goes(q, f.set);
    match f.misfits.len() {
        0 => text!("package-about-label-file", held, goes),
        n => text!(
            "package-about-label-file-misfits",
            held,
            goes,
            counted(key!("package-about-label-misfits"), n)
        ),
    }
}

/// The label files' columns as the export profile names them, each with what it holds, in the project's language: the
/// names stay those the label program reads (doc 13 §5.4), so the sentence says in words what each is ("Copies (how
/// many to print)").
fn label_columns_sentence(q: &Q) -> Text {
    use ew_derive::LabelColumn as C;
    let columns: Vec<ew_l10n::TextArg> = ew_derive::label_profile(q)
        .columns
        .iter()
        .filter_map(|c| {
            let holds = match C::parse(&c.key)? {
                C::Set => text!("label-column-holds-set"),
                C::For => text!("label-column-holds-for"),
                C::Text1 => text!("label-column-holds-line", "1"),
                C::Text2 => text!("label-column-holds-line", "2"),
                C::Text3 => text!("label-column-holds-line", "3"),
                C::Copies => text!("label-column-holds-copies"),
                C::MarkerPart => text!("label-column-holds-marker"),
                C::Note => text!("label-column-holds-note"),
            };
            Some(text!("package-label-column", c.heading.clone(), holds).into())
        })
        .collect();
    let comma = || Text::bare(ew_l10n::TextArg::Plain(", ".to_owned()));
    text!(
        "package-about-label-columns",
        Text::bare(ew_l10n::List::new(columns, comma(), comma()))
    )
}

/// Which cabinet the package builds and what lies elsewhere, from the locations (doc 13-package §8.2): the cabinets of
/// the layout ("+CAB", "+CAB and +UP"), and per other location the devices with a part (on the parts list and in the
/// label files) that the cabinets' fitter does not fit ("the devices of +FLD (-103M1, -104B1)"): a location of no
/// cabinet of the layout, which may be the field or a cabinet not laid out, so the line says only that they are not
/// fitted in it; `None` for a project without a layout.
fn builds_line(q: &Q) -> Option<Text> {
    use std::collections::BTreeMap;
    let mut spaces: Vec<ew_ids::Id<ew_schema::LayoutSpace>> =
        q.table::<ew_schema::LayoutSpace>().ids().collect();
    if spaces.is_empty() {
        return None;
    }
    spaces.sort();
    let count = spaces.len();
    let cabinets = Text::bare(ew_l10n::List::new(
        spaces
            .iter()
            .map(|s| ew_l10n::TextArg::Plain(ew_derive::layout::cabinet_name(q, *s)))
            .collect(),
        ew_derive::text!("part-fields-between"),
        ew_derive::text!("part-fields-and"),
    ));
    // By the location in natural order; the devices on the machine, whose location does not name their place, last.
    type Tags = Vec<(ew_mltext::NaturalKey, String)>;
    let mut elsewhere: BTreeMap<(bool, ew_mltext::NaturalKey), (Option<String>, Tags)> = BTreeMap::new();
    for (id, d) in q.devices().iter() {
        if d.parts.is_empty() || !ew_derive::is_fitted(q, id) {
            continue;
        }
        use ew_derive::layout::Elsewhere;
        let place = match ew_derive::layout::fitted_elsewhere(q, id) {
            Some(Elsewhere::In(location)) => Some(ew_derive::layout::location_text(q, location)),
            Some(Elsewhere::OnMachine) => None,
            None => continue,
        };
        let tag = ew_derive::short_tag(q, id);
        let key = ew_mltext::natural_key(place.as_deref().unwrap_or_default());
        elsewhere
            .entry((place.is_none(), key))
            .or_insert_with(|| (place, Vec::new()))
            .1
            .push((ew_mltext::natural_key(&tag), tag));
    }
    if elsewhere.is_empty() {
        return Some(text!("package-contents-builds", cabinets));
    }
    let places: Vec<ew_l10n::TextArg> = elsewhere
        .into_values()
        .map(|(place, mut tags)| {
            tags.sort();
            let tags: Vec<String> = tags.into_iter().map(|(_, t)| t).collect();
            let tags = tags.join(", ");
            match place {
                Some(place) => text!("package-contents-elsewhere-in", place, tags).into(),
                None => text!("package-contents-on-machine", tags).into(),
            }
        })
        .collect();
    let between = || Text::bare(ew_l10n::TextArg::Plain("; ".to_owned()));
    Some(
        counted(key!("package-contents-builds-elsewhere"), count)
            .with("cabinets", cabinets)
            .with(
                "elsewhere",
                Text::bare(ew_l10n::List::new(places, between(), between())),
            ),
    )
}

/// Contents.txt (doc 13-package §8.2): what the package is for (for a built cabinet first that the work since the
/// release `rework` names is its rework list at that path), the revision, whether it is a draft and why, what stood in
/// the release check, how many wires have no length and why, and each file with what it is for; UTF-8 with a
/// byte-order mark and CR LF, in the project's language. `labels` counts the labels of the whole label files and those
/// of the change's, which the Labels folder's line names apart.
fn contents_txt(
    q: &Q,
    plan: &PackagePlan,
    entries: &[Entry],
    labels: (usize, usize),
    rework: Option<&(String, String)>,
    lang: Option<&LangTag>,
) -> String {
    let words = |t: &Text| in_print_language(t, lang);
    // A measured value in a sentence takes the mark the lists print it with.
    let comma = ew_derive::text::writes_comma(q, lang);
    let sized = |t: &Text| {
        words(&t.with_measured(&|s| match comma {
            true => ew_l10n::render::decimal_with_comma(s),
            false => s.to_owned(),
        }))
    };
    let m = &q.project().master;
    let head: Vec<String> = [
        Some(drawing_stem(q)),
        Some(ew_derive::text_in(&m.document_title, lang).to_owned()),
        Some(ew_derive::text_in(&m.description, lang).to_owned()),
    ]
    .into_iter()
    .flatten()
    .filter(|s| !s.trim().is_empty())
    .collect();
    let mut lines: Vec<String> = vec![head.join(" · ")];
    let date = iso(plan.date);
    lines.push(words(&match (&plan.revision, plan.draft()) {
        (Some(label), true) if plan.undated => text!("package-contents-undated", label.clone()),
        (None, _) if plan.undated => text!("package-contents-undated-none"),
        (Some(label), false) if plan.released_on.is_some() => {
            text!("package-contents-released-on", label.clone(), date)
        }
        (Some(label), false) => text!("package-contents-released-undated", label.clone()),
        (Some(label), true) => text!("package-contents-made-on", label.clone(), date),
        (None, _) => text!("package-contents-made-on-none", date),
    }));
    lines.push(String::new());
    if let Some((since, path)) = rework {
        lines.push(words(&text!(
            "package-contents-rework",
            since.clone(),
            path.clone()
        )));
        lines.push(String::new());
    }
    lines.push(words(&match (&plan.revision, plan.draft()) {
        (Some(label), true) => text!(
            "package-contents-draft",
            label.clone(),
            words(&text!("package-draft-mark", label.clone()))
        ),
        (None, _) => text!(
            "package-contents-draft-none",
            words(&text!("package-draft-mark-none"))
        ),
        (Some(_), false) => text!("package-contents-release"),
    }));
    lines.push(String::new());
    if let Some(builds) = builds_line(q) {
        lines.push(words(&builds));
        lines.push(String::new());
    }
    let findings = plan.findings();
    if findings.is_empty() {
        lines.push(words(&text!("package-contents-ready")));
    } else {
        lines.push(words(&counted(key!("package-contents-stood"), findings.len())));
        // Each by what it is and what it is about: its message, which tells the designer what to do at the window,
        // stays in the check and the package dialog, where he reads it.
        let tag = ew_l10n::render::language_for(lang, checks::messages::LANGUAGES);
        for f in findings {
            let title = checks::messages::title(f.rule, tag).unwrap_or_else(|| checks::render(f, tag));
            let subject = f.subject_in(tag);
            let what = if subject.is_empty() {
                title
            } else {
                format!("{title}: {subject}")
            };
            lines.push(format!(
                "  {} {}: {what}",
                f.rule,
                ew_reports::words::text(&ew_reports::words::severity(f.severity), lang),
            ));
        }
    }
    lines.push(String::new());
    for n in &plan.without_length {
        lines.push(words(&text!(
            "package-contents-no-length",
            n.for_fitter(),
            n.numbers.join(", ")
        )));
    }
    lines.push(words(&if plan.without_length.is_empty() {
        text!("package-contents-every-length")
    } else {
        text!("package-contents-other-lengths")
    }));
    lines.push(String::new());
    // What the files lack of part data, as the dialog names it under each member.
    let lacks: Vec<&Text> = plan
        .members
        .iter()
        .flat_map(|m| &m.lacks)
        .map(|l| &l.text)
        .collect();
    if !lacks.is_empty() {
        lines.push(words(&text!("package-contents-lacks")));
        lines.extend(lacks.into_iter().map(|l| format!("  {}", sized(l))));
        lines.push(String::new());
    }
    // How to read the papers, as the wire list's first page says it (doc 13 §3.1); Contents prints no marker.
    let heading = ew_derive::project_heading(q);
    let notes = ew_reports::kinds::reading_notes(q, false, &ew_derive::list_names(q, &heading));
    if let Some((head, rest)) = notes.split_first() {
        lines.push(sized(head));
        lines.extend(rest.iter().map(|n| format!("  {}", sized(n))));
        lines.push(String::new());
    }
    lines.push(words(&text!("package-contents-what")));
    lines.push(String::new());
    // Each file with what it is for, in the members' order (the drawings, the lists, the label files, the drawings for
    // drilling), the files of a folder under its line, a folder where its first member stands (the rework list with the
    // lists, the labels of its change with the label files), the manifest last.
    let order = PackageMember::all();
    let at = |e: &Entry| order.iter().position(|m| m.key() == e.kind).unwrap_or(usize::MAX);
    let dir_of = |e: &Entry| e.path.split_once('/').map(|(d, _)| d.to_owned());
    let rank = |e: &Entry| match dir_of(e) {
        Some(d) => (entries.iter().filter(|x| dir_of(x).as_ref() == Some(&d)))
            .map(at)
            .min()
            .unwrap_or(usize::MAX),
        None => at(e),
    };
    let mut listed: Vec<&Entry> = entries.iter().collect();
    listed.sort_by(|a, b| (rank(a), at(a), &a.path).cmp(&(rank(b), at(b), &b.path)));
    let folder_of = |m: PackageMember| m.folder(lang).unwrap_or_default();
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut folder: Option<&str> = None;
    for e in listed {
        match e.path.split_once('/') {
            Some((dir, name)) => {
                if folder != Some(dir) {
                    let about = if dir == folder_of(PackageMember::Labels) {
                        // The whole files' labels and the change's apart, each named; one count where one is none.
                        (match (labels, rework) {
                            ((whole, changed), Some((since, _))) if whole > 0 && changed > 0 => words(
                                &counted2(key!("package-about-labels-folder-change"), whole, changed)
                                    .with("since", since.clone()),
                            ),
                            ((whole, changed), _) => {
                                words(&counted(key!("package-about-labels-folder"), whole + changed))
                            }
                        }) + " "
                            + &words(&label_columns_sentence(q))
                    } else if dir == folder_of(PackageMember::Drilling) {
                        words(&text!("package-about-drilling-folder"))
                    } else {
                        words(&text!("package-about-lists-folder"))
                    };
                    rows.push((format!("  {dir}/"), about));
                    folder = Some(dir);
                }
                rows.push((format!("    {name}"), e.about.clone()));
            }
            None => {
                folder = None;
                rows.push((format!("  {}", e.path), e.about.clone()));
            }
        }
    }
    rows.push((
        "  manifest.json".to_owned(),
        words(&text!("package-about-manifest")),
    ));
    let width = rows.iter().map(|(p, _)| p.chars().count()).max().unwrap_or(0) + 2;
    for (path, about) in rows {
        let pad = width - path.chars().count();
        lines.push(format!("{path}{}{about}", " ".repeat(pad)));
    }
    lines.push(String::new());
    lines.push(words(&text!(
        "package-contents-made-by",
        env!("CARGO_PKG_VERSION")
    )));
    let mut out = String::from("\u{feff}");
    for l in lines {
        out.push_str(l.trim_end());
        out.push_str("\r\n");
    }
    out
}

/// The manifest's members in the order doc 13-package §8.3 gives them.
#[derive(Serialize)]
struct Manifest<'a> {
    format: &'static str,
    made_by: String,
    date: String,
    project: ManifestProject,
    revision: ManifestRevision,
    draft: bool,
    personal_data: &'static str,
    findings: Vec<ManifestFinding>,
    members: Vec<ManifestMember<'a>>,
}

#[derive(Serialize)]
struct ManifestProject {
    id: String,
    drawing: String,
    description: String,
}

#[derive(Serialize)]
struct ManifestRevision {
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    released_on: Option<String>,
}

#[derive(Serialize)]
struct ManifestFinding {
    rule: &'static str,
    severity: &'static str,
    message: String,
}

#[derive(Serialize)]
struct ManifestMember<'a> {
    path: &'a str,
    kind: &'static str,
    bytes: usize,
    sha256: String,
}

/// manifest.json (doc 13-package §8.3): UTF-8 JSON, two spaces deep, every other entry with its kind, size and SHA-256.
fn manifest_json(
    q: &Q,
    plan: &PackagePlan,
    members: &[&Entry],
    omit_personal: bool,
    lang: Option<&LangTag>,
) -> String {
    let tag = ew_l10n::render::language_for(lang, checks::messages::LANGUAGES);
    let m = Manifest {
        format: "elektrawatt-package/1",
        made_by: format!("ElektraWatt {}", env!("CARGO_PKG_VERSION")),
        date: iso(plan.date),
        project: ManifestProject {
            id: q.project().id.to_string(),
            drawing: drawing_stem(q),
            description: ew_derive::text_in(&q.project().master.description, lang).to_owned(),
        },
        revision: ManifestRevision {
            label: plan.revision.clone(),
            state: if plan.draft() { "open" } else { "released" },
            released_on: plan.released_on.is_some().then(|| iso(plan.date)),
        },
        draft: plan.draft(),
        personal_data: if omit_personal { "left_out" } else { "kept" },
        findings: plan
            .findings()
            .into_iter()
            .map(|f| ManifestFinding {
                rule: f.rule,
                severity: f.severity.name(),
                message: checks::render(f, tag),
            })
            .collect(),
        members: members
            .iter()
            .map(|e| ManifestMember {
                path: &e.path,
                kind: e.kind,
                bytes: e.bytes.len(),
                sha256: crate::output::rows::sha256_hex(&e.bytes),
            })
            .collect(),
    };
    let mut out = serde_json::to_string_pretty(&m).unwrap_or_default();
    out.push('\n');
    out
}

/// Writes `package` to `path` whole or not at all.
///
/// # Errors
///
/// The I/O error of the write.
pub fn write_package(path: &Path, package: &Package) -> std::io::Result<()> {
    ew_store::file::write_replacing(path, &package.bytes)
}
