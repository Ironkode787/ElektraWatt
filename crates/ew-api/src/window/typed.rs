// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wire colours as a person types them (the Wire marker's Colours field, the cores of the Cable form, the Colour row,
//! the wizard's colour table): a code in any case (`BK`, `bk`), two codes of one wire joined by `+`, `/`, `-` or a
//! space, or written together (`GN+YE`, `GNYE`, `DBUWH`), a company code the project's colour profile declares, or a
//! colour's name from that profile (`Black`) or in the program's own words (`black`, `zwart`, `groen-geel`). Several
//! wires take a list, separated by commas (`BK, BU`) or, without a comma, by spaces (`BK BU`).

use std::collections::BTreeSet;

use ew_schema::IecColour;
use serde_json::Value;

use crate::Session;

/// A typed colour [`Session::typed_colours`] does not know: the entry as typed, and the codes the project knows (the
/// IEC 60757 codes, then the profile's company codes).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnknownColour {
    /// The entry as typed.
    pub entry: String,
    /// The codes the project knows, in order.
    pub choices: Vec<String>,
}

impl Session {
    /// The colours of `text`, one entry per wire, each one or two codes in their file spelling; empty for a blank
    /// text (module documentation).
    ///
    /// # Errors
    ///
    /// [`UnknownColour`] for the first entry that is neither a code the project knows, two of them, nor a colour's
    /// name of the colour profile.
    pub fn typed_colours(&self, text: &str) -> Result<Vec<Vec<String>>, UnknownColour> {
        let profile = self
            .query()
            .project()
            .settings
            .extra
            .get("colour_profile")
            .cloned();
        let company = company_of(profile.as_ref());
        let names = profile.as_ref().map(colour_names).unwrap_or_default();
        let entries: Vec<&str> = if text.contains(',') {
            text.split(',').map(str::trim).filter(|e| !e.is_empty()).collect()
        } else {
            text.split_whitespace().collect()
        };
        entries
            .into_iter()
            .map(|entry| {
                entry_codes(entry, &company, &names).ok_or_else(|| UnknownColour {
                    entry: entry.to_owned(),
                    choices: IecColour::ALL
                        .iter()
                        .map(|c| c.as_str().to_owned())
                        .chain(company.iter().cloned())
                        .collect(),
                })
            })
            .collect()
    }
}

/// The codes of the colour of one wire as a person types it (module documentation), with the names and company codes of
/// `profile`, a colour profile as the project holds it; `None` where `text` is no colour.
pub fn wire_colour(text: &str, profile: Option<&Value>) -> Option<Vec<String>> {
    let names = profile.map(colour_names).unwrap_or_default();
    entry_codes(text, &company_of(profile), &names)
}

/// The company codes a colour profile declares.
fn company_of(profile: Option<&Value>) -> Vec<String> {
    profile
        .map(|p| ew_derive::company_codes(p).into_iter().map(|(c, _)| c).collect())
        .unwrap_or_default()
}

/// The colour names of a colour profile: each row's `colour_name` in every language it gives, lower case, with
/// the row's codes.
pub(crate) fn colour_names(profile: &Value) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for row in profile
        .get("rows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let codes: Option<Vec<String>> = row
            .get("colour")
            .and_then(Value::as_array)
            .map(|c| c.iter().filter_map(Value::as_str).map(str::to_owned).collect());
        let Some(codes) = codes.filter(|c| (1..=2).contains(&c.len())) else {
            continue;
        };
        let names = row.get("colour_name").and_then(Value::as_object);
        for name in names
            .into_iter()
            .flat_map(|n| n.values())
            .filter_map(Value::as_str)
        {
            let name = name.trim().to_lowercase();
            if seen.insert(name.clone()) {
                out.push((name, codes.clone()));
            }
        }
    }
    out
}

/// One code in its file spelling: an IEC 60757 code, a declared company code or an IEC colour's word, whatever the case
/// typed.
fn code(typed: &str, company: &[String]) -> Option<String> {
    let upper = typed.to_uppercase();
    if upper.parse::<IecColour>().is_ok() {
        return Some(upper);
    }
    (company.iter().find(|c| c.eq_ignore_ascii_case(typed)).cloned())
        .or_else(|| ew_derive::text::iec_colour_named(typed).map(|c| c.as_str().to_owned()))
}

/// The codes of one entry: a colour's name, one code, two codes or words joined by `+`, `/`, `-` or a space, or two
/// codes written together.
pub(crate) fn entry_codes(
    entry: &str,
    company: &[String],
    names: &[(String, Vec<String>)],
) -> Option<Vec<String>> {
    let entry = entry.trim();
    let lower = entry.to_lowercase();
    if let Some((_, codes)) = names.iter().find(|(n, _)| *n == lower) {
        return Some(codes.clone());
    }
    if let Some(one) = code(entry, company) {
        return Some(vec![one]);
    }
    let mut parts: Vec<&str> = entry.split(['+', '/', '-']).map(str::trim).collect();
    if parts.len() == 1 {
        parts = entry.split_whitespace().collect();
    }
    match parts.len() {
        2 => parts.iter().map(|p| code(p, company)).collect(),
        // Two codes written together (`GNYE`, `DBUWH`); a colour's word is no half of one.
        1 => {
            let is_code = |c: &str| {
                c.to_uppercase().parse::<IecColour>().is_ok()
                    || company.iter().any(|k| k.eq_ignore_ascii_case(c))
            };
            (entry.char_indices().skip(1))
                .map(|(k, _)| entry.split_at(k))
                .find(|(a, b)| is_code(a) && is_code(b))
                .and_then(|(a, b)| Some(vec![code(a, company)?, code(b, company)?]))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_is_a_name_codes_or_a_pair_written_together() {
        let company = vec!["DBU".to_owned()];
        let names = vec![("black".to_owned(), vec!["BK".to_owned()])];
        let codes = |e: &str| entry_codes(e, &company, &names);
        assert_eq!(codes("bk"), Some(vec!["BK".to_owned()]));
        assert_eq!(codes("Black"), Some(vec!["BK".to_owned()]));
        assert_eq!(codes("dbu"), Some(vec!["DBU".to_owned()]));
        assert_eq!(codes("gn+ye"), Some(vec!["GN".to_owned(), "YE".to_owned()]));
        assert_eq!(codes("GN/YE"), Some(vec!["GN".to_owned(), "YE".to_owned()]));
        assert_eq!(codes("gnye"), Some(vec!["GN".to_owned(), "YE".to_owned()]));
        assert_eq!(codes("Blauw"), Some(vec!["BU".to_owned()]));
        assert_eq!(codes("blue"), Some(vec!["BU".to_owned()]));
        assert_eq!(
            codes("green/yellow"),
            Some(vec!["GN".to_owned(), "YE".to_owned()])
        );
        // Joined by a hyphen or a space; a company code written together with an IEC one.
        for typed in ["groen-geel", "groen/geel", "GN-YE", "gn ye"] {
            assert_eq!(
                codes(typed),
                Some(vec!["GN".to_owned(), "YE".to_owned()]),
                "{typed}"
            );
        }
        assert_eq!(codes("dbuwh"), Some(vec!["DBU".to_owned(), "WH".to_owned()]));
        assert_eq!(codes(""), None);
        assert_eq!(codes("GN YE BU"), None);
        assert_eq!(codes("XX"), None);
        assert_eq!(codes("BK+BU+GN"), None);
        assert_eq!(codes("BK++BU"), None);
    }
}
