# Brief: a valve terminal with eight positions driving six cylinders

You are working on an existing project for a machine, which is already open: a conveyor with a pneumatic clamp and an
ejector, driven by a small valve terminal in the cabinet. The customer adds a handling station to the machine, and you
are asked to design its pneumatics in this project and hand over its lists.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## The situation

- The station gets its own valve terminal in the cabinet, on the bus, with eight valve positions. A terminal of the
  program's generic starter parts takes from 4 to 24 positions. The positions it does not use are closed.
- It drives six double-acting cylinders out on the machine, one movement each: lift, push, stop, clamp, eject and
  press. Each cylinder has its own 5/2 valve on the terminal, with spring return.
- Lift, push, stop and clamp each have two end-position sensors, retracted and extended, plugged into an input module
  of the new terminal.
- The lift and the clamp move too fast: each gets a one-way flow control in each of its two working lines.
- The press is a bigger cylinder than the program's starter parts hold: bore 40 mm, rod 16 mm, stroke 160 mm,
  double-acting. Make its part yourself, with a maker and a type code of your own invention.
- Every cylinder runs 20 cycles a minute. Each tube between the cabinet and the machine is cut to 3 m; the supply
  tube to the terminal to 0.4 m. The air comes into the cabinet on an air inlet of its own for the new terminal.
- The electrical side of the new terminal, its supply and its bus cable, is another job: leave it out.

## What to hand over

- The project, saved, without errors in its check; a warning that stays is explained in your hand-back.
- The list of the actuators and the parts list, exported by you as files next to the project.
- In your hand-back: how much air the whole machine takes, in litres a minute, as the project gives it.

Use placeholder data only: no real names, addresses or drawing numbers. Where you put the new page and the new parts
is up to you, as you would do it for a customer.

## History

- Version 1: M5's job for a designer from another ECAD tool (a terminal driving six cylinders) on the sample's
  machine.
- Version 2: two cylinders with flow controls (the lift and the clamp), as the plan's "Done means" asks.
