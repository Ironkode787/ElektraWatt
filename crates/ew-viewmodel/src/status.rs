// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The status-bar model (UX/UI doc 16
//! section 3.6).
//!
//! Left to right: the hint (the active tool's status hint, or the hovered link's target while the tool shows the
//! hover), the page as `<folio> (<n> of <total>)`,
//! the cursor `102-H15 · x 255.0 y 172.5 mm` (the cell where one exists, then sheet coordinates: the pointer over
//! the focused canvas, else the grid cursor, else left out), the zoom `156 %`, the grid (`2.65 mm`, a pitch
//! such as `4 mm`, or `Grid off`), the save state (`*` unsaved, `saved`, or `read-only: <reason>`), the canvas
//! backend (`CPU`, `WARP` or `GPU <backend>`), the UI language, `Notifications <n>` while the notifications log is not
//! empty, and while a job runs the job field. Without a project the page and save fields are left
//! out; without a canvas the cursor, zoom and grid. These text fields stay the transcripts' `status` member.
//!
//! The window's status bar and the describe line follow the order of [`bar`] instead: the state and the revision at the left, then
//! a card waiting for Apply, the findings, the job, the selection, the cursor, the grid, the zoom, the save state, the renderer and the
//! notifications, each with its emphasis.

use ew_api::output::{SelectionWords, WireEnd};

use crate::canvas::{GridLabel, grid_label, mm1, zoom_percent_text};
use crate::shell::{AccessMode, Frame, Screen, Whole};
use crate::strings;
use crate::{count_key, key};

/// The grid field of `model`'s canvas: the label, or "Grid off" when it is off or the page has none.
pub fn grid_text(model: &Whole) -> String {
    let grid = model
        .canvas()
        .and_then(|c| c.page().grid)
        .filter(|_| model.grid_on());
    match grid {
        None => strings::text(key!("status-grid-off")).to_owned(),
        Some(g) => grid_words(
            g.num_nm,
            g.den,
            strings::LengthOf::project(model.project_session()),
        ),
    }
}

/// A connection grid of pitch `num_nm / den` nanometres in the status bar's words: its pitch in mm ("4 mm", "2,5 mm";
/// QElectroTech's 10 px as "2.65 mm") in `of`'s mark: a page's grid the project's, a symbol's the window's. The Properties sheet's
/// Connection grid row shows the same words.
pub fn grid_words(num_nm: i64, den: i64, of: strings::LengthOf) -> String {
    let grid = ew_api::output::PageGrid {
        num_nm,
        den,
        sheet_scale_ppb: 1_000_000_000,
        sheet_offset_nm: (0, 0),
    };
    let pitch = match grid_label(&grid) {
        GridLabel::Qet10 => "2.65".to_owned(),
        GridLabel::Mm(n) => n,
    };
    strings::format(key!("status-grid-mm"), &[&strings::mm_number(&pitch, of)])
}

/// The QET grid as the page's tab, the page list and the choice of a grid name it: as the status bar does, in the open
/// project's mark.
pub fn qet_grid_words() -> String {
    let grid = ew_units::Grid::QET_10PX;
    let (num, den) = (grid.num(), grid.den());
    grid_words(num as i64, den as i64, strings::LengthOf::open_project())
}

/// One end of a wire in words: its connection point's label (`-102F1:2`, the device's tag and the point), else what it
/// is. Only a junction is "a junction".
pub(crate) fn end_words(e: &WireEnd) -> String {
    match e {
        WireEnd::Point(label) => label.clone(),
        WireEnd::UnnamedPoint => strings::text(key!("announce-end-point")).to_owned(),
        WireEnd::Junction => strings::text(key!("announce-end-junction")).to_owned(),
        WireEnd::Unknown => strings::text(key!("announce-end-unknown")).to_owned(),
    }
}

/// What the canvas's live region says of the selection (NFR-A11Y-02), and `ui.describe`'s `canvas live`
/// line: a placement selected on a panel page with where it is (doc 12 §12.4), else the one selected device, wire or
/// page item in words, else `<n> selected`. A selection change sets it as the tool announcement, which
/// [`canvas_node`] gives the live region until the cursor moves.
pub fn selection_text(model: &Whole) -> String {
    if let Some(text) = model.layout_live_text() {
        return text;
    }
    match model.selection_words() {
        Some(words) => words_text(&words),
        None => strings::format(
            key!("announce-selected"),
            &[&model.selection().items.len().to_string()],
        ),
    }
}

/// One record's live description: `<tag>, <kind>, folio <folio>` with `, <n> connection points, <m> wires` for
/// a device with connection points; `<number>, <potential>, <from> to <to>` for a wire; a page item's kind and text.
fn words_text(words: &SelectionWords) -> String {
    match words {
        SelectionWords::Device {
            tag,
            kind,
            folio,
            cps,
            wires,
        } => {
            // The function's kind in the window's language.
            let worded = kind.as_ref().map(strings::render);
            let kind = worded
                .as_deref()
                .unwrap_or_else(|| strings::text(key!("announce-device-kind")));
            let head = match folio {
                Some(folio) => strings::format(key!("announce-device"), &[tag, kind, folio]),
                None => strings::format(key!("announce-device-unplaced"), &[tag, kind]),
            };
            if *cps == 0 {
                return head;
            }
            strings::format(
                key!("announce-device-connected"),
                &[
                    &head,
                    &strings::format_count(count_key!("announce-cps"), *cps),
                    &strings::format_count(count_key!("announce-wires"), *wires),
                ],
            )
        }
        SelectionWords::Wire {
            number,
            potential,
            from,
            to,
        } => {
            let number = number
                .as_deref()
                .unwrap_or_else(|| strings::text(key!("announce-wire-unnumbered")));
            let (from, to) = (end_words(from), end_words(to));
            match potential {
                Some(p) => strings::format(key!("announce-wire"), &[number, p, &from, &to]),
                None => strings::format(key!("announce-wire-no-potential"), &[number, &from, &to]),
            }
        }
        SelectionWords::PageItem { kind, text } => {
            let label = strings::page_item_name(kind);
            match text.as_deref().filter(|t| !t.trim().is_empty()) {
                Some(text) => strings::format(key!("announce-item"), &[label, text]),
                None => label.to_owned(),
            }
        }
        // A junction, an interruption point and a structure box in words of their own.
        SelectionWords::Junction { folio, wires } => {
            let wires = strings::format_count(count_key!("announce-wires"), *wires);
            match folio {
                Some(folio) => strings::format(key!("announce-junction"), &[folio, &wires]),
                None => strings::format(key!("announce-junction-unplaced"), &[&wires]),
            }
        }
        SelectionWords::InterruptionPoint { name, folio } => match folio {
            Some(folio) => strings::format(key!("announce-ip"), &[name, folio]),
            None => strings::format(key!("announce-ip-unplaced"), &[name]),
        },
        SelectionWords::StructureBox { caption, folio } => {
            let head = match caption {
                Some(caption) => strings::format(key!("announce-structure-box"), &[caption]),
                None => strings::text(key!("announce-structure-box-plain")).to_owned(),
            };
            match folio {
                Some(folio) => strings::format(key!("announce-on-folio"), &[&head, folio]),
                None => head,
            }
        }
    }
}

/// The accessible texts of a canvas (doc 16 §10.1).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CanvasNodeText {
    /// The node's name: `Page <folio>, <title>`.
    pub name: String,
    /// Its description: `<hint>, zoom <zoom>`, then `, cursor <cell> x <x> y <y> mm` while the grid cursor shows.
    pub description: String,
    /// The polite live region's text: `<cell>, x <x> y <y> mm`, then `, link to <label>` when a link is at the
    /// cursor; empty while no cursor shows (the region stays present, so a screen reader keeps it).
    pub live: String,
}

/// The accessible texts of group `group`'s canvas; `None` without a canvas there.
pub fn canvas_node(model: &Whole, group: usize) -> Option<CanvasNodeText> {
    let c = model.canvas_of(group)?;
    let page = c.page();
    // The hint is a sentence of its own in the status bar; here the zoom follows it in one.
    let mut description = strings::format(
        key!("canvas-description"),
        &[
            strings::without_stop(&hint_of(model, c)),
            &strings::format(key!("status-zoom"), &[&zoom_percent_text(c.zoom())]),
        ],
    );
    // A point of the page is a length of the project, in its mark.
    let of = strings::LengthOf::project(model.project_session());
    let mm1 = |nm: i64| strings::mm_number(&mm1(nm), of);
    let live = c
        .cursor()
        .map(|(x, y)| {
            let cell = page.cell_text((x, y));
            description.push_str(&match &cell {
                Some(cell) => strings::format(key!("canvas-cursor-description"), &[cell, &mm1(x), &mm1(y)]),
                None => strings::format(key!("canvas-cursor-description-no-cell"), &[&mm1(x), &mm1(y)]),
            });
            let mut live = match &cell {
                Some(cell) => strings::format(key!("canvas-cursor-live"), &[cell, &mm1(x), &mm1(y)]),
                None => strings::format(key!("status-cursor"), &[&mm1(x), &mm1(y)]),
            };
            if let Some(label) = c.cursor_link().and_then(crate::canvas::PageLink::label) {
                live.push_str(&strings::format(key!("canvas-cursor-live-link"), &[&label]));
            }
            if let Some(cp) = c.cursor_cp() {
                live.push_str(&strings::format(key!("canvas-cursor-live-cp"), &[&cp.label]));
            }
            live
        })
        .unwrap_or_default();
    // A tool's state change or a selection change is said until the cursor moves again; it is
    // the focused group's.
    let focused = model.area().map(|a| a.focused) == Some(group);
    let live = match model.tool_announcement() {
        Some(text) if focused => text.to_owned(),
        _ => live,
    };
    Some(CanvasNodeText {
        name: strings::format(key!("canvas-name"), &[&page.folio, &page.title]),
        description,
        live,
    })
}

/// The hint of a link to `label` that action `action` follows (`nav.follow` on the canvas, `props.follow` in
/// Properties): "Click or F: go to -201U7", the key from the keymap; with no key, `nav.follow` by its menu
/// path, as `link-preview-go-none` names it, and any other action without one.
pub fn follow_hint(model: &Frame, label: &str, action: &str) -> String {
    let key = crate::command_bar::key_of(model, action);
    if !key.is_empty() {
        strings::format(key!("status-hint-follow"), &[label, &key])
    } else if action == "nav.follow" {
        strings::format(key!("status-hint-follow-none"), &[label])
    } else {
        strings::format(key!("status-hint-link"), &[label])
    }
}

/// The hint of one canvas: the hovered link's target while the active tool shows the hover, else the tool's status
/// hint.
fn hint_of(model: &Whole, c: &crate::canvas::CanvasModel) -> String {
    match c.hovered_link().filter(|_| model.tool().wants_hover()) {
        Some(link) => match link.label() {
            Some(label) => follow_hint(model, &label, "nav.follow"),
            None => strings::text(key!("status-hint-link-external")).to_owned(),
        },
        None => match model.tool_notice() {
            Some(notice) => notice.to_owned(),
            None => model.card_prompt().unwrap_or_else(|| model.tool_hint()),
        },
    }
}

/// The hint field: the active tool's status hint (`Click to select. Drag to select with a rectangle.`), or the hovered link's
/// `Click or F: go to <label>`.
pub fn hint(model: &Whole) -> String {
    match model.canvas() {
        Some(c) => hint_of(model, c),
        None => model.tool_hint(),
    }
}

/// The status-bar fields of `model` (doc 16a §5.8): after the language, `Notifications <n>` while the log is
/// not empty, and last, while a job runs and `hide_job` is false, the job field: `PDF export <p> %` in the window,
/// `PDF export` headless (no progress number in a transcript).
pub fn fields(model: &Whole, hide_job: bool) -> Vec<String> {
    let mut out = Vec::new();
    match model.project_name() {
        None => out.push(strings::text(key!("status-hint-start")).to_owned()),
        Some(_) => {
            out.push(hint(model));
            if let Some(folio) = model.current_folio() {
                out.push(strings::format(
                    key!("status-page"),
                    &[
                        folio,
                        &(model.page_index() + 1).to_string(),
                        &model.page_count().to_string(),
                    ],
                ));
            }
            if let Some(canvas) = model.canvas() {
                if let Some((x, y)) = model.shown_point() {
                    // A point of the page is a length of the project, in its mark.
                    let of = strings::LengthOf::project(model.project_session());
                    let mm1 = |nm: i64| strings::mm_number(&mm1(nm), of);
                    out.push(match canvas.page().cell_text((x, y)) {
                        Some(cell) => strings::format(key!("status-cursor-cell"), &[&cell, &mm1(x), &mm1(y)]),
                        None => strings::format(key!("status-cursor"), &[&mm1(x), &mm1(y)]),
                    });
                }
                out.push(strings::format(
                    key!("status-zoom"),
                    &[&zoom_percent_text(canvas.zoom())],
                ));
                out.push(grid_text(model));
            }
            out.push(match model.access() {
                Some(AccessMode::ReadOnly { reason_key }) => {
                    strings::format(key!("status-read-only"), &[strings::text(reason_key)])
                }
                _ if model.is_dirty() => strings::text(key!("status-unsaved")).to_owned(),
                _ => strings::text(key!("status-saved")).to_owned(),
            });
        }
    }
    out.push(model.canvas_backend().label());
    out.push(strings::text(key!("status-language")).to_owned());
    let log = model.notifications();
    if !log.is_empty() {
        out.push(strings::format(
            key!("status-notifications"),
            &[&log.len().to_string()],
        ));
    }
    if !hide_job && let Some(job) = model.jobs().newest_running() {
        out.push(job_field(model, job));
    }
    out
}

// Doc 16a §5.8
/// What a field of the status bar shows (the fields, in their order).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum StatusKind {
    /// The state at the left: `Ready`.
    State,
    /// Where the project's revision stands, beside the state: "V1.0 released 20-11-2026", "V2.0 open · 3 pages
    /// changed since V1.0", "V1.0 open"; a click opens the revision overview.
    Revision,
    /// What F1 opens for what the pointer rests on ("F1: Wires"), while it rests on something.
    Help,
    /// A card in the Preview tab that waits for Apply: "1 change not applied yet"; a click brings the Preview forward.
    Waiting,
    /// The findings of the open Messages pane, when any count is not zero; a click opens Messages.
    Findings,
    /// The running job, 200 ms after it started; a click opens Jobs.
    Job,
    /// The selection's size, when not empty.
    Selection,
    /// The pointer or the grid cursor: the cell, then the sheet coordinates.
    Cursor,
    /// The grid (`2.65 mm`, `4 mm`, `Grid off`).
    Grid,
    /// The zoom.
    Zoom,
    /// Saved, unsaved changes or read-only.
    Save,
    /// "Merge driver not configured" for a project in a git worktree without the driver (doc 05 §16); a click sets it up.
    Driver,
    /// The canvas renderer.
    Renderer,
    /// The notifications log's size, when not empty; a click opens the log.
    Notifications,
}

impl StatusKind {
    /// The field's word (`state`, `findings`): the describe line's order and the window's node names are the enum's.
    pub fn word(self) -> &'static str {
        match self {
            StatusKind::State => "state",
            StatusKind::Revision => "revision",
            StatusKind::Help => "help",
            StatusKind::Waiting => "waiting",
            StatusKind::Findings => "findings",
            StatusKind::Job => "job",
            StatusKind::Selection => "selection",
            StatusKind::Cursor => "cursor",
            StatusKind::Grid => "grid",
            StatusKind::Zoom => "zoom",
            StatusKind::Save => "save",
            StatusKind::Driver => "driver",
            StatusKind::Renderer => "renderer",
            StatusKind::Notifications => "notifications",
        }
    }
}

/// How a field is emphasised (doc 16a §5.8): an exception stands out, the rest is quiet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// Secondary text.
    Normal,
    /// The error colour, SemiBold (findings with an error).
    Error,
    /// The warning colour (findings with warnings only, read-only, a CPU or WARP renderer).
    Warning,
    /// The success colour (Saved).
    Success,
    /// Primary text (unsaved changes).
    Strong,
    /// Tertiary text (the GPU renderer).
    Muted,
}

/// One field of the status bar.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StatusField {
    /// Which field.
    pub kind: StatusKind,
    /// Its text.
    pub text: String,
    /// Its emphasis.
    pub tone: Tone,
    /// Its tooltip (why the canvas draws on the CPU, why the project is read-only); empty for none.
    pub tip: String,
}

/// The findings field's text and tone: `1 error · 2 warnings`, the worst severity's tone; `None` when every count is
/// zero. The counts are [`crate::navigators::messages::MessageCounts::open`]'s (the project's open findings without the
/// pending and the waived ones, as the check's toast and the Messages tab's chip count them), and the pending ones
/// follow as their own part (`6 warnings · 2 pending on this page`), so leaving the page, which ends them, is
/// explained.
fn findings(model: &Frame) -> Option<(String, Tone)> {
    findings_text(model.status_counts()?)
}

/// The findings field of counts `c` (see [`bar`]'s findings).
pub fn findings_text(c: crate::navigators::messages::MessageCounts) -> Option<(String, Tone)> {
    let part = |n: usize, counted: strings::CountKey| (n > 0).then(|| strings::format_count(counted, n));
    let parts: Vec<String> = [
        part(c.errors, count_key!("status-findings-errors")),
        part(c.warnings, count_key!("status-findings-warnings")),
        part(c.infos, count_key!("status-findings-infos")),
        part(c.pending, count_key!("status-findings-pending")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        return None;
    }
    let tone = if c.errors > 0 {
        Tone::Error
    } else if c.warnings > 0 {
        Tone::Warning
    } else {
        Tone::Normal
    };
    Some((parts.join(" · "), tone))
}

/// What waits in the Preview tab, in words (Update must not stage a card unseen): "1 change
/// waits for Apply" with the open card's changes, "A preview is open" for a card that changes nothing yet (the paste
/// choice); `None` without a card. The status bar's field and the Preview tab's mark say it.
pub fn waiting_text(model: &Whole) -> Option<String> {
    let card = model.property_grid().card()?;
    Some(match card.changes {
        0 => strings::text(key!("status-waiting-open")).to_owned(),
        n => strings::format_count(count_key!("status-waiting"), n),
    })
}

/// The revision field's words in full and short (doc 16a §5.8): "V2.0 open · 3 pages changed since V1.0" and
/// "V2.0 open", "V1.0 released 20-11-2026" both; the short words stand where the bar is too narrow for the full ones.
/// `None` without a project or a revision.
pub fn revision_words(model: &Whole) -> Option<(String, String)> {
    use ew_api::RevisionStanding as S;
    Some(match model.revision_standing()? {
        S::Released { label, on } => {
            let text = match on.map(|d| model.date_format().format(d)) {
                Some(on) => strings::format(key!("status-revision-released"), &[&label, &on]),
                None => strings::format(key!("status-revision-released-undated"), &[&label]),
            };
            (text.clone(), text)
        }
        S::Open {
            label,
            approved,
            since,
        } => {
            let short = if approved {
                strings::format(key!("status-revision-approved"), &[&label])
            } else {
                strings::format(key!("status-revision-open"), &[&label])
            };
            let full = match since {
                // A change no page prints (a wire's length) opens the revision and changes no page.
                Some((last, 0)) => strings::format(key!("status-revision-unchanged"), &[&short, &last]),
                Some((last, pages)) => {
                    strings::format_counted(count_key!("status-revision-changed"), pages, &[&short, &last])
                }
                None => short.clone(),
            };
            (full, short)
        }
        S::Unknown { label } => {
            let text = strings::format(key!("status-revision-unknown"), &[&label]);
            (text.clone(), text)
        }
    })
}

/// The status bar of `model` (doc 16a §5.8): the state and the revision ([`revision_words`]) at the left, then in this order the waiting card
/// ([`waiting_text`]), the findings, the job, the selection, the cursor, the grid, the zoom, the save state, the
/// renderer and the notifications, each only when it applies. The tool's hint is the HUD's (part 2); the page and the language fields left the bar. `hide_job` leaves
/// the job field out (a job younger than 200 ms).
pub fn bar(model: &Whole, hide_job: bool) -> Vec<StatusField> {
    let field = |kind, text: String, tone| StatusField {
        kind,
        text,
        tone,
        tip: String::new(),
    };
    // What F1 opens for what the pointer rests on, after the state.
    let help = crate::help::pointer_topic(model).map(|under| {
        field(
            StatusKind::Help,
            strings::format(key!("status-help"), &[&under.subject]),
            Tone::Muted,
        )
    });
    if let Some(editor) = model.symbol_editor() {
        // The drawing's name and its state: not saved yet, changed, saved; a box arranged, its part's.
        let state = match (
            editor.device_box(),
            model.parts_place().and_then(|p| p.sheet.as_ref()),
        ) {
            (Some(b), Some(open)) => {
                let changed = if b.dirty() || open.changed || open.sheet.new {
                    crate::key!("status-part-changed")
                } else {
                    crate::key!("status-part-saved")
                };
                strings::format(
                    crate::key!("status-box"),
                    &[
                        &b.title(),
                        strings::text(changed),
                        &b.pin_table().len().to_string(),
                    ],
                )
            }
            _ => strings::format(
                crate::key!("status-drawing"),
                &[
                    &crate::shell::symbol_document::display_name(&editor.draft),
                    strings::text(editor.state_key()),
                ],
            ),
        };
        return [field(StatusKind::State, state, Tone::Normal)]
            .into_iter()
            .chain(help)
            .chain([
                field(
                    StatusKind::Grid,
                    grid_words(
                        editor.draft.symbol.grid.num() as i64,
                        editor.draft.symbol.grid.den() as i64,
                        strings::LengthOf::Library,
                    ),
                    Tone::Normal,
                ),
                // An unedited new or imported draft is in no library yet, not "Saved".
                field(
                    StatusKind::Save,
                    strings::text(editor.state_key()).into(),
                    if editor.dirty() {
                        Tone::Strong
                    } else if editor.stored() {
                        Tone::Success
                    } else {
                        Tone::Normal
                    },
                ),
            ])
            .collect();
    }
    // A note the shell made for the open project stands in the state's place, else why a command did nothing while
    // its toast shows, which starts as a sentence as the toast's does (a command's words are lower-case).
    let state = match (model.status_note(), model.refusal_shown()) {
        (Some(note), _) => note.to_owned(),
        (None, Some(refusal)) => strings::sentence_start(refusal).into_owned(),
        (None, None) => strings::text(key!("status-ready")).to_owned(),
    };
    let mut out = vec![field(StatusKind::State, state, Tone::Normal)];
    if let Some((full, _)) = revision_words(model) {
        out.push(StatusField {
            tip: strings::text(key!("status-revision-tip")).to_owned(),
            ..field(StatusKind::Revision, full, Tone::Normal)
        });
    }
    out.extend(help);
    if model.project_name().is_some() {
        if let Some(text) = waiting_text(model) {
            out.push(StatusField {
                tip: strings::text(key!("status-waiting-tip")).to_owned(),
                ..field(StatusKind::Waiting, text, Tone::Strong)
            });
        }
        if let Some((text, tone)) = findings(model) {
            out.push(field(StatusKind::Findings, text, tone));
        }
        if !hide_job && let Some(job) = model.jobs().newest_running() {
            out.push(field(StatusKind::Job, job_field(model, job), Tone::Normal));
        }
        // What holds on a page (its selection, the pointer, its grid and zoom) is not said while Parts is shown.
        let on_page = model.screen() != Screen::Parts;
        let selected = model.canvas_selected();
        if on_page && selected > 0 {
            out.push(field(
                StatusKind::Selection,
                strings::format(key!("status-selected"), &[&selected.to_string()]),
                Tone::Normal,
            ));
        }
        if let Some(canvas) = model.canvas().filter(|_| on_page) {
            if let Some((x, y)) = model.shown_point() {
                let text = match canvas.page().cell_text((x, y)) {
                    Some(cell) => strings::format(key!("status-cursor-cell"), &[&cell, &mm1(x), &mm1(y)]),
                    None => strings::format(key!("status-cursor"), &[&mm1(x), &mm1(y)]),
                };
                out.push(field(StatusKind::Cursor, text, Tone::Normal));
            }
            out.push(field(StatusKind::Grid, grid_text(model), Tone::Normal));
            // How to move about the page, as the wheel is set.
            let tip = if model.settings().wheel_scrolls {
                key!("status-tip-zoom-scrolls")
            } else {
                key!("status-tip-zoom")
            };
            out.push(StatusField {
                tip: strings::format(tip, &[&crate::command_bar::key_name(model, "view.fit_page")]),
                ..field(
                    StatusKind::Zoom,
                    strings::format(key!("status-zoom"), &[&zoom_percent_text(canvas.zoom())]),
                    Tone::Normal,
                )
            });
        }
        out.push(match model.access() {
            Some(AccessMode::ReadOnly { reason_key }) => StatusField {
                tip: strings::text(reason_key).to_owned(),
                ..field(
                    StatusKind::Save,
                    strings::text(key!("status-bar-read-only")).to_owned(),
                    Tone::Warning,
                )
            },
            _ if model.refused_words().is_some() => StatusField {
                tip: model.refused_words().unwrap_or_default(),
                ..field(
                    StatusKind::Save,
                    strings::format_count(
                        crate::count_key!("status-bar-not-taken"),
                        model.texts_refused().count(),
                    ),
                    Tone::Warning,
                )
            },
            _ if model.is_dirty() => field(
                StatusKind::Save,
                strings::text(key!("status-bar-unsaved")).to_owned(),
                Tone::Strong,
            ),
            _ => field(
                StatusKind::Save,
                strings::text(key!("status-bar-saved")).to_owned(),
                Tone::Success,
            ),
        });
        if model.merge_driver_missing() {
            out.push(StatusField {
                tip: strings::text(key!("status-driver-tip")).to_owned(),
                ..field(
                    StatusKind::Driver,
                    strings::text(key!("status-driver-missing")).to_owned(),
                    Tone::Warning,
                )
            });
        }
    }
    let renderer = model.canvas_backend().label();
    let tone = if renderer.starts_with("GPU") {
        Tone::Muted
    } else {
        Tone::Warning
    };
    let tip = if tone == Tone::Warning {
        strings::text(key!("status-renderer-why")).to_owned()
    } else {
        String::new()
    };
    out.push(StatusField {
        tip,
        ..field(StatusKind::Renderer, renderer, tone)
    });
    let log = model.notifications();
    if !log.is_empty() {
        out.push(field(
            StatusKind::Notifications,
            strings::format(key!("status-notifications"), &[&log.len().to_string()]),
            Tone::Normal,
        ));
    }
    out
}

/// The job field of a running job: its kind's label and, in the window, the per cent done (`done × 100 / total`,
/// integer; the phase text while indeterminate).
pub fn job_field(model: &Frame, job: &crate::jobs::JobEntry) -> String {
    let label = strings::text(job.kind.label_key());
    if model.mode() == crate::shell::Mode::Headless {
        return label.to_owned();
    }
    match job.progress() {
        Some(p) if p.total > 0 => {
            let pct = u64::from(p.done) * 100 / u64::from(p.total);
            strings::format(key!("status-job"), &[label, &pct.to_string()])
        }
        Some(p) => strings::format(key!("status-job-phase"), &[label, &phase_text(p.phase)]),
        None => label.to_owned(),
    }
}

/// The phase word of a job's progress as text (`building` reads "building pages").
pub fn phase_text(phase: &str) -> String {
    match phase {
        "building" => strings::text(key!("job-phase-building")).to_owned(),
        "drawing" => strings::text(key!("job-phase-drawing")).to_owned(),
        "writing" => strings::text(key!("job-phase-writing")).to_owned(),
        other => other.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::grid_words;
    use crate::strings::LengthOf;

    /// A grid in the status bar's words, which the Properties sheet's Connection grid row shows too, in the mark of
    /// whose grid it is.
    #[test]
    fn a_grid_reads_as_the_status_bar_writes_it() {
        let point = LengthOf::Project(false);
        assert_eq!(
            [
                grid_words(7_937_500, 3, point),
                grid_words(4_000_000, 1, point),
                grid_words(2_500_000, 1, point),
                grid_words(2_500_000, 1, LengthOf::Project(true))
            ],
            ["2.65 mm", "4 mm", "2.5 mm", "2,5 mm"]
        );
    }

    /// The `-one` counts, a wire with no number and no potential, the ends that
    /// are no labelled connection point, and the junction, interruption point and structure box without a
    /// folio, whole, in en-GB and nl-NL.
    #[test]
    fn every_live_description_form_reads_whole_in_both_languages() {
        use super::{SelectionWords, WireEnd, words_text};
        use crate::strings;
        let all = [
            SelectionWords::Device {
                tag: "-K1".into(),
                kind: Some(ew_api::Text::bare(ew_api::TextArg::Plain("Coil A1-A2".into()))),
                folio: Some("102".into()),
                cps: 1,
                wires: 1,
            },
            SelectionWords::Device {
                tag: "-K2".into(),
                kind: None,
                folio: None,
                cps: 0,
                wires: 0,
            },
            SelectionWords::Wire {
                number: None,
                potential: None,
                from: WireEnd::UnnamedPoint,
                to: WireEnd::Unknown,
            },
            SelectionWords::Wire {
                number: Some("7".into()),
                potential: Some("L1".into()),
                from: WireEnd::Point("-K1:A1".into()),
                to: WireEnd::Junction,
            },
            SelectionWords::Junction {
                folio: None,
                wires: 1,
            },
            SelectionWords::InterruptionPoint {
                name: "L-1".into(),
                folio: None,
            },
            SelectionWords::StructureBox {
                caption: None,
                folio: Some("103".into()),
            },
            SelectionWords::StructureBox {
                caption: Some("Feed".into()),
                folio: None,
            },
        ];
        let read = || all.iter().map(words_text).collect::<Vec<_>>();
        assert_eq!(
            read(),
            [
                "-K1, Coil A1-A2, folio 102, 1 connection point, 1 wire",
                "-K2, Device",
                "Unnumbered wire, a connection point to an end from a newer file format",
                "7, L1, -K1:A1 to a junction",
                "Junction, 1 wire",
                "Interruption point L-1",
                "Structure box, folio 103",
                "Structure box Feed",
            ]
        );
        assert!(strings::set_locale("nl"));
        assert_eq!(
            read(),
            [
                "-K1, Coil A1-A2, folio 102, 1 aansluitpunt, 1 draad",
                "-K2, Apparaat",
                "Ongenummerde draad, een aansluitpunt naar een uiteinde uit een nieuwere bestandsindeling",
                "7, L1, -K1:A1 naar een aftakking",
                "Aftakking, 1 draad",
                "Onderbrekingspunt L-1",
                "Structuurkader, folio 103",
                "Structuurkader Feed",
            ]
        );
        assert!(strings::set_locale("en"));
    }
}
