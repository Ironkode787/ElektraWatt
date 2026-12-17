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
    fitted (planned position, no valve supplied: no BOM line, no EW-FL-001, its coils' channels deactivated);
  - `Blank`: a `BlankingPlate` child;
  - `Empty`: no child, reported by EW-FL-013.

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
the first chosen. The box's menu lists, on a cell, that position, and on its body every position, each under a heading
("Position 2: empty") with Fill…, Replace…, Empty and Blanking plate; the terminal's kind is a heading too. A page drawn
before stays as it is: `valve_terminal.draw_slots {rep}` (Draw as slots, previewed) redraws a free
box as its positions. A box drawn as its positions is not reshaped (`box.reshape` refuses it).

A filled position shows its valve however it was filled. A valve stands in its cell with its
working ports 2 and 4 on the cell's top edge, where a tube leaves upwards; the sub-base is four grid steps high and
draws the galleries 1, 3 and 5 as lines through every position (`ew_derive::GALLERY_PORTS`), each valve port that ends
on it joined to its own gallery with a dot, the cell numbers under them. `seat_reps` makes the valves' functions first
(as N-FL-1 makes them), then draws, on the terminal's first box drawn as its positions, every valve drawn on no page in
its cell and the terminal's supply in the supply end: a terminal without a supply plate gets a supply function of its
own (an auxiliary function on the supply FnDef, `ew_derive::is_supply_def`, drawn with the symbol's `ports`
arrangement, so the tag is printed once), whose ports 1, 3 and 5 feed the galleries (`galleries`, `terminal_supply`)
and take a tube; EW-FL-010 then points at a port that exists. `valve.add` seats as the other position commands do;
emptying a position deletes the valve with its symbols. A symbol is drawn only when the project embeds one for the
page's grid (`cell_symbol`): the window sends the starter symbols with every command that fills a position or draws the
box (`Session::cell_copies`). A valve drawn on another page stays there; its cell prints its tag and the place of its
symbol (`(202-B3)`), a jump to it. A project made before: `valve_terminal.draw_valves {terminal, copies?}` (Draw its
valves in the terminal: the terminal's menu, its station view's To do, and the quick fix of EW-CORE-047 for a valve of
a terminal drawn as its positions) draws what is missing and moves valves an earlier build seated lower;
`valve_terminal.draw_slots` takes `copies` too. A position is as wide as its valve needs: a cell is the pitch wide, and
a valve whose symbol on the box's page is wider (a 5/3 valve, fifteen steps) takes its width and a step to spare
(`SlotFrame::with_cells`, `ew_derive::box_frame`); `seat_reps` gives the box the outline of those cells, its corner kept,
so it grows to the right, and the valves of the cells to its right move with their tubes; the sub-base and the cell
numbers follow. A terminal drawn before keeps its place. The starter parts hold a 5/3 valve for a terminal,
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
-201K1 (EW-GEN-VTM-1) reads four positions as before. One function gives the count to every reader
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
   Escape gives the field its count back. A count whose box does not fit the page's drawing area is refused at the click with how many fit:
   "12 positions do not fit on 202: 8 do." / "12 posities passen niet op 202: 8 wel." (an A3 fluid page on the 4 mm
   grid holds eight cells of 5/2 valves); on an electrical page the box does not grow with the count. New station…
   with such a head takes the count from its header's field (rule 3), written by Create.
3. **Changed later.** The station view's header shows the count beside the part: a field for a part made in a range
   ("Positions [8] 4 to 24"), typed in place as the tag is, else the words "4 positions" ([10](10-window.md), the
   station's view); unlike the tag, it takes the count when it is left by a click elsewhere or Tab too, as the placing
   card's field, and a count it refuses stays in it, as typed and with the keys. A new count is
   `valve_terminal.set_count {terminal, count, copies?}`, previewed in the Preview tab, one undo step; on a terminal
   of a part of one size it is refused: "-201K1 is made in one size: its part gives it 4 positions." / "-201K1 bestaat
   in één maat: zijn artikel geeft het 4 posities."
4. **Raising** adds empty positions above the count, with their channels (rule 6). A box drawn as positions grows to
   the right, as for a wider valve (`seat_reps`), and the command refuses whole where a grown box would leave its
   page's drawing area or overlap another box, saying how many fit there: "10 positions of -202K1 do not fit on 202
   where its box stands: 8 do." / "10 posities van -202K1 passen niet op 202 waar zijn box staat: 8 wel."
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
   held, and as rule 4 refuses where the box would grow out of its room (one check, `seat_counted`, for both).

*What a person sees.* On the fluid page 202 he chooses Fluid ▸ Place ▸ Valve terminal…, A new terminal…, then EW-GEN-VTM-2: its
box hangs on the pointer with four cells, and the card reads "Positions [4] 4 to 24". He types 8; the box shows eight
cells, and a click places -202K1 with the toast "Placed -202K1 at 202-C1: 8 positions, all empty." Its view opens with
eight position cards, "Positions [8] 4 to 24" in the header and the head's row "16 DO · Q2.0–Q3.7". Later he types 12
there, and it is refused: 202 has room for eight. He types 6: the Preview tab lists positions 7 and 8 and the outputs
Q3.4–Q3.7 that go; Apply. *His own terminal:* in Parts he copies EW-GEN-VTM-2 and gives it his part number, Positions
8, Fewest positions 8 and Most positions 32; placed, it offers "Positions [8] 8 to 32", and a typed 40 stays in the
field with the sentence.

*What Parts shows.* A terminal part's sheet (the card Valve terminal, [07](07-pneumatic-parts.md) §5.14) has, in its
Pneumatics group, **Kind** (Bus node: its outputs are a station's, `plc.role` `station` with the positions map;
Multipin: plug pins, `fluid.pins`), **Positions** (`fluid.positions`, typed: the count a terminal of the part has, the
one placing offers), **Fewest positions** and **Most positions** ("Minste posities", "Meeste posities":
`fluid.position_range`, both empty for a part of one size) and **Solenoids per position** ("Spoelen per positie"),
which writes one of the two usual patterns: one (solenoid 14 on output p, or on plug pin p + 1) or two (14 on output 2p
and 12 on 2p + 1, or on plug pins 2p + 1 and 2p + 2), a bus node's outputs that many per position, a multipin's common
on the plug's last pin; another map stays its raw field's. Save checks Positions, Fewest and Most together, whatever
order they were typed in: it refuses whole a Positions outside its range, at Positions ("A range of 8 to 32 positions
leaves out the part's 40: the part's count lies in its range."); a range on a part whose channels are not its solenoid
outputs alone, or do not divide evenly over the count its PLC section is written for (rule 6): "A range of positions
needs the same outputs on every position: 10 outputs do not divide over 4 positions." / "Een bereik van posities
vraagt evenveel uitgangen per positie: 10 uitgangen zijn niet over 4 posities te verdelen."; and a multipin range whose
top position needs a pin the plug lacks: "With 12 positions solenoid 12 needs plug pin 26: the plug has 25 pins." /
"Met 12 posities vraagt spoel 12 stekkerpen 26: de stekker heeft 25 pennen."

*Stored and derived.* Stored are the part's `fluid.position_range {min, max}` (optional, absent for one size) and the
device's `valve_terminal.positions` (optional, absent for the part's count, the aspect typed for it, §2.7), both
additive within the format (ADR-0011 amendment 10) with a `format-variant` line in the release notes; the clipboard
copies the aspect with its device. The cells, the channels' count, the I/O width and the pin texts are derived. No
rule is new: EW-FL-013 judges positions against the device's count, so a valve above it (a file edited by hand) is
its out-of-range position.
