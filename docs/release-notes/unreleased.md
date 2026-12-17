<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Unreleased changes

The changes since the last release, 0.4.5, one line each, and nowhere else: a change that a user, a script or a
reader of the format can see writes its line here, in the commit that makes it. A line starts with its kind:
`api-add`, `api-break`, `behaviour-change`, `dependency`, `format-variant` or `text-change`; a fix is a
`behaviour-change`. `cargo xtask api-guard` reads the `format-variant` lines.

When a release branch is cut, `docs/release-notes/<X.Y.Z>.md` is written from these lines, with its summary
(`## In short`, at most 30 one-line bullets for a draughtsman: docs/release/README.md, section 3), and the lines go
from this file on both branches. From then on a fix to a candidate writes its line in `<X.Y.Z>.md`, and every other
change here.

- format-variant: part sections.fluid.cylinder: a cylinder part's piston and rod diameter, stroke and acting (`single`, `double`), each optional; an older project opens unchanged.
- behaviour-change: Parts shows a Cylinder group (piston diameter, piston rod diameter, stroke, mode of operation) for a pneumatic part drawn as a cylinder, a rotary drive or a gripper, and offers it on any other pneumatic part.
- behaviour-change: The starter cylinders, valves, valve terminals and air-preparation parts carry their sizes, port threads, push-in sizes and nominal flows; a valve terminal's tubes are checked against its 6 mm push-in ports.
- behaviour-change: New starter parts: the tube PU 4 × 2.5 mm and push-in fittings M5 for 4 mm, G1/8 for 4 and 8 mm, G1/4 for 6 and 10 mm and an elbow G1/8 for 6 mm.
- format-variant: project LineTagScheme none (tubes without tags, chosen in Fluid settings…)
- format-variant: part MarkTarget tube (a marker made for tubes)
- format-variant: project settings.fluid: the cut allowance per end (`cut_allowance`) and the estimated tube lengths between two locations (`estimates`: `a`, `b`, `length`), each optional; an older project opens unchanged.
- format-variant: part sections.fluid: a tube part's `order_increment` and a fitting part's `form` (`straight`, `elbow`), each optional; an older part reads as before.
- behaviour-change: The Tube tool's card picks the tube a new tube takes: Default, the project's tube parts, then the libraries' by size, and New tube part…; in a project without a default tube its list opens by itself, and a pick can make that tube the project's default.
- behaviour-change: A new project numbers its tubes per page (201.1, 201.2 …); Fluid settings… chooses Per page or None and numbers the tubes drawn already in the same step.
- behaviour-change: Fluid settings… sets the default tube by its part, a cut allowance per end and estimated tube lengths between two locations; the Tube table and a tube's Properties show an estimate with the word "estimate", and EW-FL-016 reports a tube without a length, an estimate an info while drawing and an error at a release. The sample numbers its tubes per page and has a cut allowance and an estimate.
- behaviour-change: The cut list cuts each tube longer by the allowance at both ends and adds an order length per tube part, rounded up to the part's Order increment.
- behaviour-change: Tube labels take the first marker of the workshop stock made for tubes; the starter tube marker EW-GEN-MRK-5 joins a new project's stock and Project ▸ Add the generic stock.
- behaviour-change: Propose fittings… (Tube table, Fluid tab) puts a fitting on every open tube end from its port's thread and its tube's size, each group's fitting changeable, in one undo step; the ends it cannot fit stand under Not proposed, each reason with where it is mended; the Tube table shows Fitting A and Fitting B, and EW-FL-006 compares a fitting with its port and its tube. The starter bulkhead fitting's ports take a 6 mm tube, the starter valve terminals thread their supply and exhausts G1/4, and the silencer says its thread G1/8.
- api-add: `tool.fluid_line` takes `tube` and `make_default`; `fluid.propose_fittings {group?, part?, apply?}`; `fluid.settings` takes `tube`, `cut_allowance` and `estimates`; the commands `project.settings.set` and `connect` take `copies`; `fields.set` writes a tube's `fitting_a` and `fitting_b`.
- api-break: `fluid.settings` no longer takes `od`, `id` and `material` (the default tube is a tube part: `tube`), and `fluid.tube_kind` is gone (the Tube tool's card chooses the line kind: `tool.fluid_line {line_kind}`).
- `api-add`: a device link has the kind `senses` (a cylinder sensor mounted on an actuator) and the optional member `at`, its position: `retracted`, `extended` or `{"intermediate": n}` (doc 11 §3.4); a project without them reads as before.
- format-variant: device_link DeviceLinkKind senses
- `behaviour-change`: the starter content has the cylinder sensor EW-GEN-CYS-1 (magnetic, PNP, three-wire, M8 plug), its mark `ew.iso.cylinder-sensor` on the function definition `ew.fn.cylinder-sensor`, and the three-wire proximity sensor's symbol prints its cross-reference under its address (0.1.2).
- `api-add`: the commands `sensor.add` (sensors made from a part and mounted on actuators at their positions, their marks drawn beside them) and `sensor.connect` (a sensor plugged into a free input, unplugged, or its electrical drawing removed first); `device.link` of kind `senses` takes `at` and checks the sensor and the actuator.
- `api-add`: the report kind `actuator_list` (one row per actuator: its valves and outputs, its sensors with their inputs, its tubes), and the check EW-FL-017 "Sensor without an input" with the quick fix that plugs the sensor into the first free input.
- format-variant: report_block ReportKind actuator_list
- `behaviour-change`: Add sensors… on a cylinder's menu and the Fluid tab mounts sensors with their marks; a cylinder's Properties show Driven by and its Sensors, a sensor's Mounted on and Input; a sensor's menu draws it on an electrical page (several one after another), plugs it into an input, changes the way or unplugs it; the Actuator table in the Fluid workspace lists the actuators with their sensors, its Sensor part typed, its rows plugged into a station's inputs in one step.
- `behaviour-change`: a cylinder behind a throttle or a check valve is linked to the valve that drives it whichever of its two lines is drawn last (FT-1760); a mounted sensor without a function text of its own prints its actuator's and its position ("Clamp 1 retracted") in its drawings, the card cells and the I/O list.
- format-variant: part sections.fluid.position_range: the range `{min, max}` of counts a valve terminal part is made in, optional (absent for one size); an older project opens unchanged.
- format-variant: device aspects.valve_terminal.positions: a valve terminal's own count of positions within its part's range, optional (absent: the part's count); an older project opens unchanged.
- format-variant: representation box.slots.first_position: the position a part of a valve terminal drawn in parts on several fluid pages begins at, written on every part, the first too, and on no box of a terminal drawn whole (absent: the box holds every position); an older project opens unchanged.
- api-add: `valve_terminal.draw_parts` draws a valve terminal in parts on several fluid pages, `valve_terminal.set_count` takes `new_pages` for a count that flows onto new pages, the check EW-FL-021 "Valve terminal not drawn whole" with its fix Continue the drawing, and `messages.fix` takes a finding's fingerprint (`finding`).
- behaviour-change: A valve terminal too wide for its fluid page is drawn in parts over several pages: placing it proposes its first part and draws the rest on new pages in the same step; each part's cut edge is marked with the place of the next part's nearest cell, a link; its station view names its parts and where each position is drawn, and a position's menu starts a part there, moves a cut to the part before or the next, or moves a part to another page, each greyed in words where it would not fit; Join the drawing draws it in one box again.
- behaviour-change: A valve standing in its terminal's cell prints its tag centred under its cell, below the box (the tag printed over the galleries and the cell numbers).
- behaviour-change: Each part of a valve terminal drawn in parts prints the terminal's cross-references to its other drawings, as the whole terminal does, without its other parts; a drawn box's cross-reference stands on a line of its own beside its tag and part, never in a valve terminal's first cell.
- behaviour-change: The valve-terminal configuration list gains a Drawn at column: where each position is drawn, the cell that holds it on its part's page.
- api-add: `valve_terminal.set_count` changes a valve terminal's count of positions, `valve.set_positions` sets several of its positions in one step, and `box.black` takes the count of a terminal it places (`positions`).
- behaviour-change: A valve terminal part made in a range of positions is placed with the count asked for and changed later; its outputs, addresses, cells and plug pins follow the count, and replacing its part keeps the count where the new part's range holds it.
- text-change: "-201K1 has 4 valve positions; position 5 does not exist" reads "-201K1 has 4 positions: there is no position 5".
- behaviour-change: Parts takes a valve terminal's Positions beside its Fewest and Most positions, checks the three together on Save, and refuses in words a Positions outside its range, a range whose outputs do not divide over its positions, or whose top position needs a pin the plug lacks; a terminal's outputs follow its Positions.
- behaviour-change: A valve put on a terminal's position without a symbol for its cell (a script without its copies) says it is not drawn there and names Draw its valves in the valve terminal.
- behaviour-change: `valve.set_occupancy` refuses a part that is no valve for a valve terminal, as `valve.set_positions` does.
- behaviour-change: The Positions field of a valve terminal being placed, and of its station view's header, takes the count when a click leaves it; a count it refuses places or changes nothing and keeps the field, as typed and with the keys.
- behaviour-change: `ew apply` prints what each replayed line says beside its change (a valve put on a position undrawn) as `notice:` lines on stderr.
- text-change: The Dutch word for a valve terminal's positions in Parts is "Posities" (was "Standen").
- behaviour-change: EW-CORE-048 judges only an assembly one of whose order codes names a part: order codes typed for the configuration list alone no longer report every child as uncovered.
- behaviour-change: The valve-terminal configuration list gains an Order code column after Module part: a terminal's row prints its first order code, each further one a row of its own under it.
- behaviour-change: The starter valve terminal EW-GEN-VTM-2 is made in 4 to 24 positions, the two valve terminals with a bus node take two modules, and the starter part EW-GEN-VTI-1, an input module for a valve terminal with eight M8 inputs, was added.
- behaviour-change: A valve terminal's station view is its positions table: Drives and State columns, a position's part typed into its row, and a range of positions (Shift or a drag) filled, blanked, emptied or given a state, filled down (Ctrl+D) or pasted into from a list of part numbers (Ctrl+V), each one previewed undo step.
- behaviour-change: A valve terminal's station view types its count of positions and its first two order codes in its header; New station… asks the count of a head made in a range.
- behaviour-change: Placing a valve terminal part made in a range asks its count on the tool options card, and the pointer's note counts positions, not connection points.
- behaviour-change: On a valve terminal the entries that open the station view read Positions…, and its tab "· positions"; a multipin valve terminal opens the same view from its box.
- text-change: "is no valve for a terminal" reads "is no valve for a valve terminal".
- api-add: The window's actions `plc.rack_positions`, `plc.rack_cell`, `plc.rack_fact` and `fluid.positions` script a valve terminal's positions table, its header and the count asked on placing; `plc.rack_select` takes `to`, the far end of a range.
- behaviour-change: A valve terminal counts its modules beside its head, slot 0: its first module is slot 1 in its station view, the configuration list, the slot rules and a tag-based address; Properties shows a positional module's slot, derived.
- behaviour-change: In an existing project, the I/O list and the PLC card list print a valve terminal's head that is its own module in slot 0, where they printed 1; its modules count from 1.
- behaviour-change: A module without a main function (one added and not drawn yet) says once that its channels stay unbound, not once a channel.
- behaviour-change: A head chosen in New station… says what the station is: a valve terminal's head makes it a valve terminal.
- behaviour-change: A station view's rack wider than its pane shows its scroll bar; a prose value in Properties longer than its three lines (a valve terminal's Valve positions) is cut after a whole word, and Valve positions wraps between its positions.
- format-variant: device duty: an actuator's cycles per minute, load (N) and speed (mm/s) (`duty`: `cycles`, `load`, `speed`), each optional; an older project opens unchanged.
- format-variant: project settings.fluid: the leakage allowance (`leakage`, %, absent 10) and the load share warned above (`load_warning`, %, absent 70), each optional; an older project opens unchanged.
- format-variant: report_block ReportKind air_consumption
- `api-add`: `fields.set` writes an actuator's `duty.cycles`, `duty.load` and `duty.speed` (a number, its unit after it allowed, or `null`); `project.settings.set` of `fluid` takes `leakage` and `load_warning`; the report kind `air_consumption`; the checks EW-FL-018 "Load above the warning share", EW-FL-019 "Unit too small for its air" and EW-FL-020 "Valve flow below the speed's need".
- `behaviour-change`: a regulator's outlet carries the lower of its set pressure and its inlet's, so one set above its supply passes the supply's pressure (doc 11 §5.3).
- `behaviour-change`: the actuator list offers each actuator's duty, pressure, forces, load share, air per cycle and per minute, flow needed and valve flow in its List columns… (it prints the columns it printed before until they are ticked; its CSV carries them all); the medium overview prints each supply's consumption; the new list Air consumption gives per supply a header with its pressure, total and source, its cylinders' air, the leakage allowance and what each service unit passes, with its notes; Parts' Ready for names the feature Air and force.
- `behaviour-change`: the Actuator table types each actuator's Cycles/min and Load N and shows its advancing force, load share (in the warning colour above the project's share) and air per minute; Speed mm/s (typed), Pressure, Force retr., Air/cycle, Flow needed and Valve flow (an information icon below the speed's need) are under Columns, where Outputs, Intermediate, Sensor part and Page now start as well, so that the table shows whole at 1920 × 1080, each column as wide as its content; a cylinder its part does not size reads "— Edit part…", which opens Parts at the size it lacks.
- `behaviour-change`: an actuator's Properties have the open group Duty: its cycles, load and speed typed, then its pressure, forces, load share, air and flow, or the one reason there are none.
- `behaviour-change`: the Fluid workspace's dock has the tab Air consumption (Fluid ▸ Lists ▸ Air consumption, or the arrow of Actuators on the Fluid tab): per supply its cylinders, leakage and service units in the list's order, its notes under the grid; the Medium table shows each supply's consumption.
- `behaviour-change`: Fluid settings… sets the Leakage allowance (10 % while empty) and Warn above load share (70 %), each with its toast.
