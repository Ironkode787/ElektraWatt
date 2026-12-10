// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `ui.describe` text: the visible user interface as text, one line per
//! element, in paint order. It is what an agent reads instead of a screenshot.
//!
//! Paint order: the window title, the app menu with every entry and its enabled state (and reason), the command bar,
//! the banner,
//! the first-run flow, the wizard, or the project view (the page navigator, the canvas tabs and the focus, the page
//! view and its canvas lines, the workspace and its layout), or the start page, the status bar, then the palette or a dialog, then the last documentation request.
//! Directory names appear, paths never. The structural words are fixed English machine text; quoted text is user text
//! (a label, a name). A record ID is printed as its alias `@n`, a value token like a number ([`crate::alias`]): the hovered entity and the selection unquoted, an
//! ID inside a quoted text inside the quotes; no UUID reaches the text.

use ew_api::output::{PageTables, TableCp, TableEnd, TableRep};

use crate::actions::{self, ActionItem, MenuEntry, PaletteRun};
use crate::canvas::PageId;
use crate::canvas::{CanvasPage, mm3, round_tenth};
use crate::first_run::FirstRunStep;
use crate::key;
use crate::navigator::RowKind;
use crate::navigators::table::GestureCellText;
use crate::properties::{Provenance, RowValue};
use crate::settings::{KEYMAPS, LANGUAGES, THEMES};
use crate::shell::plc;
use crate::shell::start;
use crate::shell::{Dialog, Focus, ShellModel};
use crate::strings;
use crate::strings::Key;
use crate::wizard::{FieldKind, Step, fields_of};

mod dialogs;

use dialogs::{dialog, startup_lines};

mod page;

use page::page_quoted;
pub use page::{page_bridge_lines, page_describe, page_table_lines, page_wires};
pub(crate) use page::{pin_in_sentence, rep_tag, terminal_in_sentence};

/// The most rows a navigator prints in the describe text: a window around the cursor.
pub const NAV_WINDOW: usize = 50;

fn item_line(indent: &str, item: &ActionItem) -> String {
    let mut line = format!(
        "{indent}{}",
        strings::format(key!("describe-item"), &[item.id, &item.label])
    );
    if !item.shortcut.is_empty() {
        line.push_str(&format!(" [{}]", item.shortcut));
    }
    if item.checked {
        line.push_str(" (checked)");
    }
    match (&item.enabled, &item.reason) {
        (true, _) => line.push_str(" enabled"),
        (false, Some(reason)) => line.push_str(&format!(" disabled: {reason}")),
        (false, None) => line.push_str(" disabled"),
    }
    line
}

/// The text of `ui.actions`: every action of the registry, one line each in registry order, as the describe text
/// prints a menu item (its ID, label, shortcut, and whether it runs now, with the reason when not), then its
/// parameters as `name[?]:type`, when it has any.
pub fn actions(model: &ShellModel) -> String {
    let mut out = String::new();
    for meta in crate::actions::ACTIONS {
        out.push_str(&item_line("", &crate::actions::item_of(meta, model)));
        if !meta.params.is_empty() {
            out.push_str(&format!(" params: {}", meta.signature()));
        }
        out.push('\n');
    }
    out
}

/// `"a" | "b"`: the options of a choice, each quoted as user text.
fn quoted_list(items: impl Iterator<Item = String>) -> String {
    items.map(|i| format!("\"{i}\"")).collect::<Vec<_>>().join(" | ")
}

fn quick_label(prefix: &str, value: &str) -> String {
    strings::text(Key::run_time(&format!("{prefix}-{value}"))).to_owned()
}

/// The start page (doc 16 §3.7): the recent projects by name and the ones not found, what new projects start from, the
/// buttons by their labels, the two settings and the privacy line; no folder and no time, so a transcript is the same on
/// every machine and day.
fn start_page(model: &ShellModel, lines: &mut Vec<String>) {
    let button = |key: Key<'_>| format!("  button \"{}\"", strings::text(key));
    let action = |id: &str| {
        let label = actions::find(id).map_or("", |a| a.label());
        format!("  button \"{label}\"")
    };
    let page = model.lens::<start::State>().start_page();
    lines.push("start page".to_owned());
    lines.push(action("file.open"));
    lines.push(action("file.new"));
    for row in &page.recent {
        lines.push(format!("  recent {} \"{}\"", row.index + 1, row.name));
    }
    if page.recent.is_empty() {
        lines.push(button(key!("start-sample")));
        lines.push(button(key!("start-first-tutorial")));
        lines.push(button(key!("start-first-new")));
    }
    // The names only: a transcript holds no folder.
    for name in page.missing_names() {
        lines.push(format!("  not found \"{name}\""));
    }
    if !page.missing.is_empty() {
        lines.push(button(key!("start-recent-remove")));
    }
    match &page.starts_from {
        crate::shell::StartsFrom::Template { name, .. } => {
            lines.push(format!("  starts from \"{name}\""));
            lines.push(button(key!("templates-edit")));
        }
        crate::shell::StartsFrom::Missing { name } => {
            lines.push(format!("  starts from \"{name}\" not found"));
        }
        crate::shell::StartsFrom::NoneChosen => lines.push("  starts from none".to_owned()),
        crate::shell::StartsFrom::NoneYet => {
            lines.push("  starts from none".to_owned());
            lines.push(button(key!("start-template-make")));
        }
    }
    lines.push(action("templates.open"));
    lines.push(button(key!("start-sample")));
    lines.push(button(key!("start-tutorials")));
    lines.push(button(key!("start-import-qet")));
    lines.push(action("parts.open"));
    let settings = model.settings();
    lines.push(format!(
        "  quick \"{}\": \"{}\" (options: {})",
        strings::text(key!("start-quick-language")),
        quick_label("language", &settings.language),
        quoted_list(LANGUAGES.iter().map(|l| quick_label("language", l)))
    ));
    lines.push(format!(
        "  quick \"{}\": \"{}\" (options: {})",
        strings::text(key!("start-quick-keymap")),
        quick_label("keymap", &settings.keymap),
        quoted_list(KEYMAPS.iter().map(|k| quick_label("keymap", k)))
    ));
    // This version has no update check, whatever the stored setting says.
    let privacy = strings::text(key!("start-update-check"));
    lines.push(format!("  label \"{privacy}\""));
}

fn first_run(model: &ShellModel, lines: &mut Vec<String>) {
    let Some(run) = model.first_run() else { return };
    let s = model.settings();
    lines.push(format!(
        "first run \"{}\": step {} of {} \"{}\"",
        strings::text(key!("firstrun-title")),
        run.step.index() + 1,
        FirstRunStep::ALL.len(),
        strings::text(run.step.title_key())
    ));
    let text_key = match run.step {
        FirstRunStep::Language => key!("firstrun-text-language"),
        FirstRunStep::Origin => key!("firstrun-text-origin"),
        FirstRunStep::Privacy => key!("firstrun-text-privacy"),
        FirstRunStep::Appearance => key!("firstrun-text-appearance"),
    };
    lines.push(format!("  label \"{}\"", strings::text(text_key)));
    match run.step {
        FirstRunStep::Language => lines.push(format!(
            "  choice \"{}\": \"{}\"",
            strings::text(key!("firstrun-step-language")),
            quick_label("language", &s.language)
        )),
        FirstRunStep::Origin => lines.push(format!(
            "  choice \"{}\": \"{}\"",
            strings::text(key!("firstrun-step-origin")),
            if s.comes_from.is_empty() {
                "-".to_owned()
            } else {
                quick_label("origin", &s.comes_from)
            }
        )),
        FirstRunStep::Privacy => {
            lines.push(format!(
                "  button \"{}\"",
                strings::text(key!("about-privacy-button"))
            ));
        }
        FirstRunStep::Appearance => {
            lines.push(format!(
                "  choice \"{}\": \"{}\" (options: {})",
                strings::text(key!("firstrun-theme")),
                quick_label("theme", &s.theme),
                quoted_list(THEMES.iter().map(|t| quick_label("theme", t)))
            ));
            lines.push(format!(
                "  choice \"{}\": {}%",
                strings::text(key!("firstrun-scale")),
                (s.ui_scale * 100.0).round()
            ));
        }
    }
    for (key, _) in crate::first_run::footer(run.step) {
        lines.push(format!("  button \"{}\"", strings::text(key)));
    }
}

fn wizard(model: &ShellModel, lines: &mut Vec<String>) {
    let Some(w) = model.wizard() else { return };
    let step = w.step();
    lines.push(format!(
        "wizard \"{}\": step {} of {} \"{}\" (#{})",
        strings::text(key!("wizard-title")),
        step.index() + 1,
        Step::ALL.len(),
        strings::text(step.title_key()),
        step.number()
    ));
    lines.push(format!("  label \"{}\"", strings::text(step.hint_key())));
    lines.push(format!("  label \"{}\"", strings::text(step.later_key())));
    if step == Step::Review {
        // The name and the folder as form rows (the folder by its name: paths never), then the choices by step.
        lines.push(format!(
            "  field \"{}\": \"{}\"",
            strings::text(key!("form-name")),
            model.lens::<start::State>().wizard_name().unwrap_or_default()
        ));
        if w.finished_dir().is_none()
            && let Some(folder) = model.lens::<start::State>().wizard_folder()
        {
            lines.push(format!(
                "  field \"{}\": \"{}\"",
                strings::text(key!("new-project-folder")),
                folder
                    .file_name()
                    .map(|n| n.to_string_lossy())
                    .unwrap_or_default()
            ));
            lines.push(format!(
                "  button \"{}\"",
                strings::text(key!("new-project-browse"))
            ));
        }
        let mut shown = None;
        for line in w.review(model.mode() == crate::shell::Mode::Gui) {
            if shown != Some(line.step) {
                shown = Some(line.step);
                lines.push(format!(
                    "  step {} \"{}\" button \"{}\"",
                    line.step.number(),
                    strings::text(line.step.title_key()),
                    strings::text(key!("wizard-review-change"))
                ));
            }
            lines.push(format!(
                "  review \"{}\": \"{}\" {}",
                line.label,
                line.value,
                if line.written { "written" } else { "kept" }
            ));
        }
        lines.push(format!(
            "  check \"{}\": {}",
            strings::text(key!("wizard-use-for-new")),
            if w.use_for_new() { "on" } else { "off" }
        ));
    } else {
        for f in fields_of(step) {
            let label = strings::text(f.label_key);
            match f.kind {
                FieldKind::Choice(choices) => {
                    let options = choices
                        .iter()
                        .map(|c| strings::text(Key::run_time(&format!("choice-{}-{c}", f.key))).to_owned());
                    lines.push(format!(
                        "  choice \"{label}\": \"{}\" (options: {})",
                        w.draft().display_value(f),
                        quoted_list(options)
                    ));
                }
                FieldKind::Text | FieldKind::Multiline => {
                    lines.push(format!("  field \"{label}\": \"{}\"", w.draft().display_value(f)));
                }
            }
        }
        for line in w.example(None) {
            lines.push(format!("  example \"{}\"", line.trim_start()));
        }
    }
    if let Some(error) = w.error() {
        lines.push(format!("  error: {error}"));
    }
    let preview = match w.preview_content() {
        Ok(_) => "ready".to_owned(),
        Err(why) => format!("unavailable \"{why}\""),
    };
    lines.push(format!(
        "  preview \"{}\": {preview}",
        strings::text(if w.preview_is_cover() {
            key!("wizard-preview-cover")
        } else {
            key!("wizard-preview-page")
        })
    ));
    if w.finished_dir().is_some() {
        // The template is written; what is left is Close.
        lines.push(format!("  button \"{}\"", strings::text(key!("wizard-close"))));
        return;
    }
    // Close with answers in it asks what becomes of them.
    if w.closing() {
        lines.push(format!("  label \"{}\"", strings::text(key!("wizard-closing"))));
        for key in [
            key!("wizard-cancel"),
            key!("wizard-closing-stay"),
            key!("wizard-closing-discard"),
        ] {
            lines.push(format!("  button \"{}\"", strings::text(key)));
        }
        return;
    }
    if step != Step::Company {
        lines.push(format!("  button \"{}\"", strings::text(key!("wizard-back"))));
    }
    if step == Step::Review {
        lines.push(format!("  button \"{}\"", strings::text(key!("wizard-create"))));
    } else {
        lines.push(format!("  button \"{}\"", strings::text(key!("wizard-next"))));
    }
    lines.push(format!("  button \"{}\"", strings::text(key!("wizard-reset"))));
    lines.push(format!("  button \"{}\"", strings::text(key!("wizard-cancel"))));
}

/// The first row of the describe window: `clamp(cursor − 10, 0, max(0, n − 50))`.
fn window_start(n: usize, cursor: Option<usize>) -> usize {
    cursor
        .unwrap_or(0)
        .saturating_sub(10)
        .min(n.saturating_sub(NAV_WINDOW))
}

/// The navigator lines: the header, then one line per row on show; with more than 50 rows the header ends with `showing <a> to <b>` and only the window around the cursor is printed.
fn navigator_lines(model: &ShellModel, lines: &mut Vec<String>) {
    let nav = model.navigator();
    let all = model.navigator_rows();
    let cursor = model.navigator_row_key();
    let at = cursor.as_ref().and_then(|c| all.iter().position(|r| &r.key == c));
    let start = window_start(all.len(), at);
    let end = (start + NAV_WINDOW).min(all.len());
    let showing = if all.len() > NAV_WINDOW {
        format!(" showing {} to {end}", start + 1)
    } else {
        String::new()
    };
    lines.push(format!(
        "navigator \"{}\" mode {} sort {} filter \"{}\"{showing}",
        strings::text(key!("pages-title")),
        nav.mode.word(),
        nav.sort.word(),
        nav.filter
    ));
    let rows = model.page_rows();
    let current = model.current_page();
    for row in all.into_iter().skip(start).take(NAV_WINDOW) {
        let mut line = format!("  row level {}", row.level);
        match &row.kind {
            RowKind::Node { label, .. } => {
                line.push_str(&format!(
                    " \"{label}\" {}",
                    if row.expanded { "expanded" } else { "collapsed" }
                ));
            }
            RowKind::Page(i) => {
                let r = &rows[*i];
                line.push_str(&format!(" page \"{}\" \"{}\"", r.folio, r.title));
                if r.generated {
                    line.push_str(" generated");
                }
                if !r.printed {
                    line.push_str(" not-printed");
                }
                if r.qet_grid {
                    line.push_str(&format!(" badge \"{}\"", strings::text(key!("badge-qet-grid"))));
                }
                // The "Changed in" column, the revision that last changed the page.
                if let Some(label) = &r.changed_in {
                    line.push_str(&format!(" changed \"{label}\""));
                }
                if current == Some(PageId::of(r)) {
                    line.push_str(" current");
                }
            }
        }
        // A marked row (no Pages line changes while nothing is marked).
        if nav.is_marked(&row.key) {
            line.push_str(" selected");
        }
        if cursor.as_deref() == Some(row.key.as_str()) {
            line.push_str(" cursor");
        }
        lines.push(line);
    }
}

/// The lines of every open navigator other than Pages: the header with the kind, the view, the sort, the
/// filter, the row count and the window, then one line per row of the window around the cursor.
fn other_navigator_lines(model: &ShellModel, lines: &mut Vec<String>) {
    let pages = crate::navigators::NavKind::Pages;
    let kinds = model
        .nav(pages)
        .map(|_| pages)
        .into_iter()
        .chain(model.open_navigators());
    for kind in kinds {
        let Some(nav) = model.nav(kind) else { continue };
        let rows = model.shown_rows(kind);
        let cursor = model.nav_cursor(kind);
        let at = cursor
            .as_ref()
            .and_then(|c| rows.iter().position(|r| &r.key == c));
        let start = window_start(rows.len(), at);
        let end = (start + NAV_WINDOW).min(rows.len());
        lines.push(format!(
            "navigator \"{}\" kind {} view {}{} sort \"{}\" {} filter \"{}\"{} rows {} showing {} to {end}",
            strings::text(crate::layout::nav_title_key(kind)),
            kind.word(),
            nav.view.word(),
            if nav.table_mode().is_some() { " table" } else { "" },
            user(&nav.sort_label()),
            if nav.descending { "descending" } else { "ascending" },
            user(&nav.filter),
            // The strip the editor shows by its ID, in words.
            nav.scope_label()
                .map_or_else(String::new, |s| format!(" strip \"{}\"", user(&s))),
            rows.len(),
            if rows.is_empty() { 0 } else { start + 1 },
        ));
        // The Messages pane's header line.
        if kind == crate::navigators::NavKind::Messages
            && let Some(c) = model.messages_counts()
        {
            let mut line = format!(
                "  messages scheme \"{}\" errors {} warnings {} infos {} waived {} pending {}",
                user(model.messages_scheme().unwrap_or_default()),
                c.errors,
                c.warnings,
                c.infos,
                c.waived,
                c.pending
            );
            let sevs = model.messages_severity_filter();
            if !sevs.is_empty() {
                let csv: Vec<&str> = sevs.iter().map(|s| s.name()).collect();
                line.push_str(&format!(" filter-severities {}", csv.join(",")));
            }
            if model.messages_waived_only() {
                line.push_str(" waived-only");
            }
            lines.push(line);
        }
        let table = nav.table();
        // The table's lines.
        if let (Some(mode), Some(t)) = (nav.table_mode(), table) {
            table_lines(
                model,
                kind,
                nav,
                mode,
                t,
                &rows[start..end],
                cursor.as_deref(),
                lines,
            );
            continue;
        }
        for r in rows.iter().skip(start).take(NAV_WINDOW) {
            let mut line = format!(
                "  row level {} {} \"{}\"",
                r.level,
                r.role,
                user(&label_of(table, &r.key))
            );
            if let Some(n) = table.and_then(|t| t.nodes.iter().find(|n| n.key == r.key)) {
                for b in &n.badges {
                    line.push_str(&format!(" badge \"{}\"", user(b)));
                }
            }
            // A pending finding's badge follows its others.
            if r.finding.is_some_and(|f| f.pending) {
                line.push_str(" badge \"pending\"");
            }
            match r.expanded {
                Some(true) => line.push_str(" expanded"),
                Some(false) => line.push_str(" collapsed"),
                None => {}
            }
            if r.marked {
                line.push_str(" selected");
            }
            if cursor.as_deref() == Some(r.key.as_str()) {
                line.push_str(" cursor");
            }
            // A highlighted row ends with its slot.
            if let Some(slot) = model.row_highlight_slot(kind, &r.key) {
                line.push_str(&format!(" highlight {slot}"));
            }
            lines.push(line);
        }
        // The detail lines of the cursor's finding.
        if kind == crate::navigators::NavKind::Messages
            && let Some(d) = model.messages_detail()
        {
            lines.push(format!(
                "  detail rule \"{}\" title \"{}\" kind {} severity {}",
                user(&d.rule),
                user(&d.title),
                d.kind,
                d.severity
            ));
            lines.push(format!("  detail message \"{}\"", user(&d.message)));
            if let Some(fix) = &d.fix {
                lines.push(format!("  detail fix \"{}\"", user(fix)));
            }
            // A waived finding (Unwaive in the window).
            if d.waived {
                lines.push("  detail waived".to_owned());
            }
        }
    }
}

/// A navigator's table: the `columns` line of the column labels on show, one `row` line per row of the window
/// with its cells on show quoted (` selected`, ` cursor "<column label>"`, the highlight slot), then the cell edit
/// (`editing "<column label>" buffer "<text>"`), its error, and the pattern dialog (`pattern "<pattern>" values
/// "<text>" …` with the first five texts, or `invalid "<message>"`).
#[allow(clippy::too_many_arguments)]
fn table_lines(
    model: &ShellModel,
    kind: crate::navigators::NavKind,
    nav: &crate::navigators::Navigator,
    mode: &crate::navigators::table::TableMode,
    table: &crate::navigators::NavTable,
    rows: &[crate::shell::ShownRow],
    cursor: Option<&str>,
    lines: &mut Vec<String>,
) {
    let shown = mode.shown_columns(table);
    let quoted = |cols: &mut dyn Iterator<Item = &str>| -> String {
        cols.map(|c| format!(" \"{}\"", user(c))).collect::<String>()
    };
    lines.push(format!(
        "  columns{}",
        quoted(&mut shown.iter().map(|i| table.columns[*i].label.as_str()))
    ));
    let cursor_col = mode.cursor_column(table).map(|c| table.columns[c].label.clone());
    for r in rows {
        let Some(node) = table.nodes.iter().find(|n| n.key == r.key) else {
            continue;
        };
        // An accessory row of the strip editor has its own row word.
        let word = if node.role == crate::navigators::NavRole::Accessory {
            "accessory"
        } else {
            "row"
        };
        // A strip without a tag yet in words in its Strip cell.
        let cells: Vec<String> = shown
            .iter()
            .map(|i| crate::navigators::cell_text(table, node, *i))
            .collect();
        let mut line = format!("  {word}{}", quoted(&mut cells.iter().map(String::as_str)));
        if nav.marked().contains(&r.key) {
            line.push_str(" selected");
        }
        if cursor == Some(r.key.as_str())
            && let Some(c) = &cursor_col
        {
            line.push_str(&format!(" cursor \"{}\"", user(c)));
        }
        if let Some(slot) = model.row_highlight_slot(kind, &r.key) {
            line.push_str(&format!(" highlight {slot}"));
        }
        lines.push(line);
    }
    if let Some(e) = mode.edit() {
        let label = table
            .columns
            .iter()
            .find(|c| c.key == e.column)
            .map_or(e.column.as_str(), |c| c.label.as_str());
        lines.push(format!(
            "  editing \"{}\" buffer \"{}\"",
            user(label),
            user(&e.buffer)
        ));
    }
    if let Some((pattern, values)) = model.pattern_preview(kind) {
        match values {
            Ok(v) => lines.push(format!(
                "  pattern \"{}\" values{}",
                user(&pattern),
                quoted(&mut v.iter().map(String::as_str))
            )),
            Err(message) => lines.push(format!(
                "  pattern \"{}\" invalid \"{}\"",
                user(&pattern),
                user(&message)
            )),
        }
    }
    if let Some(message) = mode.error() {
        lines.push(format!("  error \"{}\"", user(message)));
    }
}

/// The label of a row of a navigator table.
fn label_of(table: Option<&std::sync::Arc<crate::navigators::NavTable>>, key: &str) -> String {
    table
        .and_then(|t| t.nodes.iter().find(|n| n.key == key))
        // A strip without a tag yet in words.
        .map(|n| {
            if n.role == crate::navigators::NavRole::Strip {
                crate::navigators::strip_label(&n.label)
            } else {
                n.label.clone()
            }
        })
        .unwrap_or_default()
}

/// The tab lines: per group its header, then one line per tab; the selected tab with its history.
fn tab_lines(model: &ShellModel, lines: &mut Vec<String>) {
    let Some(area) = model.area() else { return };
    let n = area.groups.len();
    for (g, group) in area.groups.iter().enumerate() {
        let focused = if g == area.focused { " focused" } else { "" };
        lines.push(format!("tabs group {} of {n}{focused}", g + 1));
        for (i, tab) in group.tabs.iter().enumerate() {
            let (folio, title) = model.tab_row(tab).map_or((String::new(), String::new()), |r| {
                (r.folio.clone(), r.title.clone())
            });
            let mut line = format!("  tab \"{folio}\" \"{title}\"");
            // A station's view names its station.
            if tab.station.is_some() {
                line = format!("  tab station \"{}\"", user(&model.tab_title(tab)));
            }
            if i == group.active {
                line.push_str(&format!(
                    " selected history back {} forward {}",
                    tab.history.back_len(),
                    tab.history.forward_len()
                ));
            }
            lines.push(line);
        }
    }
    match model.focus() {
        Some(Focus::Navigator(crate::navigators::NavKind::Pages)) => {
            lines.push("focus navigator".to_owned());
        }
        Some(Focus::Navigator(k)) => lines.push(format!("focus navigator kind {}", k.word())),
        Some(Focus::Canvas(g)) => lines.push(format!("focus canvas group {}", g + 1)),
        Some(Focus::Properties) => lines.push("focus properties".to_owned()),
        Some(Focus::Find) => lines.push("focus find".to_owned()),
        Some(Focus::CommandBar) => lines.push("focus commandbar".to_owned()),
        Some(Focus::History) => lines.push("focus history".to_owned()),
        None => {}
    }
}

/// A user text of the property grid's lines as the describe text quotes it: a double quote becomes a single one (the
/// quoting stays unambiguous). A UUID in it is printed as its alias `@n` with the rest of the text.
pub(crate) fn user(text: &str) -> String {
    text.replace('"', "'")
}

/// The provenance of a row in the describe text: its word and quoted chip text (UUIDs left out).
fn provenance_words(p: &Provenance) -> String {
    match p {
        Provenance::Authored => "authored".to_owned(),
        Provenance::Inherited { from } => format!("inherited \"{}\"", user(&strings::render(from))),
        Provenance::Derived { via } => format!("derived \"{}\"", user(&strings::render(via))),
        Provenance::Overridden { note } => format!("overridden \"{}\"", user(&strings::render(note))),
        Provenance::Frozen { note } => format!("frozen \"{}\"", user(&strings::render(note))),
        Provenance::Library { item } => format!("library \"{}\"", user(&strings::render(item))),
        Provenance::Generated { block } => format!("generated \"{}\"", user(&strings::render(block))),
        Provenance::Varies { .. } => String::new(),
    }
}

/// The property grid's lines, after the navigator's; none while the pane is closed.
fn properties_lines(model: &ShellModel, lines: &mut Vec<String>) {
    let props = model.property_grid();
    let (true, Some(sheet)) = (model.properties_shown(), props.sheet()) else {
        return;
    };
    let kinds: Vec<String> = sheet
        .header
        .kinds
        .iter()
        .map(|(k, n)| format!("{k} {n}"))
        .collect();
    let kinds = if kinds.is_empty() {
        String::new()
    } else {
        format!(" kinds {}", kinds.join(" "))
    };
    lines.push(format!(
        "properties \"{}\" items {}{kinds}",
        user(&sheet.header.title),
        sheet.header.items
    ));
    // The fact line under the title, as the window draws it.
    let facts: Vec<String> = crate::properties::fact_line(sheet, crate::properties::face_of(sheet))
        .into_iter()
        .map(|f| f.text)
        .collect();
    if !facts.is_empty() {
        lines.push(format!("properties facts \"{}\"", user(&facts.join(" \u{b7} "))));
    }
    for f in &sheet.header.findings {
        lines.push(format!(
            "properties finding {} \"{}\" \"{}\"",
            f.severity,
            user(&f.rule),
            user(&f.message)
        ));
    }
    if let Some(r) = &sheet.read_only {
        lines.push(format!("properties read-only \"{}\"", user(r)));
    }
    if sheet.missing > 0 {
        lines.push(format!("properties missing {}", sheet.missing));
    }
    if sheet.sections.is_empty() {
        let reason = crate::properties::empty_sheet_text(sheet);
        lines.push(format!("properties none \"{}\"", user(&reason)));
    }
    // The sheet as its face lays it out (doc 16 §6.1): the Key rows, each topic's line (a closed one with its summary)
    // and its rows while it is open, More, the Advanced rows only while they are shown; under a filter the rows found,
    // each topic's under its caption.
    lines.push(format!("  face {}", crate::properties::face_of(sheet).id));
    for block in model.properties_layout() {
        match block {
            crate::properties::Block::Divider(title) => {
                lines.push(format!("  section \"{}\"", user(&title)));
            }
            crate::properties::Block::Topic(t) if t.open => {
                lines.push(format!("  topic \"{}\" open", user(&t.title)));
            }
            crate::properties::Block::Topic(t) => lines.push(format!(
                "  topic \"{}\" closed \"{}\"",
                user(&t.title),
                user(&t.summary)
            )),
            crate::properties::Block::Caption(title) => {
                lines.push(format!("  caption \"{}\"", user(&title)));
            }
            crate::properties::Block::Rows { rows, .. } => {
                for v in rows {
                    lines.push(row_line(sheet, v.section, v.row));
                }
            }
        }
    }
    let advanced = crate::properties::advanced_count(sheet, model.properties_filter());
    if advanced > 0 {
        let state = if model.properties_show_advanced() {
            "shown"
        } else {
            "hidden"
        };
        lines.push(format!("  advanced {advanced} {state}"));
    }
    if let Some(row) = model.properties_row() {
        lines.push(format!("  focus row \"{}\"", user(&row)));
    }
    if let Some(e) = props.edit() {
        lines.push(format!(
            "  editing \"{}\" buffer \"{}\"",
            user(&e.row),
            user(&e.buffer)
        ));
    }
    if let Some((row, message)) = props.error() {
        lines.push(format!("  error \"{}\" \"{}\"", user(row), user(message)));
    }
    if let Some(c) = props.choices() {
        let texts: Vec<String> = c.items.iter().map(|(t, _)| format!("\"{}\"", user(t))).collect();
        // The highlighted choice (Up, Down) by its index: `selected <i>`.
        let highlight = c.index.map_or_else(String::new, |i| format!(" selected {i}"));
        lines.push(format!(
            "  choices \"{}\" {} {}{highlight}",
            user(&c.row),
            c.items.len(),
            texts.join(" ")
        ));
    }
    if let Some(p) = props.popup() {
        lines.push(format!("  popup {} \"{}\"", p.word(), user(p.row())));
    }
}

/// The find pane's lines, after the property grid's; none while the pane is closed.
fn find_lines(model: &ShellModel, lines: &mut Vec<String>) {
    if !model.find_shown() {
        return;
    }
    let f = model.find_state();
    let onoff = |b: bool| if b { "on" } else { "off" };
    let (regex, case, word, selection) = f.options();
    let mut line = format!("find \"{}\"", user(f.text()));
    if f.replace_mode() {
        line.push_str(&format!(" replace \"{}\"", user(f.replacement())));
    }
    line.push_str(&format!(
        " regex {} case {} word {}",
        onoff(regex),
        onoff(case),
        onoff(word)
    ));
    if selection {
        line.push_str(" selection on");
    }
    let scope: Vec<&str> = f.fields().iter().map(|x| crate::find::field_word(*x)).collect();
    line.push_str(&format!(" scope {}", scope.join(" ")));
    if !f.folios().is_empty() {
        let folios: Vec<String> = f.folios().iter().map(|x| format!("\"{}\"", user(x))).collect();
        line.push_str(&format!(" folios {}", folios.join(" ")));
    }
    let results = f.results();
    if let Some(r) = results {
        line.push_str(&format!(" results {}", r.hits.len()));
        if f.stale(model.revision()) {
            line.push_str(" stale");
        }
    }
    lines.push(line);
    if let Some(r) = results {
        if let Some(e) = &r.error {
            lines.push(format!("find error \"{}\"", user(&crate::find::error_text(e))));
        }
        if r.truncated {
            lines.push("find truncated".to_owned());
        }
        for (i, hit) in r.hits.iter().enumerate() {
            let mut l = format!("  result {}", i + 1);
            if let Some(folio) = &hit.folio {
                l.push_str(&format!(" folio \"{}\"", user(folio)));
            }
            if let Some(cell) = &hit.cell {
                l.push_str(&format!(" cell \"{}\"", user(cell)));
            }
            l.push_str(&format!(
                " \"{}\" \"{}\" \"{}\"",
                user(&hit.subject),
                user(&crate::find::hit_label(hit)),
                user(&hit.before)
            ));
            match (&hit.after, &hit.replaceable) {
                (Some(after), _) => l.push_str(&format!(" -> \"{}\"", user(after))),
                (None, Err(why)) => l.push_str(&format!(" read-only \"{}\"", user(why))),
                (None, Ok(())) => {}
            }
            lines.push(l);
        }
    }
    if let Some(row) = f.row() {
        lines.push(format!("  focus result {}", row + 1));
    }
    if let Some(note) = f.note() {
        lines.push(format!("find status \"{}\"", user(note)));
    }
}

/// The column mapping step while open: `card mapping "list.csv" source "list" saved`, one `column` line per
/// column with its sample and member (`none`: not imported), and the importer's refusal of the map as `error`.
fn parts_map_lines(model: &ShellModel, lines: &mut Vec<String>) {
    let Some(map) = model.parts_map() else {
        return;
    };
    let mut head = format!(
        "card mapping \"{}\" source \"{}\"",
        user(&map.file),
        user(&map.source)
    );
    if map.saved {
        head.push_str(" saved");
    }
    if let crate::shell::parts::MapKind::Report(target) = map.kind {
        head.push_str(match target {
            ew_api::eplan::ReportTarget::Devices => " report devices",
            ew_api::eplan::ReportTarget::Terminals => " report terminals",
            ew_api::eplan::ReportTarget::Connections => " report connections",
        });
    }
    lines.push(head);
    for c in &map.columns {
        let member = c
            .member
            .as_deref()
            .map_or_else(|| "none".to_owned(), |m| format!("\"{}\"", user(m)));
        lines.push(format!(
            "  column \"{}\" sample \"{}\" member {member}",
            user(&c.header),
            user(&c.sample)
        ));
    }
    if let Some(e) = &map.error {
        lines.push(format!("  error \"{}\"", user(e)));
    }
}

/// The table import card: `card <status> "<command>" table-import "<file>" changed <n> kept <n>
/// conflicts <n> refused <n> unknown <n> missing <n>` (status `failed` when the import's command does not preview),
/// then one `cell` line per cell of the file that differs and one `missing` line per table row the file lacks.
fn table_import_lines(card: &crate::properties::Card, rev: u64, lines: &mut Vec<String>) {
    let crate::shell::CardOrigin::TableImport(c) = &card.origin else {
        return;
    };
    let n = c.import.counts();
    let status = match &card.preview.result {
        Err(_) if c.import.command.is_some() => "failed",
        _ => card.preview.status(rev).word(),
    };
    lines.push(format!(
        "card {status} \"{}\" table-import \"{}\" changed {} kept {} conflicts {} refused {} unknown {} missing {}",
        user(&card.preview.name),
        user(&c.source),
        n.changed,
        n.kept,
        n.conflicts,
        n.refused,
        n.unknown,
        n.missing
    ));
    for cell in &c.import.cells {
        let mut line = format!(
            "  cell \"{}\" \"{}\" \"{}\" \"{}\" {}",
            user(&cell.row_label),
            user(&c.column_words(cell)),
            user(&cell.ew),
            user(&cell.file),
            cell.outcome.word()
        );
        if let Some(reason) = &cell.reason {
            line.push_str(&format!(" \"{}\"", user(&crate::strings::render(reason))));
        }
        lines.push(line);
    }
    for row in &c.import.missing {
        lines.push(format!("  missing \"{}\"", user(row)));
    }
}

/// The inline preview card and the toast, after the panes' lines: the card of the property grid or of
/// the find pane's replace.
fn card_and_toast_lines(model: &ShellModel, lines: &mut Vec<String>) {
    let props = model.property_grid();
    if let (Some(card), Some(rev)) = (props.card(), model.revision()) {
        match &card.preview.result {
            // The table import card prints its counts, its cells and its missing rows, also when no
            // cell applies.
            _ if matches!(card.origin, crate::shell::CardOrigin::TableImport(_)) => {
                table_import_lines(card, rev, lines);
            }
            Err(refusal) => {
                lines.push(format!(
                    "card failed \"{}\" \"{}\"",
                    user(&card.preview.name),
                    user(&refusal.words(&card.preview.command))
                ));
                // The paste choice card names its origin, its copies and its two choices.
                if let crate::shell::CardOrigin::PasteVersions(choice) = &card.origin {
                    if let Some(last) = lines.last_mut() {
                        last.push_str(" paste");
                    }
                    for c in &choice.conflicts {
                        lines.push(format!(
                            "  conflict \"{}\" project \"{}\" fragment \"{}\" {}",
                            user(&c.title),
                            user(&c.held),
                            user(&c.pasted),
                            c.class
                        ));
                    }
                    lines.push(format!(
                        "  {}",
                        crate::properties::PasteChoice::choice_line("adapt", choice.adapt)
                    ));
                    lines.push(format!(
                        "  {}",
                        crate::properties::PasteChoice::choice_line("update", choice.update)
                    ));
                }
            }
            Ok(_) => {
                let mut line = format!(
                    "card {} \"{}\" targets {} changes {} tags {} xrefs {}",
                    card.preview.status(rev).word(),
                    user(&card.preview.name),
                    card.targets,
                    card.changes,
                    card.preview.derived.tags.len(),
                    card.preview.derived.xrefs.len()
                );
                // The reorder card names its origin and its folio changes.
                if let crate::shell::CardOrigin::Reorder { notices } = &card.origin {
                    line.push_str(" reorder");
                    for n in crate::shell::tools::notices_words(notices) {
                        line.push_str(&format!(" \"{}\"", user(&n)));
                    }
                }
                // The route card names its origin, its lead and its unrouted rows.
                if let crate::shell::CardOrigin::Route { lead, rows, .. } = &card.origin {
                    line.push_str(&format!(" route \"{}\"", user(&strings::render(lead))));
                    for r in rows {
                        line.push_str(&format!(" \"{}\"", user(&strings::render(r))));
                    }
                }
                // A cabinet's Route card names its origin, its lead and its rows by group.
                if let crate::shell::CardOrigin::Cabinet(c) = &card.origin {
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
                if let crate::shell::CardOrigin::Arrange(a) = &card.origin {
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
                // The quick-fix card names its origin and the finding's rule.
                if let crate::shell::CardOrigin::QuickFix { rule } = &card.origin {
                    line.push_str(&format!(" fix \"{}\"", user(rule)));
                }
                // The table card names its origin.
                if matches!(card.origin, crate::shell::CardOrigin::Table { .. }) {
                    line.push_str(" table");
                }
                lines.push(line);
                // The part card names its origin, the field diff, the devices, the BOM
                // rows and a fork's note.
                if let crate::shell::CardOrigin::Part(p) = &card.origin {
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
        // The table card's invalid and ambiguous cells, numbered by their place in the gesture.
        if let crate::shell::CardOrigin::Table { gesture } = &card.origin {
            for (i, c) in gesture.cells.iter().enumerate() {
                if !c.blocking() {
                    continue;
                }
                let head = format!(
                    "  cell {} \"{}\" \"{}\"",
                    i + 1,
                    user(&c.row_label),
                    user(&c.column_words())
                );
                match (&c.value, c.reason()) {
                    (_, Some(reason)) => lines.push(format!("{head} invalid \"{}\"", user(&reason))),
                    (crate::navigators::table::CellValue::Ambiguous(readings), None) => {
                        let r: String = readings
                            .iter()
                            .map(|(t, _)| format!(" \"{}\"", user(t)))
                            .collect();
                        lines.push(format!("{head} ambiguous{r}"));
                    }
                    _ => {}
                }
            }
        }
    }
    toast_lines(model, lines);
}

/// The visible toasts (doc 16a §6.10), oldest first and the newest last: `toast "<text>"`, then the action's word and
/// `expired` when it is no longer valid.
fn toast_lines(model: &ShellModel, lines: &mut Vec<String>) {
    for n in model.notifications().visible() {
        lines.push(format!("toast \"{}\"{}", user(&n.text), action_words(model, n)));
    }
}

/// ` undo`, ` open expired`, ` undo show_changes`, or nothing: a notification's actions and whether each is still valid.
fn action_words(model: &ShellModel, n: &crate::notifications::Notification) -> String {
    n.actions()
        .into_iter()
        .map(|a| {
            if model.note_action_reason(n, a).is_ok() {
                format!(" {a}")
            } else {
                format!(" {a} expired")
            }
        })
        .collect()
}

/// The Jobs pane while it is open (doc 16 §8.3): `jobs running <k>`, then one line per entry, oldest first. A running job
/// prints no number (they depend on timing).
fn jobs_lines(model: &ShellModel, lines: &mut Vec<String>) {
    if !model.jobs_shown() {
        return;
    }
    let jobs = model.jobs();
    lines.push(format!("jobs running {}", jobs.running()));
    for e in jobs.entries() {
        let head = format!("  job {} {} \"{}\"", e.number, e.kind.word(), user(&e.name));
        lines.push(match &e.status {
            crate::jobs::JobStatus::Running => format!("{head} running"),
            crate::jobs::JobStatus::Done { pages, kib, now } => {
                // A table's end has no page count; a package's counts its files.
                let unit = if matches!(e.kind, crate::jobs::JobKind::Package { .. }) {
                    "files"
                } else {
                    "pages"
                };
                let pages = pages.map(|n| format!(" {unit} {n}")).unwrap_or_default();
                let mut line = format!("{head} done{pages} kib {kib} rev {}", e.rev);
                if let Some(m) = now {
                    line.push_str(&format!(" now {m}"));
                }
                line
            }
            crate::jobs::JobStatus::Cancelled => format!("{head} cancelled"),
            crate::jobs::JobStatus::Failed(cause) => format!("{head} failed \"{}\"", user(cause)),
        });
    }
}

/// One labelled record of a preview or of Show changes: `entity <change> "<kind>" "<label>" [fields "<f>"...]` (the
/// kind is quoted).
fn entity_line(indent: &str, e: &ew_api::output::PreviewEntity) -> String {
    let mut line = format!(
        "{indent}entity {} \"{}\" \"{}\"",
        e.change,
        user(&e.kind),
        user(&e.label)
    );
    if !e.fields.is_empty() {
        line.push_str(" fields");
        for f in &e.fields {
            line.push_str(&format!(" \"{}\"", user(f)));
        }
    }
    line
}

/// At most [`crate::preview::MAX_LIST`] lines of `items`, then `  more <word> <n>`.
fn listed<T>(lines: &mut Vec<String>, items: &[T], word: &str, line: impl Fn(&T) -> String) {
    lines.extend(items.iter().take(crate::preview::MAX_LIST).map(line));
    if items.len() > crate::preview::MAX_LIST {
        lines.push(format!(
            "  more {word} {}",
            items.len() - crate::preview::MAX_LIST
        ));
    }
}

/// The Preview tab while it is open (doc 16a §6.23): `preview none` without a card; else the header, the summary and the lists
/// of entities, tags, cross-reference texts and pages.
fn preview_lines(model: &ShellModel, lines: &mut Vec<String>) {
    if !model.preview_shown() {
        return;
    }
    let (Some(card), Some(rev)) = (model.property_grid().card(), model.revision()) else {
        lines.push("preview none".to_owned());
        return;
    };
    let name = user(&card.preview.name);
    let preview = match &card.preview.result {
        Ok(p) => p,
        Err(refusal) => {
            lines.push(format!(
                "preview \"{name}\" failed \"{}\"",
                user(&refusal.words(&card.preview.command))
            ));
            return;
        }
    };
    lines.push(format!(
        "preview \"{name}\" {} rev {}",
        card.preview.status(rev).word(),
        card.preview.base_rev
    ));
    let pane = model.preview_pane();
    let summary = format!(
        "  summary records {} tags {} xrefs {} pages {}",
        preview.diff().len(),
        pane.tags().len(),
        pane.xrefs().len(),
        pane.pages().len()
    );
    lines.push(summary);
    listed(lines, pane.entities(), "entity", |e| entity_line("  ", e));
    listed(lines, pane.tags(), "tag", |(a, b)| {
        format!("  tag \"{}\" \"{}\"", user(a), user(b))
    });
    listed(lines, pane.xrefs(), "xref", |x| {
        format!(
            "  xref \"{}\" \"{}\" \"{}\"",
            user(&x.folio),
            user(&x.before),
            user(&x.after)
        )
    });
    listed(lines, pane.pages(), "page", |(f, after)| match after {
        Some(a) => format!("  page \"{}\" \"{}\"", user(f), user(a)),
        None => format!("  page \"{}\"", user(f)),
    });
}

/// The glossary pane while it is open: `glossary filter "<text>" rows <n>`, then one line per row on show,
/// `  term "<term>" eplan "<terms>" qet "<terms>"` and the actions it offers.
fn glossary_lines(model: &ShellModel, lines: &mut Vec<String>) {
    if !model.glossary_shown() {
        return;
    }
    let rows = model.glossary_rows();
    lines.push(format!(
        "glossary filter \"{}\" rows {}",
        user(model.glossary_filter()),
        rows.len()
    ));
    for r in rows {
        let mut line = format!(
            "  term \"{}\" eplan \"{}\" qet \"{}\"",
            user(&r.term),
            user(&r.eplan),
            user(&r.qet)
        );
        if !r.actions.is_empty() {
            line.push_str(" actions");
            for a in &r.actions {
                line.push_str(&format!(" {a}"));
            }
        }
        lines.push(line);
    }
}

/// The history panel while it is open (doc 16 §8.1): `history entries <n> cursor <c>`, then its lines newest first (entries
/// numbered from 1, the markers after their revision's entry); the row cursor's entry ends with `cursor`. Show changes
/// follows as `  changes entry <n> records <k>` and at most [`crate::undo_history::MAX_CHANGES`] entity lines.
fn history_lines(model: &ShellModel, lines: &mut Vec<String>) {
    use crate::undo_history::HistoryLine;
    if !model.history_shown() {
        return;
    }
    let pane = model.history_pane();
    let Some(view) = pane.view() else { return };
    lines.push(format!(
        "history entries {} cursor {}",
        view.rows.len(),
        view.cursor
    ));
    for line in pane.lines(model.markers()) {
        match line {
            HistoryLine::Marker(m) => lines.push(format!("  marker \"{}\"", user(&m.text))),
            HistoryLine::Entry { row, state, origin } => {
                let mut text = format!(
                    "  entry {} {} \"{}\" origin \"{}\"",
                    row.index + 1,
                    state.word(),
                    user(&row.label),
                    user(origin)
                );
                if !row.pages.is_empty() {
                    text.push_str(" pages");
                    for f in &row.pages {
                        text.push_str(&format!(" \"{}\"", user(f)));
                    }
                }
                if !row.step {
                    text.push_str(" marker");
                }
                if pane.row_cursor() == Some(row.index) {
                    text.push_str(" cursor");
                }
                lines.push(text);
            }
        }
    }
    if let Some((index, records)) = pane.changes() {
        lines.push(format!("  changes entry {} records {}", index + 1, records.len()));
        for e in records.iter().take(crate::undo_history::MAX_CHANGES) {
            lines.push(entity_line("    ", e));
        }
    }
}

/// The notifications log while its popup is open (doc 16a §6.10): `notifications <n>`, then the entries, newest first.
fn notification_lines(model: &ShellModel, lines: &mut Vec<String>) {
    let log = model.notifications();
    if !log.popup_open() {
        return;
    }
    lines.push(format!("notifications {}", log.len()));
    for n in log.entries() {
        lines.push(format!(
            "  notification {} \"{}\"{}",
            n.serial,
            user(&n.text),
            action_words(model, n)
        ));
    }
}

/// One row's line: key, label, value, provenance, read-only reason, actions.
fn row_line(
    sheet: &crate::properties::PropertySheet,
    section: &crate::properties::SheetSection,
    row: &crate::properties::PropRow,
) -> String {
    let label = crate::properties::row_label(section, row);
    let mut line = format!("    row \"{}\" \"{}\"", user(&row.key), user(&label));
    if crate::properties::is_header(section, row) {
        line.push_str(" group");
        return line;
    }
    match &row.value {
        RowValue::One { text, .. } => line.push_str(&format!(" \"{}\"", user(text))),
        RowValue::Varies { count, texts } => {
            line.push_str(&format!(" varies {count}"));
            for t in texts {
                line.push_str(&format!(" \"{}\"", user(t)));
            }
        }
        RowValue::Absent => line.push_str(" none"),
    }
    let prov = provenance_words(&row.provenance);
    if !prov.is_empty() {
        line.push(' ');
        line.push_str(&prov);
    }
    if let Some(reason) = crate::properties::read_only_reason(sheet, section, row) {
        line.push_str(&format!(" read-only \"{}\"", user(&reason)));
    }
    if !row.actions.is_empty() {
        let words: Vec<&str> = row.actions.iter().map(|a| a.word()).collect();
        line.push_str(&format!(" actions {}", words.join(" ")));
    }
    line
}

fn project_view(model: &ShellModel, lines: &mut Vec<String>) {
    // The Pages navigator in table mode prints as the other navigators do.
    if model.nav(crate::navigators::NavKind::Pages).is_none() {
        navigator_lines(model, lines);
    }
    other_navigator_lines(model, lines);
    properties_lines(model, lines);
    find_lines(model, lines);
    jobs_lines(model, lines);
    preview_lines(model, lines);
    history_lines(model, lines);
    glossary_lines(model, lines);
    // The parts import's column mapping step.
    parts_map_lines(model, lines);
    card_and_toast_lines(model, lines);
    // What the clipboard holds, never its text.
    lines.push(model.clipboard().describe_line());
    tab_lines(model, lines);
    // A station's view on show, in place of its tab's page.
    lines.extend(model.lens::<plc::State>().station_lines());
    // A station's view stands on the page it was opened from.
    match model.current_folio().or(model.station_page_folio()) {
        Some(folio) => lines.push(format!("page view: {folio}")),
        None => lines.push(format!("page view: {}", strings::text(key!("page-no-pages")))),
    }
    canvas_lines(model, lines);
    lines.push(format!("workspace \"{}\"", model.workspace()));
    lines.push(format!("layout: {}", model.layout().describe()));
    // The rails.
    lines.extend(crate::rail::describe_lines(model));
}

/// The menu lines of `entry` at `depth`: an item, a submenu with its items, or a command-bar group
/// with its entries one level deeper.
fn menu_entry_lines(entry: &MenuEntry, depth: usize, lines: &mut Vec<String>) {
    let indent = "  ".repeat(depth);
    match entry {
        MenuEntry::Separator => {}
        MenuEntry::Item(item) => lines.push(item_line(&indent, item)),
        MenuEntry::Submenu { label, items, .. } => {
            lines.push(format!("{indent}submenu \"{label}\""));
            let inner = "  ".repeat(depth + 1);
            lines.extend(items.iter().map(|i| item_line(&inner, i)));
        }
        MenuEntry::Group { label, entries, .. } => {
            lines.push(format!("{indent}group \"{label}\""));
            for e in entries {
                menu_entry_lines(e, depth + 1, lines);
            }
        }
    }
}

/// A command of the command bar as `id "bar label" [shortcut] (checked) enabled|disabled`; the reason of a disabled
/// command is on its menu line.
fn bar_button(b: &crate::command_bar::CommandButton) -> String {
    let mut text = format!("{} \"{}\"", b.id, b.bar_label);
    if !b.shortcut.is_empty() {
        text.push_str(&format!(" [{}]", b.shortcut));
    }
    if b.checked {
        text.push_str(" (checked)");
    }
    text.push_str(if b.enabled { " enabled" } else { " disabled" });
    text
}

/// The command bar's lines as the window shows the bar (`shown_command_bar`: over Parts its tab Part or Drawing, never
/// collapsed): the active tab, then one line per group with its commands in bar order, then the next step; a collapsed
/// bar prints its tab line only.
fn command_bar_lines(model: &ShellModel, lines: &mut Vec<String>) {
    let bar = crate::command_bar::shown_command_bar(model);
    let tab = match &bar.place_tabs {
        Some(p) if p.drawing => strings::text(key!("parts-tab-drawing")),
        Some(_) => strings::text(key!("parts-tab-part")),
        None => bar
            .tabs
            .iter()
            .find(|(t, _)| *t == bar.tab)
            .map_or("", |(_, l)| l.as_str()),
    };
    let mut head = format!("commandbar tab \"{tab}\"");
    if bar.collapsed {
        head.push_str(" collapsed");
        lines.push(head);
        return;
    }
    lines.push(head);
    for g in &bar.groups {
        let buttons: Vec<String> = g.buttons.iter().map(bar_button).collect();
        lines.push(format!("  group \"{}\" {}", g.label, buttons.join(", ")));
    }
    if let Some(next) = &bar.next {
        lines.push(format!("  next step {}", bar_button(next)));
    }
}

/// The HUD's line over the canvas: the tool, what it works on and the prompt (quoted user text).
fn hud_line(model: &ShellModel, lines: &mut Vec<String>) {
    let hud = crate::command_bar::hud(model);
    let mut line = format!("hud tool {} \"{}\"", hud.tool, hud.tool_label);
    if let Some(target) = &hud.target {
        line.push_str(&format!(" target \"{target}\""));
    }
    line.push_str(&format!(" prompt \"{}\"", hud.prompt));
    lines.push(line);
}

/// The canvas lines after the page-view line (section 6.6): millimetres with three decimals from whole
/// nanometres, the zoom with one decimal; the grid and backend labels are quoted user text.
fn canvas_lines(model: &ShellModel, lines: &mut Vec<String>) {
    let Some(c) = model.canvas() else { return };
    let [x0, y0, x1, y1] = c.view_nm();
    lines.push(format!(
        "canvas zoom {:.1} % view {} {} {} {} mm",
        round_tenth(c.zoom() * 100.0),
        mm3(x0),
        mm3(y0),
        mm3(x1),
        mm3(y1)
    ));
    if model.grid_on() && c.page().grid.is_some() {
        lines.push(format!("canvas grid on \"{}\"", crate::status::grid_text(model)));
    } else {
        lines.push("canvas grid off".to_owned());
    }
    // Only while the view is on, so a transcript without it keeps its lines.
    if model.wire_colours_on() {
        lines.push(format!(
            "canvas wire colours {}",
            model
                .wire_colour_overlay(model.area().map_or(0, |a| a.focused))
                .len()
        ));
    }
    let cell = |p: (i64, i64)| {
        c.page()
            .cell_text(p)
            .map_or_else(String::new, |t| format!(" cell \"{t}\""))
    };
    match c.pointer() {
        Some((x, y)) => lines.push(format!("canvas pointer {} {} mm{}", mm3(x), mm3(y), cell((x, y)))),
        None => lines.push("canvas pointer none".to_owned()),
    }
    match c.hover() {
        Some((entity, r)) => lines.push(format!(
            "canvas hover {} box {} {} {} {} mm",
            entity.0,
            mm3(r.min().x.0),
            mm3(r.min().y.0),
            mm3(r.max().x.0),
            mm3(r.max().y.0)
        )),
        None => lines.push("canvas hover none".to_owned()),
    }
    // The printed PLC address of the connection point under the pointer, when it has one.
    if let Some(cp) = c.hovered_cp()
        && let Some(address) = c
            .page()
            .tables
            .cps
            .iter()
            .find(|t| t.id == cp.id)
            .and_then(|t| t.plc_address.as_deref())
    {
        lines.push(format!(
            "canvas hover cp \"{}\" address \"{}\"",
            user(&cp.label),
            user(address)
        ));
    }
    match c.cursor() {
        Some((x, y)) => {
            let cp = c
                .cursor_cp()
                .map_or_else(String::new, |cp| format!(" cp \"{}\"", cp.label));
            lines.push(format!(
                "canvas cursor {} {} mm{}{cp}",
                mm3(x),
                mm3(y),
                cell((x, y))
            ));
        }
        None => lines.push("canvas cursor none".to_owned()),
    }
    match c.hovered_link() {
        None => lines.push("canvas link none".to_owned()),
        Some(l) => match &l.target {
            None => lines.push("canvas link external".to_owned()),
            Some(t) => match &t.cell {
                Some(cell) => lines.push(format!("canvas link \"{cell}\" folio \"{}\"", t.folio)),
                None => lines.push(format!("canvas link folio \"{}\"", t.folio)),
            },
        },
    }
    lines.push(format!("canvas backend \"{}\"", model.canvas_backend().label()));
    if model.frame_stats_shown() {
        lines.push("canvas statistics shown".to_owned());
    }
    lines.push(format!("canvas renderer {}", crate::script::renderer_word(model)));
    // The chip line "Not on this page" (doc 16a §6.24).
    if !model.chips().is_empty() {
        let chips: Vec<String> = model
            .chips()
            .iter()
            .map(|c| format!("\"{}\"", user(&c.text())))
            .collect();
        lines.push(format!("  elsewhere {}", chips.join(" ")));
    }
    // The highlights drawn on the shown page (doc 16a §7.5), oldest first.
    if let Some(group) = model.area().map(|a| a.focused) {
        let shown = model.highlight_overlay(group);
        for h in model.highlights().items() {
            let drawn = shown
                .iter()
                .find(|(item, _)| matches!(item, crate::tools::OverlayItem::Highlight { slot, .. } if *slot == h.slot))
                .map(|(_, n)| *n);
            if let Some(n) = drawn {
                lines.push(format!(
                    "  highlight slot {} {} \"{}\" connections {n}",
                    h.slot,
                    h.word(),
                    user(&h.name)
                ));
            }
        }
    }
    tool_lines(model, lines);
    // The HUD over the canvas.
    hud_line(model, lines);
}

/// The tool lines after the canvas lines: the active tool, the snap indicator, the selection and its
/// live description, the kept preview, the overlay with its labels and the link preview while shown. The tool's label and hint, a failed
/// preview's message and the labels are quoted user text.
fn tool_lines(model: &ShellModel, lines: &mut Vec<String>) {
    let tool = model.tool();
    lines.push(format!(
        "canvas tool \"{}\" state {} hint \"{}\"",
        crate::tools::tool_label(tool.name()),
        tool.state(),
        model.tool_hint()
    ));
    match model.snap_indicator() {
        Some(s) => {
            let (x, y) = s.at_nm;
            match &s.label {
                Some(label) => lines.push(format!(
                    "canvas snap {} \"{label}\" at {} {} mm",
                    s.kind.word(),
                    mm3(x),
                    mm3(y)
                )),
                None => lines.push(format!(
                    "canvas snap {} at {} {} mm",
                    s.kind.word(),
                    mm3(x),
                    mm3(y)
                )),
            }
        }
        None => lines.push("canvas snap none".to_owned()),
    }
    let selection = model.selection();
    if selection.is_empty() {
        lines.push("canvas selection none".to_owned());
    } else {
        // The IDs as value tokens, which the printer turns into aliases `@n`.
        let ids: Vec<String> = selection.items.iter().map(|e| e.0.to_string()).collect();
        lines.push(format!(
            "canvas selection {} {}",
            selection.items.len(),
            ids.join(" ")
        ));
        // What the live region says of the selection, quoted as user text as the page items' texts are
        // (a line break or a `"` in a free text never splits or ends the line).
        lines.push(format!(
            "canvas live {}",
            page_quoted(&crate::status::selection_text(model))
        ));
    }
    match (model.preview_state(), model.preview_status()) {
        (Some(p), Some(status)) => match &p.result {
            Err(refusal) => lines.push(format!(
                "canvas preview failed \"{}\" \"{}\"",
                p.name,
                refusal.words(&p.command)
            )),
            Ok(_) => lines.push(format!(
                "canvas preview {} \"{}\" tags {} xrefs {}",
                status.word(),
                p.name,
                p.derived.tags.len(),
                p.derived.xrefs.len()
            )),
        },
        _ => lines.push("canvas preview none".to_owned()),
    }
    let overlay = model.tool_overlay();
    let labels: Vec<&str> = overlay.labels().collect();
    if labels.is_empty() {
        lines.push(format!("canvas overlay {}", overlay.len()));
    } else {
        for label in labels {
            lines.push(format!("canvas overlay {} label \"{label}\"", overlay.len()));
        }
    }
    if let Some(lp) = model.link_preview() {
        lines.push(format!("canvas link preview \"{}\"", lp.target.folio));
    }
    ghost_lines(model, lines);
}

/// The lines after the tool lines: the picker while open (one line, then one line per row; the
/// current row ends with `current`) and what the active tool floats or drags.
fn ghost_lines(model: &ShellModel, lines: &mut Vec<String>) {
    if let Some(p) = model.picker() {
        lines.push(format!(
            "canvas picker filter \"{}\" rows {}",
            p.filter,
            p.rows.len()
        ));
        for (i, row) in p.rows.iter().enumerate() {
            let mut line = format!("  {}", p.row_line(*row));
            if i == p.row {
                line.push_str(" current");
            }
            lines.push(line);
        }
    }
    // The Join chooser while open (one line, then one line per row with its kind word; the active row
    // ends with `current`).
    if let Some(c) = model.chooser() {
        lines.push(format!("canvas chooser \"{}\" rows {}", c.question, c.rows.len()));
        for (i, row) in c.rows.iter().enumerate() {
            let mut line = format!("  \"{}\"", row.name);
            if !row.kind.is_empty() {
                line.push_str(&format!(" \"{}\"", row.kind));
            }
            if i == c.row {
                line.push_str(" current");
            }
            lines.push(line);
        }
    }
    match model.tool_ghost() {
        None => {}
        Some(crate::tools::Ghost::Place {
            symbol,
            variant,
            rep_type,
            at_nm,
            target,
            letter,
            strip,
            tag,
            proposals,
            ..
        }) => {
            let mut line =
                format!("canvas ghost place symbol \"{symbol}\" variant \"{variant}\" rep \"{rep_type}\"");
            if let Some((x, y)) = at_nm {
                line.push_str(&format!(" at {} {} mm", mm3(x), mm3(y)));
            }
            // Another representation of an existing function reads `target existing`.
            let target = if target == "function" { "existing" } else { target };
            line.push_str(&format!(" target {target}"));
            if let Some(l) = letter {
                line.push_str(&format!(" letter \"{l}\""));
            }
            if let Some(st) = strip {
                line.push_str(&format!(" strip \"{st}\""));
            }
            if let Some(t) = tag {
                line.push_str(&format!(" tag \"{t}\""));
            }
            lines.push(line);
            // The autoconnect proposals while the ghost has any.
            if !proposals.is_empty() {
                lines.push(proposals_line(&proposals));
            }
        }
        Some(crate::tools::Ghost::Move {
            count,
            steps,
            readout,
            proposals,
            ..
        }) => {
            lines.push(format!(
                "canvas ghost move {count} steps {} {} readout \"{readout}\"",
                steps.0, steps.1
            ));
            // A move shows its proposals; it connects them unless connect on
            // move is off, the session's setting as the key turns it.
            if !proposals.is_empty() {
                let connects = if model.connect_on_move() { "all" } else { "none" };
                lines.push(format!("{} connect {connects}", proposals_line(&proposals)));
            }
        }
        // The paste ghost.
        Some(crate::tools::Ghost::Paste {
            records,
            at_nm,
            dropped,
            ..
        }) => {
            let mut line = format!("canvas ghost paste records {records}");
            if let Some((x, y)) = at_nm {
                line.push_str(&format!(" at {} {} mm", mm3(x), mm3(y)));
            }
            line.push_str(&format!(" dropped {dropped}"));
            lines.push(line);
        }
        Some(crate::tools::Ghost::Exchange { symbol, unmapped }) => {
            let list = if unmapped.is_empty() {
                "none".to_owned()
            } else {
                unmapped
                    .iter()
                    .map(|u| format!("\"{u}\""))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            lines.push(format!(
                "canvas ghost exchange symbol \"{symbol}\" unmapped {list}"
            ));
        }
        // The IP tool's ghost (an external connection point names its reference) and the black
        // box tool's rectangle.
        Some(crate::tools::Ghost::Ip {
            name,
            direction,
            star,
            at_nm,
            external,
            connects,
        }) => {
            let mut line = format!(
                "canvas ghost ip name \"{name}\" direction {direction} star {}",
                if star { "on" } else { "off" }
            );
            if let Some((x, y)) = at_nm {
                line.push_str(&format!(" at {} {} mm", mm3(x), mm3(y)));
            }
            if let Some(e) = external {
                line.push_str(&format!(" external \"{e}\""));
            }
            // The pin a click connects the point to.
            if let Some(c) = connects {
                line.push_str(&format!(" connects \"{c}\""));
            }
            lines.push(line);
        }
        Some(crate::tools::Ghost::Box { outline, cps }) => {
            lines.push(format!("canvas ghost box outline {outline} cps {cps}"));
        }
        // The Supply tool's marks: each pin a mark joins, by the mark's name.
        Some(crate::tools::Ghost::Supply { at_nm, joins }) => {
            let mut line = "canvas ghost supply".to_owned();
            if let Some((x, y)) = at_nm {
                line.push_str(&format!(" at {} {} mm", mm3(x), mm3(y)));
            }
            for (mark, pin) in joins {
                line.push_str(&format!(" joins \"{mark}\" \"{pin}\""));
            }
            lines.push(line);
        }
        // The text tools' free text and the Graphic tool's shape.
        Some(crate::tools::Ghost::Text { at_nm, text, bind }) => {
            let mut line = "canvas ghost item text".to_owned();
            if let Some((x, y)) = at_nm {
                line.push_str(&format!(" at {} {} mm", mm3(x), mm3(y)));
            }
            let shown = bind.map_or(text, |b| format!("{{{b}}}"));
            line.push_str(&format!(" text \"{shown}\""));
            lines.push(line);
        }
        Some(crate::tools::Ghost::Graphic {
            shape,
            points,
            anticlockwise,
        }) => {
            let mut line = format!("canvas ghost item graphic {shape} points {points}");
            if anticlockwise {
                line.push_str(" anticlockwise");
            }
            lines.push(line);
        }
        // The Wire marker tool's group and the Structure box tool's outline.
        Some(crate::tools::Ghost::Marker { connections, text }) => {
            let mut line = format!("canvas ghost marker connections {connections}");
            if let Some(text) = text {
                line.push_str(&format!(" text \"{text}\""));
            }
            lines.push(line);
        }
        Some(crate::tools::Ghost::StructureBox { outline }) => {
            lines.push(format!("canvas ghost box outline {outline}"));
        }
        // The Image tool's asset.
        Some(crate::tools::Ghost::Image { asset }) => {
            let mut line = "canvas ghost item image".to_owned();
            if let Some(asset) = asset {
                line.push_str(&format!(" \"{asset}\""));
            }
            lines.push(line);
        }
        // The dragged device on a panel page: `canvas ghost layout "F55" on "Rail 1" mode push at
        // 158 mm moved 4`, on the plate `on "plate" mode free at 120 300 mm`; a refused drop ends with `refused` and its
        // text.
        Some(crate::tools::Ghost::Layout {
            device,
            carrier,
            mode,
            at,
            moved,
            refused,
        }) => {
            let mm = |v: i128| crate::canvas::mm3(i64::try_from(v).unwrap_or(0));
            let at = match at.1 {
                Some(v) => format!("{} {}", mm(at.0), mm(v)),
                None => mm(at.0),
            };
            let mut line = format!(
                "canvas ghost layout \"{device}\" on \"{carrier}\" mode {mode} at {at} mm moved {moved}"
            );
            if let Some(text) = refused {
                line.push_str(&format!(" refused \"{text}\""));
            }
            lines.push(line);
        }
        // The draw tools' line in surface mm: `canvas ghost line rail from 40 740 to
        // 610 740 mm`; before the first click only `at 40 740 mm`.
        Some(crate::tools::Ghost::Line { kind, from, to }) => {
            let mm = |v: i128| crate::canvas::mm3(i64::try_from(v).unwrap_or(0));
            let line = match to {
                Some(to) => format!(
                    "canvas ghost line {kind} from {} {} to {} {} mm",
                    mm(from.0),
                    mm(from.1),
                    mm(to.0),
                    mm(to.1)
                ),
                None => format!("canvas ghost line {kind} at {} {} mm", mm(from.0), mm(from.1)),
            };
            lines.push(line);
        }
    }
    wiring_lines(model, lines);
}

/// `canvas proposals <n> "<cp>" -> "<target>" …` (a split: `"<cp>" "<cp>" -> segment`).
fn proposals_line(proposals: &[(String, Option<String>)]) -> String {
    let mut line = format!("canvas proposals {}", proposals.len());
    for (cp, target) in proposals {
        match target {
            Some(t) => line.push_str(&format!(" {cp} -> \"{t}\"")),
            None => line.push_str(&format!(" {cp} -> segment")),
        }
    }
    line
}

/// The lines of the wiring: the route the Wire tool draws, the junction sequence editor while open (one
/// line, then one line per physical wire) and the crossings setting when it draws hops.
fn wiring_lines(model: &ShellModel, lines: &mut Vec<String>) {
    if let Some(r) = model.tool().route_info() {
        let mut line = format!(
            "canvas route from \"{}\" bends {} points {}",
            r.from, r.bends, r.points
        );
        if let Some(end) = &r.end {
            line.push_str(&format!(" end \"{end}\""));
        }
        lines.push(line);
    }
    if let Some(e) = model.junction_editor() {
        let sequence: Vec<String> = e.sequence_labels().iter().map(|l| format!("\"{l}\"")).collect();
        lines.push(format!(
            "canvas junction \"{}\" style {} wiring {} sequence {}",
            e.cell,
            e.style,
            e.wiring,
            sequence.join(" ")
        ));
        for w in &e.wires {
            lines.push(format!(
                "  wire \"{}\" from \"{}\" end \"{}\"",
                w.label, w.from, w.to
            ));
        }
    }
    if let Some(word) = model.crossings_word() {
        lines.push(format!("canvas crossings {word}"));
    }
}

fn on_off(b: bool) -> &'static str {
    if b { "on" } else { "off" }
}

/// The part dialog's lines.
fn part_choose_lines(c: &crate::shell::parts::part_dialog::PartChooser, lines: &mut Vec<String>) {
    let q = &c.query;
    lines.push(format!(
        "  query \"{}\" kind {} category {} fits {} view {} inactive {}",
        user(&q.text),
        c.kind_word(),
        c.category_word(),
        on_off(q.fits_only),
        q.view.word(),
        on_off(q.include_inactive)
    ));
    let shown = c.shown().min(crate::shell::parts::part_dialog::PART_ROWS);
    lines.push(format!("  results showing {} to {shown}", usize::from(shown > 0)));
    for (i, o) in c.offers.iter().take(shown).enumerate() {
        let source = if o.held {
            "project".to_owned()
        } else {
            format!(
                "library \"{}\"",
                user(&o.library.as_ref().map_or_else(String::new, |l| l.1.clone()))
            )
        };
        let mut line = format!(
            "  result {} \"{}\" \"{}\" \"{}\" {source} compatible {}",
            i + 1,
            user(&o.part_number),
            user(&o.manufacturer),
            user(&o.description),
            o.fit.word()
        );
        if o.favourite {
            line.push_str(" favourite");
        }
        if let Some(Some(why)) = c.misfits.get(i) {
            line.push_str(&format!(" greyed \"{}\"", user(why)));
        }
        if c.is_in_use(o) {
            line.push_str(" in-use");
        }
        if c.cursor == Some(i) {
            line.push_str(" cursor");
        }
        lines.push(line);
    }
    // The parts that cannot stand there, counted while the list leaves them out.
    if c.shown() < c.offers.len() {
        lines.push(format!("  cannot {}", c.offers.len() - c.shown()));
    }
}

/// The lines of an import's set in Parts: the file and its counts; while it shows, a table's mapping (each column, its
/// first value and the field it goes to, the map's refusal), each row with its chip and the sentence of What was read,
/// and the shown row's fields.
fn set_lines(shown: &crate::shell::parts::parts_place::ImportSet, middle: bool, lines: &mut Vec<String>) {
    let (new, changed, same, refused) = shown.set.as_ref().map_or((0, 0, 0, 0), |s| s.counts());
    lines.push(format!(
        "  set \"{}\" new {new} changed {changed} same {same} refused {refused}",
        user(&shown.file)
    ));
    if !middle {
        return;
    }
    if let Some(map) = &shown.map {
        lines.push(format!(
            "  map source \"{}\"{}",
            user(&map.source),
            if map.saved { " saved" } else { "" }
        ));
        for c in &map.columns {
            lines.push(format!(
                "    column \"{}\" \"{}\" {}",
                user(&c.header),
                user(&c.sample),
                c.member.as_deref().unwrap_or("-")
            ));
        }
        if let Some(e) = map.error_text() {
            lines.push(format!("    refused \"{}\"", user(&e)));
        }
    }
    for (i, r) in shown.set.iter().flat_map(|s| &s.rows).enumerate() {
        lines.push(format!(
            "  set-row \"{}\" \"{}\" {}{}{}",
            user(&r.number),
            user(&r.maker),
            user(crate::shell::parts::row_chip(&r.status)),
            if r.lacks() { " lacks" } else { "" },
            if shown.row == Some(i) { " shown" } else { "" }
        ));
        if let Some(s) = crate::shell::parts::row_sentence(r) {
            lines.push(format!("    \"{}\"", user(&s)));
        }
    }
    for (path, text) in &shown.texts {
        lines.push(format!("  as-it-will-be {path} \"{}\"", user(text)));
    }
}

/// The lines of Parts: its list's query and rows, then the open part's where it lives, its fields, its tables and
/// forms.
fn parts_lines(place: &crate::shell::parts::parts_place::PartsPlace, lines: &mut Vec<String>) {
    lines.push(format!(
        "parts \"{}\" scope {}",
        user(&place.query),
        place.scope.word()
    ));
    if let Some(strip) = place.strip() {
        lines.push(format!("  strip \"{}\"", user(&strip)));
    }
    for row in &place.found {
        lines.push(format!(
            "  row \"{}\" \"{}\" {}{}",
            user(&row.offer.part_number),
            user(&row.offer.manufacturer),
            user(&crate::shell::parts::parts_place::lives_words(
                &row.lives,
                row.mine_too
            )),
            if row.lacks_something() { " lacks" } else { "" }
        ));
    }
    if let Some(shown) = place.set.as_deref() {
        set_lines(shown, place.set_shown(), lines);
    }
    // Several parts selected: each by its number, the fields they share with the value or `mixed`.
    if let Some(many) = place.many.as_deref() {
        let numbers: Vec<String> = many
            .numbers()
            .into_iter()
            .map(|(n, _)| format!("\"{}\"", user(&n)))
            .collect();
        lines.push(format!(
            "  many {}{}",
            numbers.join(" "),
            if many.changed { " changed" } else { "" }
        ));
        for (field, text) in &many.fields {
            match text {
                Some(t) => lines.push(format!("    field {field} \"{}\"", user(t))),
                None => lines.push(format!("    field {field} mixed")),
            }
        }
        if let Some(e) = &many.error {
            lines.push(format!("    error \"{}\"", user(e)));
        }
    }
    let Some(open) = &place.sheet else {
        // New part…'s question: each card by its start's name and title, or the part to start from.
        match place.asking {
            Some(crate::shell::parts::parts_place::Asking::WhatIsIt) => {
                for s in ew_api::parts::STARTS {
                    if let Some(card) = s.card {
                        lines.push(format!(
                            "  start {} \"{}\"",
                            s.name,
                            strings::text(strings::Key::run_time(card.word))
                        ));
                    }
                }
            }
            Some(crate::shell::parts::parts_place::Asking::LikeWhich) => {
                lines.push(format!("  asks \"{}\"", strings::text(key!("parts-like-which"))));
            }
            None => {}
        }
        return;
    };
    lines.push(format!(
        "  open \"{}\" {}{}",
        user(&open.title()),
        user(&crate::shell::parts::parts_place::lives_words(
            &open.lives,
            open.mine_too
        )),
        if open.changed { " changed" } else { "" }
    ));
    for lack in &open.lacks {
        lines.push(format!("  lacks \"{}\"", user(&strings::render(&lack.text()))));
    }
    if let Some(m) = &open.missing {
        lines.push(format!("  missing \"{}\"", user(m)));
    }
    let d = &open.sheet;
    for f in ew_api::identity_fields() {
        lines.push(format!(
            "  field \"{}\" \"{}\"",
            crate::shell::parts::part_dialog::field_label(f),
            user(d.text(f))
        ));
    }
    // The groups the sheet lists, then the declared rows and tables of the listed groups.
    let words: Vec<&str> = d.sections().iter().map(|s| s.name()).collect();
    lines.push(format!("  groups {}", words.join(" ")));
    let listed = d.sections();
    for row in d.rows.iter().filter(|r| listed.contains(&r.group)) {
        lines.push(format!(
            "  field \"{}\" \"{}\"",
            crate::shell::parts::part_dialog::field_label(row.path),
            user(&row.text)
        ));
    }
    for table in d.tables.iter().filter(|t| listed.contains(&t.group)) {
        for (i, cells) in table.rows.iter().enumerate() {
            let cells: Vec<String> = table
                .columns
                .iter()
                .zip(cells)
                .map(|((m, _), text)| format!("{m} \"{}\"", user(text)))
                .collect();
            let key = table
                .keys
                .get(i)
                .map(|k| format!(" \"{}\"", user(k)))
                .unwrap_or_default();
            lines.push(format!("  {} {}{key} {}", table.path, i + 1, cells.join(" ")));
        }
    }
    for (k, v) in &d.tech {
        lines.push(format!("  tech \"{}\" \"{}\"", user(k), user(v)));
    }
    for (i, r) in d.bus.iter().enumerate() {
        let cells: Vec<String> = ew_api::bus_members()
            .map(|m| format!("{m} \"{}\"", user(r.text(m))))
            .collect();
        lines.push(format!("  bus {} {}", i + 1, cells.join(" ")));
    }
    if !d.plc.role.trim().is_empty() {
        let cells: Vec<String> = ew_api::PLC_MEMBERS
            .iter()
            .map(|m| format!("{m} \"{}\"", user(d.plc.text(m))))
            .collect();
        lines.push(format!("  plc {}", cells.join(" ")));
    }
    if d.text("kind") == "cable" {
        let cells: Vec<String> = ew_api::CABLE_MEMBERS
            .iter()
            .map(|m| format!("{m} \"{}\"", user(d.text(&format!("cable.{m}")))))
            .collect();
        lines.push(format!("  cable {}", cells.join(" ")));
        for r in &d.cable.table {
            lines.push(format!("  core \"{}\" \"{}\"", user(&r.core), user(&r.colour)));
        }
        if let Some(reads) = d.cable.preview() {
            lines.push(format!("  reads \"{}\"", user(&reads)));
        }
    }
    let none = || strings::text(key!("part-none")).to_owned();
    let functions = if d.functions.is_empty() {
        none()
    } else {
        d.functions.join(", ")
    };
    let cps = if d.pins.is_empty() {
        none()
    } else {
        d.pins
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    lines.push(format!(
        "  read-only \"{}\" \"{}\"",
        strings::text(key!("part-field-functions")),
        user(&functions)
    ));
    lines.push(format!(
        "  read-only \"{}\" \"{}\"",
        strings::text(key!("part-field-cps")),
        user(&cps)
    ));
    for (word, value) in d.also_stored() {
        lines.push(format!(
            "  read-only \"{}\" \"{}\"",
            strings::text(Key::run_time(word)),
            user(&value)
        ));
    }
    let source = match &d.library {
        Some(name) => format!("library \"{}\"", user(name)),
        None => "project".to_owned(),
    };
    lines.push(format!(
        "  source {source} version \"{}\" fork {}",
        user(&d.version),
        on_off(d.fork)
    ));
    for m in &d.messages {
        let label = crate::shell::parts::part_dialog::field_label(&m.field);
        lines.push(format!(
            "  invalid \"{}\" \"{}\"",
            user(&label),
            user(&crate::strings::render(&m.text))
        ));
    }
    if let Some(err) = &open.error {
        lines.push(format!("  error: {err}"));
    }
}

/// The text of the visible user interface of `model`, lines separated by `\n`, without a final newline, with record IDs
/// as UUIDs: [`ShellModel::describe`] and the transcript print them as aliases `@n`.
pub fn describe(model: &ShellModel) -> String {
    let mut lines: Vec<String> = vec![format!("title: {}", model.title())];
    for menu in actions::menu_model(model) {
        lines.push(strings::format(key!("describe-menu"), &[&menu.label]));
        for entry in &menu.entries {
            menu_entry_lines(entry, 1, &mut lines);
        }
    }
    // The command bar under the app menu.
    command_bar_lines(model, &mut lines);
    if let Some(banner) = model.banner() {
        lines.push(format!("banner: {banner}"));
    }
    if model.first_run().is_some() {
        first_run(model, &mut lines);
    } else if model.wizard().is_some() {
        wizard(model, &mut lines);
    } else if let Some(place) = model.parts_place().filter(|_| model.symbol_editor().is_none()) {
        parts_lines(place, &mut lines);
        // Where the open part stands in the project's workshop stock.
        match model.open_stock_place() {
            Some(crate::shell::parts::stock::StockPlace::In { place, of }) => {
                lines.push(format!("  stock {place} of {of}"))
            }
            Some(crate::shell::parts::stock::StockPlace::Out { .. }) => lines.push("  stock out".to_owned()),
            None => {}
        }
        // The card of what Save changes stands beside the sheet.
        card_and_toast_lines(model, &mut lines);
    } else if let Some(editor) = model.symbol_editor() {
        // The drawing in Parts: its strip, its name and what keeps it from being saved.
        lines.push(format!("drawing \"{}\"", editor.strip().unwrap_or_default()));
        lines.push(format!(
            "  field \"{}\": \"{}\"",
            strings::text(key!("symbol-name")),
            crate::shell::parts::symbol_editor::display_name(&editor.draft)
        ));
        for issue in editor.draft.validate() {
            lines.push(format!(
                "  error \"{}\"",
                strings::format(Key::run_time(issue.code), &[&issue.detail])
            ));
        }
    } else if model.has_project() {
        project_view(model, &mut lines);
    } else {
        start_page(model, &mut lines);
        // A toast can outlive its project (an export's end, a recovery's failure).
        toast_lines(model, &mut lines);
    }
    // The status bar's fields in their order.
    let fields: Vec<String> = crate::status::bar(model, false)
        .into_iter()
        .map(|f| f.text)
        .collect();
    lines.push(format!("status bar: {}", fields.join(" | ")));
    // The notifications log is a popup.
    notification_lines(model, &mut lines);
    if let Some(palette) = model.palette() {
        lines.push(format!(
            "palette \"{}\": query \"{}\"",
            strings::text(key!("palette-title")),
            palette.query
        ));
        // An open parameter form replaces the list: its action, then one field line per row.
        if let Some(form) = &palette.form {
            let label = actions::find(form.action)
                .map(|m| m.label())
                .unwrap_or(form.action);
            lines.push(format!("  action {} \"{label}\"", form.action));
            for f in &form.fields {
                lines.push(format!("  field \"{}\": \"{}\"", f.label(), f.value));
            }
            if let Some(e) = &form.error {
                lines.push(format!("  error: {e}"));
            }
        }
        let entries = if palette.form.is_some() {
            Vec::new()
        } else {
            model.palette_entries()
        };
        if entries.is_empty() && palette.form.is_none() {
            lines.push(format!("  label \"{}\"", strings::text(key!("palette-no-match"))));
        }
        for (i, entry) in entries.iter().enumerate() {
            let mark = if i == palette.selected { ">" } else { " " };
            // The prefixes' entries reuse the structural words; their ID is inside the quoted label
            // (a folio, a rule ID, a record's alias), so only actions and commands print it bare.
            let (kind, id) = match &entry.run {
                PaletteRun::Action(_) => ("action", Some(&entry.id)),
                PaletteRun::Page(_) => ("page", None),
                PaletteRun::Cell(_) => ("cell", None),
                PaletteRun::Object { .. } => ("item", None),
                PaletteRun::Rule(_) => ("rule", None),
                PaletteRun::Panel(_) => ("panel", None),
                PaletteRun::Setting { .. } => ("setting", None),
            };
            let mut line = match id {
                Some(id) => format!("{mark} {kind} {id} \"{}\"", entry.label),
                None => format!("{mark} {kind} \"{}\"", entry.label),
            };
            if !entry.shortcut.is_empty() {
                line.push_str(&format!(" [{}]", entry.shortcut));
            }
            match (&entry.enabled, &entry.reason) {
                (true, _) => line.push_str(" enabled"),
                (false, Some(reason)) => line.push_str(&format!(" disabled: {reason}")),
                (false, None) => line.push_str(" disabled"),
            }
            lines.push(line);
        }
    }
    dialog(model, &mut lines);
    // The start-up offer.
    startup_lines(model, &mut lines);
    if let Some(target) = model.last_help() {
        lines.push(format!("help: {target}"));
    }
    lines.join("\n")
}

impl ShellModel {
    /// The visible user interface as text, one line per element in paint order (`ui.describe`), every record ID
    /// printed as its alias `@n`.
    pub fn describe(&self) -> String {
        let text = describe(self);
        self.alias_text(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pin whose designation the device shares is named by its position in words
    /// in a sentence, never by the label's `#n`; an unshared pin, a terminal's clamp and an interruption point keep
    /// their label.
    #[test]
    fn a_shared_pin_is_named_by_its_position_in_a_sentence() {
        assert_eq!(pin_in_sentence("-1A4:-#2"), "-1A4 pin - (2nd)");
        assert_eq!(pin_in_sentence("-1A4:+#1"), "-1A4 pin + (1st)");
        assert_eq!(pin_in_sentence("-101F1:2#3"), "-101F1 pin 2 (3rd)");
        assert_eq!(pin_in_sentence("-101K1:13#11"), "-101K1 pin 13 (11th)");
        assert_eq!(pin_in_sentence("-101K1:13#21"), "-101K1 pin 13 (21st)");
        assert_eq!(pin_in_sentence("-1A4:L+"), "-1A4:L+");
        assert_eq!(pin_in_sentence("-X1:1/a#2"), "-X1:1/a#2");
        assert_eq!(pin_in_sentence("0VDC"), "0VDC");
        assert!(!pin_in_sentence("-1A4:-#2").contains('#'));
    }

    /// A sentence names a terminal by strip and number in words; a tag without a number stays as it is.
    #[test]
    fn a_terminal_in_a_sentence_reads_strip_terminal_number() {
        assert_eq!(terminal_in_sentence("-X1011:3"), "-X1011 terminal 3");
        assert_eq!(terminal_in_sentence("=A1-X2:PE"), "=A1-X2 terminal PE");
        assert_eq!(terminal_in_sentence("-X1011"), "-X1011");
        assert_eq!(terminal_in_sentence("-X1011:"), "-X1011:");
    }

    // A list prints at most 20 lines, then `more <word> <n>`.
    #[test]
    fn a_preview_list_prints_twenty_lines_then_more() {
        let items: Vec<u32> = (1..=23).collect();
        let mut lines = Vec::new();
        listed(&mut lines, &items, "tag", |n| format!("  tag \"{n}\" \"x\""));
        assert_eq!(lines.len(), 21);
        assert_eq!(lines[19], "  tag \"20\" \"x\"");
        assert_eq!(lines[20], "  more tag 3");
        let mut exact = Vec::new();
        listed(&mut exact, &items[..20], "tag", |n| n.to_string());
        assert_eq!(exact.len(), 20, "no `more` line at exactly 20");
    }
}
