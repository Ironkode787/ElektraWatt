// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The clipboard actions: copy, cut, paste, duplicate, copy tag list and the
//! headless clipboard.
//!
//! **Reads**: a copy is one `Session::copy_fragment`, a tag list one `Session::tag_list`, `edit.paste_clip`
//! one `parse_fragment`, duplicate one of each of the first and third, a cut one of each and the tags of the devices
//! it leaves unplaced; the paste tool's moves make no `Session` call,
//! a dwell that changes the anchor or the revision one `preview_with`.

use std::sync::Arc;

use ew_api::window::{CopiedFragment, FragmentError, parse_fragment};
use ew_dl::EntityRef;
use ew_units::{Grid, Nm};
use serde_json::{Map, Value};

use super::navigation::bump;
use super::said::Banner;
use super::{Mode, Outcome, ShellModel, failed, string_param};
use crate::clipboard::{ClipKind, ClipboardState, copy_refusal, fragment_words};
use crate::key;
use crate::properties::{Card, PasteChoice, PasteConflict, PendingEdit};
use crate::shell::CardOrigin;
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::strings;
use crate::tools::{PasteTool, PreviewRefusal, PreviewState, SelectionChange, ToolOutput, tool_named};
use ew_api::DerivedDiff;
use ew_api::commands::Command as _;
use ew_api::commands::PasteFragment;
use ew_api::output::Uuid;

impl Frame {
    /// The shell's clipboard.
    pub fn clipboard(&self) -> &ClipboardState {
        &self.clip
    }

    /// Why the page on show cannot take a paste, by its kind in the commands' words (`edit.paste` refuses the kind):
    /// `Nothing can be pasted on a title page`; `None` on a page that can.
    ///
    /// The list mirrors the command's two page-kind checks: the kinds whose list is empty in
    /// `crates/ew-commands/src/commands/device.rs`'s `allowed_rep_types` (the title page, panel layout, model view,
    /// external document and the generated TableOfContents/SectionDivider/Report), and the generated-page arm of
    /// `crates/ew-commands/src/commands/paste.rs`'s `PasteFragment::place` (`Report | TableOfContents |
    /// SectionDivider`). `tests/clipboard.rs` checks it against a real `edit.paste` dry run for every page kind the
    /// shell knows.
    pub fn paste_page_refusal(&self) -> Option<ew_api::Text> {
        use ew_api::PageType;
        let kind = &self.page_rows().get(self.page_index())?.kind;
        matches!(
            kind,
            PageType::TitlePage
                | PageType::Report
                | PageType::TableOfContents
                | PageType::SectionDivider
                | PageType::PanelLayout
                | PageType::ModelView
                | PageType::ExternalDocument
        )
        .then(|| strings::keyed(key!("reason-paste-page"), vec![ew_api::page_kind_words(kind)]))
    }

    /// The text a copy asked the window to put on the system clipboard, once (egui's `Context::copy_text`).
    pub fn take_clipboard_outbox(&mut self) -> Option<String> {
        self.clip.take_outbox()
    }
}

impl Whole {
    /// What a copy takes of the selection: each entity the page shown draws as itself, a device or a function (a
    /// `select.set` by tag) as its representations on the page shown, anything else as it is; in selection order
    /// without repeats.
    pub(super) fn copy_targets(&self) -> Vec<EntityRef> {
        let tables = self.canvas().map(|c| Arc::clone(&c.page().tables));
        let mut out: Vec<EntityRef> = Vec::new();
        for e in &self.tools.selection.items {
            let drawn: Vec<EntityRef> = match &tables {
                Some(t) if crate::tools::entity_kind(t, *e).is_none() => t
                    .reps
                    .iter()
                    .filter(|r| r.device == Some(e.0) || r.functions.contains(&e.0))
                    .map(|r| EntityRef(r.id))
                    .collect(),
                _ => Vec::new(),
            };
            let items = if drawn.is_empty() { vec![*e] } else { drawn };
            for x in items {
                if !out.contains(&x) {
                    out.push(x);
                }
            }
        }
        out
    }

    /// The selection as a fragment: one `copy_fragment` call; a refusal with the copy's reason.
    fn copy_selection(&mut self) -> Result<CopiedFragment, Outcome> {
        let ids: Vec<_> = self.copy_targets().iter().map(|e| e.0).collect();
        if ids.is_empty() {
            return Err(Outcome::refused(key!("reason-nothing-selected")));
        }
        let project = crate::shell::gated(&self.project)?;
        let copied = project.session.copy_fragment(&ids);
        bump(&self.calls, |c| c.copy_fragment += 1);
        copied.map_err(|e| Outcome::Refused {
            reason: copy_refusal(e).into(),
        })
    }
}

impl Frame {
    /// Writes `text` to the clipboard, and in the window to the system clipboard.
    fn write_clipboard(&mut self, text: String, kind: Option<ClipKind>, dropped: usize) {
        let gui = self.mode == Mode::Gui;
        self.clip.set(text, kind, dropped, gui);
    }
}

impl ShellModel {
    /// `edit.copy` (Ctrl+C): the selection's fragment to the clipboard.
    pub(crate) fn act_copy(&mut self) -> Outcome {
        let copied = or_return!(self.copy_selection());
        let records = copied.records;
        self.write_copied_fragment(copied);
        // Seen, not only heard: a copy changes nothing on the page, and its paste hangs on the pointer, over the
        // original where the pointer still stands; the toast says what was copied and how it is put down.
        let paste = crate::command_bar::key_name(self, "edit.paste_clip");
        self.notify_with(
            strings::format_counted(crate::count_key!("toast-copied"), records, &[&paste]),
            "copy",
            false,
        );
        Outcome::Done
    }
}

impl Frame {
    /// Publishes a prepared copy and announces its record count.
    fn write_copied_fragment(&mut self, copied: CopiedFragment) {
        let records = copied.records.to_string();
        self.write_clipboard(
            copied.text,
            Some(ClipKind::Fragment {
                records: copied.records,
                copies: copied.copies,
            }),
            copied.dropped_connections,
        );
        self.tools.announcement = Some(strings::format(key!("announce-copied"), &[&records]));
    }
}

impl ShellModel {
    /// `edit.cut` (Ctrl+X): copy, then `edit.delete` of the selection through `edit.delete_selection`'s path (one undo
    /// step), which takes the wires drawn to the cut symbols with them; its toast counts both. The clipboard keeps the
    /// fragment, and its paste brings the devices the cut left unplaced back, a move (`edit.paste` effect 8), with the
    /// wires between the cut items.
    pub(crate) fn act_cut(&mut self) -> Outcome {
        let copied = or_return!(self.copy_selection());
        if copied.incomplete_page_items > 0 {
            return Outcome::refused(key!("reason-cut-incomplete-items"));
        }
        // The tags of what the cut leaves unplaced, as they read before it: the paste that brings it back says how
        // they followed the page (doc 06 §3.6).
        let parsed = parse_fragment(&copied.text);
        bump(&self.calls, |c| c.parse_fragment += 1);
        self.tools.cut_tags = parsed
            .map(|f| match f.params["records"].as_array() {
                Some(records) => self.pasted_tags(records),
                None => Vec::new(),
            })
            .unwrap_or_default();
        self.write_copied_fragment(copied);
        let targets = self.copy_targets();
        // A device selected by tag is cut as the representations the copy took.
        if targets != self.tools.selection.items
            && self.tools.selection.apply(&SelectionChange::Replace(targets))
        {
            self.announce_selection();
        }
        self.delete_selection(true)
    }
}

impl Frame {
    /// `edit.copy_tags` (Edit ▸ Copy tag list): the tags of the selected devices as text (FR-UI-040).
    pub(crate) fn act_copy_tags(&mut self) -> Outcome {
        let ids: Vec<_> = self.tools.selection.items.iter().map(|e| e.0).collect();
        if ids.is_empty() {
            return Outcome::refused(key!("reason-nothing-selected"));
        }
        let project = or_return!(crate::shell::gated(&self.project));
        let text = project.session.tag_list(&ids);
        bump(&self.calls, |c| c.tag_list += 1);
        if text.is_empty() {
            return Outcome::refused(key!("reason-no-tags"));
        }
        self.write_clipboard(text, None, 0);
        Outcome::Done
    }

    /// `clipboard.text {text}` (headless): sets the clipboard as an external copy would.
    pub(crate) fn act_clipboard_text(&mut self, p: &Map<String, Value>) -> Outcome {
        match string_param(p, "text") {
            Ok(Some(t)) => {
                self.clip.set(t.to_owned(), None, 0, false);
                Outcome::Done
            }
            Ok(None) => failed(key!("error-missing-param"), &["text"]),
            Err(e) => e,
        }
    }
}

impl ShellModel {
    /// `edit.paste_clip {text?}` (Ctrl+V): the window passes its paste event's text, which becomes the clipboard's;
    /// headless the clipboard is read. One `parse_fragment`; a fragment arms the paste tool, plain text is refused
    /// (`reason-not-a-fragment`), any other error shows in the banner.
    pub(crate) fn act_paste_clip(&mut self, p: &Map<String, Value>) -> Outcome {
        let text = match string_param(p, "text") {
            Ok(Some(t)) => {
                // The window's Ctrl+V brings the system clipboard's text; when it is what this instance copied, the
                // clipboard keeps what the copy knew (its kind and the dropped connections, doc 06 §3.6 item 5).
                if self.clip.text() != Some(t) {
                    self.clip.set(t.to_owned(), None, 0, false);
                }
                t.to_owned()
            }
            Ok(None) => match self.clip.text() {
                Some(t) => t.to_owned(),
                None => {
                    return Outcome::refused(key!("reason-clipboard-empty"));
                }
            },
            Err(e) => return e,
        };
        let dropped = self.clip.dropped();
        self.arm_paste(text, dropped, &[])
    }

    /// Parses `text` (one `parse_fragment`) and arms the paste tool, with `adapt`. A fragment that
    /// carries another version of a held library copy that `adapt` does not name opens the paste choice card instead
    /// (one `Session::paste_versions`) and is refused with `reason-paste-versions` and the copies in the status bar; the
    /// window shows the card, a script answers it with `paste.resolve`. Plain text is refused (`reason-not-a-fragment`),
    /// any other error shows in the banner.
    pub(super) fn arm_paste(&mut self, text: String, dropped: usize, adapt: &[Uuid]) -> Outcome {
        let parsed = parse_fragment(&text);
        bump(&self.calls, |c| c.parse_fragment += 1);
        let f = match parsed {
            Ok(f) => f,
            Err(FragmentError::NotAFragment) => {
                return Outcome::refused(key!("reason-not-a-fragment"));
            }
            Err(e) => {
                return self.fail_banner(Banner::of(key!("banner-paste-refused"), &[&fragment_words(&e)]));
            }
        };
        let conflicts: Vec<ew_api::VersionConflict> = match &self.project {
            Some(project) => project
                .session
                .paste_versions(&f.params)
                .into_iter()
                .filter(|c| !adapt.contains(&c.copy))
                .collect(),
            None => Vec::new(),
        };
        if !conflicts.is_empty() {
            return self.open_paste_choice(text, dropped, &conflicts);
        }
        self.activate_tool(Box::new(
            PasteTool::new(Arc::new(f), dropped).adapting(adapt.to_vec()),
        ));
        // The block hangs on the pointer at once, else in the middle of the view (no ghost showed until the
        // pointer moved, and the click set the block down where the person did not expect it).
        let at = self.canvas().map(|c| {
            c.pointer().unwrap_or_else(|| {
                let [x0, y0, x1, y1] = c.view_nm();
                (x0 / 2 + x1 / 2, y0 / 2 + y1 / 2)
            })
        });
        if let Some(at) = at {
            let out = self
                .with_tool(|t, cx| {
                    t.as_any_mut()
                        .and_then(|a| a.downcast_mut::<PasteTool>())
                        .map(|p| p.float_at(at, cx))
                })
                .flatten();
            if let Some(ToolOutput::Transient(o)) = out {
                self.tools.overlay = o;
            }
        }
        Outcome::Done
    }
}

impl Frame {
    /// Opens the paste choice card for the copies `conflicts` and refuses the paste with
    /// `reason-paste-versions`, its list in the status bar.
    fn open_paste_choice(
        &mut self,
        text: String,
        dropped: usize,
        conflicts: &[ew_api::VersionConflict],
    ) -> Outcome {
        let Some(rev) = self.revision() else {
            return Outcome::refused(key!("reason-no-project"));
        };
        let class_word = |c: ew_api::ChangeClass| match c {
            ew_api::ChangeClass::Patch => "patch",
            ew_api::ChangeClass::Minor => "minor",
            ew_api::ChangeClass::Major => "major",
        };
        let choice = PasteChoice {
            text,
            dropped,
            conflicts: conflicts
                .iter()
                .map(|c| PasteConflict {
                    copy: c.copy,
                    title: c.title.clone(),
                    held: c.held.clone(),
                    pasted: c.pasted.clone(),
                    class: class_word(c.class),
                })
                .collect(),
            adapt: conflicts
                .iter()
                .any(|c| c.class == ew_api::ChangeClass::Major)
                .then_some(key!("reason-paste-adapt-major")),
            update: conflicts
                .iter()
                .any(|c| !c.newer)
                .then_some(key!("reason-paste-update-older")),
        };
        let list = conflicts
            .iter()
            .map(|c| c.title.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let message = strings::keyed(key!("reason-paste-versions"), vec![ew_api::TextArg::Plain(list)]);
        // The card holds the choice, not a command: the empty one stands in until Apply.
        let edit = PendingEdit::for_command(crate::properties::no_command());
        self.property_grid.card = Some(Card {
            preview: PreviewState {
                base_rev: rev,
                command: Value::Null,
                name: PasteFragment::NAME.to_owned(),
                result: Err(PreviewRefusal::shell(message)),
                derived: DerivedDiff::default(),
            },
            edit,
            targets: 0,
            changes: 0,
            reason: key!("reason-paste-versions"),
            origin: CardOrigin::PasteVersions(Box::new(choice)),
        });
        // The HUD's prompt follows the card ([`Frame::card_prompt`]), short, since the card
        // holds the choice; a stale tool notice must not stand over it.
        self.tools.notice = None;
        self.tools.notice_sticky = false;
        Outcome::refused(key!("reason-paste-versions"))
    }

    /// The prompt an open card of the paste choice puts in the HUD and the status hint in place of the tool's own:
    /// the choice card names the copies and points at the card; the update card that "Update the
    /// project's copy" opened says the paste follows its Apply. `None` for any other card or none.
    pub fn card_prompt(&self) -> Option<String> {
        match &self.property_grid.card()?.origin {
            CardOrigin::PasteVersions(choice) => {
                let list = choice
                    .conflicts
                    .iter()
                    .map(|c| c.title.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                let key = if choice.conflicts.len() == 1 {
                    key!("hud-paste-versions-one")
                } else {
                    key!("hud-paste-versions-many")
                };
                Some(strings::format(key, &[&list]))
            }
            CardOrigin::PasteUpdate { .. } => Some(strings::text(key!("hud-paste-update")).to_owned()),
            _ => None,
        }
    }
}

impl ShellModel {
    /// `paste.resolve {choice}` (the paste choice card's two buttons): `adapt` (Use the project's copy)
    /// closes the card and arms the paste tool with `adapt` naming the listed copies, so the paste is one `edit.paste`;
    /// `update` (Update the project's copy) opens the `library.update` card built from the fragment's documents
    /// (`Session::paste_update`), after whose Apply the shell arms the paste again (two commands, two undo steps). A
    /// disabled choice is refused with its reason.
    pub(crate) fn act_paste_resolve(&mut self, p: &Map<String, Value>) -> Outcome {
        let choice = match string_param(p, "choice") {
            Ok(Some(c)) => c.to_owned(),
            Ok(None) => return failed(key!("error-missing-param"), &["choice"]),
            Err(e) => return e,
        };
        let Some(CardOrigin::PasteVersions(pending)) = self.property_grid.card().map(|c| c.origin.clone())
        else {
            return Outcome::refused(key!("reason-no-paste-choice"));
        };
        match choice.as_str() {
            "adapt" => {
                if let Some(reason_key) = pending.adapt {
                    return Outcome::Refused {
                        reason: reason_key.into(),
                    };
                }
                self.property_grid.card = None;
                let adapt: Vec<Uuid> = pending.conflicts.iter().map(|c| c.copy).collect();
                self.arm_paste(pending.text, pending.dropped, &adapt)
            }
            "update" => {
                if let Some(reason_key) = pending.update {
                    return Outcome::Refused {
                        reason: reason_key.into(),
                    };
                }
                let plan = match parse_fragment(&pending.text) {
                    Ok(f) => {
                        bump(&self.calls, |c| c.parse_fragment += 1);
                        match &self.project {
                            Some(project) => project.session.paste_update(&f.params),
                            None => {
                                return Outcome::refused(key!("reason-no-project"));
                            }
                        }
                    }
                    Err(e) => return failed(key!("error-command"), &[&crate::clipboard::fragment_words(&e)]),
                };
                match plan {
                    Ok(plan) => {
                        self.property_grid.card = None;
                        self.preview_host_card_as(
                            &plan.command,
                            key!("reason-library-update"),
                            CardOrigin::PasteUpdate { text: pending.text },
                        )
                    }
                    Err(e) => super::parts::part_dialog::library_item_refusal(e),
                }
            }
            other => failed(key!("error-bad-param"), &[&format!("choice {other}")]),
        }
    }

    /// Apply on the `library.update` card of "Update the project's copy": the update commits as its own
    /// step (a stale card is previewed again, as every bulk card), then the pending paste is armed again.
    pub(super) fn apply_paste_update_card(&mut self, card: Card) -> Outcome {
        let CardOrigin::PasteUpdate { text } = &card.origin else {
            return self.apply_bulk_card(card);
        };
        let text = text.clone();
        let before = self.revision();
        let out = self.apply_bulk_card(card);
        if out == Outcome::Done && self.revision() != before {
            let dropped = self.clip.dropped();
            return self.arm_paste(text, dropped, &[]);
        }
        out
    }

    /// `edit.paste_in_place {text?}` (Edit ▸ Paste in place, doc 06 §3.6): the clipboard's block put down with its
    /// anchor where the copy's anchor was, as `edit.paste_clip` reads and arms it, then one Activate of the paste tool:
    /// one `edit.paste` and Select with the pasted symbols selected; a block that would lie outside the page's drawing
    /// area is refused in words and stays on the pointer.
    pub(crate) fn act_paste_in_place(&mut self, p: &Map<String, Value>) -> Outcome {
        let out = self.act_paste_clip(p);
        if out != Outcome::Done || self.tools.tool.name() != "paste" {
            return out;
        }
        let placed = self
            .with_tool(|t, cx| {
                t.as_any_mut()
                    .and_then(|a| a.downcast_mut::<PasteTool>())
                    .map(|p| p.in_place(cx))
            })
            .flatten();
        if let Some(ToolOutput::Transient(o)) = placed {
            self.tools.overlay = o;
        }
        self.send_tool(&crate::tools::CanvasEvent::Activate)
    }

    /// `edit.duplicate` (Ctrl+D): the selection's fragment without touching the clipboard, floating in the paste tool
    /// two grid steps right and down of its anchor.
    pub(crate) fn act_duplicate(&mut self) -> Outcome {
        let copied = or_return!(self.copy_selection());
        let parsed = parse_fragment(&copied.text);
        bump(&self.calls, |c| c.parse_fragment += 1);
        let f = match parsed {
            Ok(f) => f,
            Err(e) => return failed(key!("error-command"), &[&crate::clipboard::fragment_words(&e)]),
        };
        let anchor = f.anchor;
        let num = u64::try_from(f.grid.0).unwrap_or(1);
        let den = u64::try_from(f.grid.1).unwrap_or(1);
        let start = Grid::new(num, den).ok().and_then(|g| {
            let x = g.at(g.snap(Nm(anchor.0)).checked_add(2)?)?;
            let y = g.at(g.snap(Nm(anchor.1)).checked_add(2)?)?;
            Some((x.0, y.0))
        });
        self.activate_tool(Box::new(PasteTool::new(Arc::new(f), copied.dropped_connections)));
        if let Some(start) = start {
            let out = self
                .with_tool(|t, cx| {
                    t.as_any_mut()
                        .and_then(|a| a.downcast_mut::<PasteTool>())
                        .map(|p| p.start_at(start, cx))
                })
                .flatten();
            if let Some(ToolOutput::Transient(o)) = out {
                self.tools.overlay = o;
            }
        }
        Outcome::Done
    }
}

impl Whole {
    /// What `paste` (an `edit.paste`) onto the page shown fits: `None` for a fragment of the page's own grid; else the
    /// page's grid in words and where the fragment's representations and junctions would stand moved by `at − anchor`
    /// alone.
    pub(super) fn paste_fit_of(&self, paste: &PasteFragment) -> Option<crate::tools::PasteFit> {
        let (num, den) = self.canvas()?.page().snapper.grid();
        let f = &paste.fragment;
        if (i64::try_from(f.grid[0]).ok(), i64::try_from(f.grid[1]).ok()) == (Some(num), Some(den)) {
            return None;
        }
        let point = |v: &Value| Some((v[0].as_i64()?, v[1].as_i64()?));
        let (at, anchor) = ((paste.at.x.0, paste.at.y.0), (f.anchor.x.0, f.anchor.y.0));
        let d = (at.0.checked_sub(anchor.0)?, at.1.checked_sub(anchor.1)?);
        let moved = |v: &Value| point(v).and_then(|p| Some((p.0.checked_add(d.0)?, p.1.checked_add(d.1)?)));
        let mut fit = crate::tools::PasteFit {
            grid: super::creation::page_grid_word(num, den).map_or_else(
                || {
                    let nm = num / den.max(1);
                    format!("{}.{:03} mm", nm / 1_000_000, (nm % 1_000_000) / 1_000)
                },
                |w| strings::choice_text(w).to_owned(),
            ),
            ..Default::default()
        };
        for r in &f.records {
            match r["$k"].as_str() {
                Some("representation") => fit.reps.extend(moved(&r["pos"])),
                Some("junction") => fit.junctions.extend(moved(&r["at"])),
                _ => {}
            }
        }
        Some(fit)
    }
}

impl ShellModel {
    /// A paste fitted to the page's grid: the wires it brought are routed anew between the same ends, folded
    /// into the paste's undo step, and a message says that the paste was fitted, how many of its symbols and junctions
    /// moved onto the grid and that the wires were redrawn. `pasted` are the pasted representations, `before` the page
    /// tables before the paste.
    fn finish_fitted_paste(
        &mut self,
        fit: crate::tools::PasteFit,
        pasted: &[EntityRef],
        before: Option<&ew_api::output::PageTables>,
    ) {
        let Some(now) = self.canvas().map(|c| Arc::clone(&c.page().tables)) else {
            return;
        };
        let new = |id: Uuid, old: &dyn Fn(&ew_api::output::PageTables) -> bool| {
            before.is_none_or(|b| !old(b)) && !id.is_nil()
        };
        // Moved: the pasted symbols and junctions that do not stand where the fragment put them.
        let moved = |unfitted: &[(i64, i64)], at: Vec<(i64, i64)>| {
            let mut left = unfitted.to_vec();
            at.into_iter()
                .filter(|p| match left.iter().position(|q| q == p) {
                    Some(i) => {
                        left.swap_remove(i);
                        false
                    }
                    None => true,
                })
                .count()
        };
        let reps: Vec<(i64, i64)> = now
            .reps
            .iter()
            .filter(|r| pasted.contains(&EntityRef(r.id)))
            .map(|r| r.pos)
            .collect();
        let junctions: Vec<(i64, i64)> = now
            .junctions
            .iter()
            .filter(|j| new(j.id, &|b| b.junctions.iter().any(|o| o.id == j.id)))
            .map(|j| j.at)
            .collect();
        let count = moved(&fit.reps, reps) + moved(&fit.junctions, junctions);
        let mut ids: Vec<Uuid> = now
            .connections
            .iter()
            .filter(|c| new(c.id, &|b| b.connections.iter().any(|o| o.id == c.id)))
            .map(|c| c.id)
            .collect();
        ids.extend(pasted.iter().map(|e| e.0));
        let plan = self.current_folio().map(str::to_owned).and_then(|folio| {
            self.project
                .as_ref()?
                .session
                .route_plan(&folio, &ew_api::routing::RouteScope::Selection(ids))
        });
        if let Some(params) = plan.as_ref().and_then(|p| p.params.clone()) {
            let rev = self.revision();
            let routed = self.run_commit(&params);
            if routed == Outcome::Done
                && self.revision() != rev
                && let Some(p) = &mut self.project
            {
                p.session.fold_last_step();
            }
            // The canvas shows the routes (the end of the dispatch synchronised it before this commit).
            self.sync_views();
        }
        let mut text = strings::format_counted(crate::count_key!("toast-paste-fitted"), count, &[&fit.grid]);
        // The wires the router found no way for stay dashed: the message counts them and says what to do (it said
        // the wires were redrawn while two were not).
        let lost = plan.as_ref().map_or(0, |p| p.plan.unrouted.len());
        if lost > 0 {
            text.push(' ');
            text.push_str(&strings::format_count(
                crate::count_key!("toast-wires-unrouted"),
                lost,
            ));
        }
        self.notify(text, true);
    }

    /// After a committed paste: Select takes over with the pasted representations selected, one selection change.
    /// The pasted representations are those the page tables hold now and did not before the commit; a paste fitted to the
    /// page's grid has its wires routed and says so ([`Self::finish_fitted_paste`]).
    pub(super) fn after_paste(&mut self) {
        if !std::mem::take(&mut self.tools.pasted) {
            return;
        }
        let before = self.tools.before_commit.clone();
        let Some(now) = self.canvas().map(|c| Arc::clone(&c.page().tables)) else {
            return;
        };
        let pasted: Vec<EntityRef> = now
            .reps
            .iter()
            .filter(|r| {
                before
                    .as_ref()
                    .is_none_or(|b| !b.reps.iter().any(|o| o.id == r.id))
            })
            .map(|r| EntityRef(r.id))
            .collect();
        // A pasted interruption point keeps its name, an explicit act like a typed one, so it
        // continues the points of that name; the toast says which, so nothing joins silently.
        let continued: Vec<String> = now
            .reps
            .iter()
            .filter(|r| pasted.contains(&EntityRef(r.id)))
            .filter_map(|r| r.ip.as_ref())
            .filter(|ip| !ip.continuation.is_empty())
            .map(|ip| strings::format(key!("toast-paste-ip-continues"), &[&ip.name, &ip.continuation]))
            .collect();
        if !continued.is_empty() {
            self.notify(continued.join("; "), true);
        }
        if let Some(select) = tool_named("select") {
            self.activate_tool(select);
        }
        if let Some(fit) = self.tools.paste_fit.take() {
            self.finish_fitted_paste(fit, &pasted, before.as_deref());
        }
        if self.tools.selection.apply(&SelectionChange::Replace(pasted)) {
            self.announce_selection();
        }
    }
}
