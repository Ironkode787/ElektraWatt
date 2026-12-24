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
5. **Everything with a length at a thing that moved.** One function (`rework/reach.rs`) reads a wire, a cable, a bus
   cable, a tube and the lead of a plugged device. An end stands elsewhere where its device moved, or slid or went along
   with its rail, its strip or what it sits on further than the workshop's Reserve per end; of a device with several
   places the one that carries the end's function counts, so a door handle that moves leaves the switch's wires alone.
   **What carried it counts as an end does**: a wire whose way in the release (`committed_route`) ran through a duct that
   moved, however far, went or was replaced, or over a door's hinge that did, and anything with an end on a rail that was
   replaced, where its device stood (a rail that moved took the device along). A duct is replaced too where it is cut to
   another length or has another size. A wire without a way in the release, a cable and a tube have none in the project,
   so nothing can be said of the ducts they lie in. A thing with such an end or such a way always has a row, whether or
   not Route was run since: its new length is known and longer than the old one by more than the reserve → **Replace** (a cable, a tube: Replace cable, Replace tube), with "it is 150 mm
   too short to reach -104E3:X1: a new wire is cut"; else **Check length**, and where the new length is not known, or was
   typed and is the same, "the new way's length is not known: check that the wire reaches" ("the cable", "the tube").
   **The only one without a row** is a thing whose ends all stand on one device, at one place of it, and whose way ran
   through nothing that changed: it goes along (a jumper between two terminals of a strip too). A cable has one row, for all
   its cores. Each has before it in Because what moved: `-104E3 is moved`; `-104E3 is verplaatst`, `Duct 1 is moved`, `Rail
   1 is replaced`; `Rail 1 is vervangen`, `Duct 1 is removed`; `Kabelgoot 1 is verwijderd`, `the hinge of -UC1 door is
   moved`; `het scharnier van -UC1 deur is verplaatst`, `-U1 is replaced` (the cabinet of the door). A test walks
   every rail and every duct of a cabinet, moved, gone and replaced, before Route and after it. A wire's new markers
   stand in the same row (the first action that applies).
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
| What has a length and ends at a thing that moved (`connection`, a cable, a plug's lead) | a row: Replace, Check length; none where all its ends stand on one device |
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
  on; the earth bond of a rail or a plate. No work in the cabinet: a PLC address, which the PLC program takes; a wire or
  a tube whose part has a name now and had none, in the size and colour it had; a wire that only moved on a page or took
  another route; a new wire number that no marker prints."
- "Niet op deze lijst, kijk dus op de tekeningen: waar een eindplaat of een scheidingsplaat in zijn strook staat; de kant
  waar een deur scharniert; de PE-potentiaalverbinding van een rail of een montageplaat. Geen werk in de kast: een PLC-adres, dat
  het PLC-programma overneemt; een draad of slang waarvan het artikel nu een naam heeft en die er geen had, met dezelfde
  maat en kleur; een draad die alleen op een pagina verschoof of een andere loop kreeg; een nieuw draadnummer dat op geen
  merker staat."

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
| `ew-derive`, a new `rework/cabinet.rs` | 3.5.2 and the rows of 3.5.3; `rework.rs` keeps the wires, parts and tubes and calls it before the reasons; `rework/reach.rs`, the one rule of what has a length (rule 5) | `rail_assembly`, `duct_assembly`, `surface_items`, `surface_glands`, `device_places`, `fitted_elsewhere`, `SurfaceFeatures`, `Device::realised_uses`, `reserve`, `bus_address_text`, `port_termination` |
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
6. a wire at a moved device becomes Replace or Check length by its two lengths; at one that slid less than the reserve
   nothing changes; walked over every connection of the project with a length, and the lead of a plugged device, each has
   a row where an end's device moved;
7. walked over every placement and every rail and duct of the cabinet: each that is new or gone is one row that says
   where, each that stands elsewhere or lost its place has a row of its device.

**The review looks at** the dialog in both languages at 1920 × 1080 and 2560 × 1440 and the printed Excel file, on a
project with a terminal added, a door device moved and a duct added; and does the work of the list on the release's
pages by hand: they must become today's.

**It does not do**: weigh whether a new hole cuts into an old one beside it; draw the change on the layout page; print the
list as a page of the drawing set.
