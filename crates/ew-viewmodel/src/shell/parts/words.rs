// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of Parts that the window shows by a value of its own: a macro variable's type and the part chooser's
//! view.

use crate::key;
use crate::strings::text;

/// The word of a macro variable's type (`ty` as the format writes it, `tag_counter`) in the UI language: the words
/// `macro.insert`'s coercion refusals use for it (a `tag_counter` takes "a tag counter (an integer from 1)", so it is
/// "tag counter", "kenmerkteller"). The match names every type this version knows, so a new one does not build until
/// it has its word; a type of a newer format is its key with spaces. The window never prints a raw type key.
pub fn var_type_word(ty: &str) -> String {
    use ew_api::VarType as T;
    let known = serde_json::from_value::<T>(serde_json::Value::from(ty)).ok();
    let key = match known {
        Some(T::Text) => key!("var-type-text"),
        Some(T::Ident) => key!("var-type-ident"),
        Some(T::Number) => key!("var-type-number"),
        Some(T::Bool) => key!("var-type-bool"),
        Some(T::State) => key!("var-type-state"),
        Some(T::Part) => key!("var-type-part"),
        Some(T::ProcessTag) => key!("var-type-process-tag"),
        Some(T::ChannelBinding) => key!("var-type-channel-binding"),
        Some(T::Address) => key!("var-type-address"),
        Some(T::TagCounter) => key!("var-type-tag-counter"),
        Some(T::DeviceRef) => key!("var-type-device-ref"),
        Some(T::TextSlots) => key!("var-type-text-slots"),
        Some(T::Unknown(_)) | None => return ty.replace('_', " "),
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
