# Brief: a motor that turns both ways

A customer has a small sliding gate in his workshop with one three-phase motor: one way opens it, the other way closes
it. He wants a control cabinet for it with three push-buttons (forward, reverse and stop) and three lamps on the door.
You are asked to draw the cabinet's circuit diagram in the new project that is already open, and to hand it over so that
the workshop can order the parts and wire the cabinet.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## The situation

- The mains is 400 V three-phase with neutral and protective earth. The incoming cable is connected to terminals in the
  cabinet: L1, L2, L3, N and PE.
- The motor is 370 W and takes 1.1 A. Its cable is connected to terminals of the cabinet as well.
- The control circuit is 24 V DC. It comes from a power supply unit in the cabinet that runs on 230 V: one phase and the
  neutral.
- The two start buttons have a normally open contact each, the stop button a normally closed one. The buttons and the
  lamps sit on the cabinet door and are wired straight to the devices inside.

## What the circuit must do

- A three-pole circuit breaker protects the motor circuit, and the power supply unit has a circuit breaker of its own.
- One contactor runs the motor forward and a second one runs it in reverse: the second one swaps two of the three phases
  at the motor.
- An overload relay sits between the contactors and the motor. It has a normally closed contact 95-96 and a normally
  open contact 97-98. When it trips, neither contactor can stay on.
- Pressing forward or reverse switches that contactor on, and it holds itself on. Stop switches either one off.
- The two contactors can never be on together, because that shorts two phases. A normally closed contact of each one
  lies in the coil circuit of the other. A mechanical interlock is mounted between them as well: a small accessory that
  is ordered with the contactors.
- A green lamp is lit while the motor runs forward, a yellow one while it runs in reverse, and a red one when the
  overload relay has tripped.
- The protective earth goes to the motor and to the power supply unit.

## What to hand over

- The project, saved, and checked by the program without errors. A warning that stays is explained in your hand-back.
- Every device and every terminal with a part, and the mechanical interlock on the parts list too. The program brings
  generic starter parts; where one is missing or lacks a contact you need, make it yourself with a maker and a part
  number of your own invention.
- A drawing an electrician can follow: at each contactor's coil he can read on which page and where its contacts are
  drawn.
- The whole drawing set as one PDF file, made by you, with the parts list in it.

Use placeholder data only: no real names, addresses or drawing numbers. How many pages you use, how you lay them out
and which tags you give is up to you, as you would do it for a customer.

## History

- Version 1: the round before 0.5.0's second candidate, job 1 (a first-timer's reversing starter from an empty project).
