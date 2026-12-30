# Start a project and use company standards

This guide shows how to start a new project, what a company standard is and what it brings to a project, and how to make a
company standard, change it and stop using it. The words in **bold** are the words of the window.

## Start a new project

1. On the start page press **New project…**, or press `Ctrl+N` (**File ▸ New project…**). The **New project** dialog
   opens.
2. Say what the job is. Each answer prints in its own cell of the drawings:
   - **Name** names the project's folder and the window, and is the name on the drawings: the cover prints it large,
     and the title block in its Object cell. Under it, **Folder** is where the project's folder is made; **Browse…**
     chooses another one. A folder typed without its whole path, such as `Pumps`, is a folder in your projects folder.
     The line under the folder says where the project will be. A folder that is not there yet is made with the
     project.

   Under **The job**, every field may stay empty:
   - **Job number** prints in the title block's Project cell and under Project Reference on the cover;
   - **Drawing number** prints in the title block's Drawing cell; until you type one it is the job number, shown in
     grey;
   - **Customer** prints on the cover under Company / Customer;
   - **End user** prints in the title block and on the cover; until you type one it is the customer, shown in grey.

   A field you leave empty keeps what the company standard holds. A job number or drawing number is one line.
   **Project properties** changes them later, in rows of the same names.
3. Under **Start from**, choose what the project starts with. Each line says in words what it brings:
   - **Empty project**: one empty page, with the program's frame and title block and its settings.
   - Each of your company standards, with its frame and title block, its check level, its text styles and its sections. The
     company standard you use for new projects is marked **used for new projects** and is chosen when the dialog opens.
   - **Another project…**: choose an earlier project to start like it, for example a standard cabinet.
4. A company standard or a project that has pages shows the box **Also copy its pages and the devices on them**. It is off:
   without it the new project starts with one empty page and none of the old pages or devices. Tick it only when you
   want those pages, for example to start from a standard cabinet.
5. Press **Create**. The project is made and opens. While something is missing or wrong (no name, a file where the
   folder would go, a drive that is not there, a project of that name there already) the line over **Create** says
   what; when the folder is to be made, the line says so.

Nothing comes into the new project that the dialog did not name.

## What a company standard is

A company standard is a project folder that says how new projects start. It holds:

- the frame and title block, and your company's name and logo in it;
- the check level (see [The check level](#the-check-level));
- the text styles, the wire colours and sizes, the numbering and the cross-reference style;
- the sections and the structure your drawings always have, and the lists and overviews on their own pages;
- the first revision label.

A section's divider page prints once the section holds a page that prints, so a section you have not drawn in yet
adds no page to the print; the Pages list shows its divider as **not printed**.

A company standard can hold pages and devices too, but a new project takes them only when you tick **Also copy its pages and
the devices on them**. A project made from a company standard keeps what it started with: changing the company standard later changes
only the projects you make after that.

## Your company standards

**Company standards…** on the start page, and in the Project tab under **Company standards**, lists your company standards under **New
projects start from**: the list is the choice of what the New project dialog chooses first. Each row shows the
company standard's name and what it holds; its folder is in the row's tooltip. Click a row to make new projects start from
that company standard; the last row, **No company standard**, makes them start with the program's own frame, title block and
settings. The line under the list says what changed. Each row has:

- **Edit**, which closes the dialog and opens the company standard to change it (see [Change a company standard](#change-a-company standard)).
- **More**, a menu of **Rename**, **Show in folder** and **Remove from the list**. **Rename** changes the name the list
  shows and New project offers: type the name and press **Save name** or `Enter`. The folder keeps its own name. A
  name another company standard has is refused. **Show in folder** shows the folder the company standard is in. **Remove from the
  list** takes it out of the list; its folder stays on the disk, and **Add from a folder…** brings it back.

Under the list, **New company standard…** makes a company standard for your company's drawings with the wizard, and **Add from a
folder…** takes a company standard somebody gave you (any project folder). With no company standard yet, the dialog says what a
company standard is and offers **New company standard…**.

## Set up your company standard

**New company standard…** opens the wizard. Its steps stand in a list at the left: the company, the frame and title block,
the colour profile, the wire cross-sections, identifiers and numbering, structure and sections, revisions, languages
and formats, reports and checks, and a review. Each step says what it is, and under its fields its **Result** shows
what your choices make, such as the name of the third contactor on page 102, and where you can change it later. The
**Example** in the rest of the window shows a cover page, the wire colour and size table or a schematic page with
your choices, large enough to read the title block; the colour and size steps turn it to the table. The logo of the first step is a file: **Browse…** beside it chooses an SVG, PNG or JPEG file. Under the notice, **Text height (mm)** sets the notice's size in the title block (the **Title block notice** style in **Text styles…** changes it later): when a notice does not fit its cell, or the cell makes it smaller than asked, a line under the field says so. In the **Revisions** step, the first revision label can be a word such as "Draft" beside a numbered label such as "V1.0". Your choices are kept until you finish: **Close** asks first, and keeps them unless you
choose **Close and discard my answers**; **New company standard…** then opens the wizard where you left off.

A new company standard's texts print readably: no style is lower than 1.2 mm. Their heights and typefaces are on
**Text styles…** in the company standard (see [Text styles](#text-styles)).

The last step names the company standard and lists your choices. **Name** is its name in the list and the name of its
folder: it starts as your company's name, with a number after it when a folder of that name is taken; type another
if you like. A name a folder cannot have, or one another company standard has, is refused under the field. **Folder** is where
the company standard's folder is made, at first your company standards folder (`Company standards` in your projects folder); **Browse…**
chooses another, and the line under it says where the company standard will be. Under them the choices stand by step, each
with **Change**, which goes back to that step. **New projects start from this company standard** is ticked: the New project
dialog then chooses this company standard first. Untick it to keep the company standard in the list without using it yet. **Create
the company standard** writes it, the check level included.

## Make a company standard of a project

When a project is set up the way you like, **Save as company standard…** (Project tab, **Company standards**) makes the next projects
start like it:

1. Type the company standard's **Name** and the **Folder** it is made in.
2. **Also keep its pages and their devices** is off: the company standard takes the project's settings, frames and title
   blocks, text styles, sections and structure, and no pages. Tick it to take the pages too.
3. **Use for new projects** is ticked: the New project dialog then chooses this company standard first.
4. Press **Save as company standard**. The company standard is in your list.

## Change a company standard

Press **Edit** beside the company standard in **Company standards…**, or in the card **New projects start from** on the start page.
The company standard opens like a project, with a band across the
window: "You are editing the company standard …. Projects created from it later start with these settings." The title
bar says **Company standard**. Change what you want and save; **Close the company standard** on the band closes it. A
company standard does not appear among the recent projects.

## Stop using a company standard

In **Company standards…** choose **No company standard**: new projects start with the program's own frame, title block and settings
unless you choose a company standard in the New project dialog. **Remove from the list** in a row's **More** also takes it out
of the list; the folder stays on the disk.

## Wire colour and size standard tables

When you choose a **Colour profile** and a **Size profile** (in the **New company standard** wizard, or later in
**Project ▸ Setup ▸ Project properties** under **Colour profile** and **Size profile**), EW builds the project's
standard wire tables directly from those profiles so you never type the rows by hand:

- **Wire colours**: voltage class, function, potential type and colour name/code, with the profile's
  standards line beneath it.
- **Wire sizes**: the default cross-sections (in mm²) for **control** and **mains** circuits, with the
  standard note below them.

A company standard the wizard makes from this version on, with a colour or size profile, gives its new projects the
tables on a page of their own, page 3, after the table of contents (the reports step of the wizard lists it); a
standard made with an earlier version, and a project made from one, have no such page until you add it. **Output ▸
Lists ▸ Wire colours and sizes…** shows the tables. A project without them asks where to place them:

- **On the cover page**: choose **Cover page** and press **Create**; EW draws the three formatted tables and note on
  the front page.
- **On a dedicated report page**: choose **Separate report page**, enter the starting folio number, and press
  **Create** so the colour and size rows appear on their own generated report page (or export the rows from the command
  line with `ew export report --kind profile_tables`).

Because the block reads the project's **Colour profile** and **Size profile**, any change to either profile updates
the printed tables automatically. A project with neither profile says so when you press the button, with **Project
properties**, where the profiles are set. Opening a project never adds the tables by itself.

## Text styles

Every text on a drawing prints in a text style: device tags in **Device tag**, wire numbers in **Wire marker**, the
number beside a terminal in **Terminal number**, and so on. **Text styles…** (Project tab, under **Setup**) lists the
project's styles under what they print: Devices, Wires and cables, Terminals, Page, and Cover and sections. Each line
says where the style prints and has:

- **Typeface**: Standard (Noto Sans), Narrow (Noto Sans Condensed), Mono (Noto Sans Mono, every character equally
  wide) or Technical drawing (Routed Gothic, the single-stroke lettering of technical drawings). The typefaces are
  part of the program, so a drawing looks the same on every computer; the fonts installed on your computer are not
  offered. Technical drawing has no bold: with it, **B** is off and the style prints regular.
- **Height**: the height of a capital letter on paper, in millimetres, as drawing standards give a text's size. Type a
  value, or choose one of the standard heights 1.8, 2.5, 3.5, 5 and 7 mm beside it. A height under 1.2 mm is allowed,
  and the line says that it is too small to read on paper; Check project then warns about it too.
- **B**: bold.
- A sample in the style, in proportion to the others, and **Reset**, which brings the style back to what a new
  project has.

Above the styles, **Standard typeface** says what prints the Standard typeface. **Choose a font file…** takes a
TrueType or OpenType file (`.ttf`, `.otf`, at most 2.5 MiB) into the project, and every text in the Standard typeface
then prints in it: on screen, in the PDF and the print, and as the font the DXF names. Use it to match a drawing set
printed in another typeface, such as Liberation Sans. The project carries the whole file, so give the project only to
those the font's licence allows; a font whose licence forbids embedding it in a document is refused. **Use Noto Sans**
takes it back.

A change shows on the open page at once and is one step of **Undo**. **Standard sizes** gives every style the height a
new project has and keeps typefaces and bold; **Reset all** brings back every style. A new project, and every company standard
the wizard makes, starts readable; the styles are the project's, and a company standard carries its own to the projects made
from it.

The warning "Wire annotation prints 0.94 mm high, too small to read on paper" opens **Text styles** at that style when you
open it in Messages (double-click, or Enter); **Set to 1.2 mm** on the message mends it in one step.

A free text has its own **Style** in its Properties, chosen by name, and its own **Height** for that one text. The
Properties of a text or a device also say which style it prints in, with **Change styles…** beside it.

## The check level

Before drawings go out, the program checks them. The check level says how strict that check is:

- **Pre-delivery**: what must be right before drawings go out, such as an interruption point without its partner on
  another page. A few tidiness checks are left out, such as a structure code with a separator in it.
- **Full**: every check, the tidiness checks too.

While you draw, the Messages panel shows every check whatever the level. A project made with an earlier version may
have the level **Drafting**: it keeps working and checks as **Full** does, and **Check level…** shows it as Full.

The wizard's step **Reports and checks** sets it for a company standard, and **Create the company standard** writes it. In a project
(or an open company standard), **Check level…** in the Project tab under **Setup** changes it. Only a person sets the check
level, in the window: a script or the command line cannot.
