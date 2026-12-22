## What it checks

A pressure regulator or a service unit that a pressure reaches and that has no set pressure: none typed in its
Properties, none given by its part, and no medium defined at its outlet. One finding per device, with the pressure that
is counted behind it instead. One that is not fitted is skipped.

## Why

What stands behind a regulator works at the pressure it is set to. Without that pressure ElektraWatt counts the pressure
in front of it, so the forces and the air consumption behind it are too high.

## Standard

No standard: a project-hygiene rule.

## Example

A regulator between the sample's air supply, 6 bar, and its valve terminal: "-201Q1 has no set pressure, so what is
behind it is counted at 6 bar, the pressure in front of it".

## How to fix

Select the regulator and type its **Set pressure (bar)** in Properties. A regulator that passes the full pressure on
takes that pressure as its set pressure.

## Waiving

Waive it for a regulator that is set during commissioning and whose pressure the drawing does not state.
