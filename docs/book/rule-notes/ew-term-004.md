## What it checks

A bridge group of a strip that is not valid: it runs over more than one bridge shaft, one of its bridges reaches another
strip or a device that is not a terminal, or it and another group on a shaft they share reach over each other (the span
from the first terminal one joins to its last holds a terminal of the other). One finding per group with every reason.
An edit that makes a group invalid is refused; an invalid group in a file or an import is reported.

## Why

A bridge joins terminals on one shaft of one strip. It may pass a terminal between two it joins (a comb with a pin taken
out, or a jumper that reaches over), but two bridges on one shaft cannot reach over each other, and a bridge cannot
reach a device that is not a terminal of its strip.

## Standard

No standard: a project-hygiene rule.

## Example

Terminals 1 and 3 of a strip are bridged and pass terminal 2. A second bridge from 2 to 4 on the same shaft would reach
over the first: the window refuses it and names both groups.

## How to fix

Give the second bridge another shaft, take a terminal out of a bridge, or use a wire. There is no quick fix.

## Waiving

Waive it only when the bridge is a wire jumper that the documentation shows as a bridge on purpose.
