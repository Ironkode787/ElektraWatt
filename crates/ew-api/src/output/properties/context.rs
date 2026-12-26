// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The display and parse context of the property sheet: how a row's value is shown and read back (a part, a
//! structure node's path, a record's label, the date format, the company colour codes, the slot choices).
//!
//! Not here: the rows themselves (`sections.rs` and the `*_rows.rs` files beside this one); the field types and
//! their texts (`output/fields.rs`).

use std::collections::{BTreeMap, BTreeSet};

use ew_derive::{Q, StructurePath};
use ew_ids::{Id, Uuid};
use ew_rds::Aspect;
use ew_schema::{Device, Kind, StructureNode};

use super::header::record_title;
use crate::output::fields::{DisplayCx, ParseCx};

/// What the sheet's texts and the editors' parsers read from the project.
pub(crate) struct SheetCx<'q> {
    pub(super) q: &'q Q,
    pub(super) source: Option<String>,
    /// The libraries' parts the project does not hold, listed after its copies (the Parts row).
    library: Vec<crate::output::fields::PartCopyText>,
    /// The session whose libraries the rule of offered parts reads.
    session: &'q crate::Session,
    /// The levels of a terminal block the selection names ([`ew_derive::selected_decks`]): the bridges a row means.
    pub(super) decks: BTreeMap<Id<Device>, BTreeSet<u8>>,
    /// The copies and the items a list of parts leaves out (`Session::not_offered`), worked out when a row first
    /// resolves a part: a sheet that resolves none opens no library.
    not_offered: std::cell::OnceCell<crate::parts::NotOffered>,
    /// The decimal mark of who types into the context ([`ParseCx::typed_comma`]); `None` for a sheet only shown.
    typed: Option<bool>,
}

/// The project's source language, as a sheet's texts read it.
pub(crate) fn source_language(q: &Q) -> Option<String> {
    q.project().languages.as_ref().map(|l| l.source.to_string())
}

/// The printed code path of a structure node (`+J-E-2416`).
pub(crate) fn node_path(q: &Q, node: Id<StructureNode>) -> Option<String> {
    let path = q.get::<StructurePath>(node);
    path.aspect?;
    Some(path.designation())
}

impl<'q> SheetCx<'q> {
    /// The context of `q` in `session`: a part named by its number is resolved among the parts offered, by the one rule
    /// of every list that offers parts (`Session::not_offered`), so no copy a part was kept from is a second choice.
    pub(crate) fn new(q: &'q Q, session: &'q crate::Session) -> SheetCx<'q> {
        SheetCx {
            q,
            source: source_language(q),
            library: Vec::new(),
            session,
            decks: BTreeMap::new(),
            not_offered: std::cell::OnceCell::new(),
            typed: None,
        }
    }

    /// The context of a text typed by one whose decimal mark is `comma` (`true` a comma).
    pub(crate) fn typed(mut self, comma: Option<bool>) -> SheetCx<'q> {
        self.typed = comma;
        self
    }

    /// Whether the editor of the row `path` of `kind` reads `text` back as `json`: the row is edited in the words it
    /// shows (a scale's `1:5`, a cable length's `5 m`).
    pub(super) fn reads_back(&self, kind: &str, path: &str, text: &str, json: &serde_json::Value) -> bool {
        self.session
            .read_field_text(kind, path, text)
            .is_ok_and(|parsed| parsed.value == *json)
    }

    /// The rule of offered parts, worked out on first use.
    fn not_offered(&self) -> &crate::parts::NotOffered {
        self.not_offered.get_or_init(|| self.session.not_offered())
    }

    /// The context with the libraries' parts that `q` does not hold among the part copies.
    pub(super) fn with_library_parts(mut self) -> SheetCx<'q> {
        let session = self.session;
        // A part's description in the sheet's language, else English, else the first.
        let lang = self.q.project().languages.as_ref().map(|l| l.source.clone());
        self.library = session
            .library_parts()
            .into_iter()
            .filter(|c| !self.q.parts().contains(c.id) && !self.not_offered().item(c.item_id.as_uuid()))
            .map(|c| crate::output::fields::PartCopyText {
                id: c.id.as_uuid().hyphenated().to_string(),
                number: c.item.part_number.as_str().to_owned(),
                manufacturer: session.library_manufacturer(&c.item.manufacturer),
                kind: crate::part_offers::kind_word(&c.item.kind),
                description: ew_derive::text_in(&c.item.description, lang.as_ref()).to_owned(),
            })
            .collect();
        self
    }

    fn part(&self, copy: &str) -> Option<(String, String)> {
        let uuid = Uuid::parse_str(copy).ok()?;
        let p = self.q.parts().get(Id::from_uuid(uuid))?;
        Some((
            p.item.part_number.as_str().to_owned(),
            ew_derive::manufacturer_name(self.q, &p.item.manufacturer),
        ))
    }

    /// The printed code path of a structure node (`+J-E-2416`).
    pub(super) fn node_path(&self, node: Id<StructureNode>) -> Option<String> {
        node_path(self.q, node)
    }
}

impl DisplayCx for SheetCx<'_> {
    fn part_text(&self, copy: &str) -> Option<String> {
        self.part(copy).map(|(pn, mfr)| format!("{pn} ({mfr})"))
    }

    fn part_number(&self, copy: &str) -> Option<String> {
        self.part(copy).map(|(pn, _)| pn)
    }

    fn node_text(&self, node: &str) -> Option<String> {
        let uuid = Uuid::parse_str(node).ok()?;
        self.node_path(Id::from_uuid(uuid))
    }

    fn record_label(&self, id: &str) -> Option<String> {
        let uuid = Uuid::parse_str(id).ok()?;
        record_title(self.q, uuid, self.source.as_deref()).or_else(|| {
            // A library copy (a representation's symbol, a function's definition, a page's form) by its name.
            [Kind::Symbol, Kind::Fndef, Kind::Form]
                .into_iter()
                .find_map(|k| crate::output::navigators::libraries::copy_name(self.q, k, uuid))
        })
    }

    fn source_language(&self) -> Option<String> {
        self.source.clone()
    }

    fn date_format(&self) -> ew_schema::DateFormat {
        self.q.project().settings.formatting.date_format()
    }

    fn decimal_comma(&self) -> bool {
        crate::output::layout_edit::comma(self.q)
    }

    fn endpoint_text(&self, endpoint: &serde_json::Value) -> Option<String> {
        let endpoint: ew_schema::Endpoint = serde_json::from_value(endpoint.clone()).ok()?;
        let cp = ew_derive::CpRef::of(ew_model::EndpointKey::of(&endpoint)?)?;
        Some(ew_derive::cp_label(self.q, cp))
    }

    fn cable_length(&self, source: &ew_schema::LengthSource) -> Option<String> {
        Some(cable_length_text(self.q, source))
    }
}

/// A cable's length source as the project's lists print it (`2 m`, `from part`).
pub(crate) fn cable_length_text(q: &Q, source: &ew_schema::LengthSource) -> String {
    let opts = ew_reports::render::RenderOptions {
        lang: ew_derive::print_language(q),
        ..ew_reports::render::RenderOptions::default()
    };
    ew_reports::render::render(q, &ew_reports::length_source_cell(source), &opts)
}

/// The structure aspect a structure-assignment member names.
fn aspect_of_member(member: &str) -> Option<Aspect> {
    Some(match member {
        "functional_assignment" => Aspect::FunctionalAssignment,
        "function" => Aspect::Function,
        "installation_site" => Aspect::InstallationSite,
        "location" => Aspect::Location,
        "document_kind" => Aspect::DocumentKind,
        "user_defined" => Aspect::UserDefined,
        "type" => Aspect::Type,
        _ => return None,
    })
}

/// The label of the row of an aspect's structure assignment; a device's function and location rows say they are the
/// effective ones (`effective`), a page's are the assignments themselves.
pub(crate) fn aspect_label(aspect: Aspect, effective: bool) -> crate::Text {
    match aspect {
        Aspect::FunctionalAssignment => text!("field-word-functional-assignment"),
        Aspect::Function if effective => text!("field-device-derived-structure-function"),
        Aspect::Function => text!("field-word-function"),
        Aspect::InstallationSite => text!("field-word-installation-site"),
        Aspect::Location if effective => text!("field-device-derived-structure-location"),
        Aspect::Location => text!("field-word-location"),
        Aspect::DocumentKind => text!("field-word-document-kind"),
        Aspect::UserDefined => text!("field-word-user-defined"),
        Aspect::Type => text!("field-word-type"),
        Aspect::Product => text!("field-word-product"),
    }
}

/// The structure-assignment member of an aspect.
pub(super) fn member_of_aspect(aspect: Aspect) -> &'static str {
    match aspect {
        Aspect::FunctionalAssignment => "functional_assignment",
        Aspect::Function => "function",
        Aspect::InstallationSite => "installation_site",
        Aspect::Location => "location",
        Aspect::DocumentKind => "document_kind",
        Aspect::UserDefined => "user_defined",
        Aspect::Type => "type",
        Aspect::Product => "product",
    }
}

impl ParseCx for SheetCx<'_> {
    fn date_format(&self) -> ew_schema::DateFormat {
        self.q.project().settings.formatting.date_format()
    }

    fn frame_forms(&self) -> Vec<(String, crate::Text)> {
        crate::output::navigators::libraries::frame_forms(self.q)
            .into_iter()
            .map(|(id, name)| (id.to_string(), name))
            .collect()
    }

    fn company_codes(&self) -> Vec<(String, String)> {
        self.colour_profile()
            .as_ref()
            .map(ew_derive::company_codes)
            .unwrap_or_default()
    }

    fn colour_profile(&self) -> Option<serde_json::Value> {
        self.q.project().settings.extra.get("colour_profile").cloned()
    }

    fn typed_comma(&self) -> Option<bool> {
        self.typed
    }

    fn part_copies(&self) -> Vec<crate::output::fields::PartCopyText> {
        self.q
            .parts()
            .iter()
            .filter(|(id, _)| !self.not_offered().copy(id.as_uuid()))
            .map(|(id, p)| crate::output::fields::PartCopyText {
                id: id.as_uuid().hyphenated().to_string(),
                number: p.item.part_number.as_str().to_owned(),
                manufacturer: ew_derive::manufacturer_name(self.q, &p.item.manufacturer),
                kind: crate::part_offers::kind_word(&p.item.kind),
                description: ew_derive::printed_text(self.q, &p.item.description).to_owned(),
            })
            .collect()
    }

    fn library_parts(&self) -> Vec<crate::output::fields::PartCopyText> {
        self.library.clone()
    }

    fn mountable_parts(&self) -> std::collections::BTreeSet<String> {
        (self.q.parts().iter())
            .filter(|(_, p)| ew_derive::part_mountable(self.q, &p.item))
            .map(|(id, _)| id.as_uuid().hyphenated().to_string())
            .collect()
    }

    fn slot_nodes(&self, member: &str) -> Vec<(String, String, Vec<String>)> {
        let Some(aspect) = aspect_of_member(member) else {
            return Vec::new();
        };
        // In the one order of the structure, as the Project structure panel lists them.
        self.session
            .structure_nodes(aspect)
            .into_iter()
            .map(|n| (n.id.hyphenated().to_string(), n.designation, n.aliases))
            .collect()
    }
}
