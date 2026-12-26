# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in en-GB: the window's frame: the command bar, the rail, the panes and tabs, the status bar,
# the bars of the panes, the View settings and the messages of a script. One message per key; `{ $p0 }`, `{ $p1 }`,
# ... are the arguments, always strings. The source language and the fallback of every other.

# A UI scale in per cent.
scale = { $p0 } %
min-font-off = Off
min-font-pt = { $p0 } pt
status-handle-moves-up-down = This handle only moves up and down. Press ↑ or ↓.
status-handle-moves-sideways = This handle only moves left and right. Press ← or →.
status-handle-cannot-move = The handle cannot move in that direction. The wire ends stay on their connection points and the corners stay square.
status-drawing = { $p0 } · { $p1 }
status-box = { $p0 } · { $p1 } · the box: { $p2 ->
    [one] { $p2 } pin
   *[other] { $p2 } pins
    }
status-part-changed = changed, not saved
status-part-saved = saved
status-handle-refused = The handle did not move: { $p0 }
bar-supply = Supply
status-cursor = x { $p0 } y { $p1 } mm
status-zoom = { $p0 } %

status-grid-mm = { $p0 } mm
status-grid-off = Grid off
message-no-canvas = The page cannot be shown: { $p0 }
bar-properties = Properties
bar-structure = Structure

bar-move-up = Move up
bar-move-down = Move down
bar-go-to = Go to
bar-follow-reference = Follow reference
bar-device = Device
bar-new-symbol = New symbol
new-symbol-like-last = Like the last one · { $p0 }
new-symbol-like-last-none = Like the last one
new-symbol-like-selected = Like the selected one · { $p0 }
new-symbol-like-selected-none = Like the selected one
new-symbol-in-hand = Go on with the drawing in hand · { $p0 }
new-symbol-in-hand-none = Go on with the drawing in hand
bar-parts = Parts
bar-terminal = Terminal
bar-marker = Annotate
bar-wire = Wire
bar-interruption = Interruption
bar-rotate = Rotate
bar-mirror = Mirror
bar-renumber = Renumber
renumber-menu-devices = Devices…
renumber-menu-wires = Wires…
bar-navigators = Navigators
bar-workspaces = Workspaces
commandbar-name = Command bar
commandbar-tabs = Command tabs
commandbar-app = ElektraWatt
commandbar-menu = Menu
commandbar-search = Search commands and devices
commandbar-search-key = Ctrl K
commandbar-more = More
commandbar-variants = Variants
zoom-control = Zoom
message-no-snapshot = The snapshot needs the page renderer, which this runner does not have.
message-expected-refusal = expected a refusal, but the step was accepted
message-expect-refused-inner = script.expect_refused needs `action`, an action ID, and `params` as an object
message-expected-failure = expected a failure, but the step did not fail
message-expect-failed-inner = script.expect_failed needs `action`, an action ID other than script.expect_refused and script.expect_failed, and `params` as an object

# The window, the start page, the page view.
window-title = { $p0 } - ElektraWatt
window-title-start = ElektraWatt

# The status bar.
status-hint-start = No project open
status-page = { $p0 } ({ $p1 } of { $p2 })
status-saved = saved
status-unsaved = *
status-read-only = read-only: { $p0 }
status-language = EN
workspace-schematic = Schematic
workspace-plc = PLC
workspace-fluid = Fluid power
language-en = English
language-nl = Nederlands
theme-system = Follow the system
theme-light = Light
theme-dark = Dark
theme-hc-dark = High contrast dark
theme-hc-light = High contrast light
density-comfortable = Comfortable
density-compact = Compact
pane-pages = Pages
pane-page-view = Page view
# The panes of the screens that cover the window, which F6 goes through.
pane-start-side = Start page, side column
pane-flow = This step
pane-status-bar = Status bar
pane-parts-list = List of parts
pane-parts-sheet = Sheet of the part
pane-editor-outline = Symbol overview
pane-editor-drawing = Symbol drawing
pane-editor-properties = Symbol properties

# The property grid.
pane-properties = Properties
bar-lists-parts = Parts list
bar-lists-order = Order list
bar-lists-wire-table = Wire colours and sizes
bar-lists-wires = Wire list
bar-package = Package
bar-lists-assembly = Assembly lists
bar-lists-cut = Cut list
bar-lists-consumables = Consumables
pane-jobs = Jobs
status-notifications = Notifications { $p0 }
status-job = { $p0 } { $p1 } %
status-job-phase = { $p0 }: { $p1 }

# Doc 16a §6.5: the filter field's trailing clear button.
filter-clear = Clear the filter

# find and replace.
pane-find = Find and replace
status-tip-zoom = The wheel zooms at the pointer. Shift+wheel pans sideways. Drag with the middle button, or with Space held, to pan. { $p0 } fits the page. Use View ▸ Mouse wheel scrolls to pan with the wheel.
status-tip-zoom-scrolls = The wheel pans. Ctrl+wheel zooms at the pointer. Drag with the middle button, or with Space held, to pan. { $p0 } fits the page.
bar-draw-plug = Draw plug
bar-plug-ports = Plug ports
bar-add-sensors = Sensors
bar-actuators = Actuators

# The tab group's menu of every tab.
dock-all-tabs = All tabs

# Doc 16a §5.7: the bottom dock's close button.
dock-close = Close the bottom dock

# Doc 16a §5.4: the tooltip of a pane's heading, its drag handle.
dock-heading-drag = Drag to move this pane
chips-label = Not on this page:
tab-title = { $p0 } { $p1 }
tab-close-name = Close { $p0 }
status-cursor-cell = { $p0 } · x { $p1 } y { $p2 } mm
status-hint-link = Click to go to { $p0 }

# The status bar's link hint, with the key of `nav.follow` from the keymap.
status-hint-follow = Click or press { $p1 } to go to { $p0 }
status-hint-draw = Click or { $p0 }: draw it
status-hint-follow-none = Click or use Page ▸ Follow cross-reference to go to { $p0 }
status-hint-link-external = Link to another project

# The Preview tab, the renumber dialogs, the history panel and the purge step.
pane-preview = Preview
pane-history = History
status-put-away-undo = Undo only cleared what was on the pointer. Use Undo again to undo the last step.
status-put-away-redo = Redo only cleared what was on the pointer. Use Redo again to redo the next step.

# The rails, Properties' Main and Advanced, the status bar (doc 16a §5.4, §5.8, §6.8).
rail-project = Project
rail-symbols = Symbol browser
rail-parts = Device browser
rail-pages = Pages
rail-devices = Devices
rail-views = Pages or devices
# A rail entry's name with its badge's count (doc 16a §5.4: the Libraries entry's copies with an update).
rail-badge-updates = { $p0 ->
        [one] { $p1 }, 1 update available
       *[other] { $p1 }, { $p0 } updates available
    }
status-ready = Ready
# The state field after Help ▸ Tutorials without an installed guide.
status-guide-missing = The guide is not installed with this copy of the program
status-selected = { $p0 } selected
status-findings-errors = { $p0 ->
        [one] 1 error
       *[other] { $p0 } errors
    }
status-findings-warnings = { $p0 ->
        [one] 1 warning
       *[other] { $p0 } warnings
    }
status-findings-infos = { $p0 ->
        [one] 1 info
       *[other] { $p0 } infos
    }

# The findings not counted yet, counted apart; they end when the tab leaves the page.
status-findings-pending = { $p0 ->
        [one] 1 not counted yet on this page
       *[other] { $p0 } not counted yet on this page
    }
status-renderer-why = The canvas is drawn by the CPU
status-bar-saved = Saved
status-bar-unsaved = Unsaved changes
status-bar-not-taken = { $p0 ->
        [one] 1 text not applied
       *[other] { $p0 } texts not applied
    }
status-revision-released = { $p0 } released { $p1 }
status-revision-released-undated = { $p0 } released
status-revision-open = { $p0 } open
status-revision-approved = { $p0 } approved
status-revision-unknown = { $p0 } · a status from a newer version
status-revision-unchanged = { $p0 } · no page changed since { $p1 }
status-revision-changed = { $p0 ->
        [one] { $p1 } · 1 page changed since { $p2 }
       *[other] { $p1 } · { $p0 } pages changed since { $p2 }
    }
status-revision-tip = The project revision. Click to show all revisions with their dates and changes.
splitter-name = Resize { $p0 } and { $p1 }
bar-rail = Rail
bar-duct = Duct
bar-auto-fill = Auto-fill rail
tab-title-list-page = { $p0 } · page { $p1 } of { $p2 }
bar-enclosure = Enclosure
language-name = English
pane-glossary = Glossary
status-driver-missing = Merge driver not configured
status-driver-tip = Set up the merge driver, so that git merges the project files record by record
bar-cable = Cable
bar-wire-numbers = Wire numbers
bar-report = Report
bar-revision-set-author = Set author
bar-revision-approve = Approve
bar-revision-release = Release

# A card that waits for Apply, in the status bar and on the Preview tab.
status-waiting = { $p0 ->
        [one] 1 change not applied yet
       *[other] { $p0 } changes not applied yet
    }
status-waiting-open = A preview is open
status-waiting-tip = Show the Preview to apply the changes
bar-new-station = New station
bar-rack = Rack
bar-attach-cards = Attach modules
bar-plc-export = Export to PLC
bar-plc-import = Import from PLC
bar-addresses = Addresses
bar-addresses-at-terminals = Addresses at terminals
bar-instrument-list = Instrument list
bar-bus-page = New bus page
bar-fluid-page = Fluid page
bar-fluid-symbol = Fluid symbol
bar-fluid-part-new = New part
bar-guide = Guide
commandbar-workspaces = Workspace
status-panel-front = The { $p0 } panel was already open. It is now in front.
bar-plc-module-replace = Replace
bar-plc-module-remove = Remove
bar-plc-module-draw = Draw on page
bar-plc-module-move = Move to page
bar-plc-module-goto = Go to page
bar-plc-module-place = Place here
bar-plc-module-left = Move left
bar-plc-module-right = Move right

# New project, the templates and the check level.
window-title-template = Company standard: { $p0 } - ElektraWatt
bar-templates = Standards
bar-save-as-template = Save as standard
bar-check-level = Check level

# Text styles (Project ▸ Text styles…).
bar-text-styles = Text styles

# F1 opens the help for what is under the hand; the status bar says what it opens.
status-help = F1: { $p0 }

# A name with its shortcut, in a tooltip ("Back (Alt+Left)").
name-with-key = { $p0 } ({ $p1 })
# A control that cannot run, in its tooltip: its name, then why.
name-refused = { $p0 }: { $p1 }
# A name with how many it holds ("Tags (11)").
name-with-count = { $p0 } ({ $p1 })
# A disabled palette entry as a reader names it: its label, then why.
palette-entry-refused = { $p0 }. { $p1 }
# The accessible name of a command's chevron.
commandbar-variants-of = { $p0 } Variants
# The first-run step line: its number, how many there are, and its title.
firstrun-step = { $p0 } / { $p1 }: { $p2 }
# The accessible name of a navigator row's name field.
navigator-rename-row = Rename { $p0 }
# A job's heading: its kind and what it makes.
job-name = { $p0 } { $p1 }
# The keymap's "where" cell with what it notes ("Canvas · Changed").
keymap-where-note = { $p0 } · { $p1 }
# A refused key: the key, then the action it was for.
keymap-chord-action = { $p0 } ({ $p1 })
# The accessible name of an undone history entry.
history-entry-redo = { $p0 }, { $p1 }
# A changed record's line: its change word, its kind, its label and its changed fields in brackets.
preview-change-line = { $p0 } { $p1 } { $p2 }{ $p3 }
# A table cell's accessible name: its column and its text; with a manual address, that it is manual.
table-cell-name = { $p0 } { $p1 }
table-cell-manual = { $p0 }, { $p1 }
# An inline card's strip: its title and its summary.
card-strip = { $p0 } · { $p1 }

## The file dialogs of Rework list…

prompt-open-archive-title = Compare with an archive
prompt-save-rework-title = Export the rework list
prompt-rework-name = rework.xlsx
prompt-label-folder-title = The folder for the label files
prompt-package-title = The package for the workshop
