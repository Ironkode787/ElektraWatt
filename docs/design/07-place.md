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

**The command bar** has two tabs. **Part**: Back; New part, Like this, New symbol; Import, Export; Make my own, Keep
in my parts, Replace (§5.11: it acts on the open part and is greyed with "No part is open in Parts." while none is);
Remove; and at the right end Discard and the next step, Save. **Drawing**: To the part; Select, Line,
Rectangle, Circle, More shapes, Text; Pin, Text field, Other marks; the drawing grid and Snap; Test on a page; and
the next step: Done, or for a drawing that was opened from a page, Save and place on that page (§5.6). Drawing is greyed with its reason while nothing is being drawn. No button is hidden or moves by
state: one that cannot run stands greyed and says why.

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
the opened part under the cursor. Coming from a page for a new symbol, the next step reads **Save and place on
102** and Back is Back without it (§5.6). Back with unsaved changes asks: Save, Discard or stay.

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
- **Filters**: Kind, Maker, each a menu with the count of hits per choice, and **Lacks something**, the parts that
  lack a datum a feature reads. A way in that looks for one datum narrows it to that one, whatever reads it, and the
  chip says which ("Lacks its order number", from the order list's toast, doc 13 §3.7); a click takes it off.
- **A row** is two lines (three under Lacks something, below): the part number and the maker, then the description;
  at its right where the part lives (mine, starter, a library's name, only this project); a dot where it lacks
  something, whose tooltip says what in
  Ready for's sentences. Under **Lacks something** a row has a third line in the secondary text that says what: the
  features it lacks for, each with its fields ("Footprint: width, height · Hole table: holes"), at most two, then
  "and 2 more", and the fields that name a part no one holds. A click on that line opens the part's sheet at the group
  of the first field it names, the field ringed; a part of a library, which cannot be edited, opens at the top, where
  Make my own from it stands. The order number is not a lack: the order list prints the maker and the part number
  beside it, by which a part is ordered where it has none; a shop that orders by it narrows by Lacks its order
  number. With nothing searched the
  list stands grouped by kind with counts, under Lately opened; a part is one row, so one under Lately opened is not
  listed again under its kind, whose count still counts it.
- Enter or a click opens the row's part in the sheet. Several rows are selected with Shift and Ctrl (§5.9).
- **A row's menu** (a right click, Shift+F10) holds what the bar offers for that part, with the bar's reasons where an
  entry cannot run, in three groups: Like this, Make my own from it, Keep in my parts; Show where it is used (the
  devices of the open project that use it, each shown in the project's window as the heading's chips show it, or
  greyed with "No device of this project uses it."), **Replace in this project…** (§5.11); Remove. A right click
  also opens the row's part, as a click does.
- A part made in passing for a field (New part… of a Comes with row, New plate…) says over its sheet what for, in a
  whole sentence ("A new part for EX-TB-9, its accessory."); a piece's What it is says so when what is typed
  at its top matches nothing.

The Symbols shelf lists symbols the same way: by name, what it is, its standard's number and keywords, with the
scopes All, In this project and My symbols.

### 5.4 The sheet

**The heading** is the part number, the description and the maker, and at its right what a person must know of the
part at a glance: whether it is saved; where it lives; which devices of the open project use it (a click lists them).

**The groups** are those the part's kind has, in this order, and no other (§2.5 says which fields each kind has):
Identity; On the schematic; Connection points; In the cabinet; the kind's own (Enclosure, Mounting plate, Rail, Duct,
Cable, Wire, Ferrule, Marker, Gland, Valve, Tube, PLC, Network ports); Technical data; Goes with it; About.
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
   with the information icon in the tertiary colour ("Uses a default: Way of the wires"), and no warning.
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
feature needs has the dashed frame, and the table's one message line stands under it.

**On the schematic** asks how the part is drawn, in a person's words, and holds what the function template and the
contact data are in the record. **A pin is named here, once,** where the part is drawn; Connection points lists the
same pins after it.

- *Drawn as pieces.* A table **Drawn as**: What it is, Pins, Symbol. The first row is the piece the device's tag
  stands at.
  - **What it is** offers what a panel builder calls the piece (a coil, a normally open contact, a circuit breaker
    with one pole, a lamp, a pushbutton, a motor), a long list that what is typed at its top narrows. The typing is
    looked for in a piece's name in both languages, in the words of what its function is (its kind of contact and
    its category, as the part dialog reads what a part is for, §4.3) and in the keywords of the symbol that draws
    it; a piece found by another word than its name says which. A word that finds nothing gets an answer in the
    place of an empty list: "Nothing here is called “main”. A piece is named as it is drawn: a main pole of a
    contactor or a switch is a Contact, normally open, and its pins (1/L1, 2/T1) tell it from an auxiliary contact
    (13, 14)", the piece's name a link that takes it. The list holds what the starter set draws, with its gaps; a
    piece that none of them draws is drawn as a symbol of his own (§5.6).
  - **Pins** is one cell per pin of the piece: as many as its symbol has connection points, in the symbol's order
    (the upper or incoming one first), each waiting with the standard's number greyed ("A1", "A2"; "13", "14"). A
    pin's name is typed as the data sheet prints it ("1/L1"), with no comma, slash or space to guess; a name with a
    space or a comma in it is refused on the table's line. **A line joins the cells of pins that the piece joins
    inside:** the two pins of a contact, the two of a pole; a changeover's common pin stands first, joined to both.
    That line is how a contact pair is seen, here and under Connection points.
  - **Symbol** shows the symbol that draws the piece and takes another (§5.6).

  The picture beside the sheet draws the pieces with their pins' names, the piece whose row has the focus in the
  accent colour. From a row the place writes the part's pins, the template entry and, for a contact, its contact
  data: no one types a function, a key or a template. A piece whose pins are not named yet is drawn with the
  standard's numbers and has no clamps: the table's line names the lists and the checks that need them.
- *Drawn as a box.* A table of its pins, a row each: Name, Carries, and for an arranged box the Edge and the distance
  from the corner; Add pin under it. The picture shows the box; Arrange… opens it as a drawing (§5.6). The pins of a
  PLC card or station are its channels and its supply pins: they are named under PLC and shown here as cells that
  are not typed into, with the way there. Its other pins (PE beside them) are the person's, a row each with Add pin, as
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
  letter. The pins' designations stay the program's (the next free numbers), stored as before and shown nowhere; a
  part made or imported with its own names keeps them, unshown. Connection points reads a level's row by its letters
  ("a – b · Level 2"). The template is made anew only where the levels change: a part made from another (Make my own,
  New part like this) keeps the other's functions, its rail foot and its shafts.
- *A cable* is drawn as its cores, which stand in its own group: how many, how they are named (numbers, colours, his
  own names), a cross-section for all or per core, the protective earth core, the shield.
- A kind that is never drawn (a wire, a ferrule, a marker, a rail, a duct, an enclosure, a plate, an accessory) has
  no such group, and a line under the pictures says where it is chosen instead; Ready for reads its pins, where it
  has them (a plug, a bridge), for its clamps alone and says that the schematic does not draw it.

**Connection points** holds what a wire needs at each pin: the kind of clamp, the cross-sections it takes (From and
Up to, in mm²), how many wires, whether a twin ferrule, and where a wire reaches it. Its rows are the pins as On the
schematic names them, in its order and grouped as it groups them, so that the two read as one list:

- the first row is **All pins** ("All 12 pins"; "All 6 clamps" of a terminal): a value typed there is every pin's,
  and a cell whose pins differ reads "mixed", greyed, which is never written;
- then a row per piece, by its pins and what it is ("1/L1 – 2/T1 Contact, normally open", the dash where the piece
  joins them; "A1, A2 Coil"); a row per level of a terminal ("1 – 2 Level 1"); a row per pin of a box; for a PLC
  card one row for its channels' pins and one for its supply pins, and a row for each pin of its own. A value typed on
  a row is every pin's of that row;
- a row opens to its pins, each changed on its own.

The rows are the pieces', not the values': what is typed never moves a pin to another row. While the part has no
pin, the group says where pins come from and leads there ("No pins yet. A pin is named where the part is drawn: in
the Pins cells of its pieces, above", with Name the pins, which puts the cursor in the first empty cell). A part
that is never drawn and has pins (a plug, a bridge) names them under On the schematic as a box's pins are named (a row
each, Add pin under them), and they head this table's rows.
A socket of a network port takes a plug, not a wire end, and has no row.

**A field that names another part** (a cabinet's mounting plate, a Comes with row's part, a configured product's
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
in words that name the unit. **Listed under** is the person's: while it is empty it shows, greyed, where the part is
listed (its main function's category, where the browser and the part dialog file a part that names none), and Save
writes only what he types there. Where a part is listed is one rule (`ew_schema::listed_under`: what was typed, else
the category of the function definition of its main template entry, the first where none is marked main), read alike
by the part dialog's category filter for the project's parts and the libraries' (the libraries' index holds each
part's answer, refreshed whenever a library's items change), the device browser's grouping and search words, and the
letter a device or a station takes from its part. What reads the typed value itself: the sheet's field, the parts
table export and the catalogue import, which carry what was written. **Goes with it** holds what the part brings (Comes with)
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
| his, and the open project holds it | writes My parts and brings the project's copy to it, in one undo step | "CON-18-24 is saved in My parts. This project has the change: -103Q1 uses it.", with Undo and Show -103Q1; "no device uses it yet" where none does |
| only in this project | corrects the project's copy in place | "CON-18-24 is saved in this project. -103Q1 uses it." |
| not his | nothing: the lock line says why and leads on (§5.8) | |

Ctrl+S, the app menu's Save and the quick-access Save are this Save while the sheet holds something to save (the menu
then reads Save part); with nothing changed on the sheet they save the project ([16a-layout](16a-layout.md) §5.2).
After it the heading reads Saved, and Save and Discard stand greyed ("Nothing to save"). Nothing waits anywhere: no
card, no second button, no line in the status bar. The lists of the project follow as they follow any change.

**Save asks first only where it changes what is drawn or connected in the project:** a pin that goes or takes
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
holds a copy of a part removed from My parts keeps it, and the answer names its devices.

### 5.5 Making a part

**New part…** asks first: **What is it?** The sheet shows cards in four groups (Devices; Terminals, cables and
wiring; Cabinet; Pneumatics), each a kind in a person's words with a line of what it will be asked for: Device with
symbols, Device drawn as a box, PLC card or station, Pushbutton or lamp in a door; Terminal, Cable, Wire, Ferrule or
lug, Marker, Cable gland; Enclosure, Mounting plate, Rail, Wiring duct, End bracket or accessory; Valve, Tube, Other
pneumatic device. A card is a part kind with what it presets (a pushbutton in a door is a device that mounts in a
cut-out); the cards are declared once, as the starts of the place, and a form that opens Parts with a kind names its
start (a bus cable, a plug, a station's card).

The answer decides what the sheet asks for, and nothing else is asked. The kind may be changed later while no device
uses the part; what the new kind has no field for is named before Save and goes with it. The sheet follows the draft
as it is typed: its groups, its fields and Ready for ask of the part as its texts last read (`PartSheet::read`), so a
change of the kind, the mounting, the pins or a section shows and hides the fields that depend on it at once (a part
moved into the door's cut-out loses Keep free in front).

Two more ways start a part, and both end on the same sheet:

- **A part like it.** Like this on an open part, or the card A part like it… and a row of the list: the new part
  opens with everything the other has but its number, "New, not saved".
- **What the maker gives.** A table, an EPLAN parts file, an outline drawing for the open part (§3.6, §5.9).

A new part needs a maker and a part number to be saved and nothing more. It is saved to My parts (§3.1), and the open
project takes it at the same Save, in one undo step (the toast says "in the project and in My parts"); with no project
open it is in My parts alone. A part brought in from a file goes to My parts, and a project takes it when a device
uses it (§5.9).

A part of another part is made in passing: where a field takes a part that is not there yet (a cabinet's mounting
plate, a terminal's end plate), New… beside the field opens that part's sheet over the first, and Save returns to
the field with it chosen: New plate… under a cabinet's fields, New part… in each Comes with row.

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
  - with **What it is** as he chose it for the symbol he drew last, the discipline of the page (a fluid page gives a
    pneumatic symbol), and Listed under following from them;
  - with **the texts its kind needs** already placed where the standard puts them ([07a](07a-symbol-design-standard.md):
    the device tag, and the cross-reference of a coil or a contact), so that To do lists only what is his to give:
    a name, and the pins;
  - with **his drawing grid, Snap and the tool** as he left them the last time.

  New symbol's menu offers two more starts: **Like the last one**, a copy of the symbol he saved last, and **Like
  the selected one** when a symbol is selected on the page (the same as Draw a symbol like this one… in its context menu). The
  Symbols shelf leads with Lately drawn and keeps the scope he used last.

  The next step is **Save and place on 102** (Ctrl+Enter): the symbol is saved with his parts, the window is back on
  the page, and the Place tool is armed with the symbol under the pointer, as if he had picked it in the symbol
  picker, which lists it first under Recent from then on. One click places it. For a drawing started as Like the
  selected one the next step is **Save and use for -102S1**: the selected symbol is exchanged for the new one, its
  wires kept by the exchange's rule (§3.2 rule 7). Back without it returns to the page as it was; the drawing is
  kept as the draft in hand and New symbol offers to go on with it. Where he changed the symbol's connection grid
  so that it differs from the page's, the strip says so before he saves, naming both grids as the status bar does
  ("This symbol is on 4 mm; page 102 is on QET 10 px: it is placed as a copy drawn on the page's grid"), and the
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
drawing's own history. A drag on a thing moves the selection with a ghost of where it lands; the one selected shape's
handles drag its ends and corners (`symbol.grip`); Line up puts several things on one edge (`symbol.align`). The
highlight and the handles are the page's (doc 16a §7.1). The tools draw as on a page: a shape by a drag or two clicks,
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
triangle, the warning colour, the dot in the contents list and in the list of parts, and the filter Lacks something,
under which each row says what its part lacks (§5.3).
Where a feature takes a default the field says so as a note (the information icon, the tertiary colour, in the field
or on a table's line: "Uses a default: Way of the wires"; the default named under Ready for, whose row then has the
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
  colleague's): only My parts is his, and a library is named where its part is shown. One line under the heading
  says so with the reason ("A starter part. It comes with the program and is the same on every PC, so it cannot be changed here") and
  offers **Make my own from it**: the same sheet as a new part with everything the other has, the maker and number
  his to give: empty, so they are lacking in Ready for and on their fields until he gives them, while the rest of
  the sheet reads as he types it (never as the part he copied). Where devices of the open project are the other part, the toast of its Save offers **Use it for
  -102F1…** ("for 3 devices…"), which opens Replace on the other part with his under the cursor (§5.11): what
  follows is said there before anything changes.
- **Only in this project**: a part the project holds that no library he can read has, such as one that came with a
  colleague's project. He changes it freely, for this project; **Keep in my parts** puts it among his with the parts
  only in this project that it names, and the toast names them ("EX-TB-1 is kept in My parts with Example EX-EP-1").

A part is one row wherever it is listed, in Parts, the part dialog, the device browser, the layout's offers (Create
enclosure, the rail and duct tools, a cable's type) and Properties' Parts row: a part of My parts the project holds is
one row, Mine, and the project's copy it was kept from is not listed beside it; after a Keep taken back by Undo the
part is one row, "Only in this project · also in My parts", with Keep in my parts as the way (§3.1). A part that names
a part no one holds says so over Ready for, by the field's word, with the way.

A part of My parts that was changed since the open project took it says so on its sheet and in the list ("Changed in
My parts since this project took it. See changes…"); nothing changes in the project until he says so (§3.1).

### 5.9 Many at once

- **A table mapped once.** Import… with a table (CSV, Excel) shows as the sheet which column is what: each column
  of the file with its first value and the field it goes to, chosen from the fields by their words and groups; Not
  imported for a column no field keeps. A column whose header is a field's word or its name is mapped already. The map
  is saved under the source's name when the set is saved, and read again for the next table of that source. Width,
  Height and Depth go to the field of that name the row's kind has. A changed map reads the set again at once.
- **The set.** What a table or a parts file brings stands in the list as a scope of its own, This import, each row
  new, changed, the same or refused with its reason, and a dot where it lacks something; the sheet's What was read
  says each refusal and each row that is the same in a sentence. A row shows beside it as it will be: its kind, its
  fields and Ready for. A row is laid over the part My parts holds of its maker and number; a row of a part he can read that is not his (a starter part, another library's, one only in this project) is the same where it repeats it, else refused with the way in (Make my own from it, Keep in my parts); only a row that names no part he can read is new. A changed row names the fields it changes. A new or changed row that lacks what a list or a check cannot do
  without (the readers that refuse the part or pass it by) comes in all the same, and What was read says so in the
  sheet's sentences; the column help names the values the lists need (a terminal's width, a ferrule's cross-sections,
  a wire's size and colour). A filled cell whose field the row's kind has not, or that another column of the row fills
  as well, is left out of the part and What was read says which, with its column and its value. Its texts are read as
  the part's sheet reads them, so a text that does not read refuses its row in the sheet's words. Nothing is saved
  until **Save n to My parts**, which reads the file again against My parts as it is then and writes the new and the
  changed parts in one write; Discard drops the set. An EPLAN parts file's set also says how many of its parts the
  open project holds a copy of and how many of those would change, with **Update them…**, the update of those
  copies, which asks first as a Save does (§5.4): the same dialog, headed "Update 4 parts of this project?".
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
  parts, changed rows as changes. A column mapped to **Like** names a part by its number: a new row takes from it
  everything its own columns do not give (its pins and what it is drawn as, its clamps, what it comes with), so a
  family is one part made on its sheet and a table of the others. A table exported and imported unchanged brings
  every row as the same.

### 5.10 The workshop stock

The stock of the open project (§2.5) is shown and changed in one place, the Workshop stock tab of the list: In this
project, narrowed to Workshop stock (the scope `stock` of `parts.find`, a chip beside the scopes), the stock as it is,
whatever the list showed before (the list's search, Kind, Maker and Lacks something do not narrow it and are not shown
there; they stand as they were for the other scopes): a heading per kind the
stock holds that says the rule ("Ferrules · the first that fits"), each row numbered among its kind, with Up, Down and
Take out at its right, and under each kind **Add…**, a picker of his parts and the libraries' of that kind that the
stock does not hold, his own first (`Whole::stock_offers`, of the kinds `PartKind::in_stock` names). A part added
stands first of its kind: a shop adds a part because it prefers it. A row is dragged to another place among its kind,
and a click on it opens its part; while none is open the middle says that the stock is changed in the list. The card
beside it holds Add the generic stock and **Use this stock for new projects**. The sheet of a wire, a ferrule, a marker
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

### 5.11 Choosing a part for a device, and replacing one

**One dialog gives a device its part,** whether it has none yet or is to take another, for one device or for every
device that uses a part. Nothing else changes a device's part in the window.

| From | Entry | It is about |
|---|---|---|
| a device (on a page, in the Devices navigator, in Properties) | **Choose part…** where it has none, **Replace part…** where it has one: in its context menu, on the Parts row of Properties (Enter, a double click, the row's menu) and on Edit | that device, or the devices selected; a switch at the dialog's head widens it to **All devices that use** the part, with their count |
| a part (a row of Parts or its sheet, the Parts panel of the project, a row of the parts list in table mode) | **Replace in this project…** in the part's menu, after Show where it is used; **Replace** on the Part tab of the bar of Parts | every device of the open project that uses the part, named at the dialog's head; greyed with its reason where none does ("No device of this project uses EW-GEN-MCB-1") and with no project open |
| the command search | under replace, swap, exchange and another part | the selection, else the open part |
| a strip's terminals without a part, a bridge, an accessory of a strip, a cable's type | as §3.3 says them | what the entry names |

The Parts row of Properties is not typed into: its value opens the dialog. A part's quantity and its variant stay
rows of their own.

**Adding a part to a device** (an auxiliary block on a main switch, a second block on a contactor) is the same dialog
headed "Add a part to -Q1", and the one entry for it: **Add part…** in a device's context menu on a page and in the
Devices navigator, and on the Parts row of Properties; **Add to a device…** in a part's menu in Parts, which opens the
chooser list ([16a](16a-components-more.md) §6.22) of the project's devices, each with what it is, Enter adds it. A
terminal, a strip and a cable take no part this way, as they take no further function by a join: neither entry offers
them. Each sends `part.assign`
mode `append`: the part becomes the device's **added part** with a number ([07-behaviour-libraries](07-behaviour-libraries.md)
rule 6), its functions are made unplaced (none on a device without a main function: one without a part takes the part
as its own, which Choose part… replaces; one with a part of its own takes it as an added part all the same, which
Remove part takes off), and the device keeps its main function, its own part and its tag. The right
side says it for the row under the cursor ("-Q1 keeps EW-GEN-SW-3. AUX-N is added; its NO contact waits to be placed.
Pins 1 and 2 are named 1.1 and 1.2."), read from the command's own preview; the toast says the part is the device's
now, with **Place contact**, which arms a contact of that added part, never one of the device's own part, and Undo. The
join of a placed block ([06](06-commands-connecting.md) §3.3) and a part's entry placed onto a device by J reach the
same device and functions. **Remove part** on an added part's Part row in Properties takes the part use away
(`fields.set` of `parts`); its functions that are neither drawn nor wired go with it, and one that is drawn or wired
refuses the step in words ("AUX-N's pins 1.1-1.2 are drawn at 101-C4. Delete that symbol first, then remove the part"),
as every other way of taking an added part off does (`replace_all`, a typed Parts row). An added part's number is shown
in Properties, never typed. On a symbol of an added part's function (a block's contact), **Replace part…** and the way
to Parts act on that part; Replace part… on a use's Part row, on such a symbol or on a block's placement replaces that use
alone, named by its part and its number, which it keeps (`part.assign` `replace` with `from` and `added`; [07](07-behaviour-libraries.md)
§3.3). **Choose part…** is always the device's own part: on a device that has only added parts
(a switch drawn from its symbol, then given a block) it gives the device its own part beside them (`part.assign` mode
`replace` without `from`), and its functions without a number follow it. Two identical blocks on one device are two
added parts, and a placement names the one it realises by its number ([12](12-placement-pages.md) §2.3): a block that
mounts by itself waits in Unplaced devices on a row of its own, its contacts' pins stand at its own placement, and
removing the block leaves its placement for EW-LAY-003 to name.

**The dialog** has the search at its head, the list on its left and **what follows** on its right, always in view;
1,320 px wide at 1920 × 1080, the right side 430 px.

**The list offers what can stand there.** By default it holds only the parts that fit every device it is about
(§4.3: the function, the pins they have wired, the cross-sections on their clamps). A line at its foot says how many
parts there are that cannot and shows them on request, greyed under "Cannot stand there", each with its one reason
("A part of another kind: a fuse, not a circuit breaker"; "Its clamp 2 takes 0.5 to 1.5 mm²; wire 102.1 is
2.5 mm²"). A search that finds nothing that fits says so and offers the same. The part in use now stands first,
greyed, as the measure. No row is chosen for the person: a click or Down chooses one, and Replace and Enter wait
for it.

**A row shows what tells two candidates apart:** the part number, the maker, the description in the reader's
language; **Data**, the values the device's symbol prints of the part ("C16", "24 V", "9 A, 24 V"), a cable's cores
and cross-section ("5G1.5"), a terminal's largest cross-section ("2.5 mm²"): one function,
`ew_derive::part_data_text`, the symbol's `tech_data_text` rule (§2.5); **Width**, of a part that mounts on a rail;
and where it lives (mine, in this project, starter, a library's name). A part that gives no Data shows a dash. A part
that lacks a value the part in use gives and a feature computes with has one line under its row that says what does
not follow from it ("No rated current given, so Wire sizing cannot use it."), by the declared field's readers. The values are entered on the part's sheet under Technical data and In the cabinet, and Open in Parts at
the dialog's foot leads there. The search reads what a part carries and what it is for (§4.3), favourites and
recently used parts are scopes beside All, In this project and My parts.

**What follows** is said for the row under the cursor, before anything is chosen. It is one plan of the dialog,
made anew whenever anything it reads changes (the row, the devices, the offer, the boxes and the rail's choice on the
right side, the project's revision, the language), and Replace commits that same plan, never one remembered beside a
fresh one. It **leads** with one sentence that names every kind of thing Replace changes with its count, a clause only
where it is so ("-190K1 gets RLY-24; 2 added parts are taken off; 3 things move on the layout; 19 wires lose their way
until Route."), counted from the plan; the lead stays in view above the rest, which scrolls when it is long, so that it
and Replace are always seen together. Then five parts follow, in the order the change goes, the devices first and the
lists last:

1. **Whether it can stand there,** in a sentence, and the values that differ, now and then: what it trips at or
   is rated for, its width, how it mounts. Where the new part is drawn otherwise, the device is drawn anew as the new
   part draws it in the same step (its function takes the new part's definition and its symbols those that draw it,
   every wire on a pin of the same name staying there: the normaliser `part_functions`), and a line says so, each
   symbol by its name as Parts shows it ("Miniature circuit breaker, 3 poles"), never its file's key. Where it
   cannot be (a wired pin the new part lacks, no symbol of the project or of a library that draws it on the page's grid
   as the representation's type; the command carries the one the normaliser takes, `drawing_symbol`), the line says that the pages
   still draw it as before, why, and how to draw it anew. Both are read from the preview the command makes; the toast
   after Replace says it again. **One rule for both ways a part comes to draw otherwise:** a device is drawn as its
   part draws it, whether another part took the place of its part (here) or the part it keeps changed (Save of a part
   the project uses, §5.4; Update library, [07-algorithms](07-algorithms.md) §4.5), by the same normaliser in the same undo step. Only a wired pin the
   new drawing lacks differs: Replace by a part of another definition keeps the device as it was, with the line that
   says why; Replace by a part of the same definition, whose pins follow the part by themselves, is refused in words
   with the pin and the wire, as it would leave the wire on no pin; Save and Update, one step over every device that
   uses the part, are refused in words with the device, the pin and the wire, as a pin that goes is. A function that
   follows another part of its device (two parts that share a definition) does not follow this one: a replacement of
   the device's own part follows its own functions only, one of an added part only that part's functions, entry by
   entry whatever an entry's main flag. **A renamed pin** belongs to the pin, never to the name it replaced: Replace,
   Save and Update find a pin by the name its part gives it, so a rename never blocks the change and stays on its pin
   through it; it goes only with its pin, which the outcome then says.
   **A part of another kind** for a device's own part keeps its reason, and the right side offers **Add it to -Q1
   instead** (the same `part.assign` mode `append`): an auxiliary block is added, never put in the main switch's
   place by mistake. Each **added part** of the devices that the change does not replace is a row of its own directly
   under it (part 2).
2. **Added parts:** an added part belongs to its device, not to its part, so Replace asks about each one. Each added
   part of the devices that the change does not replace has a row with a **Take off** box and a line that says what
   Apply does with it and why ("AUX-11 stays on -400K1. It was added by hand, and RLY-24 does not name it either:
   check that it fits."; "AUX-11 is taken off with its NO contact 23-24, which is not drawn. CON-18 names it under
   Goes with it, RLY-24 does not."). It stays unless the person ticks the box: a person added it, and nothing he made
   goes without his tick. The box starts ticked, **device by device, by that device's own part replaced:** only where
   that part names the added part under Goes with it and the new part does not (it was the old part's); the starter
   parts name no block, so theirs stay. A row groups only the devices for which the same is true (the same added
   part, named by the same part replaced, or by none), so a selection of -190K2 (CON-18, which names AUX-11) and
   -190K4 (RLY-24, which does not) given CON-30 has two rows: AUX-11 on -190K2, ticked, and AUX-11 on -190K4, clear,
   added by hand. Nothing judges whether it fits the new part: the line points at it. A device where a function of
   the added part is drawn or something is on a pin of it keeps it whatever the box says, and the row says why
   ("-400K1's NO contact 23-24 is drawn at 104-C3. Delete that symbol first."); where no device can lose it the box is
   greyed; the Replace itself is never refused for it. **Replace in this project…** groups its devices the same way
   ("AUX-11 on 3 devices: stays"), a row's box acting for all of them, and says how many lose it where some keep it
   ("AUX-11 on 3 devices: 2 of 3 taken off.", then why the third keeps it). A ticked box sends the added part in
   `part.assign`'s `take_off` (`{device, added}` per device, modes `replace` and `replace_everywhere`), which
   takes it off in the same step as Remove part does: its functions that are neither drawn nor wired go with it, its
   placements too. A script names a row in `part.search`'s `take_off` by the added part, then after a `/` the part
   replaced that names it where one does ("AUX-11/CON-18"). A script that names one held by a drawn or wired function
   in `part.assign` is refused whole ("AUX-11's pins 23-24 are drawn at 104-C3. Delete that symbol first, or leave
   AUX-11 on -400K1"). The replacement and the removals are one undo step, and the toast names both ("-400K1 has
   RLY-24 now. AUX-11 is taken off."). The box's reading of what holds an added part is the one Remove part refuses by
   (`ew_commands::commands::holding`).
3. **On the layout,** for each placement of the devices: that nothing moves ("It stands where -102F1 stands"), or
   what does. A terminal has no placement of its own: it stands on the plate through its strip, so the placement of
   its strip is its place, and the items on that rail that move when the strip grows are named (Replace in this
   project on a terminal part moves the rail; the take-it-off-the-rail choice below is for a device placed itself).
   A part of another width keeps the edge towards the rail's start; a wider one moves the items after
   it along the rail by the difference, as a growing strip does ([12](12-placement-pages.md) §3.5), and the line
   names them and what the rail keeps free ("It is 18 mm wider. Strip -X1021, -103Q1 and -103F1 move 18 mm along
   rail 1. Rail 1 keeps 43 mm free at its end"); several devices of one rail replaced in one step push in the rail's
   order, an item between two of them pushed by the first and pushing the second, none overlapping another; the wires
   whose ways Route must find again are counted. **A thing moves when the place it stands at on its rail changes,**
   and that place is the point the layout keeps when its part gets another size: upright on its rail, its edge
   towards the rail's start (a device placed itself, an added part's own placement, and a strip, through which its
   terminals stand); turned, or of a size not known before or after, the point it is clipped on at (a strip turned
   180° keeps its other end and grows towards the rail's start). So a device that grows where it stands is not said
   to move, though its middle shifts by half of what it grew; a replaced device that another pushes is named among
   those that move, by how far its edge went; and the distance of the line is the largest move of the things it
   names. Save's and Update's question read the same (§5.4). **Where
   making room moves other items** the right side offers a choice of two (`part.assign`'s `on_rail`): **Move the
   others to make room**; **Take it off the rail instead**, which leaves the others where they are and lists the
   device under Unplaced devices. A part the rail does not take at all leaves it, and the line says so; where it
   does not fit its place the line is to say by how much and why ("It is 72 mm wider, and rail 1 has 61 mm free
   after -102F1"; "-103Q1 is locked"), with the warning mark the wires' line carries, as the layout check then
   reports it. **An overlap or a thing past its rail's end that the change leaves is named, whether or not anything
   moves,** under the same mark, and the line never says that nothing moves over a layout the check then faults: a
   device turned on its rail, or of a size not known before, is not pushed and grows over its neighbour ("-102F1
   overlaps -X1031"); a strip whose terminals get wider, or an item that is pushed, passes its rail's end ("-X1031
   stands past the end of rail 3"). These lines are the layout check's own findings on the preview the command makes
   (EW-LAY-006 and EW-LAY-010: those it has after the change and not before), so they are what the next check
   reports, however the thing stands; a finding neither sentence fits names its thing ("The check then reports
   +CAB-X1031") unless a line already names it. Nothing new is moved for them. Nor does the line say that nothing
   moves where the devices keep their places but their pins stand elsewhere on them (a terminal's levels share its
   width, a deeper part raises them), which leaves the ways laid to those pins stale: it says that ("Nothing moves
   along the rail; the pins of -X1021:8 stand elsewhere, as the part places them").
   A part that mounts another way (a part for a
   cut-out where a rail part stood) leaves its place and waits in Unplaced devices, and the line says where it
   goes. On a plate or in a door the part keeps its corner, and an overlap is named with its neighbour before it is
   made. No Replace leaves a placement that names a part its device no longer has. **What goes is read per
   placement:** an added part's own placement goes with the added part taken off and is said so ("AUX-W of -102F1
   leaves its rail with the added part; -102F1 stays where it stands."), a device leaves only where its own placement
   goes, and what moves up behind a gone placement is said as any move is.
4. **Wires:** the wires whose size or colour changes, counted and named, with the reason ("7 wires behind -102F1
   become 1 mm² (now 2.5 mm²): they are protected at 10 A, by the project's current table"), and what the
   workshop stock lacks for them; where items move, how many wires' ways no longer hold until Route, in the words of
   EW-LAY-011, read from the same preview the command makes.
5. **Lists:** the lines of the parts list and of the consumables that go, come or change; the pieces of the new
   part that wait to be placed; the accessory choices that are dropped; where ways no longer hold, that the wire
   metres are approximate until Route.

**Replace** (Enter; it reads **Choose** for a device that has no part yet) is the one Apply: one undo step for the
parts, the placements and the neighbours that move, and a toast that says what was done, with Undo. Cancel changes nothing. For a device that had no part and stands on no
layout the right side says that nothing else follows. New part… (§5.5), Type not known yet… (§3.3) and Open in Parts
stand at the dialog's foot.

**The device browser** lists a part as one row too: part number, maker, description in the reader's language, then
what choosing it does, in words (below); search with the ranking of §4.3; favourites, recently used, used in this
project; the active row's detail: what it is drawn as, its pins with each clamp's range, what it comes with and the
forms it is sold in as a choice, and Open in Parts. New part… stands at the foot of its list.

**What a part's row says it does.** A part is placed by the first of its functions that has a symbol on the page,
its main function first, and its row says which in words: "Places the circuit breaker", "Places the coil 14" (a
valve on an electrical page). A part whose function is a black box says "Drawn as a device box" and arms the box
tool, as its row said; a part none of whose functions has a symbol on the page stands greyed with why ("No symbol
draws a valve on a schematic page"). A row that opens to its functions says what it holds ("3 functions: coil, 2
contacts"). A part with variants places the variant chosen in its detail, the part's own numbers first. The browser
files a part under its trade by its category's row of the category table (`trade` beside the letter codes,
`crates/ew-rds/data/identifier-sets.toml`), which also names the part groups that are no function category (bus
cables, tubes): one table, no list of categories in the window.

**Accessories and variants of a device.** Properties of a device show, under Parts, a Variant row (the part's own
numbers, then each variant by name and number). Properties of a strip show a row per accessory its terminals' parts
bring (End plate, End brackets): the part counted, with the parts it comes with; typing another part's number takes
that part, emptying the row leaves it off (both the strip's choice, `Device.accessory_choices`, through `fields.set`).
The strip editor lists what the terminals' parts bring at their places in the mounting order (an end bracket before
the first terminal and after the last, the end plate after the last terminal whose part names it), each read-only with
"with <part>", and a left-off one as "left off this strip"; Delete on such a row leaves it off for that strip, the
toast says so. The Part cell of a terminal whose part has variants chooses the variant (by its number, its name or
the part's own number): no column of its own, so that the side columns stay on show at 1920 × 1080. The strip editor
opens with the cursor on the strip's first terminal. The place browser's detail of a part lists its variants as a
choice and what it brings ("Comes with": kind, part, quantity and per what); the choice (`place.variant`, by a
variant's key, name or number) is the one the Place tool it arms takes, `device.place`'s `part_variant`, kept across
placements and named in the tool's label. A greyed row of a part no symbol draws on the page says what it is ("No
symbol draws a cylinder double-acting on this page").

### 5.12 Macros and libraries

The **Macro browser** is the Macros navigator (`NavKind::Macros`): the macros of every tier, then the project's own macro copies under "In this project"; its detail shows name, version and library, description, the devices and the variables, with "No preview" where the thumbnail should be. Enter on a row, its drop on a canvas or Insert macro… (Draw ▸ Place) arms the macro tool; its click opens the `macro` card in the Preview tab with the value set and the conflicts, and Apply is one undo step; a held macro without an installed source is not inserted. **Save as macro** (Edit menu) is a window-only dialog of name, key, description and library, which is the confirmation of a write that cannot be undone; kind, insertion point and the value-set table are not built, and "make variable" is the hidden action `props.make_variable`. The **Library manager** is the Libraries navigator (`NavKind::Libraries`): the libraries by tier with version, licence, access and index state, then "In this project" with each copy's state in words (Current, Update available, Only in this project, Deprecated, Local fork), each with a hover text of what it means, and the devices that use it; Update… names how many items it updates, is disabled with its reason when they have none, and opens `library.update`'s bulk card; "purge unused" is not in it. Its rows show IDs rather than names.

In the Insert symbol picker a symbol of another connection grid says so, naming both grids as the
status bar does ("4 mm", "QET 10 px"), and its Place puts it on the page in front: the project gets the
symbol's copy drawn on the page's grid (`SymbolDraft::on_grid`: every length scaled by the ratio of the grid steps,
every connection point on the page grid's point of its own index, as the starter library's QET edition), embedded
once (`library.embed`), and the place tool is armed with it. Test on a page on such a page is refused
in the same words and offers a new page with the symbol's grid: **Place on a new page with its grid** places the
published symbol there at 40/40 mm and selects it, from the drawing while its symbol is saved and
unchanged (`symbol.new_page`) and as the picker's second choice (`picker.new_page`); for any other drawing Parts
offers Test on a new page. Each is one undo
step for the page and one for the placement. New page (`page.new`) has a Connection grid, "4 mm" or "QET 10 px",
the current page's by default; on a page whose grid is neither (an imported one) the field is empty and the new page
still takes the current page's grid. A page's grid changes only while the page is empty.

### 5.13 Accessibility

**NFR-A11Y-02.** Previews expose an accessible name built from the item name, its representation type and its pin
names, for example "MCB 1P+N, multi-line, connection points 1, 2, N, N". What a part lacks is shown as text with an
icon, never as colour alone (FR-UI-025). F6 reaches the list and the sheet (the contents list is the sheet's); Tab
walks each and goes on from the sheet's last control into the pictures, which hold a control only on a bus part's card
(doc 16 §4).
