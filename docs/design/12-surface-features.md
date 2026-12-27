# Panel layout: 2D, 3D, routing, wire lengths and thermal: surface features, drilling and cut-outs

A chapter of [Panel layout: 2D, 3D, routing, wire lengths and thermal](12-panel-layout.md), whose table says where each section lives.

---

## 10. Surface features, drilling and cut-outs

**What the panel builder gets.** Every hole and cut-out he must make in each surface of his cabinet (the plate, a
door, a wall, the top, the bottom), from what is placed on it and from what he added by hand, numbered in the order he
makes them; and from that one list the hole table, a template to print at full size and a DXF for a machine
([13](13-drilling.md) §9). Nothing of it is stored but the holes he added and the holes he moved or left
out.

### 10.1 The journey

1. **First job.** His schematic is done and the plate page 902 is laid out. Unplaced devices lists the pushbuttons and
   lamps with Mount "in a cut-out". He drags -102S1 onto the plate; the drop is refused: "-102S1 goes in a cut-out of
   a door or a wall: place it on the door's page", and the toast offers Open the door.
2. Open the door makes page 904 "Door", the door of -UC1 at 1:5 with "Door, seen from outside" under it, the hinge
   ticked on the left edge, the 30 mm edge margin dashed, the datum "0" at the bottom-left corner, and on the screen
   the plate's devices faint behind the door; and its legend page 904.1.
3. He drags the five buttons and lamps onto the door from Unplaced devices; each lines up with the others' centres;
   the 22 mm cut-out shows dashed under each front. He gives -101Q1 its door coupling handle (Properties ▸ Parts ▸
   Add part…) and drags the handle from Unplaced devices onto the door, in front of the faint switch behind it.
4. Check project says nothing: the starter parts carry their holes. Had his own lamp part none, EW-LAY-017: "The part
   MY-LAMP-1 of -102E1 goes in a cut-out but has no holes, so the door's hole table lacks it: give it its holes (Front view
   and holes)" with Edit part….
5. On the part's sheet in Parts, under **In the cabinet**, he sets Front Round and adds a hole: Kind Round cut-out, Size 22 mm, X 15,
   Y 15. The preview draws the front and its cut-out.
6. On 902 he right-clicks near the plate's bottom-right corner: **Add hole here…** asks Kind Fixing, Size M6, For
   "Earth stud", with X and Y from the click; Add puts it there.
7. The HUD says "2 glands to place: Bottom". Bottom makes page 905 (the bottom seen from below, the door's edge at the
   top). Unplaced devices lists under Glands "-101W1 · gland M20" and "-103W1 · gland M25"; he selects both and drops
   them near the bottom's left: they stand in a row 35 mm apart, so their nuts clear each other
   ([12](12-placement-pages.md) §3.9). -103W1's Properties say "Gland: EW-GEN-GLD-M25, proposed: 12.5 mm, in its 9 …
   16 mm · Bottom of -UC1, H2". His shop measures this job from the top-left: Project properties ▸ Workshop ▸ Measured
   from: Top left, once for every surface (a surface's own Measured from, in its Properties, still wins).
8. Output ▸ Workshop ▸ **Hole tables** opens page 915: the plate's 10 holes, the door's 8 and the bottom's 2, each
   with its number, its X and Y from the corner the surface's heading names, what to make ("Ø 4.2, tap M5", "Ø 22.3",
   "Ø 25.5") and what it is for (a rail, a device, a cable).
9. Output ▸ Workshop ▸ **Drilling…** lists the plate, the door and the bottom with their hole counts and sheet counts;
   Export writes "+CAB Door template.pdf", "+CAB Door.dxf" and the others' files. He prints the door's template at 100 %,
   measures the 100 mm bar, tapes the five sheets at their crosses, lays the template into the door's top-left corner,
   centre-punches through the crosses and punches the 22 mm holes.
10. **The day after.** He moves -104E2 10 mm to the right: the hole table, the template and the DXF follow; the door
   record is unchanged and only the placement moved. A rail lengthened by 100 mm gets its fourth fixing hole. A new
   cable to a sensor in the field is one more gland to place; -103W1 given a thicker part keeps its M25 hole and
   EW-LAY-018 offers Take M32. **The tenth job:** his parts carry their holes and his basic project sets the workshop's
   hole rows once (§10.3); he lays out the door and the bottom and goes straight to step 8.

### 10.2 The sizes of the named holes

A part and a hole by hand name a hole by its kind ([12](12-placement-pages.md) §2.5); the size made is data of
`ew_derive::layout` (one table, with its source and whether it was checked against it):

| Hole | Made as | Source | Checked |
|---|---|---|---|
| Round cut-out 16, 22, 30 mm | Ø 16.2, Ø 22.3, Ø 30.5 mm | the mounting holes of control-circuit devices, IEC 60947-5-1 | no |
| Gland M12, M16, M20, M25, M32, M40, M50, M63 | Ø 12.5, 16.5, 20.5, 25.5, 32.5, 40.5, 50.5, 63.5 mm: the gland's thread and 0.5 mm | the clearance hole of a metric cable gland (EN 62444; ISO 261 threads) | no |
| Fixing M3, M4, M5, M6, M8, tapped | Ø 2.5, 3.3, 4.2, 5.0, 6.8 mm and the tap | the tap drill of the coarse thread (ISO 261 pitch, DIN 336) | no |
| Fixing, through | Ø 3.4, 4.5, 5.5, 6.6, 9.0 mm | ISO 273, medium clearance | no |
| Fixing, self-tapping screw | Ø 2.7, 3.7, 4.6, 5.5, 7.4 mm | a thread-forming screw's pilot hole in sheet steel, about 0.9 × the thread | no |

Where a person meets a size from this table (the hole's Properties, the Drilling… dialog) it says "from the program's
table, not checked against its standard". A shop whose punch differs types a round hole of its own size. The cable
diameters a gland seals are not this table's: they are each gland part's data ([12](12-placement-pages.md) §2.5, §3.9).

### 10.3 What a fixing and a carrier become

- **A fixing hole** of a part on the mounting plate is made as the workshop's **Fixing holes** setting says (Project
  properties ▸ Workshop): Tapped (the default), Self-tapping screws, or Through, with a nut. In a door, a wall, the top
  or the bottom it is a through hole: the screw goes through the sheet.
- **A rail** is fixed on its axis and **a duct** on its centreline as the workshop's Rail fixing and Duct fixing say
  (a screw size, at most how far apart, how far from each end; absent: M5, 300 mm, 25 mm for a rail and M4, 300 mm,
  25 mm for a duct, the program's assumption, unchecked): along each straight piece, a duct's as its butt joints cut
  it ([12](12-panel-pages.md) §5.2), of length `L`, one hole at the
  given distance `e` from each end and `n − 2` between them, evenly spaced, `n = ⌈(L − 2e) / p⌉ + 1`, each place
  rounded to the whole millimetre (half up). A piece shorter than `2e` gets one hole at its middle. The sample's
  470 mm rails and duct have three holes each, at 25, 235 and 445 mm from their start.
- **Where he sets them:** Project properties ▸ Workshop has the rows Fixing holes, Rail fixing and Duct fixing (each
  with Screw, Maximum hole spacing and From each end, shown at their defaults while unset), Web between holes (5 mm unless
  set) and Measured from (§10.1 step 7), each one `project.settings.set` (`workshop.fixing`,
  `workshop.rail_fixing.pitch`, …, `workshop.min_web`, `workshop.datum`) and one undo step. A fixing set back to its
  defaults is stored as none, so a project reads as it did until he changes one. A value that cannot be is refused in
  words: a web of nothing or less ("0 mm is no web between holes"), a pitch below 1 mm ("0.5 mm is no distance
  between fixing holes: give at least 1 mm"), a pitch longer than the project's longest
  rail or straight run of duct (its holes would stand at the ends only), a distance from the ends below nothing.
- **A changed fixing moves the holes of every rail or duct of its kind**, and a duct that comes to meet another, or no
  longer does, moves the holes of the pieces it cuts. A hole he moved or left out is a choice by
  its index along the path (§10.4). While the rail or duct is cut to the same pieces its choices stay, wherever it or its
  neighbours go. Where its pieces get other lengths, by whatever he does to it or to another duct, they are reset; of a
  changed fixing, those whose hole no longer stands where it stood (the first hole stays, and a new screw moves none).
  The reset is in the same undo step, and a toast, or the card of the change before Apply, says so: "1 hole moved or left
  out on rail 2 is reset: the fixing holes stand elsewhere now". A hole moved or left out never lands on another fixing
  hole in silence.

### 10.4 The features of a surface

`surface_features(surface)` (memo per surface) is every hole of the surface but those of a device or a cable that is not
fitted ([03](03-foundations.md) §4.2), each with its centre in the surface frame,
its `Hole`, how it is made, its owners and its number:

1. **From each placement on the surface**, its part's `mech.holes`, turned with the placement and moved to its pose.
   A strip, a part on `on_parent` and a part without holes give none.
2. **From each rail and duct on the surface**, its fixing holes (§10.3).
3. **Each `SurfaceFeature`** of the surface: a hole by hand, its `purpose` its owner; a cable's gland, its cable its
   owner and its stored hole its size ([12](12-placement-pages.md) §3.9).
4. **The choices** of a placement or a carrier apply: a hole moved by its `offset`, a hole left out (`omit`).
5. **Holes that meet merge:** two holes made the same way whose centres lie within 0.5 mm of each other are one hole
   with both owners (two parts sharing a fixing). Two glands' holes never merge: each cable passes a hole of its own, so
   two on one place stay two and EW-LAY-012 reports them. Place cable glands never puts a gland on another: on a full
   face it goes on beside the last over the edge margin and says so, and refuses where none fits.
6. **The numbers run left to right:** by the centre's X on the surface as its page shows it, then by its Y from the
   bottom, whatever tool makes the hole, so that a person reads a face's numbers in its drawing and its hole table in
   the order they stand. H1 … Hn; ties by the owner's ID. The number follows the hole while the surface does not
   change, and is never stored.

A hole's owner is said in words: a device by its tag ("-102S1"), a rail or a duct by its label ("Rail 1"), a hole by
hand by its purpose ("Earth stud"), a gland by its cable ("-103W1"), else by its kind ("Gland M20").

### 10.5 What he is told

- **EW-LAY-012 Holes too close** (warning): two holes of a surface whose edges are closer than the workshop's **Web
  between holes** (absent: 5 mm, the program's assumption), or a hole closer to the sheet's edge than its edge margin
  and that web, or a hole off the sheet. It names both: "The cut-out of -104E2 is 3 mm from the cut-out of -104E1 on
  the door: keep at least 5 mm between holes (Project properties ▸ Workshop ▸ Web between holes)"; "The cut-out of
  -102E1 lies 12 mm from the door's top edge, inside its 30 mm margin".
- **EW-LAY-017 Holes not known** (warning), once per part with its devices: a part placed in a cut-out or screwed to a
  surface whose `mech.holes` is empty, or a device placed there without a part. "The part MY-LAMP-1 of -102E1 and
  -104E1 goes in a cut-out but has no holes, so the door's hole table and drawings lack them: give the part its holes
  in Parts (In the cabinet)", with Edit part…; "-102E1 has no part, so its cut-out is not known: choose
  its part", with Choose part…. A rail device needs no holes and is never reported.
- **EW-LAY-018 Cable gland** (warning; error at release for a gland not placed): [12](12-placement-pages.md) §3.9.
- **The depth behind the door** is the depth check's ([§7](12-3d-routing-thermal.md#7-collision-and-clearance)): it reads `behind_door` and the
  enclosure's usable depth.

### 10.6 Where he sees and changes holes

- **On the page**, the features layer draws every hole ([12](12-panel-pages.md) §5.2); a click on a hole by hand
  selects it, a click on a derived one selects its owner, whose holes are drawn highlighted.
- **Properties of a placement or a carrier** has a section Holes: one row per hole of its pattern, its number, X and Y
  from the datum, how it is made, and Leave out. Typing X or Y moves the hole (`layout.hole_choice` with the offset);
  the row then says "moved" with Reset. A hole left out is drawn nowhere and listed nowhere.
- **Add hole here…** (the panel page's context menu; `layout.feature_add`): a form, "Add a hole to the door", with
  Kind (Hole, Fixing, Round cut-out, Gland, Rectangular cut-out), Size (its choices for a named kind, a length for a hole, width ×
  height and a corner radius for a rectangle), Centre X and Centre Y from the datum (the click's point, on whole
  millimetres) and For.
  Add is one `layout.feature.add`. A hole by hand drags with Select (1 mm steps, 5 mm with the coarse grid, free with
  Shift; its outline follows the pointer, and the drop is one `layout.feature.edit` of its centre, the rules of a hole
  running as after typing its centre), shows in Properties its Place (Centre X, Centre Y, `layout.centre`, §12.6), then
  Kind, Size and For, each typed through `layout.feature.edit`, and Made, read-only: "Manually", or "For the gland of
  -103W1" with Select the cable for a cable's gland. Delete removes a hole of his own and takes a gland off (§12.6).
- **Properties of a surface** (a click on its outline or its free area): Width, Height, Hinge, Edge margin, Measured
  from (Bottom left, Bottom right, Top left, Top right, or "Project default: Bottom left"; the project's is Project
  properties ▸ Workshop ▸ Measured from), the count of its holes with Hole table, and its page.

**Left out**, each with its reason ([backlog-later](../plan/backlog-later.md)): the anti-rotation notch of a 22 mm
cut-out (no starter part needs one); slots, keyholes and free outlines as holes; a hole under another device as a
finding (a rail's fixing under its devices is the normal case, so the rule would mostly be noise); importing a maker's drilling pattern from his DXF; NC formats of punching
machines (no specification read).
