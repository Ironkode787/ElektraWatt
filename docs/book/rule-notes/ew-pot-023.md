## What it checks

A protective device (a breaker, a fuse) or a source (a power supply, a transformer) that has a wire and that no supply
reaches. One finding for the project names the first of them and counts the others.

## Why

The program sizes a wire by the rating of the protective device upstream of it, and it knows what is upstream only from
where the supply comes in. Without a supply the wires keep the profile's default size and colour, and no rule judges the
voltage there.

## Standard

No standard: a project-hygiene rule.

## Example

In a new project, place a breaker and draw a wire from it to a terminal, without a supply. The rule names the breaker
until the supply is placed.

## How to fix

Say what comes in: select the terminals that feed the device and choose Supply comes in here… in their menu, or place the
supply with Draw ▸ Supply…. The quick fix opens the same form on those terminals.

## Waiving

Waive it for a drawing that shows a part of an installation on purpose and leaves out where its supply comes in.
