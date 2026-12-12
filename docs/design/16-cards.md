# User experience and user interface: cards and what they say

A chapter of [User experience and user interface](16-ux-ui.md), whose table says where each section lives. It is the
reference for what each card says before and after Apply, where its numbers come from, and how that is built.

---

A **card** shows what a command will do before Apply. It is the struct `Card` of
`crates/ew-viewmodel/src/properties/card.rs`: the kept preview (`PreviewState`: the `Preview` the session made of the
command, or its refusal, and the derived values it changes), the command (`PendingEdit::command`, one `AnyCommand`),
the number of its targets and of its changes, the reason it opened, and its kind (`CardOrigin`). One card is open at a
time. A Properties, Find, reorder, quick-fix or table card is drawn in its own pane; every other card is drawn in the
Preview tab. Apply (`preview.apply`) commits the kept preview when it is fresh and previews again when it is stale; a
toast, a pane's note or the page shown then says what it did.

**What every card shows alike.** The Preview tab's lists come from the card's own preview, for every kind
(`Frame::fetch_preview_lists`): the records it changes (`Session::preview_entities`), the tags and the
cross-reference texts before and after (`Session::derived_diff`), the wire numbers with their wires' ends
(`Session::preview_wire_ends`), the pages (`Preview::affected_pages`, each with the folio the card gives it,
`Session::preview_folios`) and the command's notices (keyed texts of its outcome). A card without a lead of its own
leads with the counts of these lists: "12 items · 3 tags · 2 cross-reference texts · 2 pages"
(`Whole::preview_summary`, worded when it is drawn). The tables below say what each card says besides them.

**The rule.** A statement of a card (its lead, its rows, the sentence after Apply) is made in the session from the
`Preview` of the command the card commits: from its difference (`Preview::diff`), its derived difference
(`DerivedDiff`) or its outcome, as numbers or a `Text` (a text key with its arguments), never a finished sentence. It
is never made from the command's parameters or by a second count. The shell words it where it is drawn, so an open
card follows a language switch, and the sentence after Apply is worded from the same value. A refused preview already crosses so ([04](04-architecture.md) §9.1, `PreviewRefusal`). Four kinds of statement
stay outside the rule by design:

- **A plan that is the command's parameters** says what it sends: Arrange and route, Route, the Route of a cabinet, a
  table import, and the pages a copy of pages copies.
- **What a command leaves out** is said from its parameters, because no difference holds it: the selected texts and
  boxes a move leaves on the page, the devices also drawn on pages a copy does not copy.
- **What was asked**: the targets of a Properties edit, a table gesture's cells, the symbols a move takes, a replace's hits.
- **What no preview of the card holds**: a refused macro's conflicts, the three-state classes of a re-import or a PLC
  import, and a question that changes nothing (the paste's versions).

The rule is the target. The tables say where each statement stands today. Their sources are:

- **Preview**: the card's own preview, or a function of it in the session.
- **Parameters**: the command's parameters, or the plan that makes them.
- **Shell**: a second computation in the shell.
- **Session**: a second computation in the session: a preview of the same command on a throwaway engine, or a reading
  of the project beside the preview.

## The cards

The `Arrange`, `Part` and `Cabinet` cards are the three variants of cabinet's own enum, `CabinetOrigin` (`Arrange`,
`Part` and `Route`, in `shell/cabinet/dialogs.rs`), held by `CardOrigin::Cabinet`. The `Macro` card is the one variant of
parts' own enum, `PartsCardOrigin` (in `shell/parts/dialogs.rs`), held by `CardOrigin::Parts`. The `PageCopy` card is the
one variant of pages' own enum, `PagesCardOrigin` (in `shell/pages/dialogs.rs`), held by `CardOrigin::Pages`.
The `Properties` card is the one variant of properties' own enum, `PropertiesCardOrigin` (in
`shell/properties/dialogs.rs`), held by `CardOrigin::Properties`.

| Card (`CardOrigin`) | Opened by | What it says | Where it comes from today | From the preview | Shape | The audit |
|---|---|---|---|---|---|---|
| `Properties` | An edit of a Properties row whose policy asks for a card: several targets, an identifier, a tag change, a bulk command (properties' `run_edit`) | Title "Preview of Set property"; line "3 devices · 3 changes, 1 tag, 2 cross-reference texts" (`properties::card_line`); the first 20 tag changes "-101K1 → -101K2". After Apply, for several targets: "Set function text on 3 devices.", then each notice of the command as a sentence, then for a rail's or a duct's fixing "The fixing holes of the rails and ducts followed: 12 holes now, 8 before." | Targets and their kind: parameters (the edit's targets). Changes: preview (`Preview::diff`). Tags, cross-reference texts: preview (`Session::derived_diff`). Toast: the targets and the row's label are parameters (properties' `commit_edit`); the notices are the committed outcome's; the fixing holes are session (`Session::carrier_fixing_holes`, read before and after the commit). | Already, but for two. The targets stay: they say what was asked. The fixing holes can: holes over the preview's candidate against the project. | Count (changes, tags, cross-reference texts; holes with the number before). The card's own numbers serve. | Not run, not named. |
| `Find` | Edit ▸ Replace all in the find pane (`find.replace_all`) | Title "Replace"; line "2 results on 2 records · 0 tags, 0 cross-reference texts"; the first 20 tag changes. After Apply, the pane's note "Replaced 2; run again to refresh"; a stale card's Apply searches again: "Preview updated: 1 fewer result". | Results: parameters (the hits a replace changes, `FindResults::changes`; the command is built from them). Records: preview, the distinct records its difference changes (`Frame::preview_replace`; the command has one entry per field, so a record whose two fields are replaced is one record, where the entries' targets once summed to two). Tags, cross-reference texts: preview. | Already. The results stay: they are the search the command is made of. | Count (records changed). | Not run: the count is made in the shell, and the shell's test of the card holds it. |
| `Reorder` | A drag in the Pages navigator, Alt+Up, Alt+Down (`pages.reorder`, `pages.move_up`, `pages.move_down`) | Title "Reorder pages"; line "106 → 104, 104 → 105 · 2 tags, 1 cross-reference text" (`properties::reorder_line`). After Apply: nothing said; the marks clear. | The folio changes: preview (the notices of `page.reorder`'s outcome), kept as the keyed texts they are (`CardOrigin::Reorder::notices`, `Frame::preview_reorder`) and worded where the card is drawn (`properties::reorder_line`), so an open card follows a language switch. Tags, cross-reference texts: preview. | Already; the notices kept as the keyed texts they are and worded when drawn. | Change (a folio before and after). | Not run, not named. |
| `QuickFix` | Fix of a finding in the Messages pane (`messages.fix`), Fix all of a group (`messages.fix_all`, one `check.fix_all`) | Title "Quick fix EW-POT-001"; line "4 changes, 1 tag" (`properties::fix_line`). Fix all, before its card where some fixes do not preview: "2 fixes are left out: what they change has changed since the check." After Fix all's Apply: "29 pins marked not used." (or "29 findings fixed."). After a single fix: the history entry's origin "quick fix EW-POT-001". | Changes, tags, cross-reference texts: preview. Fix all's counts: shell, one preview of each finding's fix alone (`Frame::act_messages_fix_all`); the toast counts those that previewed, not what the joined command fixes. | The single card already. Fix all's count stays: it counts the findings whose fix joins the command; from the preview it would take a check over the candidate. | Count (findings fixed). | A single fix run: records, derived values, the finding gone. Fix all named, not run. |
| `Bulk`, plain | `Frame::preview_host_card`: Renumber pages… (`pages.renumber`), Renumber devices… (`devices.renumber`), Draw ▸ Bond (`bond.create`), PLC addressing (`plc.preview`: re-address, convert, freeze), Import instrument list (`plc.instrument_list`), a valve terminal's overview and slots (`fluid.*`), a company standard's value that changes more than itself (`Whole::set_standard`), a frame's Columns and rows (`frame.set_grid`), `frame.adopt`, Delete in a navigator (`navigator.delete`) | Header "Preview: Renumber · as of rev 41"; the common summary and lists. After Freeze: "Froze 12 channel addresses of CPU1; spare channels keep their automatic addresses." After Re-address: "Re-addressed: 5 channel addresses moved." Others: nothing. | Summary: preview. Freeze's count: preview (the channel records of the difference, `Frame::plc_addressing_toast`); the configuration project's name: session (`Session::plc_config_projects`). Re-address's count: preview (the outcome's notices, one per channel whose address moves). | Already. | Count. | Renumber devices and Renumber pages run: records, derived values, folios. The others not run, not named. |
| `Bulk`, Move to page | Page ▸ Move to page… (`edit.move_to_page`), a PLC module moved to another page (`plc.module_move`), each through `Frame::move_card` | Summary "Moves 3 symbols to page 103 · 43 items: 18 connections, 12 symbols, 1 page"; Details "1 selected text or box stays on page 102", then the command's notices (each pair of interruption points that keeps a wire). After Apply: page 103 shows; nothing said. | Symbols and folio: parameters (the `reps` parameter; the target page's row). Whether the card opens, and its reason ("Wires to what stays behind become pairs of interruption points"): session, a first preview of the same command (`Frame::move_card`). The line on what stays: shell, from the selection's texts and boxes (`Whole::act_move_to_page`), a thing the command leaves out. What the items are made of: preview (`preview::records_made_of`). Lead and line are keyed texts (`CardOrigin::Bulk::lead`, `rows`), worded where the card is drawn. | The symbols could (the representations whose page the difference changes) but say what was asked: they stay. The reason can. The line on what stays stays. Both kept typed and worded when drawn. | Count with its subject (the page). | Not run, not named. |
| `Bulk`, Move layout | Move layout… of a layout space (`structure.move_layout`) | Summary "Moves layout +CAB1 and 4 devices to +CAB2"; Details "Sections moved: …", "Pages moved: …", "Structure boxes moved: …", "Devices moved: …". After Apply: nothing. | Preview: `move_layout_preview_details` in `shell/pages/structure.rs` reads the records it moves (`Session::preview_entities`) and every device whose location changes (`Session::preview_relocated_devices`), so the lead's count is the number of tags the Devices line names. The names of the space and the location: parameters. Keyed texts, worded where the card is drawn; a box with neither a label nor a page to name it by is not listed, never by its kind's identifier. | Already; kept typed and worded when drawn. | Count with its subject; Verdict list (what moved, by name). | Not run, not named. |
| `Bulk`, Update library | Update… of the Libraries navigator (`libraries.update`); an EPLAN set's update (`parts.import` with `update`), without the Details | The common summary; Details: each copy by its name, each change in it under the name ("a member: the value before → the value after"), each device drawn otherwise, "Affected devices: -102F1, -102F2". An item on this card is a library copy: the summary, the Changes list (one line per copy), the status bar's "waits for Apply" and the button count copies, and so does the sentence after Apply, in one word: "1 library item", "Update 1 library item…", "1 library item updated." (in Dutch "bibliotheekitem") | The copies and their changes: parameters (the held and the library documents compared, `Session::update_from_library`, `UpdatePlan::copies`). The devices drawn otherwise: session (a preview of the same `library.update` on a throwaway engine, `UpdatePlan::drawn`). The affected devices: session (where the copy is used, `UpdatePlan::device_tags`). The toast: preview, the library copies the difference changes (`ew_api::updated_copies` and `copies_updated`, functions of the `Preview`; `preview::item_count` and `item_entities` give the summary, the Changes list and the status bar the same copies, `preview::item_words` the summary its word, `Frame::libraries_update_toast` words the toast): the records under a copy and the documents the update brings along are not counted, and a count of none says "No library item needed updating." (it once counted every record of the difference, so a part drawn otherwise said "3 library items updated."). | Already for the toast. The drawn devices stay a second preview (one preview per card is not built, below). The copies' changes stay: the documents are the command's parameters. | Count (copies changed); Change (a member of a copy before and after: `CopyUpdate::summary`); Verdict (a device drawn otherwise: `DrawnChange`). `UpdatePlan` serves. | `UpdatePlan` run: devices, boxes, sockets, parts list, derived values, refusal. The toast's count run: the copies changed. The rows' words not. |
| `Table` | A gesture in a navigator's table: an edit, a paste of cells, a fill (`table.*`) | Title "Preview: paste 12 cells on 12 terminals · 2 invalid"; the common summary; each blocking cell with its reason. After Apply: "Set address on 12 channels." | Title and toast: parameters (the gesture's cells, rows and columns, `GestureText::title`, `Whole::commit_gesture`). Summary: preview. | Already for the summary; the title and the toast stay: they say what was asked. | Count. | Not run, not named. |
| `Macro` | Place of the Macros navigator (`macros.place`), a value set or a value typed (`macros.value_set`, `macros.value`) | The common summary when it previews; each variable's field; the conflicts: "The tag -K1 is printed by another device", "IP1 pairs with 2 existing interruption points", "The PLC address Q0.1 is taken", a prevent rule's finding. Refused: "The macro clashes with this project and cannot be inserted here (2 conflicts)", with the rule's code after it. After Apply: nothing. | Conflicts: session, a preview of the same `macro.insert` on a throwaway engine without the prevent hook (`Session::macro_conflicts`, typed `MacroConflict`), kept typed in the card (`MacroInsert::conflicts`) and worded where it is drawn (`MacroInsert::conflict_lines`), so an open card follows a language switch; a prevent finding is `MacroConflict::Refused`'s text by key, worded as a command's prevent refusal is (`prevented_words`). The lead's count: the same list. Summary: preview. | The conflicts stay a second preview by design: the card's own preview is refused while a prevent rule fires, and the list must still show. Kept typed and worded when drawn. | Verdict list. `MacroConflict` serves. | Not run, not named. |
| `Part` | The part dialog's choice of another cabinet for an enclosure's device (`Whole::enclosure_part_card`); nothing else opens it | "-UC1 becomes OWN-CAB-L"; each surface whose size changes, before and after; "Used by -UC1"; what then no longer lies inside its surface (the layout check's words); "What stands on each surface keeps its place measured from its datum: top left."; "OWN-CAB-S names no mounting plate: the plate there is stays, at its size."; the common summary. After Apply: nothing. | Sizes and what lies outside: session, a preview of the same `layout.enclosure.set_part` on a throwaway engine (`Session::enclosure_part_plan`); the card then previews it again. Datum and plate: parameters (the surfaces' corners and the new part). | Sizes and what lies outside stay a second preview (one preview per card is not built, below). Datum and plate stay. | Change (a surface's size); Verdict (what lies outside). `EnclosurePartPlan` serves. | Run: sizes, what lies outside. Datum and plate named. |
| `PasteVersions` | A paste whose fragment carries another version of a copy the project holds | Title "The pasted records use other part versions"; per copy "FX-MCB-1PN (Fixture): this project 1.1.0, pasted 1.0.0, a data change"; the choices Use the project's copy and Update the project's copy, each with its reason when disabled; the HUD names the copies. It previews nothing and has no Apply. | Parameters: the fragment's documents against the held copies (`Session::paste_versions`). | Stays: a question, not a change. | Change (a copy's version held and pasted). `VersionConflict` serves. | Not run: it changes nothing. |
| `PasteUpdate` | Update the project's copy on the paste choice (`paste.resolve`) | The common summary; the HUD "Apply the update in the card below; the paste follows". After Apply: "1 library item updated.", then the paste is on the pointer again. | Summary: preview. Toast: as Update library's, the copies the difference changes. | Already. | Count (copies changed). | Its plan (`Session::paste_update`) is an `UpdatePlan`, not run on its own. |
| `TableImport` | Import… of a navigator's table (`navigator.import_table`), Take the file's values (`preview.take_file`) | "Import strips.xlsx · 5 cells changed, 0 cells kept, 1 conflict: the project's value is kept, 0 cells refused, 0 unknown, 0 missing" (`TableImportCard::counts_line`, worded when drawn); per cell "-X1031:1 · Function text · "Valve" → "Valve 1" · Apply takes the file's value". After Apply: "Imported 5 changed cells from strips.xlsx." | Parameters: the file read against the project (`Session::table_import`); the cells it applies are the `fields.set_many` it builds. Apply commits the kept preview of that command (`Whole::apply_table_import_card`), as a bulk card does, and words a refusal as every command error is worded; a project changed since the read is refused ("import the file again") rather than previewed again, because the cells' values before are those of the read. | Stays: the reading is the command's parameters. | Count; Change (a cell before and after). `TableImport::counts` and `ImportCell` serve. | Not run, not named. |
| `Arrange` | Arrange and route (`layout.arrange`), a row ticked or unticked (`layout.arrange_tick`) | "Arrange and route: folio 102. 14 symbols move, 3 of them across the sheet; 9 wires are routed, 2 of them drawn by you. Nothing has changed yet."; "Now: …", "Then: …" (crossings, bends, straight runs, wires through texts, faults); a row per symbol ("6 steps right, 31 steps up"), per wire ("gets a new route"), per thing left as it is; the wires without a way. After Apply: "Arranged folio 102: 14 symbols moved, 9 wires routed." | Parameters: the planner's plan (`Session::arrange_plan`), whose `layout.apply` is what it sends (`Session::plan_params`); keyed texts made when the card opens (`arrange_card` in `shell/cabinet/arrange.rs`), worded where it is drawn. The toast from the same counts. | Stays: the plan is the parameters. Kept typed and worded when drawn. | Count with its subject; Change (the figures now and then); Verdict list (the rows). | Named, not run. |
| `Route` | Route over wires drawn by the person that are broken (`layout.route`), Route these too… of Route's toast | "Route: folio 101. 5 wires get a new route, 2 of them drawn by you and broken. Nothing has changed yet."; a row per wire without a way ("No way for 101.3: symbols are in its way."). After Apply: "Routed 5 wires on folio 101." | Parameters: `Session::route_plan`; keyed texts made when the card opens, worded where it is drawn; the page is its folio, which the toast words. | Stays: the plan is the parameters. | Count with its subject; Verdict list. | Named, not run. |
| `Cabinet` | Route on a panel page (`layout.route`), the card's tick and rows (`layout.route_card`) | "Route: cabinet +CAB. 41 wires get a way through the ducts; 3 are made on site. Nothing has changed yet."; groups Ducts (each duct's fill, "72 % · over 60 %"), Lengths ("1175 mm → 1240 mm"), Typed by hand, Made on site, Without a way, the stored ways Apply removes; the tick "Route every wire again". After Apply: "Routed 41 wires of +CAB." and "Removed 2 ways of wires +CAB no longer lays." | Parameters: the cabinet's plan (`Session::cabinet_route`, typed `CabinetRoute`), which is the `layout.route` it sends. The groups are worded when drawn (`CabinetCard::columns`); the lead is a keyed text, worded where the card is drawn. | Stays: the plan is the parameters. The lead kept typed. | Count with its subject; Change (a length before and after); Verdict list. `CabinetRoute` serves. | Not run, not named. |
| `Wires` | Renumber wires… (`wires.renumber`, its scope and its tick) | "3 of 11 numbers change, 8 stay · with them 3 rows of the wire list and 6 wire markers"; lines "V1.0 was released with these numbers: …" and, where the pages print the potentials' codes, a line that says so; the scope chooser and the tick; the wire numbers first, "102.3 → 102.2, from -102F1:2 to -102K1:A1". After Apply: nothing. | Lead: preview (`Session::renumber_wires_counts`; the wires in scope from the command, `RenumberWires::wires_in_scope`), kept as a keyed text and worded where the card is drawn. The two lines (keyed texts too): session (the released revisions, the numbering setting): facts of the project, not of the change. The list: preview. | Already; the lead kept typed and worded when drawn. | Count. `Session::renumber_wires_counts` serves. | Run: the numbers, the markers, the ends, the derived values. |
| `PageCopy` | Page ▸ Copy pages… (`pages.copy`) | "Copy 3 pages: 101, 102, 103"; Details, each a line: the devices also drawn on pages not copied, the frozen tags the copy clears, the interruption points that continue outside the copy, the texts that take the copy's name, the titles renamed, the bus devices, the nodes the copies keep. After Apply: "Copied 3 pages: 111, 112, 113." and "The copies of -A1 join no bus yet: …". | Lead: parameters (the pages asked for, by folio). Details: session, computed over the project and the fragment it builds (`Session::copy_pages`, `PageCopyPlan`), keyed texts made when the card opens, worded where it is drawn. Toast: preview for the new folios (`Whole::page_copy_toast`, `Session::preview_folios`), the plan for the bus devices. | The titles could (the new pages' titles in the candidate). The rest stays: it speaks of the originals, which the copy's records do not name, or of what is left out. | Verdict list; Change (a title before and after). `PageCopyPlan` serves. | Run: the devices drawn elsewhere, the titles. The rest named. |

## Previews the audit does not run

The audit names seven previews it does not run, and the PLC import's below. Arrange and route and Route are rows of the
table above.

| Preview | Where a person meets it | What it says | Where it comes from today | From the preview | Shape |
|---|---|---|---|---|---|
| A release's plan (`Session::release_plan`) | The command line only (`ew revision release`); the window has no card for it | The blockers of the gate, then what is released | Session: the gate's findings and the files it would write | Stays: it writes an archive and a tag outside the project's records. | — |
| Purge unused images (`Session::purge_preview`) | Tools ▸ Purge unused images…: a confirmation that lists the files | "These files are deleted and do not come back by undo.", the image files it removes, at most a fixed number, then "and 3 more" | Session: the saved project's files that no record names | Stays: the files are outside the records; the command removes exactly those listed. | — |
| The re-import of a QElectroTech file (`Session::plan_qet_reimport`) | Its card, a dialog (`Dialog::Start(StartDialog::Reimport)`) | "Re-import of plant.qet: 3 added, 2 changed in the source, 1 kept with your changes, 0 changed on both sides and kept, 0 removed in the source and kept, 40 unchanged."; a row per record and member, "-K1: here "…", in plant.qet "…"". After Apply: "Re-imported plant.qet." | Parameters: the rows classed against the earlier import; the commit is the plan's own candidate (`Session::apply_reimport`) | Stays: the classes compare three states, which no difference holds. | — |
| Arrange and route (`Session::arrange_plan`, `Session::route_plan`) | The `Arrange` and `Route` cards | See the table above | Parameters | Stays | — |
| The package (`Session::package_plan`) | Output ▸ Workshop ▸ Package…: its dialog | What each member of the package holds, or why not; what stands in its way | Session: the files it would write | Stays: no command, no record changes. | — |
| Save of a part of My parts (`Session::own_parts_save`) | Save in Parts: at once, or a question first (`Dialog::Parts(PartsDialog::SavePart)`) where the change alters what is drawn or connected | The question: "Nothing is saved yet: Save and change writes DL-2.5 to My parts; Cancel writes nothing." and "This project's copy of DL-2.5 changes with it.", the members that change, the devices, the parts list's rows, the devices drawn otherwise. After: "DL-2.5 is saved in My parts. This project has the change: -102F1 uses it." | Parameters: the sheets. Session: the project's side is an `UpdatePlan` from a preview on a throwaway engine; the devices of the toast are where the copy is used. The Save writes My parts before it commits; the commit runs the command afresh. | The project's side stays a second preview, as Update library's. The write to My parts stays: it is outside the project. | As Update library's. |
| Fix all's count | The toast after Fix all | "29 pins marked not used." | Shell: see `QuickFix` | See `QuickFix` | Count (findings fixed) |

## Other statements made before a command runs

| Statement | What it says | Where it comes from today | The audit |
|---|---|---|---|
| The part dialog's "what follows" (`Session::replace_plan`, `ReplacePlan`) | What moves on the layout and by how much, what leaves its rail, what the device is drawn as, the wires that take another size or colour, the parts list's rows, the values now and then | Session: a preview of the same command on a throwaway engine; the choice then commits the command afresh | Run |
| Save of a part only in this project (`Session::part_edit_plan`, `PartEditPlan`) | The question as above where the change alters what is drawn or connected; after: "-102F1 uses it." | Session, as the part dialog's; the devices where the copy is used | Run |
| The paste tool's label (`window::paste_counts`) | "3 symbols, 2 wires, 1 item" | Before its first preview: parameters (the fragment's records, `ParsedFragment::counts`); after it: preview. The pattern of the rule: a function of the `Preview`. | Run; the label before its first preview named |
| The PLC import's preview (`PlcDialog::PlcImport`) | Tabs "Changed (5)", "Conflicts (2)", "Removed (1)", "Parking (3)", a row per field with both values and its choice | Parameters: the file merged against the last exchange (`PlcImport::plan`), worded when it opens; Apply commits afresh. Stays: three states. | Named, not run |

## The shapes

The statements fall into three shapes. The shapes are words of this document, not types: each has its homes in the
code, named below. A card's lead is counts with a subject (a page, a cabinet, a layout), worded by the card's own text
key.

- **Count**: how many of one kind of thing the change touches. Its members: what is counted (a kind of record, a kind of
  derived value, or a noun of the command such as a channel address) and the number; for a measure before and after,
  the number before too. Taken by every card's common summary, `Properties`, `Find`, `QuickFix`, the plain bulk cards'
  toasts, Move to page, Move layout, Update library's and the paste update's toast, `Table`, `TableImport`, the leads
  of `Arrange`, `Route`, `Cabinet`, `Wires` and `PageCopy`, and Fix all. Its homes: the lengths of `DerivedDiff`,
  `window::paste_counts`, `Session::renumber_wires_counts`, the shell's `preview::counted`.
- **Change**: one named thing, its value before and after. Its members: the thing's name (a tag, a folio, a wire number,
  or a keyed text such as a surface's word), the value before and the value after. Taken by the tag, cross-reference
  and wire-number lists of every card, `Reorder`, Update library's member changes, `Part`'s sizes, `PasteVersions`,
  `TableImport`'s cells, `Arrange`'s figures, `Cabinet`'s lengths, `PageCopy`'s titles. Its homes:
  `DerivedChange`, `CopyUpdate::summary`, `EnclosurePartPlan::sizes`, `VersionConflict`, `ImportCell`.
- **Verdict**: one named thing and what happens to it, or why not. Its members: the thing's name and the verdict as a
  keyed text with its arguments. Taken by Move layout's lines, Update library's devices drawn otherwise, `Macro`'s
  conflicts, `Part`'s surfaces left outside, the rows of `Arrange`, `Route` and `Cabinet`, `PageCopy`'s details, the
  command's notices. Its homes: the outcome's notices (`Text`), `MacroConflict`, `DrawnChange`.

## The build

The rule is built in two steps.

- **Counts come from the preview** (built). The numbers a card states are read by functions of the session from the
  card's own preview; the shell words them. The two statements that were wrong (Update library's sentence and the
  `Find` card's records) are mended in the rows above.
- **Statements are worded when drawn** (built). What a card kept as a finished sentence (a lead, a row, a conflict)
  is a `Text` (`strings::keyed`, `strings::counted`) or the session's typed value (a macro's `MacroConflict`, a part
  card's `CmdError` refusal), and the shell or the window words it where it is drawn, so an open card follows a
  language switch. A name (a tag, a folio, a part number) is an argument of its text. No member of a `CardOrigin` is a
  `String` that holds a sentence, and the words under a card (a column heading, an invalid cell's reason, a row's
  label, a changed member's value, a text-slots placeholder) are keyed too; what is left as a `String` is a name or a
  person's own text. A command's error is worded by one path: it is made a text of keys (`command_error_text`, which
  a toast, a `PreviewRefusal`, `api_refusal` and a table cell's reason all word through `rejected_words`), never by its
  `Display`. A person never reads a place in a command's parameters ("Records, item 73"): an invalid parameter is
  named by the field it sets (its label, or a member of the parameters humanised, "Title"), and a place in a list by
  the reason alone; the machine's form of the error (`ew apply`, the scripts, the log) keeps the pointer.
  A `Text` has no `Display` and equals no string (`Text::english()` names the English the command line
  prints), so the window cannot word a statement by formatting it; the draw and `describe` call the same accessor
  where one exists (`column_words`, `reason`, `conflict_lines`, `preview_summary`, `PreviewNotice::words`) and
  otherwise the one renderer `strings::render` on the same member. Every kind follows a language switch, the Properties card too: the sheet's key holds the
  language (`SheetKey::language`), so a switch fetches the sheet again with the same records, and the grid's card and
  an open edit, which the row's key, its path and the typed text identify, stay.

**Considered and not built: one preview per card.** The plans made on a throwaway engine (`UpdatePlan`,
`EnclosurePartPlan`, `PartEditPlan`, `ReplacePlan`) would be made from the card's own preview, and the dialogs would
commit the preview they kept. A person sees nothing of it; a preview kept in a dialog needs a check that it is still
fresh, which the dialogs do not have, a new way to fail.

## The audit

`crates/ew-api/tests/it/previews_hold.rs` takes each statement it runs as data, runs the command, and compares the
statement with the difference between the project before and after. It runs the part dialog's "what follows", the Save
of a part only in this project, Update library's plan, Renumber wires, Renumber devices, Renumber pages, a paste's
label, the Fix of a finding, the copy of pages and another cabinet for an enclosure, and the count of Update library's
sentence. It names the seven previews above that it does not run, and the PLC import's. It
neither runs nor names `Properties`, `Reorder`, the plain bulk cards but the two renumberings, Move to page, Move
layout, `Table`, `Macro`'s conflicts, `TableImport` and `Cabinet`. It compares functions of the session and the
preview's difference only: a count made in the shell (Fix all's count, `Find`'s records) is out of its reach and is
held by the shell's own tests. A statement that becomes a
function of the card's preview in the session can be compared; the list of statements the audit cannot compare gets
shorter and never longer.
