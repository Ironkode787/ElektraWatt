# Fluid power: what a pneumatics page and its lists print

A chapter of [Fluid power](11-fluid-power.md), whose table says where each section lives.

---

### 8.4 What a pneumatics page and its lists print

A fitter builds from paper: the pneumatics page tells him what to set and what to close, the lists what to cut, fit
and fetch. He switches the air on when the paper has answered three questions: which pressure comes in and to what is
it reduced, what closes every port without a tube, and which plug goes into which socket.

**The cause.** The project holds each answer and the paper prints none of them. A fact reaches a page only through a
text field of a symbol, and the fields of a fluid symbol are the tag, the function text, the port numbers, the PLC
address and the cross-reference. An electrical symbol also prints its **value** ("C16", "1.5 kW") in its technical
data; a fluid device has no value, neither in that text nor anywhere else that prints. So:

- a supply's pressure is a member of its medium, a regulator's setting a member of its duty; both are read by
  Properties and by the calculation of air and force, never by the page. A designer types "Supply 6 bar" and "Set to
  4 bar" as function texts, beside values the program could print and which then do not follow a change;
- a closed port is a member of the function (`CpOverride.closure`) that only the checks read. The page draws a
  plugged port as an open one, Properties names the medium that stands behind it and not the plug, and no window
  action gives the plug a part, so the parts list, which would count it, has nothing to count;
- a valve set spare prints it in the valve-terminal configuration alone;
- an input module that is drawn on no page is named by no page, and a sensor plugged into it is said to be plugged
  into the station, while the PLC overview names the module;
- the force of a cylinder stands in columns that no list prints unless a person ticks them.

**The missing concept: the value of a fluid device**, one text per device, made in one function and printed by the
page and the lists alike; and beside it, **a closed port is drawn closed and has a part.**

#### The value

1. **Which devices have one**, by what their function is, never by a starter key, so a part, a symbol or a function a
   person made himself has it too:

   | Device | Value | en-GB | nl-NL |
   |---|---|---|---|
   | A source (category group `Source`) | the medium its port's net carries, with its pressure (`Effective::words`) | Compressed air, 6 bar | Perslucht, 6 bar |
   | A regulator or a service unit (`is_regulator`) | the pressure it is set to: its own, else its part's; as set, also where a lower pressure reaches it | set 4 bar | ingesteld 4 bar |
   | A device whose part has cylinder data | piston, rod and stroke, as the air consumption prints them, without the mode of operation, which the symbol draws | 32/12 × 100 mm | 32/12 × 100 mm |

   Every other fluid device has none. The decimal mark is that of the printed language ("ingesteld 2,5 bar").
2. **A value that is not known prints nothing**, never a guess or a question mark: a source without a medium
   (EW-FL-023 names it), a regulator nobody set (EW-FL-025), a cylinder whose part lacks its piston or its stroke.
3. **Where the page prints it.** In the symbol's **technical data** field where the symbol has one; else on a line of
   its own under the function text, in the same field (a function text that is empty leaves the value alone there).
   Every fluid symbol of the starter has a function-text field and none has a technical data field, so no symbol
   changes and a project made before prints its values at once. A symbol without either field prints none, as it
   prints no function text; the person adds "Technical data" or "Function text" to it in the symbol editor, which
   offers both already. The author of a symbol gave the field room for one line. So where the lines about its place
   would lie on the symbol's tag, the first line keeps its place and the further ones **grow away from the tag**, up or
   down; a second line a person types grows the same way. A text the page still cannot place clear of its own symbol's
   texts is EW-CORE-075, as any text on a text.
4. **It is no text of the person's.** Editing the function text on the page or in Properties opens the person's text
   alone; the lists' Function text columns, the PLC tags and the search read that text without the value. A value
   follows its source at once: the medium's pressure, the setting, the part.
5. **The lists print the same value.** The Technical data column of the device list prints it before the
   part's technical values ("set 4 bar"), from the same function; there it stands also for a symbol without a field.

#### Closed ports

6. **The page draws a closed port closed**: at the port's end the bars of the plug symbol at half their size, on a
   stub of half a grid step along the port's direction, outside the outline of a valve terminal's box for a seated
   valve. A port closed with a silencer (`silencer`) draws the silencer's box at half its size there. The mark is
   derived and never stored, turns with its symbol, and prints on every output of the page. To the text placer its bars
   or its box are a fixed drawing and its stub is none: the port's number stands beside the stub, past the bars. A closed
   port has no open-end mark on the canvas. The mark cannot be hidden: it says what is safe.
7. **A plug has a part.** Everything that closes a port (Plug ports, the port's menu entry, Set as spare, the check's
   fix, Drive a cylinder's second port) gives it the plug that **fits**: a part whose main function is a fluid fitting
   of the group `Plug` and whose one port names the same thread as the port (`port_data`, compared without case), or,
   for a push-in port, the same push-in size. Of several the order is the fittings' (§2.4 rule 8): the project's, My
   parts', an installed library's, then the part number. A library part is embedded in the same step. The toast names
   it: "Plugged ports 2 and 4 of -201K1-Q3 with EW-GEN-STP-2." / "Poorten 2 en 4 van -201K1-Q3 dicht gezet met
   EW-GEN-STP-2."
8. **Without a plug that fits the port is closed all the same**, without a part, and the toast says so: "Plugged ports
   2 and 4 of -201K1-Q3. No plug part fits a push-in port of 6 mm: make one in Parts, then Propose fittings… gives it
   to them." / "Poorten 2 en 4 van -201K1-Q3 dicht gezet. Geen blindstop past in een insteek voor een slang
   van 6 mm: maak er een in Artikelen, daarna geeft Koppelingen voorstellen… hem aan deze poorten." A port whose
   data names neither a thread nor a push-in size reads "… Its part names no thread or push-in size for these ports: give them one in
   Parts." / "… Het artikel van het ventiel noemt geen schroefdraad of steekmaat voor deze poorten: geef ze er een in
   Artikelen." A size with a thread reads "port thread M5" / "een poort met schroefdraad M5". Dutch has one word for a
   fluid port, "poort", in every message, menu and row.
9. **Propose fittings…** takes every closed port without a part beside the open tube ends, in groups of their own
   ("2 × plug for a 6 mm push-in port" / "2 × blindstop voor een insteek voor een slang van 6 mm"), each with its list
   of the plugs that fit and None; Apply is one undo step for fittings and plugs together. So a project made before gets its
   plugs with one action.
10. **Properties say it.** The row of a closed port reads "closed with plug EW-GEN-STP-2 · behind it Compressed air,
    6 bar → 4 bar" / "dicht met blindstop EW-GEN-STP-2 · erachter Perslucht, 6 bar → 4 bar"; without a part "closed
    with a plug, no part" / "dicht met een blindstop, geen artikel". Its "⋯" holds **Choose plug…** ("Blindstop
    kiezen…", the parts that fit first, any plug by its number) and **Open the port** ("Poort openen"); the valve's
    menu has Open port 2 where it has Plug port 2 for an open one. A plug that does not fit stays in the list, last, and
    says why; an open port is closed from the menu, not from its row. "Behind it" is left out where no medium reaches
    the port. A port with a silencer reads "closed with silencer …" and offers Open the port alone.
11. **A tube drawn to a closed port opens it** in the same step, whichever command draws it, and says so: "The plug in
    port 2 of -201K1-Q3 goes: a tube starts there now." / "De blindstop in poort 2 van -201K1-Q3 vervalt: daar begint
    nu een slang.", in the window in a toast with Undo. Port and tube are never both stored: a normaliser
    does it (N-FL-8, `port_opening`), so a paste, a script and a line drawn to a silencer do the same. What draws a line
    by itself, a symbol placed with a port facing another, never joins a closed port. **Drive a cylinder** leaves a port
    that is closed already as it is, its plug too.
12. **The parts list** counts each plug on the device of its port, as it does now for a closure with a part. What
    closes something and has no part is named. A blanking plate is a device: EW-CORE-041 names it as every device
    without a part, "-201U1-V4 has no part, so the parts list cannot order it". The plugs of a device are no device, so
    041's "choose one in its Properties" would be wrong; EW-FL-027 names them, a warning, one finding per device:
    "-201K1-Q3: the plugs in ports 2 and 4 have no part and are on no parts list; Propose fittings… gives them one" /
    "-201K1-Q3: de blindstoppen in poorten 2 en 4 hebben geen artikel en staan op geen stuklijst; Koppelingen
    voorstellen… geeft ze er een".
13. **Starter content.** EW-GEN-STP-1, "Blanking plug G1/8", gains its port's thread, G1/8, which its description
    names already; EW-GEN-STP-2, "Blanking plug for a 6 mm push-in port" / "Blindstop voor een insteek van
    6 mm", serves the starter valve terminals. A plug of one's own is made in Parts as any fitting: What it is Plug,
    its port with a thread or a push-in size.

#### The spare valve and the valve terminal

14. **A valve set spare says so.** Where a valve in state spare has no function text of its own, its automatic
    function text (`auto_function_text`) is "Spare" / "Reserve": on the page, in the valve-terminal configuration and
    at its outputs in the I/O list and the PLC overview. A text the person typed wins; Set as used, or a cylinder driven
    from it, takes the word away with the state. The sample's two spare valves are set spare instead of carrying the
    typed word.
15. **The terminal names its modules without valve positions**, one line each under its part number, in the same
    field, as a part of a terminal names its positions: the module's tag and its addresses, "-201K1-K1: I0.0 … I0.7";
    inputs and outputs of one module each their range ("I2.0 … I2.7, Q2.0 … Q2.7"), a module without addresses its
    part number. Printed on each box drawn as positions, on a terminal over several pages on the part that holds the
    supply; not on the terminal's electrical drawings, where the modules have cards. A multipin terminal has none.
16. **A plugged sensor names its socket.** The socket is the module and its pin for the channel (`channel_pin`), else
    the channel's designation: "-201K1-K1:X1". One name everywhere: Properties and the actuator list say "plugged into
    -201K1-K1:X1" / "ingestoken in -201K1-K1:X1" (with its connecting cable, as before), no longer the station; the
    PLC overview has the same module and gains nothing. On the page the mark's third line is the place of the module's
    card where one is drawn ("∞ 105.1-H0": the card prints the sensor at its socket), else the socket, where it
    printed nothing.
17. **The cable overview lists a plugged sensor's cable**, after the cables with a tag: Cable empty, Cable type the
    connecting cable the sensor's part names, else "plugged in, its part names no cable" / "ingestoken, zijn artikel
    noemt geen kabel", From the sensor, To the socket, Length empty. It gets no core rows and no cable tag. The Cables
    list of the window, whose rows are cables to open and edit, does not have it.

#### The cylinder

18. **The page prints a cylinder's sizes, not its force** (rule 1): the sizes are what the fitter compares with the
    part in his hand. A force holds at one setting of a regulator that may stand on another page, and a third line at
    each cylinder runs into the sensors' texts above it.
19. **The air consumption prints the force**, where the sizes and the pressure it follows from stand and whose notes
    explain it already: the columns **Force adv. N** and **Force retr. N** ("Kracht uit N", "Kracht in N") after
    Pressure bar, on the page, in the tab, the CSV and the XLSX, from the same rows as the actuator list's; "—" for a
    single-acting cylinder's return and for a cylinder without sizes. The report is named **Air consumption and force**
    ("Luchtverbruik en kracht") in the list of reports, on the button and on its tab; a block with a title of its own
    keeps it. The page then prints twelve columns (including Load N); the room comes from Nominal flow, headed "Nom. l/min",
    and Dutch Air/cycle ("Nl/cyclus"). The actuator list keeps
    its columns: its twelve fill the sheet.
20. **A magnetic sensor on a cylinder drawn without a magnet** is named by EW-FL-028, information, on in every scheme:
    "-201B1 is mounted on -201M1, which is drawn without a magnetic piston: a magnetic sensor does not switch there."
    / "-201B1 zit op -201M1, die zonder magnetische zuiger is getekend: een magnetische sensor schakelt daar niet."
    Hint: "Check the cylinder's data sheet. If its piston is magnetic, choose Magnetic double-acting cylinder for its
    part in Parts." / "Kijk in het gegevensblad van de cilinder. Is zijn zuiger magnetisch, kies dan in Artikelen voor
    zijn artikel Magnetische dubbelwerkende cilinder." It judges only a
    function of the categories `DoubleActing`, `Cylinder`: the one kind that has a magnetic twin. Of a single-acting,
    cushioned or rodless one the program does not know it, and says nothing. The page adds no word: the filled piston
    is the sign.

#### The tubes

21. **The tube list says the pressure in every tube.** Its Medium cell is the medium and the pressure that stands in
    the tube: "Compressed air, 6 bar" before the regulator and "Compressed air, 4 bar" behind it (no longer
    "Compressed air" and "Compressed air → 4 bar"), "exhaust" and "mixed" as before; it is no longer than it was.
22. **The tube list ends with what is no tube**: note rows across the table on its last page and in the CSV and XLSX,
    as the air consumption's notes, each left out when it has nothing to name, ports in natural order:
    - per plug part "Closed with plug EW-GEN-STP-2: -201K1-Q3:2, -201K1-Q3:4." / "Dicht met blindstop EW-GEN-STP-2:
      …", without a part "Closed with a plug, no part: …" / "Dicht met een blindstop, geen artikel: …";
    - "Screwed into the port, no tube: -201X2 in -201K1:3, -201X3 in -201K1:5." / "In de poort geschroefd, geen slang:
      …", the devices with an end that goes in, by `port_mounted` ([11](11-port-ends.md) §2.8 rule 9).

    So the one list a fitter works from accounts for every port with a tube, a plug or a silencer. The Tube table of
    the window shows the notes under its rows, as the Air consumption and force tab does.
23. **The line to a screwed-in fitting or part is not called a tube**, and the page draws it short and thick (§2.8 rule 16). Its Properties are headed "Screwed in" / "Ingeschroefd"
    with "-201X2 in port 3 of -201K1" / "-201X2 in poort 3 van -201K1" under it, and the empty Tube number row reads
    "none: the device stands in the port. A tube part or a length makes it a tube." / "geen: het apparaat zit in de
    poort. Met een slangartikel of een lengte wordt het een slang." The rows stay, since typing one of them makes it a
    tube (§5.1).
24. **What the lists count of the tubes, the tees and the fittings** is one question, with one answer: **every tube of
    `tube_rows()` that has a part, by its cut length; every fitting set at an end of one; every tee's part, once.**
    One query answers it (`TubePartLines`, `ew-derive`), and everything that counts these parts asks it: the parts
    summary and the order list by `BomRows`, which takes all its lines, and the parts list and a device's own lines
    (`DevicePartLines`), which take a device's. The tube list, the cut list and the tube labels read `tube_rows()`
    themselves, so a tube with a part is in all of them; the consumables count a tube's markers, by the labels, and
    none of its parts.

    - **A line's device** says where it is printed, never whether it is counted: a tube's is the device of its from end, else
      of its to end, a fitting's that of its end, a tee's that of the lowest tube at it that has one. A tube from tee to tee
      or from an interruption point to a tee has none, and nor has a tee with such tubes alone. Its line then has no tag; its
      Folios is the page of the tube or the tee, and the parts list prints it after the devices, by the tube's name.
    - **Counted from** says "3 tees" ("3 T-stukken") of tees, whose device is no reason for them.
    - **A device not fitted** ([03](03-foundations.md) §4.2) has no lines of its own, nor has what it holds, but the tube
      drawn to it is cut and counted. **An order code**
      replaces the parts of the devices it covers, in the parts summary by assembly, and never a tube, a fitting or a tee.
    - From the code go the tube, fitting and tee loops of `DevicePartLines`; a closure's part stays its device's line.

    | Case | Every list, read after |
    |---|---|
    | Three tees in a row on a supply, eight tubes with a part, two of them from tee to tee; Propose fittings… | the metres of the parts summary and the order list are the sum of the eight cut lengths, as the cut list's order row before its rounding; three T fittings |
    | An interruption point to a tee, whose other two tubes run to tees | its tubes and its T are counted; Folios names their page |
    | A tee with one branch at a device | one T, once, on that device, as before |
    | A tube from tee to tee without a length | the parts summary and the order list count it among the pieces without a length, as the cut list does |
    | A cylinder set not fitted; a valve covered by an order code, by assembly | its tubes stay in the summary, its own part goes |
    | A project whose tubes each have a fitted device at an end, and the sample | every quantity as before |

    An older project with such a tube or tee gets the metres and the fittings its order list lacked; its files do not change.

#### What a person can switch off

24. A value goes with **Hide text** on its field, for one symbol or the selected ones, and comes back as every hidden
    text does; under a function text it goes with that text. The modules' lines go with the part number's field. The
    marks of closed ports and the word of a spare valve stay: they say whether the air may be switched on. Every list
    column goes with List columns…. There is no setting for a project.

#### Two ways, and the choice

**What stands on the page.** *A: the value at the symbol* (the rules above). *B: the page says everything*: the medium
and the pressure along every line, "plug 6 mm" at each plug, the force under each cylinder's sizes, the input module as
a cell of the terminal's box with its sockets and their sensors.

| | A | B |
|---|---|---|
| To build | one function for the value, two fields that print a second line, one mark in the scene | also a new kind of line text for the placer, a box of a terminal that grows to its left (seating, parts over several pages and older boxes with it) |
| To keep | nothing stored, no symbol changed | every change of a text or of the box's outline touches the layout's rules |
| The page | one line more at a supply, a regulator, a cylinder and a terminal | on the sample's page the third line at a cylinder runs into the next sensor's cross-reference, and every tube has two texts |

**A is the design.** What B adds, the tube list (rules 21 and 22), the air consumption (19) and the module's card say.

**Where the value prints.** *A field of its own in every starter symbol* would let a person hide or move the value
apart from the function text. It costs a new version of each symbol concerned in both grids, a project made before
prints nothing until its symbols are updated, and a person's own symbol nothing until he adds the field. *The function
text's field* (rule 3) works for all of them at once; a symbol that wants them apart gets the technical data field.

#### What this replaces

- the drawing of a closed port as an open one, and its open-end mark;
- a plug without a part as the only plug the window makes;
- "Compressed air → 4 bar" in the tube list (the arrow stays in Properties, where the way of the medium is read);
- "plugged into" with the station's tag, in Properties and in both Connected through columns;
- the head "Tube (Working)" on a line that is no tube;
- the typed word "Spare" as the way a spare valve says so: in the sample's script;
- the report name "Air consumption" in the guide, the button, the tab and the list of reports.

#### What is stored

Nothing new, and no new format version. `CpOverride.closure.part` exists and is written now; `fluid.port.close` takes
`copies`, as every command that may embed a part does. A project made before opens unchanged and prints the values,
the marks and the notes.

#### What the build touches, and what its tests prove

`ew-derive` (the value beside `tech_data_text`, the plug that fits beside `fits`, `auto_function_text`, the socket in
`input_words` and `through_words`, the tube list's notes); `ew-api` (`slot_values`, the closed ports in the page's
view, the port rows); `ew-scene` (the mark); `ew-commands` (`copies`, the line that opens a port); `ew-reports` (tube
list, air consumption, cable overview, device list); `ew-checks` (the two findings); `ew-viewmodel` (the menu
entries, the toasts, Propose fittings…); `content` (two plugs), the sample's script and the guide.

A test proves each of these, and fails without the change:

- a source, a regulator and a cylinder made with a person's own part and own symbol print their values, in both
  languages, and a changed pressure changes the page and the device list;
- editing a function text on the page opens the text without the value;
- each action that closes a port gives the plug that fits and draws the mark; with no plug that fits it closes the
  port and says why; a tube drawn there takes the closure off, in one undo step;
- a valve set spare prints its word, and driving a cylinder from it takes the word away;
- a sensor plugged into a module drawn nowhere prints its socket, and the page, Properties, the actuator list and the
  cable overview give the one name;
- the tube list's notes name every closed port and every screwed-in fitting, and none that is a tube;
- the air consumption's headings print at one size in both languages with the two columns;
- the finding on a magnet names the plain double-acting cylinder and no other kind.

The pages are looked at after the build at 1920 × 1080 and 2560 × 1440: the sample's page 201 with a regulator set and
an input module drawn nowhere.

#### What it does not do

It chooses *what* is printed and in which field, not where a crowded page puts the text ([06a](06a-texts-window.md)
§5). It gives no blanking plate a part by itself: no part says that it is one, so the part list of a blanking plate
leaves out what has a function of its own, a rail, a fitting or a cylinder, and offers the rest. It prints no length of a
plugged sensor's cable: no part names one. A designer's own "Set to 4 bar" stays beside the program's "set 4 bar" until he
takes it off.
