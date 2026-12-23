// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each text slot of a drawn symbol says ([`slot_words`]), before a page asks whether it prints there
//! ([`crate::slot_prints`]).

use std::ops::Range;

use ew_ids::Id;
use ew_schema::{
    Device, FunctionKind, LabelMode, Page, Part, RepType, Representation, SlotFallback, SlotKind, SymbolDef,
    TagPrint, starter,
};

use crate::{
    DisplayedTag, FieldText, FunctionCps, PlcAddressText, Q, RepAnchorCell, XrefTextOf, main_part,
    manufacturer_name, printed_text, text_in,
};

/// The words of text slot `i` of `def`, the symbol `rep` is drawn with on `page`; `None` where it has none. The page
/// view, what measures a page's texts and the rows of symbols read them here alone. Whether the slot is shown is not
/// asked.
pub fn slot_words(
    q: &Q,
    page: Id<Page>,
    rep: &Representation,
    def: &SymbolDef,
    i: usize,
) -> Option<FieldText> {
    let slot = def.text_slots.get(i)?;
    let &function = rep.functions.first()?;
    let f = q.functions().get(function);
    let device = f.and_then(|f| f.device);
    let dev = device.and_then(|d| q.devices().get(d));
    let label = || {
        dev.filter(|_| rep.rep_type != RepType::StripSegment)
            .and_then(|d| terminal_label(q, d, rep))
    };
    let mut value = false;
    let text = match &slot.kind {
        SlotKind::Tag => match (f, device, label()) {
            (Some(f), _, _) if matches!(f.kind, FunctionKind::Ip(_)) => None,
            // Doc 08 §6.1, §6.7: a terminal's own representation prints its label, never the full tag.
            (_, Some(_), Some((label, _))) => Some(label),
            // `tag_print` PerPage prints a strip's tag at its first segment on each page only.
            (_, Some(d), _) if !prints_segment_tag(q, d, rep) => None,
            (_, Some(d), _) => Some((*q.get::<DisplayedTag>((d, page))).clone()),
            _ => None,
        },
        SlotKind::CpDesignation(idx) => {
            let (fun, fidx) = match rep.pin_map.iter().find(|p| p.symbol_cp == *idx) {
                Some(p) => (p.function, p.idx),
                None => (
                    function,
                    def.cps.iter().find(|c| c.idx == *idx).map_or(*idx, |c| c.fn_cp),
                ),
            };
            q.get::<FunctionCps>(fun)
                .iter()
                .find(|c| c.idx == fidx)
                .map(|c| c.designation.clone())
        }
        // Interruption points have `function_text` and `xref` slots, no `tag`; the former prints the pairing name.
        SlotKind::FunctionText => match f.map(|f| &f.kind) {
            Some(FunctionKind::Ip(ip)) => Some(ip.name.as_str().to_owned()),
            // The box of an interface with several sockets names it in its middle (doc 10 §2.7); a box of one socket
            // names it at the socket.
            _ if rep.box_.as_ref().is_some_and(|b| b.cps.len() > 1)
                && port_box_label(q, rep, def).is_some() =>
            {
                port_box_label(q, rep, def)
            }
            // A terminal labelled by its function text prints it once, in its tag slot.
            _ if label().is_some_and(|(_, by_text)| by_text) => None,
            // A slot with the fallback `process_tag` prints, when the function text is empty, the process tag of the
            // valve's tracked target, else the valve's own. A mounted cylinder sensor without a text of its own prints
            // the automatic one ("Clamp 1 retracted").
            _ => {
                let own = match (dev.map(|d| text_in(&d.function_text, None).to_owned()), device) {
                    (Some(t), Some(d)) if t.is_empty() => {
                        Some(printed_text(q, &crate::auto_function_text(q, d)).to_owned())
                    }
                    (own, _) => own,
                };
                let text = match (&own, &slot.fallback) {
                    (Some(t), Some(SlotFallback::ProcessTag)) if t.is_empty() => {
                        device.and_then(|d| crate::tracked_process_tag(q, d)).or(own)
                    }
                    _ => own,
                };
                // A fluid device's value under it (doc 11 §8.4 rule 3).
                match (text, device) {
                    (Some(t), Some(d)) => {
                        let field = crate::text_with_value(q, rep, def, d, &t);
                        value = field.value;
                        Some(field.text)
                    }
                    (t, _) => t,
                }
            }
        },
        SlotKind::ProcessTag => dev.and_then(|d| d.process_tag.as_ref().map(|t| t.as_str().to_owned())),
        SlotKind::TechData => device.map(|d| printed_text(q, &crate::tech_data_with_value(q, d)).to_owned()),
        // Beside an `order_code` slot the manufacturer is the configured part's of that order code (the DP port of
        // folio 3), else the main part's.
        SlotKind::Manufacturer => device
            .and_then(|d| {
                def.text_slots
                    .iter()
                    .any(|s| matches!(s.kind, SlotKind::OrderCode))
                    .then(|| crate::order_code_part(q, d))
                    .flatten()
                    .or_else(|| main_part(q, d))
            })
            // The starter library's "Generic" names no maker, so the slot prints nothing for it (the chooser and the
            // tables keep the word; `manufacturer_name` is unchanged).
            .filter(|p| p.item.manufacturer.item.as_uuid() != starter::GENERIC_MANUFACTURER)
            .map(|p| manufacturer_name(q, &p.item.manufacturer)),
        // A bus symbol's part is its maker and its number in one text (doc 10 §2.7), the starter's "Generic" left out.
        SlotKind::PartNumber if crate::is_bus_symbol(def) => device
            .and_then(|d| main_part(q, d))
            .map(|p| bus_part_words(q, &p.item)),
        // A part of a valve terminal drawn over several pages prints its positions under its part number, in the
        // language the pages print (doc 11 §3.2, *A terminal over several pages*, rule 3); the box drawn as the
        // positions that holds the supply names the terminal's modules without positions there (§8.4 rule 15).
        SlotKind::PartNumber => device
            .and_then(|d| main_part(q, d).map(|p| (d, p)))
            .map(|(d, p)| {
                let mut lines = vec![p.item.part_number.as_str().to_owned()];
                let held = part_held(q, rep);
                if let Some(held) = &held {
                    let words = crate::text::in_languages(&crate::part_positions(held));
                    lines.push(printed_text(q, &words).to_owned());
                }
                let as_positions = rep.box_.as_ref().is_some_and(|b| b.slots.is_some());
                if as_positions && held.is_none_or(|h| h.start == 0) {
                    lines.extend(crate::module_lines(q, d));
                }
                lines.join("\n")
            }),
        SlotKind::OrderCode => device.map(|d| crate::order_code_text(q, d)),
        SlotKind::TypeDesignation => device
            .and_then(|d| main_part(q, d))
            .and_then(|p| p.item.type_designation.as_ref().map(|t| t.as_str().to_owned())),
        SlotKind::Xref => Some(q.get::<XrefTextOf>(rep.id).text.clone()),
        // A bus symbol's compartment prints its interface's address (doc 10 §2.7).
        SlotKind::BusAddress if slot.interface.is_some() => rep
            .functions
            .iter()
            .filter_map(|f| q.functions().get(*f)?.bus_port.as_ref())
            .find(|p| Some(&p.interface) == slot.interface.as_ref() && p.port_label == slot.port_label)
            .and_then(crate::compartment_address),
        // The drawn function's bus port, its station address and its termination (FR-BUS-004).
        SlotKind::BusAddress => f
            .and_then(|f| f.bus_port.as_ref())
            .and_then(crate::bus_address_text)
            .map(|t| printed_text(q, &crate::text::in_languages(&t)).to_owned()),
        SlotKind::BusTermination => f
            .filter(|f| f.bus_port.is_some())
            .and_then(|_| crate::bus_termination_text(crate::port_termination(q, function).as_ref())),
        // The first drawn function's derived PLC address text; a slot at one solenoid of a valve, that solenoid's
        // address alone.
        SlotKind::PlcAddress => rep.functions.iter().find_map(|f| {
            let texts = q.get::<PlcAddressText>(*f);
            match &slot.solenoid {
                None => texts.text.clone(),
                Some(s) => texts
                    .solenoids
                    .iter()
                    .find(|(d, _)| d == s.as_str())
                    .map(|(_, t)| t.clone()),
            }
        }),
        _ => None,
    };
    text.filter(|t| !t.is_empty())
        .map(|text| FieldText { text, value })
}

/// The interface a box of a port function draws, in words ("X1", "X1 P1R"; doc 10 §2.7): a black box (a symbol
/// without CPs on a representation with a box) whose first function carries a bus port; `None` otherwise.
pub fn port_box_label(q: &Q, rep: &Representation, def: &SymbolDef) -> Option<String> {
    if !def.cps.is_empty() || rep.box_.is_none() {
        return None;
    }
    let port = q.functions().get(*rep.functions.first()?)?.bus_port.as_ref()?;
    Some(crate::interface_words(&port.interface, port.port_label.as_ref()))
}

/// The cells box `rep` holds where it is a part of a valve terminal drawn in parts ([`crate::terminal_parts`]); `None`
/// for any other representation and a terminal not drawn in parts.
fn part_held(q: &Q, rep: &Representation) -> Option<Range<usize>> {
    rep.box_.as_ref()?.slots.as_ref()?.first_position?;
    let terminal = q.functions().get(*rep.functions.first()?)?.device?;
    crate::terminal_parts(q, terminal)
        .into_iter()
        .find(|p| p.rep == rep.id)
        .map(|p| p.cells)
        .filter(|cells| !cells.is_empty())
}

/// A bus symbol's part as its header prints it (doc 10 §2.7): its maker and its number in one text, the starter's
/// "Generic" left out.
pub fn bus_part_words(q: &Q, part: &Part) -> String {
    let number = part.part_number.as_str();
    let maker = (part.manufacturer.item.as_uuid() != starter::GENERIC_MANUFACTURER)
        .then(|| manufacturer_name(q, &part.manufacturer))
        .filter(|m| !m.is_empty());
    match maker {
        Some(m) => format!("{m} {number}"),
        None => number.to_owned(),
    }
}

/// The label a terminal's own representation `rep` prints in its tag slot (doc 08 §6.1, FR-TRM-021):
/// its function text when its strip's `label_mode` is FunctionText and the text is not empty (then `true`: the
/// function-text slot stays empty), else the designation of the level the representation draws (doc 08 §6.3: the
/// symbol of a block's second level prints that level's number); `None` for a device that is not a terminal.
fn terminal_label(q: &Q, dev: &Device, rep: &Representation) -> Option<(String, bool)> {
    let t = dev.aspects.terminal.as_ref()?;
    let by_text = q
        .devices()
        .get(t.strip)
        .and_then(|s| s.aspects.strip.as_ref())
        .is_some_and(|s| s.label_mode == LabelMode::FunctionText);
    let text = text_in(&dev.function_text, None);
    Some(if by_text && !text.is_empty() {
        (text.to_owned(), true)
    } else {
        let level = crate::rep_level(q, rep);
        (t.level_designation(level).as_str().to_owned(), false)
    })
}

/// The (row, column) cell of a representation's anchor, the frame order of doc 08 §6.7; a representation outside
/// the frame grid sorts last.
fn cell_key(q: &Q, rep: Id<Representation>) -> (u32, u32) {
    q.get::<RepAnchorCell>(rep)
        .as_ref()
        .as_ref()
        .map_or((u32::MAX, u32::MAX), |c| (c.row, c.column))
}

/// Whether strip segment `rep` of device `device` prints the strip's tag (doc 08 §6.7): every segment
/// with `tag_print` PerSegment; with PerPage only the strip's first segment on its page in (row, column, ID)
/// order. A representation that is not a strip segment prints its tag.
fn prints_segment_tag(q: &Q, device: Id<Device>, rep: &Representation) -> bool {
    if rep.rep_type != RepType::StripSegment {
        return true;
    }
    let per_page = q
        .devices()
        .get(device)
        .and_then(|d| d.aspects.strip.as_ref())
        .is_some_and(|s| s.tag_print == TagPrint::PerPage);
    if !per_page {
        return true;
    }
    let reps = q.reps();
    let first = q
        .idx()
        .functions_of_device(device)
        .collect::<Vec<_>>()
        .into_iter()
        .flat_map(|f| q.idx().reps_of_function(f).collect::<Vec<_>>())
        .filter(|r| {
            reps.get(*r)
                .is_some_and(|r| r.rep_type == RepType::StripSegment && r.page == rep.page)
        })
        .min_by_key(|r| (cell_key(q, *r), *r));
    first == Some(rep.id)
}
