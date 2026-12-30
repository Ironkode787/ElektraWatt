// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The action table, section `file`. File and its neighbours: new, open, import, save, export, print, close.
//!
//! The sections follow one another in the order of `super::SECTIONS`, and that order is the registry's: it sets the
//! order of menu items, palette rows and the shortcut list. Move an entry only where its menu neighbours are.

use super::super::enabled::*;
use super::super::*;
use crate::shell::outputs;
use crate::shell::parts;
use crate::shell::start;

pub(in crate::actions) const ACTIONS: &[ActionMeta] = &[
    with_params(
        "dir?:path, template?:path, pages?:bool, wire_numbers?:bool, object?:text, reference?:text, \
         drawing_id?:text, customer?:text, end_user?:text, discard?:bool",
        with_icon(
            "file-plus",
            leaves_project(act(
                "file.new",
                Command,
                Menu::File,
                &["Ctrl+N"],
                always,
                slot(Menu::File),
                |s, p| s.lens_mut::<start::State>().act_new(p),
            )),
        ),
    ),
    with_params(
        "dir?:path, read_only?:bool, take_over?:bool, discard?:bool",
        with_icon(
            "folder-open",
            leaves_project(act(
                "file.open",
                Command,
                Menu::File,
                &["Ctrl+O"],
                always,
                slot(Menu::File),
                |s, p| s.lens_mut::<start::State>().act_open(p),
            )),
        ),
    ),
    // File ▸ Import…, beside Open: a QElectroTech project starts the import, an `.ewz` its Open .ewz dialog.
    // It takes every file the program imports and goes on by what the file is: a QElectroTech project, a
    // drawing, EPLAN data, a parts table. The separate entries (Parts table…, Import QElectroTech project…, Import
    // drawing…, Import EPLAN data…) are out of the menus and the bar; the command search finds each by its name.
    with_params(
        "file?:path, dir?:path, discard?:bool",
        with_icon(
            "file-import",
            leaves_project(act(
                "file.import",
                Command,
                Menu::File,
                &[],
                always,
                slot(Menu::File),
                |s, p| s.lens_mut::<start::State>().act_import(p),
            )),
        ),
    ),
    // A DXF, DWG or PDF drawing as a new page or an underlay of the shown page; File ▸ Import… reaches it.
    with_params(
        "file?:path, as?:enum(page|underlay), embed?:bool, units?:enum(mm|cm|m|in|ft|um|dm|yd), converter?:path",
        act(
            "file.import_drawing",
            Command,
            Menu::File,
            &[],
            project_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_import_drawing(p),
        ),
    ),
    // An EDZ, a parts XML or a report spreadsheet of EPLAN; File ▸ Import… reaches it.
    with_params(
        "file?:path, how?:enum(report|map|parts), preset?:text, terms?:bool, dir?:path, discard?:bool",
        leaves_project(act(
            "file.import_eplan",
            Command,
            Menu::File,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_import_eplan(p),
        )),
    ),
    // An `.ewz`, asking Extract and open or Open read-only; File ▸ Import… reaches it.
    with_params(
        "path?:path, how?:enum(extract|read_only), discard?:bool",
        leaves_project(act(
            "file.open_ewz",
            Command,
            Menu::File,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_open_ewz(p),
        )),
    ),
    with_params(
        "index:uint, discard?:bool",
        with_icon(
            "history",
            leaves_project(act(
                "file.open_recent",
                Command,
                Menu::File,
                &[],
                has_recent,
                sub(Menu::File, Submenu::OpenRecent, false),
                |s, p| s.lens_mut::<start::State>().act_open_recent(p),
            )),
        ),
    ),
    with_params(
        "discard?:bool",
        with_icon(
            "template",
            leaves_project(act(
                "file.open_sample",
                Command,
                Menu::File,
                &[],
                sample_present,
                slot(Menu::File),
                |s, p| s.lens_mut::<start::State>().act_open_sample(p),
            )),
        ),
    ),
    with_params(
        "file?:path, dir?:path, discard?:bool",
        with_icon(
            "file-import",
            leaves_project(act(
                "file.import_qet",
                Command,
                Menu::Project,
                &[],
                always,
                // File ▸ Import… reaches it; the command search finds it by its name.
                None,
                |s, p| s.lens_mut::<start::State>().act_import_qet(p),
            )),
        ),
    ),
    // The import card's Apply and the checkpoint confirmation's Create project.
    with_params(
        "confirm?:bool, discard?:bool",
        hidden(leaves_project(act(
            "file.import_qet_apply",
            Command,
            Menu::Project,
            &[],
            always,
            None,
            |s, p| s.lens_mut::<start::State>().act_import_qet_apply(p),
        ))),
    ),
    // Project, Import, Re-import QElectroTech project (the open project's earlier import), its
    // proposal's Re-import (`accept`) and the re-import card's Apply. A command-bar button beside
    // the import's.
    with_params(
        "file?:path, accept?:bool",
        placed(
            place(Group::Import, 2, CommandSize::Small, None),
            "file-import",
            act(
                "file.reimport_qet",
                Command,
                Menu::Project,
                &[],
                project_open,
                slot(Menu::Project),
                |s, p| s.lens_mut::<start::State>().act_reimport_qet(p),
            ),
        ),
    ),
    hidden(act(
        "file.reimport_qet_apply",
        Command,
        Menu::Project,
        &[],
        project_open,
        None,
        |s, _| s.lens_mut::<start::State>().act_reimport_qet_apply(),
    )),
    // Import… of Parts (doc 07 §3.6): a table, an EPLAN parts file, an outline drawing for the open part, a symbol file
    // on the Symbols shelf; File ▸ Import… goes on to it for a file of parts. `index` takes another drawing of the symbol
    // file in hand, `update` the update of the project's copies of an EPLAN set's parts.
    with_params(
        "path?:path, paths?:list(path), index?:uint, key?:text, discard?:bool, terms?:bool, update?:bool",
        in_symbol_editor(with_icon(
            "database-import",
            act("parts.import", Command, Menu::Edit, &[], always, None, |s, p| {
                s.lens_mut::<parts::State>().act_parts_import(p)
            }),
        )),
    ),
    // Project, Add the generic stock: the starter's stock parts the workshop stock lacks (doc 07 §2.5).
    with_icon(
        "package-import",
        act(
            "workshop.add_generic",
            Command,
            Menu::Project,
            &[],
            writable,
            slot(Menu::Project),
            |s, _| s.lens_mut::<parts::State>().act_workshop_add_generic(),
        ),
    ),
    // Project, Edit stock…: the Workshop stock view of Parts (doc 07 §5.10); with `op` a change of the stock there: the
    // open part (or `part`) added, taken out or moved to place `to` among its kind, the generic stock added, or the
    // stock kept for new projects. Each change of the stock is one `workshop.stock`, one undo step.
    with_params(
        "op?:enum(add|remove|move|generic|default), part?:text, to?:uint",
        with_icon(
            "building-warehouse",
            act(
                "parts.stock",
                Command,
                Menu::Project,
                &[],
                project_open,
                slot(Menu::Project),
                |s, p| s.lens_mut::<parts::State>().act_parts_stock(p),
            ),
        ),
    ),
    // The column mapping: a table's in Parts (the set follows each change), else the EPLAN report's card; the card's
    // Import button.
    with_params(
        "source?:text, column?:text, member?:text, target?:enum(devices|terminals|connections)",
        hidden(act(
            "parts.map",
            Command,
            Menu::Project,
            &[],
            mapping_open,
            None,
            |s, p| s.lens_mut::<parts::State>().act_parts_map(p),
        )),
    ),
    with_params(
        "dir?:path, discard?:bool",
        hidden(leaves_project(act(
            "parts.map_import",
            Command,
            Menu::Project,
            &[],
            parts_map_open,
            None,
            |s, p| s.lens_mut::<parts::State>().act_parts_map_import(p),
        ))),
    ),
    with_icon(
        "device-floppy",
        act(
            "file.save",
            Command,
            Menu::File,
            &["Ctrl+S"],
            writable,
            slot_sep(Menu::File),
            |s, _| {
                let out = s.lens_mut::<start::State>().act_save();
                if out == Outcome::Done {
                    s.say_unfinished();
                }
                out
            },
        ),
    ),
    // While the symbol editor shows, Save is the symbol's and the File menu keeps Save project.
    hidden(with_icon(
        "file-check",
        act(
            "file.save_project",
            Command,
            Menu::File,
            &[],
            writable,
            None,
            |s, _| s.lens_mut::<start::State>().act_save_project(),
        ),
    )),
    with_params(
        "dir?:path",
        with_icon(
            "file-export",
            act(
                "file.save_as",
                Command,
                Menu::File,
                &["Ctrl+Shift+S"],
                project_open,
                slot(Menu::File),
                |s, p| s.lens_mut::<start::State>().act_save_as(p),
            ),
        ),
    ),
    answers_recovery(keeps_banner(with_params(
        "confirm?:bool, discard?:bool",
        with_icon(
            "trash-x",
            leaves_project(act(
                "file.discard_journal",
                Command,
                Menu::File,
                &[],
                can_discard_journal,
                slot(Menu::File),
                |s, p| s.lens_mut::<start::State>().act_discard_journal(p),
            )),
        ),
    ))),
    // The export runs as a job of the pages its range chooses (Print…'s, the whole project by default); `replace`
    // confirms an existing file, `wait` (headless) returns at once. The window asks which pages first.
    with_params(
        "path?:path, range?:enum(all|current|selected|sections|pages), sections?:text, pages?:text, replace?:bool, \
         wait?:bool",
        placed(
            place(Group::Pdf, 1, CommandSize::Large, None),
            "file-type-pdf",
            act(
                "file.export_pdf",
                Command,
                Menu::Output,
                &["Ctrl+Shift+E"],
                has_pages,
                None,
                |s, p| s.lens_mut::<outputs::State>().act_export_pdf(p),
            ),
        ),
    ),
    // Export PDF's choice of pages, while its dialog is open.
    with_params(
        "range?:enum(all|current|selected|sections|pages), sections?:text, pages?:text",
        hidden(act(
            "export_pdf.set",
            View,
            Menu::Output,
            &[],
            export_pdf_dialog_open,
            None,
            |s, p| s.lens_mut::<outputs::State>().act_export_pdf_set(p),
        )),
    ),
    // Export DXF…, beside Export PDF on the Output tab: the pages as a DXF set in a folder, as a job (doc 09 §4.9).
    with_params(
        "dir?:path, wait?:bool",
        placed(
            place(Group::Pdf, 3, CommandSize::Small, None),
            // A folder: the set is a folder of files (a sheet of files is the project's pages pane).
            "folder",
            act(
                "file.export_dxf",
                Command,
                Menu::Output,
                &[],
                has_pages,
                None,
                |s, p| s.act_export_dxf(p),
            ),
        ),
    ),
    // File ▸ Export .ewz…, the saved generation as one file.
    with_params(
        "path?:path, replace?:bool",
        with_icon(
            "file-zip",
            act(
                "file.export_ewz",
                Command,
                Menu::File,
                &[],
                project_open,
                slot(Menu::File),
                |s, p| s.lens_mut::<start::State>().act_export_ewz(p),
            ),
        ),
    ),
    // An external change now, as the window's poll finds it; the upgrade dialog's Upgrade
    // and save; the collision dialog's buttons and choices; Set up merge driver.
    keeps_banner(keeps_typed(with_icon(
        "refresh",
        act(
            "project.check_disk",
            Command,
            Menu::File,
            &[],
            project_open,
            slot(Menu::File),
            |s, _| s.lens_mut::<start::State>().act_check_disk(),
        ),
    ))),
    hidden(act(
        "file.upgrade",
        Command,
        Menu::File,
        &[],
        project_open,
        None,
        |s, _| s.lens_mut::<start::State>().act_upgrade(),
    )),
    keeps_banner(with_params(
        "take?:enum(mine|theirs)",
        hidden(act(
            "external.apply",
            Command,
            Menu::File,
            &[],
            project_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_external_apply(p),
        )),
    )),
    keeps_banner(hidden(act(
        "external.review",
        View,
        Menu::File,
        &[],
        project_open,
        None,
        |s, _| s.lens_mut::<start::State>().act_external_review(),
    ))),
    // The damaged-copy banner's Update from library.
    with_params(
        "discard?:bool",
        hidden(leaves_project(act(
            "library.update_damaged",
            Command,
            Menu::File,
            &[],
            damaged_update_offered,
            None,
            |s, p| s.lens_mut::<start::State>().act_update_damaged(p),
        ))),
    ),
    keeps_banner(with_params(
        "row:uint, take:enum(mine|theirs)",
        hidden(act(
            "external.choose",
            View,
            Menu::File,
            &[],
            project_open,
            None,
            |s, p| s.lens_mut::<start::State>().act_external_choose(p),
        )),
    )),
    with_params(
        "confirm?:bool",
        with_icon(
            "git-merge",
            act(
                "git.setup",
                Command,
                Menu::Project,
                &[],
                project_open,
                slot(Menu::Project),
                |s, p| s.lens_mut::<start::State>().act_git_setup(p),
            ),
        ),
    ),
    // The print pre-dialog, its options settable at once; it builds its
    // print set as a job (`wait`, headless: return at once).
    with_params(
        "range?:enum(all|current|selected|sections|pages), sections?:text, pages?:text, paper?:text, fit?:bool, \
         mono?:bool, wait?:bool",
        placed(
            place(Group::Pdf, 2, CommandSize::Small, None),
            "printer",
            act(
                "file.print",
                View,
                Menu::Output,
                &["Ctrl+P"],
                has_pages,
                None,
                |s, p| s.lens_mut::<outputs::State>().act_file_print(p),
            ),
        ),
    ),
    with_params(
        "range?:enum(all|current|selected|sections|pages), sections?:text, pages?:text, paper?:text, fit?:bool, \
         mono?:bool, wait?:bool",
        hidden(act(
            "print.set",
            View,
            Menu::Output,
            &[],
            print_dialog_open,
            None,
            |s, p| s.lens_mut::<outputs::State>().act_print_set(p),
        )),
    ),
    with_params(
        "to?:enum(next|previous), page?:uint",
        hidden(act(
            "print.page",
            View,
            Menu::Output,
            &[],
            print_dialog_open,
            None,
            |s, p| s.lens_mut::<outputs::State>().act_print_page(p),
        )),
    ),
    with_params(
        "via?:enum(printer|viewer)",
        hidden(act(
            "print.send",
            View,
            Menu::Output,
            &[],
            print_dialog_open,
            None,
            |s, p| s.lens_mut::<outputs::State>().act_print_send(p),
        )),
    ),
    with_params(
        "discard?:bool",
        with_icon(
            "folder-x",
            leaves_project(act(
                "file.close",
                Command,
                Menu::File,
                &["Ctrl+Shift+W"],
                project_open,
                slot_sep(Menu::File),
                |s, p| s.lens_mut::<start::State>().act_close(p),
            )),
        ),
    ),
    answers_recovery(in_symbol_editor(with_params(
        "discard?:bool",
        with_icon(
            "power",
            leaves_project(act(
                "app.quit",
                Command,
                Menu::File,
                &["Ctrl+Q"],
                always,
                slot(Menu::File),
                |s, p| s.lens_mut::<start::State>().act_quit(p),
            )),
        ),
    ))),
];
