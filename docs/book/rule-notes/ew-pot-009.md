## What it checks

A connection of a placed device that has no wire. Left out: interruption points, terminal connection points, unplaced
functions, non-physical and optional connection points, and connection points of another discipline (fluid ports are
EW-FL-001's). A connection joined by a bridge, a rail or a declared link counts as connected, and so does the pin of
a PLC input a cylinder sensor is plugged into, and the second clamp of a point that has a wire on its first (+2 of a
supply that is wired at +1). A connection marked not used is reported at info. Each function is checked on the first page it is drawn on.

## Why

An open pin is often a wire that was forgotten. Marking the pin unused records that it is open on purpose, which a
reviewer can then see.

## Standard

No standard: a project-hygiene rule.

## Example

In a copy of the sample project, delete the wire from the 0 V terminal to the lamp -102E1: its pin X2 is then open.

## How to fix

Open the message: its page opens with the device selected. Draw a wire to the connection, or right-click it and choose
Mark not used when it stays free on purpose; the quick fix marks it. Where an interruption point or a supply mark
stands right beside the pin without joining it (within 6 mm), the message says so and its quick fix joins the two
instead.

## Waiving

Prefer marking the pin unused over a waiver; waive it only where the pin cannot be marked, and say why.
