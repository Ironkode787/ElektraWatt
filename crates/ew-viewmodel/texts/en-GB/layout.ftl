# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in en-GB: the cabinet layout: racks, arranging, enclosures and stations. One message per
# key; `{ $p0 }`, `{ $p1 }`, ... are the arguments, always strings. The source language and the fallback of every
# other.

layout-not-json = not JSON: { $p0 }
layout-not-object = a workspace file must be a JSON object
layout-schema = `$schema` is not ew.workspace/1
layout-name-missing = `name` is missing
layout-root-missing = `root` is missing
layout-no-page-view = the page view is missing
layout-too-deep = the layout is nested too deeply
layout-too-many = the layout has too many nodes
layout-pane-twice = the pane “{ $p0 }” appears twice
layout-node-object = a node must be a JSON object
layout-unknown-member = unknown member “{ $p0 }”
layout-pane-name = `pane` must be a name
layout-unknown-pane = unknown pane “{ $p0 }”
layout-tabs-list = `tabs` must be a list
layout-tabs-empty = `tabs` is empty
layout-split-dir = `split` must be horizontal or vertical
layout-children-list = `children` must be a list
layout-children-empty = `children` is empty
layout-child-object = a child must be a JSON object
layout-share = `share` must be a positive integer
layout-node-missing = `node` is missing
layout-node-kind = a node must have `pane`, `tabs` or `split`
rack-max-modules = The maximum is { $p0 } modules.
rack-slot = Slot
rack-module = Module
rack-part = Part
rack-free = free
rack-blank = blanking plate
rack-empty = empty
rack-position = Position { $p0 }
rack-order-code = { $p0 }: { $p1 }
rack-fact-positions = Positions
rack-fact-range = { $p0 } to { $p1 }
rack-fact-positions-fixed = { $p0 } positions
rack-fact-order-code = Order code { $p0 }
rack-fact-none = none
rack-fact-field = { $p0 } of { $p1 }
rack-fact-tip = Click to change it
rack-count-range = { $p0 } can have { $p1 } to { $p2 } positions. Type a whole number in that range.
rack-count-one-size = { $p0 } is available in one size only, with { $p1 } positions.
rack-multipin = Multipin, wired through the plug
rack-draw-plug = Draw the plug
rack-goto-plug = Go to the plug
rack-todo-plug = The plug of { $p0 } is not on an electrical page yet.
rack-drives = Drives
rack-state = State
rack-state-used = Used
rack-state-spare = Spare
rack-state-reserved = Reserved
rack-state-not-fitted = Not fitted
rack-blank-plate = Blanking plate
rack-pin-wired = { $p0 } pin { $p1 } ({ $p2 })
rack-pin = { $p0 } pin { $p1 }
rack-fill = Fill
rack-empty-range = Empty
rack-fill-down = Fill down
rack-paste = Paste
rack-choose-one = Choose one position
rack-choose-position = Put the cursor on a position first.
rack-range-no-valve = There is no valve in the range.
rack-state-no-valve = An empty position or a blanking plate has no state.
rack-fill-down-nothing = Position { $p0 } has no part to fill down.
rack-paste-on-position = Paste part numbers onto a valve position. Put the cursor on the first position to fill.
rack-paste-unknown = { $p0 } is not a part in the project or its libraries.
rack-paste-two = Two parts have the number { $p0 }. Choose one in the position's Part list.
rack-paste-not-valve = { $p0 } is not a valve for a valve terminal. Such a valve must have solenoids and no PLC data.
rack-paste-past-end = Line { $p0 } would go to position { $p1 }, but { $p2 } has only { $p3 }. Increase the number of positions in the header first.
rack-paste-nothing = The clipboard does not contain a part number.
rack-paste-lead = { $p0 ->
        [one] 1 position changes
       *[other] { $p0 } positions change
    }, { $p1 ->
        [one] 1 line is skipped
       *[other] { $p1 } lines are skipped
    }
rack-bad-slot = “{ $p0 }” is not a slot. Type a number, or a rack and a slot such as 1.3.
rack-slot-taken = Slot { $p0 } is already occupied by { $p1 }. Choose a free slot.
rack-slot-not-free = Slot { $p0 } is not a free slot of the station. Choose a free one.
module-safety-title = Safety data
channel-settings-title = Mode and safety
layout-on-rail = { $p0 } is mounted on { $p1 } and can only move along a { $p2 } rail. Drag it along { $p1 } or onto another rail.
layout-wrong-rail = { $p0 } mounts on a { $p2 } rail and does not fit { $p1 }. Drop it on a { $p2 } rail.
layout-off-rail = { $p0 } mounts on a { $p1 } rail. Drop it on a rail.
layout-wrong-turn = Use { $p0 } to turn a placement on the plate, and { $p1 } to flip one on a rail.
layout-blocked = Blocked by { $p0 }
layout-one-at-a-time = Only one device can be turned at a time, and { $p0 } items are selected. Select one.
layout-way-right = to the right
layout-way-left = to the left
layout-way-down = down
layout-way-up = up
layout-moved-things = Moved { $p0 } mm { $p1 }: { $p2 }.
layout-moved-over-edge = Now over the edge or in the edge margin: { $p0 }. The check reports this.
layout-drag-readout = dx { $p0 } · dy { $p1 } mm
layout-chip-face = { $p0 } · X { $p1 } · Y { $p2 }
layout-chip-rail = { $p0 } · { $p1 } at { $p2 }
layout-placed = { $p0 ->
        [0] { $p1 } placed { $p2 } · nothing left to place here
        [one] { $p1 } placed { $p2 } · 1 left to place
       *[other] { $p1 } placed { $p2 } · { $p0 } left to place
    }
layout-place-rail = on { $p0 } at { $p1 }
layout-place-face = on the { $p0 ->
        [door] door
        [plate] plate
        [top] top
        [bottom] bottom
       *[other] side
    } at X { $p1 }, Y { $p2 }
layout-card-place = Place { $p0 }
layout-card-from-rail = mm along { $p0 } from its { $p1 }
layout-card-from = mm from the { $p0 } corner
layout-measure-unread = Type a length in millimetres, such as 370
layout-nothing-waits-here = { $p0 ->
        [one] There is nothing to place on this face. 1 device goes on another face. The HUD of its page shows which
       *[other] There is nothing to place on this face. { $p0 } devices go on another face. The HUD of their page shows which
    }.
layout-nothing-waits = There is nothing to place on this { $p0 ->
        [door] door
        [plate] plate
        [left] side
        [right] side
        [top] top
        [bottom] bottom
       *[other] face
    }. Every device of { $p1 } that goes here is placed.
layout-rail-end = At the rail end
layout-no-room = No room there
layout-typed-moved = { $p0 }: { $p1 } is at { $p2 } mm.
layout-take-off-plate = Take off the plate
layout-take-off-door = Take off the door
layout-take-off-left = Take off the left side
layout-take-off-right = Take off the right side
layout-take-off-top = Take off the top
layout-take-off-bottom = Take off the bottom
layout-taken-off = { $p0 ->
        [one] { $p1 } is taken off and is now in Unplaced devices.
       *[other] { $p0 } devices are taken off and are now in Unplaced devices.
    }
layout-live-rail = { $p0 }, { $p1 } at { $p2 } mm, { $p3 }
layout-live-plate = { $p0 }, plate at { $p1 }, { $p2 } mm
layout-findings = { $p0 ->
        [one] 1 finding
       *[other] { $p0 } findings
    }
layout-findings-none = no findings
layout-mode-free = Free
layout-mode-push = Push
layout-mode-swap = Swap
layout-grid-5 = 5 mm
layout-grid-1 = 1 mm
layout-options-mode = Placing mode
layout-options-grid = Grid step
draw-start-x = Start X
draw-start-y = Start Y
draw-end-x = End X
draw-end-y = End Y
draw-length-field = Length
draw-direction = Direction
draw-dir-horizontal = Horizontal
draw-dir-vertical = Vertical
draw-hud-xy = X { $p0 } · Y { $p1 } mm
draw-hud-xy-snap = X { $p0 } · Y { $p1 } mm · { $p2 }
draw-snap-edge = Plate edge
draw-snap-carrier = Rail/duct
draw-hud-rail-drawing = L { $p0 } mm · End X { $p1 }, Y { $p2 } mm
draw-hud-duct-len = L { $p0 } mm · { $p1 } × { $p2 } mm · End X { $p3 }, Y { $p4 } mm
draw-hud-duct-total = L { $p0 } mm (Total { $p1 } mm) · { $p2 } × { $p3 } mm · End X { $p4 }, Y { $p5 } mm
draw-place-exact = Place
draw-finish-exact = Finish
draw-typed-hint = Type mm or click on plate
draw-measure-positive = Type a length above 0 mm
enclosure-new-title = Create enclosure
enclosure-new-ok = Create
enclosure-new-location = New location
auto-fill-title = Auto-fill rail
auto-fill-ok = Fill
auto-fill-order-schematic = Schematic
auto-fill-order-dt = DT
auto-fill-devices-all = Ticked: the devices of the cabinet whose part mounts on a rail. If a device cannot go on a rail, the reason is shown. A ticked device without a location gets the location of the cabinet.
auto-fill-devices-marked = { $p0 ->
        [one] Ticked: the device marked in Unplaced devices
       *[other] Ticked: the { $p0 } devices marked in Unplaced devices
    }.
auto-fill-cause-all-placed = Every device of { $p0 } is already placed.
auto-fill-cause-none = No device has the location { $p0 } yet. Set this location for the devices in Properties, under Structure.
auto-fill-cause-no-rail-part = There is no unplaced device with a part that is known to mount on a rail.
fill-row-not = { $p0 }: { $p1 }
layout-show-item-numbers = Show item numbers
enclosure-new-no-part = There is no enclosure part in the project or an installed library. Use New enclosure… in the list to create one.
# The Create enclosure dialog draws an enclosure the location has, and off a panel layout page it makes one.
enclosure-draw-here = Draw { $p0 } of { $p1 } on this page
enclosure-draw-new-page = Draw { $p0 } of { $p1 } on a new panel layout page
enclosure-create-new-page = Create and draw on a new panel layout page
enclosure-create-only = Create only
enclosure-change-part = Change its cabinet…
enclosure-part-card-title = { $p0 } becomes { $p1 }
enclosure-part-kept-from = Items on each surface keep their position relative to the datum: { $p0 }.
enclosure-part-kept-datum = Items on each surface keep their position relative to the datum corner of that surface.
enclosure-on-this-page = The enclosure is drawn on this page, with its mounting plate.
enclosure-not-layout = This page is not a panel layout page.
# $p0: the surface the page shows with its cabinet.
enclosure-page-taken = This page already shows { $p0 }.
enclosure-new-page = The enclosure is drawn on a new panel layout page, page { $p0 } in section { $p1 }. Use Create only to create the enclosure without drawing it.
enclosure-new-page-front = The enclosure is drawn on a new panel layout page, page { $p0 }. Use Create only to create the enclosure without drawing it.
enclosure-has-one = { $p1 } already has the enclosure { $p0 }, part { $p2 }. The button draws it unchanged.
enclosure-drawn-page = The new panel layout page is page { $p0 } in section { $p1 }.
enclosure-drawn-page-front = The new panel layout page is page { $p0 }.
enclosure-shown-here = { $p1 } already has the enclosure { $p0 }, which is shown on this page. Choose another location for a new enclosure, or change the cabinet of this one.
enclosure-layout-title = Cabinet layout
auto-fill-devices = { $p0 ->
        [one] 1 device
       *[other] { $p0 } devices
    }
rack-new-title = New station
rack-create = Create
rack-kind = Station type
rack-kind-cpu = PLC (CPU)
rack-kind-remote = Remote I/O
rack-kind-valve-terminal = Valve terminal
rack-kind-compact = Compact device
rack-choose-head = Choose the station's head part
rack-new-part = New part…
rack-plc = The PLC this station belongs to
rack-new-plc = New PLC
rack-gives = Channels
rack-function = Function
rack-addresses = Addresses
rack-new-module = new
rack-no-part-fits = No module part is allowed in this slot
rack-addresses-moved = The modules' addresses moved with their slots.
rack-next-overview = Make the overview page
rack-next-bus = Put it on a bus page…
rack-next-fluid = Draw on a fluid page…
# Each side of a station is drawn on a page of its kind, from its own line under To do.
rack-next-electrical = Draw on an electrical page…
rack-draw-here = Draw on page { $p0 }
rack-put-here = Put it on page { $p0 }
rack-draw-new-electrical = Draw on a new electrical page
rack-put-new-bus = Put it on a new bus page
rack-draw-new-fluid = Draw on a new fluid page
rack-todo-electrical-side = The electrical side of { $p0 }, with the supply and outputs as a box, is not on an electrical page yet.
# A station's tag, or a card's, changed in the station's view.
rack-rename-station = Tag { $p0 }: click to change it
rack-rename-module = Change the tag of { $p0 }
rack-draft-tag = Tag
rack-draft-tag-field = Tag of the new station
rack-draft-tag-page = follows from the page it is drawn on
rack-draft-tag-tip = Click to enter your own tag. It is frozen when the station is created. If empty, the tag follows from the page the station is drawn on.
rack-tag-chip = Tag { $p0 }
rack-rename-tip = Click to change the tag (F2)
rack-rename-field = Tag of { $p0 }
rack-rename-plc = PLC { $p0 }: click to change its name
rack-rename-plc-tip = Click to change the PLC's name
rack-rename-plc-field = Name of PLC { $p0 }
rack-rename-plc-taken = Another PLC in the project is already named { $p0 }. Type another name, or press Esc to keep this one.
rack-rename-plc-bad = { $p0 } is not a valid PLC name. Type letters, digits and - or _, without spaces.
rack-rename-taken = Another device already has the tag { $p0 }. Type another tag, or press Esc to keep this one.
rack-not-described = The part has no data about its modules. Add them as they are built.
choose-station-title = Which station does { $p0 } belong to?
choose-station-text = The module is drawn on a page without a station. Choose the station to add it to. If you cancel, it stays under Modules without a station.
choose-station-button = { $p0 }
rack-kind-cpu-tip = A PLC with a CPU that controls the bus
rack-kind-remote-tip = Remote I/O station (interface module on a bus)
rack-kind-valve-terminal-tip = Valve terminal with a bus node
rack-kind-compact-tip = Compact device with its own channels
rack-no-head-part = There is no part of this kind in the libraries. Use New part… to create one.
rack-use-device = Use { $p0 }, which is on the bus
rack-bus-page-title = Bus
rack-no-bus-interface = The part of { $p0 } has no bus interface and cannot be drawn on a bus page. Choose a part with a bus node.
rack-bus-drawn = Every bus interface of { $p0 } is already drawn on page { $p1 }
rack-next-draw-on = Draw on page { $p0 } { $p1 }
rack-draw-new-page = New page…
rack-draw-page-title = PLC
rack-card-page-title = PLC { $p0 }
rack-page-choice = { $p0 } { $p1 }
put-station-title = Put a station on this page
put-station-here = Put { $p0 } here
put-station-new = A new station
put-station-new-module = A new module

# A station's view: its rack as a tab beside the page tabs (doc 10 §6).
station-tab-title = { $p0 } · rack
station-tab-title-positions = { $p0 } · positions
station-discard-title = Close the new station?
station-discard-text = The station has not been created yet. If you close the tab, the head part and the modules you chose are lost.
station-discard-close = Close without making it
rack-move-to = To page { $p0 } { $p1 }
rack-move-to-new-page = To a new page
rack-valve-on-slot = A valve goes onto a valve position, not into a slot
rack-module-on-position = A module goes into a slot, not onto a valve position
rack-part-not-in-slot = Not allowed in slot { $p0 }. It goes into slot { $p1 }.
rack-part-no-module = { $p0 } is the head of a station, not a module. Only a module can go into a slot.
rack-no-free-position = Every valve position of { $p0 } is filled. Empty one first.
rack-full = Every slot of the station is occupied. Remove a module first.
rack-takes-no-modules = This station cannot have modules, because its part has no slots for them
rack-part-no-functions = This part cannot be drawn because it has no pins. In Parts, enter a Pin pattern or the supply pins under PLC, then save it.
rack-todo = To do
rack-todo-none = Nothing to do. The slots meet the station's rules and every module is drawn.
rack-todo-create = Use Create to create the station with these modules. Nothing is saved before that.
rack-todo-show = Show
rack-todo-no-part = { $p0 } has no part.
rack-todo-undrawn = Not on an electrical page yet: { $p0 }. A tag gets its number when it is drawn on a page.
rack-todo-card-rest = Some channels of { $p0 } are not on a page yet.
rack-card-no-room = There is no room for { $p0 } on page { $p1 }. Open Rack… and use the line under To do to draw it on another page.
rack-tag-unnumbered = { $p0 } gets its number when it is drawn on a page. Use its line under To do to draw it.
rack-todo-bus = The bus side of { $p0 }, with the bus ports, is not on a bus page yet.
rack-todo-fluid = The pneumatic side of { $p0 }, with the valves in their positions, is not on a fluid page yet.
rack-todo-valves = Valves of { $p0 } are not drawn in their positions, or the supply ports are missing.
rack-todo-overview = An overview page lists its positions and valves.
rack-group-cpu = CPUs
rack-group-interface = Interface modules
rack-group-valve-terminal = Valve terminals
rack-group-di = Digital inputs
rack-group-do = Digital outputs
rack-group-analogue = Analogue
rack-group-other = Other modules
rack-group-valve = Valves
rack-catalogue = Catalogue
rack-catalogue-filter = Filter the catalogue
rack-catalogue-hint = Double-click a part to put it into the selected slot, or drag it onto a slot.
rack-catalogue-heads = Double-click a part to use it as the head of the station.
rack-catalogue-empty = No part in the libraries fits here. Use New part… to create one.
rack-catalogue-no-hit = No part matches the filter.
rack-belongs-to = Belongs to PLC: { $p0 }
rack-drawn-on = Drawn on
rack-page = Page { $p0 }
# A valve terminal drawn over several pages (doc 11 §3.2): its parts line and the entries that change its parts.
rack-parts-line = Drawn in { $p0 } parts:
rack-parts-start = Start a part here
rack-parts-to-before = Move to the previous part
rack-parts-to-next = Move to the next part
rack-parts-to-page = Move part to page
rack-parts-new-page = A new page after { $p0 }
rack-parts-join = Join the drawing
rack-no-part = No part
rack-choose-part = Choose part…
rack-draw-own-pages = Draw each card on its own page
rack-draw-one-page = All on one page…
rack-draw-on-page = Draw on a page…
rack-head-row = Head
rack-word-cpu = CPU
rack-word-interface = IM
rack-word-valve-terminal = VT
rack-word-valve = Valve
rack-word-blank = Blank
rack-free-slot = Free slot { $p0 }
rack-free-position = Empty position { $p0 }
rack-place-slot = Slot { $p0 }, { $p1 }
rack-place-position = Position { $p0 }, { $p1 }
rack-place-head = Head, { $p0 }
rack-channels-of = Channels of { $p0 }
rack-channels-none = { $p0 } has no channels.
rack-channels-select = Select a module to see its channels.
rack-channels = Channels
rack-channel = Channel
rack-channel-address = Address
rack-channel-symbol = Symbol name
rack-channel-wired = Wired to
rack-channel-goto = Go to { $p0 }
rack-channel-function = Function text
rack-channel-symbol-of = Symbol name of { $p0 }
rack-channel-function-of = Function text of { $p0 }
rack-channel-edit-tip = Click to edit. Enter confirms, Tab moves to the next channel, Esc cancels.
rack-channel-function-tip = The function text of the device wired to this channel. Click to edit. Enter confirms, Tab moves to the next channel, Esc cancels.
rack-channel-bad = “{ $p0 }” is not valid here.
rack-put-blank = Blanking plate
rack-draw-on-new-page = Draw on a new page
arrange-lead = Arrange and route: { $p0 }. { $p1 }. { $p2 }. Nothing has changed yet.
arrange-symbols = { $p0 ->
        [one] 1 symbol moves
       *[other] { $p0 } symbols move
    }
arrange-across = { $p0 }, { $p1 } of them across the sheet
arrange-wires = { $p0 ->
        [one] 1 wire is routed
       *[other] { $p0 } wires are routed
    }
arrange-yours = { $p0 }, { $p1 } of them drawn by you
arrange-figures = { $p0 }, { $p1 }, { $p2 }, { $p3 }, { $p4 }
arrange-crossings = { $p0 ->
        [one] 1 crossing
       *[other] { $p0 } crossings
    }
arrange-bends = { $p0 ->
        [one] 1 bend
       *[other] { $p0 } bends
    }
arrange-straight = { $p0 ->
        [one] 1 wire straight
       *[other] { $p0 } wires straight
    }
arrange-through = { $p0 ->
        [one] 1 wire through a text
       *[other] { $p0 } wires through a text
    }
arrange-faults = { $p0 ->
        [one] 1 fault
       *[other] { $p0 } faults
    }
arrange-now = Now: { $p0 }
arrange-then = Then: { $p0 }
arrange-heading-parts = Symbols
arrange-heading-wires = Wires you drew yourself
arrange-heading-left = Left as it is
arrange-right = { $p0 ->
        [one] 1 step right
       *[other] { $p0 } steps right
    }
arrange-left = { $p0 ->
        [one] 1 step left
       *[other] { $p0 } steps left
    }
arrange-up = { $p0 ->
        [one] 1 step up
       *[other] { $p0 } steps up
    }
arrange-down = { $p0 ->
        [one] 1 step down
       *[other] { $p0 } steps down
    }
arrange-a-symbol = a symbol without a tag
arrange-unticked = stays where it is (you unticked it)
arrange-his = gets a new route
arrange-his-unticked = keeps its route (you unticked it)
arrange-kept = kept in place
arrange-place-up = above its pin
arrange-place-down = below its pin
arrange-place-left = left of its pin
arrange-place-right = right of its pin
arrange-in-way-room = there is no room { $p0 }, so the symbol is not moved
arrange-in-way-part = { $p1 } is in the position { $p0 }, so the symbol is not moved
arrange-in-way-edge = the position { $p0 } is outside the drawing area, so the symbol is not moved
arrange-in-way-text-of = in the position { $p0 }, a wire would run through a text of { $p1 }, so the symbol is not moved
arrange-in-way-text = in the position { $p0 }, a wire would run through a text, so the symbol is not moved
arrange-in-way-wire = in the position { $p0 }, a wire would run through a connection point or along another wire, so the symbol is not moved
arrange-in-way-texts = in the position { $p0 }, a text would overlap another text or a symbol, so the symbol is not moved
arrange-in-way-crossings = in the position { $p0 }, there would be more wire crossings than now, so the symbol is not moved
arrange-in-way-no-gain = the position { $p0 } would not improve the page, so the symbol is not moved
arrange-beyond = it is too far outside the sheet to be arranged, so the symbol and its wires are not moved
arrange-hint = Untick a row to keep that symbol or wire as it is. The page then shows the new result, exactly as Apply will draw it.
arrange-hold-b = Hold B to see the page as it is now.
arrange-moved = { $p0 ->
        [one] 1 symbol moved
       *[other] { $p0 } symbols moved
    }
arrange-routed = { $p0 ->
        [one] 1 wire routed
       *[other] { $p0 } wires routed
    }
arrange-blocked = Nothing to arrange: { $p0 }
arrange-blocked-more = { $p0 ->
        [one] And 1 more. Hover here, or see Notifications
       *[other] And { $p0 } more. Hover here, or see Notifications
    }.
arrange-blocked-symbol = { $p0 }: { $p1 }.
arrange-blocked-unrouted = { $p0 } has no route and is drawn as a dashed line.
arrange-held-order = The strip at { $p0 } is not changed. Its terminals are wired to the card in a different order than on the strip.
arrange-held-room = The strip at { $p0 } is not changed. There is too little room for the terminals between the channels of the card.
arrange-held-part = The strip at { $p0 } is not changed. { $p1 } is in the way.
arrange-held-sheet = The strip at { $p0 } is not changed. If opened, it would extend outside the drawing area.
arrange-held-worse = The strip at { $p0 } is not changed. If opened in its order, the wires would cross more than now. Check the terminals that are wired out of that order.
arrange-blocked-faults = { $p0 ->
        [one] 1 fault stays on the page and is listed by Check project
       *[other] { $p0 } faults stay on the page and are listed by Check project
    }.

# Surface… (doc 12 §3.8)
surface-chooser-title = Which surface?
feature-form-title = Add a hole
feature-form-title-of = Add a hole to { $p0 }
feature-form-add = Add
feature-form-kind = Kind
feature-form-size = Size
feature-form-purpose = For
feature-form-xy = Enter X and Y of the centre of the hole in millimetres, measured from the datum corner of the surface.
feature-form-size-missing = Enter the size of the hole: a diameter for a hole, M3 to M8 for a fixing, 16, 22 or 30 for a round cut-out, M12 to M63 for a gland, width × height for a rectangular cut-out.
reason-no-glands = This cabinet has no cable glands to place.
reason-glands-wrong-surface = Cable glands can only be placed on an enclosure wall, top or bottom surface.
reason-glands-no-cables = The project has no cables yet.
reason-glands-no-diameter = { $p0 ->
        [one] 1 cable leaving this cabinet has no outer diameter on its part.
       *[other] { $p0 } cables leaving this cabinet have no outer diameter on their part.
    }
reason-glands-none-seals = { $p0 ->
        [one] 1 cable leaving this cabinet has an outer diameter ({ $p1 } mm) that does not fit any gland in the workshop stock.
       *[other] { $p0 } cables leaving this cabinet have an outer diameter that does not fit any gland in the workshop stock.
    }
reason-glands-location-mismatch = No cable leaves this cabinet. Each cable has both ends in one location, or has an end that is not wired or is on a device without a location. Set the location of the devices outside the cabinet.
reason-glands-all-located = No cable leaves this cabinet. Each cable has both ends in one location, or has an end that is not wired. Set another location for the devices outside the cabinet, under Location in Properties.
reason-glands-pre-assembled = The cables that leave { $p0 } are pre-assembled and do not need a gland. If a cable does need one, choose it under Gland in the cable's Properties.
reason-glands-already-placed = All cable glands of this cabinet are already placed.
gland-note-new-gland = New cable gland…
surface-chooser-title-of = Which surface of { $p0 }?
surface-chooser-text = Each surface is drawn on its own page, seen from the side it is worked on.
surface-chooser-field = Surface
surface-chooser-size = Size
surface-chooser-page-head = Page
surface-chooser-new-page = Draw on a new page
surface-chooser-go = Go to page { $p0 }
surface-chooser-hinged = hinged { $p0 }
surface-chooser-page = page { $p0 }
surface-chooser-new = new page
surface-chooser-line = The surface is drawn at a suitable scale on a new page after the page of the mounting plate, with a legend page.
surface-chooser-shown = It is shown on page { $p0 }.
toast-surface-drawn = { $p0 } is drawn on page { $p1 }, with its legend page.
canvas-surface-entry = Surface: { $p0 }
reason-surface-no-plate-page = The cabinet's mounting plate is not on a page yet. Draw it first with Enclosure….
error-no-surface = The cabinet has no surface “{ $p0 }”.
layout-cutout = { $p0 } goes in a cut-out of a door or a wall. Place it on the door's page.
layout-open-door = Open the door
reason-layout-cutout = The part goes in a cut-out of a door or a wall.
hud-layout-door = Door
# A door's page where the closed-door check cannot judge whether the door closes (doc 12 §7).
hud-door-no-room = The closed door of { $p0 } is not checked. The cabinet was set without a depth between the plate and the door
# The same, where the cabinet's part gives no such depth either: both steps, in their order.
hud-door-no-room-part = The closed door of { $p0 } is not checked. The cabinet and its part have no depth between the plate and the door. Enter that depth for the part, then use Change its cabinet…
hud-door-unjudged = { $p0 ->
        [one] The closed door is not checked for 1 device without a depth: { $p1 }
       *[other] The closed door is not checked for { $p0 } devices without a depth, such as { $p1 }
    }
hud-layout-cutout = { $p0 ->
        [one] 1 device goes in a cut-out
       *[other] { $p0 } devices go in a cut-out
    }
hud-layout-bottom = Bottom
hud-layout-glands = { $p0 ->
        [one] 1 gland to place
       *[other] { $p0 } glands to place
    }
drilling-title = Export the drawings for drilling
drilling-export = Export
drilling-template = Template to print at full size (PDF)
drilling-dxf = DXF for a machine
drilling-paper = Paper
drilling-dir = Folder
drilling-surfaces = Surfaces with holes
drilling-surface = Surface
drilling-tick = Export
drilling-row = { $p0 } · page { $p1 } · { $p2 } · { $p3 } · { $p4 }
drilling-written-both = a template and a DXF
drilling-written-template = a template
drilling-written-dxf = a DXF
drilling-written-each = each of { $p0 }
drilling-holes = { $p0 ->
        [one] 1 hole
       *[other] { $p0 } holes
    }
drilling-sheets = { $p0 ->
        [one] 1 sheet
       *[other] { $p0 } sheets
    }
drilling-nothing = Choose the template, the DXF or both.
drilling-none-ticked = Tick at least one surface.
reason-no-holes = No surface of this project has holes yet.
choice-a4 = A4
choice-a3 = A3
canvas-keep-as-hole = Keep it as a hole
canvas-move-to-location = Move to location…
reason-unknown-surface = No surface with that name exists in this project.

# The title of a legend page, which the block stores in every shipped language (doc 12 §5.4): `{layout}` prints the
# layout page's folio, so a renumbered layout renames its legend.
layout-legend-title = Legend of layout { "{" }layout{ "}" }
