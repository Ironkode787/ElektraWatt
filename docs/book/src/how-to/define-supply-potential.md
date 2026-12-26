# Give a potential its name, type and voltage

This guide gives a potential its name, its type and its voltage in the application window, so that its wires take the
colours of the project's profile and the reports print its name. A potential that you have only drawn is known by its
connection points and prints a name made from them until you give it one.

## What you need

- A project open for writing, with a schematic page shown.
- A wire, a junction or a terminal on the potential, or its row in the **Potentials** navigator.

## Steps

1. Show the potential in **Properties** in one of these ways:
   - right-click a wire, a junction, a terminal, a pin or an interruption point and choose **Potential…**;
   - select one of them and choose **Draw ▸ Connect ▸ Potential…**;
   - click its row in the **Potentials** navigator;
   - press `Ctrl+K`, type `potential`, `supply` or `voltage`, and press Enter.

   The page marks every wire of the potential, and Properties shows its **Name**, **Type**, **Voltage**, **Fed from**
   and **Protected by**.
2. Type the **Name** (`24VDC-1`) and press Enter.
3. Choose the **Type** from its list: `L+`, `L-`, `L1`, `N`, `PE` and so on. A type typed first names the potential where
   it has no name yet: `N` or `L1` by its word, and `L+` by its voltage where that is known (`24V`).
4. Type the **Voltage** as the pages print it: `24 V DC` or `230 V AC`. The field shows an example. The voltage of L1,
   L2 and L3 is the one between the phases, such as `400 V AC`.

Each field is one undo step. When a change gives wires another colour or size, a message says how many, with **Undo**.

A value in italics comes from elsewhere, and its chip says where from: a pin of a power supply, the potential that feeds
this one, or a part. Type over it to set your own, or press Enter on it to keep it as your own. A return (`0V`, `N`,
`PE`) needs no voltage.

When nothing, or more than one item, is selected, **Potential…** is greyed out and its tooltip says what to select. A
potential is electrical: on a fluid port (an air supply's) it is greyed out too, and the air supply's own menu and its
**Medium** row in Properties set the medium instead. A voltage typed on a potential that nobody named is refused with
"Give this potential a name or a type first, such as 24V or L+."

## The supply that comes in

The supply (L1, N, PE from another drawing) gets its potentials in the form that places it, **What comes in here**:

1. Select the terminals where it comes in, right-click and choose **Supply comes in here…**, or choose
   **Draw ▸ Supply…**. Without a terminal, choose **Draw ▸ Supply…** with nothing selected.
2. Check **What comes in**, the **Voltage** and the row of each conductor. They are filled in already, from the
   terminals' names and the project's supply voltage. A conductor without a terminal reads "not placed".
3. Press Enter. Each terminal gets its mark with a wire, and each mark its potential, in one step to undo. Without
   terminals the marks follow the pointer: click where they come in.

Until a supply is drawn, a line above the tools under the page says which breaker or fuse none reaches, since such a
device gives its wires no size yet. Its button **Supply…** opens the form at the terminals that lead there. The same
form changes marks that stand: select them and choose **Supply comes in here…** again.

### A second supply with a common conductor

A potential may come in at more than one place. The PE of a UPS that stands elsewhere is the PE of the mains too:

1. Join the terminal of the second supply to the PE that you have: by a wire, a bridge, or an interruption point `PE` on
   each page.
2. Select the terminals of the second supply and choose **Supply comes in here…**. The row of the joined terminal reads
   `PE` already, and a line under the rows says where PE comes in and from what.
3. Give the other conductors names of their own (`L1.2`, `N.2`), type where this supply comes from, and press Enter. PE
   gets a mark here with its own origin, and the potential stays as it is. **Fed from** in its Properties names both.

Another conductor, another type or another voltage on that terminal is refused, with what stands there. A name that a
potential elsewhere bears, with nothing that joins the two, is placed, and a line says that they are two potentials.

## Accept a reasoned potential

A selected wire whose potential has no name yet may show a small card beside it: "Potential 0VDC?" with the reason,
such as "-K1:A2 is the return of a coil fed from 24VDC". The window offers a name only where it is safe to reason: a pin
whose part or function definition gives its role (the − of a DC supply, an N or PE pin), or the A2 of a coil whose A1 is
on L+ (then A2 is the 0 V) or on one phase (then A2 is the N). The name is the project's named potential of that type;
where there is none, the card offers a new one ("New potential 0V?"; at an output of 12 V DC "New potential 12V?").
**Accept** gives it the name in one step; **Decline** hides the card for that wire until the project is opened again.
Nothing is set without your Accept.

## Check the result

Open the **Potentials** navigator: the potential's row carries the name you typed, with its type and voltage. In the
navigator's table view you can change them in the **Potential**, **Type** and **Voltage** cells too.

The command behind it is [`potential.define`](../reference/commands/potential.define.md).
