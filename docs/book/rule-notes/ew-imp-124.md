## What it checks

An element that came in with a QElectroTech file, keeps the drawing it came with, and has a part since that prints
other pins than the numbers in that drawing: the page reads 11, 12 and 14 where the wire list, the cable list and the
part print 9, 1 and 5. The wires are right in both: 11 is the common pin of the contact, and 9 is what the maker prints
at it.

It is reported as long as it is so, unlike the other EW-IMP rules, which read what an import recorded. Left out: a
device drawn in EW, whose symbol prints the pins of its part; a drawing that shows no numbers, or the same ones; and a
pin whose name you typed yourself.

## Why

Whoever wires the cabinet reads the drawing beside the wire list. Where they name one pin by two numbers, he has to
know which one is on the device.

## Standard

No standard: a project-hygiene rule.

## Example

Import a QElectroTech project with a changeover contact drawn with 11, 12 and 14, and choose for its relay a part whose
contact has the pins 9, 1 and 5.

## How to fix

Right-click the symbol, choose Change symbol… and take a symbol that prints the pins of its part. The wires stay on
their pins. If the wires then cross in the symbol, mirror it top to bottom. There is no quick fix.

## Waiving

Waive the finding where the drawing has to stay as it was, and say so in the waiver.
