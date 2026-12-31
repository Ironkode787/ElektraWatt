# Symbols, parts and macros: algorithms

A chapter of [Symbols, parts and macros](07-symbols-parts-macros.md), whose table says where each section lives.

---

## 4. Algorithms

### 4.1 Variant derivation and on-grid invariance

Variant `v ∈ {R0, R90, R180, R270, M0, M90, M180, M270}` maps a point by an integer matrix:
- R90 is `(x, y) → (−y, x)` in sheet coordinates with y down;
- M mirrors x before rotating.

Geometry, CP positions and CP directions transform exactly in `i64` nm. Arcs swap their sweep direction under
mirror. Text anchors transform; text glyphs do not.

**Text under a variant** (decided by the project owner for all eight variants; revised 2026-11-15: a text stays
upright). A text primitive or slot is laid out in the symbol frame with its anchor, rotation and alignment, and
placed in three steps:
1. The anchor transforms with the variant's matrix like any point.
2. The glyphs are never mirrored and never turned by the variant: the text renders at its own rotation, made
   readable (a rotation in (90°, 270°] is turned by 180°; `upright_angle` of `ew-scene`). A rotation that a person
   set (a representation's slot override with an angle, a free text) is kept the same way.
3. The alignment keeps the text's side: the direction from the anchor into the text's box (opposite to the
   alignment; a text aligned middle right lies left of its anchor) is mapped by the variant and read back in the
   printed text's frame; each component of at least half the length keeps its sign, a smaller one becomes centre or
   middle (`placed_align` of `ew-scene`). A text whose angle a representation's override sets keeps its own
   alignment instead (only the readability turn flips it): that angle is the sheet's. A connection point's designation that this brings centred above or below
   its point while the point's line leaves sideways runs along the line, away from the body, instead (`slot_align`).

So a tag left of its body that the turn brings above the body stands centred above it, and a designation beside a
connection point stays beside it on the side away from the line. For a text without its own rotation, aligned
middle right:

| Variant | A R0 | B R90 | C R180 | D R270 | E M0 | F M90 | G M180 | H M270 |
|---|---|---|---|---|---|---|---|---|
| Rendered as | R0 | R0 | R0 | R0 | R0 | R0 | R0 | R0 |
| Alignment | middle right | bottom centre | middle left | top centre | middle left | top centre | middle right | bottom centre |

Under A, C, E and G this is the earlier flip (left ↔ right under the plain mirror E, both under the half turn C).

**Texts of a symbol turned a quarter** (owner, 2026-11-22, from a sketch). Under B, D, F and H the texts that stand
under each other beside an upright symbol would stand side by side on one line and run into each other. So a symbol
with connection points turned a quarter places its slot texts that print level anew round its body (`slot_places` of
`ew-derive`), so that none stands on another or on the symbol:
- Lying flat (no pin leaves up or down), its tag stands centred above the body, and its other texts (technical data,
  cross-reference, function text, PLC address, part data) centred below it, line under line in the order they stand
  down the unturned symbol. A symbol drawn lying that a quarter turn stands up has all of them right-aligned left of
  its body from its top, the tag first.
- The body is the bounds of the graphics and of the static texts' anchors, and a step above or below the point of
  each pin's designation that prints there. Each text stands a quarter step clear of it and a line (a step and a half,
  the starter symbols' pitch, or the height of the line before where that is more:
  [06a](06a-texts-window.md) §5.6.1) from the one before; only the texts that print take a line.
- A pin's designation keeps its place at its pin (step 3 above). A text a person dragged keeps its place and the
  alignment of its slot (`slot_align`), the alignment its position was stored with, so a project made before these
  places prints it where it did; a drop stores the anchor that gives that alignment the box the ghost showed
  (`SlotTextBox::drop_at`), so the text lands where it was dropped. A slot whose angle an override sets keeps its
  turned point.
  A symbol without connection points (a drawn box) keeps the steps above.

The drawing's strip "Turned and mirrored" (§5.6) and a page show the same places; on a page they are the texts' first
places, which the text placer leaves only where something stands there ([06a](06a-drafting.md) §5.2).

**Invariance.** Every CP offset and the anchor offset from the symbol origin are multiples of the connection grid
`g` (§3.2 rules 1 and 5), and the matrix entries are 0 or ±1. Every transformed offset is therefore again a
multiple of `g`. So a symbol placed with its origin on the grid has all CPs and its anchor on the grid in all eight
variants, with no rounding and no float comparison.

**Cost.** `symbol_geometry(symbol, variant)` is memoised at library durability (ARCH §6.2) and tessellated once per
(symbol, variant) for instanced drawing (ARCH §8.2).

### 4.2 CP instantiation and pin mapping

`function_cps(f)` builds the CP list. For each FnDef CP `i`:

```text
designation(i) = override(f, i) ?? part_pattern(template_fn(f), i).designation ?? fndef.cps[i].designation
```

It also applies `unused` and alias overrides ([03](03-domain-model.md) §7).

**Pin map.** A representation's `pin_map` maps symbol CPs to function CPs and is derived by default:
`symbol.cps[k].fn_cp`.
- An explicit `pin_map` is stored only when it deviates, for example a symbol reused for a part whose pattern
  orders its pins differently.
- Black boxes take all CPs from the part pattern and lay them out on the outline in pattern order. This is how the
  EDZ pin list of 2904602 becomes the -102G1 box.

### 4.3 Part search, ranking and compatibility

**Normalisation.** `pn_norm(s)` upper-cases `s` and removes spaces, `-` and `_`, and every `.` and `/` that does not
stand between two digits, where it is part of the number:
- "SK 3110.000" becomes "SK3110.000";
- "5SY4 204-7" and "5SY4204-7" both become "5SY42047";
- "TB 2.5" and "TB 25" stay two numbers, as do "1/2" and "12".

The stored part number stays verbatim. Duplicate detection uses (manufacturer, `pn_norm`). The search reads
`pn_search(s)`, `pn_norm(s)` without any `.` or `/`, so that "SK3110000" finds "SK 3110.000".

**Index tables** (per user, rebuilt from libraries): the SQL schema `SCHEMA` of `crates/ew-library/src/index.rs`.
A part is a row of `part`, its words a row of the full-text table `part_text` (every language of its description),
its `pn_search` number a row of the trigram table `part_pn` (substring hits on numbers) and its template functions
rows of `part_fn`. Symbols, FnDefs and the other library items are rows of `item`, with their words in
`item_text`. A table of part properties (`Dec3` as a scaled integer) is specified; not built.

**Ranking.** Results are ordered by tier, then by score:
1. exact `pn_search` match;
2. `pn_search` prefix;
3. trigram match (queries of three or more characters; the trigram tokenizer cannot match shorter ones);
4. FTS5 `bm25` over `part_text`, with column weights in column order pn 10, type 6, manufacturer 3, aliases 3,
   descr 1, keywords 2, class_names 1: every word typed starts a word of the part;
5. a word typed stands inside a word ("button" in "Pushbutton"). Tiers 4 and 5 are one rule, `ew_mltext::found`, which
   the index, the search of the parts a project holds and Insert device ask.

Inside a tier, favourites and parts "used in this project" come first. Ties break by natural sort (`ew_natural`).

**What the part dialog searches and how it ranks.** A person types what a part is for ("sensor",
"normally open contact") as often as its words, and "sensor" found nothing while "normally open contact" ranked the
contactor first (its description names an auxiliary contact). The dialog searches what a part already carries; no
part gets new data and no list of synonyms is kept.
- *Its words:* the part number (tiers 1 to 3), and the type, the manufacturer, the description in every language and
  the keywords (tiers 4 and 5; a held copy's description in every language too). The keywords hold the part's data, so
  "motor 400" and "motor 400V" find the motor for 400 V, and "cable 2.5mm2" the cables of 2.5 mm². A row shows the
  description in one language, the window's, else English, else the first (`ew_derive::text_in`), never every language
  joined; the device browser and Properties' list of library parts show it in the project's language by the same
  order.
- *What it is for:* the window reads from the text the function categories and contact kinds it names. A category is
  named when every typed word starts one of its words, or (from four letters) stands inside one, its words being its
  `function-category-<key>` text in English and Dutch and its key split at its capitals ("sensor" names Position
  sensors, Pressure sensors, Temperature sensors and `FluidSensor`); a contact kind likewise by its
  `symbol-kind-<kind>` texts ("normally open contact", "maakcontact" name `no`). A part is for it when its own
  category's first level, or its main function's FnDef's first category level or contact kind, is one of them. Such a
  part is found in tier 4 when its words are not (or keeps its better tier).
- *Order:* the fit to the target's function (with one), the tier, then inside a tier the parts found by what they are
  for before those found by their words only, then held before not held, favourites and recent parts, the full-text
  score and the natural part number.
- *No row is chosen for the person:* the list opens and refreshes with no active row; a click or Down chooses one,
  Choose and Enter wait for it (Enter took a first row nobody had looked at).

**What fits** (FR-PRT-015, FR-DEV-033). When a part is chosen for a device, an offer fits when its template has a
function that its main function can become (the same FnDef, else the same first two category levels and contact
kind), with every connection point the device has wired (the pin of its function in the piece it takes: the + of a
supply is the +1 of a part with two; of a function that has a part's piece already, the pin of the name that part gives
it; [07-behaviour-libraries](07-behaviour-libraries.md) §3.3.1), and each such clamp
takes the wires on it: their effective cross-sections ([08](08-connections-terminals-cables.md) §4) lie in its
`csa_min` … `csa_max`. A clamp without a range takes any wire, and the offer says that its clamp sizes are not
given (its row's badge "clamp sizes not given", `PartOffer::clamps_unsized` from `ew_derive::fit_report`). An offer
that does not fit says why in one sentence, the first reason found in this order: its function, both kinds as the
function kinds' navigator names them ("A part of another kind: A1A2 coil, not 1P MCB"; without both definitions at
hand, "its function is not the device's"), a pin it lacks ("It has no pin 4; -101F1:4 is
wired"; several wired contacts and pins it cannot take are all named in the one sentence), a clamp's size ("Its clamp
2 takes 0.5 to 1.5 mm²; wire 102.1 is 2.5 mm²"). For several devices (a
strip's terminals without a part, a selection of several) an offer fits when it fits every one, each by its own main
function; where it does not,
its reason says for how many and names the first it does not fit ("Does not fit 3 of 12; -X1:4: Its clamp 1 takes
0.5 to 1.5 mm²; wire 7 is 2.5 mm²"); an offer that fits some of the devices only stands, and the dialog's right side
says so, and that Replace gives it to every one of them all the same ("It fits only some of them. Replace gives it to
all of them." with that reason, marked), never "It can stand there" over it. The
dialog lists the offers that fit, and the others on request, greyed, each
with its reason (§5.11); where the device has no function to fit yet, every part is offered, except that a cable, a
cabinet, its mounting plate and a blanking plate take parts of their own kind alone (`ew_derive::kind_misfit`, a cable
one with a core for each wire besides), and the line under the part chosen says which (`ew_derive::kind_stands`), never
that any part can stand there. The fit says what can
stand at the device on the schematic; what follows for the cabinet (a wider part on its rail, another way of
mounting) is no misfit: it is shown with the offer and made by the Replace (§5.11). The fit reads
the part itself (a library part's document, a held part's copy; `ew_derive::fit_report`) and the device's wires through
`wire_props_of`; nothing is stored.

### 4.4 Quality level derivation

`part_quality(part, profile)` takes the requirement profile of the part's category: an ordered list of levels, each
with field predicates such as `tech has ew:rated_current` or `mech.whd present`. It returns the highest level whose
predicates hold, together with the list of missing fields of the next level.

It is a cold query in projects and is materialised as `part.quality` in the library index. A profile change
re-indexes only the parts of that category.

### 4.5 Update-from-library classification

For each embedded copy `c` with a newer library version `n`:
1. If `sha256(c) = sha256(n)`, nothing changes.
2. Compute the record diff. Classify it as **major** if any of these hold:
   - a CP disappears, or an index changes its designation;
   - `fndef` or `category` changes;
   - a template function is added to or removed from a part in use;
   - a variable is removed from a macro in use.

   Otherwise classify it as minor or patch, whatever the declared semver says. A semver lower than the observed
   class is a library lint error (EW-LIB-007).
3. For major changes, propose a CP mapping: by index if the designation is unchanged, else by designation. A part's
   or a FnDef's CP left without a partner is then taken by its position (a renamed pin): only when the new version
   has as many CPs as the held one and every CP already paired stands at the same position in index order as before,
   so that each CP left over has one place to go, the k-th to the k-th. The update's outcome names, per device, the
   connected pins taken so ("-101G1: + is now +1, + is now +2"). A symbol's CPs are named by the FnDef CP they draw
   and are never taken by position. Every connected CP without a mapping blocks. The accepted mapping rewrites `cp_overrides` and the connection endpoints
   `Cp{function, idx}` of the affected functions (ADR-0004: CP identity is tied to `idx`).
4. Run the update on a fork: the copy file is replaced in place (same copy ID, §2.1), so referencing records change
   only where step 3 remaps them. Show `diff_model` (entities), `diff_query` (BOM, wires, xref texts) and the
   rendered pages that changed.

`classify_update` in `ew-commands` gives patch, minor or
major with the field diff: major by step 2's list (a CP gone or re-designated, a FnDef or category change, a template
function added or removed by FnDef reference, a macro variable removed), patch when only data that no derived structure
or geometry reads differs (`meta`, a part's manufacturer, numbers, description, technical data and free properties, a
symbol's name and keywords, every manufacturer member), else minor; the major rules apply whether or not the item is
in use. **`library.update`** `{copies, cp_maps?}` (`Bulk`, so always previewed) replaces held copies in place and maps
CPs by the explicit pairs, else by index with the same designation, else designation k-th to k-th, else by position
under step 3's rule (`position_pairs`; `part.edit_copy` pairs a corrected card's pins the same way); it rewrites
connection, potential, bond and channel endpoints and CP overrides, and refuses a connected CP left without a CP (an
overridden one does not block), a downgrade and a copy the project does not hold. `ew-api`'s `update_from_library`
plans it from a preview on a throwaway engine. It does not yet embed the new version's missing closure. **A part
whose new version draws a device otherwise** (its function's entry names another FnDef, a 1-pole breaker made
3-pole) does not map that function's CPs here: the normaliser `part_functions` draws the device as the part draws
it in the same step, its pins matched by their designations, by the one rule a replaced part follows ([07-place](07-place.md)
§5.11); here only a connected pin the new drawing lacks is refused, in these words, and `part.edit_copy` does the
same. The update carries the symbols that draw the new FnDef where the project holds none, and its card says which
devices are drawn anew and which stay as before and why.

### 4.6 Macro insertion pipeline

```mermaid
flowchart TB
  A["InsertMacro{macro, variant, at, orient, value_set, instance_id}"] --> B["Pick variant by page rep_type<br/>(refuse if none)"]
  B --> C["Apply value set: typed coercion per VarDef,<br/>formulas (rhai, pure) after literals, include flags"]
  C --> D["Remap ids: the set of v5(instance_id, local_id)<br/>in the order of the local ids,<br/>rewrite every reference inside the fragment"]
  D --> E["Rebind structure: PageRelative → target page,<br/>Code → node by (aspect, code) or alias, unknown → listed"]
  E --> F["Transform geometry by at + orient (§4.1),<br/>check fragment grid = page grid"]
  F --> G["Clear tag counters, embed library closure<br/>(one copy per library item, §2.1),<br/>remap channel bindings, MacroInstance record"]
  G --> H["Normalisers: online numbering, CP instantiation,<br/>autoconnect hints on open ends, junction clean-up"]
  H --> I["Validate (strict) → ghost preview with conflict list"]
  I -->|accept| J["Commit one transaction"]
```

**Determinism.** Value-set application is deterministic. The values are typed. Formulas run in sandboxed rhai with
no I/O and see only the other variables and the insertion context (`page.folio`, `instance.index`). The order is
the topological order of variable dependencies, and a cycle is a save-time error.

**Placeholder groups.** A `PlaceholderGroup` whose `include` variable is false is removed before the ID remap, with
every connection to it. Folio 206 uses this to omit the second module, and folios 204–206 to omit the field
devices that only folio 203 draws (§9.3).

`macro.insert` takes `orient` (default r0, left out of the log at r0) and turns the fragment about its anchor before the move: representations compose it, route vertices, junctions, page items and box outlines turn as points in whole grid steps, text and arc angles turn as directions, markers modulo 180°, and route ends follow their CPs. A page macro refuses a non-default orient at `/orient`. A record a `DeviceRef` variable names stays referenced, a child tag's counter stays when its parent comes along, and a module landing on an occupied slot lists the addresses it doubles in the conflict list.

### 4.7 Library index build

On start-up and on a watcher event:
1. Compare each library's manifest generation with the index.
2. For a changed library, diff the per-file SHA-256 of the manifest against the index's file table.
3. Re-parse only the changed shards and upsert their items in one SQLite transaction per library.
4. Rebuild the FTS rows of changed items.

A full rebuild is the same loop with an empty file table. The index stores `(library_id, generation)`, so a stale
index is detected, never trusted. The target is NFR-PERF-21.

The index is one SQLite FTS5 database per user in the
cache directory (rusqlite bundled), rebuilt by `ew lib index --rebuild`; search ranks by the specification's rank tiers
and tie-breaks, and `Session::part_search` marks the hits the project holds. The compiled-in libraries
are indexed under a pseudo path. IX-1 to IX-8 run in `crates/ew-library/tests/registry.rs`; the 500,000-part test IX-9
is `#[ignore]`d (not measured, the owner's rule).
