// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The document files of an EDZ (doc 14 §5.2, doc 07 §3.6): the part each goes to, its title and kind, and what the
//! report says of the files. A member's name is a text for the title and the sentences alone, never a path.

use std::collections::{BTreeMap, BTreeSet};

use ew_interop_api::ew_schema::{
    AsReadDocument, AssetFormat, AssetRef, DocumentKind, PartDocument, Sha256, pixel_limit, sniff,
};
use ew_interop_api::{Code, Datum, EplanSay, PartDraft, Severity, SourceFile};
use serde_json::json;
use sha2::Digest as _;

use crate::parts::Notes;

/// What tells whose document a member is: a part's line, member and number, the file names its attributes give and
/// the picture it names.
pub(crate) struct Named {
    line: u32,
    member: String,
    number: String,
    names: Vec<String>,
    picture: Vec<String>,
}

impl Named {
    /// Of a part at `line` of `member` with the number `number`, whose attributes and free properties hold `values`,
    /// and whose picture attribute is `picture`.
    pub(crate) fn of<'a>(
        (line, member, number): (u32, &str, &str),
        values: impl Iterator<Item = &'a str>,
        picture: &str,
    ) -> Named {
        Named {
            line,
            member: member.to_owned(),
            number: number.to_owned(),
            names: values.flat_map(file_names).collect(),
            picture: file_names(picture),
        }
    }
}

/// The file names a value of an attribute may give: each of a list of them (`;`, `|`, a line break), also without a
/// language before `@`, without EPLAN's folder word (`$(MD_…)`), `\` as `/`, in small letters.
fn file_names(value: &str) -> Vec<String> {
    value
        .split([';', '|', '\n', '\r', '¶'])
        .flat_map(|s| [Some(s), s.split_once('@').map(|(_, after)| after)])
        .flatten()
        .filter_map(|s| {
            let name = s.trim().replace('\\', "/").to_lowercase();
            let name = (name.strip_prefix("$(").and_then(|r| r.split_once(')')))
                .map_or(name.as_str(), |(_, rest)| rest)
                .trim_start_matches('/');
            (!name.is_empty()).then(|| name.to_owned())
        })
        .collect()
}

/// Whether the file name `name` of an attribute names the member `member`: one ends the other, folder by folder.
fn names(member: &str, name: &str) -> bool {
    let (member, name) = (format!("/{}", member.to_lowercase()), format!("/{name}"));
    member.ends_with(&name) || name.ends_with(&member)
}

/// A member's file name without its folders.
fn base(member: &str) -> &str {
    member.rsplit('/').next().unwrap_or(member)
}

/// The ending of a member (`pdf`), where it has a short one.
fn ending(member: &str) -> Option<String> {
    let (stem, ending) = base(member).rsplit_once('.')?;
    let plain = (1..=8).contains(&ending.len()) && ending.bytes().all(|b| b.is_ascii_alphanumeric());
    (!stem.is_empty() && plain).then(|| ending.to_ascii_lowercase())
}

/// Gives each document member of `found` to the parts of `drafts` (with `named`, one for each, in their order): with
/// one part in the file to it, else to each whose attributes name the member. Those `too_large` are said of the parts
/// they would go to, and those whose content does not read join `unread`. Returns the files the parts name, each once.
pub(crate) fn attach(
    drafts: &mut [PartDraft],
    named: &[Named],
    found: Vec<(String, Vec<u8>)>,
    too_large: Vec<(String, AssetFormat, u64)>,
    unread: &mut Vec<String>,
    notes: &mut Notes,
) -> Vec<SourceFile> {
    let takers = |member: &str| -> Vec<usize> {
        if named.len() == 1 {
            return vec![0];
        }
        (named.iter().enumerate())
            .filter(|(_, n)| n.names.iter().any(|name| names(member, name)))
            .map(|(i, _)| i)
            .collect()
    };
    let mut files = Vec::new();
    let mut kept = BTreeSet::new();
    let mut brought: Vec<Vec<(String, PartDocument, AsReadDocument)>> = vec![Vec::new(); named.len()];
    for (member, data) in found {
        let Ok((format, size)) = sniff(&data) else {
            unread.push(member);
            continue;
        };
        if format.is_raster() && pixel_limit(format, size).is_err() {
            unread.push(member);
            continue;
        }
        let name = base(&member);
        let to = takers(&member);
        if to.is_empty() {
            let file = Datum::from_file(name);
            notes.push(
                Code::DROPPED_BY_DESIGN,
                Severity::Warning,
                EplanSay::DocumentUnnamed { file },
                Some(&member),
                None,
            );
            continue;
        }
        let sha256 = Sha256(sha2::Sha256::digest(&data).into());
        let stem = name.rsplit_once('.').map(|(stem, _)| stem.trim());
        let document = PartDocument {
            title: stem.filter(|s| !s.is_empty()).unwrap_or(name).to_owned(),
            kind: if format.is_raster() {
                DocumentKind::Picture
            } else {
                DocumentKind::Document
            },
            file: Some(AssetRef { sha256, format, size }),
            url: None,
            extra: Default::default(),
        };
        let read = AsReadDocument {
            name: name.to_owned(),
            sha256,
            extra: Default::default(),
        };
        for i in to {
            // The same file twice for one part is one document.
            if !brought[i].iter().any(|(_, _, r)| r.sha256 == sha256) {
                brought[i].push((member.clone(), document.clone(), read.clone()));
            }
        }
        if kept.insert(sha256) {
            files.push(SourceFile {
                name: name.to_owned(),
                bytes: data.into(),
            });
        }
    }
    for (member, format, len) in &too_large {
        let limit = format.max_bytes() as u64;
        // Just above the limit it would read as the limit: at least the next tenth of a MiB.
        let say = EplanSay::DocumentTooLarge {
            file: Datum::from_file(base(member)),
            size: (*len).max(limit + 104_858).into(),
            limit: limit.into(),
        };
        let to = takers(member);
        if to.is_empty() {
            notes.push(
                Code::DROPPED_BY_DESIGN,
                Severity::Warning,
                say,
                Some(member),
                None,
            );
            continue;
        }
        for i in to {
            let at = &named[i];
            let member = Some(at.member.as_str()).filter(|m| !m.is_empty());
            notes.push(
                Code::imp(212),
                Severity::Warning,
                say.clone(),
                member,
                Some(at.line),
            );
        }
    }
    for ((draft, at), documents) in drafts.iter_mut().zip(named).zip(brought) {
        let member = Some(at.member.as_str()).filter(|m| !m.is_empty());
        let part = || Datum::from_file(&at.number);
        let pictured = documents
            .iter()
            .any(|(m, d, _)| d.kind == DocumentKind::Picture && at.picture.iter().any(|name| names(m, name)))
            || too_large
                .iter()
                .any(|(m, f, _)| f.is_raster() && at.picture.iter().any(|name| names(m, name)));
        if !at.picture.is_empty() && !pictured {
            notes.push(
                Code::DROPPED_BY_DESIGN,
                Severity::Info,
                EplanSay::PartPicture { part: part() },
                member,
                Some(at.line),
            );
        }
        if documents.is_empty() {
            continue;
        }
        notes.push(
            Code::imp(212),
            Severity::Info,
            EplanSay::PartDocuments {
                part: part(),
                count: documents.len().into(),
            },
            member,
            Some(at.line),
        );
        let (held, read): (Vec<PartDocument>, Vec<AsReadDocument>) =
            documents.into_iter().map(|(_, d, r)| (d, r)).unzip();
        draft.body.insert("documents".into(), json!(held));
        draft.body.insert("as_read".into(), json!({"documents": read}));
    }
    files
}

/// Says what of the archive is not read: the files of `unread` counted by their endings.
pub(crate) fn not_read(unread: &[String], notes: &mut Notes) {
    let mut by_ending: BTreeMap<String, usize> = BTreeMap::new();
    let mut without = 0usize;
    for member in unread {
        match ending(member) {
            Some(e) => *by_ending.entry(e).or_default() += 1,
            None => without += 1,
        }
    }
    let mut push = |say| notes.push(Code::DROPPED_BY_DESIGN, Severity::Info, say, None, None);
    if !by_ending.is_empty() {
        let list: Vec<String> = by_ending.iter().map(|(e, n)| format!("{n} .{e}")).collect();
        push(EplanSay::EdzNotRead {
            list: Datum::from_file(list.join(", ")),
        });
    }
    if without > 0 {
        push(EplanSay::EdzMembersIgnored {
            count: without.into(),
        });
    }
}
