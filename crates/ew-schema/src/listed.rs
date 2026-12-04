// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Where a part is listed (doc 07 §5.4): the one rule every reader asks.

use crate::{CategoryKey, LibRef, Part};

/// Where a part is listed (doc 07 §5.4), the one rule: what a person typed under Listed under (`own`), else the category
/// of the function definition of its main template entry, the first where none is marked main. `template` is the
/// template's entries in order, each as whether it is the main one and its reference; `category_of` reads a reference's
/// category, where the caller finds it (a project's held copy, a library, the libraries' index). Every reader of where a
/// part is listed (the part dialog's filter, the browsers, the index, a device's letter) asks this; Save writes only
/// what a person typed.
pub fn listed_under<R, C>(
    own: Option<C>,
    template: impl IntoIterator<Item = (bool, R)>,
    category_of: impl FnOnce(R) -> Option<C>,
) -> Option<C> {
    if own.is_some() {
        return own;
    }
    let mut first = None;
    for (main, r) in template {
        if main {
            return category_of(r);
        }
        first.get_or_insert(r);
    }
    first.and_then(category_of)
}

impl Part {
    /// Where the part is listed ([`listed_under`]): its own category, else its main function's, which `category_of`
    /// reads from the function definition a template reference names.
    pub fn listed_under(
        &self,
        category_of: impl FnOnce(&LibRef) -> Option<CategoryKey>,
    ) -> Option<CategoryKey> {
        listed_under(
            self.category.clone(),
            self.function_template.iter().map(|t| (t.main, &t.fndef)),
            category_of,
        )
    }
}
