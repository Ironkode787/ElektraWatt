# Work in the Fluid workspace

This guide is where you look up one pneumatics job. To learn the jobs in order, follow the tutorial
[A pneumatic circuit](../tutorials/pneumatic-circuit.md) first.

EW draws pneumatic circuits on fluid pages with the ISO 1219 symbols, beside the electrical pages of the same project.
It knows which medium each tube carries, which tube runs from which port to which, and which valve each solenoid
belongs to, so the solenoid drawn on an electrical page and the valve on the fluid page are one device, and the tube
list is made from the drawing.

The Fluid workspace shows the pneumatics beside the page:

![The Fluid workspace: the Fluid panel, the fluid page, the tube and medium tables, the Fluid tab](images/fluid-workspace.png)

- the **Fluid** tab of the command bar at the top, with a button for each fluid job;
- the **Fluid panel** at the left: the valve terminals with their valves, every device a tube ends at with its tubes,
  and the media;
- **Properties** under it, for what is selected;
- the fluid page in the middle;
- the **Tube table** and the **Medium table** under the page.

## The words

| Word | What it is |
|---|---|
| Fluid page | A page for the circuit: the symbols are ISO 1219 and the Wire tool draws tubes. |
| Medium | What the tubes carry, such as compressed air at 6 bar. It is defined at the air supply and reaches every tube the supply feeds through the valves. |
| Tube | A line between two ports, with its line kind (working, pilot, exhaust, drain, flexible), size and material. |
| Solenoid | The coil of a valve. It belongs to the valve and is drawn on an electrical page, where it is wired. |
| Valve terminal | A manifold of valve positions, drawn as its positions; a position holds a valve or a blanking plate. |

## Open the workspace

1. Choose **Fluid power** in the workspace switch at the right of the tab row.
2. **Schematic** in the switch goes back. A change you make to the layout is kept for the workspace.

## Draw a circuit

1. Choose **Fluid page** on the Fluid tab: the new-page form opens with the type **Fluid**.
2. Choose **Air supply** on the Fluid tab for the supply point and its preparation (service unit, filter, regulator,
   lubricator), or **Fluid symbol** for a valve, cylinder, flow control or any other pneumatic part: both open the
   device browser, so what you place has its part. A bare ISO 1219 symbol without a part is **Draw ▸ Place ▸ Symbol…**.
3. A symbol placed with a port facing a free port is joined to it with a tube; hold `Alt` as you click to place it
   without one. `R` before the click turns it.
4. Choose **Tube** on the Fluid tab and click from port to port. The card at the page's top left shows the **Line
   kind** and the **Tube** the next tubes take: **Default** (the project's default tube), a tube part of the project or
   of a library, or **New tube part…**. In a project without a default tube the list opens by itself: pick a tube and
   keep **Make this the project's default** ticked. A choice made while you draw holds from the next tube.
   **Draw ▸ Wire** draws working lines.
5. Right-click a tube to change its line kind (**Line kind: Working**, **Line kind: Pilot** and the others) or its
   medium. A flexible tube is drawn as an arc.

## The medium

1. Choose **New medium** on the Fluid tab (**Fluid ▸ New medium…**). Under **Start from** pick a usual medium, such as
   **Compressed air** (which fills the name and 6 bar), or type a name and the pressure in bar, and choose **Create**.
   Each field says under it what it changes.
2. Select the air supply and choose the medium in its **Medium** row in Properties, or right-click it and choose
   **Medium:** and the medium. While the project has no medium yet, the list offers the usual ones, such as
   **Compressed air, 6 bar**: choosing one makes it and sets it in one step.
3. Every tube the supply feeds through the valves carries it; a device's Properties show the medium each port carries,
   "exhaust" at an exhaust port, and say where to set it when it carries none.
4. To change the pressure, select the air supply, or a tube, and type **Pressure (bar)** under its Medium row, or type
   it in the medium's row in the Medium table, where its name is typed as well; **Columns** there offers its **Kind**.
   It is the medium's pressure, so it changes for every supply that gives that medium: the line under the pressure names
   the other supplies, and a message says whose circuits changed. **New medium** beside the pressure, or in that message,
   gives this supply a medium of its own with the pressure you typed, and the others keep theirs. It is named after the
   other, as **Compressed air 2**; type a better name in its topic **Medium** or in the Medium table. **None** in the
   supply's Medium row takes the medium off. The tube its lines take when they have none of their own is its **Default
   tube**, in the topic **Medium** of the supply's Properties and in the Medium table.
5. Behind a pressure regulator the pressure is the regulator's: select it and type its **Set pressure (bar)** in
   Properties. The tubes, the forces and the air consumption behind it then count with that pressure.
6. Select a medium's row in the Medium table and press `Ctrl+Shift+H` to highlight its zones on the page, in a colour
   with a hatch pattern.

## The solenoid of a valve

1. Select a solenoid valve on its fluid page. Its Properties list each solenoid, such as **Solenoid 14**, with where it
   is drawn and the PLC output that drives it.
2. Click "draw it…" in that row, or right-click the valve and choose **Draw solenoid 14 on an electrical page…**: the
   window asks on which electrical page (or **New page…**), and that page shows with the coil on the pointer; click
   where it goes. The coil carries the valve's tag. With an electrical page in front, the entry reads **Draw solenoid
   14 on this page…** and draws there; the coil's row in the Devices list offers it too, with **Go to the valve**.
3. Wire the coil to a PLC output. The valve's menu then reads **Go to solenoid 14 at** and the place; going there
   selects the coil and names it beside it. From the coil, **Solenoid 14 of -201Q1**, or **Follow reference** (`F`)
   with the coil selected, goes back to the valve.
4. A coil placed on its own joins a valve when you type the valve's tag into the coil's **Tag**: the field asks whether
   to make it the valve's undrawn solenoid.

## Valve terminals

There are two kinds, and its Properties, its menu and its row in the Devices list say which ("Valve terminal · PLC
station on PROFIBUS DP", "Valve terminal · multipin, wired"):

- a **valve terminal with bus node** is a PLC station on the bus: its valves are driven inside it, each by the output
  its position gives, and nothing is wired per solenoid;
- a **multipin valve terminal** has a multipin plug: each solenoid is wired from a PLC output to a pin of the plug.

1. Choose **Valve terminal** on the Fluid tab and choose the terminal, such as **Valve terminal with PROFIBUS DP bus
   node, 4 valve positions, 8 outputs**; click once where its top-left corner goes. It is drawn as its positions: a supply end, then
   one numbered cell per position. An empty position is a dashed cell, a blanking plate a plate with both diagonals.
   The supply end holds the terminal's supply port 1 and exhaust ports 3 and 5 on its bottom edge: draw the air to
   port 1 there. The sub-base under the cells shows the supply and exhaust galleries that join every valve.
   The toast names the terminal and its positions; a click onto another box is refused.
   A terminal made first as a PLC station (**PLC ▸ New station…**) comes first: **Valve terminal** offers
   **Draw -104A1 here** for it, its rack's tab **Draw on a fluid page…**, and its valves stand in their cells. With
   several fluid pages **Draw on a fluid page…** asks which; without one it makes one. **Valve terminal**, **Air
   supply** and **Fluid symbol** work from any page in the same way: they go to the nearest fluid page, or make one.
2. Click an empty cell, or right-click it and choose **Fill position 2…**: the device browser opens with valves; choose
   a valve for a valve terminal, and it stands in that cell with its output. Its working ports 4 and 2 stand on the
   cell's top edge: draw the tubes to the cylinder from there. A valve put on a position in the terminal's rack or the
   PLC list stands in its cell the same way. A valve wider than a cell, such as a 5/3 valve, widens its cell: the
   terminal grows to the right, and the valves beside it move with their tubes. A valve without a symbol is not
   offered, with the reason.
   A valve drawn on another page stays there, and its cell names the place, a link to it. In a project made before
   that shows valves only by their tags, right-click the terminal and choose **Draw its valves in the valve terminal**.
3. Right-click a held cell for **Replace at position 2…**, **Empty position 2** and **Blanking plate at position 2**
   (an empty cell's device browser lists **Blanking plate** first; the check's warning on an empty position offers it
   as its fix, and **Fix all** blanks every empty position at once);
   right-click the terminal's body for every position, each under a heading such as **Position 2: empty**.
   A valve dragged onto another cell moves there; onto a held cell the two swap. A valve's **Valve position** in
   Properties moves it too. A valve whose working ports 2 and 4 lead nowhere is plugged with **Plug ports** on the
   Fluid tab (the selected valves), with the check's fix **Plug the open ports**, or one port at a time from its menu;
   **Set spare** on a valve's menu plugs its open ports with it, and the page prints "Spare" at the valve. See
   [Closed ports](#closed-ports).
4. A valve for a valve terminal dropped onto a cell takes that position on either kind of terminal, and the toast
   says which. A stand-alone valve, a coil or a cylinder dropped into the box is not taken as a position: it stays a
   device of its own, and the toast says so.
5. On a multipin terminal, right-click it on any page and choose **Draw the plug of -201K1 on an electrical page…**
   (or **Draw plug** on the Fluid tab, or the **Plug** row in its Properties): the window asks on which electrical
   page, and that page shows with the plug on the pointer; click once where it goes. With an electrical page in
   front it is drawn there. Its pins stand down both sides, and beside each pin stands the valve
   and solenoid it drives. Wire a pin to a PLC output, and the valve on the fluid page shows that output.
6. <a id="the-positions-of-a-valve-terminal"></a>The terminal's view (**Positions…**, a tab beside the page tabs) shows its positions as places like slots and as a
   table: select one and double-click a valve in the catalogue, or press F2 and type its part number into the
   **Part** cell; its right-click menu offers **Replace valve**, **Empty the position** and **Blanking plate**, and
   its **State** cell sets Used, Spare, Reserved or Not fitted. Shift+click or drag across rows to mark a range:
   the view's bar then offers **Fill**, **Blanking plate**, **Empty** and **State** for all of them, Ctrl+D fills
   the first row down and Ctrl+V pastes a list of part numbers, one a line, from the cursor's position; each shows
   its preview first, and a line it cannot place is left out with its reason.
   **Generate overview…** on the terminal's menu makes the overview pages of its modules and valves, previewed.
7. A terminal whose part is made in a range of sizes (EW-GEN-VTM-2: 4 to 24 positions) asks its count while it
   hangs on the pointer: type the count into **Positions** on the tool options card. Later, type a new count into
   **Positions** in its view's header, beside its **Order code 1** and **Order code 2**.

## A valve terminal over several pages

A terminal with more positions than the page holds is drawn in parts, each a run of positions on a fluid page of its
own. It stays one terminal with one tag, and a break line at the edge names the place where the next part goes on: a
click on it goes there.

1. Place the terminal as any other. Where it does not fit, the prompt line says in how many parts it comes: the click
   places the first part, and the others go onto new pages after it, in one step.
2. Its view (**Positions…**) names the parts. Right-click a position there and choose **Start a part here** to cut the
   drawing before it, or **Move to the part before** and **Move to the next part** to move a cut. **Move part to page**
   puts a part on another fluid page or on a new one. Each shows its preview first; the valves and their tubes move
   along.
3. To draw it in one box again, right-click the head in its view and choose **Join the drawing**. It is greyed, with
   the reason, while its positions do not fit one page.

A terminal that grows past its page, by a wider valve for example, is named in Messages (EW-FL-021): **Continue the
drawing** draws the positions that do not fit on the next page.

## What the page prints by itself

Under the function text of a fluid symbol the page prints the value the project knows: at an air supply its medium and
pressure ("Compressed air, 6 bar"), at a pressure regulator or a service unit the pressure it is set to ("set 4 bar"),
at a cylinder its bore, rod and stroke ("32/12 × 100 mm"). So none of these is typed as a text. The value follows its
source: change the pressure in the medium, the setting in the regulator's Properties, the sizes in the cylinder's part.
**Technical data** in the device list prints the same. Editing a function text opens your own words alone; **Hide text**
on the field takes both away for that symbol.

A valve set spare prints "Spare" where it has no text of its own. A valve terminal names its modules without valves
under its part number, each with its addresses ("-201K1-K1: I0.0 … I0.7"), and a sensor plugged into one prints its
socket, unless the module has a card on an electrical page, whose place it then prints.

## Closed ports

A port closed with a plug is drawn closed, with the bars of the plug at its end, and one closed with a silencer with a
small silencer.

1. Close a valve's ports with **Plug ports** on the Fluid tab, with **Plug port 2** on the valve's menu or with **Set
   spare**. The program chooses the plug that fits the port's thread or its push-in size, and the message names it.
2. Where no plug fits, the port is closed without a part and the message says why. Make the plug in **Parts** (What it is
   **Plug**, its port with a thread or a push-in size), then choose **Propose fittings…** on the Fluid tab: it gives a
   plug to every closed port without one. Messages names such a device (EW-FL-027).
3. To take another plug, select the valve and choose **Choose plug…** from the "⋯" of the port's row in Properties. The
   parts that fit stand first; one that does not says why.
4. To open a port, choose **Open port 2** on the valve's menu, or **Open the port** from the "⋯" of its row. A tube drawn
   to a closed port opens it in the same step, and a message says so.

The parts list counts each plug on its device, and the tube list ends with every closed port and its plug.

## Drive a cylinder

**Drive a cylinder…** draws a whole movement above a valve in one step: the actuator, its speed control, its sensors
and the tubes.

1. Right-click a valve and choose **Drive a cylinder…**, or right-click an empty position of a valve terminal and
   choose **Fill and drive a cylinder…**. A card opens under the page, and what it draws stands as a ghost above the
   valve.
2. Choose the **Actuator**, or make one with **New part…**. Under **Speed** choose **Flow controls** or **Exhaust
   throttles**, and under **Sensors** which ends get one. **Function**, **Cycles per minute** and **Load** may wait:
   they are in the actuator's Properties later.
   A flow control whose part says **External thread** at one port is drawn with that port at the cylinder, screwed into
   it, without a tube between them: a cylinder with two of them takes two tubes.
3. Press `Enter` to place it. On a valve terminal **Next position** (`Ctrl+Enter`) places it and goes on to the next
   free position with the same choices.

## Sensors on a cylinder

1. Select a cylinder and choose **Add sensors…** (its menu or the Fluid tab). Tick the positions and choose the sensor
   part: each sensor stands as a mark beside the cylinder with a tag of its own.
2. Connect each sensor to an input, in one of two ways:
   - **Draw on an electrical page…**, where the sensor is wired as any other device: its symbol hangs on the pointer on
     the page you choose;
   - **Plug into an input…**, where its lead goes straight into a valve terminal or another station with sockets:
     choose the input from the list. Nothing is drawn for it. **Plug all sensors of the valve terminal…** does it for
     every sensor of the cylinders the terminal drives.
3. Changed your mind? **Wire instead…** unplugs a sensor and gives you its symbol to draw; **Plug in instead…** takes
   its drawing away and plugs it.

The cylinder's Properties list its sensors with their inputs, and the **Actuator table** does so for the whole machine.
A sensor that reaches no input is named in Messages (EW-FL-017); one wired to a terminal that leads out of the project
reads "to" and that terminal in the list. A cylinder drawn without a magnet gets a message when a sensor is put on it
(EW-FL-028): a magnetic sensor does not switch there.

## A flow control that screws into the cylinder

What a flow control brings depends on its ports, and its symbol does not show it: with an internal thread at both ports
it is a part in the line, with a tube and a fitting at either side; with an external thread at one port it stands in the
cylinder's port, and only its other port takes a tube.

1. Open the part in **Parts**. In the table **Ports** under **Pneumatics**, choose under **Connection** what each port
   is, as its data sheet gives it.
2. Everything drawn with the part follows at once: the page, the tube list, the parts list, the fittings to propose and
   the air consumption.
3. Drawn before the part said so, a flow control may stand the wrong way round. Messages names it (EW-FL-031) and
   **Turn it round**, there or in the menu of the symbol, turns it on its place: no line moves. A tube with a part or a
   length of its own stays a tube until **Screw it in**. Fittings you set before stay in the lists until you take them
   off: Messages names each one that does not go on its port any more, with **Take the fitting off**.

A gauge, a pressure switch or a part of any other kind says it the same way.

## Tubes and the tube list

1. Choose **Fluid settings** on the Fluid tab. **Default tube** is the tube part every tube without one of its own
   takes, with its size and material; **Numbering** **Per page** gives every tube its page and a counter, such as 201.3;
   **Cut allowance per end** is added to both ends of every tube in the cut list; **Estimated lengths** gives a tube
   between two locations a length until one is typed on it.
2. Choose **Tube table** on the Fluid tab: one row per tube, with the columns the
   [Tube table](../reference/window/panels.md#tube-table) opens with. A length from **Estimated lengths** reads
   "≈ 3 m" in grey.
3. Type a length into **Length** (in mm, or with its unit: `2 m`, `35 cm`), and **Source** says it is typed; type a
   tube part into **Tube part** the same way. An empty cell goes back to the computed value. **Fitting at
   From** and **Fitting at To** list the fittings that fit the port's thread and the tube, then **None**; an end at a port that takes
   the tube itself reads "push-in port": it needs none.
4. **Propose fittings…** in the table's tool line puts a fitting on every open end of the marked tubes, or of every
   tube when fewer than two are marked, and then also a plug in every closed port without one. Its preview says how many ends get
   which fitting; change a group's fitting there, and **Apply** sets them all in one step. A gauge or a silencer on a
   tube gets a fitting with an internal thread, and a tee the T for its three tubes; the tee's Properties show it under
   **Fitting**.
5. What stands in a port itself is no tube: a silencer in the exhaust port of a valve terminal, or a flow control whose
   part says **External thread** at the port that goes into the cylinder. The page draws its line short and thick and
   Properties calls it **Screwed in**. Type a tube part or a length on it to make it a tube; **Screw it in** in the menu
   of such a tube makes it no tube again.
6. To print the tube list, choose **Output ▸ Report block…** and the report **Tube list**. It says the pressure in every
   tube and ends with what is no tube: the closed ports with their plugs and what is screwed into a port. The Tube
   table shows the same notes under its rows.

## Air and force

A cylinder's force and air come from its part's sizes (piston diameter, rod diameter, stroke) and the pressure of the
medium that reaches its ports, so give the air supply its medium first (see [The medium](#the-medium)).

1. Choose **Actuators** on the Fluid tab (the Actuator table). Each cylinder reads its force advancing; **Columns**
   adds its pressure and the air of one cycle, its tubes' air included. A part made in **Parts** reads them as soon as
   its **Cylinder** group gives its sizes; a part without them reads **— Edit part…**, which opens Parts at the size it
   lacks.
2. Type the **Cycles/min** and the **Load N** it moves, or type them in the cylinder's Properties, group **Duty**,
   with its **Speed**. **Air/min** (under **Columns**, and in step 3's list) follows; a load above 70 % of the force stands in the warning colour, and a valve
   whose nominal flow is below what the speed needs has an information icon in the column **Valve flow** (under
   **Columns**).
3. Choose **Fluid ▸ Lists ▸ Air consumption and force** (or the arrow of **Actuators** on the Fluid tab): per supply its
   cylinders with their force, the leakage allowance and each service unit with the air it passes, in the warning colour above its
   nominal flow. The checks EW-FL-018 to EW-FL-020 say the same in Messages.
4. **Fluid ▸ Fluid settings…** sets the **Leakage allowance** (10 % while empty) and **Warn above load share** (70 %).
5. To print it, choose **Output ▸ Report block…** and the report **Air consumption and force**.

The panels are described in the [panel reference](../reference/window/panels.md): Fluid, Tube table, Medium table, Air
consumption and force, and Actuator table.
