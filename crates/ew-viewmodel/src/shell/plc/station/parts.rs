// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! A valve terminal's parts changed by an entry of its station view or of its box on a page (doc 11 §3.2, *A terminal
//! over several pages*, rule 12): `fluid.parts`, one `valve_terminal.draw_parts` previewed in the Preview tab, its new
//! pages numbered as a card's further pages are ([`Whole::card_folios`]), its tubes kept through pairs of interruption
//! points; and each entry's state, greyed with rule 8's sentence where the command would refuse it.
//!
//! Not here: what each entry draws (`ew_api::Session::parts_change`, one layout rule); the entries themselves
//! (`actions/menu.rs`, `shell/context_menu.rs`).

use std::ops::Range;

use ew_api::commands::DrawParts;
use ew_api::output::{PartsChange, Uuid};
use serde_json::{Map, Value, json};

use crate::actions::{ActionItem, MenuEntry, Submenu};
use crate::key;
use crate::shell::bulk::uint_param;
use crate::shell::plc::State;
use crate::shell::whole::{Area, Whole};
use crate::shell::{Outcome, failed, string_param};
use crate::strings;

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

impl Whole {
    /// The command `change` draws on valve terminal `terminal` (rule 12): its new pages, one run of parts (the parts a
    /// cut flows onto, or a part moved to a new page), numbered by a card's rule after the page of the part before (the
    /// first part's: after its own page), its tubes to what stays behind kept through pairs of the first part's page's
    /// interruption points; else why not, in words: rule 8's sentence, or a card's when the section has no free number
    /// for each new page.
    pub(crate) fn parts_command(
        &self,
        terminal: Uuid,
        change: &PartsChange,
    ) -> Option<Result<DrawParts, String>> {
        let session = self.project_session()?;
        let mut cmd = match session.parts_change(terminal, change)? {
            Ok(cmd) => cmd,
            Err(words) => return Some(Err(crate::shell::text_words(&words))),
        };
        if let Some(start) = cmd.parts.iter().position(|p| p.page.is_none()) {
            let fresh = cmd.parts[start..].iter().take_while(|p| p.page.is_none()).count();
            let after = match cmd.parts[..start].iter().rev().find_map(|p| p.page) {
                Some(page) => Some(page.as_uuid()),
                None => session
                    .rack_view(terminal)
                    .and_then(|v| v.parts.first().map(|p| p.page)),
            };
            let tag = session.device_tag(terminal).unwrap_or_default();
            let folios = match self.card_folios(after, fresh, &tag) {
                Ok(folios) => folios,
                Err(words) => return Some(Err(words)),
            };
            for (part, folio) in cmd.parts[start..start + fresh].iter_mut().zip(folios) {
                part.number = folio.parse().ok();
            }
        }
        let rows = self.page_rows();
        let first = cmd.parts.iter().find_map(|p| p.page).map(|p| p.as_uuid());
        let folio = first
            .and_then(|page| rows.into_iter().find(|r| r.id == page))
            .map(|r| r.folio.clone());
        cmd.keep = folio.and_then(|f| crate::shell::copies::fluid_keep(session, &f));
        Some(Ok(cmd))
    }

    /// What Apply of a card of `valve_terminal.draw_parts` did, as its toast (rule 7): the card's, "-201K1 is drawn on
    /// 201–204."; `None` for another card.
    pub(in crate::shell) fn parts_toast(&self, card: &crate::properties::Card) -> Option<String> {
        let Ok(Some(cmd)) = card.edit.command.parse::<DrawParts>() else {
            return None;
        };
        let rows = self.page_rows();
        let on: Vec<String> = (cmd.parts.iter())
            .filter_map(|p| match p.page {
                Some(page) => rows
                    .iter()
                    .find(|r| r.id == page.as_uuid())
                    .map(|r| r.folio.clone()),
                None => p.number.map(|n| n.to_string()),
            })
            .collect();
        Some(self.card_drawn_on(cmd.terminal.as_uuid(), &on))
    }

    /// One entry of rule 12 on valve terminal `terminal`: `fluid.parts` doing `change`, labelled `label`, greyed with
    /// why its command would be refused ([`Self::parts_command`]); `None` where the change does not apply.
    pub(crate) fn parts_entry(
        &self,
        terminal: Uuid,
        change: PartsChange,
        label: String,
    ) -> Option<ActionItem> {
        let state = self.parts_command(terminal, &change)?;
        let one = |c: usize| json!(c + 1);
        let mut params = json!({ "terminal": terminal.to_string() });
        let (op, first, last) = match &change {
            PartsChange::Start(c) => ("start", Some(one(*c)), None),
            PartsChange::ToNext(r) => ("next", Some(one(r.start)), Some(json!(r.end))),
            PartsChange::ToBefore(r) => ("before", Some(one(r.start)), Some(json!(r.end))),
            PartsChange::ToPage(c, page) => {
                if let Some(page) = page {
                    params["page"] = json!(page.to_string());
                }
                ("page", Some(one(*c)), None)
            }
            PartsChange::Join => ("join", None, None),
        };
        params["op"] = json!(op);
        if let Some(first) = first {
            params["first"] = first;
        }
        if let Some(last) = last {
            params["last"] = last;
        }
        let mut item = self.aimed("fluid.parts", params, label)?;
        // The reason stands alone under the entry: it starts with a capital.
        if let Err(words) = state {
            item.enabled = false;
            item.reason = Some(strings::sentence_start(&words).into_owned());
        }
        Some(item)
    }

    /// The cut entries of rule 12 on the cells `cells` (0-based) of valve terminal `terminal`, which (`before`,
    /// `after`) begin a part after another and end a part before another: Move to the part before, Move to the next
    /// part. A position's row menu in the station view and a cut cell's on a page hold them.
    pub(crate) fn cut_entries(
        &self,
        terminal: Uuid,
        (before, after): (bool, bool),
        cells: &Range<usize>,
    ) -> Vec<ActionItem> {
        let mut out = Vec::new();
        if before {
            let label = strings::text(key!("rack-parts-to-before")).to_owned();
            out.extend(self.parts_entry(terminal, PartsChange::ToBefore(cells.clone()), label));
        }
        if after {
            let label = strings::text(key!("rack-parts-to-next")).to_owned();
            out.extend(self.parts_entry(terminal, PartsChange::ToNext(cells.clone()), label));
        }
        out
    }

    /// Rule 12's entries on the station view's position or range of positions `cells` (0-based) of valve terminal
    /// `terminal` drawn as its positions in the parts `parts` (each part's cells, in order; one part for a terminal in
    /// one box): Start a part here on a position that does not begin its part, the cut entries
    /// ([`Self::cut_entries`]), and Move part to page, a list of the fluid pages that hold no part of it
    /// (`ew_api::Session::part_pages`) and a new page after the page of the part before (the first part's: its own).
    pub(crate) fn part_entries(
        &self,
        terminal: Uuid,
        parts: &[ew_api::output::RackPart],
        cells: &Range<usize>,
    ) -> Vec<MenuEntry> {
        let ranges: Vec<Range<usize>> = parts.iter().map(|p| p.cells.clone()).collect();
        let Some(part) = ranges.iter().position(|r| r.contains(&cells.start)) else {
            return Vec::new();
        };
        if !ranges[part].contains(&cells.end.saturating_sub(1)) {
            return Vec::new();
        }
        let mut out = Vec::new();
        if cells.start != ranges[part].start {
            let label = strings::text(key!("rack-parts-start")).to_owned();
            out.extend(
                self.parts_entry(terminal, PartsChange::Start(cells.start), label)
                    .map(MenuEntry::Item),
            );
        }
        let cuts = (
            part > 0 && cells.start == ranges[part].start,
            part + 1 < ranges.len() && cells.end == ranges[part].end,
        );
        out.extend(
            self.cut_entries(terminal, cuts, cells)
                .into_iter()
                .map(MenuEntry::Item),
        );
        let Some(session) = self.project_session() else {
            return out;
        };
        let mut items: Vec<ActionItem> = session
            .part_pages(terminal, cells.start)
            .into_iter()
            .filter_map(|(page, folio)| {
                let label = strings::format(key!("rack-page"), &[&folio]);
                self.parts_entry(terminal, PartsChange::ToPage(cells.start, Some(page)), label)
            })
            .collect();
        let before = parts
            .get(part.saturating_sub(1))
            .map(|p| p.folio.clone())
            .unwrap_or_default();
        let label = strings::format(key!("rack-parts-new-page"), &[&before]);
        items.extend(self.parts_entry(terminal, PartsChange::ToPage(cells.start, None), label));
        if !items.is_empty() {
            out.push(MenuEntry::Submenu {
                submenu: Submenu::PartPages,
                label: strings::text(key!("rack-parts-to-page")).to_owned(),
                items,
            });
        }
        out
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
