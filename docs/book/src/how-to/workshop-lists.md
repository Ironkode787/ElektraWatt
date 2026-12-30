# Print the workshop's lists

The workshop builds the cabinet from five lists beside the drawings: the wire list, the fitter's sheet; the assembly
lists, where every device goes and how each terminal strip is mounted; the cut list of rails, ducts, cables, wires and tubes; the consumables to order; and,
after a release, the rework list. Each is made from the project and follows it when it changes: you type nothing into
a list.

You need a checked schematic. None of the lists needs a panel layout, but without one a wire has a length only where
one is typed, the assembly list names no rail and the cut list holds no rails or ducts
([Route the cabinet's wires](route-wires.md) gives the wires their lengths). The commands are in the Workshop group of
the Output tab.

## The wire list

1. Choose **Output ▸ Workshop ▸ Open wire list**. The first page of the project's wire list opens (907 on the sample)
   with a few lines on how to read the papers: what the length holds, what a marker says, which side of a terminal is
   the field, where each label goes and in which order to work. Then each wire on two lines, its From end above its
   To end: its number, colour, size and length, and for each end its device or terminal with its pin or clamp, what
   goes on it (such as "ferrule 1.5, black collar", or "twin 2.5, blue collar · 101.6" where two wires share a twin ferrule), that
   ferrule's part, the strip length and the marker. A device in the door prints "(door)" after its tag, a cable's core
   prints its cable and core (such as "-101W1 BN") and "cable" for its length, and a wire without a length prints "—".
   A wire that goes to a device set Not fitted prints "not laid", or "not connected" for a core of a cable that is
   fitted. Do not make it.
2. To print the engineering columns as well, choose **Output ▸ List columns…** on the list's page and tick them:
   Potential, Source, Via, Wire part and Length from. A list with columns of its own prints each wire on one line.
3. A project without a wire list opens **Report block…** on the wire list instead; **Create** makes it.

## The assembly lists, the cut list and the consumables

4. Choose **Output ▸ Workshop ▸ Open assembly lists**. The mounting plate comes first, with where it sits in its
   enclosure ("X 40–560, Y 40–760", from the enclosure's corner the hole table measures from). Each rail follows with a line that says where it lies and
   which end its positions are measured from, such as "Rail 1 · Mounting plate, page 902 · cut to 470 mm · its centre
   line at Y 580 mm, from X 25 to 495 mm, measured from the bottom-left corner · positions from its left end", then
   everything on it in the order the fitter mounts it, each device with its part, its width and where it stands
   ("48.2–102.2"), the gaps between them, and each strip as one row. The strips on that rail follow, each with a line
   that says where it goes and how long it is, such as "-X1011 · on rail 1 from 0 to 48.2 mm · rail cut to 470 mm · 5
   terminals · 48.2 mm with its end brackets", then every item in mounting order: end bracket, terminals with their
   part, colour and marker, end plate, end bracket; then its bridges. A device in the door or on the plate without a
   rail is listed under its surface with its centre ("X 270, Y 480", measured as the hole table measures) and the hole
   it sits in ("in hole H3"); each duct, before them, with where it lies, how wide it stands on the plate and how high,
   and the holes it is fixed in. A device that mounts on another, such as a silencer on the end of its tube, is listed
   under "Mounted on another device" with what it stands on; a device the layout does not place yet is listed last
   with "place missing".
5. Choose **Output ▸ Workshop ▸ Open cut list**. Under Rails, Ducts, Cables, Wires and Tubes it lists each piece to cut
   on a row of its own, with its part or its size and colour, what it is for (a wire by its number; a tube by its line
   tag, else its two ends, as its markers name it), from where to where a wire, a cable or a tube runs, the piece
   length and the total; the pieces of one part and length stand together, to cut in one go. A duct that another duct
   crosses is listed by the pieces it is cut into, and its cover too. Each piece is rounded up to **Cut to** (5 mm
   unless the project sets another); a wire is as long as the wire list says.
6. Choose **Output ▸ Workshop ▸ Open consumables**: the metres of each wire, the ferrules and lugs per part, and the
   markers per label set, to order beside the parts list.
7. The wire parts, the ferrules, the markers and the glands these lists name come from the **workshop stock**, the
   parts your shop keeps, in the order you prefer them. Choose **Project ▸ Edit stock…**: Parts opens on the
   project's stock, kind by kind, where **Add…** under a kind adds a part and a row's arrows and cross move it or take
   it out. How, and how to keep the stock for new projects, is in
   [Choose parts](choose-parts.md#the-workshop-stock).
8. The rows of the workshop settings are under **Output ▸ Workshop ▸ Workshop settings**: Cut to, Marker text,
   Ferrules, Two wires in one clamp and the others. A change shows in the lists at once.

## The rework list after a release

9. After a release, a change to the project is work in the built cabinet. Choose **Output ▸ Workshop ▸ Rework
   list…**. It compares the project as it is now with the newest release whose archive is in the folder beside the
   project; **Compare with** chooses another release, and **Archive file…** an archive
   file: a release's, or the project archive you made with **Export .ewz…** before a change that needs no release.
10. The first lines count the work of each step in the order a fitter does it, then the rows stand under those
    steps: 1. Drill and mount, 2. Pull, take out and exchange, 3. Move and re-make ends, 4. Add and replace, 5. Mark
    and set. A row
    is one thing the fitter does (Mount device, Pull, Move end, Re-make end, Check length, Replace, Add, Re-mark and the
    others) with what changes. A wire you deleted and drew to another pin is one row, Move end, that names the end
    that stays, the pin it leaves and the pin it goes to, and whether it keeps its ferrule and its marker; where the
    wire is too short for its new way, it is a Replace that says by how much. Drawn again between the same two pins, it
    gets its old number back, and once Route has laid it again it has no row. Mount device and Remove device say where
    the device goes or stood, in the words of the assembly lists. A row that follows from another change says why under
    **Reason**, such as "101.16 at -101G1:+1, in the same twin ferrule, changed size", or "no wire part in the workshop
    stock matches 4 mm² DBU. The lists show no part for it." A device with the same tag and another part is a row,
    Replace device, with a row Take off and connect again for each wire end that stays on it. A contact block that got
    another part is a Change parts row, with the same rows for the wires on its contacts. The tubes have their
    rows as the wires do: Add tube, Pull tube, Replace tube, and Re-mark for a tube with another number. A tube you
    deleted and drew again between the same two connection points, or from a tee to the same one, on the same page
    has its number of the released revision back. Move device
    names a device that goes to another location or, for a sensor, to another cylinder or another place on its own; Move
    plug, Plug in and Unplug name the input of a sensor's plug, and Change core the core a wire leaves and the one it
    goes to.

    The cabinet itself has its rows too. Make holes gives each new hole with its size and its place on the plate, the
    door or the side; Close hole names a hole in a door or a side that nothing stands in any more. Mount, Move, Replace
    and Take out are a rail or a duct, with its place and the length it is cut to. Move device says where a device stood
    and where it goes, and Slide how far the devices on a rail move along it; a part with a place of its own, such as a
    door handle, is named with its place. A new terminal strip is one row, Mount device, with its place, its terminals
    and its end brackets; Move terminal and Add terminal name the terminal it comes after. Check length asks whether a
    wire, a cable or a tube still reaches where a device it ends at moved further than your shop's **Reserve per end**,
    or, for a wire that Route laid, where the duct it lay in no longer runs within that distance or the hinge it crossed
    moved further. Smaller moves count together where they pull it apart by more than both its reserves. Where its new
    length is known and too long, the row is a Replace. A rail or a duct that got longer, shorter or wider gives no
    such row while the wires still lie where they lay. Check setting names a value to set on a device, such as a set
    pressure or a bus address, before and after. A hole that only got another number is no work and has no row.

    Work the list from top to bottom. Where something still stands on the spot, **Reason** says what to take off first,
    such as "-104E2 is still there. Take it off first."

    The line under the rows, which the exports have too, says what the list does not compare: "Not on this list, so see
    the drawings: …". That includes a cable, a tube or a wire that Route has not laid, where a duct moved or went: the
    project does not know which duct it lies in. The line also names a cabinet or a door that the release has no layout
    of: look at its page yourself.
11. **Export…** writes the rework list as an Excel file or a CSV; the Excel file prints landscape, one page wide.
    **Labels for these changes…** opens Labels… on the labels of the change: those of what goes in new or is replaced,
    every label whose text changed, and, where your shop sets a label beside each device, the one for its new place. An end
    only re-made or moved keeps its marker. A project without a release says "This project has no released revision yet
    for the rework list to compare with. Release it on the Check tab, or choose an archive file."

## Order what a job takes

12. Choose **Output ▸ Lists ▸ Open order list** (on the Output tab **Order list**, beside **Parts list**). A project
    without one opens **Report block…** on the order list; **Create** makes it on the next free page, and the command
    opens that page from then on. The sample's order list is on page 915.
    The list holds every part of the job once, numbered through: the parts of the parts list under a heading per kind
    of part (Devices, Terminals, Rails …), then Wire, Ferrules and lugs, and Markers. Its columns are Pos, Qty, Unit,
    Order number, Manufacturer, Part number, Description and Counted from; its file (**Export list…**) adds Category,
    the heading each row stands under, so that the rows sort and filter by it.
13. **Counted from** says why a quantity is what it is, such as "with EW-GEN-TRM-1, per rail group: 4 strips + 4
    groups" for the end brackets or "2 rails, lengths summed", so you need not open a part to trust a number.
14. A part's **Order number** is typed in Parts, under Identity. The generic starter parts have none: their cell stays
    empty and they are ordered by their part number, which the toast of **Order list** counts. Click an Order number
    cell to open its part at that field; a starter part is not changed there: choose **Make my own from it**, type the number
    and save, and the list prints it.
15. The parts list and the consumables offer the same columns: open the list's page, choose **Output ▸ List
    columns…** and tick Order number, Type, GTIN or Counted from. The line under the table says what the column under
    the pointer holds and how many rows lack it; the choice is kept with that list, and the lists of a company standard
    give every new project theirs.

## Print the lists, or hand them over as files

16. To print a list, choose **Output ▸ Print…**, set **Range** to **Pages** and type the list's folios, such as
    `907-907.5`; or open the list's page and choose **Current page**. **Export PDF…** asks the same **Range**: every
    page by default, or the current page, the pages you selected in the page list, sections or the pages you type;
    **Export…** then asks for the file.
17. To hand one list over as a file, open its page and choose **Output ▸ Workshop ▸ Export list…** (also in the menu of
    the list's page). It writes the columns the page prints, one row per wire, as an Excel file in the project's
    language, or, for a file name that ends in `.csv`, a CSV with English headings for a program. A size or a length is
    a number under a heading that carries its unit, such as "Length mm". The package holds every workshop list as such
    an Excel file
    ([Export the labels, the drilling drawings and the package](workshop-package.md)), and on the command line
    `ew export wires` and `ew export report` write one list
    ([Use the command line on the sample project](headless-workflow.md)).

What each command does is in the [command bar reference](../reference/window/command-bar.md#output).
