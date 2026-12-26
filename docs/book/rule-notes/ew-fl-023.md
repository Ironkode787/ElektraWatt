## What it checks

An air supply on a page whose port has no medium: neither a medium chosen for the supply nor one that a tube or a
fitting behind it defines. One finding per supply. A supply that is not fitted is skipped.

## Why

The medium says what the air is and at which pressure. Without it no tube behind the supply has a medium, no cylinder
has a force or an air consumption, and no tube's pressure rating is compared: the drawing looks finished and nothing in
it is judged.

## Standard

No standard: a project-hygiene rule.

## Example

In a copy of the sample project, select the air supply -201X1 and set its **Medium** to None: "-201X1 has no medium, so
the pressure behind it is not known".

## How to fix

Select the supply and choose its **Medium** in Properties, or right-click it and use **Medium**. There is no quick fix:
which medium it gives is your choice.

## Waiving

Waive it for a supply drawn only to show where a plant's own air comes in, when nothing behind it is to be judged.
