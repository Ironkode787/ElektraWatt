# Make your own parts

Every part, the starter parts and your own, lives in one place: **Parts** (**Project ▸ Parts**, `F9`). On the left is
the list with its search and its filters, in the middle the open part's sheet, on the right its pictures and **Ready
for**. A part you make is typed from its data sheet: nothing here depends on what ElektraWatt knows about a
manufacturer's product. **Save** puts it into the project and into your own parts library, **My parts**, so that your
next project has it too.

You need an open project.

## Start a new part

1. Choose **New part** in the bar of Parts, or **New part…** in the device browser (**Draw ▸ Place ▸ Device from
   part…**, `Shift+I`) or in the part dialog (**Choose part…**). **Fluid ▸ Place ▸ New pneumatic part…** opens it at
   the Pneumatics cards.
2. The sheet asks first: **What is it?** Its cards stand in four groups, Devices; Terminals, cables and wiring;
   Cabinet; Pneumatics, each with a line of what it will ask for. Choose the card of your part: **Device with
   symbols** for a contactor or a breaker, **Device drawn as a box** for a power supply or a device on a bus, **PLC
   card or station**, **Pushbutton or lamp in a door**, **Terminal**, **Cable**, **Wire**, **Ferrule or lug**,
   **Marker**, **Cable gland**, **Enclosure**, **Mounting plate**, **Rail**, **Wiring duct**, **End bracket or
   accessory**, or one of the pneumatic cards ([A pneumatic part](#a-pneumatic-part)).
3. The sheet shows what that kind needs and nothing else. Type the **Manufacturer**, the **Part number** and a
   **Description**: these are all a part needs to be saved. A manufacturer your libraries do not have yet is made with
   the part.
4. Type what the data sheet gives: a terminal's clamps and width, a cable's cores and outer diameter, a cabinet's size,
   plate and doors. A field that names another part, such as a cabinet's mounting plate or the end plate a terminal
   comes with, takes its number, or **Choose…** beside it (**Choose a plate…** under the Mounting plate field) lists
   the parts it can name, yours first. One you have not made yet is made in passing: **New plate…** under the Mounting
   plate field, **New part…** in an **Accessory** row;
   **Save** on that part brings you back with it named. A terminal's cross-sections and kind of clamp are given per pin
   under **Connection points**, as the line under **Technical data** says. In a long list such as **Function**, type
   to narrow it. **Ready for** on the right says, per feature and per list, what the part still lacks and what follows
   from it (for the cabinet layout, a part without its size stands on the layout as a 20 × 20 mm square marked unknown
   size; for the assembly list, a terminal without its width leaves its strip without a length); a group of the sheet
   that lacks something has a dot in the list of groups.
   Leave what you do not know: the part saves without it, and Ready for keeps saying it.
5. **Save**. From the part dialog the button reads **Save and use for -102Q1**: the part goes to the devices you were
   choosing for, and you are back on the page. A part it names that is only in this project, such as an end plate
   that came with a colleague's project, goes into My parts with it, and the message names it.

A field that does not read is refused under it, in words. Save is refused only when the part has no maker or no number,
or when My parts or the project has a part of that maker and number already: open that one from the list instead.

**A part like it…**, the card under the others, or **Another like it** in the bar with a part open, starts a new part with
everything the other part has but its number. A cable type sold in several sizes has **Save and add another size**
beside Save: the next size opens with everything but the number and the cross-section.

## A card such as a digital input card

1. Choose **PLC card or station**. Under **PLC**, the role is **Module**; choose **Channel kind ▸ DI** and type
   **Channels** `8`.
2. The **Pin pattern** gives the pin of channel n: `{n+1}` gives the pins 1 to 8, `X2:{n+1}` gives X2:1 to X2:8. The
   line under it shows the first and the last pin ("Channel 0 → pin 1 … channel 7 → pin 8"), so that a wrong pattern
   shows before you save, and the next line the input or output bits the card occupies.
3. For outputs, type at **Output voltage** in the table of the pins what each output switches, such as `24 V DC`: its wires then
   take the colour of a signal of that voltage.
4. Type the supply pins (**Supply L+ pin**, **Supply M pin**) when the card has them, and the **Allowed slots**
   (`1-8, 10`) when the data sheet restricts them. **Save**.
5. Place the card beside the CPU from the device browser: it stands as a box with its pins, joins the project's CPU,
   and its channels are addressed and bound to their pins. The catalogue of a station's rack (**Rack…**) offers it as
   a module.

A part has channels of one kind: a card with 16 inputs and 16 outputs is two parts, one for each.

## A head station such as an IM 152

1. Choose **PLC card or station**, then **PLC role ▸ Station**; type the supply pins and **Max. modules** (`32`).
2. Under **Network ports**, choose **Add interface**: type the interface `DP`, choose **Bus ▸ PROFIBUS DP** and
   **Role ▸ Slave**. Its PROFINET sister has the interface `X1`, **Bus ▸ PROFINET**, **Role ▸ Device** and **Ports**
   `2`. **Save**.
3. Place it from the device browser on a bus-topology page: it stands there as its bus symbol with its DP socket,
   and its supply pins wait for a schematic page (drag its unplaced function from the **Devices** list there, and draw
   the box with its pins). Placed first on a schematic page, it gets its bus symbol on a bus-topology page from
   **Place port DP** on its row in the PLC navigator. Add its cards in its rack (**Rack…** on that row). A station that only
   answers on the bus is a head station.

**New part…** at the foot of a station's catalogue starts the part the rack asks for: a CPU, a remote station, a
valve terminal, a compact device or a module.

## A switch such as a SCALANCE, or a device on PROFINET

1. Choose **Device drawn as a box**. Under **Network ports**, **Add interface**: `X1`, **PROFINET**, and the number
   of **Ports** (sockets) of the data sheet.
   - An **unmanaged** switch has the role **Passive**: no address, it passes the net through.
   - A **managed** switch and a drive, an HMI or a gateway have the role **Device**: one PROFINET name and IP
     address for the whole interface, however many sockets it has.
2. **Save**, then place it from the device browser on a bus-topology page with one click: it stands as its bus
   symbol, a socket per port, P1, P2 …, labelled inside its body. A device with several interfaces, such as the
   starter CPU with DP and X1, stands as one symbol with a compartment per interface. Draw the bus lines with
   **Draw ▸ Wire**: the CPU, the devices and the managed
   switch are one network, and an unmanaged switch stands in it with "passes the net through" in the **Bus**
   navigator.
   Type each node's name in the navigator's table (its **Address** column): its compartment prints it, the name above
   the IP address, and "TBD" while it is open.
3. To draw it your own way, choose **Make my own from it…** under its picture **On a bus page**: the symbol opens as
   a drawing of yours. Drag a socket to another edge, or a text inside the body (a text on a socket's way out is
   refused), then **Done** and **Save**: every device of the part is drawn with it. **Use the program's symbol
   again** goes back. When the part's ports change, the picture names a socket your symbol does not draw.

The starter parts hold such parts to begin with: EW-GEN-ESW-5 (unmanaged switch, 5 ports), EW-GEN-ESW-8 (managed
switch, 8 ports) and EW-GEN-PND-1 (a PROFINET device, 2 ports).

## Change a part

1. Open the part in Parts: from the list (type a part of its number, manufacturer or description), or select a device and
   choose **Project ▸ Parts**, which opens on the device's part.
2. A part of your own, in My parts or only in this project, opens ready to change. A starter part or a part of another
   library is not yours to change: its fields show what it is, and **Make my own from it** starts a part of your own with its
   data, which you save under a part number of your own. Where the project uses the other part (a device, a cable, the
   end brackets of a strip, a rail, the workshop stock), **Save and use for** gives yours to all of them and takes you
   back to the page; **Save** only saves it. The main button is the first where you came to Parts for that part
   (**Edit part…**), and **Save** where you looked it up in the list.
3. Change what you need and **Save**. One press: a part of My parts is saved there as its next version and the
   project's copy changes with it, in one step that one **Undo** takes back; a part only in this project changes in
   place. The message says what was saved and which devices use it ("CON-18-24 is saved in My parts. It is also updated
   in this project, where -103Q1 uses it."), the heading reads **Saved**, and nothing waits. **Discard** drops what you
   typed. **Ctrl+S** does the same while the part has changes (the app menu reads **Save part**); with nothing changed
   it saves the project.
4. Where the change alters what is drawn or connected (a pin that goes or takes another name on a device that uses
   the part, a box drawn anew, a socket a bus line ends at), **Save** asks first, in the middle of the window: "Save
   CON-18-24 and change -103Q1?", with what changes on the pages, in the part ("Interface X1: 8 ports → 6 ports") and
   on the lists. **Save and change -103Q1** saves and changes in one step; **Cancel** writes nothing. Where the project
   cannot take the change (a pin that goes while a wire is on it), the question says so in red, naming the device, the
   pin and the wire, and its button stays grey: nothing is saved until the wire is moved or the pin kept.
5. A device already drawn follows the correction: its box shows the pins and sockets the part still has, and its bus
   port keeps its bus, role and address. A bus line at a socket the part no longer has keeps its end there; the
   question names it, so that you draw it to another socket. A pin or socket the part adds stands after the last one of
   its edge, the box growing to take it; a box that would then run past the drawing area goes back along that edge
   until it fits, its wires with it. The question names each box drawn anew and its page.

A part only in this project has **Keep in my parts** in the bar: it is written into My parts with the parts only in
this project that it names (its mounting plate, an end plate it comes with), and the project's devices take those
copies; the message names the parts kept with it. A part is then one row of the list, **Mine**. After **Undo** of a
keep, My parts keeps the part: its row reads "Only in this project · also in My parts", and **Keep in my parts** brings
the project onto it again. A part that names a part nobody holds says so over **Ready for**, with the way. **Remove** takes a part of your own out of My parts (it asks first); a project that uses it keeps its
copy. **Back** returns to where you came from.

## Give a part its documents

A part keeps its datasheets, manuals, design guides and drawings, and you read them where the part is shown. They go
with the part into My parts.

1. Open a part of your own in Parts. Under **Documents**, choose **Add files…** and pick one file or several, or drop
   the files on the sheet. A PDF, PNG or JPEG file can be added, a PDF up to 64 MB and a picture up to 16 MB.
2. For a document on the maker's site, choose **Add web address** and type it. It starts with `http://` or
   `https://` and holds no user name or password.
3. Give each document a **Title** and choose its **Kind**: Datasheet, Manual, Design guide, Certificate, Drawing,
   Picture or Document. Then **Save**.

**Open** on a row reads the document. The same rows stand on the part's card and in the dialog where you choose a
part. A file opens in a reader inside ElektraWatt, beside the sheet in Parts. Scroll with the wheel or drag the page,
turn a page with **Page Up** and **Page Down**, or type the number of a page. **Fit width**, **Whole page**, **+**, **−**
and Ctrl with the wheel change the size, as far as the page can be drawn. **Open in another program** gives a copy to
your system's program, and **Esc** closes the reader. A web address opens in your browser.

A starter part and a part of another library show their documents; only a part of your own takes new ones. A part
that is only in this project takes a web address, and takes a file after **Keep in my parts**. A document's file goes
from a library when no part of that library names it any more. A file that came in with a maker's EDZ stays after you
remove its document, until you delete the part. An older project whose copy names a file that has gone says it is not
on this computer and can be updated from the library. ElektraWatt ships no documents with its starter libraries, and
your workshop decides which maker files it keeps in a shared company library.

## Bring parts in from a file

**Import** in the bar of Parts reads a file of parts; **File ▸ Import…** goes on to Parts for one too.

- **A table** (CSV or Excel), such as a maker's list or a family of your own parts. The first row holds
  the column names. A title may stand above them once the map of that source is saved, and Parts then says how many rows
  above the column names it did not read. A finding names the line of the file. Parts shows **Column mapping**,
  each column of the file with its first value and the field it **Goes to**, chosen from the fields by their
  words (**Identity ▸ Part number**, **Width**, **Technical data ▸ Rated current**). A column whose header names a field
  is mapped already; a column no field keeps stays **Not imported**. **Width**, **Height** and **Depth** go to the
  field of that name the row's kind has: a cabinet's outer size, a plate's size, a device's size in the cabinet. A
  column mapped to **Based on (part number)** names a part by its number, whoever makes it, a starter part too: a new row starts as that
  part (its pins, what it is drawn as, its clamps, what it comes with) and takes its own columns over it, so that a
  family is one part made on its sheet and a table of the others. Where several manufacturers have the number, write the
  manufacturer before it ("Example FT-4"). A column mapped to **Cable ▸ Number of cores** (a column named Cores is mapped already)
  gives a cable that many numbered cores, of the cross-section a column mapped to **Cable ▸ Cross-section** gives; an
  empty cell leaves its cores as they are. Map a column to each value the lists need where the table has one: a
  terminal's or a device's **Width** for the assembly list, a ferrule's **Min. cross-section** and **Max. cross-section** for the wire
  list, a wire's **Cross-section** and **Colour** for the stock. The map is saved under the name in **Saved as**, and the
  next table of that source is read the same way.
- **An EPLAN parts file** (an EDZ, or a parts XML): before the first EDZ of a session a notice says that the EPLAN Data
  Portal's terms restrict its data to EPLAN products. The PDF and picture files an EDZ holds come along as the parts'
  documents when you save to My parts. **What was read** says how many each part brings and which files were left out.
  A project takes no document file from an import. Where the open project holds copies of the file's parts, a line
  says how many and how many would change, and **Update them…** shows the changed fields before anything changes. A
  part you already have keeps every piece you made or changed in Parts, with its symbol and its pins; the file adds what
  the part lacks, and **What changes** says where the file reads a piece otherwise.
  Where a part's pins stand on two or more terminal blocks, its box names each pin by its block, such as X10:1 and
  X11:1. A part imported before gets these names when you import its file again, and a project's copy with
  **Update them…**. A PLC part comes in as a box with its pins, without channels and addresses.
- **Several files at once.** Choose several EPLAN parts files in the file dialog, such as a folder of EDZ files. Their
  parts come in as one set, a part two files hold once, and **What was read** says why a file was not read, how many
  files were read and how many parts they hold. Each line about a file or a part names its file, with its folder
  where two files have one name. Import a table, an outline or a symbol file on its own.
- **A table's web address.** A column mapped to **Datasheet (web address)** sets the address of the part's datasheet.
- **An outline drawing** (DXF) gives the open part its front outline, as **Import outline…** does.
- **A symbol file**, on the **Symbols** shelf or on the drawing: a QElectroTech element, an EPLAN symbol file or a DXF
  drawing opens as a drawing of your own.

What a table or a parts file brings stands in the list as **This import**: each row **new**, **changed**, **the same**
as the part in My parts, or **refused** with its reason under **What was read** ("Row 9 cannot be imported: it has no
part number. Enter one in the file and read it again, or leave the row out."), and a dot where the part lacks something.
A row that lacks what a list or a check needs of it comes in all the same, and **What was read** says what it lacks as
its sheet would ("Row 7, FER-1.5-BK, is imported without data that a list or a check needs: A ferrule without
cross-sections is not chosen for any wire end. Enter it in the file, or on the part's sheet after saving."). **What was
read** says first what was not read or not taken. What many rows say alike stands there once, with how many parts and
the first of them by name. A row shows on the right as it will be, with **Ready for**. Change the map and the list follows. Nothing is saved until **Save 12 to My parts**,
which writes the new and the changed parts; a project takes a part when a device uses it. **Discard** drops the set.

## Change many parts at once

1. In the list of Parts, hold **Ctrl** and click each part to take it in or out of the selection, or hold **Shift** and
   click to take the rows from the open part to that one.
2. The sheet shows the fields the parts share: a value they all have, or **mixed** under a field they differ in. Where
   they have the same pins, the **Connections** table's cells are there too ("Pin 1 · Clamp").
3. Type a value: it goes to all of them. A field you leave **mixed** stays as each part has it.
4. **Save** saves each part as its next version in My parts and brings the open project's copies to them in one step,
   which one **Undo** takes back in the project (My parts keeps what you saved). Where that changes what is drawn or
   connected, **Save** asks first, as for one part.

A starter part among them is not yours to change: a line names it, and **Make my own from** it starts a part of your
own from it. Where parts only in this project are among them, **Save** reads **Keep in my parts and save**: they are
kept in My parts first, and the value you typed goes to them.

**Export** in the bar of Parts writes the selected parts, or the open one, as a table (CSV, or Excel for a name ending
in `.xlsx`), one column per field in the window's words. A family of fifty terminals is made in a spreadsheet from it:
copy a row, change its number and its values, and **Import** reads the table back, its new rows as new parts and its
changed rows as changes. A table imported as it was exported brings every row as **the same**.

## A terminal of several levels

Start from **Terminal** and choose its **Levels** (1 to 3). The Levels grid shows a row per level with its deck and
its clamps, a on side 1 and b on side 2: you type no clamp names. On the strip the levels are numbered on: a block of
three is 1, 2, 3, the next 4, 5, 6, and a wire end prints the level and the clamp, such as -X1:2/a. The end plate and
the end bracket a terminal comes with go under **Related parts**; an end plate, a cover or an end bracket of your own
starts from **End bracket or accessory**, and you choose it on the strip's rows in the Terminal strips table.

## A pneumatic part

**Fluid ▸ Place ▸ New pneumatic part…** opens What is it? at its Pneumatics cards: **Valve** (on its own, with its
coil), **Valve for a terminal** (its coils inside it, on a valve terminal), **Valve terminal**, **Cylinder**,
**Gripper or drive**, **Sensor**, **Air preparation**, **Flow or check valve**, **Fitting**, **Tube** and **Other
pneumatic device**. The sheet shows what that kind needs, read from the part itself: a part drawn as a cylinder is a
cylinder, whichever card it began from.

- **Pneumatics** holds the table **Ports**, a row per port the pieces draw (A and B of a cylinder, 1 to 5 of a valve),
  with what it is (**Connection**), its thread, the tube its push-in takes and its flow. While **Connection** is empty it
  shows greyed what the size gives. A port with an **External thread** goes into another part's port itself, without a
  tube and a fitting: say so for a flow control that screws into a cylinder. A row with nothing but its port is not
  saved. A port takes
  a tube, not a wire: it has no row under Connection points.
- **A fitting** says the thread it screws in with, the tube it takes, and under **Internal or external** which of the two
  that thread is. Type further tube sizes under **Further tube sizes**, with a space between them, for a union
  (one more) or a T (two more): it needs no thread.
- **A valve's coils follow its function.** Choose the valve function under **Function** (its row shows its symbol);
  a bistable valve gets a second coil, with pins B1 and B2 waiting greyed, and **Solenoids** under Pneumatics reads
  14, 12.
- **A cylinder's piston and stroke are read from its type.** A type written series-piston-stroke, such as
  CY-32-100-PPV-A, fills Piston diameter 32 and Stroke 100, each marked "The type … is read as the same." A value you
  type instead stays. **Mode of operation** shows greyed what the cylinder piece draws until you choose one.
- **A valve terminal** has its **Kind** (Bus node or Multipin), its **Positions**, **Min. positions** and **Max.
  positions**, and **Solenoids per position**, which writes the outputs or the plug pins of every position.

After **Save**, the message offers **Use it now** for a part a page places by itself: Parts closes and the part hangs
on the pointer on the fluid page, a valve terminal with its Positions field, a tube as the Tube tool's tube. A valve
for a terminal, a sensor and a fitting go where they belong: a position of a terminal, Add sensors… on a cylinder, a
tube's end.

## A device that is a box with pins

A circuit protector, a power supply, a drive: a device the program has no symbol for is drawn as a box with its pins on
the edges. The part says which pins it has and where they stand.

1. Under **On the schematic**, **Pins** lists the part's pins, each with its name, its potential and its output
   voltage. **Add pin** adds one, the cross at a row's end removes it; each pin has its row under **Connection
   points** for its clamp. A PLC card's pins come from its channels and a part drawn with a symbol takes that symbol's
   connections: the group lists them and says so.
   Pins of one name are one connection point, such as the two + of a supply. A device with several plugs or terminal
   blocks takes the block in front, such as X1:1 and X2:1, and the box shows its pins block by block.

   **Output voltage** makes the pin an output, such as those of a power supply, a transformer or a UPS: type `24 V DC` or
   `230 V AC`, and `0 V` at the return. The wires on it are then fed from this device and have that voltage, each
   output its own. Leave it empty at every other pin. A part drawn with symbols has the same two columns under
   **Potentials and output voltages of the pins**.
2. Choose **Arrange…**. The box opens as the drawing of Parts: drag each pin along its edge or onto another edge, drag
   the box's edges to size it, choose **Done**, then **Save** the part
   ([The box of a part](../reference/symbol-editor.md#the-box-of-a-part)).
3. **Draw ▸ Place ▸ Device from part…** then places the part's box with one click, laid out as you drew it. On the page
   the box's edges and pins can still be dragged. When you drag an edge, the pins of each side stay centred on it with
   their spacing; the box goes no smaller than its pins need (one grid step each and one to spare at each corner), and
   no lower than its pin names need, and the status line says so. **Centre the pins** in the box's right-click menu
   centres them without a resize. The pin names of the top and bottom sides are turned a quarter, reading from bottom
   to top; those of the left and right sides are horizontal.
4. To change the box of a device already drawn, choose **Arrange box…** in its menu. Where boxes of the part are
   drawn already, Save asks first and names each box it draws anew, and **Save and change** redraws them.

## A part drawn with your own symbol

A piece's **Symbol** cell, under **On the schematic ▸ Drawn as**, offers the symbols of what the piece is; **Draw a new
symbol…** draws one for it, its pins standing on the drawing already, and **Change it for this part…** draws your copy
of the one it has. **Done** gives the piece the symbol; a device placed from the part is drawn with it. A symbol you
saved on its own offers **New part drawn with it…** under its name ([Drawing a symbol](../reference/symbol-editor.md)).

The PLC exchange with PLC software exports the stations of a configuration project; a switch or a device without a PLC
section is not in the exported file. See [Work in the PLC workspace](plc-workspace.md) for the navigators, the rack
editor and the exchange.
