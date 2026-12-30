# Symbols, parts and macros: behaviour and library governance

A chapter of [Symbols, parts and macros](07-symbols-parts-macros.md), whose table says where each section lives.

---

## 3. Behaviour and rules

### 3.1 Embedding and the copy life cycle

**Embed closure.**
- `PlaceSymbol`, `AssignPart` and `InsertMacro` embed the item together with its `LibRef` closure: the symbol's
  FnDef, the part's accessories, template FnDefs, its pieces' and bus symbols, a cabinet's mounting plate and its
  manufacturer, and the macro's symbols and parts. Update from library embeds, with the new version, what that version
  names that the project lacks (an end plate a part now comes with), so that no part copy names a part the project
  does not hold.
- Within a project a `LibRef{library, item, version_req}` resolves to the embedded copy of `(library, item)`.
  If that copy's version does not satisfy `version_req`, the embedding command stops and proposes "update from
  library" instead of embedding a second copy silently (§2.1, keeping two versions).
- `library.embed` takes the copies themselves.
  `part.assign` carries the missing closure in its `copies` and embeds it in its own transaction, reusing a held copy
  of the same hash. The tables
  bootstrap and the parts import write one project-local manufacturer copy per manufacturer name, and part references
  name it with no `key` (a legacy `key` is still read). A part chosen in the part dialog is one
  `part.assign` that carries the closure; from the picker it is a `library.embed` before the placement, two undo steps.

**Unused copies stay until purged.**
- A copy whose last reference disappears is **not** deleted implicitly, so undo and basic-project palettes stay
  intact.
- `library.purge_unused` lists unreferenced, unpinned copies in a preview and removes them as one transaction; the
  release dialog offers it too ([05](05-project-format-and-persistence.md) §13.2).
- An info finding counts the unused copies.

**Where a part lives, and what a person may change.** A person needs to know three things of a part, and the
window says no more (§5.8). The same holds for a symbol.

1. **A part he makes is his.** It is saved to **My parts**, the writable library of the user tier (key
   `user-parts`; it holds his symbols and their function definitions beside his parts), and it is there in his next
   project. Parts asks nothing about where to keep it. The user tier is the configured one, else the settings folder's
   (a window run on a settings folder of its own keeps My parts there, as its drawings do); only where the window has
   neither is a new part a part of the open project, and its toast says so. **A part goes to My parts with the parts
   of his own that it names** (its mounting plate, what it comes with, a piece's symbol, its bus symbol): where such a
   part is only in this project, Save and Keep in my parts write it into My parts beside the part, in one write, its
   reference made My parts', and the toast names it by maker and number ("kept with Example EX-EP-1"); the project's
   uses of the copy move to the kept one, and every name the project's other parts and choices have for it, in the same
   step (`part.keep`'s `also`, `library.update`'s `keep`). A part of
   a library he cannot write that it names (a starter part) is named by reference and never copied. **One order for
   every Save, of one part or of several:** first the plan, nothing written; where the plan changes what is drawn
   or connected in the project, the one question, which names what is kept with the part (§5.4); then, on his Save
   or on the question's yes, one write of My parts and, in the same undo step, the project's update with the uses
   moved, the toast naming what was kept; the question's Cancel writes nothing anywhere. A part two of the parts saved together name is kept once. Where the project's step cannot follow
   a write of My parts (a closure that cannot be read), the write is taken back, and where that fails too the refusal
   names, by maker and number, what stands in My parts now. A part of My parts kept before what it names was kept with
   it (a reference into a project's own library) is still offered: its closure leaves that reference out, and its row
   and its sheet say what it names and no one holds, with the way (keep that part from the project that holds it, or
   name another).
2. **A project carries the parts it uses.** A project takes a part when a device uses it (the embed above), and a
   part he makes in Parts while it is open at that part's Save (rule 1), so it opens, prints and checks on a PC that
   has none of his parts. A part the project holds that no library the reader
   can read has is **only in this project** (the project's own, a copy from a library that is not on this
   computer, or a copy of a part taken out of My parts, which Keep brings back as the item it was): it is changed in place by `part.edit_copy`, any member, its library and item kept and its version one
   patch higher, so that all that names it has the change, and **Keep in my parts** writes it into My parts, with the
   parts only in this project that it names (rule 1), and moves every use of the project's copies to the kept ones,
   and every name the project's other parts and choices have for them (`part.keep`, one step), so that
   it is his here and in the next project. That is how parts travel to a second PC
   or a colleague: with the project, kept there with one click, one part or all of the project's. The project's own
   copy a part was kept from keeps its item and stays, named by nothing, until purged; it is no second part: while
   nothing uses it, Parts' list and
   every picker show the kept part once (`Session::not_offered`, the one rule of every list that offers parts). An
   Undo of the project's step cannot take a write of My parts back: the part is then one row, on the project's own
   copy and also in My parts, and Keep in my parts brings the project onto My parts' copy, naming what moves with it.
3. **A part that is not his is never changed.** A starter part, a community pack's and a library he cannot write
   are the same on every PC that has them, and that is what the lock protects: it is the one lock, and it says so.
   **Make my own from it** makes a new part of his with everything the other has, under a maker and a number he
   gives; where devices of the open project are the other part, Replace gives them his, what follows shown before
   it is done (§5.11; `part.assign` with `replace`). `part.edit_copy` refuses a starter part's copy in words. No
   command makes a second copy of a part to correct it; a project saved by an earlier program can hold one (a fork: its
   `meta` names what it was made from), which reads as a part only in that project, and the Libraries navigator still
   says what it was made from.

**Correcting a part of his own.** Saving a changed part of My parts writes the item's next version there and, in the
same step, brings the open project's copy to it by "update from library"; which of the two the sheet holds where they
differ is one rule ([07-place](07-place.md) §5.8). **Save is one step** (§5.4): the change he typed is the change he
asked for, so it is made at once and the toast names the devices that use the part; only where the update changes what is drawn or connected in the project (it is major by §4.5, or it draws a
box or a symbol anew), or where the two have one version and Save replaces a value the sheet does not show, does it ask first, naming what
changes. A person sees no version number to manage: the sheet says when the part was last changed. Another project that holds an older copy keeps it
until it is opened and he saves the part or updates it: the Libraries navigator says that the library has a newer
version, and Update… shows what would change before it is applied. Nothing in a project that is not open changes
unseen. A part only in the project is corrected in place, by the same rule.

**Update from library** (FR-SYM-016, FR-PRT-014, FR-MAC-010) is a `Cost::Bulk` command previewed on a fork. The
preview shows:
- the field diff per copy: the copy by its name, under it one line per thing that changes, a pin by its designation
  (its index only where it has none), a renamed pin once (not again as why the change is major); one rule for every
  member of a part: a value by its word in the part fields' declaration (`ew_derive::part_fields`) and its text as the
  Parts form shows it, a pin's value under the pin's name, a list's value by its column's word and its row, a
  technical value by its word or its key, and what no field declares, or what has no words, counted in one line ("2
  other values change too"), never by a member's path; a value that reads the same before and after (a maker by its
  name, a reference to another copy of it) is no change and is not listed, and what the pages draw anew is the drawing's
  line, not a reason why the change is major; that what is connected to a renamed pin stays connected is said once;
- the rendered before/after pages for symbols;
- the BOM and wire-list `diff_query`;
- every representation or device touched.

**The update is classified by semantic version, and the classification is checked, not trusted (§4.5):**

| Change | Example | Update behaviour |
|---|---|---|
| patch: graphics, texts, metadata, with CP and anchor offsets unchanged | the lamp symbol redrawn; a clamp range given to EW-GEN-TRM-1 | applies; pages re-render |
| minor: additive (new slot, arrangement, variant, section, accessory) or a moved anchor | the variant Blue added to a terminal | applies; a moved anchor lists every changed xref text in the preview |
| major: CP removed or re-indexed, FnDef changed, function template changed | a contactor's contact 13-14 renamed 23-24 | needs a CP mapping (by index, then designation, then a renamed pin by position, §4.5) in the preview; unmapped CPs with connections **block** the update until mapped or the connections are removed explicitly |

### 3.2 Symbol rules

1. **Grid.** CPs of native symbols lie on the native connection grid (ADR-0027, proposed 4 mm, not yet decided).
   Graphics use a 0.5 mm and text slots a 1 mm fine grid (ADR-0027 recommendation 1, FR-SYM-009). The editor
   refuses an off-grid CP at save (FR-SYM-009). A symbol is placeable only on pages
   of its own grid: QET-import symbols keep their 10 px grid (`7_937_500/3` nm) and stay on QET-grid pages until
   the page conversion of v1.x (FR-PAG-022).
2. **QET-grid edition of the starter set.** A project migrated from QET sits on the QET 10 px grid, and its
   QET-import symbols are exchanged for starter symbols on QET-grid pages. The starter set therefore ships a second, **generated**
   edition with `grid = QET 10 px`: every CP offset keeps its count of grid steps (`k·g` → `k·7_937_500/3` nm),
   graphics and slot positions scale by the same ratio and round to the nm, and text heights stay style-driven. The
   scaling is `v · 7_937_500 / 12_000_000` rounded with ties toward zero; 0.5 mm becomes 1.25 px, so the edition's
   graphics lie on no whole-pixel grid, and its lint requires instead that every graphic, slot and link-point
   coordinate equals the scaled value of its native twin, while every CP lies exactly on the QET 10 px grid. Its pens are QET px, not scaled house pens (§2.3). The
   edition has its own item IDs (key suffix `@qet10`), is linted like the native edition and is never drawn by hand (FR-SYM-030; ADR-0027 recommendation 8). The full 1.0 library gets no such edition.
3. **CP direction.** Every CP has a direction (N, E, S, W), which autoconnect and routing use. A CP must lie on the
   symbol outline or on a line end.
4. **Representation type.** A symbol has exactly one `rep_type`. Placement offers only the symbols of the function's
   FnDef whose `rep_type` the page type allows (FR-SYM-006).
5. **Anchor.** Every symbol declares its anchor policy explicitly; the drawing of a new symbol proposes `GraphicCentre`.
   Interruption points anchor at the arrow tip, the -201U1 bus port at its graphics ("3-B2"), the CPX power box at
   its left edge ("106-G3"). The xref cell comes from the anchor, never from the
   bounding box (D-14). The resolved anchor offset is snapped to the symbol's connection grid at save (ties toward
   the origin), because the integer cell lookup of [06](06-schematic-editor.md) §5.1 requires anchors on the grid.
6. **Text readability.** Text primitives and slots are never mirrored and never turned by the symbol's variant:
   turning or mirroring a placement leaves every text at the angle it has in the unturned symbol (owner,
   2026-11-15: "it should always remain upright"), made readable from the bottom or the right of the sheet
   ([06](06-schematic-editor.md) §2.5). The anchor moves with the symbol and the alignment is chosen as §4.1 decides
   for all eight variants, so the text stays on the same side of the symbol and of its connection point. Turned a
   quarter, a symbol's slot texts are placed anew round its body (§4.1).
7. **Exchange** (FR-SYM-022) maps CPs by `fn_cp`, then by designation. The preview lists unmapped CPs, and a CP that
   carries a connection must be mapped.
8. **Linkages** (FR-SYM-014) are derived lines between `link_points` of the functions related by a `DeviceLink`
   or by one device's actuator and contacts. A symbol without a link point gets its anchor as the fallback. A
   `SymbolDef` never draws a mechanical linkage in its graphics: pole to pole, pole to handle, actuator to contacts
   and actuator to process valve are all derived. A multi-pole symbol therefore declares a link
   point per pole and one for its actuator: `ew.iec.switch-2p-manual` declares `pole1`, `pole2` and `handle` at
   (11, 6) mm, and the derived chain runs pole1 → pole2 → handle. The one exception is the internal pole linkage
   of the MCB, which is part of the MCB graphic (0.13 mm, dashed 4:2).
9. **Licence.** Every symbol has an SPDX licence. Shipped symbols carry `CC-BY-SA-4.0 WITH
   KiCad-libraries-exception` if counsel confirms that the SPDX-listed exception covers control-cabinet projects
   and machine files, otherwise a project-specific exception (`AdditionRef-…`, SPDX 3.0 syntax, verify)
   (ADR-0024; [19](19-open-source-governance.md) LR-07). They carry no IEC description text (FR-SYM-019,
   NFR-LIC-07).
10. **Pole-count families (generated)**. One family source generates the
    concrete pole-count variants at content-build time; there is no run-time parameter and no new record kind.
    - *Source.* `content/families/<family>.json` declares the pole template (one pole's graphics, CPs and slots, and
      the pole pitch in connection-grid steps), the actuator and internal-linkage geometry, the pole counts to
      generate, the key pattern (`<base>-<n>p`, e.g. `ew.iec.switch-disconnector-4p`) and the FnDef template
      (`PassThrough{opens: true}` per pole, `ew:poles` = n, link points `pole1` … `pole<n>` and `handle`).
    - *Expansion.* `cargo xtask symbols-qet10` expands each family into ordinary SymbolDef and FnDef documents before
      sealing, then generates their `@qet10` twins as for every symbol (rule 2). The generated documents are committed;
      the lint regenerates them and fails on any difference, as for the `@qet10` edition.
    - *Items.* Each generated variant is an ordinary library item with its own key and item ID, linted like a
      hand-drawn item. Members of a family carry the keyword `family.<base>`, so pickers can group them.
    - *Existing keys.* The hand-drawn keys `ew.iec.mcb-1p`, `ew.iec.mcb-1pn` and `ew.iec.switch-2p-manual` stay
      hand-authored; a key moves into a family only when the generator reproduces its sealed document byte for byte
      (content hash).
    - *Unchanged.* ADR-0021 is unchanged: importers and `symbol-map.csv` rows reference concrete keys. FR-SYM-027
      (user-authored parametric families in the symbol editor, 1.x) is unchanged and may later reuse the source format.
    - *Trade-off.* The library holds one item per pole count (more items, more twins) in exchange for no schema change,
      no run-time geometry generation and unchanged import and placement paths.

### 3.3 Part assignment and selection rules

`AssignPart{device, part, variant, qty, mode: Keep | Align}` (FR-PRT-015, FR-DEV-015):

1. **Embed.** The part's closure is embedded, its accessories (§2.5) with it.
2. **Device with no functions yet** (part-first placement, IDEA-016). The template functions are created unplaced,
   with IDs `v5(device_id, template_index)` ([03](03-domain-model.md) §4.1; ADR-0004 amendment 2). The
   function matching the chosen symbol is placed (FR-DEV-017, FR-UI-017).
3. **Device with existing functions.** Each function takes a piece of its category and contact kind, and each of its
   points the pin of its function there (§3.3.1).
   - Each match sets `Function.def` to the template FnDef copy and drops CP overrides made redundant by the
     pattern.
   - Unmatched existing functions stay and are reported by FR-CHK-036 if they exceed the part's contacts.
   - Unmatched template functions are created unplaced.
   - The drawing stays: a representation keeps its symbol, with a pin map where the indices differ. How a device drawn
     or imported before its part takes one: [14-qet-content](14-qet-content.md) §4.18.
4. **Derived texts.** Part text slots (manufacturer, part number, type), technical data defaults and the
   description default refresh in the same commit (FR-DEV-016). The device's own `tech_data` wins over the part's.
5. **Quantity** is in the part's order unit: the sample's cable -101W1 uses EW-GEN-CBL-17 in metres. A cable's conductors are
   generated from the part's cable-core section (FR-CBL-004).
6. **Several part uses per device** are allowed (a valve terminal and its bus node). A device has parts of its own
   and **added parts**. A use without a number (`PartUse.added` absent) is one of the device's own; the device's own
   part (`Device::own_part`) is the first of them, wherever it stands, since the order of `parts` is the order of
   adding. An added part (an auxiliary block on a main switch, a second block on a contactor) is a use with a number
   `n ≥ 1`, unique in its device, the lowest free one when it is added; its functions are auxiliary functions that
   carry the same number (`Function.added`). Adding never changes the device's main function, its own part or its
   tag. A device holds at most one use without a number per part copy: the second use of a copy has a number, which
   the engine gives on every path that makes a use (EW-INV-027, [12](12-placement-pages.md) §2.3).
7. **Variant.** `part.assign` takes `variant`, a key the part holds (another is refused in words), and writes it
   into the part use's reference (`PartRef.variant`). Properties ▸ Parts ▸ Variant and the strip editor's Variant
   cell change it alone, with `fields.set` of the device's `parts`; the device keeps its functions and connections.
   A use that gets another part without `variant` keeps its key where that part holds it; where it does not, the
   step's message names the devices that lost theirs.
8. **Accessories.** Nothing is written on the device: its accessories are derived (§2.5). Replacing a part drops the
   device's accessory choices that the new part does not name, in the same step.

**Replacing a part** (FR-PRT-023) is `AssignPart` in mode `replace` over the devices it is about, one use named by
its part and its number (the row of the Parts row, the part a placement realises), or in mode `replace_everywhere`
over every device that uses the part, every use of it (Replace in this project…), with what follows shown in the
part dialog before the one Replace (§5.11).
**Every way of changing a device's part is this one change.** The dialog, a script's `part.assign` and a
`fields.set` of a device's `parts` (the strip editor's Part cell, a table's paste) pass the same normalisers, so
what follows does not depend on the way taken: the accessory choices that the new part does not name are dropped
(rule 8), and a placement that realised the replaced part use realises the one that took its place
([12](12-placement-pages.md) §3.5). **Configured
products** (FR-PRT-006) assign like parts; their components feed the component-mode BOM (FR-REP-005).

The command is **`part.assign`** `{devices, part,
copies?, mode?, from?, added?, qty?, on_rail?}` with `mode` `append` (the default, Add part…: the part added to the device with a
number, every entry of its template made an unplaced auxiliary function carrying it, none for a part without a template;
a device without a main function, made without a symbol, takes it as its own where it has no part of its own yet, and
as an added part with no function made where it has one, since no auxiliary function stands without a main), `replace_all` (the part becomes the
devices' only use, their own; the added parts that leave take their functions along where neither is drawn nor wired,
else the step is refused), `replace` with `from` (one use, named whole: the use of `from` with the added-part number
`added`, without `added` the device's own use of `from`, swapped with its quantity and its number kept, the device's
other uses of `from` left as they are; a device without that use is refused in words; without `from` the device's
own part, Choose part…: its own use swapped in its place, or one given to a device that has only added parts or
none, its added parts kept) or `replace_everywhere` with `from` (every use of `from` swapped, each keeping its
number); a replacement that would give a device a part as its own twice is refused in words naming the device by its
tag and the part (EW-INV-027: a use with a number may take the part the device holds as its own, `[P, P#1]`), and the
part dialog foresees it: such a part is listed among those that cannot stand there, with the reason ("-102F1 has it as
its own part already"); `take_off` (modes `replace` and `replace_everywhere`), the added parts `{device, added}` taken
off in the same step, as `replace_all` takes them, and refused whole where a drawn or wired function holds one (doc 07
§5.11, part 2 of what follows); and `on_rail`, what
a placement on a rail does where the new part is wider: `push` (the default: the items after it make room) or
`unplace` (the device leaves the rail and waits in Unplaced devices); it is Interactive below
50 devices and `Bulk` from 50. It carries the library documents it needs in `copies` and never reads a library, so it
replays without one; it embeds what the project lacks, reuses a held copy of the same hash and refuses a held copy of another version ("update
from library first"). A device's own part is its first use without a number (rule 6). The Parts row of Properties is not typed into: it opens the part
dialog (§5.11), whose Replace sends the `part.assign`. Rules 2 and 3's matching is not changed by the
command. A function made from a template records its entry index (`Function.template_entry`, an
optional member appended within 0.1 under ADR-0011 amendment 1). **One resolver** (`template_entry_of_function` in
`ew-schema`) says which entry a function follows, for the CP derivation, the normalisers, `library.update`, the place
catalogue and the invariants: a function with a number that a use of its device carries follows that use only (the
entry at its index where it names the FnDef, else that use's first entry naming it), so two identical blocks on one
device stay apart; any other function follows the device's own uses, at its index in the first whose template has
there an entry naming its FnDef, else the first entry naming it, as a file written before added parts reads. An entry whose `cps` list
as many pattern CPs as its FnDef has CPs pairs them by position, so each function keeps the FnDef's CP indices (a
symbol's `fn_cp`, the FnDef's internal links) and prints the pattern's designations. A part may therefore template
several functions of one FnDef: the generic relay and contactor template their contacts.

**A part whose type is not known**.
The drawing shows that a part belongs to a device and nobody knows which yet. The model's placeholder part serves:
a part copy numbered `TBD` (`PLACEHOLDER_PART_NUMBER`, `Part::is_placeholder`; FR-CHK-034). No new member and no new
record kind.
- *Command.* `part.placeholder {devices, description, mode?, from?, added?}` makes a project-local part copy numbered `TBD`
  with the person's words as its description, no manufacturer (its reference names the project library and no item)
  and the kind `terminal` when every device is a terminal, else `device`, and gives it to the devices as
  `part.assign` with that `mode`, `from` and `added` does, in one undo step. A project-local placeholder of the same kind and
  description is reused, so four grey terminals given "Grey terminal" in one step or in four share one copy. An empty
  description is refused in words.
- *Window.* In the part dialog (Properties ▸ Part ▸ Choose…, a strip's terminals without a part), Type not known yet…
  opens a field for what the part is and Use as placeholder (or Enter) gives it; the placeholder is a held part of the
  project from then on, so the dialog lists it among the project's parts for the next device. Type not known yet… is also in the Parts row's … menu beside Choose part… and in the command search (under
  placeholder, stand-in, not known, undecided, TBD: the glossary's Stand-in part), each opening the part dialog of the
  selection with the field open; Make variable in that menu says on hover that it is a macro's variable, not a stand-in
  part. New part… is in New station…'s split on the PLC tab and opens Parts with the kind of a station's card (§5.5).
- *What prints.* The parts list has its row: no manufacturer, part number TBD, the description, the count of its
  devices; the terminal diagram's Part column prints TBD.
- *The check.* The device has a part, so EW-CORE-041 is silent. EW-CORE-043 reports the placeholder as info online (a
  decision the person recorded, not a gap) and as an error in release mode, an open item that blocks release
  (FR-CHK-034). EW-CORE-042 does not ask a placeholder for a manufacturer.
- *Replaced in one step.* A real part chosen in the part dialog for a device that carries a placeholder replaces it on
  every device that carries it, every use of it (`part.assign` with mode `replace_everywhere`, `from` the
  placeholder, over its devices); a script
  sends that `part.assign`. The placeholder copy then has no user and stays in the project until it is purged.
- *Copied.* A copy of pages and a paste carry the part use as they carry any: the devices of the copy name the same
  placeholder.
- *Not built.* A placeholder of a cable sold by the metre (it is a piece); a placeholder offered from the library.

#### 3.3.1 How a point of a device gets its pin

**A point means a pin of its function; the part says what is printed there.** 11 of a change-over contact is its common
pin, whatever number a relay's maker prints at it. Before, the choice of a part paired the points with the part's printed
names: the wire at the common point 11 was listed at pin 1 of a relay that prints 9, 1 and 5, which is its normally
closed side, and a coil whose points stand in the file as A2, A1 was wired the wrong way round. Both are wrong documents
that no check sees.

**The one function,** in `ew-derive` beside the fit, which reads and writes nothing:

```rust
/// The piece of `part` each function takes, and where each of its points stands in it. `None`: no piece is left for it.
pub fn part_pins(functions: &[OwnFunction], part: &Part, def_of: &dyn Fn(&LibRef) -> Option<FnDef>)
    -> Vec<Option<TakenPiece>>;
/// A function of the device: the piece it has already, which no other takes, and per point its index, its own name (the
/// definition's, or a drawn box's pin) and the name it prints.
pub struct OwnFunction { pub main: bool, pub piece: Option<usize>, pub def: FnDef, pub points: Vec<(u16, String, String)> }
/// The entry, and per point the function's connection point there and the part's pin; `None`: the piece has no such pin.
/// `whole`: it takes the piece, which has a pin for every point.
pub struct TakenPiece { pub entry: usize, pub pins: Vec<(u16, Option<PartPin>)>, pub whole: bool }
pub type PartPin = (u16, Option<u16>);
```

1. **The piece.** A piece of its category and contact kind, each taken once: first every function gets the piece that
   prints what it prints, then the rest the first left; the main function before the others, those by ID.
2. **The pin.** The names of all its points together decide, by the first of these that tells every one of them:
   - a. they are pins of the piece's *function*: 11, 12, 14; A2, A1;
   - b. they are names the part prints there: 1, 3 of an octal relay; − and + of a lamp;
   - c. of a contact, they end in the last figures of the function's pins: 23, 24; 1, 2, 4.

   Where none tells them all, each point goes by itself: its name by a, then by b; the points left take the pins left,
   in the order of the file. `ew_schema::starter::pins_of(points, pins, printed, contact)` answers it, `printed` being
   what the piece prints at each of `pins`; the import and What it is…, which know no part, give none, and b then tells
   nothing.
3. **What is printed.** That pin's place in the piece (`TemplateFn::function_cps`) is the part's pin: its name, its clamp
   and what it gives. A piece that names no pins prints its function's names.
4. **A box without points of its own** (`ew.fn.blackbox`) has no pins but the part's, so its points go by the part's
   names, and by name alone: when a drawn box gets its first part, when another part replaces its part (its own or an
   added one), and when a part without pins gets them, in Parts or by an update (repeated names are paired in order,
   first to first; unwired pins the new part lacks leave the box and new pins are drawn after its last pin, as Save
   does; removing the part or choosing a placeholder without pins keeps the pin names on the box). A supply is no such
   box, though its contact kind is `black_box`: its definition has points, and rules 2 and 3 hold.
5. **No pin for a point.** Wired, the part cannot stand there, with that pin as the reason. Not wired, the function stays
   as it is and its piece is left free. A function for which no piece is left stays too: its wired points are looked up
   by name as before, and EW-CORE-045 counts a contact too many.

**A function that had a piece** of the part before is paired again by `pieces_after`, beside `part_pins`. Every route
asks it: the fit, the command that replaces or corrects a part, the symbols it brings, and the move of the wires.

- **Another part:** rules 1 and 2, each piece once. The main function chooses first, then the drawn or wired ones, then
  the rest, each in the old part's order. A contact is a main pole where its part prints contacts 1-2 and 3-4 (5-6 and
  7-8 too, with or without /L1 and /T1). A pole takes a pole first. An auxiliary contact that the old part numbered
  takes no pole, unless it prints the pole's pins.
- **The same part corrected:** each piece is paired by the pins they share, then by the same function, then by the same
  kind. Two pieces of different contact kinds pair only where they share a pin's name ([14](14-eplan-dxf-step.md)
  §5.2.3 rule 3), so an NC never becomes an NO.
- **No piece left:** the main function takes the new main entry. Any other takes none, never a piece by its index. One
  neither drawn nor wired goes. Any other keeps its symbol and the pins it printed, stored as names the program gave
  (`by_program`), and names no entry of the part, as a contact joined beyond the part's does. One line per device names
  the drawn ones, before the choice (What follows, Save's question, the Update card) and after it. A contact with a
  wire on it greys the part: "It has no free contact of the same kind for -K1:21-22, which is wired." Where a command
  gives the part all the same (several devices, a script), a contact of the device's own part with a wire on a pin that
  its new piece has not is left so too, and the piece stays free. A wired one that nothing draws has its own line: "-K1
  has a wire on 44, which K-2NO does not have. The wire stays on 44." A part without pieces, Remove part and Type not
  known yet leave the contacts so too, without a line. A piece no function takes gets an undrawn one.

**Why in this order.** What is drawn here has its function's names, so a holds for it always, and its symbol and its
part never cross. b is what is written on the device: a point the file calls 1 is the screw marked 1. Before,
`prints_alike` chose the piece *because* the names agree, and `stand` then paired the points without asking them: the
wire at 1 was listed at 3, and a lamp's + at its −. a, b and c hold for all points or for none, since a reading that
tells one point of two crosses the other: 3 alone read as 13 leaves 14 to the point 1.

| Its points, in the file's order | The part prints | By | The lists print | The step and EW-IMP-124 |
|---|---|---|---|---|
| contact 1, 3 | 1, 3 | b | 1, 3 | the drawing is kept; no finding |
| contact 96, 95 (NC); 18, 17 | 95, 96; 17, 18 | b | 96, 95; 18, 17 | the same |
| lamp −, + | +, − | b | −, + | the same |
| coil 14, 13; A2−, A1+ | 13, 14; A1+, A2− | b | 14, 13; A2−, A1+ | the same |
| breaker 2/T1, 1/L1 | 1/L1, 2/T1 | b | 2/T1, 1/L1 | the same |
| contact 14, 11 (NO) | 11, 14 | b | 14, 11 | the same |
| contact 1, 3 | 9, 5 | place | 9, 5 | "the lists print 9 and 5 for its 1 and 3"; the finding |
| contact 96, 95 (NC) | 11, 12 | place | 11, 12 | "… 11 and 12 for its 96 and 95"; the finding |
| coil +, A2 | A1, A2 | each by itself: A2 by a, + by place | A1, A2 | "… A1 for its +"; the finding |

In the cases further below every point has a name of its function: a holds, and they print what they say there. Where
only the place tells, the names say nothing of each other; the step says both, and What it is… sets the pins before the
part is chosen.

**The page and the lists print one name:** the part's, once a function has its piece; before, the function's or what the
file says. Both read `FunctionCps`; an import has no rule of its own. The numbers drawn in an imported element are its
drawing, not a pin name the program prints, and they stay ([14](14-qet-content.md) §4.18). Where the part prints others,
What follows says so, and Check project says it as long as it is so (EW-IMP-124, information), with Change symbol… as the
way out. The new symbol has its first pin at the top. Where the drawing has it below (A2 over A1), the wires
then cross in the symbol: EW-CORE-067 twice and EW-CORE-068, though every wire is at its pin. **Mirror top to bottom**
puts it right, and all three are gone. The finding's hint and its page in the book say so: "If the wires then cross in
the symbol, mirror it top to bottom."

**A name the program gave is not a person's name.** The second contact of a relay without a part gets 23/24
([03](03-devices-tags.md) §7, the default on attaching). It stays stored, with one optional member,
`CpOverride.by_program: bool`, as a text's place has one. Reckoning it at each reading was weighed and not taken: with
the first contact deleted, the wired second one would turn from 23/24 into 13/14 on the page and in every list; and an
older project, or a file that prints 13/14 twice, would print other pins only by being opened. An older build keeps the
member and prints the same.

- `name_pins` alone writes the mark, and reads a marked name as none, so it may name the pin again. A name typed in
  Properties, by Rename connection point… or by a script has no mark, and Reset takes the mark with the name.
- **When a function gets another piece** (its first part, or a part that replaces its part; a new version of its part is
  none) its marked names go, and `name_pins` is asked again for what still doubles: a contact beyond the part's, an
  added block. A contact left without a piece keeps its names.
- **A typed name stays,** on its pin. Where the part prints another there, the step says it, in What follows and in the
  toast: "-1K1 keeps the pin names you gave: 33 and 34, where K-2NO prints 43 and 44." Properties ▸ Connection points
  shows it as overridden, with Reset. No finding: a name typed over the part's is a person's right ("1 / L1").
- **Never two alike without a word.** Placed, joined or added, an arriving contact is named by `name_pins`; two that
  still print the same pins, as after a typed name, are EW-CORE-045's.

| Place today | Becomes |
|---|---|
| `take_entries`, `take_entry` (`part_functions`): their own choice of the piece; points paired with the part's printed names; every `black_box` definition left out | ask `part_pins`, with the names from before the step; only rule 4's box keeps its definition; the marked names go, then `name_pins` for the functions left |
| `part_functions` on a replaced part: a contact beyond the old part's never gets a piece of the new one | after the followers, such a contact (one whose piece another function has) takes a piece left, by `part_pins`; a piece no function has gets an undrawn one |
| `part_functions` on a replaced part: a marked name stays on its pin | goes, by the rule above; a typed one follows its pin as before |
| `pin_of` (`part_fit`): the printed name, else any piece whose function names it so | goes. A function without a piece asks `part_pins`, and its clamp is that piece's; one that has a piece is looked up by the name its part gives the pin (`base_cp_designation`), so that a rename never blocks |
| `stand` (`part_pins`): asks `pins_of` with the function's names alone | gives it what the piece prints too, from `ends` |
| `starter::paired` (`filled`), What it is…, the symbol map | stay, without `printed`: they say which pin of the *function* a point is. A mapped element has the starter's own function, so `part_pins` gives it the same pins as the table |
| `name_pins` from `device.place`, Join device… (both ways), Add part… and a piece placed onto a device | the same call, its names marked |
| `cp_designation_command` (Properties, Rename connection point…) | writes no mark, and clears one |
| `drawn_change` (`part_replace`): "The pages draw -K1 anew" of an imported element that keeps its drawing | says that the pages keep it; where the part prints other pins, the line of the first case below |
| The Devices tree names a contact by its definition (`function_kind_or_key`) | by the pins it prints (`FunctionCps`) |

| What a person does | The window says |
|---|---|
| Import a change-over 11/12/14, a wire at each; choose his own relay that prints 9/1/5 | wires at 9, 1 and 5: 11 is 9. "-K1 keeps the drawing it came with; the lists print 9, 1 and 5 for its 11, 12 and 14." |
| The same with a `symbol-map.csv`, or drawn here | the same pins; drawn here, the page prints 9, 1 and 5 too |
| A coil whose points stand in the file as A2, A1; a part with 13/14 | the wire at A2 is at 14, the one at A1 at 13 |
| A lamp, points X2, X1; a part with + and - | X1 is +, X2 is - |
| Draw a relay here and place two contacts onto it | 13/14 and 23/24 |
| Then choose a relay with 13/14 and 43/44, the contacts wired or not | it can stand; the second prints 43/44 on the page and in the lists, its wires with it |
| The same with 11/14 and 21/24 | 11/14 and 21/24 |
| The same with one contact, 13/14 | it can stand; the second stays 23/24, and EW-CORE-045 says that the relay has too few |
| Then replace that relay by the one with 13/14 and 43/44 | the second takes 43/44 |
| Contacts drawn at 13/14 and 43/44 of a relay with two NO and two NC; a relay with 13/14 and 43/44 alone, or with 13/14 and 23/24 | they keep their numbers where the new part has them, else they take the two it has |
| An NC drawn; a part with no NC contact | "-K1 is drawn with 21-22 at 104-B3, which K-2NO does not have. The symbol keeps its old pin names." |
| A contact neither drawn nor wired that the new part lacks (in another part, or taken out in Parts) | it goes |
| Remove part, or Type not known yet | each contact keeps its numbers, without a line |
| He typed 33/34 at the second, then the relay with 13/14 and 43/44 | it can stand; 33/34 stays, and the step says what the relay prints there |
| Join device… for a contact, then a part | as a placed one |
| Join device… for an auxiliary block with its part, 13/14, onto a contactor with 13/14 | 23/24, as before; its block replaced by one with 53/54, it prints 53/54 |
| A supply with one + and one -, drawn here or imported, wired; choose EW-GEN-PSU-1 | it can stand; the lists print +1 and -1 for both, and so does the page of the one drawn here |

**An older project** has names without the mark, by Join device… or Add part…. Nothing in the file tells them from typed
ones, so they read as a person's: opening changes nothing. When such a device gets a part, the part can stand, the names
stay, and the step says which and what the part prints; Reset gives the part's.

**Which conductor a pin carries** is the definition's word, and few say it: [07-concepts](07-concepts.md) §2.4.

**Left out:** reading A2− as A2 or 2/T1 as 2 where the part prints A2 or 2 (by place, and said); a new command; a check
rule for typed names; a step on open that guesses whose a name is; part numbers printed into an imported drawing (change
the symbol for that); a part in another's place at pins of other names, refused as before
([07-algorithms](07-algorithms.md) §4.3).

### 3.4 What a part lacks

**A part knows what it lacks, and every feature says it the same way.** What is lacking is **derived, never
stored** (FR-PRT-021), from the one declaration of a part's fields (§2.5): each field names the features that read
it, and for each what the feature does without the datum.

| Without the datum, the feature | Example | Shown as |
|---|---|---|
| **cannot use the part** | an enclosure without a width and a height cannot be chosen for a layout; a rail without a profile cannot be drawn | a warning at the field and under Ready for; the feature's own refusal or finding in the same words |
| **passes the part by** | a pin without a clamp range is skipped by the check that a wire fits its clamp; a cable without an outer diameter gets no gland proposed; a part without a width is "width missing" on the assembly list | a warning at the field and under Ready for; the check or the list says once which parts it passed by |
| **takes a default** | a duct without an inner size is filled as 85 % of its outer size; a pin without Wired at is wired on the side its symbol draws it | a note at the field and under Ready for, which names the default; the part does not count as lacking |
| **only prints it** | a description, a colour | nothing while it is empty |

A warning and a note differ in what a person must do: a warning names a paper or a check that is poorer until the
datum is given, and it marks the part in every list (the dot, the filter Incomplete); a note says what the
program assumes, and a part with notes alone is complete (§5.7).

**One list, three readers.**

- *The place* shows what the open part lacks at each field, in the contents list and under Ready for (§5.7), with
  what the datum is for, and the list's filter Incomplete finds such parts.
- *A feature* asks the declaration instead of testing a part's members itself: the Enclosure… offer, the rail and
  the duct tools, the placement on a layout, the treatment of a wire end, the choice of a ferrule, a marker and a
  gland, the hole table. Its refusal or its finding is the declared sentence with its arguments (the part, its
  devices, the fields lacking), so a finding in Messages and the line under the field read alike.
- *An outcome* made that way carries the part and the field as facts (`PartLack`), and the window offers **Edit
  part…** on it, which opens Parts at the field (§5.2).

A sentence is one text with arguments: the part's word for its kind, and the fields lacking as a list of their
words, joined by the reader's language ("This cabinet cannot be chosen for a layout until it has a width and a
height"). One reader named by several fields says its sentence once.

**A field nothing reads is not asked for.** The declaration refuses a field without a reader; a member of the
record that no feature reads is declared as stored and not asked for, with the reason, and the sheet shows a value
it holds under About ▸ Also stored (a maker's file may have brought one). A datum is asked for from the day
something reads it.

**Confidence.** A section marked `unverified` or `test` (§2.5) is not lacking: its findings carry the marker of
non-verified part data, and the release report lists it (FR-PRT-031).

### 3.5 Macro creation and insertion rules

**Save as macro** (FR-MAC-001, FR-MAC-002):
- The selection is copied into a fragment with local IDs, together with its embedded closure and its structure
  references.
- **Structure.** References equal to the page's function and location become `PageRelative`, so the macro rebinds
  wherever it is inserted (FR-MAC-003). The page's function and location are its own or its section's
  (`page_assignment`, [03](03-project-pages.md) §5): a device whose own slot names the node its page's section gives
  carries no node, and a page macro's pages carry their section's nodes as their own, found by path at the target and
  trimmed against its section there.
- **Tags.** Frozen tags are cleared (S51 becomes a derived tag), unless the user marks a device "keep tag"; a kept
  tag makes every insertion a tag conflict, and EW-LIB-012 warns about it in shared libraries.
- **Open ends.** Connections to objects outside the selection are dropped; their CPs become the macro's open ends.
- **Insertion point.** The user picks it; it is snapped to the macro's grid.

A page macro's pages named by folio (`macros.save {pages}`) need no selection and no marked page,
and without a kind they make a page macro. A copy of pages ([06](06-schematic-editor.md) §3.6) starts from the same
fragment of the pages, widened by the cables, bonds and connections a second installation keeps together; the page
macro itself does not carry them. A page macro's records keep their positions as the pages held them, a symbol off
the grid too (it was refused as off the grid, though nothing moves it).

**Variables are created by picking.**
1. Select an object property in the property grid.
2. Choose "make variable".
3. Name it, then fill value sets in a table. CSV import and export of that table arrive at 1.0 (FR-MAC-014).

**`InsertMacro{macro, variant, at, orient, value_set | values, instance_id}`** is the pipeline of §4.6:
- one undoable transaction after a ghost preview (FR-MAC-005);
- `instance_id` is minted by the caller, so replaying from the journal reproduces the same IDs;
- page macros propose folios after the target page (FR-MAC-002, [06](06-schematic-editor.md) §5.6).

**Conflicts listed before commit:**
- duplicate frozen tags, and interruption-point names that would pair with existing points;
- PLC addresses already in use: manual ones, and derived ones that collide because a value set puts a module on
  an occupied slot of the same station. Inserting the folio-203 typical a second time with value set 1 doubles
  slots 1 and 2 and lists the eight bound addresses Q0.1, Q0.3 … Q1.7 (FR-MAC-005);
- duplicate process tags (exact duplicates at MVP; EW-PRC-001 with its scheme check from 1.0);
- occupied CPs under autoconnect;
- a macro grid that differs from the page grid (refused);
- a `rep_type` that is illegal on the page (refused).

### 3.6 Imports into libraries

All importers are pure functions from bytes to `ew-schema` records (FR-IMP-001). **In the window an import is a
door into Parts** (§5.9), not a place of its own: Import… on the Parts screen takes a file and goes on by what it
is, and File ▸ Import… goes on to it for a file of parts. What a file brings stands in the Parts list as a set,
unsaved, each row with what it is to what he has (new, changed, the same, refused with its reason) and with what it
lacks; Save writes the set into My parts (§3.1), and a project takes a part when a device uses it.

| Source | Door | Mapping | Rules |
|---|---|---|---|
| A table of parts, CSV or XLSX | Import… in Parts | the column map: each column of the file to a declared field of a part (§2.5), chosen by the field's word; saved per source and read again for that source's next table | dedupe on (manufacturer, normalised part number); every row new, changed, the same, duplicate or refused with its line (FR-PRT-016) |
| EPLAN parts, EDZ (7-Zip or ZIP) or parts XML | Import… in Parts | `*.part.xml`: `P_ARTICLE_PARTNR`, `_MANUFACTURER`, `_ORDERNR`, `_TYPENR`, `_DESCR1/2` (`de_DE@…;en_US@…;` → `MlText`, FR-I18N-008); `<functiontemplate>` pins (`connectionDesignation`, `connectiondescription`, `terminalNr`, `functiondefinition`) → the pins and what the part is drawn as, through the `functiondefcategory/group/id` mapping table (a part without templates: the functions of its schematic macro; a tube or a fitting by its product group, [14](14-eplan-dxf-step.md) §5.2.1); sizes; free properties; `partsmanagement` with variants and accessory lists (FR-IMP-025/027/028) | the **terms notice** before the first EDZ import of a session (FR-IMP-026); `.ema` geometry never reproduced; `.e3d` ignored; pictures stored only in the user library; source file hash and import date recorded |
| An outline drawing, DXF | Import outline… on the open part's front | the drawing's lines and the boundaries of its filled areas as the part's front outline, in millimetres (FR-IMP-035) | replaces the part's outline; Remove takes it out; an Import report under the outline's line says what was left out; the same reader as the command line's |
| A symbol file: a QElectroTech element, an EPLAN symbol file, a DXF block | Import… in Parts, on the Symbols shelf | a drawing with its import report; connection points snap to the connection grid (FR-IMP-034) | an EPLAN drawing is saved only once its review is acknowledged |
| QET project elements | the QElectroTech project import | `.elmt` definitions embedded in a `.qet` become symbols in the project's "QET import" library, on their native grid with source element name and UUID (FR-SYM-018, FR-IMP-008) | never leaves the project unless the user makes his own from it; keeps QET's element-origin anchor so imported xrefs equal QET's; the library's `library_id` is the project ID and its key `qet-import` ([05](05-project-format-and-persistence.md) §13.2) |
| A QET element collection | `ew lib import qet-elements <library> <dir>` | the `.elmt` files below a folder become symbols and function definitions of a writable library, `meta.licence = LicenseRef-QET-elements`, the flag `foreign_terms`, the source path in `meta.sources`, the folder's `ELEMENTS.LICENSE` named by its SHA-256 (FR-SYM-029) | QET's terms allow use in diagrams freely and redistribution under CC-BY 3.0 with a no-ML-training clause ([oss-landscape](../research/oss-landscape.md) §2.6). They are incompatible with EW's CC-BY-SA-4.0 packs, so such items are never bundled, never merged into an EW pack and never used for model training (NFR-LIC-06) |
| `symbol-map.csv` | the QElectroTech project import | QET element UUID or path → EW symbol key and CP map; generalises the pneumatic table of FR-IMP-018 | used by the symbol exchange (FR-SYM-022) |
| BMEcat 2005, ETIM xChange | specified, not built | product identification, ETIM or ECLASS feature blocks, order and price details (element names to verify against the specification) | FR-PRT-020 |

**Part documents in libraries.** A part holds its documents in `Part.documents` (title, `DocumentKind`, and either a content-addressed file `AssetRef` or a web address starting with `http://` or `https://`) and remembers files taken from a maker's archive in `Part.as_read.documents`. Document files stay in the library under `assets/<sha256>.pdf|png|jpg` (64 MiB limit for PDF, 16 MiB for PNG and JPEG, checked by content through `ew_schema::sniff`), while a project copy keeps only the reference. `Registry::write_with_files` validates files and web addresses before locking, writes files before the shards and `library.json`, copies missing referenced files from any installed library when a part travels via `Registry::write`, and drops a file after commit once no record line in that library mentions its hash; because `Part.as_read.documents` keeps the hash of a file taken from a maker's archive on the part line, a document removed from an imported part stays on disk until the part itself is deleted. `Registry::document` checks the manifest hash, file bytes and sniffed content on every read, falling back to the next installed library when an earlier one cannot be read. Read-only libraries refuse writes.

**The table's columns are the declared fields.** A column of a table goes to a field of §2.5's declaration: every
field that is one value (the identity, a size, how it mounts, a kind's own data, a named technical value) and, by a
name he gives, any other technical value or free property. The window offers the fields by their words under their
groups; a field that is the same datum in several kinds (Width, Height, Depth) is offered once and goes to the field
of that word the row's kind has. A column no field keeps is not imported, and the mapping says so beside it. **A
filled cell the row's part does not hold is said, never dropped.** A table made for several kinds of part has cells
that are empty by nature, and an empty cell is no cell; a filled one whose field the row's kind has not (a PLC column
on a part that is no PLC part, a depth on a wire, a cable's cores on a device) or that another column of the row
fills as well comes in without it, and the row says so in What was read and in the import's report (EW-IMP-004, a
warning): the column as the file names it, the value as typed, and why. Where several columns go to one field the
later one wins and is the only one typed, so a cell that is left out can never refuse its row, and columns that give
one value lose nothing and say nothing. Only the window's reader has this to say:
it types the cells into a sheet; the command line's reader takes the plain members, which every kind has, and refuses
a map that names another, and an EPLAN parts file has no cells. The
session hands the importer its columns with each one's kind of value, so the importer holds no list of a part's
members. What a table cannot say (a part's pins and what it is drawn as, its clamps per pin, its holes) is entered
on the part's sheet, and the set's dot says which parts still lack it; or it is taken from a part like it: a column
mapped to **Like** names a part by its number, whoever makes it, and a new row starts as that part and takes its own
columns over it; where several makers have the number, the row is refused, names them, and asks for the maker before
the number.
A row over a held part lays its values over it and leaves its pieces and pins as they are, by the window and by the
command line alike ([14](14-eplan-dxf-step.md) §5.2.3 rule 10).

**The table reader** is `ew-import-catalog`: the column map (`member ← header`, saved as TOML per source key), a
CSV reader (UTF-8 with or without a BOM, comma or semicolon, RFC 4180 quoting), an own bounded
XLSX reader (rows, header and separator as [14](14-eplan-dxf-step.md) §5.4), and rows into part copies with item IDs `v5(lineage(catalog, library), parts|<maker key>|<pn_norm>)`,
deduplicated on manufacturer and normalised part number, so reading the same table again changes its parts in
place. 0.5.0 made those IDs from the number without its dots and slashes: where the ID of a number holds such a part
of another number, the name and `meta.key` end in `|`. Manufacturers resolve through the libraries' master list (every tier's, the starter parts' "Generic"
included) by the one function that also gives a part saved on its sheet, or kept, its maker
(`ew_import_catalog::maker_in`): the library's own record of that key or name, else a copy of the record another
library has, else a new one; so a maker is one item of My parts whichever way it came in, and where an earlier version
left two records of one name, the first is the maker and the parts under both are found as his. In a table an alias is
read too, an alias reported EW-IMP-007, an unknown name EW-IMP-005, "A / B" split into two flagged candidates,
unmapped columns EW-IMP-004. A map's member is a declared field by its path (`Member::Field`), a description per
language, a technical value, a free property or Like; the reader reads the identity's plain members itself, and in
the window hands each row's texts to the session, which types them into the sheet of the part the row lays over (My
parts' part of that maker and number, else the part Like names, else a new part of its kind), so a text is read and
refused as the sheet reads it. A column without a saved map is pre-filled with the field its header names by the
field's word in any shipped language or by its member's name, whatever the window's language ("Maker" and
"Fabrikant" both name the maker): the fields' words are the one table of names. A word that a released version wrote
otherwise, of a field, of its group or of a choice, keeps that name as its text's `.was`, so that a table or a script
from then reads as before. A field whose
data sheets have another common word for it ("Weight" for Mass, "Packaging unit" for Order increment) declares that
word too (`PartField::sheet_words`): it names the field in a header, and the field's label says it under the pointer
("On a data sheet also: Weight"); the field keeps the trade's word, not one maker's. A map is refused when it is made if
it names a field no part has, or one a part has that no column fills, as a value shown and derived
(`mech.rail_offset`). A map read from its file, saved before such a field was refused, is read without that field: its
column is not imported, and a toast in the window or a warning on the command line says what was left out. A value of
a part held already that its sheet does not let a person change is refused at its row as staying as it is, never as a
field the sheet lacks. The command line's reader takes the plain members only. **Export as a table…** in Parts writes
the selected parts with the same columns, so a table exported and read back unchanged brings every row as the same
(§5.9).

**The command line** reads the same sources into a library or a project: `ew lib import parts` and `ew import
edz|parts-xml --library` write a library and refuse changed content under a held version unless `--bump`, taking a
stale lock over only with `--take-over`; `ew import parts --map` embeds a table's parts in a project with
project-local manufacturer copies; `ew import edz --project` previews the update of a project's part copy from a
file (14 §5.2). The tables of a project's bootstrap have their own `parts.csv` with columns of their own
([14](14-interop.md)); a table with exactly those headers is read by that reader in the window too.

**EDZ and parts XML** are read by `ew-import-eplan` into part drafts and placed by `ew-import-catalog`'s one placer
(the dedupe on manufacturer and `pn_norm`); the pins, descriptions, sizes, free properties and provenance are read,
accessories and further variants kept beside the part, the picture and the drilling positions reported (14 §5.2).

**The EDZ terms notice reads, in substance:**
- files from the EPLAN Data Portal may be subject to terms that restrict their use to EPLAN products;
- EW imports only factual part data from files the user obtained;
- the user is responsible for complying with those terms.

The notice is shown once per session and logged in the import report. The network sandbox job asserts that an EDZ
import opens no connection (NFR-PRIV-01).

**Import dates are command parameters.** The UI fills `as_of` with today's date. This keeps commands deterministic
and replayable, and entities carry no writer timestamps (ARCH §7.3).

### 3.7 Distributor connectors (bring your own key)

Prices, stock and datasheet links from distributors come only through **connector plugins** (WASM, v1.x,
FR-EXT-019). Examples: Mouser, DigiKey, Nexar/Octopart, Farnell.

**Rules:**
- **Capabilities.** A connector holds a network capability granted at install time (NFR-SEC-07) and the user's own
  credentials (an API key, or an OAuth2 token for DigiKey, [interop-formats](../research/interop-formats.md) §9),
  kept in the OS credential store and read through the host capability `secret-get(name)`, which is granted per
  plugin at install and never readable by other plugins (ADR-0020 amendment 4; 1.x, before the first connector).
- **When it runs.** Only on an explicit action ("fetch prices for this BOM"), as NFR-PRIV-01 requires.
- **Where results go.** Results land in the user library's L4 section, with `source = connector id` and `as_of`, and
  are cached no longer than the provider's terms allow.
- **What never happens.** Results are never written into company or community libraries automatically, never
  shipped, and never fetched in the background.
- **Projects.** A project sees prices only through an explicit "update from library".

### 3.8 Licence and provenance rules

| Content | Licence | Shipped by EW |
|---|---|---|
| EW-drawn symbols, frames, forms, macros | CC-BY-SA-4.0 with the design exception | yes |
| Project-authored part data (starter catalogue facts), examples | CC0-1.0 | yes |
| Manufacturer packs | the vendor's explicit redistribution licence, per record | only with that licence |
| ETIM model (English) | `ODC-By-1.0`, with attribution | yes, as a data pack |
| ECLASS dictionary, IEC 60617 database, QET element collection, EDZ/Data Portal content, vendor STEP/DXF/images | — | **never** (NFR-LIC-06) |
| Converted QET elements, EDZ imports | the source's terms (QET: CC-BY 3.0 plus no-ML clause; EDZ: Data Portal terms) | stay in user or company libraries |

**The design exception** (KiCad's text if counsel confirms it fits, ADR-0024; see [19](19-open-source-governance.md))
waives Article 3 of CC-BY-SA-4.0 (attribution and ShareAlike) for designs, drawings, PDFs, reports, machine files
and projects that use or embed library items. NFR-LIC-09 states the same for EW outputs. Redistributing the
library itself, modified or not, stays under CC-BY-SA-4.0.

Every shipped record carries a
licence and a source: `ew-library`'s test `content_audit` reads every library document under `content/` and every copy
under `fixtures/sample/sample.ew/lib/` as bytes and fails, naming the file and the item, on a missing or empty
`meta.licence`, a licence other than its kind's row above (the record's, not its file's), or an empty `meta.sources`;
under `content/` the file's row in `ci/licence-map.toml` must allow it too. The CSV bootstrap (`ew import csv`) writes
`CC0-1.0` on its part and manufacturer copies; a user's `ew import parts` writes none, the licence being the user's to state.
`content/README.md` lists each shipped content set (folder, kind, licence, source, `verified`, the package that made
it), which the test keeps complete: RC-07's evidence.

---

## 6. Library governance and the community library

### 6.1 Repositories and roles

The community library lives in its own repositories, separate from the application, with independent releases:

| Repository | Content | Licence (REUSE) |
|---|---|---|
| `elektrawatt-symbols` | `ew-iec60617` and `ew-iso1219` packs, FnDefs, frames and forms | CC-BY-SA-4.0 with the design exception |
| `elektrawatt-parts` | manufacturer master, starter catalogue, community part packs per manufacturer | CC0-1.0 for project-authored facts; vendor licence per record for vendor packs |
| `elektrawatt-macros` | typicals (motor starter, PSU block, valve module) and basic-project examples | CC-BY-SA-4.0 with the design exception |

**Roles:**
- **Library maintainers** (P6) have merge rights per pack.
- **Symbol and FnDef logic changes** need two reviewers, one of them a maintainer. A FnDef change alters nets and
  checks.
- **Cosmetic and part-data changes** need one reviewer.
- Contributions come under the DCO, with no CLA (NFR-LIC-03).

### 6.2 Contribution review

```mermaid
flowchart LR
  PR["Pull request<br/>(DCO signed)"] --> L["ew lib lint<br/>(EW-LIB-001 … 012)"]
  L --> R["ew lib render: PNG of every changed symbol<br/>in 8 variants + macro thumbnails (CPU renderer)"]
  R --> D["Data diff: changed fields, derived quality level,<br/>semver class vs declared (§4.5)"]
  D --> P["Provenance gate: source per record,<br/>licence per record, no forbidden content"]
  P --> H["Human review: previews posted to the PR,<br/>2 reviewers for FnDef or CP changes"]
  H --> M["Merge → ew lib pack: release<br/>(semver, manifest, SHA-256)"]
```

**Library lint rules.** These are the EW-LIB rules of [15](15-checks-revisions-collaboration.md) §4.11, which
registers them like every rule (codes, Fluent messages, rule pages). They run only in the library linter (`ew lib
lint`, this pipeline and `ew lib pack`), never in a project scheme:

| ID | Rule | Severity |
|---|---|---|
| EW-LIB-001 | CP off the symbol's connection grid (`SymbolDef.grid`); CP index not unique; CP not on outline or line end | error |
| EW-LIB-002 | Anchor policy missing; anchor outside the symbol's graphics or not on the connection grid | error |
| EW-LIB-003 | Required text slots missing for the category (tag; CP designations for multi-CP symbols) | error |
| EW-LIB-004 | `fn_cp` not in the FnDef; FnDef CP not drawn by any multi-line symbol | error / warning |
| EW-LIB-005 | Licence or source missing; licence not in the pack's allowlist; item flagged `foreign_terms` | error |
| EW-LIB-006 | IEC description text or QET element copied (geometry fingerprint matches a QET collection element) | error |
| EW-LIB-007 | Declared semver lower than the observed change class; content changed under an already published version | error |
| EW-LIB-008 | Part below "basic"; manufacturer not in the master; duplicate (manufacturer, `pn_norm`) | error |
| EW-LIB-009 | Rating or unit inside the description ("10A C", "50hz") (D-18, D-35) | warning |
| EW-LIB-010 | CP-pattern designations that differ from the template FnDef's only in spelling ("Out1" vs "Out 1"); template CP index not in the pattern | warning / error |
| EW-LIB-011 | Image, STEP or DXF asset without an explicit redistribution licence | error |
| EW-LIB-012 | Macro fragment with dangling references or a grid different from its declared grid (error); frozen tags kept with "keep tag" (warning) | error / warning |

**The QET fingerprint check (EW-LIB-006).** CI computes normalised geometry fingerprints of the public QET element
collection at build time, for comparison only, and never stores or ships them. A contributed symbol whose
fingerprint matches is rejected. This enforces "draw our own" ([standards](../research/standards.md) §4, §14)
without relying on reviewer memory. Comparing against the collection is use, not redistribution, and the
fingerprints never feed model training (QET's element licence, [oss-landscape](../research/oss-landscape.md) §2.6).

**Packs.** Packs are released with semver. A release note lists the major changes, so that projects can see in
advance which updates need a mapping. An installed pack is verified against its manifest hashes. Signed packs follow
the plugin-signing infrastructure in 1.x.

### 6.3 Shipped content plan

| Release | Symbols | Parts | Macros |
|---|---|---|---|
| MVP | starter set of about 40 symbols for the reference set (FR-SYM-007, §9.1) on the native grid, plus its generated QET 10 px edition (§3.2 rule 2); pole-count variants generated from family sources (§3.2 rule 10) | manufacturer master; starter catalogue with every part of the reference set as CC0 facts, sections flagged by confidence; `TEST-*` parts marked test | PSU block (folio 102), heater/thermostat/lamp group (folio 101), valve module and valve-manifold page (folios 203–206) |
| 1.0 | full IEC 60617-style control-cabinet set and ISO 1219 set (FR-SYM-008), linted in CI (FR-SYM-020) | ETIM data pack; first manufacturer pack under an explicit licence (B10, IDEA-091) | motor starter, contactor/relay, PLC I/O typicals with representation variants |
| 1.x | user-authored parametric families in the symbol editor (FR-SYM-027) | community packs (FR-PRT-030), BMEcat imports (FR-PRT-020) | rule-based project generation (FR-MAC-016) |

---

## 7. Outputs

| Output | Form | Consumers |
|---|---|---|
| Library directory (`.ewlib`) | canonical JSONL plus manifest, REUSE metadata | git, file shares, `ew lib` |
| Per-user search index | SQLite + FTS5 in the cache directory (derived) | browsers, part selection |
| Embedded copies | `lib/<kind>/<copy_id>.json` in the project | every query; the as-built archive (NFR-REL-10) |
| Part data in reports | BOM, device list, PART DATA blocks, enclosure legend (via `device_part_lines`) | [09](09-reports-forms-output.md) |
| Import reports | check-run style list with source locations | P6 |
| Lint and preview artefacts | JSON and JUnit lint results; PNG sheets of every symbol variant | CI, PR review |
| Value-set CSV (1.0) | header = variable names, one row per value set | engineers, I/O-list generation |
| Basic project | an `.ew` directory with `kind = Basic` | new projects |

---

## 8. Edge cases and pitfalls

| Case | Handling |
|---|---|
| Two "N" CPs on one MCB, two "+" on a PSU | internal index; occurrence printed where ambiguous (§2.4) |
| Symbol draws fewer CPs than the part pattern | the remaining CPs exist and can be wired from another representation; FR-CHK-018 reports them unless marked unused |
| Update removes a connected CP | blocked in the preview until mapped (§4.5); never a silent disconnect |
| Pasted records use another version of an embedded item | the paste asks: update, adapt to the existing copy, or keep both (§2.1); with "keep both" the library manager shows both and offers to unify them in one update |
| QET-grid symbol on a native-grid page, or native symbol on a QET-grid page | refused, with the hint to use the symbol's other grid edition (starter set), place it on a page of its grid, or fork it onto the other grid |
| Imported element with "3-B0"-style origin anchor | kept for fidelity to the QET file; FR-CHK-035 reports it; quick fix sets the anchor policy (MF-13) |
| "UK5N / ULSKG5" in one part-number field | split at "/" into two candidates and flagged; the importer cannot tell an alternative (FR-PRT-004) from a second part on another terminal. On 1X1 it is the latter: UK 5 N on terminals 1 and 2, USLKG 5 on PE (U-17). "ULSKG5" is resolved to USLKG 5 only by review (D-18) |
| "Murr Elektronik", "Schneider", "Eaton / Holec" | resolved through master aliases; an unknown name creates a draft manufacturer, never a silent new spelling |
| Same part number, different manufacturers | identity includes the manufacturer; search shows both |
| Configured product without decodable components | BOM in assembly mode only; component mode lists the configured row and a finding until components are entered (D-36) |
| EDZ or macro pin "Out 1" vs schematic "Out1" | mapping table per macro or part (FR-LAY-027); EW-LIB-010 in libraries |
| EDZ description with `;;` inside a language string | decoded as a literal separator, never as the start of a new language |
| 100k-row BMEcat import | streamed parse under the input limits (NFR-SEC-02); index build incremental and off the UI thread |
| Value-set type error ("Spare" into a `Part` variable) | refused at value-set edit time with the variable's type; a CSV import reports the row and column |
| Macro IP names pairing with existing points | listed in the ghost; optional per-instance name prefix variable |
| Macro inserted twice with the same value set | manual addresses, process tags, kept tags and doubled module slots (hence their derived addresses) conflict and are listed (FR-MAC-005, §3.5); derived tags simply number on |
| Company library edited by two maintainers at once | lock file as for projects; git branches merge per record (ADR-0012) |
| Library deleted while projects use it | projects unaffected; the copies read "Only in this project" |
| Vendor licence forbids embedding a mesh | part copy keeps only the hash and a re-download hint (FR-LAY-022) |
| Test data (`TEST-DOORSW-1`) in a release | allowed, but listed in the release report as test-confidence data |

---

## 9. The starter set

The tests open the sample project (`fixtures/sample/`). This section holds the
starter set's keys, the sample's parts library and the rules of an assembly's macros.

### 9.1 The starter set

A page on the QET 10 px grid places the `@qet10` edition of each key (§3.2 rule 2); a native-grid page places the
native edition.

| Symbol key | FnDef (CPs) and rules |
|---|---|
| `ew.iec.switch-2p-manual` | 2 poles, PassThrough{opens}, `switches_n_with_l` (1–2, 3–4); the dashed linkage is derived from the link points `pole1` → `pole2` → `handle` (§3.2 rule 8) |
| `ew.iec.mcb-1pn` | ProtectionOvercurrent, 1–2 and N–N pass-through (1, 2, N, N) |
| `ew.iec.mcb-1p` | 1–2 (1 alias L1, 2 alias T1 from part) |
| `ew.iec.thermostat-nc` | NC pass-through 5–3; text slots tag, technical data (the setpoint) and part number (D-33) |
| `ew.iec.position-switch-no` | NO 13–14 |
| `ew.iec.lamp`, `ew.iec.heater` | loads (X1, X2), (1, 2, PE); neither says L or N ([07-concepts](07-concepts.md) §2.4) |
| `ew.iec.terminal`, `ew.iec.terminal-pe`, `ew.gen.strip-segment` | feed-through `Short` per level; PE with rail contact; the segment gives each terminal it draws one CP per side, one grid step apart along its axis, terminals shared out over the strip's segments ([08](08-connections-terminals-cables.md) §6.7) |
| `ew.iec.pe`, `ew.iec.fe`, `ew.iec.plug-pin` | earth roles PE and FE; plug pin. PE is the earth sign inside a circle (IEC 60417-5019), FE the plain earth sign (IEC 60417-5018), not yet verified against the standard (like every `iec60617_ref`); their text slots sit at x = 6 mm (PE, clear of the circle) and 4 mm (FE), the tag shown as every device symbol's is (drawn for no part, an earth symbol is a connection with no tag to print, [03](03-devices-tags.md) §8.2), and a content lint guards the assignment |
| `ew.gen.blackbox` | from the part pattern; without drawn geometry the bootstrap derives the outline and CP positions from the pattern ([14](14-interop.md) §8.4); text slots tag, function text, cross-reference, part number and manufacturer (D-18) |
| `ew.gen.ip`, `ew.gen.external-arrow`, junction dot and bevel, cable marker, wire annotation | built in (the interruption point's FnDef is `ew.fn.ip`, §2.3; it prints its pairing name in the function-text slot); the wire annotation is the graphic of a `PageItem::WireMarker` ([03](03-domain-model.md) §6) |
| `ew.bus.dp-port`, `ew.bus.dp-connector` | BusPort; the anchor at the graphics gives the printed cell (D-14); the port's `manufacturer` and `order_code` slots (appended, slots 5 and 6) print the maker and the order code (D-36) |
| `ew.ovw.module`, `ew.ovw.valve-top` | overview of the assembly view |
| `ew.iso.valve-5-2-sol-spring` | fluid 5/2, ports 1–5, solenoid 14 with manual override, spring |
| `ew.iso.cylinder-double-acting`, `ew.iso.process-valve-2way` | fluid; linkage points |

Seven further symbols join the starter set for the pilot corpus (§2.3).

### 9.2 Parts and data

- **The sample's parts.** The sample project's catalogue parts ship as the system library `ew-sample-parts`
  (`content/libraries/ew-sample-parts.ewlib`, "Sample project parts", CC0-1.0), read by the installation's system
  tier and not compiled in. A part whose device has functions on starter function definitions carries a function
  template and a CP pattern from them; `meta.confidence` names each section (`part`, `mech`, `cp_pattern`,
  `function_template` and each data section) as `test` or `unverified`, never `verified`.
- **Manufacturer copies.** A project holds one manufacturer copy per manufacturer name, and its part copies name
  them with no `key`; the readers take the name from the held copy and fall back to a legacy `key`, so a file
  written with the `key` alone derives the same.
- **Typed data, not descriptions.** The symbol slots print the maker, the part number and the rating from typed
  data, never from the description (D-35); a PSU part's potential roles (+ = L+, − = M, PE = PE) type the 24 V
  potentials (FR-CON-011); a pin declared FE in a part pattern is checked against PE (FR-CHK-030, D-16); a cable
  part's cores generate its conductors (FR-CBL-004), and an imported "BR" is flagged (D-17); a valve module's
  solenoid-position map, with its confidence, decides EW-PLC-012 (D-26); a configured product prints its order
  code in assembly mode and its components in component mode (FR-PRT-006, D-04, D-36).
- **Accessories and variants.** The generic terminals `EW-GEN-TRM-1` and `EW-GEN-TRM-2` name the end plate
  `EW-GEN-EP-1` per strip and the end bracket `EW-GEN-EB-1` per rail group, `EW-GEN-TRM-3` the end plate
  `EW-GEN-EP-2`; the duct `EW-GEN-DUCT-1` names its cover `EW-GEN-COV-40` per metre. `EW-GEN-TRM-1` is grey
  (`colour` `GY`) and has the variant `BU`, blue, `EW-GEN-TRM-1-BU`; `EW-GEN-TRM-2` is green-yellow (`GNYE`).
  Plug-in bridges `EW-GEN-BRG-2`, `-3`, `-4` and `-10` serve the generic terminals. The terminals and the circuit
  breakers carry clamp data (type and cross-section range), as `test`.
- **The workshop stock.** Generic single-core wires `EW-GEN-WIRE-<size>-<colour>` of 0.75, 1.5 and 2.5 mm² in
  black, blue, dark blue and green-yellow (a wire without a part is listed and ordered by its size and colour);
  generic ferrules `EW-GEN-FER-0.5` … `-6` (insulated, single) and `EW-GEN-FER-2X0.5` … `-2X2.5` (twin), their
  colours those of DIN 46228-4 and flagged unverified; the ring lug `EW-GEN-LUG-2.5-M6`; the markers `EW-GEN-MRK-1`
  (wire), `EW-GEN-MRK-2` (terminal, 5.2 mm), `EW-GEN-MRK-3` (device), `EW-GEN-MRK-4` (cable), `EW-GEN-MRK-5`
  (tube) and `EW-GEN-MRK-6` (strip), the last two 1 line of 12 characters, and `EW-GEN-MRK-7` (door plate), 2 lines of
  16. Cable glands
  `EW-GEN-GLD-M16` … `-M40`, clamping ranges unverified. A new project takes the wires, ferrules, lugs, markers and
  glands as its stock (§2.5); a project made before keeps its own.
- **The cabinet.** Pushbuttons and lamps go in a 22 mm cut-out; `EW-GEN-HDL-1` is a door coupling handle; the
  enclosure names its door; the cables give their outer diameter ([12](12-placement-pages.md) §2.5).

### 9.3 Macros of an assembly

- **A module typical** (window macro) holds a module device with its part, parent `$assembly` (a `DeviceRef`
  bound at insertion) and its place in the manifold: `position = $pos` and `plc_module.slot = $slot`, or, where
  the modules use positional slots (`SlotPath::Positional`), a position and a tag counter variable instead of the
  slot.
  Its valve children carry positions, states (`$state1 …`: used, spare) and function texts (`$fn1 …`), which a
  value set fills only with the manual text "Spare" for spare valves: a used valve carries no function text, and
  its FunctionText slot prints the automatic function text, else the process tag of the device it drives through
  `DeviceLink{Drives}` ([11](11-fluid-power.md)).
- **Coil bindings** are stored as drawn; the part's solenoid map decides whether a binding is right (EW-PLC-012).
- **A placeholder group** (`field`), included by a boolean variable (`$has_field`), holds field devices, each with
  a 2-way process-valve and a double-acting actuator function joined by a linkage, process tags (`$pt1 …`), a
  `DeviceLink{Drives}` from its valve, and the fluid lines from valve ports 2 and 4.
- **A page macro** holds module groups and boolean variables (`$has_b`, `$has_field`); one value set fills one
  page (FR-MAC-004).
- **On insertion** the valves get child tags (D-27, D-41), the addresses are derived from slots and bindings, and
  frozen tags are cleared (§3.5). The assembly's overview does not regenerate from the inserted children.
- **A window macro of devices with interruption points** shows in its ghost how the points will pair (an incoming
  point joins an existing outgoing one, an outgoing one may become a second source), and the user may set a
  name-prefix variable before the commit (FR-MAC-003).

### 9.4 Defects prevented

| Defect | Mechanism in this area |
|---|---|
| D-02 | Panel-front graphics from the part's macro (FR-PRT-027), drawn for a placement that references the device; panel-front representations are derived from placements, never stored ([12](12-panel-layout.md)) |
| D-04 | Parts on devices with quantities; configured products and their components; accessories from part data |
| D-10, D-41 | Macros create assembly children; overviews are generated from children |
| D-13 | FnDef `PassThrough{opens}` and `switches_n_with_l` give derived "switched" potentials |
| D-14 | Anchor policy per symbol; never the invisible origin |
| D-16 | Pin potential roles (FE vs PE) from part patterns |
| D-17 | Cable cores from the part; colour enum |
| D-18 | Manufacturer master with aliases; EW-LIB-009; split alternatives |
| D-23 | Part pattern exposes 13-14, so the unconnected-CP rule sees them |
| D-26 | Address and solenoid maps as part data with confidence |
| D-27 | Typicals create tagged valve children and process tags |
| D-29, D-31 | Text slots take styles by kind; the minimum height is checked on styles |
| D-35 | Description and technical data are separate part fields |
| D-36 | Configured product with order code and component BOM mode |
| D-40 | Configurator validation as a 1.x decoder plugin (FR-DEV-036) |
| D-42 | `ew.gen.strip-segment` draws one strip device in several places, so -X1031 is one BOM row |

