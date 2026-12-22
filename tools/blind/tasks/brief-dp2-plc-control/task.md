# Brief: a small 24 V control with a PLC

A customer has a short conveyor on which parts arrive one by one. He wants a small control box for it with a PLC. You
are asked to draw the box and its field wiring in the new project that is already open, and to look through its lists
before they go to the panel builder.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## The situation

- The box is fed with 24 V DC and 0 V from the customer's own supply. The two wires arrive on two terminals of the box.
- The PLC is a CPU with one card for eight digital inputs and one card for eight digital outputs.
- A start button (normally open) and a stop button (normally closed) sit on the lid of the box, and so do three lamps:
  green for running, red for fault, yellow for part present. They are wired straight to the PLC, not through terminals.
- Two proximity sensors sit out on the conveyor, one at the infeed and one at the outfeed. They are PNP sensors with
  three wires: brown to 24 V, blue to 0 V, black to the input.

## What to draw

- The incoming 24 V goes through a circuit breaker of the box and then to everything in it.
- Each button and each sensor has its own input of the PLC, each lamp its own output. The PLC and its cards get their
  24 V and 0 V.
- All three wires of a sensor go through terminals of the box's terminal strip.
- From the strip to each sensor runs a cable of its own with three cores: 8 m to the infeed, 12 m to the outfeed.
- Say at every input and output what it is for (start, stop, part at infeed, and so on), so that the PLC programmer can
  work from your list.

## What to hand over

- The project, saved, and checked by the program without errors. A warning that stays is explained in your hand-back.
- Every device, terminal and cable with a part. The program brings generic starter parts; if one is missing, make it
  yourself with a maker and a part number of your own invention.
- The whole drawing set as one PDF, and the terminal diagram as a file the panel builder can open in a spreadsheet, both
  made by you.
- In your hand-back, after reading the terminal diagram, the overview of the cables and the list of the PLC's inputs and
  outputs: which of these you would give to a panel builder as they are, what you would have to tell him beside them,
  and anything in them that is wrong or that you do not understand.

Use placeholder data only: no real names, addresses or drawing numbers. How many pages you use, which inputs and outputs
you take and which tags you give is up to you, as you would do it for a customer.

## History

- Version 1: M5's deep round, job 2 (a small PLC control from an empty project, and its lists read).
