# Connections, terminals and cables: the supply and the potentials

A chapter of [Connections, terminals and cables](08-connections-terminals-cables.md), whose table says where each section lives.

---

## 14. The supply and the potentials

This section specifies what a supply, an infeed and a potential are, where a person says what comes into the project,
the one place where a potential gets its name, type and voltage, and what the program says while a supply does not
reach the wires. The derivation it rests on is
[§3.5](08-connectivity-wires.md#35-names-and-aliases) (names), [§3.6](08-connectivity-wires.md#36-types-voltage-circuit-class-and-flow)
(the flow) and [§4.2](08-connectivity-wires.md#42-profile-rules) (what sizes and colours a wire).
§14.8 names what it took the place of, and §14.12 what happens at the edges.

### 14.1 The model and the cause

**The words.** Everything below rests on these, and on which of them is stored.

| Word | What it is | Stored or derived |
|---|---|---|
| Supply | What gives the project a voltage. One **comes in** from outside the drawings (the mains, 24 V from another cabinet, a UPS that stands elsewhere); a **source** is drawn in them (a power supply, a transformer, a UPS, a battery) | Of the first its infeeds; of the second the device |
| Infeed | One place where one conductor of a supply comes into the drawings. It has a mark, an origin and a place, and nothing else | Stored, as its mark |
| Mark | The interruption point that draws an infeed: a function of kind `Ip` whose `IpSpec.external` names its origin. Its `name` prints at it; its `group` says which marks came in together | Stored |
| Origin | Where an infeed comes from: an `ExternalRef`, a location and a device there, either or both not known. The infeeds of one act share it, and a group prints it once | Stored |
| Place | The connection point an infeed's mark is joined to by its own wire; of a terminal the level of that clamp. A mark that joins nothing has no place | Derived, from the mark's wire |
| Output | A pin of a source at which it gives a voltage, or the return of one | That it is one and what it carries: the part's pin, else the definition's. Its voltage: derived (§14.6 rule 1) |
| Potential | The wires and points that are one conductor ([§3.3](08-connectivity-wires.md#33-net-signal-potential)). It has any number of infeeds and of outputs, or none | Derived. What a person said of it is stored in its definitions (`PotentialDef`: name, type, voltage, AC or DC); what nobody said is derived, the name by §3.5, the type and the voltage by §3.6 and §14.6 |
| Conductor | What a row of the form, or a mark on the pointer, says comes in: a name, a type and a voltage | Not stored. Place makes a mark of it and, where the potential is new, a definition |
| Level, clamp | A level is one deck of a terminal, drawn by a symbol of its own; a clamp is one connection point of a level: a, b, c ([§6.3](08-terminals.md#63-multi-level-and-twin-terminals)) | The part's pins. Which clamp is free, and at which a level's potential is read: derived, by `PageTables::levels` |
| Fed from | What feeds a potential: its infeeds and its outputs, else the potential upstream and the device between | Derived (`fed_from`) |

Three sentences carry the rest.

1. **An infeed belongs to its place; a name, a type and a voltage belong to the potential.** So a potential comes in at as
   many places as it does, each with its own mark and its own origin, and no mark stands for "the supply of a potential".
2. **A potential that stands is not rewritten by what comes in on it.** A conductor comes in again as the conductor the
   potential is, or it is refused in words that name the two and where they would meet.
3. **Each question has one reader:** what stands at a place (`Session::infeed_place`), what the clamps of a level are
   (`PageTables::levels`), what a name says of a conductor (`conductor_of_name`), what an output gives (`output_at`).

**The rules.** Each is tested by its case. The cases speak of one drawing, named as its page names it (the tags are
examples, and no test pins them): page 101 has the strip -X1011 with the terminals L1, N and PE and the supply L1, N, PE
from +Supply / -X0; -X1011:PE runs by an interruption point PE to page 102, to the terminal PE of the strip -X1021, whose
terminals L1.2 and N.2 are bare. What comes in there is a UPS that stands elsewhere: L1.2, N.2 and PE from +UPS / -G9.

| No. | Rule | Its case |
|---|---|---|
| R1 | A potential has any number of infeeds. Each is one mark with its own origin, joined to its own place | Own names L1.2 (L, 230 V AC), N.2 (N) and PE from +UPS / -G9, clicked at the first terminal of -X1021: three marks and no error of the check. PE has two infeeds. The terminal diagram prints the UPS at -X1021:PE and +Supply / -X0 at -X1011:PE |
| R2 | A place takes one infeed. A level of a terminal is one place, whichever of its clamps the mark joins; a pin is one place | The form opened on -X1011:PE reads Apply and places no mark. The one conductor PE clicked at the free side of -X1011:PE is refused with S19 |
| R3 | What stands at a place is asked of `Session::infeed_place` alone: the potential there, the infeed of this place, the other infeeds of the potential (each with its place, its page and its origin), the name a person gave the potential with its aliases, and the type and the voltage it has, by whatever source. No caller reads `supply_marks` to find "the" mark | At -X1021:PE it answers no infeed here and one elsewhere, on page 101. At -X1011:PE it answers that one here and none elsewhere. On a level of a block it answers for that level |
| R4 | A conductor **comes in new** where no person named the potential, and **again** where a person did and it is that conductor: its name is the potential's or an alias of it ([§3.5](08-connectivity-wires.md#35-names-and-aliases)), capitals aside. In both its type must be one that may stand with the potential's by the one list of [§3.6](08-connectivity-wires.md#36-types-voltage-circuit-class-and-flow) (`role_compatible`: nothing to report), and its voltage one that may meet what is stated there, on the potential or else on the other side of each device at the place (`voltages_meet`, [§14.13](#1413-a-voltage-at-an-end)). A side that states no type is not compared by type | `InfeedPlace::takes` over a table of pairs: PE on PE is again. 0V with 12 V DC on a 0V of 24 V DC is again. 24V on a bare terminal is new. 24V on a potential that an interruption point named 24V, without a type, is again, and the potential lacks a type and a voltage |
| R5 | **Again** writes the mark, named as the potential or its alias spells that name, and the origin; to the potential it writes only the type and the voltage the potential lacks. **New** writes the mark, the origin and the definition the row says. Neither changes a value the potential has | After the second PE: the one definition PE is as it was, and the saved project differs by the mark, its symbol, its wire and the origin. The 0V of 24 V DC still has 24 V DC after 12V and 0V came in on it |
| R6 | Any other conductor is refused whole, before anything is placed, by the tool's click and by the form's Place alike: S16 for another name, S17 for a type and S18 for a voltage that may not meet what is there (R4). Each names the conductor, the potential and the place they would meet at; at a pin that no wire reaches, the potential on the other side of its device | 24V clicked at -X1021:PE: S16 with 24V, PE and -X1021:PE; the revision is as before and the marks stay on the pointer. L2 at a terminal behind a breaker that L1 feeds: S17. 24V with 24 V DC at a terminal wired to the +12V of a power supply: S18. The same three by the form, which stays open with the sentence |
| R7 | In one act two conductors never land on one potential: along a strip a terminal joined to one that this act has taken is passed over, and a column that would join two is refused (`notice-supply-one-terminal`, `notice-supply-one-potential`) | Six terminals bridged 1 to 3 and 4 to 6, 24 V DC clicked at terminal 1: 24V at 1 and 0V at 4. Two terminals wired to one breaker pin take one mark between them |
| R8 | Along a strip the conductors take, in their order, the terminals of that strip from the one pointed at on, in the line the strip is drawn in (a row or a column), whose clamp on the side pointed at is free, less those of R2 and R7. A terminal is never passed over for what its potential holds: R4 and R6 judge that. A conductor left over is named (`toast-supply-left`) | Both strips of the drawing on one page: all three are placed. A strip drawn as a column, three conductors clicked at its top terminal: three are placed. Five conductors on a strip of three: three are placed and two are named |
| R9 | In the form a row is a place. With an infeed there the row changes it (Apply); with a free clamp and no infeed it gets one (Place); with neither it is refused (S5). The row of a potential a person named shows that potential's name, type and voltage, and What comes in, Names and Voltage do not refill it. Where its potential comes in elsewhere already, S15 says where, under the rows | The form on the three terminals of -X1021: the Name is empty at L1.2 and at N.2, and the row at PE reads PE, PE and no voltage, with S15 naming -X1011:PE, page 101 and +Supply / -X0. What comes in set to 24 V DC: the row at PE is as it was. Place with L1.2 and N.2 typed: three marks |
| R10 | The form's Comes from and Device at that location go to the infeeds of its rows and to the points selected, and to no other infeed. Each starts as the value that the infeeds standing at its rows share. Where they differ in it, it stands empty, says in grey that it varies as Properties does, and Place and Apply leave each infeed its own unless it is typed; an infeed that Place makes beside them has none of its own and gets what the fields start with where no infeed stands, which the grey text names. Without an infeed at its rows they start as the origin of the project's supply, else as that of the first infeed drawn, else as +Supply / -X0 | After that Place with +UPS / -G9 the mark at -X1011:PE still reads +Supply / -X0. The form opened again on -X1021 starts with +UPS / -G9. The form on the marks of both supplies reads ‹varies› (2) at both fields, and Apply changes nothing. With Hall typed at Comes from they read +Hall / -X0 and +Hall / -G9 |
| R11 | On a row with an infeed, what is typed changes the potential as Properties does (§14.4 rule 3) and the mark of that infeed; a new name also goes to every other mark of the potential that bore the old one | PE typed over as PE1 in the form on the mark at -X1021:PE: the definition and both marks read PE1, the potential has no alias, and one Undo takes all of it back |
| R12 | A conductor that comes in again is said once: under the form's rows before Place (S15), or as the message after the tool's click (S20) | The message after the case of R1 names PE. The form says S15, and nothing after Place |
| R13 | Fed from names the origin of every infeed and every output on the potential, in the order of the drawing | PE reads both origins. A 0V on the minus of two power supplies reads both tags |
| R14 | The level and the clamp of a terminal are asked of `PageTables::levels` alone: `free` where a supply or a wire lands, `reached` where a level is picked. The potential of a clamp is one fact, made in one place: `TableCp::potential` is the potential at the point `reached_point` gives for the clamp, as `TableCp::node` is its node, so a bare clamp reads what the clamp joined with it is on. No reader works it out again: the form, the notice, Potential…, the name that the Interruption tool and P in the Wire tool propose, a pin's tooltip, the page's description and the guard of Connect all read that field | Right after Place on a new strip the Interruption tool, pointed at the bare clamp of the terminal that has 24V, proposes a name from 24V and not IP, and the clamp's tooltip names 24V. One test walks the clamps of a wired, a bridged and a bare level, of one, two and three levels, and finds `node` and `potential` on one potential at each |
| R15 | One pair of functions reads and makes the name of a conductor, and no other code holds these words: `conductor_of_name` (a name gives a type and a voltage) and `name_of_conductor` (a type and a voltage give a name), by the table of §14.6 rule 7 | The table read both ways, each made name also with the tail `-2` (`L--2` is an L−). `new_name`, `word_type` and the name written out in the offer are gone |
| R16 | A name the program makes (the new potential of an offer; a type typed alone in Properties or in the Potentials table) is `name_of_conductor` of the type and of the voltage the potential has, with `-2`, `-3` where another potential bears it. A name a person chose is never made again: the names of the form's systems, and every name a project holds | On the plus of a 24 V power supply the offer reads New potential 24V?, and the type L+ chosen in Properties names the potential 24V. Without a known voltage it is L+. A project that holds L+ shows L+, and its second 24 V supply is offered Potential L+? |
| R17 | A pin is an output where its part's pin says what it gives (`CpData.output`), else where the definition's pin is one (Source output of a symbol's pin) | A UPS of one's own drawn as a box, its pins L' and N' giving 230 V AC and 0 V: the wire at L' is fed from the UPS, and a breaker behind it is not in EW-POT-023 |
| R18 | An output carries what its part's pin says it carries (Carries), else what the definition's pin at its place carries | A power supply of one's own with +24V, +12V and +5V, the third at the place of a minus and set to carry L+: its wire has the colour of L+, the offer reads New potential 5V?, and EW-FL-009 judges a coil on it |
| R19 | The voltage of an output is the first of: what its part's pin gives; the voltage its name states; the Output voltage of its device, the device's own over its part's. A return (a pin that gives 0 V, or carries N, M or L−) has the voltage of its circuit by [§14.13](#1413-a-voltage-at-an-end): the highest of the device's other outputs of its current, else the Output voltage of its device, and none where several AC returns stand beside outputs that differ. AC or DC is what the pin carries says, else what it gives says, else what its name says | Outputs +V1 and +V2 that give 24 V DC and 12 V DC read so, whatever their names. +12V without a statement reads 12 V DC. +A and +B read the device's voltage, and 48 V typed at the device reaches both. The 0 V of a part whose outputs give 24 V DC and 12 V DC reads 24 V DC without an Output voltage, and its wire has the colour the project gives a DC return |
| R20 | Parts refuses a pin that gives a voltage above 0 V and carries a return (S23), and a voltage typed AC on a pin that carries a DC conductor, or DC on an AC one (S24). A part saved before this rule states nothing and reads by the "else" of R17 to R19, so saving it unchanged writes nothing | 5 V DC typed at a pin that carries 0V: S23. The sample's power supply opened and saved: no file changes |
| R21 | Each output and each definition of a potential, the one an infeed made among them, is held against the one that applies: the first definition that states a voltage, else the first output in printed order, whose voltage the potential shows. Where the two may not meet (`voltages_meet`, [§14.13](#1413-a-voltage-at-an-end)) it is a conflict of EW-POT-001 with its sentence for two voltages, which names each and says once what to do, and so are the voltages stated on the two sides of a device that passes a potential on. A return is never held against anything | +24V and +12V of one supply joined by a wire: one finding that names both pins. A supply that gives 24 V DC wired to an infeed of 12 V DC: one finding, as the infeed placed on that supply's wire is refused. The minus of a 24 V and of a 12 V supply on one 0V: none. Two 24 V supplies in parallel: none |
| R22 | A name joins nothing: two infeeds are of one potential where the drawing joins their places, by a wire, a bridge or a pair of interruption points, and supply marks do not pair by name. A conductor that comes in new under a name another potential bears is placed, and is said: S25 under the form's rows before Place, and as the message after the tool's click | L1, N, PE clicked at a strip that nothing joins to the first: three marks, each name now on two potentials, and S25 names L1, N and PE with the place and the page the first come in at |

The signatures the rules name; everything else is the builder's.

```rust
// ew-api, output/editing/supply.rs: in the place of `SupplyPoint` and `Session::supply_point`.
impl Session { pub fn infeed_place(&self, function: Uuid, idx: u16) -> Option<InfeedPlace>; }
impl InfeedPlace { pub fn takes(&self, conductor: &Conductor) -> Result<ComesIn, Differs>; }  // ComesIn::{New, Again}
// ew-derive: the one pair for the name of a conductor.
pub fn conductor_of_name(name: &str) -> Option<(PotentialType, Option<(Dec3, AcDc)>)>;
pub fn name_of_conductor(ptype: &PotentialType, voltage: Option<Dec3>) -> Option<String>;
// ew-schema, CpData: an optional member, absent in every file of today.
pub output: Option<PinOutput>,   // PinOutput { voltage: Dec3, ac_dc: Option<AcDc> }; 0 V is the return
```

**The cause.** The flow already knows of every potential whether a supply reaches it, from where, and through which
protective device. The window had no place that said so, and no thing called "the potential" until a definition record
existed. Five effects followed.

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

1. One form, titled **Incoming supply**, says what comes into the project. It opens from Supply… on the Draw tab,
   from Mark incoming supply… on one or more selected terminals or interruption points, from the link of a Fed from
   row (§14.4) and from the notice and the finding of §14.5.
2. Its fields, in this order: What comes in; Voltage; one row per conductor with Stands at (only where it opened on
   terminals or points, first, since it names the row), Name, Conductor and Voltage; Comes from (location); Device at that location.
   A script gives the rows as `conductors: [{name, conductor?, voltage?}, …]` in this order; a conductor and a voltage
   given empty place the mark without a definition.
3. What comes in offers: Three phase L1, L2, L3, N, PE; Three phase without N; Single phase L, N, PE; 24 V DC: 24V,
   0V; Own names. No title or label says "mains", so that a control voltage from elsewhere is not hidden.
4. Every row is filled before the person types. Voltage starts as the project's supply voltage where the project has
   one of that system (for one phase of a three-phase supply the phase's: 230 V AC of 400 V AC), else 400 V AC for three
   phases, 230 V AC for one and 24 V DC for 24 V DC. Own names that are poles of a direct current without a phase or an
   N beside them (0V alone) start with the voltage a pole states, else as 24 V DC does. It fills the rows of L, L1, L2, L3,
   L+, L− and M whose current it is; the rows of N, PE, PEN and FE stay empty. The row 0V holds the voltage of its
   circuit, 24 V DC. On marks and potentials that stand, Voltage starts as what they hold. A Voltage typed later goes to
   every row whose current it is and that has no voltage of its own (typed in the row, told by its name, or held by the
   mark that stands), also after the field was emptied; the form remembers which rows those are. A voltage no row takes
   is said under the field, once a person typed it and never as the form opens. A name typed later brings its conductor
   and voltage unless the person set them. The row of a potential a person named is not filled by any of this: it shows
   that potential (rule 7).
5. Own names takes the names separated by commas and says so under the field. Each name gets the conductor its word
   says; a name that is no conductor's word leaves Conductor empty.
6. Opened on terminals or points, the rows are their places (§14.1, R2), in the order of the drawing: a level of a
   terminal, or the place a selected point is joined to. A row whose potential nobody named is named by its
   designation where that is a conductor's word. What comes in is then the system whose names the rows have, else Own
   names. Every infeed has a row. Of the places without one, two on one potential give one row, the first in the order of
   the drawing, and none where an infeed of that potential has a row (R7). A conductor more than there are places has a
   row that says "not placed" at Stands at; it gets no mark, and the message after Place names it. A mark pairs
   with no point (R22), so the row of a selected interruption point is judged by what its wire joins and not by what its
   pair on another page brings: that pair ends as the point becomes the mark (`Session::infeed_place` asks the project
   with that point a mark).
7. What a row does follows from what stands at its place (`Session::infeed_place`), and from nothing else.
   - *An infeed stands there.* The row shows that infeed and its potential, and changes both (rule 10).
   - *No infeed stands there and a person named the potential.* The row shows the potential's name, type and voltage.
     Place brings it in here, with the origin of this form, and changes nothing the potential has (R4, R5). Where
     it comes in elsewhere already, S15 says so under the rows. What is typed into the row is judged at Place: another
     name, type or voltage is refused (R6), and the form stays open with the sentence.
   - *No infeed stands there and nobody named the potential.* The row is filled as rule 4 says. Place makes its mark and
     defines the potential. A type or a voltage that the potential has without a definition, by a pin or by the flow, is
     held against the row as R4 says. Where another potential bears the row's name, S25 says so under the rows (R22).
8. Place makes the marks, their origin (`ip.supply_in`), their group and, where a row says more than its potential holds,
   the definition (`potential.define`, or the change of an existing one) in **one** undo step, named Place supply, or
   Change supply where only infeeds that stand change. A new terminal turns its field side to its mark's wire, as it
   does to a wire drawn by hand ([§6.3](08-terminals.md#63-multi-level-and-twin-terminals)), in the same step. Nothing
   is asked after it, so Escape loses nothing. A row that is refused refuses the whole form: nothing is placed.
9. Escape before Place changes nothing. Escape while the marks float on the pointer returns to the form with
   what was typed. The button reads Place where a mark is made and Apply where only infeeds that stand change; the line
   at the form's foot says which.
10. On infeeds that stand, the same form changes their marks' names, their potentials, the location and the device (R10,
    R11). It changes no infeed that stands elsewhere, except that a new name of a potential goes to its other marks that
    bore the old one. Remove the supply mark and Group these supply points stay as they are; removing one infeed of a
    potential leaves the potential and its other infeeds as they are.
11. The form does not write the cover's Supply line: that also states a frequency, which nobody is asked here.

### 14.3 Where the marks stand

1. **Marks that stand free** are a column with the spacing of the terminal row placed last (the user setting
   `terminal_spacing`, three grid steps until one is chosen), so that a strip drawn beside them meets every arrow.
   **At terminals, each mark stands at its own terminal**: two grid steps outside the terminal's free side, joined by a
   wire with at most one corner. The arrow points right and the wire starts at its tip
   ([06](06-commands-connecting.md) §3.5), whatever side the terminal faces.
2. The name stands at the left of its own arrow. Where a name does not fit between two terminals, each mark
   stands two steps farther out than its left neighbour, so no wire crosses another mark or name. At a terminal that
   faces right a mark in its line would point away from it or stand on it: it stands one step above the line, as far
   right as the longest name of the group needs, and its wire turns once under the tip. In a strip drawn as a column the
   next terminal stands in the line of a side that faces up or down: the wire turns after one step, and the mark stands
   two steps to the left.
3. The group's origin ("+Supply / -X0") prints once: of a row, level or in steps, left of the first mark's name; of a
   column under the last mark, as a column of points prints it. Marks more than 30 mm apart, or more than two grid steps
   higher or lower than one another, are no row, and each prints its own: so does the mark of a group that stands on the
   other side of the strip.
4. The free side is the side without a wire; where both are free, the side that faces up or left. A terminal with a wire on
   both sides is refused (§14.7, S5), before anything is placed. A symbol stands for the level it draws: on a block of
   two levels ([§6.3](08-terminals.md#63-multi-level-and-twin-terminals)) each level is an end of its own, with its own
   free side and its own potential, and a block selected by its record is all its levels. One function answers for a
   symbol which clamp is free and at which its potential is read (`PageTables::levels`, `TerminalLevel::free` and
   `reached`), and every reader of a clamp's potential asks it (R14).
5. With terminals or interruption points selected, Supply… is Mark incoming supply… on them. With none selected, or with
   one that has no free side (S5 sends a person here), the marks float as a column, each name beside its arrow. Pointing
   at a terminal's free side shows the marks as rule 1 places them, from that terminal on along its strip (rule 6). The
   ghost is what the click places.
6. **Two conductors never join one potential; one conductor comes in as often as it does.**
   - *Along a strip* the marks take, in their order, the terminals of the strip pointed at: from that terminal on, in the
     line the strip is drawn in, to the right in a row and downwards in a column, each with a free clamp on the side
     pointed at. Two are passed over: a level where an infeed stands (R2), and a terminal joined, by a bridge or a wire,
     to one that this click has given a mark (R7). No terminal is passed over because its potential has a name or comes
     in elsewhere. With fewer terminals than marks the message names the marks left over (R8).
   - *Between the marks of one act:* never two at the two clamps of one level, and never two at terminals joined already
     (R7).
   - *Against what stands,* each mark is judged by `InfeedPlace::takes` (R4): the conductor the potential is comes in
     once more and changes nothing; any other is refused in words, and the click places nothing (R6). The tool and the
     form ask the same function, so neither places what the other refuses.

### 14.4 The potential in Properties: the one place

1. A row of Potentials, and Potential… in the menu of a wire, a junction, a terminal, a pin or an interruption
   point, shows **the potential** in Properties, defined or not. The canvas marks all its wires.
2. Its key rows: **Name**, **Type**, **Voltage**, **Fed from**, **Protected by**. The first three are typed in place.
   A value from elsewhere (a pin's role, the flow, a part) is shown in italics with a chip that names its source.
3. Typing in any of the three defines the potential at the point it was picked at, or changes every definition it
   has, on whatever page each stands. No one is told that a definition already exists. A definition picked by itself
   stands for its potential, in every row of its sheet. Several rows at once are typed only where all are defined. A
   value on show that comes from elsewhere counts as typed when a person confirms it: chosen from the list, typed again,
   or taken with Enter. A field left as it was by Tab or a click writes nothing, and a name the program made is taken
   only where it is typed again. Where one of several rows has no definition the line under Type says so.
   A terminal's potential is read at its wired clamp, on the level its symbol draws; a clamp without a wire shows what the
   clamp joined with it is on. Every place that names the potential at a clamp reads it so (R14): this row, the pin's
   tooltip, the page's description, and the name the Interruption tool and P in the Wire tool propose.
4. Where only a type is typed on a potential without a name, its name is the one the program makes of a conductor
   (§14.6 rule 7): `0V`, `N`, `L1`, and `24V` for L+ on a potential that has 24 V DC, with `-2` where another bears it.
   A type that is no conductor's (Signal) leaves the name it prints: the wire of output Q0.0 is defined as `Q0.0`.
   Where only a voltage is typed, the name is the printed one if a person gave it (a definition or an interruption
   point, steps 1, 2 and 2c); otherwise the field refuses (S6).
5. The Type and Voltage cells of the Potentials table follow rules 2 to 4, by the same function, but a value on show is
   confirmed there only by typing it. Enter in a cell nobody typed in writes nothing, in this table as in every other,
   because Enter is also how a person walks down a column. A refused cell says so in the cell; no card opens above the
   table, so no row moves under the pointer. A name, a cell and an imported table file change every definition of the
   potential too, and an emptied Voltage takes its AC or DC with it however it was emptied.
6. Voltage shows an example under the field while it has the focus: S7 for L1, L2 and L3, else S8.
7. Fed from reads: "+Supply / -X0"; "-101G1, output 24 V DC"; "L1 through -101F1"; or "nothing" with the chip "no
   supply" and the link Mark incoming supply…. A potential that comes in more than once, or has more than one output,
   reads each, in the order of the drawing and separated by commas: "+Supply / -X0, +UPS / -G9" (R13); an origin two
   infeeds share is said once. Its link opens the form on the infeed at the place the potential was picked at, else on
   the first in that order. A device's pin that no wire reaches says so instead ("nothing yet: no wire reaches this
   pin"), without the chip and the link: a supply would not help it. While nothing feeds the potential and a box on it
   has a pin whose part carries L+, L or a phase and does not say what it gives, the row Output voltage stands below ("not given
   at -101G1:+24V") with the link Edit part…: the box may be the source, or a load that waits for its supply. A digital
   output of a PLC card that says nothing has the row too.
8. A wire's Properties keeps its topic Potential, now on every wire, open while the potential has no type or, for a
   conductor other than N, PE, PEN and FE, no voltage. It holds the same rows.
9. A change of a potential that changes the colour or the size of wires says so once, with Undo (S9): the change most
   wires have, and how many others changed. The action is `potential.show {at?, potential?}`. Save in Parts says the
   same, without a potential's name, of a part whose pins carry or give something else, and so does Place of What comes in
   here; where it asks first, The part
   lists each such pin ("+24V · Gives: Not set → 24 V DC").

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
   whose designation is a conductor's word; each has a free side, and of a block it is the levels meant. It goes there from
   any page, a layout or a list too. Without such a terminal the marks float, on a page that takes them.
4. **At the wire.** The Cross-section row of a wire no supply reaches says S2 or S3 in words under the value, with the
   link Mark incoming supply…, which does as rule 3; where no device is unfed it opens the form on the wire's own
   potential. The same for Colour where the potential has no type (S4). The tooltips go.
5. **The check.** EW-POT-023 "No supply" (pack EW-POT, completeness, warning, online and release, scope project) gives one
   finding with the unfed devices as its targets (S10). Its fix opens the form as rule 3 does.
6. EW-CORE-086 reads the voltage a potential has by the flow, names the first three potentials that hold a supply mark
   or a source output, or a PLC output whose part does not say what it gives, carry a wire or a core, are no return and
   have none, and its Show opens the first in Properties (S11). It names no menu path.
7. S10 and S11 name at most a few and count the others ("and 4 more"), and have a singular for one device or potential.

### 14.6 Voltage, type and the coil check

1. **What an output gives is said by its part.** A pin of a part says in Parts what it carries (Carries) and, in the
   column beside it, what it gives (Gives: "24 V DC", "230 V AC", and "0 V" at the return), in the table of a box's pins
   and, for a part drawn as pieces, in the table What the pins carry and give under them ([07](07-place.md)). There a pin
   that says nothing shows in grey what its piece's definition carries. A pin that gives something is an output, and a
   root of the flow, whatever draws the part: its pieces or a box (R17). One function, `output_at`, answers for an output
   its voltage and its AC or DC, and every reader asks it (the potential's attributes, the offer, Fed from). It takes
   the first of:
   - what the part's pin gives;
   - the voltage its name states (`+12V`, `24 V DC`), for a part that says nothing: a supply with several outputs has
     only one Output voltage to fill;
   - the device's Output voltage (`output_voltage`, the device's own value over its part's).

   The channels of an output card are such pins: they carry Signal and give what the card switches (24 V DC). The card is
   no source that waits for a supply by them (§14.5 rule 1).

   A return has the voltage of its circuit, as the row 0V of the form holds it (§14.2 rule 4): that of the outputs beside
   it, else the device's Output voltage, by the steps of [§14.13](#1413-a-voltage-at-an-end). An output is DC where the pin
   carries L+, L− or M and AC where it carries L, L1, L2, L3 or N, else as what it gives says, else as its name says.
   What an output carries is what its part's pin says, else what the definition's pin at its place says (R18): a third
   output at the place of a minus is set to carry L+ and is no 0 V. A potential takes its output's voltage below a
   definition. The value shows in Properties with a chip that names the pin it is read from
   (S21). Parts refuses a pin whose two statements contradict (R20).

   Without a definition the potential shows the voltage of the first output in printed order. Which voltages may stand on
   it, and across a breaker or a contact, is `voltages_meet` (R21, [§14.13](#1413-a-voltage-at-an-end)); what may not is
   EW-POT-001. Returns are never held against each other, so the minus of a 24 V and of a 12 V supply are one 0 V.

   A part made before this rule says nothing and reads as it did: an output is what its definition's pin says, and its
   voltage the name's or the device's. Nothing is written into it until a person types Gives.
2. A definition without a supply does not make its potential fed. It would hide a return nobody wired and give the
   flow a wrong direction; Fed from offers the act instead.
3. EW-FL-009 compares the coil's voltage with that of the **feeding** side only. A pin on a potential of type N, M, L−,
   PE, PEN or FE is a return and is never compared, whatever voltage it states. That list is one (`is_return`), and it
   is the same wherever a voltage is held against another: a conductor that comes in (R4) and two outputs (rule 1).
4. The feeding side's voltage is the one the flow brings, so a coil behind a contact or a breaker is judged.
5. The voltage of L, L+, a signal or a potential without a type must equal the coil's. The voltage of L1, L2 and L3 is
   by convention between the phases: a coil from a phase to a return fits V or V/√3, a coil between two phases V or
   V·√3, within 5 %. Both are accepted since people type either, so a 400 V coil from L1 (400 V) to N is not reported.
6. AC against DC stays a mismatch where both name one. The sentence speaks of a coil, not of a valve (S12).
7. **One naming.** Two functions of `ew-derive` hold every word of it (R15): `conductor_of_name` reads a name, capitals
   and spaces aside, by its part before a dash (`L1-EXT` is `L1`, and `24V-2` is `24V`); `name_of_conductor` makes the
   name of a type and a voltage. Every name the second makes, the first reads as the type it was made of. A voltage is a
   conductor's where nothing or digits follow the V and no minus stands before it (`24V1` and `0V1` are read, `-24V` and
   `24V/102S2:14` are not). An earth's word before a conductor's name (`PE-0VDC`, `PE-N`) names what runs between the
   two and says nothing. A voltage with a V alone, without AC, DC or a sign, is direct current up to and including
   60 V and a phase's alternating current above it (`48V` is L+, `230V` is L).

   | Type | The name made, with a voltage | without one | Names read as it |
   |---|---|---|---|
   | L+ | `<n>V` up to 60 V, `<n>VDC` above: `24V`, `110VDC` | `L+` | `L+`, `<n>V` up to 60 V, `+<n>V`, `<n>VDC` |
   | L | `<n>VAC`: `24VAC`, `230VAC` | `L` | `L`, `<n>VAC`, `<n>V` above 60 V |
   | M | `0V` | `0V` | `M`, `0V`, `0VDC`, a 0 V not said to be AC |
   | L− | `L-` | `L-` | `L-` |
   | L1, L2, L3, N, PE, PEN, FE | the type's word | the same | the type's word |
   | signal, none | no name | no name | every other name |

   The program makes a name in two places only, and by this table in both (R16): the new potential of an offer
   ([§3.5](08-connectivity-wires.md#35-names-and-aliases)), and a type typed alone on a potential without a name (§14.4
   rule 4). The voltage is the one the potential has, by whatever source. `-2`, `-3` follow where another potential
   bears the name (`free_name`). The names of the form's systems (§14.2 rule 3) are the person's choice of a system and
   stay as they are listed there. A name that stands is never made again: a potential named `L+` keeps that name when it
   gets a voltage, and a project that holds `L+` shows `L+`. Its next supply of that type and voltage is offered that
   name, since the project's one potential of a type gives the name before a new one is made (§3.5).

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
| S9, Save in Parts | { n } wires changed from { old } to { new }. | { n } draden zijn van { old } naar { new } gegaan. |
| S10 | No supply reaches { devices }. Their ratings size no wire and the voltage there is not judged. Say what comes in with Mark incoming supply… at the terminals that feed them. | Geen voeding bereikt { devices }. Hun nominale stroom bepaalt geen draaddoorsnede en de spanning daar wordt niet beoordeeld. Geef op wat er binnenkomt met Binnenkomende voeding markeren… op de klemmen die ze voeden. |
| S11 | { potentials } have no voltage, so the check does not judge the project for { rules }. Type it at Voltage in the potential's Properties. | { potentials } hebben geen spanning, dus de controle beoordeelt het project niet op { rules }. Vul die in bij Spanning in de Eigenschappen van de potentiaal. |
| S12 | { device }: the coil is for { voltage }, but { feeds } feeds it. / … feed it. | { device }: de spoel is voor { voltage }, maar { feeds } voedt hem. / … voeden hem. |
| S13 | Separate the names with commas: L1, N, PE. | Scheid de namen met komma's: L1, N, PE. |
| S14 | "{ text }" is not a voltage. Type a number and V, such as 24 V DC. | "{ text }" is geen spanning. Typ een getal en V, zoals 24 V DC. |
| S15 | { name } already comes in at { place } on page { page }, from { origin }. Place brings it in here as well, from the origin below; the potential stays as it is. | { name } komt al binnen bij { place } op pagina { page }, uit { origin }. Plaatsen laat hem ook hier binnenkomen, met de herkomst hieronder; de potentiaal blijft zoals hij is. |
| S16 | { new } would come in at { place }, which is on { there }: two potentials would be joined. Bring { new } in at a terminal that is not on { there }; if it is the same conductor, name it { there }. | { new } zou binnenkomen bij { place }, en die zit op { there }: twee potentialen zouden worden verbonden. Laat { new } binnenkomen bij een klem die niet op { there } zit; is het dezelfde geleider, noem hem dan { there }. |
| S17 | { new } comes in as { kind }, but { there } at { place } is { kind_there }: two conductors would be joined. Bring { new } in at another terminal, or choose the conductor it really is. | { new } komt binnen als { kind }, maar { there } bij { place } is { kind_there }: twee geleiders zouden worden verbonden. Laat { new } bij een andere klem binnenkomen, of kies de geleider die het werkelijk is. |
| S18 | { new } comes in with { volts }, but { there } at { place } has { volts_there }: one conductor cannot carry two voltages. Bring { new } in at another terminal, or type the voltage it really has. | { new } komt binnen met { volts }, maar { there } bij { place } heeft { volts_there }: één geleider kan geen twee spanningen voeren. Laat { new } bij een andere klem binnenkomen, of typ de spanning die hij werkelijk heeft. |
| S19 | { new } cannot come in at { place }: { there } comes in there already. Point at another terminal, or select that mark and choose Supply… to change it. | { new } kan niet binnenkomen bij { place }: daar komt { there } al binnen. Wijs een andere klem aan, of selecteer die markering en kies Voeding… om hem te wijzigen. |
| S20 | { names } already comes in elsewhere and now comes in here too, with its own origin. The potential is unchanged. / { names } already come in elsewhere and now come in here too, with their own origin. Their potentials are unchanged. | { names } komt elders al binnen en komt nu ook hier binnen, met een eigen herkomst. De potentiaal is niet gewijzigd. / { names } komen elders al binnen en komen nu ook hier binnen, met een eigen herkomst. De potentialen zijn niet gewijzigd. |
| S21 | what output { pin } of { device } gives | wat uitgang { pin } van { device } levert |
| S22 | The voltage the pin gives, such as 24 V DC; 0 V at the return. A pin that gives one feeds its wires. Leave it empty at every other pin. | De spanning die de pin levert, zoals 24 V DC; 0 V bij de retour. Een pin die er een levert, voedt zijn draden. Laat het leeg bij elke andere pin. |
| S23 | { pin } carries { kind }, a return, so it gives 0 V. Type 0 V, or set Carries to the conductor it is. | { pin } voert { kind }, een retour, en levert dus 0 V. Typ 0 V, of zet Voert op de geleider die het is. |
| S24 | { pin } carries { kind }, which is { current }, but { text } was typed. Type the voltage as { current }, or set Carries to the conductor it is. | { pin } voert { kind }, en dat is { current }, maar er is { text } getypt. Typ de spanning als { current }, of zet Voert op de geleider die het is. |
| S25 | Another potential is named { names } already (at { place }, page { page }) and nothing joins it to this place: as drawn they are two potentials of one name. If it is one conductor, join them with an interruption point on each page; if not, give this one its own name. / Other potentials are named { names } already (the first at { place }, page { page }) and nothing joins them to these places: as drawn each name has two potentials. If they are the same conductors, join them with interruption points on each page; if not, give these their own names. | Een andere potentiaal heet al { names } (bij { place }, pagina { page }) en niets verbindt hem met deze plek: zoals getekend zijn het twee potentialen met één naam. Is het één geleider, verbind ze dan met een onderbrekingspunt op elke pagina; zo niet, geef deze dan een eigen naam. / Andere potentialen heten al { names } (de eerste bij { place }, pagina { page }) en niets verbindt ze met deze plekken: zoals getekend heeft elke naam twee potentialen. Zijn het dezelfde geleiders, verbind ze dan met onderbrekingspunten op elke pagina; zo niet, geef deze dan eigen namen. |

How the new sentences fill their places:

- A place is named by the number the page prints at it: `-X1021:PE`, and on a block the level's own (`-X1:2`), without
  the clamp's letter. A conductor and a potential are named by their names; a potential nobody named by its printed name.
  A type is said in the word its list shows (`L1`, `PE`, `M`) and a voltage as the form shows it (`24 V DC`). No sentence
  holds an identifier or a key.
- S15 leaves out ", from { origin }" where the infeed has no origin, and "at { place }" where its mark joins nothing.
  Where the potential comes in at more places than one, it names the first in the order of the drawing and ends its
  first sentence with "and at { n } more places" / "en op nog { n } plekken". It has one line per row it speaks of.
- S19 takes the place of the sentence of `notice-supply-other-mark`, whose key stays: that key said "comes in on that
  potential already" of any mark on the potential, and now speaks of an infeed at the very place alone.
- S16 to S18 are one refusal each. Where more than one row is refused, the form shows the first in the order of the
  rows. The sentence names its conductor and its place, so it stands as it is, in the words the tool says it in.
- S21 is the chip of a Voltage that an output's pin or name gives. The chip of the device's Output voltage stays ("the
  output voltage of { device }").
- S22 is the line of Gives in Parts. S23 and S24 stand on the line of On the schematic, with the mark in the cell; the
  voltage stays as it was typed, Save refuses it, and it is judged again when the pin carries another conductor.

Words: Incoming supply / Binnenkomende voeding; Placed at / Geplaatst bij; Fed from / Gevoed uit; nothing / niets; Potential… /
Potentiaal…; No supply / Geen voeding; Gives / Levert.

**What prints.** The marks print as interruption points do, with the origin once per group; two infeeds of one
potential are two marks, each with its own origin, and a terminal's row of the terminal diagram prints the origin of the
infeed at that terminal, never that of another. The wire list, the potential overview and the cover's colour table keep
their columns, and a potential is one row of the overview however often it comes in. The size and colour of a wire
change only where a supply or a voltage now reaches it. The notice, S15 and S25 never print.

**The file.** No new version. Marks, origins, groups and definitions are the records of today, and Fed from is derived.
One member is new: a part's pin may say what it gives (`CpData.output`), optional, without a default written and without
effect on any other record ([ADR-0011](../adr/0011-format-versioning-and-migration.md), an optional member). A project of an older
version opens as it is, and what changes for it is named in §14.12.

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
| "A second mark is never placed on a potential", and the refusal of any mark where the potential comes in already | R1, R4 to R6: the same conductor comes in again, another is refused |
| The mark a potential "has": `SupplyPoint.mark` and the first mark that `Session::supply_point` picked | `Session::infeed_place`: the infeed of a place, and the others by their places (R3) |
| The run along a strip that passed over every terminal whose potential a mark of the page was on | §14.3 rule 6 |
| A form that changed, and showed the origin of, a mark standing elsewhere on the potential | R10 |
| The type's own word as the name of a new potential that has a voltage (`L+` on 24 V DC), and the lists beside `conductor_of_name` that made or read a name: `new_name`, `word_type`, and the name written out in the offer. `said_type` stays and asks the pair | §14.6 rule 7 |
| A voltage that only the name of an output could say, and an output that only a symbol's pin could be | §14.6 rule 1 |
| A clamp's potential worked out by its reader: `potential_at` and `potential_of_end` of the Interruption tool | R14 |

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

**What a second supply on one potential is.** *A, refused:* one mark per potential is simple to say, but a protective
earth, a 0 V and a neutral are common to several supplies by their nature, so the second supply of a cabinet could not
be placed at all. *B, placed without a question:* every conductor may land anywhere, and a 24V on the terminal of PE is
found by the check afterwards, or by nobody. *C, the same conductor comes in again and another is refused:* asks one
question of each mark (R4) and answers it before anything is placed. **C.**

**Who says what an output gives.** *A, its name and its place:* nothing new is stored, and a part named `+12V` works
unasked. But the name of a pin is the maker's print and not a statement: `+V1`, `OUT`, `L'` and `2U1` say nothing, a
UPS's output is no voltage in its name, a third output at the place of a minus reads as a 0 V, and a part drawn as a box
cannot be a source at all. *B, the part's pin says it:* one optional member and one column in Parts beside Carries, in
the place where a person already says what each pin is; a part that says nothing reads by A, so nothing made before
changes. **B**, with A as what a silent part gets.

**Whether a return's voltage is held against another.** *A, like every voltage:* a common 0 V of a 24 V and a 12 V
supply would be refused, though it is one conductor. *B, never:* a return has no voltage of its own (rule 3 of §14.6).
**B.**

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
| Wires silently 0.75 mm² black; a named L1 still "no supply"; no Mark incoming supply… on a terminal | §14.5; §14.4 rule 7; §14.2 rule 1 |
| Marks as a stack with scattered names beside terminals in a row | §14.3 |
| "Change that definition instead", without saying where | §14.4 rule 3 |
| A 0V wire that turned from white to blue without a word | §14.4 rule 9; §14.6 rule 1 |
| A menu path in a message that is not on the Draw tab | S11 |
| A Voltage field without an example; "one per conductor" without the comma | S7, S8, S13 |
| The check sends to Potentials, whose row has no voltage and whose table refuses | §14.4 rules 1, 4 and 5; §14.2 rule 8 |
| 24 V DC hidden under "Supply from the mains" | §14.2 rule 3 |
| A form at the top right, far from the wire | §14.4 (the form is gone; Properties has its fixed place) |
| A second supply with the common PE refused: "the supply PE comes in on that potential already" | R1, R4, R5 |
| "No free terminal" for PE on one page, with a free clamp at the PE terminal | §14.3 rule 6, R8 |
| The form gave the first infeed's mark the origin of the second supply, unsaid | R10, S15 |
| The Interruption tool proposes "IP" at the bare clamp of a terminal that has 24V | R14 |
| Type L+ in Properties names a potential L+ beside one named 24V | §14.6 rule 7, R16 |
| A third output at the place of a minus reads 5 V DC and type M | R18, §14.6 rule 1 |
| A supply or a UPS of one's own drawn as a box feeds nothing | R17 |
| "No free terminal" on a strip drawn as a column | R8 |
| The form opens with "No conductor below takes this voltage" | §14.2 rule 4 |

**Not answered here.** The colours a profile gives, and a default size other than 0.75 mm², stay the profile's. A voltage drop, a
short-circuit current and a check of the supply's own rating are no part of this section. A supply shared by several projects stays an
interruption point with an origin. An imported project gets the notice and the finding, and no supply is guessed for it.
Which clamps of a part are one point (two equal outputs named `24V` and `24V'`) stays with the names of the definition.
The cells Type and Voltage of the Potentials table and of the potential overview show what flows to the potential, as
its Properties do: behind a breaker or a contact those of the supply. Such a cell is a value from elsewhere (§14.4
rule 3). A potential that comes in twice under one name without being joined has no finding of the check: S25 says it
as it is placed. Two voltages with two devices in a row between them are not held against each other (§14.13).

### 14.12 At the edges

| The edge | What happens |
|---|---|
| An infeed on another page, through an interruption point | The pair of points makes one potential of both pages, so the conductor comes in **again**: the form names the first infeed with its page (S15), Place adds a mark with its own origin, and the definition is untouched. Where the point on this page has no partner yet, the two are two potentials: the conductor comes in new and S25 says that the name is borne already |
| Two infeeds on one strip | Each at its own terminal. Of one potential (terminals bridged, or a common conductor) only where the conductor is the same; the second click starts at any terminal, and a level that has its infeed is passed over, never the whole strip |
| Two infeeds on two strips | As on two pages: one potential where the drawing joins them, else two potentials, said by S25 where they bear one name |
| A bridge | Bridged terminals are one potential. One act gives them one mark, at the first with a free clamp (R7). A later act may bring the same conductor in at another of them (R1); another conductor is refused there (S16 to S18) |
| A block of two or three levels | Each level is a place of its own, with its own free clamp, its own potential and at most one infeed. A block selected by its record gives a row per level. An infeed at one level says nothing of the others. A level wired at both clamps takes no infeed (S5) |
| A mark that joins nothing | It is an infeed without a place. R2 and R4 to R6 hold for it from the moment its wire joins a point, and S15 names its page alone |
| A mark made of a selected interruption point | Its place is what its wire joins. R2 and R4 to R6 hold for it as for a new mark; its pair on another page ends with it, so what that pair brought is not held against it (§14.2 rule 6) |
| Undo | Place is one step: the marks, their symbols and wires, the origin, the group, the definitions it made and the terminals it turned. Undo takes all of it back, and the origin it made with them; Redo gives the same marks again. An infeed that came in again leaves the potential as it was at both |
| Remove the supply mark | Takes one infeed away. The potential keeps its definition and its other infeeds; where it was the last, the potential is unfed and §14.5 speaks |
| The Potentials table | A potential is one row however often it comes in; its members count every mark. The row's Properties read every origin at Fed from. Two potentials of one name are two rows |
| The PDF | Each mark prints at its place with its origin, once per group. The terminal diagram prints at a terminal the origin of the infeed at that terminal. The potential overview has one row per potential. Nothing of S15, S20 or S25 prints |
| A source and a supply that comes in on one potential | A local 24 V supply beside 24 V from another cabinet: one potential with an output and an infeed. Fed from reads both. Two voltages that may not meet (§14.13) are refused when the mark is placed last (R4) and are EW-POT-001 when the wire is drawn last |

**A project that stands.** Nothing is written into a project as it opens, and no name, type, voltage, colour or
cross-section changes by these rules alone. What reads differently is said where it shows:

| What stands | What it shows now | Where it is said |
|---|---|---|
| A potential named `L+`, `L` or by any other name | The same name. Its next supply of that type and voltage is offered that name | The offer's card |
| Two marks on one potential, drawn before | Two infeeds, each with its origin, as they printed before | Fed from |
| A potential without a type whose name reads as a conductor (`24V`, `L1-EXT`, `PE-1`) | It is offered its type, with the voltage and AC or DC its name states, and counts as the project's potential of that type for an offer and for a cable's PE core. Nothing is set until a person accepts | The card; the cable form |
| A supply whose outputs are `+24V` and `+12V`, with one Output voltage | Each output's potential has the voltage of its name, and its return the higher, where a project made before read the device's one Output voltage at all of them | The chip at Voltage (S21); EW-FL-009 where a coil no longer fits; the release notes |
| Two outputs of different voltage joined by a wire | The voltage of the first, as before, and now a finding | EW-POT-001 |
| Two voltages stated on the two sides of a breaker or a contact | Each its own, as before, and now a finding | EW-POT-001 |
| A part of one's own without Gives | As before. It says more once a person types Gives | Parts |
| The form opened where the potential comes in elsewhere | It adds an infeed here and changes no mark elsewhere | S15 before Place |
| An output on a potential whose definition states another voltage | The definition's voltage, as before, and now a finding | EW-POT-001 |

### 14.13 A voltage at an end

Two questions, one function each. "Today" in the tables is the program before this section was built.

**1. Which voltage and kind does an end in a supply's circuit have?** `output_at` answers for an output; every other end
has what its wire brings. An output that is no return stays as R19 says. A return (it gives 0 V, or carries N, M or L−)
whose own name states a voltage has that one. Any other return takes the first of these steps that gives a voltage:

1. **The outputs beside it.** Of the device's outputs that are no return, each with its own answer of `output_at`, those of
   the other current than the return's are left out; the highest voltage of the rest counts, since the return is
   sized and coloured for the most it carries. A return that says neither AC nor DC takes the current of that output; where
   the outputs are then of both, this step gives nothing. Where the outputs differ in voltage and the device has a second
   return that is not DC, as a transformer with two windings has, nothing says which output a return belongs to: its
   voltage is unknown, and no later step is taken. On DC the highest still counts there, since the wire is the same.
2. **The device's Output voltage.**
3. **The names beside it, for a return that carries M or L− alone:** the highest voltage stated by the name of a pin that
   carries L+. A name does not say whether its pin is an input. On DC that changes no wire up to 120 V; on AC it would
   make a 24 V return a 230 V one, so N gets nothing here.

A pin that is no output never counts in steps 1 and 2. Else the voltage is **unknown**: the row Voltage is empty, no
finding speaks of the return, and its wire takes what its type alone gives. It is said where a person can mend it:
EW-CORE-086 names the wired outputs without a voltage (S11), and a wire without a type says S4. The voltage of a
winding's return is typed at its potential in Properties.

| Case | Properties at the return | Its wire, in the profiles of the starter content | Finding |
|---|---|---|---|
| 230/24 V AC transformer: 230V, 0V in; 24V gives 24 V AC, 0V' gives 0 V and carries N | 24 V AC (today 230 V AC) | BU 0.75 (today 1.5) | none |
| Transformer with two windings: 24V gives 24 V AC, 230V' gives 230 V AC, 0V1 and 0V2 give 0 V and carry N; with or without an Output voltage | unknown at both | BU 1.5, as every N without a voltage | none |
| The same with two windings of 24 V AC | 24 V AC at both | BU 0.75 | none |
| Outputs of 24 and 230 V AC on one return | 230 V AC | BU 1.5 | none |
| 48/24 V DC converter: +48V, -48V in; +24V gives 24 V DC, 0V gives 0 V and carries M | 24 V DC (today 48 V DC) | WH 0.75 | none |
| 24 V DC supply, Carries empty at 0V, 230V and N in | 24 V DC, no type (today 230 V AC) | BK 0.75 (today 1.5), with S4 | none |
| Outputs of 24, 12 and 5 V DC on one COM | 24 V DC | WH 0.75 | none |
| UPS: L' gives 230 V AC, +24V gives 24 V DC, Output voltage 24 V; N' and 0V give 0 V | N' 230 V AC (today 24 V AC), 0V 24 V DC | N' BU 1.5 (today 0.75), 0V WH 0.75 | none |
| The same without an Output voltage, Carries empty at 0V | unknown, no type | BK 0.75, with S4 | none |
| Outputs give 24 V DC, 48 V typed as Output voltage | 24 V DC, as its outputs (today 48 V DC) | WH 0.75 | none |
| +24V and +12V carry L+ and give nothing, only 0V gives 0 V (step 3) | 24 V DC | WH 0.75 | none |
| The same with +48V in and +24V out | 48 V DC: its only wrong number, gone once +24V says what it gives | WH 0.75, the right wire | none |
| The transformer with Gives at 0V' alone | unknown | BU 1.5, as every N without a voltage | none |
| No voltage stated anywhere; the 0V carries M | unknown | BU 0.75, the default of M | EW-CORE-086, for the outputs |
| Own part with pin names alone, drawn as a box | it has no output: no voltage, no type | BK 0.75, with S3 and S4 | none |
| The same drawn as a power supply's piece: +24V, 0V | 24 V DC | WH 0.75 | none |
| A supply behind a breaker, or a breaker behind it | as without the breaker | as without it | none |
| Two 24 V supplies in parallel, their 0V joined | 24 V DC | WH 0.75 | none |

**2. May these two voltages meet at this point?** `voltages_meet(a, b)`, beside `role_compatible`, which answers for types.
Each side is a type, a voltage and AC or DC, any of them not known; a side without a type of its own has its potential's.
The answer does not depend on the order of the two. The first that fits decides:

1. A side is a return (`is_return`, or an output that gives 0 V): yes.
2. One says AC and the other DC: no.
3. A side states no voltage, or both state the same: yes.
4. The higher is that of L1, L2 or L3, and is √3 times the lower within 5 %: yes, one system, as the coil check reads it.
5. Else no.

It is asked at two places, of voltages **stated** there: by a definition or an output, never one the flow brought.
**On one potential:** each definition and output against the one that applies. **Across one device that passes a potential
on** (breaker, fuse, contact, disconnect terminal): the voltages of its two sides, as `FlowBfs` holds their types. A conductor
that comes in is held against the same: what is stated on the potential of its place, else what is stated on the other side
of each device at that place. So a wire drawn afterwards is EW-POT-001 where the infeed placed afterwards is S18.

| Case | Infeed placed last | Wire drawn last |
|---|---|---|
| 24 V DC supply and 12 V DC infeed at one terminal, over a bridge, or over two pages by interruption points | S18 | EW-POT-001 |
| The same with one breaker, fuse or contact between | S18 | EW-POT-001, naming the device (today silent) |
| The same with two devices in a row between | placed (today S18) | none |
| 24 V and 12 V at the two throws of a changeover contact, a lamp at its common pin | placed (today S18) | none |
| L 230 V AC and L1 400 V AC on the two sides of a breaker, wired or at its free pin | placed (today S18) | none |
| L1 230 V AC and L1 400 V AC on one potential | comes in again; the potential keeps its voltage (today S18) | none (today EW-POT-001) |
| L 400 V AC with L1 230 V AC, or L 110 V AC with L1 400 V AC, across a breaker | S18 | EW-POT-001 (today silent) |
| 24 V AC onto 24 V DC, at one terminal or across one device | S18 | EW-POT-001 |
| 24 V that says neither AC nor DC onto 24 V DC | placed | none |
| 0V of 24 V DC and 0V of 12 V DC | comes in again | none (today EW-POT-001 where both are defined) |
| Two 24 V DC supplies | placed | none |

A device whose types do not meet gets the finding for the types alone. For voltages the same sentence reads "-F1 carries
24 V DC through to 12 V DC: …", and its end becomes, for both, "Correct the side that is wrong, or put a power supply or a
transformer between them." / "Verbeter de kant die niet klopt, of zet er een voeding of een transformator tussen." At a free
pin S17 and S18 name as { there } the potential on the other side of the device. The coil check and the offer
ask other questions (what a coil takes, which name fits) and stay.

**For the builder.** Question 1: `output_at` stays; `circuit_voltage`, its private step, asks the outputs alone, and other pins in step 3 only.
Question 2: `voltages_meet` is new; the comparisons of voltage and of AC with DC in `InfeedPlace::takes`, `def_attr` and
`output_attrs` go. `is_near` moves from the coil check to `ew-derive` for both. Each row of the two tables is a test's case.

**Decided.** (1) Two voltages are held against each other across one device, as the check holds types, not along a
chain of them: a fault behind two devices is silent in both orders. (2) A contact counts as a breaker does: an electrician
expects two supplies joined by a closing contact to be a fault, and a changeover stays silent since its common pin states
nothing. (3) A return follows its outputs before the device's Output voltage: the two poles of one circuit read alike.
