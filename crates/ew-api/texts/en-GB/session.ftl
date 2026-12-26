# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of `ew-api` in en-GB: what the session refuses or names: the edits of a table, the part editor, the find
# pane's fields, the symbol importers, the libraries' states. One message per key; `{ $p0 }`, `{ $p1 }`, ... are the
# arguments, always strings. The source language and the fallback of every other.

ports-plugged-with = Plugged { $p0 } with { $p1 }.
ports-plugged-none-fits = Plugged { $p0 }. No plug part fits { $p1 }: make one in Parts, then Propose fittings… gives it to them.
ports-plugged-no-size = Plugged { $p0 }. Its part names no thread or push-in size for these ports: give them one in Parts.
ports-first = ports { $p0 } of { $p1 }
ports-first-one = port { $p0 } of { $p1 }
ports-next = ports { $p0 } of { $p1 }
ports-next-one = port { $p0 } of { $p1 }
ports-and = {" and "}
error-part-length = “{ $p0 }” is not a length: give millimetres, as 45 or 22.5.
error-part-lengths-comma = “{ $p0 }” can be read as one size or as two: put a space between two sizes, and a point in a size such as 6.35.
error-part-above-zero = For { $p0 }, give a length larger than 0 mm, such as 32.
error-part-hole-incomplete = Hole { $p0 } needs { $p1 }.
part-hole-cell-x = its X
part-hole-cell-y = its Y
part-hole-cell-kind = its kind
part-hole-cell-size = its size
part-hole-and = {" and "}
error-part-cell-needed = Row { $p0 } needs a value here: only a value that may stay empty can be left out.
error-part-value-needed = Give { $p0 } too: the part cannot be saved with the other values and without it.
error-part-row-twice = Row { $p0 } gives the { $p1 } { $p2 }, as an earlier row does: give each row its own.
error-part-row = Row { $p0 }, { $p1 }: { $p2 }.
error-parts-written-partly = { $p0 } saved; { $p1 } not saved, as their library could not be written: { $p2 }
error-part-gland-incomplete = A gland needs its thread and the smallest and largest cable it seals.
error-part-gland-range = The largest cable a gland seals cannot be smaller than the smallest.
error-part-range-end = A range of positions needs both its fewest and its most positions: fill in both, or empty both for a valve terminal of one size.
error-order-code-names-part = Order code { $p0 } orders { $p1 } in the parts list: remove it in Properties' Order codes.
error-order-code-text = { $p0 } cannot be an order code: an order code is one line of text.
label-order-code = Order code { $p0 }
error-part-hole-off = Hole { $p0 } at { $p1 }, { $p2 } mm lies off the front, which is { $p3 } × { $p4 } mm: its centre is measured from the front's bottom-left corner.
error-part-front-round = A round front needs the same Width and Height: give both in Size and mounting, or choose Rectangle.
error-part-outline-locked = A part from a library keeps its front view: Import outline… changes a project's own part or a new one.
error-part-outline-unreadable = { $p0 } cannot be read: { $p1 }
error-part-accessory = No part is numbered { $p0 }
# A number typed for a part: $p0 the number, $p1 the makers that have it, $p2 the first of them before the number.
error-part-several-makers = Several makers have the number { $p0 }: { $p1 }. Write the maker before the number: { $p2 }.
error-stock-kind = { $p0 } is no wire, ferrule, marker or cable gland: the stock keeps only those
error-stock-gone = The part is not in its library any more: it cannot join the stock
# What followed from a change of the workshop stock, a sentence each: $p0 a part number, $p1 the cables' tags.
stock-follows-gland = The gland is now { $p0 } for { $p1 }.
stock-follows-no-gland = No gland of the stock seals { $p0 } now.
stock-follows-hole = The hole no longer fits the gland for { $p0 }: Check finds it, and its fix makes it the gland's size.
# $p0 the kind of part in the plural ("Ferrules"), $p1 part numbers.
stock-follows-taken = { $p0 } now taken: { $p1 }.
stock-follows-dropped = { $p0 } no longer taken: { $p1 }.
stock-follows-nothing = Nothing in the project changed with it.
error-part-accessory-kind = { $p0 } is no accessory: a wire, ferrule or marker is counted from the wires. Add it to the workshop stock instead, on its sheet in Parts.
reason-no-terminal-def = The project has no terminal definition to insert
reason-no-accessory-part = The project has no part for this accessory; embed one first
refusal-accessory-none-end-plate = No end plate is in Parts yet. Make one in Parts (kind Accessory, accessory kind End plate), or choose a part.
refusal-accessory-none-partition = No partition plate is in Parts yet. Make one in Parts (kind Accessory, accessory kind Partition plate), or choose a part.
refusal-accessory-none-cover = No cover is in Parts yet. Make one in Parts (kind Accessory, accessory kind Cover), or choose a part.
refusal-accessory-none-marker = No marker carrier is in Parts yet. Make one in Parts (kind Accessory, accessory kind Marker carrier), or choose a part.
refusal-accessory-unsaid-end-plate = No part in Parts says it is an end plate. Name a part, or set a part's Accessory kind in Parts.
refusal-accessory-unsaid-partition = No part in Parts says it is a partition plate. Name a part, or set a part's Accessory kind in Parts.
refusal-accessory-unsaid-cover = No part in Parts says it is a cover. Name a part, or set a part's Accessory kind in Parts.
refusal-accessory-unsaid-marker = No part in Parts says it is a marker carrier. Name a part, or set a part's Accessory kind in Parts.
note-accessory-unsaid-end-plate = No part in Parts says it is an end plate. Choose one under Kind not said, or set its Accessory kind in Parts.
note-accessory-unsaid-partition = No part in Parts says it is a partition plate. Choose one under Kind not said, or set its Accessory kind in Parts.
note-accessory-unsaid-cover = No part in Parts says it is a cover. Choose one under Kind not said, or set its Accessory kind in Parts.
note-accessory-unsaid-marker = No part in Parts says it is a marker carrier. Choose one under Kind not said, or set its Accessory kind in Parts.
# $p0 a part number, $p1 the kind the part says, $p2 the kind it is named for (accessory-kind-a-*).
refusal-accessory-other-kind = { $p0 } is { $p1 }, not { $p2 }.
accessory-kind-a-end-plate = an end plate
accessory-kind-a-partition = a partition plate
accessory-kind-a-cover = a cover
accessory-kind-a-marker = a marker carrier
refusal-strip-nothing = nothing to edit
refusal-strip-no-accessory = the strip has no accessory { $p0 }
refusal-strip-accessory-part = an accessory needs a part
refusal-strip-accessory-kind = “{ $p0 }” is not one of { $p1 }
refusal-strip-end-bracket = { $p0 }'s end brackets come from its rail, one at each end. Choose their part on an End bracket row.
refusal-strip-no-bracket = { $p0 } has no end bracket part to leave off.
refusal-strip-gesture-alone = an insert or a move is a gesture of its own
refusal-strip-no-part = the project has no part “{ $p0 }” of kind { $p1 }
refusal-strip-no-part-either = the project has no part “{ $p0 }” of kind { $p1 } or { $p2 }
refusal-strip-not-strip = the device is not a terminal strip
refusal-strip-not-terminal = the row is not a terminal
refusal-strip-terminal-strip = the terminal's strip is not a strip
refusal-strip-insert-count = insert at least one terminal
refusal-strip-designation-one = a designation names one terminal
refusal-strip-unknown = the project has no terminal strip { $p0 }; choose one of the list, or New strip
table-accessory-row = accessory row
table-pos-move = move rows with Alt+Up and Alt+Down
table-no-bridge = the terminal has no bridge
table-bridge-how = mark the rows of two or more terminals of the strip and press F2 in this column, or choose Bridge terminals in a terminal's menu on the page
reason-swap-two-cores = Mark two cores of one cable
reason-swap-cores-unwired = Neither core has a connection
# A damaged copy written from its library, with the version written.
refusal-words-copy-at-version = { $p0 } at version { $p1 }
refusal-words-part-kind = { $p0 }
refusal-words-cp-other-page = a connection point of another page
# The property grid's own parse errors: a typed value that is not one of its field's type.
refusal-input-scale = “{ $p0 }” is not a scale; type 1:n with n a whole number from 1 to 4294967295
refusal-input-decimal = “{ $p0 }” is not a decimal number
# A number too large or too small for any value.
refusal-input-out-of-range = “{ $p0 }” is out of range
refusal-input-awg = “{ $p0 }” is not an AWG size
refusal-input-mm = “{ $p0 }” is not a length: type millimetres (at most 6 decimals), or the length with its unit, such as 2 m or 35 cm
refusal-input-rect = “{ $p0 }” is not a rectangle: type its place and its size in millimetres, such as 20, 15 mm · 60 × 40 mm
refusal-input-point = “{ $p0 }” is not a point: type its two coordinates in millimetres, such as 20, 15 mm
refusal-input-colour-alias = “{ $p0 }” is not a colour code; did you mean { $p1 } { $p2 }? Accepted: { $p3 }
refusal-input-colour = “{ $p0 }” is not a colour the program knows; type a code ({ $p1 }) or a name such as blue
refusal-input-colour-none = give one or two colour codes
refusal-input-colour-count = a colour has one or two codes
refusal-input-text-control = a text has no line breaks or control characters
refusal-input-yes-no = “{ $p0 }” is not yes or no
refusal-input-whole = “{ $p0 }” is not a whole number
refusal-input-bus-address = “{ $p0 }” is no bus address: type a station number, a PROFINET name with its IP address, pos and alias (EtherCAT), port and number (IO-Link), or TBD
refusal-input-range = { $p0 } is out of range: a value must lie between { $p1 } and { $p2 }
refusal-input-below = { $p0 } is below { $p1 }
refusal-input-above = { $p0 } is above { $p1 }
refusal-input-no-unit = “{ $p0 }” has no unit; units: { $p1 }
refusal-input-ac-dc = “{ $p0 }”: type the number and its unit alone, such as 24 V; DC or AC is a potential's type, set at its definition
# A typed function or location that is not read ($p0 its aspect, a noun with a capital; $p1 as typed).
typed-node-missing = { $p0 } “{ $p1 }” is not in the project. Make it in Project structure first; one below another is written after it, such as { $p2 }A1{ $p2 }B2.
typed-node-several = { $p0 } “{ $p1 }” is more than one in the project: write one of { $p2 } whole.
typed-node-other-aspect = “{ $p0 }” starts with { $p1 }, the sign of { $p2 }; { $p3 } starts with { $p4 }.
refusal-input-form = no form of the project is called “{ $p0 }”; its forms: { $p1 }
library-form-frame = Frame
library-form-title-block = Title block
library-form-cover = Cover
library-form-divider = Section divider
library-form-report = Report page
library-form-label = Label
library-form-other = Form
library-form-named = { $p0 } { $p1 }
library-form-own-landscape = { $p0 } { $p1 } landscape, on { $p2 }
library-form-own-portrait = { $p0 } { $p1 } portrait, on { $p2 }
library-form-on-no-page = no page
library-form-numbered = { $p0 } ({ $p1 })
refusal-input-shown = this field is shown, not edited
refusal-tech-value = { $p0 } does not read as a technical value ({ $p1 }): type a number with its unit, such as 16 A, or a word, such as C
refusal-tech-value-device = the device is not in the project
refusal-input-no-part-copy = the project has no part copy “{ $p0 }”
# A part number typed where only parts of one kind go, such as an enclosure's in a wire's Wire part.
refusal-input-part-other-kind = { $p0 } is a part of another kind: choose one from the list
error-no-part = The project has no part with the part number { $p0 }: choose one of the project's parts from the list
# A word typed in the window that is not one of an enumerated field's, the field's words listed as the window
# shows them.
error-not-one-of = “{ $p0 }” is not one of the choices: { $p1 }.
# A word of a file that is not one of an enumerated field's, the values listed as a file holds them: a field's
# (a part's sheet, a row of a parts table), a column's (a table round trip).
refusal-input-not-a-value = “{ $p0 }” is not one of this field's values: { $p1 }
refusal-input-not-a-column-value = “{ $p0 }” is not one of the values: { $p1 }
refusal-input-ambiguous = “{ $p0 }” reads in more than one way: write it so that it reads one way
# A typed number that reads two ways: $p1 and $p2 are its two readings, in the decimal mark of who typed it.
refusal-input-two-readings = “{ $p0 }” can mean { $p1 } or { $p2 }. Type the one you mean.
refusal-input-quantity = “{ $p0 }” is not a quantity above 0
refusal-input-not-a-field = “{ $p0 }” is not a field of { $p1 }
refusal-input-plc-address = give an address (for example Q0.1), auto, excluded or tbd
refusal-input-plc-target = “{ $p0 }” names no device with a function to target
refusal-ref-not-uuid = “{ $p0 }”: not a UUID
refusal-ref-no-record = “{ $p0 }”: the project has no such record
refusal-ref-section-number = “{ $p0 }”: a section number is a whole number
refusal-ref-no-section = The project has no section { $p1 } yet: make it with New section… (the folder button over the Pages list, or Page ▸ New section…), then choose it here.
refusal-ref-no-folio = “{ $p0 }”: no drawn page has this folio label
refusal-ref-folio-many = “{ $p0 }”: { $p1 } matches (more than one drawn page has this folio label); use `id:<uuid>`
refusal-ref-no-tag = “{ $p0 }”: no device prints this tag
refusal-ref-no-tag-forms = “{ $p0 }”: no device prints this tag; a reference is a tag (`-101Q1`, a terminal as `-X1031:5`), `tag:<tag>`, `section:<number>`, `folio:<label>` or `id:<uuid>`
refusal-ref-ambiguous = “{ $p0 }” is ambiguous: { $p1 } devices print this tag ({ $p2 }); name one by its full designation or its `id:<uuid>`
refusal-ref-candidate = { $p0 } as “id:{ $p1 }”
refusal-ref-not-text = `ref` is a text `<kind>:<value>`
# A tag file exported while no import from the PLC software has set the module starts.
plc-export-unconfirmed = No import has set the module starts yet, so the addresses are the project's own: check them in the PLC software, or import its file with Import from PLC
refusal-input-plc-slot = “{ $p0 }” is not a slot; give a slot number (3), a rack and a slot (1.3) or auto
refusal-input-metres = “{ $p0 }” is not a length in metres (for example 12.5 m)
# A clipboard fragment that does not read: its kind of failure and each line's reason.
refusal-fragment-not = the clipboard holds no ElektraWatt fragment
refusal-fragment-newer = copied from a newer ElektraWatt, which writes a newer format ({ $p0 })
refusal-fragment-too-large = the fragment is too large: { $p0 }
refusal-fragment-line = fragment line { $p0 }: { $p1 }
refusal-fragment-bytes = larger than { $p0 }
refusal-fragment-line-bytes = line { $p0 } is longer than { $p1 }
refusal-fragment-line-depth = line { $p0 } nests deeper than { $p1 }
refusal-fragment-records = more than { $p0 } items
refusal-fragment-object = a line of a fragment is a JSON object
refusal-fragment-header-line = line 2 is the `$fragment` header
refusal-fragment-older = copied from an older ElektraWatt format; open and save that project with this version first
refusal-fragment-kind = a record of kind { $p0 } is not pasted (only devices, functions, representations, connections, junctions, potential definitions, medium definitions, media, page items and structure boxes)
refusal-fragment-id-twice = the record's ID is listed twice
refusal-fragment-unknown-line = an unknown `$` line
refusal-fragment-no-kind = a line without `$k` is no record
refusal-fragment-no-header = the `$fragment` header is missing
refusal-fragment-header-object = the `$fragment` header is an object
refusal-fragment-header-member = the header has no “{ $p0 }”
refusal-fragment-format-text = `format` is a text
refusal-fragment-format-version = `format` { $p0 } is no version
refusal-fragment-project = `project` is a UUID
refusal-fragment-grid = `grid` is [num, den] of positive integers
refusal-fragment-page-kind = `page_kind` is a text
refusal-fragment-anchor = `anchor` is [x, y] in nm
refusal-fragment-ghost = `ghost` is a list of [x0, y0, x1, y1]
refusal-fragment-free = `free` is a list of indices of `ghost`'s rectangles
refusal-fragment-node-object = `$node` is an object
refusal-fragment-node-members = `$node` has the members id, aspect, path and aliases
refusal-fragment-node-needs = `$node` needs an ID, an aspect and a path
refusal-fragment-name-needs = `$name` has the members id and name, an ID and a text
refusal-fragment-node-aliases = `aliases` is a list of texts
refusal-page-copy-page-twice = the page is named twice
refusal-page-copy-grids = the copied pages use different connection grids; copy the pages of each grid on their own
refusal-page-copy-code = { $p0 } is not a structure code
refusal-page-copy-ip-join = the copy's interruption points { $p0 } would join the points they were copied from; give them other names under Rename (for example { $p1 } = { $p1 }.2)
refusal-macro-value-set-none = no value set “{ $p0 }”: the macro has none
refusal-macro-value-set-unknown = no value set “{ $p0 }”: the macro has { $p1 }
# revision.approve, revision.release and project.assets.purge: the refusals of ew-api's own.
refusal-revision-approve-direct = the approval is recorded only by Approve revision… on the saved project, which runs the release gate first
refusal-revision-release-direct = the release is written only by Release revision…, after the release gate, the as-built archive and the git tag
refusal-purge-read-only = the project is open read-only; a purge needs a project open for editing
refusal-purge-quarantined = the project has quarantined lines in { $p0 }; repair them before a purge
refusal-purge-unsaved = the project has unsaved changes; save before a purge
refusal-purge-recovery = a crashed session left unsaved changes in its journal; recover or discard them before a purge
refusal-purge-incomplete = the last save is incomplete; it completes first
refusal-purge-external = the project changed on disk; merge the change first
refusal-purge-stale = { $p0 } of the listed images can no longer be purged; preview again; nothing was removed
# The form for one image.
refusal-purge-stale-one = 1 of the listed images can no longer be purged; preview again; nothing was removed
refusal-purge-unreadable = a file of the project could not be read; nothing was removed
refusal-purge-save = the save that removes the images failed: { $p0 }
refusal-purge-human-only = the purge is human-only: confirm it in ElektraWatt or with ew project assets purge on a terminal; nothing was removed
# Update from library of the damaged library copies: the refusals of ew-api's own.
refusal-update-copies-no-library = no library on this computer holds a readable version of { $p0 }; nothing was written
refusal-update-copies-misfit = the libraries' versions of the damaged copies do not fit the project, which would then not open; nothing was written
refusal-update-copies-locked = another session holds the project; nothing was written
refusal-update-copies-read-only = the project can only be opened read-only, for a reason other than its damaged library copies; nothing was written
refusal-update-copies-findings = the project has other integrity findings, which keep it read-only; nothing was written
refusal-update-copies-save = the update could not be written: { $p0 }
saveerr-read-only = the project is read-only
saveerr-lock-lost = the project was opened for editing somewhere else
saveerr-external = the project changed on disk
saveerr-failed = a file could not be written; nothing changed on disk
saveerr-incomplete = the save is incomplete and completes on the next open
saveerr-pending = an earlier save is still incomplete
saveerr-generation-limit = this project has been saved the greatest number of times its format allows; save it to a new folder (Save as…), which starts the count again
saveerr-other = the project could not be written
props-position-number = Type a valve position, such as 2.
props-position-no-terminal = The valve sits on no valve terminal: place it inside the valve terminal's box, or use Add valve on the valve terminal's menu.
props-supply-no-mark = The point has no supply mark: right-click it and choose Supply comes in here… first.
refusal-layout-length = Type a length in millimetres, such as 158.5.
refusal-variant-no-part = The device has no part with variants.
refusal-variant-unknown = { $p0 } has no variant { $p1 }; choose one of the list.
refusal-length-no-holder = No length is set: a bridge, a cable's core and a stretch that several wires share have no length of their own. Select wires only.
refusal-end-no-holder = This wire has no connection of its own to hold its end: every connection of it is shared with another wire.
refusal-end-treatment-unknown = { $p0 } is no end treatment; choose ferrule, twin ferrule, ring lug or bare.
refusal-end-part-unknown = The project holds no ferrule or ring lug part { $p0 }; choose one of the list.
refusal-gland-part-unknown = The project holds no gland part { $p0 }: choose a gland with Choose part….
fill-not-no-part = no part yet: give it one with Choose part…
fill-not-stated = its part { $p0 } does not say what it mounts on: set Mounts on in Parts
fill-not-otherwise = { $p0 }, not on a rail
refusal-layout-length-comma = Type a length in millimetres, such as 158,5.
refusal-layout-lengths-two = Type two lengths in millimetres, such as 40, 740.
refusal-layout-hole-row = That row names no hole of the pattern.
refusal-layout-lengths-two-comma = Type two lengths in millimetres, such as 40; 740.
refusal-layout-lengths-three = Type three lengths in millimetres, such as 10, 20, 0.
refusal-layout-lengths-three-comma = Type three lengths in millimetres, such as 10; 20; 0.
refusal-layout-length-above-zero = Type a length above 0 mm.
refusal-layout-tube-no-port = The tube ends at no port to define its medium at.
refusal-layout-device-no-fluid-port = The device has no fluid port to define its medium at.
refusal-input-pressure = “{ $p0 }” is no pressure: type a number of bar, such as 6; a vacuum is below zero, such as -0.9
refusal-layout-medium-not-here = No medium is defined here: what is carried comes through the valves. Take it off at the air supply it comes from.
refusal-layout-medium-choose = Choose one of the project's media.
refusal-layout-placement-gone = The placement is no longer in the project.
refusal-layout-carrier-gone = The carrier is no longer in the project.
refusal-layout-page-gone = The page is no longer in the project.
refusal-layout-choose-flip = Choose Normal or Flipped.
refusal-layout-choose-angle = Choose 0°, 90°, 180° or 270°.
refusal-layout-choose-yes-no = Choose yes or no.
refusal-layout-choose-hinge = Choose Left or Right.
refusal-layout-choose-corner = Choose the corner the holes are measured from, or the project's.
surface-alike = { $p0 } ({ $p1 })
surface-datum-project = The project's: { $p0 }
refusal-layout-choose-labels = Choose Tags, Item numbers, Both or Tags or numbers.
refusal-layout-choose-label-mode = Choose Abbreviated or Full.
refusal-layout-row-not-here = This row cannot be changed here.
refusal-layout-placement-no-part = { $p0 } uses no part { $p1 }: this row chooses which of its parts stands here. Replace part… in this placement's menu gives it another part.
refusal-layout-no-rail-part = The project has no rail part { $p0 }.
refusal-layout-no-duct-part = The project has no duct part { $p0 }.
refusal-layout-surface-gone = That surface no longer exists; choose one of the list.
refusal-layout-no-surface = The project has no surface { $p0 }; choose one of the list.
refusal-layout-surface-many = More than one surface reads { $p0 }; choose one of the list.
refusal-layout-surface-first = Choose the surface first.
find-field-function-text = Function text
find-field-tag = Tag
find-field-property = Property
find-field-title = Title
find-field-description = Description
find-field-process-tag = Process tag
find-field-part-number = Part number
# Why a search cannot run, in words, never the parser's own text.
find-error-regex = The regular expression cannot be used: check its brackets, repeats and escapes, or make it simpler
find-error-too-long = The regular expression is longer than { $p0 } characters
# Find's page, Go to page and every other place a folio names no page.
error-no-folio = No page has the folio “{ $p0 }”.
find-fixed-frozen-tail = the tag shown does not end with its frozen text
find-fixed-derived = the tag is computed: change the numbering or freeze the tag
find-fixed-quantity = a quantity: edit it in Properties
find-fixed-library-copy = a copy of a library part: update it from the library
find-fixed-prefix = the match reaches into the structure prefix or the :cp suffix: change the structure
find-fixed-key = the match reaches into the property's key: edit it in Properties
find-fixed-merge = the replacement would merge with the text beside what is stored: edit it in Properties

# A cell whose row has no record of the column's kind (a CP-only potential's definition cells).
table-no-record = no record of this kind
table-define-alone = a potential without a definition is defined on its own row alone

# A potential's name, type or voltage typed on it, in Properties and in the Potentials table (doc 08 §14.4).
refusal-potential-unnamed = Give this potential a name or a type first, such as 24V or L+.
refusal-potential-voltage = “{ $p0 }” is not a voltage. Type a number and V, such as 24 V DC.

# The other read-only reasons of a table cell (`cell_reason`, §8.2's precedence).
table-reason-derived = computed
table-reason-generated = generated
table-reason-no-command = not editable in this table
table-reason-end-outside = made outside the project
table-reason-end-shared = shares every connection with another wire: none of its own holds its end
table-reason-property-grid = edit in the property grid

# A strip-editor or a potential's defining cell in a table round trip.
table-reason-window = edit in the window

# The texts of table mode's pure rule, which `ew-api` hands as keys (`output::table_edit`).
table-same-record = same record as row { $p0 }
table-same-bridge = same bridge as row { $p0 }
table-gesture-edit = edit
table-gesture-fill-down = fill down
table-gesture-pattern-fill = pattern fill
table-gesture-paste = paste
table-gesture-clear = clear

# The word of a navigator's table rows, singular and plural (the Messages pane's rows are findings).
table-row-pages = page
table-rows-pages = pages
table-row-devices = device
table-rows-devices = devices
table-row-connections = connection
table-rows-connections = connections
table-row-strips = terminal
table-rows-strips = terminals
table-row-cables = conductor
table-rows-cables = conductors
table-row-plc = channel
table-rows-plc = channels
table-row-bus = port
table-rows-bus = ports
table-row-tubes = tube
table-rows-tubes = tubes
table-row-media = medium
table-rows-media = media
table-row-air = row
table-rows-air = rows
table-row-actuators = actuator
table-rows-actuators = actuators
table-row-potentials = potential
table-rows-potentials = potentials
table-row-ips = interruption point
table-rows-ips = interruption points
table-row-structure = structure node
table-rows-structure = structure nodes
table-row-parts = part
table-rows-parts = parts
table-row-blocks = report block
table-rows-blocks = report blocks
table-row-unplaced = unplaced device
table-rows-unplaced = unplaced devices
table-row-macros = macro
table-rows-macros = macros
table-row-libraries = library item
table-rows-libraries = library items
table-row-messages = finding
table-rows-messages = findings
hint-address-profibus = PROFIBUS DP: the station address, 0 to 126, such as 3; TBD while it is open
hint-address-profinet = PROFINET: the device name, a space and the IP address, such as plc1 192.168.0.1; TBD while it is open
hint-address-ethercat = EtherCAT: pos and the position after the coupler, or alias and the alias, such as pos 2; TBD while it is open
hint-address-io-link = IO-Link: port and the master's port, such as port 3; TBD while it is open
hint-address-other = The address as its bus writes it; TBD while it is open, empty for none
badge-source-missing = Only in this project
badge-deprecated = Deprecated
badge-local-fork = Local fork
reason-part-edit-target = Select a device with a part, or a part in the Libraries navigator
reason-part-no-manufacturer = A part needs a manufacturer
reason-part-no-number = A part needs a part number
reason-part-unit = Choose the unit: piece, m or set
reason-part-unchanged = Nothing to save: the part is unchanged
error-part-tech-key = “{ $p0 }” is no name for a technical value
error-part-tech-unit = “{ $p0 }” is no value in { $p1 }: give it in { $p1 }, as 7.5 or 7.5 k{ $p1 }.
error-part-tech-twice = { $p0 } is given twice
replace-moves = { $p0 } move up to { $p1 } along their rail, to make room.
replace-leaves-rail = { $p0 } leaves its rail: it waits among the unplaced devices, the rest untouched.
replace-keeps-face = { $p0 } keeps its place on { $p1 }.
replace-leaves-face = { $p0 } leaves { $p1 }: it waits among the unplaced devices.
replace-block-leaves-rail = { $p0 } of { $p1 } leaves its rail with the added part; { $p1 } stays where it stands.
replace-block-leaves-face = { $p0 } of { $p1 } leaves { $p2 } with the added part; { $p1 } stays where it stands.
replace-block-leaves-rail-too = { $p0 } of { $p1 } leaves its rail along with { $p1 }.
replace-block-leaves-face-too = { $p0 } of { $p1 } leaves { $p2 } along with { $p1 }.
replace-layout-same = Nothing on the layout moves.
replace-size = { $p0 }: { $p1 } → { $p2 }
replace-pins-elsewhere = Nothing moves along the rail; the pins of { $p0 } stand elsewhere, as the part places them.
replace-overlaps = { $p0 } overlaps { $p1 }.
replace-bracket-overlaps = An end bracket of { $p0 } overlaps { $p1 }.
replace-past-end = { $p0 } stands past the end of { $p1 }.
replace-check-reports = The check then reports { $p0 }.
part-cabinet-keeps = { $p0 } stays as it is: a cabinet keeps the sizes it was set with. Change its cabinet… gives it what its part gives now.
enclosure-part-door-kept = { $count ->
        [one] { $door } keeps its size and place: the new cabinet has 1 door.
       *[many] { $door } keeps its size and place: the new cabinet has { $n } doors.
    }
cabinet-size-not-known = Not known
enclosure-part-plate-keeps = { $p0 } names no mounting plate: the mounting plate keeps its size ({ $p1 } × { $p2 } mm) and its place.
# A plate or a door past the new cabinet's outline: the surface, then its sides as listed below ("10 mm past the right
# side and 20 mm past the top").
enclosure-part-stands-out = { $p0 } then stands { $p1 } of the new cabinet.
enclosure-part-past-left = { $p0 } mm past the left side
enclosure-part-past-right = { $p0 } mm past the right side
enclosure-part-past-top = { $p0 } mm past the top
enclosure-part-past-bottom = { $p0 } mm past the bottom
enclosure-part-past-and = {" and "}
cabinet-part-differs = Its part gives other sizes now: Change its cabinet… gives it those.
# The Cabinet row's link, named as the command it runs; under the size where beside it the size would be cut.
cabinet-change = Change its cabinet…
replace-ways-stale = { $count ->
        [one] The way of 1 wire no longer holds where items move: Route gives it a new one.
       *[many] The ways of { $n } wires no longer hold where items move: Route gives them new ones.
    }
replace-lengths-approximate = The wire metres of the lists are approximate until Route lays the ways again.
replace-added-stays = { $p0 } stays on { $p1 }.
replace-added-off = { $p0 } is taken off.
replace-added-off-one = { $p0 } is taken off with its { $p1 }, which is not drawn.
replace-added-off-many = { $p0 } is taken off with its { $p1 }, which are not drawn.
replace-added-function = { $p0 } { $p1 }
replace-added-many-stays = { $p0 } on { $p1 } devices: stays.
replace-added-many-off = { $p0 } on { $p1 } devices: taken off.
replace-added-many-some = { $p0 } on { $p1 } devices: { $p2 } of { $p1 } taken off.
replace-added-all-stays = { $p0 } on { $p1 }, { $p2 } in all: they stay.
replace-added-all-off = { $p0 } on { $p1 }, { $p2 } in all: taken off.
replace-added-all-some = { $p0 } on { $p1 }, { $p2 } in all: { $p3 } of { $p2 } taken off.
replace-added-devices = { $count ->
        [one] 1 device
       *[many] { $n } devices
    }
replace-added-named = { $p0 } names it under Goes with it.
replace-added-unnamed = It was added by hand, and { $p0 } does not name it either: check that it fits.
replace-added-came-with = { $p0 } names it under Goes with it, { $p1 } does not.
replace-added-came-with-check = { $p0 } names it under Goes with it, { $p1 } does not: check that it fits.
replace-added-held-drawn = { $p0 }'s { $p1 } is drawn at { $p2 }. Delete that symbol first.
replace-added-held-wired = { $p0 }'s { $p1 } has { $p2 } on it. Take that off first.
replace-added-held-more = { $count ->
        [one] 1 more device keeps it, as a function of it is drawn or wired there.
       *[many] { $n } more devices keep it, as a function of it is drawn or wired there.
    }
replace-lead-values = { $count ->
        [one] 1 value of the part changes
       *[many] { $n } values of the part change
    }
replace-lead-drawn-anew = The pages draw it anew
replace-lead-drawn-kept = The pages still draw it as before
replace-lead-stays = { $count ->
        [one] 1 added part stays
       *[many] { $n } added parts stay
    }
replace-lead-levels = { $count ->
        [one] 1 terminal changes its levels
       *[many] { $n } terminals change their levels
    }
replace-lead-pins = { $count ->
        [one] 1 device has its pins elsewhere
       *[many] { $n } devices have their pins elsewhere
    }
replace-lead-sizes = { $count ->
        [one] 1 size of the cabinet changes
       *[many] { $n } sizes of the cabinet change
    }
replace-lead-faults = { $count ->
        [one] 1 thing does not fit on the layout
       *[many] { $n } things do not fit on the layout
    }
replace-lead-notes = { $count ->
        [one] 1 more thing to check about the wires
       *[many] { $n } more things to check about the wires
    }
replace-lead-lengths = The lists' wire metres are approximate until Route
replace-lead-gives-one = { $p0 } gets { $p1 }
replace-lead-gives = { $count ->
        [one] 1 device gets { $part }
       *[many] { $n } devices get { $part }
    }
replace-lead-takes-off = { $count ->
        [one] 1 added part is taken off
       *[many] { $n } added parts are taken off
    }
replace-lead-wires = { $count ->
        [one] 1 wire changes size or colour
       *[many] { $n } wires change size or colour
    }
replace-lead-ways = { $count ->
        [one] 1 wire loses its way until Route
       *[many] { $n } wires lose their way until Route
    }
replace-lead-moves = { $count ->
        [one] 1 thing moves on the layout
       *[many] { $n } things move on the layout
    }
replace-lead-leaves = { $count ->
        [one] 1 thing leaves its place on the layout
       *[many] { $n } things leave their place on the layout
    }
replace-lead-rows = { $count ->
        [one] 1 line of the parts list changes
       *[many] { $n } lines of the parts list change
    }
part-added-kept = { $count ->
        [one] Added parts already on devices stay as they are: 1 device carries { $block }, which { $part } no longer names. Replace part… on a device takes one off.
       *[many] Added parts already on devices stay as they are: { $n } devices carry { $block }, which { $part } no longer names. Replace part… on a device takes one off.
    }
part-bom-cell = { $p0 } { $p1 }
part-bom-between = {" · "}
part-bom-change = { $p0 }: { $p1 } → { $p2 }
part-bom-changes-between = {"; "}
part-choose-lacks = No { $p0 } given, so { $p1 } cannot use it.
error-part-pin-cell = “{ $p0 }” names more than one pin: a cell holds one pin’s name, with no space and no comma (1/L1, 13)
error-part-piece-half-named = Piece { $p0 } has { $p1 } of its { $p2 } pins named: name them all, or none
error-part-manufacturer = No manufacturer is called “{ $p0 }”; choose one from the list
error-part-kind = “{ $p0 }” is not a part kind
error-part-accessory-kind-word = “{ $p0 }” is not an accessory kind: choose end_plate, partition, cover or marker, or nothing
error-part-category = A category has three levels: category/group/definition
error-part-internal = An internal error stopped the change of the part; nothing was changed
error-part-bus-symbol = No library holds the symbol “{ $p0 }”
error-part-bus-symbol-library = The library of the symbol “{ $p0 }” cannot be read
error-part-cable-marking = “{ $p0 }” is not one of the ways a cable’s cores are marked
error-part-levels = “{ $p0 }” is no number of levels from 1 to { $p1 }
error-part-level-clamp = A level's clamps are named a and b by their side; there is nothing to type.
error-part-piece-what = “{ $p0 }” is not one of the kinds of piece
error-part-piece-symbol = “{ $p0 }” is not one of the symbols of this kind of piece
error-part-terminal-kind = “{ $p0 }” is neither a bus node nor a multipin
error-part-terminal-solenoids = “{ $p0 }” is no number of solenoids per position: one or two
error-part-terminal-plug = With { $p0 } positions solenoid { $p1 } needs plug pin { $p2 }: a plug has at most { $p3 } pins
error-part-field = A part's sheet has no field { $p0 }
macro-pages-copy = An internal error stopped the macro: its pages could not be copied
macro-pages-none = A page macro needs at least one page
macro-pages-not-drawn = A page of the macro is no drawn page of this project
macro-pages-twice = A page is named twice
macro-pages-grid = The pages of a page macro share one connection grid
macro-spec-origin = The anchor point is outside the drawable range
macro-spec-variable-twice = The variable “{ $p0 }” is named twice
macro-spec-binding-record = A variable is bound to a record that is not in the macro
macro-spec-binding-field = A variable is bound to a field its record does not have
macro-spec-group-member = A group holds a record that is not in the macro
macro-spec-group-include = “{ $p0 }” is no yes-or-no variable
macro-spec-set-twice = The value set “{ $p0 }” is named twice
macro-spec-set-variable = There is no variable “{ $p0 }”
macro-spec-version = The macro’s version { $p0 } cannot be raised further
# A new part and its bus interfaces, made in the part editor (Edit ▸ New part…).
error-part-bus-interface = An interface needs a name, such as X1 or DP
error-part-bus-system = “{ $p0 }” is no bus system; choose one from the list
error-part-bus-role = “{ $p0 }” is no port role; choose one from the list
error-part-bus-ports = “{ $p0 }” is no number of ports: type a whole number from 1 to { $p1 }, such as 8
error-part-bus-termination = “{ $p0 }” is no state of a termination switch: choose on, off or none
error-part-bus-twice = Interface { $p0 } is listed twice; give each row its own interface or port label
error-part-new-id = No new part could be made: the system gave no random number; try again
error-part-exists = { $p1 } { $p0 } is in My parts or in this project already: open it from the list, or give the new part a part number of its own
error-part-library = { $p0 } could not be written: { $p1 }
error-part-library-gone = A library this Save writes to is no longer among your libraries: add it again in the Libraries navigator, then save again
error-part-no-my-parts = With no project open a new part is saved in My parts, and My parts cannot be made here: open a project to keep the part in it
error-part-keep-no-my-parts = My parts cannot be made here, as this window has no folder of its own for it: the part stays in this project
error-part-other-version-held = This project holds { $p0 } at version { $p1 }, and its library has { $p2 }: update it from the Libraries navigator first, then save again
error-part-keep-not-made = My parts cannot be made in { $p0 } ({ $p1 }): the part stays in this project. Make that folder reachable and writable, then keep it again
error-part-names-unknown = It names a part that no library you have holds and this project does not hold: choose that part again in its field
error-part-take-back-failed = { $p0 } could not take back what this Save wrote, so these stand in it now: { $p1 }. Open them there, or remove them there.
reason-part-symbol-unsaved = Save the symbol to a library first; the part then names it
reason-part-not-own = This part is not in your parts library: only a part of your own is taken out of it
# The PLC section of a new part.
error-part-plc-role = “{ $p0 }” is no PLC role; choose station or module
error-part-plc-kind = “{ $p0 }” is no channel kind; choose one from the list
error-part-plc-kind-missing = Choose the kind of the channels
error-part-plc-count = “{ $p0 }” is no number of channels: type a whole number from 1 to { $p1 }, such as 8
error-part-plc-count-missing = Type how many channels the part has, such as 8
error-part-plc-supply = A supply has an L+ pin and an M pin; give both, or neither
error-part-plc-supply-pairs = { $p0 } L+ pins, { $p1 } M pins: give one M pin, or one for each L+ pin
error-part-plc-pin = “{ $p0 }” gives no pin for channel { $p1 }: write the pin of channel n with braces, such as {"{"}n+1{"}"} or X2:{"{"}n+1{"}"}
error-part-plc-pin-twice = { $p0 } would be the pin of two channels; each channel needs its own pin
error-part-plc-slots = “{ $p0 }” is no list of slots: type numbers and ranges, such as 1-8, 10
error-part-plc-max = “{ $p0 }” is no number of modules: type a whole number, such as 32
error-part-plc-kind2-way = The second kind is another than the first: inputs or outputs beside its channels, each of DI, DO, AI, AO or counter
# An image over the pixel limit that an earlier build took in is kept at open, not drawn, and named.
banner-image-not-drawn = The image on folio { $p0 } is { $p1 } × { $p2 } pixels, more than a drawing can show, so it is kept but not drawn; scale it down and add it again.
banner-image-not-drawn-folios = The image on folios { $p0 } is { $p1 } × { $p2 } pixels, more than a drawing can show, so it is kept but not drawn; scale it down and add it again.
banner-logo-not-drawn = The company logo is { $p0 } × { $p1 } pixels, more than a drawing can show, so it is kept but not drawn; scale it down and add it again.
saveerr-external-collisions = the change on disk collides with your edits; choose yours or theirs first
saveerr-external-unreadable = the project on disk changed and cannot be read; your edits are kept
reason-cores-no-wires = Select the wires that become the cable's cores
reason-cores-no-cable = The project has no cable yet; create one first
error-cores-too-few = { $p0 } has { $p1 } free cores for { $p2 } wires: select fewer wires, or choose another cable.
error-cable-type = “{ $p0 }” is not a cable type. Write it as 3G1.5 or 4x0.75, or give a cable part's number.
error-cable-core-unknown = The cable has no core { $p0 }: its cores are { $p1 }.
error-cable-core-twice = Core { $p0 } is given to two wires: give each wire its own core.
error-cable-core-not-in-type = Core { $p0 } still has a wire, but { $p1 } has no such core: give that wire one of the type's cores ({ $p2 }) or none.
symbol-items-limit = The symbol has more than { $p0 } graphics or connection points, the most a symbol may have.
symbol-input-version = This symbol authoring format is not supported.
symbol-invalid-key = Use a key with letters, numbers, dots, hyphens or underscores: { $p0 }.
symbol-key-required = Give the symbol a key.
symbol-unknown-member = The symbol has a field this version does not know: { $p0 }. Remove or rename it before saving.
symbol-export-exists = A file with this name already exists. Choose another name.
symbol-invalid-version = Use a version as major.minor.patch: { $p0 }.
symbol-name-required = Give the symbol a name: { $p0 }.
symbol-provenance-required = Add a licence and source for { $p0 }.
symbol-grid-unsupported = Choose the native 4 mm or the 2.65 mm grid for { $p0 }.
symbol-cp-off-grid = Connection point { $p0 } is off the connection grid. Move it onto the grid before saving.
symbol-cp-mapping = Connection point { $p0 } needs a unique, matching function connection point.
symbol-cp-direction = Choose an outward direction for connection point { $p0 }.
symbol-slot-pin = The designation text refers to a missing connection point: { $p0 }.
symbol-anchor-slot = The anchor refers to a missing text slot in { $p0 }.
symbol-graphic-invalid = Graphic { $p0 } is empty or uses an unsupported drawing type.
symbol-geometry-limit = The symbol geometry exceeds the supported coordinate or complexity limit.
symbol-slot-arrangement = Text arrangement { $p0 } refers to a missing slot.
symbol-function-changed = What the symbol is changed in its library. Choose What it is again before saving.
symbol-function-required = Choose What it is first: what the symbol draws, such as a contact, a coil or a device box.
symbol-input-object = The symbol document is not valid.
symbol-import-review = Review the imported geometry, connections and source terms before saving.
symbol-graphics-required = Draw at least one graphic before saving.
symbol-link-duplicate = Link point { $p0 } needs a unique name.
symbol-extra-variants = Stored alternative drawings require separate review; fork the required drawing first.
symbol-qet-review = The QElectroTech reader reported conversion limitations. Compare the draft with the source before use.
eplan-archive-invalid = The EPLAN archive is damaged, encrypted or unsupported.
eplan-archive-method = This archive compression method is unsupported.
eplan-binary-unsupported = This binary EPLAN library or macro is unsupported. Export a PXF XML macro or parts XML from EPLAN.
eplan-xml-invalid = The EPLAN XML is malformed or contains forbidden declarations.
eplan-geometry-invalid = The EPLAN drawing contains invalid coordinates.
eplan-pxf-version = This EPLAN PXF version is unsupported; the reader supports revision 1.23.
eplan-no-symbols = No supported symbol drawing or connection template was found.
eplan-format-unsupported = This EPLAN document type is unsupported.
symbol-function-connections = The function contains an invalid internal connection. Check its pin indices and link kind.
symbol-function-semantics = Unsupported electrical function data: { $p0 }. Choose a supported function or correct its connection data before saving.

eplan-slk-invalid = The symbol-library database is damaged or has an unsupported record layout.
eplan-slk-version = This EPLAN symbol-library database version is not supported.
eplan-slk-encoding = This older SLK file uses an unsupported text encoding. UTF-16 and UTF-8 descriptors are supported.
eplan-slk-companion = Keep the SLK file beside its complete .sdb folder, then open it again. A required drawing table is missing.
eplan-slk-record-unsupported = The symbol-library database contains an unsupported record encoding.
eplan-slk-folder-name = The SLK file names no database folder of its own: a plain folder name ending in .sdb, beside it.
eplan-slk-link = “{ $p0 }” is a link: the database of an SLK file is read only as itself, never through a link.
dxf-no-unit = The drawing names no unit. Choose the unit it is drawn in.
dxf-no-blocks = the drawing has no named block to make a symbol of
dxf-no-page = The project has no drawn page { $p0 }.
dxf-outline-empty = { $p0 } holds no line to make an outline of.

# A date typed in the project's date format.
refusal-input-date = “{ $p0 }” is not a date: type it as { $p1 }

# The Libraries pane's states and its Update button in words.
library-state-current = Current
library-state-update = Update available ({ $p0 })
error-part-pin-gives-return = { $p0 } carries { $p1 }, a return, so it gives 0 V. Type 0 V, or set Carries to the conductor it is
error-part-pin-gives-current = { $p0 } carries { $p1 }, which is { $p2 }, but { $p3 } was typed. Type the voltage as { $p2 }, or set Carries to the conductor it is
error-part-pin-unknown = The part has no pin { $p0 }
error-part-pin-name = Give the pin a name as the device prints it, such as 13 or L+
error-part-pin-role = { $p0 } is no potential a pin can carry
rack-channel-no-device = Nothing is wired to this channel yet: its function text will be that of the device wired to it. Until then the card prints the channel's symbol name in its cell: give it one.
error-cable-section-cores = “{ $p0 }” is no number of cores: type a whole number from 1 to { $p1 }, such as 3
error-cable-section-pe = A cable of one core has no protective conductor beside it: give it two cores or more, or untick the protective conductor
error-cable-section-no-csa = The cores have no cross-section: type the square millimetres, such as 1.5, or a size such as AWG20 or 250 kcmil
# A parts table's row: $p0 the count of its cores, $p1 the member that gives their size ("Cable ▸ Cross-section").
error-cable-row-no-size = { $p0 } cores need a size: give it in the column that goes to { $p1 }, or name in Like a cable that has one
error-cable-section-csa = “{ $p0 }” is no cross-section: type the square millimetres, such as 1.5, or a size such as AWG20 or 250 kcmil
error-cable-section-core = Core { $p0 } needs a name of its own (“{ $p1 }”), such as 1 or BN
error-cable-section-colour = Core { $p0 }: “{ $p1 }” is no colour code; type one such as BK, BN or GNYE, or leave it empty
part-use-glands = { $count ->
        [one] 1 cable gland
       *[many] { $n } cable glands
    }
part-use-stock = the workshop stock
part-use-carriers = { $count ->
        [one] 1 rail or duct
       *[many] { $n } rails and ducts
    }
part-use-connections = { $count ->
        [one] 1 wire or tube
       *[many] { $n } wires and tubes
    }
part-use-places = { $count ->
        [one] 1 other place
       *[many] { $n } other places
    }
part-misfit-own-twice = { $p0 } has it as its own part already; a device has a part as its own only once
part-misfit-plug = It is a plug for { $p0 }; this is { $p1 }.
part-misfit-plug-no-size = Its data name no thread or push-in size.

# The navigators' group rows (output::navigators): the bus navigator's nets and ports, the PLC navigator's modules without a station and racks, the sections, the fluid groups.
nav-bus-logical = Logical nets
nav-bus-physical = Physical nets
nav-bus-no-net = Ports without a net
nav-bus-undrawn = Ports not drawn yet
# The bus table's Listed in cell: under which net a port's row stands.
nav-bus-listed-logical = logical net
nav-bus-listed-physical = physical net
nav-bus-listed-none = no net
nav-bus-segment = Segment { $p0 }
nav-plc-no-cpu = Modules without a station
nav-bridges = Bridges
nav-none = (none)
nav-front-matter = Front matter
nav-unplaced-glands = Glands
nav-unplaced-gland-mount = gland { $p0 }
# An Unplaced devices row of a part use beside the device's primary one: the device, then the part use ("-101F1 · EW-GEN-MCB-4 (added part 2)").
nav-unplaced-part-use = { $p0 } · { $p1 }
nav-section = Section { $p0 } - { $p1 }
nav-structure-aspect-function = Functions (=)
nav-structure-aspect-location = Locations (+)
nav-structure-aspect-functional-assignment = Functional assignments (==)
nav-structure-aspect-installation-site = Installation sites (++)
nav-structure-aspect-document-kind = Document kinds (&)
nav-structure-aspect-user-defined = User-defined (#)
nav-structure-aspect-type = Types (%)
nav-structure-aspect-unknown = Unknown aspect
nav-structure-unassigned = Unassigned ({ $p0 })
nav-structure-empty = Empty
nav-structure-layout-row = Panel layout — { $p0 }
nav-structure-no-layout-page = No layout page yet
nav-structure-meta-layout = Layout
nav-structure-meta-sections-one = 1 section
nav-structure-meta-sections = { $p0 } sections
nav-structure-meta-pages-one = 1 page
nav-structure-meta-pages = { $p0 } pages
nav-structure-meta-devices-one = 1 device
nav-structure-meta-devices = { $p0 } devices
nav-structure-meta-join-2 = { $p0 } · { $p1 }
nav-structure-meta-join-3 = { $p0 } · { $p1 } · { $p2 }
nav-structure-meta-join-4 = { $p0 } · { $p1 } · { $p2 } · { $p3 }
nav-rack = Rack { $p0 }
nav-module-slot = slot { $p0 }
nav-module-slot-addresses = slot { $p0 } · { $p1 }
nav-module-drawn-part = { $p0 } of { $p1 } drawn
nav-fluid-terminals = Valve terminals
nav-fluid-devices = Fluid devices
nav-fluid-media = Media
# An interruption point's direction (output::navigators::ips; the context menu's choice too).
choice-source = Source
choice-target = Target
choice-undirected = Undirected
# A direction of a newer format than this version reads.
ip-direction-unknown = Unknown
# The Messages pane's severity groups (output::navigators::messages).
messages-group-error = Errors
messages-group-warning = Warnings
messages-group-info = Infos
# A channel's state in the PLC navigator (output::navigators::plc; the field's choice too).
choice-used = Used
choice-spare = Spare
choice-reserved = Reserved
choice-deactivated = Deactivated
choice-not-fitted = Not fitted
# The words of a choice that a navigator's column also heads by (output::navigators).
choice-bridge-part = Bridge part
choice-bus = Bus
choice-channel = Channel
choice-designation = Designation
choice-device = Device
choice-devices = Devices
choice-folio = Folio
choice-function-text = Function text
choice-library = Library
choice-module = Module
choice-name = Name
choice-pages = Pages
choice-potential = Potential
choice-section = Section
choice-shield = Shield
choice-station = Station
choice-type = Type

# A library's index, tier and access in the Libraries navigator (output::navigators::libraries; the status bar's Read-only too).
lib-index-fresh = Index up to date
lib-index-rebuilt = Index rebuilt
lib-index-failed = Index failed: { $p0 }
lib-notes-between = { "; " }
lib-tier-system = System
lib-tier-community = Community
lib-tier-company = Company
lib-tier-user = User
# A macro's kind (output::navigators::libraries); Other for a kind of a newer format.
lib-macro-window = Window
lib-macro-page = Page
lib-macro-symbol = Symbol
lib-macro-other = Other
lib-in-project = In this project
lib-my-parts = My parts
# The note of a company's own colour code among a colour row's choices: the IEC colour it is based on.
choice-note-company-code = company code on { $p0 }
lib-access-writable = Writable
status-bar-read-only = Read-only

# The names of function kinds by their FnDef category (output::navigators::function_kind), and the spelt-out last entry of a changeover's category.
kind-words-decoration = Decoration
kind-words-overview = Overview
kind-words-black-box = Black box
kind-words-interruption-point = Interruption point
kind-words-external-reference = External reference
kind-words-earth-connection = Earth connection
kind-words-functional-earth-connection = Functional earth connection
kind-words-profibus-connector = PROFIBUS connector
kind-words-profibus-port = PROFIBUS port
kind-words-plug-pin = Plug pin
kind-words-terminal-strip-segment = Terminal strip segment
kind-words-feed-through-terminal = Feed-through terminal
kind-words-pe-terminal = PE terminal
kind-words-1p-mcb = 1P MCB
kind-words-1p-n-mcb = 1P+N MCB
kind-words-1p-manual-switch = 1P manual switch
kind-words-2p-manual-switch = 2P manual switch
kind-words-3p-manual-switch = 3P manual switch
kind-words-no-position-switch = NO position switch
kind-words-no-selector-switch = NO selector switch
kind-words-enclosure-heater = Enclosure heater
kind-words-double-acting-cylinder = Double-acting cylinder
kind-words-magnetic-double-acting-cylinder = Magnetic double-acting cylinder
kind-words-cushioned-double-acting-cylinder = Cushioned double-acting cylinder
kind-words-cushioned-magnetic-double-acting-cylinder = Cushioned magnetic double-acting cylinder
kind-words-single-acting-cylinder = Single-acting cylinder
kind-words-cylinder-sensor-mark = Cylinder sensor mark
kind-words-two-way-process-valve = Two-way process valve
kind-words-5-2-valve = 5/2 valve
kind-segment-changeover = changeover
# A function's kind by the generic rule (output::navigators::function_kind): its two category segments joined
# by kind-generic, each by its kind-segment-<segment> text (a Dutch segment carries its own joint).
kind-generic = { $p0 } { $p1 }
kind-segment-no = NO
kind-segment-nc = NC
kind-segment-1p = 1P
kind-segment-3p = 3P
kind-segment-cabinet = cabinet
kind-segment-fixed = fixed
kind-segment-contact = contact
kind-segment-coil = coil
kind-segment-fuse = fuse
kind-segment-lamp = lamp
kind-segment-motor = motor
kind-segment-pushbutton = pushbutton
kind-segment-resistor = resistor
kind-segment-thermostat = thermostat
kind-segment-transformer = transformer
kind-segment-2p = 2P
kind-segment-a1a2 = A1A2
kind-segment-acdc = AC/DC
kind-segment-adjustable = adjustable
kind-segment-and = AND
kind-segment-autodrain = auto-drain
kind-segment-automatic = automatic
kind-segment-closedcentre = closed-centre
kind-segment-cushioned = cushioned
kind-segment-cylinder = cylinder
kind-segment-doubleacting = double-acting
kind-segment-exhaustedcentre = exhausted-centre
kind-segment-fluid = fluid
kind-segment-frl = FRL
kind-segment-frldetailed = detailed FRL
kind-segment-generic = generic
kind-segment-lever = lever
kind-segment-leverdetent = lever/detent
kind-segment-leverspring = lever/spring
kind-segment-magnetic = magnetic
kind-segment-manifold = manifold
kind-segment-manualdrain = manual-drain
kind-segment-open = open
kind-segment-or = OR
kind-segment-pnp = PNP
kind-segment-parallel = parallel
kind-segment-pilotspring = pilot/spring
kind-segment-pressure = pressure
kind-segment-pressurisedcentre = pressurised-centre
kind-segment-profinet = PROFINET
kind-segment-pushbuttonspring = pushbutton/spring
kind-segment-quick = quick
kind-segment-relieving = relieving
kind-segment-rollerspring = roller/spring
kind-segment-sensing = sensing
kind-segment-solenoidsolenoid = solenoid/solenoid
kind-segment-solenoidspring = solenoid/spring
kind-segment-solenoidspringno = solenoid/spring NO
kind-segment-standard = standard
kind-segment-supply = supply
kind-segment-bulkhead = bulkhead
kind-segment-busport = bus port
kind-segment-check = check valve
kind-segment-coupling = coupling
kind-segment-distributor = distributor
kind-segment-drain = condensate drain
kind-segment-ejector = ejector
kind-segment-emergencystop = emergency stop
kind-segment-exhaust = exhaust
kind-segment-filter = filter
kind-segment-gauge = gauge
kind-segment-gripper = gripper
kind-segment-ip = interruption point
kind-segment-lubricator = lubricator
kind-segment-manualswitch = manual switch
kind-segment-mcb = MCB
kind-segment-oneway = one-way flow control valve
kind-segment-onoffvalve = shut-off valve
kind-segment-plug = blanking plug
kind-segment-powersupply = power supply
kind-segment-pressureswitch = pressure switch
kind-segment-proximitysensor = proximity sensor
kind-segment-quickexhaust = quick exhaust valve
kind-segment-rcd = RCD
kind-segment-regulator = regulator
kind-segment-reservoir = reservoir
kind-segment-rodless = rodless cylinder
kind-segment-semirotary = semi-rotary drive
kind-segment-serviceunit = service unit
kind-segment-shuttle = shuttle valve
kind-segment-silencer = silencer
kind-segment-singleacting = single-acting cylinder
kind-segment-softstart = soft-start valve
kind-segment-source = source
kind-segment-suctioncup = suction cup
kind-segment-supplyplate = supply plate
kind-segment-switch = switch
kind-segment-throttle = throttle
kind-segment-twopressure = two-pressure valve
kind-segment-valve22 = 2/2 valve
kind-segment-valve2x32 = 2×3/2 valve
kind-segment-valve32 = 3/2 valve
kind-segment-valve52 = 5/2 valve
kind-segment-valve53 = 5/3 valve

# The stamp a print scaled to its paper carries, in the project's language (output::print).
print-stamp-scaled = scaled { $p0 } %

# The bus navigator's column labels (output::navigators::bus).
column-interface = Interface
column-address = Address
column-termination = Termination
column-listed-in = Listed in
column-role = Role
column-logical-net = Logical net
column-physical-net = Physical net
# The browser's ratings column and its connection points, and the tree's function categories, one per first
# level of an FnDef category (the identifier sets' categories, docs/design/07-symbols-parts-macros.md §2.4).
column-rating = Ratings
# The navigators' own column headers (a column of a list kind takes the list's), their fixed badge words, the Messages pane's groups and the accessory kinds.
column-title = Title
column-frame = Frame
column-generated = Generated
column-changed-in = Changed in
column-kind = Kind
column-part = Part
column-sensor-part = Sensor part
column-colour = Colour
column-strip = Strip
column-pos = Pos
strips-with = with { $p0 }
strips-left-off = left off this strip
strips-chosen-for = chosen for { $p0 }
strips-from-stock = from the workshop stock
strips-bracket-none = no part chosen
strips-accessory = Accessory
table-derived-accessory = it comes with its terminals' part: its Part cell takes another part, Delete leaves it off this strip
column-state = State
column-pair = Pair
column-target = Target
column-symbol = Symbol
column-process-tag = Process tag
column-placed-on = Placed on
column-slot = Slot
column-rack = Rack
column-data-type = Data type
column-signal-range = Signal range
column-safety = Safety
column-comment = Comment
column-page-cell = Page cell
column-direction = Direction
column-partner = Partner
column-external = External
column-usage = Usage
column-part-number = Part number
column-first-folio = First page
column-size = W × H (mm)
column-mount = Mount
column-version = Version
column-variables = Variables
column-tier = Tier
column-licence = Licence
column-access = Access
column-used-by = Used by
column-severity = Severity
column-rule = Rule
column-message = Message
column-object = Object
column-fix = Fix
column-connections-part = Wire part
# Why a part does not fit the device it is chosen for (doc 07 §4.3).
misfit-of = Does not fit { $p0 } of { $p1 }; { $p2 }: { $p3 }
misfit-function = A part of another kind: its function is not the device's
misfit-function-kinds = A part of another kind: { $p0 }, not { $p1 }
misfit-pin = It has no pin { $p0 }; { $p1 }:{ $p0 } is wired
misfit-clamp = Its clamp { $p0 } takes { DECIMAL($p1) } to { DECIMAL($p2) } mm²; wire { $p3 } is { DECIMAL($p4) }
misfit-clamp-unnumbered = Its clamp { $p0 } takes { DECIMAL($p1) } to { DECIMAL($p2) } mm²; a wire on it is { DECIMAL($p3) }

## How a cable's gland and its hole are derived (doc 12 §3.9): a provenance chip's words
via-gland-proposed = proposed
via-gland-proposed-for = proposed for { $p0 } mm
via-gland-no-diameter = the cable gives no outer diameter
via-gland-none-seals = no gland of the stock seals { $p0 } mm
via-gland-pre-assembled = pre-assembled: none asked for
via-gland-hole-on-page = on page { $p0 }
via-gland-hole-placed = placed
via-gland-hole-not-placed = not placed
via-cabinet-set = as it was set
gland-why-no-diameter = { $p0 } has no gland: its cable part gives no outer diameter. Give the part one in Parts (Edit part…).
duct-cut-length = Cut to { $p0 } mm where ducts meet
gland-why-misfit = { $p0 } is { $p1 } mm across, and the gland chosen for it clamps { $p2 } to { $p3 } mm. Choose another gland, or empty the row to take one of the workshop stock.
gland-why-none-seals = { $p0 } has no gland: no gland of the workshop stock seals its outer diameter of { $p1 } mm. Choose one in its Gland row, or add a gland to the stock.
gland-why-pre-assembled = { $p0 } is pre-assembled, so no gland is asked for it. Choose one in its Gland row where it takes its own.
gland-why-inside = { $p0 } stays inside { $p1 }: it needs no gland.
gland-why-unfinished = { $p0 } has no gland yet: an end of it is open or on a device without a location. Its gland follows once it leaves { $p1 }.
gland-why-no-cabinet = { $p0 } has no end in a cabinet: it needs no gland.

## What made a hole of a surface, its Made row (doc 12 §10.6), and the row's link
hole-made-by-hand = By hand
hole-made-for-cable = For the gland of { $p0 }
hole-made-for-gone-cable = For a cable's gland; the cable is gone
# A thing on a face in Properties (doc 12-3d §12.6): its title, the line under it and where its place counts from.
thing-title-gland = Cable gland of { $p0 }
thing-title-hole = Hole H{ $p0 }
thing-on-face = on { $p0 } of { $p1 } · page { $p2 }
thing-gland-line = hole H{ $p0 } · { $p1 }
place-measured = Measured from the { $p0 } corner of { $p1 }, { $p2 }, as the hole table measures.
place-measured-many = Measured from the { $p0 } corner of { $p1 }, { $p2 }, as the hole table measures. A measure typed here is given to all { $p3 }.
place-along-rail = Measured along { $p0 } from its { $p1 } to where the device clips on. The assembly list gives its edges: { $p2 } to { $p3 } mm.
place-along-rail-brackets = Measured along { $p0 } from its { $p1 } to the strip's terminals. The assembly list counts the end brackets too: { $p2 } to { $p3 } mm.
place-not-free-rail = Centre X and Centre Y are for what stands free on a face. Of these { $p0 }, { $p1 } stands on { $p2 }: its place is its Position along the rail.
place-not-free-carrier = Centre X and Centre Y are for what stands free on a face. Of these { $p0 }, { $p1 } is placed by its own rows.
place-select-free = { $count ->
        [one] Select the one that stands free
       *[other] Select the { $n } that stand free
    }
# What a column of a list holds, under List columns…'s table (doc 13 §3.7).
list-column-part-field = The part's { $p0 }, typed in Parts under { $p1 }: { $p2 } of the { $p3 } rows of this list have none.
list-column-counted = What each row's quantity is counted from, so that a number can be trusted without its part's sheet.
list-column-category = The heading each row stands under. The page shows the headings; the list's file always has this column, to sort and filter by.
hole-cable-select = Select the cable

## A wire's way as a preview names it (Route's card, the history)
preview-channel-takes = { $p0 } takes { $p1 }
preview-channel-free = { $p0 } lets go of its sensor
preview-point-unused = { $p0 } is marked as not used
preview-route-way = { $p0 }: a way through { $p1 }, { $p2 }
preview-route-way-plain = { $p0 }: a way of { $p1 }
preview-route-way-was = { $p0 }: a way through { $p1 }, { $p2 } (was { $p3 })
preview-route-way-plain-was = { $p0 }: a way of { $p1 } (was { $p2 })
preview-route-unfinished = { $p0 }: its way is removed, the wire is unfinished
preview-route-replaced = { $p0 }: its old way gives way to its new one

## How a value beside its derived row is had (doc 16 §2.2): the provenance chip's words
via-joined = { $p0 } · { $p1 }
via-connectivity = connectivity
via-potential-definition-at = potential definition at { $p0 }
via-pin-role = the role of pin { $p0 }
via-pin-name = named by its pin { $p0 }
via-plc-channel = the address of its PLC channel
via-source-output = the output voltage of { $p0 }
via-output-pin = what output { $p0 } of { $p1 } gives
via-fed-through = fed through { $p0 }
via-interruption-point = interruption point
via-unfed = no supply reaches this potential
fed-from-nothing = nothing
gives-not-given = not given at { $p0 }
fed-from-no-wire = nothing yet: no wire reaches this pin
fed-from-mark = a supply mark
fed-from-output = { $p0 }, output { $p1 }
fed-from-output-unknown = { $p0 }, output
fed-from-through = { $p0 } through { $p1 }
via-override = override
via-override-cdp = override (CDP)
via-override-on = override on { $p0 }
via-override-on-another = override on another connection
via-no-supply = no supply
via-colour-untyped = no type
via-colour-no-row = built-in default: the colour profile has no row for its potential's type
protected-by-supply = { $p0 }, { $p1 } A
protected-by-unrated = { $p0 }, no rated current
via-no-protection = no protective device upstream sizes it
via-unrated-protection = { $p0 } has no rated current
via-frozen = frozen
via-frozen-sign-hidden = frozen (sign hidden)
via-wire-numbering = wire numbering
note-wire-number-hidden = Not shown on the pages.
note-text-once-in-row = The row prints it once, at another of its symbols.
note-text-at-main = This symbol leaves it to the device's main symbol, on page { $p0 }.
note-text-hidden = Hidden at this symbol.
text-show-here = Show it here
note-action-show-wire-numbers = Show wire numbers
# Under the size and the colour of a wire no supply reaches (doc 08 §14.7, S2 to S4), with the link to the supply form.
note-no-supply-device = No supply reaches { $p0 }, so its rating does not size this wire.
note-no-supply = No supply reaches this wire, so no protective device sizes it.
# Under Type in Properties of several wires or potentials that cannot be changed together.
note-potentials-apart = One of these potentials has no definition yet. Select its wire alone to set its name, type or voltage.
note-colour-untyped = The potential has no type, so this is the default colour.
note-action-supply-in = Supply comes in here…
note-wire-number-stays = It stays with this wire. Renumber wires… puts a page's numbers back in drawing order.
note-tube-number-own = Typed by hand: it stays as written. Empty the field and the tube is numbered as Fluid settings… says.
note-medium-also-at = Also for { $p0 }: the pressure changes there too.
note-medium-at-each = For { $p0 }: the pressure changes at each of them.
row-link-medium-own = New medium
note-wire-number-own = Typed by hand: it stays as written, through Renumber wires too. Empty the field and the wire takes the next free number of its page.
via-numbering = numbering
via-numbering-scheme = numbering scheme “{ $p0 }”
via-child-of = child of { $p0 }
via-terminal-of-strip = terminal of strip { $p0 }
via-earth-connection = an earth symbol: a connection to earth, no device, so no tag
via-main-representation = main representation
via-strip-groups = strip groups
via-strip-bridges = the strip's bridges
props-bridge-none = Not bridged. Bridge terminals in this row's menu joins the terminals selected.
props-bridge-joins = Joins { $p0 } and { $p1 }.
props-bridge-joins-passes = Joins { $p0 } and { $p1 }, passes { $p2 }.
via-function-definition = function definition
via-shared-stretch = several wires share this stretch: set a wire's own values in the Connections table
via-set-by-hand = set by hand
via-workshop-marking = the project's marking
via-workshop-stock = workshop stock
via-made-outside = made outside the project
via-made-by-maker = made by the cable's maker
via-rule-unverified = rule (unverified)
via-rule-assumed-class = rule (unverified): fine-stranded wire
via-rule-assumed-clamp = rule (unverified): clamp kind not known
via-rule-assumed-both = rule (unverified): fine-stranded wire, clamp kind not known
via-rule-verified = rule
via-rule-verified-assumed-class = rule: fine-stranded wire
via-rule-verified-assumed-clamp = rule: clamp kind not known
via-rule-verified-assumed-both = rule: fine-stranded wire, clamp kind not known
via-project-default = project default
via-project-description = project description
via-project-description-is = project description is “{ $p0 }”
via-section-structure = section { $p0 }
via-cross-reference-format = cross-reference format
via-text-not-printed = not printed here
via-page = page { $p0 }
via-structure-box-on-page = structure box on page { $p0 }
via-no-terminal = on no valve terminal
via-valve-positions = its valve positions
via-with = with { $p0 }
via-plc-station = its PLC station
via-plc-address-auto = automatic, from the module's place in its station
via-plc-output = PLC output { $p0 }
via-no-plc-output = no PLC output yet
via-signal = the way of its signal from the card
via-plug = its plug
via-driven-by = the valves whose tracked target it is
via-sensor-mount = its senses link
via-sensor-input = the input whose target is the sensor
via-valve-part = the valve's part
via-medium-definition-at = medium defined at { $p0 }
via-through-valves = carried through the valves
via-media-mixed = several media reach it: { $p0 }
via-no-medium = no medium defined
via-no-medium-yet = no medium yet: choose one here
via-port-no-medium = no medium: choose one in the Medium row of its source, the air supply
via-project-default-tube = the project's default tube
via-medium = medium { $p0 }
via-tube-part = tube part { $p0 }
via-no-tube-spec = no default tube, medium tube or tube part
via-tube-estimate = { $p0 } → { $p1 }, Fluid settings…
via-primary-part = primary part
via-part = part
bus-symbol-derived-note = Drawn from { $p0 }'s network ports; it follows the part when its ports change.
bus-symbol-own-note = { $p0 }: the program never redraws it; a socket it lacks is named on the part's sheet and by the check.
bus-symbol-program = the program's
bus-symbol-own = your own
bus-symbol-make-own = Make my own from it…
bus-symbol-open = Open the bus symbol
via-layout-label = layout label
via-rail-length = rail length less placements and end brackets
via-path = path
via-stored-ways = stored ways
via-hole-table = hole table
via-hole = H{ $p0 } · { $p1 }
via-hole-tap = { $p0 } · tap M{ $p1 }
via-hole-moved = moved · { $p0 }
via-hole-left-out = left out

## Keep in my parts (doc 07 §5.8)
reason-part-keep = Only a part that is only in this project is kept in My parts.
reason-part-section-held = This value of a part that is held already stays as it is: it is not changed here.
reason-part-edit-not-yours = This part is not yours to change: make a part of your own from it (Make my own in Parts)
reason-part-edit-mine = This part is in My parts: change it in Parts, where Save gives its next version

## New part…'s first question, What is it? (doc 07 §5.5): its groups, and each start's card with the line of what it
## will be asked for
part-starts-devices = Devices
part-starts-wiring = Terminals, cables and wiring
part-starts-cabinet = Cabinet
part-starts-fluid = Pneumatics
part-start-device = Device with symbols
part-start-device-line = A contactor, a breaker, a relay, a switch, a lamp: drawn as its pieces.
part-start-box = Device drawn as a box
part-start-box-line = A power supply, a drive, a bus device: a box with its pins and ports.
part-port-screws-in = Port { $p0 } screws into another part's port itself: no tube and no fitting is listed for it.
part-port-pushes-in = Port { $p0 } is pushed into another part's port itself: no tube and no fitting is listed for it.
part-start-module = PLC card or station
part-start-module-line = Channels with addresses, on a rack or a bus.
part-start-door = Pushbutton or lamp in a door
part-start-door-line = Drawn with a symbol, mounted in a cut-out.
part-start-terminal = Terminal
part-start-terminal-line = Its levels and clamps, its width.
part-start-cable = Cable
part-start-cable-line = Its cores and its outer diameter.
part-start-wire = Wire
part-start-wire-line = A cross-section and a colour, for the stock.
part-start-ferrule = Ferrule or lug
part-start-ferrule-line = The cross-sections it takes.
part-start-marker = Marker
part-start-marker-line = What it marks and how much text it holds.
part-start-gland = Cable gland
part-start-gland-line = Its thread and the cables it clamps.
part-start-enclosure = Enclosure
part-start-enclosure-line = Its size, its mounting plate, its doors.
part-start-plate = Mounting plate
part-start-plate-line = Its size.
part-start-rail = Rail
part-start-rail-line = Its profile.
part-start-duct = Wiring duct
part-start-duct-line = Its outer and inner size.
part-start-accessory = End bracket or accessory
part-start-accessory-line = An end plate, a cover, a bridge: counted with what it comes with.
part-start-valve = Valve
part-start-valve-alone = On its own: its function, its coil, its ports.
part-start-terminal-valve = Valve for a terminal
part-start-terminal-valve-line = On a valve terminal: its function and its flow.
part-start-valve-terminal = Valve terminal
part-start-valve-terminal-line = Its positions, its bus node or plug, its ports.
part-start-cylinder = Cylinder
part-start-cylinder-line = Piston and stroke, read from its type.
part-start-gripper = Gripper or drive
part-start-gripper-line = A gripper, a rotary drive: its mode of operation.
part-start-sensor = Sensor
part-start-sensor-line = On a cylinder or in a line: its output and its pins.
part-start-air = Air preparation
part-start-air-line = A filter, a regulator, a service unit: its flow.
part-start-flow = Flow or check valve
part-start-flow-line = A one-way flow control, a non-return valve: its ports.
part-start-tube = Tube
part-start-tube-line = Its diameters and its pressure.
part-start-fitting = Fitting
part-start-fitting-line = Its thread, the tube it takes, its form.
part-start-fluid = Other pneumatic device
part-start-other-line = A silencer, an ejector, a suction cup: drawn with a symbol.
# A cylinder's piston and stroke read from its type (doc 07 §5.14.3): the marks of the sizes.
part-type-read = Its type { $p0 } reads the same.
part-type-reads = Its type { $p0 } reads { $p1 }.
part-type-reads-nothing = Its type gives no piston and stroke: they are read from a type written series-piston-stroke, such as CY-32-100. Type them here.
# The label file's export profile in a line (doc 13-package §7.3): its form, then its headings.
label-file-summary = { $p0 } · { $p1 }
label-file-xlsx = Excel
label-file-csv-comma = CSV with commas
label-file-csv-semicolon = CSV with semicolons
label-file-csv-other = CSV with { $p0 }
label-file-change = Change…
# The name a label file of a change ends with (doc 13 §5.4), and why a label belongs to the change, as Labels… groups them.
label-file-changed-since = changed since { $p0 }
label-why-new = What goes in new
label-why-replaced = What is replaced: laid or mounted anew in place of the old

label-misfit = { $set } on { $part }, { $lines ->
        [0] a line
        [one] 1 line
       *[other] { $lines } lines
    }{ $chars ->
        [0] {""}
        [one] {" "}of 1 character
       *[other] {" "}of { $chars } characters
    }: { $text } needs { $n } { $form ->
        [chars] { $count ->
            [one] character
           *[many] characters
        }
       *[lines] { $count ->
            [one] line
           *[many] lines
        }
    }
label-why-text = Their text changed
label-why-moved = What moved: the label beside it stays behind

## The package for the workshop (doc 13-package §8). A `$count` is `one` or `many`, `$n` its number; `$count2` and `$m`
## a second count.
package-member-contents = Contents
package-member-pages = Drawings
package-member-labels = Label files
package-member-drilling = Drawings for drilling
package-member-rework = Rework list
package-form-text = Text
package-form-pdf = PDF
package-form-drilling = PDF, DXF
package-form-rework = Excel, label files of the change
package-folder-lists = Lists
package-folder-labels = Labels
drilling-folder = Drilling
# Why the PDF writer wrote no drawing for drilling; a page by its place in the file.
pdf-no-pages = there is no page to write
pdf-page-size = page { $p0 } of the file has no size a PDF can hold
pdf-date = the date of the file is no valid date
pdf-duplicate-destination = page { $p0 } of the file repeats the link target of an earlier page
pdf-writer = the PDF writer refused the file: { $p0 }
# Why an export wrote nothing: the page selection as it was typed, a folio by its label, a section by its number.
output-empty-item = “{ $p0 }” has an empty item: folio labels and ranges are separated by commas
output-empty-section = “{ $p0 }” has an empty item: section numbers are separated by commas
output-no-section = there is no section { $p0 }; the sections are { $p1 }
output-no-sections = there is no section { $p0 }: the project has no sections
output-backwards = the range “{ $p0 }” runs backwards in the page order
output-no-rows = { $p0 } is not printed: its report has no rows yet
output-divider-place = { $p0 } is not printed: section { $p1 } holds no page that prints yet
output-not-a-folio = “{ $p0 }” is no folio label and no range of two folio labels
output-ambiguous = the range “{ $p0 }” can be read as more than one pair of folio labels
output-unknown-folio = no page has the folio “{ $p0 }”
output-same-file = the folios “{ $p0 }” and “{ $p1 }” would both be written to the file “{ $p2 }”
output-cancelled = the export was cancelled
output-raster = the page could not be drawn as a picture
job-cause-in-use = the file is in use
job-cause-no-folder = the folder does not exist
job-cause-no-file = the file does not exist
job-cause-denied = access to the folder or the file was denied
job-cause-full = the disk is full
job-cause-file-name = a file's name, made from the project's codes, holds a / or a \ or another character a file name cannot hold
job-cause-not-folder = the path holds a file where a folder should be
# Another kind of system error, which no text here names.
job-cause-other = the system reports an error
rework-no-release = This project has no released revision yet: the rework list compares with a release. Release it on the Check tab, or choose an archive file.
rework-no-archive = { $p0 } is released, but its archive, { $p1 }, is not in the folder beside the project: choose it with Archive file…
rework-archive-name = { $p0 } is released, but its release names the archive by a path, not by a file name, so it is not read: a release's archive is { $p1 } in the folder beside the project. Choose it with Archive file…
rework-archive-too-large = The archive file is larger than an archive can be (2 GiB), so it is not read: choose the archive file with Archive file…
rework-other-archive = { $p0 } is not the archive of { $p1 }: it is another file under that name. Choose the archive file.
rework-not-opened = The archive does not open: { $p0 }
rework-not-an-archive = The file is no archive of ElektraWatt, or it is damaged: it does not verify. Choose the archive of a release (.ewarchive) or a project archive (.ewz) with Archive file…
# Why the SVG writer wrote no file; a page by its place in the set.
svg-page-size = page { $p0 } has no size an SVG can hold
svg-duplicate-file = page { $p0 } would be written to “{ $p1 }”, as an earlier page is
# Why an archive (the package, the container of a workbook) was not written.
zip-entry-twice = two of its files would be named “{ $p0 }”
zip-too-large = it would be too large for a ZIP file without ZIP64
zip-not-written = the archive could not be written
# Why a list was not written: a list by its kind's name ($p0 a word of the lists) or by the folio it was named by, a
# strip by its tag.
rows-no-block = the project has no list “{ $p0 }” yet
rows-unknown-block = no list is named “{ $p0 }”: name a list by the folio of one of its pages
rows-ambiguous-block = more than one list starts at folio { $p0 }
rows-wrong-kind = the list at “{ $p0 }” is a “{ $p1 }”, not a “{ $p2 }”
rows-not-derived-unsupported = this version does not make the list “{ $p0 }”
rows-not-derived-cycle = the list “{ $p0 }” depends on its own pages, so its rows are not made
rows-no-kind-rows = the list “{ $p0 }” has no rows of the whole project
rows-unknown-strip = there is no terminal strip “{ $p0 }” in the terminal diagrams
rows-unknown-strip-listed = there is no terminal strip “{ $p0 }” in the terminal diagrams; they list { $p1 }
rows-ambiguous-strip = more than one terminal strip has the tag “{ $p0 }”: { $p1 }
rows-no-pages = the list “{ $p0 }” has no pages of its own
rows-kind-and-block = a list is named by its block or by its kind, not by both
rows-kind-pages = a kind of list has pages only through a report block
rows-unknown-kind = there is no kind of list “{ $p0 }”
rows-kind-one-strip = the terminal diagrams list one strip at a time
# Why a workbook was not written: a sheet by its name, its rows or columns, and the most a sheet holds.
xlsx-too-many-rows = the sheet “{ $p0 }” would have { $p1 } rows, and a sheet holds at most { $p2 }: export fewer rows, or as CSV
xlsx-too-many-columns = the sheet “{ $p0 }” would have { $p1 } columns, and a sheet holds at most { $p2 }: export fewer columns, or as CSV
xlsx-zip = the workbook cannot be written: { $p0 }; export fewer rows, or as CSV
xlsx-no-base-digest = the table “{ $p0 }” has columns to edit but no digest of its exported cells; this is a fault of the program: report it, and export as CSV meanwhile
package-refused = { $count ->
        [one] 1 error stops a release package
       *[many] { $n } errors stop a release package
    }
package-file-name = { $p0 } { $p1 } package.zip
package-file-name-draft = { $p0 } { $p1 } draft package.zip
package-holds-pages = every page in page order, as Export PDF writes them
package-no-holes = No surface of this project has holes yet
package-no-rows = Nothing to list yet
package-no-labels = The project has no labels yet
package-no-rework = The archive of the release behind the project is not found beside it, so the rework list is not made: Output ▸ Workshop ▸ Rework list… says why
package-rework-nothing = The rework list since { $p0 } has no work
package-rework-failed = the archive of the release behind the project cannot be read, so the rework list is not made: Output ▸ Workshop ▸ Rework list… says why
package-holds-rework = the work since { $since }: { $count ->
        [one] 1 row
       *[many] { $n } rows
    } in the order of work, { $count2 ->
        [one] 1 label
       *[many] { $m } labels
    } of the change
package-rework-file = { $p0 } Rework list since { $p1 }
package-about-rework = The work in the built cabinet since { $since }, in the order a fitter does it: { $count ->
        [one] 1 row.
       *[many] { $n } rows.
    }
package-about-rework-labels = { $count ->
        [one] 1 label
       *[many] { $n } labels
    } of the change since { $since } only: print these for the built cabinet.
package-contents-rework = For a cabinet built as { $p0 }: the work since { $p0 } is the rework list, { $p1 }, with the labels of the change; the other papers are the whole cabinet as it will be.
package-lacks-marker = { $p0 }: no marker part in the stock marks { $p1 }; the label program asks which to print on.
package-lacks-part = { $p0 }: { $p1 }
package-holds-labels = { $count ->
        [one] 1 file
       *[many] { $n } files
    }, { $count2 ->
        [one] 1 label
       *[many] { $m } labels
    }
package-holds-drilling = { $count ->
        [one] 1 surface · 1 template on A4 and 1 DXF
       *[many] { $n } surfaces · { $n } templates on A4 and { $n } DXF
    }
package-holds-wire-list = { $count ->
        [one] 1 wire
       *[many] { $n } wires
    }, { $count2 ->
        [one] 1 bridge
       *[many] { $m } bridges
    }
package-holds-assembly-list = { $count ->
        [one] 1 strip
       *[many] { $n } strips
    }
package-holds-assembly-rails = where each device goes: { $count ->
        [one] 1 rail
       *[many] { $n } rails
    }, { $count2 ->
        [one] 1 strip
       *[many] { $m } strips
    }
package-holds-hole-table = { $count ->
        [one] 1 surface
       *[many] { $n } surfaces
    }, { $count2 ->
        [one] 1 hole
       *[many] { $m } holes
    }
package-holds-cut-list = rails, ducts, cables, wires and tubes
package-holds-consumables = wire, ferrules and markers to order
package-holds-rows = { $count ->
        [one] 1 row
       *[many] { $n } rows
    }
package-marks-wires = wire ends
package-marks-terminals = terminals
package-marks-strips = strips
package-marks-cables = cables
package-marks-devices = devices
package-marks-tubes = tubes
package-marks-plates = the plates of the devices in the door
package-draft-mark = Draft { $p0 }: not released
package-draft-mark-none = Draft: no revision
package-drawings-file = { $p0 } drawings.pdf
package-drawings-page = { $p0 } page { $p1 }.pdf
package-drawings-pages = { $p0 } pages { $p1 }.pdf
package-drawings-some = { $p0 } { $p1 } pages from { $p2 } to { $p3 }.pdf
package-about-pages = Every page of the drawings in page order, the list pages among them.
package-about-labels = { $count ->
        [one] 1 label.
       *[many] { $n } labels.
    }
package-about-labels-on = { $count ->
        [one] 1 label
       *[many] { $n } labels
    } on { $part }, { $what }.
package-about-labels-on-bare = { $count ->
        [one] 1 label
       *[many] { $n } labels
    } on { $part }.
package-marker-size = { $count ->
        [one] 1 line
       *[many] { $n } lines
    } of { $chars ->
        [one] 1 character
       *[many] { $c } characters
    }
package-about-label-file = { $p0 } { $p1 }
package-about-label-file-misfits = { $p0 } { $p1 } { $p2 }
package-about-label-misfits = { $count ->
        [one] 1 of its texts does not fit the marker part.
       *[many] { $n } of its texts do not fit the marker part.
    }
package-contents-builds = This package builds { $p0 }.
package-contents-elsewhere-in = the devices of { $p0 } ({ $p1 })
package-contents-on-machine = on the machine ({ $p0 })
package-contents-builds-elsewhere = This package builds { $cabinets }. Not fitted in { $count ->
        [one] it
       *[many] them
    }, though on the parts list and in the label files: { $elsewhere }.
package-about-labels-no-part = { $count ->
        [one] 1 label
       *[many] { $n } labels
    }; no marker part: choose the marker in the label program.
package-about-dxf = { $count ->
        [one] 1 hole
       *[many] { $n } holes
    }, for a machine; 0,0 at the surface's corner its holes are measured from.
package-about-template = { $count ->
        [one] 1 hole
       *[many] { $n } holes
    } on { $count2 ->
        [one] 1 sheet
       *[many] { $m } sheets
    } of A4, to print at 100 %.
package-contents-file = Contents.txt
package-contents-released-on = Package for the workshop, revision { $p0 }, released on { $p1 }
package-contents-released-undated = Package for the workshop, revision { $p0 }, released; the revision records no release day
package-contents-made-on = Package for the workshop, revision { $p0 }, made on { $p1 }
package-contents-made-on-none = Package for the workshop, made on { $p0 }
package-contents-undated = Package for the workshop, revision { $p0 }; the project carries no date
package-contents-undated-none = Package for the workshop; the project carries no date
package-contents-draft = DRAFT: revision { $p0 } is open, not released. Every page of the drawings says “{ $p1 }”.
package-contents-draft-none = DRAFT: the project has no revision. Every page of the drawings says “{ $p0 }”.
package-contents-release = The package of the release: its pages carry no mark.
package-contents-ready = Before it went to the workshop the project was checked: the release check found no error, no warning and no info.
package-contents-stood = Before it went to the workshop the project was checked: { $count ->
        [one] 1 thing stood
       *[many] { $n } things stood
    }. An error stops a release; a warning or an info stops nothing.
package-no-length-site = { $count ->
        [one] 1 wire has no length: one end of it is made on site
       *[many] { $n } wires have no length: one end of each is made on site
    }
package-no-length-not-laid-in = { $count ->
        [one] 1 wire of { $cabinet } has no length yet: Route gives it one, or type it
       *[many] { $n } wires of { $cabinet } have no length yet: Route gives them one, or type it
    }
package-no-length-not-laid = { $count ->
        [one] 1 wire has no length yet: type it
       *[many] { $n } wires have no length yet: type them
    }
package-no-length-no-layout = { $count ->
        [one] 1 wire has no length: this project has no panel layout; type it, or lay out the cabinet and Route
       *[many] { $n } wires have no length: this project has no panel layout; type them, or lay out the cabinet and Route
    }
package-no-length-no-location = { $count ->
        [one] 1 wire of { $cabinet } has no length: a device at an end of it has no location; give the device its location, then Route
       *[many] { $n } wires of { $cabinet } have no length: a device at an end of each has no location; give the devices their location, then Route
    }
package-no-length-stale = { $count ->
        [one] 1 wire has a length along a way that no longer holds, printed after "≈": Route gives it a new one
       *[many] { $n } wires have a length along a way that no longer holds, printed after "≈": Route gives them new ones
    }
package-no-length-measure-in = { $count ->
        [one] 1 wire of { $cabinet } has no length yet: the fitter measures it
       *[many] { $n } wires of { $cabinet } have no length yet: the fitter measures them
    }
package-no-length-measure = { $count ->
        [one] 1 wire has no length yet: the fitter measures it
       *[many] { $n } wires have no length yet: the fitter measures them
    }
package-no-length-measure-no-location = { $count ->
        [one] 1 wire of { $cabinet } has no length: a device at an end of it has no location; the fitter measures it
       *[many] { $n } wires of { $cabinet } have no length: a device at an end of each has no location; the fitter measures them
    }
package-no-length-elsewhere = { $count ->
        [one] 1 wire has no length: its ends do not both lie in a cabinet this package builds
       *[many] { $n } wires have no length: their ends do not both lie in a cabinet this package builds
    }
package-no-length-stale-check = { $count ->
        [one] 1 wire has a length along a way that has changed since, printed after "≈": check it
       *[many] { $n } wires have a length along a way that has changed since, printed after "≈": check them
    }
package-contents-no-length = { $p0 } ({ $p1 }).
package-no-length-line = { $p0 }.
package-contents-every-length = Every wire has its length in the wire list; a cable core has its cable's.
package-contents-other-lengths = Every other wire has its length in the wire list; a cable core has its cable's.
package-contents-lacks = Of the workshop stock the check judges only whether it has a part for every wire. What the files lack of the stock and of its parts' data:
package-contents-what = What is in it
package-about-label-columns = Their columns keep the names the label program reads: { $p0 }.
package-label-column = { $p0 } ({ $p1 })
label-column-holds-set = the kind of label
label-column-holds-for = where it goes
label-column-holds-line = line { $p0 } of the label
label-column-holds-copies = how many to print
label-column-holds-marker = the marker part
label-column-holds-note = whether it fits
package-about-labels-folder = One file per kind of label and marker, for the label program: { $count ->
        [one] 1 label.
       *[many] { $n } labels.
    }
package-about-labels-folder-change = One file per kind of label and marker, for the label program: { $count ->
        [one] 1 label
       *[many] { $n } labels
    } for the whole cabinet, and in the files named “changed since { $since }” { $count2 ->
        [one] 1 label
       *[many] { $m } labels
    } of the change only.
package-about-drilling-folder = Per surface with holes: a template to print at 100 % and lay on it, and a DXF for a machine.
package-about-lists-folder = The workshop lists, each as the list's Excel export.
package-about-manifest = The same list for a program, with a SHA-256 of each file.
package-contents-made-by = Made by ElektraWatt { $p0 }.
# Route's card and `ew route`: the stored ways a Route removes (doc 12-3d §8.5); `$count` is `one` or `many`, `$n`
# its number.
route-ways-removed = { $count ->
        [one] 1 way of a wire { $cabinet } no longer lays is removed: { $wires }
       *[many] { $n } ways of wires { $cabinet } no longer lays are removed: { $wires }
    }
# Update library's preview: what changes in a copy, one line each (`CopyUpdate::summary`).
library-diff-cp-added = Pin { $p0 } is added
library-diff-cp-removed = Pin { $p0 } goes
library-diff-cp-designation = Pin { $p0 } is named { $p1 }
library-diff-pin-field = Pin { $p0 }, { $p1 }: { $p2 } → { $p3 }
library-diff-pin-unnamed = { $p0 } (no name)
library-diff-joined-alike = The two pins { $p0 } are joined inside the device: what is wired to them is one point
library-diff-parted-alike = The two pins { $p0 } are no longer joined inside the device: what is wired to them is two points
library-diff-joined = Pins { $p0 } and { $p1 } are joined inside the device: what is wired to them is one point
library-diff-parted = Pins { $p0 } and { $p1 } are no longer joined inside the device: what is wired to them is two points
library-diff-field = { $p0 }: { $p1 } → { $p2 }
library-diff-row-field = { $p0 }, row { $p1 }: { $p2 } → { $p3 }
library-diff-other = { $count ->
        [one] 1 other value changes too
       *[many] { $n } other values change too
    }
library-diff-piece-other = a piece of another library
part-piece-function-missing = a piece whose function is not held here
part-piece-with-pins = { $p0 } ({ $p1 })
library-diff-piece-symbol = { $p0 } with the symbol { $p1 }
library-diff-piece-own-symbol = { $p0 } with a symbol of your choice
library-diff-value-none = not given
library-diff-value-yes = yes
library-diff-value-no = no
props-carrier-start-x = Start X
props-carrier-start-y = Start Y
props-carrier-end-x = End X
props-carrier-end-y = End Y
via-cp-override = override · default is { $p0 }
props-cp-duplicate = Also used on another symbol of { $p0 } ({ $p1 })
# The workshop stock's row of Project properties: its number of parts and the link to where it is edited.
action-edit-stock-link = Open in Parts
props-stock-parts = { $count ->
        [one] 1 part
       *[other] { $n } parts
    }
# A strip's Accessories row of Properties: what it carries, by kind, a link to the Terminal strips table.
props-strip-end-brackets = { $count ->
        [one] 1 end bracket
       *[other] { $n } end brackets
    }
props-strip-end-plates = { $count ->
        [one] 1 end plate
       *[other] { $n } end plates
    }
props-strip-partitions = { $count ->
        [one] 1 partition plate
       *[other] { $n } partition plates
    }
props-strip-covers = { $count ->
        [one] 1 cover
       *[other] { $n } covers
    }
props-strip-markers = { $count ->
        [one] 1 marker carrier
       *[other] { $n } marker carriers
    }
props-strip-others = { $count ->
        [one] 1 accessory
       *[other] { $n } accessories
    }
props-strip-no-accessories = no accessories
# The text styles' row of Project properties: the link to the dialog that edits them.
action-text-styles-link = Text styles…
# The link in a junction's Wiring and Sequence rows: the dialog that edits them.
action-junction-link = Junction sequence…
refusal-cp-missing = That connection point no longer exists.
# Where a person changes a row another command owns, as Properties names it ("This row is changed with …").
where-edited-canvas = the canvas
where-edited-junction = Junction sequence… (Draw ▸ Connect)
where-edited-company-standard = New company standard… (Project)
where-edited-check-level = Check level… (Project ▸ Setup)
where-edited-text-styles = Text styles… (Project ▸ Setup)
where-edited-route = Route (Draw ▸ Connect)
where-edited-supply-in = Supply comes in here… on the point
where-edited-stock = Workshop stock in Parts (Project ▸ Edit stock…)
where-edited-label-file = Label file… (Output)
# Why Properties shows a row read-only that a command could set (the narrowing table), and where a human-only
# command's confirmed step is when nothing names it.
narrowed-sign-off = set in the four-eyes sign-off, with Check ▸ Revision ▸ Set author and Approve
narrowed-item-kind = a page item's kind is not changed in place; delete the item and place another
narrowed-marker-wires = a marker's wires are changed by deleting the marker and placing another
narrowed-panel-view = a panel page's view is changed in the page's own Properties, under Surface view
narrowed-own-page = stays on its page; delete it and place it on the other page
narrowed-mounted-sensor = a mounted sensor stands where its actuator stands; set it on the actuator
narrowed-released = released in { $p0 }; edits go to the open revision
narrowed-potentials = one of these potentials has no definition yet: select it alone to type its name, type or voltage
human-only-step = its own confirmed step
clearance-none = none
clearance-sides = left { $p0 }, right { $p1 }, top { $p2 }, bottom { $p3 }, in front { $p4 } mm
footprint-unknown = unknown
refusal-input-pin-form = “{ $p0 }” is no connection point: type its device's tag and the point's designation, as -104A1:A
refusal-input-pin-none = { $p0 } has no connection point { $p1 }; its points are { $p2 }
refusal-input-pin-many = { $p0 } has more than one connection point { $p1 }: name the point of one device
refusal-input-form-elsewhere = This is not made here; it is made with { $p0 }
refusal-input-form-needs = The value goes after the word: type the word, a space and the value
where-edited-cable-cores = Connect cores… (Draw ▸ Connect)
where-edited-bridge = Bridge terminals (Draw ▸ Connect)
refusal-input-range-words = “{ $p0 }” is no range: type two whole numbers, as 100–199
refusal-input-grid-words = “{ $p0 }” is no grid of the list: choose one of the grids offered, such as 4 mm
where-edited-renumber-pages = Renumber pages… (Page ▸ Order)
where-edited-crossings = Show crossings as hops (Draw ▸ Connect)
where-edited-rack = the station's rack: drag the card or the valve to its position
where-edited-bind-channel = a drag of the channel's row onto its pin on the canvas
where-edited-anchor-policy = the script command Set anchor policy; no setting of the window changes it yet
where-edited-set-property = the script command Set property; no setting of the window changes it yet
where-edited-set-project-settings = the script command Set project settings; no setting of the window changes it yet
where-edited-bus-plugs = the Plugs row, which opens the bus line's cable form
where-edited-safety-data = Safety data…, on the module's row in the PLC navigator
where-edited-plc-import = Import from PLC software… (PLC)
where-edited-new-station = New station… (PLC)
where-edited-title-block = Title block fields… (Page)
where-edited-own-fields = the rows of the fields of your own, and New field of your own…
where-edited-tech-data = the rows of the device's technical data
where-edited-strip-editor = Strip editor (Edit)
where-edited-cp-rows = the rows of its connection points, in the device's Properties
where-edited-text-slots = Hide text and Put the text back, on a symbol's text on the canvas
where-edited-list-columns = List columns… (Output)
where-edited-own-rows = Rows of your own… (Output)

# The labels of the rows the program makes in the property grid (a derived row, a layout row): one key per row, worded where
# the row is drawn. Their explanations (`field-help-...`) stay with the shell's field texts.
row-numbered = { $p0 } { $p1 }
field-word-cable-core = Cable core
field-device-derived-plug = Plug
field-representation-derived-solenoid-of = Valve
field-representation-derived-bus-symbol = Drawn with
field-function-derived-sockets = Sockets
field-device-derived-main-location = Main location
field-device-derived-position = Valve position
field-device-derived-valve-positions = Valve positions
field-device-derived-bridge = Bridge
field-connection-derived-from-end = From end
field-connection-derived-from-marker = From marker
field-connection-derived-from-part = From part
field-connection-derived-number = Wire number
field-connection-tube-number = Tube number
field-connection-derived-way = Way
field-connection-derived-bus-cable = Cable
field-connection-derived-bus-plugs = Plugs
field-connection-derived-to-end = To end
field-connection-derived-to-marker = To marker
field-connection-derived-to-part = To part
field-device-derived-structure-function = Effective function
field-device-derived-structure-location = Effective location
field-representation-derived-xref = Cross-reference
field-representation-derived-quiet-text = Text not printed here
field-word-carrier = Carrier
field-word-centre-x = Centre X
field-word-centre-y = Centre Y
field-word-description = Description
field-word-fill = Fill
field-word-group = Group
field-word-height = Height
field-word-insulation = Insulation
field-word-label = Label
field-word-label-mode = Label mode
field-word-length = Length
field-word-locked = Locked
field-word-medium = Medium
field-word-pe-bond = PE bond
field-word-position = Position
# A function's and a device's derived connection points (`derived.cp[n]`).
field-word-cp-item = Connection point
field-word-profile = Profile
field-word-shielded = Shielded
field-word-start-x = Start X
field-word-start-y = Start Y
field-word-end-x = End X
field-word-end-y = End Y
field-word-surface = Surface
field-word-twisted = Twisted
field-word-user-defined = User defined
field-word-value-sets = Value sets
field-word-width = Width
field-word-wire-part = Wire part
field-project-derived-company-name = Company name
field-project-settings-workshop-label-profile = Label file
field-word-labels = Labels
field-device-derived-plc = PLC
field-device-derived-variant = Variant
field-device-derived-gland = Gland
field-device-derived-gland-hole = Gland hole
field-device-derived-cabinet = Cabinet
field-function-derived-supply-place = Comes from
field-function-derived-supply-device = Device or strip there
field-placement-derived-holes-item = Hole
field-placement-derived-holes-item-omit = Leave out
field-placement-derived-inside-depth = Inside depth
field-carrier-derived-holes-item = Hole
field-carrier-derived-holes-item-omit = Leave out
field-mounting-surface-derived-holes = Holes
field-surface-feature-derived-kind = Kind
field-surface-feature-derived-size = Size
field-surface-feature-derived-purpose = For
field-surface-feature-derived-made = Made
field-surface-feature-derived-gland = Gland
field-word-datum = Measured from
field-word-measured-from = Measured from
field-word-edge-margin = Edge margin
field-word-hinge = Hinge
field-word-colour = Colour
field-word-csa = Cross-section
field-word-device = Device
field-word-document-kind = Document kind
field-word-function = Function
field-word-functional-assignment = Functional assignment
field-word-installation-site = Installation site
field-word-kind = Kind
field-word-location = Location
field-word-name = Name
field-word-part = Part
field-word-terminal = Terminal
field-word-tube = Tube
field-word-type = Type
field-word-wire = Wire
field-word-potential = Potential
field-word-voltage = Voltage
field-word-fed-from = Fed from
field-word-gives = Gives
field-word-protected-by = Protected by
field-word-channel = Channel
field-word-tag = Tag
field-word-free-length = Free length
field-word-inner-area = Inner area
field-word-wires = Wires
field-word-behind-door = Behind the door
field-word-clearance = Clearance
field-word-footprint = Footprint
field-word-front = Front
field-word-reaches = Reaches
field-word-realised-part = Realised part
field-word-rotation = Rotation
field-word-ways = Ways
props-cp-pin = Pin { $p0 }
props-cp-pin-of = { $p0 } · pin { $p1 }
props-solenoid = Solenoid { $p0 }
# A cylinder's sensors and a sensor's mount and input (doc 11 §3.4).
field-device-derived-driven-by = Driven by
field-device-derived-mounted-on = Mounted on
field-device-derived-sensor-draw = Electrical symbol
field-device-derived-sensor-input = Input
field-device-derived-sensor = Sensors
sensor-row-add = — add…
sensor-link-add = Add sensors…
sensor-link-draw = Draw on an electrical page…
sensor-link-plug = Plug into an input…
sensor-link-plug-instead = Plug in instead…
sensor-draw-not-drawn = not drawn
sensor-draw-none = its part has none
sensor-link-go = Go to { $p0 }
sensor-input-row-wired = { $p0 }, wired
sensor-position-unknown = position
sensor-position-unread = a position reads retracted, extended or intermediate n
sensor-part-unresolved = the part's definitions are in no library: { $p0 }
drive-misfit-thread = The { $p0 } thread of { $p1 } does not fit port { $p2 } of { $p3 } ({ $p4 }).
drive-misfit-stem = The { $p0 } mm stem of { $p1 } does not fit port { $p2 } of { $p3 } ({ $p4 } mm).
drive-misfit-kind = { $p0 } and { $p1 }: it does not go in.
drive-end-external = { $p0 } has an external thread
drive-end-stem = { $p0 } has a stem for a push-in port
drive-port-internal = port { $p0 } of { $p1 } has an internal thread
drive-port-push-in = port { $p0 } of { $p1 } is a push-in for a tube
drive-port-barb = port { $p0 } of { $p1 } is a barb for a tube
sensor-none-waiting = none of these sensors waits for an input: each is plugged in or wired
sensor-inputs-short = { $p0 } has { $p1 } free inputs for { $p2 } sensors: choose fewer sensors or another station
sensor-terminal-inputs-short = { $p0 } has too few free inputs (free: { $p1 }, sensors waiting: { $p2 }, left without one: { $p3 }). Add an input module to { $p0 }, or plug them one at a time.
# An actuator's air and force (doc 11 §5.7): its Duty group's rows, its cells in the tables and why one reads —.
field-device-derived-air = Air and force
field-device-derived-air-why = Air and force
field-device-derived-air-pressure = Pressure
field-device-derived-air-force-adv = Force advancing
field-device-derived-air-force-retr = Force retracting
field-device-derived-air-load-share = Load share
field-device-derived-air-cycle = Air per cycle
field-device-derived-air-minute = Air per minute
field-device-derived-air-flow = Flow needed
via-air-rows = from its part's sizes, the pressure at its ports and its duty
via-air-above = above { DECIMAL($p0) } %
air-row-none = —
air-row-pressure = { DECIMAL($p0) } bar · { $p1 }
air-row-pressure-range = { DECIMAL($p0) }–{ DECIMAL($p1) } bar · { $p2 }
air-row-force = { DECIMAL($p0) } N
air-row-share = { $p0 } %
air-row-cycle = { DECIMAL($p0) } Nl · tubes { DECIMAL($p1) }
air-row-cycle-approx = ≈ { DECIMAL($p0) } Nl · tubes ≈ { DECIMAL($p1) }
air-row-minute = { DECIMAL($p0) } Nl/min
air-row-minute-approx = ≈ { DECIMAL($p0) } Nl/min
air-row-flow = { DECIMAL($p0) } Nl/min · valve { DECIMAL($p1) } l/min
air-row-flow-no-valve = { DECIMAL($p0) } Nl/min
air-why-no-medium = No medium reaches { $p0 }'s ports: give its air supply the medium (the supply's Properties, Medium); without one, draw an air supply on a fluid page
air-why-no-pressure = { $p0 }'s medium is no compressed air above 0 bar: no force or air
air-why-no-part = { $p0 } has no part: no force or air
air-why-not-sized = { $p0 } gives no { $p1 }: no force or air
air-link-edit-part = Edit part…
air-link-choose-part = Choose part…
air-edit-part = — Edit part…
air-choose-part = — Choose part…
air-edit-part-note = { $p0 } · Edit part…
table-reason-air-no-medium = no medium reaches its ports
table-reason-air-no-pressure = its medium is no compressed air above 0 bar
table-reason-air-no-part = it has no part
table-reason-air-not-sized = its part does not give its sizes
table-reason-air-no-cycles = no cycles per minute are typed
props-port = Port { $p0 }
props-port-plug = closed with plug { $p0 }
props-port-plug-no-part = closed with a plug, no part
props-port-silencer = closed with silencer { $p0 }
props-port-silencer-no-part = closed with a silencer, no part
props-port-behind = behind it { $p0 }
# The line to a fitting screwed into a port, which is no tube: the head of its Properties, the line under it, its Tube number.
line-screwed-in = Screwed in
line-screwed-in-where = { $p0 } in port { $p1 } of { $p2 }
line-pushed-in = Pushed in
line-joint-port-where = { $p0 } port { $p1 } in port { $p2 } of { $p3 }
line-screwed-in-no-number = none: the device stands in the port. A tube part or a length makes it a tube.
props-signal = Signal { $p0 }
props-address-profinet = Device name and IP
props-address-profibus = Station address
field-word-product = Product
field-word-place = Place
field-word-notice = Notice
field-device-derived-printed-label = Printed label
choice-page-based = Page-based
block-untitled = untitled

# The members of a record that the program itself writes or reads by name and that its schema does not list: an importer's, each named by
# its source (`qet.*`, `eplan.*`), the company's logo, the project's default for wires.
member-qet-label = QET label
member-qet-structure = QET structure
member-qet-info = QET info
member-qet-folio = QET folio
member-qet-properties = QET properties
member-qet-project-properties = QET project properties
member-qet-designation = QET designation
member-qet-num = QET number
member-qet-titleblock = QET title block
member-qet-function = QET function
member-qet-tension-protocol = QET tension and protocol
member-qet-color = QET colour
member-qet-section = QET cross-section
member-eplan-part = EPLAN part
member-eplan-structure = EPLAN structure
field-word-logo = Company logo
field-word-params = Parameters

## A PLC exchange the project or the file does not allow

plc-no-config = The project has no PLC configuration project: there is nothing to exchange.
plc-config-several = The project has several PLC configuration projects ({ $p0 }); name one.
plc-config-named = The project has no PLC configuration project “{ $p0 }”; it has { $p1 }.
plc-config-named-none = The project has no PLC configuration project “{ $p0 }”; it has none.
plc-no-station = No station of the configuration project has the tag “{ $p0 }”.
plc-invalid-symbols = The export is blocked by EW-PLC-005: { $p0 }
plc-tag-table-empty = the sheet is empty: a tag table starts with the header row
plc-tag-table-columns = the sheet has no column “{ $p0 }” or no column “{ $p1 }”: it is not a tag table
plc-instrument-empty = the table is empty: an instrument list starts with the header row
plc-instrument-columns = the table has no column “{ $p0 }” or no column “{ $p1 }”: it is not an instrument list
plc-instrument-signal = row { $p0 }: the signal type of { $p1 } is “{ $p2 }”; it is DI, DO, AI or AO
plc-instrument-twice = row { $p0 }: the tag { $p1 } is in the list twice
plc-unwritable-rows = The tag table would have { $p0 } rows; a sheet holds at most { $p1 }: export fewer stations.
plc-unwritable = The tag table cannot be written as a workbook.

## An import that is not applied, a re-import of a file that is no earlier import, a parts import that needs a bump

import-apply-too-large = { $p0 } makes more records than one import can record ({ $p1 }); nothing was imported.
import-apply-no-lineage = The import names no lineage; nothing was imported.
import-not-a-reimport = { $p0 } is not an earlier import of this project; import it into a new project instead.
dxf-cache = The underlay's file could not be kept in the underlay cache; embed it instead.
# A part of the table that changed under its published version: its line, its part number and its version.
catalog-needs-bump-row = line { $p0 }: { $p1 } ({ $p2 })
catalog-needs-bump = { $count ->
        [one] 1 part changed under its published version (give the import `--bump` to write it as the next patch version): { $rows }
       *[many] { $n } parts changed under their published version (give the import `--bump` to write them as the next patch version): { $rows }
    }

# A table of the person's own that an import reads, refused: symbol-map.csv beside a QElectroTech file, fndef-map.toml
# of the EPLAN function definitions. $p0 the file; the place in it; what is wrong.
map-file-unreadable = { $p0 } cannot be read
map-file-too-large = { $p0 } is larger than { $p1 }, the most such a table may be
map-file-at = { $p0 }, line { $p1 }: { $p2 }
map-file-at-column = { $p0 }, line { $p1 }, column “{ $p2 }”: { $p3 }
map-file-at-place = { $p0 }, line { $p1 }, character { $p2 }: { $p3 }
symbol-map-unknown-column = the column “{ $p0 }” is no column of a symbol map, which has { $p1 }
symbol-map-missing-column = the column “{ $p0 }” is missing
symbol-map-no-element = the row names no element definition
symbol-map-mapped-already = “{ $p0 }” is mapped by line { $p1 } already
symbol-map-no-function = the row names no function definition
symbol-map-unknown-function = no starter function definition has the key “{ $p0 }”
symbol-map-not-bound = “{ $p0 }” is no coil, contact, terminal or interruption point, the functions a symbol map binds
symbol-map-no-cp = “{ $p0 }” has no connection point “{ $p1 }”; it has { $p2 }
symbol-map-cp-twice = the connection point “{ $p0 }” is named twice
symbol-map-no-text = “{ $p0 }” names no text: write “label”, “user”, “-” or the name of an element information
symbol-map-not-taken-coil = a coil takes nothing in this column
symbol-map-not-taken-contact = a contact takes nothing in this column
symbol-map-not-taken-terminal = a terminal takes nothing in this column
symbol-map-not-taken-ip = an interruption point takes nothing in this column
fndef-map-not-toml = this is not TOML
fndef-map-not-rows = this is not a table of rows: each “[[map]]” row has a category, a group, an id, a fndef and, if needed, a kind, each a text in quotes
fndef-map-row-incomplete = the row needs a category, a group and a fndef, and no empty id
fndef-map-unknown-fndef = “{ $p0 }” is no function definition of the starter library
ewz-unreadable = it cannot be read
ewz-too-large = it is larger than the { $p0 } an .ewz may hold
ewz-entry-name = { $p0 }: “{ $p1 }”
ewz-entry-twice = it holds the entry “{ $p0 }” twice
ewz-limit = it holds more than an .ewz may hold
ewz-entry-damaged = the entry “{ $p0 }” is damaged
ewz-form = it is not in the form of an .ewz this program writes
ewz-not-project-file = it holds “{ $p0 }”, which is no file of a project
ewz-pending = its manifest gives “{ $p0 }” no hash yet (the project was merged)
ewz-hash = “{ $p0 }” does not hold what its manifest says
ewz-missing = its manifest lists “{ $p0 }”, which the archive does not hold
ewz-extract-exists = the folder “{ $p0 }” stands beside it, and an .ewz is extracted into a new folder only
ewz-extract-staging = the folder “{ $p0 }” of another extract, or of one that was interrupted, stands beside it: remove it and try again
ewz-extract-unwritable = “{ $p0 }” could not be written
ewz-extract-verify = “{ $p0 }” did not read back as it was written
ewz-extract-not-durable = the folder “{ $p0 }” is extracted whole, but the disk did not confirm it: it may not survive a power failure
# Why a project was not packed into an .ewz: a file of the project by its path in the project folder.
ewz-pack-unsaved = the project has not been saved yet: save it first
ewz-pack-incomplete = a save is not complete yet: wait until it is, then export again
ewz-pack-changed = “{ $p0 }” changed on disk since the project was saved, by another program
ewz-pack-changed-since-open = “{ $p0 }” changed on disk since the project was opened: open the project again
ewz-pack-merged = the project was merged and is not saved since: save it first
ewz-pack-unreadable = a file of the project cannot be read: { $p0 }
ewz-pack-too-many = the project has { $p0 } files, more than the { $p1 } an .ewz holds: share the project folder instead
ewz-pack-not-git = “{ $p0 }” is no git file an .ewz holds
texts-stepped-aside = Moved the texts of { $p0 } to another place: something now stands where they stood.
texts-stepped-aside-one-more = Moved the texts of { $p0 } and 1 more symbol to other places: something now stands where they stood.
texts-stepped-aside-more = Moved the texts of { $p0 } and { $p1 } more symbols to other places: something now stands where they stood.
pins-on-one-point = { $p0 } stands on { $p1 }, and the page shows no wire between them.
pins-on-one-point-tube = { $p0 } stands on { $p1 }, and the page shows no tube between them.
texts-of-ip = interruption point { $p0 }
texts-of-sensor-mark = the mark of sensor { $p0 }
