<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Unreleased changes

The changes since the last release, 0.5.5, one line each, and nowhere else: a change that a user, a script or a
reader of the format can see writes its line here, in the commit that makes it. A line starts with its kind:
`api-add`, `api-break`, `behaviour-change`, `dependency`, `format-removed`, `format-variant` or `text-change`; a fix is
a `behaviour-change`. `cargo xtask api-guard` reads the `format-variant` and `format-removed` lines.

When a release branch is cut, `docs/release-notes/<X.Y.Z>.md` is written from these lines, with its summary
(`## In short`, at most 30 one-line bullets for a draughtsman: docs/release/README.md, section 3), and the lines go
from this file on both branches. From then on a fix to a candidate writes its line in `<X.Y.Z>.md`, and every other
change here.

- `behaviour-change`: Import… in Parts shows every file it reads in the file dialog: Excel and CSV tables, DXF outlines, EPLAN parts files and symbol files. It showed CSV files only.
- `behaviour-change`: The right-click menu of a front page no longer offers Wire colours and sizes…. The command is in Output ▸ Lists.
- `text-change`: The project's field Document title is now named Subtitle (Dutch "Ondertitel"), because it is the second line on the cover.
- `text-change`: The box of the drawing number on New project says "Leave empty to use the job number" (Dutch "Laat leeg voor het opdrachtnummer") instead of "as the job number".
- `text-change`: The box of the end user on New project says "Leave empty to use the customer" (Dutch "Laat leeg voor de klant") instead of "as the customer".
- `behaviour-change`: A toolbar button that stands alone in its place, such as New symbol, takes a click over its whole height. It took one on the middle part only.
- `behaviour-change`: A wire to a device set Not fitted, and a core of a cable set Not fitted, is not laid. The wire list keeps its row and says "not laid", or "not connected" for a core of a fitted cable. No list cuts it, orders its wire, ferrules or markers, or routes it. After you set the device back, use Route again. Check project does not say that a device fed through it has lost its feed, so draw that wire past it. It says nothing about such a wire's size or about its cable.
- `behaviour-change`: The rework list has a Pull row for each wire that is not laid any more and an Add row when it is laid again. A release made with 0.5.5 or earlier gives no Pull row for a device that was Not fitted then.
- `behaviour-change`: The plug of a bus line at a device that is not fitted is counted with the line's cable. A line whose cable is not fitted has no plugs, in the bus cable list and the bus overview too, and the overview says that the cable is not fitted. Check project (EW-BUS-004) still checks termination on the drawn bus, so draw a terminated line past a cable that is not fitted.
- `behaviour-change`: A bus line's row in the rework list names the plugs that come off with it, as Add names those that go on. A plug at a device that is not fitted comes off where the line has no cable of its own.
- `behaviour-change`: A panel page and its DXF draw a device that is not fitted as a thin ghost with long dashes, its tag in brackets. The schematic page shows no mark.
- `text-change`: A wire that is not laid says which device is not fitted, as in "-F2 not fitted" under Length from and "not made: -F2 is not fitted" in Properties. The wire list's first page says not to make such a wire, and the hint of a device's status says that its wires are not laid.
- `api-add`: The PLC card list has the columns Not fitted and TBD, so that a module's counts add up to its channels. The column `length_source` of `api_v1_wire` can be `not laid`.
- `behaviour-change`: A cable core without a cross-section is now named where it matters. The check (EW-POT-024) warns when such a core is behind a protective device of more than 8.5 A and opens the cable's part, or the choice of one. The consumables and the order list count its ends in a row "no ferrule chosen, core without a cross-section". Parts lists the cable part under Incomplete, unless it is a bus cable, and the package for the workshop names it at the wire list. The check now also reads a cross-section typed on the core's wire.
- `behaviour-change`: every action and submenu row of the ElektraWatt menu now shows an icon (switches keep their check and show no icon), and entries of the same menu no longer share an icon.
- `behaviour-change`: every entry of the ElektraWatt menu that does something or opens a submenu now has an icon.
- format-variant: part documents and as_read.documents: a part's documents (`title`, `kind`, and either a content-addressed `file` or a `url`) and the documents read from a maker's file (`name`, `sha256`), optional and absent when empty; an older project or library opens unchanged, and an older build keeps them in `extra`.
- `behaviour-change`: Importing an EDZ now brings each part its PDF, PNG and JPEG files as documents, saved with the part in a library. A document a person removed stays out when the file is read again. A project takes no document file, and the update says so.
- `text-change`: Leaving an unsaved parts import says "The imported parts are not saved yet." (Dutch "De geïmporteerde artikelen zijn nog niet opgeslagen.") instead of "from the file".
- `behaviour-change`: Import… in Parts takes several files at once. The EPLAN parts files come into one set, and What was read names the file of each line that is about one.
- `behaviour-change`: A parts table has a column Datasheet (web address), which sets the address of a part's datasheet. Export writes it back.
- `behaviour-change`: The parts of an EDZ with several parts each have a row of their own in What was read. Notes of one part no longer stand on the row of another.
- `behaviour-change`: What was read in Parts says first what was not read or not taken, then what a person may want to know, then the rest. What many rows say alike stands there once, with how many parts and the first five of them.
- `api-add`: the action `parts.import` takes `paths`, several files chosen at once.
- `dependency`: `zbus` 5.13.2 becomes 5.19.2 and `zvariant` 5.15.1 becomes 5.15.2, on Linux alone. They mend three advisories (RUSTSEC-2026-0724, -0740 and -0741): a message on the bus could end the connection of the screen reader and the print dialog, or use up memory. The waiver for the first is gone, and so is the known limit of 0.5.5 for it.
- `behaviour-change`: The two cards in the company standard that show how a contact refers to its coil have one height. Their pictures are readable in the dark theme.
- `behaviour-change`: A revision can have any word as its label, such as Draft, beside a label such as V1.0. This holds in the company standard, in Title block fields… and in Properties. Labels such as V1.0 must still go up, and the next label proposed after Draft is V1.0. In a git repository the tag of a label with spaces has underscores, as its archive has. The revision overview lists the revisions by date, and two of one day in the order they were released.
- `behaviour-change`: The notice in the title block takes as many lines as fit its cell. The company standard has a new field Text height (mm) under the notice, and Text styles… has the style Title block notice. When a notice is still too long, the company standard and the project say so, and the company standard says when the cell makes the notice smaller than asked.
- `behaviour-change`: A device that gets another part, or another contact block in place of one added to it, keeps each drawn contact's kind: an NC stays an NC and an NO an NO, and a main pole stays a main pole. A contact keeps its numbers where the new part has them.
- `behaviour-change`: What follows, the question of Save and the Update card name the contacts on the pages that the part does not have, and the message after the step says it again. Such a contact keeps its symbol and its pin names.
- `behaviour-change`: A part with no free contact of the same kind for a wired contact is greyed out, with the pins, also where it takes an added block's place.
- `behaviour-change`: Where a script or a change of several devices gives such a part all the same, the wired contact keeps its wire and its pins. The message names them, also for a contact that no page draws.
- `behaviour-change`: A maker's file read again, or Update them…, does not turn an NC contact into an NO one. A contact of the other kind comes in beside it, or takes its place where nothing is on it.
- `behaviour-change`: A contact that is neither drawn nor wired goes when the part no longer has it, and a contact that the new part has in addition is free to place, also when a part without any gets its contacts in Parts or from a maker's file.
- `behaviour-change`: Remove part and Type not known yet leave each contact its numbers.
- `behaviour-change`: Check project (EW-CORE-045) also names a contact on the pages that its part does not have, with its pins, where the numbers of contacts fit and so said nothing.
- `behaviour-change`: A contact block that got another part has a row Take off and connect again in the rework list for each wire on its contacts.
- `behaviour-change`: A device on a plate or in a door keeps its middle where it is when its part is chosen, removed, replaced or gets another size. It kept its lower left corner, so a lamp jumped by half its size. A terminal strip keeps its start.
- `behaviour-change`: The rework list no longer says that a device moved when it only gained or lost its part, and it no longer leaves out a Check length row for such a device that did move.
- `text-change`: The rework list and the device labels give a device without a width on a rail by its centre ("centre at 100 mm"), as the assembly list does. A terminal strip of unknown length is given by its start in all three ("starts 100 mm from its left end").
- `behaviour-change`: A wire that you delete after a release and draw again between the same two connection points on the same page gets its number of that release back, also a number you typed. A number of the last release is never given to another wire. You can still type it, and Renumber wires… can still give it. A wire of a revision released with 0.5.5 or older gets a new number when you draw it again.
- `behaviour-change`: Two pins that change places in Parts no longer put a wire, a tube, a bus cable, a closed port or a device in a port on the rework list when nothing moved. Two pin names that you exchange on the device itself, or a first part or an added block that prints other pin numbers, give a Move end row for each wire there.
- format-variant: revision release.wires: the numbered wires of a release (ID, page, stored number and two ends), optional and last; an older project opens unchanged.
- `behaviour-change`: Where Save in Parts finds nothing to save on an already saved part, the sheet is no longer marked changed.
- `behaviour-change`: A part holds documents. The sheet in Parts has a Documents group with Add files…, Add web address and files dropped on the sheet; the part's card and the dialog where a part is chosen list them.
- `behaviour-change`: A part's PDF or picture is read in the program, beside the sheet in Parts and over the window elsewhere. Open in another program hands a copy to the system.
- `api-add`: the actions `parts.document_add`, `part.document_open`, `document.close`, `document.page`, `document.zoom` and `document.external`.
