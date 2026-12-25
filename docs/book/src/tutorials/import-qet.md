# Importing a QElectroTech project

In this tutorial you bring a small QElectroTech project into ElektraWatt: a 24 V supply that feeds a lamp through a
switch. You import it, read the migration report that says what the import changed, guessed or left out, and fix the
findings that are yours to fix, until the report shows only the record of the import and what the drawing leaves out.
At the end you have a saved EW project.

## What you need

- ElektraWatt installed and started; see [Install ElektraWatt](../how-to/install.md).
- The tutorial's QElectroTech project, [lamp-circuit.qet](files/lamp-circuit.qet). Save it in a folder of your own.

The project has one folio with four elements: the supply G1, the switch S1, a lamp without a label and an earth
symbol wired to the supply's PE terminal. One conductor is missing on purpose: the lamp's return to the supply.

## Steps

1. Choose **File ▸ Import…**, pick `lamp-circuit.qet`, and name the new project's
   folder `lamp-circuit.ew`.
   The import's card says what it will make: "Create project makes a new project in the folder lamp-circuit.ew, with
   1 page, 4 devices and 3 connections." Its verdict follows: "The file was imported. 8 points are worth a look, and
   none stops you from working." Under **Worth a look** and **For your information** it lists the kinds of findings,
   each with its count. Nothing is written yet.
2. Choose **Create project**.
   EW creates the project and opens it. The folio looks as it did in QElectroTech: the frame and the title block,
   the labels S1 and G1, and the three conductors where QElectroTech drew them. The Messages pane shows the
   **Migration report**, chosen in its header beside the project's own scheme: no errors, 8 warnings and 7 infos.
3. Read the report, rule by rule. Some findings are the record of the import, and stay:
   - EW-IMP-119: QElectroTech does not say what the supply's element is, so G1 came in as a box with its pins; you say
     what it is in step 7. EW knew the switch and the lamp, and took the earth for a box too (step 8).
   - EW-IMP-103 and EW-NUM-001: the labels S1 and G1 are kept as tags of their own, because they do not follow the
     project's numbering.
   - EW-IMP-122: the lamp and the earth had no label. EW gave them the tags -1E1 and -1X1, and the page prints no
     tag for them, as QElectroTech printed none.
   - EW-IMP-117: the file uses QElectroTech's default cross-reference formula.
   - EW-IMP-006: the file's font, Sans Serif, is printed in Noto Sans.

   The others are live checks of the project, and yours to fix: EW-POT-009 says that the lamp's pin X2 and the
   supply's pin - are not connected; EW-CORE-041 says that none of the four devices has a part; and EW-MFG-023 says
   that the workshop stock has no wire for the project's wires.
4. Choose **Draw ▸ Wire** (`W`). Click the lamp's pin X2, at its bottom, then the supply's pin -, at the
   bottom of G1: the return wire is drawn. Choose **Draw ▸ Select**.
   The two EW-POT-009 warnings are gone. While you edit, the Messages pane shows the project's own scheme, drafting.
5. Click the lamp and choose **Edit ▸ Choose part…**. Type `lamp`, choose **EW-GEN-LMP-1**, and confirm with
   **Choose**.
   The lamp has its part.
6. Click the switch S1, choose **Edit ▸ Choose part…**, type `on/off` and choose **EW-GEN-SW-1**.
7. Click the supply G1. No power supply can stand there while EW takes it for a box: choose
   **Draw ▸ Connect ▸ What it is…**, also a button in its Properties, set **What it is** to "Power supply, AC to DC"
   and choose **Apply**. EW proposes the pin of each point.
   Then choose **Edit ▸ Choose part…**, type `power supply` and choose **EW-GEN-PSU-1**.
8. Click the earth and say with **Draw ▸ Connect ▸ What it is…** that it is "Earth (PE), protective: the cabinet's
   earth". Then choose **Edit ▸ Choose part…**, type `earth` and choose **EW-GEN-EST-6**.
   Every device has its part, and EW-CORE-041 is gone.
9. Click the wire from the supply to the earth. It is green-yellow (GNYE) now that EW knows the earth: set its
   **Cross-section** in Properties to `1.5`, the smallest green-yellow wire of the generic stock. Then choose
   **Project ▸ Add the generic stock**.
   The workshop stock has wires of the usual sizes and colours, and EW-MFG-023 is gone.
10. Choose **Check ▸ Check project** (`F7`).
    The Messages pane shows the migration report again, with no error. The record of the import is 1 warning
    (EW-IMP-119) and 7 infos (EW-IMP-006, EW-IMP-103 twice, EW-IMP-117, EW-IMP-122 and EW-NUM-001 twice). The 5 other
    warnings say what this small drawing leaves out: the supply's part has a mains side, L and N, and a second + and -,
    which have no wire (EW-POT-009, four times), and nothing feeds it (EW-POT-023). In a project of your own you draw
    what feeds the supply.
11. Choose **File ▸ Save** (`Ctrl+S`).
    The title bar no longer marks the project as changed.

## What you learnt

- **File ▸ Import…** says what an import will make before it writes anything, and makes a
  new EW project of its own; the QElectroTech file is not changed.
- The folios arrive as QElectroTech drew them: the wires on their paths, the texts, shapes and images, the frame
  and the title block.
- The migration report lists two kinds of finding: the import's own record (the EW-IMP rules, and the labels it kept),
  which stays as a note of what changed, and the live checks of the project, which go away when you fix them.
- In the Messages pane's header you switch between the migration report and the project's own scheme.
- [QElectroTech and EW](../explanation/qet-and-ew.md) explains how QElectroTech's elements, labels, conductors and
  folio reports become EW's functions, devices, wires and interruption points.

## Binding elements with a symbol map

EW reads what each element is from what QElectroTech says of it: a coil, a contact, a terminal, a lamp, a fuse, a switch
or a breaker comes in as one of EW's own functions and takes a part of its kind. For an element that comes in as a box,
**What it is…** in its Properties says it. A symbol map says it at the import, for a coil, a contact, a terminal or an
interruption point, and names the texts that print the tag, the number and the cross-reference, so that these follow
the project; the element keeps its drawing and its place.

The map is a table `symbol-map.csv` in the folder of the `.qet` file, one row per element:

```csv
element,function,cps,tag,number,xref
bobine3.elmt,ew.fn.coil,A1 A2,,,
con_simple.elmt,ew.fn.contact-no,13 14,,,
borne_continuite.elmt,ew.fn.terminal,1 2,,,
```

- `element`: the element's file name, a longer end of its collection path, or its UUID.
- `function`: the key of an EW coil, contact, terminal or interruption point, such as `ew.fn.coil`.
- `cps`: the function's connection points, one for each terminal of the element in its order; empty, in order.
- `tag`, `number`, `xref`: the element's text that prints the tag, a terminal's number and an interruption point's
  cross-reference: `label`, `user` (its first user text) or the name of an element information; empty, the usual
  one.

**File ▸ Import…** reads the map when it lies beside the file: the import card says so, and the migration report says
what each row bound. For a project you imported before, put the map beside the file and choose **Project ▸ Re-import
QElectroTech project…**: the re-import applies the map, and keeps what you changed since. A wrong row, such as an
unknown function, a connection point the function does not have or a row that does not fit its element, stops the
import with the line and the column at fault, and nothing is imported.
