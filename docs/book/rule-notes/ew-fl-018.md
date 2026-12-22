## What it checks

A cylinder whose load, typed in the Actuator table or in its **Duty** group, is more than the project's warning share
of its advancing force: the theoretical force of the lowest pressure that reaches its
advancing port (A, or the first port of a part that names its ports otherwise) on its piston. The share
is 70 % unless **Fluid settings…** sets another. One finding per cylinder.

## Why

The force a data sheet gives is theoretical: friction, the seals and the speed wanted take their part of it. A
cylinder that needs most of its force to move its load moves it slowly or not at all once the pressure drops.

## Standard

No standard: a project-hygiene rule.

## Example

On the sample with a medium of 6 bar, -201M2 (32 mm piston, 483 N advancing) given a load of 400 N uses 83 % of its
force and is reported; at 250 N it uses 52 % and is not.

## How to fix

Choose a cylinder with a larger piston (**Replace part…**), raise the pressure that reaches it, or lower its load. A
project whose machines are sized closer raises the share in **Fluid settings…**, Warn above load share.

## Waiving

Waive it for a cylinder whose load the maker has checked, such as one that only clamps and never moves its load.
