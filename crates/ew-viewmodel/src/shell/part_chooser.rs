// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The part selection dialog's state (doc 07 §5.11): what `PartsDialog::PartChoose` holds and what Parts, opened from the
//! dialog, returns to ([`Origin::Chooser`](super::parts_place_state::Origin::Chooser)). What the dialog does, its actions,
//! is parts'.

use crate::key;
use crate::strings;
use ew_api::output::Uuid;
use ew_api::part_replace::AddedKey;
use ew_api::{AssignMode, Fit, PartOffer, PartOfferQuery, PartPick, PartTarget};

/// The result list shows this many rows at a time.
pub const PART_ROWS: usize = 50;

/// The part selection dialog's state.
#[derive(Clone, PartialEq, Debug)]
pub struct PartChooser {
    /// What the choice is for.
    pub target: PartTarget,
    /// The target in the title's words (`F55`, `the bridge -X1031 BR1`).
    pub target_text: String,
    /// The tag the fit badge names (`F55`); `None` for a strip cell.
    pub tag: Option<String>,
    /// The query; its favourites and recent parts are read from the settings at each search.
    pub query: PartOfferQuery,
    /// The offers of the query.
    pub offers: Vec<PartOffer>,
    /// Why each offer does not fit, worded where it is shown ([`Self::misfit`]), in the offers' order; `None` where it fits.
    pub misfits: Vec<Option<ew_api::Text>>,
    /// The active row (0-based); `None` until the person chooses one (Enter took a first row the person had
    /// not chosen).
    pub cursor: Option<usize>,
    /// Whether Type not known yet…'s field opens with the dialog (the command search's Type not known yet…).
    pub naming: bool,
    /// Whether a device placed on a rail is taken off it rather than making room (`part.assign`'s `on_rail`, doc 12
    /// §3.5), as the right side offers where the part does not fit its place.
    pub unplace: bool,
    /// The Take off boxes the person set of the devices' added parts, by their row's key (`true` taken off); one he
    /// has not set stands as it starts (`ew_api::part_replace::AddedRow`).
    pub take_off: std::collections::BTreeMap<AddedKey, bool>,
    /// The part replaced in the whole project (Replace in this project…), by its number.
    pub replacing: Option<String>,
    /// Whether the devices' part replaced is a part, not a placeholder (Type not known yet): the title says "Another".
    pub another: bool,
    /// How many offers can stand there (doc 07 §5.11): the first ones of `offers`, the part in use first; with
    /// [`PartOfferQuery::fits_only`] the list shows these alone, and says how many cannot.
    pub standing: usize,
    /// The copy the devices use now, its row first ("in use now"), greyed where it changes nothing
    /// ([`Self::already_has`]); `None` where no part is replaced.
    pub in_use: Option<Uuid>,
    /// Whether that part chosen again changes something: a cabinet that stands apart from its part (doc 12 §2.8,
    /// `ew_api::Session::cabinet_apart`), which Change its cabinet… gives that part's sizes. Read anew after every
    /// action.
    pub in_use_changes: bool,
    /// The line under each offer that lacks a value the part in use gives ([`ew_api::Session::offer_note`]), in the
    /// offers' order, worded where it is shown ([`Self::note`]).
    pub notes: Vec<Option<ew_api::Text>>,
}

impl PartChooser {
    /// The title: "A part for -102F1", "Another part for -102F1" where a part is replaced, "Replace EW-GEN-MCB-1 in this
    /// project", or "Add a part to -102F1" where a part is added (Add part…, doc 07 §5.11).
    pub fn title(&self) -> String {
        if let Some(number) = &self.replacing {
            return strings::format(key!("dialog-part-choose-title-project"), &[number]);
        }
        if self.adds() {
            return strings::format(key!("dialog-part-add-title"), &[&self.target_text]);
        }
        let key = if self.another {
            key!("dialog-part-choose-title-another")
        } else {
            key!("dialog-part-choose-title")
        };
        strings::format(key, &[&self.target_text])
    }

    /// How many rows the list shows: those that can stand there, else every offer.
    pub fn shown(&self) -> usize {
        if self.query.fits_only {
            self.standing
        } else {
            self.offers.len()
        }
    }

    /// Why offer `i` (0-based) cannot stand there, as a sentence ("It cannot stand there. …"); `None` for one that can,
    /// and for a row that is none. The one wording of a greyed offer: the right side of the dialog says it, and Choose
    /// (Replace, Add) is greyed with it.
    pub fn cannot_stand(&self, i: usize) -> Option<String> {
        let offer = self.offers.get(i)?;
        let why = self.misfit(i)?;
        (!offer.stands).then(|| strings::format(key!("part-replace-cannot"), &[&why]))
    }

    /// "-UC1 already has EW-GEN-ENC-1": offer `i` is the part the devices have now, which changes nothing (doc 07
    /// §5.11), so that the lead says so and Replace waits for another row; `None` for any other row, and where that part
    /// chosen again changes something ([`Self::in_use_changes`]).
    pub fn already_has(&self, i: usize) -> Option<String> {
        let offer = (self.offers.get(i)).filter(|o| self.is_in_use(o) && !self.in_use_changes)?;
        Some(match &self.target {
            PartTarget::Devices { devices, .. } if devices.len() > 1 => strings::format(
                key!("part-replace-have"),
                &[&devices.len().to_string(), &offer.part_number],
            ),
            _ => strings::format(key!("part-replace-has"), &[&self.target_text, &offer.part_number]),
        })
    }

    /// Why Choose (Replace, Add) is greyed on offer `i`: the part in use now ([`Self::already_has`]), else why it cannot
    /// stand there ([`Self::cannot_stand`]).
    pub fn greyed(&self, i: usize) -> Option<String> {
        self.already_has(i).or_else(|| self.cannot_stand(i))
    }

    /// Whether the dialog adds a part to its devices (Add part…: `part.assign` mode `append`), not one of their own.
    pub fn adds(&self) -> bool {
        matches!(
            self.target,
            PartTarget::Devices {
                mode: AssignMode::Append,
                ..
            }
        )
    }

    /// Whether `o` is the part in use now.
    pub fn is_in_use(&self, o: &PartOffer) -> bool {
        matches!(o.pick, PartPick::Held(copy) if Some(copy) == self.in_use)
    }

    /// Why offer `i` does not fit, in the window's language; `None` where it fits.
    pub fn misfit(&self, i: usize) -> Option<String> {
        self.misfits.get(i)?.as_ref().map(crate::shell::text_words)
    }

    /// The line under offer `i` that names a value the part in use gives, in the window's language.
    pub fn note(&self, i: usize) -> Option<String> {
        self.notes.get(i)?.as_ref().map(crate::shell::text_words)
    }

    /// The kind filter's word: `all`, or the kinds joined by `|`.
    pub fn kind_word(&self) -> String {
        if self.query.kinds.is_empty() {
            "all".to_owned()
        } else {
            self.query.kinds.join("|")
        }
    }

    /// The category filter's word: `all`, or the levels joined by `/`.
    pub fn category_word(&self) -> String {
        if self.query.category.is_empty() {
            "all".to_owned()
        } else {
            self.query.category.join("/")
        }
    }

    /// The fit badge of an offer (`Fits F55's function`, `Same category`); none for `other`.
    pub fn badge(&self, o: &PartOffer) -> Option<String> {
        let fit = match o.fit {
            Fit::SameFnDef => Some(strings::format(
                key!("badge-fits-function"),
                &[self.tag.as_deref().unwrap_or_default()],
            )),
            Fit::SameCategory => Some(strings::text(key!("badge-same-category")).to_owned()),
            Fit::Other => None,
        };
        // A fitting part whose wired clamps have no size given says so (doc 07 §4.3).
        let no_size = o
            .clamps_unsized
            .then(|| strings::text(key!("badge-clamps-unsized")).to_owned());
        match (fit, no_size) {
            (Some(a), Some(b)) => Some(format!("{a} \u{b7} {b}")),
            (a, b) => a.or(b),
        }
    }

    /// The source badge of an offer: "In this project", else the library's name.
    pub fn source(o: &PartOffer) -> String {
        if o.held {
            strings::text(key!("part-choose-view-project")).to_owned()
        } else {
            o.library
                .as_ref()
                .map_or_else(String::new, |l| crate::strings::render(&l.1))
        }
    }
}
