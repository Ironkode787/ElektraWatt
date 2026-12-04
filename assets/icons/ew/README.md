<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ElektraWatt glyphs

The glyphs Tabler Icons lacks (doc 16a §4.11), drawn on Tabler's 24-unit grid with the same
rules: stroke-only `path` elements, round caps and joins, stroke 2 at 24 px in the files (the application draws them
at the token stroke). `cargo xtask gen-icons` reads them with the vendored set and keys them `ew-<name>`.

| File | Key | Glyph |
|---|---|---|
| `black-box.svg` | `ew-black-box` | A dashed rectangle: a device drawn as a black box with an open outline |
| `cable.svg` | `ew-cable` | A cable end: two conductors leave a round sheath end, with a sheath band |
| `din-rail.svg` | `ew-din-rail` | A DIN rail's top-hat profile: the rail seen end-on, a raised channel between two flanges |
| `duct.svg` | `ew-duct` | A slotted wiring duct: a channel with the comb slots of its two walls |
| `interruption-point.svg` | `ew-interruption-point` | A conductor ending in an arrow at a page edge: the connection continues elsewhere |
| `mounting-plate.svg` | `ew-mounting-plate` | A portrait plate with a fixing hole in each corner: the mounting plate a layout page shows |
| `potential.svg` | `ew-potential` | A conductor with two node dots and two taps ending in connection points: one electrical potential (net) |
| `qet-grid.svg` | `ew-qet-grid` | A frame with a three-by-three dot grid: the QElectroTech grid badge |
| `shape-arc.svg` | `ew-shape-arc` | A half-circle arc open at the bottom: the symbol editor's Arc tool |
| `shape-circle.svg` | `ew-shape-circle` | A full circle: the symbol editor's Circle tool |
| `shape-ellipse.svg` | `ew-shape-ellipse` | A flat ellipse, wider than high: the symbol editor's Ellipse tool |
| `shape-line.svg` | `ew-shape-line` | One diagonal stroke from bottom left to top right: the symbol editor's Line tool |
| `shape-polygon.svg` | `ew-shape-polygon` | A closed five-sided outline: the symbol editor's Polygon tool |
| `shape-polyline.svg` | `ew-shape-polyline` | An open zigzag of three segments: the symbol editor's Polyline tool |
| `shape-rectangle.svg` | `ew-shape-rectangle` | A landscape rectangle: the symbol editor's Rectangle tool |
| `structure-box.svg` | `ew-structure-box` | A frame with a "+" in its corner: a location (structure) box |
| `supply.svg` | `ew-supply` | Three conductors coming in from a bar on the left, each with an arrow: the supply from the mains |
| `wire-number.svg` | `ew-wire-number` | A conductor with "12" above it: a wire's number on the page (Wire numbers beside Grid) |
| `terminal-strip.svg` | `ew-terminal-strip` | Three terminals in a row with their leads above and below |
