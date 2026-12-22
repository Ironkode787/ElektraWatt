// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The duty of a fluid device (doc 11 §5.7 rules 1, 16 and 17): `fields.set` of `duty.cycles`, `duty.load` and
//! `duty.speed` on an actuator and of `duty.set_pressure` on a pressure regulator, each a number in its unit or `null`
//! to clear, refused whole and in words. The one place of what each
//! member takes, which the window's cell and field read before they send it.

use ew_ids::Id;
use ew_l10n::Text;
use ew_schema::{AnyId, Device, Duty};
use ew_units::Dec3;
use serde_json::Value;

use crate::command::Command;
use crate::error::CmdError;
use crate::tx::TxBuilder;

/// The members of a duty with the unit each is typed in, which may follow the number ("400 N").
pub const DUTY: [(&str, &str); 4] = [
    ("cycles", "/min"),
    ("load", "N"),
    ("speed", "mm/s"),
    (SET_PRESSURE, "bar"),
];

/// The member a pressure regulator takes; the others are an actuator's.
const SET_PRESSURE: &str = "set_pressure";

/// Whether the duty member `member` belongs to `device`: the set pressure to a pressure regulator or a service unit,
/// the others to an actuator.
pub fn takes_duty(q: &ew_derive::Q, device: Id<Device>, member: &str) -> bool {
    if member == SET_PRESSURE {
        ew_derive::is_regulator(q, device)
    } else {
        ew_derive::is_actuator(q, device)
    }
}

/// The refusal of a value the duty member `member` does not take (rule 17): the sentence said at its cell or field.
pub fn duty_refusal(member: &str) -> Text {
    match member {
        "cycles" => text!("refusal-duty-cycles"),
        "load" => text!("refusal-duty-load"),
        SET_PRESSURE => text!("refusal-duty-set-pressure"),
        _ => text!("refusal-duty-speed"),
    }
}

/// Whether the duty member `member` takes `v`: cycles per minute and a load of 0 or more, a speed and a set pressure above 0.
fn allows(member: &str, v: Dec3) -> bool {
    match member {
        "speed" | SET_PRESSURE => v.0 > 0,
        _ => v.0 >= 0,
    }
}

/// The value of the duty member `member` that `value` gives: `null` (or an empty text) clears it; a number, or a text
/// of a number with the member's unit after it ("400 N", a decimal comma read as the point); anything else, or a value
/// the member does not take, is refused with its sentence ([`duty_refusal`]).
pub fn duty_value(member: &str, value: &Value) -> Result<Option<Dec3>, Text> {
    let unit = DUTY.iter().find(|(m, _)| *m == member).map_or("", |(_, u)| *u);
    let text = match value {
        Value::Null => return Ok(None),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => return Err(duty_refusal(member)),
    };
    let typed = text.trim();
    if typed.is_empty() {
        return Ok(None);
    }
    let number = typed
        .strip_suffix(unit)
        .filter(|_| !unit.is_empty())
        .unwrap_or(typed);
    match Dec3::parse_lenient(number) {
        Ok(v) if allows(member, v) => Ok(Some(v)),
        _ => Err(duty_refusal(member)),
    }
}

/// `fields.set` of `duty.<member>` on device `t`: refused on a device the member does not belong to, and for a value it
/// does not take; the duty member written, the others kept, an empty duty removed.
pub(crate) fn set_duty(
    tx: &mut TxBuilder<'_>,
    t: AnyId,
    member: &str,
    value: &Value,
) -> Result<(), CmdError> {
    let id: Id<Device> = t.cast();
    let q = ew_derive::Q::new(tx.base_model());
    if !takes_duty(&q, id, member) {
        let device = crate::words::device(tx, id);
        return tx.reject(if member == SET_PRESSURE {
            text!("refusal-duty-not-regulator", device)
        } else {
            text!("refusal-duty-not-actuator", device)
        });
    }
    let v = duty_value(member, value)
        .map_err(|text| CmdError::invalid_params(crate::commands::SetFields::NAME, "/value", text))?;
    write_duty(tx, id, member, v)
}

/// Writes the duty member `member` of device `id` as `v`, the others kept, an empty duty removed; the caller has
/// checked both (`set_duty`, `valve.drive` on the actuator it makes).
pub(crate) fn write_duty(
    tx: &mut TxBuilder<'_>,
    id: Id<Device>,
    member: &str,
    v: Option<Dec3>,
) -> Result<(), CmdError> {
    tx.update::<Device>(id, |d| {
        let mut duty = d.duty.take().unwrap_or_default();
        match member {
            "cycles" => duty.cycles = v,
            "load" => duty.load = v,
            SET_PRESSURE => duty.set_pressure = v,
            _ => duty.speed = v,
        }
        d.duty = (duty != Duty::default()).then_some(duty);
    })
}
