# Panel layout: 2D, 3D, routing, wire lengths and thermal: 2D panel pages

A chapter of [Panel layout: 2D, 3D, routing, wire lengths and thermal](12-panel-layout.md), whose table says where each section lives.

---

## 5. 2D panel pages

### 5.1 Page model

A `panel_layout` page ([06](06-schematic-editor.md) §2.2) shows **one surface** (FR-LAY-010): the plate on one page,
the door on another, each wall on its own. It carries:

- `Page.scale`: a ratio from the configured series (1:1, 1:2, 1:5, 1:10, 1:20, 1:50, 1:100) or `NotToScale`; the title
  block prints it; a page still not to scale takes, with its first surface view, the first ratio of the series at
  which the surface's outline fits the drawing area (a chosen scale kept), a page without a frame form reading the
  default frame grid's area;
- the page item `surface_view {surface, datum_at, label_mode?, labels?}` (`side`, `clip` and `layers` kept verbatim
  until typed, [03](03-domain-model.md) §6);
- embedded report blocks: the legend, where a person put it on the page (§5.4).

The page is an ordinary page of the page order: its title block, Prev and Next and its contents entry are derived.

**One page per surface.** A page is one surface at one scale with one datum, one legend and one drawing for the
workshop: the door's page is what the fitter takes to the door. The plate behind the door shows on the door's page on
the screen (§5.2).

**No orphan panel pages (`New page… -> Panel layout`).** Creating a `panel_layout` page through `New page…` (`page.new`)
never leaves an unbound page whose `panel_tables()` is `None` without an immediate path forward:
- When the project already has one or more enclosures, choosing Type `Panel layout` in `New page…` shows a **Surface**
  selector defaulting to the first cabinet surface without a page yet (such as Door or Bottom, or any other face from
  `surface_offers`). Confirming creates the page, adds the `MountingSurface` record if that face does not yet exist,
  copies the cabinet's structure, sets the fitted `surface_view`, and adds its legend page in one undo step.
- When the project has no enclosure yet—or whenever a user opens an existing `panel_layout` page that holds no
  `surface_view` (`panel_tables() == None`)—the canvas displays an inline empty-state overlay ([16a](16a-components-more.md)
  §6.17) explaining that no cabinet surface is bound to this page, with two direct buttons: **Place enclosure…**
  (`layout.enclosure_new`, creating the enclosure and binding its mounting plate) and **Show cabinet surface…**
  (`layout.surface_page`, enabled when an enclosure exists, binding the chosen surface onto this page). A layout page
  the enclosure form makes stands in the enclosure's location, which its title block prints, and is titled "Cabinet
  layout" alone: a title naming the location went stale when the location was renamed or merged.

**Projection.** A model point (u, v) of the surface maps to paper by
`x = datum.x + u·num/den`, `y = datum.y − v·num/den` (paper y points down), computed in i128 nm with one
rounding to the nearest nm. Changing the scale changes no stored pose. **The surface takes the whole sheet**: a new
view fits the outline it draws (the enclosure's for the plate, the sheet's for any other surface) to the frame's whole
drawing area, less the line of the caption under a face, at the first ratio of the series that holds it, and centres it
in that same room, so that what fits stands inside the frame with its caption; nothing is kept free for a legend, which
is a list page of its own (§5.4). **Fit the layout to the sheet** (`layout.fit_sheet`, a panel page's context
menu, Page ▸ Order and Enclosure's split on the Draw tab's layout group beside Rail and Duct) does the same to the
view a page has: one `page.surface_view.set` with the fitting scale and the centred datum, its labels and label mode
kept, so it changes the datum and the scale and never a stored pose; on a page drawn so already it is refused in words
("The layout takes the whole sheet already"), and so it is while a legend box still stands beside the layout, whose
room the plate would take ("The legend stands beside the layout: choose Move the legend to its own page first, …",
§5.4). A Scale typed in the page's Properties at which the outline runs over the drawing area says so in a toast whose
action is Fit the layout to the sheet ("At 1:2 the layout runs over the frame's drawing area. Fit the layout to the
sheet draws it at 1:5, centred."; `Session::layout_overruns`), and a ratio that is no scale (`1:4.5`, `2:9`) is refused
in words ("`1:4.5` is not a scale; type 1:n …").

`page.surface_view.set {page, surface, datum_at, label_mode?, labels?}` sets the view on a `panel_layout` page and is
refused on another kind (`labels` absent keeps the view's); a second set replaces the view in place; the view
cascades with its surface. The page's **Surface** row offers every surface of the project's enclosures in words
("-UC1 door", "-UC1 mounting plate"), and those not made yet with "(new)": choosing one makes it as §3.8 does. **The
stated scale holds on paper:** the frame maps the page to the sheet at `scale_ppb` (0.986282578 on every QET-compatible
frame and the starters), so the projection divides by it too, `num/den = 10⁹ / (n · scale_ppb)` (10⁹ without a map),
i128, one rounding half away from zero; the datum stays in page coordinates. On the sample's 902 the 600 × 800 mm
enclosure measures 120 × 160 mm printed at 1:5. A page without a scale draws the surface at 1:1 on the page. The
projection is built in `ew-scene`'s `panel` module from a view that `ew-api` fills from the layout queries.

### 5.2 Layers of the display list

A panel page is drawn by the same `page_display_list(page, layer, lang)` query as every page, with the panel layers
surface, carriers, placements, features and dims plus the shared frame, labels, tables and highlights
([09](09-reports-forms-output.md) §4.1). A placement move rebuilds `placements`, `labels` and `features`, never
`carriers`, `frame` or `tables`.

| Layer | Content |
|---|---|
| `surface` | the plate's page: the enclosure outline, the plate outline and the usable polygon thin dashed; any other surface's page: its sheet's outline and its edge margin thin dashed; a door's hinge as a row of short ticks outside its hinge edge with the word "Hinge"; the datum mark at the datum corner (two short arrows along the edges, "0"); and, on every page but the plate's (a plate is always seen from the front), under the drawing the caption, the surface seen from its side: "Door, seen from outside", "Bottom, seen from below; the door's edge at the top"; on the top's, the bottom's and a side's page "Door's edge" outside the edge that meets the door (along a side's upright edge, reading bottom to top); the caption in `text.normal`, the hinge's word, the door's edge and the datum's "0" in `data.small`, so that they read at the page's fit zoom |
| `carriers` | per carrier by ID its outline rectangles and a rail's axis as a chain line, drawn whole |
| `placements` | per placement by ID its `front_2d` outline, else its front shape (a rectangle, or a circle for `round`), else its footprint rectangle (an unknown footprint dashed); a screwed part on a door's or a wall's page dashed, since it sits inside; a device that is not fitted a ghost (below) |
| `labels` | first the ground of every text below, then the page's notes, a duct's "W×H" in millimetres per carrier by ID, the labels (§5.3) and the glands' tags |
| `features` | per hole of `surface_features`: a round hole as its circle at true size, a rectangle as its outline with its corner radius, each with a centre mark; thin solid where no footprint covers it, thin dashed under a footprint (a hidden line); a hole by hand carries its `SurfaceFeature`'s entity, a derived one its owner's; a cable's gland also draws the room of its nut thin dashed and its cable's tag under it |
| `dims` | empty: dimensions are not built (§5.5) |
| `tables` | an embedded legend |
| `frame` | frame and title block |
| `highlights` | selection, findings; screen only, never exported; on a door's page also the plate's rails, ducts and footprints behind the door in the tertiary text colour, so a handle is put in front of its switch |

**The plate's page** has no caption: a plate is always seen from the front, and the hole table's heading names the side
and the corner. It draws the zero corner and the holes as every surface's page does, and so does the plate's page of a
project made before 0.4.0: its rails' and ducts' fixing holes, its parts' holes and the "0" appear on it, and nothing on
it moves (owner, 2026-11-27).

**A device that is not fitted** ([03](03-foundations.md) §4.2) stays in its place as a ghost (owner, 2026-12-29): the
lines of its placement in the thin pen, 4:2 dashed in the dashes of `P052`, and its tag in brackets, "(-F2)". No cross
and no word; it prints and reaches the DXF, with no hole, no end brackets and no item number. The **dashed lines** of
a panel page are told apart by their pen and their dash: a size that is not known (`P026`, its own dashes), a hidden
hole under a footprint (`P013`, in the dashes of `P026`), the plate's rails, ducts and footprints behind a door
(`P013`, its own short dashes, in grey and on screen only), and a device that is not fitted (`P013`, the long dash of
`P052`).

Carrier outlines and duct labels carry the carrier's entity, footprints and labels the placement's; the surface
outlines and a rail's axis carry none, so a click on a footprint selects the placement. **Texts stand on a ground of
the paper's colour** (decided 2026-12-05): every text of the labels layer (a tag, an item number, a duct's size, a
gland's tag) is drawn after the lines and holes under it, on a ground of the paper's colour 0.25 mm beyond its ink, as
far as a schematic page's wire stops short of a text, so that a rail's axis, an outline or a hole never runs through
it; nothing moves. The layer draws every ground before any of its texts, a note of the page included, and a ground
stays inside the frame's drawing area, so no ground covers a text. A ground names no entity: a click and a band select
by the texts and lines. A DXF has no paper and writes no ground: there a text stands over the lines. The carriers are
drawn whole (no longer cut round the labels), so a placement move rebuilds no `carriers` layer. The caption, the hinge word
and the datum's "0" are in the project's language at the label style's paper height.

**Ducts butt-joint at corners, T-junctions and crossings.** Where horizontal and vertical duct segments meet on a
surface—at a corner of one polyline duct or where separate ducts meet at a corner, T-junction or 4-way crossing—the
vertical segment stays continuous across 4-way through-crossings and extends across corners to the outer edge of the
meeting horizontal duct (even when drawn to the horizontal duct's near wall rather than its centreline). The
horizontal segment retracts flush against the vertical duct's side wall and splits across 4-way through-crossings so
outlines never overlap and no corner gap remains (a vertical branch meeting a continuous horizontal duct stops flush
against the horizontal duct's wall). `carrier_geometry`'s outline and length (and thus the legend, the BOM and the cut
list) hold these butt-jointed dimensions. (Typed datum-relative placement of rails and ducts is specified in
[placement and layout checks](12-placement-pages.md#32-rails-and-ducts) §3.2.)

### 5.3 Labels

- `layout_label(p)` is the device's displayed tag on the page. With `label_mode = abbreviated`, identifier
  suppression removes the aspects equal to the page's: on the sample's layout "+CAB-X1031" prints as "-X1031" and the
  full tag stands in the legend. Frozen tags print as frozen.
- A placement of one function prints its device's label without a ":" suffix. A terminal is placed only through its
  strip.
- **Fitting policy.** The label keeps its style's paper height. The fit test compares the label's ink box plus 0.1 mm
  per side with the footprint's paper rectangle. If it does not fit, the label is turned by 90°; if it still does not
  fit, it is placed outside with a leader; it is never shrunk. **A text keeps off the holes**: a tag, a balloon or a
  duct's size whose ground would cut a hole inside its footprint moves by the least that clears it, along or across, and
  stays where nothing inside the footprint is clear; a place a person gave a label stays his. At 1:5 the sample's 18 mm breaker -102F1 is 3.6 mm wide
  on paper: its tag fits turned. On a door's or a wall's page every tag stands outside its front, above it first: across
  the front it would cross the centre mark of the cut-out.

`layout.label` is a constant of `ew-scene` bound to the `xref.device` style (1.83 mm em), not a slot kind of the symbol
library. The ink box is estimated as the shaped text's advance + 0.2 mm by the face's cap height + 0.2 mm, plus the
descent only when the text has a descender, and compared with the footprint in page space; a label placed outside
starts its leader 1.5 mm off the footprint, above it, or below when above leaves the surface.

At a small scale the tags of one rail would run into each other, so:
- **What a label shows.** The view's `labels` chooses the tag, the item number or both. The **item number** is the
  placement's position in `layout_legend` (§5.4), read by the labels layer from the same query as the legend, so the
  two cannot disagree; it prints in a **balloon** (a circle in pen 0.18 around the number in the label style, 0.3 mm
  inside), centred in the footprint when it fits, else outside with its leader as a tag. **A rail and a duct have one
  name**, "Rail 1" and "Duct 5" (`carrier_labels`: the kind and the number within it), and every view prints it, as the
  legend's row, the cut list, the hole table, the assembly list and Properties do; never the position of the legend's
  row, which would be a second number for one piece. A duct's stands before its size on its longest segment (alone
  where that does not hold both), a rail's in the middle of its longest stretch free of devices and holes, across the
  rail where the stretch is shorter than the name, or before its start where none holds it. With both, the balloon
  stands left of the tag in one label. The Properties row Labels sets it, and so does the page's menu (Labels: Tags,
  Item numbers, Both, the current one checked; `layout.labels {show}`); Add legend on a page that shows tags
  answers with a toast whose Show item numbers switches it.
- **Tags where they fit, balloons where they do not** (`labels: tags_or_numbers`, Labels: Tags or numbers). A device
  prints its tag inside its footprint where the tag fits whole at the label size, across or turned (the fit test
  above, never shrunk); where it does not (a terminal, a small part) it prints its item number in a balloon instead,
  centred in the footprint where the balloon fits, else outside with its leader. Every view of a plate the window
  makes takes this mode, whatever the scale; a view of a door, a side, the top or the bottom takes Tags, since its
  devices stand apart and a tag beside its device reads better than a number to look up; tags, item numbers and both
  stay as choices, and the legend lists every position whatever the mode. An older build reads the value as one of a
  newer format and draws tags.
- **Crowded labels move apart.** A label placed outside its footprint takes, left to right by footprint, the first
  place that overlaps no label placed before it (labels inside their footprints and moved labels stand first): its
  first side (above, or below when above leaves the surface), the other side, then one stack level (its height plus
  0.5 mm) further out on either side, up to four levels; a place other than the first must stay on the surface. The
  leader runs from the label to the footprint's edge. A row without collisions prints as before.
- **The short form.** A label leaves out the location its page shows: on the cabinet's own layout "+CAB-102Q1" prints
  "-102Q1". This is one rule for every page, a schematic page too (`page_display_structure`, §5.6); a list's page has its
  own ([09](09-reports-forms.md) §3.6). Devices still take
  their structure from the page's own slots only.
- **A label can be moved.** A drag of a label (or balloon) that stands off its footprint moves it alone; one inside
  its footprint moves alone once its placement is selected, else it goes with its device's drag. With one placement
  selected its label shows a dashed box 2 points off the text with a handle outside its top right corner, so that the
  tag stays readable, and the pointer over a label that drags alone, or over the handle, is the grab hand
  (`layout.label_move {placement, at?}`); `Placement.label_at` stores the label's centre as an offset from the
  footprint's centre in the surface's frame, so it moves with the placement; a label off its footprint gets a leader
  to the footprint's nearest point. Reset label position in the placement's menu removes it (greyed with its reason
  while the label stands where the rules put it); Reset label positions in the page's menu removes every one of the
  page in one step (`layout.labels_reset {placements}`).

### 5.4 Legend

`layout_legend(surface)` rows: position, tag (a rail's and a duct's name: "Rail 1"), manufacturer, part number,
description, quantity or length. A
quantity that is not a count of pieces prints with its unit ("0.47 m" for a rail), since a legend, in a box or as a
page, is made without a Unit column; a count prints bare, and the CSV and XLSX write the number beside the Unit
column. **Order:** on the plate's legend the enclosure and the plate first (each followed by any added parts without a
place of their own, such as a lock or a fan), the carriers (rails, ducts) next; on every surface's legend then its
placements by tag in natural order, each with the part it realises (so -101Q1's switch is a row of the plate's legend
and its handle a row of the door's) and under it any added parts of that owner — and for a strip placed as a strip, of
its terminals — without a place of their own (`fitted_added_parts`, leaving out the use the owner's own row already
names), then the glands placed on it by their cables' tags,
then layout-only accessories: the rails' end brackets, the carriers' covers, what the parts of the rows above
bring (a gland's locknut) and the accessories that stand in the strips placed on it as strips (their end plates, a
strip's own; not where only another part of a strip is placed), one row per part, so that the page shows every piece the assembly list fixes on its rails. Positions are derived and
renumber when rows are added; balloons and the legend read the same query, so they cannot disagree. Rows come from the
same `RowSet` as XLSX and CSV. Where the surface holds a device not fitted, a line above the rows says how the page
draws it ("A dashed device, its tag in brackets, is not fitted."), short enough for a legend box beside the layout.

**Add legend** (the page's right-click menu, Page ▸ Order ▸ Add legend; Select at rest says so over the free spot)
puts an embedded `enclosure_legend` block on a panel page that shows a surface and holds none: in the largest free
part of the frame's drawing area right of, left of, below or above the layout (its outline as projected), 10 mm off
the layout and 5 mm inside the area, when that part is at least 60 × 40 mm and the legend prints every row and every
text whole there; else it makes the legend page (below). Such a legend prints position, tag, quantity, part number and
description through the block's own printed columns (`ReportBlock.columns`: `{key, weight}` per column, absent means
the kind's layout, which an older build prints). A block with its own columns is a **lookup table**: one flow column
across the block; each column as wide as its widest text, the last taking the rest; the box ends under its last row,
so the block's rectangle is the room it may take. **Where the block is narrower, the legend keeps its identifiers
whole and wraps its prose**: a part number cut to "…" is worth nothing on paper, where no tooltip reads the rest, and a
reader of a panel layout looks an item up by its position, its tag and its part number; the description only says
what the item is. A column of text (the description) is prose, every other one (position, tag, quantity, part
number, manufacturer) an identifier. In this order, until the columns fit: every column shrinks its text to the 1.8 mm
cap height, the prose first, then the quantity and the part number, the tag and the position last; the prose narrows
to its widest word, a description that no longer fits wrapping at its words onto further lines at that size, its row
growing by a line pitch for each further line; the prose narrows further and is cut; last, an identifier is cut (a
column cut to nothing prints nothing), which only a box narrower than its identifiers at the smallest size meets.
Where the wrapped rows need more height than the block has, no description wraps and each is cut in its row instead:
the box keeps every row before whole descriptions. The legend does not ask for a wider box: the room beside a layout
is the frame's, and a legend that waits for a person prints cut texts until then. A legend a person adds draws no drop
shadow and fills its header row a light grey (`LOOKUP_HEADER_FILL`, 232 of 255); a block without its own columns
keeps its 2.61 mm shadow and its grey header and prints its four columns (position, tag, quantity and part number at
weights 10 : 22 : 16 : 35) in two flow columns. On its page Select picks the legend by its box, a drag moves it and,
with the legend selected, a drag of one of its corners resizes it (`fields.set` of `embedded.rect`, on whole
millimetres, at least 30 × 20 mm; a bottom corner sets where its room ends); Delete removes it. 100 mm wide, the
starter's texts print whole; 60 mm wide, every position, tag, quantity and part number stays whole.

**The legend is a list page of its own, right after its layout page.** A page block of kind `enclosure_legend` that
names its layout page (`ReportBlock.layout_page`, [09](09-reports-forms-output.md) §2.2) lists the surface that page's
view shows, and is a list like any other: it runs on over as many pages as its rows need, on the set's own frame (09
§3.8), with its own printed columns and caption (made with position, tag, quantity, part number and description; the
manufacturer and the unit are among the others List columns… offers), in the project's language, in the contents and
the PDF outline, and `ew export report --block <its ID>` (or its printed folio, 902.1, or the layout page's number,
902, its `first_folio`) writes it as CSV or XLSX. Its pages follow the layout page, 902.1, 902.2 … after 902 (09 §3.2
says where those are taken). Its Properties show the layout page it follows (Layout page) and not its first folio and
section, which it keeps for older builds and this build does not read. Its title names its layout: "Legend of layout
902", "Legenda bij layout 902" (the title `Legend of layout {layout}`, `{layout}` the layout page's folio, so a
renumbered layout renames it); a legend page's Properties show the title as the page prints it, and the title row's
explanation names `{layout}`. `ew export report --kind enclosure_legend` writes the legend of every surface a layout
page shows, in page order, each after a heading row "Layout 902" (09 §2.2), and a list block of the legend's kind that
names no layout page (Output ▸ Reports ▸ Report block… makes one) lists the same on its pages. Deleting the layout page
deletes its legend list.

- **A view the window makes gets its legend page in the same gesture:** Enclosure… for the plate, the page's Surface
  row, and the act that opens a surface's page (§3.8), each in one undo step with the page (a location, a layout page
  and an enclosure the act makes stay steps of their own before it). A surface with nothing placed prints its legend's
  header alone until something is.
- **Add legend** puts the legend on the layout page itself only where it prints every row and every text whole there
  (above); otherwise a toast says so in words ("The legend does not fit beside the layout whole, so it has a page of
  its own: 902.1") and Add legend makes the legend page. A layout with a legend, on the page or as a page, is offered
  no second one ("This layout has its legend on a page of its own"), and `report_block.create` refuses a second legend
  list of one surface in words: the two would print the same folios.
- **A legend belongs to its surface, not to the page.** Its rows are the surface's and its positions are the
  surface's balloons, the same on every layout page that shows it (a second page of one surface, a detail at another
  scale), so a second list would print the same rows twice. Of the layout pages that show the surface, the first in
  page order is the one the legend follows, whichever of them it was made from: its pages are that page's sub-pages,
  its title names that page, its rows link to that page's footprints, and a renumbering or a new page earlier in the
  order moves it with them. Every layout page of the surface links its labels to the one legend, and is offered no
  legend of its own ("This layout has its legend on a page of its own"; Add legend's toast names the legend's folio).
  `ReportBlock.layout_page` still names the page it was made from, which tells the surface.
- **An embedded legend made before keeps printing as it does.** **Move the legend to its own page** (the legend's
  context menu, Page ▸ Order; `report_block.legend_to_page`) removes the box and makes the legend page in one undo
  step: the rows are the same surface's, and the printed columns are the box's own, or the five above for a box
  without its own.
- **A layout made before keeps its datum and its scale as stored** (§5.1). To give such a page the whole sheet once
  its legend has gone, **Fit the layout to the sheet** fits its view as a new view is fitted, in one undo step (§5.1).
- **From the drawing to the row and back** (the cross-references' links and their resolution, 09 §4.2). A row's tag
  on the legend page links to the device's footprint on the layout, which is that link's target (`ew:pl`), so a click
  on it goes there, in the window and in the exported PDF. Back, Follow reference (F) over a device or its tag or
  balloon on the layout, or with the device selected, goes to its row (the row is the target `ew:lr`). The labels
  themselves are no links: on an editable page a click on a link follows it, and a click on a label must select and
  drag its device. A layout without a legend page draws no target, so its drawing is unchanged.
- **What it does not do.** Keep the legend when the layout page it was made from is deleted while another page shows
  the surface (the record names that page, and its delete takes the legend with it); a legend page of a page of
  another kind; rows in any order but `layout_legend`'s (the positions are the balloons' numbers); wrapping a
  description on the list page (a list's cells do not wrap, 09 §3.8: the column takes the room the others leave, as
  every list's does).

### 5.5 Dimensions and model views

Neither is built. Dimensions on a panel page and views of the cabinet from another side than a surface's come with the
3D view: a surface's page states its scale and its datum, and the hole table states every hole's place from that
datum ([13](13-drilling.md) §9.2), which is what the workshop measures from.

### 5.6 Where devices stand: the location a page shows and a tag prints

**A page without a location of its own shows the location of the one cabinet whose devices it draws; the others print
theirs. Nothing is written on the page, so it holds whichever way a device got its location, and after an undo.**

It is one derivation, `PageDisplayStructure` (`page_display_structure(page)`, `ew-derive/src/structure.rs`), which the
displayed tag, the layout labels, a layout legend's rows and the title block's `{page.location}` read. First match wins:

1. the location typed for the page or its section;
2. on a layout page the cabinet its view shows;
3. of the locations of the devices drawn on it: the only one; else the only one that a cabinet holds (`cabinet_of`);
   else, where one cabinet holds all of those (+CAB1 and its door +CAB1+DOOR), that cabinet's own;
4. none: devices of two cabinets, or of two locations before either has an enclosure. Every tag then prints its own.

- **A device without a location does not count, and does not hold the rule back.** Its tag prints none and stays short.
  To ask first that every device has one would make all the cabinet's tags grow after the first of two field devices
  is given its place, and again with each symbol drawn later. EW-CORE-086 and Set location… name such a device.
- **It is what the page shows, not where its devices stand.** `page_structure` keeps the typed location alone: a device
  without a location takes that one (`structure_of`), so a reckoned one there would put the motor in the cabinet and
  would be reckoned from itself. The page tree, the contents list, the pairing of interruption points and the page's
  full name read `page_structure` too. Which cables leave a cabinet reads the devices (`device_place`), never a page.
- A strip's tag is printed by the same rule, its terminals with it. The cabinet's side has no mark of its own.

**Who has no location yet is one question:** `unlocated_drawn(q: &Q) -> Vec<(Id<Device>, bool)>`
(`ew-derive/src/layout/queries.rs`), every fitted device drawn on a wiring page (multi-line or single-line) without a location,
whatever its part says of mounting, placed or not. A terminal, a child and a sensor on an actuator stand where their
`structure_parent` does, so that one is listed for them. A cable, which runs between places, and an earth connection are
not listed. The `bool` is `stands_outside`, the guess the ticks start from; first match wins:

1. it stands on the machine (`OnMachine`): outside;
2. its every wire and core ends at a terminal's field side or, as a cable's core, at a device in the cabinet: outside;
3. a part of it declares how it mounts (rail, screws, cut-out, busbar): inside; its parts all declare that they are not
   mounted: outside; a part mounted on its parent, or one that says nothing, leaves it to the next rule;
4. its category is field equipment (a sensor, a motor): outside; anything else: inside.

What the drawing shows goes before what the part declares, and that before the category: a fan or a door sensor whose
part goes in a cut-out starts inside, a rail device in a field box at the far end of a cable outside, a valve terminal
for a rail inside.

| Place | Becomes |
|---|---|
| `PageDisplayStructure` | Rule 3 above in place of "the one location its devices have" |
| `pages_to_locate` with its helpers and its `Session` method, the form's `pages` field and parameter, `form-locate-pages`, `toast-locate-pages` | Removed: no command writes a page's location for its tags. `give_location` takes devices alone |
| `would_print_location`, its `Session` method, `locate-row-prefixed` | Removed: a row names its device; the table's heading says once "A tag prints its location where its page shows another." |
| `unlocated_drawn`, `stands_outside` | As above |
| `unlocated` | Stays for Auto-fill rail…: the devices to mount that have no location and no place, drawn or not |
| `fill_candidates`, `fill_offer` | A device without a location that `stands_outside` starts unticked, as in Set location…; marked devices start ticked whatever the guess |
| `proposed_cabinet_location` | The order under this table |
| Create enclosure's form (`enclosure_form`) | With nothing proposed: New location where the project has no location but a supply's; else an empty list with the line "Choose a location. These have an enclosure: +CAB1, +CAB2." under it |
| Set location… (`act_layout_locate_devices`) | **New location** last in its list, its code typed under it (`new_location_field`, empty at first); parameter `new_location?`. It opens at the cabinet's location while a listed device starts inside, else at the location outside every cabinet that most devices have (never a supply's), else at New location. Choosing a location sets the ticks: the devices inside for a location of this cabinet, those outside for any other. A script that names neither location nor devices gives the cabinet's to those inside |
| Its words | Title "Set device locations"; tick column "Assign location"; refusal "Tick the devices that take the location". The toast names Unplaced devices for a location of the cabinet alone, else it is that of Devices ▸ Location… |
| Devices ▸ Location…, Move to location… (`act_devices_set_location`) | New location likewise, also in a project without a location, where the form was refused. It starts at the project's first location that is no supply's, else at New location |
| Create enclosure's making of a location (`act_layout_enclosure_new`) | One function that the three forms call, moved out of it: `location_given_or_new(&mut self, action, params) -> Result<(Uuid, String, bool), Outcome>`, the `bool` whether it was made. A code that a location at the top has is that location. The two location forms fold the making into their one undo step; a refusal takes it back |
| Properties (`act_props_set`, `commit_text`, `commit_value`) | The code stays: the page's rule follows. The refusal `typed-node-missing` names the place: "Location “+FIELD” is not in the project. Make it in Project structure first; one below another is written after it, such as +A1+B2." It is the refusal of every typed function and location, so the forms and the tables say it too |
| Auto-fill rail… (`act_layout_auto_fill_rail`) | Gives the cabinet's location with the fill; the page's rule follows |
| `gland_note`, `gland_why` | One reading of `unlocated_drawn` gives the sentence and the button. Some wait: "No cable leaves this cabinet: each has its ends in one location, or an end not wired or on a device without a location. Give the devices outside the cabinet their location." with Set location… as its button. None waits: "No cable leaves this cabinet: each has its ends in one location, or an end not wired. Give the devices outside the cabinet another location: Location in Properties." without a button. Place cable glands is refused in the same words |
| The plate's hint "Next: give the cabinet's devices the location …" (`command_bar.rs`) | Stands while a listed device starts inside: a motor left over does not hold up the next step |
| The user guide (Panel layout), the release lines of Set location… and Create enclosure | Say the above; the line on the page's tick goes |

**Which location Create enclosure… means** is one question too, `proposed_cabinet_location(q, page)`, for a person does
not choose what the program knows. First match wins: that of the enclosure the page shows; the one the page prints in
its title block (typed or derived, `PageDisplayStructure`); the one most devices on the wiring pages have; the only one
with an enclosure; the project's first. A supply's counts only where its enclosure is on the page. Where several have an
enclosure and nothing before that decides, the list stays empty and the form names them: the one case a person answers.
Change its cabinet… takes the location chosen in the form.

The walk: page 101 has no location and draws -101F1, -101K1 and strip -X1 for the cabinet, motor -101M1 on a cable, and
-101B1, a field device whose part is not mounted.

| What a person does | The window says | Tags on page 101 |
|---|---|---|
| Nothing yet; the project has no location | Create enclosure proposes New location, CAB1 | All short; the title block names none |
| Creates +CAB1, then **Set location…** | Five rows at +CAB1; -101F1, -101K1 and -X1 ticked | -101F1, -101K1, -X1, -101M1, -101B1; title block +CAB1 |
| Then presses **Set location…** on the bottom's page | -101M1 and -101B1, both ticked, at New location; the person types FIELD | -101F1, -101K1, -X1, +FIELD-101M1, +FIELD-101B1; the glands of the cables wait |
| Or types +FIELD in **Properties** of -101M1 | Refused: make it in Project structure first. Made there and typed again, it is taken | +FIELD-101M1, the four others short; -101B1 likewise after it |
| Or marks both rows, **Devices ▸ Location…** | New location, FIELD; one step | As after the bottom's button |
| Or begins with **Auto-fill rail…** | -101F1, -101K1 and -X1 ticked; they take +CAB1 with the fill | As after the first Set location… |
| Undoes any of these | The step undone | As before it, the title block too |
| Draws -101K2 later | EW-CORE-086 and Set location… name it | -101K2; no other tag changes |
| Gives -101K1 +CAB2, which has an enclosure too | No message | Each tag prints its location; the title block names none. While +CAB2 has no enclosure only +CAB2-101K1 does |
| Types +FIELD for the page itself | The page's Location row shows it | +CAB1-101F1, -101M1: the person's word goes first, and a device without a location takes it |
| Gives +CAB1 and +FIELD before there is an enclosure | No message | Both print, until Create enclosure says which is the cabinet |

**An older project** changes in what it prints, not in what it stores: a page without a location that draws devices of
two or more locations, those of one cabinet among them, prints that cabinet's tags without it and names it in its title
block. Full tags, lists, labels and cross-references stay. The release line: "behaviour-change: A page without a
location of its own shows the location of the one cabinet whose devices it draws, also beside devices of other
locations: the cabinet's tags print short and the title block names it. In an older project such pages print so when it
is opened."

**Left out:** a change of the format, a check rule, a command, a setting; a location guessed for a field device; making a
location from the Properties row; the reckoned location in the page tree and the contents list, which hold what is typed.
