# A first schematic page with potentials

In this tutorial you draw your first schematic page in the ElektraWatt window: a small control transformer that feeds
two cabinet lamps. You place the symbols, draw the wires, give the two potentials their names and read what EW knows
about the circuit. At the end you have a saved project whose checks show no error.

## What you need

- ElektraWatt installed and started; see [Install ElektraWatt](../how-to/install.md).
- An empty folder for the project, or a place where EW may create one.

Nothing else: choose **Empty project** in the New project dialog.

## Steps

1. Choose **File ▸ New project…** (`Ctrl+N`). Type the name `first-page.ew`, choose **Empty project** under
   **Start from** and press **Create**.
   EW creates the project and shows its one empty page, folio 1, with its frame.
2. Choose **Draw ▸ Place ▸ Symbol…** (`I`). In the symbol picker, choose **transformer-1ph** and click near the top
   left of the page. Then choose **Draw ▸ Select** to put the tool away.
   The transformer -1T1 is on the page, with its primary pins 1U1 and 2U1 at the top and its secondary pins 1U2 and
   2U2 at the bottom.
3. Choose **Draw ▸ Place ▸ Symbol…** again, choose **lamp**, and click twice, to the right of and below the
   transformer, to place two lamps side by side. Choose **Draw ▸ Select**.
   The lamps -1E1 and -1E2 are on the page, each with the pins X1 at the top and X2 at the bottom.
4. Choose **Draw ▸ Wire** (`W`). Click the transformer's pin 1U2, then the pin X1 of -1E1: the wire is
   drawn. Draw three more wires the same way: from X1 of -1E1 to X1 of -1E2, from 2U2 to X2 of -1E1, and from X2 of
   -1E1 to X2 of -1E2. Choose **Draw ▸ Select**.
   The two lamps are wired in parallel to the transformer's secondary. Each wire takes a number, such as 1.1.
5. Click the wire between the two lamps' X1 pins, then choose **Draw ▸ Connect ▸ Potential…**. Properties shows the
   potential of that wire: type the **Name** `24VAC`, choose the **Type** `L` and type the **Voltage** `24 V AC`, each
   with Enter.
   Every wire of that potential now carries the name 24VAC.
6. Click the wire between the two lamps' X2 pins, choose **Draw ▸ Connect ▸ Potential…**, and give it the name `0VAC`
   and the type `N`. A return needs no voltage.
   The circuit has its two named potentials.
7. Choose **View ▸ Panels ▸ Navigators ▸ Potentials**.
   The Potentials navigator lists 0VAC and 24VAC, each with its two wires.
8. Choose **Check ▸ Messages**.
   The Messages header shows E 0, W 0 and 7 not counted yet: seven findings wait on the page you are drawing until you
   leave it or run the checks. They are three devices without a part (EW-CORE-041: -1E1, -1E2 and -1T1), the
   transformer's two open primary pins (EW-POT-009: -1T1:1U1 and -1T1:2U1), the transformer itself, which no supply
   reaches yet (EW-POT-023), and the workshop stock, which has no wire for these wires yet (EW-MFG-023).
9. Choose **File ▸ Save** (`Ctrl+S`).
   The title bar no longer marks the project as changed, and the status bar says Saved.

## What you learnt

- **File ▸ New project…** makes a project in a folder of its own, empty or from a company standard (see
  [Start a project and use company standards](../how-to/start-a-project.md)).
- A symbol you place is a function of a device, and the device gets its tag (-1T1, -1E1) from the numbering scheme.
- Wires join connection points; the wires that touch form a potential, which you name in Properties.
- The checks run while you draw. A warning tells you what is still open; the [rule reference](../reference/rules/index.md)
  explains each rule, and `F1` on a finding opens its rule's page.
