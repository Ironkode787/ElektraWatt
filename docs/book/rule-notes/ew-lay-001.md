## What it checks

A mountable device of a location that has a layout space, without a placement in it. A location without a layout space
reports nothing, and neither does a device that stands on the machine whatever its location: a cylinder, a gripper or a
drive and the sensors mounted on it, unless its part mounts in a cabinet. One finding per device: a warning online, an error in release mode.

## Why

Once a cabinet has a layout, every device of it must have a place on a rail or the plate; otherwise the panel builder
does not know where it goes.

## Standard

No standard: a project-hygiene rule.

## Example

In a copy of the sample project, place a new device on page 102 and do not place it on the panel layout 902.

## How to fix

Place the device from the device navigator onto the layout page. A device that stands outside the cabinet, such as a
motor or a proximity sensor, takes the location it stands in instead (Location in Properties). A box in the field that
shares the location of the motors and sensors around it is asked a place for each of them: give the box a location of
its own, best below theirs, with **Move layout to another location…** in the right-click menu of its layout page. There
is no quick fix.

## Waiving

Waive it for a device that is mounted outside the layout, such as a door device not drawn yet.
