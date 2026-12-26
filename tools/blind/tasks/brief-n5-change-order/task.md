# Brief: a change order on a mixer that somebody else drew

A mixer has been running for a year. Somebody else drew it, the cabinet was built from his drawings, and he has left.
Now a change order lands on your desk. The project is open: you make the change in it, and you give the electrician who
goes to the machine a list of what he has to do there.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## What you have

- The project as the cabinet was built: page 101 with the supply and the motor of the mixer, page 102 with the control
  circuit, page 103 with a signal lamp. No layout of the cabinet was ever drawn.
- The file `as-built.ewz` in your work folder: the archive of the same project, made on the day the cabinet was
  finished. It is what the machine is like today.
- The drawings came to you with a few warnings of the check. They are not part of the change order.

## The change order

1. **A larger motor.** The mixer gets a motor of 7.5 kW, 400 V, in place of the one it has. With it go: a three-pole
   circuit breaker of 25 A, characteristic C, in place of -101F1; a contactor of 18 A with the same contacts in place of
   -102K1; and a motor cable of 4 × 6 mm² in place of the old one, as long as the old one. The terminals the motor cable
   comes to take no more than 4 mm²: they are exchanged for ones that take 0.5 to 10 mm² and are 8.2 mm wide. Look
   whether that goes for another terminal too.
2. **One more sensor.** The mixer may only start and run while the vessel is filled. A second sensor of the same kind as
   the one at the lid is mounted on the mixer, 8 m of cable from the cabinet, and is connected as the first one is:
   over three terminals of its own at the end of the same strip, to a relay of its own like -102K2. A contact of that
   relay goes in series with the contact for the lid.
3. **A lamp moves.** The lamp "Mixer runs" is drawn on page 102. The customer wants all lamps on page 103. It stays
   wired to what it is wired to now; only the drawing changes, and the name that follows the page.

The new motor, breaker, contactor and terminals are parts the program does not have. Make them yourself, with a maker
and part numbers of your own invention. Nothing else on the machine changes.

## What to hand over

- The project, saved, and checked by the program without errors. A new warning is explained in your hand-back.
- The rework list as a file: the work at the machine from what was built to what you have drawn, made by the program
  against the archive.
- Two PDFs: one with the pages the change touched, and the whole drawing set.
- In your hand-back: go through the rework list row by row. Which rows belong to which point of the change order? Is
  there work in it you did not expect, is something missing that the electrician must do, and would you let him go with
  this list alone? Approving and releasing the new revision is somebody else's job: say what he should know for it.

Use placeholder data only: no real names, addresses or drawing numbers.

## History

- Version 1: the round before 0.5.0's second candidate, job 5 (a change order on a finished machine of somebody else).
