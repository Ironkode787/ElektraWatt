# Drafting: routing wires, arranging parts and settling texts on a schematic page: placing by hand

A chapter of [Drafting: routing wires, arranging parts and settling texts on a schematic page](06a-drafting.md), whose table says where each section lives.

---

## 6. Placing by hand, helped

**The rule.** While a part hangs on the pointer (the placing tool) or is dragged (the Select tool), it stands on
the grid point nearest the pointer. Nothing computes a place for it, and nothing moves it after it is
set down.

**Guides.** `guides(page, ghost, at) -> Vec<Guide>` gives lines to show:

| Guide | Shown when | Drawn as |
|---|---|---|
| **In line** | a pin of the hanging part is within `GUIDE_SHOW` (2 steps) across of the line of a pin it would face (opposite sides, nothing between them, within the drawing area), or of the pin it is already wired to | a dotted line from that pin along its side, through the hanging part's height; solid, with a tick across, when the pins are in line |
| **Level** | a pin of the hanging part is within 2 steps of the level of the same pin of a part of the same symbol in the same row | a faint dotted line through both pins |

**The nudge.** Across an In-line guide, that guide's grid line is taken when the pointer is within `GUIDE_CATCH`
(three quarters of a step) of it, where the ordinary snap takes a line within half a step; never more than
`GUIDE_CATCH_PT` (8 screen points) beyond the ordinary half step, so the band thins when zoomed in. The part is
still on the grid: the nudge only decides between two neighbouring grid lines, in a band a quarter of a step
wide, in one direction. Moving the pointer past the band lets go; no key is needed. Level guides never nudge.
With Alt held there are no guides and no nudge (Alt already places without connecting).

**The wire's ghost.** When the hanging part's pin is in line with a free pin it faces, the straight wire it would
get on placement is shown dashed, as connecting on placement shows it. No router runs while a part hangs or is
dragged: a moved part's wires follow it and are solved at release (§7.4).

*Alternative: show where the placer would put the part and snap to it.* It is what the pilot user ruled out: a
part placed by hand stands where the person puts it.

`ew_drafting::guides(page, ghost, pointer, points_per_step)` takes the hanging part at the
ordinary snap's place and the pointer in ticks; the tools call it on the canvas page's `DraftPage`. Each pin of the
hanging part has at most one In-line guide: the facing pin nearest across, then along. A pin it is already wired to
must face it too, but may have a part between. The nudge works per axis, only onto the neighbouring grid line, and not
on an axis where a guide is already in line at the snap's place. A faced pin off the part's grid nudges nothing. A
Level guide is drawn beside the nearest part with the same pins at the same points and sides (the same symbol in the
same orientation), whose body shares the hanging part's height. It runs at that part's level through the two top pins.
Select shows guides while the drag moves one symbol; the keyboard move (M) shows none. In-line guides are dotted in
`canvas.snap`, solid with a tick across half a step from the hanging pin when in line; Level guides are dotted in
`canvas.ghost`.

**Parts from another page.** Move to page… (doc 06 §3.4) has no pointer on the page the parts go to, so the program
gives them their place there: where they stood on the page they leave when that is free, else the nearest place, in
whole grid steps, along the row before out of it (`ew_drafting::landing`). Free is: the parts with their texts, their
wires and the interruption points the move gives them lie inside the drawing area and a grid step from every body, text,
mark, junction and wire of the page, its frame and its title block. A structure box is a fence there: nothing lands
across its outline, a device lands within a box only where the box assigns what the device has already (its location
above all), and else outside every box. So a device that takes +FLD from a box or its page lands in the +FLD box of a page
that stands in +CAB. A page without a clear place takes them at the nearest place that keeps this rule and is clear for the
symbols and wires alone (their texts then find places by §5), else over what is drawn there, and the preview says that
there is no free place before Apply; a page that is all another location's box refuses them. Where the page itself
stands in another location and no box holds theirs, the devices that take their location from their page take the new
page's, and the preview names them with both locations ("-102E1: location changes from +FLD to +CAB"). The person drags
them on from there as any part. Its interruption points are chosen on the page as it will print (§6.1).

### 6.1 The points of a move are chosen on the drawn page

**The cause.** A move to another page plans its interruption points from the records, before a text is placed, with a
length per character for a name (`move_places.rs`). The texts are placed afterwards, by §5.3, and a point's name and
cross-reference come before a wire's number, a cable's tag and type, and a strip's tag there. So a point can take the
room of a text the plan never knew, and the text goes where it lies on something. The plan also does not know the
marks across the wire it cuts: it turned a core away before its cable's mark, whose line then shrank, lost the core's
name and took the cable's tag along, against "every core is marked on its page"
([08](08-numbering-terminals-cables.md) §7.2). What is missing is one judge: the plan weighs a page of its own making,
not the one that is printed.

**The count.** Every symbol of the sample moved alone to every other page that takes it: 260 moves, 247 of them to a
clear place. 38 of these 247 left a page with more text findings than before, from eight symbols (what stays behind is
the same whatever page the symbol goes to). In a session that holds its texts (§5.5), as the window does, they are 33.

| What the plan did | Moves | Texts that then lie on something | Findings |
|---|---|---|---|
| took the wire off a cable's mark | 20 | the cable's tag (10 moves); the tag and the function text of the symbol beside it (10 moves, 5 of which the window's holding saves) | 40 |
| set the point on a cable's mark | 5 | the cable's type and a core's name | 15 |
| took the room of a strip's tag, at its terminal or at the one it passes to | 10 | the strip's tag | 10 |
| led two wires from one pin along one line | 3 | the second wire's number, on the page reached | 6 |

**The rules.**

1. **A wire keeps its marks.** The place of a source point is one where the wire that stays still crosses the line of
   every cable mark and of every annotation of several wires that it crossed before (`ew_drafting::marks::crossing`,
   on the marker's point and angle). This weighs more than all other costs together: a place that takes a wire off a
   mark is taken only where no other is free. Where the mark's line crosses the wire the core's name stands: an arrow
   or its name on that crossing counts as a text on a text. A wire's own marker stands at the middle of its longest
   stretch and asks nothing.
2. **The plan gives places, not one place.** The planner of [06](06-commands-connecting.md) §3.4 keeps, for each
   point, its places in the order of their cost, one for a grid point, the first 40. Its first choice stands until
   rule 5 finds a better one. A place whose wire is too short for a number is left out where that wire prints a
   number, and kept where it prints none (a core that shows its name at its mark); there a stretch as long as a number
   needs is worth going four steps farther, as a point close to its wire's turn stands among the texts of the symbols
   beside it. A point whose wire is not drawn has one place.
3. **The page is read as it will print.** Once the pairs are written in the transaction, each page of the move is
   drawn from it: the page or pages left, and the page reached. In a session that holds its texts it is drawn as that
   session will hold them (`DraftPage::stood`; a page the move makes holds none). It is judged by `measure` (§1.2 of
   [06a-measure-model](06a-measure-model.md)), by its **faults**: F2 to F7 and the findings of a wire through a text
   and of a text on a text, on a symbol or outside the drawing area, and an arrow or a symbol on a core's name at a
   cable's mark, which `measure` does not count (`ew_drafting::move_faults`). No second reading of texts is written for
   this.
   All moves of one command (a card's shares, a terminal's parts) are judged together, once, at its end.
4. **A page as good as before is done.** The goal is the number of faults the page had before the move, 0 for a page
   the move makes. A page that reaches it with the planner's first choice is changed no further.
5. **Else the marks and the points try their places on it.** One by one, the marks of rule 9 first, then the points in
   the planner's order, all others standing: its
   places are set on the drawn page (the arrow, its wire, the marks its wire crosses, all texts placed anew), and the
   one with the fewest faults is taken where it has fewer than the page has now; of equals the planner's first. It
   ends at the first of these: the goal is reached; a round over all of them betters nothing; two rounds are done; 300
   places of this page have been read. So it always ends, and the page is never worse than the planner's first choice
   made it.
6. **It is one edit.** The points and their wires are written once more, in the move's own transaction, before its
   normalisers. The preview shows the page that Apply makes, one Undo takes the whole move back, and the journal and
   Redo repeat what was stored. The command has no new parameter and the file no new member.
7. **No clear place: the move is made, and it is said.** Where a page keeps more faults than before, the command's
   outcome has one line for it, in the preview and after Apply (*page*, *count more than before*), counted on the page
   as it is stored, after the normalisers and the held texts. The count is the number of findings Check project has for
   what the page draws (the layout rules but for a wire without a route and a text too long for its cell, and
   EW-TERM-006, which names a terminal on a wire once), so a text outside the drawing area and an arrow on a core's name,
   which no rule names, are not in it. A move that keeps wires and cuts none is counted too:
   - English: "Page 104 gets 1 new fault in what it draws; Check project names it" / "Page 104 gets 3 new faults in
     what it draws; Check project names them".
   - Dutch: "Pagina 104 krijgt 1 nieuwe fout in wat erop getekend is; Project controleren noemt hem" / "Pagina 104
     krijgt 3 nieuwe fouten in wat erop getekend is; Project controleren noemt ze".

   Each is a finding of the page's own rules, by its text, its symbol and its place (EW-CORE-070, -075, -076, -077 and
   the rules of wires). A wire that no longer crosses a mark that names it (rule 1), and a core for whose mark no place
   is found (rule 9), are said by a line of their own: "1 wire on page 102 no longer crosses a mark that names it: lead it
   across its mark, or draw a mark across it" / "1 draad op pagina 102 kruist geen markering meer die hem noemt: leid hem
   over zijn markering, of teken er een markering overheen". Nothing is refused for it. Such a core has no route, and
   Check project names it as a wire without one (EW-CORE-073). The line "Page 104 has no free place for them with their
   texts" stays the preview's first where the symbols themselves found no room. After Apply the lines of this rule lead
   the toast they share with the texts that stepped aside. `ew apply` prints them, and so does its `--preview`.
8. **Every move, every program.** The rules hold for each command that keeps wires as pairs, as all of them run
   `rep.move` with `keep`: symbols to another page or to a new one, a PLC card's shares, a valve terminal's parts; for
   a wire and for a tube; for symbols, forms and names a person made, whose sizes the drawn page has. The window, `ew`
   and a script ask the same judge; where only the window holds texts, a point may stand elsewhere than `ew` sets it,
   as a text may (§5.5 rule 8). While the symbols still look for their own place (`KeepAsIps.alone`), nothing is read
   or tried.
9. **A cable's mark follows its cores.** After a move every page that carries a core the move took there or cut has a mark
   of its cable that names it: the marks are made in the move's own transaction by the one rule that makes a mark
   ([08](08-numbering-terminals-cables.md) §7.2, `mark_cores`), and a page that carries none of the cable's cores any more
   loses its mark. A mark keeps up to 40 places, the best stretch's middle first and then those beside it, across the
   same cores, and chooses among them by rule 5. The symbols look for a place with room for these marks as well; where the
   page has none, a place clear for the symbols is enough.

**Proof before the build.** Rules 1 to 5 were tried in a prototype on the same moves, and on four projects drawn by
people-like test runs. Faulty moves of those that found a clear place:

| Moves | Before | Rule 1 alone | Rules 1 to 5 | As built |
|---|---|---|---|---|
| one symbol, texts held (the window) | 33 of 247 | 29 | 0 | 0 |
| one symbol, nothing held (`ew`) | 38 of 247 | 38 | 0 | 0 |
| one symbol, the four projects | 40 of 339 | | 0 | 0 |
| a symbol with its nearest neighbour | 61 of 237 | | 16 | 14 |
| a symbol with its two nearest | 54 of 221 | | 27 | 25 of 218 |
| one symbol to a new page | 9 of 60 | | 1 | 0 |

The 20 moves that took a core off its mark became none, no wire lost its number, and crossings rose by about one in a
hundred in the prototype; as built they fell by as much. Where a page of a single symbol's move could be made as good as before, it took at most 57 readings, half of
them at most 8; with two and three symbols at most 279. Of the 13 moves without a clear place 11 stay faulty (12 now),
mostly by the moved symbol's own body: rule 7 says so. The time was not measured.

**The marks of rule 9, counted.** Before them 55 of 255 moves of a symbol with its nearest neighbour, and 65 of 255 with
its two nearest, left cores on the page reached with no cable's mark, unsaid; now none does, in the sample and in seven
other projects (5,825 moves, 2,133 of them over marks drawn at random places). The price is that a page with a mark more
has more texts to set: of the moves of two symbols four more keep a fault than without the marks. It is mostly a cable's
type or a further mark on a text beside a core that is short between a symbol and its terminal, where no other stretch
crosses it. An arrow or a symbol on a core's name was left by 571 of 5,804 of these moves, and is by 60, most of them moves without
a clear place.

**Weighed and left.**

- *Reserve the room of the texts before planning*, taken exactly from the text placer on the page without the points
  (in place of the planner's own reading of texts). Tried in the prototype: 33 stays 33, and 28 with rule 1; without
  held texts 38 becomes 43. A reserved room is not kept, because the placer still gives a point's texts their first
  choice before a cable's and a strip's: a point that leaves the known room free sends its cross-reference into it.
- *Hold a cable's and a strip's texts as §5.5 holds a symbol's.* It would settle this for every edit, not a move
  alone, but these texts have no slot that could keep a place, so it asks for a new member of the file and changes how
  every page with a cable prints. Not needed for this cause.
- *Shift the texts instead of the points.* That is §5.3's work already; it had no better place in these cases.

**What goes.** The planner's rule that the texts set later are not known, and its demand for a number's room on a wire
that prints none, now a preference of four steps (rule 2). The planner itself stays: it orders the places, and it is all there is while the symbols look for
their place.

**The build.** Medium. `ew-drafting`: the search of rule 5 as a function of a `DraftPage`, the goal and each point's
places, which uses `measure` and draws no record. `ew-commands`: the places kept and rule 1 in `move_places.rs`; in
`move_keep.rs` the pages asked for and the points written again; a hook beside `HoldTexts` (`kept.rs`), which the
engine hands to the transaction; the two sentences. `ew-api`: that hook, given by every session, from `drawn_draft`,
`Stood` and `Ticks`. The tests are row 9 of §9.3.
