## What it checks

A device whose letter code does not match its category in the project's identifier set: its part's category where the
part has one and the device is no black box, else the category of its main function. A contactor takes Q, as the device
browser offers it, and K, the letter of a relay, which it gets when it is placed from its coil or a contact. The finding
suggests the set's letter. A name typed on the device is judged by the letters in it; one that starts with more than
three letters (PUMP1) is a word and not judged. Left out: terminals, devices without a main function, black boxes and
overview definitions, and categories the set does not map. The shipped identifier sets are not verified against the
standard, and the message says so. One finding per device.

## Why

The letter code says what a device does: a temperature switch is a sensor (B, or BT under the 2019 set), not a
transformer (T). A wrong letter misleads every reader of the drawing.

## Standard

- IEC 81346-2:2019, Table 2 (unverified; the identifier sets ship unverified)

## Example

In a copy of the sample project, give the contactor -102Q1 the letter F: the suggestion is Q.

## How to fix

There is no quick fix.

## Waiving

Waive it when the customer's standard prescribes the letter, and name that standard in the reason.
