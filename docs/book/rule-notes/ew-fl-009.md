## What it checks

A device whose part gives a coil voltage that does not fit the potential that feeds the coil: at a coil with pins, the
potentials at its pins; at a solenoid of a valve on a multipin valve terminal, the potential at its pin of the plug; on a
terminal with a bus node, the potential at the load supply pin of the module of the channel bound to it, or of the first
device above that module with such a pin, and where no part names one, at the terminal's L+ pins, of which one that fits is
enough. The voltage is the one that comes in
upstream, so a coil behind a contact or a breaker is judged too. A return (N, 0 V, PE) is never compared, whatever voltage
it states. The voltage of L1, L2 and L3 is by convention the one between the phases: a coil from a phase to a return fits
that voltage or it divided by √3, a coil between two phases that voltage or it times √3, within 5 %. A coil whose part
names AC or DC fed from a potential that names the other is a finding too. One finding per device.

## Why

A 230 V coil on a 24 V output does not switch; a 24 V coil on 230 V burns; a DC coil on AC hums and overheats.

## Standard

No standard: a project-hygiene rule.

## Example

A contactor with a 24 V DC coil behind a contact that is fed from L1 with 230 V AC.

## How to fix

Choose a part with the right coil, or feed the coil from a potential of its voltage. There is no quick fix.

## Waiving

Waive it when the part data give the wrong voltage and the coil is known to match.
