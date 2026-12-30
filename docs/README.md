# ElektraWatt documentation map

This page is the entry point to the documents. Read what your task needs and no more: the code is the reference for
how things work today, and a design document explains why and what is intended.

## Where to start

| You want to | Read |
|---|---|
| Know what is being worked on | [plan/README.md](plan/README.md), then the running milestone it names |
| Find where something lives | `cargo xtask where <name>` and `cargo xtask outline <file>`; for an overview, `cargo xtask gen-maps` writes the crate map (every crate and file, what it holds, its edges) and the action map (every action's entry, handler and text keys) into `target/map/` |
| Change code | [CONTRIBUTING.md](../CONTRIBUTING.md), "The development loop"; then the header of the crate you change (`src/lib.rs`), which says what the crate is for. The [architecture](design/04-architecture.md) is short and says where a thing lives, what may depend on what, how a text reaches a person and what the shell and the window own: read it whole before a change that crosses a crate. Read one of its chapters, or the design document of your area, only for the question you have |
| Understand the product | [Vision and scope](design/00-vision-and-scope.md), the [user guide](book/src/introduction.md) |
| Judge how the window should look and behave | [Design language](design/16a-design-language.md) and [UX and UI](design/16-ux-ui.md) |
| Know why something was decided | The [ADR index](adr/README.md) |
| Cut a release | [release/README.md](release/README.md) |

## design/

| Document | Purpose |
|---|---|
| [00 Vision and scope](design/00-vision-and-scope.md) | Why EW exists, users, goals, non-goals |
| [01 Brainstorm](design/01-brainstorm.md) | Lessons from the reference set, candidate ideas, open questions |
| [02a Requirements, core](design/02a-requirements-core.md) | Functional requirements of the core ECAD areas |
| [02b Requirements, extended](design/02b-requirements-extended.md) | PLC, fluid, layout, manufacturing, interop, UI, extensibility |
| [02c Non-functional requirements](design/02c-nonfunctional-requirements.md) | Measurable quality requirements |
| [03 Domain model](design/03-domain-model.md) | Entities, attributes, relationships, identity and invariants. Its chapters: [conventions, overview, values and identity](design/03-foundations.md), [project, structure and pages](design/03-project-pages.md), [functions, devices, parts, tags and numbering](design/03-devices-tags.md), [connectivity, interruption points, terminals and cables](design/03-connectivity.md), [PLC, bus, fluid, layout, manufacturing, revisions and checks](design/03-areas.md) |
| [04 Architecture](design/04-architecture.md) | The crates and their order, where each kind of thing lives, what is declared once, how a text reaches a person, the shell and the window, tests, documents. Its chapters: [04a](design/04a-model-editing-persistence.md) process model, core model, editing, persistence; [04b](design/04b-derived-data.md) derived data; [04c](design/04c-rendering-extensibility-reports-checks.md) rendering, extensibility, reports, checks; [04d](design/04d-defects-risks-alternatives.md) defects prevented, risks, alternatives |
| [05 Project format](design/05-project-format-and-persistence.md) | Directory layout, encoding, manifest, save protocol, migration. Its chapters: [principles, directory layout and canonical encoding](design/05-layout-encoding.md), [manifest, save, open, lock, journal and external changes](design/05-save-open-recover.md), [versions and migration, git and .ewz transport](design/05-versions-git-ewz.md), [libraries, revisions and the archive, platforms and the sample project](design/05-libraries-archive.md) |
| [06 Schematic editor](design/06-schematic-editor.md) | Editing of pages, symbols, devices, connections, frames. Its chapters: [position and concepts](design/06-concepts.md), [commands, normalisers, placing, moving and connecting](design/06-commands-connecting.md), [copy, selection, texts, undo and online checks](design/06-copy-select-undo.md), [editing tools and algorithms](design/06-tools-algorithms.md), [the window, outputs, edge cases and defects](design/06-window-edges.md) |
| [06a Drafting](design/06a-drafting.md) | Routing wires, arranging parts and settling texts on a schematic page. Its chapters: [what a good page is, and the model of a page](design/06a-measure-model.md), [routing](design/06a-routing.md), [placing](design/06a-placing.md), [texts, the window and proof](design/06a-texts-window.md), [placing by hand](design/06a-by-hand.md) |
| [07 Symbols, parts, macros](design/07-symbols-parts-macros.md) | Master data, parts database, macros, libraries. Its chapters: [symbols, function definitions, parts and macros as data](design/07-concepts.md), [behaviour and library governance](design/07-behaviour-libraries.md), [algorithms](design/07-algorithms.md), [Parts, the place for parts and symbols](design/07-place.md), [choosing a part for a device, and replacing one](design/07-choose-part.md), [pneumatic parts by kind](design/07-pneumatic-parts.md), [bringing parts in from files](design/07-imports.md) |
| [07a Symbol design standard](design/07a-symbol-design-standard.md) | Authoring profile for symbols |
| [08 Connections, terminals, cables](design/08-connections-terminals-cables.md) | Connectivity, potentials, wire properties, terminals, cables. Its chapters: [connectivity and wire properties](design/08-connectivity-wires.md), [what protects a wire](design/08-wire-protection.md), [wire numbering, cables and checks](design/08-numbering-terminals-cables.md), [terminal strips and terminals](design/08-terminals.md), [the supply and the potentials](design/08-supply-potentials.md) |
| [09 Reports, forms, output](design/09-reports-forms-output.md) | Report kinds, forms, report pages, the display-list pipeline. Its chapters: [report blocks, rows, forms and pagination](design/09-reports-forms.md), [forms, placeholders, frames and text styles](design/09-forms.md), [the page output pipeline and exports](design/09-output.md), [the frame and its title block, changed by a person](design/09-frames.md) |
| [10 PLC and bus](design/10-plc-and-bus.md) | PLC configuration, channels, addresses, fieldbus. Its chapters: [the PLC data](design/10-plc-data.md), [the PLC behaviour and rules](design/10-plc-behaviour.md), [the bus](design/10-bus.md), [exchange, outputs and the command line](design/10-exchange.md), [the window](design/10-window.md) |
| [11 Fluid power](design/11-fluid-power.md) | Pneumatics and hydraulics on the shared connection graph. Its chapters: [concepts, fluid and electrical devices, rules](design/11-concepts-rules.md), [what an end of a pneumatic part is](design/11-port-ends.md), [valve terminals](design/11-valve-terminals.md), [actuators and their sensors](design/11-actuators-sensors.md), [algorithms, checks, the window, outputs and import](design/11-algorithms-outputs.md), [air consumption and force](design/11-air-force.md), [drive a cylinder](design/11-drive-cylinder.md), [what a page and its lists print](design/11-printed.md) |
| [12 Panel layout](design/12-panel-layout.md) | Enclosures, rails, ducts, placements, panel pages. Its chapters: [placement and layout checks](design/12-placement-pages.md), [2D panel pages](design/12-panel-pages.md), [3D, collision, routing, lengths and thermal](design/12-3d-routing-thermal.md), [surface features, drilling and cut-outs](design/12-surface-features.md) |
| [13 Manufacturing outputs](design/13-manufacturing-outputs.md) | Wire records, ferrules, marking, production package. Its chapters: [end treatments](design/13-end-treatments.md): what goes on each wire end; [the workshop lists](design/13-workshop-lists.md): assembly lists, cut lists, consumables; [the rework list](design/13-rework-list.md): what changed since a release; [the cabinet in the rework list](design/13-rework-cabinet.md): what moved, was drilled or set in a built cabinet; [markers and labels](design/13-markers-labels.md): marking, the label engine, label files; [holes and the drawings for drilling](design/13-drilling.md); [the label file's profile and the package](design/13-package.md): the label file's export profile, the production package and the check before it; [verification and the as-built loop](design/13-verification-as-built.md): the checklists, the wiring viewer and the shop's facts back into the project |
| [14 Interop](design/14-interop.md) | Importers and exporters: QET, EPLAN data, DXF, spreadsheets. Its chapters: [scope, contracts and the import pipeline](design/14-contracts.md), [QElectroTech: geometry, elements, conductors and folios](design/14-qet-model.md), [QElectroTech: texts, terminals, tables, the verifier and the symbol map](design/14-qet-content.md), [EPLAN data, DXF and DWG, STEP and PLC exchange](design/14-eplan-dxf-step.md), [tables, exports, legal limits, hostile input and corpora](design/14-tables-limits.md) |
| [15 Checks, revisions, collaboration](design/15-checks-revisions-collaboration.md) | Rule catalogue, release workflow, revisions. Its chapters: [scope, rules and the rule engine](design/15-rule-engine.md), [the rule catalogue](design/15-rule-catalogue.md), [revisions and collaboration](design/15-revisions-collaboration.md) |
| [16 UX and UI](design/16-ux-ui.md) | Workspace, navigators, property grid, command palette, wizards. Its chapters: [the shell and the main window](design/16-shell.md), [cards and what they say](design/16-cards.md), [the interaction model](design/16-interaction.md), [navigators, properties, tables and history](design/16-panels.md), [onboarding and accessibility](design/16-onboarding-access.md), [theming, language, help and the rest](design/16-theming-help.md) |
| [16a Design language](design/16a-design-language.md) | Pillars, tokens, layout, components, command bar, wording. Its chapters: [the user, the pillars and the tokens](design/16a-pillars-tokens.md), [the layout](design/16a-layout.md), [components: states to menus](design/16a-components.md), [components: palettes to finding rows](design/16a-components-more.md), [canvas overlays, wording, command progression and sources](design/16a-overlays-wording.md) |
| [17 Extensibility](design/17-extensibility.md) | CLI, session API, scripting, SQL projection, plugins. Its chapters: [commands, the ew command line and the session API](design/17-commands-cli.md), [scripting, SQL, MCP, plugins and stability](design/17-scripting-sql-plugins.md) |
| [18 Quality, security, release](design/18-quality-security-release.md) | Test strategy, security, build, release. Its chapters: [scope, test strategy, performance and CI](design/18-tests-ci.md), [toolchain, release, signing, security and privacy](design/18-release-security.md) |
| [19 Open-source governance](design/19-open-source-governance.md) | Licences per layer, sign-off, roles, decision process |
| [23 Symbol coverage of the pilot corpus](design/23-symbol-coverage-pilot-corpus.md) | The pilot's QET element types mapped to the starter symbols |
| [Glossary](design/glossary.md) | Terms, identifier schemes, EPLAN/QET/EW translation table |

## The other folders

| Folder | What it holds |
|---|---|
| [adr/](adr/README.md) | Architecture decision records, one per decision, with status |
| [book/](book/README.md) | The user guide (mdBook). Its reference pages are generated by `cargo xtask docs-gen`, not committed |
| [plan/](plan/README.md) | The running milestone and the backlog |
| [release/](release/README.md) | The release procedure and checklist, and the record of each release |
| `release-notes/` | The notes of each release, and `unreleased.md` for the next |
| `research/` | The research behind the design: the reference drawing, standards, other tools, formats |
| [security/](security/threat-model.md) | The threat model |

## Keeping the documents right

- A document states what is true or intended now. When behaviour changes, change the sentence that describes it;
  do not append an amendment, a date or a reference to where it was decided.
- A decision with consequences for the architecture gets an ADR ([how to add one](adr/README.md#how-to-add-an-adr)).
- Open work is a row of the [backlog](plan/backlog.md).
- House rules (public repository, no customer data) are in [CLAUDE.md](../CLAUDE.md) and
  [CONTRIBUTING.md](../CONTRIBUTING.md).
