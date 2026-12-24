## What it checks

A device with functions none of which is drawn on any page in the schematic: every representation counts except panel
fronts, contact images and strip segments, and a graphic counts. Terminals, strips and devices without functions are
left out. A device with a part notes that the parts list still counts it. A warning online and an error in release
mode.

A cable is judged by its cores alone, drawn or not: it is reported when no wire is on any of its cores and it carries no
bus line. The parts list and the cable list still count it.

## Why

A device that the schematic does not show is either left over from a deletion or still to be drawn. Either way the
parts list counts something nobody can find on a page. A cable that connects nothing is ordered and pulled for nothing,
or its cores are still to be connected.

## Standard

No standard: a project-hygiene rule.

## Example

In a new project, place a device and delete its only symbol while the device keeps another role.

Delete the wires on the cores of a cable: the cable stays in the lists and is reported.

## How to fix

Open the message: the device's Properties open. Place the device from the Devices list (drag it onto a page), or delete
it there when it is not needed. For a cable, put wires on its cores (Draw ▸ Connect ▸ Connect cores…), or delete it.
There is no quick fix.

## Waiving

Do not waive it for a release; the device must be drawn or removed. A spare cable that is pulled and not connected may be
waived, with that as the reason.
