# Fluid power: algorithms, checks, the window, outputs and import

A chapter of [Fluid power](11-fluid-power.md), whose table says where each section lives.

---

## 5. Algorithms

### 5.1 Fluid partition and physical tubes

`fluid_partition()` is the fluid counterpart of `stitch_graph()`. It is a union-find over:
- fluid CPs;
- `Fluid` connections;
- fluid interruption-point pairs (1.0, FR-FLU-030);
- derived gallery edges (§5.2);
- `Short` internal links of fittings, tees, distribution blocks and bulkheads.

A `FluidNetId` is the `MediumDef` CP of the net if there is exactly one, else the minimum member CP ID. It is
therefore stable under unrelated edits (as FR-CON-013 is for potentials).

**Physical tubes** (FR-FLU-031). A shop cuts tubes between ports and fittings:
- one `Fluid` connection is one tube;
- a tube continued through a fluid interruption-point pair is one tube with the target-side connection's ID. A pair is
  two points that are each other's only partner, with one line at each; at any other interruption point a tube ends. So
  a source with several targets (a supply taken to two pages) joins no lines: the line at the source and the line at
  each target are a tube each, each with its row in every list and a length of its own;
- a drawn fluid junction is a tee (`Junction.fitting`), so each branch is its own tube;
- **a fitting drawn on a port is screwed into it, no tube** (`port_mounted`): a line whose one end is a fitting that
  mounts in its port, a function whose category is `FluidFitting` with one fluid port (a silencer, a plug, an open
  exhaust: `mounts_in_port`), and whose other end is a port of another device, is no tube while the line has no tube
  of its own (no tube value set on it, no length typed). It has no cut-list row, no tube markers and no length to be
  missing; the fitting is on the parts list by its own part and on the assembly list in its port ("in port
  -201K1:3"). A person who wants the fitting away from the port, a silencer on a tube, gives the line a tube of its own
  in Properties (a tube part, a size or a length), and it is a tube again. An interruption point is no port: a fitting
  drawn behind one stands at the far end of the tube continued through the pair.


`fluid_nets()` joins the gallery edges of every valve terminal, the pairs of fluid
interruption points (an interruption point whose CP is a fluid port) that a line reaches, and the `short` internal
links of the FnDefs of the functions a line reaches. A net's ID stays its minimum member CP ID (not its definition
point's): stable under unrelated edits, and one rule with the electrical nets. `fluid_tubes()` gives one tube per
fluid line, merged across a pair whose two points are each other's one partner and have exactly one line each; the
tube ID is the line at a target-side point, else the lowest. The tube list orders tubes naturally by tag, then by their from end. The fluid
interruption point is the definition `ew.fn.ip-fluid` (one pneumatic CP) with the forms `ew.iso.ip` (outgoing, the
line at the tail) and `ew.iso.ip-target` (incoming, the line at the tip), each with its `@qet10` twin, placed with
`ip.place` and continued with `ip.continue`, which gives the partner the other form.

### 5.2 Manifold galleries

```text
galleries(vt):                                  # vt = device with ValveTerminal aspect; memo per vt
  slots = children(vt) in position order, each module followed by its valve children in position order
  for g in [Supply1, Exhaust3, Exhaust5, PilotExhaust] + ([Pilot] if vt.pilot_supply == External else []):
    segment = new
    for s in slots:
      if s.part.fluid.galleries[g].separates: close segment; segment = new
      if s is a valve: segment.join(s.valve_fn.cp(role g))         # port 1, 3, 5, 82/84
      elif s taps g: segment.join(s.port of role g)  # a supply plate's or the terminal's own ports 1, 3, 5
      # modules without fluid data are transparent
  return gallery edges, one star per segment rooted at its first member
```

Gallery edges join the partition like rail bonds join PE (FR-FLU-009, FR-FLU-026). The property grid of a valve
port says "port 1 · via gallery 1 of -201U1". Modules without fluid data are transparent, so the misplaced CPX block
-202U1 does not cut the manifold (D-40 stays an assisted check, EW-FL-003). The pneumatic interface -201U2 (552286)
is also shipped without fluid data, hence transparent, until its supply and exhaust ports are verified (PBF §8.1
marks them unverified).

`galleries(vt)` takes as valve terminals the devices whose `plc_station.role` is
`valve_terminal`; the slots are its children in position order, each followed by its own children; per gallery
(supply 1, exhausts 3 and 5, pilot exhausts 82 and 84), a slot with a valve function joins its ports of that role, a
slot that taps the gallery (its function is a supply's, or its part says so) joins its port of the gallery's role, whatever its maker names that port (`gallery_tap`; the tap's designation decides only where no port has the role), a separator closes the segment, and
everything else is transparent. A segment of one member is kept, so a terminal of one valve still has its gallery-1
segment.

### 5.3 Media propagation

```mermaid
flowchart LR
  P["fluid_partition()"] --> S["seed: MediumDef → Defined(m)"]
  S --> F["fixpoint over valve paths<br/>(all positions), transforms,<br/>exhaust roles"]
  F --> Z["medium_zones(): per net<br/>direct set + reached set"]
  Z --> T["tube_props_of(net)"]
  Z --> C["EW-FL-005, -006, -007, -008, -010"]
```

```text
media = {}                                        # FluidNetId -> BTreeSet<(MediumKey, Direct|Reached)>
for d in medium_defs sorted by id: media[net(d.at)] += (Defined(d.medium), Direct)
queue = nets with media, ascending id
while n = queue.pop_front():
  for (f, p) in ports(n) sorted:                  # every function with a CP in n
    for edge (p -> q) of f:                       # Flow p->q and Open in ANY position of any section of
                                                  #   f.valve_model, Short links, transform inlet->outlet
      for (k, _) in media[n]:
        (k', origin) = map(k, edge, role(q))      #   Exhaust3/5/82/84 -> Exhaust(k); regulator -> Regulated(root,
                                                  #   min(p_set, pressure of k)), §5.7 rule 2;
                                                  #   ejector vacuum port -> Vacuum(root); transform outlets are Direct,
                                                  #   every other edge gives Reached
        if media[net(q)] gains (k', origin): queue.push_back(net(q))
```

**Properties of the fixpoint:**
- **Monotone and finite.** `map` is idempotent on `Exhaust` and re-roots `Regulated` keys, so the key set is
  bounded.
- **Deterministic.** Ordered sets, and a queue in ID order (NFR-REL-07).
- **Conservative on purpose.** The union over all switching positions describes what a port *can* carry. This is
  what tube sizing and pressure-rating checks need, and it never depends on a simulated state.

**Effective medium of a net:**
1. the single non-exhaust key;
2. else, with no non-exhaust key, `Exhaust(k)`; where several media vent into one net (valves on one silencer) that of
   the first medium by ID: it is exhaust, no mix;
3. else several reached keys, which is allowed and shown as "mixed" (for example behind a shuttle valve).

Two different **direct** keys in one net is EW-FL-005.

`medium_zones()` works on nets, a CP that no line or gallery reaches being a net of its own,
and records for each net the node through which a key first reached it (`ew query medium_zones` prints it). A
definition whose port or medium is gone seeds nothing. Transforms come from what the function is, the set pressure from
its device, else its part ([11](11-concepts-rules.md) §2.5): `transform_of`. Not measured: the cost estimate above.

**Cost.** The XL class has at most 10,000 PLC channels ([02c](02c-nonfunctional-requirements.md) §2.1). Assuming every
channel drives a valve coil gives an upper bound of 10,000 valves and about 60k fluid CPs, roughly a tenth of XL's
625k CPs. The partition is linear in CPs and edges; the fixpoint is linear in nets times distinct keys per net
(typically one or two). The estimate is under 2 ms per committed fluid edit, inside NFR-PERF-05's XL budget of
20 ms. Editing a `Medium`, which re-derives the tube properties of every net in its zones, stays inside
NFR-PERF-07's XL budget of 100 ms. The whole computation is Class I.

### 5.4 Effective tube properties

Each field resolves separately, from the highest level that sets it, with provenance (FR-FLU-010). This mirrors the
wire chain of [03](03-domain-model.md) §9.5:

| Level | Source | Example (test values ▲) |
|---|---|---|
| 1 | `ProjectSettings.fluid.default_tube` | none |
| 2 | Medium of the line's net: `line_kind_tubes[kind]`, else `default_tube`; colour from `Medium.colour` | "PU 6×4 BU · from medium 'compressed air 6 bar'" |
| 3 | Data of the effective tube part (the override's part, else the level-2 default's part) | PU tube part ▲: od, id, material, colour, p_rating |
| 4 | `TubeOverrides` field on the line | "8×6 · override" with the reset-to-derived action |

`tube_props_of(net)` is memoised per fluid net (granularity rule, ARCH §6.3). The per-line accessor is a cold
lookup into that map. A line with no effective od/id/material after level 4 is EW-FL-007.

`tube_props_of(line)` is memoised per line, not per net (a net's lines differ by line kind,
`line_kind_tubes`). Level 2 is the medium of the effective key (an exhaust key takes its root medium); a mixed net
gives no level 2. Level 1 to 4 each replace the values they set; the part of level 3 is the line's override part,
else the part the lower levels name. `ew query tube_props id:<line>` prints each value with its source.

**The length of a tube** ([11](11-concepts-rules.md) §2.4 rules 5 and 6) is a value of `tube_rows()`, with its
source, so that the tube list, the cut list, the parts list, the checks and the air consumption read one length:

```text
length_of(tube):                                  # in tube_rows(); Typed | Estimate | Missing
  if every line of the tube has Manual(n) and the sum of n > 0: Typed(sum of n)   # 0: counted on another line
  ends = [location(e) for e in tube.ends]         # its device's location (own, else its page's); a tee's page's;
                                                  # an interruption point's: none, so such a tube wants a typed one
  if an end has none: Missing
  rows = fluid.estimates whose two locations still exist and each contain one end,
         in either order                          # a location contains itself and every location under it
  best = the row of least (steps(end_1 up to its row location) + steps(end_2 up to its)),
         ties to the earlier row
  Estimate(best.length), else Missing
cut_length(tube) = length + 2 × fluid.cut_allowance   # none when Missing; rounded once, in the cut list
```

So +CAB and +CAB (500 mm) is the length within the cabinet, +CAB and +FLD (3000 mm) from the cabinet to the machine,
and the row +CAB and +CAB also serves a tube from +CAB to a door at +CAB+DOOR (one step) unless a row names the door.
What is set on a tube, its typed length and its tube, is read in one place, `set_on_tube(line)`, whichever of its lines
holds it: `tube_rows()`, `tube_props_of(line)` and the rows of Properties take it there (§2.4 rule 9).
A line a cross-page move makes on the new page (doc 06 §3.4's pair) takes `Manual(0)` where the line it continues was
typed, and the fitting of the end that moved, so a typed tube keeps its length and its fittings once.

**The fittings that fit** an open end (§2.4 rule 8) are the fitting parts of the project, of My parts and of the
installed libraries whose `fluid.fitting.port_thread` is the port's `thread` and whose `tube_od` is the tube's
effective outer diameter; the port's data is read as EW-FL-006 reads it, the valve module's entry for the valve's
position, else the device's own part (`port_data`, one lookup for the push-in size and the thread; read per datum:
the module's entry gives the connection where it names one and the flow where it gives one, the valve's own part
each datum the entry leaves out, so a push-in base still passes its valve's `qn`). They are
ordered by (`form` other than straight, then the project before My parts before a library, then the part number
in natural order), and the first is proposed. `fitting_proposal(tubes)` returns the open ends grouped by thread and
outer diameter with that order's parts, and the listed ends with why (no thread, no part, no tube size).

### 5.5 Assembly overview generation

The overview on 201/202 is made of the overview representations of the assembly device and its children ([03](03-domain-model.md) §6, FR-DEV-023). The fluid
content is derived as follows:
1. **Order.** Walk the segment's children in position order. Each module glyph is the part's `overview.symbol`.
   Its width is `overview.width`, and modules accumulate left to right on the page grid.
2. **Texts.** Each module glyph gets the manufacturer short name, the part number and the type designation from the
   part copy. A two-part head (-201U1) prints both parts, 195740 CPX-FB13 at the top and 550208 CPX-M-GE-EV-S-7/8-5POL
   at the bottom.
3. **Valve glyphs.** Per position: `ew.ovw.valve-top` with the valve part number for `Valve`, a blank glyph for
   `Blank`, an outline for `Empty`. A sub-base therefore never shows more glyphs than `positions`, so D-10 cannot be
   drawn.
4. **Tags and references.** Above each module: its tag and the "∞" list of its auxiliary representations
   ("∞ 203-B4"; FR-XRF-015). Each child slot has a v5 ID `(rep, child)` that serves as anchor, PDF destination and
   main representation (so -201U3 is page-based on 201).
5. **Breaks.** Break marks at each segment's open end (right on 201, left on 202), derived from the members' pages, never stored.
6. **PART DATA.** The box is an embedded report block over `Assembly.configs` ("Order Code 1: 51E-F13GCQP-D+H2GG",
   "Order Code 2: 32P-VGL-R-MAHAHAHAHAHAHUL3LAHU-28MS") on 201 and 202 (D-36).

**MVP and 1.0.** At MVP the content of each segment is generated (FR-DEV-023): the user places the overview
representations of the members on their pages, and the
break marks follow from the pages. At 1.0 `valve_terminal.generate_overview` builds the pages as well. It splits the children
into segments by the frame's usable width, never inside a module, and previews the tag changes a new break would
cause, because modules are page-based ([06](06-schematic-editor.md) §8).

Step 3 is built: the scene derives one glyph
per position of a module from `valve_slots`, a valve as a rectangle with a circle and its part's number, a blank with
both diagonals, an empty position dashed, in a band above the module glyph; the glyphs are derived items, never
records (AC-32's MVP part).

`valve_terminal.generate_overview {station, left, right, y, symbol?, copies?, title?}` is built, a
`Bulk` command (previewed, one undo step); the window's entry is Generate overview… on a valve terminal's row of the
fluid, PLC or device navigator, which sends the drawing area of the frame on the page the overview starts from (the
first page of a member's overview, else the terminal's first fluid page, else the station's page;
`ew_derive::overview_start_page`, `Session::overview_params`) and, for members not drawn
yet, the starter `ew.ovw.module-wide` of the page grid's family (the drawing area is
the frame's, in page coordinates; `ew.ovw.module` is 24 mm wide and its QET edition 15.875 mm, too narrow for the starter parts' numbers and their valve
glyphs, so the starter overview takes the wide module, 64 mm and 42.3 mm, whose four valve glyphs hold a part number
of twelve characters; a new overview page is titled by the window with the terminal, "Valve terminal -201A1",
`title`). The members (`assembly_members`) stand left to right, each
the width of its symbol's graphics, snapped to the page grid; one that would pass the band's right edge starts the next
page (the members' overview pages in member order, then new assembly-overview pages after the last, with its frame,
grid and structure; with none, the first new page follows the terminal's first fluid page in its section, so that the
overview stands with its fluid diagram, not in the wiring section, doc 10 §6; a new page after an overview sub-page
is its sibling, `104.1`, `104.2`, `104.3`, not `104.1.1`). A member already drawn in member order inside the band (on a later page than the member before,
or right of it on the same page) stays where it stands: a refresh of an overview drawn in order changes nothing. A member without an overview representation gets one of its main
function; a module added without functions gets the symbol's FnDef as its main function. The preview's changes name
each page's members, the new pages and a page left without members; the derived changes show the tags that move with a page. A member takes
part in the overview with its **overview representation** (`overview_rep`: its main representation when that is an
overview one, else the smallest-ID overview representation of its main function), so a module drawn on a multi-line
page first is a member of the generated overview too; its main representation, and so its page-based tag, stay with
the smallest-ID representation (doc 03 §5.1). The positions in the overview are each member's symbol width apart,
so a refresh of an overview drawn by hand with gaps closes the gaps. The part data's `overview.symbol` and
`overview.width` (step 1) are not read: the symbol is the member's own or the starter one, the width its graphics'.

A valve or a blanking plate is never a member: it is a glyph of its module's position
(step 3), also when the module is the terminal itself (the starter terminal, §2.6). So a terminal with valve positions
of its own is an overview without other members; the command refuses only a station with neither members nor valve
positions.

### 5.6 Query catalogue

| Query (key) | Depends on | Policy | Class |
|---|---|---|---|
| `galleries(vt)` | children, positions, part fluid data | Memo | I |
| `fluid_partition()` | fluid connections, galleries, fluid IP pairs, `Short` links | Memo | I |
| `medium_zones()` | partition, medium defs, valve models, transforms | Memo | I |
| `tube_props_of(net)` | zones, media, tube parts, overrides | Memo | I |
| `valve_slots(module)` | children, bindings, `channel_addresses(module)` | Memo | I |
| `tracked_target(valve)` | device links, partition | Cold | I |
| `tube_rows()`, `tube_cut_rows()`, `tube_label_rows()`, `valve_terminal_rows(vt)`, `medium_rows()` | above | Memo | I |
| `actuator_rows()`; `sensor_input(sensor)` (the channel and its way, [11](11-actuators-sensors.md) §3.4 rule 8) | device links, `tracked_target`, `channel_targets`, tube rows | Memo | I |
| `air_rows()` (each actuator's pressures, force, air and flow need; each supply's consumers, total and units, [§5.7](11-air-force.md#57-air-consumption-and-force)) | zones, tube rows, `tube_props_of`, part data, `Device.duty`, `ProjectSettings.fluid`, `tracked_target` | Memo | I |
| `checks(scope)`, scopes `device` (the valve-terminal device), `fluid_net`, `page` ([15](15-checks-revisions-collaboration.md) §2.3) | above | Memo | I |
| Routed tube lengths (1.x) | layout, routes | Committed (`RouteTubes`, EW-LAY-011 when stale) | II |

Every memoised query is covered by the oracle that compares it with a cold recomputation (NFR-REL-08, ARCH §6.8).

---

## 6. Check rules: the EW-FL pack

These are the contents of pack EW-FL (FR-CHK-005). [15](15-checks-revisions-collaboration.md) §2.2 and §4.5.3 register
the pack in class 120 with codes `1200nn` (EW-FL-001 → `120001`) and adopt EW-FL-011 … 014 as numbered here; the
`pre-delivery` scheme keeps EW-FL-008 and EW-FL-014 off. Modes: o online, f offline, p prevent, r release. Online rules
stay within the 5 ms per-commit budget and the full check run within NFR-PERF-09. The check panel and release
reports state that checks do not replace engineering verification (NFR-COMP-04).

| Rule | Checks | Req. | Modes | Severity | Release |
|---|---|---|---|---|---|
| EW-FL-001 | Working port 2 or 4 unconnected and not closed (plug, silencer, blanked). One finding per valve function, listing the ports | FR-FLU-018 | o r | warning | MVP |
| EW-FL-002 | Channels bound to a valve's coils ≠ its solenoids. Excess → error; used valve with an unbound coil → warning; spare unbound → none. In strict mode the second binding is already refused by FR-PLC-005, so excess arises only on import (FR-FLU-017's criterion) | FR-FLU-017 | o r | error / warning | MVP |
| EW-FL-003 | Slot occupancy contradicts the configurator order code (decoder plugin) | FR-FLU-022 | f r | warning | 1.x |
| EW-FL-004 | Spare and blank positions, listed | FR-FLU-017 | o | info | MVP |
| EW-FL-005 | Two different direct media in one fluid net | FR-FLU-019 | o r | error | 1.0 |
| EW-FL-006 | Tube `p_rating` below the highest `p_nom` in its net; at an end without a fitting, tube od ≠ port `push_in_od`; at an end with a fitting, the fitting's `port_thread` ≠ the port's `thread`, or its `tube_od` ≠ the tube's od | FR-FLU-020, FR-FLU-046 | o r | warning | 1.0 |
| EW-FL-007 | Line without effective tube specification (§5.4) | FR-FLU-020 | o r | warning | 1.0 |
| EW-FL-008 | Fluid net whose ports all have exhaust roles (3, 5, 82, 84), or that carries an `Exhaust` key, with no silencer, collector line or closure; off by default | FR-FLU-021 | o | info | 1.0 |
| EW-FL-009 | Coil `voltage` ≠ voltage of the potential feeding the coil or its module's valve-supply pin | FR-FLU-019 | o r | error | 1.0 |
| EW-FL-010 | Valve, or manifold gallery-1 segment, whose port-1 net has no medium definition and no member outside the terminal | FR-FLU-020 | o r | warning | 1.0 |
| EW-FL-011 | `Drives` target ≠ the device reached through the working-port tubes | FR-FLU-029 | o | warning | MVP |
| EW-FL-012 | Port-role conflict: a valve's working port joined to an exhaust port of another valve without a valve between them; two ports of one valve function joined, unless all are exhausts | FR-FLU-032 | o r | warning | 1.0 |
| EW-FL-013 | Occupancy: duplicate or out-of-range position, `Empty` position (lenient report of FI-02, FI-07) | FR-FLU-027 | p o | error (empty: warning) | MVP |
| EW-FL-014 | Tube crossing a location boundary without a transition device (bulkhead); off by default | FR-FLU-032 | o | info | 1.0 |
| EW-FL-016 | Tube without a typed length: missing (no length typed, no estimate), or an estimate | FR-FLU-046 | o r | missing: warning, error at a release; estimate: info, error at a release | 0.5.0 |
| EW-FL-017 | Mounted sensor whose signal reaches no input: no channel's target, manual or traced, is a function of it | FR-FLU-046 | o r | warning | 1.0 |
| EW-FL-018 | Actuator whose load is above the project's warning share of its advancing force ([§5.7](11-air-force.md#57-air-consumption-and-force) rule 5) | FR-FLU-045, FR-FLU-046 | o r | warning | 0.5.0 |
| EW-FL-019 | Air-preparation unit that passes more air than its nominal flow, leakage allowance included (§5.7 rule 10) | FR-FLU-044, FR-FLU-046 | o r | warning | 0.5.0 |
| EW-FL-020 | Driving valve whose nominal flow is below the flow its actuator's speed needs (§5.7 rule 12) | FR-FLU-045, FR-FLU-046 | o | info | 0.5.0 |
| EW-FL-021 | Valve terminal drawn as its positions with a box that leaves its page's drawing area, or drawn in parts that do not begin at 1 and rise ([11](11-valve-terminals.md) §3.2, *A terminal over several pages*, rule 13) | FR-FLU-047 | o r | warning, error at a release | 0.5.0 |
| EW-FL-022 | One tube number on two tubes or more | FR-FLU-011 | o r | error | 0.5.0 |
| EW-FL-023 | Drawn air supply (category group `Source`) whose port's net carries no medium | FR-FLU-020 | o r | warning | 0.5.0 |
| EW-FL-024 | Mount that closes a round: a device mounted as a sensor on itself, or on one that takes its structure from it (ADR-0009 amendment 11) | FR-FLU-046 | o r | error | 1.0 |
| EW-FL-025 | Pressure regulator or service unit that a pressure reaches, without a set pressure of its own or its part's and without a medium defined at its outlet | FR-FLU-020 | o r | warning | 0.5.0 |
| EW-FL-026 | Pressure regulator or service unit whose set pressure changes nothing: a lower pressure reaches it, or another medium with another pressure is defined at its outlet | FR-FLU-020 | o r | warning | 0.5.0 |

The core rule FR-CHK-022 ([02a](02a-requirements-core.md)) covers hand-drawn or imported overviews that disagree
with the children (MF-14). Generated overviews cannot disagree. EW-PLC-012, the address-map rule, is in
[10](10-plc-and-bus.md).

EW-FL-001, -002, -004, -011 and -013 are
in pack EW-FL, on in every shipped scheme, with their catalogue rows, rule pages and messages in both languages.
**EW-FL-004 runs in `o r`**, not `o` alone, so that the pre-delivery release run counts it; EW-FL-013's prevent half refuses a strict transaction for FI-02 and FI-07.

EW-FL-005 … -010, -012 and -014 are in the pack's **1.0 content** and run in the
shipped schemes (doc 15 §4.1). Scopes: EW-FL-009 and -010 per device, the others per project (no `fluid_net` scope kind). EW-FL-008 counts a line
(a collector), a closure and a port of another role as treatment; a silencer device is a line's end. EW-FL-009 reads
the feed at a physical coil's pins, and at an internal coil the load supply pin (`L+` of a `load` supply group) of
the bound channel's module or of the first device above it with one. EW-FL-010 counts a junction
as a member outside the terminal. EW-FL-012 skips a net without a line (a gallery alone); a working port into an
inlet (port 1 of another valve or of a manifold, a quick-exhaust or shuttle valve's inlet) is a circuit, not a
conflict, the ports of a component that is no valve never conflict but a supply plate's taps, which are on the
sides of the gallery they tap (a working port joined to a plate's exhaust tap conflicts), and two exhausts of one valve may share a silencer. EW-FL-009 also compares AC and DC where the coil and the potential both name one. Each has its rule page.

EW-FL-007 keeps §5.4's test (outer and inner diameter and material), and its message
says what is missing: a tube whose size is known reads "tube … is 6×4 mm but has no material; give the default tube of
its medium or of the project a material, or set it on the tube", so that it agrees with the tube table, which showed
the size. Its title is "Tube without specification". Fluid settings… says in a toast what the default tube is now, that
the tubes drawn already take it, and that it lacks a material when it does.

**EW-FL-016** "Tube without a length" ("Slang zonder lengte", code `120016`, completeness, scope project) reads the
length of §5.4, one finding per tube, its target the tube, so that Show opens it with its Tube length row. A tube
whose length is **missing** is a warning while drawing and an error at a release (`Finding::at_release`, as EW-LAY-018
does): "tube 201.4 has no length: type it in the Tube table, or give its two locations an estimate in Fluid
settings…" ("slang 201.4 heeft geen lengte: typ die in de slangentabel, of geef haar twee locaties een schatting in
Instellingen fluïdtechniek…"); where an end has no location, the second half reads "-201M3 has no location for an
estimate" ("-201M3 heeft geen locatie voor een schatting"). A tube whose length is an **estimate** is an info while
drawing, so that the Messages list what is still estimated without a warning per tube, and an error at a release:
"tube 201.4 is 3 m by estimate: type the length it is cut to" ("slang 201.4 is 3 m volgens schatting: typ de lengte
waarop zij wordt geknipt"). So the check for delivery lists every tube whose length the designer still owes, and a
released set prints no estimate. A tube that is no tube (a fitting screwed into its port, §5.1) has none. The hint:
"Type the length in the Tube table or in the tube's Properties. An estimate from Fluid settings… serves while
drawing; a release asks for the typed length." No quick fix: the length is a person's to type.

**EW-FL-006** reports at a tube end with a fitting what the fitting does not fit, in two more forms beside `od` and
`rating`, each naming the tube, the end and the part: `thread`, "tube 201.3: fitting EW-GEN-FIT-6 at -201M3:A is for
G1/8, the port is M5" ("slang 201.3: koppeling EW-GEN-FIT-6 bij -201M3:A is voor G1/8, de poort is M5"), and
`fitting_od`, "tube 201.3: fitting EW-GEN-FIT-6 at -201M3:A takes a tube of 6 mm, the tube is 4 mm" ("slang 201.3:
koppeling EW-GEN-FIT-6 bij -201M3:A neemt een slang van 6 mm, de slang is 4 mm"). At an end with a fitting the
tube's outer diameter is compared with the fitting, not with the port's push-in size; a value the port, the fitting
or the tube does not name is not compared. Its hint gains "or change the fitting in the Tube table".

**EW-FL-017** ("Sensor without an input" / "Sensor zonder ingang") runs per device on every sensor with a `senses`
link ([11](11-actuators-sensors.md) §3.4), on in every shipped scheme. Its message names the sensor, its position and its
actuator: "-201B1 (retracted on -201M1) reaches no input: plug it into an input, or draw it on an electrical page and
wire it" / "-201B1 (ingetrokken op -201M1) bereikt geen ingang: steek hem in een ingang, of teken hem op een
elektrische pagina en sluit hem met draden aan" (the terminology's wire is draad). Its quick fix (a QuickFix card) is "Plug into I4.0 of -201K1", the first free input
in the order of [10](10-plc-behaviour.md) §3.3, one `sensor.connect`; with no free input it offers none.

**EW-FL-024** ("Mount that goes round" / "Montage in een kring", code `120024`, conflict, scope device), on in every
shipped scheme: a `senses` link that closes a round, which only a file changed outside the program or by an older
version holds (ADR-0009 amendment 11). "-201B1 is mounted on itself, so the mount counts for nothing: remove it"; on
another device "-201M1 is mounted on -201B1, which takes its place from -201M1, so the mount counts for nothing: remove
it". Its quick fix **Remove the mount** deletes the link.

**EW-FL-018**, **-019** and **-020** read `air_rows()` ([§5.7](11-air-force.md#57-air-consumption-and-force)), each
of kind conflict, scope device, one finding per device (EW-FL-020 one per valve below the need), on in every shipped
scheme, with no quick fix: the remedy is a part or a number the person chooses. Their figures print as the tables
print them, after "≈" where marked; Show opens the device's Duty group (a unit's Properties for -019).
- **EW-FL-018** "Load above the warning share" ("Last boven het waarschuwingsaandeel", `120018`): "-201M2 moves
  400 N, 83 % of its 483 N advancing at 6 bar, above the project's 70 %: choose a larger piston or a higher pressure"
  ("-201M2 beweegt 400 N, 83 % van zijn 483 N bij uitschuiven bij 6 bar, boven de 70 % van het project: kies een
  grotere zuiger of een hogere druk"). Hint: "A cylinder needs force to spare for friction and speed. Replace part…
  gives it a larger piston; the share warned above is in Fluid settings…."
- **EW-FL-019** "Unit too small for its air" ("Eenheid te klein voor haar lucht", `120019`), on the unit: "-202A1
  passes ≈ 401.5 Nl/min, leakage 10 % included, above its nominal flow of 300 l/min: choose a unit with a larger
  nominal flow, or lower the cycles" ("-202A1 laat ≈ 401,5 Nl/min door, lektoeslag 10 % inbegrepen, boven zijn
  nominaal debiet van 300 l/min: kies een eenheid met een groter nominaal debiet, of verlaag de cycli"). Hint: "The
  figure is the average demand at the cycles typed in the Actuator table; the Air consumption tab lists what it
  passes."
- **EW-FL-020** "Valve flow below the speed's need" ("Ventieldebiet onder de behoefte van de snelheid", `120020`),
  information, on the actuator: "-202M1 needs 647 Nl/min to move at 500 mm/s at 6 bar; its valve -202K1-Q1 gives
  400 l/min: a valve with a larger flow, or a lower speed" ("-202M1 heeft 647 Nl/min nodig om met 500 mm/s te
  bewegen bij 6 bar; zijn ventiel -202K1-Q1 geeft 400 l/min: een ventiel met een groter debiet, of een lagere
  snelheid"). No speed is predicted: the two figures stand side by side.

**EW-FL-023** and **-025** name what leaves the media without a pressure and **-026** a set pressure that does nothing, each per device, on in every shipped scheme,
with no quick fix: the medium and the pressure are the person's choice, one row of the device's Properties.
- **EW-FL-023** "Air supply without a medium" ("Persluchtvoeding zonder medium", `120023`): "-201X1 gives no medium, so
  nothing behind it has a pressure: choose its Medium in its Properties". EW-FL-010 cannot say it: the valves behind
  the supply do have a supply line. A plug, a silencer, a drain or a reservoir also has one plain port and is no source.
- **EW-FL-025** "Regulator without a set pressure" ("Drukregelaar zonder ingestelde druk", `120025`): "-201Q1 has no
  set pressure, so what is behind it is counted at 6 bar, the pressure in front of it: type its Set pressure in its
  Properties". A regulator that no pressure reaches is not named: its supply is.
- **EW-FL-026** "Set pressure without effect" ("Ingestelde druk zonder effect", `120026`): "-201Q1 is set to 8 bar, but
  only 6 bar reaches it, so 6 bar is behind it: type a lower Set pressure, or give its supply a higher pressure"; or
  "-201Q1 is set to 2.5 bar, but behind it stands the medium Clamping air, 3 bar, which counts there: change the
  pressure of that medium, or choose None as the Medium of the tube behind -201Q1". Set at exactly the pressure that
  reaches it, a regulator passes that on and is not named.

**EW-FL-021** "Valve terminal not drawn whole" ("Ventieleiland niet heel getekend", `120021`, completeness, scope
device) runs on every terminal drawn as its positions, on in every shipped scheme, a warning while drawing and an
error at a release (`Finding::at_release`), one finding per terminal, its target the first box at fault, so that Show
opens its page. Four forms:
- a box that leaves its page's drawing area where it stands: "Positions 17–25 of -201K1 leave the drawing area of
  203: 8 fit there" ("Posities 17–25 van -201K1 vallen buiten het tekenvlak van 203: er passen er 8"); a terminal in
  one box names all its positions;
- parts that do not begin at 1 and rise, or a box without a first position beside them: "-201K1 is drawn in parts
  that do not each begin after the one before (202, 205)" ("-201K1 is getekend in delen die niet elk na het vorige
  beginnen (202, 205)"), the pages of the boxes at fault;
- one part alone that does not begin at 1 (a copy of a page that held a later part): "-221K1 is drawn in one part,
  which begins at position 9 (221): a valve terminal's first part begins at position 1" ("-221K1 is getekend in één
  deel, dat op positie 9 begint (221): het eerste deel van een ventieleiland begint op positie 1");
- two parts on one page: "-201K1 has two parts on 202: each part stands on a fluid page of its own" ("-201K1 heeft
  twee delen op 202: elk deel staat op een eigen fluïdumpagina").

Its quick fix (a QuickFix card) is **Continue the drawing** ("De tekening voortzetten"), one
`valve_terminal.draw_parts` with its preview: the parts by their beginnings, a part holding no cell and a box without
a first position left out, and the parts flowing on from the first that does not fit (from position 1 where the
first part begins later), onto new pages numbered as a card's further pages are. Where the section has no free
number left it offers none, and the message ends "; the section has no free page number after 203" ("; de sectie heeft na 203 geen vrij paginanummer"). Hint: "A valve
terminal's parts each stand on a fluid page of their own; Start a part here on a position in its view sets where a
part begins." Its station view's To do lists the finding with the fix as its button.

**EW-FL-022** "Tube-number conflict" ("Slangnummerconflict", `120022`, conflict, scope project) is EW-POT-015 for
tubes, on in every shipped scheme, one finding per number, its targets the lines that show it: "tube number 201.5 is
on 2 tubes: -201M1:A → -201M2:A and -201M3:A → -201M4:A" ("slangnummer 201.5 staat op 2 slangen: -201M1:A → -201M2:A
en -201M3:A → -201M4:A"), the tubes by their ends since their number does not tell them apart. A tube has one number,
whichever of its lines shows it (§2.4 rule 4 of the [concepts](11-concepts-rules.md)). The program makes none by
itself: N-FL-5 passes over a number a tube shows as its own, and N-FL-7 leaves a number of one's own to one tube where
a tube parts. A number typed over another, by hand or by a script, an import, or a page renumbered so that its
counters print a number of one's own can. Its quick fix leaves the number to the first tube that has it as its own,
else to the first: **Number the others anew** ("De andere opnieuw nummeren") under the scheme `page_counter`, where
each other one takes the next free number of its page, and **Take the number off the others** ("Het nummer bij de
andere weghalen") without a scheme, where they have none then.

---

## 7. UI and UX touchpoints

| Where | Behaviour | Req. |
|---|---|---|
| Fluid page (MVP) | The palette offers fluid symbols only (FR-SYM-006). The line tool draws `Fluid` lines of the line kind and the tube its tool options card shows; autoconnect works on fluid ports only ([06](06-schematic-editor.md) §2.2). Working and pilot lines differ by dash pattern, never by colour alone (NFR-A11Y-03); drain shares the pilot pattern and is named in the hover text and property grid | FR-FLU-002 |
| Placing a valve part | Placing 571334 on a module position creates the valve child, its functions and the binding per map. The ghost shows the child tag, the address and the position | FR-FLU-004 |
| Placing a valve terminal | A part made in a range: the tool options card's Positions field, the box on the pointer growing with it ([11](11-valve-terminals.md) §3.2 rule 2) | FR-FLU-038 |
| A terminal's station view | Positions… opens it; the header's Positions and Order code 1 and 2; the positions table with Drives and State, range commands, Fill down and paste of part numbers ([10](10-plc-behaviour.md) §3.7, [10](10-window.md)) | FR-FLU-038, FR-FLU-039 |
| A terminal over several pages | Placing one wider than the page: the plan on the prompt line, the first part on the pointer, the others on new pages with the click; in its view the line Drawn in 4 parts: 201 (1–8), 202 (9–16), … under the facts, the cell's place under Drawn on, a position's Start a part here, Move to the part before or next part, Move part to page, the head's Join the drawing; on a page a part's positions under its tag and a cut edge's mark, a link to the other part ([11](11-valve-terminals.md) §3.2, *A terminal over several pages*) | FR-FLU-047 |
| Assembly overview page | Read-only content. Dragging a valve onto folio 202 is refused with "edit -202U2's children in the device navigator" ([06](06-schematic-editor.md) §8) | FR-DEV-023 |
| Device navigator (MVP); slot table (MVP Should; rack/slot editor 1.0, FR-PLC-028) | -201U1 → modules in position order → valves. Context actions: add valve, set spare or blank, close ports, generate overview. The terminal's station view is its slot table: the positions table, its order codes in the header | FR-FLU-004, FR-FLU-015 |
| PLC navigator | Dragging channel 1 of -201U3 onto -201U3-Q1 on folio 203 binds coil 14 | FR-PLC-020 |
| Property grid | For a tube: effective spec with provenance and an override marker. For a valve: part, position, state, coils with channels and addresses, tracked target, process tag. For a port: role, medium, gallery | FR-FLU-010 |
| Highlight (1.0 Could) | Highlights a medium zone with pattern plus colour. Toggles a valve's position to show its flow paths as a view aid only | FR-FLU-034 |
| Fluid navigator and Fluid workspace (1.0) | Fluid devices, lines with tube specs and lengths, media. The workspace docks the fluid navigator, the tube table and the medium table | FR-UI-003, FR-UI-006 |
| Tables | The tube table supports fill-down of specs, lengths and fittings and Excel round trip, each edit one command (FR-EXP-004); its tool line offers Propose fittings… | FR-FLU-011, FR-FLU-041, FR-FLU-042 |
| Tube tool's card | Line kind and Tube, the tube a new tube takes; on a project without a size its list opens by itself with Make this the project's default ticked | FR-FLU-040 |
| Fluid settings… | Default tube, Numbering, Cut allowance per end, Estimated lengths, Leakage allowance, Warn above load share | FR-FLU-011, FR-FLU-013, FR-FLU-041, FR-FLU-044, FR-FLU-045 |
| An actuator's symbol, menu and Properties | Add sensors… (the form of [11](11-actuators-sensors.md) §3.4) on its menu after Replace part…; Properties' Key row Driven by and the topic Sensors, open | FR-FLU-035 |
| A sensor's mark, electrical symbol, menu and Properties | Key rows Mounted on, Electrical symbol (while not connected) and Input; Draw sensor -201B1 on an electrical page…, Plug into an input…, Wire instead…, Plug in instead…, Unplug, Go to input (§3.4 rules 6 to 9) | FR-FLU-035 |
| Fluid tab | Add sensors… (greyed without an actuator selected) and Actuator table, beside Tube table | FR-FLU-035, FR-FLU-036 |
| A valve's and a terminal cell's menu, the positions table's range | Drive a cylinder… (on an empty position Fill and drive a cylinder…) opens the Drive card: the actuator, its speed control, sensors, function text and duty laid out in the valve's column, previewed as a ghost, one undo step per column, Next position (Ctrl+Enter); the column's rules are [§7.1 Drive a cylinder](11-drive-cylinder.md) | FR-FLU-037 |
| Fluid tab, group Place | New pneumatic part: Parts at What is it?'s Pneumatics cards; a new part's toast offers Use it now ([07](07-pneumatic-parts.md) §5.14 rules 10 and 12) | FR-FLU-043 |
| Actuator table | A bottom-dock table of the Fluid workspace after the Medium table: `actuator_rows`, Function and Sensor part typed with Fill down, row commands for many actuators (§3.4) | FR-FLU-036 |
| Duty | An actuator's Properties group Duty after Sensors; the Actuator table's columns Cycles/min, Load, Speed (typed, Fill down) and the derived force, share, air and flow columns before Page ([§5.7](11-air-force.md#57-air-consumption-and-force)) | FR-FLU-044, FR-FLU-045 |
| Air consumption tab | A bottom-dock table of the Fluid workspace between the Medium table and the Actuator table, an entry of Fluid ▸ Lists after Actuator table and of the arrow of the Fluid tab's Actuators button: the `air_consumption` rows per supply, read-only, in the report's order (§5.7); the Medium table's last column Consumption | FR-FLU-044 |

**The Fluid workspace** is the built-in workspace Fluid (View ▸ Workspaces ▸ Fluid power): the
fluid navigator (rail entry Fluid) in the left column, the tube table and the medium table as tabs of the bottom dock.
The fluid navigator lists Valve terminals → each terminal → its modules → their valves, then Fluid devices (every other
device at a line's end), each device with its lines (`→ <the other end's port>`, from `tube_rows`), then Media, each
with the line count of its zones. The tube table is the `tube_list` rows. It opens on the columns a person works in, in
this order: Tag, From, To, Medium, Tube part, OD×ID, Length, Source, Fitting A, Fitting B and Location change, all on
screen at 1920 × 1080 with the Project panel open; the ends' roles, Line, Material, Colour and Page stay under
Columns. The fluid navigator's own table, the same rows in the left column, opens on what a tube is cut and fitted
by, Tag, From, To, Tube part, OD×ID, Colour and Length, and the column widens to show them. Its Tube part and Length cells are the new
`fields.set` paths `tube_part` and `tube_length` of a fluid line (refused on another connection; the length typed in
millimetres), which Properties shows on fluid lines too. Its Fitting A and Fitting B cells are the `fields.set` paths
`fitting_a` and `fitting_b`, written on the line whose end the row's end is (a part reference, `null` for none); a
cell's list offers the fitting parts that fit that end first, in the order of §5.4, then None, and takes any fitting
part's number typed (EW-FL-006 reports one that does not fit). An estimated length reads "≈ 3 m" in the derived
cells' colour with Source "estimate"; a typed one "0.5 m" and "typed"; a missing one "—" and "missing". **Propose
fittings…** (`fluid.propose_fittings`, a Subtle button with its icon and its words in the tube table's tool line,
between the filter and Columns) acts on the tubes marked in the table, else on every tube; it opens its preview
(§2.4 rule 8 in [11](11-concepts-rules.md)): the sentence, one row per group (thread, tube size, ends, the fitting
with its list), the ends listed, Apply and Cancel; Apply is one `fields.set` of every end's fitting, one undo step,
and its toast counts them ("22 fittings set", with Undo). The medium table is the `medium_overview` rows. **Media are
set** by Project ▸ New medium… (a form of name, pressure and letter: one `fluid.medium.edit`) and by a fluid line's
context menu, Medium: `<name>` (one `fluid.medium.define` at the line's end, which replaces the net's definition
wherever it is; the entry of the medium the line's net carries is checked), which also offers the line kinds (Line:
Working … Flexible: the line-kind picker, after drawing). **Zones are shown** by a medium's row with
Highlight (`Ctrl+Shift+H`, the window highlight of doc 16 §7.3 in a slot's colour and hatch, never colour alone): the
lines of the nets whose medium is that medium. This is the highlight half of FR-FLU-034 (Could), built because the
zones were otherwise invisible; the per-position flow preview stays Later. **The device rows' fluid actions**
are on a device's row of the fluid, PLC and device navigators (`Session::fluid_menu`): a valve terminal's Generate
overview… (§5.5); a valve module's Add valve at position *n* for each blank or empty position (a `valve.set_occupancy`
with the part of the module's first valve, else of another module's; disabled with its reason without one) and Blank
position *n* for each empty one; a valve's
Set spare or Set used and Blank position *n*, a blanking plate's Add valve; Plug port *p* for each open working port
(EW-FL-001's, `ew_derive::open_working_ports`; `fluid.port.close` with a plug). Each is one undo step. **The line
tool**: Fluid ▸ Tube on a fluid page starts the Wire tool at once, drawing lines of the kind and the tube used last
(Working and Default at first; `connection.draw` with `{"fluid": {"line_kind", "tube": {"part"}}}`, the tube only
for a tube part chosen). Its choices are the fields of the **tool options card** at the page view's top left, as the
Interruption point's and Draw rail's are ([16a](16a-layout.md) §5.5): **Line kind** (Working, Pilot, Exhaust, Drain,
Flexible; "Soort leiding") and **Tube** ("Slang"), the list of [11](11-concepts-rules.md) §2.4 rule 2, its field
showing the choice ("6/4 mm PU · EW-GEN-TUB-6", "Default · 6/4 mm PU", "No size"). A choice is `tool.fluid_line
{line_kind?, tube?, make_default?}` (`tube` a tube part's copy ID, as the list and Use it now name it so that another
maker's tube of the same number is never taken; a part number from a script; `default` or `none`), remembered for the
window. The HUD
holds the tool's prompt alone: its Line kind button and the words "Working line · tube 6/4 mm" before the prompt go,
with the action `fluid.tube_kind` and the toast that a project without a default tube was told. The first tube of a
project without a size opens the card's list by itself ([11](11-concepts-rules.md) §2.4 rule 3).
Draw ▸ Wire draws working lines. Fluid pages autoconnect: a placed symbol's fluid port facing a free fluid port proposes the
join, and the committed hint is a working fluid line (`device.place`'s hint takes the fluid kind when both ends are
fluid ports); a fluid port never proposes an electrical CP, nor an electrical CP a fluid port, on any page, and a
valve's working port never proposes another valve's exhaust port or a supply plate's exhaust tap, nor the other way
round (EW-FL-012's conflict, `ew_derive::ValvePort`), and an in-line fitting's port (a FnDef with two generic fluid ports: a flow control, a check valve, a
throttle, a coupling, a bulkhead; `ew_derive::is_fitting`) never proposes another fitting's: two set side by side are
a row of branches, not one line; a fitting facing a
valve's or a cylinder's port still is. The placement's toast counts the tubes it draws ("connected 1 tube"). A flexible
line is drawn as an arc between its ends: a quadratic curve whose control point stands a quarter of the chord to the
left of it, the route's corners not drawn.

**Fluid settings…** (Project ▸ and Fluid ▸ Media; `fluid.settings`) is a dialog of the member `fluid` of
`project.settings.set`, one undo step on Apply, the member's other values kept, each field with the line under it that
says what it changes:

1. **Default tube** ("Standaardslang"): the Tube tool's list without Default and New tube part…, plus None; "Every
   tube that names no tube of its own takes it, such as 6/4 mm PU; its size and material are the tube part's." A
   default of a size without a part, as a project made before may hold, reads "6/4 mm PU, no part" and is kept until
   another is chosen. Its outer diameter, inner diameter and material fields go.
2. **Numbering** ("Nummering"), the segmented None | Per page ("Geen | Per pagina"): "Per page gives every tube its
   page and a counter, such as 201.3, on the page and in the lists; the tubes drawn already get theirs on Apply."
3. **Cut allowance per end** ("Kniptoeslag per eind"), mm: "Added to both ends of every tube in the cut list, such as
   15 for the depth a push-in fitting takes."
4. **Estimated lengths** ("Geschatte lengtes"), a small table with the columns From location, To location ("Van
   locatie", "Naar locatie", each a list of the project's locations as Project structure names them, `+CAB`) and
   Length mm ("Lengte mm"), a row's × to remove it and **Add a pair** ("Paar toevoegen") under it; the To list starts
   with **Same location** ("Zelfde locatie"), the length within the From location. "A tube without a typed length
   takes the length of its two ends' locations, marked as an estimate; a length typed on the tube wins." The rows
   stand in the order they were added; the refusals are [11](11-concepts-rules.md) §2.4's.
5. **Leakage allowance** ("Lektoeslag"), %, empty showing 10 in the derived colour: "Added to the air of every
   supply for the leaks of its fittings and tubes, such as 10." ("Opgeteld bij de lucht van elke voeding voor de
   lekken van haar koppelingen en slangen, zoals 10.")
6. **Warn above load share** ("Waarschuwen boven belastingsgraad"), %, empty showing 70: "A cylinder whose load is
   more than this share of its advancing force is warned, such as 70." ("Een cilinder waarvan de last meer is dan
   dit aandeel van zijn kracht bij uitschuiven krijgt een waarschuwing, zoals 70.") The refusals of both are
   [§5.7](11-air-force.md#57-air-consumption-and-force)'s. Items 5 and 6 stand after item 3, above the Estimated
   lengths table: the dialog draws its fields first and its table under them.

The toast after Apply says what changed: the default tube ("The default tube is 6/4 mm PU now: every tube without one
of its own takes it."), the tubes numbered ("11 tubes numbered: 201.1 … 201.11."), the estimates ("3 estimates: 9
tubes take one."), the two shares ("Leakage allowance 15 %: every supply's total counts it." / "Load share warned
above 60 %: 2 cylinders are above it."); like every toast, each ends with a full stop, Propose fittings…' too ("22
fittings set.").

A pick with Make this the project's default embeds a library part in
the same undo step (`project.settings.set` takes `copies`, as `connect` does for a tube's part), and the tool draws
with Default from then on. Fluid settings…' Default tube list is a form's closed list, without group headings, its
choices the tubes by their IDs, as the Tube tool's list names them, so that another maker's tube of the same number
is never the one chosen; a script may still name a tube by its number. Writing
the estimates from the form keeps each row's locations and length, not a row's unknown members. Propose fittings…
stands in the Tube table's tool line and on the Fluid tab's Lists group (every fluid command has its button there),
its icon a ring on a line (Tabler `git-commit`). Its preview gives each group a None entry beside the parts that fit,
and its Not proposed part, after the ports with no thread, says "-201M5:A: its device has no part; Edit ▸ Choose part…
gives it one." ("-201M5:A: het apparaat heeft geen artikel; Bewerken ▸ Artikel kiezen… geeft het er een.") and
"-201M6:A, -201M6:B: their tubes have no size; give them a tube part in the Tube table." ("-201M6:A, -201M6:B: hun
slangen hebben geen maat; geef ze een slangartikel in de Slangentabel."). A fitting is set in the Tube table's **Fitting A** and **Fitting B** cells, each a list of the parts that
fit that end, and not in a tube's Properties; a library part chosen there is embedded in the same step (`fields.set`
takes `copies`), as the Tube part row does. A tube's Tube length chip reads "estimate", its tooltip "computed · +CAB →
+FLD, Fluid settings…".

The device's fluid actions stand on its symbol's menu as on
its rows, so a valve terminal's box offers Add valve and Generate overview…. **Add valve at position n** is the window
action `fluid.valve_add {module, position}`: one `valve.set_occupancy` with the part of the terminal's other valves,
else the system libraries' valve for its positions (the first by part number of the parts that name solenoids the
module's map names, with no PLC section and no CP pattern, embedded in the same step; `Session::fluid_menu`), then the
new valve's symbol on the pointer (`place.pick` of its main function) when the page shown takes it, and a toast that
names it. **Generate overview…** without a row acts on the selected valve terminal; while none is selected it is greyed
with "Select a valve terminal first: on its page or in the Fluid panel", and on a device that is no terminal with
"The selection is no valve terminal: a valve terminal is placed from a part with valve positions".

**A tube's Properties** show, beside Line kind, Tube part and Tube length, three derived rows. **Tube number**
("Slangnummer") is the wire's number row ([08](08-numbering-terminals-cables.md) §5.6): the number of its tube; one
typed there is the tube's own, on its every line (§2.4 rule 9 of the [concepts](11-concepts-rules.md)), with the chip
"frozen" and the note "Typed by hand: it stays as written. Empty the field and the tube is numbered as Fluid settings…
says."; emptied, the tube is numbered again. So a number two tubes show (EW-FL-022) is changed by hand. **Medium** is
the medium its net carries, its chip saying where it is defined ("medium defined at -201X1:1", else "carried through the
valves"), chosen among the project's media (one `fluid.medium.define` at the tube's end through
`Session::layout_edit`, which replaces the net's definition). **Tube**, its effective specification ("6×4 mm PU"),
its chip naming the sources of its size and material (the project's default tube, a medium's, a tube part's, its own
override; §5.4), is read-only. Its **Tube length** shows a typed length as typed, an estimate as a derived value with
the chip "estimate" ("schatting") naming its two locations in its tooltip ("+CAB → +FLD, Fluid settings…"), and a
missing one empty; a length typed there replaces the estimate, and clearing it brings the estimate back. **The Fluid panel's tool line** offers Fluid settings… and New medium…, the Project tab's
actions.

The Medium row's list ends in **New medium…**; the medium its form makes is set
on the row's tubes. While the project has no medium, the list (and the tube's and the source's menus) offers New
medium…'s usual media first ("Compressed air, 6 bar"): one is made and set on the row's ports in one undo step
(`fluid.medium.edit {set, at}`). While the port's own net defines a medium the list and the menus offer **None**,
which takes the definition off (`fluid.medium.define` without a medium); a line whose medium comes through the valves
refuses it and names the supply as the place. A row whose only action is Edit opens its editor from its "…" at once. **A source's Properties** (a device with a function on
a FnDef of category `Source`, the air-supply point) show the same Medium row among their Key rows: the medium its port's net carries
and where it is defined, set at its port.

**A medium is changed where it is seen**, as a potential definition is. The sheet of a source and of a fluid line
reaches the medium its net carries: **Pressure (bar)** stands under the Medium row, the medium's other fields in the
closed topic "Medium Compressed air": what a person can set, among it its **Default tube**, a tube part of the project
or of a library (`fields.set` `tube_part`, `default_tube.part`); a member that only a command writes (its temperatures, a
tube per line kind) is no row. The Medium table types its Medium, Pressure, Kind and Default tube cells, Kind (Pneumatic,
Vacuum, Hydraulic) being a column offered under Columns, in the window and in the printed medium overview. Each is a
`fields.set` of the `medium`, one undo step, its other values kept: the change holds for every supply that gives the
medium. Where several do, nothing changes in silence: the line under Pressure names the other supplies ("Also for
-201X1: the pressure changes there too."), on a tube every supply, and the toast says whose circuits changed ("The
circuits of -201X1 and -201X8 now have Compressed air, 4 bar."), from the Medium table too. On a supply's sheet the row
and the toast offer **New medium** (`fluid.medium_own`): this supply gives a medium of its own, named after the other
with the next free number ("Compressed air 2", "Perslucht 2"; no two media look alike in a list), with the other's values
and the pressure just typed, which is taken back at the other supplies, one undo step; with nothing typed the medium is
made first and its Pressure opens.

**One word.** The window calls a drawn fluid line a **tube** (Dutch *slang*): Draw ▸
Connect ▸ Tube, a tube's Properties headed "Tube (Working)", the refusals, the medium's count ("3 tubes"), the layout
findings; "line kind" stays the attribute (Working, Pilot, Exhaust, Drain, Flexible), "fluid line" stays this document's
and the format's term. **The Fluid panel's table** lists the tubes drawn: `NavKind::Fluid`'s columns are the tube
table's (`NavKind::source`), and each tube's first row in the tree carries the tube list's cells.

---

## 8. Outputs

### 8.1 Pages

- **Fluid pages** (203–206) render from `page_display_list` like every page. They show the derived texts of §3.1,
  the port designations and the line styles of §2.4. Tube colour is printed as a code text only when the arrangement
  asks for it. The house PDF stays monochrome.
- **Assembly-overview pages** (201, 202) follow §5.5.
- **Generated report pages** are added for the fluid row sources below, as report blocks
  ([09](09-reports-forms-output.md) §2.4: `tube_list`, `valve_terminal_config`, `medium_overview`); the tubes to cut
  are the Tubes group of the cut list ([13](13-workshop-lists.md) §9.3).

### 8.2 Row sources

All row sources are deterministic, sorted naturally by tag, with ties broken by ID. Each one feeds PDF, XLSX and CSV
alike (ADR-0018, FR-EXP-002).

| Row source | Columns |
|---|---|
| Tube list (FR-FLU-012, 1.0) | tag, from DT:port (role), to DT:port (role), medium, line kind, od×id, material, colour, tube part, length + source (typed, estimate, missing), fittings A/B, location change, page/cell |
| Tube cut list (FR-FLU-013, 1.0) | the Tubes group of the cut list ([13](13-workshop-lists.md) §9.3): one row per tube, by its name, the tubes of one tube part (else material, od×id and colour) and piece length together: the cut length (length and the allowance at both ends) rounded up to the cut increment, total, an estimate after "≈"; after each part's pieces its order row: pieces, total, order length |
| Tube labels (FR-FLU-013, 1.0) | per tube end: text by marking scheme (tag, or destination "-203Q1:A" / "-201U3-Q1:2"), marker part (the stock's first marker that marks tubes) |
| Valve-terminal configuration (FR-FLU-015, 1.0) | position, module DT, module part, order code, valve DT, valve part, solenoids, channel and address, function text / process tag, occupancy and state (what is on the position, with a state other than the default: "valve", "valve, spare"; never that a valve is used, which a function text "Spare" would contradict), drawn at |
| Medium overview (FR-FLU-016, 1.0) | medium, sources (DT:port), p_nom, quality, consumers (devices whose port 1 lies in the zone, and the actuators it reaches), default tube, consumption (the supply's total in Nl/min, [§5.7](11-air-force.md#57-air-consumption-and-force) rule 9) |
| Fluid BOM lines (FR-FLU-014, 1.0) | Tubes as consumables in m per tube part, each tube its cut length, after "≈" where one is an estimate; fittings per end; plugs and silencers from closures and devices; blanking plates; configured assemblies in assembly mode (FR-REP-005); field devices supplied by others excluded |
| Actuator list (FR-FLU-036, 1.0) | one row per actuator ([11](11-actuators-sensors.md) §3.4): tag, function text, part, valve (the valves whose tracked target it is), outputs by solenoid ("14 Q0.0 / 12 Q0.1"), retracted sensor and its input, extended sensor and its input, intermediate sensors with inputs ("-201B5 I4.4"), the tubes at its ports with their size ("A 201.3 6×4"), cycles per minute, load, speed, pressure, force advancing and retracting, load share, air per cycle and per minute, flow needed, valve flow ([§5.7](11-air-force.md#57-air-consumption-and-force)), page/cell |
| Air consumption (FR-FLU-044, 0.5.0) | per supply (§5.7 rule 9): the medium with its pressure, definition points and total; its actuators: tag, function text, part, cylinder ("32/12 × 100 mm, double-acting"), pressure, cycles per minute, cylinder Nl, tubes Nl, per cycle Nl, per minute Nl/min, note (why not counted); its leakage allowance; the air its units pass that another supply counts, by that supply's medium; its units: tag, part, nominal flow, the flow passed and its share; then No medium and All supplies; the notes |

The row sources are `tube_rows()`, `valve_terminal_rows()` and `medium_rows()` of
`ew-derive`, shared by the report kinds and the SQL views. A terminal that is its own valve module (EW-GEN-VTM-1:
positions of its own, no child with positions) has a row per position after its own row, and its valves no module
rows (the sample's -201K1 lists positions 1 to 4 with -201K1-Q1 … -Q4, solenoid 14, Q0.0 … Q0.6, then its input
module -201K1-K1). The configuration
list's **Order code** column ("Bestelcode") stands after Module part: a terminal's row prints its first order code, and
each further one stands in a row of its own under it with that cell alone; a terminal without one leaves it empty. It
lists a terminal's positions up to its count (§3.2 of [11](11-concepts-rules.md)). A column the list gains later
stands after Occupancy, so that a sheet read by column keeps its columns: **Drawn at** ("Getekend op") is the first,
a position's place the cell's that holds it on a terminal drawn as its positions ("202-D2", on the part that holds
it where the terminal is drawn in parts), else its valve's symbol's, else empty, and a terminal's row and a module's
the place of its main representation (a module of inputs: its card). A valve's **Function text** is its own ("Spare"),
else the text of the actuator it drives, as the I/O list prints it at the valve's output ([10](10-plc-behaviour.md)
§3.4); the process tag has a column of its own. The tube
list prints lengths in metres, an estimate after "≈" with the source "estimate" ("schatting"), a typed one with
"typed", none as "—" with "missing". The cut list's Tubes group counts the pieces of each tube part and cut length;
after the pieces of a part (else of a material, size and colour) stands its **order row**: Part number and
Description as its pieces', For "Order length" ("Bestellengte"), Pieces their count, Total m their total, and the
cut list's column **Order m** ("Bestel m", empty in every other row) that total rounded up to the part's order
increment (the total itself where it names none); "≈" where one of its pieces is an estimate, and "Order length · 2
pieces without a length" where pieces have none, which it does not count. A tube cut on site stays out, counted in the
list's head ([13](13-workshop-lists.md) §9.3), and the parts list counts it. The tube list's **Location change** names
the two locations a tube joins ("+CAB → +FLD"); where a tube from a cabinet ends on a device that stands on the machine
under the cabinet's own location it says "+CAB → on the machine" ("+CAB → op de machine"), so that the fitter finds
every tube he cuts on site by that column, and EW-FL-014 judges such a tube as one that changes location. The tube
labels give one row per tube end with the line tag, else the far end, on the stock's first marker that marks tubes,
none where the stock holds none ([13](13-markers-labels.md) §5.3). The parts list counts a tube part's metres as the
sum of its tubes' cut lengths, not rounded, after "≈" where one is an estimate; a tube without a length counts none, as
before. The medium overview counts as consumers the **valves** whose port 1 lies in a net carrying the medium (not the
supply plates that feed it) and the **actuators** whose consumer port (a cylinder's A or B) does, so a medium set on a
working line counts the cylinder it feeds. The fluid BOM lines are part lines of a device: a closure's part on the
device of the closed port, a tube's part on the device of its from end in metres, else of its to end (a tube from a
tee), a fitting on the device of its end, and a tee on the owner of the lowest tube at it that has one; a tube between
two tees has no owner.

The actuator list is `actuator_rows()` of `ew-derive`, the report kind `actuator_list` ("Actuator list" /
"Actuatorenlijst"), a report block like the tube list's, and the Actuator table's rows. An input cell prints the
address alone ("I0.3"); a sensor without one prints "not connected". How the signal gets there is a column of its
own per end, **Retracted connected through** and **Extended connected through** ("In aangesloten via", "Uit
aangesloten via"): "plugged into -201K1" ("ingestoken in -201K1") for a plugged sensor, with its connecting cable
where the sensor's part names one ("plugged into -201K1 with SC-M8-5", "ingestoken in -201K1 met SC-M8-5"), the
terminals its electrical symbol's wires land on, strip by strip in drawn order, for a wired one ("through
-X1041:3,4,5", "via -X1041:3,4,5"), its lead before them once it is a cable ("by -104W2 through -X1041:3,4,5", "met
-104W2 via -X1041:3,4,5"),
"wired directly" ("rechtstreeks bedraad") where they land on none; offered (`ColumnDef::offered`), so the window's
Columns and List columns… add them and the CSV always carries them. The sensor's Properties rows keep the place in
their words ("I0.3 (105-C4)"). A position without a sensor is empty. **Its page prints the columns it printed before
the air and force came** (tag to tubes, then page/cell): the eleven from cycles per minute to valve flow are columns of
the kind that a block prints only where List columns… ticks them ([09](09-reports-forms-output.md) §3.8;
`ColumnDef::offered`), so a project made before them prints the same list page; the CSV, XLSX and `ew export report`
carry every column.

The air consumption is `air_rows()` of `ew-derive` ([§5.7](11-air-force.md#57-air-consumption-and-force)), the report
kind `air_consumption` ("Air consumption" / "Luchtverbruik"), a report block like the medium overview's and the Air
consumption tab's rows. Its supplies stand in natural order of the medium's name, each a group: its header the
medium, its pressure, its total and its definition points, a heading row that prints across the table ("Compressed
air · 6 bar · 40.1 Nl/min · from -201X1:1", the figures in their own cells too for the CSV and the tab); its rows the
actuators of rule 9 and those of rule 11 in natural tag order; its footer the leakage allowance ("Leakage 10 %", the
allowance in Nl/min), one row per other supply that counts air its units pass ("Counted in Clamping air", §5.7 rule
10) and one row per unit in natural tag order ("-201X1 · EW-GEN-AIR-1 · nominal flow 1 500 l/min · passes
40.1 Nl/min · 3 %"). Then the group No medium (its header a heading row as well), with any supply the row All
supplies (the last row of the table), and the **notes**, rows after the last group that print on the last page and
in the CSV and XLSX. **The page prints nine columns**: Consumer, Part, Cylinder, Pressure bar, Cycles/min, Air/cycle Nl, Air/min
Nl/min, Nominal flow l/min and Note, the tab's own; Function text, Cylinder Nl and Tubes Nl are offered in List
columns…, as twelve columns do not fit the house table with every heading at one size. A number column is as wide as
its heading at the full size in the wider of English and Dutch, and the texts share the rest, so the headings print
at one size; the CSV and XLSX carry all twelve. The notes:

1. "Average demand at the cycles per minute typed for each actuator, in litres of free air at 1.013 bar (Nl), at the
   working pressure that reaches each port." ("Gemiddelde vraag bij de cycli per minuut die voor elke actuator zijn
   getypt, in liters vrije lucht bij 1,013 bar (Nl), bij de werkdruk die elke poort bereikt.")
2. "Per cycle: the cylinder's swept volume each way × (p + 1.013)/1.013, the inner volume of its working tubes ×
   p/1.013, each once. Force: p × area, theoretical; a single-acting cylinder's spring is not deducted." ("Per
   cyclus: het slagvolume van de cilinder in beide richtingen × (p + 1,013)/1,013, het binnenvolume van zijn
   werkslangen × p/1,013, elk eenmaal. Kracht: p × oppervlak, theoretisch; de veer van een enkelwerkende cilinder is
   niet afgetrokken.")
3. "Not counted: stroke times and the peaks of movements that overlap; pressure drops in tubes, fittings and valves;
   flow controls; dead volumes; ejectors, nozzles and other consumers that are no actuator. A nominal flow is the
   maker's figure in l/min of free air." ("Niet geteld: slagtijden en de pieken van bewegingen die samenvallen;
   drukverlies in slangen, koppelingen en ventielen; smoorventielen; dode volumes; ejectoren, blaasmondstukken en
   andere verbruikers die geen actuator zijn. Een nominaal debiet is het getal van de fabrikant in l/min vrije
   lucht.")
4. "≈: a tube length is an estimate, or missing and not counted." ("≈: een slanglengte is geschat, of ontbreekt en is
   niet geteld.")

Every input of a figure is printed (the cylinder's sizes, the pressure, the cycles; a tube's inner diameter and length
in the tube list), so a person can check a cylinder against a maker's calculator from the report alone: the cylinder
Nl column (ticked in List columns…, or in the CSV) is the calculator's figure without tubes. `ew export report --kind
air_consumption` exports it.

### 8.3 Exports, CLI and SQL

- **CLI.** `ew export tubes` (1.0, listed in [17](17-extensibility.md) §3.3) exports the tube list. The cut list, the
  valve-terminal configuration and the medium overview export through `ew export report --block <name>
  --format pdf|xlsx|csv` over the same row sources.
- **Queries.** `ew query medium_zones --json` and `ew query tube_props F1 --explain` (the per-line accessor of
  `tube_props_of`), which prints the provenance of each field.
- **Production package.** The package carries the tube pieces in the cut list's Tubes group, its Excel file
  ([13](13-manufacturing-outputs.md) §8.2); no reader asks for the tubes as data of their own.
- **SQL projection.** [17](17-extensibility.md) §6.1 lists three fluid views at 1.0 and leaves their columns to this
  document (FR-EXT-032, ADR-0017 amendment 2; `api_v1` is Preview until the 1.0 freeze). Column names follow the
  `api_v1_wire` conventions (`*_nm` lengths, `prov_*` provenance):

  | View | Row | Columns |
  |---|---|---|
  | `api_v1_fluid_line` | one physical tube (§5.1) | `id, tag, line_kind, from_device_id, from_tag, from_port, from_role, to_device_id, to_tag, to_port, to_role, fluid_net_id, medium, od_nm, id_nm, material, colour, tube_part, p_rating, length_nm, length_source, fitting_a, fitting_b, from_location, to_location, page_id, cell, prov_tube` |
  | `api_v1_valve_position` | one position of a valve module | `module_id, module_tag, position, occupancy, valve_id, valve_tag, valve_part, solenoids, channel_ids, addresses, function_text, process_tag, target_id, target_tag, state` |
  | `api_v1_medium` | one project medium | `id, name, code, discipline, p_nom, quality, source_cps, consumer_count, default_tube` |

The three views have the columns above (`cell` is NULL: a tube has no frame cell; `prov_tube` is a JSON object of the sources). The report kinds export with `ew export report --kind tube_list`
(and the others' names); `ew export tubes` is not built, it would repeat that command. `ew query medium_zones` and
`ew query tube_props` are built.

---

## 9. QET pneumatic import

### 9.1 Mapping table

QET pneumatic elements have unnamed generic terminals. The 5/2 valve definition
`502010601000_5_2_way.elmt` has six terminals with `type="Generic"` and `name=""`
([plc-bus-fluid](../research/plc-bus-fluid.md) §9.2). Port semantics therefore come from a user-extendable table
(FR-IMP-018). The table is the fluid part of `symbol-map.csv` ([07](07-symbols-parts-macros.md) §3.6).

| Column | Content |
|---|---|
| `match` | QET element UUID or collection path glob |
| `ew_symbol`, `fndef` | e.g. `ew.iso.valve-5-2-sol-spring` |
| `cp_map` | QET terminal key (terminal UUID if present, else the definition-order index) → EW designation and role |
| `coils` | Solenoid designations to create: `14` |
| `line_kind_from_style` | Dashed conductor → Pilot, otherwise Working |
| `confidence` | `verified` (checked against the corpus) or `draft` |

| `match` (examples) | EW symbol | `cp_map` | Coils | Confidence |
|---|---|---|---|---|
| `50_pneumatic/5020_velves/502010_control/50201060_5_2_way/**` | `ew.iso.valve-5-2-sol-spring` or `-pilot-spring` by element variant | 6 terminals → 3, 1, 5, 2, 4, — (index order ▲, read from the element file) | 14 for the solenoid variant | draft |
| `50_pneumatic/5030_actuators/**` double-acting ▲ | `ew.iso.cylinder-double-acting` | 2 terminals → A, B (`Consumer`) | — | draft |
| Process 2-way valve element of the pilot's library ▲ | `ew.iso.process-valve-2way` | process ports, not fluid | — | draft |
| Any other `50_pneumatic/**` | Kept in the project's "QET import" library, `rep_type = Fluid`, CPs `Generic` (FR-SYM-018) | — | — | review item |

The shipped rows are generated in CI from the QET element corpus (24 example projects plus the elements
repository). A QET conductor with both ends on mapped fluid CPs becomes a
`Fluid` connection. A conductor with mixed ends goes to the review list. Page type `Fluid` is inferred when the
mapped representations on a folio are mostly fluid, and is confirmed in the review.

### 9.2 Text recognition and valve-terminal reconstruction

Free texts near mapped fluid symbols become data (FR-IMP-017). The recognisers, their default patterns and their
confidence levels are those of [14](14-interop.md) §4.12; this table states only what they mean for fluid symbols.
Uncertain matches go to the review list:

| Recogniser ([14](14-interop.md) §4.12 default) | Becomes on a fluid symbol |
|---|---|
| PLC address `^%?(I\|Q\|E\|A)(\d+)\.([0-7])$` | Pending channel binding `{coil CP, address}`, resolved by `ApplyImport` once the module exists ([10](10-plc-and-bus.md) §3.3 A7; MF-19) |
| Process tag, project regex (default `^[A-Z]{2}\d{2}-[A-Z]-\d{2}$`, PQ-18) | `process_tag` on the valve until a field device exists (§3.3) |
| Keyword "Spare" (configurable list) | Manual function text "Spare" kept; state Spare proposed in the review list |
| Port number `^(1\|2\|3\|4\|5\|12\|14\|82\|84)$` and the grouped "3 1 5" | Consumed. A mismatch with `cp_map` is a review item |

QET has no device or assembly concept for a manifold (MF-20). The importer reports the untagged valve elements
(EW-IMP-112) and the drawn overview count against the detail pages (EW-IMP-110: 5 drawn on -202U2 against 4,
[14](14-interop.md) §4.13). The **valve-terminal reconstruction assistant** (FR-IMP-039, MVP Should) then builds the
assembly. It is a previewed command in `ew-commands` that runs on the model after `ApplyImport`, because importers
never see the model (ADR-0021, ARCH §3 rule 4):
1. **Children.** It reads the overview folios (201, 202) and proposes the head and its children from the tag texts
   in left-to-right order: -201U2 … -201U9, -202U1 … -202U3.
2. **Valves.** It groups the valve symbols on the detail folios by the module tag text above them (-201U3 at
   203-B4, -201U4 at 203-B12), in left-to-right order, as positions 1 … n.
3. **Bindings.** It resolves the pending bindings from the recognised addresses ([10](10-plc-and-bus.md) §3.3 A7).
4. **Preview.** It shows the hand-drawn overview's count against the proposed children (MF-14, FR-CHK-022) and
   regenerates the overview on accept.

---

## 10. Edge cases and pitfalls

1. **A fifth valve on a 4-position sub-base** (D-10). Strict mode refuses it (FI-02). An import creates children
   only through the assistant, which proposes four positions and reports the fifth drawn glyph (FR-CHK-022).
2. **Changing 571334 to a double-solenoid part.** N-FL-1 adds coil 12; N2 (N-FL-3) finds channel 2p + 1 already
   bound to coil 14 (as drawn). EW-FL-002 and EW-PLC-012 report it; nothing is rebound silently.
3. **Moving a module across the overview break.** Its page-based tag changes (-201U9 → -202U4). The preview lists
   it; freezing the tag keeps shop labels valid.
4. **Spare valve vs blanking plate** (▲U-36). The BOM count of 571334 changes (28 vs 8). The occupancy toggle is one
   previewed command, and EW-FL-001 does not fire for `Blank`.
5. **Supply plates and D-40.** -201U9 sits mid-manifold (▲U-24). Without separator data it taps the same gallery
   zone as -202U3, and galleries pass through the CPX block -202U1. Only the configurator plugin (EW-FL-003, 1.x) can
   call that topology impossible.
6. **External pilot supply.** With `pilot_supply = External`, a terminal without a line to its X port raises
   EW-FL-010 for the pilot gallery as well.
7. **Tubes leaving the cabinet.** F1 is one tube from -201U3-Q1:2 to -203Q1:A unless a bulkhead device splits it
   (EW-FL-014, optional). Lengths across locations stay `Manual`; 1.x routing covers the cabinet side only.
8. **Vacuum and bistable valves.** An ejector's vacuum port carries `Vacuum(root)` and a direct air–vacuum join is
   EW-FL-005. A bistable valve (`rest = None`) propagates over the union of its positions like any other.
9. **Deleting or copying.** `Device.parent` defaults to *forbid* ([03](03-domain-model.md) §4.2), so deleting a
   sub-base asks first. On explicit cascade it deletes its valves and channels and the tubes ending at their ports,
   and drops their `Drives` links, listing bindings, tubes and links in the preview (FR-DEV-030). A pasted valve
   takes the next free position; a full module refuses the paste.
10. **Determinism.** Gallery order, propagation order, tube counters and cut-list grouping break ties by position,
    then by ID, never by hash order or wall clock (NFR-REL-07).
11. **Hydraulics** (1.x, FR-FLU-025). The same records with `discipline = Hydraulic`, letter roles P, T, A, B, X,
    Y, L, and hose data (identification, manufacturing date, pipe class). A hydraulic CP never joins a pneumatic net
    (FI-01). The other media EPLAN Fluid covers (lubrication, cooling, cooling lubricant, gas;
    [eplan-features](../research/eplan-features.md) §17) are further `discipline` values, also Later. Until they
    exist, a liquid is filed as hydraulic, so that it is no air supply
    ([§5.7](11-air-force.md#57-air-consumption-and-force) rule 9), and a gas as pneumatic, whose air a cylinder
    counts in Nl as it counts compressed air's.

---

## 11. The valve terminal as data

The tests open the sample project (`fixtures/sample/`), whose page 201 draws a
valve terminal with two used and two spare valves.

### 11.1 Folios 201–206 as data

**One value, one place.** A used valve carries no function text: the process tag is stored once, on the field
device, and prints on the valve through the `FunctionText` slot's `ProcessTag` fallback, as in the module typical of
[07](07-symbols-parts-macros.md) §9.3. A spare valve keeps the manual function text "Spare". Reports keep function
text and process tag as separate columns ([10](10-plc-and-bus.md) §3.4). Changing a module's start re-renders its
valves' address texts in the same commit (FR-FLU-005); renumbering leaves process tags untouched (FR-DEV-012).

### 11.2 Expected results

The fluid rules are tested on small models built in code: `crates/ew-checks/tests/it/fluid.rs` (EW-FL-001, -002,
-004, -011, -013) and `fluid_media.rs` (EW-FL-005, -006, -007, -009, -010, -012). EW-FL-004 counts in the release
run (`o r`, §6).

### 11.3 Defects prevented

| Defect | Class | Mechanism in this area |
|---|---|---|
| D-04 BOM without valves and quantities | S | Parts on the 28 valve devices aggregate to 571334 × 28; tubes and fittings at 1.0 |
| D-09 no fluid reports | S | Tube list, cut list, labels, valve-terminal table and medium overview as report blocks |
| D-10 5 vs 4 valves | S + I + C | Generated overview (§5.5); FI-02; FR-CHK-022 for imports |
| D-26 odd-bit addresses | S + C | Printed addresses come from bindings; the map normaliser binds by part data; EW-PLC-012 reports deviations ([10](10-plc-and-bus.md)) |
| D-27 untagged valves and process valves | S | Child tags; field devices with process tags and location; `Drives` links |
| D-28 fluid model incomplete | C | Media, galleries, tube specs; EW-FL-001 (MVP), EW-FL-007, EW-FL-008, EW-FL-010 (1.0) |
| D-36 order code vs components | S | `Assembly.configs`; PART DATA as an embedded block; BOM modes |
| D-40 CPX block inside the MPA section | A | EW-FL-003 decoder plugin (1.x) |
| D-41 assembly tagged from two pages | S | One assembly identity spanning both segments and all fluid rows |

---

## 12. Scope by release

The milestones are in the [roadmap](../../ROADMAP.md); what is built is stated in §2 to §8. The shipped ISO 1219
pneumatic library covers the families of PBF §9.2 and is checked by the library's fluid symbol lint (`ew-library`,
test `fluid_symbols`).

