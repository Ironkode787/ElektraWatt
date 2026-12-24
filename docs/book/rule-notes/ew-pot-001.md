## What it checks

Two definitions or member roles of one potential that disagree on type, voltage, environment or circuit class, and a
pass-through function (a contact, a fuse) that joins two potentials whose types or voltages do not accept each other. One finding per potential for
its attribute conflicts, naming the definitions and connection points in their printed form, and one per pass-through
pair. When 0 V and PE meet in one potential, the finding offers the quick fix "Declare 0 V–PE bond (PELV)"; without a
wire to carry the bond, its message asks you to declare the bond yourself.

Some roles accept each other and are no conflict, on one wire or through a breaker or a contact: an L pin (a single-phase input) on any one phase L1, L2 or L3; an FE
pin on PE or PEN (EW-POT-003 checks that one); a PE or N pin on PEN. An L pin on N, or a + pin on −, stays an error.

Two outputs of power supplies on one potential that give different voltages, or one AC and one DC, are a conflict too.
So is an output on a potential that is defined with another voltage, as by a supply that comes in there.
Two voltages on the two sides of one breaker, fuse or contact are a conflict as well; with two such devices in a row
between them they are not compared.
Two outputs of the same voltage in parallel are none, and neither are the 0 V of supplies of different voltages.
A phase L1, L2 or L3 stated as 400 V accepts 230 V: the first is the voltage between the phases, the second that to N.

## Why

A potential is one electrical node: everything on it has one type and one voltage. A conflict means two circuits that
must stay apart are joined, or a definition is wrong; both make the potential's colour, the reports and the safety
rules wrong.

## Standard

No standard: a project-hygiene rule.

## Example

In a copy of the sample project, replace the 0 V–PE bond B1 by a plain wire, so that 0V and PE become one potential.

## How to fix

When 0 V and PE meet, the quick fix "Declare 0 V–PE bond (PELV)" declares the bond on the wire that joins them;
without such a wire, use Draw ▸ Connect ▸ Bond.

## Waiving

Waive it only when two definitions describe the same potential on purpose and the reports show the right value; a real
type conflict is a wiring error.
