<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Unreleased changes

The changes since the last release, 0.4.5, one line each, and nowhere else: a change that a user, a script or a
reader of the format can see writes its line here, in the commit that makes it. A line starts with its kind:
`api-add`, `api-break`, `behaviour-change`, `dependency`, `format-variant` or `text-change`; a fix is a
`behaviour-change`. `cargo xtask api-guard` reads the `format-variant` lines.

When a release branch is cut, `docs/release-notes/<X.Y.Z>.md` is written from these lines, with its summary
(`## In short`, at most 30 one-line bullets for a draughtsman: docs/release/README.md, section 3), and the lines go
from this file on both branches. From then on a fix to a candidate writes its line in `<X.Y.Z>.md`, and every other
change here.

- format-variant: part sections.fluid.cylinder: a cylinder part's piston and rod diameter, stroke and acting (`single`, `double`), each optional; an older project opens unchanged.
- behaviour-change: Parts shows a Cylinder group (piston diameter, piston rod diameter, stroke, mode of operation) for a pneumatic part drawn as a cylinder, a rotary drive or a gripper, and offers it on any other pneumatic part.
- behaviour-change: The starter cylinders, valves, valve terminals and air-preparation parts carry their sizes, port threads, push-in sizes and nominal flows; a valve terminal's tubes are checked against its 6 mm push-in ports.
- behaviour-change: New starter parts: the tube PU 4 × 2.5 mm and push-in fittings M5 for 4 mm, G1/8 for 4 and 8 mm, G1/4 for 6 and 10 mm and an elbow G1/8 for 6 mm.
