# Symbols, parts and macros: choosing a part for a device, and replacing one

A chapter of [Symbols, parts and macros](07-symbols-parts-macros.md), whose table says where each section lives.

---

### 5.11 Choosing a part for a device, and replacing one

**One dialog gives a device its part,** whether it has none yet or is to take another, for one device or for every
device that uses a part. Nothing else changes a device's part in the window.

| From | Entry | It is about |
|---|---|---|
| a device (on a page, in the Devices navigator, in Properties) | **Choose part…** where it has none, **Replace part…** where it has one: in its context menu, on the Parts row of Properties (Enter, a double click, the row's menu) and on Edit | that device, or the devices selected; a switch at the dialog's head widens it to **All devices that use** the part, with their count |
| a part (a row of Parts or its sheet, the Parts panel of the project, a row of the parts list in table mode) | **Replace in this project…** in the part's menu, after Show where it is used; **Replace** on the Part tab of the bar of Parts | every device of the open project that uses the part, named at the dialog's head; greyed with its reason where none does ("No device of this project uses EW-GEN-MCB-1") and with no project open |
| the command search | under replace, swap, exchange and another part | the selection, else the open part |
| a strip's terminals without a part, a bridge, an accessory of a strip, a cable's type | as §3.3 says them | what the entry names |

The Parts row of Properties is not typed into: its value opens the dialog. A part's quantity and its variant stay
rows of their own.

**Adding a part to a device** (an auxiliary block on a main switch, a second block on a contactor) is the same dialog
headed "Add a part to -Q1", and the one entry for it: **Add part…** in a device's context menu on a page and in the
Devices navigator, and on the Parts row of Properties; **Add to a device…** in a part's menu in Parts, which opens the
chooser list ([16a](16a-components-more.md) §6.22) of the project's devices, each with what it is, Enter adds it. A
terminal, a strip and a cable take no part this way, as they take no further function by a join: neither entry offers
them. Each sends `part.assign`
mode `append`: the part becomes the device's **added part** with a number ([07-behaviour-libraries](07-behaviour-libraries.md)
rule 6), its functions are made unplaced (none on a device without a main function: one without a part takes the part
as its own, which Choose part… replaces; one with a part of its own takes it as an added part all the same, which
Remove part takes off), and the device keeps its main function, its own part and its tag. The right
side says it for the row under the cursor ("-Q1 keeps EW-GEN-SW-3. AUX-N is added; its NO contact waits to be placed.
Pins 1 and 2 are named 1.1 and 1.2."), read from the command's own preview; the toast says the part is the device's
now, with **Place contact**, which arms a contact of that added part, never one of the device's own part, and Undo. The
join of a placed block ([06](06-commands-connecting.md) §3.3) and a part's entry placed onto a device by J reach the
same device and functions. **Remove part** on an added part's Part row in Properties takes the part use away
(`fields.set` of `parts`); its functions that are neither drawn nor wired go with it, and one that is drawn or wired
refuses the step in words ("AUX-N's pins 1.1-1.2 are drawn at 101-C4. Delete that symbol first, then remove the part"),
as every other way of taking an added part off does (`replace_all`, a typed Parts row). An added part's number is shown
in Properties, never typed. On a symbol of an added part's function (a block's contact), **Replace part…** and the way
to Parts act on that part; Replace part… on a use's Part row, on such a symbol or on a block's placement replaces that use
alone, named by its part and its number, which it keeps (`part.assign` `replace` with `from` and `added`; [07](07-behaviour-libraries.md)
§3.3). **Choose part…** is always the device's own part: on a device that has only added parts
(a switch drawn from its symbol, then given a block) it gives the device its own part beside them (`part.assign` mode
`replace` without `from`), and its functions without a number follow it. Two identical blocks on one device are two
added parts, and a placement names the one it realises by its number ([12](12-placement-pages.md) §2.3): a block that
mounts by itself waits in Unplaced devices on a row of its own, its contacts' pins stand at its own placement, and
removing the block leaves its placement for EW-LAY-003 to name.

**The dialog** has the search at its head, the list on its left and **what follows** on its right, always in view;
1,320 px wide at 1920 × 1080, the right side 430 px.

**The list offers what can stand there.** By default it holds only the parts that fit every device it is about
(§4.3: the function, the pins they have wired, the cross-sections on their clamps). A line at its foot says how many
parts there are that cannot and shows them on request, greyed under "Cannot stand there", each with its one reason
("A part of another kind: a fuse, not a circuit breaker"; "Its clamp 2 takes 0.5 to 1.5 mm²; wire 102.1 is
2.5 mm²"). A search that finds nothing that fits says so and offers the same. The part in use now stands first,
greyed, as the measure: on its row the lead says that it changes nothing ("-102F1 already has EW-GEN-MCB-1"), and
Replace waits for another row. Where the command of that choice would change something the row stays, not greyed: a
cabinet that stands apart from its part (doc 12 §2.8, Change its cabinet…'s way to the part's sizes), a cable that lacks
a core of its part. The variant chosen stays. No row is chosen for the person: a click or Down chooses one, and Replace and Enter wait
for it. On a greyed row Enter and a double click do what Replace does there, nothing, and say the row's reason.

**A row shows what tells two candidates apart:** the part number, the maker, the description in the reader's
language; **Data**, the values the device's symbol prints of the part ("C16", "24 V", "9 A, 24 V"), a cable's cores
and cross-section ("5G1.5"), a terminal's largest cross-section ("2.5 mm²"): one function,
`ew_derive::part_data_text`, the symbol's `tech_data_text` rule (§2.5); **Width**, of a part that mounts on a rail;
and where it lives (mine, in this project, starter, a library's name). A part that gives no Data shows a dash. A part
that lacks a value the part in use gives and a feature computes with has one line under its row that says what does
not follow from it ("No rated current given, so Wire sizing cannot use it."), by the declared field's readers. The values are entered on the part's sheet under Technical data and In the cabinet, and Open in Parts at
the dialog's foot leads there. The search reads what a part carries and what it is for (§4.3), favourites and
recently used parts are scopes beside All, In this project and My parts.

**What follows** is said for the row under the cursor, before anything is chosen. It is one plan of the dialog,
made anew whenever anything it reads changes (the row, the devices, the offer, the boxes and the rail's choice on the
right side, the project's revision, the language), and Replace commits that same plan, never one remembered beside a
fresh one. It **leads** with a short list: the change itself in the weight of the card's titles ("-190K1 gets
RLY-24"), then a line for every kind of thing Replace changes, the count first, a line only where it is so ("2 added
parts are taken off", "3 things move on the layout", "2 wires change size or colour", "19 wires lose their way until
Route"), each after a bullet or the warning mark. **The lead is made from the parts below:** each kind of line a
part lists gives its line, counted from what those lines name (the values that differ, the drawing, the added parts
taken off and those that stay, what moves and what leaves, the terminals' levels, whose pins stand elsewhere, what
does not fit, the wires that change size or colour, the ways that no longer hold, any other line under Wires, the
parts list's lines, the approximate metres), so that no part says what the lead is silent about; a line whose part's
lines carry the warning mark carries it too. The lead stays in view above the rest, which scrolls when it is long, so
that it and Replace are always seen together; where its lines are more than a third of the card holds, the unmarked
ones fold into a last line ("and 3 more changes below"), and every marked line shows. A script reads it in the
dialog's description (`lead`, then a `lead-line` each, `marked` where it is). Then five parts follow, in the order the change goes, the devices first and the
lists last:

1. **Whether it can stand there,** in a sentence, and the values that differ, now and then: what it trips at or
   is rated for, its width, how it mounts. Where the new part is drawn otherwise, the device is drawn anew as the new
   part draws it in the same step (its function takes the new part's definition and its symbols those that draw it,
   every wire on a pin of the same name staying there: the normaliser `part_functions`), and a line says so, each
   symbol by its name as Parts shows it ("Miniature circuit breaker, 3 poles"), never its file's key. Where it
   cannot be (a wired pin the new part lacks, no symbol of the project or of a library that draws it on the page's grid
   as the representation's type, the new part's own symbol on another grid; the command carries the one the normaliser
   takes, `ew_derive::placed_symbol`), the line says that the pages
   still draw it as before, why, and how to draw it anew. Both are read from the preview the command makes; the toast
   after Replace says it again. **One rule for both ways a part comes to draw otherwise:** a device is drawn as its
   part draws it, whether another part took the place of its part (here) or the part it keeps changed (Save of a part
   the project uses, §5.4; Update library, [07-algorithms](07-algorithms.md) §4.5), by the same normaliser in the same undo step. Only a wired pin the
   new drawing lacks differs: Replace by a part of another definition keeps the device as it was, with the line that
   says why; Replace by a part of the same definition — and for a device drawn as a box without points of its own —
   is refused in words with the pin and the wire, as it would leave the wire on no pin or on another pin (a symbol of
   the same definition keeps its points and says where a wired point prints another number); at Save and Update, one
   step over every device that uses the part, the piece that would lose the pin stays in the project as it is, and a
   line of What changes names the device, what is attached and the pin ([14](14-eplan-dxf-step.md) §5.2.3 rule 8). A function that
   follows another part of its device (two parts that share a definition) does not follow this one: a replacement of
   the device's own part follows its own functions only, one of an added part only that part's functions, each to the
   piece [07-behaviour-libraries](07-behaviour-libraries.md) §3.3.1 pairs it with. **A renamed pin** belongs to the pin,
   never to the name it replaced: Replace,
   Save and Update find a pin by the name its part gives it, Save and Update a pin the part itself names anew by its
   place in the part, so a rename never blocks the change and stays on its pin through it; it goes only with its pin, which the outcome then says.
   **A part of another kind** for a device's own part keeps its reason, and the right side offers **Add it to -Q1
   instead** (the same `part.assign` mode `append`): an auxiliary block is added, never put in the main switch's
   place by mistake. A cabinet, its plate and a cable take a part of their own kind only, by its kind or by the
   section the kind has (`ew_derive::kind_misfit`): another cannot stand there ("A part of another kind: -UC1 takes an
   enclosure only"), and `part.assign` refuses it in the same words. Each **added part** of the devices that the change does not replace is a row of its own directly
   under it (part 2).
2. **Added parts:** an added part belongs to its device, not to its part, so Replace asks about each one. Each added
   part of the devices that the change does not replace has a row with a **Take off** box and a line that says what
   Apply does with it and why ("AUX-11 stays on -400K1. It was added by hand, and RLY-24 does not name it either:
   check that it fits."; "AUX-11 is taken off with its NO contact 23-24, which is not drawn. CON-18 names it under
   Goes with it, RLY-24 does not."). It stays unless the person ticks the box: a person added it, and nothing he made
   goes without his tick. The box starts ticked, **device by device, by that device's own part replaced:** only where
   that part names the added part under Goes with it and the new part does not (it was the old part's); the starter
   parts name no block, so theirs stay. A row groups only the devices for which the same is true (the same added
   part, named by the same part replaced, or by none), so a selection of -190K2 (CON-18, which names AUX-11) and
   -190K4 (RLY-24, which does not) given CON-30 has two rows: AUX-11 on -190K2, ticked, and AUX-11 on -190K4, clear,
   added by hand. Nothing judges whether it fits the new part: the line points at it. A device where a function of
   the added part is drawn or something is on a pin of it keeps it whatever the box says, and the row says why
   ("-400K1's NO contact 23-24 is drawn at 104-C3. Delete that symbol first."); where no device can lose it the box is
   greyed; the Replace itself is never refused for it. **Replace in this project…** groups its devices the same way
   ("AUX-11 on 3 devices: stays"), a row's box acting for all of them, and says how many lose it where some keep it
   ("AUX-11 on 3 devices: 2 of 3 taken off.", then why the third keeps it). A ticked box sends the added part in
   `part.assign`'s `take_off` (`{device, added}` per device, modes `replace` and `replace_everywhere`), which
   takes it off in the same step as Remove part does: its functions that are neither drawn nor wired go with it, its
   placements too. A script names a row in `part.search`'s `take_off` by the added part, then after a `/` the part
   replaced that names it where one does ("AUX-11/CON-18"). A script that names one held by a drawn or wired function
   in `part.assign` is refused whole ("AUX-11's pins 23-24 are drawn at 104-C3. Delete that symbol first, or leave
   AUX-11 on -400K1"). The replacement and the removals are one undo step, and the toast names both ("-400K1 has
   RLY-24 now. AUX-11 is taken off."). The box's reading of what holds an added part is the one Remove part refuses by
   (`ew_commands::commands::holding`).
3. **On the layout,** for each placement of the devices: that nothing moves ("It stands where -102F1 stands"), or
   what does. A terminal has no placement of its own: it stands on the plate through its strip, so the placement of
   its strip is its place, and the items on that rail that move when the strip grows are named (Replace in this
   project on a terminal part moves the rail; the take-it-off-the-rail choice below is for a device placed itself).
   A part of another width keeps the edge towards the rail's start; a wider one moves the items after
   it along the rail by the difference, as a growing strip does ([12](12-placement-pages.md) §3.5), and the line
   names them and what the rail keeps free ("It is 18 mm wider. Strip -X1021, -103Q1 and -103F1 move 18 mm along
   rail 1. Rail 1 keeps 43 mm free at its end"); several devices of one rail replaced in one step push in the rail's
   order, an item between two of them pushed by the first and pushing the second, none overlapping another; the wires
   whose ways Route must find again are counted. **A thing moves when the place it stands at changes,** and that place
   is the one point the layout keeps when its part gets another size (`ew_derive::layout::kept_point`, shared with the
   rework list): upright on its rail, its edge towards the rail's start (a device placed itself, an added part's own
   placement, and a strip, through which its terminals stand); turned, or of a size not known before or after, the point
   it is clipped on at (a strip turned 180° keeps its other end and grows towards the rail's start); on a plate or in a
   door, its footprint's middle (a strip its stored start). So a device that grows where it stands is not said to move,
   though its middle on a rail or its corner on a face shifts by half of what it grew; a replaced device that another
   pushes is named among those that move, by how far its edge went; and the distance of the line is the largest move of
   the things it names. Save's and Update's question read the same (§5.4). **Where
   making room moves other items** the right side offers a choice of two (`part.assign`'s `on_rail`): **Move the
   others to make room**; **Take it off the rail instead**, which leaves the others where they are and lists the
   device under Unplaced devices. A part the rail does not take at all leaves it, and the line says so; where it
   does not fit its place the line is to say by how much and why ("It is 72 mm wider, and rail 1 has 61 mm free
   after -102F1"; "-103Q1 is locked"), with the warning mark the wires' line carries, as the layout check then
   reports it. **A cabinet** lists each of its sizes that changes, the lines of its card (doc 12 §3.1; "Cabinet: 600 × 800
   × 250 mm → 800 × 800 × 300 mm"), in place of the line that nothing moves. **An overlap or a thing past its rail's end that the change leaves is named, whether or not anything
   moves,** under the same mark, and the line never says that nothing moves over a layout the check then faults: a
   device turned on its rail, or of a size not known before, is not pushed and grows over its neighbour ("-102F1
   overlaps -X1031"); a strip whose terminals get wider, or an item that is pushed, passes its rail's end ("-X1031
   stands past the end of rail 3"); an added part placed by itself is named as itself, after its device ("-102F1's
   AUX-W stands past the end of rail 2"). These lines are the layout check's own findings on the preview the command makes
   (EW-LAY-006 and EW-LAY-010: those it has after the change and not before), so they are what the next check
   reports, however the thing stands; a finding neither sentence fits names its thing ("The check then reports
   +CAB-X1031") unless a line already names it. Nothing new is moved for them. Nor does the line say that nothing
   moves where the devices keep their places but their pins stand elsewhere on them (a terminal's levels share its
   width, a deeper part raises them), which leaves the ways laid to those pins stale: it says that ("Nothing moves
   along the rail; the pins of -X1021:8 stand elsewhere, as the part places them").
   A part that mounts another way (a part for a
   cut-out where a rail part stood) leaves its place and waits in Unplaced devices, and the line says where it
   goes. On a plate or in a door the part keeps its footprint's middle (a strip keeps its stored start), and an overlap
   is named with its neighbour before it is made. No Replace leaves a placement that names a part its device no longer
   has. **What goes is read per
   placement:** an added part's own placement goes with the added part taken off and is said so ("AUX-W of -102F1
   leaves its rail with the added part; -102F1 stays where it stands."; where -102F1 is taken off its rail as well,
   "AUX-W of -102F1 leaves its rail along with -102F1."), a device leaves only where its own placement goes, and what
   moves up behind a gone placement is said as any move is.
4. **Wires:** the wires whose size or colour changes, counted and named, with the reason ("7 wires behind -102F1
   become 1 mm² (now 2.5 mm²): they are protected at 10 A, by the project's current table"), and what the
   workshop stock lacks for them; where items move, how many wires' ways no longer hold until Route, in the words of
   EW-LAY-011, read from the same preview the command makes.
5. **Lists:** the lines of the parts list and of the consumables that go, come or change; the pieces of the new
   part that wait to be placed; the accessory choices that are dropped; where ways no longer hold, that the wire
   metres are approximate until Route.

**Replace** (Enter; it reads **Choose** for a device that has no part yet) is the one Apply: one undo step for the
parts, the placements and the neighbours that move, and a toast that says what was done, with Undo. Cancel changes nothing. For a device that had no part and stands on no
layout the right side says that nothing else follows. New part… (§5.5), Type not known yet… (§3.3) and Open in Parts
stand at the dialog's foot.

**The device browser** lists a part as one row too: part number, maker, description in the reader's language, then
what choosing it does, in words (below); search with the ranking of §4.3; favourites, recently used, used in this
project; the active row's detail: what it is drawn as, its pins with each clamp's range, what it comes with and the
forms it is sold in as a choice, and Open in Parts. New part… stands at the foot of its list.

**What a part's row says it does.** A part is placed by the first of its functions that has a symbol on the page,
its main function first, and its row says which in words: "Places the circuit breaker", "Places the coil 14" (a
valve on an electrical page). A part whose function is a black box says "Drawn as a device box" and arms the box
tool, as its row said; a part none of whose functions has a symbol on the page stands greyed with why ("No symbol
draws a valve on a schematic page"). A row that opens to its functions says what it holds ("3 functions: coil, 2
contacts"). A part with variants places the variant chosen in its detail, the part's own numbers first. The browser
files a part under its trade by its category's row of the category table (`trade` beside the letter codes,
`crates/ew-rds/data/identifier-sets.toml`), which also names the part groups that are no function category (bus
cables, tubes): one table, no list of categories in the window.

**Accessories and variants of a device.** Properties of a device show, under Parts, a Variant row (the part's own
numbers, then each variant by name and number). Properties of a strip show a row per accessory its terminals' parts
bring (End plate, End brackets): the part counted, with the parts it comes with; typing another part's number takes
that part, emptying the row leaves it off (both the strip's choice, `Device.accessory_choices`, through `fields.set`).
The strip editor lists what the terminals' parts bring at their places in the mounting order (an end bracket before
the first terminal and after the last, the end plate after the last terminal whose part names it), each read-only with
"with <part>", and a left-off one as "left off this strip"; Delete on such a row leaves it off for that strip, the
toast says so. The Part cell of a terminal whose part has variants chooses the variant (by its number, its name or
the part's own number): no column of its own, so that the side columns stay on show at 1920 × 1080. The strip editor
opens with the cursor on the strip's first terminal. The place browser's detail of a part lists its variants as a
choice and what it brings ("Accessories": kind, part, quantity and per what); what is chosen there is what is placed
(§5.11.1). A greyed row of a part no symbol draws on the page says what it is ("No
symbol draws a cylinder double-acting on this page").

#### 5.11.1 What is placed is the part and the variant chosen

**What a person chose in the device browser is one value, the part with its variant: it is made once, where the choice
is made, and every way to a placed device carries that value unchanged into the command.** Nothing on the way reads the
variant again from a window, which another may have replaced by then. A variant changes a part's numbers and values and
none of its pins (§2.5), so only the command, the tool's label and the search for a free function read it.

```rust
/// What a person chose to place: a part and its variant, else the part's own numbers. (`tools/picker.rs`)
pub struct PartChoice { /* private: the part copy, its number, its variants, the one chosen */ }

impl PartChoice {
    pub fn of(part: &CataloguePart) -> PartChoice;                  // the part's own numbers
    pub fn choose(&mut self, variant: &str) -> Result<(), String>;  // its key, name or number; empty: the own numbers
    pub fn has_variants(&self) -> bool;
    pub fn copy(&self) -> Uuid;
    pub fn variant(&self) -> Option<&str>;                          // the key
    pub fn target(&self, members: Value) -> Value;                  // with `part`, and `part_variant` where one is chosen
    pub fn label(&self, what: String) -> String;                    // "… · Blue" where one is chosen
}
```

The browser holds the `PartChoice` of the part its Variant row was last used on, and gives it with that part's rows
only; any other part's is `PartChoice::of`. Place, Enter and a double click are one action (`picker.choose`), which
takes it from there. `place.pick`, which asks no variant, makes it with `of`; Terminal… by its Part (`named_part`). `Pick::PartFn` and
`Pick::PartSymbol` hold the choice in place of the part's index, so nothing is armed for a part without one, and
`target` alone writes a placement's `part`.

| Place | What it does with the choice |
|---|---|
| The browser's Variant row (`place.variant`) | sets the `PartChoice` of the current row's part |
| Arming (`arm`) | reads the `Pick` |
| The strip chooser (`PendingTerminal`) | holds the choice, with the template entry or the symbol chosen |
| The Place tool: a new device, a terminal, a part added to a device by J | the target holds the choice |
| A free function of a device of the part (`template_slots`, "join -K1") | with a variant chosen, only a device of that variant is filled, else a new one is made; the row's "join -K1" follows the Variant row, and an armed tool follows `place.variant`. With the own numbers, any device of the part, as its row says |
| A box (`arm_black_box`, `BoxTarget::Part`), from Device or Black box: a card, a CPU, a valve terminal | the target holds the choice; `box.black` takes `part_variant` |
| The bus symbol (`arm_part_ports`, `BoxTarget::Ports`) | the target holds the choice; `from_part` of `bus.place_ports` takes an optional `part_variant` |
| Put a station on this page, "A new station" (`put_station_part`), on a bus page and on an electrical one | holds the choice and arms with it on both |
| A valve terminal's position (Fill…, Replace…: `fill_cell`) | `valve.set_positions` and `valve.set_occupancy` take an optional `part_variant` beside `part`: a valve made there, or one that takes another part, has it, absent the own numbers. A valve that has the part already changes its variant alone, by the edit of the Variant row of Properties; without the member the commands leave its variant as it is |
| The positions table's Part cell and a paste of part numbers (§3.7 of [10](10-plc-behaviour.md)) | a variant's number gives that variant. The cell reads back what it prints: the number shown, entered unchanged, writes nothing; the part's own number typed on a valve that has a variant takes the variant off, by the edit of the Variant row. A paste and Fill… of the part's own number keep it |
| `place.variant` while a tool is armed | sets the armed tool's choice, a box's and a bus symbol's too |

Two ways ask no variant and place the own numbers: Use it now on a new part's toast, and
`place.pick` in a script (`place.variant` after it chooses). **One more like the one that stands there has its variant:**
Place terminals… in a terminal's menu, Terminal…, which proposes the part and variant of the strip's last terminal and
names the variant in its Part list, and Add valve and Fill down on a valve terminal. No part is dragged from the browser onto a page; what is
dragged from a navigator is a function or a device the project has, with the variant it has.

| What a person does | The window says |
|---|---|
| EW-GEN-TRM-1, Variant Blue, Place; no strip in the project | "The terminal goes on a new terminal strip: click where it is to stand."; at the pointer "terminal 1 on the new strip (no tag yet) · Blue". Placed: blue, and the parts list has 1 × EW-GEN-TRM-1-BU |
| The same with a strip in the project | the strip chooser; -X1031 chosen, at the pointer "terminal 3 on -X1031 · Blue"; the same line in the parts list. The chooser offers the strips there are; a new one is made first, with New terminal strip |
| A CPU of one's own, drawn as a box, with a variant of one's own, "24 V" | "… has no symbol of its own and is drawn as a box …"; at the pointer "new device CPU-OWN · 24 V". The parts list has the variant's number |
| The same on a bus page | its bus symbol at the pointer with the same words and the same line in the parts list |
| The project has a station of that part this page does not draw | Put a station on this page asks. "A new station" goes on with "new device CPU-OWN · 24 V"; "Put -1A1 here" draws -1A1 with the variant it has |
| A second click with the tool still armed | the same part and variant. After a box placed by one click the tool gives way to Select; the browser opened again starts at the own numbers |
| A part without variants | no Variant row and no "·" in the label |

**An older project** opens and prints as it did: nothing stored changes. A device placed without its variant keeps the
part's own numbers, since nothing tells it from one meant so; its Variant row in Properties gives it the variant. The
new members of the three commands are left out where no variant is chosen, so an older command log replays unchanged.

**Left out:** a Variant field in Terminal…, in Drive a cylinder…, in the station view's catalogue and in the positions
table; a variant the browser remembers between two openings; a check that looks for devices placed without their variant.
