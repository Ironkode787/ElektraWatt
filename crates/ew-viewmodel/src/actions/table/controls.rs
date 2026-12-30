// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The action table, section `controls`. The controls of screens and dialogs: first run, the wizard, the property grid, previews, jobs, the find pane, the part dialog, the keymap editor, the symbol editor.
//!
//! The sections follow one another in the order of `super::SECTIONS`, and that order is the registry's: it sets the
//! order of menu items, palette rows and the shortcut list. Move an entry only where its menu neighbours are.

use super::super::enabled::*;
use super::super::*;
use crate::shell::pages;
use crate::shell::parts;
use crate::shell::properties;
use crate::shell::start;

pub(in crate::actions) const ACTIONS: &[ActionMeta] = &[
    with_params(
        "field:text, value:json",
        hidden(act(
            "first_run.set",
            View,
            Menu::Help,
            &[],
            first_run_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_first_run_set(p),
        )),
    ),
    hidden(act(
        "first_run.next",
        View,
        Menu::Help,
        &[],
        first_run_open,
        None,
        |s, _| s.lens_mut::<start::State>().act_first_run_step(1),
    )),
    hidden(act(
        "first_run.back",
        View,
        Menu::Help,
        &[],
        first_run_open,
        None,
        |s, _| s.lens_mut::<start::State>().act_first_run_step(-1),
    )),
    hidden(act(
        "first_run.finish",
        Command,
        Menu::Help,
        &[],
        first_run_open,
        None,
        |s, _| s.lens_mut::<start::State>().act_first_run_finish(),
    )),
    with_params(
        "field:text, value:text",
        hidden(act(
            "wizard.set",
            View,
            Menu::Project,
            &[],
            wizard_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_wizard_set(p),
        )),
    ),
    with_params(
        "row:uint, colour:text",
        hidden(act(
            "wizard.set_colour_row",
            View,
            Menu::Project,
            &[],
            wizard_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_wizard_set_colour_row(p),
        )),
    ),
    with_params(
        "preset:text",
        hidden(act(
            "wizard.reset_colours",
            View,
            Menu::Project,
            &[],
            wizard_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_wizard_reset_colours(p),
        )),
    ),
    hidden(act(
        "wizard.next",
        View,
        Menu::Project,
        &[],
        wizard_open,
        None,
        |s, _| s.lens_mut::<start::State>().act_wizard_step(1),
    )),
    hidden(act(
        "wizard.back",
        View,
        Menu::Project,
        &[],
        wizard_open,
        None,
        |s, _| s.lens_mut::<start::State>().act_wizard_step(-1),
    )),
    with_params(
        "step:uint",
        hidden(act(
            "wizard.goto",
            View,
            Menu::Project,
            &[],
            wizard_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_wizard_goto(p),
        )),
    ),
    hidden(act(
        "wizard.reset",
        View,
        Menu::Project,
        &[],
        wizard_open,
        None,
        |s, _| s.lens_mut::<start::State>().act_wizard_reset(),
    )),
    with_params(
        "answer?:enum(keep|discard|stay)",
        hidden(act(
            "wizard.cancel",
            View,
            Menu::Project,
            &[],
            wizard_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_wizard_cancel(p),
        )),
    ),
    with_params(
        "folder?:path",
        hidden(act(
            "wizard.folder",
            View,
            Menu::Project,
            &[],
            wizard_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_wizard_folder(p),
        )),
    ),
    with_params(
        "path?:path",
        hidden(act(
            "wizard.logo",
            View,
            Menu::Project,
            &[],
            wizard_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_wizard_logo(p),
        )),
    ),
    with_params(
        "dir?:path",
        hidden(act(
            "wizard.finish",
            Command,
            Menu::Project,
            &[],
            wizard_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_wizard_finish(p),
        )),
    ),
    // The New project dialog's fields, its Browse… and its Another project….
    with_params(
        "name?:text, folder?:path, reference?:text, drawing_id?:text, customer?:text, end_user?:text, start?:uint, \
         pages?:bool, wire_numbers?:bool",
        hidden(act(
            "new_project.set",
            View,
            Menu::File,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_new_project_set(p),
        )),
    ),
    with_params(
        "folder?:path",
        hidden(act(
            "new_project.browse",
            View,
            Menu::File,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_new_project_browse(p),
        )),
    ),
    with_params(
        "dir?:path",
        hidden(act(
            "new_project.other",
            View,
            Menu::File,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_new_project_other(p),
        )),
    ),
    // The Templates dialog's choice of what new projects start from and the actions of its rows.
    with_params(
        "index:uint, on?:bool",
        hidden(act(
            "templates.use",
            Command,
            Menu::Project,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_templates_use(p),
        )),
    ),
    with_params(
        "index:uint, discard?:bool",
        hidden(leaves_project(act(
            "templates.edit",
            Command,
            Menu::Project,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_templates_edit(p),
        ))),
    ),
    with_params(
        "index:uint, name?:text, cancel?:bool",
        hidden(act(
            "templates.rename",
            Command,
            Menu::Project,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_templates_rename(p),
        )),
    ),
    with_params(
        "index:uint",
        hidden(act(
            "templates.remove",
            Command,
            Menu::Project,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_templates_remove(p),
        )),
    ),
    with_params(
        "dir?:path",
        hidden(act(
            "templates.add",
            Command,
            Menu::Project,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_templates_add(p),
        )),
    ),
    with_params(
        "index:uint",
        hidden(act(
            "templates.show",
            View,
            Menu::Project,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_templates_show(p),
        )),
    ),
    // The start page's recent projects: a row's Show in folder and Remove from the list, and the Not found line's
    // Remove from the list.
    with_params(
        "index:uint",
        hidden(act(
            "file.recent_remove",
            Command,
            Menu::File,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_recent_remove(p),
        )),
    ),
    with_params(
        "index:uint",
        hidden(act(
            "file.recent_show",
            View,
            Menu::File,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_recent_show(p),
        )),
    ),
    hidden(act(
        "file.recent_forget",
        Command,
        Menu::File,
        &[],
        has_missing_recent,
        None,
        |s, _| s.lens_mut::<start::State>().act_recent_forget(),
    )),
    // The Text styles page's controls: a style's height, typeface and bold, Reset, Standard sizes.
    with_params(
        "style:text, height?:text, face?:enum(standard|narrow|mono|technical_drawing), bold?:bool",
        hidden(act(
            "text_styles.set",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<pages::State>().act_text_styles_set(p),
        )),
    ),
    with_params(
        "style?:text",
        hidden(act(
            "text_styles.reset",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<pages::State>().act_text_styles_reset(p),
        )),
    ),
    hidden(act(
        "text_styles.standard",
        Command,
        Menu::Project,
        &[],
        writable,
        None,
        |s, _| s.lens_mut::<pages::State>().act_text_styles_standard(),
    )),
    // The Standard typeface's font file (doc 09 §4.8).
    with_params(
        "path?:path",
        hidden(act(
            "text_styles.typeface",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<pages::State>().act_text_styles_typeface(p),
        )),
    ),
    hidden(act(
        "text_styles.typeface_clear",
        Command,
        Menu::Project,
        &[],
        writable,
        None,
        |s, _| s.lens_mut::<pages::State>().act_text_styles_typeface_clear(),
    )),
    // The property grid's own controls: the window and the headless mode dispatch them.
    keeps_banner(with_params(
        "ids?:list(ref), refs?:list(ref)",
        hidden(with_aliases(
            &[("ids", ParamForm::List), ("refs", ParamForm::RefList)],
            act("select.set", View, Menu::Edit, &[], project_open, None, |s, p| {
                s.lens_mut::<properties::State>().act_select_set(p)
            }),
        )),
    )),
    keeps_banner(with_params(
        "step?:int, to?:enum(first|last)",
        hidden(in_properties(act(
            "props.row",
            View,
            Menu::Edit,
            &[],
            grid_shown,
            None,
            |s, p| s.lens_mut::<properties::State>().act_props_row(p),
        ))),
    )),
    // Doc 16a §6.8: the filter field of the header, which searches every topic, a closed one too.
    keeps_banner(with_params(
        "text:text",
        hidden(in_properties(act(
            "props.filter",
            View,
            Menu::Edit,
            &[],
            grid_shown,
            None,
            |s, p| s.lens_mut::<properties::State>().act_props_filter(p),
        ))),
    )),
    keeps_banner(with_params(
        "category:text, kind?:text, expanded?:bool",
        hidden(in_properties(act(
            "props.category",
            View,
            Menu::Edit,
            &[],
            grid_shown,
            None,
            |s, p| s.lens_mut::<properties::State>().act_props_category(p),
        ))),
    )),
    keeps_banner(with_params(
        "row?:text, record?:text",
        hidden(in_properties(act(
            "props.edit",
            View,
            Menu::Edit,
            // Enter is the canvas's `canvas.activate`: the grid's own Enter is the pane's key.
            &["F2"],
            grid_shown,
            None,
            |s, p| s.lens_mut::<properties::State>().act_props_edit(p),
        ))),
    )),
    keeps_banner(with_params(
        "text:text",
        hidden(in_properties(with_aliases(
            &[("text", ParamForm::IdRef)],
            keeps_typed(act(
                "props.input",
                View,
                Menu::Edit,
                &[],
                grid_shown,
                None,
                |s, p| s.lens_mut::<properties::State>().act_props_input(p),
            )),
        ))),
    )),
    keeps_banner(with_params(
        "row?:text, text?:text, step?:int, confirm?:bool",
        hidden(in_properties(act(
            "props.commit",
            Command,
            Menu::Edit,
            &[],
            grid_writable,
            None,
            |s, p| s.lens_mut::<properties::State>().act_props_commit(p),
        ))),
    )),
    with_params(
        "row?:text",
        keeps_banner(hidden(in_properties(keeps_typed(act(
            "props.cancel",
            View,
            Menu::Edit,
            &[],
            grid_shown,
            None,
            |s, p| s.lens_mut::<properties::State>().act_props_cancel(p),
        ))))),
    ),
    keeps_banner(with_params(
        "row?:text, value?:text, choice?:uint",
        hidden(with_icon(
            "adjustments",
            with_aliases(
                &[("value", ParamForm::IdRef)],
                act(
                    "props.set",
                    Command,
                    Menu::Edit,
                    &[],
                    grid_writable,
                    None,
                    |s, p| s.lens_mut::<properties::State>().act_props_set(p),
                ),
            ),
        )),
    )),
    keeps_banner(hidden(act(
        "props.accept_tag_proposal",
        Command,
        Menu::Edit,
        &[],
        grid_writable,
        None,
        |s, _| s.lens_mut::<properties::State>().act_props_accept_tag_proposal(),
    ))),
    keeps_banner(with_params(
        "index?:uint, step?:int",
        hidden(in_properties(keeps_typed(act(
            "props.choose",
            Command,
            Menu::Edit,
            &[],
            grid_shown,
            None,
            |s, p| s.lens_mut::<properties::State>().act_props_choose(p),
        )))),
    )),
    keeps_banner(with_params(
        "step?:int",
        hidden(in_properties(act(
            "props.row_menu",
            View,
            Menu::Edit,
            &["Shift+F10"],
            grid_shown,
            None,
            |s, p| s.lens_mut::<properties::State>().act_props_row_menu(p),
        ))),
    )),
    // F (or a click) on a link row of the grid follows it, as F follows a link on the canvas.
    keeps_banner(with_params(
        "row?:text, page?:text",
        hidden(in_properties(act(
            "props.follow",
            View,
            Menu::Edit,
            &["F"],
            grid_shown,
            None,
            |s, p| s.act_props_follow(p),
        ))),
    )),
    keeps_banner(with_params(
        "row?:text, action:enum(edit|clear|override|reset|freeze|unfreeze)",
        hidden(in_properties(act(
            "props.action",
            Command,
            Menu::Edit,
            &[],
            grid_shown,
            None,
            |s, p| s.lens_mut::<properties::State>().act_props_action(p),
        ))),
    )),
    keeps_banner(with_params(
        "row?:text, op:enum(add|remove|up|down)",
        hidden(in_properties(act(
            "props.list",
            Command,
            Menu::Edit,
            &[],
            grid_writable,
            None,
            |s, p| s.lens_mut::<properties::State>().act_props_list(p),
        ))),
    )),
    keeps_banner(with_params(
        "row?:text, lang?:text, text?:text",
        hidden(in_properties(act(
            "props.mltext",
            Command,
            Menu::Edit,
            &["Shift+Enter"],
            grid_shown,
            None,
            |s, p| s.lens_mut::<properties::State>().act_props_mltext(p),
        ))),
    )),
    // A connection point marked not used, or used again, from its Properties row and from the right-click menu
    // over it on the page.
    with_params(
        "function:text, idx:uint, on?:bool",
        hidden(with_icon(
            "circle-x",
            act("cp.unused", Command, Menu::Edit, &[], writable, None, |s, p| {
                s.lens_mut::<properties::State>().act_cp_unused(p)
            }),
        )),
    ),
    with_params(
        "function:text, idx:uint, designation?:text",
        hidden(with_icon(
            "pencil",
            act("cp.rename", Command, Menu::Edit, &[], writable, None, |s, p| {
                s.lens_mut::<properties::State>().act_cp_rename(p)
            }),
        )),
    ),
    keeps_banner(hidden(act(
        "preview.apply",
        Command,
        Menu::Edit,
        &["Ctrl+Enter"],
        card_writable,
        None,
        |s, _| s.lens_mut::<properties::State>().act_preview_apply(),
    ))),
    keeps_banner(hidden(act(
        "preview.cancel",
        View,
        Menu::Edit,
        &[],
        card_shown,
        None,
        |s, _| s.lens_mut::<properties::State>().act_preview_cancel(),
    ))),
    with_params(
        "profile?:text, csa_control?:text, csa_mains?:text",
        hidden(act(
            "project.size_profile",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<properties::State>().act_project_size_profile(p),
        )),
    ),
    with_params(
        "profile?:text",
        hidden(act(
            "project.colour_profile",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<properties::State>().act_project_colour_profile(p),
        )),
    ),
    with_params(
        "device_format?:text, strip_format?:text",
        hidden(act(
            "project.numbering",
            Command,
            Menu::Project,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<properties::State>().act_project_numbering(p),
        )),
    ),
    // The table import card's switch "Use the file values".
    keeps_banner(with_params(
        "on?:bool",
        hidden(act(
            "preview.take_file",
            View,
            Menu::Edit,
            &[],
            card_shown,
            None,
            |s, p| s.act_preview_take_file(p),
        )),
    )),
    // The Preview tab and the history panel's own moves.
    keeps_banner(with_params(
        "on?:bool",
        hidden(act(
            "preview.show",
            View,
            Menu::View,
            &[],
            project_open,
            None,
            |s, p| s.act_preview_show(p),
        )),
    )),
    keeps_banner(with_params(
        "step?:int, to?:enum(first|last)",
        hidden(act(
            "history.row",
            View,
            Menu::Edit,
            &[],
            history_open,
            None,
            |s, p| s.act_history_row(p),
        )),
    )),
    with_params(
        "entry?:uint",
        hidden(act(
            "history.undo_to",
            Command,
            Menu::Edit,
            &[],
            history_writable,
            None,
            |s, p| s.act_history_undo_to(p),
        )),
    ),
    keeps_banner(with_params(
        "entry?:uint",
        hidden(act(
            "history.changes",
            View,
            Menu::Edit,
            &[],
            history_open,
            None,
            |s, p| s.act_history_changes(p),
        )),
    )),
    keeps_banner(hidden(keeps_typed(act(
        "toast.dismiss",
        View,
        Menu::Edit,
        &[],
        project_open,
        None,
        |s, _| s.act_toast_dismiss(),
    )))),
    // The jobs' and the notifications' own controls, and the recovery dialog's answers.
    keeps_banner(with_params(
        "job?:uint",
        counting(
            &[("job", Counted::Job)],
            hidden(act(
                "jobs.cancel",
                Command,
                Menu::View,
                &[],
                always,
                None,
                |s, p| s.act_jobs_cancel(p),
            )),
        ),
    )),
    keeps_banner(with_params(
        "job?:uint",
        counting(
            &[("job", Counted::Job)],
            headless(hidden(act(
                "jobs.wait",
                View,
                Menu::View,
                &[],
                always,
                None,
                |s, p| s.act_jobs_wait(p),
            ))),
        ),
    )),
    keeps_banner(with_params(
        "job?:uint",
        counting(
            &[("job", Counted::Job)],
            hidden(act(
                "jobs.open_result",
                View,
                Menu::View,
                &[],
                always,
                None,
                |s, p| s.act_jobs_open_result(p),
            )),
        ),
    )),
    // A toast's action, which goes while the symbol editor shows too.
    keeps_banner(with_params(
        "entry?:uint, action:text",
        counting(
            &[("entry", Counted::Notification)],
            in_symbol_editor(hidden(act(
                "notifications.run",
                Command,
                Menu::View,
                &[],
                always,
                None,
                |s, p| s.act_notifications_run(p),
            ))),
        ),
    )),
    answers_recovery(with_params(
        "discard?:bool",
        hidden(leaves_project(act(
            "journal.recover",
            Command,
            Menu::File,
            &[],
            recovery_open,
            None,
            |s, p| s.act_journal_recover(p),
        ))),
    )),
    answers_recovery(keeps_banner(hidden(act(
        "journal.keep",
        View,
        Menu::File,
        &[],
        recovery_open,
        None,
        |s, _| s.act_journal_keep(),
    )))),
    // The start-up offer's answers.
    with_params(
        "project:uint",
        hidden(act(
            "startup.recover",
            Command,
            Menu::File,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_startup_recover(p),
        )),
    ),
    keeps_banner(hidden(act(
        "startup.open_log_folder",
        View,
        Menu::File,
        &[],
        always,
        None,
        |s, _| s.lens_mut::<start::State>().act_startup_open_log_folder(),
    ))),
    keeps_banner(hidden(act(
        "startup.delete_log",
        Command,
        Menu::File,
        &[],
        always,
        None,
        |s, _| s.lens_mut::<start::State>().act_startup_delete_log(),
    ))),
    keeps_banner(hidden(act(
        "startup.dismiss",
        View,
        Menu::File,
        &[],
        always,
        None,
        |s, _| s.lens_mut::<start::State>().act_startup_dismiss(),
    ))),
    // The find pane's own controls; the pane handles Enter, Up and Down itself.
    keeps_banner(hidden(in_find(act(
        "find.close",
        View,
        Menu::Edit,
        &[],
        find_shown,
        None,
        |s, _| s.act_find_close(),
    )))),
    keeps_banner(with_params(
        "text:text",
        hidden(in_find(act(
            "find.text",
            View,
            Menu::Edit,
            &[],
            find_shown,
            None,
            |s, p| s.act_find_text(p, false),
        ))),
    )),
    keeps_banner(with_params(
        "text:text",
        hidden(in_find(act(
            "find.replacement",
            View,
            Menu::Edit,
            &[],
            find_shown,
            None,
            |s, p| s.act_find_text(p, true),
        ))),
    )),
    keeps_banner(with_params(
        "option:enum(regex|match_case|whole_word|in_selection), on?:bool",
        hidden(in_find(act(
            "find.option",
            View,
            Menu::Edit,
            &[],
            find_shown,
            None,
            |s, p| s.act_find_option(p),
        ))),
    )),
    keeps_banner(with_params(
        "fields:list(text)",
        hidden(in_find(act(
            "find.fields",
            View,
            Menu::Edit,
            &[],
            find_shown,
            None,
            |s, p| s.act_find_fields(p),
        ))),
    )),
    keeps_banner(with_params(
        "folios:list(text)",
        hidden(in_find(act(
            "find.folios",
            View,
            Menu::Edit,
            &[],
            find_shown,
            None,
            |s, p| s.act_find_folios(p),
        ))),
    )),
    keeps_banner(hidden(in_find(act(
        "find.run",
        View,
        Menu::Edit,
        &[],
        find_shown,
        None,
        |s, _| s.act_find_run(),
    )))),
    keeps_banner(with_params(
        "step?:int, to?:uint",
        hidden(in_find(act(
            "find.row",
            View,
            Menu::Edit,
            &[],
            find_shown,
            None,
            |s, p| s.act_find_row(p),
        ))),
    )),
    keeps_banner(hidden(in_find(act(
        "find.jump",
        View,
        Menu::Edit,
        &[],
        find_shown,
        None,
        |s, _| s.act_find_jump(),
    )))),
    // The page's content as text (FR-UI-046's headless v0).
    with_params(
        "folio?:text",
        headless(keeps_typed(act(
            "page.describe",
            View,
            Menu::Page,
            &[],
            page_describable,
            None,
            |s, p| s.act_page_describe(p),
        ))),
    ),
    // The part selection dialog and Parts.
    with_params(
        "target?:enum(parts|bridge_part|accessory_part), use?:uint, add?:bool, strip?:text, cable?:text, bridge?:text, port?:text",
        with_icon(
            "package",
            enabled_when_named(
                &["strip"],
                strip_parts_named,
                act(
                    "part.choose",
                    View,
                    Menu::Edit,
                    &[],
                    writable,
                    slot(Menu::Edit),
                    |s, p| s.lens_mut::<parts::State>().act_part_choose(p),
                ),
            ),
        ),
    ),
    // Replace part… on a device, Replace in this project… on a part of Parts (doc 07 §5.11): the part dialog that shows
    // what follows before a part is chosen.
    with_params(
        "part?:text",
        with_icon(
            "refresh",
            act(
                "part.replace",
                View,
                Menu::Edit,
                &[],
                part_replaceable,
                slot(Menu::Edit),
                |s, p| s.lens_mut::<parts::State>().act_part_replace(p),
            ),
        ),
    ),
    // Add to a device… on a part of Parts (doc 07 §5.11): the chooser of the project's devices; Enter adds the part.
    with_icon(
        "plus",
        act(
            "part.add_to",
            View,
            Menu::Edit,
            &[],
            part_addable,
            None,
            |s, _| s.lens_mut::<parts::State>().act_part_add_to(),
        ),
    ),
    with_params(
        "text?:text, kind?:text, category?:text, fits?:bool, view?:enum(all|project|favourites|recent), inactive?:bool, on_rail?:enum(push|unplace), take_off?:text, off?:bool, row?:uint",
        hidden(act(
            "part.search",
            View,
            Menu::Edit,
            &[],
            part_dialog_open,
            None,
            |s, p| s.lens_mut::<parts::State>().act_part_search(p),
        )),
    ),
    with_params(
        "index?:uint, part?:text, add?:bool",
        hidden(act(
            "part.pick",
            Command,
            Menu::Edit,
            &[],
            part_dialog_open,
            None,
            |s, p| s.lens_mut::<parts::State>().act_part_pick(p),
        )),
    ),
    // Type not known yet…: in the part dialog, and in the command search (placeholder, stand-in, TBD) and the Parts
    // row's menu beside Choose part…, which open the dialog with its field.
    with_params(
        "description?:text",
        with_icon(
            "package-off",
            act(
                "part.placeholder",
                Command,
                Menu::Edit,
                &[],
                writable,
                slot(Menu::Edit),
                |s, p| s.lens_mut::<parts::State>().act_part_placeholder(p),
            ),
        ),
    ),
    with_params(
        "index?:uint",
        hidden(act(
            "part.favourite",
            View,
            Menu::Edit,
            &[],
            part_dialog_open,
            None,
            |s, p| s.lens_mut::<parts::State>().act_part_favourite(p),
        )),
    ),
    // Parts, the one place for parts (doc 07 §5): a screen of its own, from the Project tab, F9, the menus, every
    // place a part is met and the start page (no project: the libraries alone); an outcome's Edit part… names the
    // `field` the part lacks.
    with_params(
        "part?:text, symbol?:text, field?:text, row?:uint, add?:bool, range?:bool, discard?:bool",
        placed(
            place(Group::Parts, 0, CommandSize::Large, Some(key!("bar-parts"))),
            "packages",
            with_aliases(
                &[("part", ParamForm::Ref)],
                act(
                    "parts.open",
                    View,
                    Menu::Edit,
                    &["F9"],
                    always,
                    slot(Menu::Edit),
                    |s, p| s.lens_mut::<parts::State>().act_parts_open(p),
                ),
            ),
        ),
    ),
    with_params(
        "text?:text, shelf?:text, scope?:enum(@PART_SCOPES), kind?:text, maker?:text, lacking?:json, fold?:text",
        hidden(act(
            "parts.find",
            View,
            Menu::Edit,
            &[],
            parts_shown,
            None,
            |s, p| s.lens_mut::<parts::State>().act_parts_find(p),
        )),
    ),
    // New part… in Edit and in the place's bar (What is it? first); New part… of the part dialog and the device browser,
    // a card of What is it?, Another like it, New cable type… and a bus line's New bus cable… and New plug…, and New
    // station…'s split on the PLC tab (each names its start).
    with_params(
        "start?:text, like?:bool, group?:text, symbol?:text, bus?:text, field?:text, for_field?:text",
        with_icon(
            "plus",
            act(
                "parts.new",
                View,
                Menu::Edit,
                &[],
                parts_writable,
                slot(Menu::Edit),
                |s, p| s.lens_mut::<parts::State>().act_parts_new(p),
            ),
        ),
    ),
    with_params(
        "field:text, value:text",
        hidden(act(
            "parts.field",
            View,
            Menu::Edit,
            &[],
            field_editable,
            None,
            |s, p| s.lens_mut::<parts::State>().act_parts_field(p),
        )),
    ),
    with_params(
        "table?:text, remove?:uint, group?:text",
        hidden(act(
            "parts.row",
            View,
            Menu::Edit,
            &[],
            part_editable,
            None,
            |s, p| s.lens_mut::<parts::State>().act_parts_row(p),
        )),
    ),
    // What it is of a piece narrows as it is typed at its top (doc 07 §5.4), as the picker's filter does.
    with_params(
        "piece:uint, text?:text",
        hidden(act(
            "parts.piece_filter",
            View,
            Menu::Edit,
            &[],
            part_editable,
            None,
            |s, p| s.lens_mut::<parts::State>().act_parts_piece_filter(p),
        )),
    ),
    // Export as a table… of Parts (doc 07 §5.9): the selected parts, or the open one, with their declared fields.
    with_params(
        "path?:path, replace?:bool",
        with_icon(
            "table",
            act(
                "parts.export",
                View,
                Menu::Edit,
                &[],
                part_exportable,
                None,
                |s, p| s.lens_mut::<parts::State>().act_parts_export(p),
            ),
        ),
    ),
    // Add files… of a part's Documents, and files dropped on the sheet (doc 07 §5.15).
    with_params(
        "path?:path, paths?:list(path)",
        hidden(act(
            "parts.document_add",
            View,
            Menu::Edit,
            &[],
            part_editable,
            None,
            |s, p| s.lens_mut::<parts::State>().act_parts_document_add(p),
        )),
    ),
    // A document of a part opened, from a row of its sheet, its card or the part dialog.
    with_params(
        "part?:text, document:uint",
        hidden(act(
            "part.document_open",
            View,
            Menu::Edit,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<parts::State>().act_part_document_open(p),
        )),
    ),
    // The open document (doc 07 §5.15): closed, turned to a page, zoomed, opened in the system's program.
    hidden(act(
        "document.close",
        View,
        Menu::Edit,
        &[],
        reader_open,
        None,
        |s, _| s.lens_mut::<parts::State>().act_document_close(),
    )),
    with_params(
        "page?:uint, to?:text",
        hidden(act(
            "document.page",
            View,
            Menu::Edit,
            &[],
            reader_open,
            None,
            |s, p| s.lens_mut::<parts::State>().act_document_page(p),
        )),
    ),
    with_params(
        "percent?:uint, to?:text",
        hidden(act(
            "document.zoom",
            View,
            Menu::Edit,
            &[],
            reader_open,
            None,
            |s, p| s.lens_mut::<parts::State>().act_document_zoom(p),
        )),
    ),
    hidden(act(
        "document.external",
        View,
        Menu::Edit,
        &[],
        reader_open,
        None,
        |s, _| s.lens_mut::<parts::State>().act_document_external(),
    )),
    with_params(
        "path?:path",
        hidden(act(
            "parts.outline",
            View,
            Menu::Edit,
            &[],
            part_editable,
            None,
            |s, p| s.lens_mut::<parts::State>().act_parts_outline(p),
        )),
    ),
    // Save, the next step: on the drawing Save and place on the page, Save and use for a symbol, Done for a piece
    // (`Ctrl+Enter` there).
    with_params(
        "another?:bool, use?:bool",
        in_drawing(hidden(act(
            "parts.save",
            Command,
            Menu::Edit,
            &["Ctrl+Enter"],
            part_savable,
            None,
            |s, p| s.lens_mut::<parts::State>().act_parts_save(p),
        ))),
    ),
    // It drops what a field of Parts holds, and gives nothing first.
    hidden(keeps_typed(act(
        "parts.discard",
        View,
        Menu::Edit,
        &[],
        part_changed,
        None,
        |s, _| s.lens_mut::<parts::State>().act_parts_discard(),
    ))),
    hidden(with_icon(
        "user-check",
        act("parts.own", View, Menu::Edit, &[], part_not_mine, None, |s, _| {
            s.lens_mut::<parts::State>().act_parts_own()
        }),
    )),
    hidden(with_icon(
        "device-floppy",
        act(
            "parts.keep",
            Command,
            Menu::Edit,
            &[],
            part_only_here,
            None,
            |s, _| s.lens_mut::<parts::State>().act_parts_keep(),
        ),
    )),
    // Remove…: a part of My parts taken out of it, confirmed; a part only in this project taken out of it.
    with_params(
        "confirm?:bool",
        with_icon(
            "trash-x",
            act(
                "parts.remove",
                Command,
                Menu::Edit,
                &[],
                part_removable,
                slot(Menu::Edit),
                |s, p| s.lens_mut::<parts::State>().act_parts_remove(p),
            ),
        ),
    ),
    with_params(
        "save?:bool, discard?:bool, show?:text",
        hidden(with_icon(
            "arrow-left",
            act("parts.back", View, Menu::Edit, &[], parts_shown, None, |s, p| {
                s.lens_mut::<parts::State>().act_parts_back(p)
            }),
        )),
    ),
    // The box of a part (doc 07 §2.5), arranged in Parts (`parts.draw {what: box}`): its pins, its size and what is
    // selected.
    with_params(
        "add?:bool, name?:text, remove?:uint, pin?:uint, role?:text, side?:enum(top|bottom|left|right), at?:mm, before?:uint",
        hidden(act("part.pin", View, Menu::Edit, &[], always, None, |s, p| {
            s.lens_mut::<parts::State>().act_part_pin(p)
        })),
    ),
    with_params(
        "width?:mm, height?:mm, from_left?:bool, from_top?:bool",
        hidden(act(
            "part.box_size",
            View,
            Menu::Edit,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<parts::State>().act_part_box_size(p),
        )),
    ),
    with_params(
        "pins:json, mode?:enum(replace|add|toggle)",
        hidden(act(
            "part.box_select",
            View,
            Menu::Edit,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<parts::State>().act_part_box_select(p),
        )),
    ),
    with_params(
        "choice:enum(adapt|update)",
        hidden(act(
            "paste.resolve",
            Command,
            Menu::Edit,
            &[],
            paste_choice_open,
            None,
            |s, p| s.act_paste_resolve(p),
        )),
    ),
    // The keymap editor's own controls (Help ▸ Keyboard shortcuts); the window dispatches them.
    with_params(
        "text:text",
        hidden(act(
            "keymap.search",
            View,
            Menu::Help,
            &[],
            keymap_editor_open,
            None,
            |s, p| s.act_keymap_search(p),
        )),
    ),
    with_params(
        "action?:text",
        hidden(act(
            "keymap.record_start",
            View,
            Menu::Help,
            &[],
            keymap_editor_open,
            None,
            |s, p| s.act_keymap_record_start(p),
        )),
    ),
    with_params(
        "action:text, keys:text",
        hidden(act(
            "keymap.record",
            View,
            Menu::Help,
            &[],
            keymap_editor_open,
            None,
            |s, p| s.act_keymap_record(p),
        )),
    ),
    with_params(
        "action:text",
        hidden(act(
            "keymap.reset",
            View,
            Menu::Help,
            &[],
            keymap_editor_open,
            None,
            |s, p| s.act_keymap_reset(p),
        )),
    ),
    with_params(
        "path?:path",
        hidden(act(
            "keymap.import",
            View,
            Menu::Help,
            &[],
            keymap_editor_open,
            None,
            |s, p| s.act_keymap_import(p),
        )),
    ),
    with_params(
        "path?:path",
        hidden(act(
            "keymap.export",
            View,
            Menu::Help,
            &[],
            keymap_editor_open,
            None,
            |s, p| s.act_keymap_export(p),
        )),
    ),
    // New symbol (doc 07 §5.6): a new drawing at once, one click from a page; on the Draw tab beside Symbol, in the
    // column over Parts, so the bar gains no column; its menu's starts are `like`'s. The picker's foot, the Part tab of
    // Parts and a placed symbol's Draw a symbol like this one… call it too.
    with_params(
        "like?:enum(last|selected|hand), discard?:bool",
        placed(
            place(Group::Place, 5, CommandSize::Small, Some(key!("bar-new-symbol"))),
            "pencil",
            act(
                "parts.new_symbol",
                View,
                Menu::Edit,
                &["Ctrl+I"],
                always,
                slot(Menu::Edit),
                |s, p| s.lens_mut::<parts::State>().act_parts_new_symbol(p),
            ),
        ),
    ),
    // The drawing of a piece's symbol (Draw a new symbol…, Change it for this part…), the drawing in hand again (the
    // Drawing tab), or back to the Part tab (`done`).
    with_params(
        "what?:enum(symbol|box|bus_symbol), part?:text, piece?:uint, from?:enum(new|change), done?:bool, discard?:bool",
        hidden(with_icon(
            "pencil",
            act(
                "parts.draw",
                View,
                Menu::Edit,
                &[],
                parts_drawing,
                None,
                |s, p| s.lens_mut::<parts::State>().act_parts_draw(p),
            ),
        )),
    ),
    // Use it for every part with this piece…, on the strip of a piece's drawing: its card, then Apply or Cancel.
    with_params(
        "apply?:bool, cancel?:bool",
        hidden(act(
            "parts.use_for_all",
            View,
            Menu::Edit,
            &[],
            parts_shown,
            None,
            |s, p| s.lens_mut::<parts::State>().act_parts_use_for_all(p),
        )),
    ),
    with_params(
        "name:text, x:mm, y:mm",
        hidden(act("symbol.link", View, Menu::Edit, &[], always, None, |s, p| {
            s.lens_mut::<parts::State>().act_symbol("link", p)
        })),
    ),
    with_params(
        "points:json, closed?:bool",
        hidden(act("symbol.path", View, Menu::Edit, &[], always, None, |s, p| {
            s.lens_mut::<parts::State>().act_symbol("path", p)
        })),
    ),
    hidden(act("symbol.undo", View, Menu::Edit, &[], always, None, |s, p| {
        s.lens_mut::<parts::State>().act_symbol("undo", p)
    })),
    hidden(act("symbol.redo", View, Menu::Edit, &[], always, None, |s, p| {
        s.lens_mut::<parts::State>().act_symbol("redo", p)
    })),
    // Doc 16a P8: the editor's tool, also chosen by a key of the keymap.
    with_params(
        "tool:enum(select|line|rectangle|circle|ellipse|arc|text|cp|slot|anchor|link|polyline|polygon)",
        hidden(act("symbol.tool", View, Menu::Edit, &[], always, None, |s, p| {
            s.lens_mut::<parts::State>().act_symbol("tool", p)
        })),
    ),
    // What a person does with the drawing's selection, as on a page: the page's own keys run these while the
    // editor shows ([`crate::shell::symbol_document::EDIT_KEYS`]).
    with_params(
        "items:json, mode?:enum(replace|add|toggle)",
        hidden(act(
            "symbol.select",
            View,
            Menu::Edit,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<parts::State>().act_symbol("select", p),
        )),
    ),
    with_params(
        "dx?:mm, dy?:mm",
        hidden(act("symbol.move", View, Menu::Edit, &[], always, None, |s, p| {
            s.lens_mut::<parts::State>().act_symbol("move", p)
        })),
    ),
    with_params(
        "dx?:int, dy?:int",
        hidden(act(
            "symbol.nudge",
            View,
            Menu::Edit,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<parts::State>().act_symbol("nudge", p),
        )),
    ),
    hidden(act(
        "symbol.delete",
        View,
        Menu::Edit,
        &[],
        always,
        None,
        |s, p| s.lens_mut::<parts::State>().act_symbol("delete", p),
    )),
    hidden(act("symbol.copy", View, Menu::Edit, &[], always, None, |s, p| {
        s.lens_mut::<parts::State>().act_symbol("copy", p)
    })),
    hidden(act("symbol.cut", View, Menu::Edit, &[], always, None, |s, p| {
        s.lens_mut::<parts::State>().act_symbol("cut", p)
    })),
    hidden(act(
        "symbol.paste",
        View,
        Menu::Edit,
        &[],
        always,
        None,
        |s, p| s.lens_mut::<parts::State>().act_symbol("paste", p),
    )),
    hidden(act(
        "symbol.duplicate",
        View,
        Menu::Edit,
        &[],
        always,
        None,
        |s, p| s.lens_mut::<parts::State>().act_symbol("duplicate", p),
    )),
    with_params(
        "to:enum(left|centre|right|top|middle|bottom)",
        hidden(with_icon(
            "layout-align-left",
            act("symbol.align", View, Menu::Edit, &[], always, None, |s, p| {
                s.lens_mut::<parts::State>().act_symbol("align", p)
            }),
        )),
    ),
    with_params(
        "grip:uint, x:mm, y:mm",
        hidden(act("symbol.grip", View, Menu::Edit, &[], always, None, |s, p| {
            s.lens_mut::<parts::State>().act_symbol("grip", p)
        })),
    ),
    with_params(
        "step?:mm, snap?:bool",
        hidden(act("symbol.grid", View, Menu::Edit, &[], always, None, |s, p| {
            s.lens_mut::<parts::State>().act_symbol("grid", p)
        })),
    ),
    // A row of the editor's Properties: of the selection, or of the symbol itself with nothing selected.
    with_params(
        "key:text, value:json",
        hidden(act("symbol.prop", View, Menu::Edit, &[], always, None, |s, p| {
            s.lens_mut::<parts::State>().act_symbol("prop", p)
        })),
    ),
    with_params(
        "text?:text",
        hidden(act(
            "symbol.what_filter",
            View,
            Menu::Edit,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<parts::State>().act_symbol("what_filter", p),
        )),
    ),
    hidden(act(
        "symbol.reset_pins",
        View,
        Menu::Edit,
        &[],
        always,
        None,
        |s, p| s.lens_mut::<parts::State>().act_symbol("reset_pins", p),
    )),
    with_params(
        "variant:uint",
        hidden(act(
            "symbol.variant",
            View,
            Menu::Edit,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<parts::State>().act_symbol("variant", p),
        )),
    ),
    hidden(act(
        "symbol.validate",
        View,
        Menu::Edit,
        &[],
        always,
        None,
        |s, p| s.lens_mut::<parts::State>().act_symbol("validate", p),
    )),
    with_params(
        "tool:enum(line|rectangle|circle|ellipse|arc|text|anchor), x:mm, y:mm, x2?:mm, y2?:mm, text?:text, start?:int, sweep?:int, centre?:bool",
        hidden(with_icon(
            "pencil",
            act("symbol.draw", View, Menu::Edit, &[], always, None, |s, p| {
                s.lens_mut::<parts::State>().act_symbol("draw", p)
            }),
        )),
    ),
    with_params(
        "x:mm, y:mm, idx?:uint, fn_cp?:uint, designation?:text, direction?:enum(up|right|down|left)",
        hidden(act("symbol.cp", View, Menu::Edit, &[], always, None, |s, p| {
            s.lens_mut::<parts::State>().act_symbol("cp", p)
        })),
    ),
    with_params(
        "kind?:json, x:mm, y:mm",
        hidden(act("symbol.slot", View, Menu::Edit, &[], always, None, |s, p| {
            s.lens_mut::<parts::State>().act_symbol("slot", p)
        })),
    ),
    with_params(
        "file?:path",
        hidden(act(
            "symbol.export",
            Command,
            Menu::Edit,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<parts::State>().act_symbol("export", p),
        )),
    ),
    with_params(
        "x:mm, y:mm",
        hidden(act(
            "symbol.place",
            Command,
            Menu::Edit,
            &[],
            writable,
            None,
            |s, p| s.lens_mut::<parts::State>().act_symbol("place", p),
        )),
    ),
    hidden(act(
        "symbol.scratch",
        Command,
        Menu::Edit,
        &[],
        writable,
        None,
        |s, p| s.lens_mut::<parts::State>().act_symbol("scratch", p),
    )),
];
