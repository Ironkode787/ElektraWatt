## What it checks

A flow control with a tube to a cylinder's port, or to a valve's exhaust port, whose part names a thread and does not say
whether it is internal or external. One finding per part, an info, with the devices that use it.

## Why

Many flow controls screw into the cylinder: they take one tube, from the valve. The symbol does not show it. While the
part does not say it, the flow control counts as a part in the line, with a tube and a fitting at both ports, and the
tube list and the parts list may hold what nobody needs.

## Standard

No standard: a project-hygiene rule.

## Example

"OWN-FCV-7 (-201R1, -201R2) is counted as a part in the line, with a tube and a fitting at both ports. If it screws into
the cylinder, choose External thread for that port in Parts. Otherwise, choose Internal thread."

## How to fix

**Edit part…** in the finding opens the part. In the table **Ports**, choose under **Connection** what its data sheet
says: **External thread** at the port that goes into the cylinder, or **Internal thread** at both. Either answer ends the
message, for every use of the part.

## Waiving

Do not waive it: one choice in the part answers it.
