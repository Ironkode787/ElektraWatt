// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The library copies a command carries with it, made of their arguments alone: what plc's station view and fluid's
//! valve commands both embed with a valve, the symbols that Draw its valves in a terminal takes (fluid's command and
//! the message panel's quick fix both), the fluid interruption points a terminal's parts keep a tube with, and the
//! join of two lists of copies that schematic's placements use too.

use ew_api::commands::{DrawValves, KeepAsIps};
use ew_api::output::{Id, Uuid};
use serde_json::Value;

/// The copies a valve of part `part` about to take a position of module `module` needs: the library part's
/// closure ([`ew_api::Session::module_part_copies`]) and the symbols that draw it, and the terminal's supply, in its cell
/// ([`ew_api::Session::cell_copies`]).
pub(in crate::shell) fn valve_copies(session: &ew_api::Session, module: Uuid, part: Uuid) -> Vec<Value> {
    let mut copies = session.module_part_copies(part);
    extend_copies(&mut copies, session.cell_copies(Some(module), &[part], None));
    copies
}

/// The `valve_terminal.draw_valves` for `terminal`, with the symbols it draws with: its menu's
/// Draw its valves in the terminal and EW-CORE-047's fix run it.
pub(in crate::shell) fn draw_valves_params(session: &ew_api::Session, terminal: Uuid) -> DrawValves {
    DrawValves {
        terminal: Id::from_uuid(terminal),
        copies: session.cell_copies(Some(terminal), &[], None),
    }
}

/// What `valve_terminal.draw_parts` keeps a valve's tube to what stays behind with, as a pair of interruption points
/// (its `keep`): the fluid forms (`ew.iso.ip`, and `ew.iso.ip-target` where the catalogue holds it, else the source
/// form again) in the edition page `folio` draws, with the documents that embed them; `None` where its catalogue lacks
/// the source form. The station view's part entries and EW-FL-021's Continue the drawing run it.
pub(in crate::shell) fn fluid_keep(session: &ew_api::Session, folio: &str) -> Option<KeepAsIps> {
    let cat = session.place_catalogue(folio)?;
    let form = |base: &str| {
        let row = cat
            .symbols
            .iter()
            .find(|s| s.key.split('@').next() == Some(base))?;
        let copy = row.copy.or_else(|| session.starter_symbol_copy(&row.key))?;
        let copies = session.symbol_embed(&row.key).ok().flatten().map(|e| e.copies);
        Some((copy, copies.unwrap_or_default()))
    };
    let (source, mut copies) = form("ew.iso.ip")?;
    let target = match form("ew.iso.ip-target") {
        Some((target, more)) => {
            extend_copies(&mut copies, more);
            target
        }
        None => source,
    };
    Some(KeepAsIps {
        source: Id::from_uuid(source),
        target: Id::from_uuid(target),
        copies,
        alone: false,
    })
}

/// `copies` with the documents of `more` it does not hold yet (by ID): a command refuses a document named twice.
pub(crate) fn extend_copies(copies: &mut Vec<Value>, more: Vec<Value>) {
    for c in more {
        if !copies.iter().any(|x| x["id"] == c["id"]) {
            copies.push(c);
        }
    }
}
