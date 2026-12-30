# Brief: a conveyor with an option that comes later

A customer orders a small roller conveyor with a control cabinet. The conveyor has one belt; a second belt is an option,
and this customer does not take it. You draw the cabinet with the option in it, because the next customer will take it,
and you make the papers for the conveyor as it is ordered. Then the customer changes his mind. You start in the new
project that is already open.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## The conveyor

- **Supply:** 400 V three-phase with neutral and protective earth, on terminals of the cabinet.
- **Belt 1:** a motor of 370 W with a circuit breaker of its own and a contactor. Its cable is 6 m long, has four cores
  of 2.5 mm², and is connected to terminals of the cabinet.
- **Control:** 24 V DC from a power supply unit that runs on one phase and the neutral, with a circuit breaker of its own.
- **At the conveyor,** each on a cable of its own to one terminal strip in the cabinet: a position switch that is closed
  while the cover is closed (6 m), and a proximity sensor that sees a box at the end of the belt (8 m).
- **What it does:** start switches belt 1 on and it holds itself on. Stop switches it off, and so does an open cover. A
  green lamp is lit while the belt runs, a yellow one while there is a box at the end.
- **The option, belt 2:** a second motor of the same kind with its own circuit breaker, contactor and cable (12 m) to
  terminals of its own. It runs whenever belt 1 runs. The terminals for it are always built in. In the function text of
  the breaker, the contactor and the motor of belt 2 stands the word "option".

The program brings generic starter parts. Where one is missing, make it yourself with a maker and a part number of your
own invention; a missing part is not a fault of the program.

## The job

1. Draw the conveyor with both belts, and have the program check it.
2. This customer does not take belt 2: its breaker, contactor, motor and cable are not fitted. They stay in the drawing.
   **The conveyor must run without them.** Look in the wire list whether everything that is built still gets its supply.
3. The first papers go to the panel builder under the revision label "Draft": the drawing with its parts list as a PDF,
   the wire list and the list of consumables as files. Keep the project as it is at that moment in one archive file as
   well. Approving and releasing a revision is your boss's job, not yours.
4. The panel builder has begun. Now three things change. The customer takes belt 2 after all. The lamp for the box at
   the end becomes green. And you want to be sure about the wire between the stop button and its terminal: delete it and
   draw it again between the same two connections.
5. The second papers go out under the revision label "Final": the PDF and the wire list again, and with them a rework
   list, made by the program, of the work between the archive and what you have now.

## What to hand over

- The project, saved, and checked by the program without errors. A warning that stays is explained in your hand-back.
- The first and the second papers, the archive and the rework list.
- In your hand-back: which of these papers you would put in the panel builder's hands for the second round, and what you
  would tell him with them. Go through the rework list: does it hold all the work and nothing else? What became of the
  number of the wire you drew again, and does he have to do something for it?

Use placeholder data only: no real names, addresses or drawing numbers. Pages and tags are up to you, as you would do it
for a customer.

## History

- Version 1: the round before 0.5.6's second candidate, job 2 (an option that is not fitted, and then is).
