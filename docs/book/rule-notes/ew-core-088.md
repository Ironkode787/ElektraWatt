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

Choose the quick fix **Take it off**, and draw the wire or the tube, or set the potential, again on a pin of the piece.
The program cannot know which pin was meant. Take a medium or a channel off its pin under **Fluid** or **PLC**.

## Waiving

Do not waive it: move the end to a pin.
