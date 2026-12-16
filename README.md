# ElektraWatt

An open-source program for designing electrical control cabinets, from the schematic to the papers the workshop
builds the cabinet from; it works offline, on Windows and Linux.

<p align="center">
  <a href="https://github.com/Ironkode787/ElektraWatt/releases/tag/v0.4.5">Download</a> ·
  <a href="docs/book/src/tutorials/index.md">Tutorials</a> ·
  <a href="docs/release-notes/0.4.5.md">Release notes</a> ·
  <a href="ROADMAP.md">Roadmap</a>
</p>

![The ElektraWatt window with the sample project open: the pages and the page's properties on the left, and on the
canvas the PLC page with its input and output cards, two lamps, a position switch on a cable, the wire numbers and the
page links to the supply](docs/images/window-schematic.png)

> [!NOTE]
> ElektraWatt is an early alpha: try it out, but not yet for a job that has to be right. The latest release is
> [0.4.5](https://github.com/Ironkode787/ElektraWatt/releases/tag/v0.4.5) of 2026-12-16.

> **Funded by [TWE-O B.V.](https://www.twe-o.nl)** All funding for ElektraWatt comes from TWE-O B.V.; the project
> has no other funders or sponsors.

## From the schematic to the built cabinet

One job, the sample project that comes with the download: a small conveyor drive with a pneumatic clamp.

| | |
|---|---|
| ![Part of the control page: a breaker feeds a terminal strip, a stop and a start button switch a contactor's coil, its own contact holds it and lights a lamp, and each wire has its number](docs/images/page-schematic.png) | ![The station view of the PLC: a CPU and an input and an output card in their slots, a free slot, and a table of each slot's module, part, inputs or outputs and addresses](docs/images/window-plc-station.png) |
| **Draw.** Wire numbers, device tags and the cross-references between a coil and its contacts follow every change. | **Terminals, cables and the PLC.** A station of cards gets its addresses, and each card is drawn on its page. |
| ![The mounting plate at scale: two rails with the terminal strips, the breakers, the power supply, the contactor, the PLC and the valve terminal on them, each with its tag, and a wire duct between the rails](docs/images/page-plate.png) | ![The door seen from outside: the main switch's handle with its fixing holes, three lamps and two pushbuttons, each in its round cut-out with its tag](docs/images/page-door.png) |
| **The cabinet.** The plate at scale, with rails, ducts and every device at the width of its part. | **Its door and its other faces.** Devices go in the door with their cut-outs and holes; the bottom gets a gland for each cable. |
| ![The fitter's wire list: two lines a wire, from and to, with the device, the connection point, the colour, the size, the length to cut and the ferrule or ring lug of each end](docs/images/page-wire-list.png) | ![The order list: position, quantity, unit, maker, part number and description, under a heading for terminals and one for devices](docs/images/page-order-list.png) |
| **The fitter's wire list.** Each wire's two ends, with its colour, size, length through the ducts, ferrules and markers. | **What to order.** Parts and consumables under a heading per kind, counted from the drawing. |
| ![The hole table: each hole of the mounting plate with its number, its centre in X and Y, its diameter and thread, and what it fixes](docs/images/page-hole-table.png) | ![The dialog Package for the workshop: the drawings, the wire list, the assembly lists, the cut list, the consumables and the hole table, each ticked, with what it holds](docs/images/window-package.png) |
| **What to drill.** Every hole and cut-out of each face in a table, a template at full size and a DXF. | **Hand it over.** One package with the drawings, the lists, the label files and the drilling files, checked first. |

## In the window

**Parts.** One place to look up, change and make a part of every kind, with its symbol and its picture in the cabinet.

![Parts with a starter part open, a three-pole breaker: the list of parts on the left, its identity, its pieces on the
schematic and its connection points in the middle, and at the right its symbol, its outline in the cabinet and what
it is ready for](docs/images/window-parts.png)

**Replacing a part.** The dialog lists the parts that fit, and shows what follows before you choose.

![The dialog Another part for -102F1 over the control page: four breakers that can stand there, the three-pole one
chosen, and at the right its width now and then, a line that says the pages draw the device anew as a three-pole
breaker with its wires on the pins of the same name, and the devices that move along the rail to make
room](docs/images/window-replace-part.png)

**The dark theme.**

![The pneumatics page of the sample project in the dark theme](docs/images/window-dark-theme.png)

All pictures show the sample project `fixtures/sample/sample.ew` as the program in this repository draws it, which can
be newer than the 0.4.5 download: the pages are `ew render` output, the window pictures frames of the program's own
offscreen renderer (`elektrawatt --headless --visual`) at 1920 × 1080, and the scripts that make them anew are in
[docs/images/src](docs/images/src/README.md).

## What it does

- **Schematics.** Symbols, devices and wires; page links, cross-references, wire numbers and tags follow each change.
- **Terminals and cables.** A strip's terminals in one step, wires turned into a cable's cores, their lists from the
  drawing.
- **PLC and bus.** Stations, cards and addresses, the cards drawn on pages, tags exchanged with PLC software
  (AutomationML, TIA Portal tag tables, PLCopen XML).
- **Fluid power.** Valve terminals, cylinders and tubes on pneumatic pages that share devices with the electrical ones.
- **The cabinet.** Plate, door, sides, top and bottom at scale, with rails, ducts, cut-outs, glands and clearances.
- **Drilling.** Every hole and cut-out in a hole table, a template at full size and a DXF.
- **Wire ways.** Route lays each wire through the ducts, gives it a length and shows each duct's fill.
- **The workshop's lists.** The fitter's wire list, label files, assembly, cut, consumables and order lists, and after
  a release the rework list.
- **The package.** One file for the workshop with the drawings, the lists, the label files and the drilling files.
- **Parts.** One place for parts of every kind and their symbols: the starter library, imported catalogues, your own.
- **Checks.** What is missing or contradictory, in words, with a fix where there is one.
- **Output.** The whole set as PDF/A, SVG, PNG or DXF; the lists as CSV or XLSX.
- **Import.** QElectroTech projects, EPLAN parts and reports, DXF and PDF drawings as underlays, parts catalogues.
- **Scripting.** Every action is a recorded command: the `ew` command-line tool checks, exports and changes a project
  without a window.

## Get it

**[ElektraWatt 0.4.5](https://github.com/Ironkode787/ElektraWatt/releases/tag/v0.4.5)** for Windows 10 and 11 and
for Linux on x86-64:

| File | What it is |
|---|---|
| `ElektraWatt-0.4.5-x64-user-setup.exe` | The per-user setup for Windows: the window, the `ew` command-line tool, the starter content, the sample project and the user guide; no administrator rights needed |
| `ElektraWatt-0.4.5-x86_64.AppImage` | The same for Linux (glibc 2.35 or newer, as on Ubuntu 22.04 and Debian 12) |
| `ew-0.4.5-…` (`.zip`, `.tar.gz`) | The command-line tool `ew` alone |
| `SHA256SUMS` | The checksum of every other file |

Nothing is signed yet, so Windows may warn before it runs the setup: check a download against `SHA256SUMS` first, as
the guide's [Install ElektraWatt](docs/book/src/how-to/install.md) page shows. ElektraWatt makes no network
connection of its own and has no telemetry ([PRIVACY.md](PRIVACY.md)). The
[release notes](docs/release-notes/0.4.5.md) list what changed and, in section 7, what is known not to work yet.

The guide's [tutorials](docs/book/src/tutorials/index.md) start from a copy of the sample project that comes with
the download.

## Where it stands

| | |
|---|---|
| **Released** | [0.4.5](docs/release-notes/0.4.5.md) (2026-12-16): a fix release that makes what [0.4.0](docs/release-notes/0.4.0.md) brought hold in the hand, from the schematic to the built cabinet, with the workshop's lists, the cabinet's faces and their drilling, wire ways and lengths, one package for the workshop and one place for parts |
| **Next** | Fluid power designed, not only drawn ([roadmap](ROADMAP.md)) |

The aim for 1.0 is the scope of the established tools of this class: schematics, PLC and I/O, fluid power, a 3D
panel layout and manufacturing outputs ([vision](docs/design/00-vision-and-scope.md)).

## Build it yourself

The pinned toolchain in `rust-toolchain.toml` is installed by rustup. Tests run with
[cargo-nextest](https://nexte.st).

```sh
cargo build --workspace --locked
cargo xtask check -p <crate>   # format, clippy, that crate's tests and the repository rules
cargo xtask check              # the same over the whole workspace, several minutes
```

To look at the sample project, work on a copy of it, because the program keeps a lock and a journal beside an open
project:

```sh
cp -r fixtures/sample/sample.ew /tmp/sample.ew
cargo run -p ew -- export pdf /tmp/sample.ew --out /tmp/sample.pdf
cargo run -p elektrawatt -- /tmp/sample.ew
```

The window needs a graphics adapter; without one it exits with code 3 and names the headless mode. `--no-gpu` draws
the canvas on the CPU. The user guide is built from [docs/book](docs/book) with mdBook.

There is no continuous integration until 1.0: `cargo xtask check` is the check, and
[CONTRIBUTING.md](CONTRIBUTING.md) describes the loop. A release is built by the release workflow from a candidate
tag ([docs/release](docs/release/README.md)).

## How it is built

| Topic | Decision |
|---|---|
| Language | Rust |
| Platforms | Desktop for Windows and Linux (macOS is not supported), offline-first ([ADR-0022](docs/adr/0022-platform-matrix-and-performance-budgets.md)) |
| Project format | Plain-text JSONL records in a directory, lossless on open, Git-friendly ([ADR-0010](docs/adr/0010-project-storage-jsonl-directory.md)) |
| UI toolkit | egui on wgpu with a CPU fallback for the canvas ([ADR-0014](docs/adr/0014-gui-toolkit-egui.md), [ADR-0015](docs/adr/0015-display-list-renderers-pdf.md)) |
| Application licence | GPL-3.0-or-later |
| Format crates | MIT OR Apache-2.0 |
| Symbols and templates | CC-BY-SA-4.0, with a design exception |
| Part data and examples | CC0 |
| Documentation | CC-BY-4.0 |

The licence texts are in `LICENSES/`, indexed by [LICENSE.md](LICENSE.md); the licence set and the boundary between
the permissive and the GPL crates are in [ADR-0024](docs/adr/0024-licence-set-and-permissive-gpl-boundary.md) and
checked by `cargo xtask rules`.

Where to read on:

- [Documentation map](docs/README.md): what to read for which task.
- [ADR index](docs/adr/README.md) for the decisions and the [plan](docs/plan/README.md) for the open work.
- [CLAUDE.md](CLAUDE.md), [.claude/orchestration.md](.claude/orchestration.md) and [.claude/agents](.claude/agents):
  the project is developed with AI assistance, and this is its setup.

Work happens on a working branch. `main` is fast-forwarded to it at a delivery; a release is cut from its own
branch `release/<X.Y>`.

## Funding

ElektraWatt is funded entirely by **[TWE-O B.V.](https://www.twe-o.nl)** All funding for the project comes from
TWE-O B.V.; there are no other funders, sponsors or grants.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the workflow, the DCO, the AI-use policy and the confidentiality rules,
[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), [SECURITY.md](SECURITY.md) (private vulnerability reporting),
[PRIVACY.md](PRIVACY.md) (every data flow; there is no telemetry), [GOVERNANCE.md](GOVERNANCE.md) (who decides, and how a
contribution is reviewed), [ROADMAP.md](ROADMAP.md) (the milestones) and [LICENSE.md](LICENSE.md) (the licence index).
Roles, the RFC and ADR process and the AI-use policy are described in
the [open-source governance document](docs/design/19-open-source-governance.md). The repository is public: do not
include customer data, personal names or confidential material in issues or pull requests.
