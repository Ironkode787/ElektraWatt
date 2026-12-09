// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The library copies a command carries with it, made of their arguments alone: what plc's station view and fluid's
//! valve commands both embed with a valve, and the join of two lists of copies that schematic's placements use too.

use ew_api::output::Uuid;
use serde_json::Value;

/// The copies a valve of part `part` about to take a position of module `module` needs: the library part's
/// closure ([`ew_api::Session::module_part_copies`]) and the symbols that draw it, and the terminal's supply, in its cell
/// ([`ew_api::Session::cell_copies`]).
pub(in crate::shell) fn valve_copies(session: &ew_api::Session, module: Uuid, part: Uuid) -> Vec<Value> {
    let mut copies = session.module_part_copies(part);
    extend_copies(&mut copies, session.cell_copies(Some(module), &[part], None));
    copies
}

/// `copies` with the documents of `more` it does not hold yet (by ID): a command refuses a document named twice.
pub(crate) fn extend_copies(copies: &mut Vec<Value>, more: Vec<Value>) {
    for c in more {
        if !copies.iter().any(|x| x["id"] == c["id"]) {
            copies.push(c);
        }
    }
}
