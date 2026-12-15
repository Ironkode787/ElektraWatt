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

The contract is built in two layers. Below the shell, `ew_api::output` has the **field catalogue** (`field_catalogue(kind)`, one `FieldNode` per schema node from one walker over `ew_schema::kind_schema`) and the **property sheet** (`Session::property_sheet`: a header, one section per record kind that every selected record reaches, and its rows, the struct `PropRow` of `crates/ew-api/src/output/properties.rs`, each member with what it holds; a row's value is one value, `Varies` with up to eight texts, or `Absent`). A row's edit target is its **edit route** (`EditRoute`, `crates/ew-api/src/output/fields.rs`), which names the one command an edit compiles to: `fields.set` over the section's targets, `project.settings.set`, or a layout row's own command; or the row is read-only, with its reason. No other command is ever built by the grid, and a route whose command is `HumanOnly` is read-only whatever the tables say. `Session::parse_field_input`, `field_choices`, `command_meta` and `resolve_reference` serve the editors, the exposure check and `select.set`. In `ew-viewmodel` the panel model turns a sheet into rows, the edit buffer, the preview card and the toast (what a card says: [cards and what they say](16-cards.md)), and compiles every edit into exactly one command, as above.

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

### 2.7 Cards

A **card** is the preview of one command that waits for Apply. What a card is made of, what each card says and
where its numbers come from is the chapter [cards and what they say](16-cards.md).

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
- **Keyboard.** F6 and Shift+F6 go between the panes on show (doc 16 §4); Ctrl+PageDown and Ctrl+PageUp switch tabs in the focused dock;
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
draws both on the CPU. Each group's canvas is a pane of F6 of its own, `Focus::Canvas(group)` (doc 16 §4), a press in a canvas focuses its group, and the focused group's active tab is what the
shell calls the current page. The splitter has no accessible name.

The **Find pane** ("Find and replace", `PaneKind::Find`) opens with Ctrl+F or Ctrl+H **below the page view** in the Schematic workspace, not across the full-width bottom dock that the placement rule above names; it is a pane of the workspace file like the others (a build that predates it refuses a workspace file that names it). F6 and Shift+F6 reach it while it shows (doc 16 §4), and closing it (or a workspace reset, load or dock layout change that removes it) drops a replace card it holds.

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
each. Ctrl+N and Ctrl+O work as everywhere, and F6 goes between the command bar, the list, the side column and the
status bar (doc 16 §4).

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
tutorial's `Tutorials`; Browse…, and the line saying where the project is made), the group **The job** (doc 07
§2.8), and
Start from with one radio line per start, each saying in words what it brings (Empty project; each company standard;
Another project…); the company standard used for new projects is chosen first and carries the status badge "used for new
projects" (16a §6.16) after its name. Also copy its pages and the devices on them appears where the chosen start
has pages that hold something, off; Create is `file.new {dir, template, pages, object, reference, drawing_id, customer,
end_user}` and is disabled with its reason while the name or folder is missing or taken.

The group **The job** holds four optional fields in the words of Project properties' rows: Job number, Drawing number,
Customer and End user; the name is the name on the drawings too. Drawing number follows the job number and End user the
customer while nothing is typed in them: the field shows the value it follows in grey, with "as the job number" or "as
the customer" at its right, and Create writes that value; one emptied follows again. One line under the group says
"These print in the title block of every page and on the cover. Project properties changes them later." A job number or
drawing number the frame cannot print (a line break) is refused under its field ("A job number is one line.", "A drawing
number is one line."), and Create waits. By script `file.new` takes the same members, each as given (no member
follows another there), and refuses a number of two lines in the same words before anything is made; one absent or
empty keeps the start's value.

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
committed model commands as an `ew.cmdlog/1` log (the window's `--record-session` writes a person's session as such a
script, §3.11), and a headless run uses no user settings unless `EW_CONFIG_DIR` or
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

F6 goes between the panes on show (doc 16 §4). The headless describe output
has the `commandbar` section and the `hud` line; the dock tabs' restyle is not built.

### 3.11 The session record

`elektrawatt --record-session <file>` opens the window as `elektrawatt [<project-dir>]` does and writes what the person
does there as a UI script (`ew.uiscript/1`, §3.9) that the visual runner replays to the same state:
`elektrawatt --headless --visual --keep-going --script <file>`, run in a folder that holds the files the record names
(the record, a copy of the project, the files it imported). A fault met at the window then comes with its own failing
test. Without the flag nothing is recorded and nothing is kept beyond what the window keeps today; no record is on by
default, and nothing is sent anywhere.

**The files.** The script is written at the path the flag names, the committed model commands beside it as an
`ew.cmdlog/1` log of the same name with the extension `.ewcmd` (`finding.ewui` and `finding.ewcmd`), by the writer
`--record` uses. Before the window opens, `elektrawatt` refuses in words on stderr, with exit code 2, as the other flags
refuse: `--record-session needs a value`; `--record-session is for the window (a headless run keeps its commands with
--record)` beside `--headless` or `--smoke`; `--record-session: <file> exists already; a record never writes over a
file` for the record or its command log; `--record-session: <file>: <the system's reason>` when the file cannot be made;
and `--record-session: <file> is the name of its command log; give the record another extension` for a record named
`.ewcmd`. A write that fails later stops the record with
a banner ("The session record could not be written; it stops here and holds what came before."); the window goes on.

**When a line is written.** The line of an input is written before the shell runs it and flushed, the comment with its
outcome after it, so a crash leaves the record up to the input that caused it, that input included; a path being typed
is written once the person moves on (below). The command log is written again, all or nothing (beside it, then renamed
over it), after each input that changed it.

**The lines.** The head is the header with the label `session of elektrawatt <version>` and two members, which say how
its replay runs: `"clock":"lines"`, by its lines (below), and `"paths":"names"`, its paths names in its folder (below).
Then two comments: how to replay, and what is not written (below). Then a line per recorded input, each followed by a comment for each dispatch
the input made, with the outcome's word and, for a refusal, its key (`# done`, `# refused reason-no-project`,
`# failed`); never the worded sentence, which follows the language, and never a failure's message (`Outcome::Failed`
keeps no kind). A setter that dispatches nothing (a form's field) has no comment. When the dispatch has another name
than its line (an event line, a file dialog's answer), the comment names it: `# done (file.open)`. The script parser
skips a line that starts with `#`. A replay runs a line the window saw refused or failed again: an action line that is
refused or fails there ends it with exit code 1, with `--keep-going` after its last line; an event line's dispatch
does not count. A line that lacks its thing (below) ends it with exit code 1 too, and the run goes on to its last line
with or without `--keep-going`: the replay did not reproduce the session there.

| Input | Line |
|---|---|
| A dispatch the window hands to the shell (`App::dispatch`): a button, a menu entry, a key's action, a dialog's button that sends an action, the canvas's pointer, press, release and rest (`canvas.pointer`, `canvas.press`, `canvas.release`, `canvas.dwell`), the canvas's size (`view.canvas_resize`), a dropped image (`image.file`), Go to's Go (`nav.goto`), the window's close (`app.quit`), the project of the command line (`file.open`) | The action line `{"action":…,"params":…}`. A parameter that names a job or a notification by the number this session gave it (the registry marks them: `ActionMeta::counts`; the Jobs pane's Cancel and Open, a toast's action) is written by what the thing is: `{"action":"jobs.cancel","params":{"job":"pdf"}}`, `{"action":"notifications.run","params":{"action":"undo","entry":"edit"}}` (One thing per line, below) |
| A paste: the action without the clipboard's text, which asks the system for it | Not written; the action with its `text`, which the paste event runs next, is, at its end. A paste the shell refused (a text that is no fragment of the program's) is written with as many empty lines as its text had, never the text: a replay refuses it the same way, and its clipboard counts as many lines. The paste choice card's refusal keeps the text, which a later line pastes |
| A menu only the window draws (`ui.app_menu`, `ui.context_menu`); `ui.dismiss` that closes such a menu | Not written: no shell state; the menu's entry is a line of its own |
| A file dialog's answer (`App::answer_prompt`) | `{"input":"pick","for":"file.import_qet","path":"plan.qet"}`, the dialog named by the action that asked for it, or without `path` when the dialog was cancelled or the system has none; the dispatch it makes is not written again |

The setters of `crates/ew-ui/src/app/requests.rs`, its whole list besides `dispatch`:

| Event | Shell call | Line, or why none |
|---|---|---|
| `PaletteRun`, `PaletteClick` | `run_palette_selection` | What it ran: `{"action":"tools.palette"}` when the run closed the search, then each action the run dispatched, as an action line. The run itself is not replayable: its list is ranked by the recent uses of this run, which shortcuts add to unseen (`note_shortcut_use`), so a replay would run another entry. Written after the run; a comment `# the command search runs its entry` before it stands for a crash inside it |
| `PaletteQuery`, `PaletteMove`, `PaletteField` | `set_palette_query`, `move_palette_selection`, `set_palette_field` | Not written: the run's lines carry what they chose. A replay's open search shows no text and its first entry |
| `Confirm` | `answer_confirm` | `{"event":"confirm","for":"file.close","answer":"save"}` (`discard`, `cancel`); `for` names the question by the action it stands before (`app.quit, symbol draft` for the symbol draft's, `file.discard_journal` for the earlier session's journal) |
| `SymbolAsk` | `ask_symbol_discard` | `{"event":"symbol_ask","action":…,"params":…}` |
| `GotoText` | `set_goto_text` | Not written: Go carries the text (`nav.goto`). A Go to closed without Go is lost |
| `GotoGo` | `dispatch("nav.goto")` | The action line |
| `WorkspaceText` | `set_workspace_text` | Not written: OK dispatches `view.workspace_save` with the name |
| `FormField` | `set_form_field` | `{"event":"form_field","form":"page.new","field":"title","text":"Motor"}`, the form named by its action, as on each form line: a field's change acts besides setting it (New cable type… opens Parts, New page's folio follows its section). A path field's once, when the person moves on (below) |
| `FormTableCell` | `set_form_table_cell` | `{"event":"form_table_cell","form":…,"row":0,"column":1,"text":…}` (no `column`: the row's first cell) |
| `FormTableAdd` | `add_form_table_row` | `{"event":"form_table_add","form":…}` |
| `FormTableRemove` | `remove_form_table_row` | `{"event":"form_table_remove","form":…,"row":0}` |
| `FormSubmit` | `submit_form` | `{"event":"form_submit","form":…}` |
| `DismissBanner` | `dismiss_banner` | `{"event":"banner_dismiss","banner":"error-save"}`: the banner by the key of its text (`Frame::banner_key`), the key alone, never its arguments or its worded sentence; of a banner that says several sentences (a project just opened: read-only and why, its findings, an image not drawn) the key of the first. Two banners have no key and are named by their kind: `failed`, a failure's message, which keeps no key (`Outcome::Failed`: an action's failure the window reports, a job's failed end, an importer's stop as its own crate words it), and `hint`, a check rule's hint, which the rules' catalogue words |
| `DismissToast` | `dismiss_toast` | `{"event":"toast_dismiss","toast":"export"}`: the toast by its key (`Notification::key`), of which one shows at a time. A toast's Close and its 8 seconds are one event; both are written, since a replay's clock is not the window's. A replay closes a toast at its line only (the replay's clock, below) |
| `DisabledClick` | `explain_disabled` | `{"event":"disabled_click","action":…,"params":…}` |
| `JunctionRow` | `set_junction_row` | Not written: Alt+Up and Alt+Down send `junction.member` with the rows. A replay's junction popup focuses its first row |
| `OpenPrivacy` | the platform's `open_url` | Not written: the platform's; it changes nothing of the shell while the file opens |
| The platform's requests: `open_results`, `open_windows`, `open_log_folder`, `print_requests`, `open_documentation` | `take_…` | Not written: a replay's platform answers them itself |

An event line is new in the format; the visual runner replays it through the same `App::apply`, without a frame, as it
runs an action line. The other ways the window reaches the shell are not inputs a person gave, and none is written:
the dock's layout (`set_layout`: the drags of the tile library's tabs and splitters, whose pointer paths egui_tiles
reads), F1's context (`set_help_under`; `help.documentation` carries the topic), today's date (`set_today`), the
window's geometry (`set_window`), the canvas's backend, the shortcut uses of the command search's ranking, the disk
polls and the New project dialog's folders read again. The ends of the exports and of the print pre-dialog's build,
which the window takes in a frame of its own (`poll_jobs`), are written as one wait line before the first input after
them, a file dialog's answer too, naming each by what a replay of the same lines has the same:
`{"input":"wait","ms":100,"jobs":["package","pdf"],"print":2}`, the jobs by the words of their kinds (`pdf`, `table`,
`dxf`, `package`) in the order the window took their ends, the build by its generation. The replay takes those ends
there and no other (without the line, a second export right after the first would be refused in the replay, the first
still running there; with a line that let every job go, an export the person cancelled after another one ended would
be written).

**One thing per line.** A line that stands for an input on one thing names it, and a record's replay acts only where it
has the same: a wait line its jobs and build (above), a pick line its dialog (`for`), a form's line its form (`form`),
a confirm its question (`for`), a banner's close its banner (`banner`), a toast's close its toast (`toast`), an action
line the job or the notification of a parameter (`job`, `entry`). What a line names that the replay does not have is
said in the transcript after the line's own: `{"lacks":{"jobs":["pdf"]},"line":9}` (`{"lacks":{"form":"page.new"},…}`,
`{"lacks":{"for":"file.open"},…}`, `{"lacks":{"banner":"failed"},…}`, `{"lacks":{"job":"print"},…}`), an event, a
pick or an action line that lacks its thing does nothing, and the replay ends with exit code 1 (above); the lines of a
hand-written script, which name no such thing, keep their codes. The other lines name their thing already: an action
line its action and parameters, an ask or a disabled click its action (the command bar, the menus and the symbol
editor send those; none carries a job or a notification).

A thing is named by what it is, never by a number the session counted it with. The window counts in its frames what a
replay counts at other lines, or never: the banner that says an import is running, the toast and the job's number of a
print the platform runs, a toast of the disk poll, a banner the replay's platform raises alone. A line that named its
thing by such a count named another thing in the replay, or none, from there on. So:

| A line names | By | Why it is the same thing in a replay |
|---|---|---|
| A banner | Its key, or its kind (`failed`, `hint`) | One banner shows at a time; its key is what it says, whatever was shown before |
| A toast | Its key | One toast of a key shows at a time (a new one takes the place of the one that shows) |
| An export job, in a wait line | The word of its kind | One export of a kind runs at a time: a second is refused while one runs. Its number is also counted by the frames, where a print the platform runs takes one |
| A job, in an action's parameter | The word of its kind and, from the second of that kind in the Jobs pane, its place among them from the newest (`pdf`, `pdf 2`) | The exports of a kind are started by lines, in the same order in a replay (a print the platform runs is not: below) |
| A notification, in an action's parameter | Its key and, from the second of that key in the log, its place among them from the newest (`export`, `export 2`) | The notifications of a key are made by the same lines in a replay, but for what it does not reproduce (below) |
| The print pre-dialog's build | Its generation | Counted by the lines alone: only `file.print` and `print.set` start a build, each a line; no frame and no answer of the platform does |
| A form, a question, a file dialog | The action it is of | One of each stands at a time, opened by a line's dispatch (a drawing import's dialog by the import's end: below); a second of the same action takes the first's place by a line, in a replay too |
| A row or a column of a form's table | Its index | The form is named, and only its lines change its rows |

A hand-written script may still give a job or a notification by its number: a number goes to the action as written.
The Jobs pane keeps the last 20 jobs and the log the last 100 notifications, the oldest finished first to go, and a
replay that ran a print or showed a notification at another line keeps others at that edge: a line that names a thing
by a far place (`pdf 19`) can find it gone there and lacks it, never another thing.

**The replay's clock.** Nothing of a record's replay happens by the runner's own time: the runner reads the header's
`"clock":"lines"` and runs the window on its lines' clock (`Clock::Lines`), whose frames change no state. A script
without that member, as a hand-written one, runs as before: its frames wait for the running jobs, a toast goes after 8
seconds of frames, the canvas rests by the frame clock. What the window does by its clock, and how a replay meets it:

| Clock | In the record | In a record's replay |
|---|---|---|
| A job's end: an export (PDF, table, package, DXF set) and the print pre-dialog's build | The wait line that names it | Taken at that line only: each export waits before it writes its file on a hold of its own (`Frame::hold_jobs`), which only the line that names it lets go, and no frame or step takes an end, so a cancel before the line is a cancel there as in the window; an export that fails before it would write, and so ends before its hold, is left to its line as well; the line takes the ends as a step that waited for them, so none is an unseen failure at the end. A record cut short while an export ran (the window closed before it took the end, so no line names it) ends with the export held: the replay lets it go to its end, as a run's end lets every job go, and says so after its last line, `{"held":{"jobs":["pdf"]}}` |
| A file dialog standing open | The pick line | Open until its pick line answers it: frames meanwhile (a wait line's) answer nothing |
| A QET import's, a re-import's, a drawing import's, a read's end, and the look for the recent projects' folders | None | A scripted window awaits each at the line that starts it, so its end waits for no time. The window takes it some frames later: what the person did meanwhile is not reproduced (below) |
| A toast's 8 seconds | `toast_dismiss` | Closed at its line only: the toast's time stops once it has faded in |
| The canvas's rests (80 and 300 ms) | `canvas.dwell` | At its lines only: the canvas does not rest by itself |
| The New project dialog's folders read again each second | None | Read when a frame runs: they read the disk, which in a replay only its lines change, so any frame reads the same |
| The project on disk polled every 3 seconds | None | Never on the frame clock (`project.check_disk` is a line); a change made outside the window is not reproduced |
| The dock's layout written a second after a drag | None | No drag in a record, and the layout changes no state of the replay |
| A double click on the canvas, the type-ahead of the navigator and of a chooser, a tooltip | The lines of what they dispatched | None of them: they read the window's pointer and keys, of which a record holds none |
| The toasts' fades, the job field's 200 ms, a new card's highlight, the canvas's tiles; the caret's blink | None | They change only the picture (the blink is off on the frame clock) |

**The new records' IDs.** The window names what a person made by its ID (a selection, most edits), so a replay makes
each record under the ID the session gave it. While the window records, every session the shell makes mints its new IDs
on the record's tape (`ew_ids::IdTape`): from the system, as without a record (ADR-0004), and kept in the order minted.
After the line that minted them comes an ids line with all of that line's IDs: `{"ids":["019b…","019b…"]}`; the IDs a
job's end minted in a frame of its own follow its wait line, and those of a command search's run follow the last action
it ran. The visual runner gives a line's ids lines (comment lines between are skipped) to the tape of its own sessions
before it runs the line; each mint then takes the next given ID whole, its time and its random bits, so the
replay's record has the window's ID. A line that mints more IDs than its ids lines hold mints the rest from the
system, one that mints fewer leaves the rest, and the run goes on; the first such line, in a script read from a file
that holds an ids line, gets one transcript line after its own: `{"ids":"ran out","line":12,"minted":1}` or
`{"ids":"left over","line":12,"left":2}`, `line` the line's number in the script. A script without ids lines, as a
hand-written one, mints from the system and says nothing of it; from stdin the runner reads no line ahead, so an ids
line there is left over. The tape is put in at the one place the shell chooses a new session's source of IDs
(`new_ids`, for every session it opens, creates or imports), set by `App::record_session` for the window and by the
visual runner's driver for a replay; the engine does not know of it. A new ID minted beside the engine on a session's
path comes from the same source (`Session::ids`): a new project's ID and its template's scratches, a part's draft, a
symbol's identity when it is saved, My parts when a save makes it. A mint beside it is a finding of `cargo xtask rules`
(`mints`) unless a comment `// mint:` says why no record holds the ID (the lock's name, a temporary file's, a tool
beside any session such as `ew symbol publish`). A UUIDv7's leading 48 bits are the time it was
minted, so the ids lines hold the session's times to the millisecond: when each new record was made. They are written
only with `--record-session`, as the rest of the record.

**What is never written.** A path the person did not choose as the record's own. Which values are paths, the actions
say by their types: a parameter whose signature types it `path`, and a form's field whose form's action types it so.
Each is written as its last part (`C:\…\Rookkast 7.ew` as `Rookkast 7.ew`), as a file dialog's answer is written as
its name; a text of another type is written as typed. So a value the window sends in a path
parameter is a path and nothing else: New project's Create sends the built-in template as an empty `template`, and the
wizard's logo file, typed, goes by `wizard.logo`, as Browse…'s answer does.

Every parameter a file dialog answers and every form field that offers or holds paths of the machine is typed `path`
(`Frame::need_path` asserts the one, a test that opens every form with a template of the person's own the other):
a record never holds a path the program put in a line. At the one place a line is written the writer cuts one thing
more: a text that is itself a path in the home folder, the temporary folder, the folder the program was started in,
the settings folder or an open project's folder (compared without regard to the separator and, on Windows, to case) is
written as its last part, the home folder itself as nothing, and a comment after the line says so. Any other text a
person typed is written as typed, in the record and in the `.ewcmd` beside it, a name and a path inside a sentence
too: read a record before you share it.

A path is not written while it is typed. Each key sets the field again in the window; the line of a screen's own
control called with one path (New project's and the wizard's Folder, the wizard's logo) or of a form's path field is
held until the person's next input and written once then, unless that input sets the same path again over a setting
that was done. A crash while a path is typed loses it, and the record ends with the last one typed.

The header's `"paths":"names"` says that the record's paths are names: the replay finds each in the record's folder,
as it finds a dialog's answer, which is why it runs in one folder with the files. A script without it, as a hand-written
one, gives its paths to the shell as written. A name, not the path relative to the record and not a placeholder: its
paths name no folder of the machine it was made on (a user folder carries the person's name), it replays on another
machine and drive, and it needs no mapping given to the replay. Two files of one name in two folders read as one in a
replay; a file outside its folder is copied in, a template New project started from too; a folder typed without its
drive (which New project reads from the projects folder) is found in the record's folder. No personal name read from
the system (the user name of the project's lock file never reaches an action).

**What a replay does not reproduce.** The time between inputs (the replay runs on its own frame clock); the pointer's
paths of the dock's drags and the layout they leave; the window's size and scale (the canvas's size is in the
`view.canvas_resize` lines, but a wait or a pick line runs frames in the replay's own window, which size the canvas
again, so the page's zoom after one is the replay's; give the replay `--window` and `--ppp` for pictures); the window's
settings (the visual runner runs on its own: English, the light theme, the comfortable density, the CPU canvas, scale
1, no minimum text size, reduced motion); today's date (a replay's is its own); the person's own libraries outside
the project that were there before the session, My parts above all: their IDs are theirs, so a replay that saves into
its own My parts makes it under a new ID (its line's IDs run out), and the project's copies of its items name that
library; the system clipboard (a paste is written with its text, a refused one without); the platform's answers (a
replay's answers a written file's open and a second window as done, as the window's system mostly does, so a banner
the window showed where the system could not open one is not shown there; it names the guide's page in a toast where
the window opened the page in the browser; a print, below); a file dialog the system could not show, which the window
says in a banner and the record writes as a cancelled pick, so the replay shows no banner; the commands only a person
may give (`HumanOnly`: a release, an approval, a waiver, the checks' settings `project.checks.set`, a purge) and their
undo and redo, which a replay refuses, no person driving it (`ShellModel::new_scripted`), where the window did them,
so it ends on another project; and the command search's text and highlight. The record says what the person did and
in what order; it is not a recording of the screen.

Two things run for a while in the window and not in a replay, and no line pins their ends (a hold as the exports have
is not built for them). What the person did while one ran can meet another thing in the replay, and where a line then
lacks its thing the replay ends with exit code 1 as anywhere: it did not reproduce the session there.

- **An import in flight** (a QET import, a re-import, a drawing import, a read). The window shows "Importing <file>…"
  and takes the import's end some frames later; a replay ends it at the line that starts it. The lines of what the
  person did meanwhile therefore run in the replay after its end: without that banner, and with what the end opens (the
  import card, a re-import's proposal or card, a drawing import's dialog) open already. Most run the same. A close of
  the banner does nothing, and the transcript says `{"lacks":{"banner":"banner-importing"},…}`. An Escape (`ui.dismiss`)
  closes the card there, which the window had not opened yet: the card's own lines after it are `refused` in the
  transcript (`file.import_qet_apply`: `reason-no-import`) where the record's comment says `# done`, and the replay ends
  on another project than the window. The IDs the import's end minted stand in the record after a later line, so the
  transcript says `{"ids":"ran out",…}` at the import's line.
- **A print the platform runs.** `print.send` hands the built set to the window, which gives it to the platform in its
  next frame: the print is a job in the Jobs pane until the platform says its end, and a toast says how it ended. A
  replay gives it to its own platform in the frames of the next wait or pick line (in none, without one), and that
  platform has no printer: the print ends at once, as a job no line ever sees, and its toast says that printing is not
  available. So the newest toast in a replay's state can be that one where the window's was another, and a close of
  the print's toast (`"toast":"print"`) closes the replay's or says `lacks`. Cancel on the print's row of the Jobs pane
  is written `{"action":"jobs.cancel","params":{"job":"print"}}`: it does nothing in the replay, and the transcript
  says `{"lacks":{"job":"print"},…}`. The window never writes a Cancel that names no job: the Jobs pane's Cancel names
  its row's, and `jobs.cancel` has no menu entry, key or place in the command search. Such a line, written or edited
  by hand, cancels the newest job that runs: in a replay an export, never the print, whose wait line then takes its end
  as cancelled, no file written; with no export running it is `refused` (`reason-no-running-job`).

**The dispatch log.** `ShellModel`'s dispatch log (`set_dispatch_log`, `take_dispatch_log`), on for the visual runner
and for a session record and off otherwise, keeps for every dispatch the action, its parameters, the outcome's word, a
refusal's key and whether another action's handler dispatched it: `dispatch` keeps a depth around the handler's run,
and an entry made at a depth above zero is marked nested. The log is flat, the outer entry first; the record writes
outer entries only, since the replay of the outer one runs the nested ones again. The window's own ring of its last
256 dispatches, a second log that only tests read, is gone; they read the shell's log.

