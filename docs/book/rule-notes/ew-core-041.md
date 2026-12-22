## What it checks

A device without a part, a cable and a valve terminal's blanking plate among them. Left out: a strip (its terminals carry
the parts), a pre-assembled cable that belongs to a device (a sensor's lead comes with the sensor), a PLC configuration
device, any other device without functions, and an earth connection: a device drawn only with earth or ground symbols
(protective earth, functional earth) and given no part, which stands for a connection to earth, not for something to buy.
Its row in the Devices list says "earth connection". One finding per device; its fingerprint holds only the device, so a
waiver survives a renumber. A device supplied by others is still reported, because the attribute that would exempt it is
not built yet. The plugs of closed ports without a part are EW-FL-027's.

## Why

A device without a part cannot be ordered and is missing from the parts list.

## Standard

No standard: a project-hygiene rule.

## Example

In a copy of the sample project, remove the part of the lamp -102E1.

## How to fix

Open the message: the device's Properties open. Choose its part on the Part row, from the library or a part of your
own; see the how-to on choosing parts.

A cable whose cores all end at one device, such as a sensor, may be that device's own lead. The message then names the
device and both ways out: choose the cable's part, or, if the cable comes with the device, tick **Pre-assembled**. The
parts list then leaves the cable to the device it comes with. The quick fix **Open the cable…** opens the Cable form on
its cores, where the tick stands under Length. No other finding of this rule has a quick fix.

## Waiving

Waive it for a device that others supply, until EW can mark it so.
