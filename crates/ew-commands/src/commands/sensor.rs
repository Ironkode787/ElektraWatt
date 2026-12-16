// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cylinder sensors (doc 11 §3.4): the rules of a `senses` link that `device.link` and `fields.set` share.

use ew_l10n::TextArg;
use ew_schema::{DeviceLink, DeviceLinkKind, SensorPosition};

use crate::error::CmdError;
use crate::tx::TxBuilder;
use crate::words;

/// A sensor's position in words, in the reader's language ("retracted", "intermediate 2").
pub(crate) fn position_words(at: &SensorPosition) -> TextArg {
    ew_derive::text::sensor_position(at).into()
}

/// The rules of a device link's position (doc 11 §3.4 rules 1 and 12), shared by `device.link` and `fields.set`: a
/// `senses` link names its position, an intermediate position counts from 1, a position belongs to a `senses` link
/// only, an actuator holds one sensor per position and a sensor is mounted once. `link` may be in the transaction
/// already (a field set on it): the other links are read without it.
pub(crate) fn check_link_position(tx: &TxBuilder<'_>, link: &DeviceLink) -> Result<(), CmdError> {
    if link.kind != DeviceLinkKind::Senses {
        return match link.at {
            Some(_) => tx.reject(text!("refusal-device-link-position-kind")),
            None => Ok(()),
        };
    }
    let Some(at) = &link.at else {
        return tx.reject(text!("refusal-device-link-no-position"));
    };
    if *at == SensorPosition::Intermediate(0) {
        return tx.reject(text!("refusal-device-link-intermediate"));
    }
    let others: Vec<_> = tx
        .iter::<DeviceLink>()
        .into_iter()
        .filter(|l| l.id != link.id && l.kind == DeviceLinkKind::Senses)
        .collect();
    if let Some(held) = others.iter().find(|l| l.to == link.to && l.at.as_ref() == Some(at)) {
        return tx.reject(text!(
            "refusal-sensor-position-held",
            words::device(tx, link.to),
            words::device(tx, held.from),
            position_words(at)
        ));
    }
    if let Some(mounted) = others.iter().find(|l| l.from == link.from) {
        return tx.reject(text!(
            "refusal-sensor-mounted",
            words::device(tx, link.from),
            words::device(tx, mounted.to)
        ));
    }
    Ok(())
}
