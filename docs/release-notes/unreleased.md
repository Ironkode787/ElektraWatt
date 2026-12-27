<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Unreleased changes

The changes since the last release, 0.5.0, one line each, and nowhere else: a change that a user, a script or a
reader of the format can see writes its line here, in the commit that makes it. A line starts with its kind:
`api-add`, `api-break`, `behaviour-change`, `dependency`, `format-removed`, `format-variant` or `text-change`; a fix is
a `behaviour-change`. `cargo xtask api-guard` reads the `format-variant` and `format-removed` lines.

When a release branch is cut, `docs/release-notes/<X.Y.Z>.md` is written from these lines, with its summary
(`## In short`, at most 30 one-line bullets for a draughtsman: docs/release/README.md, section 3), and the lines go
from this file on both branches. From then on a fix to a candidate writes its line in `<X.Y.Z>.md`, and every other
change here.

- text-change: The messages, reasons, refusals, notices, hints and help texts of the program, and the notes and words of the printed lists, are reworded in plain words in English and Dutch ("entered manually" for "typed by hand"); a script that compares the text of a message or a list cell must expect the new words.
- text-change: The labels and titles of the part's sheet in Parts have plain words in English and Dutch ("Output voltage" for "Gives", "Manufacturer" for "Maker", "Related parts" for "Goes with it"), and messages that name a field use the new words; a script that compares these texts must expect them. A parts table with the old column headings, such as "Sold by", still imports as before.
- text-change: The labels and titles across the window take the trade's terms in English and Dutch ("Set function…" for "What it is…", "Mark incoming supply…" for "Supply comes in here…", "Custom rows" for "Rows of your own"); a script that compares these texts must expect them.
- text-change: Command-line errors whose message ends in a full stop now write the outcome ("Nothing was saved.") as a sentence of its own instead of joining it with a semicolon.
- text-change: Messages for displaced bindings, terminal parts without a folio, repeated reference labels, pasted wires left out, cabinet route notes and joined lists now read as whole sentences or comma-separated items without leading semicolons or colons.
- behaviour-change: Typed numbers in macro variables and text-slot positions or angles, percentages in Fluid settings (leakage allowance and warning share) using the project's decimal mark, and angles in degrees in the symbol editor using the window's decimal mark now refuse ambiguous decimal marks (such as `1,500` where a point is the decimal mark) with the same message as other typed numbers.
- text-change: In the part chooser, Add part… no longer claims a device has no function when a part cannot be added to it, a port whose size is unknown says the fit cannot be checked, and selecting several cables names all of them.
- text-change: Parts without an In the cabinet section no longer show a front-picture prompt, read-only pieces show their kind's name or a dash instead of "Choose what it is", valve-terminal positions and inputs appear whole under Ratings in Insert device without repeating on the detail card, and the Symbols shelf labels starter symbols "Starter symbol" and says "Open a symbol from the list".
- text-change: In a Dutch window, the current-carrying profile's basis note in a wire's Properties is shown in Dutch.
- behaviour-change: Opening a project after ElektraWatt was killed now replaces the leftover lock automatically and opens for editing (or offers Recover when unsaved changes exist, and Recover in the start-up offer replays them directly). Projects open in another window on this computer stay read-only without being timed out, and an unsure lock from another computer asks "Edit this project here?" with Open read-only and Edit here. `ew` replaces dead locks automatically too.
- api-add: `file.open` takes `take_over?:bool` to confirm opening a project with an unsure lock for editing.

- behaviour-change: A device set Not fitted counts nowhere that something is bought, cut, drilled, labelled or mounted: it leaves the hole table and the drilling files, the labels, the cut list, the legend and the assembly list, as it left the parts list, it waits for no place, no check asks for its part, data or length, and the rework list takes it out with its hole. A strip takes its terminals along, a valve terminal its modules and valves, a cable its gland. The device list, the structure overview, the cable and bus cable overviews, the part data box, the terminal diagram and overview, the valve terminal's configuration, the actuator list, the PLC overview and the I/O list say "not fitted" where its part or its state goes; a PLC module set Not fitted keeps its part, channels and reserved addresses in the PLC lists. To keep a place and its hole for later, set State to Reserved.
- behaviour-change: Saving a project on a new day keeps what Redo holds and adds no undo step of its own when everything was undone. The first save of a day emptied Redo.
- behaviour-change: A tab or other control character pasted into a PLC card's pin pattern in Parts is refused in words at the field. It stopped the program.
- behaviour-change: In Edit frame, Undo to here or switching to another page drops the chosen cells so Join and Clear no longer act on stale cell positions. Join could join the wrong cells or stop the program.
- behaviour-change: A message for an act that changed nothing no longer offers Undo. Clicking Undo on such a message undid the earlier step without saying what went.
- behaviour-change: Connection grid… submitted with the page's own grid changes nothing instead of routing wires and folding them into the previous undo step.
- behaviour-change: The fixing pitch for rails and ducts in Project properties must be at least 1 mm. Smaller values were accepted and could generate millions of holes.
- behaviour-change: A supply plate with a position number stays the supply of its valve terminal. It moves with the terminal's box, and the terminal no longer draws a second supply over it. A plate of several pieces is drawn in the box by the piece with ports 1, 3 and 5, not by its first piece.
- behaviour-change: A supply plate counts as the supply of a valve terminal only when it has a port for the supply or an exhaust. Without one the terminal draws its own supply end, and dropping such a plate on the terminal no longer adds it.
- behaviour-change: A supply plate with a valve of its own, such as a shut-off valve with a coil, is the supply of its valve terminal. The box drew the supply end as missing, and the check said that no compressed air reaches the valves (EW-FL-010) with a tube at the plate.
- behaviour-change: A new terminal gets the number one above the highest on its strip, also from Place and Terminal…, which offered the lowest free number. A strip 1, 2, 20 goes on with 21. Type a number to fill a gap.
- behaviour-change: After an Undo the Place tool offers the name of the terminal that went, also a typed one such as L3. It offered the strip's next number.
- behaviour-change: A strip numbered 01, 02 goes on with 03 everywhere, also in the Terminal strips table, in a block of levels, on a move to another strip and in the number a finding proposes.
- behaviour-change: A terminal without a label in a QElectroTech project is numbered after the labelled terminals of its strip. It took its place in the drawing as its number, which another terminal could have already.
- behaviour-change: A device with a variant of its part shows the variant's number also in the station view, its positions table and the titles made from them, in Find and in messages and findings. These showed the part's own number.
- behaviour-change: The Part cell of a valve terminal's positions table takes a variant's number, and so does a paste. The part's own number typed on a valve with a variant takes the variant off, and Enter on the number shown changes nothing.
- behaviour-change: The Parts panel offers Replace in this project… on the row of a variant's number too.
- behaviour-change: Ctrl+X removes nothing. What was cut stays on its page with a dashed grey outline until you paste it, and Esc ends the cut. Delete removes.
- behaviour-change: A paste of a cut moves what was cut. Typed tags, the place in the cabinet, bonds, parts, a PLC card's slot and cable cores stay, texts and drawings go along, and on another page the wires to what stayed become interruption points, listed in a preview first.
- behaviour-change: A cut pasted a second time, or after one of its symbols was moved or deleted, is a copy. Into another project it is a copy too, the originals stay, and a message says so.
- behaviour-change: A cut pasted onto a page with another connection grid, on which a symbol would not stand, is refused. A copy is fitted to the grid as before.
- behaviour-change: A copy pasted after you deleted a cable core on the original no longer takes that core from the original.
- behaviour-change: A copy pasted after you deleted the originals makes new devices. A terminal you deleted stays in its strip instead of coming back with the paste.
- behaviour-change: Move to page… takes the selected texts, drawings and boxes along.
- text-change: Copy, Duplicate and the pointer say what a copy leaves behind, such as bonds and bridges drawn on no page.
- api-add: `rep.move` takes `items` together with `page`, and `rep.move_to_new_page` takes `items`.
- behaviour-change: A cable takes the cores of its part also after Update library and after Save in Parts, and a message names the cable and what changed, the first cable and the count of the others where there are several. A colour or size set by hand gives way where the part changed that core. Save and Update library are refused where the changed part would no longer take the cable's wires. A project made earlier keeps its cores until the part changes.
- behaviour-change: The Cable form and a bus line's Cable form that give a cable another part say which cores changed.
- behaviour-change: Replace in the station view keeps the parts added to a card. It dropped them. It keeps the card's variant where the new part has it, and says where it has not.
- behaviour-change: A PEN takes the green-yellow core of a cable, as a PE does. The Cable form greys a cable part that has no green-yellow core for it.
- behaviour-change: Where two makers have a cable part of one number, the cable lists name the maker before the number. A number typed without its maker is refused with the makers' names. New cable type… comes back with the part just saved.
- behaviour-change: A wire drawn straight between a 0 V point and an earth point is the bond also where one of them is known only by a name such as `PE-1`, `FE-2` or `0V1`. It made the two one potential. Opening an older project with such a wire can change its wire list, its order list, its potential overview and the size, colour, number and marker by potential of the wires on both sides, and EW-POT-002 can report a second bond.
- behaviour-change: A potential or a terminal named `+24V`, `24 V`, `0 V`, `24V1` or `0V1` is read as the conductor it says. It was read as none. The form Incoming supply fills its type and voltage, a wire of such a potential is offered the type, and such a terminal is proposed for the supply. A potential named `PE-0VDC` or `PE-N` is no longer read as an earth.
- behaviour-change: Placing a part no longer joins a plus to a potential or an unwired interruption point named `0VDC` or `0V-2`, or to a potential typed M, or a neutral to a potential of 24 V DC. A placement asks the type of a potential, then its name. The Wire tool joins what is drawn as before.
- behaviour-change: Comes from shows and offers each location as it prints, such as `+MA+UP` or `+Supply`. A code two locations share is refused, and so is a path that no location has. Changing only Device at that location on an infeed from `+MB+UP` no longer moves it to `+MA+UP`.
- api-break: `ip.supply_in` takes `location_node` for a location that stands, at any depth. `location` is now the code of a location at the top, made there where none has it.
- behaviour-change: A typed number is read by the decimal mark of the project, or of the window for a part, a symbol or a new project. The other mark before exactly three digits, such as `1.500` where a comma is written, is no longer guessed. The program offers both readings or asks you to type the one you mean, for a length too. The mark's own there, such as `1,500`, is now read without a question. An actuator's Load typed `1.500` for 1500 N was stored as 1.5 N.
- behaviour-change: New project and the size profile take a cross-section as Properties does, such as `.75` or `0,75mm²`, and no longer read `1,500` as 1.5.
- behaviour-change: The Wire marker tool takes a cross-section as Properties does, such as `0,75`, and refuses a wrong one in its field instead of at the click on the wire.
- behaviour-change: New medium takes a pressure as the Medium table does, such as `6 bar`.
- behaviour-change: A text style's height, a macro's insertion point and a pin's place on a device box take a length with its unit, such as `1 cm`. The insertion point and the pin's place no longer take `1e3`.
- behaviour-change: A wire colour is typed the same way everywhere, also as `GN+YE`, `groen-geel` or the colour profile's name. A new cable part with a core typed `green/yellow` was described `3X1.5` and is now `3G1.5`.
- text-change: The Cable forms show a cable's length with the project's decimal mark, such as `1,275`.
- text-change: The two readings of a number such as `1,500` are offered as `1.5` and `1500`, without the words decimal and thousands, which stayed English in a Dutch window.
- behaviour-change: A pin's Output voltage takes `24,0 V` and `.5 V`.
- behaviour-change: A window that writes a decimal comma shows the numbers in the symbol editor's Properties with a comma.
- behaviour-change: Delete on a page in the Pages list names on its card the devices left on no other schematic page, cables and PLCs among them, and marks those that stand in a cabinet. A tick deletes them too, and the card says which device stays because another still needs it. The tick starts off, and the devices then stay in the project as before.
- behaviour-change: Devices no longer says "not drawn" at a bus cable that a bus line on a page draws, and opening its row shows that page.
- behaviour-change: `page.delete` with `delete_devices` also removes the cables and PLCs that the pages leave without a drawing, and says which device stays because something still needs it. Before, cables and PLCs stayed without a word.
- behaviour-change: A potential changed in the Potentials list, with F2, in its table or by a table file is changed on every page it is defined on. So are its colour, size and circuit class typed in Properties. Before, only one of its definitions changed.
- behaviour-change: Renaming a potential that is defined in two places, with one of its wires selected, renames it at once. Before, a preview asked first.
- behaviour-change: A voltage emptied with Delete in the Potentials table, or in a table file, loses its AC or DC too. Before, it kept them.
- api-add: `navigator.delete` takes `delete_devices?:bool`, the tick on the card of a delete of pages.
- behaviour-change: A wire ended with P says of its interruption point what the Interruption point tool says, such as where its partner is or which name it got instead. It also says an error that the wire brings, or that it found no route.
- behaviour-change: A choice such as Named, which waits in the field for its value, is kept when you click elsewhere, as a typed text is, and the program says that it was not taken. It was lost without a word.
- behaviour-change: A link to a device in the station view or in a table also finds one of which only a contact is drawn, and a strip whose terminals are drawn without a segment of its own. It said that the device was not drawn on a page.
- behaviour-change: A symbol placed on a new page with its grid no longer gets the letter U where it has none. The program asks for a letter code, as on any page. The copy that Test on a page draws has the letter that the drawing shows. It always had U.
- behaviour-change: `parts.discard` on the drawing of a symbol also drops a text that is still in one of its fields. It was refused.
- behaviour-change: Add hole here… and Place cable glands on a panel page that shows no enclosure say to start with an enclosure. They said to open a panel page.
- behaviour-change: A paste, a duplicate and a placement select all they put on the page, texts, graphics and structure boxes too, so one drag moves them together. Insert macro selects what it put down. After a drag all that moved stays selected.
- behaviour-change: Cut and Duplicate are greyed for a page chosen in the page list. They were offered and then refused. Copy pages… in the menu of the page copies it.
- behaviour-change: Rename in the menu of a structure node or a report block opens the name of that row, also where several rows are marked.
- behaviour-change: The Delete key on a location or function opens the form that Delete in its menu opens, which asks what becomes of what uses it. It refused one that is in use, and showed a preview for one that nothing uses.
- behaviour-change: Deleting a potential's row in the Potentials list removes every definition of that potential in one undo step. Before, only one of its definitions was removed.
- behaviour-change: A refused or ambiguous table cell now shows its reason, the two readings of a number and Leave out directly on the Preview tab that comes to the front, instead of only behind it in the table's own tab.
- behaviour-change: Dropping an interruption point on a pin now also says any error its wire causes, and both routes put the partner's place before the wire's error so a long error does not cut it off.
- behaviour-change: Pasting a cut image a second time (or duplicating an image alone) now says that the image was not copied instead of failing with an empty-fragment error.
- behaviour-change: Pasting a cut onto another page shows only the tag changes on the ghost and on the preview card, without repeating each new interruption point's reference.
- behaviour-change: In Dutch, the Properties header now shows "Onderbrekingspunt" (and the localized kind word for other deviceless functions, an uncabled bus line, and a multi-stretch unnumbered wire) instead of English.
- behaviour-change: Messages and the package's Contents.txt name a cable's core as the wire list does, such as `-106W1 BU`. They wrote `-106W1/BU`, and the message after a paste wrote `-106W1:BU`. The warning of a ring that a core closes names that core. It named the two ends.
- behaviour-change: The potential overview and the Potentials table give the Type and Voltage of a potential behind a breaker, a contact or a sensor, as its Properties do. These cells were blank. A project's potential overview gains these values. No row comes or goes.
- behaviour-change: The rework list says "length missing" for a new cable without a length, and "from part" where the part gives its length. The cell was blank.
- behaviour-change: The cable list prints the two ends of a core that closes a ring. It called such a core spare.
- text-change: A Dutch project's lists write n.t.b. where the number of a part is not known yet. This holds for the cable list, device list, terminal strip overview, structure overview, valve terminal, actuator list, air consumption, network address list, bus cable list, assembly list, enclosure legend, parts list and order list. They wrote TBD.
- behaviour-change: A cable's shield drawn between the same two pins as another of its cores is a wire of its own. The wire list and the terminal diagram left one of the two out, and the check warned of a ring.
- bug-fix: A location or function renamed with its sign, such as `+FLE`, gets the name FLE. Its sign was doubled to `++FLE` on every page and list. This happened in the table and the tree of Project structure, in Properties and in a table file read back. A lower level may be typed with the levels above it, such as `+FLD+BOY`. A name with a second sign or the sign of another kind is refused. To put a doubled name right, type it again.
- behaviour-change: Enter in a cell of the Potentials table writes only what was typed in it. On a potential without a definition, Enter in an untouched cell made a definition of the name or type on show, or was refused. To define the potential with the text on show, type it.
- behaviour-change: Delete in a table cell that holds no value of its own no longer says that it set the value. It changed nothing then and still changes nothing.
- behaviour-change: `api_v1_bond.label` numbers the bonds as the potential overview does. With a drawn bond in the project, one number could name two bonds.
- behaviour-change: Two numbers of one maker are one part where they differ only in capitals, spaces, dashes, underscores, or a dot or slash beside a letter. A dot or slash between two digits is part of the number, so 2.5 is not 25 and 1/2 is not 12. New part, Keep in my parts, Goes with it and the imports follow this rule. New part set only capitals aside, and an import took TB 25 for TB 2.5. A part with a dot or slash between digits that an earlier version imported, and whose maker or number you changed since, is added again as a new part by the next import. A search still finds a number typed without its dots.
- behaviour-change: A new pin of a part gets the number one above the highest of its pins, as a strip's next terminal does. A box with pins 1, 2 and 5 goes on with 6, not 3. The symbol editor proposes 1, not the count of its points plus one, where no pin has a number.
- behaviour-change: After a connection point, the Pin tool proposes the number one above the highest pin. A 3 typed among pins 1, 2 and 5 is followed by 6. It was followed by 4 and then by a second 5.
- behaviour-change: A new symbol drawn while the Pin tool is chosen proposes a number in Designation, which stayed empty, and a connection point placed without one is numbered one above the highest pin, not by its place among the points.
- behaviour-change: A size typed with its unit, such as `35 mm`, is written with one unit at a part's front drawing. It read `35 mm mm`.
- behaviour-change: The search in Parts narrows the rows of an imported set, also a refused row by its number or description. It did nothing there.
- behaviour-change: A table of the window, and what Ctrl+C copies from it, writes the project's decimal mark. A Dutch project that sets no separator showed `1.5` where its pages print `1,5`.
- behaviour-change: A CSV's decimal mark goes with its preset. `ew` (also the files in a release's archive and the rework list), `excel-en` and `rfc4180` have a point in every project, `excel-nl` a comma. `ew export` of a comma project mixed both in one file.
- behaviour-change: Export list… and Export table… write a CSV file in the project's decimal mark. A comma project's file has `;` between the fields and `,` in the numbers, and a Dutch spreadsheet opens it as columns and numbers.
- behaviour-change: Import table… reads a file made with either decimal mark as unchanged where its numbers are the project's, also a file of an earlier version.
- behaviour-change: Properties and Find show a cross-section, a technical value, a number field and a part's quantity with the project's decimal mark, as the lists print it (`0,75 mm²`, `0,5 A`). They showed a point in a comma project.
- text-change: In a window that writes a decimal comma, a part's sheet in Parts shows its saved numbers with a comma, in its fields, technical data, tables and the room kept free. It showed a point. A list of sizes keeps the point.
- text-change: A sentence, a check finding and a Properties line that names a measure of the project, such as a pin's cross-section or a wire's length, writes it with the project's decimal mark in a window of any language. They showed a point beside a comma project's lists, or the window's mark over a project that writes the other.
- text-change: The page's tab, the page list and the choice of a grid name QElectroTech's grid with the project's decimal mark, as the status bar and Properties do.
- text-change: A company standard's cross-sections show with the window's decimal mark, and the project's Wire cross-sections form shows them with the project's. Both showed a point.
- text-change: The pages and lists of a project that writes a decimal comma print wire markers, technical data, duct and tube sizes, holes and cut allowances with a comma. They printed a point beside the lists' comma.
- text-change: The Pages table shows a page's type in words, as Properties and New page do, in the window's language. It showed `multi_line`.
- behaviour-change: The filter of the Pages list also finds a page by its badges and by its type in words. It found by folio and title alone.
- behaviour-change: A new project made in a window that writes a decimal comma writes a comma, from New project and from the company standard's Decimal separator. Both started at a point in every window.
- behaviour-change: In the Symbols shelf of Parts, a long symbol name ends with an ellipsis before the mark at the right instead of painting over it, and the whole name and description show under the pointer.
- text-change: In Dutch, the search hint in Parts is shortened so it fits in the list column at 1920×1080 without being cut.
- behaviour-change: Empty columns of the Terminal strips table start at the minimum column width and grow only to their headings or content, so later columns such as Bridge stay in view.
- behaviour-change: In Choose part at 2560×1440, columns such as Stored in take spare room from Description instead of staying fixed and cutting their text.
- behaviour-change: In Parts at 2560×1440, Connection points widens columns whose cell text, including drawn faces, would otherwise be cut.
- behaviour-change: In Parts at 2560×1440, the Accessory column uses the full sheet cell width and widens choice cells so Dutch labels such as per klemmenstrook fit whole.
- behaviour-change: In Drive a cylinder… at 2560×1440, the two columns use the pane's width instead of stopping at 480 px each, so long choices such as Actuator have room.
- behaviour-change: In a station view table at 2560×1440, columns such as Part and Channels take spare room from neighbours with shorter content.
- behaviour-change: The Custom rows… dialog grows to the preview dialog width at 2560×1440 instead of staying at the field-form width.
- behaviour-change: An EPLAN list imported again gives a device numbered by page its own letter (`-101K1` is K, it was X).
- behaviour-change: A PLC file letters a station or module numbered by page the same way (`-101A1` is A, it was K). One whose designation is only a place (`=A1+S1`) is named by its own name, it became `-S1`.
- behaviour-change: A PLC file just imported no longer reports drift on the names the import itself gave its stations and modules; drift is reported only for real differences.
- behaviour-change: A wire with a manually entered length can be edited again in Properties without resetting it first; its row menu offers Edit alongside Reset to computed.
- behaviour-change: In the Actuator table, the Function text column stops shrinking at a full default column width instead of being cut to one letter, and the table scrolls sideways for the rest.
- behaviour-change: Editing a field of the command palette's parameter form clears its previous error line, and the English font size field is labelled "Size (pt)" to match Dutch "Grootte (pt)".
- behaviour-change: Overlap lines of the Save question and rail snap refusals name an added part placed by itself with its part number (such as "-102F1's OWN-ADDED") instead of only its device's tag.
- text-change: New project titles its structure overview page "Structure overview" (Dutch: "Structuuroverzicht") to match the list name.
- behaviour-change: The Terminal form places its name field before How many so the cursor opens in the name field.
- text-change: Change symbol shows the symbol's name in the tool bar instead of its key or ID.
- text-change: An empty face too small for a cable gland says that the face is too small instead of referring to glands already on it.
- behaviour-change: A QElectroTech file imported again letters a label of several levels by its last level (`-K1-A` is A, it was K). A cable mark keeps the letter W.
- behaviour-change: A QElectroTech file imported again keeps the cables it made before. A cable mark labelled like `-A1-W5` now makes a cable too, and the wires it crosses become its cores.
- behaviour-change: An EPLAN connection list brings in the strip `1X1`, which it left out, and reads `-X1:5:a` as terminal `5:a` of strip `-X1`. A device list refuses a designation that is only a place, such as `=A1+S1`. The import says how many of the devices it brought in had a place in front of their tag.
- behaviour-change: A text of a symbol read from a DXF file takes the text style nearest its size. Every text took the normal style.
- behaviour-change: An instrument list, a PLC tag table and an exported list read back may have a title above their column names, as an EPLAN report already could. So may a parts list whose column map is saved.
- behaviour-change: An import of a table file says how many rows above the column names it did not read.
- behaviour-change: A finding about a table file names the line of the file, also below blank lines and cells with line breaks. This goes for an EPLAN report, an instrument list and an exported list read back.
- behaviour-change: A row of column names printed again further down a file is passed over in a parts list, an instrument list, a PLC tag table and an exported list. It became a part or a tag, or refused the file.
- behaviour-change: An EPLAN report, an instrument list, a PLC tag table and an exported list read back name the row and the column of each error cell of a spreadsheet, such as #N/A. The cell is not read.
- behaviour-change: An exported list read back keeps the project's value where a cell of the workbook holds an error. It was read as an empty cell.
- behaviour-change: A parts list from a workbook reads a line break a cell stores as `_x000D_` as a line break. It showed those characters.
- behaviour-change: An EPLAN report that lists a device or a terminal twice with other values gives a warning.
- text-change: Messages names the row of each finding of an EPLAN report imported with this version, such as "terminals.csv, row 5".
- behaviour-change: A report mapping no longer holds `header_row`. The mapped column names find the header row. A saved mapping with `header_row` still reads.
- text-change: An empty instrument list or PLC tag table is refused with "no header row found in the table".
- text-change: The guide's page of a check rule no longer has the row "Pack content".
- api-break: `rep.exchange_symbol` no longer takes `pin_map`. The connection points are matched as Change symbol… matches them. A script that passes it is refused.
- api-break: A headless UI script can no longer send `image.pick`, `box.grip` or `toast.undo`, which no button, key or menu offered. Choose an image with `image.file`, drag a box grip with the pointer and undo with `edit.undo`. `first_run.set` and `settings.set` no longer take `update_check`. An older settings file that holds it still opens.
- text-change: The Image tool's hint asks for an image file. It asked for an image from the project, which nothing in the window could choose.
- behaviour-change: Deleting the wire of a bond, or a device at one of its ends, now says that the bond is removed with it. The bond went without a word.
- behaviour-change: EW-CORE-032 also finds a cable that lacks a core of its part or has a core without the part's cross-section, and has a quick fix that gives the cable the cores of its part. Choosing the part a cable has already, in the part chooser or with `part.assign`, does the same; the chooser greyed it and the command did nothing. A part chosen again keeps the variant chosen.
- behaviour-change: A supply plate of your own that has a valve but no coil, dropped on a valve terminal, joins it as the supply. It took a valve position.
- behaviour-change: A potential or a supply named with a voltage above 60 V and a V alone, such as `230V` or `400V`, is a phase with alternating current. It was read as direct current, as `24V` and `48V` still are. A direct supply above 60 V is written `230VDC`, and the program names one so. In an older project a potential named `230V` is now taken as a phase, in the type it is offered, in What comes in here and by a placement.
