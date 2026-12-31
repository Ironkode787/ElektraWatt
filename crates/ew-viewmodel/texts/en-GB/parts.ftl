# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in en-GB: parts, part cards, libraries and accessories. One message per key; `{ $p0 }`,
# `{ $p1 }`, ... are the arguments, always strings. The source language and the fallback of every other.

# F22: a part's data at a glance.
card-type = Type
card-order-number = Order number
card-size = Size
card-gives = Functions
card-from = From
card-interface-ports = { $p0 }, { $p1 } ports
card-cps = { $p0 ->
        [one] 1 connection point
       *[other] { $p0 } connection points
    }
card-project-only = This project only
card-library-version = { $p0 }, version { $p1 }
card-source-checked = { $p0 } · checked
card-source-unchecked = { $p0 } · not checked
card-no-size = No size given
card-size-beside-rail = Drawn to scale beside a 35 mm rail
# F23: the part editor's Size and mounting.
part-size-hint-dimensions = The size seen from the front when mounted. The part is drawn at this size on the layout.
part-size-hint-mount = How it is fixed: on a rail, screwed to the plate, in a door cut-out, or not mounted.
parts-sheet-words = On a data sheet also: { $p0 }
part-size-hint-mass = The weight, used for the total weight of the panel.
part-size-hint-clearance = The space kept free around the part on the layout, for heat or wiring. In front, it is the space kept free from the closed door.
part-size-mount-none = Not given
part-accessory-kind-none = Not given
accessory-at-terminal = terminal { $p1 } of { $p0 }
origin-eplan = EPLAN
origin-qet = QElectroTech
origin-kicad = KiCad
origin-none = None
origin-other = Another program
card-line = { $p0 } { $p1 } · { $p2 }
card-apply = Apply
card-cancel = Cancel
card-failed = failed: { $p0 }

# cards, badges, empty states and outcome badges (doc 16a §6.16, §6.17, §6.23).
card-strip-failed = { $p0 } failed: { $p1 }
card-as-of = as of rev { $p0 }
card-title-reorder = Move pages
card-title-reorder-sections = Move sections
card-title-fix = Quick fix { $p0 }
card-title-find = Replace
card-title-properties = Preview of { $p0 }
parts-map-title = Map columns
parts-map-source = Source
parts-map-saved = Saved map
parts-map-column = Column in the file
parts-map-sample = First value
parts-map-member = Goes to
parts-map-none = Not imported
parts-map-import = Import
parts-map-cancel = Cancel
parts-map-twice = “{ $p0 }” is chosen for two columns
parts-map-twice-text = { $p0 } is chosen for two columns
parts-map-missing = Map a column to { $p0 }
parts-map-mixed = Map one description, or one per language, not both
card-table-drop = Leave out
card-reorder = { $p0 } · { $p1 }
card-failed-rule = Rule { $p0 }

# The Libraries navigator's copy detail
library-copy-kind-key = { $p0 } · { $p1 }
library-copy-not-installed = no installed library
part-choose-only-fits = Only parts that fit here
part-choose-column-number = Part number
part-choose-column-maker = Manufacturer
part-choose-column-description = Description
part-choose-column-data = Data
part-choose-column-width = Width
part-choose-column-lives = Stored in
part-choose-in-use = in use now
part-choose-can-stand = { $p0 ->
        [one] 1 part fits here.
       *[other] { $p0 } parts fit here.
    }
part-choose-show-cannot = { $p0 ->
        [one] Show the 1 that does not fit, with the reason
       *[other] Show the { $p0 } that do not fit, with the reasons
    }
part-replace-stands-function = It fits here. It matches the function of { $p0 }, the wired pins and their wires.
part-replace-stands-category = It fits here. It is the same kind of part as { $p0 } and matches the wired pins and their wires.
part-replace-stands-any = { $p0 } does not have a function yet. Any part fits here.
part-replace-stands-port = It fits { $p0 }.
part-replace-stands-port-no-size = The size of { $p0 } is not known, so the fit cannot be checked.
part-replace-stands-strip = It replaces the part that is now in the strip. The length of the strip is adjusted to the new width.
part-replace-cannot = It does not fit here. { $p0 }.
part-replace-has = { $p0 } already has { $p1 }
part-replace-have = { $p0 } devices already have { $p1 }
part-replace-stands-some = It fits only some of them. Replace applies it to all of them. { $p0 }
part-add-instead = Add it to { $p0 } instead
part-add-keeps = { $p0 } keeps { $p1 }.
part-add-added = { $p0 } is added.
part-add-added-waiting-one = { $p0 } is added. Its { $p1 } still has to be placed.
part-add-added-waiting-many = { $p0 } is added. Its { $p1 } still have to be placed.
part-replace-now = Now
part-replace-then = Then
part-replace-layout = On the layout
part-replace-wires = Wires
part-replace-lists = Lists
part-replace-unplace = Take it off the rail instead and move it to the unplaced devices
part-replace-push = Move the others to make room
part-replace-wires-same = The wires do not change.
part-replace-lists-same = The parts list does not change.
part-replace-added = Added parts
part-replace-take-off = Take off
part-replace-lead-more = { $p0 ->
        [one] and 1 more change below
       *[other] and { $p0 } more changes below
    }
part-replace-none = Move to a row to preview the changes before you choose.
part-choose-view-all = All
part-choose-view-project = In this project
part-choose-view-favourites = Favourites
part-choose-view-recent = Recent
part-choose-inactive = Show deprecated and withdrawn
part-choose-empty = No part matches “{ $p0 }”
part-choose-nothing = No parts found. Change the search.

# What a part's change changes, in the Preview tab and in Save's question: the field diff, the devices and the parts
# list rows.
part-card-field = { $p0 }: { $p1 } → { $p2 }
# A member's word of one of several parts that change together: the part's number, then the member.
part-card-field-of = { $p0 } · { $p1 }
# A document in What changes: its title and kind, then what happens to it.
part-document-card = { $p0 } ({ $p1 })
part-document-added = added
part-document-removed = taken off
part-document-other-file = another file
part-document-other-title = another title “{ $p0 }”
part-document-other-kind = another kind ({ $p0 })
part-document-other-address = another address
# The lead of Save's question for his own parts that this project holds: nothing is saved before Save and change.
part-save-lead = { $p0 ->
    [one] Nothing is saved yet. Save and change saves { $p1 } in My parts. Cancel saves nothing.
   *[other] Nothing is saved yet. Cancel saves nothing. Save and change saves these { $p0 } parts in My parts: { $p1 }.
    }
# The same where Save asks only to say that a cabinet keeps its sizes: its yes is Save.
part-save-lead-keeps = { $p0 ->
    [one] Nothing is saved yet. Save saves { $p1 } in My parts. Cancel saves nothing.
   *[other] Nothing is saved yet. Cancel saves nothing. Save saves these { $p0 } parts in My parts: { $p1 }.
    }
part-save-held = { $p0 ->
    [one] This project's copy of { $p1 } changes with it.
   *[other] This project's copies of { $p1 } change with them.
    }
part-card-devices = Used by { $p0 }
part-card-removed = Parts list row removed: { $p0 }
part-card-added = Parts list row added: { $p0 }
part-card-changed = Parts list row changed: { $p0 }
part-card-kept = Also saved in My parts and used from there in this project: { $p0 }.
part-card-lost = A bus line ends at a socket the part no longer has: { $p0 }. The end of the line stays there. Draw it to another socket.
part-card-box = Redrawn: { $p0 } on page { $p1 }, with the current pins of the part
part-card-box-moved = Redrawn: { $p0 } on page { $p1 }, moved back inside the drawing area
part-card-undrawn = { $p0 ->
    [one] { $p1 }: the new pin of the part is not on a page yet. Use Draw the rest on separate pages to draw it
   *[other] { $p1 }: the { $p0 } new pins of the part are not on a page yet. Use Draw the rest on separate pages to draw them
    }.
part-card-symbol = Redrawn: { $p0 } on page { $p1 }, with the sockets of the bus symbol updated to the current ports of the part
part-card-symbol-added = Redrawn: { $p0 } on page { $p1 }, with { $p2 } added to the bus symbol
part-card-own-symbol-lacks = Your bus symbol of { $p0 } does not include { $p1 }. Draw it there, or use the program's symbol again.
part-card-own-symbol-extra = Your bus symbol of { $p0 } still includes { $p1 }, which the network ports no longer have
part-card-symbol-removed = Redrawn: { $p0 } on page { $p1 }, with { $p2 } removed from the bus symbol
part-change-interface = Interface { $p0 }
part-change-ports = { $p0 ->
        [one] 1 port
       *[other] { $p0 } ports
    }
part-change-other = Other part data
part-change-other-changed = changed
part-field-functions = Functions
part-field-cps = Connection points
part-field-source = Source
part-choose-search = Search parts
part-choose-list = Parts
part-choose-favourite = Favourite
part-choose-target-bridge = the bridge { $p0 }
part-choose-target-port = port { $p0 } of { $p1 }
part-choose-target-accessory = the { $p0 } of { $p1 }
part-choose-target-devices = { $p0 } devices
part-choose-target-strips = { $p0 } strips
part-none = none
part-form-message = { $p0 }: { $p1 }
# What the sheet says at a table or a form, short, on its one line (doc 07 §5.4): who needs what is empty.
part-needed-for = Needed for: { $p0 }
part-uses-default = Uses a default: { $p0 }
part-says-line = { $p0 } · { $p1 }
part-placeholder-description = Description
part-placeholder-note = The parts list shows it as TBD with this text. When you later choose the real part for one of its devices, all devices with this placeholder get that part.
part-placeholder-use = Use as placeholder
part-placeholder-empty = Type what the part is first
part-hint-ports = One row per interface on the data sheet. Controller or master: leads the bus, such as a CPU. Device or slave: a node with an address, such as a head station, a drive or a managed switch. Passive: has no address and passes the net through, such as a bus plug or an unmanaged switch. Ports: the number of sockets of one interface, such as 2 or 8. The interface has one address for all of them.
part-title-fluid-ports = Ports
part-hint-fluid-ports = The pneumatic connections, port by port, as on the data sheet
part-help-connection = Internal thread is also called female, external thread male. Push-in is also called push-to-connect.
part-bus-interface = Interface
part-bus-port_label = Port label
part-bus-bus = Bus
part-bus-role = Role
part-bus-ports = Ports
part-bus-termination = Termination switch
part-bus-termination-none = None
part-bus-add = Add interface
part-bus-remove = Remove interface { $p0 }
part-bus-none = No bus interface yet. Add one for a device on a bus.
part-drawn-with = Drawn with
part-terminal-kind = Kind
part-terminal-kind-node = Bus node
part-terminal-kind-multipin = Multipin
part-terminal-solenoids = Solenoids per position
part-solenoids-none = None
parts-stock-chip = Workshop stock
parts-stock-chip-hint = Shows the workshop stock of this project in order of preference. You can change it here: Add… under a kind adds a part, the arrows of a row move it and the cross removes it.
parts-stock-count = { $p0 } in the stock of this project
# A heading of the Workshop stock view: the kind's plural, then the rule by which a part of it is taken.
parts-stock-group = { $p0 } · { $p1 }
parts-stock-rule-wire = the first of its size and colour
parts-stock-rule-ferrule = the first that fits
parts-stock-rule-marker = the first made for it
parts-stock-rule-gland = the first that seals
parts-stock-in = In this project's workshop stock. It is number { $p0 } of { $p1 } of its kind.
parts-stock-out = { $p0 ->
    [0] Not in this project's workshop stock. Use Add to the stock to add it as the only part of its kind.
    [one] Not in this project's workshop stock. Use Add to the stock to add it as the first of its kind, before the { $p0 } already there.
   *[other] Not in this project's workshop stock. Use Add to the stock to add it as the first of its kind, before the { $p0 } already there.
    }
parts-stock-add = Add to the stock
parts-stock-up = Up
parts-stock-down = Down
parts-stock-first = It is already the first of its kind.
parts-stock-last = It is already the last of its kind.
parts-stock-take-out = Take out
parts-stock-title = The workshop stock of this project
parts-stock-text = The wire, ferrule, marker and gland parts in stock, in order of preference. The first one that fits is used. Use Add… under a kind to add one of your parts or a starter part as the first of its kind. Move a row with its arrows or by dragging it, and remove it with its cross.
# Under each kind of the Workshop stock: the picker of the parts that kind may add.
parts-stock-add-one = Add…
parts-stock-add-name = Add a part to { $p0 }
parts-stock-add-none = Every part of this kind is already in the stock.
# The middle of the Workshop stock while no part is open.
parts-stock-none-open = Change the stock in the list on the left. Use Add… under a kind, and the arrows and the cross of a row. Click a row to open its part.
# What Add the generic stock adds: $p0 is the sizes of its wires ("0.75, 1.5 and 2.5").
parts-stock-generic = It adds the starter parts after your own: wires of { $p0 } mm², ferrules and lugs, markers and glands.
parts-stock-empty = The stock is empty. The lists contain no wires, ferrules, markers or glands. Add your own under a kind, or add the generic stock. { $p0 }
parts-stock-default = Use this stock for new projects
parts-stock-cut = Cut to is the length a piece is rounded up to. Set it in Project properties ▸ Workshop.
parts-stock-kept = { $p0 ->
    [one] This stock of { $p0 } part is saved for new projects.
   *[other] This stock of { $p0 } parts is saved for new projects, in this order.
    }
part-deleted = { $p0 } deleted. Undo restores it.
part-removed-project = Removed { $p0 } from this project. It is still available in its library. Undo restores it.
part-removed-own = Removed { $p0 } from your parts library. It is no longer available in new projects.
part-removed-own-kept = Removed { $p0 } from your parts library. It is no longer available in new projects. This project keeps its copy for { $p1 }.
part-hint-plc = The function of the part in the PLC. A station has a rack, such as a CPU, a head station or a valve terminal. A module sits in a slot of a station's rack. A station whose bus interfaces lead the bus is a CPU. A station that only answers on the bus is a head station.
part-plc-role = PLC role
part-plc-role-none = None
part-plc-kind = Channel kind
part-plc-kind-none = None
part-plc-count = Channels
part-plc-kind2 = Second channel kind
part-plc-count2 = Second channels
part-plc-data_type = Data type
part-plc-designation = Channel name
part-plc-pin_of = Pin pattern
part-plc-pin_of-hint = The pin of channel n. Examples: {"{"}n+1{"}"} for pins 1, 2, 3 …, and X2:{"{"}n+1{"}"} for X2:1, X2:2 …
part-plc-l_plus = Supply L+ pin
part-plc-m = Supply M pin
part-plc-slots = Allowed slots
part-plc-slots-hint = The slots the module can be placed in, as numbers and ranges, such as 1-8, 10. If empty, any slot is allowed. The number of modules in a station is set under Max. modules.
part-plc-supply-hint = For several supplies, enter the pins separated by commas or spaces, such as 1L+, 2L+. One M pin is enough for all L+ pins.
part-plc-supply-pins = Supply pins: { $p0 }
part-plc-max_modules = Max. modules
part-plc-pins = Channel { $p0 } → pin { $p1 } … channel { $p2 } → pin { $p3 }
part-plc-pins-none = Pins: enter the number of channels first
part-plc-io-in = Occupies { $p0 } input bits
part-plc-io-out = Occupies { $p0 } output bits
part-plc-io-none = Bits: enter the kind and number of channels first
card-paste-versions-title = The pasted items use other part versions
library-state-tip-current = The project's copy is the same version as in the library.
library-state-tip-update_available = The library has a newer version of this item. Update… shows the changes first. Apply makes them.
library-state-tip-deprecated = This item is no longer available in the library. If the library lists a successor, use that instead.
library-state-tip-source_missing = This item exists only in this project and not in any installed library, such as an imported frame or a part made in the project. This is not an error, but the item cannot be updated.
library-state-tip-local_fork = The project's copy was changed here and is separate from the library item. Updates do not replace it.
libraries-update-count = { $p0 ->
        [one] Update 1 library item…
       *[other] Update { $p0 } library items…
    }
libraries-update-tip = Shows the changes in the Preview first. Apply makes them.
part-pins-and-box-how = The positions of the pins on the device's box
part-pins = Pins
part-pin-add = Add pin
part-pin-name = Name of pin { $p0 }
part-pin-role = Potential of pin { $p0 }
part-pin-remove = Remove pin { $p0 }
part-pin-gives = Output voltage of pin { $p0 }
part-pins-gives-help = The voltage supplied by the pin, such as 24 V DC, or 0 V at the return. A pin with a voltage feeds its wires. Leave it empty for all other pins.
part-pins-say = Potentials and output voltages of the pins
part-save-another = Save and add another size
part-cable-csa-gap = { $p0 }, not on every core
part-cable-pe = With protective conductor (green-yellow)
part-cable-marking = Cores marked by
part-cable-marking-hd308 = Colours (HD 308)
part-cable-marking-numbers = Numbers
part-cable-marking-own = My own
part-cable-core = Core
part-cable-colour = Colour
part-cable-row = { $p0 } of core { $p1 }
part-cable-shield = Shielded
part-cable-diameter = Outer diameter (mm)
part-cable-reads = Reads as
part-bus-part-name = Name
part-cable-bus = Made for the bus
part-cable-bus-none = No bus
part-plug-outlet = Cable outlet
part-plug-straight = straight cable outlet
part-plug-angled = angled cable outlet
part-plug-outlet-straight = Straight
part-plug-outlet-angled = Angled (90°)
part-plug-socket = With programming socket
part-plug-resistor = With terminating resistor (switchable)
part-plug-description = { $p0 } plug
part-plug-with-socket = programming socket
part-plug-with-resistor = switchable terminating resistor
part-section-name = { $p0 } section
part-hint-accessories = The accessories that come with this part. Per piece: for each terminal or device of this part. Per strip: once for each strip whose terminals use this part, after the last of them. Per rail group: the end brackets for a row of strips on one rail, one before the row and one after each strip.
part-hint-holes = X and Y are the centre of a hole, from the bottom-left corner of the front.
part-hint-variants = The colours or versions of this part, chosen for a device in Properties. In lists, the name of the variant is printed after the description above. If the variant has its own description, that is printed instead. Leave it empty to use the description above. If the variant has its own numbers, those are printed.
part-hint-connections = The clamps of the pins and the wires they accept. A clamp without a range accepts any wire.
part-hint-cabinet = The front as drawn on the panel page, and the holes for the part in a door or a plate. X and Y are the centre of a hole, measured from the bottom-left corner of the front.
part-hint-gland = The gland's thread and the cable diameters it seals. A cable with an outer diameter in this range gets this gland if it is the first suitable gland in the workshop stock.
part-front-outline = Outline
part-front-outline-none = None: the shape is drawn
part-front-outline-lines = { $p0 ->
    [one] imported from a DXF drawing, 1 line
   *[other] imported from a DXF drawing, { $p0 } lines
    }
part-front-import = Import outline…
part-front-remove = Remove
part-front-preview = Preview of the front and its holes
part-table-add-accessories = Add accessory
part-table-add-variants = Add variant
part-table-add-mech-holes = Add hole
part-table-add-sections-enclosure-doors = Add door
part-table-add-configured-components = Add component part
part-table-add-sections-fluid-ports = Add port
part-table-remove = Remove row { $p0 }
part-table-empty = None yet

## Parts, the one place for parts (doc 07 §5)

parts-tab-part = Part
parts-tab-drawing = Drawing
parts-title = Parts
parts-new = New part
parts-like-this = Another like it
parts-own-from = Make my own from it
parts-like-this-hint = Creates a second part with all values of this one except the number. Devices keep their current part.
parts-own-hint = Creates your own copy of a part that you cannot change here. Enter the manufacturer and number. When you save, you can use it for the devices that have this part.
parts-keep = Keep in my parts
parts-replace = Replace
parts-remove = Remove
parts-save = Save
parts-save-keep = Keep in my parts and save
parts-save-use = Save and use for { $p0 }

# From Add part…: the device keeps its own part.
parts-save-add = Save and add to { $p0 }
parts-discard = Discard
parts-back = Back
parts-back-without-choosing = Back without choosing
parts-back-without-it = Back without it
parts-to-the-part = To the part
parts-done = Done
parts-save-place = Save and place on { $p0 }
parts-strip-symbol-page = A new symbol for page { $p0 }. When you save it, it is placed there.
parts-strip-symbol-like = A symbol like { $p0 }'s, for page { $p1 }. When you save it, it replaces the symbol of { $p0 }.
# A piece of a part in words: what it is, then its pins ("Coil, rectangular (pins A1, A2)").
parts-piece-words = { $p0 } (pins { $p1 })
parts-strip-symbol-piece = You are changing the symbol of the piece { $p0 } of { $p1 }. The original symbol does not change. Yours is saved with your parts and is used for this piece only.
parts-strip-bus-symbol = You are drawing your own bus symbol for { $p0 }. It is used for every device with this part on a bus page. Parts without their own symbol keep the program's.
parts-strip-box = Arranging the box of { $p0 }. Drag a pin along its edge or to another edge. Drag an edge to resize the box.
parts-symbol-lock-starter = A starter symbol. It cannot be changed here.
parts-symbol-lock-library = A symbol from { $p0 }. You cannot change that library, so the symbol cannot be changed here.
parts-symbol-lock-project = A symbol that exists only in this project and not in your libraries. It cannot be changed here.
reason-no-drawing-in-hand = No drawing is being edited.
reason-no-symbol-saved = You have not saved a symbol yet.
reason-no-symbol-selected = Select a symbol on the page first.
reason-piece-no-symbol = This piece has no symbol yet. Draw a new one.
reason-symbol-is-yours = The symbol is already yours.
parts-strip-choosing = You are choosing a part for { $p0 }.
parts-strip-form = A part for { $p0 }.
parts-strip-drive = A part for the { $p0 } list of the Drive card. When you save it, it is selected there.
parts-back-to-messages = Back to Messages
parts-strip-finding = Opened from a finding.
parts-strip-finding-page = Opened from a finding on page { $p0 }.
parts-new-title = New part
parts-what-is-it = What is it? The answer determines which fields are shown.
parts-start-from = Or start from
parts-like-card = A part like it…
parts-like-card-line = Pick a part in the list. Your part opens with all its values except the number.
parts-like-which = In the list, open the part to start from. The new part gets all its values except the number.
parts-none-open = Open a part from the list, or make a new one.
parts-symbols-none-open = Open a symbol from the list, or make a new one.
parts-search-hint = Number, manufacturer, description or purpose
parts-search-name = Search parts
parts-scope-all = All
parts-scope-project = In this project
parts-scope-mine = My parts
parts-scope-my-symbols = My symbols
parts-shelf-parts = Parts
parts-shelf-symbols = Symbols
parts-group-drawn-lately = Recently drawn
parts-group-symbols = Symbols
parts-symbols-count = { $p0 ->
    [one] { $p0 } symbol
   *[other] { $p0 } symbols
    }
parts-new-symbol = New symbol
parts-piece-change = Change it for this part…
parts-piece-draw-new = Draw a new symbol…
parts-arrange = Arrange…
parts-drawn-as-head = Drawn as
parts-piece-mine-not-saved = mine, not saved
parts-use-for-all = Use it for every part with this piece…
parts-use-for-all-none = None of your other parts has this piece.
parts-use-for-all-card = It is used for this piece of: { $p0 }.
parts-use-for-all-held = { $p0 ->
    [one] This project contains { $p0 } of them. Its copy is changed too, in one undo step.
   *[other] This project contains { $p0 } of them. Their copies are changed too, in one undo step.
    }
parts-apply = Apply
parts-cancel = Cancel
parts-drawn-with = Parts drawn with it
parts-drawn-with-none = None yet.
reason-no-piece-drawing = Draw a symbol for a piece first. Use Draw a new symbol… or Change it for this part… in the Symbol cell.
toast-symbol-used-for = The symbol is now used for this piece of { $p0 } other { $p0 ->
    [one] part
   *[other] parts
    }.
parts-strip-other-grid = This symbol is on { $p0 } and page { $p1 } is on { $p2 }. It is placed as a copy, drawn on the page's grid.
parts-piece-symbol-name = { $p0 } of { $p1 }
parts-bus-symbol-name = { $p0 } · bus symbol
parts-add-group = + { $p0 }
parts-new-part-with-it = New part drawn with it…
parts-filter-kind = Kind
parts-filter-kind-all = Every kind
parts-filter-lacking = Incomplete
parts-filter-lacking-field = Missing { $p0 }
parts-lack-line-item = { $p0 }: { $p1 }
parts-lack-line-more = and { $p0 } more
parts-lack-line-missing = Part not in any library: { $p0 }
parts-count = { $p0 ->
    [one] { $p0 } part
   *[other] { $p0 } parts
    }
parts-used-by = { $p0 ->
    [one] { $p0 } more uses it
   *[other] { $p0 } more use it
    }
parts-uses-it = { $p0 } uses it
parts-changed = Changed, not saved
parts-saved = Saved
parts-lives-mine = Mine · in My parts
parts-lives-starter = Starter part
parts-lives-starter-symbol = Starter symbol
parts-lives-here = Only in this project
parts-lives-mine-too = { $p0 } · also in My parts
parts-names-missing = It refers to a part that is not in your libraries or in this project: { $p0 }. Open the project that has that part and keep it in My parts, or choose another.
parts-lives-new = New, not saved
parts-lock-starter = A starter part. It cannot be changed here.
parts-lock-library = A part from a library that you cannot change, so it cannot be changed here.
parts-ready-for = Ready for
parts-schematic-picture = How the part is drawn on a schematic page
parts-no-schematic = It has no symbol yet.
parts-not-drawn = Not drawn on a schematic page. It is chosen where it is used.
parts-on-a-bus-page = On a bus page
parts-bus-symbol-picture = How the part is drawn on a bus page
parts-bus-symbol-lacks = Bus symbol: { $p0 } is not drawn
parts-bus-symbol-extra = Bus symbol: { $p0 } is drawn, but the network ports no longer have it
parts-make-own-bus-symbol = Make my own from it…
parts-use-program-bus-symbol = Use the program's symbol again
parts-no-front = Enter a width and a height to see the front.
parts-saved-mine = { $p0 } is saved in My parts.
parts-saved-kept = Also saved in My parts: { $p0 }.
parts-box-too-wide = The box of { $p0 } is { $p1 } mm wide and does not fit on a schematic page. The widest drawing area in this project is { $p2 } mm. Use Arrange… to make the box narrower.
parts-box-too-wide-card = The box of { $p0 } is { $p1 } mm wide and does not fit on a schematic page. The widest drawing area in this project is { $p2 } mm. The card is drawn as { $p3 } boxes of { $p4 }, each on a separate page. Use Arrange… to make the box narrower.
parts-saved-project-refused = { $p0 } is now saved in My parts, but this project still uses its own copies: { $p1 }. Use Keep in my parts to update the project to the copies in My parts.
reason-no-parts-place = Parts is not open.
reason-no-part-open = No part is open in Parts.
reason-part-not-yours = The part is not yours. Use Make my own from it first.
parts-documents-add-files = Add files…
parts-documents-add-address = Add web address
parts-documents-open = Open
parts-documents-open-hint = Read it here
parts-documents-remove = Remove document { $p0 }
parts-documents-only-here = This part is only in this project. Keep it in My parts to add a file to it.
parts-document-size = { $p0 }, { $p1 } MB
parts-document-title-hint = Title
parts-document-address-hint = https://…
part-line-documents = Datasheets, manuals and drawings of this part
part-documents-count = { $p0 ->
        [one] 1 document
       *[other] { $p0 } documents
    }
part-documents-more = and { $p0 } more
reader-close = Close the document
reader-external = Open in another program
reader-whole-page = Whole page
reader-fit-width = Fit width
reader-zoom-in = Larger
reader-zoom-out = Smaller
reader-zoom-most = This page cannot be shown any larger.
reader-zoom-least = This page cannot be shown any smaller.
reader-page = Page
reader-page-of = of { $p0 }
reader-previous = Previous
reader-next = Next
reader-first-page = This is the first page.
reader-last-page = This is the last page.
reader-page-unreadable = This page cannot be shown. Open the document in another program.
reason-no-document = No document is open.
reason-document-missing = This document is not in the libraries on this computer.
error-document-copy = A copy of the document could not be written: { $p0 }
reason-part-no-bus-ports = The part has no network ports. Add them under Network ports first.
reason-part-not-changed = Nothing was changed since the part was opened or saved.
reason-part-own-already = The part is already yours. Use Another like it to create a second one.
reason-parts-unsaved = The part has unsaved changes. Save or Discard them first.
reason-part-remove-used = { $p0 ->
    [one] { $p0 } device in this project uses the part.
   *[other] { $p0 } devices in this project use the part.
    }

## The sheet of Parts (doc 16a §6.27): a group's one line beside its heading, and the room kept free round a part
part-line-schematic = How it is drawn on the pages: the pieces or the box, and the pins
part-line-cabinet = Size, mounting, front and holes
part-line-connections = What a wire needs at each pin, piece by piece. A value typed on a row applies to every pin of that row.
part-line-ports = One row per interface of the data sheet
part-line-plc = A station with a rack, or a module in a slot
part-line-technical = The values used in calculations
part-line-goes-with = The accessories that come with it, and the versions it is sold in
# Under Technical data of a part with clamps: where its cross-sections and kind of clamp are given.
part-note-technical-clamps = The cross-sections and the kind of a clamp (screw, spring, push-in) are entered per pin under Connection points.
parts-free = Keep free
parts-free-top = above
parts-free-bottom = below
parts-free-left = left
parts-free-right = right
parts-free-front = in front
parts-count-line = { $p0 } · { $p1 } mine · { $p2 } in use
# The count line of Parts opened with no project.
parts-count-line-alone = { $p0 } · { $p1 } mine
parts-group-recent = Recently opened
parts-chip-mine = mine
parts-chip-starter = starter
parts-chip-here = only this project
parts-filter-maker = Manufacturer
parts-filter-maker-all = Every manufacturer
parts-lock-read-only = This project is open read-only. Its parts are shown here but cannot be changed.

## A cable part's tick Pre-assembled and its Sales unit (doc 08 §7.3): the line under the tick
parts-cable-sold-by-piece = Sales unit is now Piece. A pre-assembled cable is bought whole, not cut from the reel.
parts-cable-tick-off = Pre-assembled is now off. A cable sold by the metre is cut from the reel.
parts-cable-tick-and-metre = Pre-assembled is on, but the cable is sold by the metre and counts as cable from the reel. Set Sales unit to Piece, or turn off Pre-assembled.

## On the schematic as tables (doc 07 §5.4): a part's pieces and a terminal's levels
parts-pieces-none = No pieces yet. Add what the part is drawn as, such as a coil, a contact or a lamp, each with its pins.
parts-piece-what = Function
parts-piece-pins = Pins · one cell each, in the symbol’s order
parts-piece-pin-of = Pin { $p0 } of piece { $p1 }
parts-pieces-note = The device’s tag is placed at the first piece.
parts-pieces-note-contact = A line connects the two pins of a contact.
parts-pieces-note-clamps = Each pin’s clamp is listed below, under Connection points.
parts-pieces-note-greyed = A greyed number is the usual number, not yet the number of this part. Type the number printed on the part.
parts-pieces-coil-gone = Coil { $p0 } and its pins { $p1 } are removed together with the valve function.
parts-pins-one-point = Pins with the same name are one connection point, such as the two + of a supply. If the device has several terminal blocks, put the block in front, such as X1:1 and X2:1.
parts-piece-symbol = Symbol
parts-piece-choose = Choose a function
parts-piece-what-of = Function of piece { $p0 }
parts-piece-what-type = Type to narrow the list
parts-piece-symbol-of = Symbol of piece { $p0 }
parts-piece-starter = { $p0 } · starter
parts-piece-add = Add a piece
parts-piece-electrical-choose = Electrical piece: choose…
parts-piece-wires-wait = its wires { $p0 } still need this piece
parts-piece-pins-of-none = Not in a piece: { $p0 }. Assign to a piece…
parts-piece-pins-remove = Remove { $p0 }
parts-levels = Levels
parts-levels-n = { $p0 } levels
parts-level = Level
parts-level-side-1 = Side 1
parts-level-side-2 = Side 2
parts-level-deck-upper = upper deck
parts-level-deck-lower = lower deck
parts-level-deck-bottom = bottom deck
parts-levels-note = On the strip, the levels of the blocks are numbered consecutively: 1, 2, 3, then 4, 5, 6. A wire end is printed with the level and the clamp: -X1:2/a.
parts-filter-maker-name = Filter by manufacturer
parts-strip-in-passing = A new part for the { $p1 } of { $p0 }.
parts-piece-none = There is no piece called “{ $p0 }”. Pieces are named after the way they are drawn. A main pole of a contactor or a switch, for example, is a normally open contact. Its pins (1/L1, 2/T1) distinguish it from an auxiliary contact (13, 14).
parts-piece-found-by = { $p0 } · also called “{ $p1 }”
parts-menu-where-used = Show where it is used
parts-menu-replace = Replace in this project…
parts-menu-show-where-used = Show where it is used
part-replace-drawing-anew = { $p0 } is redrawn on the pages with “{ $p2 }” instead of “{ $p1 }”. Its wires stay on the pins with the same name.
part-replace-drawing-stays = { $p0 } is still drawn with “{ $p1 }” on the pages and keeps its function. The new part is drawn with “{ $p2 }”. To use that symbol, place the part again with Device from part… and delete the old symbol.
part-replace-drawing-kept = { $p0 } keeps its original drawing.
part-replace-drawing-numbers = { $p0 } keeps its original drawing. In the lists, { $p1 } is printed for its { $p2 }.
parts-menu-unused = No device in this project uses it.
parts-strip-in-passing-plain = A new part for { $p0 }.
parts-new-plate = New plate…
# Beside a field that names another part: the parts it can name, to choose from.
parts-choose = Choose…
parts-choose-plate = Choose a plate…
parts-choose-name = Choose a part for { $p0 }
parts-new-accessory = New part…
parts-size-mm = { $p0 } mm
parts-size-mount-depth = { $p0 } · { $p1 } mm deep
parts-size-depth = { $p0 } mm deep
parts-connections-pins = Pins
parts-connections-open = Open the row of pins { $p0 }
parts-connections-close = Close the row of pins { $p0 }
parts-column-unit = { $p0 } ({ $p1 })
part-face-drawing = From the drawing
part-face-drawn = From the drawing: { $p0 }
parts-import = Import
parts-scope-import = This import
parts-set-strip = Imported parts are shown in the list. They are not saved until you save them to My parts.
parts-set-project = This project has copies of { $p0 } of these parts. { $p1 } of them would change.
parts-set-project-stays = The project's copy of { $p0 }: { $p1 }.
parts-set-update = Update them…
parts-set-group = From { $p0 }
parts-set-row = Row { $p0 }
parts-set-row-part = Row { $p0 }, { $p1 }
# Of several files a row is named by its file, and by its number there where it has no part number.
parts-set-file-part = { $p0 }, { $p1 }
parts-set-file-row = { $p0 }, row { $p1 }
parts-set-file-line = { $p0 }: { $p1 }
parts-set-rows = { $p0 ->
    [one] { $p0 } row
   *[other] { $p0 } rows
    }
parts-set-count-line = { $p0 } · { $p1 } incomplete
parts-set-files = { $p0 ->
    [one] { $p0 } file
   *[other] { $p0 } files
    }
parts-set-columns = Columns
parts-set-read = What was read
parts-set-columns-head = Column mapping
parts-set-columns-line = Change a row to update the list on the left
parts-set-saved-as-label = Saved as
parts-set-saved-as = The next table of this source is read the same way.
parts-set-sizes = Width, Height and Depth are read into the matching field of the row's kind: the outer size of a cabinet, the size of a plate, or the size of a device in the cabinet. If the table has the values the lists need, map a column to each: Width of a terminal or a device for the assembly list, Min. cross-section and Max. cross-section of a ferrule for the wire list, and Cross-section and Colour of a wire for the stock. A row without these values is still imported. What was read shows what is missing.
parts-set-all-read = Every row creates a part.
parts-set-new = { $p0 } new
parts-set-changed = { $p0 } changed
parts-set-same = { $p0 } the same
parts-set-refused = { $p0 } refused
parts-set-chip-new = new
parts-set-chip-changed = changed
parts-set-chip-same = the same
parts-set-chip-refused = refused
parts-set-save = Save { $p0 } to My parts
parts-set-as-it-will-be = as it will be · { $p0 }
parts-set-ready-for = { $p0 } · Ready for
parts-set-refused-line = { $p0 } cannot be imported: { $p1 }
parts-set-cannot-import = Cannot be imported: { $p0 }
parts-set-same-line = { $p0 }, is the same as the part you have. Nothing is saved for this row.
parts-set-changed-line = { $p0 }, changes: { $p1 }.
parts-set-like-unused = Based on is not used, because the part already exists
parts-set-notes-line = { $p0 }: { $p1 }.
parts-set-left-out = these cells of the file are not imported: { $p0 }
parts-set-starter = a starter part. Use Make my own from { $p0 }, then read the file again.
parts-set-library = a part of { $p1 }. Use Make my own from { $p0 }, then read the file again.
parts-set-here = only in this project. Keep it in My parts first, then read the file again.
parts-set-changes = What changes
parts-set-change = { $p0 } → { $p1 }
parts-set-repeats-line = { $p0 }, repeats { $p1 }.
parts-set-repeats-row = row { $p0 }
parts-set-repeats-file = the one in { $p0 }
# A row brought in without what a list or a check needs of it: the sheet's sentences, then the way.
parts-set-lacks-line = { $p0 }, is imported without data that a list or a check needs: { $p1 } Enter it in the file, or on the part's sheet after saving.
# What several rows or files say alike, said once: how many, then at most five of them by name.
parts-set-lacks-many = { $p0 } parts come in without data that a list or a check needs: { $p1 }. Each is marked Incomplete in the list, and Ready for says what it lacks.
parts-set-same-many = { $p0 } parts are the same as parts you have: { $p1 }. Nothing is saved for them.
parts-set-repeats-many = { $p0 } parts repeat a part read before: { $p1 }. Each is saved once.
parts-set-changed-many = { $p0 } parts change { $p1 }: { $p2 }.
parts-set-documents-many = { $p0 } parts bring { $p1 } documents.
parts-set-files-hold = Files read: { $p0 }. Parts in them: { $p1 }.
parts-set-files-of-hold = Files read: { $p0 } of { $p1 }. Not read: { $p2 }. Parts in them: { $p3 }.
parts-set-files-repeats = Repeats of a part read before: { $p0 }.
parts-set-holds-for = This holds for { $p0 } parts: { $p1 }.
parts-set-holds-for-files = This holds for { $p0 } files: { $p1 }.
parts-set-and-more = { $p0 } and { $p1 } more
parts-set-no-number = it has no part number. Enter one in the file and read it again, or leave the row out.
parts-set-no-maker = it has no manufacturer. Enter one in the file and read it again, or leave the row out.
parts-set-error-cell = the cell in column { $p0 } contains the error { $p1 }.
parts-set-maker-ambiguous = the manufacturer { $p0 } matches several manufacturers: { $p1 }.
parts-set-maker-letters = its manufacturer { $p0 } has no letters or digits.
parts-set-number-letters = its part number { $p0 } has no letters or digits.
parts-set-repeats-other = it has the same manufacturer and number as row { $p0 }, but other values.
parts-set-repeats-other-file = it has the same manufacturer and number as the one in { $p0 }, but other values.
parts-set-no-version = the part in My parts has version “{ $p0 }”, which cannot be increased. The change cannot be saved as a new version.
parts-set-field = in column { $p0 }: { $p1 }
parts-set-like = the Based on column contains { $p0 }, which is not a part in My parts, in this project or in a library.
# The number, the makers that have it, then one of them before the number as an example.
parts-set-like-several = the Based on column contains { $p0 }, a number that several manufacturers use: { $p1 }. Enter the manufacturer before the number: { $p2 }.
parts-export = Export
parts-exported = { $p0 ->
    [one] { $p0 } part written to { $p1 }.
   *[other] { $p0 } parts written to { $p1 }.
    }
parts-exported-saved = { $p0 ->
    [one] { $p0 } part written to { $p1 }. Unsaved changes are not included.
   *[other] { $p0 } parts written to { $p1 }. Unsaved changes are not included.
    }
parts-many-title = { $p0 ->
    [one] { $p0 } part
   *[other] { $p0 } parts
    }
parts-many-line = { $p0 } parts selected. A value you type applies to all of them. A field shows mixed if their values differ, and Save keeps those values.
parts-many-mixed = mixed
parts-many-refused = { $p0 } is not saved: { $p1 }
parts-many-saved = { $p0 ->
    [one] { $p0 } part saved to My parts.
   *[other] { $p0 } parts saved to My parts.
    }
parts-many-parts = The parts selected
parts-many-own = Make my own from { $p0 }
parts-many-cells = They have the same pins. A cell is empty if their values differ, and those values are kept.
# A cell of the Connections table the parts selected share: the pin's name, then the column's word.
parts-many-cell = Pin { $p0 } · { $p1 }
# Connection points' rows (doc 07 §5.4): the All row, and what a row belongs to.
parts-connections-all = { $p0 ->
    [one] The { $p0 } pin
   *[other] All { $p0 } pins
    }
parts-connections-level = Level { $p0 }
parts-connections-channels = Channels
parts-connections-supply = Supply
parts-connections-none = No pins yet. Name the pins in the Pins cells of the pieces above.
parts-connections-none-box = No pins yet. Add pins under On the schematic above.
parts-connections-ports-only = The pins of this part are ports, for tubes and not for wires. They are listed under Ports.
parts-connections-name-pins = Name the pins
parts-connections-taken = New pins { $p0 } were given the values that similar pins have in common. Check them against the data sheet.
# Save in one step (doc 07 §5.4): its toast, and its question where it changes what is drawn or connected.
parts-saved-mine-project = { $p0 ->
    [one] { $p1 } is saved in My parts. It is also updated in this project, where { $p2 } uses it.
   *[other] { $p1 } is saved in My parts. It is also updated in this project, where { $p2 } use it.
    }
parts-saved-mine-unused = { $p0 } is saved in My parts. It is also updated in this project, but no device uses it yet.
parts-saved-here = { $p0 ->
    [one] { $p1 } is saved in this project. { $p2 } uses it.
   *[other] { $p1 } is saved in this project. { $p2 } use it.
    }
parts-saved-here-unused = { $p0 } is saved in this project. No device uses it yet.
save-part-title = Save { $p0 } and change { $p1 }?
save-part-yes = Save and change { $p0 }
# Save's question where it asks only to say that a cabinet keeps the sizes it was set with: nothing of the devices
# changes, so it says Save alone.
save-part-title-keeps = Save { $p0 }?
save-part-yes-keeps = Save
save-part-devices = { $p0 ->
    [one] 1 device
   *[other] { $p0 } devices
    }
save-part-lead-here = Nothing is saved yet. Save and change corrects this project's copy of the part. Cancel changes nothing.
save-part-lead-here-keeps = Nothing is saved yet. Save corrects this project's copy of the part. Cancel changes nothing.
save-part-pages = On the pages
save-part-part = The part
save-part-lists = On the lists
save-part-connected = what is connected stays connected
save-part-pins = { $p0 ->
    [one] { $p1 } on page { $p2 }: { $p3 }
   *[other] { $p1 } on pages { $p2 }: { $p3 }
    }
save-part-renamed = pin { $p0 } becomes { $p1 }
save-part-pins-wires = { $p0 ->
    [one] the wire on them, { $p1 }, stays connected
   *[other] the { $p0 } wires on them, { $p1 }, stay connected
    }
save-part-pins-wires-some = { $p0 ->
    [one] the wire on them stays connected
   *[other] the { $p0 } wires on them stay connected, { $p1 } among them
    }
save-part-pins-wires-unnumbered = { $p0 ->
    [one] the wire on them stays connected
   *[other] the { $p0 } wires on them stay connected
    }
save-part-pins-xrefs = { $p0 ->
    [one] its cross-references on page { $p1 } are updated
   *[other] its cross-references on pages { $p1 } are updated
    }
save-part-other-projects = other projects with this part keep their copy until you open them and choose Update
save-part-lists-none = the parts list does not change
save-part-replaces = This project has other values than the sheet. Save replaces these: { $p0 }.
reason-parts-save-asks = Save changes what is drawn or connected in this project. { $p0 } Save with confirm to make the change.
reason-parts-save-replaces = Save replaces values that the sheet does not show. { $p0 } Save with confirm to replace them.
parts-save-part = Save part
reason-parts-save-read-only = Nothing is saved. This project contains the part but is open read-only. Open the project for editing, then save.
