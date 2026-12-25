## What it checks

The wires that take their current from a supply before any protective device: from where the supply comes in up to the first
breaker or fuse. Where the project states no protection of that supply, their size answers to no rating. One finding per
supply names the wires. A neutral or a 0 V is not named, since its size is that of what it returns, and an earth neither.

## Why

The program sizes a wire by the rating of what protects it. Before the first breaker of the drawing that is a fuse or a
breaker outside the project, which only you know. Without it the wires keep the size of their class, 2.5 mm² for a mains
wire, also behind a fuse of 63 A.

## Standard

- IEC 60204-1:2016, 7.2.2 (supply conductors)

## Example

Place a supply, wire it to a breaker and run Check project: the rule names the wires between the two until the upstream
rating is typed.

## How to fix

Type the rated current of the protection before the supply point in **Project properties**, under **Supply**, at **Upstream
rating**; the quick fix opens them. The wires then take their size from it. A second supply, such as a UPS, has no such
value: draw the protective device that stands before its wires.

## Waiving

This is a safety rule. Waive it only where the wires are protected in another way, such as a supply that limits its own
current; record why in the reason.
