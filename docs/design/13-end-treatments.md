# Manufacturing outputs: end treatments

A chapter of [Manufacturing outputs](13-manufacturing-outputs.md): what goes on each end of a wire (a ferrule, a lug or
nothing), the rule table that decides it and the part it orders. The wires and their ends are §2 and §3 of
[13](13-manufacturing-outputs.md); a reference to §4 there reads here.

---

## 4. End treatments

### 4.1 Inputs per end

For each end the engine reads: the wire's cross-section; its conductor class, `sections.wire.class` of the wire's part
(the part the chain names, else the workshop stock's wire part of its size and colour, [07](07-symbols-parts-macros.md)
§2.5), else fine-stranded (the assumption of §4.2); the clamp of the end's CP: its kind, how many conductors it takes,
whether it takes a twin ferrule and its cross-section range (`CpData`); the other wires that land on the same CP; the
workshop settings; and an end set by hand. An external end (`ext. L1`) is made outside the project: its treatment is
`External`, printed `—`. So is the end of a pre-assembled cable at the device it belongs to
([08](08-numbering-terminals-cables.md) §7.3): the maker made it, and nothing is ordered for it. A site end (§3.2) gets
its treatment like any other; the shop does not make it.

### 4.2 The rule table

The rows are data in `ew-derive`, each with its source; the first row that matches gives the treatment. The table is
**unverified** until a panel builder confirms it against his shop's practice: an end that a row decides says
"rule (unverified)" in Properties, and a rule that reads it reports at most a warning (FR-CHK-046).

| Row | Clamp | Conductor | Treatment | Source |
|---|---|---|---|---|
| 1 | plug (a connector's pin) | any | `connector`: the connector's own contact, which comes with the connector | the clamp is a contact, not a clamp |
| 2 | ring stud | any | `ring lug` | a stud takes a closed lug (DIN 46234 ring lugs, verify) |
| 3 | insulation displacement | fine-stranded | `Unknown`: the clamp does not take it (EW-MFG-008) | IDC clamps take solid and stranded conductors only |
| 4 | insulation displacement | solid, stranded | `bare` | |
| 5 | screw, spring, push-in, or not known | a cable's shield | `bare` | this program's shop rule: a shield's end is bare, under its clamp or twisted and sleeved by hand; no ferrule is counted for it |
| 6 | spring, push-in | fine-stranded, when the shop sets "not into spring or push-in clamps" | `bare` | the clamp holds fine strands itself (its maker's data) |
| 7 | screw, spring, push-in, or not known | fine-stranded (IEC 60228 class 5 or 6) | `ferrule` of its size, or a twin ferrule by §4.3 | DIN 46228 ferrules; EN 60204-1 13.1.1 (verify the clause): the strands held together |
| 8 | screw, spring, push-in, or not known | solid or stranded (class 1 or 2) | `bare` | a clamp takes them without a sleeve (IEC 60999-1, verify) |

**Assumptions, said where they are made.** A clamp whose part has no clamp data is taken as a screw or spring clamp; a
wire whose class nothing names is taken as fine-stranded, the common panel wire. An end decided under an assumption
says so in Properties ("rule: fine-stranded wire, clamp kind not known") and in its source; the printed list prints the
treatment only.

**What the shop sets** (`WorkshopSettings`, §2.3): `ferrules`, by default no ferrule into a spring or push-in clamp
(row 6: the end stays bare) and a ferrule on every other fine-stranded end, a screw clamp's (row 7), or else a
ferrule on every fine-stranded end; `two_wires` (§4.3: two wires of one size on one clamp, a screw clamp by default,
share a twin ferrule) and the order of its stock (§4.4). The default is the owner's shop rule (2026-11-26). Fork and pin lugs are not made by this design: no
part section describes them yet.

### 4.3 Two or more wires on one clamp

**The rule per clamp**, the one place it is said. The wires whose ends land on one CP share its clamp. Pairing runs on
the ends no person has set by hand, after the table has given each its treatment:

1. **Two wires of one size get a twin ferrule** where both ends are ferrules, the clamp takes one (its part says
   `twin_ferrule`, or its part names no clamp data at all) and the shop's `two_wires` is `twin_ferrule`, the default;
   they pair greedily by size (largest first), then number, then wire ID.
2. **Else each gets a single ferrule:** wires of two sizes; a clamp whose part names its clamp (its kind, its range)
   but not that it takes a twin ferrule; the shop's `ferrule_each`.
3. **A twin is never crimped of a wire the shop makes and one made on site** (a field wire, §2.1): the shop's wire
   takes a ferrule of its own and its end cell names the other, `ferrule 0.75, grey collar · 104.8 joins it on site`; two field
   wires pair as two shop wires do. The two count as one conductor against the clamp's maximum, as their twin did
   before this rule, so that a project made before it releases as it did. The rule decides only what
   nobody set: two twin ferrules set by hand on one clamp pair with each other, whoever makes them.
4. **A third conductor** (a wire left over by the pairs) keeps its own ferrule; the clamp then holds a twin and a
   ferrule. A twin counts as one conductor: where the clamp's part names how many it takes and more land on it,
   EW-POT-010 says so, naming the clamp.

```text
for each CP with wires W (|W| ≥ 2), sorted by cross-section (largest first), then number, then wire ID:
  pairable(a, b) = both ferrule ends, equal cross-section, both made in the shop or both on site,
                   the clamp's part says twin_ferrule (or names no clamp data),
                   and the shop's two_wires is twin_ferrule
  pair greedily in that order; each pair → TwinFerrule{csa, partner}, every other end keeps its treatment
  a shop end left beside a site end of its size → joined_on_site: that wire
  conductors = |W| − pairs − ends joined on site
  conductors > the clamp's maximum (where its part names one) → EW-POT-010, naming the clamp
```

Each wire of a pair prints `twin 2.5 · 102.8`: the size and the partner's number (a core's cable and core), so the
fitter cuts both wires before he crimps them. **On the sample:** at -X1031:PE clamp a, 101.11 and 103.7 (2.5 mm²) share
a twin ferrule (rule 1): the terminal's part takes one conductor a clamp, or two in a twin ferrule, so its clamp holds
the twin as one. At -103F1:1, 101.6 and 101.12 (2.5 mm²) share a twin ferrule (rule 1): the circuit breaker's part
takes two conductors a clamp and a twin ferrule. At the earth stud -101W2 each wire takes a ring lug of its own: the
stud's clamp is a ring stud. At -104A1:L+, 101.17 and 104.8 (0.75 mm²) share a twin,
and at -X1041:1 clamp a 104.8 and 104.4 share another: the DO card's supply runs through the field strip's terminal.
The sample's field devices are wired by cables, so none of its wires is joined on site (rule 3).
### 4.4 The part of an end

A ferrule end takes the first ferrule of the workshop stock (`workshop.stock`, in its order;
[07](07-symbols-parts-macros.md) §2.5) whose section `ferrule` has no `stud`, holds the wire's size between `csa_min`
and `csa_max`, and is `twin` for a twin ferrule and not for a single one. A ring lug takes the first stock part of
section `ferrule` with a `stud` whose range holds the wire's size. Without such a part the end keeps its treatment and
has no part: the list prints the treatment, and the consumables summary counts it under its size as "no ferrule found"
([the workshop lists](13-workshop-lists.md) §3.6).

**What the end cell prints** is the treatment, its size, the part's collar colour in words where the part names one (a
code of IEC 60757, said as a word, so that it never reads as a second wire colour beside the wire's code) and, for a
twin ferrule, the partner: `ferrule 1.5, black collar`, `twin 2.5, blue collar · 102.8`, `ring lug M6`, `bare`,
`connector`, and `?` for an end the table cannot decide. The strip length is the part's `sleeve` (the From strip and To
strip columns, §3.1). A ferrule's colour is its part's: the program holds no colour table, and the shop's choice of DIN
or another colour scheme is the choice of its stock.

### 4.5 An end set by hand

In the Connections table's From end or To end cell, or in the wire's Properties (section From end or To end, rows From
end and From part, To end and To part), a person chooses ferrule, twin ferrule, ring lug or bare; an empty cell gives
the rule's own back; in the Part row, a ferrule or lug part the project holds. The choice is one `fields.set` of the
connection's `end_a` or `end_b` (§2.3) and one undo step. Properties set both ends of a wire from any of its
connections; a selection of several wires shows them read-only. The cell prints the treatment as the list does, and Properties shows the chip "set by hand" with
Reset, which clears it and gives the rule's treatment back; a rule's end says "rule (unverified)" and what it
assumed. An end set by hand takes no part in the pairing of §4.3; a
twin ferrule set by hand pairs with the other end on its clamp that is set or paired as twin.

### 4.6 The rules of the check

The rules that say before a print what the fitter would ask. They run online and in release mode ([15](15-checks-revisions-collaboration.md)
§3.1) and stand in Messages with the other findings; their words are their patterns in the rule texts.

| Rule | Says | Severity | Fix |
|---|---|---|---|
| EW-MFG-001 | How many of a cabinet's wires have no length, one finding per cabinet with the wires as its targets; raised by Check project where a panel layout gives lengths, never without a layout. A field wire and a core are not counted (the site and the cable give their lengths); a stale length is EW-LAY-011's | info, in the release check too: a wire without a length stops no release and no package, which name it (§8.6) | Route |
| EW-MFG-004 | "The marker of 104.4 at -104B1:13 does not fit its marker part: +CAB-104A1-A2:L+ needs 16 characters on a line of 12", per end | warning | Workshop stock… |
| EW-MFG-024 | "-X1011, -X1031 do not fit EW-GEN-MRK-2, which holds 1 line of 4 characters: the longest needs 5", per label set but the wire markers (§5.3), each text named once | warning | Workshop stock… |
| EW-MFG-008 | "The end of 104.4 at -104B1:13 cannot be made: a fine-stranded wire into an insulation-displacement clamp", per end | warning | Set the end by hand |
| EW-MFG-009 | "The end of 101.7 at -101F1:3 set by hand does not fit: a ferrule for 1.5 mm² on a 2.5 mm² wire" (also: a twin ferrule with no second wire; a ferrule of another collar colour than the stock's ferrule of that size), per end | warning | Reset to the rule |
| EW-POT-010 | "-X1011:PE clamp a takes 1 conductor; 2 land on it. Land one on another clamp, or give two of one size a twin ferrule.", per clamp, only where the part names its capacity; "-X1011:PE clamp a takes 0.5–1.5 mm²; 101.4 of 2.5 mm² lands on it. Land it on a clamp made for its size.", per wire, only where the part names the range | error | — |

A wire part that does not match the wire is EW-MFG-022, wires without a part are EW-MFG-023
([07](07-symbols-parts-macros.md) §2.5). Before a package, the
release check judges the project with these rules and the others (§8.6).
