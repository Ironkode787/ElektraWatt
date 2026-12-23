# Connections, terminals and cables: the supply and the potentials

A chapter of [Connections, terminals and cables](08-connections-terminals-cables.md), whose table says where each section lives.

---

## 14. The supply and the potentials

This section specifies where a person says what comes into the project, the one place where a potential gets its name,
type and voltage, and what the program says while a supply does not reach the wires. The derivation it rests on is
[§3.5](08-connectivity-wires.md#35-names-and-aliases) (names), [§3.6](08-connectivity-wires.md#36-types-voltage-circuit-class-and-flow)
(the flow) and [§4.2](08-connectivity-wires.md#42-profile-rules) (what sizes and colours a wire).
§14.8 names what it took the place of.

### 14.1 The cause

The flow already knows of every potential whether a supply reaches it, from where, and through which protective
device. The window has no place that says so, and no thing called "the potential" until a definition record exists.
Five effects follow.

1. **A missing supply is said in a tooltip only.** A phase wire on a breaker no supply reaches is 0.75 mm² black, with a
   chip "no supply" in Properties. Neither the drawing nor the check says it. (N and PE wires get their colour and
   1.5 mm² from their pins' roles; the phase wires at terminals and breakers have no such role.) Naming the
   potential L1 with 230 V does not help, since a definition is no root of the flow, and nothing says that either.
2. **The supply's voltage is asked after the marks are placed**, in a panel that Escape closes. Escape is also the key
   that ends the tool, so a person who chose "24 V DC" ends with marks 24V and 0V that have no type and no voltage.
3. **A potential has four half editors.** The palette form only creates, and refuses where a definition exists. The
   supply panel lives for one moment. The Potentials table wants a name before a type or a voltage, even on a row that
   prints a name. Properties edits only a potential that is already defined; another row shows its wires.
4. **A return's voltage has no meaning.** One person leaves 0V empty, another types "0 V DC". The coil check compares
   both pins of a coil with its voltage, so the second gets an error on a correct circuit. It reads the potential's own
   voltage and not the one the flow brings, so a coil behind a contact is not judged at all.
5. **A power supply's output voltage is known to its part and used nowhere**, so a person types 24 V DC again.

The missing concept is **Fed from**: one derived fact of every potential, shown wherever the potential is.

### 14.2 What comes in here: one form

1. One form, titled **What comes in here**, says what comes into the project. It opens from Supply… on the Draw tab,
   from Supply comes in here… on one or more selected terminals or interruption points, from the link of a Fed from
   row (§14.4) and from the notice and the finding of §14.5.
2. Its fields, in this order: What comes in; Voltage; one row per conductor with Stands at (only where it opened on
   terminals or points, first, since it names the row), Name, Conductor and Voltage; Comes from (location); Device there.
   A script gives the rows as `conductors: [{name, conductor?, voltage?}, …]` in this order; a conductor and a voltage
   given empty place the mark without a definition.
3. What comes in offers: Three phase L1, L2, L3, N, PE; Three phase without N; Single phase L, N, PE; 24 V DC: 24V,
   0V; Own names. No title or label says "mains", so that a control voltage from elsewhere is not hidden.
4. Every row is filled before the person types. Voltage starts as the project's supply voltage where the project has
   one of that system (for one phase of a three-phase supply the phase's: 230 V AC of 400 V AC), else 400 V AC for three
   phases, 230 V AC for one and 24 V DC for 24 V DC. It fills the rows of L, L1, L2, L3,
   L+, L− and M whose current it is; the rows of N, PE, PEN and FE stay empty. The row 0V holds the voltage of its
   circuit, 24 V DC. On marks and potentials that stand, Voltage starts as what they hold. A Voltage typed later goes to
   every row whose current it is and that has no voltage of its own (typed in the row, told by its name, or held by the
   mark that stands), also after the field was emptied; the form remembers which rows those are. A voltage no row takes
   is said under the field. A name typed later brings its conductor and voltage unless the person set them.
5. Own names takes the names separated by commas and says so under the field. Each name gets the conductor its word
   says; a name that is no conductor's word leaves Conductor empty.
6. Opened on terminals or points, the rows are those terminals or points, in the order of the drawing, each named by
   its designation where that is a conductor's word. What comes in is then the system whose names they are, else Own
   names. Two of them on one potential give one row. A conductor more than there are terminals has a row that says "not
   placed" at Stands at; it gets no mark, and the message after Place names it.
7. A row whose potential is defined shows that definition and changes it. A row whose potential already has a supply
   mark changes that mark; a second is never placed on it.
8. Place makes the marks, their origin (`ip.supply_in`), their group and their potentials (`potential.define`, or the
   change of an existing definition) in **one** undo step, named Place supply, or Change supply where only marks that
   stand change. A new terminal turns its field side to its mark's wire, as it does to a wire drawn by hand
   ([§6.3](08-terminals.md#63-multi-level-and-twin-terminals)), in the same step. Nothing is asked after it, so Escape loses nothing.
9. Escape before Place changes nothing. Escape while the marks float on the pointer returns to the form with
   what was typed. The button reads Place where a mark is made and Apply where only marks that stand change; the line at
   the form's foot says which.
10. On marks that stand, the same form changes the name, the potential, the location and the device. Remove the supply
    mark and Group these supply points stay as they are.
11. The form does not write the cover's Supply line: that also states a frequency, which nobody is asked here.

### 14.3 Where the marks stand

1. **At terminals, each mark stands at its own terminal**: two grid steps outside the terminal's free side, joined by a
   wire with at most one corner. The arrow points right and the wire starts at its tip
   ([06](06-commands-connecting.md) §3.5), whatever side the terminal faces.
2. The name stands at the left of its own arrow. Where a name does not fit between two terminals, each mark
   stands two steps farther out than its left neighbour, so no wire crosses another mark or name. At a terminal that
   faces right a mark in its line would point away from it or stand on it: it stands one step above the line, as far
   right as the longest name of the group needs, and its wire turns once under the tip.
3. The group's origin ("+Supply / -X0") prints once: of a row, level or in steps, left of the first mark's name; of a
   column under the last mark, as a column of points prints it. Marks more than 30 mm apart are no row, and each prints
   its own.
4. The free side is the side without a wire; where both are free, the side that faces up or left. A terminal with a wire on
   both sides is refused (§14.7, S5), before anything is placed. A symbol stands for the level it draws: on a block of
   two levels ([§6.3](08-terminals.md#63-multi-level-and-twin-terminals)) each level is an end of its own, with its own
   free side and its own potential, and a block selected by its record is all its levels. One function answers for a
   symbol which clamp is free and at which its potential is read (`PageTables::levels`, `TerminalLevel::free` and
   `reached`); the form, the notice and Potential… ask it.
5. With terminals or interruption points selected, Supply… is Supply comes in here… on them. With none selected, or with
   one that has no free side (S5 sends a person here), the marks float as a column, each name beside its arrow. Pointing
   at a terminal's free side shows the marks as rule 1 places them, from that terminal on along its strip. The ghost is
   what the click places.
6. **Two marks never join one potential**, since that would join their conductors: not at the two sides of one terminal,
   and not at two terminals that a bridge or a wire joins already. Along the strip each mark takes the next terminal with
   a potential of its own and no supply mark on it; with fewer of those than marks the message names the others. A click
   that would put two marks on one potential, or a mark where a supply comes in already (§14.2 rule 7), is refused in
   words and places nothing.

### 14.4 The potential in Properties: the one place

1. A row of Potentials, and Potential… in the menu of a wire, a junction, a terminal, a pin or an interruption
   point, shows **the potential** in Properties, defined or not. The canvas marks all its wires.
2. Its key rows: **Name**, **Type**, **Voltage**, **Fed from**, **Protected by**. The first three are typed in place.
   A value from elsewhere (a pin's role, the flow, a part) is shown in italics with a chip that names its source.
3. Typing in any of the three defines the potential at the point it was picked at, or changes the definition it has. No
   one is told that a definition already exists. Several rows at once are typed only where all are defined. A value on
   show that comes from elsewhere counts as typed when a person confirms it: chosen from the list, typed again, or taken
   with Enter. A field left as it was by Tab or a click writes nothing, and a name the program made is not confirmed.
   A terminal's potential is read at its wired clamp, on the level its symbol draws; a clamp without a wire shows what the
   clamp joined with it is on.
4. Where only a type is typed on a potential without a name, its name is the type's word
   ([§3.5](08-connectivity-wires.md#35-names-and-aliases)): `0V`, `N`, `L1`, with `-2` where another bears it. Where only a voltage is
   typed, the name is the printed one if a person gave it (a definition or an interruption point, steps 1, 2 and 2c);
   otherwise the field refuses (S6).
5. The Type and Voltage cells of the Potentials table follow rules 2 to 4, by the same function. A refused cell says so
   in the cell; no card opens above the table, so no row moves under the pointer.
6. Voltage shows an example under the field while it has the focus: S7 for L1, L2 and L3, else S8.
7. Fed from reads: "+Supply / -X0"; "-101G1, output 24 V DC"; "L1 through -101F1"; or "nothing" with the chip "no
   supply" and the link Supply comes in here…. A device's pin that no wire reaches says so instead ("nothing yet: no
   wire reaches this pin"), without the chip and the link: a supply would not help it.
8. A wire's Properties keeps its topic Potential, now on every wire, open while the potential has no type or, for a
   conductor other than N, PE, PEN and FE, no voltage. It holds the same rows.
9. A change of a potential that changes the colour or the size of wires says so once, with Undo (S9): the change most
   wires have, and how many others changed. The action is `potential.show {at?, potential?}`.

### 14.5 While no supply reaches the wires

1. **What is judged.** A protective device, or a device with a source output (a power supply, a transformer), is
   *unfed* when it has a wire and no supply reaches any input pin of it. Wires that lead to neither keep the chip and
   rule 4; a PLC output or a loose wire is never called unfed. A protective conductor feeds nothing, so a pin for PE or
   FE is no input here, and a source without an input (a battery) is never unfed.
2. **The notice.** While a project has no supply mark and an unfed protective device, one line stands above the canvas
   tool bar (S1), with the button Supply…. It names the first unfed device in drawing order and counts the others. It
   goes with the first supply mark: from there the person knows the way, and the check says what is still unfed (rule 5).
   Its cross hides it for that project until the program closes. It never takes the focus. It is read once per change of
   the project, never per frame.
3. The button (`supply.unfed`) goes to the page of the first terminal strip in drawing order that feeds an unfed device and
   opens the form on its terminals of the unfed potentials, with those of the same strip and page
   whose designation is a conductor's word; each has a free side, and of a block it is the levels meant. Without such a terminal the marks float.
4. **At the wire.** The Cross-section row of a wire no supply reaches says S2 or S3 in words under the value, with the
   link Supply comes in here…, which does as rule 3; where no device is unfed it opens the form on the wire's own
   potential. The same for Colour where the potential has no type (S4). The tooltips go.
5. **The check.** EW-POT-023 "No supply" (pack EW-POT, completeness, warning, online and release, scope project) gives one
   finding with the unfed devices as its targets (S10). Its fix opens the form as rule 3 does.
6. EW-CORE-086 reads the voltage a potential has by the flow, names the first three potentials that hold a supply mark
   or a source output, carry a wire or a core, are no return and have none, and its Show opens the first in Properties
   (S11). It names no menu path.
7. S10 and S11 name at most a few and count the others ("and 4 more"), and have a singular for one device or potential.

### 14.6 Voltage, type and the coil check

1. A potential with a source output takes that output's voltage, below a definition. An output whose name states a voltage
   (`+12V`, `24 V DC`) has that voltage, since a supply with several outputs has only one Output voltage to fill; every
   other output, a 0 V among them, has the device's output voltage (`output_voltage`, the device's own value over its
   part's). It is DC at a pin of role L+, L− or M and AC at L, L1, L2, L3 or N, else as the name says.
   A part a person made himself does the same once its outputs are named so or its Output voltage is filled. The name
   offered for such a potential follows the same value
   ([§3.5](08-connectivity-wires.md#35-names-and-aliases)): `12V` at `+12V`, and never a potential of another voltage.
2. A definition without a supply does not make its potential fed. It would hide a return nobody wired and give the
   flow a wrong direction; Fed from offers the act instead.
3. EW-FL-009 compares the coil's voltage with that of the **feeding** side only. A pin on a potential of type N, M, L−,
   PE, PEN or FE is a return and is never compared, whatever voltage it states.
4. The feeding side's voltage is the one the flow brings, so a coil behind a contact or a breaker is judged.
5. The voltage of L, L+, a signal or a potential without a type must equal the coil's. The voltage of L1, L2 and L3 is
   by convention between the phases: a coil from a phase to a return fits V or V/√3, a coil between two phases V or
   V·√3, within 5 %. Both are accepted since people type either, so a 400 V coil from L1 (400 V) to N is not reported.
6. AC against DC stays a mismatch where both name one. The sentence speaks of a coil, not of a valve (S12).

### 14.7 The sentences

| No. | English | Dutch |
|---|---|---|
| S1 | No supply reaches { device } yet: its wires take default sizes. / No supply reaches { device } and { n } more yet: their wires take default sizes. | Nog geen voeding bereikt { device }: de draden ervan krijgen standaarddoorsneden. / Nog geen voeding bereikt { device } en nog { n }: de draden ervan krijgen standaarddoorsneden. |
| S2 | No supply reaches { device }, so its rating does not size this wire. | Geen voeding bereikt { device }, dus de nominale stroom ervan bepaalt de doorsnede van deze draad niet. |
| S3 | No supply reaches this wire, so no protective device sizes it. | Geen voeding bereikt deze draad, dus bepaalt geen beveiligingsapparaat de doorsnede. |
| S4 | The potential has no type, so this is the default colour. | De potentiaal heeft geen type, dus dit is de standaardkleur. |
| S5 | { terminal } has a wire on both sides. Take it out of the selection, or place the supply on the page with Draw ▸ Supply…. | { terminal } heeft aan beide kanten een draad. Haal hem uit de selectie, of plaats de voeding op de pagina met Tekenen ▸ Voeding…. |
| S6 | Give this potential a name or a type first, such as 24V or L+. | Geef deze potentiaal eerst een naam of een type, zoals 24V of L+. |
| S7 | Between the phases, such as 400 V AC. | Tussen de fasen, zoals 400 V AC. |
| S8 | Such as 230 V AC or 24 V DC. | Zoals 230 V AC of 24 V DC. |
| S9 | { potential }: { n } wires changed from { old } to { new }. | { potential }: { n } draden zijn van { old } naar { new } gegaan. |
| S10 | No supply reaches { devices }. Their ratings size no wire and the voltage there is not judged. Say what comes in with Supply comes in here… at the terminals that feed them. | Geen voeding bereikt { devices }. Hun nominale stroom bepaalt geen draaddoorsnede en de spanning daar wordt niet beoordeeld. Geef op wat er binnenkomt met Voeding komt hier binnen… op de klemmen die ze voeden. |
| S11 | { potentials } have no voltage, so the check does not judge the project for { rules }. Type it at Voltage in the potential's Properties. | { potentials } hebben geen spanning, dus de controle beoordeelt het project niet op { rules }. Vul die in bij Spanning in de Eigenschappen van de potentiaal. |
| S12 | { device }: the coil is for { voltage }, but { feeds } feeds it. / … feed it. | { device }: de spoel is voor { voltage }, maar { feeds } voedt hem. / … voeden hem. |
| S13 | Separate the names with commas: L1, N, PE. | Scheid de namen met komma's: L1, N, PE. |
| S14 | "{ text }" is not a voltage. Type a number and V, such as 24 V DC. | "{ text }" is geen spanning. Typ een getal en V, zoals 24 V DC. |

Words: What comes in here / Wat hier binnenkomt; Stands at / Staat bij; Fed from / Gevoed uit; nothing / niets; Potential… /
Potentiaal…; No supply / Geen voeding.

**What prints.** The marks print as interruption points do, with the origin once per group. The wire list, the
potential overview and the cover's colour table keep their columns. The size and colour of a wire change only where a
supply or a voltage now reaches it. The notice never prints.

**The file.** No new member and no new version: marks, origins, groups and definitions are the records of today, and Fed from
is derived. An older project opens as it is; it can show EW-POT-023 and other colours where a power supply's output
voltage now counts.

### 14.8 What is removed

| Removed | Instead |
|---|---|
| The forms "Supply from the mains" and "Supply comes in here", with "Where the supply comes from…" | §14.2 |
| The panel after placing: `ip.supply_potential`, `ip.supply_apply`, its key context `supply_panel`, "Not now", its hint | §14.2 rule 8 |
| The palette form Define potential…: `potential.draw`, `potential.draw_row`, and its prefill from an existing definition | Potential…, §14.4 |
| "Name the potential first", and the preview card for such a cell | §14.4 rules 4 and 5 |
| "This point already defines the potential…" as a sentence the window can show. The command keeps it for scripts | §14.4 rule 3 |
| The tooltips of the chips "no supply" and "no type" | §14.5 rule 4 |
| "Draw ▸ Connect ▸ Define potential…" in EW-CORE-086, its rule note, the guide and the first-page tutorial | S11, Potential… |

The commands `ip.supply_in` and `potential.define` stay. The card that offers a name or a type stays (§3.5).

### 14.9 Choices

**Where a missing supply is said.** *A, a line above the tool bar*, says what is missing, what it costs and has the
button; it takes room at the edge of the canvas and needs its cross. *B, a field of the status bar*, takes no room and is
always there, but only names the device, and the status bar is the last place a new user looks. B is somewhat less to build;
both read the same query. **A.**

**Where a potential is edited.** *A, Properties*, is one place for a wire, a pin and a row of Potentials, also when no
page is shown, and uses the rows that exist. *B, a card at the wire*, is nearer to the wire but covers the drawing,
needs a second editor beside Properties and has no place without a page. **A.**

**How marks stand at terminals.** *A, each at its own terminal*, needs two grid steps, crosses nothing and reads in the
terminals' order. *B, a column at the left*, looks like many hand-drawn sheets, but needs about ten steps above the strip,
must run in the opposite order to avoid crossings, and moves what stands there. **A**; a person who wants B places the
column with Supply… and draws the wires.

### 14.10 The build

| Crate | Work | What carries it |
|---|---|---|
| `ew-derive` | Fed from; unfed devices of a project; output voltage in a potential's attributes | `PotentialFlow`, `unfed_protection`, `unrated`, `tech_value`, `attrs_of` in `names.rs` |
| `ew-checks` | EW-POT-023; EW-FL-009; the voltage form of EW-CORE-086 | `voltages_at`, `CoilVoltage`, `Rule::needs` |
| `ew-api` | One define-or-change function for Properties and the table; the potential's section for an undefined one | `compile_define` in `table_edit.rs`, `potential_offer`, the Potentials navigator's `define_at` |
| `ew-viewmodel` | The form, the marks at terminals, the menus, the notice; the removals | `SupplyTool`, `DrawToIp`, `voltage_for_kind`, the face `POTENTIAL`, `supply_in_proposal` |
| `ew-ui` | The form's rows, the notice; the panel goes | `card_frame` |
| Documents | The guide's page on defining a supply potential, the first-page tutorial, two rule notes, the glossary, and the documents that name the removed forms | |

Three packages that can each be merged alone, in this order: the derivation and the checks (§14.6, §14.5 rules 5 and 6);
the potential in Properties (§14.4); the form, the marks and the notice (§14.2, §14.3, §14.5 rules 1 to 4).

**What a test must prove.**

1. A coil from 24V (24 V DC) to 0V typed "0 V DC" gives no EW-FL-009. A 24 V DC coil behind a contact fed with
   230 V AC gives one. A 230 V coil fits L1 (400 V) to N, and not L1 to L2.
2. A power supply of a person's own, Output voltage 24 V, gives its + potential 24 V DC without a definition; a definition
   of 48 V DC wins.
3. The form on five terminals makes five marks, one group and five potentials in one undo step; Undo leaves
   the project as it was. The breaker behind them then sizes its wires.
4. The form on a terminal whose potential is defined changes that definition and makes no second.
5. A voltage typed on an undefined row that prints 24V from an interruption point defines 24V; on a row that prints a
   pin it refuses with S6; the same in the table and in Properties.
6. Clearing the voltage of a potential whose wires change colour shows S9.
7. The notice and EW-POT-023 come with the first wire on an unfed breaker and go when a mark reaches it. A PLC output
   with a wire gives neither.
8. The marks at terminals that face up, down, left and right all point right and cross nothing; long names too. By picture, at
   1920 × 1080 and 2560 × 1440.

Expected outputs that hold a 0 V wire fed by a power supply can change from the default blue to the colour profile's row for
0V; each is looked at before it is accepted, and no wire may lose its part by it: the generic stock has the 0.75 mm² wire in
the colours of both sides, dark blue and white. A project made before that wire was in the stock is told by EW-MFG-023, whose
fix is Add the generic stock. A colour or a cross-section set by hand stays.

### 14.11 What it answers

| What was seen | Rule |
|---|---|
| An error on a correct coil because 0V has "0 V DC" | §14.6 rules 3 and 4 |
| Wires silently 0.75 mm² black; a named L1 still "no supply"; no Supply comes in here… on a terminal | §14.5; §14.4 rule 7; §14.2 rule 1 |
| Marks as a stack with scattered names beside terminals in a row | §14.3 |
| "Change that definition instead", without saying where | §14.4 rule 3 |
| A 0V wire that turned from white to blue without a word | §14.4 rule 9; §14.6 rule 1 |
| A menu path in a message that is not on the Draw tab | S11 |
| A Voltage field without an example; "one per conductor" without the comma | S7, S8, S13 |
| The check sends to Potentials, whose row has no voltage and whose table refuses | §14.4 rules 1, 4 and 5; §14.2 rule 8 |
| 24 V DC hidden under "Supply from the mains" | §14.2 rule 3 |
| A form at the top right, far from the wire | §14.4 (the form is gone; Properties has its fixed place) |

**Not answered here.** The colours a profile gives, and a default size other than 0.75 mm², stay the profile's. A voltage drop, a
short-circuit current and a check of the supply's own rating are no part of this section. A supply shared by several projects stays an
interruption point with an origin. An imported project gets the notice and the finding, and no supply is guessed for it.
