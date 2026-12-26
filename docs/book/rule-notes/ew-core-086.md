## What it checks

Where a check cannot judge because the project lacks a datum, it says so as an info, with the checks that did not
judge and what to do:

- **A location**, in a project that has one: each page without a location whose devices take theirs from it, naming
  those devices, and each other device without a location. A terminal takes its strip's location and a device of a
  parent its parent's, so neither is named for itself; a cable, an earth connection and a device with neither a symbol
  nor a part are not named.
- **A voltage**: the potentials that come in at a supply point, are made by a power supply or are switched by an output
  of a PLC card and have no voltage, in one finding for the project that names the first three. A return (N, 0 V, PE)
  needs none.

## Why

A check that has nothing to judge reports nothing, which looks like a clean result. A device without a location is in
no cabinet: no layout holds it, and Unplaced device never reports it. A potential without a voltage is compared with
no voltage, so a coil of the wrong voltage goes unsaid.

## Standard

No standard: a project-hygiene rule.

## Example

In a copy of the sample project, make a new page without a location, place a breaker on it, and run Check.

## How to fix

Give the page a location in its Properties; a device takes its page's. Give a device a location of its own in its
Properties, or many at once with Location… in the Devices list. Type the voltage of a potential at
Voltage in its Properties: Show opens the first one. For the outputs of a PLC card, say it once in Parts, at Gives of
the card's pins. There is no quick fix.

## Waiving

Waive it for a page whose devices are deliberately in no location, or for a project that states no voltages.
