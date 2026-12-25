// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What it is… of an element imported from another drawing program (doc 14 §4.18): what the form shows of it, the
//! functions it may be, their pins, and the one command that says it (`symbol.set_function`).

use ew_commands::commands::{JoinClass, SetSymbolFunction};
use ew_ids::{Id, Uuid};
use ew_schema::{Discipline, FnDef, LibDocument, starter};

use crate::part_pieces::{PieceKind, symbol_kinds_ref};
use crate::{AnyCommand, Session};

/// The function of an element nobody has said anything of: a box with its points.
pub use ew_schema::starter::FN_BLACKBOX as BOX;

/// An imported element, as What it is… shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ImportedElement {
    /// Its function definition, one for every element drawn with its symbol.
    pub definition: Uuid,
    /// The starter function it is, by its key; the box ([`starter::FN_BLACKBOX`]) where nobody has said it.
    pub function: &'static str,
    /// The name of each of its points, in order.
    pub points: Vec<String>,
    /// How many elements of the project are drawn with its symbol.
    pub drawn: usize,
}

/// Whether an element may be a function of definition `def`, or is one: a function of a device, not a terminal, an
/// interruption point or a graphic.
fn of_a_device(def: &FnDef) -> bool {
    JoinClass::of(def) != JoinClass::None
}

/// The pins of function `def` an element's points may be: its electrical ones, each its index and its name.
fn pins(def: &FnDef) -> Vec<(u16, String)> {
    (def.cps.iter())
        .filter(|c| matches!(c.discipline, Discipline::Electrical))
        .map(|c| (c.idx, c.designation.as_str().to_owned()))
        .collect()
}

/// What an imported element may be: the kinds of the symbol editor's What it is ([`symbol_kinds_ref`]) that are a
/// function of a device and have an electrical pin.
pub fn element_kinds() -> impl Iterator<Item = &'static PieceKind> {
    symbol_kinds_ref().iter().filter(|k| {
        crate::output::starter_function(k.key).is_some_and(|d| of_a_device(&d) && !pins(&d).is_empty())
    })
}

/// The pins of starter function `key` a point may be, each its index and its name; none for the box.
pub fn element_pins(key: &str) -> Vec<(u16, String)> {
    crate::output::starter_function(key).map_or_else(Vec::new, |d| pins(&d))
}

impl Session {
    /// The imported element that `records` are drawn as, with a function drawn so: each a symbol on a page, a function or
    /// a device, which is asked for its main function. `None` where one of them is no imported element
    /// ([`Self::imported_element`]) or they are different ones.
    pub fn imported_element_of(&self, records: &[Uuid]) -> Option<(Uuid, ImportedElement)> {
        let q = self.query();
        let function = |record: &Uuid| {
            if let Some(rep) = q.reps().get(Id::from_uuid(*record)) {
                return rep.functions.first().copied();
            }
            if q.functions().get(Id::from_uuid(*record)).is_some() {
                return Some(Id::from_uuid(*record));
            }
            (q.idx().functions_of_device(Id::from_uuid(*record))).find(|f| {
                q.functions()
                    .get(*f)
                    .is_some_and(|f| f.role == ew_schema::FnRole::Main)
            })
        };
        let mut found = None;
        for record in records {
            let f = function(record)?.as_uuid();
            let element = self.imported_element(f)?;
            match &found {
                None => found = Some((f, element)),
                Some((_, first)) if *first == element => {}
                Some(_) => return None,
            }
        }
        found
    }

    /// The imported element function `function` is drawn as; `None` for a function of the program's own, and for an
    /// imported terminal, which stands on a strip.
    pub fn imported_element(&self, function: Uuid) -> Option<ImportedElement> {
        let q = self.query();
        let id = q.functions().get(Id::from_uuid(function))?.def;
        let copy = q.fndefs().get(id)?;
        let def = &copy.item;
        let own = copy.library_id.as_uuid() == q.project().id.as_uuid();
        if !own || !starter::imported(def) || !of_a_device(def) {
            return None;
        }
        let is = |k: &&PieceKind| {
            crate::output::starter_function(k.key).is_some_and(|d| d.category == def.category)
        };
        let drawn = (q.reps().iter())
            .filter(|(_, r)| (r.functions.iter()).any(|f| q.functions().get(*f).is_some_and(|f| f.def == id)))
            .count();
        Some(ImportedElement {
            definition: id.as_uuid(),
            function: element_kinds().find(is).map_or(starter::FN_BLACKBOX, |k| k.key),
            points: (def.cps.iter())
                .map(|c| c.designation.as_str().to_owned())
                .collect(),
            drawn,
        })
    }

    /// The pin of `key` each point of `element` is proposed as, by the names, else in order ([`starter::pins_of`]).
    pub fn proposed_element_pins(&self, element: &ImportedElement, key: &str) -> Vec<Option<u16>> {
        let pins = element_pins(key);
        let contact =
            crate::output::starter_function(key).is_some_and(|d| JoinClass::of(&d) == JoinClass::Contact);
        let points: Vec<&str> = element.points.iter().map(String::as_str).collect();
        let names: Vec<&str> = pins.iter().map(|(_, n)| n.as_str()).collect();
        (starter::pins_of(&points, &names, &[], contact).into_iter())
            .map(|k| k.and_then(|k| pins.get(k)).map(|(idx, _)| *idx))
            .collect()
    }

    /// The command that says element definition `definition` is the starter function `key`, each point the pin `pins`
    /// names; `None` for a key the starter has not.
    pub fn set_element_function(
        &self,
        definition: Uuid,
        key: &str,
        pins: Vec<Option<u16>>,
    ) -> Option<AnyCommand> {
        let doc = LibDocument::from_json(ew_library::starter::item(key)?.json).ok()?;
        AnyCommand::of(&SetSymbolFunction {
            definition: Id::from_uuid(definition),
            function: serde_json::to_value(&doc).ok()?,
            pins,
        })
        .ok()
    }
}
