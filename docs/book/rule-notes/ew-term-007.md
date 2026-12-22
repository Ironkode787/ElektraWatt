## What it checks

A terminal with a wire that goes to the field while it lies on the terminal's cabinet side, and with no wire on the side
that wire asks for. A wire goes to the field when its other end stands in another location than the strip, or on the
machine (a cylinder, a sensor on it), is an external point, or is a core of a cable. A wire whose other end tells nothing
is not counted. Where the other end has no location, the terminal is compared with the strip's other terminals: a wire
to a motor lies wrong when most of the motor's other wires lie on the field side. One finding per strip, with its terminals in strip order.

## Why

The terminal diagram, the terminal strip's labels and the wiring in the workshop all read one side of a strip as the
cabinet's and the other as the field's. A terminal turned the other way has the field's wire where the panel builder
lands the cabinet's.

## Standard

No standard: a project-hygiene rule.

## Example

In a copy of the sample project, wire a motor on a cabinet's page to three terminals, then give the motor the location
+FLD.

## How to fix

The quick fix Swap sides exchanges the two sides of the terminals; the wires stay where they are drawn. Where every
terminal with a wire to the field lies that way, the quick fix sets the strip's Field side instead, which moves no wire.
A terminal drawn in a strip segment is not swapped: exchange its wires there.

## Waiving

Waive it for a strip that is wired from the other side on purpose.
