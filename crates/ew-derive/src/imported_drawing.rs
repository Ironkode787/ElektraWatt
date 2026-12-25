// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers an imported element is drawn with, beside what the lists print (doc 07 §3.3.1): its drawing stays as the
//! other program had it, so once its device has a part, 11 can stand where the part prints 9. What follows of a part
//! and the check read it here.

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_l10n::TextArg;
use ew_schema::{
    Device, FnDef, Function, LibCopy, PageItemKind, Primitive, Representation, SymbolDef, starter,
};

use crate::Q;
use crate::cps::FunctionCps;

/// A point of an imported element that its part prints under another name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DrawnNumber {
    /// The point's name in the file.
    pub drawn: String,
    /// The part's pin, as the lists print it.
    pub printed: String,
    /// Whether the drawing shows that name.
    pub shown: bool,
}

/// Whether representation `r` is drawn with an element an import brought, which prints no pin of the program's.
pub fn keeps_imported_drawing(q: &Q, r: &Representation) -> bool {
    imported_symbol(q, r).is_some()
}

fn imported_symbol(q: &Q, r: &Representation) -> Option<std::sync::Arc<LibCopy<SymbolDef>>> {
    let symbol = q.symbols().get(r.symbol)?;
    let came = |s: &String| s.starts_with(starter::IMPORTED_SOURCE);
    symbol.item.meta.sources.iter().any(came).then(|| symbol.clone())
}

/// The points of the imported elements of `device` that a part prints under another name than the file's, each once, by
/// function and point. Neither a point the file does not name is one, nor one whose name a person typed.
pub fn imported_numbers(q: &Q, device: Id<Device>) -> Vec<DrawnNumber> {
    let mut functions: Vec<Id<Function>> = q.idx().functions_of_device(device).collect();
    functions.sort();
    let mut seen: BTreeSet<(Id<Function>, u16)> = BTreeSet::new();
    let mut out = Vec::new();
    for f in functions {
        let Some(func) = q.functions().get(f) else {
            continue;
        };
        let printed = q.get::<FunctionCps>(f);
        for r in q.idx().reps_of_function(f) {
            let Some(rep) = q.reps().get(r) else { continue };
            let Some(symbol) = imported_symbol(q, rep) else {
                continue;
            };
            let names = &symbol.item.fndef;
            let names: Id<FnDef> = ew_ids::v5::lib_copy_id(names.library.as_uuid(), names.item.as_uuid());
            let Some(names) = q.fndefs().get(names) else {
                continue;
            };
            for cp in symbol.item.cps.iter() {
                let (of, idx) = (rep.pin_map.iter().find(|p| p.symbol_cp == cp.idx))
                    .map_or((rep.functions.first().copied(), cp.fn_cp), |p| {
                        (Some(p.function), p.idx)
                    });
                let own = names.item.cps.iter().find(|c| c.idx == cp.fn_cp);
                let Some(drawn) = own
                    .filter(|c| !starter::unnamed(c))
                    .map(|c| c.designation.to_string())
                else {
                    continue;
                };
                // A pin of its part, not one a person named.
                let typed = (func.cp_overrides.iter())
                    .any(|o| o.idx == idx && o.designation.is_some() && !o.by_program);
                let Some(pin) = (printed.iter()).find(|c| c.idx == idx && c.pin.is_some() && !typed) else {
                    continue;
                };
                if of == Some(f) && !pin.designation.eq_ignore_ascii_case(&drawn) && seen.insert((f, idx)) {
                    out.push(DrawnNumber {
                        shown: shows(q, rep, &symbol.item, &drawn),
                        printed: pin.designation.clone(),
                        drawn,
                    });
                }
            }
        }
    }
    out
}

/// Whether the drawing of `rep` has the text `name`: in its symbol, or among the texts that belong to it.
fn shows(q: &Q, rep: &Representation, symbol: &SymbolDef, name: &str) -> bool {
    let is = |t: &ew_mltext::MlText| t.neutral_or_first().is_some_and(|t| t.trim() == name);
    let items = q.page_items();
    symbol
        .graphics
        .iter()
        .any(|p| matches!(p, Primitive::Text(t) if is(&t.text)))
        || (q.idx().page_items_by_page(rep.page))
            .filter_map(|i| items.get(i))
            .any(|i| matches!(&i.kind, PageItemKind::FreeText(t) if t.of == Some(rep.id) && is(&t.text)))
}

/// `names` as a sentence lists them ("9, 1 and 5"), in the reader's language.
pub fn names_and<'a>(names: impl IntoIterator<Item = &'a str>) -> TextArg {
    TextArg::List(ew_l10n::List::new(
        names.into_iter().map(TextArg::from).collect(),
        text!("part-fields-between"),
        text!("part-fields-and"),
    ))
}
