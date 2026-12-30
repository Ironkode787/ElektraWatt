# Draw a panel layout

A panel layout page shows an enclosure's mounting plate to scale, with its rails, its wiring ducts and the devices
placed on them. The devices are the project's own: a device of the schematic is placed once, and the panel layout,
the parts list and the enclosure legend read it from there.

## Make the page

1. Choose **Page ▸ New page…**, set **Type** to Panel layout, give the page a title such as "Panel layout", and
   choose **Create**. The page opens empty and names its first step: start with an enclosure.

## Add the enclosure

2. Choose **Enclosure** in the Draw tab's Layout group (also **Project ▸ Setup ▸ Enclosure…**). An enclosure
   belongs to a location (`+CAB1`), the cabinet. The dialog proposes the page's location, else the one most devices on
   the wiring pages have, but never one a supply comes from (`+Supply`). In a project with no other location it proposes
   **New location**, the first choice of the Location list, with a code such as `CAB1` that you can change. Where the
   project has a location that no device has yet, choose it yourself. It proposes the first enclosure part of the project or of an installed library, such as
   "Wall enclosure 600 × 800 × 250 mm"; choose others from the lists if you like, then **Create**.
   The page now shows the enclosure and its mounting plate, centred on the whole sheet at the scale that fits it, and
   the layout gets its legend: a list page right after the layout page (902.1 after 902) with the number, tag,
   quantity, part number and description of each item, which runs on over as many pages as it needs. Each device
   shows its tag where the tag fits inside it, and a numbered balloon where it does not (a terminal, a small part).
   A new location, the enclosure, and the plate on the page with its legend page are three steps of Undo. Another
   plate goes on the page through the page's **Surface** row in Properties, or **Mounting plate…** in the menu of
   Enclosure's arrow or the command search, which opens that row whatever Properties showed.

   The dialog says on which page the enclosure is drawn. A page that shows a surface of a cabinet already keeps it:
   there, as on a page that is not a panel layout page, the button reads **Create and draw on a new panel layout page**
   (or **Draw … on a new panel layout page**) and makes the panel layout page the dialog names. **Create only** beside
   it makes the enclosure without drawing it.

   A location that has its enclosure already (made from another page) is not made twice: with that location
   chosen, the dialog says which part the enclosure has and offers no other, and its button reads **Draw -UC1 of
   +CAB1 on this page** and puts its mounting plate on the page as it is. Where the page shows that enclosure already,
   the dialog says so and there is nothing to create. To give it another cabinet, such as one of
   your own, choose **Change its cabinet…** there (or **Choose…** on the **Part** row of -UC1 in Properties): the card
   gives the cabinet's size before and after, says which surfaces change size and what would no longer fit, and names
   a door the new cabinet has none for (it keeps its size and place) and a mounting plate it does not replace (it
   keeps its size and place, and the card says how far it then stands past a side of the new cabinet), and **Apply**
   changes the cabinet, its mounting plate and its surfaces in one step.

   A cabinet keeps the size it was set with: saving its part in Parts with other sizes leaves it as it is, and the
   **Cabinet** row of -UC1 in Properties then says that its part gives other sizes now. Its **Change its cabinet…**
   gives the cabinet those sizes, through the same card.

## Rails and ducts

3. Choose **Draw ▸ Layout ▸ Rail** and click the rail's start and end on the plate (a rail runs across or up and
   down); the tool's card offers the rail part and the grid step. Draw as many rails as the cabinet needs.
4. Choose **Draw ▸ Layout ▸ Duct** and click a duct's first point and each next point; a double click or `Enter`
   finishes it (`Esc` cancels it). The card asks for a duct's size when its part gives none.

## Place the devices

5. Show **View ▸ Panels ▸ Navigators ▸ Unplaced devices**. It lists the devices of the page's location that have no
   place yet. A device without a location is not listed: give it the location in Properties, under Structure, or
   give many at once: in the Devices list, mark their rows (or their group "(none)"), right-click and choose
   **Location…**. On the layout page itself **Set location…** lists the devices of the wiring pages without a
   location, the cabinet's ticked for the cabinet's location and those of the field for any other: a guess, so look the
   ticks over. In both forms **New location**, last in the list, makes the location whose code you type under it.
   A wiring page without a location of its own shows that of the one cabinet whose devices it draws: the cabinet's tags
   stay short there, its title block names the cabinet, and only the field's devices print their location.
6. Drag a device from the list onto a rail, or select its row, press `Enter` and click the place. On a rail it
   snaps to its neighbour, the rail's ends or the plate grid; a device mounted by screws goes on the plate. To take a
   device off again, right-click it and choose **Take off the plate** (on a door's page **Take off the door**), or
   press `Delete`: the device stays in the project and waits in Unplaced devices, as the toast says. Several things of
   one face (devices, cable glands, holes, rails, ducts) selected with a band move together: the arrow keys and a drag
   move them all, or none with the reason in the bar, and Properties gives a Centre X or Centre Y typed once to every
   one of them, so a row is made by typing one Centre Y. `Tab` and `Shift+Tab` go from thing to thing, row by row.
7. To place by keys alone: with nothing selected, the HUD counts what waits for the face ("3 still to place on this
   door") beside **Place next**. Press `I`: the first device that waits floats on the page, Unplaced devices shows its
   row, and the card above the page holds its **Centre X** and **Centre Y** (on a rail its **Position**) with the corner
   they count from. Type the Centre X (the first digit goes into the field), `Tab`, the Centre Y, and press `Enter`: it
   is placed there, and the status line says where and how many still wait. In a field `Tab` goes to the next measure,
   as the HUD says; on the page `Tab` takes the next waiting device instead, `Shift+Tab` the one before, and the arrow
   keys move it by the grid step. From the list, `F6` reaches Unplaced devices: `Down` to a row and `Enter` floats it
   the same way.
8. To fill a rail at once, select the rail and choose **Draw ▸ Layout ▸ Auto-fill rail…**: it lists the cabinet's
   unplaced devices and the devices without a location, each with a tick. The devices you marked in the list start
   ticked, else the cabinet's whose part mounts on a rail. A device that does not go on a rail is greyed and says why; for a
   part of your own that does not say what it mounts on, set **Mounts on** in Parts. Untick what stands in the field and
   choose **Fill**: the ticked
   devices are placed in the order of the schematic or of their tags, a ticked device without a location takes the
   cabinet's (one step of Undo), and a toast says what did not fit. When there is nothing to place, the dialog says
   why.

## Accessories on a strip

A strip's end brackets come from its rail, one at each end of a run of strips, so you never add one by hand. Their
part is chosen on an **End bracket** row of the Terminal strips table (**Edit ▸ Strip editor**): type its number in
the Part cell, or right-click the row and choose **Replace part…**. **Leave off** leaves them out for this strip,
**Take again** counts them again. An end bracket of your own (made in Parts from **End bracket or accessory**) is
chosen there too.

To add an end plate, a partition plate, a cover or a marker carrier, select the terminal it follows and choose
**Edit ▸ Add accessory…**: the form asks **What**, **Part** (the parts known as that kind first) and **Where**. The
piece stands after that terminal, makes the strip as much longer as it is wide (what stands after the strip on the
rail moves along) and is counted in the parts list, the assembly list and the legend. Right-click its row to replace
its part, move it past one terminal or take it off. A strip's **Accessories** row in Properties says what it carries;
click it to see the rows.

## Labels and the legend

9. The page's right-click menu (**Labels: Tags**, **Labels: Item numbers**, **Labels: Both**, **Labels: Tags or
   numbers**) and, with nothing selected, the page's **Labels** row in Properties choose what each device shows: its
   tag, its item number in a balloon, both, or its tag where it fits and its balloon where it does not (what a new
   layout shows). The legend lists every item whatever the labels show. A legend added while the devices show their
   tags offers **Show item numbers**. Labels that would run into each other move apart, above and below the row, with a
   line to their device. On the cabinet's own layout the tags leave out the cabinet's location. A device set
   **Not fitted** stays in its place on the panel layout page (and in its DXF export) as a thin dashed ghost with its
   tag in brackets, so you see the reserved space without building it.
10. A layout without a legend gets one through **Add legend** in the page's right-click menu (also **Page ▸ Order ▸
   Add legend**): in the free space beside the layout where every row and every text fits there whole, one table as
   wide as its block and as long as its rows; otherwise, as a toast says, on its own page after the layout page. Click
   a legend beside the layout to select it, drag it to move it, and drag one of its corners to make it wider or
   narrower. **Move the legend to its own page** in its right-click menu (also **Page ▸ Order**) makes such a legend,
   or one of a project made before, the layout's legend page, in one step of Undo. The legend page's columns and
   caption are chosen as any list's: **Output ▸ List columns…** on its page.
11. **Follow reference** (`F`) over a device, its tag or its balloon, or with the device selected, goes to its row on
    the legend page; a click on a row's tag goes back to the device on the layout, in an exported PDF too.
12. A label or balloon can be dragged on its own: one beside its device at once, one on its device once the device is
    selected (the label then shows a dashed box with a handle). Its line follows it to the device.
    **Reset label position** in the device's right-click menu puts it back; **Reset label positions** in the page's
    right-click menu puts every label of the page back.

## Move a cabinet to another location

13. Right-click the cabinet's location in Project structure, its layout page in Pages or the layout page itself, and
    choose **Move layout to another location…** (also in **Enclosure**'s menu, or type "move cabinet" in the command
    search). Under **To**, choose a location without a layout of its own, or **New location** and type its code: the
    new location is made beside the old one.
14. Before anything changes, the card lists the sections, pages and devices that move, and under **Changes in print** the pages whose title block prints the new location, the devices whose tag prints it, and whether the
    old location is left empty. **Apply** moves the whole cabinet in one step of Undo; the placements keep their places.
    An empty old location stays until you delete it on its row; **Merge into…** on its row instead moves what it holds
    into another location and deletes it, after a card that says so.
15. To move only some devices, select them on the layout page and choose **Move to location…** in their right-click
    menu. Their placements stay; the check then names them (Location mismatch) and offers its fixes.

The tools are described one by one in the [tool reference](../reference/window/tools.md): Place device, Rail and
Duct. The door, the other surfaces, their holes and the cable glands are in
[Place devices in the door, and make holes and cable glands](cabinet-surfaces.md); the wires' ways and lengths in
[Route the cabinet's wires and give them their lengths](route-wires.md).
