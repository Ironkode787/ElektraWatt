## What it checks

A device without a part, a cable among them. Left out: a strip (its terminals carry the parts), a pre-assembled cable
that belongs to a device (a sensor's lead comes with the sensor), a PLC configuration device, a device without functions, and an earth connection: a device
drawn only with earth or ground symbols (protective earth, functional earth) and given no part, which stands for a
connection to earth, not for something to buy. Its row in the Devices list says "earth connection". One finding per
device; its
fingerprint holds only the device, so a waiver survives a renumber. A device supplied by others is still reported,
because the attribute that would exempt it is not built yet.

## Why

A device without a part cannot be ordered and is missing from the parts list.

## Standard

No standard: a project-hygiene rule.

## Example

In a copy of the sample project, remove the part of the lamp -102E1.

## How to fix

Open the message: the device's Properties open. Choose its part on the Part row, from the library or a part of your
own; see the how-to on choosing parts. For a lead that comes with its sensor, tick Pre-assembled on the cable instead.
There is no quick fix.

## Waiving

Waive it for a device that others supply, until EW can mark it so.
