# Reports, forms and page output: forms, placeholders, frames and text styles

A chapter of [Reports, forms and page output](09-reports-forms-output.md), whose table says where each section lives.
The form records and what they print: `FormDef` with its cells and data area (§2.5), the placeholders a cell binds
(§2.6), the starter frames and title blocks (§2.7), and the text styles and fonts (§2.8). A frame and its title block
changed by a person are [the frame chapter](09-frames.md)'s; the report blocks and rows that fill a form are
[report blocks, rows, forms and pagination](09-reports-forms.md)'s.

---

### 2.5 `FormDef`

A form is the library item kind `form`: the struct `FormDef` of `crates/ew-schema/src/library/form.rs` with its frame grid,
cells (`FormCell`, with its `Overflow` policy), data area (`DataArea`, one `RowTemplate` per row kind in
`RowTemplates`) and page-to-sheet transform (`SheetTransform`), each member with what it holds; its stored form is the
generated schema (`schemas/0.1/form.schema.json`). What the code does not say: the page-to-sheet transform is for
QET-compatible frames only (FR-PAG-029), and absent means scale 1; the graphics are rules, boxes, drop shadows
(REF-105) and pictures (FR-SYM-025); the data area is a report form's only; the continuation is EPLAN's "next form"
(FR-REP-032); the `meta` holds the key, the licence (CC-BY-SA-4.0 with the exception), sources and status
([03](03-domain-model.md) §7); no overflow policy clips silently (FR-REP-039).

**The frame grid** (`FrameGrid`) is the frame's columns and rows, which its rulers print (FR-PAG-014; what they mean
is [06](06-schematic-editor.md) §2.4 and §5.1). Per axis it holds the count, the step (a rational step in nm), how the
axis is counted (`counting`: `numbers` or `letters`; the columns' default `numbers`, the rows' `letters`), the index of
its first label (`start_index`, default 0: the number 0, or the letter A) and whether letters skip I and O
(`skip_io`), and, for a frame brought in with labels of its own, explicit `labels`; for both axes the header bands'
thickness and whether the rulers are drawn (the member `ew.frame.show_grid`, default drawn). `counting` on both axes,
`start_index` on the rows and `skip_io` on the columns are additive members: an older build prints a frame that sets
them with numbered columns from their start and lettered rows from A. The grid also fixes the frame's size: the
drawing area is the header band plus the columns' and rows' steps, and the title block stands below it, as wide as
the frame (`ew_scene::forms::FrameGeometry`).

**A title block is a table.** Its cells tile its rectangle, and its lines are the cells' edges where two cells meet,
each drawn once as a line of its `graphics`; its outline is the frame's. The starter title blocks and the ones the
QElectroTech import makes are such tables. Its other graphics (a picture of its own) stand apart from its cells. A
cell's value is a placeholder (§2.6), a picture's place is a cell's rectangle, and a cell's text is its label.

The transform is stored as an integer scale in parts per 10⁹ plus an nm offset (the QET frame: 986 282 578 ppb,
offset (9.79, 9.79) mm), so every writer applies it with the integer arithmetic of §4.3 rule 4 instead of a float
`Affine`.

**Cell text**. A labelled cell prints its label, one space and the value;
v0 has no tab stops. `ShrinkToFit` reduces the style size down to `min_cap_height`, measured as printed through the
page-to-sheet transform (§2.8); text that still does not fit is drawn at that size and overflows the cell, and the
form finding `Overflow` reports it, because clipping is forbidden. `Ellipsis` cuts the text, appends "…" and reports
it; in a form whose other cells shrink to fit, it first shrinks as they do, down to the smallest `min_cap_height`
among them, and cuts only what still does not fit there, its lines kept, so the text never leaves its cell; a cell
whose value includes `{project.notice}` wraps to as many lines as its height holds, and only that cell may close
wrapped line pitch down to 1 em when needed so the block lies inside the cell. The
cells the job fills (the name on the drawings, the job and drawing numbers, the customer, the end user, the shop's
name and notice) take it in the shipped title blocks (since A4 1.2.0, A3 1.1.0; notice style `titleblock.notice` without
a fixed line cap since A4 1.4.0, A3 1.3.0) and the cover (1.2.0, keeping `text.normal` for its notice); a project that holds
an older copy prints with that copy, and its notice cell takes the lines of its height too. `ew` names each cut text after its count of texts too long for their cells. `Error`
draws the text unshrunk and reports it. `FitWidth` (`"fit_width"`) is QElectroTech's `hadjust`, which a
QElectroTech title block's cells take ([14](14-interop.md) §4.10): its lines are never wrapped, and a text wider
than the cell is scaled down whole (its size and, with a pixel, its pixel) until its widest
line fits, without a floor, and placed in the cell's height scaled by the same share about its middle. Its height
counts only where the face's own line pitch, and not the text, makes the block taller than the cell: for a block of
more than one line and no more lines than the cell's `ew.cell.max_lines` whose box (the first line's ascent to the
last line's descent) crosses the cell's top or bottom, the lines close up first, the size unchanged, until the box
lies inside, never to less than 1 em apart; a block that still does not fit 1 em apart is scaled down whole, size and
pitch together. Either way it is placed in the whole cell. A text of more lines than that is drawn at its size and
not reported, as QElectroTech draws it. An older build keeps the value as unknown and draws the text as `Error`
does. Cell text is inset 2 QET px (0.529 mm) from the left and right
edges, or by the cell's own `ew.cell.inset` extra member in nm (0 to 10 mm; a QElectroTech title block's cells
have 0, [14](14-interop.md) §4.10), and middle alignment centres the cap height. A cell's `ew.cell.pixel` extra member
(nm, 1 nm to 10 mm; another value is none) lays its text out as a screen of that pixel does: every glyph's advance,
its kerning included, is rounded to a whole number of pixels (halves up) and each line is as long as their sum; a
QElectroTech title block's cells have one QET px, as QElectroTech prints them. Every output draws the glyphs where
the display list puts them, so nothing else changes; an older build ignores the member. A cell with no room at all (inset width ≤ 0, or shrinking that
reaches size 0) draws nothing and reports the finding of its own policy (`ShrinkLimit`, `Truncated` or `Error`); v0
has no separate finding kind for it. An asset cell draws the image of its `AssetRef`, fitted by the
recorded intrinsic size, or filling the inset area when the size is unknown ([05](05-project-format-and-persistence.md)
§13.3); a logo cell too small for its insets draws no image and reports an `Error` finding that carries the
placeholder text.

**`form_type`** (the placeholder set a form accepts, FR-REP-034) is not typed; placeholder validity is checked against `kind`
and, for a report form, the report kind of the block that uses it; a file that carries `form_type` keeps it in
`extra`.

**The house report form**, the starter A4 list layout: table x 16.31–277.27 mm, header and data rows 6.52 mm, header
fill #C0C0C0, grid 0.183 mm, text style `text.normal` 8.88 pt, **23 data rows per page**. The TOC form's columns are
Folio number 16.31–79.73, Title 79.73–214.90, Location (+) 214.90–277.27.

Shipped forms are CC-BY-SA-4.0 with the design exception (ADR-0024). Form copies embedded in projects, and every
PDF or table produced with them, are not subject to EW's copyleft (NFR-LIC-09).

### 2.6 Placeholders

A placeholder is `{scope.path | filter …}`. Unknown paths are a form load error; paths invalid for the form type
are rejected (FR-REP-034).

**Unresolved placeholders render empty**. At lowering, a placeholder that yields no value
renders as empty text, and the form finding `Binding` names the cell and the placeholder. This covers a valid path
without a value (`{revision.current.checker.name}` while no checker is set) and anything that escaped
the load check: an unknown scope or path, a computed `{= …}` cell before the formula engine exists, or a malformed
template. The raw `{…}` text is never printed; a form that wants a visible fallback writes `| default("—")`, which
counts as a value. An unsupported filter passes the value through unfiltered and is reported. `{{` and `}}` print
literal braces. The rule covers every unresolvable placeholder (unbound, unresolved, unknown scope, computed) and a malformed template draws nothing; the raw placeholder text is never drawn.

| Scope | Examples | Valid in |
|---|---|---|
| `project` | `{project.description}`, `{project.reference}`, `{project.drawing_id}`, `{project.object}`, `{project.document_title}` (the cover subtitle, "Sample conveyor" on the sample), `{project.created \| date}`, `{project.edited \| date}`, `{project.supply \| supply}`, `{project.control_voltage}`, `{project.consumption}`; `{project.logo}`, the logo asset reference of the basic project's company data, which a cell draws as the image and prints no text for, and `{project.notice}`, the notice text of the same company data ([07](07-symbols-parts-macros.md) §2.8) | all |
| `party.<role>` | `{party.customer.name}`, `{party.end_user.address.city}` (personal data, §7 pitfall 14) | all |
| `revision` | `{revision.current.label}`, `{revision.current.state}`, `{revision.current.author.name}`, `{revision.current.checker.name}`, `{revision.current.date \| date}` (the current revision: below the table; while it names no author, `{revision.current.author.name}` prints the project's designer, the party of the role author) | frame, title block, cover |
| `page` | `{page.folio}`, `{page.prev}`, `{page.next}`, `{page.title}` ("Supply 400 V AC" on the sample's 101), `{page.description}` (override or project description, §2.7), `{page.function}` (`=P01`), `{page.location}` (`+CAB`), `{page.scale}` ("1:5" on the sample's 902, FR-PAG-023), `{page.document_kind}` (`&EFS`, FR-PAG-028), `{page.last_changed_in}` ([15](15-checks-revisions-collaboration.md) §5.6) | frame, title block |
| `project.prop`, `page.prop` | `{project.prop.<key>}`, `{page.prop.<key>}`: a field of the project's own, its project value or the page's value (§2.10); a key the project does not define for that scope is unresolved | frame, title block, cover |
| `doc` | `{doc.page_index}`, `{doc.page_count}` (position in and length of `page_order`) | frame, title block |
| `block`, `group` | `{block.title}`, `{block.page_index}`, `{block.page_count}`, `{block.as_of}`, `{group.key}`, `{group.strip.tag}`, `{group.cable.part}` | report |
| `row` | `{row.<column key>}` | report data area |
| `profile` | colour rows (voltage, function, colour name, code), size rows | cover, embedded |
| `export` | `{export.date \| date}`, `{export.status_mark}`, `{ew.version}` (the root `ew` holds only `ew.version`) | all |

**Stored company and frame members.** No new record kind and no
schema change ([05](05-project-format-and-persistence.md) §10.3); the shapes are in [03](03-domain-model.md) §5.1.
`{project.notice}` reads `Project.extra["ew.company"].notice`, the provisional member that `project.company.set`
writes. The frame defaults are `settings.extra.frames` = `{default?, per_page_type: [{page_type, form}]}`, written by
`project.settings.set` (member `frames`) with the entries sorted by page type and `per_page_type` always present (`[]` when empty). The rule
for a page's frame is the one of §2.7: `Page.form`, else the entry of its page type, else `default`. A form or an entry
that names a copy the project does not hold falls through to the next rule, identically in the cell grid and in the page
output (`ew_derive::frame_form_of`). A page without its own form takes the frame defaults
in the page output (`PageFrameOf`), as in the cell grid.

**The logo.** `{project.logo}` reads the reference stored by
`project.company.set` ([17](17-extensibility.md) §2.1): `Project.extra["ew.company"].logo` is
`{sha256, format, size}` (the bare `"sha256:…"` form of an older file is read), and the bytes are an asset of the
project's asset store ([05](05-project-format-and-persistence.md) §13.3), at most 512 KiB (`MAX_LOGO_BYTES`). A title
block's logo cell takes the image by that reference, and the display list places it (so the wizard's preview shows the
logo on the sample's cover). SVG logos are drawn as vector paths by the CPU renderer, the PDF writer, the SVG writer and the viewer (the export job resolves them before any writer runs); PNG is drawn on the CPU path; the SVG writer embeds PNG and JPEG; JPEG on the CPU path and rasters in the PDF are not built; an SVG is
drawn only after `svg_hazard`'s checks ([threat model](../security/threat-model.md) TM-18), in usvg's drawn subset ([05](05-project-format-and-persistence.md)
§13.3). A raster logo (PNG, JPEG) prints rasterised, an SVG as vectors. An image that an export cannot draw (a missing
asset, or one the sniff refuses) is reported as `PageFinding::Image` in the export's findings, never dropped silently
.

**The current revision** is the project's open revision; without one, its newest released revision. Withdrawn
revisions and the `Withdrawn` records that point to them are ignored, and among several candidates of the same state
the newest date wins, a revision without a date counting as the newest.

Filters: `date` (project format, FR-PRJ-023), `supply` (structured supply → "1 x 230 VAC + N + PE, 50 Hz", D-18),
`qty(unit, decimals)`, `tag(full | displayed)`, `ml(lang)` or `ml(stacked: [nl-NL, en-GB], sep: " / ")`
(FR-I18N-004), `range` (§3.6), `upper`, `default("—")`. Computed cells use a pure rhai formula (`{= …}`) through
tracked reads only (FR-EXT-011).

### 2.7 Frames and title blocks

- **Frame forms** carry the columns and rows (§2.5; the starter A4 frame's 17 columns numbered from 0 and rows A–H,
  FR-PAG-015), variants with and without columns and rows that share one title block (FR-PAG-017), and the ISO 5457
  frames A4–A0 (FR-PAG-016). Assignment: project default, page-type default, page override (FR-PAG-018; the stored
  shape and the fall-through rule are in §2.6). Title, contents and divider pages and all generated pages use the
  frame without columns and rows. The starter frames for drawn pages, for the cover and for dividers, contents and
  lists name one title block, so a change of it shows on every page until a frame is given a block of its own (§3.9).
- **Title-block cells are bindings** (FR-REP-033, FR-REP-037). The starter title block, the QElectroTech-compatible
  one, binds: the large cell → `page.title` ("Supply 400 V AC" on the sample's 101); "Project:" →
  `project.reference`; "Description:" → `page.description`; "Drawing:" → `project.drawing_id`; "Revision:" →
  `revision.current.label`; the `=` and `+` cells → `page.function`, `page.location`; the party cell → one party role
  (below); "Object:" → `project.object`; "Checked:", "Author:" → revision checker and author; "Creation:", "Saved:" →
  `project.created`, `project.edited`; "Page:", "Prev:", "Next:" → page order; the logo and notice → `project.logo`
  and `project.notice`, the company data of the basic project (§2.6). Every labelled cell prints label, one space and
  value (§2.5). It has **no scale cell**: it is QElectroTech's default block in its cells and their order, with one
  column wider: the column of End user, Object, Checked and Author is 55 mm (QElectroTech's 27.5 mm and 27.5 mm of the
  title band, whose title, Project and Description cells are as much narrower; A4 1.3.0, A3 1.2.0), so an end user or
  a name on the drawings of 35 characters prints whole with its label, at about 1.7 mm cap height in English and
  1.5 mm in Dutch. Prev and Next print "Vor.:" and "Volg.:" in Dutch (A4 1.3.1, A3 1.2.1), so that a folio such as
  950.12 fits their 13.76 mm cells. FR-REP-037's scale cell binds `page.scale` in a block that has one; a person gives a cell that
  value in its Shows (§3.9).
- **Project properties name their rows as these cells**: Saved and Author (in Dutch Opgeslagen, Getekend), and each
  row's explanation names the cell that prints it. The job's rows carry New project's words instead ([07](07-concepts.md)
  §2.8): Job number, Drawing number and Name on the drawings (Opdrachtnummer, Tekeningnummer, Naam op de tekeningen)
  for the cells Project, Drawing and Object, which keep their printed labels; their explanations and Title block
  fields… ("Prints in the cell …") name the cell. `project.document_title` prints on the cover frame only, which its row
  says. The Checker row does not feed "Checked:": that cell is the sign-off and prints the checker who approves the
  current revision, empty until then.
- **The starter cover** (`ew.frame.qet-a4-landscape-cover`, version 1.2.0): the name on the drawings large across the
  top (`project.object`), the subtitle, the project data box at the left (customer, description, drawing number, job
  number, end user and address, supply, dates, engineer) and in its right half one centred column: the company's
  logo (`project.logo`), the company's name under it (`party.panel_builder.name`, which the company standard's
  Company step sets) and its notice (`project.notice`, style `text.normal`, wrapped to as many lines as its cell holds). A long name shrinks in its cell. A
  project or a company standard made with an older copy of the cover keeps that copy, embedded as every form is, and
  prints its right half empty: the shipped forms are embedded when a project or a standard is made and are no item of
  a library, so Libraries offers no update of them. A company standard the wizard makes, and every new project from the
  program's own frames, holds this one; a project made from a company standard takes the standard's copy.
- **`page.description`** resolves to `Page.description_override` if set, else `project.description` ("Conveyor drive
  with a pneumatic clamp" on the sample). An override raises the info finding EW-CORE-023 naming the page
  (FR-REP-036, D-06). `Page.title` is the per-page page description and TOC title (FR-PAG-010); it is not an override.
- **"Saved"** binds the model's edited date (day precision, merged by maximum; FR-PRJ-029), never a file time.
  Release exports take dates from the release context ([05](05-project-format-and-persistence.md) §14.1).
- **"Revision"** prints the latest revision record. While V1.1 is open, draft exports print "V1.1" and the status
  mark (FR-OUT-021); after release every page prints the released label (FR-REV-003).
- **Party cells bind roles** (FR-PRJ-003, D-30): the starter block's cell is "End user:" and binds the end-user
  role; a shop whose drawings name the customer there gives the cell the text "Customer:" and the value Customer ▸
  Name (§3.9).
- **A value the program does not know** (an order number, the customer's own sheet number) is a field of the
  project's own (§2.10): a cell shows it as it shows the program's values.
- **ISO 7200 coverage.** The starter block is QElectroTech's, not ISO 7200. The ISO 5457 frames (FR-PAG-016) carry an
  ISO 7200 title block whose mandatory fields bind as follows (FR-REP-050; field list per
  [standards](../research/standards.md) §12.2):

  | ISO 7200 field | Binding |
  |---|---|
  | Legal owner | party role panel builder / legal owner (FR-PRJ-003) |
  | Identification number | `project.drawing_id` |
  | Revision index | `revision.current.label` |
  | Date of issue | release context date, else `revision.current.date` |
  | Segment/sheet number, number of sheets | `page.folio`; `doc.page_count` |
  | Title, supplementary title | `page.description`; `page.title` |
  | Creator, approval person | revision author, revision checker |
  | Document type | `page.document_kind` (FR-PAG-028) |
  | Document status | `revision.current.state` plus the status mark (FR-OUT-021) |

### 2.8 Text styles and fonts

- Form cells reference **text styles held as model data** (FR-SYM-013). The built-in styles (`text.normal` 8.88 pt,
  `data.small` 6.66 pt, `pin` 5.92 pt, `xref.device` 5.18 pt …) are `crates/ew-text/src/style.rs`'s table.

- **Project text styles** ([ADR-0032](../adr/0032-per-project-text-styles.md)): the styles are project data in `ProjectSettings.text_styles`, overrides of the built-in table (`ew_schema::BUILTIN_TEXT_STYLES`, from which `ew_text::builtin()` is built). The effective table (the built-in rows with the overrides applied, then the keys only the project adds) is `ew-derive`'s memoised `text_styles` query; the scene, the forms, the report tables and the exports, EW-CORE-061 and EW-CORE-063 all read it, and only callers with no project use `ew_text::builtin()`. New projects write `cp.small` and `marker` at 7 px.
- **Fonts** are resolved from the project's font set: the bundled default family, optional osifont, and a bundled
  symbol fallback (§7, pitfall 8). Tahoma is never bundled or embedded (FR-IMP-020). Noto Sans is the
  default while ADR-0028 is Proposed; the forms and the expected PDFs and PNGs are built with it.
- **The symbol fallback** (ADR-0028 amendment 1): Noto Sans Math Regular 3.000 (OFL-1.1)
  draws the characters the style's face lacks, for Latin, Greek and Cyrillic text only; a text line drawn with two
  faces is a group of glyph runs, one per face (§4.3 rule 5). Export reports only the characters no bundled face
  drew (FR-OUT-027, EW-CORE-066).
- **The project's typeface** (§4.8): one font file of the user's, held in the project, prints every text of
  the Standard typeface. System fonts are not used (NFR-REL-11 requires a project to export without them).
- **Font versions are pinned** by the derivation profile (ADR-0028 recommendation 6): an EW release that updates a
  bundled font ships it as a new version, so line breaks and shrink-to-fit results of reopened projects do not
  shift.
- Styles bound to slot kinds make every tag print at one height (D-29). The minimum printed-height rule
  (FR-CHK-023, EW-CORE-061: printed cap height, minimum 1.2 mm) evaluates text at the sheet scale, including
  the page-to-sheet transform, and the print dialog repeats it for scale-to-fit jobs (D-31).
