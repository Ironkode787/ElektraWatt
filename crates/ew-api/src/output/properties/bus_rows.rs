// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bus and PLC rows of the property sheet: a channel's binding and a net's master in words, a bus port's
//! address shown and read back, and a bus line's cable and plugs (doc 10 §2.7).
//!
//! Not here: the PLC typed editors (`inputs.rs`); the fluid rows (`fluid_rows.rs`).

use ew_derive::Q;
use ew_ids::{Id, Uuid};
use ew_schema::Connection;
use serde_json::Value;

use super::DerivedRow;
use super::context::SheetCx;
use super::order::function_label;
use super::sections::{Built, derived, merge};
use super::{Provenance, RowAction, RowValue, device_tag_text};
use crate::Session;
use crate::output::fields::{Category, EditRoute, FieldType, InputError, ParsedInput};

/// The PLC address rows in words: a module's Start address rows (input and output) and a channel's Address row print
/// the address the profile renders ("I10.0"), never the stored value's JSON; an automatic one prints the address the
/// module or the channel has, derived ("automatic"), as the sheet marks a proposed value; `excluded` and `TBD` as they
/// are. Each is typed into as text (`plc.set_start`, `fields.set` read it).
pub(super) fn plc_addresses_in_words(
    q: &Q,
    cx: &SheetCx<'_>,
    kind: ew_schema::Kind,
    targets: &[Uuid],
    built: &mut [Built],
) {
    use ew_derive::ChannelAddr;
    use ew_schema::{AddrSpec, Kind};
    // Automatic where the specification is, and there is an address to show (a card without a range in that
    // direction has none, and no chip).
    let spec_provenance = |spec: Option<&AddrSpec>, text: &str| match spec {
        None | Some(AddrSpec::Auto) if !text.is_empty() => Provenance::Derived {
            via: text!("via-plc-address-auto"),
        },
        _ => Provenance::Authored,
    };
    // The row and, for a module's start, whether it is the input's.
    let rows: &[(&str, Option<bool>)] = match kind {
        Kind::Device => &[
            ("plc_module.start.input", Some(true)),
            ("plc_module.start.output", Some(false)),
        ],
        Kind::Channel => &[("address", None)],
        _ => return,
    };
    for (path, input) in rows {
        let Some(b) = built.iter_mut().find(|b| !b.derived && b.row.path == *path) else {
            continue;
        };
        let per: Vec<(Option<Value>, Provenance)> = targets
            .iter()
            .map(|t| match input {
                Some(input) => {
                    let d: Id<ew_schema::Device> = Id::from_uuid(*t);
                    let spec = q
                        .devices()
                        .get(d)
                        .and_then(|x| x.aspects.plc_module.clone())
                        .map(|m| if *input { m.start.input } else { m.start.output });
                    let text = ew_derive::module_start_text(q, d, *input).unwrap_or_default();
                    let provenance = spec_provenance(spec.as_ref(), &text);
                    (Some(Value::String(text)), provenance)
                }
                // A channel's address as its module's addresses render it.
                None => {
                    let c: Id<ew_schema::Channel> = Id::from_uuid(*t);
                    let Some(channel) = q.table::<ew_schema::Channel>().get(c) else {
                        return (None, Provenance::Authored);
                    };
                    let text = q
                        .get::<ew_derive::ChannelAddresses>(channel.module)
                        .iter()
                        .find(|e| e.channel == c)
                        .map(|e| match &e.address {
                            ChannelAddr::At { text, .. } => text.clone(),
                            ChannelAddr::Excluded => "excluded".to_owned(),
                            ChannelAddr::Tbd => "TBD".to_owned(),
                            ChannelAddr::Unresolved => String::new(),
                        })
                        .unwrap_or_default();
                    let provenance = spec_provenance(Some(&channel.address), &text);
                    (Some(Value::String(text)), provenance)
                }
            })
            .collect();
        let (value, provenance) = merge(cx, &FieldType::Text, per);
        b.row.value = value;
        b.row.provenance = provenance;
        b.row.ty = FieldType::Text;
    }
}

/// A positional module's Slot row in words: the slot its station numbers it by ([`ew_derive::module_slot`]; a valve
/// terminal's first module beside the head is 1, doc 10 §3.7), derived as its start addresses are. An authored slot
/// shows as it is typed.
pub(super) fn plc_slot_in_words(q: &Q, cx: &SheetCx<'_>, targets: &[Uuid], built: &mut [Built]) {
    let Some(b) = built
        .iter_mut()
        .find(|b| !b.derived && b.row.path == "plc_module.slot")
    else {
        return;
    };
    let positional = |t: &Uuid| {
        q.devices()
            .get(Id::from_uuid(*t))
            .and_then(|d| d.aspects.plc_module.as_ref())
            .is_some_and(|m| m.slot == ew_schema::SlotPath::Positional)
    };
    if !targets.iter().all(positional) {
        return;
    }
    let per = targets
        .iter()
        .map(|t| {
            let text = ew_derive::module_slot(q, Id::from_uuid(*t))
                .and_then(ew_derive::slot_short)
                .unwrap_or_default();
            let provenance = Provenance::Derived {
                via: text!("via-plc-address-auto"),
            };
            (Some(Value::String(text)), provenance)
        })
        .collect();
    let (value, provenance) = merge(cx, &FieldType::Text, per);
    b.row.value = value;
    b.row.provenance = provenance;
    b.row.ty = FieldType::Text;
}

/// The Sockets row of one network port's function (doc 10 §2.7): the sockets its interface has on the bus symbol, as
/// the part's network ports give them ("P1 · P2"), the interface's name for its one socket; `None` for anything else.
pub(super) fn sockets_row(q: &Q, targets: &[Uuid]) -> Option<Built> {
    let [one] = targets else {
        return None;
    };
    let function = q.functions().get(Id::from_uuid(*one))?;
    let port = function.bus_port.as_ref()?;
    let parts = q.parts();
    let interface = q
        .devices()
        .get(function.device?)?
        .parts
        .iter()
        .filter_map(|u| parts.get(u.part.copy))
        .flat_map(|c| ew_derive::bus_interfaces(&c.item))
        .find(|i| i.interface == port.interface && i.port_label == port.port_label)?;
    let words: Vec<String> = interface
        .sockets
        .iter()
        .map(|(_, label)| label.clone().unwrap_or_else(|| interface.words()))
        .collect();
    let text = words.join(" · ");
    Some(derived(DerivedRow {
        kind: "function",
        name: "sockets",
        label: text!("field-function-derived-sockets").into(),
        partner: None,
        category: Category::Other,
        ty: FieldType::Text,
        value: RowValue::One {
            json: Value::from(words),
            text,
        },
        provenance: Provenance::Derived {
            via: text!("via-part"),
        },
        actions: Vec::new(),
    }))
}

/// A bus port's address row in words, as reports print it (`ew_derive::net_address_text`): `TBD` for the
/// open item, nothing for a port without an address, `3`, `cpx-1 192.168.0.10`, `pos 2 alias 1001`, `port 3`.
///
/// The row is named by what the address is on its bus: the device name and IP on PROFINET, the station address on
/// PROFIBUS.
pub(super) fn bus_address_in_words(built: &mut [Built]) {
    let bus = built
        .iter()
        .find(|b| b.row.path == "bus_port.bus")
        .and_then(|b| match &b.row.value {
            RowValue::One { json, .. } => json.as_str().map(str::to_owned),
            _ => None,
        });
    for b in built.iter_mut().filter(|b| b.row.path == "bus_port.address") {
        if let RowValue::One { json, text } = &mut b.row.value
            && let Ok(address) = serde_json::from_value::<ew_schema::AddrValue>(json.clone())
        {
            *text = ew_derive::bus_address(&address).unwrap_or_default();
        }
        match bus.as_deref() {
            Some("profinet") => b.row.label = text!("props-address-profinet").into(),
            Some("profibus_dp") => b.row.label = text!("props-address-profibus").into(),
            _ => {}
        }
    }
}

impl Session {
    /// The text key of the form in which the address of the bus port function `function` is typed, by its bus:
    /// `hint-address-profibus`,
    /// `-profinet`, `-ethercat`, `-io-link`, else `hint-address-other`; `None` for a function without a bus port.
    pub fn bus_address_form(&self, function: Uuid) -> Option<&'static str> {
        let q = self.query();
        let port = q.functions().get(Id::from_uuid(function))?.bus_port.clone()?;
        Some(match port.bus {
            ew_schema::BusSystem::ProfibusDp => "hint-address-profibus",
            ew_schema::BusSystem::Profinet => "hint-address-profinet",
            ew_schema::BusSystem::EtherCat => "hint-address-ethercat",
            ew_schema::BusSystem::IoLink => "hint-address-io-link",
            _ => "hint-address-other",
        })
    }

    /// What Next free address on the Address row of the bus port function `function` sets, as the row takes it: its
    /// next free station address ([`crate::checks::rules::bus::next_free_address`], the rule by which EW-BUS-001's
    /// quick fix gives an open port one), whatever it holds now; `None` for a port of a bus without station numbers
    /// or a range without a free address.
    pub fn next_free_address(&self, function: Uuid) -> Option<ew_schema::AddrValue> {
        let q = self.query();
        let address = crate::checks::rules::bus::next_free_address(&q, Id::from_uuid(function))?;
        Some(ew_schema::AddrValue::Value(ew_schema::NetAddress::Profibus(
            address,
        )))
    }
}

/// A bus port's address as its row shows it (`bus_address_in_words`), read back: `TBD`, nothing (no
/// address), a number (a PROFIBUS station address), `port <n>` (an IO-Link port), `pos <n>` and `alias <n>` (EtherCAT),
/// else a PROFINET device name with its IPv4 address and, after `mask` and `gateway`, those; `None` for a JSON object,
/// the field's own form, parsed as before.
pub(super) fn bus_address_input(text: &str) -> Option<Result<ParsedInput, InputError>> {
    let t = text.trim();
    if t.starts_with('{') || t.starts_with('"') {
        return None;
    }
    let done = |value: Value| {
        Some(Ok(ParsedInput {
            value,
            notes: Vec::new(),
        }))
    };
    let bad = || Some(Err(InputError::Invalid(text!("refusal-input-bus-address", t))));
    if t.is_empty() {
        return done(Value::String("not_applicable".to_owned()));
    }
    if t.eq_ignore_ascii_case("tbd") {
        return done(Value::String("tbd".to_owned()));
    }
    if let Ok(n) = t.parse::<u8>() {
        return done(serde_json::json!({"value": {"profibus": n}}));
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    let number = |w: Option<&&str>| w.and_then(|w| w.parse::<u16>().ok());
    match words.as_slice() {
        ["port", n] => {
            return match n.parse::<u8>() {
                Ok(n) => done(serde_json::json!({"value": {"io_link_port": n}})),
                Err(_) => bad(),
            };
        }
        [first, ..] if *first == "pos" || *first == "alias" => {
            let (mut position, mut alias) = (None, None);
            for pair in words.chunks(2) {
                match pair {
                    ["pos", _] if position.is_none() => position = number(pair.get(1)),
                    ["alias", _] if alias.is_none() => alias = number(pair.get(1)),
                    _ => return bad(),
                }
                if position.is_none() && alias.is_none() {
                    return bad();
                }
            }
            let mut e = serde_json::Map::new();
            if let Some(p) = position {
                e.insert("position".into(), p.into());
            }
            if let Some(a) = alias {
                e.insert("alias".into(), a.into());
            }
            return done(serde_json::json!({"value": {"ethercat": e}}));
        }
        _ => {}
    }
    // A PROFINET device name, its IPv4 address, then `mask <ip>` and `gateway <ip>`.
    let Ok(name) = ew_mltext::Ident::from_input(words[0]) else {
        return bad();
    };
    let mut p = serde_json::Map::new();
    p.insert("name".into(), Value::String(name.as_str().to_owned()));
    let mut rest = words[1..].iter().copied();
    while let Some(w) = rest.next() {
        let (member, ip) = match w {
            "mask" => ("mask", rest.next()),
            "gateway" => ("gateway", rest.next()),
            other => ("ip", Some(other)),
        };
        let Some(ip) = ip.and_then(|s| s.parse::<std::net::Ipv4Addr>().ok()) else {
            return bad();
        };
        if p.contains_key(member) {
            return bad();
        }
        p.insert(member.into(), Value::String(ip.to_string()));
    }
    done(serde_json::json!({"value": {"profinet": p}}))
}

/// A bus line's end as the bus lists name it: the port's device tag and its interface (`-101A1:DP`), another function
/// by its first connection point.
pub(crate) fn port_words(q: &Q, f: Id<ew_schema::Function>) -> String {
    match q
        .functions()
        .get(f)
        .and_then(|x| Some((x.device?, x.bus_port.as_ref()?.interface.clone())))
    {
        Some((d, interface)) => format!("{}:{interface}", device_tag_text(q, d)),
        None => function_label(q, f),
    }
}

/// The rows of bus lines (doc 10 §2.7): the cable that carries them (its tag) and the plugs at their ends (`-101A1:DP:
/// EW-GEN-PLG-1 · -300A1:DP: none`). Editing either opens the Cable form of the selected lines (`bus.cable`). None
/// when a target is no bus line.
pub(super) fn bus_line_rows(q: &Q, cx: &SheetCx<'_>, conns: &[Id<Connection>]) -> Vec<Built> {
    let lines: Vec<(std::sync::Arc<Connection>, ew_schema::BusLine)> = conns
        .iter()
        .filter_map(|c| {
            let conn = q.connections().get(*c)?.clone();
            match &conn.kind {
                ew_schema::ConnectionKind::Bus(l) => {
                    let l = l.clone();
                    Some((conn, l))
                }
                _ => None,
            }
        })
        .collect();
    if lines.is_empty() || lines.len() != conns.len() {
        return Vec::new();
    }
    // No cable or plug reads as a dash, in every language.
    let none = "\u{2014}".to_owned();
    let end = |e: &ew_schema::Endpoint, plug: &Option<Box<ew_schema::BusPlug>>| {
        let at = match e {
            ew_schema::Endpoint::Cp(f, _) => port_words(q, *f),
            _ => String::new(),
        };
        let part = plug
            .as_ref()
            .and_then(|p| ew_derive::printed_part(q, &p.part))
            .map_or_else(|| none.clone(), |p| p.item.part_number.to_string());
        format!("{at}: {part}")
    };
    let mut cable_per = Vec::new();
    let mut plug_per = Vec::new();
    for (conn, line) in &lines {
        let cable = line.cable.map_or_else(|| none.clone(), |c| device_tag_text(q, c));
        cable_per.push((Some(Value::String(cable)), Provenance::Authored));
        let plugs = format!(
            "{} \u{b7} {}",
            end(&conn.a, &line.plug_a),
            end(&conn.b, &line.plug_b)
        );
        plug_per.push((Some(Value::String(plugs)), Provenance::Authored));
    }
    let route = || EditRoute::Command {
        command: "bus.cable".to_owned(),
    };
    let row = |name: &str, label: crate::Text, per| {
        let (value, provenance) = merge(cx, &FieldType::Text, per);
        derived(DerivedRow {
            kind: "connection",
            name,
            label: label.into(),
            partner: Some((&format!("derived.{name}"), route(), false)),
            category: Category::Part,
            ty: FieldType::Text,
            value,
            provenance,
            actions: vec![RowAction::Edit],
        })
    };
    vec![
        row(
            "bus_cable",
            text!("field-connection-derived-bus-cable"),
            cable_per,
        ),
        row("bus_plugs", text!("field-connection-derived-bus-plugs"), plug_per),
    ]
}
