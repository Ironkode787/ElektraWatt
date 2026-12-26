## What it checks

The wires that take their current from a supply before any protective device: from where the supply comes in, or from the
power supply, the battery or the transformer that gives the voltage, up to the first breaker or fuse. The wires behind a
filter or a drive drawn as a box that such a supply feeds count too, also where another feeder of the box is protected.
Where nothing states the protection of that supply, their size does not answer to it. One finding per supply names the
wires. A neutral or a 0 V is not named, since its size is that of what it returns, and neither is an earth or an output of
a PLC card.

It also names a protective device that states no rated current, with the wires behind it: they take no size from it, and
no other breaker further upstream is taken in its place. One finding per device.

## Why

The program sizes a wire by the rating of what protects it. Before the first breaker of the drawing that is a fuse or a
breaker outside the project, or the power supply's own current limit, which only you know. Without it the wires keep the
size of their class, 2.5 mm² for a mains wire, also behind a fuse of 63 A.

## Standard

- IEC 60204-1:2016, 7.2.2 (supply conductors)

## Example

Place a supply, wire it to a breaker and run Check project: the rule names the wires between the two until the upstream
rating is typed. Empty the Rated current of a breaker's part in Parts: the rule names the breaker and the wires behind it.

## How to fix

Type what protects the wires, where the finding says. They then take their size from it.

- *The supply of the project*: the rated current of the protection before the supply point, in **Project properties** under
  **Supply**, at **Upstream rating**. The quick fix opens them.
- *A power supply, a battery or a transformer*: its **Output current**, in Parts under **Technical data**, or in the
  Properties of that device for it alone. The quick fix opens the row; a device without a part is given one first.
- *A second supply*, such as a UPS outside the cabinet: it has no such value. Draw the protective device that stands before
  its wires.
- *A breaker or a fuse without a rated current*: its **Rated current**, in Parts under **Technical data**, or in the
  Properties of that device for it alone. The quick fix opens the row; a device without a part is given one first.

## Waiving

This is a safety rule. Waive it only where the wires are protected in another way, such as a supply that limits its own
current; record why in the reason.
