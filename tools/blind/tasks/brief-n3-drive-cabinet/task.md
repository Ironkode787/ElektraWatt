# Brief: a fan with a frequency drive, from the circuit to the cabinet

You are a panel builder. A customer wants the exhaust fan of a workshop to run on a frequency drive that keeps the
pressure in the duct. There is no drawing yet: you draw the circuit in the new project that is already open, design the
cabinet for it, and make the lists and the package your workshop builds it from.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## The circuit

- The mains is 400 V three-phase with protective earth, without a neutral. It comes in on terminals in the cabinet, goes
  through a three-pole circuit breaker and a mains filter, and then to the drive. These wires are 2.5 mm² from the
  breaker on.
- The motor of the fan is 370 W, 400 V. Its cable goes from the drive straight to the motor, without terminals: a
  shielded cable of 4 × 2.5 mm², 15 m long. The shield is connected at both ends: to the drive's shield clamp and to the
  motor's earth. The motor has its protective earth from the drive.
- A pressure transmitter in the duct gives the drive its signal, 4 to 20 mA on two wires: from the drive's 24 V to the
  transmitter, and from the transmitter back to the drive's analog input. The cable is a shielded one of 2 × 0.75 mm²,
  20 m long. Its shield is connected at the drive only.
- A switch with two positions in the cabinet door starts the fan: it connects the drive's 24 V to its start input.

## Parts the program does not have

Make them yourself, with a maker and part numbers of your own invention. Their makers give:

| | Mains filter | Frequency drive | Pressure transmitter |
|---|---|---|---|
| Connections | L1, L2, L3, PE in; L1', L2', L3' out | L1, L2, L3, PE for the mains; U, V, W, PE for the motor and a clamp for its shield; 24V, DI1 (start), AI1 (signal) and a clamp for the signal cable's shield | 1 (24 V) and 2 (signal) |
| Width × height × depth | 60 × 200 × 90 mm | 100 × 250 × 180 mm | not in the cabinet |
| Fixed with | four M5 screws, 40 × 184 mm apart | four M5 screws, 80 × 234 mm apart | |
| Keep free | | 100 mm above and below, 10 mm on each side | |

Two connections of one device cannot have the same name: name the second one as you like.

## The cabinet

- A wall enclosure of 600 by 800 mm, 250 mm deep, with its mounting plate. The terminals and the breaker stand on a
  rail, the filter and the drive are screwed to the plate, and there is wiring duct for the wires. The switch sits in the
  door, in a round hole of 22 mm.
- The drive keeps the free space its maker asks for, and the door still closes.
- The two cables leave through the bottom, each through a cable gland of its own: M20 for the motor cable, M16 for the
  signal cable.
- Every wire in the cabinet has a length, so that they can be cut beforehand.

## What to hand over

- The project, saved, and checked by the program without errors. A warning that stays is explained in your hand-back.
- The list of what is cut to which length and the table of the holes in the cabinet, each as a page of the project and
  as a file that opens in a spreadsheet.
- The labels as files for the label printer.
- One package for the workshop with everything in it, and the whole drawing set as one PDF.
- In your hand-back: which holes you drill in the plate for the drive, and where; how the two shields are to be
  connected, as your drawings say it; and what you would still have to ask or measure before you start to build.

Use placeholder data only: no real names, addresses or drawing numbers. How you draw the pages, which tags you give and
where the devices stand is up to you, as you would build it.

## History

- Version 1: the round before 0.5.0's second candidate, job 3 (a drive cabinet from an empty project).
