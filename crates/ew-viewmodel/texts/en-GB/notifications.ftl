# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in en-GB: toasts, banners, announcements, notes, jobs, recovery and history. One message per
# key; `{ $p0 }`, `{ $p1 }`, ... are the arguments, always strings. The source language and the fallback of every
# other.

announce-place = Place { $p0 }: { $p1 }, at { $p2 }
announce-place-no-cell = Place { $p0 }: { $p1 }
banner-host-commit = { $p0 } failed: { $p1 }
announce-wire-routing = Wire: routing from { $p0 }. Click a connection point; { $p1 } removes the last bend; { $p2 } cancels
# Show wire numbers on the pages and Number wires by potential: what the switch now is, for the whole project.
toast-wire-numbers-on = Wire numbers now print on every page of the project, in the PDF and in print.
toast-wire-numbers-off = Wire numbers no longer print on any page of the project.
toast-wire-numbering-potential = Every wire of a potential now gets the same number, its potential's, in the whole project.
toast-wire-numbering-own = Every wire now gets its own number again, in the whole project.
toast-tool-ended-page = { $p0 } ended as another page showed; choose it again to go on there.
note-wire-number-hidden = Not shown on the pages.
toast-first-wire = Wire { $p0 } is this project's first. Its number is not shown on the pages: wire numbers are off in this project.
note-action-show-wire-numbers = Show wire numbers
note-import-numbers = In this file the wires of one potential share its number. Number the wires by potential to keep those numbers; otherwise each wire needs a number of its own.
toast-box-pin-part = The pins of a part's box are the part's: they are arranged in Parts, opened now.
toast-box-pin-not-yours = The pins of this box are its part's, and the part is not yours: Make my own from it, then Arrange… to change them.
toast-box-pin-side-full = This side of the box has no free point for another pin; make the box larger or add the pin on another side.
toast-drawn-as-box = { $p0 } has no symbol of its own and is drawn as a box, by the Black box tool: click its first corner, then its opposite corner.
toast-drawn-as-box-click = { $p0 } has no symbol of its own and is drawn as a box its pins size: click where it goes; drag its edges afterwards to resize it.
toast-accessory-left-off = Left { $p0 } off { $p1 }. Its terminals' parts still name it for the other strips.
notice-ip-not-placed = Not placed: { $p0 }

# FIXPT41: the drop on a connection point the IP tool cannot honour (an external point on a pin connects).
notice-ip-on-ip = Not placed: the interruption point { $p0 } is already here; place it on a pin or a free grid point
notice-supply-mark-refused = { $p1 } (mark { $p0 } of the supply marks, which stand one under the other)
notice-supply-one-terminal = { $p0 } and { $p1 } would both stand at { $p2 }. Point at the free side of a terminal: each mark then gets a terminal of its own.
notice-supply-one-potential = { $p0 } and { $p1 } would stand on one potential: { $p2 } and { $p3 } are joined already. Place them where each has a potential of its own.
notice-supply-other-mark = { $p0 } cannot come in at { $p1 }: { $p2 } comes in there already. Point at another terminal, or select that mark and choose Supply… to change it.
notice-supply-other-name = { $p0 } would come in at { $p1 }, which is on { $p2 }: two potentials would be joined. Bring { $p0 } in at a terminal that is not on { $p2 }; if it is the same conductor, name it { $p2 }.
notice-supply-other-type = { $p0 } comes in as { $p1 }, but { $p2 } at { $p3 } is { $p4 }: two conductors would be joined. Bring { $p0 } in at another terminal, or choose the conductor it really is.
notice-supply-other-voltage = { $p0 } comes in with { $p1 }, but { $p2 } at { $p3 } has { $p4 }: one conductor cannot carry two voltages. Bring { $p0 } in at another terminal, or type the voltage it really has.
notice-ip-too-close = Not placed: too close to the interruption point { $p0 }, their names and references would print over each other. The two must stand { $p1 } grid steps ({ $p2 } mm) apart, one above the other, or hold Alt to place it anyway
# A point placed free beside a pin without a wire, or on it with Alt, does not join it.
toast-ip-beside-pin = { $p0 } stands beside { $p1 } without joining it: place it on the pin, or draw a wire to it.

# A drop whose connection point lies on a junction or inside a wire, which it would not join.
notice-ip-on-wire = Not placed: the point would sit on a wire without joining it; place it on a pin or a free grid point

# An arrow of EW's two forms on a drawn box's left or right side that would point into the box.
notice-ip-into-box-source = Not placed: a source's wire leaves its arrow at the tail, on the left, so on { $p0 } the arrow would lie in the box. Make it a target, or hold Alt to place it beside the box and draw its wire
notice-ip-into-box-target = Not placed: a target's wire leaves its arrow at the tip, on the right, so on { $p0 } the arrow would lie in the box. Make it a source, or hold Alt to place it beside the box and draw its wire

# H40 item 6: EW-CORE-052 in words: what is in the way (the existing source's page) and the way out.
notice-ip-second-source = Not placed: { $p0 } already has a source on page { $p1 }; press { $p2 } for a target, or mark one source as the star

# Cycle-40 review: the same, when `tool.ip_direction` has no key: the action by its title.
notice-ip-second-source-unbound = Not placed: { $p0 } already has a source on page { $p1 }; use { $p2 } for a target, or mark one source as the star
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
toast-accessory-taken-again = { $p1 } takes { $p0 } again.
toast-accessories-removed = { $p0 ->
        [one] Removed 1 accessory
       *[other] Removed { $p0 } accessories
    }.
toast-bridged-over = Bridged { $p0 } and { $p1 } of { $p2 }; the bridge passes { $p3 }.
# The last sentence of a message that has said what was placed and connected: short, so that all of it shows.
toast-terminal-turned = Turned to its first wire: { $p0 } is the { $p1 ->
        [field] field side
       *[other] cabinet side
    }.
toast-sides-swapped = { $p0 ->
        [one] Swapped the sides of 1 terminal: its wires changed clamp, nothing moved
       *[other] Swapped the sides of { $p0 } terminals: their wires changed clamp, nothing moved
    }.
toast-unbridged = { $p0 ->
        [one] Took 1 terminal out of { $p1 }
       *[other] Took { $p0 } terminals out of { $p1 }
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
announce-item-cable_mark = Mark of the cable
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
announce-end-unknown = an end of a newer format
job-kind-dxf = DXF export
toast-export-dxf = Exported the DXF set, one file per page, to { $p0 }: { $p1 }, { $p2 } KiB.
# With it, where pages have such shapes: $p1 their numbers.
toast-export-dxf-whole = { $p0 ->
        [one] Page { $p1 } has shapes that a DXF cannot clip or make transparent. They are drawn whole and opaque
       *[other] Pages { $p1 } have shapes that a DXF cannot clip or make transparent. They are drawn whole and opaque
    }.

banner-gpu-init = The GPU canvas could not start ({ $p0 }); the canvas draws on the CPU.
banner-gpu-lost = The GPU canvas stopped ({ $p0 }); the canvas draws on the CPU for the rest of this session.
banner-gpu-no-software-adapter = --no-gpu: no software adapter was found, so the window uses { $p0 }; the canvas draws on the CPU.

# Banners and messages.
banner-recovery = This project has changes that were never saved, so it opened read-only. Open it again and choose Recover to get them back.
banner-locked-here = This project is already open on this computer, so it opened read-only here. Close it there and open it here again to edit it.
banner-locked-elsewhere = { $p0 } has this project open on { $p1 }, so it opened read-only here. Open it again once it is closed there.
banner-locked-in-use = This project is in use, so it opened read-only. Open it again later to edit it.
banner-locked-unsure = This project may be open somewhere else, so it opened read-only. Open it again to edit it here.
banner-read-only = This project is open read-only: { $p0 }.
# A read-only project whose damaged library copy a device uses.
banner-damaged-copy = This project is open read-only: the device { $p0 } uses the library copy of part { $p1 } from { $p2 }, which is damaged. Update the copy from its library first.
banner-damaged-copy-unnamed = This project is open read-only: the device { $p0 } uses the library copy of its part, which is damaged. Update the copy from its library first.
banner-damaged-copy-record = This project is open read-only: { $p0 } is damaged. Update the copy from its library first.
banner-damaged-copy-left-out = This project is open read-only: { $p0 } is damaged. Update the copy from its library, or use Save as for a copy of the project without it.
# Two or more damaged copies that a Save As leaves out.
banner-damaged-copies-left-out = This project is open read-only: { $p0 } are damaged. Update the copies from their libraries, or use Save as for a copy of the project without them.
# The same banners when no library on this computer holds a damaged copy: no update is offered.
banner-damaged-copy-unnamed-no-library = This project is open read-only: the device { $p0 } uses the library copy of its part, which is damaged. No library on this computer holds it, so the copy cannot be updated from one.
banner-damaged-copy-record-no-library = This project is open read-only: { $p0 } is damaged. No library on this computer holds it, so the copy cannot be updated from one.
banner-damaged-copy-left-out-no-library = This project is open read-only: { $p0 } is damaged. No library on this computer holds it; use Save as for a copy of the project without it.
banner-damaged-copies-left-out-no-library = This project is open read-only: { $p0 } are damaged. No library on this computer holds them; use Save as for a copy of the project without them.
banner-findings = { $p0 ->
        [one] 1 integrity finding was found when the project was opened
       *[other] { $p0 } integrity findings were found when the project was opened
    }.
banner-settings-bad = The settings file could not be read; defaults are used and the old file was kept as { $p0 }.
banner-settings-write = The settings could not be written.
banner-session-record-stopped = The session record could not be written; it stops here and holds what came before.
banner-dismiss = Dismiss
toast-save-as-left-out = Saved as { $p0 } without { $p1 }, which is damaged.
toast-save-as-left-out-many = Saved as { $p0 } without { $p1 }, which are damaged.
toast-damaged-copies-updated = Updated from library: { $p0 }.
toast-damaged-copies-not-updated = Updated from library: { $p0 }. Not updated, as no library on this computer holds a readable version: { $p1 }.
toast-saved-unreleased-format = Saved in a format that is not released yet. Released versions of ElektraWatt open this project read-only.
banner-no-file-dialog = The file dialog is not available: it needs the xdg-desktop-portal service on the session bus. Start the              portal for your desktop (for example xdg-desktop-portal-gtk or -kde) or open the project as an argument.

# Part 2: banners and errors.
banner-sample = This is the sample project. It is open read-only; Save as makes a copy of your own.
banner-tutorial-copy = A fresh copy of the sample project was made for the tutorials.
banner-imported = Imported { $p0 }: { $p1 }, { $p2 }, { $p3 } in the migration report.
banner-import-no-content = The starter library was not found; symbols the project refers to may be missing.
banner-import-map = { $p0 } beside the file was read ({ $p1 }); the migration report says what each row bound.
banner-journal-discarded = The unsaved changes of the earlier session were discarded. The project is open for editing.
banner-workspace-bad = The workspace file { $p0 } could not be read; the built-in layout is used and the file was left as it is.
banner-workspace-write = The workspace file could not be written.
banner-wizard-done = The company standard was written to { $p0 }. New projects start from it.
toast-set = Set { $p0 } on { $p1 } { $p2 }.
# A measure typed once for several things of one face: $p0 the row ("centre Y"), $p1 the things ("4 devices, 3 cable glands").
toast-set-things = Set { $p0 } on { $p1 }.
# A Properties card left without Apply (another selection): $p0 the command's title.
toast-preview-left = The preview of { $p0 } was left without Apply: nothing was changed.
toast-tag-proposal = Tag { $p0 }: online numbering gave counter { $p1 }.
toast-joined = Joined { $p0 } ({ $p1 }) at { $p2 }.
toast-joined-dropped = { $p0 }; { $p1 }.

# The strip takes its tag with its first terminal; the example is the tag it would take on the page on
# show (`-no-example` off a schematic page).
toast-strip-new = New terminal strip; its first terminal tags it, such as { $p0 }: Draw ▸ Terminal… places its terminals.

# A tag given in the New terminal strip form is the strip's from the start.
toast-strip-new-tagged = New terminal strip { $p0 }: Draw ▸ Terminal… places its terminals.
toast-strip-new-no-example = New terminal strip; its first terminal tags it: Draw ▸ Terminal… places its terminals.
# A terminal chosen in the device browser of a project without strips goes on a new strip.
toast-strip-new-for-terminal = The terminal goes on a new terminal strip: click where it is to stand.
toast-export-pdf = Exported { $p0 }: { $p1 }, { $p2 } KiB, in { $p3 }.

# Before what an export wrote, where a file of its name, or an earlier DXF set, stood there.
toast-export-replaced = { $p0 ->
        [one] Earlier file of this name replaced
       *[other] Earlier files of these names replaced
    }.
toast-structure-new = Created { $p0 } { $p1 }.
toast-structure-merged = Merged { $p0 } into { $p1 }.
toast-layout-relocated = Moved the layout of { $p0 } to { $p1 }.
toast-external-ref-new = Created the external reference { $p0 }; the Interruption point tool links an external point to it by this label.
toast-ip-deleted-wire = Deleted the interruption point { $p0 } and the wire connected to it.
toast-ip-deleted-wires = Deleted the interruption point { $p0 } and the { $p1 } wires connected to it.
toast-ips-deleted-wire = Deleted the interruption points { $p0 } and the wire connected to them.
toast-ips-deleted-wires = Deleted the interruption points { $p0 } and the { $p1 } wires connected to them.
# A pasted interruption point keeps its name, so it continues the points of that name.
toast-paste-ip-continues = The pasted interruption point { $p0 } keeps its name, so it continues { $p0 } at { $p1 }.
toast-paste-fitted = { $p0 ->
        [one] The paste was fitted to this page's { $p1 } grid: one item moved onto it, and the wires were drawn anew. Undo takes it all back in one step
       *[other] The paste was fitted to this page's { $p1 } grid: { $p0 } items moved onto it, and their wires were drawn anew. Undo takes it all back in one step
    }.
toast-page-grid-set = Page { $p0 } now has the { $p1 } grid.
toast-page-grid-fitted-none = Page { $p0 } now has the { $p1 } grid: every item stood on it already, and its wires were drawn anew. Undo takes it all back in one step.
toast-page-grid-fitted = Page { $p0 } now has the { $p1 } grid: { $p2 } items moved onto it and its wires were drawn anew. Undo takes it all back in one step.
toast-wires-unrouted = { $p0 ->
        [one] One wire found no way and is drawn as a thin dashed line: move the items apart and choose Route
       *[other] { $p0 } wires found no way and are drawn as thin dashed lines: move the items apart and choose Route
    }.

# A delete that leaves a device without a symbol keeps the device; the toast says where it stays.
toast-device-unplaced = { $p0 } has no symbol on a page now; it stays in the Devices navigator and the parts list.
toast-device-unplaced-no-part = { $p0 } has no symbol on a page now; it stays in the Devices navigator.
toast-deleted-wires = { $p0 ->
        [one] 1 wire that ended at the deleted symbols was deleted with them
       *[other] { $p0 } wires that ended at the deleted symbols were deleted with them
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
        [one] 1 terminal is no longer drawn; it stays in the project and its lists
       *[other] { $p0 } terminals are no longer drawn; they stay in the project and its lists
    }.
toast-cables-connect-nothing = { $p0 ->
        [one] { $p1 } connects nothing now; it stays in the project and its lists
       *[other] { $p1 } connect nothing now; they stay in the project and its lists
    }.
toast-devices-unplaced = { $p0 } have no symbol on a page now; they stay in the Devices navigator and the parts list.
toast-devices-unplaced-no-part = { $p0 } have no symbol on a page now; they stay in the Devices navigator.
toast-device-retagged = { $p0 } (now { $p1 })
toast-placed-connected = { $p0 ->
        [one] { $p1 } and connected { $p3 } to { $p4 }
       *[other] { $p1 } and connected { $p2 }: { $p3 } to { $p4 } and { $p5 } more
    }.
toast-place-without-wires = Alt+Click or { $p0 } places without connecting.
toast-screwed-in = { $p0 } tubes screwed in: each device stands in its port, without a tube.
toast-turned-round = { $p0 } turned round: its ports changed places and no line moved.
toast-placed = Placed { $p0 } at { $p1 }.
toast-placed-no-cell = Placed { $p0 }.
toast-one-symbol = { $p0 } is drawn as one symbol.
toast-one-symbol-many = { $p0 } devices are drawn as one symbol each.
toast-retagged = { $p0 }: a device takes its tag from the page that draws its own box, not from a bus page, which shows its interfaces.
toast-place-retagged = { $p0 }: a tag follows the page its device is drawn on.
toast-terminals-to-strip = { $p0 ->
        [one] { $p1 } is now { $p2 }
       *[other] { $p1 } are now { $p2 }
    }.
toast-strip-tag-follows = Strip { $p0 } is now { $p1 }: its first terminal is on another page.
toast-paste-notices = The paste: { $p0 }.
note-list-more = { $p0 } more
toast-paste-moved-terminals = Moved { $p0 } terminals of { $p1 } to { $p2 }.
toast-paste-moved-terminal = Moved 1 terminal of { $p1 } to { $p2 }.
toast-paste-moved = Moved { $p0 } symbols to { $p2 }.
toast-paste-moved-symbol = Moved 1 symbol to { $p2 }.
toast-placed-in-wire = { $p0 }, connected into the wire it was dropped on.
toast-placed-in-tube = { $p0 }, connected into the tube it was dropped on.
# The end of the toast of a terminal placed where a terminal of its strip stands ({0} the strip, {1} the grid steps).
toast-placed-moved = { $p1 } grid steps right: { $p0 } has a terminal on the click point.
toast-placed-moved-down = { $p1 } grid steps down: { $p0 } has a terminal on the click point.
# After the first cable that took the cores of its part, named in a sentence of its own.
toast-more-cables-cored = { $p0 ->
        [one] 1 more cable takes the cores of its part
       *[other] { $p0 } more cables take the cores of their part
    }.
# After the first few pins that stand on a pin of another symbol, each named in a sentence of its own.
toast-more-pins-on-one-point = { $p0 ->
        [one] 1 more pin stands so
       *[other] { $p0 } more pins stand so
    }.
# A placement's result ({0}) and where and why a terminal left the click point ({1}), each without its full stop.
toast-placed-and-moved = { $p0 }, { $p1 }.

# FIXPT41: an interruption point dropped on a pin ({3} the key of `canvas.activate_alt`).
toast-ip-connected = Placed { $p0 } on { $p1 }. Alt+Click or { $p2 } places it free.
toast-ip-external-connected = Placed the external point { $p0 } on { $p1 }. Alt+Click or { $p2 } places it free.
toast-ip-placed-source = { $p0 } at { $p1 } goes on at { $p2 }.
toast-ip-placed-source-no-cell = { $p0 } goes on at { $p2 }.
toast-ip-placed-source-lone = { $p0 } at { $p1 } has no target yet: place one where the potential arrives.
toast-ip-placed-source-lone-no-cell = { $p0 } has no target yet: place one.
toast-ip-placed-target = { $p0 } at { $p1 } continues from { $p2 }.
toast-ip-placed-target-no-cell = { $p0 } continues from { $p2 }.
toast-ip-placed-target-lone = { $p0 } at { $p1 } has no source yet: place one where the potential leaves, or right-click it (Supply comes in here…).
toast-ip-placed-target-lone-no-cell = { $p0 } has no source yet: place one, or right-click it (Supply comes in here…).
toast-undo = Undo
toast-close = Close
# A toast that says again what the visible toast of its key says, with the times in a row (it ran again).
note-said-again = { $p0 } ({ $p1 }×)

# The jobs, the notifications and the recovery dialog.
toast-open = Open
# Open of an export that wrote several files: $p0 the file it opens.
toast-open-file = Open { $p0 }
toast-export-cancelled = Export cancelled; no file written.
toast-export-failed = Export failed: { $p0 }.
toast-export-internal = Export failed: an internal error.
toast-recovered = { $p0 ->
        [one] Recovered 1 change; save to keep it
       *[other] Recovered { $p0 } changes; save to keep them
    }.

# The counted outcomes.
toast-bridged = { $p0 ->
        [one] Added 1 bridge between { $p1 } terminals
       *[other] Added { $p0 } bridges between { $p1 } terminals
    }.
toast-check-door-closes = The door of { $p0 } closes clear: nothing behind it reaches the closed door.
toast-check-door-clear-by = The door of { $p0 } closes clear: what stands behind it keeps at least { $p1 } mm from the closed door.
toast-check = Check: { $p0 }.
toast-marker-count = { $p0 ->
        [one] 1 wire carries an annotation
       *[other] { $p0 } wires carry an annotation
    }.
job-kind-pdf = PDF export
job-kind-print = Print set
toast-print-printed = Sent { $p0 } to the printer.
toast-print-opened = Opened { $p0 } in your PDF viewer.
toast-print-fallback-printer = Printing through the print dialog failed, so { $p0 } went to the default printer.
toast-print-fallback-viewer = Printing could not start, so { $p0 } opened in your PDF viewer to print from there.
toast-print-failed = Printing failed: { $p0 }. Export a PDF and print it from your PDF viewer.
# Why a print failed ($p0 of toast-print-failed), each kind of the platform's print error: a program by its name
# (lp, xdg-open), a page by its label, a printer by its name; the system's reason by the job-cause texts.
print-cause-lp-missing = the CUPS command lp is not installed
print-cause-printer-with-viewer = the PDF viewer asks for the printer itself
print-cause-not-installed = { $p0 } is not installed
print-cause-spawn = { $p0 } could not be started: { $p1 }
print-cause-stopped = printing stopped unexpectedly
print-cause-not-opened = the system could not open the print file (it answered { $p0 })
print-cause-exit = { $p0 } ended with exit code { $p1 }
print-cause-killed = { $p0 } was ended by the system
# $p0 how the program ended (print-cause-exit or -killed), $p1 what the program itself wrote, in its own words.
print-cause-said = { $p0 } and wrote “{ $p1 }”
print-cause-io = the print file could not be written: { $p0 }
print-cause-cancelled = you cancelled the print
print-cause-portal = the system's print dialog could not be used
print-cause-no-program = no program on this system opens a PDF file
# $p0 the step that failed (a print-step text), $p1 the system's reason (a print-os text).
print-cause-step = { $p0 }: { $p1 }
# The system's reason for a failed step of a print through Windows, of the kinds that say something about a printer.
print-os-denied = access was denied
print-os-memory = the system has too little memory
print-step-dialog = the Windows print dialog could not be shown
print-step-no-printer = the Windows print dialog gave no printer
print-step-open = the printer { $p0 } could not be opened
print-step-start-doc = the printer did not start the document
print-step-paper = the printer did not take the paper of page { $p0 }
print-step-resolution = the printer reports no resolution
print-step-start-page = the printer did not start page { $p0 }
# $p1 × $p2 the size in pixels the page would have at the printer's resolution.
print-step-render = page { $p0 } could not be drawn at { $p1 } × { $p2 } pixels
print-step-band = the printer did not take page { $p0 }
print-step-end-page = the printer did not finish page { $p0 }
print-step-end-doc = the printer did not finish the document
toast-print-cancel-late-printer = The printer already had { $p0 } when you cancelled; cancel it in the system's print queue.
toast-print-cancel-late-viewer = { $p0 } was already open in your PDF viewer when you cancelled; close it there.
job-cause-internal = an internal error
job-cause-check-folder = { $p0 }; check that the folder is writable and the file is not open in another program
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
job-now = exported rev { $p0 }; the model is now at rev { $p1 }
job-cancelled = cancelled; no file written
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
recovery-moved = The project changed on disk since.
recovery-discard = Discard…
recovery-failed-moved = the project changed on disk in the same places; recovery needs the merge panel
recovery-failed-replay = the journal could not be replayed
recovery-failed-in-use = the project is now open somewhere else
recovery-failed = Recover failed: { $p0 }
edit-here-title = Edit this project here?
edit-here-text = { $p0 } may still be open somewhere else. If you edit it here, it can no longer be saved there.
edit-here-button = Edit here
edit-here-last-seen = Last in use on { $p0 } by { $p1 }, { $p2 }
edit-here-last-seen-no-record = Last in use { $p0 }
toast-dismiss = Dismiss
toast-name = Notification
announce-copied = Copied { $p0 }
toast-copied = Copied { $p0 }. { $p1 } hangs the copy on the pointer; a click puts it down.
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
notices-generated-missing = The notices of the Rust crates are generated for every release (THIRD-PARTY-NOTICES.txt next to the application); this build has none.
toast-valve-added = Added { $p0 } at position { $p1 } of { $p2 }; click where its symbol goes.
toast-valve-seated = Added { $p0 } at position { $p1 } of { $p2 }, in its cell.
toast-seat-valve = { $p0 } is the valve at position { $p1 } of { $p2 } now.
toast-seat-plate = { $p0 } is a supply plate of { $p1 } now.
toast-seat-full = The valve terminal has no free valve position: { $p0 } stays a valve of its own.
toast-seat-own = { $p0 } is no valve for a valve terminal (it has a coil of its own to wire, or is no valve): it stays a device of its own.
toast-position-held = Position { $p0 } of { $p1 } holds { $p2 }: choose Swap to swap the two.
toast-solenoid-draw = Click where solenoid { $p0 } of { $p1 } goes on page { $p2 }.
toast-sensor-draw = Click where sensor { $p0 } goes on page { $p1 }.
toast-sensor-plugged = Plugged { $p0 } into { $p1 }.
toast-sensors-plugged = Plugged: { $p0 }.
toast-sensors-unmounted = { $p0 } stays, wired: mounted on no actuator now.
toast-zoom-way-back = Zoomed far in: { $p0 }, or Fit page at the page's lower right, shows the whole page again.
toast-plug-draw = Click where the plug of { $p0 } goes on page { $p1 }.

# The words say what to do.
toast-bind-off-card = { $p0 } is not on the module { $p1 }: wire { $p0 } to a pin of { $p1 } first; the channel binds the module's pin.
toast-bind-off-card-untagged = The connection point is not on the module { $p0 }: a channel binds a pin of its module or the coil of a valve on it.
toast-bind-module-undrawn = { $p0 } stands on no schematic page yet, so none of its pins is there to take the channel: right-click { $p0 } in the PLC panel and choose Place here on a schematic page, then drop the channel on its pin.
toast-bind-wired-pins = { $p0 } is wired to { $p2 } pins of { $p1 } ({ $p3 }): drop the channel on the module's pin you mean.
toast-bind-no-position = { $p0 } cannot go on the valve terminal { $p1 }: no valve position is free, or { $p0 } sits on another assembly.
toast-bind-done = Bound { $p0 } to { $p1 }.
toast-bind-wired = Bound { $p0 } to { $p1 }, where { $p2 } is wired.
toast-bind-attached = Attached { $p0 } to { $p1 } at position { $p2 } and bound { $p3 } to { $p4 }.
toast-cards-attached = Attached { $p0 } to { $p1 }.
toast-card-waits = { $p0 } waits for a station: drag it onto its station in the PLC panel, or right-click it there under Modules without a station and choose Attach to.
toast-card-waits-cpu = { $p0 } waits for a station: make one with New station…, and the module goes into its rack.
toast-plc-export = Exported { $p0 }: { $p1 }, { $p2 }, { $p3 }, { $p4 }.
toast-plc-import = Imported { $p0 }.
toast-medium-shared = The circuits of { $p0 } now have { $p1 }.
toast-medium-own = { $p0 } now has a medium of its own: { $p1 }.
note-action-medium-own = New medium for { $p0 }
toast-medium-new = Added the medium { $p0 }.
toast-line-medium = The tube carries { $p0 } now.
toast-fluid-settings = The default tube is { $p0 } now: every tube without one of its own takes it.
toast-fluid-settings-no-size = The project has no default tube size now: each tube takes its medium's or its own.
toast-leakage = Leakage allowance { $p0 } %: every supply's total counts it.
toast-load-warning = Load share warned above { $p1 } %: { $p0 ->
        [0] no cylinder is above it
        [one] 1 cylinder is above it
       *[other] { $p0 } cylinders are above it
    }.

# A channel the bind unbound (FR-PLC-005), appended to the bind's toast.
toast-bind-displaced = ; { $p0 } was bound there and is now unbound
job-kind-table = Table export
job-kind-import = Drawing import
job-kind-read = Import read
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
toast-section-new = Section { $p0 } { $p1 } made, pages { $p2 } to { $p3 }. A new page with a number in that range joins it.
toast-page-new-section = Page { $p0 } is made: { $p1 }.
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
history-origin-gui = by hand
history-origin-from = from { $p0 }
history-origin-external = changed on disk
history-origin-import = import
history-origin-merge = merge
history-origin-fix = quick fix { $p0 }
toast-pages-copied = { $p0 ->
        [one] Copied 1 page: { $p1 }
       *[other] Copied { $p0 } pages: { $p1 }
    }.
toast-copy-notices = The copy: { $p0 }.
history-header-kept = oldest kept: step { $p0 } · { $p1 } MB of { $p2 } MB
note-macro-saved = Saved { $p0 } { $p1 } into { $p2 }
announce-variable = { $p0 } is a variable of the next macro
toast-part-new = Part { $p0 } is in the project.
toast-part-new-library = Part { $p0 } is in the project and in { $p1 }.
toast-part-new-library-with = Part { $p0 } is in the project and in { $p1 }, kept with { $p2 }.
toast-part-kept = { $p0 } is kept in My parts.
toast-part-kept-with = { $p0 } is kept in My parts with { $p1 }.
toast-part-kept-newer = My parts has a newer { $p0 }, and this project now uses that one: { $p1 }.
toast-part-kept-there = { $p0 } was in My parts already, and this project now uses it as it is there: { $p1 }.
toast-part-chosen = { $p0 } has { $p1 } now.
toast-accessory-part-chosen = Replaced { $p0 } with { $p1 }.
toast-part-chosen-many = { $p0 } have { $p1 } now.
toast-part-used-for = { $p0 } is used now for { $p1 }.
toast-part-taken-off = { $p0 } is taken off.
toast-part-taken-off-many = { $p0 } are taken off.
toast-place-contact = Place contact
toast-part-removed = Part removed.
banner-keymap-refused = The keymap file was refused: { $p0 }. The { $p1 } preset applies; the file was kept as { $p2 }.
banner-keymap-write = The keymap could not be written.
banner-keymap-unread = The keymap file could not be read ({ $p0 }); the { $p1 } preset applies and the file is left as it is.
banner-keymap-refused-kept = The keymap file was refused: { $p0 }. The { $p1 } preset applies; the file is left as it is because it could not be copied aside.
banner-keymap-kept = The keymap applies for this session but was not written: keymap.toml is left as it is.
toast-revision-approved = Approved revision { $p0 }; saved.
toast-revision-released = Released revision { $p0 } as { $p1 }.
toast-revision-withdrawn = Withdrew revision { $p0 }.
toast-revision-author = The { $p1 } is now the author of { $p0 }.
toast-revision-discarded = Discarded the incomplete release of { $p0 }.
toast-release-troubles = The release left housekeeping warnings ({ $p0 }): see Messages.
toast-bus-line-no-cable = Bus line drawn: it has no cable yet.
note-action-choose-cable = Choose cable…
note-action-show-all = Show all
note-action-choose-bridge-part = Choose bridge part…
toast-locate-devices = Gave { $p0 } the location { $p1 }; Unplaced devices now lists what to drag onto the plate.
toast-legend-tags = Legend added. The devices show their tags, not the numbers it lists.
toast-devices-location = { $p0 ->
        [one] Gave the device the location { $p1 }
       *[other] Gave { $p0 } devices the location { $p1 }
    }.
toast-auto-fill = Placed { $p0 } on { $p1 }.
toast-gland-face-full = This face is full: the glands placed now stand in its edge margin. Move them, or use another face.
toast-auto-fill-left = Placed { $p0 } on { $p1 }; { $p2 }.
# Project ▸ Enclosure…'s toast: the part's words and the location (+K1).
toast-enclosure-new = Created the enclosure { $p0 } at { $p1 }.
toast-enclosure-new-shown = Created the enclosure { $p0 } at { $p1 }; the page shows its mounting plate.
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
toast-connect-offer = { $p0 } faces { $p1 }, further off or across other wires, so it is not connected: Connect draws the wire.
toast-show-changes = Show changes
toast-external = External change applied: { $p0 }.
toast-external-folios = External change applied: { $p0 } on folios { $p1 }.
toast-external-folio = External change applied: { $p0 } on folio { $p1 }.
toast-external-git = {" "}(git { $p0 })
banner-external-collisions = The project changed on disk, and the change collides with your edits. Saving waits until you choose yours or theirs for each field.
banner-external-unreadable = The project on disk changed and cannot be read; your edits are kept. Save a copy, or wait until the disk is complete.
banner-external-choose = Choose…
toast-external-kept = Your version was kept: { $p0 }.
toast-external-same = The change on disk equals your version: nothing to take.
banner-older-format = This project is in an older format; saving converts it.
banner-cloud = This project is in a cloud-synced folder ({ $p0 }). Two people can open it within the sync delay; use git or a network share for teams.
banner-cloud-other = This project is in a cloud-synced folder. Two people can open it within the sync delay; use git or a network share for teams.
toast-ewz = Exported { $p0 }.
toast-ewz-unsaved = Exported { $p0 } with the saved state; the unsaved changes are not in it.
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
toast-cable-wires = Cable { $p0 } made from { $p1 }.
toast-cable-wires-changed = Cable { $p0 } now carries { $p1 }.
toast-bus-cable = Cable { $p0 } carries { $p1 }.
toast-cable-deleted = Deleted cable { $p0 } (kept its wires).
toast-report-block-new = Added the report block { $p0 } from page { $p1 }.
toast-report-block-empty = Added the report block { $p0 } at page { $p1 }. { $p2 } It is not printed until it has rows.
toast-wire-standard-cover = Added the wire colour and size table on the cover page.
toast-wire-standard-held-cover = The wire colour and size table is on the cover page.
toast-wire-standard-held-page = The wire colour and size table is on page { $p0 }.
toast-report-block-had = Added the report block { $p0 } from page { $p1 }. The set already had one on page { $p2 }: go to it, or undo this one.
toast-parts-unlisted = { $p0 ->
        [one] 1 device has no part and is not in the parts list. Select it, then Edit ▸ Choose part… gives it one, or Type not known yet… lists it by a description until it is known
       *[other] { $p0 } devices have no part and are not in the parts list. Select them, then Edit ▸ Choose part… gives them one, or Type not known yet… lists them by a description until it is known
    }.
toast-parts-list-opened = Opened the set's parts list on page { $p0 }; it makes no second one. Report… on the Output tab adds another list.
toast-list-opened = Opened the { $p0 } on page { $p1 }.
toast-order-numbers-lacking = { $p0 } of the { $p1 } parts have no order number. The list leaves their cell empty: they are ordered by their part number.
toast-rework-written = Wrote the rework list to { $p0 }.
toast-revision-opened = This change opens revision { $p0 }: { $p1 } stays as released.
toast-list-written = Wrote the list to { $p0 }.
toast-keymap-written = Wrote the keymap to { $p0 }.
toast-labels-written = { $p0 ->
        [one] Wrote 1 label file to { $p1 }
       *[other] Wrote { $p0 } label files to { $p1 }
    }.
toast-label-columns = The label files take the columns and the form you chose.
toast-back-to-editor = Back to the drawing
toast-route-done = { $p0 ->
        [one] Routed 1 wire: { $p1 }
       *[other] Routed { $p0 } wires: { $p1 }
    }.
toast-route-applied = { $p0 ->
        [one] Routed 1 wire on { $p1 }
       *[other] Routed { $p0 } wires on { $p1 }
    }.
toast-route-nothing = Nothing to route: no wire would run better.
toast-wire-error = The wire makes an error: { $p0 }.
toast-wire-to-give = Still to be given: { $p0 }.
toast-route-done-selected = { $p0 ->
        [one] Routed 1 selected wire: { $p1 }
       *[other] Routed { $p0 } selected wires: { $p1 }
    }.
toast-route-nothing-selected = { $p0 ->
        [one] Nothing to route in the 1 selected item: no wire would run better
       *[other] Nothing to route among the { $p0 } selected items: no wire would run better
    }.
toast-route-kept = { $p0 ->
        [one] Nothing changed: 1 wire keeps the route it has
       *[other] Nothing changed: { $p0 } wires keep the routes they have
    }.
toast-lists-frame = Every list of the project, the table of contents among them, now prints on { $p0 }; the frames of the drawn pages and the section dividers stay as they were.
toast-drawing-imported = Imported { $p0 } as page { $p1 }.
toast-underlay-placed = Placed { $p0 } under page { $p1 }.
# After either, where the drawing's import found something.
toast-import-findings = { $p0 ->
        [one] 1 finding is in the migration report
       *[other] { $p0 } findings are in the migration report
    }.
toast-parts-set-saved = { $p0 } saved to My parts: { $p1 } new, { $p2 } changed.
toast-parts-set-saved-map-not = { $p0 } saved to My parts: { $p1 } new, { $p2 } changed. Its map of the columns was not kept ({ $p3 }), so the next table of this source is mapped anew.
toast-parts-map-left-out = The map saved for { $p0 } leaves a column out: { $p1 }.
toast-eplan-report-imported = Imported { $p0 } as a new project: { $p1 }, { $p2 } in the migration report.
# The project changed while a report was read, and Cancel kept it.
toast-report-read-dropped = The report was not imported: the project changed while it was read and stays open; import the report again to make its project.
toast-plc-freeze = Froze { $p0 } of { $p1 }; spare channels keep their automatic addresses.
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
toast-terminal-undrawn = The project's valve terminal { $p0 } is drawn on no fluid page yet: Fluid ▸ Place ▸ Valve terminal… draws it here.
toast-terminal-draw = Click where { $p0 } goes on page { $p1 }: it is drawn as its positions, its valves in their cells.
toast-terminal-valves-drawn = The valves of { $p0 } stand in its cells, its supply ports 1, 3 and 5 at its left end.
toast-fluid-page-made = Fluid page { $p0 } made for it.
toast-card-joined = { $p0 } joined { $p1 } in slot { $p2 }.
toast-station-on-bus-page = { $p0 } is drawn on this bus page; Rack… fills its slots.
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
toast-tutorial-second-window = The tutorial's practice project is under Tutorials in your projects folder; it opens in a second window, and your project stays open here.
banner-second-window-failed = The second window did not start: open the practice project with File ▸ Open recent.
toast-layout-overruns = At 1:{ $p0 } the layout runs over the frame's drawing area. Fit the layout to the sheet draws it at 1:{ $p1 }, centred.
toast-legend-own-page = The legend does not fit beside the layout whole, so it has a page of its own: { $p0 }.
toast-legend-moved = The legend is on a page of its own now: { $p0 }.
toast-kept-in-place = { $p0 ->
        [one] Kept in place: { $p1 }. Arrange and route arranges the other symbols around it; you can still move it yourself
       *[other] Kept in place: { $p1 }. Arrange and route arranges the other symbols around them; you can still move them yourself
    }.
toast-let-go = No longer kept in place: { $p0 }.
toast-plc-joined = { $p0 } belongs to { $p1 } now.
toast-guide-page = The guide's page: { $p0 }.
toast-fix-all = { $p0 } findings fixed.
toast-fix-all-fix-mark-cp-unused = { $p0 } pins marked not used.
toast-fix-all-left = { $p0 } fixes are left out: what they change has changed since the check.
toast-card-redrawn = { $p0 } is drawn in one row: Arrange and route draws its wires to the new pins.
toast-card-terminals-faced = The terminals wired to { $p0 } take its wire on their pin that faces the card: Arrange and route draws the wires.
toast-rack-own-pages = Each card is drawn on a page of its own: { $p0 }.
toast-card-pages = { $p0 } is drawn on { $p1 }.
toast-module-moved-new-page = { $p0 } stands on the new page { $p1 }.
banner-template-saved = The company standard “{ $p0 }” is made and in the list of company standards.
banner-template-saved-used = The company standard “{ $p0 }” is made. New projects start from it.
banner-wizard-done-listed = The company standard was written to { $p0 } and is in the list of company standards.
banner-check-level-set = The check level is now “{ $p0 }”.
toast-arrange-applied = Arranged { $p0 }: { $p1 }, { $p2 }.
toast-arrange-nothing = Nothing to arrange: the page is already arranged as well as the rules allow.
toast-arrange-none-left = Nothing is left to apply: every change of this preview is unticked.
toast-list-columns = The list { $p0 } prints its columns as chosen.
toast-legend-columns = The legend on { $p0 } prints its columns as chosen.
toast-list-rows = { $p0 ->
        [one] The list { $p1 } holds 1 row of your own
       *[other] The list { $p1 } holds { $p0 } rows of your own
    }.
toast-list-rows-none = The list { $p0 } holds no rows of your own.
toast-drilling-written = { $p0 ->
        [one] Wrote 1 file to { $p1 }: { $p2 } for { $p3 }
       *[other] Wrote { $p0 } files to { $p1 }: { $p2 } for { $p3 }
    }.
toast-cabinet-routed = { $p0 ->
        [one] Routed 1 wire of { $p1 }
       *[other] Routed { $p0 } wires of { $p1 }
    }.
toast-cabinet-gone = { $p0 ->
        [one] Removed 1 way of a wire { $p1 } no longer lays
       *[other] Removed { $p0 } ways of wires { $p1 } no longer lays
    }.
toast-cabinet-all-hold = Every wire of { $p0 } has its way.
toast-layout-turned = Turned { $p0 }.
toast-layout-moved = Moved { $p0 }.
toast-fixings-followed = { $p0 ->
        [one] The fixing holes of the rails and ducts followed: 1 hole now, { $p1 } before
       *[other] The fixing holes of the rails and ducts followed: { $p0 } holes now, { $p1 } before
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
        [one] The way of 1 wire no longer holds
       *[other] The ways of { $p0 } wires no longer hold
    }.
toast-tube-default-made = The project's default tube is { $p0 } now, { $p1 }: every tube without one of its own takes it.
toast-tubes-numbered = { $p0 ->
        [one] 1 tube numbered
       *[other] { $p0 } tubes numbered
    }: { $p1 }.
toast-estimates = { $p0 ->
        [one] 1 estimate
       *[other] { $p0 } estimates
    }: { $p1 ->
        [0] no tube takes one
        [one] 1 tube takes one
       *[other] { $p1 } tubes take one
    }.
toast-plugs-set = { $p0 ->
        [one] 1 plug set
       *[other] { $p0 } plugs set
    }.
toast-fittings-set = { $p0 ->
        [one] 1 fitting set
       *[other] { $p0 } fittings set
    }.
