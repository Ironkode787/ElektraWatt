// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The paste tool: a parsed fragment floats at the snapped grid point under the pointer or
//! the grid cursor and is pasted with one `edit.paste`.
//!
//! State `floating` (not sticky). `PointerMove` or `CursorMove` → `Transient`: one ghost rectangle per ghost entry of
//! the fragment, its middle at the point (moved in to stand two grid steps inside the frame's drawing area where it
//! fits, its symbols' numbers clear of the frame) and its anchor snapped to the grid (never to a connection point:
//! `snap_grid`; Duplicate starts with the anchor at its point, Paste in place with the anchor where the copy's was), a
//! label `paste <n> records` with the dropped connections, and after a preview the predicted tags; where a part of it
//! would lie outside the frame's drawing area (a free text or graphic: outside the sheet) the label says so and `Press`
//! or `Activate` is refused with that reason (a paste ended off the sheet and
//! nothing said so); the host floats it at the pointer (else the view's middle) as soon as it is armed, so the ghost
//! shows before the first move; `Dwell` of 80 ms and more →
//! `Preview(edit.paste {page, at, fragment})` (the semantic ghost: the derived diff's tags); `Press` or `Activate` →
//! `Commit`, after which the host returns to Select with the pasted representations selected; `Escape` answers
//! nothing, so the Escape chain ends the tool (the revision is unchanged). The tool reads no `Session`: the fragment was
//! parsed once by the action that armed it, which also gives the strips its terminals can go on with
//! ([`PasteTool::on_strips`]); `Key(OtherStrip)` (S) → `Transient`: they go on with them or take a new one.

use std::sync::Arc;

use ew_api::AnyCommand;
use ew_api::window::ParsedFragment;
use serde_json::json;

use super::{
    Anchor, Button, CanvasEvent, DynCommand, Ghost, Overlay, OverlayItem, PREVIEW_DWELL_MS, PreviewInfo,
    Tool, ToolCx, ToolKey, ToolOutput, rect_of,
};
use crate::key;
use crate::strings;
use ew_api::commands::PasteFragment;
use ew_api::output::GoesOn;

/// The paste tool.
pub struct PasteTool {
    /// The fragment, as `parse_fragment` read it.
    fragment: Arc<ParsedFragment>,
    /// The connections the copy dropped (0 for a fragment from elsewhere).
    dropped: usize,
    /// The snapped anchor: (sheet nm, page nm), `None` before the first pointer or cursor move.
    at: Option<((i64, i64), (i64, i64))>,
    /// The tags the last accepted preview predicts (the derived diff's new tags), for the label.
    tags: Vec<String>,
    /// What the last accepted preview says the paste does besides (`Outcome::notices`: the wires it removes with the
    /// devices it brings back), for the label.
    notices: Vec<String>,
    /// What the last accepted preview puts on the page (symbols, wires, other items), for the label; before one, the
    /// fragment's own counts.
    put_down: Option<(usize, usize, usize)>,
    /// The overlay of the last move, whose label a preview completes.
    last: Overlay,
    /// The held copies of another version the paste uses as the project holds them (`edit.paste`'s `adapt`); empty for a plain paste.
    adapt: Vec<ew_api::output::Uuid>,
    /// The strips the block's terminals can go on with (doc 08 §6.11); `None` where they always take a new one.
    goes_on: Option<GoesOn>,
    /// Whether they go on with them: proposed where the page draws a terminal of theirs, and changed with S.
    going_on: bool,
    /// The key that changes it, as the person has it.
    strip_key: String,
}

impl PasteTool {
    /// A tool floating `fragment`.
    pub fn new(fragment: Arc<ParsedFragment>, dropped: usize) -> PasteTool {
        PasteTool {
            fragment,
            dropped,
            at: None,
            tags: Vec::new(),
            notices: Vec::new(),
            put_down: None,
            last: Overlay::default(),
            adapt: Vec::new(),
            goes_on: None,
            going_on: false,
            strip_key: String::new(),
        }
    }

    /// The tool with the strips the block's terminals can go on with, as the page proposes it.
    #[must_use]
    pub fn on_strips(mut self, goes_on: Option<GoesOn>, key: String) -> PasteTool {
        self.going_on = goes_on.as_ref().is_some_and(|g| g.here);
        self.goes_on = goes_on;
        self.strip_key = key;
        self
    }

    /// The tool pasting with `adapt` (Use the project's copy).
    #[must_use]
    pub fn adapting(mut self, adapt: Vec<ew_api::output::Uuid>) -> PasteTool {
        self.adapt = adapt;
        self
    }

    /// The fragment's record count.
    pub fn records(&self) -> usize {
        self.fragment.records
    }

    /// Moves the ghost's anchor to the page point `page` (duplicate's start, two grid steps right and down of the
    /// copied anchor), snapped to the grid.
    pub fn start_at(&mut self, page: (i64, i64), cx: &ToolCx<'_>) -> ToolOutput {
        self.anchor_at(cx.snapper.page_to_sheet(page), cx)
    }

    /// The fragment floated with its middle at the sheet point `at` (the host's first ghost).
    pub fn float_at(&mut self, at: (i64, i64), cx: &ToolCx<'_>) -> ToolOutput {
        self.moved(at, cx)
    }

    /// The fragment with its anchor where the copy's anchor was: the same page coordinates (Paste in place), snapped
    /// to the page's grid.
    pub fn in_place(&mut self, cx: &ToolCx<'_>) -> ToolOutput {
        self.start_at(self.fragment.anchor, cx)
    }

    /// Whether a part of the fragment at its anchor lies outside the frame's drawing area (`area::drawing_area`): a free
    /// text or graphic (the fragment's `free`) only where it would leave the sheet, since the Text tool puts texts in the
    /// frame's bands too.
    fn outside(&self, cx: &ToolCx<'_>) -> bool {
        let (Some((_, page)), Some(area)) = (self.at, super::area::drawing_area(cx.page)) else {
            return false;
        };
        let [fixed, free] = self.corners();
        !super::area::stands_inside(area, page, &fixed)
            || !super::area::stands_inside(super::wire::drawing_area(cx), page, &free)
    }

    /// The corners of the fragment's ghost rectangles relative to its anchor (page nm): those of its symbols, wires and
    /// boxes, and those of its free texts and graphics.
    fn corners(&self) -> [Vec<(i64, i64)>; 2] {
        let (mut fixed, mut free) = (Vec::new(), Vec::new());
        for (i, g) in self.fragment.ghost.iter().enumerate() {
            let to = if self.fragment.free.contains(&i) {
                &mut free
            } else {
                &mut fixed
            };
            to.extend([(g[0], g[1]), (g[2], g[3])]);
        }
        [fixed, free]
    }

    /// The fragment's middle relative to its anchor (page nm): the centre of its ghost rectangles' bounds.
    fn middle(&self) -> (i64, i64) {
        let g = &self.fragment.ghost;
        let (Some(x0), Some(y0), Some(x1), Some(y1)) = (
            g.iter().map(|r| r[0].min(r[2])).min(),
            g.iter().map(|r| r[1].min(r[3])).min(),
            g.iter().map(|r| r[0].max(r[2])).max(),
            g.iter().map(|r| r[1].max(r[3])).max(),
        ) else {
            return (0, 0);
        };
        (x0 / 2 + x1 / 2, y0 / 2 + y1 / 2)
    }

    /// The pointer or the grid cursor at the sheet point `at`: the fragment floats with its middle there, snapped to
    /// the grid (it hung from its top-left corner, so a paste landed below and right of the click).
    fn moved(&mut self, at: (i64, i64), cx: &ToolCx<'_>) -> ToolOutput {
        let page = cx.snapper.sheet_to_page(at);
        let (mx, my) = self.middle();
        let anchor = self.inside((page.0.saturating_sub(mx), page.1.saturating_sub(my)), cx);
        self.anchor_at(cx.snapper.page_to_sheet(anchor), cx)
    }

    /// The anchor `anchor` (page nm) moved so that the block's symbols and wires stand two grid steps inside the
    /// frame's drawing area, their numbers clear of it, by the one rule of what a tool puts down
    /// (`area::fit_in_area`); a block larger than the area less those steps stays where it is, and is refused there
    /// when it does not stand inside the area.
    fn inside(&self, anchor: (i64, i64), cx: &ToolCx<'_>) -> (i64, i64) {
        let Some(area) = super::area::drawing_area(cx.page) else {
            return anchor;
        };
        let step = cx.snapper.page_of_index(2).saturating_abs();
        let inset = [area[0] + step, area[1] + step, area[2] - step, area[3] - step];
        let grid = super::wire::PageGridMap::new(cx.page.tables.grid);
        super::area::fit_in_area(Some(inset), grid, anchor, &self.corners()[0]).unwrap_or(anchor)
    }

    /// The anchor at the sheet point `at`, snapped to the grid.
    fn anchor_at(&mut self, at: (i64, i64), cx: &ToolCx<'_>) -> ToolOutput {
        let s = cx.snapper.snap_grid(at);
        let next = Some((s.at_nm, s.page_nm));
        if next != self.at {
            self.tags.clear();
        }
        self.at = next;
        self.last = self.overlay(cx);
        ToolOutput::Transient(self.last.clone())
    }

    /// The ghost rectangles at the anchor and the label.
    fn overlay(&self, cx: &ToolCx<'_>) -> Overlay {
        let Some((sheet, page)) = self.at else {
            return Overlay::default();
        };
        let rects = self
            .fragment
            .ghost
            .iter()
            .map(|g| {
                let a = cx
                    .snapper
                    .page_to_sheet((page.0.saturating_add(g[0]), page.1.saturating_add(g[1])));
                let b = cx
                    .snapper
                    .page_to_sheet((page.0.saturating_add(g[2]), page.1.saturating_add(g[3])));
                rect_of(a, b)
            })
            .collect();
        Overlay::new(vec![
            OverlayItem::Ghost {
                rects,
                offset: (0, 0),
            },
            OverlayItem::Label {
                at: sheet,
                text: if self.outside(cx) {
                    format!(
                        "{} · {}",
                        self.label(),
                        strings::text(key!("label-paste-outside"))
                    )
                } else {
                    self.label()
                },
                anchor: Anchor::Beside,
            },
        ])
    }

    /// The label: `paste <n> records`, the dropped connections, the predicted tags, and the preview's notices (the wires
    /// a paste that brings cut devices back removes on another page).
    /// What the block holds and what it leaves out, in a person's words ("paste 21 records, 5 connections
    /// dropped"): "Paste 3 symbols and 4 wires; 2 wires left out: their other end was not copied". Symbols are the
    /// representations, wires the connections, other items the texts, graphics and boxes; the records behind them
    /// (devices, functions, junctions) are not counted.
    fn label(&self) -> String {
        let what = counts_words(self.put_down.unwrap_or_else(|| self.fragment.counts()));
        let mut text = strings::format(key!("label-paste"), &[&what]);
        if self.dropped > 0 {
            text.push_str(&strings::format_count(
                crate::count_key!("label-paste-dropped"),
                self.dropped,
            ));
        }
        let named =
            |t: &&String| !(self.goes_on.as_ref()).is_some_and(|g| self.going_on && g.terminals.contains(*t));
        let tags: Vec<&str> = self.tags.iter().filter(named).map(String::as_str).collect();
        if !tags.is_empty() {
            text.push_str(&format!(": {}", tags.join(", ")));
        }
        if let Some(g) = &self.goes_on {
            let words = if self.going_on {
                key!("label-paste-goes-on")
            } else {
                key!("label-paste-new-strip")
            };
            text.push_str(&format!(
                "; {}",
                strings::format(words, &[&g.words, &self.strip_key])
            ));
        }
        for n in &self.notices {
            text.push_str(&format!("; {n}"));
        }
        text
    }

    /// `edit.paste {page, at, fragment, adapt?, strips?}` at the anchor; `None` before the first move or without a page.
    fn command(&self, cx: &ToolCx<'_>) -> Option<Box<dyn DynCommand>> {
        let (_, at) = self.at?;
        let page = cx.page.tables.page;
        if page.is_nil() {
            return None;
        }
        let mut params =
            json!({"page": page.to_string(), "at": [at.0, at.1], "fragment": self.fragment.params});
        if !self.adapt.is_empty() {
            params["adapt"] = json!(self.adapt.iter().map(ToString::to_string).collect::<Vec<_>>());
        }
        if let Some(g) = self.goes_on.as_ref().filter(|_| self.going_on) {
            let on = |s: &ew_api::output::Uuid| json!({"strip": s.to_string(), "to": s.to_string()});
            params["strips"] = g.strips.iter().map(on).collect();
        }
        Some(Box::new(AnyCommand::named::<PasteFragment>(params)))
    }
}

impl Tool for PasteTool {
    fn name(&self) -> &'static str {
        "paste"
    }

    fn state(&self) -> &'static str {
        "floating"
    }

    fn on_event(&mut self, ev: &CanvasEvent, cx: &ToolCx<'_>) -> ToolOutput {
        match ev {
            CanvasEvent::PointerMove { at, .. } | CanvasEvent::CursorMove { at } => self.moved(*at, cx),
            CanvasEvent::Dwell { ms } if *ms >= PREVIEW_DWELL_MS => match self.command(cx) {
                Some(cmd) => ToolOutput::Preview(cmd),
                None => ToolOutput::None,
            },
            CanvasEvent::Press {
                at,
                button: Button::Primary,
                ..
            } => {
                let _ = self.moved(*at, cx);
                if self.outside(cx) {
                    return ToolOutput::Refused(key!("reason-paste-outside"));
                }
                self.command(cx).map_or(ToolOutput::None, ToolOutput::Commit)
            }
            CanvasEvent::Activate if self.outside(cx) => ToolOutput::Refused(key!("reason-paste-outside")),
            CanvasEvent::Activate => self.command(cx).map_or(ToolOutput::None, ToolOutput::Commit),
            CanvasEvent::Key(ToolKey::OtherStrip) if self.goes_on.is_some() => {
                self.going_on = !self.going_on;
                self.tags.clear();
                self.last = self.overlay(cx);
                ToolOutput::Transient(self.last.clone())
            }
            CanvasEvent::Key(ToolKey::OtherStrip) => ToolOutput::Refused(key!("reason-paste-no-strip")),
            _ => ToolOutput::None,
        }
    }

    fn follows(&self, cmd: &dyn super::DynCommand) -> super::Follows {
        let _ = cmd;
        // A paste brings back what a cut left unplaced and says what it did; a committed paste returns to Select with
        // the pasted representations selected.
        super::Follows {
            paste: true,
            retag: true,
            ..super::Follows::default()
        }
    }

    fn status_hint(&self) -> super::Hint {
        super::Hint::new(key!("hint-paste"), &[super::ENTER, super::ESCAPE])
    }

    fn ghost(&self) -> Option<Ghost> {
        Some(Ghost::Paste {
            records: self.fragment.records,
            at_nm: self.at.map(|(_, page)| page),
            dropped: self.dropped,
            words: self.label(),
        })
    }

    fn on_preview(&mut self, info: &PreviewInfo) -> Option<Overlay> {
        self.tags = predicted_tags(info);
        self.notices.clone_from(&info.notices);
        self.put_down = info.put_down;
        let label = self.label();
        for item in &mut self.last.items {
            if let OverlayItem::Label { text, .. } = item {
                text.clone_from(&label);
            }
        }
        (!self.last.is_empty()).then(|| self.last.clone())
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

/// What a block holds, in a person's words ("3 symbols and 2 wires", "17 symbols, 14 wires and 1 other item"): the one
/// wording of a paste's label and of the copy that made the block. A block with none of the three says "0 other items",
/// never an empty sentence.
pub(crate) fn counts_words((symbols, wires, other): (usize, usize, usize)) -> String {
    let counted = [
        (crate::count_key!("label-paste-symbols"), symbols),
        (crate::count_key!("label-paste-wires"), wires),
        (crate::count_key!("label-paste-other"), other),
    ];
    let mut parts: Vec<String> = counted
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(k, n)| strings::format_count(k, n))
        .collect();
    let last = parts
        .pop()
        .unwrap_or_else(|| strings::format_count(crate::count_key!("label-paste-other"), 0));
    match parts
        .into_iter()
        .reduce(|a, b| strings::format(key!("label-paste-list"), &[&a, &b]))
    {
        Some(first) => strings::format(key!("label-paste-and"), &[&first, &last]),
        None => last,
    }
}

/// The tags an accepted preview predicts, as the label lists them: in the tags' own natural order. The preview lists
/// them by device ID, and a pasted device's ID is new with every paste, so that order is not the same twice.
fn predicted_tags(info: &PreviewInfo) -> Vec<String> {
    if !info.ok {
        return Vec::new();
    }
    let mut tags: Vec<String> = info.tags.iter().map(|(_, after)| after.clone()).collect();
    tags.sort_by_cached_key(|t| ew_api::output::nav_natural_key(t));
    tags
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The label's tags do not follow the order the preview lists them in (the new devices' IDs), which differs from
    /// one paste to the next: whichever way the preview orders three pasted devices, the label reads the same.
    #[test]
    fn the_predicted_tags_read_the_same_whatever_order_the_preview_lists_them_in() {
        let info = |tags: &[&str]| PreviewInfo {
            ok: true,
            tags: tags.iter().map(|t| (String::new(), (*t).to_owned())).collect(),
            notices: Vec::new(),
            message: None,
            put_down: None,
        };
        let one = predicted_tags(&info(&["-1S1", "-1E1", "-1S2", "-1S10"]));
        let other = predicted_tags(&info(&["-1S10", "-1S2", "-1S1", "-1E1"]));
        assert_eq!(one, other);
        assert_eq!(one, ["-1E1", "-1S1", "-1S2", "-1S10"]);
        let refused = PreviewInfo {
            ok: false,
            ..info(&["-1S1"])
        };
        assert!(predicted_tags(&refused).is_empty());
    }

    /// A block of three kinds is named as a list with one "and", before the last: the copy's toast and the paste's label
    /// said "17 symbols and 14 wires and 1 other item".
    #[test]
    fn a_block_of_three_kinds_is_named_as_a_list() {
        assert_eq!(counts_words((17, 14, 1)), "17 symbols, 14 wires and 1 other item");
        assert_eq!(counts_words((3, 0, 2)), "3 symbols and 2 other items");
        assert_eq!(counts_words((0, 1, 0)), "1 wire");
        assert_eq!(counts_words((0, 0, 0)), "0 other items");
        assert!(strings::set_locale("nl"));
        assert_eq!(
            counts_words((17, 14, 1)),
            "17 symbolen, 14 draden en 1 ander element"
        );
        assert!(strings::set_locale("en"));
    }
}
