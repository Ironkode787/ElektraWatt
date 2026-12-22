## What it checks

A cylinder sensor mounted on a cylinder that is drawn as the plain double-acting cylinder, the one kind that also exists
with a magnetic piston. One finding per sensor, an info. Of a single-acting, a cushioned or a rodless cylinder the
program does not know whether its piston is magnetic, and it says nothing.

## Why

A magnetic sensor switches on the magnet in the piston. On a cylinder without one it never switches, and the machine
waits for a signal that does not come.

## Standard

No standard: a project-hygiene rule.

## Example

A plain double-acting cylinder, such as EW-GEN-CYL-1, with a sensor added to it: "-201B1 is mounted on -201M1, which is
drawn without a magnetic piston: a magnetic sensor does not switch there."

## How to fix

Look in the cylinder's data sheet. If its piston is magnetic, open its part in Parts and choose **Magnetic double-acting
cylinder** as its kind: the symbol then shows the magnet. If it is not, choose another cylinder. There is no quick fix.

## Waiving

Waive it for a sensor that does not work by a magnet.
