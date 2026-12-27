# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in en-GB: import, export, print, external changes and the exchange with other programs.
# One message per key; `{ $p0 }`, `{ $p1 }`, ... are the arguments, always strings. The source language
# and the fallback of every other.

external-none = none (create one with Project ▸ Setup ▸ External reference…)
# The same, when `external_ref.new` has a key: the key from the keymap.
external-none-key = none (create one with Project ▸ Setup ▸ External reference…, { $p0 })
# A generated page's row source in words.
report-source-sql = SQL report { $p0 }
# The export toast names its pages by kind.
export-pages-drawing = { $p0 ->
        [one] 1 drawing page
       *[other] { $p0 } drawing pages
    }
export-pages-divider = { $p0 ->
        [one] 1 section divider page
       *[other] { $p0 } section divider pages
    }
export-pages-report = { $p0 ->
        [one] 1 report page
       *[other] { $p0 } report pages
    }

# The print pre-dialog, its preview and its toasts.
print-title = Print
print-range = Range
print-range-all = All
print-range-current = Current page
print-range-selected = The selected pages
export-pdf-button = Export…
print-range-sections = Sections
print-range-pages = Pages
print-section-row = Section { $p0 }: { $p1 }
print-paper = Paper
print-paper-sheet = Sheet size
print-fit = Scale to fit
print-mono = Monochrome
print-preview = Preview
print-page-of = { $p0 } of { $p1 }
print-previous = Previous
print-next = Next
print-first-page = This is the first page. Use Next to continue.
print-last-page = This is the last page. Use Previous to go back.
print-button = Print…
print-viewer-button = Open in PDF viewer
print-empty-title = No pages to print
print-empty-text = Tick a section or type the pages to print
print-building = Building the print set… { $p0 } %
print-writing = Writing the print set…
print-failed = The print set could not be built: { $p0 }
# The refusal of the Pages text, under the field.
print-pages-error = The pages could not be read. Type folio labels or ranges, separated by commas.
# The Pages text names a report block's place: $p0 its folio.
print-pages-place = { $p0 } is not printed because the report has no rows yet.
# The Pages text names a divider's place: $p0 its folio, $p1 its section's number.
print-pages-divider-place = { $p0 } is not printed because section { $p1 } does not have any pages to print yet.
print-unavailable = Printing is not available in this window. Export a PDF and print it from your PDF viewer.
plc-export-title = Export to PLC software
plc-count-stations = { $p0 ->
        [one] 1 station
       *[other] { $p0 } stations
    }
plc-count-modules = { $p0 ->
        [one] 1 module
       *[other] { $p0 } modules
    }
plc-count-channels = { $p0 ->
        [one] 1 channel
       *[other] { $p0 } channels
    }
plc-count-tags = { $p0 ->
        [one] 1 tag
       *[other] { $p0 } tags
    }
plc-count-by-address = { $p0 ->
        [one] 1 named by its address
       *[other] { $p0 } named by their address
    }
plc-import-title = Import { $p0 }
plc-import-summary = { $p0 } changed, { $p1 } in conflict, { $p2 } removed, { $p3 } parked. Nothing changes until you apply.
plc-import-tab-changed = Changed ({ $p0 })
plc-import-tab-conflicts = Conflicts ({ $p0 })
plc-import-tab-removed = Removed ({ $p0 })
plc-import-tab-parking = Parking ({ $p0 })
plc-import-keep-ours = Keep the project value
plc-import-take-theirs = Use the file value
plc-import-ambiguous = several objects match
plc-import-unmatched = no object matches
plc-import-create = Create unplaced
plc-import-complete = The file is complete. Remove what is not in it
plc-import-sides = project: { $p0 } → file: { $p1 }
plc-import-no-value = nothing
plc-import-empty = Nothing in this tab.
plc-import-row = { $p0 } · { $p1 }
plc-import-object = { $p0 } { $p1 }
external-records = { $p0 ->
        [one] 1 item
       *[other] { $p0 } items
    }
external-changes = { $p0 ->
        [one] 1 change
       *[other] { $p0 } changes
    }
external-absent = (none)
external-whole-record = The whole item
external-deleted = deleted
external-changed = changed
external-present = present
external-title = Keep your changes or the ones on disk?
external-text = { $p0 ->
        [one] Changed here and on disk: { $p1 }. Before you can save, choose your version or the version on disk
       *[other] Changed here and on disk: { $p1 }. Before you can save, choose your version or the version on disk for each
    }.
external-fields = { $p0 ->
        [one] 1 field
       *[other] { $p0 } fields
    }
external-apply = Apply
external-all-mine = All mine
external-all-theirs = All theirs
external-later = Decide later
external-base = Base
external-mine = Mine
external-theirs = Theirs
external-row = { $p0 } · { $p1 }
external-side = { $p0 }: { $p1 }

# The QElectroTech import card, its checkpoint confirmation and the front door's refusals.
import-card-title = Import { $p0 }
import-card-does = Choose Create project to create a new project in the folder { $p0 }, with { $p1 }, { $p2 } and { $p3 }.
import-card-verdict-clean = Everything in the file was imported.
import-card-verdict-warnings = { $p0 ->
        [one] The file was imported. Check 1 point. You can continue working in the meantime.
       *[other] The file was imported. Check { $p0 } points. You can continue working in the meantime.
    }
import-card-verdict-errors = { $p0 ->
        [one] The file was imported, but 1 point must be corrected before the drawings are correct.
       *[other] The file was imported, but { $p0 } points must be corrected before the drawings are correct.
    }
import-card-group-errors = To be corrected
import-card-group-warnings = To be checked
import-card-group-infos = For your information
import-card-row = { $p0 } × { $p1 }
import-card-more-kinds = { $p0 ->
        [one] and 1 more kind
       *[other] and { $p0 } more kinds
    }
import-card-where = When the new project opens, this list is shown in Check ▸ Messages under Migration report.
import-card-pages = { $p0 ->
        [one] 1 page
       *[other] { $p0 } pages
    }
import-map-rows = { $p0 ->
        [one] 1 row
       *[other] { $p0 } rows
    }
import-card-devices = { $p0 ->
        [one] 1 device
       *[other] { $p0 } devices
    }
import-card-connections = { $p0 ->
        [one] 1 connection
       *[other] { $p0 } connections
    }
# The import banner's count of the migration report's findings.
import-card-findings = { $p0 ->
        [one] 1 finding
       *[other] { $p0 } findings
    }
import-confirm-create = Create project
reimport-match-title = Re-import into the earlier import?
reimport-match-text = { $p0 } matches the earlier import of { $p1 } ({ $p2 } % of its items).
reimport-match-accept = Re-import
reimport-card-title = Re-import { $p0 }
reimport-card-summary = Re-import of { $p0 }: { $p1 } added, { $p2 } changed in the source, { $p3 } kept with your changes, { $p4 } changed on both sides and kept, { $p5 } removed in the source and kept, { $p6 } unchanged.
reimport-card-nothing = Nothing to re-import. The file has not changed since the last import.
reimport-card-nothing-kept = Nothing to re-import. The file has not changed since the last import. { $p0 } kept with your changes.
reimport-card-more = and { $p0 } more changes
reimport-card-apply = Apply
reimport-row-added = Added: { $p0 }
reimport-row-source = Changed in the source: { $p0 }
reimport-row-both = Changed on both sides, kept: { $p0 }
reimport-row-removed = Removed in the source, kept: { $p0 }
reimport-row-member = { $p0 }: here “{ $p1 }”, in { $p2 } “{ $p3 }”
report-block-new-title = New report block
eplan-macro-incomplete = Some macro records could not be converted. Check geometry and assign every connection direction.
eplan-styles-review = Compare the line and text styles with the original macro.
eplan-generated-body = This outline was generated from part connections. It is not the original EPLAN drawing.
eplan-function-review = Check the generated function definition and pin mapping before use.
eplan-archive-skipped = Some files in the archive do not contain a supported symbol drawing and were not imported.
eplan-slk-subset = Imported the A variant from a native SLK library. Other orientations are generated by ElektraWatt. Review the drawing before use.
eplan-slk-pins-review = The connection points could not be read. Add and verify every electrical connection before use.
eplan-style-review = Drawing styles were mapped to the standard line style. Verify line weights, fills and text.

eplan-slk-graphics-incomplete = Some library graphics could not be converted. Compare the drawing with its source before use.
eplan-title = Import { $p0 }
eplan-terms-title = EPLAN Data Portal terms
eplan-terms-text = The terms of the EPLAN Data Portal restrict the data downloaded from it to EPLAN products. Make sure your terms allow this use. The manufacturer's own download is the better source.
eplan-terms-local = ElektraWatt only reads the file from your disk. It never downloads or shares part data. The file and its SHA-256 are recorded on every part.
eplan-continue = Continue
eplan-report-text = { $p0 } is an EPLAN report. It is imported as a new project without drawings.
eplan-report-none = No mapping fits the columns of this file. Map the columns yourself, or import the file as a parts table.
eplan-report-devices = Import as device list
eplan-report-terminals = Import as terminal diagram
eplan-report-connections = Import as connection list
eplan-report-saved = { $p0 }, with your saved mapping
eplan-report-map = Map the columns…
eplan-report-parts = Import as parts table
eplan-map-intro = Choose what each column of { $p0 } is in the EPLAN report. The mapping is saved for the next file of this report.
eplan-map-list = Report
eplan-target-devices = Device list
eplan-target-terminals = Terminal diagram
eplan-target-connections = Connection list
plc-count-addresses = { $p0 ->
        [one] 1 channel address
       *[other] { $p0 } channel addresses
    }
