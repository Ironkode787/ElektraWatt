// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of Parts that the window shows by a value of its own: a macro variable's type, the part chooser's view
//! and a symbol's discipline.

use crate::key;
use crate::strings::text;

/// The word of a macro variable's type in the UI language: the words `macro.insert`'s coercion refusals use for it (a
/// `tag_counter` takes "a tag counter (an integer from 1)", so it is "tag counter", "kenmerkteller"); a type this
/// version does not know is its key with spaces. The window never prints a raw type key.
pub fn var_type_word(ty: &str) -> String {
    let key = match ty {
        "text" => key!("var-type-text"),
        "ident" => key!("var-type-ident"),
        "number" => key!("var-type-number"),
        "bool" => key!("var-type-bool"),
        "state" => key!("var-type-state"),
        "part" => key!("var-type-part"),
        "process_tag" => key!("var-type-process-tag"),
        "channel_binding" => key!("var-type-channel-binding"),
        "address" => key!("var-type-address"),
        "tag_counter" => key!("var-type-tag-counter"),
        "device_ref" => key!("var-type-device-ref"),
        other => return other.replace('_', " "),
    };
    text(key).to_owned()
}

/// The words of the part chooser's view `v` (All, In this project, Favourites, Recent).
pub fn offer_view_words(v: ew_api::OfferView) -> &'static str {
    use ew_api::OfferView as V;
    text(match v {
        V::All => key!("part-choose-view-all"),
        V::Project => key!("part-choose-view-project"),
        V::Favourites => key!("part-choose-view-favourites"),
        V::Recent => key!("part-choose-view-recent"),
    })
}

/// What a symbol is for, in words ("Pneumatic"), as the place picker's ratings column says it; empty for a discipline
/// of a newer format.
pub fn discipline_words(d: &ew_api::symbols::schema::Discipline) -> String {
    use ew_api::symbols::schema::Discipline;
    let key = match d {
        Discipline::Electrical => key!("choice-electrical"),
        Discipline::Pneumatic => key!("choice-pneumatic"),
        Discipline::Vacuum => key!("choice-vacuum"),
        Discipline::Hydraulic => key!("choice-hydraulic"),
        Discipline::Bus => key!("choice-bus"),
        Discipline::Unknown(_) => return String::new(),
    };
    text(key).to_owned()
}
