# Fluid power: air consumption and force

A chapter of [Fluid power](11-fluid-power.md), whose table says where each section lives.

---

### 5.7 Air consumption and force

A designer sizes the service unit and tells the customer's plant engineer how much air the machine takes; choosing a
cylinder, he wants to know how much of its force its load uses. ElektraWatt gives both with the makers' data-sheet
formulas, from what the drawing holds: a cylinder's piston, rod, stroke and mode of operation from its part
([11](11-concepts-rules.md) §2.6), the working pressure that media propagation carries to each of its ports (§5.3),
the tubes at those ports with their inner diameter and length (§5.4), and three values he types per actuator, its
**duty**: cycles per minute, load and speed. It is arithmetic on the actuator list's rows, as a wire's voltage drop is
arithmetic on its cable: derived values with every input in view, never a simulation. The figure is the **average**
demand at the stated cycle rates; times, peaks and pressure drops are left out, and the report says so.

**The rules.**

1. **The duty** of an actuator ([11](11-actuators-sensors.md) §3.4) is `Device.duty {cycles, load, speed}`, each
   optional: **Cycles per minute** (Cycli per minuut; double strokes, 0 or more), **Load** (Last; N, 0 or more, the
   force the cylinder moves advancing) and **Speed** (Snelheid; mm/s, above 0, the piston speed wanted). The same
   record holds a pressure regulator's **Set pressure** (Ingestelde druk; `set_pressure`, bar, above 0), which is no
   duty of an actuator: each device shows and takes only the values of its own kind.
2. **The working pressure of a port** comes from the keys of its net (§5.3): `Defined(m)` gives the medium's
   `p_nom`, `Regulated(m, p)` gives p; an exhaust or vacuum key, and a pressure of 0 or less, give none. A regulator's
   outlet key carries the lower of its set pressure and the pressure of the key at its inlet, so the pressure behind
   regulators in series is the lowest set on the way, and a regulator set above its supply passes the supply's; one
   without a set pressure passes it too, and EW-FL-025 names it ([11](11-concepts-rules.md) §2.5). Where
   a net carries several pressures (behind a shuttle valve, a valve choosing between two regulators), the **air** is
   counted at the highest and the **force** at the lowest, and the pressure prints as both ("4–6 bar"): the air is
   never under-counted and the force never over-stated. Port A gives the advancing stroke's pressure p_A, port B the
   retracting stroke's p_B (§3.4: the retracted end is port A's). **A port is what its role says, never what is printed
   at it**: ports A and B are the first and the second port of role `consumer` of the actuator's function definition
   (`actuator_working_ports`; of a definition without that role, its first two that neither vent, pilot nor sense), a
   valve's working ports are those of roles 2 and 4, a unit's outlet that of role 2. So a cylinder whose maker names
   its ports 1 and 2 reads as one with A and B does.
3. **A cylinder's sizes** are the `fluid.cylinder` of its main part: piston diameter D, rod diameter d, stroke s and
   acting. An absent `acting` follows the cylinder piece, as Parts shows it greyed ([07](07-pneumatic-parts.md)
   §5.14 rule 5): two consumer ports double-acting, one single-acting. An actuator is **sized** when D and s are
   given and, double-acting, d (0 for a rodless cylinder). A = π/4·D², a = π/4·d². A gripper, a rotary drive and a
   part of one's own without these are not sized: their force and air read "—" and they are not counted (rule 11).
4. **Force**, the theoretical force data sheets give: advancing F⁺ = p_A·A, retracting F⁻ = p_B·(A − a), a pressure
   in bar being 0.1 N/mm²; a single-acting cylinder has no retracting force ("—": its spring's), and its spring is not
   deducted from F⁺. EW-GEN-CYL-1 (32, 12, 100 mm) at 6 bar gives 483 N and 415 N, a 32 mm data sheet's figures.
5. **Load share** = load / F⁺, in per cent. Above the project's warning share (rule 14) it is a warning, EW-FL-018.
   The share reads the advancing force alone; a load that the cylinder pulls is compared with Force retracting by the
   person, as the column stands beside it.
6. **Air per cycle**, in litres of free air at p_atm = 1.013 bar (Nl), one cycle being one double stroke:
   - **the cylinder**: A·s·(p_A + p_atm)/p_atm advancing and (A − a)·s·(p_B + p_atm)/p_atm retracting, a
     single-acting cylinder the advancing half alone: the swept volume at the compression ratio, the makers' formula;
   - **its tubes**: the inner volume π/4·id²·L of each working tube of a port (rule 7), once per cycle, times
     p/p_atm at that port's pressure. A tube does not sweep: it is emptied to the atmosphere and filled to p again at
     each stroke of its side, so it takes its volume times the gauge pressure over the atmosphere's; the swept volume
     takes the compression ratio because it grows while held at p. Both follow from the gas law at a constant
     temperature.

   p_atm is a constant of the program, not a setting; the report's notes print it.
7. **The working tubes of a port** are the tubes (§5.1) whose lines lie in its net and in each net beyond a passive
   in-line component that it reaches (a throttle, a flow control, a check valve, a quick-exhaust valve: a function
   with a valve model whose FnDef is no valve, crossed as `reached_device` crosses it, never into an exhaust port);
   a directional valve ends them. So the tubes from the valve's working port to the actuator count, a bulkhead's two
   sides included (one net through its `short`), and a branch to a gauge in that net too. A tube in a net that serves
   the ports of several actuators (two clamps on one valve) counts once, in equal shares. A tube's length is §5.4's:
   a typed length counts as it is; an **estimate** counts and marks the figure "≈"; a **missing** length, or a tube
   without an inner diameter, counts nothing and marks the figure "≈" as well (EW-FL-016 and EW-FL-007 name it).
8. **Air per minute** = air per cycle × cycles per minute. An actuator without cycles has its air per cycle and "—"
   per minute, and it is listed, not counted, in its supply.
9. **A supply** is a pneumatic project medium (discipline `pneumatic`) with a pressure above 0 and its zone; a
   medium below or at 0 (a vacuum's -0.9 bar) is none: it has no row, no leakage row and no units. Its **consumers** are the
   sized actuators whose port A (else B) carries a pressure rooted in it (rule 2); its **demand** is the sum of their
   air per minute; its **total** is the demand and the **leakage allowance** (rule 14), a share of the demand. An
   actuator that two media reach counts in the medium of its port A. The Medium table's **Consumption** is the total; of a
   supply that counts none itself while another counts its air (rule 10) it says so, "Counted in Clamping air".
10. **A supply's units** are its air-preparation devices: a device with a function on a FnDef whose categories hold
    `AirPreparation` and that has a port of role 2 (a filter, regulator, lubricator, service unit, shut-off or soft-start
    valve), or whose categories hold `Source` (the air supply), and whose **outlet** (that port, else its first plain one) lies in the
    zone. A unit's **nominal flow** is its part's `qn` at the outlet, its Standard nominal flow rate
    ([11](11-concepts-rules.md) §2.6 rule 6), as EW-GEN-AIR-1, EW-GEN-FRL-1 and EW-GEN-REG-1 give 1 500 l/min. It
    **passes** the demand of the consumers that its outlet reaches along the paths of §5.3 (never into an exhaust),
    with the leakage allowance: a service unit at the machine's inlet passes the whole total, a regulator in front of
    one gripper that gripper's air. A unit that passes more than its nominal flow is a warning, EW-FL-019. A unit
    whose regulator is set to a lower pressure passes the same free air. A unit
    without `qn` reads "—" with Edit part…; nothing reports it, since a plant's own supply has no figure to give.
    Air that a supply's units pass but **another supply counts** (the consumers behind a regulator with a medium defined
    at its outlet; those that a second medium reaches with a higher pressure) stands in the supply's group as a row of
    its own, "Counted in Clamping air" ("Geteld bij Clamping air"), one per such supply, with its air, the leakage
    allowance included: the group's total and these rows account for the air its units pass, and All supplies counts each
    consumer once.
11. **Not counted**, each listed in its supply with why: not sized ("no piston diameter and stroke in
    EW-GEN-GRP-1"), no part, no cycles per minute; an actuator that no pressure reaches stands in the last group,
    **No medium** ("Geen medium": "no medium reaches its ports"), which EW-FL-010 reports at a valve that nothing feeds
    and EW-FL-023 at an air supply without a medium; where a medium
    reaches it that gives no pressure (rule 2: a vacuum, another discipline, 0 bar or less) its Note says so, "its
    medium is no compressed air above 0 bar" ("zijn medium is geen perslucht boven 0 bar").
12. **The flow a speed needs**, for an actuator with a speed v: the larger of A·v·(p_A + p_atm)/p_atm advancing and,
    double-acting, (A − a)·v·(p_B + p_atm)/p_atm retracting, in Nl/min. Beside it stands the **valve flow**: the
    `qn` of the driving valve at its working ports 2 and 4, the smaller where they differ, read where
    [11](11-concepts-rules.md) §2.6 puts it (rule 5 and the row `ports[]`): for a valve of a valve terminal the module
    part's entry for its position where one gives it, else the valve's own part, as EW-GEN-VLV-3 gives 400 l/min; for
    each valve whose tracked target the actuator is (its Driven by). A valve whose part gives none reads "—". A valve
    flow below the need is an information, EW-FL-020. No speed is predicted.
13. **Where each datum is typed.** Cycles, load and speed: the Actuator table and the actuator's Properties, group
    **Duty**. The leakage allowance and the warning share: Fluid settings… ([11](11-algorithms-outputs.md) §7). A
    cylinder's sizes and a valve's or a unit's **Standard nominal flow rate** (Nominaal normdebiet): Parts, groups
    Cylinder and Pneumatics, whose Ready for lists the feature **Air and force** (Lucht en kracht) as reading piston
    diameter, stroke, rod diameter and a port's Standard nominal flow rate,
    each passing the part by when missing ("Without piston diameter, air consumption and force pass this cylinder
    by." / "Zonder zuigerdiameter slaan luchtverbruik en kracht deze cilinder over."). Every "—" that a part's missing
    datum causes offers **Edit part…**, which opens Parts on that part at the field ([07](07-place.md) §5.7): one
    click from the table, the Duty group and the Air consumption and force tab.
14. **The project's two values**, `ProjectSettings.fluid.leakage` and `.load_warning`, are percentages: the leakage
    allowance, 10 when absent, and the warning share, 70 when absent.
15. **Rounding** is done once, where a value is printed: Nl per cycle to three decimals, Nl/min to one, a force to
    whole N, a share to whole per cent, a flow need to whole Nl/min; a figure prints all its decimals, "747.0" beside
    "711.3", so a column prints one number of them. Sums and shares are taken of the values before rounding, so a
    total may differ from its printed rows in the last digit.
16. **Commands**, each one undo step: `fields.set` of a device's `duty.cycles`, `duty.load`, `duty.speed` and, of a
    regulator, `duty.set_pressure` (a
    number, or `null` to clear), several devices in one step (Fill down, Ctrl+Enter, a paste); Fluid settings…
    writes `leakage` and `load_warning` with the member `fluid` of `project.settings.set`, its other values kept. A
    value is typed in its field's unit, which may follow the number ("400 N").
17. **Refusals**, whole and in words, at the cell or field, the typed text kept:

| Where | Refused | en-GB | nl-NL |
|---|---|---|---|
| Cycles per minute | below 0, no number | Cycles per minute is a number of 0 or more, such as 12. | Cycli per minuut is een getal van 0 of meer, zoals 12. |
| Load | below 0, no force | A load is a force of 0 N or more, such as 400. | Een last is een kracht van 0 N of meer, zoals 400. |
| Speed | 0 or less, no speed | A speed is larger than 0 mm/s, such as 500. | Een snelheid is groter dan 0 mm/s, zoals 500. |
| Set pressure | 0 or less, no pressure | A set pressure is larger than 0 bar, such as 4. | Een ingestelde druk is groter dan 0 bar, zoals 4. |
| `fields.set` of `duty.set_pressure` on another device | no regulator | -201M2 is no pressure regulator: a set pressure belongs to a regulator or a service unit | -201M2 is geen drukregelaar: een ingestelde druk hoort bij een regelaar of een verzorgingseenheid |
| `fields.set` of an actuator's `duty.*` on another device | not an actuator | -104K1 is no actuator: cycles, load and speed belong to a cylinder, a gripper or a drive | -104K1 is geen actuator: cycli, last en snelheid horen bij een cilinder, een grijper of een aandrijving |
| Fluid settings, Leakage allowance | below 0, above 100 | The leakage allowance is a share from 0 to 100 %, such as 10. | De lektoeslag is een aandeel van 0 tot 100 %, zoals 10. |
| Fluid settings, Warn above load share | 0 or less, above 100 | The warning share is above 0 and at most 100 %, such as 70. | Het waarschuwingsaandeel is groter dan 0 en ten hoogste 100 %, zoals 70. |

**The window.**

- **The Actuator table** ([11](11-actuators-sensors.md) §3.4) has, after Sensor part and before Page, the columns
  **Cycles/min**, **Load N** and **Speed mm/s** (typed; "Cycli/min", "Last N", "Snelheid mm/s"), then, derived,
  **Pressure bar**, **Force adv. N**, **Force retr. N**, **Load share**, **Air/cycle Nl**, **Air/min Nl/min**,
  **Flow needed Nl/min** and **Valve flow l/min** ("Druk bar", "Kracht uit N", "Kracht in N", "Belastingsgraad",
  "Lucht/cyclus Nl", "Lucht Nl/min", "Benodigd debiet Nl/min", "Ventieldebiet l/min"). The three typed columns
  take Fill down (Ctrl+D) with the toast "Set Cycles per minute on 5 rows · Undo", Ctrl+Enter, paste and Delete. A
  load share above the warning share stands in the warning colour with the triangle, a valve flow below the need with
  the information icon; a cell after "≈" keeps the sign. A not-sized actuator's Force adv. cell reads "— Edit part…"
  as a link that opens Parts at the part's first missing size ("— Choose part…" for an actuator without a part); its
  other derived cells read "—", their tooltip says why. The table opens with Tag, Function text, Part, Valve,
  Retracted, Retracted input, Extended, Extended input, Cycles/min, Load N, Force adv. N, Load share and Air/min
  Nl/min; Outputs, the two Connected through (each input itself reads its address alone), Intermediate, Sensor part (it
  reads in Properties and in Parts), Speed mm/s, Pressure bar, Force retr. N, Air/cycle Nl, Flow needed Nl/min, Valve flow l/min and Page stand in its Columns menu, off (the speed and the
  valve flow are read where EW-FL-020 says them, in Messages and the Duty group). Each of its columns opens as wide as
  its content, a number column its heading and its numbers, a text column what its texts need but the Function text gives way where they do not fit, so that the opening
  set shows whole without a sideways scroll at 1920 × 1080 beside the Fluid panel with the docks at their default
  widths, in English and in Dutch; for that the Dutch sensor inputs read "Ingang in" and "Ingang uit" (the cylinder's
  "in" and "uit" of the shop floor) and Air/min "Lucht Nl/min".
- **The Duty group** ("Duty" / "Bedrijfsgegevens") of an actuator's Properties stands after Sensors and is open, as
  Sensors is; its title line's summary joins the values of Cycles per minute, Load share and Air per minute as every
  group's does, "12 · 83 % · 17.8 Nl/min". Rows: Cycles per minute, Load and Speed (typed, empty while absent); then
  derived: **Pressure** ("6 bar · Compressed air"), **Force advancing**, **Force retracting**, **Load share**
  ("above 70 %" in its chip's tooltip and on a line under it: the grid has no warning tone for a row, and the header
  counts EW-FL-018 among its findings), **Air per cycle** ("1.482 Nl · tubes 0.447"), **Air per minute**, and **Flow
  needed** while a speed is typed ("167 Nl/min · valve 400 l/min"). For a not-sized actuator the derived rows give way
  to one line, "EW-GEN-GRP-1 gives no piston diameter and stroke: no force or air · Edit part…" (every size it lacks, a
  double-acting part's rod diameter included); for one that no medium reaches, "No medium reaches -201M1's ports: give
  the air supply its medium (its Properties, Medium)", for one whose medium gives none, "-201M1's medium is no
  compressed air above 0 bar: no force or air". With several actuators selected the typed rows take one value for
  all, as Function text does.
- **Air consumption and force** ("Luchtverbruik en kracht", `NavKind::Air`, word `air`) is a tab of the bottom dock after the Medium
  table and before the Actuator table, in the Fluid workspace, and an entry of Fluid ▸ Lists after Actuator table,
  which the arrow of the Fluid tab's Actuators button offers as well (Actuators is a split button: a button of its own
  does not fit the Fluid tab at 1920 in the pseudo-locale, [16a](16a-layout.md) §5.2). Its columns are Consumer (the
  key), Part, Pressure bar, Force adv. N, Force retr. N, Cycles/min, Air/cycle Nl, Air/min Nl/min, Nominal flow l/min and Note; the report's
  Function, Cylinder, Cylinder Nl and Tubes Nl stand in its Columns menu, off. Its rows are the report's
  (`air_consumption`, [11](11-algorithms-outputs.md) §8.2) in the report's order: per supply a **supply row** (the
  medium's name in the key column, in SemiBold on the sunken surface, its pressure, its total in Air/min and "from
  -201X1:1" in Note; a click highlights its zone as the Medium table's row does), its **actuator rows** in natural tag
  order (Show on page and the actuator's menu, as in the Actuator table; a row not counted says why in Note, "not
  counted: no piston diameter and stroke · Edit part…"), its **leakage row** ("Leakage 10 %", its allowance in
  Air/min; Enter or a double click opens Fluid settings…, a click selects it as any row), the air its units pass that
  another supply counts ("Counted in Clamping air", rule 10; the filter keeps it as it keeps a unit row) and its **unit rows** (tag,
  part, Nominal flow, the flow it passes in Air/min, its share in Note, the warning colour and triangle above
  100 %); then **No medium**; then, last, with any supply, **All supplies** ("Alle voedingen") with the sum of their
  totals, also where there is one: its own total stands at the head of a group that may be scrolled away. While a supply counts no actuator, its total, its leakage and the flow of a unit that
  passes nothing read "—", as its Consumption in the Medium table does. A header click does not sort (the tooltip:
  "In the order of the report"); the filter keeps a supply's row, its leakage row and its unit rows with any of its rows that match (the units pass the
  supply's whole flow, so they stay beside the one actuator a filter finds), No medium's heading with its matching
  rows, and drops a supply none of whose rows match whole. Nothing is typed here. Under the grid stands the notes'
  first line, all of them in its tooltip.
- **The Medium table** gains **Consumption Nl/min** ("Verbruik Nl/min"), last: the supply's total, after "≈" where
  marked, "—" while nothing is counted, and "Counted in Clamping air" where another supply counts it all (rule 10).
- **Where a first-timer finds it:** the Duty group open on every actuator, the Actuators button's arrow on the Fluid
  tab and Fluid ▸ Lists, the Actuator table's columns, the command search ("air", "lucht").

**What a person sees and does.** *The sample's machine, before it had its medium.* No pressure reaches its
cylinders and their air and force read "—" with "No medium reaches -201M1's ports". He chooses Fluid ▸ New medium…,
Compressed air, 6 bar, and sets it as the Medium of the air supply -201X1 in its Properties.

1. He opens the Actuator table from the Fluid tab and turns on Pressure bar, Force retr. N and Air/cycle Nl in its
   Columns menu: -201M1 and -201M2 read 6 bar, 483 N, 415 N, Air/cycle 1.482 and 1.556 Nl (their tubes are 3 m and
   3.5 m a side, 4 mm inside), Air/min "—", Valve flow 400 l/min (their valves are EW-GEN-VLV-3).
2. He types 12 in -201M1's Cycles/min, marks both rows and presses Ctrl+D: "Set Cycles per minute on 2 rows · Undo";
   Air/min reads 17.8 and 18.7 Nl/min.
3. He types the loads he knows: 250 N on -201M1 (52 %), 400 N on -201M2, whose Load share reads 83 % in the warning
   colour; Messages: "-201M2 moves 400 N, 83 % of its 483 N advancing at 6 bar, above the project's 70 %…".
4. The Air consumption and force tab: "Compressed air · 6 bar · 40.1 Nl/min · from -201X1:1"; -201M1 17.8, -201M2 18.7,
   Leakage 10 % 3.6, -201X1 EW-GEN-AIR-1, nominal flow 1 500 l/min, passes 40.1 Nl/min, 3 %. The Medium table's
   Consumption reads 40.1.
5. Output ▸ Report… Air consumption and force prints it for the plant engineer, its notes on the last page.

*His own parts.* Station 2 on page 202 has its own drop: the medium "Compressed air, station 2", 6 bar, at the air
supply -202X1 (EW-GEN-AIR-1), then -202A1, a service unit he made in Parts with a Standard nominal flow rate of
300 l/min at port 2. His lift cylinder -202M1 is a part he made with the Cylinder group: piston diameter 63, rod 20,
stroke 200, double-acting. His two pushers -202M2 and -202M3 are a part of his, 50/20 × 50 mm, his stop cylinder
-202M4 another, 32/12 × 50 mm; every valve stands in +CAB and every actuator in +FLD, so each tube is 8/6 mm (the
medium's), 3 m a side by the estimate of +CAB and +FLD. He types 20 cycles and a speed of 500 mm/s on the lift, and 30
cycles on the pushers and on -202M4. The second supply reads ≈ 401.5 Nl/min: the Air consumption and force tab lists ≈ 184,
≈ 67.7, ≈ 67.7 and ≈ 45.7 Nl/min (9.202, 2.255, 2.255 and 1.522 Nl a cycle, 1.005 Nl of each in the tubes) and
Leakage 10 % 36.5, whose printed rows add up to 401.6 (rule 15). -202X1 passes it at 27 % of 1 500 l/min, -202A1 at
134 % of 300 l/min in the warning colour, and EW-FL-019 names -202A1. EW-FL-020 says that -202M1 needs 647 Nl/min at 500 mm/s and its valve -202K1-Q1, an EW-GEN-VLV-3, gives
400 l/min. His rotary drive -202M5 and the gripper -202M6 stand in the supply, not counted, with "no piston diameter
and stroke in EW-GEN-ROT-1 · Edit part…".

**Stored and derived.** Each member is optional, so an older project opens unchanged:

| Member | Default | A project made before reads |
|---|---|---|
| `Device.duty: {cycles?: Dec3, load?: Dec3, speed?: Dec3, set_pressure?: Dec3}` (per minute, N, mm/s, bar) | absent: nothing typed | no duty: forces and air per cycle are shown, air per minute "—"; a regulator passes its inlet's pressure on |
| `ProjectSettings.fluid.leakage: Dec3` (%) | absent: 10 | 10 % |
| `ProjectSettings.fluid.load_warning: Dec3` (%) | absent: 70 | 70 % |

A program that does not know `duty` keeps it in `extra`; a device keeps a value that its kind does not use and nothing
reads it. Derived, in `air_rows()` of `ew-derive` (one query for the Actuator table and list, the Air consumption and
force tab and report, the Medium table, the Duty group and the three rules): each port's pressures, each actuator's forces, share,
air per cycle and per minute with the "≈" mark, flow needed and valve flow, and each supply's consumers, demand, total
and units with the flow each passes. It reckons in whole small units (µm², nl, mN), so every figure is the same on every
machine until it is rounded, once, where it is printed. The table of the
rules is in [11](11-algorithms-outputs.md) §6; the list is the Air consumption and force report and the actuator list's columns (§8.2).

**The checks.** **EW-FL-018**, **-019** and **-020** read `air_rows()`, each
of kind conflict, scope device, one finding per device (EW-FL-020 one per valve below the need), on in every shipped
scheme, with no quick fix: the remedy is a part or a number the person chooses. Their figures print as the tables
print them, after "≈" where marked; Show opens the device's Duty group (a unit's Properties for -019).
- **EW-FL-018** "Load above the warning share" ("Last boven het waarschuwingsaandeel", `120018`): "-201M2 moves
  400 N, 83 % of its 483 N advancing at 6 bar, above the project's 70 %: choose a larger piston or a higher pressure"
  ("-201M2 beweegt 400 N, 83 % van zijn 483 N bij uitschuiven bij 6 bar, boven de 70 % van het project: kies een
  grotere zuiger of een hogere druk"). Hint: "A cylinder needs force to spare for friction and speed. Replace part…
  gives it a larger piston; the share warned above is in Fluid settings…."
- **EW-FL-019** "Unit too small for its air" ("Eenheid te klein voor haar lucht", `120019`), on the unit: "-202A1
  passes ≈ 401.5 Nl/min, leakage 10 % included, above its nominal flow of 300 l/min: choose a unit with a larger
  nominal flow, or lower the cycles" ("-202A1 laat ≈ 401,5 Nl/min door, lektoeslag 10 % inbegrepen, boven zijn
  nominaal debiet van 300 l/min: kies een eenheid met een groter nominaal debiet, of verlaag de cycli"). Hint: "The
  figure is the average demand at the cycles typed in the Actuator table; the Air consumption and force tab lists what it
  passes."
- **EW-FL-020** "Valve flow below the speed's need" ("Ventieldebiet onder de behoefte van de snelheid", `120020`),
  information, on the actuator: "-202M1 needs 647 Nl/min to move at 500 mm/s at 6 bar; its valve -202K1-Q1 gives
  400 l/min: a valve with a larger flow, or a lower speed" ("-202M1 heeft 647 Nl/min nodig om met 500 mm/s te
  bewegen bij 6 bar; zijn ventiel -202K1-Q1 geeft 400 l/min: een ventiel met een groter debiet, of een lagere
  snelheid"). No speed is predicted: the two figures stand side by side.

**EW-FL-023** and **-025** name what leaves the media without a pressure and **-026** a set pressure that does nothing,
each per device, on in every shipped scheme, with no quick fix: the medium and the pressure are the person's choice, one row of the device's Properties.
- **EW-FL-023** "Air supply without a medium" ("Persluchtvoeding zonder medium", `120023`): "-201X1 gives no medium, so
  nothing behind it has a pressure: choose its Medium in its Properties". EW-FL-010 cannot say it: the valves behind
  the supply do have a supply line. A plug, a silencer, a drain or a reservoir also has one plain port and is no source.
- **EW-FL-025** "Regulator without a set pressure" ("Drukregelaar zonder ingestelde druk", `120025`): "-201Q1 has no
  set pressure, so what is behind it is counted at 6 bar, the pressure in front of it: type its Set pressure in its
  Properties". A regulator that no pressure reaches is not named: its supply is.
- **EW-FL-026** "Set pressure without effect" ("Ingestelde druk zonder effect", `120026`): "-201Q1 is set to 8 bar, but
  only 6 bar reaches it, so 6 bar is behind it: type a lower Set pressure, or give its supply a higher pressure"; or
  "-201Q1 is set to 2.5 bar, but behind it stands the medium Clamping air, 3 bar, which counts there: change the
  pressure of that medium, or choose None as the Medium of the tube behind -201Q1". Set at exactly the pressure that
  reaches it, a regulator passes that on and is not named.
