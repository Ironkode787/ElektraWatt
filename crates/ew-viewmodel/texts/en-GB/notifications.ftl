# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in en-GB: toasts, banners, announcements, notes, jobs, recovery and history. One message per
# key; `{ $p0 }`, `{ $p1 }`, ... are the arguments, always strings. The source language and the fallback of every
# other.

announce-place = Place { $p0 }: { $p1 }, at { $p2 }
announce-place-no-cell = Place { $p0 }: { $p1 }
banner-host-commit = { $p0 } failed: { $p1 }
announce-wire-routing = Wire: routing from { $p0 }. Click a connection point. { $p1 } removes the last bend. { $p2 } cancels.
# Show wire numbers on the pages and Number wires by potential: what the switch now is, for the whole project.
toast-wire-numbers-on = Wire numbers are now printed on every page of the project, in the PDF and on paper.
toast-wire-numbers-off = Wire numbers are no longer printed on the pages of the project.
toast-wire-numbering-potential = All wires of a potential now get the number of that potential, in the whole project.
toast-wire-numbering-own = Every wire now gets its own number again, in the whole project.
toast-tool-ended-page = { $p0 } ended because another page was opened. Choose it again to continue there.
note-wire-number-hidden = Not shown on the pages.
toast-first-wire = Wire { $p0 } is the first wire in this project. The number is not shown because wire numbers are off in this project.
note-action-show-wire-numbers = Show wire numbers
note-import-numbers = In this file all wires of a potential have the same number. Number the wires by potential to keep those numbers. Otherwise each wire needs its own number.
toast-box-pin-part = The pins of a part's box are arranged in Parts, which is now open.
toast-box-pin-not-yours = The pins of this box belong to the part, and this is not your own part. Use Make my own from it, then Arrange… to change them.
toast-box-pin-side-full = This side of the box has no free point for another pin. Make the box larger or add the pin on another side.
toast-drawn-as-box = { $p0 } has no symbol and is drawn as a box with the Black box tool. Click the first corner, then the opposite corner.
toast-drawn-as-box-click = { $p0 } has no symbol and is drawn as a box sized to its pins. Click to place it. Drag the edges afterwards to resize it.
toast-accessory-left-off = Left { $p0 } off { $p1 }. The parts of the terminals still list it for the other strips.
notice-ip-not-placed = Not placed: { $p0 }

# FIXPT41: the drop on a connection point the IP tool cannot honour (an external point on a pin connects).
notice-ip-on-ip = Not placed: the interruption point { $p0 } is already here. Place the new one on a pin or a free grid point.
notice-supply-mark-refused = { $p1 } (supply mark { $p0 }, counted from the top)
notice-supply-one-terminal = { $p0 } and { $p1 } would both be at { $p2 }. Point at the free side of a terminal to give each mark its own terminal.
notice-supply-one-potential = { $p0 } and { $p1 } would be on one potential because { $p2 } and { $p3 } are already connected. Place them where each has its own potential.
notice-supply-other-mark = { $p0 } cannot come in at { $p1 } because { $p2 } already comes in there. Point at another terminal, or select that mark and choose Supply… to change it.
notice-supply-other-name = { $p0 } would come in at { $p1 }, which is on { $p2 }. This would connect two potentials. Bring { $p0 } in at a terminal that is not on { $p2 }. If it is the same conductor, name it { $p2 }.
notice-supply-other-type = { $p0 } comes in as { $p1 }, but { $p2 } at { $p3 } is { $p4 }. This would connect two conductors. Bring { $p0 } in at another terminal, or choose the correct conductor.
notice-supply-other-voltage = { $p0 } comes in with { $p1 }, but { $p2 } at { $p3 } has { $p4 }. One conductor cannot carry two voltages. Bring { $p0 } in at another terminal, or enter the correct voltage.
notice-ip-too-close = Not placed: too close to the interruption point { $p0 }. Keep the two { $p1 } grid steps ({ $p2 } mm) apart vertically, or hold Alt to place it anyway.
# A point placed free beside a pin without a wire, or on it with Alt, does not join it.
toast-ip-beside-pin = { $p0 } is next to { $p1 } but not connected to it. Place it on the pin, or draw a wire to it.

# A drop whose connection point lies on a junction or inside a wire, which it would not join.
notice-ip-on-wire = Not placed: the point would be on a wire without a connection to it. Place it on a pin or a free grid point.

# An arrow of EW's two forms on a drawn box's left or right side that would point into the box.
notice-ip-into-box-source = Not placed: the arrow of a source would be inside the box at { $p0 }. Make it a target, or hold Alt to place it next to the box and draw the wire.
notice-ip-into-box-target = Not placed: the arrow of a target would be inside the box at { $p0 }. Make it a source, or hold Alt to place it next to the box and draw the wire.

# H40 item 6: EW-CORE-052 in words: what is in the way (the existing source's page) and the way out.
notice-ip-second-source = Not placed: { $p0 } already has a source on page { $p1 }. Press { $p2 } for a target, or mark one source as the star.

# Cycle-40 review: the same, when `tool.ip_direction` has no key: the action by its title.
notice-ip-second-source-unbound = Not placed: { $p0 } already has a source on page { $p1 }. Use { $p2 } for a target, or mark one source as the star.
toast-strip-inserted = { $p0 ->
        [one] Inserted 1 terminal before { $p1 }
       *[other] Inserted { $p0 } terminals before { $p1 }
    }.
toast-strip-appended = { $p0 ->
        [one] Inserted 1 terminal at the end of { $p1 }
       *[other] Inserted { $p0 } terminals at the end of { $p1 }
    }.
toast-strip-moved = { $p0 ->
        [one] Moved { $p1 }
       *[other] Moved { $p0 } terminals of { $p1 }
    }.
toast-accessory-added = Added { $p0 } { $p1 } after { $p2 }.
toast-accessory-added-first = Added { $p0 } { $p1 } at the start of { $p2 }.
toast-accessory-moved = Moved { $p0 } after { $p1 }.
toast-accessory-moved-first = Moved { $p0 } to the start of { $p1 }.
toast-accessory-taken-again = { $p0 } is used on { $p1 } again.
toast-accessories-removed = { $p0 ->
        [one] Removed 1 accessory
       *[other] Removed { $p0 } accessories
    }.
toast-bridged-over = Bridged { $p0 } and { $p1 } of { $p2 }. The bridge passes over { $p3 }.
# The last sentence of a message that has said what was placed and connected: short, so that all of it shows.
toast-terminal-turned = Turned to face the first wire. { $p0 } is the { $p1 ->
        [field] field side
       *[other] cabinet side
    }.
toast-sides-swapped = { $p0 ->
        [one] Swapped the sides of 1 terminal. Its wires are now on the other clamp
       *[other] Swapped the sides of { $p0 } terminals. Their wires are now on the other clamp
    }.
toast-unbridged = { $p0 ->
        [one] Removed 1 terminal from { $p1 }
       *[other] Removed { $p0 } terminals from { $p1 }
    }.
toast-cores-swapped = Swapped cores { $p0 } and { $p1 } of { $p2 }.
announce-tool = { $p0 }: { $p1 }
announce-selected = { $p0 } selected
# One selected record's live description (tag, kind, folio; a wire's number, potential and ends; a page
# item's kind and text).
announce-device = { $p0 }, { $p1 }, folio { $p2 }
announce-device-unplaced = { $p0 }, { $p1 }
announce-device-connected = { $p0 }, { $p1 }, { $p2 }
announce-device-kind = Device
announce-cps = { $p0 ->
        [one] 1 connection point
       *[other] { $p0 } connection points
    }
announce-wires = { $p0 ->
        [one] 1 wire
       *[other] { $p0 } wires
    }
announce-wire = { $p0 }, { $p1 }, { $p2 } to { $p3 }
announce-wire-no-potential = { $p0 }, { $p1 } to { $p2 }
announce-wire-unnumbered = Unnumbered wire
announce-end-junction = a junction
announce-item = { $p0 }, { $p1 }
announce-item-graphic = Graphic
announce-item-free_text = Text
announce-item-wire_marker = Wire annotation
announce-item-cable_mark = Cable mark
announce-item-image = Image
announce-item-surface_view = Surface view
announce-item-unknown = Page item
# A junction, an interruption point and a structure box, and a wire end that is no junction.
announce-junction = Junction, folio { $p0 }, { $p1 }
announce-junction-unplaced = Junction, { $p0 }
announce-ip = Interruption point { $p0 }, folio { $p1 }
announce-ip-unplaced = Interruption point { $p0 }
announce-structure-box = Structure box { $p0 }
announce-structure-box-plain = Structure box
announce-on-folio = { $p0 }, folio { $p1 }
announce-end-point = a connection point
announce-end-unknown = an end from a newer file format
job-kind-dxf = DXF export
toast-export-dxf = Exported the DXF set, one file per page, to { $p0 }: { $p1 }, { $p2 } KiB.
# With it, where pages have such shapes: $p1 their numbers.
toast-export-dxf-whole = { $p0 ->
        [one] Page { $p1 } has shapes that a DXF cannot clip or make transparent. They are drawn whole and opaque
       *[other] Pages { $p1 } have shapes that a DXF cannot clip or make transparent. They are drawn whole and opaque
    }.

banner-gpu-init = The GPU canvas could not start ({ $p0 }). The canvas is drawn on the CPU.
banner-gpu-lost = The GPU canvas stopped ({ $p0 }). The canvas is drawn on the CPU until you restart the program.
banner-gpu-no-software-adapter = --no-gpu: no software adapter was found. The window uses { $p0 } and the canvas is drawn on the CPU.

# Banners and messages.
banner-recovery = This project has changes that were never saved, so it opened read-only. Open it again and choose Recover to get them back.
banner-locked-here = This project is already open on this computer, so it opened read-only here. Close it there and open it here again to edit it.
banner-locked-elsewhere = { $p0 } has this project open on { $p1 }, so it opened read-only here. Open it again once it is closed there.
banner-locked-in-use = This project is in use, so it opened read-only. Open it again later to edit it.
banner-locked-unsure = This project may be open somewhere else, so it opened read-only. Open it again to edit it here.
banner-read-only = This project is open read-only: { $p0 }.
# A read-only project whose damaged library copy a device uses.
banner-damaged-copy = This project is open read-only. The device { $p0 } uses a damaged library copy of part { $p1 } from { $p2 }. Update the copy from its library first.
banner-damaged-copy-unnamed = This project is open read-only. The device { $p0 } uses a damaged library copy of its part. Update the copy from the library first.
banner-damaged-copy-record = This project is open read-only because { $p0 } is damaged. Update the copy from its library first.
banner-damaged-copy-left-out = This project is open read-only because { $p0 } is damaged. Update the copy from its library, or use Save as to make a copy of the project without it.
# Two or more damaged copies that a Save As leaves out.
banner-damaged-copies-left-out = This project is open read-only because { $p0 } are damaged. Update the copies from their libraries, or use Save as to make a copy of the project without them.
# The same banners when no library on this computer holds a damaged copy: no update is offered.
banner-damaged-copy-unnamed-no-library = This project is open read-only. The device { $p0 } uses a damaged library copy of its part. The copy cannot be updated because no library on this computer contains the part.
banner-damaged-copy-record-no-library = This project is open read-only because { $p0 } is damaged. The copy cannot be updated because no library on this computer contains the original.
banner-damaged-copy-left-out-no-library = This project is open read-only because { $p0 } is damaged. No library on this computer contains the original. Use Save as to make a copy of the project without it.
banner-damaged-copies-left-out-no-library = This project is open read-only because { $p0 } are damaged. No library on this computer contains the originals. Use Save as to make a copy of the project without them.
banner-findings = { $p0 ->
        [one] 1 integrity finding was found when the project was opened
       *[other] { $p0 } integrity findings were found when the project was opened
    }.
banner-settings-bad = The settings file could not be read. The default settings are used and the old file was kept as { $p0 }.
banner-settings-write = The settings could not be saved.
banner-session-record-stopped = The recording of the session stopped because the file could not be written. Everything recorded before this is kept.
banner-dismiss = Dismiss
toast-save-as-left-out = Saved as { $p0 } without { $p1 }, which is damaged.
toast-save-as-left-out-many = Saved as { $p0 } without { $p1 }, which are damaged.
toast-damaged-copies-updated = Updated from library: { $p0 }.
toast-damaged-copies-not-updated = Updated from library: { $p0 }. Not updated, because no library on this computer has a readable version: { $p1 }.
toast-saved-unreleased-format = Saved in a format that is not released yet. Released versions of ElektraWatt open this project read-only.
banner-no-file-dialog = The file dialog is not available because the xdg-desktop-portal service is not running. Start the portal for your desktop (for example xdg-desktop-portal-gtk or -kde) or open the project as a command-line argument.

# Part 2: banners and errors.
banner-sample = This is the sample project. It is open read-only. Use Save as to make your own copy.
banner-tutorial-copy = A fresh copy of the sample project was made for the tutorials.
banner-imported = Imported { $p0 }: { $p1 }, { $p2 }, { $p3 } in the migration report.
banner-import-no-content = The starter library was not found. Symbols used in the project may be missing.
banner-import-map = { $p0 } next to the file was read ({ $p1 }). The migration report shows what each row was linked to.
banner-journal-discarded = The unsaved changes of the earlier session were discarded. The project is open for editing.
banner-workspace-bad = The workspace file { $p0 } could not be read. The built-in layout is used and the file was not changed.
banner-workspace-write = The workspace file could not be saved.
banner-wizard-done = The company standard was written to { $p0 }. New projects start from it.
toast-set = Set { $p0 } on { $p1 } { $p2 }.
# A measure typed once for several things of one face: $p0 the row ("centre Y"), $p1 the things ("4 devices, 3 cable glands").
toast-set-things = Set { $p0 } on { $p1 }.
# A Properties card left without Apply (another selection): $p0 the command's title.
toast-preview-left = The preview of { $p0 } was closed without Apply. Nothing was changed.
toast-tag-proposal = Tag { $p0 }: counter { $p1 } was assigned by online numbering.
toast-joined = Joined { $p0 } ({ $p1 }) at { $p2 }.
toast-joined-dropped = { $p0 }; { $p1 }.

# The strip takes its tag with its first terminal; the example is the tag it would take on the page on
# show (`-no-example` off a schematic page).
toast-strip-new = New terminal strip. It gets its tag when you place the first terminal, for example { $p0 }. Use Draw ▸ Terminal… to place terminals.

# A tag given in the New terminal strip form is the strip's from the start.
toast-strip-new-tagged = New terminal strip { $p0 }. Use Draw ▸ Terminal… to place terminals.
toast-strip-new-no-example = New terminal strip. It gets its tag when you place the first terminal. Use Draw ▸ Terminal… to place terminals.
# A terminal chosen in the device browser of a project without strips goes on a new strip.
toast-strip-new-for-terminal = The terminal goes on a new terminal strip. Click to place it.
toast-export-pdf = Exported { $p0 }: { $p1 }, { $p2 } KiB, in { $p3 }.

# Before what an export wrote, where a file of its name, or an earlier DXF set, stood there.
toast-export-replaced = { $p0 ->
        [one] Earlier file of this name replaced
       *[other] Earlier files of these names replaced
    }.
toast-structure-new = Created { $p0 } { $p1 }.
toast-structure-merged = Merged { $p0 } into { $p1 }.
toast-layout-relocated = Moved the layout of { $p0 } to { $p1 }.
toast-external-ref-new = Created the external reference { $p0 }. Use the Interruption point tool to link an external point to it by this label.
toast-ip-deleted-wire = Deleted the interruption point { $p0 } and the wire connected to it.
toast-ip-deleted-wires = Deleted the interruption point { $p0 } and the { $p1 } wires connected to it.
toast-ips-deleted-wire = Deleted the interruption points { $p0 } and the wire connected to them.
toast-ips-deleted-wires = Deleted the interruption points { $p0 } and the { $p1 } wires connected to them.
# A pasted interruption point keeps its name, so it continues the points of that name.
toast-paste-ip-continues = The pasted interruption point { $p0 } keeps its name and continues { $p0 } at { $p1 }.
toast-paste-fitted = { $p0 ->
        [one] The pasted items were aligned to the { $p1 } grid of this page. One item was moved and the wires were redrawn. Undo reverses everything in one step
       *[other] The pasted items were aligned to the { $p1 } grid of this page. { $p0 } items were moved and their wires were redrawn. Undo reverses everything in one step
    }.
toast-page-grid-set = Page { $p0 } now has the { $p1 } grid.
toast-page-grid-fitted-none = Page { $p0 } now has the { $p1 } grid. All items were already on the grid and the wires were redrawn. Undo reverses everything in one step.
toast-page-grid-fitted = Page { $p0 } now has the { $p1 } grid. { $p2 } items were moved onto the grid and the wires were redrawn. Undo reverses everything in one step.
toast-wires-unrouted = { $p0 ->
        [one] No route was found for one wire. It is drawn as a thin dashed line. Move the items apart and choose Route
       *[other] No route was found for { $p0 } wires. They are drawn as thin dashed lines. Move the items apart and choose Route
    }.

# A delete that leaves a device without a symbol keeps the device; the toast says where it stays.
toast-device-unplaced = { $p0 } no longer has a symbol on a page. It is still in the Devices navigator and the parts list.
toast-device-unplaced-no-part = { $p0 } no longer has a symbol on a page. It is still in the Devices navigator.
toast-deleted-wires = { $p0 ->
        [one] 1 wire connected to the deleted symbols was also deleted
       *[other] { $p0 } wires connected to the deleted symbols were also deleted
    }.
toast-cut = { $p1 } cut. { $p0 ->
        [one] It moves
       *[other] They move
    } when you paste.
toast-cut-moved = Moved { $p0 } to { $p1 }.
toast-terminals-removed = { $p0 ->
        [one] { $p1 } is removed from its strip and the project
       *[other] { $p1 } are removed from their strip and the project
    }.
toast-terminals-removed-parts = { $p0 ->
        [one] The part { $p1 } went with it
       *[other] The parts went with them: { $p1 }
    }.
toast-terminals-removed-bridge = The bridge over { $p0 } is gone.
toast-terminals-removed-bridge-left = The bridge over { $p0 } now joins { $p1 }.
toast-terminals-undrawn = { $p0 ->
        [one] 1 terminal is no longer drawn. It is still in the project and the lists
       *[other] { $p0 } terminals are no longer drawn. They are still in the project and the lists
    }.
toast-cables-connect-nothing = { $p0 ->
        [one] { $p1 } is no longer connected to anything. It is still in the project and the lists
       *[other] { $p1 } are no longer connected to anything. They are still in the project and the lists
    }.
toast-devices-unplaced = { $p0 } no longer have a symbol on a page. They are still in the Devices navigator and the parts list.
toast-devices-unplaced-no-part = { $p0 } no longer have a symbol on a page. They are still in the Devices navigator.
toast-device-retagged = { $p0 } (now { $p1 })
toast-placed-connected = { $p0 ->
        [one] { $p1 } and connected { $p3 } to { $p4 }
       *[other] { $p1 } and connected { $p2 }: { $p3 } to { $p4 } and { $p5 } more
    }.
toast-place-without-wires = Alt+Click or { $p0 } places without connecting.
toast-screwed-in = { $p0 } tubes removed. Each device is now screwed directly into its port.
toast-turned-round = { $p0 } was turned round. The ports were swapped and no lines were moved.
toast-placed = Placed { $p0 } at { $p1 }.
toast-placed-no-cell = Placed { $p0 }.
toast-one-symbol = { $p0 } is drawn as one symbol.
toast-one-symbol-many = { $p0 } devices are drawn as one symbol each.
toast-retagged = { $p0 }: the tag of a device comes from the page with its own box, not from a bus page.
toast-place-retagged = { $p0 }: a tag follows the page its device is drawn on.
toast-terminals-to-strip = { $p0 ->
        [one] { $p1 } is now { $p2 }
       *[other] { $p1 } are now { $p2 }
    }.
toast-strip-tag-follows = Strip { $p0 } is now { $p1 }: its first terminal is on another page.
toast-paste-notices = Paste: { $p0 }.
note-list-more = { $p0 } more
toast-paste-moved-terminals = Moved { $p0 } terminals of { $p1 } to { $p2 }.
toast-paste-moved-terminal = Moved 1 terminal of { $p1 } to { $p2 }.
toast-paste-moved = Moved { $p0 } symbols to { $p2 }.
toast-paste-moved-symbol = Moved 1 symbol to { $p2 }.
toast-placed-in-wire = { $p0 } and inserted into the wire at that point.
toast-placed-in-tube = { $p0 } and inserted into the tube at that point.
# The end of the toast of a terminal placed where a terminal of its strip stands ({0} the strip, {1} the grid steps).
toast-placed-moved = { $p1 } grid steps to the right because { $p0 } already has a terminal at the click point.
toast-placed-moved-down = { $p1 } grid steps down because { $p0 } already has a terminal at the click point.
# After the first cable that took the cores of its part, named in a sentence of its own.
toast-more-cables-cored = { $p0 ->
        [one] 1 more cable takes the cores of its part
       *[other] { $p0 } more cables take the cores of their part
    }.
# After the first few pins that stand on a pin of another symbol, each named in a sentence of its own.
toast-more-pins-on-one-point = { $p0 ->
        [one] 1 more pin is on another pin in the same way
       *[other] { $p0 } more pins are on other pins in the same way
    }.
# A placement's result ({0}) and where and why a terminal left the click point ({1}), each without its full stop.
toast-placed-and-moved = { $p0 }, { $p1 }.

# FIXPT41: an interruption point dropped on a pin ({3} the key of `canvas.activate_alt`).
toast-ip-connected = Placed { $p0 } on { $p1 }. Alt+Click or { $p2 } places it free.
toast-ip-external-connected = Placed the external point { $p0 } on { $p1 }. Alt+Click or { $p2 } places it free.
toast-ip-placed-source = { $p0 } at { $p1 } continues at { $p2 }.
toast-ip-placed-source-no-cell = { $p0 } continues at { $p2 }.
toast-ip-placed-source-lone = { $p0 } at { $p1 } has no target yet. Place one where the potential arrives.
toast-ip-placed-source-lone-no-cell = { $p0 } has no target yet. Place one.
toast-ip-placed-target = { $p0 } at { $p1 } continues from { $p2 }.
toast-ip-placed-target-no-cell = { $p0 } continues from { $p2 }.
toast-ip-placed-target-lone = { $p0 } at { $p1 } has no source yet. Right-click it for Mark incoming supply…, or place one where the potential leaves.
toast-ip-placed-target-lone-no-cell = { $p0 } has no source yet. Right-click it for Mark incoming supply…, or place one.
toast-undo = Undo
toast-close = Close
# A toast that says again what the visible toast of its key says, with the times in a row (it ran again).
note-said-again = { $p0 } ({ $p1 }×)

# The jobs, the notifications and the recovery dialog.
toast-open = Open
# Open of an export that wrote several files: $p0 the file it opens.
toast-open-file = Open { $p0 }
toast-export-cancelled = Export cancelled. No file was written.
toast-export-failed = Export failed: { $p0 }.
toast-export-internal = Export failed: an internal error.
toast-recovered = { $p0 ->
        [one] Recovered 1 change. Save to keep it
       *[other] Recovered { $p0 } changes. Save to keep them
    }.

# The counted outcomes.
toast-bridged = { $p0 ->
        [one] Added 1 bridge between { $p1 } terminals
       *[other] Added { $p0 } bridges between { $p1 } terminals
    }.
toast-check-door-closes = The door of { $p0 } closes freely. Nothing behind it touches the closed door.
toast-check-door-clear-by = The door of { $p0 } closes freely. The clearance behind the closed door is at least { $p1 } mm.
toast-check = Check: { $p0 }.
toast-marker-count = { $p0 ->
        [one] 1 wire has an annotation
       *[other] { $p0 } wires have an annotation
    }.
job-kind-pdf = PDF export
job-kind-print = Print set
toast-print-printed = Sent { $p0 } to the printer.
toast-print-opened = Opened { $p0 } in your PDF viewer.
toast-print-fallback-printer = Printing through the print dialog failed, so { $p0 } was sent to the default printer.
toast-print-fallback-viewer = Printing could not start, so { $p0 } was opened in your PDF viewer. Print it from there.
toast-print-failed = Printing failed: { $p0 }. Export a PDF and print it from your PDF viewer.
# Why a print failed ($p0 of toast-print-failed), each kind of the platform's print error: a program by its name
# (lp, xdg-open), a page by its label, a printer by its name; the system's reason by the job-cause texts.
print-cause-lp-missing = the CUPS command lp is not installed
print-cause-printer-with-viewer = the printer must be selected in the PDF viewer
print-cause-not-installed = { $p0 } is not installed
print-cause-spawn = { $p0 } could not be started: { $p1 }
print-cause-stopped = printing stopped unexpectedly
print-cause-not-opened = the system could not open the print file (system response: { $p0 })
print-cause-exit = { $p0 } ended with exit code { $p1 }
print-cause-killed = { $p0 } was ended by the system
# $p0 how the program ended (print-cause-exit or -killed), $p1 what the program itself wrote, in its own words.
print-cause-said = { $p0 } and wrote “{ $p1 }”
print-cause-io = the print file could not be written: { $p0 }
print-cause-cancelled = you cancelled the print
print-cause-portal = the system's print dialog could not be used
print-cause-no-program = there is no program on this system that can open a PDF file
# $p0 the step that failed (a print-step text), $p1 the system's reason (a print-os text).
print-cause-step = { $p0 }: { $p1 }
# The system's reason for a failed step of a print through Windows, of the kinds that say something about a printer.
print-os-denied = access was denied
print-os-memory = the system has too little memory
print-step-dialog = the Windows print dialog could not be shown
print-step-no-printer = the Windows print dialog did not return a printer
print-step-open = the printer { $p0 } could not be opened
print-step-start-doc = the printer did not start the document
print-step-paper = the printer did not accept the paper of page { $p0 }
print-step-resolution = the printer does not report a resolution
print-step-start-page = the printer did not start page { $p0 }
# $p1 × $p2 the size in pixels the page would have at the printer's resolution.
print-step-render = page { $p0 } could not be drawn at { $p1 } × { $p2 } pixels
print-step-band = the printer did not accept page { $p0 }
print-step-end-page = the printer did not finish page { $p0 }
print-step-end-doc = the printer did not finish the document
toast-print-cancel-late-printer = { $p0 } was already at the printer when you cancelled. Cancel it in the print queue of the system.
toast-print-cancel-late-viewer = { $p0 } was already open in your PDF viewer when you cancelled. Close it there.
job-cause-internal = an internal error
job-cause-check-folder = { $p0 }. Check that the folder is writable and the file is not open in another program.
job-phase-building = building pages
job-phase-drawing = drawing pages
job-phase-writing = writing the file
job-as-of = as of rev { $p0 }
job-progress = page { $p0 } of { $p1 }
job-elapsed = { $p0 } s
job-cancel = Cancel
job-done = { $p0 ->
        [one] 1 page, { $p1 } KiB
       *[other] { $p0 } pages, { $p1 } KiB
    }
job-now = exported rev { $p0 }. The project is now at rev { $p1 }.
job-cancelled = cancelled. No file was written.
job-failed = failed: { $p0 }
notifications-title = Notifications
notifications-empty = No notifications
recovery-title = Recover unsaved changes?
recovery-text = ElektraWatt stopped before the last changes to { $p0 } were saved.
recovery-count = Unsaved changes: { $p0 }
recovery-last-change = Last change: { $p0 }
recovery-last-change-utc = { $p0 } UTC
elapsed-just-now = just now
elapsed-minutes = { $p0 ->
        [one] 1 minute ago
       *[other] { $p0 } minutes ago
    }
elapsed-hours = { $p0 ->
        [one] 1 hour ago
       *[other] { $p0 } hours ago
    }
elapsed-days = { $p0 ->
        [one] 1 day ago
       *[other] { $p0 } days ago
    }
recovery-moved = The project has changed on disk since then.
recovery-discard = Discard…
recovery-failed-moved = the same data was also changed in the project on disk. Use the merge panel to recover the changes.
recovery-failed-replay = the unsaved changes could not be applied to the project
recovery-failed-in-use = the project is now open somewhere else
recovery-failed = Recovery failed: { $p0 }
edit-here-title = Edit this project here?
edit-here-text = { $p0 } may still be open somewhere else. If you edit it here, it can no longer be saved there.
edit-here-button = Edit here
edit-here-last-seen = Last in use on { $p0 } by { $p1 }, { $p2 }
edit-here-last-seen-no-record = Last in use { $p0 }
toast-dismiss = Dismiss
toast-name = Notification
announce-copied = Copied { $p0 }
toast-copied = Copied { $p0 }. Use { $p1 } to paste it, then click to place the copy.
toast-paste-cut-elsewhere = Pasted as a copy. The originals are still in their project.
toast-not-copied = Not copied: { $p0 }.
not-copied-bonds = { $p0 ->
        [one] 1 bond
       *[other] { $p0 } bonds
    }
not-copied-bridges = { $p0 ->
        [one] 1 bridge
       *[other] { $p0 } bridges
    }
not-copied-cables = { $p0 ->
        [one] 1 cable
       *[other] { $p0 } cables
    }
not-copied-images = { $p0 ->
        [one] 1 image
       *[other] { $p0 } images
    }
not-copied-annotations = { $p0 ->
        [one] 1 wire annotation
       *[other] { $p0 } wire annotations
    }
banner-paste-refused = Not pasted: { $p0 }
notices-title = Third-party notices
notices-generated-missing = The notices of the Rust crates are generated for every release (THIRD-PARTY-NOTICES.txt next to the application). They are not included in this build.
toast-valve-added = Added { $p0 } at position { $p1 } of { $p2 }. Click to place its symbol.
toast-valve-seated = Added { $p0 } at position { $p1 } of { $p2 }, in its cell.
toast-seat-valve = { $p0 } is now the valve at position { $p1 } of { $p2 }.
toast-seat-plate = { $p0 } is now a supply plate of { $p1 }.
toast-seat-full = The valve terminal has no free valve position. { $p0 } remains a separate valve.
toast-seat-own = { $p0 } cannot be used on a valve terminal. It has its own coil to wire, or it is not a valve. It remains a separate device.
toast-position-held = Position { $p0 } of { $p1 } is occupied by { $p2 }. Choose Swap to swap the two.
toast-solenoid-draw = Click where solenoid { $p0 } of { $p1 } goes on page { $p2 }.
toast-sensor-draw = Click where sensor { $p0 } goes on page { $p1 }.
toast-sensor-plugged = Plugged { $p0 } into { $p1 }.
toast-sensors-plugged = Plugged: { $p0 }.
toast-sensors-unmounted = { $p0 } is no longer mounted on an actuator. The sensor and its wires are kept.
toast-zoom-way-back = Zoomed in far. Use { $p0 }, or Fit page at the lower right of the page, to show the whole page again.
toast-plug-draw = Click where the plug of { $p0 } goes on page { $p1 }.

# The words say what to do.
toast-bind-off-card = { $p0 } is not on the module { $p1 }. Wire { $p0 } to a pin of { $p1 } first.
toast-bind-off-card-untagged = The connection point is not on the module { $p0 }. Choose a pin of the module, or the coil of a valve on it.
toast-bind-module-undrawn = { $p0 } is not on a schematic page yet. Right-click { $p0 } in the PLC panel and choose Place here on a schematic page. Then drop the channel on the pin.
toast-bind-wired-pins = { $p0 } is wired to { $p2 } pins of { $p1 } ({ $p3 }). Drop the channel on the correct pin of the module.
toast-bind-no-position = { $p0 } cannot be placed on the valve terminal { $p1 }. No valve position is free, or { $p0 } is on another assembly.
toast-bind-done = Bound { $p0 } to { $p1 }.
toast-bind-wired = Bound { $p0 } to { $p1 }, where { $p2 } is wired.
toast-bind-attached = Attached { $p0 } to { $p1 } at position { $p2 } and bound { $p3 } to { $p4 }.
toast-cards-attached = Attached { $p0 } to { $p1 }.
toast-card-waits = { $p0 } has no station yet. Drag it onto the station in the PLC panel, or right-click it there under Modules without a station and choose Attach to.
toast-card-waits-cpu = { $p0 } has no station yet. Use New station… to create one. The module is then placed in its rack.
toast-plc-export = Exported { $p0 }: { $p1 }, { $p2 }, { $p3 }, { $p4 }.
toast-plc-import = Imported { $p0 }.
toast-medium-shared = The circuits of { $p0 } now have { $p1 }.
toast-medium-own = { $p0 } now has its own medium: { $p1 }.
note-action-medium-own = New medium for { $p0 }
toast-medium-new = Added the medium { $p0 }.
toast-line-medium = The tube now carries { $p0 }.
toast-fluid-settings = The default tube is now { $p0 }. It is used for every tube without its own tube part.
toast-fluid-settings-no-size = The project no longer has a default tube size. Each tube uses the size of its medium or its own size.
toast-leakage = Leakage allowance { $p0 } %. It is included in the total of every supply.
toast-load-warning = Warning above a load share of { $p1 } %. { $p0 ->
        [0] No cylinder is above it
        [one] 1 cylinder is above it
       *[other] { $p0 } cylinders are above it
    }.

# A channel the bind unbound (FR-PLC-005), appended to the bind's toast.
toast-bind-displaced = { $p0 } was bound there and is now unbound.
job-kind-table = Table export
job-kind-import = Drawing import
job-kind-read = Read import file
job-done-table = { $p0 } KiB
job-kind-package = Package
job-done-package = { $p0 ->
        [one] 1 file
       *[other] { $p0 } files
    }
toast-package-draft = { $p0 ->
        [one] Wrote the draft package { $p1 }: 1 file
       *[other] Wrote the draft package { $p1 }: { $p0 } files
    }.
toast-package = { $p0 ->
        [one] Wrote the package { $p1 }: 1 file
       *[other] Wrote the package { $p1 }: { $p0 } files
    }.
toast-export-table = Exported { $p0 }: { $p1 } KiB, in { $p2 }.

toast-table-imported = { $p0 ->
        [one] Imported 1 changed cell from { $p1 }
       *[other] Imported { $p0 } changed cells from { $p1 }
    }.
# The toast of one cell, the refusal with several tables shown and none focused, and the link preview's line
# when `nav.follow` has no key (the command by its menu path, as the menu table holds it).
toast-check-qualified = Check · { $p1 }: { $p0 }.
toast-section-new = Created section { $p0 } { $p1 }, pages { $p2 } to { $p3 }. New pages with a number in that range are added to it.
toast-page-new-section = Created page { $p0 }: { $p1 }.
history-header = { $p0 ->
        [one] { $p0 } step · cursor at { $p1 }
       *[other] { $p0 } steps · cursor at { $p1 }
    }

# One step in the singular.
history-empty = Nothing to undo yet
history-not-undoable = not undoable
history-changes-title = Changes of step { $p0 }
history-redo = undone
# The text protocol's answer to a step that changed the project: the step's title and its pages.
history-changed-on = { $p0 } on { $p1 }
# A list shortened to its first items: {0} the items named, {1} how many more there are.
list-and-more = { $p0 } and { $p1 } more
# What an Undo or a Redo took back or did again, and where.
history-undone = Undone: { $p0 }
history-redone = Redone: { $p0 }
note-action-go-to-page = Go to page
note-action-show-messages = Show messages
note-action-wheel-scrolls = Wheel scrolls the page
note-action-route-his = Route these too…
note-action-use-now = Use it now
note-action-use-for = Use it for { $p0 }…
history-redo-to = Redo to here
# An entry's origin in words.
history-origin-gui = manually
history-origin-from = from { $p0 }
history-origin-external = changed on disk
history-origin-import = import
history-origin-merge = merge
history-origin-fix = quick fix { $p0 }
toast-pages-copied = { $p0 ->
        [one] Copied 1 page: { $p1 }
       *[other] Copied { $p0 } pages: { $p1 }
    }.
toast-copy-notices = Copy: { $p0 }.
history-header-kept = oldest kept: step { $p0 } · { $p1 } MB of { $p2 } MB
note-macro-saved = Saved { $p0 } { $p1 } into { $p2 }
announce-variable = { $p0 } is a variable of the next macro
toast-part-new = Added part { $p0 } to the project.
toast-part-new-library = Added part { $p0 } to the project and to { $p1 }.
toast-part-new-library-with = Added part { $p0 } to the project, and to { $p1 } together with { $p2 }.
toast-part-kept = Saved { $p0 } in My parts.
toast-part-kept-with = Saved { $p0 } in My parts together with { $p1 }.
toast-part-kept-newer = There is a newer { $p0 } in My parts. This project now uses that version: { $p1 }.
toast-part-kept-there = { $p0 } was already in My parts. This project now uses that version: { $p1 }.
toast-part-chosen = { $p0 } now has { $p1 }.
toast-accessory-part-chosen = Replaced { $p0 } with { $p1 }.
toast-part-chosen-many = { $p0 } now have { $p1 }.
toast-part-used-for = { $p0 } is now used for { $p1 }.
toast-part-taken-off = Removed { $p0 }.
toast-part-taken-off-many = Removed { $p0 }.
toast-place-contact = Place contact
toast-part-removed = Part removed.
banner-keymap-refused = The keymap file is not valid: { $p0 }. The { $p1 } preset is used and the file was kept as { $p2 }.
banner-keymap-write = The keymap could not be saved.
banner-keymap-unread = The keymap file could not be read ({ $p0 }). The { $p1 } preset is used and the file was not changed.
banner-keymap-refused-kept = The keymap file is not valid: { $p0 }. The { $p1 } preset is used. The file was not changed because no backup copy could be made.
banner-keymap-kept = The keymap applies until you close the program, but it was not saved. The file keymap.toml was not changed.
toast-revision-approved = Approved and saved revision { $p0 }.
toast-revision-released = Released revision { $p0 } as { $p1 }.
toast-revision-withdrawn = Withdrew revision { $p0 }.
toast-revision-author = The { $p1 } is now the author of { $p0 }.
toast-revision-discarded = Discarded the incomplete release of { $p0 }.
toast-release-troubles = The release was completed with warnings ({ $p0 }). See Messages.
toast-bus-line-no-cable = Bus line drawn. It has no cable yet.
note-action-choose-cable = Choose cable…
note-action-show-all = Show all
note-action-choose-bridge-part = Choose bridge part…
toast-locate-devices = Set the location of { $p0 } to { $p1 }. The devices to drag onto the plate are listed in Unplaced devices.
toast-legend-tags = Legend added. The devices show their tags, not the numbers in the legend.
toast-devices-location = { $p0 ->
        [one] Set the location of the device to { $p1 }
       *[other] Set the location of { $p0 } devices to { $p1 }
    }.
toast-auto-fill = Placed { $p0 } on { $p1 }.
toast-gland-face-full = This face is full. The new glands are in the edge margin. Move them, or use another face.
toast-auto-fill-left = Placed { $p0 } on { $p1 }, { $p2 }.
# Project ▸ Enclosure…'s toast: the part's words and the location (+K1).
toast-enclosure-new = Created the enclosure { $p0 } at { $p1 }.
toast-enclosure-new-shown = Created the enclosure { $p0 } at { $p1 }. The mounting plate is shown on the page.
toast-enclosure-drawn = Drew { $p0 } of { $p1 } on page { $p2 }.
toast-enclosure-new-page = Created the enclosure { $p0 } at { $p1 } and drew it on the new panel layout page { $p2 }.
toast-convert = Convert to connection
toast-show-block = Show report block
note-action-select-unlisted = Select them
note-action-connect = Connect
note-action-remove-undrawn = { $p0 ->
        [one] Remove it from the project
       *[other] Remove them from the project
    }
note-action-keep-tag = Keep { $p0 }
note-action-keep-tags = Keep the old tags
toast-connect-offer = { $p0 } is opposite { $p1 } but was not connected because of the distance or other wires in between. Use Connect to draw the wire.
toast-show-changes = Show changes
toast-external = External change applied: { $p0 }.
toast-external-folios = External change applied: { $p0 } on folios { $p1 }.
toast-external-folio = External change applied: { $p0 } on folio { $p1 }.
toast-external-git = {" "}(git { $p0 })
banner-external-collisions = The project was changed on disk, and the change conflicts with your edits. Before you can save, choose your version or the version on disk for each field.
banner-external-unreadable = The project on disk was changed and cannot be read. Your edits are kept. Save a copy, or wait until the files on disk are complete.
banner-external-choose = Choose…
toast-external-kept = Your version was kept: { $p0 }.
toast-external-same = The change on disk is the same as your version. There is nothing to apply.
banner-older-format = This project is in an older format. It is converted when you save it.
banner-cloud = This project is in a cloud-synced folder ({ $p0 }). Two people can open it at the same time before the folder is synced. Use git or a network share for teams.
banner-cloud-other = This project is in a cloud-synced folder. Two people can open it at the same time before the folder is synced. Use git or a network share for teams.
toast-ewz = Exported { $p0 }.
toast-ewz-unsaved = Exported { $p0 } as last saved. The unsaved changes are not included.
toast-git-setup = Merge driver set up.
banner-reimported = Re-imported { $p0 }.

# The banner while the import job runs.
banner-importing = Importing { $p0 }…
toast-cable-new = Created cable { $p0 } with { $p1 }.
toast-cable-new-cores = { $p0 ->
        [one] 1 core
       *[other] { $p0 } cores
    }
toast-cores-connected = Wires connected to the cores of { $p1 }: { $p0 }.
toast-cable-wires = Created cable { $p0 } from { $p1 }.
toast-cable-wires-changed = Cable { $p0 } now contains { $p1 }.
toast-bus-cable = Cable { $p0 } carries { $p1 }.
toast-cable-deleted = Deleted cable { $p0 }. The wires are kept.
toast-report-block-new = Added the report block { $p0 } from page { $p1 }.
toast-report-block-empty = Added the report block { $p0 } at page { $p1 }. { $p2 } It is not printed until it has rows.
toast-wire-standard-cover = Added the wire colour and size table on the cover page.
toast-wire-standard-held-cover = The wire colour and size table is on the cover page.
toast-wire-standard-held-page = The wire colour and size table is on page { $p0 }.
toast-report-block-had = Added the report block { $p0 } from page { $p1 }. The set already had one on page { $p2 }. Go to that one, or undo this one.
toast-parts-unlisted = { $p0 ->
        [one] 1 device has no part and is not in the parts list. Select it and use Edit ▸ Choose part…. If the type is not known yet, use Type not known yet… to list it by a description
       *[other] { $p0 } devices have no part and are not in the parts list. Select them and use Edit ▸ Choose part…. If the type is not known yet, use Type not known yet… to list them by a description
    }.
toast-parts-list-opened = Opened the parts list of the set on page { $p0 }. Use Report… on the Output tab to add another list.
toast-list-opened = Opened the { $p0 } on page { $p1 }.
toast-order-numbers-lacking = { $p0 } of the { $p1 } parts have no order number. The cell is empty in the list. Order these parts by their part number.
toast-rework-written = Wrote the rework list to { $p0 }.
toast-revision-opened = This change opens revision { $p0 }. { $p1 } stays as released.
toast-list-written = Wrote the list to { $p0 }.
toast-keymap-written = Wrote the keymap to { $p0 }.
toast-labels-written = { $p0 ->
        [one] Wrote 1 label file to { $p1 }
       *[other] Wrote { $p0 } label files to { $p1 }
    }.
toast-label-columns = The label files use the selected columns and layout.
toast-back-to-editor = Back to the drawing
toast-route-done = { $p0 ->
        [one] Routed 1 wire: { $p1 }
       *[other] Routed { $p0 } wires: { $p1 }
    }.
toast-route-applied = { $p0 ->
        [one] Routed 1 wire on { $p1 }
       *[other] Routed { $p0 } wires on { $p1 }
    }.
toast-route-nothing = Nothing to route. No better route was found for any wire.
toast-wire-error = The wire causes an error: { $p0 }.
toast-wire-to-give = Still required: { $p0 }.
toast-route-done-selected = { $p0 ->
        [one] Routed 1 selected wire: { $p1 }
       *[other] Routed { $p0 } selected wires: { $p1 }
    }.
toast-route-nothing-selected = { $p0 ->
        [one] Nothing to route in the selected item. No better route was found
       *[other] Nothing to route in the { $p0 } selected items. No better route was found
    }.
toast-route-kept = { $p0 ->
        [one] Nothing changed. 1 wire keeps its current route
       *[other] Nothing changed. { $p0 } wires keep their current routes
    }.
toast-lists-frame = All lists in the project, including the table of contents, are now printed on { $p0 }. The frames of the drawn pages and the section dividers were not changed.
toast-drawing-imported = Imported { $p0 } as page { $p1 }.
toast-underlay-placed = Placed { $p0 } under page { $p1 }.
# After either, where the drawing's import found something.
toast-import-findings = { $p0 ->
        [one] 1 finding is in the migration report
       *[other] { $p0 } findings are in the migration report
    }.
toast-parts-set-saved = { $p0 } saved to My parts: { $p1 } new, { $p2 } changed.
toast-parts-set-saved-files = Saved to My parts from { $p0 }: { $p1 } new, { $p2 } changed.
toast-parts-set-saved-map-not = { $p0 } saved to My parts: { $p1 } new, { $p2 } changed. The column mapping was not saved ({ $p3 }). You need to map the columns again for the next table of this source.
toast-parts-map-left-out = The column mapping saved for { $p0 } leaves out a column: { $p1 }.
toast-eplan-report-imported = Imported { $p0 } as a new project: { $p1 }, { $p2 } in the migration report.
# The project changed while a report was read, and Cancel kept it.
toast-report-read-dropped = The report was not imported because the project was changed during the import. The project stays open. Import the report again to create a project from it.
toast-plc-freeze = Froze { $p0 } of { $p1 }. Spare channels keep their automatic addresses.
toast-plc-readdress = Re-addressed: { $p0 } moved.
toast-wires-renumbered = { $p0 ->
        [0] No wire number changed
        [one] Renumbered 1 wire
       *[other] Renumbered { $p0 } wires
    }.
toast-devices-renumbered = { $p0 ->
        [0] No tag changed
        [one] Renumbered 1 device
       *[other] Renumbered { $p0 } devices
    }.
toast-placed-positions-empty = { $p0 }: { $p1 } positions, all empty.
toast-placed-positions = { $p0 }: { $p1 } positions, { $p2 } of them empty.
toast-terminal-undrawn = The valve terminal { $p0 } in this project is not drawn on a fluid page yet. Use Fluid ▸ Place ▸ Valve terminal… to draw it here.
toast-terminal-draw = Click where { $p0 } goes on page { $p1 }. All positions are drawn, with the valves in their cells.
toast-terminal-valves-drawn = The valves of { $p0 } are drawn in the cells, with the supply ports 1, 3 and 5 at the left end.
toast-fluid-page-made = Created fluid page { $p0 } for it.
toast-card-joined = Placed { $p0 } in slot { $p2 } of { $p1 }.
toast-station-on-bus-page = { $p0 } is drawn on this bus page. Use Station view… to fill the slots.
toast-positions-filled = { $p0 ->
        [one] Filled position { $p1 } of { $p3 }
       *[other] Filled positions { $p1 } to { $p2 } of { $p3 }
    }.
toast-positions-blanked = { $p0 ->
        [one] Put a blanking plate on position { $p1 } of { $p3 }
       *[other] Put blanking plates on positions { $p1 } to { $p2 } of { $p3 }
    }.
toast-positions-emptied = { $p0 ->
        [one] Emptied position { $p1 } of { $p3 }
       *[other] Emptied positions { $p1 } to { $p2 } of { $p3 }
    }.
toast-positions-state = { $p0 ->
        [one] Set the state of position { $p1 } of { $p3 }
       *[other] Set the state of positions { $p1 } to { $p2 } of { $p3 }
    }.
toast-positions-set = { $p0 ->
        [one] Set position { $p1 } of { $p3 }
       *[other] Set positions { $p1 } to { $p2 } of { $p3 }
    }.
toast-lines-left-out = { $p0 ->
        [one] 1 line was left out
       *[other] { $p0 } lines were left out
    }.
toast-show-folder = Show in folder
toast-tutorial-here = The tutorial's practice project is under Tutorials in your projects folder.
toast-tutorial-second-window = The tutorial's practice project is under Tutorials in your projects folder. It opens in a second window. Your project stays open here.
banner-second-window-failed = The second window did not open. Open the practice project with File ▸ Open recent.
toast-layout-overruns = At 1:{ $p0 } the layout is larger than the drawing area of the frame. Use Fit the layout to the sheet to draw it centred at 1:{ $p1 }.
toast-legend-own-page = The legend does not fit next to the layout and was placed on a separate page: { $p0 }.
toast-legend-moved = The legend is now on a separate page: { $p0 }.
toast-kept-in-place = { $p0 ->
        [one] Kept in place: { $p1 }. Arrange and route arranges the other symbols around it. You can still move it yourself
       *[other] Kept in place: { $p1 }. Arrange and route arranges the other symbols around them. You can still move them yourself
    }.
toast-let-go = No longer kept in place: { $p0 }.
toast-plc-joined = { $p0 } now belongs to { $p1 }.
toast-guide-page = Page in the guide: { $p0 }.
toast-fix-all = { $p0 } findings fixed.
toast-fix-all-fix-mark-cp-unused = { $p0 } pins marked not used.
toast-fix-all-left = { $p0 } fixes were left out because the items have changed since the check.
toast-card-redrawn = { $p0 } is drawn in one row. Use Arrange and route to draw the wires to the new pins.
toast-card-terminals-faced = The wires from { $p0 } are now on the terminal pins that face the card. Use Arrange and route to draw the wires.
toast-rack-own-pages = Each card is drawn on its own page: { $p0 }.
toast-card-pages = { $p0 } is drawn on { $p1 }.
toast-module-moved-new-page = { $p0 } is on the new page { $p1 }.
banner-template-saved = The company standard “{ $p0 }” was created and is in the list of company standards.
banner-template-saved-used = The company standard “{ $p0 }” was created. New projects start from it.
banner-wizard-done-listed = The company standard was written to { $p0 } and is in the list of company standards.
banner-check-level-set = The check level is now “{ $p0 }”.
toast-arrange-applied = Arranged { $p0 }: { $p1 }, { $p2 }.
toast-arrange-nothing = Nothing to arrange. The page is already arranged as well as the rules allow.
toast-arrange-none-left = Nothing to apply. All changes in this preview are unticked.
toast-list-columns = The list { $p0 } is printed with the selected columns.
toast-legend-columns = The legend on { $p0 } is printed with the selected columns.
toast-list-rows = { $p0 ->
        [one] The list { $p1 } has 1 custom row
       *[other] The list { $p1 } has { $p0 } custom rows
    }.
toast-list-rows-none = The list { $p0 } has no custom rows.
toast-drilling-written = { $p0 ->
        [one] Wrote 1 file to { $p1 }: { $p2 } for { $p3 }
       *[other] Wrote { $p0 } files to { $p1 }: { $p2 } for { $p3 }
    }.
toast-cabinet-routed = { $p0 ->
        [one] Routed 1 wire of { $p1 }
       *[other] Routed { $p0 } wires of { $p1 }
    }.
toast-cabinet-gone = { $p0 ->
        [one] Removed the route of 1 wire that is no longer laid in { $p1 }
       *[other] Removed the routes of { $p0 } wires that are no longer laid in { $p1 }
    }.
toast-cabinet-all-hold = All wires of { $p0 } are routed.
toast-layout-turned = Turned { $p0 }.
toast-layout-moved = Moved { $p0 }.
toast-fixings-followed = { $p0 ->
        [one] The fixing holes of the rails and ducts were updated: 1 hole now, { $p1 } before
       *[other] The fixing holes of the rails and ducts were updated: { $p0 } holes now, { $p1 } before
    }.
# A potential's name, type or voltage changed the size or the colour of wires (doc 08 §14.4 rule 9).
toast-potential-wires = { $p1 }: { $p0 ->
        [one] 1 wire
       *[other] { $p0 } wires
    } changed from { $p2 } to { $p3 }.
# A part saved in Parts gives or carries something else at a pin, which changed the wires there.
toast-part-wires = { $p0 ->
        [one] 1 wire
       *[other] { $p0 } wires
    } changed from { $p1 } to { $p2 }.
toast-potential-wires-more = { $p0 ->
        [one] 1 more wire
       *[other] { $p0 } more wires
    } changed.
toast-ways-stale = { $p0 ->
        [one] The route of 1 wire is no longer valid
       *[other] The routes of { $p0 } wires are no longer valid
    }.
toast-tube-default-made = The default tube of the project is now { $p0 }, { $p1 }. It is used for every tube without its own tube part.
toast-tubes-numbered = { $p0 ->
        [one] 1 tube numbered
       *[other] { $p0 } tubes numbered
    }: { $p1 }.
toast-estimates = { $p0 ->
        [one] 1 estimate
       *[other] { $p0 } estimates
    }: { $p1 ->
        [0] not used for any tube
        [one] used for 1 tube
       *[other] used for { $p1 } tubes
    }.
toast-plugs-set = { $p0 ->
        [one] 1 plug set
       *[other] { $p0 } plugs set
    }.
toast-fittings-set = { $p0 ->
        [one] 1 fitting set
       *[other] { $p0 } fittings set
    }.
