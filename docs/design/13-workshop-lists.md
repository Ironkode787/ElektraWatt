# Manufacturing outputs: the workshop lists

A chapter of [Manufacturing outputs](13-manufacturing-outputs.md): what the panel builder hands his fitter beside
the wire list. Where every device goes and per strip what to mount in which order (§6), for the cabinet what to cut
(§9.3), what the wires consume (§3.6), and for the person who buys, everything to order as one list (§3.7). The parts these lists print, their accessories and
variants and the project's workshop stock are [07](07-symbols-parts-macros.md) §2.5; the wire records, the end treatments and the markers they
count are §2 to §5 of [13](13-manufacturing-outputs.md).

**Where they are in the window.** The Output tab's Workshop group holds Assembly lists, Cut list and Consumables, and
Order list stands beside Parts list. Each
opens the project's list page of that kind; a project without one opens Report block… on that kind, whose Create
makes it (one undo step, [09](09-reports-forms-output.md) §3.8). A list page prints on the set's frame like every
list, follows the project when it changes, and exports as a file by **Export list…** (`lists.export`), in its page's
menu and in Output ▸ Workshop (greyed with its reason where no list page is shown): the columns its page prints, a
`.csv` name the CSV in English, any other the Excel file in the project's language, its sheet named as Report block…
names the list ("Draadlijst"; the CSV and Export table… keep the kind's identifier, `wire_list`), for people (no `id`
column, no hidden sheet of the round trip), by the writer of the package (`list_output`); the file dialog asks before a file is
replaced. `ew export report --kind assembly_list | cut_list | consumables --format csv | xlsx` writes every column. None of the three needs a layout: without one the
assembly list names no rail and the cut list holds no rails or ducts. Their findings stand in the Messages pane under
Check ▸ Check project (§6.3).

---

## 3.6 Consumables summary (FR-MFG-049)

`consumables` (list kind `consumables`, rows of `ew-reports` over `ew-derive`) is what to order of what the wires
consume, separate from the parts list, which counts devices and their accessories. It reads, of the wire design and
nothing else:

- each wire record of the project's cabinet wires (`wire_record_set`, §2.5): its `csa`, `colour`, `wire_part`,
  `length` (the value and whether there is one) and whether it is a field wire;
- of each end that is no site end, its `treatment`: the ferrule's or lug's part, a twin ferrule's part once for its two
  wires, or none (bare, a connector, undetermined);
- of each label row of the project's label sets (`label_rows`, §5.3), its marker part.

Three groups, in this order:

| Group | One row per | Quantity |
|---|---|---|
| Wire | wire part, else size and colour | the summed lengths in metres, exact to the millimetre; "0.45 and 6 wires without a length" while some have none, "length missing for 7 wires" while none has one |
| Ferrules and lugs | ferrule or lug part | the ends it is crimped on, a twin ferrule counted once (by the wire with the lower ID); ends left without a part count under their size and form as "no ferrule found", "no ring lug found", and ends on cores without a cross-section as "no ferrule chosen, core without a cross-section" |
| Markers | marker part | the labels it prints; For names its label set, or each set with its labels where one part marks several ("Wire markers 82, Tube markers 14"); a set without a part is a row of its own |

An end outside the cabinet is made on site, a wire's and a cable core's alike (one answer, the end's `site`): the
ferrule or lug of a cabinet end is counted, which goes with the cabinet, and that of a site end is not. One pass counts
the rows and what it leaves out (`Consumables.ends_on_site`), and the heads of this list, the order list and the cut list
print that number: "6 ferrules and lugs at ends of wires and cable cores outside the cabinet are crimped on site: the
consumables and the order list do not count them." A project without such an end says nothing. The metres of a field
wire, which is cut, laid and landed on site, its cabinet end too, are not counted, and the head says so; a cable's core
is cut with its cable, so its metres are the cable's. Wire markers are counted for every end, as the label files print
them, so that the list orders what the labels are printed on; the head says that beside the metres left out. In a project
without a drawn cabinet it counts what both ends take, and the head says that instead. A wire that is not laid, one
that goes to a device that is not fitted ([13](13-manufacturing-outputs.md) §3.3), counts in no row and no head: no
metres, ferrule, lug or marker.
The row prints the part's number and description, or the wire's size and colour as the lists print them; the For cell
says what it serves ("12 wires", "2.5 mm²", "Wire markers"). Nothing is rounded here: a wire's length is the wire
list's, and the order list (§3.7) prints the same metres. A length along a way that no longer holds
([12-3d](12-3d-routing-thermal.md) §8.5) is summed as the wire list prints it, and the row's metres print after "≈" when
one of them is such a length, beside the wires without a length too ("≈ 0.45 and 6 wires without a length"). Whether a
length is exact is asked in one place, the wire record's length, which the wire list's "≈" reads as well. The head of
the wire list, the cut list, the consumables and the order list says in one sentence (`stale_note`) what the sign means
and that Route on the cabinet's panel page mends it; a row of the rework list says it itself.

## 3.7 The order list (FR-REP-025)

**Whose list it is.** Three people read a project's parts. The customer reads the parts list in the drawings: what
the cabinet is made of, by device. The fitter reads the consumables: what the wires take. The person who buys needs
neither as it is: he wants every part of the job once, with the number he orders it by and, where a count is not
plain, what it is counted from. That is the order list (list kind `order_list`), a list of its own and no second
count: its rows are the parts list's rows (`BomRows`, the components; [09](09-reports-forms.md) §2.4) under a heading
per kind of part (the kinds Parts groups by, each heading in Parts' words for the kind, the kinds in the order their
first part comes in the parts list), followed by the consumables' rows (`consumable_rows`, §3.6) under their headings
Wire, Ferrules and lugs, and Markers, numbered through. The Category column repeats a row's heading, so that the list's
file sorts and filters by it: every file of the list carries it after the printed columns, and a page, which shows the
headings, prints it only where List columns… ticks it. A project gets it when a person asks for it, as it gets a workshop list; it is no member of the package,
which is the workshop's ([13-package](13-package.md) §8.2).

| Column | Holds | Printed |
|---|---|---|
| Pos | 1, 2, … through the whole list | yes |
| Qty, Unit | the quantity as its source list gives it, never rounded to a pack or a reel | yes |
| Order number | the part's order number, its variant's where the variant has its own; empty where the part has none | yes |
| Manufacturer, Part number, Description | as the parts list prints them | yes |
| Counted from | what the quantity is counted from (below) | yes |
| Category | the heading the row stands under: a kind of part, Wire, Ferrules and lugs, Markers | when ticked; always in its file |
| Type, GTIN | the part's type and its GTIN | when ticked |
| Tags, Folios | as the parts list prints them; empty for a consumable | when ticked |

**Counted from** answers "why this many" in the row itself, where the rule stood only on the part's sheet. It is a
text with arguments, one phrase for each way the row's lines are counted, joined where a row has several:

| The quantity is | Phrase | On the sample |
|---|---|---|
| one or more per device that names the part | the tags counted, with the pieces each where that is not one | "16 tags"; "3 tags, 2 each" |
| what a part brings with it per piece or per metre ([07](07-symbols-parts-macros.md) §2.5) | the part it comes with, the rule and what the rule counted | "with EW-GEN-GLD-M20, per piece: 2"; "with EW-GEN-DUCT-1, per metre: 0.47 m" |
| what a terminal's part brings per strip | the same | "with EW-GEN-TRM-1 and EW-GEN-TRM-2, per strip: 4 strips" |
| the end brackets of the strips on their rails ([12](12-placement-pages.md) §3.4) | the part, the rule in the part sheet's words, and its sum: one bracket for each strip and one more for each group | "with EW-GEN-TRM-1, per rail group: 4 strips + 4 groups" |
| end brackets of a part chosen for a strip (its End bracket row) | the strips it is chosen for, as the strips table says, and the same sum | "chosen for -X1021, per rail group: 1 strip + 1 group" |
| the lengths of rails or ducts of one part | how many, summed | "2 rails, lengths summed" |
| a cable's length, a tube's | the cable, or the tubes summed | "length of -101W1"; "11 tubes, lengths summed and 15 mm more at each end" (the cut allowance) |
| the tees of tubes ([11](11-printed.md) §8.4 rule 24) | the tees | "3 tees" |
| a fitting at a tube end that is no port of a device: at a tee, at an interruption point | the ends | "2 tube ends" |
| a gland for each cable that leaves the cabinet | the cables counted | "2 cables that leave +CAB" |
| ferrules and lugs | the ends; a lug's ends on a stud | "50 wire ends"; "5 wire ends on a stud" |
| a bridge, a plug at a bus cable's end | what was counted | "2 bridges of -X1021"; "2 ends of the bus cable -105W1" |
| the wires of one wire part | the wires, summed | "14 wires, lengths summed" |
| ferrules and lugs | the ends | "50 wire ends"; "10 clamps that take two wires" |
| markers | the labels by their set | "90 wire markers, 22 tube markers" |

**A part without an order number** prints an empty cell, and the row is ordered by its part number. The window says
how many rows that is when the list is opened by its button, "60 of the 61 parts have no order number", with Parts,
which opens on In this project narrowed by Incomplete to the parts without one ("Missing order number"), the
first of them open at its Order number; on the page the cell, empty or not, follows to the part's Order number in Parts, where it is typed
(the sheet's Identity group, for a part of every kind). The generic starter parts carry none, and a starter part is
never changed: he makes his own from it and types the number there.

**What the other lists offer.** The parts lists (`parts_summary`, `parts_list`) offer the columns Order number, Type
and GTIN and the summary Counted from; the consumables offer Order number, Manufacturer and Counted from. None of them
prints by default, so a project's pages print as they did until a column is ticked ([09](09-reports-forms.md) §3.8).

**Where the choice of columns is kept.** With the list, in its block of the project, where Output ▸ List columns…
writes it; Export list… writes the same columns. A company standard holds its lists with their columns, so what is
ticked on a list of the standard is what every new project starts with.

**What it does not do.** Round a quantity up to a pack or a reel, name a supplier or carry a price: a part holds none
of the three.

## 6. Assembly lists

### 6.1 Content (FR-MFG-016)

`assembly_list` (list kind `assembly_list`) prints where every device goes and, per strip, the order the fitter
mounts it in. Its rows come from `ew-derive`: `rail_assembly(rail)` and `surface_items(surface)` (where a device
stands, from the layout's own positions: `rail_occupancy` with the end brackets a strip takes, `placement_geometry`
and `surface_features`; [12](12-panel-layout.md) §2.6), `duct_assembly(duct)`, `plate_in_enclosure(surface)`,
`on_parents(space)`, `unplaced(space)`, and `assembly_rows(strip)`, which reads
`strip_layout` and `part_accessories` ([07](07-symbols-parts-macros.md) §2.5, [12](12-panel-layout.md) §3.4) and the
strip's bridges (`strip_bridges`). No position is computed a second time: the list, the page and the hole table read
the same queries.

**Every position is measured as the hole table measures** ([13-drilling](13-drilling.md) §9.2): from the surface's
datum corner, and along a rail from **its start, the end nearest that corner** (the left end of a rail that runs across
under a left corner, the lower end of one that runs up under a bottom corner). The rail's heading says which end that
is, and a strip's heading and a device's place on the rework list (§3.5 of [13](13-manufacturing-outputs.md)) measure
from the same end. A block that runs onto the next page repeats its heading at the top of it with "(continued)"
([09](09-reports-forms.md) §3.2), so the positions there are read from the end and the corner it names.

**Mounting-order note.** Whenever the assembly list includes a rail or wiring duct on a mounting surface, its report
`head` prints once before the first block: *"Bolt rails and wiring ducts to the plate before clipping devices on."*
(and its Dutch wording in `lists.ftl`), reminding the fitter to fasten carrier fixing screws before mounting devices
onto rails.

**Strip end brackets and package `Contents.txt` / `Inhoud.txt`.** Each strip's end brackets follow `strip_bracket`
([12](12-placement-pages.md) §3.4: strip choice, legacy part use, terminal-declared `rail_group`, strip-added
`Strip.accessories` end clamp, else the first workshop-stock `PartKind::EndBracket`). In the workshop package's
`Contents.txt` / `Inhoud.txt`, the strip-marker placement note (`ew_derive::text::label_goes` for
`LabelSet::StripMarkers`) mentions *"at each strip's start on its rail, in the end bracket that stands there"* / *"bij
het begin van elke klemmenstrook op de rail, in de eindsteun die daar staat"* (every strip owns its start bracket, at
the end it starts at on the rail, a turned strip's last terminal) **only when `strip_bracket` resolves `Some`** for a strip carrying
strip markers; when no strip resolves an end bracket, the wording omits the end-bracket reference and states only that
one strip marker goes at the start of each strip, printed on the terminals' marker.

**The order of the blocks.** For each surface a layout page shows, in the order of its first such page:

1. on a mounting plate, **the plate in its enclosure** (`plate_in_enclosure`, from the plate's frame): a heading with
   the enclosure, the plate's page and the corner it is measured from ("-UC1 · Mounting plate, page 902 · its place in
   the enclosure, measured from the enclosure's bottom-left corner, seen from the front"), a row with the enclosure's
   device, part and width, and a row with the plate's device, part, width and its sides from that corner ("X 40–560,
   Y 40–760"; left empty where the enclosure's part gives no width or height, as the far corner is then not known);
2. **each rail** in its surface's legend order, as a block of its own: a heading with the rail, its surface and page,
   its cut length, where it lies and which end its positions start from ("Rail 1 · Mounting plate, page 902 · cut to
   470 mm · its centre line at Y 580 mm, from X 25 to 495 mm, measured from the bottom-left corner · positions from
   its left end"), a row with the rail's part, then **everything on it in mounting order from its start**: each device
   with its tag, its part, its width and where it stands (from–to in mm, "48.2–102.2"), a strip as one row that names
   its own block, and a Gap row for every space between two items, before the first ("from the rail's start") and
   after the last ("to the rail's end"); a gap beside a device without a width is not measured from the placeholder:
   after the last of such devices a Gap row says that the place after it is not known. The space of a device not fitted
   is a Gap row of its own, with its device in Note ("kept for +CAB-101F2 (not fitted)"). In a project with more than one
   enclosure the surface in this heading and in those of 4 and 5 names its enclosure ("Rail 1 · -UC2 mounting plate,
   page 920", `surface_heading`), as every cabinet has a Rail 1, and a strip's heading names the surface too ("-X1041 ·
   on rail 1 · -UC2 mounting plate · from 30 to 93.8 mm");
3. **the blocks of the strips on that rail**, in the order they stand on it;
4. **each duct** in its surface's legend order (`duct_assembly`), measured as a rail is: a heading with the duct, its
   surface and page, its cut length, where it lies and how it stands on the plate ("Duct 1 · Mounting plate, page 902 ·
   cut to 470 mm · its centre line at Y 440 mm, from X 25 to 495 mm, measured from the bottom-left corner · 40 mm wide on
   the plate, 60 mm high", its width and height as drawn; "cut to 450 mm where ducts meet" where a joint makes the cut
   length another than the drawn one), a row with the duct's part, width, from–to and the holes it
   is fixed in, and under it what its part brings (its cover);
5. **the devices placed on the surface without a rail** (in the door, on the plate), under a heading with the surface,
   its page, how it is seen and its datum corner: each with its tag, its part, its width, its centre ("X 270, Y 480")
   and the holes it sits in by the hole table's numbers ("in hole H3"), in the order of their tags, followed by **the
   cable glands placed in the surface** (`surface_glands`), each under `"Cable gland"` with its cable's tag, its gland
   part, its nut width across flats, its hole centre and its hole number, in their cables' order.

Then the strips on no rail, in the order of their first segment's page, then by tag; then, per cabinet, **the devices
that mount on another** (`on_parents`: every part of the device mounts on its parent) under "Mounted on another device,
on a tube's end or in a port in +CAB", each with what it stands on in its Position cell: its parent at its position ("on -201K1, position 2"), else
the port it is screwed into ("in port -201K1:3", [11](11-port-ends.md) §2.8 rule 9), else the far end of its tube (the
sample's silencers, "on the tube from -201K1:3"), whatever part it has, one of one's own
too; then, per cabinet, **the devices not placed** (`unplaced`) under "Not placed in the layout of +CAB", each with "place missing" in its Position cell. A
device without a width says "width missing", and its Position the centre of the placeholder the page draws ("centre
at 437.2"). A block that chooses its strips (Report block…) lists those strips and the rails they stand on, and no
surface or cabinet block.

**A strip's block: what he reads first** is the strip's heading row: its tag, where it goes and how long it is, as one
text with arguments ("-X1011 · on rail 1 from 0 to 48.2 mm · rail cut to 470 mm · 5 terminals · 48.2 mm with its end
brackets"). A strip on no rail says "on no rail"; a strip turned on its rail says that its first terminal stands at
the right. A strip stands on its rail as a whole: the heading names its placement on the rail that comes first in
the legend's order, and a heading per piece comes with placing a strip in pieces
([12](12-placement-pages.md) §2.3, `segment`).

**Then the mounting order**, one row per item from the rail's start, the same end the rail's own block counts from
(with the datum corner on the right, a strip's last terminal comes first): its start bracket, the end bracket before it,
which holds its strip marker, the terminals by `seq`, each accessory at its place (an end plate after the last terminal
whose part names it, the strip's own after the terminal it follows), and the end bracket after it where it ends its run.
Between two strips that abut stands one bracket, and it is the start bracket of the strip that follows
([12](12-placement-pages.md) §3.4): that strip's heading says its end bracket stands against the strip before it
("its end bracket against -X1021"), and the strip before it ends at its end plate, its heading naming the strip whose
bracket closes it ("closed by the end bracket of -X1031"), its length counting its one bracket ("with its end
bracket").

| Column | Holds |
|---|---|
| Pos | 1, 2, … in mounting order |
| Item | Rail, Device, Strip, Gap, Duct, Enclosure, Mounting plate, Cable gland; in a strip's block End bracket, Terminal, End plate, Partition plate, Marker carrier, Cover (the accessory's kind), Accessory; under a row of a part, what that part brings (its accessory's kind, else Accessory); under a device, Added part |
| Device | a device's or a strip's tag in a rail's or a surface's block, or a cable's tag for its gland |
| Terminal | the terminal's designation; a block's levels print once |
| Part number, Description | the part's, the variant's where it gives its own (07 §2.5) |
| Colour | the technical value `colour`: the device's own, else its variant's, else its part's |
| Width | the item's width in millimetres (the nut across flats for a gland); a part without one prints "width missing" and the heading's length says "at least" |
| Position mm | on a rail from–to from its start ("0–48.2"), on a surface the centre ("X 137.5, Y 622.5"), "place missing" for a device not placed |
| Marker | the terminal marker's text (§5.3); on a strip's start bracket the strip marker's |
| Note | spare, or spare (fed); for an accessory the part it comes with ("with EW-GEN-TRM-2") or "added" for the strip's own; a strip's row in a rail's block names its block; a device or a gland on a surface its holes; a gap at a rail's start or end says so, and a gap kept for a device not fitted names it |

**What a part brings stands under it.** Every row of a part (the enclosure and the plate, a rail and a duct, a device
on a rail, on a surface, on another device or not placed, a cable gland, a terminal) is followed by a row per accessory
its part brings per unit (`part_brings`, with the device's choices, as the parts list counts them: a gland's locknut,
a duct's cover), with its part and the part it comes with in Note. The parts list prints such an accessory on the
pages of the piece it belongs to (a locknut on its gland's page). A part added to a cabinet owner — a device (placed or
still to be placed), an enclosure, a mounting plate, a terminal strip or a single terminal — that has no row of its own
in the layout (`fitted_added_parts`, leaving out the use the owner's own row already names: a contact block on a
contactor, a lock on an enclosure) stands under its owner as Added part.

**Then the bridges**, under a heading row Bridges: one row per bridge group, its name, the terminals it joins
("1 to 4"; "1 and 3, over 2" where it passes a terminal, [08](08-connections-terminals-cables.md) §6.5), its poles
(the terminals it joins; "2 in 3 places" where it passes one, with the note that there is no contact at 2) and its
part. A bridge is never a wire, a wire record or a machine row (FR-TRM-007). A
placeholder part prints TBD and blocks release (FR-CHK-034).

The XLSX and the CSV hold the same rows, the heading rows as `heading` rows as the legend's do; a strip's rows carry
the strip in their row ID, so a filter by strip keeps them together.

### 6.2 Rail cut length

A rail is drawn by two points ([12](12-panel-layout.md) §3.2), so its cut length is its path length rounded up to the
project's cut increment, never what stands on it. The heading of a strip on a rail prints that length; the rail's
free length, `L` minus everything on it with its end brackets, stands in the rail's Properties. What does not fit is
EW-LAY-010 ([12](12-panel-layout.md) §4), never a longer rail: "-X1031 occupies 449.0 to 487.2 mm on rail 1, beyond
its 0.0 to 470.0 mm; shorten it or move it".

### 6.3 What the check says

| Rule | Says | Its fix |
|---|---|---|
| EW-MFG-020 | "-X1011 has no end plate after its last terminal PE" (warning) | Where a terminal's part names an end plate: Add the end plate EW-GEN-EP-1 after PE (the strip's own accessory after its last terminal). Its hint: add one in the strip editor (Add accessory, kind End plate), "or name the end plate in the terminal's part, under Accessories, so every strip gets it." |
| EW-MFG-021 | "The bridge BR1 of -X1021 (terminals 1 to 4) has no part" (warning, in release too: a project made before a bridge could have a part releases as it did) | No quick fix: its hint points to the Bridge part cell of the strip editor, whose part dialog chooses it |
| EW-LAY-010 | a rail too short for what stands on it, per item past its end (above; an error) | its quick fix, move to a carrier it fits |
| EW-CORE-085 | "-X1011:N names the variant RD, which EW-GEN-TRM-1 does not hold" | Use the part's own number (then a variant in Properties ▸ Parts ▸ Variant) |

A strip whose terminals have no part asks nothing of its end plate: the part decides whether one is needed.

## 9.3 Cut lists (FR-MFG-030)

`cut_list` (list kind `cut_list`) is everything the fitter cuts to length, in five groups, **one row per piece**,
the pieces of one part and one length together so that the fitter cuts them in one go; the pieces of one length that one
duct is cut into are one row with their count:

| Group | Pieces together by | Piece length |
|---|---|---|
| Rails | rail part and piece length, in the legend's order | the rail's path, rounded up to the cut increment |
| Ducts | duct part and piece length, each duct with the accessories it names per unit (its cover) beside it | each piece it is cut into, rounded up: one for each straight part, shorter where another duct meets it, two where one crosses it (`CarrierGeom::pieces`, `carrier_cuts`); Properties, the assembly list and the rework list say the same pieces |
| Cables | (each cable, in natural order of its tag) | its length as entered, rounded up; a pre-assembled cable ([08](08-numbering-terminals-cables.md) §7.3) is not cut and is left out |
| Wires | wire part, else size and colour, and length, each in the numbering order | the wire list's length, never rounded again |
| Tubes | tube part, else material, size and colour, and length; after each part's pieces its order row with the column Order m, which a project without such a row leaves out ([11](11-algorithms-outputs.md) §8.2) | the tube's cut length, its length and the cut allowance at both ends ([11](11-concepts-rules.md) §2.4 rule 6), rounded up; an estimated length after "≈", which the head explains: measure before it is cut |

A row prints the part number and description (or the wire's size and colour, the tube's material, size and colour),
For, the one piece it is for by its name, printed whole (the carrier by its label and its surface, "Rail 1 ·
Mounting plate, page 902", as the assembly list heads it, since each surface counts its rails from 1; the cable by its tag; the
wire by its number; the tube by its line tag, else by its two ends "-201K1:3 →
-201X2:1", named as From and To name them), From and To, where a wire, a cable or a tube
runs, named as the wire list, the cable list and the tube list name its ends, so that the wire is laid from this list
(a rail and a duct leave them empty), Pieces (1, but for a duct cut into several of one length), the
piece length in millimetres and the total in metres. No cell names more than one thing, so a name never shrinks or is cut off on the page or in the Excel
file, however many pieces share a part and a length. A piece without a length prints
"length missing"; a field wire or a tube made on site (`site_ends`, [13](13-manufacturing-outputs.md) §2.1) is
cut on site and left out (from `cut_list` and `tube_cut_list` alike). A wire's length along a way that no longer holds
([12-3d](12-3d-routing-thermal.md) §8.5) prints after "≈", piece and total alike, and the head says so (§3.6). The cut
increment is the project's (`workshop.cut_increment`, [07](07-symbols-parts-macros.md) §2.5; Project properties ▸
Workshop ▸ Cut to), 5 mm unless set; a piece is rounded once, here. A cable's core is cut with its cable and is no wire row; a duct's cover is cut
to the duct's pieces, and a rail is never cut by a duct. Rails and ducts come from the layout: a project without one lists none.

**The list is the shop's, and says so.** A tube to a cylinder is cut where it is laid, because its length follows the
machine: the length the tube list prints says what to bring, not what to cut. So the cut list holds what the bench cuts,
and where the project has wires or tubes made on site its head counts them and says where they are: "Made on site, so
not in this list: 6 wires and 4 tubes with an end outside the cabinet. The wire list and the tube list hold each of
them, and the parts list counts the metres of every tube." / "Ter plaatse gemaakt en daarom niet in deze lijst: 6 draden
en 4 slangen met een eind buiten de kast. De draadlijst en de slangenlijst bevatten ze allemaal, en de stuklijst telt de
meters van elke slang." (each part only where the project has such wires or tubes). The order row of a tube part counts
this list's pieces alone. A project without a layout space, whose cabinet
nobody drew, has the same list: a tube or a wire from one location to another is made on site there too
([13](13-manufacturing-outputs.md) §2.1); the head of its consumables says that they count what its ends take.

| A tube from the valve in +CAB to a cylinder on the machine | |
|---|---|
| Tube list | its row, with both ends, type, colour, length and its source; Location change says where it goes |
| Tube labels | a label at each end |
| Parts list, order list | its metres with every other tube's |
| Cut list | not a row; counted in the head |

**A list's head.** What a reader needs to read the list stands at its head, one sentence a row across the table
(`GroupFooter` rows before the first data row), so that it goes where the list goes: its pages, its CSV and XLSX, and
the window. Neither a sort nor a grouping of a report block moves it. A list that holds the cabinet's share alone says
what it leaves out and which list names it: the cut list and the tube cut list the wires and tubes cut on site, the
consumables and so the order list the wires laid on site, and the cut list, the consumables and the order list the
ferrules and lugs crimped on site (§3.6). Where the list has a tube of a known length and the project a cut allowance,
the head names the allowance, as the tube list prints the length and this list the piece.

**The tube rows are the cut list's.** The tube cut list of [11](11-fluid-power.md) §8.2 is the Tubes group: one row
source, one list. A stored report block of kind `tube_cut_list` (a project made before) prints the cut list's Tubes
group under its own title, and Report block… no longer offers that kind.
