<!--
SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
SPDX-License-Identifier: CC-BY-4.0
-->

# Unreleased changes

The changes since the last release, 0.5.5, one line each, and nowhere else: a change that a user, a script or a
reader of the format can see writes its line here, in the commit that makes it. A line starts with its kind:
`api-add`, `api-break`, `behaviour-change`, `dependency`, `format-removed`, `format-variant` or `text-change`; a fix is
a `behaviour-change`. `cargo xtask api-guard` reads the `format-variant` and `format-removed` lines.

When a release branch is cut, `docs/release-notes/<X.Y.Z>.md` is written from these lines, with its summary
(`## In short`, at most 30 one-line bullets for a draughtsman: docs/release/README.md, section 3), and the lines go
from this file on both branches. From then on a fix to a candidate writes its line in `<X.Y.Z>.md`, and every other
change here.

- `behaviour-change`: Import… in Parts now offers all file types it reads (CSV, XLSX, DXF, EPLAN parts files and symbol files) in the file dialog, first together as Parts files and then per kind.
- `behaviour-change`: Right-clicking a front page no longer offers Wire colours and sizes…; it remains in Output ▸ Lists on the command bar and in the Output menu.
- `text-change`: The title block's field `project.document_title` is now labelled "Subtitle" (Dutch "Ondertitel") with updated help text describing it as the second line on the cover.
- `text-change`: On New project, the drawing number box now says "Leave empty to use the job number" (Dutch "Laat leeg voor het opdrachtnummer") instead of "as the job number".
- `behaviour-change`: A small toolbar button that stands alone in its place (such as New symbol) now responds across the full height of its place in the row for clicks, hover fill and keyboard focus.
