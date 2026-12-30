# Connections, terminals and cables: wire numbering, cables and checks

A chapter of [Connections, terminals and cables](08-connections-terminals-cables.md), whose table says where each section lives.

---

## 5. Wire numbering

A wire's number is given once and stays. It belongs to the wire as a tag belongs to a device: nothing that is drawn,
moved or deleted elsewhere changes it, a new wire takes the next free number of its page, and one command, Renumber
wires, puts a page's numbers back in drawing order when a person asks for that. The markers in a built cabinet carry
these numbers, so a number that moved under a later edit would make the drawing wrong against the cabinet.

### 5.1 Where the number lives

`Connection.number` (`NumberSpec`, `crates/ew-schema/src/connect.rs`) of the wire's **carrier connection** holds the
number, in one of two forms. Every other constituent of the wire holds none and prints the wire's number.

| Stored | What it is | What it prints |
|---|---|---|
| `{"assigned": {"counter": n}}` | the number the program gave the wire (§5.3) | `<page>.<n>`: the folio label of the wire's page, a point, the counter |
| `{"frozen": "<text>"}` | a number of one's own: typed in Properties or brought by an import (§5.5) | the text as written |

- **The wire's page** is the page of its From end (§3.8); for a wire drawn on one page that is its page. The page is
  not stored with the number, because the drawing says it: a page that gets another number takes the numbers of its
  wires with it (§5.3).
- **A counter is held once on its page.** No two wires of one page hold the same counter, and no wire holds the counter
  of a number of one's own that prints in the page's form.
- **Without a number:** a cable's core, which its cable and core name; a bridge (§6.5); a wire that no page draws.
- **The carrier.** An edit can change which connection carries a wire (a junction's order, a redrawn leg of an
  interruption point). The number goes with the wire, not with the connection: §5.3 says how a wire is known again
  after an edit. Records keyed by the wire's ID (`Bond.via`) are rewritten in the same transaction.
- A fluid line holds its line tag in the same member, kept by its own rule ([11](11-fluid-power.md) §4.2).

### 5.2 What a wire prints

The project has one of two schemes, a drawing setting apart ([03](03-domain-model.md) §5.1):

- **Each wire its own number**, the default: §5.1's table.
- **By potential** (`drawing.wire_numbering: per_potential`; Draw ▸ Connect ▸ Wire numbers ▸ Number by potential).
  A drawing specification may ask for wire codes by potential: one code per potential (0 V DC `D01`, 24 V DC `D02`),
  a circuit number in front where a set has several circuits (`6A03`), every wire carrying its potential's code. Under
  this scheme every wire prints the name of its potential by steps 1, 2, 2b and 2c of §3.5 (a definition's name, an
  interruption point's, a supply's), exactly as written; a PLC channel's address (step 2a) is printed on no wire. *What it is:* the person names the potentials as the
  specification codes them, circuit number included, and every wire of the potential prints that code; a number of
  one's own still prints in place of the code; two potentials of one name are one. *What it is not:* it does not make
  the codes nor the circuit number, which the model does not have; it gives no code to a potential named only by its
  fallback `(<tag>:<cp>)` (the wire prints none: name the potential), to a protective earth (type PE or PEN: its colour
  names it) nor to a bond wire, which joins two potentials. The counters of §5.1 stay stored underneath and print
  again when the scheme is switched back.

**The drawing order** (FR-NUM-028) is the order in which Renumber wires gives numbers (§5.4) and in which a project of
an earlier version is read (§5.7). It never decides a number at any other moment. It is: the page of the wire's From
end, then the From end's cell (column, then row), then the To end's page and cell (the page first, then column, then
row), then, among wires equal in all of these, the From end's CP label, the To end's CP label (natural order, as
`cp_label` prints them) and the first route vertex of the From end's constituent read from the From end (y, then x; a
wire without one after those with one), and the wire ID only for wires equal in all of them. The cell of an end is the
cell of the CP's drawn point on the page of the constituent that ends there, a terminal in a strip segment included
(§6.7).

**The order of the wires** in the wire list, in the Connections table and wherever one wire of several is taken first
(the number a shared stretch prints, [03](03-domain-model.md) §5.1) is the page of the From end, then the number in
natural order; a wire without a number (a cable's core) stands after the numbered wires of its page, in the drawing
order. After Renumber wires the two orders are the same.

**One number, one wire.** One printed number on two wires, or under the scheme by potential on two potentials, is
EW-POT-015 (error). The commands keep it from happening (§5.3, §5.5); a file or an import can hold it.

**On the page.** Whether the pages print the numbers is the drawing setting `wire_numbers`, and where a number stands
on its wire is the page view's rule (both in [03](03-domain-model.md) §5.1), in the text style `wire.number`.

### 5.3 When a number is given, and what keeps it

The normaliser `wire_numbering` ([06](06-schematic-editor.md) §3.2) runs in every transaction that changes the wiring.
It compares the wires before the command with the wires after it (`ew_derive::wire_changes`, as the normaliser of a
wire's own values does, [13](13-manufacturing-outputs.md) §2.3), so the rule below holds whatever the command was: the
Wire tool, a wire made on placing or on a move, a paste, a macro, an import, a script.

| What happens | The wire's number |
|---|---|
| A wire is made: drawn, made on placing or on a move, pasted, duplicated, brought by a macro, or made of wires drawn since (a page link) | Between the same two pins (function and name, then index) on the same page as a gone wire of the last release (`ReleaseRecord.wires`) whose number nobody holds: that number back, typed ones included (`released_number`). Else the **next free number** (`next_counter`), one above the highest in use or in that release; gaps stay open |
| Its route is edited, the symbols at its ends are moved on the page, the page is routed anew | Stays |
| One end is put on another pin | Stays: it is the same wire, ended elsewhere |
| A terminal's sides are swapped, or a part is chosen or corrected whose pins stand in another order: wires exchange clamps | Stays, each wire its own |
| A wire is drawn onto it (a junction), or a junction's order is changed | A wire that still joins the same two pins keeps its number; otherwise, as for a cut, the wire that now holds its From end keeps it and the others are new |
| It is cut in two by a device placed on it | The part that keeps the wire's From end keeps the number ([06](06-schematic-editor.md) §5.3); the other part is a new wire |
| Two wires become one: the device between them is deleted, a junction dissolves | A number of one's own if one of the two has one, else the lower of the two numbers; the other number is free |
| It comes to another page: Move to page, cut and paste, a copied page, a change of the page of its From end | Its released number if it matches a gone wire there; else its counter if free and not in that release; else `next_counter`. A wire that stayed never changes |
| Its page gets another number | The counter stays and the printed number follows the page (`102.9` becomes `103.9`), as a device's tag does; the renumber's preview counts and lists the wire and tube numbers that change with the page |
| It is deleted | Free before a release if highest; after a release, its counter stays reserved until redrawn between the same pins |

"In use" counts what prints (`102.20` on page 102 holds 20, so next is `102.21`); `next_counter` also counts the last
release's counters (`ReleaseRecord.wires`). In the sample, two wires from -102E1 to a second lamp take 102.10 and
102.11; 102.8 and 102.9 stay.

### 5.4 Renumber wires

`numbering.renumber_wires {scope, include_frozen}` gives the wires of its scope the counters 1, 2, 3 … of each page in
the drawing order (§5.2), closing every gap. It is the one thing that changes a number a wire has.

- **Scope:** the selected wires, the pages named, or the project. Counters that wires outside the scope hold on a page
  are kept clear of.
- **Numbers of one's own** are left as they are, their counters kept clear of, unless `include_frozen` is set: then
  they are numbered with the others and are the program's from then on.
- **In the window** it is `wires.renumber`: Draw ▸ Connect ▸ Wire numbers ▸ Renumber wires…, Renumber these wires… in
  the menu of selected wires, Renumber this page's wires… in an empty spot's, and the Wire number row's menu in
  Properties. It opens the bulk preview card at once ([16](16-ux-ui.md) §7.6), on the selected wires where wires are
  selected, else on the page on show. The scope (The selected wires, This page, The whole project) and the tick Also
  the numbers typed by hand are controls of the card, and changing one plans the card anew. The card lists every wire
  whose number changes, the old number, the new one and the wire's two ends, in the order of the new numbers, then the
  pages; its summary counts the wire numbers that change and those that stay, the rows of the wire list that change with
  them and the wire markers in the cabinet (the sleeves, [13](13-markers-labels.md) §5.1) that change: with the
  default marking by destination a renumber changes none, and the summary says "no wire marker in the cabinet
  changes", not "0 wire markers". Apply is one undo step and says what it did in a toast with Undo ("Renumbered 5
  wires."; Renumber devices the same: "Renumbered 5 devices.").
- **After a release.** Nothing is refused. Where the project has a released revision behind it, the card says in one
  line that the revision was released with these numbers, that the markers in a built cabinet carry them, and that
  the rework list names every wire to mark anew ([13](13-manufacturing-outputs.md) §3.5).
- **Under the scheme by potential** the stored counters are renumbered all the same, and the card says that the pages
  print the potentials' codes.
- Running it a second time changes nothing.

### 5.5 A number of one's own

- **Typed.** Properties' Wire number row and the Connections table's Number cell take a number typed over the one
  that stands there. A text in the page's form whose counter no live wire holds (`102.20`, released ones included) is
  that counter. Any other text (`6A03`, `W12`) is the wire's own. An empty entry takes `next_counter`. Refused in
  words: a non-identifier (tab, line break), and a number another wire prints, naming `next_counter`.
- **It stays** through every edit, through a renumbered page and through Renumber wires, unless that command is
  asked to take it.
- **Imported.** A QET `num` and a number of an EPLAN connection list import as numbers of their own (FR-IMP-012); a
  wire the file gives no number takes the next free one of its page.
- The numbering report lists the numbers of their own with their wires' ends (FR-REP-022).

### 5.6 What a person sees

- **Properties** has one Wire number row. A number the program gave is a plain value, with no chip, and can be typed
  over; a number of one's own carries the chip `frozen`; under the scheme by potential the row shows the potential's
  code with the chip `derived`. Under the row one line says what the person may not know at that moment: that the
  number stays and Renumber wires… tidies; that a typed number stays through Renumber wires too; or, while the pages
  print no numbers, that it is not shown on the pages, with Show wire numbers beside it ([03](03-domain-model.md)
  §5.1).
- **The Connections table's** Number column is a stored value: upright where a derived column is italic
  ([16](16-ux-ui.md) §7.1).
- **The page** marks nothing: every number is kept, so no wire carries a badge for it.
- **The wire list** is in the order of the wires (§5.2), so a number is found where a reader looks for it, also after
  wires were added.

### 5.7 A project of an earlier version

Until 0.4.0 a wire stored no counter and printed its place in the drawing order. When such a project is opened, the
session numbers it once, before anything is shown (`ew-api`, on opening; it needs the drawing order, so it is no step
of the format's reader): on every page none of whose wires holds a counter, each wire takes the number it printed,
its place in the drawing order, a wire with a number of its own holding its place as it did; any other wire without a
number is numbered as a new wire (§5.3). Every wire therefore reads as it did, and from then on it stays. The step is
no undo step and does not mark the project as changed; the next save writes the numbers. The command line opens a
project the same way, so an export of an old project prints the numbers the window shows.

The sample's script ends with Renumber wires on the project, so the sample's numbers stand in drawing order.

---

## 7. Cables and conductors

### 7.1 Model

- **Cable.** A cable is a device with the `Cable` aspect `{length, core_id_mode: Number | Colour | Both,
  pre_assembled}` (FR-CBL-001, FR-CBL-006).
- **Conductors.** Each core and the shield is a `Conductor{core, colour, csa, shield, pair?}`. Assigning the cable
  part generates the conductors from the part's `cable_cores` (FR-CBL-004). Colours are checked against IEC 60757 and
  the part (FR-CBL-005). A shield is no core: a wire on a core needs a core of the part and one on the shield a shield
  (`ew_derive::cable_room`), and a part that lacks either is greyed in the part dialog and refused, each in its words.
- **Name.** A core is named by its cable, a space and the core (`-106W1 BU`, `ew_derive::core_name`), in the lists, on
  its marker, in Properties and in the messages of the checks.
- **Pairs.** Twisted pairs group cores at 1.0 (FR-CBL-019).
- **Catalogue.** A cable-type catalogue (H05VV-F, control, bus) supplies core definitions at 1.0 (FR-CBL-017).

### 7.2 Cable definition line and conductor assignment

The cable's main function is drawn as the cable definition line with its marker (tag, part, core codes). Drawing the
line runs `cable.assign{cable, page, line, mode}` (FR-CBL-002, FR-CBL-003). Assignment is stored. Moving the line
later never re-assigns. Only the explicit "re-assign" command does.

```text
crossings = Wire/Core connections whose route crosses the line on this page, sorted by the crossing parameter t
mode ByOrder:  cores in part order → crossings in t order
mode ByColour: core colour = the crossing's effective colour (level 7 marker or imported text)
mode Manual:   edit-cable table
crossings > free cores → error, nothing assigned;   fewer → the remaining cores stay spare (FR-CBL-011)
each assigned connection becomes Core(conductor); a core may continue through IPs on other pages (FR-CBL-014)
```

On folio 106 the -106W1 line crosses five wires left to right, so ByOrder gives BK → pin 1 (W35), BU → 2 (W36), GNYE
→ 3 (W37), WH → 4 (W38) and BN → 5 (W39). An edit-cable table lists the cores with assignment, colour, targets and
potential. Swapping two cores is one transaction (FR-CBL-016).

**Where a cable without a drawn
line is numbered.** A cable's tag takes the page of its definition line when one is drawn; without one, the page of
its first connected core or of the first bus line it carries (the connection with the smallest ID); with
neither, the project's counter and no page
in its tag (`-W1`). A cable placed later takes its page's next free counter. `fields.set` refuses an unplaced cable a
counter another unplaced cable holds, in words naming no page, and renumbering groups the cables by the same scope
([03](03-domain-model.md) §8.2's note).

**The Cable form.** Draw ▸ Connect ▸ Cable… (`cable.from_wires`, on the Draw tab's Connect group)
makes the selected wires a cable's cores in one form (with nothing selected it is greyed with "Select the wires that
become the cable's cores"): the cable's tag (the tag a new cable would take, else the cable
one of the wires already belongs to), its type as a person writes it (`3G1.5`: three cores, the last green-yellow;
`4x0.75`: no green-yellow; or a cable part's number) and the wires with the core each gets, which can be changed. A
written type gives HD 308 S2's harmonised colours up to five cores (`2x` BN BU, `3x` BN BK GY, `4x` BU BN BK GY, `3G`
BN BU GNYE, `4G` BN BK GY GNYE, `5G` BN BK GY BU GNYE) and numbered black cores beyond, each core with the written
cross-section, so the wires print the core's values (level 6 of §4.1), not their potential's. A part's number gives
the cable that part, in the same step, and the part's cores as the part stores them, as New cable… does: a cross-section in AWG or kcmil and a colour code outside
the project's colour table are kept, never left out, and the form's list of parts offers such a part with its size in
its unit (`3G AWG18`). A project whose colour profile does not take a foreign code refuses such a core in words under
the form ("core -102W1 2 has the colour BR: …"), and the cable is not made without it. A cable's type has one wording
wherever it is written (the form's type, its list of parts, the cable's mark on the page, the part dialog's Data
column and what it says a replacement changes, the part editor's preview): the cores' count, `G` or `X`, and the
cross-section they share, in mm² as a bare number and in another unit after a space (`2X AWG20`, `4G 250 kcmil`).
Cores that share none (a bus cable's part gives none, another's differ) make a count, not a type: the part's type
designation stands there, else its number (`EW-GEN-CBL-29`), and the count (`3X`, `5G`) only for a cable without a
part. One reading, `ew_derive::cable_type_text`. A cable part without an outer diameter says under its field, where it is
chosen (Cable… and New cable…), that no gland is proposed for a cable of it, in the words of Parts; a pre-assembled
cable is asked no gland and says nothing. The cable overview and the Cables panel name a cable's part by its
number, as it is ordered. The part editor's preview writes the window's decimal mark (`3G0,205` in Dutch), a stored
description the point. The form reads back
each: a written type's cross-section is read as Properties reads one (`1,5`, `AWG 20`, `250 kcmil`), and a cable's
own type, unchanged, is its own cores with every value kept (a foreign colour, a shield, mixed cross-sections), so
Apply on the form as it opens changes nothing. A table's cross-section cell, and a cable part's cores in the part
editor and in a parts table, are read by the same rule (doc 14 §8.4). A new type for an existing cable replaces its
cores as a cable part's do (`part.assign`): the wires take the type's cores, the type's cores no wire takes are
added, and the cable's cores the type does not name go, so the cable reads as its type; a wire left on such a core
is refused in words ("Core 1 still has a wire, but 2x AWG2/0 has no such core: …"), never kept silently. A cable's
cores follow its own part alone: an added part, or one replaced on its added row, leaves them as they are. They follow
it by every route (the normaliser `cable_cores`): another part given in any way, or the part's own cores changed by
Save or Update, or the same part chosen again (EW-CORE-032's quick fix); a core renamed keeps its wires at its place, though a green-yellow core or a shield never takes the
name of a core of another kind, a colour or size set by hand gives way where the part's cores changed, and
one line per cable says what changed, whatever was done (several cables: the toast says the first and counts the
others). A Save or Update after which the part would no longer take a cable's wires is refused, as choosing it is.
The tag proposed is the
one the cable takes: the scheme's format for a device with the `cable` aspect on the page shown, not the strips'
format. A wire without a core takes one by what its potential says it is: its type, or without one a name (from a
definition, a source point or the supply) that is a type's own word (`N`, `PE`, `L1`, `L2`, `L3`, `L`, `L+`, `L-`, `M`,
`0V`). The shield's wire takes the shield (§7.2.1 rule 8), an N the blue core and a protective conductor the
green-yellow one (one with no green-yellow core left takes none). A protective conductor is PE or PEN, never functional
earth (`ew_derive::is_protective`); the other wires take the cores left in the selection's order, never the
green-yellow one. The type proposed for wires in no cable is a cable part that fits them (§7.2.1). Retyping the type
proposes the cores of the wires not yet in a cable afresh (a core typed for one is proposed again), and a wire of the
cable keeps its core where the new type has it. On a selection that holds a
cable's wire the same form opens that cable: a wire added takes a free core, a core emptied takes the wire out, a
changed type sets the cores' cross-section. One press of Apply is one `cable.apply`, one transaction and one undo
step that applies whole or not at all: a new cable made as `cable.create` makes it with its conductors' wires, or
the existing cable's new cores added (as `conductor.add`), its fields set (as `fields.set_many`), the cores the type
does not name deleted (as `edit.delete`), and the length typed set (`cable.length`); a refusal at any of these leaves
the cable as it was. A typed tag of another existing cable puts the wires in that cable. New cable… and Connect cores… stay in the menu. A wire's
Properties name its cable and core in its Kind row (`-1W1 BN`).

**A device's lead in the Cable form.** Where every selected wire ends on one device that is no terminal, at a pin named
by a conductor's colour (a sensor's BN, BK and BU), the wires are that device's lead (§7.3), and the form opens on it:
- each wire takes the core of its pin's colour, by the core's colour, not its name (EW-GEN-CBL-29's brown L+ goes to
  BN); a written type of as many cores as there are such wires has the pins' colours as its cores, so `3x0.25` is BN BK
  BU here, not BN BK GY;
- the type and the length are proposed from the first of these there is: the cable that belongs (§7.3) to another
  device of the same part, the last by tag; one cut from the reel at another device of the same part, without its
  length, which is its own way's; the cable among the accessories of the device's part (Goes with it); the cable made
  last whose cores have the pins' colours; the cable part that fits best of those whose cores have them. So the first
  sensor's lead is chosen at the most and every further one is Apply. A part that only has cores enough, in other
  colours, is listed and never proposed.

**The list of cable parts,** its order and the cable proposed for wires that are no lead: §7.2.1.

**The tick Pre-assembled** ("Voorgemonteerd") stands in the form under Length. For a new cable it is what the parts say
of the type in the form (§7.3), and follows the type until a person sets it; he may always tick or untick it. On the
wires of a cable that exists it stands as that cable has it. A script that names no tick gets the same proposal.

Apply stores the tick in the same step (`cable.apply {pre_assembled?}`), and the cable's row Pre-assembled in Properties
changes it afterwards.

**Every core is marked on its page.** The mark a new cable gets stands where the most of its cores run side by side,
and a core that does not run there is crossed by no mark: a sensor's black wire goes down to its input while brown and
blue go up to the supply, and the page would show a lead of three with two cores. So the cores a mark does not cross
get a further mark of the same cable, placed among them by the same rule, until each core with a straight run on the
page is crossed once. The mark that crosses the most cores (of equal ones the one drawn first) prints the cable's type: its
part's type designation with the type its cores make (`3G1.5`, or what stands for it, above) unless it holds that
already, or that type alone. A
further one prints the tag and its cores alone. A core added later joins a mark of the cable whose line crosses it, else
it gets a further one. Marks drawn before stay as they are. When symbols are moved the mark follows its cores, and a core it
no longer crosses gets a further mark by this same rule ([06](06-copy-select-undo.md) §3.6, "What goes with what
moves"). Two cores that leave one pin along one line (the earth and the shield)
would print their names over each other, so a mark crosses one of them there and the other gets its own where it runs
alone; and where three or more cores run side by side only for less than a mark needs, a stretch with room for all but
one goes first.

#### 7.2.1 Which cable is proposed

**The program never proposes a cable that is thinner than the wires' size (rule 1), or that has no place for one of
them.** The proposal is what Enter makes, so it is the first cable of the list that fits, or there is none. A place is a core, for a
PE or PEN wire the green-yellow core, and for the shield's wire the shield. The shield's wire mostly lands on PE; counted as a
PE wire, a motor's three phases, PE and shield were refused every cable, also with every core given by hand.

**The one count,** `cable_room` in `ew-derive` (`part_text.rs`), for a new cable and for another part of one that exists:

```rust
/// What a wire needs: the core it was given or has, and the place it needs where the part has no core of that name.
pub struct CoreNeed<'a> { pub core: Option<&'a str>, pub place: CorePlace }
pub enum CorePlace { Core, GreenYellow, Shield }
/// One need per core: its wires, several where a cable's core runs on over pages, and the name of the core they were
/// given or have. The one answer to which wire is a protective conductor's and which the shield's.
pub fn core_needs<'a>(q: &Q, cores: &[(&[Id<Connection>], Option<&'a str>)]) -> Vec<CoreNeed<'a>>;
/// The core of the part each wire takes, and what is short, if anything.
pub fn cable_room(cores: &[CableCore], wires: &[CoreNeed]) -> CableRoom;
pub struct CableRoom { pub given: Vec<Option<usize>>, pub short: Option<CableShort> }
pub enum CableShort { ShieldFree, GreenYellow, Cores { have: usize, need: usize }, Shields }
```

A core that was given or that the wire has, and that the part names, goes first, whatever its colour. Of the rest each
wire takes a place of its own kind; no wire but a protective conductor's takes a green-yellow core, and none but the shield's a shield.
`ShieldFree`: wires are left without a place, and the part has as many shields free.

**The one list,** `Session::cable_type_offers(&self, wires: &[Uuid]) -> Vec<CableTypeOffer>`: every cable part of the
project and the libraries, read once, in the list's order, each with one answer:

```rust
/// How a cable part suits the wires, best first: the list's order.
pub enum CableFit { Fits, ShieldFree, Thinner, NoSize, Skip(CableShort) }
```

1. **The wires' size** is the largest cross-section among the selected wires that have one of their own
   (`ew_derive::own_csa`), compared as an area (`Csa::area_mm2`, `Csa::same_area`). A cross-section is the wire's own
   when a person typed it (on the wire or on its potential), when its cable's core states it, when its circuit class
   gives it, or when it comes from the rating that EW-POT-024 would hold that wire against (`required_rating`). Where
   none of the selected wires has one of its own, it is the largest cross-section they are drawn with; 1.5 mm² where
   none has one, as the written type takes. The shield's wire is not asked. Where the form goes under a wire's drawn
   size (a shared return sized by a larger circuit in the cabinet), the note under Type says so.
2. **The answer** (`cable_fit`, which asks `cable_room` first): `Skip`, greyed with its reason, where a wire has no place
   and no shield is free for it; `NoSize` where a core states no cross-section; `Thinner` where a core is thinner than the
   wires; `ShieldFree`; else `Fits`. The shield's own size is not asked. One thin core makes the cable thin, also a
   reduced protective conductor.
3. **The order:** by that answer; then the size nearest to the wires', the same size first; then the fewest spare cores;
   then the part of the cable made last, unshielded, and the number. A green-yellow core counts as spare where no wire is
   a protective conductor: 3X2.5 comes before 4G2.5, and 4G2.5 before 5G2.5. Skipped parts follow by reason and number.
4. **The proposal** is the first offer, if it `Fits` or is `ShieldFree`; of the second Enter makes nothing before the
   person has said which wire is the shield's (rule 7). `Session::cable_form` gives its number as the type, and the
   window finds it in the list by `cable_part_choice`; it chooses nothing itself.
5. **None fits:** the part and the type are empty, and the form says "No cable part here fits 3X16. Type 3X16 for a cable
   without a part, or choose one from the list." Where the written type itself has no place for one of the wires (a
   shield's, a second PE), it says instead "No cable part here fits these wires. Choose one from the list and give each
   wire its core, or make one with New cable type…."; where every part is greyed, "No cable part here can take these
   wires. New cable type… makes one that can." Enter makes nothing: the form asks for the size or part number, as it does
   for any empty one.
6. **By hand** every part that is not greyed can be chosen, and every part can be typed. Apply looks at the rows alone:
   where each wire has a core of the part, or its shield, it takes them, whatever the count says. A row says what its
   part is: "thinner than the wires", "no cross-section", "one wire left for its shield".
7. **A wire that gets nothing** is named, at typing and at Apply, by one sentence (`coreless`) that says what is so:
   - the shield is free: "103.5 gets no core: if it is the shield's wire, type SHIELD in its row; else choose a type with
     more cores.", with the name the part gives its shield;
   - a PE or PEN wire: the type has no green-yellow core left for it, or, where one is free, "it is a protective
     conductor (PE or PEN). Type GNYE in its row."; the shield's wire: it has no shield left for it;
   - any other: the cores are taken, or the free one is green-yellow, as before.

   Where more wires say PE or PEN than the type has green-yellow cores and a shield is free, none of them is given a core:
   which one is the shield's is not known, and a protective conductor on a shield is a wrong document.
8. **The shield's wire** is known by its core, where it has or was given one that is a shield. Without a core, **a wire
   with an end at a pin or a terminal named SH, with or without a number, or SHIELD counts as the shield's only where
   its potential is said to be protective earth (PE) or functional earth (FE).** Every other wire, a potential that says
   nothing included, is not the shield's, so `ShieldFree` asks the person, as it does for a clamp named S1. The form
   says under Cores of each wire at such a name that it is on no PE, until its row takes a shield of the type. No
   other place reads that name. `assign_cores` asks `core_needs`: it gives the shield's wire the free shield, then N the blue
   core, a protective conductor the green-yellow one, and the others what is left. A wire on PE that nothing names a
   shield's is a PE wire.
9. **A device's lead** keeps its own proposal (`lead_proposal`, by the pins' colours), and rules 1 to 5 do not bind it:
   the lead is as thick as its maker made it, and the size its wires have before is only the cabinet's wire rule. What it
   proposes has a place for every wire. Its last step takes the first offer with the pins' colours that is `Fits` or
   `Thinner`; where nothing is known, the written size in the pins' colours stays proposed. Where a person gave one of the
   device's wires a size by hand, rules 1 to 5 bind the lead too, so a `Thinner` offer is not proposed.

**When §7.4 is built** (a shield's wire with an open end, a pin that carries Shield), its two signs join the bold
sentence of rule 8, and nothing else here changes. A PE wire without a core does not take a free shield there either.

| Place | What it does |
|---|---|
| `ew_derive::own_csa` (beside `required_rating`) | rule 1's owner: a wire's effective cross-section, and where its source is `SizeRule::Rating`, only if `required_rating` answers for that wire |
| `cores_skip`, `CableSkip`, `cable_part_skip`, `wire_pe_counts`, `thickest_wire` | gone: `cable_room`, `CableShort` and `ew_derive::own_csa` |
| `cable_type_offers`, `cable_fit` | rules 1 to 3; the only reader of the cable parts for the form |
| `cable_form` | the proposal's number, or empty with the written type of rule 1's size for the line of rule 5, the shield's wire not counted in it; a lead as rule 9 |
| `cable_from_wires_form` (window) | `cable_part_choice` of the form's type, for a lead and other wires alike; the line of rule 5 |
| the note under the type (`size_words`, `size_under_words`) | why the wire setting rule 1's size has its size, and a sentence naming a shared return when the form goes under its drawn size |
| `lead_proposal`, its first steps | take a part where `cable_room` is short of nothing |
| typing (`retype`) | gives the cores and says rule 7's sentence, no longer the greyed row's |
| Apply (`cable_apply`, `coreless`) | rule 6: no count of its own; a wire without a core is refused by rule 7's sentence |
| the list's headings (`form_option_heading`) | "Fitting (n)" over those that `Fits`; "Can be chosen, but do not fit (n)" over the rest that can be chosen; "Cannot be chosen here (n)" |
| the normaliser `cable_cores` (`cores_from_part`) and the part dialog (`cable_part_misfit`) | the same count over the cable's wires with the cores they have, so both refuse alike; a wire that is no protective conductor no longer lands on a green-yellow core, and one without a place is refused; where the shield is free, the refusal names the Cable form, which asks which wire is the shield's |
| the reasons: `form-cable-skip-…` and `part-misfit-cores`, `-pe`, `-shield` | one text for each `CableShort`, for the greyed rows of both dialogs |
| `said_type` (`ew-api`), which says what a potential is | moves to `ew-derive`, for `core_needs` |
| `cable_type_made` (back from New cable type…) | the same list, the new part chosen |
| the fix of EW-CORE-034 | opens the same form on the wires, the shield's among them; EW-CORE-041's opens it on the cable that exists, which proposes nothing |

| What a person does | The window says |
|---|---|
| Selects a motor's U1, V1, W1 of 2.5 mm² ▸ Cable… | EW-GEN-CBL-16, 4G2.5; the sensor cable stands lower, "thinner than the wires" |
| The motor's two phases | EW-GEN-CBL-15, 3G2.5 |
| The motor with its PE | EW-GEN-CBL-16, 4G2.5 |
| The sample's motor with the wire from -X1031:SH to its PE, by Enter or by EW-CORE-034's fix | EW-GEN-CBL-25, 4G2.5 shielded: BN BK GY GNYE, and SHIELD on that wire, in whatever order they were selected; the unshielded parts are greyed, "no shield left for a shield's wire" |
| The same, the part typed and BN BK GY GNYE SHIELD given | made |
| The same with a drive's clamp named S1 | EW-GEN-CBL-25 proposed; the two wires on PE stay empty and one is named; Enter makes nothing until he gives GNYE and SHIELD |
| Two wires of 0.75 mm² and one from a terminal SH to PE | EW-GEN-CBL-22, 2X0.75 shielded: BN BU SHIELD; made by Enter, and with the cores given |
| Phase 1L1 from a terminal named SH to -103M1:U1, with V, W and PE | EW-GEN-CBL-16, 4G2.5; the phase takes BN, not SHIELD |
| The same phase at a motor pin named SH | EW-GEN-CBL-16, 4G2.5; the phase takes BN, not SHIELD |
| The same phase added to an EW-GEN-CBL-25 that exists (GY free) | the phase takes GY, not SHIELD |
| PLC signal from a terminal SH4 to another strip's terminal, with 24 V | EW-GEN-CBL-4, 2X0.75; the signal takes a normal core, not SHIELD |
| M without a voltage, Signal, PEN, or an untyped wire from a terminal SH to another strip's terminal, with 24 V | EW-GEN-CBL-4, 2X0.75; none is taken as SHIELD |
| A PE wire at a terminal named sh (lowercase), or an FE wire at a terminal SH | taken as SHIELD |
| Three control wires of 0.75 mm²; two of them | EW-GEN-CBL-6, 4G0.75; EW-GEN-CBL-4, 2X0.75 |
| Sensor with numbered pins 1/4/3 (24 V, signal, shared 2.5 mm² 0 V); lamp or valve on a PLC output + shared 0 V | EW-GEN-CBL-6, 4G0.75; EW-GEN-CBL-4, 2X0.75; note under Type says 0V is 2.5 mm² in the cabinet; EW-POT-024 is silent |
| Shielded sensor (24 V, shared 2.5 mm² 0 V, SH on PE) | EW-GEN-CBL-22, 2X0.75 shielded |
| Two shared 2.5 mm² 0 V wires alone; lamp behind C6 on a 0 V shared with C16 | EW-GEN-CBL-15, 3G2.5 (fallback to drawn size); EW-GEN-CBL-4, 2X0.75 |
| Chooses the shielded EW-GEN-CBL-25 for a motor without a shield's wire | made, its shield on no wire; EW-CORE-037 says so |
| Types EW-GEN-CBL-17 (5G2.5, no shield) for the motor with its shield | the shield's wire is named: no shield left for it. He gives it BU by hand, and it is made |
| Two wires from SH1 and SH2, a part with one shield | greyed, "no shield left for a shield's wire"; typed: the second is named, and SHIELD given twice is refused as now |
| His own part 4G2.5 with Shielded ticked, the sample's five wires | as the starter's; after he made one with it, his comes first |
| Another part for a cable whose shield carries a wire: one without a shield | greyed in the part dialog, and refused by a script, with the same reason |
| Three wires of 1 mm² | EW-GEN-CBL-11, 4G1.5: the nearest above |
| One wire of 0.75 and two of 2.5 mm² | EW-GEN-CBL-16: the thickest wire counts |
| Three phases of 16 mm² | no part, no type, and the line of rule 5; Enter makes nothing |
| Makes his own cable part 3X2.5, then the motor's three phases | his: no spare core |
| His own part with three cores and no cross-section | in the list, "no cross-section"; never proposed; he can choose it |
| Chooses the sensor cable for the motor by hand | it is made, and EW-POT-024 names it, behind a rated device |
| A sensor's BN, BK, BU | EW-GEN-CBL-29, 3X0.25, or what the last such sensor has |

**Left out:** a new check, command or setting; a refusal of a thinner cable; a size reckoned from length or current here
(the wires' own size carries it). Two wires and a shield from a clamp that nothing names a shield's read as two wires and
a PE, so 3G0.75 is proposed until §7.4 is built; the shielded part can be chosen. The wires of a device whose pins are
named BN, BK and BU count as its lead whatever their size, so a heater with such pins may be proposed the sensor cable;
EW-POT-024 names it behind a rated device. Cables already made keep what they have: an updated cable part does not reach
their cores (backlog).

### 7.3 Pre-assembled cables

**What one is.** A cable is **pre-assembled** when its maker made its ends: a lead moulded on a sensor, a connecting
cable with a plug, a patch cable. One reading, `ew_derive::pre_assembled(cable)`: its row Pre-assembled is ticked
(`Cable.pre_assembled`), or its length is its part's (`FromPart`, "from part" typed as its length). Nothing else is
asked (not its part, its colours or its ends), and everything the lists and the checks do otherwise with such a cable
follows from it:

1. **It is not cut.** The cut list leaves it out ([13](13-workshop-lists.md) §9.3). It has a length as any cable, typed
   or its part's, and EW-CORE-033 asks for it.
2. **The device it belongs to** (`ew_derive::lead_device`) is the one device, no terminal, at which all its connected
   cores end; of two such, the one outside the cabinet the other stands in ([12-3d](12-3d-routing-thermal.md) §8.2);
   else it belongs to none. The end there is the maker's: nothing is put on it and it takes no marker (treatment
   `External`, printed `—`, [13](13-manufacturing-outputs.md) §4.1). Its other end is landed as any core's.
3. **Without a part it comes with the device it belongs to**, as a moulded lead does: EW-CORE-041 asks no part of it,
   and where a list prints a cable's part it says "comes with -201B1" ("hoort bij -201B1"). **With a part** it is
   ordered as one: the parts list counts it, and the cable among the accessories of its device's part is not counted
   beside it ([07](07-concepts.md) §2.5). One without a part that belongs to no device is asked for its part, as any
   cable is. A cable without a part and without the tick, wired as rule 2 has it (`ew_derive::wired_as_lead_of`), may be
   such a lead: EW-CORE-041 then names both ways out, a part, or the tick if the cable comes with that device, and its fix
   opens the Cable form.
4. **No gland is asked for it** unless a person chooses one ([12](12-placement-pages.md) §3.9).
5. **Its colours are its maker's:** EW-POT-005 does not judge its cores. A sensor's blue is its 0 V (IEC 60947-5-2,
   verify), and no other core of the lead could take it.

**What the parts say of a new cable.** One reading, `ew_derive::maker_made`, proposes the tick; without a word of the
parts it is off, since a wrong tick takes glands and ferrules out of the lists and a wrong blank only asks for them:
- a cable part sold by the metre is cut from the reel: off, whatever else says yes;
- a cable part with **Pre-assembled** ticked in Parts, under Cable (`sections.cable.pre_assembled`): on, on any wires;
- on the wires of a device's lead: on for the cable the device's part names under Goes with it; for a cable without a
  part also where that part has **Cable moulded on** ticked there (`sections.lead.moulded`, asked of a device with a pin
  named by a conductor's colour), and for the type of the last lead a person ticked for the same part.

Nothing else counts. A sensor's pins are named BN, BK and BU whether its cable is moulded on or plugs into it, and a part
sold by the piece may be one whose unit nobody gave: neither says that a maker made the ends.

**In Parts the tick and Sold by the metre exclude each other.** Ticking Pre-assembled on a cable part sold by the metre
makes Sold by the piece in the same step, and choosing the metre takes the tick off; a line under the tick says which
followed ("Sold by is now Piece: …", "Pre-assembled is now off: …"). Taking the one back brings the other back, and Save
writes both as one undo step. One rule for the sheet, for many parts at once and for a parts table: a table's row that
ticks a cable and sells it by the metre makes one by the metre, and says that its tick was left out. A part made before,
or brought by a library, may hold both: it reads as sold by the metre, and its sheet names the contradiction under the
tick. No check of its own asks for more: the cable of the project that such a part would mislead is EW-CORE-038's.

**EW-CORE-038** (info) names a cable that is pre-assembled while its part is sold by the metre, with that part: its
gland and its ferrules are missing from the lists. Its fix opens the Cable form on the cable's cores.

A project made before holds no tick unless a person set one, so its cables read as they did; one whose length is
"from part" is no longer asked for a gland. An example: -201B1's lead, `3x0.25`, 2 m, ticked. The Cables panel and the
cable overview list -104W2 from -X1041 to +FLD-201B1, "comes with -201B1", 2 m; the wire list has its cores BN, BK and
BU with a ferrule at -X1041 and `—` at -201B1; the cut list, the parts list and the glands do not name it; the release
check has nothing to say of it.

**With a pin map.** The NEBU-G78W5-K-2-N-LE5 part declares a 7/8" socket on end B with a pin per core (BK 1, BU 2, GNYE
3, WH 4, BN 5, ▲U-18), an open end A and a fixed length (2 m, ▲) (FR-CBL-013).

- EW-CORE-035 reports a core whose end-B CP designation differs from the part's pin.
- The research note says common 7/8" practice is 1 BK, 2 BU, 3 GNYE, 4 BN, 5 WH (D-17, unverified). If vendor data
  confirms that, the corrected part data makes EW-CORE-035 report the drawn WH/BN assignment. That is the intended
  effect.
- At 1.0 a pre-assembled cable routes as one object and is checked as route length ≤ part length minus connector
  allowances (FR-LAY-050).

### 7.4 Shields

**A shield is a core of its cable, drawn as a wire, and either end of it may be left open.** It is a conductor with
`shield = true` (FR-CBL-007). Its wire runs from a shield clamp, FE, PE or a connector shell to the same at the other
end, or to an **open end**: the place where the shield is cut back and lands on nothing. Before, a wire had to end on a
pin, so an open end was drawn on a pin made up for it, which the cable list printed as a terminal.

**An open end** is an interruption point with `IpSpec.open_end = true`, beside `external`: the wire stops there on
purpose. It has a symbol of its own (`ew.gen.open-end`, a short bar across the line's end, in both grids). A person makes
one with `P` at the free end of the wire he draws: the card's new choice **Open end** ("Open einde") asks no name; or he
ticks Open end in the Properties of an interruption point. It never pairs, names no potential, and is refused in words
together with an external reference or a star source. `EndKind::Open` is what such a wire's end already is; no new kind.

**At which ends is it connected? The one function:** `ew_derive::shield_ends(conductor) -> [Option<CpRef>; 2]`, the ends
of its wire that are a device's pin or an external point. EW-CORE-037 asks it, and so do the form's note and the
Properties of the core; the rule no longer asks only whether a wire is on the shield.

**Which wire is the shield's?** `assign_cores` (cable_form.rs) alone says it, before it gives out the cores: a wire with an
open end, or with an end at a pin that carries **Shield**, a new entry of Carries in Parts (`potential_role: shield`; it
says what the pin is for and gives no potential a type, so the supply form does not offer it), or whose name starts with
`SH`. Then N, PE and the others take their cores as before. A PE or FE wire still without a core takes the shield left
free; any other wire never does.

| Place | Becomes |
|---|---|
| Core cell of the Cable form | a list: the type's free cores, the shield as "Shield" ("Scherm"), and none; typing a name still works, in any case |
| `coreless` (forms.rs) | counts cores without the shield: "… the type's 4 cores are taken; its shield is free: choose Shield in the wire's row, if it is the shield" |
| Under the form's wires, the type having a shield no wire takes | "The shield is on no wire. Draw one from its clamp, to an open end where it stays open, and choose Shield." |
| `cables_for` (the list of parts) | the shield's wires are counted by themselves: only parts with a shield are offered, and each says "Shield" after its cores |
| The SHIELD row in the Cables panel | Properties: cable, core, and From and To; its menu has Go to, as a core's |
| `end_cells`, `end_mltext` (conn.rs), `marker_end_text` (marking.rs) | an open end prints "not connected" ("niet aangesloten") in the cable list, the terminal diagram, the wire list and on a marker; an interruption point without a partner stays "open L1" |
| `CableEnds` (cable_overview.rs) | an open end adds nothing to the cable's end A or B |
| `IpPairingQ`, step 2c of the potential's name, the `ip_form` normaliser | leave an open end out |
| EW-CORE-051 | says nothing of an open end on a cable's core; on a wire in no cable it stays, "a wire that ends open is no core of a cable" |

A written type (`4G2.5`) has no shield: a shielded cable is chosen as a part, his own from New cable type… with Shielded
ticked too. A cable carried by a single-line `Bus` line alone is not judged (§7.5): the bus connectors terminate its
shield (-3W1's by -3X1 to FE, ▲U-21). A shield bonded to PE at a cabinet entry may use `Bond{kind: Shield}`, so that FE
and PE stay distinct. **Left out:** a shield drawn as a loop round the cores, a clamp part proposed for it, one shield per
pair, and what the fitter puts on the open end (the lists print `—` there).

**An older project** opens unchanged: a shield on a made-up pin stays on it until a person draws the open end. A shield
between two unpaired interruption points is now EW-CORE-037's.

| What a person does | The window says |
|---|---|
| Wire U, V, W, PE and the clamp SH1 to a motor, PE too; Cable…, a shielded 4G2.5 | the SH1 wire has Shield, the motor's PE wire the green-yellow core, in whatever order they were selected |
| The same with his own drive, whose clamp is named `S1` and carries Shield | the same |
| The same with an unshielded 4G2.5 | refused: its 4 cores are taken; the parts offered have a shield |
| Wire a transmitter's cable, its shield from the drive's clamp to an open end | the cable list: `-101T1:SH2`, "not connected"; the check is silent |
| Move the clamp's end of it to an open end too | EW-CORE-037: connected at neither end |
| Land the shield on a terminal, open at the field side | the terminal diagram: "not connected via -101W2 SHIELD" |
| Leave the shield without a wire | the form's note; EW-CORE-037 |
| Draw an open end on a wire in no cable | EW-CORE-051 |

### 7.5 Bus cables, single-line

On topology pages a bus line is one `Connection{kind: Bus(BusLine{cable})}` between bus-port CPs (FR-CBL-008). -3W1
on folio 3 is one line with its marker, from the In entry of -3X1 to the external point "DP" (JE-N1000-03 in
+J-E-206). Its cable diagram lists the cores A, B and shield from the part (Siemens 6XV1830-0EH10). A single-line
cable's ends are the line's two endpoints, ordered by the rules of §3.8: -3X1 is end A and the external reference
is end B (FR-CBL-015). Per-core pins are resolved only where a multi-line representation of the port exists. Port
signal maps belong to [10](10-plc-and-bus.md). Bus lines form no physical wires: they appear in
cable rows and in the bus cable list (FR-BUS-008).

### 7.6 Lengths

`LengthSource = Manual(Nm) | FromPart | Estimated(C) | Routed(C) | Missing` (FR-CBL-009).

| Source | Release | Rule |
|---|---|---|
| Manual, FromPart, Missing | MVP | Missing is a warning while the drawing grows and an error that blocks release in the check for delivery (EW-CORE-033, FR-CHK-033) |
| Routed | later | from a cable's way, once Route lays cables ([12](12-panel-layout.md) §8.7: it lays wires only); stale once that way no longer holds (EW-LAY-011, FR-CBL-010) |
| Estimated | 0.5.0, tubes | a tube's alone: derived and never stored, the length the project's estimate of its two ends' locations gives while no length is typed, printed after "≈" with the source "estimate" ([11](11-concepts-rules.md) §2.4 rule 5, [11](11-algorithms-outputs.md) §5.4). A cable's length is not estimated: a cable has its own part's length or a typed one, and no length is estimated without a way for a wire ([12](12-panel-layout.md) §9, FR-LAY-053) |

Example: -106W1 and -106W2 are FromPart (2 m, ▲). -3W1 is Missing (EF-08). The cable length is the cable's value.
Single-wire lengths belong to [12](12-panel-layout.md) and [13](13-manufacturing-outputs.md).

**Voltage drop (1.x).** With a length, a core cross-section and the load current of the potential (FR-REP-026 data),
a cable's voltage drop is computed per core pair and checked against a per-profile threshold (EW-POT-020,
FR-CHK-059). The relevant case is a long 24 V field cable between cabinets such as the J-E-206 links. Limit values are
unverified (IEC 60364-5-52 informative), so the table ships with `verified = false`.

### 7.7 Cable ends and reports

- **Ends** are derived (FR-CBL-012). End A is the set of devices at the From ends of its cores, and end B the set at
  the To ends (§3.8), each with its location. -106W1 runs from `+J-E-2416` -X1031/-X1032 to -201U1.
- **External end.** A cable end may be an external reference (FR-CBL-015): the supply cable -101W1 runs
  from `+J-E-206` to 1X1. Wires to an external connection point that are not cores of a cable produce EW-CORE-034,
  one finding per external reference (EF-07).
- **Field wires in no cable.** So do single wires that leave a cabinet to a device of the project (a site end,
  [13](13-manufacturing-outputs.md) §2.1): without a cable the fitter on site has loose wires with no tag, no type and
  no length. One finding per pair of devices, a terminal by its strip: "the wires from -X1041 to +FLD-201B1 are in no
  cable: 104.9, 104.10 and 104.13; make them the cores of one" / "de draden van -X1041 naar +FLD-201B1 zitten in geen
  kabel: 104.9, 104.10 en 104.13; maak er de aders van een kabel van". Its fix **Make a cable of them…** ("Maak er een
  kabel van…") opens the Cable form on them (§7.2), those on other pages too. The finding stands on the first page that
  draws one of the wires at the outside device. A pair joined by one protective conductor alone is not named: an earth
  conductor runs on its own. The wires between two cabinets are one finding as well.

The cable diagram (FR-REP-012) and the cable overview (FR-REP-013) on folio 906 are one report kind,
`cable_overview_diagrams` of `crates/ew-reports/src/kinds/cable_overview.rs`, whose head names its rows and columns:
one row per cable (type, ends A and B, an end outside the project by where it comes from, how many cores and their cross-section, length), then per cable a heading and
one row per core (colour, cross-section, the ends of its wire, or, of a core that closes a ring and so forms none
(EW-POT-012), the ends it is drawn between; a core that nothing is drawn on and no bus line uses says "spare" in its
From cell). A cable has one direction, its overview row's: every core prints that end under From, whichever way its
signal runs, and the cores come in the order of the clamps they land on there. A memo
`cable_rows(cable)` shared
with other consumers is specified; not built.

### 7.8 A cable that connects nothing

Does a cable count while none of its cores is on a wire? Yes: a person may define a cable before he wires it, or lay a
spare one, and a list that left it out would order too little. So the lists hold it as any cable, and the check names it.

- **The one function:** `cable_connects(cable)`, new beside `cable_core_page` in `ew-derive`, which picks its page from
  the same connections: a core of the cable, or a bus line it carries. The check and Delete ask it; no list does.
- **EW-CORE-047** judges a cable by this answer alone: "{ cable } connects nothing: no wire is on its cores, and the lists
  still count it. Put wires on its cores, or delete it." / "{ cable } verbindt niets: op zijn aders zit geen draad, en de
  lijsten tellen hem nog mee. Leg draden op zijn aders, of verwijder hem." Its title becomes "Device not drawn or not
  connected" / "Apparaat niet getekend of niet aangesloten". It stays a warning, and an error at a release; its page
  allows a waiver for a spare cable. Its silence on a device without functions no longer covers a cable.
- **Delete** on a page that takes a cable's last connection adds to its toast "{ cable } connects nothing now; it stays in
  the project and its lists." / "{ cable } verbindt nu niets; hij blijft in het project en de lijsten." Remove from the
  project, which the toast has for terminals left undrawn, takes the cable too: one more reading, the same command.

| Case, by what a person does | The lists | The check | The toast |
|---|---|---|---|
| Delete the sensor at -W1 of 8 m, or the wires of all its cores | -W1 with its 8 m, its cores spare | EW-CORE-047 | names -W1, with Remove it from the project |
| Then Remove it from the project; or Undo instead | without -W1; or as before the delete | none | |
| Delete one of two devices at a cable, a core still on a wire | the cable whole | none | does not name it |
| Cut the sensor, or delete it in the Devices tree | as the first case | EW-CORE-047 | names no cable |
| New cable…, no core on a wire yet | the cable | EW-CORE-047, until a core is on a wire | |
| A bus cable on its single line | the cable | none | |
| Open an older project with such a cable | unchanged | EW-CORE-047 | |

---

## 8. Check rules

### 8.1 Catalogue

This document owns the content of these rules. [15](15-checks-revisions-collaboration.md) §4.4 adopts the IDs
unchanged, assigns each rule its kind and scope, and §2.2 gives their six-digit codes: EW-POT in class 005
(connections and potentials, EW-POT-013 → `005013`), EW-TERM in class 001 (terminals), and the cable rules in
EW-CORE's 03x block of class 003, mirroring the EPLAN class topics ([research](../research/eplan-features.md) §9).
15 adds EW-POT-018 (load versus rating, FR-CHK-041, 1.0). EW-POT-019 (mixed units, 1.0) and EW-POT-020 (voltage
drop, 1.x) were proposed by this document and are in 15's catalogue. The modes are o = online, f = offline,
p = prevent and r = release.

| Rule | Checks | Req. | Modes | Severity |
|---|---|---|---|---|
| EW-POT-001 | Type or voltage conflict in one potential without a bond | FR-CHK-028 | o r | error |
| EW-POT-002 | PELV potential without exactly one 0 V–PE bond; SELV potential with any | FR-CHK-028 | o r | error |
| EW-POT-003 | FE-role CP on a PE potential without an FePe bond | FR-CHK-030 | o r | warning |
| EW-POT-004 | GNYE on a non-PE potential (bond wires exempt) | FR-CHK-031 | o r | error |
| EW-POT-005 | Exact code BU on a non-N conductor in a project with an N potential; a pre-assembled cable's core is its maker's and not judged (§7.3) | FR-CHK-031 | o r | warning |
| EW-POT-006 | PE cross-section below the sizing table for its associated line conductors | FR-CHK-020 | o r | error |
| EW-POT-007 | PE continuity to the main PE point through wires, bridges, rails, carriers (1.0) | FR-CHK-029 | f r | error |
| EW-POT-008 | More than one PE potential in one location (PE island), or a rail-bonded terminal without a location in a project with two or more own locations (with at most one, the terminal belongs to the implicit main location, §3.7) | FR-CHK-055 | o r | warning |
| EW-POT-009 | Unconnected electrical CP of a placed function, not `unused` (fluid ports: EW-FL-001) | FR-CHK-018 | o r | warning; info if `unused` |
| EW-POT-010 | Conductors or csa on a CP beyond its clamp data (1.0) | FR-CHK-021 | o r | error |
| EW-POT-011 | Junction feed ambiguous (§3.2) | FR-CON-041 | o | warning |
| EW-POT-012 | Wires in a ring (a ring in the drawing graph of a net) | FR-CON-005, FR-CON-035 | o | warning |
| EW-POT-013 | Opening pass-through pair carrying N without the associated L (§8.2) | FR-CHK-019 | o r | error |
| EW-POT-014 | Physical wire with constituents on different conductors or with conflicting overrides | FR-CHK-057 | o r | error |
| EW-POT-015 | One wire number on two wires, or under the scheme by potential on two potentials (§5.2) | FR-NUM-019, FR-NUM-020 | o r | error |
| EW-POT-016 | Override equal to the value below it | FR-CON-025 | o | info |
| EW-POT-017 | Two definitions with different names in one potential | FR-CON-012 | o r | warning |
| EW-POT-019 | Cross-section units mixed within one potential (mm², AWG, kcmil) (1.0) | FR-CON-032 | o | warning |
| EW-POT-020 | Voltage drop of a cable above the profile's threshold; threshold table unverified (1.x, §7.6) | FR-CHK-059 | f r | warning |
| EW-POT-022 | Cross-section set by hand below the size the rating of the wire's protecting device needs by the current table (§4.2); fix "Use the proposed size" (0.3.5) | — | o r | warning |
| EW-POT-023 | A wired protective device or source (power supply, transformer) that no supply reaches ([§14.5](08-supply-potentials.md#145-while-no-supply-reaches-the-wires)); one finding for the project | — | o r | warning |
| EW-POT-024 | A cable whose cores are below the size the rating of their wires' protecting device needs by the same table, or have no cross-section above 8.5 A (§4.2); one finding per cable for each of the two; fix "Choose part…" (or Edit part… for a missing size on a cable with a part, discriminator `csa_unknown`) (0.5.0) | — | o r | warning |
| EW-POT-025 | The wires a supply reaches before any protective device while nothing states its protection, and those behind a protective device without a rated current ([§4.2.1](08-wire-protection.md#421-what-protects-a-wire)); one finding per supply and per device (0.5.0) | — | o r | warning |
| EW-POT-026 | A device's clamp that carries the protective earth on to another device ([§3.7](08-connectivity-wires.md#37-bonds-and-rail-bonding)); one finding per clamp (0.5.0) | — | o r | warning |
| EW-POT-027 | A line cut by a device not fitted | — | o r | warning |
| EW-TERM-001 | Terminal without designation | FR-TRM-002, FR-CHK-016 | p o r | error |
| EW-TERM-002 | Duplicate designation within a strip | FR-TRM-002, FR-CHK-016 | p o r | error |
| EW-TERM-003 | Spare terminal wired on its field side | FR-TRM-009 | o | warning |
| EW-TERM-004 | Bridge group across strips, on two shafts, or reaching over another group on one shaft (§6.5) | FR-TRM-007 | p o | error |
| EW-TERM-005 | `rail_bonded` set on a terminal without any PE CP | FR-TRM-017 | o | error |
| EW-TERM-007 | Terminal turned the wrong way: a wire to the field on its internal side and no wire on the side it asks for ([08-terminals](08-terminals.md) §6.3) | — | o r | warning |
| EW-CORE-031 | Core colour not an IEC 60757 or profile code; a prevent rule, so only a lenient import stores a foreign code such as "BR", with the quick fix "use BN" | FR-CHK-032 | p o r | error |
| EW-CORE-032 | Core differs from the cable part's core definition | FR-CHK-032 | o r | warning |
| EW-CORE-033 | Cable without length (blocks release) | FR-CHK-033 | o r | warning (release: error) |
| EW-CORE-034 | External connection without a cable: the wires of an external point, and the single wires from a cabinet to a device outside it, per pair of devices (§7.7) | FR-CHK-033 | o r | warning |
| EW-CORE-035 | Pre-assembled core on a pin other than the part's pin map | FR-CHK-056 | o r | warning |
| EW-CORE-036 | Core assigned to two wires, or more assignments than cores (invariant CI-05) | FR-CBL-003, FR-CBL-011 | p o | error |
| EW-CORE-037 | Shield connected at neither end: on no wire, or both its ends open (§7.4) | FR-CBL-007 | o | warning |
| EW-CORE-038 | Pre-assembled cable whose part is sold by the metre (§7.3) | FR-CBL-013 | o r | info |

A wire's number of its own has no rule value to deviate from (§5.5), so no rule compares it. The
PLC-specific card supply rule EW-PLC-013 supersedes EW-POT-003 at 1.0 (EF-22). The opt-in EW-EN60204 pack
([15](15-checks-revisions-collaboration.md) §4.7) includes EW-POT-004, -005, -006, -007 and -010 with clause
references and adds overcurrent coordination (I_b ≤ I_n ≤ I_z, EW-EN60204-007) over the effective cross-sections of
§4.

### 8.2 Algorithms of the safety rules

**EW-POT-013, switching only the neutral (D-13)** (pack EW-POT, scope potential, online):

```text
for each function f, for each PassThrough pair p = (u, d, opens = true) of f.def.internal:
  P_up = upstream side of p (potential_flow)
  if ptype(P_up) ∈ {N, PEN}:
     ok = f has an opening pair whose upstream type ∈ {L, L1, L2, L3, none}   // its poles are one mechanism
       or (another function of f's device has one and loads(P_d, S) = ∅, S = the downstream potentials of all
           the device's opening pairs)   // a 1P+N breaker drawn as a pole per function
     if f.def.flags.n_isolation: report info "N isolating terminal" and continue
     if not ok: report error {function f, potential P_up → P_d, loads}
  loads = loads(P_d, the downstream potentials of f's opening pairs)
  loads(P, S) = devices with CPs in P whose line CPs lie in a potential outside S
```

- **Poles of one device.** Another function's line pole excuses an N pole only where the device's poles open the
  line of every load that N pole feeds: a 1P+N breaker drawn as a phase pole and a neutral pole is accepted, a relay
  whose contact 13-14 switches the line of one lamp and whose contact 23-24 opens the neutral of another lamp left on
  its line is reported.

- **Example.** T55 is reported: pair 5–3 opens N-55 into N-55T, and E55:L stays on L-55, which T55 does not switch.
  S56 is reported: pair 13–14 opens N-55 into N-55S, and E56:X2 stays on L-55.
- **Not reported:** S51 (2-pole, opens L as well) and the MCBs -101F1 and F55 (1P+N). A function that opens a line
  pair as well switches its neutral with it (its poles are one mechanism), so a two- or four-pole breaker or switch of
  any definition is accepted, flag or not; the starter `ew.fn.mcb-1pn` sets `flags.switches_n_with_l`. A pole whose
  upstream potential has no type counts as the phase: phases drawn with a name only (interruption points L1–L3, no
  potential definition) beside a defined N are the common case, and only a type other than a line says that the
  other pole is not one. The message says why and what to do: "-1F1 opens the neutral N → N/1F1:4 without
  the phase: what is behind it stays live while it looks switched off. Put the contact in the phase, or use a device
  that opens phase and neutral together, such as a two-pole breaker."
- **Message:** "T55 switches the neutral N-55 → N-55T; load E55 stays connected to L-55." There is no automatic
  quick fix, because the correct wiring is a human decision (▲U-11). A waiver needs a reason.
- **Scope.** A single-pole fuse in N is reported the same way.

**EW-POT-007, PE continuity (1.0, offline)**:

```text
main = PE CP of the location's main earthing terminal (device role MainPe, -XPE), else the incoming-supply PE terminal
graph: PE-typed CPs; non-bond physical wires and bridges of the PE potential; terminal Shorts; rail feet of
       rail-bonded terminals → their carrier if carrier.pe_bond; carrier → surface if surface.pe_bond; surface → main
BFS from main; every PE-typed CP not reached → error with the nearest reached node and the missing link kind
```

- **Example.** No finding (EF-23). -X1032, 1X1:PE, -XPE and the CPX FE screws reach the plate through the bonded
  rails R1–R3.
- **Test.** Clearing `rail_bonded` on -X1032 cuts off an island: the five -X1032 terminals and the PE CPs wired to
  them (E55:PE via W19, -102G1:PE via W28, -201U1:3, -201U1:FE, -202U1:3 and -202U1:FE). EW-POT-007 reports each
  unreached CP once, grouped in one finding per island with the missing link kind "rail foot not bonded". At MVP
  the same edit yields one EW-POT-008 warning naming the PE of -X1032's side, which reaches no earth, by its first
  pin and page.
- **Checklist.** The same traversal feeds the EN 60204-1 18.2.2 continuity checklist (FR-MFG-036).

**EW-POT-006, PE sizing (D-38).**

- **Associated line conductors.** For each PE wire they are, at each end:
  - at a terminal end, the line-type wires on the same side of the same strip;
  - at a device end, the line-type wires on the device's CPs.
- **Rule.** The required PE csa comes from the sizing data pack (copper: equal up to 16 mm², then 16, then S/2;
  IEC 60364-5-54 and EN 60204-1 8.2, values marked (verify), unverified data). The default
  parameter `line_types = [L, L1, L2, L3]` excludes L+.
- **Example.** W6 at 1X1:PE (internal side) has W4 at 2.5 mm² next to it and is reported. W3 at 1X1:PE (field side)
  has only the 1.5 mm² W1 next to it and is not.
- The table ships as rule data, `crates/ew-checks/data/pe_sizing.toml`, with
  the clauses cited and not reproduced and `verified = false` (NFR-COMP-05); while it is unverified every finding says
  so. Cross-sections in AWG or kcmil are compared by their area in mm² (doc 08-connectivity §4.6). One finding per PE wire, at the end with the largest
  requirement, targeting the wire's carrier connection.

**EW-POT-009, unconnected CPs (D-23).** The rule leaves out:
- terminal CPs, which strip statistics cover;
- CPs of unplaced functions;
- non-physical CPs;
- CPs whose CpDef is optional (`CpDef.optional`, [07](07-symbols-parts-macros.md) §2.4), such as the outgoing
  entry of a terminating bus connector or a parallel duplicate pin;
- the second clamp of a point whose first has a wire: a supply's `+2` where `+1` is wired, because the two are joined
  inside the device;
- the pin of a PLC channel whose effective state is spare, reserved or deactivated ([10](10-plc-and-bus.md) §3.2):
  the channel's state already says that the pin stays free, so a card with one used channel gives no warning for the
  other seven;
- the pin of a channel a cylinder sensor is plugged into ([11](11-actuators-sensors.md) §3.4 rule 7): the plug is its
  connection. A channel whose typed target is no sensor's mark still wants its wire.

Marking a CP `unused` turns the warning into an info.

---

## 9. UI and UX touchpoints

The interaction design is in [16](16-ux-ui.md), canvas tools in [06](06-schematic-editor.md). This area needs:

| Touchpoint | Content | Req. |
|---|---|---|
| Potential navigator | potential → signals → nets → CPs, each with canonical name, aliases, type, voltage, class, switched, protected by, colour, size, pages and member count; the potential in Properties (§14.4), "trace" (all CPs, devices, pages, IPs), "highlight" with pattern plus colour | FR-CON-027, FR-UI-005, FR-UI-018 |
| Property grid for a wire | effective csa, colour and part with provenance, override marker, "reset to derived", wire ID, number, From/To, constituents, carrier | FR-CON-025, FR-UI-010 |
| "Why this value?" | the full 7-level trail of §4.1 | FR-UI-011 (1.0) |
| Junction page | sequence as a reorderable list with the resulting physical wires | FR-CON-005 |
| Strip editor | table of seq, designation, label, group, level/clamp layout, part, potential, side 1, side 2, bridge comb column, state, rail-bonded. Insert, delete, move, re-designate, bridge a range, add accessory, generate levels, place unplaced: each one transaction, with prevent-rule violations shown in the ghost before commit | FR-TRM-013 |
| Edit-cable table | cores with colour, csa, shield, pair, assignment (From → To), potential, spare; swap; "assign by order" and "assign by colour" | FR-CBL-016 |
| Wire list table | the connection navigator in table mode (one of the MVP navigators of FR-UI-005), keyed by wire ID, with Excel round trip | FR-UI-005, FR-UI-008, FR-EXP-004 |
| Quick fixes | "declare PELV bond via this wire", "set core colour BN", "renumber 1–n, keep labels", "mark CP unused", "create supply cable", "remove override", "move override to profile" | FR-CHK-010 |

The strip editor is the Terminal strips navigator in
table mode, opened on one strip by Edit ▸ Strip editor (`strip.edit`), which sets its filter to `strip:<tag>`. Its
rows are in mounting order (the `Order` sort: strips in natural tag order, `-X1031`, `-X1032`, `1X1`; each strip's
terminals in `seq` order, with its accessories as rows of their own at their `after_seq`, numbered `<after_seq>.<k>`
in the Pos column). The columns add Pos (read-only: "move rows with Alt+Up and Alt+Down") and Bridge part (the
carrier's part, §2.3); the Group cell edits the strip's group labels on the terminals; an accessory row's Part cell
edits the accessory's part. Insert (`terminal.insert`: the following terminals, group bounds and accessory positions
shift by the count; the new terminals copy the reference terminal's definition and parts), delete (Delete with the
cell cursor in the key column: terminal rows with their symbols and wires as the page's Delete, accessory rows; never
both at once), move (`terminal.move`: only the sequence values of the changed
range are permuted, so groups and accessories stay where they are and a moved terminal takes the group of its new
place), add accessory (one `fields.set` of `strip.accessories`; its part is one that says that accessory kind, or one that
says none, never one that says another, [16](16-panels.md) §5.2), Bridge terminals and Take out of the bridge are each one
command and one undo step; designations never change. A terminal's Properties show its function text as "Printed
label" and an editable "Group" row. Placing an unplaced terminal from its row (Enter, drag), bridge
proposals (FR-TRM-008), generate levels and the strip length are not built.

Wire colours are never shown by colour alone (FR-UI-025, NFR-A11Y-03). The keyboard path from CP to CP is in
[06](06-schematic-editor.md) §4.4.

---

## 10. Outputs

Report kind names are those of [09](09-reports-forms-output.md) §2.4.

| Output (report kind) | Row source | Req. |
|---|---|---|
| Wire list `wire_list` (folio 907, `ew export wires`) | physical wires plus bridge rows: number, From/To with level/clamp, potential, csa, colour, wire part, length and source, cable and core, page references, provenance | FR-REP-014, FR-CON-034 |
| Terminal diagrams `terminal_diagram` (903–905, `ew export terminals`) | `terminal_rows` | FR-REP-009 |
| Strip overview `terminal_overview` | strip statistics | FR-REP-010 |
| Cable overview and diagrams `cable_overview_diagrams` (906, `ew export cables`) | `cable_rows` | FR-REP-012, FR-REP-013 |
| Potential overview `potential_overview` (909) | partition and flow: name, aliases, type, voltage, class, colour, default csa (each size the profile gives its wires), switched, protected by, bonds, member counts, pages | FR-REP-016 |
| Numbering report `numbering_report` | frozen tags with their rule's values; wires' numbers of their own with the wires' ends (§5.5) | FR-REP-022 |
| Cover tables `profile_tables` (folio 1) | profile rows | FR-REP-028, FR-REP-038 |
| Device connection diagram `device_connection` (1.0) | `function_cps` per device joined with `physical_wires_of` | FR-REP-015 |
| Load summary `load_summary` (1.0) | `potential_flow` (`protected_by`), the CP role classification of `api_v1_cp.role` (`source`, `through`, `load`, `other`; [17](17-extensibility.md) §6.1, ADR-0017 amendment 3) and the optional part load current per supply CP (`i_load`, [07](07-symbols-parts-macros.md) §2.5) | FR-REP-026 |
| SQL projection | `api_v1_wire`, `_terminal`, `_cable`, `_conductor`, `_potential` | FR-EXT-007 |
| Manufacturing (1.0) | `WireRecord` per physical wire ID, without bridges | FR-MFG-001, FR-MFG-002 |

`api_v1_wire` columns ([17](17-extensibility.md) §6 owns the list): `id`, `number`, `kind` (wire, core, bridge),
`from_device_id`, `from_tag`, `from_cp`, `from_level`, `from_clamp`, `to_device_id`, `to_tag`, `to_cp`, `to_level`,
`to_clamp`, `potential_id`, `potential_name`, `csa`, `csa_unit`, `colour`, `colour_iec`, `wire_part`, `length_nm`,
`length_source`, `cable_id`, `cable_tag`, `core`, `pages`, `prov_csa`, `prov_colour`.

PDF, XLSX, CSV and the production package read the same row source, so the printed list and the machine file cannot disagree
(FR-REP-030, ADR-0018).

---

## 11. Performance and determinism

| Query | Policy | Budget link |
|---|---|---|
| `page_local_nets(page)` | memo per page | live highlight inside the 16 ms frame (NFR-PERF-04) |
| `stitch_graph`, `potential_partition` | memo, global | commit of a wire gesture: p99 S/M ≤ 5 ms, XL ≤ 20 ms (NFR-PERF-05) |
| `potential_flow(potential)` | memo per potential over one BFS per partition change | the same commit budget (NFR-PERF-05) |
| `physical_wires_of`, `wire_props_of` | memo per potential | profile change of "24 V DC" at XL, about 60k wires, ≤ 100 ms (NFR-PERF-07) |
| `terminal_rows`, `cable_rows` | memo per strip or cable | report pagination (NFR-PERF-10) |
| checks of §8 | online per potential, strip or cable; EW-POT-007 offline | ≤ 5 ms per rule per commit, else demoted; full check (NFR-PERF-09) |

Determinism (NFR-REL-07, FR-NUM-028) has four sources:
- union-find edges are applied in a fixed key order;
- every tie is broken by what is printed, then by ID;
- profiles reject ambiguous rows at load time;
- the drawing order of §5.2 never uses creation order.

The oracle compares memoised results with cold recomputation after every sampled transaction (NFR-REL-08). Pinned
derivation profiles keep wire numbers and properties byte-identical across EW releases (NFR-REL-09).

---

## 12. Edge cases and pitfalls

1. **Two wires on one CP pair** are two physical wires with two IDs. The clamp count is 2. They are never merged.
2. **A wire across one contact** (a jumper over a pass-through) is legal. Both sides join one potential, and flow
   treats the contact as bypassed.
3. **A junction left with two connections** dissolves into one connection, which keeps the lower ID (CI-04). The
   joined wire's number is §5.3's.
4. **Junction on junction** with disagreeing feed arms is resolved deterministically and reported (EW-POT-011).
5. **Odd chain-mode IPs.** The unpaired point keeps its wire open-ended. The wire record is marked "open end" and is
   excluded from machine export (FR-CHK-017). A point ticked Open end is that on purpose (§7.4).
6. **Wires to an external connection point** print the external target as their From end ("+J-E-206 /
   JE-N1000-03 (L)"). They are field wiring and are excluded from machine export by default.
   A placed point becomes one by the form Incoming supply (`ip.supply_in`, [§14.2](08-supply-potentials.md#142-what-comes-in-here-one-form)): the supply that
   enters a drawing set by interruption points (L1, L2, L3, N, PE from another drawing) is an external reference, no
   flag of its own. The location typed is read as every typed location is (`Session::typed_node`): its whole
   designation or a code one location alone has; a code two share is refused, and so is a path no location has. One
   transaction makes the location at the top where the text names a new one, the reference
   (reused for the same location and device), sets every point's `ip.external`, and the supply's
   `origin.source` where the project has a supply without one (an infeed that stood before it stays the origin); `remove` clears the points' `ip.external`. The
   points then pair with nothing (no EW-CORE-051); their wires are an external connection, which EW-CORE-034 asks
   to be a cable's cores.
7. **A core whose wire continues** through an IP as a `Wire` connection on another page is still a core. The `Wire`
   constituent inherits the conductor and must not override its colour (EW-POT-014).
8. **A bridge between two defined potentials** merges them and raises EW-POT-001 if their types differ. It is never
   silently renamed.
9. **Net extension stops** at disconnect and fuse terminals (PassThrough) and continues across feed-through levels
   (Short).
10. **Case and NFC.** "pe" and "PE" are duplicates only in case-insensitive projects. A Cyrillic "Р" in "PE" is
    flagged as a confusable (FR-NUM-016).
11. **A strip used by mains and control** gives all its PE wires the Mains class. Individual wires can be
    overridden.
12. **Fallback names.** Under the scheme by potential a wire of a potential that has only its fallback name prints
    no code (§5.2): name the potential.
13. **A machine without company codes** receives the base code through `export_as`. The label keeps the company code.
14. **QET imports.** A QET junction element (one terminal, three or more conductors) becomes `Junction{Dot, Star}`
    with the info EW-IMP-118 "junction wiring assumed" ([14](14-interop.md) §4.7). "2,5" with a decimal comma parses
    as 2.5 mm². "BR" is kept as a foreign code, BN proposed (EW-CORE-031, MF-11). Strips come from QET 0.100+ strip
    data or are inferred from label prefixes
    (FR-IMP-013); cables come from QET 0.200 cable data or are inferred (FR-IMP-014); both are listed for review.
15. **A spare core with one end terminated** is listed as spare with that end.
16. **Undo of a profile change** restores every derived colour in one step, because no wire stored the old value.

---

## 13. Defects prevented

The tests open the sample project (`fixtures/sample/`). The defects of the
reference drawing set that this area prevents:

| Defect | Class | Mechanism here |
|---|---|---|
| D-04 (partly) | S | one strip is one BOM row; bridges counted per group; cables are devices with parts |
| D-08 free-text wire rule | S | profile rules with provenance (§4); cover tables generated |
| D-09 missing lists and numbers | S | wire list, terminal and cable diagrams, potential overview, wire numbering (§5, §10) |
| D-11, D-12 designations | I | prevent rule at transaction end; lenient import with quick fix (§6.8) |
| D-13 N switching | C | EW-POT-013 on derived flow (§8.2) |
| D-16 FE vs PE | C | EW-POT-003 from part roles; FePe bond |
| D-17 "BR" | S + C | `ColourCode` enum; EW-CORE-031, EW-CORE-032 |
| D-19 missing cable and lengths | C | EW-CORE-033, EW-CORE-034; length sources |
| D-20 junction notation | S | junction wiring and sequence, physical wires (§3.2, §3.8) |
| D-21 PE continuity | S + C | rail bonding (§3.7); EW-POT-008 at MVP, EW-POT-007 at 1.0 |
| D-22 0V–PE by a wire | S | `Bond` with `via`; EW-POT-001 and EW-POT-002 |
| D-23 unconnected 13-14 | C | EW-POT-009 |
| D-24 five names on one net | S | canonical name and aliases (§3.5) |
| D-25 crossed supply pairs | C | `protected_by` per potential feeds the load summary (FR-REP-026) and EW-POT-018 (FR-CHK-041, 1.0) |
| D-37 profile basis | S | `basis` on every profile |
| D-38 PE smaller than line | C | EW-POT-006 |
| D-42 strip drawn twice | S | segments of one strip device (§6.7) |

