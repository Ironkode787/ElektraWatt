<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Unreleased changes

The changes since the last release, 0.5.0, one line each, and nowhere else: a change that a user, a script or a
reader of the format can see writes its line here, in the commit that makes it. A line starts with its kind:
`api-add`, `api-break`, `behaviour-change`, `dependency`, `format-removed`, `format-variant` or `text-change`; a fix is
a `behaviour-change`. `cargo xtask api-guard` reads the `format-variant` and `format-removed` lines.

When a release branch is cut, `docs/release-notes/<X.Y.Z>.md` is written from these lines, with its summary
(`## In short`, at most 30 one-line bullets for a draughtsman: docs/release/README.md, section 3), and the lines go
from this file on both branches. From then on a fix to a candidate writes its line in `<X.Y.Z>.md`, and every other
change here.

- text-change: While a rubber band is drawn the hint line says what it takes: to the right only what lies wholly inside, to the left all it touches.
- behaviour-change: The pointer holds a regulator, an air supply, a silencer and every other symbol without a pin's line through its insertion point by its middle; it hung right of and under the pointer.
- behaviour-change: The symbol on the pointer shows the number of each of its pins.
- behaviour-change: A wire that taps a line is wired before the rest of that line, so the wire list follows the order in which the taps stand on it, not the order in which they were drawn; Junction sequence… still changes it, and a junction drawn before keeps its order.
- behaviour-change: Junction sequence… stands in a junction's right-click menu and opens from its Wiring and Sequence rows in Properties.
- behaviour-change: Terminal… asks for Tag of a new strip only for a new strip.
- behaviour-change: An interruption point placed level with a free pin close by joins it with a wire, as a symbol does; Alt places it free.
- behaviour-change: A PLC card whose channels just miss the width of the page is drawn with its channels closer together, so eight channels on an A4 page of 4 mm grid stay one box.
- behaviour-change: No line of a symbol's text prints over another: where the symbol sets its lines nearer together than the letters are high, as a sensor's on the 2.65 mm grid, they stand a line's height apart, away from the tag. They move together when a wire sends them to another place, and EW-CORE-075 no longer names them.
- behaviour-change: A page of an older project may look different where the lines of a symbol printed over each other: they open when the page is drawn. A text you set stays where it is, and the file is unchanged until an edit moves a text.
- text-change: EW-CORE-075 and EW-CORE-076 say that a wire's number and a cable's texts cannot be dragged, and what moves them.
- behaviour-change: Delete with the keyboard in Pages offers a page only when you chose its row there (Ctrl+click or the arrow keys); else it deletes what the drawing shows as selected. The card of a page's Delete closes when you choose something else.
- behaviour-change: A new order in Junction sequence… turns the junction's bevel with it.
- behaviour-change: A click with the Wire or Tube tool one grid step beside a pin always says so; at some places it was refused as a click in free space.
- behaviour-change: Say what comes in… of No supply (EW-POT-023) also works while a layout or a list is on show: it goes to the page of the terminals.
- behaviour-change: Placing a supply says how many wires took another size or colour, as a change of a potential does.
- behaviour-change: What comes in here starts 0 V alone with 24 V DC, not with 400 V AC and an empty row.
- behaviour-change: The type Signal can be given to a wire nobody named: its potential is defined under the name it prints (Q0.0). That name typed again is taken too. With several wires selected, Type says why it does not open.
- behaviour-change: The return of protected circuits, a 0 V or an N wire, takes the size of its largest feeder, and Properties names that feeder; behind a C16 breaker it stood at 0.75 mm² beside a feeder of 2.5 mm². Where several circuits share the return Properties says that their sum is not checked. A thinner size set by hand, or a thinner cable, on the return of one circuit is reported as on the feeder (EW-POT-022, EW-POT-024). The starter library has the white wire of 2.5 mm² for it, EW-GEN-WIRE-2.5-WH.
- behaviour-change: Drawing, deleting or cutting says which other wires took another size by it ("9 wires changed from 2.5 mm² to 0.75 mm²").
- behaviour-change: The outputs of the starter output card EW-GEN-DO-1 give 24 V DC and carry a signal, so the wires to lamps and valves take the colour of the colour profile; they were black. What an output of your own card gives is typed in Parts in the table of its pins; an output that does not say it has the row Gives in Properties and is named by Not judged (EW-CORE-086).
- behaviour-change: The Page column of the PLC overview and the I/O list is the place of a channel's target. A spare channel leaves it empty, unless its card is drawn over several pages; it gave its card's own place.
- behaviour-change: The tube list prints 13 columns, so that its texts are larger: Role at From, Role at To, Line and Source are ticked in List columns…, and its file has them all.
- behaviour-change: Export PDF names the file of a part of the pages by those pages ("SAMPLE-E V1.0 pages 101-103.pdf"); it proposed the name of the whole set.
- behaviour-change: The message after an export that replaced an earlier file begins with that; it stood at the end, where a long folder cut it off.
- behaviour-change: The rework list says the parts of a new device, terminal or cable, the page of a new device where no cabinet is drawn, and the typed length of a new cable; the rows Mount device and Add cable could be empty.
- behaviour-change: A printed list has one text size on all its pages, the largest at which its columns fit; a text that is too long at the smallest size wraps, the revision overview's Changed pages too. Each cell shrank on its own, and long Changed pages were cut.
- behaviour-change: In a project with more than one enclosure the headings of the assembly lists name the enclosure ("Rail 1 · -UC2 mounting plate, page 920", "-X1041 · on rail 1 · -UC2 mounting plate · from 30 to 93.8 mm"), and so do the page references, the rework list and the form of Drilling…; two cabinets both had a "Rail 1 · Mounting plate".
- behaviour-change: Package… says how many of its findings Check project does not show, and how many it shows as less serious, and marks which; the two gave different numbers without a word.
- text-change: A report block's and a section's form say First page and Last page, and New page says Page number, as the window says page elsewhere; they said First folio, Last folio and Folio.
- behaviour-change: On a door's page the cable glands that wait are no longer counted as waiting for the door: it says how many are to place and offers the bottom.
- behaviour-change: Route's card no longer draws the wires between two devices of one door on the plate's page, where their lines ended in nothing; their lengths stay on the card and in the lists. On the page of a door or a wall it draws what runs on that surface alone; it drew the plate's wires and duct fills over it.
- behaviour-change: A duct's fixing holes stand on its pieces as they are cut where it meets other ducts (the hole table and the drilling output had holes under the other duct); its Length says the length it is cut to, its fill hatch follows the cut piece, and holes moved or left out on it stay while it is cut to the same pieces and are reset, with a message, when it is cut to others. A hole moved by hand in an older project, on a duct that meets another, shifts with the others when the project is opened, because it counts from the hole's own place: look at it in the hole table before drilling.
- behaviour-change: The cut list, the consumables and the order list say at their head, as the wire list does, that a wire's length after "≈" can be wrong and that Route on the cabinet's panel page mends it; they printed the sign alone. The cut list says too that a tube's length after "≈" is the project's estimate, to be measured before the tube is cut.
- behaviour-change: A cable's Gland row in Properties is a list of the project's cable glands instead of a text field.
- behaviour-change: Create enclosure's list of parts ends in New enclosure…, which makes one in Parts and returns with it chosen.
- behaviour-change: Make my own from a part looked up in Parts has Save as its main button and Save and use for beside it; opened from Edit part… or a finding it stays the other way round.
- behaviour-change: A length typed in Properties for several selected wires is set on each of them; it was set on the first only while the message counted all.
- behaviour-change: The cut list holds each piece a duct is cut into, and its cover too: a duct that another crosses, or a bent one, was one piece of their summed length. The assembly list, the rework list and the duct's Length name the pieces ("cut to 160 and 170 mm"). In an older project with such a duct these lists change.
- behaviour-change: Lengths of wires that left a device over its front become longer: a wire goes through the ducts wherever they reach its pins straight out. In an older project such ways read stale, with "≈" before the length and EW-LAY-011, until Route lays them again; a typed length stays. A wire the ducts give no other way still runs over a front, and its Length says so.
- api-add: `bus.place_ports` takes `part_variant` in its target `from_part`: the variant of the part the new device has.
- api-add: `valve.set_positions` takes `part_variant` beside a valve's `part`: the variant the valve has; without it a valve made there or one that takes another part has the part's own numbers, and one that has the part keeps its variant.
- api-add: `valve.set_occupancy` takes `part_variant` beside a valve's `part`, as `valve.set_positions` does.
- behaviour-change: The variant chosen in the device browser is the one placed and ordered, whatever is placed: a terminal through the strip chooser, a card, a CPU or a valve terminal drawn as a box, a bus symbol, a new station, a valve on a terminal's position; the pointer names it ("new device CPU-OWN · 24 V"). The part's own numbers were ordered. With a variant chosen, a free function is filled only on a device of that variant, else a new device is made.
- behaviour-change: Insert device and the label at the pointer name a part's variant in the project's language ("Blauw"), as Properties and the lists do.
- behaviour-change: Place cable glands starts in the corner of each face nearest the mounting plate; it started in the corner the workshop measures from, on the top and with another corner than bottom left that is the door's edge.
- behaviour-change: Auto-fill rail places only devices whose part is known to mount on a rail (it took a part that does not say so); the others stand greyed in its list with the reason and where to set it (Mounts on, in Parts).
- behaviour-change: Give location… lists every device of the wiring pages without a location, one whose part is not mounted and one on the machine too. It ticks the cabinet's devices for the cabinet's location and the others for any other location: a device that hangs on a cable from the cabinet alone stands outside; else its part says so by how it mounts; else sensors, motors and the like stand outside. Auto-fill rail… leaves the same devices unticked.
- behaviour-change: Give location… and Location… on the Devices list's rows offer New location, last in their list: its code is typed under it, and the location is made in the same undo step. Location… opens in a project without a location too, where it was refused, and no longer starts at a location a supply comes from.
- api-add: `layout.locate_devices` and `devices.set_location` take `new_location`, the code of a location to make.
- text-change: A function or a location typed that the project does not have is refused with the place to make it, Project structure.
- behaviour-change: Where no cable leaves the cabinet, the page of its bottom, top or side says to give the devices outside it their location, with Give location… as its button while a device has none.
- behaviour-change: A page without a location of its own shows the location of the one cabinet whose devices it draws, also beside devices of other locations: the cabinet's tags print short and the title block names it. In an older project such pages print so when it is opened.
- behaviour-change: Create enclosure proposes the location of the enclosure the page shows, else the one the page prints in its title block (typed or derived), else the one most devices on the wiring pages have (it was the first of the project), else the only one with an enclosure, else the project's first, else a new one — never one a supply comes from (unless its enclosure is on the page). Only between several enclosures its Location stays empty, and the form names them.
- behaviour-change: An element imported from QElectroTech is one of the program's own functions (a coil, a contact, a lamp, a fuse, a breaker, a terminal), by what QElectroTech says of it: a part of its kind can be chosen for it; a project imported by an earlier version gets the same when it opens, its drawing unchanged.
- behaviour-change: The check of a letter against its function (EW-RDS-003) now also judges the coils, contacts and lamps of an imported project, so it can name devices it passed over before.
- behaviour-change: A part chosen for a device that was drawn or imported without one gives each of its functions a piece of the part, two contacts two different pairs of pins, and offers the part's other contacts to draw.
- behaviour-change: A contact placed onto a relay that has no free contact left takes free pins (23 and 24 where 13 and 14 are taken), as one that joins it with Join device… does, and the message says so; EW-CORE-045 names two contacts of one device that print the same pins.
- behaviour-change: What it is… in the Properties, the right-click menu and the part dialog of an element imported from QElectroTech says which function it is where the import could not tell, and which pin each of its points is: every element drawn with that symbol follows, and the parts of that kind can stand there. It stayed a box that took no such part.
- api-add: The command `symbol.set_function` says which starter function an imported element is.
- behaviour-change: + Add part… gives an imported device a part of one's own with its functions; it was refused with an English sentence about a definition the project did not hold.
- behaviour-change: A device placed from a part gets the letter of what the part is, which EW-RDS-003 asks of it: the coil of a valve placed first makes -Q1, not -M1 with a warning.
- behaviour-change: Wires that share the number of their potential (EW-POT-015), as QElectroTech numbers them, offer Number wires by potential, and Create project of an import proposes it for such a file; an error per number asked for a number of its own on each wire.
- behaviour-change: The words of an import are plain: a finding names the device by its tag, not by the ID it had in the file, a label is "kept as a tag of its own", one point "needs a fix", and EW-POT-009 is "Connection point without a wire". An imported project prints its pin numbers and markers as high as a new one (1.32 mm); they were 0.94 mm, too small to read.
- behaviour-change: An imported element without a label gets the letter of what it is (-1E1 for a lamp), where QElectroTech gives no prefix; it got -1A1, which the check would now call wrong.
- behaviour-change: A power supply part can stand at a supply without a part that is wired at + or -, though the part names those pins +1 and -1; it was refused with "It has no pin +".
- behaviour-change: The points of an element imported from QElectroTech that its file does not name take the names of what the element is: the wire lists and the cable overview print a and b at a terminal, A1 and A2 at a coil, 13 and 14 at a contact, X1 and X2 at a lamp, where they printed 1 and 2. A point whose pin would carry L, N, + or - stays 1 and 2, without a conductor of its own, and its wires keep their colour and size.
- behaviour-change: A project imported by an earlier version can show new warnings when it opens: a terminal whose field wire lies on its cabinet side (EW-TERM-007) and a connection point without a wire (EW-POT-009), which the checks could not tell of an imported element.
- behaviour-change: Which pin of a part a point of a device is goes by the pin's function, for what is drawn here and what is imported alike: 11 of a change-over contact is its common pin, also of a relay that prints 9, 1 and 5. The wire at 11 was listed at 1, and a coil whose points stand as A2, A1 was wired the wrong way round.
- behaviour-change: A pin name the program gave gives way to the part's: contacts drawn as 13/14 and 23/24 print 13/14 and 43/44 once a relay with those is chosen. The relay was refused while the contacts were wired. A name you typed stays, and What follows and the message say what the part prints there.
- behaviour-change: Where a relay is replaced, a contact it had no piece for takes a contact left of the new one.
- behaviour-change: The part of a device is judged by the device's own functions; a wired contact of an added block no longer refuses it.
- behaviour-change: What follows says of an imported element that it keeps its drawing, and which numbers the lists print for those in it; it said that the pages draw it anew. The new information Drawing prints other pins than the part (EW-IMP-124) says it as long as it is so.
- behaviour-change: An imported power supply that gets a part has the part's connection points, also those its drawing lacks: the checks name its L and N where nothing feeds them.
- behaviour-change: The Devices tree names a contact by the pins it prints, 23-24 for the second of a relay; it named each 13-14.
- format-variant: function cp_overrides by_program: the program gave the pin its name, as another function of the device prints the same, and not a person; optional, taken away when a person names the pin or resets it. An older project opens and prints unchanged, and its names count as a person's.
- behaviour-change: The import's finding for an element QElectroTech says too little of names the element's file, and points to What it is…; the import tutorial says what its supply and its earth are before it chooses their parts.
