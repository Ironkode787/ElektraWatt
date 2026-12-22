# Brief: a motor starter with its control circuit

A customer has a small machine with one three-phase motor. He wants a control cabinet for it: a start button and a stop
button on the door, a lamp that shows that the motor runs, and the terminals to connect the mains and the motor. You
are asked to draw the cabinet's circuit diagram in the new project that is already open, and to hand it over so that
the workshop can order the parts and wire the cabinet.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## The situation

- The mains is 400 V three-phase with neutral and protective earth. The incoming cable is connected to terminals in the
  cabinet: L1, L2, L3, N and PE.
- The motor is 370 W, switched on directly, in one direction. Its cable is connected to terminals of the cabinet as
  well.
- The control circuit is 24 V DC. It comes from a power supply unit in the cabinet that runs on 230 V: one phase and the
  neutral.
- The start button has a normally open contact, the stop button a normally closed one. The two buttons and the lamp sit
  on the cabinet door and are wired straight to the devices inside.

## What the circuit must do

- The motor's three phases go through a three-pole circuit breaker and then through the main contacts of a contactor to
  the motor's terminals, in the right order; the motor turns the right way round when L1, L2 and L3 reach U1, V1 and W1.
- The power supply unit has a circuit breaker of its own before it.
- Pressing start switches the contactor on, and the contactor holds itself on with one of its own contacts. Pressing
  stop switches it off, whatever else is pressed.
- A green lamp is lit while the contactor is on.
- The protective earth goes to the motor and to the power supply unit.

## What to hand over

- The project, saved, and checked by the program without errors. A warning that stays is explained in your hand-back.
- Every device and every terminal with a part, so that the parts list in the drawings can be ordered from. The program
  brings generic starter parts; if one is missing, make it yourself with a maker and a part number of your own
  invention.
- The whole drawing set as one PDF file, made by you.

Use placeholder data only: no real names, addresses or drawing numbers. How many pages you use, how you lay them out
and which tags you give is up to you, as you would do it for a customer.

## History

- Version 1: M5's deep round, job 1 (a first-timer's motor starter from an empty project).
