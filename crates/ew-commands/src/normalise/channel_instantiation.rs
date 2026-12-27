// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Normaliser #3, channel instantiation (N1; doc 06 §3.2, doc 10 §2.4, §3.3).
//!
//! Trigger: a device of this transaction that carries the `plc_module` aspect and is new, gained the
//! aspect, or changed its parts, the aspect's `part_use` or its own count of valve positions (`valve_terminal`, doc 11
//! §3.2 rule 6: the section is read at that count); and a module whose PLC part copy this transaction changed
//! (`library.update`, which keeps the copy's ID across versions: a new channel count or kind). The module's
//! PLC section is the one of the part use `plc_module.part_use`, else of the first part use whose part has a PLC
//! section: the rule of `ew_derive::module_part`, so N1 instantiates exactly the channels the derivation reads.
//!
//! Effect:
//! - **Follow.** `plc_module.part_use` is a position in `Device.parts`: where the transaction changed the uses, it
//!   names the same use at its new place (found again as a placement finds its use), and where that use left, it is
//!   cleared with a notice naming the use (the module then reads its first part with a PLC section). An index the
//!   transaction set itself stays as set.
//! - **Create.** The channels `0 … count − 1` of the section's specs (`channels`, then `more_channels` numbered on
//!   from it: `PlcSection::channel_specs`) that the module lacks, each
//!   `Channel {module, number, kind}` of its spec's kind with the ID `v5(module, "channel", number)` (ADR-0004: instantiated
//!   records have v5 IDs), so two branches that add the same module create the same records. A channel of
//!   that module and number that exists already, whatever its ID, is kept with its authored members.
//! - **Kind**. An existing channel `0 … count − 1` whose kind differs from its spec's takes the
//!   spec's kind, with a notice: the kind is part data instantiated on the channel (doc 10 §2.4, §2.6), not
//!   an authored member, so a part change that turns outputs into inputs changes the channels with it; its
//!   binding stays (a binding to a function of the wrong kind is EW-PLC-004, 1.0). A kind of a newer format
//!   (`ChannelKind::Unknown`) is kept, with a notice, because this build cannot judge it.
//! - **Surplus**. Channels numbered at or above the count (a part change to fewer channels, or to a
//!   part without channels) are never removed here: FR-PLC-053 removes them only after a confirmation that
//!   lists them, which is the preview of the Bulk command `plc.set_module_part`. N1 names them in a
//!   notice. The derivation reads only the channels below the count, so a surplus channel prints nowhere.
//!
//! Idempotent: a second run finds every channel present with the spec's kind, and repeats only notices,
//! which the transaction records once.

use std::collections::BTreeMap;
use std::sync::Arc;

use ew_ids::{Id, v5};
use ew_mltext::MlText;
use ew_schema::{AddrSpec, Channel, ChannelKind, Device, Endpoint, Extra, Kind, LibCopy, Part, PlcSection};

use crate::error::CmdError;
use crate::normalise::Normaliser;
use crate::tx::TxBuilder;
use crate::words;
use ew_l10n::Text;

/// Normaliser #3.
#[derive(Clone, Copy, Debug, Default)]
pub struct ChannelInstantiation;

/// The PLC section of a module device: the part use named by `plc_module.part_use`, else the first part use
/// whose part has a PLC section, read at a valve terminal's own count (the rule of `ew_derive::module_part`). `None`
/// for a device without the `plc_module` aspect.
pub(crate) fn module_section(tx: &TxBuilder<'_>, dev: &Device) -> Option<PlcSection> {
    let mut section = module_part_copy(tx, dev).and_then(|p| p.item.sections.plc.clone())?;
    if let Some(count) = crate::commands::fluid::count_in(tx, dev) {
        ew_derive::scale_to_count(&mut section, &count);
    }
    Some(section)
}

/// The part use and copy that supply a module device's PLC section (see [`module_section`]).
pub(crate) fn module_part_use<'a>(
    tx: &TxBuilder<'_>,
    dev: &'a Device,
) -> Option<(&'a ew_schema::PartRef, Arc<LibCopy<Part>>)> {
    let module = dev.aspects.plc_module.as_ref()?;
    let with_plc = |i: usize| {
        let u = dev.parts.get(i)?;
        let p = tx
            .get::<LibCopy<Part>>(u.part.copy)
            .filter(|p| p.item.sections.plc.is_some())?;
        Some((&u.part, p))
    };
    match module.part_use {
        Some(i) => with_plc(usize::from(i)),
        None => (0..dev.parts.len()).find_map(with_plc),
    }
}

/// The part copy that supplies a module device's PLC section (see [`module_section`]).
pub(crate) fn module_part_copy(tx: &TxBuilder<'_>, dev: &Device) -> Option<Arc<LibCopy<Part>>> {
    module_part_use(tx, dev).map(|(_, p)| p)
}

/// The channels of a module by number; of two channels with one number (an import that bypassed the v5
/// rule), the one whose ID is `v5(module, "channel", number)`, else the lower ID. An index
/// lookup (`TxBuilder::channels_of_module`), not a scan of the channel table; `ew_derive::ModuleChannelIds`
/// keys the derivation the same way.
pub(crate) fn channels_by_number(tx: &TxBuilder<'_>, module: Id<Device>) -> BTreeMap<u16, Arc<Channel>> {
    let mut out: BTreeMap<u16, Arc<Channel>> = BTreeMap::new();
    // in ID order, so the first channel of a number is the lowest ID, unless the v5 one comes later
    for c in tx
        .channels_of_module(module)
        .into_iter()
        .filter_map(|id| tx.get::<Channel>(id))
    {
        let v5 = ew_ids::v5::plc_channel_id::<Device, Channel>(module, c.number);
        match out.entry(c.number) {
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(c);
            }
            std::collections::btree_map::Entry::Occupied(mut e) => {
                if c.id == v5 {
                    e.insert(c);
                }
            }
        }
    }
    out
}

/// A channel kind as the files spell it (`do`).
pub(crate) fn kind_name(kind: &ChannelKind) -> String {
    match serde_json::to_value(kind) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(other) => other.to_string(),
        Err(_) => format!("{kind:?}"),
    }
}

/// A binding as a notice names it, in words: "bound to
/// -201U3-Q1:14" (the CP by its device's tag and its designation), "bound to the junction at x 120, y 45 mm on page 3",
/// "bound to an endpoint of a newer format", "unbound".
pub(crate) fn binding_words(tx: &TxBuilder<'_>, binding: Option<&Endpoint>) -> Text {
    match binding {
        Some(Endpoint::Cp(f, idx)) => text!("notice-binding-to", cp_words(tx, *f, *idx)),
        Some(Endpoint::Junction(j)) => text!("notice-binding-to", crate::words::junction(tx, *j)),
        Some(_) => text!("notice-binding-newer"),
        None => text!("notice-binding-none"),
    }
}

/// A CP in words: its function's device tag and its designation (`-201U3-Q1:14`); the designation is the FnDef CP's,
/// else the CP pattern entry's of the device's first own part that has it (a black box takes the pattern's first; an
/// added part never gives a box its pins, as `ew_derive`'s pattern CPs read it), else "CP <index>" (`-102F2 CP 9`).
pub(crate) fn cp_words(tx: &TxBuilder<'_>, function: Id<ew_schema::Function>, idx: u16) -> Text {
    let tag = crate::words::function(tx, function);
    let f = tx.get::<ew_schema::Function>(function);
    let from_def = f
        .as_ref()
        .and_then(|f| tx.get::<LibCopy<ew_schema::FnDef>>(f.def))
        .and_then(|d| {
            d.item
                .cps
                .iter()
                .find(|c| c.idx == idx)
                .map(|c| c.designation.as_str().to_owned())
        });
    let from_pattern = || {
        let dev = tx.get::<Device>(f.as_ref()?.device?)?;
        dev.parts.iter().filter(|u| u.added.is_none()).find_map(|u| {
            let part = tx.get::<LibCopy<Part>>(u.part.copy)?;
            part.item
                .cp_pattern
                .iter()
                .find(|c| c.idx == idx)
                .map(|c| c.designation.as_str().to_owned())
        })
    };
    let black_box = f
        .as_ref()
        .is_some_and(|f| matches!(f.kind, ew_schema::FunctionKind::BlackBox));
    let designation = if black_box {
        from_pattern().or(from_def)
    } else {
        from_def.or_else(from_pattern)
    };
    match designation {
        Some(d) => text!("refusal-words-cp", tag, d),
        None => text!("refusal-words-cp-index", tag, idx.to_string()),
    }
}

/// Where the module's `plc_module.part_use`, a position in `Device.parts`, goes now that this transaction changed the
/// device's part uses (Remove part, Replace, `fields.set` of `parts`, a paste's or a macro's repair, a step on open):
/// to the place its use is found again by the rule a placement follows its use by
/// ([`crate::commands::layout::followed`]: an added part by its number, an own part by its copy, a use replaced in place
/// at its place), or cleared, with the name of the use that left. `None` where nothing moves: no index before, the
/// uses unchanged, an index this transaction set itself, or one that named no use before (EW-PLC-017 names it).
fn followed_part_use(tx: &TxBuilder<'_>, dev: &Device) -> Option<(Option<u8>, Option<Text>)> {
    let module = dev.aspects.plc_module.as_ref()?;
    let was = tx
        .base_row(&(Kind::Device, dev.id.cast()))
        .and_then(|r| r.get::<Device>().cloned())?;
    let index = was.aspects.plc_module.as_ref()?.part_use?;
    let i = usize::from(index);
    if module.part_use != Some(index) || was.parts == dev.parts || i >= was.parts.len() {
        return None;
    }
    match crate::commands::layout::followed(&was.parts, &dev.parts)[i].and_then(|j| u8::try_from(j).ok()) {
        Some(j) if j == index => None,
        Some(j) => Some((Some(j), None)),
        None => {
            let base_model = tx.base_model().clone();
            let gone = &was.parts[i];
            let name =
                ew_derive::layout::use_name(&ew_derive::Q::new(&base_model), &was, &gone.part, gone.added);
            Some((None, Some(name)))
        }
    }
}

/// Module `id`'s `plc_module.part_use` set where [`followed_part_use`] moves it, with the notice where its use left;
/// whether it changed. The normaliser runs it on every changed device, `plc.set_module_part` before it counts the
/// channels of the new parts.
pub(crate) fn follow_part_use(tx: &mut TxBuilder<'_>, id: Id<Device>) -> Result<bool, CmdError> {
    let Some((to, gone)) = tx.get::<Device>(id).and_then(|d| followed_part_use(tx, &d)) else {
        return Ok(false);
    };
    if let Some(gone) = gone {
        tx.notice(text!("notice-module-part-gone", words::device(tx, id), gone));
    }
    tx.update::<Device>(id, |d| {
        if let Some(m) = d.aspects.plc_module.as_mut() {
            m.part_use = to;
        }
    })?;
    Ok(true)
}

/// Whether the device's module data changed in this transaction: new, aspect added, parts, part use or count of
/// positions changed.
fn triggered(tx: &TxBuilder<'_>, dev: &Device) -> bool {
    let Some(module) = dev.aspects.plc_module.as_ref() else {
        return false;
    };
    let base = tx
        .base_row(&(Kind::Device, dev.id.cast()))
        .and_then(|r| r.get::<Device>().cloned());
    match base {
        None => true,
        Some(b) => match &b.aspects.plc_module {
            None => true,
            Some(m) => {
                b.parts != dev.parts
                    || m.part_use != module.part_use
                    || b.aspects.valve_terminal != dev.aspects.valve_terminal
            }
        },
    }
}

impl Normaliser for ChannelInstantiation {
    fn id(&self) -> &'static str {
        "channel_instantiation"
    }

    fn run(&self, tx: &mut TxBuilder<'_>) -> Result<bool, CmdError> {
        let mut changed = false;
        let changed_parts: std::collections::BTreeSet<Id<Part>> = tx
            .changed_of(Kind::Part)
            .into_iter()
            .map(|k| k.1.cast())
            .collect();
        let mut devices: std::collections::BTreeSet<Id<Device>> = tx
            .changed_of(Kind::Device)
            .into_iter()
            .map(|k| k.1.cast())
            .collect();
        devices.extend(super::plc_aspects::devices_of_changed_parts(tx));
        for id in devices {
            // The named part use followed first, so that the channels below are those of the use it names now.
            changed |= follow_part_use(tx, id)?;
            let Some(dev) = tx.get::<Device>(id) else {
                continue;
            };
            let part_changed = module_part_copy(tx, &dev).is_some_and(|p| changed_parts.contains(&p.id));
            if !triggered(tx, &dev) && !part_changed {
                continue;
            }
            let section = module_section(tx, &dev);
            // Every spec's channels, numbered on from the spec before (a card of two kinds).
            let count = section.as_ref().map_or(0, PlcSection::channel_count);
            let kind_of = |n: u16| {
                section
                    .as_ref()
                    .and_then(|s| s.spec_of(n))
                    .map(|(_, s)| s.kind.clone())
            };
            // existence is keyed on (module, number), not on the v5 ID: a module pasted or imported with
            // other channel IDs keeps its channels and gets no second channel of a number
            let present = channels_by_number(tx, dev.id);
            for number in (0..count).filter(|n| !present.contains_key(n)) {
                let Some(kind) = kind_of(number) else { continue };
                let id = v5::plc_channel_id(dev.id, number);
                if let Some(other) = tx.get::<Channel>(id) {
                    return tx.reject(text!(
                        "refusal-channel-identity-taken",
                        number.to_string(),
                        words::device(tx, dev.id),
                        other.number.to_string(),
                        words::device(tx, other.module)
                    ));
                }
                tx.insert(Channel {
                    id,
                    v: 1,
                    module: dev.id,
                    number,
                    designation: None,
                    kind,
                    address: AddrSpec::Auto,
                    state: None,
                    symbol: None,
                    comment: MlText::default(),
                    binding: None,
                    target: None,
                    data_type: None,
                    signal_range: None,
                    mode: None,
                    safety: None,
                    source_ref: None,
                    extra: Extra::new(),
                })?;
                changed = true;
            }
            // The part's kind applies to the existing channels below the count
            for (c, kind) in present
                .values()
                .filter_map(|c| Some((c, kind_of(c.number)?)))
                .filter(|(c, kind)| c.kind != *kind)
            {
                // The module by its tag and the binding in words, as N2's notices name them, once numbering has
                // given a new module its tag.
                let (number, module) = (c.number.to_string(), dev.id);
                if let ChannelKind::Unknown(_) = c.kind {
                    let to = kind_name(&kind);
                    tx.notice_named(move |tx| {
                        Some(text!(
                            "notice-channel-kind-newer",
                            number.clone(),
                            words::device(tx, module),
                            to.clone()
                        ))
                    });
                    continue;
                }
                let (from, to, binding) = (kind_name(&c.kind), kind_name(&kind), c.binding.clone());
                tx.notice_named(move |tx| {
                    Some(text!(
                        "notice-channel-kind-changes",
                        number.clone(),
                        words::device(tx, module),
                        from.clone(),
                        to.clone(),
                        binding_words(tx, binding.as_ref())
                    ))
                });
                tx.update::<Channel>(c.id, |c| c.kind = kind)?;
                changed = true;
            }
            // Surplus channels stay until `plc.set_module_part` is confirmed
            let surplus: Vec<&Arc<Channel>> = present.values().filter(|c| c.number >= count).collect();
            if !surplus.is_empty() {
                let surplus: Vec<(u16, Option<Endpoint>)> =
                    surplus.iter().map(|c| (c.number, c.binding.clone())).collect();
                let id = dev.id;
                tx.notice_named(move |tx| {
                    let list = words::comma_list(
                        surplus
                            .iter()
                            .map(|(number, binding)| {
                                text!(
                                    "notice-channel-item",
                                    number.to_string(),
                                    binding_words(tx, binding.as_ref())
                                )
                                .into()
                            })
                            .collect(),
                    );
                    let module = words::device(tx, id);
                    Some(match surplus.len() {
                        1 => text!("notice-channel-surplus-one", module, count.to_string(), list),
                        n => text!(
                            "notice-channel-surplus-many",
                            module,
                            n.to_string(),
                            count.to_string(),
                            list
                        ),
                    })
                });
            }
        }
        Ok(changed)
    }
}
