# Panels

The window's panes sit around the page view: the navigators on the left, the property grid on the right, and the
find pane, the jobs, the preview, the history and the glossary in the bottom dock. View ▸ Panels shows and hides them.
`F1` over a pane's header or in a focused pane opens its section here. The keys of each pane are on the
[keymap](../keymaps.md) page.

## Panes

### Page view

The canvas: the open pages as tabs, one or two groups side by side (**View ▸ Side by side**). The tools of the Draw
tab act on it; see [Tools](tools.md), and what a page holds, [Things on a page](things.md). **Zoom in**, **Zoom
out**, **Fit page** and **Grid** are in the View menu; the mouse wheel zooms (or scrolls, as the View menu sets).
**Follow cross-reference** goes to the place a cross-reference names, **Back** and **Forward** go through the places
you came from, and **Highlight** (`Ctrl+Shift+H`) marks the thing of a list's row on the pages until **Clear
highlights**.

### Properties

The property grid: the members of the selection, each editable in place. Its header names what is picked, with a line of
facts under it (what it is, where it is drawn, its structure) and a filter icon; Ctrl+F opens the filter there too, and
it finds a row in a closed topic. The rows looked for and edited most come first, such as a device's tag, function text,
part and location, or a wire's number, potential, cross-section and colour. Below them each topic is one line: closed,
it shows its values, such as Technical data 16 A · C; a click, or Enter on it, opens it, and the pane remembers what you
opened or closed. More, last, holds what a rare case needs. A read-only value is grey and a set one black; a value that
comes from elsewhere is in italics. The pointer resting on a row's label explains the row. A derived value's chip names
where it comes from, such as the profile or the potential. A row's menu holds the actions of that member, such as Choose
part on the Parts row, Go to source on a derived value, and Mark not used on a device's connection point. A wire and an
interruption point show their potential too: its name, type and voltage, typed there, and what feeds and protects it. A
row of the Potentials navigator, and Potential… on a wire, junction, terminal or pin, shows the potential alone, and the
page marks its wires. An edit counts once you leave the field, and Ctrl+Z takes it back; an edit that changes more than its field,
such as a numbering format that renames devices, first shows in Preview what changes and waits for Apply. View ▸ Panels
▸ Properties shows it; Edit ▸ Properties of selection moves the focus to it. See [Choose
parts](../../how-to/choose-parts.md).

### Find

The find pane: search texts, tags and fields of the project, and replace them. Open it with Edit ▸ Find… or Edit ▸
Find and replace….

### Jobs

The jobs: the PDF exports that run in the background, with their progress and results. Open it with Output ▸ Jobs.
See [Reports and PDF](../../tutorials/reports-and-pdf.md).

### Preview

The preview of the open card: what a command, a quick fix or a paste would change, before you apply it.

### History

The undo steps of the project and the marker lines of exports and recoveries; undo to any step from here. Open it
with View ▸ Panels ▸ History.

### Glossary

The terms of EW with their EPLAN and QElectroTech names. Open it with Help ▸ Glossary. See
[EPLAN and EW](../../explanation/eplan-and-ew.md) and [QElectroTech and EW](../../explanation/qet-and-ew.md).

### Command bar

The tabs and groups of commands at the top of the window: Project, Page, Draw, Check, Output and View.
View ▸ Layout ▸ Collapse command bar folds it to its tab row.

### Strip editor

The Terminal strips navigator in table mode for one strip: insert, delete and move terminals, add accessories and
edit the cells of the terminal rows. Open it with Edit ▸ Strip editor with a strip selected. See
[A terminal strip and a cable](../../tutorials/terminal-strip-and-cable.md).

### Table mode

A navigator shown as a table: one row per record and a column per member, edited cell by cell; fill down, pattern
fill and paste work on several cells at once. The navigator's Table button switches it. Output ▸ Export table… and
Output ▸ Import table… exchange the table with a spreadsheet.

## Navigators

A navigator lists one kind of record of the project. View ▸ Panels ▸ Navigators shows each one; clicking a row
selects the record and opens its page. A right click on a row selects it and opens its menu: what the same thing
offers on the page, listed below for each navigator.

### Pages

The pages in folio order, flat or by section. The pages by function and location are in
[Project structure](#project-structure).

The two buttons beside the filter make a page and a section; a right click on a section offers the same, and Edit
section… changes that section's title and folio range (Project properties link each section to it as well). A right
click on a page opens it and offers Open page in a new tab, Title block fields…, Page properties, New page… and Delete
page. A section is a range of folios with a title, such as 100 to 199: New section proposes the next number and the next
hundred, and the tree lists the section at once, still empty. New page fills in the next free folio: after the page you
right-clicked, inside its section; after the last page of a section you right-clicked (its first folio when it is
empty); else, in the section for pages of the kind you choose (the one that holds such pages, or whose title says so:
Pneumatics for a fluid page), after the open page. Place offers the end of the section instead. The folio stays yours to
change: the dialog says where the number in the field puts the page ("Stands after 101 Wiring, before 105 Controls") and
which page has a folio already taken; a number you typed stays when you change the kind.

### Devices

The devices with their functions and representations. A right click on a device offers Go to (its first placement,
such as `201-E4`), what its symbol offers on the page (Add contact on a relay or a contactor, Choose part…, Edit
symbol, Copy and edit) and Properties of selection.

### Connections

The connections, the wires drawn on the pages.

### Terminal strips

The terminal strips with their terminals. Its table mode is the strip editor.

### Cables

The cables with their cores. A right click on a cable offers Cable…, which shows the page of its first wire with the
cable's wires selected and opens the cable's form, and Go to its first wire. See
[A terminal strip and a cable](../../tutorials/terminal-strip-and-cable.md).

### PLC

The PLC configuration projects, stations, modules and channels, with their addresses. A station lists its modules
under their racks once a module has a rack position, and its bus ports after its modules. A right click on a station or
a module offers what a device's row offers; on a channel, Go to its place and Properties of selection.

A station that is its own module (a compact device, a valve terminal with a bus node) is one row with its channels
under it. A station or a module drawn on no page carries the badge **not drawn**: its tag shows `?` where the page
goes. A module that no station takes (a project with two stations, the module drawn on a page of neither) is listed
under **Modules without a station**. A right click on a station's row offers **Rack…** and **Attach modules without a
station**, which makes them that station's modules in one step. The panel's **+** and its empty state offer **New
station…**.

The filter takes the words `spare`, `unplaced`, `unassigned`, `tbd`, `duplicate` and `safety` (a channel or module
with safety data), `config:<name>` for a configuration project and `bus:<net>` for the bus net of a station's port,
its name written with hyphens for spaces (`bus:profibus-dp`).

### PLC grid

The PLC navigator's channels as a table, in the bottom dock of the [PLC workspace](../../how-to/plc-workspace.md):
address, target, symbol, function text, designation, module, channel, kind, data type, signal range, safety, process
tag, state, the page it is placed on, station, rack, slot and comment. The designation, address, symbol, state, target,
comment, data type and signal range are edited in their cells, the slot in its cell as a number or `<rack>.<slot>`; a
channel's safety data is edited in Properties. Its filter takes the PLC navigator's words.

### Bus

The project's bus networks, on the rail as **Bus**: **Logical nets**, each with its rate and its ports (the master
port marked), **Physical nets**, each with its segments as the program derives them from the drawn bus lines, each
segment's members in order from its start (a port at an end marked *end*, a connector's termination as *terminated*
or *not terminated*, the cables between them), and **Ports without a net**. Selecting a net shows its name, bus, rate
and master in Properties; selecting a port shows its interface, role, address, termination and nets.

As a table each port is a row: device, interface, address, termination, listed in, bus, role and nets. A port on a drawn
bus line stands twice, under its logical net and again under its physical net's segment, and **Listed in** says which
row is which (*logical net*, *physical net* or *no net*). Type an address into its cell as the row shows it: a number
for a PROFIBUS station, a PROFINET device name with its IP address (`cpx-1 192.168.0.10`, then `mask` and `gateway` with
theirs), `pos 2` and `alias 1001` for EtherCAT, `port 3` for an IO-Link port, or `TBD`; an empty cell is a port without
an address. The termination cell takes on or off.

### Fluid

The fluid side of the project, on the rail as **Fluid**: **Valve terminals**, each with its modules in position order
and their valves, then **Fluid devices** (cylinders, grippers and the other devices a tube ends at), each device
with its tubes (`→` and the port at the tube's other end), then **Media**, each with the number of tubes its zones
hold. Selecting a tube selects it on the page; in table mode the panel lists the tubes with the tube table's columns.
Beside the filter stand **Fluid settings…** (the default tube, numbering, cut allowance, leakage allowance, the load
share warned above and estimated lengths) and
**New medium…**.

### Tube table

The tube list as a table, in the bottom dock of the [Fluid workspace](../../how-to/fluid-workspace.md), one row per
tube. It opens with the columns Tag, From, To, Medium, Tube part, OD×ID, Length, Source (where the length comes from),
Fitting at From, Fitting at To and Location change; **Columns** adds the ends' port roles, Line, Material, Colour and Page.
Type a tube part into **Tube part** and a length in
millimetres into **Length**; an empty cell goes back to the computed value. A length from Fluid settings…' Estimated
lengths reads "≈ 3 m" in grey. **Fitting at From** and **Fitting at To** list the fittings that fit their end, then
None. **Propose fittings…** in the tool line puts a fitting on every open end of the marked tubes, after a preview; with
fewer than two tubes marked it takes them all, and puts a plug in every closed port without one too. Under the grid
stands the first of the notes, all of them in its tooltip: the closed ports with their
plugs, and the fittings screwed into a port, which are no tubes.

### Medium table

The project's media, one row per medium, with the ports that feed it, its pressure, quality, the devices it reaches,
its default tube and **Consumption Nl/min**, the air its supply's cylinders take, or, where they stand
under the medium given behind a regulator, where that air is counted, such as **Counted in Clamping air**. The
medium's name, its pressure and its default tube (a tube part, chosen from the cell's list) are set in their cells,
and its **Kind** in the column that **Columns** offers. With a row selected, **Highlight** (`Ctrl+Shift+H`) marks the
medium's zones on the page in a colour and a hatch pattern; **Check ▸ Clear highlights** removes them.

### Air consumption and force

The air each supply gives, in the bottom dock of the [Fluid workspace](../../how-to/fluid-workspace.md), from
**Fluid ▸ Lists ▸ Air consumption and force** and from the arrow of **Actuators** on the Fluid tab: per supply its row
(the medium, its pressure, its total and the port it comes from), its cylinders with their part, pressure, force
advancing and retracting, cycles per minute and air, the **Leakage** row (the allowance of Fluid settings…; `Enter` opens it) and its service units with
the air each passes and its share of the unit's nominal flow, in the warning colour above 100 %. Behind a regulator
that has a medium of its own at its outlet the cylinders stand under that medium: the supply in front of it says so in
a row, such as **Counted in Clamping air**, with the air it passes on. **No medium** lists the cylinders no medium
reaches; the last row, **All supplies**, is the total of the supplies. A cylinder its part gives no sizes for is
listed, not counted: **Edit part…** in its Note opens Parts at the size it lacks. The rows keep the order of the
report; nothing is typed here. Under the grid stands the first of the notes, all of them in its tooltip.
**Output ▸ Report block…** prints it as the report **Air consumption and force**.

### Actuator table

The project's cylinders, grippers and drives, one row per actuator, in the bottom dock of the [Fluid
workspace](../../how-to/fluid-workspace.md): its tag, function text, part, the valve that drives it, then each sensor
with its input (retracted, extended), and its duty and air: **Cycles/min** and **Load N** typed, **Force adv. N**,
**Load share** and **Air/min Nl/min** computed. **Columns** adds the valve's outputs, the intermediate sensors, the
sensor part, Speed (typed), Pressure, Force retr., Air/cycle, Flow needed, Valve flow and the page. Type a function
text into **Function**, a mountable part into **Sensor part** (once Columns shows it) to give the row's sensors that
part, and a number into the duty's cells (with its unit, `400 N`, if you like; **Fill down** and paste work on marked
rows). A load share above the project's share stands in the warning colour with a triangle, a valve flow below the need
with an information icon. A cylinder whose part gives no piston diameter reads **— Edit part…**, which opens Parts at
that size; one without a part **— Choose part…**. The menu on selected rows holds **Add sensors…**, **Plug into inputs
of** a station with free inputs (the sensors not yet connected, in table order, previewed as one step), **Draw on an
electrical page…** (one sensor after another on the pointer) and **Unplug**.

### Potentials

The potentials with their definitions and members. See
[Define a supply potential](../../how-to/define-supply-potential.md).

### Interruption points

The interruption points grouped by name, with their partners.

### Project structure

<a id="structure-identifiers"></a>

The project's functions (`=`) and locations (`+`), and the other aspects of the structure when they hold something or
**More aspects** is on. It is the one list of the structure: every list that names a function or location (the
overview page, the choices of a form) shows them in its order, functions before locations, each node after the one
above it. Under each node sit its child nodes, the panel **Layout** space of a location, the **Sections** that give
the node with their pages (marked **inherited**), and the pages that hold the node themselves (marked **override**
where their section gives another).

**+ Function (=)** and **+ Location (+)** make a node; a new node comes last. A right click on a node offers New child
node…, **Move up** and **Move down** among the nodes beside it, **New section here…** (a section that gives this
function or location), Rename, Move to root, **Merge into…** (combining two nodes and keeping the merged code as an
alias) and **Delete…** (reassigning or clearing references); on a layout space, **Move layout to another location…**.
Drag a node onto another to make it its child, or onto an aspect root to make it a root, and a layout space onto
another location to move it there.

A section gives its pages a function and a location: drag the section onto a node, or choose them in its form. A page
takes its section's unless it has its own: drag the page onto another node, or onto **Unassigned** for none. Under a
node, a section's row offers **Unassign**; a page's row **Unassign on this page** where it inherits the node, else
**Reset to section** where its section gives one and **Unassign** where it does not. Under **Unassigned** are the
sections that give no node, each with its pages that stand in none, then the pages of no section and the pages set to
none in a section that gives a node. A page stores only what differs from its section, so when the section changes,
its pages follow.

A copy of pages keeps the function and location its pages stand in; Copy pages… offers to replace one of them. See
[Copy pages…](command-bar.md#copy-pages).

### Parts

The parts the project uses, with their devices. The line at its head says that parts are made, changed and kept in the
Parts place, with **Open Parts**. See [Choose parts](../../how-to/choose-parts.md).

### Report blocks

The report blocks: the generated pages such as the terminal diagram, the cable list and the parts list. See
[Reports and PDF](../../tutorials/reports-and-pdf.md).

### Unplaced devices

The devices of each layout space that have no place on a rail or the plate yet.

### Macros

The macros of every library tier and of the project.

### Libraries

The installed libraries and the project's library copies with their state. The line at its head says that parts are made,
changed and kept in the Parts place, with **Open Parts**.

### Messages

The findings of the project's checks, by severity and rule. Check ▸ Next finding and Check ▸ Previous finding walk
them; `F1` on a finding opens its rule's page in the [rule reference](../rules/index.md). Open it with
Check ▸ Messages.
