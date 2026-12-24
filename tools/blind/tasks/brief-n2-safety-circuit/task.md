# Brief: the safety circuit of a small machine

A customer builds a small labelling machine with one motor. The machine has an emergency stop button and a guard door,
and the motor must lose its power as soon as the button is pressed or the door is opened. You are asked to draw the
supply, the motor and the safety circuit in the new project that is already open, and to hand over what the cabinet
builder and the electrician on site work from. The machine's own start and stop control is another job: leave it out.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## The situation

- The mains is 400 V three-phase with neutral and protective earth. The incoming cable is connected to terminals in the
  cabinet.
- The motor is 370 W, 400 V, and stands on the machine. It has a three-pole circuit breaker in the cabinet.
- 24 V DC comes from a power supply unit in the cabinet that runs on 230 V, one phase and the neutral, behind a circuit
  breaker of its own. The safety circuit has a circuit breaker of its own at 24 V.
- The emergency stop and the guard door switch sit on the machine. Each has two normally closed contacts, 11-12 and
  21-22, one for each channel. The door switch's contacts are closed while the door is closed.
- The safety relay is a type the program does not have. Its maker gives these connections: A1 (24 V) and A2 (0 V) for
  its supply; S11 and S12 for the first channel; S21 and S22 for the second channel; S33 and S34 for the reset; and
  two enabling contacts, 13-14 and 23-24. Make it as a part of your own with these pins, with a maker and a part number
  of your own invention.

## What the circuit must do

- Channel 1 goes from S11 through a contact of the emergency stop and a contact of the door switch to S12, channel 2 in
  the same way from S21 to S22 through their other contacts. The channels touch each other nowhere.
- Two contactors switch the motor, one behind the other: if one of them sticks, the other still takes the power away.
  The enabling contact 13-14 switches the first contactor's coil, 23-24 the second one's.
- The reset button is on the cabinet door. The way from S33 to S34 goes through a normally closed contact of each of the
  two contactors and through the reset button, so that the relay cannot be reset while a contactor sticks.
- Everything between the cabinet and the machine goes through terminals of the cabinet. The emergency stop, the door
  switch and the motor have a cable each: 6 m to the emergency stop, 9 m to the door switch and 10 m to the motor.
- The protective earth goes to the motor and to the power supply unit.

## What to hand over

- The project, saved, and checked by the program without errors. A warning that stays is explained in your hand-back.
- Every device, terminal and cable with a part. The program brings generic starter parts; where one is missing or lacks
  a contact you need, make it yourself.
- The terminal diagram and the list of the cables, each as a file that opens in a spreadsheet, and the whole drawing set
  as one PDF. You export all three.
- In your hand-back: on which terminals the electrician connects the two safety cables, core by core, as your lists say
  it; and anything in the lists that you would have to explain to him or that you do not trust.

Use placeholder data only: no real names, addresses or drawing numbers. How many pages you use, how you lay them out
and which tags you give is up to you, as you would do it for a customer.

## History

- Version 1: the round before 0.5.0's second candidate, job 2 (a two-channel safety circuit from an empty project).
