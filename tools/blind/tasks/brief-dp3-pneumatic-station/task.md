# Brief: a small pneumatic station from scratch

A customer has a hand-fed press table and wants two movements on it done by air: a pusher that brings the part in and
a clamp that holds it. You are asked to draw the pneumatics and the sensors in the new project that is already open,
and to hand over the lists the workshop buys and builds from.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## The situation

- The customer's compressed air comes into the cabinet at 6 bar. A pressure regulator behind it is set to 4 bar, and
  everything runs on those 4 bar.
- A valve terminal in the cabinet carries three 5/2 valves with spring return: one for the pusher, one for the clamp
  and a spare one for later. The spare one's open ports are plugged, and a place of the terminal that holds no valve is
  closed. What leaves the terminal's exhaust goes through silencers.
- Both cylinders are double-acting and stand on the press table, outside the cabinet, and both make 15 cycles a
  minute. The pusher is a cylinder of the program's generic starter parts, bore 32 mm, stroke 100 mm; it pushes 120 N.
- The clamp is a cylinder the program does not have: bore 50 mm, rod 20 mm, stroke 80 mm, with ports G1/4 that its
  maker calls 1 (forward) and 2 (back). It holds 200 N. Make its part yourself, with a maker and a part number of your
  own invention.
- Each cylinder has one sensor that says it is out. The pusher's sensor comes with its cable moulded on, 2.5 m, brown,
  black and blue, which ends on three terminals of a strip in the cabinet; from there on the customer wires it himself.
  The clamp's is plugged into an input of the valve terminal.
- The tubes are 6 mm polyurethane. Each tube from the cabinet to a cylinder is 2.5 m, each tube inside the cabinet
  0.4 m.
- The terminal's electrical supply and its bus are another job: leave them out.

## What to hand over

- The project, saved, and checked by the program without errors. A warning that stays is explained in your hand-back.
- Every device and terminal with a part. If a part is missing in the starter parts, make it yourself: that is part of
  the job.
- The list of the tubes, with the fittings at their ends, and the air consumption as pages of the project, and the tube
  list also as a file; the drawings and lists as one PDF. You export both.
- In your hand-back: how much air the station takes in litres a minute, how hard each cylinder pushes, whether that is
  enough for its work, and how sure you are of these figures.

Use placeholder data only: no real names, addresses or drawing numbers. Where you put things on the pages is up to you,
as you would do it for a customer.

## History

- Version 1: M5's deep round, job 3 (a pneumatic station from an empty project, with a cylinder of one's own).
