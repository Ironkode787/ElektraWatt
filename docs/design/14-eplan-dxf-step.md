# Interoperability: import, export and migration: EPLAN data, DXF and DWG, STEP and PLC exchange

A chapter of [Interoperability: import, export and migration](14-interop.md), whose table says where each section lives.

---

## 5. EPLAN data

### 5.1 What EW reads

| Tier | Data | Release |
|---|---|---|
| A | EDZ part data, parts XML, report spreadsheets (device, terminal, wire lists), PDF/DXF pages as underlays | 1.0 |
| B | Project XML `.epj` (structure, devices, part numbers, connections), built from observed files | Later, experimental (FR-IMP-031) |
| C | `.elk`, `.edb`, `.zw1`, `.zw0`, `.elp`/`.els`/`.elx`/`.elr`/`.ell` | never |

EPLAN macros (`.ema`, `.ems`, `.emp`) reference EPLAN's own symbol libraries; their graphics are never reproduced.

### 5.2 EDZ part import

- **Container.** 7-Zip normally, ZIP for a minority (C-1, EW-IMP-203); content sniffing decides. Encrypted archives
  are refused. Members are read under the archive limits of §11, and only `*.part.xml`, pictures, drilling and
  connection-point data, and the schematic macro a part without function templates names (§5.2.1 rule 3), are
  opened.
- **Initiation.** User action only, local file only; the Data Portal terms notice is shown before the first EDZ
  import of a session and logged (EW-IMP-201, FR-IMP-026; wording in [07](07-symbols-parts-macros.md) §3.6). The
  network sandbox job asserts that the import opens no connection (NFR-PRIV-01).
- **Target.** A user or company library, never a project directly; projects pick parts up through assignment or the
  previewed "update from library" (FR-PRT-014, AC-38).

| EDZ / parts XML | EW part field |
|---|---|
| `P_ARTICLE_PARTNR`, `P_ARTICLE_MANUFACTURER` | part number (`pn`, `pn_norm`), without the maker's short code; manufacturer by its name, through the master's names and aliases (§5.2.2) |
| `<address>` (`P_PART_ADDRESS_SHORTNAME`, `P_PART_ADDRESS_LONGNAME`, else `P_PART_ADDRESS_NAME1`), of an EDZ's `*.manufacturer.xml` or a parts XML | the name of the maker the parts name by that short code (§5.2.2) |
| `P_ARTICLE_ORDERNR`, `P_ARTICLE_TYPENR` | order number, type number |
| `P_ARTICLE_DESCR1`, `P_ARTICLE_DESCR2` | `MlText`: `de_DE@text;en_US@text;` → {de-DE, en-US} (FR-I18N-008); `;;` inside a string is a literal separator |
| `P_ARTICLE_PICTUREFILE` | picture asset, user library only |
| `<variant>` (`P_ARTICLE_VARIANT`) | part variant |
| `<functiontemplate connectionDesignation connectiondescription terminalNr functiondefinition>` | template function with CPs; FnDef through `fndef-map.toml` (EPLAN category/group/id → EW FnDef), else a generic pin (EW-IMP-202) |
| `P_ARTICLE_GROUPSYMBOLMACRO` (a part without templates) | its functions, read from that macro as templates (§5.2.1 rules 2 and 3) |
| `P_ARTICLE_PRODUCTSUBGROUP` | a tube part or a fitting (§5.2.1 rule 1) |
| `P_ARTICLE_CONNECTIONDESIGNATION` (of the first `<variant>`) | the threads of a drawn fluid part's ports (§5.2.1 rule 9) |
| `<accessorylist>`, `<freeproperty>` | accessories; user properties |
| `<drillingPosition>`, connection-point patterns | `FeaturePattern`, 3D CP data in the EW part frame with the source transform kept ([12](12-panel-layout.md) OQ 13) (FR-IMP-027) |
| `.e3d` | ignored in favour of STEP (EW-IMP-204) |
| provenance | source file SHA-256, import date (`as_of`), source "EDZ", licence "vendor terms" (FR-PRT-017) |

- **Pins.** The template order is kept; natural sort applies within a group of equal function definitions. Duplicate
  designations stay distinct by CP index (REF-029): the 2904602 template yields L, N, PE, +, +, −, −.
- **Fluid parts.** A pneumatic part comes in as its kind, with its ports, its coils and what else its file says with
  certainty (§5.2.1).

#### 5.2.1 Fluid parts from a maker's files

**The concept.** A maker's EDZ for a pneumatic part often holds no function template: the part's functions stand in
the schematic macro the part names and the archive ships, and the part file adds EPLAN's product group and its ports'
connection designations. The import makes of it what the card of its kind makes in Parts ([07](07-pneumatic-parts.md)
§5.14): a tube or a fitting by its product group, a drawn part by its pieces with its ports, its coils and its pilot,
a cylinder with its threads and the sizes its type reads. It never guesses: what the file does not say with certainty
stays empty, and the part's card asks for it as it asks a part made by hand (Lacks something, Ready for), a sensor's
electrical piece among it, which no number of EPLAN's names. The macro
is a second format, read as narrowly as the part file: a few attributes of one variant; nothing is drawn from it
(§5.1).

**The rules.**

1. **A tube and a fitting by their product group.** `P_ARTICLE_PRODUCTSUBGROUP` is EPLAN's own numbering of its parts
   management's product subgroups, the same for every maker. Three name a kind that is never drawn:

   | Subgroup | EPLAN's word | The part |
   |---|---|---|
   | 82 | Tubes | a tube part (`kind: tube`) |
   | 217 | Pipes | a tube part |
   | 126 | Screw connections | a fitting (`kind: accessory`, `fluid.fitting {}`) |

   Such a part reads no function, neither its templates nor its macro: it has no piece and no pin. A tube part's
   template on a connection (EPLAN's category 4, whose designation is the connection's colour or number) gives its
   colour, `fluid.tube.colour`, where the designation is a colour code as EW writes one (BU, BK, GNYE), else nothing.
   Every other part's kind follows its pieces (doc 07 §5.14 rule 3): a product group names no valve's way and no
   cylinder's acting, and the import takes no piece from one.
2. **Where the functions come from.** A part's function templates; a part with none, the functions of its schematic
   macro (`P_ARTICLE_GROUPSYMBOLMACRO`, EPLAN's "Schematic macro"). The graphical macro (`P_ARTICLE_MACRO`, a layout
   outline) is never read, and a part with templates never reads its macro. A function of the macro becomes a template
   as the part file's do (its definition, its points by name with their descriptions); from there the two are one:
   the same table, the same rules 4 to 10, the same code.
3. **The macro read.** The macro is the archive's member whose name ends in `/` and the path the part gives after
   `$(MD_MACROS)\` (`\` read as `/`, letter case ignored), read under the archive limits of §11 and the XML limits of
   the symbol import (no DTD; the depth, attribute and value bounds). Of it only this is read:
   1. the root `EplanPxfRoot`, with `PxfVersion="1.23"`;
   2. of its `MacroVariant` children one: the first whose `MacroFuncType` is 8 (EPLAN's fluid representation), else
      the first; the others repeat the same functions at another angle or in another representation;
   3. in it, every `O17` element that carries `A1381`, at any depth, in document order, as one function: its
      definition `A1381`.`A1382`.`A1383` (category, group, id; each trimmed, none empty, else the element is passed
      over), its points `A185` split at `;`, and their descriptions `A186` split the same way, by position.

   Nothing else is read: no graphic, position, text, other attribute or other variant. A part whose macro is not in
   the archive, or is above a limit, no XML, of another PXF version or without a function, comes in as before, without
   a piece, and EW-IMP-209 says which; the file is never refused for a macro.
4. **Pieces.** A function whose definition a row of the table maps is a piece of the part, as a template is (one per
   function definition, its pins together). The part's main piece is a valve part's valve, else the first piece with
   pins, as before.
5. **Points and the functions that are no piece.** A named point is a pin; a point without a name is passed over.
   1. A function no row maps that names no point makes nothing and is not reported: a frame (EPLAN's black boxes 1303
      and 6003), a graphic part of a function, a junction inside a valve's drawing (a distributor, 5900, with unnamed
      points), an operating element without a port. One that names a point makes a generic black box of those pins, as
      before (EW-IMP-202, said once per definition of a part).
   2. **A device connection is the main piece's.** A function on EPLAN's device connections, 6002 for fluid power and
      1302 for electrical engineering, is no piece: its named points are pins of the part's main piece, each with its
      description (a valve's ports 1 to 5, which a macro may name one connection at a time); where the main piece is a
      mark, which takes no pin, they are pins of the part that no piece takes (a sensor's wires BK, BN and BU, rule 8).
   3. **A pilot.** An operating element (5103) that names a point is the valve's pilot: the point (14) is a pin of the
      valve.
   4. **A coil.** In a part whose main piece is a directional valve, a function on EPLAN's coil definitions (200) or on
      its electrical valve definitions (1100, the solenoid's electrical side, as a maker's macro holds it) is a coil of
      the valve, `ew.fn.valve-coil`, a piece of its own, its named points its pins (x1, x2).
6. **One piece of two.** A row may name in `of` the definitions a maker draws its piece from, side by side: a part that
   has a function of each definition the row lists has the row's piece in their place, once, its pins the named points
   of those functions, each name once, in their order. The shipped table draws the one-way flow control (5101.1.6) of
   a throttle (5101.1.9) and a non-return valve (5101.1.10). A part with one of them alone keeps that one.
7. **A valve's actuation.** A valve has as many solenoids as coils (rule 5.4) and as many pilots as pilot points (rule
   5.3). The function its row names stays where it names as many of each; else the one function of the same way and
   positions that names as many takes its place (monostable or bistable by its coils, a pilot valve by its pilot);
   where none or several do (no number of a macro tells a lever from a push button), the row's function stays and
   EW-IMP-202 says what the file has. The pneumatic section holds the function's solenoids the coils reach, in order,
   as Parts draws them (doc 07 §5.14 rule 4), so a Save there rewrites nothing. A function definition is a directional
   valve's or a cylinder's by the card of What is it? its category is for (Valve, Cylinder).
8. **A sensor is its mark.** The shipped table maps a proximity switch (603.99) to the mark of a mountable sensor,
   `ew.fn.cylinder-sensor`, its main piece and its only one: the part is a Sensor, mounted on a cylinder by Add
   sensors… and plugged only ([11](11-actuators-sensors.md) §3.4 rule 2) until a person chooses its electrical piece.
   The import never chooses it: no number of EPLAN's tells PNP from NPN or a normally open output from a normally
   closed one. Its wires (its device connections, BK, BN and BU) are held as the pins of the part that no piece takes,
   in its pin list (`cp_pattern`), each with the description the file gives it, as every imported pin keeps one
   (`eplan.description`); the mark's entry names none of them, so none is drawn and none is wired. On the card the row
   Its electrical piece: choose… waits (doc 07 §5.14.5); the piece chosen there takes the file's wires by their names
   and their descriptions stay on them. EW-IMP-210 says what to do. Nothing of the file is lost; its descriptions show
   nowhere in the window, as no imported pin's does.
9. **Pins go to the points of their name.** Within a piece, where every pin's name is a point of its function
   definition, each pin is that point (a valve's 1 to 5 and 14, in whatever order the file gives them); else the pins
   are its points in natural order (a cylinder's 1 and 2 are A and B). The pins keep the file's names. A piece's entry
   binds its pins to the points in order, so a point the file leaves unnamed before a named one (a valve's 3 between
   its ports 1, 2 and 4) is a pin named as its function definition names it; rule 10's lines go to the ports the file
   names.
10. **Threads.** `P_ARTICLE_CONNECTIONDESIGNATION` of the part's first `<variant>`, one line per connection, gives the
    threads of a drawn fluid part's ports: the k-th line is the thread of the main piece's k-th port in the order of
    rule 9, written as `fluid.ports[] {designation: the pin's name, thread}`, where the lines are exactly as many as
    those ports; else no thread is read. A line is text, as Port thread is (doc 07 §5.14.1 rule 4), and says no side,
    so no `connection` is written ([11](11-port-ends.md) §2.8).
11. **Nothing from the note.** `P_ARTICLE_NOTE` is not read: its lines ("Piston diameter : 32 mm") are a maker's own
    words, in up to 25 languages, not a form of EPLAN's. A tube's diameters, a valve's flow, a coil's voltage, a
    fitting's thread and tube size stay empty, and the part's card asks for them.
12. **Read again.** A part read again lays what its file knows over the part held, as before; of the pneumatic section
    a port's thread where the held port has none, a tube's colour where the held tube has none, a cylinder's sizes
    where the held cylinder has none: what a person typed stays. **What a person chose the part to be is not undone:**
    no file knows a cushion, a magnetic piston, a PNP output or a coil the valve terminal drives. One rule holds for
    every kind of piece (`ew-api`, `part_merge.rs`): **a held piece goes only where a piece of the file takes its
    pins**, one that has a pin of it and others the held pieces have not. A piece whose pins are not named has its
    function's names.
    1. A piece of the file that is a held one brings nothing but its facts and threads: the ports of the held pieces
       are as many as the file's, each the port of its name where both name the same, else in order (A and B are the
       file's 1 and 2; a coil belongs to its valve); every pin of it is a held piece's, or held pieces of its function
       have as many; a mark is a mark. The held piece keeps its names, and the symbol a person chose or drew.
    2. Any other piece of the file comes in, its main piece first, beside the held ones or in the place of those whose
       pins it takes. One of the same function keeps the symbol. The pins and the ports of a piece that goes, go with
       it. In a project's copy one that something is attached to stays: the port that comes in its place has its name,
       another pin waits in the part, and the update is refused in words while no piece draws it.
    3. A wire no piece of the file takes (rule 8) is the held piece's of its name; where none has a name of the file's
       and they are as many (a plug's 1, 4 and 3 for BN, BK and BU) they are the same wires. Any other comes in and
       waits.
    4. A black box is the import's own fallback, never a person's choice to keep: a held one goes, with the pins the
       import alone made; the file's comes in for the pins a held one had and no piece takes, and takes no held
       piece's place.

    What changes, what `ew import edz` prints and the update of a project's copy name the pieces before and after
    ("What it is: … → …"). What a person typed on a pin (its clamp, its sizes) goes over to the file's pin of the same
    name; a pin that goes with it is named in a note (EW-IMP-211), so nothing typed is dropped without a word. A file
    that brings nothing leaves the part as it is, its sources too.

**The fluid rows** of `fndef-map.toml` map EPLAN's fluid function definitions, by the numbers of EPLAN's published
table of function definitions, to the starter set's where the two have the same connection points. A row may leave out
its `id`: it then maps every id of its category and group that no row with an id maps (EPLAN numbers a valve's flow
paths and its actuation in the id, which EW's function definition draws and rule 7 chooses). `of` lists definitions as
`"c.g.i"` (rule 6).

| EPLAN (category.group.id) | EW function definition |
|---|---|
| 5100.1 (2/2 directional control valve) | `ew.fn.valve-2-2-nc-sol-spring` |
| 5100.2 (3/2 directional control valve) | `ew.fn.valve-3-2-sol-spring` |
| 5100.7 (5/2 directional control valve) | `ew.fn.valve-5-2-sol-spring` |
| 5100.8 (5/3 directional control valve) | `ew.fn.valve-5-3-cc` |
| 5101.1.6 (one-way flow control valve), `of` 5101.1.9 and 5101.1.10 | `ew.fn.flow-control-one-way` |
| 5101.1.9 (throttle valve) | `ew.fn.throttle` |
| 5101.1.10 (non-return valve) | `ew.fn.check-valve` |
| 5401.2.1 (filter, 2 connection points) | `ew.fn.filter` |
| 5500.1.1 (cylinder, 1 connection point) | `ew.fn.cylinder-single-acting` |
| 5500.2.1 (cylinder, 2 connection points) | `ew.fn.cylinder-double-acting` |
| 5504.1.2 (suction cup) | `ew.fn.suction-cup` |
| 5901.1.2 (silencer) | `ew.fn.silencer` |
| 5901.1.3 (lock, plug) | `ew.fn.plug-fluid` |
| 6100.1.1 (pressure sensor, 1 fluid connection point) | `ew.fn.pressure-switch` |
| 603.99 (proximity switch) | `ew.fn.cylinder-sensor` (the mark alone, rule 8) |

A fluid function no row maps (a 4/2 or a 5/4 valve, a quick exhaust valve of two connection points where EW's has
three, a logic item that may be an OR or an AND) is a generic pin as any other (EW-IMP-202); in Parts the part is drawn
as its kind by choosing What it is ([07](07-pneumatic-parts.md) §5.14). The user's table wins over these rows as over
the others; his rows may use `of` as well.

**A cylinder's sizes.** For a part whose main piece maps to a cylinder (`CylinderFluid`), `P_ARTICLE_TYPENR`, else
(where the article has none) `P_ARTICLE_PARTNR`, is read by the one rule of [07](07-pneumatic-parts.md) §5.14.3 into
`fluid.cylinder {piston, stroke}`, as Parts reads its Type; a type that reads nothing writes nothing.

**What a person sees.** *The plan's case.* He downloads a maker's EDZ for a cylinder, a solenoid valve, a piloted
valve, a one-way flow control, a push-in fitting, a tube and a cylinder sensor, and imports them in Parts (Import…,
past the terms notice) or with `ew import edz`. In Parts, This import lists the seven as they will be; What was read
says, row by row, where the pieces came from and what each lacks: "Row 3, EXA.100200: the pieces and ports of part
“EXA.100200” are read from its schematic macro “CY-32.ems”: its part file holds no function template." and "Row 3,
EXA.100200, comes in without what a list or a check needs of it: Without a piston rod diameter, air consumption and
force pass this cylinder by. …". Save 7 to My parts writes them. Opened, the cylinder is a Cylinder drawn as
"Cylinder, double-acting" with ports 1 and 2, each with Port thread G1/8; Piston diameter 32 and Stroke 100 carry
"Read from its type CY-32-100-XA.";
Piston rod diameter is empty and Lacks something marks it. The solenoid valve is a Valve, "5/2 valve, solenoid and
spring", ports 1 to 5, its coil x1, x2, Solenoids 14, and Coil voltage asked. The piloted valve is "5/2 valve, pilot
and spring" with its pilot port 14 and no coil. The flow control is a Flow or check valve drawn as the one-way flow
control, ports 1 and 2, threads asked. The fitting is a Fitting and the tube a Tube (blue), each with no pin and their
sizes asked. The sensor is a Sensor, its mark alone and plugged only, its wires BK, BN and BU standing on their own
under Connection points; its card's row Its electrical piece: choose… waits, and What was read says why (EW-IMP-210).
He chooses the three-wire PNP sensor there; its pins take BN, BK and BU, Ready for's Schematic turns to filled in,
and a later import of the same file keeps his choice. On the command line the same notes
print with their codes: "EW-IMP-208 info: …: the pieces and ports of part “EXA.100200” are read from its schematic
macro “CY-32.ems”". *Parts of his own.* A maker that numbers a valve another way is mapped by a row of his own
`fndef-map.toml`, which may compose a piece with `of`; an imported part is his in Parts like
any; read again, the file fills what the part lacks and what he typed stays.

**Stored and derived.** Nothing new is stored and the project format does not change: an imported part holds the
members a part made in Parts holds (its kind, pins, function template, `fluid.solenoids`, `fluid.ports[].thread`,
`fluid.tube.colour`, `fluid.fitting`, `fluid.cylinder`); a sensor's wires are pins of its `cp_pattern` that no entry
of its function template names, as a part in Parts may hold. The macro itself is not kept. The table's rows gain the
optional member `of`; a user's table without it reads as before. `IMPORTER_VERSION` steps to 3.

**Checks and lists.** EW-IMP-208 (info): a part's pieces are read from its schematic macro. EW-IMP-209 (warning): a
part's schematic macro is not read, with why. EW-IMP-210 (info): a sensor comes in as its mark, plugged only, until a
person chooses its electrical piece. EW-IMP-211 (warning): a part read again loses pins a person typed on. EW-IMP-202 is said once per definition of a part, only where a named point
becomes a generic pin, and for a valve whose actuation no function names alone. Their words, en-GB and nl-NL:

| Note | en-GB | nl-NL |
|---|---|---|
| EW-IMP-208 | the pieces and ports of part “{part}” are read from its schematic macro “{macro}”: its part file holds no function template | de delen en poorten van artikel “{part}” zijn gelezen uit zijn schemamacro “{macro}”: het artikelbestand heeft geen functiesjabloon |
| EW-IMP-208, no fluid variant | the pieces and ports of part “{part}” are read from the first variant of its schematic macro “{macro}”, which has no fluid variant: its part file holds no function template; check them in Parts | de delen en poorten van artikel “{part}” zijn gelezen uit de eerste variant van zijn schemamacro “{macro}”, die geen fluïdumvariant heeft: het artikelbestand bevat geen functiesjabloon; controleer ze in Artikelen |
| EW-IMP-209, not in the file | part “{part}” names its schematic macro “{macro}”, which the file does not hold: it comes in without pieces; choose what it is in Parts | artikel “{part}” noemt zijn schemamacro “{macro}”, die het bestand niet bevat: het komt binnen zonder delen; kies in Artikelen wat het is |
| EW-IMP-209, not readable | the schematic macro “{macro}” of part “{part}” cannot be read: it comes in without pieces; choose what it is in Parts | de schemamacro “{macro}” van artikel “{part}” kan niet worden gelezen: het komt binnen zonder delen; kies in Artikelen wat het is |
| EW-IMP-210 | sensor part “{part}” comes in as its cylinder sensor mark, plugged only: its file does not say which electrical piece its wires {pins} are (PNP or NPN, normally open or closed); choose its electrical piece in Parts, and it takes those wires by their names | sensorartikel “{part}” komt binnen als zijn cilindersensormarkering, alleen ingestoken: het bestand zegt niet welk elektrisch deel zijn draden {pins} zijn (PNP of NPN, maakcontact of verbreekcontact); kies in Artikelen zijn elektrische deel, dan neemt het die draden op hun naam over |
| EW-IMP-211 | part “{part}” read again no longer has its pins {pins}, on which clamp data was typed: the file gives them no place; type it again on the pins that take its wires | artikel “{part}” opnieuw gelezen heeft zijn aansluitingen {pins} niet meer, waarop klemgegevens waren ingevuld: het bestand geeft ze geen plaats; vul ze opnieuw in bij de aansluitingen die zijn draden nemen |
| EW-IMP-202, a valve's actuation | valve part “{part}” has {coils} coils and {pilots} pilot ports, which no valve function of its way names alone: it keeps the function of its row, with its solenoids as far as the coils go; choose its valve function in Parts, or name it in a row of your own | ventielartikel “{part}” heeft {coils} spoelen en {pilots} stuurpoorten, die geen enkele ventielfunctie van zijn wegen alleen noemt: het houdt de functie van zijn regel, met zijn spoelnummers zover de spoelen reiken; kies in Artikelen zijn ventielfunctie, of noem die in een eigen regel |

`{macro}` is the macro's file name, without its folders. In the window, What was read says for each row of an EPLAN
file the import's notes on its part, after the row's status and before what it lacks, as one sentence: "Row {line},
{part}: {the notes, joined by "; "}." / "Rij {line}, {part}: {…}.". No list changes: the parts list prints an imported
part as any.

#### 5.2.2 One maker, one number

EPLAN names a part's maker by a short code and writes the code before the part number too (`ACM`, `ACM.1001`), so a
part taken as written stands beside the same part made by hand (Acme Fluid, 1001) and beside the parts list's own.

1. **The maker is stored by its name,** where the file has the record of its short code; the code is the maker only
   where no name is there. A record of the master that has the code as its key, name, alias or brand is that maker,
   and a maker the import creates has the code as an alias, but a record an earlier import made of the code alone
   gives no name and is passed by. A record that does not read costs the name, never the parts.
2. **The number is stored bare:** what follows the first `.`, where that is the order number or what stands before it
   is the maker's code. A number that is the order number whole keeps its first part.
3. **The same part** is maker and normalised number, as for every import ([07](07-symbols-parts-macros.md) §3.6), and
   a part made by hand is found as an imported one is (`by_maker_and_number`, the one index of My parts, a library
   and a project). What the file itself wrote goes along (`PartDraft.known_as`), and the placer looks for a held part
   under the name and under the code, by the bare number and by the written one, in that order. A part an earlier
   build imported as `ACM`, `ACM.1001` is so found and updated; it keeps the maker and the number it has, and no
   second maker is made for it. The update of a project's copies looks by the same list (`PartsImport.forms`).

A table's rows (CSV, XLSX) name the maker as the person wrote it, and a report's part column stays as written: neither
has a record of the code. The QElectroTech import makes no part.

### 5.3 Parts XML

`<partsmanagement>` (FR-IMP-028) is streamed with quick-xml: `length-unit` (default mm) scales every length to nm
(EW-IMP-205 when not mm); `<part>` with its `P_ARTICLE_*` attributes, `<variant>`s, function templates, free
properties and accessory lists map as in §5.2. Duplicates on `(manufacturer, pn_norm)` update in place under the
library's dedupe rule ([07](07-symbols-parts-macros.md) §3.6).

### 5.4 Report spreadsheets

EPLAN device, terminal-diagram and wire lists in XLSX or CSV (FR-IMP-029) are imported through the **column
mapper**:

```toml
# Illustrative only: real column names depend on the customer's EPLAN report scheme.
[mapping.eplan-terminal-diagram-de]
target = "terminals"              # devices | terminals | connections
sheet = "Klemmenplan"             # XLSX sheet; a CSV source sets delimiter and decimal instead
header_row = 3
row_key = ["strip", "designation", "level"]

[mapping.eplan-terminal-diagram-de.csv]
delimiter = ";"
decimal = ","
encoding = "windows-1252"

[mapping.eplan-terminal-diagram-de.columns]
strip = "Klemmleiste"
designation = "Klemme"
level = "Ebene"
part = "Artikelnummer"
target_a = "Ziel 1"
target_b = "Ziel 2"
```

- Header row and CSV dialect (delimiter, decimal mark, encoding) are auto-detected on the first 20 rows; the user
  confirms or edits the mapping, which is saved in the company basic project for the next file. Column names are
  localised in EPLAN, so presets per UI language ship as data.
- Full DTs (`=P01+J-E-2416-102F2:13`, `+J-E-2416-X1031:1`) are parsed by `ew-rds`; devices are created unplaced, with functions whose
  CPs are created on demand by designation; connections join CPs without graphics. Consecutive same-designation
  terminals with rising levels fold into one multi-level terminal (EW-IMP-207, [08](08-connections-terminals-cables.md)
  §6.3).
- The result is a project without drawings that the user places from the navigators; the import is a batch with
  row-key lineage, so a newer export of the same list updates in place.
- **Levels in a connection list.** A connection list names its ends `strip:designation`, which says
  no level. Its map has two optional members, `from_level` and `to_level`, the columns that hold each end's level (a
  number; mapped in the column mapper as From level and To level, no preset names them):
  - an end whose level column is absent or empty is level 1, as before: the terminal's own connection points;
  - an end at another level names that level of its terminal: the terminal lists every level its ends name, level 1
    included, in rising order (one multi-level terminal, EW-IMP-207, said once), and the end joins that level's
    connection point of its side, the copy `Terminal::level_copies` gives it ([08](08-connections-terminals-cables.md)
    §6.3); a level that is no number is taken as 1 and said, as in a terminal diagram;
  - a connection's lineage key names a level other than 1 (`-X1:2/2`), so the connections of level 1 keep their IDs;
    two ends of one terminal at two levels are a connection between its levels, not one to itself.
  - Not built: the levels of a device's connection points (a report gives no device connection points, below), and a
    level designation (`LevelSpec.designation`) from a report.

**Parts (§5.2, §5.3).** `ew_import_eplan::read_parts` reads an EDZ (the 7-Zip signature or `PK`;
only `*.part.xml` members are opened, and `*.manufacturer.xml` ones for the makers' names, a 3D model or picture
beyond the member limit that nobody reads does not refuse
the archive; the archive limits are the older reader's, 32 MiB packed, 4 MiB a part file, 64 MiB unpacked, 200 : 1), an
EPLAN parts XML or a bare part XML, streamed with quick-xml under `Limits` (a DOCTYPE refused), into `PartDraft`s of
`ew-interop-api`; the crate does not depend on `ew-import-catalog` (an importer depends on permissive crates only), so
the placing of a draft (manufacturer through the master list, `pn_norm` dedupe, item IDs, new / updated / unchanged /
duplicate / rejected, `--bump`) is `ew_import_catalog::Placer`, which `parse_parts` uses for its rows too. The shapes
the reader takes: a part's attributes `P_ARTICLE_PARTNR`, `_MANUFACTURER`, `_ORDERNR`, `_TYPENR`, `_DESCR1`, `_DESCR2`
(joined per language), `_WIDTH`, `_HEIGHT`, `_DEPTH` (in `length-unit`, to `mech`); `<variant P_ARTICLE_VARIANT>`;
`<functiontemplate connectionDesignation connectiondescription terminalNr>` (one pin per line break or `¶`), its
function definition `functiondefcategory`, `functiondefgroup` and `functiondefid`, or `functiondefinition="c.g.i"`;
`<freeproperty name value>`; `<accessorylist><accessory P_ARTICLE_PARTNR P_ARTICLE_MANUFACTURER quantity>`;
`<drillingPosition>`. Decisions: the pins of the first variant are the part's CPs, one template function per function
definition, natural order within a group whose designations are all numbered and the template's order for lettered
pins (L, N, PE, +, +, −, −); the further variants and the accessories stay in `extra` as `eplan.variants` and
`eplan.accessories` (the part model has no member for either, doc 03 §7); the picture (a part holds none; libraries
store no assets) and the drilling positions (there is no `FeaturePattern` record) are reported, not read;
at most 4,096 pins a part and 262,144 a file. A part carries its provenance (`eplan.edz:<file>` or `eplan.parts-xml:<file>`,
the file's SHA-256, the date), the licence `LicenseRef-vendor-terms` and `foreign_terms`. `fndef-map.toml`
(`data/fndef-map.toml`, rows of category, group, an optional id, `fndef` and an optional part `kind`) ships with a
handful of electrical rows whose EPLAN numbering is **not verified against a real export**, and the fluid rows of
§5.2; the user's
`<config dir>/imports/fndef-map.toml`, or `--fndef-map`, wins over it. The terms notice is `ew_api::eplan::TERMS_NOTICE`
on stderr for every file that is an EDZ (`ew_import_eplan::is_edz`: the 7-Zip signature or `PK`, whatever the
subcommand and the file's name), and a dialog once per session in the window that stands before any step of an EDZ
(`how` named or not); both log EW-IMP-201 in the report. A row of the user's `fndef-map.toml` must name a function
definition of the starter library, else the file is refused in words (a pin would name nothing). **Targets.**
`ew import edz|parts-xml <file> --library <key|id>` writes a user or company library (the one writer of
`catalog::import_parts_into_library`; a part the library holds takes what the file knows laid over it, as the
project's copy does, because the library keeps one version of an item and a replacement would drop the technical data
a user added); `--project <dir>` writes no library: it previews the update of the project's
part copies of the same manufacturer and normalised part number (§5.2.2 rule 3; `Session::update_parts_from_import`: the held copy with the file's
description, numbers, pins, template, free properties, size and provenance laid over it, as its next patch version, what
the file lacks kept; the plan is `library.update`'s, the card's field diff and devices) and `--apply` commits it
(AC-38). **Reports (§5.4).** `ew_import_eplan::read_report` takes the table (`ew-import-catalog`'s readers: CSV with
its delimiter found, an XLSX sheet; the header row detected in the first 20 or given) and a `ReportMap` (`target`,
`sheet`, `header_row`, `[columns]`; shipped German and English presets, a user's saved `eplan-report-<key>.toml`) and
emits a project without drawings: unplaced devices with a black-box function, strips and terminals (rising levels of one
designation folded, EW-IMP-207), connections between terminals only (at the levels the map's `from_level` and
`to_level` columns name, above), since a device's connection points need its part
(an end that no terminal answers is EW-IMP-003); an unmapped column is EW-IMP-206, and so is an optional mapped column
the table lacks (a required one refuses the file); a terminal listed twice in a diagram, and a level that is no number
(taken as 1), are said; the part column of a terminal diagram is read (`eplan.part`, as a device's); the lineage is `eplan` anchored on the
mapping's key, so a newer export keeps the IDs. EW-IMP-206 and -207 are rules of the EW-IMP pack. `ew import
eplan-report` writes the new project; the window's File ▸ Import… offers the mappings that fit the file's headers and
has the column mapper: the detected columns (the header row found below a title), a kind of report and a member per column, saved under the file's source key as `eplan-report-<key>.toml` in the configuration directory, which the next file of the scheme is offered first; `File ▸ Import…` is the one entry for every file: a csv or xlsx that no mapping fits and that reads as no parts table asks for the mapper or the parts import. **Not built:** the picture and the drilling positions
(above), device connection points from a report, a re-import of a report into an existing project, import as a copy
(FR-IMP-045, Could). The fuzz targets `edz_7z`, `edz_zip`, `parts_xml` and `eplan_table` are the hostile corpus's
`eplan/` class read by `eplan_part_inputs` (the repository has no fuzz crate).

### 5.5 Underlays

A PDF page or a DXF layout can be placed on a page as a locked underlay (FR-IMP-030) that no query of the
engineering model reads. It is excluded from checks, reports and exports unless the user enables "print underlay".
- **DXF:** the layout is imported once (§6) into graphic page items on a locked `underlay` layer.
- **PDF:** a page item `Underlay{asset sha256, page, transform, opacity}`; the page is rasterised with hayro at the
  view's resolution and cached by hash (Class III).

The source file is embedded as an asset only when the user ticks "embed"; the dialog warns that a customer drawing
may be confidential.

Both kinds are one typed page item, `underlay{asset, format pdf|dxf, name, page, layout, unit,
rect, opacity}` (an additive kind, ADR-0011 amendment 6); a DXF underlay is not imported into page items but
converted again when drawn, so the project holds one item per underlay. `rect` replaces the transform: a PDF page
covers the whole sheet, a DXF drawing is stretched uniformly over its rectangle, which is the drawing's extents in
sheet millimetres through the inverse of the page's page-to-sheet map, so it prints where it was drawn. Both draw grey at the opacity and carry no
entity; the commands neither move nor copy an underlay. A PDF page is rasterised at 150 dpi of its rectangle, each
side at most 4,096 px. A source not embedded is kept in the user's cache, `<OS cache directory>/underlays/<sha256>`;
a project opened elsewhere draws a dashed frame with the file's name inside its top-left corner (also for a source that
does not convert or render; such a failure is kept per source, so it is not tried again at every draw). The window's canvas always draws underlays; an
export draws them only with `--underlays` (`ew export pdf`, `svg`, `dxf`, `png`). Printing draws none. The window takes
a PDF through File ▸ Import… as an underlay of the open page; `ew import pdf` and `ew import dxf --as underlay` do
the same from the command line.

---

## 6. DXF and DWG

### 6.1 Reading

`ew-import-dxf` reads ASCII and binary DXF R12–2018 with the dxf crate (FR-IMP-032):

| Group | Coverage |
|---|---|
| Geometry | LINE; LWPOLYLINE and POLYLINE with bulges (arcs) and widths; ARC; CIRCLE; ELLIPSE; SPLINE flattened at 0.01 mm; SOLID; TRACE; POINT; HATCH solid fill with boundary, patterns as boundary only (EW-IMP-255) |
| Text | TEXT with alignment; MTEXT with `\P`, `\f`, `\H`, `\C`, `\S` stacks, `%%c`/`%%d`/`%%p`, `\U+XXXX`; `$DWGCODEPAGE` for pre-2007 files |
| Blocks | INSERT nested, scaled (also non-uniformly), mirrored (negative scale, `MIRRTEXT`), MINSERT arrays; ATTDEF and ATTRIB |
| Annotations | DIMENSION and LEADER/MLEADER through their anonymous `*D…` blocks |
| Raster | IMAGE: the referenced file is never opened (EW-IMP-254); a placeholder with its path text is drawn |
| Tables | LAYER (colour by ACI, on/off, linetype), LTYPE (dash patterns), STYLE (font → §6.3), BLOCK_RECORD |
| Header | `$INSUNITS`, `$MEASUREMENT`, `$EXTMIN`/`$EXTMAX`; without units the dialog asks with an extents preview (EW-IMP-251) |
| Spaces | model space and each paper-space layout; viewports clip model content |
| Not imported | 3DFACE, 3DSOLID, REGION, BODY (ACIS), proxy objects (EW-IMP-253) |

Coordinates are `f64` in the file. Conversion is `round_half_even(v × unit_nm)` after a finiteness and range check.
DXF y points up and sheet y down, so the importer flips y (`y_sheet = y_top − y`, with `y_top` the top of the
imported extents) and leaves x as it is.
INSERT rotations, bulge arcs and spline flattening use the deterministic helpers of `ew-dl`, its pure-Rust
`libm`-style trigonometry ([09](09-reports-forms-output.md) §4.3), never platform `sin`/`cos` or fused multiply-add, so the result is the same
on every platform. The rotation angles of `TEXT`, `MTEXT` and `INSERT` entities that become free texts and graphics
are stored as `Angle2` (10⁻³ degree, `round_half_even`, [03](03-domain-model.md) §3.1) with their DXF value
unchanged: DXF counts counter-clockwise with y up, and after the importer's y flip the same value is
counter-clockwise as seen on the sheet, which is `Angle2`'s sense (ADR-0005 amendment 2). Geometry inside a block
that becomes a symbol is transformed into the symbol frame, whose placements keep `Orient2`.

The reader is the crate's own, not the dxf crate, whose dependency graph brings uuid's random
v4 IDs and clock-stamped headers into the shipped graph (both refused by the dependency rules); `ew-import-dxf`
stays MIT OR Apache-2.0. It reads ASCII and binary files (strings Windows-1252 before AC1021 whatever `$DWGCODEPAGE` names, UTF-8 from
AC1021 on) and the coverage of the
table above, with these differences: MLEADER, 3D and proxy entities are EW-IMP-253; ACAD_TABLE is drawn through its
anonymous block like DIMENSION; an IMAGE draws a frame with the file's name, never its folders; each paper-space
viewport draws model space at its scale, clipped to its rectangle. `y_top` is the header's `$EXTMAX` (`$PEXTMAX` for
a layout) when the header's extents hold the converted geometry (its `$EXTMIN` below it, its `$EXTMAX` above it, within
0.01 mm), else the top of the converted geometry: extents that do not hold the drawing are stale and would put it off
the sheet. `\U+XXXX` escapes are resolved in every code page, a pair of surrogate units as the one character. A unitless drawing is refused with EW-IMP-251's words until the
caller names the unit (`--units`, or the dialog, which offers millimetres). Each import is a new graphic page; a
second import of the same file is a copy (§2.3).

### 6.2 Import targets

| Target | Result |
|---|---|
| Graphic page | a page of `PageItem`s grouped per block insert, layers mapped to page layers (FR-PAG-026) |
| Underlay | §5.5 |
| Symbol | the DXF→symbol wizard below |
| Part outline / drilling pattern | the front outline as part geometry; holes and cut-outs by layer preset into `FeaturePattern` (FR-IMP-035; the EPLAN 802–805 preset, layer meanings unverified, [12](12-panel-layout.md) §10) |

**DXF→symbol wizard** (FR-IMP-034):
1. Pick a block; its insertion base becomes the symbol origin; scale to nm by `$INSUNITS`.
2. ATTDEF tags matching `^(TAG|DT|BMK|LABEL)$` → tag slot; `^(DESC|FUNC)` → function-text slot.
3. ATTDEF tags matching `^(PIN|CONN|TERM|X)_?(\w+)$` → CPs at their insertion points, designation = suffix or
   default value.
4. Else entities on a layer named `CONN*`, `PIN*` or `EW-CP` → CPs at POINT or small CIRCLE centres.
5. Else an interactive pick of line ends touching the block's bounding box.
6. Snap CPs to the native connection grid (ADR-0027). If any CP moves by more than 0.1 mm, offer a uniform scale that
   puts the CP spacing on the grid, or "move CPs" (EW-IMP-256).
7. CP direction is the outward normal of the nearest bounding-box side; the FnDef is a black box with n CPs.
8. Save into a user library with provenance and licence "vendor terms, not redistributable" (EW-LIB-011 in
   [07](07-symbols-parts-macros.md) §5).

A vendor block with ATTDEFs PIN1–PIN4 yields a symbol with four CPs on the native grid.

Steps 1 to 4, 6 and 7 run in `ew-import-dxf` for every named block; each block opens as a
drawing in Parts (its Import… takes a `.dxf`; `ew import dxf --as symbol --library <dir>` saves the drafts),
whose connection-point tool is step 5 and whose save is step 8. A block that moves a CP more than 0.1 mm reports
EW-IMP-256 with the uniform scale that would put the CP spacing on the grid, in the draft's details only (no shipped
rule: a draft is no project). **Part
outline:** `ew import dxf --as outline --library <dir> --part <number>` writes the drawing's lines as the part's
`mech.front_2d`, as its next patch version. The drilling half needs the `FeaturePattern` record
([12](12-panel-layout.md) §10), which is not built.

### 6.3 SHX and font substitution

SHX fonts are proprietary and never shipped. A data table maps SHX names to bundled fonts with a width factor
(`romans.shx`, `simplex.shx`, `isocp.shx` → osifont; `txt.shx`, `arial.shx` → Noto Sans); unknown SHX names use
the default family. Each substitution is EW-IMP-252 (FR-IMP-033).

osifont is not bundled, so every SHX name maps to Noto Sans, the default family; the table
(`SHX_SUBSTITUTES` in `ew-import-dxf`) names the known ones, and EW-IMP-252 names each font substituted once per
import. No width factor is applied: the factors are unverified.

### 6.4 Writing

DXF page export is specified in [09](09-reports-forms-output.md) §4.4 and §4.9: AC1024, `$INSUNITS` = mm, layers per
export scheme (`EW-FRAME`, `EW-SYMBOLS`, `EW-WIRES`, `EW-TEXTS`, `EW-GRAPHICS`, `EW-TABLES`), symbols as BLOCK/INSERT
per symbol and variant, Béziers flattened at 0.01 mm. The interop requirement is the **round trip**: EW's own DXF of
folios 101–106 re-imports as graphic pages within 0.01 mm (AC-37). Drilling DXF per surface is FR-MFG-028.
`ew export dxf` is the writer as [09](09-reports-forms-output.md) §4.4 and §4.9 record
it. The file is AutoCAD 2010's, UTF-8: a character is written as itself, and the importer reads it back as written
(AC-37's test compares symbol inserts, turned and mirrored, and a text of `Ää°²` with its position). A device's texts
are the attributes of its symbol's insert, which the importer draws where they stand, and a block's attribute
definitions `TAG` and `FUNCTION_TEXT` are what the symbol wizard (§6.2) reads as the tag and function-text slots. The drawing is in sheet millimetres, so a page made of it takes its items through the inverse of the new
page's page-to-sheet map (a frame may fit its page to the sheet, as a QElectroTech import's does) and prints where it
was drawn; AC-37's test re-imports folios 101 to 106 and compares the printed drawn points and text
baselines, and those of folio 101 as an underlay of 102, within 0.01 mm. A text takes the nearest built-in style and
its own height as written (through the page-to-sheet map), so it prints at the size and on the baseline it was
written at. A layer name an export scheme gives is refused in words when it is empty, longer than 255 characters or holds
a control character or one of `< > / \ " : ; ? * | , = '`; two classes that share a name, or one named `0`, are one
LAYER record. The AC1024 file has been read back by this importer and by ezdxf 1.4.5 (its audit finds no error and
repairs nothing on the sample's pages); no CAD program has opened it.

### 6.5 DWG

- **1.0 (Should), FR-IMP-036.** The user configures the path of an installed ODA File Converter. EW runs it as an
  external process on a copy in a temporary directory (DWG → DXF 2018), with a timeout, and imports the DXF. The
  converter is never bundled or downloaded; without it, the dialog explains how to configure it (EW-IMP-257).
- **1.x, FR-IMP-037.** Native reading through acadrust (MPL-2.0) behind a cargo feature, enabled by default only
  once the DWG corpus imports with the same entity counts as its ODA-converted DXF. LibreDWG is not used (C-4).
  The 1.0 placement deviates from [vision](00-vision-and-scope.md) §9 and is raised in [02b](02b-requirements-extended.md)
  OQ 3.

`ew import dwg <file> --converter <program>` and the window's File ▸ Import… (which asks for
the converter's program once and keeps it in the settings) copy the DWG into a fresh temporary folder, run
`<converter> <in> <out> ACAD2018 DXF 0 1 *.DWG` for at most 120 s (stopped after that, with the processes it started: its own process group on Unix,
`taskkill /T` on Windows), read the DXF it writes under the DXF input limit, remove the folder and import the DXF as a
page, underlay or symbol drafts; EW-IMP-257 records the conversion. The folder has a random name and is readable by its
user only, and a guard removes it on every way out and stops a converter still running. Without a converter the words
of EW-IMP-257 say what it is and where to get it. The window runs this, the import's conversion and the dialog's probe
in the action itself, on the window's thread: a long conversion holds the window (it is no job).

---

## 7. STEP, PLC and catalogue exchange

### 7.1 STEP and 3D

STEP is not imported as model records. A vendor STEP file is attached to a part by hash, and `ew-step-worker`
produces Class III artefacts (meshes, edges, hulls, frames) in the cache ([12](12-panel-layout.md) §6.2; ADR-0016).
The worker isolation is the importer security model applied out of process: per-job timeout, memory cap, input size
limit, quarantine after two crashes, fuzzed IPC decoder (NFR-REL-12, NFR-SEC-03). Budgets: 20 MB in ≤ 30 s, cached
reopen ≤ 1 s (NFR-PERF-18).

Exports: glTF 2.0 `.glb` with node names = placement UUIDs and DT and part in the extras, and STL per layout space
(FR-EXP-007); STEP AP242 (AP214 optional) assembly named by DTs through the worker's `ExportStep` (FR-EXP-008,
Could).

### 7.2 PLC and bus

Specified in [10](10-plc-and-bus.md) §4 and summarised here for completeness:

| Format | Direction | Style | Release | Requirements |
|---|---|---|---|---|
| AML AR APC 1.4.0 (CAEX 2.15 write; 2.15 and 3.0 read) | export, import | exchange: matched three-way merge with ownership, parking list | 1.0 Must | FR-PLC-029, FR-PLC-031 … FR-PLC-033 |
| AML AR APC 1.2.0 (older TIA versions, EPLAN) | export | same writer, version table | 1.0 Should | FR-PLC-030 |
| TIA "PLC Tags" XLSX (10 fixed columns) | export, import | exchange | 1.0 Must | FR-PLC-036 |
| PLCopen XML TC6 v2.01 GVL (CODESYS) | export | — | 1.0 Must | FR-PLC-037 |
| Generic I/O list CSV/XLSX | round trip | exchange (§8 mechanism) | MVP Should | FR-PLC-038 |
| Instrument / I/O list | import | exchange | 1.0 Should | FR-PLC-050 |
| GSD, GSDML, IODD 1.1; ESI, EDS | import | device types into a library, never into a project | 1.0; ESI, EDS 1.x | FR-PLC-025 … FR-PLC-027, FR-BUS-013 |
| TIA Selection Tool AML; Rockwell L5X, Beckhoff TE1120 | import; export | — | 1.x | FR-PLC-034, FR-PLC-039 |
| TIA Openness bridge | — | separate Windows tool outside the Rust core | Later | FR-PLC-040 |

AML, GSD, GSDML and IODD parsers follow the importer rules of §2.1 and §11 (pure, limits, fuzz targets). They live
in the permissive `ew-caex` and `ew-devdesc` crates of ARCH §3 ([10](10-plc-and-bus.md) §4.9); `ew-plc` keeps the
exchange orchestration, merge and writers.

The rows of AML (both versions), the TIA tag table, PLCopen XML and the instrument list are
built ([10](10-plc-and-bus.md) §4). The AML reader of `ew-caex` is pure, reads under the
`Limits` of §2.1 and refuses a DOCTYPE; it returns the neutral exchange image, not an `ImportBatch`: an exchange is
no import of records with a lineage, it is applied by `plc.apply_exchange` after the three-way merge. The hosts
read exchange files through `Session::plc_import` and `Session::instrument_list`, inside `catch_unwind`, not
through the import front door. The TIA workbook and the instrument list are read by the table readers of the
parts import (§8), under the table limits.

### 7.3 Catalogues (1.x)

- **BMEcat 2005** (FR-PRT-020): streamed parse of `ARTICLE`/`PRODUCT`: supplier and manufacturer IDs, short and long
  descriptions per `lang` → `MlText`, GTIN, `ARTICLE_FEATURES` with `REFERENCE_FEATURE_SYSTEM_NAME` (ETIM-x.y or
  ECLASS-x.y), group ID and `FEATURE` name, value, unit → classification references plus features mapped to native
  keys through the ETIM mapping table ([07](07-symbols-parts-macros.md) §2.6); prices → library section L4 with source
  and `as_of`; `MIME_INFO` images are references and are not fetched. Element names are verified against the
  specification before implementation.
- **ETIM xChange** (JSON): products and trade items with ETIM classification, same target fields.
- **ECLASS Advanced XML** supplied by the user: IRDIs and values are kept; the dictionary is never shipped.
- Targets are user or company libraries; a 100,000-row catalogue streams under the limits of §11 with the index
  built off the UI thread.
- **VDMA 66413**, which EPLAN's parts management also imports ([eplan-features](../research/eplan-features.md)
  §6), has no import requirement and is not planned; BMEcat covers most of the same supplier data. The *export* of
  the functional-safety values of parts and safety functions as a SISTEMA / VDMA 66413 data file is FR-EXP-012
  (Could, Later); EW stores and exports these values and calculates nothing ([vision](00-vision-and-scope.md) §9.2).

