# Fluid power: what an end of a pneumatic part is

A chapter of [Fluid power](11-fluid-power.md), whose table says where each section lives.

---

### 2.8 What an end of a pneumatic part is

A flow control for a cylinder is often made with an external thread at one port: it is screwed into the cylinder and
its other port takes the tube. Two of them on a cylinder are two tubes and the fittings of two tubes. A flow control
with an internal thread at both ports is a part in the line: four tubes, and a fitting at every end. The page draws
both with one symbol, so the difference has to come from the part.

**The cause.** A part's port gives a size and not what the port is. `thread: G1/8` is the thread of a hole or of a
stud, and `push_in_od: 6` is a collet for a tube or a stem that goes into a collet. The program needs the answer, and
takes it from another place: a line is no tube when one of its ends is a function of the category `FluidFitting` with
one port (`mounts_in_port`). That is a property of a silencer's symbol, not of a part, and it cannot hold for one port
of two. So a flow control that screws in is counted as one in the line, by the tube list, the parts list, the
fittings proposed and the air volume alike, and **Drive a cylinder…** draws it so. A fitting has the same gap from
the other side: its data hold one thread and one tube, and a union, which has two tubes and no thread, is said to lack
its thread for ever.

**The missing concept: a port's connection.** Each port of a part says what it is: an internal thread, an external
thread, a push-in for a tube, a stem for a push-in port, or a barb. The size stays where it is. Two of them, the
external thread and the stem, **go in**: they stand in another part's port, without a tube and without a fitting. One
function answers the question for every reader, and a part that does not say it is read as before.

#### The rules

**The data.**

1. **The member.** `fluid.ports[].connection`, optional:

   | Value | en-GB / nl-NL | Goes in | Its size |
   |---|---|---|---|
   | `internal_thread` | Internal thread / Binnendraad | no | `thread` |
   | `external_thread` | External thread / Buitendraad | yes | `thread` |
   | `push_in` | Push-in for a tube / Insteek voor een slang | no | `push_in_od` |
   | `stem` | Stem for a push-in port / Steeknippel | yes | `push_in_od`, the stem's diameter |
   | `barb` | Barb for a tube / Slangpilaar | no | `barb_id`, the inner diameter of the tube it takes |

   A value a newer version wrote is kept and read as absent.
2. **A part that says nothing** is read from what it has: a port with a push-in size is a push-in, one with a thread
   alone an internal thread. The port of a device whose function is a fitting with one port (a silencer, a plug, an
   open exhaust) goes in: a stem where it has a push-in size, else an external thread. The word of the part wins over
   this: a silencer whose part says Internal thread stands on a tube.
3. **One reader.** `port_data` gives the connection with the size, from the same entry: on a valve in a terminal the
   module's entry for its position where that names a connection, a thread or a push-in size, else the valve's own part
   (§2.6). Where a connection is given its size alone counts; a second size in the row is not read.
4. **A part of any kind can say it**: a flow control, a gauge, a pressure switch, a quick exhaust valve, a cylinder, a
   regulator, a part of one's own drawn with a symbol of one's own. Nothing asks for a category.

**The line between two ports.**

5. **A joint.** A line is a joint, and no tube, when exactly one of its two ends goes in, its other end is a port of
   another device, and it has no tube of its own: no tube value set on it, no length typed, no number of one's own.
   Behind an interruption point and at a tee there is no port, and the line is a tube. Sizes do not decide: a G1/8
   stud in a G1/4 port is a joint with a finding (rule 22), not a tube. **A fitting set on the line keeps it a tube
   where the part says its connection**, whether the fitting goes on or not: what a person or Propose fittings… set is
   counted and named (rule 22), never dropped. Where the part says nothing, the fitting beside a silencer read by rule 2
   decides nothing, as before.
6. **It is asked per end**, so a flow control has a joint at one port and a tube at the other.
7. **Two ends that both go in** fit nowhere: the line stays a tube, and rule 22 says so.
8. **What a joint is not in.** It has no row in the tube list, the cut list and the tube labels, no number on the
   page, no length to be missing (EW-FL-016), no specification to lack (EW-FL-007), no open end for **Propose
   fittings…**, and no volume in the air consumption. All of
   these read `TubeRows`, so the one rule corrects them together. The air passes through it as through any line: nets,
   media, the valve's `drives` and the closed ports do not change.
   **A device that stands in a port asks for no place in the cabinet**: not in Unplaced devices and not by EW-LAY-001,
   whatever its part says of mounting ([12](12-placement-pages.md) §2.7). One that a person placed keeps its place.
9. **What a joint is in.** The note under the tube list names it ([11](11-printed.md) §8.4 rule 22): "Screwed into the
   port, no tube: -201R1 in -201M1:A, …". The assembly list's Position cell reads "in port -201K1:3" for a device of
   its cabinet with a joint, before it looks for a tube: a flow control also has a tube, and it is held by the port. The
   order becomes its parent, the port it stands in, the far end of its tube. The actuator list's column Tubes gives a port with a
   joint the tube behind the device that stands in it: "A 201.12 6×4", the tube the fitter brings to that port. The rework
   list says where such a device goes, or where it stood, in the assembly list's words: "in port -201M1:A" / "in poort
   -201M1:A" ([13](13-rework-cabinet.md) §3.5.3).
10. **Properties** of the line are headed "Screwed in" / "Ingeschroefd" with "-201R1 port 2 in port A of -201M1" /
    "-201R1 poort 2 in poort A van -201M1" (the port of the device that goes in is named where it has more than one);
    of a stem, "Pushed in" / "Ingestoken", and the note then reads "Pushed into the port, no tube: …" / "In de poort
    gestoken, geen slang: …".

**Making and changing one.**

11. **The Tube tool** draws a joint as it draws a tube, from port to port. The tube chosen on its card is not set on a
    line that is a joint, and the toast says it: "-201R1 is screwed into port A of -201M1: no tube." / "-201R1 is in
    poort A van -201M1 geschroefd: geen slang." Lines the program makes when a symbol is put on a port follow the same
    rule, and a sentence that counts tubes counts tubes.
12. **From a joint to a tube**: type a tube part, a size, a length or a number on it, as today.
13. **From a tube to a joint: Screw it in** ("Inschroeven"), in the line's menu, beside its head in Properties and as
    the fix of rule 22. It clears the tube's part and sizes, its length, its own number and its fittings, in one
    undo step, and its message names the fittings it took off: "Fitting taken off, as none goes there now: EW-GEN-FIT-6 at
    -201R1:2." / "Koppeling weggehaald, omdat er daar geen meer op komt: …". It is shown on a tube with one end that goes in; from a script on another line it is refused: "Neither
    end of tube 201.12 screws into a port: say External thread for that port of the part in Parts." / "Geen van beide
    einden van slang 201.12 gaat in een poort: kies in Artikelen Buitendraad voor die poort van het artikel."; with
    two such ends in the words of rule 22; on a tube through an interruption point "Tube 201.12 runs over two pages:
    draw both devices on one page to screw one into the other." / "Slang 201.12 loopt over twee pagina's: teken
    beide apparaten op één pagina om het ene in het andere te schroeven."
14. **Changing the part changes every use.** Saying External thread on a part used eight times makes eight joints, in
    the same undo step as the part's change. A line with a tube of its own, or with a fitting, stays a tube and rule 22
    names it. Another part chosen for a device does the same.
15. **Turn it round** ("Omdraaien"), in the menu of a drawn device with two ports, for the device picked in a list too
    (where one symbol draws its ports), and as a fix of rule 22: the symbol
    turns half round on the middle between its ports and the line at each port goes over to the other, so no line
    moves; what is set on a tube stays on it, but a fitting that does not go on the end it now has is taken off and
    named as in rule 13. A flow control drawn with port 1 at the cylinder, as the program itself
    draws one whose part says nothing, is so put right once its part says that port 2 goes in. A device whose two
    ports do not lie opposite one another is refused: "The ports of -201R1 do not lie opposite each other: turn it by
    hand and draw its lines again." / "De poorten van -201R1 liggen niet tegenover elkaar: draai het met de hand en
    teken zijn leidingen opnieuw."

**How paper shows it.**

16. **A joint is drawn as a short thick line without a number**, 0.65 mm where a tube is 0.26 mm: the two devices read
    as one piece of metal, and the line that has no number in the list has none on the page. It is derived from rule
    5, so it is on every joint, a silencer's too, and nothing is stored. The export to DXF gives it that width; the
    colour of a medium colours it as it does a tube.

**Drive a cylinder** ([11](11-drive-cylinder.md) §7.1).

17. **The end that goes in faces the port it goes into**: a flow control's the actuator, an exhaust throttle's the
    valve's exhaust port. A part with no such end, or with two, stands as today, port 1 up.
18. **The stretch at a joint has no number to make room for**: it is as long as the name of the port that goes
    in asks, whichever port that is, and a quarter step more, so that the page prints the name at its port and not on
    the symbol. The column is lower by the room of a tube's number.
19. **The joint takes no tube part.** The Details say what is made, how it is held in the brackets behind it, so that
    it is read with nothing else of the list: "-203R1 and -203R2 (OWN-FCV-7, screwed into the ports of -203M1), … and 2
    tubes" / "-203R1 en -203R2 (OWN-FCV-7, in de poorten van -203M1 geschroefd), … en 2 slangen"; the toast: "Added
    -203M1, driven by -203K1-Q1, with 2 flow controls (screwed into its ports), 2 sensors and 2 tubes." / "-203M1
    toegevoegd, aangestuurd door -203K1-Q1, met 2 eenrichtingssmoorventielen (in de poorten geschroefd), 2 sensoren en 2
    slangen."; for throttles "(screwed into the valve)" / "(in het ventiel geschroefd)". The command draws
    the tubes before the joints, so that the tubes' numbers follow one another.
20. **What does not fit is said before Apply**, in the Details and as a warning, not a refusal, since the part may be
    corrected afterwards: "The G1/8 thread of OWN-FCV-7 does not fit port A of EW-GEN-CYL-4 (G1/4)." / "De schroefdraad
    G1/8 van OWN-FCV-7 past niet in poort A van EW-GEN-CYL-4 (G1/4)." Two kinds that do not go together: "OWN-FCV-8 has a
    stem for a push-in port and port A of EW-GEN-CYL-1 has an internal thread: it does not go in." / "OWN-FCV-8 heeft een
    steeknippel en poort A van EW-GEN-CYL-1 heeft een binnendraad: dat past niet in elkaar." A part that the card's list
    does not offer is refused (`fluid.drive_set`): "Choose a part that this list of the card offers" / "Kies een artikel
    dat deze lijst van de kaart aanbiedt".

**A fitting.**

21. **A fitting's ends.** A fitting part is not drawn: it is set at a tube's end. Its data say all its ends:
    - `fitting.port_thread` and `fitting.tube_od`, the thread and the tube, as today;
    - `fitting.connection`: the side of the thread: absent the external thread, for a threaded port; `internal_thread`
      for a fitting that takes a device's own stud, a gauge or a silencer on a tube; `stem` for one that is plugged
      into a push-in port, its diameter in `fitting.stem_od`;
    - `fitting.further_tubes`, a list of tube sizes: one for a union or an elbow union, two for a T.

    **Which fitting goes on which end is one match** (`joint_misfit`): one of the two goes in and the other is its
    counterpart, of one size. The checks, the proposal and rule 22 read it, and so do the ends of a joint.

    A fitting with a further tube has no thread to lack. **Propose fittings…** offers at an open end a fitting whose
    side is the counterpart of the port's and which has no further tube: an external one at an internal thread, an
    internal one at an end that goes in and has a tube. At a **tee** it offers the parts with two further tubes whose
    sizes are those of the three tubes and that have no thread (a T of 6, 6 and 8 mm at such a tee alone; a tube there without a size is
    named under Not proposed), sets the one chosen as the tee's part (`Junction.fitting`, which the parts
    list counts already), and the tee's Properties show it in a row **Fitting** ("Koppeling"). A union between two
    tubes is drawn, where a person wants it drawn, as a device with two push-in ports, as EW-GEN-BHF-6 is.

**What the checks say.** The first speaks only where a part at the line or port says its connection, never from the
reading of rule 2 alone, so that a project whose parts say nothing gets no new warning.

22. **EW-FL-031 "An end that does not go together with what it meets"** ("Een einde past niet bij wat ertegenover
    zit"), conflict, `o r`, warning, one finding per line or port, and one for each fitting that does not go on. Which tube end goes in and wants a fitting is
    `tube_ends`' answer alone, which Propose fittings… reads too:

    | Form | When | en-GB | nl-NL |
    |---|---|---|---|
    | two studs | both ends of a line go in | Port 2 of -201R1 and port 1 of -201P3 both have an external thread: neither screws into the other. Turn one round, or choose another part. | Poort 2 van -201R1 en poort 1 van -201P3 hebben allebei een buitendraad: de een gaat niet in de ander. Draai er een om of kies een ander artikel. |
    | size | at a joint the threads differ, compared as EW-FL-006 compares them | Port 2 of -201R1 (G1/8) does not fit port A of -201M4 (G1/4): the threads differ. | Poort 2 van -201R1 (G1/8) past niet in poort A van -201M4 (G1/4): de schroefdraad verschilt. |
    | kind | a stud at a push-in port, or a stem at a threaded one | Port 2 of -201R1 has an external thread and port 4 of -201K1-Q3 is a push-in for a tube: it does not screw in. | Poort 2 van -201R1 heeft een buitendraad en poort 4 van -201K1-Q3 is een insteek voor een slang: hij is er niet in te schroeven. |
    | the wrong way round | a flow control's end that goes in is at a valve's working port, and its other port has a tube to an actuator | -201R1 is screwed into port 4 of -201K1-Q3, away from the cylinder: Turn it round to screw it into port A of -201M1. | -201R1 is in poort 4 van -201K1-Q3 geschroefd, weg van de cilinder: kies Omdraaien om het in poort A van -201M1 te schroeven. |
    | the wrong way round, with a tube | the same, the line at the valve being a tube with values of its own, as the program draws one from a push-in port | Port 2 of -201R1 screws into a port and stands at port 4 of -201K1-Q3, away from the cylinder: Turn it round to screw it into port A of -201M1. | Poort 2 van -201R1 gaat in een poort en zit aan poort 4 van -201K1-Q3, weg van de cilinder: kies Omdraaien om het in poort A van -201M1 te schroeven. |
    | on a tube | an end that goes in is at the end of a tube, with no fitting at that end that goes on it | Port 2 of -201R1 screws into a port and tube 201.12 is drawn at it: Screw it in, or give that end a fitting. | Poort 2 van -201R1 gaat in een poort en slang 201.12 is erop getekend: kies Inschroeven of geef dat einde een koppeling. |
    | a fitting | a fitting set at an end of another kind than it goes on; the second sentence by what the port is | Fitting EW-GEN-FIT-6 does not go on port 2 of -201R1: the fitting has an external thread and the port has an external thread. Take it off; Propose fittings… then offers one with an internal thread. | Koppeling EW-GEN-FIT-6 past niet op poort 2 van -201R1: de koppeling heeft een buitendraad en de poort heeft een buitendraad. Haal de koppeling weg; Koppelingen voorstellen… biedt er dan een met een binnendraad aan. |
    | in the air | an end that goes in has no line and no closure | Port 2 of -201R1 screws into a port and is connected to nothing. | Poort 2 van -201R1 gaat in een poort en is nergens op aangesloten. |

    One line gets one form, "the wrong way round" before "kind", "size" and "on a tube". **Turn it round** (rule 15) is
    the fix of that form, **Screw it in** of "on a tube" where rule 13 allows it, **Remove the fitting** ("Koppeling
    weghalen") of "a fitting". "Two studs" says what Properties says of such a line (`both_go_in`). A fitting that does not
    go on never silences the finding of its line. "A fitting" speaks at a push-in port and a barb read by rule 2 too,
    since no fitting goes on either; its size is EW-FL-006's. A joint whose one size is not given
    says nothing: Ready for in Parts names the size that lacks. The forms on a tube and in the air are silent for a
    silencer or a plug read by rule 2, which today's EW-FL-001 and the note cover.
23. **EW-FL-032 "Flow control drawn in the line, its part does not say how it connects"** ("Smoorventiel in de leiding
    getekend, zijn artikel zegt niet hoe het aansluit"), completeness, `o r`, information, one finding per part: a
    device of the category `FlowControl` with a tube to an actuator's port or a valve's exhaust port, where the part
    names a thread at one of its ports and no connection (at which of its ports the tube is decides nothing: the
    program draws a part that says nothing with port 1 there, whichever port has the thread): "OWN-FCV-7 (-201R1, -201R2) is counted as a part in the
    line, with a tube and a fitting at both ports. If it screws into the cylinder, choose External thread for that port
    in Parts; if not, Internal thread." / "OWN-FCV-7 (-201R1, -201R2) telt als een onderdeel in de leiding, met een
    slang en een koppeling aan beide poorten. Gaat het in de cilinder, kies dan in Artikelen Buitendraad voor die
    poort; zo niet, Binnendraad." Either answer ends it. Its fix opens the part at its Ports. Without this rule an
    older project's lists would stay wrong in silence.
24. **The other rules.** EW-FL-031 and -032 are this section's numbers. EW-FL-006 compares a tube with a push-in port, and
    a fitting with its tube and with its port: thread with thread, and the diameter of a stem with the push-in that
    holds it. It never reads a joint. A check of a threaded tube end without a fitting speaks at an internal thread only: at an end that goes in
    the form "on a tube" says what is wrong. A check that a line may not join two fittings does not change.

    **At a tee** EW-FL-006 answers one question: does the part set at a tee take the tubes that meet there? `fits_tee`
    answers it, which Propose fittings… asks too, over one reading of the tees and their tubes' sizes (`open_tees`
    keeps those without a part). Where it says no, one finding, form `tee`, its target the tee: "the tee of tubes
    201.3, 201.4 and 201.5: EW-GEN-FIT-T-6 is no fitting for tubes of 8, 8 and 8 mm" ("het T-stuk van slangen 201.3,
    201.4 en 201.5: EW-GEN-FIT-T-6 is geen koppeling voor slangen van 8, 8 en 8 mm"). A straight fitting, or one with
    a thread, reads the same. Silent while one of the tubes has no size (EW-FL-007) or the part no fitting data. The
    tee's Fitting row goes on offering every accessory: its list and a number typed are two places, and the check
    speaks for both.

    Cases: three 6 mm tubes at a tee with EW-GEN-FIT-T-6 give nothing; their tube part changed to 8 mm, and
    EW-GEN-FIT-6 set at the tee, each give one finding at the tee.

**In Parts** ([07](07-pneumatic-parts.md) §5.14.1).

25. **The column Connection** ("Aansluiting") stands after Port (and its position on a valve terminal) in the table Ports, for every kind with drawn ports, a
    list of the words of rule 1. Where the part says nothing the cell shows rule 2's reading in grey, as Mode of
    operation shows its own; choosing it, even the same word, writes it. The column's help names the words of data
    sheets: "Internal thread is also called female, external thread male. Push-in is also called push-to-connect." /
    "Binnendraad heet ook female of inwendig, buitendraad male of uitwendig. Insteek heet ook push-in."
26. **Under the table** one line says what a part with an end that goes in does: "Port 2 screws into another part's
    port itself: no tube and no fitting is listed for it." / "Poort 2 gaat zelf in de poort van een ander onderdeel:
    er komt geen slang en geen koppeling voor in de lijsten."
27. **What lacks.** Ready for asks the size the word needs: "Port 2 has an external thread and its Port thread is
    empty." / "Poort 2 heeft een buitendraad en zijn Poortschroefdraad is leeg." No size is refused, and a size typed first with no
    word stays read by rule 2.
28. **A fitting's card** gains **Internal or external** ("Binnen- of buitendraad": External thread, Internal
    thread or None, a stem; "Buitendraad", "Binnendraad", "Geen, een steeknippel") and **Further tube sizes (mm)** ("Verdere slangmaten (mm)"), a list of sizes
    with a space, or a comma and a space, between two; empty for a fitting with one tube. A size that is no length
    above zero is refused in the cell, and so is "6,8", which is one size or two: the text says to put a space between
    sizes and a point in one. With a stem the card asks for its diameter, **Stem diameter** ("Diameter steeknippel"). With a
    further size filled in, or a stem, Fitting thread is no longer asked for, and with a stem it is shown only while it
    still holds a value. A stem without its diameter lacks it under Ready for.

#### What a person sees

**The plan's case with parts of his own.** The valve terminal -203K1 stands on page 203. His supplier's sheet says of a
flow control: "Port 1: push-in connector for tube 6 mm. Port 2: external thread G1/8."
1. In Parts he chooses **Flow or check valve**, types OWN-FCV-7 and chooses the one-way flow control's picture. The
   table Ports has the rows 1 and 2. At 1 he types 6 under Push-in for a tube of; Connection reads "Push-in for a
   tube" in grey. At 2 he chooses **External thread** and types G1/8. The line under the table says that port 2 screws
   into another part's port. Save.
2. **Drive a cylinder…** on position 1, his flow control, Both sensors, "Clamp 1". The ghost shows the flow controls
   with port 2 up, close under the cylinder, joined to A and B by a thick line. Details: "… -203R1 and -203R2
   (OWN-FCV-7, screwed into the ports of -203M1), … and 2 tubes".
3. The tube list has 203.1 and 203.2, from the valve to port 1 of each, and ends with "Screwed into the port, no tube:
   -203R1 in -203M1:A, -203R2 in -203M1:B." Propose fittings asks nothing at the cylinder. The assembly
   list is a cabinet's: it names neither the cylinder at +FLD nor what is screwed into it.
4. On page 204 he draws a gauge of his own, whose part says External thread G1/8, beside a regulator and a line to it:
   "-204P1 is screwed into port 2 of -204V1: no tube." Both stand in the cabinet, so the assembly list says of the
   gauge "in port -204V1:2".

**His project of last month** opens as it was. The checks name OWN-FCV-3 once (EW-FL-032), with its uses. He opens the
part from the finding and chooses External thread at port 2. The program had drawn those flow controls with port 1 at
the cylinder, so now port 2 is said to be screwed into the valve, and EW-FL-031 names each: "… away from the cylinder:
Turn it round …". He applies the fix to all of them. The thin lines at the cylinders become thick, their numbers go,
and the tube list, the parts list and the air consumption are right. At one cylinder he had typed 0.3 m on the tube:
that line stays a tube, EW-FL-031 names it, and **Screw it in** mends it. Had he applied Propose fittings… before,
each flow control would carry fittings that no longer go on: they stay in the parts list, EW-FL-031 names each, and
**Remove the fitting**, Turn it round or Screw it in takes it away.

#### Two ways, and the choice

**How paper shows a joint.** *A: a short thick line* (rule 16). *B: symbol against symbol*: the flow control's port lies
on the cylinder's port, with no line.

| | A | B |
|---|---|---|
| To build | one width in the scene, read from rule 5 | a connection without a length: made when two ports touch, kept when a device is dragged away, a target to select, a rule for symbols that touch in the fit, the router and the text placer |
| To keep | nothing stored, every symbol works | every tool that moves, copies or draws a line has a second case |
| The page | the silencers and flow controls look alike; three steps of height more than B | the two bodies under one cylinder share an edge, since its ports are three steps apart; the names A and 2 stand in 2.6 mm |

**A is built.** An older page shows it without a change of what was drawn. The joint makes the devices of a column stand
closer together, so no text of a neighbour may come to stand on another.

**The form.** *A: Connection beside the two size columns* (rule 25). *B: Connection and one column Size*, whose meaning
follows the word: one column less, and no cell that does not apply. But a form's column is declared as one path of the
part, which its reading, its refusal, its table import and what it lacks go by; B needs a cell that writes one of
three members, and a word before a size can be typed. **A is built**, with one thing added: in a row whose Connection is
said, the size cell that does not apply is shown as not applying, dimmed and without an entry. A value already stored
in such a cell stays shown, so that nothing is dropped in silence.

**Where the word lives.** *On the part's port* (rule 1), or *on each device's port*, a tick at the cylinder. The tick
would serve a project whose part nobody corrects, but has to be set at every use and lets one part be two things.
**The part's port**, since a thread is the part's.

#### What this replaces

- `mounts_in_port` as the question every reader asks: the category and the count of ports remain in one place, the
  reading of a part that says nothing (rule 2). `port_mounted` asks each end; `NotProposed::ScrewsIn` reads the
  end; `mounted_port` answers for a device by its port;
- port 1 up as the one way a flow control stands in a column, and "4 tubes" as what flow controls bring;
- the order parent, tube, port of "stands on" (rule 9);
- the thin line without a number from a port to its silencer;
- "lacks: Fitting thread" on a union and a T.

#### What is stored

| Member | Default | An older project |
|---|---|---|
| `fluid.ports[].connection` | absent: rule 2 | reads and prints as before |
| `fluid.ports[].barb_id` | absent | — |
| `fluid.fitting.connection`, `.stem_od`, `.further_tubes` | absent: an external thread and one tube | — |

No format version changes and nothing is written on open. **An import** states no connection: a maker's EDZ gives the
threads of a part's ports and not their side ([14](14-eplan-dxf-step.md) §5.2.1 rule 9), so the part is read by rule 2,
the cell is grey, and EW-FL-032 asks once a flow control of it is drawn. A part read again keeps the word a person
gave. **The starter parts** say it at every flow control: EW-GEN-FCV-1 an internal thread at both ports, so it stays
the one in the line; EW-GEN-FCV-2 is new, a push-in for 6 mm at port 1 and an external thread G1/8 at port 2.

#### The build, in two parts

Both are built for 0.5.0, the first whole before the second. Everything a list counts is in the first; what makes more kinds of end sayable is in the second.

1. **The end and the joint**: rules 1 to 3 with `internal_thread`, `external_thread` and `push_in` (the stem of a plug
   by rule 2's default only), 4 to 20 without the pushed-in words, 22 to 27 without the stem and the barb; EW-GEN-FCV-2.
   `ew-schema` (the member), `ew-derive` (`port_data`, `port_mounted`, `fluid_fittings`, `fluid_printed`,
   `layout/mounting`, `drive_column`, `part_fields`), `ew-commands` (`fluid.tube.screw_in`, `rep.turn_round`, `valve.drive`, the Tube
   tool's values), `ew-checks`, `ew-api`, `ew-viewmodel`, `ew-scene` (the width), `ew-reports`, `content`, the guide.
2. **Every kind of end**: the stem and the barb, rules 21 and 28, the pushed-in words, a starter union, T and
   fitting with an internal thread. The same crates but `ew-scene` and `drive_column`.

**What a test proves.** One project with a flow control whose port 2 is an external thread at a cylinder: two tube
rows, no open end at the cylinder, the parts list without fittings there, the air volume of two tubes; the same part
without the word: four rows, as before. A gauge of one's own with an external thread is a joint: no category is
asked. Each form of EW-FL-031 fires, and none fires on a project whose parts say nothing. The same with
fittings proposed before the part says what it is: nothing leaves a list in silence, and each command that turns the end
takes its fitting off in its own undo step. Screw it in and Undo. Turn it round keeps each line's place and its tube's values. The
column of a part with port 2, with port 1 and with neither as the end that goes in, on both grids. The sample's
silencers keep their typed tubes. In the second part: a union lacks nothing, and a T is proposed at a tee.

**Left out.** A torque or a sealing of a thread; whether two thread systems seal together (R in G): threads compare as
text, as a fitting's do; an adapter proposed between two threads that differ; a flow control's direction (§2.2).
