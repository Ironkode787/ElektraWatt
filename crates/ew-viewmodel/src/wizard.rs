// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The company-standard wizard's data (UX/UI doc 16 section 9.2, FR-PRJ-010): the steps,
//! the fields of each step, their validation, the draft that is kept in the configuration directory until the
//! wizard finishes, and the model commands the draft becomes.
//!
//! **What is written.** The wizard builds a basic project (`Project.kind = Basic`) from the built-in one, and only
//! through model commands (`Session::run_script`): the shipped frame and title-block forms (`library.embed`), the
//! company (`project.company.set`: the panel-builder party, the title-block notice and the logo as a project asset), the frame defaults (`project.settings.set`), the colour profile (the sample's convention or one of the
//! shipped EN 60204-1 and IEC 60445 profiles), the size profile, the numbering schemes and the
//! cross-reference format (`project.settings.set`), the languages and printed formats (`project.settings.set`),
//! the structure nodes, the sections, the report blocks of the standard layout (`report_block.create`, each
//! with its form from the library) and the first revision. The check level is validated in the draft and written by
//! Create in the window: its command, `project.checks.set`, is `HumanOnly` (ADR-0008 amendment 3: it decides a check
//! outcome), so it is no model command of the draft's script, and a template a script makes keeps it out. A field's
//! [`FieldMeta::written`] says which kind it is.
//!
//! **Defaults are the sample project's conventions.** The draft's defaults reproduce the settings of the CC0
//! sample project (`fixtures/sample/sample.ew`): the numbering `{page}{letter}{counter}` with the strip rule
//! `{letter}{page}{counter}`, the colour profile "DBU/WH 24 V", the size profile "0.75/1.5", the QET-style
//! cross-reference format, the structure `=P01` and the sections 1, 2 and 9. A test checks that the settings
//! commands of the defaults leave the sample project unchanged.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ew_api::commands::{
    CreateReportBlock, CreateRevision, CreateSection, CreateStructureNode, EmbedLibraryCopies, KindName,
    SetCompany, SetFields, SetProjectSettings,
};
use ew_api::output::{ExportOptions, ExportPages, Id, PageSelection};
use ew_api::symbols::schema::FormDef;
use ew_api::{AnyCommand, CmdError, CmdLog, DynCommand, ReportKind, Session};
use serde_json::{Value, json};

use std::sync::Arc;

use crate::key;
use crate::strings;
use crate::strings::Key;
use crate::wizard_data::{
    A3_GRID_FRAME, COLOUR_PROFILE_SAMPLE, GRID_FRAME, NOGRID_FRAME, SHIPPED_COLOUR_PROFILES, SHIPPED_FORMS,
    SIZE_PROFILE_SAMPLE, STANDARD_REPORT_LAYOUT, STANDARD_WIRE_TABLE, TITLE_BLOCK,
};

/// The field of the check level, the one field the draft's script does not write (Create writes it in the window).
pub const CHECK_SCHEME_FIELD: &str = "check_scheme";

/// The check levels a person chooses (the wizard's step and Check level…), from the least strict: only levels that
/// check differently. `drafting`, the message panel's scheme, switches nothing off and so checks as `full` does; a
/// project that names it keeps it, and Check level… shows it as Full.
pub const CHECK_LEVELS: [&str; 2] = ["pre-delivery", "full"];

/// What a check level stops, in one sentence (`check-level-<level>`); `None` for a level this build does not know.
pub fn level_sentence(level: &str) -> Option<&'static str> {
    strings::lookup(&format!("check-level-{level}"))
}

/// The `wizard.set` field of the last step's New projects start from this company standard (`true` or `false`): a
/// choice of the settings, not of the template, so no field of the draft.
pub const USE_FOR_NEW_FIELD: &str = "use_for_new";

/// The `wizard.set` field of the last step's Name: the template's name in the list and its folder's; no field of the
/// draft, as [`USE_FOR_NEW_FIELD`] is none.
pub const NAME_FIELD: &str = "name";

/// The field of the company logo: the path of an SVG, PNG or JPEG file.
pub const LOGO_FIELD: &str = "company_logo";

/// The `$schema` of the draft file.
pub const DRAFT_SCHEMA: &str = "ew.wizard-draft/1";

/// The draft file's name in the configuration directory.
pub const DRAFT_FILE: &str = "wizard-draft.json";

/// A step of the wizard, in order, numbered 1 to 10 on the screen (doc 16 section 9.2's step 10, the manufacturing
/// settings, is 1.0, so its review step 11 shows as 10).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Step {
    /// 1 Company.
    Company,
    /// 2 Frame and title block.
    Frame,
    /// 3 Colour profile.
    Colour,
    /// 4 Size profile.
    Size,
    /// 5 Identifiers and numbering.
    Numbering,
    /// 6 Structure and sections.
    Structure,
    /// 7 Revisions.
    Revisions,
    /// 8 Languages and formats.
    Languages,
    /// 9 Reports and checks.
    Reports,
    /// 10 Review and create.
    Review,
}

impl Step {
    /// Every step in order.
    pub const ALL: [Step; 10] = [
        Step::Company,
        Step::Frame,
        Step::Colour,
        Step::Size,
        Step::Numbering,
        Step::Structure,
        Step::Revisions,
        Step::Languages,
        Step::Reports,
        Step::Review,
    ];

    /// The 0-based position.
    pub fn index(self) -> usize {
        Step::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    /// The step at a 0-based position.
    pub fn from_index(index: usize) -> Option<Step> {
        Step::ALL.get(index).copied()
    }

    /// The number on the screen: the 1-based position.
    pub fn number(self) -> usize {
        self.index() + 1
    }

    /// Which example page the step turns to: the wire colour and size table for the Colour and Size steps, whose
    /// table the standard's report blocks hold, the schematic page for the frame and the device names; `None` keeps
    /// the page the reader chose.
    pub fn example_page(self) -> Option<ExamplePage> {
        match self {
            Step::Colour | Step::Size => Some(ExamplePage::WireTable),
            Step::Frame | Step::Numbering => Some(ExamplePage::Page),
            _ => None,
        }
    }

    /// The key of the step's line on whether and where its settings can be changed later.
    pub fn later_key(self) -> Key<'static> {
        match self {
            Step::Company => key!("wizard-later"),
            Step::Frame => key!("wizard-later"),
            Step::Colour => key!("wizard-later-colour"),
            Step::Size => key!("wizard-later-size"),
            Step::Numbering => key!("wizard-later-numbering"),
            Step::Structure => key!("wizard-later-structure"),
            Step::Revisions => key!("wizard-later-revisions"),
            Step::Languages => key!("wizard-later"),
            Step::Reports => key!("wizard-later-reports"),
            Step::Review => key!("wizard-later-review"),
        }
    }

    /// The key of the step's title.
    pub fn title_key(self) -> Key<'static> {
        match self {
            Step::Company => key!("wizard-step-company"),
            Step::Frame => key!("wizard-step-frame"),
            Step::Colour => key!("wizard-step-colour"),
            Step::Size => key!("wizard-step-size"),
            Step::Numbering => key!("wizard-step-numbering"),
            Step::Structure => key!("wizard-step-structure"),
            Step::Revisions => key!("wizard-step-revisions"),
            Step::Languages => key!("wizard-step-languages"),
            Step::Reports => key!("wizard-step-reports"),
            Step::Review => key!("wizard-step-review"),
        }
    }

    /// The key of the step's one-line help.
    pub fn hint_key(self) -> Key<'static> {
        match self {
            Step::Company => key!("wizard-hint-company"),
            Step::Frame => key!("wizard-hint-frame"),
            Step::Colour => key!("wizard-hint-colour"),
            Step::Size => key!("wizard-hint-size"),
            Step::Numbering => key!("wizard-hint-numbering"),
            Step::Structure => key!("wizard-hint-structure"),
            Step::Revisions => key!("wizard-hint-revisions"),
            Step::Languages => key!("wizard-hint-languages"),
            Step::Reports => key!("wizard-hint-reports"),
            Step::Review => key!("wizard-hint-review"),
        }
    }
}

/// How a field is edited.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldKind {
    /// One line of text.
    Text,
    /// Several lines of text.
    Multiline,
    /// One of a few values (each value's label is the key `choice-<field>-<value>`).
    Choice(&'static [&'static str]),
}

/// One field of the wizard.
#[derive(Clone, Copy, Debug)]
pub struct FieldMeta {
    /// The step it belongs to.
    pub step: Step,
    /// Its name, the `field` of `wizard.set`.
    pub key: &'static str,
    /// The key of its label.
    pub label_key: Key<'static>,
    /// How it is edited.
    pub kind: FieldKind,
    /// The default value.
    pub default: &'static str,
    /// Whether the value is written to the basic project by a model command today.
    pub written: bool,
}

/// The sections the wizard proposes, each with the page kinds it is made for: [`DEFAULT_SECTIONS`], the wizard's
/// text, and [`SECTION_KINDS`], which New page and the pages the program makes read (a fluid page went into the
/// wiring section beside an empty "Pneumatics"), from one list.
macro_rules! program_sections {
    ($first:literal => [$($k0:literal),*] $(; $line:literal => [$($k:literal),*])* $(;)?) => {
        /// The sections of the sample project, one per line: `number first-last title`.
        const DEFAULT_SECTIONS: &str = concat!($first $(, "\n", $line)*);
        /// The wizard's sections (`number first-last title`) with the page kinds each is made for.
        pub const SECTION_KINDS: &[(&str, &[&str])] = &[($first, &[$($k0),*]) $(, ($line, &[$($k),*]))*];
    };
}

program_sections! {
    "1 100-199 Wiring Definition" => ["multi_line", "single_line", "bus_topology", "overview"];
    "2 200-299 Pneumatics" => ["fluid"];
    "9 900-999 Nomenclature" => ["panel_layout"];
}

/// The page kinds a section titled `title` is made for, where the title is one the wizard gives (compared without
/// case); empty for a title of the person's own.
pub fn section_title_kinds(title: &str) -> &'static [&'static str] {
    SECTION_KINDS
        .iter()
        .find(|(line, _)| {
            line.splitn(3, ' ')
                .nth(2)
                .is_some_and(|t| t.eq_ignore_ascii_case(title.trim()))
        })
        .map_or(&[], |(_, kinds)| *kinds)
}

const fn field(
    step: Step,
    key: &'static str,
    label_key: Key<'static>,
    kind: FieldKind,
    default: &'static str,
    written: bool,
) -> FieldMeta {
    FieldMeta {
        step,
        key,
        label_key,
        kind,
        default,
        written,
    }
}

use FieldKind::{Choice, Multiline, Text};

/// Every field of the wizard, in step order.
pub static FIELDS: &[FieldMeta] = &[
    field(
        Step::Company,
        "company_name",
        key!("wizard-field-company-name"),
        Text,
        "",
        true,
    ),
    field(
        Step::Company,
        "company_notice",
        key!("wizard-field-company-notice"),
        Multiline,
        "",
        true,
    ),
    field(
        Step::Company,
        LOGO_FIELD,
        key!("wizard-field-company-logo"),
        Text,
        "",
        true,
    ),
    field(
        Step::Frame,
        "frame",
        key!("wizard-field-frame"),
        Choice(&["qet-grid", "qet-nogrid", "qet-a3-grid"]),
        "qet-grid",
        true,
    ),
    field(
        Step::Colour,
        "colour",
        key!("wizard-field-colour"),
        Choice(&[
            "sample",
            "en60204-machine",
            "iec60445-installation",
            "custom",
            "default",
        ]),
        "sample",
        true,
    ),
    field(
        Step::Size,
        "size",
        key!("wizard-field-size"),
        Choice(&["sample", "default"]),
        "sample",
        true,
    ),
    field(
        Step::Size,
        "csa_control",
        key!("wizard-field-csa-control"),
        Text,
        "0.75",
        true,
    ),
    field(
        Step::Size,
        "csa_mains",
        key!("wizard-field-csa-mains"),
        Text,
        "1.5",
        true,
    ),
    field(
        Step::Numbering,
        "device_format",
        key!("wizard-field-device-format"),
        Text,
        "{page}{letter}{counter}",
        true,
    ),
    field(
        Step::Numbering,
        "strip_format",
        key!("wizard-field-strip-format"),
        Text,
        "{letter}{page}{counter}",
        true,
    ),
    field(
        Step::Numbering,
        "xref",
        key!("wizard-field-xref"),
        Choice(&["qet", "eplan"]),
        "qet",
        true,
    ),
    field(
        Step::Structure,
        "function_node",
        key!("wizard-field-function-node"),
        Text,
        "P01",
        true,
    ),
    field(
        Step::Structure,
        "location_node",
        key!("wizard-field-location-node"),
        Text,
        "",
        true,
    ),
    field(
        Step::Structure,
        "sections",
        key!("wizard-field-sections"),
        Multiline,
        DEFAULT_SECTIONS,
        true,
    ),
    field(
        Step::Revisions,
        "first_revision",
        key!("wizard-field-first-revision"),
        Text,
        "V1.0",
        true,
    ),
    field(
        Step::Languages,
        "language",
        key!("wizard-field-language"),
        Choice(&["en"]),
        "en",
        true,
    ),
    field(
        Step::Languages,
        "date_format",
        key!("wizard-field-date-format"),
        Choice(&["dd_mm_yyyy", "iso8601"]),
        "dd_mm_yyyy",
        true,
    ),
    field(
        Step::Languages,
        "decimal",
        key!("wizard-field-decimal"),
        Choice(&["point", "comma"]),
        "point",
        true,
    ),
    field(
        Step::Reports,
        "report_blocks",
        key!("wizard-field-report-blocks"),
        Choice(&["standard", "none"]),
        "standard",
        true,
    ),
    field(
        Step::Reports,
        "check_scheme",
        key!("wizard-field-check-scheme"),
        Choice(&CHECK_LEVELS),
        "pre-delivery",
        false,
    ),
];

/// The metadata of a field.
pub fn field_meta(key: &str) -> Option<&'static FieldMeta> {
    FIELDS.iter().find(|f| f.key == key)
}

/// Validates a single wizard field value without mutating a [`Draft`].
///
/// # Errors
///
/// The refusal reason if `key` is unknown or `value` is invalid for it.
pub fn validate_field(key: &str, value: &str) -> Result<(), Refusal> {
    let meta = field_meta(key).ok_or(key!("wizard-error-field"))?;
    Ok(validate(meta, value)?)
}

/// The fields of a step.
pub fn fields_of(step: Step) -> impl Iterator<Item = &'static FieldMeta> {
    FIELDS.iter().filter(move |f| f.step == step)
}

/// One parsed line of the `sections` field.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SectionRow {
    /// The section number.
    pub number: u16,
    /// The first folio.
    pub first: u32,
    /// The last folio.
    pub last: u32,
    /// The title.
    pub title: String,
}

/// Parses the `sections` field: one section per line, `number first-last title`.
///
/// # Errors
///
/// The reason key of the first bad line, or of an overlap of two ranges or a repeated number.
pub fn parse_sections(text: &str) -> Result<Vec<SectionRow>, Key<'static>> {
    let mut rows: Vec<SectionRow> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let mut parts = line.splitn(3, ' ');
        let number = parts
            .next()
            .and_then(|n| n.parse::<u16>().ok())
            .ok_or(key!("wizard-error-sections"))?;
        let (first, last) = parts
            .next()
            .and_then(|r| r.split_once('-'))
            .and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)))
            .ok_or(key!("wizard-error-sections"))?;
        let title = parts.next().map(str::trim).unwrap_or("");
        if first > last {
            return Err(key!("wizard-error-sections"));
        }
        if rows
            .iter()
            .any(|r| r.number == number || (r.first <= last && first <= r.last))
        {
            return Err(key!("wizard-error-sections"));
        }
        rows.push(SectionRow {
            number,
            first,
            last,
            title: title.to_owned(),
        });
    }
    Ok(rows)
}

/// The canonical dot-decimal text of a cross-section typed with a point or a comma ("1,50" and "1.50" -> "1.5",
/// "1.0" -> "1"): the `Dec3` form the project stores, never a locale comma. `None` when it is no cross-section
/// ([`is_csa`] of the dotted text).
pub fn canonical_csa(text: &str) -> Option<String> {
    let dotted = text.trim().replace(',', ".");
    if !is_csa(&dotted) {
        return None;
    }
    ew_units::Dec3::parse_lenient(&dotted).ok().map(|d| d.to_string())
}

/// Whether `text` is a decimal number above zero with at most three decimals ("0.75").
pub(crate) fn is_csa(text: &str) -> bool {
    let (int, frac) = text.split_once('.').unwrap_or((text, ""));
    !int.is_empty()
        && int.len() <= 3
        && frac.len() <= 3
        && int.chars().all(|c| c.is_ascii_digit())
        && frac.chars().all(|c| c.is_ascii_digit())
        && text.chars().any(|c| c.is_ascii_digit() && c != '0')
}

/// Whether `text` is a structure node code: 1 to 20 letters, digits, `-` and `_`; or empty.
fn is_node_code(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    text.len() <= 20
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Whether `text` is a numbering format the command layer's counters keep unique: balanced `{token}`s that
/// include `{page}`, `{letter}` and `{counter}` (`ew_derive` applies no other scheme).
pub(crate) fn is_format(text: &str) -> bool {
    let mut depth = false;
    let mut token = String::new();
    let mut seen: Vec<String> = Vec::new();
    for c in text.chars() {
        match (c, depth) {
            ('{', false) => {
                depth = true;
                token.clear();
            }
            ('}', true) => {
                depth = false;
                if token.is_empty() {
                    return false;
                }
                seen.push(token.clone());
            }
            ('{' | '}', _) => return false,
            (c, true) if c.is_ascii_lowercase() || c == '_' => token.push(c),
            (_, true) => return false,
            _ => {}
        }
    }
    let has = |t: &str| seen.iter().any(|s| s == t);
    !depth && has("page") && has("letter") && has("counter") && text.len() <= 60
}

/// Checks a value for a field.
///
/// # Errors
///
/// The reason key of the refusal.
pub fn validate(meta: &FieldMeta, value: &str) -> Result<(), Key<'static>> {
    match (meta.kind, meta.key) {
        (FieldKind::Choice(choices), _) => {
            if choices.contains(&value) {
                Ok(())
            } else {
                Err(key!("wizard-error-choice"))
            }
        }
        (_, "csa_control" | "csa_mains") => {
            if is_csa(value) {
                Ok(())
            } else {
                Err(key!("wizard-error-csa"))
            }
        }
        (_, "device_format" | "strip_format") => {
            if is_format(value) {
                Ok(())
            } else {
                Err(key!("wizard-error-format"))
            }
        }
        (_, "function_node") => {
            if is_node_code(value) {
                Ok(())
            } else {
                Err(key!("wizard-error-node"))
            }
        }
        (_, "location_node") => {
            if is_node_code(value) {
                Ok(())
            } else {
                Err(key!("wizard-error-node"))
            }
        }
        (_, "sections") => parse_sections(value).map(|_| ()),
        (_, LOGO_FIELD) => {
            if value.chars().count() <= 1000 && !value.contains('\n') {
                Ok(())
            } else {
                Err(key!("wizard-error-text"))
            }
        }
        // A new project has the default label format, which `revision.create` holds the label to (EW-REL-004).
        (_, "first_revision") => {
            if value.len() <= 20 && ew_api::LabelFormat::VMajorMinor.order_key(value).is_some() {
                Ok(())
            } else {
                Err(key!("wizard-error-revision"))
            }
        }
        (FieldKind::Text, _) => {
            if value.chars().count() <= 200 && !value.contains('\n') {
                Ok(())
            } else {
                Err(key!("wizard-error-text"))
            }
        }
        (FieldKind::Multiline, _) => {
            if value.chars().count() <= 2000 {
                Ok(())
            } else {
                Err(key!("wizard-error-text"))
            }
        }
    }
}

/// The logo file the `company_logo` field names, read when the field is set.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Logo {
    bytes: Arc<[u8]>,
    format: ew_api::AssetFormat,
    /// A 64-bit FNV-1a digest of the bytes: the logo's part of the preview key, so that the key does not carry the
    /// file.
    digest: u64,
}

impl Logo {
    /// Reads and sniffs the logo file at `path`: an SVG, PNG or JPEG file of at most [`ew_api::MAX_LOGO_BYTES`],
    /// whose size is checked before the file is read.
    fn read(path: &str) -> Result<Logo, Refusal> {
        let len = std::fs::metadata(path)
            .map_err(|_| key!("wizard-error-logo"))?
            .len();
        if usize::try_from(len).map_or(true, |n| n > ew_api::MAX_LOGO_BYTES) {
            return Err(key!("wizard-error-logo-size").into());
        }
        let bytes = std::fs::read(path).map_err(|_| key!("wizard-error-logo"))?;
        // The file may have grown since its size was read.
        if bytes.len() > ew_api::MAX_LOGO_BYTES {
            return Err(key!("wizard-error-logo-size").into());
        }
        // The gate of an image brought in, with the pixel limit.
        let format = match ew_api::asset_ref_of(&bytes) {
            Ok(reference) => reference.format,
            // What the rejecter found and how to export the logo again, as the asset gate words it.
            Err(e @ ew_api::AssetError::UnsafeSvg(_)) => {
                return Err(Refusal::Logo(ew_api::asset_error_text(&e)));
            }
            Err(_) => return Err(key!("wizard-error-logo").into()),
        };
        let digest = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
        });
        Ok(Logo {
            bytes: bytes.into(),
            format,
            digest,
        })
    }
}

/// Why the wizard refuses a value: a reason of its own by key, or the asset gate's refusal of the logo file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// A reason of the wizard.
    Reason(Key<'static>),
    /// The asset gate's refusal of an SVG logo: what was found and how to export it again.
    Logo(ew_api::Text),
    /// A reason of the wizard with what it is about: the sections that take a report block's folio.
    Said(ew_api::Text),
}

impl From<Key<'static>> for Refusal {
    fn from(key: Key<'static>) -> Refusal {
        Refusal::Reason(key)
    }
}

impl Refusal {
    /// The refusal in the window's language.
    pub fn words(&self) -> String {
        match self {
            Refusal::Reason(key) => strings::text(*key).to_owned(),
            Refusal::Logo(why) => strings::format(
                key!("wizard-error-logo-refused"),
                &[&crate::shell::tools::rejected_words(why)],
            ),
            Refusal::Said(why) => strings::render(why),
        }
    }
}

/// The values of the wizard's fields.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Draft {
    values: BTreeMap<String, String>,
    /// The edited colour profile when `colour == "custom"`, seeded from the active preset on first selection.
    custom_colour: Option<Value>,
    /// The file of the `company_logo` field, read when it was set.
    logo: Option<Logo>,
    /// Whether [`Draft::from_json`] found a logo path whose file could not be read again.
    logo_lost: bool,
}

impl Default for Draft {
    fn default() -> Draft {
        Draft {
            values: FIELDS
                .iter()
                .map(|f| (f.key.to_owned(), f.default.to_owned()))
                .collect(),
            custom_colour: None,
            logo: None,
            logo_lost: false,
        }
    }
}

/// One editable row of the wizard's custom colour profile table.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CustomColourRow {
    /// Circuit group (`"24 VDC"`, `"AC"`…).
    pub group: String,
    /// Conductor function (`"Positive"`, `"Neutral"`…).
    pub function: String,
    /// Potential type label (`"L+"`, `"PE"`…).
    pub potential_type: String,
    /// Displayed colour code (`"DBU"`, `"GN/YE"`…).
    pub code: String,
    /// RGB swatch colours for this row's colour code(s).
    pub swatches: Vec<(u8, u8, u8)>,
}

impl Draft {
    /// The value of a field (its default for a name that is not a field).
    pub fn get(&self, key: &str) -> &str {
        self.values.get(key).map_or("", String::as_str)
    }

    /// Sets a validated value. The `company_logo` field names a file, which is read and sniffed here: an empty
    /// value removes the logo.
    ///
    /// # Errors
    ///
    /// The reason key when the name is no field or the value is not valid for it (for the logo: a file that cannot
    /// be read, or that is no SVG, PNG or JPEG file within the asset store's limits; sections, or a value that
    /// would leave them, on a report block's folio, [`Draft::sections_refusal`]).
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), Refusal> {
        let meta = field_meta(key).ok_or(key!("wizard-error-field"))?;
        // A cross-section is kept in its canonical dot-decimal form ("1.0" -> "1", "1,5" -> "1.5"), so the size
        // profile, the example and the review all show what the project stores.
        let canonical = match key {
            "csa_control" | "csa_mains" => canonical_csa(value),
            _ => None,
        };
        let value = canonical.as_deref().unwrap_or(value);
        validate(meta, value)?;
        let mut after = self.clone();
        if key == "colour" && value == "custom" && after.custom_colour.is_none() {
            let preset = after.get("colour").to_owned();
            after.seed_custom_colour(&preset);
        }
        if key == LOGO_FIELD {
            after.logo = if value.is_empty() {
                None
            } else {
                Some(Logo::read(value)?)
            };
        }
        after.values.insert(key.to_owned(), value.to_owned());
        // The sections and the report blocks are checked together in the step, never first at Create: the sections
        // as they are typed, and any other field (the profile that adds the wire table, Report blocks) where its
        // value would put a block on a section's folio that was free before.
        if let Some(why) = after.sections_refusal()
            && (key == "sections" || self.sections_refusal().is_none())
        {
            return Err(why);
        }
        *self = after;
        Ok(())
    }

    /// Seeds `self.custom_colour` from `preset` (falling back to `"sample"` for `"default"` or unknown presets),
    /// keeping the preset's verification status, basis note, and standard attribution until a row is edited.
    fn seed_custom_colour(&mut self, preset: &str) {
        let mut profile = preset_colour_value(preset)
            .or_else(|| preset_colour_value("sample"))
            .unwrap_or(Value::Null);
        if let Some(obj) = profile.as_object_mut() {
            obj.insert("key".to_owned(), Value::from("company.custom"));
            obj.insert("name".to_owned(), json!({ "en": "Custom", "nl": "Aangepast" }));
        }
        self.custom_colour = Some(profile);
    }

    /// Resets the custom colour table from `preset` (`"sample"`, `"en60204-machine"`, or `"iec60445-installation"`)
    /// and activates `"custom"`.
    ///
    /// # Errors
    ///
    /// `wizard-error-choice` if `preset` is not a built-in preset.
    pub fn reset_custom_colours(&mut self, preset: &str) -> Result<(), Refusal> {
        if preset_colour_value(preset).is_none() {
            return Err(key!("wizard-error-choice").into());
        }
        self.seed_custom_colour(preset);
        self.values.insert("colour".to_owned(), "custom".to_owned());
        Ok(())
    }

    /// Updates row `row_index` of the custom colour profile to colour code(s) `input` (`"RD"`, `"GN/YE"`, `"DBU"`…).
    ///
    /// # Errors
    ///
    /// Refuses an out-of-range `row_index` (`wizard-error-colour-row`) or an invalid colour code (`wizard-error-colour-code`).
    pub fn set_colour_row(&mut self, row_index: usize, input: &str) -> Result<(), Refusal> {
        if self.custom_colour.is_none() {
            let preset = self.get("colour").to_owned();
            self.seed_custom_colour(&preset);
        }
        self.values.insert("colour".to_owned(), "custom".to_owned());
        let Some(profile) = self.custom_colour.as_mut() else {
            return Err(key!("wizard-error-colour-row").into());
        };
        if profile
            .get("rows")
            .and_then(Value::as_array)
            .is_none_or(|rows| row_index >= rows.len())
        {
            return Err(key!("wizard-error-colour-row").into());
        }
        let declared = company_colours_of(profile);
        let codes = parse_colour_codes(input, &declared).ok_or(key!("wizard-error-colour-code"))?;
        if codes.iter().any(|c| c == "DBU") && !declared.iter().any(|c| c.code == "DBU") {
            if let Some(arr) = profile.get_mut("codes").and_then(Value::as_array_mut) {
                arr.push(json!({
                    "base": "BU",
                    "code": "DBU",
                    "export_as": "DBU",
                    "shade": "dark",
                }));
            } else {
                profile["codes"] = json!([{
                    "base": "BU",
                    "code": "DBU",
                    "export_as": "DBU",
                    "shade": "dark",
                }]);
            }
        }
        // Once any colour row is edited, this is the company's own convention with no external standard.
        if let Some(obj) = profile.as_object_mut() {
            obj.insert("basis".to_owned(), Value::from("company_convention"));
            obj.insert("verified".to_owned(), Value::from(false));
            obj.remove("standards");
            obj.remove("basis_note");
        }
        let colour_name = serde_json::from_value::<ew_api::symbols::schema::ColourSpec>(json!(codes))
            .ok()
            .and_then(|spec| ew_api::output::profile_colour_words(Some(profile), &spec, " / "))
            .map(|t| ew_api::output::in_languages(&t));
        let lang_name = |tag: &str, fallback: &str| -> String {
            colour_name
                .as_ref()
                .and_then(|ml| {
                    tag.parse::<ew_api::output::LangTag>()
                        .ok()
                        .and_then(|t| ml.text_for(&t))
                })
                .map(title_colour_words)
                .unwrap_or_else(|| fallback.to_owned())
        };
        let fallback = codes.join(" / ");
        let Some(row) = profile
            .get_mut("rows")
            .and_then(Value::as_array_mut)
            .and_then(|rows| rows.get_mut(row_index))
        else {
            return Err(key!("wizard-error-colour-row").into());
        };
        row["colour"] = json!(codes);
        // The name in each shipped language, under the language's short tag (`en`, `nl`).
        row["colour_name"] = Value::Object(
            strings::shipped_tags()
                .into_iter()
                .map(|tag| {
                    let short = tag.split('-').next().unwrap_or(tag).to_owned();
                    (short, Value::from(lang_name(tag, &fallback)))
                })
                .collect(),
        );
        Ok(())
    }

    /// The editable rows of the custom colour profile (seeding from `"sample"` if none has been seeded yet).
    pub fn custom_colour_rows(&self) -> Vec<CustomColourRow> {
        let owned;
        let profile = if let Some(p) = &self.custom_colour {
            p
        } else {
            owned = preset_colour_value(self.get("colour"))
                .or_else(|| preset_colour_value("sample"))
                .unwrap_or(Value::Null);
            &owned
        };
        let company = company_colours_of(profile);
        profile["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| {
                let codes: Vec<String> = row["colour"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c.as_str().map(str::to_owned))
                    .collect();
                let swatches = codes
                    .iter()
                    .filter_map(|c| crate::wire_colours::colour_of(c, &company))
                    .collect();
                CustomColourRow {
                    group: profile_ml(&row["group"]),
                    function: profile_ml(&row["function"]),
                    potential_type: profile_ml(&row["potential_type"]),
                    code: codes.join("/"),
                    swatches,
                }
            })
            .collect()
    }

    /// Whether the saved draft named a logo file that could not be read again (the wizard says so when it opens).
    pub fn logo_lost(&self) -> bool {
        self.logo_lost
    }

    /// Whether the logo is a raster image (PNG, JPEG), which prints rasterised (D-07); `false` without a logo.
    pub fn logo_is_raster(&self) -> bool {
        self.logo.as_ref().is_some_and(|l| l.format.is_raster())
    }

    /// The draft file's text: `{"$schema":...,"step":<0-based>,"values":{...}}`, one line, members sorted.
    pub fn to_json(&self, step: Step) -> String {
        let mut map = serde_json::Map::new();
        map.insert("$schema".to_owned(), json!(DRAFT_SCHEMA));
        map.insert("step".to_owned(), json!(step.index()));
        map.insert("values".to_owned(), json!(self.values));
        if let Some(custom) = &self.custom_colour {
            map.insert("custom_colour".to_owned(), custom.clone());
        }
        format!("{}\n", Value::Object(map))
    }

    /// Reads a draft file; values that are not valid are dropped (the field keeps its default), unknown fields too.
    /// `None` when the text is not a draft file.
    pub fn from_json(text: &str) -> Option<(Draft, Step)> {
        let value: Value = serde_json::from_str(text).ok()?;
        if value.get("$schema").and_then(Value::as_str) != Some(DRAFT_SCHEMA) {
            return None;
        }
        let step = value
            .get("step")
            .and_then(Value::as_u64)
            .and_then(|s| usize::try_from(s).ok())
            .and_then(Step::from_index)
            .unwrap_or(Step::Company);
        let mut draft = Draft::default();
        if let Some(custom) = value.get("custom_colour").filter(|v| v.is_object()) {
            draft.custom_colour = Some(custom.clone());
        }
        if let Some(Value::Object(values)) = value.get("values") {
            for (k, v) in values {
                if let Some(v) = v.as_str() {
                    // A value that does not pass keeps the default.
                    let _ = draft.set(k, v);
                }
            }
            // A logo whose file moved or grew is dropped like any value that does not pass, but said.
            draft.logo_lost = values
                .get(LOGO_FIELD)
                .and_then(Value::as_str)
                .is_some_and(|v| !v.is_empty())
                && draft.get(LOGO_FIELD).is_empty();
        }
        Some((draft, step))
    }

    /// The colour profile value, or `None` for the profile default (no member): the sample project's convention,
    /// a shipped profile ([`SHIPPED_COLOUR_PROFILES`]), or the user's `"custom"` table.
    pub(crate) fn colour_value(&self) -> Option<Value> {
        if self.get("colour") == "custom" {
            return Some(
                self.custom_colour
                    .clone()
                    .or_else(|| preset_colour_value("sample"))
                    .unwrap_or(Value::Null),
            );
        }
        preset_colour_value(self.get("colour"))
    }

    /// The size profile value, or `None` for the profile default. The sample profile with the draft's cross
    /// sections; with the sample's own (0.75 and 1.5) it is the sample project's profile.
    pub(crate) fn size_value(&self) -> Option<Value> {
        if self.get("size") != "sample" {
            return None;
        }
        let mut profile: Value = serde_json::from_str(SIZE_PROFILE_SAMPLE).ok()?;
        let (control, mains) = (self.get("csa_control"), self.get("csa_mains"));
        if let Some(rows) = profile.get_mut("rows").and_then(Value::as_array_mut) {
            for row in rows {
                let csa = match row.get("class").and_then(Value::as_str) {
                    Some("control") => control,
                    Some("mains") => mains,
                    _ => continue,
                };
                row["csa"] = Value::from(csa);
            }
        }
        profile["key"] = Value::from(format!("company.{control}-{mains}"));
        profile["name"] = json!({ "en": format!("{control}/{mains}") });
        Some(profile)
    }

    /// The numbering schemes: one scheme, `page-based`, named in the shipped languages, with the strip rule.
    pub(crate) fn numbering_value(&self) -> Value {
        json!({
            "default": "page-based",
            "schemes": [{
                "child_separator": "-",
                "format": self.get("device_format"),
                "key": "page-based",
                "name": strings::shipped_render_map(&strings::keyed(key!("choice-page-based"), Vec::new())),
                "rules": [{ "format": self.get("strip_format"), "select": { "aspect": "strip" } }],
            }],
        })
    }

    /// The cross-reference format, or `None` for the pinned profile's (the QET style).
    fn xref_value(&self) -> Option<Value> {
        (self.get("xref") == "eplan").then(|| xref_format("eplan"))
    }

    /// The company command (`project.company.set`) with the members the draft names (an empty field sends
    /// nothing, so it leaves the project's value as it is), or `None` when it names no company, notice or logo. The
    /// logo is sent as its file's bytes in base64; `logo_text` turns the logo into that text.
    fn company_command_with(&self, logo_text: impl Fn(&Logo) -> String) -> Option<Box<dyn DynCommand>> {
        let mut params = serde_json::Map::new();
        for (field, member) in [("company_name", "name"), ("company_notice", "notice")] {
            let value = self.get(field);
            if !value.is_empty() {
                params.insert(member.to_owned(), Value::from(value));
            }
        }
        if let Some(logo) = &self.logo {
            params.insert("logo".to_owned(), Value::from(logo_text(logo)));
        }
        (!params.is_empty()).then(|| Box::new(AnyCommand::named::<SetCompany>(Value::Object(params))) as _)
    }

    /// [`Draft::company_command_with`] with the logo's bytes in base64.
    fn company_command(&self) -> Option<Box<dyn DynCommand>> {
        self.company_command_with(|logo| ew_api::base64_encode(&logo.bytes))
    }

    /// The frame-defaults command (`project.settings.set`, member `frames`): the frame of the `frame` field for drawn pages, the cover
    /// frame for title pages, the no-grid frame for the table of contents and the section dividers (doc 03 §5.1; on A3
    /// the A3 frame, `ew_api::shipped_frames`). `None` when a shipped form does not parse.
    fn frames_command(&self) -> Option<Box<dyn DynCommand>> {
        let default = match self.get("frame") {
            "qet-nogrid" => NOGRID_FRAME,
            "qet-a3-grid" => A3_GRID_FRAME,
            _ => GRID_FRAME,
        };
        Some(Box::new(ew_api::shipped_frames(default)?))
    }

    /// The languages and formats command (`project.settings.set`, member `languages`).
    fn languages_command(&self) -> Box<dyn DynCommand> {
        Box::new(SetProjectSettings {
            member: "languages".to_owned(),
            value: json!({
                "source": self.get("language"),
                "date": self.get("date_format"),
                "decimal_separator": self.get("decimal"),
            }),
        })
    }

    /// The commands the live preview applies to the sample project, in order: the company (the logo included), the
    /// frame defaults, the settings, and the languages and formats. The sample project holds the shipped forms and
    /// the standard layout's report blocks already, so the preview embeds nothing and adds no block.
    pub fn preview_commands(&self) -> Vec<Box<dyn DynCommand>> {
        self.preview_commands_with(self.company_command())
    }

    fn preview_commands_with(&self, company: Option<Box<dyn DynCommand>>) -> Vec<Box<dyn DynCommand>> {
        let mut out = Vec::new();
        out.extend(company);
        out.extend(self.frames_command());
        out.extend(self.settings_commands());
        out.push(self.languages_command());
        out
    }

    /// Whether the standard has a colour or a size profile, which its wire colour and size table shows.
    pub fn has_wire_profile(&self) -> bool {
        self.colour_value().is_some() || self.size_value().is_some()
    }

    /// The report blocks the draft's basic project holds, by first folio: when the `report_blocks` field says so the
    /// standard layout ([`STANDARD_REPORT_LAYOUT`]), with the wire colour and size table ([`STANDARD_WIRE_TABLE`])
    /// where the standard has a profile for it; else none. The table stands on a page of its own: the basic project
    /// has no cover page, and a project made from it without its pages keeps the blocks, not what a page holds.
    fn report_layout(&self) -> Vec<&'static (ReportKind, u32, Key<'static>)> {
        if self.get("report_blocks") != "standard" {
            return Vec::new();
        }
        let wire_table = self.has_wire_profile().then_some(&STANDARD_WIRE_TABLE);
        let mut out: Vec<_> = STANDARD_REPORT_LAYOUT.iter().chain(wire_table).collect();
        out.sort_by_key(|(_, folio, _)| *folio);
        out
    }

    /// The report blocks of [`Draft::report_layout`]: one `report_block.create` per block, on the shipped frame
    /// without the grid, with that form and the title block it names as `form_copies` (the form comes from the
    /// library with the block), in the section whose folio range holds the block's first folio (a
    /// `{"ref": "section:<n>"}`), else in none.
    fn report_commands(&self, sections: &[SectionRow]) -> Vec<Box<dyn DynCommand>> {
        let layout = self.report_layout();
        if layout.is_empty() {
            return Vec::new();
        }
        let copies: Vec<Value> = [NOGRID_FRAME, TITLE_BLOCK]
            .iter()
            .filter_map(|key| shipped_form(key))
            .collect();
        let Some(form) = shipped_form_id(NOGRID_FRAME) else {
            return Vec::new();
        };
        layout
            .into_iter()
            .map(|(kind, folio, title)| {
                let mut params = json!({
                    "source": { "kind": kind },
                    "form": form,
                    "form_copies": copies,
                    "first_folio": folio,
                    "title": strings::shipped_render_map(&strings::keyed(*title, Vec::new())),
                });
                if let Some(s) = sections.iter().find(|s| s.first <= *folio && *folio <= s.last) {
                    params["section"] = json!({ "ref": format!("section:{}", s.number) });
                }
                Box::new(AnyCommand::named::<CreateReportBlock>(params)) as Box<dyn DynCommand>
            })
            .collect()
    }

    /// Why the draft's sections cannot stand beside the report blocks of [`Draft::report_layout`], or `None` when
    /// they can (or the sections do not parse, which [`validate`] says). The front matter, the blocks before the
    /// standard's first section ([`DEFAULT_SECTIONS`]: the table of contents, the wire table where there is one),
    /// comes before every section; and no section's divider page takes the first folio of another block, which
    /// `report_block.create` would refuse.
    fn sections_refusal(&self) -> Option<Refusal> {
        let sections = parse_sections(self.get("sections")).ok()?;
        let layout = self.report_layout();
        let front_end = parse_sections(DEFAULT_SECTIONS)
            .ok()?
            .iter()
            .map(|s| s.first)
            .min()?;
        let words = |key: Key<'static>, s: &SectionRow, what: ew_api::TextArg, folio: Option<u32>| {
            let mut args = vec![s.number.to_string().into(), s.first.to_string().into(), what];
            args.extend(folio.map(|f| f.to_string().into()));
            Refusal::Said(strings::keyed(key, args))
        };
        let title = |key: Key<'static>| strings::text(key).replace(" {n}", "");
        let front: Vec<_> = layout.iter().filter(|(_, folio, _)| *folio < front_end).collect();
        if let Some(last) = front.iter().map(|(_, folio, _)| *folio).max()
            && let Some(s) = sections.iter().find(|s| s.first <= last)
        {
            let pages = front
                .iter()
                .map(|(_, folio, key)| format!("{folio} {}", title(*key)).into())
                .collect();
            return Some(words(
                key!("wizard-error-sections-front"),
                s,
                strings::joined(pages, "; "),
                Some(last + 1),
            ));
        }
        sections.iter().find_map(|s| {
            let (_, _, key) = layout.iter().find(|(_, folio, _)| *folio == s.first)?;
            Some(words(
                key!("wizard-error-sections-divider"),
                s,
                title(*key).into(),
                None,
            ))
        })
    }

    /// The settings commands of the draft (`project.settings.set`), in order.
    pub fn settings_commands(&self) -> Vec<Box<dyn DynCommand>> {
        let set = |member: &str, value: Value| -> Box<dyn DynCommand> {
            Box::new(SetProjectSettings {
                member: member.to_owned(),
                value,
            })
        };
        let mut out = Vec::new();
        if let Some(v) = self.colour_value() {
            out.push(set("colour_profile", v));
        }
        if let Some(v) = self.size_value() {
            out.push(set("size_profile", v));
        }
        out.push(set("numbering", self.numbering_value()));
        if let Some(v) = self.xref_value() {
            out.push(set("xref_format", v));
        }
        // A template starts with the readable text styles of a new project (ADR-0032 decision 3): no project made
        // from it is born with a warning about its own styles. Text styles… changes them in the template.
        out.push(set("text_styles", json!(ew_api::new_project_text_styles())));
        out
    }

    /// Every command that builds the basic project from the built-in one: the embedding of the shipped forms, the
    /// preview's commands ([`Draft::preview_commands`]), then the structure nodes, the sections, the report blocks
    /// and the first revision.
    ///
    /// # Errors
    ///
    /// The reason key when the sections field does not parse.
    pub fn commands(&self) -> Result<Vec<Box<dyn DynCommand>>, Key<'static>> {
        let copies: Vec<Value> = SHIPPED_FORMS
            .iter()
            .filter_map(|text| serde_json::from_str(text).ok())
            .collect();
        let mut out: Vec<Box<dyn DynCommand>> = vec![Box::new(EmbedLibraryCopies { copies })];
        out.extend(self.preview_commands());
        for (aspect, key) in [("function", "function_node"), ("location", "location_node")] {
            let code = self.get(key);
            if !code.is_empty() {
                out.push(Box::new(AnyCommand::named::<CreateStructureNode>(
                    json!({ "aspect": aspect, "code": code }),
                )));
            }
        }
        let sections = parse_sections(self.get("sections"))?;
        for s in &sections {
            out.push(Box::new(AnyCommand::named::<CreateSection>(json!({
                "number": s.number,
                "folio_range": [s.first, s.last],
                "title": s.title,
                "divider": true,
            }))));
        }
        out.extend(self.report_commands(&sections));
        out.push(Box::new(AnyCommand::named::<CreateRevision>(
            json!({ "label": self.get("first_revision") }),
        )));
        Ok(out)
    }

    /// The text of a command log (`ew.cmdlog/1`) that runs `commands`.
    ///
    /// # Errors
    ///
    /// A command that has no JSON form.
    pub fn cmdlog(label: &str, commands: &[Box<dyn DynCommand>]) -> Result<String, CmdError> {
        let mut text = format!("{}\n", json!({ "$schema": "ew.cmdlog/1", "label": label }));
        for command in commands {
            text.push_str(&format!(
                "{}\n",
                json!({ "cmd": command.name(), "params": command.to_json()? })
            ));
        }
        Ok(text)
    }

    /// A key that changes whenever the preview's commands change: the live preview rebuilds on a new key only. The
    /// logo takes part by its length and digest, not by its bytes (the key is built every frame).
    pub fn preview_key(&self) -> String {
        let company =
            self.company_command_with(|logo| format!("fnv1a:{:016x}:{}", logo.digest, logo.bytes.len()));
        // A command with no JSON form is part of the key by its error, so that the key still changes with it.
        let mut key =
            Draft::cmdlog("preview", &self.preview_commands_with(company)).unwrap_or_else(|e| e.to_string());
        // The first revision's label is a part of the preview too, as the sample's revision is relabelled.
        let rev = self.get("first_revision");
        if rev != "V1.0" {
            key.push_str(&format!("{}\n", json!({ "revision_label": rev })));
        }
        key
    }

    /// The review step's lines: each field with its value, and whether it is written or kept in the draft.
    pub fn review(&self) -> Vec<ReviewLine> {
        FIELDS
            .iter()
            .map(|f| ReviewLine {
                step: f.step,
                key: f.key,
                label: strings::text(f.label_key).to_owned(),
                value: self.review_value(f),
                written: f.written,
            })
            .collect()
    }

    /// The value as the review says it, in words: the label of a choice, "none" for an empty field, a numbering format
    /// with the tag it gives, the sections by number, title and pages; otherwise as [`Draft::display_value`] shows it.
    fn review_value(&self, f: &FieldMeta) -> String {
        let v = self.get(f.key);
        let example = |letter: &str, counter: &str| {
            let tag = fill(v, &[("page", "102"), ("letter", letter), ("counter", counter)]);
            strings::format(key!("wizard-review-as-in"), &[v, &format!("-{tag}")])
        };
        match f.key {
            _ if v.trim().is_empty() && !matches!(f.kind, FieldKind::Choice(_)) => {
                strings::text(key!("wizard-review-none")).to_owned()
            }
            "device_format" => example("K", "3"),
            "strip_format" => example("X", "1"),
            "sections" => match parse_sections(v) {
                Ok(sections) => sections
                    .iter()
                    .map(|s| {
                        strings::format(
                            key!("wizard-example-section"),
                            &[
                                &s.number.to_string(),
                                &s.title,
                                &s.first.to_string(),
                                &s.last.to_string(),
                            ],
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; "),
                Err(_) => self.display_value(f),
            },
            _ => self.display_value(f),
        }
    }

    /// The value as the review shows it: the label of a choice, the text otherwise, "-" when empty; the logo by its
    /// file name, with the note that a raster logo prints rasterised.
    pub fn display_value(&self, f: &FieldMeta) -> String {
        let v = self.get(f.key);
        match f.kind {
            FieldKind::Choice(_) => strings::text(Key::run_time(&format!("choice-{}-{v}", f.key))).to_owned(),
            _ if v.is_empty() => "-".to_owned(),
            _ if f.key == LOGO_FIELD => {
                let name = Path::new(v)
                    .file_name()
                    .map_or_else(|| v.to_owned(), |n| n.to_string_lossy().into_owned());
                if self.logo_is_raster() {
                    strings::format(key!("wizard-logo-raster"), &[&name])
                } else {
                    name
                }
            }
            _ => v.replace('\n', "; "),
        }
    }
}

/// The library document of the shipped form with `key` ([`SHIPPED_FORMS`]).
pub(crate) fn shipped_form(key: &str) -> Option<Value> {
    SHIPPED_FORMS.iter().find_map(|text| {
        let form: Value = serde_json::from_str(text).ok()?;
        (form.pointer("/meta/key").and_then(Value::as_str) == Some(key)).then_some(form)
    })
}

/// The copy ID of the shipped form with `key` ([`SHIPPED_FORMS`]).
pub(crate) fn shipped_form_id(key: &str) -> Option<Id<FormDef>> {
    shipped_form(key).and_then(|form| serde_json::from_value(form.get("id")?.clone()).ok())
}

/// The shipped forms of `keys` ([`shipped_form`]) that the project of `session` does not hold, the copies a block on
/// the first embeds: a project that holds another version of one (the A4 title block of 0.3.0) keeps its own.
pub(crate) fn shipped_forms_lacking(session: &ew_api::Session, keys: &[&str]) -> Vec<Value> {
    let q = session.query();
    let held = |form: &Value| {
        form.get("id")
            .and_then(Value::as_str)
            .is_some_and(|id| q.forms().iter().any(|(f, _)| f.as_uuid().to_string() == id))
    };
    keys.iter()
        .filter_map(|key| shipped_form(key))
        .filter(|form| !held(form))
        .collect()
}

/// The cross-reference format of an `xref` choice: the EPLAN style the wizard writes, or for `qet` the `ip` format of
/// the pinned derivation profile, which a basic project keeps (only its `ip` member is read here, for the example).
fn xref_format(choice: &str) -> Value {
    if choice == "eplan" {
        json!({
            "key": "eplan-style",
            "name": { "en": "EPLAN style" },
            "ip": "/{page}.{row}{column}",
            "aux_to_main": "/{page}.{row}{column}",
            "main_to_aux": "{list}",
            "matrix": { "per_row": 3, "max": 9, "overflow": "\u{2026}" },
        })
    } else {
        json!({ "ip": "{page}-{row}{column}" })
    }
}

/// Example cross-reference text for `style` (`"qet"` or `"eplan"`) at page 102, row A, column 1.
pub fn xref_example(style: &str) -> String {
    let fmt = xref_format(style);
    let ip = fmt["ip"].as_str().unwrap_or("");
    fill(ip, &[("page", "102"), ("row", "A"), ("column", "1")])
}

/// `format` with each `{token}` of `values` replaced by its value.
fn fill(format: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(format.to_owned(), |text, (token, value)| {
        text.replace(&format!("{{{token}}}"), value)
    })
}

impl Draft {
    /// The worked example of `step`: what its settings make, line by line, from the draft's values (the step's
    /// "Result"). The review step has none.
    pub fn example(&self, step: Step) -> Vec<String> {
        let shown = |key: &str| field_meta(key).map(|f| self.display_value(f)).unwrap_or_default();
        let f = strings::format;
        match step {
            Step::Company => vec![
                f(key!("wizard-example-company"), &[&shown("company_name")]),
                f(key!("wizard-example-notice"), &[&shown("company_notice")]),
                f(key!("wizard-example-logo"), &[&shown(LOGO_FIELD)]),
            ],
            Step::Frame => vec![f(key!("wizard-example-frame"), &[&shown("frame")])],
            Step::Colour => self.colour_example(),
            Step::Size => match self.get("size") {
                "default" => vec![strings::text(key!("wizard-example-size-none")).to_owned()],
                _ => vec![f(
                    key!("wizard-example-size"),
                    &[self.get("csa_control"), self.get("csa_mains")],
                )],
            },
            Step::Numbering => self.numbering_example(),
            Step::Structure => self.structure_example(),
            Step::Revisions => vec![f(key!("wizard-example-revision"), &[self.get("first_revision")])],
            Step::Languages => {
                let date = match self.get("date_format") {
                    "iso8601" => "2026-03-14",
                    _ => "14-03-2026",
                };
                let decimal = match self.get("decimal") {
                    "comma" => "1,5",
                    _ => "1.5",
                };
                vec![
                    f(key!("wizard-example-language"), &[&shown("language")]),
                    f(key!("wizard-example-date"), &[date]),
                    f(key!("wizard-example-decimal"), &[decimal]),
                ]
            }
            Step::Reports => self.reports_example(),
            Step::Review => Vec::new(),
        }
    }

    /// The colour step's example: the chosen profile's rows by group, read from its data, and what it rests on.
    fn colour_example(&self) -> Vec<String> {
        let preselected = Draft::default()
            .colour_value()
            .map(|v| profile_ml(&v["name"]))
            .unwrap_or_default();
        let mut out = Vec::new();
        match self.colour_value() {
            None => out.push(strings::text(key!("wizard-example-colour-none")).to_owned()),
            Some(profile) => {
                // One line per group, its functions and colours in the profile's order, each pair once.
                let mut groups: Vec<(String, Vec<String>)> = Vec::new();
                for row in profile["rows"].as_array().into_iter().flatten() {
                    let colour = profile_colour_text(&profile, row);
                    let function = profile_ml(&row["function"]);
                    let pair = format!("{function} {colour}");
                    let group = profile_ml(&row["group"]);
                    match groups.iter_mut().find(|(g, _)| *g == group) {
                        Some((_, pairs)) if pairs.contains(&pair) => {}
                        Some((_, pairs)) => pairs.push(pair),
                        None => groups.push((group, vec![pair])),
                    }
                }
                for (group, pairs) in groups {
                    out.push(strings::format(
                        key!("wizard-example-colour-row"),
                        &[&group, &pairs.join(", ")],
                    ));
                }
                let standards = profile_ml(&profile["standards"]);
                out.push(if standards.is_empty() {
                    strings::text(key!("wizard-example-colour-company")).to_owned()
                } else if profile["verified"] == json!(true) {
                    strings::format(key!("wizard-example-colour-basis"), &[&standards])
                } else {
                    strings::format(key!("wizard-example-colour-unverified"), &[&standards])
                });
            }
        }
        out.push(strings::format(
            key!("wizard-example-colour-preselected"),
            &[&preselected],
        ));
        out
    }

    /// The numbering step's example: the tokens with their meaning, a device and a strip named by the formats, and
    /// each cross-reference style on one place.
    fn numbering_example(&self) -> Vec<String> {
        let mut out = vec![
            strings::text(key!("wizard-token-page")).to_owned(),
            strings::text(key!("wizard-token-letter")).to_owned(),
            strings::text(key!("wizard-token-counter")).to_owned(),
        ];
        let device = fill(
            self.get("device_format"),
            &[("page", "102"), ("letter", "K"), ("counter", "3")],
        );
        let strip = fill(
            self.get("strip_format"),
            &[("page", "102"), ("letter", "X"), ("counter", "1")],
        );
        out.push(strings::format(
            key!("wizard-example-device"),
            &[&format!("-{device}")],
        ));
        out.push(strings::format(
            key!("wizard-example-strip"),
            &[&format!("-{strip}")],
        ));
        if let Some(FieldKind::Choice(styles)) = field_meta("xref").map(|f| f.kind) {
            for style in styles {
                let place = xref_example(style);
                let name = strings::text(Key::run_time(&format!("choice-xref-{style}")));
                out.push(strings::format(key!("wizard-example-xref"), &[name, &place]));
            }
        }
        out
    }

    /// The structure step's example: the nodes, then the page tree the sections make, with the report pages in
    /// their sections.
    fn structure_example(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (sign, field, text) in [
            ("=", "function_node", key!("wizard-example-node-function")),
            ("+", "location_node", key!("wizard-example-node-location")),
        ] {
            let code = self.get(field);
            if !code.is_empty() {
                out.push(strings::format(text, &[&format!("{sign}{code}")]));
            }
        }
        let sections = match parse_sections(self.get("sections")) {
            Ok(sections) => sections,
            Err(why) => {
                out.push(strings::text(why).to_owned());
                return out;
            }
        };
        let reports = self.report_layout();
        let page = |folio: &u32, title: &str| format!("    {folio} {}", title.replace(" {n}", ""));
        let outside: Vec<String> = reports
            .iter()
            .filter(|(_, folio, _)| !sections.iter().any(|s| s.first <= *folio && *folio <= s.last))
            .map(|(_, folio, title)| page(folio, strings::text(*title)))
            .collect();
        if !outside.is_empty() {
            out.push(strings::text(key!("wizard-example-outside")).to_owned());
            out.extend(outside);
        }
        for s in &sections {
            out.push(strings::format(
                key!("wizard-example-section"),
                &[
                    &s.number.to_string(),
                    &s.title,
                    &s.first.to_string(),
                    &s.last.to_string(),
                ],
            ));
            out.push(format!(
                "    {}",
                strings::format(key!("wizard-example-divider"), &[&s.first.to_string()])
            ));
            out.extend(
                reports
                    .iter()
                    .filter(|(_, folio, _)| s.first <= *folio && *folio <= s.last)
                    .map(|(_, folio, title)| page(folio, strings::text(*title))),
            );
        }
        out
    }

    /// The reports step's example: each report with its page and what it lists, then the chosen check level and what it
    /// stops.
    fn reports_example(&self) -> Vec<String> {
        let mut out: Vec<String> = if self.get("report_blocks") == "standard" {
            self.report_layout()
                .into_iter()
                .map(|(kind, folio, _)| {
                    strings::format(
                        key!("wizard-example-report"),
                        &[
                            &folio.to_string(),
                            strings::text(Key::run_time(&format!(
                                "wizard-report-{}",
                                kind.name().unwrap_or_default()
                            ))),
                        ],
                    )
                })
                .collect()
        } else {
            vec![strings::text(key!("wizard-example-reports-none")).to_owned()]
        };
        out.push(strings::text(key!("wizard-example-checks")).to_owned());
        let level = self.get(CHECK_SCHEME_FIELD);
        out.push(strings::format(
            key!("wizard-example-check-level"),
            &[
                strings::scheme_words(level),
                level_sentence(level).unwrap_or_default(),
            ],
        ));
        out
    }
}

/// The sample project with the draft's settings applied, for the live preview (doc 16 section 9.2: "rendered with
/// the current choices on a fork"). It is a separate read-only session; the project the user may have open is not
/// touched.
struct Preview {
    /// The [`Draft::preview_key`] it was built for.
    key: String,
    /// The session, or why there is none (no sample project, a command was refused).
    session: Result<Session, String>,
}

/// The wizard while it is open: the step, the draft and the live preview.
pub struct Wizard {
    pub(crate) step: Step,
    /// The furthest step reached since the wizard opened: the steps before it are done.
    pub(crate) furthest: Step,
    pub(crate) draft: Draft,
    pub(crate) example: ExamplePage,
    preview: Option<Preview>,
    preview_rev: u64,
    pub(crate) error: Option<String>,
    /// A field's text the draft refused (field, text): the field keeps showing it with [`Wizard::error`] under it, and
    /// the wizard stays on its step until the field holds a value it takes.
    pub(crate) refused: Option<(String, String)>,
    /// The template directory once `wizard.finish` wrote it; the wizard then stays on the review step.
    pub(crate) finished: Option<PathBuf>,
    /// Whether new projects start from the template once it is made (the last step's box, on at first).
    pub(crate) use_for_new: bool,
    /// The folder the template's own folder is made in, when Browse… chose one; else the user's templates folder.
    pub(crate) folder: Option<PathBuf>,
    /// The name the person typed for the template (its name in the list and its folder's); `None` while the name is
    /// the one made from the company's name.
    pub(crate) name: Option<String>,
    /// Whether Close asks what becomes of the answers (the window, a wizard with answers in it).
    pub(crate) closing: bool,
}

/// The example pages of the sample project the preview shows, in the order of the switch over it: the cover page
/// (the title page, folio 1), the wire colour and size table (the page the standard's report blocks give it,
/// [`STANDARD_WIRE_TABLE`]) and a schematic page (folio 102).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExamplePage {
    /// The cover page.
    Cover,
    /// The wire colour and size table.
    WireTable,
    /// A schematic page.
    Page,
}

impl ExamplePage {
    /// Every example page, in the order of the switch.
    pub const ALL: [ExamplePage; 3] = [ExamplePage::Cover, ExamplePage::WireTable, ExamplePage::Page];

    /// Its word, as `wizard.set {"field": "preview", "value": <word>}` takes it.
    pub fn word(self) -> &'static str {
        match self {
            ExamplePage::Cover => "cover",
            ExamplePage::WireTable => "wire_table",
            ExamplePage::Page => "page",
        }
    }

    /// The example page of `word` ([`Self::word`]).
    pub fn from_word(word: &str) -> Option<ExamplePage> {
        Self::ALL.into_iter().find(|e| e.word() == word)
    }

    /// The key of its name on the switch.
    pub fn label_key(self) -> Key<'static> {
        match self {
            ExamplePage::Cover => key!("wizard-preview-cover"),
            ExamplePage::WireTable => key!("wizard-preview-wire-table"),
            ExamplePage::Page => key!("wizard-preview-page"),
        }
    }

    /// The folio of the sample project it shows.
    pub fn folio(self) -> String {
        match self {
            ExamplePage::Cover => "1".to_owned(),
            ExamplePage::WireTable => STANDARD_WIRE_TABLE.1.to_string(),
            ExamplePage::Page => "102".to_owned(),
        }
    }
}

impl Wizard {
    /// A wizard at `step` over `draft`.
    pub fn new(draft: Draft, step: Step) -> Wizard {
        Wizard {
            step,
            furthest: step,
            draft,
            example: step.example_page().unwrap_or(ExamplePage::Page),
            preview: None,
            preview_rev: 0,
            error: None,
            refused: None,
            finished: None,
            use_for_new: true,
            folder: None,
            name: None,
            closing: false,
        }
    }

    /// Whether Close asks what becomes of the answers: the bar then says they are kept and offers to drop them.
    pub fn closing(&self) -> bool {
        self.closing
    }

    /// Whether the person has answered anything: a draft that is not the defaults.
    pub fn has_answers(&self) -> bool {
        self.draft != Draft::default()
    }

    /// The basic project directory once the wizard has finished.
    pub fn finished_dir(&self) -> Option<&Path> {
        self.finished.as_deref()
    }

    /// Whether new projects start from the template once it is made.
    pub fn use_for_new(&self) -> bool {
        self.use_for_new
    }

    /// Why the choice of [`Self::use_for_new`] is greyed: the template is made; `None` before.
    pub fn use_for_new_reason(&self) -> Option<Key<'static>> {
        self.finished
            .is_some()
            .then_some(key!("reason-wizard-use-for-new"))
    }

    /// The review step's lines: [`Draft::review`], with the check level `written` when a `person` presses Create (the
    /// window; `project.checks.set` is `HumanOnly`, so a script's template keeps it out).
    pub fn review(&self, person: bool) -> Vec<ReviewLine> {
        let mut lines = self.draft.review();
        for line in &mut lines {
            if line.key == CHECK_SCHEME_FIELD {
                line.written = person;
            }
        }
        lines
    }

    /// The step on show.
    pub fn step(&self) -> Step {
        self.step
    }

    /// Whether `step` is done: the reader went past it, or the basic project is written.
    pub fn is_done(&self, step: Step) -> bool {
        self.finished.is_some() || step < self.furthest
    }

    /// Shows `step`: it is reached, and a step whose settings one example page shows turns to that page.
    pub(crate) fn go_to(&mut self, step: Step) {
        self.step = step;
        self.furthest = self.furthest.max(step);
        if let Some(example) = step.example_page() {
            self.example = example;
        }
    }

    /// The worked example of the step on show ([`Draft::example`]), with `typed`, the text of a field still being
    /// typed (field, text), in place of its value: a text the field refuses puts its reason first and leaves the
    /// value as it was.
    pub fn example(&self, typed: Option<(&str, &str)>) -> Vec<String> {
        let Some((field, text)) = typed.filter(|(f, _)| *f != LOGO_FIELD) else {
            return self.draft.example(self.step);
        };
        let mut draft = self.draft.clone();
        match draft.set(field, text) {
            Ok(()) => draft.example(self.step),
            Err(why) => {
                let mut out = vec![why.words()];
                out.extend(self.draft.example(self.step));
                out
            }
        }
    }

    /// The draft.
    pub fn draft(&self) -> &Draft {
        &self.draft
    }

    /// The text of the last refused edit or failed finish, if any.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The field whose text the draft refused, with that text (the field shows it, the error under it).
    pub fn refused(&self) -> Option<(&str, &str)> {
        self.refused.as_ref().map(|(f, t)| (f.as_str(), t.as_str()))
    }

    /// The example page the preview shows.
    pub fn example_page(&self) -> ExamplePage {
        self.example
    }

    /// The folio the preview shows.
    pub fn preview_folio(&self) -> String {
        self.example.folio()
    }

    /// A number that changes whenever the preview session is rebuilt (the page view's cache tag).
    pub fn preview_rev(&self) -> u64 {
        self.preview_rev
    }

    /// Brings the preview up to date with the draft: opens the sample project read-only and applies the settings
    /// commands of the draft, when the draft's settings changed since the last build. `None` for `sample` means
    /// there is no sample project.
    pub(crate) fn ensure_preview(&mut self, sample: Option<&Path>, app_version: &str) {
        let key = self.draft.preview_key();
        if self.preview.as_ref().is_some_and(|p| p.key == key) {
            return;
        }
        let session = match sample {
            None => Err(strings::text(key!("wizard-preview-no-sample")).to_owned()),
            Some(dir) => build_preview(dir, app_version, &self.draft),
        };
        self.preview_rev += 1;
        self.preview = Some(Preview { key, session });
    }

    /// The display list of the preview page (phase 1 of the page view).
    ///
    /// # Errors
    ///
    /// The text of why there is no preview, and on the wire table, a standard without a colour or size profile, whose
    /// projects hold no such table.
    pub fn preview_content(&self) -> Result<ExportPages, String> {
        if self.example == ExamplePage::WireTable && !self.draft.has_wire_profile() {
            return Err(strings::text(key!("wizard-preview-no-wire-table")).to_owned());
        }
        let Some(Preview {
            session: Ok(session), ..
        }) = &self.preview
        else {
            return match &self.preview {
                Some(Preview { session: Err(e), .. }) => Err(e.clone()),
                _ => Err(strings::text(key!("wizard-preview-no-sample")).to_owned()),
            };
        };
        session
            .export_pages(&ExportOptions {
                pages: PageSelection::Folios(vec![self.preview_folio()]),
                ..ExportOptions::default()
            })
            .map_err(|e| e.to_string())
    }
}

fn build_preview(dir: &Path, app_version: &str, draft: &Draft) -> Result<Session, String> {
    let (mut session, _report) = Session::open_read_only(dir, app_version)
        .map_err(|_| strings::text(key!("wizard-preview-no-sample")).to_owned())?;
    let mut cmds = draft.preview_commands();
    let rev = draft.get("first_revision");
    match session.open_revision_info() {
        Some((id, label)) if label != rev => {
            cmds.push(Box::new(SetFields {
                kind: KindName::Revision,
                targets: vec![Id::from_uuid(id)],
                path: "label".to_owned(),
                value: Value::String(rev.to_owned()),
                copies: Vec::new(),
            }));
        }
        Some(_) => {}
        None => {
            cmds.push(Box::new(AnyCommand::named::<CreateRevision>(
                json!({ "label": rev }),
            )));
        }
    }
    run_commands(&mut session, "wizard-preview", &cmds)?;
    Ok(session)
}

fn preset_colour_value(choice: &str) -> Option<Value> {
    let text = match choice {
        "sample" => COLOUR_PROFILE_SAMPLE,
        other => SHIPPED_COLOUR_PROFILES
            .iter()
            .find(|(c, _)| *c == other)
            .map(|(_, text)| *text)?,
    };
    serde_json::from_str(text).ok()
}

fn company_colours_of(profile: &Value) -> Vec<crate::wire_colours::CompanyColour> {
    profile["codes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            Some(crate::wire_colours::CompanyColour {
                code: c.get("code")?.as_str()?.to_owned(),
                base: c.get("base")?.as_str()?.to_owned(),
                shade: c.get("shade").and_then(Value::as_str).map(str::to_owned),
            })
        })
        .collect()
}

fn is_known_colour_code(code: &str, declared: &[crate::wire_colours::CompanyColour]) -> bool {
    crate::wire_colours::IEC_CODES.contains(&code) || code == "DBU" || declared.iter().any(|c| c.code == code)
}

fn parse_colour_codes(input: &str, declared: &[crate::wire_colours::CompanyColour]) -> Option<Vec<String>> {
    let upper = input.trim().to_ascii_uppercase();
    if upper.is_empty() {
        return None;
    }
    let parts: Vec<&str> = upper
        .split(['/', '+', ' ', '\t'])
        .filter(|s| !s.is_empty())
        .collect();
    let codes: Vec<String> = if parts.len() == 1 && !is_known_colour_code(parts[0], declared) {
        let whole = parts[0];
        let mut split = None;
        for (i, _) in whole.char_indices().skip(1) {
            let (a, b) = whole.split_at(i);
            if is_known_colour_code(a, declared) && is_known_colour_code(b, declared) {
                split = Some(vec![a.to_owned(), b.to_owned()]);
                break;
            }
        }
        split?
    } else if matches!(parts.len(), 1 | 2) && parts.iter().all(|c| is_known_colour_code(c, declared)) {
        parts.into_iter().map(str::to_owned).collect()
    } else {
        return None;
    };
    Some(codes)
}

/// The window's language, the one the wizard's example is written in.
fn window_language() -> Option<ew_api::output::LangTag> {
    strings::rule_language().parse().ok()
}

/// A multi-language member of profile data in the window's language, read as the printed table reads it.
fn profile_ml(value: &Value) -> String {
    ew_api::output::profile_text(value, window_language().as_ref())
}

/// A row's colour in the window's language, lower case: its name as the printed table prints it, else the words of
/// its codes.
fn profile_colour_text(profile: &Value, row: &Value) -> String {
    let name = profile_ml(&row["colour_name"]);
    if !name.is_empty() {
        return name.to_lowercase();
    }
    serde_json::from_value::<ew_api::symbols::schema::ColourSpec>(row["colour"].clone())
        .ok()
        .and_then(|spec| ew_api::output::profile_colour_words(Some(profile), &spec, " / "))
        .and_then(|text| {
            ew_api::output::in_languages(&text)
                .text_for(&window_language()?)
                .map(str::to_lowercase)
        })
        .unwrap_or_default()
}

fn title_colour_words(text: &str) -> String {
    text.split(" / ")
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

/// Runs model commands on `session` as one command log, one undo step each, origin `CmdLog`.
///
/// # Errors
///
/// The text of the first refusal, with the command's name.
pub(crate) fn run_commands(
    session: &mut Session,
    label: &str,
    commands: &[Box<dyn DynCommand>],
) -> Result<(), String> {
    for command in commands {
        let cmd = command.name();
        let text = Draft::cmdlog(label, std::slice::from_ref(command))
            .map_err(|e| strings::format(key!("wizard-error-command"), &[cmd, &e.to_string()]))?;
        let log = CmdLog::parse(&text)
            .map_err(|e| strings::format(key!("wizard-error-command"), &[cmd, &e.to_string()]))?;
        // The command's error in the window's language.
        session.run_script(&log, label).map_err(|e| {
            let why = match &e {
                ew_api::CmdLogError::Refused { error, .. } | ew_api::CmdLogError::Failed { error, .. } => {
                    crate::shell::tools::command_error_words(error)
                }
                ew_api::CmdLogError::Reference { text: Some(t), .. } => {
                    crate::shell::tools::rejected_words(t)
                }
                other => other.to_string(),
            };
            strings::format(key!("wizard-error-command"), &[cmd, &why])
        })?;
    }
    Ok(())
}

/// One line of the review step.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReviewLine {
    /// The step of the field.
    pub step: Step,
    /// The field's name (the `field` of `wizard.set`).
    pub key: &'static str,
    /// The field's label.
    pub label: String,
    /// Its value as shown.
    pub value: String,
    /// Whether the value is written to the basic project today.
    pub written: bool,
}

impl ReviewLine {
    /// The line as the review step shows it: what was chosen, in words ("Decimal separator: Point, as in 0.75").
    pub fn sentence(&self) -> String {
        strings::format(key!("wizard-review-line"), &[&self.label, &self.value])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The commands as (name, parameters) pairs, the form the tests below read them in.
    fn pairs(commands: Vec<Box<dyn DynCommand>>) -> Vec<(String, Value)> {
        commands
            .into_iter()
            .map(|c| {
                (
                    c.name().to_owned(),
                    c.to_json().expect("a command has a JSON form"),
                )
            })
            .collect()
    }

    #[test]
    fn every_field_has_texts_and_a_valid_default() {
        for f in FIELDS {
            assert!(
                strings::lookup(f.label_key.as_str()).is_some(),
                "label of {}",
                f.key
            );
            assert_eq!(validate(f, f.default), Ok(()), "default of {}", f.key);
            if let FieldKind::Choice(choices) = f.kind {
                for c in choices {
                    assert!(
                        strings::lookup(&format!("choice-{}-{c}", f.key)).is_some(),
                        "choice {c} of {}",
                        f.key
                    );
                }
            }
        }
        for s in Step::ALL {
            assert!(strings::lookup(s.title_key().as_str()).is_some());
            assert!(strings::lookup(s.hint_key().as_str()).is_some());
            assert!(strings::lookup(s.later_key().as_str()).is_some());
        }
        for (kind, _, _) in STANDARD_REPORT_LAYOUT.iter().chain([&STANDARD_WIRE_TABLE]) {
            let kind = kind.name().unwrap_or_default();
            assert!(
                strings::lookup(&format!("wizard-report-{kind}")).is_some(),
                "{kind}"
            );
        }
        if let Some(FieldKind::Choice(levels)) = field_meta(CHECK_SCHEME_FIELD).map(|f| f.kind) {
            for level in levels {
                assert!(level_sentence(level).is_some(), "{level}");
            }
        }
        let mut keys: Vec<&str> = FIELDS.iter().map(|f| f.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), FIELDS.len(), "field names are unique");
        // The steps are numbered without a gap.
        let numbers: Vec<usize> = Step::ALL.iter().map(|s| s.number()).collect();
        assert_eq!(numbers, (1..=Step::ALL.len()).collect::<Vec<_>>());
    }

    #[test]
    fn every_step_shows_what_its_settings_make() {
        let mut d = Draft::default();
        let lines = |d: &Draft, step| d.example(step).join("\n");
        d.set("company_name", "Example Panels").unwrap();
        assert!(lines(&d, Step::Company).contains("Company: Example Panels"));
        // The colour profile's rows are read from its data, and change with the profile.
        let sample = lines(&d, Step::Colour);
        assert!(
            sample.contains("24 VDC: Positive dark blue, Signal dark blue, 0V white"),
            "{sample}"
        );
        d.set("colour", "en60204-machine").unwrap();
        let machine = lines(&d, Step::Colour);
        assert!(machine.contains("AC control: Control red"), "{machine}");
        assert!(machine.contains("not yet checked"), "{machine}");
        d.set("colour", "default").unwrap();
        assert!(lines(&d, Step::Colour).contains("the table shows no colours"));
        d.set("csa_mains", "2.5").unwrap();
        assert!(lines(&d, Step::Size).contains("0.75 mm² and a mains wire 2.5 mm²"));
        let numbering = lines(&d, Step::Numbering);
        assert!(
            numbering.contains("The third contactor on page 102 is named -102K3."),
            "{numbering}"
        );
        assert!(
            numbering.contains("The first terminal strip on page 102 is named -X1021."),
            "{numbering}"
        );
        assert!(
            numbering.contains(
                "QET style: a contact drawn on page 102 in row A, column 1 is referred to as 102-A1."
            )
        );
        assert!(numbering.contains(
            "EPLAN style: a contact drawn on page 102 in row A, column 1 is referred to as /102.A1."
        ));
        let structure = lines(&d, Step::Structure);
        assert!(structure.contains("=P01: the function node"), "{structure}");
        assert!(
            structure.contains(
                "Section 9, Nomenclature: pages 900 to 999\n    900 divider page\n    901 Partlist"
            ),
            "{structure}"
        );
        assert!(
            structure.contains("Outside the sections\n    2 Table of Contents"),
            "{structure}"
        );
        assert!(lines(&d, Step::Revisions).contains("reads V1.0"));
        d.set("date_format", "iso8601").unwrap();
        d.set("decimal", "comma").unwrap();
        let formats = lines(&d, Step::Languages);
        assert!(
            formats.contains("2026-03-14") && formats.contains("1,5 mm²"),
            "{formats}"
        );
        let reports = lines(&d, Step::Reports);
        assert!(
            reports.contains("Page 901, parts list: every part with its quantity"),
            "{reports}"
        );
        assert!(reports.contains("Pre-delivery: "), "{reports}");
        // Every step but the review has a result.
        for step in Step::ALL {
            assert_eq!(d.example(step).is_empty(), step == Step::Review, "{step:?}");
        }
    }

    #[test]
    fn the_example_follows_a_value_being_typed_and_says_why_one_is_refused() {
        let mut w = Wizard::new(Draft::default(), Step::Numbering);
        let typed = w
            .example(Some(("device_format", "{page}-{letter}{counter}")))
            .join("\n");
        assert!(typed.contains("is named -102-K3."), "{typed}");
        let half = w.example(Some(("device_format", "{page}{let"))).join("\n");
        assert!(
            half.starts_with(strings::text(key!("wizard-error-format"))),
            "{half}"
        );
        assert!(half.contains("-102K3"), "the committed value stays: {half}");
        // Going forward marks the steps passed as done, and the colour step turns the example to the wire table.
        assert!(w.is_done(Step::Company) && !w.is_done(Step::Numbering));
        w.go_to(Step::Colour);
        assert_eq!(w.example_page(), ExamplePage::WireTable);
        w.go_to(Step::Reports);
        w.go_to(Step::Company);
        assert!(w.is_done(Step::Structure) && !w.is_done(Step::Reports));
    }

    #[test]
    fn validation_refuses_bad_values_with_a_reason() {
        let mut d = Draft::default();
        assert_eq!(d.set("csa_control", "0"), Err(key!("wizard-error-csa").into()));
        assert_eq!(d.set("csa_control", "0.5"), Ok(()));
        assert_eq!(d.set("csa_mains", "abc"), Err(key!("wizard-error-csa").into()));
        assert_eq!(
            d.set("device_format", "{page}{letter}"),
            Err(key!("wizard-error-format").into())
        );
        assert_eq!(
            d.set("device_format", "{letter}{counter}"),
            Err(key!("wizard-error-format").into())
        );
        assert_eq!(d.set("device_format", "{page}-{letter}{counter}"), Ok(()));
        assert_eq!(
            d.set("device_format", "{page}{letter}{counter"),
            Err(key!("wizard-error-format").into())
        );
        assert_eq!(
            d.set("function_node", "P 01"),
            Err(key!("wizard-error-node").into())
        );
        assert_eq!(d.set("function_node", ""), Ok(()));
        assert_eq!(d.set("xref", "kicad"), Err(key!("wizard-error-choice").into()));
        assert_eq!(
            d.set("first_revision", "V 1"),
            Err(key!("wizard-error-revision").into())
        );
        assert_eq!(
            d.set("first_revision", "01"),
            Err(key!("wizard-error-revision").into())
        );
        assert_eq!(d.set("first_revision", "V0.1"), Ok(()));
        assert_eq!(
            d.set("sections", "1 100-99 X"),
            Err(key!("wizard-error-sections").into())
        );
        assert_eq!(
            d.set("sections", "1 100-199 A\n2 150-250 B"),
            Err(key!("wizard-error-sections").into())
        );
        assert_eq!(
            d.set("sections", "1 100-199 A\n1 200-299 B"),
            Err(key!("wizard-error-sections").into())
        );
        assert_eq!(d.set("sections", "1 100-199 A\n2 200-299 B"), Ok(()));
        assert_eq!(d.set("nope", "x"), Err(key!("wizard-error-field").into()));
        assert_eq!(d.get("csa_control"), "0.5");
    }

    /// The words of the refusal of `value` in `field`, which the draft keeps out.
    fn refused_words(d: &mut Draft, field: &str, value: &str) -> String {
        let before = d.get(field).to_owned();
        let words = d.set(field, value).unwrap_err().words();
        assert_eq!(d.get(field), before);
        words
    }

    #[test]
    fn a_section_stays_clear_of_the_front_matter_that_the_report_blocks_make() {
        let mut d = Draft::default();
        assert!(d.has_wire_profile());
        let front = format!(
            "{} {}; {} {}",
            STANDARD_REPORT_LAYOUT[0].1,
            strings::text(STANDARD_REPORT_LAYOUT[0].2).replace(" {n}", ""),
            STANDARD_WIRE_TABLE.1,
            strings::text(STANDARD_WIRE_TABLE.2)
        );
        let after = format!("folio {} or later", STANDARD_WIRE_TABLE.1 + 1);
        // On the table of contents, on the wire table, and from before them: refused while typed, in words.
        for sections in ["1 2-99 Power", "1 3-99 Power", "1 1-99 Power"] {
            let words = refused_words(&mut d, "sections", sections);
            assert!(words.contains(&front) && words.contains(&after), "{words}");
        }
        // Clear of them, the project builds its divider page on a folio of its own.
        d.set("sections", "1 4-99 Power").unwrap();
        // Without a profile there is no wire table: folio 3 is free, and the wire table cannot come back over it.
        d.set("colour", "default").unwrap();
        d.set("size", "default").unwrap();
        assert!(!d.has_wire_profile());
        d.set("sections", "1 3-99 Power").unwrap();
        let words = refused_words(&mut d, "colour", "sample");
        assert!(words.contains("folio 4 or later"), "{words}");
        let words = refused_words(&mut d, "sections", "1 2-99 Power");
        assert!(words.contains("folio 3 or later"), "{words}");
        // Without the report blocks there is no front matter at all, and the blocks cannot come back over it.
        d.set("report_blocks", "none").unwrap();
        d.set("sections", "1 1-99 Power").unwrap();
        refused_words(&mut d, "report_blocks", "standard");
    }

    #[test]
    fn a_section_divider_never_takes_the_first_folio_of_a_report_block() {
        let mut d = Draft::default();
        for (_, folio, title) in &STANDARD_REPORT_LAYOUT[1..] {
            let words = refused_words(&mut d, "sections", &format!("9 {folio}-999 Lists"));
            let name = strings::text(*title).replace(" {n}", "");
            assert!(
                words.contains(&format!("folio {folio}, the first page of the report {name}")),
                "{words}"
            );
        }
        // A section that holds the blocks after its divider takes them in, as the standard's own section 9 does.
        d.set("sections", "1 100-199 Power\n9 900-999 Lists").unwrap();
        d.set("report_blocks", "none").unwrap();
        d.set("sections", "9 901-999 Lists").unwrap();
    }

    #[test]
    fn the_default_draft_is_the_sample_conventions() {
        let d = Draft::default();
        let cmds = pairs(d.commands().unwrap());
        let names: Vec<&str> = cmds.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                "library.embed",
                "project.settings.set",
                "project.settings.set",
                "project.settings.set",
                "project.settings.set",
                "project.settings.set",
                "project.settings.set",
                "structure.create_node",
                "section.create",
                "section.create",
                "section.create",
                "report_block.create",
                "report_block.create",
                "report_block.create",
                "report_block.create",
                "report_block.create",
                "report_block.create",
                "report_block.create",
                "report_block.create",
                "report_block.create",
                "report_block.create",
                "revision.create"
            ]
        );
        // The standard layout, each block with its form and the title block it names from the library.
        let blocks: Vec<&Value> = cmds
            .iter()
            .filter(|(n, _)| *n == "report_block.create")
            .map(|(_, p)| p)
            .collect();
        let layout: Vec<(u64, &str)> = blocks
            .iter()
            .map(|p| {
                (
                    p["first_folio"].as_u64().unwrap(),
                    p["source"]["kind"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            layout,
            [
                (2, "toc"),
                (3, "profile_tables"),
                (901, "parts_summary"),
                (903, "terminal_diagram"),
                (906, "cable_overview_diagrams"),
                (907, "wire_list"),
                (908, "plc_overview"),
                (909, "potential_overview"),
                (910, "structure_overview"),
                (911, "revision_overview")
            ]
        );
        assert_eq!(blocks[0].get("section"), None, "no section holds folio 2");
        assert_eq!(blocks[1].get("section"), None, "no section holds folio 3");
        assert_eq!(blocks[2]["section"], json!({"ref": "section:9"}));
        assert_eq!(blocks[2]["form"], json!(shipped_form_id(NOGRID_FRAME).unwrap()));
        let copies: Vec<&str> = blocks[2]["form_copies"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["meta"]["key"].as_str().unwrap())
            .collect();
        assert_eq!(copies, [NOGRID_FRAME, TITLE_BLOCK]);
        assert_eq!(
            cmds[0].1["copies"].as_array().map(Vec::len),
            Some(SHIPPED_FORMS.len()),
            "every shipped form parses and is embedded"
        );
        let frames = &cmds[1].1["value"];
        assert_eq!(frames["default"], json!(shipped_form_id(GRID_FRAME).unwrap()));
        assert_eq!(
            frames["per_page_type"][0]["form"],
            json!(shipped_form_id(ew_api::output::COVER_FRAME).unwrap())
        );
        assert_eq!(
            cmds[6].1["value"],
            json!({"source": "en", "date": "dd_mm_yyyy", "decimal_separator": "point"})
        );
        let numbering = &cmds[4].1["value"];
        assert_eq!(numbering["schemes"][0]["format"], "{page}{letter}{counter}");
        assert_eq!(
            numbering["schemes"][0]["rules"][0]["format"],
            "{letter}{page}{counter}"
        );
        let size = &cmds[3].1["value"];
        assert_eq!(size["key"], "company.0.75-1.5");
        assert_eq!(size["name"]["en"], "0.75/1.5");
        // The size profile with the sample's own sections is the shipped text.
        let shipped: Value = serde_json::from_str(SIZE_PROFILE_SAMPLE).unwrap();
        assert_eq!(*size, shipped);
    }

    /// The two company profile files are, byte for byte, the values of the sample project's
    /// `project.jsonl` (compact, sorted keys), and the wizard's `sample` choices write them unchanged.
    #[test]
    fn the_company_profile_files_are_the_sample_projects_values() {
        let project = include_str!("../../../fixtures/sample/sample.ew/project.jsonl");
        let project: Value = serde_json::from_str(project.lines().next().unwrap()).unwrap();
        let settings = &project["settings"];
        for (member, text) in [
            ("colour_profile", COLOUR_PROFILE_SAMPLE),
            ("size_profile", SIZE_PROFILE_SAMPLE),
        ] {
            assert_eq!(
                serde_json::to_string(&settings[member]).unwrap(),
                text,
                "{member}"
            );
        }
        let d = Draft::default();
        assert_eq!((d.get("colour"), d.get("size")), ("sample", "sample"));
        let cmds = pairs(d.commands().unwrap());
        let written: Vec<&Value> = cmds
            .iter()
            .filter(|(n, p)| {
                *n == "project.settings.set"
                    && !["numbering", "text_styles", "frames", "languages"]
                        .contains(&p["member"].as_str().unwrap_or_default())
            })
            .map(|(_, p)| &p["value"])
            .collect();
        assert_eq!(written, [&settings["colour_profile"], &settings["size_profile"]]);
    }

    #[test]
    fn the_choices_change_the_commands() {
        let mut d = Draft::default();
        d.set("colour", "default").unwrap();
        d.set("size", "default").unwrap();
        d.set("xref", "eplan").unwrap();
        d.set("location_node", "J-1").unwrap();
        let cmds = pairs(d.commands().unwrap());
        let members: Vec<&str> = cmds
            .iter()
            .filter(|(n, _)| *n == "project.settings.set")
            .filter_map(|(_, p)| p["member"].as_str())
            .collect();
        assert_eq!(
            members,
            ["frames", "numbering", "xref_format", "text_styles", "languages"]
        );
        assert_eq!(
            cmds.iter().filter(|(n, _)| *n == "structure.create_node").count(),
            2
        );
        assert_ne!(d.preview_key(), Draft::default().preview_key());
        // The company, the frame and the formats are written and reach the preview.
        let mut c = Draft::default();
        c.set("company_name", "Example Panels").unwrap();
        c.set("company_notice", "Property of Example Panels.").unwrap();
        c.set("frame", "qet-nogrid").unwrap();
        c.set("date_format", "iso8601").unwrap();
        let cmds = pairs(c.commands().unwrap());
        let company = cmds.iter().find(|(n, _)| *n == "project.company.set").unwrap();
        assert_eq!(
            company.1,
            json!({"name": "Example Panels", "notice": "Property of Example Panels."})
        );
        let member = |m: &str| {
            cmds.iter()
                .find(|(n, p)| *n == "project.settings.set" && p["member"] == m)
                .unwrap()
        };
        assert_eq!(
            member("frames").1["value"]["default"],
            json!(shipped_form_id(NOGRID_FRAME).unwrap())
        );
        assert_eq!(member("languages").1["value"]["date"], "iso8601");
        assert_ne!(c.preview_key(), Draft::default().preview_key());
        // A field that is only kept in the draft (the check scheme) does not change the preview or the commands.
        let mut e = Draft::default();
        e.set("check_scheme", "full").unwrap();
        assert_eq!(e.preview_key(), Draft::default().preview_key());
        assert_eq!(
            pairs(e.commands().unwrap()),
            pairs(Draft::default().commands().unwrap())
        );
    }

    #[test]
    fn the_shipped_profiles_and_no_report_blocks_change_the_commands() {
        let colour = |d: &Draft| {
            pairs(d.settings_commands())
                .into_iter()
                .find(|(_, p)| p["member"] == "colour_profile")
                .map(|(_, p)| p["value"]["key"].clone())
        };
        let mut d = Draft::default();
        assert_eq!(colour(&d), Some(json!("company.dbu-wh-24v")));
        d.set("colour", "en60204-machine").unwrap();
        assert_eq!(colour(&d), Some(json!("ew.en60204-1-machine")));
        d.set("colour", "iec60445-installation").unwrap();
        assert_eq!(colour(&d), Some(json!("ew.iec60445-installation")));
        assert_ne!(d.preview_key(), Draft::default().preview_key());
        d.set("report_blocks", "none").unwrap();
        assert!(
            pairs(d.commands().unwrap())
                .iter()
                .all(|(n, _)| *n != "report_block.create")
        );
        // Every shipped profile is a valid, unverified value of the member, with the project's own basis note.
        for (choice, text) in SHIPPED_COLOUR_PROFILES {
            let v: Value = serde_json::from_str(text).unwrap();
            assert_eq!(v["verified"], json!(false), "{choice}");
            assert_eq!(v["basis"], json!("standard"), "{choice}");
            assert!(v["rows"].as_array().is_some_and(|r| r.len() >= 8), "{choice}");
        }
    }

    /// A standard with a colour or a size profile gives its projects the wire colour and size table on a page of its
    /// own, and its reports step and page tree say so; a standard with neither gives none, and the example's wire table
    /// says why.
    #[test]
    fn the_wire_table_is_a_block_of_the_standard_where_it_has_a_profile() {
        let table = |d: &Draft| {
            pairs(d.commands().unwrap())
                .into_iter()
                .filter(|(n, p)| *n == "report_block.create" && p["source"]["kind"] == "profile_tables")
                .map(|(_, p)| p["first_folio"].clone())
                .collect::<Vec<_>>()
        };
        let mut d = Draft::default();
        assert_eq!(table(&d), [json!(STANDARD_WIRE_TABLE.1)]);
        let reports = d.example(Step::Reports).join("\n");
        assert!(
            reports.contains(&format!("Page {}, wire colours and sizes", STANDARD_WIRE_TABLE.1)),
            "{reports}"
        );
        d.set("colour", "default").unwrap();
        assert_eq!(table(&d).len(), 1, "the size profile alone has a table");
        d.set("size", "default").unwrap();
        assert!(table(&d).is_empty());
        assert!(
            !d.example(Step::Reports)
                .join("\n")
                .contains("wire colours and sizes")
        );
        let mut w = Wizard::new(d, Step::Colour);
        assert_eq!(w.example_page(), ExamplePage::WireTable);
        w.ensure_preview(None, "0");
        assert_eq!(
            w.preview_content().err().as_deref(),
            Some(strings::text(key!("wizard-preview-no-wire-table")))
        );
    }

    #[test]
    fn the_logo_field_reads_its_file_and_reaches_the_company_command() {
        let dir = ew_testdir::Tmp::new("ew-wizard-logo");
        let svg = dir.join("logo.svg");
        std::fs::write(
            &svg,
            br#"<svg viewBox="0 0 40 10"><rect width="40" height="10"/></svg>"#,
        )
        .unwrap();
        let text = dir.join("notes.txt");
        std::fs::write(&text, b"not an image").unwrap();
        let mut d = Draft::default();
        assert_eq!(
            d.set(LOGO_FIELD, &text.to_string_lossy()),
            Err(key!("wizard-error-logo").into())
        );
        assert_eq!(
            d.set(LOGO_FIELD, &dir.join("missing.svg").to_string_lossy()),
            Err(key!("wizard-error-logo").into())
        );
        assert_eq!(d.get(LOGO_FIELD), "", "a refused file leaves the field as it was");
        // A file above the 512 KiB limit is refused by its size, before it is read.
        let big = dir.join("big.svg");
        let mut bytes = b"<svg viewBox='0 0 1 1'>".to_vec();
        bytes.resize(ew_api::MAX_LOGO_BYTES + 1, b' ');
        std::fs::write(&big, &bytes).unwrap();
        assert_eq!(
            d.set(LOGO_FIELD, &big.to_string_lossy()),
            Err(key!("wizard-error-logo-size").into())
        );
        bytes.truncate(ew_api::MAX_LOGO_BYTES);
        std::fs::write(&big, &bytes).unwrap();
        assert_eq!(
            d.set(LOGO_FIELD, &big.to_string_lossy()),
            Ok(()),
            "the limit itself passes"
        );
        d.set(LOGO_FIELD, "").unwrap();
        // A saved draft whose logo file is gone drops the logo and says so.
        let gone = Draft::from_json(&format!(
            "{{\"$schema\":\"{DRAFT_SCHEMA}\",\"step\":0,\"values\":{{\"company_logo\":{}}}}}",
            json!(dir.join("moved.svg").to_string_lossy())
        ))
        .unwrap()
        .0;
        assert!(gone.logo_lost() && gone.get(LOGO_FIELD).is_empty());
        assert!(!Draft::default().logo_lost());
        d.set(LOGO_FIELD, &svg.to_string_lossy()).unwrap();
        assert!(!d.logo_is_raster());
        let company = pairs(d.preview_commands())
            .into_iter()
            .find(|(n, _)| *n == "project.company.set")
            .unwrap()
            .1;
        let bytes = std::fs::read(&svg).unwrap();
        assert_eq!(company, json!({"logo": ew_api::base64_encode(&bytes)}));
        assert!(
            !d.preview_key().contains(&ew_api::base64_encode(&bytes)),
            "the preview key carries a digest, not the file"
        );
        assert_ne!(d.preview_key(), Draft::default().preview_key());
        let review = d.review();
        let line = review.iter().find(|l| l.key == LOGO_FIELD).unwrap();
        assert_eq!((line.value.as_str(), line.written), ("logo.svg", true));
        // The draft file keeps the path; reading it back reads the file again.
        let (back, _) = Draft::from_json(&d.to_json(Step::Company)).unwrap();
        assert_eq!(back, d);
        d.set(LOGO_FIELD, "").unwrap();
        assert_eq!(
            pairs(d.preview_commands()),
            pairs(Draft::default().preview_commands())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A refused SVG logo says what the rejecter found and how to export it again, as the asset gate words it.
    #[test]
    fn a_refused_svg_logo_says_how_to_export_again() {
        use ew_api::SvgHazard as H;
        let dir = ew_testdir::Tmp::new("ew-wizard-logo-svg");
        let cases = [
            (
                r#"<?xml version="1.0"?><!DOCTYPE svg [ <!ENTITY ns_svg "http://www.w3.org/2000/svg"> ]><svg xmlns="&ns_svg;" viewBox="0 0 4 4"/>"#,
                H::Entity,
            ),
            (
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><foreignObject width="4" height="4"/></svg>"#,
                H::ForeignObject,
            ),
            (
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4" onload="x()"/>"#,
                H::EventAttribute,
            ),
            (
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><image href="https://example.invalid/a.png" width="4" height="4"/></svg>"#,
                H::ExternalReference,
            ),
            (
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><path d="M0 0 A1e30 1 0 0 1 2 2"/></svg>"#,
                H::HugeNumber,
            ),
        ];
        for (i, (svg, hazard)) in cases.iter().enumerate() {
            let path = dir.join(format!("logo-{i}.svg"));
            std::fs::write(&path, svg.as_bytes()).unwrap();
            let refused = Draft::default().set(LOGO_FIELD, &path.to_string_lossy());
            let want = ew_api::asset_error_text(&ew_api::AssetError::UnsafeSvg(*hazard));
            assert_eq!(refused, Err(Refusal::Logo(want)), "{hazard:?}");
            let words = refused.unwrap_err().words();
            assert!(
                words.starts_with("The logo is not accepted: the SVG file is refused: ")
                    && words.contains("SVG"),
                "{hazard:?}: {words}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_company_command_sends_only_the_members_the_draft_names() {
        // A notice alone must not send an empty name, which would erase the project's panel-builder name.
        let company = |d: &Draft| {
            pairs(d.preview_commands())
                .into_iter()
                .find(|(n, _)| *n == "project.company.set")
                .map(|(_, p)| p)
        };
        let mut d = Draft::default();
        assert_eq!(company(&d), None);
        d.set("company_notice", "Property of Example Panels.").unwrap();
        assert_eq!(
            company(&d),
            Some(json!({"notice": "Property of Example Panels."}))
        );
        let mut d = Draft::default();
        d.set("company_name", "Example Panels").unwrap();
        assert_eq!(company(&d), Some(json!({"name": "Example Panels"})));
    }

    #[test]
    fn the_draft_round_trips_and_drops_what_is_not_valid() {
        let mut d = Draft::default();
        d.set("company_name", "Example Panels").unwrap();
        d.set("csa_mains", "2.5").unwrap();
        let text = d.to_json(Step::Numbering);
        assert!(text.ends_with('\n'));
        let (back, step) = Draft::from_json(&text).unwrap();
        assert_eq!(back, d);
        assert_eq!(step, Step::Numbering);
        assert_eq!(back.to_json(step), text);
        let damaged = r#"{"$schema":"ew.wizard-draft/1","step":99,"values":{"csa_mains":"x","colour":"default","nope":"1"}}"#;
        let (back, step) = Draft::from_json(damaged).unwrap();
        assert_eq!(step, Step::Company);
        assert_eq!(back.get("csa_mains"), "1.5", "an invalid value keeps the default");
        assert_eq!(back.get("colour"), "default");
        assert!(Draft::from_json("{}").is_none());
        assert!(Draft::from_json("not json").is_none());
    }

    #[test]
    fn the_review_marks_what_is_written() {
        let review = Draft::default().review();
        assert_eq!(review.len(), FIELDS.len());
        let by = |label: &str| review.iter().find(|l| l.label == label).unwrap().clone();
        assert!(by(strings::text(key!("wizard-field-xref"))).written);
        // Every field is written but the check scheme, whose command is `HumanOnly` (ADR-0008 am. 3).
        for f in FIELDS {
            assert_eq!(f.written, f.key != "check_scheme", "{}", f.key);
        }
        assert!(by(strings::text(key!("wizard-field-company-name"))).written);
        assert!(!by(strings::text(key!("wizard-field-check-scheme"))).written);
        assert_eq!(by(strings::text(key!("wizard-field-company-name"))).value, "none");
    }

    /// Every line of the review says what was chosen in words: a choice by its label, an empty field as "none", a
    /// numbering format with the tag it gives, the sections by number, title and pages; none is a bare sample.
    #[test]
    fn the_review_lines_read_as_sentences() {
        let review = Draft::default().review();
        let line = |key: &str| review.iter().find(|l| l.key == key).unwrap().sentence();
        assert_eq!(line("decimal"), "Decimal separator: Point, as in 0.75");
        assert_eq!(
            line("date_format"),
            "Date format: Day-month-year, as in 14-03-2026"
        );
        assert_eq!(line("location_node"), "Location node (+): none");
        assert_eq!(
            line("device_format"),
            "Device numbering format: {page}{letter}{counter}, as in -102K3"
        );
        assert_eq!(
            line("sections"),
            "Sections: Section 1, Wiring Definition: pages 100 to 199; Section 2, Pneumatics: pages 200 to 299; \
             Section 9, Nomenclature: pages 900 to 999"
        );
        for l in &review {
            assert_ne!(l.value, "-", "{}", l.key);
            assert!(l.sentence().starts_with(&format!("{}: ", l.label)), "{}", l.key);
        }
    }

    #[test]
    fn custom_colour_profile_seeds_edits_and_round_trips() {
        let mut d = Draft::default();
        d.set("colour", "iec60445-installation").unwrap();
        d.set("colour", "custom").unwrap();
        let unedited = d.colour_value().expect("custom profile");
        assert_eq!(unedited["verified"], json!(false));
        assert!(unedited.get("basis_note").is_some(), "unedited keeps basis_note");
        assert_eq!(unedited["standards"], json!({ "en": "IEC 60445 / IEC 60757" }));
        let unedited_example = d.example(Step::Colour).join("\n");
        assert!(unedited_example.contains("IEC 60445"), "{unedited_example}");
        assert!(unedited_example.contains("not yet checked"), "{unedited_example}");

        let before = d.custom_colour_rows();
        assert!(!before.is_empty());
        assert!(d.set_colour_row(0, "NOTACOLOUR").is_err());
        // Invalid edit keeps preset metadata intact.
        assert_eq!(
            d.colour_value().unwrap()["standards"],
            json!({ "en": "IEC 60445 / IEC 60757" })
        );

        d.set_colour_row(0, "GN/YE").unwrap();
        assert_eq!(d.custom_colour_rows()[0].code, "GN/YE");
        assert_eq!(d.custom_colour_rows()[0].swatches.len(), 2);
        let edited = d.colour_value().expect("edited custom profile");
        assert_eq!(edited["basis"], json!("company_convention"));
        assert_eq!(edited["verified"], json!(false));
        assert!(edited.get("standards").is_none(), "edited clears standards");
        assert!(edited.get("basis_note").is_none(), "edited clears basis_note");
        assert_eq!(
            edited["rows"][0]["colour_name"],
            json!({ "en": "Green / Yellow", "nl": "Groen / Geel" })
        );
        let edited_example = d.example(Step::Colour).join("\n");
        assert!(
            edited_example.contains("company's own colour convention"),
            "{edited_example}"
        );
        assert!(
            !edited_example.contains("IEC 60445") && !edited_example.contains("EN 60204"),
            "{edited_example}"
        );

        let saved = d.to_json(Step::Colour);
        let (loaded, step) = Draft::from_json(&saved).unwrap();
        assert_eq!(step, Step::Colour);
        assert_eq!(loaded.get("colour"), "custom");
        assert_eq!(loaded.custom_colour_rows()[0].code, "GN/YE");
        assert!(loaded.colour_value().unwrap().get("standards").is_none());
    }

    #[test]
    fn dutch_colour_example_uses_dutch_colour_names() {
        struct Restore;
        impl Drop for Restore {
            fn drop(&mut self) {
                strings::set_locale("en");
            }
        }
        let _restore = Restore;
        assert!(strings::set_locale("nl"));
        let mut d = Draft::default();
        d.set("colour", "sample").unwrap();
        let sample_nl = d.example(Step::Colour).join("\n");
        assert!(sample_nl.contains("donkerblauw"), "{sample_nl}");
        assert!(sample_nl.contains("wit"), "{sample_nl}");
        assert!(!sample_nl.contains("dark blue"), "{sample_nl}");

        d.set("colour", "custom").unwrap();
        d.set_colour_row(0, "RD").unwrap();
        let custom_nl = d.example(Step::Colour).join("\n");
        assert!(custom_nl.contains("rood"), "{custom_nl}");
        assert!(custom_nl.contains("eigen kleurconventie"), "{custom_nl}");
    }

    #[test]
    fn first_revision_updates_preview_key() {
        let mut d = Draft::default();
        let k1 = d.preview_key();
        d.set("first_revision", "V2.0").unwrap();
        assert_ne!(d.preview_key(), k1);
        let session = build_preview(Path::new(ew_testdir::SAMPLE), "0.0.0-test", &d)
            .expect("live revision preview builds cleanly");
        assert_eq!(
            session.open_revision_info().map(|(_, label)| label),
            Some("V2.0".to_owned())
        );
    }

    #[test]
    fn iec60445_pen_keeps_free_text_and_dutch_examples_have_no_english_words() {
        struct Restore;
        impl Drop for Restore {
            fn drop(&mut self) {
                strings::set_locale("en");
            }
        }
        let _restore = Restore;

        // English IEC 60445: PEN retains its free text and differs from PE.
        assert!(strings::set_locale("en"));
        let mut d = Draft::default();
        d.set("colour", "iec60445-installation").unwrap();
        let en_iec = d.example(Step::Colour).join("\n");
        assert!(
            en_iec.contains("PEN green / yellow, blue marking"),
            "PEN must print free text: {en_iec}"
        );
        assert!(
            en_iec.contains("Protective earth green / yellow,"),
            "PE stays plain: {en_iec}"
        );

        // Dutch across all 3 shipped profiles and custom: zero English group/function/colour names.
        assert!(strings::set_locale("nl"));
        let en_iec_nl = {
            d.set("colour", "iec60445-installation").unwrap();
            d.example(Step::Colour).join("\n")
        };
        assert!(
            en_iec_nl.contains("PEN groen / geel, blauwe markering"),
            "Dutch PEN must print free text: {en_iec_nl}"
        );
        assert!(
            en_iec_nl.contains("Beschermingsaarde groen / geel,"),
            "Dutch PE stays plain: {en_iec_nl}"
        );

        let forbidden = [
            "Analogue Signals",
            "Positive",
            "Negative",
            "Neutral",
            "Protective earth",
            "Functional earth",
            "AC power",
            "AC control",
            "DC control",
            "Phase 1",
            "Phase 2",
            "Phase 3",
            "Dark Blue",
            "dark blue",
            "Light Blue",
            "light blue",
            "Yellow / Green",
            "Green / Yellow",
            "blue marking",
            "Black",
            "Brown",
            "Grey",
            "Pink",
            "White",
            "Red",
        ];

        for choice in ["sample", "en60204-machine", "iec60445-installation"] {
            d.set("colour", choice).unwrap();
            let text = d.example(Step::Colour).join("\n");
            for word in forbidden {
                assert!(
                    !text.contains(word),
                    "Dutch colour example for `{choice}` leaked English `{word}`:\n{text}"
                );
            }
        }
        d.set("colour", "sample").unwrap();
        let rows_nl = d.custom_colour_rows();
        assert!(
            rows_nl
                .iter()
                .any(|r| r.group == "Analoge signalen" && r.function == "Positief"),
            "sample custom rows in Dutch: {rows_nl:?}"
        );
        d.set("colour", "custom").unwrap();
        d.set_colour_row(0, "GN/YE").unwrap();
        let custom_nl = d.example(Step::Colour).join("\n");
        for word in forbidden {
            assert!(
                !custom_nl.contains(word),
                "Dutch colour example for `custom` leaked English `{word}`:\n{custom_nl}"
            );
        }
    }
}
