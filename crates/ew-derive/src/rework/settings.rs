// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a fitter sets on a device (doc 13 §3.5.3, Check setting): the device's own technical values, a regulator's set
//! pressure, the bus address of a port and its terminating resistor. A new device has a row for the last three where
//! they are set; its technical values are its part's to say.

use std::collections::BTreeSet;

use ew_ids::Id;
use ew_l10n::{Text, TextArg};
use ew_schema::{AddrValue, Device, Function, OnOff};

use super::{ReworkAction, ReworkChange, ReworkItem, ReworkSubject};
use crate::Q;

/// A value set on a device: its name, and its text where it has one.
struct Setting {
    name: Text,
    was: Option<TextArg>,
    is: Option<TextArg>,
}

/// The settings that changed between the two states, one row each, in the order of the devices' tags.
pub(super) fn setting_work(base: &Q, now: &Q) -> Vec<ReworkItem> {
    let mut devices: Vec<(ew_mltext::NaturalKey, Id<Device>)> = (now.devices().ids())
        .filter(|d| crate::is_fitted(now, *d))
        .map(|d| (ew_mltext::natural_key(&crate::short_tag(now, d)), d))
        .collect();
    devices.sort();
    let mut out = Vec::new();
    for (_, d) in devices {
        let kept = base.devices().get(d).is_some();
        let mut settings = Vec::new();
        if kept {
            technical(base, now, d, &mut settings);
        }
        settings.push(Setting {
            name: text!("rework-setting-set-pressure"),
            was: set_pressure(base, d),
            is: set_pressure(now, d),
        });
        ports(base, now, d, &mut settings);
        for s in settings.into_iter().filter(|s| s.was != s.is) {
            let side = |v: Option<TextArg>| v.unwrap_or_else(|| "\u{2014}".into());
            let t = text!("rework-setting", s.name, side(s.was), side(s.is));
            out.push(ReworkItem::new(
                ReworkAction::CheckSetting,
                ReworkSubject::Device(d),
                vec![ReworkChange::Layout(ReworkAction::CheckSetting, t)],
            ));
        }
    }
    out
}

/// The technical values set on the kept device `d` itself in either state, each as it holds there: the device's own, else
/// its part's.
fn technical(base: &Q, now: &Q, d: Id<Device>, out: &mut Vec<Setting>) {
    let own = |q: &Q| -> Vec<String> {
        let device = q.devices().get(d);
        (device.iter())
            .flat_map(|x| x.tech_data.iter().map(|t| t.key.as_str().to_owned()))
            .collect()
    };
    let keys: BTreeSet<String> = own(base).into_iter().chain(own(now)).collect();
    for key in keys {
        let value = |q: &Q| {
            crate::tech_value(q, d, &key)
                .and_then(|v| crate::part_text::tech_val_text(&v))
                .map(TextArg::Measured)
        };
        out.push(Setting {
            name: crate::part_fields::tech_word(&key),
            was: value(base),
            is: value(now),
        });
    }
}

/// The pressure a regulator is set to; `None` for another device, which keeps such a value unread.
fn set_pressure(q: &Q, d: Id<Device>) -> Option<TextArg> {
    let bar = q.devices().get(d)?.duty.as_ref()?.set_pressure?;
    crate::is_regulator(q, d).then(|| TextArg::Measured(format!("{bar} bar")))
}

/// The bus address and the terminating resistor of each bus port of `d`, named by its interface where it has several.
fn ports(base: &Q, now: &Q, d: Id<Device>, out: &mut Vec<Setting>) {
    let mut ports: Vec<Id<Function>> = now.idx().functions_of_device(d).collect();
    ports.retain(|f| now.functions().get(*f).is_some_and(|x| x.bus_port.is_some()));
    ports.sort();
    let several = ports.len() > 1;
    for f in ports {
        let at = now
            .functions()
            .get(f)
            .and_then(|x| Some(x.bus_port.as_ref()?.interface.to_string()));
        let name = |alone: Text, port: &dyn Fn(String) -> Text| match &at {
            Some(at) if several => port(at.clone()),
            _ => alone,
        };
        // An address still open is nothing to set.
        let address = |q: &Q| match &q.functions().get(f)?.bus_port.as_ref()?.address {
            AddrValue::Value(a) => crate::bus::net_address_text(a).map(TextArg::from),
            _ => None,
        };
        out.push(Setting {
            name: name(text!("rework-setting-bus-address"), &|at| {
                text!("rework-setting-bus-address-at", at)
            }),
            was: address(base),
            is: address(now),
        });
        let resistor = |q: &Q| match crate::bus::built_termination(q, f)? {
            OnOff::On => Some(text!("rework-setting-on").into()),
            OnOff::Off => Some(text!("rework-setting-off").into()),
            OnOff::Unknown(_) => None,
        };
        // Where no resistor is left, there is nothing to set: it went with its plug, whose row says so.
        if let Some(is) = resistor(now) {
            out.push(Setting {
                name: name(text!("rework-setting-termination"), &|at| {
                    text!("rework-setting-termination-at", at)
                }),
                was: resistor(base),
                is: Some(is),
            });
        }
    }
}
