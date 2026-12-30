// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The action table, section `window`. Revisions and the release, the canvas tabs, help.
//!
//! The sections follow one another in the order of `super::SECTIONS`, and that order is the registry's: it sets the
//! order of menu items, palette rows and the shortcut list. Move an entry only where its menu neighbours are.

use super::super::enabled::*;
use super::super::*;
use crate::shell::pages;
use crate::shell::start;

pub(in crate::actions) const ACTIONS: &[ActionMeta] = &[
    // Check ▸ Revision, the revision dialogs; each answered by its own action with parameters
    // (`confirm` submits the `HumanOnly` command, only from the window a person drives).
    // In the order of the workflow: the author, the sign-off, the release, the revisions, a withdrawal. The Check
    // tab's Revision group holds the first four and the Rework list's second place; the app menu's group the rest.
    with_params(
        "role?:text, confirm?:bool, cancel?:bool",
        placed(
            place(
                Group::Revision,
                1,
                CommandSize::Small,
                Some(key!("bar-revision-set-author")),
            ),
            "user-edit",
            act(
                "revision.set_author",
                Command,
                Menu::Check,
                &[],
                open_revision,
                None,
                |s, p| s.lens_mut::<pages::State>().act_revision_set_author(p),
            ),
        ),
    ),
    with_params(
        "role?:text, typed?:text, date?:text, save?:bool, confirm?:bool, cancel?:bool",
        placed(
            place(
                Group::Revision,
                2,
                CommandSize::Small,
                Some(key!("bar-revision-approve")),
            ),
            "user-check",
            act(
                "revision.approve",
                Command,
                Menu::Check,
                &[],
                open_revision,
                None,
                |s, p| s.lens_mut::<pages::State>().act_revision_approve(p),
            ),
        ),
    ),
    with_params(
        "typed?:text, git?:bool, date?:text, save?:bool, confirm?:bool, cancel?:bool",
        placed(
            place(
                Group::Revision,
                3,
                CommandSize::Large,
                Some(key!("bar-revision-release")),
            ),
            "lock",
            act(
                "revision.release",
                Command,
                Menu::Check,
                &[],
                open_revision,
                None,
                |s, p| s.lens_mut::<pages::State>().act_revision_release(p),
            ),
        ),
    ),
    // Check ▸ Revision ▸ Revisions: the revision overview, every revision with its date and what changed (the status
    // bar's revision field opens it too); a project without one gets Report block… on that kind.
    placed(
        place(Group::Revision, 4, CommandSize::Small, None),
        "versions",
        act(
            "lists.revisions",
            View,
            Menu::Check,
            &[],
            project_open,
            None,
            |s, _| s.lens_mut::<pages::State>().act_lists_revisions(),
        ),
    ),
    with_params(
        "revision?:text, reason?:text, confirm?:bool, cancel?:bool",
        with_icon(
            "lock-open",
            act(
                "revision.withdraw",
                Command,
                Menu::Check,
                &[],
                released_revision,
                grp(Group::Revision),
                |s, p| s.lens_mut::<pages::State>().act_revision_withdraw(p),
            ),
        ),
    ),
    with_params(
        "how?:enum(complete|discard), git?:bool, confirm?:bool, cancel?:bool",
        with_icon(
            "alert-triangle",
            act(
                "revision.incomplete",
                Command,
                Menu::Check,
                &[],
                incomplete_release,
                grp(Group::Revision),
                |s, p| s.lens_mut::<pages::State>().act_revision_incomplete(p),
            ),
        ),
    ),
    keeps_banner(with_icon(
        "square-plus",
        act(
            "tab.new",
            View,
            Menu::Window,
            &["Ctrl+T"],
            can_add_tab,
            slot(Menu::Window),
            |s, _| s.act_tab_new(),
        ),
    )),
    with_params(
        "confirm?:bool",
        keeps_banner(with_icon(
            "x",
            act(
                "tab.close",
                View,
                Menu::Window,
                &["Ctrl+W"],
                can_close_tab,
                slot(Menu::Window),
                |s, p| s.act_tab_close(p),
            ),
        )),
    ),
    keeps_banner(with_icon(
        "chevron-right",
        act(
            "tab.next",
            View,
            Menu::Window,
            &["Ctrl+Tab"],
            can_cycle_tabs,
            slot(Menu::Window),
            |s, _| s.act_tab_cycle(1),
        ),
    )),
    keeps_banner(with_icon(
        "chevron-left",
        act(
            "tab.previous",
            View,
            Menu::Window,
            &["Ctrl+Shift+Tab"],
            can_cycle_tabs,
            slot(Menu::Window),
            |s, _| s.act_tab_cycle(-1),
        ),
    )),
    keeps_banner(with_icon(
        "layout-columns",
        act(
            "tab.focus_other",
            View,
            Menu::Window,
            &["Ctrl+F6"],
            two_groups,
            slot(Menu::Window),
            |s, _| s.act_focus_other(),
        ),
    )),
    answers_recovery(keeps_banner(with_params(
        "topic?:text",
        with_icon(
            "help-circle",
            act(
                "help.documentation",
                View,
                Menu::Help,
                &["F1"],
                always,
                slot(Menu::Help),
                |s, p| s.lens_mut::<start::State>().act_documentation(p),
            ),
        ),
    ))),
    with_params(
        "dir?:path, tutorial?:text, discard?:bool",
        with_icon(
            "school",
            leaves_project(act(
                "help.tutorials",
                Command,
                Menu::Help,
                &[],
                always,
                sub(Menu::Help, Submenu::Tutorials, false),
                |s, p| s.lens_mut::<start::State>().act_tutorials(p),
            )),
        ),
    ),
    // Help ▸ Guides: a how-to guide's page (F5).
    keeps_banner(with_params(
        "guide:text",
        with_icon(
            "books",
            act(
                "help.guide",
                View,
                Menu::Help,
                &[],
                always,
                sub(Menu::Help, Submenu::Guides, false),
                |s, p| s.lens_mut::<start::State>().act_help_guide(p),
            ),
        ),
    )),
    with_params(
        "step?:enum(language|origin|privacy|appearance)",
        with_icon(
            "wand",
            act(
                "help.first_run",
                View,
                Menu::Help,
                &[],
                always,
                slot_sep(Menu::Help),
                |s, p| s.lens_mut::<start::State>().act_first_run_open(p),
            ),
        ),
    ),
    keeps_banner(with_icon(
        "keyboard",
        act(
            "help.shortcuts",
            View,
            Menu::Help,
            &[],
            always,
            slot(Menu::Help),
            |s, p| s.act_help_shortcuts(p),
        ),
    )),
    // Help ▸ Glossary, the glossary pane in the bottom dock, and its search text.
    keeps_banner(with_params(
        "on?:bool",
        with_icon(
            "book",
            act(
                "help.glossary",
                View,
                Menu::Help,
                &[],
                project_open,
                slot(Menu::Help),
                |s, p| s.act_help_glossary(p),
            ),
        ),
    )),
    keeps_banner(with_params(
        "text:text",
        hidden(act(
            "glossary.filter",
            View,
            Menu::Help,
            &[],
            project_open,
            None,
            |s, p| s.act_glossary_filter(p),
        )),
    )),
    // The glossary pane's row cursor (Up and Down in its field).
    keeps_banner(with_params(
        "step?:int, to?:uint",
        hidden(act(
            "glossary.row",
            View,
            Menu::Help,
            &[],
            project_open,
            None,
            |s, p| s.act_glossary_row(p),
        )),
    )),
    keeps_banner(with_icon(
        "license",
        act(
            "help.notices",
            View,
            Menu::Help,
            &[],
            always,
            slot(Menu::Help),
            |s, _| s.open_dialog(crate::shell::Dialog::Notices),
        ),
    )),
    keeps_banner(with_icon(
        "info-circle",
        act(
            "help.about",
            View,
            Menu::Help,
            &[],
            always,
            slot(Menu::Help),
            |s, _| s.open_dialog(crate::shell::Dialog::About),
        ),
    )),
];
