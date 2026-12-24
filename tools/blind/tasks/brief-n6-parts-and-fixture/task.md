# Brief: a list of parts, and a small clamping fixture drawn with them

A toolmaker builds a clamping fixture for a drilling machine: one cylinder holds the workpiece. The parts for it come
from one supplier, and the buyer has sent you a table of them. You put the parts in order first, and then draw the
fixture with them, in the new project that is already open.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## The parts

- The table is the file `fixture-parts.csv` in your work folder: a valve, a cylinder sensor, a tube, a terminal and a
  sensor cable, all of the maker Example. Read it into the program. Its column "Works like" names, for each row, the
  part of the program's generic starter parts that the ordered part is the same as.
- Two rows of the table are wrong, and the delivery notes are right: the tube EX-TUBE-6 is 6 mm outside and 4 mm inside,
  and the sensor cable EX-CBL-3 has three cores of 0.34 mm², brown, black and blue. Correct both parts.
- The table forgets the cylinder. Make its part yourself, also of the maker Example, with a part number of your own
  invention: double-acting with a magnetic piston, bore 25 mm, rod 10 mm, stroke 40 mm. It has two ports G1/8, which the
  maker calls E (air here pushes the rod out) and R (air here pulls it back).
- You will use these parts in the next fixture too: they have to be there when you start another project.

## The fixture

- Compressed air of 6 bar comes in from a service unit on the fixture. The valve feeds the cylinder: switched on it
  clamps, switched off it lets go. The valve's two exhausts have silencers.
- The cylinder makes 10 cycles a minute and must hold the workpiece with at least 150 N.
- Two sensors on the cylinder say that it is back and that it is out.
- The tubes from the valve to the cylinder are 1.5 m each, the one from the service unit to the valve 3 m.
- The electrics are at 24 V DC, which comes in on two terminals of a strip in a small cabinet beside the machine. A
  selector switch at the cabinet switches the valve. The valve and the two sensors stand on the fixture, and each has a
  cable of 2 m of its own to terminals of that strip: two cores to the valve, three to each sensor. The strip is made of
  the terminals from the table. The sensors get their 24 V from the cabinet; their signals end on the strip, where the
  drilling machine's own control takes them over.
- Leave the layout of the cabinet out.

## What to hand over

- The project, saved, and checked by the program without errors. A warning that stays is explained in your hand-back.
- Every device, terminal, tube and cable with a part.
- The air consumption as a page of the project, the parts list also as a file, and the drawings and lists as one PDF.
- In your hand-back: how the table came in and what you had to do by hand, which parts you will find again in your next
  project and how you know, how much air the fixture takes in litres a minute, and whether the cylinder holds the
  workpiece.

Use placeholder data only: no real names, addresses or drawing numbers.

## History

- Version 1: the round before 0.5.0's second candidate, job 6 (a table of parts, a part of one's own, a clamping
  fixture drawn with them).
