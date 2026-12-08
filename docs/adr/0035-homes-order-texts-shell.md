# ADR-0035: One home for each thing, an order of crates, one path for a text, and a shell that decides what is said

**Status:** Accepted (the release manager, 2026-11-23, on the conditions in [the plan](https://github.com/Ironkode787/ElektraWatt/blob/cf5d3e1fb778c424c56f8a6827e6058dce11cdb6/docs/plan/m3.5-architecture.md) section 4; amended 2026-11-24 to 2026-11-26 and 2026-12-08, amendments 1 to 5) · **Date:** 2026-11-23 ·
**Deciders:** the release manager (the redesign); the project owner (the items of the owner's list in
[the plan](https://github.com/Ironkode787/ElektraWatt/blob/cf5d3e1fb778c424c56f8a6827e6058dce11cdb6/docs/plan/m3.5-architecture.md))
**Amends:** [ADR-0024](0024-licence-set-and-permissive-gpl-boundary.md) amendment 5 (the source of the edges),
[ADR-0019](0019-rule-engine-and-rule-packs.md) decision 1 and amendment 4 (a finding's message),
[ADR-0014](0014-gui-toolkit-egui.md) decisions 3 and 4 (what the shell and a tool own),
[ADR-0011](0011-format-versioning-and-migration.md) (the `min_reader` stamp).

## Context

- **What a scan found.** Seven readers read the repository region by region at the second candidate of 0.3.5,
  each a region it had not built, and listed about 230 findings. Most are one thing written in several places,
  some already apart: where a wire ends is decided in four places, a size and a slot print differently in the
  window and in a list, one copy of the list of record kinds lacks five kinds.
- **The copies are symptoms.** [Architecture](../design/04-architecture.md) §20 names seven gaps of structure
  behind them: domain knowledge without a home, edges nobody could read off, declarations that hand out nothing,
  texts without a carrier below the session, what a person is told decided in the window, a check narrower than a
  release's, and documents that record history. Merging the copies alone would let them come back.
- **What it costs.** A fix touches 7 files at the median and 12 or more in a quarter of the fixes; a lane spends
  55,000 to 180,000 tokens on one fix; each persona run still meets 8 to 13 findings, the largest theme being that
  the window did not say why.
- **Binding rulings of the owner.** The code is read and changed by models that start cold: one place for every
  item, no list kept in step by hand. A replaced thing is removed in the same change. Proportion: an early alpha,
  one developer, one pilot; no abstraction with one user. The licence boundary holds. The latest version leads
  (ADR-0011 amendment 8). No behaviour changes by a redesign.

## Decision

1. **One home.** A rule, a list, a deciding number, the printed form of a value and a word are written once. The
   home of a thing is the crate that defines the type it is about, when every user can depend on that crate and
   the thing needs nothing above it; else the first crate in the order that has what it needs. When a user cannot
   reach the home, the thing moves down. Architecture §3.4 is the table of homes. A test that holds two copies
   equal is removed with the copy.
2. **An order of crates is the source of the edges.** `ci/dep-rules.toml` lists every workspace crate once, in
   tiers (values, records, importers, project, files, drawing, operations, session, shell, window, programs). A crate
   depends only on crates before it (normal and build dependencies), and `cargo xtask rules` fails on any other
   edge and on a crate without a place. The manifest states the edges; the crate map shows them with the tier.
   The architecture document holds no graph and no table of crates.
3. **Rule 6 of the architecture reads: any earlier crate, named in the manifest.** The confinements stay as they
   are: the licence boundary, raw reads of the model, the owners of SQLite, egui and wgpu, the importers, the QET
   importer, the lists of the shell, the window and `ew-drafting`. The edges this adds are `ew-commands` to
   `ew-format` and `ew-checks`, `ew-library` to `ew-store`, `ew-text` to `ew-schema`, `ew-drafting` to `ew-units`,
   and to `ew-l10n` from the seven crates that own text files (the shell's list gains it).
4. **Rule 7 reads: a crate names what it uses.** Only the three facades whose users are confined to them re-export
   workspace crates: `ew-api` for the shell, `ew-viewmodel` for the window, `ew-interop-api` for the importers.
5. **The licence boundary without copies.** The permissive crates hold what is stored and how it is written. How
   a value is printed for a person and where a thing is drawn are the application's and live in `ew-derive` and
   `ew-scene`. A thing both sides need lives on the permissive side and is written there; existing GPL code moves
   there only with its copyright holders' consent, named in the commit.
6. **The scene answers where things are.** `ew-api` fills a page's view through `Q`; `ew-scene` draws it as a pure
   function, one memo family per layer, and hands out what it computed: the point of each connection point, the
   rectangle of each entity, the box and the slot of each text. The session computes no page geometry.
7. **A declaration hands out what its users need.** `entities!` gives `Model` its kind-erased accessors, and no
   crate above matches over the record kinds; the same holds for library kinds, check rules, list kinds, settings,
   actions and the subcommands of `ew` (architecture §3.5).
8. **Facts below, a `Text` above.** A crate returns typed facts and no sentence. A text for a person is a `Text`,
   a key with its arguments, in the new crate `ew-l10n` (values tier, GPL): the type, the generator of the key
   tables for the build scripts, and the one renderer over Fluent. The words stand in the text files of the crate
   that says them (`texts/<language>/<area>.ftl`): `ew-derive` for the words of the domain's kinds, `ew-checks`,
   `ew-commands`, `ew-reports`, `ew-api`, `ew-viewmodel` and `ew`. Every seam that carries words for a person
   carries a `Text`. Of the four ways a text travels today, the keyed text of `ew-commands` and the window's
   Fluent files with keys checked at build stay and become this one; the checks' own catalogue with a message
   string beside each pattern, pairs of English and Dutch words in code, and English built in code and shown to
   a person go.
9. **A text is rendered once, at the edge:** the window in its language, a page, a list, an export and a stamp in
   the project's language, the command line in English. en-GB is mandatory and the
   fallback; every language holds every key.
10. **A finding carries its text.** `Finding` holds the key of its rule's pattern and its arguments; its en-GB
    message is that pattern rendered, not a second string. The rule messages are a part of the one catalogue, and
    `ew-checks` keeps no renderer of its own.
11. **The shell decides what is said and where.** `ShellModel::dispatch` ends with the outcome placed (under a
    row, in the dialog, in the HUD, in a toast, in the banner). The shell answers which screen shows, why an
    entry is greyed (a text with arguments) and what a key does (the keymap, with a context).
12. **A tool states what follows its commit.** The host calls the tool with what was done, and the tool answers
    the sentences to say, the selection to leave and whether it gives way. The host holds no branch on a command's
    or a tool's name, and no state of one feature.
13. **A notification is a record** of a tone, a title, sentences and offered actions; an offered action is an
    action of the table with its parameters.
14. **The window draws.** It holds no branch on an action's identifier, a tool's name or the words of a message.
15. **Tests and the check.** A test depends on its crate, `ew-testdir` and its crate's one support module; window
    tests run on the frame clock; the integrity check runs after every command in the harness. `check -p` adds by
    the paths a change touches what only a release's exit ran, and writes down the tree it passed on. The rules
    gain a size ceiling for source files, a reason for every action that can be greyed, and the rule of decision
    16.
16. **A design document states what is and what is intended.** No note headed "As built", no dated amendment, no
    number of a row or a round, nothing a generator produces, no table of requirements covered, no open
    questions. A document is split where a chapter is read alone; section numbers stay. `cargo xtask rules`
    fails on history in `docs/design` once the documents are brought over.
17. **`min_reader` is the format.** With the latest version leading, the stamp is the format the build writes; the
    tables that computed it per kind, member and variant go.
18. **The rework changes no behaviour.** It moves and merges. Where two copies give different results, both
    forms are kept side by side under their names in the one home, and each caller keeps its form; making them
    one, like every other change of what the program does, says or stores, is decided item by item from the
    owner's list of the plan.

### Amendment 1 (release manager, 2026-11-24): the command line keeps its sentences

Decision 9 gave the command line a text folder of its own. Built, it was 482 entries in each of two languages
and about 2,000 lines more: a sentence that was read in the code where it is printed became a key with numbered
arguments, and the Dutch entries were printed by no program and read by no check. The command line is an edge
with one language. Its own sentences stay English in the code, one printer spells the prefix of an error, a
warning and a notice, and what comes from the layers below is a `Text` rendered in English. A text folder for
the command line is added on the day it is given a language.

### Amendment 2 (release manager, 2026-11-25): the gaps, recorded here

The architecture's §20 named the seven gaps of the context with their cost; a design document states what is, so
the record of what they cost moved here and §20 keeps the gaps by name with the section that closes each.

| # | The gap | What it cost | Closed by |
|---|---|---|---|
| 1 | **Domain knowledge had no home.** The crates were ordered by mechanism (record, model, derivation, command, scene, list, session, shell, window); nothing said where a value's printed form, a rule that a command and a drawing both need, plain arithmetic or a deciding number lives. The right crate often held it as a private helper | A wire's end decided in four places; a size, a slot and a length printed differently by the window and the lists; twelve rounding helpers with at least three tie rules | §3.4 |
| 2 | **Nobody could read off whether an edge is allowed.** The document's graph was the source, the rule file said the manifests were, and types travelled through re-exports; a missing edge was taken as forbidden, the thing restated and the copy pinned by a test | Five restated items and four pin tests in the commands; two lock implementations whose stale rules differ; the session computing again where things are on a page (connection points, text slots, the size of pin texts) beside the scene that drew them | §3.1, §3.2 rules 6 and 7 |
| 3 | **A declaration did not hand out what its users need.** `entities!`, the rule registry, `ReportKind`, the action table, the clap tree and the settings were each one declaration, yet every user matched over the members again | A new record kind touched over 30 files; one copy lacked five kinds, so a preview could count a changed table as unchanged; a new command with its action touched 18 files | §3.5 |
| 4 | **A text had no carrier below the session.** The keyed text lived in `ew-commands` and its words in the window's file, so a crate below or beside them could only return English, a pair of English and Dutch in code, or keep a second catalogue; facts travelled inside sentences and were parsed back | Every finding's English written twice (about 180 blocks) and held equal by tests; English in a Dutch window from five crates; the window's text file, changed in 117 commits since 0.3.0, rebuilt the commands, the session and the shell each time | §18 |
| 5 | **What a person is told was decided where no test sees it, and what follows a commit was found by the command's name.** The window compared the shell's state before and after an act to place a refusal; the tool host read a command's name and its JSON back to learn its duty | The largest theme of the persona rounds, "it did not say why"; the files changed most since 0.3.0 were the shell's (`properties.rs` 18 commits, `jobs.rs` 15, `shell.rs` 13); a 370-line commit arm | §9 |
| 6 | **The check of a change was narrower than the check of a release, and each test built what it shares.** | A replay that reported success while it checked nothing; two tests that failed only under load; about 1,000 lines of repeated test set-up | §13 |
| 7 | **Documents and comments recorded how a thing came beside what it is, and restated what a generator produces.** | 698 notes headed "As built"; eight documents near 200 KiB of which a builder needed a twentieth; contradictions that gave a cold builder a wrong rule | §19 |

The findings that built a concept ahead of its use and the special cases of the placer were not gaps of
structure: principle 14 covers the first, and the placing rules are the pilot's and the owner's.

### Amendment 3 (release manager, 2026-11-25): where an outcome is placed, and an offer's label

Decision 11 said that `ShellModel::dispatch` ends with the outcome placed. Built, `dispatch` runs an action and
returns its outcome, and `ShellModel::run_said` runs an act and places that outcome: the window runs every act it
dispatches through it, and the headless runner every step of a script, so a script still sees what a person sees.

Decision 13's offered action keeps a word of its own as its button's label, not the action's menu text: a toast's
button is short and names the act of the toast's sentence ("Undo", "Connect", "Keep the old tags"), where a menu
text names the act among the others of its menu. A toned toast's title is the part of its first text before the first `": "`.

Why an entry is greyed stays a text with arguments (decision 11): a reason that names what is missing (a page kind,
a selection) carries it as an argument, as every other text does.

### Amendment 4 (release manager, 2026-11-26): what the rework weighed and left as it is

The rework to this record met twelve places where one form for two was possible and was not made. Each stays as
it is, for the reason given, until that reason goes:

1. A rule's six-digit code stays as each rule declares it: a designed number that the message panel prints and
   the findings sort by ([15](../design/15-rule-engine.md) §2.2).
2. The lists keep their refill loop (`ew-reports/src/paginate.rs`).
3. The command parameters' schema types stay in `ew-commands/src/proxy.rs`: sharing them renames entries of the
   published schemas.
4. A toast's button keeps its own short word (amendment 3), and an offer of a toast runs with its own parameters.
5. The window's commit and the headless one stay two named forms (`ShellModel::commit`, `run_logged`), as do the
   two preview-then-commit helpers: each records and words a refusal its own way.
6. The describe text and the state's JSON of a headless run stay two forms (`ew-viewmodel/src/describe.rs`,
   `script.rs`): each prints other members in other units, and one view for both changes bytes of every
   transcript.
7. A refused preview's card keeps the command error's words.
8. Of the shell's long functions `resolve_at`, `act_macros_save` and `station_boxes` stay whole: their steps
   would share fourteen or more locals.
9. The window's events that call a setter of the shell stay events (the palette's typing, a form's fields, a
   toast's Close and timeout): as actions each would add a line to every run's transcript, and none is an act a
   script needs.
10. The prelude of the persona brief on a timed circuit keeps its three embedded part copies: they are copies of
    the sample parts library, and an action that embeds a library part by its number would exist for that one
    prelude.
11. The table of settable members (`ew-commands/src/commands/fields.rs`, `SETTABLE`) stays: its line decides that
    a member may be set.
12. The size ceiling of a source file is the one of `xtask/src/ceiling.rs`; at 2,000 lines thirty files would be
    split.

### Amendment 5 (release manager, 2026-12-08): the shell's three levels, and how an area reaches the others

The shell is taken apart by area inside its crate ([the plan](../plan/m4.5-architecture.md), C8). This decides how
a function of an area reaches the frame, its own state and the whole, so that it names no other area and nothing a
person or a transcript sees changes. The counts are textual, over `crates/ew-viewmodel/src` without its test
modules, on the commit this amendment was written on.

1. **The form: a lens.** `ShellModel` is `{ frame: Frame, areas: Areas }`. An area's functions are methods of
   `Area<State>`, and `&mut Area<S>` is the very `&mut ShellModel` an action's handler was given, seen as area
   `S`'s: `Area<S>` and `Whole` are `#[repr(transparent)]` over `ShellModel`, cast with `ref-cast` (already in the
   lock file). `Area<S>` derefs to `Whole`, `Whole` to `Frame`, `ShellModel` to `Whole`; nothing derefs to
   `ShellModel`, so no area reaches it. An area's file changes its header, `impl ShellModel` to
   `impl Area<State>`, and in the usual case nothing else: its own functions, the frame's methods and fields
   (`self.project`, `self.tools.picker`) and `self.dispatch(..)` read as before, a read stays `&self` and an act
   `&mut self`, a returned reference names no lifetime, a closure over `&mut Self` still works. A function that
   holds two fields at once, one of them mutably, borrows the frame once (`let frame: &mut Frame = self;`): each
   field is reached through `DerefMut`. A trait, `AreaState`, finds a state by its type: the lens is generic over
   nine states, so the trait has nine implementors from the start; `Areas` and the nine implementations are
   written by one macro call that names each area once. The cast is `unsafe` code that `ref-cast`'s derive
   writes; `ew-viewmodel` keeps `#![forbid(unsafe_code)]` and compiles with it.
   - Tried on all of plc (4,145 lines): its folder's diff is 54 lines (the four files' headers and imports, three
     direct calls of another area's handler, one job's end, one function that held two fields), none at its 16
     nested dispatches; the shell's tests, the window's plc tests and the program's passed, no expected file
     changed. The 90 calls into plc from outside its folder took the lens
     (`s.lens_mut::<plc::State>().act_plc_rack_next(p)`): 51 in the whole, which keep it, and 39 in frame files
     and other areas, which are crossings (decision 6).
   - Under area crates (C9) a lens cannot wrap a type of the crate above. It becomes `Area<'a, S>` over a
     `&'a mut dyn` trait of the frame's crate: the headers change again and a read that returns a reference names
     its lifetime; the call sites stay. `Dialog` and `CardOrigin` (decision 4) become trait objects.
2. **A nested dispatch stays one, a direct call stays one.** In an area `self.dispatch(action, params)` is
   `Whole::dispatch`, which calls `ShellModel::dispatch` at the same point: the same gate, log entry and closing
   steps, inside the outer handler. 103 nested dispatches, 61 of them in areas (plc 16), 42 in frame files; none is
   rewritten. A direct call of another area's handler becomes `self.run_handler("<action id>", &params)` on
   `Whole`: the row's handler alone, called as the row calls it, with no gate, log entry, closing step, alias
   resolution or question for a missing parameter; an id without a row fails as `dispatch` does. 53 direct calls,
   26 from frame files and 27 between areas; all but the calls of two functions call a handler exactly as its row
   does. `act_open_picker` takes a typed mode (Black box has no row) and `act_plc_export_file` has no row and is
   plc's own once `creation/forms.rs` is divided: both go by decision 6.
3. **The frame's surface**, by the level that holds it (most called first; files and calls from areas):
   - `Frame`: the shared fields, which areas name about 1,500 times (`project` 349, `tools` 333, `props` 200,
     `dialog` 162), and the methods that use only them: `notify(&mut self, text: String, undo: bool)` 35/74;
     `open_dialog(&mut self, dialog: Dialog) -> Outcome` 35/58; `project_session(&self) -> Option<&Session>` 22/93;
     `revision(&self) -> Option<u64>` 21/50; `page_rows(&self) -> &[PageRow]` 19/43;
     `in_form_of(&self, action: &str) -> bool` 18/52; `need_path(&mut self, action: &'static str, prompt: Prompt,
     param: &'static str, p: &Map<String, Value>) -> Outcome` 18/37; `form_failed(&mut self, action: &str,
     message: String) -> Outcome` 16/87; `save_settings(&mut self)` 12/30; `page_index(&self) -> usize` 10/21;
     `has_project(&self) -> bool` 10/18; `form_done(&mut self, action: &str, out: Outcome) -> Outcome` 9/17;
     `is_writable(&self) -> bool` 9/14. `canvas(&self) -> Option<&CanvasModel>` 24/93 and
     `current_folio(&self) -> Option<&str>` 14/24 join them when plc's `station_tab`, which reads only the frame's
     tabs, moves down.
   - `Whole`: what runs actions or reads every area's gates. `dispatch(&mut self, action: &ActionId, params:
     &Value) -> Outcome`; `run_handler(&mut self, action: &ActionId, params: &Map<String, Value>) -> Outcome`;
     `menu_item(&self, id: &str) -> Option<ActionItem>` and `aimed`; `lens::<S>(&self) -> &Area<S>` and
     `lens_mut::<S>(&mut self) -> &mut Area<S>` (not `area`: that is the frame's canvas area). While the areas they
     reach are not converted, a forward for each frame method that a converted area needs and that still calls
     an area: `run_commit(&mut self, cmd: &dyn DynCommand) -> Outcome` 22/48 (parts, properties),
     `activate_tool(&mut self, tool: Box<dyn Tool>)` 13/27 (every area, through the tool host's steps), for plc
     also `move_keep` (schematic). A forward is one line in `shell/whole/`, `ShellModel::run_commit(&mut
     self.shell, cmd)`, which stops compiling when the method leaves `ShellModel`, and is then deleted.
   - `Area<S>`: `state(&self) -> &S`, `state_mut(&mut self) -> &mut S`, `split(&mut self) -> (&mut Frame, &mut
     S)`, and `later(f: impl FnOnce(&mut Area<S>) -> Outcome + Send + 'static) -> Finish`, a job's end
     (`read_jobs::Finish`) run on the shell seen as the area's.
   - Not on it: `ShellModel`'s own methods (the closing steps, the window's facade), which no lens reaches; another
     area's functions, which only a lens that names that area's `State` reaches, a name the rule forbids in an
     area. Of the 884 methods of frame files, 255 reach an area or dispatch; the frame's package sorts them.
4. **`Dialog` and `CardOrigin` are the whole's; `Prompt` is the frame's.** `Dialog` stays in `shell.rs`;
   `CardOrigin` moves there from `properties/card.rs`. A variant that one area alone makes moves into that area's
   own enum, under its name, held by one variant per area: `Dialog::Plc(PlcDialog::PlcImport(card))`; a variant
   the frame or two areas make stays, as does a payload two areas show (`PartCard`: parts' Save dialog and the
   cabinet's card of another cabinet). The
   frame and the other areas then name an area's dialog by a path the rule sees: today frame files name area
   variants of `Dialog` 17 times (outputs 7, start 6, parts 2, plc 2), other areas 5 times, and frame files the
   area variants of `CardOrigin` 14 times (cabinet 8, parts 6). The arms of a dialog's spec, describe lines and
   help topic move with it into a read of the area's lens, which the whole's match calls. Each area's package nests
   its own. `Prompt`, the words of the file dialogs, holds no value of an area: it stays flat and moves to
   `shell/prompts.rs`. No transcript prints a dialog's `Debug` form.
5. **An area's rows.** The action table stays in `actions/table/` by menu group: a row's handler and gate take
   `&mut ShellModel` and `&ShellModel`, and one area's rows stand in up to ten runs across the groups (626 rows;
   plc 29 in 3 runs, start and pages 10 runs each). A row reaches its area through the lens. A builder of the
   context menu, of a navigator row's menu or of the selection's prompt whose entries are all one area's moves into
   `shell/<area>/menus.rs`, a read of `&Area<State>` that pushes `ActionItem`s; the whole's assembler (`menu_fits`
   and `row_fits` in `shell/context_menu.rs`, which becomes the whole's, and `canvas_menu`,
   `navigator_row_menu`, `select_prompt` in `command_bar.rs`) calls it where its rows stood, so the order a person
   sees cannot change. A builder that mixes areas stays. The command tabs and their groups stay. A section of the
   describe text that reads one area becomes a read of its lens, called at its place.
6. **Every other crossing, by the first test that fits:** (1) a call of a row's handler: `run_handler`; (2) the
   callee reads no state of its area: it moves down into the frame (`Frame`, or `Whole` when it dispatches) and
   its call sites stay; (3) a closing step: a line of the whole's list (decision 7); (4) otherwise the calling
   function moves up into the whole, named in its package's report; (5) a job's end: `later`; (6) a type, a
   helper or a word that two areas or the frame use: down into the frame; (7) a read the window makes of an area's
   state: a one-line facade on `ShellModel` in the whole (the window and its tests read 15 of plc's functions).
   Of the 389 calls into an area from frame files and other areas, 48 call a row's handler, 321 go down, 20 go
   up. plc: in, a handler 6, down 33, up 3
   (`tab_title`, `act_cursor`, `shortcut_action`); out, three direct calls of a handler (two of fluid's, one of
   properties'), two helpers named in another area (`read_limited` of start, `valve_copies` of fluid), the three
   forwards of decision 3, and its `StationDraft` in the frame's `StationTab` (down).
7. **The whole owns the closing steps**, in `dispatch` and `dispatch_unlogged` (`shell.rs`), in today's order. An
   area's step is one line at its place, through the area's lens; an area adds a step by adding that line. Today
   seven areas' steps stand there: parts' (giving way to the window, the macros, the library copy), pages' (the
   revision opened), outputs' (a package's dialog back), start's (the state banner), cabinet's (the card's view),
   schematic's (the browser's picture, after a commit, a text edit or a named pin, a black box's grips) and
   properties' (the sheet). plc's one step, `drop_gone_stations` inside `sync_views`, reads only the frame and
   moves down.
8. **State and names.** An area reaches its own `State` by `state()` and `state_mut()`, the frame's fields through
   `Deref`. The two fields that areas share and no frame file names (`last_station`: plc, schematic; `revision`:
   pages, parts, outputs, start) and those the frame and several areas use stay in `Frame`; none is lent by an
   owner or split. The seven
   fields only a getter keeps in the frame (`doc_request`, `last_help`, `onboarding`, `quit`, `window_request`,
   `collab`: start's; `parts_alone`: parts') move into their area's `State` in its package, the getter becoming a
   facade. After each package the fields are counted again, and one that a single area alone names moves into its
   `State`. Names: the states are `areas.<folder>` (`parts_state` and `properties` go); the frame's Parts place
   `parts` becomes `parts_place`, the property grid `props` becomes `property_grid` (`grid` is the drawing's).
   Recounted: 21 fields the frame alone uses, 25 the frame and one area, 26 the frame and several areas, 2 two
   areas.
9. **The rule that holds a finished area**, from paths alone, outside comments and strings. An area is a folder
   `shell/<area>/` that holds `state.rs`. The whole's files are `shell.rs`, `shell/whole.rs`, `shell/whole/`,
   `shell/context_menu.rs`, `actions.rs`, `actions/`, `command_bar.rs`, `describe.rs`, `describe/`, `dialogs.rs`
   and `help.rs`. For each area in the list of finished areas in `ci/dep-rules.toml`, `cargo xtask rules` fails
   when (1) a file of the area (its folder and `shell/<area>.rs`) names `ShellModel`; (2) a file of the area names
   another area's module: a path through `shell::<other>`, `<other>` in a group `shell::{…}`, or a chain of
   `super::` that climbs out of the folder; (3) a file that is neither the area's nor the whole's names the area's
   module in one of those ways. An area not in the list is held by nothing of its own, but (3) keeps it from
   naming a finished one. When the ninth is in, the list is deleted: the rule holds for every area, and fails on an
   `impl ShellModel` in a file that is not the whole's.
10. **The pilot.** Before plc is converted, the frame's package builds: `Frame` in `shell/frame.rs` (`pub`, as the
    target of a public `Deref`) with the shared fields; `Areas` and `ShellModel { frame, areas }`, fluid with an
    empty `State`; `shell/whole.rs` with `Whole`, `Area<S>`, `AreaState` and its macro, the three `Deref`s,
    `dispatch`, `run_handler`, `lens`, `lens_mut`, `state`, `state_mut`, `split` and `later`, and `ref-cast` in
    the manifest; the areas' `State`s `pub(crate)` (a row names one); the renames of decision 8; the frame files'
    methods sorted: those that use only the frame's fields to `impl Frame`, those that dispatch or run a handler
    and reach no area to `impl Whole`, the others staying `impl ShellModel` where they are, which is its list, by
    the area each reaches; `shell.rs` holding the whole alone (`Prompt` to `shell/prompts.rs`). Where a function
    of `ShellModel` held two fields at once it names `self.frame.<field>`. It converts no area, resolves no
    crossing and nests no dialog. The gate after plc passes when plc's folder passes the rule and no file but plc's
    and the whole's names plc; its 16 nested dispatches are `Whole::dispatch` at their points; its three direct
    calls of another area's handler are `run_handler`, none a dispatch; every other crossing of plc is resolved by
    the first test of decision 6 that fits, each named in the report with its test; no expected transcript,
    picture or command log changed; `Frame` calls no area, by construction, as it has no lens; and the report
    lists the frame methods still on `ShellModel` and the forwards on `Whole`, by the area each reaches.

The form, written out (plc's `shell/plc/station/draw.rs`, one handler with a nested dispatch whose outcome is read
and one with a direct call of fluid's handler; the lens as it stands in `shell/whole.rs`):

```rust
#[derive(RefCast)]
#[repr(transparent)]
pub struct Whole { shell: ShellModel }

#[derive(RefCast)]
#[repr(transparent)]
pub(crate) struct Area<S> { shell: ShellModel, state: PhantomData<S> }

impl Deref for ShellModel { type Target = Whole; … }      // Whole::ref_cast(self)
impl Deref for Whole { type Target = Frame; … }           // &self.shell.frame
impl<S> Deref for Area<S> { type Target = Whole; … }      // Whole::ref_cast(&self.shell)

impl Whole {
    pub(crate) fn dispatch(&mut self, action: &ActionId, params: &Value) -> Outcome {
        self.shell.dispatch(action, params)
    }
    pub(crate) fn run_handler(&mut self, action: &ActionId, params: &Map<String, Value>) -> Outcome {
        match actions::find(action) {
            Some(meta) => (meta.handler)(&mut self.shell, params),
            None => failed(key!("error-unknown-action"), &[action]),
        }
    }
}

impl Area<State> {                                        // was: impl ShellModel {
    pub(super) fn draw_from_rack(&mut self, station: Uuid, only: Option<Uuid>, p: &Map<String, Value>) -> Outcome {
        // … the page named, or made with `self.dispatch("page.new", …)`
        let opened = self.dispatch("page.goto", &json!({ "folio": folio }));   // as today
        if opened != Outcome::Done {
            return opened;
        }
        let back = |s: &mut Self, why: String| { /* … */ s.rack_refuse(cursor, why) };
        let page = self.page_rows().get(self.page_index()).map(|r| r.id);     // the frame's
        // …
    }

    pub(crate) fn act_plc_module_place(&mut self, p: &Map<String, Value>) -> Outcome {
        // …
        match step {
            "bus" => self.put_station_here(device),
            "fluid" => self.run_handler(                  // was: self.act_fluid_draw_terminal(&Map::from_iter(…))
                "fluid.draw_terminal",
                &Map::from_iter([("terminal".to_owned(), Value::String(device.to_string()))]),
            ),
            _ => self.arm_station_box(device),
        }
    }
}

// actions/table/automation.rs: the row lends the shell to its area.
act("plc.module_place", Command, Menu::Plc, &[], station_module_placeable, None,
    |s, p| s.lens_mut::<plc::State>().act_plc_module_place(p)),
```

| Alternative | Why rejected |
|---|---|
| **A follow-up as data**: the handler returns the action to run next | It moves the nested action behind the outer one's closing steps, and each nested dispatch whose function reads the outcome or goes on (60 of 95 by the plan's count) needs a continuation |
| **A borrowed handle**, `Area<'a, S> { shell: &'a mut ShellModel }` | A read needs a second, shared handle (65 calls in plc from an act into one of its own reads), and a read that returns a reference names a lifetime. It needs no `unsafe`, and is the form if the cast's `unsafe` is refused |
| **One handle for every area** | A call of another area's function would read as one of its own: no crossing would show to the compiler or the rule |
| **The frame's fields private, reached by methods** | Areas name them about 1,500 times; every one would be rewritten, and the boundary between areas would gain nothing |
| **A lens generic over the whole**, `Area<S, W>`, to prepare area crates | Every area's functions would be compiled in the crate that names `W`, the whole's, which undoes the crates it prepares |
| **An area's rows of the table in its folder** | A row's closure takes the whole shell, and one area's rows stand in up to ten runs across the menu groups: the order would be kept by a list of slices |
| **An `after_action` step per area** | Today's closing steps interleave the areas; one step per area regroups them and changes the order |
| **A flat `Dialog` and `CardOrigin`** | The frame's and the other areas' uses of an area's dialog stay invisible to a rule that reads paths |
| **A forward written `self.shell.run_commit(cmd)`** | When the method moves onto `Whole` or `Frame`, auto-deref finds the forward itself, which then calls itself without a compiler error |
| **`grid` for the property grid** | The drawing has a grid (`page.grid`); the name would read as that one |
| **Area crates** (C9) | Open until the split is whole; decided for all nine areas or for none. Its cost under the lens is in decision 1 |

## Alternatives considered

| Alternative | Why rejected |
|---|---|
| **Merge the copies where they stand, no change of structure** | The reasons a copy was written remain: the next builder who needs a rule from a crate that is not in the manifest, or a word below the session, writes the next copy |
| **A crate for shared domain rules** (`ew-domain`) below the derivation | A second place to look beside the crate that defines the type; most of the rules need derived facts and so belong in `ew-derive`, which every user already reaches. It would have one reason to exist: that helpers were private |
| **Layers as a matrix** (named layers, each with the layers it may use) | It would also forbid sideways edges such as a renderer reading a record. No such edge was ever written; the two accidental edges in the history pointed upward, which the order catches. A matrix costs a judgement per new crate and a table to keep true |
| **The layers in prose only, no check** | The document's graph was that, and it drifted from the manifests and the rule file until builders took a missing edge for a forbidden one |
| **Printed forms as methods of the permissive types** (`Display` in `ew-schema`, `ew-units`) | It moves GPL code across the boundary for every value and puts the application's taste (decimal places, the word for an unknown colour) into the format crates that third parties build on |
| **One crate that holds every text file** | The simplest structure, but every text edit would rebuild all crates from the checks upward, and a word would stand far from the code that says it. Today's most-changed file would sit under seven crates |
| **Keep the four mechanisms and mend each** (render findings from their patterns inside `ew-checks`, leave headings as pairs in code) | No carrier below the session remains the cause: the next layer that must tell a person something writes a fifth |
| **Words as `MlText` in every shipped language, made where they are found** | Every producer formats each language eagerly, arguments cannot change order per language, and a third language is a change of code in every crate |
| **`Text` and its renderer in `ew-mltext`** | It puts Fluent into a format crate that third parties depend on |
| **A file-system crate** (`ew-fs`) for the seam, the lock, the clock and the atomic write | A new crate for what `ew-store` already holds; the edge from `ew-library` costs one manifest line and a longer first build of that crate |
| **Move the page-view glue from `ew-api` into `ew-scene`** | The two changed together in 4 of 17 commits; the report tables of a page need `ew-reports` and would stay behind, splitting the glue; the copies came from the scene handing out too little, which decision 6 mends without the move |
| **A crate for `ew-api`'s output; two crates for the view-model** | Measured: one edit costs 13 to 22 s before its tests start, so a split saves seconds for a crate more to find one's way in |
| **A command declares what follows its commit** (in `ew-commands`) | What follows is the window's affair (a selection, a sentence, the next tool), and several tools commit one command with different follow-ups |
| **The follow-up as data on the commit, no call back** | Most follow-ups read the page after the commit: the wires a placement drew, an error a wire brought |
| **The window keeps placing a refusal, on a richer outcome** | The place depends on the shell's state (an open dialog, a row with an error, the tool's notice); the window would keep reading that state, and a script would still not see it |
| **A rule that detects copies** | Not decidable. A public home and the type of a seam do the work: a seam that carries a `Text` cannot carry a sentence |
| **Generate the record kinds from a schema file** | `entities!` is one declaration already; it lacks accessors, not a generator |
| **Keep the large documents and bound their growth by a count** | A count pins a total and keeps the notes; a builder still opens 200 KiB for one section |

## Consequences

### Positive

- A builder finds the home of a new thing from one table and the answer to "may this crate use that one" from one
  list.
- Adding a record kind, a rule, a list kind, a setting or a subcommand touches its declaration.
- A wording is one entry per language; a word of the window rebuilds the shell and the window only.
- A script and a view-model test see what a person sees, so "it did not say why" can be tested below the window.
- The differences between copies become visible side by side, each a decision of two lines.

### Negative

- One new crate, `ew-l10n`, and a text folder in seven crates. A word of the domain rebuilds everything from the
  derivation upward when it changes, which is seldom.
- `ew-library` builds `ew-store` and with it `ew-model`.
- A new crate needs its place in the order.
- A rework of about 13,000 lines deleted and about 5,000 moved to another home (the readers' estimates, not
  measured), in twelve stages, during which the code is in part not yet as the architecture says; the plan names
  what is open.
- A lane that merges two copies must keep each caller's result, which is slower than taking one of them.
- The architecture document names things a third party never sees (the shell's rules); the format's own
  documents stay the place for those readers.

## Related

- **Design:** [architecture](../design/04-architecture.md) §3, §9, §13, §18 to §20;
  [project format](../design/05-project-format-and-persistence.md) §4;
  [checks](../design/15-checks-revisions-collaboration.md) §3.8; [UX and UI](../design/16-ux-ui.md);
  [design language](../design/16a-design-language.md).
- **Plan:** [the rework](https://github.com/Ironkode787/ElektraWatt/blob/cf5d3e1fb778c424c56f8a6827e6058dce11cdb6/docs/plan/m3.5-architecture.md): its map, its order and the owner's list;
  [the shell by area](../plan/m4.5-architecture.md) (C8), for amendment 5.
- **ADRs:** [ADR-0001](0001-core-model-persistent-maps.md), [ADR-0008](0008-transactions-undo-preview.md),
  [ADR-0011](0011-format-versioning-and-migration.md), [ADR-0014](0014-gui-toolkit-egui.md),
  [ADR-0019](0019-rule-engine-and-rule-packs.md), [ADR-0024](0024-licence-set-and-permissive-gpl-boundary.md),
  [ADR-0034](0034-schematic-drafting.md).
