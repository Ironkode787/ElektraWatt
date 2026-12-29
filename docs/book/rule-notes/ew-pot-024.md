## What it checks

A cable with cores below the size the rating of their protecting device needs, or without a cross-section: the device
that protects the potential of the core's wire (for a PE core, the highest rating at its two ends; for the return of one
circuit, the device that protects the circuit; the return of several is not checked), its rated current, and the current
table's least cross-section that carries it. The size read is the core's effective cross-section (the cable core's, or
one typed on its wire). A core below the table's first row (0.34 mm²) or without a cross-section is reported where the
rating is above what that row carries, 8.5 A. One finding per cable for its thin cores and one for its cores without a
cross-section, each on the core that falls furthest short, online and at release; it names every core that is as thin,
or also has no cross-section, behind the same device. Waiving one of the two leaves the other open. The shield, a core
without a wire and a cable behind no rated device are not judged.

## Why

A core takes its size from the cable you choose, not from the breaker before it. A thin cable behind a large breaker can
overheat before the breaker trips, and a core without a cross-section is not checked at all.

## Standard

- IEC 60204-1:2016, Table 6 (installation method B2, PVC-insulated copper, 40 °C ambient, no derating)

## Example

Wire a sensor with a cable of 3 × 0.34 mm² to a terminal that a C16 breaker feeds: the rule reports the cable, naming
the breaker, its 16 A and the 2.5 mm² that rating needs.

## How to fix

Protect the circuit by a device of a lower rating, or choose a cable with larger cores: for a thin core, the quick fix
opens the choice of the cable's part. If the cores have no cross-section, enter it in **Parts** (the finding offers
**Edit part…** when the cable has a part, or **Choose part…** when it has none). A cable without a part can also get a
size written in **Cable…**.

## Waiving

This is a safety rule. Waive it only where the cable is protected otherwise or carries less by design, such as a short
sensor lead whose supply limits its current; record why in the reason.
