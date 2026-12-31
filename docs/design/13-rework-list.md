# Manufacturing outputs: the rework list

A chapter of [Manufacturing outputs](13-manufacturing-outputs.md) §3.5: the list of what a fitter changes in a built
cabinet since a release. What moved, was drilled or set in the cabinet is in [the cabinet in the rework
list](13-rework-cabinet.md); a reference to §3.5 of [13](13-manufacturing-outputs.md) reads here.

---

## 3.5 The rework list

**Between which states.** The project as it is now and a release: by default the last released revision, whose archive
the program finds where the project keeps its archives ([05](05-project-format-and-persistence.md) §14.2), or an
archive file the person chooses: a release's archive, or the project's own archive (`.ewz`), exported before a change
that needs no release. The archive opens read-only; `wire_record_set()`, `tube_rows()`, `label_rows()`, the part
lines of every device, what each sits on, the plugs and the bus lines run on both states, and so do the layout and the
settings of the devices ([the cabinet in the rework list](13-rework-cabinet.md)).

**Which wire is which.** A wire of now is the wire of the release with the same ID; a wire whose carrier changed (a
junction edit) is matched by its two end CPs, so it is not pulled and added again. Between two revisions, a kept
device's connection points are paired once from both states (`Points`), each point once: (1) same function, pin in the
part (else CP index) and printed name; (2) same function and printed name; (3) same printed name elsewhere on the
device; (4) same function and pin renamed, only where the device prints the old name nowhere any more and the part is
the same one or a version of it (`part_lay::is_version_of`), neither state has a part, or the device's own part was
replaced (where Take off and connect again names both pins). Every end comparison of the rework list (wires, tubes,
bus cables, port closures, port-mounted devices, twin-ferrule reasons and Take off and connect again) asks that
pairing, so two pins swapped in Parts give no false row, names exchanged on a device itself give Move end, and a first
part or an added block that prints other pin numbers gives Move end regardless of contact order. One-step command
previews keep the plain matching by index (`wire_changes`, `tube_changes`, [16](16-ux-ui.md) §7.6). A tube and a bus
cable are matched the same way, a bus cable also by the cable that carries it, and a device by its ID.

**The same wire for the fitter.** A wire of the release that is gone and a new wire are one wire to the fitter when
both are numbered and they have the same cross-section, colour and wire part and exactly one end on the same CP: a
person deleted the wire and drew it to another pin, and the fitter loosens one end and lands it there. (Drawn again
between the same two pins on the same page, the wire gets its released number back and has no rework row,
[08](08-numbering-terminals-cables.md) §5.3.) The number the
program gave is no part of it: a wire drawn again to another pin takes the next free number of its page ([08](08-numbering-terminals-cables.md)
§5.3), and where its marker prints the number, the row says to mark it anew. A number of one's own names the wire:
where either carries one, the two must print the same number. The rework list reads them as a
kept wire (`ew_derive::rework`, the one place), so the row is a Move end. A moved end of a kept wire whose cut length
is now longer than the wire's by more than the workshop's Reserve per end is a Replace instead, which says by how much
the wire is too short; where either length is not known (none, or "≈" on a way that no longer holds) the end is moved,
and where the new one is not known its Because says so ("the new way's length is not known: check that the wire
reaches"). The same two lengths decide the row of a thing of which a point moved in the cabinet
([the cabinet](13-rework-cabinet.md) §3.5.9). A new wire takes the first such
wire gone, in the release's order; a cable's core has no number and is never joined so. The preview's numbers (above) keep the
plain matching. Everything that compares the two states by wire reads these pairs: a twin ferrule's partner is the
same wire in both states, so the untouched partner of a wire drawn anew at a twin clamp has no row.

**The order of work.** The rows stand in the order a fitter works, each step under a heading with its rows' count, and
the list's first line says so: 1. Drill and mount (Make holes, Mount, Move, Slide, Move device, Move terminal, Mount
device, Add terminal, Add cable); 2. Pull, take out and exchange (Take off and connect again, Remove device, terminal and cable, Take out, Replace
and Replace device, terminal and cable, Close hole, Change parts, Unplug, Pull, Pull bus cable, Pull tube); 3. Move and
re-make ends (Change core, Move end, Move plug, Re-make end, Check length); 4. Add and replace (Replace, Replace tube,
Add, Add bus cable, Add tube, Plug in); 5. Mark and set (Re-mark, Re-label, Check setting). Within a step the rows follow the table below, then the numbering order of the state each row prints. The
steps are `ReworkStep`, declared once with the actions they hold.

**How a row names a device.** In every column, Change and Because too, and the same in the dialog, the Excel file and
the CSV: without the location of the project's one cabinet as it stands now, else with its location, so that -102F1 of
+CAB and -102F1 of +FLD are `-102F1` and `+FLD-102F1` ([09](09-reports-forms.md) §3.6).

**What a row says.** One row per thing the fitter does. The rows of the metal (Make holes, Mount, Move, Slide, Take out,
Replace and Close hole of a rail or a duct), of a device or a terminal that stands elsewhere and of a setting are
[the cabinet's](13-rework-cabinet.md) §3.5.3; the others:

| Action | When | The Change cell |
|---|---|---|
| Remove device, Remove terminal, Remove cable | a device label, terminal marker or cable marker of the release is gone, or the device is now not fitted ([03](03-foundations.md) §4.2: a valve terminal takes its valves, each a row); a strip that comes out is one Remove device | a device: where it stood in the release (below); a strip also what it holds, as Mount device says it; else — |
| Replace device, Replace terminal, Replace cable | a kept device has another part of its own (another number, or another manufacturer's part of the same number; a manufacturer with another name is the same one) | `part EW-GEN-MCB-1 → OWN-MCB-C16`, every other part that comes or goes, and its label's new text; of a cable that goes through the gland it had, `open its gland EW-GEN-GLD-M16 and close it again on the new cable` |
| Move device, Move terminal | a kept device is in another location, or sits on another device or at another place of it: a sensor on another cylinder or at another position, a valve at another valve position, a module in another slot, a terminal on another strip | `location +CAB → +FLD`; `on -201M1, retracted → on -201M2, retracted`; `on -201K1, position 2 → on -201K1, position 5` |
| Change parts | a kept device has other parts beside its own (a second part, an accessory, a bridge of a strip), got or lost its own, or a port of it is closed another way | `fit 2 × BLOCK-1`; of a part with a place of its own that place, `LMP-22 goes here: Door, page 904 · …`, `LMP-22 comes off here: …`; `take off the bridge 1, 2 (EW-GEN-BRG-2)`; `take its part OLD-1 off`; `at -201Q1:3: plug → silencer` |
| Unplug | the plug of a device comes out of its input and goes into no other | `plug out of I0.3 at -201K1` |
| Take off and connect again | a kept wire or core ends at a device or a terminal that is replaced, or at a contact of an added block that another part takes the place of, on the clamp it had: one row per end. Not where another row has that end loose (Move end, Re-make end), nor for a wire that is cut anew or a core of a replaced cable | `at -102F1:1, the wire stays`; where the new part names the clamp another way, `from -101G1:+1 to -101G1:V+, the wire stays` |
| Pull, Pull bus cable, Pull tube | a wire, a bus cable or a tube of the release is gone, or a wire or a bus line is not laid any more (a device it needs is not fitted, [13](13-manufacturing-outputs.md) §3.3); the cores of a cable that comes out get none, its Remove cable says it | a wire: —; a bus cable: its plugs; a tube: what it is, `PU 6×4 BU, EW-GEN-TUB-6` |
| Change core | a kept wire runs over another core | `core 2 → 3`, with the cable where it is another one; both its markers are printed anew |
| Replace, Replace cable, Replace tube | a kept wire changed its cross-section, colour or wire part (one name for another), became a core or was one; a wire, a cable or a tube is too short for an end that moved or whose device did | `size 1.5 → 2.5 mm²` and every other change; a moved end of a replaced wire as `end -104A1-A1:2 → -104A1-A1:4: a new wire is cut, both its ends made and marked anew`, as the labels of the change print both its markers |
| Replace tube | a kept tube changed its size, material, colour or part | `tube PU 6×4 BU, EW-GEN-TUB-6 → PU 8×6 BU, EW-GEN-TUB-8` and every other change |
| Move end | an end of a kept wire, bus cable or tube lands on another CP | `end -104A1-A1:2 → -104A1-A1:4, the end at -X1041:2/a stays; it keeps its ferrule 0.75, grey collar and its marker`, then how the moved end is made anew and the markers that follow (a Re-make end and a Re-mark change at its new CP). Where the marker of the end that stays says another text now, it says that the marker at the moved end stays and, where the other end is still marked, that the marker there is new |
| Move plug | the plug of a device goes from one input to another | `plug I0.3 at -201K1 → I0.5 at -201K1`; its lead must reach there |
| Re-make end | an end's treatment or part changed; a tube's end: its fitting or tee; a bus cable's end: its plug | `at -104E1:X2: twin 0.75 · 104.7 → ferrule 0.75`; `fitting at -201M1:1: — → EW-GEN-FIT-6` |
| Check length | the length changed, one that Route laid by more than the Reserve per end; of a tube or a cable only a length a person typed (nobody cuts to an estimate); or a point of a wire, a cable, a bus cable, a tube or a plugged device's lead, an end or a point of its stored way, lies further from where it lay than the Reserve per end, or its points went apart by more than both its reserves ([the cabinet](13-rework-cabinet.md) §3.5.9) | `length 600 → 650 mm`; else — |
| Re-mark | the text of a marker at an end of a wire or tube changed | `marker at -101Q1:1: -X1011:L1 → -X1012:L1` |
| Re-label | a device, terminal, strip or cable label's text changed, or a plate in the door has another text, is new or is gone at a kept device | the old and the new text |
| Mount device, Add terminal, Add cable | a device label, terminal marker or cable marker is new; a strip whose first terminals are new is one Mount device, and Add terminal is for a terminal that goes into a strip the release had | a device: where it goes (below), "place missing" where the layout gives a device, or a part of it with a place of its own, none, "in +FLD" or "on the machine" outside the cabinet, "see page 102-D6" where no cabinet is drawn; then its parts; a strip: also `terminals 1 to 8, 8 in all; End bracket: 2 × BRK-6; End plate: 1 × PLT-2`; a terminal: `after -X1021:8` and its part; a cable: its part, with its type where the part's number does not say it, and in Length mm the length a person typed (empty without one) |
| Add, Add bus cable, Add tube | a wire, a bus cable or a tube is new, or a wire or a bus line is laid that was not; the cores of a cable that goes in get none, its Add cable says it | a wire: —; a bus cable: its plugs; a tube: what it is |
| Plug in | a plug goes into an input and came out of none, also that of a new device | `plug into I0.5 at -201K1` |

A device stands when it is in both states: one that gets its first part or loses its last is not mounted or removed, its
parts changed. A **plug** is a channel whose target a person named and at whose pin no wire lands (a sensor plugged into a
valve terminal); a wired channel's target is a statement about the wiring, whose wires have their rows. A bus line whose
cable goes in or comes out with it is that cable's row, which says between which ports, with its plugs. A bus line whose
cable is not fitted is not laid, nor is one without a cable of its own where a device at either end is not fitted: it
has no plugs, and a terminating resistor that goes with its plug has no Check setting. What hangs on a device that moved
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

**Reason** says why a row is there where nobody changed its wire by name, a thing of its own beside the change:
`ReworkItem::reasons`, which `ew-derive` derives from the two states, never from the commands that were run. A row a
person made by name (a size set on the wire's own connection, an end or a length set by hand, a wire moved) has an
empty Because cell. Each reason is a cause the two states show; a change whose cause they do not tell apart (a twin
partner that is a cable's core, which has no number to name it by) gets none rather than a guess. A partner that is
kept is named by its number now, with the release's in brackets where that was another ("102.50 (was 102.40)"); one
that is pulled by the release's, as in its Pull row. The causes:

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
| Check length (a length no person typed that differs by more than the Reserve per end, of a wire whose ends stay: a moved end's new length is its row's own change) | the way no longer holds; the way laid for the release's wiring gone; a way where there was none; another run or door crossing; a workshop setting the length is made with | "its way no longer holds: …" (the stale way's reason, [12-3d](12-3d-routing-thermal.md) §8.5), "its way was laid for the wiring of the release: Route lays it again", "Route laid its way", "Route laid its way again", "the workshop's Reserve per end changed" (Door loop for a way into a door, Cut to, by name) |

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
| `connection` | a wire, a core, a bridge, a bus cable with its plugs, a tube with its fittings | rows: Pull, Add, Take off and connect again, Replace, Change core, Move end, Re-make end, Check length, Re-mark, Change parts (a bridge), Check setting (a plug's termination switch). Not compared: a tube or a bus cable that stays on a replaced device. No work in the cabinet: a part that is only named now. A test walks the kinds: one with a length has its row where an end's device moved |
| `junction` | the ends its connections make; a tee's part | rows: Move end, Re-make end |
| `conductor` | the core: its name, colour and cross-section | rows: Change core, Replace |
| `channel` | the plug in it, and its lead | rows: Unplug, Move plug, Check length, Plug in. No work in the cabinet: its address, which the PLC program takes |
| `device_link` | the cylinder a sensor sits on, and its position there | rows: Move device. A valve that drives a cylinder does so by its tubes |
| `part` | what a part prints and whose it is | rows: Replace device, Take off and connect again, Change parts, Replace, Replace tube, Re-make end |
| `manufacturer` | nothing: a maker's name; which maker a part is of is the part's | no row |
| `project`, `potential_def`, `medium`, `medium_def` | the size, colour and part a wire or a tube takes from a setting, a potential or a medium; the length allowance | rows: Replace, Replace tube, Re-make end, Check length, Re-mark, Re-label |
| `committed_route` | the length of the wire, and the points of the way it lay along in the release | rows: Check length, Replace. Another route is no work where its length is the release's within the Reserve per end, unless a point of the release's way moved ([the cabinet](13-rework-cabinet.md) §3.5.9) |
| `structure_node`, `section`, `structure_box`, `page`, `representation` | the location a device takes from it; the numbers its page gives | rows: Move device, Re-mark, Re-label |
| `enclosure` | the cabinet | rows: Mount, Remove and Replace device, Make holes (new metal) |
| `mounting_surface` | a mounting plate, a door, a side | rows: as the enclosure. Not compared: the side a door hinges on; its earth bond |
| `carrier` | a rail, a duct | rows: Mount, Move, Take out, Replace, Make holes, Close hole; Check length and Replace of a wire whose stored way lay in a duct that no longer runs there. Not compared: its earth bond; a cable, a tube or a wire that Route has not laid, in a duct that moved or went |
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
("1. Drill and mount: holes to make for 2 items · 1 rail or duct to mount · …", a step without work "nothing"; step 5 counts
the labels that Labels for these changes… prints: the markers of kept wires and tubes with another text, whatever row
names them, then the markers and labels for the items above), then shows each step's heading and under it each
row's action and wire (No., From, CP at From, To, CP at To, Colour, mm², Length) and its change, which takes the rest of the dialog's width, with
"Reason: …" under it in the change's own type and colour, since it is read as the change is ([16a](16a-design-language.md)
§4: `type.body`, `color.text.primary`); the ends' treatments, parts, strip lengths and markers are the export's, and the
change names those that change. It exports the rows as XLSX and CSV through the list's writers, the order of work and
each step as a heading row (`heading` in the CSV's first column, as the wire list's headings are); the Excel file prints as
the dialog reads ([the cabinet](13-rework-cabinet.md) §3.5.4);
Labels for these changes… writes the label files of the change only: what is new or replaced, and every text that is new (§5.4). A rework list
is not a page of the drawing set: it compares with a file outside the project.
