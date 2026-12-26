# Dialogs

A dialog asks for a decision or a few values and closes when you answer. `F1` in an open dialog opens
its section, here or in [Use the application window](../../how-to/application-window.md), which describes these
dialogs:

- About ElektraWatt and the third-party notices: [About](../../how-to/application-window.md#about);
- the keyboard shortcuts: [Keyboard shortcuts](../../how-to/application-window.md#keyboard-shortcuts);
- Save, Discard or Cancel before a change would be lost, and the recovery of unsaved changes:
  [Unsaved changes and recovery](../../how-to/application-window.md#unsaved-changes-and-recovery);
- New project, Company standards, Save as company standard and Check level:
  [Start a project and use company standards](../../how-to/start-a-project.md);
- the name of a saved layout: [Workspaces](../../how-to/application-window.md#workspaces);
- the QElectroTech import: [Import a QElectroTech project](../../how-to/application-window.md#import-a-qelectrotech-project).

The keys of a dialog's buttons are on the [keymap](../keymaps.md) page.

## Go to page or cell

Opens a page by its folio, or a cell of a page by its folio and grid reference, such as 102-B4. Open it with Page ▸
Go ▸ Go to page or cell….

## Form dialogs

The fields of an action that needs values before it runs, such as Page ▸ New page…, Project ▸ Setup ▸ Structure
node… and Project ▸ Setup ▸ External reference…. The primary button runs the action with the values; Cancel
changes nothing.

Page ▸ Title block fields…, also a link under the page's name in Properties, lists every field the page's title
block prints from the project's data, in the title block's order: the page's title and description, the project
reference, the drawing and object IDs, the dates, the parties' names and the revision. Apply writes each changed
field where its value comes from in one undo step: the description to the page when the page overrides it, else to
the project; a revision label typed in a project without a revision makes that revision. Author and Checked are
the names of the parties the current revision names as its author and its checker: the form edits those names. An
open revision without an author takes the name typed as its author's (Set revision author's step); Checked has a
field only once the revision names its checker, who is set when it is approved, and the form says so. A text the
title block's form holds itself (the fixed texts of an imported QElectroTech template) is not a field, and the form
says so under its fields. The fields of the project's own that the title block prints stand by their names, the
page's first; the line under each says whether it has one value for the project or one for each page.

Project ▸ New field of your own…, also the last row of Project properties ▸ Fields of your own, makes a value the
title block prints that the program does not know, such as an order number: its name, whether it has one value for
the whole project or one for each page, and its value now. Project properties then hold each field of the whole
project with its value, Page properties each field of each page; a field's row menu has Rename… and Remove, which is
refused while a title block prints the field, naming the pages.

## Revisions

The revision dialogs of **Check ▸ Revision**, the Check tab's Revision group (the app menu's Check ▸ Revision holds
them too). A revision is one issue of the drawing set. **Set revision author…**
names who drew it, **Approve revision…** is the checker's sign-off of the saved project, and **Release revision…**
issues it: the release gate first runs the checks of the project's check level on the saved project and lists what
blocks the release. Where the project has unsaved changes, Approve and Release offer **Save and go on**, which
saves it (after the upgrade question of a project of an older version) and opens the dialog again; where the revision
has no author, Approve offers **Set revision author…**. **Withdraw revision…** takes a released revision back, with a reason. **Settle the incomplete
release…** completes or discards a release that stopped half way.

## Purge unused images

Lists the image files that no page uses any more and deletes them on Purge. Undo does not bring them back. Open it
with Project ▸ Purge unused images….

## Choose part

The part selection: search the library, filter the results and choose the part for the selected devices. Open it with
Edit ▸ Choose part…. See [Choose parts](../../how-to/choose-parts.md).

## Print

The print options beside a preview of the print set; Print… hands the set to the printer, Open in PDF viewer opens it
there. Open it with Output ▸ Print…. See [Reports and PDF](../../tutorials/reports-and-pdf.md).

## Changes on disk

The project changed on disk while you have unsaved edits to the same fields: each colliding field with its base, your
value and the value on disk. Choose a side per field and Apply, take all of one side, or decide later. It opens by
itself; File ▸ Check for changes on disk looks again.

## Upgrade the format

The first save of a project in an older format: Upgrade and save writes a backup beside the project, then saves in the
current format; Cancel saves nothing. It opens by itself. See [Upgrade a project](../../how-to/upgrade-a-project.md).

## Re-import a matched file

A QElectroTech file that matches an earlier import of this project by its items: Re-import compares it with that
import; Cancel stops. Open it with Project ▸ Re-import QElectroTech project….

## Re-import QElectroTech project

The re-import card: the records the source added, changed, changed on both sides and removed, in words. Apply takes
them over as one undo step; Cancel changes nothing. The migration report then lists what needs a decision.

## Open .ewz

An `.ewz` archive of a project: Extract and open unpacks it into a new folder beside it, Open read-only opens it
without unpacking. Open it with File ▸ Import…, which takes a QElectroTech project as well.

## Import a drawing

A DXF or DWG drawing, or a PDF, chosen with File ▸ Import…. Add as page makes the drawing a new graphic page after
the last page. Place under page puts it under the shown page as a locked underlay to redraw over: no check, report
or export reads it, unless an export prints underlays. An underlay is kept outside the project unless you choose
Place and embed; a customer's drawing may be confidential. A drawing that names no unit is read in millimetres. What
the import left out (a layer that is off or frozen, a type it does not read) or assumed stands in the migration report,
on which Messages then opens. A
DWG is read through the ODA File Converter, which ElektraWatt does not include: install it, and choose its program
when the import asks for it.

## Import EPLAN data

An EPLAN part package (`.edz`), a parts XML (`.xml`) or a report spreadsheet (`.xlsx`, `.csv`), chosen with File ▸
Import…. Before the first EDZ of a session a notice says that the EPLAN Data Portal's terms restrict its data to EPLAN
products; ElektraWatt reads the file from your disk only, and records the file and its SHA-256 on every part.

A file of parts goes on to Parts after the notice: its parts stand in the list as a set, and Save writes them into My
parts, as a new version where a part was there already. Where the open project has copies of the file's parts (matched
by maker and part number), a line over the set says how many and how many would change; **Update them…** shows the
changed fields and the devices that use the copies before anything changes, and one undo step reverts it. A part the
project does not have is never added to it ([Make your own parts](../../how-to/own-parts.md#bring-parts-in-from-a-file)).

For a report, the dialog offers the mappings that fit the file's column headers: your saved one, and the shipped German
and English ones for a device list, a terminal diagram and a connection list. The result is a new project without
drawings, which opens with what the import found in the Messages pane. A file that no mapping fits is mapped column by column (Map the columns…: the kind of report and what each column is; Import saves the mapping, which the next file of the report is offered first), or read in Parts as a parts table.

## Set up merge driver

Sets up the repository's git configuration so that git merges the project's files record by record. It asks first
and writes nothing on Cancel. Open it with Project ▸ Set up merge driver.

## PLC import

**PLC ▸ Import from PLC software…** asks for an AutomationML file or a TIA Portal "PLC Tags" workbook and shows what it
would change in the project's configuration project, by tab: **Changed** (each field with the project's and the
file's value and what the import makes of it: applied, rejected because the project owns it or the file leaves it
out, kept because the project changed it, or pending), **Conflicts** (both sides changed the field: keep the project's
value or take the file's; a comment without a language never replaces one with languages, nor the other way round),
**Removed** (what the file no longer holds) and **Parking** (the file's objects that match nothing in the project, or
more than one; a module or station can be created unplaced). Nothing changes until **Apply**, which makes the import
one step of Undo. **PLC ▸ Export to PLC software…** is a form: the format (AutomationML AR APC 1.4.0 or 1.2.0, the TIA
tag workbook, PLCopen XML for CODESYS), the stations (their tags; empty: all) and the document date (empty: the
project's); it then asks for the file, writes it whole or not at all, and says what the file holds. An AutomationML
file or a tag workbook is recorded as the base of the next import, for what it carries; a PLCopen list never comes
back and is not recorded. The file holds no personal data.
