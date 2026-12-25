# Things on a page

What a page holds, one section for each kind of thing: what it is, how you make one, how you change it, and where
its rows of Properties are explained. Point at a thing on the page, or select it, and press `F1` to open its section
here. The rows of Properties have their own page: [Properties](../properties.md).

## Devices and symbols

A device is one thing of the cabinet or the machine, such as a contactor -K1, a motor -M1 or a lamp -E2. A symbol
draws the device, or a part of it, on a page; a device can have several. A contactor has its coil on one page and its
contacts where they switch, and each contact names the place of its coil under it, the coil the places of its
contacts.

To make one: **Draw ▸ Place ▸ Symbol…** places a symbol and makes its device, **Draw ▸ Place ▸ Device from part…**
places a device with its part from the start ([Tools](tools.md#symbol)). A right click on a relay's or a contactor's
coil offers **Add contact**.

To change one: select it and change its rows in Properties: its tag, its part (**Choose part…**), what it does. A
right click offers Rotate, Mirror, **Edit symbol**, **Join device…** and **Add part…** (an auxiliary block on a main
switch: [Add an auxiliary block to a device](../../how-to/add-auxiliary-block.md)). Its rows are explained under
[Device](../properties.md#device), [Function](../properties.md#function) and
[Representation](../properties.md#representation).

To keep a symbol where it stands: select it, right-click and choose **Keep in place**, or tick **Keep in place** in
Properties. Arrange and route then leaves it where it is and arranges the other symbols around it. It does not hold the
symbol for you: you can still move it yourself, and Route still routes its wires. A small pin shows on it while it is
selected. Choose **Keep in place** again, with its check showing, to let it go.

## Wires

A wire joins two connection points. A junction, where a wire branches with a bevel (or a dot, if you ask for one),
joins three. A wire's number, cross-section and colour come from its potential and the project's profile until you
give it its own.

To make one: **Draw ▸ Wire** (`W`), then a click on a start point and one on the end point
([Wire](tools.md#wire)).

To change one: select it. The selected wire shows a ring at each of its two ends and round handles; drag a handle to
change its route
([Change a wire's route by hand](tools.md#change-a-wires-route-by-hand)), or choose **Route** to route it again
([Route](tools.md#route)). Its number, colour and cross-section are its rows in Properties, explained under
[Connection](../properties.md#connection); click one to give the wire its own value. The Cross-section row says
where its size comes from, and why no protective device sizes it when none does (no supply, with a link that draws
one, or no protective device upstream).

## Cables and their marks

A cable bundles wires: each wire of it is one of its cores, with the core's colour and cross-section. The cable's mark
on the page is the line across its wires, a slanted stroke on each core with the core's name beside its wire, and the
cable's tag with its type at the line's start.

To make one: select the wires, then **Draw ▸ Connect ▸ Cable…**. Its form proposes the tag and lists the cores; its
**Cable type** lists the cable parts that fit first, then those that can be chosen but do not fit, then the others greyed
with the reason, and **New cable type…** at its top makes a new one. The mark is placed at once
([A terminal strip and a cable](../../tutorials/terminal-strip-and-cable.md)).

To change one: drag the mark along the wires, or select it and drag its tag. The cable's length, type and cores are
its rows in Properties, explained under [Device](../properties.md#device); the Cables navigator lists every cable
with its cores ([Cables](panels.md#cables)).

## Terminals and terminal strips

A terminal is a point where a wire is clamped, on a terminal strip such as -X1. Each terminal of a strip has its
number (-X1:1, -X1:2) and its kind: feed-through, protective earth and others.

To make one: **Draw ▸ Place ▸ Terminal…** lays a row of terminals of one strip ([Terminal](tools.md#terminal)). A
right click on a terminal offers **Add terminal**, the strip's next number.

To change one: select it and change its rows in Properties, or choose **Edit ▸ Strip editor** for the whole strip as
a table ([Strip editor](panels.md#strip-editor)). Its rows are explained under [Device](../properties.md#device).

To bring terminals to another strip: **Move to strip…** in their right-click menu, the row Terminal strip in
Properties, or the strip and number typed as their Tag (`-X2:4`). Numbers taken there count on from the highest one.
A copied terminal goes on with its strip on a page that draws it, and takes a new strip on another page; **S** changes
that before you click.

To remove one from the project: **Delete** on its row in Terminal strips, also when no page draws it.

## Interruption points

An interruption point ends a potential on this page; it goes on at the point of the same name on another page. The
arrow points the way the signal flows: a source at the page's right edge, its target at the left edge of another page.

To make one: **Draw ▸ Connect ▸ Interruption point**, type its name and click where it goes
([Interruption point](tools.md#interruption-point)). **Move to page…** makes them for you, on the Page tab beside
Copy pages… and in the right-click menu of selected symbols: it asks for the page (another schematic page, or a
new one), the selected symbols go there, and each wire to a symbol that stays behind becomes a pair of interruption points named by
its potential, the source where the wire left the page, the target at the moved pin. A preview lists the pairs
first; **Apply** moves, one Undo takes it back. Texts and boxes you selected with the symbols stay on the page, and
the preview says so. A net that runs through two junctions is refused: move it by hand.

To change one: select it and change its name or its direction in Properties. A right click offers **Go to partner**
and **Continue on page…**. Its rows are explained under [Function](../properties.md#function).

## Supply points

A supply point is an interruption point where the supply comes in from another drawing set: L1, L2, L3, N and PE
from a main distribution, say. It prints where the supply comes from instead of a partner on another page. Supply
points that stand together, in a row or one under the other, print that place once.

To make them: select the terminals where the supply comes in, right-click and choose **Supply comes in here…**. The
form **What comes in here** is filled in already: what comes in (three phases with or without N; single phase L, N, PE;
24 V DC; your own names), its voltage, a row per terminal with the conductor's name, its kind (L1, L2, L3, L, N, PE,
L+, M, …) and its voltage, and where the supply comes from. **Place** sets a mark at each terminal, joined by a wire,
and gives each its potential, in one step to undo. A terminal with a wire on both sides has no room for a mark and is
refused. On a block of two levels each level takes a mark of its own. Two marks never join one terminal, nor two
terminals that a bridge or a wire joins already: with fewer free terminals than conductors the others are not placed,
and a message names them.

One conductor may come in at more than one place: the PE of a second supply joins the PE that you have, each mark with
its own origin, and **Fed from** in the potential's Properties names them all. The form shows such a terminal's own name
and says where it comes in already. Another conductor, type or voltage on that terminal is refused, with what stands
there. A line under the rows says which names other potentials bear that nothing joins to this place.

Or choose **Supply** on the Draw tab, beside Interruption, with nothing selected: the same form, and the marks follow the
pointer as one group until you click. Point at a free side of a terminal and each mark goes to its own terminal, from
that one on along the strip. A mark near another pin lands on it and joins it; the bar under the page names the pin
first (`L connects to -Q1:1`). Hold Alt to place the marks without joining. Escape goes back to the form.

The same marks bring in signals from another cabinet: choose **Own names**, name each mark for its signal, and leave a
field empty where it is not known. A mark prints what is known: the place and the device (`+MCC2 / -A1`), an address
alone when only the device field holds it (`Q4.1`), or nothing when the far end is not known yet.

While a project has no supply, a line above the tools under the page names the breakers and fuses that none reaches;
its button **Supply…** opens the form at the terminals that lead to them, and its cross hides the line until the program
closes.

To change them: select them and choose **Supply comes in here…** again, which shows what they say; the place and the
device are also rows in Properties, where a typed value moves the point and its group. A right click offers **Group these supply points**, **Take out of its group** and **Remove the supply mark**.
Its rows are explained under [Function](../properties.md#function).

## PLC cards and stations

A PLC station is a CPU, a head station or another device with a rack; its cards (modules) sit in the rack's slots,
each with its channels. On a page a card is drawn as a box with its channels' pins, and a station as the box of its
head.

To make one: **New station…** on the PLC tab, then put cards into its rack in the station's view
([Make a station](../../how-to/plc-workspace.md#make-a-station)). **Draw on page** in the view draws a card on a page.

To change one: open the station's view from the PLC navigator, or select the card and change its rows in Properties
([Read and change a rack](../../how-to/plc-workspace.md#read-and-change-a-rack)).

## Valves and cylinders

A valve, a cylinder and the other parts of a pneumatic or hydraulic circuit stand on a fluid page with their ports. A
valve worked by a solenoid has the solenoid's coil on an electrical page too.

To make one: open the Fluid tab on a fluid page and choose the valve or the cylinder
([Draw a circuit](../../how-to/fluid-workspace.md#draw-a-circuit)).

To change one: select it; its medium and its solenoid are rows in Properties
([The solenoid of a valve](../../how-to/fluid-workspace.md#the-solenoid-of-a-valve)).

## Tubes

A tube joins the ports of fluid parts, the way a wire joins connection points. A pilot or drain tube is dashed, a hose
is drawn as an arc.

To make one: **Tube** on the Fluid tab ([Tube](tools.md#tube)).

To change one: right-click it for its line kind; its tube and length are its rows in Properties
([Tubes and the tube list](../../how-to/fluid-workspace.md#tubes-and-the-tube-list)).

## Texts

A free text is a text of its own on the page, such as a note; it can show a value of the project, such as its title.
The texts of a device, its tag and its function text, belong to its symbol.

To make one: **Draw ▸ Annotate ▸ Text** ([Text](tools.md#text)).

To change one: select it and change its rows in Properties (a double click opens them). Drag a device's tag to move it beside
its symbol. How big texts print is set for the whole project in **Text styles…**
([Text styles](../../how-to/start-a-project.md#text-styles)).

## Graphics and images

A graphic is a line, a rectangle, a circle or another shape without electrical meaning; an image is a picture file on
the page.

To make one: **Draw ▸ Annotate ▸ Graphic** or **Draw ▸ Annotate ▸ Image…** ([Graphic](tools.md#graphic)).

To change one: select it and drag it, or change its rows in Properties.

## Boxes

A structure box is the dashed frame round devices that belong to one function or one location of the project, such
as one machine part. A black box is a device drawn as a rectangle with its connection points, for a device the library
has no symbol for.

To make one: **Draw ▸ Annotate ▸ Structure box** ([Structure box](tools.md#structure-box)) or **Draw ▸ Place ▸ Black
box…** ([Black box](tools.md#black-box)).

To change one: select it; a selected black box shows grips on its corners and connection points.

## The frame and title block

The frame round the page, with its column numbers and row letters (the cells such as 101-B6 that cross-references
name) and the title block at the bottom. The frame comes from the project's company standard.

To change it: right-click the title block and choose **Title block fields…** for the texts it prints, such as the
drawing's title and who drew it; a page's own texts are its **Page properties**.

## Lists on a page

A list is a page the program writes: the parts list, the wire list, the terminal diagram, the cable list, the list of
PLC cards or of tubes. It is filled from the drawing every time, so you do not type into it.

To make one: **Report** on the Output tab (**Output ▸ Reports ▸ Report block…**) ([Reports and PDF](../../tutorials/reports-and-pdf.md)).

To change one: change the drawing; the Report blocks navigator lists the lists ([Report blocks](panels.md#report-blocks)).

What a list prints, on one of its pages: **Output ▸ List columns…** ticks the columns to print and gives each its order,
a heading of its own and its width (a share of the table's width), with a caption above the table and a legend under
it; **Output ▸ Rows of your own…** adds rows the drawing does not hold, which the list keeps and sorts with its own.
A list prints in the project's language (its Languages row in **Project ▸ Project properties**), and on the set's
paper: a set whose frame is A3 prints its lists on A3. A script sets the same with `fields.set` on the report block
(paths `columns`, `caption`, `legend` and `added_rows`).
