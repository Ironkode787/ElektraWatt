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
| `placements` | per placement by ID its `front_2d` outline, else its front shape (a rectangle, or a circle for `round`), else its footprint rectangle (an unknown footprint dashed); a screwed part on a door's or a wall's page dashed, since it sits inside |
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
- **The short form.** A page without a location of its own suppresses the location of the layout space its view
  shows: on the cabinet's own layout "+CAB-102Q1" prints "-102Q1". This is one rule for every page
  (`page_display_structure`, which the displayed tag, the layout labels, the legend's tag and the title block's
  `{page.location}` read): a page without a location of its own takes the cabinet its view shows, else the one location
  every device drawn on it has (a page whose devices have two locations, or none, takes none), so a schematic page of
  one cabinet prints "-102A1" and says "+CAB" once in its title block. Devices still take their structure from the
  page's own slots only. Give location… sets that slot, unless its tick is off, on a page on which every device then has
  a location, one of them alone in a cabinet: the page takes the cabinet's, and only the field's devices on it print
  theirs (`pages_to_locate`). A page with a device that has none takes none, since the device would stand in the cabinet.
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
column. **Order:** on the plate's legend the enclosure and the plate first, the carriers (rails, ducts) next; on every
surface's legend then its placements by tag in natural order, each with the part it realises (so -101Q1's switch is a
row of the plate's legend and its handle a row of the door's), then the glands placed on it by their cables' tags,
then layout-only accessories: the rails' end brackets, the carriers' covers, what the parts of the rows above
bring (a gland's locknut) and the accessories that stand in the strips placed on it as strips (their end plates, a
strip's own; not where only another part of a strip is placed), one row per part, so that the page shows every piece the assembly list fixes on its rails. Positions are derived and
renumber when rows are added; balloons and the legend read the same query, so they cannot disagree. Rows come from the
same `RowSet` as XLSX and CSV.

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
