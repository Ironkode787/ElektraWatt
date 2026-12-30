# Add an auxiliary block to a device

This guide adds a part to a device that has its own already: an auxiliary contact block on a main switch, a second
block on a contactor. The block becomes an **added part** of the device: the device keeps its main function, its part
and its tag, the parts list counts the block on the device, and the block's contacts print the device's tag.

## What you need

- A project open for writing, with a schematic page shown.
- The device, for example a main switch -Q1, and the block's part: a starter part, or one of your own made in Parts
  ([Make your own parts](own-parts.md)).

## From the device

1. Right-click the device on the page and choose **Add part…** (also on the **Parts** row of Properties, and in the
   Devices navigator). The dialog is headed "Add a part to -Q1".
2. Type a few letters of the block's part and move to it. The right side says what follows: "-Q1 keeps EW-GEN-SW-3.
   AUX-N is added; its NO contact waits to be placed. Pins 1 and 2 are named 1.1 and 1.2."
3. Choose **Add**. The toast says the block is a part of -Q1 now, with **Place contact**, which floats one of the
   block's contacts for a click, and **Undo**.

## From a placed contact

1. Place the contact from the block's part on the page, as its own device for now.
2. Select it and press **J** (or right-click ▸ **Join device…**). The list's note says beforehand what goes along:
   "-S2 and its part AUX-N become part of the device you choose."
3. Type the device's tag, for example `q1`, and press **Enter**. The contact prints -Q1's tag; the block is an added
   part of -Q1; its device -S2 is gone. A contact of a contactor that has its coil drawn elsewhere moves alone, and
   the note says so.

Selecting the switch and joining it onto the contact's device loses nothing either: the switch's part becomes an
added part of that device, and the note names it before you go on. Undo takes it back.

## From the part

In Parts, right-click the block's part and choose **Add to a device…**, then the device in the list and **Enter**.

## The pins' names

Where a block brings a pin name the device prints already, the block's pins are named in the same step: contact
numbers move to the next free tens (13-14 becomes 23-24), other names take a number in front (1 and 2 become 1.1 and
1.2; a second block 2.1 and 2.2). The names stay when another part is added later, and when you replace the block by
one with the same pins. Where the device's own part or another block brings these numbers itself, the contact is
numbered on again, and the message says so. When you change the block's pins in Parts, the contact takes the new
names, and the message says so. To give a pin another name, right-click it ▸ **Rename connection point…**, or type
it in Properties ▸ **Connection points**; a name you give is never changed by a later block, nor by replacing or
updating the part, while the part has that pin.

## Take a block off

Right-click the block's row under **Parts** in Properties and choose **Remove part**. Its contacts that are neither
drawn nor wired go with it; a contact that is drawn or wired keeps the block, and the message says which symbol to
delete first.

When you replace the device's own part with **Replace part…**, the block stays on the device unless you tick **Take
off** on its row under **Added parts**: the right side says why it stands as it does, and the box starts ticked when
the device's old part names the block under **Related parts** and the new part does not. The sentence at the top of
the right side counts everything the change does. The new part and the block's removal are one step, which one Undo
takes back.

**Replace part…** on the device's own part offers a block of another kind as **Add it to -Q1 instead**, so a block is
added, never put in the switch's place by mistake.
