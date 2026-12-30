## What it checks

A device whose contact functions (normally open, normally closed, change-over) exceed, or differ in kind from, the
contacts of its parts. Every contact function counts, the main one included; a change-over contact serves a normally
open or closed one; the contacts of every part of the device add up. A part's contacts are
its pieces, as its sheet in Parts shows them. A device whose parts give no contact is not judged. While a part of a
device, its own or an added block, is set to Type not known yet, it may be any part: neither the number of contacts
nor a contact that the other parts have none for is judged. One finding per device.

Where the number of contacts fits, or no part gives any, two contacts of one device that print the same pins, such as
13 and 14 twice: one finding per pair of pins. Two contacts that share one pin alone are the halves of a change-over
contact, and right.

Where the numbers fit, or no part gives a contact, a contact that the part has none for, such as one kept from an
earlier part, is a finding too: one per pair of pins, since the wire list and the labels would name pins that are not
there. A part without pieces says nothing of its contacts, so nothing is said of them.

## Why

A contactor has a fixed set of contacts. A drawing that uses more contacts, or a normally closed one where the part
has only normally open ones, cannot be built. Two contacts with the same pins are one contact drawn twice: the wire
list then names one clamp for wires of two circuits.

## Standard

- IEC 61082-1:2014, Figure 9 (unverified)

## Example

In a new project, place three normally open contacts of a contactor whose part has two.

## How to fix

An auxiliary contact block is a further part on the device's Parts row. There is no quick fix.

## Waiving

Do not waive it: the device cannot be built as drawn.
