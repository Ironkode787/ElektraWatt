## What it checks

A device mounted as a sensor on itself, or on a device that takes its own place from it: a cylinder mounted on its own
sensor, or two sensors mounted on each other. One finding per mount that closes such a round.

## Why

A mounted sensor stands where its actuator stands. In a round nobody says where that is, so the mount counts for
nothing: the device stands where its page or its own location says, and the actuator list does not show it as a sensor.

## Standard

No standard: a project-hygiene rule.

## Example

A project file edited by hand names the sensor -201B1 as its own actuator: "-201B1 is mounted on itself, so the mounting
has no effect. Remove it."

## How to fix

The quick fix **Remove the mounting** takes the mount out of the project; the device and its symbols stay. The program
makes no such mount itself. To mount a sensor on a cylinder, choose **Add sensors…** on the cylinder.

## Waiving

Do not waive it: the mount has no meaning.
