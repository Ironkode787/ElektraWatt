# Fluid power: valve terminals

A chapter of [Fluid power](11-fluid-power.md), whose table says where each section lives.

---

### 3.2 Valve terminals

```mermaid
flowchart TB
  U1["-201U1: PlcStation + BusNode + Assembly + ValveTerminal<br/>parts 195740 + 550208, order codes 1 and 2"]
  U1 --> M2["-201U2 552286 (interface)"]
  U1 --> M3["-201U3 533361: PlcModule slot 1, 4 positions"]
  U1 --> MX["-201U4 … -201U8, -202U2 (533361)"]
  U1 --> SP["-201U9, -202U3 533354: gallery taps 1, 3, 5 (unverified)"]
  U1 --> P1["-202U1 550208 (electrical only, D-40)"]
  M3 --> Q1["-201U3-Q1 571334, position 1"]
  Q1 --> VF["valve function 5/2: ports 1-5"]
  Q1 --> CF["coil function 14: internal CP"]
  CH["Channel 1 of -201U3 → Q0.1"] -. binding .-> CF
  VF -- "1, 3, 5 via derived galleries" --> SP
  VF -- "tubes F1, F2 from 2, 4" --> FD["-203Q1 actuator (+FIELD)"]
  Q1 -. DeviceLink Drives .-> FD
```

- **Order.** Modules are children of the assembly device, ordered by `Device.position` (manifold order). Valves are
  children of their sub-base. Position p runs from 1 to the module's count of positions (*The count of positions*
  below). The address map's index is p − 1. A terminal with positions of its own holds its valves and its modules
  (an input module) as children both: the two are rows of numbers that never meet, a module's position counting the
  modules alone and a valve's the valve positions ([10](10-plc-behaviour.md) §3.7).
- **Occupancy** is derived per position:
  - `Valve(state)`: a valve child with state used, spare or reserved ("valve fitted, unused" when spare), or not
    fitted (planned position, no valve supplied: no BOM line, no EW-FL-001, its coils' channels deactivated). Its
    part is one the terminal drives: a part with a coil that has pins of its own is refused at a position by every
    way there, with what to choose in Parts. The engine asks it of every command once the command ran
    (`refuse_wired_seats`): a valve added, attached (a channel dropped on its coil) or pasted, its part changed,
    corrected or updated from a library or a file, its parent made a terminal. A valve a project already holds so
    stays, and the project can be edited;
  - `Blank`: a `BlankingPlate` child;
  - `Empty`: no valve and no blanking plate, reported by EW-FL-013. Another child with the number (a supply plate
    of an older project) holds no position: no command deletes it or gives it the position's part, and a command that
    needs the number is refused by its tag.

  Who holds a position is one answer, `valve_slots`, for the views, the checks and the commands; a command asks it
  over what it has made so far.

  The BOM and the slot table distinguish all of them (FR-FLU-004). Channel states follow the bound coil's device
  state ([10](10-plc-and-bus.md) §3.2, FR-PLC-019).
- **Width on the rail.** A valve terminal takes the width its part gives: a part that names its positions gives the
  width it has assembled, every position included, and nothing is added for a position, empty or filled. A valve that
  mounts on its terminal (`on_parent`) has no footprint of its own; a valve that is a slice on the rail beside its
  head (the starter's EW-GEN-VLV-3 beside EW-GEN-VTM-1) stands there as an item of its own. A head part whose valves
  are no slices of their own is given the width the island has assembled (the positions field says so in Parts); the
  program does not compute it.
- **Child tags.** The child rule gives `{parent}-{letter}{position}`, the letter being the valve's `TagSpec.letter`
  from the project's identifier set: Q for directional valves in the shipped EN 81346-2:2009 set, which accepts QM
  as an alternative ([03](03-domain-model.md) §8.5, ADR-0026). Normaliser N-FL-2 keeps the counter equal to the
  position, so -201U3-Q1 … -202U2-Q4 need no input (FR-DEV-021, FR-NUM-013, D-27).
- **`ValveTerminal{positions?, pilot_supply: Internal | External}`.** `positions` is the count of a terminal whose
  part is made in a range (below). With `Internal`, the pilot air comes from gallery 1. With
  `External`, the supply plate's X port feeds the pilot gallery, and EW-FL-010 also checks that port.
- **Galleries** are derived from position order and the `galleries` part data (§5.2). Drawn lines inside the
  manifold are neither needed nor allowed. Folios 201 and 202 are `AssemblyOverview` pages (FR-PAG-001,
  [06](06-schematic-editor.md) §2.2): a line drawn on them is an `Overview` connection and joins no net (FR-PAG-002,
  FR-CON-002).

On a fluid page (F15) a valve terminal is drawn **as its positions**: a black box whose
`BoxSpec.slots {pitch}` (an optional member, additive in format 0.1) marks it, laid out by `ew_derive::SlotFrame` on the
page grid: a supply end of six grid steps, then one cell of `pitch` (eleven grid steps, a 5/2 valve of the 12 mm module
with a step to spare) per position in a row, eight steps high, the sub-base the bottom four with each cell's number in
it. A row reads best with upright valves whose working ports 2 and 4 leave the box upwards while ports 1, 3 and 5 end
on the sub-base (the galleries join them, §5.2; the terminal itself is the first gallery slot, so a terminal part that
taps a gallery feeds it). The cells are the terminal's positions, then its modules' (`terminal_cells`); their content is
derived, never stored: a valve's own symbol stands in its cell (its tag and the output that drives it, `PlcAddress`),
a valve drawn on another page is named by its tag, a blanking plate is drawn as one, an empty position dashed. The
Place tool places such a box with one click (`box.black` with `slots`), then gives way to Select; the toast names the
terminal and its positions ("Placed -201K1 at 201-B2: 4 positions, all empty."), and a click whose box would overlap
another box is refused in words. A terminal made first as a PLC station (the New
station view, its valves in its rack) is drawn on a fluid page by `fluid.draw_terminal` (its view's Draw on a
fluid page… in To do, its row in the PLC panel, and Fluid ▸ Place ▸ Valve terminal…, which on a fluid page offers each terminal drawn on
no fluid page first, "Draw -104A1 here", then "A new terminal…"): its box of positions on the pointer, joined to the
terminal as its main function (`join_device`), or another drawing of its main function where it has one; a new terminal
placed while another is undrawn says so in its placement toast. A valve placed or moved into a cell takes that
position (`seat_on_terminal`: a valve of the terminal swaps with the cell's holder through `assembly.attach {swap}`;
`device.place {replace}` replaces it); every command that changes a position (`assembly.attach`,
`valve.set_occupancy`, `box.black`, `device.place`) moves the valve's symbols on the box's page into their cells and
the supply plate into the supply end, their tubes following (`seat_reps`). `device.place` seats as well on every
placing of a function of a device the terminal holds, a valve's coil placed on a circuit page too: the box shows
every valve and the supply, so a valve drawn on no page or a supply whose symbol was deleted is drawn again on the
terminal's first box drawn as its positions (`ew_derive::first_slotted_box`: the lowest box ID). Only a valve for a
terminal is seated
(`fits_terminal`: a valve function and no coil FnDef with a physical CP); anything else dropped in the box stays its
own. The browser an empty cell opens lists the valves made for a terminal alone (a part that names solenoids and fits),
the first chosen; its choice sets the position as the positions table does (one `valve.set_positions` row), so that a
valve filled from its cell is named as every valve of a terminal is (N-FL-2, `-2K1-Q1`) and a Replace… on a valve of
another part takes the part in place, its tag and tubes kept. A tag an older project stored in another form
(`-2Q2`) stays as stored; Renumber counts it on in the page's numbering, as any device of the page scheme. The box's menu lists, on a cell, that position, and on its body every position, each under a heading
("Position 2: empty") with Fill…, Replace…, Empty and Blanking plate, and Drive a cylinder… on a valve (Fill and drive
a cylinder… on an empty position, [11](11-drive-cylinder.md) §7.1); the terminal's kind is a heading too. A page drawn
before stays as it is: `valve_terminal.draw_slots {rep}` (Draw as slots, previewed) redraws a free
box as its positions. A box drawn as its positions is not reshaped (`box.reshape` refuses it).

A filled position shows its valve however it was filled. A valve stands in its cell with its
working ports 2 and 4 on the cell's top edge, where a tube leaves upwards; the sub-base is four grid steps high and
draws the galleries 1, 3 and 5 as lines through every position (`ew_derive::GALLERY_PORTS`), each valve port that ends
on it joined to its own gallery with a dot, the cell numbers under them. `seat_reps` makes the valves' functions first
(as N-FL-1 makes them), then draws, on the terminal's first box drawn as its positions, every valve drawn on no page in
its cell and the terminal's supply in the supply end. The supply is one answer too, `terminal_supply`, for the views and
the commands: the function with a port that taps a gallery (`gallery_tap`) on the terminal itself, else on a supply
plate under it, one without a number first; a numbered valve is none, and a plate whose taps match no port is none. A
terminal without a supply gets a supply function of its own (an auxiliary function on the supply FnDef,
`ew_derive::is_supply_def`, drawn with the symbol's `ports` arrangement, so the tag is printed once), whose ports 1, 3
and 5 feed the galleries (`galleries`) and take a tube; EW-FL-010 then points at a port that exists. `valve.add` seats
as the other position commands do;
emptying a position deletes the valve with its symbols. The symbol in a cell is the one that draws the valve's part
([07](07-concepts.md) §2.5), so a valve of a person's own has his symbol and never lends it to another part. It is drawn
only when the project embeds it for the page's grid (`cell_symbol`): the window sends it with every command that fills a
position or draws the box (`Session::cell_copies`). A valve whose own symbol stands on another grid is not drawn in its
cell, a notice says so, and placed from Devices it is his symbol as a copy on the page's grid. A valve drawn on another page stays there; its cell prints its tag and the place of its
symbol (`(202-B3)`), a jump to it. A project made before: `valve_terminal.draw_valves {terminal, copies?}` (Draw its
valves in the terminal: the terminal's menu, its station view's To do, and the quick fix of EW-CORE-047 for a valve of
a terminal drawn as its positions) draws what is missing and moves valves an earlier build seated lower;
`valve_terminal.draw_slots` takes `copies` too. A position is as wide as its valve needs: a cell is the pitch wide, and
a valve whose symbol on the box's page is wider (a 5/3 valve, fifteen steps) takes its width and a step to spare
(`SlotFrame::with_cells`, `ew_derive::box_part_frame`); `seat_reps` gives the box the outline of those cells, its corner kept,
so it grows to the right, and the valves of the cells to its right move with their tubes; the sub-base and the cell
numbers follow. Every way a valve on a position gets wider ends the same, in one function (`seat_with_room`): the
positions table, its one-row form, the terminal's part and a part chosen on the valve's device (Choose part…, N-FL-1
(d)). The valve is seated and its neighbours move; where its part then leaves its page, EW-FL-021 reports it with its
fix Continue the drawing (*A terminal over several pages*, rule 13). A wider valve is never refused for room; only a
count raised by a command that names no new pages is (rules 4 and 8 of the count). A terminal drawn before keeps its
place. The starter parts hold a 5/3 valve for a terminal,
EW-GEN-VLV-53 (closed centre, solenoids 14 and 12). Only a valve for a terminal whose valve FnDef has no fluid symbol
(`CataloguePart::cell_symbol`) is listed by the station view and the cell's browser with the reason, and not put on a
position. A command that puts a valve on a position of a terminal drawn as its positions while the project holds no
symbol for its cell (a script without `copies`) says so in a notice: "-201K1-Q5 is not drawn in its cell: the project
holds no symbol for it. Draw its valves in the valve terminal draws it." / "-201K1-Q5 is niet in zijn cel getekend:
het project bevat er geen symbool voor. De ventielen in het ventieleiland tekenen tekent hem."

**Two kinds (F15).** A valve terminal **with a bus node** is a PLC station of role `valve_terminal`
(EW-GEN-VTM-1, "Valve terminal with bus node, 4 valve positions, 8 outputs", and EW-GEN-VTM-2 for PROFINET): their outputs drive the solenoids, nothing is
wired per solenoid, and their overview function carries `L+` and `M` pins so placing the box on an electrical page wires the 24 V and 0 V supply. A **multipin** valve terminal has no station ([10](10-plc-and-bus.md) §2.3): its part's
`fluid.pins [{solenoid, pin}]` (an optional member, additive) names the plug pin of each solenoid as an expression in
the position index p, the pins being the part's CP pattern on its overview box (EW-GEN-VTP-1: eight positions, solenoid 14
on pin 2p+1, 12 on 2p+2, the common on 25); placed on an electrical page it is that plug, wired by a cable to an output
card. `is_fluid_terminal` takes both: galleries, cells, seating and the fluid navigator treat them alike;
`Session::terminal_kind` gives the kind, which the terminal's menu says ("Valve terminal · PLC station with bus node",
"Valve terminal · multipin, wired"). A terminal valve's solenoid is never drawn: its Properties row says "driven by
output Q0.0 of -201K1 (inside the terminal: nothing to wire)" or "pin 3 of the plug of -201K1" with a link to the plug
(or Draw the plug while it is drawn on no electrical page), and its menu offers Go to output (the channel in the PLC list)
instead of Draw solenoid. The plug is drawn from any page as a valve's solenoid is (`fluid.draw_plug`: the terminal's
menu, its Properties row Plug, the Fluid tab's Draw plug for the selected terminal): the electrical page shown, else the
nearest one, shows with the plug's box on the pointer; once drawn, the menu and the row go to it. On an electrical page
the plug (the terminal's box with a connection point per pin, placed with one click and sized by its pins: half down
its left side, the rest down its right, so that each pin's designation and text read horizontally) prints beside each pin what it carries (`plug_pins`): the valve's tag and the
solenoid where a valve holds the position ("-201K2-Q1 14"), else the position and the solenoid ("2 · 14"), and `COM` for
the common; the texts are derived, so filling, emptying or swapping a position changes them. A wire from a PLC output
to a pin makes that output the solenoid's (`wired_solenoid_channel`: the channel whose traced target is the plug pin):
the valve's `PlcAddress` slot prints it and EW-FL-002 counts the solenoid as driven; no binding is stored.

**The count of positions.** A valve terminal is bought in a size. Its part has one count, `fluid.positions` (else
`plc.positions.count`), or is made in a range, `fluid.position_range {min, max}`; a terminal of such a part has a count
of its own, `valve_terminal.positions`, asked when it is placed and changed in its station view. A terminal without one
(every terminal of a part of one size, every terminal of a project made before) has its part's count, so the sample's
-201K1 (EX-VTM-8, a part of its own) reads the four positions its part gives. One function gives the count to every reader
(`ew_derive::position_count`, given the device; `ew_derive::valve_count` reads it from the project): the cells and
the box, the occupancy and EW-FL-013, the seating, the channels and their addresses, the plug pins, the station view
and the lists. EW-GEN-VTM-2 is made in 4 to 24 positions, its count 4 ("Valve terminal with PROFINET bus node, 4 to 24
valve positions"); EW-GEN-VTM-1 and the multipin EW-GEN-VTP-1 are of one size.

1. **The count.** A device's count is its `valve_terminal.positions` where its part's range holds it, else its part's
   count; a value outside the range, or under a part without one (a file written by hand), is not read. The part's
   count lies in its range and is the one a new terminal is offered. A range on a module with positions under a
   terminal (a sub-base) is not read: the module has its part's count.
2. **Asked on placing.** While a part made in a range hangs on the pointer (Fluid ▸ Place ▸ Valve terminal…'s A new
   terminal…, the device browser, Parts' Use it now, `place.pick`), the tool options card ([16a](16a-layout.md) §5.2)
   shows **Positions** with the range after it, "Positions [4] 4 to 24" ("Posities [4] 4 tot 24"), starting at the
   part's count. A digit typed while the box hangs on the pointer goes into the field, which takes the count when it
   is left (Enter, Tab, the press of the click on the page; never a keystroke at a time, as the card's other fields,
   doc 16a §5.2); on a fluid page the box drawn as positions then grows and shrinks with it, and the pointer's note
   counts positions ("8 positions"), not connection points. The click places the terminal with its count in the same undo step
   (`positions` of `box.black`, refused outside the range: a terminal's main function is its box, which `box.black`
   places and `device.place` does not); a part of one size shows no field. A
   value outside the range, or no whole number, stays in the field with the sentence under it: "EW-GEN-VTM-2 takes 4
   to 24 positions: type a whole number in that range." / "EW-GEN-VTM-2 heeft 4 tot 24 posities: typ een heel getal
   daartussen." The field keeps the keys then, wherever the click or Tab that left it went, and the pointer on the
   sheet does not take them, so the count is typed on; a click on the page places nothing and says the sentence;
   Escape gives the field its count back. A count whose box does not fit across the page's drawing area is drawn in
   parts on new pages after it (*A terminal over several pages*, rule 10; an A3 fluid page on the 4 mm grid holds
   eight cells of 5/2 valves); a script's `box.black` whose box does not fit is refused with how many fit: "12
   positions do not fit on 202: 8 do." / "12 posities passen niet op 202: 8 wel." On an electrical page the box does
   not grow with the count. New station…
   with such a head takes the count from its header's field (rule 3), written by Create.
3. **Changed later.** The station view's header shows the count beside the part: a field for a part made in a range
   ("Positions [8] 4 to 24"), typed in place as the tag is, else the words "4 positions" ([10](10-window.md), the
   station's view). It takes the count when it is left, by Enter, Tab or a click elsewhere, as every field of the
   window does ([16](16-panels.md) §6.3), and a count it refuses stays in it, as typed and with the keys. A new count is
   `valve_terminal.set_count {terminal, count, copies?}`, previewed in the Preview tab, one undo step; on a terminal
   of a part of one size it is refused: "-201K1 is made in one size: its part gives it 4 positions." / "-201K1 bestaat
   in één maat: zijn artikel geeft het 4 posities."
4. **Raising** adds empty positions above the count, with their channels (rule 6). A box drawn as positions grows to
   the right, as for a wider valve (`seat_reps`); the positions it has no room for where it stands go on new parts
   on new pages after it (*A terminal over several pages*, rule 11). A command that names no new pages (a script) is
   refused whole where a grown box would leave its page's drawing area or overlap another box, saying how many fit
   there: "10 positions of -202K1 do not fit on 202 where its box stands: 8 do." / "10 posities van -202K1 passen
   niet op 202 waar zijn box staat: 8 wel."
5. **Lowering** is refused whole while a position above the new count holds a valve or a blanking plate, which the
   sentence names: "Positions above 6 are not empty (-202K1-Q7, a blanking plate at 8): empty them first." /
   "Posities boven 6 zijn niet leeg (-202K1-Q7, een blindplaat op 8): maak ze eerst leeg." Else the positions above
   go with their channels, and the box shrinks.
6. **Channels and addresses.** A terminal gives on each position what its part's PLC section gives on each at the
   count that section is written for (its solenoid map's `plc.positions.count`, which Parts shows in the PLC group and
   does not type): its channels and its I/O width divided by that count, times the device's (EW-GEN-VTM-2 gives 8
   outputs at 4 positions, so 24 at 12, three bytes; a copy whose Positions is 8 gives 16 at 8), and its solenoid map
   holds for every position. A part of one size, whose section Save does not check so, gives its channels and its
   width unscaled, as written, where they do not divide evenly over that count. One derived reading of a module's
   channel count and I/O (`ew_derive::module_io`) serves channel instantiation (N1, whose trigger takes a changed
   count), the solenoid positions, address allocation (A1), the process image, the exports and the station view's
   Gives. Raising makes the new positions' channels in the same step; lowering deletes those of the positions it
   removes, the preview listing what one held (a symbol, a function text, a manual address) as a part change lists it
   (FR-PLC-053). Automatic addresses after the terminal's outputs move as A1 places them, the preview listing each,
   old → new, as the re-address preview does; a manual or frozen address stays.
7. **Multipin.** A multipin terminal has no channels: its count says which plug pins carry a solenoid. A pin of a
   position up to the count prints that position's text, a pin that only a position above it takes prints nothing,
   and the common is a pin no position of the range takes (`plug_pins` reads the pins up to the range's top).
8. **Replacing the part** (Replace on the head, `plc.set_module_part`) keeps the count where the new part's range
   holds it; else the terminal takes the new part's count, refused as rule 5 refuses while a position above it is
   held, and as rule 4 refuses where the box would grow out of its room (one check, `seat_with_room`, for both).

*What a person sees.* On the fluid page 202 he chooses Fluid ▸ Place ▸ Valve terminal…, A new terminal…, then EW-GEN-VTM-2: its
box hangs on the pointer with four cells, and the card reads "Positions [4] 4 to 24". He types 8; the box shows eight
cells, and a click places -202K1 with the toast "Placed -202K1 at 202-C1: 8 positions, all empty." Its view opens with
eight position cards, "Positions [8] 4 to 24" in the header and the head's row "16 DO · Q2.0–Q3.7". Later he types 12
there: 202 has room for eight, and the Preview tab draws positions 9 to 12 on a new page after 202; he cancels. He
types 6: the Preview tab lists positions 7 and 8 and the outputs Q3.4–Q3.7 that go; Apply. *His own terminal:* in
Parts he copies EW-GEN-VTM-2 and gives it his part number, Positions 8, Min. positions 8 and Max. positions 32;
placed, it offers "Positions [8] 8 to 32", and a typed 40 stays in the field with the sentence.

*What Parts shows.* A terminal part's sheet (the card Valve terminal, [07](07-pneumatic-parts.md) §5.14) has, in its
Pneumatics group, **Kind** (Bus node: its outputs are a station's, `plc.role` `station` with the positions map;
Multipin: plug pins, `fluid.pins`), **Positions** (`fluid.positions`, typed: the count a terminal of the part has, the
one placing offers), **Min. positions** and **Max. positions** ("Min. aantal posities", "Max. aantal posities":
`fluid.position_range`, both empty for a part of one size) and **Solenoids per position** ("Spoelen per positie"),
which writes one of the two usual patterns: one (solenoid 14 on output p, or on plug pin p + 1) or two (14 on output 2p
and 12 on 2p + 1, or on plug pins 2p + 1 and 2p + 2), a bus node's outputs that many per position (over the positions
its PLC section is written for, rule 6, else over Positions), a multipin's common on a pin of its own; another map
stays its raw field's. Save checks Positions, Fewest and Most together, whatever
order they were typed in: it refuses whole a Positions outside its range, at Positions ("A range of 8 to 32 positions
leaves out the part's 40: the part's count lies in its range."); a range on a part whose channels are not its solenoid
outputs alone, or do not divide evenly over the count its PLC section is written for (rule 6): "A range of positions
needs the same outputs on every position: 10 outputs do not divide over 4 positions." / "Een bereik van posities
vraagt evenveel uitgangen per positie: 10 uitgangen zijn niet over 4 posities te verdelen."; and a multipin range whose
top position needs a pin the plug lacks: "With 12 positions solenoid 12 needs plug pin 26: the plug has 25 pins." /
"Met 12 posities vraagt spoel 12 stekkerpen 26: de stekker heeft 25 pennen."

*What Kind makes of the part.* The question: which PLC data, which pins and which place in the lists does a terminal's
part have, given its Kind, Positions and Solenoids per position? One function of the sheet answers it (`terminal_follows`,
in the place of `terminal_kind_changed` and `terminal_outputs`), at each change of one of these or of Max. positions, and
writes the shape the starter's terminals have. So the picker, the placing, the box, the normalisers and the station's
view read a terminal made by hand as they read EW-GEN-VTM-1 and EW-GEN-VTP-1, with no rule of their own.

1. **Bus node.** A station with its outputs, which have **no pins** (`plc.pin_of` absent, the pin pattern a card offers
   not taken over: with one the part is a PLC card to every reader) and are deactivated while no solenoid takes them
   (`plc.unbound`). Its pins are its supply, L+ and M, given by the PLC group's supply fields and renamed there.
2. **Multipin.** No PLC section. Its pins are those `fluid.pins` names at every position up to Max. positions (else
   Positions), by their numbers, and one common, `COM`, given where the part has no pin that no solenoid takes. The
   common is the person's from then on: he names it as the data sheet does (25), and the count never renames it.
3. **A change** takes away the pins the function gave and gives no more, and adds those it gives now, also where the PLC
   form is empty (the early return of `pins_follow_plc` left the first kind's pins). A pin the person added or renamed
   stays, with what he typed at it; one that went and comes back has its row of Connection points again, a supply pin
   under the name L+ or M. The network port goes with the bus node and comes back with it.
4. **Category** is the starter's (Valve terminals) where the person chose nothing else. The card's presets for the
   PLC data go: it names Kind, Positions and Solenoids per position alone.
5. **Nothing on open.** A part opened and saved is written as it was; one that an earlier program saved with a pin
   pattern keeps it until one of the fields above is changed.

| Case, made on the card Valve terminal in Parts | Then |
|---|---|
| Bus node, 4, 6 and 12 positions, two solenoids; Save; Use it now on a fluid page | pins L+ and M; 8, 12 and 24 outputs; its cells on the pointer with Positions where it has a range; placed as its positions, in parts where the page holds fewer; no box of a PLC card |
| Valves put on its positions | each solenoid is driven by its output, no EW-FL-002; its station's view and the box name the same outputs |
| The box placed on an electrical page | L+ and M, to be wired; no pin 1 to 8, and Clamp check asks of two pins |
| Kind Multipin, 4, 6 and 12 positions, two solenoids and one | pins 1 to 8, 12 and 24, or 1 to 4, 6 and 12, and COM; each pin of the plug prints its position and solenoid, COM the common |
| Multipin of 4 positions, COM renamed 25, a clamp typed at 3; then 6 positions | 1 to 12 and 25; the clamp stands at 3 |
| Bus node to Multipin and back, a pin FE added first | FE stays through both; the others are the kind's alone; the network port is there again |
| EW-GEN-VTM-1, EW-GEN-VTM-2 and EW-GEN-VTP-1 placed; a copy of each opened and saved | as before, to the byte; the sample's lists and pages unchanged |

*What feeds a solenoid.* The question of EW-FL-009: which pins feed a solenoid inside a terminal? One function answers it
(`solenoid_feed`, in the place of `load_supply`): on a multipin the plug pin that `solenoid_pin` names, judged as a coil's
own pin is; on a bus node the L+ of a `load` supply group, of the bound channel's module or the first device above it,
and where none is named the pins of the terminal that carry L+. Parts and the starter name no `load` group, so that is
the usual case. Of several such pins the program does not know which feeds the valves: a finding only where none fits.

| Case | Finding |
|---|---|
| A 24 V DC valve on EW-GEN-VTM-1 and on a bus node made in Parts, L+ on 24 V DC; on 48 V DC; on 230 V AC | none; EW-FL-009 at the valve, naming the L+ pin; the same |
| The same valve on EW-GEN-VTP-1, the pin of its solenoid on 24 V DC; on 230 V AC; the pin of an empty position on 230 V AC | none; EW-FL-009, naming the plug pin; none |
| Two L+ pins, 24 V DC and 48 V DC, no `load` group; the sample | none; no new finding |

*Stored and derived.* Stored are the part's `fluid.position_range {min, max}` (optional, absent for one size) and the
device's `valve_terminal.positions` (optional, absent for the part's count, the aspect typed for it, §2.7), both
additive within the format (ADR-0011 amendment 10) with a `format-variant` line in the release notes; the clipboard
copies the aspect with its device. The cells, the channels' count, the I/O width and the pin texts are derived. No
rule is new: EW-FL-013 judges positions against the device's count, so a valve above it (a file edited by hand) is
its out-of-range position.

**A terminal over several pages.** A terminal of more positions than a fluid page holds is drawn in **parts**, as a
PLC card wider than its page is drawn in shares on pages of its own ([10](10-plc-behaviour.md) §3.6): each part a box
drawn as its positions, holding a run of consecutive positions on a fluid page of its own, and the terminal still one
device with one tag. Its new pages are numbered by the card's rule, and its plan, its preview and its toast say it in
the card's words. What is the terminal's own: where a part begins is stored on its box (a box of cells carries no
pins that would say it, as a card's share does), the supply end is drawn once, the cut edges carry marks, and each
valve is seated in the part that holds its position.

1. **A part.** A box drawn as its positions may carry the position it begins at, `slots.first_position`
   (`BoxSlots.first_position`, optional, from 1). The terminal's cells are counted from 1 left to right as
   `terminal_cells` lists them: on a terminal whose positions are its own these are its positions; on one whose cells
   stand on modules of positions (a project made before) the count runs on through the modules, and the cells keep
   printing their module's numbers. A terminal is **split** while one of its boxes carries a first position; each such
   box is a **part** and holds the cells from its first position up to the cell before the next part's, the last part
   up to the terminal's last cell. Where a part ends is never stored: it is where the next one begins, so every cell
   stands in one part, and a raised count or an added module grows the last part. A box without a first position holds
   every cell, as before: a terminal drawn in one box, or in several boxes none of which carries one, is drawn, seated
   and checked as before.
2. **The parts in order.** Of a split terminal every box drawn as its positions is a part, the parts begin at 1 and
   rise, and each stands on a fluid page of its own; EW-FL-021 reports a project that breaks this (rule 13), and no
   way of the window makes one but a copy of a page that holds a later part, whose copied terminal is drawn in one
   part beginning there (a script's `rep.move` of a part's box onto another part's page makes one too).
   `valve_terminal.draw_parts` gives the beginnings to the terminal's boxes in ID order, so the box that drew the
   terminal before it was split keeps position 1, and a split moves no tag, cross-reference or Go to target
   (`MainRep` takes the lowest ID). `box.black` that would give a split terminal a box drawn as its positions without
   a first position is refused: "-201K1 is drawn in parts: Move part to page moves a part." / "-201K1 is in delen
   getekend: Deel naar pagina verplaatst een deel."
3. **The drawing of a part.** Its frame (`SlotFrame`) lays out the cells of the part alone, each as wide as its valve
   needs (a 5/3 valve) and numbered as before. The supply end stands only on the part that begins at 1; another part
   begins with its first cell at its left edge. A **cut edge** (the right edge of every part but the last, the left
   edge of every part but the first) is a break line: the outline's side there runs straight with one zigzag across
   the middle of the sub-base, the zigzag of an assembly overview's break mark
   ([§5.5](11-algorithms-outputs.md#55-assembly-overview-generation) step 5), inside the cell's width, written into the
   box's outline by `seat_reps` as the outline is written today. The sub-base and the galleries 1, 3 and 5 run to the
   cut edge, and no straight line closes the sub-base there. Under the terminal's tag and part number every part
   prints its positions, "positions 9–16" ("posities 9–16"; one cell: "position 17" / "positie 17"), in the part
   number's style and the language the pages print. The galleries are derived from the position order, not from the
   drawing (§5.2): air at the supply reaches the last position on the last page, and EW-FL-010 works unchanged.
4. **The mark.** At each cut edge, under the box's bottom edge, a text names the place of the other part's nearest
   cell as a cross-reference names a place (the page and the frame cell its valve point stands in): at a right edge
   "→ 202-D2", ending at the edge; at a left edge "201-D15 →", starting at it. The arrow points right on both, as the
   manifold runs and as a page link's arrow does. It is a link both ways: a click in the window shows the other part's
   page with that cell in the middle of the view, ringed (the link's target is the valve standing in that cell, else
   the other part's box), and the PDF links it. A wider cell at the edge (a 5/3 valve) moves the edge and its mark;
   the mark never widens the part. It stands half a grid step under a seated valve's tag (rule 5), in the cells'
   number style. Derived, never stored. Every part prints the terminal's cross-reference to its other drawings, the
   list the whole terminal prints (its electrical side, its bus page, its assembly overview), each item a link to the
   same drawing, so a reader of any part's page finds the electrical side from there; it lists none of the other
   parts, which the marks name. The list stands as a drawn box's does ([06a](06a-texts-window.md)), on a line of its
   own beside the tag, the part number and the positions, which the layout places clear of the sub-base and every
   other text. The other drawings name the first part's place ("(201-E1)"): the part that begins at 1 keeps the lowest
   ID, the box that drew the terminal before it was split (rule 2), where its supply end and the start of its
   galleries stand.
5. **Seating per part.** `seat_reps` seats each part alone: on a part's page a valve of a position it holds moves
   into its cell; a valve drawn on no page is drawn in the cell of the part that holds its position (on a terminal not
   split, in the first box as before); the supply drawn on no page is drawn in the supply end. A valve drawn on a
   part's page whose position another part holds stays where it is, and its cell names it with its place, as a valve
   drawn elsewhere is named. The cell widths, `unfit_box` and the page's cells (`page_valve_cells`) read a part's
   cells alone. Where a part is deleted, its box or the page it stood on, the part before holds its cells and is
   seated in the same step, its frame grown over them; a valve whose symbol stays on the page of the deleted box
   stays there, named in its cell. A valve standing in its cell, on any box drawn as its positions, prints its tag
   centred under its cell, two grid steps under the box's bottom edge, unless the person has placed the tag. Where the
   whole tag of one valve of the box is wider than its cell, all of them print its end alone ("-Q1" of
   "-VT_CLAMP_201-Q1"), in a cell that names a valve drawn elsewhere too: the box prints the terminal's tag, which is
   the rest. A tag is cut only where the rest begins with its own "-": a valve with a name of its own, also one that
   merely begins like the terminal's ("-201K10_CLAMP" at -201K1), prints it whole, and EW-CORE-075 names it where it
   lies on its neighbour's. The tubes leave the valve upwards, and its tag beside them found no clear place but on the
   galleries and the cell numbers, which the layout reads as a frame alone.
6. **Flowing on.** One rule lays out the parts wherever the window proposes them. From a given part on, each part
   holds as many cells from its beginning as fit where it stands (`unfit_box`'s fit: the page's drawing area and the
   other boxes, a 5/3 valve's wider cell counted), and the next part begins at the cell after: on the page of the
   next part there is, at its place, else on a new page after the page before (rule 7), at the first part's place.
   The flow ends at the terminal's last cell; a part left over goes with its box, and its page as rule 7 step 4 says.
   The parts before the given one keep their beginnings.
7. **The command.** `valve_terminal.draw_parts {terminal, parts: [{first, page?, number?, title?}], keep?}` draws a
   terminal drawn as its positions in the parts `parts`, each beginning at its `first`; one part is the terminal in
   one box again, its box without a first position (Join the drawing). A part with `page` stands on that page; a part
   without it on a new fluid page with folio number `number` and title `title`, made straight after the page of the
   part before (the first part's: after its own page) as `rep.move_to_new_page` makes a page: in its section, with
   its frame, grid and structure. The window finds the numbers first by the rule of a card's further pages
   (`card_folios`: the next free number after the page before, inside its section's range); without `number` the
   command finds it by the same rule. A new page takes the title of the page before, so a moved cut changes no
   title. `keep` is `rep.move`'s: the forms of the interruption points that keep a tube (rule 9), which the window
   sends. A box keeps its place where it stays on its page; a part on another page stands at the first part's place
   (the top-left corner), moved inside that page's drawing area by whole grid steps where it is narrower. Previewed
   in the Preview tab (a bulk card), one undo step, in this order:
   1. the parts are checked, and refused whole as rule 8 says;
   2. the new pages are made; the terminal's boxes in ID order take the beginnings in order, a box moving to its
      part's page where it stood on another, a box made for each part beyond them (`box.black` of the main function,
      as Draw on a fluid page makes another drawing), a box left over deleted;
   3. each valve whose cell now stands on another page than its symbol moves into it there (`rep.move`), its tubes
      as rule 9 says, and every part is seated (rule 5);
   4. each page a part left that holds nothing at all after goes, as the pages of a card's Move to page go
      (`rep.move_shares`), named in the preview; a page that holds anything else stays, with its title. A new page
      numbered as the next free number after the page before takes a lower number a page that went gave up, where
      that is then the next free one: a part alone on 214 moved to a new page after 213 goes on a new 214, no gap
      left.

   Its notices are the preview's lines: each part, "Positions 9–16 on 202" ("Posities 9–16 op 202"; a new page:
   "Positions 9–16 on a new page 202" / "Posities 9–16 op een nieuwe pagina 202"); each valve that moves, "Position 8:
   -201K1-Q8 moves to 202" ("Positie 8: -201K1-Q8 gaat naar 202"); each tube of rule 9; each page that goes. The toast
   is the card's: "-201K1 is drawn on 201–204." with Undo.
8. **Refused**, whole, with nothing written:
   - a device drawn as its positions on no fluid page: "-201K1 is drawn as its positions on no fluid page: draw it on
     one first." / "-201K1 is op geen fluïdumpagina als zijn posities getekend: teken het eerst op een.";
   - parts that do not begin at 1 and rise within the cells: "The parts of -201K1 begin at position 1, each after the
     one before, within its 32 positions." / "De delen van -201K1 beginnen op positie 1, elk na het vorige, binnen
     zijn 32 posities.";
   - a page that is no fluid page: "Page 105 is no fluid page: a valve terminal's positions are drawn on a fluid
     page." / "Pagina 105 is geen fluïdumpagina: de posities van een ventieleiland staan op een fluïdumpagina.";
   - two parts on one page: "Two parts of -201K1 would stand on 202: a page holds one part of a valve terminal." /
     "Twee delen van -201K1 zouden op 202 staan: een pagina bevat één deel van een ventieleiland.";
   - a part that would leave its page's drawing area or stand on another box (`unfit_box`): "Positions 9–16 of -201K1
     do not fit on 202 where the part stands: 7 do." / "Posities 9–16 van -201K1 passen niet op 202 waar het deel
     staat: 7 wel.";
   - no free page number for a new part: "The section of page 204 has no free page number after it for a part of
     -201K1." / "De sectie van pagina 204 heeft daarna geen vrij paginanummer voor een deel van -201K1.";
   - a folio another page has, and a tube that cannot be kept: as `page.new` and `rep.move` refuse them.
9. **The tubes of a valve that moves.** Its ports 1, 3 and 5 end on the sub-base and take no tube. Each tube at a
   working port:
   - whose other end stays on another page is kept as a pair of fluid interruption points, as `rep.move`'s `keep`
     keeps a wire ([06](06-commands-connecting.md) §3.4), one tube through the pair (§5.1). The line made
     on the valve's new page is numbered there by N-FL-5, and that is the tube's number on both pages and in the lists,
     as every tube continued through a pair has the number of its line at the target point. The new line
     takes the line's kind and tube, a typed length of 0 mm where the line's length was typed (§5.4 sums a tube's
     lines), and the fitting of the valve's end, which the line that stays gives up. A length that was an estimate
     stays the same estimate: §5.4 takes it between the locations of the tube's two ends, and the pair joins the tube
     without making an end of it (§5.1). The preview says it: "Tube 201.3
     to -201M8:A continues through the pair IP-3 and is numbered 202.4 now." / "Slang 201.3 naar -201M8:A loopt door
     via het paar IP-3 en heeft nu nummer 202.4.";
   - whose line runs through such a pair to an end on the page the valve goes to is drawn whole there again: the
     pair and the line at the valve's side go, and the far line ends at the valve's port with its own number, its
     route dropped for Route to draw; what was set on the tube, its length, its tube, a number of one's own and the
     valve end's fitting, stays with it ([11](11-concepts-rules.md) §2.4 rule 9). "Tube 202.4 to -201M8:A is drawn
     whole on 201 again: the pair IP-3 goes." / "Slang 202.4 naar -201M8:A is weer heel getekend op 201: het paar IP-3 vervalt.";
   - whose pair has another target, a supply taken to a second place, keeps the pair, which would leave that place
     without a source: the target point at the valve's port goes along with the valve. "The tube at -201K1-Q8:2 keeps
     the pair IP-3: its source has another target too." / "De slang aan -201K1-Q8:2 houdt het paar IP-3: de bron heeft
     nog een doel." A target point at the port goes along likewise where the valve goes on to a third page.

   The cylinder stays where it is drawn, and so do its sensors and their marks. An actuator's column drawn from a
   cell (Drive a cylinder, [§7](11-algorithms-outputs.md#7-ui-and-ux-touchpoints)) stands above the cell on the page
   of the part that holds it, and stays where it is when a cut moves the valve.
10. **The proposal on placing.** While a terminal drawn as its positions hangs on the pointer (every path of rule 2 of
    the count, and Draw on a fluid page… of its view, `fluid.draw_terminal`) and its cells do not fit across the
    page's drawing area:
    - the ghost is the first part, as many cells as fit across the drawing area beside the supply end, at the pointer
      moved inside the drawing area; the other parts flow on from it (rule 6) on new pages after this one (an A3 fluid
      page on the 4 mm grid holds eight cells beside the supply end, so 32 positions take 201 and three new pages);
    - the prompt line ends with the plan in the card's form: "part EW-GEN-VTM-2: positions 1–8 here, 9–32 on 3 new
      pages after 201." / "artikel EW-GEN-VTM-2: posities 1–8 hier, 9–32 op 3 nieuwe pagina's na 201." (a terminal
      that exists, by its tag); where the section has no free number for each new page it says the card's sentence
      instead ("… no room for 3 new pages after 201 in section 2, so a click draws nothing."), and a click places
      nothing;
    - the click, or Enter, places the first part (`box.black` with its first position) and draws the others in the
      same undo step (`valve_terminal.draw_parts`), as a card's further shares are drawn; the toast names the pages
      with Undo. A click whose first part would stand on another box is refused as before.

    The positions are empty when a terminal is placed, so no other split is offered then: the parts are chosen in the
    station's view (rule 12), once the valves are known.
11. **Raising and lowering** (rules 4 and 5 of the count). Raising grows the last part (rule 1). Where it no longer
    fits where it stands, `valve_terminal.set_count` with `new_pages: [{number, title}]` flows on from the last part
    (rule 6) onto those pages, which the window numbers by `card_folios`, and the preview lists the parts; so a
    terminal of 24 positions on 201 to 203 raised to 28 draws 25–28 on a new page after 203, and nothing on 201 to
    203 moves. Without `new_pages` it is refused with how many fit, as today. Lowering takes the positions off the
    last parts; a part that would begin past the new count goes with its box, and its page as rule 7 step 4 says.
    Replacing the part (rule 8 of the count) keeps refusing a count the parts cannot hold where they stand.
12. **In the station's view** ([10](10-window.md), the station's view), where the parts are chosen:
    - under the facts line a split terminal has a line of its parts, "Drawn in 4 parts: 201 (1–8), 202 (9–16), 203
      (17–24), 204 (25–32)" ("Getekend in 4 delen: …"), each folio a link to its part;
    - the positions table's **Drawn on** of a position names its cell's place ("202-D2"), a link to it, for every
      position of a terminal drawn as its positions, an empty one too; a heavier line divides two parts;
    - a position's row menu holds, after its other entries, these, each one `valve_terminal.draw_parts` previewed in
      the Preview tab, Apply one undo step:
      - **Start a part here** ("Hier een deel beginnen"), on a position that does not begin its part: a part begins
        at it, and the parts flow on from it (rule 6) over the pages of the parts after it, then new pages;
      - **Move to the previous part** ("Naar het vorige deel"), on the first position of any part but the first, and
        **Move to the next part** ("Naar het volgende deel"), on the last position of any part but the last: the cut
        moves by that position, or by every position of a range of rows that begins or ends a part; a part so
        emptied goes with its page as rule 7 step 4 says;
      - **Move part to page** ("Deel naar pagina"), a list beside it: the project's fluid pages that hold no part of
        the terminal (the part's own page is where it stands already), then "A new page after 202" ("Een nieuwe
        pagina na 202");

      an entry whose result rule 8 refuses is greyed with its sentence, and Apply's toast is rule 7's;
    - the head's menu in the view and the box's menu on a page hold **Join the drawing** ("De tekening
      samenvoegen"), greyed where the positions do not fit the first part's page, with rule 8's sentence;
    - the box's menu holds a row's entry on a cut cell, after the position's own entries (Drive a cylinder among
      them): Move to the next part on a part's last cell, Move to the previous part on a part's first;
    - To do lists EW-FL-021's findings on the terminal, each with its fix as its button.
13. **EW-FL-021** "Valve terminal not drawn whole" ("Ventieleiland niet heel getekend",
    [§6](11-algorithms-outputs.md#6-check-rules-the-ew-fl-pack)) reports a terminal drawn as its positions with a box
    that leaves its page's drawing area where it stands (a 5/3 valve filled into a full part, a module added, a count
    raised by a script), split or not, and a split terminal whose boxes break rule 2 (a copy of a page that holds a
    later part, a file edited by hand, a box an older program added, or a part's box a script moved onto another
    part's page). Its fix **Continue the drawing** ("De tekening voortzetten") is one `valve_terminal.draw_parts`: the
    parts in the order of their beginnings, a part holding no cell and a box without a first position left out (their
    valves are seated in the parts), and the parts flowing on (rule 6) from the first one that does not fit, or from
    position 1 where the first part begins later. A finding on a position of a split terminal (EW-FL-013's empty
    position too) shows the box of the part that holds it.

*What a person sees.* He copies EW-GEN-VTM-2 in Parts as VT-32 with Max. positions 32. On the fluid page 201 he places
it with Positions 32: the ghost shows eight cells, and the prompt line reads "part VT-32: positions 1–8 here, 9–32 on 3
new pages after 201." He clicks: 201 holds positions 1 to 8 with the supply end, and the new pages 202, 203 and 204,
each titled "Pneumatics" as 201 is, hold the rest at the same place; the toast reads "-201K1 is drawn on 201–204." He
pastes thirty part numbers into the positions table, and the valves stand in their cells on their parts' pages.
Station 1 of his machine has six valves, so he chooses Start a part here on position 7: the preview lists "Positions
1–6 on 201", the parts flowing on over 202 to 204, and onto a new page 205 where those cannot hold them all, and each
valve that changes page; Apply. On 201 the right edge reads "→ 202-D2", on 202 the left edge "201-D15 →". Station
3's valves he wants on a page of his own, 206: Move part to page ▸ 206 on the first position of part 3 puts it on 206
at the place it had on 203, and 203, which then holds nothing, goes, as the preview said. He draws the cylinders above
their valves. A last valve of station 2 belongs to station 3 after all: Move to the next part on it moves it to 206,
where part 3 has a cell to spare, and its cylinder's two tubes continue from 202 through pairs of interruption points,
as the preview listed. Later he fills a 5/3 valve into the last position of part 3, and the part grows past 206's
right edge: To do reads EW-FL-021's sentence with Continue the drawing, whose preview moves that position on to the
next part, and the parts after it on as far as they need. The configuration list's Drawn at column names each
position's place.

*Stored and derived.* Stored is a box's `slots.first_position` (optional, absent: every cell), additive within the
format (ADR-0011 amendment 10) with a `format-variant` line in the release notes; a part's outline is written as every
box's is. Derived: where a part ends, the parts' frames and cells, the cut edges' marks and their links, the line
"positions 9–16", the places in the station's view and the configuration list, the proposal and EW-FL-021. A project
with one box per terminal, or several boxes without a first position, reads and draws as before. An older program
reads every part as holding every position: it keeps the first position as an unknown member and draws every cell
from each part's corner; it need not open a newer project.
