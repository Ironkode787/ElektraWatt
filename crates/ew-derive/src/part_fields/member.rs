// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A member of a column map in words: the one text of every member a person maps a column to, which the mapping form
//! shows and an import's sentence names (`the map's column "Maker" (Identity ▸ Maker) is not in the table`), in the
//! reader's language. The members are a part's (`manufacturer`, `mech.width`, `tech_data.<key>`, `description.<language>`,
//! `like`) and an EPLAN report's (`strip`, `designation`, ...).

use ew_l10n::{Text, TextArg};

use super::{Group, PART_FIELDS, field, word};

/// The text of the declared key `key` with `args`.
fn with(key: &'static str, args: Vec<TextArg>) -> Text {
    Text::checked_by_macro(
        key,
        crate::text_english(key).unwrap_or("?"),
        Some(crate::catalogue),
        args,
    )
}

/// A member in its group ("Identity ▸ Maker").
fn in_group(group: Group, member: Text) -> Text {
    with(
        "part-member-in-group",
        vec![TextArg::Text(word(group.word())), TextArg::Text(member)],
    )
}

/// The word of a cable's cores column (`cable.cores`, `cable.csa`), as the sheet's Cores form says it; `member` with or
/// without its `cable.`.
pub fn cable_word(member: &str) -> Option<Text> {
    match member.strip_prefix("cable.").unwrap_or(member) {
        "cores" => Some(word("part-member-cable-cores")),
        "csa" => Some(word("part-member-cable-csa")),
        _ => None,
    }
}

/// A part's member in words, as the mapping shows it (doc 16a P2): a field by its group and its word ("Identity ▸
/// Maker"), a size several kinds share by its word ("Width"), a description in a language ("Identity ▸ Description,
/// Nederlands"), a technical value or a free property of the column's own ("Technical data: Nennstrom"), Like; with
/// `header` the column's header, else the key after the dot. A name that is no member is shown as it is.
pub fn member_text(member: &str, header: &str) -> Text {
    let own = |text: &'static str| {
        let named = match member.split_once('.') {
            Some((_, key)) if header.is_empty() => key,
            _ => header,
        };
        with(text, vec![TextArg::Text(Text::bare(named.to_owned()))])
    };
    if member == "like" {
        return word("part-member-like");
    }
    if let Some(language) = member.strip_prefix("description.") {
        let name = crate::KEYS
            .iter()
            .find(|k| k.strip_prefix("part-member-language-") == Some(language))
            .map_or_else(|| Text::bare(language.to_owned()), |k| word(k));
        let description =
            field("description").map_or_else(|| Text::bare("description".to_owned()), |f| word(f.word));
        return in_group(
            Group::Identity,
            with(
                "part-member-description-lang",
                vec![TextArg::Text(description), TextArg::Text(name)],
            ),
        );
    }
    if member.starts_with("free_props.") {
        return own("part-member-free-prop");
    }
    if let Some(cable) = cable_word(member) {
        return in_group(Group::Cable, cable);
    }
    // The column of a datasheet's web address, which is no field of the sheet.
    if member == "datasheet" {
        return in_group(Group::Documents, word("part-member-datasheet-url"));
    }
    match field(member) {
        Some(f) => in_group(f.group, word(f.word)),
        None if member.starts_with("tech_data.") => own("part-member-tech-data"),
        // A size several kinds share: its word ("Width").
        None => PART_FIELDS
            .iter()
            .find(|f| f.path.rsplit('.').next() == Some(member) && f.path.starts_with("mech."))
            .map_or_else(|| Text::bare(member.to_owned()), |f| word(f.word)),
    }
}

/// An EPLAN report's member (`strip`, `designation`, `from_level`, ...) in words; a name that is no member as it is.
pub fn report_member_text(member: &str) -> Text {
    let key = format!("part-member-report-{}", member.replace('_', "-"));
    match crate::KEYS.iter().find(|k| **k == key) {
        Some(k) => word(k),
        None => Text::bare(member.to_owned()),
    }
}
