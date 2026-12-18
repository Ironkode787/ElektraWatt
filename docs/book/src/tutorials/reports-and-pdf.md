# Reports and PDF

In this tutorial you work on a copy of the sample project, a complete control-cabinet project. You read its report
pages, add two more, write the whole project as one PDF and look through the print preview. Report pages are not
drawn: EW generates them from the schematic, so they follow every change.

## What you need

- ElektraWatt installed and started; see [Install ElektraWatt](../how-to/install.md).

## Steps

1. Choose **Help ▸ Tutorials ▸ Reports and PDF**. This tutorial's page of the guide opens at once, and EW makes a
   fresh copy of the sample project in a new folder under `Tutorials` in your projects folder (`Documents`,
   `ElektraWatt`); a toast says so, and **Show in folder** shows it. With a project open, the copy opens in a second
   window and your project stays open; without one it opens here, and the banner says "A fresh copy of the sample
   project was made for the tutorials."
2. Read the report pages in the Pages navigator, in section 9 (folios 900 to 999). They are marked generated: the
   parts list (Partlist, 901 and 901.1), the legend of the panel layout 902 (902.1 and 902.2), the terminal
   diagrams of the three terminal strips (903), the cable
   overview and diagrams (906), the wire list, the PLC overview, the potential overview, the device tag overview,
   the revision overview, the workshop lists (the assembly lists 912, the cut list 913 and the consumables 914) and
   the order list (915). Click one, such as 903, to see it.
3. Choose **Output ▸ Report block…** (on the Page or the Output tab: **Report**). In the form, choose the report **Parts list**,
   type the first folio `916`, the first free one after the order list, type the title `Parts list`, and choose
   **Create**.
   The toast says "Added the report block Parts list from folio 916". The Pages navigator lists the new pages 916 to
   916.2: the parts list device by device, where the Partlist on 901 sums the parts up.
4. Choose **Output ▸ Report block…** again, choose **Terminal overview**, the first folio `917` and the title
   `Terminal overview`, and choose **Create**.
   The page 917 lists every terminal strip of the project on one page.
5. Choose **Output ▸ Export PDF…** (`Ctrl+Shift+E`). The dialog asks which pages; keep **All** and choose
   **Export…**, then save the file as `reports.pdf`.
   When the export is done, the toast says "Exported reports.pdf: 11 drawing pages, 3 section divider pages and 58
   report pages", with the file's size. Open the file
   from the toast to see it: one PDF/A-2b file with every page, its outline and its cross-reference links.
6. Choose **Output ▸ Print…** (`Ctrl+P`).
   The Print dialog shows the range, the paper and a preview of the first page: "1 of 72". Step to the next page in
   the preview to see page 2. Choose **Cancel** to close the dialog without printing.
7. Choose **File ▸ Save** (`Ctrl+S`).
   The title bar no longer marks the project as changed.

## What you learnt

- A report block generates report pages from the project: a parts list, terminal diagrams, a cable list and more.
  **Output ▸ Report block…** (the Output tab's **Report**) adds one, from the first folio you give: every list, a
  tube list or a PLC card list too, is made this way, and **Page ▸ New page…** offers the same lists among its page
  types. Without a title of your
  own, its pages take the report's name ("916 Tube list"). A block with nothing to list yet shows its page in
  **Pages**, marked *not printed*, with a sentence that says what fills it, such as a valve terminal for the
  valve-terminal configuration; it prints once it has rows. To remove a block, right-click one of its pages in
  **Pages** and choose **Delete report block**.
- Report pages follow the drawing: change a device, a terminal or a cable, and its report pages change with it.
- Wire colour and standard wire size tables come directly from the project's **Colour profile** and **Size profile**.
  A project made from a company standard of this version with a profile has them on page 3, after the table of
  contents. In another project, choose **Output ▸ Lists ▸ Wire colours and sizes…** (or right-click the cover page
  and choose **Wire colours and sizes…**) to place the tables on the cover page or on a dedicated report page (see
  [Wire colour and size standard tables](../how-to/start-a-project.md#wire-colour-and-size-standard-tables)).
- **Output ▸ Export PDF…** writes the pages you choose (every page by default) into one PDF; **Output ▸ Print…**
  shows each page before it prints.
- [A terminal strip and a cable](terminal-strip-and-cable.md) shows where the terminal diagrams and the cable list
  take their rows from.
