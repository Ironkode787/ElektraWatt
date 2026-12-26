// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tables of the Macros and Libraries navigators and the macro detail.
//!
//! **Libraries**: the installed libraries grouped by tier ("System", "Community", "Company", "User"), each
//! with its version, licence, access and index state; then the group "In this project" (not a tier) with the
//! project's library copies, each with its state ([`crate::CopyState`] in words) and the devices that use it. A copy
//! row carries its state as a badge code (`update_available`, `source_missing`, `deprecated`, `local_fork`; a current
//! copy has none), which the shell prints in words.
//!
//! **Macros** (FR-MAC-006): the macros of every installed library grouped by tier, then the macro copies the project
//! holds under "In this project"; a row's key names the macro (`macro:<library>:<item>`, `held:<copy>`), which
//! [`Session::macro_detail`] reads.
//!
//! Both read [`Session::libraries`] as it is now, never a command: the tables are front-end views.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ew_derive::{Q, printed_text};
use ew_ids::{Id, Uuid};
use ew_mltext::MlText;
use ew_schema::{Device, FormDef, FormKind, Kind, LibCopy, LibDocument, LibRef, MacroDef, MacroKind, Sha256};

use super::plain;
use super::{Builder, NavRole, kind_text};
use crate::library::{IndexState, LibraryInfo, Tier};
use crate::output::properties::DerivedRow;
use crate::output::{
    Category, FieldType, PropRow, PropertySheet, Provenance, RowValue, SheetHeader, SheetSection,
};
use crate::{CopyState, Session};

/// The Macros navigator's columns (key, the key of its heading); the first is the key column.
pub(super) const MACRO_COLUMNS: [(&str, &str); 6] = [
    ("name", key!("choice-name")),
    ("kind", key!("column-kind")),
    ("version", key!("column-version")),
    ("library", key!("choice-library")),
    ("devices", key!("choice-devices")),
    ("variables", key!("column-variables")),
];

/// The Libraries navigator's columns (key, the key of its heading); the first is the key column. A library row fills Tier, Licence
/// and Access and puts its index state under State; a copy row fills State and Used by.
pub(super) const LIBRARY_COLUMNS: [(&str, &str); 8] = [
    ("name", key!("choice-name")),
    ("kind", key!("column-kind")),
    ("tier", key!("column-tier")),
    ("version", key!("column-version")),
    ("licence", key!("column-licence")),
    ("access", key!("column-access")),
    ("state", key!("column-state")),
    ("used_by", key!("column-used-by")),
];

/// The most device tags a copy's Used by cell names before "+<n>".
const USED_BY_SHOWN: usize = 4;

/// The label of the group of the project's own copies, and the library of a copy only the project holds.
fn in_project() -> crate::Text {
    text!("lib-in-project")
}

/// A read-only row `<kind>/derived.item_<name>` of a library item's sheet, labelled `label`, whose value is `words`
/// (absent when they are empty): its text their English, a window renders them in its language. The `item_` names give
/// every kind of item one explanation per row (`field-help-word-item-<name>`).
fn read_only_row(kind: &str, name: &str, label: crate::Text, words: crate::Text) -> PropRow {
    let name = format!("item_{name}");
    let english = words.english();
    let value = if english.is_empty() {
        RowValue::Absent
    } else {
        RowValue::One {
            json: serde_json::Value::String(english.clone()),
            text: english,
        }
    };
    let mut row = DerivedRow {
        kind,
        name: &name,
        partner: None,
        category: Category::Identity,
        ty: FieldType::Text,
        label: label.into(),
        value,
        provenance: Provenance::Authored,
        actions: Vec::new(),
    }
    .row();
    if !matches!(row.value, RowValue::Absent) {
        row.words = vec![words];
    }
    row
}

/// The reference of the item `item` of the installed library `library`, at any version: what inserts its macro.
fn installed(library: Uuid, item: Uuid) -> LibRef {
    LibRef {
        library: Id::from_uuid(library),
        item: Id::from_uuid(item),
        version_req: "*".to_owned(),
        extra: ew_schema::Extra::new(),
    }
}

/// A tier's name in words, in the Libraries navigator.
fn tier_text(t: Tier) -> crate::Text {
    match t {
        Tier::System => text!("lib-tier-system"),
        Tier::Community => text!("lib-tier-community"),
        Tier::Company => text!("lib-tier-company"),
        Tier::User => text!("lib-tier-user"),
    }
}

/// A copy state's code (the badge and the `state` facet; empty for a current copy) and its text (the State cell, in
/// English here; the shell words it in the UI language from the same text). A copy that no installed library holds is
/// "Only in this project": an imported frame, a part made in the project, nothing to update it from, and no fault
/// that "Source missing" would name.
pub(crate) fn copy_state(s: &CopyState) -> (&'static str, crate::Text) {
    match s {
        CopyState::Current => ("", text!("library-state-current")),
        CopyState::UpdateAvailable { version, .. } => {
            ("update_available", text!("library-state-update", version.clone()))
        }
        CopyState::Deprecated { .. } => ("deprecated", text!("badge-deprecated")),
        CopyState::SourceMissing => ("source_missing", text!("badge-source-missing")),
        CopyState::LocalFork => ("local_fork", text!("badge-local-fork")),
    }
}

/// A library item kind as a cell or a label shows it: its name with a capital (`Part`, `Function definition`,
/// `PLC profile`), in English ([`ew_derive::text::record_name`]).
fn kind_cell(kind: Kind) -> String {
    let name = ew_derive::text::record_name(kind).english();
    let mut chars = name.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// A library item kind as a copy row's Kind cell shows it: its name with a capital, in every language of the
/// session's texts.
fn kind_heading(kind: Kind) -> crate::Text {
    let catalogue = crate::catalogue();
    let in_each = catalogue.tags().into_iter().filter_map(|tag| {
        let name = crate::checks::messages::record_kind_name(kind.name(), false, tag);
        Some((tag.parse().ok()?, super::with_capital(&name)))
    });
    crate::Text::bare(crate::TextArg::Ml(MlText::from_langs(in_each)))
}

/// A macro kind's code (the `kind` facet: `window`, `page`, `symbol`, `other` for a kind of a newer format) and its
/// words.
fn macro_kind(k: &MacroKind) -> (&'static str, crate::Text) {
    match k {
        MacroKind::Window => ("window", text!("lib-macro-window")),
        MacroKind::Page => ("page", text!("lib-macro-page")),
        MacroKind::Symbol => ("symbol", text!("lib-macro-symbol")),
        MacroKind::Unknown(_) => ("other", text!("lib-macro-other")),
    }
}

/// The words of a library's index state.
fn index_word(s: &IndexState) -> crate::Text {
    match s {
        IndexState::Fresh => text!("lib-index-fresh"),
        IndexState::Rebuilt => text!("lib-index-rebuilt"),
        IndexState::Failed(m) => text!("lib-index-failed", m.as_str()),
    }
}

/// A form kind in words, in the reader's language.
fn form_kind_word(k: &FormKind) -> crate::Text {
    match k {
        FormKind::Frame => text!("library-form-frame"),
        FormKind::TitleBlock => text!("library-form-title-block"),
        FormKind::Cover => text!("library-form-cover"),
        FormKind::Divider => text!("library-form-divider"),
        FormKind::Report => text!("library-form-report"),
        FormKind::Label => text!("library-form-label"),
        _ => text!("library-form-other"),
    }
}

/// A form's name in words: its kind and the last segment of its key read as words, a segment of up to three
/// letters and digits in capitals (`ew.titleblock.qet-a4` → "Title block QET A4", `ew.frame.qet-a4-landscape-cover`
/// → "Frame QET A4 landscape cover"); the kind alone without a key. Forms carry no name of their own.
fn form_name(kind: &FormKind, key: Option<&str>) -> crate::Text {
    let word = form_kind_word(kind);
    let Some(last) = key.and_then(|k| k.rsplit('.').next()).filter(|l| !l.is_empty()) else {
        return word;
    };
    let words: Vec<String> = last
        .split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            if w.len() <= 3 && w.chars().all(|c| c.is_ascii_alphanumeric()) {
                w.to_ascii_uppercase()
            } else {
                w.to_owned()
            }
        })
        .collect();
    if words.is_empty() {
        word
    } else {
        text!("library-form-named", word, words.join(" "))
    }
}

/// The name of a form without a key (one an import made, doc 09 §3.8), so that a person tells a project's own frames
/// apart: its kind, its paper and the pages that print on it ("Frame A4 landscape, on 101, 102, 103 …"; a title block
/// the pages whose frame names it; "on no page" for none).
fn own_form_name(q: &Q, id: Id<FormDef>, form: &FormDef) -> crate::Text {
    let (w, h) = (form.sheet.width.0, form.sheet.height.0);
    let mm = |nm: i64| (nm + 500_000) / 1_000_000;
    let (short, long) = (mm(w.min(h)), mm(w.max(h)));
    const ISO: [(&str, i64, i64); 6] = [
        ("A0", 841, 1189),
        ("A1", 594, 841),
        ("A2", 420, 594),
        ("A3", 297, 420),
        ("A4", 210, 297),
        ("A5", 148, 210),
    ];
    let paper = ISO
        .iter()
        .find(|(_, s, l)| (short - s).abs() <= 1 && (long - l).abs() <= 1)
        .map_or_else(
            || format!("{} × {} mm", mm(w), mm(h)),
            |(name, _, _)| (*name).to_owned(),
        );
    let order = q.get::<ew_derive::DrawnPageOrder>(());
    let folios: Vec<&str> = order
        .entries
        .iter()
        .filter(|e| {
            let ew_derive::PageRef::Drawn(p) = e.page else {
                return false;
            };
            let Some(page) = q.pages().get(p) else {
                return false;
            };
            let Some(frame) = ew_derive::frame_form_of(q, page.form, &page.kind, true) else {
                return false;
            };
            frame == id
                || (form.kind == FormKind::TitleBlock
                    && q.forms()
                        .get(frame)
                        .is_some_and(|f| f.item.title_block == Some(id)))
        })
        .map(|e| e.folio.as_str())
        .collect();
    let on: crate::TextArg = match folios.as_slice() {
        [] => text!("library-form-on-no-page").into(),
        [a, b, c, _, ..] => format!("{a}, {b}, {c} …").into(),
        some => some.join(", ").into(),
    };
    let kind = form_kind_word(&form.kind);
    if w > h {
        text!("library-form-own-landscape", kind, paper, on)
    } else {
        text!("library-form-own-portrait", kind, paper, on)
    }
}

/// A held form's name in words, in the reader's language: [`form_name`] for a form with a key, else
/// [`own_form_name`].
fn form_text(q: &Q, id: Id<FormDef>) -> Option<crate::Text> {
    let c = q.forms().get(id)?;
    Some(match c.item.meta.key.as_ref() {
        Some(key) => form_name(&c.item.kind, Some(key.as_str())),
        None => own_form_name(q, id, &c.item),
    })
}

/// The forms a page or a report block prints on (every held form but a title block and a label), each by its name in
/// the reader's language, in the order of their English names; two of one name are numbered (two frames on no page).
/// The Form row's choices (doc 09 §3.8).
pub(crate) fn frame_forms(q: &Q) -> Vec<(Uuid, crate::Text)> {
    let mut forms: Vec<(Uuid, crate::Text, String)> = q
        .forms()
        .iter()
        .filter(|(_, c)| !matches!(c.item.kind, FormKind::TitleBlock | FormKind::Label))
        .filter_map(|(id, _)| {
            let name = form_text(q, id)?;
            let english = name.english();
            Some((id.as_uuid(), name, english))
        })
        .collect();
    forms.sort_by(|a, b| ew_mltext::natural_cmp(&a.2, &b.2).then_with(|| a.0.cmp(&b.0)));
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    forms
        .into_iter()
        .map(|(id, name, english)| {
            let n = seen.entry(english).or_insert(0);
            *n += 1;
            match *n {
                1 => (id, name),
                n => (id, text!("library-form-numbered", name, n.to_string())),
            }
        })
        .collect()
}

/// A function definition's kind in words with its own CP designations, in idx order (`NO contact 13-14`).
fn fndef_kind(def: &ew_schema::FnDef) -> Option<crate::Text> {
    let mut cps: Vec<(u16, String)> = def
        .cps
        .iter()
        .map(|p| (p.idx, p.designation.to_string()))
        .collect();
    cps.sort_unstable();
    let cps: Vec<String> = cps.into_iter().map(|(_, d)| d).collect();
    kind_text(def, &cps)
}

/// The name a held copy is listed by (words, never an ID): a part's number, a symbol's or manufacturer's
/// name, a function definition's kind text ("Black box", "NO contact 13-14"), a form's [`form_name`], a PLC
/// profile's label else its `id@version`, else its key.
fn copy_label(q: &Q, kind: Kind, copy: Uuid) -> String {
    copy_name(q, kind, copy).unwrap_or_else(|| kind_cell(kind))
}

/// [`copy_label`] without its last fallback, the kind's word: `None` for a copy the project does not hold or one
/// without a name. The property grid names a referenced copy by it (a representation's Symbol row and a
/// function's Definition row printed the copy's UUID).
pub(crate) fn copy_name(q: &Q, kind: Kind, copy: Uuid) -> Option<String> {
    fn key<T>(c: &LibCopy<T>, meta: impl Fn(&T) -> &ew_schema::ItemMeta) -> Option<String> {
        meta(&c.item).key.as_ref().map(ToString::to_string)
    }
    let label = match kind {
        Kind::Part => q
            .parts()
            .get(Id::from_uuid(copy))
            .map(|c| c.item.part_number.to_string()),
        Kind::Symbol => q.symbols().get(Id::from_uuid(copy)).and_then(|c| {
            let name = printed_text(q, &c.item.name).to_owned();
            if name.is_empty() {
                key(c, |i| &i.meta)
            } else {
                Some(name)
            }
        }),
        Kind::Fndef => q.fndefs().get(Id::from_uuid(copy)).and_then(|c| {
            let (a, b, d) = &c.item.category;
            fndef_kind(&c.item)
                .map(|t| t.english())
                .or_else(|| key(c, |i| &i.meta))
                .or_else(|| Some(format!("{a}.{b}.{d}")))
        }),
        Kind::Form => form_text(q, Id::from_uuid(copy)).map(|t| t.english()),
        Kind::Manufacturer => q
            .manufacturers()
            .get(Id::from_uuid(copy))
            .map(|c| printed_text(q, &c.item.name).to_owned()),
        Kind::Macro => q
            .table::<LibCopy<MacroDef>>()
            .get(Id::from_uuid(copy))
            .and_then(|c| {
                let name = printed_text(q, &c.item.name).to_owned();
                if name.is_empty() {
                    key(c, |i| &i.meta)
                } else {
                    Some(name)
                }
            }),
        Kind::PlcProfile => q.plc_profiles().get(Id::from_uuid(copy)).map(|c| {
            if c.item.label.is_empty() {
                format!("{}@{}", c.item.profile.id, c.item.profile.version)
            } else {
                c.item.label.clone()
            }
        }),
        _ => None,
    };
    label.filter(|l| !l.is_empty())
}

/// The devices of a macro's first variant as the detail lists them: `-<letter><counter>` and the function text, in
/// fragment order.
fn macro_devices(q: &Q, m: &MacroDef) -> Vec<String> {
    let Some(variant) = m.variants.first() else {
        return Vec::new();
    };
    let records = variant.fragment.get("records").and_then(|r| r.as_array());
    records
        .into_iter()
        .flatten()
        .filter(|r| r.get("$k").and_then(|k| k.as_str()) == Some("device"))
        .filter_map(|r| serde_json::from_value::<Device>(r.clone()).ok())
        .map(|d| {
            let mut tag = format!("-{}", d.tag.letter);
            if let Some(c) = d.tag.counter {
                tag.push_str(&c.to_string());
            }
            let function = printed_text(q, &d.function_text);
            if function.is_empty() {
                tag
            } else {
                format!("{tag} {function}")
            }
        })
        .collect()
}

/// A macro's variable as the detail lists it: its name, its type as the format writes it (`tag_counter`) and its
/// default as it prints, which the window lines up as `<name> (<type in words>)`, with ` = <default>`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MacroVariable {
    /// The variable's name.
    pub name: String,
    /// Its type as the format writes it; empty for a type this version does not know.
    pub ty: String,
    /// Its default as it prints, `None` without one.
    pub default: Option<String>,
}

/// A macro's variables as the detail lists them, in its order.
fn macro_variables(m: &MacroDef) -> Vec<MacroVariable> {
    m.variables
        .iter()
        .map(|v| MacroVariable {
            name: v.name.to_string(),
            ty: var_type_word(&v.ty),
            default: v.default.as_ref().map(ToString::to_string),
        })
        .collect()
}

/// The word of a variable type as the format writes it (`text`, `tag_counter`), empty for a type this version does
/// not know.
fn var_type_word(ty: &ew_schema::VarType) -> String {
    serde_json::to_value(ty)
        .ok()
        .and_then(|t| t.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// What the Macros navigator's detail shows of a macro (FR-MAC-006).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MacroDetail {
    /// The name.
    pub name: String,
    /// The description.
    pub description: String,
    /// The kind in words (`Window`, `Page`), as a text a window renders in its language.
    pub kind: crate::Text,
    /// The macro's key (`motor-start`), empty without one: secondary text after the kind, as the Libraries navigator's
    /// copy detail shows it.
    pub key: String,
    /// The version (`1.2.0`).
    pub version: String,
    /// The library's name, or "In this project" for a copy only the project holds, as a text a window renders in its language.
    pub library: crate::Text,
    /// The thumbnail asset, `None` without one (the detail then says "No preview").
    pub thumbnail: Option<Sha256>,
    /// The devices: `-<letter><counter>` and the function text.
    pub devices: Vec<String>,
    /// The variables.
    pub variables: Vec<MacroVariable>,
    /// The value sets' names.
    pub value_sets: Vec<String>,
    /// The variables as the insert card's fields take them: the name, the type's word (`text`, `number`,
    /// `bool`, …) and the default, `None` without one; in the macro's order.
    pub variable_fields: Vec<(String, String, Option<serde_json::Value>)>,
    /// The value sets' values by variable name, in the order of [`MacroDetail::value_sets`] (a field's
    /// placeholder shows the chosen set's value).
    pub value_set_values: Vec<BTreeMap<String, serde_json::Value>>,
    /// The macro in its library (`version_req` `*`), `None` for a copy no installed library holds: only a macro of an
    /// installed library is inserted (`Session::insert_macro` resolves it).
    pub reference: Option<LibRef>,
    /// The copy ID the macro has in a project.
    pub copy: Uuid,
}

impl MacroDetail {
    fn of(q: &Q, c: &LibCopy<MacroDef>, library: crate::Text, reference: Option<LibRef>) -> MacroDetail {
        MacroDetail {
            name: printed_text(q, &c.item.name).to_owned(),
            description: printed_text(q, &c.item.description).to_owned(),
            kind: macro_kind(&c.item.kind).1,
            key: c
                .item
                .meta
                .key
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            version: c.version.clone(),
            library,
            thumbnail: c.item.thumbnail,
            devices: macro_devices(q, &c.item),
            variables: macro_variables(&c.item),
            value_sets: c.item.value_sets.iter().map(|v| v.name.to_string()).collect(),
            variable_fields: c
                .item
                .variables
                .iter()
                .map(|v| (v.name.to_string(), var_type_word(&v.ty), v.default.clone()))
                .collect(),
            value_set_values: c.item.value_sets.iter().map(|v| v.values.clone()).collect(),
            reference,
            copy: c.id.as_uuid(),
        }
    }
}

/// A macro's thumbnail: the macro inserted on a blank page of a throwaway copy of the
/// project, drawn as the page's sheet display list, the region of the sheet its records cover, and that region about
/// the insertion point on the page.
#[derive(Clone, Debug)]
pub struct MacroThumbnail {
    /// The sheet's width and height, nm.
    pub sheet: (i64, i64),
    /// The page's display list on the sheet (as an export draws it).
    pub content: Arc<ew_dl::DisplayList>,
    /// The region the macro's records cover, `[x0, y0, x1, y1]` in sheet nm, padded by 5 mm on every side.
    pub region: [i64; 4],
    /// A window macro's whole extent about its insertion point, `[x0, y0, x1, y1]` in page nm: the region its records
    /// cover there (its symbols' bodies and their texts), padded by 5 mm, which the macro tool's ghost shows and the
    /// drawing area takes in; `None` for a page macro.
    pub extent: Option<[i64; 4]>,
}

/// What the Libraries navigator's detail shows of a project's library copy: as the Macros navigator's
/// detail shows a macro.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LibraryCopyDetail {
    /// The name, as the row lists it.
    pub name: String,
    /// The kind's name (`form`, `function definition`, [`ew_derive::text::record_name`]), in the UI language from its
    /// text; the window gives it its capital.
    pub kind: crate::Text,
    /// The item's key (`ew.titleblock.qet-a4`), empty without one: secondary text, after the name.
    pub key: String,
    /// The installed library's name as a person reads it ([`crate::parts::library_words`]); `None` when no installed
    /// library holds the item.
    pub library: Option<crate::Text>,
    /// The copy's version (`1.0.0`).
    pub version: String,
    /// The copy's state (`Current`, `Only in this project`), its words in the UI language from its text.
    pub state: crate::Text,
    /// The state's code, as the copy's row badge carries it (`source_missing`; empty for a current copy).
    pub state_code: &'static str,
}

/// The installed libraries of a tier, in the registry's order.
fn of_tier(libs: &[LibraryInfo], tier: Tier) -> impl Iterator<Item = &LibraryInfo> {
    libs.iter().filter(move |l| l.tier == tier)
}

const TIERS: [Tier; 4] = [Tier::System, Tier::Community, Tier::Company, Tier::User];

impl Session {
    /// The macro a row key of the Macros navigator names (its last segment `macro:<library>:<item>` or
    /// `held:<copy>`): the installed library's document, or the project's copy; `None` for another key or a macro
    /// that is gone.
    pub fn macro_detail(&self, key: &str) -> Option<MacroDetail> {
        let last = key.rsplit('/').next()?;
        if let Some(rest) = last.strip_prefix("macro:") {
            let (library, item) = rest.split_once(':')?;
            let (library, item): (Uuid, Uuid) = (library.parse().ok()?, item.parse().ok()?);
            let info = self
                .libraries()
                .libraries()
                .into_iter()
                .find(|l| l.id == library)?;
            let doc = self
                .libraries()
                .documents(library, Kind::Macro)
                .into_iter()
                .find(|d| matches!(d, LibDocument::Macro(c) if c.item_id.as_uuid() == item))?;
            let LibDocument::Macro(c) = doc else { return None };
            return Some(MacroDetail::of(
                &self.query(),
                &c,
                crate::parts::library_words(&info),
                Some(installed(library, item)),
            ));
        }
        let copy: Uuid = last.strip_prefix("held:")?.parse().ok()?;
        self.held_macro(copy)
    }

    /// The macro a Macros navigator row selects, by the copy ID its row stands for: an installed library's, else the
    /// project's copy, as the navigator lists them; `None` for an ID of anything else.
    fn macro_of(&self, copy: Uuid) -> Option<MacroDetail> {
        for info in self.libraries().libraries() {
            for doc in self.libraries().documents(info.id, Kind::Macro) {
                if let LibDocument::Macro(c) = doc
                    && c.id.as_uuid() == copy
                {
                    let reference = installed(info.id, c.item_id.as_uuid());
                    return Some(MacroDetail::of(
                        &self.query(),
                        &c,
                        crate::parts::library_words(&info),
                        Some(reference),
                    ));
                }
            }
        }
        self.held_macro(copy)
    }

    /// The project's macro copy `copy`, which no installed library holds as the navigator lists it.
    fn held_macro(&self, copy: Uuid) -> Option<MacroDetail> {
        let q = self.query();
        let c = q.table::<LibCopy<MacroDef>>().get(Id::from_uuid(copy))?.clone();
        Some(MacroDetail::of(&q, &c, in_project(), None))
    }

    /// The sheet Properties shows of a library item a navigator row selected by its copy ID (`copy`), which is no record
    /// of a sheet kind: a macro of the Macros navigator by its name, its description, its kind, its library and version
    /// and what it holds (its devices, its variables, its value sets); another copy of the Libraries navigator by its name,
    /// its library, its version and its state, as the navigator's detail shows it (its kind is the header's). Every row
    /// is read-only: no command sets a library item's members. `None` for an ID that names neither.
    pub(crate) fn library_sheet(&self, copy: Uuid) -> Option<PropertySheet> {
        let listed = |items: &[String]| items.join(", ");
        let (kind, title, rows) = if let Some(d) = self.macro_of(copy) {
            let kind = Kind::Macro.name();
            let variables: Vec<String> = d.variables.iter().map(|v| v.name.clone()).collect();
            let mut rows = vec![
                read_only_row(kind, "name", text!("choice-name"), plain(d.name.clone())),
                read_only_row(
                    kind,
                    "description",
                    text!("field-word-description"),
                    plain(d.description),
                ),
                read_only_row(kind, "kind", text!("column-kind"), d.kind),
                read_only_row(kind, "library", text!("choice-library"), d.library),
                read_only_row(kind, "version", text!("column-version"), plain(d.version)),
                read_only_row(
                    kind,
                    "devices",
                    text!("choice-devices"),
                    plain(listed(&d.devices)),
                ),
                read_only_row(
                    kind,
                    "variables",
                    text!("column-variables"),
                    plain(listed(&variables)),
                ),
            ];
            if !d.value_sets.is_empty() {
                let sets = plain(listed(&d.value_sets));
                rows.push(read_only_row(
                    kind,
                    "value_sets",
                    text!("field-word-value-sets"),
                    sets,
                ));
            }
            (kind, d.name, rows)
        } else {
            let (kind, d) = self.copy_detail(copy)?;
            let kind = kind.name();
            let rows = vec![
                read_only_row(kind, "name", text!("choice-name"), plain(d.name.clone())),
                read_only_row(
                    kind,
                    "library",
                    text!("choice-library"),
                    d.library.unwrap_or_else(|| plain(String::new())),
                ),
                read_only_row(kind, "version", text!("column-version"), plain(d.version)),
                read_only_row(kind, "state", text!("column-state"), d.state),
            ];
            (kind, d.name, rows)
        };
        Some(PropertySheet {
            rev: self.world().rev.0,
            header: SheetHeader {
                title,
                items: 1,
                kinds: vec![(kind.to_owned(), 1)],
                ..SheetHeader::default()
            },
            sections: vec![SheetSection {
                kind: kind.to_owned(),
                targets: vec![copy],
                rows,
                port: None,
            }],
            missing: 0,
            read_only: None,
            languages: Vec::new(),
        })
    }

    /// The thumbnail of the macro a row key of the Macros navigator names (doc 16a's detail pane): the
    /// macro of an installed library inserted with its defaults on a new blank page (a window macro at a grid point
    /// 20 steps from the page's corner; a page macro's first page after it) on a throwaway engine over the current
    /// snapshot, without the prevent rules, so the session is never touched and a conflict does not stop the
    /// drawing; a held copy of another version is updated there first. `None` for a macro no installed library holds, one that does not insert, or one that draws nothing.
    pub fn macro_thumbnail(&self, key: &str) -> Option<MacroThumbnail> {
        const PAD: i64 = 5_000_000;
        let detail = self.macro_detail(key)?;
        let reference = detail.reference.clone()?;
        let (before, last) = {
            let q = self.query();
            let before: BTreeSet<Uuid> = q.pages().iter().map(|(id, _)| id.as_uuid()).collect();
            let last = q
                .get::<ew_derive::PageOrder>(())
                .entries
                .iter()
                .rev()
                .find_map(|e| match e.page {
                    ew_derive::PageRef::Drawn(p) => Some(p.as_uuid()),
                    _ => None,
                })?;
            (before, last)
        };
        let mut engine =
            ew_commands::Engine::new(self.world().model.clone(), ew_commands::EngineOptions::default());
        let create = crate::commands::CreatePage {
            after: Some(ew_ids::Id::from_uuid(last)),
            ..Default::default()
        };
        engine.execute(&create).ok()?;
        // A project that holds another version of the macro first takes the library's (an insertion refuses a held
        // copy of another version); nothing to do when the held copy is current or there is none.
        if let Ok(plan) = self.update_from_library(&[detail.copy], &[]) {
            let update = engine.resolve(&plan.command).ok()?;
            let preview = engine.preview(update.as_ref()).ok()?;
            engine.commit(preview).ok()?;
        }
        let blank = {
            let q = self.query_over(engine.model());
            q.pages()
                .iter()
                .map(|(id, _)| id.as_uuid())
                .find(|id| !before.contains(id))?
        };
        let g = ew_units::Grid::QET_10PX;
        let corner = g.at(20).unwrap_or_default();
        let at = crate::InsertAt {
            page: blank,
            at: (detail.kind == macro_kind(&MacroKind::Window).1).then(|| ew_units::Pt2::new(corner, corner)),
            orient: ew_units::Orient2::R0,
        };
        let instance = ew_ids::v5::macro_thumbnail_instance_id(detail.copy);
        let cmd = self
            .insert_macro(&reference, &at, &crate::MacroValues::default(), instance)
            .ok()?;
        let resolved = engine.resolve(&cmd).ok()?;
        let preview = engine.preview(resolved.as_ref()).ok()?;
        let q = self.query_over(preview.candidate());
        let window = detail.kind == macro_kind(&MacroKind::Window).1;
        let order = q.get::<ew_derive::PageOrder>(());
        let label = order
            .entries
            .iter()
            .find(|e| match e.page {
                ew_derive::PageRef::Drawn(p) => {
                    let p = p.as_uuid();
                    if window {
                        p == blank
                    } else {
                        !before.contains(&p) && p != blank
                    }
                }
                _ => false,
            })?
            .folio
            .clone();
        let pages = crate::output::export_pages_with(
            &q,
            &crate::output::ExportOptions {
                pages: crate::output::PageSelection::Folios(vec![label]),
                ..crate::output::ExportOptions::default()
            },
            &crate::output::ExportAssets::default(),
        )
        .ok()?;
        let first = pages.pages.into_iter().next()?;
        let mut region: Option<[i64; 4]> = None;
        for (_, r) in first.content.entity_bounds() {
            let (x0, y0, x1, y1) = (r.min().x.0, r.min().y.0, r.max().x.0, r.max().y.0);
            region = Some(match region {
                None => [x0, y0, x1, y1],
                Some([a, b, c, d]) => [a.min(x0), b.min(y0), c.max(x1), d.max(y1)],
            });
        }
        let [x0, y0, x1, y1] = region?;
        let region = [
            x0.saturating_sub(PAD),
            y0.saturating_sub(PAD),
            x1.saturating_add(PAD),
            y1.saturating_add(PAD),
        ];
        // The region on the page, about the insertion point: the blank page's frame maps it back.
        let extent = window.then(|| {
            let frame = q.get::<crate::output::view::PageFrameOf>(ew_derive::PageRef::Drawn(
                ew_ids::Id::from_uuid(blank),
            ));
            let map = (*frame)
                .as_ref()
                .map_or(ew_scene::forms::SheetMap::IDENTITY, |f| {
                    ew_scene::forms::SheetMap::of(&f.form)
                });
            let lo = map.unapply(ew_units::Pt2::new(
                ew_units::Nm(region[0]),
                ew_units::Nm(region[1]),
            ));
            let hi = map.unapply(ew_units::Pt2::new(
                ew_units::Nm(region[2]),
                ew_units::Nm(region[3]),
            ));
            [
                lo.x.0.saturating_sub(corner.0),
                lo.y.0.saturating_sub(corner.0),
                hi.x.0.saturating_sub(corner.0),
                hi.y.0.saturating_sub(corner.0),
            ]
        });
        Some(MacroThumbnail {
            sheet: (first.width.0, first.height.0),
            content: Arc::new(first.content),
            region,
            extent,
        })
    }

    /// The project's library copy a row key of the Libraries navigator names (its last segment `copy:<copy>`), as
    /// its detail shows it; `None` for another key or a copy the project no longer valids.
    pub fn library_copy_detail(&self, key: &str) -> Option<LibraryCopyDetail> {
        let copy: Uuid = key.rsplit('/').next()?.strip_prefix("copy:")?.parse().ok()?;
        self.copy_detail(copy).map(|(_, d)| d)
    }

    /// [`Session::library_copy_detail`] of the copy `copy`, with its kind.
    fn copy_detail(&self, copy: Uuid) -> Option<(Kind, LibraryCopyDetail)> {
        let s = self.library_status().into_iter().find(|s| s.copy == copy)?;
        let q = self.query();
        let item_key = |meta: Option<&ew_schema::ItemMeta>| {
            meta.and_then(|m| m.key.as_ref())
                .map(ToString::to_string)
                .unwrap_or_default()
        };
        let key = match s.kind {
            Kind::Part => item_key(q.parts().get(Id::from_uuid(copy)).map(|c| &c.item.meta)),
            Kind::Symbol => item_key(q.symbols().get(Id::from_uuid(copy)).map(|c| &c.item.meta)),
            Kind::Fndef => item_key(q.fndefs().get(Id::from_uuid(copy)).map(|c| &c.item.meta)),
            Kind::Form => item_key(q.forms().get(Id::from_uuid(copy)).map(|c| &c.item.meta)),
            Kind::Macro => item_key(
                q.table::<LibCopy<MacroDef>>()
                    .get(Id::from_uuid(copy))
                    .map(|c| &c.item.meta),
            ),
            _ => String::new(),
        };
        let library = self.library_words(s.library);
        Some((
            s.kind,
            LibraryCopyDetail {
                name: copy_label(&q, s.kind, copy),
                kind: ew_derive::text::record_name(s.kind),
                key,
                library,
                version: s.version.clone(),
                state: copy_state(&s.state).1,
                state_code: copy_state(&s.state).0,
            },
        ))
    }

    /// A new macro instance ID for an insertion of the macro copy `copy` (the shell mints it and
    /// the command log records it): `v5(copy, "instance" ‖ n)` for the first `n` from the number of instances the
    /// project holds whose ID it does not hold. Equal projects give equal IDs, so a script inserts the same records.
    pub fn next_macro_instance(&self, copy: Uuid) -> Uuid {
        let q = self.query();
        let table = q.table::<ew_schema::MacroInstance>();
        let held: BTreeSet<Uuid> = table.iter().map(|(id, _)| id.as_uuid()).collect();
        (held.len()..)
            .map(|n| ew_ids::v5::macro_instance_id(copy, Some(n)))
            .find(|id| !held.contains(id))
            .unwrap_or_else(|| ew_ids::v5::macro_instance_id(copy, None))
    }

    /// Macros: tier → macro of every installed library, then "In this project" → the macro copies the
    /// project holds that no listed row names. A macro the project holds carries its copy's state as a badge
    /// ([`Session::library_status`]: a re-saved macro reads "Update available").
    pub(super) fn macros_table(&self, q: &Q, b: &mut Builder) {
        let libs = self.libraries().libraries();
        let states: BTreeMap<Uuid, &'static str> = self
            .library_status()
            .into_iter()
            .filter(|s| s.kind == Kind::Macro)
            .map(|s| (s.copy, copy_state(&s.state).0))
            .collect();
        let state = |c: &LibCopy<MacroDef>| states.get(&c.id.as_uuid()).copied();
        let mut listed: BTreeSet<Uuid> = BTreeSet::new();
        for tier in TIERS {
            let mut rows: Vec<(LibraryInfo, LibCopy<MacroDef>)> = Vec::new();
            for lib in of_tier(&libs, tier) {
                for doc in self.libraries().documents(lib.id, Kind::Macro) {
                    if let LibDocument::Macro(c) = doc {
                        rows.push((lib.clone(), c));
                    }
                }
            }
            if rows.is_empty() {
                continue;
            }
            let tnode = tier_group(b, tier, tier_text(tier));
            for (lib, c) in rows {
                listed.insert(c.id.as_uuid());
                let segment = format!("macro:{}:{}", lib.id, c.item_id.as_uuid());
                macro_row(
                    q,
                    b,
                    tnode,
                    &segment,
                    &c,
                    crate::parts::library_words(&lib),
                    Some(tier),
                    state(&c),
                );
            }
        }
        let held: Vec<LibCopy<MacroDef>> = q
            .table::<LibCopy<MacroDef>>()
            .iter()
            .filter(|(id, _)| !listed.contains(&id.as_uuid()))
            .map(|(_, c)| (**c).clone())
            .collect();
        if held.is_empty() {
            return;
        }
        let gnode = project_group(b);
        for c in held {
            let segment = format!("held:{}", c.id.as_uuid());
            macro_row(q, b, gnode, &segment, &c, in_project(), None, state(&c));
        }
    }

    /// Libraries: tier → library, then "In this project" → the project's library copies with
    /// their state ([`Session::library_status`]) and the devices that use them.
    pub(super) fn libraries_table(&self, q: &Q, b: &mut Builder) {
        let libs = self.libraries().libraries();
        for tier in TIERS {
            if of_tier(&libs, tier).next().is_none() {
                continue;
            }
            let tnode = tier_group(b, tier, tier_text(tier));
            for lib in of_tier(&libs, tier) {
                let access = if lib.writable {
                    text!("lib-access-writable")
                } else {
                    text!("status-bar-read-only")
                };
                let mut badges = Vec::new();
                if matches!(lib.index, IndexState::Failed(_)) {
                    badges.push("index_failed".to_owned());
                }
                // An address profile that does not render, as `ew lib list` notes it.
                let unreadable = crate::unreadable_profiles(self.libraries(), lib.id);
                if !unreadable.is_empty() {
                    badges.push("profile_unreadable".to_owned());
                }
                let notes: Vec<crate::TextArg> = std::iter::once(index_word(&lib.index))
                    .chain(unreadable)
                    .map(crate::TextArg::Text)
                    .collect();
                let between = || text!("lib-notes-between");
                let state = crate::Text::bare(ew_l10n::List::new(notes, between(), between()));
                let cells = vec![
                    crate::parts::library_words(lib),
                    text!("choice-library"),
                    tier_text(tier),
                    plain(lib.version.clone()),
                    plain(lib.licence.clone()),
                    access,
                    state,
                    plain(""),
                ];
                let mut facets = vec![
                    ("kind".to_owned(), NavRole::Library.word().to_owned()),
                    ("tier".to_owned(), tier.name().to_owned()),
                ];
                if lib.writable {
                    facets.push(("writable".to_owned(), String::new()));
                }
                b.push(
                    Some(tnode),
                    NavRole::Library,
                    &format!("library:{}", lib.id),
                    crate::parts::library_words(lib),
                    badges,
                    Vec::new(),
                    Vec::new(),
                    Some(cells),
                    facets,
                );
            }
        }
        let status = self.library_status();
        if status.is_empty() {
            return;
        }
        let gnode = project_group(b);
        let heading = ew_derive::project_heading(q);
        for s in status {
            let (code, words) = copy_state(&s.state);
            // A function definition by its kind in words, any other copy by its name.
            let label = (s.kind == Kind::Fndef)
                .then(|| {
                    q.fndefs()
                        .get(Id::from_uuid(s.copy))
                        .and_then(|c| fndef_kind(&c.item))
                })
                .flatten()
                .unwrap_or_else(|| plain(copy_label(q, s.kind, s.copy)));
            let mut tags: Vec<String> = (s.devices.iter())
                .map(|d| ew_derive::list_tag(q, *d, None, &heading))
                .collect();
            tags.retain(|t| !t.is_empty());
            let used_by = if tags.len() > USED_BY_SHOWN {
                format!(
                    "{} +{}",
                    tags[..USED_BY_SHOWN].join(", "),
                    tags.len() - USED_BY_SHOWN
                )
            } else {
                tags.join(", ")
            };
            let cells = vec![
                label.clone(),
                kind_heading(s.kind),
                plain(""),
                plain(s.version.clone()),
                plain(""),
                plain(""),
                words,
                plain(used_by),
            ];
            let mut facets = vec![
                ("kind".to_owned(), NavRole::LibCopy.word().to_owned()),
                ("kind".to_owned(), s.kind.name().to_owned()),
            ];
            let badges = if code.is_empty() {
                facets.push(("state".to_owned(), "current".to_owned()));
                Vec::new()
            } else {
                facets.push(("state".to_owned(), code.to_owned()));
                vec![code.to_owned()]
            };
            let mut records = vec![s.copy];
            records.extend(s.devices.iter().map(|d| d.as_uuid()));
            b.push(
                Some(gnode),
                NavRole::LibCopy,
                &format!("copy:{}", s.copy),
                label,
                badges,
                records,
                Vec::new(),
                Some(cells),
                facets,
            );
        }
    }
}

/// A tier's group node, labelled `label`.
fn tier_group(b: &mut Builder, tier: Tier, label: crate::Text) -> u32 {
    b.push(
        None,
        NavRole::Tier,
        &format!("tier:{}", tier.name()),
        label,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        None,
        vec![
            ("kind".to_owned(), NavRole::Tier.word().to_owned()),
            ("tier".to_owned(), tier.name().to_owned()),
        ],
    )
}

/// The group node of the project's own copies.
fn project_group(b: &mut Builder) -> u32 {
    b.push(
        None,
        NavRole::ProjectCopies,
        "project",
        in_project(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        None,
        vec![("kind".to_owned(), NavRole::ProjectCopies.word().to_owned())],
    )
}

/// One macro row: its name, kind, version, library, device and variable counts; the facets `kind:macro`,
/// `kind:<window|page|symbol|other>` and `tier:<name>`; for a macro the project holds, `state:<code>` (`current` for a
/// current copy) and the state's badge ([`copy_state`]'s code, none when current).
#[allow(clippy::too_many_arguments)]
fn macro_row(
    q: &Q,
    b: &mut Builder,
    parent: u32,
    segment: &str,
    c: &LibCopy<MacroDef>,
    library: crate::Text,
    tier: Option<Tier>,
    state: Option<&'static str>,
) {
    let name = printed_text(q, &c.item.name).to_owned();
    let (code, kind) = macro_kind(&c.item.kind);
    let cells = vec![
        plain(name.clone()),
        kind,
        plain(c.version.clone()),
        library,
        plain(macro_devices(q, &c.item).len().to_string()),
        plain(c.item.variables.len().to_string()),
    ];
    let mut facets = vec![
        ("kind".to_owned(), NavRole::Macro.word().to_owned()),
        ("kind".to_owned(), code.to_owned()),
    ];
    if let Some(t) = tier {
        facets.push(("tier".to_owned(), t.name().to_owned()));
    }
    let mut badges = Vec::new();
    match state {
        Some("") => facets.push(("state".to_owned(), "current".to_owned())),
        Some(code) => {
            facets.push(("state".to_owned(), code.to_owned()));
            badges.push(code.to_owned());
        }
        None => {}
    }
    b.push(
        Some(parent),
        NavRole::Macro,
        segment,
        plain(name),
        badges,
        vec![c.id.as_uuid()],
        Vec::new(),
        Some(cells),
        facets,
    );
}
