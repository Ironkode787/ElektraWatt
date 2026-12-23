# Panel layout: 2D, 3D, routing, wire lengths and thermal: placement and layout checks

A chapter of [Panel layout: 2D, 3D, routing, wire lengths and thermal](12-panel-layout.md), whose table says where each section lives.

---

## 1. Scope and position

### 1.1 What this document owns

| Topic | Here | Elsewhere |
|---|---|---|
| Layout records: spaces, enclosures, the surfaces of a cabinet, carriers, placements, holes added by hand | §2, §3 | Entity list: [03](03-domain-model.md) §16; file ownership: [05](05-project-format-and-persistence.md) §2 |
| Part data the layout reads (size, depth, mount kind, clearance, front view, holes) | which members and what they mean (§2.5) | The part record: [07](07-symbols-parts-macros.md) §2.5 |
| Panel layout pages | projection, labels, legend (§5) | Page model: [06](06-schematic-editor.md); list pages: [09](09-reports-forms-output.md) |
| The holes and cut-outs of a surface | what is placed gives them ([12](12-surface-features.md) §10) | The hole table and the drawings for drilling: [13](13-drilling.md) §9 |
| Wire ways, lengths, duct fill, clearance and depth | the surfaces and depths they read (§2.8) | [12-3d](12-3d-routing-thermal.md) §7 to §9 |
| Rules of the pack EW-LAYOUT | rule content (§4) | Rule engine: [15](15-checks-revisions-collaboration.md) |

### 1.2 Homes

No crate is added for the layout ([04](04-architecture.md) §3.4):

| Crate | What it holds of the layout |
|---|---|
| `ew-schema` | the layout records (§2.2), a part's mechanical data and the `Hole` value (§2.5) |
| `ew-derive` (`layout`) | the queries (§2.6): geometry, fit, occupancy, labels, the legend, the features of a surface and their numbers, the sizes of the named holes ([12](12-surface-features.md) §10); the word for a surface and a hole (`ew_derive::text`) |
| `ew-commands` | the `layout.*` commands (§3) |
| `ew-checks` | the pack EW-LAYOUT (§4) |
| `ew-scene` | the panel page drawn from its view (§5), a part's front view, the sheets of a drilling template |
| `ew-reports` | the legend and the hole table as lists |
| `ew-export` | the drilling DXF from the program's own writer and the template's PDF |
| `ew-api`, `ew-viewmodel`, `ew-ui` | the session's views of a page and a part, the shell's tools, dialogs and rows, the window |

### 1.3 Design rules

1. **The placement is the single source of physical truth.** Every layout output (a panel page, the wire ways, the
   lengths, the holes, the parts list's layout lines) is derived from placements, carriers and part data. Nothing is
   drawn independently.
2. **No tag text in layout records.** A label is the `layout_label` query.
3. **Model at 1:1 in nm, view at scale.** Paper size, text height and line weight are paper-space constants; the
   model never stores a paper coordinate.
4. **A part says what it is; the shop says how it is made.** A part's size, mount kind, front view and holes are
   part data; how a fixing hole is made (tapped, for a self-tapping screw, or through) and where a rail is fixed are
   the workshop's settings.
5. **Derived, never stored twice.** The features of a surface and its hole numbers are queries; a
   hole a person moved or left out is a choice stored on its owner, as an accessory's is.
6. **Deterministic to the byte:** integer geometry, sorted iteration, ID tie-breaks.
7. **No third-party engineering content shipped:** a maker's drawings and sizes are the user's data; the starter
   parts are generic.

```mermaid
flowchart LR
  PART["Part data<br/>size, depth, mount kind,<br/>front view, holes"] --> GEO["placement_geometry(p)"]
  LS["LayoutSpace / Enclosure /<br/>MountingSurface / Carrier"] --> GEO
  PL["Placement<br/>{device, part, carrier, pose}"] --> GEO
  DEV["Device (schematic)"] --> LBL["layout_label(p)"]
  GEO --> P2D["page_display_list(page, layer, lang)<br/>panel layers"]
  LBL --> P2D
  GEO --> FEAT["surface_features(surface)"]
  WS["Workshop settings<br/>fixing, rail and duct fixing"] --> FEAT
  SF["SurfaceFeature<br/>(by hand)"] --> FEAT
  FEAT --> P2D
  FEAT --> OUT["hole table, template, DXF"]
  GEO --> RT["wire ways and lengths<br/>(12-3d §8, §9)"]
```

---

## 2. Concepts and data

### 2.1 Frames and units

| Frame | Origin and axes | Used by |
|---|---|---|
| Enclosure | its outside bottom-left-rear corner; x right and y up as seen from the front, z towards the door | the surfaces' frames, the wire ways |
| Mounting surface | `frame: Pose3` in the enclosure: `u` right and `v` up as the surface is seen from the side it is worked from (§2.8), `w` towards that side | the page, carrier paths, poses, holes |
| Datum of a surface | the corner of its sheet it is measured from: the surface's own (`MountingSurface.datum`), else the project's (`WorkshopSettings.datum`), else the bottom-left one | the hole table, the drawings for drilling, the view's datum mark |
| Carrier | rail: the start of its axis, `s` along it; duct: the start of its centreline | placement poses |
| Part | the bottom-left corner of its front: `x` right and `y` up as the front is seen, `z` out of the front; a door device's depth runs behind the door. `rail_offset` is the rail clip point in this frame | footprint, front view, holes |

All lengths are `Nm(i64)`; a pose is `Pose3 {t: [Nm; 3], q: [i64; 4] in 10⁻⁹}`, encoded as `{"t":[x,y,z],"q":[w,x,y,z]}`
([05](05-project-format-and-persistence.md) §3). A placement turns by whole quarter turns about `w`, so every
coordinate of the layout is exact integer arithmetic.

### 2.2 Records

The records are those of [03](03-domain-model.md) §16, in `layout/<space-uuid>.jsonl`
([05](05-project-format-and-persistence.md) §2, kind ranks 50 to 58). Each struct of `crates/ew-schema/src/layout.rs`
says its members; what they mean:

| Record | Members | Notes |
|---|---|---|
| `LayoutSpace` | `location` (+CAB), `name?` | one per location's cabinet; `install`, `thermal`, `policy` are kept verbatim until thermal types them |
| `Enclosure` | `space`, `device` (-UC1, which carries the enclosure part), `pose`, `section?` (the cabinet's own size: its part's `sections.enclosure` as the cabinet was set with it, without `plate`; absent: not known) | the enclosure is a device, so its part reaches the parts list by the one path; `section` is written when the cabinet is set (Enclosure…, Change its cabinet…) and only then (§2.8) |
| `MountingSurface` | `enclosure`, `kind: plate \| door \| left \| right \| top \| bottom`, `device?` (a surface part of its own: the plate -UC1-U1), `frame`, `usable` (the sheet's outline in its frame), `edge_margin?` (the strip along a door's or a wall's edge where nothing is cut), `hinge?: left \| right` (a door), `datum?: bottom_left \| bottom_right \| top_left \| top_right` (absent: the project's, `WorkshopSettings.datum`, bottom left when that is absent too), `pe_bond` | one per face of the cabinet (§2.8); the plate is made with the enclosure, every other face the first time a page shows it (§3.1) |
| `Carrier` | `surface`, `kind: rail \| duct`, `part?`, `path` (surface frame), `params` (§2.4), `pe_bond`, `hole_choices` | a layout-only part, counted in the parts list by length; `hole_choices`: its fixing holes moved or left out ([12](12-surface-features.md) §10.4) |
| `Placement` | `device`, `function?`, `part?`, `added?`, `carrier: carrier \| surface`, `pose`, `locked`, `label_at?`, `hole_choices` | §2.3 |
| `SurfaceFeature` | `surface`, `at` (its centre in the surface frame), `hole` (§2.5), `purpose?` (what it is for, in the person's words: "Earth stud"), `cable?` (the cable whose gland it holds, §3.9; delete policy unlink), `for_cable` (made for a cable: true stays when the cable is gone) | a hole a person added: by hand, or a cable's gland he placed; every other hole is derived ([12](12-surface-features.md) §10) |
| `RouteOverride` | none: rank 55 stays reserved | A way is not pinned by hand ([12-3d](12-3d-routing-thermal.md) §8.7). A length typed by hand is `WireOverrides.length` of the wire's carrier connection ([03](03-domain-model.md) §9, [13](13-manufacturing-outputs.md) §3.3), so that it also exists without a layout space |
| `committed_route` | `space`, `wire`, `ends`, `way`, `run` ([12-3d](12-3d-routing-thermal.md) §8.5) | Written only by Route; ID `v5(wire, "route")`; the length is made from `run` and rounded once, when the `WireRecord` is built ([12-3d](12-3d-routing-thermal.md) §9) |
| `RoutingPath` | none: rank 57 stays reserved | No path is drawn by the person ([12-3d](12-3d-routing-thermal.md) §8.7); a door's crossing is derived ([12-3d](12-3d-routing-thermal.md) §8.1) |

A stored way names positions along ducts, not nodes of a graph, so it stays readable after the graph is built again
([12-3d](12-3d-routing-thermal.md) §8.5). Authored layout records get UUIDv7 IDs; a `committed_route` record uses
UUIDv5 over its wire (ADR-0004).

A `HoleChoice` is `{index, offset?, omit}`: the hole of its owner's pattern at `index` (a part's `mech.holes` in its
order; a carrier's fixings counted from the start of its path) moved by `offset` (`u`, `v` in the surface frame) or
left out. A member a build does not know, a kind of a newer format and a carrier of another kind are kept verbatim as
read.

**Moving a layout space.** Move layout to another location… (`layout.space.move`) gives a space a location node that
holds no other space. It sets the new node where the old one was given, never on a device that inherits it: on each
section, page and structure box that gives the space's devices and layout pages the old node (where one gives it to
another space's devices as well, the page or the device itself is set instead), and on each device that holds the old
node itself. Every device that takes its location from these moves with them, placed on the layout or not. The preview
counts and names those devices and lists the sections, pages and boxes it changes; Apply is one step, and one Undo
puts everything back.

The step stands where the cabinet is: on a location's row in Project structure when the location has a layout, on the
layout's own row, on a layout page's row in Pages and on the layout page's background, in Enclosure's split and the
Project menu, and in the command search by "move cabinet" and "move layout" ("kast verplaatsen"). Each opens one form
with the layout filled in (the shown layout page's, else the first, where none is named). Its **To** lists the location
nodes that hold no layout, by code and title, and last **New location**, whose code is typed under it: a code is
taken only by a location in that place (here and in Create enclosure, where the new one stands at the top), so CAB1 is
free where only +H1+CAB1 has it. The node is
made under the old location's parent at once, as its own step, and Apply folds the move into that step, so one Undo
takes back both; Cancel on the card takes the node back. Before Apply the card says, under **What prints otherwise**,
which pages print the new location in their title block ("Pages 901–913 print +CAB2 in the title block's location."),
which devices print it where their tag prints its location (two named, the rest counted), and, when no device or page
stands in the old location any more, that it is left empty and may be deleted on its row; lists, cross-references,
terminal diagrams and wire lists follow and are not listed. The old location stays: deleting it is Merge into's job.
The toast says "Moved the layout of +CAB1 to +CAB2." with Undo. Refused, changing nothing: a location with a layout of
its own ("+CAB2 has a layout of its own. Choose a location without one, or merge +CAB1 into +CAB2."), and a function
named for the location by script ("=A1 is a function, not a location."). Some devices rather than the cabinet: **Move
to location…** on a selection on the layout page gives the devices selected another location (`devices.set_location
{selected}`); their placements stay, and EW-LAY-004 offers its quick fixes.

### 2.3 Placement

```json
{"$k":"placement","id":"019b76da-a97e-7000-8000-00000000017e","device":"019b76da-a82b-7000-8000-00000000002b","part":{"copy":"e427be05-825e-56c5-bfc0-ee9ce5d9122f"},"carrier":{"carrier":"019b76da-a96c-7000-8000-00000000016c"},"pose":{"t":[168200000,0,0],"q":[1000000000,0,0,0]}}
```

This is the sample's -101G1 on rail 1 at s = 168.2 mm. A device in the door sits on the door surface itself, its pose
the bottom-left corner of its front: -102S1 at (255, 465) mm is `"carrier":{"surface":"<the door>"}` with
`"t":[255000000,465000000,0]`.

| Member | Meaning | Rule |
|---|---|---|
| `device` | the placed device | cascade with the device |
| `function?` | one function placed on its own | must belong to `device` |
| `part?` | the part copy of the part use the placement realises; absent: the device's own place, which realises the primary part where that has no added-part number (the rules below, §2.7). A device with a part in the door and a part on the plate has a placement for each: -101Q1's switch on rail 1 and its door coupling handle in the door | EW-LAY-003 if it names no part use of the device |
| `added?` | with `part`, the added-part number of the use it realises (`PartUse.added`, [07-behaviour-libraries](07-behaviour-libraries.md) rule 6), so that two identical auxiliary blocks of one device are two placements; absent: the use of `part` without a number (below) | EW-LAY-003 if the device has no use of `part` with that number |
| `carrier` | a rail, or a surface itself (`{"surface": id}`): the plate, a door, a wall | delete policy forbid (§3.6) |
| `pose` | relative to the carrier | per carrier kind (below) |
| `locked` | left alone by push, swap and auto-fill | — |
| `label_at?` | where a person moved its label (§5.3) | — |
| `hole_choices` | the holes of its part moved or left out ([12](12-surface-features.md) §10.4), each naming the part's hole (`hole`: its centre in the part frame and its kind and size) | a choice stays on its hole when the part's holes are edited or its copy replaced; one whose hole the part no longer has applies to none, and EW-LAY-017 says so with Drop the choices that find no hole |

**A part use is told apart by its part and its number.** A device holds at most one part use without a number per
part copy, and no number twice (EW-INV-027). The uses without a number are the device's own: its own part, the first
of them ([07-behaviour-libraries](07-behaviour-libraries.md) rule 6), and a further part of its own of another copy
(a second part a table row gives the device, an accessory a project made before lists as a part use). Every other use
has a number: an added part, and the second use of a copy the device uses already. A function placed on its own needs
no use of its own: the assignment below takes a use once per function, so it realises its device's use again. The
engine gives the number on every path that makes a use, and none leaves it to its caller:

| Where a use is made | Command | Its number |
|---|---|---|
| Add part… (Properties, the part dialog, J onto a device) | `part.assign` mode `append` | the lowest free one, which the command gives. A device without a main function takes the part as its own, without a number, where it has no part of its own yet (the window calls it the device's part, and Choose part… replaces it), and as an added part with no function made where it has one (EW-INV-002 lets no auxiliary function stand without a main; the window calls it an added part, and Remove part takes it off) |
| Choose part…, Replace part…, a part replaced project-wide | `part.assign` mode `replace` (one use named whole: `from` and `added`, without `added` the use of `from` without a number; without `from`: the own part), `replace_everywhere` (every use of `from`) or `replace_all` | the own part has none; a use replaced keeps its number, and the device's other uses of that part stand as they are; a use without a number does not take a part the device holds as its own already (refused in words), one with a number may (`[P, P#1]`) |
| The Parts row, the strip editor's Part cell, a script | `fields.set` of a device's `parts` | the normaliser `part_numbers`: a use without a number whose copy an earlier use without a number of the device holds takes the lowest free number, in the order of the uses; a list that gives one number twice is refused in words (EW-INV-027) |
| The QET import, the EPLAN imports | `import.apply` | the normaliser `part_numbers`, as above |
| A table import (`ew import csv`) | none: it writes a new project | by the same rule, as a project saved before is read (below), before the project is written |
| A paste, a macro's insert | `edit.paste`, `macro.insert` | as copied; what an older clipboard or macro holds is told apart as a project saved before is read (below), a number it gives twice as well, before the invariants judge it |
| A device made from a part: part-first placing, a new terminal, a cable of a bus line, an enclosure, a blanking plate | `device.place`, `bus.cable.set`, `layout.enclosure.create_from_part`, `layout.enclosure.set_part`, `valve.set_occupancy` | its own part, without one; a share of another device (`device.place` `from_part` with `device`) is an added part with the lowest free number |
| A device joined whole into another | `rep.join_device` | each of its uses an added part with the lowest free number |
| A library copy's update | `library.update` | makes no use: the copy is updated in place under its ID |
| An added block's functions | `part.assign` mode `append` | they carry the block's number (`Function.added`) and make no use of their own |

Which part use a placement realises is one assignment over all of a device's placements (`Device::realised_uses`):
a part use is realised by at most one placement (of the whole device, or of one function placed on its own), and a
placement realises at most one use, whatever the data. Each step goes over the placements by ID and takes no use an
earlier one took:

1. a placement with `part` takes the use of that copy and that number (`added`; absent: the use of that copy without a
   number), else nothing;
2. a placement without `part` is the device's own place: it takes the primary use where that has no number, else no
   use (a device without a part, a strip, one whose own part was cleared) and still carries the device's own pins,
   never an added part's use;
3. a placement left without a use realises nothing: EW-LAY-003, no pins.

**A project saved before** is read with its uses told apart, once, when it opens, before a session shows it: each use
without a number whose copy an earlier use without a number of its device holds, and each use whose number an earlier
use of its device carries (a file edited by hand or by an older script), takes the lowest free number, in the order of
the device's uses, so that one file always gives the same numbers; and each placement that names a part
keeps the use it realised by the steps the project was saved with (where the own use's copy differs, the first use of
its copy that no placement had taken), taking that use's number as `added`. A placement of an added part saved before
the member `added` reads so too. Nothing is marked as changed; the numbers are written with the next save that writes
an edit. A placement that realised nothing goes on realising nothing where another placement still takes its use.

**What a placement stands for** comes with the assignment (`ew_derive::layout::realisation`): the realised use's part;
no part for the device's own place without a use (the unknown square, "—"); the part it names for one that realises
nothing, which its footprint still shows. Every reader takes that part and never the device's primary part: the
footprint, the legend, the Realised part row, Replace part…, the labels, the lists, the checks and the commands that
measure or move a placement. **Whether a device is placed** is one answer as well (`ew_derive::layout::device_placement`):
one of its placements is its place, the own place without a part or the placement that realises its primary use.
Unplaced devices, EW-LAY-001, EW-LAY-003's quick fix and Auto-fill rail ask it, so a part use waiting beside the
device's place is listed and named as a part of the device, never as the device not placed.

`segment` (a strip placed in pieces) and `variant` (a mounting variant) are kept verbatim; neither is built.

| Carrier | Degrees of freedom | Stored pose |
|---|---|---|
| Rail | `s` along the axis; a half turn about `w` | `t = (s, 0, 0)`, the part's clip point on the rail axis |
| Surface (plate, door, wall, top, bottom) | `u`, `v`; a turn of `k · 90°` about `w` | `t = (u, v, 0)`, the bottom-left corner of the part's front before the turn |

What is **never** stored: label text, a footprint, a world position, the unplaced list, outlines, holes, their
numbers. Each is a query (§2.6).

### 2.4 Carrier parameters

| Kind | `params` | Derived | Parts list |
|---|---|---|---|
| Rail | `profile: ts35x7_5 \| ts35x15 \| ts32 \| ts15` | axis, length, its fixing holes from the workshop's rail fixing ([12](12-surface-features.md) §10.3) | its part by length; cut list ([13](13-workshop-lists.md) §9.3) |
| Duct | `width`, `height` (out of the plate), `slot_pitch?`, `cover?` | the label "W×H", the centreline, segment lengths, its fixing holes from the workshop's duct fixing | its part by length per segment; cut list |

The sample's duct is 40 × 60 mm and prints "40×60". Busbar systems are not built.

### 2.5 Part data the layout reads

A part's members are the struct `Part` of `crates/ew-schema/src/library/part.rs` ([07](07-symbols-parts-macros.md)
§2.5). The layout reads `mech` and four sections:

| Member | What it is | Read by |
|---|---|---|
| `mech.width`, `mech.height` | the size of the part's front, as it is seen from the side it is worked from (on a rail: along the rail and up the plate) | the footprint |
| `mech.depth` | how far it stands out of its surface; for a part in a cut-out, how far it reaches behind the door or wall | the depth check ([12-3d](12-3d-routing-thermal.md) §7), the wire ways |
| `mech.mount_kind` | how it mounts (below) | where it fits, EW-LAY-010 |
| `mech.rail_offset` | the clip point in the part frame; absent: the front's centre | the pose on a rail |
| `mech.clearance` | the room kept free around it | the padding while placing, the clearance check |
| `mech.front_shape` | `rectangle` (absent) or `round`: the outline drawn when the part has no imported outline; `round` is a circle of diameter `width` and is allowed only where `width` = `height` | the panel page, the In the cabinet picture of Parts |
| `mech.front_2d` | an outline imported from a maker's DXF drawing, polylines in the part frame; when present it is drawn instead of the shape | the panel page |
| `mech.holes` | the drilling pattern: `PartHole {x, y, hole}` each, its centre in the part frame and its `Hole` | the features of a surface ([12](12-surface-features.md) §10) |
| `sections.enclosure` | outer `width`, `height`, `depth`, `wall`, the `plate` part, and: `doors` (each `{hinge: left \| right, width?}`, left to right; absent: one door over the whole front, hinged on the left), `edge_margin?` (of its doors and walls), `usable_depth?` (the clear depth between the plate and the closed door) | setting a cabinet, which copies it into the enclosure (`Enclosure.section`, §2.8); the legend and the part offers by the part itself |
| `sections.mounting_plate` | its `width`, `height`, `thickness` | the plate surface |
| `sections.cable.outer_diameter` | a cable part's outer diameter | the size of its gland (§3.9) |
| `sections.gland` | a gland part (`kind: gland`): `thread` (M12 … M63), `clamp_min`, `clamp_max` (the cable diameters it seals), `nut?` (the room its nut takes, across its corners) | the gland a cable gets, the pitch of a row of glands |
| `sections.rail`, `sections.duct` | a rail's profile and stock length; a duct's inner size and slot pitch | carriers, cut list, duct fill |

**A `Hole`** is one of:

| Kind | Stored | What it is |
|---|---|---|
| Round | `{"round": {"d": <nm>}}` | a plain hole of a diameter |
| Fixing | `{"fixing": "m5"}` (M3, M4, M5, M6, M8) | a hole for a screw that fixes the part: the shop's setting and the surface decide how it is made ([12](12-surface-features.md) §10.3) |
| Round cut-out | `{"cutout": "d22"}` (16, 22, 30 mm) | the round cut-out of an operator of that class |
| Gland | `{"gland": "m20"}` (M12, M16, M20, M25, M32, M40, M50, M63) | the hole of a metric cable gland |
| Rectangular cut-out | `{"rect": {"w": <nm>, "h": <nm>, "r": <nm>?}}` | a rectangular cut-out, with a corner radius |

A named hole's size comes from the program's table ([12](12-surface-features.md) §10.2), so a part names "a
22 mm cut-out" and the hole table, the template and the DXF print the size the table gives. The text form of a hole
(`Ø 4.5`, `M5`, `22 mm`, `M20`, `92 × 92 R 2`) is parsed by `Hole`'s own parser in `ew-schema`, with its kind, for
the cells of the Holes table in Parts and the command line.

**Where a mount kind fits:**

| Mount kind | Fits | Words |
|---|---|---|
| `ts35x7_5`, `ts35x15`, `ts32`, `ts15` | a rail of a profile the table of §3.3 lets it, on any surface | "TS 35×7.5" … |
| `screw` | a surface itself: the plate, and the inside of a door or a wall | "screw-mounted" |
| `door_cutout` | a cut-out of a door, a wall, the top or the bottom; never the plate or a rail | "in a cut-out" |
| `on_parent` | not placed: it is mounted with its device's other part (a contact block behind its operator) | "mounted on its parent" |
| `none` | not placed | "not mounted" |
| `busbar_adapter` | a busbar system, which is not built: it fits nothing yet | "busbar adapter" |

The 3D model and the connection points in 3D of a part come with the 3D view and are not read by the 2D layout.

### 2.6 Derived queries

The queries are in `ew_derive::layout`; none is stored. Values are integer nanometres in the mounting surface's frame
(`u` right, `v` up), exact, since carriers are axis-parallel and turns are quarter turns. The queries of the wire ways
and lengths are [12-3d](12-3d-routing-thermal.md) §8 and §9's.

| Query | Returns | Policy |
|---|---|---|
| `mountable(dev)` | each part use to place and its primary part, or why the device is exempt (§2.7) | cold |
| `on_machine(dev)` | whether the device stands on the machine, outside every cabinet whatever its location (§2.7) | memo, one set for the project |
| `unplaced(space)` | each device the space's cabinet holds, at its location or at one below it without a layout space of its own ([13](13-manufacturing-outputs.md) §2.1), that is not placed (§2.3) in the row of its primary part, and each further part use to place that no placement realises: `(device, part, whether the device itself waits)`, in natural order of the device's full tag, then the part use's order; a device of another location is never listed | memo |
| `placement_geometry(p)` | the footprint and the outline in the surface frame, the turn, the part the placement stands for (§2.3), whether the footprint is unknown | memo |
| `rail_occupancy(carrier)` | intervals `(s0, s1, placement, device, locked, unknown)` along a rail, sorted, a strip one interval, overlaps kept for EW-LAY-006 | memo |
| `strip_layout(strip)` | a strip's items in mounting order with their widths and places | memo |
| `layout_label((p, page, mode))` | the label text (§5.3) | memo |
| `carrier_geometry(carrier)` | the axis check, the length, a rail's axis and the outline | cold |
| `layout_legend(surface)` | the legend rows (§5.4) | memo |
| `surface_features(surface)` | every hole of the surface with its owners, numbered left to right ([12](12-surface-features.md) §10.4) | memo |
| `surfaces(enclosure)` | the enclosure's six faces (§2.8): for each its kind, the record if it has one (a door record by `door_places`), its size from the cabinet's own section (`enclosure_section`), its page | cold |
| `behind_door(p)` | how far a placement in a door or a wall reaches behind it: its part's depth and the greatest depth of the device's `on_parent` parts | cold |
| `cable_glands(space)` | each cable with an end in the space's location and an end outside it: its gland part (its chosen one, else the proposal) or why it has none, and the `SurfaceFeature` that holds it, if placed (§3.9) | memo |
| `face_things(surface)` | every thing on the surface (§2.9): its kind, its record, how it is held and, where it stands free, its centre from the datum | cold |
| `to_enclosure(surface, pt)` | a point of a surface in the enclosure's front view (`x`, `y`): a door's point lies in front of the plate's point of the same `x`, `y` | cold |

**The footprint.** On a rail the clip point lies on the axis at `s`; on a surface the pose is the front's bottom-left
corner before the turn. A part without `W` or `H`, or a device without a part, has the unknown 20 × 20 mm square about
the pose, and an overlap of that square names the missing size (EW-LAY-006), since moving the device mends nothing. A strip is its terminals and the accessories standing in it side by side (`strip_layout`): the terminals by
`seq` and, after each, the accessories its terminals' parts stand there (`part_accessories`); the accessories a
person added to the strip (`Strip.accessories`: an end plate, a partition plate, a cover, a marker carrier) stand
after the terminal whose `seq` is the greatest not above their `after_seq` (before the first terminal when none is)
and count in the width as those the parts bring do. Its end brackets are not among them: they stand at its ends by
the rail rule (§3.4). A placement
on a duct, or on a rail without a valid axis, has none. A placement of one function prints its device's label
without a ":" suffix. The memo families are in `verify-derived`'s sweep.

### 2.7 The mountable predicate

EW-LAY-001 and the unplaced list need one definition of "a device that must appear in the layout of its location".
`ew_derive::layout::Mountable`, first match wins:

1. A device whose location no cabinet holds (neither it nor a location above it has a layout space) is not considered (the field devices of +FLD: -103M1, -104B1).
2. The device of an enclosure or of a surface is exempt: they are the layout (-UC1, -UC1-U1).
3. A strip with terminals is mountable as one placement without a part (-X1011, -X1021, -X1031).
4. A terminal of a strip, a cable and a device without functions are exempt (-X1011:1, -101W1).
5. **The primary part is to be placed, each further part use whose part goes in a cut-out, and each added part that
   mounts by itself**: the primary part is the first part use whose mount kind is other than `none` and `on_parent`,
   the uses without an added-part number before the added parts. Where no placement without a part is the device's
   own place, its primary use may be an added part, and placing that part by its number places the device; where one
   is, that placement is the device's place, and an added part is placed beside it by its number.
   -101Q1 with its switch (TS 35) and its door coupling handle (in a cut-out) is listed twice until both are placed,
   and a main switch with two identical auxiliary blocks on the rail three times, once per block. A further part use
   of the device's own (of another copy: a second use of one copy has a number, §2.3) on a rail or on screws is placed
   with its device, as projects made before hold it (an accessory listed as a part use of its own).
6. Part uses that are all `on_parent` or `none` are exempt (-201K1-Q1, mounted on its valve terminal), and so is a
   device of a kind that no layout places, whether it has a part or not: a cylinder, a gripper or a drive, a sensor on
   a cylinder or in a line, a flow or check valve (-201M1, -201B1), which sit on the machine or in its lines. Those
   are the kinds whose sheet in Parts has no In the cabinet ([07](07-pneumatic-parts.md) §5.14 rule 8), read by the
   device's main function from the one declaration of the kinds. A part of such a kind that holds a mount kind for a
   cabinet has it placed by rule 5.
7. Part uses without a mount kind are mountable with an unknown footprint.
8. A device without parts whose functions are all of the PE point's FnDef category is exempt as an integral PE
   point.
9. Any other device without parts is mountable with an unknown footprint.

Assembly children are not exempt by being children: "with its parent" holds only through `on_parent`.

**On the machine.** A location is a name: it does not say whether a device stands inside the cabinet that is laid out
under it. A field box laid out under +FLD shares its location with the cylinders beside it, and a cylinder drawn on the
cabinet's page has the cabinet's. For one kind of device the program knows better than the name: an **actuator**
([11](11-actuators-sensors.md) §3.4: a cylinder, a gripper or a drive) stands on the machine, outside every cabinet,
and a sensor mounted on it stands where it stands. The exception is a person's own word: an actuator that has a
placement in a layout, or whose part mounts in a cabinet (rule 5), stands where its location says, as any device. A
motor, a proximity sensor, a flow control or a valve terminal may stand in a cabinet as well as beside it, so for them
the location decides, and a field box is best laid out under a location of its own below the machine's: laid out under
+FLD itself, it is asked a place for every motor of +FLD and a gland for every cable to one (EW-LAY-001 and EW-LAY-018,
whose words say what to do: Move layout to another location… gives the box its own). `on_machine` is read
in one place, where an end lies for a cabinet ([12-3d](12-3d-routing-thermal.md) §8.2), from which the site ends of
wires and tubes, Route, the cable glands, a terminal's right side and what is not fitted in the cabinet all follow.

### 2.8 The surfaces of a cabinet

A cabinet has six faces besides its plate, and each is a surface a device can sit on and a hole can be made in. Each
is drawn as a person sees it from the side it is worked from, standing in front of the closed cabinet:

| Surface | Kind | Sheet | Seen from | `u`, `v` in the enclosure | Words |
|---|---|---|---|---|---|
| Mounting plate | `plate` | the plate part's `width × height`, centred in the enclosure | the front, the door open | `x`, `y` | Mounting plate / Montageplaat |
| Door | `door` | the door's `width` × the enclosure's `height`; one door: the whole front | outside | `x` (from the door's left edge), `y` | Door / Deur; of two: Left door, Right door / Linkerdeur, Rechterdeur; of three or more: Door 1, Door 2 … from the left |
| Left side | `left` | `depth × height` | the left, the door on the right | `z`, `y` | Left side / Linkerzijwand |
| Right side | `right` | `depth × height` | the right, the door on the left | `depth − z`, `y` | Right side / Rechterzijwand |
| Top | `top` | `width × depth` | above, the door's edge at the bottom of the drawing | `x`, `depth − z` | Top / Bovenkant |
| Bottom | `bottom` | `width × depth` | below, the door's edge at the top of the drawing | `x`, `z` | Bottom / Onderkant |

- **The cabinet's own size.** When a cabinet is set (Enclosure…, Change its cabinet…) the enclosure takes its part's
  `sections.enclosure` whole but for `plate` (`Enclosure.section`), and every reader of the body reads that, never the
  part as it is now (`ew_derive::layout::enclosure_section`): the outline around the plate and its centring, the faces
  offered, the plate's place in the assembly list, the room to the closed door (EW-LAY-006, the door verdict), the
  Reaches row. Absent, the size is not known: no outline, a face offered with its size to type, the door room not
  judged. Only setting a cabinet reads its part's section. -UC1's Properties shows it in a read-only **Cabinet** row
  ([16-panels](16-panels.md) §6.1).
- **A surface's size** is the cabinet's when the surface is made (the door's width from `doors`, else the
  enclosure's), and it is the surface's own from then on: Properties shows Width and Height, which he may type. A face
  whose size the cabinet does not give (a cabinet set with a part without a depth) is offered with its size to type
  before it is made. Save or Update of the cabinet's or the plate's part with other sizes leaves every cabinet that
  uses it as it is, body and surfaces, and its question says so under On the layout, with the way to the new sizes
  (Change its cabinet…).
- **Which door a record is.** Door records, left to right by their frame's `x`, each take the door of the cabinet's
  own section not taken yet whose left edge is nearest the record's `x` (of two as near, the left one); a record left
  over takes none and is listed after the doors (`door_places`). So a right door made alone is the right door, and the
  doors of a cabinet whose part grew are still told apart when it is changed.
- **The edge margin** of a door or a wall is the cabinet's `edge_margin` (absent: none, and only the web of
  [12](12-surface-features.md) §10.5 is kept to the edge). The usable area is the sheet less the margin; the
  plate has none. A device's footprint stays inside the usable area (EW-LAY-010).
- **A door's hinge** is the cabinet's (`doors[i].hinge`): one door is hinged on the left unless the part says otherwise;
  of two, the left door on the left and the right door on the right. The page draws it (§5.2); the wire ways read it
  to cross to the door ([12-3d](12-3d-routing-thermal.md) §8).
- **The datum** differs from job to job, so it is a setting: the surface's Properties ▸ Measured from (Bottom left,
  Bottom right, Top left, Top right, or "The project's: Bottom left", which clears it), and for every surface of the
  project at once Project properties ▸ Workshop ▸ Measured from (bottom left when not set), so a shop that
  always measures from the top-left sets it once. The hole table's heading, the template's band and the DXF's origin
  and its `DATUM` layer say which corner it is ([13](13-drilling.md) §9); the page marks it with its "0" (§5.2).
- **Seen from outside, a door lies in front of the plate as drawn:** its `x`, `y` are the plate's, shifted by the
  plate's place in the enclosure, so nothing is mirrored. The door's page shows the plate's footprints behind it on
  the screen (§5.2), and `to_enclosure` gives the depth check and the wire ways the same mapping.

### 2.9 The things on a face

To a person a face holds **things**: a device (on the face itself or on a rail), a rail, a duct, a cable gland and a
hole of his own. He selects, measures and moves them alike ([12-3d](12-3d-routing-thermal.md) §12.6), and the window
names each by its word, never by its record. They stay two records, because they are two facts: a `Placement` says
where a part use of a device stands, and a `SurfaceFeature` says where he made a hole. A gland is a hole made for a
cable: it has no tag, no function and no symbol, and which gland part goes in follows from the cable and the stock
(§3.9), so a part stored with it would be a second copy of a derived one. `face_things(surface)` is the one list of
them, with how each is held: free on the face (a device in a cut-out or screwed on, a gland, a hole), on a rail, or a
rail or a duct itself. A free thing's place is its centre from the surface's datum, on the plate as on every other
face: the one measure Properties, the ghost, the hole table and the assembly list give.

---

## 3. Placement behaviour and rules

### 3.1 Enclosures and surfaces

- **Created from part data.** Enclosure… (`layout.enclosure.create_from_part`) makes the enclosure device (-UC1) with
  its part and the plate surface from the enclosure part's `plate`: its frame centres the plate in the enclosure, its
  usable polygon is the plate rectangle. Sizes are never typed on the page. For a location that has its enclosure the
  dialog draws that enclosure as it is: it names the part the enclosure has and offers no other part, and a script
  that names another is refused in words. **Another cabinet for an enclosure** is one step
  (`layout.enclosure.set_part`): Change its cabinet… in that dialog, or a cabinet chosen in Properties ▸ Part ▸
  Choose… of the enclosure's device, opens a card that names first the cabinet's size before and after ("Cabinet:
  600 × 800 × 250 mm → 800 × 800 × 250 mm", where it changes), then each surface whose size changes and what then no
  longer lies inside its surface (EW-LAY-010), and each door record the new cabinet has no door for ("Right door keeps
  its size and place: the new cabinet has 1 door."), before Apply; Apply gives the enclosure's device the part, the
  enclosure the new part's section as its own size (§2.8), the plate device the plate the new cabinet names (a cabinet
  that names none keeps the plate there is, at its size and place, and the card says so: "The mounting plate keeps
  its size (520 × 720 mm) and its place.") and every surface the layout holds the new part's size, each door record
  framed as the door it is in the cabinet's own section before (§2.8), what stands on a surface keeping its place
  measured from the surface's datum corner, whichever corner that is (the card says which). The card names each plate
  or door that then stands past the new cabinet's outline, read from its frame and its sheet after the change in the
  cabinet's front view as the plate's page draws it, each side with the amount: "Mounting plate then stands 10 mm
  past the right side of the new cabinet." (the starter cabinet's plate, 40 mm in from the left, in a cabinet 550 mm
  wide); a plate larger than the cabinet is said the same way, by its sides. The sides, the top and the bottom are
  framed on the new outline whenever the cabinet knows the lengths they need, so they never stand past it. No check
  rule judges a plate outside its cabinet. Choosing the part the cabinet has, after that part changed,
  gives the part's sizes as they are now.
- **Tags.** The enclosure device and its plate take the numbering scheme's tags, not frozen ones: the enclosure letter
  `UC` with the lowest counter no `UC` tag holds, its tag printing no page since no page draws it ([03](03-domain-model.md)
  §8.2), so `-UC1`; the plate its child `U1` (`-UC1-U1`). An older project keeps its frozen tags.
- **Every other surface is made the first time a page shows it.** The door, the sides, the top and the bottom are
  offered from the cabinet's own section (`surfaces(enclosure)`), and the act that opens a page of one (§3.8) makes
  its `MountingSurface` record from that section in the same undo step. A cabinet whose door holds nothing has no door
  record and no door page. **An existing project's enclosure reads as before:** its plate only; its door is offered
  from its size and made when he opens it. Nothing stored changes its meaning.
- **A project of an earlier version** holds no `Enclosure.section`: a step on open (ADR-0011 amendment 10) gives each
  enclosure the section of the first part use of its device whose part copy has one, as the project holds the copy,
  without `plate`: the size it was drawn with, so it draws as before; no undo step, nothing marked changed, and the
  first saved edit writes it. An enclosure whose device has no such part stays without a size (§2.8).
- **Two doors.** An enclosure part that lists two doors offers Left door and Right door, each a surface of its own
  with its own sheet, hinge, datum and page; a device sits in one of them.
- **Installation context** (`LayoutSpace.install`) and the thermal inputs are kept verbatim until thermal types them.

### 3.2 Rails and ducts

- **Rails** are drawn by two points on a surface, snapped to the plate grid (1 mm fine, 5 mm coarse) and to duct
  edges. The profile comes from the rail part; the axis is a 1-D coordinate `s ∈ [0, L]`.
- **Ducts** are orthogonal polylines with an explicit width and height. A vertex is a corner or, where two ducts
  meet, a T or a cross. Duct and rail lengths in the parts list and the cut list come from the path: the parts list
  prints it exact to the millimetre, the cut list rounds each piece up to the project's cut increment
  ([13](13-workshop-lists.md) §9.3).
- **Typed datum-relative placement.** While Draw rail or Draw duct is active, the options card offers **Start X**,
  **Start Y**, **Length**, **Direction** (Horizontal / Vertical), and **Place**, plus **End X** and **End Y** while
  drawing (`layout.draw_measure`). Coordinates are measured in millimetres from the surface's datum corner
  (§5.1 / `WorkshopSettings.datum`). Entering `Start X`, `Start Y`, and `Length` in the armed state places a one-shot
  segment along `Direction` on **Place** (or Enter); entering only `Start X`/`Start Y` anchors the first point on
  **Place**, after which `Length` or `End X`/`End Y` places the next segment. Typed values stand across pointer movement
  over the canvas until `Escape`, a click, or **Place**.
- **A rail's and a duct's fixing holes** follow the workshop's rail and duct fixing, along the axis and the centreline
  ([12](12-surface-features.md) §10.3). Lengthening a carrier adds holes; a carrier edit that changes how many
  holes it has drops its hole choices, and its preview says so.
- **Moving a carrier moves everything on it**, because placement poses are carrier-relative. A move that makes a
  rail overlap a duct is a finding, never an automatic correction.
- **Free length.** The rail's Properties show its free length `L − Σ occupied intervals` from `rail_occupancy`.

### 3.3 Placing and snapping

`layout.place` and `layout.move` are interactive: while the user drags, the tool computes the snap result each frame
without committing; release commits one transaction, so one drag is one undo step.

**Rail snapping on a 1-D interval model:**

```text
snap_on_rail(rail, device, cursor, mode):
  s_cursor = project(cursor, rail.axis)                 // only rails within snap distance
  require compatible(device.mount_kind, rail.profile)   // else refuse; EW-LAY-010
  w   = footprint.width + clearance.left + clearance.right
  occ = rail_occupancy(rail)                            // sorted (s0, s1, id, locked), padding included
  s   = snap(s_cursor, targets = occupant edges ∪ {0, L} ∪ plate grid ∪ column edges of the rail above)
  match mode:
    Free => nearest gap g in occ with |g| ≥ w, closest to s
    Push => insert at s; shift right neighbours by the overlap, cascading;
            fail if a locked placement or the rail end is reached ("would overflow by x mm")
    Swap => exchange intervals with the occupant under the cursor (same width class or push the rest)
  return pose t = (s_left + clearance.left + rail_offset.x, 0, 0)   // the part's clip point on the rail axis
         and the neighbour poses that changed
```

- Push and swap write the moved neighbours' poses in the **same** transaction, so undo restores the whole row.
- **On a surface** a placement snaps to the plate grid, to the edges and centres of other footprints (so a row of
  pushbuttons lines up) and to duct edges; R turns it by a quarter turn, in a door as on the plate.
- **Mount-kind compatibility** is the table of §2.5 and, for rails, this one (data in `ew_derive::layout`): TS 35
  devices fit TS 35×7.5 and TS 35×15; TS 32 devices only TS 32; TS 15 only TS 15.
- **A refused drop says where the device goes.** A part in a cut-out dropped on the plate or a rail: "-102S1 goes in a
  cut-out of a door or a wall: place it on the door's page", with the toast's Open the door (`layout.surface_page`,
  §3.8). A rail device dropped on a door: "-101F1 mounts on a TS 35×7.5 rail: drop it on a rail".
- **Bulk placement.** Auto-fill rail… (`layout.auto_fill_rail`) offers the cabinet's unplaced devices, then the
  devices without a location, each a row with a tick; Fill places the ticked ones, and a ticked device without a
  location takes the cabinet's location in the same undo step (a refused fill takes it back). The devices marked in
  Unplaced devices start ticked; without marks the **first guess** reads only what the model already holds of a
  device, first match wins: (1) its primary part's mount kind: a rail profile is ticked, any other kind (screwed, in a
  cut-out, on a busbar) is not; (2) it has the cabinet's location: ticked; (3) a function whose FnDef category is field
  equipment (`SensingPosition`, `SensingPressure`, `SensingTemperature`, `FluidSensor`, `CylinderFluid`,
  `MotorRotary`, `ValveTerminal`, `ValveTerminalNode`, `ValveTerminalModule`), or it stands behind terminals in the
  field (every wire from it ends at a terminal's field side, as Give location reads it): unticked; (4) otherwise
  ticked. No data is added to a device. A script names the devices (`devices`: IDs or tags of those offered; another
  is refused in words) or, leaving them out, takes the guess. Schematic order is (page order, row, column) of each
  device's main representation. **`Auto-fill rail` keeps `30 mm` (`30_000_000 nm`) clear at both ends of the rail**,
  placing items (including any leading or trailing strip end brackets) inside `[30 mm, L − 30 mm]` so auto-filled
  devices stand clear of the default `25 mm` M5 fixing screw at each rail end ([12](12-surface-features.md) §10.3).
  Manual placement and moves (`layout.place`, `layout.move`, `layout.place_assembly`) remain unrestricted across the
  full rail `[0, L]`.

### 3.4 Strips, assemblies and group accessories

- **Terminal strips are placed as a whole:** one placement of the strip device; `strip_layout` positions the
  terminals by `seq` with their part widths and the accessories that stand in the strip at their places (the end
  plates its terminals' parts name, after the last terminal that names each, and the strip's own,
  [07](07-symbols-parts-macros.md) §2.5), and recomputes on every strip change. Adding a terminal in the schematic
  lengthens the placed strip in the next derivation; if the rail overflows, EW-LAY-010 reports it.
  A strip that grows by `terminal.insert` or by a new terminal placed in the schematic shifts the items after it on
  its rail by the overlap, cascading as push does (§3.3), in the same transaction: free space after the strip is used
  first, a locked item stops the cascade (EW-LAY-010 then reports the overlap), and past the rail end the positions
  are written and EW-LAY-010 reports `bracket_outside`. The command is never refused for the layout's sake. A strip
  whose footprint is unknown before or after (a terminal without a part, so every `terminal.add`) pushes nothing. A
  strip turned 180° grows left, so it pushes the items before it, leftwards, by the same cascade on the rail's
  coordinates mirrored: the gaps stay the real frame's, so between two strips the bracket of the strip on the left,
  as EW-LAY-010 judges it, a locked item stops the cascade, and past the rail's start the positions are written and
  EW-LAY-010 reports `bracket_outside`. The pushes of one command cascade from one another: each reads the positions
  and the strip widths the transaction holds.
- **Group accessories.** A group is a maximal run of abutting strip placements on one rail. Its end brackets are one
  before the run and one after each strip, so k abutting strips need k + 1. Each strip owns its start bracket, the one
  before it: the bracket between two strips of a run belongs to the strip that follows (where that strip has a bracket
  part), and its strip marker goes there; the strip before it ends at its end plate, and only the run's last strip owns
  the bracket after it (and a strip before one without a bracket part). Every bracket stands against its own strip's
  start, with its own part's width, so the parts list, the rail's drawing and EW-LAY-010 measure the same piece; where
  two strips use brackets of one width nothing moves for it. Between two strips the room is the following strip's
  bracket (`min_gap`); a bracket that does not fit there overlaps the strip before it, and EW-LAY-010 says so, naming
  both strips ("The end bracket before -X1032 overlaps -X1031"). A strip's end brackets are the rail's; the strip only
  chooses their part. Its end bracket (`strip_bracket`) is, first match wins, in the order 1, 2, 4, 3, 5 (2026-12-15):
  1. its own choice (`Device.accessory_choices`) for the `rail_group` accessory its terminals declare (an explicit
     empty choice opts out: no bracket, stopping fallback);
  2. an end bracket (`PartKind::EndBracket`) it holds as a part use (`Device.parts`, for projects made before
     accessories);
  4. the strip's bracket entry (`Strip.accessories` entry of kind `AccessoryKind::EndClamp` or referencing a part
     with `PartKind::EndBracket`): its choice of bracket part where its terminals declare none, and an end bracket an
     older project added by hand. It decides above the declaration, so what a person did by hand wins over what a
     part declares; a 0.4.0 project that added one on a declared strip now counts that part as its brackets, where it
     counted the declared part and ignored the entry. It is counted by the rail's k + 1 rule (two on no rail) through
     `group_accessories`, `strip_assembly` and the parts list, and never as an inner strip accessory: it has no row of
     its own in the strips table;
  3. the non-optional `rail_group` accessory of the first of its terminals (in strip order) whose part names one
     ([07](07-symbols-parts-macros.md) §2.5), resolved to the project's own copy where corrected;
  5. for a strip with at least one terminal and no explicit opt-out, the first part in the project's workshop stock
     (`WorkshopSettings.stock`) of kind `PartKind::EndBracket`.

  An empty choice of an end bracket part opts a strip whose terminals declare none out of steps 4 and 5. The strips
  table shows the brackets as its two End bracket rows (before the first terminal and after the last), their Part
  cell and Replace part… choosing the part: a choice where the terminals declare a bracket, else the strip's one
  bracket entry; Leave off opts out and Take again undoes it. The row reads "chosen for -X1011" when the strip chose,
  "from the workshop stock" for step 5, and "no part chosen" on a strip with terminals that has none.
  An end plate and an end bracket a declaration names are the project's own copy of that item where the project has
  corrected it ([07](07-concepts.md) "Accessories"): the strip is as long and its brackets as wide as that copy, on
  every panel page that shows it. Only when none of these five steps yields a bracket (no stock `EndBracket`, an empty
  strip, or an explicit opt-out) does `strip_bracket` return `None`, leaving the strip with no brackets and declaring
  no bracket width to its rail. A strip on no rail is a run of its own and takes two,
  so the parts list and the assembly list count brackets before a layout is drawn. On the sample, -X1011, -X1021 and
  -X1031 stand on their rails between other devices: two brackets each, six in the parts list. Bridges are no
  accessory of a terminal: their parts are on their `BridgeSpec` connections ([08](08-connections-terminals-cables.md)
  §2.3).
- **Assemblies.** The children of one assembly (the valve terminal -201K1 with its valves -201K1-Q1 … Q4, mounted
  `on_parent`) or of one PLC station on one carrier (-104A1 with its cards -104A1-A1, -A2) are kept contiguous and in
  physical order (`Device.position`, module slot). `layout.place_assembly` places all members abutting; inserting a
  missing member uses push mode. EW-LAY-016 reports gaps and order differences, so the layout cannot contradict the
  station's order.

### 3.5 Part changes and schematic changes

| Event | Effect | Never |
|---|---|---|
| A device's part is replaced (a wider breaker on -102F1) | its placement realises the part use that took the old one's place, whichever command replaced it; `placement_geometry` re-derives the footprint. On a rail the part keeps the edge towards the rail's start, and the items after a wider part shift by what it grew, cascading as a growing strip does (§3.4): free space is used first, a locked item stops the cascade, and past the rail's end the positions are written, EW-LAY-010 reporting either; with `on_rail: unplace` of `part.assign` the placement is removed and the device waits in Unplaced devices, the others unmoved. A part that mounts another way than its carrier takes (a part for a cut-out on a rail) is unplaced. On a surface the part keeps its corner, and an overlap is reported (EW-LAY-006). The part's holes follow, and its hole choices drop. The part dialog says all of it for the part under the cursor before it is done, and offers to take the device off the rail where the rail cannot make room ([07](07-choose-part.md) §5.11) | a placement left naming a part its device no longer has; a neighbour moved that the preview did not name |
| A device is renumbered (-102S1 → -102S3) | the label changes in the same commit; no file under `layout/` changes | stored label text |
| A device is deleted | its placements cascade; the transaction lists them in the preview; its holes go with them | an orphan placement |
| A device's location changes (+CAB → +FLD) | the placement is kept; EW-LAY-004 with its quick fixes | a silent move |
| A terminal is added to a placed strip | the strip grows and the items after it move (§3.4); EW-LAY-010 on overflow | the rail is extended |
| A part use is taken off its device (Remove part, `fields.set` of `parts`, `part.assign` `replace_all`), and none takes its place: an added part, a further use without a number | its placements go with it in the same step, and the toast says so ("EW-GEN-MCB-4 (added part 2) is taken off -102F1, and its placement out of the cabinet layout with it"); undo brings both back. A part added later under the freed number waits in Unplaced devices. Each placement follows the use it realised before the step (§2.3) to the use in its place now, with that use's number: an added part by its number; a use without a number by the same part the engine numbered at its rank in the step (a second use of a copy, §2.3), else by its part, then the rest of those by their order (a replaced own part, which takes a use without a number only); and the toast names the use that left; renumbering an added part through `fields.set` is a removal and an addition (its functions go too), and is said so | a placement left standing for a part that is gone, which a part added later or a block of the same part would take |
| A device's own part is replaced (Choose part, `part.assign` `replace` with or without `from`, `fields.set` of `parts`, a part replaced project-wide), also where an added part uses the same copy | its own placement names the new part; a block's placement keeps its block | the own placement taking over a block |
| A device's own part is cleared (Remove part, `fields.set` of `parts`), with or without added parts | its own placement stays: it is the device's place in the cabinet, not the part's. It names no part, draws what a device placed without a part draws, and carries the device's own pins; no toast. A part chosen again is realised there | the device taken out of the layout; its place taking over an added part |
| A part use a placement names is no longer the device's otherwise (a file edited by hand or made by an older version; two placements naming one use) | EW-LAY-003; the placement realises nothing: no pins, no part use of another copy under its number. A placement without a part beside the device's place realises nothing either and is said as a second place of the device. The quick fix "realise the primary part" is offered where `layout.move` takes exactly the primary use: the device is not placed (§2.3) | a silent retarget; a placement standing for a part never put there |
| A part use is added to a placed device (-101Q1's door coupling handle) | the device is listed in Unplaced devices with the new part until it is placed (§2.7) | an automatic placement |

### 3.6 Carrier deletion

`Placement.carrier` has delete policy `forbid`. `layout.carrier.delete {carrier, then: remove_placements |
rehome_to_surface}` is the only way to delete an occupied carrier. `rehome_to_surface` converts each pose to the
equivalent surface pose, after which EW-LAY-010 reports the devices as "rail device not on a rail". Both are previewed.
A carrier's fixing holes go with it.

### 3.7 Commands

The command reference lists every `layout.*` command with its parameters; what the surfaces and holes add:

- `layout.surface.add {enclosure, kind, door?, width?, height?}` makes one surface of an enclosure from the cabinet's
  own section (§2.8): its frame, sheet, hinge and edge margin. Refused in words: the plate (it is made with the
  enclosure), a face the enclosure has already ("-UC1 has its door already: page 904"), a door the cabinet does not
  have ("-UC1 has 2 door(s); choose one of them"), a face whose size the cabinet was set without and the act does not
  type ("-UC1 was set without a size for its Left side: type its width and height, or give its part the size and
  Change its cabinet…").
- `layout.surface.edit {surface, pe_bond?, width?, height?, hinge?, datum?, edge_margin?}` changes a surface; a size
  that leaves a placement outside the usable area is done, and EW-LAY-010 reports it.
- `layout.feature.add {surface, at, hole, purpose?}`, `layout.feature.edit {feature, at?, hole?, purpose?}`: a hole by
  hand. A hole is refused in words when its text does not parse ("`M7` is no screw size: type M3, M4, M5, M6 or M8")
  or when it lies off the sheet. The general delete removes a feature.
- `layout.hole_choice {placement | carrier, index, offset?, omit?}` moves a derived hole or leaves it out; neither
  given puts it back. Refused: an index the owner has no hole at.
- `layout.place` and `layout.move` accept a surface of every kind, with the fit of §2.5. A placement records the part
  use it realises as `part` and `added` (§2.3): `layout.place {part, added?}` and `layout.move {part?, added?}` take
  the added part `added` names (refused in words where the device has none of that number and part); without
  `added`, the device's own use of that copy where no other placement realises it, else (`layout.move`) the use the
  placement realises where it is of that copy, else the first use of that copy that no placement realises yet, so two
  identical auxiliary blocks are placed one after the other and a third placement is refused as one placed already.
  A row of Unplaced devices, dragged or picked, places the block it names: the place tool carries its number.
  Where a device uses one copy more than once, every text names an added part of it with its number ("-101F1 ·
  EW-GEN-MCB-4 (added part 2)", `use_name`: the number in brackets, so that " · " only ever stands between two names): the Unplaced devices rows, EW-LAY-001 and EW-LAY-003, the assembly
  list's note, and the Realised part row and its choices (one choice per use).
- `layout.shift {things, by}` moves the things named (placements, holes by hand and carriers of one surface) by one
  amount in the surface's frame, all of them or none; `layout.centre {things, x?, y?}` gives every free thing named
  the centre `x`, `y` from its surface's datum, one measure for all ([12-3d](12-3d-routing-thermal.md) §12.6). The
  centre typed for one thing is the same command.

### 3.8 A device in the door

**Opening a surface.** **Door or other surface…** (`layout.surface_page`, Surface… below; the door is what most look
for, so the entry names it) stands visibly in four places: as a direct button in the
Draw tab's `PanelLayout` group (beside Enclosure…, Rail, Duct and Place cable glands, as well as inside the Enclosure
split menu), in a panel page's right-click context menu (`Surfaces` submenu and `Surface…`), in the **Unplaced devices**
navigator's header toolbar, and on the panel page HUD while cut-out devices or glands wait for another face ("5 devices
go in a cut-out: Door"). Surface… asks "Which surface of -UC1?" in a table of the cabinet's surfaces, one chosen:
Mounting plate, Door (or Left door and Right door), Left side, Right side, Top, Bottom, each with its size and its page
where it has one ("Door · 600 × 800 mm · new page"; "Mounting plate · 520 × 720 mm · page 902"). Its Primary names the
act: "Draw on a new page" or "Go to page 902". A face whose size the part does not give shows Width and Height to type.
The refused drop offer Open the door (§3.3) invokes the same action. It goes to the page that shows the surface; where
none does, it makes, in one undo step, the surface record if it has none, a panel layout page after the cabinet's plate
page (the first free folio after it, as New page proposes: 904 on the sample), its view fitted to the sheet (§5.1) and
its legend page (§5.4). The page's title is the surface's words ("Door"). Off a panel page, Surface… asks for the
cabinet first, as Enclosure… does.

**Placing.** He drags a device from Unplaced devices onto the door. The footprint is the part's front; the
features layer shows the cut-out under it (§5.2); the ghost's chip says "-102S1 · X 270 · Y 480" (the centre from
the datum, which the tool's card shows and takes typed; by keys alone, [12-3d](12-3d-routing-thermal.md) §12.7).
Snapping lines the front up with the others' centres and edges; R turns it by a quarter turn. A
placement on a surface shows in Properties its centre from the surface's datum (Centre X, Centre Y, which he may type),
its turn and its part; one in a cut-out adds its front, its cut-out with the hole's number and how far it reaches
behind the door, and a section Holes ([12](12-surface-features.md) §10.6).

**What fits where** is the mount kind (§2.5). A part in a cut-out goes in a door, a wall, the top or the bottom. A
screwed part goes on the plate or on the inside of a door or a wall; its front is drawn dashed on a door's page, which
shows the outside. A rail device goes on a rail of any surface.

**A device with a part in the door and a part on the plate** has a placement for each part use (§2.3): -101Q1's switch
on rail 1 and its door coupling handle in the door. Unplaced devices lists the device once per part to place
("-101Q1 · EW-GEN-HDL-1"). On the door's page the plate's footprints show behind the door on the screen, so the handle
is put in front of its switch. A contact block that is a part use of its own (`on_parent`) is not placed: it reaches
behind the door with its operator (`behind_door`).

**What is said on the page.** A device's tag labels it as on the plate (§5.3); the legend of the door lists the door's
devices with their parts (§5.4). The device's symbol on its schematic page is unchanged; the door is a place of the
layout only.

### 3.9 Cable glands

**Every cable that leaves the cabinet goes through a gland**, but for a pre-assembled one (below), one in each cabinet
it leaves (a cable between two cabinets has two, and placing one says nothing of the other), and the gland is a part he
orders and mounts, so it is a part of the project: the parts list counts it on its cable's line and the legend of the
surface it sits in lists it. It is no accessory of the cable's part, since which gland a cable takes follows from the
cable's diameter and the shop's stock, not from the cable's maker; and it is no device of its own, since it has no tag,
no function and no schematic symbol.

- **Which cables.** A cable with an end in the cabinet's location and an end outside it (another location, or an
  external point) gets one gland in that cabinet; a cable between two cabinets one in each. On the sample -101W1 (the
  supply, from outside) and -103W1 (to the motor +FLD-103M1) get one; -105W1 runs from -104A1 to -201K1 inside +CAB and
  gets none. A field wire that is in no cable gets none. **A pre-assembled cable**
  ([08](08-numbering-terminals-cables.md) §7.3) is asked for none: a moulded plug does not pass a gland, and the leads
  of a machine's sensors come in side by side through an entry they share, which the shop chooses and no cable's
  diameter tells. It takes a gland only where a person chooses one in its Gland row, or where a gland hole was placed
  for it already, and that gland is then proposed, counted and checked as any cable's. The entry the leads share is a
  hole by hand (below) or a device in a cut-out.
- **Which gland** (`cable_glands`): the cable's own choice (`Device.gland`, set in its Properties), else the first gland
  part of the workshop stock ([07](07-symbols-parts-macros.md) §2.5) whose clamping range holds the cable part's outer
  diameter. The generic glands of the starter library (M16 … M40, their ranges unchecked) are the stock of a new
  project, so a shop with its own glands puts its maker's first; the clamping ranges are the gland parts' data and the
  hole of a thread is the table of [12](12-surface-features.md) §10.2, one home each. -101W1 (11 mm) and
  -103W1 (10.5 mm) both take EW-GEN-GLD-M20. Without one the cable says why: "the part EW-GEN-CBL-17 gives no
  outer diameter" or "no gland of the stock seals 23 mm", each with what to do (Edit part…, Choose gland…).
- **The glands wait to be placed** as devices that go in a cut-out do: Unplaced devices lists them under Glands, each
  by its cable's tag with its gland part and "gland M25" (or its blocking reason when none can be proposed), and
  **Place cable glands** (`layout.glands_place`) stands visibly in the Draw tab's `PanelLayout` group, in the panel
  page's right-click menu, in the **Unplaced devices** navigator's header toolbar (and its Glands group context menu),
  and on the HUD of a panel page ("2 glands to place: Bottom" on plate/door; "Place cable glands" on a side, top or
  bottom). He drags one or several selected from Unplaced devices (in either tree or table mode, [16](16-panels.md)
  §5.2), presses Enter or double-clicks a gland row to arm `tool.place_glands`, or clicks Place cable glands onto the
  bottom, top or a side. Several dropped together stand in a row from the drop to the right, in the list's order, each
  **at the pitch the program proposes so that the nuts clear each other**: half of each neighbour's nut and the
  workshop's web between holes (`nut` absent: 1.4 × the thread). A single gland snaps to the row of the glands placed
  already at that pitch; any other drop goes to the layout grid measured from the face's datum, so the drill reads
  whole millimetres. While the row is dragged over the page, the outline of each gland's nut, in that row, floats
  under the pointer, as a device dragged from Unplaced floats its footprint. One drop is one undo step
  (`layout.glands_place {surface, at, cables}`). Without a drop (the button, Place next) the row starts to the right of
  the glands placed on the face already, else in a row beyond them, else 40 mm in from the datum or as much more as the
  nut needs to keep the edge margin and the web between holes (`gland_start`): what the program places by itself makes no
  EW-LAY-012 of its own where the sheet has the room.
- **Per-reason gland diagnostics.** Whenever `layout.glands_place` or `tool.place_glands` is disabled or refused, the
  reason names the exact cause and remedy rather than a generic "no glands" message:
  - *Wrong surface kind* (plate or door): `"A gland goes through a wall of the cabinet: place it on the bottom, the top or a side."`
  - *Missing cable diameter (`NoGland::NoDiameter`)*: names the cable and part (`"-103W1's part EW-GEN-CBL-17 gives no outer diameter: set Outer diameter in Parts or choose a gland in Properties."`).
  - *No stock gland seals the cable (`NoGland::NoneSeals { od }`)*: names the cable and outer diameter (`"No gland in workshop stock seals -103W1 (23 mm): add a matching gland to stock or choose one in Properties."`).
  - *Location mismatch*: when the project has cables but none crosses the cabinet's location boundary (`"No cable enters or leaves +CAB: check the locations of the devices at each cable's ends."`).
  - *Pre-assembled cables only*: `"The cables that leave +CAB are pre-assembled, so no gland is asked for them: choose
    one in a cable's Properties (Gland) where it takes its own."` / `"De kabels die +CAB verlaten zijn voorgemonteerd,
    dus er wordt geen wartel voor gevraagd: kies er een in de eigenschappen van een kabel (Wartel) als die een eigen
    wartel neemt."`
  - *Already placed*: when every crossing cable already has a placed gland (`"Every cable gland for +CAB is already placed."`).
  - *No cables in project*: `"This project has no cables yet."`
  When several cables are blocked for different reasons, the toast/tooltip states the first with a count of the rest ([16a](16a-components.md) §6.10).
  The same reason stands without being asked where he looks for the glands, on the page of a side, the top or the
  bottom, also while other glands wait: the page's HUD says it counted after the glands that wait ("1 gland to place ·
  1 cable leaving this cabinet has no outer diameter on its part."), and the lines above the rows of Unplaced devices
  name each such cable with its reason, with the way to its cure, Edit part… at the cable's outer diameter for a cable
  without one, New cable gland… (a gland's sheet in Parts) for a diameter no gland of the stock seals. Where no cable
  leaves the cabinet the HUD and the line say that.
- **A cable's Gland row** in Properties says, under the row, why the cable has no gland, in the same words: its part
  gives no outer diameter, no gland of the stock seals it, it is pre-assembled and none is asked for, it stays inside
  its cabinet and needs none, an end of it is open or on a device without a location, or it has no end in a cabinet and
  needs none.
- **What a placed gland stores** is a `SurfaceFeature` with its `cable`, `for_cable` and its `hole`, the hole of its
  gland's thread when he placed it: a hole he has drilled is a fact, so it does not change behind him when the cable
  does (a value frozen on purpose, which the check holds against the derived one).
- **The day after.** A cable that comes to leave the cabinet is one more gland to place, and EW-LAY-018 says so. A
  cable whose gland changes (a thicker cable: M32 now) keeps its hole, and EW-LAY-018 says "The gland hole of -103W1 on
  the bottom is M25; its gland is now M32", with Take M32. A cable deleted, or no longer leaving the cabinet, leaves its
  hole without a cable, and EW-LAY-018 says "The gland hole H2 on the bottom serves no cable", with Remove the hole and
  Keep it as a hole (it becomes one by hand). Moving the cable's end does not move its gland.
- **A gland by hand** (Add hole here…, Kind Gland) stays possible: a spare entry, a breather. It has no cable and no
  part in the parts list.
- **Where he sees it.** The cable's Properties, under Part, have the row Gland: the gland part with its chip
  "proposed for 12.5 mm" (or none: chosen), typed over with another gland part of the project to choose it and emptied
  to take the proposal back; without one the chip says why ("no gland of the stock seals 23 mm"). The row Gland hole
  names its hole, such as "H7" with "on page 905", or is empty with "not placed" (EW-LAY-018's Place on the bottom and the
  bar's Place cable glands place it). A cable that does not leave the cabinet has neither row. On the page
  a placed gland is drawn as its hole with its cable's tag as its label; the hole table's For column names the cable.

---

## 4. Layout checks (EW-LAYOUT)

The rule IDs, final severities and numeric codes are registered in [15](15-checks-revisions-collaboration.md) §4.5.4
(family EW-LAY, class 130, e.g. EW-LAY-011 → `130011`); EW-LAY-012 … 017 and 020 … 026 are this document's
additions to the 02b set EW-LAY-001 … 011. Online rules are memoised
`checks(scope)` queries per surface or carrier (arch §12, ADR-0019); 3D collision and routing rules are Class II and
show their revision stamp.

| Rule | Finding | Severity | Mode | Release | Implementation | Quick fix |
|---|---|---|---|---|---|---|
| EW-LAY-001 | A part use to place (§2.7) without a placement in the layout space of its location (FR-LAY-017, FR-CHK-039); a device with two such part uses is reported for each one not placed. A device without a part, or whose part names no mount kind, may stand outside the cabinet, and its finding says so: "-103M2 is not placed in the layout of +CAB: place it there; where it stands outside the cabinet, give it the location it stands in, or give the cabinet a location of its own, best below +CAB" / "-103M2 is niet geplaatst in de layout van +CAB: plaats het daar; als het buiten de kast staat, geef het dan de locatie waar het staat of geef de kast een eigen locatie, liefst onder +CAB" | warning; error at release, but a further part use (a door coupling handle) a warning at release too, so a project made before a door could hold it releases as it did | online, release | MVP | `unplaced(space)` | open unplaced list; place on active rail |
| EW-LAY-002 | Placement without device | structural (cascade) | prevent | MVP | invariant; on lenient import an unmatched QET rectangle becomes a layout graphic, never a placement | — |
| EW-LAY-003 | Placement's part use is not on the device (FR-LAY-059) | error | online | MVP | (`Placement.part`, `Placement.added`) ∉ `device.parts` | realise primary part |
| EW-LAY-004 | Device location not in the cabinet: neither the layout space's location nor one below it that has no layout space of its own | warning | online | MVP | structure query | remove / move placement |
| EW-LAY-005 | CP3D pattern does not cover the device's physical schematic CPs (after the macro mapping table) | error (blocks routing of affected wires) | online | 1.0 | designation multiset per function | open macro editor; add mapping entry |
| EW-LAY-006 | Overlap or collision: 2D footprints per surface (MVP); the closed door, by number ([12-3d](12-3d-routing-thermal.md) §7, 1.0); solids with the 3D view | error | online, release | MVP / 1.0 | §7 | — |
| EW-LAY-007 | A footprint or a duct inside a device's clearance zone, with the side and the amount ([12-3d](12-3d-routing-thermal.md) §7) | warning | online, release | 1.0 | zones from `placement_geometry` and `mech.clearance` | — |
| EW-LAY-008 | A duct over the shop's fill limit where it is fullest ([12-3d](12-3d-routing-thermal.md) §8.6) | warning | online, release | 1.0 | `duct_fill` | — |
| EW-LAY-009 | Retired: a wire without a way is named by Route's preview and its Properties and counted by EW-MFG-001 ([12-3d](12-3d-routing-thermal.md) §8.2, §9) | — | — | — | — | — |
| EW-LAY-010 | Carrier compatibility: mount kind ≠ carrier profile; a part in a cut-out on the plate or a rail, a rail or screwed part in a cut-out; pose off the carrier; outside the usable area (a door's or a wall's less its edge margin); rail or strip overflow | error | online | MVP | pose and occupancy validation | move to compatible carrier |
| EW-LAY-011 | Ways that no longer hold, one finding per moved device or changed duct ([12-3d](12-3d-routing-thermal.md) §8.5) | warning; error at release | online, release | 1.0 | `route_status` | Route |
| EW-LAY-012 | Holes too close: two holes of a surface closer than the workshop's web between holes, or a hole closer to the edge than the edge margin and that web, or off the sheet ([12](12-surface-features.md) §10.5) | warning | online, release | — | `surface_features` | — |
| EW-LAY-013 | Door-swing collision, with the angle | error | II | 1.x | sweep (FR-LAY-031) | — |
| EW-LAY-014 | Pre-assembled cable route longer than its length minus connector allowances | error | II | 1.0 | FR-LAY-050 | choose a longer cable part |
| EW-LAY-015 | Wire in a duct whose class set excludes its segregation class (manual or pinned paths) | warning / error by policy | online | 1.0 | FR-LAY-048 | re-route |
| EW-LAY-016 | Assembly or rack members not contiguous or not in physical order on their carrier (FR-LAY-061) | warning | online | MVP | `carrier_order` vs `Device.position` | reorder by position |
| EW-LAY-017 | Holes not known: a part placed in a cut-out or screwed to a surface has no holes, or the device placed there has no part; one finding per part, naming its devices ([12](12-surface-features.md) §10.5) | warning | online, release | — | `surface_features` | Edit part… (Parts at the part's Holes); for a device without a part, Choose part… |
| EW-LAY-018 | Cable gland: a cable that leaves the cabinet has no gland placed (error at release; a pre-assembled cable only where a gland is chosen for it, §3.9); its gland is not known (no outer diameter, no stock gland seals it); a placed gland's hole differs from its gland's; a gland hole serves no cable (its cable gone, or no longer leaving the hole's cabinet); one finding per cable and cabinet | warning; error at release for one not placed | online, release | — | `cable_glands` | one per finding: Place on the bottom (not placed); Edit part… (no outer diameter); Choose gland… (none seals it: the cable's Gland row); Take M32 (differs); Remove the hole (serves no cable); Keep it as a hole is the selected gland hole's context menu entry (`layout.feature.edit {for_cable: false}`), as a valve's other offers are its own menu's |
| EW-LAY-021 … 026 | Placement rules (FR-LAY-033/034): thermal zoning, EMC segregation distance, operator height, door mass, cable-entry zone, handle-axis alignment; EW-LAY-020 (depth containment) is retired, the closed door being EW-LAY-006's ([12-3d](12-3d-routing-thermal.md) §7) | warning | online | 1.0 (Could) | rhai/Rust rules with constants as data, `verified` flag | — |

Rule constants (fill limits, clearances, heights, segregation distances) ship with a `verified` flag; an
unverified constant reports at most a warning (FR-CHK-046).
