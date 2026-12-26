# Brief: a pump control that was drawn in QElectroTech

A customer has had the control of a small pump for years. It was drawn in QElectroTech, and you have the file. He wants a
drain valve added, and from now on the drawings are kept in ElektraWatt. You bring his project over, check it, add the
new part on a page of its own, and hand over what he orders and wires from.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## What you have

- The file `pump-control.qet` lies in your work folder. It is the customer's project, with one page. No project is open
  in ElektraWatt yet: the one you make from the file is the one you go on with, in the folder `project`.
- The page shows the 24 V control: 24 V DC comes in at terminal X1:1 and 0 V at X1:2, from a supply that is not on the
  drawing. Behind the circuit breaker F1 the switch S1 switches the relay K1, and a contact of K1 switches the lamp H1,
  "Pump runs".
- The customer knows that one wire was never drawn on this page, though it is there in the cabinet. He no longer knows
  which one. Find it and draw it.
- The devices are in the cabinet with these names on them: X1, F1, S1, K1 and H1 keep their names.

## What to add

- On a new page: a drain valve that opens when the pump runs and the tank is full. The 24 V comes from behind F1, over a
  second contact of the same relay K1 and over a float switch that closes when the tank is full, to the coil of the
  valve and back to the same 0 V.
- A lamp "Drain valve open" that is on whenever the valve's coil has voltage.
- The supply for this comes from the customer's page: the drawing says on both pages where it goes on.

## Parts

- Every device gets a part, the ones that came over too: nothing on the customer's page has one.
- K1 is a relay with a 24 V coil and three normally open contacts, 13-14, 23-24 and 33-34. F1 is a one-pole breaker with
  characteristic C and 4 A. The float switch has one contact, 1-2. The program brings generic starter parts; what is
  missing there you make yourself, with a maker and a part number of your own invention.

## What to hand over

- The project, saved, and checked by the program without errors. A warning that stays is explained in your hand-back.
- The parts list as a file that opens in a spreadsheet, and the whole drawing set as one PDF. You export both.
- In your hand-back, for the customer: what came over from his file as it was, what looks or reads differently now, what
  you had to put right, and which wire was missing. For the electrician: every wire he has to add, from which pin to
  which pin, as your drawing says it.

Use placeholder data only: no real names, addresses or drawing numbers. How you lay out the new page is up to you.

## History

- Version 1: the round before 0.5.0's second candidate, job 4 (a QElectroTech project imported and continued).
