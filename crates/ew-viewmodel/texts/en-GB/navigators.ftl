# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in en-GB: the navigators, their columns, chips and badges, tables and the find pane. One
# message per key; `{ $p0 }`, `{ $p1 }`, ... are the arguments, always strings. The source language and the fallback
# of every other.

nav-badge-unplaced = not drawn
# What a badge word means, its hover text.
nav-badge-unplaced-tip = Not drawn on a page yet. There is no symbol or box pin for it.
nav-badge-spare-tip = A spare. No wire is connected to it. Connect a wire, or change the state in Properties.
nav-badge-frozen = frozen
nav-badge-spare = spare
nav-badge-main = main
nav-badge-aux = aux
nav-badge-external = external
nav-badge-strip = strip
nav-badge-assembly = assembly
nav-badge-unknown-size = unknown size
nav-badge-waived = waived
nav-badge-fix = fix
nav-badge-error = error
nav-badge-warning = warning
nav-badge-info = info
nav-badge-generated = generated
nav-badge-not-printed = not printed
nav-badge-no-rows-yet = no rows yet
nav-badge-qet-grid = 2.65 mm
nav-badge-spares = { $p0 } spare
nav-badge-pending = not counted yet
nav-badge-end = end
nav-badge-terminated = terminated
nav-badge-not-terminated = not terminated
nav-badge-master = master
nav-badge-node = Node { $p0 }
nav-badge-passes-through = passes the net through
nav-badge-not-drawn = not drawn
nav-badge-earth-connection = earth connection
list-none = none
list-joined-comma = {", "}
list-joined-and = {" and "}
badge-stale = Stale
badge-failed = Failed
badge-done = Done
badge-cancelled = Cancelled
empty-jobs = No jobs yet
empty-jobs-text = Exports you start appear here with their progress.
empty-preview-text = The changes of a renumbering, a quick fix or an import are shown here before you apply them.
empty-history-text = Your changes appear here. Use Undo to step back through them.
empty-find-text = Try other words, or search more fields and folios.
empty-find-start = Find in the project
empty-find-start-text = Type what to find. The matches appear here.
empty-notifications-text = Messages about exports, recoveries and edits of many objects appear here.
empty-messages = No findings
empty-messages-text = Check project lists the errors and warnings of the project here.

# The navigators' empty states (doc 16a §6.17), the Messages severity words and
# the row badges of Messages and History (doc 16a §6.24).
empty-nav-text = What you draw on the pages is listed here.
empty-nav-pages-text = Use New page to add the first page of the project.
empty-nav-filter = Nothing matches “{ $p0 }”
empty-nav-filter-text = Change the filter or clear it to see every row.
empty-nav-clear = Clear filter
nav-no-row-starts = No row of this list starts with “{ $p0 }”. To use the key on the page, click the page first.
empty-nav-pages = No pages yet
empty-nav-devices = No devices yet
empty-nav-connections = No connections yet
empty-nav-strips = No terminal strips yet
empty-nav-cables = No cables yet
empty-nav-cables-text = Select the wires on a page, then choose Cable.
# PLC cards drawn before a CPU (a card is listed under its CPU, which gives it its addresses).
empty-nav-plc-no-cpu = No CPU yet
empty-nav-plc-no-cpu-text = There is no CPU for { $p0 }. A PLC module is listed here under its station, which also sets the addresses. Create a station with New station…, or place a CPU with Draw ▸ Device (search for CPU). The modules are then added to it.
empty-nav-plc = No PLC stations or modules yet
empty-nav-bus = No bus ports yet
empty-nav-fluid = No tubes yet
empty-nav-tubes = No tubes yet
empty-nav-media = No media yet
empty-nav-air = No cylinders, grippers or drives yet
empty-nav-air-text = Draw an air supply on a fluid page and the cylinders it feeds.
empty-nav-actuators = No cylinders, grippers or drives yet
empty-nav-potentials = No potentials yet
empty-nav-ips = No interruption points yet
empty-nav-structure = No structure identifiers yet
empty-nav-parts = No parts in use yet
empty-nav-blocks = No report blocks yet
badge-pending = Not counted yet
badge-waived = Waived
badge-fix = Fix
badge-not-undoable = Not undoable
find-field-text = Text
find-text = Find
find-replacement = Replace with
find-regex = Regular expression
find-match-case = Match case
find-whole-word = Whole word
find-in-selection = In selection
find-folios = Folios (comma-separated)
find-run = Find
find-replace-all = Replace all
find-close = Close
find-results = { $p0 ->
        [one] 1 result
       *[other] { $p0 } results
    }
find-no-results = No results
find-truncated = More than 10,000 results. Refine the search.
find-stale = stale
find-replaced = Replaced { $p0 }. Search again to refresh.
find-updated-fewer = { $p0 ->
        [one] Preview updated: 1 fewer result
       *[other] Preview updated: { $p0 } fewer results
    }
find-updated-more = { $p0 ->
        [one] Preview updated: 1 more result
       *[other] Preview updated: { $p0 } more results
    }
find-updated-same = Preview updated: the same results
find-not-replaced = not replaced: { $p0 }
# A result line: its subject, its field and the string; before it the folio and cell, after it the replacement or why
# it is not replaced.
find-hit = { $p0 } · { $p1 } · { $p2 }
find-hit-at = { $p0 } · { $p1 }
find-hit-replaced = { $p0 } -> { $p1 }
find-hit-not-replaced = { $p0 } ({ $p1 })
find-card-line = { $p0 } { $p0 ->
        [one] result
       *[other] results
    } on { $p1 } { $p1 ->
        [one] item
       *[other] items
    } · { $p2 } { $p2 ->
        [one] tag
       *[other] tags
    }, { $p3 } { $p3 ->
        [one] cross-reference text
       *[other] cross-reference texts
    }
chip-authored = authored
chip-inherited = inherited · { $p0 }
chip-derived = computed · { $p0 }
chip-overridden = overridden · { $p0 }
chip-frozen = frozen · { $p0 }
chip-library = library · { $p0 }
chip-generated = generated by block “{ $p0 }”
chip-varies = varies ({ $p0 })
chip-word-page = page
chip-word-inherited = inherited
chip-word-derived = computed
chip-word-override = override
chip-word-frozen = frozen
chip-word-library = library
chip-word-generated = generated
chip-word-varies = varies
chip-word-profile = profile
chip-word-no-supply = no supply
chip-word-no-protection = no protection
chip-word-no-type = no type
chip-word-potential = potential
chip-word-pin = pin
chip-word-output = output
chip-word-supply = supply
chip-word-point = point
chip-word-cable = cable
chip-word-default = default
nav-show-solenoid = { $p0 }, solenoid { $p1 }
table-nothing = No cell can be applied.
table-no-row = no row
table-no-column = no column
table-not-clearable = cannot be cleared
table-paste-too-large = too large. Paste at most { $p0 } cells of at most { $p1 } characters.
table-paste-unclosed-quote = unclosed quote in row { $p0 }
table-pattern-unclosed = unclosed brace: a `{"{"}` has no `{"}"}` (write `{"{{"}` for a literal brace)
table-pattern-stray-close = a `{"}"}` has no opening brace (write `{"}}"}` for a literal brace)
table-pattern-unknown = unknown expression {"{"}{ $p0 }{"}"}: use {"{"}n{"}"}, {"{"}n*2+1{"}"}, {"{"}n:02{"}"}, {"{"}col:<column>{"}"} or {"{"}prev{"}"}
table-pattern-number = the number in {"{"}{ $p0 }{"}"} is too large
table-pattern-column = unknown column { $p0 } in {"{"}col:{ $p0 }{"}"}
table-row-overflow = the counter overflows
table-row-negative = the counter is negative
table-row-too-long = the text is longer than 10000 characters

# The card's title of a gesture: "Preview: paste 12 cells on 12 terminals · 2 invalid".
table-preview-title = Preview: { $p0 } { $p1 } { $p2 } on { $p3 } { $p4 }
table-preview-invalid = { $p0 } · { $p1 } invalid
table-cell = cell
table-cells = cells
table-import-title = Import { $p0 }
table-import-nothing = Nothing to import: the file matches the project.
table-import-counts = { $p0 }, { $p1 }, { $p2 }, { $p3 }, { $p4 }, { $p5 }
table-import-changed = { $p0 ->
        [one] 1 cell changed
       *[other] { $p0 } cells changed
    }
table-import-kept = { $p0 ->
        [one] 1 cell kept
       *[other] { $p0 } cells kept
    }
table-import-refused = { $p0 ->
        [one] 1 cell not accepted
       *[other] { $p0 } cells not accepted
    }
table-import-unknown = { $p0 ->
        [one] 1 unknown row
       *[other] { $p0 } unknown rows
    }
table-import-missing = { $p0 ->
        [one] 1 row not in the file
       *[other] { $p0 } rows not in the file
    }
table-import-conflicts = { $p0 } conflicts
table-import-conflict-kept = 1 conflict: the project's value is kept
table-import-conflicts-kept = { $p0 } conflicts: the project's values are kept
table-import-conflict-taken = 1 conflict: the value from the file is used
table-import-conflicts-taken = { $p0 } conflicts: the values from the file are used
table-import-cell = { $p0 } · { $p1 } · “{ $p2 }” → “{ $p3 }” · { $p4 }
table-import-cell-applied = Apply uses the value from the file
table-import-cell-kept = kept: changed in the project only
table-import-cell-conflict = conflict: the project's value is kept
table-import-cell-conflict-taken = conflict: Apply uses the value from the file
table-import-cell-read-only = read-only
table-import-cell-refused = not accepted
table-import-cells = Cells
table-import-missing-rows = Rows not in the file

# The table widget (§8.1).
table-toggle = Table
table-add-terminal = + Terminal
table-add-terminal-tip = Insert a terminal before the selected row (Insert)
table-name = { $p0 } table
table-columns = Columns
table-move-left-name = Move { $p0 } left
table-move-right-name = Move { $p0 } right
table-column-first = The column is already first
table-column-last = The column is already last
table-sort-by = Sort by { $p0 }

# Doc 16a §6.21: the tooltip of a derived column's header icon.
table-derived = Computed, read-only
table-cell-row = , row { $p0 } of { $p1 }
table-cell-read-only = , read-only
table-pattern-title = Pattern fill
table-pattern-hint = Pattern
# The cell editor's line while more than one row is marked.
table-commit-all-hint = Ctrl+Enter sets all { $p0 } marked rows.
table-pattern-values = Values: { $p0 }
table-resize = Resize { $p0 } column
nav-title-devices = Devices
nav-title-connections = Connections
nav-title-strips = Terminal strips
nav-title-cables = Cables
nav-title-plc = PLC
nav-title-plc-grid = PLC grid
nav-title-bus = Bus
nav-title-fluid = Fluid
nav-title-tubes = Tube table
nav-title-media = Medium table
nav-title-air = Air consumption and force
# A header of the Air consumption and force tab, which keeps the report's order (doc 11 §5.7).
table-air-order = In the order of the report
# The line under the Air consumption and force tab's and the Tube table's grid: the first of the report's notes, every note in its tooltip.
table-notes = Notes ({ $p0 }): { $p1 }
nav-title-actuators = Actuator table
nav-title-potentials = Potentials
nav-title-ips = Interruption points
nav-title-structure = Project structure
nav-title-parts = Parts
nav-title-blocks = Report blocks
nav-title-messages = Messages
nav-tree-name = { $p0 } navigator
nav-mode-flat = Flat list
nav-mode-section = By section
nav-sort-folio = Sort by folio
nav-sort-type = Sort by type
nav-badge-consumers = { $p0 ->
        [one] 1 consumer
       *[other] { $p0 } consumers
    }
nav-badge-cpu = CPU
nav-badge-head-station = head station
nav-badge-io-device = I/O device
nav-badge-valve-terminal = valve terminal
nav-badge-io-link-master = IO-Link master
nav-badge-drive = drive
nav-badge-external-partner = external partner
nav-badge-station = station
nav-filter-hint = Filter
badge-generated = generated
badge-not-printed = not printed
badge-qet-grid = 2.65 mm
badge-current = current
nav-page-name = { $p0 } { $p1 }, page{ $p2 }
nav-node-name = { $p0 }, { $p1 }
table-sorted-ascending = { $p0 }, sorted ascending
table-sorted-descending = { $p0 }, sorted descending

# The Macros and Libraries navigators, the macro card, Save as macro… and Make variable.
nav-title-macros = Macros
nav-title-libraries = Libraries
empty-nav-macros = No macros yet
empty-nav-macros-text = Use Save as macro… in the Edit menu to store a selection in a library. The macros in the library are listed here.
empty-nav-libraries = No libraries yet
# The line at the head of the Parts and the Libraries panels: where parts are made, with the way there.
nav-parts-lead = The parts this project uses. Open Parts to create, change and manage parts.
nav-libraries-lead = The libraries and the copies in this project. Open Parts to create, change and manage parts.
nav-open-parts = Open Parts
badge-update-available = Update available
badge-index-failed = Index failed
badge-profile-unreadable = PLC profile unreadable
badge-fits-function = Fits { $p0 }'s function
badge-same-category = Same category
badge-clamps-unsized = clamp sizes not specified
nav-badge-inherited = inherited
nav-badge-override = override
pages-mode-section = Sections
pages-mode-flat = Flat
structure-tb-new-function = + Function (=)
structure-tb-new-location = + Location (+)
structure-tb-more-aspects = More aspects

# The Unplaced devices navigator, the layout place tool and Select on a panel page
# (doc 16a §5.5 HUD, §6.17 empty states, §6.20 segmented control, §7.4 chips, §8 wording).
nav-title-unplaced = Unplaced devices
empty-nav-unplaced = No panel layout yet
empty-nav-unplaced-text = Devices are listed here once the location has an enclosure.
empty-nav-unplaced-done = All devices placed
empty-nav-unplaced-done-text = Every device of { $p0 } is placed.
list-continues-row = The list continues on page { $p0 } ›
divider-place-note = Printed once section { $p0 } contains a page that is printed.
# A section among the choices of a page's Section row: $p0 its number, $p1 its title.
section-choice = { $p0 } – { $p1 }
# The toast after a move in Pages is applied: $p0 the pages or sections moved, $p1 the pages whose folio changed.
toast-moved-pages = Moved { $p0 } { $p0 ->
        [one] page
       *[other] pages
    }. { $p1 } { $p1 ->
        [one] page has a new number
       *[other] pages have new numbers
    }.
toast-moved-sections = Moved { $p0 } { $p0 ->
        [one] section
       *[other] sections
    }. { $p1 } { $p1 ->
        [one] page has a new number
       *[other] pages have new numbers
    }.
# Ruling 6: the count texts' singular.
empty-nav-terminals = No terminals yet
empty-nav-terminals-text = Use Draw ▸ Terminal… to place a terminal. It is added to the strip you choose there.

# The strip editor's scope in the filter row.
nav-scope-strip = Strip: { $p0 }
nav-scope-clear = Show every strip
nav-plc-addresses = Addresses
nav-badge-manual = manual
nav-station-view = Station view
nav-badge-not-drawn-tip = Not drawn on a page yet, so the tag shows ? instead of the page number. Draw it on a page to complete the tag.
nav-guide = Open the guide
nav-badge-in-no-plc = in no PLC
nav-badge-fix-all = Fix all
chip-go-page = Go to page { $p0 }
chip-go-page-cell = Go to page { $p0 }, { $p1 }
chip-put-here = Put it here
list-columns-title = List columns
list-rows-title = Rows of your own
list-columns-table = Columns
list-columns-column = Column
list-columns-print = Print
list-columns-heading = Heading
list-columns-width = Width
list-columns-order = Order
list-columns-kept = The choice is saved with this list, and Export list… uses the same columns. New projects get the lists of their company standard.
list-rows-table = Rows that are not in the project data, added to the rows of the list. Empty rows are left out.
list-rows-row = Row
nav-badge-estimate = estimate
