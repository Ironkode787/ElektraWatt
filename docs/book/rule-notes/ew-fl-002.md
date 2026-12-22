## What it checks

The channels bound to a valve's coils against the solenoids its part declares: a solenoid coil bound by more than one
channel, and a channel bound to a coil the part does not declare, are errors; on a used valve, a declared solenoid
that no channel binds is a warning. Spare, reserved and not-fitted valves give no warning.

## Why

Each solenoid is driven by one output. An extra or missing binding means a valve that never switches, or two outputs
fighting over one coil.

## Standard

No standard: a project-hygiene rule.

## Example

In a new project, bind two PLC outputs to the one solenoid of a monostable valve.

## How to fix

A valve with a coil of its own takes its output from the coil's wire: wire each coil to one output on its electrical
page. An output can also be dragged from the PLC panel onto a coil's pin. A valve on a valve terminal with a bus node
takes its outputs from its position; a solenoid without one means that the position gives fewer outputs than the
valve has solenoids: choose another valve there (**Replace at position 2…**) or move it to another position. There is
no quick fix.

## Waiving

Waive the warning for a solenoid that is driven by hand or by another system.
