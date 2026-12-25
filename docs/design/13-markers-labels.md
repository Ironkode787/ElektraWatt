# Manufacturing outputs: markers and labels

A chapter of [Manufacturing outputs](13-manufacturing-outputs.md): what each wire end's marker says, the rule that
shortens it, the label engine that makes every label of the project and the label files a label program prints from.
The wire records and the ends they mark are §2 to §4 of [13](13-manufacturing-outputs.md); a reference to §5 there
reads here.

---

## 5. Markers and labels

### 5.1 Marking

**The marker text is a project setting**, `WorkshopSettings.marking`, in Project properties ▸ Workshop:

| Setting | Each end prints | 101.1 (-X1011:L1 → -101Q1:1) at -X1011:L1 / at -101Q1:1 |
|---|---|---|
| Destination (default) | the far end (§5.2) | `-101Q1:1` / `-X1011:L1` |
| Wire number | the wire's number | `101.1` / `101.1` |
| Both ends | this end, then the far end, on two lines | `-X1011:L1`, `-101Q1:1` / `-101Q1:1`, `-X1011:L1` |
| Potential | the potential's name | `L1` / `L1` |

A **core** carries no marker unless the shop sets `mark_cores`: its colour or number and its cable's marker identify it
at each end, as EN 60204-1 13.2.1 allows. The end of a pre-assembled cable at the device it belongs to
([08](08-numbering-terminals-cables.md) §7.3) carries none in any setting. A **jumper** on one device carries none
unless the shop sets `mark_jumpers`. A marker set by hand ([13](13-manufacturing-outputs.md) §2.3, a text or "none")
wins for its end: typed in the From marker or To marker cell of the Connections table or the wire's Properties, `—` for
none, an empty text for the marking's own. The wire list's marker columns print what each end carries; the label engine
(§5.3) makes a label of it.

**The wire annotation is not a marker.** A schematic page prints beside a wire its number, cross-section and colours
where the project's annotation mode asks ([08](08-connections-terminals-cables.md) §4.5): it is drawing notation. A
marker is the printed sleeve on the wire's end in the cabinet. With wire-number marking both carry the number, so a
fitter can match them; with destination marking they differ. The drawing's notation is called the **wire annotation**
("draadaanduiding" in Dutch), its tool Annotation, its project setting Wire annotations; "wire marker" ("draadmerker" in
Dutch) means the sleeve only. The stored names (`wire_marker`, `marker_mode`, `show_marker`) stay.

### 5.2 The marker text and the rule that shortens it

**The far end, as seen from the end the marker sits on.** The text is the far end's tag and pin as [13](13-manufacturing-outputs.md) §3.2 prints them,
without the structure the two ends share: within one location `-101Q1:1`; at the cabinet end of 104.4, whose far end is
in the field, `+FLD-104B1:13`; at that field end, `+CAB-104A1-A2:L+`. A terminal is named by tag (`-X1011:L1`); a
level of a block prints its own number; its clamp letter and side are never printed; an external end prints
`ext. L1`; a pin whose designation the device has twice prints its number (`-X1:+#1`; the starter supply names its output pins `+1`, `+2`, `-1`, `-2` itself, so that its page and its lists name a pin alike). The text is data a language does not change.

**Shortening, the same every time.** Where the label's marker part names its lines and characters per line
(`sections.marker.lines`, `chars`), a text that does not fit is shortened by these steps, in order, until it fits:

1. The text as made, one line (two for Both ends).
2. A tag that begins with the product sign `-` loses it: `-104A1-A2:L+` becomes `104A1-A2:L+`. A structure sign
   (`+`, `=`) is never dropped: it says where the far end is. Whoever makes the text says whether it is a tag, never its
   letters: the far end, a core by its cable, and the label of a strip, a cable, a device or a tube are; a wire number, the
   name of a potential (`-24V`), a terminal's number, a function text and a text set by hand (`-24V1 spare`) are not
   and keep their minus.
3. A line too long is broken into the marker's further lines at its last space that leaves the first part within the
   line ("Running (green" and "lamp)" on two lines of 14), else after its last `:` that does, else after its last `-` or
   `+`, never right behind one it begins with: `+CAB-104A1-A2:L+` on two lines of 12 is `+CAB-104A1-` and `A2:L+`.
4. What still does not fit keeps its text whole: the label is marked "does not fit" and EW-MFG-004 names it. A
   character is never cut, because a cut marker names a wrong place.

The wire list prints the lines a label carries, joined by ` / `. Properties and the Connections table show the text
itself, which a person corrects there.

### 5.3 The label engine

`label_rows()` makes every label of the project in the order the fitter applies them, as `LabelRecord`s ([13](13-manufacturing-outputs.md) §2.4). One
engine serves every **label set**, the tube markers of the fluid lists among them.

| Label set | One label per | Text | Copies | Order | Marker part (`marks`) |
|---|---|---|---|---|---|
| Wire markers | marked wire end | §5.1, §5.2 | 1 | the wire list's order, the From end before the To end | wire |
| Terminal markers | terminal and level (one for a terminal of one level) | the designation, a level's own; a second line, the function text, where the strip prints function texts ([08](08-connections-terminals-cables.md) §6.1) | 1 | strips in natural tag order, terminals in mounting order | terminal |
| Strip markers | strip | the strip's tag | 1 | natural tag order | strip, else terminal |
| Cable markers | cable | the cable's tag | 2 (one per end) | natural tag order | cable |
| Device labels | device with a part of its own that is no terminal, strip, cable, enclosure, plate, rail or duct | its tag as on the device itself (`-101Q1`) | 1; 2 where the shop sets labels on the device and beside it | placed devices in mounting order (carriers from the top, left to right), then the others in natural tag order | device |
| Tube markers | tube end | the tube's tag, else the far end as seen from this end ([11](11-fluid-power.md) §8.2) | 1 | the tube list's order | tube |
| Plates | device placed in the door | its function text in the project's language | 1 | mounting order of the door | plate, else device |

A label's **marker part** is the first marker of the workshop stock whose `marks` is the set's (the table's last
column). A strip's name and a door plate have a kind of their own, because their texts are longer than what the
terminals' and the devices' markers hold; a stock without one prints them on those, and the check reports a text they
do not hold. A label without a marker part is printed by the label program on what the person chooses there: the check is
silent, since nothing says what it must hold, and the package says once per set that no marker part of the stock marks
it, with Workshop stock….

**A label that does not fit is a finding of the check**, online and at a release, so no package says Ready over one:
EW-MFG-004 for a wire's end, EW-MFG-024 for the others, one finding per label set. It says what the marker holds and
how many characters the longest text needs, counted after the shortening of §5.2 (`chars_needed`), and leads to the
workshop stock, where a person puts a marker of his own first.

The list kind `labels` lists every label with the columns `set`, `for` ("101.1 at -X1011:L1"), `text_1`, `text_2`,
`text_3`, `copies`, `marker_part` and `note` ("does not fit its marker part"); `tube_labels` lists the tube markers
with the same columns. Both are lists of the report engine, so a person can print them and check them before the
labels are printed, and `ew export report --kind labels` writes them as every list. A row is what it labels: the wire or
the tube with its end, the terminal (with its level where it has several), the strip, cable or device (a plate apart from the device's label),
with that record as its source, so that a block leaves out the rows of a record it excludes and a row opens its record.
The For cell names a device as every list does ([09](09-reports-forms.md) §3.6), whatever the marker's text leaves
out, and a tube in the language the list prints. Every deck of a terminal of several is marked on the
terminal as built, a deck that carries no wire too, so each keeps its marker, and its For names the deck ("-X1021:1 ·
Level 2"). A device that is not fitted ([03](03-foundations.md) §4.2) has no label. A device label's For says where the label goes, from the
layout's one home of a device's place (`label_place`): the place of the placement of its primary part ("-101Q1 · Rail 1
· Mounting plate, page 902 · 48.2–102.2 mm from its left end"; the main switch's one label goes on the switch, its door
handle's cut-out carries the device's plate), a device that mounts on another what it stands on ("-201X2 · on the tube
from -201K1:3"), and a device of a location no cabinet of the layout holds that it is not the cabinet's ("-103M1 · in
+FLD, not fitted in the cabinet"): its label stays in the one file of its marker, where a label program prints every
row as it imports it, and the fitter sends it along with the cabinet.

### 5.4 Label files and the export profile

**One file per label set and marker part**: Output ▸ Workshop ▸ Labels… writes, for each that has labels, one file into
a folder the person chooses, named by the drawing's number, its revision, the set and the marker part's number
(`SAMPLE-E V1.0 Wire markers EW-GEN-MRK-1.xlsx`; a set without a marker part, `SAMPLE-E V1.0 Cable markers.xlsx`), in
the form of the label file's profile. Each file is written whole or not at all. The package holds the same files ([13](13-manufacturing-outputs.md) §8.2).

**The columns and the form are the label file's export profile**, `WorkshopSettings.label_profile`
([13-package](13-package.md) §7): each column of the `labels` list with the heading the file prints, Excel or CSV,
and a CSV's delimiter. Change…, in
Labels… and in Project properties ▸ Workshop ▸ Label file, opens the form of [13](13-manufacturing-outputs.md) §7.3 on
what the project holds: what this build does not know of the profile and of a column it keeps stays as it is. Without
one of its own the project uses the **generic profile**, an Excel file with these columns, which every label program
that imports a table takes, mapping its columns once in its import; Excel because the label program of the shop the
defaults are made for imports Excel:

| Heading | Column |
|---|---|
| Text 1 | `text_1` |
| Text 2 | `text_2` |
| Text 3 | `text_3` |
| Copies | `copies` |
| For | `for` |

**The form of a file** is [13](13-manufacturing-outputs.md) §7.2's. An Excel file has one sheet named after the set; a
CSV has CR LF line ends and its values as they are, never the formula guard of the Excel presets, which a label
program would print ([09](09-output.md) §4.6). A row is one label; its Copies tells the label program how many to
print.

**The Labels… dialog** chooses Every label or the labels changed since a release (where none can be chosen, that place
says why in the Rework list's words, `Session::why_no_release`: "Changed since a release: none yet, the project has no
released revision", or why the release's archive is not found), lists the files, each
with its set, its marker part, its count and a tick; on one line the
profile ("Excel · Text 1, Text 2, Text 3, Copies, For") with Change…; and the line that counts the labels whose text
does not fit their marker part, with Show, which lists each with what its marker holds and what it needs ("Strip
markers on EW-GEN-MRK-2, 1 line of 4 characters: -X1011 needs 5 characters"), and Workshop stock…. The form of the files is the profile's, so the dialog has no form of its
own; `ew export labels --format csv|xlsx` sets it for that one export.

**Presets of named label programs** are left out: a preset that names a program's columns is made from that program's
published import format, when it is at hand ([13](13-manufacturing-outputs.md) §7.4). The export profile is the one
record of an export by profile; a file for a wire machine would be its second kind ([13](13-manufacturing-outputs.md) §7.4).

**Labels for changes.** From the Rework list…, Labels for these changes… writes the same files with only the labels
of the change: **a label belongs to the change when the thing it marks is new or replaced, its text is new, or it stays
behind where a device moved**
(`LabelWhy`, read from the rework list's rows in one place, `why_of`). So it holds the markers of a wire or tube added
or replaced (a new one is cut), the labels of a device mounted (its plate in the door with it) or replaced by another part
(its plate stays), and of a terminal, strip or cable added (a new strip is one row of the rework list; its marker and
those of the terminals that go in with it are all new), and every marker or label whose text changed (a kept wire's or tube's
end, `ReworkItem::remarked`; a re-labelled device, terminal, strip or cable, a plate). An end only re-made or moved keeps
its marker: the fitter takes it along. So does a device that moved with the label on it; where the shop sets a label
beside each device too (§5.3), a device with a Move device row gets one label, for beside its new place. Each file of a change is named so,
"SAMPLE-E V1.0 Wire markers EW-GEN-MRK-1 changed since V1.0.xlsx", so that it is not taken for a file of every label. So that
a person reads which labels they are before he prints them, each file names its labels by the rows it holds
(`LabelFile::named`, one line per label: what it is for and what it says, "102.10 at -X1021:3/a · -102S3:13", in
every language): `ew export labels --since` and `--archive` print them under each file, and Labels… lists them for
"Changed since" grouped by why they belong to the change ("What goes in new", "What is replaced: laid or
mounted anew in place of the old", "Their text changed", "What moved: the label beside it stays behind"), as the rework list says why a row is there. A line of that list has no tick: it is a
read-out under its file's tick, and a file is the choice the dialog offers.
