# Fluid power: drive a cylinder

A chapter of [Fluid power](11-fluid-power.md), whose table says where each section lives.

---

### 7.1 Drive a cylinder

A designer who has his valve terminal on the page thinks in movements: "a 32/100 cylinder with flow controls and two
sensors; it clamps the part". **Drive a cylinder…** draws that movement in one step: the actuator, its speed control,
its sensors, its function text and its duty, laid out in the valve's **column** above the valve, as pneumatic drawings
read (actuators at the top, the valves that throttle them under them, the air at the bottom), with straight tubes
between them. It opens a card in the Preview tab that previews the column as a ghost on the page and places it with
Enter; **Next position** places it and goes on to the next free position with the same choices, so that a terminal of
eight movements is eight keystrokes after the first. What it makes is what a person draws by hand: devices made from
their parts, symbols, tubes, the `drives` link as N-FL-4 adds it, the sensors' mounts; nothing remembers the column
afterwards, and nothing already on the page moves.

**The column.** Its rules are numbers on the page's grid, in grid steps, so that a page on a 4 mm grid and one on
the QET 10 px grid draw the same column.

1. **The frame.** W4 is the grid column of the valve's port 4 (the working port its solenoid 14 pressurises,
   `working4`), W2 that of port 2 (`working2`); row 0 is their row, and rows count upward. On every shipped 5/2 and 5/3
   valve W2 is W4 + 2 and row 0 is the valve's top edge: in a valve terminal's cell the box's top edge
   ([11](11-valve-terminals.md) §3.2), where port 4 stands six steps from the cell's left edge. A 5/3 valve's column
   is a 5/2's: its working ports are as far apart, and only its cell is wider. A valve with one working port (a 3/2)
   has its one column. The valve's ports point up: a valve turned otherwise is refused (rule 19).
2. **The actuator's turn.** The actuator's symbol is turned by the fewest quarter turns, counter-clockwise first, that
   make its ports point down: a standing cylinder, whose ports point left, lies with port A at the left and its rod at
   the right, as the sample's -201M1 lies; a gripper or a swivel unit drawn with its ports down stays. A symbol whose
   ports point two ways (a rodless cylinder: left and right) keeps its turn. With **Extends with 12** the actuator is
   also mirrored left to right.
3. **Across.** Port A (the actuator's first `consumer` port, §3.4's port A) stands on the extend port's column: W4
   with Extends with 14, W2 with 12, so that the two lines never cross. A lying cylinder's port B then stands three
   steps beside it, a gripper's on the other working port's column. A symbol whose ports point two ways stands with
   its middle on W4 + 1.
4. **Height.** The rows are as high as the texts that print in them need, on either grid. A straight stretch of tube
   between two turns or ports carries its number (N-FL-5: the page's folio, a point and the highest counter the
   column can give, in the style of a wire's number, 0.6 em per character); it rises at least that number's length
   and a step at either end, and more where a port's name (its designation, as the symbol's slot puts it) reaches
   along the tube beyond its port. A line turns no lower than its port's name reaches: one row above the valve's
   ports, or more. Without a number scheme that numbers tubes the stretches keep one step. The actuator's lowest point
   (a lying cylinder's port ends, a rodless cylinder's outline) stands at least on row 4: without flow controls one
   stretch above the turn of rule 5 (row 6 on the QET grid, row 5 on a 4 mm grid with the shipped parts), with flow
   controls a turn above the flow controls' top row t (rule 6).
5. **The lines.** Each working line runs from its valve port straight up to its turn (rule 4), across to its next
   column and up again: the flow control's column with flow controls, else its **approach column**. With flow controls
   it goes on from the flow control's top port up a stretch, across to the approach column and up. The approach column is the
   port's own column for a port that points down, and the column one step outside the actuator, on the side the port
   points to, for one that points sideways: the line rises there to the port's row and turns in. A line whose columns
   agree runs straight; every bend lies on a grid point. With the shipped parts: line A straight from port 4 to A,
   line B one step out at its turn to B's column (as the sample draws it); a gripper's two lines straight.
6. **Flow controls** ("one-way flow controls in both working lines") stand upright, the port whose part says that it
   screws into a port up, at the actuator, with no number's room on the line between them ([11](11-port-ends.md) §2.8
   rules 17 and 18). A part that screws in at neither port, or at both, stands with port 1 up, towards the
   actuator, and port 2 down, towards the valve, as the pneumatic tutorial draws them by hand; the rows below are
   this one's, and a turned one's have its ports changed over. They stand on the columns W4 − 1
   and W2 + 1: four steps apart, a step between their bodies, each one step outside its working port. Port 2 stands a
   stretch above the turn (rule 4) and port 1 on row t, its length above it (the shipped ones' ports are four steps
   apart).
   An actuator with one working line gets one flow control, on that line's outer column. Whether a flow control
   throttles the exhaust air is its part's: the model gives a flow control no direction ([11](11-concepts-rules.md)
   §2.2).
7. **Exhaust throttles** ("exhaust throttles at 3 and 5") are offered for a stand-alone valve alone: a valve on a
   terminal exhausts through its galleries (rule 19). They stand upright, port 1 up, under ports 5 and 3 (under the
   exhaust ports the valve has: a 3/2 valve's port 3 alone); one that screws in stands with that port up (§2.8 rule 17): each line
   runs from its exhaust port down past its port's name (one step at least), one step out to W4 − 1 or W2 + 1, and
   down a stretch (rule 4) to the throttle's port 1; each throttle's port 2 stays open, the exhaust (EW-FL-008 asks for no silencer
   unless the project turns it on). The working lines run as without speed control.
8. **One working line.** A single-acting actuator has port A alone: its line runs by rule 5, and on a valve with two
   working ports the other is closed with the plug that fits in the same step, as Plug ports closes it
   ([11](11-printed.md) §8.4 rule 7). On a valve with one working port that port is the extend
   port, and the card asks no Extends with.
9. **Texts and marks.** A column's place and its texts depend on the column alone, never on whether a neighbour
   exists: making a neighbour never moves or re-letters a column that stands. Its texts keep inside its **span**, 4½
   steps outside its working ports (W4 − 4½ to W2 + 4½; a valve's one working port taken as W4, a port 2 alone as
   W2), so that the columns of neighbouring positions of an 11-step terminal own spans that touch and never overlap
   (`ValveFrame::text_span`). One function, `drive_column::piece_text_places`, decides where the tag of each symbol it
   places and the actuator's function text stand, each taken as rule 11 measures it, a quarter step clear of the body
   and of the span's edges, and the command writes them as the representation's text overrides (a place and an
   angle, marked `by_program`: a text typed longer afterwards that then lies on another is named, as any text of the
   program's is), so that the page prints each where the fit measures it and the ghost, made by the same command, shows them
   there too:
   - the actuator's tag above its outline and its function text above the tag, level, from the outline's left edge,
     moved left as far as the span's right edge asks;
   - a flow control's or a throttle's tag beside its body, on the side away from the column's middle, level at the
     body's middle where it is no longer than the room to the span's edge, else turned a quarter, reading upward, its
     end at most half a step above the body: a longer tag (+FLD-201R1) reaches further down, so that the strip above
     the body, where the text placer moves a neighbour's tag, stays as free as beside a short one. With the shipped parts on the QET grid the room is 1¾ steps: a tag turns there, and stands level on a 4 mm grid only
     when it is short. Two level tags sharing the gap between two columns at different heights was the first choice;
     it holds only while both neighbours have flow controls in the same rows (a neighbour without them has its
     cylinder at the flow controls' height), so each column keeps to its span instead.

   A port's name stays in its slot. The sensors' marks and their blocks stand where §3.4 rule 3 puts them, beyond the
   actuator's texts, a block without room beside its mark above it. A refusal for a neighbour remains only where
   something drawn by hand stands in the way (rule 11).
10. **The tube a line takes.** Default, which sets nothing on the line ([11](11-concepts-rules.md) §2.4 rule 1), so
    that it takes its medium's or the project's default tube. Where an end of the line is a push-in port
    (`push_in_od`) whose size the default tube's outer diameter does not fit, the line takes the first tube part of
    that outer diameter in the Tube list's order (In this project, then Libraries), embedded as the Tube part row
    embeds it; with none, Default, and EW-FL-006 names the end. A line through a flow control is one tube: the stretch
    whose ends ask no size (behind the flow control, between threaded ports) takes the part of the stretch that does.
    A line into which a flow control or a throttle is screwed is no tube and takes no part (§2.8 rule 19).
    Fittings are not made: **Propose fittings…** proposes them from the ports' threads, as for any tube.
11. **The fit.** The column's items are each symbol's graphics, each tag, function text and port name taken as a box
    at its slot or where its override puts it (rule 9: the place and the angle the page prints it at; the tag of a
    valve standing in its terminal's cell under that cell, where §3.2 prints it; an em high, 0.6 em per character,
    as §3.4 rule 3 takes them, by one function, `drive_column::slot_box`), each tube's number
    beside the middle of its longest straight stretch (right of a vertical one, above a level one, where the text
    placer stands it first), each mark's square and each tube's segments, as the command has made them, after N-FL-5, online
    numbering and N-FL-6, so that the texts measured are the ones the page prints; the page's tubes count with their
    numbers too. A box at its slot is wider than most printed texts and stands where the symbol puts it, not where
    the page's text placer may move it: the fit can refuse a column whose texts would print clear, never pass one
    whose texts it finds crossing. One fit serves the command and the card's ghost (rule 15). It fits when every item lies
    inside the page's drawing area, no text overlaps another item on the page, and no symbol or tube lies within one
    grid step of a symbol or tube of the page; the valve, its terminal's box and their texts are left out, and so are
    the marks' blocks (rule 9). On a terminal of 11-step cells the columns of neighbouring positions fit side by side:
    a lying cylinder reaches from W4 − ½ to W4 + 5, its flow controls from W4 − 2½ to W2 + 2½.

**The command.**

12. `valve.drive {valve | terminal + module? + position, fill?, actuator, extends?, speed?, speed_part?, sensors?,
    sensor_part?, location?, function?, cycles?, load?, copies?}`, one undo step: the valve by itself, or a terminal's
    position as `valve.set_positions` names one; `fill` the valve part for an empty position; `actuator` its part;
    `extends` `"14"` (default) or `"12"`; `speed` `"none"` (default), `"flow_controls"` or `"exhaust_throttles"` with
    its part; `sensors` a list of `"retracted"` and `"extended"` with their part; `location` the location the actuator
    and its flow controls take (absent: rule 20's); `function` a text; `cycles` and `load` the duty (§5.7 rule 1);
    `copies` the library documents to embed first. In one transaction it makes, in this order:
    - with `fill`, the valve on the position, in its cell, as `valve.set_occupancy` puts it there;
    - on a valve in state spare, the state used (as **Set as used**); its manual function text goes on any valve that
      drives, since a used valve carries none ([10](10-plc-behaviour.md) §3.4: the sample's used -201K1-Q3 says
      "Spare");
    - the actuator, a device made from its part as `device.place` makes one (its tag by online numbering on the page,
      the page's structure but for its location, rule 20), its main function's symbol placed by rules 1 to 5;
    - the speed control's devices and symbols (rules 6 and 7), the blanking plug of rule 8;
    - the plug or silencer on each valve port a line of the column leaves from taken off (`fluid.port.close` without
      a closure), since a spare valve's working ports are plugged;
    - the tubes of rules 5 and 10, as the Tube tool draws them, which N-FL-5 numbers, and the valve's `drives` link to
      the actuator, the one N-FL-4 adds through the flow controls: made by the command, so that the toast's "driven
      by" is the one sentence that says it and N-FL-4, finding the link, adds no notice of its own;
    - the sensors, as `sensor.add` adds them (§3.4 rule 11), whose marks N-FL-6 draws;
    - the actuator's function text and duty, as `fields.set` writes them.
13. **The preview** is the card's (rule 15): the ghost draws every symbol and tube of the column in `canvas.ghost`
    with one label chip ([16a](16a-design-language.md) §7.3), the actuator's tag and function text ("-203M1 · Clamp 1"). The card's Details
    say what it makes: "Adds -203M1 (EW-GEN-CYL-1), -203R1 and -203R2 (EW-GEN-FCV-1), -203B1 (retracted) and -203B2
    (extended) (EW-GEN-CYS-1) and 4 tubes (Default · 6/4 mm PU)", each tube with the words the Tube tool gives it;
    then where they stand, where that is not the page's location: "-203M1, -203R1 and -203R2 stand in +FLD." /
    "-203M1, -203R1 en -203R2 staan in +FLD."; then, on that same line so that the card stays whole at 1920 × 1080, what
    the valve loses: "-203K1-Q3 becomes used; its function text
    Spare goes" ("The function text Spare of -203K1-Q3 goes" for a valve already used), read from the preview's records
    (`Session::drive_made`). The toast and the sensors' notice, which say it again in the past tense, are left out of
    the Details. After Apply the toast: "Added -203M1, driven by -203K1-Q1, with 2 flow controls, 2 sensors and 4
    tubes." (screwed-in flow controls: §2.8 rule 19) / "-203M1 toegevoegd, aangestuurd door -203K1-Q1, met 2 eenrichtingssmoorventielen, 2 sensoren en 4
    slangen.", with Undo; the notices follow it, a plug the tubes took off first and the sensors' own, as
    `sensor.add`'s, last ("Connect each to an input: …"): what went is read before what to do next.
14. **Where it starts.** **Drive a cylinder…** ("Cilinder aansturen…"), the action `fluid.drive` that opens the card:
    - in a terminal cell's menu, under the heading "Position 3: -201K1-Q3", after Replace at position 3…; on an empty
      position it reads **Fill and drive a cylinder…** ("Vullen en een cilinder aansturen…"); a blanking plate
      offers neither, and the menu of the terminal's body, which lists every position, offers neither (one more line
      for each position would grow it past the window);
    - in a valve's own menu, a stand-alone valve's or one in a cell, after Go to the output…;
    - in a terminal's station view, on the positions table's range ([10](10-plc-behaviour.md) §3.7), each position of
      the range in turn (rule 17);
    - in the command search, on the selected valves or cells.

    It is greyed with its reason where the valve drives an actuator already or a tube leaves a working port (rule 19).

**The card.**

15. **The Drive card** stands in the Preview tab (the `Drive` card of [16](16-cards.md), The cards), titled "Drive a cylinder"
    ("Cilinder aansturen"), and draws the ghost on the page the valve is drawn on, the page view following it so that
    the column and the valve's symbol (on a terminal, its box) both show above the card, clear of the HUD (a refused
    column: the valve's symbol alone); when the card closes, the view the person had comes back. Its
    lead names the position: **Position** (a list of the terminal's positions, each with what it holds, "3 ·
    -201K1-Q3 · Spare"; a position that drives or holds a blanking plate greyed with its reason) "of -201K1", or the
    valve's tag for a stand-alone valve. Its fields, in two columns ([16a](16a-design-language.md) §5.7):
    - **Valve** (Ventiel), on an empty position alone: the valves for a terminal, as a cell's Fill… offers them, the
      valve used last for a position of this terminal first;
    - **Actuator** (Actuator): the parts whose main function is a cylinder, a gripper or a swivel unit, under the
      headings **Cylinders**, **Grippers** and **Swivel units** ("Cilinders", "Grijpers", "Zwenkaandrijvingen"; by the
      categories `CylinderFluid` with any kind but `Gripper` and `SemiRotary` (a cushioned or a magnetic cylinder is a
      cylinder too), `Gripper`, `SemiRotary`), the one used last in this
      window first, then In this project, then Libraries with My parts first, each entry its description and part
      number; last **New part…** (`fluid.drive_part_new {list}`), which opens Parts on its Pneumatics cards, where
      the Cylinder and Gripper or drive cards make one ([07](07-pneumatic-parts.md) §5.14); its Save closes Parts with
      the part chosen in the list by its copy (another maker's part of its number is never taken), Back without it;
      where no library and no project holds an actuator, the card's refusal says to make one with New part…;
    - **Extends with** (Uitschuiven met): 14 | 12, a segmented control; hidden on one working port;
    - **Function** (Functie): the actuator's function text;
    - **Location** (Locatie): where the actuator and its flow controls stand (rule 20), the project's locations in
      structure order, each by its name; hidden in a project without a location;
    - **Speed** (Snelheid): three pictures, **None**, **Flow controls**, **Exhaust throttles** ("Geen",
      "Smoorventielen", "Uitlaatsmoring"), the third greyed on a terminal with its reason; beside the chosen one its
      part, the one-way flow controls (`FlowControl`, `OneWay`) or the throttles (`FlowControl`, `Throttle`) in the
      same order, with New part… (the Flow or check valve card);
    - **Sensors** (Sensoren): **None | Retracted | Extended | Both** ("Geen", "Ingetrokken", "Uitgeschoven",
      "Beide"), and **Sensor part**, the mountable parts (§3.4 rule 2) in the same order, with New part… (the Sensor
      card);
    - **Cycles per minute** and **Load** (Cycli per minuut, Last), the duty (§5.7), empty unless typed.

    The header holds Apply (Enter), **Next position** (Ctrl+Enter) and Cancel (Escape). Enter applies from a field of
    the card, from the page and from the Preview tab; a field typed in sends its text first. Ctrl+Enter is the card's
    wherever the focus is while it is open, so that the page's Ctrl+Enter (place without connecting) waits until it
    closes. Each change redraws the ghost.
    The card opens with Extends with 14, Speed None, Sensors None, Function empty, Location as rule 20 says and each
    other list's first entry chosen;
    a list without an entry leaves Apply greyed with its reason, and the ghost draws the column's frame alone (the
    rectangle of the column of the first cylinder the Actuator list offers, dashed; none where it offers none) with
    the chip "Choose the actuator". The ghost is the command's own sketch of the column, measured by its own fit (rule
    11), so that it never differs from what Apply draws. A column that does not fit
    (rule 11) leaves the ghost drawn, outlines in `canvas.conflict` what it would cross, and the card leads with the
    refusal's sentence ([16a](16a-design-language.md) §6.23) with Apply greyed; a column that reaches past the drawing area is drawn so, its
    part outside the area hatched as `canvas.stale` is.
16. **Next position** places the column and shows the card again on the terminal's next free position: the next in
    position order after this one, wrapping, whose valve drives nothing and has no tube at a working port, or that is
    empty (then Fill and drive, with the valve used last); a blanking plate is skipped. Every choice stays but the
    Function, which counts on: a whole number at its end goes up by one, its digits' width kept ("Clamp 1" → "Clamp
    2", "Clamp 09" → "Clamp 10"); a text without one stays, selected, so that typing replaces it. With no free
    position left it is greyed: "Every position of -201K1 drives an actuator or holds a blanking plate." / "Elke positie
    van -201K1 stuurt een actuator aan of heeft een blindplaat." On a terminal drawn in parts over several pages the
    column stands above its cell on the page of the part that holds it, and the next position may stand on another
    part's page, which the page view then shows (a terminal over several pages: [11](11-valve-terminals.md)). Next position is for a terminal's positions; on a stand-alone valve it is greyed:
    "Next position steps through a valve terminal's positions."
17. **Several selected.** Valves or cells selected together, or a range of the positions table, give the card one
    column at a time: position order on a terminal, else the selection's order on the page (top to bottom, left to
    right); the lead counts ("Position 3 of -201K1 · 1 of 4"), Apply and Next position place this column and go on to
    the next selected one, the Function counting on as in rule 16. Each column is its own undo step, so that one Undo
    removes one column. The Position list then lists the selected positions.
18. **What stays out.** An actuator drawn already, or one in the project without a symbol, is not driven from the
    card: the card always makes a new one, and a valve drives its existing actuator by tubes drawn by hand. A column
    that does not fit is not drawn on another page through interruption points. A tube part field, fittings, a
    sensor's input (Plug into an input… and Draw on an electrical page…, §3.4 rules 6 and 7) and the duty's Speed
    (the Actuator table's) are not in the card.

19. **Refusals**, whole and in words, in the card's lead and as the command's refusal; the sensor part, the duty and a
    position outside the count are refused in the words of §3.4 rule 12, §5.7 rule 17 and `valve.set_positions`
    ([10](10-plc-behaviour.md) §3.7):

| Case | en-GB | nl-NL |
|---|---|---|
| The valve drives already | -201K1-Q1 drives -201M1 already: choose a position that drives nothing | -201K1-Q1 stuurt -201M1 al aan: kies een positie die niets aanstuurt |
| A tube at a working port | A tube leaves port 4 of -201K1-Q3 already: the column draws both working lines; delete the tube, or draw this movement by hand | Er vertrekt al een slang uit poort 4 van -201K1-Q3: de kolom tekent beide werkleidingen; verwijder de slang of teken deze beweging met de hand |
| No room above | The column of -201K1-Q3 needs 15 grid steps above the valve and the drawing area leaves 9: move the terminal down, or draw the actuator on another page by hand | De kolom van -201K1-Q3 heeft 15 rasterstappen boven het ventiel nodig en het tekenvlak laat er 9: zet het ventieleiland lager of teken de actuator met de hand op een andere pagina |
| No room above a stand-alone valve | The column of -201Q1 needs 8 grid steps above the valve and the drawing area leaves 2: move the valve down, or draw the actuator on another page by hand | De kolom van -201Q1 heeft 8 rasterstappen boven het ventiel nodig en het tekenvlak laat er 2: zet het ventiel lager of teken de actuator met de hand op een andere pagina |
| Past a side | The column of -201K1-Q8 reaches 2 grid steps past the right edge of the drawing area | De kolom van -201K1-Q8 steekt 2 rasterstappen buiten de rechterrand van het tekenvlak |
| It would cross another | The column of -201K1-Q3 would cross -201M2 and tube 201.8: move them, or choose another position | De kolom van -201K1-Q3 zou -201M2 en slang 201.8 kruisen: verplaats die of kies een andere positie |
| No actuator part | Choose the actuator: a cylinder, a gripper or a swivel unit | Kies de actuator: een cilinder, een grijper of een zwenkaandrijving |
| Not an actuator | EW-GEN-FCV-1 is no actuator: choose a cylinder, a gripper or a swivel unit | EW-GEN-FCV-1 is geen actuator: kies een cilinder, een grijper of een zwenkaandrijving |
| Ports a column cannot drive | OWN-CYL-7 has 3 ports a valve drives: a column drives one or two; draw it by hand | OWN-CYL-7 heeft 3 poorten die een ventiel aanstuurt: een kolom stuurt er één of twee aan; teken hem met de hand |
| Two ports on one working port (the actuator by its part number: it is not made) | -2Q4 has one working port and EW-GEN-CYL-1 needs two: choose a single-acting actuator or a 5/2 or 5/3 valve | -2Q4 heeft één werkpoort en EW-GEN-CYL-1 heeft er twee nodig: kies een enkelwerkende actuator of een 5/2- of 5/3-ventiel |
| Not a directional valve | -2V1 has no working port: a cylinder is driven from a directional valve | -2V1 heeft geen werkpoort: een cilinder wordt vanuit een stuurventiel aangestuurd |
| Not upright | The working ports of -2Q1 point left: turn the valve so that they point up | De werkpoorten van -2Q1 wijzen naar links: draai het ventiel zodat ze omhoog wijzen |
| Not drawn | -201K1-Q5 is drawn on no fluid page: draw it first (Draw its valves in the valve terminal) | -201K1-Q5 staat op geen fluïdumpagina: teken hem eerst (De ventielen in het ventieleiland tekenen) |
| Exhaust throttles on a terminal | -201K1-Q3 exhausts through the galleries of -201K1: throttle its working lines instead | -201K1-Q3 ontlucht via de kanalen van -201K1: smoor in plaats daarvan zijn werkleidingen |
| An exhaust port taken | A tube leaves port 3 of -2Q1 already: exhaust throttles stand on free exhaust ports | Er vertrekt al een slang uit poort 3 van -2Q1: uitlaatsmoringen komen op vrije uitlaatpoorten |
| No speed part | Choose the flow control part / Choose the throttle part | Kies het artikel van het eenrichtingssmoorventiel / Kies het artikel van het smoorventiel |
| A speed part of another kind | EW-GEN-CYL-1 is no one-way flow control: choose one from the list (a throttle: "is no throttle") | EW-GEN-CYL-1 is geen eenrichtingssmoorventiel: kies er een uit de lijst (een smoorventiel: "is geen smoorventiel") |
| A blanking plate | Position 4 of -201K1 holds a blanking plate: fill it with a valve first | Positie 4 van -201K1 heeft een blindplaat: vul hem eerst met een ventiel |
| An empty position without a valve | Choose the valve for position 5 of -201K1 | Kies het ventiel voor positie 5 van -201K1 |

20. **Where the pieces stand.** The actuator and its flow controls take the card's **Location**, exhaust throttles,
    which sit on the valve, the valve's location, and the sensors stand where the actuator stands (§3.4 rule 14). A
    location is stored on a device only where it differs from the page's; the other aspects are the page's. The field
    opens on the location a new actuator takes (`ew_derive::field_location`, §3.4 rule 14): the one the actuators drawn
    already stand in, so that after the first column there is mostly nothing to choose. A choice stays through Next
    position and through the columns of several selected valves. A location a script names that the project does not
    hold is refused in the words of `fields.set`. No layout asks a place for any piece of the column, in whatever
    location it stands ([12](12-placement-pages.md) §2.7 rule 6).

**What a person sees.** The plan's case: a terminal -203K1 (EW-GEN-VTM-2 at eight positions, each filled with
EW-GEN-VLV-3) on page 203, the default tube 6/4 mm PU, nothing above it yet.
1. He right-clicks cell 1. Under "Position 1: -203K1-Q1" he chooses **Drive a cylinder…**. The dock opens on the
   card: Position "1 · -203K1-Q1" of -203K1; Actuator "Cylinder double-acting, bore 32 mm, stroke 100 mm ·
   EW-GEN-CYL-1", the first of the Libraries since the project holds no cylinder; Extends with 14; Speed None;
   Sensors None. On the page the ghost: the cylinder lying above the valve, its port A over port 4, line B one step
   out, and the chip "-203M1".
2. He chooses Speed **Flow controls** (EW-GEN-FCV-1), Sensors **Both** (EW-GEN-CYS-1), types "Clamp 1", 12 and 300.
   The ghost grows four rows: the two flow controls side by side, the marks above the cylinder; the chip reads
   "-203M1 · Clamp 1".
3. **Ctrl+Enter.** The toast: "Added -203M1, driven by -203K1-Q1, with 2 flow controls, 2 sensors and 4 tubes." The
   card shows position 2 with "Clamp 2", the ghost over cell 2. He presses Ctrl+Enter again; at position 3 he sets
   Speed None and Sensors Retracted, at 5 Sensors None.
4. At position 6 the lead reads "A tube leaves port 4 of -203K1-Q6 already: …": a tube he drew by hand to a bulkhead.
   He chooses 7 in the Position list and goes on. After the sixth column, Cancel closes the card.
5. The Actuator table lists -203M1 to -203M6 with their valves and outputs, the sensors "not connected" with Plug
   into an input…; the parts list counts six EW-GEN-CYL-1, four EW-GEN-FCV-1 and eight EW-GEN-CYS-1; the tube list
   has their tubes. One Undo removes -203M6's column and nothing else.

His own parts: on -204K1 he wants a 50/200 cylinder of his supplier, which no library holds. In Actuator he chooses
**New part…**: Parts opens at its Pneumatics cards; on **Cylinder** he types its part number, bore 50 and stroke 200
and saves. Parts closes and the card shows his part chosen, the ghost drawn with the symbol his card gave it. His
own one-way flow control comes the same way from the Speed part's New part… (the **Flow or check valve** card), his
own sensor from Sensor part's (the **Sensor** card, a part whose Drawn as starts with the mark). The next time, his
parts stand first, under In this project.

**What is stored.** Nothing new: each item is a record a person makes by hand (devices, their functions and
representations with their orientation, fluid lines with a `tube.part` where rule 10 chose one, the plug's closure,
`DeviceLink` `drives` and `senses`, the actuator's `function_text` and `duty`, a valve's occupancy state, a structure
slot where rule 20 gives a piece another location than the page's). An older project opens as it is. The card's last
choices live in the window, not in the project. **Derived:** the column's items and its fit (rules 1 to 11), the next
free position (rule 16).

**Checks and lists.** No rule is added here; an end that does not fit its port is EW-FL-031's (§2.8 rule 22), and the
Details say it before Apply (rule 20 there). A column leaves no open working port (EW-FL-001) and no `drives` link that
disagrees with its tubes (EW-FL-011); EW-FL-006 names an end whose push-in size no tube part fits (rule 10); EW-FL-017
names the sensors until each is plugged or wired; EW-FL-018 and EW-FL-020 judge the duty typed. EW-LAY-001 asks no
place of any piece (rule 20). The actuator list,
the parts list, the tube list and, once the sensors are connected, the I/O list ("Clamp 1 retracted") take the column
as they take a hand-drawn one.
