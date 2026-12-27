# Symbols, parts and macros: pneumatic parts by kind

A chapter of [Symbols, parts and macros](07-symbols-parts-macros.md), whose table says where each section lives.

---

### 5.14 Pneumatic parts by kind

**The concept.** A designer with a maker's data sheet makes a pneumatic part where every part is made: in Parts,
through What is it? (§5.5). Its Pneumatics cards are the kinds a machine needs. A card begins the sheet with the piece
the kind is drawn as, and the sheet asks for that kind's fields in the data sheet's words and for nothing that no
feature reads. The kind is not stored: it is read from the part (its part kind, its pneumatic section and the function
definitions of its pieces), so a starter part, an older part and an imported one show their kind's fields when they
open, with no step on open, and a part whose piece is changed shows the fields of its new kind at once. There is no
form of its own and no second place: what follows is the sheet of §5.4 as a pneumatic part shows it. The pneumatic
data and what reads them are [11](11-concepts-rules.md) §2.6's; this section says which of them each kind shows, how
they are entered, and the three things the sheet does for a pneumatic part alone: a valve's coils follow its function
(rule 4), a port is no clamp (§5.14.2), and a cylinder's piston and stroke are read from its type (§5.14.3).

**The cards.** What is it? holds them in its group **Pneumatics** (Pneumatiek), the last of its four groups:

| Card (en-GB / nl-NL) | Its line (en-GB / nl-NL) | It begins as | The functions it is for |
|---|---|---|---|
| **Valve** / Ventiel | "On its own: its function, its coil, its ports." / "Op zichzelf: zijn functie, zijn spoel, zijn poorten." | a device with a pneumatic section, drawn as `ew.fn.valve-5-2-sol-spring` and one `ew.fn.valve-coil` (A1, A2) | `ValveDirectional` |
| **Valve for a terminal** / Ventiel voor een ventieleiland | "On a valve terminal: its function and its flow." / "Op een ventieleiland: zijn functie en zijn debiet." | the same, its coil the terminal's solenoid inside the valve, `ew.fn.valve-solenoid` (14) | `ValveDirectional` |
| **Valve terminal** / Ventieleiland | "Its positions, its bus node or plug, its ports." / "Zijn posities, zijn busknoop of stekker, zijn poorten." | a bus node with a PROFINET port, drawn as a box, with Positions 4 and Solenoids per position 2; its outputs and its pins follow ([11](11-valve-terminals.md) §3.2, "What Kind makes of the part") | — |
| **Cylinder** / Cilinder | "Piston and stroke, read from its type." / "Zuiger en slag, gelezen uit zijn type." | drawn as `ew.fn.cylinder-double-acting` | `CylinderFluid` |
| **Gripper or drive** / Grijper of aandrijving | "A gripper, a rotary drive: its mode of operation." / "Een grijper, een zwenkaandrijving: zijn werking." | drawn as `ew.fn.gripper-parallel` | `CylinderFluid.Gripper`, `CylinderFluid.SemiRotary` |
| **Sensor** / Sensor | "On a cylinder or in a line: its output and its pins." / "Op een cilinder of in een leiding: zijn uitgang en zijn pennen." | drawn as `ew.fn.cylinder-sensor`, then `ew.fn.proximity-sensor-pnp` (BN, BK, BU), as EW-GEN-CYS-1 ([11](11-actuators-sensors.md) §3.4 rule 2) | `CylinderSensor`, `FluidSensor`, `Vacuum.Switch` |
| **Air preparation** / Luchtbehandeling | "A filter, a regulator, a service unit: its flow." / "Een filter, een regelaar, een verzorgingseenheid: zijn debiet." | drawn as `ew.fn.frl` | `AirPreparation` |
| **Flow or check valve** / Smoor- of terugslagventiel | "A one-way flow control, a non-return valve: its ports." / "Een eenrichtingssmoorventiel, een terugslagventiel: zijn poorten." | drawn as `ew.fn.flow-control-one-way` | `FlowControl`, `FlowLogic` |
| **Fitting** / Koppeling | "Its thread, the tube it takes, its form." / "Zijn schroefdraad, de slang die hij neemt, zijn vorm." | an accessory with a fitting section, never drawn | — |
| **Tube** / Slang | "Its diameters and its pressure." / "Zijn diameters en zijn druk." | a tube sold by the metre | — |
| **Other pneumatic device** / Ander pneumatisch apparaat | "A silencer, an ejector, a suction cup: drawn with a symbol." / "Een geluiddemper, een ejector, een zuignap: getekend met een symbool." | a device with a pneumatic section and no piece | every pneumatic function |

**The rules.**

1. **One group, a row per family.** The eleven cards stand in the three columns of the other groups, in the order of
   the table: the valves (Valve, Valve for a terminal, Valve terminal), the drives (Cylinder, Gripper or drive,
   Sensor), air and lines (Air preparation, Flow or check valve, Fitting), then Tube and Other pneumatic device. The
   cards of a row tell each other apart by their lines: Valve's "On its own" stands beside Valve for a terminal's "On a
   valve terminal", which is how the valve for a terminal is found without the guide. At 1920 × 1080 the question is
   taller than its view: New part… opens it at its top, as for any part, and New pneumatic part… (rule 10) opens it
   scrolled to its end, so that the four rows of Pneumatics and Or start from are in view, the Cabinet cards above
   them and the Devices a scroll away. At 2560 × 1440 the cards grow with the width and the question fits whole.
2. **A card is a start,** declared once among the starts of the place (`ew_api::parts::STARTS`, §5.5): its kind and
   presets and the pieces it begins with by their function definitions. The function categories a card is for (a
   category, or a category and its second level, as `CylinderFluid.Gripper`) are its kind's, declared with the kinds
   (`ew_derive::part_fields::PneuKind::categories`), where rule 3 reads them: the readers of a part's fields cannot
   reach the starts. Those categories are the one place that says which functions a card is for: What it is lists
   the pieces of them first and then every other piece; the kind (rule 3) reads them; New part… of Choose part… finds
   its card by them (rule 11).
3. **The kind a part is** is read from the part, the first of these that holds, and never stored:
   1. **Tube**: its part kind is tube;
   2. **Fitting**: it has a fitting section (`fluid.fitting`);
   3. **Valve terminal**: its pneumatic section has positions, a range of positions or plug pins;
   4. **Valve for a terminal**: its main function is a directional valve, and it has coil pieces, each inside the valve
      (its function definition's connection points are not physical, as `ew.fn.valve-solenoid`'s);
   5. the card whose categories hold its main function's categories, the card that names the second level before the
      one that names the category alone (a gripper is Gripper or drive, not Cylinder); the main function's categories
      are those Listed under reads (§5.4: his own Listed under, else the main piece's);
   6. **Other pneumatic device**: any other part with a pneumatic section or with a piece that has a pneumatic port.

   A part none of these holds for is no pneumatic part: its sheet has no Pneumatics group. A part made from the
   Device with symbols card and drawn as a cylinder is a cylinder all the same: the kind follows the piece, not the
   card it began from.
4. **A valve's coils follow its function.** A valve's solenoids are those its valve function's switching model names
   (14 for a monostable valve; 14 and 12 for a bistable one and for a 5/3 valve, [11](11-concepts-rules.md) §2.6). The
   sheet keeps one coil piece per solenoid after the valve piece, adds or removes them when another valve function is
   chosen, and shows them under Pneumatics as **Solenoids** (Spoelen), not typed; Save writes `fluid.solenoids` from
   them. A coil piece of Valve is `ew.fn.valve-coil`, its pins waiting greyed as A1, A2 (B1, B2 for the second, as the
   starter valves name them); of Valve for a terminal it is the solenoid inside the valve, named 14 or 12. A coil piece
   whose pins were named and that goes with a valve function is said on the table's line before Save ("Coil 12 goes
   with the valve function, its pins B1 and B2 with it." / "Spoel 12 gaat met de ventielfunctie mee, met zijn pennen B1
   en B2."). So a valve of one's own is, from its first Save, a valve part to normaliser N-FL-1 and to the coil check,
   as a starter valve is. A valve worked by a lever, a push button or a pilot has no solenoid and no coil piece.
5. **Mode of operation follows the piece.** While Mode of operation is empty it shows, greyed, what the cylinder piece
   draws (two working ports, A and B: Double-acting; one: Single-acting; by their role, whatever the maker names them), and the features that read it take that; a
   value typed wins. Nothing is written for the greyed value, as for Listed under (§5.4).
6. **What it is shows pictures for pneumatic pieces.** In the list of What it is, a row of a pneumatic piece is two
   rows high, its symbol drawn at its left, so that "5/2 valve, solenoid and spring" is a picture to click; the picture
   beside the sheet follows the list's active row where it is a pneumatic piece's, and shows the piece chosen while an
   electrical row is active. A pneumatic piece is pictured, in the list and beside the sheet, by its fluid page's
   symbol. Electrical pieces keep their rows.
7. **What a kind shows** is the table below; a field or a group a kind does not show is shown where the part holds a
   value in it, so nothing held is ever hidden (a starter part, an imported part, a part typed by hand). A field so
   shown that is emptied stays while the part is open, the sheet holding still (§5.4), and is not shown the next time.
8. **What a kind leaves out** besides: **In the cabinet**, and its picture beside the sheet, is not shown for a
   Cylinder, a Gripper or drive, a Sensor, a Flow or check valve and a Fitting, which sit on the machine or in its
   lines where no layout places them; Technical data's electrical values (Rated current, Load current, Power,
   Voltage) only where a piece has an electrical pin (a valve's coil, a sensor), and Voltage not for a Valve or a
   Valve for a terminal, whose voltage is asked once, as Coil voltage; **Connection points** only where a
   pin is not a port (§5.14.2); **On the schematic** not for a Fitting and a Tube, which are never drawn; **Network
   ports** and **PLC** are offered only on a Valve terminal (as its Kind asks), a Sensor and an Other pneumatic
   device. **Cylinder** is shown on the kinds of the table only and offered on demand on no other part.
9. **Not asked at all:** Cushioning, Position sensing, Type of reset, Manual override, Operating pressure and
   Theoretical force. The piece draws the first four (the cylinder's symbol its cushioning and its magnetic piston, the
   valve function its reset and its manual override), the type and the description carry them in the maker's words,
   and nothing computes with them; the force is computed (air consumption and force, [11](11-concepts-rules.md)), and
   the pressure is the medium's.
10. **Fluid ▸ New pneumatic part.** The Fluid tab's group Place ends in a small button **New part** (Nieuw artikel),
    under Add sensors…: a group of its own would fold the tab's last groups at 1920 × 1080 in the pseudo-locale, and
    the button under Add sensors… takes no room. The menu and the palette read "New pneumatic part…" / "Nieuw
    pneumatisch artikel…"; its icon is a box with a plus. The action `fluid.part_new`: Parts opens on What is it? at its
    Pneumatics cards, as `parts.new {group: "pneumatics"}` opens it (`group` names a group of the question; another
    name is refused as a parameter that is not known). It is greyed where the project cannot be written (none open, or
    open read-only), as the Fluid tab's other commands are. The device browser opened at the pneumatic parts (Fluid
    symbol, Valve terminal, Air supply) has New part… at its foot as always; there it opens the question at its
    Pneumatics cards too.
11. **A part for a device that has none** is Choose part…'s New part… (§5.11). On a device whose main function is one a
    pneumatic card is for (rule 2), it opens that card's sheet at once, with the device's function as the first piece
    and the device's symbol as that piece's symbol, so that the part draws the device as it is drawn; Save and use for
    -201M1 returns to the dialog with it chosen, as for any part. A valve at a terminal's position opens Valve for a
    terminal. A function of a library of his own, which What it is cannot name, leaves the card's first piece as it
    begins. A device of another function opens What is it? as before.
12. **Use it now.** The toast of the Save of a new part ("… is in the project and in My parts.") offers **Use it now**
    (Nu gebruiken) for a kind a page places by itself: Parts closes as Back closes it, and the part is placed as the
    Fluid tab's Place buttons place it, on the page shown where it is a fluid page, else on the nearest fluid page or
    a new one: a drawn kind on the pointer as the device browser gives it (`place.pick`), a valve terminal with its
    Positions card ([11](11-valve-terminals.md) §3.2 rule 2), a tube as the Tube tool with it as its tube. A valve for a
    terminal, a sensor and a fitting are placed where they belong (a terminal's position, Add sensors… on a cylinder, a
    tube's end), so their toast offers nothing. It is offered for a part made in Parts itself, not for one made in
    passing (for a field, from the part dialog or a station's view) nor for one of a series (Save and another); with no
    project open there is none.
13. **Reads as.** The sheet's heading (the part number, the description, the maker) is how the parts list names the
    part; no second line repeats it.

**What a kind shows.** The fields of [11](11-concepts-rules.md) §2.6, by the kind of rule 3; the readers are the
features of Ready for (§5.7):

| Field (en-GB / nl-NL) | Member | Shown for | Read by |
|---|---|---|---|
| Coil voltage / Spoelspanning; Coil current / Spoelstroomsoort | `fluid.coil.voltage`, `fluid.coil.env` | a part with solenoids: Valve, Valve for a terminal | Coil check (EW-FL-009) |
| Solenoids / Spoelen, not typed (rule 4) | `fluid.solenoids` | a part with solenoids | the coil functions (N-FL-1), Coil check |
| The table **Ports** (§5.14.1) | `fluid.ports[]` | a drawn kind with a pneumatic port: Valve, Valve for a terminal, Valve terminal, Cylinder, Gripper or drive, a Sensor with a port (a pressure switch), Air preparation, Flow or check valve, Other | Pneumatics (the pages and their lists), Tube check (EW-FL-006), the fittings proposed, air consumption and force |
| Kind, Positions, Min. positions, Max. positions, Solenoids per position | `fluid.positions`, `fluid.position_range`, the station's outputs or `fluid.pins` | Valve terminal | [11](11-valve-terminals.md) §3.2, "What Parts shows" |
| Internal or external / Binnen- of buitendraad; Fitting thread / Schroefdraad; Stem diameter / Diameter steeknippel (one with a stem); Fitting for a tube of / Voor slang van; Further tube sizes / Verdere slangmaten ([11](11-port-ends.md) §2.8 rule 28); Form / Vorm | `fluid.fitting` | Fitting | Tube check, the parts list, the fittings proposed ([11](11-concepts-rules.md) §2.4) |
| Piston diameter, Piston rod diameter, Stroke (group Cylinder) | `fluid.cylinder.piston`, `.rod`, `.stroke` | Cylinder | air consumption and force, the actuator list |
| Mode of operation / Werking (group Cylinder) | `fluid.cylinder.acting` | Cylinder, Gripper or drive | the same |
| The group Tube | `fluid.tube` | Tube | Tube check, the tube and cut lists |
| The galleries, a regulator's outlet and pressure, an ejector's vacuum port | `fluid.galleries[]`, `fluid.transform` | where held: they are a supply plate's, a regulator's and an ejector's; no starter part gives a pressure, which a regulator takes in its Properties ([11](11-concepts-rules.md) §2.5) | [11](11-algorithms-outputs.md) §5 |

A tube shows no Pneumatics group, a fitting no Ports and no coil, a cylinder no coil.

**What a person sees.** *The plan's case.* He chooses Fluid ▸ New pneumatic part: Parts shows the Pneumatics cards
at the top of the question. He clicks Cylinder. The sheet asks Identity; On the schematic with Cylinder,
double-acting and its ports A and B greyed; Pneumatics with the table Ports, its rows A and B; Cylinder with Piston
diameter, Piston rod diameter, Stroke and Mode of operation, greyed "Double-acting"; Goes with it. No In the cabinet,
no Connection points, no coil. He types the maker Example, the part number 1234567 and the type CY-32-100-PPV-A, and
Tab: Piston diameter 32 and Stroke 100 stand there, each with the information mark "Its type
CY-32-100-PPV-A reads the same."; he types the rod 12, chooses What it is "Cylinder, double-acting, magnetic piston" (his type's A:
position sensing) from its picture, and G1/8 at A and B. Ready for has nothing lacking. Save: "Part 1234567 is in the
project and in My parts." with Use it now, which puts the cylinder on the pointer on 201. He clicks Valve for a
terminal: its rows 2 and 4, Standard nominal flow rate 400 and Push-in 6 at both, Coil voltage 24 V DC, Solenoids 14;
he chooses the valve function "5/2 valve, solenoid and spring" from its picture. He clicks Sensor: the mark and the PNP
piece, the cores BN, BK and BU as his data sheet names them; and Fitting: Fitting thread G1/8, Fitting for a tube of
6 mm, Form Straight. *Parts of his own:* every value above is entered in Parts and nowhere else; a symbol of his own
(§5.6) as the piece gives the kind of the function he chose for it; Another like it on his cylinder with another type
follows the new type. The customer's maker after the drawing: Make my own on the generic valve, or New part… and then
Replace in this project…, lists every device that changes before Apply.

**Stored and derived.** No member is new and the project format does not change: the part data are
[11](11-concepts-rules.md) §2.6's. A valve of one's own has `fluid.solenoids`, written by Save from its function (rule 4),
as a starter valve has. A valve's coil voltage is held once, in `fluid.coil` (the starter valves no longer repeat it
among their technical data); the valve's technical text at its symbol, the lists, its Properties and its part's card
show it as its coil voltage (`coil_voltage`, 24 V) over an older copy's technical value, and one reader
(`ew_derive::coil_voltage`) gives it to EW-FL-009 and EW-PLC-014 alike, which reads a valve's coil power there too
([10](10-plc-behaviour.md)). The kind, the fields a kind shows, the greyed Mode of
operation and the marks of a type's reading are derived; the cards are the starts' declaration, their categories the
kinds' (rule 2). An older project and its parts open unchanged, with no step on open, and show their kind's fields.
The commands are new, not the format: `fluid.part_new` and the parameter `group` of `parts.new`. The import's table
gains fluid rows and rows that name a group ([14](14-eplan-dxf-step.md) §5.2), a data file of the import, not of a
project.

**Checks and lists.** Ready for lists what a kind's readers lack and no more (the table above);
Clamp check counts no port (§5.14.2). The coil check (EW-FL-009) reaches a valve of one's own once its solenoids are
written. The parts list prints a part as before.

**Left out.** A valve's function read from its type (the sheet asks it in one click); a table of type families a
person extends (one rule reads the families that write series-piston-stroke, and the others are typed in a minute);
cushioning and position sensing as fields (rule 9); a second Reads as line (rule 13).

#### 5.14.1 The table Ports

The table is titled **Ports** (Poorten), with the line "Its pneumatic connections, port by port, as the data sheet
gives them" / "Zijn pneumatische aansluitingen, poort voor poort, zoals het gegevensblad ze geeft". Its columns follow
the kind; a column a kind does not show is shown where a row holds a value in it (rule 7):

| Column (en-GB / nl-NL) | Member | Valve | Valve for a terminal | Valve terminal | Air preparation | Cylinder, Gripper or drive, Sensor, Flow or check valve, Other |
|---|---|---|---|---|---|---|
| Port / Poort | `designation` | yes | yes | yes | yes | yes |
| Position of the port / Positie van de poort | `position` | — | — | yes | — | — |
| Connection / Aansluiting | `connection` | yes | yes | yes | yes | yes |
| Push-in for a tube of / Insteek voor een slang van (mm) | `push_in_od` | yes | yes | yes | yes | yes |
| Barb for a tube of (inside) / Slangpilaar voor een slang van (binnen) (mm) | `barb_id` | where a port is a barb | where a port is a barb | where a port is a barb | where a port is a barb | where a port is a barb |
| Standard nominal flow rate / Nominaal normdebiet (l/min) | `qn` | yes | yes | — | yes | — |
| Port thread / Poortschroefdraad | `thread` | yes | yes | yes | yes | yes |

1. **The rows begin as the ports the pieces draw,** in their function definition's order (A, B; 1 to 5; a service
   unit's 1, 2, 3), each named in its Port cell as text: as the piece names that pin, else as its function definition
   names the point, so that a part whose pins carry a maker's names (a cylinder's 1 and 2, read from its file,
   [14](14-eplan-dxf-step.md) §5.2.1) has one row per port under the name its devices print and the port's readers
   look up. A valve for a terminal's rows are its working ports 2 and 4
   (where its function has a 4), since 1, 3 and 5 are the terminal's; a valve terminal's rows are 2 and 4 with no
   position. A row whose other cells are empty is not written. Add port (Poort toevoegen) adds a row for a port the
   pieces do not draw: a pilot port, a terminal's port at one position.
2. **A terminal's row without a position holds for every position** that has no row of its own, and a row with a
   position wins for that position, so a terminal of 4 to 24 positions is two rows. The readers of a port's data
   (`ew_derive::fluid`, the ports a manifold supplies, [11](11-concepts-rules.md) §2.6) read them so.
3. **Connection** says what the port is: Internal thread, External thread, Push-in for a tube, Stem for a push-in port or
   Barb for a tube. Empty, it shows in grey what the row's size gives. A port with an external thread or a stem goes into
   another part's port, without a tube and a fitting: [11](11-port-ends.md) §2.8 rules 1 and 25 to 27, with a fitting's own fields in
   rule 28.
4. A value refused is refused in its cell, on the table's message line (§5.4 rule 1): a push-in size is a length above
   zero, a flow a number above zero in l/min; a thread is text.

#### 5.14.2 A pneumatic port is no clamp

A pin of a part is a **port** when the connection point it stands for, of its piece's function definition, has a
fluid discipline (pneumatic, vacuum or hydraulic, `CpDef.discipline`). A port takes a tube, not a wire:

1. Connection points has no row for it, and Clamp check, Ferrule choice and Incomplete ask nothing of it (Ready
   for: "It has no pin that takes a wire: this does not apply." / "Het heeft geen aansluiting die een draad neemt:
   dit geldt niet."); it is named under On the schematic as any pin is. Where a reader of a pin's clamp finds no pin
   named that takes a wire (a sensor's pins not named yet, or ports alone), Ready for says "No pin of it that takes a
   wire is named: this applies once one is." / "Geen aansluiting ervan die een draad neemt is benoemd: dit geldt
   zodra er een is.", never that it does not apply.
2. A part's other pins are clamps, as on any device: a stand-alone valve's coil pins A1 and A2 are asked what a wire
   needs, as a relay coil's are, and so are a sensor's and a pressure switch's contact pins.
3. Where the function definition cannot be read (its library is missing), the pin is a clamp.
4. **A wire of a cable moulded on is no clamp either**, on any device, pneumatic or not: with **Cable moulded on** ticked
   under Goes with it, the pins named by a conductor's colour (BN, BK, BU) are the maker's work
   (`ew_derive::lead::moulded_pin`). Connection points leaves them out (the group goes where the part has no other
   clamp; a value given before the tick stays in sight), Incomplete and the features that read clamps ask nothing
   of them (Ready for: "Its cable is moulded on: no wire is landed on its pins." / "De kabel is aangespoten: er
   komt geen draad op de aansluitingen."), and the clamp check (EW-POT-010) and the offer's "clamp sizes not given"
   pass them by, whatever clamp the part gives. The tick taken off, they are clamps again. The tick stands on
   the sheet of a device with such a pin, named or still greyed in its cell. A sensor whose cable plugs
   on (M8, M12) lands no wire on its pins either, and no field says so yet: it is asked for clamps.

The clamp range's reader and the pieces' clamp check both read the pin so, not the part: neither asks a clamp of a
cylinder's ports A and B, and both ask one of a valve's coil pins. The starter solenoid valves' coil pins carry the
clamp of the plug they take (screw, 0.5 to 1.5 mm², one wire), so that they stay ready for the clamp check.

#### 5.14.3 A cylinder's piston and stroke from its type

1. **Where.** The Identity field **Type** (Type), which is what a maker's data sheet calls it beside the part number;
   where Type is empty, the part number is read in its place (a maker whose number is the type).
2. **What reads.** One rule, built in, with no table and no setting: split at its hyphens, the type's first group
   holds a letter (the series), and of the later groups exactly two are whole numbers, one right after the other and
   above zero: the piston diameter and the stroke in millimetres, leading zeros read (0100 is 100). CY-32-100-PPV-A
   reads 32 and 100; CY-S-10-25-P reads 10 and 25 (S is passed). Any other type reads nothing: ABC32-100Z (the piston
   inside the series) and XY-S032-0100 (one whole number) give no reading, and so does XY-40-16-160-A, whose three
   numbers do not say which is which. A field is filled only where the code leaves no doubt, never wrongly.
3. **Only a cylinder.** The reading is made on a part of the kind Cylinder alone (rule 3), never on a gripper or a
   rotary drive, whose second number is a jaw stroke or an angle, nor on another kind.
4. **When.** When the Type (or the part number read in its place) is changed, at each change the sheet is given, and
   when a part with a Type becomes a cylinder (its piece chosen); never when a part opens. A size that holds the
   reading before follows the next (rule 5), so what stands when the Type is left is that Type's reading.
5. **What it fills.** Piston diameter and Stroke, each where it is empty or holds what the type before it read, so a
   part made Another like it and given another type follows it; a value typed otherwise stays. Piston rod diameter and Mode
   of operation are not read. The values are the draft's: Save writes them and Discard drops them, with the rest.
6. **How it is shown for confirmation.** A size that equals the reading carries the information mark, its bubble
   "Its type CY-32-100-PPV-A reads the same." / "Zijn type CY-32-100-PPV-A leest hetzelfde."; a size that differs carries it
   with "Its type CY-32-100-PPV-A reads 32 mm." / "Zijn type CY-32-100-PPV-A leest 32 mm.", a note and never a
   warning, since the value typed is the part's. A type that reads nothing while the sizes are empty adds to their
   warning and to Ready for's line: "Its type gives no piston and stroke: they are read from a type written
   series-piston-stroke, such as CY-32-100. Type them here." / "Zijn type geeft geen zuiger en slag: die worden
   gelezen uit een type geschreven als serie-zuiger-slag, zoals CY-32-100. Typ ze hier." The marks are derived, from
   the Type and the sizes as they stand.
7. **The EDZ import** reads the same way, for a part whose main template maps to a cylinder's function definition:
   the type number, else the part number, gives `fluid.cylinder {piston, stroke}` ([14](14-eplan-dxf-step.md) §5.2).
   A part imported before takes its sizes when it is imported again (the update lays what the file knows over it),
   and shows the marks of rule 6 when it opens in Parts.

#### 5.14.4 Replacing a valve everywhere

Replace in this project… (§5.11) of a valve part by another keeps every device that uses it where it is:

1. By a valve of the same valve function, the devices keep their functions, their places and their tubes; only the
   part changes.
2. By a valve of another valve function, normaliser N-FL-1 replaces the valve function's definition in place
   ([11](11-concepts-rules.md) §4.2): the device keeps its ID, its symbol's place, its position on a terminal and every
   tube at a port its new function has too; a tube at a port the new valve lacks is deleted with a notice, which the
   preview lists before Apply.

The test of it works on a copy of the sample: the valve on the terminal -201K1 is replaced everywhere by a valve for a
terminal made from its card with another valve function (5/2 with two solenoids); the valve keeps its ID, its
position, the place of its symbol on 201 and the connections of the tubes at its ports 2 and 4. Where one of these
does not hold, the replacement is mended so that it holds, in N-FL-1, the one rule a valve's functions follow.

#### 5.14.5 A sensor without its electrical piece

A Sensor part whose only piece is its mark (one an EDZ brought, [14](14-eplan-dxf-step.md) §5.2.1 rule 8, or one whose
electrical piece a person removed) is plugged only ([11](11-actuators-sensors.md) §3.4 rule 2): it is mounted on a
cylinder and listed, and no wire is drawn to it. The pins it holds that no piece takes (an imported sensor's wires BK,
BN and BU) stand alone under Connection points, as any such pin does.

1. On the schematic shows, under the mark, the row **Its electrical piece: choose…** / **Zijn elektrische deel:
   kiezen…**, which opens What it is on the functions with electrical pins. Its Pins cell names the pins that wait:
   "its wires BK, BN, BU wait for it" / "zijn draden BK, BN, BU wachten erop", else nothing. The list begins with the
   functions whose points have the names that wait, then the sensors, then the contacts, then the others.
2. The piece chosen there takes the pins that wait, each on the point of its function definition that has its name
   (a three-wire sensor's BN, BK and BU, whatever their order), or, where none has such a point, in their order; never
   more than the piece has points: a pin that finds no point waits on, and the row of rule 1 names it again. Its pin
   cells show them, a person may rename them as any, and a pin keeps the description its file gave it.
3. Until then Ready for's Schematic is a lack: "Plugged only: its wires are drawn once it says its electrical piece."
   / "Alleen ingestoken: zijn draden worden getekend zodra het zijn elektrische deel noemt."; Clamp check and Ferrule
   choice say that no pin of it that takes a wire is named (§5.14.2 rule 1).
4. The piece chosen stays when the part's file is imported again ([14](14-eplan-dxf-step.md) §5.2.3 rule 5).
