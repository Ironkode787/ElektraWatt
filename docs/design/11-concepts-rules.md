# Fluid power: concepts, fluid and electrical devices, rules

A chapter of [Fluid power](11-fluid-power.md), whose table says where each section lives.

---

## 1. Scope and position

**In scope:** fluid ports, lines and tubes; valve models; media and their propagation; manifold galleries; the fluid
side of solenoid valves and valve terminals; field actuators and process tags; the fluid row sources; the EW-FL rules;
the fluid part of the QET importer.

**Out of scope here, with owners:**

| Topic | Owner |
|---|---|
| Channel model, address maps, the solenoid-position map semantics, EW-PLC-012 (D-26), AML export of the valve terminal | [10-plc-and-bus](10-plc-and-bus.md) |
| Symbol, FnDef and part record formats, the starter library, the valve-module and valve-manifold macros | [07-symbols-parts-macros](07-symbols-parts-macros.md) §2, §9 |
| Connection invariants CI-01 … CI-07, physical-wire rules, colour codes | [08-connections-terminals-cables](08-connections-terminals-cables.md) |
| Forms, pagination, the shared row source for PDF/XLSX/CSV | [09-reports-forms-output](09-reports-forms-output.md) |
| 3D tube routing (1.x), carriers | [12-panel-layout](12-panel-layout.md) |
| Label engine, production package | [13-manufacturing-outputs](13-manufacturing-outputs.md) |
| QET parser and the general symbol map | [14-interop](14-interop.md) |
| Final rule IDs and severities | [15-checks-revisions-collaboration](15-checks-revisions-collaboration.md) |

**Design rules.**
1. **One graph engine.** A fluid port is a connection point (CP) with a fluid discipline. A tube is a `Connection`
   of kind `Fluid` (ARCH §4.2). Fluid nets are computed with the same union-find machinery as electrical nets, but in a
   separate partition. A fluid line never joins an electrical net (FR-FLU-002).
2. **Media behave like potentials.** A `MediumDef` names the medium at a source CP, as a `PotentialDef` does. The
   medium propagates along tubes, galleries and valve flow paths. Tube defaults are resolved from the medium with
   provenance, the fluid analogue of D-08 (FR-FLU-009, FR-FLU-010).
3. **The valve terminal is one device tree.** -201U1 carries `PlcStation`, `BusNode`, `Assembly` and
   `ValveTerminal` (FR-DEV-024). Its sub-bases are `PlcModule` children, and each valve is a child of its sub-base
   with one fluid function and one coil function per solenoid (ARCH §4.3, ADR-0006, FR-FLU-004). One device thus owns
   electrical, bus and fluid CPs (FR-DEV-025).
4. **Everything printed is derived.** Port designations, PLC addresses at valves, process tags, overview pages,
   tube specifications and every fluid report are query results (ADR-0001). The only free texts are those the user
   types on purpose.
5. **Manifold internals are derived, not drawn.** The supply, exhaust and pilot galleries of a valve terminal follow
   from manifold order and part data, in the same way rail bonding follows from carriers ([03](03-domain-model.md) §9.3,
   §16).
6. **Symbols are own drawings.** Every shipped ISO 1219-1 symbol is drawn by the project, carries an SPDX licence
   (CC-BY-SA-4.0 with the design exception) and a source field, and cites the standard only through
   `SymbolDef.iso1219_ref` metadata ([07](07-symbols-parts-macros.md) §2.3; NFR-LIC-06, NFR-LIC-07, NFR-COMP-05).
   QET pneumatic elements are never bundled; imported ones stay in the project's "QET import" library.

   The shipped set is drawn on one module, so that a fluid page and an electrical page read as one
   drawing set: a valve position is a square of 12 mm, its ports on the 4 mm grid 4 mm apart with 2 mm leads (the
   square's edge 2 mm off the grid), the paths drawn from the definition's switching model (a flow arrow, a closed
   port's T), the actuators 6 mm (solenoid, spring, pilot), the manual override 3 mm. Every other component is a body
   of 12 mm or less centred between its ports, which stand 8 mm from its centre with 2 mm leads; a port's designation
   stands beside its tube just beyond the port. Line widths and text sizes are the electrical symbols'. The script
   `tools/iso1219/symbols.py` draws them (then `cargo xtask symbols-qet10` seals them). A library update that draws a CP elsewhere takes the routes at it along
   (the end segments stretch, a hand-drawn route keeps its other bends).

---

## 2. Concepts and data

### 2.1 Records used

These records come from [03](03-domain-model.md) §7 and §15. Storage follows
[05](05-project-format-and-persistence.md) §2. Derived concepts (fluid net, medium zone, gallery, physical tube) are
defined in §5.

| Record or field | Kind | Stored in | Notes |
|---|---|---|---|
| `CpDef{discipline, port_role, designation, physical}` | L | `lib/fndefs/` | The port role is data (§2.2). A VMPA coil CP has `physical = false` |
| `FnDef.valve_model` | L | `lib/fndefs/` | §2.3. It ships with the starter FnDefs from MVP and is first used for propagation at 1.0 |
| `Connection{kind: Fluid(FluidLine{line_kind, tube, length}), number}` | A | page file | §2.4. The line tag is the common `Connection.number: NumberSpec` |
| `Medium` | A | `project.jsonl` | §2.5 |
| `MediumDef{at: Endpoint, medium}` | A | device shard of the owner of `at` | Delete policy *unlink*: when the CP disappears the definition is dropped and listed in the preview ([03](03-domain-model.md) §4.2) |
| `Device{parent, position, state, process_tag}` | A | device shard | Valve children and field devices. `state`: used, spare, reserved, not fitted (FR-DEV-026) |
| `DeviceAspects.valve_terminal: ValveTerminal{positions?, pilot_supply}` | A | device shard | Sits on -201U1 next to `Assembly`, `PlcStation` and `BusNode`; `positions` is the count of a terminal whose part is made in a range (§3.2) |
| `Assembly{configs: [AssemblyConfig{label, order_code, part?, covers}], bom_basis}` | A | device shard | The order codes printed in the PART DATA boxes (D-36; FR-DEV-020, FR-PRT-006) |
| `DeviceLink{from, to, kind: Drives \| Linkage}` | A | device shard of `from` | Valve → field device |
| `DeviceLink{kind: Senses, at}` | A | device shard of `from` | Cylinder sensor → actuator at a position (§3.4) |
| `Channel.target: Function` | A | module device shard | A plugged sensor's input ([10](10-plc-behaviour.md) §3.3) |
| `Channel.binding: Endpoint` | A | module device shard | The channel–coil link. There is no `Connection` row and it never appears in a wire list (FR-PLC-006) |
| `Representation{rep_type: Fluid \| Overview}` | A | page file | Fluid symbols on 203–206 and the generated overview on 201/202 |
| `PartCopy.sections.fluid` | L | `lib/parts/` | §2.6 |

The fluid MVP uses these records with the members of §2.7; the closure's part is optional (a plug's part enters the BOM at 1.0).

### 2.2 Fluid ports

The port designation is a string and the role is an enum, which checks and propagation read (FR-FLU-001). Physical
port data (thread, push-in size, nominal flow) come from the part (§2.6).

| Designation | `FluidPortRole` | Meaning (ISO 5599-3 numbering, withdrawn; successor ISO 11727, edition unverified) | Read by |
|---|---|---|---|
| 1 | `Supply1` | Supply (pressure inlet) | EW-FL-010; gallery 1; consumer count |
| 2, 4 | `Working2`, `Working4` | Working (outlet) ports | EW-FL-001; tube list "from"; target tracking |
| 3, 5 | `Exhaust3`, `Exhaust5` | Exhausts | Exhaust pseudo-medium; galleries 3 and 5; EW-FL-008 |
| 12, 14 | `Pilot12`, `Pilot14` | Pilot or control. A "14" signal connects 1→4, a "12" signal connects 1→2 | Valve model actuation. These are real CPs only on pneumatically piloted valves. On a solenoid valve, 12 and 14 name the solenoids (coil functions, §3.1) |
| 10 | `Pilot10` (added, §2.7) | Pilot signal that blocks the supply (3/2 normally open) | Valve model actuation |
| 82, 84 | `PilotExhaust82`, `PilotExhaust84` | Pilot exhausts | Gallery 82/84 |
| X | `ExternalPilot` | External pilot supply | `ValveTerminal.pilot_supply = External` |
| A, B, vendor names | `Consumer` (added, §2.7) | Actuator and cylinder ports | Tube list "to"; target tracking |
| 1 in, 2 out, 3 exhaust on air preparation | `Supply1`, `Working2`, `Exhaust3` | Filter, regulator, lubricator (FRL), relieving regulators and on/off valves follow the same numbering (PBF §9.2) | Propagation, transforms (§5.3) |

The order in which designations are printed ("3 1 5" above the valve, 2 and 4 below; reference correction C3) is
symbol graphics. Only the designation and role are data.

### 2.3 Valve model

A valve FnDef carries a switching model (FR-FLU-007). Media propagation (§5.3) and the valve rules read it. A valve
body with independently switched halves (2×3/2) is **one** valve function with two sections, so FR-FLU-004's "one
fluid function per valve device" and FI-03 hold for every valve type.

The model is the struct `ValveModel` of `crates/ew-schema/src/library.rs` with its sections (`ValveSection`),
positions (`SwitchPos`), paths (`ValvePath`, between CP indexes of the FnDef) and actuations (`Actuation`,
`Actuator`), each member with what it holds: one section, or two for a 2×3/2 body; the positions in drawn order with
the ISO 1219 labels a, b and 0 for a centre position; the rest position held without a signal, absent for a bistable
valve (the last command holds); a solenoid matched to the part's solenoids and the coil function by its designation
("14", "12").

| Valve (example part) | Positions and paths | Rest | Actuation |
|---|---|---|---|
| 5/2 monostable, solenoid/spring (571334) | a: 1→4, 2→3, 5 closed. b: 1→2, 4→5, 3 closed | b | Solenoid 14 → a; manual override (detent type ▲) → a; spring → b |
| 5/2 bistable | as above | none | Solenoid 14 → a; solenoid 12 → b |
| 5/3 closed centre, spring-centred | a: 1→4, 2→3. 0: 1, 2, 3, 4, 5 closed. b: 1→2, 4→5 | 0 | 14 → a; 12 → b; springs → 0 |
| 3/2 normally closed, solenoid/spring | a: 1→2, 3 closed. b: 2→3, 1 closed | b | Solenoid 12 → a; spring → b |
| 2×3/2 normally closed (one body, two solenoids) | Section 14: a: 1→4, 5 closed; b: 4→5, 1 closed. Section 12: a: 1→2, 3 closed; b: 2→3, 1 closed | b per section | Solenoid 14 → section 14 a; solenoid 12 → section 12 a; springs → b |

A `Flow` path is directional: propagation follows it from `from` to `to` only. An `Open` path conducts both ways.
The FR-FLU-007 acceptance is the first row: 1→2 and 4→5 at rest, 1→4 and 2→3 with coil 14 energised. Which side
of the symbol carries the solenoid is graphics only: the reference draws the spring on the left and the solenoid
with manual override on the right.

`FnDef.valve_model` holds the model, written `{"sections": [{"positions": [{"label",
"paths": [{"flow": {"from", "to"}} | {"open": {"a", "b"}} | {"closed": idx}]}], "rest", "actuation": [{"actuator",
"selects"}]}]}`; `ValvePath` and `Actuator` keep a value of a newer format as `Unknown`. Every shipped valve FnDef
carries its model, and a passive component with flow paths (a
filter, a check valve, a throttle, the ejector: 1→2, 1→3 and 2→3) carries a one-position model, which is how
propagation crosses it. The library's fluid symbol lint asks a model of every definition that needs one: a valve, or
a component with an inlet (port 1 or a generic port) and another port the medium leaves by that no `short` link
joins. The process
valve of a field device (`ew.fn.process-valve-2way`) has none: its ports are process ports.

### 2.4 Fluid lines and tube specification

`FluidLine{line_kind, tube: TubeOverrides?, length: LengthSource}`. The line kind sets the ISO 1219-1 line style
(FR-FLU-002). The dash patterns are form data with `verified = false` until checked against a licensed copy of
ISO 1219-1:2012 + Amd 1:2016 (NFR-COMP-05; [standards](../research/standards.md) §5 flags the line-type assignments
as unverified):

| `line_kind` | Default style (unverified) | Typical use |
|---|---|---|
| Working | solid | Supply and working lines; tubes F1–F16 of the reference project |
| Pilot | dashed | Pilot and control lines to ports 12/14 |
| Exhaust | solid (a working line); the exhaust port symbol or silencer is a separate symbol at the end | Collected exhaust lines |
| Drain | dashed, same pattern as Pilot | Leakage and drain (mainly hydraulics) |
| Flexible | solid arc | Hoses between moving parts |

A tube specification holds `od` and `id` (`Nm`), `material` (PU, PA, PE, PTFE, PVC, Cu, steel), `colour:
ColourSpec` (an IEC 60757 code or a profile company code such as NT for natural), `part: PartRef?`, `p_rating`
(`Dec3`, bar), `t_range` (°C) and `fittings: [PartRef?; 2]`. The line stores only overrides; the effective
specification is resolved per field (§5.4). Lengths reuse `LengthSource` of [08](08-connections-terminals-cables.md)
§7.6: a line stores a typed length or none, and the estimate is derived (rule 5 below); `Routed` is 1.x (FR-FLU-024),
a committed `RouteTubes` computation (ADR-0003).

`FluidLine {line_kind, tube: TubeSpec, length: LengthSource, fitting_a, fitting_b}`. The
fittings sit on the line, one per end, not in the tube specification: a medium's or the project's default names no
fittings. `TubeSpec {od, id, material, colour, part, p_rating, t_range}`, every value optional, is the one shape of
a line's overrides, a medium's defaults and `ProjectSettings.fluid.default_tube`; a tube part's data is the part's
`fluid.tube` (§2.6). `fluid.tube.set` and `fluid.length.set` write them (§4.3). The line-tag scheme is
`ProjectSettings.fluid.line_tags`: `page_counter`, printed `{page}.{counter}` (N-FL-5, §4.2), or `none`; absent reads
as no tags (rule 4 below); a frozen number prints as written; the ISO 1219-2 line number (FR-FLU-023) is Later. A tube with a
tag prints it beside each of its lines, as a wire prints its number (`ew_derive::connection_number`), and in the
tube list; its size, its tube part and a length from the drawing are not printed or derived at the tube (a length is
typed in the tube table; routed lengths are 1.x).

The line tag is `Connection.number: NumberSpec = Unassigned | Assigned{counter} | Frozen(Ident)`, the field every
connection already has ([03](03-domain-model.md) §8.7, [08](08-connections-terminals-cables.md) §5.1). The numbering
engine runs a separate scheme for `Fluid` connections (FR-FLU-011): `{page}.{counter}` ("203.1" … "203.16"), the
default of a new project, none (an imported project, or a person's choice), or an ISO 1219-2 line number (FR-FLU-023,
Later). `NumberSpec::Frozen` freezes tags at release.

**Tubes for the workshop.** A fitter cuts and marks every tube before he fits it: he finds its number at both ends,
its size, its length, its fittings and its label. The tube carries what the drawing knows, and what the drawing does
not know yet is estimated and printed as an estimate, as a wire's length along a way that no longer holds is printed
after "≈". Each part is like something the program has for wires and cables: the size is picked where the tube is
drawn, as Draw rail picks its rail part; the number is per page, as a wire's; the length is typed or estimated from
its ends' locations; a cut allowance per end and an order increment per tube part shape the cut list; a marker part
made for tubes marks it; and fittings are proposed from the ports' threads, as a ferrule from a wire's size.

1. **The tube a new tube takes.** The Tube tool draws each tube with the tube its tool options card shows (§7): a tube
   part, which the new line carries as its override part (`tube.part`, level 4 of §5.4), or **Default**, which sets
   nothing on the line, so that the line takes its medium's or the project's default (§5.4). The tool starts with the
   choice made last in this window, else Default where the project's or a medium's default tube names a size or a
   part, else with none. A choice made while a tube is being drawn holds from the next tube on.
2. **The list of tubes** offers, in this order: **Default**, with the size it gives ("Default · 6/4 mm PU"), where
   the project's or a medium's default tube names one (a medium's alone: "Default · from the medium"); **In this
   project**, the tube parts the project holds, used or not; **Libraries**, the tube parts of My parts and of the
   installed libraries that the project does not hold; each group by outer diameter, then inner diameter, then part
   number, each entry its size, material and number ("4/2.5 mm PU · EW-GEN-TUB-4"); and last **New tube part…**,
   which opens Parts on New part, on its tube card where "What is it?" has one (`parts.new {start: "tube"}`), else at
   "What is it?"; the part made there stands in the list when Parts closes. A library part is embedded with
   the first tube that takes it, as the Tube part row embeds it. The project's tube parts stand first because they
   are the sizes the job uses: the gripper's 4 mm and the clamps' 6 mm are both there after the first tube of each.
3. **The first tube of a project without a size.** When the tool starts in a project whose default tube and every
   medium's name no size and no part, and no choice was made in this window, the card's list opens by itself under
   the line "This project has no default tube: choose the size its tubes take." ("Dit project heeft geen
   standaardslang: kies de maat van zijn slangen."), with **Make this the project's default** ("Als standaard van het
   project gebruiken") ticked at its foot. A pick with the tick also sets the project's default tube to that part
   (`project.settings.set` of the member `fluid` with `default_tube: {part}`, its other values kept, one undo step),
   with the toast "The project's default tube is EW-GEN-TUB-6 now, 6/4 mm PU: every tube without one of its own takes
   it." ("De standaardslang van het project is nu EW-GEN-TUB-6, 6/4 mm PU: elke slang zonder eigen slangartikel
   neemt die."); a pick without the tick is the tool's alone. Closed without a pick, the card's field reads "No size"
   ("Geen maat") and the tubes are drawn without one, which EW-FL-007 reports.
4. **Numbering.** A new project (`file.new`, from the starter or from a template or company standard) whose fluid
   settings name no scheme is given `page_counter`; one that names a scheme keeps it, `none` included. Absent reads
   as no tags, so a project made before opens with its tubes as they were. Choosing Per page in Fluid settings… gives
   every fluid line of the project that holds no counter the lowest counter free on its page, in ID order, in the
   same undo step (N-FL-5 counts every fluid line as one of the transaction, §4.2); choosing None writes `none` and
   keeps the counters, which then print nothing, so that Per page again gives the same tags. A counter per project
   is not built: it is a scheme of its own with its own counting rule. A counter is free on a page where no line of the
   page holds it and no tube of the project shows what it would print as a number of its own (`Frozen`: 201.5 typed, or
   kept from an import), and EW-FL-022 (§6) names two tubes that show one number all the same. A tube through a pair of
   interruption points has one number (`ew_derive::tube_tag`): the one of the line the lists name it by, on every page
   it runs over, in Properties and in the lists. Its other lines keep the counters N-FL-5 gave them, which nothing shows
   while the pair stands and no other tube takes: the pair gone, the line on 201 is 201.5 again.
   **After a release** the released revision remembers its tube numbers (`ReleaseRecord.tubes`: the number, its page
   and the connection points the tube ends at). A tube drawn between the connection points of a released one, where no
   tube was between them on that page before, gets that number back, a typed one included, unless another line holds
   it, and no other new tube takes it. A tube from a tee to a port is known by the port. A tube between two tees has
   no connection point to be known by and is not remembered, and a release made before remembers none.
5. **Lengths.** A tube's length is, in this order: **typed**, the sum of its lines' typed lengths when each of its
   lines has one; **estimate**, the length of the project's estimate that matches the locations of its two ends
   (`fluid.estimates`, §5.4); else **missing**. An end's location is its device's location, the one the tube list
   prints (a device's own, else its page's); a tee's is its page's. The estimate is derived and never stored on the
   line: a changed estimate, or a device moved to another location, changes it at once, a length typed wins wherever
   one is typed (on any of its lines: rule 9), and clearing a typed length brings the estimate back. An estimate serves the tube lengths only: a
   cable's length is not estimated ([08](08-connections-terminals-cables.md) §7.6).
6. **Cut allowance and order increment.** `fluid.cut_allowance` is what the fitter cuts more at each end of a tube,
   the depth a push-in fitting takes the tube in: a tube's **cut length** is its length (typed or estimate) and twice
   the allowance, and the cut list rounds it up once to the cut increment (`workshop.cut_increment`). A tube part's
   `order_increment` (§2.6) is the step its tube is taken from stock in: 1 m for tube sold by the metre, 50 m for a
   coil of 50 m; the cut list's **order length** of the part is its pieces' total rounded up to that step, the total
   itself where the part names none.
7. **Tube markers** take the first marker of the workshop stock that marks tubes (`marks: tube`,
   [13](13-markers-labels.md) §5.3), never a wire marker; without one they have no marker part. The starter marker
   EW-GEN-MRK-5 (tube marker, 1 line of 12 characters) is in a new project's stock, after the other markers;
   Project ▸ Add the generic stock adds it to a project made before.
8. **Fittings proposed.** **Propose fittings…** (§7) puts a fitting on each **open end** of the tubes chosen (the
   tubes selected in the Tube table, else every tube of the project): an end at a device's port, not a tee and not
   an interruption point, whose line has no fitting at that end, and whose port's data (§2.6: on a valve, its module's
   entry for the valve's position, else the device's part) names a thread and no push-in size. A port whose data
   names a push-in size takes the tube itself and is no open end: a valve terminal's push-in port, a bulkhead
   fitting's ports; its Fitting cell in the tube table, the tube list and its exports reads "push-in port"
   ("insteek voor een slang") where no fitting is set, so that an end that needs none is never read as one forgotten (an
   open end's cell stays empty); typed or read back from a file, the words in either language are an empty cell. A
   port whose data names neither, a device without a part, an end whose tube has no outer diameter, and an end that
   goes into a port itself with a stem or with no size given are **listed, not guessed**. An end that screws into a
   port itself and is drawn on a tube (a silencer away from its port, a gauge) is an open end that takes a fitting with
   an internal thread; a **tee** without a part takes the one for its tubes ([11](11-port-ends.md) §2.8 rule 21). A
   fitting part **fits** an open end when its `port_thread` is the port's thread (compared without case), its side the
   counterpart of the port's, and its `tube_od` the tube's outer diameter (§5.4), and it is for no further tube. Of the parts that fit, a
   straight one (`form` absent or `straight`) wins over an elbow (`form: elbow`), then a part the project holds over
   one of My parts over one of an installed library, then the lower part number in natural order. The preview groups
   the open ends by thread and outer diameter, smaller tubes first, each group with the fitting that wins, which the
   person changes there (an elbow for that group); a group no part fits is listed with its thread and size and "no
   fitting part fits: make one in Parts". **Apply** sets every fitting of the preview in one undo step, each on its
   line's end (`fitting_a` or `fitting_b`); a fitting already on an end stays. The preview also holds the closed ports
   without a part, each group with the plug that fits ([11](11-printed.md) §8.4 rule 9).

The preview reads "22 tube ends get a fitting: 4 × M5 for 4 mm, 18 × G1/8 for 6 mm." ("22 slanguiteinden krijgen
een koppeling: 4 × M5 voor 4 mm, 18 × G1/8 voor 6 mm."). Under its rows a **Not proposed** part gives a line per
reason: the ports in tag order (the first five and how many more), why and where it is mended, "-201M4:A, -201M4:B:
their parts name no thread for these ports; give them one in Parts." ("-201M4:A, -201M4:B: hun artikelen noemen geen
schroefdraad voor deze poorten; geef ze er een in Artikelen."). With no open end it says why and has no Apply: "Every
tube end has its fitting, or its port takes the tube itself." ("Elk slanguiteinde heeft zijn koppeling, of zijn poort
neemt de slang zelf."), or, with ends not proposed, "No tube end gets a fitting." ("Geen slanguiteinde krijgt een
koppeling."). On a read-only project the action is greyed with the window's read-only reason.

9. **What is set on a tube is the tube's**, not the line's it was typed on: its length, its tube part and sizes, its
   line kind, a number of one's own, and the fitting at each end. A tube through a pair of interruption points has two
   lines or more and is one row in every list; a value typed on either line, in the Tube table or in Properties, is the
   whole tube's and replaces what the tube had, and Properties shows it on both. Whatever a command does to the lines,
   the values stay with the tube (N-FL-7, §4.2):
   - a line that goes leaves them to the lines that stay. The typed length stays where the tube still runs between its
     two ends (the tube drawn whole again). Where a line is deleted with its end, whichever half it is, the length is
     taken off: a shorter tube is not the length that was typed. A
     copy of a part of a tube carries the length typed for the whole;
   - tubes that become one (two points that become a pair, a line drawn on from an interruption point, a tee whose
     branch goes) have the sum of the typed lengths where each part had one. Where a part had none (a half that was
     left has none) the tube has no typed length: a tube cut to a part of its way is too short. Of two tube parts the
     one of the line the lists name it by stays, and so of two line kinds, where a working line, which a tube is when
     nobody chose a kind, gives way to any other;
   - a number of one's own stands on every line of its tube, so that a line that goes leaves it;
   - a tube made into several keeps its tube on every part and its fittings each at its own end. A number of one's own
     stays on one part, that of the line the lists named the tube by, and no part has a typed length: nobody measured the
     parts. A tee or a device in it does so; so does a second target of its source, which
     makes a tube at each point (§5.1), and the line in the middle of a tube over three pages deleted, by itself or with
     its page. The pair back, the tube is one again and its length is the sum of what was typed on its parts since;
   - a copy of a part of a tube that stands beside the original (pasted, or made with its page) is a second target, and
     has no typed length either.

   What a tube before held and no tube holds after is said, whatever the command did: "the typed length of tube 201.5, 4 m, holds no longer and is taken
   off: type its length again" ("de getypte lengte van slang 201.5, 4 m, klopt niet meer en vervalt: typ de lengte
   opnieuw"), and likewise the tube part, the line kind and the number of one's own that another takes the place of.

**What is refused**, each in words under its field, with the typed text kept:

| Where | Refused | en-GB | nl-NL |
|---|---|---|---|
| Fluid settings, Cut allowance per end | a length below 0, or no length | "The cut allowance is a length of 0 mm or more, such as 15." | "De kniptoeslag is een lengte van 0 mm of meer, zoals 15." |
| Fluid settings, an estimate's Length | a length of 0 or less, or no length | "An estimate is a length larger than 0 mm, such as 500." | "Een schatting is een lengte groter dan 0 mm, zoals 500." |
| Fluid settings, an estimate's two locations | a pair another row holds (in either order) | "+CAB and +FLD have an estimate already, in row 2: change that one." | "+CAB en +FLD hebben al een schatting, in rij 2: wijzig die." |
| Parts, a tube part's Order increment | a length of 0 or less, or no length | "An order increment is a length larger than 0 m, such as 1 for tube sold by the metre or 50 for a coil." | "Een bestelstap is een lengte groter dan 0 m, zoals 1 voor slang per meter of 50 voor een rol." |

**What a person sees and does.** *The sample's machine.* He opens Fluid settings… (Fluid ▸ Media) and sets the
Cut allowance per end to 15 mm and three estimates: +CAB and +CAB 500 mm, +CAB and +FLD 3000 mm, +FLD and +FLD
1000 mm. He chooses Tube on page 201; the card at the page view's top left reads Line kind Working, Tube 6/4 mm PU ·
EW-GEN-TUB-6; he draws the clamps' tubes, picks 4/2.5 mm PU · EW-GEN-TUB-4 for the gripper's and draws them. Each
tube is numbered 201.12, 201.13 … as it is drawn. The Tube table shows each with its size, "≈ 3 m" and "estimate"
for the tubes to the cylinders, "0.5 m" typed where he knows it. Propose fittings… in the table's tool line shows
"8 tube ends get a fitting: 2 × M5 for 4 mm, 6 × G1/8 for 6 mm"; Apply. Report… gives the tube list, the cut list
with each piece 30 mm longer and an order row per tube part, and the tube labels on EW-GEN-MRK-5. *His own parts.*
His shop runs a 6 mm blue PA tube sold in 50 m coils, and elbows for the cylinders' G1/8 ports. In Parts he makes
the tube (outer and inner diameter, material PA, colour blue, Order increment 50 m, "Bestelstap") and the elbow, a
part with Fitting thread G1/8, Fitting for a tube of 6 mm and Form Elbow. On the page the card's Tube list offers his
tube under Libraries, from My parts, and under In this project once he has used it; Propose fittings… proposes the
starter straight fitting for the G1/8 ends, and he changes that group's fitting to his elbow; the cut list's order
row of his tube reads 50 m, the total of its pieces rounded up to the coil.

**What is stored**, each optional, so that a project made before opens unchanged and reads the value shown:

| Member | Default | A project made before reads |
|---|---|---|
| `ProjectSettings.fluid.line_tags`: `page_counter` \| `none` | absent: no tags; a new project is given `page_counter` | absent: no tags, no counter changed on open |
| `ProjectSettings.fluid.cut_allowance: Nm` | absent: 0 | no allowance: each piece as before |
| `ProjectSettings.fluid.estimates: [{a, b, length}]`, `a` and `b` the IDs of location nodes (`StructureNode` of the aspect location), `length: Nm` | absent: none | no estimate: every untyped tube missing, as before |
| `PartSections.fluid.tube.order_increment: Nm` (§2.6) | absent: the order length is the total | as absent |
| `PartSections.fluid.fitting.form`: `straight` \| `elbow` (§2.6) | absent: straight | every fitting straight |
| `MarkerSection.marks: tube` ([07](07-concepts.md) §2.5) | — | an older stock holds no tube marker: the tube markers print without a marker part until one is added |

An estimate names its locations without a link, since every delete policy of a link leaves no row naming a removed
record: a location can be removed under it, the row stays as it was and matches no tube, and Fluid settings… shows it as
"(location removed)" for the person to delete. A merge of locations (and a delete that reassigns) moves the rows to the
location that stays, in the same step; where two rows then name one pair, the first stays and the later goes, and the
merge says so. A project copied (a basic project, a project made from one) names its own copies of the locations; a
paste carries no project settings. Nothing new is
stored on a line. Derived: a tube's length and its source, its cut length, the open ends and the proposal, a part's
order length. The Tube tool's choice is the window's, not the project's.

### 2.5 Media

`Medium { name: MlText, code: Ident?, discipline, p_nom: Dec3 (bar, gauge), quality: Ident? ("[1:4:1]" per
ISO 8573-1), t_range, colour: ColourSpec, default_tube: TubeSpec?, line_kind_tubes: [(LineKind, TubeSpec)] }`
(FR-FLU-008). `code` is the ISO 1219-2 medium letter, needed only when a project uses several media.
`line_kind_tubes` gives pilot lines their own default, for example 4×2.7 mm.

Media that propagation derives without a record:

| `MediumKey` | Arises at | Displayed as |
|---|---|---|
| `Defined(MediumId)` | a `MediumDef` | the medium name: "compressed air 6 bar" |
| `Regulated(root, p_set)` | the outlet of a pressure regulator or a service unit that has a set pressure (below) | "compressed air 6 bar → 4 bar"; a defined medium at the outlet replaces it |
| `Vacuum(root)` | the vacuum port of an ejector | "vacuum (from compressed air 6 bar)" |
| `Exhaust(key)` | an exhaust-role port reached through a valve path | "exhaust"; tube default from the root medium |

`medium` (rank 14, `project.jsonl`) is `{id, name, code?, discipline (pneumatic by default,
vacuum or hydraulic), p_nom, quality?, t_range?, colour?, default_tube, line_kind_tubes: [{line_kind, tube}]}`;
`medium_def` (rank 40) is `{id, at, medium}` in the file of the owner of `at`. `fluid.medium.edit` makes, changes and
deletes a medium (a deletion takes its definitions with it); `fields.set` writes its `name`, `p_nom`, `discipline`,
`code`, `quality` and `colour` one at a time, under the same refusals; `fluid.medium.define` sets or removes the definition of
a fluid port (FI-04: one per port; a new one replaces the definition of the port's whole net, so that a net is never
defined twice). The derived keys carry their root medium only:
`Regulated(root, p_set)`, `Vacuum(root)`, `Exhaust(root)`; their texts are "… → 4 bar", "vacuum (from …)" and
"exhaust" in en-GB and nl-NL.

**A regulator sets the pressure behind it.** A device whose function is of the category `AirPreparation`, group
`Regulator` or `ServiceUnit`, regulates: at its outlet, the port of role `Working2`, the medium that reaches its inlet
carries the regulator's **set pressure**, or the inlet's where that is lower. What it is follows from its function, so a
regulator of a part a person made himself regulates as a starter's does, and so does one without a part. The set
pressure is `Device.duty.set_pressure` (bar, above 0), typed in the regulator's Properties, **Set pressure (bar)**
("Ingestelde druk (bar)"), beside the media of its ports; without one the part's `transform` gives it, where the part
has one (§2.6). A regulator that neither sets passes on what reaches it, and EW-FL-025 says so; one set at the pressure that reaches it or above passes that on too, and EW-FL-026 names a set pressure that changes nothing. An **ejector** makes a
vacuum at its port of role `Consumer`, by its category `Vacuum`, group `Ejector`
(the shipped `ew.fn.ejector`: 1 supply, 2 vacuum, 3 exhaust). A medium a person defines in the net
of either outlet replaces what would be made there. The medium that feeds the regulator, defined at its outlet too, is
no replacement: its supply's line is joined to the line behind it, and EW-FL-005 reports the two pressures.

**One answer to what a port carries.** `effective_at` (`ew-derive`) gives the effective medium of a port or a line's
end, and `Effective::words` says it with its pressure: "Compressed air, 6 bar", "Compressed air, 6 bar → 4 bar",
"exhaust", "mixed". A device's port rows and Medium row, a tube's Medium row and both menus print it; the lists print the
same key by its name, their pressures standing in columns of their own. The pressure in these words has the decimal
mark of the language read ("Perslucht, 2,5 bar"), in a list that of its quantities, in a finding the one the project sets. The chip of a mix names the media that meet
there. The Medium row's list and the menus mark a medium only where the port carries it as it is defined.

**A medium definition goes with its port**, as a potential definition does: copy and paste, a macro and a copy of pages
carry it, and joining two devices, joining a terminal as a level, Update library and a changed part move it with the
port it stands at. The medium it names goes along: the project it comes into uses its own medium of the same name, kind
and pressure, else takes the medium over. Two names are the same when they share a language and read alike in every
language both have, so a medium renamed in one language stays a medium of its own; a name without languages is read in
the project's language. A cut and its paste keep the one definition.

New medium… (F26, F27) starts from a usual medium (compressed air 6 bar, vacuum -0.9 bar, hydraulic
oil 160 bar, cooling water 4 bar, lubricant 5 bar, inert gas 10 bar; `fluid.medium_new {preset}`), which fills the name
and the pressure, and its **Kind**, the discipline it names, all editable: pneumatic for compressed air and the inert
gas, vacuum for the vacuum, hydraulic for the oil, the cooling water and the lubricant (a liquid is filed as
hydraulic until it has a discipline of its own, [11](11-algorithms-outputs.md) §10 item 11). The Kind of a medium
typed by hand opens on pneumatic; its words say what each is for: "Pneumatic (air or gas)", "Vacuum", "Hydraulic
(liquid)" (`fluid.medium_new {discipline}`). Nothing reads `code` (the
ISO 1219-2 line number, FR-FLU-023, is Later and the letters are unverified), so the form has no Letter field; the
action still takes `code`. Every field of New medium… and Fluid settings… (and of the symbol policy, the
process-tag scheme, module safety and channel mode forms) says under it what it changes, with an example: the text
`form-hint-<action>-<field>` of a form's field.

### 2.6 Part data section `fluid`

This is the fluid entry of `PartCopy.sections` (FR-PRT-010). It is owned by this area and versioned with the
[07](07-symbols-parts-macros.md) part format.

| Field | Example | Used by |
|---|---|---|
| `ports[]{designation, position?, connection?, thread?, push_in_od?, barb_id?, qn?}` | 533361: ports 2 and 4 per position 1–4, push-in OD ▲ | EW-FL-006, EW-FL-029, EW-FL-030; fitting proposals; what each end is and which line is no tube ([11](11-port-ends.md) §2.8). On a manifold the working ports sit physically on the sub-base: an entry with `position = p` on the module part supplies the physical data of port 2 or 4 of the valve at position p and wins over the valve part's own entry datum by datum: its connection (thread or push-in size) where it names one, its `qn` where it gives one, the valve's own entry for what it leaves out |
| `solenoids[]` | 571334: `[14]` (FR-PLC-011) | Coil functions (§3.1), EW-FL-002 |
| `coil{voltage, env, power_w}` | 24 V DC ▲, power ▲ | EW-FL-009; load sum EW-PLC-014 ([10](10-plc-and-bus.md)) |
| `positions`, `position_range{min, max}` | 533361: 4. EW-GEN-VTM-2: 4, range 4 to 24 | The count of a part of one size, else the count a terminal of it is offered first; the range a terminal's own count is chosen in (§3.2). Occupancy invariant FI-02, overview glyph count |
| `galleries[]{gallery, tap: CpIdx?, separates: bool}` | 533354: taps 1, 3, 5 (▲U-24). 533361: transparent. Separator seal parts: `separates = true` for gallery 1 | §5.2 |
| `overview{symbol, width}` | 533361: `ew.ovw.module`, four valve pitches | §5.5 |
| `tube{od, id, material, colour, p_rating, t_range, min_bend_radius, order_increment?}` | tube parts; `order_increment` 1 m for tube sold by the metre (Parts: Order increment, "Bestelstap", the one length typed and shown in metres, as it is ordered; a length typed with another unit is read as that) | §5.4, EW-FL-006; the cut list's order length (§2.4 rule 6) |
| `fitting{port_thread, tube_od, form?, connection?, stem_od?, further_tubes?}` | push-in fittings; `form` `straight` (absent) or `elbow` (Parts: Form, Straight or Elbow; "Vorm", "Recht" of "Haaks") | EW-FL-006, BOM, fitting proposals (§2.4 rule 8); the last three: [11](11-port-ends.md) §2.8 rule 21 |
| `cylinder{piston?, rod?, stroke?, acting?}` | EW-GEN-CYL-1: 32, 12, 100 mm, `double` | Air consumption and force, the actuator list (rules below) |
| `transform` | regulator, ejector: the port and the set pressure a maker's part fixes, before the function's own (§2.5) | §5.3 |

The section is typed whole but `overview` (the overview generator's): `ports
[{designation, position?, connection?, thread?, push_in_od?, barb_id?, qn?}]`, `positions`, `position_range {min, max}`, `coil {voltage, env, power_w}`, `galleries
[{gallery, tap?, separates}]`, `tube` (`TubeData`: the tube values, `min_bend_radius` and `order_increment`), `fitting
{port_thread, tube_od, form, connection, stem_od, further_tubes}`, `cylinder` (`CylinderData`) and `transform` (`{"regulator": {outlet, p_set}}` or `{"ejector": {vacuum}}`, the outlet and vacuum ports
by designation; the path itself is the FnDef's valve model). A gallery is named by the role of the valve ports it
joins (`supply1`, `exhaust3`, `exhaust5`, `pilot_exhaust82`, `pilot_exhaust84`), and `tap` is the **designation** of
the part's port, not a CP index, so a part tapping a gallery does not depend on its FnDef's CP order. A module's
position count is its device's own where its part is made in a range (§3.2), else `fluid.positions`, else
`plc.positions.count`. The starter parts hold a generic valve
terminal: EW-GEN-VTM-1 (four positions, eight internal outputs, solenoid 14 on channel 2p, plus `L+` and `M` supply pins on its overview function with two-conductor clamp data), valve
EW-GEN-VLV-3 (5/2 with an internal coil, 24 V DC) and supply plate EW-GEN-VTS-1 (taps 1, 3 and 5). EW-GEN-VTM-1 is a station part with its outputs integrated (`plc.role` `station`, the positions map),
so that a device placed from it is a valve terminal and its own valve module: normaliser N0 gives a station whose
part maps solenoids to valve positions the role `valve_terminal` ([10](10-plc-and-bus.md) §3.3), and its valves are
its children. The part's category is ValveTerminalNode, not its overview FnDef's
Assembly: the device browser files it under "Valve terminals", beside "Valve terminal plates", and a device placed from
it takes that category's letter (K under EN 81346-2:2009, U allowed). Under a filter the browser lists first the parts
whose description starts with it, so "valve terminal" finds the terminal first. EW-GEN-VTS-1's one template entry is the supply plate's function, so
placed from Device it draws ew.iso.valve-supply-plate with its ports 1, 3 and 5 and, placed in a valve terminal's box, joins the terminal (§4.3); the starter parts EW-GEN-CYL-1
(double-acting cylinder) and EW-GEN-AIR-1 (an air supply: a service unit, on the air-supply point's FnDef) answer the
"no part" findings of a pneumatics job's own devices. The starter tubes EW-GEN-TUB-4, -6, -8 and -10 (polyurethane 4×2.5, 6×4, 8×6 and 10×8 mm, blue, 10 bar; part kind
`tube`, sold by the metre) and the push-in fittings by thread (rule 9 below; kind
`accessory`) carry `fluid.tube` and `fluid.fitting` and no template. A fluid line's Tube part offers the parts of kind
`tube`, the project's and the system libraries' (a library part is embedded with the edit).

The starter parts (F10) hold the basic pneumatic parts, generic, each on its symbol's FnDef, so that
the device browser files it by the FnDef's category: air preparation (filter, with manual and with automatic drain,
regulator, with gauge, lubricator, service unit simplified and detailed, the 3/2 shut-off valve, soft-start valve,
gauge, condensate drain, air reservoir), the pressure switch EW-GEN-PSW-1 with its changeover contact as its second
function, directional valves (solenoid 2/2 NC, 3/2 NO, 5/2 double, 5/3 closed and exhausted centre, each with a
physical coil A1, A2 or B1, B2 per declared solenoid; push button, lever and roller 3/2 and 5/2; the piloted 5/2),
flow and logic valves (non-return, one-way flow control, throttle, quick exhaust, shuttle, dual-pressure), cylinders
(single-acting, double-acting with magnetic piston, cushioned, rodless; rotary actuator, gripper), vacuum (ejector,
suction cup), fittings (silencer, open exhaust, plug, a distributor block with four outlets). The new symbols are drawn
on the module of §1 rule 6. The double-acting cylinder that is cushioned and has a magnetic piston has its function and
its symbol, for a part of one's own, and no starter part. Left out: a pilot-operated variant of every valve (the piloted 5/2 only), a 3/2 lever
valve with detent beside the shut-off valve, a cushioning adjustment, a hydraulic set.

The k-th `function_template` entry of the part on a FnDef of contact kind `coil` is solenoid k.

**The data the fluid features read**: a cylinder's sizes, a valve's and an air-preparation part's nominal flow, and
the ports' threads, which air consumption and force, the actuator list and the fitting proposals read. Each is optional: a part without it opens, places and prints as before, and a feature that
needs it passes the part by. Nothing is read from a description; of a type or a part number, only a cylinder's
piston diameter and stroke are read ([07](07-pneumatic-parts.md) §5.14.3). Which of these data a part's sheet shows
follows its kind ([07](07-pneumatic-parts.md) §5.14).

1. **A cylinder's data** are `fluid.cylinder` (`CylinderData`), in the words of a maker's data sheet:

   | Member | Unit | Parts' word (en-GB / nl-NL) | Data sheet's word (en-GB / nl-NL) |
   |---|---|---|---|
   | `piston` | mm | Piston diameter / Zuigerdiameter | Piston diameter / Zuigerdiameter |
   | `rod` | mm | Piston rod diameter / Zuigerstangdiameter | Piston rod diameter / Zuigerstangdiameter |
   | `stroke` | mm | Stroke / Slag | Stroke / Slag |
   | `acting` | `single`, `double` | Mode of operation / Werking: Single-acting, Double-acting / Enkelwerkend, Dubbelwerkend | Mode of operation: single-acting, double-acting / Werking: enkelwerkend, dubbelwerkend |

   A piston diameter and a stroke are above zero; a rod diameter is zero or more. Parts refuses 0 or less typed for
   a size that is above zero at its field, in words of its own that name the field: "For piston diameter, give a
   length larger than 0 mm, such as 32." ("Geef bij zuigerdiameter een lengte groter dan 0 mm, zoals 32."); a text
   that is no length is "not a length". A value of `acting` of a newer format is kept as it was written.
2. **A single-acting cylinder** gives its piston, its rod and its stroke as a double-acting one does; the spring
   returns it, so only its advancing stroke takes air. **A rodless cylinder** gives rod diameter 0: the same area
   both ways. A through-rod cylinder is not described.
3. **A rotary drive and a gripper** give `acting` only. Their makers state the air per cycle, not a piston's travel
   (a gripper's jaw stroke is not its piston's), so piston, rod and stroke stay empty and a feature that computes from
   them passes such a part by.
4. **Where a person types them.** In Parts, the group **Cylinder** (Cilinder), after Pneumatics, holds the four fields:
   a part of the kind Cylinder shows the four, a Gripper or drive Mode of operation alone, and any part that holds
   cylinder data the fields it holds ([07](07-pneumatic-parts.md) §5.14 rules 3 and 7). The kind is read from the
   part's main function, by its own Listed under or else its main function's (doc 07 §5.4), so a part drawn as a
   cylinder's symbol shows the group as soon as its piece is chosen; no other part offers it. A part is never known to
   be a cylinder by its number; its piston diameter and stroke are read from its type ([07](07-pneumatic-parts.md)
   §5.14.3).
5. **A valve's standard nominal flow** (Standard nominal flow rate / Nominaal normdebiet, l/min) is the `qn` of its
   working ports: 2, and 4 where it has one, the two alike. A valve of a valve terminal carries it on its own part,
   with a thread only where the port is on the valve itself (rule 7a). A non-return, flow control, quick exhaust,
   shuttle or dual-pressure valve gives its threads only.
6. **An air-preparation part's nominal flow** (Standard nominal flow rate / Nominaal normdebiet, l/min, the valve's
   word, as the makers' data sheets of service units give it too) is the `qn` of its outlet
   2: a service unit, a filter, a regulator, a lubricator, the shut-off and the soft-start valve. The air supply, a
   service unit drawn with one port, gives it at that port, 1. No member of its own is added for either flow.
7. **A port's size** is its `thread` as the data sheet writes it (`M5`, `G1/8`, `G1/4`, `G3/8`), or, for a
   push-in port, `push_in_od`, the outer diameter of the tube it takes. What the port is, an internal or an external
   thread, a push-in, a stem or a barb, is its `connection` ([11](11-port-ends.md) §2.8). A port gives one of the two sizes; where it gives
   both and no connection, the push-in size counts (the port takes the tube itself: no fitting is proposed for it and EW-FL-006
   compares a tube at it with that size), and nothing refuses the pair. A fitting's `port_thread` is written the same
   way, so a port's thread and a fitting's compare as text. A valve terminal's working ports are push-in on its
   base: the terminal's part has an entry for ports 2 and 4 at each position p, 1 to its positions. A person types
   them in Parts, group **Pneumatics** (Pneumatiek), in its table **Ports** (Poorten; Add port / Poort toevoegen), one
   row per port: Port, Position of the port (a valve terminal's entry), Push-in for a tube of, Standard nominal flow
   rate (`qn`, rules 5 and 6) and Port thread (Poort, Positie van de poort, Insteek voor een slang van, Nominaal
   normdebiet, Poortschroefdraad). Which columns a kind shows, and a terminal's row that holds for every position, are
   [07](07-pneumatic-parts.md) §5.14.1.

   **7a. Which part speaks for a port of a valve on a terminal** (`ew_derive::port_data`, the one reader). A working
   port is physically on the base (a sub-base with push-in or threaded ports) or on the valve (a manifold rail with
   in-line valves). **The terminal's part speaks for the connection** (what the port is and its size, one datum,
   [11](11-port-ends.md) §2.8 rule 3) where its entry names one, the entry for the valve's position before the one
   without a position; **else the valve's own part does**, so a rail's part names none. The nominal flow is read the
   same way, by itself. The tube list, Propose fittings…, the closed ports' plugs and the checks all read a port so.
   Where both parts say of one working port what it is and the two differ, in kind or in size, one of the parts is
   wrong: EW-FL-029 names the valve, its ports and what each part says; the valve's ports 1, 3 and 5 face the terminal
   and are not the terminal's own of these numbers. A tube at a threaded port without a fitting is EW-FL-030's, one at
   an end that goes into a port itself EW-FL-031's, a tube without a size EW-FL-007's.
8. **The starter parts carry them**, consistent with one another: the cylinders and the rotary drive G1/8 at A and B, the gripper M5; the
   stand-alone valves G1/8 at every port (the piloted valve's pilot port 14 M5), 700 l/min at 2 and 4, a 5/3 valve
   600; the terminal's valves 400 (5/2) and 350 (5/3) l/min; the terminals push-in 6 mm at 2 and 4, the supply
   plate G1/4 at 1, 3 and 5; the air-preparation parts G1/4 at 1 and 2 and 1500 l/min at their outlet:

   | Part | piston, rod, stroke (mm) | acting |
   |---|---|---|
   | EW-GEN-CYL-1, -3, -4 | 32, 12, 100 | double |
   | EW-GEN-CYL-2 | 20, 8, 50 | single |
   | EW-GEN-CYL-5 (rodless) | 25, 0, 300 | double |
   | EW-GEN-ROT-1, EW-GEN-GRP-1 | — | double |
9. **The fittings that ship** are straight push-in fittings for each thread a starter port carries and the tubes
   that ship: M5 for 4 mm (EW-GEN-FIT-M5-4), G1/8 for 4, 6 and 8 mm (EW-GEN-FIT-G18-4, EW-GEN-FIT-6,
   EW-GEN-FIT-G18-8), G1/4 for 6, 8 and 10 mm (EW-GEN-FIT-G14-6, EW-GEN-FIT-8, EW-GEN-FIT-G14-10), and an elbow
   G1/8 for 6 mm (EW-GEN-FIT-L-G18-6, which gains `form: elbow` with that member, §2.4 rule 8); with the tube
   EW-GEN-TUB-4. Between tubes of 6 mm the union EW-GEN-FIT-U-6 and the T EW-GEN-FIT-T-6; for a gauge or a silencer on
   a tube EW-GEN-FIT-I-G18-6, with an internal thread G1/8. No starter port is G3/8, so no G3/8 fitting ships. A fitting draws no symbol.

### 2.7 Schema additions

This document added the following to the first draft of [03](03-domain-model.md) §15; the schema-steward batch
(ARCH §7.6) adopted them before `ew-schema` v0 freezes, and 03 §1.2 and §15 list them:

| Addition | Reason |
|---|---|
| `CpDef.port_role`: `Pilot10`, `Consumer`, `Sensing`, `Generic` (hydraulic P, T, A, B, X, Y, L later) | 3/2 NO pilots, actuator ports A/B (FR-FLU-006), pressure switches, unmapped imports |
| `ValveModel{sections: [ValveSection{positions, rest, actuation}]}` (§2.3) instead of [03](03-domain-model.md) §15's `positions: Vec<FlowMatrix>` plus `actuators_left/right` | The actuator → position mapping is explicit (bistable, 5/3, 2×3/2); the drawn side of an actuator is symbol graphics |
| `FluidLine.tag?` of [03](03-domain-model.md) §15 dropped; the tag is `Connection.number` (§2.4) | One numbering mechanism for wires and tubes, frozen the same way |
| `FluidLine.tube: TubeOverrides` (partial) instead of a full `TubeSpec` | Per-field provenance (FR-FLU-010) |
| `Medium.code`, `Medium.line_kind_tubes`; `ProjectSettings.fluid.default_tube` | ISO 1219-2 codes; pilot-line defaults; inheritance level 1 |
| `PartCopy.sections.fluid` (§2.6) | Galleries (§5.2), transforms (§5.3) |
| `CpOverride.closure: Plug(PartRef) \| Silencer(PartRef) \| Blanked` | Closed ports without a drawn device (EW-FL-001, EW-FL-008); BOM accessory line |
| `Junction.fitting: PartRef?` on fluid pages | A drawn fluid T is a physical tee (§5.1) |
| `DeviceKind::BlankingPlate` with a CP-less FnDef | A blank position is a BOM item with one main function (FR-DEV-004) |

Format 0.1 holds, each optional with an `Unknown` arm and
`schemas/0.1` re-blessed with additions only (ADR-0011 amendment 4): `CpDef.port_role` (`FluidPortRole`: `supply1`,
`working2`, `working4`, `exhaust3`, `exhaust5`, the pilot and pilot-exhaust roles, `external_pilot`, `consumer`,
`sensing`, `generic`); `ConnectionKind::Fluid(FluidLine)` with `line_kind` (`working`, the default, omitted;
`pilot`, `exhaust`, `drain`, `flexible`), written `{"fluid": {}}`; `CpOverride.closure` (`plug`, `silencer`,
`blanked`, with an optional `part`, a new link to a part copy); `PartSections.fluid` with `solenoids`; and
`TextSlot.fallback` (`process_tag`).

Additive within the locked format 0.1 (ADR-0011 amendment 6): `FnDef.valve_model`, the 1.0 members of `PartSections.fluid` (§2.6), `FluidLine.tube`, `.length`,
`.fitting_a` and `.fitting_b`, `Junction.fitting`, `ProjectSettings.fluid`, the reserved kinds `medium` and
`medium_def`, and the report kinds `tube_list`, `tube_cut_list`, `tube_labels`, `valve_terminal_config` and
`medium_overview`. Every new link (the tube, fitting and tee parts, a definition's point and medium, a medium's
tube parts) is **load-tolerant**: an older 0.1 build keeps the members in `extra` and the kinds verbatim and
does not apply them, so a stale target is no refusal on open, and a definition whose port or medium is gone seeds
nothing. The `valve_terminal` aspect is typed with `positions` alone (§3.2): `pilot_supply` is not, no
pilot gallery is derived, and EW-FL-010 does not check an X port.

---

## 3. Devices that are fluid and electrical

### 3.1 Solenoid valves

A solenoid valve is one device with a **valve function** (main; fluid CPs) and one **coil function** (auxiliary)
per declared solenoid (FR-FLU-003). Assigning the part creates both through the part-template normaliser (N-FL-1,
§4.2):

| Valve kind | Coil CPs | Binding | Cross-references |
|---|---|---|---|
| On a valve terminal (571334 on 533361) | One internal CP per solenoid, named "14" (and "12"), `physical = false`: never drawn, never wired | `Channel.binding` → coil CP, set by the map normaliser or by dragging a channel onto the valve (FR-PLC-020) | None for the coil. The module's representations carry the main/aux texts "(201-E4)" and "∞ 203-B4" |
| Stand-alone (own connector) | Physical pins A1/A2 or connector pins 1/2/PE from the part pattern | A DO channel wired to the coil through terminals | E.g. coil on an electrical page "(203-B2)" ↔ valve "∞ 105-C4" (FR-XRF-015). At 1.0, target tracking finds the channel through the wiring (FR-PLC-018) |

**Derived valve texts** (FR-FLU-005), all text slots of the fluid symbol ([07](07-symbols-parts-macros.md) §2.3):
- **`PlcAddress`** prints the rendered address of every channel bound to a coil function of the representation's
  device, in solenoid order 14, 12 ("Q0.0 / Q0.1" for a bistable valve); wired coils are found by target tracking. A slot that names a `solenoid` (`14`, `12`)
  prints that solenoid's address alone; the shipped valves with two solenoids (5/2 bistable, the three 5/3 valves) have
  one such slot above each solenoid, clear of the valve's squares, and a valve with one solenoid keeps its one slot.
  In a valve terminal's cell, where a valve stands with its insertion point on the cell's top line, an address slot
  higher than one grid step under that point is drawn one step under it (the two-solenoid valves' row), so the
  address stands inside the cell; the symbol and the record keep their place, and a valve drawn elsewhere prints in its own slot.
- **`FunctionText` with fallback to `ProcessTag`.** The slot prints the automatic function text (FR-DEV-011). If that
  is empty, it prints the tracked process tag (§3.3). Both are slot kinds of [07](07-symbols-parts-macros.md) §2.3; the
  fallback is a slot option `fallback: ProcessTag`, so reports keep the two values in separate columns (Open
  question 5). Used valves carry no function text of their own; a valve
  set spare prints "Spare" by itself ([11](11-printed.md) §8.4 rule 14).
- **`CpDesignation(idx)`** prints the port designations.
- **`Xref`** prints where the valve's coils are drawn ("∞ 105-C4", the main representation's list,
  [03](03-connectivity.md) §10): every shipped valve moved by a solenoid has the slot one line under its function
  text (`tools/iso1219/symbols.py`, `valve_xref`); a valve on a valve terminal, whose coil is never drawn, prints
  nothing there.

A valve declares solenoid s
exactly when s is in `fluid.solenoids` of its valve part, and its coil CP is the first non-physical CP with the
effective designation s among the device's functions on a FnDef of contact kind `coil` (`ew_derive::solenoid_coil`,
read by the solenoid positions, N2 and the PLC address slot); a physical coil gives no coil CP. The solenoid is not on the
valve body: `ew.fn.valve-5-2-sol-spring` carries ports 1 to 5 with their roles and no CP "14", and the coil is
`ew.fn.valve-solenoid` (contact kind `coil`). The valve 571334 declares `["14"]` with the template
`[the 5/2 valve, ew.fn.valve-solenoid]`, so each valve has a coil function with the binding on its CP.

A stand-alone valve's solenoids are drawn and joined in the window. The valve's menu (on its
symbol and its row) offers **Draw solenoid 14 on an electrical page…** for each coil function not drawn
(`fluid.draw_solenoid`: the nearest multi-line page, looking back first, with the coil's symbol on the pointer) and
**Go to solenoid 14 at 101-B4** for one that is; the valve's Properties list each solenoid as a row (where it is drawn,
a link that goes there or draws it, and the PLC output that drives it, `PlcAddressText`); the coil's menu and
Properties say **Solenoid 14 of -201Q1**, a link to the valve. Going either way (`nav.show`) shows the other symbol in
the middle of its page, selected so that its whole outline is marked, with "-201Q1, solenoid 14" beside it until the
pointer moves. The k-th coil function in template order is solenoid k
(§2.6). Typing another device's tag into a placed symbol's Tag is the Join of `rep.join_device`: it asks once in words
("-201Q1 has an undrawn …: make this symbol that?"), or says what the device has free and what the symbol is; the
symbol's device may carry a part whose other functions are neither drawn nor wired, and goes with them. Every coil
FnDef has a symbol: `ew.fn.valve-solenoid` is drawn by `ew.iec.valve-solenoid` (the coil box, no connection point:
the coil is bound to a PLC output, not wired). The starter valves EW-GEN-VLV-1 and -2 have the valve as their main
function (letter Q) and the coil as the second.

### 3.3 Field devices, linkages, process tags and target tracking

The process valves TA05-V-15, -33, -18, -17, -36, -38, -16 and -37 are **field devices** (FR-DEV-027): -203Q1 …
-203Q8 in `+FIELD` (both ▲U-07), marked "supplied by others" (FR-DEV-037:
excluded from the BOM and the part and layout checks, kept in fluid lines and target tracking). Each has:
- a 2-way process-valve function and a double-acting actuator function (ports A, B ▲);
- a derived dashed linkage between the two functions (FR-SYM-014);
- the process tag on the device (FR-DEV-012), never renumbered and never translated.

Tubes F1–F16 cross from `+J-E-2416` to `+FIELD` (FR-FLU-006). The tube list shows the location change.

**Driven-device link.** The valve's `DeviceLink{Drives}` to the field device is authored. Normaliser N-FL-4 creates
it in the same transaction when the first tube joins a valve working port to a `Consumer` port of another device.
The ghost shows it before commit.

**Tracked target of a valve:**
1. the target of its `Drives` link, if one exists;
2. else the single device other than the valve terminal that its working-port nets reach; a passive in-line
   component (a throttle, a check valve, a quick-exhaust valve: no valve, but a switching model) does not end the
   path, which goes on along its model's paths to a port that is no exhaust, and an in-line fitting (a bulkhead in the
   cabinet's wall: two generic ports joined by a short) is no device it reaches, its net going on to the far side;
3. else none.

**Tracked process tag:** the tracked target's `process_tag`, else the valve's own (the import case, §9.2). A valve
and its target carrying the same tag raises EW-PRC-001 ([10](10-plc-and-bus.md)), with the quick fix "move process
tag to the driven device".

**Channel targets.** The channel's target chain is channel → coil (`binding`) → valve device → tracked target. This
chain feeds:
- the I/O list target columns (FR-PLC-023);
- the automatic symbol template `{target.process_tag}` → `TA05_V_15` (FR-PLC-017, 1.0);
- the process-tag scheme parse `{area TA05, kind V, number 15}` (FR-PLC-049, 1.0).

---

## 4. Behaviour and rules

### 4.1 Invariants

All invariants are evaluated at transaction end (ADR-0009). S means structural: always on, and a violation rejects
the transaction. P means a prevent rule: strict mode rejects, lenient mode (import) reports.

| ID | Invariant | Class | Behaviour |
|---|---|---|---|
| FI-01 | A `Fluid` connection joins two fluid CPs of compatible disciplines: Pneumatic and Vacuum with each other, Hydraulic only with Hydraulic. An electrical CP is never a fluid endpoint (CI-02) | S | Reject |
| FI-02 | Valve and blanking-plate children of a module have unique positions within 1 … the module's count of positions (§3.2) | P | Strict rejects (no fifth valve on -202U2, D-10). Lenient reports EW-FL-013 |
| FI-03 | A valve device has exactly one valve function (one `ValveSection` per independently switched half, §2.3) and one coil function per solenoid of its part | P | N-FL-1 maintains it. Lenient import reports EW-FL-002 |
| FI-04 | `MediumDef.at` is a fluid CP; at most one definition per CP | S | Reject |
| FI-05 | Tube values: `od > id > 0`, `p_rating ≥ 0`, colour is a valid `ColourSpec` | S | Reject |
| FI-06 | A `Drives` link from a valve targets neither the valve nor an assembly ancestor | S | Reject |
| FI-07 | Module children of a `ValveTerminal` assembly have unique positions | P | Strict rejects; lenient reports EW-FL-013 |

FI-01 is the structural invariant **EW-INV-024** (ADR-0009
amendment 9): a `fluid` connection ends at fluid CPs of one medium family, or at junctions whose every connection is
`fluid`, and no other connection but `overview` ends at a fluid CP; `connection.draw` and the Wire tool refuse first
in words at connection-point ends (elsewhere the invariant's ID shows, the media are read one junction deep). FI-06 is `device.link`'s refusal of a second `drives` link, not an invariant. FI-02 and FI-07 are
EW-FL-013's prevent half.

FI-04 and FI-05 are the refusals of the commands that write the values (`fluid.medium.define`;
`fluid.tube.set`, `fluid.medium.edit` and the `fluid` settings refuse, in words, a diameter of zero or less, an
outer diameter not larger than the inner one, a negative rating). FI-06 is the structural invariant **EW-INV-025**
(ADR-0009 amendment 10): a `drives` link targets neither its device nor an ancestor of it, judged on the edit path
only, because a 0.1 build did not enforce it; `device.link` refuses it first in words. A port whose FnDef copy is
missing (dropped as damaged at an open) is exempt from EW-INV-024.

### 4.2 Normalisers

They run in the commit pipeline (ARCH §5.2; registry and order in [06](06-schematic-editor.md) §3.2) and are
deterministic, with ties broken by ID.

| ID | Trigger | Effect |
|---|---|---|
| N-FL-1 | Part assigned or changed on a valve device | Creates or removes the valve function and the coil functions per `solenoids`. A removed coil unbinds its channel, and the preview lists it |
| N-FL-2 | Valve added to a module, or moved between positions | Lowest free position, or the requested one. Keeps the child counter equal to the position. With "push" insert, later siblings shift; the preview lists every changed child tag and every binding that no longer matches the position map (EW-PLC-012). Frozen child tags do not move |
| N-FL-3 | New valve child under a `PlcModule`, a valve moved within it, or a coil function added by N-FL-1 after a part change | A reference to normaliser N2 of [10](10-plc-and-bus.md) §3.3, the single implementation (in `ew-commands`), whose trigger includes these cases: it binds each coil to the channel the part's solenoid-position map assigns, if that channel is unbound (FR-PLC-051). Map semantics belong to [10](10-plc-and-bus.md). An explicit binding in the command (QET import "as drawn", macro value set) wins |
| N-FL-4 | First tube from a valve working port to a `Consumer` port of another device | Adds `DeviceLink{Drives}` unless one exists |
| N-FL-5 | Tube connection created | Assigns the lowest free tube counter (§2.4 rule 4) when a line-tag scheme is active; a tube drawn again after a release gets its number back |
| N-FL-6 | `senses` link created; an actuator's main representation moved, turned, mirrored, exchanged or put on another page | Puts its sensors' marks at their derived place, or moves them by the actuator's distance (§3.4 rules 3 and 4) |
| N-FL-7 | A fluid line made, removed or given other ends or values; an interruption point made, removed or changed | Puts what is set on a tube back with the tube, on its lines (§2.4 rule 9) |

N-FL-3 is N2 of [10](10-plc-and-bus.md) §3.3, registry row 13
in `ew-commands`: it binds a coil only when the channel the map assigns is unbound and no channel binds the coil. A
moved valve keeps the binding of its coil (with a notice), pairs the transaction did not touch are never re-examined,
and a rebinding is `plc.bind_channel` (FR-PLC-051 as reworded). A valve moved out of its module keeps its coil bound
to a channel of the old module, outside that module's subtree; the move is to unbind it. N-FL-2 is not a normaliser
(§4.3).

**N-FL-1** is `valve_functions`, first in `ORDER` after `page_slots`: for a
new device or one whose parts changed, with a valve part, it adds the valve function from the part's template when
missing and each template coil function (ID `v5(device, template_index)`), removes a coil function that the current
part's template lacks and unbinds its channel (notice T20), and never replaces or removes the valve function (notice
T21); a new coil whose ID the old part's valve function holds is not built. **N-FL-4** is `drives_link`,
after `bus_ports`: a new `fluid` line whose net (through the `short` of an in-line fitting too) joins a valve's working
port to the `consumer` port of exactly one
other device outside the valve's parent chain adds `DeviceLink {kind: drives}` unless the valve has one (T22); two or
more such devices give T23 and no link. The walk is the tracked target's (§3.3 item 2, `ew_derive::reached_device`):
a passive in-line component (a throttle, a check valve, a quick-exhaust valve: no valve, a switching model) does not
end it, which goes on along the component's model paths to its ports that are no exhaust, in both directions, so a
cylinder behind a throttle is linked when either of its two lines is drawn last.

**N-FL-7** is `tube_values`, before `tube_tags`: it compares the tubes (§5.1) before and after the transaction, as
`own_values` compares the wires ([13](13-manufacturing-outputs.md) §2.3). A tube is made of the tubes before whose
lines it holds and of those that ended where it ends now with the line there gone. Its typed length stands on the line
the lists name it by and the others hold a length of 0 mm (every line of the half left of a tube holds 0 mm, so that the
half pasted back is known); its tube and a number of one's own stand on all its lines; a line that takes over an end takes that end's fitting.
A notice names each tube before that held a typed length no tube after was given. A value changed on one line of a tube that is otherwise the same is the tube's. A tube new
in the transaction (a paste, a drive drawn) keeps what the command set.

**N-FL-6** is `sensor_marks`, before online numbering (registry row 3a), so that a sensor is numbered on its mark's
page: for a `senses` link new in the transaction whose sensor's mark is
drawn on no page or on another page than its actuator's main representation, it makes or moves the mark there at its
derived place (§3.4 rule 3); for an actuator whose main representation the transaction changed, the marks of its
sensors on the page it stood on that the transaction did not move go by the same distance when the representation was
only moved on its page, else to their derived place on its page. A mark is the representation of the sensor's main
function; the sensor's tag follows its page as any device's.

N-FL-1 (d): a new valve part whose valve entry names another FnDef **replaces the valve
function's definition in place**: the function keeps its ID, representations and role; its CPs follow by
designation, and the connections, closures and medium definitions at a port follow to the new index, those at a port
the new valve lacks are deleted, each listed in a notice; of two old ports with one designation, which become one
new port, the first keeps its override and its medium definition and the other's go, with a notice. Each
representation is drawn in its place with the symbol that draws the new FnDef, chosen and drawn as the part
normaliser does (doc 07 §5.11), the tubes at a port the new drawing moves following it; where no symbol draws it, it
keeps its graphics, a symbol CP that draws a port at another index gets a pin map entry and a notice says it is still
drawn as before. A valve on a position of a terminal drawn as its positions is then seated as the positions table
seats it ([11](11-valve-terminals.md) §3.2): a wider valve widens its cell and the valves to its right move with their
tubes, never refused for room; where its part then leaves its page, EW-FL-021 reports it. N-FL-1 runs when a device
is new or its valve part (the first part use with solenoids) changed: an accessory part added or a quantity changed
leaves the functions alone. The part
change's preview (`Engine::preview`) shows the notices. **N-FL-5** is `tube_tags`, after `wire_numbering`: under the scheme `page_counter` a fluid
line of the transaction without a counter, or with one another fluid line of its page holds, gets the lowest free
counter of its page; without a scheme a new line has none (`wire_numbering` leaves fluid lines to it). A transaction
that sets the scheme to `page_counter` where it was not counts every fluid line of the project as one of its own, so
that the tubes drawn before get their counters in that step (§2.4 rule 4). Before that it gives a tube drawn again its
number of the last released revision, and a line that is new, comes to a page or holds no counter takes none that
revision gave another tube (§2.4 rule 4).

### 4.3 Commands

| Command | Purpose | Undo |
|---|---|---|
| `fluid.line.draw{a, b, line_kind, route}` | Draws a fluid line (the wire tool on Fluid pages; autoconnect on fluid ports, ADR-0007) | 1 step |
| `fluid.tube.set{lines, overrides}` | Sets tube overrides on a multi-selection | 1 step |
| `fluid.medium.define{at, medium}` / `fluid.medium.edit` | Places a medium definition point / edits project media | 1 step |
| `valve.add{module, position?, part}`, `valve.set_occupancy{module, position, Valve \| Blank \| Empty}` | Builds valve positions; sets spare and blank | 1 step |
| `valve.set_positions{terminal, rows, copies?}` | Sets several positions: the positions table's range commands and paste ([10](10-plc-behaviour.md) §3.7) | 1 step, previewed |
| `valve_terminal.set_count{terminal, count, copies?}` | A terminal's own count of positions, within its part's range (§3.2) | 1 step, previewed |
| `valve_terminal.generate_overview{station, pages?}` (1.0, FR-FLU-033) | Creates or refreshes the assembly-overview pages, segments and PART DATA blocks | 1 step, previewed |
| `fluid.port.close{cp, closure}` | Plug, silencer or blanked, the plug with the part that fits ([11](11-printed.md) §8.4 rule 7) | 1 step |
| `device.link{from, to, Drives}` | Manual driven-device link | 1 step |
| `sensor.add{actuators, at, part}`, `sensor.connect{sensors, undraw?}`, `device.link{from, to, Senses, at}` | Mounts sensors on actuators; plugs or unplugs them (§3.4) | 1 step |
| `fluid.length.set{lines, length: Nm}`; `RouteTubes` (1.x) | Manual length; committed routing | 1 step |

`valve.add` and `device.link` are registered commands
([06](06-schematic-editor.md) §3.1). `valve.add{module, position?, part, letter?, fndef?, structure?}` creates the
valve child with the child tag scheme and its counter equal to its position (the lowest free position by default; a
held one is refused, no push insert); `fndef` names the FnDef copy of the valve's main function for a part without a
valve entry, and `letter` its letter code (default Q). N-FL-2 is not a normaliser: its counter rule is applied inside
`valve.add` and `assembly.attach` (a child tag of the child scheme, not frozen, whose counter equalled its old
position follows the new one), and its push insert, with `assembly.detach`, is not built. `device.link{from, to,
kind}` refuses a self-link and a duplicate of the same kind. The coil-to-channel binding is N2's ([10](10-plc-and-bus.md)
§3.3) or an explicit `plc.bind_channel`.

`fluid.medium.edit {medium?, set?}`, `fluid.medium.define {function, idx, medium?}`,
`fluid.tube.set {lines, set, fitting_a?, fitting_b?, reset: [field]}` and `fluid.length.set {lines, length?}` are
built, each one undo step (`fluid.medium.define` takes `also`, further ports defined alike in the same step: a tube's
Medium in Properties set on several tubes at once defines it at each tube's end); the project's default tube and line-tag scheme are the `fluid` member of
`project.settings.set`. `valve.add` refuses a part with a PLC section (a station or module part, which N0 would attach
to a station). `fluid.line.draw` is `connection.draw` with kind `fluid`; `valve_terminal.generate_overview`
is built (§5.5); `RouteTubes` is 1.x.

`valve.set_occupancy {module, position, occupancy, copies?}`
(`{"valve": {state, part?, part_variant?}}`, `{"blank": {part?}}` or `"empty"`, one undo step; a blank removes the valve with its
delete plan and makes a `blanking_plate` child with the position's tag; a new valve of a part with a PLC section is
refused as `valve.add` refuses it) and `fluid.port.close {function, idx,
closure?, copies?}` (refused on a port that is no fluid port or has a fluid line; a line drawn to a closed port takes
the closure off, [11](11-printed.md) §8.4 rule 11) are built; `valve.add` with a part whose
template has a valve entry ignores `fndef` and lets N-FL-1 make the functions; `fields.set` sets a fluid line's
`line_kind`. `valve.set_occupancy` is the one-row form of `valve.set_positions {terminal, rows: [{module?, position,
holds}], copies?}`, whose rows and refusals are [10](10-plc-behaviour.md) §3.7's; `valve_terminal.set_count` is §3.2's
rules 3 to 6.

A valve placed or moved into a valve terminal's box is that terminal's valve:
`device.place` and `rep.move` take `into` (the terminal whose box the window saw the insertion point in), and the new
or moved device joins it as `assembly.attach` makes it, in the same undo step: a valve at the first free position, a
supply plate (a device with a port that taps a gallery: of its supply function, or as its part says; one with a valve of its own too) without a position; a device already on it, any other device,
and a valve when no position is free, stay as they are. A valve symbol inside a valve terminal's box is a new device,
never an auxiliary function of the terminal ([06](06-schematic-editor.md) §2.7). The toast names the position. A
valve's or a blanking plate's **Valve position** is a Main row of Properties, typed into to move it to a free position
(`assembly.attach`). Another child of the terminal, a supply plate, has the row only while it has a number (an older
project), and emptying it takes the number off. A supply plate feeds and stays the terminal's supply with a number too.

