<p align="center">
  <img src="assets/icons/app/elektrawatt.svg" width="72" height="72"
       alt="The ElektraWatt icon, a white lightning bolt on a blue square">
</p>

<h1 align="center">ElektraWatt</h1>

<p align="center">
  Design an electrical control cabinet, from the schematic to the papers the workshop builds it from.<br>
  Open source. Works offline. For Windows and Linux.
</p>

<p align="center">
  <b><a href="https://github.com/Ironkode787/ElektraWatt/releases/tag/v0.5.5">Download</a></b> ·
  <a href="docs/book/src/tutorials/index.md">Tutorials</a> ·
  <a href="docs/release-notes/0.5.5.md">Release notes</a> ·
  <a href="ROADMAP.md">Roadmap</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/window-schematic-dark.png">
    <img src="docs/images/window-schematic.png"
         alt="The ElektraWatt window with the sample project open on its PLC page. On the left are the pages and the
properties of a selected cylinder sensor. On the canvas two lamps hang on the output card, and a position switch and two
cylinder sensors go through their cables into the input card, each wire with its number.">
  </picture>
</p>

<p align="center"><sub>Funded by <a href="https://www.twe-o.nl">TWE-O B.V.</a></sub></p>

> [!NOTE]
> ElektraWatt is an early alpha with one developer. Try it out, but not yet for a job that has to be right. The
> latest release is
> [0.5.5](https://github.com/Ironkode787/ElektraWatt/releases/tag/v0.5.5) of 2026-12-28.

## From the schematic to the built cabinet

The pictures follow one job, the sample project that comes with the download. It is a small conveyor drive with a
pneumatic clamp.

### Draw the schematic

Place symbols and devices and draw the wires between them. Wire numbers, device tags and the cross-references between
a coil and its contacts follow every change. A strip's terminals are placed in one step, and wires become the cores of
a cable. A PLC station of cards gets its addresses, and each card is drawn on its page.

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/images/page-schematic.png"
      alt="Part of the control page. A breaker feeds a terminal strip, a stop and a start button switch a contactor's
coil, its own contact holds it and lights a lamp, and each wire has its number."></td>
    <td width="50%" valign="top"><img src="docs/images/window-plc-station.png"
      alt="The station view of the PLC. A CPU, an input card and an output card stand in their slots beside a free
slot, above a table of each slot's module, part, channels and addresses."></td>
  </tr>
  <tr>
    <td valign="top"><b>A control page.</b> The line under the coil says where its contacts are.</td>
    <td valign="top"><b>The PLC station.</b> The cards stand in their slots, each with its addresses.</td>
  </tr>
</table>

### Design the pneumatics

Pneumatics are in the same project as the electrical side, so a valve knows its output and a sensor its input.
**Drive a cylinder…** draws the cylinder, its flow controls, its sensors and its tubes from a valve position in one
step, and shows them before you apply. The lists give each cylinder's force and the air the machine takes, and the
tubes get their numbers, lengths, fittings and labels. There are pneumatics and vacuum only, with no hydraulics and no
simulation.

![Drive a cylinder on the pneumatics page. Above is the valve terminal with its two cylinders and, in blue, the new
cylinder with its flow controls and sensors on a spare valve. Below is the card with the position, the actuator, the
function, the speed by flow controls, a sensor at each end and the buttons Apply, Next position and
Cancel.](docs/images/window-drive-cylinder.png)

### Lay out the cabinet

The mounting plate, the door and the other faces are drawn at scale, with rails, ducts, cut-outs and cable glands.
**Route** lays each wire through the ducts, gives it a length and shows how full each duct is. Every hole and cut-out
goes into a hole table, a template at full size and a DXF.

![Route on the mounting plate before Apply. Two rails carry the devices with their tags, the wire ways run in blue
through the duct between them, one label says that 9 wires go to the door and one that the duct is 13 % full. Below
are the duct's fill and the length of each wire.](docs/images/window-route.png)

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/images/page-door.png"
      alt="The door seen from outside. The main switch's handle has its fixing holes, and three lamps and two
pushbuttons each sit in a round cut-out with its tag."></td>
    <td width="50%" valign="top"><img src="docs/images/page-hole-table.png"
      alt="The hole table. Each hole of the mounting plate and of the door has its number, its centre in X and Y, its
diameter and thread, and whether it is a fixing hole or a cut-out."></td>
  </tr>
  <tr>
    <td valign="top"><b>The door.</b> A device in the door brings its cut-out and its holes.</td>
    <td valign="top"><b>What to drill.</b> Every face has its holes in a table, measured from one corner.</td>
  </tr>
</table>

### Hand it to the workshop

The papers come from the drawing. They are the fitter's wire list with ferrules and markers, the label files, the
assembly, cut, consumables and order lists, and the drilling files. One package holds them all, and the project is
checked before the package is written.

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/images/page-wire-list.png"
      alt="The fitter's wire list. Each wire has two lines, from and to, with the device, the connection point, the
colour, the size, the length to cut and the ferrule or ring lug of each end."></td>
    <td width="50%" valign="top"><img src="docs/images/window-package.png"
      alt="The dialog Package for the workshop. The drawings, the wire list, the assembly lists, the cut list, the
consumables, the hole table, the label files and the drawings for drilling are each ticked, with what they hold."></td>
  </tr>
  <tr>
    <td valign="top"><b>The fitter's wire list.</b> Two ends a wire, with what to crimp on each.</td>
    <td valign="top"><b>The package.</b> One file with the drawings, the lists, the labels and the drilling files.</td>
  </tr>
</table>

### Make your own parts

Parts is one place to look up, change and make a part of every kind, with its symbol and its outline in the cabinet.
A starter library comes with the program, catalogues and EPLAN parts can be imported, and each part says what it is
ready for.

![A starter part in Parts, a three-pole miniature circuit breaker. In the middle are its identity, its piece on the
schematic, its connection points and its size in the cabinet. At the right are its symbol, its outline of 54 by 85 mm
and the list of what it is ready for.](docs/images/window-parts.png)

The pictures show the sample project `fixtures/sample/sample.ew` as the program in this repository draws it, which
can be newer than the 0.5.5 download. The [scripts](docs/images/src/README.md) make them anew.

## What else it does

- **Checks.** What is missing or contradictory is said in words, with a fix where there is one.
- **PLC software.** Tags are exchanged as AutomationML, TIA Portal tag tables and PLCopen XML.
- **Output.** The whole set as PDF/A, SVG, PNG or DXF, and the lists as CSV or XLSX.
- **Import.** QElectroTech projects, EPLAN parts and reports, DXF and PDF drawings as underlays, and parts catalogues.
- **After a release.** The rework list names the work that a change brings to a cabinet that is built.
- **Scripting.** Every action is a recorded command, and the `ew` command-line tool checks, exports and changes a
  project without a window.
- **Plain files.** A project is a folder of plain-text records that Git can compare and merge.
- **The window.** In English or Dutch, with a light and a dark theme.

## Get it

**[ElektraWatt 0.5.5](https://github.com/Ironkode787/ElektraWatt/releases/tag/v0.5.5)** for Windows 10 and 11 and
for Linux on x86-64:

| File | What it is |
|---|---|
| `ElektraWatt-0.5.5-x64-user-setup.exe` | The per-user setup for Windows, with the window, the `ew` command-line tool, the starter content, the sample project and the user guide. It needs no administrator rights |
| `ElektraWatt-0.5.5-x86_64.AppImage` | The same for Linux (glibc 2.35 or newer, as on Ubuntu 22.04 and Debian 12) |
| `ew-0.5.5-…` (`.zip`, `.tar.gz`) | The command-line tool `ew` alone |
| `SHA256SUMS` | The checksum of every other file |

- **Unsigned.** Windows may warn before it runs the setup. Check a download against `SHA256SUMS` first, as the
  guide's [Install ElektraWatt](docs/book/src/how-to/install.md) page shows.
- **Offline.** ElektraWatt makes no network connection of its own and has no telemetry ([PRIVACY.md](PRIVACY.md)).
- **Engineering verification.** Its checks do not replace engineering verification by a competent person.
- **Known limitations.** Section 7 of the [release notes](docs/release-notes/0.5.5.md) lists what is known not to
  work yet.

The guide's [tutorials](docs/book/src/tutorials/index.md) start from a copy of the sample project that comes with
the download.

## Where it stands

| | |
|---|---|
| **Released** | [0.5.5](docs/release-notes/0.5.5.md) (2026-12-28): a hygiene release with no new functions, in which a number that can be read two ways is refused or asked about, lists and pages are right in more cases, and the window's words are plainer in English and Dutch |
| **Next** | Papers one can build from, 0.5.6, planned and not started ([roadmap](ROADMAP.md)) |

The aim for 1.0 is the scope of the established tools of this class, with schematics, PLC and I/O, fluid power, a 3D
panel layout and manufacturing outputs ([vision](docs/design/00-vision-and-scope.md)). The 3D panel layout is not
built yet.

## Build it yourself

The pinned toolchain in `rust-toolchain.toml` is installed by rustup. Tests run with
[cargo-nextest](https://nexte.st).

```sh
cargo build --workspace --locked
cargo xtask check -p <crate>   # format, clippy, that crate's tests and the repository rules
cargo xtask check              # the same over the whole workspace, several minutes
```

To look at the sample project, work on a copy of it, because the program keeps a lock and a journal beside an open
project.

```sh
cp -r fixtures/sample/sample.ew /tmp/sample.ew
cargo run -p ew -- export pdf /tmp/sample.ew --out /tmp/sample.pdf
cargo run -p elektrawatt -- /tmp/sample.ew
```

The window needs a graphics adapter. Without one it exits with code 3 and names the headless mode, and `--no-gpu`
draws the canvas on the CPU. The user guide is built from [docs/book](docs/book) with mdBook.

There is no continuous integration until 1.0. `cargo xtask check` is the check, and
[CONTRIBUTING.md](CONTRIBUTING.md) describes the loop. A release is built by the release workflow from a candidate
tag ([docs/release](docs/release/README.md)). Work happens on a working branch, `main` is fast-forwarded to it at a
delivery, and a release is cut from its own branch `release/<X.Y>`.

| Topic | Decision |
|---|---|
| Language | Rust |
| Platforms | Desktop for Windows and Linux (macOS is not supported), offline-first ([ADR-0022](docs/adr/0022-platform-matrix-and-performance-budgets.md)) |
| Project format | Plain-text JSONL records in a directory, lossless on open, Git-friendly ([ADR-0010](docs/adr/0010-project-storage-jsonl-directory.md)) |
| UI toolkit | egui on wgpu with a CPU fallback for the canvas ([ADR-0014](docs/adr/0014-gui-toolkit-egui.md), [ADR-0015](docs/adr/0015-display-list-renderers-pdf.md)) |

Where to read on:

- [Documentation map](docs/README.md) for what to read for which task.
- [ADR index](docs/adr/README.md) for the decisions and the [plan](docs/plan/README.md) for the open work.
- [CLAUDE.md](CLAUDE.md), [.claude/orchestration.md](.claude/orchestration.md) and [.claude/agents](.claude/agents)
  for the setup of the AI assistance the project is developed with.

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) has the workflow, the DCO, the AI-use policy and the confidentiality rules. Beside
it stand [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), [SECURITY.md](SECURITY.md) for private vulnerability reporting,
[GOVERNANCE.md](GOVERNANCE.md) for who decides and how a contribution is reviewed, and the
[open-source governance document](docs/design/19-open-source-governance.md) for the roles and the RFC and ADR
process. The repository is public, so do not include customer data, personal names or confidential material in
issues or pull requests.

## Licences

| What | Licence |
|---|---|
| The application | GPL-3.0-or-later |
| The format crates | MIT OR Apache-2.0 |
| Symbols and templates | CC-BY-SA-4.0, with a design exception |
| Part data and examples | CC0 |
| Documentation | CC-BY-4.0 |

The licence texts are in `LICENSES/`, indexed by [LICENSE.md](LICENSE.md). The licence set and the boundary between
the permissive and the GPL crates are in [ADR-0024](docs/adr/0024-licence-set-and-permissive-gpl-boundary.md) and
checked by `cargo xtask rules`.

## Funding

ElektraWatt is funded entirely by **[TWE-O B.V.](https://www.twe-o.nl)** All funding for the project comes from
TWE-O B.V. There are no other funders, sponsors or grants.
