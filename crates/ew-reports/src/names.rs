// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The devices a list names within a text (doc 09 §3.6): a wire's end, the ends of a cable, a sensor's way.
//!
//! A row is made once for its page and its CSV, and only the page knows the location its heading prints. [`Names`] writes
//! each device of a cell's text as an open place, and the cell ([`Cell::Named`]) keeps which device stands there; the
//! place is filled where the cell is printed ([`ew_derive::list_tag`]).

use std::cell::RefCell;

use ew_derive::{CpRef, Naming, Q, ResolvedStructure};
use ew_ids::Id;
use ew_l10n::Text;
use ew_mltext::{LangTag, MlText};
use ew_schema::Device;

use crate::rowset::Cell;
use crate::words::{in_languages_measured, in_languages_sized};

/// The place of a text's first device; the next ones follow it. A private-use character, which no text of a project
/// has a meaning for.
const FIRST: u32 = 0xF_0000;

/// A text with open places for the devices it names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Named {
    text: MlText,
    /// The device, a terminal's at a level, of each place.
    devices: Vec<(Id<Device>, Option<u8>)>,
}

impl Named {
    /// The text in `lang` with each device as a list names it under `heading` ([`ew_derive::list_tag`]).
    pub(crate) fn print(&self, q: &Q, lang: Option<&LangTag>, heading: &ResolvedStructure) -> String {
        self.filled(q, ew_derive::text_in(&self.text, lang), heading)
    }

    /// The text with the devices of the project `q` named under `heading`, for a list that holds rows of two states of
    /// the project under one heading (the rework list), of which the other would not know them.
    pub(crate) fn closed(&self, q: &Q, heading: &ResolvedStructure) -> Cell {
        let filled = |text: &str| self.filled(q, text, heading);
        Cell::Text(match self.text.as_neutral() {
            Some(text) => MlText::neutral(&filled(text)),
            None => MlText::from_langs(
                (self.text.languages()).filter_map(|l| Some((l.clone(), filled(self.text.get(l)?)))),
            ),
        })
    }

    fn filled(&self, q: &Q, text: &str, heading: &ResolvedStructure) -> String {
        let mut out = String::new();
        for c in text.chars() {
            let place = u32::from(c)
                .checked_sub(FIRST)
                .and_then(|i| usize::try_from(i).ok());
            match place.and_then(|i| self.devices.get(i)) {
                Some((device, level)) => out += &ew_derive::list_tag(q, *device, *level, heading),
                None => out.push(c),
            }
        }
        out
    }
}

/// The writer of one cell's text, which names devices.
pub(crate) struct Names<'q> {
    q: &'q Q,
    devices: RefCell<Vec<(Id<Device>, Option<u8>)>>,
}

impl<'q> Names<'q> {
    /// The cell of the program's words that `text` makes with the names it is given.
    pub(crate) fn words(q: &'q Q, text: impl FnOnce(&Naming) -> Text) -> Cell {
        let names = Names::new(q);
        let text = in_languages_sized(q, &text(&|device, level| names.name(device, level)));
        names.cell(text)
    }

    /// [`Names::words`] that hold measured values too ([`in_languages_measured`]).
    pub(crate) fn measured(q: &'q Q, text: impl FnOnce(&Naming) -> Text) -> Cell {
        let names = Names::new(q);
        let text = in_languages_measured(q, &text(&|device, level| names.name(device, level)));
        names.cell(text)
    }

    pub(crate) fn new(q: &'q Q) -> Names<'q> {
        Names {
            q,
            devices: RefCell::default(),
        }
    }

    /// The place of `device`, a terminal's at `level`, the same each time (an [`ew_derive::Naming`]); empty for a device
    /// without a tag.
    pub(crate) fn name(&self, device: Id<Device>, level: Option<u8>) -> String {
        if ew_derive::level_short_tag(self.q, device, level).is_empty() {
            return String::new();
        }
        let mut devices = self.devices.borrow_mut();
        let known = devices.iter().position(|d| *d == (device, level));
        let at = known.unwrap_or_else(|| {
            devices.push((device, level));
            devices.len() - 1
        });
        (u32::try_from(at).ok().and_then(|i| char::from_u32(FIRST + i)))
            .map_or_else(String::new, String::from)
    }

    /// The place of a device or a strip.
    pub(crate) fn device(&self, device: Id<Device>) -> String {
        self.name(device, None)
    }

    /// A connection point as [`ew_derive::cp_label`] writes it.
    pub(crate) fn cp(&self, cp: CpRef) -> String {
        ew_derive::cp_label_with(self.q, cp, &|d, level| self.name(d, level))
    }

    /// The cell of `text`, which these names were written into; empty for an empty text.
    pub(crate) fn cell(self, text: MlText) -> Cell {
        let devices = self.devices.into_inner();
        if text.is_empty() {
            Cell::Empty
        } else if devices.is_empty() {
            Cell::Text(text)
        } else {
            Cell::Named(Named { text, devices })
        }
    }

    /// [`Names::cell`] of a text that is the same in every language.
    pub(crate) fn neutral(self, text: &str) -> Cell {
        self.cell(MlText::neutral(text))
    }
}
