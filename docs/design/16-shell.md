# User experience and user interface: the shell and the main window

A chapter of [User experience and user interface](16-ux-ui.md), whose table says where each section lives.

---

## 1. Position in the architecture

The UI is a client of the `Session` facade (`ew-api`). It reads view-models computed from queries on the current
`World` and writes only by `Session::execute`, `preview` and `commit` (ARCH §1.2 principle 3, §5.1).

| Layer | Crate | Owns | Must not |
|---|---|---|---|
| Panel models | `ew-viewmodel` | navigator trees, table rows with edit→command mapping, property-grid rows with provenance, message, history and job lists, the selection model, the action registry view | depend on egui, wgpu or winit; keep model data of its own |
| Widgets and interaction | `ew-ui` | egui widgets, egui_tiles docking, 2D and 3D canvas hosts, the tool host, palette, keymaps, theme tokens, UI string loading | write the model other than through `Session` |
| Shell | `elektrawatt` (bin) | eframe app, the app menu drawn by `ew-ui` on Windows and Linux (§3.2, ADR-0031), rfd file dialogs, arboard clipboard, crash handler, OS file drops, opening help in the browser | — |

```mermaid
sequenceDiagram
  participant OS as winit events
  participant UI as ew-ui frame
  participant VM as ew-viewmodel
  participant S as Session
  participant J as Job pool
  OS->>UI: input
  UI->>UI: route to text field, dialog, tool, panel or keymap (§4.2)
  UI->>S: execute(cmd) or preview(cmd)
  S-->>UI: Rev n+1, change feed {touched keys, pages}
  S->>J: bulk previews, export, offline checks
  J-->>UI: results tagged with their Rev
  UI->>VM: models for visible panels only
  VM->>S: queries on World (memo hits)
  VM-->>UI: rows stamped with Rev
  UI->>OS: paint (egui + ew-render2d / ew-render3d callbacks)
```

**Rules.**
1. **Commands and view actions are distinct.** Model changes are `Command`s with undo. View actions (zoom, open a
   panel, follow an xref, select, highlight) never touch the model and never enter the history (06 §3.9).
2. **Visible-only evaluation.** View-models are computed only for panels painted this frame. A hidden tab keeps its
   revision stamp and recomputes when shown.
3. **The UI thread never waits.** Work that can exceed 100 ms runs as a job (NFR-PERF-19). egui repaints only on
   input, job progress (at most 10 Hz) or a change feed event, so an idle EW uses no CPU, which matters on RDP.
4. **Toolkit isolation.** View-model types are plain Rust, so a later chrome can replace `ew-ui` (FR-UI-037).
5. **Debug endpoints only in test builds** (egui inspection, `egui_mcp`; ARCH §9, §13).

**Ownership.** This document owns the shell, docking, workspaces, navigator and table infrastructure, the property
grid, palette, keymaps, history, notifications, onboarding, accessibility, theming, localisation, help and the
usability protocol. Content owners: canvas tools and the canvas shortcut table [06](06-schematic-editor.md) §4, §6;
symbol, part and macro browsers and the library manager [07](07-symbols-parts-macros.md) §5; potential navigator,
strip editor and cable table [08](08-connections-terminals-cables.md) §9; report blocks panel and export dialog
[09](09-reports-forms-output.md) §5; PLC navigator and grid [10](10-plc-and-bus.md) §6; fluid
[11](11-fluid-power.md) §7; layout and 3D canvas [12](12-panel-layout.md) §12; manufacturing and the wiring viewer
[13](13-manufacturing-outputs.md) §12; import wizard and migration report [14](14-interop.md) §13; lock, recovery
and external-change touchpoints [05](05-project-format-and-persistence.md) §16.

**Non-goals** (ARCH §16, VIS §4): no multi-row Office ribbon and no contextual tabs (the single-row, task-ordered command bar of [16a](16a-design-language.md) §5.2 is not one, [ADR-0031](../adr/0031-design-language-and-task-ordered-command-bar.md)); no free-form native undocking (second monitors use egui viewports);
no own UI toolkit; no telemetry, so usability evidence comes only from moderated sessions and pilot logs
(NFR-PRIV-02); no bundled AI assistant; no interactive guided tours in v1 (tutorials are documentation plus
sample projects).

---

## 2. Concepts and data

### 2.1 View-model contract

A panel's rows reflect one revision of the model; a navigator's expand state lives in the view state, not in its
rows.

- Rows are keyed by entity ID, never by position, so a commit that reorders rows keeps selection and focus.
- A table evaluates its cells lazily, for the visible row range only.
- An edit (its targets, its field and its value) is compiled by the view-model into exactly one
  `Command` (FR-UI-008, FR-UI-009); `ew-ui` never builds commands itself. Headless tests of this mapping run
  without egui (ARCH §13).

The contract is built in two layers. Below the shell, `ew_api::output` has the **field catalogue** (`field_catalogue(kind)`, one `FieldNode` per schema node from one walker over `ew_schema::kind_schema`) and the **property sheet** (`Session::property_sheet`: a header, one section per record kind that every selected record reaches, and its rows, the struct `PropRow` of `crates/ew-api/src/output/properties.rs`, each member with what it holds; a row's value is one value, `Varies` with up to eight texts, or `Absent`). A row's edit target is its **edit route** (`EditRoute`, `crates/ew-api/src/output/fields.rs`), which names the one command an edit compiles to: `fields.set` over the section's targets, `project.settings.set`, or a layout row's own command; or the row is read-only, with its reason. No other command is ever built by the grid, and a route whose command is `HumanOnly` is read-only whatever the tables say. `Session::parse_field_input`, `field_choices`, `command_meta` and `resolve_reference` serve the editors, the exposure check and `select.set`. In `ew-viewmodel` the panel model turns a sheet into rows, the edit buffer, the preview card and the toast (what a card says: §2.7), and compiles every edit into exactly one command, as above.

### 2.2 Provenance

Every value the UI shows carries a `Provenance`, the enum of `crates/ew-api/src/output/properties.rs`; each variant
carries its chip text. Its variants map onto the kinds of the [domain model](03-domain-model.md) §1.1: `Authored` is
stored on the record (A); `Inherited` is authored elsewhere, a project or company scheme or a profile ("from colour
profile …", "project description"); `Derived` is computed (D, Class I); `Overridden` is an authored value hiding a
derived one (a CDP); `Frozen` is a deliberate override of a rule's value (F: `TagSpec.frozen`, `NumberSpec::Frozen`,
`AddrSpec::Manual`); `Library` comes from a library copy (L; the chip shows only the item and its version);
`Generated` is report-page content, read-only; `Varies` differs over the targets. A derived value's chip is the short
form of `ew query --explain` (FR-EXT-005); for wire properties it names the winning level of the seven-level chain of
[03](03-domain-model.md) §9.5. Committed values (C: routes, lengths, released snapshots) and Class II results have no
grid rows, so they have no provenance of their own: specified; not built. The derived tag's row shows the product designation, which is what Freeze writes.

### 2.3 Selection

The selection is the struct `Selection` of `crates/ew-viewmodel/src/tools/mod.rs`: the selected entities in
selection order without duplicates, the primary one and a generation counted up by every change, each an
`EntityRef` (`crates/ew-dl/src/link.rs`), a record's ID. The selection is a set of entity references, not of screen
objects, so it can span pages and windows. It is
session state: each undo entry stores it (ARCH §5.3) and the per-user `view.json` (§2.5) keeps the last one for
restore. A highlight is a
separate named set (up to four at once, §10.3), so highlighting 24VDC-1 does not disturb the selection.

### 2.4 Action registry

Menus, toolbar, palette, keymaps, context menus, F1 and the generated command catalogue (NFR-DOC-06) are all
built from one registry, so a menu entry, its shortcut and its palette entry cannot disagree.

The registry is the table of `ActionMeta` in `crates/ew-viewmodel/src/actions.rs`, one entry per action; its
members, each with what it holds, are the struct's, and the action map (`cargo xtask gen-maps`) lists every action from
it. A model command's action has the command's name as its ID (`numbering.renumber`), a view action its own
(`view.fit_page`); its category is the menu the palette groups it under.

For a model command, name, parameter schema, cost, undoability and the language-neutral aliases (retired names,
such as `symbol.place` for `device.place`) come from its `CommandMeta` ([17](17-extensibility.md) §2.1, FR-EXT-015), shared with the
CLI, rhai, MCP and plugins; `ActionMeta` adds only what the GUI needs. An enable check that fails carries its reason
as a text ("needs a selected device", "project is read-only"), shown in the palette and in tooltips.

The toolkit-neutral part of the registry (ID, kind, category, default chords as text, the enable check with its
reason) and the shell model that every action is
dispatched on live in `ew-viewmodel`; `ew-ui` binds keys and paints menus, palette and toolbar from it. The same
dispatch serves the headless mode `elektrawatt --headless --script`, so CI and agents can drive every action without
a display.

### 2.5 Settings and view state

| Data | Location | Format | Notes |
|---|---|---|---|
| User settings: UI language, theme, scale, minimum font size, reduce motion, keymap preset, first-run answers, update-check opt-in, recent projects, default basic project, user display name | OS configuration directory, `elektrawatt/settings.toml` | TOML with `version` | Unknown keys preserved; an unreadable file yields defaults, a `.bad-<n>` copy and a banner (FR-UI-049) |
| Keymap | `elektrawatt/keymap.toml` beside `settings.toml`, over the preset the `keymap` setting names | TOML (§4.4) | Import and export (FR-UI-013). A refused file is copied to `keymap.toml.bad-<n>` once: a copy that already holds the same bytes is named instead of a new one, and the banner reads "The keymap file was refused: it is not valid TOML. The EW preset applies; the file was kept as keymap.toml.bad-1." |
| Workspaces | `elektrawatt/workspaces/<name>.json` | JSON `ew.workspace/1`: a toolkit-neutral tree of panes, tab groups and splits with integer shares, members sorted, no floating point, so a layout saved twice is the same bytes; `ew-ui` converts it to and from egui_tiles (the serialised egui_tiles tree keeps its tiles in a hash map and would tie a user file to one toolkit) | FR-UI-002 |
| Per-project view state: open tabs, viewport per page, jump history (last 50), last selection, navigator expansion and filters, table column layouts, active workspace, highlight sets | `<name>.ew/.ew/u-<hash>/view.json`, `<hash>` from `user@host` ([05](05-project-format-and-persistence.md) §1) | JSON | git-ignored; per user, so users of a shared folder do not overwrite each other; never project data (FR-UI-033) |
| Policy (MSI deployments; as specified for 1.0) | registry policy keys | — | update check off (NFR-PRIV-03) |

Opening a project, changing the viewport and saving therefore changes no tracked file (FR-UI-033).

The jump history is **per
tab and is not persisted**: at most 50 entries back, a jump clears the forward list, closing a tab drops its history
(the "jump history (last 50)" of the table above is therefore not stored in `view.json`). Open tabs and the viewport
per page are kept in memory for the session of the open project and outside `ew.workspace/1`; writing them to
`view.json` (`ew.view/1`, with a `Store` accessor for the per-user state directory) is not built.

The tabs and their history are in `ShellModel`'s
canvas area, in memory for the open project. **A tab holds the identity of its page**, not its folio and not
a bare UUID: the type `PageId` wraps the page's destination (`Destination::Page(uuid)`, the identity that the xref
engine and the link targets already use), its field is private, and `ew-viewmodel` takes no `uuid` dependency for it.
**The page-content cache** keeps one `Arc<CanvasPage>` per page and is keyed by (epoch, revision), the epoch
being the number of the opened project in the shell's life, so a project closed and opened again never reads the old
entries. At the end of each dispatch it keeps every page a tab shows plus the 8 most recently shown other pages and
drops the rest; a revision change empties it. Two tabs on one page share an entry, and Back, Forward and a tab switch to
a cached page make no `Session` call (NFR-PERF-20). Each tab remembers the viewport of at most 64 pages it has shown.

### 2.6 Workspaces

A workspace is a named dock layout with its panels and canvas kinds. Users save their own (FR-UI-002); EW ships:

| Workspace | Left dock | Centre | Right | Bottom | Release |
|---|---|---|---|---|---|
| Schematic | pages, devices, strips, cables, potentials, IPs, structure, PLC | page tabs | property grid | messages, find, wire list, history, jobs | MVP |
| PLC | PLC navigator, bus navigator | page tabs (203–206) | property grid | PLC grid, exchange results | 1.0 ([10](10-plc-and-bus.md) §6) |
| Fluid | fluid navigator, devices | fluid pages | property grid | tube table, medium table | 1.0 ([11](11-fluid-power.md) §7) |
| Panel 3D | layout navigator, unplaced devices | 3D canvas, panel pages | property grid | thermal | 1.0 ([12](12-panel-layout.md) §12.3) |
| Manufacturing | label sets, machine profiles, orders | 3D or plate view | property grid | wire table, pre-flight findings | 1.0 ([13](13-manufacturing-outputs.md) §12) |

The shipped workspaces are files the program does not write: View ▸ Workspaces lists them first
(named in the UI language), then the saved ones; a shipped workspace without a file has its built-in layout
(`Layout::built_in`), a saved file of its name replaces it, and Reset layout goes back to the active shipped
workspace's own layout. Properties stays under the navigator in every workspace (doc 16a §5.4); the right column of
this table is not built. The PLC workspace is [10](10-plc-and-bus.md) §6's.

### 2.7 Cards and what they say

A **card** shows what a command will do before Apply. It is the struct `Card` of
`crates/ew-viewmodel/src/properties/card.rs`: the kept preview (`PreviewState`: the `Preview` the session made of the
command, or its refusal, and the derived values it changes), the command (`PendingEdit::command`, one `AnyCommand`),
the number of its targets and of its changes, the reason it opened, and its kind (`CardOrigin`). One card is open at a
time. A Properties, Find, reorder, quick-fix or table card is drawn in its own pane; every other card is drawn in the
Preview tab. Apply (`preview.apply`) commits the kept preview when it is fresh and previews again when it is stale; a
toast, a pane's note or the page shown then says what it did.

**What every card shows alike.** The Preview tab's lists come from the card's own preview, for every kind
(`ShellModel::fetch_preview_lists`): the records it changes (`Session::preview_entities`), the tags and the
cross-reference texts before and after (`Session::derived_diff`), the wire numbers with their wires' ends
(`Session::preview_wire_ends`), the pages (`Preview::affected_pages`, each with the folio the card gives it,
`Session::preview_folios`) and the command's notices (keyed texts of its outcome). A card without a lead of its own
leads with the counts of these lists: "12 items · 3 tags · 2 cross-reference texts · 2 pages"
(`ShellModel::preview_summary`, worded when it is drawn). The tables below say what each card says besides them.

**The rule.** A statement of a card (its lead, its rows, the sentence after Apply) is a typed value. The session makes
it from the `Preview` of the command the card commits: from its difference (`Preview::diff`), its derived difference
(`DerivedDiff`) or its outcome. It is never made from the command's parameters or by a second count. The shell words
it where it is drawn, so an open card follows a language switch, and the sentence after Apply is worded from the same
value. A refused preview already crosses so ([04](04-architecture.md) §9.1, `PreviewRefusal`). Four kinds of statement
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

#### The cards

| Card (`CardOrigin`) | Opened by | What it says | Where it comes from today | From the preview | Typed value | The audit |
|---|---|---|---|---|---|---|
| `Properties` | An edit of a Properties row whose policy asks for a card: several targets, an identifier, a tag change, a bulk command (`ShellModel::run_edit`) | Title "Preview of Set property"; line "3 devices · 3 changes, 1 tag, 2 cross-reference texts" (`properties::card_line`); the first 20 tag changes "-101K1 → -101K2". After Apply, for several targets: "Set function text on 3 devices.", then each notice of the command as a sentence, then for a rail's or a duct's fixing "The fixing holes of the rails and ducts followed: 12 holes now, 8 before." | Targets and their kind: parameters (the edit's targets). Changes: preview (`Preview::diff`). Tags, cross-reference texts: preview (`Session::derived_diff`). Toast: the targets and the row's label are parameters (`ShellModel::commit_edit`); the notices are the committed outcome's; the fixing holes are session (`Session::carrier_fixing_holes`, read before and after the commit). | Already, but for two. The targets stay: they say what was asked. The fixing holes can: holes over the preview's candidate against the project. | Count (changes, tags, cross-reference texts; holes with the number before). The card's own numbers serve. | Not run, not named. |
| `Find` | Edit ▸ Replace all in the find pane (`find.replace_all`) | Title "Replace"; line "2 results on 2 records · 0 tags, 0 cross-reference texts"; the first 20 tag changes. After Apply, the pane's note "Replaced 2; run again to refresh"; a stale card's Apply searches again: "Preview updated: 1 fewer result". | Results: parameters (the hits a replace changes, `FindResults::changes`; the command is built from them). Records: shell, from the parameters: the targets of every entry of the `fields.set_many` summed (`ShellModel::preview_replace`), so a record whose two fields are replaced counts twice. Tags, cross-reference texts: preview. | Records can: the records the preview's difference changes. The results stay: they are the search the command is made of. | Count (records changed). | Not run, not named. |
| `Reorder` | A drag in the Pages navigator, Alt+Up, Alt+Down (`pages.reorder`, `pages.move_up`, `pages.move_down`) | Title "Reorder pages"; line "106 → 104, 104 → 105 · 2 tags, 1 cross-reference text" (`properties::reorder_line`). After Apply: nothing said; the marks clear. | The folio changes: preview (the notices of `page.reorder`'s outcome), made into sentences when the card opens (`ShellModel::preview_reorder`), so an open card keeps the language it opened in. Tags, cross-reference texts: preview. | Already; the notices kept as the keyed texts they are and worded when drawn. | Change (a folio before and after). | Not run, not named. |
| `QuickFix` | Fix of a finding in the Messages pane (`messages.fix`), Fix all of a group (`messages.fix_all`, one `check.fix_all`) | Title "Quick fix EW-POT-001"; line "4 changes, 1 tag" (`properties::fix_line`). Fix all, before its card where some fixes do not preview: "2 fixes are left out: what they change has changed since the check." After Fix all's Apply: "29 pins marked not used." (or "29 findings fixed."). After a single fix: the history entry's origin "quick fix EW-POT-001". | Changes, tags, cross-reference texts: preview. Fix all's counts: shell, one preview of each finding's fix alone (`ShellModel::act_messages_fix_all`); the toast counts those that previewed, not what the joined command fixes. | The single card already. Fix all's count can only through a check over the preview's candidate (the findings with a fix open before and gone after), one check run per card. | Count (findings fixed). | A single fix run: records, derived values, the finding gone. Fix all named, not run. |
| `Bulk`, plain | `ShellModel::preview_host_card`: Renumber pages… (`pages.renumber`), Renumber devices… (`devices.renumber`), Draw ▸ Bond (`bond.create`), PLC addressing (`plc.preview`: re-address, convert, freeze), Import instrument list (`plc.instrument_list`), a valve terminal's overview and slots (`fluid.*`), a company standard's value that changes more than itself (`ShellModel::set_standard`), a frame's Columns and rows (`frame.set_grid`), `frame.adopt`, Delete in a navigator (`navigator.delete`) | Header "Preview: Renumber · as of rev 41"; the common summary and lists. After Freeze: "Froze 12 channel addresses of CPU1; spare channels keep their automatic addresses." After Re-address: "Re-addressed: 5 channel addresses moved." Others: nothing. | Summary: preview. Freeze's count: preview (the channel records of the difference, `ShellModel::plc_addressing_toast`); the configuration project's name: session (`Session::plc_config_projects`). Re-address's count: preview (the outcome's notices, one per channel whose address moves). | Already. | Count. | Renumber devices and Renumber pages run: records, derived values, folios. The others not run, not named. |
| `Bulk`, Move to page | Page ▸ Move to page… (`edit.move_to_page`), a PLC module moved to another page (`plc.module_move`), each through `ShellModel::move_card` | Summary "Moves 3 symbols to page 103 · 43 items: 18 connections, 12 symbols, 1 page"; Details "1 selected text or box stays on page 102", then the command's notices (each pair of interruption points that keeps a wire). After Apply: page 103 shows; nothing said. | Symbols and folio: parameters (the `reps` parameter; the target page's row). Whether the card opens, and its reason ("Wires to what stays behind become pairs of interruption points"): session, a first preview of the same command (`ShellModel::move_card`). The line on what stays: shell, from the selection's texts and boxes (`ShellModel::act_move_to_page`), a thing the command leaves out. What the items are made of: preview (`preview::records_made_of`). Lead and line are sentences made when the card opens (`CardOrigin::Bulk::lead`, `rows`). | The symbols could (the representations whose page the difference changes) but say what was asked: they stay. The reason can. The line on what stays stays. Both kept typed and worded when drawn. | Count with its subject (the page). | Not run, not named. |
| `Bulk`, Move layout | Move layout… of a layout space (`structure.move_layout`) | Summary "Moves layout +CAB1 and 4 devices to +CAB2"; Details "Sections moved: …", "Pages moved: …", "Structure boxes moved: …", "Devices moved: …". After Apply: nothing. | Preview: `move_layout_preview_details` in `shell/structure.rs` reads the records it moves (`Session::preview_entities`) and every device whose location changes (`Session::preview_relocated_devices`), so the lead's count is the number of tags the Devices line names. The names of the space and the location: parameters. Sentences made when the card opens. | Already; kept typed and worded when drawn. | Count with its subject; Verdict list (what moved, by name). | Not run, not named. |
| `Bulk`, Update library | Update… of the Libraries navigator (`libraries.update`); an EPLAN set's update (`parts.import` with `update`), without the Details | The common summary; Details: each copy by its name, each change in it under the name ("a member: the value before → the value after"), each device drawn otherwise, "Affected devices: -102F1, -102F2". After Apply: "1 library copy updated." | The copies and their changes: parameters (the held and the library documents compared, `Session::update_from_library`, `UpdatePlan::copies`). The devices drawn otherwise: session (a preview of the same `library.update` on a throwaway engine, `UpdatePlan::drawn`). The affected devices: session (where the copy is used, `UpdatePlan::device_tags`). The toast: shell over the preview: every record of the difference counted (`ShellModel::libraries_update_toast`), so a part drawn otherwise counts its functions and representations as copies, and each document it brings along. | The toast can: the library copies the difference changes. The drawn devices can: from the card's own preview. The copies' changes stay: the documents are the command's parameters. | Count (copies changed); Change (a member of a copy before and after: `CopyUpdate::summary`); Verdict (a device drawn otherwise: `DrawnChange`). `UpdatePlan` serves, made from the card's preview. | `UpdatePlan` run: devices, boxes, sockets, parts list, derived values, refusal. The rows' words and the toast not. |
| `Table` | A gesture in a navigator's table: an edit, a paste of cells, a fill (`table.*`) | Title "Preview: paste 12 cells on 12 terminals · 2 invalid"; the common summary; each blocking cell with its reason. After Apply: "Set address on 12 channels." | Title and toast: parameters (the gesture's cells, rows and columns, `GestureText::title`, `ShellModel::commit_gesture`). Summary: preview. | Already for the summary; the title and the toast stay: they say what was asked. | Count. | Not run, not named. |
| `Macro` | Place of the Macros navigator (`macros.place`), a value set or a value typed (`macros.value_set`, `macros.value`) | The common summary when it previews; each variable's field; the conflicts: "The tag -K1 is printed by another device", "IP1 pairs with 2 existing interruption points", "The PLC address Q0.1 is taken", a prevent rule's finding. Refused: "The macro clashes with this project and cannot be inserted here (2 conflicts)", with the rule's code after it. After Apply: nothing. | Conflicts: session, a preview of the same `macro.insert` on a throwaway engine without the prevent hook (`Session::macro_conflicts`, typed `MacroConflict`), made into sentences when the card opens (`conflict_words` in `shell/macros.rs`), so they keep the language the card opened in; a prevent finding is a sentence the session made. The lead's count: the same list. Summary: preview. | The conflicts stay a second preview by design: the card's own preview is refused while a prevent rule fires, and the list must still show. Kept typed and worded when drawn. | Verdict list. `MacroConflict` serves. | Not run, not named. |
| `Part` | The part dialog's choice of another cabinet for an enclosure's device (`ShellModel::enclosure_part_card`); nothing else opens it | "-UC1 becomes OWN-CAB-L"; each surface whose size changes, before and after; "Used by -UC1"; what then no longer lies inside its surface (the layout check's words); "What stands on each surface keeps its place measured from its datum: top left."; "OWN-CAB-S names no mounting plate: the plate there is stays, at its size."; the common summary. After Apply: nothing. | Sizes and what lies outside: session, a preview of the same `layout.enclosure.set_part` on a throwaway engine (`Session::enclosure_part_plan`); the card then previews it again. Datum and plate: parameters (the surfaces' corners and the new part). | Sizes and what lies outside can: from the card's own preview. Datum and plate stay. | Change (a surface's size); Verdict (what lies outside). `EnclosurePartPlan` serves, made from the card's preview. | Run: sizes, what lies outside. Datum and plate named. |
| `PasteVersions` | A paste whose fragment carries another version of a copy the project holds | Title "The pasted records use other part versions"; per copy "FX-MCB-1PN (Fixture): this project 1.1.0, pasted 1.0.0, a data change"; the choices Use the project's copy and Update the project's copy, each with its reason when disabled; the HUD names the copies. It previews nothing and has no Apply. | Parameters: the fragment's documents against the held copies (`Session::paste_versions`). | Stays: a question, not a change. | Change (a copy's version held and pasted). `VersionConflict` serves. | Not run: it changes nothing. |
| `PasteUpdate` | Update the project's copy on the paste choice (`paste.resolve`) | The common summary; the HUD "Apply the update in the card below; the paste follows". After Apply: "1 library copy updated.", then the paste is on the pointer again. | Summary: preview. Toast: as Update library's, every record of the difference counted. | The toast as Update library's. | Count (copies changed). | Its plan (`Session::paste_update`) is an `UpdatePlan`, not run on its own. |
| `TableImport` | Import… of a navigator's table (`navigator.import_table`), Take the file's values (`preview.take_file`) | "Import strips.xlsx · 5 cells changed, 0 cells kept, 1 conflict: the project's value is kept, 0 cells refused, 0 unknown, 0 missing" (`TableImportCard::counts_line`, worded when drawn); per cell "-X1031:1 · Function text · "Valve" → "Valve 1" · Apply takes the file's value". After Apply: "Imported 5 changed cells from strips.xlsx." | Parameters: the file read against the project (`Session::table_import`); the cells it applies are the `fields.set_many` it builds. Apply runs that command again (`Session::apply_table_import`) rather than the kept preview. | Stays: the reading is the command's parameters. | Count; Change (a cell before and after). `TableImport::counts` and `ImportCell` serve. | Not run, not named. |
| `Arrange` | Arrange and route (`layout.arrange`), a row ticked or unticked (`layout.arrange_tick`) | "Arrange and route: folio 102. 14 symbols move, 3 of them across the sheet; 9 wires are routed, 2 of them drawn by you. Nothing has changed yet."; "Now: …", "Then: …" (crossings, bends, straight runs, wires through texts, faults); a row per symbol ("6 steps right, 31 steps up"), per wire ("gets a new route"), per thing left as it is; the wires without a way. After Apply: "Arranged folio 102: 14 symbols moved, 9 wires routed." | Parameters: the planner's plan (`Session::arrange_plan`), whose `layout.apply` is what it sends (`Session::plan_params`); sentences made when the card opens (`arrange_card` in `shell/arrange.rs`). The toast from the same counts. | Stays: the plan is the parameters. Kept typed and worded when drawn. | Count with its subject; Change (the figures now and then); Verdict list (the rows). | Named, not run. |
| `Route` | Route over wires drawn by the person that are broken (`layout.route`), Route these too… of Route's toast | "Route: folio 101. 5 wires get a new route, 2 of them drawn by you and broken. Nothing has changed yet."; a row per wire without a way ("No way for 101.3: symbols are in its way."). After Apply: "Routed 5 wires on folio 101." | Parameters: `Session::route_plan`; sentences made when the card opens. | Stays: the plan is the parameters. | Count with its subject; Verdict list. | Named, not run. |
| `Cabinet` | Route on a panel page (`layout.route`), the card's tick and rows (`layout.route_card`) | "Route: cabinet +CAB. 41 wires get a way through the ducts; 3 are made on site. Nothing has changed yet."; groups Ducts (each duct's fill, "72 % · over 60 %"), Lengths ("1175 mm → 1240 mm"), Typed by hand, Made on site, Without a way, the stored ways Apply removes; the tick "Route every wire again". After Apply: "Routed 41 wires of +CAB." and "Removed 2 ways of wires +CAB no longer lays." | Parameters: the cabinet's plan (`Session::cabinet_route`, typed `CabinetRoute`), which is the `layout.route` it sends. The groups are worded when drawn (`CabinetCard::columns`); the lead when the card opens. | Stays: the plan is the parameters. The lead kept typed. | Count with its subject; Change (a length before and after); Verdict list. `CabinetRoute` serves. | Not run, not named. |
| `Wires` | Renumber wires… (`wires.renumber`, its scope and its tick) | "3 of 11 numbers change, 8 stay · with them 3 rows of the wire list and 6 wire markers"; lines "V1.0 was released with these numbers: …" and, where the pages print the potentials' codes, a line that says so; the scope chooser and the tick; the wire numbers first, "102.3 → 102.2, from -102F1:2 to -102K1:A1". After Apply: nothing. | Lead: preview (`Session::renumber_wires_counts`; the wires in scope from the command, `RenumberWires::wires_in_scope`), made into a sentence when the card opens. The two lines: session (the released revisions, the numbering setting): facts of the project, not of the change. The list: preview. | Already; the lead kept typed and worded when drawn. | Count. `Session::renumber_wires_counts` serves. | Run: the numbers, the markers, the ends, the derived values. |
| `PageCopy` | Page ▸ Copy pages… (`pages.copy`) | "Copy 3 pages: 101, 102, 103"; Details, each a line: the devices also drawn on pages not copied, the frozen tags the copy clears, the interruption points that continue outside the copy, the texts that take the copy's name, the titles renamed, the bus devices, the nodes the copies keep. After Apply: "Copied 3 pages: 111, 112, 113." and "The copies of -A1 join no bus yet: …". | Lead: parameters (the pages asked for, by folio). Details: session, computed over the project and the fragment it builds (`Session::copy_pages`, `PageCopyPlan`), sentences made when the card opens. Toast: preview for the new folios (`ShellModel::page_copy_toast`, `Session::preview_folios`), the plan for the bus devices. | The titles could (the new pages' titles in the candidate). The rest stays: it speaks of the originals, which the copy's records do not name, or of what is left out. | Verdict list; Change (a title before and after). `PageCopyPlan` serves. | Run: the devices drawn elsewhere, the titles. The rest named. |

#### Previews the audit does not run

The audit names seven previews it does not run. Arrange and route and Route are rows of the table above.

| Preview | Where a person meets it | What it says | Where it comes from today | From the preview | Typed value |
|---|---|---|---|---|---|
| A release's plan (`Session::release_plan`) | The command line only (`ew revision release`); the window has no card for it | The blockers of the gate, then what is released | Session: the gate's findings and the files it would write | Stays: it writes an archive and a tag outside the project's records. | — |
| Purge unused images (`Session::purge_preview`) | Tools ▸ Purge unused images…: a confirmation that lists the files | "These files are deleted and do not come back by undo.", the image files it removes, at most a fixed number, then "and 3 more" | Session: the saved project's files that no record names | Stays: the files are outside the records; the command removes exactly those listed. | — |
| The re-import of a QElectroTech file (`Session::plan_qet_reimport`) | Its card, a dialog (`Dialog::Reimport`) | "Re-import of plant.qet: 3 added, 2 changed in the source, 1 kept with your changes, 0 changed on both sides and kept, 0 removed in the source and kept, 40 unchanged."; a row per record and member, "-K1: here "…", in plant.qet "…"". After Apply: "Re-imported plant.qet." | Parameters: the rows classed against the earlier import; the commit is the plan's own candidate (`Session::apply_reimport`) | Stays: the classes compare three states, which no difference holds. | — |
| Arrange and route (`Session::arrange_plan`, `Session::route_plan`) | The `Arrange` and `Route` cards | See the table above | Parameters | Stays | — |
| The package (`Session::package_plan`) | Output ▸ Workshop ▸ Package…: its dialog | What each member of the package holds, or why not; what stands in its way | Session: the files it would write | Stays: no command, no record changes. | — |
| Save of a part of My parts (`Session::own_parts_save`) | Save in Parts: at once, or a question first (`Dialog::SavePart`) where the change alters what is drawn or connected | The question: "Nothing is saved yet: Save and change writes DL-2.5 to My parts; Cancel writes nothing." and "This project's copy of DL-2.5 changes with it.", the members that change, the devices, the parts list's rows, the devices drawn otherwise. After: "DL-2.5 is saved in My parts. This project has the change: -102F1 uses it." | Parameters: the sheets. Session: the project's side is an `UpdatePlan` from a preview on a throwaway engine; the devices of the toast are where the copy is used. The Save writes My parts before it commits; the commit runs the command afresh. | The project's side can, as Update library's, once the question keeps its preview. The write to My parts stays: it is outside the project. | As Update library's. |
| Fix all's count | The toast after Fix all | "29 pins marked not used." | Shell: see `QuickFix` | See `QuickFix` | Count (findings fixed) |

#### Other statements made before a command runs

| Statement | What it says | Where it comes from today | The audit |
|---|---|---|---|
| The part dialog's "what follows" (`Session::replace_plan`, `ReplacePlan`) | What moves on the layout and by how much, what leaves its rail, what the device is drawn as, the wires that take another size or colour, the parts list's rows, the values now and then | Session: a preview of the same command on a throwaway engine; the choice then commits the command afresh | Run |
| Save of a part only in this project (`Session::part_edit_plan`, `PartEditPlan`) | The question as above where the change alters what is drawn or connected; after: "-102F1 uses it." | Session, as the part dialog's; the devices where the copy is used | Run |
| The paste tool's label (`window::paste_counts`) | "3 symbols, 2 wires, 1 item" | Before its first preview: parameters (the fragment's records, `ParsedFragment::counts`); after it: preview. The pattern of the rule: a function of the `Preview`. | Run; the label before its first preview named |
| The PLC import's preview (`Dialog::PlcImport`) | Tabs "Changed (5)", "Conflicts (2)", "Removed (1)", "Parking (3)", a row per field with both values and its choice | Parameters: the file merged against the last exchange (`PlcImport::plan`), worded when it opens; Apply commits afresh. Stays: three states. | Not run, not named |

#### The shapes

The statements fall into three shapes. A card's lead is counts with a subject (a page, a cabinet, a layout), worded
by the card's own text key; the typed values are shared.

- **Count**: how many of one kind of thing the change touches. Its members: what is counted (a kind of record, a kind of
  derived value, or a noun of the command such as a channel address) and the number; for a measure before and after,
  the number before too. Taken by every card's common summary, `Properties`, `Find`, `QuickFix`, the plain bulk cards'
  toasts, Move to page, Move layout, Update library's and the paste update's toast, `Table`, `TableImport`, the leads
  of `Arrange`, `Route`, `Cabinet`, `Wires` and `PageCopy`, and Fix all. Existing ones: the lengths of `DerivedDiff`,
  `window::paste_counts`, `Session::renumber_wires_counts`, the shell's `preview::counted`.
- **Change**: one named thing, its value before and after. Its members: the thing's name (a tag, a folio, a wire number,
  or a keyed text such as a surface's word), the value before and the value after. Taken by the tag, cross-reference
  and wire-number lists of every card, `Reorder`, Update library's member changes, `Part`'s sizes, `PasteVersions`,
  `TableImport`'s cells, `Arrange`'s figures, `Cabinet`'s lengths, `PageCopy`'s titles. Existing ones:
  `DerivedChange`, `CopyUpdate::summary`, `EnclosurePartPlan::sizes`, `VersionConflict`, `ImportCell`.
- **Verdict**: one named thing and what happens to it, or why not. Its members: the thing's name and the verdict as a
  keyed text with its arguments. Taken by Move layout's lines, Update library's devices drawn otherwise, `Macro`'s
  conflicts, `Part`'s surfaces left outside, the rows of `Arrange`, `Route` and `Cabinet`, `PageCopy`'s details, the
  command's notices. Existing ones: the outcome's notices (`Text`), `MacroConflict`, `DrawnChange`.

#### The audit

`crates/ew-api/tests/it/previews_hold.rs` takes each statement it runs as data, runs the command, and compares the
statement with the difference between the project before and after. It runs the part dialog's "what follows", the Save
of a part only in this project, Update library's plan, Renumber wires, Renumber devices, Renumber pages, a paste's
label, the Fix of a finding, the copy of pages and another cabinet for an enclosure. It names the seven previews above
that it does not run. It neither runs nor names `Properties`, `Find`, `Reorder`, the plain bulk cards but the two
renumberings, Move to page, Move layout, `Table`, `Macro`'s conflicts, `TableImport`, `Cabinet` and the PLC import's
preview. It compares
functions of the session only: a count made in the shell (Update library's toast, `Find`'s records, Fix all's count)
is out of its reach. A statement that becomes a function of the card's preview in the session can be compared; the
list of statements the audit cannot compare gets shorter and never longer.

---

## 3. Main window

### 3.1 The Schematic workspace

The layout of the Schematic workspace is [16a](16a-design-language.md) §5.1's: a command bar, the navigator rail and
Properties stacked on the left, the right rail with the palettes and the bottom dock closed by default. This section
holds the panes' behaviour.

### 3.2 Menu bar

The menu bar is the app menu: one button at the left of the command bar that opens the tree of every action
([16a](16a-design-language.md) §9.2, [ADR-0031](../adr/0031-design-language-and-task-ordered-command-bar.md)
decision 4). Its submenus and their order are 16a §9.2's: File, Edit, Project, Page, Draw, PLC, Fluid, Check, Output,
View, Window and Help. The entries are generated from the action registry (§2.4) and show the active keymap's
accelerators; the action map (`cargo xtask gen-maps`) lists each action with its menu.

- **Window** holds the tab actions and then the list of the focused group's open tabs, one checked item per tab. A
  refused tab or history action names its reason ("32 tabs are open", "The last tab stays open", "The tab group has
  one tab", "Only one tab group is shown", "No page to return to"). The hidden action `page.goto` (a folio only)
  stays for scripts.
- **Platforms.** The app menu is drawn with egui from the registry on Windows and Linux (FR-UI-001; ADR-0014
  amendment 1); macOS is not a supported platform. Enabled states update at most once per frame after a selection
  change.

### 3.3 Toolbar

The toolbar is the task-ordered command bar of [16a](16a-design-language.md) §5.2 (tabs Project, Page, Draw, Check, Output, View; quick access; command search), generated from the registry with each action's tab, group, size and icon; the tool group is the canvas's tool HUD (16a §5.5).

- Every button has an icon, an accessible name from its Fluent label and a tooltip: "Wire (W). Draw a connection
  between connection points. F1: help".
- Toolbars are customisable per workspace: add, remove and reorder actions.

### 3.4 Docking

The workspace is a tree of panes in splits and tab groups: the toolkit-neutral dock layout of
`crates/ew-viewmodel/src/layout.rs`, which `ew-ui` converts to and from an egui_tiles tree. What a pane shows is its
`PaneKind` there, each with what it shows; a navigator pane names its kind (§5.2).

- **Placement.** Canvas tabs live in the centre container. Panels start in the left, right and bottom docks but can
  be rearranged anywhere inside the window (FR-UI-001): a pane is dragged by its heading, or by its tab in a tab group,
  and where it lands at an edge or beside another pane it takes the width of the left column or the height of the
  bottom dock by default ([16a](16a-pillars-tokens.md) §2, the left column's row).
- **Instances.** The property grid, history and jobs panels are singletons per window. Navigators and tables may
  have several instances with their own filters, for example strip editors for -X1031 and -X1032 side by side.
- **Second monitor** (FR-UI-004, 1.0). "Move to new window" moves a subtree into an egui deferred viewport that
  shares the `Session`, selection and theme. Closing it returns its panes. Positions are saved per workspace and fall
  back to the main window when the monitor is missing.
- **Persistence.** The tree is written to the workspace file 1 s after the last layout change.
- **Keyboard.** F6 and Shift+F6 cycle dock areas; Ctrl+PageDown and Ctrl+PageUp switch tabs in the focused dock;
  Ctrl+Tab cycles canvas tabs; Ctrl+W closes a canvas tab; F11 maximises the canvas.

**The canvas area** (the workspace's
`page-view` pane) is per-project state in its own **nested `egui_tiles` tree**, built by `ew-ui` from a toolkit-neutral
`CanvasArea` of `ew-viewmodel`: **one or two tab groups side by side** and **at most 32 tabs** over both groups. It lives
outside the workspace file, so `ew.workspace/1` is unchanged and stays deterministic. Two groups are two
canvases over one `Session`, never a second model. egui_tiles 0.18.0 cannot refuse a drop, so the tree is
rebuilt from the `CanvasArea` after every structural change and a third group or a vertical split cannot persist.

The nested tree is one
`Tabs` container per group in a horizontal split, rebuilt from the model whenever its version changes. **Only tabs are
draggable** in the canvas area: a tab drag within a group or into the other one is the action `tab.move`, while
a tab bar's own drag area, which egui_tiles gives no name, is switched off through `is_tile_draggable`. The splitter's
position is host state: it is carried across a rebuild while the number of groups is unchanged, and the groups share
equally again after a group appears or disappears; the model learns only each pane's size (`view.canvas_resize`). A tab
moved into the other group takes that group's pane size. Egui_tiles' keyboard tab cycling is off
(`cycle_tabs_with_keyboard` returns false, here and in the dock), so Ctrl+Tab is the registry action `tab.next` and
nothing else. **The second group's canvas** is a second GPU canvas on the leader's device: it is made only
while two groups show, shares the render state through a clone and is released when the area collapses to one group;
the one tile pool serves both canvases, the focused group first. A shell without a render state (headless, kittest)
draws both on the CPU. The keyboard focus is `Focus::Navigator` or `Focus::Canvas(group)`; F6 and Shift+F6 cycle it
(navigator, group 1, group 2), a press in a canvas focuses its group, and the focused group's active tab is what the
shell calls the current page. The splitter has no accessible name.

The **Find pane** ("Find and replace", `PaneKind::Find`) opens with Ctrl+F or Ctrl+H **below the page view** in the Schematic workspace, not across the full-width bottom dock that the placement rule above names; it is a pane of the workspace file like the others (a build that predates it refuses a workspace file that names it). F6 and Shift+F6 include it, and closing it (or a workspace reset, load or dock layout change that removes it) drops a replace card it holds.

A shown navigator docks as a
tab beside Pages (`PaneKind::Navigator(kind)`, workspace key = the kind word). **Dock tab groups are not draggable as a
whole**, only panes, as in the canvas area, so a tab bar is never an unnamed drag area. **The bottom dock:** Find and
Jobs share one tab group below the page view (`Layout::with_bottom`, renamed from `with_find`; `PaneKind::ALL` has five
entries and `BOTTOM = [Find, Jobs]`); Messages, Preview and History join it.

### 3.5 Canvas tabs

| Tab kind | Content | Editable | Title and badges | Release |
|---|---|---|---|---|
| Page2D | drawn page (multi-line, overview, fluid, topology) | yes, unless locked or released | "102 Power Supply 2 - Control Current"; badges read-only, QET grid, finding count | MVP |
| Generated page | report page, section divider, TOC | no: an edit attempt names the block (09 §5) | "907.1 Wire List 2" with a generated badge | MVP |
| Panel2D | panel page from placements (folio 902) | placements | "902 Cabinet Layout" | MVP |
| Preview | rendered candidate pages of a fork (§7.6) | no | "Preview: Renumber pages" plus revision stamp | MVP |
| Layout3D | layout space in 3D ([12](12-panel-layout.md) §12.2) | placements | "+J-E-2416 3D" | 1.0 |
| Compare | two revisions or commits, side by side or overlaid | no | "101 V1.0 vs V2.0" | 1.0 |

Two pages can be shown side by side with their own viewports (FR-UI-035). Back and Forward walk the jump history
per window (FR-UI-019).

Back and Forward walk a history
**per tab** (not per window), at most 50 entries, not persisted (§2.5); walks with Page Up and Page Down add no entry,
and following a link, Go to and the navigator's Open do.

Page2D tabs, generated pages included, are the only
kind the viewer opens. A tab's title is `<folio> <title>` with the badges `QET grid` and `generated`. **At most 32 tabs**
are open over one or two groups; the limit is enforced in the model, so a script meets it as a refusal ("32 tabs are
open") exactly as the window does, and the project's last tab cannot be closed. A tab is made by New tab (Ctrl+T, on the
same page and viewport as the active tab), by the navigator's Ctrl+Enter or middle click, or by `tab.open` from a
script; a tab's middle click closes it. Each tab keeps its own back and forward lists and the viewport of every page it
has shown, and arrival on a page restores the tab's remembered viewport, else fits the page. **A jump** (following a
cross-reference, Go to, the navigator's Open) pushes the current page and viewport on the back list and clears the
forward list; a jump to the page and viewport already shown records nothing; Alt+Left and Alt+Right restore the exact
view, and a fitted entry refits to the pane. A jump to a point zooms to at least twice the fit of the target page and
centres the point. **Every Go to lands on its thing.** Wherever the window goes to a thing (a row's Go to and its
double click, a link in a table or in Properties, a finding's jump, the command search, a button of the canvas's
"Not on this page" line), it is a jump to the thing's place: the page opens with the thing in the middle of the part
of the page view that is on show, the thing is selected, so that Properties shows it, and the **locate ring** marks
it, the accent's colour drawn round the thing's bounds, 2 px with a soft halo, for 1.5 s on the window's clock or until
the next press. A thing with no symbol of its own to select (a channel, a clamp) is ringed at its place, a channel at
its pin on its card, and Properties shows its record. Nothing lands at a page's top with nothing marked. `cycle_tabs_with_keyboard` is false (§3.4).

### 3.6 Status bar

The fields, their order and their quiet styling are set by [16a](16a-design-language.md) §5.8; the tool hint moves to the canvas's tool HUD, the language and page fields leave the bar, and the findings field opens the Messages dock.

| Field | Example | Click action | Source |
|---|---|---|---|
| Tool hint | "Wire: click a connection point, N: next unconnected" | — | 06 §4.1 `status_hint` |
| Cursor | "102-H15 · x 255.0 y 172.5 mm" (sheet coordinates; on the A3 QET frame column 15 spans x 249.9 mm to 265.525 mm) | Go to (Ctrl+G) | FR-UI-034 |
| Zoom | "156 %" (an integer from 10 %, one decimal below; paper zoom, §17 item 7) | — (View ▸ Zoom) | 06 §6 |
| Grid and snap | "QET 10 px" (2.646 mm) or "4 mm"; snap on/off | grid menu | FR-UI-018, ADR-0027 |
| Selection | "1 selected" / "3 devices" | show selection list | FR-UI-034 |
| Findings | "E 42 W 32 I 28 (+3 pending)" | open messages | FR-UI-021, 06 §3.10 |
| Jobs | "PDF 40 %" / "Warming up" | open jobs panel | FR-UI-024 |
| Render backend | `GPU DX12`, `GPU Vulkan`, `GPU Metal`, `GPU GL`, `WARP` or `CPU`; the field names the backend the canvas is actually drawn with, so it reads `CPU` after a fallback (§3.9) | About | FR-UI-028, NFR-PLAT-03 |
| Save state | dirty dot, "saved gen 214", share/cloud/read-only badges, "merge driver missing" | storage settings | [05](05-project-format-and-persistence.md) §16 |
| UI language | "EN" | language switch | FR-UI-032 |

The cursor field reads
`102-H15 · x 255.0 y 172.5 mm`, the cell in the project's cross-reference format (`PageCells::text`) and then the
millimetres, for the focused group's point: the pointer while it is over the canvas, else the grid cursor while that
shows, else the field is left out. On a page without a cell at that point, or without cells, only the millimetres show
(`x 255.0 y 172.5 mm`, a string of its own, not the cell string with a missing part). The status hint is `Read-only
view`, or, over a link, `Click or F: go to <cell or folio>` and `Link to another project` for a link that leads out of
the project. The page field is `<folio> (<n> of <total>)` of the focused tab. The page's cells are fetched once per
page and revision with its other content (§2.5), not per frame.

The hint field shows the active tool's status
hint (Select: `Click to select; drag for a rubber band`), and while a link preview shows (§4.5) it reads `Click or F: go
to <target>`.

The **job field** appears 200 ms after a job starts
and reads `PDF export <p> %` in the window (headless `PDF export`, without a percentage, so transcripts carry no
timing); a click opens the Jobs pane. The **`Notifications <n>`** field shows while the session's notifications log is
not empty and opens the log. The findings field opens the Messages dock (§3.10), whose pane header holds the counts.

### 3.7 Start page

With no project open the window shows the start page. Two people arrive here. The draughtsman who opens the
program every morning wants the project of the day before in one key; he comes a thousand times more often, and
the page is built for him first. The person who opens the program for the first time wants to see what it is. The
page opens no connection and shows no news (NFR-PRIV-01), and it appears at once (NFR-PERF-02): what its first
frame shows comes from the settings, and nothing on it waits for a disk.

**The window around it.** With no project open the command bar is its tab row (16a §5.2), so no row of greyed
commands stands over the page; the status bar shows its state and the renderer.

**What the page holds, in this order.** One block on `color.surface.chrome`, centred in the window, its top
`space.7` + `space.6` under the bar: a list column and a side column.

| Part | What it is | Why there |
|---|---|---|
| The heading row | "Recent projects" in `type.display`; at its right Open… (Secondary, `file.open`) and New project… (the one Primary of the page, `file.new`), each with the label the registry gives it | The two ways to a project that is not in the list, beside the list |
| The list | The recent projects as entry rows (16a §6.28) in the one large card of the page, on `color.surface.panel`, the brightest thing on it; under its rows one line of key chips | The thing asked for most stands where the eye lands, and Enter opens it |
| New projects start from | A card at the top of the side column: the company standard new projects start from, by name, with Edit; or that there is none, with the way to make one | A fact about how the program is set up, not one more command: it is the only other card of the page |
| Learn | Open the sample project (`file.open_sample`, greyed with its reason where the sample is not installed) and Tutorials and guides (the Tutorials and Guides lists of Help, as a menu) | For the person who is new; quiet rows, no boxes |
| More | Import a QElectroTech project… (`file.import_qet`) and Parts (`parts.open`: the libraries alone, a new part saved into My parts) | Used a few times a year |
| The foot | At the left of the block Language and Keymap, each a label and a drop-down of its choices (`settings.set`); at its right the privacy line | Set once; said once |

The groups of the side column have a `type.label` heading; their rows are `size.row` high with a 16-px icon, in
`type.body`, with the hover overlay. The page has three type sizes (`type.display`, `type.body`, `type.small`) and
no heading that repeats the name of the program: the app button and the title bar say it.

**A recent project** says what a person needs to recognise it: its name (the name of its folder, as the title bar
has it) in `type.body.strong`, under it the folder it lies in, and at the right end of the row when it was last
opened in this program: "Today", "Yesterday", else the day in the date form of the window; a project last opened
before the program kept the time shows none. The page shows nothing the program would have to open a project for.
The list holds at most 10, the most recent first, never a company standard and never the sample project. A name or a
folder too long for its row is cut with an ellipsis, the folder in its middle, and shown whole in the tooltip of
the row, with the time of the last opening.

A click on a row or Enter opens it (`file.open_recent {index}`). When the page appears the first row is the cursor
of the list and the list has the keyboard, so Enter alone opens the project of the day before. The row under the
cursor or the pointer shows two icon buttons before its date, **Show in folder** (`file.recent_show {index}`, the
file manager of the system) and **Remove from the list** (`file.recent_remove {index}`, Del); the right-click menu
of the row holds Open and the same two. Removing says so in a toast, "<name> is no longer in the list. Its folder
stays on the disk; Open… brings it back.", and touches nothing on the disk.

**A project whose folder is gone is not offered.** When the page appears, and when the window regains the focus
while it shows, a worker looks for the folder of every recent project and of the company standard for new projects; the
rows stand as kept until it answers, so a drive that answers slowly holds nothing up. A project whose folder is not
found leaves the list, and one line under the card names what is left out: "Not found: Cold store doors, Mixer 7
retrofit", with **Remove from the list** (`file.recent_forget`), which takes exactly those out of the kept list
and says so in a toast that names them: "Taken out of the list: Cold store doors, Mixer 7 retrofit. Open… brings a
project back."
Until then they stay kept, so a project on a drive that is not connected comes back with the drive. A project that
is listed and cannot be opened says why in the banner and stays in the list; when the reason is that its folder is
gone, it joins the Not found line.

**The first start.** With no row to show, the heading reads "Start here" and the card holds three entry rows, each
a name and one sentence: **Open the sample project** ("A finished small project to look around in: a conveyor
drive with a PLC and a pneumatic clamp. It opens read-only."; `file.open_sample`), **Follow the first tutorial**
("A first schematic page with potentials, step by step, in a practice project."; `help.tutorials {tutorial:
"first-page"}`) and **Start a project of your own** ("New project… asks for its name and its folder."; `file.new`).
The first is the cursor, so Enter opens the sample project. The side column is the same in every state. The first
run ends here (§9.1): the page asks what to do first, once.

**New projects start from.** The card names the company standard the New project dialog chooses first
(`Settings::basic_project`, by its name in the list): a 20-px icon, the name in `type.body.strong`, the word "Company
standard" under it, and **Edit** (Secondary; `templates.edit`), which opens the company standard with its band. Under a
hairline, **Company standards…** (`templates.open`) as a link. Without a company standard the card reads "No company
standard yet" and "New projects start with the program's own frame, title block and numbering.", with **Set up your
company standard…** (Secondary; `tools.company_standard`, the wizard of §9.2) over the same link. With company standards
in the list and none chosen it reads "No company standard chosen" over the same sentence and the link. A chosen company
standard whose folder the worker does not find reads "<name>: its folder was not found" with the link, and New project
starts empty, as it does for a company standard it cannot read.

**Keys.** Up, Down, Home and End move the cursor of the list; Enter opens; Del removes the project at the cursor
from the list; Shift+F10 opens its menu (the toolkit has no Menu key), and while the menu is open its keys are the
menu's. Tab goes from the list to Open…, New project…, the card, Learn, More and the foot; the focus ring shows on
each. Ctrl+N and Ctrl+O work as everywhere, and F6 cycles the
command bar and the page.

**Sizes.** At 1920 × 1080 the block is 1296 wide: the list column and a side column of 392, with 56 between. At
2560 × 1440 it is 1936 wide and has a third column of 392: the tutorials stand there by name, each a row that
starts it, over a Guides group with All guides; the Learn group keeps the sample project, and the rows of the list
have room for whole folders. Under 1100 points of width the side column stands under the list and the page
scrolls; no layout is designed for that. A row of the list is `size.row.entry` high (16a §4.15).

**What a script sees.** `ui.describe` prints the page as `start page`, then `recent <n> "<name>"` for each listed
project, `not found "<name>"` for each one left out, `starts from "<name>"` or `starts from none`, the buttons by
their labels, the two settings with their options, and the privacy line. It prints no folder and no time, so a
transcript is the same on every machine and day.

**New project** (`file.new`): the name, the folder (the person's projects folder whatever was open last, never a
tutorial's `Tutorials`; Browse…, and the line saying where the project is made), and
Start from with one radio line per start, each saying in words what it brings (Empty project; each company standard;
Another project…); the company standard used for new projects is chosen first and carries the status badge "used for new
projects" (16a §6.16) after its name. Also copy its pages and the devices on them appears where the chosen start
has pages that hold something, off; Create is `file.new {dir, template, pages}` and is disabled with its reason
while the name or folder is missing or taken.

**Company standards…** (`templates.*`; the card of the start page and Project ▸ Company standards) is a list dialog (16a
§6.12) titled Company standards, with one sentence that says what a company standard is. Its list is the choice of what
new projects start from: under the `type.label` heading "New projects start from", a card of entry rows that is one
radio group, a row per company standard (its name; under it what it holds, in the words New project uses; a company
standard whose folder is gone reads "Its folder was not found", as the card says it, and one whose folder holds no
project "Its folder holds no project", the words New project's line and its greyed Create give too) and a last row
**No company standard** ("The program's own frame, title block and settings."). Choosing a row is `templates.use
{index}`, choosing the last row `templates.use {index, on: false}` for the company standard in use, and a line under the
card says what changed ("New projects now start from "Food plant standard"."). The row of a company standard ends with
**Edit** (Subtle, with the pencil icon; `templates.edit`: the dialog closes and the company standard opens) and a More
button whose menu holds, each with its icon, **Rename** (the name becomes a field in its row; Enter or Save name
keeps it, Escape leaves it; it is the name in the list, the folder keeps its own; a name another company standard has
is refused in words), **Show in folder** (`templates.show {index}`) and **Remove from the list** (the folder stays on
the disk, as its tooltip and then the line under the card say). The footer holds **New company standard…**
(Secondary, with the plus icon; the wizard) and **Add from a folder…** (Subtle, with the folder-plus icon;
`templates.add`, a company standard somebody gave or one on a shared drive) at the left and Close, the Primary, at the
right. With no company standard the dialog shows an empty state (16a §6.17): the icon, "No company standard yet",
the sentence, New company standard… as the Primary, and Close as a Secondary.

**Save as company standard…** (`project.save_as_template`) is a form: name, folder, Also keep its pages and their
devices (off), New projects start from it (on). An open company standard (a folder of the list, or a project of kind
basic) shows a band under the command bar, "You are editing the company standard …" with Close the company standard, the
title bar says Company standard:, and it is never a recent project. The window says **company standard** everywhere;
Dutch **bedrijfsstandaard**.

The privacy line reads "This version has no update check", in `type.small` and `color.text.tertiary`, whatever the
stored `update_check` setting says (it stays, unused, until 1.0). The About dialog says "This version has no update
check and sends no crash reports."

### 3.8 Projects, instances and windows

- **One project per `Session` and window.** File ▸ Open while a project is open offers "Close and open" or "Open
  in new window", which starts a second EW process. Several projects in one session, with navigation along external
  references such as J-E-206, is FR-PRJ-027 (Could, 1.x).
- **The same project twice.** A second instance (or another user) that opens a project finds its `.~ew.lock` and
  opens it read-only with the lock banner of §8.2 ([05](05-project-format-and-persistence.md) §7.3).
- **Across projects.** Copy and paste between instances uses the clipboard fragment of
  [06](06-schematic-editor.md) §3.6, which remaps IDs and renumbers in the paste ghost (FR-UI-036).
- **Windows of one project** (1.0, FR-UI-004) share its `Session`, undo stack, selection and highlights (§3.4).

### 3.9 The window, the canvas and the headless mode

Where this subsection and §3.1 to §3.8 differ, this subsection holds; §3.10 holds over both for the command bar, the
rails, the panels and the status bar.

| Element | What it is |
|---|---|
| Window | `elektrawatt [<project-dir>]`: eframe 0.37.0 on the wgpu renderer, 1280 × 800 at start; the title `<directory name> - ElektraWatt`, with `*` while unsaved |
| Menus | Drawn with egui on every OS from the toolkit-neutral registry of `ew-viewmodel`, in the menus and order of §3.2, each entry with its accelerator text; a disabled entry shows its reason as a tooltip, and an entry with a documentation topic ends its tooltip with "F1: help" |
| Start page | The recent projects (at most 10; never a template, never the sample project; a project whose folder is gone is left out and named under the list), Open… and New project…, the template new projects start from, the sample project (read-only), the tutorials and guides, Import a QElectroTech project…, Parts, the language and keymap choices and the privacy line; its order, its states and its keys are §3.7 |
| New project | File ▸ New project (Ctrl+N), its dialog (§3.7), through `Session::new_project`: the built-in basic project (the shipped defaults, one empty folio 1) or a template or project folder, whose records are copied with new identities `v5(new project ID, source ID)`, its pages and devices only when asked (else one empty folio 1); the target is an empty or absent directory, checked before the open project closes |
| Project view | Docking with egui_tiles 0.18.0: the Schematic workspace with the panes that exist, the page list (printed folio labels; a click goes to the page) and the page view, in splits and tab groups the user rearranges; View ▸ Workspace saves, loads and resets named workspaces (§2.5, `ew.workspace/1`), saved one second after the last change and at shutdown |
| Canvas | The current page as a canvas on the CPU tile path: 256-pixel tiles of `ew-render-cpu` shown as egui textures, a coarse level first and the exact resolution once the view has been still for 150 ms. **Zoom** 5 % to 5000 % in √2 steps around the pointer (the wheel one step per line, a pinch continuously; Ctrl+Plus or Ctrl+Equals, Ctrl+Minus, Ctrl+0 for 100 %, Home to fit with 16-point margins; View ▸ Zoom in, Zoom out, Actual size, Fit page); a fitted view refits on resize until the first zoom or pan. **Pan** with the middle button, Space and drag, trackpad scroll or Ctrl+Arrow (View ▸ Pan, one eighth of the pane). **Overlays:** the page bounds on a grey surround, the page's connection grid as dots under the frame's page-to-sheet map (View ▸ Grid; the pitch doubles below 8 points), a dashed hover outline over the entity under the pointer; View ▸ Frame statistics shows the frame rate, the p99 of each phase, the pending tiles and the backend in the corner. The canvas is one AccessKit node (§10.1). The wizard's preview keeps the fitted raster |
| Canvas | **The GPU path**: `ew_render2d::gpu` draws the page with wgpu into an offscreen texture of the pane's size (4× MSAA, 1× where the adapter cannot), which egui shows as it shows a CPU tile; the page is prepared on a worker, and the previous revision of the same folio stands in while a new one prepares. **The switch rule** (as the pure function `gpu::choose`): the canvas is the CPU canvas when `--no-gpu` is given, when View ▸ Use the CPU renderer for the canvas is checked (the setting `canvas_backend`, `auto` by default or `cpu`; `settings.set` accepts it), when no wgpu render state exists (headless, kittest), or when the adapter is a software adapter other than DX12 WARP; otherwise it is the GPU canvas, WARP included. The status bar's backend field names the result (§3.6). **Failures end on the CPU canvas with one banner:** an initialisation failure shows "The GPU canvas could not start (...)" with the reason in the brackets; a device lost or uncaptured error (the GPU canvas records them instead of wgpu's default panic) switches the canvas to the CPU for the rest of the session with one banner. **A caveat:** the canvas shares one device with egui's own chrome (ADR-0014), so a real device loss also ends the window; the fallback helps for uncaptured errors only, and recovery from a lost device is not built. A pane larger than the device's limits ends the GPU path for the session with the banner; a per-frame CPU fallback is not built. **`--no-gpu`** gives the CPU canvas and asks for a software adapter for the window (none: the default adapter, with a banner). **No adapter at all:** the window cannot open, so `elektrawatt` writes one message to stderr naming `elektrawatt --headless`, `ew` and, on Linux, Mesa's llvmpipe or lavapipe, and exits with code 3 (the count honours `WGPU_BACKEND` while eframe's instance does not). **The UI scale** enlarges the chrome only; the canvas's display resolution is `D = zoom × 96 × ppp / ui_scale` dpi (`ppp` is egui's pixels per point, which includes the UI scale), so 100 % does not include the UI scale (§17 item 7). **A hidden page pane:** a page pane hidden behind another dock tab keeps its tiles within a quarter of the cache and frees its GPU targets. Parity with the CPU canvas is tested (translucent primitives are exact in paint order between instances and approximate inside one mesh); no timing is claimed (not measured, owner's rule) |
| Status bar | The hint "Read-only view", the page as `<folio> (<n> of <total>)`, the cursor `x 255.0 y 172.5 mm` while the pointer is over the canvas, the zoom, the grid (`QET 10 px`, a pitch in mm, or `Grid off`), the save state, the render backend (`GPU DX12`, `GPU Vulkan`, `GPU Metal`, `GPU GL`, `WARP` or `CPU`, §3.6), the language `EN`, and "Exporting PDF..." during an export |
| Banner | One line for a read-only reason, the integrity findings of the open report, a leftover journal ([05](05-project-format-and-persistence.md) §8.3) with File ▸ Discard leftover journal (a confirmation, then the editing open), or a missing file-dialog portal on Linux, with its own close button |
| Palette | Ctrl+K or Ctrl+Shift+P: the actions, and among them the rail's panels, the pages and the rows of Project properties, then the devices by tag; its prefixes and its ranking are [16-interaction](16-interaction.md) §4.3 |
| Dialogs | About (version, renderer, privacy line, licence, repository, the engineering-verification disclaimer, the support status computed offline (before 1.0 the pre-release line only), the third-party notices), keyboard shortcuts, go to page (Ctrl+G), save workspace, the leftover-journal confirmation, and Save / Discard / Cancel when Close, Quit or Open meets unsaved changes; Open, Save As and Export PDF use the operating system's dialogs through rfd 0.17.2 (on Linux the XDG portal) |
| Help | F1 resolves the context in §13's order (what is under the pointer, the focus, the selection, the tool, the screen) and opens the topic's page of the user guide in the system browser through the system's one opener of a file or an address (`ew_print::open_with_system`: on Windows the wide open call `ShellExecuteW`, which keeps the anchor and every character of the path; no shell; R8); the anchors are tested against the book and, where it is built, the built guide |
| Onboarding | First run (§9.1) and the company-standard wizard (§9.2) |
| Keyboard | Routing: a focused text field, then the topmost popup or dialog, then the shell's shortcuts; Escape closes the topmost popup or dialog (the registry action `ui.dismiss`) and otherwise does nothing; on macOS `Ctrl` reads `Cmd` |
| Fonts and scale | The bundled faces of `ew-text` (Noto Sans, with Noto Sans Math as the last fallback) are the only UI fonts; UI scale 1.0, 1.25, 1.5 or 2.0 through egui's zoom factor |
| Exit | A clean project is closed at exit; a dirty one keeps its journal, and the next open is read-only with the recovery banner |

**The privacy link**. `PRIVACY.md` at the repository root lists what the
application stores on the computer (settings with the recent-projects list, workspace layouts, the crash journal, the
project lock file and the project directory with its assets) and every network flow the design foresees (update check,
crash upload, help and community links, plugin network, `ew mcp`, the ODA converter), each marked as not implemented in
this version, with the no-telemetry stance. The About dialog's privacy line reads that `PRIVACY.md` lists every
data flow and what is stored, and that this version makes no network connection and sends nothing; the dialog and the
first-run privacy step (§9.1) each have a button **Privacy (PRIVACY.md)**, which `ui.describe` lists in both places.
The button raises the shell event `OpenPrivacy` and opens the bundled `PRIVACY.md` of the installed tree
(`Resources::privacy_file`) as a local file; only when no bundled copy is found does it open `PRIVACY_URL`, the
`blob/main/PRIVACY.md` web address under the repository URL of the workspace manifest, in the system browser, the one
exception to the rule that the opener opens only `file://` URLs of the installed guide (§13). It is a click, and the
application itself sends nothing. When the file cannot be opened, a banner shows the address ("PRIVACY.md could not
be opened; it is at <address>."). **The start-up dialog**
(FR-UI-050, 05 §8.3): after a session that ended with unsaved work or a crash, the next start
shows a dialog at the form width, titled for a project ("Unsaved work from an earlier session") or for a crash log
alone, with a row per leftover project (its name, path, unsaved count and last change; several projects are a choice),
a line when the session crashed, and the buttons Recover (the Primary with a project), Open log folder and Delete log
(secondary buttons, with a log) and Not now (the Primary for a log alone; Escape means the same). The Primary takes
the first focus, so Enter runs it. Headless, the dialog is a pending prompt that does not block the script.

**The headless mode**. `elektrawatt --headless --script <file|->` runs the same registry
actions on the same shell model with no window, no GPU and no display, and writes a deterministic transcript (its rule, the
ID aliases, the order of listed records and the relative paths, is [18](18-quality-security-release.md) §3.17): the
script is JSON Lines `ew.uiscript/1`, the transcript JSON Lines `ew.uitranscript/1` with the observable state after
each step, `ui.describe` returns the visible UI as text for agents, `ui.actions` the list of every action (its ID,
label, shortcut, whether it runs now with the reason when not, and its parameters as `name[?]:type`) in the same
member `describe`, and `view.snapshot` a PNG; `--record` keeps the
committed model commands as an `ew.cmdlog/1` log, and a headless run uses no user settings unless `EW_CONFIG_DIR` or
`--config-dir` names a directory. The structural words of `ui.describe` are fixed machine text;
quoted text is user text, including the option lists of a choice, every dialog-text line and an
unavailable preview's reason. The hidden actions `settings.set`, `first_run.*` and `wizard.*` let a script drive the
first run and the wizard. Whatever the headless mode cannot do, the shell does not do.
The transcript's `canvas` member ends with `renderer` (`auto` or `cpu`, the setting `canvas_backend`), and `ui.describe` prints `canvas renderer auto|cpu`. A headless run has no render state, so its canvas is always the CPU canvas. The check level's `reason-human-only` refusal (`project.check_level`) is described in §9.2.
`elektrawatt --smoke <project-dir>` opens a project read-only, draws its first page and exits.

**Resources.** The sample project, the content packs and the built guide are found next to the executable, in
`share/elektrawatt` one level up, or in the source tree of a development build; `EW_SAMPLE_DIR`, `EW_CONTENT_DIR` and
`EW_DOCS_DIR` override them, and a missing one disables only the feature that needs it (R6).

### 3.10 The command bar, rails, panels, status bar and HUD

The layout of [16a](16a-design-language.md) §5 replaces the menu bar, toolbar and hint strip of §3.2, §3.3 and
§3.9; where this section and §3.2 to §3.6 differ, this section
holds.

| Region | What it is |
|---|---|
| Command bar | A tab row (the app button, quick access Save, Undo and Redo, the tabs Project, Page, Draw, Check, Output and View, the command search) over a command row (groups of large, small and split buttons, More, and the tab's next step, for example Check project on the Check tab). Generated from the registry's placements; Ctrl+F1 collapses it to 33 px, and with no project open (the start page, the first run, the wizard) it is its tab row (16a §5.2). The app menu sits behind the app button (Alt alone, F10), built by tab and group; File has no Import ▸ or Export ▸ (16a §9.2). |
| Left rail and navigator | A rail of entries (Project, Terminal strips, Cables, Potentials, Structure, with History at the foot), drawn as an egui side panel outside the dock; the navigator pane under a 32-px upper-case header with its actions, then the filter and the tree. |
| Properties | Under the navigator, behind a named splitter; Main and Advanced, the other categories open by default; property rows with a one-word provenance chip (16a §6.8). |
| Right rail | Symbol browser and Device browser, which open the symbol and the device browser. |
| Canvas | Canvas tabs with chips; the white sheet on the surround; toasts at the canvas pane's top right; the **tool options card** at the page view's top left while a tool with fields runs. |
| HUD | One status node centred on the page-view pane, with the active tool, the quick tools, the prompt and the zoom control; on the inverse surface. |
| Bottom dock | Messages, Find, Jobs, History and Preview, closed by default, each with an empty state. |
| Status bar | The state and the revision ("V1.0 released 20-11-2026") at the left; findings, job, selection, cursor, grid, zoom, save state ("Saved", "Unsaved changes", "Read-only"), renderer and notifications at the right (16a §5.8). |

F6 cycles command bar, navigator, canvas and Properties (and History while it is shown). The headless describe output
has the `commandbar` section and the `hud` line; the dock tabs' restyle is not built.

