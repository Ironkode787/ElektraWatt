# The command bar's buttons

The command bar at the top of the window holds the program's commands in tabs: Project, Page, Draw, PLC, Fluid,
Check, Output and View. A button that cannot be used now is greyed out, and its tooltip says why. `F1` over a button
opens its section here; the tools of the Draw tab have theirs on the [Tools](tools.md) page, and a button with a
dialog of its own opens that dialog's section.

## Project

### Project properties

Shows the project in Properties: the title-block fields first (company name, document title, project and drawing
numbers, description, notice), then People and dates, Drawing, Standards, Supply and Workshop, each one line with its
values that a click opens, so the whole project fits the pane. The workshop stock is one row, Open in Parts, where its
parts are edited; New custom field… is in the header's ⋯. With no page on show, Properties shows the project. See [Properties](panels.md#properties).

### Project structure

Opens the Project structure navigator; its split menu offers **New Function (=)…**, **New Location (+)…**, **Structure node…**, and **New section…**. See [Project structure](panels.md#project-structure).

### Structure node…

Makes a structure node: a function (`=`), a location (`+`, a cabinet such as `+CAB1`), or a node of another aspect
(functional assignment `==`, installation site `++`, document kind `&`, user-defined `#`, type `%`). A product (`-`)
is no node: it is a device's own tag. A section gives its pages a function and a location, which they take unless
they have their own; devices and pages are given their own in Properties or by dragging them onto a node in Project
structure. See [Project structure](panels.md#project-structure).

### Enclosure…

Makes a cabinet's enclosure from an enclosure part, with its mounting plate, at a location. A panel layout page that
shows no cabinet yet shows the plate; a location that has its enclosure already gets it drawn on the page instead
(**Draw -UC1 of +CAB1 on this page**). On any other page the button makes a panel layout page and draws the enclosure
there; **Create only** makes it without drawing it. See
[Draw a panel layout](../../how-to/panel-layout.md#add-the-enclosure).

### Parts

Opens Parts (`F9`), the one place where a part of every kind is looked up, seen whole, changed and made: the list of
your parts, the project's and the libraries', the open part's sheet with its groups, and beside it how the part is
drawn and what the program's features still lack of it. **Back** returns to where you were. See
[Make your own parts](../../how-to/own-parts.md) and [Parts ▸ Fields](../part-fields.md).

## Page

### New page…

Makes a page: its number, its type (multi-line, single-line, panel layout, fluid and others), its title and its grid.
Its Type offers the lists too, each under its heading (Lists, Terminals and cables, PLC and bus, Fluid, Workshop,
Project): a list chosen there is made as Report block… makes it, from the number given. See
[Pages](panels.md#pages).

### New section…

Makes a section of the drawing set: a range of page numbers with a title, such as 100 to 199 "Power". New pages in
that range belong to it.

### Connection grid…

Changes the grid of the page shown. It asks for the grid and says what the change does to what the page holds; with a
fit, the symbols and junctions move to the nearest points of the new grid, except that where two of them would end on
one another, or close a gap a wire could pass through, the one to the right (or below) moves on by whole steps; the
wires are drawn anew. See [Pages](panels.md#pages).

### Renumber pages…

Gives the pages new numbers in their order, in steps you choose, keeping the cross-references right.

### Move page up

Moves the page shown one place up in the page order.

### Move page down

Moves the page shown one place down in the page order.

### Copy pages…

Copies the marked pages (else the page shown) for a second, identical installation: each device with all its
functions, so a coil and its contacts stay together, each strip with its terminals, each cable with its cores. The form
asks for the new folio numbers (a number added to each, or the page the copies follow), a function or location to
replace (one the pages stand in, their own or their section's) with the code of the copy's, and texts to change in
frozen tags and in the names of interruption points (24V into 24V.2). The tags follow the new pages. The copies keep
the function and location their pages stand in: in a section that gives the same they store nothing of their own, in
one that gives another they keep theirs, and the preview says so. Copies whose new numbers no section holds get a
section of their own over that hundred, titled as their pages' section and giving its function and location, the
replaced one swapped. The preview says what the copy leaves on pages that are not copied and which section it makes;
Apply makes the copy in one undo step.

### Move to page…

Moves the selected symbols to another page of the kind they stand on (a schematic, a fluid or a bus page), or to a new
page of that kind in the section for it, titled as the page they come from. It asks for the page, then shows a preview before anything moves: how many symbols go to
which page, what the changed items are, and each wire to a symbol that stays behind, which becomes a pair of
interruption points. Apply moves them and shows the page.
The right-click menu of selected symbols has it too. See [Interruption points](things.md#interruption-points).

### Add legend

On a panel layout page, puts the legend beside the layout: each item number of the page with its tag, quantity, part
number and description. See [Draw a panel layout](../../how-to/panel-layout.md).

### Report block…

Puts a list on a page: a parts list, a terminal diagram, a cable list and the others, generated from the project and
kept up to date. The kinds stand under the headings New page… shows them under. See
[Lists on a page](things.md#lists-on-a-page).

### List columns…

On a page of a list (the Output tab's Reports group): which columns the list prints, in what order, with what heading
and width, a caption above the table and a legend under it. See [Lists on a page](things.md#lists-on-a-page).

### Custom rows…

On a page of a list (the Output tab's Reports group): rows the model does not hold, such as a spare terminal or a
note; they stay in the list however often it is made again from the drawing. See
[Lists on a page](things.md#lists-on-a-page).

### Open parts list

Shows the project's parts list: every part with its quantity, its description and the tags of its devices. A project
without one opens Report block… on it.

### Open order list

Shows the project's order list: every part of the job once, numbered through, with its order number and what its
quantity is counted from, the parts under a heading per kind and then the wires, ferrules and lugs and markers. A
project without one opens Report block… on it. Where parts have no order number, a toast says how many, with Parts:
it opens on In this project with only the parts that lack an order number, the first of them open at its Order
number.

### Wire colours and sizes…

Shows the project's wire colour and size table: which colour and cross section each kind of wire gets, from the
project's colour and size profiles. A project made from a company standard with a profile has it on a page of its own
after the table of contents. A project without one asks where to put it: on the cover page where there is room, else
on a page of its own. A project without a colour or size profile says so, with Project properties, where the profiles
are set.

## Draw

### Supply

Places the supply that comes in, in one go: its form asks what comes in (three phases with or without N; single phase
L, N, PE; 24 V DC; your own names), at what voltage and from where. With terminals selected each gets its mark; else
the marks follow the pointer as one group and a click places them. See [Supply points](things.md#supply-points).

### Cable…

Makes a cable of the selected wires, or gives a wire's cable its part, and draws the cable's mark across them. See
[Cables and their marks](things.md#cables-and-their-marks).

### Renumber devices…

Gives the devices new numbers by their place in the drawings (`Ctrl+Shift+N`). On the Draw tab it is **Devices…** in
the menu **Renumber**, which also holds **Wires…** (Renumber wires…) and the two switches Show wire numbers on the
pages and Number wires by potential.

### Renumber wires…

A wire's number is given once, when the wire is made, and stays through every later edit: a new wire takes the next
free number of its page. The menu **Draw ▸ Connect ▸ Wire numbers** holds **Show on the pages** (also **Wire
numbers** beside Grid on the View tab), **Number by potential** and **Renumber wires…**, which puts the numbers back in
drawing order (also in the menu of selected wires and of an empty spot of the page): its card
in the Preview tab renumbers the selected wires, this page or the whole project, leaves the manually entered
numbers unless you tick **Also the manually entered numbers**, and says what changes before you press Apply. After a release
the card says that the markers in the built cabinet carry the old numbers.

### New symbol

Opens Parts on a new drawing at once, for the page in front: on its connection grid, as what you drew last, with the
device tag's text where the standard puts it (`Ctrl+I`). **Save and place on** the page saves it with your parts and
arms Place with it; **Back without it** keeps it in hand. Its menu: **Like the last one**, a copy of the symbol you
saved last; **Like the selected one** (also **Draw a symbol like this one…** on a symbol's right-click), which Save puts in place
of the selected symbol; **Continue the current drawing**. See [Drawing a symbol](../symbol-editor.md).

### Auto-fill rail…

On a panel layout page, places the cabinet's devices that are not placed yet on a rail, in the order of the schematic
or of their tags. Devices without a location can be given the cabinet's in the same step. See
[Draw a panel layout](../../how-to/panel-layout.md).

### Add pin

On a selected box drawn without a part, puts a new pin on its edge: the pin follows the pointer along the edge
nearest it, a click puts it there, and a field asks its name. On a box of a part it opens the part in Parts and
arranges its box (**Arrange…**); a part that is not yours opens as it is, where **Make my own from it** is the way. See
[Black box](tools.md#black-box).

## PLC

### New station…

Makes a PLC station: a CPU or a head station with its rack, chosen from the catalogue. See
[Make a station](../../how-to/plc-workspace.md#make-a-station).

### Station view…

Opens the selected station's view: its rack with a card per slot, the catalogue beside it, and the module's channels.
See [Read and change a rack](../../how-to/plc-workspace.md#read-and-change-a-rack).

### Attach modules without a station

Gives the modules that have no station yet (cards made on their own) the selected CPU's station.

### Preview PLC addressing

Shows the addresses the channels get before they are given: the old and the new address of each channel. See
[Addresses](../../how-to/plc-workspace.md#addresses).

### Symbol policy…

Sets how the channels' symbol names are made: by hand, or from a template such as `{target.dt}_{pin}`. See
[The PLC grid and the symbols](../../how-to/plc-workspace.md#the-plc-grid-and-the-symbols).

### Process-tag scheme…

Sets the form of the process tags the instrument list and the channels carry.

### Channel addresses at terminals

Prints a channel's address (`I0.0`) at the terminals its wire runs through, on or off for the project.

### Export to PLC software…

Writes the project's stations, modules and symbols to a file the PLC software reads. See
[Exchange with the PLC software](../../how-to/plc-workspace.md#exchange-with-the-plc-software).

### Import from PLC software…

Reads a file of the PLC software and shows what it would change before it does. See
[Exchange with the PLC software](../../how-to/plc-workspace.md#exchange-with-the-plc-software).

### Import instrument list…

Reads an instrument list (a table of the field devices with their signals) and shows the channels and devices it
would make before it does.

### New bus page…

Makes a bus topology page, where the bus devices and their ports are drawn. See
[Bus ports and nets](../../how-to/plc-workspace.md#bus-ports-and-nets).

### Place port

Places a port of a bus device that is not drawn yet on the bus page. See
[Bus ports and nets](../../how-to/plc-workspace.md#bus-ports-and-nets).

### Bus panel

Shows the Bus panel: the bus nets and the ports on them. See [Bus](panels.md#bus).

### PLC grid

Shows the PLC grid in the bottom dock: every channel in a row, with its address, its symbol and its device. A column
that cuts a text grows to show it. See [PLC grid](panels.md#plc-grid).

### PLC guide

Opens the guide to the PLC workspace: [Work in the PLC workspace](../../how-to/plc-workspace.md).

## Fluid

### New fluid page…

Makes a fluid page, where the pneumatic or hydraulic circuit is drawn. See
[Draw a circuit](../../how-to/fluid-workspace.md#draw-a-circuit).

### Fluid symbol…

Places a fluid symbol on the fluid page: a valve, a cylinder, a service unit and the others. See
[Valves and cylinders](things.md#valves-and-cylinders).

### Valve terminal…

Makes a valve terminal with its positions, or draws a station's valve terminal on the fluid page. See
[Valve terminals](../../how-to/fluid-workspace.md#valve-terminals).

### Air supply…

Places the air supply: where the compressed air enters the circuit.

### Add sensors…

Mounts sensors on the selected cylinders, grippers or drives: a mark beside each actuator for every position ticked
(retracted, extended, intermediate), each a sensor of its own made from the sensor part chosen. Greyed while no
actuator is selected. See [Actuator table](panels.md#actuator-table).

### New pneumatic part…

Opens Parts on **What is it?** at its Pneumatics cards: a valve, a valve for a terminal, a valve terminal, a cylinder,
a gripper or drive, a sensor, air preparation, a flow or check valve, a fitting, a tube or another pneumatic device.
The bar shows it as **New part**, under Add sensors. See [A pneumatic part](../../how-to/own-parts.md#a-pneumatic-part).

### Generate overview…

Makes the overview page of the selected valve terminal: its positions with their valves and order codes.

### Draw the plug on an electrical page…

Draws the multipin plug of the selected valve terminal on an electrical page, with a pin for each solenoid.

### Plug the open ports

Plugs the open working ports of the selected valves in one step, so that no port is left open, each with the plug that
fits it. See [Closed ports](../../how-to/fluid-workspace.md#closed-ports).

### New medium…

Defines a medium (compressed air, hydraulic oil) with its colour and pattern. See
[The medium](../../how-to/fluid-workspace.md#the-medium).

### Medium table

Shows the media of the project and the tube each medium takes. See [Medium table](panels.md#medium-table).

### Tube table

Shows the tubes of the project with their medium, size, length and fittings. See [Tube table](panels.md#tube-table).

### Propose fittings…

Puts a fitting on every open tube end of the marked tubes in the tube table, or of every tube: the fitting that fits
the port's thread and the tube, after a preview where each group's fitting can be changed. With no tube marked it also
gives every closed port without a plug's part the plug that fits. See
[Tubes and the tube list](../../how-to/fluid-workspace.md#tubes-and-the-tube-list).

### Actuator table

Shows the cylinders, grippers and drives of the project with their valve, outputs, sensors, duty, force and air. See
[Actuator table](panels.md#actuator-table). The button reads Actuators; its arrow also offers Air consumption and
force.

### Air consumption and force

Shows the air each supply gives: its cylinders with their force, its leakage and its service units. It is in the arrow
of the Actuators button and in the Fluid menu, under Lists. See
[Air consumption and force](panels.md#air-consumption-and-force).

### Fluid settings…

Sets the fluid defaults of the project: the default tube of every line, how the tubes are numbered, the cut allowance
per end, the leakage allowance added to every supply, the load share above which a cylinder is warned and the
estimated lengths between locations.

### Fluid power guide

Opens the guide to the Fluid workspace: [Work in the Fluid workspace](../../how-to/fluid-workspace.md).

## Check

### Check project

Checks the project now and lists the findings in the Messages panel, with the change since the last check. Its button
is the blue one at the right end of the command row, on every tab, so that it stands in the same place wherever you
work; on the Check tab **Export PDF** stands beside it. See [Messages](panels.md#messages).

### Next finding

Goes to the next finding of the Messages panel and selects its things on the page.

### Previous finding

Goes to the previous finding of the Messages panel.

### Highlight

Marks the thing of the selected row of a list (a potential, a wire, a medium) on the pages, in a colour, until
**Clear highlights** (`Ctrl+Shift+H`).

### Clear highlights

Removes every highlight from the pages.

### Revisions

In the Revision group, beside **Set author**, **Approve** and **Release** ([the revision dialogs](dialogs.md#revisions))
and **Rework list** ([Rework list…](#rework-list)). Shows the first page of the project's revision overview: every
revision with its date, its author and checker and the pages it changed. A project without one opens Report block… on
it. The status bar names the revision at its left, such as "V1.0 released 20-11-2026" or "V2.0 open · 3 pages changed
since V1.0", and a click on it does the same.

## Output

### Export DXF…

Writes every page as an AutoCAD 2010 DXF file into a folder you choose, with the title block's picture as a file
beside them: a symbol is a block, and a device's tag and other texts are attributes of it. The folder must be empty or
hold such a set already, which the new one replaces. For a DWG, open the files in your CAD program or a converter.

### Open wire list

In the Workshop group. Shows the first page of the project's wire list, the fitter's sheet: how to read it, then per
wire its colour, its cross-section, its length and each end on a line of its own, with what goes on it, its part, its
strip length and its marker; List columns… adds the potential, the source, the joins and the wire part. A project
without a wire list opens Report block… on the wire list.

### Open assembly lists

In the Workshop group. Shows the first page of the project's assembly lists: per rail where it lies and everything
on it from its start with its width and its place, then per terminal strip where it goes on its rail and how long it
is, then every item in the order the fitter mounts it (end brackets, terminals with their part, colour and marker, end
plates), then its bridges; the devices in the door or on the plate without a rail with their centres and holes. A
project without assembly lists opens Report block… on them.

### Open cut list

In the Workshop group. Shows the first page of the project's cut list: the rails, the ducts with their covers, the
cables, the wires and the tubes to cut, each piece rounded up to the cut increment of Project properties ▸ Workshop (a
wire as long as the wire list says). A project without a cut list opens Report block… on it.

### Open consumables

In the Workshop group. Shows the first page of the project's consumables: the metres of each wire, the ferrules and
lugs per part and the markers per label set, what to order beside the parts list. A project without one opens Report
block… on it.

### Export list…

In the Workshop group, and in the menu of a list's page. Writes the list on show as a file: an Excel file in the
project's language, or, for a name that ends in `.csv`, a CSV with English headings for a program, the same file
`ew export report --block` writes. Greyed while no list page is shown.

### Rework list…

In the Workshop group. Compares the project as it is with a release and lists what the fitter changes in the built
cabinet, in the order he does it: the devices to mount, to move, to take out and to exchange for another part, the
wires, bus cables and tubes to pull, to replace and to add, the ends and plugs to move, the lengths to check, the
markers and labels to renew. A line
says what it does not compare. It compares with the newest release whose archive is in the folder beside the project, or with another
release or an archive file you choose; Export… writes the list as XLSX or CSV. A wire that only moved on a page, or
only got another number, is not listed. Labels for these changes… opens Labels… on the labels the list names.

### Labels…

In the Workshop group. Lists the label files for your label program, one per label set (wire markers, terminal
markers, device labels…) and marker part, each with how many labels it holds: every label, or only those changed since
a release. The line Label file says the form of the files (Excel unless the project says CSV) and their columns; Change…
sets the columns a file has, their headings and order, Excel or CSV, and a CSV's delimiter, for the whole project
(also Project properties ▸ Workshop ▸ Label file). A line says how many labels do not fit their marker part. Export…
writes the ticked files into a folder you choose. A CSV writes each value as it is, for your label program's import;
opened in a spreadsheet, a value that starts with `-`, `+` or `=` is read as a formula, so open an Excel file there.

### Hole tables

In the Workshop group. Shows the first page of the project's hole table: every hole and cut-out of each surface of
the cabinet (the mounting plate, a door, a side, the top, the bottom), surface by surface, numbered in the order they
are made, with X and Y from the corner the surface's heading names, how each is made and what it is for. A project
without a hole table opens Report block… on the hole table.

### Drilling…

In the Workshop group. Exports the drawings for drilling: for each surface with holes (ticked in a list that names its
page, its holes and the sheets its template takes) a template to print at full size (PDF) and a DXF for a machine,
on A4 or A3, into a folder (Drilling, beside the project). The template lies in the corner the hole table measures
from: lay its two thick edges against the surface's edges they name, tape the sheets together at their crosses and
centre-punch each hole. Print it at actual size and measure its 100 mm bar. Greyed while no surface has holes.

### Workshop settings

In the Workshop group. Shows the project's Properties at its Workshop rows: the stock, the ferrules, two wires in one
clamp, the marker text, the marking of cores and jumpers, the device labels, the label file and the holes:
how a fixing hole in the plate is made, the rails' and the ducts' fixings, the web between holes and the corner the
holes are measured from.

### Package…

In the Workshop group. Writes one ZIP file with what the workshop builds the cabinet from: the drawings as one PDF,
each workshop list as an Excel file, the label files and the drawings for drilling, each in a folder of its kind, with
a Contents.txt that says what is in it and a manifest for a program. On the left you untick what the shop does not
need, and change the label file's form; a line says what a member lacks, such as a marker part for cables in the
workshop stock. On the right the release check says what stands in the way: an error stops a package of a released
revision, a warning or an info is shown and stops nothing; Show lists a finding's wires or devices, and its button
mends it. While a revision is open the package is a draft and every page of its drawings says so. Without personal
data leaves out the name and the address of each party marked as personal data. The package is written as a job, as
Export PDF is, and a toast names the file with Open and Show in folder.

## View

### Back

Goes back to the place shown before the last jump (a cross-reference followed, a page opened).

### Forward

Goes forward again after **Back**.

### Follow cross-reference

Goes to the place the cross-reference under the pointer or selected names.

### Zoom in

Shows the page larger, around the middle of the view.

### Zoom out

Shows the page smaller.

### Actual size

Shows the page at its printed size.

### Fit page

Shows the whole page in the view.

### Side by side

Shows two pages side by side, each in its own group of tabs.

### Grid

Shows or hides the drawing grid on the page.

### Show wire numbers on the pages

**Wire numbers**, beside Grid: every wire's number on every page of the project, in the PDF and in print, or on none.
It is the project's setting, which the customer's drawing rules decide; a new project starts without, unless you tick
**Wire numbers** in New project. The same switch is **Show on the pages** in Draw ▸ Connect ▸ Wire numbers.

### Theme

Chooses the window's colours. See [Appearance](../../how-to/application-window.md#appearance).

### Density

Chooses how close the window's rows and buttons stand.

### UI scale

Makes the whole window larger or smaller.

### Show tips

Shows or hides the tips the window gives on the canvas and in empty panels.

### Frame statistics

Shows how long the window takes to draw each frame, for a report of a slow window.
