# Manufacturing outputs

**Status:** Draft v0.1 · **Date:** 2026-10-18 · **Part of:** ElektraWatt design document set

**Purpose.** This document designs everything ElektraWatt (EW) hands to the panel shop: the wire list as the fitter
works from it, the treatment of each wire end, markers and the label files, the rework list after a change,
terminal-strip assembly lists, the label file's export profile, drilling and cut
data, verification checklists, the production package, the read-only wiring viewer and the as-built feedback loop. It
elaborates the MFG rows of
[02b](02b-requirements-extended.md) §6 on top of the accepted [architecture](04-architecture.md) and the
[domain model](03-domain-model.md) §17. Its governing rule is ADR-0018: one row source feeds the printed list, the
spreadsheet, the package and the machine file, so they cannot disagree.

**Contents**
1. [Scope and position](#1-scope-and-position)
2. [Concepts and data](#2-concepts-and-data)
3. [The wire list](#3-the-wire-list)
4. [End treatments](#4-end-treatments)
5. [Markers and labels](13-markers-labels.md#5-markers-and-labels)
6. [Assembly lists](13-workshop-lists.md#6-assembly-lists), with the
   consumables summary (§3.6), the order list (§3.7) and the cut lists (§9.3) in [the workshop lists](13-workshop-lists.md)
7. [Export profiles](13-package.md#7-export-profiles)
8. [The production package](13-package.md#8-the-production-package)
9. [Drilling data, hole tables and cut lists](#9-drilling-data-hole-tables-and-cut-lists)
10. [Verification checklists and assembly documentation](13-verification-as-built.md#10-verification-checklists-and-assembly-documentation)
11. [Wiring viewer and the as-built feedback loop](13-verification-as-built.md#11-wiring-viewer-and-the-as-built-feedback-loop)
12. [UI and UX touchpoints](#12-ui-and-ux-touchpoints)
13. [Outputs](#13-outputs)
14. [Edge cases and pitfalls](#14-edge-cases-and-pitfalls)
15. [Defects prevented](#15-defects-prevented)

---

## 1. Scope and position

Manufacturing data is **derived, never authored twice**. A wire's ends come from the connection graph, its
cross-section and colour from the potential-based inheritance chain, its length from what a person typed or from the
layout, the treatment of each end from a rule table over the wire and its clamp, and the text of its markers from the
tags and numbers the drawing prints. A person authors only the shop's choices (`WorkshopSettings`, §2.3), an end set by
hand, a length typed by hand and the clamp data of a part.

| Topic | Decided here | Decided elsewhere |
|---|---|---|
| Physical-wire identity, orientation (From/To) | Use only | [08](08-connections-terminals-cables.md) §3.8 |
| Effective csa, colour, wire part with provenance | Use only | [08](08-connections-terminals-cables.md) §4, [03](03-domain-model.md) §9.5, [07](07-symbols-parts-macros.md) §2.5 |
| Wire numbers | Use only | [08](08-connections-terminals-cables.md) §5 |
| The wire annotation a page prints beside a wire | How it stands to a marker (§5.1) | [08](08-connections-terminals-cables.md) §4.5 |
| Routing, the length formula, the door, bundles | The length's place in the record (§3.3) | [12](12-panel-layout.md) §8, §9 |
| `RowSet`, report kinds, printed columns, pagination, PDF, XLSX and CSV | The wire list's columns, the label files | [09](09-reports-forms-output.md) §2.3, §2.4, §3.8, §4.6 |
| Clamp data; the wire, ferrule and marker sections; the workshop stock | Which members the derivation reads (§2.2) | [07](07-symbols-parts-macros.md) §2.5 |
| The assembly list, the cut list, the consumables summary | What they read of the wire records (§2.4) | [the workshop lists](13-workshop-lists.md) |
| Tube rows | The tube markers' text (§5.3) | [11](11-fluid-power.md) §8.2 |
| The as-built archive | What the rework list compares (§3.5) | [05](05-project-format-and-persistence.md) §14 |
| Rule engine, waivers | The rules of §4.6 | [15](15-checks-revisions-collaboration.md) |
| The window | The commands and dialogs of §12 | [16](16-ux-ui.md) |

```mermaid
flowchart LR
  subgraph A["Project"]
    C["Connections, junctions,<br/>IP pairs, bonds"]
    P["Potentials, profiles"]
    T["Strips, terminals"]
    K["Cables, cores"]
    PC["Parts: clamp data,<br/>wire, ferrule, marker sections"]
    S["Workshop settings and stock,<br/>ends set by hand, typed lengths"]
  end
  C --> PW["physical_wires_of (08)"]
  P --> PW
  PW --> WR["wire_record_set()"]
  PC --> WR
  S --> WR
  WR --> WL["wire_list (09)"]
  WR --> LR["label_rows()"]
  T --> LR
  K --> LR
  LR --> LB["labels, tube_labels"]
  LB --> LF["label files, one per label set and marker part"]
  WR --> RW["rework list"]
  AR[("archive of a release")] --> RW
  T --> TA["assembly_rows(strip)"]
  WR --> WS["consumables, cut list"]
  LR --> WS
  WL --> OUT["page, XLSX, CSV"]
```

**Homes** ([04](04-architecture.md) §3.4). No crate is added for the workshop:

- `ew-derive`: the query `wire_record_set()` (§2.4), a wire's length, the rule table of end treatments and the engine
  that applies it, the marker text and the rule that shortens it, the label engine `label_rows()` and the comparison of
  two states that gives the rework list. Each reads several records, and the checks read them too.
- `ew-reports`: the columns of `wire_list`, the list kinds `labels` and `tube_labels`, the rework rows and the label
  file writer.
- `ew-checks`: the rules of §4.6. `ew-commands`: nothing new; `fields.set` writes a typed length and an end set by hand,
  `project.settings.set` the members of `workshop`.
- `ew-api`: opening the archive a rework list compares with, writing the label files, the rows of Properties and the
  editable cells of the Connections table. `ew-viewmodel` and `ew-ui`: the commands and dialogs of §12.

The label file's export profile (§7) is a member of `WorkshopSettings`. The package (§8) is composed in `ew-api` from the files the
program's exports already write; the check before it is the release check of `ew-checks` (§8.6).

---

## 2. Concepts and data

### 2.1 Vocabulary

| Term | Meaning |
|---|---|
| Wire | One conductor the fitter cuts from a reel and lands at both ends: a physical wire of [08](08-connections-terminals-cables.md) §3.8 that is no cable core. A bond wire is a wire |
| Core | A conductor of a cable: cut with its cable; the fitter treats its ends, lands them and marks them where the shop does |
| Jumper | A wire whose two ends land on one device (-101G1:+1 to -101G1:+2) |
| Bridge | A plug-in, saddle, wire or inter-level bridge between terminals of a strip: mounted with the strip, never a wire |
| End | Where a wire lands: a pin of a device, a clamp of a terminal, or an external point outside the project |
| From end, To end | A wire's two ends in the orientation of [08](08-connections-terminals-cables.md) §3.8; every list, label and rework row reads a wire the same way round |
| Site end, field wire | An end that is external, on a device of a location apart from the cabinet's (the location of a layout space), or, in a project with a cabinet, on a device that stands on the machine (an actuator, a sensor mounted on one: [12](12-placement-pages.md) §2.7) whatever its location and wherever the other end is, is made on site, not in the shop (`site_ends`). A location contains every location under it: the door at `+CAB+DOOR` is in the cabinet +CAB. Two locations are apart, with the site between them, only when neither contains the other; one that has a layout space of its own (a field box that is laid out) is a cabinet by itself and apart from the location above it (`apart`, `cabinet_of`: one rule for every reader, with or without a drawn cabinet). A single wire or a tube is made on site with a site end, or with its ends in two locations that are apart. Of these, the ends a cabinet does not hold are site ends; between two cabinets both are, and so are both where a cabinet is drawn but holds neither. In a project without a cabinet nothing says whose end is whose: the wire is then a field wire without a site end, whose ferrules the consumables count at both ends. Within one location only a drawn cabinet tells the machine apart. It is cut, laid and landed on site, at its cabinet end too (the cut list and `tube_cut_list` leave it out; the consumables hold a field wire's cabinet-end ferrule and marker). The cabinet is the one the other end is in, as Route reads it ([12-3d](12-3d-routing-thermal.md) §8.2): an end in another location that has a layout space of its own is still a site end, so a connection between two cabinets is made on site for both, at both ends. An open end (an interruption point without a partner) and an end on a device without a location are no site ends: the wire is unfinished: Route gives it no way and says why, and it is a wire without a length until it is finished or its length typed |
| Clamp | The connection point of a part a conductor goes into; its kind and how many conductors it takes are part data |
| End treatment | What the fitter puts on an end: a ferrule, a twin ferrule, a ring lug, a connector's contact, or nothing (bare) |
| Marker | The printed sleeve or clip on a wire end that names the wire or its far end |
| Wire annotation | The text a schematic page prints beside a wire: its number, cross-section and colours ([08](08-connections-terminals-cables.md) §4.5). It is no marker (§5.1) |
| Label | Any printed mark of the workshop: a wire marker, a terminal or strip marker, a cable marker, a device label, a tube marker, a plate |
| Label set | The labels of one kind (wire markers, terminal markers, …), printed on the marker part of the stock that marks them; one label file per label set and marker part |
| Export profile | How a label file is written from the labels list's rows: its columns with their headings, its delimiter and Excel or CSV; project data (§7) |
| Package | One ZIP of the workshop's files for a job, with its contents and a manifest (§8) |
| Rework list | What the fitter changes in a built cabinet between a release and now (§3.5) |

### 2.2 What the derivation reads

| Input | Source | Read for |
|---|---|---|
| Physical wires, their ends and constituents | `physical_wires_of(potential)` ([08](08-connections-terminals-cables.md) §3.8) | rows, ends, jumpers, who shares a clamp |
| Cross-section, colour, wire part | `wire_props_of(potential)` ([08](08-connections-terminals-cables.md) §4); the wire part the chain names, else the stock's of the wire's size and colour (`wire_part_of`, [07](07-symbols-parts-macros.md) §2.5) | columns, the ferrule's size, the conductor class |
| Wire number | `wire_numbers()` ([08](08-connections-terminals-cables.md) §5.2) | the No. column, markers by number |
| Tags | the device tag, `level_short_tag`, `cp_label` ([08](08-connections-terminals-cables.md) §3.8) | ends, marker texts, labels |
| Clamp data | `CpData` of the part: `clamp_type`, `max_conductors`, `twin_ferrule`, `csa_min`, `csa_max` ([07](07-symbols-parts-macros.md) §2.5) | treatment, pairing, EW-POT-010 |
| Conductor class | `sections.wire.class` of the wire's part | treatment |
| Ferrules and lugs | the workshop stock's parts of section `ferrule`: `csa_min`, `csa_max`, `twin`, `insulated`, `sleeve`, `colour`, `stud` | the part of an end, its colour, the strip length |
| Markers | the workshop stock's parts of section `marker`: `marks`, `lines`, `chars` | a label's marker part, the shortening of §5.2 |
| Typed length | `WireOverrides.length` of the wire's connections, its own first (§2.3) | length |
| Cable | the core's conductor and its cable device | the No. and the length of a core |
| Placements | the layout's placements and layout spaces ([12](12-panel-layout.md)) | the order of device labels; a site end, a door end |
| Workshop settings | `ProjectSettings.workshop` (§2.3) | treatment, marking, rounding, label files |
| A release | its as-built archive ([05](05-project-format-and-persistence.md) §14), opened read-only | the rework list's base |

### 2.3 Authored data

The shop's choices are members of the one `WorkshopSettings` ([07](07-symbols-parts-macros.md) §2.5), beside its
stock and its cut increment. Every member is optional and additive; an older build keeps it in `extra` and writes it
back.

```rust
pub struct WorkshopSettings {                 // ProjectSettings.workshop; absent: every default below
    pub stock: Vec<PartRef>,                  // the wire, ferrule, marker and gland parts the shop keeps, in its order (07 §2.5)
    pub cut_increment: Option<Nm>,            // what a piece is rounded up to, 5 mm when absent (07 §2.5; here §3.3)
    pub marking: Marking,                     // destination (default) | wire_number | both_ends | potential
    pub mark_cores: bool,                     // default false: a core is known by its colour or number
    pub mark_jumpers: bool,                   // default false: a jumper on one device carries no marker
    pub ferrules: FerruleRule,                // not_into_spring_clamps (default) | every_fine_stranded_end
    pub two_wires: TwoWires,                  // twin_ferrule (default) | ferrule_each
    pub device_labels: DeviceLabels,          // on_device (default) | on_device_and_beside
    pub label_profile: Option<ExportProfile>, // the label file's; absent: the generic one (§5.4, §7)
    pub fixing: FixingRule,                   // a fixing hole in the plate: tapped (default) | self_tapping | through (12 §10.3)
    pub rail_fixing: Option<CarrierFixing>,   // absent: M5, at most 300 mm apart, 25 mm from each end
    pub duct_fixing: Option<CarrierFixing>,   // absent: M4, at most 300 mm apart, 25 mm from each end
    pub min_web: Option<Nm>,                  // the web kept between two holes; absent: 5 mm (12 §10.5)
    pub datum: Option<Corner>,                // the corner holes are measured from; absent: bottom left (12 §2.8)
    pub door_loop: Option<Nm>,                // the loop across a door's hinge; absent: 300 mm (12-3d §9)
    pub fill_limit: Option<u8>,               // a duct's fill limit in percent; absent: 60 (12-3d §8.6)
    pub reserve: Option<Nm>,                  // what the fitter adds at each end of a routed wire; absent: 50 mm (12-3d §9)
}
pub struct CarrierFixing { pub screw: Screw, pub pitch: Nm, pub from_end: Nm }   // Screw: m3 | m4 | m5 | m6 | m8
// ExportProfile, ProfileColumn and FileForm: 13-package §7.1
pub struct EndOverride {                      // WireOverrides.end_a and .end_b: the end of this connection
    pub treatment: Option<TreatmentKind>,     // ferrule | twin_ferrule | ring_lug | bare
    pub part: Option<PartRef>,                // a ferrule or ring lug part the project holds
    pub marker: Option<EndMarker>,            // {"text": "<marker>"} | "none"
}
```

- **An end set by hand belongs to one wire** and lives on a connection no other wire stands for (an edit writes the
  first; one stored on another is read and reset there): `end_a` holds the end reached through that endpoint `a`,
  `end_b` through `b`; two wires at one clamp are two ends. Reset clears it.
- **A typed length** is `WireOverrides.length` ([03](03-domain-model.md) §9), read as every override of a physical
  wire: the wire's own connections first, then the carrier ([08](08-connectivity-wires.md) §4.1). A cell of a
  wire's row in the Connections table (its length, colour or cross-section) sets the wire's first connection that no
  other wire stands for (`WireRecord::own`, the carrier where it is the wire's own); never a star's feed arm or a
  chain's arm another wire shares. A bridge row has no Length cell to type in.
- **A wire's own values follow the wire.** Its length, colour, size, flags, shown annotation, a member a newer format
  added and each end set by hand stand once, on its own connections, an end with the clamp it was set for. After every
  command that changes the wiring, one normaliser (`own_values`, [06](06-commands-connecting.md) §3.2) restores this
  from the states before and after, whatever the command was:
  - a wire with the same two clamps as before (matched by `wire_changes`, §3.5) has the same values;
  - a wire whose clamps changed has what divides of the wires it is made from (those that lost a clamp it ends at):
    its colour, size and the other members, each end set by hand from the wire that ended at its clamp, and no typed
    length, which nobody measured. A device placed on a wire cuts it into two such wires; a deleted arm or a junction
    turned from a star into a chain makes one. Where it is made from two wires (the feed arm's wire when a device cuts
    a star's feed arm, two wires joined into one), the values of the one whose ID it keeps come first, the others,
    in ID order, fill what that one leaves unset;
  - a new wire has what the command set on its own connections: a wire drawn onto a wire takes none of its values;
  - a value on a connection several wires share stays there only while every wire through it has it, else each wire
    keeps it on its own connection. A wire left without a connection of its own (the middle wire of a chain of three
    at one junction) keeps no value of its own; its row in the table is read-only.
- The layout's reserve ([12](12-panel-layout.md) §9) joins `WorkshopSettings` with the lengths the layout computes.
- **Nothing about production status is authored in the project.** Status, actual lengths and technician actions live
  in the order folder (§11.3); the project format stays free of timestamps (ARCH §7.3).

### 2.4 Derived records

```rust
pub struct WireRecord {               // wire_record_set(): every physical wire once, in the numbering order (08 §5.2)
    pub wire: PhysicalWire,           // oriented: ends[0] is the From end
    pub csa: Option<Prov<Csa>>,       // the effective cross-section, colour and wire part with their sources (08 §4);
    pub colour: Option<Prov<ColourSpec>>,   // the part is the chain's, else the stock's of this size and colour
    pub wire_part: Option<PartRef>,
    pub number: Option<String>,       // the printed number; None for a core and a wire drawn on no page
    pub length: WireLength,           // §3.3: value() and whether there is one
    pub flags: WireFlags,             // field: an end is a site end (§2.1)
    pub ends: [EndRecord; 2],         // From, To
}
pub enum WireLength {                 // 12-3d §9; nothing is estimated
    Typed(Nm), WithCable(Id<Device>),
    Routed { length: Nm, run: Nm, door: bool },                 // a stored way that holds
    Stale { length: Nm, run: Nm, door: bool, why: StaleWhy },   // a stored way that no longer holds (12-3d §8.5)
    Missing,
}
pub struct EndRecord {
    pub treatment: EndTreatment,      // Ferrule{csa} | TwinFerrule{csa, partner} | RingLug | Bare | Connector
                                      //   | External | Unknown{reason}
    pub part: Option<Id<Part>>,       // the ferrule's or ring lug's part (§4.4)
    pub site: bool,                   // made on site, not in the shop (§2.1)
    pub treated_by: TreatedBy,        // Rule{row, assumed: Assumption} | Hand | Outside (an external end)
    pub marker: MarkerText,           // Lines(1 to 3 lines) | NotMarked(why) (§5)
    pub marked_by: MarkedBy,          // Setting | Hand
    pub marker_fits: bool,            // false: the text does not fit the wire markers' part (§5.2, EW-MFG-004)
}
pub struct LabelRecord {              // label_rows(): every label in the order it is applied (§5.3)
    pub set: LabelSet,                // WireMarkers | TerminalMarkers | StripMarkers | CableMarkers | DeviceLabels
                                      //   | TubeMarkers | Plates
    pub target: LabelTarget,          // the wire end, terminal, strip, cable, device or tube end it labels
    pub lines: SmallVec<[String; 3]>,
    pub copies: u8,
    pub marker_part: Option<Id<Part>>,    // the stock's marker that marks its set (§5.3)
    pub fits: bool,                   // false: the text does not fit the marker part (§5.2)
}
```

The types are `ew-derive`'s; the cells and words that print them are `ew-reports`' and `ew_derive::text`'s. The
consumables summary and the cut list read `csa`, `colour`, `wire_part`, `length` and `flags.field` of a wire, the
`treatment` and `part` of each end that is no site end (a twin ferrule's part once for its two wires) and the `marker_part`
of each label ([the workshop lists](13-workshop-lists.md) §3.6, §9.3). A record is never stored; a release freezes the
lists it prints into its archive (FR-REV-011).

### 2.5 Queries and freshness

| Query | Reads | Policy | Class |
|---|---|---|---|
| `wire_record_set()` | `physical_wires_of`, `wire_props_of`, `wire_numbers`, tags, clamp data, the workshop stock, settings | Memo: one value for every reader of a state (the lists, and the checks per potential and per device, which computed it again each) | I |
| `label_rows()` | `wire_record_set()`, strips and terminals, cables, devices, placements, `tube_rows`, the stock's markers | cold | I |
| the rework list | two `wire_record_set()` and two `label_rows()`, one of them read from an archive | computed when asked, in a job | II (the archive is a file) |
| `assembly_rows(strip)`, `consumables`, `cut_list` | [the workshop lists](13-workshop-lists.md) | Memo, cold | I |
| `checklist_rows(kind, scope)` | potentials, protective devices, PLC rows, the rework list | Memo | I |
| the package (§8) | the files of the exports above, on the job's copy of the snapshot | job | II (the file is outside the project) |

A Class I list is always current; nothing is updated by hand. The rework list reads a file outside the project, so it
is made when a person asks for it and is never stored.

---

## 3. The wire list

### 3.1 One list, its rows and its columns

**The wire list is one list kind, `wire_list`, and it is the fitter's sheet.** There is no second production list: a
list that repeated the wire list's rows and columns would be a copy to keep in step. A project that wants the drawing
set's list and the fitter's list apart makes two blocks of the one kind and gives each its printed columns
(Output ▸ List columns…, [09](09-reports-forms-output.md) §3.8); their title and their columns are all that makes them
two things.

**Rows.** One row per physical wire, cores included, in the numbering order of [08](08-connections-terminals-cables.md)
§5.2, from `wire_record_set()`; then a heading "Bridges" and one row per bridge: its label (BR1), its first and last
terminal, and in the From end cell its kind and span ("plug-in bridge, terminals 1–4"). A bridge has no length,
treatment or marker: it is mounted with its strip ([the workshop lists](13-workshop-lists.md) §6).

**Columns.** The key is what an export profile and the round trip address.

| Key | Heading | The cell | Printed |
|---|---|---|---|
| `no` | No. | the wire number; a core, which has none, its cable and core (`-103W1 BN`) | yes |
| `from`, `to` | From, To | the end's device or terminal (§3.2) | yes |
| `from_cp`, `to_cp` | CP at From, CP at To | the end's pin or clamp (§3.2) | yes |
| `potential` | Potential | the potential's name; a bond wire `0V ⇄ PE` | |
| `colour` | Colour | the effective colour code | yes |
| `cross_section` | mm² | the effective cross-section, a number (`2.5`): the heading carries the unit | yes |
| `source` | Source | where the cross-section and the colour come from ([08](08-connections-terminals-cables.md) §4) | |
| `via` | Via | how the wire is joined: its junction and wiring, a daisy chain, the interruption points passed | |
| `part` | Wire part | the wire part's number | |
| `pages` | Pages | the pages the wire is drawn on | yes |
| `length` | Length mm | the length in mm, a number; `cable` for a core; `—` without one; a stale length after `≈` (§3.3) | yes |
| `length_source` | Length from | typed, cable, routed, stale or missing; site for a field wire without a length of a cabinet Route has laid | |
| `from_end`, `to_end` | From end, To end | the end's treatment (§4.4): `ferrule 1.5, black collar`, `twin 2.5, blue collar · 102.8`, `ring lug M6`, `bare` | yes |
| `from_part`, `to_part` | From part, To part | the part number of the end's ferrule or ring lug | yes |
| `from_strip`, `to_strip` | From strip length mm, To strip length mm | the strip length in mm, a number: the ferrule's sleeve | yes |
| `from_marker`, `to_marker` | From marker, To marker | the end's marker text (§5.2), its lines joined by ` / `; empty where the end carries none | yes |

A block without columns of its own prints the fitter's columns, those marked "printed", in this order: No., From, CP at
From, To, CP at To, Colour, mm², Length mm, From end, From part, From strip length mm, From marker, To end, To part, To
strip length mm, To marker, Pages (`ReportKindDef::printed`, [09](09-reports-forms-output.md) §3.8); Output ▸ List columns…
ticks the engineering columns (Potential, Source, Via, Wire part, Length from) into a block's print.

**Each end on a line of its own.** The fitter's columns do not fit one line of a sheet at a size a person reads, so
the page of a block without columns of its own prints each wire on two lines, the From end above the To end
(`ew_reports::per_end`): No., an End column ("From", "To"), Device and CP, then Colour, mm² and Length on the first
line, then the end's Treatment, Part, Strip length mm and Marker, then Pages on the first line. A From column names its
To column (`ColumnDef::other_end`) and the heading both print under; a row takes two of the sheet's rows, so a page
never splits a wire. The fitter makes one end, then the other, each from one line; laid out as two lines per wire, the
wire above and its two ends' work under it, a column meant two things by its line, and was the slower to read. A block
with columns of its own prints a wire on one line.

**How to read it, where the fitter starts.** The first page of a block without columns of its own prints above its
first wire, a line each, how to read the papers (`ReportKindDef::head`, the wire list's `reading_notes`). A line
stands only where it is true of the project: what Length holds, by the lengths it prints (a routed one the way and
the reserve at each end, the door loop too where a way crosses a hinge, from the project's settings,
[12-3d](12-3d-routing-thermal.md) §9; a typed one as typed), what `≈` and `—` mean where a length prints them, what a
marker says by the project's marking and which wires carry none where the project has them (§5.1), the key of the
colour codes its wires print, each code with its words in the project's language ("Colours: BK black, DBU dark blue,
GNYE green-yellow": an IEC 60757 code by its word, two joined by a hyphen, a company code by the base and the shade
its colour profile declares), which side of a terminal is the cabinet's and which the field's in the terminal
diagram's words where it has strips, and with them once that the wire list's clamp a is Side 1 and b Side 2
("-X1:3/a"), the multi-level deck convention (`Level 1` = upper deck, `Level 2` = lower deck,
`Level 3` = bottom deck) printed once when multi-level terminals exist (and likewise in the `Terminal diagram` head),
what is made on site where a single wire or a tube has an end in another location or on the machine
(naming wires, tubes, or both, never triggered by cable cores alone; the whole wire or tube, its cabinet end too: the
cut list leaves it out and the consumables hold a field wire's cabinet-end ferrule and marker; a shop wire's end beside it says that
it joins on site, §4.3), and the order of the work (drill, mount, cut, wire, mark). **The sides are said from where
each strip's wires go**, per strip with terminals of the cabinet the package builds (a strip of a location fitted
elsewhere, `fitted_elsewhere`, is not named), as [08-terminals](08-terminals.md) §6.3 reads them (*One reader*): the
field is the side the wires to the field lie on, the cabinet's wiring the side only wires within the cabinet lie on; what
no wire tells (a strip without a wire, devices without a location) is what the strip's field side setting says, and the
legend reads the setting there and only there. One sentence per kind,
naming its strips unless every strip is of one kind ("On -X1011, -X1031 and -X1041 Side 1 (clamp a) is the cabinet's
wiring and Side 2 (clamp b) the field. On -X1021 both sides are the cabinet's wiring."): the cabinet's wiring on one
side and the field on the other, with "with wires of the cabinet on it too" where some terminals of the field's side feed
the cabinet; both sides the cabinet's, only where both carry the cabinet's wires; the field on
side 1 of one terminal and on side 2 of another, which says that the field side differs per terminal and that the CP
column gives each wire's clamp (a on side 1, b on side 2); the field on both sides of the same terminals; and, where
the setting gives the side without a wire what the wires make of the other, the wired side as wired and the other as
having no wire. The label files say where each label goes (Contents, [13-package](13-package.md) §8.2). The package's
Contents holds the same lines, without how a marker of two lines is written on a paper. None names a thing of one
project but the strips a sentence of the sides names.

**The files.** Export list… and the package write the columns the page prints, one row per wire, for people: the Excel
file in the project's language without the round trip's `id` column and hidden sheets
(`ew_api::output::list_output`, `ew_reports::xlsx::list_xlsx`), the CSV in English. `ew export report --kind wire_list`
and Export table… hold every column in the order of the table, with the IDs a table read back needs. The Connections
navigator in table mode has every column; it opens with No., From, CP at From, To, CP at To, Colour, mm², Length, From end and To
end, the left column of the window widening to show them, and its column chooser adds the others. Length, From end, To end, From marker and
To marker are editable there (§12).

### 3.2 The end

- **A device end** is the device's tag and its pin, as the drawing names them: `-101Q1` and `1`. A pin the device has
  twice prints its number as the drawing's labels do: `+#1`, `+#2`.
- **A terminal end** is the terminal's tag, which holds the strip and the terminal (`-X1011:L1`; a level of a block with
  a number of its own prints that number, [08](08-connections-terminals-cables.md) §6.3), and its clamp: the clamp's
  letter where the part names clamps (`a`), else the CP's designation (`1`). The fitter reads strip, terminal, level
  and clamp from two cells.
- **An external end** prints `ext.` and the point's name (`ext. L1`), no pin: it is made outside the project.
- **The From end comes first**, by the orientation of [08](08-connections-terminals-cables.md) §3.8, on every list,
  label and rework row, so that a wire never reads reversed between two sheets.
- **A tag prints without the structure its two ends share.** Inside one location a wire reads `-104A1-A2` to
  `-104E1`; where its ends lie in two locations each end prints its own, `+FLD-104B1` and `+CAB-104A1-A2`, so the list
  says that the wire leaves the cabinet and where it goes. Such an end, outside the cabinet's location, is a site end
  (§2.1): the wire is cut on site, so the cut list leaves it out and the consumables count no metres of it
  ([the workshop lists](13-workshop-lists.md) §3.6, §9.3); the site lays and lands the whole wire, its cabinet end
  too, and the consumables hold that end's ferrule and marker for it. An end prints its location only where the
  other end has one of its own: a device without a location is no site end, so a wire from `+CAB-101F2` to a device
  without one reads `-101F2` to `-102K2`, not as if it left the cabinet; its length is missing until the device has
  its location, and the cut list and Contents say so.
- **A door end** (a device placed in the door, [12](12-panel-layout.md)) prints `(door)` after its tag, so that the
  fitter takes the wire through the hinge loop.
- **A core** is a row of the wire list: the fitter treats, lands and (where the shop does) marks its ends. It is cut
  with its cable, which the cable list and the cut list carry; its Length cell says `cable`. **A cable's shield**
  prints the colour and the cross-section its cable's part states for it, as the cable overview does, and nothing
  where the part states none: no rule, default or built-in gives it one; its ends take no ferrule (§4.2, row 5).

### 3.3 Lengths

| `WireLength` | When | Length | Length from |
|---|---|---|---|
| `Typed(n)` | a constituent connection carries `WireOverrides.length` | n, as typed | typed |
| `WithCable(cable)` | the wire is a core | `cable` | cable |
| `Routed{length, run}` | the wire has a stored way that holds | L | routed |
| `Stale{length, run, why}` | the wire has a stored way that no longer holds | `≈` L | stale |
| `Missing` | none of these | `—` | missing; site for a field wire |

The table is [12-3d](12-3d-routing-thermal.md) §9's, which makes L from the stored way's run, the reserve at each end and
a door way's loop; nothing is estimated. **Rounding happens once**: a length the program computes is rounded up to the project's cut increment
(`workshop.cut_increment`, 5 mm when absent) in `wire_record_set()`, and a typed length prints as it was typed. The
list, the labels, the cut list and the package read the record and never round a wire's length again.

A length is typed in the Length cell of the Connections table or in the wire's Length row (Properties), in mm or with
its unit ("2 m"); an empty value clears it. Properties says where a length comes from in words: "Typed by hand", "Cut
with its cable -103W1", "No length: type it here, or the fitter measures the wire" (a text by key with its arguments,
[04](04-architecture.md) §18). Where a length is asked for or can be computed, EW-MFG-001 (§4.6) says how many wires
have none; in a project without a panel layout the wire list prints — and no rule reports it.

### 3.4 Order and grouping

The list is in the order of the wires ([08](08-connections-terminals-cables.md) §5.2): the page of the From end, then the
number, a row without a number after the numbered of its page. A block may group it by the device or strip of the From end (its `group` member,
[09](09-reports-forms-output.md) §3.3), with a heading per device, for a shop that wires device by device.

### 3.5 The rework list

**Between which states.** The project as it is now and a release: by default the last released revision, whose archive
the program finds where the project keeps its archives ([05](05-project-format-and-persistence.md) §14.2), or an
archive file the person chooses: a release's archive, or the project's own archive (`.ewz`), exported before a change
that needs no release. The archive opens read-only; `wire_record_set()`, `tube_rows()`, `label_rows()`, the part
lines of every device, what each sits on, the plugs and the bus lines run on both states, and so do the layout and the
settings of the devices ([the cabinet in the rework list](13-rework-cabinet.md)).

**Which wire is which.** A wire of now is the wire of the release with the same ID; a wire whose carrier changed (a
junction edit) is matched by its two end CPs, so it is not pulled and added again. The same matching gives the wire
numbers before and after a change that a preview lists ([16](16-ux-ui.md) §7.6): one function of `ew-derive`. A tube
and a bus cable are matched the same way, a bus cable also by the cable that carries it, and a device by its ID.

**The same wire for the fitter.** A wire of the release that is gone and a new wire are one wire to the fitter when
both are numbered and they have the same cross-section, colour and wire part and exactly one end on the same CP: a
person deleted the wire and drew it to another pin, and the fitter loosens one end and lands it there. The number the
program gave is no part of it: a wire drawn again takes the next free number of its page ([08](08-numbering-terminals-cables.md)
§5.3), and where its marker prints the number, the row says to mark it anew. A number of one's own names the wire:
where either carries one, the two must print the same number. The rework list reads them as a
kept wire (`ew_derive::rework`, the one place), so the row is a Move end. A moved end of a kept wire whose cut length
is now longer than the wire's by more than the workshop's Reserve per end is a Replace instead, which says by how much
the wire is too short; where either length is not known (none, or "≈" on a way that no longer holds) the end is moved,
and where the new one is not known its Because says so ("the new way's length is not known: check that the wire
reaches"). The same rule holds for an end whose device moved
([the cabinet](13-rework-cabinet.md) §3.5.3 rule 5). A new wire takes the first such
wire gone, in the release's order; a cable's core has no number and is never joined so. The preview's numbers (above) keep the
plain matching. Everything that compares the two states by wire reads these pairs: a twin ferrule's partner is the
same wire in both states, so the untouched partner of a wire drawn anew at a twin clamp has no row.

**The order of work.** The rows stand in the order a fitter works, each step under a heading with its rows' count, and
the list's first line says so: 1. Drill and mount (Make holes, Mount, Move, Slide, Move device, Move terminal, Mount
device, Add terminal, Add cable); 2. Pull, take out and exchange (Remove device, terminal and cable, Take out, Replace
and Replace device, terminal and cable, Close hole, Change parts, Unplug, Pull, Pull bus cable, Pull tube); 3. Move and
re-make ends (Change core, Move end, Move plug, Re-make end, Check length); 4. Add and replace (Replace, Replace tube,
Add, Add bus cable, Add tube, Plug in); 5. Mark and set (Re-mark, Re-label, Check setting). Within a step the rows follow the table below, then the numbering order of the state each row prints. The
steps are `ReworkStep`, declared once with the actions they hold.

**What a row says.** One row per thing the fitter does. The rows of the metal (Make holes, Mount, Move, Slide, Take out,
Replace and Close hole of a rail or a duct), of a device or a terminal that stands elsewhere and of a setting are
[the cabinet's](13-rework-cabinet.md) §3.5.3; the others:

| Action | When | The Change cell |
|---|---|---|
| Remove device, Remove terminal, Remove cable | a device label, terminal marker or cable marker of the release is gone, or the device is now not fitted; a strip that comes out is one Remove device | a device: where it stood in the release (below); a strip also what it holds, as Mount device says it; else — |
| Replace device, Replace terminal, Replace cable | a kept device has another part of its own (another number, or another manufacturer's part of the same number; a manufacturer with another name is the same one) | `part EW-GEN-MCB-1 → OWN-MCB-C16`, every other part that comes or goes, and its label's new text |
| Move device, Move terminal | a kept device is in another location, or sits on another device or at another place of it: a sensor on another cylinder or at another position, a valve at another valve position, a module in another slot, a terminal on another strip | `location +CAB → +FLD`; `on -201M1, retracted → on -201M2, retracted`; `on -201K1, position 2 → on -201K1, position 5` |
| Change parts | a kept device has other parts beside its own (a second part, an accessory, a bridge of a strip), got or lost its own, or a port of it is closed another way | `fit 2 × BLOCK-1`; of a part with a place of its own that place, `LMP-22 goes here: Door, page 904 · …`, `LMP-22 comes off here: …`; `take off the bridge 1, 2 (EW-GEN-BRG-2)`; `take its part OLD-1 off`; `at -201Q1:3: plug → silencer` |
| Unplug | the plug of a device comes out of its input and goes into no other | `plug out of I0.3 at -201K1` |
| Pull, Pull bus cable, Pull tube | a wire, a bus cable or a tube of the release is gone | a wire, a bus cable: —; a tube: what it is, `PU 6×4 BU, EW-GEN-TUB-6` |
| Change core | a kept wire runs over another core | `core 2 → 3`, with the cable where it is another one; both its markers are printed anew |
| Replace, Replace cable, Replace tube | a kept wire changed its cross-section, colour or wire part (one name for another), became a core or was one; a wire, a cable or a tube is too short for an end that moved or whose device did | `size 1.5 → 2.5 mm²` and every other change; a moved end of a replaced wire as `end -104A1-A1:2 → -104A1-A1:4: a new wire is cut, both its ends made and marked anew`, as the labels of the change print both its markers |
| Replace tube | a kept tube changed its size, material, colour or part | `tube PU 6×4 BU, EW-GEN-TUB-6 → PU 8×6 BU, EW-GEN-TUB-8` and every other change |
| Move end | an end of a kept wire, bus cable or tube lands on another CP | `end -104A1-A1:2 → -104A1-A1:4, the end at -X1041:2/a stays; it keeps its ferrule 0.75, grey collar and its marker`, then how the moved end is made anew and the markers that follow (a Re-make end and a Re-mark change at its new CP) |
| Move plug | the plug of a device goes from one input to another | `plug I0.3 at -201K1 → I0.5 at -201K1`; its lead must reach there |
| Re-make end | an end's treatment or part changed; a tube's end: its fitting or tee; a bus cable's end: its plug | `at -104E1:X2: twin 0.75 · 104.7 → ferrule 0.75`; `fitting at -201M1:1: — → EW-GEN-FIT-6` |
| Check length | the length changed; of a tube or a cable only a length a person typed (nobody cuts to an estimate); or an end of a wire, a cable, a bus cable, a tube or a plugged device's lead stands on something that moved ([the cabinet](13-rework-cabinet.md) §3.5.3 rule 5) | `length 600 → 650 mm`; else — |
| Re-mark | the text of a marker at an end of a wire or tube changed | `marker at -101Q1:1: -X1011:L1 → -X1012:L1` |
| Re-label | a device, terminal, strip or cable label's text changed, or a plate in the door has another text, is new or is gone at a kept device | the old and the new text |
| Mount device, Add terminal, Add cable | a device label, terminal marker or cable marker is new; a strip whose first terminals are new is one Mount device, and Add terminal is for a terminal that goes into a strip the release had | a device: where it goes (below), "place missing" where the layout gives a device, or a part of it with a place of its own, none, "in +FLD" or "on the machine" outside the cabinet; a strip: also `terminals 1 to 8, 8 in all; End bracket: 2 × BRK-6; End plate: 1 × PLT-2`; a terminal: `after -X1021:8`; a cable: — |
| Add, Add bus cable, Add tube | a wire, a bus cable or a tube is new | a wire: —; a bus cable: its plugs; a tube: what it is |
| Plug in | a plug goes into an input and came out of none, also that of a new device | `plug into I0.5 at -201K1` |

A device stands when it is in both states: one that gets its first part or loses its last is not mounted or removed, its
parts changed. A **plug** is a channel whose target a person named and at whose pin no wire lands (a sensor plugged into a
valve terminal); a wired channel's target is a statement about the wiring, whose wires have their rows. A bus line whose
cable goes in or comes out with it is that cable's row, which says between which ports. What hangs on a device that moved
to another location goes along with it, and a cable's ends say where it lies: neither has a row of its own. A location with
another name is the same location. A module put in before others shifts their slots; only one whose order among the kept
modules changed is moved.

A row with several changes takes the first action of the table that applies and lists every change. The columns are
Action, the wire list's printed columns but Pages (§3.1: No., From, CP at From, To, CP at To, Colour, mm², Length), then
Change and Because, then what the wire list prints of the two ends (From end, From marker, To end, To marker and the
others); a pulled wire or tube prints as the release had it, every other row as
it is now. A tube prints its number, its ports, colour, length, fittings and markers in the same columns; its size stands
under Change, since the mm² column holds a cross-section.

**Where a device goes or stood** is said in the words of the assembly list ([the workshop
lists](13-workshop-lists.md) §6.1), from `device_places` in the state the row prints: "Rail 2 · Mounting plate, page
902 · 100–125 mm from its left end", "Door, page 904 · X 360, Y 560 mm from its bottom-left corner, in hole
H5", one place per placement.

**Because** says why a row is there where nobody changed its wire by name, a thing of its own beside the change:
`ReworkItem::reasons`, which `ew-derive` derives from the two states, never from the commands that were run. A row a
person made by name (a size set on the wire's own connection, an end or a length set by hand, a wire moved) has an
empty Because cell. Each reason is a cause the two states show; a change whose cause they do not tell apart (a twin
partner that is a cable's core, which has no number to name it by) gets none rather than a guess. The causes:

| Row | Cause | Because |
|---|---|---|
| Replace | a size or a colour not set on the wire's own connection | "its size is set on a connection it shares with 104.4", "its potential 24V sets its size", "the project's wiring rules give its size", "its cable -103W1 gives its size" (the colour alike) |
| Replace | a wire part not named on the wire | "its wire part is set on a connection it shares with 104.4", "its potential 24V sets its wire part", "the project's wiring rules give its wire part", "the workshop's Stock gives its wire part by its size and colour"; where the stock has none of the wire's size and colour, "no wire part of the workshop stock matches 4 mm² DBU, so the lists name no part for it", the fact the package's line of the wire list names (13-package §8.5); a wire with neither a size nor a colour, "it has neither a size nor a colour, by which the workshop stock gives a wire part, so the lists name no part for it" |
| Replace | a moved end the wire no longer reaches | "it is 15 mm too short to reach -104A1-A1:3: a new wire is cut" |
| Move end | a moved end whose new length is not known | "the new way's length is not known: check that the wire reaches" |
| Move end, Move plug, Check length | an end of a tube, a cable, a bus cable or a plugged device's lead that moved, or whose device did, and whose new length is not known | "the new way's length is not known: check that the tube reaches", "… the cable reaches" |
| Re-make end (the end on the same clamp, not set by hand; the wire's own size and wire part kept, which re-make it in the row itself; its colour does not) | its twin partner of the release pulled, moved off the clamp or of another size | "its twin ferrule's partner 104.9 at -104A1:M is pulled", "… changed size", "… no longer lands on -104A1:M" |
| | its twin partner of the release still on the clamp, one of the two now made on site and the other in the shop (§4.3 rule 3) | "its twin ferrule's partner 104.8 at -104A1:L+ is made on site, this wire in the shop", "this wire is made on site, its twin ferrule's partner … in the shop" |
| | a new partner that did not land on the clamp in the release | "104.7 now lands on -104A1:M as well" |
| | a new partner already on the clamp, of another size than it was, or freed: its own partner of the release pulled, moved off or resized | "its twin ferrule's partner 104.7 at -104A1:M changed size", "104.9, which shared a ferrule at -104A1:M, is pulled", "… no longer lands there", "… changed size" |
| | none of these: the workshop's Ferrules or Two wires in one clamp, or the clamp's part, where they changed | "the workshop's Two wires in one clamp changed", "the part at -104A1:M says other things of its clamp" |
| | the same treatment with another part | "the workshop's Stock changed" |
| Move end | off a device that is gone | "-104E2 is removed" |
| Check length (a length no person typed, of a wire whose ends stay: a moved end's new length is its row's own change) | the way no longer holds; the way laid for the release's wiring gone; a way where there was none; another run or door crossing; a workshop setting the length is made with | "its way no longer holds: …" (the stale way's reason, [12-3d](12-3d-routing-thermal.md) §8.5), "its way was laid for the wiring of the release: Route lays it again", "Route laid its way", "Route laid its way again", "the workshop's Reserve per end changed" (Door loop for a way into a door, Cut to, by name) |

**What it does not report**: a wire that only moved on a page or took another route, a new number while no marker
changes (with destination marking a renumber needs no work; a twin ferrule is compared by its partner wire, not by the
partner's number), a change of source that keeps the value (a size that
moves from the wire to the profile), a potential renamed while no marker names it. These are no work. Nor is a wire or a
tube whose part has a name now where the release named none, in the size and the colour it had (`NotListed::PartNamed`).

**What it compares** is decided for every kind of record the format has (`ew_derive::rework_scope`), so that a change
nobody thought of is not silent: a kind gives rows, or the list names it as not compared, or nothing of it is in the
cabinet or on the machine. A label or a marker is compared by its text, whatever record changed it. One test walks every
kind of the format, changes a record of each kind that gives rows and fails for a kind without a decision or without its
row here.

| Kind of record | What a fitter sees of it | Decision |
|---|---|---|
| `device` | the device, its parts, its glands and accessories, its location, what it sits on, a terminal's strip, a cable's typed length, its label | rows: Mount, Remove, Replace, Move, Change parts, Check length, Re-label, Check setting. A device without a part has its Mount and Remove too. Not compared: where an end plate or a partition stands in its strip |
| `function` | the closure of a port | rows: Change parts; Check setting (a bus port's address and termination) |
| `connection` | a wire, a core, a bridge, a bus cable with its plugs, a tube with its fittings | rows: Pull, Add, Replace, Change core, Move end, Re-make end, Check length, Re-mark, Change parts (a bridge), Check setting (a plug's termination switch). No work in the cabinet: a part that is only named now. A test walks the kinds: one with a length has its row where an end's device moved |
| `junction` | the ends its connections make; a tee's part | rows: Move end, Re-make end |
| `conductor` | the core: its name, colour and cross-section | rows: Change core, Replace |
| `channel` | the plug in it, and its lead | rows: Unplug, Move plug, Check length, Plug in. No work in the cabinet: its address, which the PLC program takes |
| `device_link` | the cylinder a sensor sits on, and its position there | rows: Move device. A valve that drives a cylinder does so by its tubes |
| `part` | what a part prints and whose it is | rows: Replace device, Change parts, Replace, Replace tube, Re-make end |
| `manufacturer` | nothing: a maker's name; which maker a part is of is the part's | no row |
| `project`, `potential_def`, `medium`, `medium_def` | the size, colour and part a wire or a tube takes from a setting, a potential or a medium; the length allowance | rows: Replace, Replace tube, Re-make end, Check length, Re-mark, Re-label |
| `committed_route` | the length of the wire | rows: Check length. Another route of the same length is no work |
| `structure_node`, `section`, `structure_box`, `page`, `representation` | the location a device takes from it; the numbers its page gives | rows: Move device, Re-mark, Re-label |
| `enclosure` | the cabinet | rows: Mount, Remove and Replace device, Make holes (new metal) |
| `mounting_surface` | a mounting plate, a door, a side | rows: as the enclosure. Not compared: the side a door hinges on; its earth bond |
| `carrier` | a rail, a duct | rows: Mount, Move, Take out, Replace, Make holes, Close hole. Not compared: its earth bond |
| `surface_feature` | a hole by hand, a gland's hole | rows: Make holes, Close hole |
| `placement` | where a device, or a part of it with a place of its own, stands, and the holes of its part | rows: Slide, Move, Mount and Remove device, Change parts, Make holes, Close hole. Two tests walk the placements: each that is new, gone or elsewhere has its row |
| `layout_space` | nothing: a cabinet's name | no row |
| `plc_config_project`, `plc_profile`, `logical_net`, `physical_net` | addresses and network settings | no work in the cabinet: the PLC program takes them |
| `external_ref`, `bond`, `page_item`, `report_block`, `macro_instance`, `revision`, `waiver`, `import_lineage`, `exchange_record`, `foreign_id`, `import_run`, `conflict`, `symbol`, `fndef`, `form`, `macro` | nothing: the drawing and its records; the wire of a bond is a `connection` | no row |
| `net_def`, `placeholder_group`, `route_override`, `routing_path`, `comment`, `transmittal`, `machine_profile`, `label_profile` | nothing: reserved, no project holds one | no row |

What is not compared (`NotListed`) and what is no work stand on the list in one line, made of the decisions
(`rework_not_listed`): under the dialog's rows, as the second heading row of the exports, and also where the list has no
row, which therefore says that it has no work and not that nothing changed. Before it stands each cabinet and face the
release has no layout of ([the cabinet](13-rework-cabinet.md) §3.5.5).

**Where it goes.** The Rework list… dialog opens with the order of work, one line per step with the step's work counted
("1. Drill and mount: holes to make for 2 items · 1 rail or duct to mount · …", a step without work "nothing"; a Re-mark
by its markers, one or two to a row), then shows each step's heading and under it each
row's action and wire (No., From, CP at From, To, CP at To, Colour, mm², Length) and its change, which takes the rest of the dialog's width, with
"Because: …" under it in the change's own type and colour, since it is read as the change is ([16a](16a-design-language.md)
§4: `type.body`, `color.text.primary`); the ends' treatments, parts, strip lengths and markers are the export's, and the
change names those that change. It exports the rows as XLSX and CSV through the list's writers, the order of work and
each step as a heading row (`heading` in the CSV's first column, as the wire list's headings are); the Excel file prints as
the dialog reads ([the cabinet](13-rework-cabinet.md) §3.5.4);
Labels for these changes… writes the label files of the change only: what is new or replaced, and every text that is new (§5.4). A rework list
is not a page of the drawing set: it compares with a file outside the project.

### 3.6 Consumables summary (FR-MFG-049)

In [the workshop lists](13-workshop-lists.md) §3.6.

### 3.7 The order list (FR-REP-025)

In [the workshop lists](13-workshop-lists.md) §3.7.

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

---

## 5. Markers and labels

In [markers and labels](13-markers-labels.md) §5: marking (§5.1), the marker text and the rule that shortens it
(§5.2), the label engine (§5.3), label files and the export profile (§5.4).

---

## 6. Assembly lists

In [the workshop lists](13-workshop-lists.md) §6: the content (§6.1), the rail cut length (§6.2) and what the check
says (§6.3).

---

## 7. Export profiles

In [the label file's export profile and the package](13-package.md) §7: what a profile is (§7.1), the form of a file
(§7.2), where it is seen and changed (§7.3), and what is not built: presets and a wire file for a machine (§7.4).

---

## 8. The production package

In [the label file's export profile and the package](13-package.md) §8: what it is (§8.1), its members (§8.2), the manifest (§8.3),
draft and release (§8.4), where it is in the window (§8.5), the check before export (§8.6), without personal data
(§8.7), the same bytes (§8.8), homes and the licence (§8.9).

---

## 9. Drilling data, hole tables and cut lists

The hole table and the drawings for drilling (§9.1, §9.2) are in [holes and the drawings for drilling](13-drilling.md);
the cut lists (§9.3) in [the workshop lists](13-workshop-lists.md).

### 9.3 Cut lists (FR-MFG-030)

In [the workshop lists](13-workshop-lists.md) §9.3.

---

## 10. Verification checklists and assembly documentation

In [verification and the as-built loop](13-verification-as-built.md) §10: EN 60204-1 clause 18 (§10.1), IEC 61439-1/-2
clause 11 (§10.2), the format, sign-off and disclaimer (§10.3), and the as-built package, marking and declarations
(§10.4).

---

## 11. Wiring viewer and the as-built feedback loop

In [verification and the as-built loop](13-verification-as-built.md) §11: the read-only viewer (§11.1), lookup codes
(§11.2), the order folder and status log (§11.3), back into engineering (§11.4) and the as-built package (§11.5).

---

## 12. UI and UX touchpoints

The panel builder of [vision](00-vision-and-scope.md) who wires his cabinets himself or hands the lists to a fitter. The
workshop has **no workspace of its own**: what it needs is a list page, the Connections navigator in table mode,
Properties, two dialogs and Messages, each where the program already puts its kind of thing. Layout details belong to
[16](16-ux-ui.md) and [16a](16a-design-language.md).

**The first job.** (1) The schematic is checked; Output ▸ Workshop ▸ Wire list opens page 907: per wire its ends,
colour, size, length, each end's treatment (`ferrule 1.5, black collar`, `twin 2.5, blue collar · 102.8`) and markers (`-101Q1:1`).
(2) A ferrule he did not expect: in the Connections table the cell is grey, and the wire's Properties say why ("rule:
fine-stranded wire, clamp kind not known"). (3) A PE wire takes a lug: the To end cell ▸ Ring lug; the cell turns to
the text colour and Properties show "set by hand" with Reset. (4) His shop marks with wire numbers: Output ▸ Workshop
▸ Workshop settings shows Project properties ▸ Workshop; Marker text ▸ Wire number at both ends, and the markers
follow. (5) Three long wires get a length in the Length cell of the Connections table; the others print — and the fitter
measures them. (6) He prints 907. (7) Output ▸ Workshop ▸ Labels… lists one file per label set and marker part with its
count; Export writes them ("Wrote 6 label files to Labels.", Open folder); his label program maps Text 1 once. (8)
Output ▸ Workshop ▸ Package… writes the drawings, these lists, the label files and the drawings for drilling as one
file for the shop, a draft while the revision is open (§8.5).

**The tenth job.** His basic project carries the stock, the workshop settings and his label file's profile: he writes
the package and hands it over.

**The day after.** Before delivery the list and the labels follow the change; he prints again. After a release,
Output ▸ Workshop ▸ Rework list… compares with it ("1 device to remove, 3 wires to pull, …"); Export… gives the fitter
the sheet, and Labels for these changes… only the new and changed labels.

| Touchpoint | Behaviour |
|---|---|
| Output ▸ Workshop ▸ Wire list | Opens the first page of the project's wire list; a project without one opens Report block… on that kind, as Assembly lists, Cut list and Consumables beside it do ([the workshop lists](13-workshop-lists.md)) |
| The wire list's pages | §3.1; Output ▸ List columns… chooses the printed columns of the list on show |
| Connections navigator, table mode | Every column of §3.1. Length takes a length (§3.3); From end and To end a treatment or the rule's (§4.5); From marker and To marker a text, "none" or the setting's (§5.1). A value set by hand prints in the text colour, a derived one in the secondary colour ([16a](16a-design-language.md) §6.21); each edit is one `fields.set` and one undo step |
| Properties of a wire | Length, with a chip that says where it comes from (§3.3); sections From end and To end, each named by its place ("From end · -X1011:L1 a"), with the rows End, Part and Marker; a derived value's chip says why ("rule: fine-stranded wire, clamp kind not known"), a value set by hand has the chip "set by hand" and Reset |
| Project properties ▸ Workshop | Beside Cut to and the stock ([07](07-symbols-parts-macros.md) §2.5), the rows Marker text, Mark cable cores, Mark jumpers, Ferrules, Two wires in one clamp, Device labels, Fixing holes (Tapped, Self-tapping screws, Through, with a nut), Rail fixing and Duct fixing (each a screw, at most how far apart and how far from each end), Web between holes, Measured from, Reserve per end, Duct fill limit and Door loop ([12-3d](12-3d-routing-thermal.md) §12.5), and Label file (the profile's summary; Change… opens the form of §7.3). Each change is one `project.settings.set` and one undo step; Output ▸ Workshop ▸ Workshop settings shows these rows |
| Output ▸ Workshop ▸ Labels… | A form dialog: which labels (all, or those changed since a release), one row per file with its label set, marker part and count, a tick each; the label file's profile on one line (its form and columns, "Excel · Text 1, Text 2, Text 3, Copies, For") with Change… (§7.3); the folder. A line under the files names the findings of the labels ("1 marker does not fit its marker part") with Show. Export writes the files as a job; its toast names the folder with Open folder |
| Output ▸ Workshop ▸ Rework list… | A dialog: Compare with (the released revisions whose archive is found, newest first; Archive file…), one line that counts the work ("1 device to remove, 3 wires to pull, …"), the rows of §3.5, Export… (XLSX or CSV) and Labels for these changes…. Without a release: "This project has no released revision yet: the rework list compares with a release. Release it on the Check tab, or choose an archive file". A release whose archive is not found is said as what it is: "V1.0 is released, but its archive, V1.0.ewarchive, is not in the folder beside the project: choose it with Archive file…"; a release record that names its archive by a path, not by a plain file name, is said so and nothing is read |
| Output ▸ Workshop ▸ Hole tables, Drilling… | The hole table page and the drawings for drilling (§9) |
| Output ▸ Workshop ▸ Package… | The dialog "Package for the workshop" in two panes: on the left the members, a tick each and what each holds; on the right, always in view, what the check before export found (each finding with Show and its fix, the wires without a length among them), the revision and whether the package is a draft, and Without personal data; below, the file; Write draft package or Write package runs a job (§8.5) |
| Messages | The rules of §4.6 with their fixes |
| Draw ▸ Annotation | The drawing's wire annotation tool (§5.1); its project setting reads Wire annotations |

**Command line.** `ew export wires` writes the wire list (every column); `ew export labels --dir <folder> [--format
csv|xlsx] [--since <revision> | --archive <file>]` the label files; `ew export rework [--since <revision> | --archive <file>] [--format
csv|xlsx] --out <file>` the rework list; `ew export report --kind labels` the labels list. `ew export package`
is §8.5's and the drilling export §9's.

---

## 13. Outputs

| Output | Format | Rows |
|---|---|---|
| Wire list (folio 907 of the standard layout) | PDF pages, XLSX, CSV | `wire_list` over `wire_record_set()` (§3) |
| Label files | Excel or CSV by the label file's profile, one per label set and marker part | `labels` over `label_rows()` (§5, §7) |
| Labels list, tube labels | PDF pages, XLSX, CSV | `labels`, `tube_labels` (§5.3) |
| Rework list | XLSX, CSV | two `wire_record_set()` and two `label_rows()` (§3.5) |
| Assembly list, cut list, consumables summary | PDF pages, XLSX, CSV | `assembly_list`, `cut_list`, `consumables` ([the workshop lists](13-workshop-lists.md)) |
| Hole table; drilling template and DXF per surface | PDF pages, XLSX, CSV; PDF at full size; DXF | `hole_table` over `surface_features`; the drawings from the same (§9) |
| Checklists | PDF, JSON | `checklist_rows` (§10) |
| Rating plate data | label, report block | project properties (§10.4) |
| Package | ZIP of the files above, `Contents.txt` and `manifest.json` | the drawings, the workshop lists, the label files, the drawings for drilling (§8) |
| Viewer | binary | the package (§11.1) |
| As-built package | ZIP | package and order folder (§11.5) |
| Status log, feedback import, codes | JSONL, CSV | order folder (§11) |

---

## 14. Edge cases and pitfalls

| # | Case | Handling |
|---|---|---|
| 1 | A junction edit changes which connection carries a wire | An end set by hand lives on a connection of the wire's own, by the endpoint that leads to it (§2.3); the rework list matches the wire by its two end CPs (§3.5) |
| 2 | Several wires on one clamp of a terminal | The end prints the terminal and its clamp (§3.2); pairing gives twin ferrules (§4.3); EW-POT-010 counts a twin as one conductor |
| 3 | Bridges drawn like wires | A bridge is never a wire row: the list prints it in its bridge block, the assembly list mounts it ([the workshop lists](13-workshop-lists.md) §6) |
| 4 | Two sizes on one clamp | No twin ferrule: a ferrule each, and EW-POT-010 where the clamp takes fewer conductors |
| 5 | A cable's cores | Rows of the wire list, cut with the cable (Length `cable`), markers only where the shop marks cores (§5.1) |
| 6 | A wire that leaves the cabinet | Each end prints its location (`+FLD-104B1`); the far end is a site end; the marker at the cabinet end names it with its location (§5.2) |
| 7 | Ferrule colours mixed (DIN grey and another scheme's blue at 0.75 mm²) | A ferrule's colour is its part's; an end takes the stock's first ferrule of its size; an end set by hand to another collar colour of that size is EW-MFG-009 (§4.4) |
| 8 | The rule table and part data not verified | The table says unverified (§4.2); an end decided under an assumption says which in Properties; a rule reading them reports at most a warning |
| 9 | A label program that reads only Windows-1252 | Not served: a label file's CSV is UTF-8 with a byte-order mark, its Excel file Unicode (§5.4); an encoding comes with a program that needs it |
| 10 | Excel turns "-X1031:1" into a formula or "1-2" into a date | XLSX writes text as text cells; the Excel CSV presets guard formulas; a label file never does, since a label program would print the guard (§5.4) |
| 11 | Two ends whose marker texts would read alike | Tags are unique in a project, and a text keeps the structure its two ends do not share (§5.2) |
| 12 | A marker longer than its marker part | The steps of §5.2, then EW-MFG-004 with the whole text; never a cut text |
| 13 | Stale lengths after a device move | A stale length prints after `≈` and EW-LAY-011 names its cause ([12-3d](12-3d-routing-thermal.md) §8.5); a release and its package are refused (EW-LAY-011 is an error in the release check, §8.6); a draft package carries the length with `≈`, names the stale wires in its contents, and says draft on every page (§8.4) |
| 14 | Rounding per segment, or per list, accumulates error or splits one list from another | Round once, where the record is made, to the cut increment; a typed length is not rounded; no list rounds a wire's length again (§3.3) |
| 15 | Non-determinism (thread order, wall clock, ZIP times, float formatting) | Ordered maps, stable tie-breaks, decimal strings, dates from the release or the model, the package's entries in byte order at a fixed date and level (§8.8, NFR-REL-07) |
| 16 | Personal data in packages leaving the company | Without personal data leaves out the names and addresses of the parties marked personal (§8.7); technician codes are pseudonyms |
| 17 | Package edited after export | The manifest's SHA-256 per member (§8.3); the viewer's banner (§11.1) |
| 18 | Labels printed for a release, then the cabinet is changed | The rework list's Labels for these changes… prints the new and changed labels only (§5.4) |
| 19 | A core has no wire number | Its No. cell prints its cable and core (`-103W1 BN`); a number is never invented |
| 20 | Spare terminals that are fed | State "spare (fed)" in the assembly list |
| 21 | Door wiring | The end prints `(door)` (§3.2); the door loop is the layout's (`workshop.door_loop`, [12-3d](12-3d-routing-thermal.md) §9) |
| 22 | Devices without parts | No clamp data: the clamp is taken as not known and the wire as fine-stranded, which the end says (§4.2); the device gets no device label |
| 23 | A jumper between two pins of one device | A wire row with its ends and treatments; no markers unless the shop marks jumpers (§5.1) |
| 24 | A renumber while ends are marked with the wire number | Every marker of a renumbered wire changes; the rework list lists each as Re-mark |

---

## 15. Defects prevented

The tests open the sample project (`fixtures/sample/`).

### 15.7 Defects prevented

| Defect | How the manufacturing outputs prevent it |
|---|---|
| D-02, D-32 | Target positions and viewer highlights come from placements bound to devices; an unplaced device has no position and blocks release |
| D-03 | Marker abbreviation from the canonical structure node; "+JE2416" cannot be printed |
| D-04, D-42 | Assembly lists and label counts come from one strip device with its parts and accessories |
| D-05 | Every page carries the managed revision; a package's manifest and contents name it, and a draft's pages say draft (§8.4) |
| D-08 | Every record holds effective csa and colour with provenance; no "standard size" rule reaches the shop as prose |
| D-09 | Wire list with numbers, terminal assembly lists, cable markers and machine files exist |
| D-11, D-12 | Terminal markers print unique designations; ends carry level and clamp; EW-POT-015 rejects duplicate wire numbers in the model |
| D-17 | Core colours are enum codes; markers and core lists print BN |
| D-19 | EW-MFG-001 names a cabinet's wires without a length, the package's check and contents say them, and EW-CORE-033 stops a release with a cable without one |
| D-21 | The 18.2.2 list traces PE through rails and plate |
| D-22 | The bond wire W27 is listed as a wire, while 0V and PE stay separate potentials |
