## What it checks

A pressure regulator or a service unit whose set pressure changes nothing: the pressure that reaches it is lower than
the pressure it is set to, or another medium is given behind it, with another pressure. One finding per device, with the
pressure or the medium that counts behind it instead. One set to exactly the pressure that reaches it passes
that pressure on and is not named; one that is not fitted is skipped.

## Why

A regulator lowers a pressure and never raises it, and a medium given behind a regulator replaces what the regulator
makes there. The set pressure is then printed on no list, and the forces and the air consumption behind the regulator
are not those of the pressure that was typed.

## Standard

No standard: a project-hygiene rule.

## Example

A regulator between the sample's air supply, 6 bar, and its valve terminal, set to 8 bar: "-201Q1 is set to 8 bar, but
only 6 bar reaches it, so 6 bar is behind it".

## How to fix

Select the regulator and type a **Set pressure (bar)** below the pressure that reaches it, or give its supply the higher
pressure. Where a medium is given behind it, change that medium's pressure, or select the tube behind the regulator and
choose **None** as its **Medium**: the regulator's set pressure counts again.

## Waiving

Waive it for a regulator that is set higher on purpose, as a limit that the supply does not reach.
