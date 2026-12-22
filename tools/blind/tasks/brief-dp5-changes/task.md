# Brief: changes on a machine that already runs

You look after the drawings of a small conveyor with a pneumatic clamp. The cabinet was built from these drawings and
the machine runs. Production has asked for four changes. The project is open; you make the changes in it, and you show
that you changed nothing else.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## Before you change anything

Keep what the cabinet was built from: the lists the builders work from (the parts, the wires with their numbers, the
inputs and outputs of the PLC, the tubes) as files next to the project, and the whole drawing set as one pdf. Give them
names by which you still know them afterwards.

## The changes

- A third cylinder. It stops the parts on the conveyor before the clamp takes them. It stands in the field like the
  clamp and the ejector, is the same cylinder as theirs, and works on the third valve of the valve terminal, which was
  kept as a spare. It has a sensor for each end position; both plug into free inputs of the valve terminal, as the
  ejector's do. Its two tubes are 3 m each and run in one piece from the valve to the cylinder, with the same fittings
  at the cylinder as the others have. It works 12 times a minute and holds back 150 N.
- The lamp that shows that the motor runs is on page 102, with the control circuit. Move it to page 104, where the other
  lamps are. It stays wired to what it is wired to now.
- The circuit breaker of the control circuit, the one at the top of page 102, is no longer sold. Its replacement has
  one pole and 16 A as well, from another maker; the program does not have it. Make its part yourself, with a maker and
  a part number of your own invention, and give it to that breaker. Nothing else changes in that circuit.
- The customer's page numbers changed: the pneumatics page is no longer 201 but 210, and what is named after the page
  goes along.

## What has to stay

Everything else is built and labelled as it is drawn: the other devices with their parts, the texts at the clamp and
the ejector, their tubes and lengths, the numbers printed on the wires in the cabinet, and where things and their texts
stand on the pages you had no business on. When you are done, export the same lists and the same pdf again, compare them
with the first ones, and look at the pages.

## What to hand over

- The project, saved, and checked by the program without errors. A warning that stays is explained in your hand-back.
- The lists and the drawing set twice, as files: as they were and as they are now.
- In your hand-back: every difference between the two, and for each whether it is one you made, one that follows from
  what you made, or one you cannot explain; and which labels the fitters have to renew.

Use placeholder data only: no real names, addresses or drawing numbers.

## History

- Version 1: M5's deep round, job 5 (changes on the finished sample project).
