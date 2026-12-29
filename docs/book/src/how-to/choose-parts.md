# Choose parts

This guide gives a device its part, the orderable article with its manufacturer and order number, and shows where the
project's parts are listed. A device without a part is reported by the check EW-CORE-041 and is missing from the parts
list.

## What you need

- A project open for writing, with a schematic page shown.
- The starter parts that come with EW, or a library of your own.

## Give a device its part

1. Click the device on the page, for example a lamp.
2. Choose **Edit ▸ Choose part…**. Enter on the property grid's **Parts** row, or its row menu, opens the same dialog:
   a part number is not typed there.
3. The dialog lists the parts that can stand there, each with its data and width; **Show the … that cannot** lists the
   others, each with why. Type a few letters of the part, such as `lamp`, choose the part (EW-GEN-LMP-1 for the
   starter lamp) and confirm with **Choose**.

The device's **Parts** row now shows the part, and the warning EW-CORE-041 for the device disappears from the
Messages pane. **Project ▸ Parts** (`F9`) opens the part in Parts, where a part of your own is changed and a starter part is
made your own.

## Replace a device's part

1. Click the device on the page, for example the breaker -102F1 of the sample.
2. Choose **Edit ▸ Replace part…**. In Parts, **Replace** on the bar does the same for every device of the project
   that uses the open part.
3. Move through the list with the arrow keys. The right side says, for the part under the cursor, the values that
   differ, what moves on the cabinet layout or leaves its rail, the wires that change, which contacts on the pages the
   part does not have and the parts list's lines.
   Where the others on the rail would move, choose instead to take the device off the rail.
4. Confirm with **Replace**. One **Undo** takes the part and the layout back.

## Place a device with its part

When you know the part before you draw, place the device from it, so that the device has its part from the start:

1. Choose **Draw ▸ Place ▸ Device from part…** (`Shift+I`).
2. In the browser, double-click the part, for example the terminal EW-GEN-TRM-1; its row places the part's main
   function. To place another function, open the part with its arrow and double-click the function.
3. Click where the device goes on the page.

## Read the parts list

- **Output ▸ Lists ▸ Open parts list** opens the parts-list page of the project, when it has one: a project made from a
  company standard of its wizard (**Project ▸ New company standard…**), and the sample project, have one.
- **Parts** on the left rail (also **View ▸ Panels ▸ Navigators ▸ Parts**) lists the parts the project uses with their
  devices, in any project; **Open Parts** at its head goes to the Parts place, where parts are made, changed and kept.

The part data comes from the library: [Edit part](../reference/window/dialogs.md#edit-part) changes the project's
copy, and the [glossary](../reference/glossary.md#part) relates EW's part to EPLAN's article and QElectroTech's
manufacturer reference.

## The workshop stock

The workshop stock is the list of wire, ferrule, marker and cable gland parts your shop keeps, in the order you prefer
them. A wire takes the first wire part of its size and colour, a wire end the first ferrule that fits it, a label the
first marker made for it, a cable that leaves the cabinet the first gland that seals it; the workshop lists count them
from the wires.

Open it with **Project ▸ Edit stock…**, with Open in Parts on the Stock row of the project's Properties (under
Workshop), or in Parts with
**Workshop stock** beside the scopes: the list shows the stock as it is, every kind in its order under a heading that
says the rule ("Ferrules · the first that fits"), whatever the list showed before. The stock is changed there:

- **Add…** under a kind lists your parts and the starter parts of that kind that the stock does not hold, yours first;
  the one you choose stands first of its kind, because you add a part when you prefer it. To keep your wire, your
  ferrule and your marker before the generic ones, add each under its kind.
- The arrows at the right of a row move it up or down among its kind; its cross takes it out. A row can also be
  dragged to another place among its kind, and a click on it opens its part.

Each change is one step, which **Undo** takes back. A part's own sheet says the same: a part of the stock where it
stands ("number 1 of the 13 of its kind"), with **Up**, **Down** and **Take out**; a wire, ferrule, lug, marker or gland
not in it, with **Add to the stock** and where that puts it. **Add the generic stock** (also Project ▸ Add the generic
stock) adds the starter's wires, ferrules, lugs, markers and glands the stock lacks, after its own parts; its tooltip
names the sizes of the wires. For a thicker wire, make a part of your own and add it under Wires.

**Use this stock for new projects** keeps the stock, in its order, for every project you make next; until you use it
a new project starts with the starter's generic wires, ferrules, lugs, markers and glands; a project made
before keeps its own stock. **Cut to**, what the cut list rounds
every rail, duct, cable and tube up to, is a row of the project's Properties under Workshop; empty, it is 5 mm.
