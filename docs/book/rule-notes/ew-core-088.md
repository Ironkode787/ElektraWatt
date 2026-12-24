## What it checks

A wire, a tube, a potential, a medium, an earth connection or a PLC channel at a pin that the piece of its device does
not have.

## Why

Such an end is in no net: the lists and the wire numbers read as if nothing were attached there. The program makes none
itself, as no change of a part takes a pin that is in use. It is found in a project made with an earlier version, where
a piece that names no pin stood with all the pins of its part, and in a project whose files were changed outside the
program.

## Standard

No standard: a project-hygiene rule.

## Example

A project made with an earlier version: a relay whose coil names no pin beside contacts 13, 14 and 23, 24, with a wire
at the coil's pin 23.

## How to fix

Take off what is attached, and draw it again on a pin of the piece. There is no quick fix, as the program cannot know
which pin was meant.

## Waiving

Do not waive it: move the end to a pin.
