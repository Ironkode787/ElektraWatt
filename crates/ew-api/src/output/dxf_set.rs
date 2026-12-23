// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The DXF set's glue (doc 09 §4.9): which texts of a page's labels layer are the attributes of a symbol's insert and
//! under which names (one per kind of slot, few, stable and in words: a receiver reads them), and the symbols' names in
//! words that name their blocks. The writer is `ew_export::dxf`.

use std::collections::BTreeMap;

use ew_derive::Quiet;
use ew_dl::{DisplayList, EntityRef, Item, ItemKind, Link, Transform};
use ew_export::DxfAttribute;
use ew_ids::{Id, Uuid};
use ew_scene::page::{PageView, PrintedText, Printer};
use ew_schema::{Representation, SlotKind};
use ew_units::{Pt2, Rect};

/// The attribute name of a text a slot of `kind` prints (doc 09 §4.9's table). No name begins with `PIN`, `CONN`, `TERM`
/// or `X`, which the DXF import reads as a connection point; `TAG` and `FUNCTION_TEXT` are what it reads as the tag
/// and the function text.
pub(super) fn attribute_name(kind: &SlotKind) -> String {
    match kind {
        SlotKind::Tag => "TAG".to_owned(),
        SlotKind::FunctionText => "FUNCTION_TEXT".to_owned(),
        SlotKind::TechData => "TECHNICAL_DATA".to_owned(),
        SlotKind::Manufacturer => "MANUFACTURER".to_owned(),
        SlotKind::PartNumber => "PART_NUMBER".to_owned(),
        SlotKind::TypeDesignation => "TYPE_DESIGNATION".to_owned(),
        SlotKind::CpDesignation(idx) => designation(*idx),
        SlotKind::Xref => "CROSS_REFERENCE".to_owned(),
        SlotKind::PlcAddress => "PLC_ADDRESS".to_owned(),
        SlotKind::ProcessTag => "PROCESS_TAG".to_owned(),
        SlotKind::UserProp(name) => format!("PROPERTY_{}", in_capitals(name.as_str())),
        SlotKind::ContactImage => "CONTACT_IMAGE".to_owned(),
        SlotKind::OrderCode => "ORDER_CODE".to_owned(),
        SlotKind::BusAddress => "BUS_ADDRESS".to_owned(),
        SlotKind::BusTermination => "BUS_TERMINATION".to_owned(),
        SlotKind::Unknown(_) => "TEXT".to_owned(),
    }
}

/// The attribute name of the designation of connection point `idx` (0-based): `DESIGNATION_<idx + 1>`.
fn designation(idx: u16) -> String {
    format!("DESIGNATION_{}", u32::from(idx) + 1)
}

/// A name with its letters a to z and its digits in capitals and every other character as `_`.
fn in_capitals(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// The concatenated text of a line.
fn line_text(item: &Item) -> String {
    match &item.kind {
        ItemKind::Glyphs(run) => run.text.clone(),
        ItemKind::Group(g) => g
            .items
            .iter()
            .filter_map(|i| match &i.kind {
                ItemKind::Glyphs(run) => Some(run.text.as_str()),
                _ => None,
            })
            .collect(),
        _ => String::new(),
    }
}

/// The bounds of one item (`DisplayList::bounds`: a run's layout box).
fn bounds(item: &Item) -> Option<Rect> {
    DisplayList {
        items: vec![item.clone()],
    }
    .bounds()
}

/// The labels layer `labels` (page coordinates) without the texts that are its representations' attributes, and those
/// texts by representation with their names, in print order (doc 09 §4.9), each named by what printed it (`printed`,
/// the scene's): a slot's text by its slot, a drawn box's pin text by its connection point's designation (in a card's
/// cell only the line that is the designation; the channel's function text with it stays a plain text), a terminal's
/// strip tag `STRIP`. A line without a link of its own takes the link of the one item link of its representation that
/// lies over it (a line of a contact list); over a line of several items there is none. A tag the page prints once for a
/// row of symbols (`quiet`, `ew_derive::QuietSlotsOf`) is an attribute of each of them, hidden at the others.
pub(super) fn split_attributes(
    view: &PageView,
    printed: &[PrintedText],
    labels: &DisplayList,
    quiet: &BTreeMap<(Id<Representation>, u16), Quiet>,
) -> (DisplayList, BTreeMap<EntityRef, Vec<DxfAttribute>>) {
    let reps: BTreeMap<Uuid, _> = view.reps.iter().map(|r| (r.rep.id.as_uuid(), r)).collect();
    // The item links of the texts: invisible paths with a link source, by their entity.
    let mut links: BTreeMap<EntityRef, Vec<(Pt2, Link)>> = BTreeMap::new();
    for item in &labels.items {
        if let (ItemKind::Path(p), Some(e), Some(link @ Link::Source(_))) =
            (&item.kind, item.entity, item.link)
            && p.stroke.is_none()
            && p.fill.is_none()
            && let Some(b) = bounds(item)
        {
            let mid = |a: i64, b: i64| a + (b - a) / 2;
            let centre = Pt2::new(
                ew_units::Nm(mid(b.min().x.0, b.max().x.0)),
                ew_units::Nm(mid(b.min().y.0, b.max().y.0)),
            );
            links.entry(e).or_default().push((centre, link));
        }
    }
    // The printer of each item that prints a text of a representation.
    let mut by: BTreeMap<usize, (Uuid, Printer)> = BTreeMap::new();
    for t in printed {
        for i in t.items.clone() {
            by.insert(i, (t.rep, t.by));
        }
    }
    let mut kept = Vec::with_capacity(labels.items.len());
    let mut attributes: BTreeMap<EntityRef, Vec<DxfAttribute>> = BTreeMap::new();
    for (i, item) in labels.items.iter().enumerate() {
        let name = by
            .get(&i)
            .filter(|_| ew_export::is_line(item))
            .and_then(|&(rep, printer)| {
                let rv = reps.get(&rep)?;
                let name = match printer {
                    Printer::Slot(n) => {
                        attribute_name(&rv.symbol.as_ref()?.text_slots.get(usize::from(n))?.kind)
                    }
                    Printer::Pin(idx) => {
                        let pin = rv.pins.iter().find(|p| p.idx == idx)?;
                        (pin.text == line_text(item)).then(|| designation(idx))?
                    }
                    Printer::StripTag => "STRIP".to_owned(),
                };
                Some((EntityRef(rep), bounds(item)?, name))
            });
        match name {
            Some((e, b, name)) => {
                let mut line = item.clone();
                if line.link.is_none() {
                    let over: Vec<Link> = links
                        .get(&e)
                        .into_iter()
                        .flatten()
                        .filter(|(c, _)| b.contains(*c))
                        .map(|(_, l)| *l)
                        .collect();
                    if let [one] = over.as_slice() {
                        line.link = Some(*one);
                    }
                }
                attributes.entry(e).or_default().push(DxfAttribute {
                    tag: name,
                    line,
                    hidden: false,
                });
            }
            None => kept.push(item.clone()),
        }
    }
    for (&(rep, slot), at) in quiet {
        let tag_of = |rep: Id<Representation>| {
            let rv = reps.get(&rep.as_uuid())?;
            let slots = &rv.symbol.as_ref()?.text_slots;
            Some((rv.rep.pos, &slots.get(usize::from(slot))?.kind))
        };
        let (Some((pos, SlotKind::Tag)), Quiet::InRow(at)) = (tag_of(rep), at) else {
            continue;
        };
        let name = attribute_name(&SlotKind::Tag);
        let line = tag_of(*at).and_then(|(from, _)| {
            let said = attributes.get(&EntityRef(at.as_uuid()))?;
            let said = said.iter().find(|a| a.tag == name)?;
            Some(shifted(&said.line, pos.checked_sub(from)?))
        });
        if let Some(line) = line {
            (attributes.entry(EntityRef(rep.as_uuid())).or_default()).push(DxfAttribute {
                tag: name,
                line,
                hidden: true,
            });
        }
    }
    (DisplayList { items: kept }, attributes)
}

/// The line of text `line` moved by `by`.
fn shifted(line: &Item, by: Pt2) -> Item {
    let by = Transform::from_translation(by);
    match &line.kind {
        ItemKind::Group(g) => Item::group(
            Some(g.transform.map_or(by, |t| t.then(by))),
            None,
            g.items.clone(),
        ),
        _ => Item::group(Some(by), None, vec![line.clone()]),
    }
}

/// The name in words of each symbol the page's representations and junctions draw, in the project's language `lang`
/// as every output prints a text (`ew_derive::text_in`: that language, else English, else the first): the names of its
/// blocks.
pub(super) fn symbol_names(
    view: &PageView,
    lang: Option<&ew_mltext::LangTag>,
    out: &mut BTreeMap<Uuid, String>,
) {
    let reps = view
        .reps
        .iter()
        .filter_map(|rv| Some((rv.rep.symbol.as_uuid(), rv.symbol.as_deref()?)));
    let junctions = view
        .junctions
        .iter()
        .filter_map(|j| j.symbol.as_ref().map(|s| (s.id.as_uuid(), &*s.def)));
    for (id, def) in reps.chain(junctions) {
        out.entry(id)
            .or_insert_with(|| ew_derive::text_in(&def.name, lang).to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A connection point counts from 1, and a user property's name keeps its letters and digits in capitals.
    #[test]
    fn a_designation_and_a_property_are_named_in_capitals() {
        assert_eq!(attribute_name(&SlotKind::CpDesignation(0)), "DESIGNATION_1");
        let prop = ew_mltext::Ident::from_input("rated-voltage").unwrap();
        assert_eq!(
            attribute_name(&SlotKind::UserProp(prop)),
            "PROPERTY_RATED_VOLTAGE"
        );
    }
}
