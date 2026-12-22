## What it checks

A cylinder sensor mounted on a cylinder, a gripper or a drive whose signal reaches no PLC input: no channel's target,
plugged or traced through its wires, is a function of the sensor. One finding per sensor.

## Why

A sensor that reaches no input tells the controller nothing: the position it senses is never read, and the I/O list
has no line for it.

## Standard

No standard: a project-hygiene rule.

## Example

In a copy of the sample project, choose **Unplug** on the sensor -201B3 of the cylinder -201M2: it is reported until it
is plugged into an input again, or drawn on an electrical page and wired to one.

## How to fix

Plug the sensor into a free input (its **Input** row in Properties: **Plug into an input…**, or **Plug in instead…**
where its electrical symbol is drawn), or draw its electrical symbol on an electrical page (**Draw on an electrical
page…**) and wire it to an input. The quick fix plugs it into the first free input ("Plug into I4.0 of -201K1"); with
no free input there is none.

## Waiving

Waive it for a sensor wired to something other than a PLC input, such as a relay.
