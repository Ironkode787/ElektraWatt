# Symbols, parts and macros: bringing parts in from files

A chapter of [Symbols, parts and macros](07-symbols-parts-macros.md), whose table says where each section lives.

---

### 3.6 Imports into libraries

All importers are pure functions from bytes to `ew-schema` records (FR-IMP-001). **In the window an import is a
door into Parts** (§5.9), not a place of its own: Import… on the Parts screen takes a file and goes on by what it
is, and File ▸ Import… goes on to it for a file of parts. What a file brings stands in the Parts list as a set,
unsaved, each row with what it is to what he has (new, changed, the same, refused with its reason) and with what it
lacks; Save writes the set into My parts (§3.1), and a project takes a part when a device uses it.

| Source | Door | Mapping | Rules |
|---|---|---|---|
| A table of parts, CSV or XLSX | Import… in Parts | the column map: each column of the file to a declared field of a part (§2.5), chosen by the field's word; saved per source and read again for that source's next table | dedupe on (manufacturer, normalised part number); every row new, changed, the same, duplicate or refused with its line (FR-PRT-016) |
| EPLAN parts, EDZ (7-Zip or ZIP) or parts XML | Import… in Parts | `*.part.xml`: `P_ARTICLE_PARTNR`, `_MANUFACTURER`, `_ORDERNR`, `_TYPENR`, `_DESCR1/2` (`de_DE@…;en_US@…;` → `MlText`, FR-I18N-008); `<functiontemplate>` pins (`connectionDesignation`, `connectiondescription`, `terminalNr`, `functiondefinition`) → the pins and what the part is drawn as, through the `functiondefcategory/group/id` mapping table (a part without templates: the functions of its schematic macro; a tube or a fitting by its product group, [14](14-eplan-dxf-step.md) §5.2.1); sizes; free properties; `partsmanagement` with variants and accessory lists (FR-IMP-025/027/028) | the **terms notice** before the first EDZ import of a session (FR-IMP-026); `.ema` geometry never reproduced; `.e3d` ignored; its PDF, PNG and JPEG files come as the parts' documents, kept only in a library; source file hash and import date recorded |
| An outline drawing, DXF | Import outline… on the open part's front | the drawing's lines and the boundaries of its filled areas as the part's front outline, in millimetres (FR-IMP-035) | replaces the part's outline; Remove takes it out; an Import report under the outline's line says what was left out; the same reader as the command line's |
| A symbol file: a QElectroTech element, an EPLAN symbol file, a DXF block | Import… in Parts, on the Symbols shelf | a drawing with its import report; connection points snap to the connection grid (FR-IMP-034) | an EPLAN drawing is saved only once its review is acknowledged |
| QET project elements | the QElectroTech project import | `.elmt` definitions embedded in a `.qet` become symbols in the project's "QET import" library, on their native grid with source element name and UUID (FR-SYM-018, FR-IMP-008) | never leaves the project unless the user makes his own from it; keeps QET's element-origin anchor so imported xrefs equal QET's; the library's `library_id` is the project ID and its key `qet-import` ([05](05-project-format-and-persistence.md) §13.2) |
| A QET element collection | `ew lib import qet-elements <library> <dir>` | the `.elmt` files below a folder become symbols and function definitions of a writable library, `meta.licence = LicenseRef-QET-elements`, the flag `foreign_terms`, the source path in `meta.sources`, the folder's `ELEMENTS.LICENSE` named by its SHA-256 (FR-SYM-029) | QET's terms allow use in diagrams freely and redistribution under CC-BY 3.0 with a no-ML-training clause ([oss-landscape](../research/oss-landscape.md) §2.6). They are incompatible with EW's CC-BY-SA-4.0 packs, so such items are never bundled, never merged into an EW pack and never used for model training (NFR-LIC-06) |
| `symbol-map.csv` | the QElectroTech project import | QET element UUID or path → EW symbol key and CP map; generalises the pneumatic table of FR-IMP-018 | used by the symbol exchange (FR-SYM-022) |
| BMEcat 2005, ETIM xChange | specified, not built | product identification, ETIM or ECLASS feature blocks, order and price details (element names to verify against the specification) | FR-PRT-020 |

**Part documents in libraries.** A part holds its documents in `Part.documents` (title, `DocumentKind`, and either a content-addressed file `AssetRef` or a web address starting with `http://` or `https://` that names a host and carries no user or password) and remembers files taken from a maker's archive in `Part.as_read.documents`. Document files stay in the library under `assets/<sha256>.pdf|png|jpg` (64 MiB limit for PDF, 16 MiB for PNG and JPEG, checked by content through `ew_schema::sniff`), while a project copy keeps only the reference. `Registry::write_with_files` validates files and web addresses before locking, writes files before the shards and `library.json`, copies missing referenced files from any installed library when a part travels via `Registry::write`, and drops a file after commit once no record line in that library mentions its hash; because `Part.as_read.documents` keeps the hash of a file taken from a maker's archive on the part line, a document removed from an imported part stays on disk until the part itself is deleted. `Registry::document` checks the manifest hash, file bytes and sniffed content on every read, falling back to the next installed library when an earlier one cannot be read. Read-only libraries refuse writes.

**The table's columns are the declared fields.** A column of a table goes to a field of §2.5's declaration: every
field that is one value (the identity, a size, how it mounts, a kind's own data, a named technical value) and, by a
name he gives, any other technical value or free property. The window offers the fields by their words under their
groups; a field that is the same datum in several kinds (Width, Height, Depth) is offered once and goes to the field
of that word the row's kind has. A column no field keeps is not imported, and the mapping says so beside it. **A
filled cell the row's part does not hold is said, never dropped.** A table made for several kinds of part has cells
that are empty by nature, and an empty cell is no cell; a filled one whose field the row's kind has not (a PLC column
on a part that is no PLC part, a depth on a wire, a cable's cores on a device) or that another column of the row
fills as well comes in without it, and the row says so in What was read and in the import's report (EW-IMP-004, a
warning): the column as the file names it, the value as typed, and why. Where several columns go to one field the
later one wins and is the only one typed, so a cell that is left out can never refuse its row, and columns that give
one value lose nothing and say nothing. Only the window's reader has this to say:
it types the cells into a sheet; the command line's reader takes the plain members, which every kind has, and refuses
a map that names another, and an EPLAN parts file has no cells. The
session hands the importer its columns with each one's kind of value, so the importer holds no list of a part's
members. What a table cannot say (a part's pins and what it is drawn as, its clamps per pin, its holes) is entered
on the part's sheet, and the set's dot says which parts still lack it; or it is taken from a part like it: a column
mapped to **Like** names a part by its number, whoever makes it, and a new row starts as that part and takes its own
columns over it; where several makers have the number, the row is refused, names them, and asks for the maker before
the number.
A row over a held part lays its values over it and leaves its pieces and pins as they are, by the window and by the
command line alike ([14](14-eplan-dxf-step.md) §5.2.3 rule 10).

**The table reader** is `ew-import-catalog`: the column map (`member ← header`, saved as TOML per source key), a
CSV reader (UTF-8 with or without a BOM, comma or semicolon, RFC 4180 quoting), an own bounded
XLSX reader (rows, header and separator as [14](14-eplan-dxf-step.md) §5.4), and rows into part copies with item IDs `v5(lineage(catalog, library), parts|<maker key>|<pn_norm>)`,
deduplicated on manufacturer and normalised part number, so reading the same table again changes its parts in
place. 0.5.0 made those IDs from the number without its dots and slashes: where the ID of a number holds such a part
of another number, the name and `meta.key` end in `|`. Manufacturers resolve through the libraries' master list (every tier's, the starter parts' "Generic"
included) by the one function that also gives a part saved on its sheet, or kept, its maker
(`ew_import_catalog::maker_in`): the library's own record of that key or name, else a copy of the record another
library has, else a new one; so a maker is one item of My parts whichever way it came in, and where an earlier version
left two records of one name, the first is the maker and the parts under both are found as his. In a table an alias is
read too, an alias reported EW-IMP-007, an unknown name EW-IMP-005, "A / B" split into two flagged candidates,
unmapped columns EW-IMP-004. A map's member is a declared field by its path (`Member::Field`), a description per
language, a technical value, a free property or Like; the reader reads the identity's plain members itself, and in
the window hands each row's texts to the session, which types them into the sheet of the part the row lays over (My
parts' part of that maker and number, else the part Like names, else a new part of its kind), so a text is read and
refused as the sheet reads it. A column without a saved map is pre-filled with the field its header names by the
field's word in any shipped language or by its member's name, whatever the window's language ("Maker" and
"Fabrikant" both name the maker): the fields' words are the one table of names. A word that a released version wrote
otherwise, of a field, of its group or of a choice, keeps that name as its text's `.was`, so that a table or a script
from then reads as before. A field whose
data sheets have another common word for it ("Weight" for Mass, "Packaging unit" for Order increment) declares that
word too (`PartField::sheet_words`): it names the field in a header, and the field's label says it under the pointer
("On a data sheet also: Weight"); the field keeps the trade's word, not one maker's. A map is refused when it is made if
it names a field no part has, or one a part has that no column fills, as a value shown and derived
(`mech.rail_offset`). A map read from its file, saved before such a field was refused, is read without that field: its
column is not imported, and a toast in the window or a warning on the command line says what was left out. A value of
a part held already that its sheet does not let a person change is refused at its row as staying as it is, never as a
field the sheet lacks. The command line's reader takes the plain members only. **Export as a table…** in Parts writes
the selected parts with the same columns, so a table exported and read back unchanged brings every row as the same
(§5.9).

**The command line** reads the same sources into a library or a project: `ew lib import parts` and `ew import
edz|parts-xml --library` write a library and refuse changed content under a held version unless `--bump`, taking a
stale lock over only with `--take-over`; `ew import parts --map` embeds a table's parts in a project with
project-local manufacturer copies; `ew import edz --project` previews the update of a project's part copy from a
file (14 §5.2). The tables of a project's bootstrap have their own `parts.csv` with columns of their own
([14](14-interop.md)); a table with exactly those headers is read by that reader in the window too.

**EDZ and parts XML** are read by `ew-import-eplan` into part drafts and placed by `ew-import-catalog`'s one placer
(the dedupe on manufacturer and `pn_norm`); the pins, descriptions, sizes, free properties and provenance are read,
accessories and further variants kept beside the part, the documents kept with it, the drilling positions reported
(14 §5.2).

**The EDZ terms notice reads, in substance:**
- files from the EPLAN Data Portal may be subject to terms that restrict their use to EPLAN products;
- EW imports only factual part data from files the user obtained;
- the user is responsible for complying with those terms.

The notice is shown once per session and logged in the import report. The network sandbox job asserts that an EDZ
import opens no connection (NFR-PRIV-01).

**Import dates are command parameters.** The UI fills `as_of` with today's date. This keeps commands deterministic
and replayable, and entities carry no writer timestamps (ARCH §7.3).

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
  headed by how many files were read. What was read says why a file was not read and, in counts, how many files were
  read and not read, how many parts they hold and how many of those repeat one read before. Each line about a file or
  a row names its file, with its folder where two files have one name, the findings left out of each file's report
  too; a file of another kind (a table, an outline, a symbol file) is said to be imported on its own, because each
  asks its own questions (14 §5.2). Save says that the parts are saved, from how many files.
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
