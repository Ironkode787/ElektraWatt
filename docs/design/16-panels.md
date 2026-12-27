# User experience and user interface: navigators, properties, tables and history

A chapter of [User experience and user interface](16-ux-ui.md), whose table says where each section lives.

---

## 5. Navigators

### 5.1 Shared behaviour

- **Modes:** tree, list and table (FR-UI-008), switchable per instance; the page navigator adds a thumbnail mode
  from the cached page thumbnails (FR-UI-005, §14).
- **Scale:** virtualised to 100,000 rows; scrolling stays inside the frame budget (FR-UI-007, NFR-PERF-15).
- **Sorting:** natural, by the specified order of `ew-mltext` (X2 before X10; FR-I18N-010); folios in page order.
- **Badges** are text plus icon: unplaced, frozen, generated, Tbd, spare, finding count ("E 2").
- **Keyboard:** arrows; Left and Right collapse and expand; Enter opens the main representation; Space toggles
  selection; F2 edits an authored label (leaving the field takes it, Escape cancels, §6.3); Delete runs the domain delete command, with a preview when it cascades;
  typing jumps to the next row starting with the typed prefix (reset after 1 s).
- **Accessible names:** `"<label>, <kind>, <badges>, level n, m of k"`, for example "-X1031, terminal strip, 12 spare, level 1, 2 of 3". In the Pages navigator (§5.2) the level, position and set size are AccessKit properties of the tree item, not words of its name.

### 5.2 Catalogue

| Navigator | Tree levels | Table-mode columns, badges | Drag source to | Release | Domain doc |
|---|---|---|---|---|---|
| Pages | section → page; flat and section views (the pages by function and location are Project structure's) | folio, title, type, frame, change status, generated badge | reorder (renumber preview) | MVP | [06](06-schematic-editor.md), [09](09-reports-forms-output.md) |
| Devices | structure → device → functions (main or auxiliary, placed or unplaced) → representations; parts | DT, kind, function text, part, main location, findings | canvas | MVP | 06, [07](07-symbols-parts-macros.md) |
| Connections | potential → connection, or flat | wire ID, from, to, potential, csa, colour code, source, number, page | — | MVP (FR-UI-005) | [08](08-connections-terminals-cables.md) |
| Terminal strips | strip → terminal → clamps | designation, function text, level, part, potential, sides, bridge, state | strip editor (FR-TRM-013) | MVP | 08 |
| Cables | cable → conductors | colour code, csa, assignment, potential | edit-cable table (FR-CBL-016) | MVP | 08 |
| PLC | configuration project → station → rack → module → channel; bus ports | the PLC grid columns (FR-PLC-021) | coil or channel symbol | MVP (FR-PLC-020) | [10](10-plc-and-bus.md) |
| Potentials | potential → signals → nets → CPs | canonical name, aliases, type, voltage, class, colour, size, pages, members | — | MVP | 08 |
| Interruption points | name → points with direction and star source → partner cell | name, page-cell, direction, partner, state | — | MVP | 06 |
| Project structure | aspect → node → layout / section / page; Unassigned → section → page; the one order of the structure | code, description, counts, aliases | attach sections/pages, move/reorder nodes (Move up, Move down), move layout | MVP | [03](03-project-pages.md) §5 |
| Messages | severity → rule → finding | §8.4 | — | MVP | [15](15-checks-revisions-collaboration.md) |
| Parts | manufacturer → part → devices, under a line that leads to the Parts place (Open Parts) | quantity, library status (current, update available, local fork) | — | MVP Should | 07 |
| Unplaced devices | location → device | part, dimensions | rail or surface | MVP | [12](12-panel-layout.md) |
| Report blocks | section → block | kind, folio, filter, pages | — | MVP | 09 |
| Bus networks, fluid, layout, comments | per FR-UI-006 | — | — | 1.0 | 10, [11](11-fluid-power.md), 12, 15 |

**The Pages navigator.** The `pages` pane is a navigator, built from `Session::page_rows` once per revision. **Views:** flat (one level) or by section (the default: a node per section in section order, front
matter first, then its pages); the pages by function and location are the Project structure panel's, the one tree of
the structure, and `pages.mode {mode: "structure"}` is refused as any unknown view is. **Sort:** by folio (page order, the default) or by
type (the page type's declaration order, then page order). **Filter:** a text field; a row matches by words of what it
shows (folio, title, badges) and of its page's type in words, or by the typed text, case-folded, as a substring of its
folio or title, and the parents of a match stay shown and expand; the facets of §5.3 are not built. **Rows:** a page row reads `<folio> <title>` with the badges `generated`, `not printed`, `QET grid`
and `current` (the focused tab's page); every node starts expanded. A report block without rows has its place among the
rows ("912 Parts list", generated, not printed; [09](09-reports-forms.md) §3.1), which opens like any page and prints
nowhere. **A generated row stands for its block:** its menu offers Open in a new tab, Title block fields… (the project's
and the revision's fields, none of the page's own), Page properties, New page… and Delete report block “<name>”
(<first folio>–<last folio>), which deletes the block on the host card, as the Report blocks row does, one undo
bringing it back with its pages; several marked pages of one block delete it once, and drawn pages marked with it go in
the same step. On a row of a marking of several rows the entry names what the marking deletes ("Delete 1 page and 1
report block", the block's name only where the row is the whole marking), Copy pages… stands only while every marked
row is a drawn page, and a marked divider page greys Delete. F2 renames the block's stored title, `{n}` included. Copy pages… is offered on drawn pages only; a
reorder or a copy with a generated page marked is refused whole ("A report page takes its number from its report
block: change First page in the block's properties."). A section's divider page greys Delete: it goes with its
section (Divider in the section's Properties). **Node keys** are path strings (`s:<n>`, `s:front`, and `<parent key>/p:<page uuid>`
for a page, `p:<page uuid>` in the flat view), so a key is unique in every view. **Keys:** Up and Down move the row cursor, Left
collapses (or moves to the parent), Right expands, Home and End go to the first and last row, Enter opens the page in
the focused tab as a jump, Ctrl+Enter in a new tab; a click opens, a middle click opens in a new tab. A page opened
from the list takes the keyboard focus, so a tool's key works on it at once. Rows are drawn
with row virtualisation. **Accessibility** (§10.1): the list is a `Tree`; a page row is a `TreeItem` named `<folio>
<title>, page, <badges>` and a node a `TreeItem` named `<label>, section`; the level, the position
in the set, the set size and the expanded state are AccessKit's own properties, which a screen reader speaks in its own
way (they carry the "level n, m of k" of §5.1 instead of words in the name). Every view lists the page records and the
generated pages (FR-PAG-024's viewing part). **Order** ([03](03-project-pages.md) §6, `Section`; [06](06-concepts.md)
"A page moved into a section"): marked page rows dragged onto a page row of any section go before it, onto a section
header to that section's end (Front matter's header: the front matter), each as one `pages.reorder` naming the
section (pages dropped where they stand, as a section's last page on its own header, are no move: nothing happens,
no refusal); a section header dragged onto another goes before it (`sections.reorder`), onto Front matter's header it is
refused in words ("The front matter stays first…"); front matter does not move. Move
up and Move down (Alt+Up, Alt+Down, the Page tab's Order group) move marked pages one place, and at a section's edge
into the neighbouring section (the end of the one above, the start of the one below); on a marked section header
they move the section one place, and they grey only at the first and last row of the whole list. The row the cursor
stands on decides which: on a section header the marked headers move (else that header), on a page the marked pages
(else that page), so a marking that holds headers and pages moves the kind the keys stand on, the row the person
sees the focus on (decided; the order of marking would be a rule nobody sees). A header's mark and its fold follow
its section when a move, an Undo or a Redo gives the section another number, as a page's mark follows its page. A
section header's menu offers Move up, Move down and Edit section…. Every move opens the `Reorder` card first
([16-cards](16-cards.md)).
A section's divider that is not printed yet (its section holds no page that prints) has the badge `not printed`,
and its page shows the note "Prints once section 2 holds a page that prints." **Not built:** type-ahead, the
thumbnail mode and the facet filter. The row cursor stays where the user put it after a jump
made elsewhere (§4.2), and the visible rows are rebuilt from the page rows on every call instead of being cached per
revision and navigator state.

**Twelve navigators on one framework.**
Pages, Devices, Connections, Terminal strips, Cables, PLC, Potentials, Interruption points, Project
structure, Parts, Report blocks and Unplaced devices are shown from View ▸ Navigators and the left rail; the first eleven read their rows from
`Session::navigator_texts`, nine through `ew_reports::project_rows`, so each equals its stored report block. Every heading, label and cell leaves the session as a text, which the window renders once in its language (a column of a list kind under the list's heading, a list's own words in the list's words); a table sorts and filters by the words it shows, the command line and the round-trip export by its English. **Pages** keeps its actions, keys and lines; a click marks and a double click or Enter opens. **Devices:** function `=` › location `+` › devices › child devices by position, then
tag › functions, labelled by their FnDef key (a function has no text of its own) with `main` or `aux` ›
representations `<folio>-<cell>`; -201U3 sits at level 4, under -201U1. **Connections:** the wire list's rows, under
potentials, with the bridges under a group "Bridges"; a connection's drawable is the cell of its first end that is a
CP drawn on the page; an unnumbered wire reads `<from> <cp> → <to> <cp>`; every wire and core connection appears at
least once, shared only by junction arms. **Project structure:** the one tree of the structure ([03](03-project-pages.md) §5).
Its roots stand in the one order of the structure (`==`, `=`, `++`, `+`, `&`, `#`, `%`): **Functions (`=`)** and
**Locations (`+`)** always, the others when they hold something or **More aspects** is on; its nodes in that order
(`structure_order`: depth first, siblings by `order`, then code), which is the panel's sort (Order) by default, and every
picker of nodes in the window lists them so (`Session::structure_nodes`). A node row shows its description and its
device/page/layout counts, nested panel `LayoutSpace` rows, attached `Section` rows (with inheriting pages marked
`inherited`) and the pages that stand in it by their own slot (`override` where their section gives another). An aspect
with nodes has an **Unassigned** bucket: the sections that give no node, each with its pages that stand in none under it,
then the pages of no section (or with a `none` of their own); an aspect without nodes has none. Its toolbar provides
`+ Function (=)`, `+ Location (+)`, and `More aspects`; the `Pages` navigator's segmented mode toggle is **Sections |
Flat**. Dragging pages or sections onto structure nodes (or **Unassigned**), dragging a structure node onto another (it
becomes its child) or an aspect root, or dragging a panel layout onto a `Location (+)` node attaches or moves them
directly. A node's row menu has New child node…, **Move up** and **Move down** where a sibling stands before or after it
(`structure.move_node {node, parent, order}`, its parent sent), **New section here…** on a function or location (the
section form with the node filled in), Rename, Move to root, `Move layout to another location…` on a location with a
layout, `Merge into…` and `Delete…`; a layout row has `Move layout to another location…`, as a layout page's row in
Pages and its background do ([12](12-placement-pages.md) §2.2). `Merge into…` asks for the node to merge into, then
shows its card before anything changes: what moves and "+CAB1 is deleted."; two locations that each have a layout are
refused with "Both locations have a layout. Move one with Move layout to another location… first."; Properties has
`Override`/`Reset`. **PLC:** a channel's label is its address, else its number; it opens at its pin on its
card, ringed ([16](16-ux-ui.md) §3.5). **Report blocks:** an embedded block shows its host page as First page, a page count of 0
and no open target; a block's section is that of its first page. A block without rows shows its place's folio, a page
count of 0 (the printed pages) and the badge `no rows yet`, and opens its place.

**Unplaced devices (`NavKind::Unplaced`) — unified tree and table mode.** Lists every mountable unplaced part use of
each cabinet location (`NavRole::Device`, including secondary cut-out part uses such as a door-coupling handle) and
every waiting cable gland under a **Glands** group (`NavRole::Cable`, showing the cable tag, proposed or chosen gland
part and thread, or its blocking diagnostic when none can be proposed). Its header toolbar carries **Door or other surface…**
(`layout.surface_page`) and **Place cable glands** (`layout.glands_place`) beside the tree/table toggle and filter bar,
each disabled with its specific reason when inapplicable ([12](12-placement-pages.md) §3.8, §3.9). A secondary part
use's row lists the device and then the part it places, with the record kinds `device` and `part`, so selecting the
row selects the device alone (a row selects the records of its first kind) and Enter and a drag place that part. Tree mode
(`navigator.rs`) and table mode (`nav_table.rs`) expose identical interaction behaviour:
- **Drag and drop:** dragging a `Device` row emits a `DeviceDrag` payload (`<device>` or `<device>/<part>` for a
  secondary part use) accepted by a panel layout canvas (`tool.place_layout`); dragging a `Cable` gland row emits a
  `GlandDrag` payload carrying that cable (or every marked gland row when dragged from a multi-selection) accepted by a
  panel layout canvas (`tool.place_glands` / `layout.glands_place`). Table cells use `Sense::click_and_drag()` for both
  roles and attach the same payloads as tree rows.
- **`Enter` and double-click:** on a `Device` row, arms `tool.place_layout` for `(device, part)` on the focused panel
  page (or explains why it cannot run). On a `Cable` row, arms `tool.place_glands` for that cable (or all marked gland
  rows) on the focused panel page, reporting the per-reason diagnostic when blocked (wrong surface kind, missing outer
  diameter, or no stock gland sealing that diameter). In table mode, double-clicking a read-only cell of an Unplaced
  devices row dispatches `navigator.open` (arming placement) rather than ignoring the gesture.
- **Clean Properties selection:** selecting a `Device` row—including a secondary part-use row whose internal payload
  carries both the device ID and the part-copy ID—selects only the `Device` record (`node.records[0]`) in
  `tools.selection` so Properties shows a single clean device sheet rather than a mixed selection with an internal part
  copy, while drag and `Enter` keep the part-use qualifier. Selecting a `Cable` row selects the cable device so
  Properties shows its Gland and Gland hole rows directly.

**The Terminal strips table** (the strip editor, 2026-12-15) lists a strip's rows in mounting order: its two End
bracket rows at its ends (the rail's, [12](12-placement-pages.md) §3.4), its terminals, the accessories its terminals'
parts bring and those of its own (Pos `3.1` after terminal 3). A strip that holds a terminal of more than one level
shows a Level column after Terminal (1, 2, 3, as the terminal diagram's); Pos and Part stand on a block's first row
only; a strip of one-level terminals shows none ([08](08-terminals.md) §6.3).
- *The bar* carries **+ Terminal** before the filter in table mode: `strip.insert` before the cursor row, as Insert.
- *Row menus.* A strip row: **Place terminals on a page…** (the Place tool), **Add terminal at the end**
  (`strip.insert {end}`), Choose part…, Edit strip. A terminal row: **Insert terminal before** and **Add terminal at
  the end** first. An accessory of the strip's own: **Replace part…**, **Move up** and **Move down** (past one
  terminal), **Take off**, **Add accessory after…**. A row the terminals' parts bring or the rail gives (an End
  bracket row): **Replace part…**, **Leave off** (**Take again** once left off), **Add accessory after…**. Each is
  one undo step, named for the entry ("Add accessory", not "Set property").
- *What follows on the layout* (2026-12-15). A strip edit that makes the strip longer or shorter (Replace part… on an
  accessory or End bracket row, Add accessory, Take off, Leave off, Take again, + Terminal and the insert entries)
  says what that pushes along its rail, each overlap and thing past its rail's end it leaves, and the ways that no
  longer hold, by the one reading Replace's What follows and Save's question use (`Session::layout_plan`): in Replace
  part…'s What follows before it is chosen, in the toast of the others ("Added end plate EW-GEN-EP-1 after terminal 3
  of -X1021. -102Q1, -103F1 move up to 2.2 mm along their rail, to make room.").
- *Add accessory…* (`strip.add_accessory`) is a form of **What** (End plate, the default, Partition plate, Cover,
  Marker carrier; never an end bracket, which is refused in words), **Part** (the accessory parts that say that kind,
  `Part.accessory_kind`, the person's own before the starter's; then under a line "Kind not given" the accessory parts
  that say none, so a part made before the member is still reached, each under its own number and description; never
  one that says another kind. The default is the first that says the kind; with none there is no default. The form
  then never denies a part Parts holds: with accessory parts that say no kind it says "No part in Parts says it is a
  cover. Choose one under Kind not given, or set its Accessory kind in Parts." (`strip.add_accessory` without `part`:
  "… Name a part, or set a part's Accessory kind in Parts."); with none at all "No cover is in Parts yet. Make one
  in Parts (kind Accessory, accessory kind Cover), or choose a part.", the command's words too. A part named
  outright, by the command, an accessory row's Part cell or Replace part… by number, that says another kind is
  refused: "RV-CV-2 is a cover, not an end plate."; one that says none is taken. Choosing an unsaid part writes no
  kind into it) and **Where** (at the start, after a terminal, at the
  end; it starts after the selected row, on a derived or accessory row that row's terminal place). The toast names
  the place: "Added end plate EW-GEN-EP-1 after terminal 3 of -X1011."
- *Properties.* A strip's Accessories row reads what it carries by kind ("2 end brackets · 1 end plate"); its link
  opens the table filtered to the strip, the cursor on its first accessory row. A row of Parts for an accessory the
  strips carry offers **Show where it is used** (the table filtered to its rows) and **Replace in this project…**,
  one step over every strip that carries it, after a card that lists them.

**Not built:** the library status of parts, finding badges and `has:finding`,
thumbnails, persisted navigator state, Delete and F2 in trees.

Symbol, part and macro **browsers** are library views, specified in [07](07-symbols-parts-macros.md) §5; they
dock like navigators.

### 5.3 Filter syntax

The filter bar matches free text against row tokens (case-folded, NFC, prefix match) and accepts facets with
autocompletion: `page:103`, `potential:24VDC-1`, `state:spare`, `kind:terminal`, `part:2904602`, `has:finding`,
`unplaced`, `frozen`. Matches keep their ancestors, which expand automatically, and in Devices what stands
under them. A filter answers within 100 ms
per keystroke at XL (NFR-PERF-15; §15.2). Filters are saved per navigator instance in the per-user view state
`.ew/u-<hash>/view.json` (§2.5).

A row matches when every query token is a prefix
of one of its tokens, in any order (so `-12k4` also matches -49K12), or when the whole case-folded query is a substring
of its label; a typed number with points, a wire's number such as `1.1`, must stand in one cell as typed, not right
after a letter or a digit; the facets are the closed list `page:`, `potential:`, `state:`, `kind:`, `part:` and the
flags `unplaced` and `frozen` (`has:finding` is not built); a facet's value that holds spaces stands in double quotes
(`part:"PT 2.5-TWIN"`), as Show where it is used writes it; always on the UI thread. Filters are not saved.

### 5.4 Selection synchronisation

Selection is synchronised both ways (FR-UI-007; algorithm in §15.3):
- **Canvas → navigators.** Visible navigators reveal and mark the corresponding rows; they do not take focus.
- **Navigator → canvas.** Representations on the active page are selected there. If none is on the active page,
  the page is **not** switched. For -201U1 selected while folio 102 is shown, the canvas shows a chip line "Not on
  this page: 201-E1, 3-B2, 106-G3, 902", and Enter opens the page of the main representation (lowest page order,
  row, column, ID; [03](03-domain-model.md) §8.2). A device drawn by no symbol of its own is drawn where its members
  are: a cable by its cores, a strip by its terminals, so a Messages row of a cable opens the page of its cores.

Marking rows selects the drawables on the shown
page, else the records, and never switches the page; the chip line above the canvas area lists at most 12 places (main
first) as buttons that read what they do, `Go to page <folio>, <cell>`, with Put it here beside them on a bus-topology
page that does not draw the device yet, and a selection or page change clears it. Every open navigator follows a
foreign selection once (the deepest nodes per record, each row that lists it where it stands in several, as a wire
under its potential and again under a pin; ancestors expanded, the cursor on the first), guarded by a
selection generation; a page switch puts the Pages cursor on the current page.

---

## 6. Property grid with provenance

### 6.1 Layout

The **Properties** pane (View ▸ Properties; Edit ▸ Properties of selection moves the focus to it) shows the
selection, or the page on show when nothing is selected or when the selection was made on another page and the page
on show does not count it (the selection survives page switches, §4.6; the pane shows it again on returning to its
page, and on every page whose HUD and status bar count it, as the page a symbol or a PLC card was moved to: one
resolver, `Whole::canvas_selected`, so the count and the pane never disagree), or the project when no
page is on show. Project properties (`props.project`; on a page's sheet also in its "⋯") shows the project.

**One face per kind picked.** What the pane shows is laid out by a **face** of the kind of thing picked, declared in
one place, `crates/ew-viewmodel/src/properties/plan.rs`: the header's icon, its fact line and its actions, the
face's topics and its ordered lines. A line names rows (a row key `<kind>/<path>` with the members under it, or that
row alone, a category, the fields of one's own) and the tier they stand in; the first line that names a row wins:

- **Key**: always on show at the head, with no heading, in the plan's order: what is looked for and edited most (a
  device's tag, function text, part and location; a wire's number, potential, cross-section and colour; a page's
  number, section, title and description; the project's title-block fields).
- **Topic**: one line, open or closed by the face's default; a closed one shows the values of its rows the plan marks
  for its summary ("Technical data 16 A · C"; On page a symbol's own cell, a device's main location where no symbol
  is picked; Connection points the pins as printed), "not set" where all of them are empty, else its number of rows.
- **More**: the last topic, closed: what a rare case needs. A row no line names stands here, so a new member or a
  part's new technical key shows with no edit to the program, and one plan line promotes it.
- **Advanced**: the internal members (ID, source reference, counters, a page's own form, a grid's fraction, a
  connection's route), in every face, only while Show advanced is on, under their caption at the foot.

The face is chosen by the kinds of the sheet's sections where one face holds them all (a cable's mark shows its
cable's rows, so it takes the device face, alone or beside a bus symbol), else by the kinds picked (a wire's sheet
holds its potential's definition too): a symbol, a device in a navigator and every nature of one (terminal, strip,
cable or its mark, PLC, valve, interruption point, bus symbol) take the device face, whose device, function and
representation rows form one list; a wire, a bus line and a tube the connection face; a page; a generated page and a
report block (named as the Report blocks list names it, its Title row the title with its placeholders; a block with no
rows yet, or its place, says "not printed" and what gives it rows in its fact line); a section; the project; a rail or a duct; a placement, a surface, an enclosure, a layout space, a hole
or a gland; a potential definition; the Edit frame tool's sheet; a page item that stands for itself (a free text its
Text first, a graphic its shape, an image's or a view's own rows; where it stands on its page under On page); a PLC
channel (address, symbol, comment, data type and the pin it is bound to; Signal). Several records of one face take that
face, and an edit of a Key row sets them all in one step. Any other kind, and several kinds together, take the
**generic face**: per section, Identity and Texts rows are Key, every other category an open topic under its title,
Extra More; only there do sections keep their dividers. A bus symbol's port sections are each an open topic "Network
port X1". Absent rows drop out (a page item's other variants and a graphic's other shapes are no rows), so one face
serves every nature of its kind.

A set edited in a place of its own is one row with a link there: the workshop stock ("34 parts · Open in Parts",
`parts.stock`), the text styles (Text styles…, whose dialog holds the typeface). The project's sections are not listed
in the header (the Pages panel edits them); New section… is in its "⋯".

A cabinet's device shows first among the rows by its nature a read-only **Cabinet** / **Kast** row, the size it was set
with ("600 × 800 × 250 mm", W × H × D, an unknown length left out; "Not known" / "Niet bekend" without one,
[12-placement-pages](12-placement-pages.md) §2.8): it is not typed, since a cabinet is a bought box whose size is its
part's. Where its part gives other sizes now, a line under it says so, and the row's link **Change its cabinet…**
opens the part choice of the cabinet's device; it stands under the size where beside it the size would be cut.

What a person toggled is remembered per `<face>/<topic>` in the window's settings (`[properties] toggled`: the topics
whose state differs from their face's default); 0.4.0's `collapsed` list is read and dropped, so every topic starts at
its default once. `props.category` takes a topic's id (`structure`, `more`) and, where the id alone does not name it,
the section (`kind`). A record's own bookkeeping, the members whose name starts with `$` (its kind `$k`, its schema
version `$v`), is no row. Labels are in the UI language (`ew_viewmodel::strings::field_label`: the field's own
`field-<kind>-<path>` text, else its member's `field-word-<member>` text, else the words of the choice or the column
of that name, one word under one key, else the member humanised). Rows are named AccessKit groups (label, then value,
chip, read-only reason and error as the description), and a long value is ellipsised in the middle with the whole
text in its tooltip.

A click on a topic's line opens or closes it, whichever row has the cursor; a focused line does so on Enter and Space,
Left and Right on a row of the topic. The tooltip of a row's label explains the row (what it is, what changing it
does, where a derived value comes from): one text per field, `field-help-<kind>-<path>`, else the member's
`field-help-word-<member>`, in both languages, and a test walks every row the sample's records show. A wire and an
interruption point reach the definitions of their potential, so their sheet has a topic "Potential L1" (name, type,
voltage, supply, circuit class, wire properties), edited in place with undo; an interruption point's function shows
its Potential row as a wire does.

A library item that a navigator row selects is no record of a sheet kind, and still never reads "Object no longer
exists" while it is there: a macro of the Macros navigator shows its own sheet (its name as the title; its name,
description, kind, library, version, devices, variables and value sets), and a copy of the Libraries navigator that
nothing in the project uses shows its name, kind, library, version and state, as the navigator's detail does
(`Session::library_sheet`); every row of it is read-only, since no command sets a library item's members. Library
items picked together, alone or with records (a copy that devices use selects them as well), read as records picked
together: the sections every one has with the rows they share, a row they differ in by how many values it varies over,
and the count in the header; none of them counts as gone.

Non-settable page-item/structure-box rows give specific reasons: changing a variant or marker group requires delete/place; geometry uses the canvas routes. The PageItem/StructureBox lookup kinds exist, so a selected text, graphic, box or marker shows populated narrowed Properties.

### 6.2 Rows and provenance

A row shows its provenance chip (one word: "part", "page", "computed" …; a derived value is "computed" in the window, as the refusal "computed from the drawing" says it) only when the value is not authored, and has no edit button (the value is the editor); internal fields move to Advanced ([16a](16a-design-language.md) §6.8). A key typed on a row that cannot be edited (a computed value, a library item's, a project open read-only) is refused once, in words under the row, not as a toast per key; the line goes when the cursor leaves the row (`begin_edit`).

A row shows its label, value, unit, a provenance chip and its actions:

```text
Cross-section  0.75 mm²   computed · potential 24VDC-1 · size profile '0.75/1.5' · class control  [Override] [Why?]
Colour         DBU        computed · potential 24VDC-1 · colour profile 'DBU/WH 24 V'
Cross-section  1.5 mm²    <> override (CDP) · computed would be 0.75 mm²                          [Reset to computed]
Tag            S51        lock frozen (sign hidden) · rule gives -101S1                            [Unfreeze…]
Address        Q0.1       derived · module -201U3 start Q0 (auto, slot 1) + channel 1 (533361: channel n → bit n)
Length         810 mm     pin committed rev 212 · stale: re-route pending                          [Re-route…]
Part           2904602    book library 'ew-parts' v3 · update available                            [Update…]
```

| Provenance | Value style | Chip text | Actions | Domain kind |
|---|---|---|---|---|
| Authored | normal | none | edit, clear | A |
| Inherited | italic, secondary text | "from colour profile 'DBU/WH 24 V'", "from company scheme" | override, go to source | A (scheme) |
| Derived | italic, secondary text, `f` icon | `computed · <rule or source>` | override or freeze where allowed, Why? | D |
| Overridden | normal, override marker | "override · computed would be …" | reset to computed; "move override to profile" when equal | A over D |
| Frozen | normal, lock icon | "frozen · rule gives …" | unfreeze (previewed) | F |
| Committed | normal, pin icon | "routed rev 212"; "stale" with hatched background when the input hash changed | re-route (previewed) | C |
| Library | normal, book icon | "library … vN · update available" | update from library (previewed) | L |
| Async | normal, clock icon | "as of rev n" | re-run | Class II |
| Generated | read-only | "generated by block 'Wire list'" | go to block, go to source row (FR-REP-042) | D |
| Varies | `‹varies›` | "3 values" (listed on hover) | set all | — |

The chip names the profile that supplied the value: the cross-section from the size profile, the colour from the colour
profile.

The chips are a glyph and words, never colour alone. Each phrase of a chip, and the line under a row that says how its
value is made, is a text by key with its arguments (architecture §18): the window says it in its language, the command
line and the describe text in English, and the chip's one word is read from the keys, never from the words. The `Committed` and `Async` rows and the "Why?" action are not built (§2.2); a row's actions are the ones its route allows (edit, clear, override, reset, freeze, unfreeze, set all), and a read-only row has none.

A derived wire property's chip names the level of the chain it comes from in one word: "profile" (a colour or size profile), "potential" (a potential definition), "cable" (a core), "default" (the project's or the built-in default, which says that the project has no profile that sets it). A row whose source is a row of another record or of the project offers **Go to source** in its menu: the potential definition's row in the same sheet, the cable core's or the overriding connection's sheet, or the project's colour profile, size profile, wire default or description, with the cursor on that row. Enter, F2 or a click on the Potential row of a wire or an interruption point types the potential's name on its own row in the same sheet, defined or not ([08](08-supply-potentials.md) §14.4). A device's connection point row names its point and offers **Mark not used** or **Mark used** (`cp.unused`, the point's `cp_overrides[].unused`, one undo step; its EW-POT-009 finding drops to info); the page's right-click menu over a connection point offers the same, naming the point ("Mark -102F2:13 not used"). The page draws no mark for an unused point (doc 06 defines none).

Every state is distinguished by icon and text, not by colour (FR-UI-025).

### 6.3 Editing semantics

- **Commit and cancel.** Enter or focus loss commits one `fields.set`; keystrokes in one field coalesce into one
  undo step (FR-UI-009). Escape reverts the field. This is the rule of every field that sends its text when it is left,
  in a list, a table, a card, the rack and the tool options too: Enter, Tab or a click elsewhere takes what was typed,
  Escape cancels. Only the form fields of a screen that takes the whole window (the first run, the company-standard
  wizard, Parts) keep what was typed at Escape, as their next Escape leaves the screen
  ([16](16-onboarding-access.md) §10.2). What a field sends as it is left runs before everything else of that frame
  (`Event::Typing`) and carries the field's text, so the button whose click left it acts on what was typed.
- **A typed text is never lost without a word.** The shell holds the text of such a field while it is typed and gives
  it before whatever comes next, whether or not the field is drawn, and every way out of a project asks one function
  about what is not saved: the rules, the types and the proof are [16-interaction](16-interaction.md) §4.9. A text that
  is refused shows its reason until it is mended or cancelled; it does not stop Save, and it stops a way out once. So
  does what a dialog, a form, the Text tool's popup or a tool's measure holds before its own Apply or Enter.
- **Validation.** A refused commit (prevent rule, structural invariant) leaves the model unchanged, keeps the typed
  text in an error state and shows the reason and rule ID under the field.
- **Multi-selection.** The grid shows the fields common to the selection, `‹varies›` where values differ; an edit
  sets all of them in one command (FR-DEV-031).
- **A typed function or location** reads alike in a row, a table's cell, a form and a card
  (`ew_api::Session::typed_node`, the one reader): the whole designation as every list prints it (`+MA+JB1`) or with a
  point between the codes (`+MA.JB1`), else the node's own code where one node alone has it (`+JB1`), the sign at the
  start and the case left to the person. A text that names no node, or more than one, is refused with how one is
  written, never with an alias or an ID.
- **Override or freeze.** Derived properties (csa, colour, function text from a path) are overridden; derived
  identifiers (tag, wire number, address) are frozen. Both are explicit commands with a visible marker; typing into
  a derived tag offers "Freeze as 'S51'" or "Change numbering rule…" and never edits silently.
- **Lists and refused actions.** Insert adds an item to a list, Delete removes the one with the cursor and Alt+Up or
  Alt+Down move it wherever the list's route lets a person write it; on a list another place sets they name that place,
  and on a row that is no list they say so. A new item that needs a choice opens that choice: Insert on a device's
  Parts opens the part chooser its Add part… opens (Choose part… on a device without a part that takes no further
  one; on a terminal, a strip or a cable with a part it says that it takes no further part); a list whose new item the
  window cannot choose says so, and no default that does not read is written. An action a row
  does not offer is not in its menu (Go to source only on a value with a source, Next free address only while an
  address is free); one asked for all the same (a script, a key) says why the row does not take it in its own words
  (a heading's members are set under it, a value that is not derived has nothing to override, a value without an
  override has nothing to take back), never only that the action does not apply.
- **Read-only reasons** are stated in place: "generated", "defined at -102F2:Out1 (potential definition) · Go to",
  `project locked by <user>@<host>`, "released in V1.0; edits go to the open revision".

**Commit:** Enter, Tab or leaving the field commits; typing commits nothing, Escape reverts, and Enter without a change writes nothing, so a display form that does not parse (a part's "number (manufacturer)") is never written back. One edit is one command and one undo step (no coalescing is needed). **Routes:** a row is edited through `fields.set` on its settable path or through one `project.settings.set` member; every other row is read-only and says why: the record's identity; another command ("set on the canvas", the wizard, a named command); a `HumanOnly` command (`settings.checks`: the wizard's check-scheme step); "no command yet"; or the narrowing table (revision `author` and `checker`, which decide the four-eyes sign-off, [15](15-checks-revisions-collaboration.md) §5.4). A read-only project offers no action on any row. **Override and freeze** as above; Enter on a derived row is Override; Enter or F2 on a heading with no editor of its own goes to its first member row, and on a read-only row says its reason, the place that sets it. **Multi-language text:** the field opens on the language the window shows the text in, as the pages print it ([09-output](09-output.md) §4.7, `ew_derive::printed_tag`): the source language, else one of its language (`nl-NL` for `nl`), else English, else the text's first; so a project that names no language opens on the English its pages and lists show, in a Dutch window too; committing writes that language inside the stored object and keeps the others, and an emptied text removes only that language; Shift+Enter opens the per-language editor. Every field of one language that writes a multi-language text does so by this one rule (`table_edit::compose_leaf`, `Session::typed_value`): Properties' rows, the tables' cells and a table file read back, F2 in Pages and Report blocks, the PLC grid's function text and Title block fields…. **Typed editors:** enums, colours, part references and structure slots list their options (`Session::field_choices`) in a list box under the field, filtered by what is typed (Up and Down move the highlight while the field keeps the focus; Enter or a click chooses, and the field's focus loss commits nothing while the pointer is on the list); a boolean is a named checkbox; a number that reads two ways offers its two readings (the `Dec3` row below). A scale reads and is typed as `1:5`, a cable's length as `12.5 m` (or as the lists print it in a shipped language: `12,5 m`, `uit artikel`, `lengte ontbreekt`), a length anywhere in millimetres or with its unit (`35 cm`, `2 m`), with a point
or a comma, by the one reader `ew_api::output::read_mm` (one that reads two ways is refused in words, as below), and it reads, set or unset, as millimetres with at most two
decimals, rounded, trailing zeros dropped, with its unit and the project's separator (`250 mm`, `7,5 mm`, `27.52 mm`
for a cell a split made), by the one writer `ew_api::output::mm_sheet` that every sheet's length goes through (a
field's row, a layout row, the frame editor's rows, a text style's height); the stored value stays exact, and an
editor opened on the shown text and left as it was writes nothing; the page grid's step and its multiplier show
their value exactly (`mm_words`: `7.9375 mm`, an imported `2.645833 mm`), since a person reads them to type them again
elsewhere, where a rounded value would be another grid; and a point (a text's place, a view's datum) and a rectangle (a legend's area) as their places and sizes in millimetres by the same writer, `111.13, 148.17 mm`, `20, 15 mm · 60 × 40 mm`. A value that is one of a set of words (a tag scheme, the source of a cable's length) is edited as an enumeration is: its editor opens on the word the row shows, offers the words as choices, reads a word back in either shipped language and refuses any other word in words, never storing it; a composite value (a tagged value with members) reads as its parts joined by ` · `, the form's word first and every other part in sentence case (`Bevel · orientation rotated 90° clockwise`) where the value has no member rows (a list's line, a table cell, a header) and its form alone (`Bus line`) where its members stand as rows under it; the choices of such a row offer every form a person can make (a form with a plain member or a typed reader puts its word and a space in the editor, which stays open for the member), and a form that no grid makes is refused with the place that makes it (`Connect cores… (Draw ▸ Connect)`); Edit is offered by one decision (`ew_api::output::edit_offered`, which builds the row's actions that the menu, the editor and the refusal all read): a person can edit the row and an editor of words, a typed reader or a dialog of its own exists for its type; a row that can only be cleared, a group, a list of records, a map, a value of any type no words read has no Edit, and no editor opens on JSON text anywhere (an unknown `Extra` member shows its value and is not edited in the grid); a member row's label stands at its indent and, where the column cannot hold it, is cut with the whole label in its tooltip, as every property label ([16a-components](16a-components.md), "A cut text and its tooltip"); a form that holds members has them as rows of their own (setting one writes the whole value with that part changed; a member that is a group of parts is a heading over them, never an editor of its own, whether it is set or absent: an absent group shows each of its members as an empty row typed by its own type, and setting the first makes the group, where one member can make the group (a party's address, a wire's flags, a device's structure, a supply's origin); an absent group that no one member makes (a bus line's plug, a module's safety data) stands as its heading alone, read-only, its reason naming the place that makes it, and one that says another kind of thing (an aspect a device lacks) has no row; clearing the last member of a group that a member makes takes the group away, as it was before, and a flag that is set (a wire's Shielded) is cleared back to not set, never stored as no), and a form with one member of a plain type is typed as its word and the member (`Named page-based`); an end of a connection is typed as the pages print it, its device's tag and the point's designation (`-104A1:A`, a terminal's with its clamp, `-X1011:L1/a`), resolved by the command log's tag resolver and refused in words where the tag names nothing or the device has no such point, and cleared by an empty text; a map's cells are rows of their own; a value of one of two types is typed as the first reading that takes it. A settable field is read-only in the grid only where another place sets it, and its reason names that place in the window's words; where the window has none yet (a report block's sort, a revision's page notes), the reason names the script command by its title (Set property). **Refusals** show the command's message under the field with the typed text kept; a refusal at a target names it by its label, and pages by folio.

**Structured editors in Project properties.** Project conventions written by the company-standard wizard (§9.2) stay editable in `Project properties` through structured pickers and dialogs—never raw JSON boxes:

- **Company name** (`party.panel_builder.name`, labelled "Company name" / "Bedrijfsnaam") stands at the top of Project properties ▸ Main beside the other people rows (`project.company.set {name}`, the company's one command, as the notice's row) and in Title block fields… ([09](09-frames.md) §2.10).
- **Notice** (`project/company.notice`, backed by `Project.extra["ew.company"]["notice"]`) stands as a plain text row in Project properties ▸ Main and as an editable field in Title block fields…; committing runs `project.company.set {notice}` (empty clears the notice).
- **Size profile** (`project/settings.size_profile`): displays a human-readable summary of the active profile name and control/mains cross-sections (for example, `"0.75/1.5 · control 0.75 mm², mains 1.5 mm²"`, or `"Profile default"`). Activating the row (click, Enter or F2) opens a structured form dialog with preset choice (`Company 0.75/1.5` or `Profile default`) and numeric `Control (mm²)` and `Mains (mm²)` fields read by the wizard's cross-section rule, which is Properties' reader held to mm² (`0,75`, `.75`, `0,75mm²`; above 0, up to three decimals; refused where it reads two ways). Applying formats values into canonical `Dec3` dot-decimal strings (for example `"0.75"`, `"1.5"`; never locale commas in JSON), updates `key`, `name` and matching `control`/`mains` rows on the existing `size_profile` JSON object (or sets `null` for Profile default), and commits via `project.settings.set {member: "size_profile", value}` through the bulk preview card.
- **Colour profile** (`project/settings.colour_profile`): displays the active profile's name and basis (for example, `"DBU/WH 24 V"`, `"EN 60204-1 machine"`, `"IEC 60445 installation"`, or `"Profile default"`). Activating the row opens a structured picker dialog listing the sample convention (`DBU/WH 24 V`), each shipped profile (`SHIPPED_COLOUR_PROFILES`) and `Profile default`, with each option's basis and colour summary; choosing a profile commits its JSON via `project.settings.set {member: "colour_profile", value}` (or `null` for Profile default) through the bulk preview card. A project holding a custom profile shows its name with a note that choosing a preset replaces the table.
- **Numbering** (`project/settings.numbering`): displays the active device and strip format summary (for example, `"{page}{letter}{counter} · strips {letter}{page}{counter}"`). Activating the row opens a structured form dialog with `Device format` and `Strip format` fields plus live example tags (`-102K3`, `-X1021`), validated by the wizard's format rule (balanced `{token}`s containing `{page}`, `{letter}` and `{counter}`, at most 60 characters). Applying preserves other stored members of the `numbering` JSON object (`default`, `child_separator`, additional rules) and commits via `project.settings.set {member: "numbering", value}` through the bulk preview card.

**Typed editors.**

| Type | Editor | Rules |
|---|---|---|
| `Dec3` with unit | text with unit suffix | accepts "0.75", "0,75", "0.75 mm2", "0,75mm²". The decimal mark of whoever typed it, the project's for a value of the project and the window's for a number no project owns (a symbol, a part, the new project wizard), is always a decimal mark; the other one is too, except before exactly three digits, where the number reads two ways ("1,500" where the mark is a point). Properties and the tables then offer the two readings, and a field that cannot ask (a length, a form, a wizard, a part's sheet) refuses it in words that name both. "0.205" and "0,205" read one way: a thousands group never follows a lone 0. A cell read from a table file is not typed, and either mark before three digits asks there, in every column a number is read from; the two readings are written with the project's mark (a library import on the command line, which has no project, writes them as its report's language does), and such a cell is never the stored value by its number |
| `ColourCode` | combo of IEC 60757 codes plus profile company codes | each entry shows code, name and a swatch (GNYE striped); typing "BR" offers "BN brown" (D-17). A typed colour is a code, a name from the colour profile or a colour's word, two of them joined by `+`, `/`, `-` or a space, or two codes written together (`GNYE`), one reader for every field that takes one (`ew_api::window::wire_colour`) |
| `Ident` (tags, designations, part numbers) | text | NFC on input; confusables named with the code point, "Cyrillic А (U+0410)" (FR-I18N-011) |
| `MlText` | single-line field in the current edit language; "…" or Shift+Enter opens a multi-language editor with one row per project language, source language first, and a multi-line area per row | neutral and language strings exclude each other, with the FR-I18N-001 prompt; the dedicated editor compensates for egui's weak multi-line editing (ADR-0014) |
| `StructureAssignment` | node picker per aspect | no free text: typing "+JE2416" resolves through the alias to +J-E-2416 and says so (D-03) |
| `AddrSpec` | Auto, Manual, Excluded, Tbd | Tbd shows "open item, blocks release" (D-15) |
| References | searchable picker | shows derived tags, stores IDs |

### 6.4 "Why this value?"

At MVP the chip shows the one-line `via` chain. At 1.0 the **Why?** action (FR-UI-011) opens a panel with the
full trail, the GUI face of `ew query --explain` (FR-EXT-005):
- for W29's cross-section, the seven levels of [03](03-domain-model.md) §9.5, the empty ones greyed and the
  winning one (profile rule "24 VDC × control") marked;
- for "102-A1" at L-1 on folio 101, the partner interruption point L-1 on folio 102, its anchor cell A1 from the
  symbol's anchor policy and the `XrefFormat` `{page}-{row}{column}` ([03](03-domain-model.md) §10).

Each line links to its source object or setting.

---

## 7. Tables, bulk edits and previews

### 7.1 Table mode

Tables are egui_table 0.10.0 views with fixed row height (for virtualisation), a frozen key column (tag, wire ID
or designation), a column chooser, natural sort and the filter bar of §5.3. A table opens with every column, unless
its kind names the columns it opens with (`opening_columns`): Pages its title and Changed in, Connections the ends,
the colour, the cross-section, the length and the treatment of each end ([13](13-manufacturing-outputs.md) §3.1). Derived columns are italic and
show their provenance on hover. Cells use the editors of §6.3. The strip editor, edit-cable table, PLC grid, wire list
and tube table are table models with domain commands for insert, delete and move (08, 10, 11).

### 7.2 Edit → command mapping

| Gesture | Command | Undo steps | Preview |
|---|---|---|---|
| Edit one cell | `fields.set` on one entity | 1; keystrokes coalesce until focus leaves | rule §7.5 |
| Edit with several rows selected, Ctrl+Enter applies to all | `fields.set` on n entities | 1 | rule §7.5 |
| Fill down (Ctrl+D) | `fields.set` with one value | 1 | rule §7.5 |
| Pattern fill (Ctrl+Shift+D) | `fields.set` with per-row values | 1 | rule §7.5 |
| Paste from Excel (Ctrl+V) | `fields.set`, plus inserts where the table allows them | 1 | rule §7.5 |
| Clear cells (Delete) | `fields.set` to empty, which removes overrides | 1 | no |
| Insert, delete, move rows | the table's domain commands (strip editor: `terminal.insert`, `edit.delete` of the terminal devices, `terminal.move`, the Terminal cell for re-designation, and `fields.set` of `strip.accessories` for accessory rows) | 1 each | ghost of prevent-rule violations (08 §9); every row gesture commits directly with a toast and an undo step (Delete of whole rows, §4.4 of doc 16) |
| Sort, filter, resize, reorder columns | none | 0 | — |
| Excel round-trip import | one `fields.set_many` ([14](14-interop.md) §8.2) | 1 | always |

### 7.3 Pattern fill

A small deterministic template language, not rhai: `{n}` row index from 1, `{n:02}` zero-padded, `{n+100}`
offset, `{n*2}` step, `{col:<column>}` another column of the row, `{prev}` the previous row's value. The dialog
previews the first five values. Examples: `Spare_{n:02}` as the symbols of the 20 spare channels in the PLC grid
(Spare_01 … Spare_20; FR-PLC-021); `{col:function_text}` to copy each valve's process tag into its comment; the
constant "Reserve" as the function text of the 12 spare terminals of -X1031.

### 7.4 Paste from Excel

Clipboard text is parsed as Excel TSV with quoting, header detection, locale-aware numbers and enum matching by
code or name (§15.4). Invalid or ambiguous cells open the preview grid with those cells marked; otherwise the paste
is one command (FR-UI-036).

### 7.5 When a table edit opens a preview

An edit commits directly, with a toast "Set function text on 12 terminals · Undo", unless one of these holds; then
the bulk preview opens (FR-UI-044):
1. it touches more than 500 entities (`Cost::Bulk`, as for large pastes in 06 §8);
2. it changes an identifier that leaves the building (tag, terminal designation, wire number, PLC address, folio)
   on more than one entity;
3. a cell failed validation or was ambiguous;
4. it comes from an external file (Excel round trip, FR-EXP-004).

For the property grid the policy is evaluated on the command's preview (one `preview_with` per commit): rule 1 by the preview's target count (`reason-bulk`, more than 500) and by the command's cost (a `Bulk` command such as `project.settings.set` or `project.company.set` shows the card, `reason-bulk-command`, only where its preview changes more than the edited records or changes a tag, a cross-reference text or a wire number, so a numbering format that renames devices shows them; an edit whose whole effect is the field commits at once and Ctrl+Z takes it back, as do the company standard's Colour profile, Wire cross-sections and Numbering forms), rule 2 by the route's identifier flag on more than one target, including a leaf below an identifier member (`reason-identifiers`); rule 3 applies to tables and rule 4 to imports. The preview is an **inline card** in the pane (Apply with Ctrl+Enter, Cancel, up to 20 changed tags, a stale badge); a stale card rebuilds the command from the current values and needs a second Apply, and refuses with "Changed meanwhile: edit again" when the edited member changed on a target. A card left without Apply, because another selection took the pane, says so in a toast ("The preview of Set project settings was left without Apply: nothing was changed."). A direct commit on several records shows the toast ("Set Part on 20 devices · Undo"), which closes after 8 s measured on the window's clock (never in the transcript).

### 7.6 Bulk preview

The preview is a dockable tab, not a modal dialog: editing continues while it is open (NFR-UX-07). It serves
renumbering (FR-NUM-008), re-addressing (FR-PLC-014), imports, "update parts from library", `RouteWires`, find and
replace (FR-UI-020), multi-target quick fixes, structure rename and merge (FR-PRJ-018), derivation-profile upgrades
(FR-PRJ-011) and Excel round trips.

```text
+- Preview: Renumber pages (section 1, start 101, step 1) - as of rev 214 ---------- [Accept] [Cancel] -+
| Summary: 1 page record, 2 derived tags, 14 cross-reference texts, TOC, outline, Prev/Next of 103, 200 |
| [Summary] [Entities 1] [Tags 2] [Xrefs 14] [BOM 1] [Wire list 12] [Pages] [Findings +0 -0]             |
| Tags   -106W1 -> -104W1    -106W2 -> -104W2                                                             |
| Xrefs  folio 103: 12 texts "106-..." -> "104-..."   folio 201: "106-G3" -> "104-G3"   202: "106-G9" ...  |
| Pages  before | after of every page whose display list changed (2, 103, 104, 200, 201, 202, reports) |
+-------------------------------------------------------------------------------------------------------+
```

In the Pages list a page whose folio the command changes is named by both
folios, "106 → 104"; the others by their folio. The lists open and close in place: the dock is sized for every list
open, and past its room the lists scroll. Renumber pages' dialog says "Section dividers keep their numbers." under
Start.

Only the page record changes; the tags and xref texts are derived from it ([03](03-domain-model.md) §8.2), which is
why the preview shows them as query diffs rather than entity changes. The BOM delta is one row (pos 13, tags
-106W1, -106W2 and folio 106), the wire-list delta the 12 rows W33 … W44 whose page references or cable tag change.

- **Content** comes from `diff_model` and `diff_query` on the fork (ARCH §5.4): entity and field changes, tags,
  xref texts, BOM rows, wire-list rows, PLC addresses, affected pages, and the findings delta (new and resolved).
  The Pages tab renders candidate pages with `ew-render-cpu` on the job; the compare view overlays changed regions
  with a hatch pattern.
- **Accept** (Ctrl+Enter) commits the prepared transaction after the rebase check. If the model moved and the
  re-run changes the result, the tab shows "Preview updated: 1 more tag" and needs a second Accept.
- **Cancel** (Escape in the tab) drops the fork. Large diffs are virtualised and exportable as CSV.
- **Example.** A page renumbered (folio 106 → 104) changes its tags and cross-reference texts, and one undo restores
  the previous state (AC-18).

A find and replace does not open the dockable tab: like the property grid's (§7.5), its preview is the inline card, shown **inside the find pane** ("Preview: replace 20 results on 20 records · 0 tags, 0 cross-reference texts"); Ctrl+Enter or Apply commits the one `fields.set_many`, one undo step, and the card counts only the hits that change. No toast follows, because the toast belongs to direct commits: the results are marked `[stale]` and the pane notes "Replaced <n>; run again to refresh". A card made at an older revision is not applied: Apply runs the search again and shows a fresh card ("Preview updated: 1 fewer results") that needs a second Apply, as the Accept rule above.

### 7.7 Excel round trip

The file format and the merge are those of [14](14-interop.md) §8: the export writes the visible columns, a hidden
`id` column, a hidden sheet `_ew` (format `ew-table/1`, project ID, table key, export revision, locale, column
schema) and a hidden sheet `_ew_base` with the editable cells as exported. On re-import EW compares, per cell, the
base value, the current model value and the file value, so it detects edits made in EW since the export even in a
later session. The UI side is the preview tab of §7.6 with a per-cell diff grid: cells changed on both sides are
conflicts, defaulting to "keep EW" with "take file" per cell or per column; edits in derived columns (tag, xref,
effective colour) are refused with the hint of [14](14-interop.md) §8.2; unknown and missing rows are listed, never
deleted. Applying is one `table.apply_changes` command (FR-EXP-004).

Import table…
reads the file and opens the import card in the Preview tab (`CardOrigin::TableImport`): the counts (changed, kept,
conflicts, refused, unknown, missing) and the per-cell list. Accept applies through `preview.apply` as one
`fields.set_many`, one undo step; a stale import is refused in words and the card stays; Escape commits nothing. A
conflict keeps EW's value, as the card says beside the count: the switch "Use the file values" and the per-cell and per-column choice are not built.

---

## 8. History, notifications and background jobs

### 8.1 History panel

```text
History                                        oldest kept: step 1 · 12 MB of 256 MB
  redo   Set colour BN on W39                       GUI        106
> now    Renumber pages (section 1)                 GUI        2, 103, 104, 201, 202
         Rebind -201U3-Q1 coil 14 to channel 0      quick fix EW-PLC-012   203
  ------ saved · generation 214 ---------------------------------------------
         External change (git a1b2c3d, 12 records)  external   103, 106
         Set function text "Reserve" on 12 terminals of -X1031   GUI   103
         Exported PDF to <file>                     not undoable
```

- **Entries** show the command label (a Fluent message with arguments), the origin and the affected pages
  (FR-UI-023). Origins: GUI, script `<name>`, MCP (1.0), plugin `<id>` (1.x), import `<file>`, quick fix
  `<rule>`, external change `<generation or commit>`, journal replay. A CLI cannot write while the GUI holds the
  lock, so CLI edits arrive as external changes.
- **Undo to here** runs the needed undos as one user action and restores the page, viewport and selection of the
  target entry. **Show changes** lists the entry's entity changes with derived tags.
- **Undo and Redo show the page the step changed**: the page, viewport and selection the step was made with when
  that page is one it changed, or no page it changed is left; else the page on show when the step
  changed it, else the first page it changed, as a jump (a quick fix or a Properties edit of page 1 made while page 5
  was on show went to page 5). The step's pages are every page it changed, a panel layout page for its
  plate, rails, ducts and placements too. A step without a kept context (an external change) moves nothing;
  where the page on show is not one the step changed, its toast offers Go to page.
- **Linear history.** A new commit after undo discards the redo entries. Edit ▸ Undo and Redo carry the entry's
  label ("Undo Renumber pages (section 1)"), and so do their tooltips and accessible names.
- **Bounds.** 500 steps or 256 MB (ARCH §5.3); the header shows the oldest step kept.
- **Non-undoable operations** appear as marker lines. EW asks for confirmation only when such an operation
  destroys or overwrites data: library writes outside the project, overwriting an existing file, purging unused
  library copies, and the import checkpoint into an empty project, as FR-UI-023, ARCH §5.3 and ADR-0008 state.

### 8.2 Notification classes

| Class | Used for | Lifetime | Example | Accessibility |
|---|---|---|---|---|
| Inline | field and cell validation, refused commits | until fixed | "Designation 3 already used on -X1031" | announced with the field |
| Toast | the result of a user or external action with a follow-up | 8 s on screen, then kept in the notifications log | "External change applied: 12 records on folios 103 and 106 (git a1b2c3d) · Undo · Show changes" (05 §16) | polite live region |
| Banner | persistent project state | while the state holds | `Read-only: locked by <user>@<host> since 09:12 · Notify when free`; "Untrusted project: 2 SQL reports and 1 rule pack are blocked · Review…"; "1 file differs from the manifest · Details" | announced once |
| Jobs panel and status bar | background work | while running, then a result entry | "PDF export 40 % · as of rev 214 · Cancel" | progress role |
| Dialog | a decision without which work cannot continue | modal | trust prompt, recovery at start-up (05 §8.3), destructive confirmation | focus moves into it |
| OS notification | long job finished while the window is unfocused | — | "PDF export finished" | OS | 

- Toasts never hold the only path to an action. The **notifications log** (status-bar entry) keeps the last 100
  notifications of the session with their actions while those are valid (FR-UI-042; NFR-A11Y-04).
- At most three toasts are visible; repeated toasts of one kind coalesce ("3 external changes applied"). EW makes
  no sounds. OS notifications are a 1.x Could, opt-in.

`notify_with(text, key, undo)` raises a
toast and logs it; at most three toasts show, a toast of a visible key replaces it, also within one action (a later
toast says where the step now stands, and the hint it overtook goes), except that a joining one, a sentence more of the
same step, adds its sentences to the toast of its key the same action said (and its offers where it has room for them;
Keep follows Undo to the step as it stands, a fitted paste folding its routes into it): the interruption points a paste
continues stand in the paste's toast. Work a person lost (what a paste, a duplicate, a macro or a copy of pages left
unbound; a typed length, a tube or a number of one's own that a tube could not keep,
[11](11-concepts-rules.md) §2.4 rule 9) is said last in the action, whatever ran the command (a tool, a key, a menu, a
card or a script), in a toast of its own in the warning tone, so it stands above what the action made and is read first:
its first few things and how many more, with Show all opening the log, which holds them all, and Undo; each lasts 8 s on the window's
clock, and the log holds the session's last 100 notifications, newest first, opened from the `Notifications <n>` field
(§3.6) and View ▸ Notifications. Undo stays usable while the step it undoes is the next undo step of the same project
session; closing the project removes the visible toasts and expires their Undo; Open stays usable while the exported
file was written in this session. A committing action does not remove a toast;
the toasts (strip, structure node, external reference, autoconnect, PDF export) share the key `edit`.

### 8.3 Jobs and staleness

The jobs panel lists kind, scope, base revision, progress (determinate when the job knows its total of pages or
records, otherwise a phase text), elapsed time and Cancel. A finished job leaves a result entry ("Open PDF",
"Show 3 findings") or a failure with cause and remedy.

| State | Display | Example |
|---|---|---|
| Fresh | plain value | "810 mm" |
| Computing | clock icon and phase text | "routing 3 of 5 wires" |
| Behind (Rev < current) | hatched background, "as of rev n", re-run action | "Offline check as of rev 212 · 3 edits since · Re-run" |
| Stale committed value | "≈" before the value, the source word "stale" | "≈ 735 mm · stale" (EW-LAY-011, [12](12-panel-layout.md) §8.5) |
| Failed | error icon, cause, remedy | "STEP import failed: file has no solids · Replace model" |
| Blocking release | the same, with "blocks release" | stale lengths at release (FR-REV-007) |

**Timing.** A `Cost::Bulk` command shows progress within 200 ms (NFR-PERF-08). Jobs that finish within 200 ms show
no indicator, so nothing flickers. Cancel takes effect within 500 ms (NFR-PERF-19), and a cancelled export leaves no
partial file (FR-UI-024). After opening a project the status bar shows "Warming up" while editing is already
possible (NFR-PERF-03). An export reports the revision it ran on ("exported rev 214; the model is now at rev
216"), as information, not as an error.

The PDF export is a job: one named
`std` thread of `ew-jobs` over a snapshot, with a checkpoint per page and per drawn item. The Jobs pane is a group named
"Jobs" whose running entry is a progress bar labelled `PDF export <name>` with Cancel; a finished entry shows its
result ("cancelled; no file written", a failure with its cause, or Done with Open). The file is written to a hidden
sibling `.<name>.ew-part`, synced and renamed into place, and removed on cancel, failure or panic, so no partial file
remains. Replacing a file is confirmed once, by the native save dialog's prompt or `replace: true` in a script; a
second export while one runs is refused. Headless, the export waits for its job unless `wait: false`.

*Imports read as jobs.* A drawing for File ▸ Import…, an EDZ or a parts XML, a PLC exchange file
and a report spreadsheet are read off the window's thread: what needs no session (the file read and parsed; the PLC
file merged against the configuration project's image, taken from the session first) runs as a job, listed in the Jobs
pane with Cancel, and its end runs the rest on the window's thread: the dialog, the preview card, or the new project.
The window answers meanwhile, so a report's new project replaces the open one only as that project was asked about:
where it changed while the file was read, the unsaved-changes question comes again at the end, and its Cancel keeps the
project and drops what was read, which a toast says. A cancel takes effect when the parsing ends and is said in words ("The import of … was cancelled; nothing was
imported."); a job of a project that closed meanwhile imports nothing and says so, and a read that fails says why in
the banner. A script waits for the read. An EDZ's or a parts XML's set in Parts
takes My parts' part of the registry first (its manufacturers, the parts it holds by maker and number), parses the file
against it in the job, and the file read for the open project's copies beside it; Save reads the file again against My
parts as it is then and writes it there, making My parts where there is none, so an EDZ that stops at the terms notice
makes none.

### 8.4 Message panel

The message panel (FR-UI-021, FR-CHK-008) groups findings by severity and rule. Columns: severity (icon and word),
rule ID, message (cause), object (derived tag), page-cell, quick fixes, waiver state. The detail pane shows the
remedy text, which every rule must provide (NFR-UX-07). Enter or a double-click jumps to the object; F8 and
Shift+F8 walk the findings; F1 opens the rule page (FR-CHK-015). A waiver's reason and author are optional, of any
length (the owner, 2026-11-12); the prompt offers the user's display name as the author (FR-CHK-009; Open
question 14). Findings not counted yet ([06](06-schematic-editor.md) §3.10) are listed in a muted style with their own
counter. The panel has no disclaimer footer (the owner, 2026-11-12); About keeps the one line (NFR-COMP-04). The check report exports as PDF and XLSX (FR-CHK-014).

