// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The clipboard actions: copy, cut, paste, duplicate, copy tag list and the
//! headless clipboard.
//!
//! **Reads**: a copy or a cut is one `Session::copy_fragment`, a tag list one `Session::tag_list`, `edit.paste_clip`
//! one `parse_fragment`, duplicate one of each of the first and third; a cut and its paste ask where each thing cut
//! stands (`Session::standing`); the paste tool's moves make no `Session` call,
//! a dwell that changes a copy's anchor or the revision one `preview_with`.

use std::sync::Arc;

use ew_api::window::{CopiedFragment, FragmentError, ParsedFragment, parse_fragment};
use ew_dl::EntityRef;
use ew_units::{Grid, Nm};
use serde_json::{Map, Value};

use super::navigation::bump;
use super::said::Banner;
use super::whole::run_handler;
use super::{Mode, Outcome, failed, string_param};
use crate::clipboard::{
    ClipKind, ClipboardState, Cut, copy_refusal, fragment_words, not_copied_text, not_copied_words,
};
use crate::key;
use crate::properties::{Card, PasteChoice, PasteConflict, PendingEdit};
use crate::shell::CardOrigin;
use crate::shell::Frame;
use crate::shell::whole::Whole;
use crate::strings;
use crate::tools::{PasteTool, PreviewRefusal, PreviewState, SelectionChange, ToolOutput, transform};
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

    /// The cut whose paste is a move now: each thing cut still stands where it was cut (doc 06 §3.6).
    pub(super) fn standing_cut(&self) -> Option<Arc<Cut>> {
        let cut = self.clip.cut()?;
        let project = self.project.as_ref()?;
        cut.stands(&project.dir, &project.session)
            .then(|| Arc::clone(cut))
    }

    /// Whether the cut the clipboard holds was made in another project than the open one, where its things stay.
    pub(super) fn cut_elsewhere(&self) -> bool {
        (self.clip.cut().zip(self.project.as_ref())).is_some_and(|(cut, p)| cut.project != p.dir)
    }

    /// The text a copy asked the window to put on the system clipboard, once (egui's `Context::copy_text`).
    pub fn take_clipboard_outbox(&mut self) -> Option<String> {
        self.clip.take_outbox()
    }
}

impl Whole {
    /// What a copy takes of the selection: each entity the page shown draws as itself, a device or a function (a
    /// `select.set` by tag) as its representations on the page shown, anything else as it is; in selection order
    /// without repeats. An actuator's symbol takes the marks of its sensors on that page along (doc 11 §3.4 rule 5),
    /// so Delete, Cut, Copy and Duplicate take them too.
    pub(super) fn copy_targets(&self) -> Vec<EntityRef> {
        let mut out = self.selected_targets();
        if let (Some(t), Some(session)) = (self.canvas().map(|c| &c.page().tables), self.project_session()) {
            let sensors: Vec<(Uuid, Option<Uuid>)> = t
                .reps
                .iter()
                .filter(|r| out.contains(&EntityRef(r.id)))
                .filter_map(|r| r.device)
                .filter_map(|d| session.actuator_sensors(d))
                .flatten()
                .map(|f| (f.sensor, f.electrical))
                .collect();
            for r in &t.reps {
                let mark = sensors.iter().any(|(s, electrical)| {
                    r.device == Some(*s) && !electrical.is_some_and(|e| r.functions.contains(&e))
                });
                if mark && !out.contains(&EntityRef(r.id)) {
                    out.push(EntityRef(r.id));
                }
            }
        }
        out
    }

    /// The entities of the selection a copy takes, before the marks of its actuators ([`Self::copy_targets`]): what a
    /// move, a turn and a mirror take.
    pub(super) fn selected_targets(&self) -> Vec<EntityRef> {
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

impl Whole {
    /// `edit.copy` (Ctrl+C): the selection's fragment to the clipboard.
    pub(crate) fn act_copy(&mut self) -> Outcome {
        let copied = or_return!(self.copy_selection());
        let left = not_copied_words(&copied.skipped);
        let what = self.write_copied_fragment(copied);
        // Seen, not only heard: a copy changes nothing on the page, and its paste hangs on the pointer, over the
        // original where the pointer still stands; the toast says what was copied, as the paste will say what it puts
        // down, how it is put down, and what was left behind.
        let paste = crate::command_bar::key_name(self, "edit.paste_clip");
        let mut said = strings::format(key!("toast-copied"), &[&what, &paste]);
        if let Some(left) = left {
            said = format!("{said} {left}");
        }
        self.notify_with(said, "copy", false);
        Outcome::Done
    }
}

impl Frame {
    /// Publishes a prepared copy and announces what it holds, in the words of the paste's label (they are returned).
    fn write_copied_fragment(&mut self, copied: CopiedFragment) -> String {
        let what = crate::tools::counts_words(copied.counts);
        self.write_clipboard(
            copied.text,
            Some(ClipKind::Fragment {
                records: copied.records,
                copies: copied.copies,
            }),
            copied.dropped_connections,
        );
        self.clip.keep_skipped(copied.skipped);
        self.tools.announcement = Some(strings::format(key!("announce-copied"), &[&what]));
        what
    }
}

impl Whole {
    /// `edit.cut` (Ctrl+X): the selection's fragment to the clipboard, and nothing removed: what was cut stays on the
    /// page, outlined, and its paste is its move (doc 06 §3.6).
    pub(crate) fn act_cut(&mut self) -> Outcome {
        let copied = or_return!(self.copy_selection());
        let Some(cut) = self.cut_of_selection() else {
            return Outcome::refused(key!("reason-nothing-selected"));
        };
        let what = cut.words();
        let count = cut.things.len();
        self.write_copied_fragment(copied);
        self.clip.keep_cut(cut);
        if self.tools.selection.clear() {
            self.announce_selection();
        }
        let said = strings::format_counted(crate::count_key!("toast-cut"), count, &[&what]);
        self.tools.announcement = Some(said.clone());
        // The toast of an edit, so that the one of its move takes its place.
        self.notify(said, false);
        Outcome::Done
    }

    /// What a cut of the selection holds: what a move of it takes, each thing where it stands, with the block's anchor
    /// and rectangles as the page draws them; `None` where a move takes nothing of it.
    fn cut_of_selection(&self) -> Option<Cut> {
        let page = self.canvas()?.page();
        let project = self.project.as_ref()?;
        let t = &page.tables;
        let mut picked = crate::tools::Selection::default();
        picked.apply(&SelectionChange::Replace(self.selected_targets()));
        let mut things = transform::selected_movable(&picked, page);
        let is_rep = |e: &EntityRef| t.reps.iter().any(|r| r.id == e.0);
        things.sort_by_key(|e| !is_rep(e));
        let (mut rects, mut free, mut stood) = (Vec::new(), Vec::new(), Vec::new());
        for e in &things {
            if let Some(r) = t.reps.iter().find(|r| r.id == e.0) {
                rects.push(r.body);
            } else if let Some(i) = t.items.iter().find(|i| i.id == e.0) {
                if matches!(i.kind.as_str(), "free_text" | "graphic") {
                    free.push(rects.len());
                }
                rects.push(i.bounds);
            } else if let Some(b) = t.structure_boxes.iter().find(|b| b.id == e.0) {
                let (xs, ys) = (b.outline.iter().map(|p| p.0), b.outline.iter().map(|p| p.1));
                let (x0, x1) = (xs.clone().min()?, xs.max()?);
                rects.push([x0, ys.clone().min()?, x1, ys.max()?]);
            }
            stood.push((e.0, project.session.standing(e.0)?.1));
        }
        let min = (
            rects.iter().map(|r| r[0]).min()?,
            rects.iter().map(|r| r[1]).min()?,
        );
        let anchor = page.snapper.snap_grid(page.snapper.page_to_sheet(min)).page_nm;
        Some(Cut {
            project: project.dir.clone(),
            page: t.page,
            symbols: things.iter().filter(|e| is_rep(e)).count(),
            things: stood,
            anchor,
            ghost: rects
                .iter()
                .map(|r| [r[0] - anchor.0, r[1] - anchor.1, r[2] - anchor.0, r[3] - anchor.1])
                .collect(),
            free,
        })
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

impl Whole {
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
        // In a valve terminal's view the clipboard's lines are part numbers, one a position (doc 10 §3.7); off its
        // positions the paste is refused in words.
        if self.positions_shown() {
            let paste = Map::from_iter([
                ("op".to_owned(), Value::String("paste".to_owned())),
                ("text".to_owned(), Value::String(text)),
            ]);
            return run_handler!(self, "plc.rack_positions", &paste);
        }
        let dropped = self.clip.dropped();
        self.arm_paste(text, dropped, &[])
    }

    /// The paste tool floating `f`, with the strips its terminals can go on with on the page shown and what its copy
    /// left behind (`skipped`).
    fn paste_tool(&self, f: ParsedFragment, dropped: usize, skipped: &[(String, usize)]) -> PasteTool {
        let page = self.canvas().map(|c| c.page().tables.page);
        let goes_on = (self.project.as_ref().zip(page))
            .and_then(|(p, page)| p.session.strips_to_go_on(&f.params, page));
        let key = crate::command_bar::key_name(self, "paste.other_strip");
        PasteTool::new(Arc::new(f), dropped)
            .on_strips(goes_on, key)
            .not_copied(not_copied_words(skipped))
    }

    /// `paste.other_strip` (S) while a block is on the pointer: its terminals go on with the strip they were copied
    /// from, or take a new one.
    pub(crate) fn act_paste_other_strip(&mut self) -> Outcome {
        if self.tools.tool.name() != "paste" {
            return Outcome::refused(key!("reason-paste-only"));
        }
        self.send_tool(&crate::tools::CanvasEvent::Key(crate::tools::ToolKey::OtherStrip))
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
        // A cut that still stands is moved: it brings no library copy, so no version is chosen.
        let cut = self.standing_cut();
        // A fragment with no records (such as an image cut alone and pasted a second time) cannot be pasted as a copy.
        if cut.is_none() && f.records == 0 {
            return match not_copied_text(self.clip.skipped()) {
                Some(reason) => Outcome::Refused { reason },
                None => Outcome::refused(key!("reason-clipboard-empty")),
            };
        }
        let conflicts: Vec<ew_api::VersionConflict> = match self.project.as_ref().filter(|_| cut.is_none()) {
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
        let tool = match cut {
            Some(cut) => {
                let here = self.canvas().map(|c| c.page().tables.page);
                let keep = (here != Some(cut.page)).then(|| self.move_keep()).flatten();
                PasteTool::moving(f, cut, keep)
            }
            None => self
                .paste_tool(f, dropped, self.clip.skipped())
                .adapting(adapt.to_vec()),
        };
        self.activate_tool(Box::new(tool));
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
        let message = choice.refusal();
        // The card holds the choice, not a command: the empty one stands in until Apply.
        let edit = PendingEdit::for_command(crate::properties::no_command());
        self.property_grid.card = Some(Card {
            preview: PreviewState {
                base_rev: rev,
                command: Value::Null,
                name: PasteFragment::NAME.to_owned(),
                result: Err(PreviewRefusal::shell(message.clone())),
                derived: DerivedDiff::default(),
            },
            edit,
            targets: 0,
            changes: 0,
            reason: key!("reason-paste-versions"),
            origin: CardOrigin::PasteVersions(Box::new(choice)),
            page_delete: None,
        });
        // The HUD's prompt follows the card ([`Frame::card_prompt`]), short, since the card
        // holds the choice; a stale tool notice must not stand over it.
        self.tools.notice = None;
        self.tools.notice_sticky = false;
        Outcome::Refused { reason: message }
    }

    /// The prompt an open card of the paste choice puts in the HUD and the status hint in place of the tool's own:
    /// the choice card names the copies and points at the card; the update card that "Update the
    /// project's copy" opened says the paste follows its Apply. `None` for any other card or none.
    pub fn card_prompt(&self) -> Option<String> {
        match &self.property_grid.card()?.origin {
            CardOrigin::PasteVersions(choice) => {
                let key = if choice.conflicts.len() == 1 {
                    key!("hud-paste-versions-one")
                } else {
                    key!("hud-paste-versions-many")
                };
                Some(strings::format(key, &[&choice.copies_named()]))
            }
            CardOrigin::PasteUpdate { .. } => Some(strings::text(key!("hud-paste-update")).to_owned()),
            _ => None,
        }
    }
}

impl Whole {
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
                    Err(e) => super::refusals::library_item_refusal(e),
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
        if copied.records == 0 {
            return match not_copied_text(&copied.skipped) {
                Some(reason) => Outcome::Refused { reason },
                None => Outcome::refused(key!("reason-nothing-selected")),
            };
        }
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
        let tool = self.paste_tool(f, copied.dropped_connections, &copied.skipped);
        self.activate_tool(Box::new(tool));
        if let Some(left) = not_copied_words(&copied.skipped) {
            self.notify_with(left, "copy", false);
        }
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
                // The page's grid as the status bar names it, in the project's mark.
                || crate::status::grid_words(num, den, strings::LengthOf::project(self.project_session())),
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
