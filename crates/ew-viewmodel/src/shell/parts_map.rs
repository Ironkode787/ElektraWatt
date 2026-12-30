// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column mapping of a parts table or of an EPLAN report (doc 07 §5.9): what `Frame::parts_map` holds while the
//! report's card is open, and the first step of the set an import brought. What the import does, its actions, is
//! parts'.

use std::path::PathBuf;

use crate::key;
use crate::strings;
use ew_api::catalog;
use ew_api::eplan::{ReportMap, ReportTarget};

/// One column of the mapping.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MapColumn {
    /// The header.
    pub header: String,
    /// The first value under it.
    pub sample: String,
    /// The member it imports as (`part_number`, `mech.width`, `tech_data.i_n`); `None`: not imported.
    pub member: Option<String>,
}

/// What the column mapping maps for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MapKind {
    /// A parts table (the fields of a part): the set's first step in Parts.
    Parts,
    /// An EPLAN report spreadsheet of the given kind (FR-IMP-029): the members of that report.
    Report(ReportTarget),
}

/// The column mapping of a parts table (the set's first step in Parts) or of an EPLAN report (its card).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PartsMap {
    /// What it maps for.
    pub kind: MapKind,
    /// The table's file name (never its path).
    pub file: String,
    pub(in crate::shell) path: PathBuf,
    /// The source key the map is saved under.
    pub source: String,
    /// Whether the members came from the map saved for the source key.
    pub saved: bool,
    /// The columns in table order.
    pub columns: Vec<MapColumn>,
    /// Why the table is not read: the importer's words for the map (`the column map needs a column for Identity ▸ Part
    /// number`), or the last read's failure, kept as a text and worded when it is shown ([`PartsMap::error_text`]).
    pub error: Option<ew_api::Text>,
}

/// The identifier a header gives a technical value or a free property of its own (`Rated current` gives
/// `rated_current`); empty where it gives none.
fn header_ident(header: &str) -> String {
    let ident: String = header
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    ident.trim_matches('_').to_owned()
}

impl PartsMap {
    /// The member choices of the column `header` of a parts table: Like (the part a row starts as, which says every value
    /// the table has no column for), then the part's fields a column goes to
    /// ([`ew_api::parts_set::field_columns`]), the description in each language of the window after the description,
    /// the column's own technical value and free property (`tech_data.<header as identifier>`) where the header gives an
    /// identifier the importer takes.
    pub fn choices(header: &str) -> Vec<String> {
        let mut out: Vec<String> = ew_api::parts_set::field_columns()
            .into_iter()
            .map(str::to_owned)
            .collect();
        let at = out
            .iter()
            .position(|m| m == "description")
            .map_or(out.len(), |i| i + 1);
        for (i, lang) in crate::settings::LANGUAGES.iter().enumerate() {
            out.insert(at + i, format!("description.{lang}"));
        }
        let ident = header_ident(header);
        for head in ["tech_data", "free_props"] {
            let name = format!("{head}.{ident}");
            if !ident.is_empty() && !out.contains(&name) && catalog::Member::parse(&name).is_ok() {
                out.push(name);
            }
        }
        out.insert(0, "like".to_owned());
        out
    }

    /// The member choices of the column `header` whose words `typed` finds ([`ew_api::found`]), each with its words: a
    /// field whose own word begins with what is typed first ("part number" is the field, before Like, whose words name a
    /// part's number too).
    pub fn choices_found(&self, header: &str, typed: &str) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = (self.member_choices(header).into_iter())
            .map(|m| {
                let words = self.member_words(&m, header);
                (m, words)
            })
            .filter(|(_, words)| ew_api::found(typed, [words.as_str()]).is_some())
            .collect();
        let start = typed.trim().to_lowercase();
        if !start.is_empty() {
            let begins =
                |m: &str| (Self::plain_words(m).iter()).any(|w| w.to_lowercase().starts_with(&start));
            found.sort_by_key(|(m, _)| !begins(m));
        }
        found
    }

    /// The member choices of the column `header` for this mapping: a parts table's ([`PartsMap::choices`]), or the
    /// members of the report's kind.
    pub fn member_choices(&self, header: &str) -> Vec<String> {
        match self.kind {
            MapKind::Parts => Self::choices(header),
            MapKind::Report(target) => target.members().iter().map(|(m, _)| (*m).to_owned()).collect(),
        }
    }

    /// A member in words for this mapping ([`PartsMap::member_text`], or the report member's words).
    pub fn member_words(&self, member: &str, header: &str) -> String {
        match self.kind {
            MapKind::Parts => Self::member_text(member, header),
            MapKind::Report(_) => strings::render(&ew_api::part_fields::report_member_text(member)),
        }
    }

    /// The report map of the chosen members, as the importer checks it (a required member without a column, a member
    /// of another kind of report).
    pub(in crate::shell) fn report_map(&self) -> Result<ReportMap, ew_api::Text> {
        let MapKind::Report(target) = self.kind else {
            return Err(ew_api::Text::bare(String::new()));
        };
        let mut columns = std::collections::BTreeMap::new();
        for c in &self.columns {
            if let Some(m) = &c.member
                && columns.insert(m.clone(), c.header.clone()).is_some()
            {
                return Err(strings::keyed(key!("parts-map-twice"), vec![m.into()]));
            }
        }
        let map = ReportMap {
            target,
            sheet: None,
            earlier_header_row: None,
            columns,
        };
        // The map is made of the target's own members, so the reader's English (a member of another report) is not met
        // here; a required member without a column is worded by `error_text`.
        ReportMap::from_toml(&map.to_toml())
            .map(|_| map)
            .map_err(ew_api::Text::bare)
    }

    /// The column map of the chosen members, or the importer's message why it is not usable.
    pub(in crate::shell) fn column_map(&self) -> Result<catalog::ColumnMap, ew_api::Text> {
        let mut chosen = std::collections::BTreeSet::new();
        if let Some(twice) = self
            .columns
            .iter()
            .filter_map(|c| c.member.as_deref())
            .find(|m| !chosen.insert(*m))
        {
            return Err(strings::keyed(key!("parts-map-twice"), vec![twice.into()]));
        }
        let pairs = self
            .columns
            .iter()
            .filter_map(|c| c.member.as_deref().map(|m| (m, c.header.as_str())));
        ew_api::parts_set::column_map(None, pairs)
            .map_err(|e| strings::said_text(|lang| ew_api::import::said(&e.say(), lang)))
    }

    /// Whether Import can run: the importer takes the map.
    pub fn can_import(&self) -> bool {
        match self.kind {
            MapKind::Parts => self.column_map().is_ok(),
            MapKind::Report(_) => self.report_map().is_ok(),
        }
    }

    /// A member in words, as the mapping shows it (doc 16a P2): a field by its group and its word ("Identity ▸ Maker"),
    /// a size several kinds share by its word ("Width"), a description in a language ("Identity ▸ Description,
    /// Nederlands"), a technical value or a free property of the column's own ("Technical data: Nennstrom"), Like; with
    /// `header` the column's header. A name that is no member is shown as it is. Describe text and scripts keep the
    /// member names.
    pub fn member_text(member: &str, header: &str) -> String {
        strings::render(&ew_api::part_fields::member_text(member, header))
    }

    /// The mapping's refusal line in words ("Map a column to Identity ▸ Maker", "Identity ▸ Part number is chosen for two
    /// columns"); `None` without a refusal. A failure of the last read is shown as it is. [`PartsMap::error`] keeps the
    /// importer's message for the describe text and the action's outcome.
    pub fn error_text(&self) -> Option<String> {
        let error = self.error.as_ref()?;
        if let MapKind::Report(target) = self.kind {
            let mut chosen = std::collections::BTreeSet::new();
            if let Some(m) = self
                .columns
                .iter()
                .filter_map(|c| c.member.as_deref())
                .find(|m| !chosen.insert(*m))
            {
                return Some(strings::format(
                    key!("parts-map-twice-text"),
                    &[&self.member_words(m, "")],
                ));
            }
            if let Some((m, _)) = target
                .members()
                .iter()
                .find(|(m, required)| *required && !chosen.contains(m))
            {
                return Some(strings::format(
                    key!("parts-map-missing"),
                    &[&self.member_words(m, "")],
                ));
            }
            return Some(super::tools::rejected_words(error));
        }
        let mut chosen = std::collections::BTreeSet::new();
        if let Some(c) = self
            .columns
            .iter()
            .find(|c| c.member.as_deref().is_some_and(|m| !chosen.insert(m)))
        {
            let member = c.member.as_deref().unwrap_or_default();
            return Some(strings::format(
                key!("parts-map-twice-text"),
                &[&Self::member_text(member, &c.header)],
            ));
        }
        let pairs = self
            .columns
            .iter()
            .filter_map(|c| c.member.as_deref().map(|m| (m, c.header.as_str())));
        Some(match ew_api::parts_set::column_map(None, pairs) {
            Err(catalog::MapError::Missing(m)) => {
                strings::format(key!("parts-map-missing"), &[&Self::member_text(m, "")])
            }
            Err(catalog::MapError::MixedDescription) => strings::text(key!("parts-map-mixed")).to_owned(),
            _ => super::tools::rejected_words(error),
        })
    }

    /// The member a header names by its words in any shipped language or its member's name, without regard to case (a
    /// table exported from Parts, a supplier's "Description", "Maker" in a Dutch window, FT-2545): what a column without a
    /// saved map is pre-filled with. The words of the fields are the table of names, one per column and language.
    pub(in crate::shell) fn named_by(header: &str) -> Option<String> {
        let h = header.trim().to_lowercase();
        if h.is_empty() {
            return None;
        }
        // A column's own technical value or free property is mapped by choice only; a named technical value is a field.
        let named = |m: &String| {
            !m.starts_with("free_props.")
                && (!m.starts_with("tech_data.") || ew_api::part_fields::field(m).is_some())
        };
        let choices: Vec<String> = Self::choices(header).into_iter().filter(named).collect();
        let by_word = choices.iter().find(|m| {
            m.to_lowercase() == h
                // A cable's cores by their own name ("Cores").
                || (ew_api::part_fields::cable_word(m).is_some() && m.rsplit('.').next() == Some(h.as_str()))
                || strings::shipped_renders(&ew_api::part_fields::member_text(m, header))
                    .iter()
                    .chain(&Self::plain_words(m))
                    .any(|w| w.to_lowercase() == h)
        });
        // Else a name an earlier version wrote ("Goes with it ▸ Order code"): a table it exported maps as it did.
        let by_old_name = || {
            let (group, name) = h
                .rsplit_once(" \u{25b8} ")
                .map_or((None, h.as_str()), |(g, n)| (Some(g), n));
            choices.iter().find(|m| Self::called(m, group, name))
        };
        // Else a data sheet's word for a field ("Weight").
        let by_sheet = || {
            choices.iter().find(|m| {
                (ew_api::part_fields::field(m).and_then(|f| f.sheet_words))
                    .or((m.as_str() == "like").then_some("part-member-like-sheet"))
                    .map(|k| strings::shipped_renders(&ew_api::part_fields::word(k)))
                    .is_some_and(|said| {
                        said.iter()
                            .flat_map(|w| w.split(", "))
                            .any(|w| w.to_lowercase() == h)
                    })
            })
        };
        by_word.or_else(by_old_name).or_else(by_sheet).cloned()
    }

    /// Whether `name`, in the group `group` if a header names one, calls `member` by its word and its group's word, each
    /// as it is or as an earlier version wrote it ([`strings::names_ever`]).
    fn called(member: &str, group: Option<&str>, name: &str) -> bool {
        let is = |key: &str, said: &str| strings::names_ever(key).iter().any(|w| w.to_lowercase() == said);
        if member == "like" {
            return group.is_none() && is("part-member-like", name);
        }
        if member == "datasheet" {
            return is("part-member-datasheet-url", name)
                && group.is_none_or(|g| is(ew_api::part_fields::Group::Documents.word(), g));
        }
        if let Some(language) = member.strip_prefix("description.") {
            let Some(f) = ew_api::part_fields::field("description") else {
                return false;
            };
            let Some((word, lang)) = name.rsplit_once(", ") else {
                return false;
            };
            let lang_names = strings::names_ever(&format!("part-member-language-{language}"));
            let lang_ok = if lang_names.is_empty() {
                lang == language.to_lowercase()
            } else {
                lang_names.iter().any(|w| w.to_lowercase() == lang)
            };
            return lang_ok && is(f.word, word) && group.is_none_or(|g| is(f.group.word(), g));
        }
        if let Some(cable) = ew_api::part_fields::cable_word(member) {
            return is(cable.key(), name)
                && group.is_none_or(|g| is(ew_api::part_fields::Group::Cable.word(), g));
        }
        if let Some(f) = ew_api::part_fields::field(member) {
            return is(f.word, name) && group.is_none_or(|g| is(f.group.word(), g));
        }
        // A size several kinds share ("Width", "Breedte"): its word without a group.
        group.is_none()
            && ew_api::part_fields::PART_FIELDS
                .iter()
                .find(|f| f.path.rsplit('.').next() == Some(member) && f.path.starts_with("mech."))
                .is_some_and(|f| is(f.word, name))
    }

    /// A field's word without its group ("Maker", "Fabrikant", "Part number"), as a header names it, in every shipped
    /// language.
    fn plain_words(member: &str) -> Vec<String> {
        if member == "datasheet" {
            return strings::shipped_renders(&ew_api::part_fields::word("part-member-datasheet-url"));
        }
        ew_api::part_fields::field(member)
            .map(|f| ew_api::part_fields::word(f.word))
            .or_else(|| ew_api::part_fields::cable_word(member))
            .map(|w| strings::shipped_renders(&w))
            .unwrap_or_default()
    }
}
