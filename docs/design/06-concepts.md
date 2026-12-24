# Schematic editor: position and concepts

A chapter of [Schematic editor](06-schematic-editor.md), whose table says where each section lives.

---

## 1. Position in the architecture

The schematic editor is a **thin interactive client of the command layer**. Every gesture ends in a `Command`
(ARCH §5.1), and every visible string is a query result (ARCH §1.2, ADR-0001). The editor holds no domain logic that
`ew script` or `ew mcp` could not reproduce. A drawing made with the mouse can be replayed from the journal, and a
drawing made by a script can be undone in the GUI.

```mermaid
flowchart LR
  IN["Pointer, keyboard,<br/>palette"] --> T["Tool state machine<br/>(ew-ui)"]
  T -- "Transient overlay" --> OV["GPU overlay<br/>(no model change)"]
  T -- "Preview(cmd)" --> F["Fork job: candidate World<br/>tags, xrefs, potentials, findings"]
  F --> G["Semantic ghost"]
  T -- "Commit(cmd)" --> S["Session::execute<br/>run, normalise, validate"]
  S --> M["Model Rev n+1"]
  M --> Q["ew-derive queries<br/>device_tag, xref_text,<br/>page_local_nets, checks"]
  Q --> DL["page_display_list(page, layer)"]
  DL --> R["ew-render2d / ew-render-cpu"]
  Q --> VM["ew-viewmodel: property grid,<br/>navigators, messages"]
```

| Concern | Owner | This document |
|---|---|---|
| Tools, canvas host, keymaps, hit handles | `ew-ui` | §4, §6 |
| Property-grid rows, selection model, navigator rows | `ew-viewmodel` | §3.7, §6 |
| Display lists, spatial index, text shaping, frames | `ew-scene` | §2.4, §5.1, §7 |
| Commands, normalisers (numbering, autoconnect, junction clean-up, split), orthogonal auto-route | `ew-commands` | §3.1, §3.2, §5.4 |
| Tags, anchor cells, xref texts, nets, potentials | `ew-derive` | §2.8, §5 |
| Online rules | `ew-checks` | §3.10 |
| Symbol search and embedding | `ew-library` | §3.3 |

Out of scope here, with their owners: symbol and FnDef authoring and macros ([07](07-symbols-parts-macros.md)); wire
property inheritance, terminal strip editor and cable definition lines ([08](08-connections-terminals-cables.md));
frame and title-block form layout, PDF ([09](09-reports-forms-output.md)); PLC overview content and topology
semantics ([10](10-plc-and-bus.md)); fluid semantics ([11](11-fluid-power.md)); panel layout pages
([12](12-panel-layout.md)); canvas comments, waivers and page change marks
([15](15-checks-revisions-collaboration.md)); shell, docking and keymap infrastructure ([16](16-ux-ui.md)).

**Non-goals** (consistent with ARCH §16): autoconnect as model semantics; real-time co-editing; PDF optional-content
layers; an own UI toolkit.

---

## 2. Concepts and data

### 2.1 Entities the editor writes

The editor writes only authored records (Kind **A** in [domain model](03-domain-model.md) §1.1) and deliberate frozen
values (Kind **F**, e.g. the typed tag "S51"). It never writes a derived tag text, a cross-reference text, a
potential or a title-block value (FR-NUM-001, FR-XRF-001).

| Record | What the editor does with it | File ([05](05-project-format-and-persistence.md) §2.2) |
|---|---|---|
| `Page`, `Section` | create, copy, renumber, set type, frame, scale, grid, title, structure | `pages/<uuid>.jsonl`, `structure.jsonl` |
| `Device`, `Function` | created on placement or from a part; tag spec, role, CP overrides, technical data | `devices/<xx>.jsonl` |
| `Representation` | position, orientation, variant, representation type, pin map, text-slot overrides | page file |
| `Connection` | endpoints, route, kind, overrides (CDP) | page file; a device shard when `page = None` (undrawn rows, [03](03-domain-model.md) §9) |
| `Junction` | point, style (Dot, Bevel), wiring (Chain, Star; added in [03](03-domain-model.md) §1.2), sequence | page file |
| Interruption point | `Function{kind: Ip(IpSpec), device: None}` plus its representation | page file of its representation (both rows) |
| `StructureBox` | outline, line style, caption, assignment, external reference | page file |
| `PageItem` | graphic, free text, image, wire annotation | page file |
| `PotentialDef`, `NetDef` | name, type and properties at an endpoint | shard of the device owning `at`; a junction endpoint puts it in the junction's page file |
| `ReportBlock` (embedded) | position and filter of PART DATA boxes; content derived ([09](09-reports-forms-output.md)) | page file (`embedded.page`) |

**Session state that is not model data** lives in the git-ignored per-user folder `.ew/u-<hash>/` or in memory
(FR-UI-033, [05](05-project-format-and-persistence.md) §1): open tabs, viewports, jump history, the active tool and
its sticky options, selection, highlight set, grid display toggles. It is never journalled, never merged and never
part of undo, although undo entries record page, viewport and selection so that undo can restore them (ARCH §5.3).

### 2.2 Page types and their semantics

The page type governs what a page can contain and what drawing means on it (FR-PAG-001, FR-PAG-002).

| Page type | Representation types offered | Wire tool creates | Autoconnect | Joins nets | Reference folios |
|---|---|---|---|---|---|
| MultiLine | MultiLine, ContactImage, StripSegment, Graphic (cable markers, black boxes) | `Wire` (electrical) | on | yes | 101, 102, 103, 106 |
| SingleLine | SingleLine | MVP: `Overview` kind; 1.0: `SingleLine{conductors}` connection (FR-CON-044, FR-CON-029) | on | MVP: no; 1.0: mapped onto the multi-line connections | — |
| Overview | Overview | `Overview` | off | no | — |
| AssemblyOverview | Overview of an assembly member (break marks derived) | `Overview` | off | no | 201, 202 |
| BusTopology | Topology (bus ports, connectors, single-line bus cables), Graphic (cable markers) | `Bus` | on, bus ports only | bus nets | 3 |
| Fluid | Fluid, MultiLine (electrical parts drawn in a fluid diagram, the CPX blocks on 203–206) | `Fluid` with line kind | on, fluid ports only | fluid graph only (FR-FLU-002) | 203–206 |
| Graphic | Graphic | nothing (graphics tools only) | off | no | — |
| TitlePage | cover form content, page items | nothing | off | no | 1 |
| PanelLayout | `SurfaceView` of placements (derived; [12](12-panel-layout.md)) | nothing | off | no | 902 |
| ModelView (1.0), ExternalDocument (1.x) | — | nothing | off | no | — |
| TableOfContents, SectionDivider, Report | generated, read-only | edits refused with a link to the report block or section (FR-PAG-002) | — | — | 2, 100, 200, 900, 901, 903–911 |

A line drawn between two CPs on folio 201 is an `Overview` connection and joins no potential (FR-CON-002). A
single-line connection must not join nets either: a device drawn single-line and multi-line would otherwise produce
its wires twice in the wire list. The tool palette changes with the page type, so a user cannot pick the wire tool
on a graphic page.

The reference drawings place cable markers and black boxes as graphics on multi-line and bus-topology pages and draw the CPX blocks multi-line on the fluid pages, so the table offers those combinations; every other combination is still refused at placement. The builder DSL of AC-15 path (b) found the restriction (the "(a) ≠ (b)" gap class, [18](18-quality-security-release.md) §3.10).

The editing tools refuse a page whose type takes no symbols or wires (TitlePage, PanelLayout, ModelView, ExternalDocument and the generated pages) with a text that names the page's kind in the commands' words: "No symbols or wires go on a section divider: draw on a schematic page", and likewise on a title page, a table of contents, a report page, a model view page and an external document page (`reason-page-type-no-symbols`); a panel layout page says where its devices come from instead ("A panel layout page takes no symbols or wires: drag a device from Unplaced devices on the left rail onto the plate, or choose Auto-fill rail", `reason-page-type-no-symbols-panel`). Paste names the kind the same way: "Nothing can be pasted on a title page" (`reason-paste-page`). A page type that takes symbols offers in the picker only the symbols whose representation type it allows; the others are listed disabled with their reason, which names the page types that take the symbol as New page lists them ("Goes on a page of type Fluid"). **Every row of the Insert symbol list does something**: a choice arms a tool or opens a chooser, or the row is greyed with its reason in words. A symbol with a tool of its own arms that tool: Wire annotation the Wire annotation tool, Interruption point and Interruption point, incoming the Interruption tool in that direction. What the program draws with what it belongs to (a junction's dot or bevel, a cable's marker, the arrow of an external reference; the function categories `Graphic` and `ExternalReference`) is no row; `place.pick` with a letter still places one. A symbol whose category maps to no letter code is greyed with "Give a letter code: the symbol's category maps to none".

The Wire tool draws the column "Wire tool creates": a `Wire` on MultiLine pages, an `Overview` connection on SingleLine (the MVP kind), Overview and AssemblyOverview pages, a `Fluid` working line on Fluid pages and a `Bus` connection on BusTopology pages; on every type whose Wire tool creates nothing, `tool.wire` is disabled with "The Wire tool does not draw this page type's connections yet" (`reason-no-wire-kind`). Autoconnect proposals are offered on MultiLine, SingleLine and Fluid pages (a fluid port with fluid lines), a narrowing of the column "Autoconnect".

### 2.3 Folios, sections and page names

- **Folio** = `{section?, number: u32, label?: Ident}` ([03](03-domain-model.md) §6). Folios are sparse and never
  renumbered implicitly (FR-PAG-005). Labels allow sub-pages (101.1, 101a), sorted naturally: 101, 101.1, 101.2,
  101.10, 102 (FR-PAG-006, FR-NUM-018).
- **Sections** `{number, folio_range, title, divider}` (FR-PAG-008). With `divider = true`, the first folio of the
  range is a generated divider page whose description is derived: "=P01+J-E-2416 - Section 1 - Page 100 - 199 -
  Wiring Definition" (FR-PAG-009; its words in the project's language, its title the section's). Folios 100, 200 and 900 of the reference project are generated this way and
  cannot be edited; the page navigator shows them with a lock badge and opens the section properties on edit. A
  divider prints while its section holds a page that prints; until then it is a place, shown "not printed"
  ([09](09-reports-forms.md) §3.1). A
  section's folio range, made or changed (`section.create`, `fields.set` of `folio_range`, Edit section…), never
  runs backwards, never overlaps another section's, stands in the same order as the section numbers
  and holds every page of the section, its lists' first folios too (a page-oriented report block's; a list continued
  as 907.1 keeps its number; one continued on whole folios past the range's end is said by EW-CORE-027), each refused
  in words naming the folio left out. Edit
  section… shows the section's number as a fact: it names the section edited; its number changes only with its
  place, when `section.reorder` moves the section ([03](03-project-pages.md) §6, `Section`).
- **Where a made page goes.** A page that a command makes (New page, a station's "a page per card", the layout page
  of Create enclosure, Move to page's "To a new page") goes to the section for its kind; the page it is made from
  (right-clicked, moved from or on show) takes it into its own section only when that section is for the kind too.
  The front matter is the pages of no section; a section has no kind of its own, so the section for a kind is the
  first by number that holds a drawn page of the kind, else the first the wizard made for it by its title (Wiring
  Definition: multi-line, single-line, overview and bus-topology pages; Pneumatics: fluid pages; Nomenclature:
  panel layout pages, as 902 of the reference project). A title page and a table of contents go to the front
  matter, and so does every page of a project without sections. Where no section is for the kind, the command makes
  one as New section proposes it (the number after the highest, the hundred of folios after the last one a section
  holds), titled with the kind's name, and says so in its toast. In its section the page follows the page it is
  made from when that page stands there, else the section's last page. A section chosen in the Pages list or typed
  into New page's form is taken as chosen. Copy pages at an offset puts each copy in the section whose range holds
  its new folio number; where none does and the copied page stands in a section, it makes a section over the
  hundred that holds the number (up to its neighbours' ranges), numbered in its place (after the sections whose
  ranges end before it; refused when the section above holds that number) and titled as the copied page's section,
  and its preview says so. A copy of a front-matter page stays in the front matter.
- **A page moved into a section.** `page.reorder` moves pages from any section or the front matter, before a page of
  any section or to the end of the one it names (`section`; empty names the front matter). In the target every page
  keeps its folio and each page that comes in takes a new one: the first free folio that is both after its last
  page and inside its range (last + 1, + 2 …; the divider's folio and its lists' folios skipped; an empty section,
  or one whose last page lies below its range, starts at its range's first free folio); the source keeps the
  numbers of the pages that stay, so a gap is left (Renumber pages closes gaps). Refused when no such folio is free,
  naming the range's last folio and Edit section…, and when a page would take a number outside the range (a section
  holding a page below it, saved before the ranges were held), asking to renumber its pages first. The one rule of
  this number (`folio_in_section`) also gives New page's proposal and a page made after another one.
- **Full page name** `=P01+J-E-2416/101` is derived from the page structure and folio. Duplicates are a prevent rule
  (FR-PAG-012).
- **Page order** is `page_order()`, which merges drawn pages, dividers and report pages. Prev/Next, TOC, outline and
  `/PageLabels` come from it (FR-PAG-013). A report block that overflows continues on sub-pages `<folio>.<n>`
  (FR-PAG-030).
- **Page title and description.** The page title ("Power Supply 1 - Main Current") is `Page.title`; the title-block
  "Description" inherits the project description unless `description_override` is set, which a check reports
  (FR-PAG-010, FR-REP-036; field split per [03](03-domain-model.md) OQ1).

### 2.4 Frames, sheet and grids

A page has three distinct geometric systems. Mixing them up is the most common source of off-by-one cells.

| System | Defined by | Used for | On the starter A4 frame |
|---|---|---|---|
| **Frame grid** (the columns and rows its rulers print) | the frame `FormDef`'s grid ([09](09-reports-forms-output.md) §2.5): per axis the count, how it is counted, its first label, whether letters skip I and O, its step; the header bands; whether the rulers are drawn (FR-PAG-014) | the cell of a point: cross-reference texts, the cursor's cell, Go to, the lists' cell columns, the order of numbering | 17 columns numbered from 0, 8 rows lettered from A, steps of 60 and 80 QET px, 20 px header bands (FR-PAG-015) |
| **Snap grids** | `Page.grid` (connection grid) plus a fine grid | CPs, wire bends (connection grid); graphics and texts (fine grid) | QET 10 px = `7_937_500/3` nm on imported pages; native 4 mm proposed (ADR-0027) |
| **Sheet transform** | the frame form's page-to-sheet transform (`FormDef.page_to_sheet`, QET-compatible frames only; FR-PAG-029) | paper output only | scale 0.986282578, offset 9.79 mm; native frames scale 1 |

**The rulers.** The columns are counted along the top and the rows along the left: the columns with numbers and the
rows with letters, unless the frame counts an axis the other way. Numbers count up from the first number (0 on the
starter frames, 1 on a frame a QElectroTech border made); letters count A … Z, then AA, AB …, from the first letter,
without I and O where the frame skips them. The columns share the width of the drawing area and the rows its height,
each an exact rational step (§5.1): 10 columns over the starter frame's 269.875 mm are 26.9875 mm each. A frame whose
rulers are not drawn keeps its cells, which order and number what stands on it as on any page; only a cross-reference
into it names the page alone, since a reader cannot find a cell the page does not show (§2.8, §5.1; the owner's
ruling: nothing else of a project changes when its rulers are hidden). A person sets them on the page
([09](09-reports-forms-output.md) §3.9).

**What a change of the columns and rows changes.** No stored value names a column or a row: a cell is the column and
row of a stored position, worked out each time it is printed. So a change of a frame's columns, rows or title block
height, or of the frame a page prints on:

- prints anew every cross-reference into the frame's pages (§2.8), the cursor's cell, Go to and the cell columns of
  the lists;
- changes no wire's number: a number is kept once given ([08](08-connections-terminals-cables.md) §5.3); only the
  order in which Renumber wires would give numbers follows the cells (§5.2 there: page, then the cell, column before
  row);
- prints anew a tag of a numbering scheme that prints `{column}` or `{row}` ([03](03-domain-model.md) §8.2), and a
  potential's fallback name, which is its first point by page and cell;
- renumbers no device: a counter is stored, and online numbering orders by cell only the devices one transaction
  numbers (§3.2).

Each of these is listed in the preview of the change before it is written ([09](09-reports-forms-output.md) §3.9).

**Starter frames:** the QET-compatible A4 landscape frame with columns and rows, the same without them (title,
contents, divider and list pages, FR-PAG-017), the cover, all three naming one title block, and the A3 landscape frame
with columns and rows and its wider block. ISO 5457 frames A4–A0 with 50 mm grid fields and centring marks, and an A3
frame with 10 numbered columns, are specified by FR-PAG-016.

Frames are assigned by project default, page-type default and page override (FR-PAG-018; the rule is
[09](09-reports-forms-output.md) §2.6).

**Snap grids per page.** The active connection grid is shown in the status bar and as a page badge; QET-grid pages
carry a "10 px" marker (FR-PAG-021, FR-UI-018). CPs of symbols are always on the page's connection grid
(FR-SYM-009). Graphics and texts snap to the fine grid: on native pages 0.5 mm for graphics and 1 mm for texts
(ADR-0027 recommendation 1), on QET pages 1 px (`793_750/3` nm); Alt suppresses snapping for them. A page's connection
grid is at least 1 mm and at most 100 mm: a finer or coarser one from a file or a command is read as the nearer of the
two (`page_grid` in `ew-schema`), and stored so when the page is next written. Converting a QET
page to the native grid is a 1.x command (FR-PAG-022).

### 2.5 Representations: variants, orientation, text slots

A placed symbol is a `Representation{functions, page, symbol, variant, pos, orient, rep_type, pin_map,
text_slots}` ([03](03-domain-model.md) §6). The editor exposes three independent choices while placing:

1. **Orientation variant A–H** (FR-SYM-004, FR-SYM-015), mapped onto `Orient2`:

   | Variant | A | B | C | D | E | F | G | H |
   |---|---|---|---|---|---|---|---|---|
   | `Orient2` | R0 | R90 | R180 | R270 | M0 | M90 | M180 | M270 |

   Rn rotates clockwise as seen on the sheet (y down), so QET's `orientation` steps 1–3 map to R90–R270 (the QET
   importer's mapping, [14](14-interop.md) §4.2; QET's mirror order is still to be verified on rendered corpus pages). M
   mirrors about the symbol's vertical axis before rotating. CP indices never change; a
   mirror swaps positions, not designations. Whether EPLAN's letters use the same order is unverified.
2. **Symbol variant** for the same function: contact-image variant, CP variant (FR-SYM-004).
3. **Representation type**: multi-line, overview, fluid … filtered by page type (§2.2) and by the FnDef's symbols
   (FR-SYM-006).

**Text slots** (FR-SYM-011) render tag, function text, technical data, manufacturer, part number, CP designations,
xref, PLC address and user properties. A **property arrangement** chooses which slots show (FR-SYM-012). Slot text
is always derived; the representation stores only a person's or an import's overrides of position, rotation, alignment
and visibility, and the places the program keeps (below). Text
height comes from the text style bound to the slot kind (FR-SYM-013, D-29), so dragging a label moves it but never
resizes it. A text stays upright: turning or mirroring a symbol never turns its texts (owner, 2026-11-15), which keep
the angle they have in the unturned symbol, read from the bottom or the right of the sheet (common drawing practice;
the governing clause is unverified); a mirror never mirrors glyphs. The anchor moves with the symbol and the
alignment is chosen so the text keeps its side of the symbol and of its connection point (the table for all eight
variants is in [07](07-symbols-parts-macros.md) §4.1). A symbol turned a quarter has its texts placed anew round its
body: lying flat, its tag centred above it and its data and cross-reference centred below it, line under line, its
pins' numbers at its pins (owner, 2026-11-22; [07](07-symbols-parts-macros.md) §4.1). A device tag the page would put on a wire or another text is never turned to
make room: it moves, upright, to the other side of its symbol, above or below what is in its way, or centred above or
below its symbol, and stays where it is when none of these is free. It never moves onto its own symbol; where a symbol
turned by a half turn and a neighbour's tag or body meet, the tag moves off the body and takes no place on a body.

**A text stands where it stood.** An edit elsewhere on the page moves no text of a symbol: a symbol, a wire or a text
that joins the page gives way to the texts that stand there. A symbol's text changes its place when its symbol is
turned, mirrored or drawn by another symbol, when something is set on the text (it steps aside to a clear place, or
the best one left, with its block), when what stood at its symbol's own place for it leaves, or by a person's hand. The
rules, and what the representation keeps for them (`kept_texts`), are in [06a](06a-texts-window.md) §5.5.

With one symbol (or black box) selected, each of its texts can be grabbed (the pointer shows a grab
hand over it) and dragged alone; the tag of a symbol that is not selected is grabbed the same way, the tag under the
pointer winning over a symbol's body, and so is a pin's label (the text of a connection point's designation) and every
other text that stands outside its symbol's body, a cross-reference too. A click without a drag selects the text's
symbol; on a cross-reference it follows it, whether its symbol is selected or not. This rule covers every text of a symbol a drag moves
alone, pin labels included: the anchor snaps to the fine grid (Alt: free), the Rotate key turns the text a quarter
counter-clockwise while it is dragged (its box turns about its anchor; turned, the text takes its new angle's
alignment, so the anchor that snaps is the one that prints that box, and the text lands where its ghost showed it), and the drop commits `rep.text_set {rep, slot, pos?, angle?, visible?}`, the
representation's `SlotOverride` in symbol coordinates (one undo step). The other texts of the symbol stay where they
are. Hide text in the menu over a text sets
`visible: false`, in a row of one device's symbols at each whose text the program places ([06a](06a-texts-window.md) §5.6); Properties lists
the texts a symbol does not print, each with Show it here (`visible: true`); Put the text back, in the menu over a text (greyed with its reason while no place of the symbol's
texts is stored) and in the menu of the symbol and of a selection (`rep.texts_reset {reps}`), removes the positions and
angles of its overrides, a `visible: true` the symbol's own slot does not need and the places the program keeps for it,
so its texts are placed anew, and keeps a hidden text hidden. All of a page selected and put back is that page's texts placed anew.

### 2.6 Devices, functions, main and auxiliary

The editor follows the Device / Function / Representation triad (ADR-0006, FR-DEV-001 … FR-DEV-005):

- **One device, one main function** (structural invariant, FR-DEV-004). The main function's part template
  ([07](07-symbols-parts-macros.md)) says which function is main: the pole set of an MCB, the box of a PSU, the coil
  of a contactor.
- **Auxiliary functions** reference their device and print "(main location)"; the main prints "∞ aux locations", a
  row of one device's symbols once ([06a](06a-texts-window.md) §5.6 rule 3) (FR-XRF-015).
- **Several representations of one function** (overview and multi-line, topology and power) cross-reference as
  "same function" relations (FR-XRF-016). -201U1 has its main representation on 201 (assembly view) and auxiliary
  functions on 3 (bus port) and 106 (power connector).
- **Unplaced** is derived from the absence of a representation. The device navigator lists unplaced functions and
  accepts them as drag sources (FR-DEV-018, FR-UI-007).

### 2.7 Black boxes, device connection points and structure boxes

| Box | Model | Containment | Reference |
|---|---|---|---|
| **Black box** | `Function{kind: BlackBox}` whose CPs come from the part's CP pattern or are added by hand as device CPs (FR-DEV-013); two-sided device CPs have an internal and an external side (FR-DEV-014) | **Authored at placement**: a new function, or one without a device tag of its own, placed inside the outline gets `Function.device` = the box's device and becomes an auxiliary function (as in EPLAN); a function of another device keeps its device; moving a joined function out later asks whether to detach | -102G1 (L, N, PE, +#1, +#2, −#1, −#2), -102F2, CPX power blocks of -201U1/-202U1 on 106 |
| **Structure box** | `StructureBox{outline, line style, caption, assigns, external?}` (FR-PRJ-020) | **Derived**: a representation whose anchor lies inside the outline takes the box's structure slots | "External Connection" boxes on 3 and 101 (+J-E-206) |

The difference is deliberate. `Function.device` is authored data and must not change when a symbol is nudged across
a box edge; structure assignment is a derived default that EPLAN users expect to follow the box.

**Black-box geometry.** A black box has no library symbol: its outline, the positions of its device CPs on the
outline and its inner graphics ("AC ~ / 24 VDC" on -102G1, the "24VDC" and "GND" fields of -102F2) are page
geometry, stored in `Representation.box: BoxSpec` ([03](03-domain-model.md) §6; FR-DEV-039). CPs stay on the
connection grid and on the outline; resizing the box moves its CPs along the outline and connections follow. A box
whose device has no part has pins of its own: each box CP may carry a `name` (`BoxCp.name`, an optional member,
ADR-0011 amendment 6), and the black-box function then has a CP of that index printed with that name
(`ew_derive::FunctionCps`); the window adds, names, renames and removes them on the box (Add pin, a wire to a free point
of its edge, a double click on a pin, Remove pin), each one `box.reshape`. A box of a part draws the part's pins, edited
in its device box; `box.reshape` refuses a name there. An
auxiliary function drawn inside its own device's box (the 13-14 contact of -102F2) prints no cross-reference.

### 2.8 Cross-reference display

Cross-references are relations between representations; their texts are derived by `xref_text(rep)` from the
target's anchor cell and the project's format ([03](03-domain-model.md) §10, FR-XRF-001). The editor never stores
xref text. The format is a project scheme (FR-PRJ-008), persisted as `ProjectSettings.xref_format`
([03](03-domain-model.md) §5.1):

```toml
[xref]
ip          = "{page}-{row}{column}"     # interruption-point partner: "103-C1" (QET %F-%l%c)
aux_to_main = "({page}-{row}{column})"   # on an auxiliary function: "(102-B4)"
main_to_aux = "∞ {list}"                 # on the main function: "∞ 102-B4, 103-E2"; list items use `ip`
structure   = "when-different"           # "+UP/…" only when the target page's structure differs (FR-XRF-004)
same_page   = "full"                     # or "zone-only" (FR-XRF-025, IEC 61082-1 style "/H16")
matrix      = { per_row = 3, max = 9, overflow = "…" }   # one-to-many points (FR-XRF-008)
```

| Token | Meaning | QET variable (FR-XRF-003) |
|---|---|---|
| `{page}` | folio label of the target page | `%F` |
| `{page_index}` | position in page order, counting every page record but not report continuation pages (FR-XRF-003) | `%f` |
| `{row}`, `{column}` | target anchor cell on the target page's frame (FR-XRF-021) | `%l`, `%c` |
| `{function}`, `{location}` | structure of the target (`=`, `+`) | `%M`, `%LM` |

| Preset | The sample's 1L1 on page 101, its partner on 103 | Use |
|---|---|---|
| QET style | `103-C1` | the sample project, imported QElectroTech projects |
| EPLAN column | `/103.1` | projects whose frames have columns and no rows |
| EPLAN cell | `/103.C1` | projects with rows |
| Full structure | `+CAB/103.C1` | targets in another structure |

The EPLAN presets follow the notation in [standards](../research/standards.md) §2.2 (`/7.8`, `/101.H16`); EPLAN's
exact option set (separators, order of row and column) is unverified.

Switching presets re-renders every xref in one commit and loses nothing, because nothing was stored (FR-XRF-002).
Xref texts are freshness class I: every move, renumber and frame change updates them in the same commit
(FR-XRF-020), and a change of a frame's columns and rows lists them in its preview first (§2.4).

**A target without a cell.** A target on a page whose frame does not draw its rulers prints its page alone: the row
and the column are left out with the separator between them and the page, as zone-only leaves out the page ("103"
where the frame shows rulers would print "103-C1"). A target on a page with rulers whose anchor lies outside the
drawing area prints `?` for its cell, which FR-CHK-035 reports.

**Text placement** per relation kind (FR-XRF-011, FR-XRF-022): IP partner text below the arrow, right-aligned, style
`data.small`, and so is the partner text of an external arrow; aux text `(…)` under the device tag and the main
list after the tag, both style `xref.device` (the xref slots of the IEC contact and coil symbols,
`ew.ovw.module`, `ew.bus.dp-port` and `ew.gen.blackbox` name it). Every xref text is a link on screen and in the PDF (FR-XRF-019, FR-OUT-005).

**Interruption-point glyph.** The arrow shows signal flow, not page side (FR-XRF-009): a **Source** point draws its
tip away from the wire, a **Target** point draws its tip at the wire. A source whose wire comes from the left and a
target whose wire leaves to the right are both ▷; a target whose wire leaves to the left is ◁. The glyph variant
is derived from `IpSpec.direction` and the side of its CP, so rotating the symbol cannot invert the meaning.

**Contact images** (FR-XRF-017, FR-XRF-018). For a main function with auxiliary contacts (contactor coil, motor
protection switch) the scene derives a contact image:

```toml
[contact_image]
placement   = "in-path"            # below the main symbol in its column; or "on-component" | "none"
show_unused = true                 # free contacts of the part's contact data (FR-PRT-009)
row         = "{glyph} {designations} {xref}"   # "13-14 /105.3"
```

Rows come from the auxiliary functions (sorted by contact sequence digit, then designation) plus unused part
contacts. Glyphs come from each FnDef's contact-image variant. The acceptance
case is the test contactor -K1 of FR-XRF-017 ("13-14 /105.3, 21-22 /106.5").

