// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! cabinet's sections of the describe text (ADR-0035 amendment 5, decision 5): the lines of its three cards (Route on a
//! panel page, Arrange and route, another cabinet for an enclosure's device), each a read of cabinet's lens that
//! `describe` calls where the section stood, so the order of the text cannot change.

use super::State;
use super::dialogs::CabinetOrigin;
use crate::describe::user;
use crate::key;
use crate::shell::whole::Area;
use crate::strings;

impl Area<State> {
    /// What cabinet's card `origin` adds to the card's line: its word, its lead and its rows (a Route card by group, an
    /// Arrange and route card with its figures); the part card adds its word to the line after it is written
    /// ([`Self::part_card_lines`]).
    pub(crate) fn describe_card_line(&self, origin: &CabinetOrigin, line: &mut String) {
        match origin {
            // A cabinet's Route card names its origin, its lead and its rows by group.
            CabinetOrigin::Route(c) => {
                line.push_str(&format!(" cabinet \"{}\"", user(&strings::render(&c.lead))));
                for g in c.columns().groups() {
                    if !g.heading.is_empty() {
                        line.push_str(&format!(" \"{}\"", user(&g.heading)));
                    }
                    for r in &g.rows {
                        line.push_str(&format!(" \"{}\"", user(&r.cells.join(" · "))));
                    }
                    if let Some(t) = &g.tick {
                        line.push_str(&format!(" \"{}\"", user(&t.words)));
                    }
                }
            }
            // The Arrange and route card names its origin, its lead, its figures and its rows.
            CabinetOrigin::Arrange(a) => {
                let said = |t: &ew_api::Text| strings::render(t);
                line.push_str(&format!(
                    " arrange \"{}\" \"{}\" \"{}\"",
                    user(&said(&a.lead)),
                    user(&said(&a.now)),
                    user(&said(&a.then))
                ));
                for r in a.parts.iter().chain(&a.wires) {
                    let tick = if r.ticked { "[x]" } else { "[ ]" };
                    line.push_str(&format!(
                        " {tick} \"{}\" \"{}\"",
                        user(&said(&r.name)),
                        user(&said(&r.words))
                    ));
                }
                for r in &a.left {
                    line.push_str(&format!(
                        " left \"{}\" \"{}\"",
                        user(&said(&r.name)),
                        user(&said(&r.words))
                    ));
                }
                for w in &a.ways {
                    line.push_str(&format!(" \"{}\"", user(&said(w))));
                }
            }
            CabinetOrigin::Part(_) => {}
        }
    }

    /// The lines the part card of `origin` adds after the card's line: its word on that line, the field diff, the devices,
    /// the BOM rows and a fork's note; nothing for another card.
    pub(crate) fn part_card_lines(&self, origin: &CabinetOrigin, lines: &mut Vec<String>) {
        if let CabinetOrigin::Part(p) = origin {
            if let Some(last) = lines.last_mut() {
                last.push_str(" part");
            }
            for (member, old, new) in &p.fields {
                lines.push(format!(
                    "  field \"{}\" \"{}\" \"{}\"",
                    user(&strings::render(member)),
                    user(&strings::render(old)),
                    user(&strings::render(new))
                ));
            }
            for d in &p.devices {
                lines.push(format!("  device \"{}\"", user(d)));
            }
            for r in &p.removed {
                lines.push(format!("  removed \"{}\"", user(&strings::render(r))));
            }
            for r in &p.added {
                lines.push(format!("  added \"{}\"", user(&strings::render(r))));
            }
            for r in &p.changed {
                lines.push(format!("  changed \"{}\"", user(&strings::render(r))));
            }
            for r in &p.lost {
                lines.push(format!("  lost \"{}\"", user(r)));
            }
            for r in &p.kept {
                lines.push(format!("  kept \"{}\"", user(r)));
            }
            for r in p.drawn.iter().chain(&p.boxes) {
                lines.push(format!("  box \"{}\"", user(&strings::render(r))));
            }
            if p.fork {
                lines.push(format!(
                    "  note \"{}\"",
                    strings::text(key!("part-edit-fork-note"))
                ));
            }
        }
    }
}
