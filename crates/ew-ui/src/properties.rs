// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The property grid pane: the shell's sheet drawn as the inline preview card, the header and the sheet as its face
//! lays it out (doc 16 §6.1): the Key rows, then each topic as one line (closed, the summary of its values; open, its
//! rows), More last; each row its label, its value or editor, the provenance chip (an icon glyph and words, never
//! colour alone) and its actions. The toast of a commit with several targets is one of the window's toasts
//! (`crate::notifications`).
//!
//! Doc 16a §6.8: the header flat, its title in `type.title` and its fact line in `type.small`; the Advanced rows (ids,
//! source references) only after "Show advanced (n)" at the foot. A value cell edits in place (a click, with a hover border); an empty value
//! shows an em dash; the provenance chip only for a value that is not authored, its whole text in the tooltip. The
//! row's actions are one "…" button (the actions menu, `props.row_menu`), shown on the cursor row, on hover and on
//! focus: no edit buttons.
//!
//! **Input.** Every gesture is a registry action (`props.*`, `preview.*`); the pane builds no command.
//! While the grid has the shell's focus and no field is being edited: Up, Down, Home and End move the row cursor,
//! Left and Right close and open the focused row's topic, Ctrl+F opens the filter, Enter or F2 edits, typing a character starts the edit with
//! it, Insert, Delete, Alt+Up and Alt+Down change a list. In the field: Enter or Tab commit (as does leaving it),
//! Escape reverts, Shift+Enter opens the multi-language popup.
//!
//! **Accessibility.** A row is a node with the role `Group`, named by its label, with the value, the provenance and
//! the error in its description; the editor is a text input labelled by the field; the card is a polite live region.
//! The pane announces nothing on a selection change.

use egui::{Key, Modifiers, RichText, Sense, TextEdit, Ui, Vec2};
use ew_viewmodel::key;
use ew_viewmodel::properties::{
    Block, ChoiceKind, FieldType, LabelPath as _, Popup, PropRow, PropertySheet, Provenance, ProvenanceTone,
    RowAction, RowValue, SheetSection, TopicLine, ValueChooser, advanced_count, chip_text, chip_word,
    is_header, provenance_tone, read_only_reason, row_label, rows_on_show, value_text,
};
use ew_viewmodel::shell::{Focus, ShellModel};
use ew_viewmodel::strings;
use serde_json::json;

use crate::app::Event;
use crate::components::Tip as _;

mod header;

/// A text longer than this many characters is ellipsised in the middle (the whole text in the tooltip).
const MAX_SHOWN: usize = 48;

/// A device's Part row, whose Details opens the part's card under it.
const PART_ROW: &str = "device/parts";

/// The grid pane's state between frames.
#[derive(Default)]
pub struct PropertiesPane {
    /// The editor's text (the shell's buffer is set from it).
    buffer: String,
    /// The edit session the editor was opened for: the targets of the row's section and the row's key (the
    /// same row of another selection is another session, whose buffer the editor takes afresh).
    editing: Option<(Vec<ew_viewmodel::ew_api::output::Uuid>, String)>,
    /// The multi-language popup's texts by language (`None`: neutral).
    mltext: Vec<(Option<String>, String)>,
    /// The options list box of the row being edited and where it was drawn in the last frame: a pointer press on it
    /// takes the field's focus, and that focus loss must not commit the buffer before the click chooses.
    choices_rect: Option<(String, egui::Rect)>,
    /// The nesting level of the shallowest rows of the group being drawn (their labels are not indented).
    base_depth: u8,
    /// The width the widest label of every row the sheet can show needs this frame, whole and by its widest word (the
    /// label column fits its labels).
    label_need: (f32, f32),
    /// The widths each value of the rows on show needs in its cell this frame, whole and by its first word, with its
    /// chip (the label column gives way to them).
    value_needs: Vec<(f32, f32)>,
    /// The filter field's text (the shell's filter is set from it).
    filter: String,
    /// The filter field stands in place of the fact line (its icon or Ctrl+F opened it).
    filter_open: bool,
    /// The filter field takes the keyboard focus in this frame.
    filter_focus: bool,
    /// Whether the filter field had the keyboard focus in this frame, and in the last one: Escape is then the field's
    /// (egui drops a field's focus on Escape before the frame starts).
    filter_now: bool,
    filter_last: bool,
    /// The face the filter field was opened on: another face closes it.
    filter_face: Option<&'static str>,
    /// The memory key of the open state of the one device's part card, while it has one.
    part_details: Option<egui::Id>,
    /// The cursor row last brought into view: a row the cursor moves to (Up, Down, Home, End) scrolls into
    /// view once, and the pane's scrolling is the user's again after that.
    cursor_shown: Option<String>,
    /// F followed a link row: its typed letter, in this frame or a later one, is dropped, not typed.
    follow_letter: bool,
    /// The shell's filter text as last seen: a change made elsewhere (`props.filter`, Clear filter) shows in the field
    /// even while a text field has the focus.
    filter_seen: String,
    /// The keys of the rows drawn in this frame (a refusal shown under a drawn row raises no
    /// banner; the filter, a collapsed group and the advanced toggle hide rows).
    drawn: Vec<String>,
    /// Whether an editor field (no popup, no choices but its options) was drawn in this frame, and in the last one:
    /// Escape is then the field's (egui drops a field's focus on Escape before the frame starts).
    field_now: bool,
    field_last: bool,
    /// A Tab (`false`) or Shift+Tab (`true`) pressed in the open editor: its focus loss, in that frame or the
    /// next, commits and opens the next (the previous) row's field.
    tabbed: Option<bool>,
    /// The row error last brought into view, (row key, message): a new error scrolls its line into view once.
    error_shown: Option<(String, String)>,
    /// The topics' lines drawn in the last frame: while one of them has the keyboard focus the pane leaves it there,
    /// so that Enter or Space opens or closes the topic.
    headings: Vec<egui::Id>,
}

/// `text` ellipsised in the middle at [`MAX_SHOWN`] characters.
fn middle(text: &str) -> String {
    let n = text.chars().count();
    if n <= MAX_SHOWN {
        return text.to_owned();
    }
    let head: String = text.chars().take(MAX_SHOWN / 2 - 1).collect();
    let tail: String = text.chars().skip(n - (MAX_SHOWN / 2 - 1)).collect();
    format!("{head}…{tail}")
}

/// What the parts of one row (its label, value cell, "…" button and error) share once the row is laid out.
struct RowParts<'a> {
    t: &'a crate::theme::Tokens,
    row: &'a PropRow,
    label: &'a str,
    /// What the row is and does (the label's tooltip).
    help: Option<&'static str>,
    /// The row has an actions menu (its "…" button).
    menu: bool,
    value: &'a str,
    /// The row is a section's header row (no chip, no edit).
    header: bool,
    /// Why the value is read-only, if it is.
    reason: &'a Option<String>,
    /// The chip's whole text (its tooltip).
    chip: &'a str,
    show_chip: bool,
    /// The chip's word: the source in one word.
    word: &'static str,
    /// The chip's semantic tone.
    tone: ProvenanceTone,
    /// The colour of tertiary parts (the chip, an empty value).
    tertiary: crate::theme::Rgba,
    /// The row's `Group` node.
    group_id: egui::Id,
    /// The whole row.
    rect: egui::Rect,
    /// The row is the cursor row.
    selected: bool,
    /// How a prose value too wide for one line wraps in its cell.
    prose: Option<&'a Prose>,
    /// The label runs on across the empty value cell.
    label_across: bool,
    /// What the empty value of a Key row says in place of the em dash: its act ("Assign part…").
    empty_act: Option<&'static str>,
    /// The memory key of the open state of the part card the row's Details link opens (the Part row's).
    details: Option<egui::Id>,
    /// The link beside the value (the Details link, the row's own) stands on a line of its own under the value, which
    /// it would cut beside it.
    link_below: bool,
}

impl RowParts<'_> {
    /// The value cell's height: its lines, and the link's line under them where it stands there.
    fn cell_height(&self) -> f32 {
        if self.link_below {
            value_lines(self.t, self.prose) + self.t.size_control_inline
        } else {
            self.t
                .size_control_inline
                .max(self.prose.map_or(0.0, |p| p.height))
        }
    }

    /// Whether the label, the chooser's mark and the "…" button stand at the value's first line: a cell of more than one
    /// line (a value on more lines, its chip on a line under it, the Details link under it). A one-line cell centres
    /// them.
    fn first_line(&self) -> bool {
        self.cell_height() > self.t.size_control_inline
    }
}

impl PropertiesPane {
    /// A pane with no editor.
    pub fn new() -> PropertiesPane {
        PropertiesPane::default()
    }

    /// Starts a frame (before the keys are routed): the last frame's drawn rows and editor are forgotten.
    pub(crate) fn begin_frame(&mut self) {
        self.field_last = std::mem::take(&mut self.field_now);
        self.filter_last = std::mem::take(&mut self.filter_now);
        self.drawn.clear();
    }

    /// Whether the last frame's filter field had the keyboard focus, whose Escape clears and closes it.
    pub(crate) fn filter_typing(&self) -> bool {
        self.filter_last
    }

    /// Whether the last frame drew an open editor field, whose Escape cancels the edit (`props.cancel`).
    pub(crate) fn field_open(&self) -> bool {
        self.field_last
    }

    /// Whether this frame drew the row `key` (with its error line, when it has one).
    pub(crate) fn drew_row(&self, key: &str) -> bool {
        self.drawn.iter().any(|k| k == key)
    }

    /// Paints the grid of `shell` into `ui`.
    pub(crate) fn show(&mut self, ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
        let props = shell.property_grid();
        // An ended edit (committed, cancelled, or dropped by a selection change) ends the editor's session: the next
        // editor takes the shell's buffer afresh.
        if props.edit().is_none() {
            self.editing = None;
        }
        if props.error().is_none() {
            self.error_shown = None;
        }
        // The pane's own focusable node: the grid's keys while it has the shell's focus.
        let rect = ui.available_rect_before_wrap();
        let pane_id = ui.scope_id().with("property-grid");
        let pane = ui.interact(rect, pane_id, Sense::focusable_noninteractive());
        let pane_name = strings::text(key!("pane-properties")).to_owned();
        pane.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, &pane_name));
        // A field is being typed into (its own keys), unless choices wait for a number key or a popup is open; a choice
        // editor's options keep the field focused (Up, Down and Enter are the field's).
        let options = props.choices().is_some_and(|c| c.kind == ChoiceKind::Options);
        let editing =
            props.edit().is_some() && (props.choices().is_none() || options) && props.popup().is_none();
        let headings = std::mem::take(&mut self.headings);
        let heading_focused = ui.memory(|m| m.focused()).is_some_and(|f| headings.contains(&f));
        crate::focus::claim(
            ui,
            shell,
            Focus::Properties,
            &pane,
            !editing && !heading_focused && !self.filter_last,
        );
        if pane.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    pane_id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        tab: false,
                        escape: false,
                    },
                );
            });
            if !editing {
                self.keys(ui, shell, events);
            }
        } else {
            self.follow_letter = false;
        }
        crate::focus::pane(ui, shell, Focus::Properties, &pane);
        // What the pane says in place of rows, at the rows' side inset, wrapped.
        let sentence = |ui: &mut Ui, text: &str| {
            let t = crate::theme::current(ui.ctx());
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(crate::theme::margin_px(t.space_4), 0))
                .show(ui, |ui| ui.add(egui::Label::new(text).wrap()));
        };
        ui.scope_builder(egui::UiBuilder::new().accessibility_parent(pane_id), |ui| {
            self.card(ui, shell, events);
            let Some(sheet) = props.sheet() else {
                sentence(ui, strings::text(key!("props-empty")));
                return;
            };
            let face = ew_viewmodel::properties::face_of(sheet);
            // Another face closes the filter field (the shell clears its text).
            if self.filter_face != Some(face.id) {
                self.filter_face = Some(face.id);
                self.filter_open = false;
            }
            let links: Vec<ew_viewmodel::actions::ActionItem> = [
                shell.supply_in_link(),
                shell.text_style_link(),
                shell.screw_in_link(),
            ]
            .into_iter()
            .flatten()
            .collect();
            self.header(ui, shell, sheet, face, &links, events);
            if sheet.sections.is_empty() {
                sentence(ui, &ew_viewmodel::properties::empty_sheet_text(sheet));
                return;
            }
            let filter = shell.properties_filter().to_owned();
            let blocks = shell.properties_layout();
            let focused = shell.properties_row();
            let advanced = shell.properties_show_advanced();
            let t = crate::theme::current(ui.ctx());
            // A filter that hides every row says so, with Clear filter (doc 16a §6.17).
            if !filter.is_empty() && rows_on_show(&blocks).is_empty() {
                let line = strings::format(key!("empty-nav-filter"), &[&filter]);
                let clear = crate::components::empty_state(
                    ui,
                    crate::icons::IconId::filter,
                    &line,
                    strings::text(key!("empty-nav-filter-text")),
                    Some(strings::text(key!("empty-nav-clear"))),
                );
                if clear.is_some_and(|r| r.clicked()) {
                    self.filter.clear();
                    events.push(Event::Action("props.filter", json!({ "text": "" })));
                }
                return;
            }
            // The label column fits the widest label of every row the sheet can show, a closed topic's too (with its
            // indent), so that it stays where it is while a topic opens.
            self.label_need = {
                let font = crate::theme::font(&t.type_small);
                let width = |text: &str| {
                    ui.painter()
                        .layout_no_wrap(text.to_owned(), font.clone(), crate::theme::NONE)
                        .size()
                        .x
                };
                let (mut whole, mut word) = (0.0_f32, 0.0_f32);
                for block in &shell.properties_layout_open() {
                    let Block::Rows { rows, base, .. } = block else {
                        continue;
                    };
                    for v in rows {
                        let depth = t.space_3 * f32::from(v.row.depth.saturating_sub(*base)).min(6.0);
                        let label = row_label(v.section, v.row);
                        whole = whole.max(depth + width(&label));
                        word = label
                            .split_whitespace()
                            .map(|w| depth + width(w))
                            .fold(word, f32::max);
                    }
                }
                (whole, word)
            };
            // What each value of the rows on show needs, so that the label column gives way to it.
            self.value_needs.clear();
            for block in &blocks {
                let Block::Rows { rows, .. } = block else {
                    continue;
                };
                for v in rows {
                    let menu = !v.row.actions.is_empty() || !shell.row_menu(&v.row.key).is_empty();
                    self.value_needs.push(value_need(ui, &t, v.section, v.row, menu));
                }
            }
            // The one device's part card, which the Part row's Details opens under that row.
            let part_card = sheet
                .sections
                .iter()
                .find(|s| s.kind == "device")
                .and_then(|s| match s.targets.as_slice() {
                    [one] => Some(*one),
                    _ => None,
                })
                .and_then(|d| {
                    shell
                        .device_part_card(d)
                        .map(|v| (egui::Id::unique(("part-details-open", d)), v))
                });
            self.part_details = part_card.as_ref().map(|(id, _)| *id);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Rows of `size.row`, as the trees beside them have: no gap between rows (the grid stood at
                    // 32 points a row where the navigators stand at 28).
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for block in &blocks {
                        match block {
                            Block::Divider(title) => section_divider(ui, &t, title),
                            Block::Topic(topic) => {
                                let line = topic_line(ui, &t, topic);
                                self.headings.push(line.id);
                                if line.clicked() {
                                    let mut p = json!({"category": topic.id, "expanded": !topic.open});
                                    if let Some(section) = &topic.section {
                                        p["kind"] = json!(section);
                                    }
                                    events.push(Event::Action("ui.focus", json!({"area": "properties"})));
                                    events.push(Event::Action("props.category", p));
                                }
                            }
                            Block::Caption(title) => caption(ui, &t, title),
                            Block::Rows { rows, base, .. } => {
                                // A topic's shallowest rows are its first level: the label indent counts from them.
                                // Key rows gather fields from several levels without their parent rows: none indents.
                                self.base_depth = *base;
                                for v in rows {
                                    self.row(ui, shell, sheet, v.section, v.row, focused.as_deref(), events);
                                    if let Some((open_id, view)) = &part_card
                                        && v.row.key == PART_ROW
                                        && ui.ctx().data(|d| d.get_temp::<bool>(*open_id).unwrap_or(false))
                                    {
                                        egui::Frame::new()
                                            .outer_margin(egui::Margin::symmetric(
                                                crate::theme::margin_px(t.space_4),
                                                crate::theme::margin_px(t.space_1),
                                            ))
                                            .inner_margin(egui::Margin::same(crate::theme::margin_px(
                                                t.space_3,
                                            )))
                                            .fill(t.surface_panel.color32())
                                            .stroke(crate::theme::stroke(t.border_width, t.border_subtle))
                                            .corner_radius(crate::theme::radius(t.radius_md))
                                            .show(ui, |ui| {
                                                crate::part_card::body(ui, &t, view, true, events);
                                            });
                                    }
                                }
                            }
                        }
                    }
                    // The foot: "Show advanced (n)" or "Hide advanced (n)", one line under the last topic, inset as the
                    // rows are.
                    let n = advanced_count(sheet, shell.properties_filter());
                    if n > 0 {
                        let key = if advanced {
                            key!("props-hide-advanced")
                        } else {
                            key!("props-show-advanced")
                        };
                        let text = strings::format(key, &[&n.to_string()]);
                        let link = ui
                            .horizontal(|ui| {
                                // A frameless button has no padding: its text starts where the rows' labels do.
                                ui.add_space(t.space_4);
                                ui.add(
                                    egui::Button::new(
                                        RichText::new(text)
                                            .color(t.accent.color32())
                                            .font(crate::theme::font(&t.type_small)),
                                    )
                                    .frame(false),
                                )
                            })
                            .inner;
                        if link.clicked() {
                            events.push(Event::Action("props.show_advanced", json!({ "on": !advanced })));
                        }
                    }
                });
        });
    }

    /// The grid's keys while it has the focus and no field is edited.
    fn keys(&mut self, ui: &Ui, shell: &ShellModel, events: &mut Vec<Event>) {
        let pressed = |m: Modifiers, k: Key| ui.ctx().input_mut(|i| i.consume_key(m, k));
        let row = shell.properties_row();
        // The keymap's `props.follow` (F) follows a link row, and its typed letter starts no edit
        // (the letter may come in the same frame as the key or in a later one); on any other row the key is typed (it
        // starts the row's edit, as every letter does).
        if let Some(at) = events
            .iter()
            .position(|e| matches!(e, Event::Action("props.follow", _)))
        {
            if row.as_deref().is_some_and(|k| link_row(shell, k)) {
                self.follow_letter = true;
            } else {
                events.remove(at);
            }
        }
        if self.follow_letter {
            let (letter, other_key) = ui.ctx().input_mut(|i| {
                let mut letter = false;
                i.events.retain(|e| match e {
                    egui::Event::Text(t) if t.eq_ignore_ascii_case("f") => {
                        letter = true;
                        false
                    }
                    _ => true,
                });
                let other_key = i.events.iter().any(|e| {
                    matches!(e, egui::Event::Key { key, pressed: true, .. } if *key != Key::F)
                        || matches!(e, egui::Event::Text(_))
                });
                (letter, other_key)
            });
            if letter || other_key {
                self.follow_letter = false;
            }
            if letter {
                return;
            }
        }
        // The actions popup: Up, Down and Enter.
        if let Some(ew_viewmodel::properties::Popup::Actions { index, .. }) = shell.property_grid().popup() {
            if pressed(Modifiers::NONE, Key::ArrowDown) {
                events.push(Event::Action("props.row_menu", json!({"step": 1})));
            } else if pressed(Modifiers::NONE, Key::ArrowUp) {
                events.push(Event::Action("props.row_menu", json!({"step": -1})));
            } else if pressed(Modifiers::NONE, Key::Enter) {
                events.push(Event::Action("props.choose", json!({ "index": index })));
            }
            return;
        }
        // The choices under a field: their number keys (1 to 9) choose.
        if let Some(c) = shell.property_grid().choices() {
            let keys = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
            ];
            for (i, k) in keys.iter().enumerate().take(c.items.len()) {
                if pressed(Modifiers::NONE, *k) {
                    events.push(Event::Action("props.choose", json!({ "index": i })));
                    return;
                }
            }
        }
        if pressed(Modifiers::ALT, Key::ArrowUp) {
            events.push(Event::Action("props.list", json!({"row": row, "op": "up"})));
        } else if pressed(Modifiers::ALT, Key::ArrowDown) {
            events.push(Event::Action("props.list", json!({"row": row, "op": "down"})));
        } else if pressed(Modifiers::NONE, Key::ArrowDown) {
            events.push(Event::Action("props.row", json!({"step": 1})));
        } else if pressed(Modifiers::NONE, Key::ArrowUp) {
            events.push(Event::Action("props.row", json!({"step": -1})));
        } else if pressed(Modifiers::NONE, Key::Home) {
            events.push(Event::Action("props.row", json!({"to": "first"})));
        } else if pressed(Modifiers::NONE, Key::End) {
            events.push(Event::Action("props.row", json!({"to": "last"})));
        } else if pressed(Modifiers::COMMAND, Key::F) {
            self.filter_open = true;
            self.filter_focus = true;
        } else if pressed(Modifiers::NONE, Key::ArrowLeft) {
            events.push(Event::Action("props.category", json!({"expanded": false})));
        } else if pressed(Modifiers::NONE, Key::ArrowRight) {
            events.push(Event::Action("props.category", json!({"expanded": true})));
        } else if pressed(Modifiers::NONE, Key::Enter) {
            if shell.property_grid().card().is_none() {
                events.push(Event::Action("props.edit", json!({})));
            }
        } else if pressed(Modifiers::NONE, Key::Space) {
            // Space toggles a boolean row's checkbox.
            if let Some((key, on)) = row.as_deref().and_then(|k| bool_row(shell, k)) {
                events.push(Event::Action(
                    "props.set",
                    json!({"row": key, "value": if on { "no" } else { "yes" }}),
                ));
            }
        } else if pressed(Modifiers::NONE, Key::Insert) {
            events.push(Event::Action("props.list", json!({"row": row, "op": "add"})));
        } else if pressed(Modifiers::NONE, Key::Delete) {
            events.push(Event::Action("props.list", json!({"row": row, "op": "remove"})));
        } else {
            // A typed character on a focused editable row starts the edit with it.
            let typed = ui.ctx().input_mut(|i| {
                let mut text = None;
                i.events.retain(|e| match e {
                    egui::Event::Text(t) if text.is_none() && !t.trim().is_empty() => {
                        text = Some(t.clone());
                        false
                    }
                    _ => true,
                });
                text
            });
            if let Some(t) = typed {
                events.push(Event::Action("props.input", json!({ "text": t })));
            }
        }
    }

    /// The inline preview card (doc 16a §6.23): "Preview of `<command>`" with its revision and
    /// status badge, the summary as a polite live region, the first tag changes, Apply and Cancel.
    fn card(&self, ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>) {
        let Some(card) = shell.property_grid().card() else {
            return;
        };
        // A replace card is the find pane's.
        if !matches!(card.origin, ew_viewmodel::shell::CardOrigin::Properties(_)) {
            return;
        }
        let title = strings::format(
            key!("card-title-properties"),
            &[strings::command_title(&card.preview.name)],
        );
        let summary = ew_viewmodel::properties::card_line(card);
        let tags: Vec<String> = card
            .preview
            .derived
            .tags
            .iter()
            .take(20)
            .map(|tag| format!("{} → {}", tag.before, tag.after))
            .collect();
        let inline = crate::components::InlineCard {
            title: &title,
            summary: &summary,
            apply: "preview.apply",
            strip: true,
        };
        crate::components::inline_card(ui, shell, inline, events, |ui, _| {
            for tag in &tags {
                ui.label(tag);
            }
        });
    }

    /// One row: a `Group` node with the label, the value or the editor, the chip and the actions.
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        ui: &mut Ui,
        shell: &ShellModel,
        sheet: &PropertySheet,
        section: &SheetSection,
        row: &PropRow,
        focused: Option<&str>,
        events: &mut Vec<Event>,
    ) {
        let props = shell.property_grid();
        self.drawn.push(row.key.clone());
        let label = row_label(section, row);
        let header = is_header(section, row);
        let value = row_value(section, row);
        let reason = read_only_reason(sheet, section, row);
        // A row that says under its value why no supply sizes or colours it says it there, not in a tooltip as well.
        let said = row.note.is_some()
            && ew_viewmodel::properties::provenance_tone(&row.provenance)
                == ew_viewmodel::properties::ProvenanceTone::Warning;
        let chip = if header || said {
            String::new()
        } else {
            chip_text(&row.provenance)
        };
        // The chip stands only by a value that is not authored; where every row shares it, the header says it
        // once.
        let show_chip = !header
            && !matches!(row.provenance, Provenance::Authored)
            && ew_viewmodel::properties::shared_provenance(sheet).is_none();
        let error = props
            .error()
            .filter(|(r, _)| *r == row.key)
            .map(|(_, m)| m.to_owned());
        let description = Self::row_description(&value, &chip, reason.as_deref(), error.as_deref());
        // Doc 16a §6.8 (the mockup's `.prow`): rows of `size.row` with `space.4` side padding; the label left-aligned
        // in `type.small` and `color.text.secondary` in the `size.property_label` column, ellipsised with the whole
        // label in the tooltip; `space.3` to the value cell (`size.control.inline`); a nested row is indented by
        // `space.3` per level (16a sets no property indent).
        let t = crate::theme::current(ui.ctx());
        let width = ui.available_width();
        // The label column fits the widest label the sheet can show, between
        // `size.property_label` and `LABEL_CAP` of the row; it gives way to the widest value it can make
        // whole (a tag, a part number), below the widest single word of a label too. A label longer than its column
        // wraps at its words onto a second line and the row grows; one that still does not fit elides with
        // the whole label in its tooltip.
        let (label_column_width, indent) = (
            label_column(&t, width, self.label_need, &self.value_needs),
            t.space_3,
        );
        let depth = indent * f32::from(row.depth.saturating_sub(self.base_depth)).min(6.0);
        // A row with no value, that nothing edits or follows, has nothing to show in its value
        // column, so its label runs on across it (all but the last `size.control.inline`, where the "…" button
        // stands). The column and its cap stay for a row with a value.
        let valueless = value.is_empty()
            && !(row.actions.contains(&RowAction::Edit) || is_link(row) || row.link.is_some())
            && !props.edit().is_some_and(|e| e.row == row.key);
        let mut label_width = label_column_width;
        let natural = ui
            .painter()
            .layout_no_wrap(
                label.clone(),
                crate::theme::font(&t.type_small),
                crate::theme::NONE,
            )
            .size()
            .x;
        // The column is the sheet's, decided once (`label_need` holds the indent of the deepest row with the widest
        // label); a nested row's indent comes out of that column, so every value stands at one x.
        if valueless {
            let room = width - 2.0 * t.space_4 - t.space_3 - t.size_control_inline;
            label_width = label_width.max((depth + natural).min(room));
        }
        let galley = Self::label_galley(ui, &t, &label, natural, label_width, depth);
        // Doc 16a §6.8: a prose value too wide for its cell wraps at its words onto up to three
        // lines and the row grows with it; only a longer one is cut, its whole text in the tooltip.
        let editing = props.edit().is_some_and(|e| e.row == row.key);
        // A row with an entry in its actions menu (a row action, Go to source, Mark not used) has the "…" button and the
        // right-click menu.
        let menu = !row.actions.is_empty() || !shell.row_menu(&row.key).is_empty();
        // Its room is kept in every row with a chip too, so the chips stand in one column.
        let reserve = if menu || show_chip {
            t.size_control_inline + t.space_1
        } else {
            0.0
        };
        // A value with a link beside it (Label file's Change…) stays on one line and elides, so the link keeps its place
        // after it and before the chip: wrapped, the link stood over the chip.
        let prose = (!editing && !header && !is_link(row) && row.link.is_none())
            .then(|| {
                let value_w = width - 2.0 * t.space_4 - label_width - t.space_3 - reserve;
                if whole_uses(row) {
                    uses_layout(ui, &t, row, value_w)
                } else {
                    prose_layout(ui, &t, row, &value, value_w)
                }
            })
            .flatten();
        // The link beside the value, the Part row's Part details or the row's own (the Cabinet row's Change its
        // cabinet…), stands after the value, and under it where both do not fit on one line beside the chip or the uses
        // take more than one: the value is never cut for the link. A link that stands for an empty value stays in its
        // place.
        let details = (row.key == PART_ROW).then_some(self.part_details).flatten();
        let beside = match (details, &row.link) {
            (Some(_), _) => Some(strings::text(key!("action-part-details")).to_owned()),
            (None, Some(l)) if !header && !value.is_empty() => Some(strings::render(&l.label)),
            _ => None,
        };
        let link_below = beside.is_some_and(|words| {
            prose.is_some() || {
                let w = |s: &str| body_width(ui, &t, s);
                let room = width - 2.0 * t.space_4 - label_width - t.space_3 - reserve - 2.0 * t.space_icon;
                w(&value) + t.space_2 + w(&words) + chip_room(ui, &t, row).unwrap_or(0.0) > room
            }
        });
        let value_height = if link_below {
            value_lines(&t, prose.as_ref()) + t.size_control_inline + 2.0 * t.space_1
        } else {
            prose.as_ref().map_or(0.0, |p| p.height + 2.0 * t.space_1)
        };
        let row_height = t
            .size_row
            .max(galley.size().y + 2.0 * t.space_1)
            .max(value_height);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, row_height), Sense::hover());
        let group_id = Self::row_node(ui, row, menu, rect, &label, description, events);
        let selected = focused == Some(row.key.as_str());
        // The cursor row moved to (an arrow, Home, End, a row that takes the focus) scrolls into view, with the line
        // under it (a pin's name printed twice says where), once that line is laid out.
        let bring_into_view = selected && self.cursor_shown.as_deref() != Some(row.key.as_str());
        if bring_into_view {
            self.cursor_shown = Some(row.key.clone());
        }
        if selected {
            Self::paint_cursor(ui, &t, rect);
        } else if ui.rect_contains_pointer(rect) {
            ui.painter()
                .rect_filled(rect, crate::theme::SQUARE, t.state_hover.color32());
        }
        // F1 on the row: its place in the properties reference.
        crate::help::offer(ui, rect, || {
            (
                ew_viewmodel::help::property_topic(&section.kind, &row.path_for_label()),
                label.clone(),
            )
        });
        // Tertiary parts on `color.accent.subtle` are drawn in `color.text.secondary` (doc 16a §4.15).
        let tertiary = if selected {
            t.text_secondary
        } else {
            t.text_tertiary
        };
        let parts = RowParts {
            t: &t,
            row,
            label: &label,
            help: ew_viewmodel::properties::row_help(section, row),
            menu,
            value: &value,
            header,
            reason: &reason,
            chip: &chip,
            show_chip,
            // The chip's word: the source in one word, the whole text in the tooltip (doc 16a §6.8).
            word: chip_word(&row.provenance),
            tone: provenance_tone(&row.provenance),
            tertiary,
            group_id,
            rect,
            selected,
            prose: prose.as_ref(),
            // Where the label has run across the cell, the empty value's dash would overlap it.
            label_across: valueless && label_width > label_column_width,
            empty_act: ew_viewmodel::properties::empty_act(sheet, row),
            details,
            link_below,
        };
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(Vec2::new(t.space_4, 0.0)))
                .accessibility_parent(group_id)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.spacing_mut().interact_size.y = t.size_control_inline;
        child.spacing_mut().item_spacing.x = t.space_3;
        Self::label_button(&mut child, &parts, galley, label_width, depth, events);
        // Where the value cell (or its editor) starts: the choice list's left edge.
        let value_left = child.cursor().min.x;
        if editing {
            self.editor(&mut child, shell, row, &label, events);
        } else {
            Self::value_and_actions(&mut child, shell, &parts, events);
        }
        // Below the row: the line that says how its value is made (doc 12-3d §9), under the value cell in the secondary
        // colour, wrapped.
        let mut in_view = rect;
        let example = (selected || editing)
            .then(|| ew_viewmodel::properties::example(sheet, row))
            .flatten();
        let note = (row.note.as_ref().filter(|_| !header).map(strings::render))
            .or_else(|| example.map(str::to_owned));
        if let Some(note) = note {
            let line = ui.horizontal_top(|ui| {
                ui.add_space(value_left - rect.left() + t.space_icon);
                ui.add(
                    egui::Label::new(crate::components::styled(note, &t.type_small, t.text_secondary)).wrap(),
                );
            });
            in_view = in_view.union(line.response.rect);
        }
        if bring_into_view {
            ui.scroll_to_rect(in_view, None);
        }
        // Below the row: its error (doc 16a §6.1: the icon and the message in `color.error`, `type.small`), its choices, the
        // notes of the last commit, the popups.
        if let Some(e) = error {
            self.error_line(ui, shell, &parts, e, events);
        }
        // A list with no match opens no popup. The list starts under the value cell.
        if let Some(c) = props
            .choices()
            .filter(|c| c.row == row.key && !c.items.is_empty())
        {
            let anchor = egui::Rect::from_x_y_ranges(value_left..=rect.right() - t.space_4, rect.y_range());
            self.choices(ui, &t, &label, &row.key, anchor, c, events);
        } else if self.choices_rect.as_ref().is_some_and(|(r, _)| *r == row.key) {
            self.choices_rect = None;
        }
        match props.popup() {
            // The actions menu is a popup anchored on the row's "…" button (`actions_menu`), not drawn here.
            Some(Popup::MlText { row: r }) if *r == row.key => {
                self.mltext_popup(ui, sheet, row, events);
            }
            _ => {
                self.mltext.clear();
            }
        }
        if selected && !props.notes().is_empty() {
            for n in props.notes() {
                ui.label(RichText::new(strings::format(key!("props-notes"), &[&n])).small());
            }
        }
    }

    /// The row node's description: the value and the chip's text, then the read-only reason and the error when the
    /// row has them.
    fn row_description(value: &str, chip: &str, reason: Option<&str>, error: Option<&str>) -> String {
        let mut description = format!("{value}; {chip}");
        if let Some(r) = &reason {
            description.push_str(&format!("; {r}"));
        }
        if let Some(e) = &error {
            description.push_str(&format!("; {e}"));
        }
        description
    }

    /// The label laid out in its column `label_width` wide after the indent `depth`: wrapped at its words onto as many
    /// lines as it needs when its words fit the column (the row grows with them), else cut on one line.
    fn label_galley(
        ui: &Ui,
        t: &crate::theme::Tokens,
        label: &str,
        natural: f32,
        label_width: f32,
        depth: f32,
    ) -> std::sync::Arc<egui::Galley> {
        let mut job = egui::text::LayoutJob::single_section(
            label.to_owned(),
            egui::TextFormat::simple(crate::theme::font(&t.type_small), t.text_secondary.color32()),
        );
        // A label wraps at its words only; one with a word longer than its column is cut on one line (its
        // whole text in the tooltip), never broken inside the word.
        let widest_word = label
            .split_whitespace()
            .map(|word| {
                ui.painter()
                    .layout_no_wrap(
                        word.to_owned(),
                        crate::theme::font(&t.type_small),
                        crate::theme::NONE,
                    )
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max);
        job.wrap = if depth + natural > label_width && depth + widest_word <= label_width {
            egui::text::TextWrapping {
                max_width: label_width - depth,
                max_rows: usize::MAX,
                break_anywhere: false,
                overflow_character: None,
            }
        } else {
            egui::text::TextWrapping::truncate_at_width(label_width - depth)
        };
        ui.painter().layout_job(job)
    }

    /// The row's `Group` node over `rect`, named by the label with `description`; a right-click on the row opens its
    /// actions menu when it has one (`menu`). Returns the node's id.
    #[allow(clippy::too_many_arguments)]
    fn row_node(
        ui: &mut Ui,
        row: &PropRow,
        menu: bool,
        rect: egui::Rect,
        label: &str,
        description: String,
        events: &mut Vec<Event>,
    ) -> egui::Id {
        let group_id = ui.scope_id().with(("prop-row", &row.key));
        let group = ui.interact(rect, group_id, Sense::hover());
        let name = label.to_owned();
        group.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, &name));
        let desc = description;
        ui.ctx().accesskit_node_builder(group_id, |n| {
            n.set_description(desc);
        });
        // Doc 16a §6.8: a right-click anywhere on the row opens the same actions menu as its "…" button (on the
        // cursor row, so the menu anchors on that button).
        let right_click = ui.input(|i| {
            i.pointer.button_clicked(egui::PointerButton::Secondary)
                && i.pointer.interact_pos().is_some_and(|p| rect.contains(p))
        });
        if right_click && menu && ui.is_rect_visible(rect) {
            events.push(Event::Action("ui.focus", json!({"area": "properties"})));
            events.push(Event::Action("props.row", json!({"to": row.key})));
            events.push(Event::Action("props.row_menu", json!({})));
        }
        group_id
    }

    /// The cursor row: the Selected state of a tree row (doc 16a §6.6), `color.accent.subtle` and the 2-px accent bar.
    fn paint_cursor(ui: &Ui, t: &crate::theme::Tokens, rect: egui::Rect) {
        ui.painter()
            .rect_filled(rect, crate::theme::SQUARE, t.accent_subtle.color32());
        let bar = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + t.space_1),
            egui::pos2(rect.left() + t.focus_width, rect.bottom() - t.space_1),
        );
        ui.painter()
            .rect_filled(bar, crate::theme::radius(t.radius_mark), t.accent.color32());
    }

    /// The label column: the laid-out label in a button `label_width` wide (indented by `depth`), its whole text in
    /// the tooltip when it is cut; a click moves the cursor to the row.
    fn label_button(
        child: &mut Ui,
        p: &RowParts<'_>,
        galley: std::sync::Arc<egui::Galley>,
        label_width: f32,
        depth: f32,
        events: &mut Vec<Event>,
    ) {
        let t = p.t;
        // Beside a value on more than one line, the label stands at the value's first line.
        let height = if p.first_line() {
            p.cell_height()
        } else {
            t.size_control_inline
        };
        let (label_rect, label_button) = child.allocate_exact_size(
            Vec2::new(label_width, height.max(galley.size().y)),
            Sense::click(),
        );
        let label_name = middle(p.label);
        label_button
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, p.selected, &label_name));
        let elided = galley.elided;
        let line_y = if p.first_line() {
            label_rect.top() + t.size_control_inline / 2.0
        } else {
            label_rect.center().y
        };
        child.painter().galley(
            egui::pos2(label_rect.left() + depth, line_y - galley.size().y / 2.0),
            galley,
            t.text_secondary.color32(),
        );
        // The tooltip explains the row, after the whole label when the label is cut; an explanation ends with
        // how to open the row's place in the guide.
        let more = strings::text(key!("tooltip-learn-more"));
        let tip = match (elided, p.help) {
            (true, Some(help)) => Some(format!("{}\n{help}\n{more}", p.label)),
            (true, None) => Some(p.label.to_owned()),
            (false, help) => help.map(|help| format!("{help}\n{more}")),
        };
        let label_button = match tip {
            Some(tip) => label_button.tip(&tip),
            None => label_button,
        };
        Self::follow_focus(&label_button, p, events);
        if label_button.clicked() {
            events.push(Event::Action("ui.focus", json!({"area": "properties"})));
            events.push(Event::Action("props.row", json!({"to": p.row.key})));
        }
        // A double click on an editable row's label edits it, as a click on its value does (it chose the row only).
        if label_button.double_clicked() && p.row.actions.contains(&RowAction::Edit) {
            events.push(Event::Action("props.edit", json!({})));
        }
    }

    /// A part of a row the keyboard focused (Tab to its label, value, link, chip or "…") puts the row cursor on the row,
    /// so that the row's keys and what is typed next go there.
    fn follow_focus(response: &egui::Response, p: &RowParts<'_>, events: &mut Vec<Event>) {
        if response.gained_focus() && !p.selected {
            events.push(Event::Action("props.row", json!({"to": p.row.key})));
        }
    }

    /// The value cell of a row that is not being edited (a checkbox or a value) and its "…" button.
    fn value_and_actions(child: &mut Ui, shell: &ShellModel, p: &RowParts<'_>, events: &mut Vec<Event>) {
        let (t, row) = (p.t, p.row);
        // The value cell (doc 16a §6.8, the mockup's `.prow`: `96px 1fr`) takes the rest of the row up to its
        // `space.4` padding. The row's "…" button sits over the cell's right end, before a list's chevron, and is painted
        // only while it shows (the cursor row, hover, focus); its room is kept always, so that no chevron and no chip
        // moves under the pointer when the row is hovered, and in a row with a chip and no button too: one column.
        let actions_id = p.group_id.with("actions");
        let actions_on = p.menu
            && (p.selected
                || child.rect_contains_pointer(p.rect)
                || child.memory(|m| m.has_focus(actions_id)));
        let reserve = if p.menu || p.show_chip {
            t.size_control_inline + t.space_1
        } else {
            0.0
        };
        let value_w = child.available_width().max(t.size_control_inline);
        let value_rect =
            if let (FieldType::Bool, true) = (row.ty.inner(), row.actions.contains(&RowAction::Edit)) {
                Self::bool_cell(child, p, value_w, reserve, events)
            } else {
                Self::value_cell(child, shell, p, value_w, (reserve, actions_on), events)
            };
        if p.menu {
            Self::actions_button(child, shell, p, value_rect, actions_id, actions_on, events);
        }
    }

    /// A checkbox: a click sets the other value; the chip at the cell's right end. Returns the cell.
    fn bool_cell(
        child: &mut Ui,
        p: &RowParts<'_>,
        value_w: f32,
        reserve: f32,
        events: &mut Vec<Event>,
    ) -> egui::Rect {
        let (t, row) = (p.t, p.row);
        let area = egui::Rect::from_min_size(child.cursor().min, Vec2::new(value_w, t.size_control_inline));
        let mut on = matches!(&row.value, RowValue::One { json, .. } if json.as_bool() == Some(true));
        let was = on;
        let response = child
            .scope_builder(
                egui::UiBuilder::new()
                    .max_rect(area)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| ui.checkbox(&mut on, ""),
            )
            .inner;
        child.advance_cursor_after_rect(area);
        let name = p.label.to_owned();
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, was, &name));
        Self::follow_focus(&response, p, events);
        if on != was {
            events.push(Event::Action("ui.focus", json!({"area": "properties"})));
            events.push(Event::Action(
                "props.set",
                json!({"row": row.key, "value": if on { "yes" } else { "no" }}),
            ));
        }
        if p.show_chip {
            let chip_rect = crate::components::paint_provenance_chip(
                child,
                t,
                p.word,
                p.tone,
                egui::pos2(area.right() - t.space_icon - reserve, area.center().y),
            );
            let chip = child.interact(chip_rect, p.group_id.with("chip"), Sense::hover());
            if !p.chip.is_empty() {
                chip.tip(p.chip);
            }
        }
        area
    }

    /// The value cell (the mockup's `.val`): a click edits in place; a transparent 1-px border that turns
    /// `color.border.control` on hover; `space.icon` padding; an empty value is an em dash in
    /// `color.text.tertiary`; the provenance chip at the cell's right end. Returns the cell.
    fn value_cell(
        child: &mut Ui,
        shell: &ShellModel,
        p: &RowParts<'_>,
        value_w: f32,
        (reserve, actions_on): (f32, bool),
        events: &mut Vec<Event>,
    ) -> egui::Rect {
        let (t, row, value, header, prose) = (p.t, p.row, p.value, p.header, p.prose);
        let editable = !header && row.actions.contains(&RowAction::Edit);
        // A link row (Device) is a link in `color.accent` (doc 16a P4); a click follows it.
        let link = !header && !editable && is_link(row);
        // A wire's value its cable core gives takes a click, which says where it is changed.
        // So does a generated page's row that is changed elsewhere (its Form: Frame of the lists).
        let cable = !header
            && !editable
            && (shell.cable_row(&row.key).is_some() || shell.row_offer(&row.key).is_some());
        // The Potential row of a wire or an interruption point: a click types the potential's name on its own row.
        let defines = !header && !editable && row.source.is_some() && row.key.ends_with("/derived.potential");
        // A derived value a person may set (a wire's Cross-section): a click types its own value, as Enter does, so the
        // override is the row itself and not only an entry behind "…".
        let overridable = !header && !editable && !link && row.actions.contains(&RowAction::Override);
        // A click on a read-only value moves the row cursor there (no focus stop of its own): what is typed next goes to
        // that row and is refused with its reason, never into the row before (a text must not land in the date
        // row above).
        let (cell, response) = child.allocate_exact_size(
            Vec2::new(value_w, p.cell_height()),
            if editable || link || cable || defines {
                Sense::click()
            } else if header {
                Sense::hover()
            } else {
                Sense::CLICK
            },
        );
        // The middle of the value's line: the cell's, or its first line's over more lines or a link under it.
        let line_y = if p.first_line() {
            cell.top() + t.size_control_inline / 2.0
        } else {
            cell.center().y
        };
        // A group that is set is a heading over its members' values: no dash says it is not set.
        let set_group = matches!(row.ty.inner(), FieldType::Group(_)) && row.value != RowValue::Absent;
        let shown = if value.is_empty() && !header && !set_group {
            p.empty_act
                .unwrap_or_else(|| strings::text(key!("props-empty-value")))
                .to_owned()
        } else if let Some(prose) = prose {
            prose.text.clone()
        } else if whole_uses(row) {
            // The Part row's uses on one line: whole, never cut in their middle.
            value.to_owned()
        } else {
            middle(value)
        };
        // A value chosen from a list says so: a combo box with a chevron at the
        // cell's right end, always; one chosen in the part picker shows "…" there while the row's actions button is
        // not on show.
        let chooser = (!header)
            .then(|| ew_viewmodel::properties::value_chooser(row))
            .flatten();
        // The cell's node: the value (a combo box or a button while a click edits it), inside the row's group.
        let cell_name = shown.clone();
        let role = if chooser == Some(ValueChooser::List) {
            egui::Role::ComboBox
        } else if editable || defines {
            egui::Role::Button
        } else if link || cable {
            // A value a click answers is a link with a name (a core's value said nothing to a screen reader).
            egui::Role::Link
        } else {
            egui::Role::Label
        };
        response.widget_info(|| egui::WidgetInfo::labeled(role, true, &cell_name));
        Self::follow_focus(&response, p, events);
        if role == egui::Role::ComboBox {
            // Its list opens with the editor, which stands in the cell's place.
            child
                .ctx()
                .accesskit_node_builder(response.id, |n| n.set_expanded(false));
        }
        if (editable || defines) && response.hovered() {
            child.painter().rect_stroke(
                cell,
                crate::theme::radius(t.radius_sm),
                crate::theme::stroke(t.border_width, t.border_control),
                egui::StrokeKind::Inside,
            );
        }
        let mut text_right = cell.right() - t.space_icon;
        match chooser {
            Some(ValueChooser::List) => {
                let icon = egui::Rect::from_min_size(
                    egui::pos2(text_right - t.icon_sm, line_y - t.icon_sm / 2.0),
                    Vec2::splat(t.icon_sm),
                );
                crate::command_bar::paint_icon(
                    child,
                    "chevron-down",
                    icon,
                    t.text_secondary.color32(),
                    t.icon_stroke,
                );
                text_right = icon.left() - t.space_1 - reserve;
            }
            Some(ValueChooser::Picker) => {
                let icon = egui::Rect::from_min_size(
                    egui::pos2(text_right - t.icon_sm, line_y - t.icon_sm / 2.0),
                    Vec2::splat(t.icon_sm),
                );
                if !actions_on {
                    crate::command_bar::paint_icon(
                        child,
                        "dots",
                        icon,
                        t.text_secondary.color32(),
                        t.icon_stroke,
                    );
                }
                text_right -= reserve.max(t.icon_sm + t.space_1);
            }
            None => text_right -= reserve,
        }
        let mut on_chip = false;
        // The chip of an overridden or frozen value is a button that resets it (doc 16a §6.8): a Tab stop named by
        // what it does, which Enter and Space press as a click does.
        let resets = match row.provenance {
            Provenance::Overridden { .. } if row.actions.contains(&RowAction::Reset) => {
                Some((RowAction::Reset, "reset"))
            }
            Provenance::Frozen { .. } if row.actions.contains(&RowAction::Unfreeze) => {
                Some((RowAction::Unfreeze, "unfreeze"))
            }
            _ => None,
        };
        if p.show_chip {
            // Under a wrapped prose value the chip stands on its own line at the cell's right end.
            let at = match prose {
                Some(_) => egui::pos2(
                    cell.right() - t.space_icon - reserve,
                    cell.bottom() - t.size_chip / 2.0,
                ),
                None => egui::pos2(text_right, line_y),
            };
            let chip_rect = crate::components::paint_provenance_chip(child, t, p.word, p.tone, at);
            if prose.is_none() {
                text_right = chip_rect.left() - t.space_2;
            }
            match resets {
                Some((action, word)) => {
                    let chip = child.interact(chip_rect, p.group_id.with("reset-chip"), Sense::click());
                    let name = ew_viewmodel::properties::action_label(action);
                    chip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                    Self::follow_focus(&chip, p, events);
                    crate::components::focus_ring(child, &chip, t.radius_sm);
                    if chip.hovered() {
                        child.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if chip.tip(p.chip).clicked() {
                        events.push(Event::Action("ui.focus", json!({"area": "properties"})));
                        events.push(Event::Action("props.row", json!({"to": row.key})));
                        events.push(Event::Action(
                            "props.action",
                            json!({ "row": row.key, "action": word }),
                        ));
                    }
                }
                None => on_chip = response.hover_pos().is_some_and(|p| chip_rect.contains(p)),
            }
        }
        // Read against set (doc 16a §6.8): a value a click sets in `color.text.primary`, a read-only one in
        // `color.text.secondary`, a link in the accent; a derived or inherited one in italics beside its chip.
        let colour = if value.is_empty() {
            p.tertiary
        } else if link {
            t.accent
        } else if editable || cable || defines || overridable {
            t.text_primary
        } else {
            t.text_secondary
        };
        // The value ellipsised at the chip (or the cell's end), the whole value in the tooltip.
        let mut format = egui::TextFormat::simple(crate::theme::font(&t.type_body), colour.color32());
        format.italics = !value.is_empty()
            && matches!(
                row.provenance,
                Provenance::Derived { .. } | Provenance::Inherited { .. }
            );
        if link && response.hovered() {
            format.underline = crate::theme::stroke(t.border_width, t.accent);
            child.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        // Where the label has run across the cell, the empty value's dash would overlap it. Where the row's link stands
        // for its empty value (a strip's Accessories, "2 end brackets · 1 end plate"), the dash would say it is not set.
        let painted = if p.label_across || (value.is_empty() && !header && row.link.is_some()) {
            String::new()
        } else if let Some(painted) = prose.and_then(|p| p.painted.as_ref()) {
            painted.clone()
        } else {
            shown.clone()
        };
        // A link the row offers beside its value ("Select them", "Show on 902", the Part row's Part details), in the
        // accent, after the value.
        let details = p.details.map(|id| {
            (
                id,
                strings::text(key!("action-part-details")).to_owned(),
                child.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false)),
            )
        });
        let row_link = (!header).then_some(row.link.as_ref()).flatten().map(|l| {
            let words = strings::render(&l.label);
            let galley = child.painter().layout_no_wrap(
                words.clone(),
                crate::theme::font(&t.type_body),
                t.accent.color32(),
            );
            (l, words, galley)
        });
        if let Some((_, _, g)) = row_link.as_ref().filter(|_| !p.link_below) {
            text_right -= g.size().x + t.space_2;
        }
        let details = details.map(|(id, words, open)| {
            let g = child.painter().layout_no_wrap(
                words.clone(),
                crate::theme::font(&t.type_body),
                t.accent.color32(),
            );
            if !p.link_below {
                text_right -= g.size().x + t.space_2;
            }
            (id, words, open, g)
        });
        let mut job = egui::text::LayoutJob::single_section(painted, format);
        let text_width = (text_right - cell.left() - t.space_icon).max(0.0);
        job.wrap = match prose {
            Some(p) => prose_wrapping(text_width, p.rows),
            None => egui::text::TextWrapping::truncate_at_width(text_width),
        };
        let galley = child.painter().layout_job(job);
        let cut = galley.elided || prose.is_some_and(|p| p.cut);
        let top = match prose {
            Some(_) => cell.top(),
            None => line_y - galley.size().y / 2.0,
        };
        let value_end = cell.left() + t.space_icon + galley.size().x;
        child.painter().galley(
            egui::pos2(cell.left() + t.space_icon, top),
            galley,
            colour.color32(),
        );
        // A link after the value, or under it, at its start, where beside it the value would be cut.
        let link_at = |size: Vec2| {
            if p.link_below {
                egui::pos2(
                    cell.left() + t.space_icon,
                    cell.top() + value_lines(t, prose) + 0.5 * t.size_control_inline - size.y / 2.0,
                )
            } else {
                egui::pos2(value_end + t.space_2, line_y - size.y / 2.0)
            }
        };
        if let Some((l, words, g)) = row_link {
            let at = link_at(g.size());
            let rect = egui::Rect::from_min_size(at, g.size());
            let link = child.interact(rect, p.group_id.with("row-link"), Sense::click());
            link.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &words));
            Self::follow_focus(&link, p, events);
            if link.hovered() {
                child.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                child.painter().hline(
                    rect.x_range(),
                    rect.bottom(),
                    crate::theme::stroke(t.border_width, t.accent),
                );
            }
            child.painter().galley(at, g, t.accent.color32());
            if link.clicked() {
                for (action, params) in &l.actions {
                    events.push(Event::Action(action, params.clone()));
                }
            }
        }
        if let Some((id, words, open, g)) = details {
            let at = link_at(g.size());
            let rect = egui::Rect::from_min_size(at, g.size());
            let link = child.interact(rect, p.group_id.with("part-details"), Sense::click());
            link.widget_info(|| egui::WidgetInfo::selected(egui::Role::Link, true, open, &words));
            Self::follow_focus(&link, p, events);
            if link.hovered() {
                child.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                child.painter().hline(
                    rect.x_range(),
                    rect.bottom(),
                    crate::theme::stroke(t.border_width, t.accent),
                );
            }
            child.painter().galley(at, g, t.accent.color32());
            if link.clicked() {
                child.ctx().data_mut(|d| d.insert_temp(id, !open));
            }
        }
        // The tooltip: the chip's whole text over the chip, else a long value's whole text, a read-only value's reason
        // under it.
        let long = (cut || (prose.is_none() && value.chars().count() > MAX_SHOWN)).then(|| value.to_owned());
        let tip = if on_chip {
            Some(p.chip.to_owned()).filter(|c| !c.is_empty())
        } else if link {
            // The canvas link's hint: "Click or F: go to -201U7", the key from the keymap.
            Some(ew_viewmodel::status::follow_hint(shell, value, "props.follow"))
        } else if let Some(reference) = profile_reference(row) {
            // The Address profile row reads the profile's name; its reference, the
            // chooser's secondary line, is the tooltip.
            Some(reference)
        } else if !editable && !header {
            match (long, p.reason.clone()) {
                (Some(long), Some(reason)) => Some(format!("{long}\n\n{reason}")),
                (long, reason) => reason.or(long),
            }
        } else {
            long
        };
        let response = match tip {
            Some(tip) => response.tip(tip),
            None => response,
        };
        if response.clicked() {
            events.push(Event::Action("ui.focus", json!({"area": "properties"})));
            events.push(Event::Action("props.row", json!({"to": row.key})));
            if link {
                events.push(Event::Action("props.follow", json!({"row": row.key})));
            } else if editable || cable || defines || overridable {
                events.push(Event::Action("props.edit", json!({})));
            }
        }
        cell
    }

    /// The actions menu: one "…" button over the value cell's right end (before the chevron of a list), drawn on the
    /// cursor row, on hover and on focus; a click opens its menu (or closes it), and an open menu is drawn under it.
    fn actions_button(
        child: &Ui,
        shell: &ShellModel,
        p: &RowParts<'_>,
        value_rect: egui::Rect,
        actions_id: egui::Id,
        actions_on: bool,
        events: &mut Vec<Event>,
    ) {
        let (t, row) = (p.t, p.row);
        let props = shell.property_grid();
        let id = actions_id;
        // A list's chevron keeps the end of the cell: a click on it is a click on it, hovered or not.
        let chevron = match ew_viewmodel::properties::value_chooser(row) {
            Some(ValueChooser::List) if !p.header => t.space_icon + t.icon_sm + t.space_1,
            _ => 0.0,
        };
        let r = egui::Rect::from_min_size(
            egui::pos2(
                value_rect.right() - chevron - t.size_control_inline,
                value_rect.top(),
            ),
            Vec2::splat(t.size_control_inline),
        );
        let name = strings::format(key!("props-row-menu"), &[p.label]);
        let response = crate::command_bar::button_response(
            child,
            id,
            r,
            crate::command_bar::Spec {
                name: &name,
                shortcut: "",
                enabled: true,
                checked: None,
                sense: Sense::click(),
            },
        );
        Self::follow_focus(&response, p, events);
        if actions_on || response.has_focus() {
            crate::command_bar::state_overlay(child, t, &response, true, t.radius_sm);
            let icon = egui::Rect::from_center_size(r.center(), Vec2::splat(t.icon_sm));
            crate::command_bar::paint_icon(child, "dots", icon, t.text_secondary.color32(), t.icon_stroke);
        }
        let response = response.tip(&name);
        let open = matches!(
            props.popup(),
            Some(ew_viewmodel::properties::Popup::Actions { row: r, .. }) if *r == row.key
        );
        if response.clicked() {
            events.push(Event::Action("ui.focus", json!({"area": "properties"})));
            if open {
                // A second click on "…" closes its menu.
                events.push(Event::Action("props.cancel", json!({})));
            } else {
                events.push(Event::Action("props.row", json!({"to": row.key})));
                events.push(Event::Action("props.row_menu", json!({})));
            }
        } else if let Some(Popup::Actions { index, .. }) = props.popup().filter(|_| open) {
            actions_menu(t, &response, &name, &shell.row_menu(&row.key), *index, events);
        }
    }

    /// The row's error under it, the icon at its first line, brought into view once when it is new; a refused
    /// tag-letter edit's proposal as a button under it.
    fn error_line(
        &mut self,
        ui: &mut Ui,
        shell: &ShellModel,
        p: &RowParts<'_>,
        e: String,
        events: &mut Vec<Event>,
    ) {
        let props = shell.property_grid();
        let (t, row) = (p.t, p.row);
        // The message wraps inside the panel (never cut at its edge), its icon at the first line.
        let shown = Some((row.key.clone(), e.clone()));
        let line = ui.horizontal_top(|ui| {
            ui.add_space(t.space_4);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(t.icon_sm), Sense::hover());
            crate::icons::paint(
                ui.painter(),
                crate::icons::IconId::circle_x,
                r,
                t.error.color32(),
                t.icon_stroke,
            );
            ui.add(egui::Label::new(crate::components::styled(e, &t.type_small, t.error)).wrap());
        });
        // A new error brings its row and its line into view (in a 1280 × 800 window it lay below the
        // pane's edge); the pane's scrolling is the user's again after that.
        if self.error_shown != shown {
            ui.scroll_to_rect(p.rect.union(line.response.rect), None);
            self.error_shown = shown;
        }
        // FR-NUM-029: a refused tag-letter edit offers its proposal as one button, which takes it.
        if let Some(prop) = props.tag_proposal().filter(|prop| prop.row == row.key) {
            ui.horizontal(|ui| {
                ui.add_space(t.space_4 + t.icon_sm);
                // "Join -K1" and "Use -102F3" are Secondary buttons.
                let clicked = crate::components::button(
                    ui,
                    crate::components::Kind::Secondary,
                    &prop.button_text(),
                    None,
                    0.0,
                )
                .clicked();
                if clicked {
                    events.push(Event::Action("props.accept_tag_proposal", json!({})));
                }
            });
        }
        // A wire's value its cable core gives: the button that goes to the cable.
        if let Some(tag) = shell.cable_row(&row.key) {
            ui.horizontal(|ui| {
                ui.add_space(t.space_4 + t.icon_sm);
                let words = strings::format(key!("props-change-at-cable"), &[&tag]);
                if crate::components::button(ui, crate::components::Kind::Secondary, &words, None, 0.0)
                    .clicked()
                {
                    events.push(Event::Action("props.follow", json!({ "row": row.key })));
                }
            });
        }
        // A generated page's row: the button that goes to where it is changed.
        if let Some(offer) = shell.row_offer(&row.key) {
            ui.horizontal(|ui| {
                ui.add_space(t.space_4 + t.icon_sm);
                if crate::components::button(ui, crate::components::Kind::Secondary, &offer.label, None, 0.0)
                    .clicked()
                {
                    for (action, params) in offer.steps {
                        events.push(Event::Action(action, params));
                    }
                }
            });
        }
    }

    /// The options of a choice editor (a combo for enums and colours, a filtered picker for parts and structure nodes)
    /// and the readings of an ambiguous number: a list box in a popup over the grid, Up and Down move the highlight,
    /// Enter or a click chooses. The popup (doc 16a §6.22's look: `color.surface.raised`,
    /// `elevation.1`, `radius.md`, `space.2` padding, rows of `size.row`, at most `size.chooser` rows before it
    /// scrolls) opens under the row when it fits above the status bar, else over it, and is clamped to the window's
    /// free area (no part of it under the status bar or outside the window): `choices_placement`.
    #[allow(clippy::too_many_arguments)]
    fn choices(
        &mut self,
        ui: &mut Ui,
        t: &crate::theme::Tokens,
        label: &str,
        key: &str,
        anchor: egui::Rect,
        c: &ew_viewmodel::properties::Choices,
        events: &mut Vec<Event>,
    ) {
        let bound = ui
            .data(|d| d.get_temp::<egui::Rect>(free_area_id()))
            .unwrap_or_else(|| ui.ctx().content_rect());
        let width = anchor
            .width()
            .clamp(t.size_chooser_min_width, t.size_chooser_max_width);
        let rows = c.items.len().min(t.size_chooser_rows as usize).max(1);
        // An item with a secondary line (an address profile's reference under its name) is two lines tall.
        let row_height = if c.details.is_empty() {
            t.size_row
        } else {
            2.0 * t.space_1 + t.type_body.line + t.type_small.line
        };
        let content = row_height * rows as f32;
        let pad = t.space_2 + t.border_width;
        let (pos, max_height) = choices_placement(anchor, bound, width, content, pad, t.space_1);
        let list_id = ui.scope_id().with(("prop-choices", key));
        let mut chose = false;
        // Managed egui::Popup anchored at `pos` (doc 16a §6.29 item 2): participates in Popup::is_any_open,
        // outside-click dismissal and Escape-first dismissal, so clicks outside never leak to the canvas and
        // modal dialogs paint above it.
        let shown = egui::Popup::new(
            list_id.with("popup"),
            ui.ctx().clone(),
            egui::PopupAnchor::Position(pos),
            ui.layer_id(),
        )
        .open(true)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(crate::components::popover_frame(t))
        .width(width - 2.0 * pad)
        .show(|ui| {
            let list_name = strings::format(key!("props-options"), &[label]);
            let paint = |ui: &Ui, i: usize, r: egui::Rect| {
                let text = &c.items[i].0;
                if let Some(detail) = c.details.get(i) {
                    let top = r.top() + t.space_1;
                    ui.painter().text(
                        egui::pos2(r.left() + t.space_2, top),
                        egui::Align2::LEFT_TOP,
                        text,
                        crate::theme::font(&t.type_body),
                        t.text_primary.color32(),
                    );
                    ui.painter().text(
                        egui::pos2(r.left() + t.space_2, top + t.type_body.line),
                        egui::Align2::LEFT_TOP,
                        detail,
                        crate::theme::font(&t.type_small),
                        t.text_secondary.color32(),
                    );
                } else {
                    ui.painter().text(
                        egui::pos2(r.left() + t.space_2, r.center().y),
                        egui::Align2::LEFT_CENTER,
                        text,
                        crate::theme::font(&t.type_body),
                        t.text_primary.color32(),
                    );
                }
            };
            let sizes = (width - 2.0 * pad, max_height, row_height);
            let rows = (c.items.len(), c.index);
            let name = |i: usize| c.items[i].0.clone();
            if let Some(i) =
                crate::components::chooser_list(ui, t, list_id, &list_name, sizes, rows, name, paint)
            {
                chose = true;
                events.push(Event::Action("props.choose", json!({ "index": i })));
            }
        });
        self.choices_rect = shown.as_ref().map(|s| (key.to_owned(), s.response.rect));
        if !chose
            && shown.is_some_and(|s| s.response.should_close())
            && !ui.input(|i| i.pointer.interact_pos().is_some_and(|p| anchor.contains(p)))
        {
            events.push(Event::Action("props.cancel", json!({})));
        }
    }

    /// The row's editor: a text input labelled by the field. Enter, Tab and leaving it commit; Escape cancels the edit
    /// (`props.cancel`); Shift+Enter opens the multi-language popup.
    fn editor(
        &mut self,
        ui: &mut Ui,
        shell: &ShellModel,
        row: &PropRow,
        label: &str,
        events: &mut Vec<Event>,
    ) {
        let Some(edit) = shell.property_grid().edit() else {
            return;
        };
        let targets = shell
            .property_grid()
            .sheet()
            .and_then(|sheet| ew_viewmodel::properties::find_row(sheet, &row.key))
            .map(|(section, _)| section.targets.clone())
            .unwrap_or_default();
        let session = (targets, row.key.clone());
        let fresh = self.editing.as_ref() != Some(&session);
        if fresh || (!ui.ctx().text_edit_focused() && self.buffer != edit.buffer) {
            self.buffer.clone_from(&edit.buffer);
            self.editing = Some(session);
        }
        let shift_enter = ui.input(|i| i.modifiers.shift && i.key_pressed(Key::Enter));
        let enter = ui.input(|i| !i.modifiers.shift && i.key_pressed(Key::Enter));
        let escape = ui.input(|i| i.key_pressed(Key::Escape));
        // A choice editor's options: Up and Down move the highlight; Enter then chooses it.
        let choices = shell.property_grid().choices().filter(|c| c.row == row.key);
        let highlighted = choices.is_some_and(|c| c.index.is_some());
        if choices.is_some() {
            if ui
                .ctx()
                .input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown))
            {
                events.push(Event::Action("props.choose", json!({"step": 1})));
            } else if ui
                .ctx()
                .input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp))
            {
                events.push(Event::Action("props.choose", json!({"step": -1})));
            }
        }
        let t = crate::theme::current(ui.ctx());
        // An editor opened on the stored value (Enter, F2, Edit) starts with the whole text
        // selected, so typing replaces it ("-101K2" then "-101K1" gave "-101K2-101K1"); one opened by typing keeps
        // its caret after the typed text.
        // The selection is set once the field holds the focus (egui collapses a selection of an unfocused field).
        let field_id = ui.make_persistent_id(("props-editor", row.key.as_str()));
        // A date's hint is an example in the project's date format.
        let hint = match row.ty.inner() {
            FieldType::Date => shell.date_hint(),
            _ => label.to_owned(),
        };
        // A fresh field holds the focus before it reads this frame's keys: a character typed in the frame the field
        // opens (the one after the character that opened it) goes into it, not lost ("24 V DC" must not become
        // "2 V DC").
        if fresh {
            ui.memory_mut(|m| m.request_focus(field_id));
            self.tabbed = None;
        }
        // The value cell in its editing look, the one cell editor of every grid of the window (doc 16a §6.8, §6.21).
        let cell = egui::Rect::from_min_max(
            egui::pos2(ui.cursor().min.x, ui.max_rect().top()),
            ui.max_rect().right_bottom(),
        );
        // The text where the value's stands at rest, `space.icon` into its cell (`value_cell`).
        let field = crate::components::paint_cell_editor(ui.painter(), &t, cell, cell.left() + t.space_icon);
        // The field is exactly `field` high, so that its centred text keeps the cell's middle.
        ui.spacing_mut().interact_size.y = field.height();
        let response = ui.put(
            field,
            TextEdit::singleline(&mut self.buffer)
                .id(field_id)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .desired_width(f32::INFINITY)
                // The text centred in its field, as the value's is in its cell.
                .align(egui::Align2::LEFT_CENTER)
                .hint_text(hint),
        );
        let name = label.to_owned();
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &name));
        // A bus port's address or termination says its form under the editor.
        if let Some(hint) = shell.property_edit_hint() {
            crate::components::show_tip(ui.ctx(), egui::containers::Tooltip::for_widget(&response), &hint);
        }
        // Escape in an open field cancels the edit, whether or not the field still holds the focus (egui drops
        // it on Escape before the frame, and a refused Enter leaves the field without it until it is focused again);
        // the window's keys leave Escape to the field (`App::route_keys`). A popup's or an ambiguity's Escape is the
        // shell's `ui.dismiss`, which closes them first.
        let open_field = shell.property_grid().popup().is_none()
            && shell
                .property_grid()
                .choices()
                .is_none_or(|c| c.kind == ChoiceKind::Options);
        if open_field {
            self.field_now = true;
            if escape {
                self.editing = None;
                response.surrender_focus();
                events.push(Event::Action("props.cancel", json!({})));
                return;
            }
        }
        if fresh {
            response.request_focus();
            // An editor opened on a row out of view (F2, `props.edit`) brings its row into view first, so the field
            // and its choice list show by the row.
            response.scroll_to_me(None);
        }
        if response.gained_focus() && edit.initial.as_deref() == Some(self.buffer.as_str()) {
            let mut state = egui::text_edit::TextEditState::load(ui.ctx(), field_id).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::select_all_str(&self.buffer)));
            state.store(ui.ctx(), field_id);
            ui.ctx().request_repaint();
        }
        let sent = events.len();
        if response.changed() {
            events.push(Event::Action("props.input", json!({ "text": self.buffer })));
        }
        // A pointer press on the options takes the field's focus: the click chooses, the focus loss commits nothing.
        let on_options = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| {
            self.choices_rect
                .as_ref()
                .is_some_and(|(r, rect)| *r == row.key && rect.contains(p))
        });
        if response.lost_focus() && on_options && !escape {
            return;
        }
        let tab = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key {
                    key: Key::Tab,
                    pressed: true,
                    modifiers,
                    ..
                } => Some(modifiers.shift),
                _ => None,
            })
        });
        if tab.is_some() && (response.has_focus() || response.lost_focus()) {
            self.tabbed = tab;
        }
        if response.lost_focus() {
            self.editing = None;
            if escape {
                events.push(Event::Action("props.cancel", json!({})));
            } else if shift_enter {
                events.push(Event::Action("props.mltext", json!({"row": row.key})));
            } else if highlighted || (enter && choices.is_some()) {
                // Enter under open choices takes the highlighted one; the shell says when there is none to take.
                events.push(Event::Action("props.choose", json!({})));
            } else {
                // Tab takes the value and opens the next row's field, Shift+Tab the one before.
                let mut params = match self.tabbed.take() {
                    Some(false) => json!({"step": 1}),
                    Some(true) => json!({"step": -1}),
                    // Enter says the value is meant, also one on show that nobody typed.
                    None if enter => json!({"confirm": true}),
                    None => json!({}),
                };
                // The commit runs first in its frame, so it carries the text, and nothing of the field runs after it.
                events.truncate(sent);
                params["text"] = json!(self.buffer);
                events.push(Event::left("props.commit", params));
            }
        }
    }

    /// The multi-language popup: a "Neutral" row and one row per project language, source first; leaving a
    /// row with another text sets it, Escape cancels.
    fn mltext_popup(&mut self, ui: &mut Ui, sheet: &PropertySheet, row: &PropRow, events: &mut Vec<Event>) {
        let current = match &row.value {
            RowValue::One { json, .. } => json.clone(),
            _ => serde_json::Value::Null,
        };
        let stored = |lang: Option<&String>| match lang {
            Some(lang) => current.get(lang).and_then(|v| v.as_str()),
            None => current.as_str(),
        };
        let stored = |lang: Option<&String>| stored(lang).unwrap_or_default().to_owned();
        if self.mltext.is_empty() {
            self.mltext.push((None, stored(None)));
            for lang in &sheet.languages {
                self.mltext.push((Some(lang.clone()), stored(Some(lang))));
            }
        }
        for (lang, text) in &mut self.mltext {
            ui.horizontal(|ui| {
                let name = lang
                    .clone()
                    .unwrap_or_else(|| strings::text(key!("props-neutral")).to_owned());
                ui.label(&name);
                let response = ui.add(TextEdit::singleline(text).hint_text(name.clone()));
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &name));
                let enter = ui.input(|i| i.key_pressed(Key::Enter));
                if response.lost_focus()
                    && (enter || *text != stored(lang.as_ref()))
                    && !crate::components::cancelled(ui)
                {
                    let mut params = json!({"row": row.key, "text": text});
                    if let Some(l) = lang {
                        params["lang"] = json!(l);
                    }
                    events.push(Event::left("props.mltext", params));
                }
            });
        }
    }
}

/// The key of the window's free area in the context's memory.
fn free_area_id() -> egui::Id {
    egui::Id::NULL.with("properties-free-area")
}

/// Remembers `ui`'s rectangle, the central panel's (the window less the command bar, the rails and the status bar),
/// as the area a property popup must stay inside this frame.
pub(crate) fn remember_free_area(ui: &Ui) {
    let rect = ui.max_rect();
    ui.data_mut(|d| d.insert_temp(free_area_id(), rect));
}

/// Where the options popup of a choice editor opens (the top-left corner) and how high its list may be before it
/// scrolls: under `anchor` (the row's value cell) when the list's `content` height and its frame (`pad` on each side) fit between
/// the row and `bound`'s bottom (the status bar), else over the row when they fit above it, else on the side with
/// more room with the list cut to that room. `gap` separates the popup from the row. The popup is `width` wide, its
/// left edge at the anchor's, moved left as far as needed to stay inside `bound`.
pub(crate) fn choices_placement(
    anchor: egui::Rect,
    bound: egui::Rect,
    width: f32,
    content: f32,
    pad: f32,
    gap: f32,
) -> (egui::Pos2, f32) {
    let full = content + 2.0 * pad;
    let below = bound.bottom() - (anchor.bottom() + gap);
    let above = (anchor.top() - gap) - bound.top();
    let x = anchor.left().min(bound.right() - width).max(bound.left());
    if full <= below {
        (egui::pos2(x, anchor.bottom() + gap), content)
    } else if full <= above {
        (egui::pos2(x, anchor.top() - gap - full), content)
    } else if below >= above {
        (egui::pos2(x, anchor.bottom() + gap), (below - 2.0 * pad).max(0.0))
    } else {
        (egui::pos2(x, bound.top()), (above - 2.0 * pad).max(0.0))
    }
}

/// Whether `row` is a link the grid follows: a device link with a value.
fn is_link(row: &PropRow) -> bool {
    matches!(row.ty.inner(), FieldType::Link { kind } if kind == "device")
        && matches!(&row.value, RowValue::One { json, .. } if json.is_string())
}

/// Whether the row `key` of the shell's sheet is a link the grid follows ([`is_link`]) or offers one beside its value.
fn link_row(shell: &ShellModel, key: &str) -> bool {
    shell
        .property_grid()
        .sheet()
        .and_then(|sheet| ew_viewmodel::properties::find_row(sheet, key))
        .is_some_and(|(_, row)| is_link(row) || row.link.is_some())
}

/// The focused row's key and value when it is an editable boolean (Space toggles it).
fn bool_row(shell: &ShellModel, key: &str) -> Option<(String, bool)> {
    let sheet = shell.property_grid().sheet()?;
    let (_, row) = ew_viewmodel::properties::find_row(sheet, key)?;
    if !matches!(row.ty.inner(), FieldType::Bool) || !row.actions.contains(&RowAction::Edit) {
        return None;
    }
    let on = matches!(&row.value, RowValue::One { json, .. } if json.as_bool() == Some(true));
    Some((row.key.clone(), on))
}

/// Whether `s` is one of the grid's own keys (the arrows, Home, End, Enter, Insert, Delete, Ctrl+F for its filter),
/// which a global chord must not take while the grid has the focus.
pub fn is_grid_key(s: &egui::KeyboardShortcut) -> bool {
    if s.modifiers == Modifiers::COMMAND && s.logical_key == Key::F {
        return true;
    }
    let plain = s.modifiers == Modifiers::NONE;
    let alt_arrow = s.modifiers == Modifiers::ALT && matches!(s.logical_key, Key::ArrowUp | Key::ArrowDown);
    let grid = matches!(
        s.logical_key,
        Key::ArrowUp
            | Key::ArrowDown
            | Key::ArrowLeft
            | Key::ArrowRight
            | Key::Home
            | Key::End
            | Key::Enter
            | Key::Insert
            | Key::Delete
            | Key::Space
    );
    (plain && grid) || alt_arrow
}

/// The row's actions menu (doc 16a §6.8, §6.13): a popup menu anchored on the row's "…" button (`anchor`),
/// named `name`; one row of `size.row` per action with an empty 16-px icon column and its label, the highlighted one
/// (`index`, Up and Down: `props.row_menu`) and the hovered one under the hover overlay, never the accent. A click
/// chooses (`props.choose`); a click elsewhere or Escape closes it (`props.cancel`).
fn actions_menu(
    t: &crate::theme::Tokens,
    anchor: &egui::Response,
    name: &str,
    items: &[ew_viewmodel::properties::RowMenuItem],
    index: usize,
    events: &mut Vec<Event>,
) {
    let config = crate::menu::menu_config(t);
    let mut chose = false;
    let shown = egui::Popup::menu(anchor)
        .open(true)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .style(config.style.clone())
        .accessible_name(name)
        .width(t.size_chooser_min_width)
        .show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, a) in items.iter().enumerate() {
                let label = ew_viewmodel::properties::menu_label(*a);
                let (r, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), t.size_row), Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::MenuItem, true, i == index, label)
                });
                if i == index || response.hovered() {
                    ui.painter()
                        .rect_filled(r, crate::theme::radius(t.radius_sm), t.state_hover.color32());
                }
                ui.painter().text(
                    egui::pos2(r.left() + t.space_2 + t.icon_sm + t.space_2, r.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    crate::theme::font(&t.type_body),
                    t.text_primary.color32(),
                );
                // An entry whose label does not say what it does says it on hover (Make variable).
                let response = match ew_viewmodel::properties::menu_tip(*a) {
                    Some(tip) => response.tip(tip),
                    None => response,
                };
                if response.clicked() {
                    chose = true;
                    events.push(Event::Action("props.choose", json!({ "index": i })));
                }
            }
        });
    if !chose && shown.is_some_and(|s| s.response.should_close()) {
        events.push(Event::Action("props.cancel", json!({})));
    }
}

/// A section's divider of the generic face over several kinds: top margin, 1-px `color.border.subtle` top rule, and
/// uppercase `type.label` heading.
fn section_divider(ui: &mut Ui, t: &crate::theme::Tokens, title: &str) {
    ui.add_space(t.space_3);
    let y = ui.cursor().top();
    let x_range = ui.available_rect_before_wrap().x_range();
    ui.painter()
        .hline(x_range, y, crate::theme::stroke(t.border_width, t.border_subtle));
    ui.add_space(t.space_2);
    let heading = title.to_uppercase();
    let font = crate::theme::font(&crate::theme::TypeToken {
        semibold: true,
        ..t.type_label
    });
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), t.type_label.line + t.space_1),
        Sense::hover(),
    );
    ui.painter().text(
        egui::pos2(rect.left() + t.space_4, rect.center().y),
        egui::Align2::LEFT_CENTER,
        heading,
        font,
        t.text_tertiary.color32(),
    );
}

/// A topic's line (doc 16a §6.8, the mockup's `.psec`): `size.row` high with `space.4` side padding, a chevron, the
/// title in `type.small` SemiBold and, while it is closed, the summary of its values in `color.text.secondary` after
/// it, cut with an ellipsis (whole in the tooltip). A click anywhere on it opens or closes it, as Enter and Space do.
fn topic_line(ui: &mut Ui, t: &crate::theme::Tokens, topic: &TopicLine) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), t.size_row), Sense::hover());
    let id = ui.scope_id().with(("prop-topic", &topic.key));
    let response = ui.interact(rect, id, Sense::click());
    let name = topic.title.clone();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, topic.open, &name));
    if !topic.open && !topic.summary.is_empty() {
        let summary = topic.summary.clone();
        ui.ctx()
            .accesskit_node_builder(id, |n| n.set_description(summary));
    }
    if topic.open || response.hovered() {
        ui.painter()
            .rect_filled(rect, crate::theme::SQUARE, t.surface_chrome.color32());
    }
    ui.painter().hline(
        rect.x_range(),
        rect.top(),
        crate::theme::stroke(t.border_width, t.border_subtle),
    );
    crate::command_bar::state_overlay(ui, t, &response, true, t.radius_sm);
    let chevron = if topic.open {
        crate::icons::IconId::chevron_down
    } else {
        crate::icons::IconId::chevron_right
    };
    let icon = egui::Rect::from_min_size(
        egui::pos2(rect.left() + t.space_4, rect.center().y - t.icon_sm / 2.0),
        Vec2::splat(t.icon_sm),
    );
    crate::icons::paint(
        ui.painter(),
        chevron,
        icon,
        t.text_tertiary.color32(),
        t.icon_stroke,
    );
    let font = crate::theme::font(&crate::theme::TypeToken {
        semibold: true,
        ..t.type_small
    });
    let title = ui
        .painter()
        .layout_no_wrap(topic.title.clone(), font, t.text_primary.color32());
    let title_at = egui::pos2(
        icon.right() + t.space_icon,
        rect.center().y - title.size().y / 2.0,
    );
    let summary_left = title_at.x + title.size().x + t.space_3;
    ui.painter().galley(title_at, title, t.text_primary.color32());
    if !topic.open && !topic.summary.is_empty() {
        let mut job = egui::text::LayoutJob::single_section(
            topic.summary.clone(),
            egui::TextFormat::simple(crate::theme::font(&t.type_small), t.text_secondary.color32()),
        );
        job.wrap =
            egui::text::TextWrapping::truncate_at_width((rect.right() - t.space_4 - summary_left).max(0.0));
        let galley = ui.painter().layout_job(job);
        let cut = galley.elided;
        ui.painter().galley(
            egui::pos2(summary_left, rect.center().y - galley.size().y / 2.0),
            galley,
            t.text_secondary.color32(),
        );
        if cut && response.hovered() {
            crate::components::show_tip(
                ui.ctx(),
                egui::containers::Tooltip::for_widget(&response),
                &topic.summary,
            );
        }
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            crate::theme::radius(t.radius_sm),
            crate::theme::stroke(t.focus_width, t.focus),
            egui::StrokeKind::Inside,
        );
    }
    response
}

/// A caption over the rows the filter found in a topic, or over the Advanced rows: its title in `type.small` SemiBold
/// and `color.text.secondary`, `size.row` high with `space.4` side padding.
fn caption(ui: &mut Ui, t: &crate::theme::Tokens, title: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), t.size_row), Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left() + t.space_4, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        crate::theme::font(&crate::theme::TypeToken {
            semibold: true,
            ..t.type_small
        }),
        t.text_secondary.color32(),
    );
}

/// The share of a row the label column takes at most (doc 16a §6.8): the project's closed sheet has all its labels on
/// one line within it at 1920 × 1080; a longer label wraps at its words onto a second line.
const LABEL_CAP: f32 = 0.3;

/// The Properties label column's width in a row `row` wide whose widest label the sheet can show needs `need` whole and
/// `word` by its widest word (both with their indent), and whose values need `values` (each with its chip,
/// [`value_need`]).
///
/// `need`, never below `size.property_label` and never above [`LABEL_CAP`] of the row, a longer label wrapping at its
/// words, never below `word` (up to half the row) where no word of a label is cut; the floor wins in a row too
/// narrow for both. The value column gets the width first: the
/// column then gives way, down to half of `size.property_label` (below a label's widest word too), to the widest value
/// it can make whole that way. Each value counts whole, or, when it is too
/// wide for that, by its first word if that is an identifier (a part number before its name, "EW-GEN-CPU-1
/// (Generic)"), so that the tag or the number is never cut while the labels have room; a value or first word too wide
/// even then, prose and a list's count take nothing from the labels.
pub fn label_column(
    t: &crate::theme::Tokens,
    row: f32,
    (need, word): (f32, f32),
    values: &[(f32, f32)],
) -> f32 {
    let labels = need
        .min(row * LABEL_CAP)
        .max(word.min(row * 0.5))
        .max(t.size_property_label);
    // The label, the `space.3` gap and the value cell share the row inside its `space.4` padding.
    let inner = row - 2.0 * t.space_4 - t.space_3;
    let least = t.size_property_label / 2.0;
    let room = inner - least;
    let value = values
        .iter()
        .map(|&(whole, head)| if whole <= room { whole } else { head })
        .filter(|v| *v <= room)
        .fold(0.0_f32, f32::max);
    if value <= 0.0 {
        return labels;
    }
    // An identifier keeps its width and its chip; the labels yield first, down to `least`, their
    // widest single word included (a word longer than its column is cut, its whole label in the tooltip).
    labels.min(inner - value).max(least)
}

/// A row's value text as its cell shows it: nothing for a header row, a page's Kind in words, else the value.
fn row_value(section: &SheetSection, row: &PropRow) -> String {
    if is_header(section, row) {
        String::new()
    } else if is_page_kind(section, row) || is_line_kind(section, row) {
        // Words, not IDs (doc 16a): a page's Kind in the New page dialog's words ("Multi-line"); a fluid line's
        // Line kind in its words ("Pilot", T25).
        ew_viewmodel::strings::choice_text(&value_text(row))
    } else {
        value_text(row)
    }
}

/// The widths the value cell of `row` needs to show its value whole and to show its first word whole, infinite when
/// that first word is not an identifier: the
/// text in `type.body` with the cell's `space.icon` padding on both sides and the provenance chip with its `space.2`
/// gap when it shows, and the row's "…" button when it has a menu (`menu`; the cursor row's value stays whole).
fn value_need(
    ui: &Ui,
    t: &crate::theme::Tokens,
    section: &SheetSection,
    row: &PropRow,
    menu: bool,
) -> (f32, f32) {
    // A list's words (its item count, "4 elementen") summarise it; the label column never gives way to them.
    // A list field's only; a position's pair reads as words ("102-C7 · x 124.4 y 52.9 mm"). The Part row's list reads
    // as its part number first ("EW-GEN-MCB-4 × 1"), an identifier.
    if matches!(row.ty.inner(), FieldType::List(_)) && row.key != PART_ROW {
        return (f32::INFINITY, f32::INFINITY);
    }
    let header = is_header(section, row);
    let value = row_value(section, row);
    let shown = if value.is_empty() && !header {
        strings::text(key!("props-empty-value")).to_owned()
    } else if whole_uses(row) {
        value.clone()
    } else {
        middle(&value)
    };
    let measure = |text: String, font: &crate::theme::TypeToken| {
        ui.painter()
            .layout_no_wrap(text, crate::theme::font(font), crate::theme::NONE)
            .size()
            .x
    };
    // The first word with the ellipsis that follows it when the rest is cut, for an identifier only (a word with a
    // digit: a tag, a part number, an order number). Prose ("Electrical Definition") takes nothing from the
    // labels; it elides with the whole value in its tooltip, and the labels stay whole.
    // A mixed value ("‹varies› (2)") counts whole, as an identifier does.
    let varies = matches!(row.value, RowValue::Varies { .. });
    let head = match shown.split_once(' ') {
        _ if varies => Some(shown.clone()),
        // A value the program words is prose whatever its first word; the Part row's uses are identifiers.
        Some(_) if !row.words.is_empty() && !whole_uses(row) => return (f32::INFINITY, f32::INFINITY),
        Some((first, _)) if first.chars().any(|c| c.is_ascii_digit()) => Some(format!("{first} …")),
        Some(_) => return (f32::INFINITY, f32::INFINITY),
        // A single word is an identifier only with a digit; prose or a choice word
        // ("Hoofdschakelaar") takes nothing from the labels.
        None if !shown.chars().any(|c| c.is_ascii_digit()) => return (f32::INFINITY, f32::INFINITY),
        None => Some(shown.clone()),
    };
    // The row's "…" button counts, so that the value stays whole on the cursor row too.
    let mut extra = 2.0 * t.space_icon;
    if menu {
        extra += t.size_control_inline + t.space_1;
    }
    if !header && !matches!(row.provenance, Provenance::Authored) {
        extra +=
            measure(chip_word(&row.provenance).to_owned(), &t.type_caption) + 2.0 * t.space_icon + t.space_2;
    }
    (
        measure(shown, &t.type_body) + extra,
        head.map_or(f32::INFINITY, |h| measure(h, &t.type_body) + extra),
    )
}

/// The reference a row shows by its name (an address profile's): its stored value; `None` for every other row.
fn profile_reference(row: &PropRow) -> Option<String> {
    match &row.value {
        RowValue::One { json, .. } if row.named_reference => json.as_str().map(str::to_owned),
        _ => None,
    }
}

/// How a prose value, or the Part row's uses, that does not fit on one line stands in its value cell (doc 16a §6.8).
struct Prose {
    /// The text rows it takes, at most three.
    rows: usize,
    /// The cell's height: the text's, and the line of the provenance chip under it when the chip shows.
    height: f32,
    /// The text as it stands in the cell: the value, or the Part row's uses on their lines.
    text: String,
    /// The text painted where it differs from `text`: its phrases kept whole on a line, and where the value is longer
    /// than its lines, cut after a whole word with the ellipsis after it.
    painted: Option<String>,
    /// The value is longer than its lines: its whole text is the tooltip.
    cut: bool,
}

/// The layout of a prose value `value` too wide for its value cell `value_w` wide, beside its chip, on one line: it
/// wraps at its words across the cell onto up to three lines, the rest cut, and its chip, when it shows, stands under
/// it at the cell's right end. `None` for a value that fits on one line, a value that is not prose (an identifier,
/// whose first word holds a digit; a list; a mixed value; a checkbox) and an empty one. While the row's "…" button
/// shows, the text makes room for it within the same rows, so the row never changes height.
fn prose_layout(
    ui: &Ui,
    t: &crate::theme::Tokens,
    row: &PropRow,
    value: &str,
    value_w: f32,
) -> Option<Prose> {
    let first = value.split_whitespace().next()?;
    // A value the program words (`PropRow::words`: "77.5 mm from the plate; …") is prose whatever its first word.
    if matches!(row.ty.inner(), FieldType::List(_) | FieldType::Bool)
        || matches!(row.value, RowValue::Varies { .. })
        || !value.contains(char::is_whitespace)
        || (row.words.is_empty() && first.chars().any(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let room = value_w.max(t.size_control_inline) - 2.0 * t.space_icon;
    let chip = chip_room(ui, t, row);
    if body_width(ui, t, value) + chip.unwrap_or(0.0) <= room {
        return None;
    }
    // A row's phrases (its words, joined by `PropRow::BETWEEN_WORDS`: "7 empty · 8 -202K1-Q8") break between one
    // another, never inside one that fits on a line: its spaces and the one before the separator after it do not break.
    let laid = if row.words.is_empty() {
        value.to_owned()
    } else {
        value
            .split(PropRow::BETWEEN_WORDS)
            .map(|p| {
                if body_width(ui, t, p) <= room {
                    p.replace(' ', "\u{a0}")
                } else {
                    p.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join(&PropRow::BETWEEN_WORDS.replacen(' ', "\u{a0}", 1))
    };
    Some(wrapped(ui, t, value.to_owned(), laid, room, 3, chip.is_some()))
}

/// The Part row's uses ([`PropRow::words`], "EW-GEN-MCB-4 (added part 1) × 1") where they do not stand on one line
/// beside its chip, in a value cell `value_w` wide: one use a line, with no separator, and a use wider than the cell
/// wrapped at its own words; never cut, so a part number stands whole. The chip, when it shows, stands under them.
/// `None` where they stand on one line, as an identifier does.
fn uses_layout(ui: &Ui, t: &crate::theme::Tokens, row: &PropRow, value_w: f32) -> Option<Prose> {
    let room = value_w.max(t.size_control_inline) - 2.0 * t.space_icon;
    let chip = chip_room(ui, t, row);
    let uses: Vec<String> = row.words.iter().map(strings::render).collect();
    if body_width(ui, t, &uses.join(PropRow::BETWEEN_WORDS)) + chip.unwrap_or(0.0) <= room {
        return None;
    }
    let uses = uses.join("\n");
    Some(wrapped(
        ui,
        t,
        uses.clone(),
        uses,
        room,
        usize::MAX,
        chip.is_some(),
    ))
}

/// Whether `row` is the Part row of a device or of a selection that holds the same uses, whose uses
/// ([`PropRow::words`]) stand whole: never cut, and one a line where they do not stand on one line.
fn whole_uses(row: &PropRow) -> bool {
    row.key == PART_ROW && !row.words.is_empty() && matches!(row.value, RowValue::One { .. })
}

/// The room the provenance chip of `row` takes beside its value, with its gap; `None` while it does not show.
fn chip_room(ui: &Ui, t: &crate::theme::Tokens, row: &PropRow) -> Option<f32> {
    (!matches!(row.provenance, Provenance::Authored)).then(|| {
        ui.painter()
            .layout_no_wrap(
                chip_word(&row.provenance).to_owned(),
                crate::theme::font(&t.type_caption),
                crate::theme::NONE,
            )
            .size()
            .x
            + 2.0 * t.space_icon
            + t.space_2
    })
}

/// The width of `text` on one line in `type.body`.
fn body_width(ui: &Ui, t: &crate::theme::Tokens, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(
            text.to_owned(),
            crate::theme::font(&t.type_body),
            crate::theme::NONE,
        )
        .size()
        .x
}

/// `text` laid out as `laid` (the same words, some joined by no-break spaces) and wrapped at its words into `room` onto
/// `rows` lines at most, with the chip's line under it when `chip`. A text longer than that is cut after its last whole
/// word that stands there with the ellipsis (doc 16a §6.8), never inside a word.
fn wrapped(
    ui: &Ui,
    t: &crate::theme::Tokens,
    text: String,
    laid: String,
    room: f32,
    rows: usize,
    chip: bool,
) -> Prose {
    let layout = |text: String| {
        let mut job = egui::text::LayoutJob::single_section(
            text,
            egui::TextFormat::simple(crate::theme::font(&t.type_body), crate::theme::NONE),
        );
        job.wrap = prose_wrapping(room, rows);
        ui.painter().layout_job(job)
    };
    let mut galley = layout(laid.clone());
    let cut = galley.elided;
    let painted = if cut {
        // The most words (what no-break spaces join is one) that stand whole with the ellipsis after them, by halves;
        // a separator they end on goes.
        let words: Vec<&str> = laid.split(' ').collect();
        let upto = |n: usize| {
            let head = words[..n].join(" ");
            let head =
                head.trim_end_matches(|c: char| c.is_whitespace() || PropRow::BETWEEN_WORDS.contains(c));
            format!("{head}…")
        };
        let (mut fits, mut over) = (0, words.len());
        while over - fits > 1 {
            let mid = usize::midpoint(fits, over);
            if layout(upto(mid)).elided {
                over = mid;
            } else {
                fits = mid;
            }
        }
        galley = layout(upto(fits));
        upto(fits)
    } else {
        laid
    };
    let height = galley.size().y + if chip { t.space_1 + t.size_chip } else { 0.0 };
    Prose {
        rows: galley.rows.len(),
        height,
        painted: (painted != text).then_some(painted),
        text,
        cut,
    }
}

/// The height of a value's lines in its cell: one line, or the lines a wrapped value takes.
fn value_lines(t: &crate::theme::Tokens, prose: Option<&Prose>) -> f32 {
    prose.map_or(t.size_control_inline, |p| p.height.max(t.size_control_inline))
}

/// A prose value's wrapping: at its words into `width`, onto `rows` lines at most, the rest cut.
fn prose_wrapping(width: f32, rows: usize) -> egui::text::TextWrapping {
    egui::text::TextWrapping {
        max_width: width.max(0.0),
        max_rows: rows,
        break_anywhere: false,
        overflow_character: Some('…'),
    }
}

/// Whether `row` is a page's Kind (its page type, a raw word like `multi_line` that the grid shows in words).
fn is_page_kind(section: &ew_viewmodel::ew_api::output::SheetSection, row: &PropRow) -> bool {
    section.kind == "page" && (row.key == "page/kind" || row.key == "page/type")
}

/// Whether `row` is a fluid line's Line kind.
fn is_line_kind(section: &ew_viewmodel::ew_api::output::SheetSection, row: &PropRow) -> bool {
    section.kind == "connection" && row.key == "connection/line_kind"
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2};

    use super::choices_placement;

    /// The label column scales with the row (up to `LABEL_CAP` of it, a label of one long word up to half of it), never
    /// under `size.property_label`.
    #[test]
    fn the_label_column_scales_with_the_panel() {
        use crate::theme::{Density, Theme, tokens};
        let t = tokens(Theme::Light, Density::Comfortable);
        // Short labels: the floor. A long label: its width, up to the cap; its widest word, up to half the row.
        assert_eq!(
            super::label_column(&t, 600.0, (40.0, 40.0), &[]),
            t.size_property_label
        );
        assert_eq!(super::label_column(&t, 600.0, (150.0, 150.0), &[]), 150.0);
        assert_eq!(
            super::label_column(&t, 600.0, (400.0, 100.0), &[]),
            600.0 * super::LABEL_CAP
        );
        assert_eq!(super::label_column(&t, 600.0, (400.0, 280.0), &[]), 280.0);
        assert_eq!(super::label_column(&t, 600.0, (400.0, 400.0), &[]), 300.0);
        assert_eq!(
            super::label_column(&t, 100.0, (400.0, 400.0), &[]),
            t.size_property_label
        );
    }

    /// At the floor the value column gets the width first. The label column gives way to the widest value it
    /// can make whole (down to half of `size.property_label`); a value too wide even then takes nothing from it; with
    /// room to spare (1920) the labels keep their width.
    #[test]
    fn the_label_column_gives_way_to_a_value() {
        use crate::theme::{Density, Theme, tokens};
        let t = tokens(Theme::Light, Density::Comfortable);
        // The floor's grid: a 275-point row, labels that want 150 (half is 137.5).
        let row = 275.0;
        let inner = row - 2.0 * t.space_4 - t.space_3;
        let want = (150.0, 150.0);
        let labels = super::label_column(&t, row, want, &[]);
        assert_eq!(labels, 137.5);
        let tag = (60.0, 60.0);
        // A part number with its chip wanting 180: the labels give way so that it is whole.
        let part = super::label_column(&t, row, want, &[tag, (180.0, 180.0)]);
        assert_eq!(part, inner - 180.0);
        assert!(part >= t.size_property_label / 2.0);
        // A part number with its name, too wide to be whole even at the least label width: by its first word.
        let named = super::label_column(&t, row, want, &[tag, (260.0, 170.0)]);
        assert_eq!(named, inner - 170.0);
        // A long description whose first word fits beside the labels: the labels keep their width.
        assert_eq!(super::label_column(&t, row, want, &[tag, (900.0, 70.0)]), labels);
        // A single word too wide even at the least label width takes nothing from them.
        assert_eq!(super::label_column(&t, row, want, &[tag, (900.0, 900.0)]), labels);
        // A short value that fits beside the labels changes nothing.
        assert_eq!(super::label_column(&t, row, want, &[(90.0, 40.0)]), labels);
        // At 1920 (a 455-point row) the same part number fits beside the labels' own width.
        assert_eq!(
            super::label_column(&t, 455.0, (115.0, 115.0), &[tag, (180.0, 180.0)]),
            115.0
        );
    }

    /// A finding pending on the editing page counts as pending, not under its severity; elsewhere it counts
    /// under its severity, as the Messages header counts it.
    #[test]
    fn pending_findings_count_as_pending() {
        use crate::messages::Severity;
        use ew_viewmodel::ew_api::checks::Severity as S;
        use ew_viewmodel::ew_api::output::FindingChip;
        let chip = |severity: S, pending: Option<&str>| FindingChip {
            rule: "EW-CORE-041".into(),
            severity,
            message: "m".into(),
            pending_on: pending.map(str::to_owned),
        };
        let findings = [
            chip(S::Warning, Some("101")),
            chip(S::Warning, None),
            chip(S::Error, Some("102")),
        ];
        let groups = super::header::severity_groups(&findings, Some("101"));
        let count = |s: Severity| groups.iter().find(|(g, _)| *g == s).map_or(0, |(_, of)| of.len());
        assert_eq!(
            (
                count(Severity::Error),
                count(Severity::Warning),
                count(Severity::Pending)
            ),
            (1, 1, 1)
        );
        let none = super::header::severity_groups(&findings, None);
        assert!(none.iter().all(|(g, _)| *g != crate::messages::Severity::Pending));
    }

    /// The free area of a 1280 by 800 window: above the status bar, between the rails.
    fn bound() -> Rect {
        Rect::from_min_max(pos2(40.0, 117.0), pos2(1240.0, 774.0))
    }

    #[test]
    fn the_options_open_under_the_row_when_they_fit_and_over_it_near_the_status_bar() {
        let row = Rect::from_min_max(pos2(60.0, 300.0), pos2(320.0, 328.0));
        let (at, h) = choices_placement(row, bound(), 260.0, 224.0, 9.0, 4.0);
        assert_eq!(at, pos2(60.0, 332.0), "under the row");
        assert_eq!(h, 224.0);
        let row = Rect::from_min_max(pos2(60.0, 600.0), pos2(320.0, 628.0));
        let (at, h) = choices_placement(row, bound(), 260.0, 224.0, 9.0, 4.0);
        // The list and its frame (224 + 2 × 9) end 4 px over the row.
        assert_eq!(at, pos2(60.0, 600.0 - 4.0 - 242.0), "over the row");
        assert_eq!(h, 224.0);
    }

    #[test]
    fn a_list_taller_than_both_sides_takes_the_larger_side_and_scrolls() {
        let bound = Rect::from_min_max(pos2(0.0, 100.0), pos2(400.0, 400.0));
        // Above: 196 px, below: 68 px; the popup starts at the bound's top, its list 196 - 18 high.
        let row = Rect::from_min_max(pos2(10.0, 300.0), pos2(200.0, 328.0));
        let (at, h) = choices_placement(row, bound, 260.0, 500.0, 9.0, 4.0);
        assert_eq!(at, pos2(10.0, 100.0));
        assert_eq!(h, 178.0);
        // Above: 46 px, below: 218 px; under the row, its list 218 - 18 high.
        let row = Rect::from_min_max(pos2(10.0, 150.0), pos2(200.0, 178.0));
        let (at, h) = choices_placement(row, bound, 260.0, 500.0, 9.0, 4.0);
        assert_eq!(at, pos2(10.0, 182.0));
        assert_eq!(h, 200.0);
    }

    #[test]
    fn the_options_stay_inside_the_window_horizontally() {
        let row = Rect::from_min_max(pos2(1100.0, 300.0), pos2(1230.0, 328.0));
        let (at, _) = choices_placement(row, bound(), 260.0, 224.0, 9.0, 4.0);
        assert_eq!(at.x, 1240.0 - 260.0);
    }
}
