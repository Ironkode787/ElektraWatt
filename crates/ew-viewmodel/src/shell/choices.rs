// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The closed sets of choices the window shows through `strings::choice_text`:
//! a form field's `choices` is a `&'static` [`ClosedChoices`], which only this module
//! can build, and the one `closed_choices!` invocation below defines every set and [`ALL`] from the same lines, so a
//! set a form names is in [`ALL`] by construction and the choice-word test reads it. A run-time list (the project's
//! locations, the enclosure parts) is an open set in a field's `options`, outside the type.

/// One closed set of choices, in order. Its value list is private to this module, so a list built elsewhere does not
/// compile:
///
/// ```compile_fail
/// static OTHER: ew_viewmodel::shell::choices::ClosedChoices = ew_viewmodel::shell::choices::ClosedChoices(&["x"]);
/// ```
#[derive(PartialEq, Eq, Debug)]
pub struct ClosedChoices(&'static [&'static str]);

impl ClosedChoices {
    /// The values, in order.
    pub fn values(&self) -> &'static [&'static str] {
        self.0
    }
}

impl std::ops::Deref for ClosedChoices {
    type Target = [&'static str];

    fn deref(&self) -> &[&'static str] {
        self.0
    }
}

impl<'a> IntoIterator for &'a ClosedChoices {
    type Item = &'a &'static str;
    type IntoIter = std::slice::Iter<'a, &'static str>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

/// A free-text field's choices: none. Not a closed set, so not in [`ALL`].
pub static NONE: ClosedChoices = ClosedChoices(&[]);

/// Defines each closed set as a `pub static` and [`ALL`] from the same lines.
macro_rules! closed_choices {
    ($($(#[$doc:meta])* $name:ident = $values:expr;)*) => {
        $($(#[$doc])* pub static $name: ClosedChoices = ClosedChoices($values);)*

        /// Every closed set of this module (the choice-word test reads it).
        pub static ALL: &[&ClosedChoices] = &[$(&$name),*];

        /// The closed set named `name` (`PAGE_TYPES`), as an action's signature names it (`enum(@PAGE_TYPES)`).
        pub fn by_name(name: &str) -> Option<&'static ClosedChoices> {
            match name {
                $(stringify!($name) => Some(&$name),)*
                _ => None,
            }
        }
    };
}

closed_choices! {
    /// New page's page types.
    PAGE_TYPES = super::creation::PAGE_TYPES;
    /// Label file…' delimiters of a label file's CSV.
    DELIMITER = ew_api::Delimiter::NAMES;
    /// Label file…' forms of a label file.
    FILE_FORM = ew_api::FileForm::NAMES;
    /// New page's connection grids.
    PAGE_GRIDS = super::creation::PAGE_GRIDS;
    /// New structure node's aspects.
    STRUCTURE_KINDS = super::creation::STRUCTURE_KINDS;
    /// A yes-or-no field (drawn as a check box).
    BOOL = super::bulk::BOOL_CHOICES;
    /// Drilling…'s paper sizes.
    PAPERS = &ew_api::output::Paper::WORDS;
    /// Renumber devices…' scopes.
    DEVICE_SCOPES = super::bulk::DEVICE_SCOPES;
    /// The scopes of the list of Parts (`parts.find`'s `scope`).
    PART_SCOPES = &ew_api::parts::PartScope::WORDS;
    /// Renumber devices…' schemes.
    SCHEMES = ew_api::commands::NumberingScheme::NAMES;
    /// Save as macro's kinds.
    MACRO_KINDS = &["window", "page"];
    /// The revision forms' roles: the party roles a role field offers (FR-PRJ-003), the checker's first.
    ROLES = &["checker", "engineer", "author", "panel_builder", "customer", "end_user"];
    /// A fluid line's kinds (T25; not a form field).
    LINE_KINDS = crate::strings::LINE_KINDS;
    /// Fluid settings…' Numbering: None | Per page.
    LINE_TAGS = &["none", "page_counter"];
    /// New medium…'s Kind: the disciplines a medium takes (`fluid.medium.edit`).
    MEDIUM_KINDS = &["pneumatic", "vacuum", "hydraulic"];
    /// Supply's systems: what comes in from the mains.
    SUPPLY_SYSTEMS = &["supply_3p", "supply_3p_no_n", "supply_1p", "supply_dc", "supply_own"];
    /// New field of your own…'s One value for: the whole project or each page.
    FIELD_SCOPES = &["whole_project", "each_page"];
}
