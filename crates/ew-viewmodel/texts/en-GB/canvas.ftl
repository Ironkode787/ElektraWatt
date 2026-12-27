# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in en-GB: the page canvas: its tools and their hints, the HUD, the picker, previews, wires,
# boxes, pages and macros. One message per key; `{ $p0 }`, `{ $p1 }`, ... are the arguments, always strings. The
# source language and the fallback of every other.

tool-place = Place
tool-exchange = Change symbol
hint-place = Click or { $p0 } to place. { $p1 }, { $p2 }, { $p3 } and { $p4 } turn it. { $p5 } ends.
hint-choose-strip = Choose the terminal strip in the list. Esc cancels.
hint-place-proposals = Click or { $p0 } to place and connect the proposed wires. Alt+Click or { $p1 } places without them. { $p2 } tries the next target. { $p3 } ends.
hint-select-move = Release, click or { $p0 } to move. { $p1 } cancels.
hint-box-pins-room = The box cannot be made smaller. The pins and their names need this space, with one free step at each corner. Release, click or { $p0 } to resize. { $p1 } cancels.
hint-exchange = Click or { $p0 } to change the symbol. { $p1 } cancels.
move-readout = dx { $p0 } dy { $p1 } mm
place-target-new = new { $p0 }
place-target-join = join { $p0 }
place-target-function = function
place-target-part = new device { $p0 }
# The ghost's pins that stand on a pin of the page, after what is placed: "new device K · not connected: pin 13 on -K1:14".
place-on-pins = not connected: { $p0 }
place-on-pin = pin { $p0 } on { $p1 }
place-on-pin-terminal = terminal { $p0 } on { $p1 }
place-target-variant = { $p0 } · { $p1 }
place-target-terminal = terminal { $p1 } on { $p0 }
place-target-new-strip = the new strip (no tag yet)
place-target-strip-new = { $p0 } (new)
place-turned = Turned { $p0 }°
place-mirrored = Mirrored
place-mirrored-turned = Mirrored, turned { $p0 }°
place-target-box = box
picker-title = Insert symbol
picker-title-device = Insert device
# The line under each browser's title: what it lists, and where the other thing is.
picker-head-symbol = A symbol is a drawing without a part. To place a part with its functions, use Device.
picker-head-device = A device is a part of the catalogue with its functions. To draw without a part, use Symbol.
picker-title-exchange = Change symbol
picker-filter-hint = Search names, part numbers and keywords
picker-no-picture = No symbol yet. Choose one to place this part.
picker-badge-embedded = embedded
picker-badge-starter = starter
picker-badge-library = library
picker-part-function = { $p0 } of { $p1 } { $p2 }
picker-main = main
picker-variant = Variant
picker-comes-with = Comes with
picker-accessory = Accessory
picker-comes-with-line = { $p0 } { $p1 }, { $p2 } { $p3 }
picker-places = Places the { $p0 }
picker-drawn-as-box = Drawn as a device box
picker-holds = { $p0 } functions
picker-terminal-positions-range = { $p0 }–{ $p1 } positions
picker-terminal-positions = { $p0 ->
        [one] 1 position
       *[other] { $p0 } positions
    }
picker-terminal-inputs = { $p0 ->
        [one] 1 input
       *[other] { $p0 } inputs
    }
picker-terminal-modules = { $p0 ->
        [one] up to 1 module
       *[other] up to { $p0 } modules
    }
picker-empty = Nothing matches the filter
picker-nobody-has-it = Nobody has it?
picker-new-symbol = New symbol…
picker-open-in-parts = Open in Parts
picker-empty-parts = No parts in this project yet
picker-empty-parts-filter = No part matches the filter. To assign a part to a placed symbol, select it and use Edit ▸ Choose part…
picker-part-symbol = Choose a symbol…
picker-title-part-symbol = Choose a symbol for { $p0 }
# The line under the title of the symbol chooser of a part without a symbol.
picker-part-symbol-note = This part has no symbol. Choose the symbol to place it with.
picker-empty-black-box = No black-box symbols or parts to place
picker-empty-page = Nothing can be placed on this page
picker-group-project = In this project
picker-group-library = Library
# F28: the device browser's trades.
picker-trade-electrical = Electrical
picker-trade-plc-bus = PLC and bus
picker-trade-pneumatics = Pneumatics
picker-trade-enclosure = Enclosure and mounting
picker-group-libraries = From libraries
picker-cps = Connection points: { $p0 }
chooser-join-question = Join device
chooser-rep-join-question = Join device
chooser-add-part-question = Add to device
chooser-note-whole = { $p0 } and its part { $p1 } become part of the device you choose.
chooser-note-whole-many = { $p0 } and its parts { $p1 } become part of the device you choose.
chooser-note-spare = Only this { $p0 } moves. { $p1 } is removed together with its part { $p2 }.
chooser-note-spare-many = Only this { $p0 } moves. { $p1 } is removed together with its parts { $p2 }.
chooser-note-function = { $p0 } is added to the device you choose.
chooser-new-device = New device
chooser-kind-slot = slot { $p0 }
chooser-kind-level = next level
hud-keys-place-join = { $p0 } rotates · { $p1 } rotates or mirrors · { $p2 } Join device… · { $p3 } done
tool-strip-new = New strip

picker-title-strip = Choose a terminal strip
picker-title-black-box = Insert black box
picker-strip-next = next terminal { $p0 }
hint-select-wire = Drag a round handle to move a segment or a bend of the wire. { $p0 } selects a handle for the arrow keys.
hint-select-handle-up-down = Handle { $p0 } of { $p1 }, horizontal segment: ↑ and ↓ move it one grid step. { $p2 } goes to the next handle, { $p3 } returns to the wire.
hint-select-handle-sideways = Handle { $p0 } of { $p1 }, vertical segment: ← and → move it one grid step. { $p2 } goes to the next handle, { $p3 } returns to the wire.
hint-select-handle-bend = Handle { $p0 } of { $p1 }, bend: the arrow keys move it one grid step. { $p2 } goes to the next handle, { $p3 } returns to the wire.
tool-wire = Wire
hint-wire-armed = Click or { $p0 } on a connection point, a junction or a wire to start. Then click free points to route the wire.
hint-wire-routing = Click a connection point to end, or a free point to place a bend. { $p0 } removes the last bend. { $p1 } cancels.
hint-wire-direct = No free route was found. The wire stays a dashed line. Click free points to route it, or use Route later.
hint-wire-full-junction = This junction already has three wires. End on a wire to make a new junction.
# After a click that placed a bend instead of ending the wire.
hint-wire-bend = Bend placed. Click a connection point to end the wire.
# A click that took nothing, right beside a connection point.
hint-wire-bend-beside = The bend was placed next to a connection point, not on it. Click the point itself to end the wire there. { $p0 } removes the bend.
hint-wire-start-beside = You clicked next to a connection point, not on it. Click the ring of the point to start a wire.
hint-wire-ended-beside = The new wire bends next to a connection point but is not connected to it. { $p0 } removes the wire.
hint-wire-click-tee = Click to connect to the line under the pointer with a bevel. Press { $p0 } for a dot. Alt+Click places a bend instead.
hint-wire-click-dot = Click to connect to the line under the pointer with a dot. Press { $p0 } for a bevel. Alt+Click places a bend instead.
hint-wire-click-start = This is the start point. Click further away to place a bend.
hint-wire-over-text = The route crosses a text. A route around the text is much longer.
hint-wire-round = The wire goes around an object between these two points. Click free points to route it differently.
hint-tube-armed = Click or { $p0 } on a port, a junction or a tube to start. Then click free points to route the tube.
hint-tube-routing = Click a port to end the tube, or a free point to place a bend. { $p0 } removes the last bend. { $p1 } cancels.
hint-tube-bend = Bend placed. Click a port to end the tube.
hint-tube-bend-beside = The bend was placed next to a port, not on it. Click the port itself to end the tube there. { $p0 } removes the bend.
hint-tube-start-beside = You clicked next to a port, not on it. Click the ring of the port to start a tube.
hint-tube-ended-beside = The new tube bends next to a port but is not connected to it. { $p0 } removes the tube.
wire-readout = { $p0 } mm
junction-title = Junction { $p0 }
junction-style = Style
junction-style-dot = Dot
junction-style-bevel = Bevel
junction-wiring = Wiring
junction-wiring-star = Star
junction-wiring-chain = Chain
junction-wiring-default = Style default
junction-sequence = Sequence (Alt+Up, Alt+Down)
junction-wires = Physical wires
junction-wire-row = { $p0 }: { $p1 } to { $p2 }
junction-orient = { $p0 } (R)
ip-choice-source = Source
ip-choice-target = Target
hint-supply = Click or { $p0 } to place the supply marks. { $p1 } goes back to the form.
tool-box_pin = Pin name
hint-box-pin-add = Type the pin's name. Enter adds the pin. { $p0 } adds it and starts the next pin on this side. Esc cancels.
hint-box-pin-name = Type the pin's name. Enter confirms. Esc cancels.
hint-box-pin-armed = Add pin: the pin goes on the edge of the box nearest the pointer. Click where you want it, then type the name. Esc cancels.
label-box-pin-new = new pin
tool-ip = Interruption point
tool-supply = Supply
tool-black_box = Black box
hint-ip = Click or { $p0 } to place. { $p1 } changes the direction. Type to enter a name. { $p2 } ends.
hint-ip-external = Click or { $p0 } to place the external connection point. Type to enter a name. { $p1 } ends.

# The Black box tool takes two corners; the armed hint says so before the first click.
box-chip-armed = Black box: click two corners
hint-box-armed = Click the first corner of the box, then the opposite corner. { $p0 } ends.
hint-box-part-armed = This part has no symbol and is drawn as a box. Click the first corner, then the opposite corner. { $p0 } ends.
hint-box-place = Click to place. { $p0 } ends.
place-target-click = { $p0 }: click to place
hint-card-plan = { $p1 }: { $p2 } here, { $p3 } on { $p0 ->
        [one] a new page
       *[other] { $p0 } new pages
    } after { $p4 }.
hint-card-plan-count = { $p1 }: { $p2 } channels here, { $p3 } on { $p0 ->
        [one] a new page
       *[other] { $p0 } new pages
    } after { $p4 }.
hint-terminal-plan = { $p1 }: positions { $p2 } here, { $p3 } on { $p0 ->
        [one] a new page
       *[other] { $p0 } new pages
    } after { $p4 }.
hint-card-no-room = { $p1 }: no room for { $p0 ->
        [one] a new page
       *[other] { $p0 } new pages
    } after { $p2 } in section { $p3 }. Use Edit section… on the section's row to extend the range.
hint-card-own-box-wide = The box of the part is wider than the drawing area of this page. It is drawn as { $p0 } boxes of { $p1 }.
hint-box-outline = Click or { $p0 } at the opposite corner. { $p1 } starts again.
hint-box-dropped = Click or { $p0 } at the first corner. Press { $p1 } again to exit the tool.
tool-text = Text
tool-text_edit = Edit text
tool-graphic = Graphic
hint-text-armed = Click or { $p0 } to place the text. { $p1 } ends.
hint-text-typing = Type the text. Enter places it. Esc cancels.
hint-text-edit = Type the new text. Enter confirms. Esc cancels.
hint-graphic-armed = Click or { $p0 } at the first point. { $p1 } ends.
hint-graphic-drawing = Click or { $p0 } at the next point. { $p1 } or a double click finishes a polyline or a polygon. { $p2 } removes the last point.
chooser-accessory-part = Choose the part
tool-image = Image
hint-image-picking = First choose an image from the project
hint-image-armed = Click or { $p0 } at the first corner. { $p1 } ends.
hint-image-placing = Click or { $p0 } at the opposite corner. { $p1 } or { $p2 } removes the first corner.
marker-mode-per_wire = As set per wire
marker-mode-all = All wires
marker-mode-deviations = Deviations
marker-mode-explicit = Explicit overrides
marker-mode-none = None
box-style-dotted = Dotted
box-style-dash_dot = Dash-dot
tool-marker = Wire annotation
tool-structure_box = Structure box
marker-crossed = { $p0 } crossed
hint-marker-armed = Drag across the wires to mark them, or press { $p0 }, move and press { $p0 } again. { $p1 } ends.
hint-marker-crossing = Release or press { $p0 } to select the crossed wires
hint-marker-typing = Set the cross-section and colours if required. { $p0 } places the annotation. { $p1 } cancels.
hint-structure-box-armed = Click or { $p0 } at the first corner. { $p1 } ends.
hint-structure-box-outline = Click or { $p0 } at the next corner. { $p1 } or a double click closes the box. Two corners make a rectangle.
hint-structure-box-typing = Set the style, caption, location and external point. { $p0 } places the box. { $p1 } cancels.

tool-select = Select
tool-measure = Measure
hint-select = Click to select. Drag to select with a rectangle.
hint-select-band-encloses = Dragged to the right: selects only items that are completely inside. Drag to the left to select everything it touches.
hint-select-band-touches = Dragged to the left: selects everything it touches. Drag to the right to select only items that are completely inside.
hint-select-cp = To start a wire at this connection point, press { $p0 } and click the point
hint-measure-armed = Click or { $p0 } at the first point
hint-measure-measuring = Click or { $p0 } at the second point. { $p1 } starts again.
measure-label = dx { $p0 } dy { $p1 } mm, { $p2 } mm
preview-chip = Preview: { $p0 }
preview-chip-stale = Preview: { $p0 } (out of date)
preview-chip-failed = “{ $p0 }” has no preview: { $p1 }
preview-chip-change = { $p0 } → { $p1 }
link-preview-title = { $p0 }
# The line under the link preview's title, with the key of `nav.follow`.
link-preview-go = Click the link or press { $p0 } to go there

# The link preview's accessible node.
link-preview-node = Link preview: page { $p0 }, cell { $p1 }
link-preview-node-page = Link preview: page { $p0 }

# The tooltip of a page link under the pointer, with its target's cell or folio.
tip-link = Click to go to { $p0 }

# What the not-counted-yet chips and the Messages header's "n not counted yet" count; a chip that opens them in
# Messages says so after it, the header's count, in Messages already, does not.
tip-pending = Found on the page you are editing, and counted once you leave the page or run Check project.
tip-pending-open = Click to open them in Messages.
canvas-cursor-live-cp = , connection point { $p0 }
marker-export-dxf = Exported DXF to { $p0 }
canvas-name = Page { $p0 }, { $p1 }
canvas-description = { $p0 }, zoom { $p1 }
canvas-stats-fps = { $p0 } fps
canvas-stats-frame = frame p99 { $p0 } ms
canvas-stats-phase = { $p0 } p99 { $p1 } ms
canvas-stats-tiles = tiles pending { $p0 }
canvas-stats-backend = backend { $p0 }
hud-name = Tool

# The pick stack in words.
hud-stack = { $p0 } objects overlap here · click again to select the next
hud-selected = { $p0 } selected · { $p1 } deletes
hud-selected-rotates = { $p0 } rotates
hud-selected-moves = { $p0 } moves
chip-clamp-side = { $p0 } · { $p1 ->
        [field] field side
       *[other] cabinet side
    }
hud-terminal-sides = { $p0 }: { $p1 ->
        [cabinet] { $p2 } ({ $p3 }) and { $p4 } ({ $p5 }) are both the cabinet side
        [field] { $p2 } ({ $p3 }) and { $p4 } ({ $p5 }) both go to the field
        [mixed] the field side differs per terminal
       *[sides] { $p2 } ({ $p3 }) is the cabinet side, { $p4 } ({ $p5 }) the field side
    }{ $p6 ->
        [open] {" · "}not wired yet, so the row turns to the first wire
       *[wired] {""}
    }
hud-side-above = above
hud-side-below = below
hud-side-left = left
hud-side-right = right
hud-wire-selected = { $p0 } selected · { $p1 } chooses a handle for the arrow keys · { $p2 } deletes
hud-keys-place = { $p0 } rotates · { $p1 } rotates or mirrors · { $p2 } done
hud-sensor-count = sensor { $p0 } of { $p1 }
hud-connect-on-move-on = { $p0 } Connect on move: on
hud-connect-on-move-off = { $p0 } Connect on move: off
hud-place-wires = connects { $p0 } · Alt+Click or { $p1 } places without wires

# FIXPT41: the IP tool's ghost on a pin.
hud-ip-connects = connects to { $p0 }

# The Supply tool's ghost: a mark on a pin joins it.
hud-supply-connects = { $p0 } connects to { $p1 }

# The proposal's base is taken; the HUD and the placement toast say the name it gets.
hud-ip-taken = { $p0 } is in use, so this point is { $p1 }.

# The IP tool's role in words, so "target" and "star source" explain themselves.
hud-ip-source = source: the potential goes from here to the targets. One source per name
hud-ip-target = target: the potential arrives here from the source
hud-ip-undirected = undirected: connects in both directions
hud-ip-star = star source: feeds every point of the name
# The other half of a name that has one, said before the click (the tool turned to Target without a word).
hud-ip-next-target = next: a target for { $p0 }. The source is already drawn
hud-ip-next-source = next: the source for { $p0 }. The targets are already drawn
hud-ip-next-target-lone = next: another target for { $p0 }. There is no source yet. D makes this point the source
# While the IP tool's name field holds the keys, D is a letter of the name: the HUD says how to give the keys back.
hud-ip-field-keys = Enter confirms the name, then { $p0 }: { $p1 }

# W42b: the IP tool's ghost label of a starred point ("<name> <direction>" otherwise).
ghost-ip-star = { $p0 } star source
ip-direction-source = source
ip-direction-target = target
ip-direction-undirected = undirected
pages-title = Pages
page-rendering = Rendering page { $p0 }…
page-no-pages = The project has no pages.
goto-title = Go to page or cell
goto-hint = Folio or cell
canvas-cp-unused = Mark { $p0 } not used
canvas-cp-used = Mark { $p0 } used
canvas-cp-rename = Rename pin { $p0 }…
# The canvas context menu's entries that fit the thing under the pointer.
canvas-bridge-over = Bridge terminals { $p0 } and { $p1 } (passes { $p2 })
canvas-bridge-levels = Bridge terminals on each level (passes { $p0 })
canvas-make-cable = Make cable from the selection…
canvas-go-partner = Go to partner { $p0 }
canvas-go-partner-none = Go to partner
# A pin with no wire to select (it touches a terminal directly) is named on its device's menu.
canvas-potential-pin = Potential at { $p0 }…
canvas-ip-direction = Direction: { $p0 }
canvas-place-terminals = Place terminals on a page…
canvas-edit-strip = Edit strip
# The strip editor's row menus (doc 16 §5.2): a terminal's, a strip's and an accessory's row.
canvas-strip-insert-before = Insert terminal before
canvas-strip-add-at-end = Add terminal at the end
canvas-accessory-move-up = Move up
canvas-accessory-move-down = Move down
canvas-accessory-leave-off = Leave off
canvas-accessory-add-after = Add accessory after…
canvas-add-contact = Add contact { $p0 }
canvas-add-contact-none = Add contact
canvas-go-coil = Go to coil { $p0 }
canvas-page-properties = Page properties
canvas-go-to = Go to { $p0 }
canvas-device-delete = Delete
canvas-medium-delete = Delete medium
# Delete on a generated page of the Pages list: $p0 the block's name, $p1 its folios (912, 912–912.3).
canvas-report-block-delete = Delete report block “{ $p0 }” ({ $p1 })
# Delete on a row of a marking of several rows of the Pages list: $p0 what goes ("1 page and 2 report blocks").
canvas-marking-delete = Delete { $p0 }
canvas-marking-pages = { $p0 ->
        [one] 1 page
       *[other] { $p0 } pages
    }
canvas-marking-blocks = { $p0 ->
        [one] 1 report block
       *[other] { $p0 } report blocks
    }
canvas-go-to-none = Go to
tip-wire-unrouted = This wire has no route and is drawn as a thin dashed line. Move what is in the way and choose Route.
retag-pair = { $p0 } is now { $p1 }
terminal-in-sentence = { $p0 } terminal { $p1 }

# FX38d: a pin whose designation the device shares, by its position in words ("-1A4 pin - (2nd)").
pin-in-sentence = { $p0 } pin { $p1 } ({ $p2 })
marker-export = Exported PDF to { $p0 }
marker-recovered = { $p0 ->
        [one] Recovered 1 change from the journal
       *[other] Recovered { $p0 } changes from the journal
    }
label-paste-outside = some of it outside the drawing area
label-paste-goes-on = goes on as { $p0 } · { $p1 }: new strip
label-paste-new-strip = new strip · { $p1 }: goes on as { $p0 }
label-paste = Paste { $p0 }
label-paste-move = Move { $p0 }
label-paste-and = { $p0 } and { $p1 }
label-paste-list = { $p0 }, { $p1 }
label-paste-symbols = { $p0 ->
        [one] 1 symbol
       *[other] { $p0 } symbols
    }
label-paste-wires = { $p0 ->
        [one] 1 wire
       *[other] { $p0 } wires
    }
label-paste-other = { $p0 ->
        [one] 1 other item
       *[other] { $p0 } other items
    }
label-paste-dropped = { $p0 ->
        [one] 1 wire left out because its other end was not copied.
       *[other] { $p0 } wires left out because their other end was not copied.
    }
tool-paste = Paste
hint-paste = Click or { $p0 } to paste. { $p1 } ends.
hint-paste-move = Click or { $p0 } to move. { $p1 } stops.
overview-page-title = Valve terminal { $p0 }
canvas-solenoid-draw = Draw solenoid { $p0 } on an electrical page…
canvas-solenoid-draw-here = Draw solenoid { $p0 } on this page…
canvas-place-on-canvas = Place on canvas…
canvas-valve-go = Go to the valve { $p0 }
picker-blank = Blanking plate
picker-blank-detail = closes the position, no valve
canvas-plug-draw-here = Draw the plug of { $p0 } on this page…
draw-plug-of = Plug of { $p0 }
draw-page-title = Draw on an electrical page
draw-page-new-title = Solenoids
draw-page-new-title-sensors = Sensors
sensor-draw-what = Sensor { $p0 }
sensor-adds = Adds { $p0 }, part { $p1 }.
sensor-form-actuators-many = { $p0 } actuators, { $p1 } to { $p2 }
sensor-input-choice = { $p0 } of { $p1 }
sensor-left-wired = Not plugged, already wired
sensor-entry-draw = Draw on an electrical page…
sensor-entry-plug = Plug into an input…
sensor-entry-plug-all = Plug all sensors of the valve terminal…
sensor-entry-go-input = Go to input
sensor-entry-go-symbol = Go to its symbol
sensor-entry-plug-another = Plug into another input…
sensor-entry-wire-instead = Wire instead…
sensor-entry-unplug = Unplug
sensor-entry-plug-instead = Plug in instead…
sensor-entry-select = Select sensor
sensor-entry-plug-station = Plug into inputs of { $p0 } ({ $p1 } free)
canvas-solenoid-go = Go to solenoid { $p0 } at { $p1 }
canvas-solenoid-output = Go to the output of solenoid { $p0 } ({ $p1 })
canvas-solenoid-pin = Go to solenoid { $p0 }: pin { $p1 } of the plug of { $p2 }
canvas-plug-draw = Draw the plug of { $p0 } on an electrical page…
canvas-position = Position { $p0 }: { $p1 }
canvas-position-empty = empty
canvas-position-blank = blanking plate
canvas-medium-none-go = No medium: go to the air supply { $p0 } and choose one there
canvas-plug-go = Go to the plug of { $p0 } at { $p1 }
canvas-place-port = Place port { $p0 }
canvas-plc-unlock-module-starts = Unlock module starts
canvas-plc-unlock-symbols = Unlock symbols
canvas-plc-unlock-plc-data = Unlock PLC data
canvas-line-medium = Medium: { $p0 }
canvas-valve-add = Add valve at position { $p0 }
canvas-cell-fill = Fill position { $p0 }…
canvas-cell-replace = Replace at position { $p0 }…
canvas-cell-empty = Empty position { $p0 }
canvas-cell-blank = Blanking plate at position { $p0 }
canvas-valve-used = Set used
canvas-valve-spare = Set spare
canvas-valve-blank = Blank position { $p0 }
canvas-port-plug = Plug port { $p0 }
canvas-port-open = Open port { $p0 }
canvas-line-kind = Line kind: { $p0 }
marker-export-table = Exported the table to { $p0 }
link-preview-go-none = Click the link or use Page ▸ Follow cross-reference to go there
hint-termination = on or off, as set on the termination switch. Leave empty if the port has no switch.
canvas-cursor-description = , cursor { $p0 } x { $p1 } y { $p2 } mm
canvas-cursor-description-no-cell = , cursor x { $p0 } y { $p1 } mm
canvas-cursor-name = Canvas cursor
canvas-cursor-live = { $p0 }, x { $p1 } y { $p2 } mm
canvas-cursor-live-link = , link to { $p0 }
page-grid-fit-title = Change the connection grid
page-grid-fit-ok = Change and fit
page-grid-fit-foot = Page { $p0 } has { $p1 } items and { $p2 } wires. On the { $p3 } grid, { $p4 } items are moved and the wires are redrawn. Undo reverses this in one step.
# Draw ▸ Place ▸ Terminal…'s form.
terminal-form-title = Place terminals
terminal-levels-one = 1: a terminal of one level
terminal-levels-two = 2: a block of two levels, one terminal and one part with a number on each level
terminal-levels-many = { $p0 }: a block of { $p0 } levels, one terminal and one part with a number on each level
canvas-choose-part-strip = { $p0 ->
        [one] Choose part for 1 terminal without one…
       *[other] Choose part for { $p0 } terminals without one…
    }
preview-none = No preview is open
preview-header = Preview: { $p0 } · as of rev { $p1 }
preview-title = Preview: { $p0 }
preview-stale = stale
preview-records = { $p0 ->
        [one] 1 item
       *[other] { $p0 } items
    }
preview-library-items = { $p0 ->
        [one] 1 library item
       *[other] { $p0 } library items
    }
preview-records-made-of = { $p0 }: { $p1 }
preview-move-lead = { $p0 ->
        [one] Moves 1 symbol to page { $p1 }
       *[other] Moves { $p0 } symbols to page { $p1 }
    }
preview-move-card-lead = Moves { $p0 } to the pages { $p1 }
preview-card-only-here = Devices on no other schematic page
preview-card-in-cabinet = { $p0 } (in the cabinet)
preview-card-only-here-delete = { $p0 ->
        [one] Delete this device too
       *[other] Delete these devices too
    }
preview-card-pages-go = { $p0 ->
        [one] Page { $p1 }, created for { $p2 }, is moved with it
       *[other] Pages { $p1 }, created for { $p2 }, are moved with it
    }
preview-move-lead-new = { $p0 ->
        [one] Moves 1 symbol to the new page { $p1 }
       *[other] Moves { $p0 } symbols to the new page { $p1 }
    }
preview-move-no-room = Page { $p0 } has no free space for the symbols and their texts. Check where they are placed.
preview-move-relocated = { $p0 }: location changes from { $p1 ->
        [none] none
       *[other] { $p1 }
    } to { $p2 ->
        [none] none
       *[other] { $p2 }
    }
reason-move-other-location = page { $p0 } has no place outside the structure boxes of another location
preview-move-layout-lead = { $p0 ->
        [0] Moves layout { $p1 } to { $p2 }
        [one] Moves layout { $p1 } and 1 device to { $p2 }
       *[other] Moves layout { $p1 } and { $p0 } devices to { $p2 }
    }
preview-move-layout-sections = Sections moved
preview-move-layout-pages = Pages moved
preview-move-layout-boxes = Structure boxes moved
preview-move-layout-devices = Devices moved
# Move layout's card: what prints otherwise after the move. {0} the count, {1} the folios or the tags, {2} the new
# location.
preview-move-layout-prints = What prints otherwise
preview-move-layout-prints-pages = { $p0 ->
        [one] Page { $p1 } shows { $p2 } as the location in the title block.
       *[other] Pages { $p1 } show { $p2 } as the location in the title block.
    }
preview-move-layout-prints-devices = { $p0 ->
        [one] { $p1 } shows { $p2 } where the tag includes the location.
       *[other] { $p1 } show { $p2 } where the tag includes the location.
    }
preview-move-layout-left = { $p0 } no longer has devices or pages. You can delete it on its row.
# Merge into…'s card: {0} the node merged, {1} the node it is merged into.
preview-merge-lead = Merges { $p0 } into { $p1 }
preview-merge-nodes = Nodes moved
preview-merge-layouts = Panel layout moved
preview-merge-deleted = { $p0 } is deleted.
# A notice of the Preview tab that names a list: {0} what the list holds, {1} the list.
preview-notice-list = { $p0 }: { $p1 }
preview-tags-count = { $p0 ->
        [one] 1 tag
       *[other] { $p0 } tags
    }
preview-wires-count = { $p0 ->
        [one] 1 wire number
       *[other] { $p0 } wire numbers
    }
preview-tubes-count = { $p0 ->
        [one] 1 tube number
       *[other] { $p0 } tube numbers
    }
preview-xrefs-count = { $p0 ->
        [one] 1 cross-reference text
       *[other] { $p0 } cross-reference texts
    }
preview-library-devices = Affected devices: { $p0 }
preview-changes-count = { $p0 ->
        [one] 1 change
       *[other] { $p0 } changes
    }
preview-pages-count = { $p0 ->
        [one] 1 page
       *[other] { $p0 } pages
    }
preview-entities = Changes
preview-notices = Details
preview-tags = Tags
preview-xrefs = Cross-references
preview-wires = Wire numbers
preview-tubes = Tube numbers
preview-wire-ends = from { $p0 } to { $p1 }
preview-pages = Pages
preview-open-chip = Preview open: { $p0 }
preview-show = Show
preview-apply = Apply
preview-cancel = Cancel
canvas-scroll-horizontal = Scroll the page sideways
canvas-scroll-vertical = Scroll the page up and down
marker-saved = Saved
renumber-pages-title = Renumber pages
renumber-devices-title = Renumber devices
# Copy pages… (doc 06 §3.6).
page-copy-title = Copy pages
page-copy-lead = { $p0 ->
        [one] Copy page { $p1 }
       *[other] Copy { $p0 } pages: { $p1 }
    }
page-copy-continued = Interruption points whose copies continue the points outside the copy: { $p0 }
page-copy-texts = { $p0 ->
        [one] 1 text with the name of a copied device or interruption point is changed to the name of the copy
       *[other] { $p0 } texts with the name of a copied device or interruption point are changed to the name of the copy
    }
page-copy-texts-left = Texts that are not changed, because several copied devices have the tag in the text: { $p0 }
page-copy-titles = Page titles that change: { $p0 }
page-copy-title-renamed = { $p0 } → { $p1 }
# The word of a structure aspect in a sentence ("Created location +K1", "as the location to replace").
structure-aspect = { $p0 ->
        [function] function
        [location] location
        [functional_assignment] functional assignment
        [installation_site] installation site
        [document_kind] document kind
        [type] type
        [user_defined] user-defined node
       *[other] node
    }
page-copy-kept = { $p0 ->
        [one] The copy keeps { $p1 }, but section { $p2 } has { $p3 }. To put it in another node, choose { $p1 } as the { $p4 } to replace.
       *[other] The copies keep { $p1 }, but section { $p2 } has { $p3 }. To put them in another node, choose { $p1 } as the { $p4 } to replace.
    }
page-copy-kept-no-node = { $p0 ->
        [one] The copy keeps { $p1 }, but section { $p2 } has none. To put it in another node, choose { $p1 } as the { $p3 } to replace.
       *[other] The copies keep { $p1 }, but section { $p2 } has none. To put them in another node, choose { $p1 } as the { $p3 } to replace.
    }
page-copy-refused = Copy pages: { $p0 }
tool-macro = Macro
hint-macro = Click or { $p0 } to insert the macro. { $p1 } ends.
label-macro = Insert { $p0 }
# The words of a text-slots value in the macro value table ("slot 2: at 10; -5 mm, turned 90°,
# hidden; slot 3: shown"), each a word the cell reads back.
macro-slots-default = as the symbol
macro-slots-slot = slot
macro-slots-at = at
macro-slots-turned = turned
macro-slots-hidden = hidden
macro-slots-shown = shown
macro-conflict-tag = The tag { $p0 } is already used by another device
macro-conflict-pairs = { $p0 ->
        [one] { $p1 } pairs with an existing interruption point
       *[other] { $p1 } pairs with { $p0 } existing interruption points
    }
macro-conflict-address = The PLC address { $p0 } is taken
macro-conflict-process-tag = The process tag { $p0 } is in use
macro-conflicts = Conflicts
macro-no-conflicts = No conflicts

# FX38d: a failed macro card leads with what blocks the apply in words; the rule code follows in secondary text.
macro-failed = { $p0 ->
        [one] The macro clashes with this project and cannot be inserted here (1 conflict)
       *[other] The macro clashes with this project and cannot be inserted here ({ $p0 } conflicts)
    }
macro-failed-other = The macro cannot be inserted here: { $p0 }
macro-value-set = Value set
macro-value-set-defaults = Defaults
macro-no-preview = No preview
macro-preview-name = Preview of { $p0 }
macro-devices = Devices
macro-variables = Variables
macro-version = Version { $p0 } · { $p1 }

# Cycle 39 (FIX39b-1): the HUD's short prompt while the paste choice's cards are open.
hud-paste-versions-one = Another version of { $p0 } is in the project. Choose in the card below
hud-paste-versions-many = Other versions of { $p0 } are in the project. Choose in the card below
hud-paste-update = Apply the update in the card below. Pasting then continues
preview-field-content = content
preview-change-added = Added
preview-change-changed = Changed
preview-change-removed = Removed

# The change size of a paste choice's conflict row in words (the describe line keeps patch, minor, major).
paste-class-patch = a data change
paste-class-minor = a compatible change
paste-class-major = a breaking change
paste-adapt = Use the project's copy
paste-update = Update the project's copy

# The lane's own additions beside §9.5 (proposed): a conflict row of the card, the action's label and the
# refusal without a choice card.
paste-conflict = { $p0 }: this project { $p1 }, pasted { $p2 }, { $p3 }
macro-values = Values
macro-value-label = { $p0 } ({ $p1 })
# A macro variable's line with its default.
macro-variable-default = { $p0 } = { $p1 }
# A macro variable's type in words: the words the macro insert's refusals use for it.
var-type-text = text
var-type-ident = identifier
var-type-number = number
var-type-bool = true or false
var-type-state = state
var-type-part = part reference
var-type-process-tag = process tag
var-type-channel-binding = channel number
var-type-address = address
var-type-tag-counter = tag counter
var-type-device-ref = device
var-type-text-slots = text slots
macro-failed-value = The macro cannot be inserted with the value typed for { $p0 }.
tool-layout_place = Place device
tool-gland_place = Place glands
hint-layout-place = Click or release to place. { $p0 } ends.
hint-gland-place = Release to place the glands. { $p0 } ends.
hint-gland-place-keys = { $p0 } places the glands at the current position. Or enter the centre of the first gland on the card. { $p1 } ends.
hint-layout-idle = Drag a device from Unplaced devices onto the page
hud-layout-place = Place { $p0 } · enter a dimension or use the arrows · Enter places · { $p1 } next device · { $p2 } done
# The same while a measure field of the card holds the keys: $p0 the device, $p1 the key that gives them back to the page.
hud-layout-place-field = Place { $p0 } · Tab next dimension · Enter places · { $p1 } back to the page

# Each key only where the selected placement takes it.
hud-layout-selected = { $p0 } selected · arrows move them together · { $p1 }: { $p2 }
hud-layout-selected-plate = { $p0 } selected · arrows move it · { $p1 } turns · { $p2 }: { $p3 }
hud-layout-selected-rail = { $p0 } selected · arrows move it along the rail · { $p1 } flips · { $p2 }: { $p3 }
hud-layout-delete = delete
hud-layout-selected-one = { $p0 } selected · arrows move it · { $p1 }: { $p2 }
hud-layout-wait = { $p0 ->
        [one] 1 still to place on this { $p1 ->
            [door] door
            [plate] plate
            [top] top
            [bottom] bottom
           *[other] side
        }
       *[other] { $p0 } still to place on this { $p1 ->
            [door] door
            [plate] plate
            [top] top
            [bottom] bottom
           *[other] side
        }
    }
hud-layout-route-next = Next: use Route to route the wires through the ducts and calculate their lengths
hud-layout-ways-stale = { $p0 ->
        [one] The route of 1 wire is out of date. Use Route to update it
       *[other] The routes of { $p0 } wires are out of date. Use Route to update them
    }
hud-list-page = Page { $p0 } of { $p1 } of this list
hud-list-next = Next page
hud-list-previous = Previous page
hud-layout-locate-first = Next: set the location of the cabinet's devices to { $p0 }, then drag them from Unplaced devices onto the plate
hud-layout-give-location = Give location { $p0 }…
locate-title = Give devices their location
locate-ok = Give location
hud-layout-start = Start with an enclosure. Use Enclosure on the Draw tab to place one with its mounting plate on this page
tool-rail_draw = Rail
tool-duct_draw = Duct
hint-rail-draw = Click the start of the rail, then the end. { $p0 } cancels.
hint-rail-draw-end = Click the end of the rail. { $p0 } removes the start point. { $p1 } cancels.
hint-duct-draw = Click the first point of the duct, then each next point. A double click or { $p0 } finishes. { $p1 } cancels.
hint-duct-draw-next = Click the next point. A double click or { $p0 } finishes. { $p1 } removes the last point.
draw-length = { $p0 } mm
draw-duct-size = { $p0 } × { $p1 } mm
draw-options-part = Part
draw-options-width = Width (mm)
draw-options-height = Height (mm)
draw-options-no-part = No part
canvas-labels-tags = Labels: Tags
canvas-labels-item-numbers = Labels: Item numbers
canvas-labels-both = Labels: Both
canvas-labels-tags-or-numbers = Labels: Tags or numbers
devices-location-title = Location of the devices
devices-location-ok = Set location
# Ruling 7: a terminal strip without a tag yet, and the Terminal strips table of a project with strips but no terminal.
strip-no-tag-yet = New terminal strip · no tag yet
tip-line-on-cp = Lines do not connect. Draw a wire instead.
tip-derived-tag = Tags are computed from the structure and the counter.
tip-generated-page = This page is generated from a report block.
tip-wheel-zooms = The mouse wheel zooms the page. To scroll with the wheel and zoom with Ctrl and the wheel, turn on View ▸ Mouse wheel scrolls.
cable-new-title = New cable
connect-cores-title = Connect cores
cable-wires-count = { $p0 ->
        [one] 1 wire
       *[other] { $p0 } wires
    }
bus-cable-lines-count = { $p0 ->
        [one] the bus line
       *[other] { $p0 } bus lines
    }
picker-symbol-other-grid = This symbol is drawn on the { $p0 } connection grid, and this page uses { $p1 }. Choose Place to place it with the connection points on the grid of this page.
route-folio = folio { $p0 }
route-preview-lead = Route: { $p0 }. { $p1 } wires get a new route. This includes { $p2 } broken wires that you drew. Nothing has changed yet.
route-reason-wires = No route found for { $p0 }. Other wires are in the way.
route-reason-symbols = No route found for { $p0 }. Symbols are in the way.
route-reason-points = No route found for { $p0 }. Connection points of other wires are in the way.
route-reason-four-way = No route found for { $p0 }. It would be the fourth wire at a junction.
route-reason-reach = No route found for { $p0 }. The wire or its end point is too far outside the sheet. The wire is not changed.
route-his = You drew this wire and it is broken. It gets a new route: { $p0 }.
route-against-order = Wire { $p0 } and the other wires of the potential are not connected in the order of the symbols. Connect them in that order to get a straight rail.
route-selection-hint = Select nothing to route the whole page.
route-kept = { $p0 ->
        [one] 1 wire keeps the current route.
       *[other] { $p0 } wires keep the current route.
    }
route-preview-lead-his = { $p0 ->
        [one] Route: { $p1 }. 1 wire you drew gets a new route. Nothing has changed yet
       *[other] Route: { $p1 }. { $p0 } wires you drew get a new route. Nothing has changed yet
    }.
route-more = { $p0 } more
drawing-title = Import { $p0 }
drawing-dxf-text = { $p0 } is a DXF drawing. Add it as a new graphic page, or place it under the current page as an underlay for tracing.
drawing-dwg-text = { $p0 } is a DWG drawing. It is converted to DXF with the ODA File Converter.
drawing-pdf-text = { $p0 } is a PDF. The first page is placed under the current page as an underlay for tracing.
drawing-unitless = The drawing has no unit, so it is read in millimetres.
drawing-converter = ElektraWatt does not include the ODA File Converter. Install it from the Open Design Alliance. During the import you choose the program file once.
drawing-underlay-text = An underlay is kept outside the project unless it is embedded. A customer's drawing may be confidential. Embed it only if the project may contain it.
drawing-page = Add as page
drawing-underlay = Place under page { $p0 }
drawing-embed = Place and embed
canvas-plc-of = PLC: { $p0 }
canvas-plc-add-to = Add to { $p0 }
canvas-plc-add-new = Add to a new PLC
canvas-plc-add = Add to PLC
hint-date = A date, such as { $p0 }
hint-select-legend = The legend fits here. Right-click and choose Add legend to list the items next to the layout.
keep-in-place-untagged = a symbol without a tag
canvas-medium-none = No medium. Choose one on the air supply.
hud-bus-page-steps = 1 Put the stations here (right-click ▸ Put a station on this page…) · 2 Connect the ports with Wire · 3 Enter the addresses in the Bus panel
box-side-top = Top
box-side-bottom = Bottom
box-side-left = Left
box-side-right = Right
box-side-invalid = Put the pin on the top, bottom, left or right edge.
box-new-part = New part
box-what-line = Device box · { $p0 }
box-line = The box with pins that is drawn for a device of this part
box-pins-from-channels = The pins of this part come from its channels and supply pins. Change their names and potentials in Parts under PLC. Change the output voltage of a digital output in the pin table. Use Arrange… to set the position of each pin and the size of the box.
box-pins-from-symbol = This part is drawn with a symbol and uses the connection points of that symbol. Change them in the symbol.
box-pin-unknown = The part does not have this pin.
box-pin-on-step = The pin stays at { $p0 } mm. { $p2 } mm is not possible, because a pin must be on a step of { $p1 } mm and away from the corners.
box-size-floor-width = The box cannot be narrower than { $p0 } mm, because pin { $p1 } is one step from the corner on that side. Move the pin along the edge to make the box narrower.
box-size-floor-height = The box cannot be lower than { $p0 } mm, because pin { $p1 } is one step from the corner on that side. Move the pin along the edge to make the box lower.
box-pin-name = Name
box-pin-side = Edge
box-pin-at = Distance from the corner (mm)
box-pin-at-help = The distance of the pin from the top-left corner of the box along the edge, in steps of the 4 mm connection grid. To match the poles of the starter symbols, place pins 8 mm apart for pages with the 2.65 mm grid and 12 mm apart for pages with the 4 mm grid.
box-pin-title = Pin { $p0 }
box-pin-line = of { $p0 }
box-pins-selected = { $p0 } pins selected
box-test-save-first = Save the part first. You can then place it from the device browser.
box-outline = Device box
box-pins = Pins
box-pin-carries = Potential
box-pin-gives = Output voltage
box-pin-from-corner = Distance from the corner
box-the-box = The box
box-size = Size
box-size-value = { $p0 } × { $p1 } mm
box-on-page = On a page of 4 mm grid: { $p0 } × { $p1 } steps
box-card-too-wide = This box is wider than the drawing area of the pages in this project ({ $p0 } mm). The card is drawn as { $p1 } boxes of { $p2 }, each on a separate page. On a drawing area of { $p3 } mm it is drawn as arranged.
box-add-pin = Add a pin
box-add-pin-how = Adds a pin after the selected one, or on the bottom edge if none is selected. Drag the pin to move it along the edge or to another edge.
box-pins-empty = No pins yet. Use Add a pin to place the first one on the box.
box-canvas = Device box of { $p0 }
box-select-how = Click a pin to select it. Drag it along the edge or to another edge. Drag the edges of the box to resize it. The arrow keys move a pin one grid step, Delete removes it.
box-hint = Drag a pin along the edge or to another edge. Drag an edge of the box to resize it.
box-ready = Ready to save
terminal-spacing-one = 1 grid step · { $p0 } mm
terminal-spacing-steps = { $p0 } grid steps · { $p1 } mm
terminals-spacing-title = Terminal spacing
terminals-spacing-ok = Space
terminal-to-strip-title = Move to another strip
terminal-to-strip-ok = Move
tool-frame = Edit frame
hint-frame = Click a cell, a line or the numbers · Double-click a cell to type · Esc ends
hint-frame-typing = Type the text of the cell · Enter confirms · Esc cancels
frame-card = Page { $p0 } uses { $p1 }. Changes apply to all pages that use them.
frame-card-project = the project's frame and title block
frame-card-own = a separate frame and title block in the project
frame-split-side = Split side by side
frame-split-above = Split one above the other
frame-join = Join
frame-picture = Picture…
frame-done = Done
frame-align-left = Left
frame-align-centre = Centre
frame-align-right = Right
frame-row-text = Text
frame-row-shows = Shows
frame-row-size = Text size
frame-row-align = Alignment
frame-row-typed-in = Typed in
frame-typed-in = Title block fields…, Project or Page properties
frame-row-size-mm = Width × height
frame-size-mm = { $p0 } × { $p1 } mm
frame-cell-empty = Empty cell
frame-cell-where = { $p0 ->
        [one] Title block cell · used on { $p0 } page
       *[other] Title block cell · used on { $p0 } pages
    }
frame-title = Frame
frame-pages = { $p0 ->
        [one] Used on { $p0 } page
       *[other] Used on { $p0 } pages
    }
frame-row-paper = Paper
frame-row-title-block = Title block
frame-block-shared = Shared with the other frames
frame-block-own = Its own
frame-row-rulers = Columns and rows
frame-axis-numbers = { $p0 } numbered from { $p1 }
frame-axis-letters = { $p0 } lettered from { $p1 }
shows-notice = Notice
shows-previous = Previous
shows-next = Next
shows-function = = Function
shows-location = + Location
shows-changed-in = Changed in revision
shows-page-count = Number of pages
shows-state = State
shows-name = Name
shows-group-project = Project
shows-group-page = Page
shows-group-revision = Revision
shows-group-people = People
shows-group-own = Fields of your own
shows-group-other = Other
shows-company-logo = Company logo
shows-picture = A picture…
shows-text-only = Text only
toast-frame-forked = The frame and title block now belong to this project. The built-in ones are not changed.
toast-frame-join-dropped = The text { $p0 } was removed when the cells were joined.
frame-section-cell = Cell
frame-section-columns = Columns, along the top
frame-section-rows = Rows, along the left
frame-section-both = Both
frame-section-frame = Frame
frame-how-many = How many
frame-counted-with = Counted with
frame-numbers = Numbers
frame-letters = Letters
frame-first = First
frame-skip-io = Skip I and O
frame-drawn = Drawn
frame-yes = Yes
frame-no = No
frame-block-height = Title block height (mm)
frame-row-own-frame = This page
frame-own-frame-give = Give this page its own frame
frame-row-adopt = Company standards
frame-template = Company standard

# Route on a panel page: the card of a cabinet's plan (doc 12 §12.5).
cabinet-route-lead = { $p0 ->
        [one] Route: cabinet { $p2 }. 1 wire is routed through the ducts.{ $p1 ->
            [0] {""}
            [one] {" "}1 is made on site.
           *[other] {" "}{ $p1 } are made on site.
        } Nothing has changed yet.
       *[other] Route: cabinet { $p2 }. { $p0 } wires are routed through the ducts.{ $p1 ->
            [0] {""}
            [one] {" "}1 is made on site.
           *[other] {" "}{ $p1 } are made on site.
        } Nothing has changed yet.
    }
cabinet-route-lead-gone = { $p0 ->
        [one] Route: cabinet { $p1 }. 1 route of a wire that is no longer in this cabinet is removed. Nothing has changed yet.
       *[other] Route: cabinet { $p1 }. { $p0 } routes of wires that are no longer in this cabinet are removed. Nothing has changed yet.
    }
canvas-renumber-these-wires = Renumber these wires…
canvas-renumber-page-wires = Renumber this page's wires…
wires-renumber-title = Renumber wires
wires-renumber-scope = Renumber
wires-renumber-selection = The selected wires
wires-renumber-page = This page, { $p0 }
wires-renumber-project = The whole project
wires-renumber-typed = Also the numbers typed by hand
wires-renumber-released = { $p0 } was released with these numbers. The markers in a built cabinet have the same numbers. The rework list shows every wire that needs a new marker.
wires-renumber-per-potential = The pages show the code of each potential. The numbers changed here are shown again when Number by potential is turned off.
wires-renumber-lead = { $p0 } of { $p1 } { $p1 ->
        [one] wire number
       *[other] wire numbers
    } { $p0 ->
        [one] changes
       *[other] change
    }, { $p2 } { $p2 ->
        [one] stays
       *[other] stay
    } · with them { $p0 ->
        [one] 1 row
       *[other] { $p0 } rows
    } of the wire list · { $p3 ->
        [0] no wire marker in the cabinet changes
        [one] 1 wire marker in the cabinet changes
       *[other] { $p3 } wire markers in the cabinet change
    }
cabinet-route-ducts = Ducts
cabinet-route-lengths = Lengths
cabinet-route-typed = Typed by hand
cabinet-route-site-heading = Made on site
cabinet-route-without = Without a way
cabinet-route-duct-wires = { $p0 ->
        [one] 1 wire · fullest piece { $p1 }
       *[other] { $p0 } wires · fullest piece { $p1 }
    }
cabinet-route-duct-limit = limit { $p0 } %
way-chip = { $p0 } · { $p1 }
way-to-door = to { $p0 } in the door
cabinet-route-typed-row = keeps { $p0 } · Route calculates { $p1 }
cabinet-route-typed-no-way = keeps { $p0 } · Route finds no route
cabinet-route-to-door = { $p0 ->
        [one] 1 wire to the door
       *[other] { $p0 } wires to the door
    }
cabinet-route-chip = { $p0 } %
cabinet-route-chip-over = { $p0 } % · over { $p1 } %
cabinet-route-all = { $p0 ->
        [one] Route all wires again (1 more, with a valid route)
       *[other] Route all wires again ({ $p0 } more, with a valid route)
    }
cabinet-route-all-on = Route all wires again (all wires are already included)
tube-card-line-kind = Line kind
tube-card-tube = Tube
tube-card-first = This project has no default tube. Choose the tube size for this project.
tube-card-make-default = Make this the project's default
tube-card-held = In this project
tube-card-libraries = Libraries
tube-card-new = New tube part…
tube-default = Default · { $p0 }
tube-default-medium = Default · from the medium
tube-no-size = No size

# Drive a cylinder… (doc 11 §7.1 rules 14 to 17).
canvas-cell-fill-drive = Fill and drive a cylinder…
drive-position = Position
drive-valve = Valve
drive-of = of { $p0 }
drive-step = { $p0 } of { $p1 }
drive-actuator = Actuator
drive-heading-cylinders = Cylinders
drive-heading-grippers = Grippers
drive-heading-swivel = Swivel units
drive-extends = Extends with
drive-function = Function
drive-location = Location
drive-cycles = Cycles per minute
drive-load = Load
drive-load-unit = N
drive-speed = Speed
drive-speed-none = None
drive-speed-flow = Flow controls
drive-speed-throttles = Exhaust throttles
drive-flow-control = Flow control
drive-throttle = Throttle
drive-sensors = Sensors
drive-sensors-none = None
drive-sensors-retracted = Retracted
drive-sensors-extended = Extended
drive-sensors-both = Both
drive-sensor-part = Sensor part
drive-new-part = New part…
drive-next = Next position
drive-chip-choose = Choose the actuator
drive-next-none = Every position of { $p0 } drives an actuator or has a blanking plate.
drive-next-terminal = Next position steps through a valve terminal's positions.
# The Drive card's Details before Apply (doc 11 §7.1 rule 13): "Adds -203M1 (EW-GEN-CYL-1), … and 4 tubes (Default · 6/4 mm PU)".
drive-details-adds = Adds { $p0 }
drive-details-with = { $p0 } ({ $p1 })
drive-details-screwed = { $p0 ->
        [one] { $p1 } ({ $p2 }, screwed into the port of { $p3 })
       *[other] { $p1 } ({ $p2 }, screwed into the ports of { $p3 })
    }
drive-details-pushed = { $p0 ->
        [one] { $p1 } ({ $p2 }, pushed into the port of { $p3 })
       *[other] { $p1 } ({ $p2 }, pushed into the ports of { $p3 })
    }
drive-details-tubes = { $p0 ->
        [one] 1 tube ({ $p1 })
       *[other] { $p0 } tubes ({ $p1 })
    }
drive-details-stand = { $p0 ->
        [one] { $p1 } is placed in { $p2 }
       *[other] { $p1 } are placed in { $p2 }
    }
# Where the pieces stand, then what the valve loses.
drive-details-and-then = { $p0 }. { $p1 }
drive-details-used = { $p0 } is set as used
drive-details-used-text = { $p0 } is set as used and its function text { $p1 } is removed
drive-details-text = The function text { $p1 } of { $p0 } is removed
