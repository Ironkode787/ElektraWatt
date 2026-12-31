# Connections, terminals and cables: terminal strips and terminals

A chapter of [Connections, terminals and cables](08-connections-terminals-cables.md), whose table says where each section lives.

---

## 6. Terminal strips and terminals

### 6.1 Model

- **Strip.** A strip is a device with the `Strip` aspect (-X1031).
- **Terminals.** Each terminal is a device with the `Terminal` aspect `{strip, seq, designation, levels,
  rail_bonded}` (FR-TRM-001, ADR-0006).
  - `seq` is the mounting and drawing order. It is independent of the designation (FR-TRM-003).
  - Parts may differ from terminal to terminal (FR-TRM-018). 1X1 uses UK 5 N × 2 and USLKG 5.
  - Physical terminals are counted from parts, never from symbol instances (FR-TRM-005).
- **Terminal CPs** come from the part's CP pattern: level, side, clamp, shaft and rail foot. PT 2.5-TWIN is level 1
  with clamp a on side 1, clamps b and c on side 2, and bridge shafts as its part data declares them (unverified).
  It has no rail foot. PT 2.5-TWIN-PE adds a rail foot.
- **Which end is which.** A strip has an internal side, the cabinet's wiring, and a field side (`Strip.field_side`,
  Side 2 unless the strip says otherwise, §2.3). On a terminal with the clamps a and b, a is on side 1 and b on side 2.
  The starter symbols `ew.iec.terminal` and `ew.iec.terminal-pe` draw side 1 (`clamp a`, `idx 0`, `fn_cp 0`) at their
  upper end `[0, -4_000_000]` leaving up and side 2 (`clamp b`, `idx 1`, `fn_cp 1`) at their lower end
  `[0, +4_000_000]` leaving down (`[0, ∓2_645_833]` on the QET 10 px grid), as a strip segment does (§6.7); a project
  keeps the embedded copy it has. A terminal symbol looks the same turned half round, so a terminal drawn alone may
  stand either way up, and the program turns it to its first wire (§6.3): the end that faces the cabinet's wiring
  becomes the internal side and the end that faces the field the field side, without the person turning anything.
  While terminals are selected, the window names the clamp at each of their drawn ends in a chip on the end's line
  beyond it, its near edge `space.1` from the end at every zoom, so it covers neither the terminal nor its number
  beside the lead (`a`, `b`, the letter of the end's label `-X1:1/a`; the overlay label's anchor `Beyond`; nothing of
  it prints; the chips show while at most four terminals are selected). The hint line says where each side is on what is selected,
  from the strip's wires and its setting (`strip_sides`, §6.3): "-X1011: a (below) is the cabinet side, b (above) the
  field side". For a terminal drawn alone that no wire has reached it adds "not wired yet: the row turns to its first
  wire"; a strip whose wires put the cabinet or the field on both sides, or the field on side 1 of one terminal and
  side 2 of another, it says so.
- **CP index space of a terminal**. A terminal function is template-origin when its
  device carries a part whose function template declares a function with the same FnDef (and role, if given); the
  template's CP pattern then defines the function's CP indexes and count, not the FnDef: the PT 2.5-TWIN
  terminal has the CPs a, b, c and the shaft. The starter FnDef `ew.fn.terminal` keeps its two CPs, which apply to a
  terminal without such a part; no twin FnDef is needed.
- **Printed label.** `Strip.label_mode = Designation | FunctionText` decides what the terminal symbol prints
  (FR-TRM-021). The example's -X1031 is designated 1–20 and prints "1+", "2+", … "4-". A terminal's function text is
  its printed label: Properties show it once, as the Printed label row after Designation, and no Function text row.
- **Groups.** `Strip.groups` prints "Pneumatics" and "Spare" once per range (FR-TRM-010).
- **Structure.** A terminal always takes its strip's structure assignment, never its page's. A terminal drawn on a
  page of another location still prints `=P01+J-E-2416-X1031:n` (FR-TRM-027).

### 6.2 Terminal types and internal connectivity

| Type (FR-TRM-019) | FnDef internal links (FR-TRM-020) | Effect |
|---|---|---|
| Feed-through | `Short` over all CPs of a level, shaft included | W29 (clamp a) and the BN core (clamp b) of -X1031:1 form one signal |
| PE | `Short` over clamps, shaft and rail foot; `rail_bonded` is ticked by a person or stated by an imported table | joins the location PE node (§3.7) once bonded |
| Multi-level | `Short` per level; levels separate | an `InterLevel` bridge joins two levels |
| Disconnect, N isolating | `PassThrough{opens: true}`; N isolating sets `n_isolation` | splits potentials; EW-POT-013 reports N isolating terminals as info, not error |
| Fuse | `PassThrough{opens: true}`, category Protection | the downstream potential is `protected_by` the terminal |
| Diode, LED, sensor/actuator | `PassThrough` as declared by the part | type propagation only |

### 6.3 Multi-level and twin terminals

- **Multi-level.** A 3-level installation terminal has CPs 1a, 1b, 2a, 2b, 3a and 3b. It is one terminal with
  three rows in the terminal diagram (FR-TRM-004). Level numbers map to physical decks from top to bottom: **`Level 1`
  is the upper deck**, **`Level 2` is the lower deck** (middle deck on a 3-level terminal), and **`Level 3` is the
  bottom deck**. In `Parts` ([07](07-place.md) §5.4), the levels grid lists decks in that top-to-bottom order (`Level 1`
  first, then `Level 2`, then `Level 3`), and a level's left clamp is `Side1` with clamp `"a"`, its right clamps
  `Side2` with clamps `"b"` and `"c"` (§6.2), each pin keeping the side and the clamp it has, in `Part.cp_pattern`. Whenever a project (or a terminal diagram
  block's strips) contains multi-level terminals, both the `Wire list` (including the package's `Contents.txt`) and the
  `Terminal diagram` print this deck convention once in their reading notes; projects without multi-level terminals
  omit the note. The EPLAN report-spreadsheet importer folds consecutive
  same-designation terminals with rising levels into one multi-level terminal (EW-IMP-207,
  [14](14-interop.md) §5.4), and a connection list's ends land on the levels its level columns name.
- **A number per level.** A draughtsman draws a two-level block as two
  terminal symbols in two circuits with a number on each (1 above, 2 below). It is one terminal: one place on the
  strip (`seq`), one part, its levels listed in `Terminal.levels`.
  - *Members.* A `LevelSpec` may carry its own `designation`; a level without one is designated by the terminal's
    `designation` (one number on every level, as the EPLAN importer folds them), which is also that of the first
    level. `designation` is an optional member without cascade semantics (ADR-0011 amendment 6).
  - *Connection points.* A part whose CP pattern has the levels gives them. A terminal whose CPs (of its FnDef or a
    one-level part) carry one level gains a copy of them for every other level it lists, the k-th at index
    `idx + k·n`, n being the highest CP index plus one (`Terminal::level_copies`, read by `function_cps` and the
    commands alike): `ew.fn.terminal` listed with levels 1 and 2 has CPs 0 and 1 on level 1 and 2 and 3 on level 2.
    CPs without a level (a rail foot) stay once. The level rule of §6.2 joins each level's CPs; levels stay apart.
  - *How a person makes one.* Both numbers are drawn as terminals of the strip, or come so from an import; then the
    second joins the first: select its symbol, Join device… (J, or the page's right-click menu), and choose the first
    terminal, whose row says "next level" (`rep.join_device {rep, device}`). The second becomes the next level of the
    first (one above the levels it lists, else above the one its CPs carry): its symbols draw that level (each symbol
    CP by its pin map), its wires, bridges, potential and medium definitions and channels move to the level's CPs, its number
    becomes the level's designation (none when it is the block's own number: two terminals of one number, as an import
    of a two-level terminal leaves them, become one block of that number with two levels), and its device goes, with
    what it carries besides, which the outcome names; the block keeps its part, or takes the joined terminal's when it
    has none. One undo step. Refused in words: a terminal of another strip, a terminal of more than one function, a
    terminal that has levels itself, a block whose part has no further level or whose new level lacks a connection
    point that a drawn or connected one would move to, a device link. A level's number is changed in Properties
    (Terminal ▸ Levels) or by `fields.set` on `terminal.levels`. The chooser lists the strip's free terminals only
    (none that lists two levels or more), the nearest on the strip first, on a tie the one before it.
  - *A level's symbol moves alone* (2026-12-05). A move, on the page or to another page, moves the symbols chosen and the wires at the connection points they draw; a block's other levels stay where they are drawn, with their wires. To another page a wire of the moved level whose other end stays behind is kept as a pair of interruption points, as for any symbol (doc 06 §3.4); a wire of a level that stays is not touched. Choosing every symbol of the block moves the whole block. One undo step.
  - *A row of blocks* (0.3.5). Draw ▸ Place ▸ Terminal…'s Levels 2 (`tool.place_terminal`'s `levels`) lays each
    terminal of the row as a block: two symbols side by side, numbered on (1 and 2, 3 and 4 …), the second of each pair joined into
    the first as above after it gave up its part, all in one undo step; How many counts the blocks. The form then
    proposes a part of two levels, one whose CP pattern carries two: the starter part EW-GEN-TRM-3, a feed-through
    terminal whose CP pattern gives clamps a and b on level 1 and on level 2.
  - *A part of several levels.* A terminal part's levels are the levels its CP pattern carries. Placed from the Device
    browser, the picker or Terminal…, each terminal of such a part is laid as a block of that many symbols side by side,
    joined as above; one click lays one block and the Place tool stays for the next. Terminal…'s Levels follows the
    part chosen: its levels are the one choice (a part is no other number of levels), and without a part it offers 1
    or 2. A strip's next number is one above the highest whole number its terminals and their levels hold (a name
    that is no number counts for none, a gap is not filled), as wide as the widest zero-padded one: 1, 2, 20 goes on
    with 21 and 01, 02 with 03. One function, `next_terminal_number`, gives it to the Place tool, the Terminal strips
    table, a move, a level, the advice of EW-TERM-002 and the QElectroTech import, so the next block numbers on after
    the last one's levels (4, 5, 6 after 1, 2, 3).
  - *A terminal whose part changes its levels* (2026-12-15). One function, `number_levels`, numbers a block's further
    levels, as an insert in the Terminal strips table numbers them: the first level keeps the terminal's number, each
    further level the strip's next number, above every whole number in use (a name that is not a number counts for
    none); the terminals after it keep their numbers and their wires. It runs wherever a terminal's levels change: the
    table's insert, and the normaliser `terminal_levels` after any part change (the table's Part… choice, Replace
    part…, Replace in this project, a Save or Update of the part that changes its levels), several terminals of one
    command in their strip's order. Fewer levels: a level that goes and has a wire or a bridge on it refuses the change
    whole, naming the level and what is on it; otherwise its number is free. What follows, Save's and Update's
    question and the table's card say it before it happens ("-X1:4 has 3 levels now, numbered 4, 9 and 10: the
    terminals after it keep their numbers"). Placing numbers its levels as it lays them (above).
  - *A block whose levels share one number* (2026-12-15). A block that lists no numbers for its levels, so that each
    level carries the terminal's own (a project of an earlier version, an EPLAN import's "one number for both
    levels"), stays so: a number someone has printed never changes without that person's act. Opening does not number
    it, and no command does unless it changes that terminal's number of levels; the table, the terminal diagram, the
    wire list and the pages read and print it as before (-X1:4 on each level).
  - *How a level and a clamp are named* (2026-12-15). A level is named by the number the strip gives it: the first
    level carries the block's number, each further level the next number; that number prints on the symbol, in the
    Terminal strips table's Terminal column, in the terminal diagram and in a wire end. A clamp is named by its side's
    letter: a on side 1, b on side 2, a twin's further clamp c (§6.2). So Parts asks no clamp names: its levels grid
    reads each level's clamps by their letters, as text, and `parts.field` on `levels[i].left` or `.right` is refused
    in words ("A level's clamps are named a and b by their side; there is nothing to type."). The CP designations stay
    the program's (`set_levels`: the next free numbers), stored as before and shown nowhere; an imported part keeps
    its own names, unshown. The Dutch word for a level is "etage" everywhere.
  - *What prints.* The symbol that draws a level prints that level's designation (or the function text, by
    `label_mode`); a wire end at a level's CP reads `-X1:2/a`; the terminal diagram has a row per level (§6.9) with the
    level's designation, its level in the Level column (empty for a terminal of one level), potential, sides, bridge
    and state, the block's part on its first row; the parts list counts the block's part once. The Terminal strips
    table names a level by its number in its Terminal column and, where a strip holds a terminal of more than one
    level, shows the Level column after it (1, 2, 3, as the diagram's), Pos and Part on a block's first row only; a
    strip of one-level terminals shows no Level column, in the window and in its export alike (2026-12-15).
  - *The check.* EW-TERM-002 counts each level's designation as a designation of the strip.
  - *What an older build shows.* 0.3.0 opens such a project, keeps a level's `designation` in the level's `extra` and
    writes it back. It derives the CPs of the FnDef or the part only, so the copies of a block drawn from a one-level
    FnDef or part are not the terminal's CPs there: the second level's symbol prints the block's one number, its wires
    are drawn but its two sides are not joined, and the terminal diagram lists them on no row.
  - *Not built.* Splitting a block into terminals again (Undo takes a join back); a strip segment that shows a block's
    levels apart; the EPLAN importer still lands every level's connections on the first level.
- **Twin.** On PT 2.5-TWIN two wires on side 2 use clamps b and c. A third wire on side 2 needs a twin ferrule on b
  or c, which the clamp data must permit (FR-CON-028, FR-MFG-006, 1.0).
- **Where a wire lands.** A wire that ends on a terminal ends on a clamp. One rule holds for a wire made on placing,
  on a move and by the Wire tool: **the wire lands on the end it faces or is drawn to, and a terminal that has no
  connection yet turns so that this end is the right side.**
  - *The right side* is read from the wire's other end. A device **of the cabinet** (its effective location is the
    strip's; none on both counts as the same) asks for the internal side. **The field** (a device that stands on the
    machine, whatever its location: an actuator, a sensor mounted on one, [12](12-placement-pages.md) §2.7; a device of
    another location where both have one; a cable's core; an external point, where the supply comes in from outside the
    drawing) asks for the field side. Where no location tells it (the device, the strip or both have none), a new
    terminal takes the side most of its device's other wires lie on, where two terminals of the strip at least have one:
    a motor's earth goes beside its phases. That is a habit followed while placing, never a fault: a relay's coil and
    contacts lie on both sides of a correct strip. Anything else (one of the two has no location, a point to another page) asks for
    nothing.
  - *The turn.* A terminal drawn alone whose wires are all new in this step, and whose facing end is the other side, turns
    in the same undo step (`terminal.swap_sides`), and with it the terminals of its strip that stand in its row on the
    page and have no wire either, so that a row faces one way. A bridge is no wire. A step can wire both levels of a
    block (a supply does); it turns whole, and where one of its wires lies right it stays. Its symbol draws each clamp at its partner's pin
    (the representation's pin map): the symbol and its texts stay where they stand; only the clamps change places.
  - *No turn.* A terminal that had a wire before the step keeps its turn; a strip segment has side 1 above always (§6.7); a wire
    whose other end asks for nothing turns nothing; a terminal whose sides Swap sides refuses to exchange (one without a
    clamp on each side) stays, the others of its row turning without it, and nothing is said of it. A symbol turns
    whatever the places of its clamps: each pin draws its partner's clamp, so no wire moves. The wire then lands where it faces, and what it landed on is
    said. The pick is never run again behind the person's back: a wire that becomes a cable's core later stays on its
    clamp.
  - *Which clamp of the side.* The first free clamp of that side in clamp order: on a twin terminal b before c.
  - *Afterwards.* A wire already landed is never turned behind the person's back, so a terminal can come to stand the
    wrong way round: a motor placed on the cabinet's page is wired and then given its location in the field, or a strip
    was imported or drawn before this rule. **EW-TERM-007 "Terminal turned the wrong way"** ("Klem verkeerd om
    gedraaid") says so, one finding per strip with its terminals in strip order. A terminal is turned the wrong way
    when a wire of it asks for the field side by a sign (a cable's core, an external point, a device on the machine or
    in another location) and lies on the internal side, and none of its wires lies on the side it asks for; without a
    sign the check says nothing; a wire that asks for nothing is not counted, and one through a point to another page is read by the device
    it ends at. "-X1041:3, :4 and :5 are turned the wrong way: their wires
    to +FLD-103M2 lie on the cabinet's side" / "-X1041:3, :4 en :5 zijn verkeerd om gedraaid: hun draden naar
    +FLD-103M2 liggen aan de kastzijde". Its fix is **Swap sides** on those terminals; where they are all the strip's
    terminals with a wire to the field, it is instead the strip's **Field side** set to the side those wires lie on,
    which changes no clamp. A terminal with one wire right and one wrong is not named: turning it would exchange the
    fault.
  - *What is said.* While a part is on the pointer, the end of a wired terminal its stub lands on carries a chip with
    the clamp and its side by the strip's setting ("b · field side", "a · cabinet side"), and so does the clamp of a
    wired terminal under the Wire tool's pointer, where the wire starts or ends; a terminal with no wire yet on any of
    its levels shows none, since it turns to the wire. The step that turned a terminal ends its toast with the clamp the wire is
    on and its side ("The terminal turned to its first wire, which is on -X1041 terminal 3 clamp b, its field side.").
  - *By hand.* Swap sides in a terminal's menu (`terminal.swap_sides`) exchanges the two sides of the selected
    terminals: everything at a clamp of side 1, a wire, core or bridge end, a bond, a potential's definition, goes to the clamp of side 2 of its level and back,
    and the symbol draws each clamp at its partner's pin, so nothing moves on the page, not its texts, and the
    letters at its ends change places. Each wire stays the wire it is: its number, its length and an end set by hand stay
    with it. A terminal of several levels swaps every level at once, whichever of its
    symbols is chosen, each wire staying on its level, in one undo step. It puts right
    a strip that was drawn before this rule or wired against it. Refused in words: a terminal that only a strip
    segment draws (set the strip's Field side in Properties), and a terminal whose wires of one side find no clamp
    each on the other.
  - *A part of one's own.* A terminal's sides are its part's: each pin's Side and Clamp, entered in Parts
    ([07](07-place.md) §5.4), or the two sides of the starter terminal definition where the terminal has no part yet.
    A terminal whose pins name no side lands by the ends of its symbol and never turns; the chip then shows the
    clamp alone, and the hint says that the part names no sides, with the way to its pins in Parts.
  - *One reader.* Whether a wire goes to the field is read in one place (`ew-derive`, `terminal_side`): from where its
    far end lies for the strip's cabinet ([12-3d](12-3d-routing-thermal.md) §8.2), a core and an external point, with or
    without a cabinet drawn; without a location nothing tells it. `ew_derive::strip_sides` says of each strip what its
    wires make its sides: the field is the side its wires to the field lie on, the cabinet's wiring the side only wires
    within the cabinet lie on, and what no wire tells is what the strip's setting says (never "both the cabinet's" of
    devices without a location). The hint and the wire list's legend ([13](13-manufacturing-outputs.md) §3.1) read it, so
    the window and the papers cannot say two things of one strip. The side a wire asks for is
    read from the same: `ew_derive::told_side` by the signs alone, which EW-TERM-007 asks, and `ew_derive::asked_side`,
    which the turn asks, with the side of the device's other wires where there is no sign.

### 6.4 PE terminals

A person ticks Rail bonded on a PE terminal that stands on a bonded rail, or the column of an imported table states
it; no other import claims it, since a report says what a terminal is for, not how it is mounted. Without the flag the
terminal has no rail join: at MVP an island then appears as a second PE potential in the location, which EW-POT-008
reports. At 1.0 the full continuity rule EW-POT-007 traces
wires, bridges, rail feet, carriers and surfaces to the main PE point (§8.2). FR-TRM-017 asks for exactly this:
"the PE continuity check needs no drawn wire to the rail".

### 6.5 Bridges versus wires

| | Bridge | Wire |
|---|---|---|
| Record | `Connection{kind: Bridge(BridgeSpec)}`; `page = None` when made in the strip editor, `Some` when drawn | `Connection{kind: Wire \| Core}` |
| Kinds | PlugIn (shaft), Saddle (1.0), Wire bridge, InterLevel | — |
| Joins | signals into one potential | CPs into nets |
| Appears in | terminal diagrams, assembly list, BOM (one part per group), wire list as a *bridge row* | wire list as a wire row, wire records, machine files |
| Numbered | never | by the scheme |

The printed wire list (FR-REP-014) shows bridges as a separate block of rows of kind "bridge". The reports' `bridges` kind is built on
`strip_bridges` (§2.3), and `bridge_groups` gives every bridge group of the project with its
label `BR1`, `BR2` … (numbered over the strips in natural order of the strip tag, then group, then strip ID), which the
Terminal strips navigator's Bridge column shows. Bridges are never wire rows, never wire records and never in machine files (FR-TRM-007,
FR-TRM-026, FR-MFG-016).

**Which terminals a bridge joins.** A bridge joins the terminals its connections end on, and it may pass a terminal: a
fitter links 1 and 3 with a jumper over 2, or with a comb whose pin at 2 is taken out. A terminal the bridge **passes**
is one of its strip, on its level, that stands between two it joins in the strip's order and that it does not join.
Nothing is stored for it: the bridge of 1 and 3 is one connection between those two terminals in its group, and
`strip_bridges` gives per group the terminals it joins and the terminals it passes.

**How a bridge is made.** Bridge terminals (`strip.bridge`) joins the selected terminals of one strip in the strip's
order, whichever of them stand next to each other: with 1, 2, 3 and 4 selected it joins all four, with 1 and 3 it
joins those two and passes 2. It stands where a person looks for it:

- in the menu of selected terminals, where its entry says what it will do ("Bridge terminals 1 and 3 (passes 2)", with several levels selected "Bridge terminals on each level (passes 3, 4)");
- in the menu of the Terminal button on the Draw tab, with Take out of the bridge, Spacing… and Edit strip;
- as the Bridge row of the Properties of a terminal or of several: the bridge's name (BR3) with what it joins and
  passes under it ("Joins 1 and 3, passes 2."), or "Not bridged."; the row's menu has Bridge terminals and Take out of
  the bridge where they apply;
- in the Terminal strips table: a terminal's row menu, with Take out of the bridge.

Its message names what was made ("Bridged 1 and 3 of -X1022. The bridge passes 2.") with Undo and, while the bridge
has no part, Choose bridge part…. Terminals that a bridge joins already are refused with the bridge named ("2 and 4
are joined already, by BR1 (1 to 4)").

**Taking a terminal out.** Take out of the bridge (`strip.unbridge`) takes each selected terminal out of its bridge:
the others stay joined, and the bridge passes that terminal from then on. A bridge left with one terminal goes, so
selecting every terminal of a bridge removes it.

**Which bridge of a block.** Each level of a block is bridged on its own (§6.3), so a terminal alone does not say which
bridge is meant. The selection names the levels (`ew_derive::selected_decks`): a selected symbol, and a row of the
Terminal strips table, drawn or not, is one level, both symbols or both rows of a block are both, and a block selected whole is on every bridge it
has ("BR1, BR2"). The menu, the messages, the Bridge row, Take out of the bridge and the choice of a part follow it, and
Take out of the bridge names the bridges the terminals left. Bridge terminals makes a bridge on each level named, over
the blocks with that level, in one undo step; blocks selected whole are bridged on their lowest level. A refused move of terminals and
the message of a deleted one name each bridge by its own level's numbers.

**What the check keeps** (EW-TERM-004, invariant CI-06 of §3.1). A bridge stays on one strip and between terminals; a
group lies on one shaft; and two groups of one shaft do not reach over each other, because two combs do not fit one
behind the other in one shaft: the spans from the first to the last terminal of each do not overlap. The finding names
both groups, and an edit that would make it is refused in those words.

**What the papers say.** The terminal diagram's Bridge column prints the bridge's name on each terminal it joins and
"BR3 passes" on a terminal it passes (§6.9). The wire list's bridge row and the assembly list name the terminals it
joins and those it passes ("1 and 3, over 2"; a run of neighbours stays "1 to 4"), and the assembly list gives its
poles within the places it spans ("2 in 3 places") and notes that there is no contact at a passed terminal
([13-workshop-lists](13-workshop-lists.md) §6.1). The bridge's part is chosen by the person as before: a comb with a
pin taken out and a jumper that reaches are each one row with one part, counted once.

Strip segments draw the bridges as the familiar bus with dots. That drawing is derived from the bridge connections.

**A bridge on a schematic page.** Terminals drawn alone in a row with a bridge between them would stand as separate
terminals, so the page draws the bridge as a jumper bar is drawn in IEC 60617 practice: a line across the terminals
it joins with a connection dot on each.

- *What it is.* The program's drawing of the model's bridge, made from the bridge's connections and the terminals'
  places on every drawing of the page, like a junction's dot: no record, nothing to select, move or route, no wire
  number, no row of the wire list (the bridge keeps its bridge row there). The terminal diagram and the Terminal strips
  navigator name it (BR1); the page shows which terminals it joins and prints no name.
- *Where it stands.* Each terminal of the bridge that the page draws by a representation of its own gives a point on
  the lead of the clamp the bridge joins there (the connection point its connections name; on -X1021 clamp 0, at
  the lead its symbol draws it at; a bridge on the bridge shaft, which no symbol
  draws, takes the lead of the terminal's lowest side-1 clamp, where `strip.bridge` bridges a terminal without a
  shaft), half way between the terminal's centre and that clamp. Points whose leads leave the same way and lie on one line across them (one height for upright leads, one
  x for turned ones) are one row. A row of two or more is one straight line from its first point to its last in the
  wire pen, with a dot of the junction dot's size at each point. So the bar stands on the side of the clamps it joins,
  clear of the terminal's circle and of its designation and function text, which stand at the circle's height.
- *In a strip segment.* A terminal a segment draws has its side-1 point above and its side-2 point below
  (§6.7); its centre is half way between them, so its point stands a quarter of the segment's height from the side the
  bridge joins, and the segment's bridged terminals make the bus across its leads with a dot on each, by the same
  rule.
- *What is not drawn wrong.* A terminal of the bridge on another page, in another row or turned another way joins no
  line on this page (a terminal drawn alone and one in a segment stand in two rows); a row with one terminal of the
  bridge draws nothing. Every line joins
  terminals the bridge joins, so a reader never sees a bridge that is not there; a bridge split over pages or rows
  shows as its parts, and the terminal diagram lists it whole. A terminal that stands between two of the row and is
  not part of the bridge is crossed without a dot and hopped over, as a wire hops over a wire it crosses: a half
  circle of the crossings' radius (1 mm, [06](06-tools-algorithms.md)) towards the clamps, away from that terminal's
  circle, whether the terminals stand alone or in a strip segment and whether their leads leave up, down, left or
  right, so the line never reads as joining a lead it passes (a terminal the bridge passes, or one
  that the page sets between two of the bridge's). A wire the line crosses without joining it is hopped over the same way.
- *Each line in its own lane.* Two lines on one line across the leads whose spans overlap (two bridges of one level
  whose terminals the page sets among each other, or a block's two levels) never share it: each stands in a lane of
  its own, so each shows its own dots where it joins and its own hops where it passes. Lane 0 is the half-way place;
  each further lane stands beyond the one before it, towards the clamps, by a hop's radius, a dot's diameter and the
  wire's width, so a hop never reaches the next lane's line or dots. A line's first lane is 0 on level 1 and 1 on a
  block's level 2; in the order of their first lane, then of where they begin and end along the row, each line takes
  the lowest lane from its first that no overlapping line before it holds. A line alone on its row keeps its first
  lane. Where the lead is shorter than a lane's distance (the QET terminal's lead is one grid step, so its lane 1 lies
  just past the clamp and lane 2 about a grid step out), the line stands on the wires leaving the clamps, hops over
  the wire of each terminal it passes and keeps its dots on the wires it joins; it still reads as joining only its
  own dotted terminals. The dots are the junction dot, the one a wire's T junction prints.
- *A block of two levels* (0.3.5). Its level-2 line starts at lane 1, by the rule above, so the level-1 line's hop
  over a level-2 lead stays clear of the level-2 line and its dots on every terminal form. The two symbols of a block
  are tied by a
  short dashed line in pen 0.13 between their bodies, half a grid step above their middle (clear of the numbers beside
  the bodies), so the block reads as one terminal.
- *Texts keep clear of a bridge.* Each bridge line, a tick to either side, is one of the keep-outs of the layout's
  page, so the text placer sets no wire number or other text on one; the drawing and the layout share one
  computation of the lines. The router does not read these keep-outs: a wire may cross a bridge, as a wire crosses a
  wire.

### 6.6 Spares and reserves

- **Spare is authored.** It is the terminal's `Device.state = Spare` (FR-TRM-009). A terminal with no connection at
  all, or whose connections are all not laid because a device is not fitted, is *unused* (derived). It is reported only through strip statistics, never as an unconnected CP.
- **Example.** -X1031 has 12 spares (5–10, 15–20). Spares 5, 7 and 9 receive the feeds W30–W32 on side
  1, so a spare may be fed. A spare wired on its field side produces EW-TERM-003.
- **Unplaced terminals.** A terminal may exist unplaced, appear in the terminal diagram and be placed later from the
  strip editor (FR-TRM-015).

### 6.7 Segments on several pages

- **One device.** A strip is drawn as one or more `StripSegment` representations of its main function
  (FR-TRM-011). A segment stores no list of terminals: which terminals it shows follows from the strip's terminal
  order and the number of its segments, by the split below. -X1031 at 103-A3 (24 V group) and 103-A10 (0 V group) is one device with
  one BOM row (D-42).
- **Tag printing.** `tag_print = PerSegment` prints "-X1031" at both segments. `PerPage` prints it once per page.
- **Terminal CPs of a segment**. A segment gives each terminal it draws one
  CP on each side, so wires end there and a terminal shown by a segment needs no representation of its own. Segment j
  of a strip's m segments, ordered by (page position, y, x, ID), draws the terminals ⌊jN/m⌋ … ⌊(j+1)N/m⌋ − 1 of its
  N terminals in (`seq`, ID) order. Terminal k of the segment has its side-1 point at (g·(k+1), 0), leaving up, and
  its side-2 point at (g·(k+1), h), leaving down, where g is the segment symbol's grid and h the bottom of its R0
  bounds snapped to g; every function CP of a side draws at that side's point, and CPs without a side (shaft, rail
  foot) are not drawn.
- **Cross-references.** A strip segment is never a cross-reference target and never the cross-reference main
  representation of its device: it neither refers nor is referred to. The tag, numbering and
  BOM main representation is unchanged.
- **Terminals drawn alone**. A terminal with its own representation (1X1) prints its
  designation or function text (`label_mode`), never the full tag. On a page without a segment of its strip, the
  strip tag is printed once, at the strip's first terminal representation on the page in the strip's own order
  (designation in natural order, then terminal ID, then representation ID; as the strip's main representation is
  taken) whose tag slot is shown (its `visible` override, else its arrangement, else the slot's own `visible`); a
  strip without such a terminal on the page prints no tag there.
  Page 101 prints "1X1" at terminal "1" (a (row, column, ID)
  order would pick the PE terminal, as all three share 101-D2). The tag is a page-level text
  (`PageView::strip_tags`), at that terminal's tag-slot anchor moved one connection-grid step up in the text's own
  frame (exactly on the page axes for a quarter turn; otherwise by the deterministic arc point of doc 09 §4.3 rule 4),
  in the slot's style and horizontal alignment, bottom-aligned; the tag-placement rules neither move it nor yield to
  it, and the designation stays where it was. It is the strip's displayed tag on the page whatever `label_mode` is,
  so an unnumbered strip's terminals name it, with "?" for what is not derived: "-X101?" on page 101 under a strip
  rule with `{page}` (FR-NUM-021, FR-NUM-032), "-X??" without a page token. Under `label_mode` FunctionText a
  terminal prints its function text in its tag slot (an empty one falls back to the designation) and nothing in its
  function-text slot. `tag_print` PerPage prints the tag at the strip's first segment on each page in (row, column,
  ID) order.
- **Page token.** The strip's `{page}` comes from its first segment in (page order, row, column, ID). A strip
  without a segment takes the page of its first placed terminal (FR-NUM-032): the lowest page by folio order, folio
  label and page ID, then the lowest designation in natural order, then the smallest ID (the
  rule shared with [03](03-domain-model.md) §8.2 step 4). 1X1, drawn only as three terminal
  symbols at 101-D2, derives the rule value -X1011, which the numbering report shows next to its frozen tag "1X1"
  (EF-15); without the strip rule it prints -101X1. Moving the first segment of -X1031 to folio 104 makes the strip -X1041 everywhere, unless its tag is
  frozen ([03](03-domain-model.md) §8.4).

### 6.8 Designation uniqueness (D-11, D-12)

- **Prevent rule.** The designation must be non-empty and unique within the strip (FR-TRM-002, ADR-0009). It is an
  NFC plain string that is never translated (FR-I18N-002). Comparison uses the project's case setting
  (FR-NUM-016, FR-NUM-017). The rule is evaluated on the candidate snapshot at transaction end, so swaps,
  re-designations and inserts need no temporary names (FR-TRM-022).
- **Strict mode** rejects the transaction with the duplicate set listed in the error.
- **Lenient mode** (imports) commits and reports EW-TERM-001 (empty) and EW-TERM-002 (duplicate). For the reference
  set these are MF-08 and MF-09. The quick fix "renumber 1–n, keep labels as
  function text" is the conversion that turns the drawing's "1+ ×4" into terminals 1–4 that print "1+".
- **Generating designations** (FR-TRM-014): a pattern of prefix, start, step, numeric or alphanumeric and per level,
  as a preview. Schemes per profile follow at 1.0 (FR-NUM-024). Sorting uses natural order: 1, 2, … 10, never 1, 10,
  2 (FR-NUM-018).
- EW-TERM-002 is the prevent rule of this section, not a structural invariant. It is evaluated through the shipped prevent hook on the base and the candidate snapshot, and only a duplicate the batch creates is refused. The command `terminal.designate` sets the designations of several terminals in one transaction, so a swap needs no temporary names (FR-TRM-022). EW-TERM-002 skips fallback strips, those whose stored frozen tag contains `?`. The quick fix "renumber 1–n" is not built.

### 6.9 Terminal reports linkage

`terminal_rows(strip)` (memo per strip) is the single row source for the terminal diagram (FR-REP-009, folios
903–905), the strip overview (FR-REP-010), the line-up diagram (FR-REP-011, 1.0) and the terminal assembly list
(FR-MFG-016, 1.0): specified; not built. The terminal diagram's rows are its report kind's, `terminal_diagram` of
`crates/ew-reports/src/kinds/terminal_diagram.rs`, whose head names each column (and prints the multi-level deck
reading note once—`Level 1` upper deck, `Level 2` lower deck, `Level 3` bottom deck—whenever any strip in the block
contains a multi-level terminal): per terminal (and per level of a
block of several levels) its strip, designation, level, function text (its own, else that of the device its field side
serves), group, part, potential, the far ends wired to
side 1 and side 2 (a CP without a side lists on side 1; a core with its cable; a supply from elsewhere with where it
comes from), its bridge (the bridge's name on a
terminal it joins, the name and "passes" on one it passes, §6.5) and its state. The size, the colour and the pages of
the wires on each side are columns List columns… offers, unticked.

Strip statistics are one value per strip. -X1031 has 20 terminals and 12 spares, its levels and parts. At 1.0 the
strip length is the sum of terminal and accessory widths (FR-TRM-024).

### 6.10 Plugs (1.0)

Plugs and sockets reuse the terminal model: the plug plays the strip's role, its pins are terminal-like devices with
male or female ends, and plug diagrams use the same row source (FR-TRM-023, FR-REP-024). The 7/8" socket of -106W1
is the example at 1.0. The PROFIBUS connector -3X1 is not a plug in this sense: it is a bus connector with
a port function, In entry A1/B1 and Out entry A2/B2 ([10](10-plc-and-bus.md) §2.7).

### 6.11 A terminal changes its strip

**A terminal's strip can be changed as its number can: by one command, whichever way a person asks for it.** Before, a
pasted terminal always came on a new strip, a placed one could not leave its strip, and `-X1021:4` typed as the Tag of a
terminal of -X1022 was kept as a tag of its own: the page printed one name and Properties another.

**The one function:** `move_to_strip(terminals, strip, before, designations)`, the body of `terminal.move`
(`MoveTerminals`, terminal.rs), which gets the parameters `strip` (absent: their own, as now) and `designations`
(absent: by the rule below). It says what goes with a terminal that comes to another strip:

- **Its number** stays where the strip does not have it. When one of the numbers moved is taken, all of them count on
  from the strip's highest number, as Add terminal does, so a block of three reads 4, 5, 6. A number typed is
  that number, and refused in words when it is taken (§6.8). The numbers of a block's levels follow the same rule.
- **Its place** is before the terminal named, else at the end; it takes the group of that place and the structure of
  the strip. The new strip pushes what stands after it on its rail, as after an insert.
- **Its part, wires, cores, texts and symbols** stay as they are. A bridge between moved terminals comes along under a
  free group number of the strip. A bridge to a terminal that stays is refused by its name: remove it, or move both.
- **Refused in words** too: a wired terminal that only its strip's segment draws (its wires would lose their point: draw
  it as a terminal first).
- **The strip left behind** keeps its tag and its accessories. When it has no terminal, segment, part or place in the
  cabinet any more, it goes in the same step, and the toast says so. **A strip's tag follows its page** as before: moving
  its first terminal away may change it, and the toast names the old and the new tag.

| Who asks | Becomes |
|---|---|
| Properties ▸ Terminal strip, read-only without a reason | a list of the project's strips and New strip, for one or many terminals: `terminal.move` |
| Properties ▸ Tag of a terminal (kept `tag.frozen`) | read as strip and number: `-X1021:4` moves it there as 4, `-X1022:7` sets its number; anything else is refused: "A terminal is named by its strip and its number." |
| A terminal's menu, on the page and in Terminal strips | Move to strip… ("Naar andere strook…"), the same list, for the terminals selected |
| `strip.move` (Alt+Up, Alt+Down) in Terminal strips | stays within the strip; after Move to strip… it puts the terminal in its place |
| `edit.paste`, a new strip always | takes `strips`, for a strip of the fragment the strip to go on with; the copies then come to it by the same function, and no new strip is left |

**What a paste proposes.** A copy pasted on a page that draws a terminal of the strip it was copied from goes on with
that strip; on any other page it takes a new one, whose tag is that page's. The line at the pointer says which ("goes
on as -X1021:4, 5, 6 · S: new strip"), and `S` changes it before the click. A copied segment always makes a new strip,
a cut and its paste stay a move (doc 06 §3.6), and Copy pages… is untouched. A script that names no `strips` pastes as
before.

**An older project.** `DeviceTag` reads a terminal's strip and number before a typed tag, so a tag typed on one no longer
prints: the lists then say what the page says. `fields.set` of `tag.frozen` on a terminal is refused with the sentence
above.

**Left out:** dragging a row to another strip, joining two whole strips by name (select all its terminals and move
them), and a part changed to suit the new strip.

| What a person does | The window says |
|---|---|
| Copy -X1021:1 to 3 with their sensor, paste on the same page | -X1021:4, 5 and 6, on the page and in the terminal diagram |
| The same with `S` before the click; or on page 103 | a new strip -X1022; a new strip of page 103 |
| Select -X1022:1 to 3, Terminal strip ▸ -X1021 | 4, 5 and 6; -X1022 is gone, and the toast says so; one Undo brings it back |
| Type `-X1021:4` as the Tag of -X1022:1, 4 being free; then being taken | it is -X1021:4 everywhere; refused, naming the terminal that has it |
| Move 2 of a bridge over 1 to 3 | refused, naming the bridge |
| Move a terminal with a part he made himself, wired and with a cable's core | part, wires and core stay; the cable list prints the new name |
| Move -X1022:1 to -X1021, then Alt+Up twice in Terminal strips | it stands before 2, still named 4 |
| Open an older project with a tag typed on a terminal | page, Properties and lists print its strip and number |
