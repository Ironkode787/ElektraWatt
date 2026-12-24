# Manufacturing outputs: the cabinet in the rework list

A chapter of [Manufacturing outputs](13-manufacturing-outputs.md) §3.5: how the rework list names what changed on the
mounting plate, on the other faces of the cabinet, on its rails and in its strips, and what is set on a device
(`ew_derive`, `rework/cabinet.rs` and `rework/settings.rs`).

---

## 3.5 The rework list: the cabinet's work

### 3.5.1 The cause

Before this, `ew_derive::rework` compared four things of the two states: the wires (by ID, else by their two ends), the
labels (by set and target), the parts of the devices (by device) and the tubes. The layout's records were read for one
purpose only, to say where a device stands whose label is new or gone (`ReworkItem::places`). So:

- **a place was a word on a row, never a thing that is compared.** A device whose label stayed had no row, wherever it
  went; a terminal's row did not say where in the strip it goes; a wire at a device that moved read as a wire whose
  length is merely stale;
- **what has no label and is no wire was not seen**: a rail, a duct, a hole, an enclosure, a device without a part;
- **the names the drawings give these things are no key.** Holes, rails and ducts are numbered by where they lie
  ([12](12-surface-features.md) §10.4). Move one lamp along a door and H4 is another device's hole; add a duct and
  every hole of the plate has a new number. A comparison by number would report the whole plate.

The missing concept is **the state of the metal**: what stands where, and which holes are in it, compared by the record
and by the place, never by the number.

### 3.5.2 The same thing in both states

1. **A device** is the same by its ID (as today). Its places are its placements, paired by what each realises (the
   placement's ID, else the same function and added-part number, else in order, never the device's own place with that of
   an added part): a device taken off and placed again is the same device. **Each place is compared, not each device**: a
   main switch and its door handle are two. A terminal strip is there while it holds terminals: one that gets its first
   is new, one that loses its last is gone.
2. **A face** (the plate, a door, a side, the top, the bottom) is the same by the ID of its surface. Its **metal** is new
   when the device that bears it (the plate's own, else the enclosure's) is new, is another device than in the release
   or has another part of its own.
3. **A rail or a duct** is the same by its ID; else one that is gone and a new one on the same face, of the same kind,
   part and length, are one: the pair that lies at the same place first, then in legend order. (A person who deletes a
   rail and draws it again has not changed the cabinet: the rule wires have, §3.5.)
4. **A hole** has no identity but its place: a hole now is the hole of the release that lies within 0.5 mm of it on the
   same face with the same `Hole`, whoever it was for. Metal does not know its owner: a lamp put in the hole a removed
   lamp left needs no drilling.
5. **Everything is compared in the frame of its face, a thing on a rail along its rail** from the rail's start as it is
   measured now; 0.5 mm is the least that counts (`MEET`, the one tolerance). So another corner to measure from
   (`workshop.datum`) is no change, and a rail that moved with everything on it is one row, the rail's.
6. **What the release does not know is unknown, not absent.** A cabinet or a face the release's layout has no record of
   is not compared for what was there already, and the closing line names it (3.5.5). A placed thing that keeps its place
   and its part gets no hole rows where the release knows no hole of it (an archive of a program that did not have hole
   patterns, a part whose holes were typed later). A rail or a duct that keeps its place and length gets hole rows only
   for a hole choice that changed, never for another workshop fixing: it is fixed already.

### 3.5.3 The rows

Every row prints under Action, the thing under No. (a tag, "Rail 1", "Duct 2"), and the rest under Change; the wire
columns stay empty. A thing that is gone, and the place a thing leaves, is said in the words and page numbers of the
release, all else in those of now. A face that no layout page shows is named by its cabinet: "Mounting plate of +CAB2". Places are
the assembly list's words ([13](13-workshop-lists.md) §6.1,
`device_places`, `rail_assembly`, `duct_assembly`), holes the hole table's (`text::made`). The order of the actions in a
step is the order of this table, and `ReworkAction::step` stays the one place of it.

| Step | Action (Dutch) | When | Change (English; Dutch) |
|---|---|---|---|
| 1 | Make holes (Gaten maken) | a hole is needed where the metal has none, one row per thing and face, its holes grouped by how they are made | `Door, page 904 · Ø 22.3: H8 X 390 Y 480 mm from its bottom-left corner`; `Deur, pagina 904 · Ø 22,3: H8 X 390 Y 480 mm vanaf de hoek linksonder` |
| 1 | | the metal of a face is new: one row for the face | `every hole of this face: see page 904 and the hole table`; `elk gat van dit vlak: zie pagina 904 en de gatentabel` |
| 1 | Mount (Monteren) | a rail or a duct is new | `Mounting plate, page 902 · centre line at Y 130 mm, from X 25 to 495 mm from its bottom-left corner · cut to 470 mm · EW-GEN-DUCT-1, EW-GEN-COV-40` (an accessory by the piece or the set with its count, `2 × …`; one by the metre is cut with the duct); `Montageplaat, pagina 902 · hartlijn op Y 130 mm, van X 25 tot 495 mm vanaf de hoek linksonder · afgezaagd op 470 mm · …` |
| 1 | Move (Verplaatsen) | a kept rail or duct lies elsewhere with its length and part | both places, `… → …`, then `with everything on it`; `met alles wat erop staat` (a rail that carries something) |
| 1 | Slide (Opschuiven) | devices of one rail keep their order and stand further along it: one row per run of neighbours that slid the same distance the same way, No. the rail | `Mounting plate, page 902 · 5.2 mm further from its left end: -102Q1 now from 315.2 mm, -103F1 now from 360.2 mm` (`nearer to`); `5,2 mm verder van het linkeruiteinde: -102Q1 nu vanaf 315,2 mm, …` (`dichter bij`) |
| 1 | Move device (Apparaat verplaatsen) | a place of a kept device is on another rail or face, elsewhere on its face, past a neighbour on its rail, at another position of its parent, or turned; one row for the device, whatever else moved it (another location, a rail drawn from its other end). Of a device with several places each is named by its part: `HDL-1: Door, page 904 · …` | both places; the face once where it is the same: `Door, page 904 · X 240, Y 560 → X 390, Y 480 mm from its bottom-left corner, in hole H8`; a turn alone `turn it 90° clockwise on its place` (or `anti-clockwise`; a half turn without a side); `draai het 90° rechtsom op zijn plaats` (`linksom`); now without a place: `… → place missing` |
| 1 | Move terminal (Klem verplaatsen) | a kept terminal passes a neighbour in its strip or goes to another strip | `after -X1021:4`; `na -X1021:4`; at the start `first on -X1021`; `eerste op -X1021` |
| 1 | Mount device (exists) | also a new device without a part, an enclosure and a plate; a new strip, in one row with what it holds (§3.5) | its place as today; in another part's port `in port -201M3:A`, `in poort -201M3:A` ([11](11-port-ends.md) §2.8 rule 9), a moved device's too; outside the cabinet `in +FLD` or `on the machine`; without a part, after it, `no part is chosen for it`; `er is geen artikel voor gekozen` |
| 1 | Add terminal (exists) | a new terminal in a strip the release had | where: `after -X1021:8`, as Move terminal says it |
| 2 | Remove device (exists) | also a device without a part, an enclosure and a plate | as today |
| 2 | Take out (Verwijderen) | a rail or a duct is gone | its place in the release |
| 2 | Replace (Vervangen) | a kept rail or duct has another length, part or duct size | `cut to 470 → 600 mm`; `afgezaagd op 470 → 600 mm`; `part … → …`; its new place where it differs; a rail: `what stands on it goes over to the new one`; `wat erop staat, gaat over op de nieuwe` |
| 2 | Replace device (exists) | an enclosure or a plate with another part | as today, and `what stands on it goes over to the new one` |
| 2 | Change parts (exists) | a part with a place of its own comes to a kept device or leaves it | `LMP-22 goes here: Door, page 904 · X 315, Y 315 mm from its bottom-left corner, in hole H5`; `LMP-22 komt hier: …`; `LMP-22 comes off here: …`; `LMP-22 gaat hier weg: …` |
| 2 | Close hole (Gat afdichten) | on a door, a side, the top or the bottom: a hole of the release that nothing needs now, also that of a device that is not fitted any more | `Door, page 904 · Ø 22.3 at X 240, Y 560 mm from its bottom-left corner: nothing stands in it any more`; `…: er zit niets meer in`. An open hole in a plate is no work |
| 5 | Check setting (Instelling nakijken) | a value set on a device changed: its own technical value, a regulator's Set pressure, its bus address, its terminating resistor; on a new device the last three | `Set pressure 6 → 4 bar`; the value's name as Properties shows it, "—" for none |

Rules of the rows:

1. **Slide or Move.** The kept things of a rail that hold the longest common order slide; the others moved past them.
   The terminals of a strip are read the same way, by one function, so that a terminal put in moves no other. A strip is
   one thing on its rail; that it grew is its terminals' rows.
2. **Holes follow work.** Make holes comes only from a thing that is new, moved, turned or replaced, a hole choice that
   changed, a hole by hand that is new or elsewhere, a gland, or new metal. A hole at the place of the release's but
   another hole is `Ø 16.5 → Ø 20.5` in the same row; where the hole there is the larger one, its Because says that nobody
   drills it: `the hole there is larger and cannot take the new thread: do not drill it`; `het gat daar is groter en houdt
   de nieuwe schroefdraad niet: boor het niet` (without a thread: `the hole there is larger than the new one: do not drill
   it`).
3. **A thing on a face whose part gives no holes** says so in its Mount or Move row: `its holes are not known: its part
   gives none`; `zijn gaten zijn niet bekend: zijn artikel geeft er geen` (a part a person made himself; EW-LAY-017 asks
   for them).
4. **The list is worked from top to bottom.** The steps stay as they are, mounting before taking out. Where a row puts a
   thing, or makes a hole, on a spot that something of the release still covers when its turn comes, its Because names that
   thing: one that a later step takes out as `-102F3 stands there: take it out first, step 2`; `daar staat -102F3: demonteer
   dat eerst, stap 2`; one that goes elsewhere in the same step as `-104E2 is still there: take it off first`; `-104E2 zit
   daar nog: haal dat eerst weg`, a hole under the old place of its own thing too. A thing whose row stands above and waits
   for nothing has gone; two that change places both say it. One pass over the rows in their order says so
   (`Cabinet::wait`): what each row takes from its place, and where it puts a thing or makes a hole.
5. **A length in question.** A wire, a cable, a bus cable, a tube or the lead of a plugged device has a length row
   (Replace, Check length) where a point that fixed its length, an end or a point of its stored way, lies further from
   where it lay in the release than the workshop's Reserve per end, or has no place any more: 3.5.9 holds the rule, its
   measure, its words and its table.
6. **Bent ducts** (more than one stretch) have no centre line in words: `see its line on page 902`; `zie zijn lijn op
   pagina 902`, with its cut length; without a page `see its line on the layout`; `zie zijn lijn op de layout`.
7. **Counts**, in the dialog one line per step of the order of work, `nothing`; `niets` for a step without work (one
   sentence of every kind of work ran over two lines and more, and no kind stood out): `holes to make for { n } items`, `{ n } rails or ducts to mount` (move,
   replace, take out), `devices to slide on { n } rails`, `{ n } devices to move`, `{ n } terminals to move`,
   `{ n } holes to close`, `{ n } settings to check`; `gaten voor { n } onderdelen maken`, `{ n } rails of kabelgoten
   monteren` (verplaatsen, vervangen, verwijderen), `op { n } rails apparaten opschuiven`, `{ n } apparaten verplaatsen`,
   `{ n } klemmen verplaatsen`, `{ n } gaten afdichten`, `{ n } instellingen nakijken`, each with its singular.
8. **Step 5 is called "Mark and set"** (`Merken en instellen`).

### 3.5.4 The exports and the labels

1. **CSV and Excel** get the rows as they are. Change and Because stand directly after Length, before the eight columns
   of the wire's ends, so that a file reads in the order of the dialog.
2. **The Excel file prints as the dialog reads**: landscape, one page wide, the heading row on every page, its print area
   the columns Action to Because, a line between the rows; the long heading rows run over those columns and no longer set
   the first column's width, and each row is as high as its longest text broken between its words. The ends' columns stay
   in the file.
3. **Labels for these changes…** adds one kind: where the shop sets a label beside each device too
   (`workshop.device_labels`), a device with a Move device row gets one label for beside its new place, under "What moved:
   the label beside it stays behind"; "Wat verplaatst is: het label ernaast blijft achter". The label on the device goes
   along. A device that slid, a rail, a duct and a hole have none. A new strip's marker and those of the terminals that go
   in with it are "new".
4. **The package** gains the rows through the same list.

### 3.5.5 What stays off the list

**The table of the kinds.** §3.5 holds one table of every kind of record with "a row" or "a named exception", and a test
walks it. This design adds no list beside it; it changes that table's entries:

| Kind of change | Entry |
|---|---|
| Where a device, or a part of it with a place of its own, stands on its rail, plate, door or parent (`placement`) | a row: Slide, Move device; new or gone with its device: Mount device, Remove device; with its part: Change parts |
| What has a length (`connection`, a cable, a plug's lead), where a point that fixed it moved further than the reserve (3.5.9) | a row: Replace, Check length |
| A cable, a tube or a wire that Route has not laid, in a duct that moved or went | a named exception: see the drawings (no record holds its way, 3.5.9 rule 10) |
| A part that is only named now, on a wire or a tube | a named exception: no work in the cabinet |
| A rail, a duct (`carrier`) | a row: Mount, Move, Replace, Take out |
| A hole by hand, a gland's hole (`surface_feature`); a part's holes; a hole choice | a row: Make holes, Close hole |
| An enclosure, a mounting plate (`enclosure`, `mounting_surface`) | a row: Mount device, Replace device, Remove device, and Make holes for new metal |
| A terminal's place in its strip | a row: Move terminal; Add terminal says where |
| A value set on a device | a row: Check setting |
| A new or removed device without a part | a row: Mount device, Remove device |
| A PLC address | a named exception: no work in the cabinet |
| The place of an end plate or a partition in its strip; a door's hinge side; the earth bond of a rail or a plate | a named exception: see the drawings |
| A lock, a moved label, the usable area, the edge margin, the corner measured from; a layout space's name; a stored way | a named exception: no work (a way's length is the wire's row) |

The rows for a sensor's plug, a bus cable, a core, a port's closure, a sensor's cylinder, a device's location and a device
that lost its part are §3.5's own, and stay as they are there.

**The closing line** (`rework_not_listed`) loses the clauses 3.5.7 names and gains the exceptions above. With no other
exception of §3.5's table in it, it reads:

- "Not on this list, so see the drawings: where an end plate or a partition stands in its strip; the side a door hinges
  on; the earth bond of a rail or a plate; a cable, a tube or a wire that Route has not laid, in a duct that moved or
  went. No work in the cabinet: a PLC address, which the PLC program takes; a wire or a tube whose part has a name now
  and had none, in the size and colour it had; a wire that only moved on a page or took another route; a new wire number
  that no marker prints."
- "Niet op deze lijst, kijk dus op de tekeningen: waar een eindplaat of een scheidingsplaat in zijn strook staat; de kant
  waar een deur scharniert; de PE-potentiaalverbinding van een rail of een montageplaat; een kabel, een slang of een
  draad die Routeren niet heeft gelegd, in een kabelgoot die is verplaatst of verwijderd. Geen werk in de kast: een
  PLC-adres, dat het PLC-programma overneemt; een draad of slang waarvan het artikel nu een naam heeft en die er geen
  had, met dezelfde maat en kleur; een draad die alleen op een pagina verschoof of een andere loop kreeg; een nieuw
  draadnummer dat op geen merker staat."

Before it, for each face that 3.5.2 rule 6 leaves out: "The release has no layout of the door of +CAB: what stands there
is compared by its parts and wires alone, so see page 904."; "De vrijgave heeft geen layout van de deur van +CAB: wat daar
staat, is alleen op zijn artikelen en draden vergeleken, kijk dus op pagina 904." (a cabinet the release has none of:
"of +CAB"). A list without work has the line too, in the exports as in the dialog: a release without a layout of the
cabinet is what may have left it empty. A kind of change added later gets its entry in §3.5's table.

A file is refused as today (§3.5); no new refusal. The project format gains nothing: the list is derived.

### 3.5.6 The two ways, and the choice

| | A: a row per piece of work (3.5.3) | B: a row per page that differs |
|---|---|---|
| What the fitter reads | each hole, rail and device with its old and new place, in the step where he does it | "See page 902 · Mounting plate: Duct 2 is new; -102Q1, -103F1 stand elsewhere; 3 holes are new" |
| What he still does himself | nothing | finds each thing on two drawings, the release's and today's, measures the difference, and works out which wires no longer reach |
| To build | the matching, about a dozen actions with their words | the matching without the pairing of rails, the runs, the terminals, the wires and the settings: about a third of A |
| To keep | a new kind of layout record needs its entry in §3.5's table | the same |

**Chosen: A.** A fitter works from this list and nothing else; B moves the search from "the drawings" to "two drawings".
The matching of 3.5.2 is needed for either, and what A adds to it are words the assembly list and the hole table have.

### 3.5.7 What is removed

- From the closing line, in both languages, the clauses "what moved in the cabinet or on a strip", "enclosures, mounting
  plates, rails, ducts and holes", "a setting or an address of a device" and "a new or removed device without a part",
  their entries as exceptions in §3.5's table, and what §3.5 says of them.
- The empty Change cell of Add terminal and of a Mount device outside the cabinet.
- The step name "Mark" ("Merken") in the words, §3.5, the guide (`workshop-lists.md`) and its catalogue.
- The export's old column order.

### 3.5.8 The build, one package

| Where | What | Carried by |
|---|---|---|
| `ew-derive`, a new `rework/cabinet.rs` | 3.5.2 and the rows of 3.5.3; `rework.rs` keeps the wires, parts and tubes and calls it before the reasons; `rework/reach.rs`, the one rule of what has a length (3.5.9) | `rail_assembly`, `duct_assembly`, `surface_items`, `surface_glands`, `device_places`, `fitted_elsewhere`, `SurfaceFeatures`, `Device::realised_uses`, `reserve`, `bus_address_text`, `port_termination` |
| `ew-derive`, `text.rs` and both `words.ftl` | the words; both places of a Move are made from their own state | `device_place`, `made`, `carrier_label` |
| `ew-derive`, `ew-checks` | `lacks_part` moves to `ew-derive`, so that EW-CORE-041 and the row for a device without a part are one test | — |
| `ew-reports` | No. of a rail, a duct and a face; the column order; the print setting of `plain_xlsx` | `owner_words` |
| `ew-api`, `ew-viewmodel` | `why_of` for a device that moved; the counts in `dialogs.ftl` | — |
| Documents | §3.5, the labels ([13](13-markers-labels.md) §5.4), the guide, the release notes | — |

**A test must prove**, on a project of its own with made-up parts, each row by its action and its words:

1. every row of the table of 3.5.3, and for each its opposite: no row when only the number, the corner measured from or
   the workshop's fixing changed;
2. a rail that moved with ten devices is one row; a terminal put in the middle of a strip moves no terminal; a device
   taken off and placed at the same spot, and a rail deleted and drawn again there, give no row;
3. a device put in the hole another left gives no hole row; an open hole gives one on a door and none on a plate;
4. a base without the face, without the layout, and with parts without holes gives no false drilling, and the closing
   line names the face;
5. the kinds of the table of 3.5.5 are walked by the test §3.5 has, not by a second one;
6. the lengths: the proof of 3.5.9, which walks every thing with a length and every thing that holds a point of one;
7. walked over every placement and every rail and duct of the cabinet: each that is new or gone is one row that says
   where, each that stands elsewhere or lost its place has a row of its device.

**The review looks at** the dialog in both languages at 1920 × 1080 and 2560 × 1440 and the printed Excel file, on a
project with a terminal added, a door device moved and a duct added; and does the work of the list on the release's
pages by hand: they must become today's.

**It does not do**: weigh whether a new hole cuts into an old one beside it; draw the change on the layout page; print the
list as a page of the drawing set.

### 3.5.9 A length in question

When does a change in the cabinet put the length of a wire, a cable or a tube in question? Rule 5 of 3.5.3 answered
that twice and was wrong twice. This section is that rule.

**The model.** A thing with a length (a wire, a cable, a bus cable, a tube, the lead of a plugged device) is a cut
piece that lies along **points**: its ends, and between them the places that hold it. Its length is made of the
distances from point to point on their faces (`layout::measure`, [12-3d](12-3d-routing-thermal.md) §8.5) and of what
the shop adds (the Reserve per end at both ends, the door loop, the cut increment; §9 there). Nothing else of the
cabinet is in it: not the rail a device stands on, not the length of a duct beyond the stretch the wire lies in, not a
duct's width, its part, its number or its record.

**What the release stored of it.**

| Of the thing | What | Where |
|---|---|---|
| Its ends, of every thing | the place of the piece each end is on | `placement`, the rail's `carrier`, the strip's order |
| Its way, of a wire that Route laid | the steps in order: `duct` with the stretch the wire lies in (`from`, `to` along the duct's line), `door` for the crossing of a hinge; no step for a direct way | `committed_route` (its reader is `layout::stored_way`) |
| The way of a cable, a bus cable, a tube, a lead, a wire with a typed length or none | nothing | — |

What can hold a point between the ends is what `WayStep` and `CarrierKind` name: a duct of the plate and a door's
hinge. A rail holds devices, not wires; a duct on a door, and a carrier or a step of a newer format, hold no point that
Route knows.

**The one question.** *Does a point of the thing lie further from where it lay in the release than the workshop's
Reserve per end, or is there no place for it any more?* Where no point does, the piece as it was cut reaches along the
way it lay and has no length row; where one does, it has one.

**Why the two earlier forms were wrong.** The first asked the two ends only, so no point of the way was asked and a
wire in a duct that moved had no row. The second asked the record that held a point (is this rail, this duct, this door
another one, or changed at all?) instead of the point's place, so a change that left every point where it lay (a rail
cut shorter, a duct made longer or wider, or moved by one arrow key) gave a row to everything it held, and the reserve
counted for an end but not for a duct.

**The rules.**

1. **The points.** Every thing with a length has its ends; a wire for which the release holds a way (`stored_way` of
   the release) has also, of each duct step, the two ends of every straight piece of its stretch on the release's duct
   (`DuctLine::stretch`: where the wire went in, each bend it passed, where it came out) and, of a door step, the
   crossing of the hinge. A direct way, a step of a newer format and a step whose duct the release does not hold give
   none.
2. **One measure, each point its own.** A point has moved where it lies further from its place in the release than the
   Reserve per end in force now (`layout::reserve`), measured on its face in the face's frame (3.5.2 rule 5) and never
   below 0.5 mm, and where no distance can be taken at all. A way has no measure of its own and the distances are never
   added up: the reserve is the spare at one place, two ends that each went 40 mm give no row already, a sum would need
   the new way's length that nobody has before Route, and one point is what a fitter checks with a rule on the drawing.
   Once both lengths are known they are the sum, and they decide the kind of row (rule 8). What stands out of the face
   (a duct's height, a pin's) is not measured.
3. **Where an end lies.** An end lies where the piece it is on stands on its face: the place of its device that carries
   the end's function (a main switch and its door handle are two places), a terminal's place along its strip counted
   from where its strip starts on the face, the way the strip is turned (`with_strip`: a strip that grew at its start
   while the terminal stayed moved nothing), and for a device without a place of its own the place of what it sits on or
   belongs to. It is asked by how far that place went (`displaced`), however it got there: slid, past a neighbour, across
   its face, to another rail of the face, along with its rail. A part of another size on its place went nowhere: its
   edges went apart. No distance can be taken of a piece on another face, turned, in another location, on another seat or
   strip, or placed in one of the two states only (on a face the release has a layout of, 3.5.2 rule 6): its ends have
   moved.
4. **What goes along.** A thing whose ends all stand on one piece is asked on that piece, not on the face: a jumper on a
   device goes wherever the device goes, and one between two terminals of a strip is asked by how far the two went
   apart along the strip. A stored way of it is asked like any other.
5. **Where a point in a duct lies.** A point of a stretch has moved where no duct of now on its face has a straight
   piece of its centre line that runs the way the stretch ran there (along X or along Y: ducts are axis-parallel) and
   passes within the reserve of the point, the distance taken to the nearest point of that piece. So the duct's record,
   number, part, width, height and length are never asked: **gone** means that no duct runs there any more, **moved**
   that the duct went from under the point, across its line or so far along it that the point lies beyond its end, and
   **replaced** (another part, another size, another length) nothing, unless the new length leaves the point beyond its
   end by more than the reserve. A duct taken out and drawn again where it lay, in any length, is no change, as a hole
   has no owner (3.5.2 rule 4). Only a piece that runs the same way counts, because a point where two ducts meet always
   lies near the other duct, which does not hold a wire that ran across it. A stretch of no length is asked once, the
   way its duct ran there.
6. **Where a hinge crossing lies.** The crossing of a door step is the plate's edge on the hinge side, and the door's
   hinge edge with the height the door hangs at before the plate (the three lengths of `door_crossing`): it has moved
   where the plate's edge, or the door's edge and height taken together, lie further than the reserve from the
   release's, and where the door is no face of now. New metal (3.5.2 rule 2) is no change by itself: an enclosure or a
   plate replaced by one of the same size leaves every crossing where it was.
7. **A rail holds no point.** A rail carries devices, and a device's place is asked on its face (rule 3): a rail that
   moved counts through each device that went with it further than the reserve, and a rail that is replaced (another
   part, another length), cut or drawn again counts for nothing while its devices stand where they stood.
8. **The row.** A kept thing with a point that moved has one row, whether or not Route has run since: **Replace**
   (Replace cable, Replace tube) where its new length is known and longer than the release's by more than the reserve,
   with `it is 200 mm too short to reach -103F1:1: a new wire is cut` (the first end that moved, else the wire's last
   end); else **Check length**, with `the new way's length is not known: check that the wire reaches` (`the cable`,
   `the tube`) where the new length is not known (no way, a way that no longer holds, an estimate) or was typed and is
   the same. A thing without such a point has no row by this rule. A cable has one row for all its cores, and a wire's
   new markers stand in the same row (the first action that applies). Two lengths that Route laid are asked by the same
   measure: on a wire whose ends stay and of which no point moved, a laid length that differs from the release's by no
   more than the reserve is no change, so it gives no Check length and stands in no other row; one that differs by more
   is §3.5's own Check length (`laid_alike` in `rework.rs`).
9. **Because names what moved**, each thing once, before the row's other reasons, by what became of it:
   - the piece of an end by its tag: `-104E3 is moved`; `-104E3 is verplaatst`;
   - a duct with its face, as a list of the whole project names it (`text::carrier_on_page`: the next cabinet, or the
     door, has a Duct 1 too): `Duct 1 · Mounting plate, page 902 is moved`; `Kabelgoot 1 · Montageplaat, pagina 902 is
     verplaatst` where a duct of now is the release's (3.5.2 rule 3); `… is replaced`; `… is vervangen` where that
     duct's own row is Replace; `… is removed`; `… is verwijderd`, in the release's words, where none is;
   - a crossing: `the hinge of -UC1 door is moved`; `het scharnier van -UC1 deur is verplaatst`; `-U1 is replaced`;
     `-U1 is vervangen` where the metal of the door or of the plate it was crossed from is new; `Door, page 904 is
     removed`; `Deur, pagina 904 is verwijderd` where the door is gone.
10. **A way nobody stored.** Of a cable, a bus cable, a tube, a lead and a wire that Route has not laid the project
    knows the ends alone: they are asked by rules 3 and 4, nothing is said of the ducts they lie in, and the closing
    line names that limit (3.5.5).

**The decision table.** "None" is no length row by this rule; "a row" is the row of rule 8, read as the second table
says.

| Thing | Change since the release | Length row | Because begins |
|---|---|---|---|
| The piece an end is on: a device, a part of it with a place of its own | went no further than the reserve on its face, however: slid, past a neighbour, across its face, to another rail of it, along with its rail or with what it sits on | none | |
| | went further than the reserve | a row | `-104E3 is moved` |
| | turned; on another face; in another location; on another seat; placed in one state only | a row | `-104E3 is moved` |
| | another part or another size on the same spot | none (its own Replace device row) | |
| | gone | not this rule: Pull, or Move end with `-104E2 is removed` (§3.5) | |
| A terminal | along its strip and with its strip, together no further than the reserve: pushed aside, past a neighbour | none | |
| | further; to another strip | a row | `-X1021:4 is moved` |
| A thing with all its ends on one piece | the piece goes anywhere | none (rule 4) | |
| A rail | moved with what stands on it, no further than the reserve | none | |
| | moved further | a row for each thing with an end on it | its device: `-101Q1 is moved` |
| | another part; another length (cut from 470 to 460 mm); taken out and drawn again: its devices where they stood | none | |
| | gone, or too short for a device | by that device's place (rule 3) | `-101Q1 is moved` |
| A duct of the plate, for a wire whose stored way has a stretch in it | every point of the stretch within the reserve of a duct that runs there: moved no further than the reserve; moved along its own line; made longer; cut shorter, no point further beyond its end than the reserve; another width, height or part; taken out and drawn again there, in any length | none | |
| | moved across its line further than the reserve, or along it so that a point lies further beyond its end | a row | `Duct 1 · Mounting plate, page 902 is moved` |
| | cut so short that a point lies beyond its end by more than the reserve | a row | `Duct 1 · … is replaced` |
| | gone, and no duct runs there | a row | `Duct 1 · … is removed` |
| | gone, and drawn elsewhere | a row | `… is moved` where the new one is the release's (3.5.2 rule 3), else `… is removed` |
| A duct, for a wire without a stored way, a cable, a tube; a duct on a door | any | none; the closing line names it (rule 10) | |
| A door's hinge, for a wire whose stored way crosses it | the crossing no further than the reserve; the door, the enclosure or the plate replaced by one of the same size | none | |
| | hinged on the other side; the door hangs, or the plate ends, further off than the reserve | a row | `the hinge of -UC1 door is moved` |
| | the same, where the enclosure or the plate is another one | a row | `-U1 is replaced` |
| | the door is gone | a row | `Door, page 904 is removed` |
| An enclosure, a mounting plate | replaced, moved | none by itself: what stands on a face is asked in the face's frame, a door way by its crossing | |
| A direct way; a step of a newer format | — | none beyond its ends | |
| Anything | moved and moved back; saved without a change; less than 0.5 mm | none | |

| | Before Route | After Route |
|---|---|---|
| A row of a wire with a stored way | Check length · `…; the new way's length is not known: check that the wire reaches`; what moved alone where its way still holds over the ducts of now (its run measures the same, so its length is known) | Replace · `…; it is 200 mm too short to reach -103F1:1: a new wire is cut` where the length Route laid is longer than the release's by more than the reserve; else Check length · what moved, and `length 520 → 480 mm` under Change where the number differs |
| A row of a cable, a bus cable, a tube, a lead, a wire Route does not lay | Check length · `…; the new way's length is not known: check that the cable reaches`; Replace where a person typed a new length that is longer by more than the reserve | the same: Route lays none of them |
| None | none | none where the length Route laid differs from the release's by no more than the reserve; else §3.5's own Check length (`length 520 → 630 mm`, `Route laid its way again`) |

**The cases it was written against**, each as the built program must show it:

| Case | By the rule |
|---|---|
| A rail cut from 470 to 460 mm, its devices where they stood | no length row (rule 7); the tubes and cables at it none either |
| A duct 20 mm longer, 10 mm shorter, or 60 instead of 40 mm wide | none (rule 5) |
| A duct moved by one arrow key (5 mm), by 1 mm, by 0.4 mm | none (rule 2), after Route neither (rule 8) |
| One of three ducts 5 mm sideways, the two that meet it cut 5 mm longer | none |
| A duct 100 mm down | every wire with a stretch in it: Check length before Route, `Duct 1 · … is moved`; after Route Replace for each that is too short now, with both its markers, Check length for the others |
| The same, for a wire that only crosses that duct between two ducts that stayed | a row: the two ducts it meets do not run its way (rule 5) |
| A duct taken out | every wire with a stretch in it, `… is removed`; drawn elsewhere, `… is moved`; drawn again where it lay, none |
| Three changed ducts in one way | one row, each duct named once |
| A door hinged on the other side | every wire that crosses there: a row, `the hinge of … is moved`; Replace after Route where too short |
| A rail moved 10 mm with everything on it | none |
| A rail 80 mm up, the reserve 50 mm | every thing with an end on it: a row that names its device, Replace after Route where too short; a jumper on one device none (rule 4) |
| A device moved 370 mm; a rail moved 150 mm with a valve terminal and a PLC on it | each tube, bus cable and lead at them: Check length, `check that the tube reaches` |
| A lamp moved 20 mm across its door | its Move device row and its holes, no length row (rule 3; decision 1) |
| Every stored way taken out of the project, a duct 100 mm down | the duct's own rows, no length row, and the closing line's clause (rule 10) |
| Moved and moved back; saved without a change | none |

**What is removed** (found with `cargo xtask where <name>`, which gives a definition and every user of it):

- `Cabinet::rail_under`, whole, and with it the first half of `Cabinet::carried` (the rail under an end that was
  replaced), the end's index in what `carried` gives, and the line of `reach` that read it. `Rail 1 is replaced` is no
  Because any more.
- In `Cabinet::carried` the question "what became of the step's record": it stays the one reader of a way's steps and
  asks the points of each by rules 5 and 6.
- In `Cabinet::carrier_fate` the say over whether there is a row: it gives the word of rule 9 alone, and the name comes
  from `carrier_on_page`.
- In `Cabinet::door_fate` the comparison by 0.5 mm, which becomes the measure of rule 2, and the return for new metal
  alone.
- In `Cabinet::shift` the line that makes every placement with a Move device row (`went`) moved whatever the distance:
  another face or a turn takes its place. In `Cabinet::of` the term that puts every terminal with a Move terminal row
  into `elsewhere`: another strip is another seat already (`moved::moves`), and one that passed a neighbour is measured
  by `along_strip`.
- The test `everything_a_rail_or_a_duct_carried_is_checked` with its helper `carried_by` (it asked a row of everything
  at a rail or in a duct that has any row of its own): the walk of the proof takes its place. Of
  `everything_with_a_length_at_a_moved_device_is_checked` the second half (a row where the rail under the device is
  exchanged) turns into "no row". `a_wire_in_a_moved_duct_says_what_moved` and
  `a_wire_in_a_duct_that_moved_is_checked_or_cut_anew` read the duct with its face. In
  `a_wire_over_a_doors_hinge_is_checked` the cabinet of another part is asked by its crossing: none for the same size,
  `-U1 is replaced` for another.
- The sentences of the second form in the guide (`how-to/workshop-lists.md`, with its Dutch) and its line in the
  release notes.

- In `Cabinet::shifted` the sum "at most both together" of how far a terminal and its strip went, whatever their
  directions: `with_strip` takes the place on the face. In `displaced` the distance between two outlines of another
  size on one place.

`reach`, `Run`, `Reach`, `stretched`, `stands_on`, `goes_along`, `along_strip`, `ReworkReason::Carrier` and
`CarrierFate` stay as they are.

**The build.**

| Where | What changes | Read, not changed |
|---|---|---|
| `ew-derive`, `rework/cabinet.rs` | `far`, the one measure (rule 2); `shift`, `shifted` with `with_strip`, `displaced` and `Cabinet::of` (rule 3); `carried`, `leaves`, `carrier_fate`, `door_fate` (rules 5, 6, 9); `rail_under` goes (rule 7) | `stands_on`, `along_strip` |
| `ew-derive`, `rework/reach.rs` | `reach` takes what `carried` gives without an end's index; the module's text | `Run::way`, the comparison of the two lengths |
| `ew-derive`, `layout/ways.rs` | two readers: `DuctLine::held`, the points of a stretch, each with the way its piece runs (rule 1); `off`, how far a point of a face lies from the pieces of the centre lines of that face's ducts that run one way (`DuctGraph` of now gives the ducts; rule 5) | `DuctLine::stretch`, `door_crossing`, `stored_way`, `reserve` |
| `ew-derive`, `rework.rs` | `laid_alike` (rule 8). `rework` passes the release's `stored_way` of a wire that is no core; `part_work`, `tube_work`, `moved::plug_work` and `moved::bus_work` pass none | |
| `ew-derive`, `rework/scope.rs` | `NotListed` gains the exception of rule 10 ("see the drawings"), named by `Kind::Carrier` in `rework_scope`, whose rows gain Check length and Replace; `Kind::CommittedRoute` names Replace beside Check length | |
| `ew-derive`, both `words.ftl` | one key for the closing line's clause; then `cargo xtask gen` | `rework_reason`, `rework_not_listed`, `carrier_on_page`, `surface_on_page` and the reasons' keys |
| `ew-api`, `ew-reports`, the window | nothing: `ew-api` `rework.rs` and `ew-reports` `kinds/rework.rs` print the rows and the closing line as they come; `ew-api`'s expected `rework.csv` changes in its closing line alone and is blessed again for that | |
| Documents | the guide's sentence on Check length with its Dutch; the release notes: the second form's line replaced, one line for the closing line, `NotListed` in the api line | |

**A test must prove**, on a cabinet of its own with made-up parts, its wires laid as Route lays them:

1. **The walk.** Read from the release's records: every `carrier`, every door that a stored way crosses and every
   `placement` an end is on, each changed in each way of the decision table (within the reserve, beyond it, along its
   own line, gone, another part, longer, cut shorter with and without a point beyond the end, another width, taken out
   and drawn again there, moved and moved back), before Route and after it: a thing has a length row exactly where the
   table says, with the action and the Because it says. The test matches `WayStep` and `CarrierKind` without a
   catch-all arm and holds a way with each step the format writes, so a kind added to the format does not build until
   someone says what it holds.
2. **The cases** of the table above; those of the sample on a copy of it through the session, by the set of the wires
   and never by a count.
3. **Every kind of thing with a length** (the walk `everything_with_a_length_at_a_moved_device_is_checked` has): a row
   where its end's piece went further than the reserve, none where it went less, none where the rail under it is
   exchanged.
4. **Two cabinets with a Duct 1 each**: the row names the one that moved.
5. **Older projects**: an unchanged project and the archive of an older release give no row; a comparison in which no
   placement, carrier, door or stored way differs gives the rows it gave before.
6. **The closing line** has its clause in both languages, on a list with work and on one without.

**Existing projects.** The rule is derived from records the format has: no stored value changes, no member is added and
no format version opens. An archive without stored ways gives ends alone (rule 10).

**Decided**, where the rule could have gone another way:

1. **A device with a row of its own that went no further than the reserve** (a lamp 20 mm across its door, a breaker or
   a terminal past its neighbour) gives no length row: one measure allows no exception, and a fitter is not sent to
   wires that reach by their reserve.
2. **After Route** the same measure asks two laid lengths (rule 8), or the false rows of a duct moved 5 mm would come
   back as soon as Route runs. The list does not show every changed number of the wire list.
3. **Things that moved alike** (a wire laid directly between two neighbours of a rail that moved 80 mm; everything on a
   plate shifted as a whole) each have a row, though nothing changed between their points: asking each point against
   its neighbour needs the direction every point went, and cannot be said for a way nobody stored.
4. **The face always stands in Because**, not only where two faces have a Duct 1: one form, and a row that reads alone
   in an export.
5. **Several points that each stayed within the reserve** can add up to more than the piece has to spare (a duct moved
   40 mm lengthens the hop at both ends): before Route nothing is said, after it the Check length of a difference above
   the reserve shows the two lengths.
