# Fluid power: actuators and their sensors

A chapter of [Fluid power](11-fluid-power.md), whose table says where each section lives.

---

### 3.4 Actuators and their sensors

An **actuator** is a device with a function on a FnDef whose first category is `CylinderFluid` (the cylinders,
grippers, semi-rotary and rodless drives, the starter's and a person's own), or a device a sensor is mounted on. A
**cylinder sensor** is a device of its own (its letter B from its category, its own tag, part and state)
**mounted** on an actuator at a **position**: *retracted* (Ingetrokken, the end of port A), *extended*
(Uitgeschoven, the end of port B; the far end of an actuator with port A alone) or *intermediate n* (Tussenstand n).
It is drawn as the pressure switch is, a main
function on the fluid page with an electrical function beside it, and it reaches the PLC as a solenoid does (§3.1),
turned round: a solenoid takes an output, a sensor gives an input, **wired** (its electrical symbol drawn on an
electrical page and wired through terminals to an input) or **plugged** (into an input of a station, nothing drawn,
[10](10-plc-behaviour.md) §3.3). Both ways stand in one project, and a sensor changes way in one step (FR-FLU-035).

**The rules.**

1. **The mount** is `DeviceLink {from: the sensor, to: the actuator, kind: "senses", at}` with `at` `"retracted"`,
   `"extended"` or `{"intermediate": n}`, n ≥ 1. An actuator holds one sensor per position; a sensor is mounted once.
   `at` is an optional member read with kind `senses` only; a program that does not know the kind keeps it and `at`
   in `extra`. Deleting either device deletes the link.
2. **A mountable sensor** is a device whose main function is on a **mark FnDef**: a FnDef without connection points
   whose categories hold `CylinderSensor`. A part is mountable when its template's main entry is on one. The mark
   takes none of the part's pins ([03](03-devices-tags.md) "CP instantiation"): they are its other functions'. The
   sensor's **electrical function** is its first other function whose FnDef has physical electrical CPs; a part
   without one is plugged only. The starter content brings:
   - `ew.fn.cylinder-sensor` "Cylinder sensor mark" / "Cilindersensormarkering": categories `SensingPosition`,
     `CylinderSensor`; contact kind `pole`; no CPs;
   - `ew.iso.cylinder-sensor`, its symbol (`tools/iso1219/symbols.py`): a 6 mm square standing on its foot with a
     diamond inscribed (ISO 1219-1's sensor), the insertion point at the middle of the foot, no connection point, the
     text slots beside the square on its outer side, top to bottom `tag`, `plc_address`, `xref` (the tag in the
     `data.small` style of the address under it, so that the block of three is no wider than its longest line needs,
     rule 3; the cross-reference in `xref.device`, as every device's), and under them the `function_text` slot every ISO symbol has ([07a](07a-symbol-design-standard.md), placed
     by hand), left out of the arrangement `mark` that the marks are drawn with;
   - an `xref` slot under the tag of `ew.iec.proximity-sensor-pnp` and its QET twin (a new version of each);
   - the part **EW-GEN-CYS-1** "Cylinder sensor, magnetic, PNP, three-wire, normally open, M8 plug" /
     "Cilindersensor, magnetisch, PNP, driedraads, maakcontact, M8-steker": template
     [`ew.fn.cylinder-sensor` (main), `ew.fn.proximity-sensor-pnp`]; pins BN (+24 V, M8 pin 1), BU (0 V, pin 3) and
     BK (the signal, pin 4); contact `no` from BN to BK; its rated voltage, 24 V, in its technical data, where
     EW-CORE-065 wants a rating (its description is a noun phrase).

   A sensor of one's own is a part made in Parts as a device with symbols ([07](07-place.md) §5.5) whose Drawn as
   lists the mark first and its electrical piece after it.
3. **The mark's place** is derived from the actuator's main representation; only the mark's representation is
   stored, as any symbol's:
   - **the side**: the side of the actuator's outline opposite port A's direction; when port B points the other way
     (ports at the two ends: a rodless drive), the outline's top as the symbol is drawn before turning;
   - **along the side**: the retracted mark centred on port A's coordinate along the side, the extended on port B's
     (one port: half a mark from the outline's far end); ports less than a mark and a grid step apart put the two at
     the outline's ends;
   - **away from it**: the foot one grid step beyond the outline or beyond the actuator's texts that **run along that
     side**, whichever lies further: its tag and function text, each taken as a box at its slot or where its override
     puts it, as the fit of Drive a cylinder takes it ([11-drive-cylinder](11-drive-cylinder.md) rule 11: an em high
     and 0.6 em per character wide, on the side of its anchor its alignment and the turn put it; the place is derived
     without measuring the font), counted where the box lies across the marks' span along the side (a text beside the
     outline lifts no mark) and its lines run parallel to the side (a level text over a lying cylinder, as Drive a
     cylinder writes them, or one turned a quarter beside a standing cylinder). A text whose lines run away from the
     side (the level tag and function text beside a standing cylinder) lifts no mark: it would lift the marks by its
     length, past the actuator's own room and onto a neighbour one valve cell away, so the marks stand beside the
     outline and the text, a label of the actuator, leaves its first place for them as any label does where something
     stands ([06a](06a-texts-window.md) §5.3). The place is derived from the actuator alone, never from what else
     stands on the page. Intermediate marks one row further out (the mark's height and a grid step), spread evenly
     between the retracted and the extended place;
   - the square stands away from the actuator, its texts on its outer side along the side (the retracted mark's
     towards port A's end, the others' towards the other end; the mark mirrored for it), on the page's grid, with no
     line to the actuator;
   - **its texts are one block**: tag, address and cross-reference keep their order and their alignment, and the text
     placer never moves one of them alone ([06a](06a-texts-window.md) §5.2). Its places come from the mark's square
     as it stands on the page, turned and mirrored, never from its symbol's slots: the lines level, one under the
     other, aligned at the edge they start from. The block's first place is **beside the square on its outer side**,
     the way the mark's texts run, which N-FL-6 sets away from its cylinder's middle along the side, a quarter grid
     step off: beside a right side with the tag above the square's top, beside a left side with the tag at the
     square's middle (so that the blocks of two neighbouring columns of Drive a cylinder, meeting between them, stand
     at different heights: [11-drive-cylinder](11-drive-cylinder.md) rule 9), the other lines under it; beside
     its top or its foot (the actuator turned a quarter) running away from the actuator. Where that place meets
     another mark, another mark's block or any other symbol or text of the page, a block beside a left side is tried
     beside it once more with its tag above the square's top, as beside a right side: the tag of a cylinder in the
     field prints its location and starts left of the outline (+FLD-201M3,
     [11-drive-cylinder](11-drive-cylinder.md) rule 9), where it would touch the third line of a connected retracted
     sensor. Else the block stands **above its mark**
     on the page: one grid step beyond its first place (past the texts beside the neighbouring marks, whose tags rise
     above the squares), starting over the square's edge nearer its cylinder's middle and running as beside, so that
     it stands over its own mark and reads as its own, not as the neighbour's it runs towards. A block whose first
     place is above its square already has no other. Where that place is taken as well, a block over a mark that stands
     above its cylinder goes up to four steps higher, past the texts of a neighbour that stands higher than its own mark
     or whose own block went up. Where these are taken too, the block stays beside
     the mark and the check names it (EW-CORE-075 on a text, EW-CORE-076 on a symbol) for the person to move. Of two
     blocks that meet, the one the text placer comes to first keeps its place: the mark higher on the page, then the
     one further left ([06a](06a-texts-window.md) §5.3), whatever order the commands came in. On the sample's page 201
     the extended mark of -201M1 and the retracted mark of -201M2 face each other across a gap too narrow for both
     blocks: -201B2's stays beside its mark and -201B3's stands above its own. The other way round is the same picture
     mirrored, so the rule that needs nothing beyond the placer's order is kept. With -201M1 mirrored its retracted
     mark faces -201M2's, a step higher, across a gap narrower than a block. -201B3's, which the placer comes to first,
     stands above its mark. Above -201B1's own mark its block would end nearer -201B3's square than its own and read
     as that sensor's ([06a](06a-texts-window.md) §5.3), so it stays beside its mark, across that square, and
     EW-CORE-076 names it;
   - the block's place is derived as the mark's is, by the text placer at every drawing, and never stored; a text the
     person moved stays where it was put ([06a](06a-texts-window.md) §5.4), as a dragged mark does, and leaves the
     block: the other two stay together at the block's place, and a block is moved by moving each of its texts;
   - a mark whose derived place lies on another symbol (a neighbour drawn closer to the outline than a mark's height
     and two grid steps, or one a turn brings there) is not solved by N-FL-6, and the mark never goes to another side:
     the side opposite is port A's, where the actuator's tubes run. The check names it, EW-CORE-076 for its texts and
     EW-CORE-077 "Symbol on a symbol" for the mark itself (the measure's F7 counts a
     cylinder sensor's mark, though a mark has no connection points), whose sentence leads with the mark and tells
     the person to drag it ("The mark of sensor +FLD-201B2 lies on +FLD-201M2. Drag the mark to a free place; it
     stays where it is put."); the dragged mark then keeps its place (rule 4).
4. **N-FL-6 keeps the place** (§4.2): a mark goes to its derived place when its link is new or its actuator's main
   representation was turned, mirrored, exchanged or moved to another page; it follows a plain move of the actuator by
   the same distance; a mark the transaction moved itself stays where it was put, so a dragged mark keeps its place
   until the actuator turns or changes page.
5. **Delete, cut, copy, duplicate** of an actuator's symbol take the marks of its sensors on that page along (the
   window adds them to the selection). A sensor that loses its last representation goes, a wired one stays without
   its mount and the toast names it, as a delete names devices left without a symbol. A copy carries the mounts
   between copied devices but no input: the copies' sensors are not connected.
6. **Wired.** **Draw sensor -201B1 on an electrical page…** (`fluid.draw_sensor {sensors, page?}`) works as Draw
   solenoid… does: the electrical page shown, else the form that asks which, then the electrical function's symbol on
   the pointer (`place.pick {function}`); for several sensors the next is on the pointer after each click and the
   HUD counts ("sensor 2 of 12"). The person wires it with the Wire tool; its input is the channel whose **traced**
   target ([10](10-plc-behaviour.md) §3.5) is a function of the sensor. Nothing is stored beyond the drawing and its
   wires. Those wires are the sensor's **lead**, moulded on it or a connecting cable with a plug, and a lead is a
   **cable of the project**: it has a tag, its cores and a length, which the Cables panel, the wire list, the cable
   overview and its labels print. He makes it as any cable, with the Cable form on the wires: the form knows a lead by
   the sensor's pins, proposes type and length from the last lead of the same sensor part, and ticks **Pre-assembled**
   where a part says that its maker made the ends
   ([08-numbering-terminals-cables](08-numbering-terminals-cables.md) §7.2, §7.3). EW-CORE-034 names the wires until
   they are in a cable. The sensor's part says only that a cable is moulded on it, or which one connects it; the lead
   itself is no property of the part, because its cores land on terminals: every list that names a wire's end treats a
   core apart already, and a lead beside the cables would need each of them told again.
7. **Plugged.** **Plug into an input…** lists the free inputs ([10](10-plc-behaviour.md) §3.3, in its order, the
   first chosen; a script that names no input takes the first) and plugs the sensor into the one chosen:
   `sensor.connect` sets that channel's manual `target` to the sensor's main function. Nothing is drawn, so the lead to
   the station's socket has no core on a page and is no cable of the project: a moulded lead comes with the sensor, and
   a connecting cable is an accessory of the sensor's part (Goes with it, per piece: [07](07-concepts.md) §2.5), which
   the parts list counts for each sensor and the actuator list names ("plugged into
   -201K1-K1:X2 with SC-M8-5", [11](11-algorithms-outputs.md) §8.2). **Plug all sensors of the valve terminal…**, offered beside it where a terminal
   drives the cylinder, plugs every sensor of the terminal's cylinders that is neither plugged nor wired into the
   terminal's free inputs, in the order of the valve positions and on each cylinder retracted, intermediate, extended; a
   Bulk card previews it (a sensor drawn and not wired loses its drawing with it), and it is refused whole when the free
   inputs are fewer than the sensors that wait. A sensor with a wire is left out, also while its wires reach no input,
   and the card names it; after Apply the pairs, sensor and input, are said. The station's own entry (**Plug into inputs
   of -201K1**) refuses a drawn sensor, as `sensor.connect` without `undraw` does.
8. **The sensor's input** is the channel whose target, manual or traced, is a function of the sensor: *plugged* when
   manual, *wired* when traced. A mounted sensor with neither is *not connected* (EW-FL-017), but one whose wires
   end at terminals and nowhere else in the project is wired to those and leaves it there: every pin of its electrical
   symbol has its wire, and one that is no supply leaves. While a pin has none it stays *not connected*, for that pin
   may be the signal. Of a sensor that leaves EW-FL-017 is an information without a fix, naming the terminals of the
   pin that leaves: "-201B5 (retracted on -201M3) is wired to -X101:4 and from there to no input in
   this project: right where another control reads it, else wire those terminals to an input" / "… is bedraad naar
   -X101:4 en van daar naar geen ingang in dit project: goed als een andere besturing hem leest, sluit anders die
   klemmen op een ingang aan". Its input reads "wired to -X101:4, from there to no input in this project" in
   Properties and "to -X101:4" in the actuator list.
9. **Changing way.** Plugged to wired: **Wire instead…** unplugs (one step: "Unplugged -201B2 from I4.1 of -201K1 ·
   Undo") and puts the electrical symbol on the pointer as Draw… does. Wired to plugged, and drawn without a wire to
   an input: **Plug in instead…** lists the free inputs, then a Bulk card previews one step that plugs the sensor and
   deletes its electrical representations with the wires that end only at them (`sensor.connect` with `undraw`). The
   entry has that name in every menu and on the Input row wherever the sensor is drawn, the refusal's name for it
   (below); **Plug into an input…** is an undrawn sensor's.
10. **Texts and cross-references.** The mark prints the sensor's tag, its input's address (`PlcAddress`, by
    `channels_by_target`, both ways) and its cross-reference: wired, the main list to the electrical symbol
    ("∞ 105-C4"); plugged, the place of the drawn cell or box that holds the input ("∞ 104-F12"), and while
    that is drawn nowhere the socket ("-201K1-K1:X1", [11](11-printed.md) §8.4 rule 16). The electrical symbol prints the tag and "(201-C4)", the mark's place. A drawn card cell
    of a plugged input prints the sensor's tag and the mark's place ([10](10-plc-behaviour.md) §3.6). A mounted sensor
    without a function text of its own takes "the actuator's automatic function text, else its tag, and the
    position" ("Clamp 1 retracted", "Klem 1 ingetrokken"), before the path's (FR-DEV-011); the I/O list, the cells and
    the tag comments of a PLC export print it.
11. **Commands**, each one undo step:
    - `sensor.add {actuators, at, part, copies?}`: for each actuator in the order given and each position of `at` it
      does not hold, a sensor made from the part as `device.place` makes one (`from_part`; the counters by online
      numbering in that order, retracted, intermediates, extended), with no structure of its own (it stands where its
      actuator stands, rule 14) and the `senses` link; N-FL-6 draws the marks. A held position is
      skipped with the notice "-201M1 has -201B1 at retracted already" / "-201M1 heeft -201B1 al op ingetrokken".
    - `sensor.connect {sensors: [{sensor, input?}], undraw?}`: plugs each sensor into its input, replacing an
      earlier plug of the sensor, or unplugs it without `input`; `undraw` deletes the sensors' electrical
      representations first. The preview lists each input with its sensor.
    - `device.link {from, to, kind: "senses", at}`: the mount for a script; N-FL-6 draws the mark.
12. **Refusals** (whole, in words):

| Case | en-GB | nl-NL |
|---|---|---|
| Not an actuator | -104K1 is no actuator: a sensor is mounted on a cylinder, a gripper or a drive | -104K1 is geen actuator: een sensor wordt op een cilinder, een grijper of een aandrijving gemonteerd |
| Not mountable | EW-GEN-PRX-1 has no cylinder sensor mark: choose a part whose Drawn as starts with the mark, or add it in Parts | EW-GEN-PRX-1 heeft geen cilindersensormarkering: kies een artikel waarvan Getekend als met de markering begint, of voeg die toe in Artikelen |
| Actuator not drawn | -201M1 is drawn on no fluid page: draw it first, then add its sensors | -201M1 staat op geen fluïdumpagina: teken hem eerst en voeg dan zijn sensoren toe |
| Nothing to add | -201M1 holds a sensor at every position asked for | -201M1 heeft op elke gevraagde stand al een sensor |
| Position held, mounted already (`device.link`) | -201M1 holds -201B1 at retracted already / -201B3 is mounted on -201M2 already | -201M1 heeft -201B1 al op ingetrokken / -201B3 is al op -201M2 gemonteerd |
| Intermediate 0, `at` on another kind | intermediate positions count from 1 / a position belongs to a senses link only | tussenstanden tellen vanaf 1 / een stand hoort alleen bij een sensorkoppeling |
| No position (`device.link`, `fields.set` of a link's kind) | a senses link names the position the sensor is mounted at: retracted, extended or intermediate n | een sensorkoppeling noemt de stand waarop de sensor is gemonteerd: ingetrokken, uitgeschoven of tussenstand n |
| No position (`sensor.add`) | choose at least one position: retracted, extended or intermediate n | kies ten minste één stand: ingetrokken, uitgeschoven of tussenstand n |
| Not a sensor (`sensor.connect`) | -104B1 is no cylinder sensor: only a sensor with the cylinder sensor mark is plugged here | -104B1 is geen cilindersensor: alleen een sensor met de cilindersensormarkering wordt hier ingestoken |
| Not a sensor (`device.link` of a senses link) | -104B1 is no cylinder sensor: only a device whose main function is the cylinder sensor mark is mounted on an actuator | -104B1 is geen cilindersensor: alleen een apparaat waarvan de hoofdfunctie de cilindersensormarkering is, wordt op een actuator gemonteerd |
| Input not free | I0.3 of -104A1 is not free: -104B1 is wired to it (plugged: "is plugged into it"; held by nothing: "I0.3 of -104A1 is not a free input: it is no digital input, it is reserved or deactivated, or a wire reaches its pin") | I0.3 van -104A1 is niet vrij: -104B1 is erop bedraad (ingestoken: "is erin gestoken"; door niets bezet: "I0.3 van -104A1 is geen vrije ingang: het is geen digitale ingang, het is gereserveerd of gedeactiveerd, of er komt een draad op zijn pen") |
| One input for two sensors | I4.1 of -201K1 is given to two sensors, -201B1 and -201B2 | I4.1 van -201K1 is aan twee sensoren gegeven, -201B1 en -201B2 |
| Not enough inputs | -201K1 has 6 free inputs for 8 sensors: choose fewer sensors or another station | -201K1 heeft 6 vrije ingangen voor 8 sensoren: kies minder sensoren of een ander station |
| Drawn sensor without `undraw` | -201B1 is drawn on page 105: choose Plug in instead… to remove its drawing | -201B1 staat op pagina 105: kies In plaats daarvan insteken… om de tekening te verwijderen |
| Unplug, not plugged | -201B1 is not plugged into an input | -201B1 is niet in een ingang gestoken |
| A mounted sensor's structure (`fields.set` of an aspect on the sensor alone; rule 14) | -201B1 is mounted on -201M1 and takes its location from it: change it on -201M1 (another aspect by its name: "its function") | -201B1 is op -201M1 gemonteerd en neemt zijn locatie daarvan over: wijzig dat op -201M1 ("zijn functie") |
| A mount that goes round (`sensor.add`, `device.link`; ADR-0009 amendment 11) | -201B1 cannot be mounted on -201M1: -201M1 takes its structure from -201B1 | -201B1 kan niet op -201M1 worden gemonteerd: -201M1 neemt zijn structuur over van -201B1 |

13. **When something changes.**
    - *Actuator's location or function changed:* its mounted sensors stand in it at once (rule 14); its flow controls
      and throttles, devices of their own with no link to it, keep theirs.
    - *Actuator deleted:* its links go; its sensors' marks go with its symbol (rule 5), and a wired sensor that stays
      keeps the structure it stood in (rule 14). *Copied:* rule 5. *Part
      replaced:* the mounts stay; an exchanged symbol moves the marks (rule 4); a new part that makes it no actuator
      keeps its sensors, so it stays an actuator. *Moved to another page:* the marks go with it (rule 4) and the
      sensors' tags follow the page (-202B1).
    - *Sensor deleted:* its link goes and its input's target is unlinked: the input is free.
    - *Station or module deleted:* its channels go and its plugged sensors are not connected; EW-FL-017 names them.
    - *No valve yet, or one sensor:* nothing special. The Driven by row reads "—" and the input list starts with
      every station by tag; a gripper may hold one sensor.
14. **Where an actuator and its sensors stand.** An actuator stands **on the machine**, outside every cabinet, and a
    sensor mounted on it can stand nowhere but where the actuator stands ([12](12-placement-pages.md) §2.7, *On the
    machine*). Its location names its part of the machine, which its tag and the lists print; whether it stands in a
    cabinet is never read from it. So a cylinder drawn on the cabinet's page, one an older project or an import holds
    in the cabinet's location, and one beside a field box that is laid out under the machine's own location are all on
    the machine: no layout asks a place for them, their tubes and wires are made on site
    ([13](13-manufacturing-outputs.md) §2.1), and a terminal turns its field side to them
    ([08-terminals](08-terminals.md) §6.3). What the location does decide is what is printed and which estimate a tube
    without a typed length takes ([11](11-concepts-rules.md) §2.4 rule 5). No check rule names a cylinder left in the
    cabinet's location: the tube list shows it where it counts, "+CAB → on the machine" beside the tube's length
    ([11](11-algorithms-outputs.md) §8.2).
    - *A mounted sensor* takes every aspect of its structure from its actuator, before any slot of its own
      ([03](03-devices-tags.md) §8.2 step 5; ADR-0009 amendment 11): its location and its function are the
      actuator's. It holds none of its own: `sensor.add` writes none, `device.link` takes off what the sensor held,
      opening a project takes off what its file holds, and `fields.set` of an aspect on the sensor alone is refused in
      words (rule 12); in a selection that holds its actuator too the sensor is left out, the actuator's change carrying
      it. Its tag prints the location where it differs from the page's, as any device's (+FLD-201B1 on page 104).
    - *A mount that goes round* (a sensor on itself, a cylinder on its own sensor), which only a file changed outside
      the program or by an older version holds, counts for nothing: the file opens, and EW-FL-024 names the mount and
      removes it.
    - *A sensor that loses its mount* and stays (a wired one whose actuator is deleted, rule 5) keeps the place it
      stood in: the step that removes the link writes the structure the sensor took from its actuator onto it as its
      own slots, stored as the page's normaliser stores a device's (where it differs from the page's).
    - *The location a new actuator takes*, `ew_derive::field_location(page, valve)`, first match wins: (1) the location
      most of the actuators drawn on the page stand in; (2) the location most of the project's actuators stand in; (3)
      where the valve's location (without a valve, the page's) has a layout space: of the locations without one, the
      one most of the project's devices stand in; (4) the valve's location (without a valve, the page's). Of two with
      as many, the first in the project's structure order (the order of the Location list in Properties). A location
      that only an external reference names is another installation's and is never taken. What the project shows comes
      before what its layout says, because a cabinet is mostly laid out after its schematics are drawn: until then
      nothing but the actuators drawn already tells the machine's location from the cabinet's.
    - *Placing an actuator by hand* (`device.place` of a new device whose main function is an actuator's) gives it
      that location in the same step, stored where it differs from the page's: its tag shows it (+FLD-201M3), and
      Properties changes it. Placed inside a structure box that assigns a location, it stands in the box's. Drive a cylinder takes its card's Location ([11-drive-cylinder](11-drive-cylinder.md)
      rule 20); the Sensors step gives the sensors nothing of their own (above). An import keeps the file's
      locations, and a paste, a copy or a macro its source's. Another field device placed by hand (a motor, a
      proximity sensor, a flow control) takes the page's location as any device does, since it may stand in a cabinet
      as well; EW-LAY-001 says what to do with one that does not ([12](12-placement-pages.md) §4).
    - *Afterwards:* a changed location of an actuator carries to its mounted sensors at once; its flow controls and
      throttles keep theirs (no link ties them to it).

**What a person sees.** The sample's -201M1 on page 201, beside the valve terminal -201K1 with an input module:
1. He selects -201M1. Properties show the group **Sensors**, open: *Retracted* "— add…", *Extended* "— add…".
2. **Add sensors…** (the group's link, the cylinder's menu, the Fluid tab, the Actuator table) opens the form "Add
   sensors" (a form's title takes no argument): *Mounted on* "-201M1" (more than three: "12 actuators, -201M1 to
   -212M1"), the ticks Retracted, Extended (both ticked) and Intermediate (the next intermediate number); *Sensor
   part* (the part used last, else EW-GEN-CYS-1, else the first; its list holds the mountable parts, his own first);
   the line "Adds -201B1 (retracted) and -201B2 (extended), part EW-GEN-CYS-1."; Cancel and **Add** (`sensor.add`).
3. The marks stand above the cylinder's tag; the toast is `sensor.add`'s notice: "Added -201B1 (retracted) and
   -201B2 (extended). Connect each to an input: Draw on an electrical page… to wire it, or Plug into an input… where
   it plugs into a terminal or a hub."
4. On the Retracted row's "⋯" he chooses **Draw on an electrical page…** (the menus' entries name no tag: the row,
   the mark or the symbol they open on names the sensor); the form asks which; he
   clicks on page 105 under the terminal strip and wires BK through -X1051:3 to I0.3 of the input card. The row
   reads "-201B1 · I0.3 (105-C4)"; the mark prints "I0.3" and "∞ 105-C4", the symbol "(201-C4)".
5. On the Extended row he chooses **Plug into an input…**: the list shows -201K1's free inputs first, I4.0 chosen;
   he takes I4.1. The row reads "-201B2 · I4.1 (plugged into -201K1-K1:X2)"; the mark prints "I4.1".
6. The check reads no EW-FL-017; the I/O list shows I0.3 "Clamp 1 retracted" -201B1 and I4.1 "Clamp 1 extended"
   -201B2.

*His own part:* he makes "BS-K8 reed switch, two-wire" in Parts (a device with symbols; Drawn as: Cylinder sensor
mark, then a two-wire contact), chooses it in the form's Choose…, and goes on as above; a part he made with only the
mark is plugged, its Draw… greyed with "-201B1's part has no electrical symbol: give it one in Parts (Drawn as)"
on the mark's and the table row's menu; a Properties row's "⋯" has no greyed entry, so there Draw… refuses with
the same words when chosen.

**Properties.** An actuator's Key rows gain **Driven by** (the valves whose tracked target it is, with their outputs:
"-201K1-Q1 · Q0.0 / Q0.1"; "—" without), and the topic **Sensors**, open on an actuator: a row per position held and
the rows Retracted and Extended always, each "-201B1 · I0.3 (105-C4)", "-201B2 · I4.1 (plugged into -201K1-K1:X2)",
"-201B1 · not connected" (no tone of its own: a property row has none, EW-FL-017 warns) or "— add…" (Add sensors…
with that position ticked: the topic's way to add, so no further link closes it); a row's "⋯" holds the sensor's
input actions, Select sensor and Delete sensor. A sensor's Key rows gain **Mounted on** ("-201M1 · retracted", a
link), while it is not connected **Electrical symbol** ("not drawn" with the link Draw on an electrical page…, or
where it is drawn with a link there; "its part has none" without a link), and **Input** ("I0.3 (105-C4), wired",
"I4.1 (plugged into -201K1-K1:X2)" as the Sensors rows read it, or "not connected" with the link Plug into an input…, Plug
in instead… where it is drawn): the two ways in the order of the sensor's menu, each on its own row, because a
property row carries one link. Input's
"⋯" holds by its state Go to input,
Plug into another input…, Wire instead…, Unplug, or Go to its symbol, Plug in instead…. The sensor's menu on its
mark, its electrical symbol and its rows offers the same. A mounted sensor's structure rows read its actuator's with
"from -201M1" ("van -201M1") where an inherited row names its source, without Edit or Override (rule 14).

**The Actuator table** ("Actuator table" / "Actuatorentabel", `NavKind::Actuators`, word `actuators`) is a tab of the
bottom dock after the Medium table, in the Fluid workspace and on the Fluid tab beside Tube table; its rows are
`actuator_rows` (§8.2). Columns: Tag (frozen), Function (the function text, typed), Part, Valve, Outputs, Retracted,
Retracted input, Extended, Extended input (each input its address alone, "I0.3"), Retracted connected through and
Extended connected through ("plugged into -201K1-K1:X2", "through -X1041:3,4,5": §8.2), Intermediate (the others,
"-201B5 · I4.4"), Sensor part (typed or chosen: the row's sensors take it as Replace part… gives it, refused when not
mountable), then the duty, force and air columns of [§5.7](11-air-force.md#57-air-consumption-and-force), and Page
last. It opens with Tag, Function, Part, Valve, the sensors and their inputs, and §5.7's Cycles/min, Load N, Force adv.
N, Load share and Air/min, each column as wide as its content, but Function gives way where the panel is too narrow
([16a](16a-components-more.md) §6.21), so that the set shows whole at 1920 × 1080; Outputs, the
two Connected through, Intermediate, Sensor part (it reads in Properties and in Parts) and the others wait in its
Columns menu. Function and Sensor part take Fill down (Ctrl+D) and
the toast "Set Sensor part on 12 rows · Undo". Its menu on selected rows: **Add sensors…** (the form for all of them,
its Mounted on "12 actuators, -201M1 to -212M1"), **Plug into inputs of -201K1 (16 free)** for each station with free
inputs (their sensors not connected in table order, each actuator's retracted, intermediate, extended, into the free
inputs in their order; a Bulk card previews "-201B1 → I4.0 …"), **Draw on an electrical page…** (rule 6, one after
another), Unplug and Show on page. A table cell has no menu of its own: an input cell's sensor is reached by its row's
menu or its Properties.

**Where a first-timer finds it:** the Sensors group open on every actuator's Properties, Add sensors… on the
cylinder's menu after Replace part… and as a button of the Fluid tab (greyed while no actuator is selected: "Select a
cylinder, a gripper or a drive first"), and the command search.

**Stored and derived.** Stored: the `senses` link with `at` (optional, no default needed), the plugged input's
`Channel.target` (a member that exists), the sensor's device, part, functions and representations as any device's.
Derived: the mark's place, the sensor's input and way, its structure (its actuator's, rule 14), the field location,
its function text, the cross-references, the cells' texts, the table and the list. A location placing gives an
actuator is an ordinary structure slot; an older project opens as it was, its mounted sensors standing where their
actuators stand and its actuators on the machine. EW-FL-017 is in §6 of the outputs ([11](11-algorithms-outputs.md) §6)
and the actuator list in its §8.2.
