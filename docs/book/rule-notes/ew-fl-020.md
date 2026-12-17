## What it checks

A cylinder with a speed typed whose driving valve gives a nominal flow below the flow that speed needs: the piston's
area times the speed at the compression ratio of the highest pressure that reaches it, advancing or retracting,
whichever is larger. One finding per valve below the need. It is an information: no speed is predicted, the two
figures stand side by side.

## Why

A valve that cannot pass the air a cylinder takes at its speed slows the cylinder down: the speed typed will not be
reached.

## Standard

No standard: a project-hygiene rule.

## Example

A cylinder of 63 mm moving at 500 mm/s at 6 bar needs 647 Nl/min; its valve EW-GEN-VLV-3 gives 400 l/min and is
named. A valve-terminal module whose own part gives 700 l/min for that position wins over the valve's 400, and nothing
is reported.

## How to fix

Choose a valve with a larger flow (**Replace part…**), or type a lower speed in the Actuator table or the cylinder's
**Duty** group.

## Waiving

Waive it where the speed is a wish, not a demand of the machine.
