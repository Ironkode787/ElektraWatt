# SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
# SPDX-License-Identifier: GPL-3.0-or-later

# The texts of the window in en-GB: dialogs, file prompts, confirmations and the dialogs that make a new thing. One
# message per key; `{ $p0 }`, `{ $p1 }`, ... are the arguments, always strings. The source language and the fallback
# of every other.

prompt-open-image-title = Insert an image
prompt-export-dxf-title = Export DXF: choose a folder for the set
confirm-export-dxf-replace-title = Replace the DXF set in { $p0 }?
confirm-export-dxf-replace-text = { $p0 ->
        [one] The 1 file of the earlier DXF export will be deleted, including any changes made to it since. This cannot be undone
       *[other] The { $p0 } files of the earlier DXF export will be deleted, including any changes made to them since. This cannot be undone
    }.
dialog-replace = Replace
dialog-close = Close
dialog-save = Save
dialog-save-go-on = Save and continue
dialog-discard = Discard
dialog-cancel = Cancel
dialog-go = Go
confirm-title = Save changes to { $p0 } before closing?
dialog-dont-save = Don't save
confirm-text = The project has unsaved changes.
prompt-open-title = Open a project directory
prompt-save-as-title = Choose a new, empty directory
prompt-export-title = Export PDF
prompt-pdf-name = project.pdf
dialog-apply = Apply
# $p0 the file's (or the folder's) name.
open-failed = { $p0 } could not be opened. Use Show in folder to find it.
open-address-failed = The browser could not open { $p0 }.
open-failed-no-program = { $p0 } was not opened. No program on this computer is set to open files of this type. Use Show in folder to find it and open it with another program.
dialog-save-workspace = Save layout
save-workspace-title = Save layout as
save-workspace-hint = Workspace name
confirm-journal-title = Discard unsaved changes?
confirm-journal-text = An earlier session of this project ended with unsaved changes. Discarding them deletes that work.
prompt-open-qet-title = Open a QElectroTech project
prompt-open-parts-title = Import parts
prompt-parts-filter = Parts files
dialog-draw = Draw
dialog-add = Add
dialog-plug = Plug in
add-sensors-title = Add sensors
plug-sensor-title = Plug into an input
prompt-plc-export-title = Export the PLC configuration
prompt-plc-import-title = Import a PLC exchange file
process-tag-scheme-title = Process-tag scheme
prompt-export-table-title = Export table
prompt-table-name = table.xlsx
prompt-open-table-title = Import table
dialog-waive = Waive
new-page-title = New page
new-structure-title = New structure node
new-external-title = New external reference
new-section-title = New section
dialog-create = Create
dialog-export = Export

# The picker's New terminal strip form.
new-strip-title = New terminal strip
dialog-renumber = Renumber
dialog-page-copy = Copy
confirm-purge-title = Purge unused images?
confirm-purge-text = These files will be deleted. This cannot be undone.
confirm-purge-more = and { $p0 } more
dialog-purge = Purge
save-macro-title = Save as macro
dialog-save-macro = Save to library
dialog-part-choose-title = A part for { $p0 }
dialog-part-choose-title-another = Another part for { $p0 }
dialog-part-choose-title-project = Replace { $p0 } in this project
dialog-part-add-title = Add a part to { $p0 }
dialog-part-add-button = Add

# The lane's own additions beside §9.5 (proposed): the dialogs' targets and buttons, the kind, category and
# value messages, the detail line and the favourite of a project-local part.
dialog-part-choose-button = Choose
dialog-part-replace-button = Replace
confirm-part-remove-title = Remove { $p0 } from your parts library?
confirm-part-remove-text = It will no longer be available for new projects, and this cannot be undone. Projects that use it keep their copy.
confirm-part-leave-title = Save the changes to { $p0 }?
confirm-part-leave-text = The part has unsaved changes. They are lost if you leave without saving.
confirm-set-leave-title = Save the parts of { $p0 } to My parts?
confirm-set-leave-text = The imported parts are not saved yet. If you leave without saving, the parts and the column mapping are lost.
confirm-set-leave-text-read = The imported parts are not saved yet. They are lost if you leave without saving.
box-confirm-title = Save the box of { $p0 }?
box-confirm-text = The box has unsaved changes. They are lost if you leave without saving.
dialog-stay = Stay
dialog-remove = Remove
prompt-open-keymap-title = Import keymap
prompt-save-keymap-title = Export keymap
prompt-keymap-name = keymap.toml
dialog-approve = Approve
dialog-release = Release
dialog-withdraw = Withdraw
dialog-set-author = Set author
dialog-complete-release = Complete release
dialog-discard-archive = Discard archive
dialog-not-now = Not now
prompt-export-ewz-title = Export .ewz
prompt-ewz-name = project.ewz
prompt-open-ewz-title = Open .ewz
prompt-import-title = Import a QElectroTech project, a drawing, a PDF, EPLAN data or a report, or open a project archive (.ewz)
prompt-import-filter = Projects, archives, drawings, PDFs, EPLAN files and reports
dialog-connect = Connect
prompt-open-symbol-title = Open or import a symbol
prompt-save-symbol-title = Export symbol draft
prompt-symbol-name = symbol.json
prompt-symbol-filter = Symbol files
prompt-image-filter = Images
prompt-converter-title = Choose the ODA File Converter
dialog-put-station = Put here
prompt-folder-title = Choose the folder for the new project
new-project-title = New project
new-project-name = Name
new-project-folder = Folder
new-project-browse = Browse…
new-project-made-in = The project is created in { $p0 }
new-project-job = The job
new-project-job-what = These are printed in the title block of every page and on the cover. You can change them later in Project properties.
new-project-as-job-number = Leave empty to use the job number
new-project-as-customer = Leave empty to use the customer
new-project-job-number-line = A job number must be a single line.
new-project-drawing-number-line = A drawing number must be a single line.
new-project-object-line = A name on the drawings must be a single line.
new-project-start-from = Start from
new-project-empty = Empty project
new-project-empty-what = One empty page, with the default frame, title block and settings.
new-project-other = Another project…
new-project-other-what = Start with the settings of another project. The pages are only copied if you tick the box.
new-project-for-new = used for new projects
new-project-copy-pages = { $p0 ->
        [one] Also copy its page and the devices on it
       *[other] Also copy its { $p0 } pages and the devices on them
    }
new-project-pages-note = If the box is not ticked, the project starts with one empty page.
new-project-on-pages = On the pages
new-project-wire-numbers = Wire numbers
new-project-wire-numbers-what = Show every wire's number on the pages, in the PDF and on paper. You can switch this on or off at any time under View ▸ Wire numbers.
new-project-default-name = New project
new-project-need-name = Type a name for the project.
new-project-bad-name = A name cannot contain \ / : * ? " < > | and cannot end in a point or a space.
new-project-need-folder = Choose a folder for the project with Browse….
new-project-folder-whole = Enter the full path of the folder, or choose it with Browse….
new-project-need-other = Choose the project to start from. Click Another project… again.
new-project-taken = A folder with that name already exists. Choose another name.
save-template-title = Save as company standard
save-template-ok = Save as company standard
save-template-text = The company standard contains the settings, frames and title blocks, text styles, sections and structure of this project. The pages and their devices are only included if you tick the box.
save-template-default-name = { $p0 } standard
save-template-failed = The company standard could not be written: { $p0 }
new-project-other-change = Choose another…
# New cable type… (a cable part's small form) and the cable section of a cable part.
prompt-open-font-title = Choose a font file for the Standard typeface
prompt-open-outline-title = Choose a DXF drawing of the part's front
prompt-open-document-title = Add documents
prompt-document-filter = PDF, PNG and JPEG
new-project-folder-new = This folder does not exist yet. It is created when you click Create.
new-project-folder-file = There is already a file with the name of this folder. Enter another folder, or choose one with Browse….
new-project-folder-no-drive = This computer does not have that drive. Enter a folder on another drive, or choose one with Browse….
edit-section-title = Edit section
dialog-structure-merge-title = Merge structure nodes
dialog-structure-merge-ok = Merge
dialog-structure-delete-title = Delete structure node
dialog-structure-delete-ok = Delete
dialog-structure-delete-unused = { $p0 } has no references or child nodes.
dialog-structure-delete-impact = { $p3 } ({ $p0 ->
        [one] 1 reference
       *[other] { $p0 } references
    }, { $p1 ->
        [one] 1 child node
       *[other] { $p1 } child nodes
    }, { $p2 ->
        [one] 1 panel layout
       *[other] { $p2 } panel layouts
    })
dialog-structure-move-layout-title = Move panel layout
dialog-structure-move-layout-ok = Move
form-field-new-title = New custom field
dialog-create-field = Create field
form-field-name = Name
form-field-for = One value for
form-field-value = Current value

## Output ▸ Workshop ▸ Rework list… (doc 13 §3.5)

rework-title = Rework list
rework-compare-with = Compare with
rework-archive-file = Archive file…
rework-against = the current project compared with the archive of { $p0 }
rework-release = { $p0 }, released { $p1 }
rework-export = Export…
rework-step-nothing = nothing
rework-nothing = There is no rework. The compared items are the same as in the archive.
rework-because-line = Reason: { $p0 }
rework-count-make-holes = { $p0 ->
        [one] holes to make for 1 item
       *[other] holes to make for { $p0 } items
    }
rework-count-mount = { $p0 ->
        [one] 1 rail or duct to mount
       *[other] { $p0 } rails or ducts to mount
    }
rework-count-move = { $p0 ->
        [one] 1 rail or duct to move
       *[other] { $p0 } rails or ducts to move
    }
rework-count-slide = { $p0 ->
        [one] devices to slide on 1 rail
       *[other] devices to slide on { $p0 } rails
    }
rework-count-take-out = { $p0 ->
        [one] 1 rail or duct to take out
       *[other] { $p0 } rails or ducts to take out
    }
rework-count-replace-carrier = { $p0 ->
        [one] 1 rail or duct to replace
       *[other] { $p0 } rails or ducts to replace
    }
rework-count-close-hole = { $p0 ->
        [one] 1 hole to close
       *[other] { $p0 } holes to close
    }
rework-count-check-setting = { $p0 ->
        [one] 1 setting to check
       *[other] { $p0 } settings to check
    }
rework-count-remove-device = { $p0 ->
        [one] 1 device to remove
       *[other] { $p0 } devices to remove
    }
rework-count-remove-terminal = { $p0 ->
        [one] 1 terminal to remove
       *[other] { $p0 } terminals to remove
    }
rework-count-remove-cable = { $p0 ->
        [one] 1 cable to remove
       *[other] { $p0 } cables to remove
    }
rework-count-remark = { $p0 ->
        [one] 1 marker to re-mark
       *[other] { $p0 } markers to re-mark
    }
rework-count-relabel = { $p0 ->
        [one] 1 label to renew
       *[other] { $p0 } labels to renew
    }
rework-count-other-labels = { $p0 ->
        [one] 1 marker or label for the items above (from Labels for these changes…)
       *[other] { $p0 } markers and labels for the items above (from Labels for these changes…)
    }
rework-count-mount-device = { $p0 ->
        [one] 1 device to mount
       *[other] { $p0 } devices to mount
    }
rework-count-add-terminal = { $p0 ->
        [one] 1 terminal to add
       *[other] { $p0 } terminals to add
    }
rework-count-add-cable = { $p0 ->
        [one] 1 cable to add
       *[other] { $p0 } cables to add
    }
rework-count-pull = { $p0 ->
        [one] 1 wire to pull
       *[other] { $p0 } wires to pull
    }
rework-count-replace = { $p0 ->
        [one] 1 wire to replace
       *[other] { $p0 } wires to replace
    }
rework-count-move-end = { $p0 ->
        [one] 1 end to move
       *[other] { $p0 } ends to move
    }
rework-count-reconnect = { $p0 ->
        [one] 1 end to take off and connect again
       *[other] { $p0 } ends to take off and connect again
    }
rework-count-remake-end = { $p0 ->
        [one] 1 end to re-make
       *[other] { $p0 } ends to re-make
    }
rework-count-check-length = { $p0 ->
        [one] 1 length to check
       *[other] { $p0 } lengths to check
    }
rework-count-add = { $p0 ->
        [one] 1 wire to add
       *[other] { $p0 } wires to add
    }
rework-count-replace-device = { $p0 ->
        [one] 1 device to replace
       *[other] { $p0 } devices to replace
    }
rework-count-replace-terminal = { $p0 ->
        [one] 1 terminal to replace
       *[other] { $p0 } terminals to replace
    }
rework-count-replace-cable = { $p0 ->
        [one] 1 cable to replace
       *[other] { $p0 } cables to replace
    }
rework-count-change-parts = { $p0 ->
        [one] 1 device whose parts change
       *[other] { $p0 } devices whose parts change
    }
rework-count-pull-tube = { $p0 ->
        [one] 1 tube to pull
       *[other] { $p0 } tubes to pull
    }
rework-count-replace-tube = { $p0 ->
        [one] 1 tube to replace
       *[other] { $p0 } tubes to replace
    }
rework-count-add-tube = { $p0 ->
        [one] 1 tube to add
       *[other] { $p0 } tubes to add
    }
rework-count-move-device = { $p0 ->
        [one] 1 device to move
       *[other] { $p0 } devices to move
    }
rework-count-move-terminal = { $p0 ->
        [one] 1 terminal to move
       *[other] { $p0 } terminals to move
    }
rework-count-unplug = { $p0 ->
        [one] 1 plug to pull out
       *[other] { $p0 } plugs to pull out
    }
rework-count-pull-bus = { $p0 ->
        [one] 1 bus cable to pull
       *[other] { $p0 } bus cables to pull
    }
rework-count-change-core = { $p0 ->
        [one] 1 wire to put on another core
       *[other] { $p0 } wires to put on another core
    }
rework-count-move-plug = { $p0 ->
        [one] 1 plug to move
       *[other] { $p0 } plugs to move
    }
rework-count-add-bus = { $p0 ->
        [one] 1 bus cable to add
       *[other] { $p0 } bus cables to add
    }
rework-count-plug-in = { $p0 ->
        [one] 1 plug to put in
       *[other] { $p0 } plugs to put in
    }
rework-labels = Labels for these changes…

## Output ▸ Workshop ▸ Labels… (doc 13 §5.4)

labels-title = Labels
labels-which = Labels
labels-all = Every label
labels-since = Changed since { $p0 }
labels-archive = Changed since the archive { $p0 }
labels-no-release = Changed since a release: the project has no released revision yet
labels-since-unavailable = Changed since a release: { $p0 }
labels-profile = Label file
labels-change = Change…
labels-set = Label set
labels-marker-part = Marker part
labels-count = Labels
labels-prints = { $p0 } prints:
labels-misfits = { $p0 ->
        [one] 1 label does not fit its marker part
       *[other] { $p0 } labels do not fit their marker part
    }
labels-export = Export…
labels-show = Show
labels-hide = Hide
labels-profile-title = Label file
labels-generic = Generic columns
## Output ▸ Workshop ▸ Package… (doc 13-package §8.5)

package-title = Package for the workshop
package-text = One file for the shop: the drawings, the workshop lists, the label files and the drawings for drilling.
package-text-rework = One file for the shop: the drawings, the workshop lists, the label files, the drawings for drilling and the rework list since the release.
package-goes-in = Contents
package-before = Before it goes to the workshop
package-ready = Ready. There are no open items.
package-stood = { $p0 ->
        [one] 1 open item: { $p1 }.
       *[other] { $p0 } open items: { $p1 }.
    }
package-stood-errors = { $p0 ->
        [one] 1 stops a release
       *[other] { $p0 } stop a release
    }
package-stood-warnings = { $p0 ->
        [one] 1 is a warning
       *[other] { $p0 } are warnings
    }
package-stood-infos = { $p0 ->
        [one] 1 is an info
       *[other] { $p0 } are infos
    }
package-stood-alone = { $p0 ->
        [one] Check project does not show 1 of them
       *[other] Check project does not show { $p0 } of them
    }.
package-stood-raised = { $p0 ->
        [one] Check project shows 1 of them as less serious
       *[other] Check project shows { $p0 } of them as less serious
    }.
package-check-note = The same check runs at the release. An error stops a release package. Warnings and infos are only shown.
package-stops = stops a release
package-not-in-project = not in Check project
package-less-in-project = less serious in Check project
package-revision = Revision
package-chip-draft = Draft
package-chip-released = Released
package-revision-open = { $p0 } is open, not released.
package-revision-none = The project has no revision.
package-revision-released = { $p0 }, released on { $p1 }.
package-revision-released-undated = { $p0 }, released without a release date.
package-revision-draft-note = The package is a draft. “{ $p0 }” is printed on every page of the drawings and is also in the manifest and Contents.
package-revision-released-note = This is the package of the release. The pages have no draft mark, and a second package of { $p0 } is the same file.
package-mark-none = Draft: no revision
package-personal = Personal data
package-personal-check = Without personal data
package-personal-note = Leaves out the name and address of { $p0 }, which are marked as personal data. Companies are kept.
package-personal-none = No party of this project is marked as personal data (Project properties ▸ Parties)
package-file = File
package-choose = Choose…
package-change = Change…
package-workshop-stock = Workshop stock…
package-show = Show
package-hide = Hide
package-open-messages = Open Messages
package-write-draft = Write draft package
package-write = Write package
package-replace = Replace
package-exists = { $p0 } exists. Replace it?
package-refused = { $p0 ->
        [one] { $p1 } is released, but there is now 1 error. Correct it, which opens a new revision, and write a draft package of that revision.
       *[other] { $p1 } is released, but there are now { $p0 } errors. Correct them, which opens a new revision, and write a draft package of that revision.
    }
propose-fittings-title = Propose fittings
propose-fittings-sentence = { $p0 ->
        [one] 1 tube end gets a fitting
       *[other] { $p0 } tube ends get a fitting
    }: { $p1 }.
propose-fittings-group = { $p0 } × { $p1 } for { $p2 } mm
propose-fittings-plugs = { $p0 ->
        [one] 1 closed port gets a plug
       *[other] { $p0 } closed ports get a plug
    }: { $p1 }.
propose-fittings-plug-thread = { $p0 } × plug for port thread { $p1 }
propose-fittings-plug-push-in = { $p0 } × plug for a { $p1 } mm push-in port
propose-fittings-plug-other = { $p0 } × plug for { $p1 }
propose-fittings-marked = Only the { $p0 } marked tubes are included. Clear the marks to include every tube and every closed port.
propose-fittings-none = Every tube end has a fitting or fits directly in the port, and every closed port has a plug.
propose-fittings-none-open = No tube end gets a fitting.
propose-fittings-not-proposed = Not proposed
propose-fittings-no-thread = { $p1 }: { $p0 ->
        [one] the part has no thread for this port. Enter one in Parts.
       *[other] the parts have no thread for these ports. Enter one in Parts.
    }
propose-fittings-no-part = { $p1 }: { $p0 ->
        [one] the device has no part. Use Edit ▸ Choose part… to choose one.
       *[other] the devices have no part. Use Edit ▸ Choose part… to choose one.
    }
propose-fittings-no-size = { $p1 }: { $p0 ->
        [one] the tube has no size. Choose a tube part in the Tube table.
       *[other] the tubes have no size. Choose a tube part in the Tube table.
    }
propose-fittings-screws-in = { $p1 }: { $p0 ->
        [one] it screws directly into a port. Draw it on that port, or choose a fitting in the Tube table.
       *[other] they screw directly into a port. Draw each on its port, or choose the fittings in the Tube table.
    }
propose-fittings-tee-no-size = { $p1 }: { $p0 ->
        [one] this tube has no size, so the tee gets no fitting. Choose a tube part in the Tube table.
       *[other] these tubes have no size, so the tees get no fitting. Choose a tube part in the Tube table.
    }
propose-fittings-plug-no-size = { $p1 }: { $p0 ->
        [one] the part has no thread or push-in size for this closed port. Enter one in Parts.
       *[other] the parts have no thread or push-in size for these closed ports. Enter one in Parts.
    }
propose-fittings-no-fit = no fitting part fits. Create one in Parts.
propose-fittings-no-plug = no plug part fits. Create one in Parts.
propose-fittings-push-in = push-in { $p0 } mm
propose-fittings-plug = plug
propose-fittings-port = Port
propose-fittings-tube = Tube or plug
propose-fittings-ends = Number
propose-fittings-fitting = Fitting
fitting-offer = { $p0 } · { $p1 } · { $p2 } for { $p3 } mm
fitting-form-straight = straight
fitting-offer-tee = { $p0 } · for { $p1 }
fitting-internal = internal { $p0 }
propose-fittings-external = external { $p0 }
propose-fittings-tee = tee
propose-fittings-tees = { $p0 ->
        [one] 1 tee gets a fitting
       *[other] { $p0 } tees get a fitting
    }: { $p1 }.
fitting-form-elbow = elbow
