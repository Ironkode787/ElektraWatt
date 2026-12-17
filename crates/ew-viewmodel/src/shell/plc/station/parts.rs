// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! `fluid.parts`, the action of an entry that changes a valve terminal's parts in its station view or on its box on a
//! page (doc 11 §3.2, *A terminal over several pages*, rule 12): one `valve_terminal.draw_parts` previewed in the
//! Preview tab, refused in words where the command would refuse it.
//!
//! Not here: the command an entry draws and the entries themselves (`shell/terminal_parts.rs`); the menus that hold
//! them (`actions/menu.rs`, `shell/context_menu.rs`).

use ew_api::output::{PartsChange, Uuid};
use serde_json::{Map, Value};

use crate::key;
use crate::shell::bulk::uint_param;
use crate::shell::plc::State;
use crate::shell::whole::Area;
use crate::shell::{Outcome, failed, string_param};

/// A reference parameter `name`: `Ok(None)` when absent, else the parameter's error.
fn ref_param(p: &Map<String, Value>, name: &str) -> Result<Option<Uuid>, Outcome> {
    match p.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_str().and_then(|s| s.parse::<Uuid>().ok()) {
            Some(id) => Ok(Some(id)),
            None => Err(failed(key!("error-bad-param"), &[name])),
        },
    }
}

impl Area<State> {
    /// `fluid.parts {terminal, op, first?, last?, page?}`: an entry of rule 12 on valve terminal `terminal`, whose
    /// positions `first` to `last` (from 1, as the terminal's cells are counted; `last` absent: `first` alone) it acts
    /// on: `start` Start a part here, `next` Move to the next part, `before` Move to the part before, `page` Move part
    /// to page (`page` absent: a new page), `join` Join the drawing. Previewed in the Preview tab, Apply one undo step;
    /// refused in words where the command would refuse it.
    pub(crate) fn act_fluid_parts(&mut self, p: &Map<String, Value>) -> Outcome {
        let terminal = match ref_param(p, "terminal") {
            Ok(Some(t)) => t,
            Ok(None) => return failed(key!("error-missing-param"), &["terminal"]),
            Err(e) => return e,
        };
        let op = match string_param(p, "op") {
            Ok(Some(op)) => op.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["op"]),
            Err(e) => return e,
        };
        let (first, last) = match (uint_param(p, "first"), uint_param(p, "last")) {
            (Ok(first), Ok(last)) => (first, last),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let page = match ref_param(p, "page") {
            Ok(page) => page,
            Err(e) => return e,
        };
        let cell = first.and_then(|f| usize::try_from(f).ok()?.checked_sub(1));
        let cells = cell.map(|c| {
            c..last
                .and_then(|l| usize::try_from(l).ok())
                .unwrap_or(c + 1)
                .max(c + 1)
        });
        let change = match (op.as_str(), cell, cells) {
            ("start", Some(c), _) => PartsChange::Start(c),
            ("next", _, Some(r)) => PartsChange::ToNext(r),
            ("before", _, Some(r)) => PartsChange::ToBefore(r),
            ("page", Some(c), _) => PartsChange::ToPage(c, page),
            ("join", ..) => PartsChange::Join,
            ("start" | "next" | "before" | "page", ..) => {
                return failed(key!("error-missing-param"), &["first"]);
            }
            _ => return failed(key!("error-bad-param"), &["op"]),
        };
        match self.parts_command(terminal, &change) {
            Some(Ok(cmd)) => self.preview_bulk(&cmd),
            Some(Err(words)) => Outcome::Failed { message: words },
            None => failed(key!("error-bad-param"), &["first"]),
        }
    }
}
