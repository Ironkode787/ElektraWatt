<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Roadmap

This page lists the milestones of ElektraWatt by name and content, in order. It carries no dates. The milestone
that is running and the open work are in [docs/plan/](docs/plan/README.md).

## Milestones

| Milestone | Name | What it delivers |
|---|---|---|
| M0 | Kick-off and foundations | The workspace and CI on every supported platform, the licence files and the licence-boundary check, the pilot kick-off |
| M1 | Spine exit: headless golden PDF | `ew export pdf` writes the whole reference drawing set from the model, headless; the acceptance tests pass |
| M-PP | Pilot preview 0.0.x | Interactive 2D editing of new projects with the starter symbols, core reports and PDF; unsigned builds for the pilot only |
| M2 | MVP: pilot release 0.1.0 | The first release, for Windows and Linux: a per-user Windows setup, a Linux AppImage and the command-line archives, with the golden sample and the documentation inside. Interactive 2D editing of the reference set, QET imports and the pre-delivery check. It is unsigned and has no update check and no crash upload |
| M2.5 | Maintenance | No features: the code base and the documents cleaned up, the tests reviewed, and the over-design removed (the symbol editor moved into 0.1.0) |
| M2.5-Fix | A properly working program: release 0.2.0 | Every open fix, and every fix the maintenance turns up, until the program works as a whole in hands-on use |
| M3 | Automation breadth | New development only: PLC, bus and fluid models; exchange with TIA Portal and PLCopen tools; EDZ, DXF and DWG import; automation workspaces |
| M3.5 | Hygiene: release 0.3.5 | The repository made cheaper to work in (the reference project retired for a sample the program draws, the tests weeded, files split), then a round of fixes from the first production job and the owner's tests |
| M4 | Manufacturing and 2D/3D panel | The workshop's lists from the schematic: the production wire list with ferrules and markers, label files, assembly and cut lists; devices in the door, holes and cut-outs; wire ways through the ducts, wire lengths and duct fill; one package for the workshop and exports by profile. The 3D view and the STEP reader left it for M6 (owner, 2026-11-26) |
| M4.5 | Fixes and hygiene: release 0.4.5 | No features: what 0.4.0 brought made to hold in the hand (the owner's test of 0.4.0, a test that every kind of part survives Save, a test that every preview says what its command does, the open rows a person meets), and the build and test loop made cheaper before M5 |
| M5 | Fluid power | Pneumatics designed, not only drawn: makers' parts by kind, cylinders with their sensors wired or plugged into an input, the actuator list, valve terminals sized when placed, filled from a table and drawn over several pages, a cylinder driven from a valve position in one step, air consumption and force, and tubes with their numbers, sizes, lengths, fittings, cut list and labels |
| M5.5 | Hygiene | No features: every question that several places in the code answer gets one place that answers it, starting from a count of them; what was built beyond what a person can meet is taken out; documents, checks and tests that nobody reads or that guard nothing go |
| M5.6 | Papers one can build from | No features: four groups of open rows where a list or a drawing is quietly wrong are made right (a device set Not fitted in the papers, the rework list between two revisions, a relay's contacts under another part, a cable core without a size). With it what the owner met in his test of 0.5.5, and one new function he asked for: a part holds its documents (owner, 2026-12-29) |
| M6 | 1.0 feature complete (beta) | Every 1.0 feature merged; beta releases for the pilot and early adopters. The MCP server whole, for an AI agent of the person's choice: reading, changes the person approves, and the bridge to the open window, with the part designer first (owner, 2026-12-28) |
| M7 | 1.0 release | The format freeze and external acceptance. What the first release leaves for 1.0 comes in here: signed releases, the per-machine installer and the `.deb` package, the update check and the crash report with minidump, and the CRA processes |
| 1.x | Backlog | Work that follows 1.0 and is not yet split into packages |

## Where it stands

| Milestone | State |
|---|---|
| M0 to M2 | Closed: 0.1.0 was released on 2026-11-08 for Windows and Linux, unsigned and with no network code |
| M2.5 | Closed on 2026-11-11: the maintenance step ([plan and exit record](https://github.com/Ironkode787/ElektraWatt/blob/03848ea6b52e2a933988bc81cee043627f88681b/docs/plan/m2.5.md)) |
| M2.5-Fix | Closed: 0.2.0 was released on 2026-11-13, the fixes that make the program work well in the hand ([plan and log](https://github.com/Ironkode787/ElektraWatt/blob/0926a57cebcde0316023c66b992d075549a3a5fd/docs/plan/m2.5-fix.md)) |
| M3 | Closed: 0.3.0 was released on 2026-11-20, automation breadth ([plan and log](https://github.com/Ironkode787/ElektraWatt/blob/935e1507e1f6a175c7d93615fb441ada68cc82dc/docs/plan/m3.md)) |
| M3.5 | Closed: 0.3.5 was released on 2026-11-26, hygiene, one architecture and a fix round ([plan and log](https://github.com/Ironkode787/ElektraWatt/blob/73b290039a04f6b58bd4b35a7004bfccbfee1de1/docs/plan/m3.5.md)) |
| M4 | Closed: 0.4.0 was released on 2026-12-05, from the schematic to the built cabinet ([plan and log](https://github.com/Ironkode787/ElektraWatt/blob/724e53a3181bc7957ad38ec102ab2cae1b32c329/docs/plan/m4.md)) |
| M4.5 | Closed: 0.4.5 was released on 2026-12-16, fixes and hygiene, with the window's code taken apart by area ([plan and log](https://github.com/Ironkode787/ElektraWatt/blob/992989e2fda6651b7c7280a17c89f0557702bcb8/docs/plan/m4.5.md)) |
| M5 | Closed: 0.5.0 was released on 2026-12-26, fluid power ([plan and log](https://github.com/Ironkode787/ElektraWatt/blob/a475d4dac132018858b0c149b10dc7cf20360a51/docs/plan/m5.md)) |
| M5.5 | Closed: 0.5.5 was released on 2026-12-28, hygiene ([plan and log](https://github.com/Ironkode787/ElektraWatt/blob/581de672ea5ad54d033f82ffc3030079dc9b86c3/docs/plan/m5.5.md)) |
| M5.6 | Running since 2026-12-29: release 0.5.6 ([plan](docs/plan/m5.6.md)) |
| M6, M7, 1.x | Not started |

What works today, in short: the desktop window opens, edits and checks a project, with navigators, table mode, a
history, the 2D panel layout and printing; the `ew` command-line tool imports QElectroTech projects, checks, exports
PDF/A-2b, SVG and tables (with the Excel round trip), prints and upgrades a project of an older format. 0.3.0 is an
early alpha that adds the PLC workspace, bus networks, fluid power, drawing and EPLAN imports, and Arrange and route. The
[README](README.md#where-it-stands) lists what is built.

## What is not on the roadmap

The non-goals of the project are in the [vision](docs/design/00-vision-and-scope.md#4-non-goals).

## Keeping this page right

This page changes with the plan, by a commit like any other file.
