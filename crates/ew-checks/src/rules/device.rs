// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! EW-CORE device and part rules of the 04x block (doc 15 §4.2): EW-CORE-041 to -045 and -048,
//! EW-CORE-085 (a variant the part does not hold), and EW-CORE-008's `form` half and `channel` half. EW-CORE-047 is in [`core`](super::core).
//!
//! # Determinism
//!
//! Texts name devices by their derived tags and parts by their part numbers; lists inside a message are in natural
//! order of their printed text. IDs enter only targets and fingerprints.

use std::collections::BTreeMap;

use ew_derive::{
    ChannelsByModule, DevicePartLines, FrameSettings, FunctionCps, LineSource, Q, folio_label,
    manufacturer_name,
};
use ew_ids::Id;
use ew_mltext::natural_cmp;
use ew_schema::{
    AddrSpec, AddrValue, BomBasis, Channel, ContactKind, Device, FormDef, Function, Kind, LibCopy, Page, Part,
};

use crate::finding::{Finding, QuickFix, Severity, Target};
use crate::rule::{Modes, Rule, RuleKind, RuleMeta, Scope, ScopeKind};
use crate::rules::core::DANGLING_REFERENCE;
use crate::rules::term::full_tag;
use crate::rules::{Named, listed};

/// The part uses of a device with their copies, in printed order (part number in natural order, then the copy
/// ID); a use whose copy the project does not hold is left out (EW-CORE-008 reports a dangling reference).
fn parts_of(q: &Q, device: &Device) -> Vec<(Id<Part>, std::sync::Arc<LibCopy<Part>>)> {
    let parts = q.parts();
    let mut out: Vec<(Id<Part>, std::sync::Arc<LibCopy<Part>>)> = device
        .parts
        .iter()
        .filter_map(|u| parts.get(u.part.copy).map(|p| (u.part.copy, p.clone())))
        .collect();
    out.sort_by(|(ia, a), (ib, b)| {
        let (na, nb) = (a.item.part_number.as_str(), b.item.part_number.as_str());
        natural_cmp(na, nb)
            .then_with(|| na.cmp(nb))
            .then_with(|| ia.cmp(ib))
    });
    out.dedup_by_key(|(id, _)| *id);
    out
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-041

/// EW-CORE-041 "Device without part" (doc 15 §4.2): completeness, o r, warning, device.
pub const DEVICE_WITHOUT_PART: RuleMeta = RuleMeta {
    id: "EW-CORE-041",
    message: key!("rule-ew-core-041"),
    code: "102041",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
};

/// EW-CORE-041: a device without a part use (FR-CHK-024; D-04, EF-04, EF-19). The device half only: a device that
/// is not placed is EW-LAY-001's. The exemption of a device "supplied by others" (`supply_scope =
/// by_others`, FR-DEV-037) waits for the attribute: until it exists the rule fires for
/// such devices too. Left out: a strip (its terminals carry the parts), a PLC configuration device and a device without
/// functions that is neither a cable nor a valve terminal's blanking plate (nothing is drawn or wired, so nothing is
/// ordered), and an earth connection, a device
/// drawn only with earth or ground symbols and given no part. A cable without a cable part is
/// reported: its type is what is ordered; a pre-assembled one that belongs to a device comes with it and is not. One wired
/// as a device's own lead (`ew_derive::wired_as_lead_of`) names both ways out, a part or the tick Pre-assembled, and its
/// fix opens the Cable form. One finding per device: target the device, no
/// discriminator, so the fingerprint holds only the device's ID (doc 15 §10.1: waiver W-1 survives a renumber).
#[derive(Clone, Copy, Debug)]
pub struct DeviceWithoutPart;

impl Rule for DeviceWithoutPart {
    fn meta(&self) -> &'static RuleMeta {
        &DEVICE_WITHOUT_PART
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        if !ew_derive::lacks_part(q, device) {
            return Vec::new();
        }
        let name = |d| full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device));
        let tag = name(device);
        let mut finding = Finding::new(
            &DEVICE_WITHOUT_PART,
            [Target::new(Kind::Device, device)],
            "",
            tag.clone(),
        )
        .arg("device", tag);
        // A cable wired as a device's own lead may come with that device: then the tick is the way out, not a part.
        let lead_of = ew_derive::wired_as_lead_of(q, device);
        finding = finding.arg("form", if lead_of.is_some() { "lead" } else { "device" });
        if let Some(of) = lead_of {
            finding = finding.arg("of", name(of));
            if let Some(fix) = crate::rules::cable::open_cable(q, device) {
                finding = finding.with_fix(fix);
            }
        }
        vec![finding]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-042

/// EW-CORE-042 "Incomplete part data" (doc 15 §4.2): completeness, o r, warning, device.
pub const INCOMPLETE_PART_DATA: RuleMeta = RuleMeta {
    id: "EW-CORE-042",
    message: key!("rule-ew-core-042"),
    code: "102042",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
};

/// What a part copy lacks for EW-CORE-042, in a fixed order: `description`, `manufacturer`. A placeholder (part
/// number TBD, a part whose type is not known yet) is not asked for a manufacturer (doc 07 §3.3).
fn missing_part_data(q: &Q, part: &Part) -> Vec<&'static str> {
    let mut out = Vec::new();
    if part.description.is_empty() {
        out.push("description");
    }
    if !part.is_placeholder() && manufacturer_name(q, &part.manufacturer).is_empty() {
        out.push("manufacturer");
    }
    out
}

/// EW-CORE-042: a part copy used by the device with an empty description or without a manufacturer (the copy's
/// manufacturer reference names none) (FR-CHK-024, D-04). One finding per fitted device and part copy: targets the
/// device and the copy, discriminator `part-data`.
///
/// The catalogue's third condition, "no CP pattern", is not checked: a black-box module's part carries
/// no CP pattern and is no fault (which parts a CP pattern is due for is open).
#[derive(Clone, Copy, Debug)]
pub struct IncompletePartData;

impl Rule for IncompletePartData {
    fn meta(&self) -> &'static RuleMeta {
        &INCOMPLETE_PART_DATA
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        let Some(d) = (q.devices().get(device)).filter(|_| ew_derive::is_fitted(q, device)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (id, part) in parts_of(q, d) {
            let missing = missing_part_data(q, &part.item);
            if missing.is_empty() {
                continue;
            }
            let tag = full_tag(q, device, ew_derive::text::record_name(ew_schema::Kind::Device));
            let number = part.item.part_number.as_str();
            let which = match missing.as_slice() {
                [one] => *one,
                _ => "both",
            };
            out.push(
                Finding::new(
                    &INCOMPLETE_PART_DATA,
                    [Target::new(Kind::Device, device), Target::new(Kind::Part, id)],
                    "part-data",
                    tag.clone(),
                )
                .arg("part", number)
                .arg("device", tag)
                .arg("missing", which),
            );
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-043

/// EW-CORE-043 "Placeholder part" (doc 15 §4.2): completeness, o r, info (release: error), device.
pub const PLACEHOLDER_PART: RuleMeta = RuleMeta {
    id: "EW-CORE-043",
    message: key!("rule-ew-core-043"),
    code: "102043",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Info,
    release_severity: Some(Severity::Error),
    scope: ScopeKind::Device,
    supersedes: &[],
};

/// EW-CORE-043: a placeholder part: a part copy whose part number is `TBD` (FR-CHK-034, D-04, EF-17;
/// `Part::is_placeholder`), a part that belongs to the device and whose type is not known yet (`part.placeholder`, doc 07
/// §3.3). One finding per placeholder copy, as EF-17 counts them: targets the copy and
/// every fitted device that uses it (a part use, or a carrier part line of its enclosure: -UC1's rail
/// and duct are carriers, not part uses), the fingerprint keyed on the copy, discriminator `placeholder`. It
/// is reported in the scope of the first of those devices by printed tag, so a further user of the part
/// changes neither the count nor the fingerprint. Info online (a decision the person recorded, not a gap), an error in
/// release mode (an open item that blocks release).
#[derive(Clone, Copy, Debug)]
pub struct PlaceholderPart;

impl Rule for PlaceholderPart {
    fn meta(&self) -> &'static RuleMeta {
        &PLACEHOLDER_PART
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        let Some(d) = (q.devices().get(device)).filter(|_| ew_derive::is_fitted(q, device)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (id, part) in placeholder_candidates(q, d) {
            if !part.item.is_placeholder() {
                continue;
            }
            // Every device that uses the copy, by printed tag.
            let mut users: Vec<(Named, Id<Device>)> = q
                .devices()
                .iter()
                .filter(|(x, dev)| uses_copy(q, *x, dev, id) && ew_derive::is_fitted(q, *x))
                .map(|(x, _)| {
                    (
                        full_tag(q, x, ew_derive::text::record_name(ew_schema::Kind::Device)),
                        x,
                    )
                })
                .collect();
            users.sort_by(|a, b| a.0.order(&b.0).then_with(|| a.1.cmp(&b.1)));
            if users.first().map(|(_, x)| *x) != Some(device) {
                continue;
            }
            // The description as the project's papers print it.
            let what = Some(ew_derive::text_in(
                &part.item.description,
                ew_derive::print_language(q).as_ref(),
            ))
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .map_or_else(
                || ew_derive::text::record(ew_schema::Kind::Part).into(),
                ew_l10n::TextArg::Plain,
            );
            out.push(
                Finding::new(
                    &PLACEHOLDER_PART,
                    std::iter::once(Target::new(Kind::Part, id))
                        .chain(users.iter().map(|(_, x)| Target::new(Kind::Device, *x))),
                    "placeholder",
                    text!("subject-tbd", what.clone()),
                )
                .arg("part", what.clone())
                .arg("users", listed(users.iter().map(|(t, _)| t.clone())))
                .keyed_on(&[Target::new(Kind::Part, id)]),
            );
        }
        out
    }
}

/// The part copies EW-CORE-043 looks at for a device: its part uses ([`parts_of`]) and the parts of its carrier part
/// lines (`LineSource::Carrier`: the rails and ducts of its enclosure), in the order of [`parts_of`]. A
/// placeholder rail or duct reaches the BOM through the carriers, so it stays an open
/// item that blocks release (EF-17), owned by the enclosure device.
fn placeholder_candidates(q: &Q, device: &Device) -> Vec<(Id<Part>, std::sync::Arc<LibCopy<Part>>)> {
    let mut out = parts_of(q, device);
    let parts = q.parts();
    for line in q.get::<DevicePartLines>(device.id).iter() {
        if line.source == LineSource::Carrier {
            if let Some(copy) = parts.get(line.part) {
                out.push((line.part, copy.clone()));
            }
        }
    }
    out.sort_by(|(ia, a), (ib, b)| {
        let (na, nb) = (a.item.part_number.as_str(), b.item.part_number.as_str());
        natural_cmp(na, nb)
            .then_with(|| na.cmp(nb))
            .then_with(|| ia.cmp(ib))
    });
    out.dedup_by_key(|(id, _)| *id);
    out
}

/// Whether `device` uses the part copy `part` for EW-CORE-043: as a part use or through a carrier part line.
fn uses_copy(q: &Q, id: Id<Device>, device: &Device, part: Id<Part>) -> bool {
    device.parts.iter().any(|u| u.part.copy == part)
        || q.get::<DevicePartLines>(id)
            .iter()
            .any(|l| l.source == LineSource::Carrier && l.part == part)
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-044

/// EW-CORE-044 "Open `Tbd` value" (doc 15 §4.2): completeness, o r, info (release: error), device.
pub const OPEN_TBD_VALUE: RuleMeta = RuleMeta {
    id: "EW-CORE-044",
    message: key!("rule-ew-core-044"),
    code: "102044",
    kind: RuleKind::Completeness,
    modes: Modes::letters("or"),
    severity: Severity::Info,
    release_severity: Some(Severity::Error),
    scope: ScopeKind::Device,
    supersedes: &[],
};

/// EW-CORE-044: a typed `Tbd` value of a fitted device (FR-CHK-034, D-15): a PLC module's input or output start, the
/// address of each of its channels (`AddrSpec::Tbd`), and the station address of each bus port of its functions
/// (`AddrValue::Tbd`). EW-PLC-015 reports the same module values of a module inside a configuration
/// project with the same targets, and EW-BUS-001 the same port of a logical net with the port function as target;
/// their findings supersede these (doc 15 §3.6), so a module outside every configuration project and a port outside
/// every logical net stay this rule's. One finding per value: the module (and the channel) as targets,
/// discriminator `start.input`, `start.output` or `address`; the device and the port function as targets,
/// discriminator `bus_address`. An info online, an error in release mode (an open item that blocks release).
#[derive(Clone, Copy, Debug)]
pub struct OpenTbdValue;

impl Rule for OpenTbdValue {
    fn meta(&self) -> &'static RuleMeta {
        &OPEN_TBD_VALUE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if !ew_derive::is_fitted(q, device) {
            return out;
        }
        let mut ports: Vec<Id<Function>> = q.idx().functions_of_device(device).collect();
        ports.sort();
        for f in ports {
            let Some(function) = q.functions().get(f) else {
                continue;
            };
            let Some(port) = function.bus_port.as_ref().filter(|p| p.address == AddrValue::Tbd) else {
                continue;
            };
            let name = crate::rules::bus::port_name(q, function, port);
            let (_, end, words) = crate::rules::bus::end_words(q, f);
            out.push(
                Finding::new(
                    &OPEN_TBD_VALUE,
                    [Target::new(Kind::Device, device), Target::new(Kind::Function, f)],
                    "bus_address",
                    name.clone(),
                )
                .arg("form", "bus")
                .arg("end", end)
                .arg("port", words),
            );
        }
        let Some(module) = q.devices().get(device).and_then(|d| d.aspects.plc_module.clone()) else {
            return out;
        };
        let tag = full_tag(q, device, "module");
        for (which, spec) in [("input", &module.start.input), ("output", &module.start.output)] {
            if *spec == AddrSpec::Tbd {
                out.push(
                    Finding::new(
                        &OPEN_TBD_VALUE,
                        [Target::new(Kind::Device, device)],
                        format!("start.{which}"),
                        tag.clone(),
                    )
                    .arg("form", "start")
                    .arg("module", tag.clone())
                    .arg("which", which),
                );
            }
        }
        let channels = q.get::<ChannelsByModule>(());
        let table = q.table::<ew_schema::Channel>();
        for (number, id) in channels.of_module(device) {
            if table.get(id).is_some_and(|c| c.address == AddrSpec::Tbd) {
                out.push(
                    Finding::new(
                        &OPEN_TBD_VALUE,
                        [Target::new(Kind::Device, device), Target::new(Kind::Channel, id)],
                        "address",
                        tag.clone(),
                    )
                    .arg("form", "channel")
                    .arg("module", tag.clone())
                    .arg("number", number.to_string()),
                );
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-045

/// EW-CORE-045 "Auxiliary contacts exceed the part" (doc 15 §4.2): conflict, o r, error, device.
pub const CONTACTS_EXCEED_PART: RuleMeta = RuleMeta {
    id: "EW-CORE-045",
    message: key!("rule-ew-core-045"),
    code: "102045",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Error,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
};

/// Counts of normally open, normally closed and change-over contacts.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct ContactCount {
    no: u32,
    nc: u32,
    co: u32,
}

impl ContactCount {
    fn add(&mut self, kind: &ContactKind, n: u32) {
        match kind {
            ContactKind::No => self.no += n,
            ContactKind::Nc => self.nc += n,
            ContactKind::Co => self.co += n,
            _ => {}
        }
    }

    /// Whether `need` fits these contacts: change-overs serve change-overs first, then any normally open or normally
    /// closed contact the part lacks.
    fn holds(self, need: ContactCount) -> bool {
        if need.co > self.co {
            return false;
        }
        let spare = self.co - need.co;
        let short = need.no.saturating_sub(self.no) + need.nc.saturating_sub(self.nc);
        short <= spare
    }
}

/// The contact functions of `device` (normally open, normally closed, change-over) that `keep` takes, by the pins they
/// print, in order; those of one set of pins in ID order.
fn contacts_by_pins(
    q: &Q,
    device: Id<Device>,
    keep: impl Fn(&Function) -> bool,
) -> Vec<(Vec<String>, Vec<Id<Function>>)> {
    let mut by_pins: BTreeMap<Vec<String>, Vec<Id<Function>>> = BTreeMap::new();
    for f in q.idx().functions_of_device(device) {
        let contact = (q.functions().get(f))
            .filter(|f| keep(f))
            .and_then(|f| q.fndefs().get(f.def))
            .is_some_and(|d| {
                matches!(
                    d.item.contact_kind,
                    ContactKind::No | ContactKind::Nc | ContactKind::Co
                )
            });
        if !contact {
            continue;
        }
        let mut pins: Vec<String> = (q.get::<ew_derive::FunctionCps>(f).iter())
            .map(|c| c.designation.to_string())
            .collect();
        pins.sort();
        if !pins.is_empty() {
            by_pins.entry(pins).or_default().push(f);
        }
    }
    (by_pins.into_iter())
        .map(|(pins, mut f)| {
            f.sort();
            (pins, f)
        })
        .collect()
}

/// EW-CORE-045: the contact functions of a device (normally open, normally closed and change-over, by their function
/// definitions' `contact_kind`) exceed, or differ in kind from, the contacts of the device's parts
/// ([`ew_derive::part_contacts`]: its pieces; FR-CHK-036, STD XR-02). Every contact function of the device
/// counts, the main one included, since each uses a contact of the part; a part's change-over contact serves a normally
/// open or closed one. The contacts of every part use add up (an auxiliary contact block is a part use of the device); a
/// device whose parts give no contact is not judged. While a part of a device is of a type not known yet
/// (`part.placeholder`) it may be any part, so neither the counts nor a contact left over are judged. One finding per
/// device: target the device, discriminator `contacts`.
///
/// Where the numbers fit, or no part gives any, two contact functions that print the same pins are one contact drawn
/// twice, so that a wire at the one is listed at the other: one finding per set of pins, targets the device and the
/// functions, discriminator `pins:13,14`. Two that share one pin alone (the halves of a change-over drawn as two
/// contacts) are not.
///
/// There too, where the counts say nothing, a contact its part has no piece for, such as one kept from an earlier part
/// ([`ew_derive::left_over`]), is a finding: the lists name pins the part does not have. A part without pieces says
/// nothing of its contacts, and a device without a part neither, and while a type is not known yet it may be the part
/// that holds it. One finding per set of pins, discriminator `left:13,14`. Where the counts do not fit, the count
/// finding alone says it.
#[derive(Clone, Copy, Debug)]
pub struct ContactsExceedPart;

impl Rule for ContactsExceedPart {
    fn meta(&self) -> &'static RuleMeta {
        &CONTACTS_EXCEED_PART
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        let Some(d) = q.devices().get(device) else {
            return Vec::new();
        };
        let parts = q.parts();
        let mut have = ContactCount::default();
        let mut has_data = false;
        // A part whose type is not known yet, an added block as the device's own, may be any part.
        let mut waits = false;
        for u in &d.parts {
            let Some(p) = parts.get(u.part.copy) else {
                continue;
            };
            let contacts = ew_derive::part_contacts(q, &p.item);
            if contacts.is_empty() {
                waits |= p.item.is_placeholder();
                continue;
            }
            has_data = true;
            // A part use counts once per whole piece of its quantity, at least once.
            let pieces = u32::try_from(u.qty.0 / 1000).unwrap_or(u32::MAX).max(1);
            for kind in &contacts {
                have.add(kind, pieces);
            }
        }
        let mut need = ContactCount::default();
        for f in q.idx().functions_of_device(device) {
            let Some(def) = q.functions().get(f).and_then(|f| q.fndefs().get(f.def)) else {
                continue;
            };
            need.add(&def.item.contact_kind, 1);
        }
        let tag = full_tag(q, device, ew_derive::text::record_name(ew_schema::Kind::Device));
        if waits || !has_data || have.holds(need) {
            let at_pins = |form: &'static str, (pins, functions): (Vec<String>, Vec<Id<Function>>)| {
                let count = functions.len().to_string();
                let targets = std::iter::once(Target::new(Kind::Device, device))
                    .chain(functions.into_iter().map(|f| Target::new(Kind::Function, f)));
                Finding::new(
                    &CONTACTS_EXCEED_PART,
                    targets,
                    format!("{form}:{}", pins.join(",")),
                    tag.clone(),
                )
                .arg("form", form)
                .arg("device", tag.clone())
                .arg("count", count)
                .arg("pins", pins.join("-"))
            };
            // Whether the part the contact stands on, its added part's or the device's own, says what its pieces are.
            let has_pieces = |func: &Function| {
                let group = func.added.filter(|n| d.parts.iter().any(|u| u.added == Some(*n)));
                (d.parts.iter().filter(|u| u.added == group))
                    .filter_map(|u| parts.get(u.part.copy))
                    .any(|p| !p.item.function_template.is_empty())
            };
            let doubled = (contacts_by_pins(q, device, |_| true).into_iter())
                .filter(|(_, functions)| functions.len() > 1);
            let kept = contacts_by_pins(q, device, |f| !waits && ew_derive::left_over(f) && has_pieces(f));
            return (doubled.map(|doubled| at_pins("pins", doubled)))
                .chain(kept.into_iter().map(|left| at_pins("left", left)))
                .collect();
        }
        // The counts say it, a contact kept from an earlier part among those counted.
        vec![
            Finding::new(
                &CONTACTS_EXCEED_PART,
                [Target::new(Kind::Device, device)],
                "contacts",
                tag.clone(),
            )
            .arg("form", "count")
            .arg("device", tag)
            .arg("need_no", need.no.to_string())
            .arg("need_nc", need.nc.to_string())
            .arg("need_co", need.co.to_string())
            .arg("have_no", have.no.to_string())
            .arg("have_nc", have.nc.to_string())
            .arg("have_co", have.co.to_string()),
        ]
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-085

/// EW-CORE-085 "Variant not in the part" (doc 15 §4.2): conflict, o r, warning, device.
pub const VARIANT_NOT_IN_PART: RuleMeta = RuleMeta {
    id: "EW-CORE-085",
    message: key!("rule-ew-core-085"),
    code: "105085",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
};

/// EW-CORE-085: a part use that names a variant key its part does not hold (FR-PRT-003, doc 07 §2.5); the lists print
/// the part. One finding per device, part copy and key: targets the device and the copy, discriminator the key. Its
/// quick fix gives the uses of that part the part's own number (`fields.set` of the device's `parts`, the key dropped
/// from them alone), after which the Variant row chooses one the part has.
#[derive(Clone, Copy, Debug)]
pub struct VariantNotInPart;

impl Rule for VariantNotInPart {
    fn meta(&self) -> &'static RuleMeta {
        &VARIANT_NOT_IN_PART
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(device) = *scope else {
            return Vec::new();
        };
        let Some(d) = q.devices().get(device) else {
            return Vec::new();
        };
        let parts = q.parts();
        let mut out: Vec<Finding> = Vec::new();
        let mut reported = std::collections::BTreeSet::new();
        for u in &d.parts {
            let (Some(key), Some(copy)) = (&u.part.variant, parts.get(u.part.copy)) else {
                continue;
            };
            if copy.item.variant(key.as_str()).is_some() || !reported.insert((u.part.copy, key)) {
                continue;
            }
            let tag = full_tag(q, device, ew_derive::text::record_name(ew_schema::Kind::Device));
            // The uses of this part that name the key lose it; a use of another part keeps its variant.
            let mut uses = d.parts.clone();
            for other in &mut uses {
                if other.part.copy == u.part.copy && other.part.variant.as_ref() == Some(key) {
                    other.part.variant = None;
                }
            }
            let uses = serde_json::to_value(&uses).unwrap_or(serde_json::Value::Null);
            out.push(
                Finding::new(
                    &VARIANT_NOT_IN_PART,
                    [
                        Target::new(Kind::Device, device),
                        Target::new(Kind::Part, u.part.copy),
                    ],
                    key.as_str(),
                    tag.clone(),
                )
                .arg("device", tag)
                .arg("variant", key.as_str())
                .arg("part", copy.item.part_number.as_str())
                .with_fix(QuickFix {
                    label: text!("fix-variant-own"),
                    command: "fields.set".to_owned(),
                    params: serde_json::json!({
                        "kind": "device",
                        "targets": [device.to_string()],
                        "path": "parts",
                        "value": uses,
                    }),
                }),
            );
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-048

/// EW-CORE-048 "Order codes do not cover the children" (doc 15 §4.2): conflict, o r, warning, device.
pub const ORDER_CODES_COVER: RuleMeta = RuleMeta {
    id: "EW-CORE-048",
    message: key!("rule-ew-core-048"),
    code: "102048",
    kind: RuleKind::Conflict,
    modes: Modes::letters("or"),
    severity: Severity::Warning,
    release_severity: None,
    scope: ScopeKind::Device,
    supersedes: &[],
};

/// EW-CORE-048: an assembly with `bom_basis = assembly` whose order codes do not cover each of its descendants with
/// part uses exactly once (FR-DEV-020, D-36): only an order code with a configured part covers (doc 03 §7: one
/// without prints and covers nothing); covers are not transitive, so every descendant with own
/// part lines is named, and a device named by two order codes would print twice. The assembly device itself may be
/// covered, at most once. A descendant without part uses, or that is not fitted, has no line to replace, and an assembly
/// that is not fitted orders nothing. Only an assembly one of whose order
/// codes names a part is judged (doc 10 §3.7): codes typed for the configuration list alone order nothing, so the
/// children's own lines stand. One finding per device and condition: targets the assembly and the device,
/// discriminator `uncovered` or `covered-twice`. A cover outside the assembly's subtree is not judged here.
#[derive(Clone, Copy, Debug)]
pub struct OrderCodesCover;

impl Rule for OrderCodesCover {
    fn meta(&self) -> &'static RuleMeta {
        &ORDER_CODES_COVER
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        let Scope::Device(head) = *scope else {
            return Vec::new();
        };
        let Some(assembly) = q.devices().get(head).and_then(|d| d.aspects.assembly.clone()) else {
            return Vec::new();
        };
        if assembly.bom_basis != BomBasis::Assembly
            || !assembly.configs.iter().any(|c| c.part.is_some())
            || !ew_derive::is_fitted(q, head)
        {
            return Vec::new();
        }
        let mut covered: BTreeMap<Id<Device>, u32> = BTreeMap::new();
        for config in assembly.configs.iter().filter(|c| c.part.is_some()) {
            for d in config.covers.iter() {
                *covered.entry(*d).or_default() += 1;
            }
        }
        let tag = full_tag(q, head, text!("word-assembly"));
        let mut rows: Vec<(Named, Id<Device>, &'static str, u32)> = Vec::new();
        let with_parts = |d: Id<Device>| {
            q.devices().get(d).is_some_and(|x| !x.parts.is_empty()) && ew_derive::is_fitted(q, d)
        };
        for d in std::iter::once(head).chain(ew_derive::device_descendants(q, head)) {
            let n = covered.get(&d).copied().unwrap_or(0);
            let child = full_tag(q, d, ew_derive::text::record_name(ew_schema::Kind::Device));
            if n > 1 {
                rows.push((child.clone(), d, "covered-twice", n));
            } else if n == 0 && d != head && with_parts(d) {
                rows.push((child.clone(), d, "uncovered", n));
            }
        }
        rows.sort_by(|a, b| a.0.order(&b.0).then_with(|| a.1.cmp(&b.1)));
        rows.into_iter()
            .map(|(subject, d, disc, n)| {
                Finding::new(
                    &ORDER_CODES_COVER,
                    [Target::new(Kind::Device, head), Target::new(Kind::Device, d)],
                    disc,
                    subject.clone(),
                )
                .arg("form", disc)
                .arg("device", subject)
                .arg("assembly", tag.clone())
                .arg("count", n.to_string())
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------------------
// EW-CORE-008, the `form` and `channel` halves

/// EW-CORE-008, the dangling references a loaded model can hold. An integrity rule, online and at a release. By
/// discriminator:
///
/// - **`form`**: a page without a form of its own whose frame defaults (`settings.frames`, doc 03 §5.1)
///   name a form copy the project does not hold, so its frame falls through to the next rule. A page's own
///   `form` is a checked link (`Model::from_records` refuses a dangling one); the frame defaults are a
///   settings member that is not. Reported per stored page, as the cell grid resolves it (`FrameGridOf`):
///   the entry of the page's type, then the default, whichever the resolution consults and finds missing.
///   Target the page.
/// - **`channel`**: a PLC channel whose module carries no `plc_module` aspect, which an
///   older build that deleted the module's aspect leaves behind (a missing module is a checked link the model
///   refuses on open). Target the channel and the device, subject `<device tag>:<channel number>`. The delete quick
///   fix waits for a command that deletes a channel (`edit.delete` does not take one).
/// - **`duplicate_number`**: a channel that shares its number with another channel of its
///   module (an import or a merge that bypassed the v5 rule of N1). The derivation and N1 keep one channel per
///   number, the one whose ID is `v5(module, "channel", number)`, else the lowest ID; every other channel of that
///   number is reported, with the channel and the module as targets and subject `<module tag>:<number>`.
/// - **`end`**: a wire or a tube at a connection point its function does not have, which only a file edited by hand or
///   merged holds: no command leaves one. The file keeps it, since a line dropped on open would be gone at the next
///   save. Target the line, subject the device tag.
#[derive(Clone, Copy, Debug)]
pub struct DanglingReference;

impl Rule for DanglingReference {
    fn meta(&self) -> &'static RuleMeta {
        &DANGLING_REFERENCE
    }

    fn run(&self, q: &Q, scope: &Scope) -> Vec<Finding> {
        if *scope != Scope::Project {
            return Vec::new();
        }
        let mut out = dangling_frame_forms(q);
        out.extend(orphan_channels(q));
        out.extend(duplicate_numbers(q));
        out.extend(ends_at_no_pin(q));
        out
    }
}

/// EW-CORE-008 `end`: the lines with an end at a connection point its function does not have. A function whose definition
/// the project does not hold says nothing of its points.
fn ends_at_no_pin(q: &Q) -> Vec<Finding> {
    let mut out = Vec::new();
    for (id, c) in q.connections().iter() {
        for end in [&c.a, &c.b] {
            let ew_schema::Endpoint::Cp(f, idx) = end else {
                continue;
            };
            let Some(function) = q.functions().get(*f) else {
                continue;
            };
            let Some(device) = function.device.filter(|_| q.fndefs().get(function.def).is_some()) else {
                continue;
            };
            if q.get::<FunctionCps>(*f).iter().any(|cp| cp.idx == *idx) {
                continue;
            }
            let tag = full_tag(q, device, ew_derive::text::record_name(Kind::Device));
            let line = [Target::new(Kind::Connection, id)];
            out.push(
                Finding::new(&DANGLING_REFERENCE, line, "end", tag.clone())
                    .arg("form", "end")
                    .arg("device", tag),
            );
        }
    }
    out
}

/// EW-CORE-008 `duplicate_number`: the channels a module holds beside the one it keeps for their number, in module
/// order, then number, then ID.
fn duplicate_numbers(q: &Q) -> Vec<Finding> {
    let index = q.get::<ChannelsByModule>(());
    let mut out = Vec::new();
    for module in index.modules_with_duplicates() {
        let kept: BTreeMap<u16, Id<Channel>> = index.of_module(module).into_iter().collect();
        let tag = full_tag(q, module, text!("word-a-module"));
        for (number, id) in index.all_of_module(module) {
            if kept.get(&number) == Some(&id) {
                continue;
            }
            let subject = text!("subject-cp", &tag, number.to_string());
            out.push(
                Finding::new(
                    &DANGLING_REFERENCE,
                    [Target::new(Kind::Channel, id), Target::new(Kind::Device, module)],
                    "duplicate_number",
                    subject.clone(),
                )
                .arg("form", "duplicate_number")
                .arg("module", tag.clone())
                .arg("number", number.to_string()),
            );
        }
    }
    out
}

/// EW-CORE-008 `channel`: the channels whose module is not a PLC module, in natural order of their printed subject.
fn orphan_channels(q: &Q) -> Vec<Finding> {
    type Row = (String, (Id<Channel>, Id<Device>));
    let devices = q.devices();
    let mut rows: Vec<Row> = q
        .table::<Channel>()
        .iter()
        .filter(|(_, c)| {
            devices
                .get(c.module)
                .is_some_and(|d| d.aspects.plc_module.is_none())
        })
        .map(|(id, c)| {
            let tag = full_tag(q, c.module, ew_derive::text::record_name(ew_schema::Kind::Device));
            (format!("{tag}:{}", c.number), (id, c.module))
        })
        .collect();
    rows.sort_by(|a, b| {
        natural_cmp(&a.0, &b.0)
            .then_with(|| a.0.cmp(&b.0))
            .then_with(|| a.1.cmp(&b.1))
    });
    rows.into_iter()
        .map(|(subject, (id, module))| {
            let tag = full_tag(q, module, ew_derive::text::record_name(ew_schema::Kind::Device));
            Finding::new(
                &DANGLING_REFERENCE,
                [Target::new(Kind::Channel, id), Target::new(Kind::Device, module)],
                "channel",
                subject.clone(),
            )
            .arg("form", "channel")
            .arg("channel", subject)
            .arg("module", tag)
        })
        .collect()
}

/// EW-CORE-008 `form`: the pages whose frame defaults name a form copy the project does not hold.
fn dangling_frame_forms(q: &Q) -> Vec<Finding> {
    let settings = q.get::<FrameSettings>(());
    let forms = q.forms();
    let held = |id: Id<FormDef>| forms.contains(id);
    let mut pages: Vec<(Id<Page>, String)> = q
        .pages()
        .iter()
        .filter(|(_, p)| p.form.is_none())
        .map(|(id, p)| (id, folio_label(p)))
        .collect();
    pages.sort_by(|a, b| {
        natural_cmp(&a.1, &b.1)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.0.cmp(&b.0))
    });
    let mut out = Vec::new();
    for (id, folio) in pages {
        let Some(page) = q.pages().get(id) else {
            continue;
        };
        let type_name = serde_json::to_value(&page.kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let entry = settings
            .per_page_type
            .iter()
            .find(|e| e.page_type == type_name)
            .and_then(|e| e.form);
        let mut type_copy = String::new();
        match entry {
            Some(f) if held(f) => continue,
            Some(f) => type_copy = f.to_string(),
            None => {}
        }
        let mut default_copy = String::new();
        if let Some(f) = settings.default
            && !held(f)
        {
            default_copy = f.to_string();
        }
        let names = match (type_copy.is_empty(), default_copy.is_empty()) {
            (true, true) => continue,
            (false, false) => "both",
            (false, true) => "type",
            (true, false) => "default",
        };
        out.push(
            Finding::new(
                &DANGLING_REFERENCE,
                [Target::new(Kind::Page, id)],
                "form",
                text!("word-scope-folio", folio.to_string()),
            )
            .arg("form", "form")
            .arg("page", folio.to_string())
            .arg("names", names)
            .arg("type", type_name)
            .arg("type_copy", type_copy)
            .arg("default_copy", default_copy)
            .on_page(id),
        );
    }
    out
}
