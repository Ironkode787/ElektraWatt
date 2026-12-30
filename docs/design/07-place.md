# Symbols, parts and macros: Parts, the place for parts and symbols, and the other windows of master data

A chapter of [Symbols, parts and macros](07-symbols-parts-macros.md), whose table says where each section lives.

---

## 5. UI and UX touchpoints

| Touchpoint | What it is | Where it is said |
|---|---|---|
| **Parts** | the one place where a part or a symbol is looked up, seen whole, changed and made: a screen of its own with a list, the open part's sheet, its pictures and its drawing | §5.1 to §5.10 |
| **Choosing or replacing a part** (the device browser: Insert ▸ Device from part, `device.place` with `target = FromPart`; the part dialog: Choose part… and Replace part… on a device, Replace in this project… on a part) | the parts that can stand there with what tells them apart, what follows from the one under the cursor, and one Replace; it changes no part, and opens Parts for that | §5.11 |
| **Symbol browser** (`Insert ▸ Symbol`, palette `device.place`, alias `symbol.place`) | search by name, category, standard number and keyword; previews of the eight turned and mirrored forms; filtered by what the page allows | [16a](16a-layout.md) §5.6 |
| **Macro browser, Save as macro, the library manager** | the Macros and the Libraries navigator | §5.12 |
| **Company-standard wizard** | steps: logo, title-block form, colour and size profile with its stated basis, identifier set, numbering rules, structure nodes, sections, revision format, languages, report blocks; writes a basic project and offers it as the default template | [16](16-onboarding-access.md) |

### 5.1 Parts, the one place

**A part is met in one place.** Looking a part up, seeing everything the program knows of it, changing it and making
a new one are the same surface in three states, and a symbol is drawn there too. The place is called **Parts**. It
is a screen of its own (`Screen::Parts`), built as the main window is, and it shows with or without a project open.
Nothing else in the program edits a part or a symbol: no dialog, no second editor, no form of a tool.

The screen has three columns under its command bar:

- **left, the list** (360 px at 1920 × 1080): what there is, and the way to find one among thousands (§5.3);
- **middle, the sheet** of the open part: its groups one under another on one sheet, with a contents list at the
  sheet's left edge (§5.4). One sheet and not one section at a time, because viewing must show the whole part
  without a click per group, and because it reads as the data sheet a person types from;
- **right, the pictures** (500 px): how the part is drawn on a schematic and how it stands in the cabinet, drawn by
  the same code that draws a page, and under them **Ready for**, what the program's features still lack of this part
  (§5.7). The pictures stand beside the data and not inside a group, so that a number typed shows at once what it
  does. Each picture stands in a box of a fixed height, which holds the picture or the sentence that says what it
  waits for, so that Ready for keeps its place while a part is typed (§5.4).

At 2560 × 1440 the list is 420 px and shows more rows, the sheet stands in two columns of groups so that a part is
in view whole, and the pictures are larger; nothing is stretched.

**The command bar** has two tabs. **Part**: Back; New part, Another like it, New symbol; Import, Export; Make my own from it, Keep
in my parts, Replace (§5.11: it acts on the open part and is greyed with "No part is open in Parts." while none is);
Remove; and at the right end Discard and the next step, Save. **Drawing**: To the part; Select, Line,
Rectangle, Circle, More shapes, Text; Pin, Text field, Other marks; the drawing grid and Snap; Test on a page; and
the next step: Done, or for a drawing that was opened from a page, Save and place on that page (§5.6). Drawing is greyed with its reason while nothing is being drawn. No button is hidden or moves by
state: one that cannot run stands greyed and says why. The tooltips of Another like it and of Make my own from it say in a
line what differs: the first leaves every device its part, the second is his copy of a part he cannot change, which
Save can give them.

**The three states.**

- *Viewing.* A part that is the person's own shows each value in its field, without a frame until the pointer or the
  focus is on it. A part that is not his (§5.8) shows its values as text and one line under its heading that says
  why and offers the way on.
- *Changing.* There is no mode to enter. A value typed makes the part "Changed, not saved" in its heading; Save and
  Discard are then enabled. Undo and Redo step the place's own history of the open part. A field's text is read and
  checked as it is typed, and what is wrong is said on the field's own line in words; nothing the program says moves
  a field (§5.4).
- *Making.* New part… asks one question first (§5.5); the sheet then is a part's sheet like any other, "New, not
  saved".

One session model holds the open part whatever opened it (`PartSheet` of `ew-api`: the part as a value, the texts as
typed, the messages), and one model of the shell holds the place (where the person came from, the list's query, the
open sheet, the drawing).

### 5.2 Getting there, and back

Every place where a part is met opens Parts on that part, and one action does it, `parts.open` with the part, and
where a field is meant, the field:

| From | Entry |
|---|---|
| anywhere | Project ▸ Parts and Draw ▸ Place ▸ Parts on the command bar; the app menu; the start page, also with no project open; F9; the command search under Parts, My parts, New part, and under the names of what Parts replaced (Symbol editor, Edit stock, New cable type) |
| a page, when a symbol is needed that nobody has | **New symbol** on Draw ▸ Place, beside Symbol (Ctrl+I), which opens Parts on a new drawing at once; New symbol… at the foot of the Insert symbol picker, where a search that found nothing ends; Draw a symbol like this one… in a placed symbol's context menu; the command search under New symbol, Draw a symbol and Symbol editor (§5.6) |
| a device on a page | Open part in its context menu; the Parts row of Properties (the row's link, and Open part in its menu beside Choose part…) |
| the part dialog and the device browser | Open in Parts on the active row's detail; **New part…** at the list's foot |
| a finding, a refusal, a toast | **Edit part…**, offered by every outcome that comes from a part's missing datum (§5.7) |
| a list's row, a navigator's row (Parts, Libraries, Devices) | Open part in the row's context menu, and Enter; the Parts and the Libraries panels open with a line that says parts are made and kept here, with Open Parts |
| a form that needs a part that is not there (a cable's type, a bus cable, a plug, a station's card) | New part… in the form, which opens Parts with the kind given |

**A command of the project's window run while Parts shows** (from the command search, a key, a script) that changes
what the window shows, which Parts would hide (a pane in front, the tool, the page; not the order of tabs behind),
brings the window back, where it shows what it did; while the open part has changes not saved, Back asks first as it
always does. The place's own commands, by their namespace (`parts.*`: Save, Edit stock…, Import…), stay in Parts
and show there whatever they change in the window; so does Replace in this project…, whose dialog stands over Parts
(§5.11).

**A strip over the sheet says where the person came from** whenever he came with a purpose, and holds the way back:
"You are choosing a part for -102Q1" with Back without choosing; "Opened from a finding on page 904 Door" with Back
to Messages. Back on the bar returns to where he was, with the page, the selection and an open dialog as he left
them. Coming from a chooser, Save reads **Save and use for -102Q1**: the part is saved, given to the device, and he
is back on the page with the device selected; from the part dialog without saving, Back returns to the dialog with
the opened part under the cursor. A part those devices cannot take, by the one fit that greys it in the
part dialog ([07](07-algorithms.md) §4.3: an end plate or a rail for a terminal, a part without the pins they have
wired), and a part made in passing for the open part (an end plate for a terminal), reads **Save** alone; a script that
asks to give it to them is refused in that fit's words. Coming from a page for a new symbol, the next step reads **Save and place on
102** and Back is Back without it (§5.6). Back with unsaved changes asks: Save, Discard or stay, of the set an import
brought too; so does whatever takes the place of the open part (another row, New part…, Import…) or of the set, and
every way out of the project, of the drawing as well ([16](16-interaction.md) §4.9).

### 5.3 Finding a part

The list's head is a switch **Parts | Symbols**, the search field, three scopes and the filters.

- **Search** takes what a person knows: a part number in any spelling, a maker, a word of the description in the
  window's language, what it is for. The hits come best first by the ranking of §4.3, the words that matched marked;
  parts close to the query follow under Close to it. The search reads the libraries' index and the project's own
  copies as one list.
- **Scopes**: All, In this project (the parts the project holds, used or not), My parts. A project's workshop stock
  and the set an import has just brought are scopes of the same list while they apply (§5.9, §5.10). The line under
  them counts the hits, those of My parts and those in use: on the parts list, as the Parts panel counts them, not
  every copy the project holds (its stock, a starter accessory).
- **Filters**: Kind, Manufacturer, each a menu with the count of hits per choice, and **Incomplete**, the parts that
  lack a datum a feature reads. A way in that looks for one datum narrows it to that one, whatever reads it, and the
  chip says which ("Missing order number", from the order list's toast, doc 13 §3.7); a click takes it off.
- **A row** is two lines (three under Incomplete, below): the part number and the maker, then the description;
  at its right where the part lives (mine, starter, a library's name, only this project); a dot where it lacks
  something, whose tooltip says what in
  Ready for's sentences. Under **Incomplete** a row has a third line in the secondary text that says what: the
  features it lacks for, each with its fields ("Footprint: width, height · Hole table: holes"), those whose fields
  the fewest parts have first (a kind's own, then a way of mounting, a part in a cabinet, a part with pins, every
  part), so that what every device of one's own lacks (its clamps) does not hide the rest; at most two, the fields that
  name a part no one holds, then "and 2 more", which stays where the line is cut to the column. A click on that line
  opens the part's sheet at the group of the first field it names, the field ringed; a part of a library, which
  cannot be edited, opens there as well, with Make my own from it over the sheet (§5.8). The order number is not a lack: the order list prints the maker and the part number
  beside it, by which a part is ordered where it has none; a shop that orders by it narrows by Lacks its order
  number. With nothing searched the
  list stands grouped by kind with counts, under Recently opened; a part is one row, so one under Recently opened is not
  listed again under its kind, whose count still counts it.
- Enter or a click opens the row's part in the sheet. Several rows are selected with Shift and Ctrl (§5.9).
- **A row's menu** (a right click, Shift+F10) holds what the bar offers for that part, with the bar's reasons where an
  entry cannot run, in three groups: Another like it, Make my own from it, Keep in my parts; Show where it is used (the
  devices of the open project that use it, each shown in the project's window as the heading's chips show it, or
  greyed with "No device of this project uses it."), **Replace in this project…** (§5.11); Remove. A right click
  also opens the row's part, as a click does.
- A part made in passing for a field (New part… of an Accessories row, New plate…) says over its sheet what for, in a
  whole sentence ("A new part for EX-TB-9, its accessory."); a piece's What it is says so when what is typed
  at its top matches nothing.

The Symbols shelf lists symbols the same way: by name, what it is, its standard's number and keywords, with the
scopes All, In this project and My symbols.

### 5.4 The sheet

**The heading** is the part number, the description and the maker, and at its right what a person must know of the
part at a glance: whether it is saved; where it lives; which devices of the open project use it (a click lists them).

**The groups** are those the part's kind has, in this order, and no other (§2.5 says which fields each kind has):
Identity; Documents (§5.15); On the schematic; Connection points; In the cabinet; the kind's own (Enclosure, Mounting plate, Rail, Duct,
Cable, Wire, Ferrule, Marker, Gland, Pneumatics, Cylinder, Tube, PLC, Network ports); Technical data; Goes with it; About.
Connection points follows On the schematic because the two are one thing seen twice: where a pin is named, and what a
wire needs at it. A cabinet has no pins and is asked for none; a wire has no size in the cabinet.

**A field** is a label and a value: a length in millimetres, a cross-section in mm², a count, a choice of words, a
colour, a yes or no, a part. The declaration of §2.5 gives each field its word, its kind of value, its unit and its
check, and one renderer per kind of value draws it. A number shows its unit after it, and a value typed with its
unit is read ("7.5 kW", "24 V"). An empty value that a feature needs has a dashed frame.

**The sheet holds still.** Nothing the program says moves a field, a button or a row; only what a person asks for
does: a person who types a part from its data sheet looks at the paper, not at the window, and a value typed into a
field that has moved is lost. Four rules hold it, and the first three are the rule of every form of the window
(doc 16a §6.5):

1. **A field's message is a mark in the field.** What the program has to say of a field stands inside it, at its
   right end, and nothing is added under it: the warning's triangle while a value a feature needs is empty, the
   information icon where a feature only takes a default, the error's circle while a typed text cannot be read.
   While the field has the focus its sentence stands in a bubble over it, and under the pointer in the mark's
   tooltip. A table and a form of several cells (the pieces, the levels, a box's pins, the cores, the ports, the
   channels), whose message has no one field to stand in, end in one message line, as high as a line of small text,
   that is there whether or not it speaks; a message longer than it is cut with an ellipsis, and its tooltip has it
   whole.
2. **What is lacking is marked at its place and said whole at the side.** An empty field that a feature needs has the
   warning's mark; the bubble says what follows, and the same sentence stands under Ready for, in view beside the
   sheet, where the rows of the features that read the field are lit while it has the focus (§5.7). A table's or a
   form's line names its columns first, then the features in Ready for's words ("Clamp, From, Up to, Wires · Needed
   for: Wire ends and ferrules, Clamp check"). Where a feature only takes a default, the mark and the line are a note,
   with the information icon in the tertiary colour ("Uses a default: Wire routing"), and no warning.
3. **A text that cannot be read is refused in its field,** its border and its mark in the error colour, the bubble in
   words that name what was typed and what is expected ("“six” is not a length: type millimetres, such as 6.2"); the
   field keeps the text. Save names the first such field at the sheet's foot, on a line that is always there.
4. **What he asks for may change the sheet, and then the control he used keeps its place on the screen.** A row or
   a group he adds, another kind, another way of mounting or of drawing, more levels: the fields that depend on it
   show and hide at once (§5.5), and the sheet scrolls so that the control he used stands where it stood. A row he
   adds is the exception: the rows above it stand where they stood, the Add under the table moves down, and the new
   row takes the keys, the sheet scrolling only as far as it must to show it. The rows of a table keep their order
   while the part is open: nothing is sorted or grouped anew by what is typed into it.

Beside the sheet the same holds. Each picture stands in a box of a fixed height, the picture or the sentence that
says what it waits for ("Give it a width and a height to see its front") in the same box. Nothing is put above the
pictures while a part is open: what Save has to ask is a dialog (below), and a toast stands at the window's bottom
right (doc 16a §6.10).

**A table** is a list member with a column per field (Connection points, Doors, Holes, Comes with, Also sold as): a
row is added by the link under the table and removed by its row's button; a cell is a field, an empty one that a
feature needs has the dashed frame, and the table's one message line stands under it. The rows are typed in any order:
Save stores those that have a key (a variant, a pin) in the order of their keys, and a key given twice is refused at the
later row. An added row nothing is typed in is no row: Save leaves it out and Back does not ask for it. A row half filled
in is refused by its number.

**On the schematic** asks how the part is drawn, in a person's words, and holds what the function template is in the
record. **A pin is named here, once,** where the part is drawn; Connection points lists the same pins after it.

- *Drawn as pieces.* A table **Drawn as**: What it is, Pins, Symbol. The first row is the piece the device's tag
  stands at.
  - **Function** offers what a panel builder calls the piece (a coil, a normally open contact, a circuit breaker
    with one pole, a lamp, a pushbutton, a motor), a long list that what is typed at its top narrows. The typing is
    looked for in a piece's name in both languages, in the words of what its function is (its kind of contact and
    its category, as the part dialog reads what a part is for, §4.3) and in the keywords of the symbol that draws
    it; a piece found by another word than its name says which. A word that finds nothing gets an answer in the
    place of an empty list: "Nothing here is called “main”. A piece is named as it is drawn: a main pole of a
    contactor or a switch is a Contact, normally open, and its pins (1/L1, 2/T1) tell it from an auxiliary contact
    (13, 14)", the piece's name a link that takes it. The list holds what the starter set draws, with its gaps; a
    piece that none of them draws is drawn as a symbol of his own (§5.6).
  - **Pins** is one cell per pin of the piece: as many as its symbol has connection points, in the symbol's order
    (the upper or incoming one first), each waiting with the standard's number greyed ("A1", "A2"; "13", "14"), which
    the note under the table says is only the usual one. A
    pin's name is typed as the data sheet prints it ("1/L1"), with no comma, slash or space to guess; a name with a
    space or a comma in it is refused on the table's line. **A line joins the cells of pins that the piece joins
    inside:** the two pins of a contact, the two of a pole; a changeover's common pin stands first, joined to both.
    That line is how a contact pair is seen, here and under Connection points.
  - **Symbol** shows the symbol that draws the piece and takes another (§5.6).

  The picture beside the sheet draws the pieces with their pins' names, the piece whose row has the focus in the
  accent colour. From a row the place writes the part's pins and the template entry, which is all that
  says a part's contacts (§2.5): no one types a function, a key or a template. A piece whose pins are not named yet is
  drawn with the standard's numbers and has no clamps: the table's line names the lists and the checks that need them. A device of
  it is drawn and wired the same way, and so is every reading of the part ([14](14-eplan-dxf-step.md) §5.2.3 rule 1).
- *Drawn as a box.* A table of its pins, a row each: Name, Carries, Gives (the voltage an output gives, which makes the
  pin a source's output: [08 §14.6](08-supply-potentials.md#146-voltage-type-and-the-coil-check) rule 1; a part
  drawn as pieces has the same three columns in a table of its own under its pieces, What the pins carry and give,
  closed until a pin says one of the two), and for an arranged box the Edge and the distance
  from the corner; Add pin under it. The picture shows the box; Arrange… opens it as a drawing (§5.6). The pins of a
  PLC card or station are its channels and its supply pins: they are named under PLC and shown here as cells that
  are not typed into, with the way there; a digital output has its row in the table of three columns, its name not typed,
  since what the card switches is said there. Its other pins (PE beside them) are the person's, a row each with Add pin, as
  a box's: a role never drops a pin a person gave. The pins follow the PLC form as it is typed: a pin of a name the
  part holds keeps its index, what it carries and its clamp values; a pin the form gave and gives no more goes; one
  named anew in the place of one it gave (L+ typed as 24V) is that pin renamed, so what is wired to it stays. A pin
  the form takes away and gives back (a count typed digit by digit, "1" on the way to "16"; a terminal's levels
  typed 3, 1, 3) is the one it took, with its index (where the item opened had it) and its row of Connection points,
  on a part saved or never saved; a new pin takes, column by column, the values the pins like it agree on (a channel
  pin the channels', a supply pin the supply's; a terminal's new level the other levels' clamps'), and a line under
  Connection points names the pins that took them. A card's pins stand as its form numbers them: its
  channels, then its supply, then the person's own. What the sheet shows before Save is what Save writes. A network port's sockets are no pins of the box: they stand under Network ports
  (their bus symbol pictured "On a bus page", with Make my own from it…), and a line under the pins says so.
- *A terminal* is its levels and their clamps: What it is (feed-through, protective earth), Levels (1, 2 or 3), and
  a grid with a row per level ordered top to bottom ("1 · upper deck · a — b", then the lower and the bottom deck): its
  clamps by their side's letter under Side 1 and Side 2, text and not cells, joined by the line of a pair (the level
  passes through). A person names no clamp (doc 08 §6.3): a level is named by the number the strip gives it, a clamp by
  its side's letter, and a script that types one (`parts.field` on `levels[i].left` or `.right`) is refused in words.
  The note under the grid says how the strip numbers a block's levels on and how a wire end prints a level and a
  clamp (`-X1:2/a`). A level's left clamp is `Side1` with clamp `"a"`, its right clamps `Side2` with `"b"`, a second
  right clamp `"c"` (a twin, doc 08 §6.2); a pin keeps the side and the clamp it has, and a new one takes the next free
  letter. The pins' designations stay the program's (numbered on after the highest), stored as before and shown nowhere; a
  part made or imported with its own names keeps them, unshown. Connection points reads a level's row by its letters
  ("a – b · Level 2"), opened too. The template is made anew only where the levels change: a part made from another (Make my own,
  New part like this) keeps the other's functions, its rail foot and its shafts.
- *A cable* is drawn as its cores, which stand in its own group: how many, how they are named (numbers, colours, his
  own names), a cross-section for all or per core, the protective earth core, the shield. Under
  them stands the tick Pre-assembled, which Sold by follows and which follows it, said on a line under it (doc 08 §7.3).
- A kind that is never drawn (a wire, a ferrule, a marker, a rail, a duct, an enclosure, a plate, an accessory) has
  no such group, and a line under the pictures says where it is chosen instead; Ready for reads its pins, where it
  has them (a plug, a bridge), for its clamps alone and says that the schematic does not draw it.

**Connection points** holds what a wire needs at each pin: the kind of clamp, the cross-sections it takes (From and
Up to, in mm²), how many wires, whether a twin ferrule, and where a wire reaches it. Its rows are the pins as On the
schematic names them, in its order and grouped as it groups them, so that the two read as one list:

- the first row is **All pins** ("All 12 pins"; "All 6 clamps" of a terminal): a value typed there is every pin's
  of the rows under it, and a cell whose pins differ reads "mixed", greyed, which is never written;
- then a row per piece, by its pins and what it is ("1/L1 – 2/T1 Contact, normally open", the dash where the piece
  joins them; "A1, A2 Coil"); a row per level of a terminal ("1 – 2 Level 1"); a row per pin of a box; for a PLC
  card one row for its channels' pins and one for its supply pins, and a row for each pin of its own. A value typed on
  a row is every pin's of that row;
- a row opens to its pins, each changed on its own.

A row's fields stand on the line of its pins, as the All row's stand on its words. What the row is stands on a line
of its own under them, muted, running under the fields across the row: never over a field, never cut inside a word,
and cut after a whole word with "…" (whole in its tooltip) only where the row ends. The Pins column is as wide as its
heading and the All row's words need on one line, no wider; a longer list of pins is cut there the same way.

The rows are the pieces', not the values': what is typed never moves a pin to another row. While the part has no
pin, the group says where pins come from and leads there ("No pins yet. A pin is named where the part is drawn: in
the Pins cells of its pieces, above", with Name the pins, which puts the cursor in the first empty cell). A part
that is never drawn and has pins (a plug, a bridge) names them under On the schematic as a box's pins are named (a row
each, Add pin under them), and they head this table's rows.
A socket of a network port takes a plug, not a wire end, and has no row; nor has a fluid port, which takes a tube
(§5.14.2): the All row counts and writes the pins of the rows alone, and a part whose every pin is a port says so in
place of the table ("Its pins are ports: a port takes a tube, not a wire, and has its row under Ports").

**A field that names another part** (a cabinet's mounting plate, an Accessories row's part, a configured product's
component) takes the part's number, and **Choose…** beside it lists the parts it can name, his first: of the kind it
names (a plate's field plates), else any kind a wire does not consume (`ew_api::kinds_named`).

**In the cabinet** holds the size, how it mounts, what is kept free round it and in front of it, its front (a
rectangle, or round where the width equals the height, or an outline brought from a drawing, shown as "an outline
of 4 lines" with Import outline… and Remove) and its holes (X and Y from the front's bottom-left corner, Kind and
Size as two cells over one hole; a hole off the front is refused in words).
**Technical data** holds the values the program computes with as fields of the part's kind, by their names (§2.5),
and any other value as a free row of a name and a value; on a part with clamps a line under it says that the
cross-sections and the kind of clamp are given per pin under Connection points. Every measure of the sheet names its
unit after its value or in its column's head: a length's mm, a cross-section's mm², and the unit the declaration gives
the others (a power's W, a current's A, a voltage's V, a mass's g); a number typed with that unit is read, a named
technical value also with k, M or m before it (7.5 kW is 7500 W), and a value of another unit is refused at its field
in words that name the unit. **Category** is the person's: while it is empty it shows, greyed and in words, where the
part is listed (its main function's category, where the browser and the part dialog file a part that names none: the
browser's group and the function, "Cylinders · Cylinder, double-acting"), and Save writes only what he types there. A sheet that
only shows its part, a starter part's, reads its category in the same words. Where a part is listed is one rule (`ew_schema::listed_under`: what was typed, else
the category of the function definition of its main template entry, the first where none is marked main), read alike
by the part dialog's category filter for the project's parts and the libraries' (the libraries' index holds each
part's answer, refreshed whenever a library's items change), the device browser's grouping and search words, and the
letter a device or a station takes from its part. What reads the typed value itself: the sheet's field, the parts
table export and the catalogue import, which carry what was written. **Related parts** holds what the part brings (Accessories)
and the forms it is also sold in (Also sold as), §2.5; a part of kind wire, ferrule or marker is refused there as
something another part comes with: the consumables count it. **About** shows where the part came from, when it was last
changed, where it is listed, and Also stored: what a file brought that the program does not ask for; a new part that
comes from nowhere yet and has none of these (not made from another part) has no About, neither its heading nor its
Contents link.

**Save is one step.** Save is refused only for what makes no part: no maker, no part number, or a part of that maker
and number that exists, each said at its field with the way on ("Example CON-18-24 is in My parts already. Open
it"). Everything else may be missing: Ready for says what follows. What Save does follows from where the part
lives (§5.8), and one sentence says it:

| The part | Save | He is told |
|---|---|---|
| new | writes it to My parts and gives the open project its copy, in one undo step (§5.5) | "CON-18-24 is saved, in My parts and in this project." |
| his, and the open project does not hold it | writes My parts | "CON-18-24 is saved in My parts." |
| his, and the open project holds it | writes what the sheet shows to My parts and to the project's copy (§5.8), in one undo step | "CON-18-24 is saved in My parts. This project has the change: -103Q1 uses it.", with Undo and Show -103Q1; "no device uses it yet" where none does |
| only in this project | corrects the project's copy, in place (§5.8) | "CON-18-24 is saved in this project. -103Q1 uses it." |
| not his | nothing: the lock line says why and leads on (§5.8) | |

Ctrl+S, the app menu's Save and the quick-access Save are this Save while the sheet holds something to save (the menu
then reads Save part); with nothing changed on the sheet they save the project ([16a-layout](16a-layout.md) §5.2).
After it the heading reads Saved, and Save and Discard stand greyed ("Nothing to save") until the sheet changes, by a
text still being typed in a field too. Nothing waits anywhere: no card, no second button, no line in the status bar.
The lists of the project follow as they follow any change.

**Save asks first only where My parts and the project have one version of the part and differ (§5.8), or it changes what is drawn or
connected in the project:** a pin that goes or takes
another name on a device that uses the part, a piece that goes, a box or a symbol that is drawn anew, a socket that
a bus line ends at (the update is major by §4.5, or it draws something anew), an item of the layout that a wider
part pushes or that leaves its place. A person cannot see that from the
field he typed in, so it is said before it is done. A dialog then stands in the middle of Parts, headed by what its
yes does ("Save CON-18-24 and change -103Q1?"; "Save 3 parts and change 5 devices?"), and says that nothing is
saved yet. It names each thing by its word on the sheet, with its values as the sheet shows them, and never by an
identifier, a version requirement or a member's path, in three sections drawn as the part dialog draws what follows
(§5.11: each a heading and its lines, each device a line of its own, the warning mark on a drawing that changes),
and a fourth after the first where a size or a mounting changes:

- **On the pages:** each device with its page and what changes at it ("-103Q1 on page 103: pin 13 becomes 23, pin 14
  becomes 24"), the wires on those pins, which stay connected ("the 2 wires on them, 103.6, 103.7, stay connected"),
  and the pages its cross-references follow on, all read from the preview the change makes; where no pin takes
  another name, that what is connected stays connected; each box drawn anew and why; a device whose part draws it
  otherwise now (another function, a 1-pole breaker made 3-pole) is drawn anew as the part draws it, or still as
  before and why, by the one rule of §5.11, read from the preview the change makes. Where only the layout changes
  (a part made wider), the pages draw and connect as before and the heading names the devices: the section is left
  out;
- **On the layout:** as Replace says it (§5.11): what moves on the rails of the devices that use it, as their main
  part or as an added part placed by itself (a terminal's strip among them, which grows by it) and by how much, what
  leaves its place, and, marked, where the rail cannot make room and each overlap or thing past its rail's end that
  the change leaves, for which Save asks also where nothing moves. The devices follow as a replaced part's do (doc 12 §3.5), whether the part changed by Save or by Update;
  a cabinet whose own part or whose plate's part gets other sizes stays as it is, all its sizes, which it says ("-UC1
  stays as it is: a cabinet keeps the sizes it was set with. Change its cabinet… gives it what its part gives now"),
  and Save asks first ([12-placement-pages](12-placement-pages.md) §2.8);
- **The part:** what is written to My parts, every part by its number, the parts kept in My parts with it (§3.1),
  and that another project that holds it keeps its copy until it is opened there and says Update; where the part no
  longer names under Goes with it an added part that devices carry, that those stay, with how many devices carry it
  ("Added parts already on devices stay as they are: 3 devices carry AUX-11, which CON-18 no longer names. Replace
  part… on a device takes one off."), which a Save that does not ask says in its toast and Update library on its
  card;
- **On the lists:** the lines of the parts list that change, or that none does.

Its one button, **Save and change -103Q1** ("and change 5 devices"), writes My parts and changes the project in one
undo step; Cancel writes nothing and leaves the sheet as typed. A change that cannot be made (a pin that goes while
a wire is on it and no pin takes its place) is said there in the error colour, with the device, the pin and the wire,
and the button stands greyed. Save is all or nothing: what the project would refuse is found from the plan of its
change before anything is written, and a project open read-only refuses Save of a part it holds before My parts is
written, so My parts and the project never differ. A script answers the question with `parts.save {confirm: true}`;
without it, a Save that would ask is refused in words that say what it would change, and one the project refuses is
refused with `confirm` too, in the question's words.

**Remove…** takes a part out of My parts, or out of the project when it is only there. It stands greyed while
devices use a part that is only in the project, saying how many. A part something else names (another part that
comes with it, a device's choice, the workshop stock) is refused in words that name the first that does: who names a
copy is the one question of the link table, which `edit.delete` and the store's check read too. A project that
holds a copy of a part removed from My parts keeps it, and the answer names its devices; the part is then only in
this project (§5.8).

### 5.5 Making a part

**New part…** asks first: **What is it?** The sheet shows cards in four groups (Devices; Terminals, cables and
wiring; Cabinet; Pneumatics), each a kind in a person's words with a line of what it will be asked for: Device with
symbols, Device drawn as a box, PLC card or station, Pushbutton or lamp in a door; Terminal, Cable, Wire, Ferrule or
lug, Marker, Cable gland; Enclosure, Mounting plate, Rail, Wiring duct, End bracket or accessory; and the eleven
pneumatic kinds from Valve to Other pneumatic device, whose sheets [§5.14](07-pneumatic-parts.md) gives. A card is a part kind with what it presets (a pushbutton in a door is a device that mounts in a
cut-out); the cards are declared once, as the starts of the place, and a form that opens Parts with a kind names its
start (a bus cable, a plug, a station's card).

The answer decides what the sheet asks for, and nothing else is asked. The kind may be changed later while no device
uses the part; what the new kind has no field for is named before Save and goes with it. The sheet follows the draft
as it is typed: its groups, its fields and Ready for ask of the part as its texts last read (`PartSheet::read`), so a
change of the kind, the mounting, the pins or a section shows and hides the fields that depend on it at once (a part
moved into the door's cut-out loses Keep free in front).

Two more ways start a part, and both end on the same sheet:

- **A part like it.** Another like it on an open part, or the card A part like it… and a row of the list: the new part
  opens with everything the other has but its numbers, "New, not saved".
- **What the maker gives.** A table, an EPLAN parts file, an outline drawing for the open part (§3.6, §5.9).

**The description of a part made from another.** *What is a part's description in a language nobody wrote it in?* **The
words he typed for the part, in whichever language: never the words of the part it was made from.** A new part opens
with the other's description, in every language it has. Left as it is, it stays whole. Once he types another, his is the
part's one text, as a part from an empty sheet has it, and prints in every language.

- **Reading has its one function,** and it stays: `MlText::text_in(L)` (the one text; else L's, else English, else the
  first language), which every list, the sheet and the list of parts ask.
- **Writing gets one:** `described(held, new, written)` in `ew-api` (`part_editor.rs`), asked by `draft_part` (every
  Save of a sheet, one part or several) with the text typed, and by `row_part` with a table row's description columns;
  their own two ways of writing a language go. Nothing written gives `held`. On a new part (`PartSheet::new`) what is
  written is all there is: a sheet's text without a language, a column's under its own. On a saved part of his it is
  written over the language shown or named and the others stay, for he, his table or a maker's file wrote them; but
  one that is word for word a starter part's in that language goes. He never wrote that one: it was left by a copy
  saved before its description was typed, or by an earlier version of the program.
- **What follows.** A starter part is unchanged. A part of his with a starter's words in the other language keeps them
  when it is opened and at a Save that leaves the description alone (the part does not say whether he wants them); the
  Save at which he types a description takes them out, and in a project in that language the sheet shows them for him to
  type over. Who gives a part a starter's very words in one language and rewrites the other has the new words in both,
  until he gives the language again (a table's Description column of that language).

| What a person does, in a project in English | The order list of a project in Dutch prints |
|---|---|
| Another like it or Make my own from it on a starter part, a description typed, saved, placed | the words he typed |
| the same, saved with the starter's description; then a description typed and saved | the words he typed |
| the same, the description never typed | the starter's Dutch words, as the starter part itself |
| Another like it on a part of his with both languages from a table, a description typed | the words he typed |
| a table row with Like and one Description column | the row's words |
| a table row with Like and a Description column for Dutch alone | the row's Dutch words, and the project in English prints them too |
| a table row with Like, no description | the Dutch words of the part it is like |
| a description corrected on a part of his with both languages from a table or a maker's file | the Dutch words it had |
| a part from an empty sheet; a starter part, untouched | the words he typed; the starter's Dutch words |
| an older project or My parts with the starter's Dutch on a part of his: opened; then a description typed and saved | the starter's words; the words he typed |

A new part needs a maker and a part number to be saved and nothing more. It is saved to My parts (§3.1), and the open
project takes it at the same Save, in one undo step (the toast says "in the project and in My parts"); with no project
open it is in My parts alone. A part brought in from a file goes to My parts, and a project takes it when a device
uses it (§5.9).

A part of another part is made in passing: where a field takes a part that is not there yet (a cabinet's mounting
plate, a terminal's end plate), New… beside the field opens that part's sheet over the first, and Save returns to
the field with it chosen: New plate… under a cabinet's fields, New part… in each Accessories row.

### 5.6 The pictures, the drawing and the symbol

**The pictures** show the part as a page draws it: its pieces with their symbols and pins (a terminal once per level),
or its box, and its front on its rail with its size. They follow each value as it is typed; while a text does not
read or a table row is not filled in yet, Ready for keeps what it said.

**A drawing opens in the middle of the same screen** when a person draws: Draw… on the schematic picture, Arrange…
on a box, the Symbol cell of a piece, a symbol of the Symbols shelf. The bar goes to its Drawing tab, the list
gives its place to what is being drawn (the part's Drawn as table, or its pins and ports, and the outline of the
symbol: its pins, texts and shapes, each row a click to the thing, and To do, what keeps it from being saved, or
Ready to save) in a pane of 416 px (476 px at 2560 × 1440) where a Drawn as row reads whole, and Properties on the
right shows the rows of what is selected. A strip over the drawing says in a sentence what is being drawn and for
what. Done returns to the sheet; nothing is saved until the part is.

- **Arranging a box.** The box stands as a device of the part is drawn. A pin is dragged along its edge or onto
  another one; an edge or a corner is dragged to size the box, the pins on the edge that moves going with it, the
  edge stopping one step before the nearest pin. A width or height typed smaller than that stops there too, and a note
  names the pin that holds the edge and the way (move it along its edge). A box wider than the drawing area of every
  schematic page of the project says so at Save, with both widths; a card's says how a page draws it instead (in
  shares, a page each, [10-plc-behaviour](10-plc-behaviour.md) §3.6), and so does a line under The box while it is
  arranged, with the width a drawing area needs to hold it as arranged. **Many pins at once:** pins are marked in the
  Pins table (a click on a row, Shift+click for the rows between the first marked one and it, Ctrl+click to turn one
  on or off, Ctrl+A) or by a rubber band on the box (Shift adds, Ctrl turns); an Edge chosen on a marked row moves
  every marked pin to that edge, in the table's order, packed from the edge's first corner at the box's pitch (a
  card's channel pitch), the pins already on it after them, and dragging a marked pin moves every marked one as far
  along its edge, or all of them onto another edge; each is one step of the box's undo. There is one list of pins, the sheet's: a pin dragged changes its
  row, a row typed moves the pin. A place typed between two steps of 4 mm, or on a corner, goes to the nearest step
  clear of the corners, and a note says where it stands. What a pin takes from a PLC channel (its name, what it
  carries, its address) is changed in that group and is shown here; its place on the box is the box's. A network
  port's sockets are no pins of the schematic box: a bus page draws the device with its bus symbol
  ([10](10-plc-and-bus.md) §2.7), pictured on the sheet as "On a bus page"; Make my own from it… opens that symbol as
  a drawing of his own. Done on a box arranged writes
  its layout into the sheet, so a device of it is drawn with one click; a box nobody arranged keeps none (as 0.3.5
  left every one), is pictured laid out as Arrange… would and placed as a device (Place, Insert device, the station view's Place here) by one click
  in that layout (a card's in its row of channels), resized afterwards as any box; the Black box tool draws it by its
  two corners; its part's Save draws no placed box anew. The Save of a part whose box was arranged draws the part's placed boxes anew in the same
  step (`library.update` and `part.edit_copy` carry them as `redraw`, each a `box.reshape`), and its question (§5.4) names each
  box drawn anew.
- **A symbol for a piece.** The Symbol cell of a Drawn as row offers the symbols that draw what the piece is with
  that many pins, the starter's first, and two more: **Change it for this part…** opens a copy of the piece's symbol,
  and **Draw a new symbol…** an empty drawing on which the piece's pins stand already, named as the piece names
  them. Either is the person's own symbol, kept with his parts, and it draws that piece of that part
  (`TemplateFn.symbol`, §2.5); the symbol it came from stays as it is. What the symbol is, where it is listed and
  which function it stands for follow from the piece and are not asked. Done saves the symbol with his parts at once
  and gives the piece its address; the part that names it waits for its own Save. Use it for every part with this
  piece… on the strip makes it the symbol of that kind of piece for his parts. A connection point's Name on such a
  drawing is the part's pin, the same value as Pins on the Part tab (`parts.field pieces[i].pins`): typing it there
  names the pin of the part, and the drawing's function stays the starter's.
- **A symbol that belongs to no part** (a symbol of a standard, a symbol placed before a part is chosen) is opened
  from the Symbols shelf, or made with New symbol. It has a short sheet (Name, What it is, Listed under, its pins)
  and the drawing. What it is asks in a panel builder's words and sets what the program needs under it. Its sheet
  lists Parts drawn with it and offers New part drawn with it… once it is saved. A symbol that is not
  his is not changed: Make my own from it. Save answers with the first thing To do lists, above the drawing. A pin
  name typed on such a symbol of a starter function (an auxiliary contact named 1 and 2 instead of 13 and 14) gives it
  pin numbers of its own, on a copy of the function that keeps its internal links, and says so in a line under What
  it is: "Normally open contact, with pin numbers of its own (1, 2). A part's normally open contact is not drawn with
  this symbol.", with the link **Use 13, 14 again** (`symbol.reset_pins`).
- **The drawing's context menu.** A right-click on the drawing opens what a page's canvas offers there, as far as the
  drawing has it, built from the actions that exist ([16a](16a-components.md) §6.13): Draw (its tools, the one in use
  checked), over a selection Cut, Copy and Duplicate, Paste, Delete over a selection, Select all and Fit drawing, which
  is the corner button's (the view is the window's own, no action). The thing under the click is selected first, empty
  paper clears the selection, Shift+F10 or the menu key opens it at the selection, and with a tool other than Select
  a right-click is Escape. An entry the drawing refuses is greyed with the reason the action itself gives
  (`Whole::symbol_refusal`): the drawing is not his to change, nothing is selected, nothing was copied yet.
- **A new symbol, in the middle of a page.** Drawing a symbol of one's own is a thing a person does often, so it is
  one click from a page and its way back finishes the errand. New symbol (the Draw tab, Ctrl+I, the picker's foot)
  opens Parts on a new drawing at once, with no question first; the strip says "A new symbol for page 102 Control
  24 V DC" and holds Back without it. The drawing opens ready to draw on:
  - on **the page's connection grid**, so that what he draws fits the page he came from;
  - with **Function** as he chose it for the symbol he drew last, the discipline of the page (a fluid page gives a
    pneumatic symbol), and Listed under following from them;
  - with **the texts its kind needs** already placed where the standard puts them ([07a](07a-symbol-design-standard.md):
    the device tag, and the cross-reference of a coil or a contact), so that To do lists only what is his to give:
    a name, and the pins;
  - with **his drawing grid, Snap and the tool** as he left them the last time.

  New symbol's menu offers two more starts: **Like the last one**, a copy of the symbol he saved last, and **Like
  the selected one** when a symbol is selected on the page (the same as Draw a symbol like this one… in its context menu). The
  Symbols shelf leads with Recently drawn and keeps the scope he used last.

  The next step is **Save and place on 102** (Ctrl+Enter): the symbol is saved with his parts, the window is back on
  the page, and the Place tool is armed with the symbol under the pointer, as if he had picked it in the symbol
  picker, which lists it first under Recent from then on. One click places it. For a drawing started as Like the
  selected one the next step is **Save and use for -102S1**: the selected symbol is exchanged for the new one, its
  wires kept by the exchange's rule (§3.2 rule 7). Back without it returns to the page as it was; the drawing is
  kept as the draft in hand and New symbol offers to go on with it. Where he changed the symbol's connection grid
  so that it differs from the page's, the strip says so before he saves, naming both grids as the status bar does
  ("This symbol is on 4 mm; page 102 is on 2.65 mm: it is placed as a copy drawn on the page's grid"), and the
  placing follows the picker's rule for a symbol of another grid (§5.12).
- **What a person who draws weekly repeats, and what the program keeps.** He gives each symbol its name, its pins
  and its shapes: those are the symbol. He gives nothing else twice: the grid is the page's; what it is, the
  drawing grid, Snap and the tool are his last; the texts of its kind stand ready; a symbol like the last one or
  like the one on the page is one entry; nothing asks where to keep it.
- **A symbol from a file** (a QElectroTech element, an EPLAN symbol file, a DXF drawing) comes in by Import… as a
  drawing with its import report; one brought from EPLAN is saved only once its review is acknowledged.

**What a person learned on a page works on the drawing.** The selection is the view-model's,
so the outline, the drawing and Properties show the same things: a click selects, Shift adds, Ctrl toggles, a
rectangle dragged from empty paper takes what lies inside it (to the right) or what it touches (to the left), and
Ctrl+A takes everything. A shape that is not filled is met by its line (a click within a few points of it, a
rectangle that crosses it), a filled one, a text or a picture by its face: inside an empty box is empty paper. The page's own keys act on it whenever no field is typed into, through the keymap
(its context `symbol_editor` takes, of the canvas's keys, those of its tools and of what acts on its selection:
`keymap::context_takes`): the arrows move it one grid step (the connection grid's with a connection point selected), Delete
removes it (a connection point with its number's text and its pin), Ctrl+C, Ctrl+X, Ctrl+V and Ctrl+D copy, cut, paste
and duplicate, Escape ends a gesture, then returns to Select, then clears the selection, and Ctrl+Z and Ctrl+Y step the
drawing's own history. A press on the drawing gives it the keyboard, as a press on a page does; Ctrl+S and Ctrl+Enter
save from the drawing, its panels and their fields alike. A drag on a thing moves the selection with a ghost of where
it lands; the one selected shape's handles drag its ends and corners (`symbol.grip`); Line up puts several things on
one edge (`symbol.align`). The highlight and the handles are the page's (doc 16a §7.1). The tools draw as on a page: a shape by a drag or two clicks,
a text typed where it was clicked, a connection point on the connection grid with the next number and the text that
writes that number: inside the body one millimetre from the point, turned a quarter on an upper or lower edge
and level on a left or right one, where a device box prints a pin's name (§2.5; one rule,
`ew_scene::page::pin_text_place`), so a point on the lower edge has its number above it inside the box, not across
it; a point moved alone takes that text with it, and a point given another edge in Properties has it placed again by
the same rule; and the drawing shows the text the page prints (before, the drawing showed the point's name as an editor mark that
no page printed, and a number text clicked onto a lower point hung across it); a tool's options
stand on a card at the drawing's top left. The live A–H strip is drawn through the placement's own lowering. To do is
the drawing's validation, shared with `ew symbol validate`, not the library lint. "Test place" is Test on a page
(`symbol.scratch`): a new page on the symbol's grid with an embedded test copy, one undo step for the page and one for
the placement.

### 5.7 What a part lacks

Every field names what reads it and what that feature does without it (§2.5, §3.4), and the place shows the same
list three times, so that it cannot be missed and is never said in other words:

- **at the field**, while it is empty, as the mark in the field (§5.4), the whole sentence in its bubble while the
  field has the focus; a table's or a form's on its one line, who needs it in Ready for's words ("Needed for: Wire
  ends and ferrules, Clamp check");
- **in the contents list**, a dot at each group that lacks something;
- **under Ready for**, one row per feature the part's kind is read by: ready, with what the feature will make of the
  part ("Footprint 45 × 85 mm on a rail 35 mm"); lacking, with the sentence that says what follows ("This cabinet
  cannot be chosen for a layout until it has a height"; "Without a clamp range the check that a wire fits its clamp
  skips these pins"); or not needed, with why ("It mounts on a rail: it needs no holes"). A click on a lacking row
  goes to its field, and while a field has the focus the rows of the features that read it are marked, so that the
  eye finds the sentence of the field in hand.

**A warning and a note.** What a feature cannot do without a datum, or passes the part by for, is a warning: the
triangle, the warning colour, the dot in the contents list and in the list of parts, and the filter Incomplete,
under which each row says what its part lacks (§5.3).
Where a feature takes a default the field says so as a note (the information icon, the tertiary colour, in the field
or on a table's line: "Uses a default: Wire routing"; the default named under Ready for, whose row then has the
information icon), and the part does not count as lacking:
a part with notes alone has no dot, so a person brings a part to a clean state without typing values that his data
sheet does not give.

The lists are features like the others and read a part through the same declaration, so the sheet names the paper
that needs a value: a part's width says that without it the assembly list prints "width missing" for it and a strip it
is part of has no length; a ferrule's cross-sections that without them the wire list's choice takes it for no wire end.
Where the wire list takes the next part of the stock because one of the stock's own lacks what the choice reads, the
package's dialog and its Contents name that part in the same sentence, with Edit part….

The other way round, **a finding, a refusal or a toast that comes from a part's missing datum offers Edit part…**,
which opens Parts on that part with the field in view, ringed, with its mark. The outcome carries the
part and the field as facts; the shell makes the offer for every outcome that carries them, in one place.

### 5.8 Where a part lives, in the window

A person sees three things and no more (§3.1 has the rules):

- **Mine**: a part of My parts. He changes it freely; it is there in his next project.
- **Not mine**: a starter part, or a part of any other library, one he can write as well (a company library, a
  colleague's): only My parts is his, and a library is named where its part is shown. One line over the sheet, which
  stays while the sheet scrolls, says so with the reason ("A starter part. It comes with the program and is the same on every PC, so it cannot be changed here") and
  offers **Make my own from it**: the same sheet as a new part with everything the other has, the maker and number
  his to give (the numbers that order the other part or its variants go too: a list prints his): empty, so they are lacking in Ready for and on their fields until he gives them, while the rest of
  the sheet reads as he types it (never as the part he copied). Every field and form of the locked part is greyed.
  Where anything of the open project uses the other part, the next step reads **Save and use for -102F1** ("for 3
  devices", "for 2 strips", "for 4 rails and ducts and the workshop stock"): it saves his, gives it in one step to all of them (the devices as Replace does, §5.11, the strips' end parts and
  accessories, then every other use), and he is back on his page. A use keeps its variant where his part has one of that
  key; the message names those that lost theirs. A rail or a duct takes the profile or the size of his part where it is
  another than the other part's, in the same step, and the message says how many did; so it goes for another part in
  the Part row of its Properties and where the part it has is given another size. **Save** beside it only saves. Where he
  looked the other part up in Parts, as an example, instead of coming for it (Edit part…, a finding), Save is the main
  button and Save and use for stands beside it. Save's
  toast offers **Use it for -102F1…**
  where devices or strips alone use the other part, which opens Replace on it with his under the cursor.
- **Only in this project**: a part the project holds that no library he can read has, such as one that came with a
  colleague's project. He changes it freely, for this project; **Keep in my parts** puts it among his with the parts
  only in this project that it names, and the toast names them ("EX-TB-1 is kept in My parts with Example EX-EP-1").

A part is one row wherever it is listed, in Parts, the part dialog, the device browser, the layout's offers (Create
enclosure, the rail and duct tools, a cable's type) and Properties' Parts row: a part of My parts the project holds is
one row, Mine, and the project's copy it was kept from is not listed beside it while nothing uses it; after a Keep
taken back by Undo the part is one row, "Only in this project · also in My parts", with Keep in my parts as the way (§3.1). A part that names
a part no one holds says so over Ready for, by the field's word, with the way.

#### Which copy the sheet holds, and what Save and Keep write

A part can stand in My parts and, as a copy, in the open project: which of the two does its sheet hold, and what do
Save and Keep in my parts write, and where?

**The sheet holds the newer of the two, My parts' on a tie; Save writes what the sheet shows to both; and only where
the two have one version and differ does Save ask before it replaces a value the sheet did not show.**

A version is a count of writes, not a history. A Save raises it in both places; an import, a table and an outline
raise My parts' alone; Update them… and `ew import edz --project` raise the project's alone; a correction of a part
only in this project raises the project's; Update… gives the project My parts'; Undo takes the project's back. So the
version chooses what a person sees; the older copy's values go without a question. On a tie it cannot choose, and what
the project has of its own is read from the values.

**One function answers it:** `Session::leading_part(library, item)` in `ew-api` (`parts.rs`, beside `lives_in`). It
gives the part's `LibCopy` and which it is (`PartPick`): the project's copy where My parts does not hold the item or
holds it at a lower version (`semver_core`), else My parts' item; of any other library the project's copy, else the
library's. It is asked by:

- `library_part_draft`, and `part_draft` through it: every sheet, one part or several, Discard and Export as a table….
  Neither chooses by itself;
- `own_parts_save`: the next version is one above the leading copy's, in My parts and in the project alike. It looks up
  no version of its own;
- `use_symbol_for_pieces` (Use it for every part with this piece…), for that version alone. It changes one member, so
  it chooses no copy: My parts' item and the project's each get the symbol and keep the rest of what they are.

Keep in my parts compares by the same versions (`parts::newer`) the project's own copy with the item My parts holds
already: the newer project's copy is written over it, else nothing is written.

**What Save asks about.** Where the project's copy is not older than the leading one, `own_parts_save` compares it with
what it becomes (after rule 8 of [14](14-eplan-dxf-step.md) §5.2.3, so a wired piece that stays is no loss). Save names
each field that has a value there now, gets another, and was not the same on the sheet as it was opened. `meta` and
`as_read` do not count, nor does a value that reads the same. A value the project lacked comes in without a question: the
sheet showed it. The question is Save's own (§5.4), first under The part, with the fields as its other lines word them;
where nothing drawn or connected changes it is headed "Save BX1?":

| Where | en-GB | nl-NL |
|---|---|---|
| the question | This project has this otherwise than the sheet, and Save replaces it: {fields} | Dit project heeft dit anders dan het blad, en Opslaan vervangt het: {fields} |
| a script, where nothing drawn or connected changes | Save replaces values that the sheet does not show. {lines} Save with confirm to replace them. | Opslaan vervangt waarden die het blad niet toont. {lines} Sla op met confirm om ze te vervangen. |

**An open sheet with nothing typed on it is read again** by the same function whenever the list is (`parts_refresh`:
after a Save, an Undo, an update), where it is scrolled to. Where the project uses another copy of the item alone since
then (a Keep taken back by Undo, or done again), it shows that one. The next Save then compares with what the last one
wrote.

| The part is | The sheet holds | Save writes | Keep in my parts writes | The devices then have | He is told | What stays as it is |
|---|---|---|---|---|---|---|
| only in My parts | My parts' item | My parts | not offered | none uses it | "… is saved in My parts." | placing it embeds My parts' item |
| only in this project (the project's own, or of a library that is not on this computer) | the project's one copy | that copy, in place, its version one higher: a second Save corrects the same copy | that copy, with every Save in it, as an item of My parts; every use moves to it, and so does all that names it: a terminal's end plate, a cabinet's mounting plate, a choice on a strip | after a Save every change saved, and so does all that names the part: a terminal its end plate, a cabinet its mounting plate; after a Keep what they had: no list changes | "… is saved in this project. -1K1 uses it."; "… is kept in My parts." | Save writes nothing to My parts; the part is one row; after a Keep the project's own copy stays, named by nothing; what a device left off or chose otherwise; the version of the parts that name it |
| only in this project, and My parts holds its item too (a Keep taken back by Undo) | the copy the devices use | that copy, in place | the project's copy where that is the newer one, else nothing; every use and every name moves to My parts' item | My parts' values | where nothing was written and the two differ, on a tie: "{part} was in My parts already, and this project now uses it as it is there: {fields}." / "{part} stond al in Mijn artikelen, en dit project gebruikt het nu zoals het daar is: {fields}."; My parts newer: "My parts has a newer {part}, and this project now uses that one: {fields}." / "Mijn artikelen heeft een nieuwere {part}, en dit project gebruikt nu die: {fields}."; with Undo, which brings the project's copy back | as the row above; a choice about an accessory that My parts' part does not name goes, and the toast's fields say the accessories differ |
| only in this project, a copy of a part taken out of My parts | the project's copy | that copy, in place | that copy, with every Save in it, into My parts as the item it was; nothing moves, so the project has no step | the sheet's values | as the row of a part only in this project | Remove… leaves the project's copy |
| in both, My parts newer | My parts' item | both, with no new question | not offered | the sheet's values, a wired piece kept | "… is saved in My parts. This project has the change: -1K1 uses it." | until a Save or Update… the project keeps its copy, and the choosers place that copy |
| in both, the project newer (Update them… and then Back; a second computer with an older My parts) | the project's copy | both, with no new question | not offered | the sheet's values: nothing of theirs goes | the same | Update them… writes the project alone; the Libraries navigator offers no older version |
| in both, one version, and they differ (a wired piece that stayed; both raised apart) | My parts' item | both; asks where the project has a value otherwise | not offered | the sheet's values, a wired piece kept | the same, after the line of rule 8 where a piece stays | a contact taken out of My parts does not come back there; Update… offers My parts' item |
| in both, equal | that part | both | not offered | the sheet's values | the same, with no new question | §5.4 whole |

**Not here.** Values are not merged: he sees one copy whole, and on a tie the question names what the project had. A
row of the list shows the project's copy, as the choosers do, and can read older than its sheet until a Save or an
Update…. A project newer than My parts brings nothing there by itself: the next Save does. Nothing is stored for any of
this.

**Proof.** One test a row, each with a part made in Parts and placed, reading My parts, the project and the parts list
after the Save. Beside them: the project newer, with an order number only it has: a description saved keeps the number
in both, unasked; one version raised apart, each side with an order number of its own: Save asks and names the one that
goes, and Cancel writes nothing; two Saves in a row ask nothing; Use it for every part with this piece… keeps the order
number that only the project has.

### 5.9 Many at once

- **A table mapped once.** Import… with a table (CSV, Excel) shows as the sheet which column is what: each column
  of the file with its first value and the field it goes to, chosen from the fields by their words and groups; Not
  imported for a column no field keeps. A column whose header is a field's word or its name is mapped already. The map
  is saved under the source's name when the set is saved, and read again for the next table of that source. Width,
  Height and Depth go to the field of that name the row's kind has. A changed map reads the set again at once.
- **The set.** What a table or a parts file brings stands in the list as a scope of its own, This import, each row
  new, changed, the same or refused with its reason, and a dot where it lacks something; the sheet's What was read
  says each refusal and each row that is the same in a sentence: first what was not read or not taken, then what a
  person may want to know, then the rest, and what two or more rows say alike once, with how many and at most five of
  them by name (the sheet's Ready for says per part what it lacks). A row shows beside it as it will be: its kind, its
  fields and Ready for. A row is laid over the part My parts holds of its maker and number; a row of a part he can read that is not his (a starter part, another library's, one only in this project), of a table or of an EPLAN file, is the same where it repeats it, else refused with the way in (Make my own from it, Keep in my parts); only a row that names no part he can read is new. A changed row names the fields it changes. A new or changed row that lacks what a list or a check cannot do
  without (the readers that refuse the part or pass it by) comes in all the same, and What was read says so in the
  sheet's sentences; the column help names the values the lists need (a terminal's width, a ferrule's cross-sections,
  a wire's size and colour). A filled cell whose field the row's kind has not, or that another column of the row fills
  as well, is left out of the part and What was read says which, with its column and its value. Its texts are read as
  the part's sheet reads them, so a text that does not read refuses its row in the sheet's words. Nothing is saved
  until **Save n to My parts**, which reads the file again against My parts as it is then and writes the new and the
  changed parts in one write; Discard drops the set. An EPLAN parts file's set also says how many of its parts the
  open project holds a copy of and how many of those would change, with **Update them…**, the update of those
  copies, which asks first as a Save does (§5.4): the same dialog, headed "Update 4 parts of this project?".
- **Several files at once.** Import… takes several files in one go. The EPLAN parts files among them are one set,
  headed by how many files were chosen. What was read says why a file was not read and how many parts the files
  hold, and each line about a file or a row names its file, the findings left out of each file's report too; a file
  of another kind (a table, an outline, a symbol file) is said to be imported on its own, because each asks its own
  questions (14 §5.2).
- **Several parts selected** in the list (Ctrl takes a row in or out, Shift the rows up to it) show the fields they
  share on one sheet: a value they all have, or "mixed". A value typed goes to all of them, and "mixed" is never
  written; Save saves each as its next version in My parts and brings the open project's copies to them, in one
  undo step, by the rule of every Save (§5.4): at once, its toast saying how many parts and which devices, or after
  the one question where it changes what is drawn or connected. A starter part among them, or one of a library he
  cannot write, locks the sheet in a line that names it, with Make my own from it for each. Where parts only in this
  project are among them, Save reads **Keep in my parts and save**: they are kept in My parts with the values typed,
  in the same Save as the others (§3.1: the toast, or the question where there is one, names what is kept). The Connection points table is shared too where the selected parts have the same
  pins, a cell each by its pin and column; the other tables, the forms and the drawings are a single part's.
- **A spreadsheet for a family.** Export as a table… writes the selected parts, or the open one, with the declared
  columns in the window's words (CSV or Excel, by the file's extension). Fifty terminals of one family are made there by copying rows; the import reads them back, new rows as new
  parts, changed rows as changes. A column mapped to **Like** names a part by its number, or by its maker and number: a new row takes from it
  everything its own columns do not give (its pins and what it is drawn as, its clamps, what it comes with), so a
  family is one part made on its sheet and a table of the others. A table exported and imported unchanged brings
  every row as the same. A column of a datasheet's web address, **Datasheet (web address)**, sets the address of the
  part's datasheet; a text that is no web address refuses its row, and Export writes it back.

### 5.10 The workshop stock

The stock of the open project (§2.5) is shown and changed in one place, the Workshop stock tab of the list: In this
project, narrowed to Workshop stock (the scope `stock` of `parts.find`, a chip beside the scopes), the stock as it is,
whatever the list showed before (the list's search, Kind, Manufacturer and Incomplete do not narrow it and are not shown
there; they stand as they were for the other scopes): a heading per kind the
stock holds that says the rule ("Ferrules · the first that fits"), each row numbered among its kind, with Up, Down and
Take out at its right, and under each kind **Add…**, a picker of his parts and the libraries' of that kind that the
stock does not hold, his own first (`Whole::stock_offers`, of the kinds `PartKind::in_stock` names). A part added
stands first of its kind: a shop adds a part because it prefers it. A row is dragged to another place among its kind,
and a click on it opens its part; while none is open the middle says that the stock is changed in the list. The card
beside it holds Add the generic stock, whose tooltip names the sizes of the wires it adds, and **Use this stock for new
projects**; over an empty stock's list stands Add the generic stock too, with those words. The sheet of a wire, a ferrule, a marker
or a gland says whether it is in the stock and where, with Up, Down and Take out, or where Add to the stock puts it
("first of its kind, before the 10 there"). Each change is `parts.stock {op, part?}`, one `workshop.stock`, one undo
step, and its toast, with Undo, says what followed from it in the project (`Session::stock_follows`): the cables whose
gland is another part now ("The gland is now SHOP-GL-M20 for -101W1, -103W1."), or that no gland of the stock seals
now, by the derivation EW-LAY-018 reads; the cables whose placed hole is no longer their gland's thread; the parts the
consumables take now or no longer take, by kind (wires, ferrules, markers); else that nothing in the project changed.
A gland a person chose on a cable is his and does not follow. End brackets come with a terminal's part, not from the
stock. Project ▸ Edit stock…, the project's Properties and the package dialog's Workshop stock… land on the tab
(`parts.stock`) from anywhere: a part or a selection with nothing typed into it gives way to the stock, and the card
stands beside one with changes. **Use this stock for new projects** keeps the stock, in its order, as the window's
setting `shop_stock`, which a new project from the built-in basic project starts with (an item no longer found is left
out; none found: the generic stock). Cut to is the row `workshop.cut_increment` of Project properties ▸ Workshop.

§5.11, choosing a part for a device and replacing one, is a chapter of its own:
[07-choose-part](07-choose-part.md).

### 5.12 Macros and libraries

The **Macro browser** is the Macros navigator (`NavKind::Macros`): the macros of every tier, then the project's own macro copies under "In this project"; its detail shows name, version and library, description, the devices and the variables, with "No preview" where the thumbnail should be. Enter on a row, its drop on a canvas or Insert macro… (Draw ▸ Place) arms the macro tool; its click opens the `macro` card in the Preview tab with the value set and the conflicts, and Apply is one undo step; a held macro without an installed source is not inserted. **Save as macro** (Edit menu) is a window-only dialog of name, key, description and library, which is the confirmation of a write that cannot be undone; kind, insertion point and the value-set table are not built, and "make variable" is the hidden action `props.make_variable`. The **Library manager** is the Libraries navigator (`NavKind::Libraries`): the libraries by tier with version, licence, access and index state, then "In this project" with each copy's state in words (Current, Update available, Only in this project, Deprecated, Local fork), each with a hover text of what it means, and the devices that use it; Update… names how many items it updates, is disabled with its reason when they have none, and opens `library.update`'s bulk card; "purge unused" is not in it. Its rows show IDs rather than names.

In the Insert symbol picker a symbol of another connection grid says so, naming both grids as the
status bar does ("4 mm", "2.65 mm"), and its Place puts it on the page in front: the project gets the
symbol's copy drawn on the page's grid (`SymbolDraft::on_grid`: every length scaled by the ratio of the grid steps,
every connection point on the page grid's point of its own index, as the starter library's QET edition). The copy
travels in the placement, one undo step; a placement left with Escape leaves nothing in the project. One place decides
this (`row_on_page`) for whatever names the symbol: the symbol itself, a kind of Terminal…, a part's piece drawn with a
symbol of his own, a function not placed yet, a change of symbol; a test placement of the drawing in hand is brought to the grid by the same function. No symbol is refused for
the grid it was drawn on. The picker's second choice, **Place on a new page with its grid** (`picker.new_page`),
places it at 40/40 mm on a new page and selects it: one undo step for the page and one for the placement. New page (`page.new`) has a Connection grid, "4 mm" or "2.65 mm",
the current page's by default; on a page whose grid is neither (an imported one) the field is empty and the new page
still takes the current page's grid. A page's grid changes only while the page is empty.

### 5.13 Accessibility

**NFR-A11Y-02.** Previews expose an accessible name built from the item name, its representation type and its pin
names, for example "MCB 1P+N, multi-line, connection points 1, 2, N, N". What a part lacks is shown as text with an
icon, never as colour alone (FR-UI-025). F6 reaches the list and the sheet (the contents list is the sheet's); Tab
walks each and goes on from the sheet's last control into the pictures, which hold a control only on a bus part's card
(doc 16 §4).

### 5.15 A part's documents

**Documents** is the second group of a part's sheet, after Identity. The card of a part and the dialog where a part is
chosen list the same rows, read-only; a card lists at most five, datasheets first, then "and N more", which opens
Parts there, and the hover card says how many there are.

**A document** is a file (PDF, PNG or JPEG; a PDF up to 64 MiB, a picture up to 16 MiB) or a web address (`http` or
`https` with a host and no user name or password; anything else is refused when typed). It has a title and a kind. **Add files…** and a file dropped
on the open sheet take files. A file is held on the sheet until Save, which writes it into the library by the one way
in ([§2.2](07-concepts.md#22-library-directory-and-index)); Cancel leaves nothing. A part of a library that is not the
person's shows its documents and offers no Add. A part that is only in this project takes a web address, and a file
once it is kept in My parts.

**Reading.** A file opens in the reader: beside the sheet in Parts, in place of the list and the pictures, the sheet
700 px wide (1000 px at 2560 × 1440), where what is wider than it scrolls sideways; elsewhere over the window under the
command bar. A strip of 40 px holds the title, the kind, "Page 3 of 48" (the number can be typed), − 100 % +, Fit width,
Whole page, Open in another program and a cross; the white pages stand in one column on the canvas's surround. The wheel scrolls, Ctrl+wheel zooms at the
pointer, Page Up and Page Down turn a page, Esc closes. Leaving the screen a document was opened on closes it. A web
address opens in the system's browser, and is asked once more what a web address is where it is opened.

**The file is not trusted.** Its pages are measured and drawn in jobs, one at a time, and at most eight drawn pages are
kept. A page is drawn into at most 6 million pixels and 4096 px a side, or the window's largest texture where that is
smaller, its shape kept, and the size is taken before any memory is; zoom stops where the page is drawn that large. A
file or a page that cannot be drawn (damaged, encrypted, more than 10 000 pages, a page over 14 400 points a side)
shows a sentence. PDF pages are drawn by hayro, as the underlays are. **Open in another program** hands the system a
read-only copy under a readable name in the cache folder, its hash checked first.

