# User experience and user interface: the interaction model

A chapter of [User experience and user interface](16-ux-ui.md), whose table says where each section lives.

---

## 4. Interaction model

### 4.1 Principles

1. **Keyboard-first, pointer-complete.** Every action is in the palette; frequent ones have keys (NFR-A11Y-01).
2. **Escape is always safe.** Following the routing order of §4.2, it first closes the topmost transient (popup,
   palette, dialog), then cancels the active tool, then clears the selection. It never changes the model (FR-UI-016,
   NFR-UX-07).
3. **One gesture, one undo step** ([06](06-schematic-editor.md) §3.9).
4. **Preview before anything bulk or identity-changing** (FR-UI-022, §7.5).
5. **Nothing modal while a job runs.** Progress lives in the jobs panel and status bar (NFR-UX-07).
6. **Derived values look derived.** Changing one means an explicit override or freeze (§6).
7. **No time limits and no focus stealing.** A finished job never moves focus or switches the page (NFR-A11Y-04).
8. **Standard vocabulary.** Device, function, connection point (CP), interruption point (IP), potential, structure
   identifier; EPLAN and QET terms work as aliases (NFR-UX-03).

### 4.2 Input routing and focus

Key events go to the first consumer in this order:
1. IME composition or a focused text field;
2. a modal dialog or popup;
3. the active tool of the focused canvas;
4. the focused panel (arrows, Enter, F2, Delete, type-ahead);
5. the keymap context of the focused pane (`canvas.page2d`, `panel.table` …);
6. the global keymap.

Single-key bindings without modifiers (W, R, M) are inactive while a text field has focus. Each window has one
focused pane, shown by a 2 px focus ring in the `focus` token (§11) and announced through AccessKit.

**F6 and Shift+F6 go between the panes the screen on show has**, in reading order, cyclic, and never to a pane that is
not drawn: the one list is `Whole::stops`, a `match` on every screen, which `whole_window_keys` holds to the panes
the frame drew. The command bar comes first and the status bar is a stop on every screen. The project has the
navigator on show (a tab behind another is no stop), the rail, the canvases, then Properties, Find, History, Preview,
Jobs and Glossary where their tabs show; Parts its list and its sheet; the symbol editor its outline, its drawing and
its properties; the start page its list and its side column; the first run and the wizard their step. **The keys
always belong to something on show**: no ordinary key ever goes nowhere. Which pane that is, the window marks only
while the rings show (from the first Tab or F6 until a pointer press, below); the keyboard therefore moves only when
the pane that holds it leaves the screen or a person names another. When
the pane that holds the keyboard leaves the screen, the keyboard moves at that moment (`Whole::keys_follow_the_screen`):
a click on another tab of its dock, or a command that brings a tab forward, gives it to that tab's pane; its column
collapsed to the rail, its dock or Properties closed, another workspace or the pane removed gives it to the page.
**A toggle that brings a hidden pane back leaves the keyboard where it is**: the rail's column brought back by its
own entry (Ctrl+1 to Ctrl+9, a click on it, the entry chosen in the command search) or by a panel's button whose
navigator it holds; the bottom dock by Ctrl+J, whatever panes it holds; Properties, History, Jobs, Preview and the
glossary by their own commands; a workspace returned to or reset. With a selection on the page, Delete after any of
them is still the page's. **Delete in the Pages tree takes a page only where a person chose its row there** (a mark, or
the cursor moved to it); the open page's row, where the cursor rests by itself, is no choice, and Delete then takes what
the drawing shows as selected. A selection made elsewhere and a click beside the rows end the choice, and the waiting
card of its Delete goes with it. **A command or a click that names a pane gives it the keyboard**: a focus command (F6, E and
`props.focus`, `ui.focus`), Ctrl+F, `navigator.show` and `messages.show` and the commands that run them, a rail entry
other than the column's own (with the column on show or collapsed: it brings another pane forward), a panel's button
that brings its table forward over another tab, a click on a dock's tab, a click inside a pane. The one exception to
the moves: a table covered by the Preview
card of its own edit keeps the keyboard, with only the window's own keys meanwhile (Ctrl+Enter is Apply), and has it
again when the card closes (the card's tab closing shows the pane it covered). `Whole::key_focus`, the focus among
`Whole::stops`, is the net under the rule: a pane not on show never takes a key. F6 moves the keyboard and nothing else: no dock swaps, no tab opens, no pane comes forward. It works from a text field, which
gives the keyboard up (what was typed is kept, or committed where losing the focus commits); the rail's active entry
and the status bar's first field take the keyboard when F6 reaches them. Inside a pane Tab goes through the pane's
controls in reading order (each row of a list is one; a control Tab reaches out of view scrolls into view) and on into
the next pane after the last, Shift+Tab the other way: no pane wraps Tab or takes it back. The shell's focus follows
the landing in the same frame (`ui.focus`), so the two are never apart and F6 goes on from the pane Tab came to. The
canvas is the exception: Tab and Shift+Tab step what the page has to step (a placed symbol's proposals, a cabinet
page's things, a selected wire's handles) and, past the last (before the first) or with nothing to step, hand the
keyboard to the next pane (the previous), as F6 does; the page's tab strip (Back, the tabs, their Close) is the
canvas's. Every stop shows where the keyboard is: a control its focus ring, a pane no control of which holds it a
2 px ring round itself. The rings show from the first Tab or F6 until a pointer press, which hides them. A click on a
command (a button of the command bar, the HUD, a toast) gives the keyboard to the page shown; a click on the command
search does not: the palette opens over the place that has the keyboard, so a command found there runs where it would
have run before the click. An action that needs a navigator with the keyboard says, when the navigator is open
without it, to click in it ("The strip editor is open but does not have the keyboard: click in it first"), not to
open it. This paragraph is the one statement of the order; the other documents point here.

The page navigator takes its keys through its own context; step 3 is described below. Every registry action
has a **context**: `global` (every action of no other context), `canvas` (the grid-cursor actions, F, Shift+F and
Ctrl+Shift+F) and `navigator` (its row keys). The window binds a context's chords only while the model's focus is in
that context, and single keys never fire while a text field has focus. The model's `Focus` is the navigator or a canvas
group; the window gives egui's keyboard focus to that node each frame and tells the model when egui's own traversal
lands on a node. Headless scripts start with the canvas focused, so a canvas action needs no focus step. **Pointer
rules:** a primary press in a canvas focuses its group first. A primary click (press and release within 3 points) on a
cross-reference follows it, as does F on the link under the grid cursor, else under the hovered link; the 3-point
slope separates a click from the start of a drag. **The mouse's back and forward buttons act on the focused group**
(`nav.back`, `nav.forward`), which is not always the group under the pointer. The navigator's row cursor follows the focused tab's page until the user
moves it with the arrow keys, and then stays on the row the user chose while that row is shown, also after a jump made
from the canvas or a link, until something else is selected. The transcript's `navigator.row` is `null` while the
cursor follows the current page.

In step 3 the active tool of the
focused canvas takes the keys of the `canvas` context (§4.4) and the pointer events (§4.5). A click on a link is
the Select tool's `Follow` output; F stays the shell action `nav.follow` (above). **The Escape chain** runs in this
order: a popup or dialog, then the link preview, then the tool's own step, then back to Select, then clearing the
selection; with nothing open Escape reaches the tool through `ui.dismiss`. A click beside a floating overlay and its
close button are `ui.dismiss` too ([16a](16a-design-language.md) §6.12). A busy tool is escaped (its overlay,
preview and link preview cleared) on any change of the focused group, tab or page. **The pointer rule:** the canvas
takes the primary button's presses and releases from egui's pointer-button events in order, each with its own position
and modifiers, so a press and a release in one frame (a touchpad tap, a slow frame) still click. A press counts as the
tool's only when the canvas's widget response got the primary button (egui's widget hit test), so the splitter's grab
area between two groups (about 5 points into each pane) never starts a band. A press is the widget's it lands on: the
window's style sets egui's interaction radius to 0, which let the widgets under a floating surface (a menu, a popup, a
toast, a card) take a drag that started within 5 points inside its edge and a press beside a widget take the nearest.
The middle button and Space+drag still
pan, and a primary press focuses its group first. A group hidden while a press is held (side by side turned off, or
its last tab closed by keyboard) is not handled.

### 4.3 Command palette

Ctrl+K (⌘K) opens the palette over every registered action (FR-UI-012). Ctrl+Shift+P is an alias for users of
code editors.

| Prefix | Searches | Example |
|---|---|---|
| none or `>` | actions, by label, aliases and ID | "renum" → Renumber devices… Ctrl+Shift+N |
| `@` | objects: tags, part numbers, potentials, wire IDs (find index) | "@-102F" → -102F1, -102F2 |
| `#` | pages by folio, title, tab or kind, as the plain search finds them | "#pneu" → 106, 200; "#panel" → 902, 904, 905 |
| `:` | a cell in the project's xref format | ":103-A1" opens folio 103 with A1 centred (FR-UI-039) |
| `?` | help topics and rule IDs | "?EW-POT-013" |

Without a prefix the search ("Search commands and devices") ranks among the actions the panels of the left rail by
their names ("Unplaced devices"), the pages by folio, title, what their tab reads (folio and title, "913 Door") or kind
in words ("panel" → 902, 904, 905, each saying
"Page · Panel layout") and the rows of Project properties by their words and the rows they stand under ("rail fixing",
"hole pitch", each saying "Project properties · Workshop"; Enter shows the project's sheet filtered to the row); a
row of Project properties ranks a step below an action of as good a match, and a command's name finds the command
before the pages of that title. Then it lists the devices, terminal strips and cables whose tag holds the query
("X1031" → -X1031); `>` keeps to the actions.

- **Ranking** is the deterministic score of §15.1, with a recency boost from the last 50 invocations. An empty query
  lists the eight most recent actions.
- **Aliases** come from the glossary (§9.3): "folio report" finds *Insert interruption point*, "master/slave"
  finds *Show all representations* and *Make auxiliary function*, "plot frame" finds the page frame setting,
  "message management" opens the messages panel, "CDP" finds *Insert wire annotation*. "Update reports" finds an
  explanation entry, "Reports are always current", that links to its documentation page.
- **Disabled actions** are listed after the enabled ones of their class (§15.1), greyed, with their reason. An action
  that needs its target runs on the one the selection gives it, however it was selected (its symbol on the page, its
  row in a panel, its `@` entry), enabled as its entry in that thing's menu is (Rack… with a station selected; doc 16a
  §6.13, the one function that decides a thing's entries); where the selection gives none, or several (a fluid line's
  media), it is greyed "Needs a file or a selection: use its menu".
- **Parameters.** An action with a parameter schema opens an inline form generated from its JSON Schema and
  pre-filled from the context. Example `numbering.renumber`: scope (selection, pages, structure, project; the
  selection by default), scheme (pre-filled `{page}{letter}{counter}`, the token set of
  [03](03-domain-model.md) §8.2, with a live sample "-102F1"),
  include frozen (no), order (column then row). Enter runs it; a `Cost::Bulk` command opens the preview (§7.6).
  The form's foot line says what Enter does: "Enter applies", and for an action whose declaration says that it
  shows a preview first (`previews`: Move to page…) "Enter shows the preview: nothing changes before Apply".
  At the foot's right stand **Back** (Secondary, what Esc does) and a Primary button that does what Enter does,
  **Show preview** for such an action and **Apply** for every other, so a form a mouse started is finished with the
  mouse; where Enter would be refused before the action runs (a row not of its type), the Primary is greyed with the
  sentence the form would show, the row named by its label.
  An action asks only for a parameter it cannot run without, a required one of its signature; one that asks for a
  parameter itself (a dialog) has it optional. A `page` parameter offers the pages the action takes (Move to page…:
  the other pages of the kind of the page shown, then a new page). The same form asks when the action is started without the parameter
  anywhere in the window (its button, a right-click entry, a key): no start answers "Missing parameter". A parameter
  no form can ask for (a file, a selection) is refused in words that point to its menu; a script that leaves out a
  required parameter is answered with the parameter's name.

### 4.4 Keymaps

```toml
[meta]
name = "EW"
version = 1

[[bind]]
keys = "W"                     # letters and digits bind by logical key
action = "connection.draw"
context = "canvas.page2d"

[[bind]]
keys = "phys:BracketRight"     # punctuation binds by physical key; the label follows the active layout
action = "cp.next"
context = "tool"
alt = "Alt+N"                  # second binding for keyboards without that key; Alt+Right stays "Forward" (06 §6)
```

The bindings are generated from the action registry (`ActionMeta.shortcut`, their one source), so the keymap file of
the EW preset is its written form; the generated keymap reference (`docs/book/src/reference/keymaps.md`, from the
keymap sheet) lists every binding per preset and context, and the action map (`cargo xtask gen-maps`) every action.

- **Presets.** "EW" and "KiCad-like" (FR-UI-013; the KiCad-like preset is the EW preset with A for Place instead of
  I and G beside M for Move); "EPLAN-like" ships only once EPLAN users confirm its bindings (FR-UI-014). The user's
  `keymap.toml` replaces the preset's bindings of the actions it names; a binding for an action the build does not
  know is kept and listed as unused.
- **Contexts and chords.** The contexts are the registry's six (`global`, the parent, and five children): the four of
  the focus (`canvas`, `navigator`, `properties`, `find`) and `symbol_editor` (while the editor shows, its drawing takes of the canvas's keys those of its tools and of what
  acts on its selection, which run the editor's own actions, `keymap::context_takes`). The window asks the keymap which
  contexts hold the keys (`keymap::key_contexts`). An action only the window runs, a menu only it draws, is in the
  registry too (`window_only`): `ui.app_menu` (F10; Alt pressed and released alone runs it as well) and
  `ui.context_menu` (Shift+F10 and the menu key, on the canvas); dispatched to the shell it is refused in words. So
  every key of the window is a binding, and a rebinding holds wherever it applies. A chord
  is unique within its context: equal chords in one context are a conflict, a child context's chord over a global one
  shadows it (Ctrl+D duplicates on the canvas and fills down in a table; Shift+Enter finishes the tool on the canvas
  and opens the multi-language editor in the property grid; Ctrl+Enter is `canvas.activate_alt` on the canvas,
  `preview.apply` in the property grid and `find.replace_all` in the find pane). Where one focus needs another
  meaning for a chord, the shell maps it (Alt+Up and Alt+Down are `strip.move` while the Terminal strips navigator
  has the focus and `pages.move_up` and `pages.move_down` elsewhere), so the conflict rules still see one binding per
  chord.
- **Reachability.** No preset uses Ctrl+Alt+letter, because AltGr equals Ctrl+Alt on Windows and produces
  characters on QWERTZ and AZERTY layouts, and the reserved chords (Alt+F4, Alt+Tab, Win+anything) are refused.
  Letters, digits, named keys and `Plus`, `Minus` and `Equals` bind by logical key, punctuation by physical key, so
  every action of a preset is reachable on QWERTY, QWERTZ and AZERTY without AltGr (NFR-I18N-06; §15.5); the keymap
  rules check it per layout. Checking `]` and `[` on German and French keyboards by hand is an owner item. A chord
  is pressed with its modifiers exactly (Shift+F10 is not F10, Alt+W not W); a digit or a symbol key also takes an
  extra Shift, which a layout may need to type it (`1` on AZERTY, `+` on US).
- **Key caps.** One display function (`keymap::display`) shows every physical key as its US key cap (`phys:Minus`
  reads "-", `Shift+phys:BracketLeft` "Shift+[") in every text a person reads: the editor's texts, the chips, the
  menus and the HUD; the `phys:` grammar stays in the keymap file. A text that names a key for a way out takes the
  user's binding ("Press D for a target" with the EW preset) and names the action by its title when nothing is bound.
- **Focus.** A text field that has the keyboard focus keeps its own keys (copy and paste, and the letters a tool
  would take); a find field that takes the focus makes its pane the shell's focus, so Tab and Shift+Tab move between
  its fields and never reach a canvas chord. A pane takes its own navigation keys (the property grid the arrows,
  Home, End, Enter, Space and the keys that start an edit; a chooser Up, Down, Home, End, type-ahead, Enter and
  Escape; a creation form Enter to create, Escape to cancel and Tab to move on). F6 moves the focus between the panes
  the screen on show has (§4, "F6 and Shift+F6 go between the panes"). Copy, cut and paste on the canvas come through the platform's
  clipboard events, so on Windows egui-winit's Shift+Delete cuts too. Find and replace is Ctrl+H on every OS.
- **The keymap editor** is Help ▸ Keyboard shortcuts (`help.shortcuts`): search, Record (the recorded chord replaces
  the action's bindings in its registry context), Reset per action, refused edits with their reasons ("M is already
  Move in the canvas."), what a changed binding shadows, the unused bindings, the Menu-key note while a chord is
  recorded, Import keymap… and Export keymap… (the full effective keymap). An action is Changed when its effective
  bindings differ from the preset's. An edit applies at once and is written only when the keymap has no error; while
  the file could not be read, or a refused one could not be copied aside, edits apply for the session and the file is
  left as it is. The editor lists conflicts and shadowing only.
- **Native file dialogs** run on a thread of their own, and the answer returns to the shell by a channel and a
  repaint request, so the card or dialog raised after it is painted at once without pointer input; on Windows the
  dialog is owned by the main window, which takes no input while it is open.
- **Rows of the Terminal strips navigator.** Delete (`table.clear`) with the cell cursor in the key column (Strip)
  takes the rows whole: it deletes the marked terminal rows' terminals with their symbols and the wires drawn to
  them, one undo step, and its toast counts the wires as the page's Delete does; marked accessory rows it removes in
  one step with its toast; terminal and accessory rows together it refuses; in any other column it clears the cells.

### 4.5 Tool host

Tools are the state machines of [06](06-schematic-editor.md) §4. The host in `ew-ui` keeps one active tool per
canvas (activating another cancels the current one), routes `Transient` to the GPU overlay, `Preview` to a fork
job (dropping results older than the current revision) and `Commit` to `Session::execute`, and returns to Select
after Escape. It shows the tool's `status_hint` in the status bar and announces state changes as a polite live
region: "Wire: routing from -102F1:2. Click a connection point; Backspace removes the last bend; Escape cancels".
Tool options (Place: variant A–H, representation type, autoconnect; Wire: orthogonal, sticky) sit in a strip
above the canvas, never in a dialog. Layout and 3D tools ([12](12-panel-layout.md) §12) use the same contract.

The tool host and the tools live in
**`ew-viewmodel`**, toolkit-neutral and drivable headless; `ew-ui` only paints (the overlay, the status hint and the
live region). The host keeps **one active tool per window**, acting on the focused group's canvas, not one per canvas:
activating another tool cancels the current one, and focusing the other group sends Escape to a tool that is not in
its first state. So a tool's `Preview` is evaluated through `Session::preview`
on the UI thread after the pointer has rested 80 ms (the action `canvas.dwell`, so no timing lives in the model), and a
fork job off the UI thread is not built; and tools receive the prepared page tables and no `World` (doc 06 §4.1).

Select is the default tool. The host handles the tool's
output as follows: overlay items go to the canvas overlay, `Select` replaces the selection, `Follow` navigates the
focused group, and a preview or commit goes to the session (one output per event). **Previews** run on the UI thread
through `Session::preview_with`, once per changed command or revision, with the derived diff as the semantic ghost and
a stale state when the revision moves on; the fork job off the UI thread is not built. **Commits** in the window go
through `Session::commit` of a fresh equal preview, else `Session::execute_with`; headless they go through
`Session::run_script`, the `command.run` path, where a `HumanOnly` command is refused and `--record` holds the line. A
commit is refused on a read-only project (`reason-read-only`). A tool's preview does run on a read-only project and
shows as ready, since a preview is a read; only the commit is refused, and no extra badge shows.

The window measures the pointer's rest and sends the hidden action `canvas.dwell` after 80 ms and after 300 ms, so no
timing lives in the model. At 300 ms over a link, while the tool wants hover (Select yes, Measure no), a preview popup of
the target page opens next to the pointer (320 × 200 points, drawn from the same tile pool and page-content cache, with
the page bounds and a crosshair at the target); any pointer move, cursor move or view action closes it, and the status
hint reads `Click or F: go to <target>` (§3.6). Headless, `canvas.preview_snapshot` (`path`) writes the popup's image as
a PNG, as `canvas.snapshot` does for the page, and is refused without a preview. Under Measure the entity hover
outline and the link hover and preview are not drawn, while the transcript's `hover` member and describe's `canvas
hover` line still report the entity under the pointer: the transcript reports the model's truth, the tool only decides
what is drawn.

**The status hint and its announcement.** The canvas node's polite live region (§10.1) announces the active tool's hint
only when its text changes. "<n> selected" wins in the same step and stays until the cursor moves; an identical text
(for example a second `1 selected`) is not announced again. Measure's readout is announced on Press and on Activate
(NFR-A11Y-01).

**Preview chips.** The semantic ghost (the `before -> after` texts and the stale badge) shows as chips in the canvas's
top-left corner, because the derived diff carries no positions; placing them by the tag's position is not built. The
chips must not cover the statistics panel. The link preview popup has no AccessKit node (the status hint names the
target).

The committing tools: **Place** (armed from the picker, a dashed outline with connection-point marks and a label with the variant letter, the target and, after the 80 ms preview, the predicted tag; it stays armed after a placement; Escape disarms), the **keyboard move** (M) and Select's **drag rows** (a ghost, rubber bands and the readout `dx … dy … mm`, in grid steps), the **transforms** and Delete on a selection, and **Change symbol** (the exchange ghost names the unmapped connection points from the command's notices). The **tool strip** above the canvas shows, as read-only text, the active tool's label and what it floats or drags as the transcript's `ghost` says it (Place: the symbol, the variant letter, the target, the letter or strip and the predicted tag; "(new strip)" until the first terminal prints a new strip's tag); the options themselves are set by keys and hidden actions, and nothing is shown for Select at rest. A **double click** finishes the active tool: its second press is sent as `tool.finish` and its release dropped, measured by the window on egui's input clock: two presses within 0.5 s and 4 points (not the platform's interval), the one rule by which every row, button and field of the window double-clicks too; no timing reaches the model. A pending move is cancelled when the selection, the revision or one of its representations changes, and Delete cancels it before deleting. Previews, commits and the read-only refusal are as above; a preview's chips stay in the top-left corner.

The **Wire tool** (W) snaps a connection point, a junction, a point on a wire segment or the grid (Alt suppresses object snaps), draws a dashed routed ghost with the length readout, fixes a bend on each grid click, removes the last bend with Backspace and commits exactly the ghost's route; it draws the page type's kind and is disabled where that kind is not built ([06](06-schematic-editor.md) §2.2). The live region announces "Wire: routing from <label>. Click a connection point; Backspace removes the last bend; Escape cancels". **Proposals** are dashed stubs on the Place ghost, Tab cycles them, and Alt (Ctrl+Enter from the keyboard) places without them; a move shows its proposals and never commits them. **Route edit** drags a segment or a bend of a selected connection by its round handles (Tab and the arrow keys move a handle, and Route routes the selected wires anew); a moved first or last segment keeps a stub at its end. The **junction sequence editor** is a popup on exactly one selected junction. **Three rules from the window check:** a page or tab change ends Wire, a handle's drag, Place and Change symbol and Select takes over, the selection kept; the **tool strip's row is always reserved** (Select shows a hint there at rest), so the canvas is one row shorter at rest and never shifts under the pointer when a gesture starts; and a ready preview that changes no tag and no cross-reference text paints **no chip** (a route edit, a move, a wire that changes only potentials or wire numbers): the readout and the strip carry it. An undo or redo drops the tool's overlay and preview. A refused action writes its reason in the status bar, and Edit ▸ Junction sequence… says "Select exactly one junction" while disabled.

Routing a page or a selection is Route ([06a](06a-drafting.md) §7.1). The Wire tool's HUD says "No clear route: the wire stays a dashed line without a route. Click free points to lead it,
or route it later with Route." while its ghost is the
unrouted dashed line, "Bend placed: click a connection point to end the wire." after a bend, and "This junction
already joins three wires: end on a wire to make a new junction." over such a junction. **Connect on move** (C): a
drag of representations commits the proposals it shows with the move, C turns this off or on
for the session, and the move's HUD and the status bar say "C Connect on move: on" or "off", the key taken from the
keymap; Alt held at a drag's release moves without them, and the keyboard move (M) follows the session's setting,
since only a drag's release reads the modifier. On the release of a move the wires whose followed route would break
a hard rule, bend more or stay unrouted are routed again in the same undo step.

Text/Text edit input updates the ghost while typing and the 80 ms dwell preview before an explicit Enter commit; Escape cancels. Bound Text commits at its press. Graphic and Structure box use Shift+Enter or a double click for tool.finish; a two-corner box outline becomes a rectangle before its fields/Enter step. Marker fields determine the ghost and commit text, and angle is 90 degrees only when all crossed segments are horizontal. A new drawing-tool activation, including the same action and page/project reset, resets the displayed marker/structure drafts to that tool's defaults; editable drafts survive ordinary frames and outline transitions. Changing the page cancels every drawing tool. Text edit uses F2/double click on a free text and refuses a read-only page; Tools ▸ Wire annotations selects the checked project marker mode.

### 4.6 Selection

- Click selects; Shift+click adds; Ctrl+click (⌘) toggles. A rubber band dragged left to right selects enclosed
  objects, right to left touched objects (06 §4.3); the hint line says which while it is drawn. Ctrl+A selects everything on the page or every row of the
  filtered table.
- Selection filters and "show all representations" are those of 06 §3.7 and FR-DEV-019.
- The selection is announced as a live region: "-102G1, power supply 24 V DC, 7 connection points, 9 wires"
  (NFR-A11Y-02; the counts of [08](08-connections-terminals-cables.md) §10); "3 devices selected: -101F1, -102F1,
  -102F2".
- The selection survives page switches. Undo restores the selection of its entry. Entities removed by undo or an
  external change are dropped with a status message. Arming a tool that does not read the selection drops it
  ([12-3d](12-3d-routing-thermal.md) §12.7 item 5).

Click selects, Shift adds and Ctrl toggles. A
left-to-right drag draws a solid band that selects what it encloses; a right-to-left drag draws a dashed band that
selects what it touches. An entity with several rectangles is enclosed only if all of them are inside the band and
touched if any is. A click on empty canvas clears the selection (Shift keeps it). Selected items carry a 2-pixel solid
blue outline (#0072B2); an entity's rectangles that touch are outlined as one, around them all (a lamp's circle and
the pin names that stand on it), so no outline's white casing cuts the symbol. The live region says `<n> selected`. Not built: the rich announcement above and undo
restoring the selection.
Ctrl+A in a navigator's table marks every row of the filtered table; on the canvas (Edit ▸ Select all)
it selects every object the page shown draws, as a band around the whole page would. A device or a function selected
by its tag (the command search, `select.set tag:`) is outlined where the page draws it. The command search shows the
found thing's page first and selects it there, as every go-to selects on the page it shows, so Properties shows what
is selected (Properties shows the selection made on the page on show or counted on it). The canvas's status field and
HUD count a selection only when part of it is drawn on the page shown: a page chosen in the page list (its page
record) or a device selected by its tag with nothing drawn there is not counted, and the HUD offers no Delete for it;
the live region and the page list's Delete keep the whole selection.

### 4.7 Context menus

Context menus are composed from the registry by predicate, in a fixed group order: primary actions, navigation,
edit, check, clipboard, help. Shift+F10 or the Menu key opens them from the keyboard. On the page a right click
opens the menu only while Select is the active tool: with any other tool it is Escape (`ui.dismiss`), which cancels
what the tool is doing one step at a time (the owner's hands-on test of 0.1.0). Example, right-click on
-102F2 on folio 102:

| Group | Entries |
|---|---|
| Primary | Properties (E) · Assign part… |
| Navigation | Show all representations (Alt+D) · Highlight potential (H) · Follow cross-reference (F), only on xref texts |
| Edit | Freeze tag · Rotate · Mirror · Delete |
| Check | Quick fixes for 2 findings ▸ Mark CP 13 unused, Mark CP 14 unused (EF-09, D-23) |
| Clipboard | Copy (the fragment as text with its header) · Copy tag list (TSV) · Copy as image (PNG) (FR-UI-040; one multi-format copy at 1.0, FR-UI-051) |
| Help | Help on load-distribution devices (F1) |

### 4.8 Drag and drop

Every drag has a keyboard equivalent: the source's context command "Place on canvas…" enters the Place tool with
the item floating at the grid cursor (arrows move it, Enter commits).

| Source | Target | Result | Keyboard equivalent |
|---|---|---|---|
| Symbol browser item ([07](07-symbols-parts-macros.md) §5) | page canvas | Place tool in Floating state; drop commits `device.place` | Enter on the item |
| Part browser item | page canvas | `device.place` with `target = FromPart` (`symbol.place` is a registered alias; the journal records `device.place`, [17](17-extensibility.md) §2.1); remaining functions appear as unplaced (FR-UI-017) | Enter on the item |
| Macro | page canvas | `InsertMacro` ghost with conflict list (FR-MAC-005) | Enter on the macro |
| Unplaced function (device navigator) | page canvas | new representation of the existing function (FR-UI-007) | "Place on canvas…" |
| PLC channel (PLC navigator) | coil or channel symbol | binds the channel (FR-PLC-020) | "Bind to…" with target picker |
| Unplaced device (layout list) | rail or surface | placement (FR-LAY-013) | I on the face's page, or Enter on its row; its place is typed in millimetres ([12](12-3d-routing-thermal.md) §12.7) |
| Page row (page navigator) | another position | renumber preview (FR-PAG-024) | Alt+Up, Alt+Down |
| A file from the OS (the first dropped that is no folder) | window | the Image tool armed with it (`image.file`), the picture placed by a click; a file the asset store does not take (a `.qet`, a project, a table) is refused in the store's words and changes nothing | Insert ▸ Image |

A project is opened with File ▸ Open, a QElectroTech project imported with File ▸ Import ([14](14-interop.md) §13)
and a table imported from its table's menu (§7.7); none of them is a drop.

Drop targets show valid or invalid feedback with a reason in text, for example "Not allowed on a fluid page:
electrical symbol". Dropping a valve onto the generated overview 202 is refused with "edit -202U2's children in
the device navigator" (06 §8, D-10).

### 4.9 Typed text and the ways out of a project

What a person typed or chose is never lost without a word. Two things make that so: the shell, not the widget, holds a
text while it is typed (rules T), and every way out of a project asks one function about everything that is neither in
the project nor on disk (rules W).

**Why the shell.** A widget that is not drawn sees nothing: egui drops the focus of a widget it did not draw, without
a lost focus for anyone. A row scrolls out of a list, a pane stands behind another tab, a column is collapsed, Parts
lies over the project; a field that kept its own text would lose it there.

#### 4.9.1 Rules for a text being typed

A *typed field* is a field that takes its text when it is left ([16-panels](16-panels.md) §6.3); `typed::Field` names
every kind. Each rule has the case that shows it.

| # | Rule | Case |
|---|---|---|
| T1 | **One owner.** From the first changed character the shell holds the text (`Frame::typed`: the field, its text, its name, why it was refused). A word that a choice puts into a field to wait for its value (a tag scheme's `Named `) is held as typed. Neither the window nor an area keeps a copy, of a refused text neither: an area knows which field is open and the value it opened on. A typed field draws the shell's text, else the value; a field opened in place is open where its area says so or where a text is held for it. | Pages table, F2 on the title of 101, type `Hall 2`, wheel the row out of view and back: the field shows `Hall 2`. |
| T2 | **Given before what comes next.** Before any action runs, the shell gives the held text to its field's own action, as leaving the field does, whether or not the field is drawn. Only an action whose row in the action table says `keeps_typed` leaves it held: what the window sends without a press or a key (the pointer's move and rest and the wheel over a page, the window's size, the pane that egui's focus came to), the field's own keystroke, choice and cancel actions, Escape, Discard in Parts (which drops what Parts' fields hold), the command search opening (the command found there gives), and what only reads (a describe line). What the shell does by itself (a job's end, the disk poll) gives nothing. | As T1 without wheeling back, then Ctrl+S: the file has `Hall 2`. The same with a click on another cell instead: 101 is `Hall 2` and the clicked cell has the cursor. The same after F2 in the device list. Typing, then moving the pointer across every pane: the text is still held. |
| T3 | **A field left gives it itself**, first in its frame, with the text and how it was left (`fields::Did::Left`: Enter goes down, Tab goes on). The held text is then settled: taken or refused (T5). | The last characters and Enter in one frame stay in their cell. Type, click Apply: Apply acts on what was typed. |
| T4 | **Escape discards** the text being typed, or the refused text of the field that has the keyboard, and no other. In the field nothing is given and the field shows the value again. With the field not drawn, the first Escape discards the text being typed, closes its field and does nothing else. What lies over the window (a dialog, the command search, a popup) has its Escape before a field under it. The wizard's fields take their text at Escape, as §6.3 says. | F2 on a device, type, Escape, Ctrl+S: the tag is the old one. The same with the row wheeled out of view before Escape. A refused name in the list, then Escape in the Text tool's popup: the popup closes, the name stays refused. |
| T5 | **A refusal is said and the text stays**, shown in its field with its reason, until the person changes it, or cancels it with Escape in that field. Typing in another field and Save leave it as it is; Undo puts it away (T9). The field with its reason and its button is scrolled into view; where the field is not on screen, a toast names the field and quotes the text (§4.9.5). It is not given again until it changes or the person leaves its field. A text that can be read in two ways is held the same way, with the choice asked under the field. The action that came next runs. While one stands the status bar never says "Saved": it counts the texts not taken, and names them in its tip. | F2 on -K1 in the device list, type the tag of -K2, then a function text in Properties, Ctrl+S: the file has the function text and -K1, the row shows the typed tag and its reason, the status bar "1 text not taken". Quit stops (W4). |
| T6 | **A field whose place is gone** (its row left the model while its text was held) is refused as T5 with the words of the row that is gone. No field is left to mend it in, so the next action that gives, other than a way out, lets it go. | A held cell text, its row deleted through the session (a test's own hand), `file.save`: refused in words that quote it. `app.quit` instead: stopped once. |
| T7 | **One text at a time is being typed.** Opening another field is an action, so it gives the first (T2); a character typed in another field does too. Beside it any number of refused texts may stand. | A title typed in Properties with its tab behind another, then F2 in a list: the title is in the project. |
| T8 | **Close is not Escape.** Close of a dialog that is a place to work in (its Primary is Close: Text styles, Company standards) gives the text (T2), and stops once at one refused in it: the dialog stays with the reason in view, the same Close again goes on without the text. | Text styles, `large` typed as a height, Close: the dialog stands with the reason under the field. Close: closed, the height is the old one. |
| T9 | **Undo takes back the text first.** Undo chosen while a field holds a text, being typed or refused, puts that text away (the newest) and steps no history; the next Undo goes on. Redo is as before. A step that another action takes back by Undo is not Undo chosen. | A function text set, then `1,500` typed as the cable's length, Undo: the length is the old one and the function text stands. |
| T10 | **No text of Parts outlives what it was typed on.** Discard drops what Parts' fields hold, being typed or refused, and is done also where nothing else changed. Back, and every act that puts another part or drawing in the place of the one shown (New part, New symbol, opening from the list, Draw, Import), stops once at a refused one, as a way out does (W4). Whatever else lets the sheet or the drawing go, Save among it, lets the text go with it, saying a refusal nobody has read. | On a drawing `1,500` typed as X1, Back: stopped, the reason said. Back again: the drawing is left and the status bar counts nothing. |

Ctrl+S gives (T2) and then saves what is in front; a refused text does not stop it. Ctrl+Q reaches the window from
everywhere, a field, a dialog and a popup too, and is a way out like the window's X. Ctrl+S from a form or a popup saves
and says that the form is not finished (§4.9.5). Ctrl+K reaches the window from a field, not from a dialog or a popup.

#### 4.9.2 Rules for a way out

A *way out* is every path that closes or replaces the open project, or ends the program: the actions whose rows say
`leaves_project`, and `shutdown` (W6). A *holder* is a place where something typed or chosen waits that is neither in
the project nor on disk (`leave::Holder`).

| # | Rule | Case |
|---|---|---|
| W1 | **One function.** Every way out calls `leave_project(action, params)` and goes on only with the `Leave` it returns; the two functions that write `Frame::project` take a `Leave`. It is called with or without a project open and whether or not the project changed, at the step that closes it: a way out that first asks for a file asks about what is not saved when the file is chosen. | A part typed in Parts, then each way out in turn: each asks the part's question. |
| W2 | **What it asks**, one holder at a time, in `Holder`'s order, in which one is saved into the next: the refused texts, after the held one was given (T2); an open form; what is typed for a tool; the drawing (a symbol, or a part's box); what Parts holds (a part, several, an import's set); a station not made yet; a report's column map; a preview card; the project. The three with a Save of their own that Ctrl+S runs (drawing, Parts, project) ask a **question**; every other holder has its own button and **stops** the way out once (W4). Each answer runs the way out again, which finds what is next. The holder is on screen behind its question or its stop. A part saved is saved into the project too, whose question follows. Parts stays open when the project closes, on the libraries alone. | The box of own part OWN-1 changed, a pin name typed on its sheet, a tag change waiting in a card, the project changed, Quit: the box's question, the part's question, the stop at the card, Quit again, the project's question, closed. |
| W3 | **The buttons.** *Save* runs the Save that Ctrl+S runs for that thing, then the way out again; a symbol drawn for a page is saved and not placed there, on a page about to close. It ends in exactly one of three: the way out goes on; the Save's refusal stands where that Save says it; the Save's own question shows (a part's Save that changes the project) and the way out ends there. *Discard* drops that thing's changes alone, then the way out again. *Stay* and Escape do nothing more: **a question stands over what is open and never replaces it**, so the form, the popup or the field under it is there again as it was, with its text, the caret where it stood and the keyboard. | Quit from the box drawing of BOX-1, Save: the box is saved and Quit goes on. "Title block fields…" with a title typed on a changed project, Quit twice, Escape, then a letter: it is added to the typed title. |
| W4 | **Stop once.** At a holder without a question the way out stops, shows it (its page, tab or pane in front, Parts aside where it lies over it) and says what waits and that the same command again goes on (§4.9.5): beside the buttons of an open dialog, else in a toast. It stops once for all refused texts together, in the toast of T5 with that sentence added, never a second one. The same way out again, with nothing done between but what `keeps_typed` names, goes on, and what waited goes with the project. Anything else done between starts over, typing on in the form too. | A new tag letter on two devices waits in its card, Quit: the card and the toast, nothing closed. Quit: the project's question. Instead: Quit, click a page, Quit: stopped again. |
| W5 | **A script and the headless mode** get no question: each holder refuses the way out with its reason (where it stops, the same line again passes). `discard: true` passes all at once. | `table.input`, then `app.quit`: the text is given, then `error-unsaved`. A script's `app.quit` with a card open: refused, exit 1; with `discard`: 0. |
| W6 | **An end nobody can answer** (the window destroyed, a log-off: `shutdown`) gives the held text; what was taken is in the journal the next start offers. Nothing else is asked, and what the other holders hold is lost. | A title typed, the window destroyed: the recovery of the next start has the title. |

**The surfaces with an Apply, Enter or Save of their own.** Every way out reads alike here, as each runs W1's function
(Tutorials opens beside an open project and closes nothing). "Stops" is W4: the same command again closes a clean
project, and asks a changed one's question: Save saves the project without what waits, Discard drops both, Stay returns
to the surface.

| Surface | Holds | A way out |
|---|---|---|
| Every form (`Dialog::Form`: Title block fields…, the revision's, New page…, the supply's), New project, Save layout as, a list of proposals or collisions with ticks or sides, the command search's form, a table's pattern fill | what differs from how it opened; proposals nobody touched are nothing | stops. New project's own Create is the way out it stands for and is not stopped by it |
| A form that waits: under a question, under Parts (New cable type…), while its supply marks hang on the pointer | always | stops, the form in front |
| Text styles, Company standards, Keyboard shortcuts, the junction's popup | nothing: each change is in the project or on disk at once | passes; a refused height or name is a refused text |
| Go to page, Print, Export PDF, Package, Labels, the rework list, the part dialog, Find and Replace | nothing: it says what to look for or to print | passes |
| The Text tool's popup, a box pin's name, the title-block cell editor, a measure typed for what hangs on the pointer or is being drawn, a valve terminal's Positions | what was typed or chosen since the tool was armed and is not placed | stops. A wire half drawn, a symbol on the pointer and the options for the next one (marker, structure box, duct size, link name) are nothing: they pass |
| A part, several parts, a drawing | as before | question |
| The set an import brought, with its mapping and "Saved as" | while it has a part to save, or a mapping that cannot be read yet | question: Save writes the set into My parts, and an unusable map refuses there; Discard drops it. Back in Parts asks the same, and so does what takes its place there (another import, New part…), as it does for a part |
| The EPLAN report's column map | while open | stops |
| A station not made yet, on any tab | with a head or a module chosen, as its tab's Close asks | stops, its tab in front |
| Every preview card (a macro's and Drive a cylinder's too) | while open | stops |
| The company standard's wizard | nothing: every answer is written to its draft as it is given, and the next start opens it ([16](16-onboarding-access.md) §9.2). The last step's Name, Folder and "New projects start from this" are not in the draft and are asked again | passes; a refused answer is a refused text |

#### 4.9.3 Types and call sites

**The shell** (`shell/typed.rs`, the frame's; action ids are words, no area is named):

```rust
/// A typed field and where its text belongs: one variant per kind, matched without a wildcard.
pub enum Field { TableCell { kind: NavKind, row: String, column: String }, Property { of: Vec<Uuid>, row: String }, /* … */ }
impl Field {
    /// The field's own action with `text`; `left` adds how it was left (`down`, `next`, `step`).
    pub fn take(&self, text: &str, left: Option<LeftBy>) -> (&'static str, Value);
    /// Its action that closes it without the text, where it is opened in place.
    pub fn cancel(&self) -> Option<(&'static str, Value)>;
}
pub struct Typed { pub field: Field, pub text: String, pub name: String, pub refused: Option<String>, /* said */ }
/// `Frame::typed: Vec<Typed>`, one entry a field: the refused ones, and last the one being typed, if any.
impl Whole {
    pub fn type_text(&mut self, field: Field, text: &str, name: &str);
    pub fn give_typed(&mut self);
    pub fn drop_typed(&mut self, field: &Field) -> Outcome;
}
```

- `Field::take` is the one place that says which action takes which field: no call site spells a field's action.
  It carries the place (the row's key and the column, the record), not the cursor, so a text is given where it was
  typed after the cursor moved on.
- `type_text` is the one way a text becomes held: the window's `Did::Typed`, and `table.input` and `props.input`
  for a script. Where an area follows each keystroke (Properties' list of choices, a cell's) it hears it inside and
  keeps what it makes of it (the choices, the proposal of another tag), never the text or its refusal.
- **Who gives, and when:** `ShellModel::dispatch`, before `dispatch_unlogged`, for every action but one marked
  `keeps_typed` (a wrapper of the row, as `keeps_banner`) and but the field's own (`Field::take`'s and `cancel`'s
  id, which settles the text itself). The give is a dispatch of `take(text, None)`; Done forgets the text, anything
  else keeps it with `refused`. The window says once a frame which fields it drew (`Whole::typed_drawn`): the
  refusal stands under the field where it did, and in T5's toast where it did not.
- `Whole::lies_over()` is the one answer to "does something lie over the window" (T4's order), read by `ui.dismiss` and
  by the window's key routing.
- `name` is the name the field is announced by (each has one for the screen reader); `table.input` and `props.input`
  build theirs from the column and the row.

**The window** (`ew-ui/src/fields.rs`, the only file that makes an `egui::TextEdit` or a `DragValue`: the lint list
`cargo xtask gen` writes refuses their constructors everywhere else; a look may still name the type):

```rust
/// A typed field: draws the shell's text for `field`, else `value`; `place` gives it its look.
pub(crate) struct TypedField<'a> { /* field, name, value and how it opens */ }
/// A number that is typed in as a typed field, or dragged: a drag gives the number at its end.
pub(crate) fn number_field(ui: &mut Ui, shell: &ShellModel, events: &mut Vec<Event>, (field, name): (Field, &str),
    value: Option<f64>, look: NumberLook<'_>);
/// A field whose every keystroke the shell takes (a sheet, a form, a tool's measure).
#[must_use] pub(crate) fn kept_field(ui: &mut Ui, text: &mut String,
    place: impl FnOnce(&mut Ui, TextEdit<'_>) -> Response) -> Response;
/// A field that only says what to look for, to show or to print (a filter, a search, a range of pages).
pub(crate) fn view_field(ui: &mut Ui, text: &mut String,
    place: impl FnOnce(&mut Ui, TextEdit<'_>) -> Response) -> Response;
```

- A typed field sends one event, `Event::Typing`, whose payload `fields.rs` alone can make: `Did::Typed` at a change,
  `Did::Left` when it is left with another text or by Enter, `Did::Dropped` when it is left without one. It is applied
  before every other event of its frame. `Did::Given` is a press that reaches no action of the shell (a tab of the
  dock), which gives a text whose field is not on screen. A dialog's Close sends `ui.dismiss` with `close: true`, which
  gives (T8); Escape and Cancel send it without.
- **A field added later** must be one of these: the lint refuses another. A typed one needs a `Field` variant, and the
  variant does not compile until `take`, `cancel` and the walking test (§4.9.6) name it.

**The ways out** (`shell/leave.rs`, the shell's, asking the areas through their faces):

```rust
pub struct Leave(&'static str);          // the way out; made by leave_project, and by end_project for shutdown
/// Where something waits that is neither in the project nor on disk, in W2's order (one list, with `Holder::ALL`).
pub enum Holder { Text, Form, Tool, Drawing, Parts, Station, Map, Card, Project }
/// The one question about a holder: the name of what it holds now, in words; `None` where it holds nothing.
pub fn held(&self, holder: Holder) -> Option<String>;
/// Brings the holder on screen, behind its question or its stop.
fn show_holder(&mut self, holder: Holder);
fn leave_project(&mut self, action: &'static str, p: &Map<String, Value>) -> Result<Leave, Outcome>;
fn put_project(&mut self, leave: &Leave, project: Project);
fn take_project(&mut self, leave: &Leave) -> Option<Project>;
/// Opens a question over the open dialog, which waits in `Frame::under` and is back when no question is left.
fn ask(&mut self, question: Dialog) -> Outcome;
```

- **The set of holders is read from the code.** `held` and `show_holder` match `Holder` without a wildcard, and each way
  in to a surface is bound to it. A *kept field* needs nothing: the sheet, form or tool that takes it is asked. A
  *dialog* needs nothing: `open_dialog` keeps the dialog as it opened, and `held(Form)` compares; only a question
  (`asks`), a dialog whose Primary is Close, and one whose specification says `view` hold nothing, so a dialog added
  without a thought stops once too often and loses nothing. What the program itself writes into an open dialog
  (New project's look at the folders) goes into both. A *tool* needs nothing: the host notes what `text.input`, a
  measure or a cell's choice typed for it, until its command commits, Escape or another tool. What is left to a reviewer: a
  surface that is no dialog, card or tool and has choices but no field at all. None is known today.
- `held(Form)` also answers for the forms that wait: `Frame::under`, Parts' `Origin` (matched without a wildcard) and
  the floating supply's. A dialog whose own button is the way out (`DialogSpec::answered_by`) is passed.
- The rule `project-writes` of `cargo xtask rules` refuses a write of `Frame::project` outside this file, so **a way
  out added later** cannot close a project without a `Leave`.
- The answers of the three questions run one function (`answer_leave(holder, answer)`): it saves or drops that
  holder and dispatches the way out again with its parameters unchanged. No way out has a parameter for an answer.
- The window notes the field that had the keyboard when a question opens and gives it back when none is left, its caret
  as it was: a form's "select all at the first focus" is for its opening alone.
- `Frame::stopped_at: Option<(&'static str, Holder)>` is W4's memory: the way out that stopped and the last holder
  it stopped at; that holder and those before it pass, the next one stops in its turn. `dispatch` clears it before
  every action that gives (T2) and is not that way out. An answer is part of its way out, and keeps it. Passing drops
  nothing: what waits goes when the project does. T8's Close stops by the same memory.
- A way out's row in the action table says `leaves_project`; a debug build fails a dispatch that asked for a `Leave`
  from a row without it. The walking test reads the ways out from those rows.

#### 4.9.4 The edges

- **A command twice.** The second finds nothing held and nothing stopped but its own way out (W4).
- **A tool mid-gesture.** A give is the field's own action, as when the field is left by a click, and the pointer's
  moves give nothing: a wire half drawn, a title typed in Properties, Ctrl+S: saved with the title, and the wire as it
  is after a click out of that field.
- **A script line** is an action: it gives first (T2).
- **A session record** ([16-shell](16-shell.md) §3.11) holds a text typed as
  `{"event":"typed","in":{"field":…},"text":…,"name":…}`, `in` the field and the place it stands in, once with the text
  as the person left it; a field left as the line of its own action; one left without its text as
  `{"event":"typed_dropped","in":…}`; and `Did::Given` as `{"event":"typed_given"}`.
- **A field that opens comes on screen**: F2 on a row scrolled away, or a character typed on a cell scrolled away,
  scrolls its list to it, so every character goes into a field with the keyboard.
- **A card that keeps what it cannot use** (Drive a cylinder, a macro's) takes every text and shows its reason under the
  field, so its field holds no refused text; the card is what a way out stops at. The sheet of a part keeps a voltage
  its pin cannot give in the same way ([08](08-supply-potentials.md) §14.7), and the part's question is asked.
- **Two texts refused in one list** (F2 on a second row): both rows show their field, the keyboard is in the last.
- **Not drawn** covers every way alike, since none is asked about: scrolled away, its tab behind another, its
  column collapsed, its row filtered out or sorted elsewhere, Parts or a dialog over it. A filter typed or a tab
  clicked is itself an action or a press on a pane, which gives.
- **Escape, Cancel and a click beside a popup** close a form or a popup without a question, also with text in it: the
  person's own cancel, not a way out.

#### 4.9.5 Wording

| Where | English | Dutch |
|---|---|---|
| T5, T6: the toast of a refused text whose field is not on screen (`$p0` the field's name, `$p1` the text, `$p2` the reason) | { $p0 }: “{ $p1 }” was not taken. { $p2 } | { $p0 }: “{ $p1 }” is niet overgenomen. { $p2 } |
| the same where the text is empty | { $p0 }: an empty text was not taken. { $p2 } | { $p0 }: een lege tekst is niet overgenomen. { $p2 } |
| T5: the reason of a text whose choice is not made yet | It can be read in more than one way: choose one under the field. | Dit kan op meer dan één manier worden gelezen: kies er een onder het veld. |
| T5: the status bar in place of "Saved" and "Unsaved changes" (`$p0` how many) | 1 text not taken; { $p0 } texts not taken | 1 tekst niet overgenomen; { $p0 } teksten niet overgenomen |
| W4 at every holder but the refused texts, and Ctrl+S from a form or a popup (`$p0` its title: "Title block fields", "Text", "Map columns", "New station", the card's) | “{ $p0 }” is not finished: finish it or cancel it. | “{ $p0 }” is nog niet afgerond: rond het af of annuleer het. |
| W4: the sentence after it, and after the toast of the refused texts (`$p0` the way out's command, "Quit"; T8: "Close") | Choose { $p0 } again to go on anyway. | Kies opnieuw { $p0 } om toch verder te gaan. |
| W5, headless, at a holder that stops | “{ $p0 }” is not finished; the step needs "discard": true. | “{ $p0 }” is nog niet afgerond; de stap vraagt om "discard": true. |
| The question of an import's set, title (`$p0` the file) | Save the parts of { $p0 } to My parts? | De artikelen uit { $p0 } opslaan in Mijn artikelen? |
| the same, text | The parts read from the file are not saved yet. Leaving without saving drops them, with the columns you mapped. | De artikelen uit het bestand zijn nog niet opgeslagen. Weggaan zonder opslaan laat ze vervallen, met de kolommen die u hebt toegewezen. |
| the same, text for an EPLAN file, which has no columns to map | The parts read from the file are not saved yet. Leaving without saving drops them. | De artikelen uit het bestand zijn nog niet opgeslagen. Weggaan zonder opslaan laat ze vervallen. |
| The question of a part's box, title (`$p0` the part) | Save the box of { $p0 }? | De kast van { $p0 } opslaan? |
| the same, text | The box has changes that are not saved. Leaving without saving drops them. | De kast heeft wijzigingen die niet zijn opgeslagen. Weggaan zonder opslaan laat ze vervallen. |
| The question of a symbol, text (the title stays; "before you quit" goes, as every way out asks it) | The symbol has changes that are not in a library. Leaving without saving drops them. | Het symbool heeft wijzigingen die niet in een bibliotheek staan. Weggaan zonder opslaan laat ze vervallen. |

The questions of the part and of the project keep their words and their buttons (Save, Discard or Don't save,
Stay or Cancel).

#### 4.9.6 The proof

- **The walk** (`crates/ew-ui/tests/it/typed_text_walk.rs`): every kind of field (`FieldKind::ALL`), on screen,
  scrolled away, its tab behind another, its column collapsed, Parts over it, its row filtered out, then every way out
  (the rows of the action table that say `leaves_project`) and Save. The text is in its place, still held, or in the
  holder it waits in, and nothing closed without a question or a stop. Escape discards in each kind, its field drawn or
  not (T4); a refused text stops each way out once. It has no list of its own: a new kind does not compile without its
  opener, and a new way out is walked by its row.
- **The walk of the holders** (`crates/ew-viewmodel/tests/start/ways_out.rs`): each of `Holder::ALL`, on a clean and on
  a changed project, then Quit, Close project and Open, with Save, Discard and Stay at each question; and everything not
  saved at once. Nothing closes before the first word. W3 to W6, T6 and Undo have their cases beside it.
- **By a person's steps** (`typed_text_ways_out.rs`): the Text popup, a form, an import's set and a refused name, each at
  the window's close button; a letter typed after Stay lands in the same field.
- **The rules of a text** in their own cases: T1, T2, T5, T7 and the wire in hand in `typed_text_rules.rs`, T3 in
  `field_gives_text.rs`, T4 and T8 in `typed_text_ways_out.rs`.
- **The record**: `session_record.rs` replays a text held, one dropped and one given to the same project.
