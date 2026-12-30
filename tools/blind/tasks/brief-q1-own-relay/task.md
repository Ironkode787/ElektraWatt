# Brief: a pump control with relays of your own

A small firm wants a control cabinet for a pump beside a tank. The relays it uses are not in the program: you have
their data sheet. You are asked to draw the control circuit in the new project that is already open. Then the firm's
buyer calls: one of the relays is replaced by another type. The workshop gets the page, the wire list and the labels, so
these must name the pins that are really on the devices.

Run `{run}` is a `{kind}` run with the caps {turns} turns, {steps} steps, {looks} looks and {refusals} refused steps.

## What you have

- The data sheet of the relay, `relay-datasheet.pdf`, in your work folder. The maker has it on a secure web page
  as well, `example.com/relays/rx-22`.
- The program's generic starter parts for the buttons, the lamps, the level switch, the contactor and the terminals.
  What is missing you make yourself; a missing part is not a fault of the program.

## The circuit

All of it runs on 24 V DC. The 24 V and the 0 V come into the cabinet from outside, on terminals 1 and 2.

- **Release relay.** A switch "Release" on the door switches the first relay on.
- **Tank relay.** A level switch closes while the tank is filled, and switches the second relay on.
- **Pump contactor.** Start switches it on and it holds itself on; stop switches it off. It can only be on while the
  release relay is on.
- **Four lamps:** "Not released" is lit while the release relay is off, "Tank filled" while the tank relay is on, "Pump
  runs" while the contactor is on and "Pump stands" while it is off.
- **A contact for somebody else.** The control of the building wants to know that the pump is released: one more contact
  of the release relay closes between terminals 3 and 4. No voltage of this cabinet is on it.

The motor of the pump is drawn by somebody else. You draw the contactor's coil and its contacts in this circuit only.

## The parts you make

1. **The relay RX-22**, maker Example Relays, with the contacts and pins of its data sheet. Both relays get it at first.
   Keep the data sheet with the part, as a file and as the web address, so that whoever opens the part finds both.
2. **The contact block CB-11**, maker Example Relays, for the contactor: one normally open contact 13-14 and one
   normally closed contact 21-22. The contactor has a contact 13-14 of its own, so the pins clash. The block is fitted on
   the contactor and is ordered with it.
3. **The relay RX-21C**, maker Example Relays, for the call of the buyer: coil A1-A2, one normally open contact 13-14,
   one normally closed contact 21-22 and one changeover contact, with its common on 31, its normally closed side on 32
   and its normally open side on 34. It has the size of the RX-22.

## The job

1. Draw and wire the circuit with two RX-22 relays, and have the program check it.
2. You doubt a pin. Open the data sheet from the release relay on your page, look at its second page as well, close it,
   and open it once more. Say whether that went as you would expect.
3. The buyer calls: the release relay becomes an RX-21C. The tank relay stays an RX-22. Everything the circuit does stays
   as it was. The contact for the building uses the changeover contact.
4. Check the project again, and compare: does the page print the pins that are really on the RX-21C and on the contactor
   with its block? Does the wire list? Do the markers for the wires?

## What to hand over

- The project, saved, and checked by the program without errors. A warning that stays is explained in your hand-back.
- The wire list as a file, the files for the labels, and the whole drawing as one PDF.
- In your hand-back: your answer to point 4, for the release relay and for the contactor, with the pins you read in each
  of the three. Also what you had to do by hand to change the relay, and whether the program told you beforehand.

Use placeholder data only: no real names, addresses or drawing numbers. How you lay the page out is up to you, as you
would do it for a customer.

## History

- Version 1: the round before 0.5.6's second candidate, job 1 (parts of one's own, and another part for a wired relay).
